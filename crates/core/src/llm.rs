//! The language models: Claude Code, and local models served by llama.cpp.
//!
//! Neither is given any tools. A model can only reply with text.

use crate::{Result, process};
use base64::Engine;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    /// Sends the prompt to Anthropic through your Claude Code login.
    Claude,
    /// Runs on this computer.
    Inkling,
    /// Runs on this computer.
    Qwen,
}

impl Provider {
    pub const ALL: [Provider; 3] = [Provider::Claude, Provider::Inkling, Provider::Qwen];

    pub fn name(self) -> &'static str {
        match self {
            Provider::Claude => "claude",
            Provider::Inkling => "inkling",
            Provider::Qwen => "qwen",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    pub fn is_local(self) -> bool {
        self != Provider::Claude
    }

    /// How much challenge context, in bytes, the model is given.
    pub fn context_budget(self) -> usize {
        match self {
            // Qwen defaults to a 16k-token context window to fit in 16 GB VRAM.
            Provider::Qwen => 22_000,
            Provider::Inkling => 30_000,
            Provider::Claude => 120_000,
        }
    }
}

pub struct Request {
    pub system: String,
    pub prompt: String,
    /// A JPEG screenshot the user chose to attach.
    pub image: Option<Vec<u8>>,
    /// A JSON Schema the reply must follow. Local servers enforce it.
    pub schema: Option<Value>,
    /// Set from another thread to give up on the reply.
    pub cancel: Arc<AtomicBool>,
    /// Let Claude use its built-in web search (and nothing else). Ignored by local models.
    pub web: bool,
    /// The Claude model to use. `None` leaves it to the Claude Code login's default.
    pub model: Option<&'static str>,
}

/// Greeting, small talk and short notices: the cheap, quick model.
pub const HAIKU: &str = "claude-haiku-5-5";
/// Planning, reading results, reports and follow-up steps.
pub const SONNET: &str = "claude-sonnet-5-5";

fn base64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Where a local model's server lives.
pub struct LocalModel {
    pub port: u16,
    /// Script that runs the server in the foreground.
    pub server: PathBuf,
    pub key_file: PathBuf,
    /// Optional GPU temperature guard started beside the server.
    pub watcher: PathBuf,
    pub log: PathBuf,
    /// Everything the temperature guard prints, kept across restarts.
    pub watch_log: PathBuf,
    /// Added to the server script's command line, where the last value wins.
    pub args: &'static [&'static str],
}

/// How long local models stay blocked after the GPU temperature guard stops one.
const COOLING: Duration = Duration::from_secs(3 * 60);

/// A longer guard log is set aside when the next server starts.
const MAX_WATCH_LOG: u64 = 1024 * 1024;

#[derive(Debug)]
struct Overheated;

impl std::fmt::Display for Overheated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the temperature guard stopped the model")
    }
}

impl std::error::Error for Overheated {}

/// A running local server. Dropping it stops the server and frees video memory.
pub struct Server {
    children: Vec<Child>,
    /// Where this server's temperature guard writes, if one was started.
    watch_log: Option<PathBuf>,
    /// It answered `/health` once: loaded. False while it is still loading.
    ready: bool,
    started: Instant,
}

impl Server {
    /// False if the spawned server process exited; otherwise checks `/health`.
    pub fn alive(&mut self, model: &LocalModel) -> bool {
        if !self.process_running() {
            return false;
        }
        model.healthy()
    }

    /// Cheap check without HTTP: true unless our spawned server process exited.
    fn process_running(&mut self) -> bool {
        self.children.first_mut().is_none_or(|c| matches!(c.try_wait(), Ok(None)))
    }

    /// True if the thermal watcher exited with status 2 (GPU reached 95 C).
    pub fn overheated(&mut self) -> bool {
        self.children.get_mut(1).is_some_and(|w| {
            matches!(w.try_wait(), Ok(Some(status)) if status.code() == Some(2))
        })
    }

