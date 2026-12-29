# Cortana and the local Codex daemon

On a Linux phone with a signed-in, running Codex app-server daemon, run
`./install.sh` here as the desktop user. The bridge needs systemd user services,
Codex 0.180.0 or later, Python 3.10+ and websockets 15.0.1. The installer uses
pip when the dependency is missing. Wisp uses the system curl executable.

**Installing this bridge grants new Codex chats full access to the user's files,
commands and network without approval prompts.** New chats start in the home
directory. Resuming a chat keeps its existing permissions. Cortana cannot answer
interactive approval requests. Only install on a trusted account. Any process
running as that user can access the socket. Keep the phone locked when unattended.

The user socket is `$XDG_RUNTIME_DIR/wisp-codex.sock` with mode 0600. The bridge
uses the Codex CLI to locate the daemon on each connection. There is no TCP
listener or token setup. Wisp reads the A2A 0.3 agent card and its
`x-codex-models` extension, then uses JSON-RPC `message/send` with a model in
metadata and the Codex thread ID as the context ID. The private `/chats` and
`/chats/{id}` endpoints provide up to 32 recent chats and eight recent turns.

Open Cortana and tap the model above the input field. The first model is
the daemon default. Tap the upper left menu to start a new chat or open a
recent one. A busy thread can be viewed again from the menu after it finishes.
If a request times out, check recent chats before resending. Closing Cortana
does not cancel the agent. OpenCode is a separate text-only option. Switching
providers clears the displayed conversation and leaves saved Codex threads intact.

To disable the adapter, run
`systemctl --user disable --now wisp-codex.socket` and
`systemctl --user stop wisp-codex.service`.
