#!/usr/bin/env bash
# Rapid rootless host debug loop for Google Pixel 4a (sunfish) Debug builds.
#
# Uses SpectreOS's Rust USB Mass Storage rescue drive (SPECTRE_DBG, 18d1:d002)
# mounted rootlessly via `udisksctl` + live USB NCM logstream (18d1:d001) so
# every edit -> rebuild -> push -> reboot -> log-pull cycle takes ~15 seconds
# without 6-minute fastboot userdata flashes or screen photos.
#
# Subcommands:
#   status                         Show connected Pixel 4a USB mode (fastboot / NCM / Rescue UMS)
#   pull                           Mount SPECTRE_DBG rootlessly and archive all crash/boot logs
#   push [--initrd-only|--all] [run-dir]
#                                  Stage boot files into SPECTRE_DBG/KERNEL/ and trigger swap-and-reboot
#   ums-push [--conf <file>] [--vmlinuz <file>] [--initrd <file>] [--dtb <file>] [--all [run-dir]]
#                                  Update nested FAT32 ESP directly via U-Boot UMS (0000:0000; run with sudo)
#   cmd <action>                   Write action to SPECTRE_DBG/CMD.TXT (reboot-phone, reboot-fastboot, etc.)
#   rebuild-initrd                 Fast (~10s) debug initrd rebuild + mruby 2.1.2 verification
#   watch [timeout_sec]            Watch live UDP/TCP logs on USB NCM and auto-pull when SPECTRE_DBG arrives
#   cycle [timeout_sec]            rebuild-initrd -> push --initrd-only -> watch
set -euo pipefail
export LC_ALL=C

port=$(cd "$(dirname "$0")/.." && pwd -P)
repo=$(cd "$port/../../.." && pwd -P)
build_dir=${SPECTRE_OS_BUILD_DIR:-$repo/dist/os/build}
log_root=${SPECTRE_OS_LOG_DIR:-$repo/dist/os/logs/pixel-4a}
store=${NIX_STORE_ROOT:-$port/../nix-store}
fw=${PIXEL_4A_FIRMWARE:-$build_dir/pixel-4a/firmware}

die() { echo "Error: $*" >&2; exit 1; }

find_spectre_dbg_dev() {
  if [[ -e /dev/disk/by-label/SPECTRE_DBG ]]; then
    readlink -f /dev/disk/by-label/SPECTRE_DBG
    return 0
  fi
  local dev
  dev=$(lsblk -prno NAME,LABEL 2>/dev/null | awk '$2 == "SPECTRE_DBG" { print $1; exit }')
  if [[ -n "$dev" ]]; then
    printf '%s\n' "$dev"
    return 0
  fi
  return 1
}

mount_spectre_dbg() {
  local dev mnt
  dev=$(find_spectre_dbg_dev) || die "SPECTRE_DBG rescue drive not found (connect phone in Rust UMS rescue mode 18d1:d002)."
  mnt=$(findmnt -rn -o TARGET "$dev" 2>/dev/null | head -n 1 || true)
  if [[ -z "$mnt" ]]; then
    udisksctl mount --no-user-interaction -b "$dev" >/dev/null
    mnt=$(findmnt -rn -o TARGET "$dev" 2>/dev/null | head -n 1 || true)
  fi
  [[ -n "$mnt" && -d "$mnt" ]] || die "Failed to mount $dev via udisksctl."
  printf '%s\t%s\n' "$dev" "$mnt"
}

unmount_spectre_dbg() {
  local dev=$1
  sync
  udisksctl unmount --no-user-interaction -b "$dev" >/dev/null 2>&1 || true
}

cmd_status() {
  echo "=== USB (Google/Pixel) ==="
  lsusb | grep -iE '18d1|google|0000:0000|spectre' || echo "  (none)"
  echo "=== Fastboot ==="
  fastboot devices || true
  echo "=== Rescue UMS (SPECTRE_DBG) ==="
  if dev=$(find_spectre_dbg_dev); then
    mnt=$(findmnt -rn -o TARGET "$dev" 2>/dev/null | head -n 1 || true)
    echo "  dev=$dev mount=${mnt:-(unmounted)}"
  else
    echo "  (not present)"
  fi
  echo "=== USB NCM interfaces ==="
  ip -br addr | grep -E 'enp0s|usb|172\.16\.42' || true
}

