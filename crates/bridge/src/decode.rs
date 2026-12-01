//! Quick decoders for the interface.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};

fn base64_text(input: &str) -> Option<String> {
    let clean: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    let body = clean.trim_end_matches('=');
    let bytes = STANDARD_NO_PAD.decode(body).or_else(|_| URL_SAFE_NO_PAD.decode(body)).ok()?;
    String::from_utf8(bytes).ok()
}

fn hex_bytes(input: &str) -> Option<Vec<u8>> {
    let clean: String = input.chars().filter(|c| !c.is_whitespace() && *c != ':').collect();
    let clean = clean.strip_prefix("0x").unwrap_or(&clean);
    if clean.is_empty() || !clean.len().is_multiple_of(2) || !clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..clean.len()).step_by(2).map(|i| u8::from_str_radix(&clean[i..i + 2], 16).ok()).collect()
}

fn rot13(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            'a'..='m' | 'A'..='M' => (c as u8 + 13) as char,
            'n'..='z' | 'N'..='Z' => (c as u8 - 13) as char,
            _ => c,
        })
        .collect()
}

fn url(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let pair = bytes.get(i + 1..i + 3).filter(|p| p.iter().all(u8::is_ascii_hexdigit));
        match (bytes[i], pair) {
            (b'%', Some(p)) => {
                let text = std::str::from_utf8(p).unwrap_or("00");
                out.push(u8::from_str_radix(text, 16).unwrap_or(0));
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn jwt(input: &str) -> Option<String> {
    let mut parts = input.trim().split('.');
    let header = base64_text(parts.next()?)?;
    let payload = base64_text(parts.next()?)?;
    Some(format!("header: {header}\npayload: {payload}\n(signature not checked)"))
}

/// Single-byte XOR over hex or raw bytes; keeps results that contain a flag.
fn xor(input: &str) -> Option<(u8, String)> {
    let data = hex_bytes(input).unwrap_or_else(|| input.as_bytes().to_vec());
    (1..=255u8).find_map(|key| {
        let text = String::from_utf8(data.iter().map(|b| b ^ key).collect()).ok()?;
        (!deck_core::flags::find(&text).is_empty()).then_some((key, text))
    })
}

fn base32(input: &str) -> Option<String> {
    let mut bits = 0u64;
    let mut count = 0;
    let mut out = Vec::new();
    for c in input.trim().trim_end_matches('=').chars().filter(|c| !c.is_whitespace()) {
        let v = match c.to_ascii_uppercase() {
            c @ 'A'..='Z' => c as u64 - 'A' as u64,
            c @ '2'..='7' => c as u64 - '2' as u64 + 26,
            _ => return None,
        };
        bits = (bits << 5 | v) & 0xFFFF;
        count += 5;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    String::from_utf8(out).ok().filter(|t| !t.is_empty())
}

fn base85(input: &str) -> Option<String> {
    let body: Vec<u8> = input.trim().trim_start_matches("<~").trim_end_matches("~>").bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::new();
    for group in body.chunks(5) {
        let mut value = 0u64;
        for i in 0..5 {
            let c = group.get(i).copied().unwrap_or(b'u');
            if !(b'!'..=b'u').contains(&c) {
                return None;
            }
            value = value * 85 + u64::from(c - b'!');
        }
        out.extend_from_slice(&u32::try_from(value).ok()?.to_be_bytes()[..group.len().saturating_sub(1)]);
    }
    String::from_utf8(out).ok().filter(|t| !t.is_empty())
}

fn caesar(input: &str, shift: u8) -> String {
    input
        .chars()
        .map(|c| match c {
            'a'..='z' => ((c as u8 - b'a' + shift) % 26 + b'a') as char,
            'A'..='Z' => ((c as u8 - b'A' + shift) % 26 + b'A') as char,
            _ => c,
        })
        .collect()
}

/// Repeating-key XOR, recovering the key from a known start such as `flag{`.
fn xor_with_crib(data: &[u8]) -> Option<(String, String)> {
    for crib in ["flag{", "FLAG{", "CTF{", "ctf{"] {
        if data.len() < crib.len() {
            continue;
        }
        let stream: Vec<u8> = data.iter().zip(crib.bytes()).map(|(d, c)| d ^ c).collect();
        for length in 2..=stream.len() {
            let key = &stream[..length];
            let plain: Vec<u8> = data.iter().enumerate().map(|(i, d)| d ^ key[i % length]).collect();
            if let Ok(text) = String::from_utf8(plain)
                && printable(&text)
                && text.ends_with('}')
                && !deck_core::flags::find(&text).is_empty()
            {
                return Some((String::from_utf8_lossy(key).into_owned(), text));
            }
        }
    }
    None
}

/// Peel layers of encoding until a flag appears: `(steps taken, result)`.
fn chain(input: &str) -> Option<(String, String)> {
    let mut layer = vec![(String::new(), input.trim().to_string())];
    for _ in 0..4 {
        let mut next = Vec::new();
        for (path, text) in &layer {
            let hex = hex_bytes(text).and_then(|b| String::from_utf8(b).ok());
            let mut results = vec![("base64", base64_text(text)), ("hex", hex), ("base32", base32(text))];
            results.push(("url", text.contains('%').then(|| url(text))));
            for (name, out) in results {
                let Some(out) = out.filter(|t| printable(t) && t != text) else { continue };
                let path = if path.is_empty() { name.to_string() } else { format!("{path} > {name}") };
                if !deck_core::flags::find(&out).is_empty() {
                    return Some((path, out));
                }
                next.push((path, out));
            }
            for shift in 1..26 {
                let out = caesar(text, shift);
                if !deck_core::flags::find(&out).is_empty() {
                    return Some((format!("{path} > caesar {shift}"), out));
                }
            }
        }
        next.truncate(32);
        layer = next;
    }
    None
}

/// Returns `(method used, result)`. The result is empty when nothing applied.
pub fn decode(input: &str, method: &str) -> (String, String) {
    let hex = || hex_bytes(input).map(|b| String::from_utf8_lossy(&b).into_owned());
    let found = match method {
        "base64" => base64_text(input),
        "hex" => hex(),
        "rot13" => Some(rot13(input)),
        "url" => Some(url(input)),
        "jwt" => jwt(input),
        "base32" => base32(input),
        "base85" => base85(input),
        "caesar" => Some((1..26).map(|n| format!("{n:2}: {}", caesar(input, n))).collect::<Vec<_>>().join("\n")),
        "xor-key" => {
            let data = hex_bytes(input).unwrap_or_else(|| input.as_bytes().to_vec());
            return match xor_with_crib(&data) {
                Some((key, text)) => (format!("xor key {key:?}"), text),
                None => ("xor key (not found)".into(), String::new()),
            };
        }
        "xor" => return match xor(input) {
            Some((key, text)) => (format!("xor 0x{key:02x}"), text),
            None => ("xor (no flag found)".into(), String::new()),
        },
        _ => {
            if let Some((path, text)) = chain(input) {
                return (path.trim_start_matches(" > ").to_string(), text);
            }
            if let Some(t) = jwt(input).filter(|_| input.starts_with("eyJ")) {
                return ("jwt".into(), t);
            }
            if let Some(t) = hex().filter(|t| printable(t)) {
                return ("hex".into(), t);
            }
            if let Some(t) = base64_text(input).filter(|t| printable(t)) {
                return ("base64".into(), t);
            }
            if input.contains('%') {
                return ("url".into(), url(input));
            }
            if let Some((key, text)) = xor(input) {
                return (format!("xor 0x{key:02x}"), text);
            }
            return ("rot13".into(), rot13(input));
        }
    };
    (method.to_string(), found.unwrap_or_default())
}

fn printable(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| !c.is_control() || c.is_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_common_forms() {
        assert_eq!(decode("ZmxhZ3t4fQ==", "auto"), ("base64".into(), "flag{x}".into()));
        assert_eq!(decode("666c61677b787d", "auto").1, "flag{x}");
        assert_eq!(decode("synt{k}", "rot13").1, "flag{x}");
        assert_eq!(decode("MZWGCZ33PB6Q====", "base32").1, "flag{x}");
        assert_eq!(decode("<~9jqo^BlbD-BleB1DJ+*+F(f,q~>", "base85").1, "Man is distinguished");
        let twice = base64::engine::general_purpose::STANDARD.encode(base64::engine::general_purpose::STANDARD.encode("flag{deep}"));
        assert_eq!(decode(&twice, "auto"), ("base64 > base64".into(), "flag{deep}".into()));
        let keyed: String = "flag{repeating}".bytes().zip("k3y".bytes().cycle()).map(|(a, b)| format!("{:02x}", a ^ b)).collect();
        assert_eq!(decode(&keyed, "xor-key").1, "flag{repeating}");
        assert_eq!(decode("a%20b%zz%", "url").1, "a b%zz%");
        assert_eq!(decode("%é", "url").1, "%é");
        let hidden: String = b"flag{x}".iter().map(|b| format!("{:02x}", b ^ 0x41)).collect();
        assert_eq!(decode(&hidden, "xor"), ("xor 0x41".into(), "flag{x}".into()));
    }
}
