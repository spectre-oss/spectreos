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

  # The phone image has no ext4 dir_index. Deduplicating on every import
  # scans the large .links directory once per file on the build path.
  nix.settings.auto-optimise-store = lib.mkForce false;

  # Reserve Wi-Fi capacity for the shell, DNS and interactive apps during
  # upgrades. Nix applies the rate per download, independently of build cores.
  nix.settings.max-substitution-jobs = lib.mkDefault 1;
  nix.settings.download-speed = lib.mkDefault 2048;

  # Let both clusters idle between frames and scale up under load.
  powerManagement.cpuFreqGovernor = "schedutil";

  # On WCN3990 an association timeout can take 25 seconds. Try another
  # eligible profile sooner and keep the radio awake while associated.
  networking.networkmanager = {
    wifi.powersave = false;
    settings.main.autoconnect-retries-default = 2;
    # Mutable profiles stay on the persistent root filesystem. Only the
    # directory name enters the Nix store, never a network or credential.
    settings.keyfile.path = "/etc/NetworkManager/system-connections";
  };

  spectre.wisp.extraEnv.WISP_DISPLAY_CORNER_RADIUS = "26";
  # Avoid continuous TEE verification while the phone is already unlocked.
  spectre.wisp.extraEnv.WISP_FINGERPRINT_PREWARM = "0";
  # The Goodix TEE shares its secure monitor with the GPU. Permit a
  # single check per lock-screen tap, including after a failed match.
  spectre.wisp.extraEnv.WISP_FINGERPRINT_ON_DEMAND = "1";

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
