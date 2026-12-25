{ device ? "poco-f1"
, panel ? "tianma"
, buildMode ? "normal"
, mobileNixos ? ./mobile-nixos
, kernelSrc ? ../../kernel
, prebuiltKernelPath ? ""
, firmwarePath ? ""
, localSunfishFirmware ? false
, blobFreeExperiment ? false
, spectreSource ? ""
, shirazSrc ? ""
, bootRescueSrc ? ""
, sshPublicKey ? ""
, cacheUrl ? "https://cache.spectre.foo"
, cachePublicKey ? "cache.spectre.foo-1:PhuFc3DCSqr3OIFfgFxamCpBPgL5akHlBk+o0xpbm18="
, ...
}@args:
let
  supportedDevices = [ "poco-f1" "pixel-4a" ];
  supportedBuildModes = [ "normal" "debug" ];
  _checkDevice =
    if builtins.elem device supportedDevices then true
    else throw "spectre-nix: unsupported device '${device}' (expected one of: ${builtins.concatStringsSep ", " supportedDevices})";
  _checkBuildMode =
    if builtins.elem buildMode supportedBuildModes then true
    else throw "spectre-nix: unsupported buildMode '${buildMode}' (expected one of: ${builtins.concatStringsSep ", " supportedBuildModes})";
  mobile =
    if builtins.isPath mobileNixos then mobileNixos
    else builtins.toPath mobileNixos;
  src =
    if spectreSource != "" then
      builtins.path { path = builtins.toPath spectreSource; name = "spectreos-app-sources"; }
    else
      null;
  rescueSrc =
    if buildMode != "debug" then
      null
    else if bootRescueSrc != "" then
      builtins.path { path = builtins.toPath bootRescueSrc; name = "spectre-boot-rescue-src"; }
    else if spectreSource != "" && builtins.pathExists (builtins.toPath (spectreSource + "/codes/utils/spectre-boot-rescue")) then
      builtins.path { path = builtins.toPath (spectreSource + "/codes/utils/spectre-boot-rescue"); name = "spectre-boot-rescue-src"; }
    else
      builtins.path { path = ../../utils/spectre-boot-rescue; name = "spectre-boot-rescue-src"; };
  deviceDir = ./devices + "/${device}";
  familyModules =
    if device == "poco-f1" then [ (mobile + "/devices/families/sdm845-mainline") ]
    else [];
  evalArgs = builtins.removeAttrs args [
    "device" "panel" "buildMode" "mobileNixos" "kernelSrc" "prebuiltKernelPath"
    "firmwarePath" "localSunfishFirmware" "blobFreeExperiment" "spectreSource" "shirazSrc" "bootRescueSrc" "sshPublicKey" "cacheUrl" "cachePublicKey"
  ];
in
assert _checkDevice;
assert _checkBuildMode;
import (mobile + "/lib/eval-with-configuration.nix") (evalArgs // {
  device = deviceDir + "/device.nix";
  configuration = familyModules ++ [
    ./common/configuration.nix
    (deviceDir + "/config.nix")
    ({ lib, pkgs, ... }:
      let
        callApp = app: pkgs.callPackage ./common/spectre-app.nix {
          inherit src app;
          roboto = pkgs.buildPackages.roboto;
          shabnam-fonts = pkgs.buildPackages.shabnam-fonts;
        };
        bundledApps = lib.genAttrs [
          "wisp" "wallpaper" "updater" "polkit" "keyboard" "settings" "files"
        ] (app: if src != null then callApp app else null);
        appVersions = lib.mapAttrs (_: package: package.version) bundledApps // {
          calendar = lib.removeSuffix "\n" (builtins.readFile (src + "/codes/apps/calendar/.version"));
        };
      in {
        environment.etc."spectreos/app-versions".text = lib.mkIf (src != null)
          (lib.concatStringsSep "\n" (lib.mapAttrsToList (app: version: "${app} ${version}") appVersions) + "\n");
        _module.args = {
          spectreDevice = device;
          spectreBuildMode = buildMode;
          f1Panel = panel;
          inherit kernelSrc prebuiltKernelPath firmwarePath localSunfishFirmware blobFreeExperiment sshPublicKey;
          bootRescuePackage =
            if buildMode == "debug" && rescueSrc != null then
              pkgs.callPackage ./common/boot-rescue-pkg.nix { src = rescueSrc; }
            else
              null;
          wispPackage = bundledApps.wisp;
          wallpaperPackage = bundledApps.wallpaper;
          updaterPackage = bundledApps.updater;
          polkitPackage = bundledApps.polkit;
          keyboardPackage = bundledApps.keyboard;
          settingsPackage = bundledApps.settings;
          filesPackage = bundledApps.files;
          shirazPackage = pkgs.callPackage ./common/shiraz-pkg.nix {
            shirazSrc =
              if shirazSrc != "" then
                builtins.path { path = builtins.toPath shirazSrc; name = "shiraz-src"; }
              else
                null;
          };
          shirazPreinstalledApks = pkgs.callPackage ./common/shiraz-preinstalled-apks.nix {};
        };
        nix.settings = lib.mkIf (cacheUrl != "" && cachePublicKey != "") {
          extra-substituters = [ cacheUrl ];
          extra-trusted-public-keys = [ cachePublicKey ];
        };
      })
  ];
})
