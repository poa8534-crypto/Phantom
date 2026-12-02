# Control: seeing and using the desktop

"Control" (right bar) lets the assistant see one app, or a picture, and suggest one action. The action waits on
an approval card in the chat. Nothing runs without that click.

## Use

1. Control, choose an app, then "Look" (its elements, as text), "Picture of app" or "Picture of whole screen".
2. Type what it should do and press Ask. What you attached goes to the chosen model (**Claude: it leaves this
   computer**; engagements stay on Qwen or Inkling as always).
3. Approve or reject the card. After an action the app is looked at again; open Control to ask about it.

## Rules (`crates/desktopctl`, `crates/service/src/desktop.rs`)

- Allowed: click, right click, type, set value, select, check, toggle, expand, scroll, focus, pictures and looks.
  Key presses and double clicks are not: they are physical input, which lands on whatever is in front. Typing goes
  straight into the chosen field.
- Never looked at or used: Phantom, the harness, Claude, terminals, run boxes and the desktop's own panel and
  session. So the assistant cannot approve its own suggestion or type commands past the other checks.
- Never from a model: file paths, `--force`, batches, sandboxes, the clipboard, starting programs (on Linux),
  system shortcuts, coordinates.
- Only this computer's window: a paired machine can neither see nor approve it. Not in "approve all",
  "approve read only", autonomous mode or voice.

## Install (this PC)

Built from the source that was read (github.com/vercel-labs/agent-desktop 1.4.0, commit 3f4e8f8), not from npm,
whose installer downloads a prebuilt program:

    git clone https://github.com/vercel-labs/agent-desktop && cd agent-desktop && git checkout 3f4e8f8
    cargo build --release --locked --bin agent-desktop
    install -D -m 755 target/release/agent-desktop ~/.local/opt/agent-desktop/1.4.0-3f4e8f8/agent-desktop

Apps show their elements only with accessibility switched on, and apps already open must be restarted after.
It is off on this PC's real session. On XFCE it is under Settings, Accessibility, "Enable assistive
technologies" (not tried here). Pictures work without it.

## Known limits

- A browser the assistant clicks in can reach hosts nobody confirmed on the target card, as can the Terminal tab
  and the tool bench.
- The app list is by process name. An editor with a built-in terminal is not recognised as one.
- Tried on a hidden X11 display with a small test window, not on the real desktop. Wayland is not tried.
- agent-desktop was read, not audited. Its copies of what it saw (field values included) stay in `desktop/state`
  under Phantom's data folder; delete that folder to remove them.
