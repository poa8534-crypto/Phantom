//! Seeing and using a desktop through `agent-desktop` (github.com/vercel-labs/agent-desktop,
//! read at 1.4.0, commit 3f4e8f8).
//!
//! This crate is the boundary. A line written by a model is parsed here into an allowed command
//! with allowed options, and the argument list is rebuilt from that. No shell is involved, and
//! nothing the line says can add `--headed`, `--force`, a file path to write, a batch, a sandbox
//! or a program argument. Phantom, the harness, the Claude app and terminals are never acted on:
//! otherwise the assistant could approve its own suggestions, or run commands past every check.

use serde_json::{Value, json};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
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
        // No path and no other option: where the picture goes is decided by this code.
        "screenshot" => ("", &["--app="]),
        "click" | "right-click" | "toggle" | "check" | "uncheck" | "expand" | "collapse" | "focus" | "scroll-to" => ("r", &[]),
        "type" | "set-value" | "select" => ("rt", &[]),
        "scroll" => ("r", &["--direction=", "--amount="]),
        "press" => ("t", SCOPE),
        "launch" => ("a", &[]),
        "focus-window" => ("", &["--app=", "--window-id=", "--title="]),
        _ => return None,
    })
}

/// Apps that are never looked at or used, by process or app name.
const PROTECTED: &[&str] = &[
    // Where suggestions are approved.
    "phantom", "ctfdeck", "ctfdeck-bench", "phantom-harness", "phantom harness", "claude", "claude-desktop",
    // Where typing runs commands.
    "terminal", "iterm", "iterm2", "xterm", "uxterm", "xfce4-terminal", "qterminal", "gnome-terminal", "gnome-terminal-server",
    "konsole", "kitty", "alacritty", "terminator", "tilix", "warp", "wezterm", "ghostty", "foot", "lxterminal",
    "mate-terminal", "urxvt", "st", "script editor", "xfce4-appfinder", "rofi", "dmenu",
    // The desktop itself: from these anything can be started, or the session ended.
    "xfce4-panel", "xfce4-session", "xfdesktop", "xfwm4", "xfsettingsd", "xfce4-settings-manager", "gnome-shell", "plasmashell",
];

pub fn protected_name(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    let name = name.strip_suffix(".app").unwrap_or(&name);
    // Linux cuts process names to 15 characters.
    PROTECTED.iter().any(|p| *p == name || (name.len() == 15 && p.starts_with(name)))
        || name.starts_with("com.apple.terminal")
        || name.starts_with("webkitwebproces")
}

/// Where the command will run: they differ in what is safe.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum System {
    Linux,
    Mac,
}

pub const HERE: System = if cfg!(target_os = "macos") { System::Mac } else { System::Linux };

/// The argument list to run, rebuilt from an allowed command, or why it is refused.
pub fn parse(line: &str) -> Result<Vec<String>, String> {
    available()?;
    parse_for(line, HERE)
}

/// Desktop control is refused where its rules are not written yet.
pub fn available() -> Result<(), String> {
    // Windows needs its own list first: PowerShell, cmd, Windows Terminal, the Run box, Windows-key shortcuts.
    if cfg!(windows) {
        return Err("control of the computer is not available on Windows yet".into());
    }
    Ok(())
}

pub fn parse_for(line: &str, system: System) -> Result<Vec<String>, String> {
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
    let option = |name: &str| flags.iter().position(|f| f == name).and_then(|i| flags.get(i + 1));
    if let Some(app) = option("--app")
        && !matches!(command.as_str(), "list-apps" | "list-windows")
        && protected_name(app)
    {
        return Err(format!("{app} is never looked at or used from here"));
    }
    // A window id says nothing about whose window it is.
    if option("--window-id").is_some() {
        return Err("name the app, not a window id".into());
    }
    match command.as_str() {
        "launch" if system == System::Linux => return Err("starting programs is not allowed here".into()),
        // Keys reach only the window that has the keyboard: Phantom, when you have just approved.
        "press" if system == System::Linux => return Err("key presses are not offered on Linux: type or set the value instead".into()),
        "launch" if protected_name(&values[0]) => return Err(format!("{} is never started from here", values[0])),
        // Without an app, keys and reads go to whatever has the focus, which may be Phantom or a terminal.
        "press" | "screenshot" | "snapshot" | "find" | "focus-window" if option("--app").is_none() => {
            return Err("say which app, with --app".into());
        }
        _ => {}
    }
    Ok([command].into_iter().chain(values).chain(flags).collect())
}

