//! `deck`: the whole backend from a terminal, until the new interface exists.

use deck_core::deck::{Deck, Paths, ask};
use deck_core::llm::Provider;
use deck_core::runner::{Cleaner, clean};
use deck_core::store::Challenge;
use deck_core::{Result, assistant, kits, process};
use std::io::{BufRead, Write};

const HELP: &str = "deck <command>
  doctor                          check models, screen capture and category tools
  tools [words]                   search the tool list
  challenge [name [category [statement]]]   list, or create/update one
  run <challenge> [--fresh] <program> [args]
  history <challenge>             recent runs and flags
  note <challenge> <text>
  ask <challenge> [--model claude|inkling|qwen] [--window ID] <question>
  windows                         list windows that can be captured
  shot <window-id> <file.jpg>
  clear-cache";

fn main() {
    process::stop_children_on_signals();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = command(&args) {
        eprintln!("deck: {}", clean(&e.to_string()));
        std::process::exit(1);
    }
}

fn find(deck: &Deck, name: Option<&String>) -> Result<Challenge> {
    let name = name.ok_or("name the challenge")?;
    let found = deck.store.challenge(name)?;
    found.ok_or_else(|| format!("no challenge `{name}`; create it with `deck challenge {name}`").into())
}

/// Ask a yes/no question. Anything but `y` means no, including a closed input.
fn confirm(question: &str) -> Result<bool> {
    process::discard_typed_input();
    print!("{question} [y/N] ");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(line.trim().eq_ignore_ascii_case("y"))
}

fn run(deck: &Deck, challenge: &Challenge, program: &str, args: &[String], fresh: bool) -> Result<()> {
    let job = deck.execute(challenge, program, args, fresh, || {})?;
    let (done, found) = job.wait(deck, &mut |t| print!("{t}"))?;
    let code = done.exit_code.map_or("stopped".into(), |c| format!("exit {c}"));
    println!("\n[run {}: {code}{}]", done.run, if done.cached { ", from cache" } else { "" });
    for flag in found {
        println!("possible flag: {flag}");
    }
    Ok(())
}

fn command(args: &[String]) -> Result<()> {
    let Some(name) = args.first() else {
        println!("{HELP}");
        return Ok(());
    };
    let rest = &args[1..];
    let deck = Deck::open(Paths::system()?)?;
    match name.as_str() {
        "doctor" => doctor(&deck),
        "tools" => {
            let registry = deck.registry();
            for i in registry.search(&rest.join(" "), None) {
                println!("{:28} {}", registry.tools[i].name, registry.tools[i].description);
            }
        }
        "challenge" => match rest.first() {
            None => {
                for c in deck.store.challenges()? {
                    println!("{}\t{}", c.name, c.category);
                }
            }
            Some(n) => {
                let c = deck.store.save_challenge(
                    n,
                    rest.get(1).map_or("", String::as_str),
                    &rest.get(2..).unwrap_or_default().join(" "),
                )?;
                println!("saved `{}`", c.name);
            }
        },
        "run" => {
            let c = find(&deck, rest.first())?;
            let fresh = rest.get(1).is_some_and(|a| a == "--fresh");
            let words = rest.get(1 + usize::from(fresh)..).unwrap_or_default();
            let program = words.first().ok_or("name the program to run")?;
            run(&deck, &c, program, &words[1..], fresh)?;
        }
        "history" => {
            let c = find(&deck, rest.first())?;
            for r in deck.store.runs(c.id, 20)?.iter().rev() {
                println!("{:4}  {:>6} ms  {}  {}", r.id, r.duration_ms,
                    r.exit_code.map_or("-".into(), |c| c.to_string()), clean(&r.command));
            }
            for (flag, source) in deck.store.flags(c.id)? {
                println!("flag? {flag}  ({source})");
            }
        }
        "note" => {
            let c = find(&deck, rest.first())?;
            if rest.len() < 2 {
                return Err("write the note".into());
            }
            deck.store.add_note(c.id, &rest[1..].join(" "))?;
        }
        "ask" => ask_command(&deck, rest)?,
        "windows" => {
            for w in deck.paths.screen().windows()? {
                println!("{}\t{}\t{}", w.id, clean(&w.application), clean(&w.title));
            }
        }
        "shot" => {
            let id = rest.first().ok_or("give a window id from `deck windows`")?.parse()?;
            let file = rest.get(1).ok_or("give the file to save")?;
            std::fs::write(file, deck.paths.screen().capture(id)?)?;
            println!("saved {file}");
        }
        "clear-cache" => println!("removed {} entries", deck.store.clear_cache()?),
        _ => println!("{HELP}"),
    }
    Ok(())
}

