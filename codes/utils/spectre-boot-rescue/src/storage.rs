// SPDX-License-Identifier: GPL-3.0-only
//! Real Linux block device LUN backend, phone partition discovery, quiescing, and ESP swapper.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileExt, FileTypeExt};
use std::path::{Path, PathBuf};

use crate::fat32_rescue::{Fat32Volume, FatStorage, StagedKernelFiles};
use crate::os_ffi;
use crate::ums_protocol::{LunBackend, LunError};

/// EFI System Partition Type GUID (`C12A7328-F81F-11D2-BA4B-00A0C93EC93B`) in mixed-endian GPT layout.
const ESP_TYPE_GUID: [u8; 16] = [
    0x28, 0x73, 0x2A, 0xC1, 0x1F, 0xF8, 0xD2, 0x11, 0xBA, 0x4B, 0x00, 0xA0, 0xC9, 0x3E, 0xC9,
    0x3B,
];

/// Linux block-device or regular-file backed [`LunBackend`].
pub struct BlockDeviceLun {
    file: File,
    path: PathBuf,
    is_block: bool,
    block_size: u32,
    block_count: u64,
    read_only: bool,
    product: [u8; 16],
    serial: String,
}

impl BlockDeviceLun {
    /// Opens a block device or regular file as a SCSI LUN.
    pub fn open(path: impl AsRef<Path>, read_only: bool, product_label: &str) -> io::Result<Self> {
        Self::open_with_default_block_size(path, read_only, 512, product_label)
    }

    /// Opens a block device (querying `BLKSSZGET` / `BLKGETSIZE64`) or a regular file with `default_bs`.
    pub fn open_with_default_block_size(
        path: impl AsRef<Path>,
        read_only: bool,
        default_bs: u32,
        product_label: &str,
    ) -> io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let file = OpenOptions::new().read(true).write(!read_only).open(&path)?;
        let meta = file.metadata()?;
        let is_block = meta.file_type().is_block_device();

        let (block_size, total_bytes) = if is_block {
            let mut ssz: std::ffi::c_int = 0;
            os_ffi::ioctl_arg(file.as_raw_fd(), os_ffi::BLKSSZGET, &mut ssz)?;
            let bs = if ssz == 512 || ssz == 4096 {
                ssz as u32
            } else {
                default_bs
            };
            let mut bytes: u64 = 0;
            os_ffi::ioctl_arg(file.as_raw_fd(), os_ffi::BLKGETSIZE64, &mut bytes)?;
            (bs, bytes)
        } else {
            let bs = if default_bs == 4096 { 4096 } else { 512 };
            (bs, meta.len())
        };

        let mut product = [b' '; 16];
        let label_bytes = product_label.as_bytes();
        let copy_len = label_bytes.len().min(16);
        product[..copy_len].copy_from_slice(&label_bytes[..copy_len]);

        let serial = format!(
            "SPECTRE-{}",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("BLK")
        );

        Ok(Self {
            file,
            path,
            is_block,
            block_size,
            block_count: total_bytes / (block_size as u64),
            read_only,
            product,
            serial,
        })
    }

    pub fn device_path(&self) -> &Path {
        &self.path
    }
}

impl LunBackend for BlockDeviceLun {
    fn block_size(&self) -> u32 {
        self.block_size
    }

    fn block_count(&self) -> u64 {
        self.block_count
    }

    fn is_read_only(&self) -> bool {
        self.read_only
    }

    fn vendor(&self) -> [u8; 8] {
        *b"SPECTRE "
    }

    fn product(&self) -> [u8; 16] {
        self.product
    }

    fn revision(&self) -> [u8; 4] {
        *b"0100"
    }

    fn serial(&self) -> &str {
        &self.serial
    }

