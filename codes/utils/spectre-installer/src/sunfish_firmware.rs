use android_sparse_image::{ChunkHeader, ChunkType, FileHeader, HEADER_MAGIC};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use zip::{CompressionMethod, ZipArchive};

pub const FACTORY_DOWNLOAD_PAGE: &str = "https://developers.google.com/android/images#sunfish";
const FACTORY_SHA256: &str = "aafe4e241ef283c6798166c2ac84181a01a7e92987c65a53503e175a4da897fd";
const FACTORY_PREFIX: &str = "sunfish-tq3a.230805.001.s2";
const RADIO: &str = "radio-sunfish-g7150-00112-230505-b-10075601.img";
const CACHE_DIR_NAME: &str = "firmware-aafe4e24";
const CACHE_MANIFEST_NAME: &str = "firmware-aafe4e24.sha256";
const IO_BUF_LEN: usize = 1024 * 1024;

const REQUIRED_BLOBS: &[&str] = &[
    "ath10k/WCN3990/hw1.0/board-2.bin",
    "qcom/sm7150/google/sunfish/a615_zap.mbn",
    "qcom/sm7150/google/sunfish/adsp.mbn",
    "qcom/sm7150/google/sunfish/adspr.jsn",
    "qcom/sm7150/google/sunfish/adsps.jsn",
    "qcom/sm7150/google/sunfish/adspua.jsn",
    "qcom/sm7150/google/sunfish/cdsp.mbn",
    "qcom/sm7150/google/sunfish/cdspr.jsn",
    "qcom/sm7150/google/sunfish/ipa_fws.mbn",
    "qcom/sm7150/google/sunfish/modem.mbn",
    "qcom/sm7150/google/sunfish/modemr.jsn",
    "qcom/sm7150/google/sunfish/modemuw.jsn",
    "qcom/sm7150/google/sunfish/venus.mbn",
    "qcom/sm7150/google/sunfish/wlanmdsp.mbn",
    "qcom/sunfish/fpctzappfingerprint.b00",
    "qcom/sunfish/fpctzappfingerprint.b01",
    "qcom/sunfish/fpctzappfingerprint.b02",
    "qcom/sunfish/fpctzappfingerprint.b03",
    "qcom/sunfish/fpctzappfingerprint.b04",
    "qcom/sunfish/fpctzappfingerprint.b05",
    "qcom/sunfish/fpctzappfingerprint.b06",
    "qcom/sunfish/fpctzappfingerprint.b07",
    "qcom/sunfish/fpctzappfingerprint.mdt",
];

/// Bounded zero-copy `Read + Seek` view into a stored inner archive inside a larger file.
struct SubFile {
    file: File,
    start: u64,
    len: u64,
    pos: u64,
}

impl SubFile {
    fn new(mut file: File, start: u64, len: u64) -> io::Result<Self> {
        file.seek(SeekFrom::Start(start))?;
        Ok(Self {
            file,
            start,
            len,
            pos: 0,
        })
    }
}

impl Read for SubFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let remaining = self.len.saturating_sub(self.pos);
        if remaining == 0 {
            return Ok(0);
        }
        let max = (buf.len() as u64).min(remaining) as usize;
        let read = self.file.read(&mut buf[..max])?;
        self.pos += read as u64;
        Ok(read)
    }
}

impl Seek for SubFile {
    fn seek(&mut self, style: SeekFrom) -> io::Result<u64> {
        let next = match style {
            SeekFrom::Start(offset) => i128::from(offset),
            SeekFrom::End(offset) => i128::from(self.len) + i128::from(offset),
            SeekFrom::Current(offset) => i128::from(self.pos) + i128::from(offset),
        };
        if next < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Cannot seek before start of embedded archive",
            ));
        }
        let clamped = u64::try_from(next).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidInput, "Seek offset overflow")
        })?;
        self.file.seek(SeekFrom::Start(self.start + clamped))?;
        self.pos = clamped;
        Ok(self.pos)
    }
}

fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn hash_tree(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let ty = entry.file_type()?;
        if ty.is_dir() {
            hash_tree(root, &path, out)?;
        } else if ty.is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            let rel = rel
                .to_str()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Non-UTF-8 path"))?
                .replace('\\', "/");
            out.insert(rel, sha256_file(&path)?);
        }
    }
    Ok(())
}

pub fn has_valid_cache(cache_dir: &Path) -> bool {
    let dir = cache_dir.join(CACHE_DIR_NAME);
    let manifest_path = cache_dir.join(CACHE_MANIFEST_NAME);
    if !dir.is_dir() || !manifest_path.is_file() {
        return false;
    }
    let Ok(manifest) = fs::read_to_string(&manifest_path) else {
        return false;
    };
    let mut expected = BTreeMap::new();
    for line in manifest.lines() {
        let Some((digest, rel)) = line.split_once("  ") else {
            return false;
        };
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            return false;
        }
        expected.insert(rel.to_owned(), digest.to_owned());
    }
    if expected.len() != REQUIRED_BLOBS.len() {
        return false;
    }
    for &rel in REQUIRED_BLOBS {
        let Some(digest) = expected.get(rel) else {
            return false;
        };
        let path = dir.join(rel);
        let Ok(actual) = sha256_file(&path) else {
            return false;
        };
        if actual != *digest {
            return false;
        }
    }
    true
}

fn write_cache_manifest(cache_dir: &Path, dir: &Path) -> io::Result<()> {
    let mut hashes = BTreeMap::new();
    hash_tree(dir, dir, &mut hashes)?;
    let mut text = String::new();
    for (rel, digest) in &hashes {
        text.push_str(digest);
        text.push_str("  ");
        text.push_str(rel);
        text.push('\n');
    }
    let tmp = cache_dir.join(format!("{CACHE_MANIFEST_NAME}.tmp"));
    fs::write(&tmp, text)?;
    fs::rename(tmp, cache_dir.join(CACHE_MANIFEST_NAME))
}

/// Returns a verified directory of extracted Pixel 4a firmware blobs, reusing the local
/// cache when intact or extracting only the required blobs from `archive`.
pub fn ensure_cached(
    cache_dir: &Path,
    archive: Option<&Path>,
    mut on_progress: impl FnMut(&str, u32),
) -> Result<PathBuf, Box<dyn Error>> {
    let target = cache_dir.join(CACHE_DIR_NAME);
    if has_valid_cache(cache_dir) {
        on_progress("Using cached Pixel 4a firmware blobs…", 15);
        return Ok(target);
    }
    let archive = archive.ok_or(
        "Download the official Pixel 4a TQ3A.230805.001.S2 factory ZIP, then select the ZIP.",
    )?;
    let staging = tempfile::tempdir_in(cache_dir)?;
    let extracted = staging.path().join("firmware");
    extract_with_progress(archive, &extracted, &mut on_progress)?;
    let manifest_path = cache_dir.join(CACHE_MANIFEST_NAME);
    let _ = fs::remove_file(&manifest_path);
    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    fs::rename(&extracted, &target)?;
    write_cache_manifest(cache_dir, &target)?;
    on_progress("Pixel 4a firmware blobs ready", 15);
    Ok(target)
}

/// Extracts device-specific blobs from the pinned factory ZIP. Linux firmware
/// such as ath10k and generic Adreno files belongs to the OS package set.
pub fn extract(archive: &Path, output: &Path) -> Result<(), Box<dyn Error>> {
    extract_with_progress(archive, output, |_, _| {})
}

