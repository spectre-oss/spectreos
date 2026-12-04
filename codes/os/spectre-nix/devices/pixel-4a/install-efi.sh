set -euo pipefail

target=${1:?expected system toplevel}
[[ $target =~ ^/nix/store/([0-9a-df-np-sv-z]{32})-nixos-system-spectre-nix-p4a- ]] || exit 1
hash=${BASH_REMATCH[1]}
previous=$(readlink -e /run/booted-system)
[[ $previous =~ ^/nix/store/[0-9a-df-np-sv-z]{32}-nixos-system-spectre-nix-p4a- ]] || exit 1
[[ $(tr -d '\000' </sys/firmware/devicetree/base/model) == 'Google Pixel 4a' ]] || exit 1

disk=/dev/disk/by-partlabel/userdata
geometry=$(sfdisk --json "$disk" | jq -er '
  .partitiontable | select(.label == "gpt" and .unit == "sectors") |
  .sectorsize as $sector |
  [.partitions[] | select((.type | ascii_downcase) == "c12a7328-f81f-11d2-ba4b-00a0c93ec93b")] |
  select(length == 1) | .[0] | [(.start * $sector), (.size * $sector)] | @tsv')
read -r offset size <<< "$geometry"
[[ $offset -gt 0 && $size -gt 0 ]] || exit 1

exec 9>/run/spectre-sunfish-efi.lock
flock -x 9
work=$(mktemp -d /run/spectre-sunfish-efi.XXXXXXXX)
loop=
cleanup() {
  if mountpoint -q "$work"; then umount "$work" || return; fi
  if [[ -n $loop ]]; then losetup -d "$loop"; fi
  rmdir "$work"
}
trap cleanup EXIT
loop=$(losetup --find --show --offset "$offset" --sizelimit "$size" "$disk")
[[ $(blkid -p -s TYPE -o value "$loop") == vfat ]] || exit 1
mount -t vfat -o nosuid,nodev,noexec,umask=077 "$loop" "$work"
entries=$work/loader/entries
loader=$work/loader/loader.conf
[[ -s $work/EFI/BOOT/BOOTAA64.EFI && -s $loader && -d $entries ]] || exit 1

kernel=$(readlink -e "$target/kernel")
dtb=${kernel%/*}/dtbs/qcom/sm7150-google-sunfish.dtb
for source in "$kernel" "$target/initrd" "$dtb"; do test -s "$source"; done
parent=$work/spectreos
dest=$parent/$hash
stage=$(mktemp -d "$parent/.update.XXXXXXXX")
install -m 0644 "$kernel" "$stage/vmlinuz"
install -m 0644 "$dtb" "$stage/sm7150-google-sunfish.dtb"
install -m 0644 "$target/initrd" "$stage/initrd"
if [[ $SUNFISH_LOCAL_FIRMWARE == 1 ]]; then
  firmware=/var/lib/sunfish-firmware
  for name in a615_zap.mbn cdsp.mbn modem.mbn; do
    test -s "$firmware/qcom/sm7150/google/sunfish/$name"
  done
  length=$(stat -c %s "$stage/initrd")
  dd if=/dev/zero bs=1 count=$(( (4 - length % 4) % 4 )) status=none >> "$stage/initrd"
  (cd /; find var/lib/sunfish-firmware -print0 | sort -z | cpio --null -o -H newc --quiet | gzip -n) >> "$stage/initrd"
  cmp -n "$length" "$target/initrd" "$stage/initrd"
else
  cmp "$target/initrd" "$stage/initrd"
fi
cmp "$kernel" "$stage/vmlinuz"
cmp "$dtb" "$stage/sm7150-google-sunfish.dtb"
if [[ -d $dest ]]; then
  for file in vmlinuz initrd sm7150-google-sunfish.dtb; do cmp "$stage/$file" "$dest/$file"; done
  rm -r "$stage"
else
  mv -T "$stage" "$dest"
fi

legacy=$entries/spectreos.conf
fallback=$entries/spectreos-recovery.conf
if [[ -s $legacy && ! -e $fallback ]]; then
  awk -v generation="$previous" '
    /^title / { print "title SpectreOS recovery (previous boot)"; next }
    /^options / { print $0 " mobile-nixos.generation=" generation; found=1; next }
    { print }
    END { if (!found) exit 1 }
  ' "$legacy" > "$fallback.tmp"
  mv -T "$fallback.tmp" "$fallback"
fi
entry=spectreos-$hash.conf
printf 'title SpectreOS (Pixel 4a) %s\nlinux /spectreos/%s/vmlinuz\ninitrd /spectreos/%s/initrd\ndevicetree /spectreos/%s/sm7150-google-sunfish.dtb\noptions %s mobile-nixos.generation=%s\n' \
  "$hash" "$hash" "$hash" "$hash" "$SUNFISH_KERNEL_PARAMS" "$target" > "$entries/$entry.tmp"
mv -T "$entries/$entry.tmp" "$entries/$entry"
sync -f "$work"
awk -v entry="$entry" 'BEGIN { print "default " entry } !/^[[:space:]]*default([[:space:]]|$)/' "$loader" > "$loader.tmp"
mv -T "$loader.tmp" "$loader"
sync -f "$work"