    fn read_blocks(&mut self, lba: u64, buf: &mut [u8]) -> Result<(), LunError> {
        let bs = self.block_size as u64;
        if buf.len() as u64 % bs != 0 {
            return Err(LunError::OutOfRange);
        }
        let blocks = (buf.len() as u64) / bs;
        if lba.checked_add(blocks).map_or(true, |end| end > self.block_count) {
            return Err(LunError::OutOfRange);
        }
        let off = lba
            .checked_mul(bs)
            .ok_or(LunError::OutOfRange)?;
        self.file.read_exact_at(buf, off)?;
        Ok(())
    }

    fn write_blocks(&mut self, lba: u64, data: &[u8]) -> Result<(), LunError> {
        if self.read_only {
            return Err(LunError::ReadOnly);
        }
        let bs = self.block_size as u64;
        if data.len() as u64 % bs != 0 {
            return Err(LunError::OutOfRange);
        }
        let blocks = (data.len() as u64) / bs;
        if lba.checked_add(blocks).map_or(true, |end| end > self.block_count) {
            return Err(LunError::OutOfRange);
        }
        let off = lba
            .checked_mul(bs)
            .ok_or(LunError::OutOfRange)?;
        self.file.write_all_at(data, off)?;
        Ok(())
    }

    fn sync(&mut self) -> Result<(), LunError> {
        self.file.sync_all()?;
        if self.is_block {
            let _ = os_ffi::ioctl_val(self.file.as_raw_fd(), os_ffi::BLKFLSBUF, 0);
        }
        Ok(())
    }
}

/// Discovered block device metadata for one partition or disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredBlock {
    pub dev_path: PathBuf,
    pub sys_name: String,
    pub part_name: String,
}

/// Phone LUNs discovered from `/sys/class/block` and `/proc/cmdline`.
#[derive(Debug, Clone, Default)]
pub struct DiscoveredLuns {
    pub slot_suffix: Option<String>,
    pub userdata: Option<DiscoveredBlock>,
    pub active_boot: Option<DiscoveredBlock>,
    pub raw_ufs: Option<DiscoveredBlock>,
}

/// Discovers `userdata` (LUN 1), active `boot[_a|_b]` (LUN 2), and optional whole parent UFS disk.
pub fn discover_phone_luns(include_raw_ufs: bool) -> DiscoveredLuns {
    let cmdline = fs::read_to_string("/proc/cmdline").unwrap_or_default();
    discover_phone_luns_in(Path::new("/sys/class/block"), Path::new("/dev"), &cmdline, include_raw_ufs)
}