fn ask_command(deck: &Deck, rest: &[String]) -> Result<()> {
    let challenge = find(deck, rest.first())?;
    let mut provider = Provider::Claude;
    let mut window = None;
    let mut words = rest[1..].iter();
    let mut question = Vec::new();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--model" if question.is_empty() => {
                let name = words.next().ok_or("name a model")?;
                provider = Provider::parse(name).ok_or("models: claude, inkling, qwen")?;
            }
            "--window" if question.is_empty() => {
                window = Some(words.next().ok_or("give a window id")?.parse::<u32>()?);
            }
            _ => question.push(word.as_str()),
        }
    }
    if question.is_empty() {
        return Err("ask a question".into());
    }
    let question = question.join(" ");

    let image = match window {
        None => None,
        Some(id) => {
            let jpeg = deck.paths.screen().capture(id)?;
            let preview = deck.paths.data.join("last-capture.jpg");
            std::fs::write(&preview, &jpeg)?;
            println!("Screenshot saved to {}. Open it and check it.", preview.display());
            let to = if provider.is_local() { "the local model" } else { "Anthropic" };
            if !confirm(&format!("Send it to {to}?"))? {
                return Ok(());
            }
            Some(jpeg)
        }
    };

    let request = deck.request(&challenge, provider, &question, image)?;
    eprintln!("asking {}...", provider.name());
    let mut cleaner = Cleaner::default();
    let reply = ask(&deck.paths, provider, &request, &mut |t| {
        print!("{}", cleaner.push(t.as_bytes()));
        let _ = std::io::stdout().flush();
    })?;
    println!();
    deck.record_reply(&challenge, provider, &question, &reply)?;

    match assistant::proposal(&reply) {
        None => {}
        Some(Err(why)) => println!("\nThe suggested command is not offered: {why}."),
        Some(Ok(p)) => {
            if let Some(warning) = p.warning() {
                println!("\nWarning: {warning}");
            }
            if confirm(&format!("\nRun this?  {}", p.command()))? {
                run(deck, &challenge, &p.program, &p.args, false)?;
            }
        }
    }
    Ok(())
}

fn doctor(deck: &Deck) {
    let mark = |ok: bool| if ok { "ok     " } else { "MISSING" };
    println!("Models");
    println!("  {} claude", mark(kits::which("claude").is_some()));
    for provider in Provider::ALL {
        if let Some(m) = deck.paths.local_model(provider) {
            let state = if m.healthy() { " (running)" } else { "" };
            println!("  {} {}{state}", mark(m.server.is_file() && m.key_file.is_file()), provider.name());
        }
    }
    println!("Screen capture");
    match deck.paths.screen().windows() {
        Ok(w) => println!("  ok      {} windows visible", w.len()),
        Err(e) => println!("  MISSING {e}"),
    }
    println!("Category tools");
    let mut packages = std::collections::BTreeSet::new();
    for kit in kits::KITS {
        let missing: Vec<_> = kit.tools.iter().filter(|n| !kits::installed(n)).collect();
        println!("  {:10} {}/{} ready{}", kit.category, kit.tools.len() - missing.len(), kit.tools.len(),
            if missing.is_empty() { String::new() } else {
                format!(", missing: {}", missing.iter().map(|n| n.name).collect::<Vec<_>>().join(" "))
            });
        packages.extend(missing.iter().map(|n| n.package).filter(|p| !p.is_empty()));
    }
    if !packages.is_empty() {
        println!("Install the missing Kali packages with:\n  sudo apt install {}",
            packages.into_iter().collect::<Vec<_>>().join(" "));
    }
}
