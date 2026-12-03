//! One GET request, and what the returned page reveals.
//!
//! Only runs when the student asks for it. Nothing in the page is executed.

use deck_core::netguard::Pin;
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

/// The words on a page, as a reader sees them: scripts and styles dropped, tags removed, entities decoded, white space
/// squeezed. A task described on a page lives here, not in the first bytes of its HTML.
pub fn readable_text(page: &str) -> String {
    let lower = page.to_ascii_lowercase();
    let mut out = String::with_capacity(page.len() / 2);
    let mut at = 0;
    while at < page.len() {
        let Some(open) = lower[at..].find('<').map(|i| at + i) else {
            out.push_str(&page[at..]);
            break;
        };
        out.push_str(&page[at..open]);
        // skip whole <script> and <style> blocks
        let skip = ["script", "style"].iter().find(|t| lower[open..].starts_with(&format!("<{t}")));
        let close = match skip {
            Some(t) => lower[open..].find(&format!("</{t}")).and_then(|i| lower[open + i..].find('>').map(|j| open + i + j)),
            None => lower[open..].find('>').map(|i| open + i),
        };
        out.push(' ');
        match close {
            Some(c) => at = c + 1,
            None => break,
        }
    }
    let decoded = out.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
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
        "text": deck_core::memory::shorten(&readable_text(page), 20_000),
        "flags": flags::find(&format!("{headers}\n{page}")),
    })
}

/// Fetch `url` with curl, connecting to `pin` when given (the address the scope check approved).
/// Returns `(page facts, request log entry)`.
pub fn fetch(url: &str, pin: Option<&Pin>) -> Result<(Value, Value)> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("only http:// and https:// addresses can be fetched".into());
    }
    let started = Instant::now();
    let out = Command::new("curl")
        // `-q` first: a `~/.curlrc` must not add `--location` or a different resolve.
        .args(["-q", "-sS", "-i", "--globoff", "--proto", "=http,https", "--max-time", "20"])
        .args(pin.map(Pin::curl_args).into_iter().flatten())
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

/// The status and `Location` of a redirect in a raw response with headers, if it is one.
fn redirect(raw: &[u8]) -> Option<(u16, String)> {
    let text = String::from_utf8_lossy(raw).replace("\r\n", "\n");
    let mut head = text.as_str();
    // Skip interim responses such as `100 Continue`.
    while let Some((h, rest)) = head.split_once("\n\n") {
        head = h;
        if rest.starts_with("HTTP/") { head = rest; } else { break; }
    }
    let status: u16 = head.lines().next()?.split_whitespace().nth(1)?.parse().ok()?;
    if !matches!(status, 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    head.lines()
        .find_map(|l| l.split_once(':').filter(|(n, _)| n.eq_ignore_ascii_case("location")))
        .map(|(_, v)| (status, v.trim().to_string()))
}

/// Whether `location` starts with a scheme (`name:`), the only thing that makes it absolute.
/// `/login?next=http://x` is a path.
fn has_scheme(location: &str) -> bool {
    let Some((scheme, _)) = location.split_once(':') else { return false };
    scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b))
}

