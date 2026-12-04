// SPDX-License-Identifier: GPL-3.0-only
//! Pure-Rust in-memory R/W FAT32 virtual disk (`SPECTRE_DBG`) and generic FAT32 reader/writer.

use std::fmt;
use std::io;
use std::sync::{Arc, Mutex};

use crate::ums_protocol::{LunBackend, LunError};

pub const DEFAULT_FAT32_SIZE_BYTES: usize = 64 * 1024 * 1024;
pub const FAT32_SECTOR_SIZE: usize = 512;
pub const FAT32_SECTORS_PER_CLUSTER: usize = 8; // 4096-byte clusters
pub const FAT32_RESERVED_SECTORS: usize = 32;
pub const FAT32_FSINFO_SECTOR: usize = 1;
pub const FAT32_BACKUP_BOOT_SECTOR: usize = 6;
pub const FAT32_NUM_FATS: usize = 2;
pub const FAT32_ROOT_CLUSTER: u32 = 2;

const DOS_DATE_DEFAULT: u16 = ((2026 - 1980) << 9) | (11 << 5) | 27;
const DOS_TIME_DEFAULT: u16 = 12 << 11;

const ATTR_VOLUME_ID: u8 = 0x08;
const ATTR_DIRECTORY: u8 = 0x10;
const ATTR_ARCHIVE: u8 = 0x20;
const ATTR_LONG_NAME: u8 = 0x0F;

const FAT32_EOC: u32 = 0x0FFF_FFFF;
const FAT32_MASK: u32 = 0x0FFF_FFFF;

/// Action requested by the USB host via `CMD.TXT` or a root trigger file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RescueAction {
    RebootFastboot,
    RebootNormal,
    RebootRecovery,
    PowerOff,
    SwapKernel,
    SwapKernelAndReboot,
    ExposeRawUfs,
}

impl RescueAction {
    pub fn description(&self) -> &'static str {
        match self {
            Self::RebootFastboot => "reboot-fastboot",
            Self::RebootNormal => "reboot-phone",
            Self::RebootRecovery => "reboot-recovery",
            Self::PowerOff => "poweroff",
            Self::SwapKernel => "swap-kernel",
            Self::SwapKernelAndReboot => "swap-and-reboot",
            Self::ExposeRawUfs => "expose-raw-ufs",
        }
    }
}

/// Initial files placed on the LUN 0 `SPECTRE_DBG` FAT32 disk.
#[derive(Debug, Clone)]
pub struct RescueFiles {
    pub readme: String,
    pub bootrpt: String,
    pub dmesg: String,
    pub stage1: String,
    pub stage2: String,
    pub pstore: String,
    pub cmd_txt: String,
}

impl Default for RescueFiles {
    fn default() -> Self {
        Self {
            readme: default_readme_text(),
            bootrpt: String::new(),
            dmesg: String::new(),
            stage1: String::new(),
            stage2: String::new(),
            pstore: String::new(),
            cmd_txt: default_cmd_template(),
        }
    }
}

/// Kernel/initrd/DTB/boot-entry files extracted from `KERNEL/` on LUN 0.
#[derive(Debug, Clone, Default)]
pub struct StagedKernelFiles {
    pub vmlinuz: Option<Vec<u8>>,
    pub initrd: Option<Vec<u8>>,
    pub dtb: Option<Vec<u8>>,
    pub boot_conf: Option<Vec<u8>>,
}

impl StagedKernelFiles {
    pub fn is_empty(&self) -> bool {
        self.vmlinuz.is_none()
            && self.initrd.is_none()
            && self.dtb.is_none()
            && self.boot_conf.is_none()
    }
}

pub fn default_cmd_template() -> String {
    [
        "# SpectreOS Boot Rescue Command File",
        "#",
        "# To trigger an action from the USB host, uncomment or write ONE line below,",
        "# save the file, and run `sync` (or unmount/eject this drive):",
        "#",
        "#   reboot-fastboot   (or: fastboot)",
        "#   reboot-phone      (or: reboot)",
        "#   reboot-recovery   (or: recovery)",
        "#   poweroff",
        "#   swap-kernel       (applies files placed in KERNEL/ to userdata ESP)",
        "#   swap-and-reboot   (applies KERNEL/ to userdata ESP, syncs, and reboots phone)",
        "#   expose-raw-ufs    (re-exposes entire parent UFS disk on LUN 1)",
        "#",
        "# Alternatively, create an empty trigger file in the root directory:",
        "#   FASTBOOT.CMD | REBOOT.CMD | RECOVERY.CMD | POWEROFF.CMD | SWAPKERN.CMD | SWAPBOOT.CMD | RAWUFS.CMD",
        "",
    ]
    .join("\n")
}

pub fn default_readme_text() -> String {
    [
        "SpectreOS Boot Rescue Drive (SPECTRE_DBG)",
        "=========================================",
        "",
        "Files on this drive:",
        "  BOOTRPT.TXT  - Failure/timeout summary, hardware & LUN report",
        "  DMESG.LOG    - Kernel ring buffer log",
        "  STAGE1.LOG   - Stage-1 init log, debug hooks, and /.error.json",
        "  STAGE2.LOG   - Stage-2 journal, failed units, and wisp status",
        "  PSTORE.LOG   - Persistent ramoops/pstore crash logs",
        "  CMD.TXT      - Write a rescue command here and sync to execute",
        "  KERNEL\\      - Stage replacement VMLINUZ, INITRD, DTB, SPECTRE.CNF",
        "",
        "LUNs exposed over USB:",
        "  LUN 0: SPECTRE_DBG (this FAT32 diagnostic & control disk)",
        "  LUN 1: userdata (nested GPT with ESP + NIXOS_SYSTEM, or raw UFS)",
        "  LUN 2: active Android boot partition (boot_a / boot_b / boot)",
        "",
    ]
    .join("\n")
}

/// Parses an uncommented line from `CMD.TXT` into a [`RescueAction`].
pub fn parse_cmd_txt(text: &str) -> Option<RescueAction> {
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let token = line
            .split('#')
            .next()
            .unwrap_or("")
            .trim()
            .trim_end_matches(';')
            .to_ascii_lowercase();
        match token.as_str() {
            "reboot-fastboot" | "fastboot" | "bootloader" => {
                return Some(RescueAction::RebootFastboot);
            }
            "reboot-phone" | "reboot" | "normal" => return Some(RescueAction::RebootNormal),
            "reboot-recovery" | "recovery" => return Some(RescueAction::RebootRecovery),
            "poweroff" | "power-off" | "shutdown" => return Some(RescueAction::PowerOff),
            "swap-kernel" | "swapkern" => return Some(RescueAction::SwapKernel),
            "swap-and-reboot" | "swap-kernel-reboot" | "swapboot" => {
                return Some(RescueAction::SwapKernelAndReboot);
            }
            "expose-raw-ufs" | "raw-ufs" => return Some(RescueAction::ExposeRawUfs),
            _ => {}
        }
    }
    None
}

/// Pure-Rust in-memory Read/Write FAT32 disk image backing LUN 0 (`SPECTRE_DBG`).
#[derive(Clone)]
pub struct Fat32RescueDisk {
    data: Vec<u8>,
}

impl fmt::Debug for Fat32RescueDisk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fat32RescueDisk")
            .field("size_bytes", &self.data.len())
            .finish()
    }
}

impl Fat32RescueDisk {
    /// Builds a formatted 16 MiB FAT32 volume populated with the supplied rescue files.
    pub fn new(files: &RescueFiles) -> Self {
        Self::with_size_bytes(DEFAULT_FAT32_SIZE_BYTES, files)
    }

