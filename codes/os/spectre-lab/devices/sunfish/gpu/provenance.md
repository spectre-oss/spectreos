# Sunfish #255 · Host provenance and archive checks

13 December 2026. Supplements the [T14 build record](gles.md).
No phone access or boot image assembly was used for these tests.

## #261 · What supplied the cross compiler and system libraries

The four Arch packages below have detached signatures matching
`8E1992167465DB5FB045557CB02854ED753E0F1F` in the installed Arch keyring.
The signer was absent from the local revocation list. The [checker](audit-toolchain.py)
pins the exact package digests, verifies the signatures and compares each
published PKGBUILD against the SHA-256 inside the package's .BUILDINFO.
It reads the recipes as data. A modified recipe failed the comparison.

| Arch recipe | Build from upstream source | Regular files and hard links checked |
| --- | --- | ---: |
| [binutils 2.47-1](https://gitlab.archlinux.org/archlinux/packaging/packages/aarch64-linux-gnu-binutils/-/raw/2.47-1/PKGBUILD) | GNU binutils 2.47, configure for aarch64-linux-gnu with GNU assembler and linker, then make and staged install. | 414 |
| [GCC 16.2.0-1](https://gitlab.archlinux.org/archlinux/packaging/packages/aarch64-linux-gnu-gcc/-/raw/16.2.0-1/PKGBUILD) | GNU GCC 16.2.0 configured with the target sysroot, C, C++ and Fortran. Target library installation supplies libgcc_s and libstdc++. | 3,116 |
| [glibc 2.44-1](https://gitlab.archlinux.org/archlinux/packaging/packages/aarch64-linux-gnu-glibc/-/raw/2.44-1/PKGBUILD) | GNU libc 2.44 cross configure, make and install under the target root. Supplies the loader, libc and libm. | 778 |
| [Linux API headers 7.0-1](https://gitlab.archlinux.org/archlinux/packaging/packages/aarch64-linux-gnu-linux-api-headers/-/raw/7.0-1/PKGBUILD) | Linux 7.0 headers_install with ARCH=arm64. | 1,009 |

All 5,336 original toolchain manifest entries matched signed content,
including paths reached through symlinks. The first checker used Path.readlink
which normalized ./lib to lib. Switching to os.readlink preserved the literal
target of the signed lib64 symlink. No installed file changed.

For reproduction use Python 3.14 with zstd tar support, GnuPG, the Arch
keyring, the original /var/cache/pacman/pkg package and signature pairs,
and recipes saved as aarch64-linux-gnu-NAME.PKGBUILD in the audit directory.
From the repository root run

```bash
gpu=codes/os/spectre-lab/gpu
out=dist/os/spectre-lab/gpu255.6iA3WLK8
python3 "$gpu/audit-toolchain.py" "$out/provenance261" "$out/toolchain.sha256"
python3 "$gpu/tests/runtime.py" "$out/final/root" dist/os/spectre-lab/ssh/serial/lab.cpio.gz
```

These checks establish package integrity and identify published recipes.
They rely on the local keyring and host tools. Independent compiler and
sysroot rebuilds, a full license review of linked code and the candidate
source audit remain open. No distribution or hardware approval follows.

## #262 · Runtime archive verification

The previous archive check tested names only. The new checker reads one
gzip-compressed newc archive in memory without extracting anything. It
requires each staged file to appear as a standalone regular file whose
bytes match the selected host artifact, with executable permissions on the
client and loader. Duplicates, unsafe paths and non-directory parents fail.
This deliberately tests a layout with materialized libraries.

A disposable library-only fixture containing all 13 files passed. A duplicate
entry, missing execute bits, single changed byte and substituted symlink
each failed. The five earlier runtime checks passed as well. The actual
serial Lab archive still lacks all 13 files and returns exit 2. Its
original SHA-256 manifest is intact. No ARM executable ran.

Private evidence is under dist/os/spectre-lab/gpu255.6iA3WLK8/provenance261.
The build, device identity checks, renderer controls and archive checks
are host evidence only. #52, #249 and #253 remain unresolved.
