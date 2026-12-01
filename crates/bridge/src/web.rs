//! One GET request, and what the returned page reveals.
//!
//! Only runs when the student asks for it. Nothing in the page is executed.

use deck_core::{Result, flags};
use serde_json::{Value, json};
use std::process::{Command, Stdio};
use std::time::Instant;

fn between<'a>(text: &'a str, open: &str, close: &str, limit: usize) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut rest = text;
    while found.len() < limit {
        let Some(start) = rest.find(open) else { break };
        let after = &rest[start + open.len()..];
        let Some(end) = after.find(close) else { break };
        found.push(&after[..end]);
        rest = &after[end + close.len()..];
    }
    found
}

/// The value of `name="..."` inside one tag.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let at = lower.find(&format!("{name}="))? + name.len() + 1;
    let value = &tag[at..];
    let quote = value.chars().next()?;
    if quote == '"' || quote == '\'' {
        value[1..].split(quote).next().map(str::to_string)
    } else {
        value.split(|c: char| c.is_whitespace() || c == '>').next().map(str::to_string)
    }
}

fn tags<'a>(page: &'a str, lower: &str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name}");
    lower
        .match_indices(&open)
        .take(200)
        .filter_map(|(at, _)| page[at..].find('>').map(|end| &page[at..at + end]))
        .collect()
}

pub fn inspect(page: &str, headers: &str) -> Value {
    // ASCII lowercasing keeps byte positions, so indexes work on the original.
    let lower = page.to_ascii_lowercase();
    let title = lower.find("<title").and_then(|at| {
        let start = at + page[at..].find('>')? + 1;
        let end = start + lower[start..].find("</title")?;
        Some(page[start..end].trim().to_string())
    });
    let comments: Vec<String> = between(page, "<!--", "-->", 20)
        .into_iter()
        .map(|c| deck_core::memory::shorten(c.trim(), 400))
        .collect();
    let mut endpoints = Vec::new();
    for (tag, name) in [("a", "href"), ("script", "src"), ("link", "href"), ("form", "action")] {
        for t in tags(page, &lower, tag) {
            if let Some(v) = attribute(t, name).filter(|v| !v.is_empty() && !v.starts_with('#'))
                && !endpoints.contains(&v)
                && endpoints.len() < 60
            {
                endpoints.push(v);
            }
        }
    }
    // Each form owns the inputs up to its closing tag.
    let inputs_of = |form: &str| -> Vec<String> {
        let start = form.as_ptr() as usize - page.as_ptr() as usize;
        let end = lower[start..].find("</form").map_or(page.len(), |at| start + at);
        tags(&page[start..end], &lower[start..end], "input")
            .iter()
            .filter_map(|t| attribute(t, "name"))
            .collect()
    };
    let forms: Vec<Value> = tags(page, &lower, "form")
        .iter()
        .take(20)
        .map(|t| {
            json!({
                "action": attribute(t, "action").unwrap_or_default(),
                "method": attribute(t, "method").unwrap_or_else(|| "get".into()).to_uppercase(),
                "inputs": inputs_of(t),
            })
        })
        .collect();
    let header = |name: &str| {
        headers.lines().rev().find_map(|l| {
            let (key, value) = l.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim().to_string())
        })
    };
    json!({
        "title": title.unwrap_or_else(|| "(no title)".into()),
        "poweredBy": header("x-powered-by").or_else(|| header("server")).unwrap_or_default(),
        "htmlComments": comments,
        "forms": forms,
        "endpoints": endpoints,
        "headers": headers,
        "rawSnippet": deck_core::memory::shorten(page, 4000),
        "flags": flags::find(&format!("{headers}\n{page}")),
    })
}

/// Fetch `url` with curl. Returns `(page facts, request log entry)`.
pub fn fetch(url: &str) -> Result<(Value, Value)> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("only http:// and https:// addresses can be fetched".into());
    }
    let started = Instant::now();
    let out = Command::new("curl")
        .args(["-sS", "-i", "--globoff", "--proto", "=http,https", "--max-time", "20"])
        .args(["--max-filesize", "2000000", "--url", url])
        .stdin(Stdio::null())
        .output()?;
    let latency = started.elapsed().as_millis() as u64;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(deck_core::runner::clean(why.trim()).into());
    }
    Ok(read_response(url, &out.stdout, latency))
}

fn read_response(url: &str, raw: &[u8], latency: u64) -> (Value, Value) {
    let text = deck_core::runner::clean(&String::from_utf8_lossy(raw));
    // Skip interim responses such as `100 Continue` or a proxy's `200`.
    let mut rest = text.as_str();
    let (headers, body) = loop {
        let (head, body) = rest.split_once("\n\n").unwrap_or((rest, ""));
        if body.starts_with("HTTP/") {
            rest = body;
        } else {
            break (head, body);
        }
    };
    let status_line = headers.lines().next().unwrap_or_default().to_string();
    let status: u16 = status_line.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut page = inspect(body, headers);
    page["url"] = json!(url);
    page["statusCode"] = json!(status);
    page["statusText"] = json!(status_line);
    let log = json!({
        "method": "GET", "url": url, "status": status, "latencyMs": latency,
        "note": page["title"], "bodySnippet": deck_core::memory::shorten(body, 1500),
    });
    (page, log)
}

/// A request the student wrote.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    /// One `Name: value` per line.
    pub headers: String,
    pub body: String,
    pub follow: bool,
    /// Accept certificates that do not check out.
    pub insecure: bool,
}

