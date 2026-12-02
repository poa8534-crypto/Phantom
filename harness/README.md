# Phantom Harness

A thin client: you type here, and the computer running Phantom does the work (models, tools, files,
database). It speaks the existing remote access protocol over Tailscale (`crates/service/src/remote.rs`).

## Use

1. On the PC: open Phantom, "Runs on", tick "Let my other machines connect here". Keep the app open and
   unlocked, and the PC awake.
2. On the Mac: install Tailscale, sign in to the same tailnet, open Phantom Harness.
3. Type the PC's Tailscale address (`100.x.y.z`) and the pairing code.

It can list and start chats, ask, approve or reject a suggested command (with the typed `confirmed` where the
PC asks for it), answer the permission card for a practice lab, and stop. It cannot type commands, send
files, use voice, or confirm client or contest targets: do those on the PC. The pairing code is kept in a
file only your user can read, not in the Keychain.

## Build for an Intel Mac

A Mac app cannot be built on Linux. `.github/workflows/mac-harness.yml` builds a `.dmg` for x86_64 on
GitHub (run by hand; the file must be on the default branch; macOS minutes on a private repository count
extra). On a Mac with Rust and Node: `cd harness && npx @tauri-apps/cli@2.13.0 build --bundles dmg`.

The app is not signed with an Apple developer certificate, so macOS blocks it the first time: open it once,
then System Settings, Privacy & Security, "Open Anyway".

**Not yet built or run on macOS.** Tested on Linux against a stand-in host on this machine.