fn program() -> Result<PathBuf, String> {
    // Every command, look and picture starts the tool through here.
    available()?;
    // An app opened from Finder does not have Homebrew on its PATH, so the places are named.
    let named = std::env::var_os("PHANTOM_AGENT_DESKTOP").map(PathBuf::from);
    let places: Vec<PathBuf> = if HERE == System::Mac {
        vec!["/usr/local/bin/agent-desktop".into(), "/opt/homebrew/bin/agent-desktop".into()]
    } else {
        // The build made from the source that was read, at a fixed place.
        std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/opt/agent-desktop/1.4.0-3f4e8f8/agent-desktop")).into_iter().collect()
    };
    named.into_iter().chain(places).find(|p| p.is_file()).ok_or_else(|| {
        if HERE == System::Mac {
            "agent-desktop is not installed on this Mac: run `brew install agent-desktop`".into()
        } else {
            "agent-desktop is not installed: see docs/DESKTOP_CONTROL.md".into()
        }
    })
}

/// Run an already parsed command and read its one JSON reply.
fn run(args: &[String], scratch: &Path) -> Result<Value, String> {
    available()?;
    {
        let mut folder = std::fs::DirBuilder::new();
        folder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
        folder.create(scratch.join("state")).map_err(|e| e.to_string())?;
    }
    // A file, not a pipe: a helper left running could hold a pipe open for ever.
    let path = scratch.join(format!("reply-{}-{:?}.json", std::process::id(), std::thread::current().id()));
    let out = {
        let mut file = std::fs::OpenOptions::new();
        file.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut file, 0o600);
        file.open(&path).map_err(|e| e.to_string())?
    };
    let mut child = Command::new(program()?)
        .args(args)
        // Its copies of what it saw stay in our own private folder, not in the home folder.
        .env("AGENT_DESKTOP_HOME", scratch.join("state"))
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

/// A suggestion may only reach the app that was attached, through refs that were in what was sent.
pub fn fits(args: &[String], attached: &str, refs: &[&str]) -> Result<(), String> {
    if let Some(i) = args.iter().position(|a| a == "--app")
        && !args.get(i + 1).is_some_and(|a| a.eq_ignore_ascii_case(attached))
    {
        return Err(format!("it is aimed at another app than {attached}, the one you attached"));
    }
    if args.iter().any(|a| is_ref(a) && !refs.contains(&a.as_str())) {
        return Err("it points at something that was not in what you attached".into());
    }
    Ok(())
}

/// Our own process, everything above it and everything below it.
fn own_family() -> Vec<u64> {
    let me = u64::from(std::process::id());
    let parent = |pid: u64| -> Option<u64> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        stat.rsplit_once(") ")?.1.split(' ').nth(1)?.parse().ok()
    };
    let mut family = vec![me];
    let mut up = me;
    while let Some(next) = parent(up).filter(|&p| p > 1 && family.len() < 64) {
        family.push(next);
        up = next;
    }
    for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<u64>().ok()) else { continue };
        let mut at = pid;
        for _ in 0..32 {
            match parent(at) {
                Some(p) if p == me => {
                    family.push(pid);
                    break;
                }
                Some(p) if p > 1 => at = p,
                _ => break,
            }
        }
    }
    family
}

fn list<'a>(data: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    data.as_array().or_else(|| data[key].as_array()).into_iter().flatten()
}

/// The open apps that may be looked at and used.
pub fn apps(scratch: &Path) -> Result<Vec<String>, String> {
    let data = run(&["list-apps".into()], scratch)?;
    let windows = run(&["list-windows".into()], scratch)?;
    let mine = own_family();
    // Anything showing a window of Phantom's name, whatever its process is called.
    let ours: Vec<u64> = list(&windows, "windows")
        .filter(|w| w["title"].as_str().is_some_and(|t| t == "Phantom" || t == "Phantom voice" || t == "Phantom Harness"))
        .filter_map(|w| w["pid"].as_u64())
        .collect();
    let forbidden = |a: &Value| {
        a["pid"].as_u64().is_some_and(|pid| mine.contains(&pid) || ours.contains(&pid))
            || a["bundle_id"].as_str().is_some_and(protected_name)
            || a["name"].as_str().is_none_or(protected_name)
    };
    // A name is refused if any app carrying it is: the command that follows only names it.
    let refused: Vec<&str> = list(&data, "apps").filter(|a| forbidden(a)).filter_map(|a| a["name"].as_str()).collect();
    let mut names: Vec<String> = list(&data, "apps")
        .filter_map(|a| a["name"].as_str())
        .filter(|n| !refused.contains(n))
        .map(str::to_string)
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}

/// Refused unless `app` is one of the apps that may be used right now.
fn allowed(app: &str, scratch: &Path) -> Result<(), String> {
    if apps(scratch)?.iter().any(|a| a.eq_ignore_ascii_case(app)) {
        Ok(())
    } else {
        Err(format!("{app} is not open, or is never used from here"))
    }
}

