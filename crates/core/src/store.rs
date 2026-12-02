//! The SQLite database: challenges, tool runs, notes, flags and conversations.

use crate::Result;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Schema changes, applied in order. Never edit an entry that has shipped; add one.
const MIGRATIONS: &[&str] = &["
CREATE TABLE challenges (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    category TEXT NOT NULL DEFAULT '',
    statement TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);
CREATE TABLE runs (
    id INTEGER PRIMARY KEY,
    challenge_id INTEGER NOT NULL REFERENCES challenges(id) ON DELETE CASCADE,
    command TEXT NOT NULL,
    exit_code INTEGER,
    preview TEXT NOT NULL,
    output_file TEXT,
    cached INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX runs_by_challenge ON runs(challenge_id, id);
CREATE TABLE notes (
    id INTEGER PRIMARY KEY,
    challenge_id INTEGER NOT NULL REFERENCES challenges(id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE TABLE flags (
    challenge_id INTEGER NOT NULL REFERENCES challenges(id) ON DELETE CASCADE,
    value TEXT NOT NULL,
    source TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (challenge_id, value)
);
CREATE TABLE messages (
    id INTEGER PRIMARY KEY,
    challenge_id INTEGER NOT NULL REFERENCES challenges(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('student', 'assistant')),
    provider TEXT NOT NULL,
    text TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE TABLE cache (
    key TEXT PRIMARY KEY,
    output BLOB NOT NULL,
    last_used INTEGER NOT NULL
);
", "
ALTER TABLE challenges ADD COLUMN target TEXT NOT NULL DEFAULT '';
ALTER TABLE challenges ADD COLUMN scratchpad TEXT NOT NULL DEFAULT '';
CREATE TABLE proposals (
    id INTEGER PRIMARY KEY,
    challenge_id INTEGER NOT NULL REFERENCES challenges(id) ON DELETE CASCADE,
    message_id INTEGER NOT NULL,
    program TEXT NOT NULL,
    args TEXT NOT NULL,
    warning TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'approved', 'rejected')),
    result TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);
-- Files examined and pages fetched, stored as the JSON the interface shows.
CREATE TABLE evidence (
    id INTEGER PRIMARY KEY,
    challenge_id INTEGER NOT NULL REFERENCES challenges(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('artifact', 'http')),
    data TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
", "
ALTER TABLE challenges ADD COLUMN kind TEXT NOT NULL DEFAULT 'ctf' CHECK (kind IN ('ctf', 'engagement'));
ALTER TABLE challenges ADD COLUMN scope TEXT NOT NULL DEFAULT '';
ALTER TABLE challenges ADD COLUMN authorised_by TEXT NOT NULL DEFAULT '';
ALTER TABLE challenges ADD COLUMN authorised_until TEXT NOT NULL DEFAULT '';
ALTER TABLE challenges ADD COLUMN mode TEXT NOT NULL DEFAULT 'assisted'
    CHECK (mode IN ('assisted', 'guided', 'autonomous'));
ALTER TABLE challenges ADD COLUMN flag_format TEXT NOT NULL DEFAULT '';
ALTER TABLE challenges ADD COLUMN tags TEXT NOT NULL DEFAULT '';
UPDATE challenges SET tags = 'auth', category = 'web' WHERE category = 'auth';
UPDATE challenges SET category = 'reverse' WHERE category = 'binary';

ALTER TABLE flags ADD COLUMN state TEXT NOT NULL DEFAULT 'candidate'
    CHECK (state IN ('candidate', 'verified', 'submitted', 'rejected'));

ALTER TABLE proposals ADD COLUMN purpose TEXT NOT NULL DEFAULT '';
ALTER TABLE proposals ADD COLUMN expect TEXT NOT NULL DEFAULT '';
ALTER TABLE proposals ADD COLUMN hypothesis_id INTEGER;
ALTER TABLE proposals ADD COLUMN run_id INTEGER;
ALTER TABLE proposals ADD COLUMN script TEXT NOT NULL DEFAULT '';

CREATE TABLE hypotheses (
    id INTEGER PRIMARY KEY,
    challenge_id INTEGER NOT NULL REFERENCES challenges(id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'unverified'
        CHECK (status IN ('unverified', 'supported', 'rejected')),
    reason TEXT NOT NULL DEFAULT '',
    source TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE findings (
    id INTEGER PRIMARY KEY,
    challenge_id INTEGER NOT NULL REFERENCES challenges(id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    source TEXT NOT NULL,
    quote TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);
CREATE TABLE questions (
    id INTEGER PRIMARY KEY,
    challenge_id INTEGER NOT NULL REFERENCES challenges(id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    resolved INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
-- What was done, by whom. Rows are only ever added.
CREATE TABLE audit (
    id INTEGER PRIMARY KEY,
    challenge_id INTEGER NOT NULL,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    detail TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE TRIGGER audit_no_update BEFORE UPDATE ON audit BEGIN SELECT RAISE(ABORT, 'the audit log cannot be changed'); END;
CREATE TRIGGER audit_no_delete BEFORE DELETE ON audit BEGIN SELECT RAISE(ABORT, 'the audit log cannot be changed'); END;
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
", "
CREATE TABLE verifications (
    challenge_id INTEGER PRIMARY KEY,
    answer TEXT NOT NULL DEFAULT '',
    by_whom TEXT NOT NULL DEFAULT '',
    until TEXT NOT NULL DEFAULT '',
    platform TEXT NOT NULL DEFAULT '',
    fingerprint TEXT NOT NULL DEFAULT '',
    hosts TEXT NOT NULL DEFAULT '',
    drift TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);
", "
CREATE TABLE archived (challenge_id INTEGER PRIMARY KEY REFERENCES challenges(id) ON DELETE CASCADE);
", "
ALTER TABLE findings ADD COLUMN severity TEXT NOT NULL DEFAULT 'unrated'
    CHECK (severity IN ('unrated', 'info', 'low', 'medium', 'high', 'critical'));
ALTER TABLE findings ADD COLUMN severity_by TEXT NOT NULL DEFAULT ''
    CHECK (severity_by IN ('', 'model', 'you'));
"];

#[derive(Debug, Clone, PartialEq)]
pub struct Challenge {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub statement: String,
    /// The address or host under test.
    pub target: String,
    /// The student's free-form notes.
    pub scratchpad: String,
    /// `ctf` or `engagement` (an authorised penetration test).
    pub kind: String,
    /// Allowed hosts, addresses and networks, one per line.
    pub scope: String,
    pub authorised_by: String,
    /// Last day the authorisation is valid, `YYYY-MM-DD`.
    pub authorised_until: String,
    /// `assisted`, `guided` or `autonomous`.
    pub mode: String,
    /// Words that may stand before `{` in this competition's flags.
    pub flag_format: String,
    pub tags: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub id: i64,
    pub command: String,
    pub exit_code: Option<i32>,
    pub preview: String,
    pub output_file: Option<String>,
    pub cached: bool,
    pub duration_ms: u64,
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct Message {
    pub id: i64,
    pub role: String,
    pub provider: String,
    pub text: String,
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct StoredProposal {
    pub id: i64,
    pub challenge_id: i64,
    pub message_id: i64,
    pub program: String,
    pub args: Vec<String>,
    pub warning: String,
    pub status: String,
    pub result: String,
    pub created_at: i64,
    pub purpose: String,
    pub expect: String,
    pub hypothesis_id: Option<i64>,
    pub run_id: Option<i64>,
    /// Python source, shown in full before approval; empty for a plain command.
    pub script: String,
}

pub struct NewRun<'a> {
    pub challenge: i64,
    pub command: &'a str,
    pub exit_code: Option<i32>,
    pub preview: &'a str,
    pub output_file: Option<&'a str>,
    pub cached: bool,
    pub duration_ms: u64,
}

pub struct Store {
    pub(crate) db: Connection,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut db: Connection) -> Result<Self> {
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let version: usize = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > MIGRATIONS.len() {
            return Err("the database was written by a newer CTFDeck".into());
        }
        for sql in &MIGRATIONS[version..] {
            tx.execute_batch(sql)?;
        }
        tx.execute_batch(&format!("PRAGMA user_version = {}", MIGRATIONS.len()))?;
        tx.commit()?;
        Ok(Self { db })
    }

    /// Create the challenge, or update its details if the name exists.
    /// Empty `category` or `statement` leaves the stored value alone.
    pub fn save_challenge(&self, name: &str, category: &str, statement: &str) -> Result<Challenge> {
        self.db.execute(
            "INSERT INTO challenges (name, category, statement, created_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(name) DO UPDATE SET
               category = CASE WHEN ?2 = '' THEN category ELSE ?2 END,
               statement = CASE WHEN ?3 = '' THEN statement ELSE ?3 END",
            params![name, category, statement, now()],
        )?;
        self.challenge(name)?.ok_or_else(|| "challenge was not saved".into())
    }

    pub fn challenge(&self, name: &str) -> Result<Option<Challenge>> {
        Ok(self
            .db
            .query_row(
                "SELECT * FROM challenges WHERE name = ?1",
                [name],
                challenge_row,
            )
            .optional()?)
    }

    pub fn challenges(&self) -> Result<Vec<Challenge>> {
        let mut q = self
            .db
            .prepare("SELECT * FROM challenges ORDER BY id")?;
        Ok(q.query_map([], challenge_row)?.collect::<rusqlite::Result<_>>()?)
    }

    /// The challenges that are not archived.
    pub fn visible_challenges(&self) -> Result<Vec<Challenge>> {
        let mut q = self.db.prepare(
            "SELECT * FROM challenges WHERE id NOT IN (SELECT challenge_id FROM archived) ORDER BY id",
        )?;
        Ok(q.query_map([], challenge_row)?.collect::<rusqlite::Result<_>>()?)
    }

    /// The challenges that were archived, newest first.
    pub fn archived_challenges(&self) -> Result<Vec<Challenge>> {
        let mut q = self.db.prepare(
            "SELECT * FROM challenges WHERE id IN (SELECT challenge_id FROM archived) ORDER BY id DESC",
        )?;
        Ok(q.query_map([], challenge_row)?.collect::<rusqlite::Result<_>>()?)
    }

    /// Hide a challenge from the list, or bring it back. Nothing is removed.
    pub fn set_archived(&self, id: i64, archived: bool) -> Result<()> {
        if archived {
            self.db.execute("INSERT OR IGNORE INTO archived (challenge_id) VALUES (?1)", [id])?;
        } else {
            self.db.execute("DELETE FROM archived WHERE challenge_id = ?1", [id])?;
        }
        Ok(())
    }

    /// Remove a challenge and, through the foreign keys, its runs, notes, flags, messages and plan.
    pub fn delete_challenge(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM challenges WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn add_run(&self, r: &NewRun) -> Result<i64> {
        self.db.execute(
            "INSERT INTO runs (challenge_id, command, exit_code, preview, output_file, cached,
                               duration_ms, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                r.challenge, r.command, r.exit_code, r.preview, r.output_file, r.cached,
                r.duration_ms as i64, now()
            ],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn set_output_file(&self, run: i64, file: &str) -> Result<()> {
        self.db.execute("UPDATE runs SET output_file = ?2 WHERE id = ?1", params![run, file])?;
        Ok(())
    }

    /// The newest `limit` runs, newest first.
    pub fn runs(&self, challenge: i64, limit: usize) -> Result<Vec<Run>> {
        let mut q = self.db.prepare(
            "SELECT id, command, exit_code, preview, output_file, cached, duration_ms, created_at
             FROM runs WHERE challenge_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = q.query_map(params![challenge, limit as i64], |r| {
            Ok(Run {
                id: r.get(0)?,
                command: r.get(1)?,
                exit_code: r.get(2)?,
                preview: r.get(3)?,
                output_file: r.get(4)?,
                cached: r.get(5)?,
                duration_ms: r.get::<_, i64>(6)? as u64,
                created_at: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn challenge_by_id(&self, id: i64) -> Result<Challenge> {
        Ok(self.db.query_row(
            "SELECT * FROM challenges WHERE id = ?1",
            [id],
            challenge_row,
        )?)
    }

    /// Overwrite the editable fields of a challenge.
    pub fn update_challenge(&self, c: &Challenge) -> Result<()> {
        self.db.execute(
            "UPDATE challenges SET name = ?2, category = ?3, statement = ?4, target = ?5,
             scratchpad = ?6, kind = ?7, scope = ?8, authorised_by = ?9, authorised_until = ?10,
             mode = ?11, flag_format = ?12, tags = ?13 WHERE id = ?1",
            params![c.id, c.name, c.category, c.statement, c.target, c.scratchpad, c.kind, c.scope,
                c.authorised_by, c.authorised_until, c.mode, c.flag_format, c.tags],
        )?;
        Ok(())
    }

    /// The newest `limit` messages in full, oldest first.
    pub fn conversation(&self, challenge: i64, limit: usize) -> Result<Vec<Message>> {
        let mut q = self.db.prepare(
            "SELECT id, role, provider, text, created_at FROM messages
             WHERE challenge_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = q.query_map(params![challenge, limit as i64], |r| {
            Ok(Message {
                id: r.get(0)?,
                role: r.get(1)?,
                provider: r.get(2)?,
                text: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?;
        let mut all = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        all.reverse();
        Ok(all)
    }

    /// Attach a suggested command to the newest message of a challenge.
    pub fn add_proposal(
        &self,
        challenge: i64,
        program: &str,
        args: &[String],
        warning: &str,
    ) -> Result<()> {
        self.db.execute(
            "INSERT INTO proposals (challenge_id, message_id, program, args, warning, created_at)
             SELECT ?1, MAX(id), ?2, ?3, ?4, ?5 FROM messages WHERE challenge_id = ?1",
            params![challenge, program, serde_json::to_string(args)?, warning, now()],
        )?;
        Ok(())
    }

    pub fn proposals(&self, challenge: i64) -> Result<Vec<StoredProposal>> {
        let mut q = self.db.prepare(
            "SELECT id, challenge_id, message_id, program, args, warning, status, result, created_at,
                    purpose, expect, hypothesis_id, run_id, script
             FROM proposals WHERE challenge_id = ?1 ORDER BY id",
        )?;
        let rows = q.query_map([challenge], |r| {
            let args: String = r.get(4)?;
            Ok(StoredProposal {
                id: r.get(0)?,
                challenge_id: r.get(1)?,
                message_id: r.get(2)?,
                program: r.get(3)?,
                args: serde_json::from_str(&args).unwrap_or_default(),
                warning: r.get(5)?,
                status: r.get(6)?,
                result: r.get(7)?,
                created_at: r.get(8)?,
                purpose: r.get(9)?,
                expect: r.get(10)?,
                hypothesis_id: r.get(11)?,
                run_id: r.get(12)?,
                script: r.get(13)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Move a proposal out of `pending`. Fails if it was already decided, so one
    /// approval can never run a command twice.
    pub fn decide_proposal(&self, challenge: i64, id: i64, status: &str) -> Result<StoredProposal> {
        let changed = self.db.execute(
            "UPDATE proposals SET status = ?3
             WHERE id = ?2 AND challenge_id = ?1 AND status = 'pending'",
            params![challenge, id, status],
        )?;
        if changed != 1 {
            return Err("that command was already decided".into());
        }
        let found = self.proposals(challenge)?.into_iter().find(|p| p.id == id);
        found.ok_or_else(|| "no such command".into())
    }

    pub fn set_proposal_result(&self, id: i64, result: &str) -> Result<()> {
        self.db.execute("UPDATE proposals SET result = ?2 WHERE id = ?1", params![id, result])?;
        Ok(())
    }

    pub fn add_evidence(&self, challenge: i64, kind: &str, data: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO evidence (challenge_id, kind, data, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![challenge, kind, data, now()],
        )?;
        Ok(())
    }

    /// `(id, data, created_at)` of one kind, newest first.
    pub fn evidence(&self, challenge: i64, kind: &str) -> Result<Vec<(i64, String, i64)>> {
        let mut q = self.db.prepare(
            "SELECT id, data, created_at FROM evidence
             WHERE challenge_id = ?1 AND kind = ?2 ORDER BY id DESC LIMIT 30",
        )?;
        let rows = q.query_map(params![challenge, kind], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_note(&self, challenge: i64, text: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO notes (challenge_id, text, created_at) VALUES (?1, ?2, ?3)",
            params![challenge, text, now()],
        )?;
        Ok(())
    }

    pub fn notes(&self, challenge: i64) -> Result<Vec<String>> {
        let mut q = self.db.prepare("SELECT text FROM notes WHERE challenge_id = ?1 ORDER BY id")?;
        Ok(q.query_map([challenge], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_flag(&self, challenge: i64, value: &str, source: &str) -> Result<()> {
        self.db.execute(
            "INSERT OR IGNORE INTO flags (challenge_id, value, source, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![challenge, value, source, now()],
        )?;
        Ok(())
    }

    /// `(flag, where it was seen)`
    pub fn flags(&self, challenge: i64) -> Result<Vec<(String, String)>> {
        let mut q = self.db.prepare(
            "SELECT value, source FROM flags WHERE challenge_id = ?1 ORDER BY created_at, value",
        )?;
        let rows = q.query_map([challenge], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_message(&self, challenge: i64, role: &str, provider: &str, text: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO messages (challenge_id, role, provider, text, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![challenge, role, provider, text, now()],
        )?;
        Ok(())
    }

    /// The newest `limit` messages as `(role, text)`, oldest first.
    pub fn messages(&self, challenge: i64, limit: usize) -> Result<Vec<(String, String)>> {
        let mut q = self.db.prepare(
            "SELECT role, text FROM messages WHERE challenge_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = q.query_map(params![challenge, limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut all = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        all.reverse();
        Ok(all)
    }
}

fn challenge_row(r: &rusqlite::Row) -> rusqlite::Result<Challenge> {
    Ok(Challenge {
        id: r.get("id")?,
        name: r.get("name")?,
        category: r.get("category")?,
        statement: r.get("statement")?,
        target: r.get("target")?,
        scratchpad: r.get("scratchpad")?,
        kind: r.get("kind")?,
        scope: r.get("scope")?,
        authorised_by: r.get("authorised_by")?,
        authorised_until: r.get("authorised_until")?,
        mode: r.get("mode")?,
        flag_format: r.get("flag_format")?,
        tags: r.get("tags")?,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_model_never_overwrites_your_severity() {
        let store = Store::in_memory().unwrap();
        let c = store.save_challenge("a", "web", "").unwrap();
        store.add_finding(c.id, "t", "run:1", "q").unwrap();
        let id = store.findings(c.id).unwrap()[0].id;
        assert_eq!(store.findings(c.id).unwrap()[0].severity, "unrated");
        store.set_severity(c.id, id, "high", "model").unwrap();
        store.set_severity(c.id, id, "you", "model").unwrap_err();
        store.set_severity(c.id, id, "low", "you").unwrap();
        store.set_severity(c.id, id, "critical", "model").unwrap();
        let f = &store.findings(c.id).unwrap()[0];
        assert_eq!((f.severity.as_str(), f.severity_by.as_str()), ("low", "you"));
        assert!(store.set_severity(c.id, id, "catastrophic", "you").is_err());
    }

    #[test]
    fn archived_challenges_are_hidden_and_deleted_ones_are_gone() {
        let store = Store::in_memory().unwrap();
        let a = store.save_challenge("a", "web", "").unwrap();
        let b = store.save_challenge("b", "web", "").unwrap();
        store.set_archived(a.id, true).unwrap();
        assert_eq!(store.archived_challenges().unwrap().iter().map(|c| c.id).collect::<Vec<_>>(), [a.id]);
        assert_eq!(store.visible_challenges().unwrap().len(), 1);
        assert_eq!(store.challenges().unwrap().len(), 2);
        store.set_archived(a.id, false).unwrap();
        assert_eq!(store.visible_challenges().unwrap().len(), 2);
        store.delete_challenge(b.id).unwrap();
        assert_eq!(store.challenges().unwrap().len(), 1);
    }

    use super::*;

    #[test]
    fn saves_and_reads_back() {
        let s = Store::in_memory().unwrap();
        let c = s.save_challenge("one", "web", "find it").unwrap();
        assert_eq!(s.save_challenge("one", "", "").unwrap(), c);
        s.add_note(c.id, "port 80").unwrap();
        s.add_flag(c.id, "flag{x}", "run 1").unwrap();
        s.add_flag(c.id, "flag{x}", "run 2").unwrap();
        s.add_message(c.id, "student", "claude", "hi").unwrap();
        s.add_message(c.id, "assistant", "claude", "hello").unwrap();
        assert!(s.add_message(c.id, "system", "claude", "no").is_err());
        assert_eq!(s.notes(c.id).unwrap(), ["port 80"]);
        assert_eq!(s.flags(c.id).unwrap().len(), 1);
        assert_eq!(s.messages(c.id, 1).unwrap(), [("assistant".into(), "hello".into())]);
    }

    #[test]
    fn reopening_keeps_data() {
        let path = std::env::temp_dir().join(format!("deck-db-{}", std::process::id()));
        Store::open(&path).unwrap().save_challenge("kept", "", "").unwrap();
        assert_eq!(Store::open(&path).unwrap().challenges().unwrap().len(), 1);
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }
}

#[derive(Debug, Clone)]
pub struct Hypothesis {
    pub id: i64,
    pub text: String,
    pub status: String,
    pub reason: String,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub id: i64,
    pub text: String,
    pub source: String,
    pub quote: String,
    pub created_at: i64,
    /// `unrated` until the analyst or you give one. Reports count it as its own group, never as a guess.
    pub severity: String,
    /// Who set it: `model`, `you`, or empty.
    pub severity_by: String,
}

pub const SEVERITIES: [&str; 6] = ["critical", "high", "medium", "low", "info", "unrated"];

/// A suggested step that is not tied to a chat message.
pub struct Experiment<'a> {
    pub program: &'a str,
    pub args: &'a [String],
    pub warning: &'a str,
    pub purpose: &'a str,
    pub expect: &'a str,
    pub hypothesis: Option<i64>,
    pub script: &'a str,
}

impl Store {
    pub fn add_hypothesis(&self, challenge: i64, text: &str) -> Result<i64> {
        self.db.execute(
            "INSERT INTO hypotheses (challenge_id, text, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
            params![challenge, text, now()],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn set_hypothesis(&self, challenge: i64, id: i64, status: &str, reason: &str, source: &str) -> Result<()> {
        let changed = self.db.execute(
            "UPDATE hypotheses SET status = ?3, reason = ?4, source = ?5, updated_at = ?6
             WHERE id = ?2 AND challenge_id = ?1",
            params![challenge, id, status, reason, source, now()],
        )?;
        if changed != 1 {
            return Err("no such hypothesis".into());
        }
        Ok(())
    }

    pub fn hypotheses(&self, challenge: i64) -> Result<Vec<Hypothesis>> {
        let mut q = self.db.prepare(
            "SELECT id, text, status, reason, source FROM hypotheses WHERE challenge_id = ?1 ORDER BY id",
        )?;
        let rows = q.query_map([challenge], |r| {
            Ok(Hypothesis { id: r.get(0)?, text: r.get(1)?, status: r.get(2)?, reason: r.get(3)?, source: r.get(4)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_finding(&self, challenge: i64, text: &str, source: &str, quote: &str) -> Result<()> {
        // The same fact from the same place is recorded once.
        self.db.execute(
            "INSERT INTO findings (challenge_id, text, source, quote, created_at)
             SELECT ?1, ?2, ?3, ?4, ?5 WHERE NOT EXISTS (
               SELECT 1 FROM findings WHERE challenge_id = ?1 AND source = ?3 AND (text = ?2 OR (?4 != '' AND quote = ?4)))",
            params![challenge, text, source, quote, now()],
        )?;
        Ok(())
    }

    pub fn findings(&self, challenge: i64) -> Result<Vec<Finding>> {
        let mut q = self.db.prepare(
            "SELECT id, text, source, quote, created_at, severity, severity_by FROM findings WHERE challenge_id = ?1 ORDER BY id",
        )?;
        let rows = q.query_map([challenge], |r| {
            Ok(Finding { id: r.get(0)?, text: r.get(1)?, source: r.get(2)?, quote: r.get(3)?, created_at: r.get(4)?, severity: r.get(5)?, severity_by: r.get(6)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Remove a challenge's findings, runs and flags. For the research harness's fixtures only.
    #[doc(hidden)]
    pub fn clear_for_research(&self, challenge: i64) {
        for table in ["findings", "runs", "flags"] {
            let _ = self.db.execute(&format!("DELETE FROM {table} WHERE challenge_id = ?1"), [challenge]);
        }
    }

    /// Rate a finding. `by` is `model` or `you`; a model never overwrites a rating you gave.
    pub fn set_severity(&self, challenge: i64, finding: i64, severity: &str, by: &str) -> Result<()> {
        if !SEVERITIES.contains(&severity) || !matches!(by, "model" | "you") {
            return Err("unknown severity".into());
        }
        self.db.execute(
            "UPDATE findings SET severity = ?3, severity_by = ?4
             WHERE challenge_id = ?1 AND id = ?2 AND (severity_by <> 'you' OR ?4 = 'you')",
            params![challenge, finding, severity, by],
        )?;
        Ok(())
    }

    pub fn add_question(&self, challenge: i64, text: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO questions (challenge_id, text, created_at)
             SELECT ?1, ?2, ?3 WHERE NOT EXISTS (SELECT 1 FROM questions WHERE challenge_id = ?1 AND text = ?2)",
            params![challenge, text, now()],
        )?;
        Ok(())
    }

    pub fn resolve_question(&self, challenge: i64, id: i64) -> Result<()> {
        self.db.execute("UPDATE questions SET resolved = 1 WHERE id = ?2 AND challenge_id = ?1", params![challenge, id])?;
        Ok(())
    }

    /// Unresolved questions as `(id, text)`.
    pub fn questions(&self, challenge: i64) -> Result<Vec<(i64, String)>> {
        let mut q = self.db.prepare("SELECT id, text FROM questions WHERE challenge_id = ?1 AND resolved = 0 ORDER BY id")?;
        Ok(q.query_map([challenge], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_experiment(&self, challenge: i64, e: &Experiment) -> Result<i64> {
        self.db.execute(
            "INSERT INTO proposals (challenge_id, message_id, program, args, warning, purpose, expect,
                                    hypothesis_id, script, created_at)
             VALUES (?1, 0, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![challenge, e.program, serde_json::to_string(e.args)?, e.warning, e.purpose,
                e.expect, e.hypothesis, e.script, now()],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn set_proposal_run(&self, id: i64, run: i64) -> Result<()> {
        self.db.execute("UPDATE proposals SET run_id = ?2 WHERE id = ?1", params![id, run])?;
        Ok(())
    }

    pub fn set_flag_state(&self, challenge: i64, value: &str, state: &str) -> Result<()> {
        self.db.execute("UPDATE flags SET state = ?3 WHERE challenge_id = ?1 AND value = ?2", params![challenge, value, state])?;
        Ok(())
    }

    /// `(value, source, state)`
    pub fn flag_states(&self, challenge: i64) -> Result<Vec<(String, String, String)>> {
        let mut q = self.db.prepare("SELECT value, source, state FROM flags WHERE challenge_id = ?1 ORDER BY created_at, value")?;
        Ok(q.query_map([challenge], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn audit(&self, challenge: i64, actor: &str, action: &str, detail: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO audit (challenge_id, actor, action, detail, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![challenge, actor, action, detail, now()],
        )?;
        Ok(())
    }

    /// `(time, actor, action, detail)`, newest last.
    pub fn audit_log(&self, challenge: i64) -> Result<Vec<(i64, String, String, String)>> {
        let mut q = self.db.prepare("SELECT created_at, actor, action, detail FROM audit WHERE challenge_id = ?1 ORDER BY id")?;
        Ok(q.query_map([challenge], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.db.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)", params![key, value])?;
        Ok(())
    }

    /// A consistent copy of the whole database in `file`, which must not exist.
    pub fn backup(&self, file: &str) -> Result<()> {
        self.db.execute("VACUUM INTO ?1", [file])?;
        Ok(())
    }
}