pub fn extract_with_progress(
    archive: &Path,
    output: &Path,
    mut on_progress: impl FnMut(&str, u32),
) -> Result<(), Box<dyn Error>> {
    let mut file = File::open(archive).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "Expected the Google Pixel 4a factory ZIP at {}: {error}",
                archive.display()
            ),
        )
    })?;
    let total_bytes = file.metadata()?.len().max(1);
    on_progress("Verifying Pixel 4a factory ZIP…", 0);
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; IO_BUF_LEN];
    let mut hashed = 0u64;
    let mut last_pct = 0u32;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        hashed += n as u64;
        let pct = ((hashed * 8) / total_bytes).min(8) as u32;
        if pct > last_pct {
            last_pct = pct;
            on_progress("Verifying Pixel 4a factory ZIP…", pct);
        }
    }
    if format!("{:x}", hash.finalize()) != FACTORY_SHA256 {
        return Err("Expected the Google Pixel 4a TQ3A.230805.001.S2 factory ZIP".into());
    }
    on_progress("Extracting Pixel 4a firmware blobs…", 9);
    file.rewind()?;
    let outer_clone = file.try_clone()?;
    let mut factory = ZipArchive::new(BufReader::with_capacity(256 * 1024, file))?;
    let work = tempfile::tempdir_in(
        output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    let inner_name = format!("{FACTORY_PREFIX}/image-{FACTORY_PREFIX}.zip");
    let stored_span = {
        let entry = factory.by_name(&inner_name)?;
        if entry.compression() == CompressionMethod::Stored {
            Some((entry.data_start(), entry.size()))
        } else {
            None
        }
    };
    let mut vendor = tempfile::tempfile_in(work.path())?;
    if let Some((start, len)) = stored_span {
        // Zero-copy: seek directly to `vendor.img` inside the stored inner ZIP without
        // unpacking ~1.6 GiB of unused Android system/product partitions.
        let sub = SubFile::new(outer_clone, start, len)?;
        let mut partitions = ZipArchive::new(BufReader::with_capacity(256 * 1024, sub))?;
        let mut vendor_entry = partitions.by_name("vendor.img")?;
        expand_vendor(&mut vendor_entry, &mut vendor)?;
    } else {
        let mut inner = tempfile::tempfile_in(work.path())?;
        {
            let mut inner_entry = factory.by_name(&inner_name)?;
            let mut writer = BufWriter::with_capacity(IO_BUF_LEN, &mut inner);
            copy_buffered(&mut inner_entry, &mut writer, &mut buf)?;
            writer.flush()?;
        }
        inner.rewind()?;
        let mut partitions = ZipArchive::new(BufReader::with_capacity(256 * 1024, inner))?;
        let mut vendor_entry = partitions.by_name("vendor.img")?;
        expand_vendor(&mut vendor_entry, &mut vendor)?;
    }
    on_progress("Reading vendor firmware blobs…", 12);
    let fs = ext4_view::Ext4::load(Box::new(vendor))?;
    let payload = work.path().join("firmware");
    let qcom = payload.join("qcom/sm7150/google/sunfish");
    let fingerprint = payload.join("qcom/sunfish");
    fs::create_dir_all(&qcom)?;
    fs::create_dir_all(&fingerprint)?;
    let wifi = payload.join("ath10k/WCN3990/hw1.0");
    fs::create_dir_all(&wifi)?;
    let board = fs.read("/firmware/bdwlan-sunfish.bin")?;
    fs::write(wifi.join("board-2.bin"), sunfish_wifi_board(&board)?)?;
    for (name, source) in [
        ("a615_zap.mbn", "a615_zap.elf"),
        ("wlanmdsp.mbn", "wlanmdsp.mbn"),
        ("adspr.jsn", "adspr.jsn"),
        ("adsps.jsn", "adsps.jsn"),
        ("adspua.jsn", "adspua.jsn"),
        ("cdspr.jsn", "cdspr.jsn"),
        ("modemuw.jsn", "modemuw.jsn"),
    ] {
        fs::write(
            qcom.join(name),
            fs.read(format!("/firmware/{source}").as_str())?,
        )?;
    }
    for extension in [
        "mdt", "b00", "b01", "b02", "b03", "b04", "b05", "b06", "b07",
    ] {
        let name = format!("fpctzappfingerprint.{extension}");
        fs::write(
            fingerprint.join(&name),
            fs.read(format!("/firmware/{name}").as_str())?,
        )?;
    }
    for name in ["adsp", "cdsp", "ipa_fws", "venus"] {
        let bytes = merge_segments(name, |part| {
            Ok(fs.read(format!("/firmware/{part}").as_str())?)
        })?;
        fs::write(qcom.join(format!("{name}.mbn")), bytes)?;
    }

    // The pinned FBPK v1 radio image has a single FAT16 modem partition at byte 140.
    on_progress("Extracting modem firmware blobs…", 14);
    let mut radio = tempfile::tempfile_in(work.path())?;
    {
        let mut radio_entry = factory.by_name(&format!("{FACTORY_PREFIX}/{RADIO}"))?;
        let mut writer = BufWriter::with_capacity(IO_BUF_LEN, &mut radio);
        copy_buffered(&mut radio_entry, &mut writer, &mut buf)?;
        writer.flush()?;
    }
    let mut header = [0; 140];
    radio.rewind()?;
    radio.read_exact(&mut header)?;
    if &header[..8] != b"FBPK\x01\0\0\0" || &header[88..94] != b"modem\0" {
        return Err("Unexpected Sunfish radio layout".into());
    }
    let length = usize::try_from(u32::from_le_bytes(header[124..128].try_into()?))?;
    if length != 0x046b1000 {
        return Err("Unexpected Sunfish modem partition size".into());
    }
    let mut partition = vec![0; length];
    radio.read_exact(&mut partition)?;
    let fat = fatfs::FileSystem::new(io::Cursor::new(partition), fatfs::FsOptions::new())?;
    let root = fat.root_dir();
    let mut modem = |name: &str| -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes = Vec::new();
        root.open_file(&format!("image/{name}"))?
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    fs::write(qcom.join("modem.mbn"), merge_segments("modem", &mut modem)?)?;
    fs::write(qcom.join("modemr.jsn"), modem("modemr.jsn")?)?;
    if output.exists() {
        return Err("Firmware output directory already exists".into());
    }
    fs::rename(payload, output)?;
    on_progress("Pixel 4a firmware blobs ready", 15);
    Ok(())
}

