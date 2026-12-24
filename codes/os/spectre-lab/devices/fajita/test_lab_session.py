# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the orchestration without opening USB or starting Fastboot."""
from contextlib import redirect_stdout, redirect_stderr
from importlib.util import module_from_spec, spec_from_file_location
from io import StringIO
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = spec_from_file_location('session', Path(__file__).with_name('lab-session.py'))
session = module_from_spec(spec)
spec.loader.exec_module(session)


class Cycle(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        session.private = Path(tmp.name)
        (session.private/'serial').write_text('recorded')
        self.folder = session.private/'input.a1234567'
        self.folder.mkdir()
        (self.folder/'recovery').write_text('verified')
        self.proc = self.enterContext(patch.object(session, 'subprocess'))
        self.child = self.proc.Popen.return_value.__enter__.return_value
        self.child.stdout = [str(self.folder)+'\n']
        self.child.wait.return_value = 0
        self.enterContext(redirect_stdout(StringIO()))
        self.enterContext(redirect_stderr(StringIO()))

    def boot_count(self):
        return sum(c.args[0]==['bash','input-trial.sh','--screen']
                   for c in self.proc.run.call_args_list)

    def test_from_screen(self):
        fb='recorded fastboot\n'
        self.proc.check_output.side_effect=['','OFF','FASTBOOT',fb,fb,fb,'OFF']
        self.assertEqual(session.run('contacts'),0)
        self.assertEqual(self.boot_count(),1)
        self.assertEqual(self.proc.Popen.call_args.args[0],['bash','input-trial.sh','--contacts'])

    def test_already_parked(self):
        self.proc.check_output.side_effect=['','OFF','OFF']
        self.assertEqual(session.run('park'),0)
        self.assertEqual(self.boot_count(),0)

    def test_failed_result_survives_parking(self):
        self.child.wait.return_value=7
        self.proc.check_output.side_effect=['recorded fastboot']*3+['OFF']
        self.assertEqual(session.run('wake'),7)
        self.assertEqual(self.boot_count(),1)

    def test_missing_recovery(self):
        (self.folder/'recovery').unlink()
        self.proc.check_output.return_value='recorded fastboot'
        with self.assertRaises(RuntimeError):
            session.run('slider')
        self.assertEqual(self.boot_count(),0)

    def test_wrong_device(self):
        self.proc.check_output.return_value='other fastboot'
        with self.assertRaises(RuntimeError):
            session.run('input')
        self.proc.Popen.assert_not_called()
        self.assertEqual(self.boot_count(),0)

    def test_extra_device(self):
        self.proc.check_output.return_value='recorded fastboot\nother fastboot'
        with self.assertRaises(RuntimeError):
            session.run('park')
        self.assertEqual(self.boot_count(),0)

    def test_unconfirmed_blank(self):
        self.proc.check_output.side_effect=['recorded fastboot','ON']
        with self.assertRaises(RuntimeError):
            session.run('park')

    def test_bad_preflight(self):
        self.proc.run.side_effect=OSError('bad manifest')
        with self.assertRaises(OSError):
            session.run('contacts')
        self.proc.check_output.assert_not_called()

    def test_combined(self):
        folder = self.folder.with_name('uboot.a1234567')
        self.folder.rename(folder)
        self.child.stdout = [str(folder)+'\n']
        self.proc.check_output.side_effect=['recorded fastboot']*3+['OFF']
        self.proc.run.return_value.returncode=3
        self.assertEqual(session.run('combined'),3)
        self.assertIn('verify_combined.py',self.proc.run.call_args_list[2].args[0])
        self.assertEqual(self.boot_count(),1)


if __name__ == '__main__':
    unittest.main()