    /// Poll `overheated()` for up to 1 s after the server is already dead,
    /// because the watcher may exit a moment after killing the server.
    fn wait_overheated(&mut self) -> bool {
        let Some(watcher) = self.children.get_mut(1) else {
            return false;
        };
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            match watcher.try_wait() {
                Ok(Some(status)) => return status.code() == Some(2),
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                _ => return false,
            }
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        for child in &mut self.children {
            let group = child.id() as i32;
            // Once reaped, the id may belong to someone else, so leave it alone.
            if let Ok(None) = child.try_wait() {
                // SAFETY: the child is not reaped yet, so its group id is still ours.
                unsafe { libc::kill(-group, libc::SIGTERM) };
                let asked = Instant::now();
                while let Ok(None) = child.try_wait() {
                    if asked.elapsed() > Duration::from_secs(10) {
                        // SAFETY: as above.
                        unsafe { libc::kill(-group, libc::SIGKILL) };
                        let _ = child.wait();
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            process::unregister(group);
        }
    }
}

impl LocalModel {
    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    pub fn healthy(&self) -> bool {
        ureq::get(&self.url("/health")).timeout(Duration::from_secs(2)).call().is_ok()
    }

    /// Load the model unless its server already answers.
    pub fn start(&self) -> Result<Server> {
        let mut server = self.spawn()?;
        self.wait_ready(&mut server, &AtomicBool::new(false))?;
        Ok(server)
    }

    /// Start the server unless one already answers. It may still be loading when this returns.
    fn spawn(&self) -> Result<Server> {
        let mut server = Server { children: Vec::new(), watch_log: None, ready: false, started: Instant::now() };
        if self.healthy() {
            server.ready = true;
            return Ok(server);
        }
        if !self.server.is_file() {
            return Err(format!("no server script at {}", self.server.display()).into());
        }
        if let Some(dir) = self.log.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let log = std::fs::File::create(&self.log)?;
        let mut command = Command::new(&self.server);
        command.args(self.args).stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log);
        let child = process::spawn_detached(&mut command)?;
        server.children.push(child);
        if self.watcher.is_file() {
            let out = self.open_watch_log()?;
            let mut command = Command::new(&self.watcher);
            command.stdin(Stdio::null()).stdout(out.try_clone()?).stderr(out);
            server.children.push(process::spawn_detached(&mut command)?);
            server.watch_log = Some(self.watch_log.clone());
        }
        Ok(server)
    }

    /// Wait until the server answers. A cancel returns "stopped" within about 100 ms and leaves it loading, so
    /// the next question can use it instead of starting again.
    fn wait_ready(&self, server: &mut Server, cancel: &AtomicBool) -> Result<()> {
        let mut next_check = Instant::now();
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err("stopped".into());
            }
            if Instant::now() >= next_check {
                if self.healthy() {
                    server.ready = true;
                    return Ok(());
                }
                if let Some(child) = server.children.first_mut()
                    && child.try_wait()?.is_some()
                {
                    if server.wait_overheated() {
                        return Err(Box::new(Overheated));
                    }
                    return Err(format!("the model server stopped; see {}", self.log.display()).into());
                }
                if server.started.elapsed() > Duration::from_secs(300) {
                    return Err("the model did not load within 5 minutes".into());
                }
                next_check = Instant::now() + Duration::from_millis(500);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Appended to, so an earlier overheat is still there after a restart.
    fn open_watch_log(&self) -> Result<std::fs::File> {
        if let Some(dir) = self.watch_log.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // The guard writes every 2 s; keep one earlier file and no more.
        if std::fs::metadata(&self.watch_log).is_ok_and(|m| m.len() > MAX_WATCH_LOG) {
            std::fs::rename(&self.watch_log, self.watch_log.with_extension("log.old"))?;
        }
        let mut file = std::fs::File::options().append(true).create(true).open(&self.watch_log)?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        writeln!(file, "--- {} server starting on {} (unix time {now})", self.port, crate::deck::today())?;
        Ok(file)
    }

    /// The newest lines the temperature guard wrote, oldest first.
    pub fn watch_tail(&self, lines: usize) -> Vec<String> {
        tail(&self.watch_log, lines)
    }

    /// Send a request to a running server, calling `on_text` as the reply arrives.
    pub fn complete(&self, request: &Request, on_text: &mut dyn FnMut(&str)) -> Result<String> {
        let key = std::fs::read_to_string(&self.key_file)?;
        let content = match &request.image {
            None => json!(request.prompt),
            Some(jpeg) => json!([
                {"type": "text", "text": request.prompt},
                {"type": "image_url",
                 "image_url": {"url": format!("data:image/jpeg;base64,{}", base64(jpeg))}},
            ]),
        };
        let mut body = json!({
            "stream": true,
            // Cap output tokens so prompt + reply stay within the local context window.
            "max_tokens": 4096,
            "messages": [
                {"role": "system", "content": request.system},
                {"role": "user", "content": content},
            ],
        });
        if let Some(schema) = &request.schema {
            body["response_format"] = json!({"type": "json_schema",
                "json_schema": {"name": "reply", "strict": true, "schema": schema}});
        }
        // The request runs on its own thread and hands over the reply line by line, so a cancel is seen at once,
        // even while the server is still reading a long prompt and has sent nothing yet. When the reader gives up,
        // that thread's next hand-over fails and it drops the connection, which stops the server generating.
        let (lines, rx) = std::sync::mpsc::channel::<Result<String>>();
        let url = self.url("/v1/chat/completions");
        let auth = format!("Bearer {}", key.trim());
        let body = body.to_string();
        std::thread::spawn(move || {
            let response = ureq::post(&url)
                .timeout(Duration::from_secs(1800))
                .set("Authorization", &auth)
                .set("Content-Type", "application/json")
                .send_string(&body);
            let response = match response {
                Ok(r) => r,
                Err(ureq::Error::Status(code, r)) => {
                    let why = r.into_string().unwrap_or_default();
                    let _ = lines.send(Err(format!("model server error {code}: {why}").into()));
                    return;
                }
                Err(e) => {
                    let _ = lines.send(Err(e.into()));
                    return;
                }
            };
            for line in BufReader::new(response.into_reader()).lines() {
                let line = line.map_err(|e| format!("the model server's reply broke off: {e}").into());
                let failed = line.is_err();
                if lines.send(line).is_err() || failed {
                    return;
                }
            }
        });
        read_stream(&rx, &request.cancel, on_text)
    }
}

/// The last `lines` lines of a text file, reading no more than its last 16 KB.
fn tail(path: &std::path::Path, lines: usize) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = std::fs::File::open(path)?;
        let from = file.metadata()?.len().saturating_sub(16 * 1024);
        file.seek(SeekFrom::Start(from))?;
        let mut bytes = Vec::new();
        file.take(16 * 1024).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    let text = String::from_utf8_lossy(&read().unwrap_or_default()).into_owned();
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].iter().map(|l| l.to_string()).collect()
}

/// What the temperature guard saw when it stopped the model, for the record.
fn guard_report(log: Option<&std::path::Path>) -> String {
    let Some(log) = log else { return String::new() };
    let lines = tail(log, 5);
    let reading = lines.iter().rev().find(|l| l.contains("junction=")).map_or("", String::as_str);
    format!(" Last reading: {reading}. Guard log: {}", log.display())
}

/// Holds at most one loaded local model server and enforces thermal cooling.
#[derive(Default)]
pub struct Keeper {
    loaded: Option<(Provider, Server)>,
    cooling_until: Option<Instant>,
    /// The guard's last reading, repeated while local models are refused.
    report: String,
}

impl Keeper {
    pub fn new() -> Self {
        Self::default()
    }

