#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tools=$r/dist/os/evidence/sunfish-20261212
export PATH="$tools/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$tools/usr/bin:$PATH"
(cd "$w"; sha256sum --quiet -c SHA256SUMS)
k=$w/platform-kernel
base=$w/kernel
options=(-e QCOM_LMH)
case ${1:-} in
    --venus-check)
        base=$k
        k=$w/venus-check
        (cd "$base"; sha256sum --quiet -c SHA256SUMS)
        options+=(-e MEDIA_SUPPORT -e MEDIA_SUPPORT_FILTER -e MEDIA_PLATFORM_SUPPORT -e VIDEO_DEV -e MEDIA_PLATFORM_DRIVERS -e V4L_MEM2MEM_DRIVERS -e VIDEO_QCOM_VENUS -d MEDIA_CAMERA_SUPPORT)
        ;;
    --haptic-check)
        base=$k
        k=$w/haptic-check
        (cd "$base"; sha256sum --quiet -c SHA256SUMS)
        options+=(-e INPUT_FF_MEMLESS)
        ;;
    --wcn)
        base=$w/wireless-kernel
        k=$w/wcn-kernel
        (cd "$base"; sha256sum --quiet -c SHA256SUMS)
        options+=(-e POWER_SEQUENCING_QCOM_WCN)
        ;;
    --wireless)
        base=$k
        k=$w/wireless-kernel
        (cd "$base"; sha256sum --quiet -c SHA256SUMS)
        options+=(-e BT -e BT_HCIUART -e BT_HCIUART_QCA -e WIRELESS -e CFG80211 -e MAC80211 -e WLAN -e WLAN_VENDOR_ATH -e ATH10K -e ATH10K_SNOC)
        ;;
    --audio|--combined)
        base=$k
        k=$w/audio-kernel
        if [[ $1 == --combined ]]; then
            base=$w/wcn-kernel
            k=$w/combined-base
            options+=(-e NFC -e NFC_NCI -e NFC_NXP_NCI -e NFC_NXP_NCI_I2C)
        fi
        (cd "$base"; sha256sum --quiet -c SHA256SUMS)
        options+=(-e SOUND -e SND -e SND_DRIVERS -e SND_ALOOP -e SND_SOC -e SND_SOC_QCOM
                  -e SOUNDWIRE -e SOUNDWIRE_QCOM -e MFD_WCD934X -e SND_SOC_WCD934X
                  -e SND_SOC_SDM845 -d SND_USB -d SND_PCI -d SND_ARM -d SND_SPI
                  -d SND_HDA -d SND_SOC_ALL_CODECS -d SND_SEQUENCER -d SND_OSSEMUL)
        ;;
    --nfc)
        base=$k
        k=$w/nfc-kernel
        (cd "$base"; sha256sum --quiet -c SHA256SUMS)
        options+=(-e NFC -e NFC_NCI -e NFC_NXP_NCI -e NFC_NXP_NCI_I2C)
        ;;
    "") ;;
    *) exit 2 ;;
esac
mkdir -p "$k"
exec 9>"$k.lock"
flock -n 9
if [[ ! -e $k/.config ]]; then cp -a "$base/." "$k/"; fi
cp "$base/.config" "$k/.config"
"$w/mainline/scripts/config" --file "$k/.config" "${options[@]}"
make -s -C "$w/mainline" O="$k" ARCH=arm64 LLVM=1 -j8 olddefconfig
grep -Fx CONFIG_QCOM_LMH=y "$k/.config"
if [[ ${1:-} == --venus-check ]]; then
    grep -Fx CONFIG_VIDEO_QCOM_VENUS=y "$k/.config"
    grep -Fx "# CONFIG_MEDIA_CAMERA_SUPPORT is not set" "$k/.config"
fi
if [[ ${1:-} == --nfc ]]; then
    grep -Fx CONFIG_NFC_NXP_NCI_I2C=y "$k/.config"
fi
python3 -B check_config.py "$k/.config"
make -s -C "$w/mainline" O="$k" ARCH=arm64 LLVM=1 -j8 Image.gz
(cd "$k"; sha256sum .config arch/arm64/boot/Image{,.gz} > SHA256SUMS)
