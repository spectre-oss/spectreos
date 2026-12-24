# SpectreOS Lab · Xiaomi Pocophone F1 (`beryllium`)

Follow the [phone bring-up workflow](../../DEVICE-BRINGUP.md).
Use [INVENTORY.md](INVENTORY.md) and [HANDOFF.md](HANDOFF.md) for current hardware status and working boundaries.

**U-Boot and kernel boot → display → USB data export → remaining drivers and all kernel modules → full SpectreOS boot.**

## Build the RAM-only Lab baseline offline

```sh
make -C codes/os/spectre-lab/devices/beryllium image
(cd dist/os/spectre-lab/beryllium && sha256sum -c SHA256SUMS)
```

* Uses pinned `codes/kernel` commit `0e88e0c95` (Linux `7.4.0-rc4-beryllium-lab`) built with `/usr/lib/llvm22/bin`.
* Uses pure static ARM64 C initramfs (`aarch64-linux-gnu-gcc -static`, no BusyBox tarball required) with an independent 35 s watchdog calling `reboot("bootloader")`.
* Packs Android boot v0 (`--pagesize 4096 --second_offset 0x00f00000`) with `Image.gz` + appended `beryllium.dtb` (`< 64 MiB`).
* Storage (`ufs@1d84000`, `phy@1d87000`, `mmc@8804000`) and remoteproc/video nodes (`adsp_pas`, `cdsp_pas`, `mss_pil`, `slpi_pas`, `ipa`, `venus`) are disabled in [kernel/lab.dts](kernel/lab.dts).

## Supervised RAM-only boot and recovery

* Guarded launcher: `bash codes/os/spectre-lab/devices/beryllium/tests/ram-trial.sh`
* Verifies the recorded Fastboot serial (`dist/os/spectre-lab/beryllium/private/serial`), `product:beryllium`, `unlocked:yes`, and `SHA256SUMS` before issuing `fastboot boot` (never `flash`).
* Captures framed kernel logs, hardware inventory, KMS display state, and 64 KiB SHA-256 payload over `/dev/ttyACM0`, then confirms return of the same Fastboot serial.
* Manual recovery if ever needed: hold Volume Down + Power until Fastboot appears.
