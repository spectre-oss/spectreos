#!/usr/bin/env bash
set -euo pipefail
out=$1
profile=${2:---ssh}
tools=$out
keys=$out/client
if [[ "$profile" == --touch || "$profile" == --serial ]]; then
    keys=$out/../client
    test -f "$keys/id_ed25519"
fi
mkdir -p -m 700 "$keys"
if [[ ! -e "$keys/id_ed25519" ]]; then
    ssh-keygen -q -t ed25519 -N '' -C sunfish-lab -f "$keys/id_ed25519"
fi
if [[ "$profile" == --touch || "$profile" == --serial ]]; then
    ssh-keygen -y -f "$keys/id_ed25519" | cmp - "$keys/authorized_keys"
else
    ssh-keygen -y -f "$keys/id_ed25519" >"$keys/authorized_keys"
fi
ssh-keygen -lf "$keys/authorized_keys"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp"/{bin,dev,etc,sys,proc,tmp,run}
mkdir -p -m 700 "$tmp/root/.ssh"
chmod 700 "$tmp/root"
install -m 600 "$keys/authorized_keys" "$tmp/root/.ssh/authorized_keys"
install -m 755 "$out/init" "$tmp/init"
if [[ "$profile" == --touch || "$profile" == --serial ]]; then
    install -m 755 "$out/present" "$out/labctl" "$tmp/bin/"
    tools=$out/..
fi
install -m 755 "$tools/busybox" "$tmp/bin/"
if [[ "$profile" == --serial ]]; then
    install -m 755 "$out"/{dropbearmulti,serial} "$tmp/bin/"
else
    install -m 755 "$tools/dropbearmulti" "$tmp/bin/"
fi
install -m 755 rootfs/start-ssh "$tmp/bin/"
install -m 755 "$tools/../lab-view" "$tmp/bin/"
install -m 644 "$tools/../Manrope-OFL.txt" "$tmp/etc/"
install -m 644 "$tools/dropbear-2026.91/LICENSE" "$tmp/etc/dropbear-license"
python3 scripts/report.py "$profile" >"$tmp/lab"
cd "$tmp"
printf 'root:x:0:0:Lab:/root:/bin/sh\n' >etc/passwd
echo root:x:0: >etc/group
echo /bin/sh >etc/shells
printf 'passwd: files\ngroup: files\nhosts: files\n' >etc/nsswitch.conf
for cmd in sh uname cat sleep dmesg insmod rmmod mount mkdir ln tr readlink grep tail ip ls id stty ps sha256sum; do ln -s busybox "bin/$cmd"; done
for cmd in dropbear dropbearkey; do ln -s dropbearmulti "bin/$cmd"; done
for file in init bin/busybox bin/dropbearmulti bin/lab-view; do
    LC_ALL=C readelf -h "$file" | grep -q 'Machine:.*AArch64'
    if readelf -l "$file" | grep INTERP; then exit 1; fi
done
find . -exec touch -h -d @0 {} +
find . -print0 | LC_ALL=C sort -z | cpio --null -o --quiet --reproducible -H newc --owner=0:0 | gzip -n -1 >"$out/lab.cpio.gz.tmp"
mv "$out/lab.cpio.gz.tmp" "$out/lab.cpio.gz"
