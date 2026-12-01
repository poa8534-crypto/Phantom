# steghide

**What it does:** Hides and extracts data in JPEG and WAV (and BMP, AU) files, usually protected by a passphrase.

**Use it when:** a JPEG or WAV is suspicious and `exiftool` and `binwalk` show nothing, or the challenge hints at a passphrase.

**Skip it when:** the file is a PNG or BMP (use `zsteg`) or you have no idea of a passphrase and no wordlist.

**Commands:**
- `steghide info FILE` (shows whether something is embedded; asks for a passphrase)
- `steghide extract -sf FILE -p PASSWORD`
- `steghide extract -sf FILE -p ''` (empty passphrase)
- `stegseek FILE WORDLIST` (fast passphrase cracking, if installed)

**Reading the output:** `wrote extracted data to ...` means success; check the new file with `file`. `could not extract any data` means wrong passphrase or nothing is hidden.

**Pitfalls:** Always give `-p` so it does not wait for typing. Try an empty passphrase, the challenge name and any words in the description first. Cracking with a huge wordlist is slow; `stegseek` is far faster.

**Next:** Extracted file: `file`, then the matching tool. No result: try `zsteg`, `binwalk`, or look at the image in a viewer.
