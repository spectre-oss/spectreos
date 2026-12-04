{ fetchurl, runCommand, lib }:
let
  revision = "e2c1b151087b2983249e106868877bd19761b976";
  source = "https://kernel.googlesource.com/pub/scm/linux/kernel/git/firmware/linux-firmware.git/+/${revision}";
  aosp = "https://android.googlesource.com/device/google/sunfish/+/a6face6f3b1e70ebda646316de1ad3f8dfe1204a";
  haptics = fetchurl {
    name = "sunfish-drv2624.bin.base64";
    url = "${aosp}/vibrator/drv2624/drv2624.bin?format=TEXT";
    hash = "sha256-oZl9OJyHyAKBijYMka+1In0dBzFPYV8XTCCPTpHVi28=";
  };
  apacheLicense = fetchurl {
    url = "https://www.apache.org/licenses/LICENSE-2.0.txt";
    hash = "sha256-z8d0m5b2O9McPEK1xHG/dWgUBT6EfBDz6wA0F7xSPTA=";
  };
  files = {
    "lib/firmware/qcom/a630_gmu.bin" = "sha256-FHBKaoiiBvRkcej2eOWOsrlRVe9oEtxdoTjEzRvOhlk=";
    "lib/firmware/qcom/a630_sqe.fw" = "sha256-QiCKxuoJZYXyAXZONbIpw9A6560sNUOEXoR1t2sTMV8=";
    "lib/firmware/ath10k/WCN3990/hw1.0/firmware-5.bin" = "sha256-fwWtEAT7grJCpOtHoxSwTrost7yNm/mmg4nyD9IodN8=";
    "lib/firmware/qca/crbtfw21.tlv" = "sha256-AGkYZ00CFLhOF0EQ05mboPeJ+fyqwJCN/92PQV0fC+4=";
    "lib/firmware/qca/crbtfw32.tlv" = "sha256-OBJu3ezXvZHBZBqfJas1Urd4QzIhffejHhOLiSS0N+0=";
    "lib/firmware/qca/crnv21.bin" = "sha256-SujOE+t64vBQfC1pf7KXyre5h9pHV58jEJoO1G9VwtE=";
    "lib/firmware/qca/crnv32.bin" = "sha256-AFCuy19lx2x+Xwfp27GULDj4WX7QvPyhbqpnvq7G7Kw=";
    "lib/firmware/qca/crnv32u.bin" = "sha256-2uN26cZHjyE4PFvHHrL5kkLbfPKsSwbj4Xi1v6Gb10M=";
    "share/licenses/sunfish-linux-firmware/WHENCE" = "sha256-bkAM6ITMbVNxTp8pCyXKiUgMShnZ+SfN7zMzR6QlSWY=";
    "share/licenses/sunfish-linux-firmware/LICENSE.qcom" = "sha256-z7EcPu/5mT3+/Mlm75RaNm4Kctw+rJ/VwinOJHwD6XE=";
    "share/licenses/sunfish-linux-firmware/LICENSE.QualcommAtheros_ath10k" = "sha256-6p4hoOwIiVFqqQBRS7+0nf2xPfc+vUHXPi7d0QV1CwU=";
    "share/licenses/sunfish-linux-firmware/qca/NOTICE.txt" = "sha256-d90VoDH/j5iWw+5ipBBDm7WWC1XCCYTLxBn2kC1xJ8U=";
  };
  unpack = destination: hash:
    let
      path = if lib.hasPrefix "lib/firmware/" destination
        then lib.removePrefix "lib/firmware/" destination
        else lib.removePrefix "share/licenses/sunfish-linux-firmware/" destination;
      raw = fetchurl {
        name = "linux-firmware-${baseNameOf path}.base64";
        url = "${source}/${path}?format=TEXT";
        inherit hash;
      };
    in ''
      mkdir -p "$out/${dirOf destination}"
      base64 -d ${raw} > "$out/${destination}"
    '';
in runCommand "sunfish-linux-firmware" {} (lib.concatStrings (lib.mapAttrsToList unpack files) + ''
  # AOSP vibrator/drv2624/Android.bp declares Android-Apache-2.0.
  base64 -d ${haptics} > "$out/lib/firmware/drv2624.bin"
  cp ${apacheLicense} "$out/share/licenses/sunfish-linux-firmware/LICENSE-APACHE-2.0"
'')