fn copy_buffered(
    reader: &mut impl Read,
    writer: &mut impl Write,
    buf: &mut [u8],
) -> io::Result<u64> {
    let mut total = 0u64;
    loop {
        let n = reader.read(buf)?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
        total += n as u64;
    }
    Ok(total)
}

fn copy_exact_buffered(
    reader: &mut impl Read,
    writer: &mut impl Write,
    mut remaining: u64,
    buf: &mut [u8],
) -> io::Result<u64> {
    let mut total = 0u64;
    while remaining > 0 {
        let want = (buf.len() as u64).min(remaining) as usize;
        let n = reader.read(&mut buf[..want])?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
        remaining -= n as u64;
        total += n as u64;
    }
    Ok(total)
}

fn sunfish_wifi_board(board: &[u8]) -> io::Result<Vec<u8>> {
    if board.len() != 26328 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unexpected Sunfish Wi-Fi calibration size",
        ));
    }
    // ath10k board API 2: one board record containing the name and data IEs.
    fn append_ie(output: &mut Vec<u8>, id: u32, value: &[u8]) {
        output.extend_from_slice(&id.to_le_bytes());
        output.extend_from_slice(&(value.len() as u32).to_le_bytes());
        output.extend_from_slice(value);
        output.resize(output.len().next_multiple_of(4), 0);
    }
    let mut entry = Vec::new();
    append_ie(
        &mut entry,
        0,
        b"bus=snoc,qmi-board-id=ff,qmi-chip-id=30224,variant=google_sunfish",
    );
    append_ie(&mut entry, 1, board);
    let mut image = b"QCA-ATH10K-BOARD\0".to_vec();
    image.resize(image.len().next_multiple_of(4), 0);
    append_ie(&mut image, 0, &entry);
    Ok(image)
}

