# Nix derivation for SpectreOS's debug-only clean-room Rust boot rescue & UMS tool.
# Only evaluated and included when `buildMode == "debug"` (completely omitted in `normal`).
{ rustPlatform, src }:
rustPlatform.buildRustPackage {
  pname = "spectre-boot-rescue";
  version = "0.1.0";
  inherit src;

  cargoLock.lockFile = src + "/Cargo.lock";
  buildFeatures = [ "debug-hooks" ];

  # Host/unit tests run directly via `cargo test`; skip during cross-compilation.
  doCheck = false;
}

