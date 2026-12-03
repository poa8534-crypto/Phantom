//! Running the agents and carrying out approved experiments.

use crate::{Emit, Service, lock, text};
use deck_bridge::investigate::{self, Applied, Role};
use deck_core::{Result, danger};
use deck_core::llm::Provider;
use deck_core::store::Challenge;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const AUTO_STEPS: usize = 8;
const AUTO_TIME: Duration = Duration::from_secs(20 * 60);
/// A step nobody is watching may not hold up the whole run.
const AUTO_STEP_TIME: Duration = Duration::from_secs(2 * 60);
/// A step you approved may be a long scan or crack, so it gets longer.
const STEP_TIME: Duration = Duration::from_secs(10 * 60);

impl Service {
    /// Keep why a model call failed, so it shows in the challenge's timeline.
    pub(crate) fn note_failure(&self, challenge: i64, actor: &str, model: Provider, why: &str) -> Result<()> {
        let action = if why == "stopped" { "stopped" } else { "failed" };
        let detail = format!("{}: {}", model.name(), deck_core::memory::shorten(why, 500));
        lock(&self.deck).store.audit(challenge, actor, action, &detail)
    }

    /// One agent: ask its model, check the reply and apply it.
    fn agent(&self, id: &str, role: Role, emit: &Emit) -> Result<Applied> {
        let (challenge, provider) = {
            let deck = lock(&self.deck);
            let c = deck_bridge::challenge(&deck, id)?;
            let provider = investigate::model_for(&deck, &c, role)?;
            (c, provider)
        };
        let note = |model: Provider, state: &str, note: String| {
            emit("agent", json!({"id": id, "role": role.name(), "model": model.name(), "state": state, "note": note}));
        };
        note(provider, "thinking", String::new());
        let mut result = self.work(&challenge, role, provider);
        // A turn spent only asking for a guide gets one more, with the guide.
        if result.as_ref().is_ok_and(|d| d.experiments.is_empty() && d.guide.is_some()) {
            result = self.cancelled().and_then(|()| self.work(&challenge, role, provider));
        }
        // Inkling is the default; if it cannot answer, Qwen gets one try before
        // giving up, so one model's trouble does not stop the whole challenge.
        let mut used = provider;
        if result.is_err() && provider == Provider::Inkling && self.cancelled().is_ok() {
            let why = result.as_ref().unwrap_err().to_string();
            let _ = self.note_failure(challenge.id, role.name(), provider, &why);
            note(provider, "failed", format!("{why}; trying Qwen instead"));
            used = Provider::Qwen;
            note(used, "thinking", String::new());
            result = self.work(&challenge, role, used);
        }
        match result {
            Ok(done) => {
                note(used, "done", format!("{} recorded, {} refused", done.accepted, done.refused.len()));
                Ok(done)
            }
            Err(e) => {
                // A failure to write the note must not hide the real error.
                let _ = self.note_failure(challenge.id, role.name(), used, &e.to_string());
                note(used, "failed", e.to_string());
                Err(e)
            }
        }
    }

    fn work(&self, challenge: &Challenge, role: Role, provider: Provider) -> Result<Applied> {
        let mut request = investigate::request(&lock(&self.deck), challenge, role, provider)?;
        request.cancel = self.stop.clone();
        let mut problem = None;
        // A reply that cannot be read gets one more try.
        for _ in 0..2 {
            let reply = self.ask_model(provider, &request, &mut |_| {})?;
            let applied = investigate::apply(&lock(&self.deck), challenge, role, &reply);
            match applied {
                Ok(done) => return Ok(done),
                Err(e) => {
                    request.prompt.push_str(&format!("\nYour last reply could not be used ({e}). Reply with the JSON object only.\n"));
                    problem = Some(e);
                }
            }
        }
        let problem = problem.expect("two attempts failed");
        Err(format!("the {} could not produce a usable answer: {problem}", role.name()).into())
    }

