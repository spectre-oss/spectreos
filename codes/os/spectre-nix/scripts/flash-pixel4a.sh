#!/usr/bin/env bash
# Rootless fastboot image assembler & flasher for Google Pixel 4a (sunfish).
# Builds the nested GPT userdata sparse image (FAT32 ESP + NIXOS_SYSTEM rootfs)
# strictly under dist/os/build/pixel-4a/fastboot without requiring sudo/loop-mount,
# validates every partition/checksum/sparse bound, and flashes via fastboot.
set -euo pipefail
export LC_ALL=C

port=$(cd "$(dirname "$0")/.." && pwd -P)
repo=$(cd "$port/../../.." && pwd -P)
pixel=${PIXEL_4A_ROOT:-$(realpath -m "$repo/context/pixel-4a")}
build_dir=${SPECTRE_OS_BUILD_DIR:-$repo/dist/os/build}
artifact=${1:-$build_dir/pixel-4a/runs/latest}

check_only=false
prepare_only=false
keep_sparse=false
auto_yes=false
serial=${SERIAL:-}
shift || true
for arg in "$@"; do
  case "$arg" in
    --check) check_only=true ;;
    --prepare-only) prepare_only=true ;;
    --keep-sparse) keep_sparse=true ;;
    --yes) auto_yes=true ;;
    --serial=*) serial=${arg#*=} ;;
    *) echo "Usage: $0 [run-dir] [--check] [--prepare-only] [--keep-sparse] [--yes] [--serial=SERIAL]" >&2; exit 2 ;;
  esac
done

die() { echo "Error: $*" >&2; exit 1; }

artifact=$(realpath -e "$artifact")
image=$(realpath -e "$artifact/rootfs.img")
for path in rootfs.img boot/spectreos/vmlinuz boot/spectreos/initrd \
    boot/spectreos/sm7150-google-sunfish.dtb boot/loader/entries/spectreos.conf; do
  [[ -s "$artifact/$path" ]] || die "Missing build output: $artifact/$path"
done
[[ -f "$artifact/image-ready" ]] || die "Build at $artifact is incomplete (missing image-ready)."
if [[ "${SPECTRE_PUBLIC_RELEASE:-0}" == 1 && ! -f "$artifact/blob-free-experiment" ]]; then
  die "Public Pixel package requires a blob-free experiment build."
fi
efi_loader="$artifact/boot/EFI/BOOT/BOOTAA64.EFI"
independent_gpt=false
if [[ -f "$artifact/blob-free-experiment" || "${SPECTRE_PUBLIC_RELEASE:-0}" == 1 ]]; then
  independent_gpt=true
  [[ -s "$efi_loader" ]] || die "Blob-free or public image requires its Nix-staged ARM64 EFI loader."
fi
[[ $(blkid -p -s LABEL -o value "$image") == NIXOS_SYSTEM ]] || die "Unexpected rootfs filesystem label."
e2fsck -fn "$image"

# Resolve mtools (mmd/mcopy/mdir) from PATH or local Nix store so no root loop-mount is needed.
if ! command -v mcopy >/dev/null 2>&1 || ! command -v mmd >/dev/null 2>&1; then
  store=${NIX_STORE_ROOT:-}
  if [[ -z "$store" && ! -d /nix/store ]]; then
    store=$(realpath -m "$port/../nix-store")
  fi
  nix_flags=()
  if [[ -n "$store" ]]; then
    nix_flags=(--store "$store" --option build-users-group "")
  fi
  mtools_out=$(nix-build "${nix_flags[@]}" --no-out-link \
    "$port" --argstr device pixel-4a \
    --argstr firmwarePath "${PIXEL_4A_FIRMWARE:-$build_dir/pixel-4a/firmware}" \
    -A pkgs.buildPackages.mtools)
  if [[ -n "$store" && ! -e "$mtools_out" && -e "$store$mtools_out" ]]; then
    mtools_bin="$store$mtools_out/bin/mtools"
    interp=$(readelf -l "$mtools_bin" 2>/dev/null | sed -n 's|.*interpreter: \(/.*\)\]|\1|p' | head -n 1)
    rpath=$(readelf -d "$mtools_bin" 2>/dev/null | sed -n 's|.*RUNPATH.*\[\(.*\)\]|\1|p' | head -n 1)
    lib_path=""
    IFS=: read -r -a rpath_parts <<< "$rpath"
    for p in "${rpath_parts[@]}"; do
      [[ -n "$p" ]] && lib_path="${lib_path:+$lib_path:}$store$p"
    done
    lib_path="${lib_path:+$lib_path:}$(dirname "$store$interp")"
    shim_dir="$build_dir/pixel-4a/mtools-bin"
    mkdir -p "$shim_dir"
    for tool in mmd mcopy mdir; do
      cat > "$shim_dir/$tool" <<EOF
