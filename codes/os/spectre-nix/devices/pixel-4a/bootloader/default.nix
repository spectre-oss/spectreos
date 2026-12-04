# Build U-Boot for Google Pixel 4a (sm7150-google-sunfish) from the forked
# `codes/u-boot` submodule (`spectre-oss/spectre-uboot`).
{ stdenv, buildPackages, lib, ubootSrc ? ../../../../../u-boot }:
stdenv.mkDerivation {
  pname = "spectre-uboot-sunfish";
  version = "2025.12-gf8c04469";
  src = lib.cleanSource ubootSrc;

  nativeBuildInputs = with buildPackages; [
    bison flex pkg-config openssl dtc gnutls
    (python3.withPackages (p: [ p.setuptools p.pyelftools ]))
  ];
  depsBuildBuild = [ buildPackages.stdenv.cc ];
  enableParallelBuilding = true;
  hardeningDisable = [ "all" ];

  makeFlags = [
    "CROSS_COMPILE=${stdenv.cc.targetPrefix}"
    "HOSTCC=${buildPackages.stdenv.cc}/bin/cc"
    "HOSTCXX=${buildPackages.stdenv.cc}/bin/c++"
    "CONFIG_DEFAULT_DEVICE_TREE=qcom/sm7150-google-sunfish"
  ];

  postPatch = "patchShebangs scripts tools";

  configurePhase = ''
    runHook preConfigure
    make $makeFlags qcom_defconfig qcom-phone.config tauchgang.config
    scripts/config --disable TOOLS_LIBCRYPTO --disable TOOLS_KWBIMAGE --disable TOOLS_MKEFICAPSULE
    make $makeFlags olddefconfig
    runHook postConfigure
  '';

  installPhase = ''
    mkdir -p "$out"
    cp u-boot-nodtb.bin "$out/"
    cp dts/upstream/src/arm64/qcom/sm7150-google-sunfish.dtb "$out/"
    cp .config "$out/build.config"
    python3 ${./package.py} pack \
      --uboot "$out/u-boot-nodtb.bin" \
      --dtb "$out/sm7150-google-sunfish.dtb" \
      --output "$out/u-boot-sm7150-google-sunfish.img" \
      --metadata "$out/build-info.json"
  '';

  dontFixup = true;
}
