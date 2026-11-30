use spectre_installer::Detection;
use std::borrow::Cow;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::time::Duration;

mod usb;
#[cfg(all(target_os = "linux", feature = "native-wayland"))]
mod wayland;

fn loopback_authority(authority: &str) -> bool {
    authority.rsplit_once(':').is_some_and(|(name, port)| {
        matches!(name, "localhost" | "127.0.0.1" | "[::1]")
            && port.parse::<u16>().is_ok_and(|port| port != 0)
    })
}

fn serve(
    mut connection: TcpStream,
    address: &str,
    wasm: &[u8],
    demo: bool,
    runtime: &tokio::runtime::Runtime,
) -> io::Result<()> {
    connection.set_read_timeout(Some(Duration::from_secs(2)))?;
    connection.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut lines = BufReader::new(&connection).take(16 * 1024).lines();
    let request = lines.next().transpose()?.unwrap_or_default();
    let mut host = String::new();
    let mut origin = String::new();
    for line in lines.take(50) {
        let line = line?;
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("host") {
                host = value.trim().to_owned();
            }
            if name.eq_ignore_ascii_case("origin") {
                origin = value.trim().to_owned();
            }
        }
    }
    let local_host = host == address
        || (loopback_authority(&host)
            && host.rsplit_once(':').map(|(_, port)| port)
                == address.rsplit_once(':').map(|(_, port)| port));
    // The in-app browser forwards the preview through a different loopback port.
    let preview_host = demo && loopback_authority(&host);
    let scan_origin = origin == format!("http://{host}")
        || (demo
            && origin
                .strip_prefix("http://")
                .is_some_and(loopback_authority));
    let status;
    let (code, mime, body): (&str, &str, &[u8]) =
        match (local_host || preview_host, request.as_str()) {
            (true, "GET / HTTP/1.1") if demo => {
                status = include_str!("../web/index.html").replace(
                    "<html lang=\"en\">",
                    "<html lang=\"en\" data-simulate=\"debug\">",
                );
                ("200 OK", "text/html", status.as_bytes())
            }
            (true, "GET / HTTP/1.1") => {
                ("200 OK", "text/html", include_bytes!("../web/index.html"))
            }
            (true, "GET /app.js HTTP/1.1") => {
                ("200 OK", "text/javascript", include_bytes!("../web/app.js"))
            }
            (true, "GET /fonts/Manrope.ttf HTTP/1.1") => (
                "200 OK",
                "font/ttf",
                include_bytes!("../web/fonts/Manrope.ttf"),
            ),
            (true, "GET /spectre.png HTTP/1.1") => {
                ("200 OK", "image/png", include_bytes!("../web/spectre.png"))
            }
            (true, "GET /aurora.js HTTP/1.1") => (
                "200 OK",
                "text/javascript",
                include_bytes!("../web/aurora.js"),
            ),
            (true, "GET /canvas-painter.js HTTP/1.1") => (
                "200 OK",
                "text/javascript",
                include_bytes!("../../../apps/bhoo-web/site/canvas-painter.js"),
            ),
            (true, "GET /installer.wasm HTTP/1.1") => ("200 OK", "application/wasm", wasm),
            (true, scan @ ("POST /scan HTTP/1.1" | "POST /scan/poco HTTP/1.1")) if scan_origin => {
                let product = if scan == "POST /scan/poco HTTP/1.1" {
                    "beryllium"
                } else {
                    "sunfish"
                };
                let state = if demo {
                    Detection::DemoReady
                } else {
                    runtime.block_on(usb::detect(product))
                };
                status = (state as u32).to_string();
                ("200 OK", "text/plain", status.as_bytes())
            }
            _ => ("404 Not Found", "text/plain", b"Not found"),
        };
    write!(
        connection,
        "HTTP/1.1 {code}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    connection.write_all(body)
}

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let path = args.next();
    if path.as_deref() == Some(std::ffi::OsStr::new("--licenses")) {
        println!(
            "SpectreOS Installer\n{}\nfastboot-rs\n{}\nAurora Veil\n{}\nKoboyo artwork\n{}",
            include_str!("../../../../LICENSE"),
            include_str!("../vendor/fastboot-protocol/LICENSE-APACHE"),
            include_str!("../web/LICENSE-AURORA-VEIL.txt"),
            include_str!("../web/LICENSE-KOBOYO.txt")
        );
        return Ok(());
    }
    let webdebug = path.as_deref() == Some(std::ffi::OsStr::new("--webdebug"));
    let demo = webdebug || args.next().is_some_and(|arg| arg == "--demo");
    let wasm: Cow<'static, [u8]>;
    if webdebug {
        let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        let status = Command::new(env!("CARGO"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args([
                "build",
                "--lib",
                "--target",
                "wasm32-unknown-unknown",
                "--target-dir",
            ])
            .arg(&target)
            .status()?;
        if !status.success() {
            return Err(io::Error::other("WebDebug WASM build failed"));
        }
        wasm = Cow::Owned(std::fs::read(
            target.join("wasm32-unknown-unknown/debug/spectre_installer.wasm"),
        )?);
    } else if let Some(path) = path {
        wasm = Cow::Owned(std::fs::read(path)?);
    } else {
        #[cfg(feature = "embedded-ui")]
        {
            wasm = Cow::Borrowed(include_bytes!(env!("SPECTRE_INSTALLER_WASM")));
        }
        #[cfg(not(feature = "embedded-ui"))]
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "usage: spectre-installer <installer.wasm> [--demo]",
            ));
        }
    }
    let listener = TcpListener::bind(("127.0.0.1", if demo { 8789 } else { 0 }))?;
    let address = listener.local_addr()?.to_string();
    let uri = format!("http://{address}/");
    #[cfg(all(target_os = "linux", feature = "native-wayland"))]
    if !demo {
        std::thread::Builder::new()
            .name("installer-usb-host".into())
            .spawn(move || {
                if let Err(error) = run_server(listener, &address, &wasm, demo) {
                    eprintln!("Installer host: {error}");
                }
            })?;
        return wayland::run(&uri);
    }
    println!("SpectreOS Installer at {uri}");
    run_server(listener, &address, &wasm, demo)
}

fn run_server(listener: TcpListener, address: &str, wasm: &[u8], demo: bool) -> io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()?;
    for connection in listener.incoming() {
        if let Err(error) = serve(connection?, address, wasm, demo, &runtime) {
            eprintln!("Installer connection: {error}");
        }
    }
    Ok(())
}