    /// Builds a formatted FAT32 volume of `size_bytes` (rounded down to cluster alignment, min 4 MiB).
    pub fn with_size_bytes(size_bytes: usize, files: &RescueFiles) -> Self {
        let min_bytes = 4 * 1024 * 1024;
        let cluster_bytes = FAT32_SECTOR_SIZE * FAT32_SECTORS_PER_CLUSTER;
        let aligned = size_bytes.max(min_bytes) / cluster_bytes * cluster_bytes;
        let total_sectors = aligned / FAT32_SECTOR_SIZE;

        // Solve fat_sectors cleanly so FAT covers every data cluster without overflow.
        let mut fat_sectors = 32usize;
        for _ in 0..4 {
            let data_sectors =
                total_sectors.saturating_sub(FAT32_RESERVED_SECTORS + FAT32_NUM_FATS * fat_sectors);
            let clusters = data_sectors / FAT32_SECTORS_PER_CLUSTER;
            let needed = ((clusters + 2) * 4).div_ceil(FAT32_SECTOR_SIZE);
            if needed <= fat_sectors && (fat_sectors - needed) <= 8 {
                break;
            }
            fat_sectors = needed.max(1);
        }

        let data_start_sector = FAT32_RESERVED_SECTORS + FAT32_NUM_FATS * fat_sectors;
        let data_clusters = (total_sectors - data_start_sector) / FAT32_SECTORS_PER_CLUSTER;
        let mut img = vec![0u8; aligned];

        // Boot sector (sector 0)
        {
            let bs = &mut img[0..FAT32_SECTOR_SIZE];
            bs[0..3].copy_from_slice(&[0xEB, 0x58, 0x90]);
            bs[3..11].copy_from_slice(b"SPECTRE ");
            bs[11..13].copy_from_slice(&(FAT32_SECTOR_SIZE as u16).to_le_bytes());
            bs[13] = FAT32_SECTORS_PER_CLUSTER as u8;
            bs[14..16].copy_from_slice(&(FAT32_RESERVED_SECTORS as u16).to_le_bytes());
            bs[16] = FAT32_NUM_FATS as u8;
            bs[21] = 0xF8;
            bs[24..26].copy_from_slice(&32u16.to_le_bytes());
            bs[26..28].copy_from_slice(&2u16.to_le_bytes());
            bs[32..36].copy_from_slice(&(total_sectors as u32).to_le_bytes());
            bs[36..40].copy_from_slice(&(fat_sectors as u32).to_le_bytes());
            bs[44..48].copy_from_slice(&FAT32_ROOT_CLUSTER.to_le_bytes());
            bs[48..50].copy_from_slice(&(FAT32_FSINFO_SECTOR as u16).to_le_bytes());
            bs[50..52].copy_from_slice(&(FAT32_BACKUP_BOOT_SECTOR as u16).to_le_bytes());
            bs[64] = 0x80;
            bs[66] = 0x29;
            bs[67..71].copy_from_slice(&0x5350_4543u32.to_le_bytes());
            bs[71..82].copy_from_slice(b"SPECTRE_DBG");
            bs[82..90].copy_from_slice(b"FAT32   ");
            bs[510] = 0x55;
            bs[511] = 0xAA;
        }
        // Backup boot sector (sector 6)
        let (sec0, rest) = img.split_at_mut(FAT32_BACKUP_BOOT_SECTOR * FAT32_SECTOR_SIZE);
        rest[0..FAT32_SECTOR_SIZE].copy_from_slice(&sec0[0..FAT32_SECTOR_SIZE]);

        // Initial FAT entries: [0] media, [1] EOC, [2] Root Dir EOC
        let mut allocator = InitialAllocator {
            img: &mut img,
            fat0_off: FAT32_RESERVED_SECTORS * FAT32_SECTOR_SIZE,
            fat_size_bytes: fat_sectors * FAT32_SECTOR_SIZE,
            data_start_off: data_start_sector * FAT32_SECTOR_SIZE,
            cluster_bytes,
            next_free: 3, // cluster 2 is root dir
            max_cluster: (data_clusters as u32) + 1,
        };
        allocator.set_fat_entry(0, 0x0FFF_FFF8);
        allocator.set_fat_entry(1, FAT32_EOC);
        allocator.set_fat_entry(FAT32_ROOT_CLUSTER, FAT32_EOC);

        // Allocate root directory entries
        let mut root_entries: Vec<[u8; 32]> = Vec::new();
        root_entries.push(make_short_dir_entry(
            *b"SPECTRE_DBG",
            ATTR_VOLUME_ID,
            0,
            0,
        ));

        let initial_files: [(&[u8; 11], &[u8]); 7] = [
            (b"README  TXT", files.readme.as_bytes()),
            (b"BOOTRPT TXT", files.bootrpt.as_bytes()),
            (b"DMESG   LOG", files.dmesg.as_bytes()),
            (b"STAGE1  LOG", files.stage1.as_bytes()),
            (b"STAGE2  LOG", files.stage2.as_bytes()),
            (b"PSTORE  LOG", files.pstore.as_bytes()),
            (b"CMD     TXT", files.cmd_txt.as_bytes()),
        ];

        for (name83, content) in initial_files {
            let first_cluster = allocator.write_chain(content);
            root_entries.push(make_short_dir_entry(
                *name83,
                ATTR_ARCHIVE,
                first_cluster,
                content.len() as u32,
            ));
        }

        // Create KERNEL/ subdirectory
        let kernel_dir_clus = allocator.alloc_zeroed_cluster();
        let dot = make_short_dir_entry(*b".          ", ATTR_DIRECTORY, kernel_dir_clus, 0);
        // Per Microsoft FAT32 specification, ".." pointing to root directory uses cluster 0.
        let dotdot = make_short_dir_entry(*b"..         ", ATTR_DIRECTORY, 0, 0);
        allocator.write_cluster_bytes(kernel_dir_clus, 0, &dot);
        allocator.write_cluster_bytes(kernel_dir_clus, 32, &dotdot);
        root_entries.push(make_short_dir_entry(
            *b"KERNEL     ",
            ATTR_DIRECTORY,
            kernel_dir_clus,
            0,
        ));

        // Write root directory entries into cluster 2 (and chain if >128 entries)
        let entries_per_cluster = cluster_bytes / 32;
        if root_entries.len() <= entries_per_cluster {
            for (i, ent) in root_entries.iter().enumerate() {
                allocator.write_cluster_bytes(FAT32_ROOT_CLUSTER, i * 32, ent);
            }
        }

        let next_free = allocator.next_free;
        let used_clusters = next_free.saturating_sub(2);
        let free_clusters = (data_clusters as u32).saturating_sub(used_clusters);

        // FSInfo sector (sector 1) & backup (sector 7)
        {
            let fsi = &mut img[FAT32_FSINFO_SECTOR * FAT32_SECTOR_SIZE
                ..(FAT32_FSINFO_SECTOR + 1) * FAT32_SECTOR_SIZE];
            fsi[0..4].copy_from_slice(&0x4161_5252u32.to_le_bytes());
            fsi[484..488].copy_from_slice(&0x6141_7272u32.to_le_bytes());
            fsi[488..492].copy_from_slice(&free_clusters.to_le_bytes());
            fsi[492..496].copy_from_slice(&next_free.to_le_bytes());
            fsi[508..512].copy_from_slice(&0xAA55_0000u32.to_le_bytes());
        }
        let fsi_start = FAT32_FSINFO_SECTOR * FAT32_SECTOR_SIZE;
        let bak_fsi_start = (FAT32_BACKUP_BOOT_SECTOR + 1) * FAT32_SECTOR_SIZE;
        let (left, right) = img.split_at_mut(bak_fsi_start);
        right[0..FAT32_SECTOR_SIZE]
            .copy_from_slice(&left[fsi_start..fsi_start + FAT32_SECTOR_SIZE]);

        Self { data: img }
    }

