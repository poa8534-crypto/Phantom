//! Every action of the app, by name. The window calls it directly; a laptop
//! calls the same actions on another machine through `remote`.

mod agents;
mod desktop;
pub mod auth;
pub mod guard;
pub mod remote;
mod terminals;

use base64::Engine;
use deck_bridge as bridge;
use deck_core::deck::{Deck, Paths, check_other_local};
use deck_core::llm::{self, Keeper, Provider, Request};
use deck_core::{Result, kits};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Largest file a connected machine may send.
pub const MAX_UPLOAD: usize = 64 * 1024 * 1024;

/// Receives progress: an event name and its data.
pub type Emit<'a> = dyn Fn(&str, Value) + 'a;

pub struct Service {
    deck: Mutex<Deck>,
    /// The loaded local model, kept between questions.
    model: Mutex<Keeper>,
    /// The local model at work, for `status` while `model` is locked by a reply.
    answering: Mutex<Option<Provider>>,
    /// One question or tool at a time, whoever asked.
    busy: Mutex<()>,
    /// Stops the running tool or model reply.
    stop: Arc<AtomicBool>,
    /// Cancels only the reply being written, never a tool: for a person cutting in while it is spoken.
    reply_cancel: Mutex<Option<Arc<AtomicBool>>>,
    terminals: Mutex<Vec<terminals::Session>>,
    next_terminal: AtomicU64,
    /// Whether connected machines may open terminals here.
    pub remote_terminal: AtomicBool,
    /// The app lock; see `auth`.
    auth: Arc<auth::Auth>,
    /// What of this desktop waits to go with the next question.
    attached: Mutex<Option<desktop::Attached>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    args[key].as_str().ok_or_else(|| format!("missing `{key}`").into())
}

/// A file name that cannot leave the folder it is put in.
fn safe_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    let clean: String = base
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || ".-_".contains(c) { c } else { '_' })
        .take(100)
        .collect();
    let clean = clean.trim_start_matches(['.', '-']);
    if clean.is_empty() { "file".into() } else { clean.into() }
}

fn http_request(args: &Value) -> Result<bridge::web::HttpRequest> {
    Ok(bridge::web::HttpRequest {
        method: text(args, "method")?.to_string(),
        url: text(args, "url")?.trim().to_string(),
        headers: args["headers"].as_str().unwrap_or("").to_string(),
        body: args["body"].as_str().unwrap_or("").to_string(),
        follow: args["follow"] == true,
        insecure: args["insecure"] == true,
    })
}

impl Service {
    /// Opens locked: nothing runs until the passphrase is given (or set, on first run).
    pub fn open(paths: Paths) -> Result<Self> {
        let auth = Arc::new(auth::Auth::open(paths.home.join(".config/ctfdeck"), paths.data.clone()));
        Ok(Self {
            auth,
            deck: Mutex::new(Deck::open(paths)?),
            model: Mutex::new(Keeper::new()),
            answering: Mutex::default(),
            busy: Mutex::new(()),
            stop: Arc::default(),
            reply_cancel: Mutex::new(None),
            terminals: Mutex::default(),
            next_terminal: AtomicU64::new(0),
            remote_terminal: AtomicBool::new(false),
            attached: Mutex::default(),
        })
    }

    pub fn data_folder(&self) -> PathBuf {
        lock(&self.deck).paths.data.clone()
    }

    /// One model's attempt at a report design, with the switches the research harness turns on and off.
    pub fn design(&self, provider: Provider, facts: &Value, examples: &[Value], o: &DesignOptions) -> Result<Design> {
        let started = Instant::now();
        let local = provider != Provider::Claude;
        let mut out = Design::default();
        let mut problems: Vec<String> = Vec::new();
        let tries = if o.repair { 2 } else { 1 };
        for _ in 0..tries {
            let request = Request {
                system: bridge::report_ai::system(),
                prompt: bridge::report_ai::prompt(facts, if o.examples { examples } else { &[] }, &problems),
                image: None,
                // Claude cannot be constrained to a schema; a local server enforces it while it writes.
                schema: (local && o.schema).then(bridge::report_ai::schema),
                cancel: self.stop.clone(),
                web: false,
                model: (!local).then_some(deck_core::llm::SONNET),
            };
            let reply = self.ask_model(provider, &request, &mut |_| {})?;
            out.attempts += 1;
            out.raw.push(reply.clone());
            match bridge::report_ai::parse(&reply) {
                Ok(spec) => {
                    problems = bridge::report_ai::check(&spec, facts);
                    out.first_try_clean = out.first_try_clean.or(Some(problems.is_empty()));
                    out.spec = Some(spec);
                }
                Err(e) => {
                    problems = vec![e];
                    out.first_try_clean = out.first_try_clean.or(Some(false));
                    out.spec = None;
                }
            }
            if problems.is_empty() {
                break;
            }
        }
        out.problems = problems;
        if !out.problems.is_empty() {
            out.spec = None;
        }
        out.ms = started.elapsed().as_millis();
        Ok(out)
    }

