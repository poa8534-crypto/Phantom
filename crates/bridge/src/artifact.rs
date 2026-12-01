//! Facts about a challenge file, computed from its bytes.

use deck_core::{Result, flags};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

const MAX_SIZE: u64 = 64 * 1024 * 1024;
const POINTS: usize = 64;

/// Shannon entropy of a block, from 0 (one value) to 1 (all values equally).
fn entropy(block: &[u8]) -> f64 {
    let mut counts = [0usize; 256];
    for &b in block {
        counts[b as usize] += 1;
    }
    let total = block.len() as f64;
    let bits: f64 = counts
        .iter()
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = c as f64 / total;
            -p * p.log2()
        })
        .sum();
    ((bits / 8.0) * 1000.0).round() / 1000.0
}

fn strings(data: &[u8], limit: usize) -> Vec<String> {
    data.split(|b| !(b.is_ascii_graphic() || *b == b' '))
        .filter(|s| s.len() >= 5)
        .take(limit)
        .map(|s| String::from_utf8_lossy(&s[..s.len().min(200)]).into_owned())
        .collect()
}

fn hex_dump(data: &[u8]) -> String {
    data.chunks(16)
        .take(16)
        .enumerate()
        .map(|(row, bytes)| {
            let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
            let text: String = bytes
                .iter()
                .map(|&b| if b.is_ascii_graphic() { b as char } else { '.' })
                .collect();
            format!("{:08x}  {:<47}  {text}\n", row * 16, hex.join(" "))
        })
        .collect()
}

pub fn analyse(path: &Path) -> Result<Value> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        return Err("only ordinary files can be examined".into());
    }
    if meta.len() > MAX_SIZE {
        return Err("the file is larger than 64 MB; use the tool bench for it".into());
    }
    let mut data = Vec::new();
    std::fs::File::open(path)?.take(MAX_SIZE).read_to_end(&mut data)?;

    let describe = |extra: &[&str]| {
        Command::new("file")
            .args(extra)
            .arg("-b")
            .arg("--")
            .arg(path)
            .stdin(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default()
    };

    let block = data.len().div_ceil(POINTS).max(256);
    let points: Vec<Value> = data
        .chunks(block)
        .enumerate()
        .map(|(i, b)| {
            json!({"offset": i * block, "hexOffset": format!("0x{:X}", i * block), "entropy": entropy(b)})
        })
        .collect();
    let peak = points
        .iter()
        .max_by(|a, b| a["entropy"].as_f64().partial_cmp(&b["entropy"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));

    Ok(json!({
        "name": path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        "path": path.to_string_lossy(),
        "sizeBytes": data.len(),
        "mimeType": describe(&["--mime-type"]),
        "magicSignature": describe(&[]),
        "sha256": Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect::<String>(),
        "stringsPreview": strings(&data, 60),
        "hexPreview": hex_dump(&data),
        "peakEntropyOffset": peak.map_or("0x0".into(), |p| p["hexOffset"].clone()),
        "peakEntropyValue": peak.map_or(json!(0.0), |p| p["entropy"].clone()),
        "entropyPoints": points,
        "detectedFlags": flags::find(&String::from_utf8_lossy(&data)).into_iter().take(20).collect::<Vec<_>>(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_a_file() {
        let path = std::env::temp_dir().join(format!("deck-art-{}", std::process::id()));
        let mut bytes = vec![0u8; 512];
        bytes.extend((0..=255u8).cycle().take(512));
        bytes.extend(b"\0flag{inside}\0");
        std::fs::write(&path, &bytes).unwrap();
        let a = analyse(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(a["sizeBytes"], bytes.len());
        assert_eq!(a["detectedFlags"][0], "flag{inside}");
        assert_eq!(a["entropyPoints"][0]["entropy"], 0.0);
        assert!(a["peakEntropyValue"].as_f64().unwrap() > 0.9);
    }
}
