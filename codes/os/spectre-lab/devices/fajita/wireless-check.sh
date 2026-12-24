#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tools=$r/dist/os/evidence/sunfish-20261212
export PATH="$tools/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$tools/usr/bin:$PATH"
# Compile only the radio subsystems. This does not produce a boot image.
case ${1:-} in
    ipa) want=(QCOM_IPA QCOM_QMI_HELPERS QCOM_Q6V5_MSS QRTR QRTR_SMD)
        targets=(drivers/net/ipa/) ;;
    rmnet) want=(ETHERNET NET_VENDOR_QUALCOMM RMNET)
        targets=(drivers/net/ethernet/qualcomm/rmnet/) ;;
    bt) want=(BT BT_HCIUART BT_HCIUART_SERDEV BT_HCIUART_QCA BT_QCA)
        targets=(drivers/bluetooth/ net/bluetooth/) ;;
    wifi) want=(WIRELESS CFG80211 MAC80211 WLAN WLAN_VENDOR_ATH ATH10K ATH10K_SNOC)
        targets=(drivers/net/wireless/ath/ath10k/ net/mac80211/ net/wireless/) ;;
    *) exit 2 ;;
esac
k=$w/check-$1
mkdir -p "$k"
exec 9>"$k.lock"
flock -n 9
build=(make -s -C "$w/mainline" O="$k" ARCH=arm64 LLVM=1 -j8)
key=$(sha256sum "$w/platform-kernel/.config" "$0")
if [[ ! -s $k/.config || ! -f $k/inputs || $(cat "$k/inputs") != "$key" ]] ||
   ! (cd "$k" && sha256sum --quiet -c config.sha256); then
    cp "$w/platform-kernel/.config" "$k/.config"
    opts=()
    for symbol in "${want[@]}"; do opts+=(-e "$symbol"); done
    "$w/mainline/scripts/config" --file "$k/.config" "${opts[@]}"
    "${build[@]}" olddefconfig
    (cd "$k" && sha256sum .config > config.sha256)
    printf '%s\n' "$key" > "$k/inputs"
fi
for symbol in "${want[@]}"; do grep -Fx "CONFIG_$symbol=y" "$k/.config"; done
"${build[@]}" "${targets[@]}"
case $1 in
    ipa) dir=drivers/net/ipa
        objects=(ipa_main ipa_modem ipa_qmi gsi data/ipa_data-v3.5.1 reg/ipa_reg-v3.5.1 reg/gsi_reg-v3.5.1) ;;
    rmnet) dir=drivers/net/ethernet/qualcomm/rmnet
        objects=(rmnet_config rmnet_handlers rmnet_map_data) ;;
    bt) dir=drivers/bluetooth
        objects=(hci_qca hci_serdev btqca) ;;
    wifi) dir=drivers/net/wireless/ath/ath10k
        objects=(snoc qmi core) ;;
esac
for obj in "${objects[@]}"; do
    test -s "$k/$dir/$obj.o"
    llvm-ar t "$k/$dir/built-in.a" | grep -Fx "$k/$dir/$obj.o"
done
