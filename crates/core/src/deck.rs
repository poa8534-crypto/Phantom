//! The one object a front end talks to: it joins the tools, database and models.

use crate::llm::{LocalModel, Provider, Request};
use crate::memory::{self, HeadTail};
use crate::registry::Registry;
use crate::runner::{Event, Job};
use crate::screen::Screen;
use crate::store::{Challenge, NewRun, Store};
use crate::{Result, assistant, cache, flags, kits, llm};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Output beyond this is not saved to disk.
const MAX_SAVED: usize = 20 * 1024 * 1024;

#[derive(Clone)]
pub struct Paths {
    pub data: PathBuf,
    pub home: PathBuf,
    /// The CTFDeck source folder, which holds the helper scripts.
    pub project: PathBuf,
}

impl Paths {
    pub fn system() -> Result<Self> {
        let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?);
        let data = std::env::var_os("CTFDECK_DATA")
            .map_or_else(|| home.join(".local/share/ctfdeck"), PathBuf::from);
        let project = std::env::var_os("CTFDECK_PROJECT")
            .map_or_else(|| home.join("ctfdeck"), PathBuf::from);
        Ok(Self { data, home, project })
    }

    pub fn local_model(&self, provider: Provider) -> Option<LocalModel> {
        let inkling = self.home.join("inkling");
        // Inkling's own script allows 4096 tokens of thinking, which is the whole
        // reply limit here: it could think for minutes and leave no answer.
        const THINK_LESS: &[&str] = &["--reasoning-budget", "1024", "--reasoning-budget-message",
            " I have thought enough; answer now."];
        let (port, server, args): (_, _, &[&str]) = match provider {
            Provider::Claude => return None,
            Provider::Inkling => (8137, inkling.join("bin/inkling-server"), THINK_LESS),
            // Qwen's script sets its own limit.
            Provider::Qwen => (8138, self.project.join("scripts/qwen-server.sh"), &[]),
        };
        Some(LocalModel {
            port,
            server,
            args,
            key_file: inkling.join("home/api-key"),
            watcher: inkling.join("bin/inkling-watch"),
            watch_log: self.data.join(format!("{}-watch.log", provider.name())),
            log: self.data.join(format!("{}-server.log", provider.name())),
        })
    }

    pub fn screen(&self) -> Screen {
        let own = self.home.join(".local/opt/node/bin/node");
        Screen {
            // A system Node.js will do on a machine without the private copy.
            node: if own.is_file() { own } else { PathBuf::from("node") },
            script: self.project.join("scripts/screen-capture.mjs"),
        }
    }
}

pub struct Deck {
    pub paths: Paths,
    pub store: Store,
}

impl Deck {
    /// Where a challenge's commands run, so extracted files stay together.
    pub fn work_folder(&self, challenge: i64) -> Result<PathBuf> {
        let folder = self.paths.data.join(format!("work/{challenge}"));
        std::fs::create_dir_all(&folder)?;
        Ok(folder)
    }

    pub fn open(paths: Paths) -> Result<Self> {
        // Challenge data and conversations are private to this user.
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(paths.data.join("outputs"))?;
        // Also tighten a folder that already existed.
        std::fs::set_permissions(&paths.data, std::fs::Permissions::from_mode(0o700))?;
        let store = Store::open(&paths.data.join("deck.sqlite"))?;
        Ok(Self { paths, store })
    }

    pub fn registry(&self) -> Registry {
        Registry::load_system()
    }

    /// Start a tool for a challenge. An unchanged read-only command is answered
    /// from the cache unless `fresh` is set.
    pub fn execute(
        &self,
        challenge: &Challenge,
        program: &str,
        args: &[String],
        fresh: bool,
        wake: impl Fn() + Send + Clone + 'static,
    ) -> Result<Execution> {
        self.execute_with(challenge, program, args, fresh, false, wake)
    }

