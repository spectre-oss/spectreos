#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Build the Pixel 4a ABL-facing SDMMAGPIE DTB from pinned public source.

The source checkout is an explicit input. No factory DTB or phone access is
used. The expected hash is a regression check for the observed stock layout.
"""

import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import tempfile


SOURCE_COMMIT = "4d19a21e7fa70d511e3edc9825b52f0472983a19"
EXPECTED_SHA256 = "461d4310c4e71a81c209060d8e8c17a5443a29a56c44506b5211d50e0c9bdd34"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-tree", type=Path, required=True)
    parser.add_argument("--dtc", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    root = args.source_tree.resolve()
    dtc = args.dtc.resolve()
    output = args.output.resolve()
    if not shutil.which("cpp") or not shutil.which("git") or not dtc.is_file():
        parser.error("cpp, git, and the specified dtc are required")
    commit = subprocess.check_output(["git", "-C", str(root), "rev-parse", "HEAD"],
                                     text=True).strip()
    if commit != SOURCE_COMMIT:
        parser.error(f"source commit {commit} differs from pinned {SOURCE_COMMIT}")
    source = root / "arch/arm64/boot/dts/google/qcom-base/sdmmagpie.dts"
    if not source.is_file():
        parser.error("sparse checkout lacks SDMMAGPIE source")
    includes = ["include", "include/uapi/linux",
                "arch/arm64/boot/dts/google/qcom-base",
                "arch/arm64/boot/dts/google", "arch/arm64/boot/dts/qcom"]
    with tempfile.TemporaryDirectory(prefix="sunfish-source-dtb-") as temp:
        preprocessed = Path(temp) / "sdmmagpie.pre.dts"
        with preprocessed.open("wb") as stream:
            subprocess.run(["cpp", "-nostdinc",
                            *(part for directory in includes for part in ("-I", directory)),
                            "-undef", "-D__DTS__", "-x", "assembler-with-cpp",
                            str(source.relative_to(root))], cwd=root, stdout=stream, check=True)
        output.parent.mkdir(parents=True, exist_ok=True)
        result = subprocess.run([str(dtc), "-@", "-H", "both", "-I", "dts",
                                 "-O", "dtb", "-o", str(output), str(preprocessed)],
                                cwd=root, capture_output=True, text=True)
        if result.returncode:
            parser.exit(result.returncode, result.stderr)
    digest = hashlib.sha256(output.read_bytes()).hexdigest()
    if digest != EXPECTED_SHA256:
        output.unlink()
        parser.error(f"source-built DTB hash {digest} differs from the verified layout")
    print(f"source commit: {commit}")
    print(f"DTB: {output} ({output.stat().st_size} bytes)")
    print(f"sha256: {digest}")


if __name__ == "__main__":
    main()