    /// Wraps an existing raw FAT32 image buffer (for ConfigFS fallback polling).
    pub fn from_bytes(data: Vec<u8>) -> Self {
        Self { data }
    }

    /// Returns a slice of the full underlying FAT32 image.
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    /// Mutates the underlying FAT32 buffer directly via a generic FAT32 volume view.
    pub fn write_or_replace_file(&mut self, path: &[&str], contents: &[u8]) -> io::Result<()> {
        let mut storage = SliceStorageMut(&mut self.data);
        let mut vol = Fat32Volume::open(&mut storage)?;
        vol.write_or_replace_file(path, contents)
    }

    /// Reads a file from root (`dir_cluster == None` or `Some(root_cluster)`) or a subdirectory cluster.
    pub fn read_file(&self, dir_cluster: Option<u32>, name: &str) -> Option<Vec<u8>> {
        let mut storage = SliceStorageRef(&self.data);
        let mut vol = Fat32Volume::open(&mut storage).ok()?;
        let start = dir_cluster.unwrap_or(vol.bpb.root_cluster);
        vol.read_file_in_dir(start, name).ok().flatten()
    }

    /// Scans the live FAT32 disk for pending trigger files or active lines in `CMD.TXT`.
    pub fn scan_pending_command(&self) -> Option<RescueAction> {
        let mut storage = SliceStorageRef(&self.data);
        let mut vol = Fat32Volume::open(&mut storage).ok()?;
        let root = vol.bpb.root_cluster;
        let entries = vol.list_dir(root).ok()?;

        let triggers = [
            ("FASTBOOT.CMD", RescueAction::RebootFastboot),
            ("REBOOT.CMD", RescueAction::RebootNormal),
            ("RECOVERY.CMD", RescueAction::RebootRecovery),
            ("POWEROFF.CMD", RescueAction::PowerOff),
            ("SWAPKERN.CMD", RescueAction::SwapKernel),
            ("SWAPBOOT.CMD", RescueAction::SwapKernelAndReboot),
            ("RAWUFS.CMD", RescueAction::ExposeRawUfs),
        ];

        for ent in &entries {
            if ent.is_dir || ent.is_volume_id {
                continue;
            }
            for (trigger_name, action) in triggers {
                if ent.matches_name(trigger_name) {
                    return Some(action);
                }
            }
        }

        if let Ok(Some(bytes)) = vol.read_file_in_dir(root, "CMD.TXT") {
            let text = String::from_utf8_lossy(&bytes);
            if let Some(action) = parse_cmd_txt(&text) {
                return Some(action);
            }
        }
        None
    }

    /// Extracts staged kernel replacement files from the `KERNEL/` subdirectory.
    pub fn extract_staged_kernel(&self) -> StagedKernelFiles {
        let mut out = StagedKernelFiles::default();
        let mut storage = SliceStorageRef(&self.data);
        let Ok(mut vol) = Fat32Volume::open(&mut storage) else {
            return out;
        };
        let root = vol.bpb.root_cluster;
        let Ok(root_entries) = vol.list_dir(root) else {
            return out;
        };
        let Some(kdir) = root_entries
            .into_iter()
            .find(|e| e.is_dir && e.matches_name("KERNEL"))
        else {
            return out;
        };
        if kdir.first_cluster < 2 {
            return out;
        }
        let Ok(kentries) = vol.list_dir(kdir.first_cluster) else {
            return out;
        };
        for ent in kentries {
            if ent.is_dir || ent.is_volume_id {
                continue;
            }
            if out.vmlinuz.is_none() && (ent.matches_name("VMLINUZ") || ent.matches_name("VMLINUZ.EFI")) {
                out.vmlinuz = vol.read_entry_data(&ent).ok();
            } else if out.initrd.is_none() && (ent.matches_name("INITRD") || ent.matches_name("INITRD.IMG")) {
                out.initrd = vol.read_entry_data(&ent).ok();
            } else if out.dtb.is_none()
                && (ent.matches_name("DTB") || ent.matches_name("SM7150-GOOGLE-SUNFISH.DTB"))
            {
                out.dtb = vol.read_entry_data(&ent).ok();
            } else if out.boot_conf.is_none()
                && (ent.matches_name("SPECTRE.CNF")
                    || ent.matches_name("SPECTREOS.CONF")
                    || ent.matches_name("SPECTRE.CONF"))
            {
                out.boot_conf = vol.read_entry_data(&ent).ok();
            }
        }
        out
    }
}

impl LunBackend for Fat32RescueDisk {
    fn block_size(&self) -> u32 {
        FAT32_SECTOR_SIZE as u32
    }

    fn block_count(&self) -> u64 {
        (self.data.len() / FAT32_SECTOR_SIZE) as u64
    }

    fn is_read_only(&self) -> bool {
        false
    }

    fn vendor(&self) -> [u8; 8] {
        *b"SPECTRE "
    }

    fn product(&self) -> [u8; 16] {
        *b"RESCUE DIAGNOST "
    }

    fn revision(&self) -> [u8; 4] {
        *b"0100"
    }

    fn serial(&self) -> &str {
        "SPECTRE-DBG-0"
    }

    fn read_blocks(&mut self, lba: u64, buf: &mut [u8]) -> Result<(), LunError> {
        let Some(off) = lba.checked_mul(FAT32_SECTOR_SIZE as u64) else {
            return Err(LunError::OutOfRange);
        };
        let off = off as usize;
        let Some(end) = off.checked_add(buf.len()) else {
            return Err(LunError::OutOfRange);
        };
        if end > self.data.len() {
            return Err(LunError::OutOfRange);
        }
        buf.copy_from_slice(&self.data[off..end]);
        Ok(())
    }

    fn write_blocks(&mut self, lba: u64, data: &[u8]) -> Result<(), LunError> {
        let Some(off) = lba.checked_mul(FAT32_SECTOR_SIZE as u64) else {
            return Err(LunError::OutOfRange);
        };
        let off = off as usize;
        let Some(end) = off.checked_add(data.len()) else {
            return Err(LunError::OutOfRange);
        };
        if end > self.data.len() {
            return Err(LunError::OutOfRange);
        }
        self.data[off..end].copy_from_slice(data);
        Ok(())
    }

    fn sync(&mut self) -> Result<(), LunError> {
        Ok(())
    }
}

/// Thread-safe shared LUN wrapper around [`Fat32RescueDisk`] so the USB worker and rescue
/// monitor can safely read host-written commands concurrently.
#[derive(Clone)]
pub struct SharedFat32Lun(pub Arc<Mutex<Fat32RescueDisk>>);

