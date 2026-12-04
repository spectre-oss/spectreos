# Changelog

All notable changes to SpectreOS Updater (`spectre-updater`) are documented in this file.

## [0.2.0](https://github.com/spectre-oss/spectreos/releases/tag/updater-v0.2.0) (2026-12-04)

### Features

* **updater:** add SpectreOS signed Nix delta OTA updater application ([eb80d80](https://github.com/spectre-oss/spectreos/commit/eb80d80d495fd30784b94c0bce13d70c40c9f565))

## [0.1.0] - 2026-11-25

- Initial native SpectreOS System Updater built on `libbhoo` (`org.spectreos.Updater`).
- Fetches signed OTA channel manifests from `https://cache.spectre.foo/channels/<channel>.json`.
- Performs background-threaded delta layer downloads (`nix copy`), atomic NixOS profile activation, generation listing/rollback, garbage collection, and preference persistence without blocking the UI thread.
- Includes debug-only WASM browser workbench integration (`cargo test-web`) and standalone per-app `flake.nix`.
