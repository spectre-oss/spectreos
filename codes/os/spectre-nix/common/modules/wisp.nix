# Wisp Wayland compositor + SpectreOS System UI service (shared across all devices).
# Device-specific adjustments (scale, extra environment, splash policy) are
# configured through `spectre.wisp.*` and `mobile.beautification.*`.
{ config, lib, pkgs, wispPackage ? null, wallpaperPackage ? null, updaterPackage ? null, polkitPackage ? null, settingsPackage ? null, filesPackage ? null, ... }:
let
  cfg = config.spectre.wisp;
  powerKey = pkgs.writeText "spectre-power-key.conf" ''
    [Login]
    HandlePowerKey=ignore
  '';
  wispLibPath = lib.makeLibraryPath [
    pkgs.libglvnd
    pkgs.libdrm
    pkgs.mesa
    pkgs.libinput
    pkgs.seatd
    pkgs.systemd
    pkgs.libxkbcommon
    pkgs.wayland
  ];
  wispPrestart = pkgs.writeShellScript "wisp-prestart" ''
    export PATH=/run/current-system/sw/bin:/run/wrappers/bin:/usr/bin:/bin
    systemctl stop --no-block phosh.service getty@tty1.service wisp-boot.service 2>/dev/null || true
    chgrp video \
      /sys/class/backlight/*/brightness \
      /sys/class/backlight/*/bl_power \
      /sys/class/leds/*/brightness \
      /sys/class/leds/*/trigger \
      /sys/class/devfreq/*gpu*/min_freq \
      /sys/class/devfreq/*gpu*/polling_interval 2>/dev/null || true
    chmod g+w \
      /sys/class/backlight/*/brightness \
      /sys/class/backlight/*/bl_power \
      /sys/class/leds/*/brightness \
      /sys/class/leds/*/trigger \
      /sys/class/devfreq/*gpu*/min_freq \
      /sys/class/devfreq/*gpu*/polling_interval 2>/dev/null || true
    ${pkgs.kbd}/bin/chvt 1 2>/dev/null || true
    exit 0
  '';
  extraEnvExports = lib.concatStringsSep "\n" (
    lib.mapAttrsToList (k: v: "export ${k}=${lib.escapeShellArg v}") cfg.extraEnv
  );
  polkitAgent = pkgs.writeShellScript "wisp-polkit-agent" ''
    exec ${pkgs.util-linux}/bin/setpriv --pdeathsig TERM ${if polkitPackage != null
      then "${polkitPackage}/bin/spectre-polkit --agent"
      else "${pkgs.polkit_gnome}/libexec/polkit-gnome-authentication-agent-1"}
  '';
  wispLauncher = pkgs.writeShellScript "wisp-launcher" ''
    export PATH="/run/wrappers/bin:/run/current-system/sw/bin:/home/spectre/.local/bin:''${PATH:-/usr/bin:/bin}"
    if [ -z "''${SHIRAZ_HOME:-}" ]; then
      if [ -x /home/spectre/shiraz/bin-rust/shiraz-daemon ] || [ -x /home/spectre/shiraz/bin/shiraz-daemon ]; then
        export SHIRAZ_HOME="/home/spectre/shiraz"
      else
        export SHIRAZ_HOME="${config.spectre.shiraz.root}"
      fi
    fi
    export SHIRAZ_FORM_FACTOR="''${SHIRAZ_FORM_FACTOR:-mobile}"
    export WISP_REMOTE_CONTROL="''${WISP_REMOTE_CONTROL:-1}"
    export BHOO_FONT="''${BHOO_FONT:-${pkgs.buildPackages.roboto}/share/fonts/truetype/Roboto-Regular.ttf}"
    export BHOO_FONT_DIRS="''${BHOO_FONT_DIRS:-${pkgs.buildPackages.shabnam-fonts}/share/fonts/shabnam-fonts:${pkgs.buildPackages.roboto}/share/fonts/truetype}"
    export WISP_SCALE="''${WISP_SCALE:-${cfg.scale}}"
    export RUST_LOG="''${RUST_LOG:-info}"
    ${extraEnvExports}
    if [ -x /home/spectre/run-wisp.override.sh ]; then
      exec /home/spectre/run-wisp.override.sh "$@"
    fi
    ${if wispPackage != null then ''
      exec ${wispPackage}/bin/wisp "$@"
    '' else ''
      if [ -x /home/spectre/run-wisp.sh ]; then
        exec /home/spectre/run-wisp.sh "$@"
      fi
      export LD_LIBRARY_PATH="/run/opengl-driver/lib:${wispLibPath}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
      exec /home/spectre/wisp "$@"
    ''}
  '';
