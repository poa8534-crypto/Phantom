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
    they can never unlock it, set or change the passphrase or the idle time. A paired machine's own actions
    (`ask`, `decide`, `verify_target`, `create_challenge`, `stop`, `cancel_reply`, and their output while it
    streams) do reset the idle
    timer, at the owner's request (3 December 2026), so working from it does not lock this computer. Reading
    and polling do not. This computer can therefore stay unlocked while nobody sits at it.
  - The window unmounts the whole app while locked (`ui/src/auth/AuthGate.tsx`), so no challenge data stays
    on screen.
- Idle auto-lock after 15 minutes by default (1 to 240, in the title bar's lock menu, kept in `auth.state`).
  Real input in the window (keys, pointer, wheel; reported at most every 15 s) counts as activity, and so do a
  paired machine's own actions (above); background polling does not. Wall-clock time is used, so a suspended computer is locked when it wakes. "Lock now":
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
  from `/proc/net/tcp{,6}` and `/proc/<pid>/fd`. A child listening on a non-loopback address raises an
  alert only (see the guard below): it is never stopped and never locks the app, because catching a reverse
  shell (`nc -lvnp 4444`) from Phantom is normal work. Phantom's own remote-access listener (Tailscale
  address, port 8420, only while sharing is on) is expected.
