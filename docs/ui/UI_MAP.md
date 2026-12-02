# Phantom UI map

Every element has an ID. Use the ID when asking for or reporting a change, and update the row when it is done.

Status, as of 2 Dec 2026 (commit 5b11ec1):

- **OK**: clicked in a test copy and did what it says.
- **?**: exists, not clicked yet. Treat as unproven.
- **BAD**: opens, but is misnamed, duplicated or confusing.

## What each side is for

| Side | One job | Not its job |
|---|---|---|
| Left: **Challenges** | Choose what you are working on | Tools |
| Middle: **Chat** | Talk to the agent, approve its commands | Long output, files, pages |
| Right: **Workbench** | Look at and touch the target | A second conversation |

## Layout (user's sketch, 2 Dec)

Left sidebar, chat in the centre, **right bar (E)**. The workbench (W) opens between chat and bar. The bar
hides when the workbench is expanded or the window is too narrow; Here and the model then show in the chat
header. The sketch's guide lines round the orb were read as notes, not as things to draw. Its third icon in
the message box was read as the Web button.

| ID | Right bar element | Status |
|---|---|---|
| E1 | Target machine (Here) | OK: menu opens and closes; connecting to another machine ? |
| E2 | Runner (model) | OK: menu opens; switching ? |
| E3 | Capture | ? |
| E4 | Bench | ? |
| E5 | Backend, with status dot | OK |
| E6 | Right now: what is running, Stop, commands waiting | OK: command run and Stop, one waiting chat command listed. Model reply, agents, Plan-tab commands, clicking a waiting command ? |
| E7 | This challenge: target (open, copy), scope, flag format, edit | OK: shown, open, edit. Copy OK |
| E8 | Flags found: surest first, copy, Manage (opens Notes) | OK |

Not added yet: privacy, model trouble, security alerts. "Target machine" is now "Runs on".
While the bar is shown it replaces the floating "Working on it" card (the card still appears in voice mode).

Rows below that moved: L1 New chat is now at the top of the chat; L4 to L6 are E3 to E5; L7 is the Dark mode
switch (OK); C2 and C3 are E1 and E2.

## Title bar (TB)

| ID | Element | Should do | Status |
|---|---|---|---|
| TB1 | Sidebar button | Show or hide the left side | ? |
| TB2 | Title | Name the open challenge; drag the window | OK |
| TB3 | Hey Jarvis | Turn the wake phrase on or off | ? |
| TB4 | Lock | Lock now, idle time, passphrase | OK (menu, Ctrl+Shift+L); passphrase change ? |
| TB5 | Panel button | Show or hide the workbench | OK |
| TB6 | Minimize | Minimize | ? |
| TB7 | Maximize | Maximize and restore | OK |
| TB8 | Close | Quit | OK |

## Left: Challenges (L)

| ID | Element | Should do | Status |
|---|---|---|---|
| L1 | New chat | Blank start | OK |
| L2 | New challenge | Form: name, target, scope | OK |
| L3 | Challenge row | Open that challenge | OK |
| L4 | Capture | Send a screenshot to the agent | ? |
| L5 | Bench | Open the old tool window | ? |
| L6 | Backend | Show models and tools available | ? |
| L7 | Light / Dark | Change theme | ? |
| L8 | Shield | Security alerts | ? |

## Middle: Chat (C)

| ID | Element | Should do | Status |
|---|---|---|---|
| C1 | Name, category, pencil | Edit the challenge | ? |
| C2 | Here menu | Choose which computer works | ? |
| C3 | Model picker | Claude, Qwen or Inkling | ? |
| C4 | Messages and links | Show the conversation; links open in Browser | OK (links) |
| C5 | Command card | Approve or reject a command | ? |
| C6 | Suggestion chips | Ask a common question | ? |
| C7 | Message box, Send, Stop | Ask and stop | ? |
| C8 | Add file | Attach a file | ? |
| C9 | Camera | Attach a screenshot | ? |
| C10 | Web | Search the web (Claude) | ? never tried against the live service |
| C11 | Microphone | Talk | ? |
| C12 | Open the plan | Show the plan | OK |

## Right: Workbench (W)

