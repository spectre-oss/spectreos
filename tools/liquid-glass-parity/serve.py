#!/usr/bin/env python3
"""Local 50/50 preview-only comparison server with left component sidebar.
Far-left: component list (click switches both sides).
Middle-left: ONLY our libbhoo preview stage.
Right: ONLY upstream bilalgursen/liquid-glass preview box (proxied & isolated).
"""
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import html
import re
import sys
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
UPSTREAM_ORIGIN = "https://liquidglass.onemorethink.dev"

# Exact upstream sidebar order: (scene_id, display_name, upstream_slug)
COMPONENTS = [
    (0, "Button", "button"),
    (1, "Action Button", "action-button"),
    (2, "Tabs", "tabs"),
    (3, "Badge", "badge"),
    (4, "Slide to Confirm", "slide-to-confirm"),
    (5, "Card", "card"),
    (15, "Slider", "slider"),
    (16, "Switch", "switch"),
    (17, "Checkbox", "checkbox"),
    (20, "Select", "select"),
    (6, "Button Group", "button-group"),
    (7, "Dropdown Menu", "dropdown-menu"),
    (8, "Popover", "popover"),
    (9, "Menu", "menu"),
    (18, "Search", "search"),
    (19, "Input", "input"),
    (10, "Dialog", "dialog"),
    (11, "Accordion", "accordion"),
    (12, "Toast", "toast"),
    (13, "Date Reel", "date-reel"),
    (14, "Sweep", "sweep"),
]
BY_ID = {sid: (name, slug) for sid, name, slug in COMPONENTS}

# Injected into proxied upstream docs page to show ONLY the first Preview stage box!
ISOLATE_SNIPPET = """
<style id="bhoo-isolate-css">
  html, body { background: #0a0a0a !important; margin: 0 !important; padding: 0 !important; overflow: hidden !important; height: 100vh !important; }
  header, aside, nav, footer { display: none !important; }
  .bhoo-stage-only {
    position: fixed !important; inset: 0 !important; width: 100vw !important; height: 100vh !important;
    display: flex !important; align-items: center !important; justify-content: center !important;
    background: #0a0a0a !important; margin: 0 !important; padding: 0 !important; border: 0 !important;
    z-index: 99999 !important;
  }
</style>
<script>
window.addEventListener('load', () => {
  const isolate = () => {
    document.documentElement.classList.add('dark');
    const panel = document.querySelector('[role="tabpanel"]:not([data-state="inactive"])');
    if (!panel) return;
    const stage = panel.firstElementChild || panel;
    stage.classList.add('bhoo-stage-only');
    window.dispatchEvent(new Event('resize'));
  };
  setTimeout(isolate, 350);
  setTimeout(isolate, 900);
});
</script>
"""


def render_split(scene_id: int) -> bytes:
    if scene_id not in BY_ID:
        scene_id = 0
    name, slug = BY_ID[scene_id]
    items = []
    for sid, label, _sl in COMPONENTS:
        cls = "item active" if sid == scene_id else "item"
        items.append(f'<a class="{cls}" href="/compare/{sid}">{html.escape(label)}</a>')
    nav = "\n".join(items)
    page = f"""<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{html.escape(name)} · Ours vs Theirs</title>
<style>
  * {{ box-sizing: border-box; }}
  html {{ margin: 0; height: 100%; overflow: hidden; background: #0a0a0a; }}
  body {{ margin: 0; height: 100%; width: 100vw; overflow: hidden; background: #0a0a0a; color: #f1f5f9; font: 13px/1.4 system-ui, sans-serif; display: grid; grid-template-columns: 184px 1fr 1px 1fr; }}
  aside {{ background: #0d0d0f; border-right: 1px solid #222; padding: 12px 8px; overflow-y: auto; display: flex; flex-direction: column; gap: 2px; }}
  aside .title {{ font-size: 11px; font-weight: 600; color: #71717a; text-transform: uppercase; letter-spacing: .06em; padding: 6px 10px 8px; }}
  .item {{ display: block; color: #a1a1aa; text-decoration: none; padding: 6px 10px; border-radius: 8px; font-size: 13px; }}
  .item:hover {{ background: #18181b; color: #fff; }}
  .item.active {{ background: #27272a; color: #fff; font-weight: 600; }}
  .pane {{ display: flex; flex-direction: column; min-width: 0; min-height: 0; background: #0a0a0a; }}
  .bar {{ display: flex; justify-content: space-between; align-items: center; padding: 7px 14px; background: #111113; border-bottom: 1px solid #222; font-size: 12px; color: #a1a1aa; }}
  .bar strong {{ color: #fafafa; }}
  .bar a {{ color: #38bdf8; text-decoration: none; }}
  .divider {{ background: #27272a; }}
  iframe {{ flex: 1 1 auto; width: 100%; height: 100%; border: 0; background: #0a0a0a; }}
</style>
<aside>
  <div class="title">Components</div>
  {nav}
</aside>
<section class="pane">
  <div class="bar">
    <span><strong>OURS · libbhoo</strong> — {html.escape(name)}</span>
    <a href="/demo/preview/{scene_id}" target="_blank">Full ↗</a>
  </div>
  <iframe src="/demo/preview/{scene_id}" title="Ours libbhoo"></iframe>
</section>
<div class="divider"></div>
<section class="pane">
  <div class="bar">
    <span><strong>THEIRS · bilalgursen/liquid-glass</strong> — {html.escape(name)}</span>
    <a href="{UPSTREAM_ORIGIN}/docs/{slug}" target="_blank">Full ↗</a>
  </div>
  <iframe src="/docs/{slug}" title="Theirs liquid-glass"></iframe>
</section>
</html>"""
    return page.encode("utf-8")