fn expand_vendor(reader: &mut impl Read, output: &mut File) -> Result<(), Box<dyn Error>> {
    let mut reader = BufReader::with_capacity(IO_BUF_LEN, reader);
    let mut writer = BufWriter::with_capacity(IO_BUF_LEN, &mut *output);
    let mut copy_buf = vec![0u8; IO_BUF_LEN];
    let mut header = [0; 28];
    reader.read_exact(&mut header)?;
    if header[..4] != HEADER_MAGIC.to_le_bytes() {
        writer.write_all(&header)?;
        copy_buffered(&mut reader, &mut writer, &mut copy_buf)?;
        writer.flush()?;
        return Ok(());
    }
    let header = FileHeader::from_bytes(&header)?;
    let mut offset = 0;
    for _ in 0..header.chunks {
        let mut bytes = [0; 12];
        reader.read_exact(&mut bytes)?;
        let chunk = ChunkHeader::from_bytes(&bytes)?;
        let size = chunk.out_size(&header);
        offset += size;
        if offset > header.total_size() {
            return Err("Vendor sparse chunk exceeds the image size".into());
        }
        match chunk.chunk_type {
            ChunkType::Raw if chunk.data_size() == size => {
                if copy_exact_buffered(&mut reader, &mut writer, size, &mut copy_buf)? != size {
                    return Err("Truncated vendor sparse data".into());
                }
            }
            ChunkType::Fill if chunk.data_size() == 4 && size % 4 == 0 => {
                let mut fill = [0; 4];
                reader.read_exact(&mut fill)?;
                let mut buffer = [0; 65536];
                for block in buffer.chunks_exact_mut(4) {
                    block.copy_from_slice(&fill);
                }
                let mut remaining = size;
                while remaining > 0 {
                    let count = remaining.min(buffer.len() as u64) as usize;
                    writer.write_all(&buffer[..count])?;
                    remaining -= count as u64;
                }
            }
            ChunkType::DontCare if chunk.data_size() == 0 => {
                writer.flush()?;
                writer.get_mut().seek(SeekFrom::Start(offset))?;
            }
            ChunkType::Crc32 if size == 0 && chunk.data_size() == 4 => {
                reader.read_exact(&mut [0; 4])?;
            }
            _ => return Err("Invalid vendor sparse chunk".into()),
        }
    }
    if offset != header.total_size() {
        return Err("Vendor sparse image is incomplete".into());
    }
    writer.flush()?;
    drop(writer);
    output.set_len(offset)?;
    Ok(())
}

fn merge_segments(
    name: &str,
    mut read: impl FnMut(&str) -> Result<Vec<u8>, Box<dyn Error>>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let image = read(&format!("{name}.mdt"))?;
    if image.len() < 52 || &image[..6] != b"\x7fELF\x01\x01" {
        return Err(format!("{name}: expected little-endian ELF32 firmware").into());
    }
    let table = u32::from_le_bytes(image[28..32].try_into()?) as usize;
    let entry_size = u16::from_le_bytes(image[42..44].try_into()?) as usize;
    let count = u16::from_le_bytes(image[44..46].try_into()?) as usize;
    if entry_size != 32 || table + count * entry_size > image.len() {
        return Err(format!("{name}: invalid firmware program headers").into());
    }
    let headers = image;
    let mut image = Vec::new();
    for index in 0..count {
        let entry = table + index * entry_size;
        let offset = u32::from_le_bytes(headers[entry + 4..entry + 8].try_into()?) as usize;
        let size = u32::from_le_bytes(headers[entry + 16..entry + 20].try_into()?) as usize;
        if size == 0 {
            continue;
        }
        let end = offset
            .checked_add(size)
            .filter(|end| *end <= 128 * 1024 * 1024)
            .ok_or("Firmware segment exceeds the supported size")?;
        let segment = read(&format!("{name}.b{index:02}"))?;
        if segment.len() != size {
            return Err(format!("{name}: segment {index} has an unexpected size").into());
        }
        if end > image.len() {
            image.resize(end, 0);
        }
        image[offset..end].copy_from_slice(&segment);
    }
    Ok(image)
}

