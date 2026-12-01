#!/bin/sh
# Make CTFDeck show up in the application menu and in search, for this user only.
# No sudo and no apt: it writes under ~/.local. Run it again after moving the project.
# The launcher starts the app built at desktop/target/release/ctfdeck, so a rebuild updates it.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
bin="$root/desktop/target/release/ctfdeck"
[ -x "$bin" ] || { echo "Build the app first: $root/packaging/build.sh" >&2; exit 1; }

apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor"
mkdir -p "$HOME/.local/bin" "$apps" "$icons/128x128/apps" "$icons/512x512/apps"

cp "$root/desktop/icons/128x128.png" "$icons/128x128/apps/ctfdeck.png"
cp "$root/desktop/icons/icon.png" "$icons/512x512/apps/ctfdeck.png"

# A desktop launcher does not read your shell profile, so set the tool paths here.
cat > "$HOME/.local/bin/ctfdeck-app" <<LAUNCH
#!/bin/sh
export PATH="\$HOME/.local/bin:\$HOME/.local/opt/node/bin:\$HOME/.cargo/bin:\$PATH"
exec "$bin" "\$@"
LAUNCH
chmod +x "$HOME/.local/bin/ctfdeck-app"

cat > "$apps/ctfdeck.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Version=1.0
Name=CTFDeck
GenericName=CTF workbench
Comment=CTF workbench with tools and an approval-gated assistant
Exec=$HOME/.local/bin/ctfdeck-app
Icon=ctfdeck
Terminal=false
Categories=System;Security;
Keywords=ctf;kali;security;hacking;forensics;pentest;
StartupNotify=true
StartupWMClass=ctfdeck
DESKTOP
chmod 644 "$apps/ctfdeck.desktop"

command -v desktop-file-validate >/dev/null && desktop-file-validate "$apps/ctfdeck.desktop" || true
command -v update-desktop-database >/dev/null && update-desktop-database "$apps" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -f -t "$icons" || true
echo "Installed. Search for CTFDeck in your application menu."
