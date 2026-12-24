set -euo pipefail
out=$1
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
gzip -dc "$out/lab.cpio.gz" | (cd "$tmp"; cpio -id --quiet)
cmp "$tmp/init" "$out/init"
python3 scripts/report.py | cmp "$tmp/lab" -
sh -n "$tmp/lab"
test -x "$tmp/init"
test -x "$tmp/bin/sh"
test "$(find "$tmp" -type f | wc -l)" = 3
sha256sum "$out/lab.cpio.gz" "$tmp/bin/busybox"
cc -Wall -Wextra -Werror tests/drm.c -o "$tmp/drm"
python3 tests/report.py "$tmp/drm"
