{ config, lib, options, pkgs, spectreDevice, ... }:
let
  family = { pixel-4a = "p4a"; poco-f1 = "f1"; }.${spectreDevice};
  profile = "/nix/var/nix/profiles/system";
  actions = {
    install = "install the selected SpectreOS update";
    rollback = "restore a previous SpectreOS generation";
    clean = "clean up SpectreOS generations and unused store paths";
  };
  helper = pkgs.writeShellScriptBin "spectre-update" ''
    set -euo pipefail
    export PATH=${lib.makeBinPath [ config.nix.package pkgs.coreutils pkgs.util-linux pkgs.curl pkgs.jq ]}
    fail() { echo "$*" >&2; exit 1; }
    exec 9>/run/spectre-update.lock
    flock -n 9 || fail "Another system update operation is running"
    profile=${profile}
    case "$1" in
      install)
        [[ $# == 3 && ( $2 == ${family}-stable || $2 == ${family}-nightly ) ]] || fail "Wrong device or channel"
        [[ $3 =~ ^/nix/store/[0-9a-df-np-sv-z]{32}-nixos-system-[a-zA-Z0-9.+_-]+$ ]] || fail "Invalid system path"
        target=$(curl -qfsS --max-time 30 --max-filesize 65536 "https://cache.spectre.foo/channels/$2.json" | jq -er --arg channel "$2" 'select(.channel == $channel) | .toplevel')
        [[ $target == "$3" ]] || fail "The published update changed. Check for updates again."
        nix --extra-experimental-features nix-command store verify --sigs-needed 1 --option trusted-public-keys 'cache.spectre.foo-1:PhuFc3DCSqr3OIFfgFxamCpBPgL5akHlBk+o0xpbm18=' "$target"
        ;;
      rollback)
        [[ $# == 2 && $2 =~ ^[1-9][0-9]{0,9}$ ]] || fail "Invalid generation"
        target=$(readlink -e "$profile-$2-link") || fail "Generation unavailable"
        ;;
      clean)
        [[ $# == 2 ]] || fail "Expected a retention setting"
        case "$2" in
          3|5) nix-env -p "$profile" --delete-generations "+$2" ;;
          all) ;;
          *) fail "Invalid retention setting" ;;
        esac
        exec nix-collect-garbage
        ;;
      *) fail "Unknown update operation" ;;
    esac
    previous=$(readlink "$profile")
    [[ $previous =~ system-([0-9]+)-link$ ]] || fail "Unknown current generation"
    generation=''${BASH_REMATCH[1]}
    if [[ $1 == install ]]; then
      nix-env -p "$profile" --set "$target"
    else
      nix-env -p "$profile" --switch-generation "$2"
    fi
    if ! "$target/bin/switch-to-configuration" boot; then
      nix-env -p "$profile" --switch-generation "$generation"
      "$profile/bin/switch-to-configuration" boot
      fail "Could not install boot entry. Restored previous generation."
    fi
  '';
  policy = pkgs.writeTextDir "share/polkit-1/actions/foo.spectre.update.policy" ''
    <policyconfig>
    ${lib.concatStrings (lib.mapAttrsToList (op: description: ''
      <action id="foo.spectre.update.${op}">
        <description>${description}</description>
        <message>Authenticate to ${description}.</message>
        <defaults><allow_any>no</allow_any><allow_inactive>no</allow_inactive><allow_active>auth_admin</allow_active></defaults>
        <annotate key="org.freedesktop.policykit.exec.path">${helper}/bin/spectre-update</annotate>
        <annotate key="org.freedesktop.policykit.exec.argv1">${op}</annotate>
      </action>
    '') actions)}
    </policyconfig>
  '';
in {
  security.polkit = lib.optionalAttrs (options.security.polkit ? enablePkexecWrapper) {
    enablePkexecWrapper = true;
  };
  environment.systemPackages = [ helper policy ];
}
