#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
# Print a deterministic manifest of the selected virtual driver sources.
set -euo pipefail
cd "$(dirname "$0")"
w=$(realpath ../../../../../dist/os/spectre-lab/fajita)
sha256sum virt-inputs.sh "$w/mainline.rev"
case "$1" in
    slider)
        sha256sum slider-kernel.sh slider-contacts.inc "$w/kernel/.config" \
            "$w/mainline"/{drivers/input/keyboard/gpio_keys.c,drivers/gpio/gpio-sim.c,kernel/irq/irq_sim.c}
        ;;
    wake)
        sha256sum serial-wake.sh serial-wake.patch "$w/kernel/.config" \
            "$w/mainline"/drivers/usb/{class/cdc-acm.[ch],gadget/udc/dummy_hcd.c,gadget/function/u_serial.[ch]}
        ;;
    modules)
        sha256sum module-kernel.sh check_module_config.py "$w/combined/.config" \
            "$w/mainline"/drivers/{bluetooth/{btqca,hci_qca,hci_h4,hci_ldisc,hci_serdev}.c,nfc/nxp-nci/*.c,net/wireless/ath/ath10k/{snoc,qmi}.c} \
            "$w/mainline/sound/drivers/aloop.c"
        ;;
    *) exit 2 ;;
esac
