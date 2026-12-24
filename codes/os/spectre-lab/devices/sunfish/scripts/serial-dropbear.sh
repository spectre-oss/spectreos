#!/usr/bin/env bash
# Build the serial-only variant without modifying the network profile.
set -euo pipefail
out=$1
archive=$out/../dropbear.tar.bz2
echo "defa924475abf6bc1e74abc00173e46bfdc804bd47caafa14f5a4ef0cc76da34  $archive" | sha256sum -c -
mkdir -p "$out"
tar xf "$archive" -C "$out"
cd "$out/dropbear-2026.91"
# In inetd mode fd 0 is a raw ACM tty, not an IP socket. Use a fixed
# description for logging and SSH_CONNECTION. Key checks are unchanged.
python3 - <<'PY'
from pathlib import Path
p=Path("src/netio.c")
s=p.read_text()
pos=s.index("struct sockaddr_storage addr;",s.index("void get_socket_address("))
p.write_text(s[:pos]+'''if (fd == 0 && isatty(fd)) {
        if (local_host) *local_host = m_strdup("usb-device");
        if (remote_host) *remote_host = m_strdup("usb-host");
        if (local_port) *local_port = m_strdup("0");
        if (remote_port) *remote_port = m_strdup("0");
        return;
    }
    '''+s[pos:])
PY
for x in SVR_PASSWORD_AUTH SVR_LOCALTCPFWD SVR_REMOTETCPFWD SVR_LOCALSTREAMFWD SVR_REMOTESTREAMFWD SVR_AGENTFWD SFTPSERVER RSA ECDSA; do
    echo "#define DROPBEAR_$x 0"
done >localoptions.h
CFLAGS="-Os" ./configure --host=aarch64-linux-gnu --enable-static --disable-zlib --disable-shadow --disable-lastlog --disable-utmp --disable-utmpx --disable-wtmp --disable-wtmpx
make -j6 PROGRAMS="dropbear dropbearkey" MULTI=1
aarch64-linux-gnu-strip -o ../dropbearmulti dropbearmulti