    fn cancelled(&self) -> Result<()> {
        if self.stop.load(Ordering::SeqCst) {
            Err("stopped".into())
        } else {
            Ok(())
        }
    }

    /// analyst, then planner, then operator.
    fn think(&self, id: &str, emit: &Emit) -> Result<Vec<String>> {
        {
            let deck = lock(&self.deck);
            let c = deck_bridge::challenge(&deck, id)?;
            investigate::first_look(&deck, &c)?;
        }
        emit("challenge", self.view(id)?);
        let mut refused = Vec::new();
        for role in [Role::Analyst, Role::Planner, Role::Operator] {
            self.cancelled()?;
            // One agent failing must not lose what the others found.
            match self.agent(id, role, emit) {
                Ok(done) => refused.extend(done.refused),
                Err(e) if role != Role::Operator => refused.push(e.to_string()),
                Err(e) => return Err(e),
            }
            emit("challenge", self.view(id)?);
        }
        Ok(refused)
    }

    pub(crate) fn investigate(&self, args: &Value, emit: &Emit) -> Result<Value> {
        let _turn = self.claim()?;
        self.stop.store(false, Ordering::SeqCst);
        let id = text(args, "id")?;
        // Findings you picked to follow up on: they go into the operator's next prompt, and only the next.
        let focus: Vec<String> = args["focus"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_i64()).take(6).map(|n| n.to_string()).collect())
            .unwrap_or_default();
        lock(&self.deck).store.set_setting(&format!("focus.{id}"), &focus.join(","))?;
        self.read_target_page(id);
        let refused = match args["role"].as_str().and_then(Role::parse) {
            Some(role) => self.agent(id, role, emit)?.refused,
            None => self.think(id, emit)?,
        };
        Ok(json!({"challenge": self.view(id)?, "refused": refused}))
    }

    /// When a challenge has just been solved, make the solve report (default on; setting `solve_report` = 0 turns it
    /// off). Once per solution, only on success, never allowed to disturb the run it follows.
    pub(crate) fn maybe_solve_report(&self, id: &str, emit: &Emit) {
        let _ = self.try_solve_report(id, emit);
    }

    fn try_solve_report(&self, id: &str, emit: &Emit) -> Result<()> {
        use deck_bridge::solved;
        let (c, flags, key) = {
            let deck = lock(&self.deck);
            if deck.store.setting("solve_report")?.as_deref() == Some("0") {
                return Ok(());
            }
            let c = deck_bridge::challenge(&deck, id)?;
            let flags = solved::solved_flags(&deck, &c)?;
            if flags.is_empty() {
                return Ok(());
            }
            let key = solved::solution_key(&flags);
            if deck.store.setting(&format!("solved_report.{}", c.id))?.as_deref() == Some(key.as_str()) {
                return Ok(()); // already made for exactly these flags
            }
            (c, flags, key)
        };
        // Pictures of the Phantom window at the moment of the solve (a failure only means a report without them).
        let mut shots = Vec::new();
        let screen = lock(&self.deck).paths.screen();
        // (Tests set CTFDECK_NO_SCREENSHOTS so they never photograph the real desktop.)
        let windows = if std::env::var_os("CTFDECK_NO_SCREENSHOTS").is_some() { Err("off".into()) } else { screen.windows() };
        if let Ok(windows) = windows {
            if let Some(w) = windows.iter().find(|w| w.title.contains("Phantom") && !w.title.contains("Voice")) {
                if let Ok(jpeg) = screen.capture(w.id) {
                    shots.push(deck_bridge::solved::Shot { caption: format!("The Phantom window when the flag was found ({})", flags[0].1), jpeg });
                }
            }
        }
        let name = {
            let deck = lock(&self.deck);
            let page = solved::html(&deck, &c, &shots)?;
            let name = deck_bridge::report::make_from(&deck, &c, &page, &format!("solved-{}", deck_bridge::report::stamp()))?;
            deck.store.set_setting(&format!("solved_report.{}", c.id), &key)?;
            deck.store.audit(c.id, "phantom", "made a solve report", &name)?;
            name
        };
        emit("solved_report", json!({"id": id, "name": name, "flags": flags.iter().map(|(v, _)| v.clone()).collect::<Vec<_>>()}));
        Ok(())
    }

    /// A page that may describe the task is fetched and recorded before the agents start, so they read what it says
    /// (a plain site under test is left to the scan). One request, checked against the scope like any other.
    pub(crate) fn read_target_page(&self, id: &str) {
        let url = {
            let deck = lock(&self.deck);
            let Ok(c) = deck_bridge::challenge(&deck, id) else { return };
            let has_page = deck.store.evidence(c.id, "http").map(|e| !e.is_empty()).unwrap_or(true);
            if !deck_core::urlrole::is_web(&c) || deck_core::urlrole::url_role(&c) == deck_core::urlrole::UrlRole::Site || has_page {
                return;
            }
            c.target.clone()
        };
        let _ = self.fetch(id, &url); // a failure leaves the agents to propose reading it themselves
    }

    /// Run one stored experiment that is already marked approved.
    fn carry_out(&self, id: &str, number: i64, isolated: bool, limit: Duration, emit: &Emit) -> Result<()> {
        let proposal = {
            let deck = lock(&self.deck);
            let c = deck_bridge::challenge(&deck, id)?;
            let found = deck.store.proposals(c.id)?.into_iter().find(|p| p.id == number);
            let proposal = found.ok_or("no such step")?;
            if !proposal.script.is_empty() {
                // The file written is exactly the text that was shown.
                let name = proposal.args.first().ok_or("the script has no file name")?;
                std::fs::write(deck.work_folder(c.id)?.join(name), &proposal.script)?;
            }
            proposal
        };
        // The command comes from the database, never from the caller.
        let result = match self.run_tool(id, &proposal.program, &proposal.args, isolated, Some(limit), emit) {
            Ok((run, message)) => {
                lock(&self.deck).store.set_proposal_run(number, run)?;
                message
            }
            Err(e) => format!("Could not run: {e}"),
        };
        lock(&self.deck).store.set_proposal_result(number, &result)?;
        Ok(())
    }

    fn mark(&self, id: &str, number: i64, status: &str) -> Result<()> {
        let challenge: i64 = id.parse()?;
        let deck = lock(&self.deck);
        let p = deck.store.decide_proposal(challenge, number, status)?;
        deck.store.audit(challenge, "you", status, &format!("{} {}", p.program, p.args.join(" ")))
    }

    pub(crate) fn decide(&self, args: &Value, emit: &Emit) -> Result<Value> {
        let _turn = self.claim()?;
        let id = text(args, "id")?;
        let number: i64 = text(args, "approval")?.parse()?;
        let approve = args["approve"].as_bool().ok_or("missing `approve`")?;
        self.stop.store(false, Ordering::SeqCst);
        let desktop = {
            let deck = lock(&self.deck);
            let c = deck_bridge::challenge(&deck, id)?;
            deck.store.proposals(c.id)?.into_iter().find(|p| p.id == number && p.program == crate::desktop::PROGRAM)
        };
        if let Some(p) = desktop {
            self.mark(id, number, if approve { "approved" } else { "rejected" })?;
            match (approve, &p.args[..]) {
                (true, [app, line]) => self.desktop_carry_out(id, number, app, line)?,
                _ => lock(&self.deck).store.set_proposal_result(number, "Not run.")?,
            }
            return self.view(id);
        }
        // Checked before the card is marked, so a refusal leaves it waiting for you.
        if approve {
            let deck = lock(&self.deck);
            let c = deck_bridge::challenge(&deck, id)?;
            let p = deck.store.proposals(c.id)?.into_iter().find(|p| p.id == number).ok_or("no such command")?;
            let isolated = args["isolated"].as_bool().unwrap_or(p.program.starts_with("./") || !p.script.is_empty());
            if let Some(why) = danger::needed(&p.program, &p.args, &p.script, isolated)
                && !danger::confirmed(args["confirm"].as_str().unwrap_or(""))
            {
                return Err(format!("{why} Type the word confirmed to run it.").into());
            }
            if !isolated {
                let folder = deck.work_folder(c.id)?;
                let words = deck_bridge::command_words(&p.program, &p.args, &p.script);
                deck_core::verify::check(&deck.store, &c, &words, Some(&folder), &deck_core::deck::today())?;
            }
        }
        self.mark(id, number, if approve { "approved" } else { "rejected" })?;
        if approve {
            let default = {
                let deck = lock(&self.deck);
                let proposals = deck.store.proposals(id.parse()?)?;
                // Challenge programs run isolated unless you choose otherwise.
                proposals.iter().any(|p| p.id == number && (p.program.starts_with("./") || !p.script.is_empty()))
            };
            self.carry_out(id, number, args["isolated"].as_bool().unwrap_or(default), STEP_TIME, emit)?;
        } else {
            lock(&self.deck).store.set_proposal_result(number, "Not run.")?;
        }
        self.view(id)
    }

    /// Guided mode: run every waiting step that only reads.
    pub(crate) fn approve_read_only(&self, args: &Value, emit: &Emit) -> Result<Value> {
        let _turn = self.claim()?;
        let id = text(args, "id")?;
        self.stop.store(false, Ordering::SeqCst);
        let waiting: Vec<i64> = {
            let deck = lock(&self.deck);
            let c = deck_bridge::challenge(&deck, id)?;
            if c.mode == "assisted" {
                return Err("switch to guided mode to approve several steps at once".into());
            }
            deck.store
                .proposals(c.id)?
                .into_iter()
                .filter(|p| p.status == "pending" && p.script.is_empty() && investigate::read_only(&p.program, &p.args))
                .filter(|p| p.program != crate::desktop::PROGRAM)
                .filter(|p| danger::reason(&p.program, &p.args, &p.script).is_none())
                .map(|p| p.id)
                .collect()
        };
        for number in waiting {
            self.cancelled()?;
            self.mark(id, number, "approved")?;
            self.carry_out(id, number, false, STEP_TIME, emit)?;
            emit("challenge", self.view(id)?);
        }
        self.view(id)
    }

    /// One click on "approve all": every waiting step that needs no typed word, run one after another. A step
    /// Phantom judges as guessing, flooding or destructive is left for you to confirm by hand. Scope and
    /// target verification are checked again as each one runs.
    pub(crate) fn approve_batch(&self, args: &Value, emit: &Emit) -> Result<Value> {
        let _turn = self.claim()?;
        let id = text(args, "id")?;
        self.stop.store(false, Ordering::SeqCst);
        let waiting: Vec<i64> = {
            let deck = lock(&self.deck);
            let c = deck_bridge::challenge(&deck, id)?;
            deck.store
                .proposals(c.id)?
                .into_iter()
                .filter(|p| p.status == "pending" && p.script.is_empty() && p.program != crate::desktop::PROGRAM)
                .filter(|p| danger::reason(&p.program, &p.args, &p.script).is_none())
                .map(|p| p.id)
                .collect()
        };
        for number in waiting {
            self.cancelled()?;
            self.mark(id, number, "approved")?;
            self.carry_out(id, number, false, STEP_TIME, emit)?;
            emit("challenge", self.view(id)?);
        }
        self.view(id)
    }

    /// Autonomous lab mode: agents think and act on their own, but every command
    /// runs isolated, with no network and nothing but the challenge folder.
    pub(crate) fn autonomous(&self, args: &Value, emit: &Emit) -> Result<Value> {
        let _turn = self.claim()?;
        let id = text(args, "id")?;
        self.stop.store(false, Ordering::SeqCst);
        {
            let deck = lock(&self.deck);
            let c = deck_bridge::challenge(&deck, id)?;
            if c.mode != "autonomous" || c.kind != "ctf" {
                return Err("set this CTF challenge to autonomous lab mode first".into());
            }
            deck.store.audit(c.id, "autonomous", "started", "all commands isolated, no network")?;
        }
        let started = Instant::now();
        let mut ran = 0;
        let why = 'run: loop {
            if self.stop.load(Ordering::SeqCst) {
                break "stopped by you";
            }
            if started.elapsed() > AUTO_TIME {
                break "time limit reached";
            }
            self.think(id, emit)?;
            let (waiting, found) = {
                let deck = lock(&self.deck);
                let c = deck_bridge::challenge(&deck, id)?;
                let waiting: Vec<i64> =
                    deck.store
                        .proposals(c.id)?
                        .into_iter()
                        .filter(|p| p.status == "pending" && p.message_id == 0 && p.program != crate::desktop::PROGRAM)
                        // These wait for you to type the word; nothing runs them unattended.
                        .filter(|p| danger::needed(&p.program, &p.args, &p.script, true).is_none())
                        .map(|p| p.id)
                        .collect();
                (waiting, !deck.store.flags(c.id)?.is_empty())
            };
            if found {
                break "a possible flag was found; check it";
            }
            if waiting.is_empty() {
                let held = lock(&self.deck)
                    .store
                    .proposals(id.parse()?)?
                    .iter()
                    .any(|p| p.status == "pending" && p.message_id == 0 && danger::needed(&p.program, &p.args, &p.script, true).is_some());
                if held {
                    break "a step waits for you to type confirmed";
                }
                break "the agents had no new step";
            }
            for number in waiting {
                if ran >= AUTO_STEPS {
                    break 'run "step limit reached";
                }
                if self.stop.load(Ordering::SeqCst) {
                    break 'run "stopped by you";
                }
                self.mark(id, number, "approved")?;
                self.carry_out(id, number, true, AUTO_STEP_TIME, emit)?;
                ran += 1;
                emit("challenge", self.view(id)?);
            }
        };
        lock(&self.deck).store.audit(id.parse()?, "autonomous", "ended", &format!("{why}; {ran} commands"))?;
        Ok(json!({"challenge": self.view(id)?, "reason": why, "ran": ran}))
    }

    /// A writeup, from the record alone or written by the writer agent.
    pub(crate) fn writeup(&self, args: &Value) -> Result<Value> {
        let id = text(args, "id")?;
        let challenge = deck_bridge::challenge(&lock(&self.deck), id)?;
        let markdown = if args["model"] == true {
            let _turn = self.claim()?;
            self.stop.store(false, Ordering::SeqCst);
            let provider: Provider = investigate::model_for(&lock(&self.deck), &challenge, Role::Writer)?;
            let mut request = investigate::request(&lock(&self.deck), &challenge, Role::Writer, provider)?;
            request.cancel = self.stop.clone();
            let facts = investigate::plain_writeup(&lock(&self.deck), &challenge)?;
            request.prompt = format!("{}\n\n## Full record\n{}", request.prompt, deck_core::memory::shorten(&facts, 12_000));
            let reply = self
                .ask_model(provider, &request, &mut |_| {})
                .inspect_err(|e| {
                    let _ = self.note_failure(challenge.id, Role::Writer.name(), provider, &e.to_string());
                })?;
            // The checked record follows, so claims can be compared with it.
            format!("{reply}\n\n---\n\n## Appendix: recorded facts\n\n{facts}")
        } else {
            investigate::plain_writeup(&lock(&self.deck), &challenge)?
        };
        let file = lock(&self.deck).work_folder(challenge.id)?.join("writeup.md");
        std::fs::write(&file, &markdown)?;
        Ok(json!({"markdown": markdown, "file": file.to_string_lossy()}))
    }
}