    /// Which local model currently has a live server process (no HTTP check).
    pub fn loaded(&mut self) -> Option<Provider> {
        let (provider, server) = self.loaded.as_mut()?;
        server.process_running().then_some(*provider)
    }

    /// Stop and drop any loaded local server. Thermal cooling still applies.
    pub fn unload(&mut self) {
        if let Some((_, mut server)) = self.loaded.take()
            && !server.process_running()
            && server.overheated()
        {
            self.start_cooling(server.watch_log.as_deref());
        }
    }

    /// The wait counts from the guard's last line, so a stop that happened long
    /// ago and is only noticed now does not block the next question.
    fn start_cooling(&mut self, log: Option<&std::path::Path>) {
        let age = log
            .and_then(|p| std::fs::metadata(p).ok()?.modified().ok()?.elapsed().ok())
            .unwrap_or_default();
        self.cooling_until = Some(Instant::now() + COOLING.saturating_sub(age));
        self.report = guard_report(log);
    }

    fn check_cooling(&mut self) -> Result<()> {
        let Some(until) = self.cooling_until else {
            return Ok(());
        };
        let now = Instant::now();
        if now >= until {
            self.cooling_until = None;
            return Ok(());
        }
        let secs = ((until - now).as_millis() as u64).div_ceil(1000).max(1);
        Err(format!(
            "the temperature guard stopped the model; wait {secs} seconds before starting a local model.{}",
            self.report
        )
        .into())
    }

    /// Ensure `provider` is loaded and alive, unloading any other server first.
    pub fn ensure(&mut self, provider: Provider, model: &LocalModel) -> Result<()> {
        self.ensure_with(provider, model, &AtomicBool::new(false), || Ok(()))
    }

    /// Like `ensure`, running `before_start` after dropping any old server and before the new one starts.
    /// `cancel` is checked between the steps and while the model loads: a cancelled load returns "stopped" and
    /// keeps loading in the background, so the next question waits for it instead of starting it again.
    pub fn ensure_with(
        &mut self,
        provider: Provider,
        model: &LocalModel,
        cancel: &AtomicBool,
        before_start: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        self.check_cooling()?;
        if cancel.load(Ordering::Relaxed) {
            return Err("stopped".into());
        }
        if let Some((current, server)) = &mut self.loaded
            && *current == provider
        {
            if !server.ready && server.process_running() {
                return self.finish_loading(model, cancel);
            }
            if server.ready && server.alive(model) {
                return Ok(());
            }
        }
        if let Some((_, mut old)) = self.loaded.take() {
            // Only wait up to 1 s for the watcher when the server process is already dead.
            let overheated = if old.process_running() {
                old.overheated()
            } else {
                old.wait_overheated()
            };
            let log = old.watch_log.clone();
            drop(old);
            if overheated {
                self.start_cooling(log.as_deref());
                self.check_cooling()?;
            }
        }
        before_start()?;
        if cancel.load(Ordering::Relaxed) {
            return Err("stopped".into());
        }
        self.loaded = Some((provider, model.spawn()?));
        self.finish_loading(model, cancel)
    }

    /// Wait for the server in `loaded` to answer. Cancelled: it keeps loading. Failed: it is dropped.
    fn finish_loading(&mut self, model: &LocalModel, cancel: &AtomicBool) -> Result<()> {
        let Some((_, server)) = &mut self.loaded else {
            return Err("no model is loading".into());
        };
        match model.wait_ready(server, cancel) {
            Ok(()) => Ok(()),
            Err(e) if cancel.load(Ordering::Relaxed) => Err(e),
            Err(e) => {
                self.loaded = None; // stops what is left of it
                if e.downcast_ref::<Overheated>().is_some() {
                    self.start_cooling(Some(&model.watch_log));
                    self.check_cooling()?;
                }
                Err(e)
            }
        }
    }

