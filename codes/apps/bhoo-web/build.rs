fn main() {
    // The full demo owns several app states. Initializing them on the WASM
    // stack exceeds the linker's default stack in debug builds.
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        println!("cargo:rustc-link-arg=-zstack-size=8388608");
    }
}
