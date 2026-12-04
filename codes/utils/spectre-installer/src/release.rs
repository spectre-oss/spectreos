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
/// Free space required in the local build cache for Pixel 4a cached image assembly (`working_space`).
pub(crate) const RECOMMENDED_CACHE_SPACE_BYTES: u64 = 24 * 1024 * 1024 * 1024;
/// Extra headroom threshold below which we warn that free disk space is tight.
pub(crate) const TIGHT_CACHE_SPACE_BYTES: u64 = 30 * 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CacheDiskStatus {
    Ok,
    Tight,
    Low,
    Unknown,
}

#[derive(Clone, Debug)]
pub(crate) struct CacheDiskInfo {
    pub(crate) display_path: String,
    pub(crate) available_bytes: Option<u64>,
    pub(crate) required_bytes: u64,
}

impl CacheDiskInfo {
    pub(crate) fn status(&self) -> CacheDiskStatus {
        match self.available_bytes {
            Some(avail) if avail < self.required_bytes => CacheDiskStatus::Low,
            Some(avail) if avail < TIGHT_CACHE_SPACE_BYTES => CacheDiskStatus::Tight,
            Some(_) => CacheDiskStatus::Ok,
            None => CacheDiskStatus::Unknown,
        }
    }

    pub(crate) fn required_gib(&self) -> f64 {
        self.required_bytes as f64 / (1u64 << 30) as f64
    }

    pub(crate) fn available_gib(&self) -> Option<f64> {
        self.available_bytes
            .map(|b| b as f64 / (1u64 << 30) as f64)
    }

    pub(crate) fn deficit_gib(&self) -> Option<f64> {
        let avail = self.available_bytes?;
        (avail < self.required_bytes)
            .then(|| (self.required_bytes - avail) as f64 / (1u64 << 30) as f64)
    }
}

pub(crate) fn sunfish_cache_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(std::path::PathBuf::from)
                .map(|p| p.join(".cache"))
        })
        .map(|base| base.join("spectreos-installer/sunfish"))
}

fn display_cache_path(cache_dir: Option<&std::path::Path>) -> String {
    let Some(dir) = cache_dir else {
        return "~/.cache/spectreos-installer/sunfish".into();
    };
    if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from)
        && let Ok(rel) = dir.strip_prefix(&home)
    {
        return format!("~/{}", rel.display());
    }
    if std::env::var_os("XDG_CACHE_HOME").is_some() {
        return "$XDG_CACHE_HOME/spectreos-installer/sunfish".into();
    }
    "~/.cache/spectreos-installer/sunfish".into()
}

pub(crate) fn available_bytes_for(path: &std::path::Path) -> Option<u64> {
    let mut probe = Some(path);
    while let Some(cur) = probe {
        if cur.exists() {
            return rustix::fs::statvfs(cur)
                .ok()
                .map(|fs| fs.f_bavail.saturating_mul(fs.f_frsize));
        }
        probe = cur.parent();
    }
    None
}

