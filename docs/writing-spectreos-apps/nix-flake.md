# Nix flakes and binary caching

Every native SpectreOS app under `codes/apps/<app>/` ships its own `flake.nix` so it can be developed, built, and released reproducibly on both `x86_64-linux` (desktop) and `aarch64-linux` (phone), and pushed version-by-version to a Nix binary cache.

## Independent apps via crates.io `libbhoo`

All native SpectreOS apps consume `libbhoo` as a versioned crate from [crates.io](https://crates.io/crates/libbhoo) (`bhoo = { package = "libbhoo", version = "0.2.0", default-features = false }`) rather than a monorepo relative path.

- **Standalone apps (`keyboard`, `settings`, `files`)**: Have zero relative path dependencies. Their `flake.nix` takes only `nixpkgs`, uses `src = self;`, and builds directly from `./Cargo.lock`. Each directory can be built anywhere or moved into its own repository without modification.
- **Sibling-dependent apps (`calendar`, `wisp`)**: Consume `libbhoo` from crates.io and stage only their sibling app crates (`spectre-files`, `spectre-settings`, `spectre-calendar`) via relative `path:` inputs until those sibling crates are decoupled or published.
- **Automatic version sync on release**: Whenever `.github/workflows/release.yml` publishes a new `libbhoo` version to crates.io, its `sync-libbhoo-consumers` job runs [`scripts/sync_libbhoo.py`](../../scripts/sync_libbhoo.py) to bump `bhoo = { package = "libbhoo", version = "<version>", ... }` and refresh `Cargo.lock` across all registered consumer apps and harnesses automatically.
- **Testing unreleased local `libbhoo` edits**: Override `libbhoo` from the CLI without modifying `Cargo.toml`:
  ```bash
  cd codes/apps/keyboard
  cargo build --config 'patch.crates-io.libbhoo.path="../../libs/libbhoo"'
  ```

## Standard standalone `flake.nix`

Each app flake follows the same conventions:

- **Pinned `nixpkgs`**: Shares the repository's pinned `nixpkgs` revision so Rust toolchains and Wayland/Mesa libraries stay aligned.
- **Version synced from `.version`**: Reads `version` directly from `codes/apps/<app>/.version` so version bumps update the Nix derivation automatically.
- **Locked Cargo build**: Uses `rustPlatform.buildRustPackage` with `src = self;` and `cargoLock.lockFile = ./Cargo.lock;` (fetching `libbhoo` and all other crates directly from crates.io).
- **Installed desktop/service assets**: Installs `assets/org.spectreos.<App>.desktop` into `$out/share/applications/` (and for Keyboard, `assets/services/org.spectreos.OSK0.service` into `$out/share/dbus-1/services/` and `assets/services/org.spectreos.OSK.service` into `$out/lib/systemd/user/`).
- **Outputs**:
  - `packages.<system>.default` (and named package, e.g. `spectre-keyboard`, `spectre-settings`)
  - `apps.<system>.default` (for standalone executable apps, enabling `nix run`)
  - `devShells.<system>.default` with `rustc`, `cargo`, `clippy`, `rustfmt`, `pkg-config`, and native runtime libraries on `LD_LIBRARY_PATH`.

## Daily commands

Run inside any app directory (`cd codes/apps/<app>`):

```bash
# Enter a reproducible dev shell with Rust + native Wayland/GLES libraries
nix develop

# Build the release package into ./result
nix build

# Run a standalone app directly (wisp, keyboard, settings, files)
nix run

# Build Wisp's desktop Wayland preview instead of the default DRM/KMS compositor
cd codes/apps/wisp && nix build .#wisp-wayland
```

> If `nix-command` and `flakes` are not enabled globally in `/etc/nix/nix.conf` or `~/.config/nix/nix.conf`, pass `--extra-experimental-features 'nix-command flakes'`.

## Current app flakes

| App | Flake | Independence | Default package (`nix build`) | Extra outputs |
| --- | --- | --- | --- | --- |
| **Keyboard** | [`codes/apps/keyboard/flake.nix`](../../codes/apps/keyboard/flake.nix) | Standalone (`src = self`) | `spectre-keyboard` (`--features osk`) | `apps.*.default` |
| **Settings** | [`codes/apps/settings/flake.nix`](../../codes/apps/settings/flake.nix) | Standalone (`src = self`) | `spectre-settings` (`--features wayland`) | `apps.*.default` |
| **Files** | [`codes/apps/files/flake.nix`](../../codes/apps/files/flake.nix) | Standalone (`src = self`) | `spectre-files` (`--features wayland`) | `apps.*.default` |
| **Calendar** | [`codes/apps/calendar/flake.nix`](../../codes/apps/calendar/flake.nix) | `libbhoo` via crates.io; stages `../files` | `spectre-calendar` (`--lib` + `.desktop`) | — |
| **Wisp** | [`codes/apps/wisp/flake.nix`](../../codes/apps/wisp/flake.nix) | `libbhoo` via crates.io; stages sibling apps | `wisp` (`--features compositor`) | `packages.*.wisp-wayland`, `apps.*.wayland` |
| **Updater** | [`codes/apps/updater/flake.nix`](../../codes/apps/updater/flake.nix) | Standalone (`src = self`) | `spectre-updater` (`--features wayland`) | `apps.*.default` |

## Releasing versions to the SpectreOS binary cache (`cache.spectre.foo`)

A Nix flake defines **how** each version is built; SpectreOS's Cloudflare R2 binary cache at **`https://cache.spectre.foo`** (bucket `spectreos-nix-cache`) stores prebuilt `/nix/store/...` artifacts with zero egress fees so devices and CI download binaries instead of compiling Rust from scratch.

1. Bump `.version` and `Cargo.toml`, update `Cargo.lock`, and tag the release in Git (e.g. `keyboard-v0.2.1`).
2. Build the app with Nix for your target architecture (`aarch64-linux` for phones, `x86_64-linux` for desktops):

```bash
cd codes/apps/keyboard
nix build
```

3. Push the signed build output to `https://cache.spectre.foo` using the Go cache CLI under [`tools/nix-cache/`](../../tools/nix-cache/README.md) (which embeds your untracked `environment.yml` secrets at build time and tracks live vs. dead store paths in `tools/nix-cache/dist/state.db`):

```bash
# Preview which layers are new vs. already cached on R2 or cache.nixos.org
./tools/nix-cache/dist/spectre-nix-cache diff ./codes/apps/keyboard/result

# Sign, compress (zstd), upload only new delta layers, and auto-retire older releases
./tools/nix-cache/dist/spectre-nix-cache push \
  --app keyboard \
  --version "$(cat codes/apps/keyboard/.version)" \
  --arch aarch64-linux \
  --auto-retire --keep-last 3 \
  ./codes/apps/keyboard/result
```

Consumers (or SpectreOS OS image builds) configured with `extra-substituters = [ "https://cache.spectre.foo" ]` and the output of `./tools/nix-cache/dist/spectre-nix-cache pubkey` in `extra-trusted-public-keys` will automatically fetch the prebuilt binary for that exact version/commit.

## Adding `flake.nix` to a new SpectreOS app

1. Depend on `libbhoo` by version from crates.io in `Cargo.toml` (`bhoo = { package = "libbhoo", version = "0.2.0", default-features = false }`) and generate `Cargo.lock`.
2. Copy [`codes/apps/files/flake.nix`](../../codes/apps/files/flake.nix) into `codes/apps/<app>/flake.nix`.
3. Update `pname`, `buildFeatures`, `runtimeLibs`, `meta`, and `postInstall` desktop/service asset paths.
4. Keep `codes/apps/<app>/.version` in sync with `Cargo.toml` so the Nix package version matches Cargo releases.
5. Verify with `cd codes/apps/<app> && nix build` (and `nix develop --command cargo app-test`).