    /// `isolated` runs the program with no network and no view of other files.
    pub fn execute_with(
        &self,
        challenge: &Challenge,
        program: &str,
        args: &[String],
        fresh: bool,
        isolated: bool,
        wake: impl Fn() + Send + Clone + 'static,
    ) -> Result<Execution> {
        let words: Vec<&str> =
            std::iter::once(program).chain(args.iter().map(String::as_str)).collect();
        if !isolated {
            crate::scope::check_resolved(challenge, &words, &today(), &crate::netguard::system_resolver)?;
        }
        let folder = self.work_folder(challenge.id)?;
        // `./name` means a file in the challenge's folder.
        let found = if program.contains('/') {
            kits::which(&folder.join(program).to_string_lossy())
        } else {
            kits::which(program)
        };
        let path = found.ok_or_else(|| format!("`{program}` is not installed"))?;
        let mut command = shell_words::join(words.iter().copied());
        // Tools that need no network run without one (`isolated` already has none).
        let offline = (!isolated && crate::offline::wanted(challenge, program, args)).then(crate::offline::prefix);
        if isolated {
            command = format!("[isolated] {command}");
        } else if let Some(prefix) = &offline {
            let label = if prefix.is_some() { crate::offline::LABEL } else { crate::offline::WARNING };
            command = format!("{label} {command}");
        }
        let key = if isolated { None } else { cache::key(&path, args, &folder) };
        let hit = match &key {
            Some(k) if !fresh => self.store.cached(k)?,
            _ => None,
        };
        let job = match &hit {
            Some(_) => None,
            None => {
                let path = path.to_str().ok_or("the program path is not valid text")?;
                Some(if isolated {
                    // Inside, only the challenge folder and the system are visible.
                    let inner = if program.contains('/') { program } else { path };
                    let wrapped = crate::sandbox::command(&folder, inner, args);
                    Job::spawn_in(Some(&folder), "bwrap", &wrapped, wake)?
                } else if let Some(Some(prefix)) = offline {
                    let wrapped: Vec<String> = prefix[1..].iter().cloned().chain([path.to_string()]).chain(args.iter().cloned()).collect();
                    Job::spawn_in(Some(&folder), &prefix[0], &wrapped, wake)?
                } else {
                    Job::spawn_in(Some(&folder), path, args, wake)?
                })
            }
        };
        Ok(Execution {
            flag_format: challenge.flag_format.clone(),
            challenge: challenge.id,
            command,
            key,
            job,
            hit,
            preview: HeadTail::new(8_000, 24_000),
            all: Vec::new(),
            seen: String::new(),
            found: Vec::new(),
            started: Instant::now(),
            done: None,
        })
    }

    /// Everything the model needs, as owned data that can move to another thread.
    pub fn request(
        &self,
        challenge: &Challenge,
        provider: Provider,
        question: &str,
        image: Option<Vec<u8>>,
    ) -> Result<Request> {
        let context = memory::context(&self.store, challenge, provider.context_budget())?;
        Ok(Request {
            system: assistant::SYSTEM.to_string(),
            prompt: format!("{context}\n## Student now asks\n{}", memory::shorten(question, 8_000)),
            image,
            schema: None,
            cancel: Default::default(),
            web: false,
            model: Some(llm::SONNET),
        })
    }

    /// Save a finished exchange so later questions can build on it.
    pub fn record_reply(
        &self,
        challenge: &Challenge,
        provider: Provider,
        question: &str,
        reply: &str,
    ) -> Result<()> {
        self.store.add_message(challenge.id, "student", provider.name(), question)?;
        self.store.add_message(challenge.id, "assistant", provider.name(), reply)
    }
}

