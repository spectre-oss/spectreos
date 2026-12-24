# SPDX-License-Identifier: GPL-3.0-only
# Included in the USB-only initramfs after the inventory checks.
describe() {
    bytes=$(/bin/usb-export "$1")
    digest=$(sha256sum "$1")
    echo "$2=$bytes ${digest%% *}"
}
describe /fixture payload >/tmp/fixture-info
while :; do
    /bin/log-snapshot > /tmp/messages
    describe /tmp/messages log >/tmp/log-info
    {
        cat /tmp/report /tmp/fixture-info /tmp/log-info /fixture
        echo FAJITA_LAB_END
        cat /tmp/messages
    } > /dev/ttyGS0 || :
    /bin/usb-export
done
