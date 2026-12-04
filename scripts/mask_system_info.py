#!/usr/bin/env python3
"""Mask or audit host-specific paths and hardware identifiers before publishing.

Uses only the Python standard library and discovers local host values at runtime
so no personal paths, usernames, hostnames, or hardware models are hardcoded.

Examples:
  python3 scripts/mask_system_info.py --mask trace.json -o trace.masked.json
  python3 scripts/mask_system_info.py --check --staged
  python3 scripts/mask_system_info.py --check --diff origin/main..HEAD
  python3 scripts/mask_system_info.py --check --commit-msg COMMIT_EDITMSG
"""

from __future__ import annotations

import argparse
import dataclasses
import getpass
import os
import re
import socket
import subprocess
import sys
from pathlib import Path

PLACEHOLDER_USERS = frozenset({"user", "runner", "ci", "example", "ubuntu", "nixos", "root"})

GENERIC_HOME_RE = re.compile(r"(/(?:home|Users)/)([A-Za-z0-9._-]+)")
GENERIC_RUN_USER_RE = re.compile(r"/run/user/\d+")
DRM_SYSFS_RE = re.compile(r"/sys/class/drm/card\d+/[A-Za-z0-9_./-]+")


@dataclasses.dataclass(frozen=True)
class HostFingerprint:
    home: str = ""
    user: str = ""
    hostname: str = ""
    cpu_model: str = ""
    gpu_models: tuple[str, ...] = ()


def detect_host() -> HostFingerprint:
    home = str(Path.home())
    try:
        user = os.environ.get("USER") or os.environ.get("LOGNAME") or getpass.getuser()
    except Exception:
        user = ""
    hostname = socket.gethostname().strip()

    cpu_model = ""
    cpuinfo = Path("/proc/cpuinfo")
    if cpuinfo.is_file():
        try:
            for line in cpuinfo.read_text(errors="ignore").splitlines():
                if line.lower().startswith("model name"):
                    _, _, value = line.partition(":")
                    cpu_model = value.strip()
                    break
        except OSError:
            pass

    gpu_models: list[str] = []
    try:
        proc = subprocess.run(
            ["lspci"],
            capture_output=True,
            text=True,
            timeout=2,
            check=False,
        )
        if proc.returncode == 0:
            for line in proc.stdout.splitlines():
                if any(k in line for k in ("VGA compatible controller:", "3D controller:", "Display controller:")):
                    _, _, desc = line.partition(": ")
                    desc = desc.strip()
                    if desc and desc not in gpu_models:
                        gpu_models.append(desc)
    except (OSError, subprocess.SubprocessError):
        pass

    return HostFingerprint(
        home=home,
        user=user,
        hostname=hostname,
        cpu_model=cpu_model,
        gpu_models=tuple(gpu_models),
    )


def mask_text(text: str, host: HostFingerprint, *, mask_gl_fields: bool = True) -> str:
    out = text
    if host.home and len(host.home) > 1:
        out = out.replace(host.home, "<HOME>")

    def _mask_home(match: re.Match[str]) -> str:
        prefix, user = match.group(1), match.group(2)
        if user.lower() in PLACEHOLDER_USERS:
            return match.group(0)
        return f"{prefix}<USER>"

    out = GENERIC_HOME_RE.sub(_mask_home, out)
    out = GENERIC_RUN_USER_RE.sub("/run/user/<UID>", out)
    out = DRM_SYSFS_RE.sub("/sys/class/drm/<CARD>/<ATTR>", out)

    if host.cpu_model:
        out = out.replace(host.cpu_model, "<CPU>")
    for gpu in host.gpu_models:
        out = out.replace(gpu, "<GPU>")
    if host.hostname and len(host.hostname) >= 3 and host.hostname.lower() != "localhost":
        out = re.sub(rf"\b{re.escape(host.hostname)}\b", "<HOST>", out)

    if mask_gl_fields:
        out = re.sub(r'("gl_renderer"\s*:\s*")[^"]*(")', r"\1<GL_RENDERER>\2", out)
        out = re.sub(r'("gl_version"\s*:\s*")[^"]*(")', r"\1<GL_VERSION>\2", out)

    return out


