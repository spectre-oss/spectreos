# SPDX-License-Identifier: GPL-2.0-only
# Sourced after the U-Boot stage has been built.
dtb=$w/fajita.dtb
if [[ ${WIRELESS_CHECK:-0} == 1 ]]; then
    [[ ${FRONT_ID:-0}${AUX_ID:-0}${MAIN_ID:-0}${TITAN_CONTROL:-0} == 0000 ]]
    radio_args=()
    if [[ ${BT_IDENTIFY:-0} == 1 ]]; then radio_args+=(--bt); fi
    if [[ ${WCN_ROM:-0} == 1 ]]; then radio_args+=(--rom); fi
    if [[ ${SNOC_CHECK:-0} == 1 ]]; then radio_args+=(--snoc); fi
    dtb=$tmp/wireless.dtb
    "$r/dist/os/evidence/sunfish-20261212/venv/bin/python" -B "$j/wireless_tree.py" "$w/fajita.dtb" "$dtb" "${radio_args[@]}"
    return 0
fi
if [[ ${DUAL_CAMERA:-0} == 1 ]]; then
    [[ ${FRONT_ID:-0}${AUX_ID:-0}${MAIN_ID:-0} == 000 ]]
    profile=dual
else
case "${FRONT_ID:-0}${AUX_ID:-0}${MAIN_ID:-0}" in
    000) return 0 ;;
    100) profile=front ;;
    010) profile=aux ;;
    001) profile=main ;;
    *) exit 2 ;;
esac
fi
[[ ${MEDIA_CHECK:-0} == 1 && ${PERIPHERALS:-0} == 1 && ${TITAN_CONTROL:-0} == 0 && $1 == --usb ]]
dtb=$tmp/$profile-id.dtb
bash "$j/front-tree.sh" "$dtb" "$profile"
"$r/dist/os/evidence/sunfish-20261212/venv/bin/python" -B "$j/check_media.py" "$w" "$dtb" "--$profile-id"
