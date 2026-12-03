# Phantom Harness

A thin client: you type here, and the computer running Phantom does the work (models, tools, files,
database). It speaks the existing remote access protocol over Tailscale (`crates/service/src/remote.rs`).

## Use

1. On the PC: open Phantom, "Runs on", tick "Let my other machines connect here". Keep the app open and
   unlocked, and the PC awake.
2. On the Mac: install Tailscale, sign in to the same tailnet, open Phantom Harness.
3. Type the PC's Tailscale address (`100.x.y.z`) and the pairing code.

Besides the Mac feature below, it can list and start chats, ask, approve or reject a suggested command (with the typed `confirmed` where the
PC asks for it), answer the permission card for a practice lab, and stop. It cannot type commands, send
files, use voice, or confirm client or contest targets: do those on the PC. The pairing code is kept in a
file only your user can read, not in the Keychain.

## Letting the assistant see and use the Mac

Uses [agent-desktop](https://github.com/vercel-labs/agent-desktop) (reads and operates apps through macOS
Accessibility). Install it on the Mac with `brew install agent-desktop`; it is not bundled.

1. "This Mac", choose an app, then "Look" (its elements) or "Picture of app" / "Picture of screen". "What will
   be sent" shows exactly what goes.
2. Ask your question. The app's elements go with it, to the model you chose (**Claude means they leave your
   computers**), and stay in that chat on the PC.
3. If the reply suggests an action, a card names the element. Nothing happens until "Do it on this Mac".
4. After it, the app is looked at again, and that goes with your next message.

`../crates/desktopctl` decides what may run: looking, pictures, click, right click, type, set value,
select, check, expand, scroll, focus, key presses sent to a named app, and launching an app by name. Never
`--force`, batches, sandboxes, the clipboard, file paths or program arguments. Terminals, Phantom and Claude are
never looked at or used. A picture of the whole screen shows every visible window, those included.

macOS has to allow it: System Settings, Privacy & Security, Accessibility, add Phantom Harness; for pictures,
also Screen Recording. This is what
agent-desktop's source suggests (the app that starts it needs the grant); it is not tried. Because the app is
not signed with a developer certificate, expect to grant it again after installing a newer build.

agent-desktop was read, not audited, at 1.4.0 (commit 3f4e8f8); Homebrew may give a newer version. **It has
never run with this harness**: the loop was tested with a stand-in script.

## The lock on the Kali PC

Asking, approving, answering the permission card, starting a chat and stopping count as activity, so Kali's idle
lock does not close while you work from here. Just reading does not count. It never unlocks: after a restart, a
manual lock or a guard lock, unlock it on the Kali PC.

## Windows

The typing window: chat, approvals and the practice-lab card. "This Mac" is hidden, and `desktopctl` refuses
everything on Windows until it has Windows rules.

On the Windows PC (Git, Rust with the Visual Studio C++ build tools, Node.js):

    git clone https://github.com/poa8534-crypto/Phantom.git
    cd Phantom\harness
    npx @tauri-apps/cli@2.13.0 build --bundles nsis

The installer is in `harness\target\release\bundle\nsis\`. It is not signed: SmartScreen warns, choose
"More info", then "Run anyway". `.github/workflows/windows-harness.yml` builds the same on GitHub (run by hand).

**Never built or run on Windows.**

## Build for an Intel Mac

A Mac app cannot be built on Linux. `.github/workflows/mac-harness.yml` builds a `.dmg` for x86_64 on
GitHub (run by hand; the file must be on the default branch; macOS minutes on a private repository count
extra). On a Mac with Rust and Node: `cd harness && npx @tauri-apps/cli@2.13.0 build --bundles dmg`.

The app is not signed with an Apple developer certificate, so macOS blocks it the first time: open it once,
then System Settings, Privacy & Security, "Open Anyway".

**Not yet built or run on macOS.** Tested on Linux against a stand-in host on this machine.
