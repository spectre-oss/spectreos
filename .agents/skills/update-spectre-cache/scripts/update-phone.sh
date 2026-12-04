#!/usr/bin/env bash
# Check or apply a signed SpectreOS OTA update from https://cache.spectre.foo on a phone over SSH.
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: update-phone.sh [OPTIONS]

Check or apply a signed Nix delta OTA update from https://cache.spectre.foo on a
connected SpectreOS phone (Pixel 4a or Poco F1) over USB or Wi-Fi SSH.

Options:
  --host USER@ADDR        SSH destination (default: spectre@172.16.42.1)
  --identity KEY_PATH     SSH private key (auto-detects ~/Keys/pixel-4a, ~/Keys/poco-f1, ~/.ssh/id_ed25519)
  --channel CHANNEL       Channel slug: p4a-stable, p4a-nightly, f1-stable, f1-nightly
                          (auto-detected from phone hostname if omitted)
  --toplevel STORE_PATH   Install an explicit /nix/store/... toplevel instead of reading a channel
  --mode MODE             Activation mode: boot (default), switch, or download-only
  --restart-wisp          With --mode switch, also restart wisp.service (wisp has restartIfChanged=false)
  --reboot                Reboot the phone after activation succeeds (never automatic without this flag)
  --check-only            Inspect phone state and channel manifest without downloading or switching
  --cache-url URL         Override cache URL (default: https://cache.spectre.foo)
  -h, --help              Show this help
EOF
}

host="spectre@172.16.42.1"
identity=""
channel=""
toplevel=""
mode="boot"
restart_wisp=false
do_reboot=false
check_only=false
cache_url="https://cache.spectre.foo"
pubkey="cache.spectre.foo-1:PhuFc3DCSqr3OIFfgFxamCpBPgL5akHlBk+o0xpbm18="

while (( $# > 0 )); do
  case "$1" in
    --host) host=${2:?Missing value for --host}; shift 2 ;;
    --identity) identity=${2:?Missing value for --identity}; shift 2 ;;
    --channel) channel=${2:?Missing value for --channel}; shift 2 ;;
    --toplevel) toplevel=${2:?Missing value for --toplevel}; shift 2 ;;
    --mode) mode=${2:?Missing value for --mode}; shift 2 ;;
    --restart-wisp) restart_wisp=true; shift ;;
    --reboot) do_reboot=true; shift ;;
    --check-only) check_only=true; shift ;;
    --cache-url) cache_url=${2:?Missing value for --cache-url}; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage >&2; exit 2 ;;
  esac
done

case "$mode" in
  boot|switch|download-only) ;;
  *) echo "Error: --mode must be boot, switch, or download-only" >&2; exit 2 ;;
esac
cache_url=${cache_url%/}

ssh_opts=(-o ConnectTimeout=10 -o ServerAliveInterval=15)
if [[ -n "$identity" ]]; then
  ssh_opts+=(-i "$identity" -o IdentitiesOnly=yes)
else
  # Pick matching phone key automatically when present.
  if [[ "$channel" == f1-* && -r "$HOME/Keys/poco-f1" ]]; then
    ssh_opts+=(-i "$HOME/Keys/poco-f1")
  elif [[ "$channel" == p4a-* && -r "$HOME/Keys/pixel-4a" ]]; then
    ssh_opts+=(-i "$HOME/Keys/pixel-4a")
  else
    for candidate in "$HOME/Keys/pixel-4a" "$HOME/Keys/poco-f1" "$HOME/.ssh/id_ed25519"; do
      if [[ -r "$candidate" ]]; then
        ssh_opts+=(-i "$candidate")
      fi
    done
  fi
fi

run_ssh() {
  ssh "${ssh_opts[@]}" "$host" "$@"
}

echo "=== Probing phone at $host ==="
probe=$(run_ssh 'bash -s' <<'REMOTE'
set -euo pipefail
echo "HOSTNAME=$(hostname)"
echo "CURRENT=$(readlink -f /run/current-system 2>/dev/null || echo unknown)"
echo "PROFILE=$(readlink -f /nix/var/nix/profiles/system 2>/dev/null || echo unknown)"
echo "KERNEL=$(uname -r)"
if [ -x /home/spectre/run-wisp.override.sh ]; then
  echo "WISP_OVERRIDE=yes"
else
  echo "WISP_OVERRIDE=no"
fi
if [ -r /etc/nix/nix.conf ] && grep -Eq '^[[:space:]]*(extra-)?substituters[[:space:]]*=.*cache\.spectre\.foo' /etc/nix/nix.conf \
   && grep -Eq '^[[:space:]]*(extra-)?trusted-public-keys[[:space:]]*=.*cache\.spectre\.foo-1:' /etc/nix/nix.conf; then
  echo "TRUSTS_CACHE=yes"
else
  echo "TRUSTS_CACHE=no"
fi
REMOTE
)

