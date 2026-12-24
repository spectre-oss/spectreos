#!/usr/bin/env python3
"""Build the freestanding Liquid Glass WASM and package all 21 separate component webxdc demos."""
import json
import subprocess
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CRATE = Path(__file__).resolve().parent
TARGET_DIR = ROOT / "dist/bhoo/build/liquid-glass-webxdc"
WASM = TARGET_DIR / "wasm32-unknown-unknown/release/liquid_glass_webxdc.wasm"
OUT_DIR = ROOT / "dist/bhoo/webxdc/liquid-glass"

SCENES = [
    (0, "01-glass-button", "GlassButton (Press)", "Clear, tinted, and frosted glass button with liquid hover wobble"),
    (1, "02-glass-action-button", "GlassActionButton (Merge)", "Async action button whose arrow droplet melts into the body"),
    (2, "03-glass-tabs", "GlassTabs & GlassLens (Travel)", "Horizontal & vertical tabs with travelling magnifying lens"),
    (3, "04-glass-badge", "GlassBadge (Flow)", "Pill badge whose text flows through glass and speeds up on hover"),
    (4, "05-glass-slide-to-confirm", "GlassSlideToConfirm (Drag)", "Slide-to-confirm track with spring-back glass thumb"),
    (5, "06-glass-card", "GlassCard (Hold)", "Frosted glass card with specular rim bevel and live glow"),
    (6, "07-glass-button-group", "GlassButtonGroup (Share)", "Unified horizontal & vertical glass button group"),
    (7, "08-glass-dropdown-menu", "GlassDropdownMenu (Open)", "Action dropdown swelling out of its trigger on a gooey neck"),
    (8, "09-glass-popover", "GlassPopover (Unfold)", "Glass popover morphing directly over its trigger button"),
    (9, "10-glass-menu", "GlassMenu (Grow)", "Directional menu with checks, radios, shortcuts & sub-triggers"),
    (10, "11-glass-dialog", "GlassDialog (Rise)", "Frosted modal dialog & alert rising over a dimmed scrim"),
    (11, "12-glass-accordion", "GlassAccordion (Part)", "Glass tiles that physically part, round corners & spring open"),
    (12, "13-glass-toaster", "GlassToaster (Arrive)", "Stacked frosted glass toasts with expand, show less & clear all"),
    (13, "14-glass-date-reel", "GlassDateReel (Spin)", "Drum-wheel Date/Time picker with overdamped snap springs"),
    (14, "15-sweep-page", "sweepPage (Turn)", "Whole-page 4-color wave band transition from any edge"),
    (15, "16-range-slider", "RangeSlider (Slide)", "Frosted pill slider that opens into a clear lens while held"),
    (16, "17-switch", "Switch (Flip)", "On/off switch whose knob swells into clear glass on travel"),
    (17, "18-checkbox", "Checkbox (Tick)", "Checkbox under a clear glass cap even at rest"),
    (18, "19-glass-search", "GlassSearch (Find)", "Multi-layer search with budding droplets that grows into results"),
    (19, "20-glass-input", "GlassInput (Type)", "Frosted input with pinching clear droplet & error shake"),
    (20, "21-glass-select", "GlassSelect (Stretch)", "Select whose option list swells out on a stretching gooey neck"),
]


def main():
    subprocess.run(
        [
            "cargo",
            "build",
            "--manifest-path",
            str(CRATE / "Cargo.toml"),
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--target-dir",
            str(TARGET_DIR),
        ],
        cwd=ROOT,
        check=True,
    )
    if not WASM.is_file():
        raise SystemExit(f"Missing built WASM: {WASM}")
    OUT_DIR.mkdir(parents=True, exist_ok=True)

    shared_files = {
        "liquid_glass.wasm": WASM.read_bytes(),
        "app.js": (CRATE / "host/app.js").read_bytes(),
        "canvas-painter.js": (ROOT / "codes/apps/bhoo-web/site/canvas-painter.js").read_bytes(),
        "liquid-glass-gl.mjs": (ROOT / "codes/apps/bhoo-web/site/liquid-glass-gl.mjs").read_bytes(),
        "liquid-glass-wave-gl.mjs": (ROOT / "codes/apps/bhoo-web/site/liquid-glass-wave-gl.mjs").read_bytes(),
        "projective-mesh.mjs": (ROOT / "codes/apps/bhoo-web/site/projective-mesh.mjs").read_bytes(),
        "icon.png": (ROOT / "codes/apps/bhoo-web/site/icon.png").read_bytes(),
        "mark.svg": (ROOT / "codes/apps/bhoo-web/site/mark.svg").read_bytes(),
        "licenses/Liquid-Glass-MIT.txt": (ROOT / "codes/libs/libbhoo/docs/liquid-glass/LICENSE").read_bytes(),
        "licenses/GPL-3.0.txt": (ROOT / "codes/apps/bhoo-web/site/licenses/GPL-3.0.txt").read_bytes(),
    }

    for scene_id, slug, title, desc in SCENES:
        out = OUT_DIR / f"{slug}.xdc"
        html = (
            f'<!doctype html><html lang="en"><meta charset="utf-8">'
            f'<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">'
            f'<title>Liquid Glass · {title}</title><link rel="icon" href="mark.svg">'
            f'<style>html,body{{margin:0;overflow:hidden;background:#0e111a}}'
            f'canvas{{display:block;touch-action:none;width:100vw;height:100vh;outline:none}}'
            f'#status{{position:absolute;top:42%;left:12%;right:12%;text-align:center;color:#e5e7eb;font:15px Arial}}</style>'
            f'<canvas tabindex="0" aria-label="Liquid Glass {title}"></canvas>'
            f'<p id="status">Loading {title}…</p>'
            f'<script>window.LG_SCENE={scene_id};</script>'
            f'<script type="module" src="app.js"></script></html>\n'
        ).encode()
        manifest = (
            f'name = {json.dumps(f"Liquid Glass · {title}", ensure_ascii=False)}\n'
            f'description = {json.dumps(desc, ensure_ascii=False)}\n'
        ).encode()
        with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
            for name, data in [("manifest.toml", manifest), ("index.html", html), *shared_files.items()]:
                info = zipfile.ZipInfo(name, date_time=(2026, 1, 1, 0, 0, 0))
                info.compress_type = zipfile.ZIP_DEFLATED
                zf.writestr(info, data)
        with zipfile.ZipFile(out) as zf:
            if zf.testzip() is not None:
                raise SystemExit(f"Corrupt archive: {out}")
    print(f"Built {len(SCENES)} Liquid Glass webxdc archives in {OUT_DIR} (WASM: {WASM.stat().st_size:,} bytes)")


if __name__ == "__main__":
    main()
