{ lib, firmwarePath }:
let
  excluded = [
    "drv2624.bin"
    "qcom/sm7150/google/sunfish/ipa_fws.mbn"
    "qca/crbtfw01.tlv"
    "qca/crbtfw32.tlv"
    "qca/crnv01.bin"
    "qca/crnv32.bin"
    "qca/crnv32u.bin"
  ];
in path: _:
  !(builtins.elem (lib.removePrefix (firmwarePath + "/") path) excluded)
