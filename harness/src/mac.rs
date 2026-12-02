//! Seeing and using this Mac through `agent-desktop` (github.com/vercel-labs/agent-desktop,
//! read at 1.4.0, commit 3f4e8f8; install with `brew install agent-desktop`).
//!
//! This file is the boundary. A line written by a model is parsed here into an allowed command
//! with allowed options, and the argument list is rebuilt from that. No shell is involved, and
//! nothing the line says can add `--headed`, `--force`, a batch, a sandbox or a program argument.

use serde_json::{Value, json};
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const MAX_LINE: usize = 2_000;
const MAX_SCREEN: usize = 8_000;
const LIMIT: Duration = Duration::from_secs(40);

/// Words, with single and double quotes. Nothing is expanded.
fn words(line: &str) -> Result<Vec<String>, String> {
    let (mut out, mut word, mut open, mut quote) = (Vec::new(), String::new(), false, None::<char>);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') => match chars.next() {
                Some(n @ ('"' | '\\')) => word.push(n),
                Some(n) => word.extend(['\\', n]),
                None => return Err("the command ends inside a quote".into()),
            },
            (Some(_), c) => word.push(c),
            (None, '"' | '\'') => (quote, open) = (Some(c), true),
            (None, c) if c.is_whitespace() => {
                if open {
                    out.push(std::mem::take(&mut word));
                    open = false;
                }
            }
            (None, c) => {
                word.push(c);
                open = true;
            }
        }
    }
    if quote.is_some() {
        return Err("the command ends inside a quote".into());
    }
    if open {
        out.push(word);
    }
    Ok(out)
}

/// `@<snapshot id>:eN`, as `snapshot` prints it.
fn is_ref(word: &str) -> bool {
    let Some((snapshot, number)) = word.strip_prefix('@').and_then(|w| w.rsplit_once(":e")) else { return false };
    (3..=64).contains(&snapshot.len())
        && snapshot.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && (1..=10).contains(&number.len())
        && number.chars().all(|c| c.is_ascii_digit())
}

/// What a command takes: its positional words (`r` a ref, `t` text, `a` an app name) and its options
/// (those ending in `=` take a value).
fn shape(command: &str) -> Option<(&'static str, &'static [&'static str])> {
    const SCOPE: &[&str] = &["--app=", "--window-id="];
    const TREE: &[&str] = &[
        "--app=", "--window-id=", "--surface=", "--root=", "--max-depth=", "--interactive-only", "-i", "--compact", "--skeleton",
    ];
    const FIND: &[&str] = &[
        "--app=", "--window-id=", "--surface=", "--root=", "--role=", "--name=", "--value=", "--text=", "--description=",
        "--nth=", "--limit=", "--exact", "--count", "--first", "--last",
    ];
    Some(match command {
        "list-apps" | "list-windows" => ("", &["--app="]),
        "snapshot" => ("", TREE),
        "find" => ("", FIND),
        "get" | "is" => ("r", &["--property="]),
        "click" | "toggle" | "check" | "uncheck" | "focus" | "scroll-to" => ("r", &[]),
        "type" | "set-value" | "select" => ("rt", &[]),
        "scroll" => ("r", &["--direction=", "--amount="]),
        "press" => ("t", SCOPE),
        "launch" => ("a", &[]),
        "focus-window" => ("", &["--app=", "--window-id=", "--title="]),
        _ => return None,
    })
}

/// The argument list to run, rebuilt from an allowed command, or why it is refused.
pub fn parse(line: &str) -> Result<Vec<String>, String> {
    if line.len() > MAX_LINE || line.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        return Err("the command is too long or has control characters".into());
    }
    let mut words = words(line.trim())?.into_iter().peekable();
    words.next_if(|w| w == "agent-desktop");
    let command = words.next().ok_or("there is no command")?;
    let (positional, options) = shape(&command).ok_or_else(|| format!("`{command}` is not allowed from here"))?;
    let (mut values, mut flags) = (Vec::new(), Vec::new());
    while let Some(word) = words.next() {
        if !word.starts_with('-') {
            values.push(word);
        } else if options.contains(&word.as_str()) {
            flags.push(word);
        } else if options.contains(&format!("{word}=").as_str()) {
            let value = words.next().filter(|v| !v.starts_with('-')).ok_or_else(|| format!("{word} needs a value"))?;
            flags.extend([word, value]);
        } else {
            return Err(format!("the option {word} is not allowed from here"));
        }
    }
    if values.len() != positional.len() {
        return Err(format!("`{command}` takes {} word(s), not {}", positional.len(), values.len()));
    }
    for (kind, value) in positional.chars().zip(&values) {
        match kind {
            'r' if !is_ref(value) => return Err(format!("{value} is not a ref from a snapshot")),
            // A name, never a path to some program.
            'a' if value.contains('/') => return Err("name the app, not a path".into()),
            _ => {}
        }
    }
    Ok([command].into_iter().chain(values).chain(flags).collect())
}

