# nmap

**What it does:** Scans hosts for open ports and identifies the services behind them.

**Use it when:** you have a target IP or host that is IN SCOPE and need to know what is running on it.

**Skip it when:** the target is not in scope, or you already know the single port you need (use `curl` or `nc`).

**Commands:**
- `nmap -sV -p- HOST` (all ports, with service versions)
- `nmap -sV -sC -p 22,80,443 HOST` (chosen ports, default scripts)
- `nmap -sV --top-ports 100 HOST` (fast first pass)
- `nmap -sn 10.10.10.0/24` (which hosts are up)

**Reading the output:** `open` ports with a version (`OpenSSH 8.9`, `Apache 2.4.52`) tell you what to look up next. `filtered` means a firewall dropped it. A web port means try `curl` and `ffuf`.

**Pitfalls:** Only scan what you are authorised to scan. `-p-` over a slow network can take a long time; start with `--top-ports`. Scanning a whole subnet is a bigger step than scanning one host: confirm scope first. Do not add `-T5` or aggressive scripts unless asked.

**Next:** HTTP found: `curl -sS -i`, then `ffuf`. Odd service: look up its version. SSH or FTP with credentials from elsewhere: use them by hand.
