use android_sparse_image::{
    CHUNK_HEADER_BYTES_LEN, ChunkHeader, FILE_HEADER_BYTES_LEN, FileHeader, split::split_image,
};
use fastboot_protocol::nusb::{NusbFastBoot, devices};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, BufReader, Read, Seek, SeekFrom, Write},
    sync::mpsc,
    time::Duration,
};
use tempfile::{NamedTempFile, TempDir};

type Error = Box<dyn std::error::Error>;
const REPO: &str = "spectre-oss/spectreos";
use crate::sunfish_image::USERDATA;
const IMAGE_LIMIT: u64 = 16 * 1024 * 1024 * 1024;
const PART_LIMIT: u64 = 1536 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Release {
    pub tag_name: String,
    draft: bool,
    pub(crate) prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Clone, Debug, Deserialize)]
struct Asset {
    name: String,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    schema: u32,
    product: String,
    version: String,
    commit: String,
    tag: String,
    partition: String,
    partition_size: u64,
    image_size: u64,
    image_sha256: String,
    parts: Vec<Part>,
}

#[derive(Debug, Deserialize)]
struct Part {
    name: String,
    size: u64,
    sha256: String,
}

#[derive(Clone, Debug)]
pub(crate) struct Progress {
    pub(crate) percent: u32,
    pub(crate) status: String,
}

impl Progress {
    pub(crate) fn new(percent: u32, status: impl Into<String>) -> Self {
        Self {
            percent,
            status: status.into(),
        }
    }
}

pub(crate) struct Image {
    file: File,
}

impl Image {
    pub(crate) fn for_transfer(&self) -> io::Result<Self> {
        Ok(Self {
            file: self.file.try_clone()?,
        })
    }
}

#[cfg(feature = "bundled-nix")]
#[derive(Deserialize)]
struct CachedManifest {
    product: String,
    tag: String,
    plan: crate::cached_image::CachePlan,
    boot: Vec<Part>,
    image_size: u64,
    image_sha256: String,
    working_space: u64,
}

#[cfg(feature = "bundled-nix")]
fn verify_manifest_signature(public: &str, bytes: &[u8], signature: &[u8]) -> Result<(), Error> {
    checked(
        hex_digest(public),
        "Malformed Sunfish release signing public key",
    )?;
    let mut key = [0; 32];
    for (index, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&public[index * 2..index * 2 + 2], 16)?;
    }
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
        .verify(bytes, signature)
        .map_err(|_| "Sunfish release signature verification failed".into())
}