in {
  options.spectre.wisp = {
    scale = lib.mkOption {
      type = lib.types.str;
      default = "2.7";
      description = "Default WISP_SCALE logical UI scale factor.";
    };
    extraEnv = lib.mkOption {
      type = lib.types.attrsOf lib.types.str;
      default = {};
      description = "Additional environment variables exported before launching Wisp.";
    };
  };

  config = {
    mobile.beautification = {
      silentBoot = lib.mkDefault true;
      splash = lib.mkDefault true;
    };

    hardware.graphics.enable = true;
    hardware.bluetooth.enable = lib.mkDefault true;
    hardware.sensor.iio.enable = lib.mkDefault true;

    security.polkit.enable = true;
    services.upower.enable = lib.mkDefault true;

    programs.dconf.enable = true;
    programs.calls.enable = true;
    services.gvfs.enable = true;

    services.pipewire = {
      enable = true;
      alsa.enable = true;
      pulse.enable = true;
      wireplumber.enable = true;
    };

    xdg = {
      autostart.enable = true;
      menus.enable = true;
      mime.enable = true;
      icons.enable = true;
      portal = {
        enable = true;
        extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
        config.common.default = [ "gtk" ];
      };
    };

    environment.pathsToLink = [ "/share/spectreos" ];

    # Core Wayland apps, SpectreOS Wallpaper/Updater/Settings/Files, Freedesktop
    # notification CLI, icons, and helpers shared across all devices.
    environment.systemPackages = (with pkgs; [
      epiphany
      (import ../terminal-pkg.nix { inherit pkgs; })
      gnome-control-center
      adwaita-icon-theme
      hicolor-icon-theme
      libnotify
      glib
      util-linux
      wireplumber
      kbd
    ]) ++ lib.filter (p: p != null) [
      wispPackage
      wallpaperPackage
      updaterPackage
      polkitPackage
      settingsPackage
      filesPackage
    ];

    # Allow video group (user `spectre`) to control panel backlight, LEDs/torch, and interactive GPU boost.
    services.udev.extraRules = ''
      ACTION=="add", SUBSYSTEM=="backlight", RUN+="${pkgs.coreutils}/bin/chgrp video /sys/class/backlight/%k/brightness /sys/class/backlight/%k/bl_power", RUN+="${pkgs.coreutils}/bin/chmod g+w /sys/class/backlight/%k/brightness /sys/class/backlight/%k/bl_power"
      ACTION=="add", SUBSYSTEM=="leds", RUN+="${pkgs.coreutils}/bin/chgrp video /sys/class/leds/%k/brightness /sys/class/leds/%k/trigger", RUN+="${pkgs.coreutils}/bin/chmod g+w /sys/class/leds/%k/brightness /sys/class/leds/%k/trigger"
      ACTION=="add", SUBSYSTEM=="devfreq", KERNEL=="*gpu*", RUN+="${pkgs.coreutils}/bin/chgrp video /sys/class/devfreq/%k/min_freq /sys/class/devfreq/%k/polling_interval", RUN+="${pkgs.coreutils}/bin/chmod g+w /sys/class/devfreq/%k/min_freq /sys/class/devfreq/%k/polling_interval"
    '';

    # Wisp handles power key presses (short press: sleep/wake, long press: power menu).
    services.logind.settings.Login.HandlePowerKey = "ignore";

    # Boot into graphical.target so Wisp launches automatically instead of stopping at multi-user.target.
    systemd.defaultUnit = "graphical.target";

    # Keep tty1 dedicated to Wisp and mask legacy manual /usr/local Wisp units on upgraded devices.
    systemd.services."getty@tty1".enable = false;
    systemd.services."autovt@tty1".enable = false;
    systemd.services.wisp-boot.enable = false;
    systemd.services.wisp-stop-phosh.enable = false;

    systemd.services.spectre-device-hostname = lib.mkIf (settingsPackage != null) {
      description = "Restore the user-selected SpectreOS hostname";
      wantedBy = [ "multi-user.target" ];
      before = [ "wisp.service" ];
      after = [ "dbus.service" ];
      wants = [ "dbus.service" ];
      path = [ pkgs.systemd ];
      serviceConfig = {
        Type = "oneshot";
        ExecStart = "${settingsPackage}/bin/spectre-settings --restore-device-hostname";
      };
    };

    systemd.services.wisp = {
      description = "Wisp SpectreOS Unified Wayland Compositor & System UI";
      after = [
        "systemd-user-sessions.service"
        "dbus.service"
        "systemd-logind.service"
        "plymouth-start.service"
        "plymouth-quit.service"
        "plymouth-quit-wait.service"
        "getty@tty1.service"
      ];
      before = [ "graphical.target" ];
      wants = [ "dbus.socket" "systemd-logind.service" ];
      wantedBy = [ "graphical.target" ];
      conflicts = [ "getty@tty1.service" "phosh.service" "wisp-boot.service" "wisp-stop-phosh.service" ];
      restartIfChanged = false;
      unitConfig = {
        StartLimitIntervalSec = 0;
      };
      serviceConfig = {
        Type = "simple";
        User = "spectre";
        Group = "users";
        WorkingDirectory = "~";
        PAMName = "login";
        TTYPath = "/dev/tty1";
        TTYReset = true;
        TTYVHangup = true;
        TTYVTDisallocate = true;
        UtmpIdentifier = "tty1";
        UtmpMode = "user";
        StandardInput = "tty";
        StandardOutput = "journal";
        StandardError = "journal";
        Nice = -10;
        LimitRTPRIO = 50;
        Environment = [
          "WISP_POLKIT_AGENT=${polkitAgent}"
          "XDG_SESSION_TYPE=wayland"
          "XDG_CURRENT_DESKTOP=Wisp:SpectreOS:GNOME"
          "GSK_RENDERER=gl"
          "NO_AT_BRIDGE=1"
          "MESA_DISK_CACHE_SINGLE_FILE=1"
        ];
        ExecStartPre = [ "+${wispPrestart}" ];
        ExecStart = "${pkgs.systemd}/bin/systemd-inhibit --what=sleep:idle:handle-power-key --who=wisp --why=\"Wisp manages display sleep and power key\" ${wispLauncher}";
        Restart = "always";
        RestartSec = 1;
        TimeoutStopSec = 5;
      };
    };

    mobile.boot.stage-1.contents = [
      { object = powerKey; symlink = "/spectre-power-key.conf"; }
    ];
    mobile.boot.stage-1.tasks = [ (pkgs.writeText "wisp-power-key.rb" ''
      class Tasks::WispPowerKey < SingletonTask
        def initialize()
          add_dependency(:Mount, "/run")
          Targets[:SwitchRoot].add_dependency(:Task, self)
        end
        def run()
          FileUtils.mkdir_p("/run/systemd/logind.conf.d")
          System.run("cp", "/spectre-power-key.conf", "/run/systemd/logind.conf.d/60-spectre-power-key.conf")
        end
      end
    '') ];
  };
}
