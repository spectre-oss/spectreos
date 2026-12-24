# WCN3990 readiness on Fajita

The #115 audit in audit_firmware.py checks the simulated handoff against
the known boot build. Both radio nodes are enabled. BT, WIRELESS and
WLAN are off in the corresponding config. The MSS node is disabled.
Repeating this image cannot identify either controller at runtime.

## Bluetooth first

The serial@898000 child uses qcom,wcn3990-bt on GENI UART6. GENI and
serdev are built in. Check BT, BT_HCIUART, BT_HCIUART_QCA and BT_QCA in
a separate Lab build. Start with a driver registration test with the
controller disabled, then distinguish UART binding from an HCI response.
Avoid discovery, pairing and radio traffic during the identification test.

In drivers/bluetooth/btqca.c the WCN3990 patch suffix is derived from
((soc_ver & 0xf00) >> 4) | (soc_ver & 0xf). Record the real controller
version before selecting qca/crbtfw%02x.tlv. The explicit DT NVM file
resolves to qca/OnePlus/enchilada/crnv21.bin. The archived package lists
postmarketos/qca/crbtfw21.tlv and qca/oneplus6/crnv21.bin relative to
lib/firmware. Neither is the literal default lookup. The 21 suffix is
a candidate. No ROM version was read from this handset.

## Wi-Fi

The wifi@18800000 SNOC node carries the 8-bit host capability quirk and
oneplus_sdm845 calibration variant. Check ATH10K_SNOC, ATH10K, MAC80211,
CFG80211 and the QMI transport. Keep modem bring-up separate. The archived
wlanmdsp.mbn reference alone cannot supply a running WLFW service.

In drivers/net/wireless/ath/ath10k/qmi.c the lookup uses service 0x45,
version 1, instance argument 0. Obtain valid board and chip IDs from
the capability response. Missing fields can produce ff placeholders.
For ath10k/WCN3990/hw1.0/board-2.bin core.c constructs these keys in
order with lowercase hexadecimal IDs and no 0x prefix.

1. bus=snoc,qmi-board-id=B,qmi-chip-id=C,variant=oneplus_sdm845
2. bus=snoc,qmi-board-id=B,qmi-chip-id=C
3. bus=snoc,qmi-board-id=B

Record the actual match before claiming calibration. The archived
wiki_issue_3486.txt logs describe other runs. They cannot establish
this phone's IDs. Association and Bluetooth profiles remain untested.

[Combined registration trial](run117.md) passed with both controllers disabled.

[Bluetooth identification and signed database results](run119.md) confirm ROM 0x0201 and the crbtfw21.tlv request.

[SNOC trial](run118.md) confirmed driver binding and no advertised WLFW v1 service with MSS disabled.

[Offline modem and WLFW dependency audit](run123.md) covers the service path, package references and remaining SIM and GNSS questions.
