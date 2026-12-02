# CTFDeck architecture

CTFDeck gathers Kali tools, your own tools and language models behind one Rust program.
The backend and the desktop interface are described below.

```
 crates/app  window (egui), first skeleton     crates/cli  `deck`, whole backend
        \                                       /
         +----------------- crates/core -------+
         | deck       the facade a front end calls
         | registry   Kali menu, manifests, programs on PATH
         | runner     processes off the UI thread, cleaned output, stop
         | store      SQLite: challenges, runs, notes, flags, messages
         | cache      results of unchanged read-only commands
         | memory     bounded buffers; what the model is told
         | flags      flag-shaped strings
         | kits       tools per competition category
         | llm        Claude Code, local llama.cpp servers
         | assistant  system prompt, parsing suggested commands
         | screen     window list and capture
         | process    stops children on exit; opens terminals
         +---------------------------------------
 outside:  Kali tools | rea (Ghidra) | ARTEX | claude | llama-server | scripts/
```

The tool bench uses only `registry` and `runner`. The desktop app uses `deck` through `bridge`.

## Flow of one question

1. `deck::execute` starts a tool without a shell. Output is cleaned and streamed.
2. When it ends, the run, its output file and any flag-shaped strings are saved.
3. `deck::request` builds the prompt: statement, notes, flags, newest output and conversation, within a size budget.
4. `deck::ask` sends it, on a worker thread, to the chosen model.
5. A reply may contain one ```` ```run ```` block. It runs only after you say yes.

## Data

Everything is under `~/.local/share/ctfdeck` (the folder is readable only by you; `CTFDECK_DATA` overrides it).

| Item | Where |
|---|---|
| Database | `deck.sqlite`; schema changes are numbered in `store.rs` |
| Full tool output | `outputs/<run>.log`, at most 20 MB each |
| Last screenshot | `last-capture.jpg` |
| Model server logs | `<model>-server.log` |

## Memory

- **RAM:** each run keeps the first 8 KB and last 24 KB for display and prompts, plus at most 20 MB until it is saved.
- **Video memory:** a local model is loaded for a question and unloaded afterwards. A server you started yourself, or one a front end holds, stays loaded.
- **Processes:** Ctrl+C, closing the window or a normal exit stops the tools and models CTFDeck started. A forced kill (`kill -9`) cannot be caught.
- **Model memory:** models keep nothing between questions. `memory::context` rebuilds what they should know from the database.

## Cache

Only `file`, `strings`, `readelf`, `nm`, `objdump`, `sha256sum` and `md5sum`. The key covers the program,
its arguments, the contents of named files and the folder it runs in. Only a short list of options is
accepted; any other option, abbreviated or grouped, means no caching. Failed runs are not cached.
Entries are limited to 4 MB each and 200 MB in total, oldest use first. `--fresh` skips it.

## Models

| Name | Runs | Notes |
|---|---|---|
| `claude` | Anthropic, through Claude Code | challenge data and screenshots leave the computer |
| `inkling` | `~/inkling`, port 8137 | refusals removed by its publisher; GPU watcher stops it at 95 C |
| `qwen` | `scripts/qwen-server.sh`, port 8138 | Qwen3.8-27B, same llama.cpp and key as Inkling |

Only one local model fits in video memory, so `ask` refuses while the other is loaded.
Inkling's temperature guard stops every `llama-server`, including ones started elsewhere.

## Safety rules

1. No shell: arguments are never re-interpreted.
2. Models get no tools. A suggested command must be plain ASCII, is shown exactly and needs your yes.
   Commands asking for root or a shell syntax are refused and wrappers such as `bash -c` get a warning.
   These are aids, not a sandbox.
3. Tool output and screenshots are marked untrusted in the prompt. This lowers, but does not remove, the risk that a challenge file steers a model: read every command.
4. Screenshots are taken only on request, previewed, and confirmed before sending.
5. The capture helper runs without network access and exposes no mouse or keyboard control.

6. No command or request Phantom starts may name a host you have not confirmed on the target card (`verify.rs`).
   Password guessing, denial of service and destructive commands also need `confirmed` typed (`danger.rs`),
   as do code and shells it cannot check, unless they run isolated.
   Both read words from a list of known cases. The Terminal tab and the tool bench are yours and check neither.

## Third-party code (`third_party/`, not in git)

| Folder | Reviewed commit | Use |
|---|---|---|
| `rea` | 806eb54 | built; launcher `~/.local/bin/rea` |
| `artex-global` | 06b36d7 | built; started by `scripts/artex.sh` |
| `axuse` | c7f2fa4 | only its X11 capture code; PolyForm **Noncommercial** licence |
| `claude-computer-use` | 27834e5 | not used: no Linux support |

Reviews were targeted, not line by line. Review again after any update.

**ARTEX** lets its agents run commands without asking, apart from a list of blocked patterns that can be
worked around. Use it only on targets you may test, preferably in a virtual machine. It can also update
itself from its web page; an update is code nobody here has reviewed.

## Adding a tool

Put a file in `~/.config/ctfdeck/tools/`:

```toml
name = "my-tool"
description = "What it does"
program = "/full/path/to/my-tool"
args = "--help"            # optional, pre-filled
categories = ["reverse"]   # optional
terminal = false           # true for interactive tools
root = false               # true to run with sudo
```

## Desktop app

| Part | What it is |
|---|---|
| `ui/` | the interface (React, from the supplied design); it only talks to Rust |
| `desktop/` | the Tauri window: one command per action |
| `crates/bridge` | turns stored data into what the screens show; file facts, page fetch, decoders |
| `crates/app` | the tool bench, installed as `ctfdeck-bench` |

The design's Node server, Gemini calls and simulated results were not used. A page fetch and
"Quick Triage" run when you press them, without a model; every command a model suggests still needs approval.

Build with `packaging/build.sh`. For another Kali x86_64 machine run `packaging/make-laptop-installer.sh`
(add `--full` for REA, Ghidra, Java, Node.js and ARTEX), copy `dist/ctfdeck-laptop.tar.gz` there,
unpack it and run `install.sh`. Models are not included: sign in to Claude Code on that machine, or copy
`~/inkling`. The bundle includes axuse, whose licence allows noncommercial use only.

## Remote access

`crates/service` holds every action of the app, so the window and a connected laptop run the same code.
On the PC, tick "Let my other machines connect here" in the connection menu; on the laptop pick the PC and
type the code once. The PC listens on its Tailscale address only (port 8420), requires the code, and stays
sharing across restarts until unticked, which also discards the code. The app must be open and the PC awake.

A paired machine can ask questions, approve suggestions and **run typed commands on the PC**. It cannot read
files by path, open the tool bench or capture the PC's screen. Screen capture and the tool bench always act
on the machine you sit at, and so does "Control" (`docs/DESKTOP_CONTROL.md`). Local models run on the PC.

## Speed

The backgrounds redraw about 12 times a second and only while the window is focused, and panels no longer
blur what is behind them. Python module checks are remembered for a minute.

## Working folders

Each challenge's commands run in `work/<id>/` under the data folder; added files are linked there by name.

## Next

1. Embedded terminal for interactive tools.
2. Comparison view for the backdoor rounds.