    /// Send a request to the loaded server for `provider`. Never starts one.
    pub fn complete(
        &mut self,
        provider: Provider,
        model: &LocalModel,
        request: &Request,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<String> {
        let Some((loaded, server)) = &mut self.loaded else {
            return Err(format!("{} is not loaded", provider.name()).into());
        };
        if *loaded != provider {
            return Err(format!("{} is not loaded", provider.name()).into());
        }
        let result = if server.process_running() {
            model.complete(request, on_text)
        } else {
            Err("the model server is not running".into())
        };
        match result {
            Ok(reply) => Ok(reply),
            Err(e) => {
                if request.cancel.load(Ordering::Relaxed) || e.to_string() == "stopped" {
                    return Err("stopped".into());
                }
                if !server.alive(model) {
                    let overheated = server.wait_overheated();
                    let log = server.watch_log.clone();
                    self.loaded = None;
                    if overheated {
                        self.start_cooling(log.as_deref());
                        return Err(format!(
                            "the model server died (stopped by the temperature guard; wait {} seconds); see {}.{}",
                            COOLING.as_secs(),
                            model.log.display(),
                            self.report
                        )
                        .into());
                    }
                    return Err(format!(
                        "the model server died ({e}); see {}",
                        model.log.display()
                    )
                    .into());
                }
                Err(e)
            }
        }
    }
}

/// Read server-sent events from an OpenAI-style streaming reply, a line at a time from `lines`. The cancel flag
/// is checked every 100 ms, whether or not anything arrives.
fn read_stream(
    lines: &std::sync::mpsc::Receiver<Result<String>>,
    cancel: &AtomicBool,
    on_text: &mut dyn FnMut(&str),
) -> Result<String> {
    use std::sync::mpsc::RecvTimeoutError;
    let mut reply = String::new();
    let mut cut_off = false;
    loop {
        // Returning drops the receiver, so the request's thread drops the connection.
        if cancel.load(Ordering::Relaxed) {
            return Err("stopped".into());
        }
        let line = match lines.recv_timeout(Duration::from_millis(100)) {
            Ok(line) => line?,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let Some(data) = line.strip_prefix("data:").map(str::trim) else { continue };
        if data == "[DONE]" {
            if cut_off {
                reply += "\n[reply cut off at the length limit]";
            }
            return match reply.trim() {
                "" => Err("the model returned no answer".into()),
                _ => Ok(reply),
            };
        }
        let event: Value = serde_json::from_str(data)?;
        if let Some(error) = event.get("error") {
            return Err(format!("model server error: {error}").into());
        }
        let choice = &event["choices"][0];
        cut_off |= choice["finish_reason"] == "length";
        if let Some(text) = choice["delta"]["content"].as_str() {
            reply += text;
            on_text(text);
        }
    }
    Err("the model's reply ended early".into())
}

/// A new, empty folder only this user can open, so no project files can
/// influence the session.
fn private_folder() -> Result<PathBuf> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let folder = std::env::temp_dir().join(format!(
        "ctfdeck-llm-{}-{nanos}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    // Fails if it already exists.
    std::fs::DirBuilder::new().mode(0o700).create(&folder)?;
    Ok(folder)
}

/// Ask Claude Code, with every tool and customisation switched off.
pub fn claude(request: &Request, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    claude_with("claude", request, on_text)
}

/// The same, with the program named (so a test can stand in for it). The answer is passed on as it is written,
/// not when the program exits: a spoken reply starts at the first sentence instead of after the last.
fn claude_with(program: &str, request: &Request, on_text: &mut dyn FnMut(&str)) -> Result<String> {
    let mut content = vec![json!({"type": "text", "text": request.prompt})];
    if let Some(jpeg) = &request.image {
        content.push(json!({"type": "image", "source": {
            "type": "base64", "media_type": "image/jpeg", "data": base64(jpeg)}}));
    }
    let message = json!({"type": "user", "message": {"role": "user", "content": content}});

    let folder = private_folder()?;
    let tools = if request.web { "WebSearch" } else { "" };
    let mut command = Command::new("timeout");
    command
        // `--foreground` keeps Claude in this process group, so it is stopped with us.
        .args(["--foreground", "600", program, "-p", "--safe-mode", "--tools", tools])
        .args(if request.web { vec!["--allowedTools", "WebSearch"] } else { vec![] })
        .args(match (request.model, std::env::var("CTFDECK_CLAUDE_MODEL").ok().filter(|m| m.starts_with("claude-"))) {
            // An explicit choice for a test run (CTFDECK_CLAUDE_MODEL=claude-opus-4-8) wins over the built-in one.
            (_, Some(m)) => vec!["--model".to_string(), m],
            (Some(m), None) => vec!["--model".to_string(), m.to_string()],
            (None, None) => vec![],
        })
        .args(["--strict-mcp-config", "--input-format", "stream-json"])
        .args(["--output-format", "stream-json", "--verbose", "--include-partial-messages"])
        .args(["--no-session-persistence", "--system-prompt", &request.system])
        .current_dir(&folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = process::spawn_detached(&mut command)?;
    let group = child.id() as i32;
    let mut stdin = child.stdin.take().expect("piped");
    let line = format!("{message}\n");
    let writer = std::thread::spawn(move || stdin.write_all(line.as_bytes()));
    let (cancel, finished) = (request.cancel.clone(), Arc::new(AtomicBool::new(false)));
    let done = finished.clone();
    let watcher = std::thread::spawn(move || {
        while !done.load(Ordering::SeqCst) {
            if cancel.load(Ordering::SeqCst) {
                // SAFETY: `kill` has no memory effects; the group is Claude's own.
                unsafe { libc::kill(-group, libc::SIGKILL) };
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });
    // Read the answer line by line while Claude works. The error stream is read on its own thread so that
    // neither pipe can fill up and stall the other.
    let mut stderr = child.stderr.take().expect("piped");
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut stderr, &mut text);
        text
    });
    let stdout = child.stdout.take().expect("piped");
    let (mut result, mut streamed) = (None::<Value>, false);
    for line in std::io::BufRead::lines(std::io::BufReader::new(stdout)) {
        let Ok(line) = line else { break };
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        match v["type"].as_str() {
            Some("stream_event") => {
                let delta = &v["event"]["delta"];
                if v["event"]["type"] == "content_block_delta" && delta["type"] == "text_delta" {
                    if let Some(piece) = delta["text"].as_str() {
                        streamed = true;
                        on_text(piece);
                    }
                }
            }
            Some("result") => result = Some(v),
            _ => {}
        }
    }
    let _ = child.wait();
    finished.store(true, Ordering::SeqCst);
    let _ = watcher.join();
    process::unregister(group);
    let _ = writer.join();
    let _ = std::fs::remove_dir_all(&folder);
    let why = errors.join().unwrap_or_default();
    if request.cancel.load(Ordering::SeqCst) {
        return Err("stopped".into());
    }

    match result {
        Some(v) if v["is_error"] != true => {
            let text = v["result"].as_str().ok_or("Claude returned no text")?.to_string();
            if !streamed {
                on_text(&text); // this version of Claude Code sent no partial pieces: the whole answer at the end
            }
            Ok(text)
        }
        Some(v) => Err(format!("Claude: {}", v["result"].as_str().unwrap_or("error")).into()),
        None => Err(format!("Claude Code failed: {}", crate::memory::shorten(why.trim(), 500)).into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    #[test]
    fn only_a_web_request_gets_the_search_tool() {
        let dir = temp_dir("fake-claude-args");
        let (script, log) = (dir.join("claude"), dir.join("args"));
        std::fs::write(&script, format!("#!/bin/sh\ncat >/dev/null &\necho \"$@\" > {}\nprintf '%s\\n' '{{\"type\":\"result\",\"is_error\":false,\"result\":\"ok\"}}'\n", log.display())).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut request = test_request(Arc::new(AtomicBool::new(false)));
        claude_with(script.to_str().unwrap(), &request, &mut |_| {}).unwrap();
        let plain = std::fs::read_to_string(&log).unwrap();
        assert!(!plain.contains("WebSearch"), "{plain}");
        request.web = true;
        claude_with(script.to_str().unwrap(), &request, &mut |_| {}).unwrap();
        let web = std::fs::read_to_string(&log).unwrap();
        assert!(web.contains("--tools WebSearch --allowedTools WebSearch"), "{web}");
        // No model named: the login's default. A named one is passed on.
        assert!(!plain.contains("--model"), "{plain}");
        request.model = Some(SONNET);
        claude_with(script.to_str().unwrap(), &request, &mut |_| {}).unwrap();
        assert!(std::fs::read_to_string(&log).unwrap().contains("--model claude-sonnet-5-5"));
    }

    #[test]
    fn claude_is_passed_on_as_it_is_written_not_when_it_ends() {
        let dir = temp_dir("fake-claude");
        let script = dir.join("claude");
        // Two pieces a moment apart, then the result: what Claude Code prints with partial messages on.
        std::fs::write(&script, "#!/bin/sh\ncat >/dev/null &\nprintf '%s\\n' '{\"type\":\"stream_event\",\"event\":{\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello \"}}}'\nsleep 1\nprintf '%s\\n' '{\"type\":\"stream_event\",\"event\":{\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"there.\"}}}'\nprintf '%s\\n' '{\"type\":\"result\",\"is_error\":false,\"result\":\"Hello there.\"}'\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let started = Instant::now();
        let mut seen: Vec<(String, Duration)> = vec![];
        let text = claude_with(script.to_str().unwrap(), &test_request(Arc::new(AtomicBool::new(false))), &mut |t| seen.push((t.to_string(), started.elapsed()))).unwrap();
        assert_eq!(text, "Hello there.");
        assert_eq!(seen.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["Hello ", "there."]);
        assert!(seen[0].1 < Duration::from_millis(800), "the first piece came only when the program ended: {:?}", seen[0].1);
        // A version that sends no partial pieces still gets the whole answer, once.
        std::fs::write(&script, "#!/bin/sh\ncat >/dev/null &\nprintf '%s\\n' '{\"type\":\"result\",\"is_error\":false,\"result\":\"All at once.\"}'\n").unwrap();
        let mut pieces = vec![];
        claude_with(script.to_str().unwrap(), &test_request(Arc::new(AtomicBool::new(false))), &mut |t| pieces.push(t.to_string())).unwrap();
        assert_eq!(pieces, ["All at once."]);
        // A failure still says why.
        std::fs::write(&script, "#!/bin/sh\ncat >/dev/null &\necho 'no login' >&2\nexit 3\n").unwrap();
        let err = claude_with(script.to_str().unwrap(), &test_request(Arc::new(AtomicBool::new(false))), &mut |_| {}).unwrap_err().to_string();
        assert!(err.contains("no login"), "{err}");
    }

    fn temp_dir(label: &str) -> PathBuf {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ctfdeck-llm-test-{}-{label}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn free_port() -> u16 {
        TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    fn write_executable(path: &Path, body: &str) {
        std::fs::write(path, body).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
    }

    fn write_fake_py(path: &Path) {
        std::fs::write(
            path,
            r#"import http.server, os, sys, time

class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        unhealthy = sys.argv[3] if len(sys.argv) > 3 else ""
        if self.path == "/health" and not (unhealthy and os.path.exists(unhealthy)):
            self.send_response(200)
            self.end_headers()
            self.wfile.write(b"ok")
        else:
            self.send_response(503)
            self.end_headers()

    def do_POST(self):
        n = int(self.headers.get("Content-Length", 0))
        self.rfile.read(n)
        die = sys.argv[2] if len(sys.argv) > 2 else ""
        if die and os.path.exists(die):
            os._exit(1)
        trigger = sys.argv[4] if len(sys.argv) > 4 else ""
        if trigger and os.path.exists(trigger):
            open(trigger + ".go", "w").close()
            time.sleep(10)
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        self.wfile.write(b'data: {"choices":[{"delta":{"content":"hi"}}]}\n\n')
        self.wfile.write(b'data: {"choices":[{"delta":{"content":"!"}}]}\n\n')
        self.wfile.write(b'data: [DONE]\n')
        self.wfile.flush()

    def log_message(self, *args):
        pass

class S(http.server.HTTPServer):
    allow_reuse_address = True

S(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
"#,
        )
        .unwrap();
    }

    struct FakeFiles {
        model: LocalModel,
        pid: PathBuf,
        starts: PathBuf,
        die: PathBuf,
        unhealthy: PathBuf,
        trigger: PathBuf,
    }

    fn setup_fake(dir: &Path, port: u16, with_watcher: bool) -> FakeFiles {
        let py = dir.join("server.py");
        write_fake_py(&py);
        let pid = dir.join("server.pid");
        let starts = dir.join("starts.log");
        let die = dir.join("die");
        let unhealthy = dir.join("unhealthy");
        let trigger = dir.join("arm");
        let server = dir.join("server.sh");
        write_executable(
            &server,
            &format!(
                "#!/bin/sh\nrm -f \"{}\"\necho $$ > \"{}\"\necho $$ >> \"{}\"\nexec python3 \"{}\" {port} \"{}\" \"{}\" \"{}\"\n",
                unhealthy.display(),
                pid.display(),
                starts.display(),
                py.display(),
                die.display(),
                unhealthy.display(),
                trigger.display(),
            ),
        );
        let key_file = dir.join("api-key");
        std::fs::write(&key_file, "test-key").unwrap();
        let watcher = dir.join("watcher.sh");
        if with_watcher {
            write_executable(
                &watcher,
                &format!(
                    "#!/bin/sh\nwhile [ ! -f \"{}\" ]; do sleep 0.02; done\nkill -9 \"$(cat \"{}\")\" 2>/dev/null || true\nexit 2\n",
                    dir.join("overheat").display(),
                    pid.display(),
                ),
            );
        }
        FakeFiles {
            model: LocalModel {
                port,
                server,
                key_file,
                watcher,
                log: dir.join("server.log"),
                watch_log: dir.join("watch.log"),
                args: &[],
            },
            pid,
            starts,
            die,
            unhealthy,
            trigger,
        }
    }

    fn start_count(starts: &Path) -> usize {
        std::fs::read_to_string(starts).map_or(0, |s| s.lines().count())
    }

    fn wait_until(timeout: Duration, mut pred: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if pred() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        pred()
    }

    fn test_request(cancel: Arc<AtomicBool>) -> Request {
        Request {
            system: "sys".into(),
            prompt: "hi".into(),
            image: None,
            schema: None,
            cancel,
            web: false,
            model: None,
        }
    }

    /// The lines of `text`, as the request's thread would hand them over.
    fn lines_of(text: &str) -> std::sync::mpsc::Receiver<Result<String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        for line in text.lines() {
            tx.send(Ok(line.to_string())).unwrap();
        }
        rx
    }

    #[test]
    fn a_cancel_reaches_a_reply_that_has_not_started() {
        // Nothing ever arrives (the server is still reading the prompt): the cancel must still be seen.
        let (_tx, rx) = std::sync::mpsc::channel::<Result<String>>();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            flag.store(true, Ordering::SeqCst);
        });
        let started = Instant::now();
        let err = read_stream(&rx, &cancel, &mut |_| {}).unwrap_err().to_string();
        assert_eq!(err, "stopped");
        assert!(started.elapsed() < Duration::from_secs(1), "{:?}", started.elapsed());
    }

    #[test]
    fn a_cancel_reaches_a_model_that_is_loading_or_reading_the_prompt() {
        // Loading: a server that never answers /health.
        let dir = temp_dir("cancel-load");
        let server = dir.join("server.sh");
        let starts = dir.join("starts.log");
        write_executable(
            &server,
            &format!("#!/bin/sh\necho $$ >> \"{}\"\nexec python3 -c \"import time; time.sleep(60)\"\n", starts.display()),
        );
        let key_file = dir.join("api-key");
        std::fs::write(&key_file, "test-key").unwrap();
        let model = LocalModel {
            port: free_port(),
            server,
            key_file,
            watcher: dir.join("no-watcher"),
            log: dir.join("server.log"),
            watch_log: dir.join("watch.log"),
            args: &[],
        };
        let mut keeper = Keeper::new();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            flag.store(true, Ordering::SeqCst);
        });
        let started = Instant::now();
        let err = keeper.ensure_with(Provider::Inkling, &model, &cancel, || Ok(())).unwrap_err().to_string();
        assert_eq!(err, "stopped");
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
        // It keeps loading for the next question rather than being started again.
        assert_eq!(keeper.loaded(), Some(Provider::Inkling));
        let err = keeper.ensure_with(Provider::Inkling, &model, &cancel, || Ok(())).unwrap_err().to_string();
        assert_eq!(err, "stopped");
        assert_eq!(start_count(&starts), 1);
        keeper.unload();

        // Reading the prompt: the fake server waits 10 s before its first byte.
        let fake = setup_fake(&dir, free_port(), false);
        let mut keeper = Keeper::new();
        keeper.ensure(Provider::Inkling, &fake.model).unwrap();
        std::fs::write(&fake.trigger, "").unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            flag.store(true, Ordering::SeqCst);
        });
        let started = Instant::now();
        let err = keeper.complete(Provider::Inkling, &fake.model, &test_request(cancel), &mut |_| {}).unwrap_err().to_string();
        assert_eq!(err, "stopped");
        assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
        keeper.unload();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_streamed_replies() {
        let no = AtomicBool::new(false);
        let ok = "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"hm\"}}]}\n\n\
                  data: {\"choices\":[{\"delta\":{\"content\":\"hel\"}}]}\n\
                  data: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\n\
                  data: [DONE]\n";
        let mut seen = String::new();
        assert_eq!(read_stream(&lines_of(ok), &no, &mut |t| seen += t).unwrap(), "hello");
        assert_eq!(seen, "hello");
        let yes = AtomicBool::new(true);
        assert!(read_stream(&lines_of(ok), &yes, &mut |_| {}).is_err());
        let broken = "data: {\"choices\":[{\"delta\":{\"content\":\"hel\"}}]}\n";
        assert!(read_stream(&lines_of(broken), &no, &mut |_| {}).is_err());
        assert!(read_stream(&lines_of("data: [DONE]\n"), &no, &mut |_| {}).is_err());
    }

    #[test]
    fn keeper_reuses_live_server_and_restarts_dead_one() {
        let dir = temp_dir("reuse");
        let fake = setup_fake(&dir, free_port(), false);
        let mut keeper = Keeper::new();
        assert_eq!(keeper.loaded(), None);

        keeper.ensure(Provider::Inkling, &fake.model).unwrap();
        assert_eq!(keeper.loaded(), Some(Provider::Inkling));
        assert_eq!(start_count(&fake.starts), 1);

        // Second ensure with same live provider reuses the existing server.
        keeper.ensure(Provider::Inkling, &fake.model).unwrap();
        assert_eq!(start_count(&fake.starts), 1);

        let first_pid: i32 = std::fs::read_to_string(&fake.pid).unwrap().trim().parse().unwrap();
        // SAFETY: killing the child spawned for this test.
        unsafe { libc::kill(first_pid, libc::SIGKILL) };
        assert!(wait_until(Duration::from_secs(3), || keeper.loaded().is_none()));

        keeper.ensure(Provider::Inkling, &fake.model).unwrap();
        assert_eq!(keeper.loaded(), Some(Provider::Inkling));
        assert_eq!(start_count(&fake.starts), 2);
        let second_pid: i32 = std::fs::read_to_string(&fake.pid).unwrap().trim().parse().unwrap();
        assert_ne!(first_pid, second_pid);

        keeper.unload();
        assert_eq!(keeper.loaded(), None);
        drop(keeper);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeper_stops_unhealthy_owned_server_before_restart() {
        let dir = temp_dir("unhealthy");
        let fake = setup_fake(&dir, free_port(), false);
        let mut keeper = Keeper::new();

        keeper.ensure(Provider::Inkling, &fake.model).unwrap();
        let first_pid: i32 = std::fs::read_to_string(&fake.pid).unwrap().trim().parse().unwrap();

        // Still running, but `/health` now answers 503.
        std::fs::write(&fake.unhealthy, "1").unwrap();
        assert_eq!(keeper.loaded(), Some(Provider::Inkling));

        keeper.ensure(Provider::Inkling, &fake.model).unwrap();
        assert_eq!(start_count(&fake.starts), 2);
        // The old process was stopped and reaped before starting the replacement.
        // SAFETY: checking whether the reaped pid still exists.
        assert_eq!(unsafe { libc::kill(first_pid, 0) }, -1);

        drop(keeper);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeper_detects_overheating_watcher_and_cools() {
        let dir = temp_dir("overheat");
        let fake = setup_fake(&dir, free_port(), true);
        let other_dir = dir.join("other");
        std::fs::create_dir_all(&other_dir).unwrap();
        let other = setup_fake(&other_dir, free_port(), false);

        let mut keeper = Keeper::new();
        keeper.ensure(Provider::Inkling, &fake.model).unwrap();
        assert_eq!(start_count(&fake.starts), 1);

        std::fs::write(dir.join("overheat"), "1").unwrap();
        assert!(wait_until(Duration::from_secs(3), || keeper.loaded().is_none()));

        let err = keeper.ensure(Provider::Inkling, &fake.model).unwrap_err().to_string();
        assert!(err.contains("temperature guard"), "{err}");
        assert!(err.contains("seconds"), "{err}");
        assert_eq!(start_count(&fake.starts), 1);

        // Every local model is refused while cooling, even after unload().
        let err2 = keeper.ensure(Provider::Qwen, &other.model).unwrap_err().to_string();
        assert!(err2.contains("temperature guard"), "{err2}");
        assert!(err2.contains("seconds"), "{err2}");
        assert_eq!(start_count(&other.starts), 0);

        keeper.unload();
        let err3 = keeper.ensure(Provider::Qwen, &other.model).unwrap_err().to_string();
        assert!(err3.contains("temperature guard"), "{err3}");
        assert_eq!(start_count(&other.starts), 0);

        drop(keeper);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeper_detects_overheating_while_loading() {
        let dir = temp_dir("overheat-start");
        let pid = dir.join("server.pid");
        let starts = dir.join("starts.log");
        let server = dir.join("server.sh");
        let watcher = dir.join("watcher.sh");
        let key_file = dir.join("api-key");
        std::fs::write(&key_file, "test-key").unwrap();
        write_executable(
            &server,
            &format!(
                "#!/bin/sh\necho $$ > \"{}\"\necho $$ >> \"{}\"\nexec python3 -c \"import time; time.sleep(60)\"\n",
                pid.display(),
                starts.display(),
            ),
        );
        write_executable(
            &watcher,
            &format!(
                "#!/bin/sh\nwhile [ ! -s \"{}\" ]; do sleep 0.02; done\nsleep 0.05\nkill -9 \"$(cat \"{}\")\" 2>/dev/null || true\nexit 2\n",
                pid.display(),
                pid.display(),
            ),
        );
        let model = LocalModel {
            port: free_port(),
            server,
            key_file,
            watcher,
            log: dir.join("server.log"),
            watch_log: dir.join("watch.log"),
            args: &[],
        };

        let mut keeper = Keeper::new();
        let err = keeper.ensure(Provider::Inkling, &model).unwrap_err().to_string();
        assert!(err.contains("temperature guard"), "{err}");
        assert_eq!(start_count(&starts), 1);

        let err2 = keeper.ensure(Provider::Qwen, &model).unwrap_err().to_string();
        assert!(err2.contains("seconds"), "{err2}");
        assert_eq!(start_count(&starts), 1);

        drop(keeper);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeper_complete_never_starts_and_reports_death() {
        let dir = temp_dir("complete");
        let fake = setup_fake(&dir, free_port(), false);
        let mut keeper = Keeper::new();

        // Not loaded: complete must fail without starting a server.
        let cancel = Arc::new(AtomicBool::new(false));
        assert!(keeper.complete(Provider::Inkling, &fake.model, &test_request(cancel.clone()), &mut |_| {}).is_err());
        assert_eq!(start_count(&fake.starts), 0);

        keeper.ensure(Provider::Inkling, &fake.model).unwrap();
        assert_eq!(start_count(&fake.starts), 1);

        // Wrong provider: fails without starting.
        assert!(keeper.complete(Provider::Qwen, &fake.model, &test_request(cancel.clone()), &mut |_| {}).is_err());
        assert_eq!(start_count(&fake.starts), 1);

        // Normal completion works.
        let mut streamed = String::new();
        let reply = keeper
            .complete(Provider::Inkling, &fake.model, &test_request(cancel.clone()), &mut |t| {
                streamed += t;
            })
            .unwrap();
        assert_eq!(reply, "hi!");
        assert_eq!(streamed, "hi!");

        // Cancelled request stays "stopped".
        let cancel_mid = Arc::new(AtomicBool::new(false));
        let flag = cancel_mid.clone();
        let err = keeper
            .complete(Provider::Inkling, &fake.model, &test_request(cancel_mid), &mut |_| {
                flag.store(true, Ordering::SeqCst);
            })
            .unwrap_err()
            .to_string();
        assert_eq!(err, "stopped");
        assert_eq!(keeper.loaded(), Some(Provider::Inkling));

        // Server dies during request (not overheated): reports death and names log file.
        std::fs::write(&fake.die, "1").unwrap();
        let err = keeper
            .complete(Provider::Inkling, &fake.model, &test_request(cancel), &mut |_| {})
            .unwrap_err()
            .to_string();
        assert!(err.contains("died"), "{err}");
        assert!(err.contains(&fake.model.log.display().to_string()), "{err}");
        assert!(!err.contains("temperature guard"), "{err}");
        assert_eq!(keeper.loaded(), None);

        drop(keeper);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeper_complete_reports_overheating_death() {
        let dir = temp_dir("complete-overheat");
        let fake = setup_fake(&dir, free_port(), true);
        // Rewire watcher to fire when `arm.go` appears during POST.
        write_executable(
            &fake.model.watcher,
            &format!(
                "#!/bin/sh\nwhile [ ! -f \"{}.go\" ]; do sleep 0.02; done\nkill -9 \"$(cat \"{}\")\" 2>/dev/null || true\nexit 2\n",
                fake.trigger.display(),
                fake.pid.display(),
            ),
        );
        std::fs::write(&fake.trigger, "1").unwrap();

        let mut keeper = Keeper::new();
        keeper.ensure(Provider::Inkling, &fake.model).unwrap();

        let err = keeper
            .complete(
                Provider::Inkling,
                &fake.model,
                &test_request(Arc::new(AtomicBool::new(false))),
                &mut |_| {},
            )
            .unwrap_err()
            .to_string();
        assert!(err.contains("died"), "{err}");
        assert!(err.contains("temperature guard"), "{err}");
        assert!(err.contains(&fake.model.log.display().to_string()), "{err}");

        // Cooling is now active.
        let err2 = keeper.ensure(Provider::Inkling, &fake.model).unwrap_err().to_string();
        assert!(err2.contains("temperature guard"), "{err2}");
        assert!(err2.contains("seconds"), "{err2}");
        assert_eq!(start_count(&fake.starts), 1);

        drop(keeper);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn guard_output_is_kept_and_reported() {
        let dir = temp_dir("watchlog");
        let fake = setup_fake(&dir, free_port(), true);
        write_executable(
            &fake.model.watcher,
            &format!(
                "#!/bin/sh\necho '04:00:00 junction=60C mem=70C'\nwhile [ ! -f \"{}\" ]; do sleep 0.02; done\n\
                 echo '04:00:09 junction=80C mem=96C'\necho 'OVERHEAT: stopping server'\nkill -9 \"$(cat \"{}\")\"\nexit 2\n",
                dir.join("overheat").display(),
                fake.pid.display(),
            ),
        );
        let model = &fake.model;
        std::fs::write(&model.watch_log, "earlier session\n").unwrap();
        let mut keeper = Keeper::new();
        keeper.ensure(Provider::Inkling, model).unwrap();
        std::fs::write(dir.join("overheat"), "1").unwrap();
        assert!(wait_until(Duration::from_secs(3), || keeper.loaded().is_none()));
        let error = keeper.ensure(Provider::Inkling, model).unwrap_err().to_string();
        assert!(error.contains("mem=96C") && error.contains("watch.log"), "{error}");
        let lines = model.watch_tail(100);
        assert_eq!(lines.first().unwrap(), "earlier session");
        assert_eq!(lines.last().unwrap(), "OVERHEAT: stopping server");
        assert_eq!(model.watch_tail(1).len(), 1);

        // A stop noticed long after it happened does not block a new start.
        let mut later = Keeper::new();
        let old = SystemTime::now() - COOLING * 2;
        let file = std::fs::File::options().append(true).open(&model.watch_log).unwrap();
        file.set_modified(old).unwrap();
        later.start_cooling(Some(&model.watch_log));
        later.check_cooling().unwrap();

        drop(keeper);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
