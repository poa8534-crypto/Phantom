//! Running an untrusted program with no network and no view of your files.
//!
//! Uses bubblewrap. The challenge's own folder is the only writable place.

use std::path::Path;

/// Arguments for `bwrap` that run `program args` inside `folder`.
pub fn command(folder: &Path, program: &str, args: &[String]) -> Vec<String> {
    let folder = folder.to_string_lossy().into_owned();
    let mut words: Vec<String> = ["--unshare-all", "--die-with-parent", "--new-session", "--clearenv",
        "--setenv", "PATH", "/usr/bin:/bin:/usr/sbin:/sbin", "--setenv", "HOME", "/tmp",
        "--setenv", "LANG", "C.UTF-8", "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"]
        .map(String::from)
        .to_vec();
    for system in ["/usr", "/bin", "/sbin", "/lib", "/lib64", "/etc/alternatives", "/etc/ld.so.cache"] {
        words.extend(["--ro-bind-try".into(), system.into(), system.into()]);
    }
    words.extend(["--bind".into(), folder.clone(), folder.clone(), "--chdir".into(), folder, "--".into()]);
    words.push(program.into());
    words.extend(args.iter().cloned());
    words
}
