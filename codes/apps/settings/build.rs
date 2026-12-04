use std::{env, fs};

fn main() {
    const VERSION_FILE: &str = "../../os/spectre-nix/VERSION";
    println!("cargo:rerun-if-changed={VERSION_FILE}");

    println!("cargo:rerun-if-env-changed=SPECTREOS_BUILD_VERSION");

    let version = env::var("SPECTREOS_BUILD_VERSION").unwrap_or_else(|_| {
        match fs::read_to_string(VERSION_FILE) {
            Ok(version) => version,
            // Standalone Settings source archives can omit the OS release files.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => panic!("could not read {VERSION_FILE}: {error}"),
        }
    });
    let version = version.trim();
    let label = if version.is_empty() {
        "SpectreOS".to_owned()
    } else {
        format!("SpectreOS {version}")
    };
    println!("cargo:rustc-env=SPECTREOS_VERSION_LABEL={label}");
}
