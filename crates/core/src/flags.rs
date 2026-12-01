//! Finds strings shaped like flags, such as `flag{...}` or `PZCTF{...}`.

const MARKERS: [&str; 3] = ["ctf", "flag", "pz"];
/// The longest word accepted before the `{`.
pub const MAX_PREFIX: usize = 32;

pub fn find(text: &str) -> Vec<String> {
    find_with(text, "")
}

/// Like `find`, also accepting the competition's own words before `{`, given
/// as `PZ, boot` or `PZ{...}`.
pub fn find_with(text: &str, format: &str) -> Vec<String> {
    let own: Vec<String> = format
        .split([',', ' '])
        .filter_map(|w| w.split('{').next())
        .map(|w| w.trim().to_ascii_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    let bytes = text.as_bytes();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut found: Vec<String> = Vec::new();
    for (open, _) in text.match_indices('{') {
        let length = bytes[..open].iter().rev().take(MAX_PREFIX + 1).take_while(|&&b| word(b)).count();
        if length > MAX_PREFIX {
            continue;
        }
        let start = open - length;
        let prefix = text[start..open].to_ascii_lowercase();
        if !MARKERS.iter().any(|m| prefix.contains(m)) && !own.contains(&prefix) {
            continue;
        }
        let body = &bytes[open + 1..bytes.len().min(open + 102)];
        let Some(end) = body.iter().position(|&b| matches!(b, b'{' | b'}' | b'\n')) else { continue };
        if end == 0 || body[end] != b'}' {
            continue;
        }
        let flag = text[start..=open + 1 + end].to_string();
        if !found.contains(&flag) {
            found.push(flag);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_flags_and_ignores_code() {
        let text = "x flag{a_b} PZCTF{é} body{color:red} flag{} flag{open\n flag{a_b}";
        assert_eq!(find(text), ["flag{a_b}", "PZCTF{é}"]);
        assert_eq!(find_with("boot{x} other{y}", "boot{...}"), ["boot{x}"]);
        assert!(find(&format!("{}flag{{x}}", "a".repeat(100_000))).is_empty());
    }
}
