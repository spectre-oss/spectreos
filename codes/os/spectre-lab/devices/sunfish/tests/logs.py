"""Simulate kernel records, abrupt loss and explicit timeout on the host."""
import runpy
import sys
import tempfile
import unittest
from unittest.mock import Mock
from pathlib import Path

logs = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scripts/lab-logs"))


class Logs(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / "kernel.kmsg"

    def test_wait(self):
        find = Mock(side_effect=[SystemExit("no Lab"), ("ttyACM1", "1-7")])
        self.assertEqual(logs["wait_device"](find, "1-7", 2), ("ttyACM1", "1-7"))
        self.assertEqual(find.call_count, 2)
        with self.assertRaises(SystemExit):
            logs["wait_device"](Mock(side_effect=SystemExit("ambiguous")), None, 0)

    def test_disconnect(self):
        data = (b"Lab uptime 50.23 320.00\n4,998,203,-;WARNING: fixture\n"
                b"3,1001,204,-;Oops: simulated\n"
                b"0,1002,205,-;Kernel panic - not syncing: simulated\n")
        client = [sys.executable, "-c", f"import os; os.write(1,{data!r}); os._exit(1)"]
        self.assertEqual(logs["stream"](client, self.path, 5), "stream-ended")
        self.assertEqual(self.path.read_bytes(), data)
        self.assertEqual(logs["summary"](self.path), {
            "initial_uptime": 50.23, "records": 3, "missing": 2,
            "warnings": 1, "oops": 1, "panics": 1,
        })
        with self.assertRaises(FileExistsError):
            logs["stream"](client, self.path, 1)

    def test_timeout(self):
        client = [sys.executable, "-c", "import time; time.sleep(10)"]
        self.assertEqual(logs["stream"](client, self.path, 0.1), "timeout")
        self.assertEqual(logs["summary"](self.path)["panics"], 0)


if __name__ == "__main__":
    unittest.main()