fn checked(condition: bool, message: &str) -> Result<(), Error> {
    if condition {
        Ok(())
    } else {
        Err(message.to_owned().into())
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_body(Some(Duration::from_secs(1800)))
        .https_only(true)
        .build()
        .into()
}

pub(crate) fn list(include_prereleases: bool) -> Result<Vec<Release>, Error> {
    let agent = agent();
    let response = agent
        .get(&format!(
            "https://api.github.com/repos/{REPO}/releases?per_page=100"
        ))
        .header("User-Agent", "spectreos-installer")
        .header("Accept", "application/vnd.github+json")
        .call()?;
    let releases: Vec<Release> =
        serde_json::from_reader(response.into_body().into_reader().take(16 * 1024 * 1024))?;
    Ok(releases
        .into_iter()
        .filter(|r| {
            !r.draft
                && (include_prereleases || !r.prerelease)
                && r.tag_name.starts_with("sunfish-v")
                && r.tag_name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
                && r.assets.iter().any(|asset| asset.name == "sunfish.json")
        })
        .take(4)
        .collect())
}

fn asset(agent: &ureq::Agent, tag: &str, name: &str) -> Result<impl Read + use<>, Error> {
    let url = format!("https://github.com/{REPO}/releases/download/{tag}/{name}");
    let mut last_err = None;
    for attempt in 1..=3u32 {
        match agent
            .get(&url)
            .header("User-Agent", "spectreos-installer")
            .call()
        {
            Ok(resp) => return Ok(resp.into_body().into_reader()),
            Err(err) if attempt < 3 => {
                last_err = Some(err);
                std::thread::sleep(Duration::from_secs(u64::from(attempt)));
            }
            Err(err) => return Err(err.into()),
        }
    }
    Err(last_err.unwrap().into())
}

fn hex_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn copy_checked(
    mut input: impl Read,
    mut output: impl Write,
    size: u64,
    sha256: &str,
    mut progress: impl FnMut(u64),
) -> Result<(), Error> {
    let mut buffer = vec![0; 1024 * 1024];
    let mut actual = 0;
    let mut digest = Sha256::new();
    loop {
        let len = input.read(&mut buffer)?;
        if len == 0 {
            break;
        }
        actual += len as u64;
        checked(actual <= size, "Release download exceeds the declared size")?;
        digest.update(&buffer[..len]);
        output.write_all(&buffer[..len])?;
        progress(actual);
    }
    checked(actual == size, "Release download size does not match")?;
    checked(
        format!("{:x}", digest.finalize()) == sha256,
        "Release digest does not match",
    )?;
    Ok(())
}

pub(crate) fn download(
    release: Release,
    progress: mpsc::Sender<Progress>,
    factory_zip: Option<std::path::PathBuf>,
) -> Result<Image, Error> {
    let _ = progress.send(Progress::new(0, "Reading SpectreOS release manifest…"));
    let agent = agent();
    let tag = &release.tag_name;
    let mut bytes = Vec::new();
    asset(&agent, tag, "sunfish.json")?
        .take(65537)
        .read_to_end(&mut bytes)?;
    checked(bytes.len() <= 65536, "Release manifest is too large")?;
    let metadata: serde_json::Value = serde_json::from_slice(&bytes)?;
    #[cfg(not(feature = "bundled-nix"))]
    let _ = factory_zip;
    let local_firmware = metadata["schema"].as_u64() == Some(3);
    if metadata["schema"].as_u64() == Some(2) || local_firmware {
        #[cfg(feature = "bundled-nix")]
        return download_cached(
            &agent,
            &release,
            &bytes,
            progress,
            local_firmware,
            factory_zip,
        );
        #[cfg(not(feature = "bundled-nix"))]
        return Err("This Sunfish release needs an installer with bundled Nix".into());
    }
    let manifest: Manifest = serde_json::from_value(metadata)?;
    checked(
        manifest.commit.len() == 40 && manifest.commit.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid source revision",
    )?;
    checked(
        manifest.schema == 1
            && manifest.product == "sunfish"
            && manifest.tag == *tag
            && *tag == format!("sunfish-v{}-{}", manifest.version, &manifest.commit[..12])
            && manifest.partition == "userdata"
            && manifest.partition_size == USERDATA
            && (1..=IMAGE_LIMIT).contains(&manifest.image_size)
            && hex_digest(&manifest.image_sha256)
            && (1..=16).contains(&manifest.parts.len()),
        "Release manifest is incompatible with Pixel 4a",
    )?;
    for (i, part) in manifest.parts.iter().enumerate() {
        checked(
            part.name == format!("sunfish-userdata.zst.{:03}", i + 1)
                && (1..=PART_LIMIT).contains(&part.size)
                && hex_digest(&part.sha256)
                && release.assets.iter().any(|a| a.name == part.name),
            "Release manifest references an invalid download part",
        )?;
    }
    let files = TempDir::new()?;
    let total: u64 = manifest.parts.iter().map(|part| part.size).sum();
    let mut received = 0;
    let mut paths = Vec::new();
    for (idx, part) in manifest.parts.iter().enumerate() {
        let path = files.path().join(&part.name);
        let label = format!(
            "Downloading SpectreOS image part {}/{}…",
            idx + 1,
            manifest.parts.len()
        );
        copy_checked(
            asset(&agent, tag, &part.name)?,
            File::create(&path)?,
            part.size,
            &part.sha256,
            |size| {
                let _ = progress.send(Progress::new(
                    ((received + size) * 85 / total) as u32,
                    label.clone(),
                ));
            },
        )?;
        received += part.size;
        paths.push(path);
    }
    // Chain the compressed parts without copying them into another large file.
    let mut readers = paths
        .iter()
        .map(File::open)
        .collect::<io::Result<Vec<_>>>()?
        .into_iter();
    let current = readers.next();
    let input = Concat {
        current,
        rest: readers,
    };
    let mut file = NamedTempFile::new()?;
    copy_checked(
        zstd::stream::read::Decoder::new(input)?,
        file.as_file_mut(),
        manifest.image_size,
        &manifest.image_sha256,
        |n| {
            let _ = progress.send(Progress::new(
                85 + (15 * n / manifest.image_size) as u32,
                "Decompressing and verifying SpectreOS image…",
            ));
        },
    )?;
    inspect(file.as_file_mut())?;
    Ok(Image {
        file: file.into_file(),
    })
}

#[cfg(feature = "bundled-nix")]
fn download_cached(
    agent: &ureq::Agent,
    release: &Release,
    bytes: &[u8],
    progress: mpsc::Sender<Progress>,
    local_firmware: bool,
    factory_zip: Option<std::path::PathBuf>,
) -> Result<Image, Error> {
    use std::path::PathBuf;
    let tag = &release.tag_name;
    let public = option_env!("SPECTRE_SUNFISH_RELEASE_PUBLIC_KEY")
        .ok_or("This installer is missing the Sunfish release signing public key")?;
    let mut signature = Vec::new();
    asset(agent, tag, "sunfish.json.sig")?
        .take(65)
        .read_to_end(&mut signature)?;
    verify_manifest_signature(public, bytes, &signature)?;
    let manifest: CachedManifest = serde_json::from_slice(bytes)?;
    let boot_files = [
        "BOOTAA64.EFI",
        "spectreos.conf",
        "vmlinuz",
        "initrd",
        "sm7150-google-sunfish.dtb",
    ];
    checked(
        manifest.product == "sunfish"
            && manifest.tag == *tag
            && manifest.plan.cache == "https://cache.spectre.foo"
            && manifest.plan.local_firmware == local_firmware
            && manifest.boot.len() == boot_files.len()
            && manifest.plan.boot_sha256.len() == boot_files.len()
            && manifest
                .boot
                .iter()
                .all(|asset| manifest.plan.boot_sha256.get(&asset.name) == Some(&asset.sha256))
            && (1..=IMAGE_LIMIT).contains(&manifest.image_size)
            && (manifest.image_size..=128 * 1024 * 1024 * 1024).contains(&manifest.working_space)
            && hex_digest(&manifest.image_sha256),
        "Cached release manifest is incompatible with Pixel 4a",
    )?;
    let nix_key = option_env!("SPECTRE_SUNFISH_NIX_CACHE_KEY")
        .ok_or("This installer is missing the Sunfish Nix cache public key")?;
    let cache_dir = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|p| p.join(".cache"))
        })
        .ok_or("No user cache directory for the Sunfish Nix store")?
        .join("spectreos-installer/sunfish");
    let store = cache_dir.join("store");
    std::fs::create_dir_all(&cache_dir)?;

    // Check/extract firmware blobs BEFORE checking/downloading packages so users without the
    // factory ZIP are prompted right away, while verified cached blobs are reused instantly.
    let firmware_dir = if local_firmware {
        Some(crate::sunfish_firmware::ensure_cached(
            &cache_dir,
            factory_zip.as_deref(),
            |status, pct| {
                let _ = progress.send(Progress::new(pct, status));
            },
        )?)
    } else {
        None
    };

    let filesystem = rustix::fs::statvfs(&cache_dir)?;
    let available = filesystem.f_bavail.saturating_mul(filesystem.f_frsize);
    if available < manifest.working_space {
        return Err(format!(
            "This release needs {:.1} GiB free in the installer cache ({:.1} GiB available)",
            manifest.working_space as f64 / (1 << 30) as f64,
            available as f64 / (1 << 30) as f64
        )
        .into());
    }
    let work = TempDir::new_in(&cache_dir)?;
    for (index, name) in boot_files.into_iter().enumerate() {
        let part = manifest
            .boot
            .iter()
            .find(|part| part.name == name)
            .ok_or("Sunfish release is missing a boot asset")?;
        checked(
            (1..=PART_LIMIT).contains(&part.size) && hex_digest(&part.sha256),
            "Invalid Sunfish boot asset metadata",
        )?;
        let _ = progress.send(Progress::new(
            15 + (index as u32 * 2),
            format!("Downloading SpectreOS boot files ({}/5)…", index + 1),
        ));
        copy_checked(
            asset(agent, tag, name)?,
            File::create(work.path().join(name))?,
            part.size,
            &part.sha256,
            |_| {},
        )?;
        let _ = progress.send(Progress::new(
            15 + ((index as u32 + 1) * 2),
            format!("Downloading SpectreOS boot files ({}/5)…", index + 1),
        ));
    }
    let root = crate::cached_image::restore_and_build_with_progress(
        &manifest.plan,
        store.to_str().ok_or("Invalid Sunfish store path")?,
        nix_key,
        None,
        &mut |pct, status| {
            let _ = progress.send(Progress::new(pct, status));
        },
    )?;
    let _ = progress.send(Progress::new(80, "Assembling SpectreOS system image…"));
    let assembled = work.path().join("userdata.sparse");
    crate::sunfish_image::assemble_boot(work.path(), &root.join("rootfs.img"), &assembled)?;
    let mut file = File::open(&assembled)?;
    let verify_end = if firmware_dir.is_some() { 95 } else { 100 };
    let verify_span = verify_end - 80;
    copy_checked(
        &mut file,
        io::sink(),
        manifest.image_size,
        &manifest.image_sha256,
        |n| {
            let _ = progress.send(Progress::new(
                80 + (verify_span * n / manifest.image_size) as u32,
                "Verifying SpectreOS image digest…",
            ));
        },
    )?;
    if let Some(firmware) = firmware_dir.as_ref() {
        let _ = progress.send(Progress::new(96, "Applying Pixel 4a firmware blobs…"));
        drop(file);
        std::fs::remove_file(&assembled)?;
        crate::sunfish_firmware::append_to_initrd(firmware, &work.path().join("initrd"))?;
        crate::sunfish_image::assemble_boot(work.path(), &root.join("rootfs.img"), &assembled)?;
        file = File::open(&assembled)?;
    }
    let _ = progress.send(Progress::new(100, "SpectreOS image ready"));
    inspect(&mut file)?;
    Ok(Image { file })
}

