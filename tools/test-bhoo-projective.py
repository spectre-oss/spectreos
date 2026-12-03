#!/usr/bin/env python3
"""Check native GLES projective geometry using a temporary Weston compositor."""
import os
from pathlib import Path
import subprocess
import tempfile
import time

CRATE = Path(__file__).resolve().parents[1] / 'codes/libs/ui/libbhoo'
subprocess.run(['cargo', 'build', '--locked', '--features', 'wayland', '--example', 'projective_smoke'], cwd=CRATE, check=True)
for scale in (1, 2):
    with tempfile.TemporaryDirectory(prefix='bhoo-projective-') as tmp:
        runtime = Path(tmp)
        runtime.chmod(0o700)
        capture, log = runtime / 'frame.ppm', runtime / 'weston.log'
        env = dict(os.environ, XDG_RUNTIME_DIR=str(runtime), WAYLAND_DISPLAY='bhoo-projective',
                   BHOO_CAPTURE=str(capture), LIBGL_ALWAYS_SOFTWARE='1')
        compositor = subprocess.Popen(['weston', '--backend=headless', '--renderer=pixman', '--no-config',
            '--shell=desktop', '--socket=bhoo-projective', '--idle-time=0', '--width=800', '--height=600',
            f'--scale={scale}', f'--log={log}'], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            deadline = time.monotonic() + 10
            while not (runtime / 'bhoo-projective').exists():
                if compositor.poll() is not None or time.monotonic() >= deadline:
                    raise RuntimeError(log.read_text() if log.exists() else 'Weston did not start')
                time.sleep(0.05)
            subprocess.run(['cargo', 'run', '--locked', '--features', 'wayland', '--example', 'projective_smoke'],
                           cwd=CRATE, env=env, check=True, timeout=30)
            with capture.open('rb') as image:
                assert image.readline() == b'P6\n'
                width, height = map(int, image.readline().split())
                assert image.readline() == b'255\n'
                pixels = image.read()
            assert (width, height) == (1050 * scale, 360 * scale)
            def pixel(x, y):
                offset = ((y * scale) * width + x * scale) * 3
                return tuple(pixels[offset:offset + 3])
            assert pixel(30, 30) == (255, 0, 0)
            assert pixel(65, 30) == (0, 0, 255)
            assert pixel(85, 30) != (0, 0, 255)
            # The texture boundary projects to x=56. A linear interpolation in
            # screen space would put it at x=50 instead.
            assert pixel(52, 115)[0] > pixel(52, 115)[2], pixel(52, 115)
            assert pixel(60, 115)[2] > pixel(60, 115)[0], pixel(60, 115)
            # The 60-degree Y rotation produces an asymmetric perspective
            # trapezoid around (210, 70), rather than the original 100px rect.
            assert pixel(210, 70) == (0, 255, 0), pixel(210, 70)
            assert pixel(185, 70) == (0, 255, 0), pixel(185, 70)
            assert pixel(235, 70) != (0, 255, 0), pixel(235, 70)
            assert pixel(175, 70) != (0, 255, 0), pixel(175, 70)
            # A translated child must stay inside its parent's perspective
            # clip, including the region outside the trapezoid's lower edge.
            assert pixel(320, 60) == (255, 255, 0), pixel(320, 60)
            assert pixel(360, 90) == (255, 255, 255), pixel(360, 90)
            assert pixel(470, 60) == (0, 255, 255), pixel(470, 60)
            assert pixel(510, 90) == (255, 255, 255), pixel(510, 90)
            assert pixel(620, 60) == (255, 0, 255), pixel(620, 60)
            assert pixel(660, 90) == (255, 255, 255), pixel(660, 90)
            assert pixel(765, 60) == (255, 128, 0), pixel(765, 60)
            assert pixel(765, 160) == (255, 255, 255), pixel(765, 160)
            assert all(abs(a-b)<=2 for a,b in zip(pixel(40,240),(127,127,255))), pixel(40,240)
            assert pixel(80, 275) == (255,255,255), pixel(80,275)
            assert pixel(190, 240) == (0,128,255), pixel(190,240)
            assert pixel(230, 275) == (255,255,255), pixel(230,275)
            assert pixel(360, 240) == (128,0,255), pixel(360,240)
            print(f'PASS: GLES projective geometry at {scale}×')
        finally:
            compositor.terminate()
            try:
                compositor.wait(timeout=5)
            except subprocess.TimeoutExpired:
                compositor.kill()
                compositor.wait()
