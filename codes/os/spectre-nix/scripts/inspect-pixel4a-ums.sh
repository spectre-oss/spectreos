#!/usr/bin/env bash
# Read-only U-Boot USB Mass Storage boot diagnostic for Google Pixel 4a (sunfish).
# Opens /dev/sdX userdata strictly read-only (replaying ext4 journal only into a
# disposable RAM/dist copy-on-write snapshot) and saves the full report under
# dist/os/build/pixel-4a/ums-boot-report.txt.
set -euo pipefail
export LC_ALL=C

[[ $EUID == 0 ]] || { echo "Run with sudo: sudo bash $0" >&2; exit 1; }

port=$(cd "$(dirname "$0")/.." && pwd -P)
repo=$(cd "$port/../../.." && pwd -P)
out_dir="$repo/dist/os/build/pixel-4a"
mkdir -p "$out_dir"
report="$out_dir/ums-boot-report.txt"

disk=$(lsblk -dnpo NAME,MODEL | awk '$2 == "UMS" && $3 == "disk" && $4 == "0" { print $1; exit }')
[[ -n $disk ]] || { echo "Error: No U-Boot 'UMS disk 0' found." >&2; exit 1; }

partition=""
for ev in "/sys/class/block/${disk##*/}"/*/uevent; do
  if [[ -r $ev ]] && awk '$0=="DEVTYPE=partition"{p=1} $0=="PARTNAME=userdata"{u=1} END{exit !(p&&u)}' "$ev"; then
    dev=${ev%/uevent}
    partition="/dev/${dev##*/}"
    break
  fi
done
[[ -b $partition ]] || { echo "Error: userdata partition not found on $disk." >&2; exit 1; }

scratch=$(mktemp -d "$out_dir/ums-inspect.XXXXXXXX")
esp_mnt="$scratch/esp"
root_mnt="$scratch/root"
mkdir -p "$esp_mnt" "$root_mnt"
esp_loop=""
root_loop=""
cow_loop=""
snap_name=""

cleanup() {
  mountpoint -q "$root_mnt" && umount "$root_mnt" || true
  mountpoint -q "$esp_mnt" && umount "$esp_mnt" || true
  [[ -n $snap_name ]] && dmsetup remove "$snap_name" 2>/dev/null || true
  [[ -n $cow_loop ]] && losetup -d "$cow_loop" 2>/dev/null || true
  [[ -n $root_loop ]] && losetup -d "$root_loop" 2>/dev/null || true
  [[ -n $esp_loop ]] && losetup -d "$esp_loop" 2>/dev/null || true
  rm -rf "$scratch"
}
trap cleanup EXIT

{
  echo "=== UMS DISK & USERDATA ==="
  echo "disk=$disk partition=$partition size=$(blockdev --getsize64 "$partition")"
  sfdisk --sector-size 4096 -l "$partition" || true

  echo ""
  echo "=== NESTED ESP (LBA 2048, 122880 x 4096B) ==="
  esp_loop=$(losetup --find --show --read-only -b 4096 --offset $((2048 * 4096)) --sizelimit $((122880 * 4096)) "$partition")
  blkid -p "$esp_loop" || true
  fsck.fat -vn "$esp_loop" || true
  if mount -t vfat -o ro "$esp_loop" "$esp_mnt"; then
    find "$esp_mnt" -maxdepth 4 -ls || true
    for f in "$esp_mnt/loader/loader.conf" "$esp_mnt/loader/entries/"*.conf; do
      if [[ -f $f ]]; then
        echo "--- $f ---"
        cat "$f"
      fi
    done
    umount "$esp_mnt"
  fi

  echo ""
  echo "=== NESTED ROOTFS SUPERBLOCK (LBA 124928, 28604406 x 4096B) ==="
  root_loop=$(losetup --find --show --read-only --offset $((124928 * 4096)) --sizelimit $((28604406 * 4096)) "$partition")
  blkid -p "$root_loop" || true
  dumpe2fs -h "$root_loop" 2>&1 | grep -E 'volume name|Filesystem state|Block count|Block size|Last mount time|Last write time|Mount count|Last checked|Journal' || true

  echo ""
  echo "=== ROOTFS CONTENTS & JOURNAL (READ-ONLY SNAPSHOT) ==="
  truncate -s 256M "$scratch/cow.img"
  cow_loop=$(losetup --find --show "$scratch/cow.img")
  snap_name="sunfish-inspect-$$"
  dmsetup create "$snap_name" --table "0 $(blockdev --getsz "$root_loop") snapshot $root_loop $cow_loop N 8"
  journal_dev="/dev/mapper/$snap_name"
  rc=0
  e2fsck -p -E journal_only "$journal_dev" || rc=$?
  echo "journal replay rc=$rc"
  if mount -t ext4 -o ro,noload "$journal_dev" "$root_mnt"; then
    echo "--- top-level / ---"
    ls -la "$root_mnt" || true
    echo "--- system profile & /etc ---"
    ls -la "$root_mnt/nix/var/nix/profiles" "$root_mnt/etc/passwd" "$root_mnt/etc/group" 2>&1 || true
    echo "--- pstore ---"
    if [[ -d "$root_mnt/var/lib/systemd/pstore" ]]; then
      ls -lh "$root_mnt/var/lib/systemd/pstore" || true
      for rec in "$root_mnt/var/lib/systemd/pstore"/*; do
        [[ -f $rec ]] && { echo "--- $rec ---"; tail -c 16384 "$rec"; echo ""; }
      done
    else
      echo "(no /var/lib/systemd/pstore)"
    fi
    echo "--- journal boots ---"
    journalctl --root="$root_mnt" --list-boots --no-pager 2>&1 || true
    echo "--- last boot journal (tail 300) ---"
    journalctl --root="$root_mnt" -b 0 -n 300 --no-pager -o short-monotonic 2>&1 || true
    echo "--- previous boot journal (tail 150) ---"
    journalctl --root="$root_mnt" -b -1 -n 150 --no-pager -o short-monotonic 2>&1 || true
    umount "$root_mnt"
  fi
} > "$report" 2>&1

chmod 644 "$report"
if [[ -n ${SUDO_UID:-} && -n ${SUDO_GID:-} ]]; then
  chown "$SUDO_UID:$SUDO_GID" "$report"
fi

echo "Report saved to: $report"
grep -E '===|disk=|Filesystem state|Block count|Mount count|Last mount|volume name|journal replay|IDX|error|Error|fail|FAIL|Oops|panic|BUG|wisp' "$report" | head -n 60 || true
