# Settings webxdc host

This standalone webxdc uses the real Settings and SpectreOS Keyboard Rust libraries compiled into the WebAssembly host in `tools/bhoo-web-debug`. The web host embeds a second instance for the keyboard and routes focused Settings text fields and keyboard output. It does not open a native keyboard or access host D-Bus.

Build using `python3 tools/debug-bhoo-app.py settings,keyboard --build-only --release-wasm`, then `python3 tools/settings-webxdc/package.py`. The output is `dist/spectre-settings-wifi.xdc`. NetworkManager is simulated inside the WASM host: the open Coffee House network joins immediately; the secured Spectre Home and Guest Wi-Fi networks accept any non-empty password. It does not connect the user's actual device. Values are session-only. This is a development host, not a production device integration.

In the embedded keyboard, key previews and long-press alternatives can extend above the keyboard surface. The host composites those commands over Settings and schedules the keyboard's long-press timer independently. Standalone keyboard surfaces retain their existing bounds behavior.

The connected network row opens Network details from its gear. The frequency and MAC description are simulated. Forget and Disconnect update only this session's fake Wi-Fi state; Share and Edit are disabled because this host does not implement credential sharing or network editing.
