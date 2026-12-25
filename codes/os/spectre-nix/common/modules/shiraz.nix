# Shiraz Android APK compatibility subsystem integration for SpectreOS (Wisp + Freedesktop).
{ config, lib, pkgs, shirazPackage ? null, shirazPreinstalledApks ? null, ... }:
let
  cfg = config.spectre.shiraz;
  ldName =
    if pkgs.stdenv.hostPlatform.isAarch64 then "ld-linux-aarch64.so.1"
    else "ld-linux-x86-64.so.2";
  shirazRuntimeLoader = "${pkgs.glibc}/lib/${ldName}";
  shirazPrependLibPath = lib.concatStringsSep ":" [
    "/run/opengl-driver/lib"
    (lib.makeLibraryPath [
      pkgs.libglvnd
      pkgs.libdrm
      pkgs.mesa
      pkgs.libgbm
      pkgs.wayland
      pkgs.libxkbcommon
      pkgs.dbus.lib
      pkgs.alsa-lib
      pkgs.libpulseaudio
      pkgs.glib
      pkgs.gst_all_1.gstreamer
      pkgs.gst_all_1.gst-plugins-base
      pkgs.systemdLibs
      pkgs.vulkan-loader
      pkgs.stdenv.cc.cc.lib
      pkgs.glibc
    ])
  ];
  findShirazRoot = ''
    is_elf_bin() {
      [ -x "$1" ] && [ "$(${pkgs.coreutils}/bin/dd if="$1" bs=4 count=1 2>/dev/null | ${pkgs.coreutils}/bin/od -An -tx1 | ${pkgs.coreutils}/bin/tr -d ' \n')" = "7f454c46" ]
    }
    exec_rust_bin() {
      bin="$1"
      shift
      case "$(${pkgs.coreutils}/bin/readlink -f "$bin" 2>/dev/null || printf '%s' "$bin")" in
        /nix/store/*)
          exec "$bin" "$@"
          ;;
        *)
          exec "$SHIRAZ_RUNTIME_LOADER" --library-path "$SHIRAZ_PREPEND_LIBRARY_PATH" "$bin" "$@"
          ;;
      esac
    }
    find_rust_bin() {
      name="$1"
      for cand in "$ROOT/bin-rust/$name" "$ROOT/bin/$name"; do
        if is_elf_bin "$cand"; then
          printf '%s' "$cand"
          return 0
        fi
      done
      return 1
    }
    resolve_shiraz_root() {
      for cand in \
        "''${SHIRAZ_HOME:-}" \
        "${cfg.root}" \
        "/home/spectre/shiraz" \
        "/home/spectre/shiraz/codes/shiraz" \
        "/home/spectre/spectreos/codes/shiraz-core" \
        "/usr/share/shiraz"; do
        if [ -n "$cand" ] && {
          is_elf_bin "$cand/bin-rust/shiraz-daemon" ||
          is_elf_bin "$cand/bin/shiraz-daemon" ||
          is_elf_bin "$cand/bin-rust/shiraz-cli" ||
          is_elf_bin "$cand/bin/shiraz-cli";
        }; then
          printf '%s' "$cand"
          return 0
        fi
      done
      return 1
    }
    ROOT="$(resolve_shiraz_root)" || {
      echo "shiraz: runtime checkout not found (set SHIRAZ_HOME or deploy to ${cfg.root})" >&2
      exit 1
    }
    export SHIRAZ_HOME="$ROOT"
    export SHIRAZ_FORM_FACTOR="''${SHIRAZ_FORM_FACTOR:-mobile}"
    export SHIRAZ_RUNTIME_LOADER="''${SHIRAZ_RUNTIME_LOADER:-${shirazRuntimeLoader}}"
    export SHIRAZ_PREPEND_LIBRARY_PATH="''${SHIRAZ_PREPEND_LIBRARY_PATH:-${shirazPrependLibPath}}"
    if [ -z "''${SHIRAZ_LOCAL_LIB_DIR:-}" ]; then
      if [ -d "$ROOT/.local/lib-nix" ]; then
        export SHIRAZ_LOCAL_LIB_DIR="$ROOT/.local/lib-nix"
      elif [ -d "$ROOT/.local/lib" ]; then
        export SHIRAZ_LOCAL_LIB_DIR="$ROOT/.local/lib"
      fi
    fi
    if [ -z "''${__EGL_VENDOR_LIBRARY_FILENAMES:-}" ] && [ -f /run/opengl-driver/share/glvnd/egl_vendor.d/50_mesa.json ]; then
      export __EGL_VENDOR_LIBRARY_FILENAMES="/run/opengl-driver/share/glvnd/egl_vendor.d/50_mesa.json"
    fi
    export SHIRAZ_EGL_LIBRARY="''${SHIRAZ_EGL_LIBRARY:-${pkgs.libglvnd}/lib/libEGL.so.1}"
    if [ -z "''${SHIRAZ_JAVA_TRUST_STORE:-}" ] && [ -f "$ROOT/.local/share/shiraz/cacerts.jks" ]; then
      export SHIRAZ_JAVA_TRUST_STORE="$ROOT/.local/share/shiraz/cacerts.jks"
    fi
    if [ -z "''${FONTCONFIG_FILE:-}" ] && [ -f "$ROOT/.local/share/shiraz/fonts.conf" ]; then
      export FONTCONFIG_FILE="$ROOT/.local/share/shiraz/fonts.conf"
    fi
    if [ -z "''${ALSA_CONFIG_DIR:-}" ] && [ -d "$ROOT/.local/share/alsa" ]; then
      export ALSA_CONFIG_DIR="$ROOT/.local/share/alsa"
    fi
    if [ -z "''${ALSA_CONFIG_PATH:-}" ] && [ -f "$ROOT/.local/share/alsa/alsa.conf" ]; then
      export ALSA_CONFIG_PATH="$ROOT/.local/share/alsa/alsa.conf"
    fi
    if [ -z "''${XKB_CONFIG_ROOT:-}" ] && [ -d "$ROOT/.local/share/X11/xkb" ]; then
      export XKB_CONFIG_ROOT="$ROOT/.local/share/X11/xkb"
    fi
    export SDL_VIDEODRIVER="''${SDL_VIDEODRIVER:-wayland}"
    export SHIRAZ_HOST_SDL_VIDEODRIVER="''${SHIRAZ_HOST_SDL_VIDEODRIVER:-wayland}"
    export SHIRAZ_HOST_SDL_RENDER_DRIVER="''${SHIRAZ_HOST_SDL_RENDER_DRIVER:-opengles2}"
    export XDG_SESSION_TYPE="''${XDG_SESSION_TYPE:-wayland}"
    export SHIRAZ_FAST_INSPECT="''${SHIRAZ_FAST_INSPECT:-1}"
    export SHIRAZ_CACHE_NATIVE_LIBS="''${SHIRAZ_CACHE_NATIVE_LIBS:-1}"
  '';

  shirazCli = pkgs.writeShellScriptBin "shiraz" ''
    set -eu
    ${findShirazRoot}
    if RUST_BIN="$(find_rust_bin shiraz-cli)"; then
      exec_rust_bin "$RUST_BIN" "$@"
    fi
    echo "Missing Rust binary for Shiraz CLI in $ROOT" >&2
    exit 1
  '';

  shirazDaemon = pkgs.writeShellScriptBin "shiraz-daemon" ''
    set -eu
    ${findShirazRoot}
    if RUST_BIN="$(find_rust_bin shiraz-daemon)"; then
      exec_rust_bin "$RUST_BIN" "$@"
    fi
    echo "Missing Rust binary for Shiraz daemon in $ROOT" >&2
    exit 1
  '';

  shirazLaunch = pkgs.writeShellScriptBin "shiraz-launch" ''
    set -eu
    ${findShirazRoot}
    if RUST_BIN="$(find_rust_bin shiraz-cli)"; then
      exec_rust_bin "$RUST_BIN" launch-app "$@"
    fi
    echo "Missing Rust binary for Shiraz launch-app in $ROOT" >&2
    exit 1
  '';

  shirazCtl = pkgs.writeShellScriptBin "shiraz-ctl" ''
    set -eu
    ${findShirazRoot}
    if RUST_BIN="$(find_rust_bin shiraz-cli)"; then
      exec_rust_bin "$RUST_BIN" ctl "$@"
    fi
    echo "Missing Rust binary for Shiraz ctl in $ROOT" >&2
    exit 1
  '';

  shirazInstallApk = pkgs.writeShellScriptBin "shiraz-install-apk" ''
    set -eu
    ${findShirazRoot}
    if RUST_BIN="$(find_rust_bin shiraz-cli)"; then
      exec_rust_bin "$RUST_BIN" install-app "$@"
    fi
    echo "Missing Rust binary for Shiraz install-app in $ROOT" >&2
    exit 1
  '';

  shirazSandboxExec = pkgs.writeShellScriptBin "shiraz-sandbox-exec" ''
    set -eu
    ${findShirazRoot}
    if RUST_BIN="$(find_rust_bin shiraz-sandbox-exec)"; then
      exec_rust_bin "$RUST_BIN" "$@"
    fi
    echo "Missing Rust binary for Shiraz sandbox-exec in $ROOT" >&2
    exit 1
  '';

  shirazPreinstallScript = lib.optionalString (shirazPreinstalledApks != null) (pkgs.writeShellScript "shiraz-preinstall-apks" ''
    set -eu
    export HOME="/home/spectre"
    export XDG_DATA_HOME="''${XDG_DATA_HOME:-$HOME/.local/share}"
    export XDG_CACHE_HOME="''${XDG_CACHE_HOME:-$HOME/.cache}"
    export PATH="/run/current-system/sw/bin:${shirazInstallApk}/bin:${shirazLaunch}/bin:${shirazCtl}/bin:${pkgs.coreutils}/bin"

    apk_dir="${shirazPreinstalledApks}/share/shiraz/preinstalled-apks"
    manifest="$apk_dir/manifest.tsv"
    marker_dir="$XDG_DATA_HOME/shiraz/preinstalled"
    apps_dir="$XDG_DATA_HOME/applications"
    mkdir -p "$marker_dir" "$apps_dir"

    while IFS="$(printf '\t')" read -r pkg ver sha filename; do
      [ -n "$pkg" ] || continue
      marker="$marker_dir/$pkg.enrolled"
      desktop="$apps_dir/$pkg.Shiraz.desktop"
      if [ -f "$marker" ]; then
        continue
      fi
      if [ -f "$desktop" ]; then
        printf '%s %s existing\n' "$sha" "$ver" > "$marker"
        continue
      fi
      apk_path="$apk_dir/$filename"
      if [ ! -r "$apk_path" ]; then
        echo "shiraz-preinstall-apks: missing bundled APK $apk_path" >&2
        continue
      fi
      if shiraz-install-apk --no-aot "$apk_path"; then
        printf '%s %s\n' "$sha" "$ver" > "$marker"
      else
        echo "shiraz-preinstall-apks: failed to enroll $pkg ($apk_path)" >&2
      fi
    done < "$manifest"
  '');

  # Freedesktop Desktop Entry v1.5 + MIME Apps v1.0.1 association for `.apk` files.
  shirazMimePkg = pkgs.runCommand "spectreos-shiraz-freedesktop" {} ''
    mkdir -p "$out/share/applications"
    cat > "$out/share/applications/org.spectreos.ShirazInstaller.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Version=1.5
Name=Shiraz APK Installer
Comment=Install Android APK packages into SpectreOS & Wisp Launcher
Exec=shiraz-install-apk %f
Icon=application-vnd.android.package-archive
MimeType=application/vnd.android.package-archive;
Terminal=false
NoDisplay=true
Categories=System;PackageManager;
X-Purism-FormFactor=Workstation;Mobile;
EOF
    cat > "$out/share/applications/mimeapps.list" <<'EOF'
[Default Applications]
application/vnd.android.package-archive=org.spectreos.ShirazInstaller.desktop;

[Added Associations]
application/vnd.android.package-archive=org.spectreos.ShirazInstaller.desktop;
EOF
  '';
in {
  options.spectre.shiraz = {
    enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Enable Shiraz Android APK compatibility CLI wrappers, Freedesktop MIME handler, and warm user daemon.";
    };
    root = lib.mkOption {
      type = lib.types.str;
      default = "/opt/shiraz";
      description = "Default path to the Shiraz runtime tree on the device.";
    };
    preinstallApks = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Automatically enroll bundled Komi Store and F-Droid APKs into Shiraz on boot.";
    };
  };

  config = lib.mkIf cfg.enable {
    environment.sessionVariables = {
      SHIRAZ_FORM_FACTOR = "mobile";
    };

    environment.systemPackages = [
      pkgs.bubblewrap
      shirazCli
      shirazDaemon
      shirazLaunch
      shirazCtl
      shirazInstallApk
      shirazSandboxExec
      shirazMimePkg
    ] ++ lib.optional (shirazPreinstalledApks != null) shirazPreinstalledApks;

    # Populate the packaged Shiraz runtime tree at `${cfg.root}` (`/opt/shiraz`)
    # with read-only Nix store symlinks for immutable runtime assets and persistent
    # writable directories (`build/runs`, `build/host-sessions`, `build/warm-pool`,
    # `data/apps`) owned by user `spectre`.
    system.activationScripts.shirazRuntime = lib.mkIf (shirazPackage != null) {
      deps = [ "users" ];
      text = ''
        shiraz_root=${lib.escapeShellArg cfg.root}
        shiraz_pkg=${shirazPackage}
        if [ -L "$shiraz_root" ]; then
          ${pkgs.coreutils}/bin/rm -f "$shiraz_root"
        fi
        ${pkgs.coreutils}/bin/mkdir -p "$shiraz_root/build" "$shiraz_root/data/apps"
        for entry in VERSION bin-rust context .local; do
          if [ -e "$shiraz_pkg/$entry" ] || [ -L "$shiraz_pkg/$entry" ]; then
            if [ -d "$shiraz_root/$entry" ] && [ ! -L "$shiraz_root/$entry" ]; then
              ${pkgs.coreutils}/bin/rm -rf "$shiraz_root/$entry"
            fi
            ${pkgs.coreutils}/bin/ln -sfn "$shiraz_pkg/$entry" "$shiraz_root/$entry"
          fi
        done
        for old in "$shiraz_root/build/"*; do
          [ -L "$old" ] || continue
          base="$(${pkgs.coreutils}/bin/basename "$old")"
          if [ ! -e "$shiraz_pkg/build/$base" ] && [ ! -L "$shiraz_pkg/build/$base" ]; then
            ${pkgs.coreutils}/bin/rm -f "$old"
          fi
        done
        for item in "$shiraz_pkg/build/"*; do
          [ -e "$item" ] || [ -L "$item" ] || continue
          base="$(${pkgs.coreutils}/bin/basename "$item")"
          if [ -d "$shiraz_root/build/$base" ] && [ ! -L "$shiraz_root/build/$base" ]; then
            ${pkgs.coreutils}/bin/rm -rf "$shiraz_root/build/$base"
          fi
          ${pkgs.coreutils}/bin/ln -sfn "$item" "$shiraz_root/build/$base"
        done
        for wdir in \
          "$shiraz_root/build/runs" \
          "$shiraz_root/build/host-sessions" \
          "$shiraz_root/build/warm-pool" \
          "$shiraz_root/data" \
          "$shiraz_root/data/apps"; do
          ${pkgs.coreutils}/bin/mkdir -p "$wdir"
          ${pkgs.coreutils}/bin/chown spectre:users "$wdir"
          ${pkgs.coreutils}/bin/chmod 0700 "$wdir"
        done
        ${lib.optionalString (shirazPreinstalledApks != null) ''
          ${pkgs.coreutils}/bin/ln -sfn "${shirazPreinstalledApks}/share/shiraz/preinstalled-apks" "$shiraz_root/preinstalled-apks"
        ''}
      '';
    };

    systemd.services.shiraz-preinstall-apks = lib.mkIf (cfg.preinstallApks && shirazPreinstalledApks != null) {
      description = "Enroll bundled Komi Store and F-Droid APKs into Shiraz";
      wantedBy = [ "graphical.target" ];
      after = [ "local-fs.target" ];
      serviceConfig = {
        Type = "oneshot";
        User = "spectre";
        Group = "users";
        ExecStart = "${shirazPreinstallScript}";
      };
    };

    # Optional systemd --user service (on-demand; Wisp's ShirazService manages start/stop
    # automatically when the user toggles "Enable Shiraz" in Notification Center or Settings).
    systemd.user.services.shiraz-daemon = {
      description = "Shiraz Android Compatibility Warm Runtime Daemon";
      path = [ pkgs.bubblewrap pkgs.coreutils shirazSandboxExec ];
      partOf = [ "graphical-session.target" ];
      after = [ "graphical-session.target" "pipewire.service" ];
      serviceConfig = {
        ExecStart = "${shirazDaemon}/bin/shiraz-daemon";
        Restart = "on-failure";
        RestartSec = 3;
        Nice = -5;
        Environment = [
          "XDG_SESSION_TYPE=wayland"
          "SDL_VIDEODRIVER=wayland"
          "SHIRAZ_FORM_FACTOR=mobile"
        ];
      };
    };
  };
}
