{ lib, rustPlatform, pkg-config, makeWrapper, libglvnd, libdrm, libinput, seatd, libgbm, mesa, systemd
, libxkbcommon, wayland, polkit, roboto, shabnam-fonts, src, app
}:
let
  readAppVersion = app: fallback:
    let vf = src + "/codes/apps/${app}/.version";
    in if builtins.pathExists vf then lib.removeSuffix "\n" (builtins.readFile vf) else fallback;
  spec = {
    wisp = {
      pname = "wisp";
      version = readAppVersion "wisp" "0.2.1";
      features = [ "compositor" ];
      libs = [ libglvnd libdrm mesa libinput seatd libgbm systemd libxkbcommon wayland ];
      bins = [ "wisp" ];
      extraPath = "/run/wrappers/bin:/run/current-system/sw/bin";
      postInstallAssets = "";
    };
    wallpaper = {
      pname = "spectre-wallpaper";
      version = readAppVersion "wallpaper" "0.1.0";
      features = [ "wayland" ];
      libs = [ libglvnd mesa wayland libxkbcommon ];
      bins = [ "spectre-wallpaper" "spectre-live-wallpaper" ];
      extraPath = "/run/current-system/sw/bin";
      postInstallAssets = ''
        install -Dm644 codes/apps/wallpaper/assets/org.spectreos.Wallpaper.desktop \
          $out/share/applications/org.spectreos.Wallpaper.desktop
        install -Dm644 codes/apps/wallpaper/assets/org.spectreos.Wallpaper.svg \
          $out/share/icons/hicolor/scalable/apps/org.spectreos.Wallpaper.svg
        install -Dm644 codes/apps/wallpaper/assets/live/org.spectreos.live.aurora.desktop \
          $out/share/spectreos/wallpapers/live/org.spectreos.live.aurora.desktop
        install -Dm644 codes/apps/wallpaper/assets/live/org.spectreos.live.ripples.desktop \
          $out/share/spectreos/wallpapers/live/org.spectreos.live.ripples.desktop
      '';
    };
    updater = {
      pname = "spectre-updater";
      version = readAppVersion "updater" "0.1.0";
      features = [ "wayland" ];
      libs = [ libglvnd mesa wayland libxkbcommon ];
      bins = [ "spectre-updater" ];
      extraPath = "/run/wrappers/bin:/run/current-system/sw/bin";
      postInstallAssets = ''
        install -Dm644 codes/apps/updater/assets/org.spectreos.Updater.desktop \
          $out/share/applications/org.spectreos.Updater.desktop
        install -Dm644 codes/apps/updater/assets/org.spectreos.Updater.svg \
          $out/share/icons/hicolor/scalable/apps/org.spectreos.Updater.svg
      '';
    };
    polkit = {
      pname = "spectre-polkit";
      version = readAppVersion "polkit" "0.1.0";
      features = [ "wayland" ];
      libs = [ libglvnd mesa wayland libxkbcommon polkit ];
      bins = [ "spectre-polkit" ];
      extraPath = "/run/current-system/sw/bin";
      postInstallAssets = ''
        install -Dm644 codes/apps/polkit/assets/org.spectreos.Polkit.desktop \
          $out/share/applications/org.spectreos.Polkit.desktop
      '';
    };
    keyboard = {
      pname = "spectre-keyboard";
      version = readAppVersion "keyboard" "0.2.1";
      features = [ "osk" ];
      libs = [ libglvnd mesa wayland libxkbcommon systemd ];
      bins = [ "spectre-keyboard" ];
      extraPath = "/run/current-system/sw/bin";
      postInstallAssets = ''
        install -Dm644 codes/apps/keyboard/assets/org.spectreos.Keyboard.desktop \
          $out/share/applications/org.spectreos.Keyboard.desktop
      '';
    };
    settings = {
      pname = "spectre-settings";
      version = readAppVersion "settings" "0.2.0";
      features = [ "wayland" ];
      libs = [ libglvnd mesa wayland libxkbcommon ];
      bins = [ "spectre-settings" ];
      extraPath = "/run/current-system/sw/bin";
      postInstallAssets = ''
        install -Dm644 codes/apps/settings/assets/org.spectreos.Settings.desktop \
          $out/share/applications/org.spectreos.Settings.desktop
        install -Dm644 codes/apps/settings/assets/settings.png \
          $out/share/icons/hicolor/256x256/apps/org.spectreos.Settings.png
      '';
    };
    files = {
      pname = "spectre-files";
      version = readAppVersion "files" "0.2.0";
      features = [ "wayland" ];
      libs = [ libglvnd mesa wayland libxkbcommon ];
      bins = [ "spectre-files" ];
      extraPath = "/run/current-system/sw/bin";
      postInstallAssets = ''
        install -Dm644 codes/apps/files/assets/org.spectreos.Files.desktop \
          $out/share/applications/org.spectreos.Files.desktop
      '';
    };
  }.${app};
  runtimeLibPath = lib.makeLibraryPath spec.libs;
  defaultFont = "${roboto}/share/fonts/truetype/Roboto-Regular.ttf";
  defaultFontDirs = "${shabnam-fonts}/share/fonts/shabnam-fonts:${roboto}/share/fonts/truetype";
in rustPlatform.buildRustPackage {
  inherit (spec) pname version;
  inherit src;
  cargoRoot = "codes/apps/${app}";
  buildAndTestSubdir = "codes/apps/${app}";
  cargoLock.lockFile = src + "/codes/apps/${app}/Cargo.lock";
  buildFeatures = spec.features;
  nativeBuildInputs = [ pkg-config makeWrapper ];
  buildInputs = spec.libs;
  doCheck = false;
  env = lib.optionalAttrs (app == "wisp" || app == "settings") {
    SPECTREOS_BUILD_VERSION = lib.removeSuffix "\n" (builtins.readFile ../VERSION);
  };

  postInstall = ''
    ${spec.postInstallAssets}
    for bin in ${lib.concatStringsSep " " spec.bins}; do
      if [ -x "$out/bin/$bin" ]; then
        wrapProgram "$out/bin/$bin" \
          --prefix PATH : "${spec.extraPath}" \
          --prefix LD_LIBRARY_PATH : "/run/opengl-driver/lib:${runtimeLibPath}" \
          --set-default BHOO_FONT "${defaultFont}" \
          --set-default BHOO_FONT_DIRS "${defaultFontDirs}"
      fi
    done
  '';
}
