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
        if self.is_local() { 30_000 } else { 120_000 }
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
}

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
}

/// A running local server. Dropping it stops the server and frees video memory.
pub struct Server {
    children: Vec<Child>,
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
        let mut server = Server { children: Vec::new() };
        if self.healthy() {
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
        command.stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log);
        let child = process::spawn_detached(&mut command)?;
        server.children.push(child);
        if self.watcher.is_file() {
            let mut command = Command::new(&self.watcher);
            command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            server.children.push(process::spawn_detached(&mut command)?);
        }
        let started = Instant::now();
        while !self.healthy() {
            if server.children[0].try_wait()?.is_some() {
                return Err(format!("the model server stopped; see {}", self.log.display()).into());
            }
            if started.elapsed() > Duration::from_secs(300) {
                return Err("the model did not load within 5 minutes".into());
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        Ok(server)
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
            "max_tokens": 8192,
            "messages": [
                {"role": "system", "content": request.system},
                {"role": "user", "content": content},
            ],
        });
        if let Some(schema) = &request.schema {
            body["response_format"] = json!({"type": "json_schema",
                "json_schema": {"name": "reply", "strict": true, "schema": schema}});
        }
        let response = ureq::post(&self.url("/v1/chat/completions"))
            .timeout(Duration::from_secs(1800))
            .set("Authorization", &format!("Bearer {}", key.trim()))
            .set("Content-Type", "application/json")
            .send_string(&body.to_string());
        let response = match response {
            Ok(r) => r,
            Err(ureq::Error::Status(code, r)) => {
                let why = r.into_string().unwrap_or_default();
                return Err(format!("model server error {code}: {why}").into());
            }
            Err(e) => return Err(e.into()),
        };
        read_stream(BufReader::new(response.into_reader()), &request.cancel, on_text)
    }
}

/// Read server-sent events from an OpenAI-style streaming reply.
fn read_stream(
    reader: impl BufRead,
    cancel: &AtomicBool,
    on_text: &mut dyn FnMut(&str),
) -> Result<String> {
    let mut reply = String::new();
    let mut cut_off = false;
    for line in reader.lines() {
        // Returning drops the connection, which makes the server stop generating.
        if cancel.load(Ordering::Relaxed) {
            return Err("stopped".into());
        }
        let line = line?;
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
    let mut content = vec![json!({"type": "text", "text": request.prompt})];
    if let Some(jpeg) = &request.image {
        content.push(json!({"type": "image", "source": {
            "type": "base64", "media_type": "image/jpeg", "data": base64(jpeg)}}));
    }
    let message = json!({"type": "user", "message": {"role": "user", "content": content}});

    let folder = private_folder()?;
    let mut command = Command::new("timeout");
    command
        // `--foreground` keeps Claude in this process group, so it is stopped with us.
        .args(["--foreground", "600", "claude", "-p", "--safe-mode", "--tools", ""])
        .args(["--strict-mcp-config", "--input-format", "stream-json"])
        .args(["--output-format", "stream-json", "--verbose"])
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
    let output = child.wait_with_output();
    finished.store(true, Ordering::SeqCst);
    let _ = watcher.join();
    process::unregister(group);
    let _ = writer.join();
    let _ = std::fs::remove_dir_all(&folder);
    let output = output?;
    if request.cancel.load(Ordering::SeqCst) {
        return Err("stopped".into());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let result = stdout
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|v| v["type"] == "result");
    match result {
        Some(v) if v["is_error"] != true => {
            let text = v["result"].as_str().ok_or("Claude returned no text")?.to_string();
            on_text(&text);
            Ok(text)
        }
        Some(v) => Err(format!("Claude: {}", v["result"].as_str().unwrap_or("error")).into()),
        None => {
            let why = String::from_utf8_lossy(&output.stderr);
            Err(format!("Claude Code failed: {}", crate::memory::shorten(why.trim(), 500)).into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_streamed_replies() {
        let no = AtomicBool::new(false);
        let ok = "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"hm\"}}]}\n\n\
                  data: {\"choices\":[{\"delta\":{\"content\":\"hel\"}}]}\n\
                  data: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\n\
                  data: [DONE]\n";
        let mut seen = String::new();
        assert_eq!(read_stream(ok.as_bytes(), &no, &mut |t| seen += t).unwrap(), "hello");
        assert_eq!(seen, "hello");
        let yes = AtomicBool::new(true);
        assert!(read_stream(ok.as_bytes(), &yes, &mut |_| {}).is_err());
        let broken = "data: {\"choices\":[{\"delta\":{\"content\":\"hel\"}}]}\n";
        assert!(read_stream(broken.as_bytes(), &no, &mut |_| {}).is_err());
        assert!(read_stream("data: [DONE]\n".as_bytes(), &no, &mut |_| {}).is_err());
    }
}
