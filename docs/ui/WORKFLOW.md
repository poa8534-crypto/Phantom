# Phantom workflow (draft for discussion, not agreed)

Agree one step at a time. Nothing is built until its step is marked AGREED.

## Today (checked 2 Dec 2026)
- A URL typed into a new chat is NOT saved as the challenge's target. (Changed by proposal 1, below:
  `http(s)://` and `www.` addresses are now saved and asked about.)
- Nothing starts by itself after adding a target. No notice says what happens next.
- No automatic scan exists. The agent proposes one command; you approve it.
- ARTEX is only used to check this computer, not target websites.
- The report is a text file (writeup.md), shown only in Plan. No PDF, charts or list of outputs.
- Findings have no severity, so there is nothing honest to chart by severity yet.
- Greeting: built 2 Dec (text on the home screen, and spoken after unlock; a switch in the sidebar turns it off).

## Draft steps
| # | Step | State |
|---|---|---|
| 1 | Open: unlock, the orb greets you and asks about your day | AGREED |
| 2 | Give a target: URL recognised, you confirm you may test it | AGREED |
| 3 | Choose the check: quick, standard or deep; the plan is shown before it runs | DISCUSSING |
| 4 | Scan: agents shown at the bottom right with what each is doing, page in the Browser | |
| 5 | Report: written in the background, PDF with charts, listed under Outputs in the right bar | |
| 6 | Summary: the orb says the main points and asks whether to open the report | |
| 7 | Follow up: you pick findings, it proposes steps, you approve, you watch | |

## Step 1: opening the app (AGREED 2 Dec)
- Full greeting once a day, "Welcome back" on later unlocks. Calm, brief, a little warm. No name until given.
- After the greeting the mic listens about 8 seconds with no wake word: the one exception to "nothing is
  recorded before the wake phrase". Only right after unlock with the window in front; a "Listening" sign;
  Esc or a click closes it; silence just closes it. The reply is never a command or an approval.
- A switch turns the greeting off.

## Which model does what (AGREED in principle 2 Dec; both checked to work through the Claude CLI)
| Job | Model |
|---|---|
| Greeting, small talk, recognising a URL or intent, short progress lines | claude-haiku-5-5 |
| Planning a check, reading results, the report, follow-up steps | claude-sonnet-5-5 |
| Work that must stay on this computer | Qwen or Inkling, as now |

BUILT 2 Dec: Claude requests pass --model. Planning, chat answers, web answers and reports use claude-sonnet-5-5; the opening greeting uses claude-haiku-5-5. Small-talk routing beyond the greeting is not built.

## Step 2: giving a target (AGREED 2 Dec)
- A URL typed or spoken is recognised and saved as the target (not done today).
- A card asks "Is this yours, or do you have permission to test it?": practice lab (one click); client or
  company (who allowed it, until when); no or not sure (nothing is tested, explanations only).
- Only that site goes into scope. Nothing is sent before this.

## Verified environment -> full access (BUILT 2 Dec)
Changed 2 Dec at your request: on a confirmed CTF target the agent may also propose password guessing and
destructive commands (typed "confirmed" still needed). It never proposes denial of service.
Also at your request: code and shells Phantom cannot check need no "confirmed" when run isolated.

Once the card in step 2 is answered "yes, verified" (practice lab, or named permission with a date), and only
then, she may use any Kali tool, not just the fixed lists in step 3 below. "Full access" still means:
- Every command is still shown before it runs (one approval can cover a whole batch you reviewed).
- Never: password guessing against a live login, denial of service, destructive commands. Those need your
  typed word "confirmed", every time, even in verified mode.
- If the target stops matching what you verified (a redirect off it, a new host appears), she stops and asks
  again before going further on the new address.
- A CTF box that needs something odd (no official rule page, a weird exposed service) still counts as
  verified once you tell her the challenge platform and that it is isolated for the contest.

## Teaching her which tool fits (PROPOSED)
Not literal training: her knowledge of your Kali tool brief becomes written reference material she is given
every time she plans a step (a tools guide, kept with the challenge, e.g. "nuclei: known-CVE templates,
fast, loud" / "ffuf: hidden paths and parameters, needs a wordlist"). The plan she proposes must name, for
each tool, what finding led to it. A made-up justification ("just in case") does not get a free pass to run.
Her picks get checked against your actual past approvals over time, so you can see whether she is learning
your preferences or repeating mistakes.

## Memory (PROPOSED, for later)
Today: one SQLite database per computer; nothing is shared between machines or into a phone app; no
long-term recall beyond one challenge's own records.
For "remembers you, not just this challenge" and a future phone app: a small vector store (sits beside the
SQLite database, does not replace it) holding short written summaries of past conversations and challenges,
so she can look up "what did we find last time" instead of re-reading everything. Needed before a phone app
talks to the same her. Not started.

## Step 3: choosing the check (PROPOSED, not agreed)
| Level | Looks at | Tools |
|---|---|---|
| Quick | what the site is, headers, obvious mistakes | curl, whatweb |
| Standard | Quick, plus open web ports and known problems | + nmap, nuclei, nikto (rate limited) |
| Deep | Standard, plus hidden pages and input testing | + ffuf; sqlmap detection only, asked separately |
- The exact commands are listed before anything runs; one approval covers the listed commands.
- Anything not on the list, or anything that changes data, asks again.
- Never: password guessing, denial of service, destructive actions.
- Some practice platforms forbid automated scanning: the card says to check their rules.

## Rules that stay unless changed on purpose
- Nothing is tested without your confirmation that you are allowed to.
- Voice never approves a command. Nothing is recorded before the wake phrase, except the step 1 reply.
- Numbers and charts come from recorded findings, never from the model's guess.

- Nothing is tested without your confirmation that you are allowed to.
- Voice never approves a command. Nothing is recorded before the wake phrase, except the step 1 reply.
- Numbers and charts come from recorded findings, never from the model's guess.
