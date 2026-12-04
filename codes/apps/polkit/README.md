# SpectreOS authentication

The libbhoo system authentication dialog displays the polkit action, account and challenge. Wisp launches the session agent with `spectre-polkit --agent`. Polkit owns the privileged authentication session and decides whether to approve the request. Password responses travel from the dialog to its parent over a subprocess pipe. The agent serializes requests, prefers the current account when eligible, and retries an unsuccessful authentication up to three total attempts.

## Run the updater scenario

From the repository root in a Wayland session, build both executables into a shared target directory.

```sh
export CARGO_TARGET_DIR="$PWD/dist/cargo/apps"
cargo build --manifest-path codes/apps/polkit/Cargo.toml --features wayland
cargo build --manifest-path codes/apps/updater/Cargo.toml --features wayland
"$CARGO_TARGET_DIR/debug/spectre-updater" \
  --demo-auth "$CARGO_TARGET_DIR/debug/spectre-polkit"
```

Select **Download & install**. Enter `demo` and select **Authenticate** to stage the fake update. An incorrect entry clears the field and allows a retry. **Cancel** or Escape returns to the available update. The restart button in this scenario resets the demo.

Pass `--open-prompt` to open the prompt immediately. To open just the dialog, run `cargo app-run` from this app's directory.

## Run on SpectreOS

The shared Wisp system package list installs the preview on Pixel 4a and Poco F1
when building SpectreOS from this source. From a terminal in Wisp:

```sh
spectre-updater --demo-auth "$(command -v spectre-polkit)"
```

The separately launched preview uses demo input. The Wisp session agent handles real administrator requests on source-based SpectreOS builds.

## Browser workbench

From the repository root, run `python tools/debug-bhoo-app.py updater` and open
[the Updater workbench](http://127.0.0.1:8768/?app=updater). Select **Check for update**,
then **Download & install** to open the same libbhoo prompt in the phone preview.
The SpectreOS keyboard slides up in password mode over 240 ms while the prompt moves into place above it. The workbench’s reduced-motion setting shows both at their final positions immediately. The **Authentication · Retry**, **Authentication · Cancel**, and **Authentication · On-screen keyboard** test buttons replay those paths using the [updater fixtures](../updater/test/web-tests.json).

## Scope and validation

The updater preview runs without its system worker and uses fake update metadata. The demo sends its result through the child process exit status. The live password field uses Wayland text input with the password purpose. It masks responses and supplies no surrounding text to the input method.

The Wayland input fixtures in [test](test) cover incorrect entry followed by a corrected password, and Escape cancellation. Set `BHOO_POLKIT_INPUT_SCRIPT` to the absolute path of a fixture and run the updater with `--open-prompt` to replay it. Use `BHOO_POLKIT_CAPTURE` with an absolute .ppm path to capture the initial frame.
