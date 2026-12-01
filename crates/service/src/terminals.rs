//! Interactive terminals, one or more per challenge. Reading is by short waits,
//! so the same calls work here and from a connected laptop.

use crate::{Service, lock, text};
use base64::Engine;
use deck_core::pty::Terminal;
use deck_core::{Result, sandbox};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

const MAX_OPEN: usize = 12;

pub(crate) struct Session {
    pub number: u64,
    pub challenge: i64,
    pub name: String,
    pub terminal: Arc<Terminal>,
}

impl Service {
    fn session(&self, args: &Value) -> Result<Arc<Terminal>> {
        let number = args["term"].as_u64().ok_or("missing `term`")?;
        let sessions = lock(&self.terminals);
        let found = sessions.iter().find(|s| s.number == number);
        Ok(found.ok_or("that terminal is closed")?.terminal.clone())
    }

    pub(crate) fn terminal_call(&self, command: &str, args: &Value, local: bool) -> Result<Value> {
        // A terminal is full control of this machine.
        if !local && !self.remote_terminal.load(Ordering::SeqCst) {
            return Err("terminals are not allowed from other machines; the host can switch that on".into());
        }
        match command {
            "term_open" => {
                let isolated = args["isolated"] == true;
                let id = text(args, "id")?;
                let (folder, challenge) = {
                    let deck = lock(&self.deck);
                    let c = deck_bridge::challenge(&deck, id)?;
                    // Scope cannot be enforced inside a shell, but authorisation can be required.
                    if c.kind == "engagement" && !isolated {
                        deck_core::scope::check(&c, &[], &deck_core::deck::today())?;
                    }
                    deck.store.audit(c.id, if local { "you" } else { "remote" }, "opened terminal",
                        if isolated { "isolated" } else { "full access" })?;
                    (deck.work_folder(c.id)?, c.id)
                };
                let shell = std::env::var("SHELL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/bin/bash".into());
                let (program, program_args) = if isolated {
                    ("bwrap".to_string(), sandbox::command(&folder, "/bin/bash", &["--norc".into(), "-i".into()]))
                } else {
                    (shell, Vec::new())
                };
                // `--new-session` would take the shell away from its terminal.
                let program_args: Vec<String> = program_args.into_iter().filter(|a| a != "--new-session").collect();
                let mut sessions = lock(&self.terminals);
                if sessions.len() >= MAX_OPEN {
                    return Err("close a terminal first".into());
                }
                let columns = args["columns"].as_u64().unwrap_or(100).clamp(20, 500) as u16;
                let rows = args["rows"].as_u64().unwrap_or(30).clamp(5, 200) as u16;
                let terminal = Arc::new(Terminal::open(&program, &program_args, &folder, columns, rows)?);
                let number = self.next_terminal.fetch_add(1, Ordering::SeqCst) + 1;
                let name = format!("{}{number}", if isolated { "isolated " } else { "shell " });
                sessions.push(Session { number, challenge, name: name.clone(), terminal });
                Ok(json!({"term": number, "name": name}))
            }
            "term_list" => {
                let challenge: i64 = text(args, "id")?.parse()?;
                Ok(lock(&self.terminals)
                    .iter()
                    .filter(|s| s.challenge == challenge)
                    .map(|s| json!({"term": s.number, "name": s.name}))
                    .collect())
            }
            "term_read" => {
                let (bytes, closed) = self.session(args)?.read(Duration::from_millis(400));
                Ok(json!({"data": base64::engine::general_purpose::STANDARD.encode(bytes), "closed": closed}))
            }
            "term_write" => {
                let data = text(args, "data")?;
                if data.len() > 200_000 {
                    return Err("too much input at once".into());
                }
                self.session(args)?.write(data.as_bytes())?;
                Ok(Value::Null)
            }
            "term_resize" => {
                let columns = args["columns"].as_u64().unwrap_or(100).clamp(20, 500) as u16;
                let rows = args["rows"].as_u64().unwrap_or(30).clamp(5, 200) as u16;
                self.session(args)?.resize(columns, rows);
                Ok(Value::Null)
            }
            "term_close" => {
                let number = args["term"].as_u64().ok_or("missing `term`")?;
                lock(&self.terminals).retain(|s| s.number != number);
                Ok(Value::Null)
            }
            _ => Err("that action is not available".into()),
        }
    }
}
