#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
# Host emulation only. Never package this configuration for the phone.
set -euo pipefail
umask 077
cd "$(dirname "$0")"
j=$PWD
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tools=$r/dist/os/evidence/sunfish-20261212
export PATH="$tools/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$tools/usr/bin:$PATH"
k=$w/module-virt
mkdir -p "$k"
exec 9>"$k.lock"
flock -n 9
[[ $(cat "$w/mainline.rev") == a867c0a1f40f635433ebfba772234fd41462c753 ]]
(cd "$w/combined"; sha256sum --quiet -c SHA256SUMS)
python3 -B check_config.py "$w/combined/.config"
cp "$w/combined/.config" "$k/.config"
"$w/mainline/scripts/config" --file "$k/.config" --set-str LOCALVERSION -fajita-virt \
    -e MODULES -e MODULE_SIG -e MODULE_SIG_FORCE -e MODULE_SIG_ALL -e MODULE_SIG_SHA256 \
    -d MODULE_UNLOAD -d MODULE_COMPRESS -d MODULE_FORCE_LOAD \
    -m SND_ALOOP -m NFC_NXP_NCI -m NFC_NXP_NCI_I2C -m ATH10K_SNOC -m BT_HCIUART
build=(make -s -C "$w/mainline" O="$k" ARCH=arm64 LLVM=1 -j10)
"${build[@]}" olddefconfig
python3 -B check_module_config.py "$w"
"${build[@]}" Image modules
cd "$k"
mkdir -p signed
expected=(ath10k_snoc btqca hci_uart nxp-nci nxp-nci_i2c snd-aloop)
mapfile -t objects < modules.order
[[ ${#objects[@]} == ${#expected[@]} ]]
for obj in "${objects[@]}"; do
    file=${obj%.o}.ko
    name=${file##*/}
    [[ $name == snd-aloop.ko ]] && cp "$file" signed/unsigned.ko
    scripts/sign-file sha256 certs/signing_key.pem certs/signing_key.x509 "$file" "signed/$name"
    [[ $(modinfo -F sig_hashalgo "signed/$name") == sha256 ]]
    [[ $(modinfo -F vermagic "signed/$name") == "$(cat include/config/kernel.release) "* ]]
    printf '%s dependencies %s\n' "$name" "$(modinfo -F depends "signed/$name")"
done
test -z "$(modinfo -F signer signed/unsigned.ko)"
for name in "${expected[@]}"; do
    [[ $(grep -Ec "/${name}\\.(o|ko)$" modules.order) == 1 ]]
done
sha256sum .config arch/arm64/boot/Image certs/signing_key.x509 modules.order signed/*.ko >SHA256SUMS
bash "$j/virt-inputs.sh" modules >virt.inputs
sha256sum virt.inputs >>SHA256SUMS
