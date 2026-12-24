#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
out=$PWD/dist/os/spectre-lab/kernel
e=$PWD/dist/os/evidence/sunfish-20261212
export PATH="$e/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$e/usr/bin:$PATH"
mkdir -p "$out"
mk=(make -s -C codes/kernel O="$out" ARCH=arm64 LLVM=1 -j"${JOBS:-$(nproc)}")
if [[ ! -f "$out/.config" || ${1:-} == configure ]]; then
 cp "${BASE_CONFIG:-$e/continuation/integrated103-build/kernel-pixel-4a/out/config}" "$out/.config"
 args=()
 for opt in DEBUG_INFO DEBUG_KERNEL DEBUG_FS FTRACE KPROBES PERF_EVENTS BPF_SYSCALL IKCONFIG KEXEC COREDUMP MODULE_SIG NETFILTER WIRELESS WLAN BT CAN NET_VENDOR_QUALCOMM ETHERNET SOUND MEDIA_SUPPORT DVB_CORE SCSI_UFSHCD SCSI ATA NVME_CORE MMC MTD MD BLK_DEV_LOOP EXT4_FS BTRFS_FS F2FS_FS FAT_FS NETWORK_FILESYSTEMS NFS_FS CIFS VIRTUALIZATION VIRTIO_MENU PCI DRM_MSM_DP DRM_MSM_GPU_STATE HID_USB USB_STORAGE INPUT_JOYSTICK INPUT_TABLET LEDS_TRIGGER_HEARTBEAT; do
    args+=(--disable "$opt")
 done
 codes/kernel/scripts/config --file "$out/.config" "${args[@]}" --enable DEBUG_INFO_NONE --set-str LOCALVERSION -sunfish-lab --disable LOCALVERSION_AUTO
 "${mk[@]}" olddefconfig
fi
for opt in ARCH_QCOM PINCTRL_SM7150 INTERCONNECT_QCOM_SM7150 RD_GZIP BLK_DEV_INITRD EFI_ZBOOT DEVTMPFS DRM_MSM_DSI DRM_MSM_DPU DRM_PANEL_SAMSUNG_AMS581VF01 TOUCHSCREEN_STMFTS USB_DWC3_QCOM USB_CONFIGFS_NCM USB_CONFIGFS_ACM MODULES MODULE_UNLOAD SYSCON_REBOOT_MODE; do
 grep -qx "CONFIG_$opt=y" "$out/.config" || { echo "Missing $opt"; exit 1; }
done
time "${mk[@]}" vmlinuz.efi qcom/sm7150-google-sunfish.dtb
