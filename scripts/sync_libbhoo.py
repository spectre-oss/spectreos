#!/usr/bin/env python3
"""Sync the crates.io ``libbhoo`` dependency across SpectreOS consumer crates.

Python 3.11+, Git and Cargo only.
Run after ``publish-libbhoo`` publishes a new ``libbhoo`` version to crates.io so every
app and harness manifest/lockfile stays on the latest released crate version.

  sync_libbhoo.py --version X.Y.Z [--dry-run | --write] [--push] ...
"""

import argparse
import json
import os
import re
import sys
import time
import tomllib
import urllib.error
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import components as registry  # noqa: E402
import release  # noqa: E402
from release import ReleaseError  # noqa: E402

CRATES_IO_INDEX_URL = "https://index.crates.io/li/bb/libbhoo"
USER_AGENT = "spectreos-release-ci (https://github.com/spectre-oss/spectreos)"


# --------------------------------------------------------------------------- crates.io


def index_contains_version(text, version):
    """Return True if the crates.io sparse index body lists an unyanked `version`."""
    for line in text.splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            entry = json.loads(line)
        except json.JSONDecodeError:
            continue
        if entry.get("vers") == version and not entry.get("yanked", False):
            return True
    return False


def wait_for_crates_io(version, *, timeout=120, interval=5,
                       index_url=CRATES_IO_INDEX_URL, opener=None, sleep=time.sleep):
    """Poll the crates.io sparse index until `libbhoo` `version` is available."""
    release.version_tuple(version)
    if timeout <= 0:
        return
    fetch = opener or urllib.request.urlopen
    deadline = time.monotonic() + timeout
    while True:
        req = urllib.request.Request(index_url, headers={"User-Agent": USER_AGENT})
        try:
            with fetch(req, timeout=15) as resp:
                body = resp.read().decode("utf-8", errors="replace")
            if index_contains_version(body, version):
                return
        except (urllib.error.URLError, TimeoutError, OSError):
            pass
        if time.monotonic() >= deadline:
            raise ReleaseError(f"libbhoo {version} did not appear in crates.io index within {timeout}s")
        sleep(min(interval, max(0.0, deadline - time.monotonic())))


# --------------------------------------------------------------------------- manifests


def _find_libbhoo_dep_key(parsed):
    deps = parsed.get("dependencies", {})
    for key, spec in deps.items():
        if key == "libbhoo":
            return key, spec
        if isinstance(spec, dict) and spec.get("package") == "libbhoo":
            return key, spec
    return None, None


def replace_libbhoo_dep_version(text, version):
    """Update the crates.io `libbhoo` dependency version in a Cargo.toml string.

    Returns `(updated_text, changed)`. Never downgrades an already-newer version.
    """
    target = release.version_tuple(version)
    parsed = tomllib.loads(text)
    key, spec = _find_libbhoo_dep_key(parsed)
    if key is None:
        raise ReleaseError("Manifest does not declare a libbhoo dependency")
    if isinstance(spec, dict) and "path" in spec:
        raise ReleaseError("Manifest uses a path dependency for libbhoo instead of a version")
    current_str = spec if isinstance(spec, str) else spec.get("version")
    if not current_str:
        raise ReleaseError("Manifest libbhoo dependency has no version field")
    # Strip optional leading caret/equals comparator when comparing versions.
    bare = current_str.lstrip("^=~<> ").strip()
    if registry.VERSION.fullmatch(bare) and release.version_tuple(bare) >= target:
        return text, False

    section_re = re.compile(r"(^\[dependencies\]\s*\n)(.*?)(?=^\[|\Z)", re.MULTILINE | re.DOTALL)
    matches = list(section_re.finditer(text))
    if len(matches) != 1:
        raise ReleaseError("Expected one [dependencies] section")
    match = matches[0]
    body = match[2]

    if isinstance(spec, str):
        line_re = re.compile(rf'(?m)^({re.escape(key)}\s*=\s*")[^"\n]+(")')
        new_body, count = line_re.subn(rf'\g<1>{version}\g<2>', body)
    else:
        line_re = re.compile(
            rf'(?m)^({re.escape(key)}\s*=\s*\{{[^\n]*\bversion\s*=\s*")[^"\n]+("[^\n]*\}})'
        )
        new_body, count = line_re.subn(rf'\g<1>{version}\g<2>', body)
    if count != 1:
        raise ReleaseError(f"Expected one inline {key} dependency declaration in [dependencies]")

    updated = text[: match.start(2)] + new_body + text[match.end(2):]
    verified = tomllib.loads(updated)
    _, new_spec = _find_libbhoo_dep_key(verified)
    actual = new_spec if isinstance(new_spec, str) else new_spec.get("version")
    if actual != version:
        raise ReleaseError("Updated manifest did not resolve to the expected libbhoo version")
    return updated, updated != text


# --------------------------------------------------------------------------- sync


def sync_subject(version):
    return f"chore(deps): update libbhoo to {version} [skip ci]"


def _lock_path_for(manifest):
    return (Path(manifest).parent / "Cargo.lock").as_posix()


