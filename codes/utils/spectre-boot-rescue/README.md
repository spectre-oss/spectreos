# spectre-boot-rescue

Clean-room Rust boot-rescue, stage watchdog, boot-log collector, and USB Mass Storage (UMS) Bulk-Only Transport gadget for SpectreOS `debug` builds.

## Architecture

`spectre-boot-rescue` provides an autonomous on-device recovery environment when stage-1 or stage-2 boot fails or times out:

- **`ums_protocol`**: Clean-room USB Mass Storage Bulk-Only Transport (BOT 1.0) state machine and SCSI SBC-2/SPC-3 command processor supporting multiple LUNs, 512-byte and 4096-byte logical block sizes, 6/10/12/16-byte `READ`/`WRITE`, `INQUIRY` (standard + EVPD `0x00`/`0x80`/`0x83`), `MODE SENSE (6)/(10)`, `READ CAPACITY (10)/(16)`, `READ FORMAT CAPACITIES`, `VERIFY (10)`, `SYNCHRONIZE CACHE (10)`, `REQUEST SENSE`, `TEST UNIT READY`, `START STOP UNIT`, `PREVENT ALLOW MEDIUM REMOVAL`, and BOT 13-case residue handling.
- **`fat32_rescue`**: Pure-Rust in-memory R/W FAT32 disk image generator and live FAT32 directory/chain parser/writer (`SPECTRE_DBG`, 16 MiB default, 512 B sectors, 4096 B clusters).
- **`storage`**: Real Linux block-device `LunBackend` (`BLKSSZGET` / `BLKGETSIZE64` / `BLKFLSBUF`), Pixel 4a / Android `userdata` + active slot `boot_{a,b}` / `boot` discovery, filesystem quiescing (`sync` + `MS_REMOUNT | MS_RDONLY`), and nested-GPT ESP kernel swapper.
- **`gadget`**: Linux USB FunctionFS v2 (`FUNCTIONFS_DESCRIPTORS_MAGIC_V2` FS/HS/SS descriptors + `FUNCTIONFS_STRINGS_MAGIC`) + ConfigFS gadget driver (`18d1:d002`), with automatic fallback to kernel ConfigFS `mass_storage.0` polling `/run/spectre-debug/rescue-lun0.img`.
- **`logs`**: Collects `/dev/kmsg` + `klogctl` kernel logs, stage-1 logs and `/.error.json`, stage-2 `journalctl` / failed units / `wisp.service` status, `pstore` dumps, and hardware/mount/LUN `BOOTRPT.TXT`.
- **`display` & `input` & `system`**: Direct `/dev/fb0` 16bpp/32bpp renderer using a built-in 8x8 bitmap font (scaled 2x/3x, without modifying `vtconsole` bind state for OLED safety), `/dev/input/event*` Volume/Power button navigation, and `SYS_reboot` wrappers for normal, fastboot (`bootloader`), recovery, and poweroff.
- **`watchdog`**: Stage sentinel watchdog (`--stage`, `--timeout`, `--sentinel`) that transitions directly into rescue mode on timeout.

## LUN Layout

| LUN | Name | Backing Storage | Block Size | Mode |
| --- | ---- | --------------- | ---------- | ---- |
| 0 | `SPECTRE_DBG` | In-memory FAT32 virtual disk | 512 B | Read/Write |
| 1 | `userdata` (or raw UFS with `--whole-disk` / `expose-raw-ufs`) | Android `userdata` partition (contains nested 4K GPT: ESP + `NIXOS_SYSTEM`) | 4096 B / device native | Read/Write |
| 2 | Active `boot` (`boot_a` / `boot_b` / `boot`) | Active Android boot partition matching `androidboot.slot_suffix` | Device native | Read/Write |

## USB `CMD.TXT` & Kernel-Swap Workflow

Mount LUN 0 (`SPECTRE_DBG`) on the host computer to inspect logs (`BOOTRPT.TXT`, `DMESG.LOG`, `STAGE1.LOG`, `STAGE2.LOG`, `PSTORE.LOG`) and trigger recovery actions:

1. Edit `CMD.TXT` and add/uncomment **one** command line (or create an empty trigger file in the root directory):
   - `reboot-fastboot` / `fastboot` (or `FASTBOOT.CMD`) — reboot to bootloader/fastboot
   - `reboot-phone` / `reboot` (or `REBOOT.CMD`) — reboot normally
   - `reboot-recovery` / `recovery` (or `RECOVERY.CMD`) — reboot to recovery
   - `poweroff` (or `POWEROFF.CMD`) — power off device
   - `swap-kernel` (or `SWAPKERN.CMD`) — apply staged files from `KERNEL/` (`VMLINUZ`, `INITRD`, `DTB`, `SPECTRE.CNF`) into the nested GPT ESP on `userdata`
   - `expose-raw-ufs` (or `RAWUFS.CMD`) — re-expose the whole parent UFS disk (e.g. `/dev/sda`) as LUN 1
2. Run `sync` (or unmount/eject) on the host so FAT32 writes flush over USB.
3. Alternatively, mount LUN 1's nested ESP partition directly on the host and copy updated files into `/spectreos/` and `/loader/entries/spectreos.conf`.

Physical phone buttons (`Volume Up` / `Volume Down` to move selection, `Power` to execute) also work directly on-device without a USB host.

## Compile-Time Removal in Normal Builds

All debug hooks and rescue runtime paths are gated behind the `debug-hooks` Cargo feature (`default = []`):

- `--features debug-hooks`: enables `DEBUG_HOOKS_ENABLED = true`, full rescue/watchdog binary, and active stage hooks.
- `--no-default-features` (used by `normal` OS builds): sets `DEBUG_HOOKS_ENABLED = false`, compiles hook helpers (`boot_hook_stage_enter`, `boot_hook_stage_ok`, `boot_hook_stage_failed`) to zero-cost no-ops, and builds a stub `main()` that exits cleanly without running rescue.

## Clean-Room & Protocol References

This crate is 100% original Rust (`std` only, zero external crates), licensed under `GPL-3.0-only`. Protocol constants, wire layouts, and ABI structures were independently verified against:

- USB-IF Mass Storage Class Bulk-Only Transport Specification, Revision 1.0
- INCITS T10 SCSI Primary Commands (SPC-3) & SCSI Block Commands (SBC-2)
- Microsoft FAT32 File System Specification
- Linux kernel UAPI (`codes/kernel/include/uapi/linux/usb/functionfs.h`, `ch9.h`, `fb.h`, `fs.h`, `input.h`, `reboot.h`)
- U-Boot Mass Storage Gadget reference (commit `9d67454e920b3908529c9fc642a8c911db040896`, `GPL-2.0+ OR BSD-3-Clause`) consulted solely as a protocol/ABI behavior reference without copying C code.
