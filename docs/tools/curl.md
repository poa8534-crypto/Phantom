# curl

**What it does:** Sends HTTP and HTTPS requests and shows the raw response.

**Use it when:** you need to see exactly what a web server returns: headers, redirects, cookies, API responses, a login form.

**Skip it when:** you need to discover many paths (`ffuf`) or test for injection at scale (`sqlmap`).

**Commands:**
- `curl -sS -i URL` (headers and body)
- `curl -sS -I URL` (headers only)
- `curl -sS -L URL` (follow redirects)
- `curl -sS -X POST -d 'user=a&pass=b' URL`
- `curl -sS -H 'Cookie: session=VALUE' URL`
- `curl -sS --max-time 15 URL` (do not hang)

**Reading the output:** Check the status line, `Set-Cookie`, `Location`, `Server` and any custom `X-` header. HTML comments and linked scripts in the body often reveal paths and parameters.

**Pitfalls:** Use `-sS` to hide the progress bar but still show errors. Always set `--max-time`. Self-signed certificates need `-k`, but say why. Quote URLs containing `&` so the shell does not split them (the app runs commands without a shell, so quote for the program, not the shell).

**Next:** Hidden paths: `ffuf`. Parameter that may be injectable: `sqlmap`. A token or cookie: decode it and look at its structure.
