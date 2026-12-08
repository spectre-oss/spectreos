#!/usr/bin/env python3
"""Package the built Settings and keyboard WebAssembly in a standalone webxdc."""
from pathlib import Path
import zipfile

ROOT = Path(__file__).resolve().parents[2]
HOST = Path(__file__).resolve().parent
OUT = ROOT / 'dist/spectre-settings-wifi.xdc'
FILES = {
    'index.html': HOST / 'index.html',
    'app.js': HOST / 'app.js',
    'manifest.toml': HOST / 'manifest.toml',
    'icon.png': ROOT / 'codes/apps/settings/assets/settings.png',
    'LICENSE.txt': ROOT / 'LICENSE',
    'canvas-painter.js': ROOT / 'codes/apps/bhoo-web/site/canvas-painter.js',
    'projective-mesh.mjs': ROOT / 'codes/apps/bhoo-web/site/projective-mesh.mjs',
    'settings.wasm': ROOT / 'dist/web-debug/target/wasm32-unknown-unknown/release/bhoo_web_debug.wasm',
}
OUT.parent.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile(OUT, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
    for name, path in FILES.items():
        archive.write(path, name)
with zipfile.ZipFile(OUT) as archive:
    if archive.testzip() is not None:
        raise SystemExit('Invalid webxdc archive')
print(OUT)
