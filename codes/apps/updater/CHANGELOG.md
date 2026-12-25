# Changelog

All notable changes to SpectreOS Updater (`spectre-updater`) are documented in this file.

## [0.3.1](https://github.com/spectre-oss/spectreos/compare/updater-v0.3.0...updater-v0.3.1) (2026-12-25)

### Bug Fixes

* **updater:** recognize staged generations before downloading again ([ae0d0be](https://github.com/spectre-oss/spectreos/commit/ae0d0be9262847dc106fc6a515f9f450f9115f71))

## [0.3.0](https://github.com/spectre-oss/spectreos/compare/updater-v0.2.0...updater-v0.3.0) (2026-12-04)

### Features

* **updater:** list bundled apps and installed versions ([a6ffad3](https://github.com/spectre-oss/spectreos/commit/a6ffad32373d4d15e58fd0c97ca2fae1b14f7b16))

## [0.2.0](https://github.com/spectre-oss/spectreos/releases/tag/updater-v0.2.0) (2026-12-04)

### Features

* **updater:** add SpectreOS signed Nix delta OTA updater application ([eb80d80](https://github.com/spectre-oss/spectreos/commit/eb80d80d495fd30784b94c0bce13d70c40c9f565))

## [0.1.0] - 2026-11-25

- Initial native SpectreOS System Updater built on `libbhoo` (`org.spectreos.Updater`).
- Fetches signed OTA channel manifests from `https://cache.spectre.foo/channels/<channel>.json`.
- Performs background-threaded delta layer downloads (`nix copy`), atomic NixOS profile activation, generation listing/rollback, garbage collection, and preference persistence without blocking the UI thread.
- Includes debug-only WASM browser workbench integration (`cargo test-web`) and standalone per-app `flake.nix`.
