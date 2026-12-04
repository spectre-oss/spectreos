# SpectreOS Unified NixOS (`codes/os/spectre-nix`)

One Mobile NixOS OS configuration for **Xiaomi Pocophone F1** (`beryllium`, SDM845) and **Google Pixel 4a** (`sunfish`, SM7150), backed by one shared mainline-based Linux kernel git submodule at [`codes/kernel`](../../kernel) ([`spectre-oss/spectre-kernel`](https://github.com/spectre-oss/spectre-kernel)).

## Architecture

```
codes/
├── kernel/                             # Git submodule -> spectre-oss/spectre-kernel
│                                       # Pure upstream torvalds/linux + our unified device drivers
│                                       # (zero proprietary blobs, zero unrelated phones, rebaseable)
└── os/spectre-nix/                     # Unified Mobile NixOS tree (inside spectreos monorepo)
    ├── default.nix                     # Single entrypoint: --argstr device poco-f1|pixel-4a
    ├── kernel/configs/                 # All Kconfig fragments live in our monorepo:
    │   ├── common-nixos.config         # Shared NixOS/systemd/firewall/zram/AppArmor/Landlock/USB
    │   ├── base-aarch64.config + sdm845.config + beryllium*.config
    │   └── sm7150-sunfish*.config
    ├── common/                         # Edit ONCE -> applies to ALL phones (exact R2 cache sharing)
    │   ├── configuration.nix           # Base NixOS config, zram, polkit, command-not-found, nix settings
    │   ├── kernel-builder.nix          # Builds codes/kernel directly for any device (no .patch files)
    │   ├── spectre-app.nix             # Builds wisp, wallpaper, updater, keyboard, settings, files
    │   └── modules/                    # overlays.nix, wisp.nix, keyboard.nix, shiraz.nix, fonts.nix, ...
    ├── devices/
    │   ├── poco-f1/                    # Poco F1 device.nix, config.nix, camera, sensors, audio, u-boot
    │   └── pixel-4a/                   # Pixel 4a device.nix, config.nix, stage1-nested-root, hardware
    └── scripts/
        ├── build-kernel.sh             # Fast incremental host cross-compile of codes/kernel
        ├── update-kernel-upstream.sh   # Rebase codes/kernel cleanly onto latest Torvalds Linux tag
        ├── fetch.sh                    # Init submodule + fetch/stage proprietary firmware (out-of-git)
        └── build-pixel4a.sh            # Full Pixel 4a OS build staging boot/ + rootfs.img
```

## Ownership & Clean Boundaries

- **`codes/kernel/` (`spectre-oss/spectre-kernel` submodule):** Pure GPL upstream mainline Linux (`torvalds/linux`, base tagged `base-v7.1-rc3`) plus clean, atomic commits for our supported devices only. No proprietary firmware blobs, no unrelated vendor trees, no Nix packaging scripts.
- **`codes/os/spectre-nix/` (in `spectreos`):** Owns all kernel Kconfig fragments, kernel build commands/derivations, upstream rebase tooling, OS modules, and proprietary firmware fetch/staging scripts (firmware blobs stay strictly gitignored and are never committed).

## Common Workflows

```sh
# 1. Initialize submodule, mobile-nixos, and proprietary firmware (kept out of Git)
make -C codes/os/spectre-nix fetch-all

# 2. Verify unified kernel submodule, configs, firmware, and unit tests
make -C codes/os/spectre-nix test
make -C codes/os/spectre-nix verify DEVICE=poco-f1
make -C codes/os/spectre-nix verify DEVICE=pixel-4a

# 3. Evaluate Nix derivations for both phones
make -C codes/os/spectre-nix eval-all

# 4. Active kernel hacking (direct C/DTS edits in codes/kernel/, fast incremental build)
make -C codes/os/spectre-nix kernel-host DEVICE=poco-f1 JOBS=$(nproc)
make -C codes/os/spectre-nix kernel-host DEVICE=pixel-4a JOBS=$(nproc)

# 5. Update codes/kernel to a newer upstream Torvalds Linux release (e.g. v7.1 or v7.3)
make -C codes/os/spectre-nix kernel-upstream-tags
bash codes/os/spectre-nix/scripts/update-kernel-upstream.sh v7.1

# 6. Full NixOS image builds
make -C codes/os/spectre-nix build DEVICE=poco-f1 PANEL=tianma
make -C codes/os/spectre-nix build DEVICE=pixel-4a
```

## Pixel 4a GitHub releases

The Sunfish workflow builds the EFI kernel, device tree, initrd, and kernel
modules together with the root filesystem. It verifies the boot files against
the root filesystem before creating the Android sparse userdata image. The
installer reads `sunfish.json` from eligible `sunfish-v*` GitHub releases and
checks the SHA-256 hashes of the download parts and the reconstructed image.

Configure a Linux x86-64 Actions runner with the `sunfish-builder` label after
merging the Sunfish port into the default branch. Install Nix, Clang/LLD,
AArch64 binutils, kmod, and the rootless image-building tools used by
`flash-pixel4a.sh`. Set these repository variables to paths on the runner.

- `SUNFISH_FIRMWARE_PATH` points to a complete staged firmware directory whose
  contents are approved for redistribution.
- `SUNFISH_PACKAGING_PATH` points to audited `boot.tar.gz`,
  `userdata-header.bin.gz`, and `SHA256SUMS` inputs for the nested GPT and ESP.

Use the manual workflow with publishing disabled to validate a new runner
and its inputs. Set `publish` for a legacy prebuilt-image release run.
Test a candidate on an unlocked Pixel 4a
with compatible U-Boot before distributing it. Flashing replaces userdata.

## Sunfish cache assembly development test

`scripts/stage-sunfish-cache.sh RUN PLAN [CACHE]` obtains the root filesystem
derivation and its realized inputs from a validated normal Sunfish build.
Run the staging tool with Nix 2.36 or later for its versioned derivation JSON.
Leave
`CACHE` out to print a plan to `PLAN` without uploading anything. Pass a local
directory for a private signed binary cache, with
`SPECTRE_SUNFISH_TEST_SIGNING_KEY` set to the path to its Nix secret key.
Pass `r2` to use `spectre-nix-cache` after auditing the exact closure and
derivation sources for redistribution and setting
`SPECTRE_SUNFISH_REDISTRIBUTION_AUDITED=1`. The tool pins the inputs and includes
dependencies that also exist upstream so the installer can restore the full
closure from R2. It leaves
the finished root filesystem image out of the upload. To stage a fresh build,
replace `RUN` with `--build` and set `SUNFISH_KERNEL_RUN_ID` to the successful
kernel job's run ID or set `PREBUILT_KERNEL` to the verified CI bundle.
This mode builds the package inputs and boot files without assembling a
root filesystem image. The staging tool copies ARM64 systemd-boot from the
same Nix system closure to the printed `boot-cache` directory and records
the hashes of all five boot assets in the plan.
The recipe keeps the realized inputs and fixes the generated filesystem
timestamps so installers on different machines can verify the same image hash.

The current local firmware bundle contains 36 files. Seven match files in the
[pinned linux-firmware inventory](https://kernel.googlesource.com/pub/scm/linux/kernel/git/firmware/linux-firmware.git/+/e2c1b151087b2983249e106868877bd19761b976/WHENCE)
byte for byte. The two WCN3990 files have upstream entries with different bytes,
so switching to those upstream files needs a Wi-Fi test. The inventory lacks 22
of the bundle's Qualcomm paths, including the Sunfish GPU boot, DSP, modem, and
fingerprint files. An auditable public bundle still needs provenance and
redistribution terms for those files or tested replacements.

`scripts/test-sunfish-cache.sh INSTALLER PLAN STORE BOOT_RUN OUTPUT_DIRECTORY`
uses the native installer's development command to restore signed Nix objects
into a private store and run the image derivation offline. Set
`SPECTRE_SUNFISH_TEST_CACHE_KEY` to the cache public key. Use a new output
directory for each test. The installer generates the GPT and EFI partition,
assembles the rebuilt root filesystem into a Fastboot sparse image in Rust, and
verifies the result before reporting success. This development test uses system
Nix in a `native-wayland` build or the embedded static Nix runtime in a
`bundled-nix` build.

`scripts/package-sunfish-cache-release.sh PLAN BOOT_FILES SPARSE OUTPUT TAG`
creates the schema 2 GitHub Release assets from the validated reference image
and R2 plan. Leave `SUNFISH_RELEASE_SIGNING_KEY` unset when handing off to CI.
Create a draft GitHub Release using the manifest's tag and attach the generated
manifest and boot files. Run **Publish a cached Sunfish release** on the default
branch with the draft tag and the kernel run ID. It checks the kernel and DTB
against the CI artifact, verifies the draft's boot assets and restores the
signed R2 closure. An exact `#release` comment from a repository owner or
member uses `SUNFISH_DRAFT_TAG` and `SUNFISH_KERNEL_RUN_ID` from the repository
variables. The `sunfish-release` environment supplies the Ed25519 PEM
secret `SUNFISH_RELEASE_SIGNING_KEY` to the signing job. The installer uses the
embedded release and cache public keys
to verify the manifest and restore the packages. Set the GitHub repository
variables `SUNFISH_RELEASE_PUBLIC_KEY` (hex Ed25519 public key) and
`SUNFISH_NIX_CACHE_KEY` (Nix public key) for installer CI. The runtime binary
comes from the [pinned Nixpkgs revision](https://github.com/NixOS/nixpkgs/tree/d5cc6833999746cffdfe0598f7bc801a57b887a9)
and CI checks its SHA-256 before embedding it.

### Sunfish builds with user-supplied factory firmware

Use `stage-sunfish-cache.sh --build` with the exact GitHub kernel run as
described above. This mode builds without the extracted device firmware.
It packages the public Linux firmware subset and records `local_firmware: true`
in the cache plan. Package a reference image assembled with the unmodified
boot files and rebuilt root filesystem. The release packaging script uses
manifest schema 3 for this plan. The release workflow checks that reference
image before signing it.

For a schema 3 release, download the **Pixel 4a TQ3A.230805.001.S2 factory ZIP**
from [Google's factory images page](https://developers.google.com/android/images)
([direct Google download](https://dl.google.com/dl/android/aosp/sunfish-tq3a.230805.001.s2-factory-aafe4e24.zip)).
Use **Choose factory ZIP…** when prompted, or launch the native
installer with `--factory-zip /path/to/sunfish-factory.zip`. The installer
checks the entire ZIP's SHA-256, extracts the 22 required device-specific
files locally, verifies the signed release's base image, then appends the
firmware to the local initramfs before assembling the final sparse image.
It never runs Google's flash scripts or uploads the ZIP. Mobile NixOS loads
the local firmware during early boot and copies it into the installed root
for stage 2.

The installer builds the WCN3990 board file from the stock Sunfish
calibration, which matches the Sunfish record in the old board file. The
public packages supply upstream WCN3990 firmware metadata and the
[AOSP DRV2624 haptics firmware](https://android.googlesource.com/device/google/sunfish/+/a6face6f3b1e70ebda646316de1ad3f8dfe1204a/vibrator/drv2624/Android.bp).
Wi-Fi and haptics still need a physical boot test.
