#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
umask 077
export PYTHONHASHSEED=0 SOURCE_DATE_EPOCH=1782864000
src=$(dirname "$(realpath "$0")")
archives=$(realpath "${1:?directory with mesa.tar.xz, libdrm.tar.xz, zlib.tar.gz}")
mkdir "${2:?new build directory}"
cd "$2"
for file in mesa.tar.xz libdrm.tar.xz zlib.tar.gz; do
    ln -s "$archives/$file" "$file"
done
echo '072705caa9adf4740f1489194b13e278ad959166863b5271fe423a86353c9ab6  mesa.tar.xz
ac5e74d157830eb8bee44c6a6bf3ad49774ef0dd2a72bdad74a8f20308b52a95  libdrm.tar.xz' | sha256sum -c -
tar -xf mesa.tar.xz --exclude='*.fw'
tar -xf libdrm.tar.xz
echo 'bb329a0a2cd0274d05519d61c667c062e06990d72e125ee2dfa8de64f0119d16  zlib.tar.gz' | sha256sum -c -
tar -xf zlib.tar.gz
(cd zlib-1.3.2; CHOST=aarch64-linux-gnu ./configure --prefix=/usr; make -j5; make DESTDIR="$PWD/../root" install)
cat > cross.ini <<EOF
[binaries]
c = 'aarch64-linux-gnu-gcc'
cpp = 'aarch64-linux-gnu-g++'
ar = 'aarch64-linux-gnu-ar'
strip = 'aarch64-linux-gnu-strip'
pkg-config = 'pkg-config'
[properties]
needs_exe_wrapper = true
pkg_config_libdir = '$PWD/mesa/deps/usr/lib/pkgconfig'
sys_root = '$PWD/mesa/deps'
[host_machine]
system = 'linux'
cpu_family = 'aarch64'
cpu = 'armv8-a'
endian = 'little'
EOF
opts=(--cross-file cross.ini --prefix=/usr --libdir=lib --buildtype=release --wrap-mode=nodownload -Dauto_features=disabled)
meson setup drm libdrm-2.4.134 "${opts[@]}" -Dtests=false -Dfreedreno=disabled
DESTDIR="$PWD/root" ninja -j5 -C drm install
mkdir -p mesa/deps
cp -a root/usr mesa/deps/
# Pass search directories to the linker without embedding temporary
# absolute RPATHs into the build IDs of installed shared objects.
sed -i -E '/^Libs:/s/ -L[^ ]+//g' mesa/deps/usr/lib/pkgconfig/{libdrm,zlib}.pc
cat >> cross.ini <<EOF
[built-in options]
c_link_args = ['-L$PWD/mesa/deps/usr/lib']
cpp_link_args = ['-L$PWD/mesa/deps/usr/lib']
EOF
meson setup mesa mesa-26.1.4 "${opts[@]}" -Dgallium-drivers=freedreno -Dfreedreno-kmds=msm -Dvulkan-drivers= -Dplatforms= -Dglx=disabled -Dopengl=false -Dgles2=enabled -Degl=enabled -Dgbm=enabled -Dllvm=disabled -Dshader-cache=disabled -Dvideo-codecs= -Dxmlconfig=disabled -Dexpat=disabled -Dzlib=enabled -Dzstd=disabled
DESTDIR="$PWD/root" ninja -j5 -C mesa install
mkdir -p root/bin
aarch64-linux-gnu-gcc -DLAB_GLES -O2 -Wall -Wextra -Werror \
    -Iroot/usr/include "$src/query.c" "$src/frames.c" \
    -Lroot/usr/lib -Wl,-rpath-link,"$PWD/root/usr/lib" \
    -lEGL -lGLESv2 -lgbm -o root/bin/lab-gpu

