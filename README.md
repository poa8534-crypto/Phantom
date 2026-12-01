<img src="docs/img/phantom.png" width="72" alt="Phantom">

# Phantom

A local-first CTF workbench for Linux: challenges, tools, notes and evidence in one desktop app, with an
approval-gated assistant and a voice ("Hey Jarvis") you can talk to.

- **You approve every command.** The assistant proposes; running it is a click in the app, never the voice.
- **Local first.** Speech recognition and speech run on your computer. Only the text of a question goes to a cloud model, and only if you choose one.
- **Voice web search.** Say "search for ..." and it answers aloud, then asks "Should I proceed?". Links stay on screen.
- **Scope checks** on every address, including each redirect.

Rust + Tauri backend (`crates/`, `desktop/`), React UI (`ui/`), Python voice worker (`voice/`).
Start with `docs/ARCHITECTURE.md` and `docs/VOICE_PLAN.md`. Install the launcher with `packaging/install-launcher.sh`.

The voice assistant also exists on its own: [Phantom Voice](https://github.com/poa8534-crypto/Phantom-voice).
