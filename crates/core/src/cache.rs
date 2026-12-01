//! Reuses the output of read-only tools when neither the tool nor its input changed.
//!
//! Only a short list of tools qualifies: anything that talks to the network,
//! writes files or can answer differently next time is always run again.

use crate::Result;
use crate::store::{Store, now};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// Output larger than this is not cached.
pub const MAX_ENTRY: usize = 4 * 1024 * 1024;
/// Least recently used entries are dropped beyond this total.
const MAX_TOTAL: i64 = 200 * 1024 * 1024;
/// Input files larger than this are not hashed, so the run is not cached.
const MAX_INPUT: u64 = 256 * 1024 * 1024;

/// Programs whose output depends only on their arguments and the named files,
/// with the only options that keep that promise. Any other option (including
/// abbreviated or grouped forms) means the command is not cached.
const CACHEABLE: &[(&str, &[&str])] = &[
    ("file", &["-b", "--brief", "-i", "--mime", "--mime-type", "-k", "--keep-going", "-L", "-z"]),
    ("strings", &["-a", "--all", "-n", "-t", "-td", "-to", "-tx", "-e", "-el", "-eb", "-eS", "-eL", "-eB"]),
    ("readelf", &["-a", "-h", "-S", "-s", "-l", "-d", "-r", "-n", "-W"]),
    ("nm", &["-a", "-C", "-D", "-g", "-n", "-u"]),
    ("objdump", &["-d", "-D", "-x", "-h", "-t", "-T", "-p", "-f", "-s", "-R", "-C", "-Mintel"]),
    ("sha256sum", &["-b", "-t", "--tag", "-z"]),
    ("md5sum", &["-b", "-t", "--tag", "-z"]),
];

/// `strings -n8` is the one option with its value attached.
fn allowed(name: &str, options: &[&str], arg: &str) -> bool {
    options.contains(&arg)
        || (name == "strings"
            && arg.strip_prefix("-n").is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit())))
}

/// Add one field with its length, so different fields cannot run together.
fn field(hash: &mut Sha256, bytes: &[u8]) {
    hash.update((bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

/// The cache key, or `None` when this command must not be cached.
/// `folder` is where the command will run; relative file names are read from there.
pub fn key(program: &Path, args: &[String], folder: &Path) -> Option<String> {
    let name = program.file_name()?.to_str()?;
    let (_, options) = CACHEABLE.iter().find(|(n, _)| *n == name)?;
    let mut hash = Sha256::new();
    let meta = std::fs::metadata(program).ok()?;
    field(&mut hash, program.as_os_str().as_encoded_bytes());
    field(&mut hash, &meta.len().to_le_bytes());
    field(&mut hash, &meta.mtime().to_le_bytes());
    for arg in args {
        // `@file` reads more arguments from a file, which this cannot follow.
        if arg.starts_with('@') || (arg.starts_with('-') && !allowed(name, options, arg)) {
            return None;
        }
        field(&mut hash, arg.as_bytes());
        let path = folder.join(arg);
        let path = path.as_path();
        let Ok(meta) = std::fs::metadata(path) else { continue };
        // Directories, devices and `/proc` files can change without notice.
        let real = std::fs::canonicalize(path).ok()?;
        if !meta.is_file() || meta.len() > MAX_INPUT || real.starts_with("/proc") || real.starts_with("/sys") {
            return None;
        }
        let mut file = std::fs::File::open(path).ok()?;
        hash.update(meta.len().to_le_bytes());
        let mut buffer = [0u8; 65536];
        loop {
            match file.read(&mut buffer).ok()? {
                0 => break,
                n => hash.update(&buffer[..n]),
            }
        }
    }
    // Relative names mean different files in different folders.
    field(&mut hash, folder.as_os_str().as_encoded_bytes());
    Some(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

impl Store {
    pub fn cached(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let hit = self
            .db
            .query_row("SELECT output FROM cache WHERE key = ?1", [key], |r| r.get(0))
            .optional()?;
        if hit.is_some() {
            self.db
                .execute("UPDATE cache SET last_used = ?2 WHERE key = ?1", params![key, now()])?;
        }
        Ok(hit)
    }

    pub fn remember(&self, key: &str, output: &[u8]) -> Result<()> {
        if output.len() > MAX_ENTRY {
            return Ok(());
        }
        self.db.execute(
            "INSERT OR REPLACE INTO cache (key, output, last_used) VALUES (?1, ?2, ?3)",
            params![key, output, now()],
        )?;
        self.trim_cache(MAX_TOTAL)
    }

    fn trim_cache(&self, limit: i64) -> Result<()> {
        self.db.execute(
            "DELETE FROM cache WHERE key IN (
               SELECT key FROM (
                 SELECT key, SUM(length(output)) OVER (ORDER BY last_used DESC, key) AS total
                 FROM cache)
               WHERE total > ?1)",
            [limit],
        )?;
        Ok(())
    }

    pub fn clear_cache(&self) -> Result<usize> {
        Ok(self.db.execute("DELETE FROM cache", [])?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_follows_file_contents_and_refuses_risky_commands() {
        let input = std::env::temp_dir().join(format!("deck-key-{}", std::process::id()));
        std::fs::write(&input, "one").unwrap();
        let strings = Path::new("/usr/bin/strings");
        let args = vec![input.display().to_string()];
        let first = key(strings, &args, Path::new("/")).unwrap();
        assert_eq!(key(strings, &args, Path::new("/")).unwrap(), first);
        std::fs::write(&input, "two").unwrap();
        assert_ne!(key(strings, &args, Path::new("/")).unwrap(), first);
        std::fs::remove_file(&input).unwrap();
        assert!(key(Path::new("/usr/bin/curl"), &args, Path::new("/")).is_none());
        assert!(key(Path::new("/usr/bin/file"), &["-C".into()], Path::new("/")).is_none());
        assert!(key(strings, &["@list".into()], Path::new("/")).is_none());
        assert!(key(strings, &["/tmp".into()], Path::new("/")).is_none());
        assert!(key(strings, &["-n8".into()], Path::new("/")).is_some());
        for (tool, option) in [("md5sum", "--chec"), ("file", "-kf"), ("objdump", "-S"), ("file", "-bC")] {
            let path = Path::new("/usr/bin").join(tool);
            assert!(key(&path, &[option.into()], Path::new("/")).is_none(), "{tool} {option}");
        }
    }

    #[test]
    fn evicts_least_recently_used() {
        let s = Store::in_memory().unwrap();
        s.remember("old", &[1; 10]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        s.remember("new", &[2; 10]).unwrap();
        s.trim_cache(15).unwrap();
        assert!(s.cached("old").unwrap().is_none());
        assert_eq!(s.cached("new").unwrap(), Some(vec![2; 10]));
    }
}
