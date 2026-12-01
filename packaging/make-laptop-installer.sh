#!/bin/sh
# Collect everything another Kali machine (x86_64) needs into one archive.
#   make-laptop-installer.sh          the app and screen capture
#   make-laptop-installer.sh --full   also REA, Ghidra, Java, Node.js and ARTEX (large)
# Language models are not included.
set -eu
cd "$(dirname "$0")/.."
# The newest package: an older build (an earlier version number) may still be lying next to it.
deb=$(ls -t desktop/target/release/bundle/deb/*.deb 2>/dev/null | head -1)
[ -n "$deb" ] || { echo "Build first: packaging/build.sh" >&2; exit 1; }
out=dist/ctfdeck-laptop
rm -rf "$out"
mkdir -p "$out/project/third_party/axuse"
cp "$deb" "$out/ctfdeck.deb"
cp packaging/install.sh "$out/"
cp -r scripts docs "$out/project/"
cp -r third_party/axuse/src third_party/axuse/package.json third_party/axuse/LICENSE "$out/project/third_party/axuse/"
if [ "${1:-}" = "--full" ]; then
    mkdir -p "$out/opt"
    for d in "$HOME"/.local/opt/node-v* "$HOME"/.local/opt/jdk-25* "$HOME"/.local/opt/ghidra_*_PUBLIC; do
        cp -a "$d" "$out/opt/"
    done
    cp -a third_party/rea "$out/project/third_party/"
    mkdir -p "$out/project/third_party/artex-global"
    cp -a third_party/artex-global/artex third_party/artex-global/skills third_party/artex-global/LICENSE \
        "$out/project/third_party/artex-global/"
fi
tar -C dist -czf dist/ctfdeck-laptop.tar.gz ctfdeck-laptop
ls -lh dist/ctfdeck-laptop.tar.gz