/// The kernel unpacks concatenated initramfs archives in order. The base
/// initrd stays byte-for-byte unchanged and the firmware is added locally.
pub fn append_to_initrd(payload: &Path, initrd: &Path) -> io::Result<()> {
    let mut initrd = fs::OpenOptions::new().append(true).open(initrd)?;
    let len = initrd.metadata()?.len();
    initrd.write_all(&[0; 3][..((4 - len % 4) % 4) as usize])?;
    let mut inode = 1;
    for dir in ["var", "var/lib"] {
        write_entry(&mut initrd, &mut inode, dir, 0o040755, &[])?;
    }
    write_tree(&mut initrd, &mut inode, payload, "var/lib/sunfish-firmware")?;
    write_entry(&mut initrd, &mut inode, "TRAILER!!!", 0, &[])?;
    initrd.sync_all()
}

/// Verifies the appended uncompressed `070701` newc cpio firmware overlay in `initrd`
/// starting right after `base_len` bytes, confirming clean alignment, exact framing up
/// to `TRAILER!!!`, and non-empty presence of all required Pixel 4a firmware blobs.
pub fn verify_initrd_overlay(initrd: &Path, base_len: u64) -> io::Result<usize> {
    let mut file = File::open(initrd)?;
    let total_len = file.metadata()?.len();
    let aligned_start = base_len.next_multiple_of(4);
    if aligned_start > total_len {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Initrd firmware overlay is missing or truncated",
        ));
    }
    let pad_len = (aligned_start - base_len) as usize;
    if pad_len > 0 {
        let mut pad = [0u8; 3];
        file.seek(SeekFrom::Start(base_len))?;
        file.read_exact(&mut pad[..pad_len])?;
        if pad[..pad_len].iter().any(|&b| b != 0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Non-zero alignment padding before initrd firmware overlay",
            ));
        }
    }
    file.seek(SeekFrom::Start(aligned_start))?;
    let mut offset = aligned_start;
    let mut found_files: BTreeMap<String, u64> = BTreeMap::new();
    let mut saw_trailer = false;

    while offset < total_len {
        if offset % 4 != 0 || total_len - offset < 110 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Truncated or misaligned cpio header in initrd firmware overlay",
            ));
        }
        let mut hdr = [0u8; 110];
        file.read_exact(&mut hdr)?;
        if &hdr[..6] != b"070701" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid cpio magic in initrd firmware overlay",
            ));
        }
        let parse_hex = |start: usize| -> io::Result<u64> {
            let s = std::str::from_utf8(&hdr[start..start + 8]).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "Invalid UTF-8 in cpio header")
            })?;
            u64::from_str_radix(s, 16).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "Invalid hex field in cpio header")
            })
        };
        let mode = parse_hex(14)?;
        let filesize = parse_hex(54)?;
        let namesize = parse_hex(94)?;
        if namesize == 0 || namesize > 4096 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid entry name length in initrd firmware overlay",
            ));
        }
        let mut name_buf = vec![0u8; namesize as usize];
        file.read_exact(&mut name_buf)?;
        if name_buf.pop() != Some(0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unterminated entry name in initrd firmware overlay",
            ));
        }
        let name = String::from_utf8(name_buf).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidData, "Non-UTF-8 path in initrd firmware overlay")
        })?;
        let data_start = (offset + 110 + namesize).next_multiple_of(4);
        let data_end = data_start
            .checked_add(filesize)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "cpio size overflow"))?;
        if data_end > total_len {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Truncated entry data in initrd firmware overlay",
            ));
        }
        let next_offset = data_end.next_multiple_of(4);
        if next_offset > total_len {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Truncated entry padding in initrd firmware overlay",
            ));
        }
        if name == "TRAILER!!!" {
            saw_trailer = true;
            offset = next_offset;
            break;
        }
        if (mode & 0o170000) == 0o100000
            && let Some(rel) = name.strip_prefix("var/lib/sunfish-firmware/")
        {
            found_files.insert(rel.to_owned(), filesize);
        }
        offset = next_offset;
        file.seek(SeekFrom::Start(offset))?;
    }

    if !saw_trailer || offset != total_len {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Initrd firmware overlay is missing TRAILER!!! or has trailing bytes",
        ));
    }
    for &rel in REQUIRED_BLOBS {
        match found_files.get(rel) {
            Some(&size) if size > 0 => {}
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Initrd firmware overlay is missing required blob {rel}"),
                ));
            }
        }
    }
    Ok(REQUIRED_BLOBS.len())
}

