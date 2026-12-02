#!/bin/sh
# Start the locally built ARTEX with its own private PostgreSQL. No sudo.
# Web interface: http://127.0.0.1:8787  (Ctrl+C stops both.)
#
# ARTEX runs agent commands without asking, apart from its block rules.
# Point it only at targets you are allowed to test, preferably from a VM.
set -eu
umask 077

SRC="${CTFDECK_PROJECT:-$HOME/ctfdeck}/third_party/artex-global"
BASE="${CTFDECK_DATA:-$HOME/.local/share/ctfdeck}/artex"
PG=/usr/lib/postgresql/18/bin
PORT=${ARTEX_PORT:-8787}

[ -x "$SRC/artex" ] || { echo "ARTEX is not built: $SRC/artex" >&2; exit 1; }
# Unix socket paths are limited to 107 bytes.
[ ${#BASE} -le 80 ] || { echo "The data folder path is too long for the database: $BASE" >&2; exit 1; }
mkdir -p "$BASE/data" "$BASE/sock"

# The database listens only on a socket inside a folder that only you can open.
if [ ! -f "$BASE/pg/PG_VERSION" ]; then
    "$PG/initdb" -D "$BASE/pg" -A trust -E UTF8 >"$BASE/initdb.log"
fi
# Only one copy at a time: the lock is released however this script ends.
exec 9>"$BASE/lock"
flock -n 9 || { echo "ARTEX is already running." >&2; exit 1; }
# Holding the lock, any database still running was left by an unclean stop.
if "$PG/pg_ctl" -D "$BASE/pg" status >/dev/null 2>&1; then
    "$PG/pg_ctl" -D "$BASE/pg" -m fast stop >/dev/null
fi
"$PG/pg_ctl" -D "$BASE/pg" -l "$BASE/postgres.log" -w \
    -o "-c listen_addresses='' -k '$BASE/sock' -p 54329" start >/dev/null 9>&-
trap '"$PG/pg_ctl" -D "$BASE/pg" -m fast stop >/dev/null' EXIT
trap 'exit 130' INT TERM HUP
"$PG/createdb" -h "$BASE/sock" -p 54329 artex 2>/dev/null || true

cd "$BASE"
# Browser access only from ARTEX's own page (its default also trusts :5173).
# ARTEX_ALLOWED_HOSTS only works with docs/security/artex-csrf-host.patch applied;
# an unpatched ARTEX ignores it (see docs/SECURITY.md, "ARTEX web UI").
ARTEX_CORS_ORIGINS="http://127.0.0.1:$PORT,http://localhost:$PORT" \
ARTEX_ALLOWED_HOSTS="127.0.0.1:$PORT,localhost:$PORT" \
ARTEX_PG_DSN="host=$BASE/sock port=54329 dbname=artex sslmode=disable" \
ARTEX_SKILL_DIR="$SRC/skills" ARTEX_LANG=en \
    "$SRC/artex" -addr "127.0.0.1:$PORT" -data "$BASE/data" -proxy "" 9>&-
