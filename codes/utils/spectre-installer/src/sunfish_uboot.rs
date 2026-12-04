use sha2::{Digest, Sha256};

pub const UBOOT_ASSET_NAME: &str = "u-boot-sm7150-google-sunfish.img";
pub const PAGE_SIZE: usize = 4096;
pub const KERNEL_ADDR: u32 = 0x0000_8000;
pub const MAX_UBOOT_BYTES: usize = 16 * 1024 * 1024;
const FDT_MAGIC: [u8; 4] = [0xd0, 0x0d, 0xfe, 0xed];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UBootInfo {
    pub image_bytes: usize,
    pub kernel_bytes: usize,
    pub dtb_bytes: usize,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotPartitions {
    pub slot: Option<String>,
    pub boot_partition: String,
    pub dtbo_partition: String,
}

#[cfg(has_bundled_sunfish_uboot)]
pub fn bundled() -> Option<&'static [u8]> {
    Some(include_bytes!(env!("SPECTRE_SUNFISH_UBOOT")))
}

#[cfg(not(has_bundled_sunfish_uboot))]
pub fn bundled() -> Option<&'static [u8]> {
    None
}

fn align_up(value: usize, align: usize) -> Option<usize> {
    let rem = value % align;
    if rem == 0 {
        Some(value)
    } else {
        value.checked_add(align - rem)
    }
}

fn read_le32(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}

fn read_be32(data: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes(data[offset..offset + 4].try_into().unwrap())
}

/// Pure-Rust RFC 3174 SHA-1 used only to verify the legacy Android boot v0
/// header integrity ID (`header[576..596]`). Cryptographic release authenticity
/// is enforced separately via Ed25519 + SHA-256.
fn sha1_android_boot_id(kernel: &[u8]) -> [u8; 20] {
    struct Sha1 {
        h: [u32; 5],
        buf: [u8; 64],
        buf_len: usize,
        total_bytes: u64,
    }
    impl Sha1 {
        fn new() -> Self {
            Self {
                h: [
                    0x6745_2301,
                    0xEFCD_AB89,
                    0x98BA_DCFE,
                    0x1032_5476,
                    0xC3D2_E1F0,
                ],
                buf: [0; 64],
                buf_len: 0,
                total_bytes: 0,
            }
        }
        fn compress(&mut self, block: &[u8; 64]) {
            let mut w = [0u32; 80];
            for (i, chunk) in block.chunks_exact(4).enumerate() {
                w[i] = u32::from_be_bytes(chunk.try_into().unwrap());
            }
            for i in 16..80 {
                w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
            }
            let [mut a, mut b, mut c, mut d, mut e] = self.h;
            for (i, &wi) in w.iter().enumerate() {
                let (f, k) = match i {
                    0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999),
                    20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                    40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                    _ => (b ^ c ^ d, 0xCA62_C1D6),
                };
                let temp = a
                    .rotate_left(5)
                    .wrapping_add(f)
                    .wrapping_add(e)
                    .wrapping_add(k)
                    .wrapping_add(wi);
                e = d;
                d = c;
                c = b.rotate_left(30);
                b = a;
                a = temp;
            }
            self.h[0] = self.h[0].wrapping_add(a);
            self.h[1] = self.h[1].wrapping_add(b);
            self.h[2] = self.h[2].wrapping_add(c);
            self.h[3] = self.h[3].wrapping_add(d);
            self.h[4] = self.h[4].wrapping_add(e);
        }
        fn update(&mut self, mut data: &[u8]) {
            self.total_bytes += data.len() as u64;
            if self.buf_len > 0 {
                let take = (64 - self.buf_len).min(data.len());
                self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
                self.buf_len += take;
                data = &data[take..];
                if self.buf_len == 64 {
                    let block = self.buf;
                    self.compress(&block);
                    self.buf_len = 0;
                }
            }
            while data.len() >= 64 {
                let block: [u8; 64] = data[..64].try_into().unwrap();
                self.compress(&block);
                data = &data[64..];
            }
            if !data.is_empty() {
                self.buf[..data.len()].copy_from_slice(data);
                self.buf_len = data.len();
            }
        }
        fn finalize(mut self) -> [u8; 20] {
            let bit_len = self.total_bytes * 8;
            self.update(&[0x80]);
            if self.buf_len > 56 {
                let pad = 64 - self.buf_len;
                self.update(&vec![0u8; pad]);
            }
            let pad = 56 - self.buf_len;
            if pad > 0 {
                self.update(&vec![0u8; pad]);
            }
            self.update(&bit_len.to_be_bytes());
            let mut out = [0u8; 20];
            for (i, word) in self.h.iter().enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
            }
            out
        }
    }

    let mut sha = Sha1::new();
    sha.update(kernel);
    sha.update(&(kernel.len() as u32).to_le_bytes());
    sha.update(&0u32.to_le_bytes()); // ramdisk_size = 0
    sha.update(&0u32.to_le_bytes()); // second_size = 0
    sha.finalize()
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

