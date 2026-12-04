use android_sparse_image::{ChunkHeader, ChunkType, FILE_HEADER_BYTES_LEN, FileHeader};
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::num::NonZeroU32;
use std::path::Path;

pub(crate) const USERDATA: u64 = 0x1b65ffb000;
const BLOCK: usize = 4096;
const BLOCK_SIZE: NonZeroU32 = NonZeroU32::new(BLOCK as u32).unwrap();
const ESP_START: u64 = 2048 * BLOCK as u64;
const ROOT_START: u64 = 124928 * BLOCK as u64;
const ROOT_END: u64 = ROOT_START + 28604406 * BLOCK as u64;
const GPT_TAIL: u64 = USERDATA - 33 * BLOCK as u64;
const MAX_RAW: usize = 4096 * BLOCK;

/// Build all the Sunfish disk structures from a populated root and boot inputs.
pub fn assemble_boot(boot: &Path, root: &Path, output: &Path) -> io::Result<()> {
    let staging = match output.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(parent) => tempfile::tempdir_in(parent)?,
        None => tempfile::tempdir()?,
    };
    let gpt = staging.path().join("gpt.raw");
    let esp = staging.path().join("esp.img");
    write_gpt(&gpt)?;
    write_esp(boot, &esp)?;
    assemble(&gpt, &esp, root, output)
}

struct SparseWriter<W> {
    output: W,
    blocks: u32,
    chunks: u32,
}

impl<W: Write> SparseWriter<W> {
    fn chunk(&mut self, header: ChunkHeader, data: &[u8]) -> io::Result<()> {
        self.output.write_all(&header.to_bytes())?;
        self.output.write_all(data)?;
        self.blocks += header.chunk_size;
        self.chunks += 1;
        Ok(())
    }

    fn fill_zero(&mut self, blocks: u32) -> io::Result<()> {
        if blocks > 0 {
            self.chunk(
                ChunkHeader {
                    chunk_type: ChunkType::Fill,
                    chunk_size: blocks,
                    total_size: 16,
                },
                &[0; 4],
            )?;
        }
        Ok(())
    }

    fn raw(&mut self, data: &[u8]) -> io::Result<()> {
        if !data.is_empty() {
            let blocks = (data.len() / BLOCK) as u32;
            let header = ChunkHeader::new_raw(blocks, BLOCK_SIZE).map_err(io::Error::other)?;
            self.chunk(header, data)?;
        }
        Ok(())
    }

    fn skip(&mut self, bytes: u64) -> io::Result<()> {
        if bytes > 0 {
            self.chunk(
                ChunkHeader::new_dontcare((bytes / BLOCK as u64) as u32),
                &[],
            )?;
        }
        Ok(())
    }

    fn region(&mut self, mut input: impl Read, mut remaining: u64) -> io::Result<()> {
        let mut raw = Vec::with_capacity(MAX_RAW);
        let mut buffer = vec![0; 1024 * BLOCK];
        let mut zeros = 0;
        while remaining != 0 {
            let bytes = remaining.min(buffer.len() as u64) as usize;
            input.read_exact(&mut buffer[..bytes])?;
            remaining -= bytes as u64;
            let padded = bytes.next_multiple_of(BLOCK);
            buffer[bytes..padded].fill(0);
            for block in buffer[..padded].chunks_exact(BLOCK) {
                if block == [0; BLOCK] {
                    self.raw(&raw)?;
                    raw.clear();
                    zeros += 1;
                } else {
                    self.fill_zero(zeros)?;
                    zeros = 0;
                    raw.extend_from_slice(block);
                    if raw.len() == MAX_RAW {
                        self.raw(&raw)?;
                        raw.clear();
                    }
                }
            }
        }
        self.raw(&raw)?;
        self.fill_zero(zeros)
    }
}

