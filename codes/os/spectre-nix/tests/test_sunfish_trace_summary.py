# SPDX-License-Identifier: MIT
"""Test the Sunfish trace summarizer with synthetic tracefs and sysfs."""
import json
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest

FW = Path(__file__).resolve().parents[1] / "devices/pixel-4a/firmware"
build = runpy.run_path(str(FW / "nfc/build-ram-probe.py"))["build_trace_summary"]


class TraceSummaryTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(tmp.cleanup)
        cls.tool = Path(tmp.name) / "summary"
        build(cls.tool, "cc")

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        trace = self.root / "kernel/tracing"
        self.event = trace / "events/firmware_request/result/enable"
        self.event.parent.mkdir(parents=True)
        self.event.write_text("1\n")
        self.on = trace / "tracing_on"
        self.on.write_text("1\n")
        self.trace = trace / "trace"
        self.trace.write_text("# tracer: nop\n")
        self.stats = trace / "per_cpu/cpu0/stats"
        self.stats.parent.mkdir(parents=True)
        self.stats.write_text("overrun: 0\ncommit overrun: 0\ndropped events: 0\n")

    def report(self):
        output = subprocess.check_output([self.tool, self.root], text=True)
        self.assertNotIn("sensitive", output)
        self.assertLess(len(output), 4096)
        return output.splitlines()

    def test_inventory_and_private_names(self):
        inventory = json.loads((FW / "staged-inventory.json").read_text())
        results = [(name, category) for category, names in inventory.items() for name in names]
        results.append(("sensitive/path with spaces", "unlisted"))
        self.trace.write_text("".join(
            f"sensitive [000] 1.0: result: name={name} status=-2\n" for name, _ in results
        ) + "prefix: firmware_request:result: name=regulatory.db status=0\n")
        lines = self.report()
        self.assertIn("fw_trace=recorded", lines)
        self.assertEqual([x for x in lines if x.startswith("fw_result=")],
                         [f"fw_result={category},-2" for _, category in results] +
                         ["fw_result=regulatory_data,0"])

    def test_disabled_missing_and_empty(self):
        self.assertIn("fw_trace=empty", self.report())
        for path in [self.event, self.on, self.trace]:
            original = path.read_text()
            path.unlink()
            self.assertIn("fw_trace=unavailable", self.report())
            path.write_text(original)
        self.event.write_text("0\n")
        self.assertIn("fw_trace=unavailable", self.report())

    def test_overflow_missing_and_dropped(self):
        original = self.stats.read_text()
        second = self.stats.parent.parent / "cpu1/stats"
        second.parent.mkdir()
        for counter in ["overrun", "commit overrun", "dropped events"]:
            second.write_text(original.replace(counter + ": 0", counter + ": 1"))
            self.assertIn("fw_loss=1", self.report())
            self.assertIn("fw_trace=incomplete", self.report())
        second.write_text("overrun: 0\n")
        self.assertIn("fw_loss=-1", self.report())
        self.assertIn("fw_trace=incomplete", self.report())

    def test_bounded_and_malformed(self):
        self.trace.write_text("x: result: name=sensitive status=-2\n" * 51 +
                              "x: result: name=sensitive status=0 extra\n" +
                              "sensitive" * 400 + "\n")
        lines = self.report()
        self.assertEqual(lines.count("fw_result=unlisted,-2"), 48)
        for expected in ["fw_trace=incomplete", "fw_total=51", "fw_truncated=1", "fw_skipped=2"]:
            self.assertIn(expected, lines)

    def test_processors(self):
        self.assertIn("rproc=unavailable", self.report())
        base = self.root / "class/remoteproc"
        base.mkdir(parents=True)
        self.assertIn("rproc=none", self.report())
        for index, (addr, state, expected) in enumerate([
            ("62400000", "running", "adsp,running"),
            ("8300000", "crashed", "cdsp,crashed"),
            ("4080000", "offline", "modem,offline"),
            ("sensitive", "sensitive", "other,unknown"),
        ]):
            node = base / f"remoteproc{index}"
            (node / "device").mkdir(parents=True)
            (node / "device/of_node").symlink_to(f"../soc/remoteproc@{addr}")
            (node / "state").write_text(state + "\n")
            self.assertIn("rproc=" + expected, self.report())
