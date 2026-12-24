"""Verify the exact Lab regulatory files against the kernel's pinned signer."""
from pathlib import Path
import hashlib
import re
import subprocess
import sys

w, folder = map(Path, sys.argv[1:3])
db = folder / 'regulatory.db'
sig = folder / 'regulatory.db.p7s'
for file, digest in [(db, '7e236caecd939c8ec98be4870bf30422f28ffef2565a38aaaa2d9ddabd0c2641'),
                     (sig, '50332f0db09b8bcc719235ec4985c27377f2cc2f42abb7b5dcf951866c5a888a')]:
    if hashlib.sha256(file.read_bytes()).hexdigest() != digest:
        raise ValueError(file)
k = Path(sys.argv[3]) if len(sys.argv) == 4 else w / 'wireless-kernel'
cfg = (k / '.config').read_text().splitlines()
for name in ['REQUIRE_SIGNED_REGDB', 'USE_KERNEL_REGDB_KEYS']:
    if f'CONFIG_CFG80211_{name}=y' not in cfg:
        raise ValueError(name)
source = (w / 'mainline/net/wireless/certs/wens.hex').read_text()
der = bytes(int(x, 16) for x in re.findall(r'0x([a-fA-F0-9]{2})', source))
if not der or der not in (k / 'arch/arm64/boot/Image').read_bytes():
    raise ValueError('missing compiled signer')
pem = subprocess.check_output(['openssl', 'x509', '-inform', 'DER'], input=der)
subprocess.run(['openssl', 'cms', '-verify', '-binary', '-nointern', '-noverify',
                '-inform', 'DER', '-certfile', '/dev/stdin', '-content', db,
                '-in', sig, '-out', '/dev/null'], input=pem, check=True)
