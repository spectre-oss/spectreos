#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
cache=$PWD/dist/os/evidence/sunfish-20261212/continuation/module107
mkdir -p dist/os/spectre-lab/ssh
cd dist/os/spectre-lab/ssh
if [[ ! -f dropbear.tar.bz2 ]]; then
 curl -fsSL https://matt.ucc.asn.au/dropbear/releases/dropbear-2026.91.tar.bz2 -o dropbear.tar.bz2
fi
echo 'defa924475abf6bc1e74abc00173e46bfdc804bd47caafa14f5a4ef0cc76da34  dropbear.tar.bz2' | sha256sum -c -
echo "3311dff32e746499f4df0d5df04d7eb396382d7e108bb9250e7b519b837043a4  $cache/busybox-1.37.0.tar.bz2" | sha256sum -c -
tar xf dropbear.tar.bz2
tar xf "$cache/busybox-1.37.0.tar.bz2"
(
 cd dropbear-2026.91
 for x in SVR_PASSWORD_AUTH SVR_LOCALTCPFWD SVR_REMOTETCPFWD SVR_LOCALSTREAMFWD SVR_REMOTESTREAMFWD SVR_AGENTFWD SFTPSERVER RSA ECDSA; do
    echo "#define DROPBEAR_$x 0"
 done >localoptions.h
 CFLAGS="-Os" ./configure --host=aarch64-linux-gnu --enable-static --disable-zlib --disable-shadow --disable-lastlog --disable-utmp --disable-utmpx --disable-wtmp --disable-wtmpx
 make -j6 PROGRAMS="dropbear dropbearkey" MULTI=1
 aarch64-linux-gnu-strip -o ../dropbearmulti dropbearmulti
) >dropbear.log 2>&1 &
job=$!
(
 cd busybox-1.37.0
 export ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- KCONFIG_NOTIMESTAMP=1
 cp "$cache/busybox-1.37.0/.config" .config
 for x in IP FEATURE_IP_LINK FEATURE_IP_ADDRESS FEATURE_IP_ROUTE RMMOD LS ID STTY PS FEATURE_SH_EXTRA_QUIET; do
   sed -i "s/^# CONFIG_${x} is not set$/CONFIG_${x}=y/" .config
 done
 make oldconfig </dev/null
 make -j6
 for x in IP FEATURE_IP_LINK FEATURE_IP_ADDRESS RMMOD; do grep -qx "CONFIG_${x}=y" .config; done
 cp busybox ../busybox
) >busybox.log 2>&1
wait "$job"
file busybox dropbearmulti
