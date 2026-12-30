#!/bin/sh
# Installs the agent as a real login item, waits for a backup, and removes it. For CI only.
set -eu
[ -n "${CI:-}" ] || { echo "This installs a login item, so it runs only in CI." >&2; exit 1; }
fernback=$PWD/target/debug/fernback
work=$(mktemp -d)
export FERNBACK_HOME="$work/home & <settings>"
mkdir "$work/files"
echo hello > "$work/files/x"
echo test > "$work/password"
"$fernback" init --repo "$work/repo" --password-file "$work/password" "$work/files"
"$fernback" agent install
tries=0
until "$fernback" status; do
    tries=$((tries + 1))
    if [ "$tries" -ge 30 ]; then
        cat "$FERNBACK_HOME/agent.log"
        "$fernback" agent uninstall
        exit 1
    fi
    sleep 2
done
"$fernback" snapshots | grep -q :
"$fernback" agent uninstall
if "$fernback" status; then
    echo "The agent is still running" >&2
    exit 1
fi
