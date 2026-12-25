# Pinned open-source Android APKs pre-installed into Shiraz on SpectreOS.
# Enrolling them at first boot via `shiraz-preinstall-apks.service` registers
# their launcher `.desktop` entries and icons for Wisp without committing APK
# binaries into this repository.
{ lib
, runCommand
, fetchurl
}:
let
  apks = [
    {
      package = "zed.rainxch.githubstore";
      name = "Komi Store";
      version = "1.9.4";
      license = "Apache-2.0";
      src = fetchurl {
        name = "Komi-Store-1.9.4.apk";
        url = "https://github.com/komi-store/komi-store/releases/download/v1.9.4/Komi-Store-1.9.4.apk";
        sha256 = "98d859045d149f0d589942a32dcd465c6b1b9cc71347f050ef5c6e6decef3ac0";
      };
      sha256 = "98d859045d149f0d589942a32dcd465c6b1b9cc71347f050ef5c6e6decef3ac0";
    }
    {
      package = "org.fdroid.fdroid";
      name = "F-Droid";
      version = "2.0.3";
      license = "GPL-3.0-or-later";
      src = fetchurl {
        name = "org.fdroid.fdroid_2000053.apk";
        url = "https://f-droid.org/repo/org.fdroid.fdroid_2000053.apk";
        sha256 = "dac55a0d17b1edf7e7286b48cfbd70c7c52fbb32a00af062c68830a437c47959";
      };
      sha256 = "dac55a0d17b1edf7e7286b48cfbd70c7c52fbb32a00af062c68830a437c47959";
    }
  ];

  manifestLines = lib.concatMapStringsSep "\n" (apk:
    "${apk.package}\t${apk.version}\t${apk.sha256}\t${apk.package}.apk"
  ) apks;

  linkCommands = lib.concatMapStringsSep "\n" (apk: ''
    ln -s ${apk.src} "$out/share/shiraz/preinstalled-apks/${apk.package}.apk"
  '') apks;
in
runCommand "spectreos-shiraz-preinstalled-apks" {
  meta = {
    description = "Pinned Komi Store and F-Droid APKs bundled for Shiraz on SpectreOS";
    license = with lib.licenses; [ asl20 gpl3Plus ];
  };
} ''
  mkdir -p "$out/share/shiraz/preinstalled-apks"
  ${linkCommands}
  cat > "$out/share/shiraz/preinstalled-apks/manifest.tsv" <<'EOF'
${manifestLines}
EOF
''
