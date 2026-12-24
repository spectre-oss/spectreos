#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Guarded supervised RAM-only boot for Xiaomi Pocophone F1 (beryllium).
set -euo pipefail
cd "$(dirname "$0")"
out=$(realpath ../../../../../../dist/os/spectre-lab/beryllium)
priv="$out/private"
serial=$(cat "$priv/serial")
img="${1:-$out/boot.img}"

# 1. Verify offline checksums and exact connected handset (auto-wake if parked)
(cd "$out" && sha256sum --quiet -c SHA256SUMS)
devs=$(timeout 5 fastboot devices || true)
if ! echo "$devs" | grep -q "^${serial}[[:space:]]\+fastboot"; then
    python3 -B screen-control.py fastboot
    devs=$(timeout 5 fastboot devices)
fi
echo "$devs" | grep -q "^${serial}[[:space:]]\+fastboot" || { echo "Unexpected fastboot devices: $devs" >&2; exit 1; }
[[ $(echo "$devs" | wc -l) -eq 1 ]] || { echo "Multiple fastboot devices: $devs" >&2; exit 1; }

run_dir=$(mktemp -d "$priv/ram.XXXXXXXX")
echo "RUN_DIR=$run_dir"

# 2. Start host CDC-ACM listener before booting
python3 -B capture.py "$run_dir/acm.log" > "$run_dir/capture.summary" 2>&1 &
cap_pid=$!

# 3. RAM-only boot (NEVER flash!)
timeout 30 fastboot -s "$serial" boot "$img" 2>&1 | tee "$run_dir/fastboot-boot.log"

# 4. Wait for capture to finish
cap_rc=0
wait "$cap_pid" || cap_rc=$?
cat "$run_dir/capture.summary"

# 5. Confirm same-device Fastboot recovery
recovered=0
for _ in $(seq 1 120); do
    if timeout 5 fastboot devices | grep -q "^${serial}[[:space:]]\+fastboot"; then
        recovered=1
        break
    fi
    sleep 0.5
done
if [[ "$recovered" != 1 ]]; then
    echo "RECOVERY_FAILED: $serial did not return to Fastboot" >&2
    exit 1
fi
echo "RECOVERY_OK serial=$serial" | tee "$run_dir/recovery"

# 6. Auto-park into display-OFF session to prevent pixel burn-in
if [[ "${AUTO_PARK:-1}" == "1" && -f "$out/screen/screen-boot.img" ]]; then
    python3 -B screen-control.py park || {
        echo "PARK_FAILED: failed to return phone to display-OFF park session" >&2
        exit 1
    }
fi
exit "$cap_rc"
