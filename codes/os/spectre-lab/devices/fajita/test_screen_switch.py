# SPDX-License-Identifier: GPL-3.0-only
from pathlib import Path
import importlib.util
import os
import pty
import tempfile
import threading
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('screen', Path(__file__).with_name('screen-control.py'))
screen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(screen)


class LiveSwitch(unittest.TestCase):
    def exchange(self, reply):
        host, device = pty.openpty()
        def sender():
            self.assertEqual(os.read(device, 64), b'SWITCH\n')
            os.write(device, b'FAJITA-SCREEN ' + reply + b'\n')
        thread = threading.Thread(target=sender)
        thread.start()
        try:
            return screen.command(host,'SWITCH')
        finally:
            thread.join(3)
            os.close(host)
            os.close(device)

    def test_return(self):
        for row in [(2,1,0,1,4,3,1), (0,1,0,1,5,3,1), (1,0,0,2,5,3,1),
                    (1,0,1,2,5,3,2), (1,0,0,2,5,3,3)]:
            reply = 'SWITCH ' + ' '.join(map(str,row))
            self.assertEqual(self.exchange(reply.encode()), row)

    def test_invalid(self):
        for reply in [b'OFF',b'UNAVAILABLE',b'SWITCH 8 0 0 0 0 0 0',
                      b'SWITCH 1 3 0 1 2 3 4',b'SWITCH 1 1 0 1 2 3',
                      b'SWITCH 1 1 0 1 2 3 18446744073709551616']:
            with self.assertRaises(OSError):
                self.exchange(reply)

    def test_reset(self):
        with tempfile.TemporaryDirectory() as d, patch.object(screen,'root',Path(d)), \
                patch.object(screen,'command',side_effect=['OFF',(1,0,0,4,2,3,1),(1,0,0,3,2,3,1)]):
            with self.assertRaisesRegex(OSError,'reset'):
                screen.record(None,1)
            self.assertNotIn('END OFF',next(Path(d).iterdir()).read_text())


if __name__ == '__main__':
    unittest.main()