fn program() -> Result<PathBuf, String> {
    // An app opened from Finder does not have Homebrew on its PATH, so the places are named.
    std::env::var_os("PHANTOM_AGENT_DESKTOP")
        .map(PathBuf::from)
        .into_iter()
        .chain(["/usr/local/bin/agent-desktop".into(), "/opt/homebrew/bin/agent-desktop".into()])
        .find(|p| p.is_file())
        .ok_or_else(|| "agent-desktop is not installed on this Mac: run `brew install agent-desktop`".into())
}

/// Run an already parsed command and read its one JSON reply.
fn run(args: &[String], scratch: &std::path::Path) -> Result<Value, String> {
    std::fs::create_dir_all(scratch).map_err(|e| e.to_string())?;
    // A file, not a pipe: a helper left running could hold a pipe open for ever.
    let path = scratch.join(format!("reply-{}-{:?}.json", std::process::id(), std::thread::current().id()));
    let out = {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&path).map_err(|e| e.to_string())?
    };
    let mut child = Command::new(program()?)
        .args(args)
        .env("PATH", "/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin")
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start agent-desktop: {e}"))?;
    let started = Instant::now();
    let finished = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(_) => break true,
            None if started.elapsed() > LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    let mut text = String::new();
    let read = File::open(&path).and_then(|f| f.take(2_000_000).read_to_string(&mut text));
    let _ = std::fs::remove_file(&path);
    if !finished {
        return Err("agent-desktop took too long and was stopped; look at the Mac before trying again".into());
    }
    read.map_err(|e| e.to_string())?;
    let reply: Value = serde_json::from_str(&text).map_err(|_| "agent-desktop gave no readable answer")?;
    if reply["ok"] == true {
        return Ok(reply["data"].clone());
    }
    let error = &reply["error"];
    Err(format!(
        "{}: {} {}",
        error["code"].as_str().unwrap_or("error"),
        error["message"].as_str().unwrap_or(""),
        error["suggestion"].as_str().unwrap_or("")
    ))
}

/// One line of text for each element, and what each ref is, for the approval card.
fn render(node: &Value, depth: usize, text: &mut String, refs: &mut serde_json::Map<String, Value>) {
    let field = |key: &str| node[key].as_str().unwrap_or("").replace(['\n', '\r'], " ");
    let short = |s: String| s.chars().take(120).collect::<String>();
    let (role, name, value, id) = (field("role"), short(field("name")), short(field("value")), field("ref_id"));
    let mut label = role;
    if !name.is_empty() {
        label.push_str(&format!(" \"{name}\""));
    }
    if !id.is_empty() {
        refs.insert(id.clone(), Value::String(label.clone()));
    }
    let value = if value.is_empty() { String::new() } else { format!(" = \"{value}\"") };
    let id = if id.is_empty() { String::new() } else { format!(" {id}") };
    text.push_str(&format!("{}{label}{value}{id}\n", "  ".repeat(depth.min(12))));
    for child in node["children"].as_array().into_iter().flatten() {
        render(child, depth + 1, text, refs);
    }
}

