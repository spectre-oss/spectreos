# Unified SpectreOS Linux kernel builder consuming the full mainline-based
# git submodule at `codes/kernel` (spectre-oss/spectre-kernel) + configs in this repo.
{ mobile-nixos
, lib
, pkgs
, runCommand
, buildPackages
, device
, kernelSrc ? ../../../kernel
, # Poco F1 (beryllium) Kconfig toggles:
  fingerprintBringup ? true
, irBringup ? true
, # Pixel 4a optional prebuilt kernel override for fast local iteration:
  prebuiltKernelPath ? ""
, ...
}:
let
  cleanKernelSrc =
    if builtins.isPath kernelSrc || (builtins.isString kernelSrc && builtins.pathExists (builtins.toPath kernelSrc)) then
      let p = if builtins.isPath kernelSrc then kernelSrc else builtins.toPath kernelSrc; in
      builtins.path {
        path = p;
        name = "spectre-kernel-source";
        filter = path: type:
          let base = baseNameOf path; in
          !(builtins.elem base [ ".git" ".build" "out" "result" "vmlinux" "vmlinux.o" "vmlinux.a" "vmlinux.unstripped" "System.map" "Module.symvers" ".config" ".config.old" ])
          && !(lib.hasSuffix ".o" base)
          && !(lib.hasSuffix ".a" base)
          && !(lib.hasSuffix ".ko" base)
          && !(lib.hasSuffix ".cmd" base)
          && !(lib.hasSuffix ".dtb" base);
      }
    else
      throw "spectre-nix: kernel source not found at ${toString kernelSrc}. Run: git submodule update --init codes/kernel";

  cfgDir = ../kernel/configs;

  pocoConfig = runCommand "poco-f1-kernel-config" {} ''
    cat ${cfgDir}/base-aarch64.config > $out
    # Poco F1 uses a monolithic kernel; convert =m to =y and strip optional localversion.
    sed -e 's/=m$/=y/' -e '/^CONFIG_LOCALVERSION=/d' ${cfgDir}/sdm845.config >> $out
    cat ${cfgDir}/common-nixos.config >> $out
    cat ${cfgDir}/beryllium.config >> $out
    ${lib.optionalString fingerprintBringup "cat ${cfgDir}/beryllium-fingerprint.config >> $out"}
    ${lib.optionalString irBringup "cat ${cfgDir}/beryllium-ir.config >> $out"}
  '';

  pixel4aConfig = runCommand "pixel-4a-kernel-config" {} ''
    cat ${cfgDir}/sm7150-sunfish-base.config > $out
    cat ${cfgDir}/common-nixos.config >> $out
    cat ${cfgDir}/sm7150-sunfish.config >> $out
  '';

  kernelVersion = "7.4.0-rc4";

  buildPocoF1 = (mobile-nixos.kernel-builder {
    version = kernelVersion;
    modDirVersion = kernelVersion;
    src = cleanKernelSrc;
    configfile = pocoConfig;
    nativeBuildInputs = [ buildPackages.python3 ];
    postPatch = ''
      for p in ${../devices/poco-f1/kernel-patches}/*.patch; do
        [ -f "$p" ] || continue
        if patch -p1 --dry-run -R -s -f < "$p" >/dev/null 2>&1; then
          echo ":: Already applied: $(basename "$p")"
        else
          echo ":: Applying: $(basename "$p")"
          patch -p1 -s < "$p"
        fi
      done
    '';
    preConfigure = ''
      python3 drivers/gpu/drm/msm/registers/gen_header.py --no-validate \
        --rnn drivers/gpu/drm/msm/registers \
        --xml drivers/gpu/drm/msm/registers/adreno/a6xx.xml c-defines > /dev/null
    '';
    isModular = false;
    isCompressed = "gz";
    enableForceLogoPatch = false;
    enableCenteredLinuxLogo = false;
    enableFHSPathStripping = false;
    enableToolsShebangPatching = false;
    makeFlags = [ "-k" "LOCALVERSION=" ];
  }).overrideAttrs (old: {
    passthru = old.passthru // { file = "Image.gz"; };
  });

  buildPixel4aFromSource = (mobile-nixos.kernel-builder {
    version = kernelVersion;
    modDirVersion = "${kernelVersion}-sm7150";
    src = cleanKernelSrc;
    configfile = pixel4aConfig;
    nativeBuildInputs = [
      buildPackages.python3 buildPackages.zstd
      buildPackages.llvmPackages_22.clang-unwrapped
      buildPackages.llvmPackages_22.lld
      buildPackages.llvmPackages_22.llvm
    ];
    preConfigure = ''
      python3 drivers/gpu/drm/msm/registers/gen_header.py --no-validate \
        --rnn drivers/gpu/drm/msm/registers \
        --xml drivers/gpu/drm/msm/registers/adreno/a6xx.xml c-defines > /dev/null
    '';
    postConfigure = ''
      grep -qx 'CONFIG_CC_IS_CLANG=y' "$buildRoot/.config"
      grep -qx 'CONFIG_CFI=y' "$buildRoot/.config"
    '';
    isModular = true;
    isCompressed = false;
    target = "vmlinuz.efi";
    enableForceLogoPatch = false;
    enableCenteredLinuxLogo = false;
    enableFHSPathStripping = false;
    enableToolsShebangPatching = false;
    # mobile-nixos strips CONFIG_LOCALVERSION during config assembly, so pass
    # LOCALVERSION=-sm7150 explicitly to match modDirVersion = "7.4.0-rc4-sm7150".
    # enableFHSPathStripping = false skips mobile-nixos' depmod Makefile patch,
    # so pass DEPMOD explicitly; otherwise modules.dep/alias are never generated
    # and no .ko (rfkill, ath10k, qcom_qg, ...) can autoload in stage-2.
    makeFlags = [
      "-k" "LOCALVERSION=-sm7150" "DEPMOD=${buildPackages.kmod}/bin/depmod"
      "LLVM=1" "LLVM_IAS=1"
      "CC=${buildPackages.llvmPackages_22.clang-unwrapped}/bin/clang"
      "LD=${buildPackages.llvmPackages_22.lld}/bin/ld.lld"
      "HOSTLDFLAGS=-Wl,-rpath,${buildPackages.openssl.out}/lib"
    ];
    postInstall = ''
      if [ -f "$buildRoot/arch/arm64/boot/vmlinuz.efi" ]; then
        cp -v "$buildRoot/arch/arm64/boot/vmlinuz.efi" "$out/vmlinuz.efi"
      fi
    '';
  }).overrideAttrs (old: {
    passthru = old.passthru // {
      file = "vmlinuz.efi";
      dtbFile = "dtbs/qcom/sm7150-google-sunfish.dtb";
    };
  });

  buildPixel4aPrebuilt =
    let
      modDir = builtins.toPath (prebuiltKernelPath + "/lib/modules");
      detectedReleases =
        if builtins.pathExists modDir then builtins.attrNames (builtins.readDir modDir) else [];
      release =
        if detectedReleases != [] then builtins.head detectedReleases
        else "${kernelVersion}-sm7150";
      kernelPayload = builtins.path {
        path = builtins.toPath prebuiltKernelPath;
        name = "sunfish-kernel-payload";
        filter = path: _: !(builtins.elem (baseNameOf path) [
          "build.log" "exit-code" "kernel-working-tree.patch" "kernel-revision"
        ]);
      };
    in lib.makeOverridable (_: pkgs.runCommand "linux-sunfish-${release}" {
      version = kernelVersion;
      passthru = {
        file = "vmlinuz";
        configfile = builtins.path { path = builtins.toPath (prebuiltKernelPath + "/config"); };
        modDirVersion = release;
        kernelOlder = lib.versionOlder kernelVersion;
        kernelAtLeast = lib.versionAtLeast kernelVersion;
        isModular = true;
        buildDTBs = false;
        features = {};
      };
    } ''
      mkdir -p "$out"
      cp -r ${kernelPayload}/lib ${kernelPayload}/vmlinuz "$out/"
      dtb=${kernelPayload}/sm7150-google-sunfish.dtb
      if [ ! -f "$dtb" ]; then
        dtb=${kernelPayload}/dtbs/qcom/sm7150-google-sunfish.dtb
      fi
      install -Dm644 "$dtb" "$out/dtbs/qcom/sm7150-google-sunfish.dtb"
    '') {};
in
  if device == "poco-f1" then
    buildPocoF1
  else if device == "pixel-4a" then
    (if prebuiltKernelPath != "" then buildPixel4aPrebuilt else buildPixel4aFromSource)
  else
    throw "spectre-nix: unsupported device '${device}'"
