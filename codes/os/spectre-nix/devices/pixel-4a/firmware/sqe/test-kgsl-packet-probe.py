#!/usr/bin/env python3
"""Run the KGSL-shaped SQE packet dispatcher in Mesa's QRisc emulator."""

import argparse
import json
from pathlib import Path
import resource
import shlex
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mesa_build", type=Path)
    args = parser.parse_args()
    build = args.mesa_build.resolve()
    here = Path(__file__).resolve().parent
    target = "src/freedreno/qrisc/qrisc-disasm"
    entries = json.loads((build / "compile_commands.json").read_text())
    compile_entry, = [e for e in entries if e["file"].endswith("/qrisc/disasm.c")]
    commands = subprocess.check_output(["ninja", "-C", str(build), "-t", "commands", target], text=True)
    link, = [shlex.split(line) for line in commands.splitlines() if f" -o {target} " in line]

    with tempfile.TemporaryDirectory(prefix="sqe-kgsl-") as directory:
        out = Path(directory)
        obj = out / "probe.o"
        exe = out / "probe"
        image = out / "kgsl.fw"
        mainline_image = out / "mainline.fw"
        lock_image = out / "kgsl-lock.fw"
        reglist_image = out / "kgsl-reglist.fw"
        ib_image = out / "ib-control.fw"
        subprocess.run([build / "src/freedreno/qrisc/qrisc-asm", here / "kgsl-packet-probe.asm", image], check=True)
        subprocess.run([build / "src/freedreno/qrisc/qrisc-asm", here / "mainline-packet-probe.asm", mainline_image], check=True)
        subprocess.run([build / "src/freedreno/qrisc/qrisc-asm", here / "kgsl-lock-probe.asm", lock_image], check=True)
        subprocess.run([build / "src/freedreno/qrisc/qrisc-asm", here / "kgsl-reglist-probe.asm", reglist_image], check=True)
        subprocess.run([build / "src/freedreno/qrisc/qrisc-asm", here / "ib-control-probe.asm", ib_image], check=True)
        compile_command = shlex.split(compile_entry["command"])
        for flag, value in {
            "-o": obj, "-MQ": obj, "-MF": out / "probe.d",
            "-c": here / "check-kgsl-packet-probe.c",
        }.items():
            if flag in compile_command:
                compile_command[compile_command.index(flag) + 1] = str(value)
        subprocess.run(compile_command, cwd=compile_entry["directory"], check=True)
        link[link.index("-o") + 1] = str(exe)
        link = [str(obj) if a.endswith("/disasm.c.o") else a for a in link
                if not a.endswith("/emu-ui.c.o")]
        subprocess.run(link, cwd=build, check=True)
        # QRisc's interactive empty-FIFO path can print indefinitely. Cap
        # host-test output so a broken probe cannot fill the build disk.
        log = out / "probe.log"
        def limit_output():
            resource.setrlimit(resource.RLIMIT_FSIZE, (1024 * 1024, 1024 * 1024))
        with log.open("wb") as output:
            result = subprocess.run(
                [exe, image, mainline_image, lock_image, reglist_image, ib_image],
                stdout=output, stderr=subprocess.STDOUT, timeout=20,
                preexec_fn=limit_output,
            )
        transcript = log.read_text(errors="replace")
        if result.returncode:
            raise RuntimeError(
                f"SQE host probe exited {result.returncode}; last output:\n"
                + transcript[-8192:]
            )
        print(transcript, end="")


if __name__ == "__main__":
    main()
