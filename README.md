<div align="center">

<img src="docs/img/phantom.png" width="96" alt="Phantom">

# Phantom

**A local-first CTF and authorised-testing workbench for Linux.**<br>
Challenges, tools, notes, evidence and reports in one desktop app, with an assistant that proposes and, by default, you approve each step.

![Platform](https://img.shields.io/badge/platform-Linux%20(Kali)-268af0?logo=linux&logoColor=white)
![Backend](https://img.shields.io/badge/backend-Rust%20%2B%20Tauri-b7410e?logo=rust&logoColor=white)
![Interface](https://img.shields.io/badge/interface-React%20%2B%20TypeScript-3178c6?logo=react&logoColor=white)
![Voice](https://img.shields.io/badge/voice-on--device-8957e5)
![Approval](https://img.shields.io/badge/default-you%20approve%20each%20step-2ea44f)

![The workspace: chat with an approval card, the plan panel and the right bar](docs/screens/workspace.webp)

</div>

*All pictures here are the real interface running on made-up sample data.*

## Contents

[Screens](#screens) · [What it does](#what-it-does) · [Architecture](#architecture) ·
[One question, step by step](#one-question-step-by-step) · [Models](#models) · [Safety](#safety) ·
[Benchmarks](#benchmarks) · [Install](#install) · [Development](#development)

## Screens

| | |
|---|---|
| ![Home screen with the orb and a challenge list](docs/screens/home.webp) <br>**Home.** Your challenges on the left, the model and toolbench on the right. | ![Agents working while a task card shows progress](docs/screens/voice.webp) <br>**Agents at work.** Each step shows what it is doing, and which one waits for your OK. |
| ![Voice screen while listening](docs/screens/listening.webp) <br>**Listening.** Say "Hey Jarvis" and talk. | ![Voice screen while speaking](docs/screens/speaking.webp) <br>**Speaking.** Subtitles follow the answer. |
| ![Flags tab showing a candidate flag and its source](docs/screens/flags.webp) <br>**Flags.** Where each one came from, and whether it has been checked. | ![Voice settings](docs/screens/settings.webp) <br>**Settings.** Voice, pace, wake phrase, interruption, echo cancelling. |

## What it does

- **Workbench.** Challenges by category, each with its own chat, notes, files, flags, terminal, browser and web
  request lab. Tool output is saved with the run that produced it.
- **Assistant.** Suggests the next command and explains output. By default a suggested command runs only after you approve it.
- **Investigations.** A plan with experiments, agent roles for different categories, findings that must quote their
  source, and three [approval modes](#approval-modes).
- **Reports.** One click makes a PDF with charts from what was recorded. See [docs/REPORT.md](docs/REPORT.md).
- **Voice.** Wake phrase, speech-to-text and speech on your computer; spoken web search with sources on screen.
- **Capture and Control.** Send a picture or the elements of one app to the model, and approve one action at a time.
  See [docs/DESKTOP_CONTROL.md](docs/DESKTOP_CONTROL.md).
- **Remote.** A paired computer can drive it over Tailscale with the thin client in [harness/](harness/README.md).
- **Guard.** An app lock, a scope check on addresses and a small intrusion monitor. See [docs/SECURITY.md](docs/SECURITY.md).

Tools it knows how to help with include `file`, `strings`, `exiftool`, `binwalk`, `checksec`, `objdump`, `radare2`,
`gdb`, `ltrace`, `tshark`, `nmap`, `curl`, `ffuf`, `sqlmap`, `hashid`, `john`, `openssl`, `steghide`, `zsteg`,
`mmls` and `whois`; per-tool notes are in [docs/tools/](docs/tools/).

## Architecture

```mermaid
flowchart TB
    ui["Interface<br/>React + TypeScript"]
    shell["Desktop shell<br/>Tauri"]
    service["Service<br/>one command dispatcher, app lock"]
    core["Core<br/>tools, store, models, checks"]
    ui --> shell --> service --> core
    core --> tools["Kali tools<br/>no shell"]
    core --> db[("SQLite<br/>and output files")]
    core --> models["Models<br/>Claude or local"]
    shell --> voice["Voice worker<br/>Python, on-device"]
    remote["Paired computer"] -. Tailscale .-> service
```

| Folder | What is in it |
|---|---|
| `ui/` | The interface |
| `desktop/` | Tauri shell: window, browser view, voice, screen capture |
| `crates/service` | Every command the interface can call, the lock, remote access, guard |
| `crates/bridge` | Data shapes, investigations, reports |
| `crates/core` | Tool registry and runner, database, models, flags, scope and danger checks, sandbox |
| `crates/desktopctl` | What the assistant may see and do on a desktop |
| `crates/cli`, `crates/app` | `deck` command line, and the first tool-bench window |
| `voice/` | The voice worker |
| `harness/` | Thin client for another computer |

More in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## One question, step by step

```mermaid
sequenceDiagram
    actor You
    participant App
    participant Model
    participant Tool
    You->>App: ask
    App->>App: build prompt from statement, notes, flags, output
    App->>Model: prompt (tool output marked untrusted)
    Model-->>App: answer, at most one suggested command
    App->>You: show the exact command
    You->>App: approve
    App->>Tool: run without a shell
    Tool-->>App: output, saved with the run
    App->>You: result and any flag-shaped strings
```

Models keep nothing between questions. What a model should know is rebuilt from the database each time.

## Models

| Model | Where it runs | Notes |
|---|---|---|
| Claude, through Claude Code | Anthropic | Challenge data and screenshots you attach leave your computer |
| Inkling | Your computer (llama.cpp) | Its publisher removed refusals; a watcher stops it at 95 °C |
| Qwen 3.8 27B | Your computer (llama.cpp) | One local model fits in video memory at a time |
| Whisper `small.en` | Your computer, CPU | Speech-to-text |
| Silero VAD | Your computer, CPU | Detects when you are speaking |
| Kokoro-82M, Piper fallback | Your computer, CPU | The spoken voice |

Engagements and Offline mode stay on the local models.

## Safety

### Approval modes

| Mode | What runs without a click per command |
|---|---|
| **Assisted** (default) | Nothing: you approve each step |
| **Guided** | Several steps are proposed at once; one click can approve them all, or all the read-only ones. Steps judged risky are left for you to confirm one at a time |
| **Autonomous lab** (CTF only) | The agents run on their own, with every command isolated: no network and nothing but the challenge folder |

Desktop actions are never part of a batch or of autonomous mode.

### Checks on a suggested command

```mermaid
flowchart TB
    cmd["Suggested command"] --> host{"names a host you<br/>have not confirmed?"}
    host -- yes --> stop["refused"]
    host -- no --> risky{"guessing, DoS,<br/>destructive or uncheckable?"}
    risky -- yes --> typed["also needs 'confirmed' typed"]
    risky -- no --> ok["waits for approval<br/>(see modes above)"]
    typed --> ok
    ok --> run["run without a shell"]
```

- Models get no tools of their own. Commands are shown exactly, and asking for root or shell syntax is refused.
- Voice never approves a command.
- Isolated runs of code Phantom cannot check are exempt from the typed `confirmed`.
- Tool output, screenshots and web pages are marked untrusted. This lowers, but does not remove, the risk that a
  challenge file steers a model: **read every command**.
- The word checks come from lists of known cases. They are aids, not a sandbox. The Terminal tab and the tool bench
  are yours and are not checked.
- The app lock protects the window, not the files on disk.

Use it only on targets you are allowed to test.

## Benchmarks

### Local models on practice challenges

1 December 2026, autonomous mode, isolated, one PC with a 16 GB graphics card, four challenges.

| | Inkling | Qwen 3.8 27B |
|---|---:|---:|
| Solved | 4 of 4 | 3 of 4 |
| crackme | 15.8 min | not solved (two tries) |
| layers | 17.5 min | 9.7 min |
| xor | 6.5 min | 5.5 min |
| trap | 4.6 min | 10.8 min |
| Highest video memory temperature | 65 °C | 94 °C |
| Wrong flags recorded | 0 | 2 |

**Read this as an indication, not proof:** one run per case (Qwen had two tries on crackme), settings changed during
the day, and one invalid run was left out. The full notes are in
[docs/benchmark-2026-12-01.html](docs/benchmark-2026-12-01.html).

### Other measurements

- A standard PDF report of a few pages takes about 1.5 s, inside a sandbox with no network.
- The first real model-designed report (3 findings) was accepted at the first try in 16 s.
- A second round of local fine-tuning scored 4 of 60, no gain over the first.
- The study of model-designed reports on local models is in [docs/research/](docs/research/README.md).

## Install

Needs Linux with WebKitGTK and GTK 3 development packages, Rust, and Node.js.

```
git clone https://github.com/poa8534-crypto/Phantom.git
cd Phantom
(cd ui && npm install)
packaging/build.sh                 # builds the app and a .deb
packaging/install-launcher.sh      # adds it to your application menu
voice/install.sh                   # optional: the voice, about 1.2 GB
```

Claude needs [Claude Code](https://claude.com/claude-code) signed in. PDF reports need `weasyprint` and `bubblewrap`.
Data is kept in `~/.local/share/ctfdeck` (`CTFDECK_DATA` overrides it).

**Windows:** not supported. [docs/WINDOWS.md](docs/WINDOWS.md) explains the options; the thin client has not been
built or run on Windows.

## Development

```
cargo test --release               # Rust
cd ui && npm run check && npm test # interface: types and tests
```

The demo used for the pictures above is `ui/app-demo.html` (`npm run dev`, then open `/app-demo.html`): the whole
interface with a stand-in backend and invented data.

The voice assistant also exists on its own: [Phantom Voice](https://github.com/poa8534-crypto/Phantom-voice).