/// Assemble into a new file from a verified partition table, EFI image, and root filesystem.
pub fn assemble(gpt: &Path, esp: &Path, root: &Path, output: &Path) -> io::Result<()> {
    let mut gpt = File::open(gpt)?;
    let esp = File::open(esp)?;
    let root = File::open(root)?;
    let esp_size = esp.metadata()?.len();
    let root_size = root.metadata()?.len();
    if gpt.metadata()?.len() != USERDATA
        || esp_size == 0
        || esp_size % BLOCK as u64 != 0
        || esp_size > ROOT_START - ESP_START
        || root_size == 0
        || root_size > ROOT_END - ROOT_START
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid Sunfish image input sizes",
        ));
    }
    let destination = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(destination)?;
    {
        let mut writer = SparseWriter {
            output: BufWriter::new(temp.as_file_mut()),
            blocks: 0,
            chunks: 0,
        };
        writer.output.write_all(&[0; FILE_HEADER_BYTES_LEN])?;
        writer.region(&mut gpt, ESP_START)?;
        writer.region(BufReader::new(esp), esp_size)?;
        writer.skip(ROOT_START - ESP_START - esp_size)?;
        writer.region(BufReader::new(root), root_size)?;
        writer.skip(GPT_TAIL - ROOT_START - root_size.next_multiple_of(BLOCK as u64))?;
        gpt.seek(SeekFrom::Start(GPT_TAIL))?;
        writer.region(gpt, USERDATA - GPT_TAIL)?;
        let header = FileHeader {
            block_size: BLOCK_SIZE,
            blocks: writer.blocks,
            chunks: writer.chunks,
            checksum: 0,
        };
        if header.total_size() != USERDATA {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Incomplete Sunfish image",
            ));
        }
        writer.output.seek(SeekFrom::Start(0))?;
        writer.output.write_all(&header.to_bytes())?;
        writer.output.flush()?;
    }
    temp.persist_noclobber(output)?;
    Ok(())
}

const GPT_ENTRIES: usize = 128;
const GPT_ENTRY_BYTES: usize = 128;
const GPT_ARRAY_BLOCKS: u64 = (GPT_ENTRIES * GPT_ENTRY_BYTES / BLOCK) as u64;
const DISK_ID: u128 = 0x424a13de_0a3e_46d4_bd24_d0e7cd96b4de;

fn gpt_guid(guid: u128) -> [u8; 16] {
    let mut bytes = guid.to_be_bytes();
    bytes[..4].reverse();
    bytes[4..6].reverse();
    bytes[6..8].reverse();
    bytes
}

fn gpt_partition(entry: &mut [u8], kind: u128, id: u128, start: u64, end: u64) {
    entry[..16].copy_from_slice(&gpt_guid(kind));
    entry[16..32].copy_from_slice(&gpt_guid(id));
    entry[32..40].copy_from_slice(&start.to_le_bytes());
    entry[40..48].copy_from_slice(&(end - 1).to_le_bytes());
    for (field, ch) in entry[56..]
        .chunks_exact_mut(2)
        .zip("primary".encode_utf16())
    {
        field.copy_from_slice(&ch.to_le_bytes());
    }
}

fn gpt_header(current: u64, other: u64, table: u64, table_crc: u32) -> [u8; BLOCK] {
    let mut header = [0; BLOCK];
    header[..8].copy_from_slice(b"EFI PART");
    header[8..12].copy_from_slice(&0x10000u32.to_le_bytes());
    header[12..16].copy_from_slice(&92u32.to_le_bytes());
    let last_usable = (USERDATA / BLOCK as u64) - GPT_ARRAY_BLOCKS - 2;
    for (field, value) in
        header[24..56]
            .chunks_exact_mut(8)
            .zip([current, other, 2 + GPT_ARRAY_BLOCKS, last_usable])
    {
        field.copy_from_slice(&value.to_le_bytes());
    }
    header[56..72].copy_from_slice(&gpt_guid(DISK_ID));
    header[72..80].copy_from_slice(&table.to_le_bytes());
    header[80..84].copy_from_slice(&(GPT_ENTRIES as u32).to_le_bytes());
    header[84..88].copy_from_slice(&(GPT_ENTRY_BYTES as u32).to_le_bytes());
    header[88..92].copy_from_slice(&table_crc.to_le_bytes());
    let crc = crc32fast::hash(&header[..92]);
    header[16..20].copy_from_slice(&crc.to_le_bytes());
    header
}

