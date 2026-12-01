# Tool guides

One file per tool: what it does, when to use it, exact commands, how to read the output and what to do next.
The one-line summaries for prompts stay in `crates/core/src/kits.rs` (`GUIDES`). These files are the longer
reference. Only the file for the tool being discussed should be added to a prompt, never all of them.

Rules for every guide: only scan or test targets in scope; never run an untrusted program outside the isolated environment; give
tools options that stop them waiting for input; keep each file under about 2 KB.

| Tool | File |
|---|---|
| `binwalk` | [binwalk.md](binwalk.md) |
| `capinfos` | [capinfos.md](capinfos.md) |
| `checksec` | [checksec.md](checksec.md) |
| `curl` | [curl.md](curl.md) |
| `exiftool` | [exiftool.md](exiftool.md) |
| `ffuf` | [ffuf.md](ffuf.md) |
| `file` | [file.md](file.md) |
| `gdb` | [gdb.md](gdb.md) |
| `hashid` | [hashid.md](hashid.md) |
| `john` | [john.md](john.md) |
| `ltrace` | [ltrace.md](ltrace.md) |
| `mmls` | [mmls.md](mmls.md) |
| `nmap` | [nmap.md](nmap.md) |
| `objdump` | [objdump.md](objdump.md) |
| `openssl` | [openssl.md](openssl.md) |
| `r2` | [r2.md](r2.md) |
| `rea` | [rea.md](rea.md) |
| `sqlmap` | [sqlmap.md](sqlmap.md) |
| `steghide` | [steghide.md](steghide.md) |
| `strings` | [strings.md](strings.md) |
| `tshark` | [tshark.md](tshark.md) |
| `whois` | [whois.md](whois.md) |
| `zsteg` | [zsteg.md](zsteg.md) |
