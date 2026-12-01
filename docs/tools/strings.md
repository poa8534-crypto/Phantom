# strings

**What it does:** Prints runs of printable characters found inside any file.

**Use it when:** you want quick clues from a binary, memory dump or unknown file: flags, URLs, passwords, error messages, function names.

**Skip it when:** the file is plain text (just read it) or the data is compressed or encrypted (strings will show noise).

**Commands:**
- `strings -n 8 FILE` (at least 8 characters; cuts noise)
- `strings -el FILE` (16-bit little-endian, i.e. Windows UTF-16)
- `strings -t x FILE` (show the file offset in hex)

**Reading the output:** Look for flag-shaped text, `http`, `password`, `/bin/sh`, format strings such as `%s`, and library or function names. A pile of random characters usually means compressed data.

**Pitfalls:** Default minimum length is 4, which floods the output with junk; raise it. Wide strings are missed without `-el`. Pipe large output through `grep -i`.

**Next:** Interesting libc calls (`strcmp`, `system`, `gets`): `objdump` or `rea`. A password-like string: try it on the program. Offsets: `xxd -s OFFSET`.