struct Concat {
    current: Option<File>,
    rest: std::vec::IntoIter<File>,
}

impl Read for Concat {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        while let Some(file) = self.current.as_mut() {
            let bytes = file.read(buffer)?;
            if bytes != 0 {
                return Ok(bytes);
            }
            self.current = self.rest.next();
        }
        Ok(0)
    }
}

pub(crate) fn check_sparse_image(path: &std::path::Path) -> Result<(), Error> {
    inspect(&mut File::open(path)?)?;
    Ok(())
}

fn inspect(file: &mut File) -> Result<(FileHeader, Vec<ChunkHeader>), Error> {
    use android_sparse_image::ChunkType;
    let length = file.metadata()?.len();
    file.seek(SeekFrom::Start(0))?;
    let mut input = BufReader::new(file);
    let mut bytes = [0; FILE_HEADER_BYTES_LEN];
    input.read_exact(&mut bytes)?;
    let header = FileHeader::from_bytes(&bytes)?;
    checked(
        header.block_size.get() == 4096
            && header.total_size() == USERDATA
            && header.chunks <= 1_000_000,
        "Invalid sparse image geometry",
    )?;
    let mut chunks = Vec::new();
    let mut blocks = 0u64;
    for _ in 0..header.chunks {
        let mut bytes = [0; CHUNK_HEADER_BYTES_LEN];
        input.read_exact(&mut bytes)?;
        let chunk = ChunkHeader::from_bytes(&bytes)?;
        let payload = match chunk.chunk_type {
            ChunkType::Raw => u64::from(chunk.chunk_size) * 4096,
            ChunkType::Fill => 4,
            ChunkType::DontCare => 0,
            _ => return Err("Unexpected sparse chunk type".into()),
        };
        checked(
            chunk.chunk_size > 0
                && u64::from(chunk.total_size) == payload + CHUNK_HEADER_BYTES_LEN as u64,
            "Malformed sparse image chunk",
        )?;
        let end = input.seek(SeekFrom::Current(payload as i64))?;
        checked(end <= length, "Truncated sparse image")?;
        blocks += u64::from(chunk.chunk_size);
        checked(
            blocks <= u64::from(header.blocks),
            "Sparse image exceeds userdata",
        )?;
        chunks.push(chunk);
    }
    checked(
        blocks == u64::from(header.blocks) && input.stream_position()? == length,
        "Incomplete sparse image",
    )?;
    Ok((header, chunks))
}