def _apply_and_commit(root, version, consumers, identity, *, sign=False,
                      skip_cargo_update=False, verify=True):
    head = release.git(root, "rev-parse", "HEAD").strip()
    originals = {}
    planned_manifests = {}
    for manifest in consumers:
        text = release.read_file(root, manifest)
        updated, changed = replace_libbhoo_dep_version(text, version)
        if changed:
            originals[manifest] = text
            planned_manifests[manifest] = updated
            lock = _lock_path_for(manifest)
            if (root / lock).is_file():
                originals[lock] = release.read_file(root, lock)

    if not planned_manifests:
        return head, []

    index = Path(release.git(root, "rev-parse", "--path-format=absolute", "--git-path", "index").strip())
    index_before = index.read_bytes() if index.exists() else None
    committed = None
    try:
        for manifest, text in planned_manifests.items():
            release.atomic_write(root / manifest, text)
        if not skip_cargo_update:
            for manifest in planned_manifests:
                release.run(root, [
                    "cargo", "metadata", "--format-version", "1",
                    "--manifest-path", str(root / manifest),
                ])
                release.cargo_package_versions(root, manifest)
        if verify:
            release.verify_versions(root, cargo=not skip_cargo_update)

        changed_files = [
            path for path, old_text in originals.items()
            if (root / path).read_text(encoding="utf-8") != old_text
        ]
        if not changed_files:
            return head, []

        if release.git(root, "rev-parse", "HEAD").strip() != head:
            raise ReleaseError("HEAD changed during libbhoo consumer sync")
        release.git(root, "add", "--", *changed_files)
        subject = sync_subject(version)
        tree = release.git(root, "write-tree").strip()
        commit_args = ["-c", f"commit.gpgsign={'true' if sign else 'false'}", "commit-tree",
                       tree, "-p", head, "-m", subject]
        if sign:
            commit_args.append("-S")
        candidate = release.git(root, *commit_args, env=identity).strip()
        release.git(root, "update-ref", "refs/heads/main", candidate, head)
        committed = candidate
        return committed, sorted(changed_files)
    except BaseException:
        if committed:
            release.git_ok(root, "update-ref", "refs/heads/main", head, committed)
        for path, old_text in originals.items():
            release.atomic_write(root / path, old_text)
        if index_before is not None:
            index.write_bytes(index_before)
        elif index.exists():
            index.unlink()
        raise


def sync_libbhoo(root, version, *, write=False, push=False, sign=False,
                 name="SpectreOS-CI", email="ci@spectreos.invalid",
                 wait_seconds=120, wait_interval=5, consumers=None,
                 skip_cargo_update=False, verify=True, max_push_retries=3,
                 opener=None, sleep=time.sleep):
    release.version_tuple(version)
    identity = release.identity_env(name, email)
    if push and not write:
        raise ReleaseError("--push requires --write")
    if write and os.environ.get("GITHUB_EVENT_NAME", "") in release.GITHUB_EVENT_BLOCKED:
        raise ReleaseError("sync writes cannot run for a pull request")

    targets = tuple(registry.LIBBHOO_CONSUMERS if consumers is None else consumers)
    if not write:
        planned = []
        for manifest in targets:
            text = release.read_file(root, manifest)
            _, changed = replace_libbhoo_dep_version(text, version)
            if changed:
                planned.append(manifest)
        return {
            "version": version,
            "dry_run": True,
            "updated": bool(planned),
            "files": sorted(planned),
            "sha": release.git(root, "rev-parse", "HEAD").strip(),
        }

    if release.git(root, "status", "--porcelain", "--untracked-files=normal").strip():
        raise ReleaseError("Sync requires a clean worktree and index")
    if release.git(root, "branch", "--show-current").strip() != "main":
        raise ReleaseError("Sync writes are allowed only on main")

    if wait_seconds > 0 and not skip_cargo_update:
        wait_for_crates_io(version, timeout=wait_seconds, interval=wait_interval,
                           opener=opener, sleep=sleep)

    with release.release_lock(root):
        attempts = max(1, max_push_retries if push else 1)
        for attempt in range(attempts):
            if release.git(root, "status", "--porcelain", "--untracked-files=normal").strip():
                raise ReleaseError("Sync requires a clean worktree and index")
            sha, files = _apply_and_commit(
                root, version, targets, identity, sign=sign,
                skip_cargo_update=skip_cargo_update, verify=verify,
            )
            if not files:
                return {"version": version, "dry_run": False, "updated": False, "files": [], "sha": sha}
            if not push:
                return {"version": version, "dry_run": False, "updated": True, "files": files, "sha": sha}
            try:
                release.git(root, "push", "origin", f"{sha}:refs/heads/main")
                return {"version": version, "dry_run": False, "updated": True, "files": files, "sha": sha}
            except ReleaseError:
                if attempt + 1 >= attempts:
                    raise
                release.git(root, "fetch", "origin", "main")
                release.git(root, "reset", "--hard", "origin/main")
        raise ReleaseError("Failed to push libbhoo consumer sync")


# --------------------------------------------------------------------------- CLI


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--repo", type=Path, default=Path.cwd())
    parser.add_argument("--version", required=True, help="Published libbhoo MAJOR.MINOR.PATCH version")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true", help="report manifests needing update without writing")
    mode.add_argument("--write", action="store_true", help="update manifests and lockfiles and commit on main")
    parser.add_argument("--push", action="store_true", help="push the sync commit to origin/main")
    parser.add_argument("--sign", action="store_true", help="GPG-sign the sync commit")
    parser.add_argument("--wait-seconds", type=int, default=120,
                        help="seconds to wait for libbhoo on crates.io index (0 to skip)")
    parser.add_argument("--name", default="SpectreOS-CI")
    parser.add_argument("--email", default="ci@spectreos.invalid")
    args = parser.parse_args(argv)
    try:
        result = sync_libbhoo(
            release.resolve_root(args.repo),
            args.version,
            write=args.write,
            push=args.push,
            sign=args.sign,
            name=args.name,
            email=args.email,
            wait_seconds=args.wait_seconds,
        )
        print(json.dumps(result, indent=2))
        return 0
    except (ReleaseError, OSError, ValueError, KeyError) as exc:
        message = str(exc) if isinstance(exc, ReleaseError) else type(exc).__name__
        print(f"sync-libbhoo: {message}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
