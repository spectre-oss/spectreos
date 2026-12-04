#[path = "usb.rs"]
mod usb;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next();
    if matches!(
        mode.as_deref().and_then(|s| s.to_str()),
        Some("--version" | "-V")
    ) {
        println!("spectre-installer-wayland v{}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if mode.as_deref() == Some(std::ffi::OsStr::new("--extract-sunfish-firmware")) {
        let paths = args.map(std::path::PathBuf::from).collect::<Vec<_>>();
        let [archive, output] = paths.as_slice() else {
            return Err("Usage: --extract-sunfish-firmware FACTORY_ZIP OUTPUT_DIRECTORY".into());
        };
        return spectre_installer::sunfish_firmware::extract(archive, output);
    }
    if mode.as_deref() == Some(std::ffi::OsStr::new("--assemble-sunfish-boot")) {
        let paths = args.map(std::path::PathBuf::from).collect::<Vec<_>>();
        let [boot, root, output] = paths.as_slice() else {
            return Err("Usage: --assemble-sunfish-boot BOOT_FILES ROOT OUTPUT".into());
        };
        spectre_installer::sunfish_image::assemble_boot(boot, root, output)?;
        return spectre_installer::cached_image::check_sparse_image(output);
    }
    if mode.as_deref() == Some(std::ffi::OsStr::new("--generate-sunfish-esp")) {
        let paths = args.map(std::path::PathBuf::from).collect::<Vec<_>>();
        let [boot, output] = paths.as_slice() else {
            return Err("Usage: --generate-sunfish-esp BOOT_FILES OUTPUT".into());
        };
        return Ok(spectre_installer::sunfish_image::write_esp(boot, output)?);
    }
    if mode.as_deref() == Some(std::ffi::OsStr::new("--generate-sunfish-gpt")) {
        let path = args.next().ok_or("Usage: --generate-sunfish-gpt PATH")?;
        return Ok(spectre_installer::sunfish_image::write_gpt(
            std::path::Path::new(&path),
        )?);
    }
    if mode.as_deref() == Some(std::ffi::OsStr::new("--assemble-sunfish")) {
        let paths = args.map(std::path::PathBuf::from).collect::<Vec<_>>();
        let [gpt, esp, root, output] = paths.as_slice() else {
            return Err("Usage: --assemble-sunfish GPT ESP ROOT OUTPUT".into());
        };
        spectre_installer::sunfish_image::assemble(gpt, esp, root, output)?;
        return spectre_installer::cached_image::check_sparse_image(output);
    }
    if mode.as_deref() == Some(std::ffi::OsStr::new("--verify-sunfish-uboot")) {
        let image = args.next().ok_or("Usage: --verify-sunfish-uboot IMAGE")?;
        let bytes = std::fs::read(&image)?;
        let info = spectre_installer::sunfish_uboot::validate(&bytes)?;
        println!(
            "Verified Pixel 4a U-Boot: {} bytes (kernel {} B, dtb {} B, sha256={})",
            info.image_bytes, info.kernel_bytes, info.dtb_bytes, info.sha256
        );
        return Ok(());
    }
    if mode.as_deref() == Some(std::ffi::OsStr::new("--test-sparse")) {
        let image = args.next().ok_or("Usage: --test-sparse IMAGE")?;
        return spectre_installer::cached_image::check_sparse_image(std::path::Path::new(&image));
    }
    if mode.as_deref() == Some(std::ffi::OsStr::new("--test-nix-cache")) {
        let manifest = args
            .next()
            .ok_or("Usage: --test-nix-cache PLAN STORE [CACHE_URL]")?;
        let store = args.next().ok_or("Specify a private Nix store path")?;
        let store = store.to_str().ok_or("Invalid Nix store path")?;
        let cache = args.next();
        let cache = cache.as_ref().and_then(|value| value.to_str());
        let key = std::env::var("SPECTRE_SUNFISH_TEST_CACHE_KEY").unwrap_or_default();
        let output = spectre_installer::cached_image::build_for_test(
            std::path::Path::new(&manifest),
            store,
            &key,
            cache,
        )?;
        println!("{}", output.display());
        return Ok(());
    }
    let smoke = std::env::args_os().any(|arg| arg == "--smoke-test");
    let preview = std::env::args_os().any(|arg| arg == "--preview");
    let include_prereleases = std::env::args_os().any(|arg| arg == "--include-prereleases");
    let mut launch_args = std::env::args_os().skip(1);
    let factory_zip = launch_args
        .find(|arg| arg == "--factory-zip")
        .map(|_| launch_args.next().ok_or("Usage: --factory-zip PATH"))
        .transpose()?
        .map(std::path::PathBuf::from);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()?;
    spectre_installer::native::run(
        smoke,
        preview,
        include_prereleases,
        factory_zip,
        move |product| runtime.block_on(usb::detect(product)),
    )
}
