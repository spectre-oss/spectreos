"""Render matching imported layouts through libbhoo's WebAssembly canvas."""
import base64
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import threading

from scenes import BACKGROUND, CASES, SIZE, STEPS, write_scenes

ROOT = Path(__file__).resolve().parents[2]
SITE = ROOT / "codes/apps/bhoo-web/site"


def render(work, output):
    src = work / "src"
    src.mkdir(parents=True, exist_ok=True)
    res = work / "res"
    write_scenes(res)
    for name in CASES:
        subprocess.run(["python", ROOT / "tools/import-android-layout.py", res / "layout" / f"{name}.xml",
                        src / f"{name}.rs", "--resources", res], check=True, stdout=subprocess.DEVNULL)
    (work / "Cargo.toml").write_text(f"""
[package]
name = "motion_parity_capture"
version = "0.1.0"
edition = "2024"
[lib]
crate-type = ["cdylib"]
[dependencies]
bhoo = {{ package = "libbhoo", path = "{ROOT / 'codes/libs/libbhoo'}", default-features = false }}
""")
    modules = "\n".join(f"mod {name};" for name in CASES)
    arms = "\n".join(f"{i} => (&{name}::LAYOUT, {name}::install_motion_scenes),"
                     for i, name in enumerate(CASES))
    (src / "lib.rs").write_text(f"""
use std::cell::RefCell;
use bhoo::{{Input, Rect, Ui, android_xml::{{Node, LayoutState}}}};
{modules}
mod packet {{ include!("{ROOT / 'codes/apps/bhoo-web/src/packet.rs'}"); }}
thread_local! {{ static PACKET: RefCell<Vec<u8>> = const {{ RefCell::new(Vec::new()) }}; }}
type Scene = (&'static Node, fn(&mut LayoutState));
#[unsafe(no_mangle)] pub extern "C" fn motion_frame(case: u32, progress: f32) -> u32 {{
    let (layout, install): Scene = match case {{
        {arms}
        _ => return 0,
    }};
    let mut state = LayoutState::default();
    install(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", progress);
    let mut ui = Ui::default();
    let bounds = Rect {{x:0.0, y:0.0, width:{float(SIZE)}, height:{float(SIZE)}}};
    let commands = ui.frame(Input::default(), bounds, 0.0, |frame| {{
        layout.render(frame, bounds, &mut state);
    }});
    PACKET.with(|packet| {{
        let mut packet = packet.borrow_mut();
        packet::encode(&ui, &commands, &mut packet, 0);
        packet.as_ptr() as u32
    }})
}}
#[unsafe(no_mangle)] pub extern "C" fn packet_len() -> u32 {{
    PACKET.with(|packet| packet.borrow().len() as u32)
}}
""")
    subprocess.run(["cargo", "build", "--offline", "--release", "--target", "wasm32-unknown-unknown",
                    "--manifest-path", work / "Cargo.toml", "--target-dir", work / "target"],
                   env={**os.environ, "CARGO_PROFILE_RELEASE_LTO": "false", "CARGO_INCREMENTAL": "0"},
                   check=True)
    browser = work / "browser"
    browser.mkdir(exist_ok=True)
    wasm = work / "target/wasm32-unknown-unknown/release/motion_parity_capture.wasm"
    shutil.copyfile(wasm, browser / "motion.wasm")
    for name in ("canvas-painter.js", "projective-mesh.mjs"):
        shutil.copy(SITE / name, browser)
    (browser / "index.html").write_text(f"""<!doctype html>
<pre id="result">WAIT</pre>
<script type="module">
import {{paintPacket}} from './canvas-painter.js';
try {{
    const {{instance}} = await WebAssembly.instantiateStreaming(fetch('./motion.wasm'));
    const engine = instance.exports;
    const frame = new OffscreenCanvas({SIZE}, {SIZE});
    const ctx = frame.getContext('2d');
    const atlas = document.createElement('canvas');
    atlas.width = {SIZE * len(CASES)};
    atlas.height = {SIZE * STEPS};
    const output = atlas.getContext('2d');
    const bounds = [0, 0, {SIZE}, {SIZE}];
    for (let col = 0; col < {len(CASES)}; col++) {{
        for (let row = 0; row < {STEPS}; row++) {{
            const ptr = engine.motion_frame(col, row / ({STEPS} - 1));
            const packet = new Uint8Array(engine.memory.buffer, ptr, engine.packet_len());
            ctx.fillStyle = '{BACKGROUND}';
            ctx.fillRect(...bounds);
            if (!paintPacket(ctx, engine, packet, bounds, bounds).commands) throw Error('Empty frame');
            output.drawImage(frame, col * {SIZE}, row * {SIZE});
        }}
    }}
    document.querySelector('#result').textContent = atlas.toDataURL();
}} catch (error) {{
    document.querySelector('#result').textContent = error.stack;
}}
</script>""")
    chrome = os.environ.get("BHOO_CHROME") or shutil.which("chromium") or shutil.which("google-chrome")
    if not chrome:
        candidates = sorted(Path.home().glob(".cache/ms-playwright/chromium-*/chrome-linux64/chrome"))
        if not candidates:
            raise RuntimeError("Set BHOO_CHROME to a Chromium executable")
        chrome = str(candidates[-1])
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=browser)) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            result = subprocess.run([chrome, "--headless", "--no-sandbox", "--disable-gpu",
                                     "--virtual-time-budget=5000", "--dump-dom",
                                     f"--user-data-dir={work / 'chrome'}",
                                     f"http://127.0.0.1:{server.server_port}/"],
                                    capture_output=True, text=True, timeout=30, check=True)
        finally:
            server.shutdown()
            thread.join()
    match = re.search(r'<pre id="result">data:image/png;base64,([A-Za-z0-9+/=]+)</pre>', result.stdout)
    if not match:
        raise RuntimeError(result.stdout[:1000])
    output.write_bytes(base64.b64decode(match[1]))


if __name__ == "__main__":
    render(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
