# Packaged Shiraz Android APK compatibility runtime for SpectreOS (ARM64).
# Combines:
# 1. Native ARM64 Rust daemon/CLI/sandbox binaries (`shiraz-daemon`, `shiraz-cli`,
#    `shiraz-sandbox-exec`) compiled from the pinned public `spectre-oss/shiraz` source.
# 2. Native ARM64 JNI helpers (`libshiraz-power.so`, `libshiraz-warm-pool.so`) compiled
#    from the same pinned source.
# 3. The open-source ARM64 ART + Shiraz framework/JNI runtime unpacked from the official
#    public `spectre-oss/shiraz` release (`Shiraz-Browser-Base-<ver>-aarch64.AppImage`,
#    GPL-3.0 + AOSP Apache-2.0, zero APKs), filtered so NixOS's glibc and hardware Mesa
#    Freedreno/Adreno drivers always take precedence over bundled Ubuntu system libraries.
{ lib
, stdenv
, fetchurl
, fetchFromGitHub
, rustPlatform
, buildPackages
, glibc
, libglvnd
, libdrm
, mesa
, libgbm
, wayland
, libxkbcommon
, dbus
, alsa-lib
, libpulseaudio
, glib
, gst_all_1
, systemdLibs
, vulkan-loader
, shirazSrc ? null
}:
assert lib.assertMsg stdenv.hostPlatform.isAarch64
  "shiraz-pkg.nix currently packages the aarch64-linux Shiraz runtime.";
let
  runtimeVersion = "0.383.0";

  pinnedSrc = fetchFromGitHub {
    owner = "spectre-oss";
    repo = "shiraz";
    rev = "485010e2da25ab434416075e2e3be01088c1bc9d";
    sha256 = "1a305agq63lqyaqk3nbkwzxsp1fpbp8zdm125wp0i9fd290cl159";
  };

  srcTree = if shirazSrc != null then shirazSrc else pinnedSrc;

  baseAppImage = fetchurl {
    name = "Shiraz-Browser-Base-${runtimeVersion}-aarch64.AppImage";
    url = "https://github.com/spectre-oss/shiraz/releases/download/v${runtimeVersion}/Shiraz-Browser-Base-${runtimeVersion}-aarch64.AppImage";
    sha256 = "3d436f8c2013454cb3a33dcbdded9ffd630e995ea72c32ad1d68272a94c2dd48";
  };

  shirazRustBins = rustPlatform.buildRustPackage {
    pname = "shiraz-rust-bins";
    version = runtimeVersion;
    src = srcTree;
    cargoRoot = "rust";
    buildAndTestSubdir = "rust";
    cargoLock.lockFile = srcTree + "/rust/Cargo.lock";
    # Remove Debian/Ubuntu-specific cross-toolchain names so Nix's stdenv cross CC/linker applies.
    postPatch = ''
      rm -f rust/.cargo/config.toml
    '';
    cargoBuildFlags = [
      "--bin" "shiraz-daemon"
      "--bin" "shiraz-cli"
      "--bin" "shiraz-sandbox-exec"
    ];
    doCheck = false;
  };

  # NixOS libraries exported via SHIRAZ_PREPEND_LIBRARY_PATH in common/modules/shiraz.nix.
  # Used at build time to verify zero unresolved DT_NEEDED entries across the packaged tree.
  hostPrependLibDirs = [
    "${libglvnd}/lib"
    "${libdrm}/lib"
    "${mesa}/lib"
    "${libgbm}/lib"
    "${wayland}/lib"
    "${libxkbcommon}/lib"
    "${dbus.lib}/lib"
    "${alsa-lib}/lib"
    "${libpulseaudio}/lib"
    "${glib.out}/lib"
    "${gst_all_1.gstreamer.out}/lib"
    "${gst_all_1.gst-plugins-base.out}/lib"
    "${systemdLibs}/lib"
    "${vulkan-loader}/lib"
    "${stdenv.cc.cc.lib}/lib"
    "${glibc}/lib"
  ];

  # ART + Android framework host libraries placed in context/art_standalone/out/host/linux-x86/lib64.
  artHostLibs = [
    "libandroidfw.so"
    "libart.so"
    "libartbase.so"
    "libart-compiler.so"
    "libart-dexlayout.so"
    "libartpalette.so"
    "libbacktrace.so"
    "libbase.so"
    "libcutils.so"
    "libdexfile.so"
    "libjavacore.so"
    "libnativebridge.so"
    "libnativehelper.so"
    "libopenjdk.so"
    "libopenjdkjvm.so"
    "libprofile.so"
    "libsigchain.so"
    "libunwind.so"
    "libutils.so"
    "libvixl.so.5"
    "libwolfssljni.so"
    "libziparchive.so"
  ];
