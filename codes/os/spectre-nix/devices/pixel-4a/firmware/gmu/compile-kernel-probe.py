#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Compile an isolated KGSL probe with flags from a matching Android build."""

import argparse
from pathlib import Path
import shlex
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="isolated kernel source checkout")
    parser.add_argument("headers", type=Path, help="existing matching kernel output")
    parser.add_argument("output", type=Path, help="destination object")
    args = parser.parse_args()
    command_file = args.headers / "drivers/gpu/msm/.adreno_a6xx_gmu.o.cmd"
    first = command_file.read_text().splitlines()[0]
    if ":=" not in first:
        parser.error("missing compiler command")
    original = shlex.split(first.split(":=", 1)[1])
    expected_source = "drivers/gpu/msm/adreno_a6xx_gmu.c"
    source_path = str(args.source.resolve() / expected_source)
    old_source = original[-1]
    if not old_source.endswith(expected_source) or original[-4:-2] != ["-c", "-o"]:
        parser.error("unexpected kernel compiler command")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    flags = []
    for arg in original:
        if arg == old_source:
            arg = source_path
        elif arg.startswith("-Wp,-MD,"):
            arg = "-Wp,-MD," + str(args.output) + ".d"
        elif arg.startswith(str(Path(old_source).parents[3])):
            arg = arg.replace(str(Path(old_source).parents[3]), str(args.source.resolve()), 1)
        flags.append(arg)
    flags[0] = "/home/spectre/sunfish-modem-research/private/clang-r416183b/bin/clang"
    flags[-2] = str(args.output.resolve())
    subprocess.run(flags, cwd=args.headers, check=True)


if __name__ == "__main__":
    main()