/// The apps that are open.
pub fn apps(scratch: &std::path::Path) -> Result<Vec<String>, String> {
    let data = run(&["list-apps".into()], scratch)?;
    Ok(data["apps"].as_array().into_iter().flatten().filter_map(|a| a["name"].as_str().map(str::to_string)).collect())
}

/// What one app shows now, as text short enough to send with a question.
pub fn look(app: &str, scratch: &std::path::Path) -> Result<Value, String> {
    if app.is_empty() || app.starts_with('-') {
        return Err("choose an app".into());
    }
    let args = ["snapshot", "--app", app, "-i", "--compact", "--max-depth", "8"].map(str::to_string);
    let data = run(&args, scratch)?;
    let (mut text, mut refs) = (String::new(), serde_json::Map::new());
    render(&data["tree"], 0, &mut text, &mut refs);
    let cut = text.len() > MAX_SCREEN;
    if cut {
        let mut end = MAX_SCREEN;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(text[..end].rfind('\n').map_or(end, |n| n + 1));
        refs.retain(|id, _| text.contains(&format!(" {id}\n")));
    }
    Ok(json!({"app": app, "text": text, "refs": refs, "cut": cut}))
}

/// Do one thing you approved. The line is parsed again here, whatever the window checked.
pub fn act(line: &str, scratch: &std::path::Path) -> Result<String, String> {
    let data = run(&parse(line)?, scratch)?;
    Ok(data.to_string().chars().take(2_000).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_commands_are_rebuilt() {
        assert_eq!(parse("agent-desktop click @s8f3k2p9:e8").unwrap(), ["click", "@s8f3k2p9:e8"]);
        assert_eq!(parse("type @abc:e1 \"hello \\\"you\\\"\"").unwrap(), ["type", "@abc:e1", "hello \"you\""]);
        assert_eq!(parse("press cmd+s --app 'Text Edit'").unwrap(), ["press", "cmd+s", "--app", "Text Edit"]);
        assert_eq!(parse("type @abc:e1 '$(rm -rf ~); `id`'").unwrap()[2], "$(rm -rf ~); `id`");
        assert_eq!(parse("snapshot --app Finder -i").unwrap(), ["snapshot", "--app", "Finder", "-i"]);
        assert_eq!(parse("launch Safari").unwrap(), ["launch", "Safari"]);
    }

    #[test]
    fn everything_else_is_refused() {
        for bad in [
            "--headed click @abc:e1", "click --headed @abc:e1", "click @abc:e1 --headed", "click @abc:e1 --headed=true",
            "batch '[]'", "sandbox exec sh", "mcp", "session start", "trace", "screenshot", "clipboard-get",
            "close-app Finder --force", "press cmd+q --force", "press cmd+a --app --headed", "type @abc:e1 --stdin",
            "type @abc:e1 -x", "launch Safari --arg=--x", "launch Safari --env A=1", "launch Safari --cwd /tmp",
            "launch /tmp/evil.app", "launch Safari --cdp", "click @e1", "click e1", "click @a/b:e1", "click",
            "click @abc:e1 @abc:e2", "key-down cmd", "mouse-click --xy 1,1", "rm -rf /", "click @abc:e1; id", "type @abc:e1 'open",
            "",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_long_screen_is_cut_and_keeps_only_the_refs_it_shows() {
        let children: Vec<Value> = (1..400).map(|n| json!({"role": "button", "name": "é".repeat(40), "ref_id": format!("@abc:e{n}")})).collect();
        let (mut text, mut refs) = (String::new(), serde_json::Map::new());
        render(&json!({"role": "window", "children": children}), 0, &mut text, &mut refs);
        assert_eq!(refs.len(), 399);
        assert!(text.len() > MAX_SCREEN && refs["@abc:e1"].as_str().unwrap().starts_with("button \""));
    }
}