class Handler(SimpleHTTPRequestHandler):
    extensions_map = {
        **SimpleHTTPRequestHandler.extensions_map,
        ".js": "text/javascript; charset=utf-8",
        ".mjs": "text/javascript; charset=utf-8",
        ".wasm": "application/wasm",
    }

    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(ROOT), **kwargs)

    def proxy_upstream(self, upstream_path: str, inject_isolate: bool = False):
        url = UPSTREAM_ORIGIN + upstream_path
        req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
        try:
            with urllib.request.urlopen(req, timeout=15) as resp:
                data = resp.read()
                ctype = resp.headers.get("Content-Type", "application/octet-stream")
                if inject_isolate and "text/html" in ctype:
                    html_text = data.decode("utf-8", errors="replace")
                    # Strip all external analytics/tracker/Cloudflare scripts (zero outbound tracker requests).
                    html_text = re.sub(
                        r'<script\b[^>]*(?:akalan|analytics|cloudflare|email-decode|beacon|gtag|plausible|umami)[^>]*>[\s\S]*?</script>',
                        "",
                        html_text,
                        flags=re.IGNORECASE,
                    )
                    html_text = re.sub(r'https?://v\.akalan\.dev[^"\'\s<]*', "", html_text, flags=re.IGNORECASE)
                    if "</body>" in html_text:
                        html_text = html_text.replace("</body>", ISOLATE_SNIPPET + "</body>", 1)
                    else:
                        html_text = html_text + ISOLATE_SNIPPET
                    data = html_text.encode("utf-8")
                self.send_response(resp.status)
                self.send_header("Content-Type", ctype)
                if inject_isolate and "text/html" in ctype:
                    self.send_header(
                        "Content-Security-Policy",
                        "default-src 'self' 'unsafe-inline' 'unsafe-eval' data: blob:; connect-src 'self'; img-src 'self' data: blob:; font-src 'self' https://fonts.gstatic.com data:; style-src 'self' 'unsafe-inline' https://fonts.googleapis.com;",
                    )
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
        except Exception as err:
            msg = f"Upstream proxy error for {url}: {err}".encode("utf-8")
            self.send_response(502)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.send_header("Content-Length", str(len(msg)))
            self.end_headers()
            self.wfile.write(msg)

    def do_GET(self):
        if self.path in ("/", "/index.html"):
            body = render_split(0)
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return

        if self.path.startswith("/compare/"):
            rest = self.path[len("/compare/"):]
            sid = int(rest) if rest.isdigit() else 0
            body = render_split(sid)
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return

        if self.path.startswith("/docs/"):
            self.proxy_upstream(self.path, inject_isolate=True)
            return

        if self.path.startswith("/assets/") or self.path.startswith("/_build/") or self.path.startswith("/fonts/"):
            self.proxy_upstream(self.path, inject_isolate=False)
            return

        if self.path.startswith("/demo/preview/"):
            rest = self.path[len("/demo/preview/"):]
            sid = int(rest) if rest.isdigit() else 0
            page = f"""<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<style>html,body{{margin:0;overflow:hidden;background:#0a0a0a}}
canvas{{display:block;touch-action:none;width:100vw;height:100vh;outline:none}}
#status{{position:absolute;top:42%;left:12%;right:12%;text-align:center;color:#e5e7eb;font:15px Arial}}</style>
<canvas tabindex="0"></canvas>
<p id="status">Loading…</p>
<script>window.LG_SCENE={100 + sid};</script>
<script type="module" src="/demo/app.js"></script></html>"""
            body = page.encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return

        if self.path.startswith("/demo/"):
            rest = self.path[len("/demo/"):]
            mapping = {
                "app.js": ROOT / "tools/liquid-glass-webxdc/host/app.js",
                "liquid_glass.wasm": ROOT / "dist/bhoo/build/liquid-glass-webxdc/wasm32-unknown-unknown/release/liquid_glass_webxdc.wasm",
                "canvas-painter.js": ROOT / "codes/apps/bhoo-web/site/canvas-painter.js",
                "liquid-glass-gl.mjs": ROOT / "codes/apps/bhoo-web/site/liquid-glass-gl.mjs",
                "liquid-glass-wave-gl.mjs": ROOT / "codes/apps/bhoo-web/site/liquid-glass-wave-gl.mjs",
                "projective-mesh.mjs": ROOT / "codes/apps/bhoo-web/site/projective-mesh.mjs",
            }
            if rest in mapping and mapping[rest].is_file():
                data = mapping[rest].read_bytes()
                ctype = self.guess_type(rest)
                self.send_response(200)
                self.send_header("Content-Type", ctype)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
                return
        super().do_GET()


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8787
    server = ThreadingHTTPServer(("0.0.0.0", port), Handler)
    print(f"Split preview-only server running at http://127.0.0.1:{port}/", flush=True)
    server.serve_forever()