pub(crate) fn flash(mut image: Image, progress: mpsc::Sender<u32>) -> Result<(), Error> {
    let file = &mut image.file;
    let (header, chunks) = inspect(file)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()?;
    runtime.block_on(async {
        let mut phone = tokio::time::timeout(Duration::from_secs(12), verified_phone()).await??;
        let limit = parse_hex(
            &tokio::time::timeout(Duration::from_secs(4), phone.get_var("max-download-size"))
                .await??,
        )?;
        checked(limit >= 1024 * 1024, "Fastboot download limit is too small")?;
        let splits = split_image(&header, &chunks, limit.min(64 * 1024 * 1024))?;
        let mut buffer = vec![0; 1024 * 1024];
        for (i, part) in splits.iter().enumerate() {
            tokio::time::timeout(Duration::from_secs(180), async {
                let mut transfer = phone.download(part.sparse_size() as u32).await?;
                transfer.extend_from_slice(&part.header.to_bytes()).await?;
                for chunk in &part.chunks {
                    transfer.extend_from_slice(&chunk.header.to_bytes()).await?;
                    if chunk.size == 0 {
                        continue;
                    }
                    file.seek(SeekFrom::Start(chunk.offset))?;
                    let mut remaining = chunk.size;
                    while remaining > 0 {
                        let len = remaining.min(buffer.len() as u64) as usize;
                        file.read_exact(&mut buffer[..len])?;
                        transfer.extend_from_slice(&buffer[..len]).await?;
                        remaining -= len as u64;
                    }
                }
                transfer.finish().await?;
                phone.flash("userdata").await?;
                Ok::<_, Error>(())
            })
            .await??;
            let _ = progress.send(((i + 1) * 100 / splits.len()) as u32);
        }
        Ok(())
    })
}

