#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
# Host checks only. This command never contacts the phone.
set -euo pipefail
cd "$(dirname "$0")"
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
py=$r/dist/os/evidence/sunfish-20261212/venv/bin/python
reviewed=$(python3 -B -c 'from verify_combined import image; print(image)')
case ${1:-} in
    --build|--repack)
        if [[ $1 == --build ]]; then
            bash platform-kernel.sh --combined
            bash combined-kernel.sh
        else
            # Reuse only the uncompressed kernel exercised in trial #126.
            (cd "$w/combined"
             sha256sum --quiet -c SHA256SUMS
             echo "19111865ed57a1bb25cb4947bdb27e6c47187cc47616b98ee02e7943373f9328  arch/arm64/boot/Image" | sha256sum --quiet -c -)
            python3 -B check_config.py "$w/combined/.config"
            python3 -B check_combined.py "$w"
        fi
        report=$(COMBINED_CHECK=1 bash uboot-image.sh --usb)
        b=${report##*$'\n'}
        ;;
    build.*)
        [[ $1 =~ ^build\.[a-zA-Z0-9]+$ ]]
        b=$w/uboot61/$1
        ;;
    *) echo "Usage: bash combined-preflight.sh --build | --repack | build.NAME" >&2; exit 2 ;;
esac
[[ $b == "$w"/uboot61/build.* ]]
printf 'Checking %s\n' "$b"
echo "$reviewed  $b/boot.img" | sha256sum --quiet -c -
(cd "$b"; sha256sum --quiet -c SHA256SUMS)
(cd "$w/combined"; sha256sum --quiet -c SHA256SUMS)
cmp "$w/combined/arch/arm64/boot/Image" "$b/Image"
python3 -B check_config.py "$w/combined/.config"
python3 -B check_combined.py "$w"
python3 -B regdb-check.py "$w" "$b/check/lib/firmware" "$w/combined"
bash test-services.sh
python3 -B test_combined.py "$w/private"
for offset in 0x80000000 0x80080000; do
    bash uboot-emulate.sh "${b##*/}" "$offset"
    "$py" -B wireless_tree.py --bt --rom --snoc "$b/handoff.dtb"
    "$py" -B check_audio.py "$w" "$b/handoff.dtb"
done
printf 'PASS host preflight only %s %s\n' "${b##*/}" "$reviewed"
