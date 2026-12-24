# SPDX-License-Identifier: GPL-3.0-only
from pathlib import Path
import os
import pty
import select
import runpy
import subprocess
import tempfile
import time

command = runpy.run_path('screen-control.py')['command']
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    exe = root / 'screen'
    subprocess.run(['cc','-Wall','-Wextra','-Werror','-fsanitize=undefined',
                    'test_screen.c','-o',exe],check=True)
    (root/'udc').write_text('mock\n')
    (root/'state').write_text('configured\n')
    host, device = pty.openpty()
    guest = subprocess.Popen([exe,os.ttyname(device)],cwd=root)
    try:
        time.sleep(.15)
        assert not (root/'alive').exists()
        assert command(host,'OFF')=='OFF'
        for i in range(100):
            if (root/'alive').exists():
                break
            time.sleep(.01)
        assert (root/'alive').exists()
        for action, expected in [('STATUS','OFF'),('ON','ON'),('STATUS','ON'),
                                 ('B','B'),('OFF','OFF'),('OFF','OFF'),('ON','ON')]:
            assert command(host,action)==expected
        (root/'advance').touch()
        time.sleep(.4)
        assert command(host,'STATUS')=='OFF'
        for bad in ['RUN','A'*40+'ON','X\x00ON']:
            os.write(host,bad.encode()+b'\n')
            ready=select.select([host],[],[],.15)[0]
            if bad=="RUN":
                assert ready and os.read(host,64)==b"FAJITA-SCREEN INVALID\n"
            else:
                assert not ready
            assert command(host,'STATUS')=='OFF'
        assert command(host,'FASTBOOT')=='FASTBOOT'
        assert guest.wait(timeout=2)==0
    finally:
        if guest.poll() is None:
            guest.kill()
            guest.wait()
        os.close(host)
        os.close(device)
print('PASS screen defaults off, remote on/off, B, auto-off, invalid commands and exit')