Layout A was chosen. Step 1 (the frame) is done on 2 Dec: five tabs, no "+" menu, nothing off-screen.
The screens inside are the old ones, moved; each gets its own step.

| ID | Element | State |
|---|---|---|
| W0 | The five tabs, expand, close panel | OK (all five clicked, also at the smallest window); expand and close not re-clicked since the change |
| W1 | Browser: Page and Request, Inspect as a drawer under the page | **Done** (step 2). See R4, R9, R10 |
| W2 | Terminal: Shell, History | Views switch. History ? and overlaps Shell |
| W3 | Files | BAD: still a graph and chart, not a list of files |
| W4 | Plan | As Investigate was (R7) |
| W5 | Notes | BAD: still four jobs in one |

### The old screens (what each step has to fix)

| ID | Element | What it really does | Status |
|---|---|---|---|
| R4 | Page: back, forward, reload, address, go to target, open outside, new-window links | OK (all clicked) |
| R5 | Terminal | Interactive shell. "+ Terminal" OK; Isolated, close ? | OK |
| R6 | Files | Shows a graph and an entropy chart, **not a list of files** | BAD |
| R7 | Investigate | Agents' ideas, next steps, report. Add idea and Next step OK; rest ? | OK |
| R8 | Runs | Output history, plus a second command line | BAD: overlaps Terminal |
| R9 | Request: send GET and POST with headers and body, follow redirects, copy as curl, history, paste from Burp | OK; "Accept bad certificates" and "Load as https" ? |
| R10 | Inspect drawer: forms, comments, links, headers; fetches without the page's cookies | OK. The old fake-browser screen is deleted |
| R11 | Flags and notes | Flags, decoder, notes and run history in one | BAD: four jobs; history repeats Runs |

## Proposed workbench: five tools

| New ID | Tool | Its job | Takes over |
|---|---|---|---|
| W1 | **Browser** | See the target. Page and Request, with Inspect under the page | R4, R9, R10 |
| W2 | **Terminal** | Run things; history of past runs | R5, R8 |
| W3 | **Files** | A real list of the challenge's files; pick one to see strings, hex, entropy | R6 (the graph goes) |
| W4 | **Plan** | What the agents think and want to run next; the report | R7 |
| W5 | **Notes** | Notes, flags, decoder | R11 (history goes to W2) |

W3 needs new backend work if it should also list files made in the challenge's work folder.

## Layout options (mockups by Gemini; only the layout matters, not the sample text)

- `layout-a.jpg`: five text tabs on top. Simplest, widest page. **Recommended.**
- `layout-b.jpg`: icon rail on the far right. Costs page width.
- `layout-c.jpg`: browser above, terminal drawer below. Both visible, each smaller.

## Order of work (one step, one check, then the next)

1. Shell: five tabs, no overflow, no "+" menu. **Done.**
2. W1 Browser. **Done.** 3. W2 Terminal. 4. W3 Files. 5. W4 Plan. 6. W5 Notes.
7. Click through every **?** row in the middle, left and title bar.

## Target gate (added 2 Dec)

| ID | Element | Should do | Status |
|---|---|---|---|
| C13 | Permission card above the chat | Ask before a target is touched; ask again for a new host | OK: lab, new host, No. Client and contest submit, expired ? |
| C14 | "Type confirmed" box on a command card | Hold password guessing, DoS and destructive commands | OK in chat; in the Plan tab ? |

## Settings (added 2 Dec)

Opened from "Settings" at the bottom of the left sidebar; the dark mode and greeting switches moved here.

| ID | Control | What it does | State |
|---|---|---|---|
| S1 | General | Dark mode, greeting, model that answers | OK: dark mode. Greeting and model not clicked |
| S2 | Voice | Voice, pace, sample, wake phrase, interrupt, echo cancel | Shown; sound not heard ? |
| S3 | Archived chats | Restore, or delete (two clicks) | OK |
| S4 | Data and models | Offline mode, back up, unload local model | OK: back up. Others not clicked |
| E-Control | "Control" in the right bar | Look at an app or take a picture, ask, approve one action | OK on a hidden display: look, app picture, ask, approve click, refusal. Whole-screen picture and Drop not clicked |