impl LunBackend for SharedFat32Lun {
    fn block_size(&self) -> u32 {
        FAT32_SECTOR_SIZE as u32
    }
    fn block_count(&self) -> u64 {
        let guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        guard.block_count()
    }
    fn is_read_only(&self) -> bool {
        false
    }
    fn vendor(&self) -> [u8; 8] {
        *b"SPECTRE "
    }
    fn product(&self) -> [u8; 16] {
        *b"RESCUE DIAGNOST "
    }
    fn revision(&self) -> [u8; 4] {
        *b"0100"
    }
    fn serial(&self) -> &str {
        "SPECTRE-DBG-0"
    }
    fn read_blocks(&mut self, lba: u64, buf: &mut [u8]) -> Result<(), LunError> {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        guard.read_blocks(lba, buf)
    }
    fn write_blocks(&mut self, lba: u64, data: &[u8]) -> Result<(), LunError> {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        guard.write_blocks(lba, data)
    }
    fn sync(&mut self) -> Result<(), LunError> {
        Ok(())
    }
}

struct InitialAllocator<'a> {
    img: &'a mut [u8],
    fat0_off: usize,
    fat_size_bytes: usize,
    data_start_off: usize,
    cluster_bytes: usize,
    next_free: u32,
    max_cluster: u32,
}

impl<'a> InitialAllocator<'a> {
    fn set_fat_entry(&mut self, cluster: u32, value: u32) {
        let entry_off = (cluster as usize) * 4;
        let bytes = (value & FAT32_MASK).to_le_bytes();
        self.img[self.fat0_off + entry_off..self.fat0_off + entry_off + 4].copy_from_slice(&bytes);
        let fat1_off = self.fat0_off + self.fat_size_bytes;
        self.img[fat1_off + entry_off..fat1_off + entry_off + 4].copy_from_slice(&bytes);
    }

    fn alloc_zeroed_cluster(&mut self) -> u32 {
        assert!(self.next_free <= self.max_cluster, "FAT32 rescue image full");
        let clus = self.next_free;
        self.next_free += 1;
        self.set_fat_entry(clus, FAT32_EOC);
        clus
    }

    fn write_cluster_bytes(&mut self, cluster: u32, rel_off: usize, bytes: &[u8]) {
        let base = self.data_start_off + ((cluster - 2) as usize) * self.cluster_bytes + rel_off;
        self.img[base..base + bytes.len()].copy_from_slice(bytes);
    }

    fn write_chain(&mut self, data: &[u8]) -> u32 {
        if data.is_empty() {
            return 0;
        }
        let n_clusters = data.len().div_ceil(self.cluster_bytes);
        let first = self.next_free;
        let mut prev = 0u32;
        for idx in 0..n_clusters {
            let clus = self.alloc_zeroed_cluster();
            if prev != 0 {
                self.set_fat_entry(prev, clus);
            }
            let start = idx * self.cluster_bytes;
            let end = (start + self.cluster_bytes).min(data.len());
            self.write_cluster_bytes(clus, 0, &data[start..end]);
            prev = clus;
        }
        first
    }
}

fn make_short_dir_entry(name83: [u8; 11], attr: u8, first_cluster: u32, size: u32) -> [u8; 32] {
    let mut e = [0u8; 32];
    e[0..11].copy_from_slice(&name83);
    e[11] = attr;
    e[14..16].copy_from_slice(&DOS_TIME_DEFAULT.to_le_bytes());
    e[16..18].copy_from_slice(&DOS_DATE_DEFAULT.to_le_bytes());
    e[18..20].copy_from_slice(&DOS_DATE_DEFAULT.to_le_bytes());
    let hi = ((first_cluster >> 16) as u16).to_le_bytes();
    let lo = ((first_cluster & 0xFFFF) as u16).to_le_bytes();
    e[20..22].copy_from_slice(&hi);
    e[22..24].copy_from_slice(&DOS_TIME_DEFAULT.to_le_bytes());
    e[24..26].copy_from_slice(&DOS_DATE_DEFAULT.to_le_bytes());
    e[26..28].copy_from_slice(&lo);
    e[28..32].copy_from_slice(&size.to_le_bytes());
    e
}

/// Abstract random-access byte storage used by [`Fat32Volume`] for both in-memory disks
/// and real block-device partitions (such as Pixel 4a's 4K-sector ESP).
pub trait FatStorage {
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()>;
    fn write_at(&mut self, offset: u64, data: &[u8]) -> io::Result<()>;
    fn flush(&mut self) -> io::Result<()>;
}

struct SliceStorageRef<'a>(&'a [u8]);

impl<'a> FatStorage for SliceStorageRef<'a> {
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        let start = usize::try_from(offset)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "offset overflow"))?;
        let end = start
            .checked_add(buf.len())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "range overflow"))?;
        if end > self.0.len() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "FAT32 read past end of image",
            ));
        }
        buf.copy_from_slice(&self.0[start..end]);
        Ok(())
    }

    fn write_at(&mut self, _offset: u64, _data: &[u8]) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "read-only slice storage",
        ))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct SliceStorageMut<'a>(&'a mut [u8]);

impl<'a> FatStorage for SliceStorageMut<'a> {
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        SliceStorageRef(self.0).read_at(offset, buf)
    }

    fn write_at(&mut self, offset: u64, data: &[u8]) -> io::Result<()> {
        let start = usize::try_from(offset)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "offset overflow"))?;
        let end = start
            .checked_add(data.len())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "range overflow"))?;
        if end > self.0.len() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "FAT32 write past end of image",
            ));
        }
        self.0[start..end].copy_from_slice(data);
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Parsed FAT32 BIOS Parameter Block.
#[derive(Debug, Clone)]
pub struct Fat32Bpb {
    pub bytes_per_sector: u32,
    pub sectors_per_cluster: u32,
    pub reserved_sectors: u32,
    pub num_fats: u32,
    pub total_sectors: u64,
    pub fat_sectors: u32,
    pub root_cluster: u32,
    pub fsinfo_sector: u32,
    pub cluster_bytes: usize,
    pub fat0_offset: u64,
    pub data_start_offset: u64,
    pub max_cluster: u32,
}

impl Fat32Bpb {
    pub fn parse(bs: &[u8]) -> io::Result<Self> {
        if bs.len() < 512 || bs[510] != 0x55 || bs[511] != 0xAA {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid FAT32 boot sector signature",
            ));
        }
        let bytes_per_sector = u16::from_le_bytes([bs[11], bs[12]]) as u32;
        let sectors_per_cluster = bs[13] as u32;
        let reserved_sectors = u16::from_le_bytes([bs[14], bs[15]]) as u32;
        let num_fats = bs[16] as u32;
        let fat16 = u16::from_le_bytes([bs[22], bs[23]]);
        let tot16 = u16::from_le_bytes([bs[19], bs[20]]) as u64;
        let tot32 = u32::from_le_bytes([bs[32], bs[33], bs[34], bs[35]]) as u64;
        let total_sectors = if tot16 != 0 { tot16 } else { tot32 };
        let fat_sectors = u32::from_le_bytes([bs[36], bs[37], bs[38], bs[39]]);
        let root_cluster = u32::from_le_bytes([bs[44], bs[45], bs[46], bs[47]]);
        let fsinfo_sector = u16::from_le_bytes([bs[48], bs[49]]) as u32;

        if !matches!(bytes_per_sector, 512 | 1024 | 2048 | 4096)
            || sectors_per_cluster == 0
            || !sectors_per_cluster.is_power_of_two()
            || num_fats == 0
            || fat16 != 0
            || fat_sectors == 0
            || root_cluster < 2
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unsupported or invalid FAT32 BPB geometry",
            ));
        }

        let data_start_sec = reserved_sectors as u64 + (num_fats as u64) * (fat_sectors as u64);
        if total_sectors <= data_start_sec {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "FAT32 data area empty",
            ));
        }
        let data_clusters = (total_sectors - data_start_sec) / (sectors_per_cluster as u64);
        let max_cluster = (data_clusters as u32).saturating_add(1);
        let cluster_bytes = (bytes_per_sector as usize) * (sectors_per_cluster as usize);

        Ok(Self {
            bytes_per_sector,
            sectors_per_cluster,
            reserved_sectors,
            num_fats,
            total_sectors,
            fat_sectors,
            root_cluster,
            fsinfo_sector,
            cluster_bytes,
            fat0_offset: (reserved_sectors as u64) * (bytes_per_sector as u64),
            data_start_offset: data_start_sec * (bytes_per_sector as u64),
            max_cluster,
        })
    }

    pub fn cluster_offset(&self, cluster: u32) -> io::Result<u64> {
        if cluster < 2 || cluster > self.max_cluster {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("FAT32 cluster {cluster} out of bounds"),
            ));
        }
        Ok(self.data_start_offset + ((cluster - 2) as u64) * (self.cluster_bytes as u64))
    }
}

