#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
umask 077
archive=$(realpath "${1:?Mesa 26.1.4 source archive required}")
out=$(realpath -m "${2:?new output directory required}")
sqe=$(realpath "$(dirname "$0")/../../spectre-nix/devices/pixel-4a/firmware/sqe")
digest=072705caa9adf4740f1489194b13e278ad959166863b5271fe423a86353c9ab6
printf '%s  %s\n' "$digest" "$archive" | sha256sum -c -
mkdir "$out"
cd "$out"
tar -xf "$archive" --exclude='*.fw'
# Keep the absolute temporary source path out of libfreedreno_rnn.
sed -i "s/^rnn_path = rnn_src_path + ':' + /rnn_path = /" mesa-26.1.4/src/freedreno/meson.build
export RNN_PATH="$out/mesa-26.1.4/src/freedreno/registers"
export PYTHONHASHSEED=0 CC=cc CXX=c++ SOURCE_DATE_EPOCH=1782864000
export CFLAGS="-ffile-prefix-map=$out=." CXXFLAGS="-ffile-prefix-map=$out=."
meson setup build mesa-26.1.4 --wrap-mode=nodownload --buildtype=release \
    -Dbuild-tests=false -Degl=disabled -Dgallium-drivers= -Dgbm=disabled \
    -Dgles1=disabled -Dgles2=disabled -Dglvnd=disabled -Dglx=disabled \
    -Dllvm=disabled -Dopengl=false -Dplatforms= -Dshader-cache=disabled \
    -Dtools=freedreno -Dvideo-codecs= -Dvulkan-drivers=
tool=src/freedreno/qrisc/qrisc-asm
ninja -C build -j6 "$tool"
sha256sum "build/$tool"
python3 "$sqe/verify-probes.py" "$out/build/$tool"