remote_host=$(awk -F= '$1=="HOSTNAME"{print $2}' <<< "$probe")
current_sys=$(awk -F= '$1=="CURRENT"{print $2}' <<< "$probe")
profile_sys=$(awk -F= '$1=="PROFILE"{print $2}' <<< "$probe")
remote_kern=$(awk -F= '$1=="KERNEL"{print $2}' <<< "$probe")
wisp_override=$(awk -F= '$1=="WISP_OVERRIDE"{print $2}' <<< "$probe")
trusts_cache=$(awk -F= '$1=="TRUSTS_CACHE"{print $2}' <<< "$probe")

if [[ -z "$channel" && -z "$toplevel" ]]; then
  case "${remote_host,,}" in
    *f1*|*beryllium*) channel="f1-stable" ;;
    *) channel="p4a-stable" ;;
  esac
fi

echo "Phone host:      $remote_host (kernel $remote_kern)"
echo "Current system:  $current_sys"
echo "Next-boot link:  $profile_sys"
echo "Trusts cache:    $trusts_cache"
if [[ "$wisp_override" == "yes" ]]; then
  echo "WARNING: /home/spectre/run-wisp.override.sh is executable on the phone and shadows OTA wisp binaries!" >&2
fi

target_version="(explicit toplevel)"
if [[ -z "$toplevel" ]]; then
  manifest_url="$cache_url/channels/$channel.json"
  echo "=== Checking $manifest_url ==="
  manifest=$(curl -fsSL "$manifest_url")
  toplevel=$(jq -er .toplevel <<< "$manifest")
  target_version=$(jq -er .version <<< "$manifest")
  updated_iso=$(jq -er '.updated_at_iso // ""' <<< "$manifest")
  echo "Channel:         $channel ($target_version, updated $updated_iso)"
fi

[[ "$toplevel" == /nix/store/* ]] || {
  echo "Error: invalid toplevel store path: $toplevel" >&2
  exit 1
}
echo "Target toplevel: $toplevel"

if [[ "$current_sys" == "$toplevel" ]]; then
  echo "Phone is already running this exact system generation."
  exit 0
fi
if [[ "$profile_sys" == "$toplevel" && "$check_only" == true ]]; then
  echo "This generation is already staged for next boot (reboot phone to activate)."
  exit 0
fi
if [[ "$check_only" == true ]]; then
  echo "Update available: $current_sys -> $toplevel"
  exit 0
fi

echo "=== Downloading signed Nix delta layers on phone (mode=$mode) ==="
run_ssh bash -s -- "$toplevel" "$cache_url" "$pubkey" "$trusts_cache" "$mode" "$restart_wisp" <<'REMOTE'
set -euo pipefail
toplevel=$1
cache_url=$2
pubkey=$3
trusts_cache=$4
mode=$5
restart_wisp=$6

nix_cmd=(nix --extra-experimental-features nix-command build --no-link --max-jobs 0)
if [[ "$trusts_cache" != "yes" ]]; then
  sudo "${nix_cmd[@]}" \
    --option extra-substituters "$cache_url" \
    --option extra-trusted-public-keys "$pubkey" \
    "$toplevel"
else
  "${nix_cmd[@]}" "$toplevel"
fi

if [[ "$mode" == "download-only" ]]; then
  echo "Download complete (download-only; system profile unchanged)."
  exit 0
fi

sudo nix-env -p /nix/var/nix/profiles/system --set "$toplevel"
sudo "$toplevel/bin/switch-to-configuration" "$mode"

echo "Staged profile: $(readlink -f /nix/var/nix/profiles/system)"
if [[ "$mode" == "switch" && "$restart_wisp" == "true" ]]; then
  echo "Restarting wisp.service..."
  sudo systemctl restart wisp.service
  sleep 1
  systemctl is-active wisp.service
fi
REMOTE

if [[ "$do_reboot" == true ]]; then
  echo "=== Rebooting phone ($host) ==="
  run_ssh 'sudo systemctl reboot' || true
  echo "Reboot triggered."
else
  if [[ "$mode" == "boot" ]]; then
    echo "Next-boot generation staged. Reboot the phone (or re-run with --reboot) to activate."
  fi
fi