fn write_tree(output: &mut File, inode: &mut u32, dir: &Path, prefix: &str) -> io::Result<()> {
    write_entry(output, inode, prefix, 0o040755, &[])?;
    let mut entries = fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let file_name = entry.file_name();
        let name = file_name.to_str().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Firmware path is not UTF-8")
        })?;
        let path = format!("{prefix}/{name}");
        let ty = entry.file_type()?;
        if ty.is_dir() {
            write_tree(output, inode, &entry.path(), &path)?;
        } else if ty.is_file() {
            write_entry(output, inode, &path, 0o100644, &fs::read(entry.path())?)?;
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid firmware file type",
            ));
        }
    }
    Ok(())
}

fn write_entry(
    output: &mut File,
    inode: &mut u32,
    name: &str,
    mode: u32,
    data: &[u8],
) -> io::Result<()> {
    let fields = [
        *inode,
        mode,
        0,
        0,
        1,
        0,
        data.len() as u32,
        0,
        0,
        0,
        0,
        name.len() as u32 + 1,
        0,
    ];
    *inode += 1;
    output.write_all(b"070701")?;
    for field in fields {
        write!(output, "{field:08x}")?;
    }
    output.write_all(name.as_bytes())?;
    output.write_all(&[0; 4][..1 + (4 - (111 + name.len()) % 4) % 4])?;
    output.write_all(data)?;
    output.write_all(&[0; 3][..(4 - data.len() % 4) % 4])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initrd_overlay_keeps_base_and_starts_newc_on_an_aligned_boundary() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let initrd = temp.path().join("initrd");
        let payload = temp.path().join("firmware");
        fs::create_dir(&payload)?;
        fs::write(payload.join("sample.bin"), b"sample")?;
        fs::write(&initrd, b"old")?;
        append_to_initrd(&payload, &initrd)?;

        let bytes = fs::read(initrd)?;
        assert_eq!(&bytes[..4], b"old\0");
        let mut offset = 4;
        for (name, data) in [
            ("var", b"".as_slice()),
            ("var/lib", b"".as_slice()),
            ("var/lib/sunfish-firmware", b"".as_slice()),
            ("var/lib/sunfish-firmware/sample.bin", b"sample".as_slice()),
            ("TRAILER!!!", b"".as_slice()),
        ] {
            assert_eq!(offset % 4, 0);
            let header = &bytes[offset..offset + 110];
            assert_eq!(&header[..6], b"070701");
            let field = |start| {
                usize::from_str_radix(std::str::from_utf8(&header[start..start + 8]).unwrap(), 16)
                    .unwrap()
            };
            assert_eq!(field(54), data.len());
            assert_eq!(field(94), name.len() + 1);
            let start = offset + 110;
            assert_eq!(&bytes[start..start + name.len()], name.as_bytes());
            assert_eq!(bytes[start + name.len()], 0);
            let data_start = (start + name.len() + 1).next_multiple_of(4);
            assert_eq!(&bytes[data_start..data_start + data.len()], data);
            offset = (data_start + data.len()).next_multiple_of(4);
        }
        assert_eq!(offset, bytes.len());
        Ok(())
    }

    #[test]
    fn subfile_reads_stored_nested_zip_without_extracting_outer_entry() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let inner_path = temp.path().join("inner.zip");
        {
            let mut inner = zip::ZipWriter::new(File::create(&inner_path)?);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored);
            inner.start_file("unused-system.img", opts).unwrap();
            inner.write_all(&vec![0xAA; 16 * 1024])?;
            inner.start_file("vendor.img", opts).unwrap();
            inner.write_all(b"VENDOR-PAYLOAD")?;
            inner.finish().unwrap();
        }
        let inner_bytes = fs::read(&inner_path)?;
        let outer_path = temp.path().join("outer.zip");
        {
            let mut outer = zip::ZipWriter::new(File::create(&outer_path)?);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored);
            outer.start_file("prefix/image.zip", opts).unwrap();
            outer.write_all(&inner_bytes)?;
            outer.finish().unwrap();
        }
        let outer_file = File::open(&outer_path)?;
        let clone = outer_file.try_clone()?;
        let mut outer = ZipArchive::new(outer_file).unwrap();
        let (start, len) = {
            let entry = outer.by_name("prefix/image.zip").unwrap();
            assert_eq!(entry.compression(), CompressionMethod::Stored);
            (entry.data_start(), entry.size())
        };
        let sub = SubFile::new(clone, start, len)?;
        let mut inner = ZipArchive::new(sub).unwrap();
        let mut data = Vec::new();
        inner.by_name("vendor.img").unwrap().read_to_end(&mut data)?;
        assert_eq!(data, b"VENDOR-PAYLOAD");
        Ok(())
    }

    #[test]
    fn cached_firmware_manifest_validates_all_required_blobs_and_detects_tampering()
    -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join(CACHE_DIR_NAME);
        for &rel in REQUIRED_BLOBS {
            let p = dir.join(rel);
            fs::create_dir_all(p.parent().unwrap())?;
            fs::write(&p, rel.as_bytes())?;
        }
        assert!(!has_valid_cache(temp.path()));
        write_cache_manifest(temp.path(), &dir)?;
        assert!(has_valid_cache(temp.path()));
        // Tamper with one blob -> cache must be rejected.
        fs::write(dir.join(REQUIRED_BLOBS[0]), b"corrupted")?;
        assert!(!has_valid_cache(temp.path()));
        Ok(())
    }

    #[test]
    fn verify_initrd_overlay_checks_all_required_blobs_and_detects_missing_or_corrupt()
    -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let payload = temp.path().join("firmware");
        for &rel in REQUIRED_BLOBS {
            let p = payload.join(rel);
            fs::create_dir_all(p.parent().unwrap())?;
            fs::write(&p, format!("blob:{rel}"))?;
        }
        // Unaligned 5-byte base initrd (forces 3 NUL alignment bytes before cpio).
        let initrd = temp.path().join("initrd");
        fs::write(&initrd, b"base!")?;
        let base_len = fs::metadata(&initrd)?.len();
        append_to_initrd(&payload, &initrd)?;
        assert_eq!(verify_initrd_overlay(&initrd, base_len)?, REQUIRED_BLOBS.len());

        // Appending trailing garbage must fail verification.
        {
            let mut f = fs::OpenOptions::new().append(true).open(&initrd)?;
            f.write_all(b"junk")?;
        }
        assert!(verify_initrd_overlay(&initrd, base_len).is_err());

        // Missing a required blob must fail verification.
        fs::remove_file(payload.join(REQUIRED_BLOBS[0]))?;
        let incomplete = temp.path().join("initrd-incomplete");
        fs::write(&incomplete, b"base!")?;
        append_to_initrd(&payload, &incomplete)?;
        assert!(verify_initrd_overlay(&incomplete, base_len).is_err());
        Ok(())
    }
}
