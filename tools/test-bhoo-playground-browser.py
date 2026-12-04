#!/usr/bin/env python3
"""Smoke-test the built Bhoo WASM in the full MotionLayout playground."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import os
import shutil
import socket
import subprocess
import tempfile
import threading
import time
import urllib.request

root = Path(__file__).resolve().parents[1]
site = root / 'codes/apps/bhoo-web/site'
wasm = Path(os.environ.get('BHOO_WEB_WASM', str(root / 'codes/apps/bhoo-web/target/wasm32-unknown-unknown/debug/bhoo_web_demo.wasm')))
chrome = os.environ.get('BHOO_CHROME') or shutil.which('chromium') or shutil.which('google-chrome')
if not chrome:
    options = sorted(Path.home().glob('.cache/ms-playwright/chromium-*/chrome-linux64/chrome'))
    chrome = str(options[-1]) if options else None
if not chrome or not wasm.is_file():
    raise SystemExit('Chrome and a debug wasm32 build of bhoo-web-demo are required')

with tempfile.TemporaryDirectory(prefix='bhoo-playground-browser-') as tmp:
    path = Path(tmp)
    shutil.copytree(site, path/'site', ignore=shutil.ignore_patterns('*.xdc', 'source.zip', 'bhoo.wasm'))
    shutil.copy(wasm, path/'site/bhoo.wasm')
    handler = partial(SimpleHTTPRequestHandler, directory=str(path/'site'))
    server = ThreadingHTTPServer(('127.0.0.1',0),handler)
    thread = threading.Thread(target=server.serve_forever,daemon=True);thread.start()
    try:
        with socket.socket() as sock:
            sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
        browser=subprocess.Popen([chrome,'--headless','--no-sandbox','--disable-gpu','--disable-dev-shm-usage',
            '--remote-allow-origins=*',f'--remote-debugging-port={port}',f'--user-data-dir={path/"profile"}','about:blank'],
            stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        try:
            for _ in range(100):
                try:
                    with urllib.request.urlopen(f'http://127.0.0.1:{port}/json/version',timeout=.2): break
                except OSError: time.sleep(.1)
            else: raise RuntimeError('Chrome debugging endpoint did not start')
            subprocess.run(['node',str(root/'tools/test-bhoo-playground-cdp.mjs'),str(port),
                f'http://127.0.0.1:{server.server_port}/playground.html#/android-constraint-layout'],check=True,timeout=30)
        finally:
            browser.terminate();browser.wait(timeout=10)
    finally:
        server.shutdown();server.server_close();thread.join()