/// Today's date in UTC as `YYYY-MM-DD`.
pub fn today() -> String {
    // Days since 1970 to a calendar date (Howard Hinnant's algorithm).
    let z = crate::store::now() / 86_400_000 + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Fail if another local model's server is already answering on its port.
pub fn check_other_local(paths: &Paths, provider: Provider) -> Result<()> {
    if let Some(other) = Provider::ALL.into_iter().find(|&p| {
        p != provider && paths.local_model(p).is_some_and(|m| m.healthy())
    }) {
        return Err(format!(
            "{} is still loaded; stop it first, as two models do not fit in video memory",
            other.name()
        )
        .into());
    }
    Ok(())
}

/// Send a request to a model. Blocks, so a front end calls it from a worker thread.
/// A local model that is not already running is loaded and then unloaded again;
/// hold the result of `LocalModel::start` to keep it loaded between questions.
pub fn ask(
    paths: &Paths,
    provider: Provider,
    request: &Request,
    on_text: &mut dyn FnMut(&str),
) -> Result<String> {
    match paths.local_model(provider) {
        None => llm::claude(request, on_text),
        Some(model) => {
            check_other_local(paths, provider)?;
            let _server = model.start()?;
            model.complete(request, on_text)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Done {
    pub run: i64,
    pub exit_code: Option<i32>,
    pub cached: bool,
}

/// A tool in progress. Call `poll` until it reports `Done`.
pub struct Execution {
    flag_format: String,
    challenge: i64,
    command: String,
    key: Option<String>,
    job: Option<Job>,
    hit: Option<Vec<u8>>,
    preview: HeadTail,
    all: Vec<u8>,
    /// The end of the previous chunk, so a flag split across chunks is found.
    seen: String,
    pub found: Vec<String>,
    started: Instant,
    done: Option<Done>,
}

impl Execution {
    pub fn stop(&self) {
        if let Some(job) = &self.job {
            job.stop();
        }
    }

    fn take(&mut self, text: &str) {
        self.preview.push(text);
        let room = MAX_SAVED - self.all.len();
        self.all.extend_from_slice(&text.as_bytes()[..text.len().min(room)]);
        let window = std::mem::take(&mut self.seen) + text;
        for flag in flags::find_with(&window, &self.flag_format) {
            if !self.found.contains(&flag) && self.found.len() < 100 {
                self.found.push(flag);
            }
        }
        let mut from = window.len().saturating_sub(200);
        while !window.is_char_boundary(from) {
            from += 1;
        }
        // Do not cut inside a word, or the next scan would report a shortened prefix.
        let mut back = 0;
        while from > 0 && back <= flags::MAX_PREFIX {
            let before = window.as_bytes()[from - 1];
            if !(before.is_ascii_alphanumeric() || before == b'_') {
                break;
            }
            from -= 1;
            back += 1;
        }
        self.seen = window[from..].to_string();
    }

    /// Return new output without blocking, taking at most `max` chunks, and
    /// record the run once the tool has finished.
    pub fn poll(&mut self, deck: &Deck, max: usize) -> Result<(String, Option<Done>)> {
        if self.done.is_some() {
            return Ok((String::new(), self.done));
        }
        let mut new = String::new();
        let mut finished = None;
        if let Some(bytes) = self.hit.take() {
            new = String::from_utf8_lossy(&bytes).into_owned();
            self.take(&new);
            finished = Some(Some(0));
        } else if let Some(job) = &self.job {
            let mut chunks = Vec::new();
            for _ in 0..max {
                match job.events.try_recv() {
                    Ok(Event::Output(text)) => chunks.push(text),
                    Ok(Event::Finished(code)) => {
                        finished = Some(code);
                        break;
                    }
                    Err(_) => break,
                }
            }
            for text in chunks {
                self.take(&text);
                new += &text;
            }
        }
        if let Some(exit_code) = finished {
            self.done = Some(self.record(deck, exit_code)?);
        }
        Ok((new, self.done))
    }

    fn record(&mut self, deck: &Deck, exit_code: Option<i32>) -> Result<Done> {
        let cached = self.job.is_none();
        let preview = self.preview.text();
        let run = deck.store.add_run(&NewRun {
            challenge: self.challenge,
            command: &self.command,
            exit_code,
            preview: &preview,
            output_file: None,
            cached,
            duration_ms: self.started.elapsed().as_millis() as u64,
        })?;
        if !self.all.is_empty() {
            let file = deck.paths.data.join(format!("outputs/{run}.log"));
            std::fs::File::create(&file)?.write_all(&self.all)?;
            deck.store.set_output_file(run, path_text(&file)?)?;
        }
        for flag in &self.found {
            deck.store.add_flag(self.challenge, flag, &format!("run {run}"))?;
        }
        if !cached
            && exit_code == Some(0)
            && self.all.len() < MAX_SAVED
            && let Some(key) = &self.key
        {
            deck.store.remember(key, &self.all)?;
        }
        Ok(Done { run, exit_code, cached })
    }

    /// Block until the tool finishes, passing output to `on_text`.
    pub fn wait(mut self, deck: &Deck, on_text: &mut dyn FnMut(&str)) -> Result<(Done, Vec<String>)> {
        loop {
            let (text, done) = self.poll(deck, 64)?;
            if !text.is_empty() {
                on_text(&text);
            }
            if let Some(done) = done {
                return Ok((done, self.found));
            }
            if text.is_empty() {
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
    }
}

fn path_text(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| "the data path is not valid text".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_records_caches_and_remembers_flags() {
        let root = std::env::temp_dir().join(format!("deck-run-{}", std::process::id()));
        let paths = Paths { data: root.join("data"), home: root.clone(), project: root.clone() };
        let deck = Deck::open(paths).unwrap();
        let challenge = deck.store.save_challenge("c", "forensics", "").unwrap();
        let input = root.join("sample.bin");
        std::fs::write(&input, b"\0\0noise flag{cached_run}\0\0").unwrap();
        let args = vec![input.display().to_string()];
        let run = || {
            let mut out = String::new();
            let job = deck.execute(&challenge, "strings", &args, false, || {}).unwrap();
            let (done, found) = job.wait(&deck, &mut |t| out += t).unwrap();
            (out, done, found)
        };
        let first = run();
        let second = run();
        assert!(!first.1.cached && second.1.cached);
        assert_eq!(first.0, second.0);
        assert_eq!(second.2, ["flag{cached_run}"]);
        let runs = deck.store.runs(challenge.id, 10).unwrap();
        assert_eq!(runs.len(), 2);
        // `strings` needs no network: it ran offline, and says so.
        let label = if crate::offline::prefix().is_some() { crate::offline::LABEL } else { crate::offline::WARNING };
        assert!(runs[0].command.starts_with(label), "{}", runs[0].command);
        assert!(std::path::Path::new(runs[0].output_file.as_ref().unwrap()).is_file());
        assert_eq!(deck.store.flags(challenge.id).unwrap().len(), 1);
        assert!(deck.execute(&challenge, "no-such-tool", &[], false, || {}).is_err());
        let mut job = deck.execute(&challenge, "true", &[], false, || {}).unwrap();
        // A flag split anywhere across chunks is reported once, in full.
        let text = format!("{} PZCTF{{abc}}", "x ".repeat(95));
        for piece in [&text[..text.len() - 2], &text[text.len() - 2..], &"y".repeat(5)] {
            job.take(piece);
        }
        assert_eq!(job.found, ["PZCTF{abc}"]);
        job.wait(&deck, &mut |_| {}).unwrap();
        let request = deck.request(&challenge, Provider::Claude, "next?", None).unwrap();
        assert!(request.prompt.contains("flag{cached_run}"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