impl HttpRequest {
    fn check(&self) -> Result<()> {
        if !(self.url.starts_with("http://") || self.url.starts_with("https://")) {
            return Err("the address must start with http:// or https://".into());
        }
        if self.method.is_empty() || !self.method.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err("the method must be capital letters".into());
        }
        for line in self.headers.lines().filter(|l| !l.trim().is_empty()) {
            // curl reads `@file` as a file of headers.
            if line.starts_with('@') || !line.contains([':', ';']) {
                return Err(format!("not a header line: {line}").into());
            }
        }
        Ok(())
    }

    /// Arguments for curl. The body is passed on standard input.
    fn curl_args(&self) -> Vec<String> {
        let mut args: Vec<String> = ["-sS", "-i", "--globoff", "--proto", "=http,https", "--max-time", "30", "--max-filesize", "4000000"]
            .map(String::from)
            .to_vec();
        if self.method == "HEAD" {
            args.push("--head".into());
        } else {
            args.extend(["-X".into(), self.method.clone()]);
        }
        for line in self.headers.lines().filter(|l| !l.trim().is_empty()) {
            args.extend(["-H".into(), line.trim_end().into()]);
        }
        if !self.body.is_empty() {
            args.extend(["--data-binary".into(), "@-".into()]);
        }
        if self.follow {
            args.extend(["--location", "--max-redirs", "5", "--proto-redir", "=http,https"].map(String::from));
        }
        if self.insecure {
            args.push("--insecure".into());
        }
        args.extend(["--url".into(), self.url.clone()]);
        args
    }

    /// The same request as a command line, to paste elsewhere.
    pub fn as_curl(&self) -> String {
        let mut args = self.curl_args();
        if let Some(at) = args.iter().position(|a| a == "@-") {
            args[at - 1] = "--data-raw".into();
            args[at] = self.body.clone();
        }
        shell_words::join(std::iter::once("curl".to_string()).chain(args))
    }

    pub fn send(&self) -> Result<(Value, Value)> {
        self.check()?;
        let started = Instant::now();
        let mut child = Command::new("curl")
            .args(self.curl_args())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut input = child.stdin.take().expect("piped");
        let body = self.body.clone();
        let writer = std::thread::spawn(move || std::io::Write::write_all(&mut input, body.as_bytes()));
        let out = child.wait_with_output()?;
        let _ = writer.join();
        let latency = started.elapsed().as_millis() as u64;
        if !out.status.success() {
            return Err(deck_core::runner::clean(String::from_utf8_lossy(&out.stderr).trim()).into());
        }
        let mut result = read_response(&self.url, &out.stdout, latency);
        result.1["method"] = json!(self.method);
        result.1["request"] = json!({"headers": self.headers, "body": self.body,
            "follow": self.follow, "insecure": self.insecure});
        Ok(result)
    }

    /// Read a raw request as Burp shows it. `https` decides the scheme.
    pub fn from_raw(raw: &str, https: bool) -> Result<Self> {
        let text = raw.replace("\r\n", "\n");
        let (head, body) = text.split_once("\n\n").unwrap_or((text.trim_end(), ""));
        let mut lines = head.lines();
        let mut first = lines.next().ok_or("the request is empty")?.split_whitespace();
        let method = first.next().ok_or("no method")?.to_string();
        let path = first.next().ok_or("no path")?;
        let mut host = String::new();
        let mut headers = Vec::new();
        for line in lines {
            let (name, value) = line.split_once(':').ok_or("a header line has no `:`")?;
            if name.eq_ignore_ascii_case("host") {
                host = value.trim().to_string();
            } else if !name.eq_ignore_ascii_case("content-length") {
                headers.push(line.to_string());
            }
        }
        let url = if path.starts_with("http") {
            path.to_string()
        } else if host.is_empty() {
            return Err("there is no Host header".into());
        } else {
            format!("{}://{host}{path}", if https { "https" } else { "http" })
        };
        let request = Self { method, url, headers: headers.join("\n"), body: body.trim_end_matches('\n').into(), follow: false, insecure: https };
        request.check()?;
        Ok(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_page() {
        let html = "<html><TITLE>Hi é</title><!-- flag{in_comment} --><a href='/admin'>x</a>\
                    <form action=/login method=post><input name=\"user\"></form>";
        let p = inspect(html, "HTTP/1.1 200 OK\nServer: demo");
        assert_eq!(p["title"], "Hi é");
        assert_eq!(p["poweredBy"], "demo");
        assert_eq!(p["flags"][0], "flag{in_comment}");
        assert_eq!(p["endpoints"], json!(["/admin", "/login"]));
        assert_eq!(p["forms"][0]["method"], "POST");
        assert!(fetch("file:///etc/passwd").is_err());
        let r = HttpRequest::from_raw("POST /a?x=1 HTTP/1.1\r\nHost: h.test:81\r\nContent-Length: 9\r\nCookie: s=1\r\n\r\nu=a&p=b", false).unwrap();
        assert_eq!((r.method.as_str(), r.url.as_str(), r.headers.as_str(), r.body.as_str()),
            ("POST", "http://h.test:81/a?x=1", "Cookie: s=1", "u=a&p=b"));
        assert!(r.as_curl().contains("--data-raw 'u=a&p=b'"));
        let bad = HttpRequest { method: "GET".into(), url: "http://x/".into(), headers: "@/etc/passwd".into(), ..Default::default() };
        assert!(bad.send().is_err());
    }
}
