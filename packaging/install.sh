#!/bin/sh
# Install CTFDeck on this machine. Run as your normal user; apt asks for your password.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
[ "$(id -u)" -ne 0 ] || { echo "Run this without sudo." >&2; exit 1; }

sudo apt install "$here/ctfdeck.deb" nodejs

mkdir -p "$HOME/ctfdeck"
cp -a "$here/project/." "$HOME/ctfdeck/"

if [ -d "$here/opt" ]; then
    mkdir -p "$HOME/.local/opt" "$HOME/.local/bin" "$HOME/.config/ctfdeck/tools"
    cp -a "$here/opt/." "$HOME/.local/opt/"
    node=$(basename "$HOME"/.local/opt/node-v*)
    jdk=$(basename "$HOME"/.local/opt/jdk-25*)
    ghidra=$(basename "$HOME"/.local/opt/ghidra_*_PUBLIC)
    ln -sfn "$HOME/.local/opt/$node" "$HOME/.local/opt/node"
    cat > "$HOME/.local/bin/rea" <<REA
#!/bin/sh
export JAVA_HOME="$HOME/.local/opt/$jdk"
export GHIDRA_INSTALL_DIR="$HOME/.local/opt/$ghidra"
export PATH="$HOME/.local/opt/node/bin:$HOME/.local/opt/$jdk/bin:\$PATH"
export NO_UPDATE_NOTIFIER=1
exec node "$HOME/ctfdeck/third_party/rea/scripts/rea.mjs" "\$@"
REA
    chmod +x "$HOME/.local/bin/rea"
    printf 'name = "REA"\ndescription = "Reverse engineering: inspect binaries, apps and archives"\nprogram = "%s"\nargs = "--help"\ncategories = ["reverse-engineering"]\n' \
        "$HOME/.local/bin/rea" > "$HOME/.config/ctfdeck/tools/rea.toml"
    printf 'name = "ARTEX"\ndescription = "AI pentest agent. Runs commands by itself: authorised targets only"\nprogram = "%s"\ncategories = ["web"]\nterminal = true\n' \
        "$HOME/ctfdeck/scripts/artex.sh" > "$HOME/.config/ctfdeck/tools/artex.toml"
    command -v initdb >/dev/null 2>&1 || [ -d /usr/lib/postgresql/18 ] ||
        echo "ARTEX also needs PostgreSQL 18: sudo apt install postgresql-18"
fi

command -v tailscale >/dev/null 2>&1 ||
    echo "To work through your PC, install Tailscale and sign in to the same account: https://tailscale.com/download/linux"

echo "Installed. Open CTFDeck from the application menu."
echo "For the assistant, install Claude Code and sign in, or copy a local model (see docs/ARCHITECTURE.md)."
