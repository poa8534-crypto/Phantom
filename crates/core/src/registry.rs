//! The list of tools: Kali menu entries plus the user's own manifests.

use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Tool {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Program to run: a name on PATH or a full path.
    pub program: String,
    /// Arguments pre-filled in the interface.
    #[serde(default)]
    pub args: String,
    #[serde(default = "custom")]
    pub categories: Vec<String>,
    /// Interactive or root tools open in a real terminal window.
    #[serde(default)]
    pub terminal: bool,
    #[serde(default)]
    pub root: bool,
}

fn custom() -> Vec<String> {
    vec!["custom".into()]
}

/// Category for installed programs that have no menu entry or manifest.
/// They are listed only when searched for or when the category is picked.
pub const PROGRAMS: &str = "other-programs";

#[derive(Debug, Default)]
pub struct Registry {
    pub tools: Vec<Tool>,
    /// Manifests that could not be loaded, shown to the user.
    pub problems: Vec<String>,
}

impl Registry {
    /// Scan `desktop_dir` for Kali entries and `manifest_dir` for user tools.
    /// A user tool replaces a Kali tool of the same name.
    pub fn load(desktop_dir: &Path, manifest_dir: &Path) -> Self {
        let mut by_name = BTreeMap::new();
        let mut problems = Vec::new();
        for path in files_with(desktop_dir, "desktop") {
            if let Some(tool) = std::fs::read_to_string(path).ok().and_then(|t| parse_desktop(&t)) {
                by_name.insert(tool.name.to_lowercase(), tool);
            }
        }
        for path in files_with(manifest_dir, "toml") {
            let loaded = std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|t| toml::from_str::<Tool>(&t).map_err(|e| e.to_string()));
            match loaded {
                Ok(tool) => {
                    by_name.insert(tool.name.to_lowercase(), tool);
                }
                Err(e) => problems.push(format!("{}: {e}", path.display())),
            }
        }
        Self { tools: by_name.into_values().collect(), problems }
    }

    pub fn load_system() -> Self {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let mut registry =
            Self::load(Path::new("/usr/share/applications"), &home.join(".config/ctfdeck/tools"));
        let path = std::env::var_os("PATH").unwrap_or_default();
        registry.add_programs(std::env::split_paths(&path));
        registry
    }

    /// Add every executable in `dirs` that is not already listed.
    pub fn add_programs(&mut self, dirs: impl Iterator<Item = PathBuf>) {
        let mut known: BTreeSet<String> = self
            .tools
            .iter()
            .flat_map(|t| [t.name.to_lowercase(), t.program.to_lowercase()])
            .collect();
        for entry in dirs.filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            let executable = std::fs::metadata(entry.path())
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
            if executable && known.insert(name.to_lowercase()) {
                self.tools.push(Tool {
                    name: name.clone(),
                    description: String::new(),
                    program: name,
                    args: String::new(),
                    categories: vec![PROGRAMS.into()],
                    terminal: false,
                    root: false,
                });
            }
        }
        self.tools.sort_by_key(|t| t.name.to_lowercase());
    }

    pub fn categories(&self) -> Vec<String> {
        let mut all: Vec<String> = self.tools.iter().flat_map(|t| t.categories.clone()).collect();
        all.sort();
        all.dedup();
        all
    }

    /// Indexes of tools matching every word of `query`, within `category` if given.
    pub fn search(&self, query: &str, category: Option<&str>) -> Vec<usize> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        (0..self.tools.len())
            .filter(|&i| {
                let t = &self.tools[i];
                let text = format!("{} {}", t.name, t.description).to_lowercase();
                let in_scope = match category {
                    Some(c) => t.categories.iter().any(|x| x == c),
                    None => !words.is_empty() || !t.categories.iter().any(|x| x == PROGRAMS),
                };
                in_scope
                    && words.iter().all(|w| text.contains(w))
            })
            .collect()
    }
}

fn files_with(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == extension))
        .collect();
    paths.sort();
    paths
}

/// Read one `.desktop` file. Returns `None` unless it is a runnable Kali tool.
fn parse_desktop(text: &str) -> Option<Tool> {
    let mut fields = BTreeMap::new();
    for line in text.lines().skip_while(|l| l.trim() != "[Desktop Entry]").skip(1) {
        if line.starts_with('[') {
            break;
        }
        if let Some((key, value)) = line.split_once('=') {
            fields.entry(key.trim()).or_insert_with(|| value.trim());
        }
    }
    let categories: Vec<String> = fields
        .get("Categories")?
        .split(';')
        .filter_map(|c| c.strip_prefix("kali-"))
        .map(str::to_string)
        .collect();
    if categories.is_empty() {
        return None;
    }
    // `%f`, `%U` and friends are placeholders filled in by desktop launchers.
    let mut words = shell_words::split(fields.get("Exec")?).ok()?;
    words.retain(|w| !w.starts_with('%'));
    if words.first()?.ends_with("exec-in-shell") {
        words = shell_words::split(words.get(1)?).ok()?;
    }
    let root = matches!(words.first()?.as_str(), "sudo" | "pkexec");
    if root {
        words.remove(0);
    }
    if words.is_empty() {
        return None;
    }
    let program = words.remove(0);
    Some(Tool {
        name: fields.get("Name")?.to_string(),
        description: fields.get("Comment").unwrap_or(&"").to_string(),
        program,
        args: shell_words::join(&words),
        categories,
        // Kali marks nearly every entry `Terminal=true`, only to show its help
        // there. Just the root ones really need a terminal.
        terminal: root,
        root,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(exec: &str) -> String {
        format!("[Desktop Entry]\nName=x\nComment=Test\nExec={exec}\nTerminal=true\nCategories=kali-forensics;Other;\n")
    }

    #[test]
    fn unwraps_kali_shell_helper_and_sudo() {
        let t = parse_desktop(&entry(r#"/usr/share/kali-menu/exec-in-shell "sudo arpspoof -h""#)).unwrap();
        assert_eq!((t.program.as_str(), t.args.as_str(), t.root), ("arpspoof", "-h", true));
        assert_eq!(t.categories, ["forensics"]);
    }

    #[test]
    fn drops_launcher_placeholders() {
        let t = parse_desktop(&entry("cherrytree %f")).unwrap();
        assert_eq!((t.program.as_str(), t.args.as_str()), ("cherrytree", ""));
    }

    #[test]
    fn ignores_non_kali_entries() {
        assert!(parse_desktop("[Desktop Entry]\nName=a\nExec=a\nCategories=Office;\n").is_none());
    }

    #[test]
    fn programs_appear_only_when_searched() {
        let mut r = Registry::default();
        r.add_programs([PathBuf::from("/bin")].into_iter());
        assert!(r.search("", None).is_empty());
        assert!(!r.search("sleep", None).is_empty());
        assert!(!r.search("", Some(PROGRAMS)).is_empty());
    }

    #[test]
    fn user_manifest_loads_searches_and_reports_errors() {
        let dir = std::env::temp_dir().join(format!("deck-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.toml"), "name = \"Artex\"\nprogram = \"artex\"\n").unwrap();
        std::fs::write(dir.join("b.toml"), "name = 3").unwrap();
        let r = Registry::load(Path::new("/nonexistent"), &dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(r.search("art", Some("custom")), [0]);
        assert!(r.search("art", Some("forensics")).is_empty());
        assert_eq!(r.problems.len(), 1);
    }
}