/// Strictly validates a Pixel 4a (`sm7150-google-sunfish`) U-Boot Android v0 boot image
/// before it is ever permitted to be sent to Fastboot.
pub fn validate(data: &[u8]) -> Result<UBootInfo, String> {
    if data.len() < PAGE_SIZE * 2 || data.len() > MAX_UBOOT_BYTES {
        return Err(format!(
            "Pixel 4a U-Boot image has unexpected size ({} bytes)",
            data.len()
        ));
    }
    if &data[..8] != b"ANDROID!" {
        return Err("U-Boot image is missing the ANDROID! boot header".into());
    }
    let kernel_size = read_le32(data, 8) as usize;
    let kernel_addr = read_le32(data, 12);
    let ramdisk_size = read_le32(data, 16);
    let second_size = read_le32(data, 24);
    let page_size = read_le32(data, 36) as usize;
    let header_version = read_le32(data, 40);

    if page_size != PAGE_SIZE || header_version != 0 {
        return Err(format!(
            "Unsupported U-Boot Android header (v{header_version}, page size {page_size})"
        ));
    }
    if kernel_addr != KERNEL_ADDR {
        return Err(format!(
            "Unexpected Pixel 4a U-Boot kernel load address (0x{kernel_addr:x}, expected 0x{KERNEL_ADDR:x})"
        ));
    }
    if kernel_size < 1024 || ramdisk_size != 0 || second_size != 0 {
        return Err("Unexpected U-Boot payload layout (expected kernel-only v0 boot image)".into());
    }
    let aligned_kernel = align_up(kernel_size, PAGE_SIZE)
        .ok_or_else(|| "U-Boot kernel size overflow".to_owned())?;
    let expected_len = PAGE_SIZE
        .checked_add(aligned_kernel)
        .ok_or_else(|| "U-Boot image size overflow".to_owned())?;
    if data.len() != expected_len {
        return Err(format!(
            "U-Boot image length ({}) does not match header ({expected_len})",
            data.len()
        ));
    }

    let kernel = &data[PAGE_SIZE..PAGE_SIZE + kernel_size];
    let expected_id = sha1_android_boot_id(kernel);
    if data[576..596] != expected_id {
        return Err("U-Boot Android boot header checksum (SHA-1 ID) mismatch".into());
    }
    if kernel.len() < 64 || kernel[0] != 0x1f || kernel[1] != 0x8b {
        return Err("U-Boot payload does not start with a gzip-compressed ARM64 binary".into());
    }

    // Locate the appended DTB whose FDT header totalsize matches the exact tail of `kernel`.
    let dtb_slice = (0..kernel.len().saturating_sub(40))
        .rev()
        .find_map(|pos| {
            if kernel[pos..pos + 4] != FDT_MAGIC {
                return None;
            }
            let total_size = read_be32(kernel, pos + 4) as usize;
            if total_size >= 40 && pos + total_size == kernel.len() {
                Some(&kernel[pos..])
            } else {
                None
            }
        })
        .ok_or_else(|| "U-Boot payload is missing a valid appended device tree (FDT)".to_owned())?;

    if !contains_subslice(dtb_slice, b"google,sunfish\0")
        || !contains_subslice(dtb_slice, b"qcom,sm7150\0")
    {
        return Err(
            "U-Boot device tree does not match Google Pixel 4a (sm7150-google-sunfish)".into(),
        );
    }

    let sha256 = format!("{:x}", Sha256::digest(data));
    Ok(UBootInfo {
        image_bytes: data.len(),
        kernel_bytes: kernel_size,
        dtb_bytes: dtb_slice.len(),
        sha256,
    })
}

