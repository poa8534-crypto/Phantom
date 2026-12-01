# hashid

**What it does:** Guesses which hash algorithm produced a given hash string.

**Use it when:** you have a hash (from a database, a file or a config) and need to know its type before cracking it.

**Skip it when:** you already know the algorithm.

**Commands:**
- `hashid HASH`
- `hashid -m HASH` (also show the hashcat mode)
- `hashid -j HASH` (also show the john format name)

**Reading the output:** It lists candidates in order of likelihood. Length helps: 32 hex characters is MD5 or NTLM, 40 is SHA-1, 64 is SHA-256. A prefix such as `$2y$` (bcrypt) or `$6$` (SHA-512 crypt) is decisive.

**Pitfalls:** It guesses from the pattern only: several algorithms share a length, so the answer can be wrong. Salted formats can need the salt supplied separately.

**Next:** Type known: `john --format=FORMAT` or `hashcat -m MODE`. A web challenge may also expect you to look the hash up or find the plaintext in the source.