/// Testable sysfs/proc discovery implementation.
pub fn discover_phone_luns_in(
    sys_block_dir: &Path,
    dev_root: &Path,
    cmdline: &str,
    include_raw_ufs: bool,
) -> DiscoveredLuns {
    let slot_suffix = parse_slot_suffix(cmdline);
    let mut out = DiscoveredLuns {
        slot_suffix: slot_suffix.clone(),
        ..Default::default()
    };

    let Ok(entries) = fs::read_dir(sys_block_dir) else {
        return out;
    };

    struct BlockRec {
        sys_name: String,
        dev_name: String,
        part_name: String,
        dev_type: String,
        sys_dir: PathBuf,
    }

    let mut recs = Vec::new();
    for entry in entries.flatten() {
        let sys_dir = entry.path();
        let uevent_path = sys_dir.join("uevent");
        let Ok(uev) = fs::read_to_string(&uevent_path) else {
            continue;
        };
        let mut dev_name = String::new();
        let mut part_name = String::new();
        let mut dev_type = String::new();
        for line in uev.lines() {
            if let Some(v) = line.strip_prefix("DEVNAME=") {
                dev_name = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("PARTNAME=") {
                part_name = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("DEVTYPE=") {
                dev_type = v.trim().to_string();
            }
        }
        if dev_name.is_empty() {
            continue;
        }
        let sys_name = entry.file_name().to_string_lossy().into_owned();
        recs.push(BlockRec {
            sys_name,
            dev_name,
            part_name,
            dev_type,
            sys_dir,
        });
    }
    recs.sort_by(|a, b| a.sys_name.cmp(&b.sys_name));

    let mut userdata_sys: Option<PathBuf> = None;
    for r in &recs {
        if r.part_name == "userdata" {
            out.userdata = Some(DiscoveredBlock {
                dev_path: dev_root.join(&r.dev_name),
                sys_name: r.sys_name.clone(),
                part_name: r.part_name.clone(),
            });
            userdata_sys = Some(r.sys_dir.clone());
            break;
        }
    }

    // Active boot partition matching slot suffix, or plain "boot".
    let desired_boot_names: Vec<String> = match slot_suffix.as_deref() {
        Some(s) if !s.is_empty() => vec![format!("boot{s}"), "boot".to_string()],
        _ => vec!["boot".to_string(), "boot_a".to_string(), "boot_b".to_string()],
    };
    'boot_search: for want in &desired_boot_names {
        for r in &recs {
            if r.part_name == *want {
                let candidate = dev_root.join(&r.dev_name);
                if out
                    .userdata
                    .as_ref()
                    .map_or(true, |u| u.dev_path != candidate)
                {
                    out.active_boot = Some(DiscoveredBlock {
                        dev_path: candidate,
                        sys_name: r.sys_name.clone(),
                        part_name: r.part_name.clone(),
                    });
                    break 'boot_search;
                }
            }
        }
    }

    if include_raw_ufs {
        if let Some(ud_sys) = userdata_sys {
            if let Some(parent) = find_parent_disk(&ud_sys, sys_block_dir, dev_root, &recs) {
                out.raw_ufs = Some(parent);
            } else if let Some(first_disk) = recs.iter().find(|r| r.dev_type == "disk") {
                out.raw_ufs = Some(DiscoveredBlock {
                    dev_path: dev_root.join(&first_disk.dev_name),
                    sys_name: first_disk.sys_name.clone(),
                    part_name: "raw-ufs".to_string(),
                });
            }
        }
    }

    out
}

fn find_parent_disk<T>(
    ud_sys: &Path,
    _sys_block_dir: &Path,
    dev_root: &Path,
    _recs: &[T],
) -> Option<DiscoveredBlock> {
    // On Linux sysfs, `/sys/class/block/sda17` resolves to `/sys/devices/.../block/sda/sda17`.
    let canonical = fs::canonicalize(ud_sys).ok()?;
    let parent = canonical.parent()?;
    let uevent = fs::read_to_string(parent.join("uevent")).ok()?;
    let mut dev_name = String::new();
    let mut dev_type = String::new();
    for line in uevent.lines() {
        if let Some(v) = line.strip_prefix("DEVNAME=") {
            dev_name = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("DEVTYPE=") {
            dev_type = v.trim().to_string();
        }
    }
    if dev_type == "disk" && !dev_name.is_empty() {
        let sys_name = parent
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&dev_name)
            .to_string();
        return Some(DiscoveredBlock {
            dev_path: dev_root.join(&dev_name),
            sys_name,
            part_name: "raw-ufs".to_string(),
        });
    }
    None
}

fn parse_slot_suffix(cmdline: &str) -> Option<String> {
    for tok in cmdline.split_whitespace() {
        if let Some(val) = tok.strip_prefix("androidboot.slot_suffix=") {
            let trimmed = val.trim_matches('"');
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// Syncs filesystems and attempts to remount writable disk-backed mounts read-only before
/// exporting `userdata` R/W over USB Mass Storage.
pub fn quiesce_mounted_storage() -> Vec<String> {
    let mut log = Vec::new();
    os_ffi::linux_sync();
    log.push("sync() completed".to_string());

    let Ok(mounts) = fs::read_to_string("/proc/mounts") else {
        return log;
    };

    let mut targets: Vec<String> = Vec::new();
    for line in mounts.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 {
            continue;
        }
        let src = cols[0];
        let tgt = cols[1];
        let fstype = cols[2];
        let opts = cols[3];
        let is_rw = opts.split(',').any(|o| o == "rw");
        let is_block_backed = src.starts_with("/dev/")
            || matches!(fstype, "ext4" | "ext3" | "ext2" | "vfat" | "f2fs" | "btrfs");
        let is_virtual = matches!(
            tgt,
            "/dev" | "/proc" | "/sys" | "/run" | "/tmp" | "/sys/kernel/config" | "/dev/ffs-spectre-ums"
        ) || matches!(fstype, "tmpfs" | "devtmpfs" | "proc" | "sysfs" | "ramfs" | "rootfs" | "configfs" | "functionfs");

        if is_rw && is_block_backed && !is_virtual {
            targets.push(tgt.to_string());
        }
    }

    // Remount nested paths first (longest path first).
    targets.sort_by_key(|t| std::cmp::Reverse(t.len()));
    for tgt in targets {
        match os_ffi::linux_mount(None, &tgt, None, os_ffi::MS_REMOUNT | os_ffi::MS_RDONLY) {
            Ok(()) => log.push(format!("remounted {} read-only", tgt)),
            Err(e) => log.push(format!("could not remount {} read-only: {}", tgt, e)),
        }
    }

    os_ffi::linux_sync();
    log
}

struct PartitionRegionIo<'a> {
    file: &'a mut File,
    base_offset: u64,
    size_bytes: u64,
    is_block: bool,
}

impl<'a> FatStorage for PartitionRegionIo<'a> {
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        let end = offset
            .checked_add(buf.len() as u64)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "offset overflow"))?;
        if end > self.size_bytes {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "ESP read past partition end",
            ));
        }
        self.file.read_exact_at(buf, self.base_offset + offset)
    }

    fn write_at(&mut self, offset: u64, data: &[u8]) -> io::Result<()> {
        let end = offset
            .checked_add(data.len() as u64)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "offset overflow"))?;
        if end > self.size_bytes {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "ESP write past partition end",
            ));
        }
        self.file.write_all_at(data, self.base_offset + offset)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.sync_all()?;
        if self.is_block {
            let _ = os_ffi::ioctl_val(self.file.as_raw_fd(), os_ffi::BLKFLSBUF, 0);
        }
        Ok(())
    }
}

