#!/bin/sh
# Build the CTFDeck app and its .deb package.
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$HOME/.local/opt/node/bin:$PATH"
pkg-config --exists webkit2gtk-4.1 || {
    echo "Missing system libraries. Run:" >&2
    echo "  sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev pkg-config" >&2
    exit 1
}
cargo build --release -p ctfdeck          # the tool bench
(cd ui && npm run build)
(cd desktop && ../ui/node_modules/.bin/tauri build --bundles deb)
ls -l desktop/target/release/bundle/deb/*.deb
