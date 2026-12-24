# Google Pixel 4a (sunfish, Qualcomm SM7150) device hardware definition.
{ config, lib, pkgs, kernelSrc ? ../../../../kernel, prebuiltKernelPath ? "", firmwarePath ? "", localSunfishFirmware ? false, blobFreeExperiment ? false, ... }:
let
  hasFirmware = firmwarePath != "";
  firmwareFile = name: builtins.path { path = builtins.toPath (firmwarePath + "/" + name); };
  firmware = builtins.path {
    path = builtins.toPath firmwarePath;
    name = "sunfish-firmware-payload";
    # Keep the Bluetooth variant observed on this Pixel; filter older payloads.
    filter = import ./firmware-filter.nix { inherit lib firmwarePath; };
  };
  # Only the Linux firmware files used by this device belong to the public
  # closure. The device-specific Qualcomm payload is supplied at install time.
  commonFirmware = pkgs.callPackage ./linux-firmware.nix {};
  emptyFirmware = pkgs.runCommand "sunfish-no-firmware-experiment" {} ''
    mkdir -p "$out/lib/firmware"
  '';
in {
  imports = [
    ./stage1-nested-root.nix
  ];

  assertions = [{
    assertion = if blobFreeExperiment then !localSunfishFirmware && !hasFirmware
      else if localSunfishFirmware then !hasFirmware else hasFirmware;
    message = "Pixel 4a requires exactly one firmware mode: blob-free experiment, installer-supplied, or extracted firmwarePath.";
  }];

  mobile.device = {
    name = "google-sunfish";
    identity = { name = "Pixel 4a"; manufacturer = "Google"; };
    supportLevel = "unsupported";
    firmware = if blobFreeExperiment then emptyFirmware
      else if localSunfishFirmware then commonFirmware else pkgs.runCommand "sunfish-firmware" {} ''
      mkdir -p "$out/lib"
      cp -r ${firmware} "$out/lib/firmware"
    '';
  };

  boot.loader.external = {
    enable = true;
    installHook = pkgs.writeShellScript "install-sunfish-efi" ''
      export PATH=${lib.makeBinPath [ pkgs.coreutils pkgs.util-linux pkgs.gawk pkgs.jq pkgs.cpio pkgs.gzip pkgs.diffutils pkgs.findutils ]}
      export SUNFISH_KERNEL_PARAMS=${lib.escapeShellArg (lib.concatStringsSep " " config.boot.kernelParams)}
      export SUNFISH_LOCAL_FIRMWARE=${if localSunfishFirmware then "1" else "0"}
      ${builtins.readFile ./install-efi.sh}
    '';
  };

  mobile.system.type = "uefi";
  mobile.hardware = {
    soc = "generic-aarch64";
    ram = 6144;
    screen = { width = 1080; height = 2340; };
  };
  mobile.rootfs.shared.enabled = false;

  mobile.boot.stage-1 = {
    compression = "gzip";
    tasks = lib.optional config.mobile.boot.stage-1.usb.enable ./sunfish-usb-stage1.rb;
    # Unified mainline-based Linux kernel submodule (`codes/kernel`) built via
    # `common/kernel-builder.nix` with our repo's Kconfig fragments, or optional
    # prebuiltKernelPath override for fast host-kernel iteration.
    kernel.package = pkgs.callPackage ../../common/kernel-builder.nix {
      device = "pixel-4a";
      inherit kernelSrc prebuiltKernelPath;
    };
    # Include Adreno GMU + SQE + Zap and CDSP firmware in stage 1 so early GPU
    # and remoteproc probes succeed before root switch.
    firmware = (if blobFreeExperiment then []
      else if localSunfishFirmware then [ commonFirmware ] else [
      (pkgs.runCommand "sunfish-early-firmware" {} ''
        mkdir -p "$out/lib/firmware/qcom/sm7150/google/sunfish"
        cp ${firmwareFile "qcom/a630_gmu.bin"} "$out/lib/firmware/qcom/a630_gmu.bin"
        cp ${firmwareFile "qcom/sm7150/google/sunfish/cdsp.mbn"} "$out/lib/firmware/qcom/sm7150/google/sunfish/cdsp.mbn"
        cp ${firmwareFile "qcom/a630_sqe.fw"} "$out/lib/firmware/qcom/a630_sqe.fw"
        cp ${firmwareFile "qcom/sm7150/google/sunfish/a615_zap.mbn"} \
          "$out/lib/firmware/qcom/sm7150/google/sunfish/a615_zap.mbn"
      '')
    ]) ++ [ pkgs.wireless-regdb ];
    usb.features = [ "ncm" ];
  };

  mobile.usb = {
    mode = "gadgetfs";
    idVendor = "18D1";
    idProduct = "D001";
    gadgetfs.functions.ncm = "ncm.usb0";
  };

  hardware.deviceTree.enable = false;
  hardware.wirelessRegulatoryDatabase = lib.mkIf (localSunfishFirmware || blobFreeExperiment) true;
  # NixOS sets a new firmware search path at activation. Keep the installer
  # payload visible there alongside the public package and regulatory database.
  system.activationScripts.sunfishFirmware = lib.mkIf localSunfishFirmware {
    deps = [ "udevd" ];
    text = ''
      sunfish_firmware=/var/lib/sunfish-firmware
      if [ -e /sys/module/firmware_class/parameters/path ]; then
        ${pkgs.coreutils}/bin/mkdir -p "$sunfish_firmware"
        ${pkgs.coreutils}/bin/chmod -R u+w "$sunfish_firmware" 2>/dev/null || true
        ${pkgs.findutils}/bin/find "$sunfish_firmware" -maxdepth 4 -type f -name '*.zst' -delete 2>/dev/null || true
        ${pkgs.coreutils}/bin/cp -rfL --no-preserve=mode ${commonFirmware}/lib/firmware/. "$sunfish_firmware/"
        ${pkgs.coreutils}/bin/cp -rfL --no-preserve=mode ${pkgs.wireless-regdb}/lib/firmware/. "$sunfish_firmware/"
        printf '%s' "$sunfish_firmware" > /sys/module/firmware_class/parameters/path
      fi
    '';
  };
  hardware.enableRedistributableFirmware = lib.mkForce false;

  # Clean Pixel 4a kernel command line:
  # - stmfts.coord_map=1: verified FTM5 touch coordinate mapping (context/pixel-4a/docs/plan/touch.md)
  # - systemd.default_timeout_stop_sec=5: prevents slow shutdowns on dead ADSP glink
  # - No duplicate console=tty2 or splash (stage-1 splash disabled in config.nix for AMS581VF01 OLED safety)
  boot.kernelParams = [
    "stmfts.coord_map=1"
    "systemd.default_timeout_stop_sec=5"
  ] ++ lib.optional localSunfishFirmware "firmware_class.path=/var/lib/sunfish-firmware";
}