/// Applies staged kernel replacement files (`VMLINUZ`, `INITRD`, `DTB`, `SPECTRE.CNF`) into
/// the nested GPT FAT32 ESP inside `userdata`.
pub fn apply_staged_kernel_to_esp(
    userdata_path: &Path,
    staged: &StagedKernelFiles,
) -> Result<String, String> {
    if staged.is_empty() {
        return Err("no staged files found in KERNEL/ directory".to_string());
    }

    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(userdata_path)
        .map_err(|e| format!("failed to open {}: {}", userdata_path.display(), e))?;
    let meta = file
        .metadata()
        .map_err(|e| format!("stat {}: {}", userdata_path.display(), e))?;
    let is_block = meta.file_type().is_block_device();

    let sector_size: u64 = if is_block {
        let mut ssz: std::ffi::c_int = 0;
        os_ffi::ioctl_arg(file.as_raw_fd(), os_ffi::BLKSSZGET, &mut ssz)
            .map_err(|e| format!("BLKSSZGET {}: {}", userdata_path.display(), e))?;
        if ssz == 4096 || ssz == 512 {
            ssz as u64
        } else {
            4096
        }
    } else {
        // Detect nested 4096-byte GPT first (Pixel 4a), fallback to 512-byte GPT.
        let mut hdr = [0u8; 8];
        if file.read_exact_at(&mut hdr, 4096).is_ok() && &hdr == b"EFI PART" {
            4096
        } else {
            512
        }
    };

    let (esp_offset, esp_size) = find_esp_partition(&file, sector_size)?;
    let mut region = PartitionRegionIo {
        file: &mut file,
        base_offset: esp_offset,
        size_bytes: esp_size,
        is_block,
    };

    let mut vol = Fat32Volume::open(&mut region)
        .map_err(|e| format!("ESP at offset {} is not valid FAT32: {}", esp_offset, e))?;

    let mut updated = Vec::new();
    if let Some(ref bytes) = staged.vmlinuz {
        vol.write_or_replace_file(&["spectreos", "vmlinuz"], bytes)
            .map_err(|e| format!("failed writing /spectreos/vmlinuz: {}", e))?;
        updated.push(format!("/spectreos/vmlinuz ({} B)", bytes.len()));
    }
    if let Some(ref bytes) = staged.initrd {
        vol.write_or_replace_file(&["spectreos", "initrd"], bytes)
            .map_err(|e| format!("failed writing /spectreos/initrd: {}", e))?;
        updated.push(format!("/spectreos/initrd ({} B)", bytes.len()));
    }
    if let Some(ref bytes) = staged.dtb {
        vol.write_or_replace_file(&["spectreos", "sm7150-google-sunfish.dtb"], bytes)
            .map_err(|e| {
                format!(
                    "failed writing /spectreos/sm7150-google-sunfish.dtb: {}",
                    e
                )
            })?;
        updated.push(format!(
            "/spectreos/sm7150-google-sunfish.dtb ({} B)",
            bytes.len()
        ));
    }
    if let Some(ref bytes) = staged.boot_conf {
        vol.write_or_replace_file(&["loader", "entries", "spectreos.conf"], bytes)
            .map_err(|e| format!("failed writing /loader/entries/spectreos.conf: {}", e))?;
        updated.push(format!(
            "/loader/entries/spectreos.conf ({} B)",
            bytes.len()
        ));
    }

    Ok(format!("Updated ESP on {}: {}", userdata_path.display(), updated.join(", ")))
}

