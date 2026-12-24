# Google Pixel 4a (sunfish, SM7150) OS-level customizations layered on top of
# common/configuration.nix. Incorporates the hardware bring-up lessons recorded
# in context/pixel-4a (audio boot-hang blacklist, AMS581VF01 OLED splash rule,
# firewall reverse-path handling, USB NCM SSH, haptics, fingerprint, camera).
{ config, lib, pkgs, localSunfishFirmware ? false, blobFreeExperiment ? false, sshPublicKey ? "", ... }:
let
  # The lab client and both daemons depend on the signed FPC application.
  # Keep the entire helper directory out of the blob-free system closure.
  enableFingerprintLab = !blobFreeExperiment;
  fingerprint = ./hardware/fingerprint;
  fingerprintCli = pkgs.writeShellScriptBin "sunfish-fpc" ''
    exec ${pkgs.python3}/bin/python3 ${fingerprint}/linux-client.py "$@"
  '';
  # Mobile NixOS's overlay pins qrtr/tqftpserv to 2020-02-07, which rejects Pixel 4a
  # modem paths (/readonly/vendor/firmware_mnt/image/wlanmdsp.mbn). Use Nixpkgs's
  # modern linux-msm/qrtr + linux-msm/tqftpserv (1.1-unstable-2025-08-01) instead.
  qrtrPkg = pkgs.callPackage (pkgs.path + "/pkgs/by-name/qr/qrtr/package.nix") {};
  tqftpservPkg = (pkgs.callPackage (pkgs.path + "/pkgs/by-name/tq/tqftpserv/package.nix") {
    qrtr = qrtrPkg;
  }).overrideAttrs (_: {
    postPatch = ''
      substituteInPlace translate.c --replace-fail '/lib/firmware/' '/run/current-system/sw/share/uncompressed-firmware/'
    '';
  });
