#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Test the ELF and baseline checks without executing ARM64 code."""
import gzip
import shutil
from pathlib import Path
import subprocess
import sys
import tempfile

audit = Path(__file__).resolve().parents[1] / "audit-runtime.py"
root, baseline = [Path(p).resolve() for p in sys.argv[1:]]


def check(directory, status, message, ramdisk=baseline):
    result = subprocess.run([sys.executable, audit, directory, ramdisk],
                            capture_output=True, text=True)
    assert result.returncode == status, result.stderr
    assert message in result.stdout + result.stderr, result.stdout


if not __debug__:
    raise RuntimeError("Enable assertions")
check(root, 2, "BLOCKED missing from initramfs: /bin/lab-gpu")
with tempfile.TemporaryDirectory() as work:
    stage = Path(work)
    (stage / "bin").mkdir()
    (stage / "usr/lib/gbm").mkdir(parents=True)
    for lib in (root / "usr/lib").glob("*.so*"):
        (stage / "usr/lib" / lib.name).symlink_to(lib)
    client = stage / "bin/lab-gpu"
    client.symlink_to(root / "bin/lab-gpu")
    check(stage, 1, "dri_gbm.so")
    (stage / "usr/lib/gbm/dri_gbm.so").symlink_to(root / "usr/lib/gbm/dri_gbm.so")
    client.unlink()
    client.symlink_to(sys.executable)
    check(stage, 1, "AArch64")
    client.unlink()
    subprocess.run(["aarch64-linux-gnu-gcc", "-x", "c", "-", "-o", client,
                    "-Wl,-rpath,/tmp/invalid"], input=b"int main(void){return 0;}", check=True)
    check(stage, 1, "unexpected embedded loader path")
    subprocess.run(["aarch64-linux-gnu-gcc", "-x", "c", "-", "-o", client,
                    "-Wl,--dynamic-linker=/wrong"], input=b"int main(void){return 0;}", check=True)
    check(stage, 1, "unexpected interpreter")
print("PASS baseline exclusion, absent GBM plugin, host ELF, embedded path, wrong loader")

# Build a disposable library-only fixture. No kernel, init or boot data.

with tempfile.TemporaryDirectory() as work:
    stage = Path(work)
    archive = stage / "fixture.gz"
    libraries = ["bin/lab-gpu", "usr/lib/gbm/dri_gbm.so"]
    libraries += ["usr/lib/" + name for name in (
        "libEGL.so.1", "libGLESv2.so.2", "libgbm.so.1", "libdrm.so.2",
        "libgallium-26.1.4.so", "libz.so.1")]
    system = ["lib/" + name for name in (
        "ld-linux-aarch64.so.1", "libc.so.6", "libm.so.6", "libgcc_s.so.1", "libstdc++.so.6")]
    for name in libraries + system:
        target = stage / name
        target.parent.mkdir(exist_ok=True, parents=True)
        origin = root if name in libraries else Path("/usr/aarch64-linux-gnu")
        shutil.copy(origin / name, target)

    def verify_archive(status, message, extra=()):
        paths = libraries + system + list(extra)
        packed = subprocess.run(["cpio", "--quiet", "-o", "-H", "newc"], cwd=stage,
                                input=("\n".join(paths) + "\n").encode(),
                                stdout=subprocess.PIPE, check=True).stdout
        archive.write_bytes(gzip.compress(packed, compresslevel=1, mtime=0))
        check(root, status, message, archive)

    verify_archive(0, "Staged runtime bytes match")
    verify_archive(1, "duplicate archive entry", ["bin/lab-gpu"])
    client = stage / "bin/lab-gpu"
    client.chmod(0o644)
    verify_archive(1, "not executable")
    client.chmod(0o755)
    library = stage / "usr/lib/libz.so.1"
    with library.open("r+b") as f:
        first = f.read(1)[0]
        f.seek(0)
        f.write(bytes([first ^ 1]))
    verify_archive(1, "archive digest mismatch: /usr/lib/libz.so.1")
    library.unlink()
    library.symlink_to("libdrm.so.2")
    verify_archive(1, "expected standalone regular file")
print("PASS exact 13-file fixture, duplicate, non-executable, one-byte change and symlink")