/// Resolves and strictly allowlists the exact Fastboot partition targets for U-Boot
/// installation on Pixel 4a so critical bootloader partitions (`abl`, `xbl`, `tz`,
/// `persist`, `modem`, inactive slot) can never be addressed.
pub fn resolve_slot_partitions(
    current_slot: Option<&str>,
    has_slot_boot: bool,
    has_slot_dtbo: bool,
) -> Result<SlotPartitions, String> {
    let slot = match current_slot.map(str::trim).filter(|s| !s.is_empty()) {
        Some("a") => Some("a".to_owned()),
        Some("b") => Some("b".to_owned()),
        Some(other) => {
            return Err(format!(
                "Unexpected Pixel 4a active slot '{other}' (expected 'a' or 'b')"
            ));
        }
        None if has_slot_boot || has_slot_dtbo => {
            return Err("Could not determine Pixel 4a active A/B slot before flashing U-Boot".into());
        }
        None => None,
    };

    let boot_partition = if has_slot_boot {
        format!("boot_{}", slot.as_deref().unwrap())
    } else {
        "boot".to_owned()
    };
    let dtbo_partition = if has_slot_dtbo {
        format!("dtbo_{}", slot.as_deref().unwrap())
    } else {
        "dtbo".to_owned()
    };

    if !matches!(boot_partition.as_str(), "boot" | "boot_a" | "boot_b")
        || !matches!(dtbo_partition.as_str(), "dtbo" | "dtbo_a" | "dtbo_b")
    {
        return Err("Refusing to write non-allowlisted bootloader partition".into());
    }

    Ok(SlotPartitions {
        slot,
        boot_partition,
        dtbo_partition,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_sunfish_uboot() -> Vec<u8> {
        let mut dtb = Vec::new();
        dtb.extend_from_slice(&FDT_MAGIC);
        let body = b"google,sunfish\0qcom,sm7150\0padding1234567890";
        let total = (40 + body.len()) as u32;
        dtb.extend_from_slice(&total.to_be_bytes());
        dtb.resize(40, 0);
        dtb.extend_from_slice(body);

        let mut kernel = vec![0x1f, 0x8b, 0x08, 0x00];
        kernel.resize(2048, 0x55);
        kernel.extend_from_slice(&dtb);

        let mut img = vec![0u8; PAGE_SIZE];
        img[..8].copy_from_slice(b"ANDROID!");
        img[8..12].copy_from_slice(&(kernel.len() as u32).to_le_bytes());
        img[12..16].copy_from_slice(&KERNEL_ADDR.to_le_bytes());
        img[36..40].copy_from_slice(&(PAGE_SIZE as u32).to_le_bytes());
        let id = sha1_android_boot_id(&kernel);
        img[576..596].copy_from_slice(&id);

        img.extend_from_slice(&kernel);
        let pad = align_up(kernel.len(), PAGE_SIZE).unwrap() - kernel.len();
        img.resize(img.len() + pad, 0);
        img
    }

    #[test]
    fn validates_synthetic_sunfish_uboot_and_rejects_tampering() {
        let valid = synthetic_sunfish_uboot();
        let info = validate(&valid).expect("valid sunfish u-boot should pass");
        assert_eq!(info.image_bytes, valid.len());
        assert_eq!(info.sha256.len(), 64);

        // Corrupt header magic
        let mut bad = valid.clone();
        bad[0] = b'X';
        assert!(validate(&bad).is_err());

        // Corrupt payload byte (SHA-1 ID check)
        let mut bad_payload = valid.clone();
        bad_payload[PAGE_SIZE + 10] ^= 0xff;
        assert!(validate(&bad_payload).is_err());

        // Reject non-sunfish DTB
        let mut wrong_dev = valid.clone();
        if let Some(pos) = wrong_dev.windows(14).position(|w| w == b"google,sunfish") {
            wrong_dev[pos..pos + 14].copy_from_slice(b"xiaomi,berylli");
            let ksize = read_le32(&wrong_dev, 8) as usize;
            let new_id = sha1_android_boot_id(&wrong_dev[PAGE_SIZE..PAGE_SIZE + ksize]);
            wrong_dev[576..596].copy_from_slice(&new_id);
        }
        assert!(validate(&wrong_dev).is_err());
    }

    #[test]
    fn resolves_only_allowlisted_active_slot_partitions() {
        let b = resolve_slot_partitions(Some("b"), true, true).unwrap();
        assert_eq!(b.boot_partition, "boot_b");
        assert_eq!(b.dtbo_partition, "dtbo_b");

        let a = resolve_slot_partitions(Some("a"), true, true).unwrap();
        assert_eq!(a.boot_partition, "boot_a");
        assert_eq!(a.dtbo_partition, "dtbo_a");

        assert!(resolve_slot_partitions(Some("c"), true, true).is_err());
        assert!(resolve_slot_partitions(None, true, true).is_err());
        assert!(resolve_slot_partitions(Some("../abl"), true, true).is_err());
    }
}
