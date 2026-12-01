# john

**What it does:** John the Ripper: cracks password hashes offline using wordlists and rules.

**Use it when:** you have a hash or a password-protected file (zip, rar, ssh key) and permission to crack it.

**Skip it when:** the hash is for a system you are not authorised to attack, or the password is long and random (it will not finish).

**Commands:**
- `john --wordlist=WORDLIST HASHFILE`
- `john --format=raw-md5 --wordlist=WORDLIST HASHFILE` (force a format)
- `john --show HASHFILE` (show cracked results)
- `zip2john FILE.zip > hash.txt` then `john hash.txt` (password-protected zip)
- `ssh2john KEY > hash.txt`

**Reading the output:** A cracked line prints `password (user)`. `--show` repeats earlier cracks without re-running. No result after the wordlist means it was not in it.

**Pitfalls:** Use the right format (`hashid -j`). `rockyou.txt` may be compressed (`/usr/share/wordlists/rockyou.txt.gz`). Cracking can run for hours: set a time limit and a wordlist, never open-ended brute force by default. Cracked results are saved in john's pot file, so repeats are instant.

**Next:** Password found: use it where the challenge asked (decrypt, log in). Not found: try a larger wordlist or rules (`--rules`), or reconsider whether cracking is the intended path.
