# Phantom security

What Phantom protects, from whom, and how. Short on purpose; the code is the reference.

## Assets

| Asset | Where |
|---|---|
| Challenge data, notes, flags, conversations, audit trail | `~/.local/share/ctfdeck/deck.sqlite`, `outputs/`, `work/`, `uploads/` |
| The ability to run programs as the owner | approvals in the app, typed commands, terminals, remote access, ARTEX |
| Tool definitions (which program a name runs) | `~/.config/ctfdeck/tools/*.toml` |
| Helper scripts Phantom starts | `~/ctfdeck/scripts/` |
| Credentials of other programs | Claude Code login, the local model API key, ARTEX's admin password and JWT key |

## Attackers

1. **Someone at the unlocked computer** (walks up while the owner is away).
2. **Other local users and processes.** Other OS accounts, and programs running as the owner (a challenge
   binary, a compromised tool).
3. **Malicious challenge files and web content.** A challenge file or page that tries to steer a model
   (prompt injection), a server that answers with redirects to internal addresses, a program that opens a
   listener.
4. **Network attackers reaching local listeners.** Anything listening on a non-loopback address, and web
   pages in the owner's browser reaching `127.0.0.1` (CSRF, DNS rebinding).
5. **Tampered tool definitions or scripts.** Whoever can write `~/.config/ctfdeck/tools/*.toml` or
   `scripts/` decides which program Phantom runs under a familiar name.

## What the app lock does NOT do

The app lock stops attacker 1 from using Phantom's window. **It does not protect the data on disk from
anyone who can use the owner's OS account**: the database is a plain SQLite file. A process running as the
owner can read it, and can read or change Phantom's files. Encryption at rest is deliberately **not**
added: the owner decided that a forgotten passphrase must not mean lost data. Lock the screen of the
computer itself (the OS lock) when leaving it; Phantom's lock is a second layer, not a replacement.

## Design

### 1. App lock (login)

Code: `crates/service/src/auth.rs` (Rust, the enforcement), `ui/src/auth/` (what the window shows).

- A passphrase (8 characters or more) is set on first run. It is stored only as an Argon2id hash (`argon2`
  crate, default parameters, random salt) in `~/.config/ctfdeck/auth.hash`, mode 0600, in a 0700 folder. It
  is never logged, echoed or kept after the check. Every start of the program begins locked.
- Enforced in Rust, in the command dispatcher (`Service::call` asks `Auth::gate` first), not only in the UI:
  while locked every command except the lock's own (`auth_status`, `auth_activity`, `lock`, `unlock`,
  `set_passphrase` on first run only, `change_passphrase` and `set_idle_minutes` while unlocked) is refused
  with an error starting `locked:`. Events of a task still running (replies, tool output) are no longer sent
  once it locks.
  - **Window commands outside the dispatcher** (`desktop/src/main.rs`: remote-access menu, screen capture,
    window list, tool bench) refuse too. The lock is this computer's own: lock commands never go to a paired
    host, and nothing is forwarded to one while this computer is locked.
  - **Voice** (`desktop/src/voice.rs`): while locked only `warm`, `arm`, `rearm`, `disarm`, `stop`,
    `discard`, `stop_speaking` and `quit` reach the worker, so nothing is recorded for a question and nothing
    is spoken. The wake-word wait goes on, but a heard phrase starts nothing: it is not passed to the window,
    the overlay is not shown (`overlay_show` refuses), the worker is put back to waiting, and transcripts are
    dropped. On locking, the window stops speech and hides the overlay.
  - **Paired machines** are refused while this computer is locked, and may only ask `auth_status` or `lock`:
    they can never unlock it, set or change the passphrase or the idle time. Note: remote use does not count
    as activity, so the idle lock also ends a remote session.
  - The window unmounts the whole app while locked (`ui/src/auth/AuthGate.tsx`), so no challenge data stays
    on screen.
