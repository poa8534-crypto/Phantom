//! Tamper check: SHA-256 of tool definition files and helper scripts, compared
//! with what was recorded at first run (or when the owner last accepted changes).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

pub type Hash = [u8; 32];

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
pub struct Baseline {
    pub recorded_ms: i64,
    /// "tools/<file>" or "scripts/<path>" -> lowercase hex SHA-256.
    pub files: BTreeMap<String, String>,
}

#[derive(Default, Debug, PartialEq)]
pub struct Diff {
    pub added: Vec<(String, Hash)>,
    pub changed: Vec<(String, Hash)>,
    pub removed: Vec<String>,
}

pub fn hex(h: &Hash) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Hash> {
    if s.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

fn hash_entry(path: &Path) -> Option<Hash> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    let mut h = Sha256::new();
    if meta.file_type().is_symlink() {
        // A link is recorded by where it points, never followed.
        h.update(b"symlink:");
        h.update(std::fs::read_link(path).ok()?.as_os_str().as_encoded_bytes());
    } else if meta.is_file() {
        h.update(std::fs::read(path).ok()?);
    } else {
        return None;
    }
    Some(h.finalize().into())
}

fn walk(dir: &Path, prefix: &str, depth: usize, recurse: bool, out: &mut BTreeMap<String, Hash>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
        if is_dir {
            if recurse && depth < 4 {
                walk(&path, &format!("{prefix}{name}/"), depth + 1, recurse, out);
            }
        } else if let Some(h) = hash_entry(&path) {
            out.insert(format!("{prefix}{name}"), h);
        }
    }
}

/// Current hashes: every file in `tools` (not below it) and everything in `scripts`.
pub fn snapshot(tools: &Path, scripts: &Path) -> BTreeMap<String, Hash> {
    let mut out = BTreeMap::new();
    walk(tools, "tools/", 0, false, &mut out);
    walk(scripts, "scripts/", 0, true, &mut out);
    out
}

pub fn to_baseline(now_ms: i64, files: &BTreeMap<String, Hash>) -> Baseline {
    Baseline { recorded_ms: now_ms, files: files.iter().map(|(k, v)| (k.clone(), hex(v))).collect() }
}

pub fn diff(old: &Baseline, now: &BTreeMap<String, Hash>) -> Diff {
    let mut d = Diff::default();
    for (name, h) in now {
        match old.files.get(name) {
            None => d.added.push((name.clone(), *h)),
            Some(was) if unhex(was) != Some(*h) => d.changed.push((name.clone(), *h)),
            Some(_) => {}
        }
    }
    d.removed = old.files.keys().filter(|k| !now.contains_key(*k)).cloned().collect();
    d
}

pub fn load(file: &Path) -> Option<Baseline> {
    serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

/// Write the baseline readable only by the owner, replacing the old one in one step.
pub fn save(file: &Path, baseline: &Baseline) -> std::io::Result<()> {
    let dir = file.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let temporary = file.with_extension("new");
    let _ = std::fs::remove_file(&temporary);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&temporary)?;
    f.write_all(serde_json::to_string_pretty(baseline).map_err(std::io::Error::other)?.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(&temporary, file)
}
