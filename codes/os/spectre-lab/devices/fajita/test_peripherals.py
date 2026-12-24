"""Check read-only sampling with known ARM64 fixtures."""
from pathlib import Path
import subprocess
import sys
import tempfile

qemu, busybox, script = sys.argv[1:]
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    for name in ("class/input/input0", "class/input/event0", "bus/iio/devices/iio:device0"):
        node = root / name
        node.mkdir(parents=True)
        (node / "name").write_text("test device\n")
    client = root / "bus/i2c/devices/3-0028"
    (client / "of_node").mkdir(parents=True)
    (client / "of_node/compatible").write_bytes(b"nxp,pn553\0nxp,nxp-nci-i2c\0")
    (client / "uevent").write_text("DRIVER=nxp-nci_i2c\n")
    nfc = root / "class/nfc/nfc0"
    nfc.mkdir(parents=True)
    (nfc / "device").symlink_to(client)
    ngd = root / "bus/platform/devices/qcom,slim-ngd.1"
    (ngd / "power").mkdir(parents=True)
    (ngd / "power/runtime_status").write_text("suspended\n")
    (ngd / "uevent").write_text("DRIVER=qcom,slim-ngd\n")
    bt = root / 'bus/serial/drivers/hci_uart_qca'
    bt.mkdir(parents=True)
    serial = root / 'bus/serial/devices/serial0-0'
    serial.mkdir(parents=True)
    (bt / 'serial0-0').symlink_to(serial)
    (serial / 'driver').symlink_to(bt)
    s = Path(script).read_text().replace("/sys/", tmp + "/").replace("sleep 6", ":")
    s = s.replace(">/dev/kmsg", "")
    s = s.replace("/bin/regdb-reload", ":").replace("/bin/wlfw", ":")
    result = subprocess.run([qemu, busybox, "sh", "-c", s], check=False,
                            timeout=8, text=True, capture_output=True)
    if result.returncode:
        raise ValueError(result.stderr)
    for sample in ("1", "2"):
        if 'wireless $sample' in s:
            for row in ('serial/hci_uart_qca registered=1 bound=1',
                        'platform/ath10k_snoc registered=0 bound=0'):
                if f'wireless {sample} {row}' not in result.stdout.splitlines():
                    raise ValueError(result)
        if "ngd-state" in s and f"ngd-state {sample} bound=1 runtime=suspended" not in result.stdout.splitlines():
            raise ValueError((result.stdout, result.stderr))
        if f"nfc-bind {sample} nfc0 compatible=nxp,pn553,nxp,nxp-nci-i2c, driver=yes addr28=yes" not in result.stdout.splitlines():
            raise ValueError((result.stdout, result.stderr))
        for record in ("class/input present=yes count=1", "bus/iio/devices present=yes count=1",
                       "class/wwan present=no count=0", "complete"):
            if f"bindings {sample} {record}" not in result.stdout.splitlines():
                raise ValueError(result)
    if result.stdout.count("name=test device") != 4:
        raise ValueError(result)
    print("PASS ARM64 peripheral samples, absent classes and input deduplication")
