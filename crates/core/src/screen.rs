//! Screen capture, only when asked, through the reviewed axuse X11 driver.
//!
//! The helper script only calls the window list and capture (the driver it loads
//! also has mouse and keyboard code, which the script never calls or exposes)
//! and runs with networking switched off.

use crate::{Result, process};
use base64::Engine;
use serde::Deserialize;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Deserialize)]
pub struct Window {
    pub id: u32,
    pub title: String,
    #[serde(default)]
    pub application: String,
}

pub struct Screen {
    pub node: PathBuf,
    pub script: PathBuf,
}

impl Screen {
    fn call(&self, args: &[&str]) -> Result<String> {
        let mut command = Command::new("timeout");
        command
            .args(["--foreground", "30", "unshare", "-rn"])
            .arg(&self.node)
            .arg(&self.script)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let child = process::spawn_detached(&mut command)?;
        let group = child.id() as i32;
        let out = child.wait_with_output();
        process::unregister(group);
        let out = out?;
        if !out.status.success() {
            let why = String::from_utf8_lossy(&out.stderr);
            return Err(format!("screen capture failed: {}", crate::runner::clean(why.trim())).into());
        }
        Ok(String::from_utf8(out.stdout)?)
    }

    pub fn windows(&self) -> Result<Vec<Window>> {
        Ok(serde_json::from_str(&self.call(&["list"])?)?)
    }

    /// A JPEG of the screen area covered by one window. Anything lying on top of
    /// that window is captured too, so show it to the user before sending it.
    pub fn capture(&self, window: u32) -> Result<Vec<u8>> {
        let text = self.call(&["shot", &window.to_string()])?;
        Ok(base64::engine::general_purpose::STANDARD.decode(text.trim())?)
    }
}
