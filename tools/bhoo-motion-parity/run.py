"""Run the ten MotionLayout frame comparisons and retain the evidence."""
from pathlib import Path
import subprocess
import sys
import tempfile

from build_bhoo import render
from run_waydroid import capture

HERE = Path(__file__).resolve().parent

if __name__ == "__main__":
    output = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else HERE.parents[1] / "context/motion-parity"
    capture(output)
    with tempfile.TemporaryDirectory(prefix="bhoo-motion-parity-rust-") as work:
        render(Path(work), output / "bhoo.png")
    raise SystemExit(subprocess.run(["node", HERE / "compare.mjs", output]).returncode)
