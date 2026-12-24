#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# Adapted from the local module107 BusyBox recipe.
set -eu
cd "${1:?BusyBox output directory}"
echo '3311dff32e746499f4df0d5df04d7eb396382d7e108bb9250e7b519b837043a4  busybox-1.37.0.tar.bz2' | sha256sum -c -
tar -xf busybox-1.37.0.tar.bz2
cd busybox-1.37.0
export ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- KCONFIG_NOTIMESTAMP=1
make allnoconfig </dev/null
for opt in SHA256SUM STATIC BUSYBOX ASH SH_IS_ASH ASH_ECHO ASH_TEST ASH_PRINTF ASH_SLEEP TEST TEST1 TEST2 ECHO PRINTF CAT MOUNT SLEEP DMESG GREP FEATURE_GREP_EGREP_ALIAS TAIL READLINK UNAME LN MKDIR TR FEATURE_SH_STANDALONE FEATURE_SH_NOFORK; do
    sed -i "s/^# CONFIG_${opt} is not set$/CONFIG_${opt}=y/" .config
done
sed -i 's/^CONFIG_SH_IS_NONE=y$/# CONFIG_SH_IS_NONE is not set/' .config
make oldconfig </dev/null
make -j3
file busybox
sha256sum busybox