pub(crate) fn cache_disk_info() -> CacheDiskInfo {
    let dir = sunfish_cache_dir();
    let display_path = display_cache_path(dir.as_deref());
    let available_bytes = dir.as_deref().and_then(available_bytes_for);
    CacheDiskInfo {
        display_path,
        available_bytes,
        required_bytes: RECOMMENDED_CACHE_SPACE_BYTES,
    }
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Release {
    pub tag_name: String,
    draft: bool,
    pub(crate) prerelease: bool,
    #[serde(default)]
    published_at: String,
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
    pub(crate) log: Option<String>,
}

impl Progress {
    pub(crate) fn new(percent: u32, status: impl Into<String>) -> Self {
        Self {
            percent,
            status: status.into(),
            log: None,
        }
    }

    pub(crate) fn with_log(
        percent: u32,
        status: impl Into<String>,
        log: impl Into<String>,
    ) -> Self {
        Self {
            percent,
            status: status.into(),
            log: Some(log.into()),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct UBootPayload {
    pub(crate) bytes: Vec<u8>,
    pub(crate) info: crate::sunfish_uboot::UBootInfo,
    pub(crate) source: &'static str,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FlashOptions {
    pub(crate) replace_uboot: bool,
}

pub(crate) struct Image {
    file: File,
    uboot: Option<UBootPayload>,
}

impl Image {
    pub(crate) fn for_transfer(&self) -> io::Result<Self> {
        Ok(Self {
            file: self.file.try_clone()?,
            uboot: self.uboot.clone(),
        })
    }

    pub(crate) fn uboot_info(&self) -> Option<(&crate::sunfish_uboot::UBootInfo, &'static str)> {
        self.uboot.as_ref().map(|u| (&u.info, u.source))
    }
}

#[cfg(feature = "bundled-nix")]
#[derive(Deserialize)]
struct CachedManifest {
    product: String,
    tag: String,
    plan: crate::cached_image::CachePlan,
    boot: Vec<Part>,
    #[serde(default)]
    uboot: Option<Part>,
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
    let mut filtered: Vec<Release> = releases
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
        .collect();
    filtered.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    filtered.truncate(4);
    Ok(filtered)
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

fn bundled_uboot_payload() -> Result<Option<UBootPayload>, Error> {
    let Some(bytes) = crate::sunfish_uboot::bundled() else {
        return Ok(None);
    };
    let info = crate::sunfish_uboot::validate(bytes)?;
    Ok(Some(UBootPayload {
        bytes: bytes.to_vec(),
        info,
        source: "bundled SpectreOS U-Boot (codes/u-boot)",
    }))
}

pub(crate) fn download(
    release: Release,
    progress: mpsc::Sender<Progress>,
    factory_zip: Option<std::path::PathBuf>,
) -> Result<Image, Error> {
    let tag = &release.tag_name;
    let _ = progress.send(Progress::with_log(
        0,
        "Reading SpectreOS release manifest…",
        format!("Fetching release manifest sunfish.json for {tag}"),
    ));
    let agent = agent();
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
        let _ = progress.send(Progress::with_log(
            ((received) * 85 / total.max(1)) as u32,
            label.clone(),
            format!(
                "Downloading {} ({:.1} MiB)",
                part.name,
                part.size as f64 / (1024.0 * 1024.0)
            ),
        ));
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
    let _ = progress.send(Progress::with_log(
        85,
        "Decompressing and verifying SpectreOS image…",
        format!(
            "Decompressing sparse image ({:.2} GiB) and checking SHA-256",
            manifest.image_size as f64 / (1024.0 * 1024.0 * 1024.0)
        ),
    ));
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
    let uboot = bundled_uboot_payload()?;
    if let Some(u) = &uboot {
        let _ = progress.send(Progress::with_log(
            100,
            "SpectreOS image ready",
            format!(
                "Verified {} ({} B, sha256={}…)",
                u.source,
                u.info.image_bytes,
                &u.info.sha256[..12]
            ),
        ));
    }
    Ok(Image {
        file: file.into_file(),
        uboot,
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
    let tag = &release.tag_name;
    let public = option_env!("SPECTRE_SUNFISH_RELEASE_PUBLIC_KEY")
        .ok_or("This installer is missing the Sunfish release signing public key")?;
    let mut signature = Vec::new();
    asset(agent, tag, "sunfish.json.sig")?
        .take(65)
        .read_to_end(&mut signature)?;
    verify_manifest_signature(public, bytes, &signature)?;
    let _ = progress.send(Progress::with_log(
        1,
        "Verified SpectreOS release signature",
        format!("Verified Ed25519 signature for {tag}"),
    ));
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
    let cache_dir =
        sunfish_cache_dir().ok_or("No user cache directory for the Sunfish Nix store")?;
    let store = cache_dir.join("store");
    std::fs::create_dir_all(&cache_dir)?;

    let check_cache_space = |stage: &str| -> Result<u64, Error> {
        let filesystem = rustix::fs::statvfs(&cache_dir)?;
        let available = filesystem.f_bavail.saturating_mul(filesystem.f_frsize);
        if available < manifest.working_space {
            return Err(format!(
                "This release needs {:.1} GiB free in the installer cache ({:.1} GiB available{stage}). Free up disk space and avoid other disk activity before retrying.",
                manifest.working_space as f64 / (1 << 30) as f64,
                available as f64 / (1 << 30) as f64,
            )
            .into());
        }
        Ok(available)
    };
    let initial_available = check_cache_space("")?;
    let _ = progress.send(Progress::with_log(
        2,
        "Disk space check passed",
        format!(
            "Cache disk space OK: {:.1} GiB free ({:.1} GiB required). Keep PC awake and avoid installing apps or heavy disk writes.",
            initial_available as f64 / (1 << 30) as f64,
            manifest.working_space as f64 / (1 << 30) as f64
        ),
    ));

    // Check/extract firmware blobs BEFORE downloading Nix packages so users without the
    // factory ZIP are prompted right away, while verified cached blobs are reused instantly.
    let firmware_dir = if local_firmware {
        let mut last_fw_status = String::new();
        Some(crate::sunfish_firmware::ensure_cached(
            &cache_dir,
            factory_zip.as_deref(),
            |status, pct| {
                let event = if status != last_fw_status {
                    last_fw_status = status.to_owned();
                    Progress::with_log(pct, status, status)
                } else {
                    Progress::new(pct, status)
                };
                let _ = progress.send(event);
            },
        )?)
    } else {
        None
    };

    let available = check_cache_space(" after firmware check")?;
    let _ = progress.send(Progress::with_log(
        15,
        "Disk space verified — downloading boot files…",
        format!(
            "Verified {:.1} GiB free in cache ({:.1} GiB required)",
            available as f64 / (1 << 30) as f64,
            manifest.working_space as f64 / (1 << 30) as f64
        ),
    ));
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
        let _ = progress.send(Progress::with_log(
            15 + (index as u32 * 2),
            format!("Downloading boot file {}/5 ({name})…", index + 1),
            format!(
                "Downloading boot asset {}/5: {name} ({:.1} KiB)",
                index + 1,
                part.size as f64 / 1024.0
            ),
        ));
        copy_checked(
            asset(agent, tag, name)?,
            File::create(work.path().join(name))?,
            part.size,
            &part.sha256,
            |_| {},
        )?;
        let _ = progress.send(Progress::with_log(
            15 + ((index as u32 + 1) * 2),
            format!("Verified boot file {}/5 ({name})", index + 1),
            format!("Verified {name} (sha256={}…)", &part.sha256[..12]),
        ));
    }

    // Resolve U-Boot payload: prefer signed release asset when declared, else fall back to
    // the bundled U-Boot compiled from `codes/u-boot` (`spectre-oss/spectre-uboot`).
    let uboot = if let Some(uboot_part) = &manifest.uboot {
        checked(
            uboot_part.name == crate::sunfish_uboot::UBOOT_ASSET_NAME
                && (1..=crate::sunfish_uboot::MAX_UBOOT_BYTES as u64).contains(&uboot_part.size)
                && hex_digest(&uboot_part.sha256),
            "Invalid Sunfish U-Boot release asset metadata",
        )?;
        let _ = progress.send(Progress::with_log(
            24,
            "Downloading signed Pixel 4a U-Boot…",
            format!(
                "Downloading {} ({:.1} KiB)",
                uboot_part.name,
                uboot_part.size as f64 / 1024.0
            ),
        ));
        let mut uboot_bytes = Vec::with_capacity(uboot_part.size as usize);
        copy_checked(
            asset(agent, tag, &uboot_part.name)?,
            &mut uboot_bytes,
            uboot_part.size,
            &uboot_part.sha256,
            |_| {},
        )?;
        let info = crate::sunfish_uboot::validate(&uboot_bytes)?;
        let _ = progress.send(Progress::with_log(
            25,
            "Verified signed Pixel 4a U-Boot",
            format!(
                "Verified signed release U-Boot ({} B, DTB {} B, sha256={}…)",
                info.image_bytes,
                info.dtb_bytes,
                &info.sha256[..12]
            ),
        ));
        Some(UBootPayload {
            bytes: uboot_bytes,
            info,
            source: "signed release U-Boot",
        })
    } else {
        let bundled = bundled_uboot_payload()?;
        if let Some(u) = &bundled {
            let _ = progress.send(Progress::with_log(
                25,
                "Verified bundled Pixel 4a U-Boot",
                format!(
                    "Verified {} ({} B, DTB {} B, sha256={}…)",
                    u.source,
                    u.info.image_bytes,
                    u.info.dtb_bytes,
                    &u.info.sha256[..12]
                ),
            ));
        }
        bundled
    };

    let root = crate::cached_image::restore_and_build_with_progress(
        &manifest.plan,
        store.to_str().ok_or("Invalid Sunfish store path")?,
        nix_key,
        None,
        &mut |pct, status, log| {
            let event = match log {
                Some(line) => Progress::with_log(pct, status, line),
                None => Progress::new(pct, status),
            };
            let _ = progress.send(event);
        },
    )?;
    let _ = progress.send(Progress::with_log(
        80,
        "Assembling SpectreOS system image…",
        "Assembling nested GPT + FAT32 ESP + ext4 rootfs into userdata.sparse",
    ));
    let assembled = work.path().join("userdata.sparse");
    crate::sunfish_image::assemble_boot(work.path(), &root.join("rootfs.img"), &assembled)?;
    let mut file = File::open(&assembled)?;
    let verify_end = if firmware_dir.is_some() { 95 } else { 100 };
    let verify_span = verify_end - 80;
    let _ = progress.send(Progress::with_log(
        81,
        "Verifying SpectreOS image digest…",
        format!(
            "Verifying assembled sparse image ({:.2} GiB) against signed SHA-256",
            manifest.image_size as f64 / (1024.0 * 1024.0 * 1024.0)
        ),
    ));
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
    let _ = progress.send(Progress::with_log(
        verify_end as u32,
        "Sparse image SHA-256 verified",
        format!(
            "Sparse image digest matched (sha256={}…)",
            &manifest.image_sha256[..12]
        ),
    ));
    if let Some(firmware) = firmware_dir.as_ref() {
        let _ = progress.send(Progress::with_log(
            96,
            "Applying Pixel 4a firmware blobs…",
            "Appending local Pixel 4a firmware cpio overlay to initrd and rebuilding userdata.sparse",
        ));
        drop(file);
        std::fs::remove_file(&assembled)?;
        let initrd_path = work.path().join("initrd");
        let base_initrd_len = std::fs::metadata(&initrd_path)?.len();
        crate::sunfish_firmware::append_to_initrd(firmware, &initrd_path)?;
        let verified_blobs =
            crate::sunfish_firmware::verify_initrd_overlay(&initrd_path, base_initrd_len)?;
        let _ = progress.send(Progress::with_log(
            98,
            "Verified local Pixel 4a firmware overlay",
            format!("Verified {verified_blobs} local Pixel 4a firmware blobs in initrd overlay"),
        ));
        crate::sunfish_image::assemble_boot(work.path(), &root.join("rootfs.img"), &assembled)?;
        file = File::open(&assembled)?;
    }
    let (header, chunks) = inspect(&mut file)?;
    let _ = progress.send(Progress::with_log(
        100,
        "SpectreOS image ready",
        format!(
            "Image ready: {} sparse chunks covering {:.2} GiB userdata",
            chunks.len(),
            header.total_size() as f64 / (1024.0 * 1024.0 * 1024.0)
        ),
    ));
    Ok(Image { file, uboot })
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

pub(crate) fn flash(
    mut image: Image,
    options: FlashOptions,
    progress: mpsc::Sender<Progress>,
) -> Result<(), Error> {
    let _ = progress.send(Progress::with_log(
        0,
        "Validating image geometry…",
        "Inspecting sparse userdata image before opening Fastboot",
    ));
    let (header, chunks) = inspect(&mut image.file)?;
    let uboot_to_flash = if options.replace_uboot {
        let payload = image
            .uboot
            .as_ref()
            .ok_or("U-Boot replacement requested, but no Pixel 4a U-Boot image is available")?;
        let verified = crate::sunfish_uboot::validate(&payload.bytes)?;
        checked(
            verified == payload.info,
            "Pixel 4a U-Boot verification mismatch before flashing",
        )?;
        let _ = progress.send(Progress::with_log(
            1,
            "Validated Pixel 4a U-Boot image",
            format!(
                "Validated {} ({} B, DTB {} B, sha256={}…)",
                payload.source,
                verified.image_bytes,
                verified.dtb_bytes,
                &verified.sha256[..12]
            ),
        ));
        Some(payload.clone())
    } else {
        let _ = progress.send(Progress::with_log(
            1,
            "Keeping existing U-Boot",
            "User chose NOT to replace U-Boot: boot and dtbo partitions will remain untouched",
        ));
        None
    };

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()?;
    runtime.block_on(async {
        let _ = progress.send(Progress::with_log(
            2,
            "Connecting to Pixel 4a Fastboot…",
            "Opening USB bootloader Fastboot and verifying product/lock/geometry",
        ));
        let mut phone = tokio::time::timeout(Duration::from_secs(12), verified_phone()).await??;
        let limit = parse_hex(
            &tokio::time::timeout(Duration::from_secs(4), phone.get_var("max-download-size"))
                .await??,
        )?;
        checked(limit >= 1024 * 1024, "Fastboot download limit is too small")?;
        let _ = progress.send(Progress::with_log(
            3,
            "Fastboot device verified",
            format!(
                "Verified Pixel 4a (product=sunfish, unlocked=yes, max-download-size={} MiB)",
                limit / (1024 * 1024)
            ),
        ));

        let data_start_pct: u32 = if let Some(uboot) = uboot_to_flash.as_ref() {
            let current_slot = tokio::time::timeout(Duration::from_secs(4), phone.get_var("current-slot"))
                .await
                .ok()
                .and_then(Result::ok);
            let has_slot_boot = tokio::time::timeout(Duration::from_secs(4), phone.get_var("has-slot:boot"))
                .await
                .ok()
                .and_then(Result::ok)
                .is_some_and(|v| v.trim() == "yes");
            let has_slot_dtbo = tokio::time::timeout(Duration::from_secs(4), phone.get_var("has-slot:dtbo"))
                .await
                .ok()
                .and_then(Result::ok)
                .is_some_and(|v| v.trim() == "yes");
            let targets = crate::sunfish_uboot::resolve_slot_partitions(
                current_slot.as_deref(),
                has_slot_boot,
                has_slot_dtbo,
            )?;

            let boot_part_size = parse_hex(
                &tokio::time::timeout(
                    Duration::from_secs(4),
                    phone.get_var(&format!("partition-size:{}", targets.boot_partition)),
                )
                .await??,
            )?;
            checked(
                uboot.bytes.len() as u64 <= boot_part_size,
                "Pixel 4a U-Boot image exceeds the device boot partition size",
            )?;
            // Confirm dtbo target exists on this device before erasing.
            let dtbo_part_size = parse_hex(
                &tokio::time::timeout(
                    Duration::from_secs(4),
                    phone.get_var(&format!("partition-size:{}", targets.dtbo_partition)),
                )
                .await??,
            )?;
            checked(
                dtbo_part_size > 0,
                "Unexpected zero-sized Pixel 4a dtbo partition",
            )?;

            let _ = progress.send(Progress::with_log(
                4,
                format!("Erasing {} for U-Boot…", targets.dtbo_partition),
                format!(
                    "Active slot: {} · {}={:.1} MiB · erasing {} ({:.1} MiB)",
                    targets.slot.as_deref().unwrap_or("none"),
                    targets.boot_partition,
                    boot_part_size as f64 / (1024.0 * 1024.0),
                    targets.dtbo_partition,
                    dtbo_part_size as f64 / (1024.0 * 1024.0),
                ),
            ));
            tokio::time::timeout(Duration::from_secs(30), phone.erase(&targets.dtbo_partition))
                .await??;
            let _ = progress.send(Progress::with_log(
                6,
                format!("Uploading U-Boot to {}…", targets.boot_partition),
                format!(
                    "Erased {} OK · downloading U-Boot ({:.1} KiB) to bootloader",
                    targets.dtbo_partition,
                    uboot.bytes.len() as f64 / 1024.0
                ),
            ));
            tokio::time::timeout(Duration::from_secs(60), async {
                let mut transfer = phone.download(uboot.bytes.len() as u32).await?;
                transfer.extend_from_slice(&uboot.bytes).await?;
                transfer.finish().await?;
                phone.flash(&targets.boot_partition).await?;
                Ok::<_, Error>(())
            })
            .await??;
            let _ = progress.send(Progress::with_log(
                10,
                format!("U-Boot written to {}", targets.boot_partition),
                format!(
                    "Flashed {} OK (stock bootloader Fastboot/abl untouched)",
                    targets.boot_partition
                ),
            ));
            10
        } else {
            4
        };

        let splits = split_image(&header, &chunks, limit.min(64 * 1024 * 1024))?;
        let total_transfer: u64 = splits.iter().map(|p| p.sparse_size()).sum::<u64>().max(1);
        let _ = progress.send(Progress::with_log(
            data_start_pct,
            format!("Writing userdata (0/{} splits)…", splits.len()),
            format!(
                "Starting userdata flash: {} splits ({:.2} GiB total transfer)",
                splits.len(),
                total_transfer as f64 / (1024.0 * 1024.0 * 1024.0)
            ),
        ));

        let file = &mut image.file;
        let mut buffer = vec![0; 1024 * 1024];
        let mut sent_total = 0u64;
        let span = (99 - data_start_pct) as f64;
        for (i, part) in splits.iter().enumerate() {
            let split_bytes = part.sparse_size();
            let split_idx = i + 1;
            let split_count = splits.len();
            let pct_before =
                data_start_pct + ((sent_total as f64 / total_transfer as f64) * span) as u32;
            let _ = progress.send(Progress::with_log(
                pct_before.min(98),
                format!(
                    "Uploading userdata split {split_idx}/{split_count} ({:.1} MiB)…",
                    split_bytes as f64 / (1024.0 * 1024.0)
                ),
                format!(
                    "[{split_idx}/{split_count}] Downloading {:.1} MiB sparse split to bootloader…",
                    split_bytes as f64 / (1024.0 * 1024.0)
                ),
            ));
            let mut split_sent = 0u64;
            let mut last_reported_mb = 0u64;
            tokio::time::timeout(Duration::from_secs(180), async {
                let mut transfer = phone.download(split_bytes as u32).await?;
                transfer.extend_from_slice(&part.header.to_bytes()).await?;
                split_sent += part.header.to_bytes().len() as u64;
                for chunk in &part.chunks {
                    let ch_bytes = chunk.header.to_bytes();
                    transfer.extend_from_slice(&ch_bytes).await?;
                    split_sent += ch_bytes.len() as u64;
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
                        split_sent += len as u64;
                        let cur_mb = split_sent / (4 * 1024 * 1024);
                        if cur_mb > last_reported_mb {
                            last_reported_mb = cur_mb;
                            let cur_total = sent_total + split_sent;
                            let pct = data_start_pct
                                + ((cur_total as f64 / total_transfer as f64) * span) as u32;
                            let _ = progress.send(Progress::new(
                                pct.min(98),
                                format!(
                                    "Uploading userdata {split_idx}/{split_count} ({:.0}/{:.0} MiB)…",
                                    cur_total as f64 / (1024.0 * 1024.0),
                                    total_transfer as f64 / (1024.0 * 1024.0)
                                ),
                            ));
                        }
                    }
                }
                transfer.finish().await?;
                let pct_flash = data_start_pct
                    + (((sent_total + split_bytes) as f64 / total_transfer as f64) * span) as u32;
                let _ = progress.send(Progress::new(
                    pct_flash.min(98),
                    format!("Writing userdata split {split_idx}/{split_count} to UFS flash…"),
                ));
                phone.flash("userdata").await?;
                Ok::<_, Error>(())
            })
            .await??;
            sent_total += split_bytes;
            let pct_done =
                data_start_pct + ((sent_total as f64 / total_transfer as f64) * span) as u32;
            let _ = progress.send(Progress::with_log(
                pct_done.min(99),
                format!(
                    "Flashed userdata split {split_idx}/{split_count} ({:.0}/{:.0} MiB)",
                    sent_total as f64 / (1024.0 * 1024.0),
                    total_transfer as f64 / (1024.0 * 1024.0)
                ),
                format!(
                    "[{split_idx}/{split_count}] Flashed userdata OK ({:.2}/{:.2} GiB)",
                    sent_total as f64 / (1024.0 * 1024.0 * 1024.0),
                    total_transfer as f64 / (1024.0 * 1024.0 * 1024.0)
                ),
            ));
        }
        let _ = progress.send(Progress::with_log(
            100,
            "Installation complete",
            if uboot_to_flash.is_some() {
                "U-Boot and userdata written successfully — reboot Pixel 4a to start SpectreOS"
            } else {
                "Userdata written successfully (existing U-Boot kept) — reboot Pixel 4a to start SpectreOS"
            },
        ));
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
    fn cache_disk_info_classifies_ok_tight_low_and_unknown() {
        use super::{CacheDiskInfo, CacheDiskStatus, RECOMMENDED_CACHE_SPACE_BYTES};
        let gib = 1u64 << 30;
        let mk = |avail| CacheDiskInfo {
            display_path: "~/.cache/spectreos-installer/sunfish".into(),
            available_bytes: avail,
            required_bytes: RECOMMENDED_CACHE_SPACE_BYTES,
        };
        assert_eq!(mk(Some(40 * gib)).status(), CacheDiskStatus::Ok);
        assert_eq!(mk(Some(26 * gib)).status(), CacheDiskStatus::Tight);
        assert_eq!(mk(Some(12 * gib)).status(), CacheDiskStatus::Low);
        assert_eq!(mk(Some(12 * gib)).deficit_gib(), Some(12.0));
        assert_eq!(mk(Some(30 * gib)).status(), CacheDiskStatus::Ok);
        assert_eq!(mk(None).status(), CacheDiskStatus::Unknown);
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