/// A redirect's address made absolute against the one it came from. The scheme is made lower case.
fn resolve(base: &str, location: &str) -> String {
    if has_scheme(location) {
        let (scheme, rest) = location.split_once(':').unwrap_or_default();
        return format!("{}:{rest}", scheme.to_ascii_lowercase());
    }
    let (scheme, rest) = base.split_once("://").unwrap_or(("http", base));
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(host_end);
    if let Some(net) = location.strip_prefix("//") {
        return format!("{scheme}://{net}");
    }
    if location.starts_with('/') {
        return format!("{scheme}://{host}{location}");
    }
    let dir = path.split(['?', '#']).next().unwrap_or("");
    let dir = &dir[..dir.rfind('/').map_or(0, |i| i + 1)];
    let dir = if dir.is_empty() { "/" } else { dir };
    format!("{scheme}://{host}{dir}{location}")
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

/// Scheme, host and port: where `Cookie` and `Authorization` may go.
fn origin(url: &str) -> Option<(String, String, u16)> {
    deck_core::netguard::target(url).ok().map(|t| (t.scheme, t.host, t.port))
}

/// A `Cookie` or `Authorization` header line (`Name: value`, or curl's empty `Name;`).
fn secret(line: &str) -> bool {
    let name = line.split([':', ';']).next().unwrap_or("").trim();
    name.eq_ignore_ascii_case("cookie") || name.eq_ignore_ascii_case("authorization")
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

    /// Arguments for curl, for a command line to paste elsewhere (it follows redirects itself).
    fn curl_args(&self) -> Vec<String> {
        let mut args = self.curl_args_once(&self.url, &self.method, !self.body.is_empty(), None, true);
        if self.follow {
            let at = args.len() - 2; // before `--url <url>`
            args.splice(at..at, ["--location", "--max-redirs", "5", "--proto-redir", "=http,https"].map(String::from));
        }
        args
    }

    /// Arguments for one request, never following a redirect: this program does that, checking every hop.
    /// The body is passed on standard input. `pin` is the address the scope check approved. Without
    /// `secrets`, `Cookie` and `Authorization` headers are left out (a redirect to another host).
    fn curl_args_once(&self, url: &str, method: &str, with_body: bool, pin: Option<&Pin>, secrets: bool) -> Vec<String> {
        let mut args: Vec<String> = ["-q", "-sS", "-i", "--globoff", "--proto", "=http,https", "--max-time", "30", "--max-filesize", "4000000"]
            .map(String::from)
            .to_vec();
        if method == "HEAD" {
            args.push("--head".into());
        } else {
            args.extend(["-X".into(), method.to_string()]);
        }
        for line in self.headers.lines().filter(|l| !l.trim().is_empty() && (secrets || !secret(l))) {
            args.extend(["-H".into(), line.trim_end().into()]);
        }
        if with_body {
            args.extend(["--data-binary".into(), "@-".into()]);
        }
        if self.insecure {
            args.push("--insecure".into());
        }
        args.extend(pin.map(Pin::curl_args).into_iter().flatten());
        args.extend(["--url".into(), url.to_string()]);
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

    /// Send it. The address, and with `follow` each redirect read here, is passed to `allowed` before it
    /// is requested, so an in-scope address cannot lead the request to one that is not. `allowed` returns
    /// the address curl must connect to, if the host is a name.
    pub fn send(&self, allowed: &dyn Fn(&str) -> Result<Option<Pin>>) -> Result<(Value, Value)> {
        self.check()?;
        let mut pin = allowed(&self.url)?;
        let origin = origin(&self.url);
        let started = Instant::now();
        let (mut url, mut method, mut body) = (self.url.clone(), self.method.clone(), self.body.clone());
        let mut hops = 0;
        let out = loop {
            let mut child = Command::new("curl")
                .args(self.curl_args_once(&url, &method, !body.is_empty(), pin.as_ref(), origin.is_some() && origin == self::origin(&url)))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?;
            let mut input = child.stdin.take().expect("piped");
            let sent = body.clone();
            let writer = std::thread::spawn(move || std::io::Write::write_all(&mut input, sent.as_bytes()));
            let out = child.wait_with_output()?;
            let _ = writer.join();
            if !out.status.success() {
                return Err(deck_core::runner::clean(String::from_utf8_lossy(&out.stderr).trim()).into());
            }
            let Some((status, location)) = self.follow.then(|| redirect(&out.stdout)).flatten() else { break out };
            hops += 1;
            if hops > 5 {
                return Err("more than 5 redirects".into());
            }
            let next = resolve(&url, &location);
            if !(next.starts_with("http://") || next.starts_with("https://")) {
                return Err(format!("the redirect leads somewhere that is not http or https: {next}").into());
            }
            pin = allowed(&next).map_err(|e| format!("a redirect to {next} was not followed: {e}"))?;
            // As curl does: 303, and 301 or 302 after a POST, turn into a GET without the body.
            if status == 303 || (matches!(status, 301 | 302) && method == "POST") {
                if method != "HEAD" {
                    method = "GET".into();
                }
                body.clear();
            }
            url = next;
        };
        let latency = started.elapsed().as_millis() as u64;
        let mut result = read_response(&url, &out.stdout, latency);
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
    fn the_readable_text_of_a_long_page_keeps_what_comes_late() {
        let filler = "<p>filler</p>".repeat(900);
        let page = format!("<html><head><style>body{{color:red}}</style><script>var x=1;</script></head><body>{filler}<p>The secret is Um9sbGlu &amp; more</p>{filler}</body></html>");
        let text = readable_text(&page);
        assert!(text.contains("The secret is Um9sbGlu & more"), "kept from the middle of a long page");
        assert!(!text.contains("color:red") && !text.contains("var x"));
        let facts = inspect(&page, "");
        assert!(facts["text"].as_str().unwrap().contains("Um9sbGlu"));
        assert!(!facts["rawSnippet"].as_str().unwrap().contains("Um9sbGlu"), "the raw snippet is cut: that was the problem");
    }

    #[test]
    fn redirects_are_read_and_made_absolute() {
        assert_eq!(redirect(b"HTTP/1.1 302 Found\r\nLocation: /b\r\n\r\n"), Some((302, "/b".into())));
        assert_eq!(redirect(b"HTTP/1.1 200 OK\r\nLocation: /b\r\n\r\n"), None);
        assert_eq!(resolve("http://a.test/x/y?q=1", "/b"), "http://a.test/b");
        assert_eq!(resolve("http://a.test/x/y", "z"), "http://a.test/x/z");
        assert_eq!(resolve("https://a.test", "//evil.test/p"), "https://evil.test/p");
        assert_eq!(resolve("http://a.test/", "http://127.0.0.1:1/"), "http://127.0.0.1:1/");
        // Only a leading scheme makes it absolute.
        assert_eq!(resolve("http://a.test/x/y", "/login?next=http://evil.test/"), "http://a.test/login?next=http://evil.test/");
        assert_eq!(resolve("http://a.test/x/y", "login?next=http://evil.test/"), "http://a.test/x/login?next=http://evil.test/");
        assert_eq!(resolve("http://a.test/", "HTTPS://b.test/"), "https://b.test/");
        assert_eq!(resolve("http://a.test/", "file:///etc/passwd"), "file:///etc/passwd");
        assert!(secret("Cookie: a=1") && secret("authorization: Basic x") && secret("COOKIE;") && !secret("X-Cookie: 1"));
    }

    #[test]
    fn a_redirect_out_of_scope_is_not_requested() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = hits.clone();
        std::thread::spawn(move || {
            for mut c in server.incoming().flatten() {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let mut buf = [0u8; 2048];
                let _ = c.read(&mut buf);
                let _ = c.write_all(b"HTTP/1.1 302 Found\r\nLocation: http://169.254.169.254/latest\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        });
        let request = HttpRequest { method: "GET".into(), url: format!("http://127.0.0.1:{port}/"), follow: true, ..Default::default() };
        let seen = std::cell::RefCell::new(vec![]);
        let first = request.url.clone();
        let err = request
            .send(&|u| {
                seen.borrow_mut().push(u.to_string());
                if u == first { Ok(None) } else { Err("out of scope".into()) }
            })
            .unwrap_err()
            .to_string();
        assert!(err.contains("169.254.169.254") && err.contains("not followed"), "{err}");
        assert_eq!(*seen.borrow(), [first.as_str(), "http://169.254.169.254/latest"]);
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1, "only the first address was requested");
        // Without `follow`, the redirect is simply the answer.
        let plain = HttpRequest { follow: false, ..request };
        assert!(plain.send(&|_| Err("no".into())).is_err(), "the first address is checked too");
        assert_eq!(plain.send(&|_| Ok(None)).unwrap().0["statusCode"], 302);
    }

    #[test]
    fn credentials_do_not_follow_a_redirect_to_another_host() {
        use std::io::{Read, Write};
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let other_port = other.local_addr().unwrap().port();
        let first = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let first_port = first.local_addr().unwrap().port();
        for (server, answer) in [(first, format!("http://127.0.0.1:{other_port}/end")), (other, String::new())] {
            let seen = seen.clone();
            std::thread::spawn(move || {
                for mut c in server.incoming().flatten() {
                    let mut buf = [0u8; 4096];
                    let n = c.read(&mut buf).unwrap_or(0);
                    let request = String::from_utf8_lossy(&buf[..n]).to_string();
                    let path = request.split_whitespace().nth(1).unwrap_or("").to_string();
                    seen.lock().unwrap().push(request);
                    let reply = match (answer.is_empty(), path.as_str()) {
                        (true, _) => "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_string(),
                        (false, "/") => "HTTP/1.1 302 Found\r\nLocation: /same?next=http://elsewhere.test/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
                        (false, _) => format!("HTTP/1.1 302 Found\r\nLocation: {answer}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                    };
                    let _ = c.write_all(reply.as_bytes());
                }
            });
        }
        let request = HttpRequest { method: "GET".into(), url: format!("http://127.0.0.1:{first_port}/"), follow: true,
            headers: "Cookie: session=s3cret\nAuthorization: Bearer t0ken\nX-Kept: yes".into(), ..Default::default() };
        let (page, _) = request.send(&|_| Ok(None)).unwrap();
        assert_eq!(page["statusCode"], 200);
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 3, "{seen:?}");
        // The same host keeps them, and the path's `http://` did not count as a new address.
        assert!(seen[1].starts_with("GET /same?next=") && seen[1].contains("s3cret") && seen[1].contains("t0ken"), "{}", seen[1]);
        assert!(seen[2].starts_with("GET /end"), "{}", seen[2]);
        assert!(!seen[2].contains("s3cret") && !seen[2].contains("t0ken") && seen[2].contains("X-Kept: yes"), "{}", seen[2]);
    }

    #[test]
    fn curl_connects_to_the_pinned_address() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut c in server.incoming().flatten() {
                let mut buf = [0u8; 2048];
                let n = c.read(&mut buf).unwrap_or(0);
                let host = String::from_utf8_lossy(&buf[..n]).lines().find(|l| l.starts_with("Host:")).unwrap_or("").to_string();
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{host}", host.len());
            }
        });
        // No DNS answers for `pinned.test`: only the pin gets curl there, with the name kept in Host.
        let pin = Pin { host: "pinned.test".into(), port, addr: "127.0.0.1".parse().unwrap() };
        let request = HttpRequest { method: "GET".into(), url: format!("http://pinned.test:{port}/"), ..Default::default() };
        let (page, _) = request.send(&|_| Ok(Some(pin.clone()))).unwrap();
        assert_eq!(page["statusCode"], 200);
        assert!(page["rawSnippet"].as_str().unwrap().contains("pinned.test"), "{page}");
        let (page, _) = fetch(&format!("http://pinned.test:{port}/"), Some(&pin)).unwrap();
        assert_eq!(page["statusCode"], 200);
    }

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
        assert!(fetch("file:///etc/passwd", None).is_err());
        let r = HttpRequest::from_raw("POST /a?x=1 HTTP/1.1\r\nHost: h.test:81\r\nContent-Length: 9\r\nCookie: s=1\r\n\r\nu=a&p=b", false).unwrap();
        assert_eq!((r.method.as_str(), r.url.as_str(), r.headers.as_str(), r.body.as_str()),
            ("POST", "http://h.test:81/a?x=1", "Cookie: s=1", "u=a&p=b"));
        assert!(r.as_curl().contains("--data-raw 'u=a&p=b'"));
        let bad = HttpRequest { method: "GET".into(), url: "http://x/".into(), headers: "@/etc/passwd".into(), ..Default::default() };
        assert!(bad.send(&|_| Ok(None)).is_err());
    }
}
