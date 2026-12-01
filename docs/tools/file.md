# file

**What it does:** Identifies a file by its content (magic bytes), ignoring its name or extension.

**Use it when:** this is the first look at any unknown file or download, or a file's extension looks wrong.

**Skip it when:** you already know the format and want its contents. `file` only classifies.

**Commands:**
- `file FILE`
- `file -b --mime-type FILE` (short MIME type)
- `file -z FILE` (look inside a compressed file)

**Reading the output:** `ELF 64-bit ... not stripped` means symbols are present, which makes reversing easier. `data` means no known format: it may be encrypted, compressed or custom. `ASCII text` means just read it.

**Pitfalls:** A correct-looking extension proves nothing. Polyglots and appended data can fool it: a PNG may still carry a ZIP at the end.

**Next:** ELF: `checksec`, `strings`, `rea`. Image or audio: `exiftool`, `binwalk`, `zsteg`, `steghide`. Archive or `data`: `binwalk`, `strings`.