in stdenv.mkDerivation {
  pname = "spectreos-shiraz-runtime";
  version = runtimeVersion;
  src = srcTree;

  nativeBuildInputs = [
    buildPackages.squashfsTools
    buildPackages.patchelf
    buildPackages.python3
    buildPackages.openjdk_headless
  ];

  # Pre-built ARM64 ART/Shiraz binaries come from the official AppImage release.
  # We explicitly patch dalvikvm/dex2oat interpreters to NixOS glibc and leave
  # pre-built shared libraries intact without breaking ART symbol tables.
  dontPatchELF = true;
  dontStrip = true;
  dontConfigure = true;

  buildPhase = ''
    runHook preBuild

    jni_inc="${buildPackages.openjdk_headless}/lib/openjdk/include"
    if [ ! -f "$jni_inc/jni.h" ]; then
      jni_inc="${buildPackages.openjdk_headless}/include"
    fi
    test -f "$jni_inc/jni.h" || { echo "Error: jni.h not found under openjdk_headless" >&2; exit 1; }

    mkdir -p built-jni
    "$CXX" -std=c++17 -O2 -Wall -Wextra \
      -Iinclude -I"$jni_inc" -I"$jni_inc/linux" \
      -fPIC -shared -Wl,-z,defs \
      native/power.cpp native/backends/common/resource_lease.cpp \
      -o built-jni/libshiraz-power.so -ldl -pthread

    "$CXX" -std=c++17 -O2 -Wall -Wextra \
      -Iinclude -I"$jni_inc" -I"$jni_inc/linux" \
      -fPIC -shared -Wl,-z,defs \
      native/warm_pool.cpp -o built-jni/libshiraz-warm-pool.so -ldl

    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall

    # Locate the SquashFS magic header ("hsqs") inside the AppImage and extract it.
    off="$(python3 - "${baseAppImage}" <<'PY'
import sys
data = open(sys.argv[1], "rb").read()
pos = data.find(b"hsqs")
if pos < 0:
    raise SystemExit("SquashFS header not found in Shiraz AppImage")
print(pos)
PY
)"
    mkdir -p unpacked
    unsquashfs -no-xattrs -o "$off" -d unpacked/root "${baseAppImage}" >/dev/null

    app_usr="unpacked/root/usr"
    # Note: HostOs::Linux.host_tag() in shiraz-types is "linux-x86" even on aarch64.
    host_dir="$out/context/art_standalone/out/host/linux-x86"

    mkdir -p \
      "$out/bin-rust" \
      "$host_dir/bin" \
      "$host_dir/framework" \
      "$host_dir/lib64" \
      "$out/build/framework-res" \
      "$out/.local/lib-nix" \
      "$out/.local/share/shiraz"

    # 1. Version marker + native ARM64 Rust binaries.
    cp "$app_usr/share/shiraz/VERSION" "$out/VERSION"
    for b in shiraz-daemon shiraz-cli shiraz-sandbox-exec; do
      install -Dm755 "${shirazRustBins}/bin/$b" "$out/bin-rust/$b"
    done

    # 2. ART runtime binaries, boot jars, and host lib64.
    install -Dm755 "$app_usr/art/bin/dalvikvm" "$host_dir/bin/dalvikvm"
    install -Dm755 "$app_usr/art/bin/dex2oat" "$host_dir/bin/dex2oat"
    patchelf --set-interpreter "${glibc}/lib/ld-linux-aarch64.so.1" "$host_dir/bin/dalvikvm"
    patchelf --set-interpreter "${glibc}/lib/ld-linux-aarch64.so.1" "$host_dir/bin/dex2oat"
    ln -sfn dalvikvm "$host_dir/bin/dalvikvm64"

    cp -a "$app_usr/art/framework/"*.jar "$host_dir/framework/"
    for libname in ${lib.concatStringsSep " " artHostLibs}; do
      cp -a "$app_usr/lib/$libname" "$host_dir/lib64/$libname"
    done

    # 3. Shiraz Java framework, resources, and native JNI/NDK libraries under build/.
    cp -a "$app_usr/share/shiraz/shiraz-framework.jar" "$out/build/shiraz-framework.jar"
    cp -a "$app_usr/share/shiraz/framework-res.apk" "$out/build/framework-res/framework-res.apk"
    cp -a "$app_usr/lib/"libshiraz-*.so "$out/build/"
    install -Dm755 built-jni/libshiraz-power.so "$out/build/libshiraz-power.so"
    install -Dm755 built-jni/libshiraz-warm-pool.so "$out/build/libshiraz-warm-pool.so"

    for bname in libandroid.so libEGL_shim.so libOpenSLES.so.1 libvulkan.so libjnigraphics.so liblog.so; do
      cp -a "$app_usr/lib/$bname" "$out/build/$bname"
    done
    ln -sfn libandroid.so "$out/build/libandroid.so.0"
    ln -sfn libandroid.so "$out/build/libnativewindow.so"
    ln -sfn libEGL_shim.so "$out/build/libEGL.so.1"
    ln -sfn libEGL_shim.so "$out/build/libEGL.so"
    ln -sfn libEGL_shim.so "$out/build/libEGL_shiraz.so.1"
    ln -sfn libOpenSLES.so.1 "$out/build/libOpenSLES.so"
    ln -sfn "${libglvnd}/lib/libGLESv2.so.2" "$out/build/libGLESv3.so"

    # 4. Filtered .local/lib-nix (excluding Ubuntu glibc, GCC runtime, Mesa/LLVM, GL/EGL,
    #    Wayland, xkbcommon, dbus, alsa, pulse, glib, systemd/udev, and python so NixOS's
    #    hardware Freedreno Mesa and glibc 2.42 always win).
    cp -a "$app_usr/lib/bionic" "$out/.local/lib-nix/bionic"
    for entry in "$app_usr/lib/"*; do
      base="$(basename "$entry")"
      [ "$base" = "bionic" ] && continue
      # Skip libraries already placed in host/lib64 or build/ (except keeping libEGL_shiraz/libandroid
      # resolved via build/ and host/lib64).
      if [ -e "$host_dir/lib64/$base" ] || [ -e "$out/build/$base" ]; then
        continue
      fi
      case "$base" in
        ld-linux-aarch64.so*|libc.so*|libm.so*|libdl.so*|libpthread.so*|librt.so*|libresolv.so*|libnss_*.so*) continue ;;
        libgcc_s.so*|libstdc++.so*|libatomic.so*) continue ;;
        libEGL*.so*|libGL*.so*|libGLES*.so*|libgallium-*.so*|libLLVM*.so*|swrast_dri.so) continue ;;
        libdrm*.so*|libgbm.so*|libwayland-*.so*|libxkbcommon.so*) continue ;;
        libdbus-1.so*|libasound.so*|libpulse*.so*) continue ;;
        libglib-2.0.so*|libgobject-2.0.so*|libgmodule-2.0.so*|libgio-2.0.so*) continue ;;
        libsystemd.so*|libudev.so*|libpython3*.so*) continue ;;
        libvulkan.so*) continue ;;
      esac
      cp -a "$entry" "$out/.local/lib-nix/$base"
    done
    # Alias .local/lib -> lib-nix so both root/.local/lib/libwolfssl.so (checked by art_command.rs)
    # and SHIRAZ_LOCAL_LIB_DIR=$ROOT/.local/lib-nix resolve to the exact same Nix-safe directory.
    ln -sfn lib-nix "$out/.local/lib"

    # 5. Bundled fonts, CA trust store, espeak-ng data, bionic_translation configs, ALSA, XKB, and licenses.
    cp -a "$app_usr/share/shiraz/fonts" "$out/.local/share/shiraz/fonts"
    cp -a "$app_usr/share/shiraz/fonts.conf" "$out/.local/share/shiraz/fonts.conf"
    cp -a "$app_usr/share/shiraz/cacerts.jks" "$out/.local/share/shiraz/cacerts.jks"
    cp -a "$app_usr/share/shiraz/licenses" "$out/.local/share/shiraz/licenses"
    cp -a "$app_usr/share/shiraz/espeak-ng-data" "$out/.local/share/espeak-ng-data"
    cp -a "$app_usr/share/shiraz/bionic_translation" "$out/.local/share/bionic_translation"
    cp -a "$app_usr/share/alsa" "$out/.local/share/alsa"
    cp -a "$app_usr/share/X11" "$out/.local/share/X11"

    # 6. Build-time completeness, architecture, conflict, and DT_NEEDED audit.
    python3 - "$out" "${lib.concatStringsSep ":" hostPrependLibDirs}" "$READELF" <<'PY'
