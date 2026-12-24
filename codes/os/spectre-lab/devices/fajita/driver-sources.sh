# SPDX-License-Identifier: GPL-2.0-only
# Prepare isolated source files for Kbuild without editing the pinned kernel.

prepare_ngd() {
local m=$1 src
mkdir -p "$m"
src=$w/mainline/drivers/slimbus
for f in Makefile slimbus.h; do
    cmp -s "$src/$f" "$m/$f" || cp "$src/$f" "$m/$f"
done
sed -e 's/^module_init(qcom_slim_ngd_init);/late_initcall_sync(qcom_slim_ngd_init);/' \
    -e '/^\s*ret = qcom_slim_ngd_qmi_svc_event_init(ctrl);/a\	dev_info(dev, "ngd-lab QMI lookup registration=%d\\n", ret);' \
    -e '/^\s*ret = slim_register_controller(\&ctrl->ctrl);/a\		dev_info(ctrl->dev, "ngd-lab controller registration=%d\\n", ret);' \
    "$src/qcom-ngd-ctrl.c" >"$m/new.c"
grep -Fx 'late_initcall_sync(qcom_slim_ngd_init);' "$m/new.c"
[[ $(grep -c ngd-lab "$m/new.c") == 2 ]]
cmp -s "$m/new.c" "$m/qcom-ngd-ctrl.c" || cp "$m/new.c" "$m/qcom-ngd-ctrl.c"
}

prepare_wcn() {
local m=$1 src
mkdir -p "$m"
src=$w/mainline/drivers/bluetooth
for f in Makefile hci_uart.h btqca.h; do
    cmp -s "$src/$f" "$m/$f" || cp "$src/$f" "$m/$f"
done
patch -s --fuzz=0 -o "$m/new.c" "$src/hci_qca.c" < "$j/wcn-rom.patch"
cmp -s "$m/new.c" "$m/hci_qca.c" || cp "$m/new.c" "$m/hci_qca.c"
if [[ ${2:-0} == 1 ]]; then
    cmp -s fajita-board.c "$m/fajita-board.c" || cp fajita-board.c "$m/"
fi
}
