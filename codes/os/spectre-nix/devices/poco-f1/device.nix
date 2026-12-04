# Xiaomi Pocophone F1 (beryllium, Qualcomm SDM845) device hardware definition.
# Note: mobile-nixos sdm845-mainline family module is imported by ../../default.nix.
{ config, lib, pkgs, f1Panel ? "tianma", kernelSrc ? ../../../../kernel, ... }:
{
  assertions = [{
    assertion = builtins.elem f1Panel [ "tianma" "ebbg" ];
    message = "Choose PANEL=tianma or PANEL=ebbg";
  }];

  mobile.device = {
    name = "xiaomi-beryllium";
    identity = { name = "Pocophone F1"; manufacturer = "Xiaomi"; };
    supportLevel = "unsupported";
    firmware = pkgs.callPackage ./firmware {};
  };

  mobile.hardware = {
    ram = 6 * 1024;
    screen = { width = 1080; height = 2246; };
  };

  # Unified mainline-based Linux kernel submodule (`codes/kernel`) built via
  # `common/kernel-builder.nix` with our repo's Kconfig fragments.
  mobile.boot.stage-1.kernel.package = lib.mkForce (pkgs.callPackage ../../common/kernel-builder.nix {
    device = "poco-f1";
    inherit kernelSrc;
    fingerprintBringup = config.spectre.fingerprintLab.enable;
    irBringup = true;
  });

  # Linux 7.1 uses the vendor-qualified firmware directory. Keep only early
  # remote-processor/GPU, amplifier, Bluetooth, and Wi-Fi firmware in the initrd;
  # the modem and SLPI start in stage 2.
  mobile.boot.stage-1.firmware = lib.mkForce [
    (pkgs.runCommand "beryllium-initrd-firmware" {} ''
      mkdir -p $out/lib/firmware/qcom $out/lib/firmware/qca
      cp -r ${config.mobile.device.firmware}/lib/firmware/ath10k $out/lib/firmware/
      cp ${config.mobile.device.firmware}/lib/firmware/qca/{crbtfw21.tlv,crnv21.bin} $out/lib/firmware/qca/
      cp ${pkgs.wireless-regdb}/lib/firmware/regulatory.db* $out/lib/firmware/
      cp ${config.mobile.device.firmware}/lib/firmware/tas2559_uCDSP.bin $out/lib/firmware/
      cp -r ${config.mobile.device.firmware}/lib/firmware/qcom/sdm845 $out/lib/firmware/qcom/
      cp ${config.mobile.device.firmware}/lib/firmware/qcom/a630_{sqe.fw,gmu.bin} $out/lib/firmware/qcom/
      chmod -R u+w $out
      find $out/lib/firmware/qcom/sdm845 -name modem.mbn -delete
      find $out/lib/firmware/qcom/sdm845 -name slpi.mbn -delete
    '')
  ];

  mobile.system.android = {
    device_name = "beryllium";
    ab_partitions = false;
    system_partition_destination = "userdata";
    appendDTB = lib.mkForce [ "dtbs/qcom/sdm845-xiaomi-beryllium-${f1Panel}.dtb" ];
    bootimg.flash.offset_second = lib.mkForce "0x00f00000";
  };

  hardware.enableRedistributableFirmware = lib.mkForce false;
  boot.kernelParams = [ "console=tty0" ];
}