import os, subprocess, sys
from pathlib import Path

root = Path(sys.argv[1])
host_dirs = [Path(p) for p in sys.argv[2].split(":") if p]
readelf = sys.argv[3]
host = root / "context/art_standalone/out/host/linux-x86"

required = [
    root / "VERSION",
    root / "bin-rust/shiraz-daemon",
    root / "bin-rust/shiraz-cli",
    root / "bin-rust/shiraz-sandbox-exec",
    host / "bin/dalvikvm",
    host / "bin/dalvikvm64",
    host / "bin/dex2oat",
    host / "framework/core-oj-hostdex.jar",
    host / "framework/core-libart-hostdex.jar",
    host / "framework/okhttp-hostdex.jar",
    host / "framework/bouncycastle-hostdex.jar",
    host / "framework/wolfssljni-hostdex.jar",
    host / "lib64/libwolfssljni.so",
    host / "lib64/libandroidfw.so",
    host / "lib64/libart.so",
    host / "lib64/libart-compiler.so",
    root / "build/shiraz-framework.jar",
    root / "build/framework-res/framework-res.apk",
    root / "build/libshiraz-capture.so",
    root / "build/libshiraz-speech.so",
    root / "build/libshiraz-bitmap.so",
    root / "build/libshiraz-notifications.so",
    root / "build/libshiraz-sqlite.so",
    root / "build/libshiraz-audio.so",
    root / "build/libshiraz-text.so",
    root / "build/libshiraz-resources.so",
    root / "build/libshiraz-android-process.so",
    root / "build/libshiraz-host.so",
    root / "build/libshiraz-jni.so",
    root / "build/libshiraz-power.so",
    root / "build/libshiraz-location.so",
    root / "build/libshiraz-trust.so",
    root / "build/libshiraz-gles1.so",
    root / "build/libshiraz-gles2.so",
    root / "build/libshiraz-warm-pool.so",
    root / "build/libandroid.so",
    root / "build/libandroid.so.0",
    root / "build/libEGL.so.1",
    root / "build/libEGL_shiraz.so.1",
    root / "build/libEGL_shim.so",
    root / ".local/lib/libwolfssl.so",
    root / ".local/lib-nix/bionic/libc.so",
    root / ".local/share/espeak-ng-data/phondata",
    root / ".local/share/shiraz/fonts/NotoSans-Regular.ttf",
    root / ".local/share/shiraz/fonts/NotoColorEmoji.ttf",
    root / ".local/share/shiraz/fonts.conf",
    root / ".local/share/shiraz/cacerts.jks",
    root / ".local/share/bionic_translation/cfg.d/bionic_translation.cfg",
]
missing = [str(p) for p in required if not p.is_file()]
if missing:
    raise SystemExit("Missing required Shiraz runtime files:\n  " + "\n  ".join(missing))