    /// A model designs the report; this program checks it against the facts and draws it. `model` is Claude or a
    /// local model: a local one never sends anything out, so it is allowed even when the work must stay local.
    fn report_ai(&self, args: &Value) -> Result<Value> {
        let _turn = self.claim()?;
        let id = text(args, "id")?;
        let provider = args["model"].as_str().and_then(Provider::parse).unwrap_or(Provider::Claude);
        self.stop.store(false, Ordering::SeqCst);
        let (c, facts, examples) = {
            let deck = lock(&self.deck);
            let c = bridge::challenge(&deck, id)?;
            if provider == Provider::Claude && bridge::investigate::must_stay_local(&deck, &c)? {
                return Err("this work must stay on your computer: choose Qwen or Inkling as the runner, or use the standard report.".into());
            }
            let sent = if provider == Provider::Claude { "recorded facts sent to Claude" } else { "designed on this computer" };
            deck.store.audit(c.id, "you", "asked a model to design a report", sent)?;
            (c.clone(), bridge::report_ai::facts(&deck, &c)?, bridge::report_ai::examples(&deck, 2))
        };
        let design = self.design(provider, &facts, &examples, &DesignOptions::default())?;
        let deck = lock(&self.deck);
        let base = format!("report-{}", bridge::report::stamp());
        let Some(mut spec) = design.spec.clone() else {
            // The model did not deliver a usable design: the standard report is made instead, and says so.
            let name = bridge::report::make(&deck, &c)?;
            bridge::report_ai::log_score(&deck, &json!({"report": name, "mode": "fallback", "model": provider.name(), "problems": design.problems, "at": deck_core::store::now()}))?;
            return Ok(json!({"name": name, "fallback": true, "problems": design.problems, "reports": Self::report_rows(bridge::report::list(&deck, c.id)?)}));
        };
        let mut name = bridge::report::make_from(&deck, &c, &bridge::report_ai::render(&deck, &c, &spec, &facts)?, &base)?;
        // The model looks at page one of what it designed, once, and may revise.
        let folder = bridge::report::folder(&deck, c.id)?;
        let jpeg = std::process::Command::new("pdftoppm")
            .args(["-jpeg", "-r", "60", "-f", "1", "-l", "1", "-singlefile"])
            .arg(folder.join(&name))
            .arg(folder.join(format!("{base}-look")))
            .status()
            .ok()
            .filter(|s| s.success())
            .and_then(|_| std::fs::read(folder.join(format!("{base}-look.jpg"))).ok());
        let _ = std::fs::remove_file(folder.join(format!("{base}-look.jpg")));
        let mut reviewed = false;
        if let Some(jpeg) = jpeg {
            drop(deck);
            let request = Request {
                system: bridge::report_ai::system(),
                prompt: format!(
                    "{}\n## Page 1 of the report you designed is attached. Look at it. If the layout has a real problem (a missing summary, a chart that does not help, a wall of text), answer with a revised spec; if it is good, answer with the same spec.\n## Your spec\n{}\n",
                    bridge::report_ai::prompt(&facts, &[], &[]),
                    spec
                ),
                image: Some(jpeg),
                schema: (provider != Provider::Claude).then(bridge::report_ai::schema),
                cancel: self.stop.clone(),
                web: false,
                model: (provider == Provider::Claude).then_some(deck_core::llm::SONNET),
            };
            let again = self.ask_model(provider, &request, &mut |_| {});
            let deck = lock(&self.deck);
            if let Ok(reply) = again
                && let Ok(revised) = bridge::report_ai::parse(&reply)
                && revised != spec
                && bridge::report_ai::check(&revised, &facts).is_empty()
            {
                let html = bridge::report_ai::render(&deck, &c, &revised, &facts)?;
                let _ = std::fs::remove_file(folder.join(&name));
                name = bridge::report::make_from(&deck, &c, &html, &base)?;
                spec = revised;
                reviewed = true;
            }
        }
        let deck = lock(&self.deck);
        let pages = std::process::Command::new("pdfinfo").arg(folder.join(&name)).output().ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).lines().find_map(|l| l.strip_prefix("Pages:").and_then(|n| n.trim().parse().ok())))
            .unwrap_or(0);
        let score = bridge::report_ai::score(&spec, &facts, &[], pages);
        std::fs::write(folder.join(name.replace(".pdf", ".spec.json")), serde_json::to_string_pretty(&spec)?)?;
        bridge::report_ai::log_score(&deck, &json!({"report": name, "mode": "model", "model": provider.name(), "attempts": design.attempts, "revised_after_looking": reviewed, "score": score, "ms": design.ms, "at": deck_core::store::now()}))?;
        Ok(json!({"name": name, "fallback": false, "revised": reviewed, "attempts": design.attempts, "score": score, "reports": Self::report_rows(bridge::report::list(&deck, c.id)?)}))
    }

    fn report_rows(list: Vec<(String, u64, i64)>) -> Vec<Value> {
        list.into_iter().map(|(name, bytes, at)| json!({"name": name, "bytes": bytes, "at": at})).collect()
    }

    fn greet(&self, args: &Value) -> Result<Value> {
        let field = |key: &str| args[key].as_str().unwrap_or("").chars().take(60).collect::<String>();
        let (part, last, first) = (field("part"), field("last"), args["first"] == true);
        if lock(&self.deck).store.setting("offline")?.as_deref() == Some("1") {
            return Err("offline".into());
        }
        let ask = format!(
            "Time of day: {part}. First time opening the app today: {first}. {}",
            if last.is_empty() { "No earlier work.".to_string() } else { format!("Last worked on: {last}.") }
        );
        let request = Request {
            system: "You are Phantom, a calm assistant for CTF work, greeting the student as the app opens. \
                Say at most two short spoken sentences, warm and plain. If it is the first time today, greet for the time \
                of day and ask how their day was. Otherwise say welcome back. If earlier work is named, offer to continue it \
                or start something new. Never use their name, emoji or a list."
                .into(),
            prompt: ask,
            image: None,
            schema: None,
            cancel: Default::default(),
            web: false,
            model: Some(deck_core::llm::HAIKU),
        };
        let mut sink = |_: &str| {};
        let text = deck_core::llm::claude(&request, &mut sink)?;
        Ok(json!({"text": text.trim()}))
    }

    fn view(&self, id: &str) -> Result<Value> {
        bridge::view_of(&lock(&self.deck), id)
    }

    fn claim(&self) -> Result<MutexGuard<'_, ()>> {
        match self.busy.try_lock() {
            Ok(guard) => Ok(guard),
            Err(std::sync::TryLockError::Poisoned(e)) => Ok(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => {
                Err("wait for the current task to finish".into())
            }
        }
    }

    /// Send a request to Claude or the kept local model.
    pub(crate) fn ask_model(
        &self,
        provider: Provider,
        request: &Request,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<String> {
        let paths = lock(&self.deck).paths.clone();
        match paths.local_model(provider) {
            None => llm::claude(request, on_text),
            Some(local) => {
                let mut keeper = lock(&self.model);
                keeper.ensure_with(provider, &local, &request.cancel, || check_other_local(&paths, provider))?;
                *lock(&self.answering) = Some(provider);
                let reply = keeper.complete(provider, &local, request, on_text);
                *lock(&self.answering) = None;
                reply
            }
        }
    }

    /// Run one tool to the end, passing its output on as it arrives. A tool
    /// still running after `limit` is stopped; what you type has no limit.
    /// Returns the run's number and a one-line summary.
    fn run_tool(
        &self,
        id: &str,
        program: &str,
        args: &[String],
        isolated: bool,
        limit: Option<Duration>,
        emit: &Emit,
    ) -> Result<(i64, String)> {
        let mut unsent = String::new();
        let mut sent = Instant::now();
        let mut job = {
            let deck = lock(&self.deck);
            let c = bridge::challenge(&deck, id)?;
            // An isolated run has no network, so there is no target to confirm.
            if !isolated {
                let folder = deck.work_folder(c.id)?;
                let words = bridge::command_words(program, args, "");
                deck_core::verify::check(&deck.store, &c, &words, Some(&folder), &deck_core::deck::today())?;
            }
            deck.execute_with(&c, program, args, false, isolated, || {})?
        };
        let started = Instant::now();
        let mut too_slow = false;
        loop {
            too_slow |= limit.is_some_and(|l| started.elapsed() > l);
            if too_slow || self.stop.load(Ordering::Relaxed) {
                job.stop();
            }
            let (new, done) = job.poll(&lock(&self.deck), 64)?;
            unsent += &new;
            if !unsent.is_empty() && (done.is_some() || sent.elapsed() > Duration::from_millis(200)) {
                // Only the newest part: the whole output is saved with the run.
                let mut from = unsent.len().saturating_sub(8_000);
                while !unsent.is_char_boundary(from) {
                    from += 1;
                }
                emit("output", json!({"id": id, "text": &unsent[from..]}));
                unsent.clear();
                sent = Instant::now();
            }
            if let Some(done) = done {
                let code = done.exit_code.map_or("none (stopped)".into(), |c| c.to_string());
                let found = if job.found.is_empty() {
                    String::new()
                } else {
                    format!(" Possible flags: {}", job.found.join(", "))
                };
                // The agents read this, so they learn not to repeat a slow step.
                let message = match limit.filter(|_| too_slow && done.exit_code.is_none()) {
                    Some(l) => format!("Run {} was stopped after {} s: too slow, make it do less.{found}", done.run, l.as_secs()),
                    None => format!("Run {} finished with exit code {code}.{found}", done.run),
                };
                if !isolated {
                    let deck = lock(&self.deck);
                    let c = bridge::challenge(&deck, id)?;
                    if let Some(run) = deck.store.runs(c.id, 1)?.first() {
                        deck_core::verify::watch_output(&deck.store, &c, &run.preview, &deck_core::deck::today())?;
                    }
                }
                self.maybe_solve_report(id, emit); // only does anything when a flag has just solved it
                return Ok((done.run, message));
            }
            if new.is_empty() {
                std::thread::sleep(Duration::from_millis(15));
            }
        }
    }

    fn ask(&self, args: &Value, emit: &Emit) -> Result<Value> {
        let _turn = self.claim()?;
        let id = text(args, "id")?;
        let prompt = text(args, "prompt")?;
        let provider = Provider::parse(text(args, "model")?).ok_or("unknown model")?;
        let image = args["image"]
            .as_str()
            .map(|b| base64::engine::general_purpose::STANDARD.decode(b))
            .transpose()?;
        self.stop.store(false, Ordering::SeqCst);
        let tools = bridge::tool_list();
        let web = args["web"] == true;
        // A new address is asked about before anything is sent, to the site or to a model.
        if !web && bridge::take_target(&lock(&self.deck), id, prompt)? {
            return self.view(id);
        }
        if web && provider != Provider::Claude {
            return Err("web search needs Claude".into());
        }
        if !web {
            self.read_target_page(id); // a page that may be the task is read before the model is asked
        }
        let mut request = if web {
            let deck = lock(&self.deck);
            let c = bridge::challenge(&deck, id)?;
            if bridge::investigate::must_stay_local(&deck, &c)? {
                return Err("web search is off: this work must stay on your computer (Offline mode or an engagement)".into());
            }
            deck.store.audit(c.id, "you", "searched the web", &deck_core::memory::shorten(prompt, 200))?;
            // Only the question leaves this computer: no challenge files, notes or target.
            Request {
                system: if args["spoken"] == true {
                    deck_core::assistant::WEB_SYSTEM
                } else {
                    deck_core::assistant::WEB_TYPED_SYSTEM
                }
                .to_string(),
                prompt: deck_core::memory::shorten(prompt, 1_000),
                image: None,
                schema: None,
                cancel: Default::default(),
                web: true,
                model: Some(deck_core::llm::SONNET),
            }
        } else {
            let deck = lock(&self.deck);
            let c = bridge::challenge(&deck, id)?;
            if provider == Provider::Claude && bridge::investigate::must_stay_local(&deck, &c)? {
                return Err("this work must stay on your computer: choose Qwen or Inkling".into());
            }
            deck.store.audit(c.id, "you", "asked", &format!("{}: {}", provider.name(), deck_core::memory::shorten(prompt, 200)))?;
            bridge::request(&deck, id, provider, prompt, image, &tools)?
        };
        // What you attached from your desktop goes with a question asked at this computer.
        let desk = if !web && args["desktop"] == true { lock(&self.attached).clone() } else { None };
        if let Some(seen) = &desk {
            request.system.push_str(desktop::RULES);
            request.prompt.push_str(&format!("\n\nAttached from my desktop, app \"{}\":\n", seen.app));
            request.prompt.extend(seen.screen.lines().map(|l| format!("| {l}\n")));
            if seen.picture.is_some() {
                request.image.clone_from(&seen.picture);
            }
        }
        // This reply's own cancel flag. `stop` still cancels it (it sets this one too); `cancel_reply` sets only this.
        let cancelled = Arc::new(AtomicBool::new(false));
        *lock(&self.reply_cancel) = Some(cancelled.clone());
        request.cancel = cancelled.clone();
        let mut written = String::new();
        let outcome = self.ask_model(provider, &request, &mut |piece| {
            written.push_str(piece);
            emit("reply", json!({"id": id, "text": piece}));
        });
        *lock(&self.reply_cancel) = None;
        let reply = match outcome {
            Ok(reply) => reply,
            // Cut off on purpose (somebody spoke over it): not a failure. Keep what was said, marked as such, so the
            // next question can build on it, and offer no command from half a command block.
            Err(_) if cancelled.load(Ordering::SeqCst) && !self.stop.load(Ordering::SeqCst) => {
                bridge::record_interrupted(&lock(&self.deck), id, provider, prompt, &written, web)?;
                return self.view(id);
            }
            Err(e) => {
                if let Ok(challenge) = id.parse() {
                    let _ = self.note_failure(challenge, "assistant", provider, &e.to_string());
                }
                return Err(e);
            }
        };
        if web {
            bridge::record_web_reply(&lock(&self.deck), id, prompt, &reply)?;
        } else {
            let suggested = desk.as_ref().and_then(|seen| desktop::suggestion(&reply, seen));
            let (mut reply, mut question) = (reply, prompt.to_string());
            if let Some(seen) = &desk {
                question.push_str(&format!("\n(with what {} shows)", seen.app));
                *lock(&self.attached) = None;
            }
            if let Some(Err(why)) = &suggested {
                reply.push_str(&format!("\n\n(The suggested desktop action is not offered: {why}.)"));
            }
            if let Some(url) = bridge::record_reply(&lock(&self.deck), id, provider, &question, &reply)? {
                emit("open_url", json!({"id": id, "url": url}));
            }
            if let (Some(seen), Some(Ok((line, label)))) = (&desk, &suggested) {
                self.offer(id, &seen.app, line, label)?;
            }
        }
        self.view(id)
    }

    /// A command the student typed. No shell, so no pipes or redirects.
    fn run_typed(&self, id: &str, line: &str, emit: &Emit) -> Result<Value> {
        let _turn = self.claim()?;
        self.stop.store(false, Ordering::SeqCst);
        let mut words = shell_words::split(line)?;
        if words.is_empty() {
            return Err("type a command".into());
        }
        let program = words.remove(0);
        if matches!(program.as_str(), "sudo" | "su" | "pkexec" | "doas") {
            return Err("commands that need root belong in a terminal".into());
        }
        {
            let deck = lock(&self.deck);
            let c = bridge::challenge(&deck, id)?;
            deck.store.audit(c.id, "you", "typed", line)?;
        }
        self.run_tool(id, &program, &words, false, None, emit)?;
        self.view(id)
    }

    /// Read-only checks on the newest files, then one GET of the target.
    fn triage(&self, id: &str, emit: &Emit) -> Result<Value> {
        let _turn = self.claim()?;
        self.stop.store(false, Ordering::Relaxed);
        let (target, files) = {
            let deck = lock(&self.deck);
            let c = bridge::challenge(&deck, id)?;
            let files: Vec<String> = deck
                .store
                .evidence(c.id, "artifact")?
                .into_iter()
                .take(3)
                .filter_map(|(_, data, _)| {
                    serde_json::from_str::<Value>(&data).ok()?["path"].as_str().map(str::to_string)
                })
                .collect();
            (c.target, files)
        };
        let web = target.starts_with("http://") || target.starts_with("https://");
        if files.is_empty() && !web {
            return Err("add a file or set an http(s) target first".into());
        }
        for file in files {
            for program in ["file", "strings", "exiftool", "binwalk"] {
                if self.stop.load(Ordering::Relaxed) {
                    break;
                }
                if kits::which(program).is_some() {
                    self.run_tool(id, program, std::slice::from_ref(&file), false, None, emit)?;
                    emit("challenge", self.view(id)?);
                }
            }
        }
        if web && !self.stop.load(Ordering::Relaxed) {
            self.fetch(id, &target)?;
        }
        self.view(id)
    }

    fn fetch(&self, id: &str, url: &str) -> Result<()> {
        // The lookup and the network request happen without holding the database.
        let pin = self.outbound(id, url)?;
        let (page, log) = bridge::web::fetch(url.trim(), pin.as_ref())?;
        bridge::record_fetch(&lock(&self.deck), id, &page, &log)
    }

    fn upload(&self, id: &str, name: &str, data: &str) -> Result<Value> {
        if data.len() > MAX_UPLOAD / 3 * 4 + 4 {
            return Err("the file is larger than 64 MB".into());
        }
        let bytes = base64::engine::general_purpose::STANDARD.decode(data)?;
        let challenge: i64 = id.parse()?;
        let folder = {
            let deck = lock(&self.deck);
            deck.store.challenge_by_id(challenge)?;
            deck.paths.data.join(format!("uploads/{challenge}"))
        };
        std::fs::create_dir_all(&folder)?;
        let path = folder.join(safe_name(name));
        std::fs::write(&path, bytes)?;
        self.add_path(id, &path)
    }

    fn add_path(&self, id: &str, path: &Path) -> Result<Value> {
        // Reading and measuring the file happens without holding the database.
        let facts = bridge::artifact::analyse(path)?;
        bridge::add_artifact(&lock(&self.deck), id, &facts)?;
        self.view(id)
    }

    fn status(&self) -> Result<Value> {
        let paths = lock(&self.deck).paths.clone();
        let loaded = match self.model.try_lock() {
            Ok(mut keeper) => keeper.loaded(),
            Err(_) => *lock(&self.answering),
        };
        let models: Vec<Value> = Provider::ALL
            .into_iter()
            .map(|p| {
                let ready = match paths.local_model(p) {
                    None => kits::which("claude").is_some(),
                    Some(m) => m.server.is_file() && m.key_file.is_file(),
                };
                json!({"name": p.name(), "ready": ready, "loaded": loaded == Some(p)})
            })
            .collect();
        let kits: Vec<Value> = kits::KITS
            .iter()
            .map(|k| {
                let missing: Vec<&str> =
                    k.tools.iter().filter(|n| !kits::installed(n)).map(|n| n.name).collect();
                json!({"category": k.category, "ready": k.tools.len() - missing.len(),
                       "total": k.tools.len(), "missing": missing})
            })
            .collect();
        Ok(json!({"models": models, "kits": kits, "hostFirewall": deck_core::hostfw::status()}))
    }

    /// The outbound guard for a request Phantom sends itself: scope, then a lookup whose every address
    /// is checked. Returns where curl must connect.
    fn outbound(&self, id: &str, url: &str) -> Result<Option<deck_core::netguard::Pin>> {
        let c = {
            let deck = lock(&self.deck);
            let c = bridge::challenge(&deck, id)?;
            deck_core::verify::check(&deck.store, &c, &["request", url.trim()], None, &deck_core::deck::today())?;
            c
        };
        Ok(deck_core::scope::check_and_pin(&c, url, &deck_core::deck::today(), &deck_core::netguard::system_resolver)?)
    }

    /// Send a request the student wrote, if its address is in scope.
    fn web_send(&self, args: &Value) -> Result<Value> {
        let id = text(args, "id")?;
        let request = http_request(args)?;
        // The address and every redirect are checked against the scope before they are requested.
        let (page, log) = request.send(&|url| self.outbound(id, url))?;
        bridge::record_fetch(&lock(&self.deck), id, &page, &log)?;
        Ok(json!({"challenge": self.view(id)?, "page": page, "log": log}))
    }

    /// Small changes to the record that you make yourself.
    fn record(&self, command: &str, args: &Value) -> Result<Value> {
        let id = text(args, "id")?;
        {
            let deck = lock(&self.deck);
            let c = bridge::challenge(&deck, id)?;
            let store = &deck.store;
            match command {
                "add_hypothesis" => {
                    store.add_hypothesis(c.id, text(args, "text")?)?;
                }
                // Your own judgement overrules the agents.
                "set_hypothesis" => store.set_hypothesis(
                    c.id,
                    args["hypothesis"].as_i64().ok_or("missing `hypothesis`")?,
                    text(args, "status")?,
                    "set by you",
                    "you",
                )?,
                "add_finding" => store.add_finding(c.id, text(args, "text")?, "you", "")?,
                "resolve_question" => store.resolve_question(c.id, args["question"].as_i64().ok_or("missing `question`")?)?,
                "flag_state" => store.set_flag_state(c.id, text(args, "value")?, text(args, "state")?)?,
                _ => return Err("that action is not available".into()),
            }
            let mut detail = args.clone();
            if let Some(o) = detail.as_object_mut() {
                o.remove("id");
            }
            store.audit(c.id, "you", command, &detail.to_string())?;
        }
        self.view(id)
    }

    /// Carry out one action. `local_paths` allows reading a file named by path,
    /// which only the machine itself may do.
    pub fn call(&self, command: &str, args: &Value, local_paths: bool, emit: &Emit) -> Result<Value> {
        // The app lock: refused while locked, and nothing more is sent out once it locks.
        if let Some(reply) = self.auth.gate(command, args, local_paths) {
            return reply;
        }
        // You at work from your paired computer: before the work, while its output arrives (a local model
        // can answer for longer than the idle time) and again when it is done.
        let emit = &|event: &str, payload: Value| {
            self.auth.paired_activity(command, local_paths);
            if !self.auth.is_locked() {
                emit(event, payload)
            }
        };
        self.auth.paired_activity(command, local_paths);
        let result = self.dispatch(command, args, local_paths, emit);
        self.auth.paired_activity(command, local_paths);
        result
    }

    fn dispatch(&self, command: &str, args: &Value, local_paths: bool, emit: &Emit) -> Result<Value> {
        match command {
            "workspace" => bridge::workspace(&lock(&self.deck)),
            "create_challenge" => {
                let deck = lock(&self.deck);
                let id = bridge::create(
                    &deck,
                    text(args, "name")?,
                    text(args, "category")?,
                    text(args, "target")?,
                    text(args, "statement")?,
                )?;
                Ok(json!({"id": id, "state": bridge::workspace(&deck)?}))
            }
            // The opening line: Haiku, from a few facts. It never sees files, notes or targets.
            "greet" => self.greet(args),
            // The plans of the three depths for this challenge's site, to show before one is chosen.
            "scan_options" => {
                let deck = lock(&self.deck);
                Ok(bridge::investigate::scan_preview(&bridge::challenge(&deck, text(args, "id")?)?))
            }
            // Stores the chosen depth's steps as experiments waiting for approval. Only a click sends this.
            "scan_plan" => {
                let id = text(args, "id")?;
                {
                    let deck = lock(&self.deck);
                    let c = bridge::challenge(&deck, id)?;
                    let depth = bridge::investigate::Depth::parse(text(args, "depth")?).ok_or("unknown depth")?;
                    bridge::investigate::scan_plan(&deck, &c, depth)?;
                }
                self.view(id)
            }
            // Your own rating of a finding; a later model run never overwrites it.
            "set_severity" => {
                let id = text(args, "id")?;
                {
                    let deck = lock(&self.deck);
                    let c = bridge::challenge(&deck, id)?;
                    let finding = args["finding"].as_i64().ok_or("which finding?")?;
                    deck.store.set_severity(c.id, finding, text(args, "severity")?, "you")?;
                }
                self.view(id)
            }
            "archived_challenges" => bridge::archived(&lock(&self.deck)),
            "archive_challenge" => {
                let deck = lock(&self.deck);
                bridge::archive(&deck, text(args, "id")?, args["archived"] != false)?;
                bridge::workspace(&deck)
            }
            "delete_challenge" => {
                let deck = lock(&self.deck);
                bridge::remove(&deck, text(args, "id")?)?;
                bridge::workspace(&deck)
            }
            "update_challenge" => {
                let id = text(args, "id")?;
                bridge::update(&lock(&self.deck), id, &args["patch"])?;
                self.view(id)
            }
            // Your answer on the target card. Only a click sends this; no model or voice path does.
            "verify_target" => {
                let id = text(args, "id")?;
                {
                    let deck = lock(&self.deck);
                    let c = bridge::challenge(&deck, id)?;
                    let field = |key: &str| args[key].as_str().unwrap_or("");
                    deck_core::verify::answer(
                        &deck.store,
                        c.id,
                        &deck_core::verify::Answer {
                            answer: text(args, "answer")?,
                            by: field("by"),
                            until: field("until"),
                            platform: field("platform"),
                            isolated: args["isolated"] == true,
                        },
                        &deck_core::deck::today(),
                    )?;
                }
                self.view(id)
            }
            // Your desktop: only this computer's own window.
            c if c.starts_with("desktop_") && !local_paths => Err("only the window of this computer can use its desktop".into()),
            c if c.starts_with("desktop_") => self.desktop_command(c, args),
            "ask" if args["desktop"] == true && !local_paths => Err("only the window of this computer can use its desktop".into()),
            "ask" => self.ask(args, emit),
            "decide" if !local_paths && args["approve"] == true && self.is_desktop(args)? => {
                Err("approve a desktop action on the computer it acts on".into())
            }
            "decide" => self.decide(args, emit),
            "investigate" => self.investigate(args, emit),
            "approve_read_only" => self.approve_read_only(args, emit),
            "approve_batch" => self.approve_batch(args, emit),
            "autonomous" => self.autonomous(args, emit),
            "writeup" => self.writeup(args),
            "web_send" => self.web_send(args),
            "web_import" => {
                let r = bridge::web::HttpRequest::from_raw(text(args, "raw")?, args["https"] == true)?;
                Ok(json!({"method": r.method, "url": r.url, "headers": r.headers, "body": r.body}))
            }
            "web_curl" => Ok(json!(http_request(args)?.as_curl())),
            "add_hypothesis" | "set_hypothesis" | "add_finding" | "resolve_question" | "flag_state" => {
                let done = self.record(command, args);
                if command == "flag_state" {
                    if let Ok(id) = text(args, "id") {
                        self.maybe_solve_report(id, emit); // a person marking a flag verified can solve it too
                    }
                }
                done
            }
            "routing" => bridge::investigate::routing(&lock(&self.deck)),
            "set_route" => {
                let deck = lock(&self.deck);
                bridge::investigate::set_route(&deck, text(args, "role")?, text(args, "model")?)?;
                bridge::investigate::routing(&deck)
            }
            "set_offline" => {
                let deck = lock(&self.deck);
                deck.store.set_setting("offline", if args["offline"] == true { "1" } else { "0" })?;
                bridge::investigate::routing(&deck)
            }
            "audit" => {
                let deck = lock(&self.deck);
                let c = bridge::challenge(&deck, text(args, "id")?)?;
                Ok(deck.store.audit_log(c.id)?.into_iter()
                    .map(|(at, actor, action, detail)| json!({"timestamp": at.to_string(), "actor": actor, "action": action, "detail": detail}))
                    .collect())
            }
            "backup" => {
                let deck = lock(&self.deck);
                let folder = deck.paths.data.join("backups");
                std::fs::create_dir_all(&folder)?;
                let file = folder.join(format!("deck-{}.sqlite", deck_core::store::now()));
                deck.store.backup(file.to_str().ok_or("the path is not valid text")?)?;
                Ok(json!(file.to_string_lossy()))
            }
            "term_open" | "term_list" | "term_read" | "term_write" | "term_resize" | "term_close" => {
                self.terminal_call(command, args, local_paths)
            }
            "run" => self.run_typed(text(args, "id")?, text(args, "line")?, emit),
            "stop" => {
                self.stop.store(true, Ordering::Relaxed);
                // A reply in progress reads its own flag, so stop it too.
                if let Some(flag) = lock(&self.reply_cancel).as_ref() {
                    flag.store(true, Ordering::SeqCst);
                }
                Ok(Value::Null)
            }
            // Only the reply being written; a running tool or agent is not touched.
            "cancel_reply" => {
                if let Some(flag) = lock(&self.reply_cancel).as_ref() {
                    flag.store(true, Ordering::SeqCst);
                }
                Ok(Value::Null)
            }
            "fetch_url" => {
                let id = text(args, "id")?;
                self.fetch(id, text(args, "url")?)?;
                self.view(id)
            }
            // The PDF report of what was recorded. Only a click sends this; nothing is sent anywhere.
            "report_pdf" => {
                let (name, list) = {
                    let deck = lock(&self.deck);
                    let c = bridge::challenge(&deck, text(args, "id")?)?;
                    let name = bridge::report::make(&deck, &c)?;
                    (name, bridge::report::list(&deck, c.id)?)
                };
                Ok(json!({"name": name, "reports": Self::report_rows(list)}))
            }
            // The model designs the report; this program checks it against the facts and draws it.
            "report_ai" => self.report_ai(args),
            // Your verdict on a report. A good one becomes a style example for the next; both are logged.
            "rate_report" => {
                let deck = lock(&self.deck);
                let c = bridge::challenge(&deck, text(args, "id")?)?;
                let name = text(args, "name")?;
                bridge::report::path_of(&deck, c.id, name)?;
                let good = args["good"] == true;
                let spec = bridge::report::folder(&deck, c.id)?.join(name.replace(".pdf", ".spec.json"));
                if good && let Ok(raw) = std::fs::read_to_string(&spec) {
                    bridge::report_ai::save_example(&deck, name.trim_end_matches(".pdf"), &serde_json::from_str(&raw)?)?;
                }
                bridge::report_ai::log_score(&deck, &json!({"report": name, "rated": if good { "good" } else { "bad" }, "at": deck_core::store::now()}))?;
                Ok(Value::Null)
            }
            "reports" => {
                let deck = lock(&self.deck);
                let c = bridge::challenge(&deck, text(args, "id")?)?;
                Ok(json!({"reports": Self::report_rows(bridge::report::list(&deck, c.id)?)}))
            }
            // Opens a report in this computer's PDF viewer: only from this computer's own window.
            "open_report" if local_paths => {
                let path = {
                    let deck = lock(&self.deck);
                    let c = bridge::challenge(&deck, text(args, "id")?)?;
                    bridge::report::path_of(&deck, c.id, text(args, "name")?)?
                };
                std::process::Command::new("xdg-open")
                    .arg(path)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()?;
                Ok(Value::Null)
            }
            "add_file" if local_paths => {
                self.add_path(text(args, "id")?, Path::new(text(args, "path")?))
            }
            "upload_file" => self.upload(text(args, "id")?, text(args, "name")?, text(args, "data")?),
            "triage" => self.triage(text(args, "id")?, emit),
            "add_flag" => {
                let id = text(args, "id")?;
                bridge::add_flag(&lock(&self.deck), id, text(args, "value")?, text(args, "source")?)?;
                self.view(id)
            }
            "decode" => {
                let id = text(args, "id")?;
                let decoded = bridge::decode_for(
                    &lock(&self.deck),
                    id,
                    text(args, "payload")?,
                    text(args, "method")?,
                )?;
                Ok(json!({"challenge": self.view(id)?, "decoded": decoded}))
            }
            "doctor" => self.status(),
            // What the temperature guard saw, for the screens to show.
            "watch_log" => {
                let provider = Provider::parse(text(args, "model")?).ok_or("unknown model")?;
                let paths = lock(&self.deck).paths.clone();
                let model = paths.local_model(provider).ok_or("only local models have a temperature guard")?;
                let lines = model.watch_tail(200);
                // Since the newest start only: an old stop is history, not news.
                let stopped = lines.iter().rev().take_while(|l| !l.starts_with("---")).any(|l| l.starts_with("OVERHEAT"));
                Ok(json!({"lines": lines, "overheated": stopped, "file": model.watch_log.to_string_lossy()}))
            }
            "unload_model" => {
                let _turn = self.claim()?;
                lock(&self.model).unload();
                Ok(Value::Null)
            }
            c if c.starts_with("guard_") || c.starts_with("artex_") => {
                let paths = lock(&self.deck).paths.clone();
                guard::call(&paths, c, args, local_paths)
            }
            _ => Err("that action is not available".into()),
        }
    }
}