fn parse_hex(value: &str) -> Result<u64, Error> {
    Ok(u64::from_str_radix(
        value
            .trim()
            .trim_start_matches("0x")
            .trim_start_matches("0X"),
        16,
    )?)
}

async fn verified_phone() -> Result<NusbFastBoot, Error> {
    let mut listed = devices().await?;
    let info = listed
        .next()
        .ok_or("Reconnect the Pixel 4a in bootloader Fastboot")?;
    checked(listed.next().is_none(), "Disconnect other Fastboot phones")?;
    let mut phone = NusbFastBoot::from_info(&info).await?;
    checked(
        phone.get_var("product").await?.trim() == "sunfish",
        "Connected device is not a Pixel 4a",
    )?;
    checked(
        phone.get_var("is-userspace").await?.trim() == "no",
        "Bootloader Fastboot is required",
    )?;
    checked(
        phone.get_var("unlocked").await?.trim() == "yes",
        "The bootloader is locked",
    )?;
    checked(
        parse_hex(&phone.get_var("partition-size:userdata").await?)? == USERDATA,
        "Unexpected Pixel 4a userdata geometry",
    )?;
    Ok(phone)
}

#[cfg(all(test, feature = "bundled-nix"))]
mod tests {
    use super::{inspect, split_image, verify_manifest_signature};
    use android_sparse_image::{ChunkHeader, ChunkType, FileHeader};
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::num::NonZeroU32;

