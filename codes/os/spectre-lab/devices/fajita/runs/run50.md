# Fajita storage isolation · #50

13 December 2026. Offline review only. No partition access.

The [compiled trees](../BOARD.md) show that the board enables UFS at
1d84000 and its QMP PHY at 1d87000. [Lab](lab.dts) disables both and
keeps SDHC2 at 8804000 disabled. The pinned Lab kernel passed
`check_config.py` and all eight `test_profile.py` controls.
The resolved kernel excludes SCSI, UFS, the UFS PHY, MMC, NVMe and USB
mass storage. In both passing [USB builds](run48.md) the U-Boot config
has ENV_IS_NOWHERE and excludes BLK, UFS, MMC, SCSI, MTD, NVMe, USB,
Fastboot and saveenv. Both simulated final DTs passed `check.py`.
All three passing physical captures reported storage disabled after the
runtime DT check and unexpected block-device scan in [inventory.sh](inventory.sh).

The ignored #39 reference tree under context/linux-on-phone/op6t/reference/op6t/docs
names Samsung KLUDG4U1EA-B0C1, 128 GB UFS 2.1 (01, lines 104 and 252)
and 4096-byte sectors (02, line 280 and 06, line 27). That is consistent
with one [product option](../INVENTORY.md), but there is no verified binding
of those notes to this serial. Capacity, supplier and sector size remain
unconfirmed for this phone. Do not select storage geometry from those notes.
