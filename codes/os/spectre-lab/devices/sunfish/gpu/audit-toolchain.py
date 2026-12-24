#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Compare the #255 host toolchain with signed Arch archives and pinned recipes."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile

SIGNER = "8E1992167465DB5FB045557CB02854ED753E0F1F"
KEYS = Path("/usr/share/pacman/keyrings")
PACKAGES = {
    "binutils": ("2.47-1-x86_64", "db7e7e0829ff5c97b2d5e746dc1218d4ac8e11229b9eeae7b667b48be1260170"),
    "gcc": ("16.2.0-1-x86_64", "42b36d84981317c102d649ec80b6e6a45aef6da5291c90ac1c01ef331665c602"),
    "glibc": ("2.44-1-any", "e897101616a45e8a4c72e3f0349eb14bd8f1422a86af504d6f0eb846c32c3d65"),
    "linux-api-headers": ("7.0-1-any", "721307e67978f51c2b25a7401731bf8129e50c2f19e2bf7ab34e71c1e5fcdfde"),
}


def digest(path):
    with path.open("rb") as src:
        return hashlib.file_digest(src, "sha256").hexdigest()


def verify(archive, recipe, keyring, expected):
    if digest(archive) != expected:
        raise ValueError(f"archive digest mismatch: {archive}")
    status = subprocess.check_output(
        ["gpgv", "--keyring", keyring, "--status-fd", "1", str(archive)+".sig", archive],
        text=True)
    if f"[GNUPG:] VALIDSIG {SIGNER} " not in status:
        raise ValueError("unexpected signer")
    files = {}
    links = {}
    checked_recipe = False
    with tarfile.open(archive, "r|zst") as package:
        for item in package:
            if item.name == ".BUILDINFO":
                info = package.extractfile(item).read().decode().splitlines()
                if info.count("pkgbuild_sha256sum = " + digest(recipe)) != 1:
                    raise ValueError("recipe digest mismatch")
                checked_recipe = True
            if not item.name.startswith("usr/") or item.isdir():
                continue
            path = Path("/") / item.name
            if item.issym():
                if os.readlink(path) != item.linkname:
                    raise ValueError(f"changed symlink: {path}")
            elif item.islnk():
                links[path] = Path("/") / item.linkname
            elif item.isfile():
                files[path] = hashlib.file_digest(package.extractfile(item), "sha256").hexdigest()
            else:
                raise ValueError(f"unexpected archive entry: {path}")
    if not checked_recipe:
        raise ValueError("missing recipe binding")
    for path, target in links.items():
        files[path] = files[target]
    for path, want in files.items():
        if path.is_symlink() or digest(path) != want:
            raise ValueError(f"installed file mismatch: {path}")
    print(archive.name, len(files), "regular files and hard links verified", digest(recipe))
    return files


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("recipes", type=Path)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("--cache", type=Path, default=Path("/var/cache/pacman/pkg"))
    args = parser.parse_args()
    if SIGNER in (KEYS / "archlinux-revoked").read_text():
        raise ValueError("revoked signer")
    if digest(args.manifest) != "e375c7a6a6525ed28d6eb906381956d4bc12723a7787f8abaa5a93e4ea9f3393":
        raise ValueError("unexpected #255 toolchain manifest")
    files = {}
    with tempfile.TemporaryDirectory() as tmp:
        keyring = Path(tmp) / "keys.gpg"
        with keyring.open("wb") as out:
            subprocess.run(["gpg", "--no-options", "--homedir", tmp, "--batch", "--dearmor"],
                           input=(KEYS / "archlinux.gpg").read_bytes(), stdout=out, check=True)
        for name, (release, sha) in PACKAGES.items():
            base = "aarch64-linux-gnu-" + name
            archive = args.cache / f"{base}-{release}.pkg.tar.zst"
            files.update(verify(archive, args.recipes / (base + ".PKGBUILD"), keyring, sha))
    lines = args.manifest.read_text().splitlines()
    for line in lines:
        want, name = line.split("  ", 1)
        if files.get(Path(name).resolve(strict=True)) != want:
            raise ValueError(f"manifest file outside verified set: {name}")
    print(len(lines), "build manifest entries matched")


if __name__ == "__main__":
    main()