#!/usr/bin/env bash
export GCONV_PATH="$(dirname "$store$interp")/gconv"
exec "$store$interp" --library-path "$lib_path" "$store$mtools_out/bin/$tool" "\$@"
EOF
      chmod +x "$shim_dir/$tool"
    done
    export PATH="$shim_dir:$PATH"
  else
    export PATH="$mtools_out/bin:$PATH"
  fi
fi
command -v mmd >/dev/null 2>&1 && command -v mcopy >/dev/null 2>&1 || die "mtools (mmd/mcopy) unavailable."

# Auto-detect Pixel 4a fastboot serial unless --prepare-only offline image assembly is requested
if ! "$prepare_only"; then
  if [[ -z "$serial" ]]; then
    mapfile -t fb_devs < <(fastboot devices | awk '$2 == "fastboot" { print $1 }')
    (( ${#fb_devs[@]} == 1 )) || die "Expected exactly 1 fastboot device (found ${#fb_devs[@]}). Pass --serial=..."
    serial=${fb_devs[0]}
  fi
  fb=(fastboot -s "$serial")
fi

getvar() {
  local output
  output=$("${fb[@]}" getvar "$1" 2>&1) || return 1
  awk -v name="$1:" '$1 == name { print $2 }' <<< "$output"
}

verify_target() {
  fastboot devices | awk -v serial="$serial" '$1 == serial { found = 1 } END { exit !found }' ||
    die "Pixel 4a ($serial) not found in fastboot."
  [[ $(getvar product) == sunfish ]] || die "Fastboot device $serial is not sunfish."
  [[ $(getvar unlocked) == yes && $(getvar is-userspace) != yes ]] ||
    die "Unlocked Google bootloader fastboot (not userspace fastbootd) is required."
  local bytes
  bytes=$(getvar partition-size:userdata)
  [[ $bytes =~ ^0[xX][[:xdigit:]]+$ ]] && (( bytes == 0x1b65ffb000 )) ||
    die "Unexpected userdata size ($bytes != 0x1b65ffb000)."
}

if ! "$prepare_only"; then
  verify_target
fi

backup=${PIXEL_4A_PACKAGING_INPUTS:-$pixel/phone-info/linux-before-fingerprint-2026-09-07}
work="$build_dir/pixel-4a/fastboot"
rm -rf "$work"
mkdir -p "$work"

raw="$work/userdata.raw"
truncate -s "$((0x1b65ffb000))" "$raw"
if "$independent_gpt"; then
  sfdisk --sector-size 4096 "$raw" <<'GPT'
label: gpt
label-id: 5f1cbbd8-38a3-4f3d-b897-f817d4d7e6a1
unit: sectors
first-lba: 6

start=2048, size=122880, type=c12a7328-f81f-11d2-ba4b-00a0c93ec93b, uuid=2e0c195b-a3f0-4b9d-9f48-763e166f84c1, name="SpectreOS ESP"
start=124928, size=28604406, type=0fc63daf-8483-4772-8e79-3d69d8477de4, uuid=e0b17a7f-9359-459f-9f5b-d091c5f8aca0, name="SpectreOS root"
GPT
else
  (
    cd "$backup"
    if [[ -s "$efi_loader" ]]; then
      awk '$2 == "userdata-header.bin.gz"' SHA256SUMS > "$work/hashes"
      expected_hashes=1
    else
      awk '$2 == "boot.tar.gz" || $2 == "userdata-header.bin.gz"' SHA256SUMS > "$work/hashes"
      expected_hashes=2
    fi
    [[ $(wc -l < "$work/hashes") == "$expected_hashes" ]] || die "Missing packaging-input hashes in SHA256SUMS"
    sha256sum -c "$work/hashes"
  )
  gzip -dc "$backup/userdata-header.bin.gz" | dd of="$raw" conv=notrunc status=none
  sfdisk --sector-size 4096 --relocate gpt-bak-std "$raw"
fi
sfdisk --sector-size 4096 --verify "$raw"
if "$independent_gpt"; then
  gpt_mode=--independent
else
  gpt_mode=--legacy
fi
sfdisk --sector-size 4096 --json "$raw" |
  python3 "$port/scripts/verify-pixel4a-gpt.py" "$gpt_mode"

root_offset=511705088
root_size=117163646976
(( $(stat -c %s "$image") <= root_size )) || die "Root image exceeds nested root partition."

# Build FAT32 ESP image rootlessly via mkfs.fat + mtools
esp="$work/esp.img"
truncate -s 503316480 "$esp"
mkfs.fat -F 32 -S 4096 -i 9636FE8B -n pmOS_boot "$esp" >/dev/null
if [[ -s "$efi_loader" ]]; then
  install -m 0644 "$efi_loader" "$work/BOOTAA64.EFI"
else
  tar -xOf "$backup/boot.tar.gz" ./EFI/BOOT/BOOTAA64.EFI > "$work/BOOTAA64.EFI"
  [[ -s "$work/BOOTAA64.EFI" ]] || die "Missing systemd-boot BOOTAA64.EFI in backup."
fi
printf 'default spectreos.conf\ntimeout 2\n' > "$work/loader.conf"

export MTOOLS_SKIP_CHECK=1
mmd -i "$esp" ::/EFI ::/EFI/BOOT ::/loader ::/loader/entries ::/spectreos
mcopy -i "$esp" "$work/BOOTAA64.EFI" ::/EFI/BOOT/BOOTAA64.EFI
mcopy -i "$esp" "$work/loader.conf" ::/loader/loader.conf
mcopy -i "$esp" "$artifact/boot/loader/entries/spectreos.conf" ::/loader/entries/spectreos.conf
mcopy -i "$esp" "$artifact/boot/spectreos/vmlinuz" ::/spectreos/vmlinuz
mcopy -i "$esp" "$artifact/boot/spectreos/initrd" ::/spectreos/initrd
mcopy -i "$esp" "$artifact/boot/spectreos/sm7150-google-sunfish.dtb" ::/spectreos/sm7150-google-sunfish.dtb

echo "=== ESP CONTENTS ==="
mdir -i "$esp" -/ ::/

# Stream-assemble Android sparse image directly from GPT header + ESP + rootfs + GPT backup
# (avoids writing a 6+ GB userdata.raw copy and scanning 110+ GiB of zeroes in img2simg).
sparse="$work/userdata.sparse"
python3 - "$raw" "$esp" "$image" "$sparse" "$((0x1b65ffb000))" "$root_offset" <<'PYSPARSE'
import os, struct, sys

raw_path, esp_path, root_path, out_path = sys.argv[1:5]
total_bytes = int(sys.argv[5])
root_offset = int(sys.argv[6])
BLK = 4096
ESP_OFFSET = 2048 * BLK
assert total_bytes % BLK == 0
assert root_offset % BLK == 0
total_blocks = total_bytes // BLK

CHUNK_RAW = 0xCAC1
CHUNK_FILL = 0xCAC2
CHUNK_DONT_CARE = 0xCAC3
MAX_RAW_BLOCKS = 4096  # 16 MiB chunks so fastboot -S 64M splits cleanly
ZERO_BLK = b"\x00" * BLK

gpt_bak_size = 33 * BLK  # 128 entries (16 KiB) + backup GPT header + padding
gpt_bak_offset = total_bytes - gpt_bak_size
assert gpt_bak_offset % BLK == 0

with open(raw_path, "rb") as rf:
    gpt_primary = rf.read(ESP_OFFSET)
    rf.seek(gpt_bak_offset)
    gpt_backup = rf.read(gpt_bak_size)
assert len(gpt_primary) == ESP_OFFSET
assert len(gpt_backup) == gpt_bak_size

esp_size = os.path.getsize(esp_path)
root_size = os.path.getsize(root_path)
assert esp_size % BLK == 0
assert ESP_OFFSET + esp_size <= root_offset
assert root_offset + ((root_size + BLK - 1) // BLK) * BLK <= gpt_bak_offset

chunks_written = 0
blocks_written = 0

def write_fill(out, nblocks):
    global chunks_written, blocks_written
    if nblocks <= 0:
        return
    out.write(struct.pack("<2H2II", CHUNK_FILL, 0, nblocks, 16, 0))
    chunks_written += 1
    blocks_written += nblocks

def write_dont_care(out, nblocks):
    global chunks_written, blocks_written
    if nblocks <= 0:
        return
    out.write(struct.pack("<2H2I", CHUNK_DONT_CARE, 0, nblocks, 12))
    chunks_written += 1
    blocks_written += nblocks

def write_raw(out, data):
    global chunks_written, blocks_written
    if not data:
        return
    assert len(data) % BLK == 0
    nblocks = len(data) // BLK
    out.write(struct.pack("<2H2I", CHUNK_RAW, 0, nblocks, 12 + len(data)))
    out.write(data)
    chunks_written += 1
    blocks_written += nblocks

def stream_region(out, src_file, byte_len):
    """Emit RAW for non-zero 4K blocks and FILL(0) for zero runs."""
    raw_buf = bytearray()
    zero_run = 0
    rem = byte_len
    read_chunk = 1024 * BLK  # 4 MiB
    while rem > 0:
        data = src_file.read(min(read_chunk, rem))
        if not data:
            raise RuntimeError("Unexpected EOF while streaming image")
        rem -= len(data)
        if len(data) % BLK != 0:
            data += b"\x00" * (BLK - (len(data) % BLK))
        mv = memoryview(data)
        for off in range(0, len(data), BLK):
            blk = mv[off:off + BLK]
            if blk == ZERO_BLK:
                if raw_buf:
                    write_raw(out, raw_buf)
                    raw_buf.clear()
                zero_run += 1
            else:
                if zero_run:
                    write_fill(out, zero_run)
                    zero_run = 0
                raw_buf.extend(blk)
                if len(raw_buf) >= MAX_RAW_BLOCKS * BLK:
                    write_raw(out, raw_buf)
                    raw_buf.clear()
    if raw_buf:
        write_raw(out, raw_buf)
    if zero_run:
        write_fill(out, zero_run)

def stream_bytes(out, blob):
    raw_buf = bytearray()
    zero_run = 0
    mv = memoryview(blob)
    for off in range(0, len(blob), BLK):
        blk = mv[off:off + BLK]
        if blk == ZERO_BLK:
            if raw_buf:
                write_raw(out, raw_buf)
                raw_buf.clear()
            zero_run += 1
        else:
            if zero_run:
                write_fill(out, zero_run)
                zero_run = 0
            raw_buf.extend(blk)
            if len(raw_buf) >= MAX_RAW_BLOCKS * BLK:
                write_raw(out, raw_buf)
                raw_buf.clear()
    if raw_buf:
        write_raw(out, raw_buf)
    if zero_run:
        write_fill(out, zero_run)

with open(out_path, "wb") as out:
    # Placeholder 28-byte Android sparse header
    out.write(b"\x00" * 28)

    # 1. Primary GPT + padding up to LBA 2048
    stream_bytes(out, gpt_primary)

    # 2. FAT32 ESP at LBA 2048
    with open(esp_path, "rb") as ef:
        stream_region(out, ef, esp_size)

    # Gap between ESP end and root_offset (if any)
    gap_after_esp = (root_offset - (ESP_OFFSET + esp_size)) // BLK
    write_dont_care(out, gap_after_esp)

    # 3. NIXOS_SYSTEM ext4 rootfs at root_offset
    with open(root_path, "rb") as rf:
        stream_region(out, rf, root_size)

    # 4. Unused userdata tail up to backup GPT (skipped via DONT_CARE)
    root_blocks = (root_size + BLK - 1) // BLK
    tail_dont_care = (gpt_bak_offset // BLK) - (root_offset // BLK) - root_blocks
    write_dont_care(out, tail_dont_care)

    # 5. Relocated backup GPT at end of userdata
    stream_bytes(out, gpt_backup)

    assert blocks_written == total_blocks, f"block mismatch: {blocks_written} != {total_blocks}"
    out.seek(0)
    out.write(struct.pack("<I4H4I", 0xED26FF3A, 1, 0, 28, 12, BLK, total_blocks, chunks_written, 0))
PYSPARSE
rm -f "$raw" "$esp" "$work/BOOTAA64.EFI" "$work/loader.conf" "$work/hashes"

python3 - "$sparse" "$((0x1b65ffb000))" <<'PYVERIFY'
import os, struct, sys
with open(sys.argv[1], "rb") as stream:
    magic, major, minor, header, chunk_header, block, blocks, chunks, crc = struct.unpack(
        "<I4H4I", stream.read(28))
    if (magic, major, header, chunk_header, block) != (0xed26ff3a, 1, 28, 12, 4096):
        sys.exit("Unexpected Android sparse header")
    pos = skipped = 0
    for _ in range(chunks):
        kind, _, count, size = struct.unpack("<2H2I", stream.read(12))
        length = count * block
        expected = {0xcac1: length, 0xcac2: 4, 0xcac3: 0}.get(kind)
        if size - 12 != expected:
            sys.exit("Invalid Android sparse chunk")
        if kind == 0xcac3:
            skipped += length
        stream.seek(expected, 1)
        pos += length
    if (pos != int(sys.argv[2]) or pos != blocks * block or
            stream.tell() != os.fstat(stream.fileno()).st_size or skipped < 100 * 1024**3):
        sys.exit("Incomplete image or unused userdata would be written")
    print(f"Verified sparse image: {os.path.getsize(sys.argv[1]) / 1024**2:.1f} MiB ({skipped / 1024**3:.1f} GiB skipped)")
PYVERIFY

if "$prepare_only"; then
  echo "Offline fastboot sparse image assembled and verified: $sparse"
  exit 0
fi

if "$check_only"; then
  echo "Fastboot image preparation and device checks passed: $sparse"
  exit 0
fi

if ! "$auto_yes"; then
  echo "This replaces all userdata on Pixel 4a $serial, including its Linux root and EFI partition."
  read -r -p 'Type REPLACE PIXEL ROOT to flash: ' confirmation
  [[ $confirmation == 'REPLACE PIXEL ROOT' ]] || die "Cancelled."
fi

verify_target
"${fb[@]}" -S 64M flash userdata "$sparse"
"${fb[@]}" reboot
if ! "$keep_sparse"; then
  rm -f "$sparse"
fi
echo "Pixel 4a ($serial) flashed and rebooting into SpectreOS!"