cmd_pull() {
  local info dev mnt ts outdir
  info=$(mount_spectre_dbg)
  dev=${info%%$'\t'*}
  mnt=${info#*$'\t'}
  ts=$(date +%Y%m%d-%H%M%S)
  outdir="$log_root/$ts"
  mkdir -p "$outdir"

  for f in BOOTRPT.TXT PSTORE.LOG DMESG.LOG STAGE1.LOG STAGE2.LOG README.TXT CMD.TXT; do
    if [[ -f "$mnt/$f" ]]; then
      cp -f "$mnt/$f" "$outdir/$f"
    fi
  done
  ln -sfn "$ts" "$log_root/latest"

  echo "Saved rescue logs from $dev ($mnt) -> $outdir"
  echo "=== BOOTRPT.TXT (first 30 lines) ==="
  head -n 30 "$outdir/BOOTRPT.TXT" 2>/dev/null || true
  echo "=== PSTORE.LOG (last 35 lines) ==="
  tail -n 35 "$outdir/PSTORE.LOG" 2>/dev/null || true
  echo "=== STAGE1.LOG (last 30 lines) ==="
  tail -n 30 "$outdir/STAGE1.LOG" 2>/dev/null || true
}

cmd_push() {
  local mode="initrd"
  local run_dir=""
  while (( $# > 0 )); do
    case "$1" in
      --initrd-only) mode="initrd" ;;
      --all) mode="all" ;;
      *) run_dir="$1" ;;
    esac
    shift
  done
  run_dir=${run_dir:-$build_dir/pixel-4a/runs/latest-debug}
  run_dir=$(realpath -e "$run_dir")

  [[ -s "$run_dir/boot/spectreos/initrd" ]] || die "Missing $run_dir/boot/spectreos/initrd"

  local info dev mnt
  info=$(mount_spectre_dbg)
  dev=${info%%$'\t'*}
  mnt=${info#*$'\t'}

  mkdir -p "$mnt/KERNEL"
  rm -f "$mnt/KERNEL/"* "$mnt/SWAPBOOT.CMD" "$mnt/SWAPKERN.CMD" "$mnt/REBOOT.CMD" "$mnt/FASTBOOT.CMD"

  echo "Staging INITRD ($(du -h "$run_dir/boot/spectreos/initrd" | awk '{print $1}')) -> $mnt/KERNEL/INITRD"
  cp -f "$run_dir/boot/spectreos/initrd" "$mnt/KERNEL/INITRD"

  if [[ "$mode" == "all" ]]; then
    for pair in \
      "boot/spectreos/vmlinuz:VMLINUZ" \
      "boot/spectreos/sm7150-google-sunfish.dtb:DTB" \
      "boot/loader/entries/spectreos.conf:SPECTRE.CNF"; do
      src="${pair%%:*}"
      dst="${pair#*:}"
      [[ -s "$run_dir/$src" ]] || die "Missing $run_dir/$src"
      echo "Staging $dst ($(du -h "$run_dir/$src" | awk '{print $1}')) -> $mnt/KERNEL/$dst"
      cp -f "$run_dir/$src" "$mnt/KERNEL/$dst"
    done
  fi

  sync
  printf 'swap-and-reboot\n' > "$mnt/CMD.TXT"
  touch "$mnt/SWAPBOOT.CMD"
  unmount_spectre_dbg "$dev"
  echo "Triggered swap-and-reboot on $dev! Phone is updating ESP and rebooting..."
}

cmd_action() {
  local action=${1:-}
  [[ -n "$action" ]] || die "Usage: $0 cmd <reboot-phone|reboot-fastboot|reboot-recovery|poweroff|swap-kernel|swap-and-reboot|expose-raw-ufs>"
  local info dev mnt
  info=$(mount_spectre_dbg)
  dev=${info%%$'\t'*}
  mnt=${info#*$'\t'}
  printf '%s\n' "$action" > "$mnt/CMD.TXT"
  unmount_spectre_dbg "$dev"
  echo "Sent '$action' to $dev."
}

cmd_rebuild_initrd() {
  local run tmp initrd_drv initrd_file mruby interp rpath gcclib libpath debug_rb nested_rb wrapper
  run=$(realpath -e "$build_dir/pixel-4a/runs/latest-debug")
  tmp=$(mktemp -d "$build_dir/pixel-4a/initrd-fast.XXXXXX")
  trap 'rm -rf "$tmp"' RETURN

  mkdir -p "$tmp/rescue-src"
  rsync -a --exclude=target --exclude=.git "$repo/codes/utils/spectre-boot-rescue/" "$tmp/rescue-src/"

  echo "=== Building Pixel 4a debug initrd ==="
  initrd_drv=$(nix-build --store "$store" --option build-users-group "" --no-out-link \
    "$port" \
    --argstr device pixel-4a \
    --argstr firmwarePath "$fw" \
    --argstr buildMode debug \
    --argstr bootRescueSrc "$tmp/rescue-src" \
    -A config.system.build.initialRamdisk)
  initrd_file="$store$initrd_drv/initrd"
  [[ -s "$initrd_file" ]] || die "Built initrd missing at $initrd_file"

  echo "=== Verifying stage-1 wrapper & Ruby hooks in mruby 2.1.2 ==="
  mkdir -p "$tmp/extract"
  zcat "$initrd_file" | (cd "$tmp/extract" && cpio -idmu --quiet \
    'nix/store/*-spectre-boot-debug-stage1.rb' \
    'nix/store/*-sunfish-nested-root.rb' \
    'nix/store/*-init-wrapper')
  debug_rb=$(ls "$tmp"/extract/nix/store/*-spectre-boot-debug-stage1.rb)
  nested_rb=$(ls "$tmp"/extract/nix/store/*-sunfish-nested-root.rb)
  wrapper=$(ls "$tmp"/extract/nix/store/*-init-wrapper)
  sh -n "$wrapper"

  mruby=$(ls "$store"/nix/store/*-mruby-2.1.2/bin/mruby | head -n 1)
  interp=$(readelf -l "$mruby" | sed -n 's|.*interpreter: \(/.*\)\]|\1|p' | head -n 1)
  rpath=$(readelf -d "$mruby" | sed -n 's|.*RUNPATH.*\[\(.*\)\]|\1|p' | head -n 1)
  libpath=""
  IFS=: read -r -a parts <<< "$rpath"
  for p in "${parts[@]}"; do [[ -n "$p" ]] && libpath="${libpath:+$libpath:}$store$p"; done
  gcclib=$(ls -d "$store"/nix/store/*-gcc-*-lib/lib | grep -v aarch64 | head -n 1)
  libpath="${libpath:+$libpath:}$(dirname "$store$interp"):$gcclib:/usr/lib"

  cat > "$tmp/harness.rb" <<'RUBY'
class Dir; def self.glob(p); []; end; end
module FileUtils; def self.mkdir_p(p); end; end
module Process; CLOCK_MONOTONIC = 1; end
class Logger; def info(m); end; def warn(m); end; def error(m); end; def fatal(m); end; def debug(m); end; end
$logger = Logger.new
module Progress; def self.kill; end; end
module System
  @cmds = []
  def self.cmds; @cmds; end
  def self.run(*a); @cmds << a; true; end
  def self.spawn(*a); @cmds << (["SPAWN"] + a); 999; end
  def self.which(x); "/bin/#{x}"; end
  def self.exec(*a); raise "EXEC:#{a.inspect}"; end
  def self.failure(code, title, msg="", **kw); raise "FAIL:#{code}:#{title}"; end
  def self._flush_outputs; end
end
module Hal
  module Recovery
    extend self
    def wants_recovery?; false; end
  end
end
module Evdev; def self.keys_held(k); false; end; end
class Task
  def name; self.class.name; end
  def dependencies_fulfilled?; true; end
  def add_dependency(*a); end
  def _try_run_task; @ran = true; run; end
end
class SingletonTask < Task
  def self.instance; @inst ||= new; end
end
module Targets
  class T; def add_dependency(*a); end; end
  def self.[](k); @t ||= {}; @t[k] ||= T.new; end
end
module Tasks
  class Splash < SingletonTask; def run; end; end
  class SetupGadgetMode < SingletonTask; def run; end; end
  class UDev < SingletonTask
    def udevd; System.run("systemd-udevd", "--daemon"); end
    def udevadm(*a); System.run("udevadm", *a); end
    def run; raise "unoverridden"; end
  end
end
def sleep(n); end
RUBY
  cat "$nested_rb" >> "$tmp/harness.rb"
  cat "$debug_rb" >> "$tmp/harness.rb"
  cat >> "$tmp/harness.rb" <<'RUBY'
raise "Hal::Recovery failed" if Hal::Recovery.wants_recovery?
Tasks::SetupGadgetMode.instance._try_run_task
Tasks::UDev.instance._try_run_task
puts "MRUBY_VERIFY_OK cmds=#{System.cmds.length}"
RUBY

  "$store$interp" --library-path "$libpath" "$mruby" "$tmp/harness.rb"
  cp -f "$initrd_file" "$run/boot/spectreos/initrd"
  ln -sfn "$initrd_drv" "$run/initrd-result"
  echo "Updated $run/boot/spectreos/initrd ($(du -h "$run/boot/spectreos/initrd" | awk '{print $1}'))"
}

cmd_watch() {
  local timeout=${1:-180}
  local ts live_log
  ts=$(date +%Y%m%d-%H%M%S)
  mkdir -p "$log_root"
  live_log="$log_root/live-${ts}.log"
  echo "Watching Pixel 4a USB for ${timeout}s (live log -> $live_log)..."

  python3 - "$timeout" "$live_log" <<'PYWATCH'
import os, select, socket, subprocess, sys, time

timeout = float(sys.argv[1])
log_path = sys.argv[2]
deadline = time.monotonic() + timeout

udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
udp.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
try:
    udp.bind(("0.0.0.0", 5555))
    udp.setblocking(False)
except OSError:
    udp.close()
    udp = None

last_usb = ""
tcp_sock = None
seen_dbg = False

with open(log_path, "a", buffering=1) as lf:
    while time.monotonic() < deadline:
        # Drain live UDP kmsg packets
        if udp is not None:
            r, _, _ = select.select([udp], [], [], 0.25)
            if r:
                try:
                    data, addr = udp.recvfrom(8192)
                    text = data.decode("utf-8", "replace")
                    lf.write(text)
                    sys.stdout.write(text)
                    sys.stdout.flush()
                except OSError:
                    pass
        else:
            time.sleep(0.25)

        # Drain TCP kmsg stream if connected
        if tcp_sock is not None:
            try:
                data = tcp_sock.recv(8192)
                if data:
                    text = data.decode("utf-8", "replace")
                    lf.write(text)
                    sys.stdout.write(text)
                    sys.stdout.flush()
                else:
                    tcp_sock.close()
                    tcp_sock = None
            except BlockingIOError:
                pass
            except OSError:
                tcp_sock.close()
                tcp_sock = None

        # Check Rescue UMS drive
        if os.path.exists("/dev/disk/by-label/SPECTRE_DBG"):
            print("\n[watch] Detected SPECTRE_DBG Rescue UMS (18d1:d002)!")
            seen_dbg = True
            break

        # Check USB ID changes
        try:
            out = subprocess.check_output(["lsusb"], text=True)
            matches = [l.strip() for l in out.splitlines() if "18d1:" in l or "0000:0000" in l]
            cur = " | ".join(matches)
        except Exception:
            cur = ""

        if cur != last_usb:
            print(f"[watch t+{timeout - max(0.0, deadline - time.monotonic()):.1f}s] USB: {cur or '(disconnected)'}", flush=True)
            last_usb = cur

        # If NCM gadget 18d1:d001 is present and TCP not connected, try connecting to logstream
        if "18d1:d001" in cur and tcp_sock is None:
            try:
                s = socket.create_connection(("172.16.42.1", 5555), timeout=0.3)
                s.setblocking(False)
                tcp_sock = s
                print("[watch] Connected to live TCP kmsg stream 172.16.42.1:5555!", flush=True)
            except OSError:
                pass

        if "18d1:4ee0" in cur:
            print("[watch] Pixel 4a entered fastboot (18d1:4ee0).", flush=True)
            break

sys.exit(0 if seen_dbg else 10)
PYWATCH
  rc=$?
  if [[ $rc -eq 0 ]]; then
    cmd_pull
  elif [[ $rc -eq 10 ]]; then
    echo "Watch finished without SPECTRE_DBG; check $live_log or run '$0 status'."
  else
    return "$rc"
  fi
}

cmd_ums_push() {
  local conf_file="" vmlinuz_file="" initrd_file="" dtb_file="" run_dir=""
  while (( $# > 0 )); do
    case "$1" in
      --conf) conf_file=$2; shift 2 ;;
      --vmlinuz) vmlinuz_file=$2; shift 2 ;;
      --initrd) initrd_file=$2; shift 2 ;;
      --dtb) dtb_file=$2; shift 2 ;;
      --all)
        shift
        if (( $# > 0 )) && [[ "$1" != --* ]]; then
          run_dir=$1; shift
        else
          run_dir="$build_dir/pixel-4a/runs/latest-debug"
        fi
        run_dir=$(realpath -e "$run_dir")
        conf_file="$run_dir/boot/loader/entries/spectreos.conf"
        vmlinuz_file="$run_dir/boot/spectreos/vmlinuz"
        initrd_file="$run_dir/boot/spectreos/initrd"
        dtb_file="$run_dir/boot/spectreos/sm7150-google-sunfish.dtb"
        ;;
      *) die "Unknown ums-push argument: $1" ;;
    esac
  done
  [[ -n "$conf_file$vmlinuz_file$initrd_file$dtb_file" ]] || die "Specify at least one of --conf, --vmlinuz, --initrd, --dtb, or --all"
  [[ $EUID -eq 0 ]] || die "ums-push accesses U-Boot UMS raw userdata; run with sudo."

  local ufs="" n userdata=""
  for n in /dev/sd[a-z]; do
    [[ -b "$n" ]] || continue
    if lsblk -dn -o MODEL "$n" 2>/dev/null | grep -q 'UMS disk'; then
      ufs=$n
      break
    fi
  done
  [[ -n "$ufs" ]] || die "U-Boot UMS disk ('UMS disk 0') not found."
  userdata=$(lsblk -prno NAME,PARTLABEL "$ufs" 2>/dev/null | awk '$2 == "userdata" { print $1; exit }')
  [[ -n "$userdata" && -b "$userdata" ]] || userdata="${ufs}15"
  [[ -b "$userdata" ]] || die "Missing userdata partition on $ufs"

  local esp_off=$((2048 * 4096))
  local esp_sz=$((122880 * 4096))
  local loop mnt
  mnt=$(mktemp -d /tmp/spectre-ums-esp.XXXXXX)
  loop=$(losetup -f --show -b 4096 -o "$esp_off" --sizelimit "$esp_sz" "$userdata")
  cleanup_ums() {
    sync || true
    umount "$mnt" 2>/dev/null || true
    losetup -d "$loop" 2>/dev/null || true
    rmdir "$mnt" 2>/dev/null || true
  }
  trap cleanup_ums RETURN

  mount -t vfat "$loop" "$mnt"
  mkdir -p "$mnt/spectreos" "$mnt/loader/entries"
  [[ -n "$conf_file" ]] && { cp -f "$conf_file" "$mnt/loader/entries/spectreos.conf"; echo "Updated /loader/entries/spectreos.conf"; }
  [[ -n "$vmlinuz_file" ]] && { cp -f "$vmlinuz_file" "$mnt/spectreos/vmlinuz"; echo "Updated /spectreos/vmlinuz"; }
  [[ -n "$initrd_file" ]] && { cp -f "$initrd_file" "$mnt/spectreos/initrd"; echo "Updated /spectreos/initrd"; }
  [[ -n "$dtb_file" ]] && { cp -f "$dtb_file" "$mnt/spectreos/sm7150-google-sunfish.dtb"; echo "Updated /spectreos/sm7150-google-sunfish.dtb"; }
  echo "=== Active /loader/entries/spectreos.conf ==="
  cat "$mnt/loader/entries/spectreos.conf"
  sync
  echo "ESP updated cleanly on $userdata (U-Boot UMS $ufs). Exit UMS and select Boot on the phone."
}

# Write a freshly built NIXOS_SYSTEM rootfs.img into the nested root partition
# (userdata LBA 124928 x 4096 B) over U-Boot UMS, grow it to fill the partition,
# then refresh the ESP boot files from the same run. Replaces the whole rootfs.
cmd_ums_install() {
  local run_dir=${1:-$build_dir/pixel-4a/runs/latest-debug}
  run_dir=$(realpath -e "$run_dir")
  [[ $EUID -eq 0 ]] || die "ums-install writes U-Boot UMS raw userdata; run with sudo."
  local img
  img=$(realpath -e "$run_dir/rootfs.img") || die "Missing $run_dir/rootfs.img"
  [[ -f "$run_dir/image-ready" ]] || die "$run_dir is not a finished build (no image-ready)."
  blkid -o value -s LABEL "$img" | grep -qx NIXOS_SYSTEM || die "$img is not the NIXOS_SYSTEM ext4 image."

  local ufs="" n userdata=""
  for n in /dev/sd[a-z]; do
    [[ -b "$n" ]] || continue
    if lsblk -dn -o MODEL "$n" 2>/dev/null | grep -q 'UMS disk'; then ufs=$n; break; fi
  done
  [[ -n "$ufs" ]] || die "U-Boot UMS disk ('UMS disk 0') not found."
  userdata=$(lsblk -prno NAME,PARTLABEL "$ufs" 2>/dev/null | awk '$2 == "userdata" { print $1; exit }')
  [[ -n "$userdata" && -b "$userdata" ]] || userdata="${ufs}15"
  [[ -b "$userdata" ]] || die "Missing userdata partition on $ufs"

  local root_off=$((124928 * 4096)) root_sz=$((28604406 * 4096))
  local img_sz part_sz
  img_sz=$(stat -c %s "$img")
  part_sz=$(blockdev --getsize64 "$userdata")
  (( img_sz <= root_sz )) || die "rootfs.img ($img_sz B) larger than nested root partition ($root_sz B)."
  (( root_off + root_sz <= part_sz )) || die "Nested root partition exceeds $userdata size."
  grep -q "^$userdata " /proc/mounts && die "$userdata is mounted; unmount it first."

  echo "Writing $(numfmt --to=iec "$img_sz") rootfs.img -> $userdata @ offset $root_off ..."
  dd if="$img" of="$userdata" bs=4M seek="$root_off" oflag=seek_bytes conv=fsync status=progress
  sync

  local loop
  loop=$(losetup -f --show -b 4096 -o "$root_off" --sizelimit "$root_sz" "$userdata")
  e2fsck -fy "$loop" || [[ $? -le 1 ]] || { losetup -d "$loop"; die "e2fsck failed on new rootfs."; }
  resize2fs "$loop"
  sync
  losetup -d "$loop"
  echo "Rootfs installed and grown to fill the nested root partition."

  cmd_ums_push --all "$run_dir"
}

sub=${1:-status}
shift || true
case "$sub" in
  status) cmd_status "$@" ;;
  pull) cmd_pull "$@" ;;
  push) cmd_push "$@" ;;
  ums-push) cmd_ums_push "$@" ;;
  ums-install) cmd_ums_install "$@" ;;
  cmd) cmd_action "$@" ;;
  rebuild-initrd) cmd_rebuild_initrd "$@" ;;
  watch) cmd_watch "$@" ;;
  cycle)
    cmd_rebuild_initrd
    cmd_push --initrd-only
    cmd_watch "${1:-180}"
    ;;
  *)
    echo "Usage: $0 {status|pull|push|ums-push|ums-install|cmd|rebuild-initrd|watch|cycle}" >&2
    exit 2
    ;;
esac
