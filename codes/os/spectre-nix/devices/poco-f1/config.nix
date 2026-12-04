# Xiaomi Pocophone F1 (beryllium) OS-level customizations layered on top of common/configuration.nix.
{ lib, pkgs, ... }:
{
  imports = [
    ./modules/sensors.nix
    ./modules/usb-ssh.nix
    ./modules/phone-debug.nix
    ./modules/audio.nix
    ./modules/camera.nix
    ./modules/fingerprint-lab.nix
    ./modules/boot-reliability.nix
  ];

  networking.hostName = "specrte-nix-f1";

  spectre.wisp.extraEnv.WISP_DISPLAY_CORNER_RADIUS = "26";

  spectre.sensors.enable = true;
  spectre.phoneDebug.enable = true;
  spectre.fingerprintLab.enable = true;

  # Qualcomm WCN3990 on Poco F1 boots unconfigured until a public Bluetooth address is assigned.
  systemd.services.poco-bt-addr = {
    description = "Configure Poco F1 WCN3990 Bluetooth public address";
    after = [ "bluetooth.service" ];
    wants = [ "bluetooth.service" ];
    wantedBy = [ "multi-user.target" ];
    path = [ pkgs.bluez pkgs.coreutils pkgs.gnused ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
    };
    script = builtins.readFile ./scripts/poco-bt-addr.sh;
  };

  environment.systemPackages = [
    pkgs.megapixels
    # Use the pinned native ARM64 package so its official binary cache is
    # reusable on both the live phone and subsequent system images.
    (import pkgs.path { system = pkgs.stdenv.hostPlatform.system; }).nautilus
  ];
}