in {
  networking.hostName = "spectre-nix-p4a";

  # --- Pixel 4a Boot Stability Fixes (from context/pixel-4a) ---

  # 1. Prevent early boot RCU stall & watchdog reset caused by autoloading
  #    CS35L41 / sm8250 / LPASS clock & LPI pinctrl modules before userspace is up
  #    (context/pixel-4a/scripts/sunfish-sound-blacklist.conf & docs/plan/spectre-u.md).
  boot.blacklistedKernelModules = [
    "snd_soc_cs35l41_i2c"
    "snd_soc_cs35l41"
    "snd_soc_cs35l41_lib"
    "snd_soc_sm8250"
    "lpasscorecc_sc7180"
    "pinctrl_lpass_lpi"
    "pinctrl_sm7150_lpass_lpi"
    # IPA network offload silently cold-resets sunfish right after
    # "IPA driver setup completed" (context/pixel-4a Mobian notes); not needed.
    "ipa"
  ];

  # 2. Do not run Mobile NixOS stage-1 DRM/fbcon boot-splash on Pixel 4a.
  #    The AMS581VF01 OLED panel + simple-framebuffer handoff breaks on fbcon
  #    unbind/rebind or DRM DPMS-off transitions (context/pixel-4a/docs/device-info/display.md).
  mobile.beautification = {
    splash = lib.mkForce false;
    silentBoot = lib.mkForce false;
  };

  # 3. Ensure NixOS firewall starts cleanly (disable rpfilter reverse-path check
  #    while unified common-nixos.config also enables STATE/LIMIT/PKTTYPE/RPFILTER).
  networking.firewall.checkReversePath = false;

  # --- Shared Wisp / Camera environment ---
  spectre.wisp.extraEnv = {
    WISP_DISPLAY_CORNER_RADIUS = "28";
    LIBCAMERA_IPA_CONFIG_PATH = "/etc/libcamera/ipa/simple";
  };

  # --- Authentication ---
  # When an SSH public key is provided at build time, enable key-only USB SSH
  # and passwordless sudo for bring-up while keeping the local Wisp unlock PIN.
  security.sudo.wheelNeedsPassword = sshPublicKey == "";
  # sshPublicKey may hold several keys, one per line (SSH_PUBLIC_KEY_FILE).
  users.users.spectre.openssh.authorizedKeys.keys =
    lib.filter (k: k != "") (map lib.trim (lib.splitString "\n" sshPublicKey));

  # --- Hardware drivers & userspace bridges ---
  boot.kernelModules = [ "slg51000-regulator" "i2c-dev" "uinput" ];

  services.udev.extraRules = ''
    KERNEL=="udmabuf", GROUP="video", MODE="0660"

    # rmtfs opens modem_fsg/modem_fsc; Pixel 4a GPT labels are fsg/fsc
    # (context/pixel-4a 90-sunfish-rmtfs.rules & 65-rmtfs.rules).
    ACTION=="add|change", SUBSYSTEM=="block", ENV{ID_PART_ENTRY_NAME}=="fsg", SYMLINK+="disk/by-partlabel/modem_fsg"
    ACTION=="add|change", SUBSYSTEM=="block", ENV{ID_PART_ENTRY_NAME}=="fsc", SYMLINK+="disk/by-partlabel/modem_fsc"
    ACTION=="add", KERNEL=="qcom_rmtfs_mem*", TAG+="systemd", ENV{SYSTEMD_WANTS}+="rmtfs.service"

    # Apply factory WLAN MAC from CDT NV (/proc/device-tree/chosen/cdt/cdb2/wlan_mac1)
    # when ath10k_snoc registers wlan0 (context/pixel-4a/docs/device-info/wifi.md).
    ACTION=="add", SUBSYSTEM=="net", KERNEL=="wlan0", TAG+="systemd", ENV{SYSTEMD_WANTS}+="sunfish-wlan-mac.service"
    ACTION=="add", SUBSYSTEM=="net", KERNEL=="wld0", TAG+="systemd", ENV{SYSTEMD_WANTS}+="sunfish-wlan-mac.service"
  '';

  environment.etc."libcamera/ipa/simple/imx363.yaml".source = ./hardware/camera/imx363.yaml;
  environment.etc."libcamera/ipa/simple/imx355.yaml".source = ./hardware/camera/imx355.yaml;
  environment.sessionVariables.LIBCAMERA_IPA_CONFIG_PATH = "/etc/libcamera/ipa/simple";
  environment.pathsToLink = lib.optionals (!localSunfishFirmware && !blobFreeExperiment) [ "/share/uncompressed-firmware" ];
  environment.extraSetup = lib.mkIf localSunfishFirmware ''
    mkdir -p "$out/share"
    ln -sfn /var/lib/sunfish-firmware "$out/share/uncompressed-firmware"
  '';

  environment.systemPackages = (with pkgs; [
    # Waypipe uses a native Cargo build under Meson. Use the pinned target package.
    (import pkgs.path { system = pkgs.stdenv.hostPlatform.system; }).waypipe
    libcamera
    v4l-utils
    mesa-demos
    vulkan-tools
    qrtr
    libqmi
  ]) ++ lib.optional enableFingerprintLab fingerprintCli
     ++ lib.optionals (!localSunfishFirmware && !blobFreeExperiment) [
    (pkgs.runCommand "sunfish-uncompressed-firmware" {} ''
      mkdir -p "$out/share"
      ln -s ${config.mobile.device.firmware}/lib/firmware "$out/share/uncompressed-firmware"
    '')
  ];

  hardware.bluetooth.enable = true;
  # Mainline ST NCI transport uses the Linux NFC stack. Keep the adapter
  # powered off until a deliberate tag test; no Android HAL update files.
  services.neard = {
    enable = true;
    settings.General = {
      DefaultPowered = false;
      ConstantPoll = false;
    };
  };
  systemd.services.neard.wantedBy = [ "multi-user.target" ];
  networking.modemmanager.enable = true;

  # The kernel supplies the QRTR registry. rmtfs owns modem startup on sunfish.
  # Writable EFS (-P -s without -r) matches context/pixel-4a rmtfs.service.d/writable.conf.
  systemd.services.rmtfs = {
    description = "Qualcomm modem remote filesystem";
    after = [ "local-fs.target" "tqftpserv.service" ];
    wants = [ "tqftpserv.service" ];
    wantedBy = [ "multi-user.target" ];
    unitConfig.ConditionPathExists = "/dev/qcom_rmtfs_mem1";
    serviceConfig = {
      ExecStart = "${pkgs.rmtfs}/bin/rmtfs -P -s";
      Restart = "on-failure";
      RestartSec = 2;
    };
  };
  systemd.services.tqftpserv = {
    description = "Qualcomm firmware file service";
    after = [ "local-fs.target" ];
    wantedBy = [ "multi-user.target" ];
    serviceConfig = {
      ExecStart = "${tqftpservPkg}/bin/tqftpserv";
      Restart = "on-failure";
      RestartSec = 2;
    };
  };
  systemd.services.sunfish-wlan-mac = {
    description = "Configure Pixel 4a factory WLAN MAC from CDT";
    before = [ "NetworkManager.service" "wpa_supplicant.service" ];
    path = [ pkgs.coreutils pkgs.gnugrep pkgs.gnused pkgs.iproute2 ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
    };
    script = builtins.readFile ./hardware/sunfish-wlan-mac.sh;
  };
  # Qualcomm WCN3990 on Pixel 4a boots unconfigured until a public Bluetooth address is assigned.
  systemd.services.sunfish-bt-addr = {
    description = "Configure Pixel 4a WCN3990 Bluetooth public address";
    after = [ "bluetooth.service" ];
    wants = [ "bluetooth.service" ];
    wantedBy = [ "multi-user.target" ];
    path = [ pkgs.bluez pkgs.coreutils pkgs.gnused ];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
    };
    script = builtins.readFile ./hardware/sunfish-bt-addr.sh;
  };

  services.openssh = {
    enable = true;
    openFirewall = false;
    settings = {
      PasswordAuthentication = false;
      PermitRootLogin = "no";
    };
  };
  networking.firewall.interfaces.usb0.allowedTCPPorts = [ 22 ];
  networking.firewall.interfaces.usb0.allowedUDPPorts = [ 67 ];
  services.dnsmasq = {
    enable = true;
    resolveLocalQueries = false;
    settings = {
      port = 0;
      interface = "usb0";
      bind-dynamic = true;
      dhcp-range = "172.16.42.10,172.16.42.200,255.255.255.0,1h";
      # The host keeps its existing internet gateway and DNS servers.
      dhcp-option = [ "option:router" "option:dns-server" ];
    };
  };
  networking.networkmanager.unmanaged = [ "interface-name:usb0" ];
  networking.interfaces.usb0.ipv4.addresses = [{ address = "172.16.42.1"; prefixLength = 24; }];

  systemd.services.sunfish-haptic-ff = {
    description = "Pixel 4a DRV2624 force-feedback bridge";
    wantedBy = [ "multi-user.target" ];
    before = [ "wisp.service" ];
    # A missing I2C node must trigger the service retry; a failed condition
    # skips the unit permanently if the controller appears later in boot.
    serviceConfig = {
      ExecStart = "${pkgs.python3}/bin/python3 ${./hardware/sunfish-haptic-ff.py}";
      Restart = "on-failure";
      RestartSec = 10;
    };
  };

  systemd.services.sunfish-fpc-storage = lib.mkIf enableFingerprintLab {
    description = "Pixel 4a fingerprint secure storage listener";
    wantedBy = [ "multi-user.target" ];
    unitConfig.ConditionPathExists = "/dev/sunfish-fpc-storage";
    serviceConfig = {
      Type = "notify";
      ExecStart = "${pkgs.python3}/bin/python3 ${fingerprint}/storage-daemon.py";
      Restart = "on-failure";
      RestartSec = 2;
      TimeoutStartSec = 45;
      NoNewPrivileges = true;
      ProtectHome = true;
      StateDirectory = "mamal-fingerprint";
      StateDirectoryMode = "0700";
      UMask = "0077";
    };
  };

  # Unified Pixel 4a fingerprint service: exposes /run/spectre-fingerprint/control.sock
  # for Wisp Touch ID and polls rear-sensor swipe-down/up gestures (module 8) to
  # open/close Wisp's notification shade via stmfts touch injection.
  systemd.services.sunfish-fpc-service = lib.mkIf enableFingerprintLab {
    description = "Pixel 4a fingerprint hardware & swipe-to-shade service";
    after = [ "local-fs.target" "sunfish-fpc-storage.service" ];
    requires = [ "sunfish-fpc-storage.service" ];
    wantedBy = [ "graphical.target" ];
    unitConfig.ConditionPathExists = "/sys/bus/platform/devices/sunfish-fpc/control";
    serviceConfig = {
      ExecStart = "${pkgs.python3}/bin/python3 ${fingerprint}/sunfish-fpc-service.py --user spectre";
      RuntimeDirectory = "spectre-fingerprint";
      RuntimeDirectoryMode = "0755";
      Restart = "on-failure";
      RestartSec = 3;
      TimeoutStopSec = 10;
    };
  };
}
