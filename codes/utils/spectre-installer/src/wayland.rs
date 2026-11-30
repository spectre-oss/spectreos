#[path = "usb.rs"]
mod usb;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let smoke = std::env::args_os().any(|arg| arg == "--smoke-test");
    let preview = std::env::args_os().any(|arg| arg == "--preview");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()?;
    spectre_installer::native::run(smoke, preview, move |product| {
        runtime.block_on(usb::detect(product))
    })
}
