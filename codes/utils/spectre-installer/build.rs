use std::path::Path;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(has_bundled_sunfish_uboot)");
    println!("cargo::rerun-if-env-changed=SPECTRE_SUNFISH_UBOOT");
    if let Ok(path) = std::env::var("SPECTRE_SUNFISH_UBOOT") {
        if !path.is_empty() {
            assert!(
                Path::new(&path).is_file(),
                "SPECTRE_SUNFISH_UBOOT does not point to a file: {path}"
            );
            println!("cargo::rerun-if-changed={path}");
            println!("cargo::rustc-cfg=has_bundled_sunfish_uboot");
        }
    }
}
