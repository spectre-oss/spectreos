use serde::Deserialize;
use std::error::Error;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn check_sparse_image(path: &Path) -> Result<(), Box<dyn Error>> {
    crate::release::check_sparse_image(path)
}

#[derive(Deserialize)]
pub(crate) struct CachePlan {
    schema: u32,
    product: String,
    system: String,
    recipe: String,
    output: String,
    pub(crate) cache: String,
    roots: Vec<String>,
    #[cfg(feature = "bundled-nix")]
    #[serde(default)]
    pub(crate) boot_sha256: std::collections::BTreeMap<String, String>,
    #[cfg(feature = "bundled-nix")]
    #[serde(default)]
    pub(crate) local_firmware: bool,
}

fn store_path(value: &str) -> bool {
    let Some(name) = value.strip_prefix("/nix/store/") else {
        return false;
    };
    let Some((hash, suffix)) = name.split_once('-') else {
        return false;
    };
    hash.len() == 32
        && hash
            .bytes()
            .all(|c| b"0123456789abcdfghijklmnpqrsvwxyz".contains(&c))
        && !suffix.is_empty()
        && suffix
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"+._?=-".contains(&c))
}

enum NixRuntime {
    #[cfg(feature = "bundled-nix")]
    Embedded(tempfile::TempDir),
    #[cfg(not(feature = "bundled-nix"))]
    System,
}

impl NixRuntime {
    fn new(_store: &Path) -> io::Result<Self> {
        #[cfg(feature = "bundled-nix")]
        {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            std::fs::create_dir_all(_store)?;
            let directory = tempfile::tempdir_in(_store)?;
            File::options()
                .write(true)
                .create_new(true)
                .mode(0o700)
                .open(directory.path().join("nix"))?
                .write_all(include_bytes!(env!("SPECTRE_BUNDLED_NIX")))?;
            Ok(Self::Embedded(directory))
        }
        #[cfg(not(feature = "bundled-nix"))]
        Ok(Self::System)
    }

    fn command(&self) -> Command {
        let mut command = match self {
            #[cfg(feature = "bundled-nix")]
            Self::Embedded(directory) => Command::new(directory.path().join("nix")),
            #[cfg(not(feature = "bundled-nix"))]
            Self::System => Command::new("nix"),
        };
        command.args(["--extra-experimental-features", "nix-command"]);
        command
    }
}

fn run_nix(mut command: Command, stage: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let result = command
        .args(["--option", "log-lines", "8"])
        .output()
        .map_err(|error| format!("{stage}: {error}"))?;
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        let detail = ["Reason:", "error:"].into_iter().find_map(|prefix| {
            stderr.lines().rev().map(str::trim).find_map(|line| {
                line.strip_prefix(prefix)
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
            })
        });
        let detail: String = detail
            .unwrap_or("See the Nix configuration and system logs")
            .chars()
            .take(360)
            .collect();
        return Err(format!("{stage}: {detail} ({})", result.status).into());
    }
    Ok(result.stdout)
}

/// Exercise cache restoration and the NixOS image recipe with an operator-trusted local plan.
pub fn build_for_test(
    manifest: &Path,
    store: &str,
    key: &str,
    cache_override: Option<&str>,
) -> Result<PathBuf, Box<dyn Error>> {
    let mut bytes = Vec::new();
    File::open(manifest)?.take(65_537).read_to_end(&mut bytes)?;
    if bytes.len() > 65_536 {
        return Err("Cache plan is too large".into());
    }
    let plan: CachePlan = serde_json::from_slice(&bytes)?;
    restore_and_build(&plan, store, key, cache_override)
}

pub(crate) fn restore_and_build(
    plan: &CachePlan,
    store: &str,
    key: &str,
    cache_override: Option<&str>,
) -> Result<PathBuf, Box<dyn Error>> {
    if !Path::new(store).is_absolute() || store == "/" || store.contains('?') {
        return Err("Specify an absolute directory for the private Nix store".into());
    }
    if plan.schema != 1
        || plan.product != "sunfish"
        || !store_path(&plan.output)
        || !plan.recipe.ends_with(".drv")
        || plan.roots.is_empty()
        || plan.roots.len() > 128
        || !plan.roots.iter().all(|path| store_path(path))
        || !plan.roots.contains(&plan.recipe)
        || !plan.roots.contains(&plan.system)
        || plan.roots.contains(&plan.output)
    {
        return Err("Invalid Sunfish cache plan".into());
    }
    let cache = cache_override.unwrap_or(&plan.cache);
    if !key.contains(':') || key.chars().any(char::is_whitespace) {
        return Err("Cache testing requires its trusted Nix public key".into());
    }
    if !cache.starts_with("https://") && !cache.starts_with("file:///") {
        return Err("Expected an HTTPS or local file Nix cache".into());
    }
    let mut copy = vec![
        "copy",
        "--from",
        cache,
        "--to",
        store,
        "--option",
        "trusted-public-keys",
        key,
        "--option",
        "require-sigs",
        "true",
    ];
    copy.extend(plan.roots.iter().map(String::as_str));
    let runtime = NixRuntime::new(Path::new(store))?;
    let mut restore = runtime.command();
    restore.args(&copy);
    run_nix(restore, "Could not restore the signed Sunfish cache")?;

    let installable = format!("{}^out", plan.recipe);
    let staging = tempfile::tempdir_in(store)?;
    let mut build = runtime.command();
    build.env("TMPDIR", staging.path()).args([
        "build",
        "--store",
        store,
        "--offline",
        "--no-link",
        "--print-out-paths",
        "--option",
        "builders",
        "",
        "--option",
        "build-users-group",
        "",
        "--option",
        "substituters",
        "",
        "--option",
        "allow-import-from-derivation",
        "false",
        &installable,
    ]);
    let built = run_nix(build, "Could not build the Sunfish filesystem offline")?;
    if std::str::from_utf8(&built)?.trim() != plan.output {
        return Err("The offline image build did not return the planned output".into());
    }
    Ok(Path::new(store).join(plan.output.trim_start_matches('/')))
}
