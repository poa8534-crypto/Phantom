# CTFDeck: from tool collection to investigation workstation

Written 2026-12-01. Nothing in this plan is built unless marked "exists".

## Goal

CTFDeck is **challenge-aware, not tool-aware**: it knows what is being investigated, what has been
found, what failed, and what experiment should come next.

```
create > understand > inspect > hypothesise > plan > approve > run > analyse > update > next > verify flag > writeup
```

## Rules that hold in every phase

1. A hypothesis is **unverified** until evidence supports or rejects it. Only evidence changes that.
2. Every finding links to where it came from: file, command output, request or screenshot.
3. The AI cannot invent evidence: a finding it cites must exist, and a quoted string must appear in it.
4. Nothing runs outside the chosen execution mode, and every run is logged.
5. Every target is in the challenge's scope list. Anything else is refused.
6. Challenge data is untrusted: it can try to steer the model.

## Phase 1: investigation engine (P0)

Data
- [ ] Observations (facts with a source), hypotheses (unverified / supported / rejected), experiments
      (planned / approved / ran / failed), open questions, next actions, timeline.
- [ ] Evidence links between all of them.
- [ ] Failed and rejected attempts are kept and shown to the model, so they are not repeated.

Model
- [ ] The model answers in a checked structure (observations, hypothesis changes, next experiment with
      purpose and expected result), not free text. Invalid answers are rejected and retried once.
- [ ] After every run the state updates: facts by our own parsers first, interpretation by the model.
- [ ] Context is built from the state, not from the last few messages.
- [ ] First look at a new challenge: file types, metadata, protections, target headers.
- [ ] Works with a local model too; measure how reliably Qwen follows the structure.

Screen
- [ ] Investigation board: hypotheses, evidence, timeline, "unknown", recommended next step.
- [ ] Approve / Reject / "I did this myself" on each experiment.
- [ ] The student can add, edit and overrule anything.

Done when: for a sample ELF, the board shows hypotheses, one rejected by evidence, and a next step
that does not repeat a failed one.

## Phase 2: interactive terminal (P0)

- [ ] Real PTY: `nc`, `gdb`, `ssh`, `python`, pipes, redirects, job control, Ctrl+C, resizing.
- [ ] Several tabs per challenge, each starting in its working folder.
- [ ] Sessions survive switching challenges; optional tmux for surviving a restart.
- [ ] Output can be saved as evidence ("add selection" and whole-session log).
- [ ] The model may suggest input for a session; it is typed only after approval.
- [ ] Works through remote access.

Done when: a gdb session and an `nc` session run side by side and a finding is saved from one.

## Phase 3: web request lab (P1)

- [ ] Request editor: method, URL, headers, cookies, body; redirects and TLS checking as options.
- [ ] Response viewer with headers; history; repeat; compare two responses.
- [ ] Paste a raw request from Burp, and copy one back or as curl. Burp itself opens from the app.
- [ ] Requests and responses become evidence. Scope list enforced.

## Phase 4: categories, tool manager, environments (P1)

Categories
- [ ] web, pwn, reverse, crypto, forensics, network, osint, stego, misc.
- [ ] "auth" becomes a tag (the Mini-CTF lists it as a category, so it stays filterable).
- [ ] Old challenges marked "binary" are moved to pwn or reverse.

Tool manager
- [ ] Per category: what is installed, what is missing, why it helps, the install command (you run it).
- [ ] Version checks.
- [ ] A short usage guide per tool that the model reads when it picks that tool.

Environments
- [ ] Per challenge: own folder (exists), own Python environment, reset button.
- [ ] Isolation for untrusted programs (no network, no home folder) with bubblewrap; Docker or Podman
      only if a challenge needs a different system.
- [ ] Clear label on every run: isolated or not.

## Phase 5: execution modes and ARTEX (P1)

| Mode | Behaviour |
|---|---|
| Assisted (exists) | every action approved |
| Guided | multi-step plan; approve each step or a listed batch of read-only steps |
| Autonomous lab | only pre-authorised operations, only inside an isolated environment |

- [ ] Kill switch that stops everything, a full log, and a time and step limit.
- [x] ARTEX marked as an external autonomous engine: separate warning, scope, log and stop button.
      CTFDeck's approvals do **not** cover what ARTEX does inside itself, and the screen says so.
      (Defender use only so far: security panel, `docs/SECURITY.md` section 4.)

## Phase 6: finishing a challenge

- [ ] Your own flag format per competition (detection today needs `ctf`, `flag` or `pz`).
- [ ] Flag states: candidate, verified, submitted, rejected.
- [ ] Writeup generated from the timeline and evidence, editable, exported as Markdown.
- [ ] Multi-line scripts: shown in full, approved, run, saved with the writeup.
- [ ] Full output viewer and search across runs.
- [ ] Decoder: base32/58/85, Caesar search, multi-byte XOR, chained steps.

## Phase 7: platform and team (P2)

- [ ] CTFd import (descriptions, files, points, hints), solved status, flag submission on your click.
      Only if the competition platform is CTFd and allows it. You enter the token yourself.
- [ ] Evidence graph view (file > type > function > string > flag).
- [ ] Teammates (teams are 2 or 3): export and import a challenge, or a shared host with names on
      each action. Remote access today (exists) is for your own devices.
- [ ] Backup and restore of the database.

## Later rounds (backdoor design and detection, attack-defence)

- [ ] Code comparison view, search and static analysis, fuzzing and differential tests.
- [ ] Attack-defence: service checks, per-round runs against the organisers' targets, submission log.

## Screen layout

Challenges | Investigation board | Terminal and tools | AI copilot | Evidence and results

## Not planned until proven necessary

SageMath (very large), Burp automation beyond copy and paste, tmux as a requirement.

## What exists today

Challenges with notes, history and flags; Claude, Qwen and Inkling; approval for each suggested
command; typed commands with live output; per-challenge folder; file facts and entropy; simple page
fetch; decoder; screen capture; tool bench; REA with Ghidra; ARTEX launcher; remote access.

## Dates

| Date | Event |
|---|---|
| 5 December | Mini-CTF, 24 hours |
| January to February | 6-week backdoor hackathon, if shortlisted |
| 12 and 13 March | onsite attack-defence final, if shortlisted |

The full plan does not fit before 5 December. Proposed cut:

| By | Build |
|---|---|
| 2 December | Phase 2 terminal; flag format |
| 3 December | Phase 1, first version (state, board, structured next step) |
| 4 December | no new features: practise, fix, install on the laptop |
| after | everything else, in order |

## Open decision

Scope: CTF and lab work only (recommended), or also general authorised penetration testing. The second
needs engagement scopes and written authorisation records, stricter logging, and report formats, and
changes what the autonomous mode may ever do.
