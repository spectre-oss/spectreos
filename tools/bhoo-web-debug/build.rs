fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32")
        && std::env::var_os("CARGO_FEATURE_NOTIFICATIONS").is_some()
    {
        // The Contacts XML renderer runs inside Wisp's nested preview paint calls.
        println!("cargo:rustc-link-arg=-zstack-size=8388608");
    }
}
