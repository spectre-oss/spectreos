# Shared cross-compilation overlays for all SpectreOS ARM64 phone builds.
# Keeping this overlay stack identical across every device guarantees exact
# Nix derivation hashes for shared userspace layers in the R2 binary cache.
{ lib, ... }:
{
  nixpkgs.overlays = [
    (final: prev: {
      # Match Qt's bootstrap/native tools to its cross scope. The pinned Qt5
      # scope disables translations for cross builds but its native qmake hook
      # otherwise propagates a different qtbase, failing the consistency check.
      qt5 = prev.qt5.overrideScope (_qtFinal: qtPrev: {
        qtbase = (qtPrev.qtbase.override { qttranslations = null; }).overrideAttrs (old: {
          # Phones do not need Qt's MySQL client plugin. Its configure probe
          # fails in cross builds; keep native and target scopes aligned.
          configureFlags = builtins.filter (flag: flag != "-sql-mysql")
            (old.configureFlags or []) ++ [ "-no-sql-mysql" ];
        });
        qttranslations = null;
      });
    })
    (final: prev:
      if prev.stdenv.buildPlatform == prev.stdenv.hostPlatform then {} else {
        # systemd 261 invokes raw build-host clang for BPF. Its separate flags
        # omit the target libc/kernel headers normally supplied by Nix's wrapper.
        systemd = prev.systemd.overrideAttrs (old: {
          postPatch = (old.postPatch or "") + ''
            substituteInPlace src/bpf/meson.build \
              --replace-fail "bpf_clang_flags = [" \
                "bpf_clang_flags = [ '-idirafter', '${lib.getDev final.stdenv.cc.libc}/include', '-idirafter', '${final.stdenv.cc.libc.linuxHeaders}/include',"
          '';
        });
        # Megapixels consumes libzbar's image scanner, not the standalone
        # GTK/Qt video-capture applications and their cross-build dependencies.
        zbar = prev.zbar.override { enableVideo = false; };
        # GNU ld can be OOM-killed linking GTK4 WebKit with debug info, and
        # parallel WebCore compilation can exhaust builder memory.
        webkitgtk_6_0 = prev.webkitgtk_6_0.overrideAttrs (old: {
          separateDebugInfo = false;
          preBuild = (old.preBuild or "") + "\n" + ''
            if [ "$NIX_BUILD_CORES" -gt 2 ]; then
              NIX_BUILD_CORES=2
            fi
          '';
          cmakeFlags = (old.cmakeFlags or []) ++ [
            "-DCMAKE_SHARED_LINKER_FLAGS=-Wl,--no-keep-memory"
          ];
        });
        # Target devices use Qualcomm Adreno, so FFmpeg must not compile CUDA kernels.
        ffmpeg_8 = prev.ffmpeg_8.override { withCudaLLVM = false; };
        ffmpeg_8-headless = prev.ffmpeg_8-headless.override { withCudaLLVM = false; };
        ffmpeg_8-full = prev.ffmpeg_8-full.override { withCudaLLVM = false; };
        ffmpeg = final.ffmpeg_8;
        ffmpeg-headless = final.ffmpeg_8-headless;
        ffmpeg-full = final.ffmpeg_8-full;
        # Python runs at build time to install pure overrides into the target path.
        gom = prev.gom.overrideAttrs (old: {
          nativeBuildInputs = (old.nativeBuildInputs or []) ++ [ prev.buildPackages.python3 ];
          postPatch = (old.postPatch or "") + ''
            substituteInPlace bindings/python/meson.build \
              --replace-fail "find_installation('python3')" \
                "find_installation('${prev.buildPackages.python3.interpreter}')"
          '';
        });
        # Manpage/completion generation imports GI in Python on the build host.
        power-profiles-daemon = prev.power-profiles-daemon.overrideAttrs (old: {
          preConfigure = (old.preConfigure or "") + ''
            spectreTargetGiTypelibPath="''${GI_TYPELIB_PATH-}"
            export GI_TYPELIB_PATH="${lib.getLib prev.buildPackages.glib}/lib/girepository-1.0"
          '';
          preFixup = (old.preFixup or "") + ''
            export GI_TYPELIB_PATH="$spectreTargetGiTypelibPath"
          '';
          nativeBuildInputs = builtins.filter
            (input: !(lib.hasPrefix "python3-" (lib.getName input)))
            (old.nativeBuildInputs or []) ++ [
              (prev.buildPackages.python3.withPackages (ps: with ps; [
                pygobject3 dbus-python python-dbusmock argparse-manpage shtab
              ]))
            ];
        });
        # Both gi-docgen lookups must use the build host during cross builds.
        gupnp-av = prev.gupnp-av.overrideAttrs (old: {
          patches = (old.patches or []) ++ [ ../patches/gupnp-av-native-docgen.patch ];
        });
        # Fonts and JSON themes contain no target machine code; reuse native builds.
        noto-fonts-color-emoji = prev.buildPackages.noto-fonts-color-emoji;
        feedbackd-device-themes = prev.buildPackages.feedbackd-device-themes;
      })
  ];
}