/// Generate the nested Sunfish GPT without needing a phone backup or a system utility.
pub fn write_gpt(path: &Path) -> io::Result<()> {
    let mut gpt = File::options().write(true).create_new(true).open(path)?;
    let final_lba = (USERDATA / BLOCK as u64) - 1;
    let mut mbr = [0; BLOCK];
    mbr[446..458].copy_from_slice(&[0, 0, 2, 0, 0xee, 0xff, 0xff, 0xff, 1, 0, 0, 0]);
    mbr[458..462].copy_from_slice(&(final_lba as u32).to_le_bytes());
    mbr[510..512].copy_from_slice(&[0x55, 0xaa]);
    let mut entries = [0; GPT_ENTRIES * GPT_ENTRY_BYTES];
    gpt_partition(
        &mut entries[..GPT_ENTRY_BYTES],
        0xc12a7328_f81f_11d2_ba4b_00a0c93ec93b,
        0x640cce96_0735_4372_913c_d41d11ba0471,
        ESP_START / BLOCK as u64,
        ROOT_START / BLOCK as u64,
    );
    gpt_partition(
        &mut entries[GPT_ENTRY_BYTES..2 * GPT_ENTRY_BYTES],
        0xb921b045_1df0_41c3_af44_4c6f280d3fae,
        0xd7a76c0e_1d6b_47c0_9ab5_33b1c20304d5,
        ROOT_START / BLOCK as u64,
        ROOT_END / BLOCK as u64,
    );
    let table_crc = crc32fast::hash(&entries);
    gpt.write_all(&mbr)?;
    gpt.write_all(&gpt_header(1, final_lba, 2, table_crc))?;
    gpt.write_all(&entries)?;
    let backup_table = final_lba - GPT_ARRAY_BLOCKS;
    gpt.seek(SeekFrom::Start(backup_table * BLOCK as u64))?;
    gpt.write_all(&entries)?;
    gpt.write_all(&gpt_header(final_lba, 1, backup_table, table_crc))?;
    Ok(())
}

/// Format and populate the EFI system partition with verified Sunfish boot assets.
pub fn write_esp(boot: &Path, path: &Path) -> io::Result<()> {
    let path_parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(path_parent)?;
    let image = temp.as_file_mut();
    image.set_len(ROOT_START - ESP_START)?;
    fatfs::format_volume(
        &mut fatfs::StdIoWrapper::from(&mut *image),
        fatfs::FormatVolumeOptions::new()
            .fat_type(fatfs::FatType::Fat32)
            .bytes_per_sector(BLOCK as u16)
            .bytes_per_cluster(BLOCK as u32)
            .volume_id(0x9636fe8b)
            .volume_label(*b"PMOS_BOOT  "),
    )?;
    image.seek(SeekFrom::Start(0))?;
    let fs = fatfs::FileSystem::new(image, fatfs::FsOptions::new())?;
    {
        let root = fs.root_dir();
        root.create_dir("EFI")?.create_dir("BOOT")?;
        root.create_dir("loader")?.create_dir("entries")?;
        root.create_dir("spectreos")?;
        root.create_file("loader/loader.conf")?
            .write_all(b"default spectreos.conf\ntimeout 2\n")?;
        for (source, destination) in [
            ("BOOTAA64.EFI", "EFI/BOOT/BOOTAA64.EFI"),
            ("spectreos.conf", "loader/entries/spectreos.conf"),
            ("vmlinuz", "spectreos/vmlinuz"),
            ("initrd", "spectreos/initrd"),
            (
                "sm7150-google-sunfish.dtb",
                "spectreos/sm7150-google-sunfish.dtb",
            ),
        ] {
            let mut input = File::open(boot.join(source))?;
            if input.metadata()?.len() == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Empty boot input {source}"),
                ));
            }
            io::copy(&mut input, &mut root.create_file(destination)?)?;
        }
    }
    fs.stats()?;
    fs.unmount()?;
    temp.persist_noclobber(path)?;
    Ok(())
}