/// Directory entry discovered inside a FAT32 directory.
#[derive(Debug, Clone)]
pub struct Fat32Entry {
    pub short_name: [u8; 11],
    pub lfn_name: Option<String>,
    pub attr: u8,
    pub is_dir: bool,
    pub is_volume_id: bool,
    pub first_cluster: u32,
    pub size: u32,
    pub entry_offset: u64,
}

impl Fat32Entry {
    pub fn display_short_name(&self) -> String {
        decode_83_name(&self.short_name)
    }

    pub fn matches_name(&self, query: &str) -> bool {
        if let Some(ref lfn) = self.lfn_name {
            if lfn.eq_ignore_ascii_case(query) {
                return true;
            }
        }
        self.display_short_name().eq_ignore_ascii_case(query)
    }
}

/// Generic FAT32 reader and writer operating over any [`FatStorage`].
pub struct Fat32Volume<'a, S: FatStorage> {
    storage: &'a mut S,
    pub bpb: Fat32Bpb,
}

impl<'a, S: FatStorage> Fat32Volume<'a, S> {
    pub fn open(storage: &'a mut S) -> io::Result<Self> {
        let mut bs = [0u8; 512];
        storage.read_at(0, &mut bs)?;
        let bpb = Fat32Bpb::parse(&bs)?;
        Ok(Self { storage, bpb })
    }

    pub fn read_fat_entry(&mut self, cluster: u32) -> io::Result<u32> {
        let off = self.bpb.fat0_offset + (cluster as u64) * 4;
        let mut buf = [0u8; 4];
        self.storage.read_at(off, &mut buf)?;
        Ok(u32::from_le_bytes(buf) & FAT32_MASK)
    }

    pub fn write_fat_entry(&mut self, cluster: u32, value: u32) -> io::Result<()> {
        let fat_bytes = (self.bpb.fat_sectors as u64) * (self.bpb.bytes_per_sector as u64);
        let rel = (cluster as u64) * 4;
        let mut cur = [0u8; 4];
        self.storage.read_at(self.bpb.fat0_offset + rel, &mut cur)?;
        let preserved = u32::from_le_bytes(cur) & !FAT32_MASK;
        let new_bytes = (preserved | (value & FAT32_MASK)).to_le_bytes();
        for f in 0..(self.bpb.num_fats as u64) {
            let off = self.bpb.fat0_offset + f * fat_bytes + rel;
            self.storage.write_at(off, &new_bytes)?;
        }
        Ok(())
    }

    pub fn cluster_chain(&mut self, start: u32) -> io::Result<Vec<u32>> {
        let mut chain = Vec::new();
        if start < 2 {
            return Ok(chain);
        }
        let mut cur = start;
        let limit = self.bpb.max_cluster.saturating_sub(1) as usize;
        for _ in 0..limit {
            if cur < 2 || cur > self.bpb.max_cluster {
                break;
            }
            chain.push(cur);
            let next = self.read_fat_entry(cur)?;
            if next >= 0x0FFF_FFF8 || next == 0 {
                break;
            }
            cur = next;
        }
        Ok(chain)
    }

    pub fn list_dir(&mut self, dir_cluster: u32) -> io::Result<Vec<Fat32Entry>> {
        let chain = self.cluster_chain(dir_cluster)?;
        let mut entries = Vec::new();
        let mut lfn_parts: Vec<(u8, u8, String)> = Vec::new();
        let mut clus_buf = vec![0u8; self.bpb.cluster_bytes];

        for clus in chain {
            let clus_off = self.bpb.cluster_offset(clus)?;
            self.storage.read_at(clus_off, &mut clus_buf)?;
            for (idx, chunk) in clus_buf.chunks_exact(32).enumerate() {
                let first = chunk[0];
                if first == 0x00 {
                    return Ok(entries);
                }
                if first == 0xE5 {
                    lfn_parts.clear();
                    continue;
                }
                let attr = chunk[11];
                if (attr & 0x3F) == ATTR_LONG_NAME {
                    let ord = chunk[0];
                    let seq = ord & 0x1F;
                    let csum = chunk[13];
                    if (ord & 0x40) != 0 {
                        lfn_parts.clear();
                    }
                    lfn_parts.push((seq, csum, decode_lfn_chunk(chunk)));
                    continue;
                }

                let mut short_name = [0u8; 11];
                short_name.copy_from_slice(&chunk[0..11]);
                let expected_csum = short_name_checksum(&short_name);
                let lfn_name = if !lfn_parts.is_empty()
                    && lfn_parts.iter().all(|(_, c, _)| *c == expected_csum)
                {
                    lfn_parts.sort_by_key(|(seq, _, _)| *seq);
                    let mut full = String::new();
                    for (_, _, part) in &lfn_parts {
                        full.push_str(part);
                    }
                    Some(full)
                } else {
                    None
                };
                lfn_parts.clear();

                let hi = u16::from_le_bytes([chunk[20], chunk[21]]) as u32;
                let lo = u16::from_le_bytes([chunk[26], chunk[27]]) as u32;
                let first_cluster = (hi << 16) | lo;
                let size = u32::from_le_bytes([chunk[28], chunk[29], chunk[30], chunk[31]]);

                entries.push(Fat32Entry {
                    short_name,
                    lfn_name,
                    attr,
                    is_dir: (attr & ATTR_DIRECTORY) != 0,
                    is_volume_id: (attr & ATTR_VOLUME_ID) != 0,
                    first_cluster,
                    size,
                    entry_offset: clus_off + (idx * 32) as u64,
                });
            }
        }
        Ok(entries)
    }

    pub fn read_entry_data(&mut self, entry: &Fat32Entry) -> io::Result<Vec<u8>> {
        if entry.size == 0 || entry.first_cluster < 2 {
            return Ok(Vec::new());
        }
        let chain = self.cluster_chain(entry.first_cluster)?;
        let mut out = Vec::with_capacity(entry.size as usize);
        let mut rem = entry.size as usize;
        let mut buf = vec![0u8; self.bpb.cluster_bytes];
        for clus in chain {
            if rem == 0 {
                break;
            }
            let off = self.bpb.cluster_offset(clus)?;
            self.storage.read_at(off, &mut buf)?;
            let take = rem.min(self.bpb.cluster_bytes);
            out.extend_from_slice(&buf[..take]);
            rem -= take;
        }
        Ok(out)
    }

