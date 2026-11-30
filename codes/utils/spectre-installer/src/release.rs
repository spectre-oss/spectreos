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
const USERDATA: u64 = 0x1b65ffb000;
const IMAGE_LIMIT: u64 = 16 * 1024 * 1024 * 1024;
const PART_LIMIT: u64 = 1536 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Release {
    pub tag_name: String,
    draft: bool,
    prerelease: bool,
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

pub(crate) struct Image {
    file: NamedTempFile,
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

pub(crate) fn list() -> Result<Vec<Release>, Error> {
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
                && !r.prerelease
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
    Ok(agent
        .get(&url)
        .header("User-Agent", "spectreos-installer")
        .call()?
        .into_body()
        .into_reader())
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

pub(crate) fn download(release: Release, progress: mpsc::Sender<u32>) -> Result<Image, Error> {
    let agent = agent();
    let tag = &release.tag_name;
    let manifest: Manifest =
        serde_json::from_reader(asset(&agent, tag, "sunfish.json")?.take(65536))?;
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
    for part in &manifest.parts {
        let path = files.path().join(&part.name);
        copy_checked(
            asset(&agent, tag, &part.name)?,
            File::create(&path)?,
            part.size,
            &part.sha256,
            |size| {
                let _ = progress.send(((received + size) * 85 / total) as u32);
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
            let _ = progress.send(85 + (15 * n / manifest.image_size) as u32);
        },
    )?;
    inspect(file.as_file_mut())?;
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
    let file = image.file.as_file_mut();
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