#[cfg(test)]
mod research;

/// Switches for one report-design attempt. The default is the full method.
#[derive(Clone, Copy)]
pub struct DesignOptions {
    /// Constrain a local model to the spec's schema while it writes.
    pub schema: bool,
    /// On a failed check, show the model the problems and let it try once more.
    pub repair: bool,
    /// Show the model reports you rated good.
    pub examples: bool,
}

impl Default for DesignOptions {
    fn default() -> Self {
        Self { schema: true, repair: true, examples: true }
    }
}

/// What one attempt produced. `spec` is set only when it passed every check.
#[derive(Default)]
pub struct Design {
    pub spec: Option<Value>,
    pub problems: Vec<String>,
    pub attempts: usize,
    /// Whether the very first reply already passed.
    pub first_try_clean: Option<bool>,
    pub raw: Vec<String>,
    pub ms: u128,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_from_a_paired_computer_keeps_the_lock_open_but_never_opens_it() {
        use std::sync::atomic::{AtomicI64, Ordering};
        let root = std::env::temp_dir().join(format!("deck-paired-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths { data: root.join("d"), home: root.clone(), project: root.clone() };
        let mut service = Service::open(paths).unwrap();
        let clock = Arc::new(AtomicI64::new(1_000_000));
        let now = clock.clone();
        service.auth = Arc::new(auth::Auth::with_clock(root.join("config"), root.join("d"), Arc::new(move || now.load(Ordering::SeqCst))));
        service.auth.set_passphrase("correct horse").unwrap();
        let wait = |minutes: i64| clock.fetch_add(minutes * 60_000, Ordering::SeqCst);
        let call = |command: &str, local: bool| service.call(command, &json!({}), local, &|_, _| {});
        let locked = |r: Result<Value>| r.err().is_some_and(|e| e.to_string().starts_with("locked:"));

        // A person's actions from the paired computer, even refused ones such as a bare `ask`.
        for _ in 0..4 {
            wait(14);
            assert!(!locked(call("ask", false)));
        }
        // Polling from there does not count, and neither does this computer's own call.
        wait(14);
        assert!(call("workspace", false).is_ok());
        assert!(call("workspace", true).is_ok());
        // A typed command is not one of them either: it has no time limit.
        let _ = call("run", false);
        wait(2);
        assert!(locked(call("workspace", false)), "polling kept it open");
        // Locked stays locked, whatever is asked.
        for command in ["ask", "decide", "stop", "create_challenge"] {
            assert!(locked(call(command, false)), "{command}");
        }
        assert!(service.auth.is_locked());
        // A lock you or the guard made is not touched either.
        service.auth.unlock("correct horse").unwrap();
        service.auth.lock_now("guard: test");
        assert!(locked(call("ask", false)));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn cancelling_a_reply_reaches_it_and_never_touches_a_running_tool() {
        let root = std::env::temp_dir().join(format!("deck-cancel-{}", std::process::id()));
        let paths = Paths { data: root.join("d"), home: root.clone(), project: root.clone() };
        let service = Service::open_unlocked(paths).unwrap();
        let quiet = |_: &str, _: Value| {};
        // Nothing is being written: the command is accepted and does nothing.
        assert!(service.call("cancel_reply", &json!({}), true, &quiet).is_ok());
        assert!(!service.stop.load(Ordering::SeqCst), "cancelling a reply must not raise the tools' stop flag");
        // A reply in progress has its own flag; cancel_reply sets that one only.
        let flag = Arc::new(AtomicBool::new(false));
        *lock(&service.reply_cancel) = Some(flag.clone());
        service.call("cancel_reply", &json!({}), true, &quiet).unwrap();
        assert!(flag.load(Ordering::SeqCst), "the reply's own flag was not set");
        assert!(!service.stop.load(Ordering::SeqCst), "a running tool or agent would have been stopped");
        // The old `stop` still stops everything, the reply included.
        let flag2 = Arc::new(AtomicBool::new(false));
        *lock(&service.reply_cancel) = Some(flag2.clone());
        service.call("stop", &json!({}), true, &quiet).unwrap();
        assert!(flag2.load(Ordering::SeqCst) && service.stop.load(Ordering::SeqCst));
    }

    pub(super) fn with_findings(name: &str) -> (std::path::PathBuf, Service, String) {
        let root = std::env::temp_dir().join(format!("deck-{name}-{}", std::process::id()));
        // The real home and project, so a test with a real local model can find its server and scripts.
        let real = name.contains("real") || name.starts_with("open-");
        let (home, project) = if real {
            (std::path::PathBuf::from(std::env::var_os("HOME").unwrap()), std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        } else {
            (root.clone(), root.clone())
        };
        let paths = Paths { data: root.join("d"), home, project };
        let service = Service::open_unlocked(paths).unwrap();
        let quiet = |_: &str, _: Value| {};
        let made = service.call("create_challenge", &json!({"name": "site", "category": "web", "target": "http://10.0.0.5", "statement": "s"}), true, &quiet).unwrap();
        let id = made["id"].as_str().unwrap().to_string();
        {
            let deck = lock(&service.deck);
            let c = bridge::challenge(&deck, &id).unwrap();
            for (t, src, q) in [("Admin panel reachable without login", "run:1", "GET /admin 200"), ("Server header shows nginx 1.18.0", "run:1", "Server: nginx/1.18.0"), ("Directory listing on /backup/", "run:2", "Index of /backup")] {
                deck.store.add_finding(c.id, t, src, q).unwrap();
            }
            let first = deck.store.findings(c.id).unwrap()[0].id;
            deck.store.set_severity(c.id, first, "high", "you").unwrap();
            for cmd in ["curl -sS -i http://10.0.0.5", "nmap -sV 10.0.0.5", "ffuf -u http://10.0.0.5/FUZZ -w w"] {
                deck.store.add_run(&deck_core::store::NewRun { challenge: c.id, command: cmd, exit_code: Some(0), preview: "", output_file: None, cached: false, duration_ms: 3000 }).unwrap();
            }
        }
        (root, service, id)
    }

    #[test]
    fn the_model_designed_report_is_refused_when_the_work_must_stay_local() {
        let (root, service, id) = with_findings("ai-local");
        let quiet = |_: &str, _: Value| {};
        service.call("update_challenge", &json!({"id": id, "patch": {"kind": "engagement"}}), true, &quiet).unwrap();
        let err = service.call("report_ai", &json!({"id": id}), true, &quiet).unwrap_err().to_string();
        assert!(err.contains("stay on your computer"), "{err}");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Uses the real Claude login: `cargo test -p deck-service real_model_report -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_model_report() {
        let (root, service, id) = with_findings("ai-real");
        let quiet = |_: &str, _: Value| {};
        let r = service.call("report_ai", &json!({"id": id}), true, &quiet).unwrap();
        println!("{}", serde_json::to_string_pretty(&r).unwrap());
        if let Some(out) = std::env::var_os("CTFDECK_DEMO_OUT") {
            let deck = lock(&service.deck);
            let c = bridge::challenge(&deck, &id).unwrap();
            let path = bridge::report::path_of(&deck, c.id, r["name"].as_str().unwrap()).unwrap();
            std::fs::copy(path, out).unwrap();
        }
        assert!(r["name"].as_str().unwrap().ends_with(".pdf"));
    }

    /// Real models: `cargo test -p deck-service real_model_opens -- --ignored --nocapture` (Claude needs its login,
    /// Inkling needs its server on port 8137 and Qwen stopped).
    #[test]
    #[ignore]
    fn real_model_opens_the_browser() {
        for model in ["claude", "inkling"] {
            let (root, service, id) = with_findings(&format!("open-{model}"));
            let seen = std::sync::Mutex::new(Vec::<Value>::new());
            let emit = |name: &str, v: Value| {
                if name == "open_url" {
                    seen.lock().unwrap().push(v);
                }
            };
            let prompt = "open this link in the in-browser tool";
            let r = service.call("ask", &json!({"id": id, "model": model, "prompt": prompt, "web": false, "spoken": false}), true, &emit);
            let opened = seen.lock().unwrap().clone();
            println!("{model}: {:?} -> {opened:?}", r.as_ref().map(|_| "ok").map_err(|e| e.to_string()));
            if let Ok(v) = &r {
                println!("reply: {}", v["messages"].as_array().and_then(|m| m.last()).map_or("", |m| m["text"].as_str().unwrap_or("")));
            }
            assert!(r.is_ok(), "{model}: {r:?}");
            assert_eq!(opened.len(), 1, "{model} did not ask to open the page: {opened:?}");
            assert_eq!(opened[0]["url"], "http://10.0.0.5", "{model}");
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn web_search_is_refused_offline_and_for_engagements() {
        let root = std::env::temp_dir().join(format!("deck-web-offline-{}", std::process::id()));
        let paths = Paths { data: root.join("d"), home: root.clone(), project: root.clone() };
        let service = Service::open_unlocked(paths).unwrap();
        let quiet = |_: &str, _: Value| {};
        let made = service
            .call("create_challenge", &json!({"name": "c", "category": "misc", "target": "", "statement": "s"}), true, &quiet)
            .unwrap();
        let id = made["id"].as_str().unwrap().to_string();
        service.call("set_offline", &json!({"offline": true}), true, &quiet).unwrap();
        let ask = json!({"id": id, "model": "claude", "prompt": "latest rust version", "web": true});
        let error = service.call("ask", &ask, true, &quiet).unwrap_err().to_string();
        assert!(error.contains("must stay on your computer"), "{error}");
        let view = service.view(&id).unwrap();
        assert!(!view["timeline"].to_string().contains("searched the web"), "a refused search was audited as sent");
        // An engagement refuses it too, with Offline mode off.
        service.call("set_offline", &json!({"offline": false}), true, &quiet).unwrap();
        service.call("update_challenge", &json!({"id": id, "patch": {"kind": "engagement"}}), true, &quiet).unwrap();
        let error = service.call("ask", &ask, true, &quiet).unwrap_err().to_string();
        assert!(error.contains("must stay on your computer"), "{error}");
        // A local model never searches.
        let local = json!({"id": id, "model": "qwen", "prompt": "latest rust version", "web": true});
        assert!(service.call("ask", &local, true, &quiet).unwrap_err().to_string().contains("needs Claude"));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// The gate as the window uses it: the card, the typed word, and the hosts that were confirmed.
    #[test]
    fn nothing_touches_a_target_or_runs_a_dangerous_command_without_you() {
        let root = std::env::temp_dir().join(format!("deck-gate-{}", std::process::id()));
        let paths = Paths { data: root.join("d"), home: root.clone(), project: root.clone() };
        let service = Service::open_unlocked(paths).unwrap();
        let quiet = |_: &str, _: Value| {};
        let call = |command: &str, args: Value| service.call(command, &args, true, &quiet);
        let made = call("create_challenge", json!({"name": "g", "category": "web", "target": "", "statement": "s"})).unwrap();
        let id = made["id"].as_str().unwrap().to_string();

        // An address in a question is saved and asked about; no model is called (none exists here).
        let view = call("ask", json!({"id": id, "model": "claude", "prompt": "check http://127.0.0.1:9/ please"})).unwrap();
        assert_eq!(view["targetUrl"], "http://127.0.0.1:9/");
        assert_eq!(view["verification"]["state"], "needed");
        assert!(view["messages"][1]["text"].as_str().unwrap().contains("Nothing has been sent"));

        let refused = call("run", json!({"id": id, "line": "curl -sS http://127.0.0.1:9/"})).unwrap_err().to_string();
        assert!(refused.contains("not confirmed"), "{refused}");
        let refused = call("fetch_url", json!({"id": id, "url": "http://127.0.0.1:9/file"})).unwrap_err().to_string();
        assert!(refused.contains("not confirmed"), "an address ending in a tool's name slipped past: {refused}");

        assert_eq!(call("verify_target", json!({"id": id, "answer": "lab"})).unwrap()["verification"]["state"], "verified");

        // A dangerous suggestion waits for the typed word, on a harmless stand-in here.
        {
            let deck = lock(&service.deck);
            bridge::record_reply(&deck, &id, Provider::Claude, "q", "```run\nrm -f nothing-here\n```").unwrap();
        }
        let view = service.view(&id).unwrap();
        let card = view["messages"].as_array().unwrap().iter().rev().find(|m| !m["approval"].is_null()).unwrap()["approval"].clone();
        assert!(card["confirm"].is_string(), "{card}");
        let number = card["id"].as_str().unwrap().to_string();
        for typed in [Value::Null, json!("yes"), json!("")] {
            let error = call("decide", json!({"id": id, "approval": number, "approve": true, "confirm": typed})).unwrap_err().to_string();
            assert!(error.contains("confirmed"), "{error}");
        }
        let after = service.view(&id).unwrap();
        assert!(after["messages"].to_string().contains("pending"), "a refused approval must leave the card waiting");
        call("decide", json!({"id": id, "approval": number, "approve": true, "confirm": "confirmed"})).unwrap();

        // A host that was not confirmed is never offered, and the card asks about it.
        {
            let deck = lock(&service.deck);
            bridge::record_reply(&deck, &id, Provider::Claude, "q", "```run\ncurl http://elsewhere.example/\n```").unwrap();
        }
        let view = service.view(&id).unwrap();
        assert_eq!(view["verification"]["drift"], "elsewhere.example");
        assert!(view["messages"].as_array().unwrap().last().unwrap()["approval"].is_null());

        // Editing the target voids the confirmation.
        call("update_challenge", json!({"id": id, "patch": {"targetUrl": "http://127.0.0.1:10/"}})).unwrap();
        assert_eq!(service.view(&id).unwrap()["verification"]["state"], "needed");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// The Request tab follows redirects itself, so a new host stops it before anything is sent there.
    #[test]
    fn a_redirect_off_the_confirmed_host_stops_before_it_is_followed() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.read(&mut [0; 4096]);
                let _ = stream.write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: http://elsewhere.example/next\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        });
        let root = std::env::temp_dir().join(format!("deck-hop-{}", std::process::id()));
        let paths = Paths { data: root.join("d"), home: root.clone(), project: root.clone() };
        let service = Service::open_unlocked(paths).unwrap();
        let quiet = |_: &str, _: Value| {};
        let call = |command: &str, args: Value| service.call(command, &args, true, &quiet);
        let made = call("create_challenge", json!({"name": "h", "category": "web", "target": address, "statement": "s"})).unwrap();
        let id = made["id"].as_str().unwrap().to_string();
        call("verify_target", json!({"id": id, "answer": "lab"})).unwrap();
        let send = json!({"id": id, "method": "GET", "url": address, "headers": "", "body": "", "follow": true, "insecure": false});
        let error = call("web_send", send).unwrap_err().to_string();
        assert!(error.contains("elsewhere.example"), "{error}");
        assert_eq!(service.view(&id).unwrap()["verification"]["drift"], "elsewhere.example");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_slow_step_is_stopped_and_says_so() {
        let root = std::env::temp_dir().join(format!("deck-slow-{}", std::process::id()));
        let paths = Paths { data: root.join("d"), home: root.clone(), project: root.clone() };
        let service = Service::open_unlocked(paths).unwrap();
        let quiet = |_: &str, _: Value| {};
        let made = service
            .call("create_challenge", &json!({"name": "c", "category": "misc", "target": "", "statement": "s"}), true, &quiet)
            .unwrap();
        let id = made["id"].as_str().unwrap().to_string();
        let limit = Some(Duration::from_secs(1));
        // Plain and isolated: the sandbox must not leave the program running.
        for isolated in [false, true] {
            let args = ["-c".to_string(), "import time; print('early', flush=True); time.sleep(60)".to_string()];
            let started = Instant::now();
            let (_, message) = service.run_tool(&id, "python3", &args, isolated, limit, &quiet).unwrap();
            assert!(message.contains("stopped after 1 s"), "{message}");
            assert!(started.elapsed() < Duration::from_secs(20));
        }
        let (_, message) = service.run_tool(&id, "true", &[], false, limit, &quiet).unwrap();
        assert!(message.contains("exit code 0"), "{message}");
        let view = service.view(&id).unwrap();
        assert!(view["terminalLines"].to_string().contains("early"), "{}", view["terminalLines"]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_failing_inkling_falls_back_to_qwen() {
        let root = std::env::temp_dir().join(format!("deck-fallback-{}", std::process::id()));
        // No server script under this project folder, so neither model can start.
        let paths = Paths { data: root.join("d"), home: root.clone(), project: root.clone() };
        let service = Service::open_unlocked(paths).unwrap();
        let quiet = |_: &str, _: Value| {};
        let made = service
            .call("create_challenge", &json!({"name": "c", "category": "misc", "target": "", "statement": "s"}), true, &quiet)
            .unwrap();
        let id = made["id"].as_str().unwrap().to_string();
        // No route set: the analyst's default is now Inkling.
        let models = Mutex::new(Vec::new());
        let error = service
            .call("investigate", &json!({"id": id, "role": "analyst"}), true, &|event, p| {
                if event == "agent" {
                    lock(&models).push((p["model"].as_str().unwrap_or("").to_string(), p["state"].as_str().unwrap_or("").to_string()));
                }
            })
            .unwrap_err()
            .to_string();
        let models = lock(&models);
        // Inkling fails first, then Qwen is tried and fails too.
        assert!(models.iter().any(|(m, s)| m == "inkling" && s == "failed"), "{models:?}");
        assert_eq!(models.last().unwrap(), &("qwen".to_string(), "failed".to_string()));
        let view = service.view(&id).unwrap();
        let failed: Vec<&Value> = view["timeline"].as_array().unwrap().iter().filter(|e| e["action"] == "failed").collect();
        assert_eq!(failed.len(), 2, "{failed:?}");
        assert!(failed[0]["detail"].as_str().unwrap().starts_with("inkling: "), "{failed:?}");
        assert!(failed[1]["detail"].as_str().unwrap().starts_with("qwen: "), "{failed:?}");
        assert!(error.starts_with("qwen is not loaded") || error.contains("qwen"), "{error}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_failed_agent_records_why() {
        let root = std::env::temp_dir().join(format!("deck-fail-{}", std::process::id()));
        // No server script under this project folder, so the model cannot start.
        let paths = Paths { data: root.join("d"), home: root.clone(), project: root.clone() };
        let service = Service::open_unlocked(paths).unwrap();
        let quiet = |_: &str, _: Value| {};
        let made = service
            .call("create_challenge", &json!({"name": "c", "category": "misc", "target": "", "statement": "s"}), true, &quiet)
            .unwrap();
        let id = made["id"].as_str().unwrap().to_string();
        service.call("set_route", &json!({"role": "analyst", "model": "qwen"}), true, &quiet).unwrap();
        let states = Mutex::new(Vec::new());
        let error = service
            .call("investigate", &json!({"id": id, "role": "analyst"}), true, &|event, p| {
                if event == "agent" {
                    lock(&states).push((p["state"].as_str().unwrap_or("").to_string(), p["note"].as_str().unwrap_or("").to_string()));
                }
            })
            .unwrap_err()
            .to_string();
        let states = lock(&states);
        assert_eq!(states.last().unwrap(), &("failed".to_string(), error.clone()));
        let log = service.call("watch_log", &json!({"model": "qwen"}), false, &quiet).unwrap();
        assert_eq!(log["overheated"], false);
        std::fs::write(root.join("d/qwen-watch.log"), "--- start\n04:00 mem=96C\nOVERHEAT: stopping server\n").unwrap();
        let log = service.call("watch_log", &json!({"model": "qwen"}), false, &quiet).unwrap();
        assert_eq!((log["overheated"].as_bool(), log["lines"].as_array().unwrap().len()), (Some(true), 3));
        assert!(service.call("watch_log", &json!({"model": "claude"}), false, &quiet).is_err());
        let view = service.view(&id).unwrap();
        let entry = view["timeline"].as_array().unwrap().iter().find(|e| e["action"] == "failed").unwrap();
        assert_eq!(entry["actor"], "analyst");
        assert!(entry["detail"].as_str().unwrap().starts_with("qwen: "), "{entry}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_app_starts_locked_and_refuses_everything_but_the_lock() {
        let root = std::env::temp_dir().join(format!("deck-locked-{}", std::process::id()));
        let paths = Paths { data: root.join("d"), home: root.clone(), project: root.clone() };
        let service = Service::open(paths).unwrap();
        let quiet = |_: &str, _: Value| {};
        assert!(service.is_locked());
        for command in ["workspace", "ask", "run", "doctor", "term_open", "fetch_url", "backup", "stop"] {
            let e = service.call(command, &json!({}), true, &quiet).unwrap_err().to_string();
            assert!(e.starts_with("locked:"), "{command}: {e}");
        }
        let s = service.call("set_passphrase", &json!({"passphrase": "correct horse"}), true, &quiet).unwrap();
        assert_eq!(s["state"], "unlocked");
        assert!(service.call("workspace", &json!({}), true, &quiet).is_ok());
        // Once locked, a task still running sends nothing more to the window.
        let sent = std::sync::atomic::AtomicUsize::new(0);
        let count = |_: &str, _: Value| {
            sent.fetch_add(1, Ordering::SeqCst);
        };
        service.lock_now("test");
        assert!(service.call("workspace", &json!({}), true, &count).is_err());
        assert!(service.call("stop", &json!({}), true, &count).is_err());
        service.stop_running();
        assert!(service.stop.load(Ordering::SeqCst), "the guard can still stop a running task");
        assert_eq!(sent.load(Ordering::SeqCst), 0);
        assert!(root.join(".config/ctfdeck/auth.hash").is_file());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn a_solved_challenge_gets_one_solve_report_and_an_unsolved_one_gets_none() {
        unsafe { std::env::set_var("CTFDECK_NO_SCREENSHOTS", "1") };
        let (root, service, id) = with_findings("solve-report");
        let events = std::sync::Mutex::new(Vec::<String>::new());
        let emit = |name: &str, _: Value| events.lock().unwrap().push(name.to_string());
        let reports = |service: &Service| {
            let deck = lock(&service.deck);
            let c = bridge::challenge(&deck, &id).unwrap();
            bridge::report::list(&deck, c.id).unwrap().into_iter().filter(|r| r.0.starts_with("solved-")).count()
        };
        // Not solved: no flag at all, then a flag only seen inside a file.
        service.maybe_solve_report(&id, &emit);
        assert_eq!(reports(&service), 0);
        {
            let deck = lock(&service.deck);
            let c = bridge::challenge(&deck, &id).unwrap();
            deck.store.add_flag(c.id, "flag{only_in_a_file_1}", "file x.bin").unwrap();
        }
        service.maybe_solve_report(&id, &emit);
        assert_eq!(reports(&service), 0, "a flag seen inside a file is not a solve");
        // Solved: a flag found in the output of a step that ran.
        {
            let deck = lock(&service.deck);
            let c = bridge::challenge(&deck, &id).unwrap();
            deck.store.add_flag(c.id, "flag{found_in_output_2}", "run 1").unwrap();
        }
        service.maybe_solve_report(&id, &emit);
        assert_eq!(reports(&service), 1);
        assert!(events.lock().unwrap().iter().any(|e| e == "solved_report"));
        // The same solution does not make a second report; turning it off stops it for good.
        service.maybe_solve_report(&id, &emit);
        assert_eq!(reports(&service), 1);
        if std::env::var_os("CTFDECK_KEEP_TEST_DATA").is_none() {
            let _ = std::fs::remove_dir_all(root);
        }
    }

}