    pub fn read_file_in_dir(&mut self, dir_cluster: u32, name: &str) -> io::Result<Option<Vec<u8>>> {
        let entries = self.list_dir(dir_cluster)?;
        let Some(ent) = entries
            .into_iter()
            .find(|e| !e.is_dir && !e.is_volume_id && e.matches_name(name))
        else {
            return Ok(None);
        };
        Ok(Some(self.read_entry_data(&ent)?))
    }

    /// Replaces or creates a file at `path` (e.g. `["spectreos", "vmlinuz"]`), creating
    /// intermediate directories if missing, and flushes FAT + FSInfo updates.
    pub fn write_or_replace_file(&mut self, path: &[&str], contents: &[u8]) -> io::Result<()> {
        if path.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "empty FAT32 path"));
        }
        let mut dir_cluster = self.bpb.root_cluster;
        for &dir_name in &path[..path.len() - 1] {
            let entries = self.list_dir(dir_cluster)?;
            if let Some(existing) = entries
                .into_iter()
                .find(|e| e.is_dir && e.matches_name(dir_name))
            {
                dir_cluster = existing.first_cluster;
            } else {
                dir_cluster = self.create_subdir(dir_cluster, dir_name)?;
            }
        }

        let file_name = path[path.len() - 1];
        let entries = self.list_dir(dir_cluster)?;
        if let Some(existing) = entries
            .into_iter()
            .find(|e| !e.is_dir && !e.is_volume_id && e.matches_name(file_name))
        {
            if existing.first_cluster >= 2 {
                self.free_chain(existing.first_cluster)?;
            }
            let new_first = self.alloc_and_write_chain(contents)?;
            self.update_dir_entry_cluster_and_size(
                existing.entry_offset,
                new_first,
                contents.len() as u32,
            )?;
        } else {
            let new_first = self.alloc_and_write_chain(contents)?;
            self.insert_dir_entry(dir_cluster, file_name, ATTR_ARCHIVE, new_first, contents.len() as u32)?;
        }
        self.refresh_fsinfo()?;
        self.storage.flush()
    }

    fn create_subdir(&mut self, parent_cluster: u32, name: &str) -> io::Result<u32> {
        let clus = self.alloc_zeroed_cluster()?;
        let dot = make_short_dir_entry(*b".          ", ATTR_DIRECTORY, clus, 0);
        let parent_for_dotdot = if parent_cluster == self.bpb.root_cluster {
            0
        } else {
            parent_cluster
        };
        let dotdot = make_short_dir_entry(*b"..         ", ATTR_DIRECTORY, parent_for_dotdot, 0);
        let clus_off = self.bpb.cluster_offset(clus)?;
        self.storage.write_at(clus_off, &dot)?;
        self.storage.write_at(clus_off + 32, &dotdot)?;
        self.insert_dir_entry(parent_cluster, name, ATTR_DIRECTORY, clus, 0)?;
        Ok(clus)
    }

    fn free_chain(&mut self, start: u32) -> io::Result<()> {
        let chain = self.cluster_chain(start)?;
        for clus in chain {
            self.write_fat_entry(clus, 0)?;
        }
        Ok(())
    }

    fn alloc_free_cluster(&mut self) -> io::Result<u32> {
        for clus in 2..=self.bpb.max_cluster {
            if self.read_fat_entry(clus)? == 0 {
                self.write_fat_entry(clus, FAT32_EOC)?;
                return Ok(clus);
            }
        }
        Err(io::Error::new(
            io::ErrorKind::StorageFull,
            "no free clusters left on FAT32 filesystem",
        ))
    }

    fn alloc_zeroed_cluster(&mut self) -> io::Result<u32> {
        let clus = self.alloc_free_cluster()?;
        let zeros = vec![0u8; self.bpb.cluster_bytes];
        let off = self.bpb.cluster_offset(clus)?;
        self.storage.write_at(off, &zeros)?;
        Ok(clus)
    }

    fn alloc_and_write_chain(&mut self, data: &[u8]) -> io::Result<u32> {
        if data.is_empty() {
            return Ok(0);
        }
        let n_clusters = data.len().div_ceil(self.bpb.cluster_bytes);
        let mut first = 0u32;
        let mut prev = 0u32;
        let mut padded = vec![0u8; self.bpb.cluster_bytes];
        for idx in 0..n_clusters {
            let clus = self.alloc_free_cluster()?;
            if first == 0 {
                first = clus;
            }
            if prev != 0 {
                self.write_fat_entry(prev, clus)?;
            }
            let start = idx * self.bpb.cluster_bytes;
            let end = (start + self.bpb.cluster_bytes).min(data.len());
            let chunk = &data[start..end];
            padded[..chunk.len()].copy_from_slice(chunk);
            if chunk.len() < padded.len() {
                padded[chunk.len()..].fill(0);
            }
            let off = self.bpb.cluster_offset(clus)?;
            self.storage.write_at(off, &padded)?;
            prev = clus;
        }
        Ok(first)
    }

    fn update_dir_entry_cluster_and_size(
        &mut self,
        entry_offset: u64,
        first_cluster: u32,
        size: u32,
    ) -> io::Result<()> {
        let mut ent = [0u8; 32];
        self.storage.read_at(entry_offset, &mut ent)?;
        let hi = ((first_cluster >> 16) as u16).to_le_bytes();
        let lo = ((first_cluster & 0xFFFF) as u16).to_le_bytes();
        ent[20..22].copy_from_slice(&hi);
        ent[22..24].copy_from_slice(&DOS_TIME_DEFAULT.to_le_bytes());
        ent[24..26].copy_from_slice(&DOS_DATE_DEFAULT.to_le_bytes());
        ent[26..28].copy_from_slice(&lo);
        ent[28..32].copy_from_slice(&size.to_le_bytes());
        self.storage.write_at(entry_offset, &ent)
    }

    fn insert_dir_entry(
        &mut self,
        dir_cluster: u32,
        name: &str,
        attr: u8,
        first_cluster: u32,
        size: u32,
    ) -> io::Result<()> {
        let existing = self.list_dir(dir_cluster)?;
        let (short_name, needs_lfn) = match encode_83_exact(name) {
            Some(s) => (s, false),
            None => {
                let mut salt = dir_cluster ^ hash_name_u32(name);
                let candidate = loop {
                    let cand = derive_short_83(name, salt);
                    if !existing.iter().any(|e| e.short_name == cand) {
                        break cand;
                    }
                    salt = salt.wrapping_add(1);
                };
                (candidate, true)
            }
        };
        let mut raw_records: Vec<[u8; 32]> = Vec::new();
        if needs_lfn {
            raw_records.extend(encode_lfn_entries(name, short_name_checksum(&short_name)));
        }
        raw_records.push(make_short_dir_entry(short_name, attr, first_cluster, size));

        let needed = raw_records.len();
        let offsets = self.find_or_alloc_dir_slots(dir_cluster, needed)?;
        for (off, rec) in offsets.into_iter().zip(raw_records.into_iter()) {
            self.storage.write_at(off, &rec)?;
        }
        Ok(())
    }

    fn find_or_alloc_dir_slots(&mut self, dir_cluster: u32, count: usize) -> io::Result<Vec<u64>> {
        let mut chain = self.cluster_chain(dir_cluster)?;
        let entries_per_clus = self.bpb.cluster_bytes / 32;
        let mut clus_buf = vec![0u8; self.bpb.cluster_bytes];
        let mut run: Vec<u64> = Vec::new();
        let mut hit_end_marker = false;

        for &clus in &chain {
            let clus_off = self.bpb.cluster_offset(clus)?;
            self.storage.read_at(clus_off, &mut clus_buf)?;
            for idx in 0..entries_per_clus {
                let first = clus_buf[idx * 32];
                let slot_off = clus_off + (idx * 32) as u64;
                if first == 0x00 || hit_end_marker {
                    hit_end_marker = true;
                    run.push(slot_off);
                } else if first == 0xE5 {
                    run.push(slot_off);
                } else {
                    run.clear();
                }
                if run.len() == count {
                    return Ok(run);
                }
            }
        }

        while run.len() < count {
            let new_clus = self.alloc_zeroed_cluster()?;
            if let Some(&last) = chain.last() {
                self.write_fat_entry(last, new_clus)?;
            }
            chain.push(new_clus);
            let clus_off = self.bpb.cluster_offset(new_clus)?;
            for idx in 0..entries_per_clus {
                run.push(clus_off + (idx * 32) as u64);
                if run.len() == count {
                    return Ok(run);
                }
            }
        }
        Ok(run)
    }

    fn refresh_fsinfo(&mut self) -> io::Result<()> {
        if self.bpb.fsinfo_sector == 0 || self.bpb.fsinfo_sector >= self.bpb.reserved_sectors {
            return Ok(());
        }
        let off = (self.bpb.fsinfo_sector as u64) * (self.bpb.bytes_per_sector as u64);
        let mut fsi = [0u8; 512];
        self.storage.read_at(off, &mut fsi)?;
        if u32::from_le_bytes([fsi[0], fsi[1], fsi[2], fsi[3]]) != 0x4161_5252
            || u32::from_le_bytes([fsi[484], fsi[485], fsi[486], fsi[487]]) != 0x6141_7272
        {
            return Ok(());
        }
        let mut free_count = 0u32;
        let mut next_free = 0xFFFF_FFFFu32;
        for clus in 2..=self.bpb.max_cluster {
            if self.read_fat_entry(clus)? == 0 {
                free_count += 1;
                if next_free == 0xFFFF_FFFF {
                    next_free = clus;
                }
            }
        }
        fsi[488..492].copy_from_slice(&free_count.to_le_bytes());
        fsi[492..496].copy_from_slice(&next_free.to_le_bytes());
        self.storage.write_at(off, &fsi)
    }
}