- Idle auto-lock after 15 minutes by default (1 to 240, in the title bar's lock menu, kept in `auth.state`).
  Only real input in the window (keys, pointer, wheel; reported at most every 15 s) counts as activity, not
  background polling. Wall-clock time is used, so a suspended computer is locked when it wakes. "Lock now":
  the lock button in the title bar, or Ctrl+Shift+L.
- Failed attempts: after 3 failures each further one waits 2, 4, 8 ... seconds, up to 15 minutes; during the
  wait no passphrase is checked, and attempts are checked one at a time. The counter and the wait are kept in
  `~/.config/ctfdeck/auth.state` (0600), so restarting the app does not reset them. Every lock (with its
  reason), unlock, failure (with the count) and passphrase change is written to the security log
  (`~/.local/share/ctfdeck/security.log`, 0600).
- A damaged or unreadable `auth.hash` keeps the app locked (it never counts as "first run"); only a missing
  file does.
- **For the guard**: `Service::lock_now(reason)` / `Service::is_locked()` (or the same on `Service::auth()`,
  an `Arc<Auth>` that can be kept in another thread), `Auth::failures()` for failed unlocks, and
  `auth::log_event(data_dir, event, detail)` for the security log. Pass only Phantom's own words as a reason.
- **Recovery** (forgotten passphrase): close Phantom, then in a terminal
  `rm ~/.config/ctfdeck/auth.hash ~/.config/ctfdeck/auth.state`. The next start asks for a new passphrase. No
  data is lost, because nothing is encrypted with it. (Anyone who can run that command already has the
  owner's OS account; see "What the app lock does NOT do".)

### 2. Firewall inside the app (no root)

- **Outbound guard** (`crates/core/src/netguard.rs`, used by `scope.rs`). For fetches, requests from the
  request lab, every redirect hop and every tool target:
  - URLs whose host part contains `@`, quotes, a backslash, whitespace or control characters are refused
    before the scope check and before curl sees them (curl and the scope check disagreed about where the
    host ends: `http://in-scope.test'@169.254.169.254/` passed the check and curl went to the metadata
    address).
  - Loopback, `0.0.0.0`, link-local (169.254.0.0/16, fe80::/10), private ranges (10/8, 172.16/12,
    192.168/16, 100.64/10, fc00::/7), cloud metadata names and addresses, `localhost` and `*.localhost` are
    refused unless the scope lists them. Numeric forms that are not canonical dotted quads (`127.1`,
    `2130706433`, `0x7f.0.0.1`) are refused outright.
  - Just before a real request (page fetch, request lab, each hop), the host name is resolved and every
    resolved address is checked the same way; curl is then pinned to the checked address with `--resolve`,
    so a DNS answer cannot change between the check and the request (DNS rebinding). curl runs with `-q`
    so a `~/.curlrc` cannot add `--location` or a proxy. Host names must be plain (letters, digits, `-`,
    `_`, dots, no trailing dot), so curl looks up exactly the pinned name. A proxy set in `http_proxy` and
    friends still resolves names itself; the pin does not reach through it. Tool commands Phantom starts
    have their host names resolved and checked the same way before the tool runs (the tool looks the name
    up again, so this narrows rebinding for tools rather than closing it). A name that resolves to a lab
    address (an `/etc/hosts` entry such as `box.htb` -> 10.10.11.5) needs that address in the scope.
    Checking a model's proposal never looks anything up.
  - Redirects: only a scheme at the start of `Location` makes it absolute; `Cookie` and `Authorization` are
    dropped when a hop goes to another host or port.
- **Offline sandbox** (`crates/core/src/offline.rs`). Tools that need no network (file-analysis tools, or a
  CTF challenge with no target or scope and a command naming no host) run in their own network namespace,
  which reaches nothing, not even this machine's local services. Interpreters, network tools, debuggers and
  `./programs` keep the network, so an exploit script can still reach its remote. Tried in order:
  `unshare --map-current-user --net` (keeps your user id: some tools refuse to run as root), `unshare -rn`,
  `bwrap --unshare-net`; with none working the tool runs as before. The run's command line starts with
  `[offline]`, or with a warning that no offline sandbox works here.
- **Listener audit** (`crates/core/src/listeners.rs`). Sockets of Phantom's own child processes are found
  from `/proc/net/tcp{,6}` and `/proc/<pid>/fd`. A child listening on a non-loopback address is stopped and
  raises an alert. Phantom's own remote-access listener (Tailscale address, port 8420, only while sharing
  is on) is expected.
- **Host firewall** (`scripts/host-firewall.sh`). Prints an nftables default-deny-inbound ruleset in its own
  table `inet phantom_guard` (allows loopback, established/related, the ICMP/ICMPv6 and DHCP replies
  networking needs, Tailscale's WireGuard port and port 8420 on `tailscale0` for remote sharing;
  `ALLOW_TAILNET=1` opens all of Tailscale, `EXTRA_TCP` more ports; forwarding is untouched). It applies
  only when the owner runs it with sudo and `--apply` (`--remove` undoes it). The Status window shows
  "Host firewall: looks active" when the script's marker `/run/phantom_guard.loaded` exists, firewalld
  runs, ufw runs with `ENABLED=yes`, or the nftables service loads a config whose input chain drops by
  default; else "unknown" (rules cannot be listed without root, so it never claims "off").

### 3. Guard (intrusion detection)

Checks: failed unlocks, tamper (SHA-256 of tool definition files and `scripts/`, recorded at first run;
config and data folders must be 0700 and owned by the owner), unexpected listeners, ARTEX's web UI
answering without authentication.

On a detection Phantom responds **deterministically only**: lock the app, stop its own child processes,
stop ARTEX if Phantom started it, a desktop notification (`notify-send`), and a security-log entry. The UI
then shows an alert with **Investigate with ARTEX**.

### 4. ARTEX as defender

ARTEX is a third-party autonomous agent that runs commands by itself, apart from block rules that can be
worked around. **Phantom's approvals do not cover what ARTEX does inside itself.** Rules:

1. Its only target is this machine (`127.0.0.1` and Phantom's own local surface). It never scans, probes
   or "answers" a remote or source address: that would be unauthorised, and source addresses are spoofed
   or belong to innocent machines.
2. It starts only on a click: "Investigate with ARTEX" on an alert, or "Self-test with ARTEX" in settings.
   A detection never starts it, because an attacker can cause detections on purpose.
3. Its brief is written by Phantom from facts Phantom generated itself (counts, times, ports, PIDs, hashes,
   rule names). Nothing an attacker typed or sent (usernames, passphrases, headers, log lines, file names,
   file contents, process names) goes into it: that would be a prompt-injection channel into an agent that
   runs commands.
4. Automatic responses never involve ARTEX.

### 5. ARTEX's own web UI (findings)

See "ARTEX web UI" below; it is the largest real exposure found.

## ARTEX web UI

Read from `third_party/artex-global/server/auth.go` and `server.go` (commit 06b36d7).

- **Auth exists.** `/api/*` needs a JWT (header `Authorization: Bearer`, cookie `artex_token`, or `?token=`);
  only `/api/auth/*` and `/api/health` are open. The single admin password is bcrypt-hashed; first setup
  needs a setup token printed on the console; logins are rate limited (5 free failures per client address,
  then 30 s doubling up to 10 min). CORS is an allowlist (default: `localhost:5173` and `127.0.0.1:5173`).
- **CSRF (high).** The UI also stores the JWT in the cookie `artex_token` with `SameSite=Lax`. Cookies are
  not separated by port, so every page served from `127.0.0.1:<any port>` is "same site" and the browser
  sends that cookie with its POSTs. `requireAuth` accepts the cookie for any method, `cors()` lets
  non-preflighted requests through, and `POST /api/tasks` decodes JSON without checking `Content-Type` and
  **creates and launches** the task. So a page from any local web server (a CTF challenge container on
  `0.0.0.0:8080`, another user's server, anything) can submit a `text/plain` form that starts an
  autonomous agent with the attacker's goal while the owner is logged in to ARTEX (the cookie lives 7
  days).
- **No Host check (medium).** DNS rebinding reaches ARTEX as same-origin, but without the cookie
  (different host name); it can call `/api/auth/status` and burn the login rate limiter, which every local
  caller shares (all come from 127.0.0.1).
- **Self-update from its web page**: code nobody here reviewed.

What Phantom changes in the launch (`scripts/artex.sh`): `ARTEX_CORS_ORIGINS` is set to ARTEX's own origin
only (the default also trusts `:5173`). The guard probes `GET /api/tasks` without a token and alerts if it
does not answer 401.

What the launch **cannot** fix: the CSRF and the Host check are in ARTEX's code. Options for the owner:

1. Apply `docs/security/artex-csrf-host.patch` to `third_party/artex-global` and rebuild ARTEX: the cookie
   is accepted only for `GET`/`HEAD`, unsafe methods also require `Origin`/`Sec-Fetch-Site` to be
   same-origin, and the `Host` header must be `127.0.0.1:<port>` or `localhost:<port>`.
2. Do not log in to ARTEX in the browser you use for challenges; log out (clears the cookie) when done.
3. Run ARTEX only in a VM, as its own documentation recommends.

## Owner decisions

- Encryption at rest: not added (see above).
- Host firewall: run `sudo scripts/host-firewall.sh --apply` yourself if you want it; Phantom never uses
  sudo.
- ARTEX: choose among the options above.