/// What one app shows now, as text short enough to send with a question.
pub fn look(app: &str, scratch: &Path) -> Result<Value, String> {
    if app.is_empty() || app.starts_with('-') {
        return Err("choose an app".into());
    }
    allowed(app, scratch)?;
    let args = ["snapshot", "--app", app, "--compact", "--max-depth", "8"].map(str::to_string);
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

/// A JPEG of one app's window, or of the whole screen when `app` is empty. The whole screen
/// shows every window, so only your own button asks for it, never a model's line.
pub fn shot(app: &str, scratch: &Path) -> Result<Vec<u8>, String> {
    std::fs::create_dir_all(scratch).map_err(|e| e.to_string())?;
    let png = scratch.join(format!("shot-{}.png", std::process::id()));
    let jpg = png.with_extension("jpg");
    let _ = std::fs::remove_file(&png);
    let path = png.to_str().ok_or("unusable folder name")?.to_string();
    let args: Vec<String> = if app.is_empty() {
        vec!["screenshot".into(), path, "--screen".into(), "0".into()]
    } else {
        allowed(app, scratch)?;
        vec!["screenshot".into(), path, "--app".into(), app.into()]
    };
    let result = run(&args, scratch).and_then(|_| {
        // Models take a modest JPEG, not a large PNG.
        let status = if HERE == System::Mac {
            Command::new("/usr/bin/sips").args(["-s", "format", "jpeg", "-Z", "1568"]).arg(&png).arg("--out").arg(&jpg).stdout(Stdio::null()).status()
        } else {
            Command::new("/usr/bin/convert").arg(&png).args(["-resize", "1568x1568>", "-quality", "85"]).arg(&jpg).status()
        };
        if !status.is_ok_and(|s| s.success()) {
            return Err("the picture could not be converted".into());
        }
        std::fs::read(&jpg).map_err(|e| e.to_string())
    });
    // Nothing of the screen is left on disk.
    let _ = std::fs::remove_file(&png);
    let _ = std::fs::remove_file(&jpg);
    result
}

/// Do one thing you approved. The line is parsed again here, whatever was checked before, and it
/// is refused unless the app it reaches may still be used. `app` is the app a ref came from.
pub fn act(line: &str, app: &str, scratch: &Path) -> Result<String, String> {
    let args = parse(line)?;
    let named = args.iter().position(|a| a == "--app").and_then(|i| args.get(i + 1)).map_or(app, String::as_str);
    match args[0].as_str() {
        "screenshot" => return Err("a picture is taken with `shot`".into()),
        "list-apps" | "list-windows" | "launch" => {}
        _ => allowed(named, scratch)?,
    }
    let data = run(&args, scratch)?;
    Ok(data.to_string().chars().take(2_000).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_commands_are_rebuilt() {
        assert_eq!(parse("agent-desktop click @s8f3k2p9:e8").unwrap(), ["click", "@s8f3k2p9:e8"]);
        assert_eq!(parse("type @abc:e1 \"hello \\\"you\\\"\"").unwrap(), ["type", "@abc:e1", "hello \"you\""]);
        assert_eq!(parse_for("press cmd+s --app 'Text Edit'", System::Mac).unwrap(), ["press", "cmd+s", "--app", "Text Edit"]);
        assert_eq!(parse("type @abc:e1 '$(rm -rf ~); `id`'").unwrap()[2], "$(rm -rf ~); `id`");
        assert_eq!(parse("snapshot --app Finder -i").unwrap(), ["snapshot", "--app", "Finder", "-i"]);
        assert_eq!(parse_for("launch Safari", System::Mac).unwrap(), ["launch", "Safari"]);
        assert_eq!(parse("screenshot --app Finder").unwrap(), ["screenshot", "--app", "Finder"]);
        let click = parse("click @abc:e1").unwrap();
        assert!(fits(&click, "editor", &["@abc:e1"]).is_ok() && fits(&click, "editor", &["@abc:e2"]).is_err());
        assert!(fits(&parse_for("press cmd+w --app Safari", System::Mac).unwrap(), "Notes", &[]).is_err());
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
            "double-click @abc:e1", "",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn phantom_terminals_and_system_shortcuts_are_never_used() {
        for system in [System::Linux, System::Mac] {
            for bad in [
                "snapshot --app Phantom", "press return --app ctfdeck", "press return --app Terminal", "snapshot --app claude",
                "focus-window --app qterminal", "press return", "press return --window-id w-1", "screenshot", "snapshot",
                "screenshot /tmp/x.png --app Finder", "screenshot --app Finder --screen 0", "screenshot --app Finder --trace /tmp/t",
                "snapshot --app gnome-terminal-", "launch Terminal", "launch Phantom",
            ] {
                assert!(parse_for(bad, system).is_err(), "{system:?} {bad}");
            }
        }
        for bad in ["press return --app mousepad", "press ctrl+s --app mousepad", "launch mousepad"] {
            assert!(parse_for(bad, System::Linux).is_err(), "{bad}");
        }
        assert!(parse_for("press cmd+s --app TextEdit", System::Mac).is_ok());
        assert!(own_family().contains(&u64::from(std::process::id())));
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
