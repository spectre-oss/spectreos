{ fetchurl, runCommand, lib }:
let
  revision = "e2c1b151087b2983249e106868877bd19761b976";
  source = "https://kernel.googlesource.com/pub/scm/linux/kernel/git/firmware/linux-firmware.git/+/${revision}";
  files = {
    "lib/firmware/qcom/a630_gmu.bin" = "sha256-FHBKaoiiBvRkcej2eOWOsrlRVe9oEtxdoTjEzRvOhlk=";
    "lib/firmware/qcom/a630_sqe.fw" = "sha256-QiCKxuoJZYXyAXZONbIpw9A6560sNUOEXoR1t2sTMV8=";
    "lib/firmware/ath10k/WCN3990/hw1.0/firmware-5.bin" = "sha256-fwWtEAT7grJCpOtHoxSwTrost7yNm/mmg4nyD9IodN8=";
    "lib/firmware/qca/crbtfw21.tlv" = "sha256-AGkYZ00CFLhOF0EQ05mboPeJ+fyqwJCN/92PQV0fC+4=";
    "lib/firmware/qca/crnv21.bin" = "sha256-SujOE+t64vBQfC1pf7KXyre5h9pHV58jEJoO1G9VwtE=";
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
in runCommand "sunfish-linux-firmware" {} (lib.concatStrings (lib.mapAttrsToList unpack files))