    #[test]
    fn fastboot_transfer_splits_preserve_payload_and_device_offsets() {
        use super::USERDATA;
        let block = NonZeroU32::new(4096).unwrap();
        let blocks = (USERDATA / u64::from(block.get())) as u32;
        let header = FileHeader {
            block_size: block,
            blocks,
            chunks: 4,
            checksum: 0,
        };
        let mut file = tempfile::tempfile().unwrap();
        let raw: Vec<u8> = (0..4096 * 600).map(|i| (i / 4096) as u8).collect();
        file.write_all(&header.to_bytes()).unwrap();
        for (chunk, data) in [
            (ChunkHeader::new_dontcare(2048), &[][..]),
            (ChunkHeader::new_raw(600, block).unwrap(), &raw),
            (ChunkHeader::new_fill(3), &[7, 23, 41, 58]),
            (ChunkHeader::new_dontcare(blocks - 2651), &[][..]),
        ] {
            file.write_all(&chunk.to_bytes()).unwrap();
            file.write_all(data).unwrap();
        }
        let (header, chunks) = inspect(&mut file).unwrap();
        let limit = 1024 * 1024;
        let splits = split_image(&header, &chunks, limit).unwrap();
        assert!(splits.len() >= 3);
        let mut next_raw = 2048;
        let mut fills = 0;
        for part in splits {
            assert!(part.sparse_size() <= limit);
            let mut offset = 0;
            for chunk in part.chunks {
                match chunk.header.chunk_type {
                    ChunkType::Raw => {
                        assert_eq!(offset, next_raw);
                        file.seek(SeekFrom::Start(chunk.offset)).unwrap();
                        let start = (offset as usize - 2048) * 4096;
                        let mut data = vec![0; chunk.size as usize];
                        file.read_exact(&mut data).unwrap();
                        assert_eq!(data, raw[start..start + data.len()]);
                        next_raw += chunk.header.chunk_size;
                    }
                    ChunkType::Fill => {
                        assert_eq!(offset, 2648);
                        file.seek(SeekFrom::Start(chunk.offset)).unwrap();
                        let mut data = [0; 4];
                        file.read_exact(&mut data).unwrap();
                        assert_eq!(data, [7, 23, 41, 58]);
                        fills += 1;
                    }
                    ChunkType::DontCare => {}
                    ChunkType::Crc32 => panic!("unexpected CRC chunk"),
                }
                offset += chunk.header.chunk_size;
            }
            assert_eq!(offset, part.header.blocks);
        }
        assert_eq!(next_raw, 2648);
        assert_eq!(fills, 1);
    }

    #[test]
    fn cached_release_manifest_requires_signature_over_exact_bytes() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let public: String = key
            .public_key()
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let manifest = br#"{"schema":2,"product":"sunfish"}"#;
        let signature = key.sign(manifest);
        assert!(verify_manifest_signature(&public, manifest, signature.as_ref()).is_ok());
        assert!(verify_manifest_signature(&public, b"{}", signature.as_ref()).is_err());
        assert!(verify_manifest_signature(&public, manifest, &[0; 64]).is_err());
    }
}