fn decode_83_name(raw: &[u8; 11]) -> String {
    let base = std::str::from_utf8(&raw[0..8])
        .unwrap_or("")
        .trim_end_matches(' ');
    let ext = std::str::from_utf8(&raw[8..11])
        .unwrap_or("")
        .trim_end_matches(' ');
    if ext.is_empty() {
        base.to_string()
    } else {
        format!("{base}.{ext}")
    }
}

fn short_name_checksum(short_name: &[u8; 11]) -> u8 {
    let mut sum = 0u8;
    for &b in short_name {
        sum = sum.rotate_right(1).wrapping_add(b);
    }
    sum
}

fn decode_lfn_chunk(entry: &[u8]) -> String {
    let offsets = [
        1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30,
    ];
    let mut units = Vec::with_capacity(13);
    for &off in &offsets {
        let u = u16::from_le_bytes([entry[off], entry[off + 1]]);
        if u == 0x0000 || u == 0xFFFF {
            break;
        }
        units.push(u);
    }
    String::from_utf16_lossy(&units)
}

fn encode_83_exact(name: &str) -> Option<[u8; 11]> {
    if name.is_empty() || name.starts_with('.') {
        return None;
    }
    let (base, ext) = match name.split_once('.') {
        Some((b, e)) => {
            if e.contains('.') || e.is_empty() || e.len() > 3 {
                return None;
            }
            (b, e)
        }
        None => (name, ""),
    };
    if base.is_empty() || base.len() > 8 {
        return None;
    }
    let valid_char = |c: u8| {
        c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-' | b'$' | b'~')
    };
    if !base.bytes().all(valid_char) || !ext.bytes().all(valid_char) {
        return None;
    }
    let mut out = [b' '; 11];
    out[..base.len()].copy_from_slice(base.as_bytes());
    out[8..8 + ext.len()].copy_from_slice(ext.as_bytes());
    Some(out)
}