forbidden = {
    "libc.so.6", "ld-linux-aarch64.so.1", "libstdc++.so.6", "libgcc_s.so.1",
    "libEGL_mesa.so.0", "swrast_dri.so", "libglib-2.0.so.0", "libdbus-1.so.3",
    "libasound.so.2", "libwayland-client.so.0", "libxkbcommon.so.0",
    "libdrm.so.2", "libgbm.so.1", "libsystemd.so.0", "libudev.so.1",
}
for d in [root / ".local/lib-nix", host / "lib64"]:
    leaked = [p.name for p in d.iterdir() if p.name in forbidden or p.name.startswith(("libgallium-", "libLLVM"))]
    if leaked:
        raise SystemExit(f"Forbidden Ubuntu system libs in {d}: {leaked}")

search_dirs = host_dirs + [host / "lib64", root / "build", root / ".local/lib-nix"]
available = set()
for d in search_dirs:
    if d.is_dir():
        for entry in d.iterdir():
            available.add(entry.name)

elf_targets = [
    root / "bin-rust/shiraz-daemon",
    root / "bin-rust/shiraz-cli",
    root / "bin-rust/shiraz-sandbox-exec",
    host / "bin/dalvikvm",
    host / "bin/dex2oat",
]
for d in [host / "lib64", root / "build", root / ".local/lib-nix", root / ".local/lib-nix/bionic"]:
    for entry in sorted(d.iterdir()):
        if entry.is_file() and not entry.is_symlink() and ".so" in entry.name:
            elf_targets.append(entry)

unresolved = {}
for t in elf_targets:
    with open(t, "rb") as fh:
        if fh.read(4) != b"\x7fELF":
            continue
    hdr = subprocess.check_output([readelf, "-h", str(t)], text=True)
    if "AArch64" not in hdr:
        raise SystemExit(f"Non-AArch64 ELF binary in Shiraz runtime: {t}")
    dyn = subprocess.check_output([readelf, "-d", str(t)], text=True)
    for line in dyn.splitlines():
        if "(NEEDED)" in line:
            soname = line.split("[", 1)[1].split("]", 1)[0]
            if soname not in available:
                unresolved.setdefault(soname, []).append(str(t.relative_to(root)))

if unresolved:
    lines = [f"  {k}: {', '.join(v[:5])}" for k, v in sorted(unresolved.items())]
    raise SystemExit("Unresolved DT_NEEDED in Shiraz runtime:\n" + "\n".join(lines))

print(f"Shiraz runtime audit PASSED: {len(elf_targets)} AArch64 ELFs verified, 0 unresolved DT_NEEDED.")
PY

    runHook postInstall
  '';

  meta = {
    description = "Shiraz Android APK compatibility runtime and native Rust daemon for SpectreOS";
    homepage = "https://github.com/spectre-oss/shiraz";
    license = lib.licenses.gpl3Only;
    platforms = [ "aarch64-linux" ];
  };
}