def find_leaks(text: str, host: HostFingerprint, *, source: str = "<input>") -> list[str]:
    findings: list[str] = []
    for lineno, line in enumerate(text.splitlines(), start=1):
        if host.home and len(host.home) > 1 and host.home in line:
            findings.append(f"{source}:{lineno}: local home directory path detected")
        for match in GENERIC_HOME_RE.finditer(line):
            user = match.group(2)
            if user.lower() not in PLACEHOLDER_USERS:
                findings.append(f"{source}:{lineno}: user home path detected ({match.group(1)}<USER>)")
        if GENERIC_RUN_USER_RE.search(line):
            findings.append(f"{source}:{lineno}: runtime user directory path detected")
        if DRM_SYSFS_RE.search(line):
            findings.append(f"{source}:{lineno}: hardware-specific DRM sysfs path detected")
        if host.cpu_model and host.cpu_model in line:
            findings.append(f"{source}:{lineno}: local CPU model string detected")
        for gpu in host.gpu_models:
            if gpu and gpu in line:
                findings.append(f"{source}:{lineno}: local GPU model string detected")
        if (
            host.hostname
            and len(host.hostname) >= 4
            and host.hostname.lower() != "localhost"
            and re.search(rf"\b{re.escape(host.hostname)}\b", line)
        ):
            findings.append(f"{source}:{lineno}: local hostname detected")
    return findings


def added_lines_from_diff(diff_text: str) -> list[tuple[str, int, str]]:
    results: list[tuple[str, int, str]] = []
    current_file = "<diff>"
    current_line = 0
    for line in diff_text.splitlines():
        if line.startswith("+++ b/"):
            current_file = line[6:]
        elif line.startswith("@@ "):
            match = re.search(r"\+(\d+)", line)
            current_line = int(match.group(1)) if match else 0
        elif line.startswith("+") and not line.startswith("+++"):
            results.append((current_file, current_line, line[1:]))
            current_line += 1
        elif not line.startswith("-"):
            current_line += 1
    return results


def audit_diff(diff_text: str, host: HostFingerprint) -> list[str]:
    findings: list[str] = []
    for filename, lineno, content in added_lines_from_diff(diff_text):
        for issue in find_leaks(content, host, source=filename):
            findings.append(issue.replace(f"{filename}:1:", f"{filename}:{lineno}:", 1))
    return findings


def git_diff(args: list[str], cwd: Path) -> str:
    proc = subprocess.run(
        ["git", "diff", "--unified=0", *args],
        cwd=cwd,
        capture_output=True,
        text=True,
        check=True,
    )
    return proc.stdout


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Mask or audit host-specific paths and hardware strings."
    )
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--mask", nargs="?", const="-", metavar="FILE", help="Mask a file or stdin ('-')")
    mode.add_argument("--check", action="store_true", help="Audit files, git diffs, or commit messages")
    parser.add_argument("-o", "--output", type=Path, help="Output file path for --mask")
    parser.add_argument("--staged", action="store_true", help="Audit staged git diff (--check)")
    parser.add_argument("--diff", dest="diff_range", help="Audit git diff range, e.g. origin/main..HEAD")
    parser.add_argument("--commit-msg", type=Path, help="Audit a commit message file")
    parser.add_argument("--repo", type=Path, default=Path.cwd(), help="Git repository root for --check")
    parser.add_argument("paths", nargs="*", type=Path, help="Additional files to audit with --check")
    args = parser.parse_args(argv)

    host = detect_host()

    if args.mask is not None:
        raw = sys.stdin.read() if args.mask == "-" else Path(args.mask).read_text(encoding="utf-8")
        masked = mask_text(raw, host)
        if args.output:
            args.output.write_text(masked, encoding="utf-8")
        else:
            sys.stdout.write(masked)
        return 0

    findings: list[str] = []
    if args.staged:
        findings.extend(audit_diff(git_diff(["--cached"], args.repo), host))
    if args.diff_range:
        findings.extend(audit_diff(git_diff([args.diff_range], args.repo), host))
    if args.commit_msg:
        findings.extend(find_leaks(args.commit_msg.read_text(encoding="utf-8"), host, source=str(args.commit_msg)))
    for path in args.paths:
        findings.extend(find_leaks(path.read_text(encoding="utf-8", errors="ignore"), host, source=str(path)))

    if findings:
        for item in findings:
            print(f"LEAK: {item}", file=sys.stderr)
        return 1
    print("OK: no host-specific paths or hardware identifiers detected")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
