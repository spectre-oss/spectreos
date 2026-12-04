fn main() {
    println!("cargo:rerun-if-changed=native/agent.c");
    if std::env::var_os("CARGO_FEATURE_WAYLAND").is_none() {
        return;
    }
    let polkit = pkg_config::probe_library("polkit-agent-1")
        .expect("install the polkit development headers to build the native agent");
    cc::Build::new()
        .file("native/agent.c")
        .includes(polkit.include_paths)
        .compile("spectre_polkit_agent");
}
