# SpectreOS authentication preview

A standalone libbhoo window for reviewing how the administrator prompt looks and behaves when the system updater requests an install. The mock request shows the requesting app, action, administrator account, masked input, and Cancel and Authenticate controls.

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

The system's existing polkit agent continues to handle live requests.

## Browser workbench

From the repository root, run `python tools/debug-bhoo-app.py updater` and open
[the Updater workbench](http://127.0.0.1:8768/?app=updater). Select **Check for update**,
then **Download & install** to open the same libbhoo prompt in the phone preview.
The SpectreOS keyboard slides up in password mode over 240 ms while the prompt moves into place above it. The workbench’s reduced-motion setting shows both at their final positions immediately. The **Authentication · Retry**, **Authentication · Cancel**, and **Authentication · On-screen keyboard** test buttons replay those paths using the [updater fixtures](../updater/test/web-tests.json).

## Scope and validation

The updater preview runs without its system worker and uses fake update metadata. The child process sends only its result through its exit status. The mock has no polkit agent registration, PAM, real credentials, Nix activity, or Wisp configuration changes. The prototype uses a dark palette and reduced motion. Wisp on-screen keyboard behavior and real polkit integration are still to be verified.

The Wayland input fixtures in [test](test) cover incorrect entry followed by a corrected password, and Escape cancellation. Set `BHOO_POLKIT_INPUT_SCRIPT` to the absolute path of a fixture and run the updater with `--open-prompt` to replay it. Use `BHOO_POLKIT_CAPTURE` with an absolute .ppm path to capture the initial frame.