- **Host firewall** (`scripts/host-firewall.sh`). An nftables default-deny-inbound ruleset in its own
  table `inet phantom_guard` (allows loopback, established/related, the ICMP/ICMPv6 and DHCP replies
  networking needs, Tailscale's WireGuard port and port 8420 on `tailscale0` for remote sharing).
  Forwarded traffic is untouched, but traffic from a VM or container **to this host** is inbound and dropped
  (libvirt/VMware DHCP and DNS on `virbr0`/`vmnet*`, a container calling a host port); none of those
  interfaces exist here today. Phantom never runs it with sudo; the owner does, once:

  ```
  sudo ~/ctfdeck/scripts/host-firewall.sh --install
  ```

  `--install` checks the ruleset (`nft -c`), writes a root-owned copy to `/etc/phantom/host-firewall.nft`
  and a unit `phantom-host-firewall.service` (enabled, started now). At boot the unit loads only that file,
  before the network comes up, and when stopped it deletes only its own table; nothing under the home
  folder runs as root, and other tables (Docker, Tailscale) are never flushed. Debian's own
  `nftables.service` is not used because its config and its stop action flush the whole ruleset.
  `--uninstall` stops and disables the unit, removes both files and the table. `--apply` / `--remove` load
  or unload it until the next reboot only. Without arguments it prints the ruleset; `--print-unit` prints
  the unit.

  Options are kept from the `--install` that set them; run `--install` again to change them:
  - `VPN_TCP="4444 8000"`: these TCP ports open on VPN interfaces (`tun*`) only: the ports you listen on
    for a lab (shell catchers, payload or SMB/HTTP servers). **Reverse shells need this**: with the
    firewall on, a callback to `nc -lvnp 4444` over the lab VPN is dropped otherwise.
    `sudo VPN_TCP="4444 9001" ~/ctfdeck/scripts/host-firewall.sh --install`
  - `EXTRA_TCP="22 8000"`: ports open on every interface (also the local network).
  - `ALLOW_TAILNET=1`: everything over Tailscale.

  The Status window shows "Host firewall: active (persistent)" when the unit is enabled
  (`systemctl is-enabled`) and the ruleset is loaded (the unit is active or its marker
  `/run/phantom_guard.loaded` exists); "active" when it was only loaded with `--apply`, or firewalld runs,
  ufw runs with `ENABLED=yes`, or the nftables service loads a config whose input chain drops by default;
  else "unknown" (rules cannot be listed without root, so it never claims "off"). Changing the script
  changes `scripts/`, so the guard raises "Helper scripts changed" (and locks) after an update.

### 3. Guard (intrusion detection)

Checks: failed unlocks, tamper (SHA-256 of tool definition files and `scripts/`, recorded at first run;
config and data folders must be 0700 and owned by the owner), unexpected listeners, ARTEX's web UI
answering without authentication.

Phantom responds **deterministically only**, in two tiers:

- **Intrusion** (tamper of tool definitions or `scripts/`, failed unlocks, ARTEX answering without a login):
  lock the app, stop its own child processes, stop ARTEX if Phantom started it, a critical desktop
  notification (`notify-send`), and a security-log entry. The shield turns red and the panel opens.
- **Notice** (an exposed listener, loose folder permissions): a security-log entry and a normal desktop
  notification only; nothing is locked or stopped. The shield turns amber.

Every alert offers **Investigate with ARTEX**.

Built in `crates/service/src/guard/` (scan every 60 s, first one 5 s after start; `guard_*` commands) and
`ui/src/components/SecurityGuard.tsx` (shield in the bottom-left corner, panel of alerts).

- Tamper: SHA-256 of every file in `~/.config/ctfdeck/tools/` and below `scripts/`, recorded at first run in
  `<data>/guard/baseline.json` (0600). A change raises one alert per group; **These changes are mine**
  records the current files as the new reference (only on the computer itself, not from a paired machine).
  Updating Phantom changes `scripts/`, so expect this alert, and the lock, after an update.
- Folder permissions (config, tools, data folders not 0700 or not owned by you) are a **notice**: logged and
  notified, but no lock and nothing stopped, because it is a weak setting rather than an attack. **Set
  folders to 0700** fixes it.
- Exposed listener: a **notice**. The alert names the process id and port; the process keeps running (a
  reverse-shell catcher is the usual reason). Ports you never want to hear about go in
  `<data>/guard/settings.json` (`~/.local/share/ctfdeck/guard/settings.json`): `{"allow_ports": [4444]}`;
  a listener on such a port raises nothing at all. Still listening at the next scan: not raised again.
- Failed unlocks: an alert at 5 wrong passphrases in a row and every 5 after that (the app lock calls
  `guard::failed_unlock(n)`).
- The same condition is raised once, not on every scan; if it goes away and comes back it is raised again.
- Alerts carry typed facts (`Fact`: counts, ports, PIDs, hashes, modes, HTTP status) and, for the screen
  only, display lines (file names). Only the rule name and the facts can reach a brief for ARTEX.
- A same-user attacker can rewrite the baseline and the log: this detects mistakes and careless attacks,
  not someone already running as you.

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

Built in `crates/service/src/guard/artex.rs` and `ui/src/components/ArtexDefender.tsx`:

- **Investigate with ARTEX** (on each alert) and **Self-test with ARTEX** (in the security panel) open a
  dialog with the warning and the brief. Nothing starts when it opens. Then, each a separate click:
  **Start ARTEX and open its page** (`scripts/artex.sh` in its own process group; console output, including
  the first-run setup token, in `<data>/artex-launch.log`, 0600), **Copy brief**, **Stop ARTEX** (SIGTERM to
  the group so the script stops its database, SIGKILL after 10 s; only an ARTEX that Phantom started).
- ARTEX can take a task programmatically (`POST /api/tasks` with a JWT), but only after a login with the
  owner's ARTEX password, which Phantom does not have. So: paste the brief into ARTEX's page, or type the
  password in the dialog and click **Send as an ARTEX task**. The password is used for that one login and
  the token for that one request; neither is stored. The task carries ARTEX allow rules for `127.0.0.1` and
  `localhost` (ARTEX's asset gate then refuses other assets; this is ARTEX's own control, not a sandbox).
- The brief has a fixed scope and rules text (this machine only, read-only, never the source address),
  the rule name, the alert time, the typed facts, and fixed questions per rule. The `Fact` type has no text
  variant, so file names, display lines and anything typed cannot reach it (tested).
- All `artex_*` commands that start, stop or send, and all guard commands that change something (dismiss
  included), are refused from paired machines; the voice cannot click
  (R9).

### 5. ARTEX's own web UI (findings)

See "ARTEX web UI" below; it is the largest real exposure found.

## ARTEX web UI

Read from `third_party/artex-global` (commit 06b36d7) only; ARTEX was not started.

- **Auth exists.** Everything under `/api/` goes through `cors(s.requireAuth(mux))` (`server/server.go:1048`).
  `requireAuth` (`server/auth.go:457-475`) wants a JWT and exempts only `/api/auth/*` and `/api/health`
  (`auth.go:460`). The token is read from `Authorization: Bearer`, the cookie `artex_token` or `?token=`
  (`extractToken`, `auth.go:445-453`). One admin password, bcrypt (`authLogin`, `auth.go:658-700`, user name
  `ARTEX`); first setup needs a setup token printed on its console (`auth.go:272-293`); failed logins are rate
  limited per client address (`auth.go:311`, `:664`). CORS is an allowlist, default `localhost:5173` and
  `127.0.0.1:5173`, overridable with `ARTEX_CORS_ORIGINS` (`server.go:4028-4046`). The web page itself
  (`/`) is public; only the API is protected (`server.go:1045-1051`).
- **CSRF (high).** The UI also stores the JWT in the cookie `artex_token`, `SameSite=Lax`, for 7 days
  (`web/src/lib/auth.ts:2`, `:23`). Cookies are not separated by port, so every page served from
  `127.0.0.1:<any port>` is "same site" and the browser sends the cookie with its POSTs. `extractToken`
  accepts the cookie for every method, `corsWith` lets non-preflighted requests through
  (`server.go:4055-4071`), and `createTask` decodes the body as JSON without checking `Content-Type`
  (`server.go:1572-1576`) and launches the task (`server.go:1643`). So a page from any local web server (a
  CTF challenge container on `0.0.0.0:8080`, another user's server, anything) can submit a `text/plain`
  form that starts an autonomous agent with the attacker's goal while the owner is logged in to ARTEX.
- **No Host check (medium).** Nothing compares the `Host` header. A DNS-rebinding page reaches ARTEX as
  same-origin but without the cookie (different host name); it can read the public page, call
  `/api/auth/status` and burn the login rate limiter, which every local caller shares because all come
  from 127.0.0.1 (`clientKey`, `auth.go:399-405`).
- **Self-update from its web page**: code nobody here reviewed.

What Phantom changes in the launch (`scripts/artex.sh`): `ARTEX_CORS_ORIGINS` is ARTEX's own origin only,
and `ARTEX_ALLOWED_HOSTS` is set for the patch below (ignored by an unpatched ARTEX). The guard reads
`/proc/net/tcp` for a listener on 8787 and, if there is one, sends `GET /api/tasks` without a token; any
answer but 401 is an alert.

What the launch **cannot** fix: the CSRF and the Host check are in ARTEX's code. Options for the owner:

1. Apply `docs/security/artex-csrf-host.patch` (`cd third_party/artex-global && git apply
   ../../docs/security/artex-csrf-host.patch`, then rebuild with its `build.sh`). The cookie then counts only
   for `GET`/`HEAD`; with `ARTEX_ALLOWED_HOSTS` set, other `Host` values get 421 and state-changing requests
   that a browser marks as cross-origin or cross-site (`Origin`, `Sec-Fetch-Site`) get 403. It includes Go
   tests (`server/hostguard_test.go`). Checked here in a scratch copy of 06b36d7 with
   `~/.local/opt/go` (go 1.27.4, offline): the new tests and the whole `server` package pass. The web UI
   sends `Authorization: Bearer` with every non-GET request (`web/src/lib/api.ts:129-135`, `:464`, `:914`,
   `:1174`, `:1272`), so it does not need the cookie for writes. An ARTEX self-update from its page replaces
   the patched binary: apply the patch again after updating.
2. Do not log in to ARTEX in the browser you use for challenges; log out (clears the cookie) when done.
3. Run ARTEX only in a VM, as its own documentation recommends.

Local processes running as the owner are not stopped by any of this: they can read ARTEX's JWT signing key
(`jwt.key`, `auth.go:25`, 0600 but the owner's) and mint tokens.

## Owner decisions

- Encryption at rest: not added (see above).
- Host firewall: run `sudo ~/ctfdeck/scripts/host-firewall.sh --install` yourself (kept across reboots;
  `--uninstall` undoes it); add `VPN_TCP="4444"` for reverse shells. Phantom never uses sudo.
- ARTEX: choose among the options above.
