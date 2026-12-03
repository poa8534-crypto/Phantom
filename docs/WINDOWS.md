# Phantom and Phantom Voice on Windows

Written 3 December 2026, on the Kali PC. **Nothing here has been built or run on Windows.** Both programs are
Linux programs today. This file says what is on GitHub, what has to change, and how to start on the Windows PC.

## What the owner wants

"Like Codex or Claude Code: just typing is supposed to happen." You type (or speak), and it does the work.
The approval cards stay: models get no tools of their own, and every command or desktop action needs a yes.

**Decide first: where does the work happen?**

| Choice | What it is | Size | Note |
|---|---|---|---|
| A. Type on Windows, work on Kali | `harness/`, the thin window, over Tailscale | Small | The Kali PC must be on, Phantom open and sharing. No voice yet. |
| B. Phantom inside WSL2 Kali on the Windows PC | The Linux app, shown through WSLg | Medium, untried | Keeps the Kali tools and the sandbox. The voice code needs PipeWire (`pw-record`); WSLg offers PulseAudio, so the microphone and speaker need new code. A wake word and an orb over Windows apps are doubtful. |
| C. A native Windows app | Port the engine | Large | Most Kali tools and the `bwrap` sandbox do not exist on Windows. |

For CTF work, B or A keep the Kali tools. C suits the assistant and voice parts more than the tool bench.

## What is on GitHub

- **Phantom:** `github.com/poa8534-crypto/Phantom`, branch `main` (private). Includes `harness/` and `voice/`.
- **Phantom Voice:** `github.com/poa8534-crypto/Phantom-voice`. Its two branches have **diverged**:
  - `main` has the newest "solve the challenges" and benchmark-report commits.
  - `fix-orb-idle-cpu` has newer orb fixes (idle CPU, Esc closes it, wake threshold).
  - Merging them conflicts in `README.md`, `phantom_voice/tasks.py` and `tests/test_tasks.py`. Not resolved.
- **Not on GitHub:** work being edited on the Kali PC on 3 December (screen seeing and window highlighting in
  Phantom Voice, fine-tuning scripts in Phantom, a few files in the `pv-voice` worktree). Commit those on Kali
  when finished, then pull on Windows.

Both repositories have no file names or links that Windows cannot check out.

## Set up the Windows PC

1. Git for Windows.
2. Rust with the MSVC toolchain (rustup), and "Desktop development with C++" from Visual Studio Build Tools.
3. Node.js 20.19+ or 22.12+ (what Vite asks for; Kali uses 24.23). Python for voice: Kali uses 3.14; no lower
   version has been checked. Rust on Kali is 1.100. WebView2 is already part of Windows 11.
4. Claude Code, signed in. Tailscale, in the same tailnet as the Kali PC (for choice A).

```powershell
git clone https://github.com/poa8534-crypto/Phantom.git
git clone https://github.com/poa8534-crypto/Phantom-voice.git
```

The repositories are private: sign in to GitHub when Git asks.

- The voice clone gets `main`, which **lacks the four orb fixes** on `fix-orb-idle-cpu`. Choose which you want
  (`git switch fix-orb-idle-cpu` for the fixes, without the two newer `main` commits).
- **For choice B, clone inside WSL's own home folder** (not under `/mnt/c`), or run
  `git config --global core.autocrlf false` before cloning. There is no `.gitattributes`, so Git for Windows
  would give the shell scripts Windows line endings and they would fail.

## Decided: choice A (3 December)

The owner types on Windows and the work happens on the Kali PC. `harness/` has been prepared for that (see
`harness/README.md`, "Windows") but has **not been compiled or run on Windows**. Next: build it there, pair it,
then consider voice (speech on Windows, work on Kali).

## What is tied to Linux

### `harness/` (choice A): the shortest path

- `harness/src/main.rs`: the pairing-code file uses Unix permissions (`std::os::unix`, mode 0600). Replace with a
  Windows way to keep it private (a per-user folder, or the Credential Manager).
- `crates/desktopctl` (control of this computer): Unix permissions, `/proc` for finding Phantom's own processes,
  `/usr/bin/convert` for pictures. Its block list needs Windows names: `powershell`, `pwsh`, `cmd`,
  `windowsterminal`, `conhost`, the Start menu and Run box (`explorer`), and Windows-key shortcuts.
  Get the chat working first; leave control out until the list is done and tested.
- Build: `cd harness; npx @tauri-apps/cli@2.13.0 build --bundles nsis`.

### The full app (choice C)

- `crates/core` does not compile on Windows: `std::os::unix`, `libc`, process groups and PTYs (`process.rs`,
  `pty.rs`), `/proc` (`cache.rs`, `listeners.rs`), `HOME` (`deck.rs`).
- **Sandbox:** isolated runs use `bwrap` (`sandbox.rs`, `deck.rs`). Windows has none. Refuse isolated and
  autonomous runs there; **never run them unisolated instead**.
- The command `timeout` (`llm.rs`, `screen.rs`, `remote.rs`) is a different program on Windows.
- `crates/service`: `auth.rs`, `guard/`, `remote.rs` use Unix file permissions.
- `desktop/src/browser.rs` and `edges.rs` use GTK and WebKitGTK; Windows uses WebView2.
- `ui/` is ordinary React and should need little.
- The command checks (`assistant.rs`, `danger.rs`, `scope.rs`, `verify.rs`) know Linux command names. PowerShell
  and `cmd` need their own rules before anything runs through them.

### Voice (`voice/worker.py` and Phantom Voice)

- The speech models (faster-whisper, Piper, Kokoro, openWakeWord) are Python packages expected to work on Windows.
- Microphone and speaker use PipeWire's `pw-record`, `pw-play`, `pw-dump`, `wpctl`: replace with a Windows audio
  library (for example `sounddevice`), including headset choice, echo cancelling and mute. While muted nothing may
  open the microphone (`Listener.muted` in `voice/worker.py`).
- Phantom Voice also uses `wmctrl`, `xdotool`, `playerctl`, `loginctl` and `.desktop` files (`desktop.py`), GTK for
  the orb window (`orb_window.py`), and Linux process signals (`computer.py`, `brain.py`).
- It starts at login through `~/.config/autostart`; Windows uses the Startup folder or Task Scheduler.

## First message to Claude Code on the Windows PC

Open Claude Code in the `Phantom` folder and paste:

> Read docs/WINDOWS.md, COORDINATION.md and docs/ARCHITECTURE.md. This PC runs Windows. The goal: I type, it
> does the work, like Claude Code. Start with choice A: make `harness/` build and run here, chat and approval
> cards only, no desktop control yet. Keep every approval rule. Test it against my Kali PC over Tailscale and
> tell me plainly what you could not test.

## Rules to carry over

- Every command and desktop action needs approval; typed `confirmed` for guessing, flooding and destructive ones.
- Nothing touches a target that has not been confirmed on the permission card.
- Voice never approves anything.
- The assistant never acts on Phantom itself or on a terminal.
