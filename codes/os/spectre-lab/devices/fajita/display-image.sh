#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
cd "$(dirname "$0")"
root=$(realpath ../../../../..)
lab="$root/dist/os/spectre-lab/fajita"
opts=()
kernel=$lab/kernel
case "${1:-}" in
    "") out="$lab/display" ;;
    --input) out="$lab/input"; opts=(-DINPUT_LAB) ;;
    --input-fs) out="$lab/input-fs"; opts=(-DINPUT_LAB) ;;
    --screen) out="$lab/screen"; opts=(-DSCREEN_LAB) ;;
    --wake)
        out="$lab/wake"
        kernel=$lab/wake-kernel
        (cd "$kernel"; sha256sum --quiet -c SHA256SUMS)
        cmp "$lab/kernel/.config" "$kernel/.config"
        opts=(-DINPUT_LAB)
        ;;
    --contacts|--screen-contacts)
        out="$lab/contacts"
        kernel=$lab/slider-kernel
        (cd "$kernel"; sha256sum --quiet -c SHA256SUMS)
        cmp "$lab/kernel/.config" "$kernel/.config"
        grep -q ' lab_contacts_show$' "$kernel/System.map"
        opts=(-DINPUT_LAB -DSLIDER_TRACE -DSLIDER_CONTACTS)
        if [[ $1 == --screen-contacts ]]; then
            out="$lab/screen-contacts"
            opts=(-DSCREEN_LAB -DSCREEN_SWITCH)
        fi
        ;;
    --slider) out="$lab/slider"; opts=(-DINPUT_LAB -DSLIDER_TRACE) ;;
    --power) out="$lab/power"; opts=(-DPOWER_LAB) ;;
    --sleep) out="$lab/sleep"; opts=(-DPOWER_LAB -DSLEEP_LAB) ;;
    --gpu) out="$lab/gpu"; opts=(-DGPU_LAB) ;;
    --prime) out="$lab/prime"; opts=(-DGPU_LAB -DPRIME_LAB) ;;
    *) exit 2 ;;
esac
mkdir -p "$out"
if [[ ${1:-} == --screen* ]]; then
    for mode in normal session; do
        flags=()
        if [[ $mode == session ]]; then flags=(-DFAJITA_SCREEN_SESSION); fi
        cc -Wall -Wextra -Werror "${flags[@]}" test_timer.c -o "$out/check-timer"
        "$out/check-timer"
    done
fi
if [[ ${1:-} == --contacts || ${1:-} == --slider ]]; then
    cc -Wall -Wextra -Werror -fsanitize=undefined -fno-sanitize-recover=all test_slider.c -o "$out/test-slider"
    "$out/test-slider"
fi
(cd "$lab"; sha256sum --quiet -c SHA256SUMS)
cmp inventory.sh <(gzip -dc "$lab/lab.cpio.gz" | cpio --quiet -i --to-stdout lab)
python3 check_config.py "$lab/kernel/.config"
"${PYTHON:-$root/dist/os/evidence/sunfish-20261212/venv/bin/python}" -B test_profile.py "$lab/fajita.dtb"
cc -Wall -Wextra -Werror -fsanitize=undefined test_display.c -o "$out/mock"
"$out/mock" > "$out/mock.log"
cc -Wall -Wextra -Werror -DPOWER_LAB -DPOWER_MOCK -fsanitize=undefined test_display.c -o "$out/mock-power"
"$out/mock-power" > "$out/mock-power.log"
if [[ -n ${opts[*]} ]]; then
    cc -Wall -Wextra -Werror -fsanitize=undefined -fno-sanitize-recover=all test_input.c -o "$out/test-input"
    "$out/test-input"
fi
cc -Wall -Wextra -Werror "${opts[@]}" card.c $(pkg-config --cflags --libs cairo freetype2) -lm -o "$out/card"
aarch64-linux-gnu-gcc -Wall -Wextra -Werror -Os -static -s "${opts[@]}" display.c -o "$out/display-test"
cd "$out"
for frame in A B; do
    ./card "$root/codes/utils/spectre-installer/assets/fonts/Manrope-Bold.ttf" "$frame" >"$frame.raw"
    test "$(stat -c %s "$frame.raw")" = 10108800
done
if cmp -s A.raw B.raw; then exit 1; fi
tmp=$(mktemp -d "$out/build.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/tree" "$tmp/check"
cd "$tmp/tree"
gzip -dc "$lab/lab.cpio.gz" | cpio --quiet -id --no-absolute-filenames
install -m 755 "$out/display-test" bin/display-test
cp "$out"/{A,B}.raw .
# Start only after the board and storage checks. Keep USB capture independent.
if [[ ${1:-} == --screen* ]]; then
    aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s -DFAJITA_SCREEN_SESSION \
        "$root"/codes/os/spectre-lab/common/init/{init,drm}.c -o init
    sed -i '/^# Keep observing/,$d; s/FAJITA-LAB-01/FAJITA-SCREEN-01/' lab
    echo 'exec /bin/display-test > /dev/kmsg 2>&1' >>lab
    grep -Fx 'exec /bin/display-test > /dev/kmsg 2>&1' lab
else
sed -i '/^mount -t configfs/i /bin/display-test > /dev/kmsg 2>\&1 \&' lab
grep -Fx '/bin/display-test > /dev/kmsg 2>&1 &' lab
fi
if [[ ${1:-} == --contacts || ${1:-} == --slider || ${1:-} == --screen* || ${1:-} == --wake || ${1:-} == --input-fs || ${1:-} == --power || ${1:-} == --sleep || ${1:-} == --gpu || ${1:-} == --prime ]]; then
    sed -i '/^echo 0x0104/a echo full-speed > "$g/max_speed"' lab
    grep -Fx 'echo full-speed > "$g/max_speed"' lab
fi
sh -n lab
find . -exec touch -h -d @0 {} +
find . -print0 | LC_ALL=C sort -z | cpio --null -o --quiet --reproducible -H newc --owner=0:0 | gzip -n -1 >"$tmp/display.cpio.gz"
cd "$tmp"
cat "$kernel/arch/arm64/boot/Image.gz" "$lab/fajita.dtb" > Image.gz-dtb
mkbootimg --header_version 1 --base 0 --pagesize 4096 --kernel Image.gz-dtb \
    --ramdisk display.cpio.gz --cmdline 'console=tty0 rdinit=/init panic=12 loglevel=5' --output boot.img
test "$(stat -c %s boot.img)" -lt 67108864
unpack_bootimg --boot_img boot.img --out unpacked
cmp Image.gz-dtb unpacked/kernel
cmp display.cpio.gz unpacked/ramdisk
(cd check; gzip -dc ../unpacked/ramdisk | cpio --quiet -id --no-absolute-filenames)
diff --no-dereference -qr tree check
cmp "$out/display-test" check/bin/display-test
test "$(find check -type f | wc -l)" = 7
mv boot.img display.cpio.gz "$out/"
cd "$out"
sha256sum boot.img display.cpio.gz A.raw B.raw display-test > SHA256SUMS
sha256sum -c SHA256SUMS
head -1 SHA256SUMS