fn hash_name_u32(name: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in name.bytes() {
        h ^= b.to_ascii_uppercase() as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

fn derive_short_83(name: &str, salt: u32) -> [u8; 11] {
    let clean = |s: &str| -> String {
        s.bytes()
            .filter_map(|b| {
                let u = b.to_ascii_uppercase();
                if u.is_ascii_alphanumeric() || matches!(u, b'_' | b'-') {
                    Some(u as char)
                } else {
                    None
                }
            })
            .collect()
    };
    let (raw_base, raw_ext) = name.rsplit_once('.').unwrap_or((name, ""));
    let mut base = clean(raw_base);
    if base.is_empty() {
        base.push_str("FILE");
    }
    let mut ext = clean(raw_ext);
    ext.truncate(3);

    let suffix = format!("~{}", (salt % 99) + 1);
    let max_prefix = 8usize.saturating_sub(suffix.len());
    base.truncate(max_prefix);
    base.push_str(&suffix);

    let mut out = [b' '; 11];
    for (i, b) in base.bytes().take(8).enumerate() {
        out[i] = b;
    }
    for (i, b) in ext.bytes().take(3).enumerate() {
        out[8 + i] = b;
    }
    out
}

fn encode_lfn_entries(name: &str, checksum: u8) -> Vec<[u8; 32]> {
    let units: Vec<u16> = name.encode_utf16().collect();
    let total_chunks = units.len().div_ceil(13).max(1);
    let offsets = [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30];
    let mut entries = Vec::with_capacity(total_chunks);
    for seq in (1..=total_chunks).rev() {
        let mut rec = [0u8; 32];
        rec[0] = if seq == total_chunks {
            (seq as u8) | 0x40
        } else {
            seq as u8
        };
        rec[11] = ATTR_LONG_NAME;
        rec[13] = checksum;
        let start = (seq - 1) * 13;
        for (slot, &off) in offsets.iter().enumerate() {
            let idx = start + slot;
            let val: u16 = if idx < units.len() {
                units[idx]
            } else if idx == units.len() {
                0x0000
            } else {
                0xFFFF
            };
            rec[off..off + 2].copy_from_slice(&val.to_le_bytes());
        }
        entries.push(rec);
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ums_protocol::{
        BotEngine, CommandBlockWrapper, CommandStatusWrapper, CswStatus, LunBackend,
        UmsTransport, CBW_FLAG_DATA_IN, CSW_LEN, scsi_op,
    };
    use std::collections::VecDeque;
    use std::process::Command;

    #[derive(Default)]
    struct MockBus {
        out: VecDeque<u8>,
        in_buf: Vec<u8>,
    }

    impl MockBus {
        fn send_write10(&mut self, lba: u32, blocks: u16, data: &[u8]) {
            let mut cdb = [0u8; 16];
            cdb[0] = scsi_op::WRITE_10;
            cdb[2..6].copy_from_slice(&lba.to_be_bytes());
            cdb[7..9].copy_from_slice(&blocks.to_be_bytes());
            let cbw = CommandBlockWrapper {
                tag: lba + 1,
                data_transfer_len: data.len() as u32,
                flags: 0,
                lun: 0,
                cb_len: 10,
                cdb,
            };
            self.out.extend(cbw.encode());
            self.out.extend(data);
        }

        fn send_sync(&mut self) {
            let mut cdb = [0u8; 16];
            cdb[0] = scsi_op::SYNCHRONIZE_CACHE_10;
            let cbw = CommandBlockWrapper {
                tag: 9999,
                data_transfer_len: 0,
                flags: 0,
                lun: 0,
                cb_len: 10,
                cdb,
            };
            self.out.extend(cbw.encode());
        }

        fn send_read10(&mut self, lba: u32, blocks: u16) {
            let mut cdb = [0u8; 16];
            cdb[0] = scsi_op::READ_10;
            cdb[2..6].copy_from_slice(&lba.to_be_bytes());
            cdb[7..9].copy_from_slice(&blocks.to_be_bytes());
            let cbw = CommandBlockWrapper {
                tag: lba + 500,
                data_transfer_len: (blocks as u32) * 512,
                flags: CBW_FLAG_DATA_IN,
                lun: 0,
                cb_len: 10,
                cdb,
            };
            self.out.extend(cbw.encode());
        }
    }

    impl UmsTransport for MockBus {
        fn read_out(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = buf.len().min(self.out.len());
            for b in buf.iter_mut().take(n) {
                *b = self.out.pop_front().unwrap();
            }
            Ok(n)
        }
        fn write_in(&mut self, data: &[u8]) -> io::Result<()> {
            self.in_buf.extend_from_slice(data);
            Ok(())
        }
        fn stall_in(&mut self) -> io::Result<()> {
            Ok(())
        }
        fn stall_out(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn fat32_image_validates_with_fsck_and_contains_all_files() {
        let files = RescueFiles {
            readme: default_readme_text(),
            bootrpt: "stage=stage1\ncode=TEST\n".to_string(),
            dmesg: "[0.0] kernel booted\n".to_string(),
            stage1: "stage1 failed\n".to_string(),
            stage2: "stage2 skipped\n".to_string(),
            pstore: "no pstore\n".to_string(),
            cmd_txt: default_cmd_template(),
        };
        let mut disk = Fat32RescueDisk::new(&files);
        assert_eq!(disk.block_size(), 512);
        assert_eq!(disk.block_count(), (DEFAULT_FAT32_SIZE_BYTES / 512) as u64);
        assert_eq!(disk.scan_pending_command(), None);

        assert_eq!(
            disk.read_file(None, "BOOTRPT.TXT").unwrap(),
            files.bootrpt.as_bytes()
        );
        assert_eq!(
            disk.read_file(None, "DMESG.LOG").unwrap(),
            files.dmesg.as_bytes()
        );
        assert_eq!(
            disk.read_file(None, "STAGE1.LOG").unwrap(),
            files.stage1.as_bytes()
        );
        assert_eq!(
            disk.read_file(None, "STAGE2.LOG").unwrap(),
            files.stage2.as_bytes()
        );
        assert_eq!(
            disk.read_file(None, "PSTORE.LOG").unwrap(),
            files.pstore.as_bytes()
        );
        assert_eq!(
            disk.read_file(None, "CMD.TXT").unwrap(),
            files.cmd_txt.as_bytes()
        );
        assert_eq!(
            disk.read_file(None, "README.TXT").unwrap(),
            files.readme.as_bytes()
        );

        // Stage a file in KERNEL/ and verify fsck.fat -vn passes cleanly
        disk.write_or_replace_file(&["KERNEL", "VMLINUZ"], b"KERNEL-BYTES")
            .unwrap();
        let staged = disk.extract_staged_kernel();
        assert_eq!(staged.vmlinuz.as_deref(), Some(b"KERNEL-BYTES".as_slice()));

        if let Ok(fsck_path) = Command::new("which").arg("fsck.fat").output() {
            if fsck_path.status.success() {
                let tmp = std::env::temp_dir().join(format!(
                    "spectre-rescue-fat32-{}.img",
                    std::process::id()
                ));
                std::fs::write(&tmp, disk.as_bytes()).unwrap();
                let out = Command::new("fsck.fat").args(["-vn"]).arg(&tmp).output().unwrap();
                let _ = std::fs::remove_file(&tmp);
                assert!(
                    out.status.success(),
                    "fsck.fat failed:\nstdout: {}\nstderr: {}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                );
            }
        }
    }

    #[test]
    fn bot_write_cmd_txt_and_trigger_files_detected() {
        let files = RescueFiles {
            bootrpt: "report".into(),
            ..RescueFiles::default()
        };
        let shared = Arc::new(Mutex::new(Fat32RescueDisk::new(&files)));

        // Mutate a copy to obtain exact FAT32 sectors for CMD.TXT = "reboot-fastboot\n", then
        // replay those sectors through BotEngine SCSI WRITE(10) + SYNCHRONIZE CACHE!
        let mut host_copy = shared.lock().unwrap().clone();
        host_copy
            .write_or_replace_file(&["CMD.TXT"], b"# comment\nreboot-fastboot\n")
            .unwrap();

        let changed_sectors: Vec<(u32, Vec<u8>)> = shared
            .lock()
            .unwrap()
            .as_bytes()
            .chunks_exact(512)
            .zip(host_copy.as_bytes().chunks_exact(512))
            .enumerate()
            .filter_map(|(idx, (a, b))| {
                if a != b {
                    Some((idx as u32, b.to_vec()))
                } else {
                    None
                }
            })
            .collect();
        assert!(!changed_sectors.is_empty());

        let mut bus = MockBus::default();
        for (lba, bytes) in &changed_sectors {
            bus.send_write10(*lba, 1, bytes);
        }
        bus.send_sync();
        bus.send_read10(0, 1);

        let mut engine = BotEngine::new(vec![Box::new(SharedFat32Lun(shared.clone()))]);
        let processed = engine.run_until_eof(&mut bus).unwrap();
        assert_eq!(processed, changed_sectors.len() + 2);

        // Last response is READ(10) 512 bytes + CSW
        let last_csw = CommandStatusWrapper::parse(&bus.in_buf[bus.in_buf.len() - CSW_LEN..]).unwrap();
        assert_eq!(last_csw.status, CswStatus::Pass);

        assert_eq!(
            shared.lock().unwrap().scan_pending_command(),
            Some(RescueAction::RebootFastboot)
        );

        // Also verify trigger files and other CMD.TXT commands
        for (cmd, expected) in [
            ("reboot-phone\n", RescueAction::RebootNormal),
            ("poweroff\n", RescueAction::PowerOff),
            ("swap-kernel\n", RescueAction::SwapKernel),
            ("swap-and-reboot\n", RescueAction::SwapKernelAndReboot),
            ("reboot-recovery\n", RescueAction::RebootRecovery),
            ("expose-raw-ufs\n", RescueAction::ExposeRawUfs),
        ] {
            let mut d = Fat32RescueDisk::with_size_bytes(8 * 1024 * 1024, &files);
            d.write_or_replace_file(&["CMD.TXT"], cmd.as_bytes()).unwrap();
            assert_eq!(d.scan_pending_command(), Some(expected));
        }

        let mut d_trig = Fat32RescueDisk::with_size_bytes(8 * 1024 * 1024, &files);
        d_trig.write_or_replace_file(&["SWAPBOOT.CMD"], b"").unwrap();
        assert_eq!(
            d_trig.scan_pending_command(),
            Some(RescueAction::SwapKernelAndReboot)
        );
        let mut d_trig = Fat32RescueDisk::with_size_bytes(8 * 1024 * 1024, &files);
        d_trig.write_or_replace_file(&["FASTBOOT.CMD"], b"").unwrap();
        assert_eq!(
            d_trig.scan_pending_command(),
            Some(RescueAction::RebootFastboot)
        );
    }
}
