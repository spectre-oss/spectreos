set -euo pipefail
out=$1
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp"/{bin,dev,sys,proc,tmp,run}
install -m 755 "$(dirname "$out")/init" "$tmp/init"
install -m 755 "$2" "$tmp/bin/busybox"
python3 scripts/report.py >"$tmp/lab"
chmod 644 "$tmp/lab"
cd "$tmp"
for name in sh uname cat sleep dmesg insmod mount mkdir ln tr readlink grep tail; do ln -s busybox "bin/$name"; done
for file in init bin/busybox; do
    LC_ALL=C readelf -h "$file" | grep -q 'Machine:.*AArch64'
    if readelf -l "$file" | grep INTERP; then exit 1; fi
done
find . -exec touch -h -d @0 {} +
find . -print0 | LC_ALL=C sort -z | cpio --null -o --quiet --reproducible -H newc --owner=0:0 | gzip -n -1 >"$out.tmp"
mv "$out.tmp" "$out"
