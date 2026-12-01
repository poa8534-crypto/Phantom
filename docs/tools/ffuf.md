# ffuf

**What it does:** A fast web fuzzer: tries many words in a URL, header or body to find hidden paths, files and parameters.

**Use it when:** you have an in-scope web target and want to find unlinked paths, backup files, admin panels or virtual hosts.

**Skip it when:** you have not looked at the site by hand yet (`curl` first), or the target is not in scope.

**Commands:**
- `ffuf -u URL/FUZZ -w WORDLIST` (paths)
- `ffuf -u URL/FUZZ -w WORDLIST -e .php,.txt,.bak` (add extensions)
- `ffuf -u URL/FUZZ -w WORDLIST -mc 200,301,302,403`
- `ffuf -u URL/FUZZ -w WORDLIST -fs 1234` (hide responses of size 1234)
- `ffuf -u URL/FUZZ -w WORDLIST -rate 50` (limit requests per second)

**Reading the output:** Hits are lines with a status and size. If everything returns 200 with the same size, filter that size with `-fs` or the word count with `-fw`. Interesting: `admin`, `backup`, `.git`, `config`, `upload`.

**Pitfalls:** A bad wordlist wastes time; start with a small one (e.g. `/usr/share/wordlists/dirb/common.txt`). Without a rate limit it can overload a fragile target. Wildcard responses make everything look like a hit until you filter.

**Next:** Found path: `curl -sS -i`. Found login: try default credentials by hand. Found parameter: `sqlmap` or manual tests.
