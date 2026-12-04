# Shared SpectreOS NixOS base configuration.
# Any OS-level change here applies automatically to all supported devices
# (Poco F1, Pixel 4a, and future ports). Device-specific hardware, kernel,
# firmware, and board quirks live under devices/<device>/.
{ lib, pkgs, ... }:
{
  imports = [
    ./modules/overlays.nix
    ./modules/wisp.nix
    ./modules/updater.nix
    ./modules/keyboard.nix
    ./modules/shiraz.nix
    ./modules/fonts.nix
    ./modules/nix-search-path.nix
    ./modules/qualcomm-shutdown.nix
    ./modules/boot-debug.nix
  ];

  # Let the phone owner select a persistent zone through systemd-timedated.
  time.timeZone = null;
  environment.etc."polkit-1/rules.d/50-wisp-device-name.rules".text = ''
    polkit.addRule(function(action, subject) {
      if (action.id === "org.freedesktop.hostname1.set-static-hostname" &&
          subject.user === "spectre" && subject.local && subject.active) {
        return polkit.Result.YES;
      }
    });
  '';
  environment.etc."polkit-1/rules.d/50-wisp-timezone.rules".source = ./modules/50-wisp-timezone.rules;

  networking.networkmanager.enable = true;

  # Retain the package database itself in the image closure, rather than a
  # reference into a build-time Nixpkgs checkout that may not be installed.
  programs.command-not-found = {
    enable = true;
    dbPath = builtins.path {
      path = pkgs.path + "/programs.sqlite";
      name = "programs.sqlite";
    };
  };
  # Cross-built Perl reports a GNU target triple; the database uses Nix names.
  environment.sessionVariables.NIX_SYSTEM = pkgs.stdenv.hostPlatform.system;

  system.stateVersion = "26.05";
  nixpkgs.config.allowUnfree = true;
  documentation.enable = false;

  # Default phone user. Devices may override authentication (e.g. authorizedKeys).
  users.users.spectre = {
    isNormalUser = true;
    initialPassword = lib.mkDefault "123456";
    extraGroups = [ "wheel" "networkmanager" "video" "render" "input" "dialout" "feedbackd" ];
  };

  mobile.boot.stage-1.kernel.useStrictKernelConfig = false;

  # Linux 7.4 replaced the C Android binder driver with Rust binder
  # (CONFIG_ANDROID_BINDER_IPC_RUST); Shiraz uses its own userspace binder.
  mobile.kernel.structuredConfig = [
    (helpers: with helpers; {
      ANDROID_BINDER_IPC = lib.mkForce (option yes);
      ANDROID_BINDERFS = lib.mkForce (option yes);
    })
  ];

  # Images are sized for userdata; grow the filesystem inside existing storage,
  # not the outer Android GPT. Devices using a custom nested-GPT loop resize
  # (such as Pixel 4a) override autoResize = lib.mkForce false.
  boot.growPartition = lib.mkForce false;
  fileSystems."/" = {
    device = lib.mkDefault "/dev/disk/by-label/NIXOS_SYSTEM";
    fsType = lib.mkDefault "ext4";
    autoResize = lib.mkDefault true;
  };

  nix.settings = {
    auto-optimise-store = true;
    keep-outputs = false;
    keep-derivations = false;
  };
  nix.gc = {
    automatic = true;
    dates = "weekly";
    options = "--delete-older-than 14d";
  };

  services.journald.extraConfig = "SystemMaxUse=64M\nRuntimeMaxUse=32M\nMaxRetentionSec=7day";
  zramSwap = { enable = true; memoryPercent = 25; algorithm = "zstd"; };

  environment.systemPackages = [ pkgs.git ];
}
