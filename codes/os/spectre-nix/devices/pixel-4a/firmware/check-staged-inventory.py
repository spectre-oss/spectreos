#!/usr/bin/env python3
"""Compare a local Sunfish firmware staging tree with its filename inventory."""

import argparse
import json
from pathlib import Path
import sys


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path, help="directory containing qcom/, qca/, etc.")
    parser.add_argument("--current-stage", action="store_true",
                        help="check the current private extractor, excluding the public regulatory pair and removed haptics waveform")
    args = parser.parse_args()
    manifest = json.loads((Path(__file__).with_name("staged-inventory.json")).read_text())
    groups = {name: paths for name, paths in manifest.items()
              if not (args.current_stage and name in ("regulatory_data", "haptics_waveform"))}
    names = [name for group in groups.values() for name in group]
    if len(names) != len(set(names)):
        parser.error("duplicate path in staged inventory")
    expected = set(names)
    if not args.stage.is_dir() or args.stage.is_symlink():
        parser.error(f"not a real staging directory: {args.stage}")
    actual = set()
    unreviewed = set()
    for path in args.stage.rglob("*"):
        rel = str(path.relative_to(args.stage))
        if path.is_symlink():
            unreviewed.add(rel)
        elif path.is_file():
            actual.add(rel)
        elif not path.is_dir():
            unreviewed.add(rel)
    missing = expected - actual
    extra = actual - expected
    for label, paths in (("missing", missing), ("unclassified", extra),
                         ("non-regular", unreviewed)):
        for path in sorted(paths):
            print(f"{label}: {path}", file=sys.stderr)
    print(f"classified {len(expected)} paths in {len(groups)} groups")
    return bool(missing or extra or unreviewed)


if __name__ == "__main__":
    sys.exit(main())