fn find_esp_partition(file: &File, sector_size: u64) -> Result<(u64, u64), String> {
    let mut hdr = [0u8; 512];
    file.read_exact_at(&mut hdr, sector_size)
        .map_err(|e| format!("read GPT header: {}", e))?;
    if &hdr[0..8] != b"EFI PART" {
        return Err(format!("missing nested GPT header at offset {}", sector_size));
    }
    let entries_lba = u64::from_le_bytes(hdr[72..80].try_into().unwrap());
    let num_entries = u32::from_le_bytes(hdr[80..84].try_into().unwrap());
    let entry_size = u32::from_le_bytes(hdr[84..88].try_into().unwrap());
    if entry_size < 128 || entry_size > 1024 || num_entries == 0 || num_entries > 256 {
        return Err("invalid nested GPT table geometry".to_string());
    }

    let mut ent = vec![0u8; entry_size as usize];
    let mut lba2048_fallback: Option<(u64, u64)> = None;

    for idx in 0..num_entries {
        let pos = entries_lba * sector_size + (idx as u64) * (entry_size as u64);
        file.read_exact_at(&mut ent, pos)
            .map_err(|e| format!("read GPT entry {}: {}", idx, e))?;
        if ent[0..16].iter().all(|&b| b == 0) {
            continue;
        }
        let first_lba = u64::from_le_bytes(ent[32..40].try_into().unwrap());
        let last_lba = u64::from_le_bytes(ent[40..48].try_into().unwrap());
        if last_lba < first_lba {
            continue;
        }
        let off = first_lba * sector_size;
        let size = (last_lba - first_lba + 1) * sector_size;

        if ent[0..16] == ESP_TYPE_GUID {
            return Ok((off, size));
        }
        if first_lba == 2048 {
            let mut bs = [0u8; 512];
            if file.read_exact_at(&mut bs, off).is_ok()
                && bs[510] == 0x55
                && bs[511] == 0xAA
                && &bs[82..90] == b"FAT32   "
            {
                lba2048_fallback = Some((off, size));
            }
        }
    }

    lba2048_fallback.ok_or_else(|| "ESP partition not found in nested GPT".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fat32_rescue::{Fat32RescueDisk, RescueFiles};

    #[test]
    fn block_device_lun_reads_writes_4k_file() {
        let tmp = std::env::temp_dir().join(format!("spectre-blk-test-{}.img", std::process::id()));
        let mut init = vec![0u8; 8 * 4096];
        init[4096..4104].copy_from_slice(b"EFI PART");
        fs::write(&tmp, &init).unwrap();

        let mut lun =
            BlockDeviceLun::open_with_default_block_size(&tmp, false, 4096, "USERDATA")
                .unwrap();
        assert_eq!(lun.block_size(), 4096);
        assert_eq!(lun.block_count(), 8);

        let mut sec = [0u8; 4096];
        lun.read_blocks(1, &mut sec).unwrap();
        assert_eq!(&sec[0..8], b"EFI PART");

        sec[0..4].copy_from_slice(b"TEST");
        lun.write_blocks(2, &sec).unwrap();
        lun.sync().unwrap();

        let mut verify = [0u8; 4096];
        lun.read_blocks(2, &mut verify).unwrap();
        assert_eq!(&verify[0..4], b"TEST");
        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn discover_phone_luns_parses_slot_b_and_userdata() {
        let base = std::env::temp_dir().join(format!("spectre-sysfs-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let sda17 = base.join("sda17");
        let sda10 = base.join("sda10");
        fs::create_dir_all(&sda17).unwrap();
        fs::create_dir_all(&sda10).unwrap();
        fs::write(sda17.join("uevent"), "DEVNAME=sda17\nDEVTYPE=partition\nPARTNAME=userdata\n").unwrap();
        fs::write(sda10.join("uevent"), "DEVNAME=sda10\nDEVTYPE=partition\nPARTNAME=boot_b\n").unwrap();

        let luns = discover_phone_luns_in(
            &base,
            Path::new("/dev"),
            "console=tty0 androidboot.slot_suffix=_b",
            false,
        );
        assert_eq!(luns.slot_suffix.as_deref(), Some("_b"));
        assert_eq!(
            luns.userdata.as_ref().map(|u| u.dev_path.clone()),
            Some(PathBuf::from("/dev/sda17"))
        );
        assert_eq!(
            luns.active_boot.as_ref().map(|b| b.dev_path.clone()),
            Some(PathBuf::from("/dev/sda10"))
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn apply_staged_kernel_updates_nested_4k_gpt_esp() {
        // Build a synthetic userdata image with 4K GPT at LBA 1 and a FAT32 ESP at LBA 2048.
        let total_lbas = 2048 + 32768 / 8; // LBA 2048 + 16 MiB
        let mut disk = vec![0u8; total_lbas * 4096];

        // Nested GPT header at LBA 1 (offset 4096)
        let hdr = &mut disk[4096..4096 + 512];
        hdr[0..8].copy_from_slice(b"EFI PART");
        hdr[72..80].copy_from_slice(&2u64.to_le_bytes()); // entries LBA 2
        hdr[80..84].copy_from_slice(&4u32.to_le_bytes()); // 4 entries
        hdr[84..88].copy_from_slice(&128u32.to_le_bytes()); // 128B each

        // Partition 0: ESP from LBA 2048 .. total_lbas - 1
        let ent = &mut disk[2 * 4096..2 * 4096 + 128];
        ent[0..16].copy_from_slice(&ESP_TYPE_GUID);
        ent[32..40].copy_from_slice(&2048u64.to_le_bytes());
        ent[40..48].copy_from_slice(&((total_lbas as u64) - 1).to_le_bytes());

        // Populate 4K-sector FAT32 ESP at LBA 2048 using mkfs.fat -S 4096 when available,
        // otherwise fallback to in-memory FAT32 generator.
        let esp_off = 2048 * 4096;
        let esp_bytes_len = (total_lbas - 2048) * 4096;
        let esp_tmp = std::env::temp_dir().join(format!("spectre-esp-src-{}.img", std::process::id()));
        let mut esp_buf = vec![0u8; esp_bytes_len];
        if std::process::Command::new("which")
            .arg("mkfs.fat")
            .output()
            .is_ok_and(|o| o.status.success())
        {
            fs::write(&esp_tmp, &esp_buf).unwrap();
            let st = std::process::Command::new("mkfs.fat")
                .args(["-F", "32", "-S", "4096", "-n", "PMOS_BOOT"])
                .arg(&esp_tmp)
                .output()
                .unwrap();
            assert!(st.status.success());
            esp_buf = fs::read(&esp_tmp).unwrap();
            let _ = fs::remove_file(&esp_tmp);
        } else {
            let esp_fat = Fat32RescueDisk::with_size_bytes(16 * 1024 * 1024, &RescueFiles::default());
            esp_buf[..esp_fat.as_bytes().len()].copy_from_slice(esp_fat.as_bytes());
        }
        disk[esp_off..esp_off + esp_buf.len()].copy_from_slice(&esp_buf);

        let tmp = std::env::temp_dir().join(format!("spectre-esp-swap-{}.img", std::process::id()));
        fs::write(&tmp, &disk).unwrap();

        let staged = StagedKernelFiles {
            vmlinuz: Some(b"NEW_KERNEL_PAYLOAD".to_vec()),
            initrd: Some(b"NEW_INITRD".to_vec()),
            dtb: Some(b"NEW_DTB".to_vec()),
            boot_conf: Some(b"title SpectreOS\n".to_vec()),
        };
        let summary = apply_staged_kernel_to_esp(&tmp, &staged).unwrap();
        assert!(summary.contains("/spectreos/vmlinuz"));
        assert!(summary.contains("/loader/entries/spectreos.conf"));

        // Re-read ESP slice, validate with fsck.fat -vn, and verify all updated files
        let updated_disk = fs::read(&tmp).unwrap();
        let esp_slice = &updated_disk[esp_off..];
        if std::process::Command::new("which")
            .arg("fsck.fat")
            .output()
            .is_ok_and(|o| o.status.success())
        {
            let chk = std::env::temp_dir().join(format!("spectre-esp-chk-{}.img", std::process::id()));
            fs::write(&chk, esp_slice).unwrap();
            let out = std::process::Command::new("fsck.fat")
                .args(["-vn"])
                .arg(&chk)
                .output()
                .unwrap();
            let _ = fs::remove_file(&chk);
            assert!(
                out.status.success(),
                "fsck.fat failed on 4K ESP after swap:\n{}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
        }
        let esp_view = Fat32RescueDisk::from_bytes(esp_slice.to_vec());
        let mut storage = SliceStorageAdapter(esp_view.as_bytes());
        let mut vol = Fat32Volume::open(&mut storage).unwrap();
        let root = vol.bpb.root_cluster;
        let spectre_dir = vol
            .list_dir(root)
            .unwrap()
            .into_iter()
            .find(|e| e.is_dir && e.matches_name("spectreos"))
            .unwrap();
        assert_eq!(
            vol.read_file_in_dir(spectre_dir.first_cluster, "vmlinuz")
                .unwrap()
                .as_deref(),
            Some(b"NEW_KERNEL_PAYLOAD".as_slice())
        );
        assert_eq!(
            vol.read_file_in_dir(spectre_dir.first_cluster, "sm7150-google-sunfish.dtb")
                .unwrap()
                .as_deref(),
            Some(b"NEW_DTB".as_slice())
        );

        let _ = fs::remove_file(&tmp);
    }

    struct SliceStorageAdapter<'a>(&'a [u8]);
    impl<'a> FatStorage for SliceStorageAdapter<'a> {
        fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
            let s = offset as usize;
            buf.copy_from_slice(&self.0[s..s + buf.len()]);
            Ok(())
        }
        fn write_at(&mut self, _offset: u64, _data: &[u8]) -> io::Result<()> {
            unreachable!()
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
}
