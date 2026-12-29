#!/bin/sh
# Install the private bridge for the current desktop user. No Codex login changes.
set -eu
cd "$(dirname "$0")"
app="$HOME/.local/share/wisp-codex"
units="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
mkdir -p "$app" "$units"
ln -sfn "$(command -v python3)" "$app/python3"
if ! (cd "$app" && ./python3 -EsB -c 'from websockets.sync.client import unix_connect; import websockets; assert websockets.__version__ == "15.0.1"' 2>/dev/null); then
    python3 -m pip install --only-binary=:all: --no-deps --target "$app" --upgrade websockets==15.0.1
fi
install -m 600 codex_bridge.py "$app/"
install -m 644 wisp-codex.socket wisp-codex.service "$units/"
systemctl --user daemon-reload
systemctl --user enable --now wisp-codex.socket
systemctl --user try-restart wisp-codex.service
