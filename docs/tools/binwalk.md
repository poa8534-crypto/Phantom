# binwalk

**What it does:** Scans a file for signatures of other files and data packed inside it, and can extract them.

**Use it when:** a file is bigger than it should be, or `file` or `exiftool` suggests appended or embedded content (a ZIP inside a PNG, firmware images).

**Skip it when:** the file is a clean single-format file or plain text.

**Commands:**
- `binwalk FILE` (list what is found and where)
- `binwalk -e FILE` (extract into `_FILE.extracted/`)
- `binwalk -E FILE` (entropy: high and flat means encrypted or compressed)

**Reading the output:** Each line is an offset (decimal and hex) and a type. Several different formats at distinct offsets means embedded files. A long block of high entropy is usually compressed or encrypted data.

**Pitfalls:** Signature matches can be false positives, especially for tiny ones. `-e` writes new files to disk: run it in a scratch folder. Nested extraction (`-M`) can create very many files.

**Next:** Extracted files: `file` on each one. An extracted archive that asks for a password: `john`. Raw offset to carve by hand: `dd` with `skip=` and `bs=1`.
