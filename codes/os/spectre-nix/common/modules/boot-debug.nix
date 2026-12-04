# Compile-time / eval-time gated boot debugging & USB Mass Storage rescue hooks.
#
# When `spectreBuildMode == "normal"` (the shipping default), this module evaluates
# to an empty configuration: zero debug binaries, zero stage-1 initrd hooks, and
# zero stage-2 watchdog/rescue systemd units are included in the system closure.
#
# When `spectreBuildMode == "debug"`, hooks are enabled across stage-1 (Mobile NixOS
# initrd) and stage-2 (systemd/Wisp) so any failure or timeout displays a failure
# screen and activates the clean-room Rust USB Mass Storage rescue server with full
# boot logs, read/write storage access, kernel swap, and fastboot/phone reboot controls.
{ config, lib, pkgs, spectreBuildMode ? "normal", bootRescuePackage ? null, ... }:
let
  cfg = config.spectre.bootDebug;
  inherit (config.mobile.outputs) extraUtils;

  stage1DebugTask = pkgs.writeText "spectre-boot-debug-stage1.rb" ''
    # Debug-only stage-1 hooks (omitted completely from normal builds).
    # Note: Mobile NixOS stage-1 runs on mruby 2.1.2, where `defined?` does not exist;
    # always check task classes via `Tasks.constants.include?(:...)`.
    module SpectreDebugStage1
      LOG_DIR = "/run/spectre-debug"
      LOG_FILE = "/run/spectre-debug/stage1.log"
      SENTINEL = "/run/spectre-debug/stage1-ok"
      WATCHDOG_PID_FILE = "/run/spectre-debug/watchdog-stage1.pid"

      def self.log(msg)
        begin
          FileUtils.mkdir_p(LOG_DIR)
        rescue
        end
        begin
          File.open(LOG_FILE, "a") do |f|
            f.write("[stage1] #{msg}\n")
          end
        rescue
        end
        begin
          File.open("/dev/kmsg", "w") do |f|
            f.write("<6>spectre-debug-stage1: #{msg}\n")
          end
        rescue
        end
      end

      def self.stop_stage1_watchdog()
        return unless File.exist?(WATCHDOG_PID_FILE)
        pid = begin
          File.read(WATCHDOG_PID_FILE).strip.to_i
        rescue
          0
        end
        return if pid <= 1
        15.times do
          break unless File.exist?("/proc/#{pid}")
          sleep(0.1)
        end
        if File.exist?("/proc/#{pid}")
          begin
            System.run("kill", "-TERM", pid.to_s)
          rescue
          end
          5.times do
            break unless File.exist?("/proc/#{pid}")
            sleep(0.1)
          end
        end
      end

      def self.enter_rescue(code, title, message)
        log("FAILURE #{code}: #{title} -- #{message}")
        # Snapshot bootlogd output if present before handing off
        if File.exist?("/run/log/stage-1.log")
          begin
            File.open(LOG_FILE, "a") do |f|
              f.write("\n=== /run/log/stage-1.log ===\n")
              f.write(File.read("/run/log/stage-1.log"))
            end
          rescue
          end
        end
        rescue_bin = System.which("spectre-boot-rescue") || "/bin/spectre-boot-rescue"
        System.exec(
          rescue_bin,
          "rescue",
          "--stage", "stage1",
          "--code", code.to_s,
          "--title", title.to_s,
          "--reason", message.to_s
        )
      end
    end

    begin
      # In debug builds, route any Mobile NixOS stage-1 System.failure straight into
      # spectre-boot-rescue (screen + Rust UMS + logs + fastboot/reboot) instead of
      # auto-rebooting after 10 seconds.
      module System
        class << self
          alias_method :spectre_orig_failure, :failure

          def failure(code, title, message="(No details given)", color: "000000", delay: 10, status: 111)
            begin
              Progress.kill()
            rescue
            end
            $logger.fatal("SpectreOS debug hook intercepted stage-1 failure: #{code}: #{title}")
            $logger.fatal(message)
            begin
              _flush_outputs()
            rescue
            end
            begin
              File.write("/.error.json", {
                code: code,
                title: title,
                color: color,
                delay: delay,
                message: message,
                status: status,
              }.to_json)
            rescue
            end
            begin
              SpectreDebugStage1.enter_rescue(code, title, message)
            rescue => e
              SpectreDebugStage1.log("spectre-boot-rescue exec failed: #{e.inspect}")
              spectre_orig_failure(code, title, message, color: color, delay: delay, status: status)
            end
          end
        end
      end

      # Trace Hal::Recovery.wants_recovery? (evdev) and task execution in debug builds
      # so any stage-1 hang prints the exact last step to console and /dev/kmsg.
      if Object.const_defined?(:Hal) && Hal.const_defined?(:Recovery)
        module Hal::Recovery
          alias_method :spectre_orig_wants_recovery?, :wants_recovery?
          def wants_recovery?()
            unless @spectre_logged_evdev
              ev_list = Dir.glob("/dev/input/event*").sort.map do |p|
                b = File.basename(p)
                np = "/sys/class/input/#{b}/device/name"
                nm = begin
                  File.exist?(np) ? File.read(np).strip : "?"
                rescue
                  "?"
                end
                "#{b}=#{nm}"
              end.join(", ")
              SpectreDebugStage1.log("Checking Hal::Recovery.wants_recovery? (evdev: #{ev_list})")
            end
            res = spectre_orig_wants_recovery?()
            unless @spectre_logged_evdev
              @spectre_logged_evdev = true
              SpectreDebugStage1.log("Hal::Recovery.wants_recovery? -> #{res.inspect}")
            end
            if res
              SpectreDebugStage1.log("Manual debug rescue requested via hardware button")
              SpectreDebugStage1.enter_rescue(
                "USER_RESCUE",
                "Manual USB Rescue Mode",
                "Hardware volume key held during stage-1 boot"
              )
            end
            res
          end
        end
      end

      class Task
        alias_method :spectre_orig_try_run_task, :_try_run_task
        def _try_run_task()
          if !@ran && dependencies_fulfilled?
            SpectreDebugStage1.log("Task START: #{name}")
            res = spectre_orig_try_run_task()
            SpectreDebugStage1.log("Task DONE:  #{name}")
            if name == "Tasks::SetupGadgetMode"
              SpectreDebugStage1.log("Post-SetupGadgetMode: bringing up usb0 (172.16.42.1/24) + live kmsg stream")
              begin
                System.run("ip", "link", "set", "usb0", "up")
                System.run("ip", "addr", "replace", "172.16.42.1/24", "dev", "usb0")
                rescue_bin = System.which("spectre-boot-rescue") || "/bin/spectre-boot-rescue"
                System.spawn(
                  rescue_bin,
                  "logstream",
                  "--bind", "0.0.0.0:5555",
                  "--udp", "172.16.42.2:5555",
                  "--udp", "172.16.42.255:5555",
                  "--stop-file", "/run/spectre-debug/rescue.active"
                )
              rescue => e
                SpectreDebugStage1.log("Post-SetupGadgetMode usb0/logstream warning: #{e.inspect}")
              end
              SpectreDebugStage1.log("Post-SetupGadgetMode settle check: waiting 3s before UDev...")
              sleep(1)
              SpectreDebugStage1.log("Post-SetupGadgetMode settle check: t+1s alive")
              sleep(1)
              SpectreDebugStage1.log("Post-SetupGadgetMode settle check: t+2s alive")
              sleep(1)
              SpectreDebugStage1.log("Post-SetupGadgetMode settle check: t+3s alive")
            end
            return res
          end
          spectre_orig_try_run_task()
        end
      end

      # In debug builds, trace systemd-udevd startup and trigger subsystems in
      # logged batches so any hang or SoC reset inside Tasks::UDev pinpoints the
      # exact subsystem (and timeouts route into spectre-boot-rescue UMS).
      if Tasks.constants.include?(:UDev)
        class Tasks::UDev
          def run()
            SpectreDebugStage1.log("UDev[1/9]: launching systemd-udevd --daemon")
            udevd
            SpectreDebugStage1.log("UDev[2/9]: systemd-udevd --daemon returned; waiting 1s")
            sleep(1)
            SpectreDebugStage1.log("UDev[2/9]: daemon alive check complete")

            groups = [
              ["3/9", "block", ["block"]],
              ["4/9", "scsi", ["scsi", "scsi_disk", "scsi_device"]],
              ["5/9", "input", ["input"]],
              ["6/9", "drm/tty", ["drm", "graphics", "tty", "backlight"]],
              ["7/9", "usb/net", ["usb", "udc", "usb_gadget", "typec", "net"]],
              ["8/9", "i2c/spi/misc/rproc", ["i2c", "spi", "misc", "remoteproc"]],
            ]
            all_matched = []
            groups.each do |step, label, subs|
              all_matched.concat(subs)
              SpectreDebugStage1.log("UDev[#{step}]: trigger #{label}")
              args = ["trigger", "--action=add"]
              subs.each { |s| args << "--subsystem-match=#{s}" }
              udevadm(*args)
              SpectreDebugStage1.log("UDev[#{step}]: settle #{label} (timeout=10s)")
              udevadm("settle", "--timeout=10")
              SpectreDebugStage1.log("UDev[#{step}]: #{label} settled OK")
            end

            SpectreDebugStage1.log("UDev[9/9]: trigger remaining subsystems")
            rem_args = ["trigger", "--action=add"]
            all_matched.each { |s| rem_args << "--subsystem-nomatch=#{s}" }
            udevadm(*rem_args)
            SpectreDebugStage1.log("UDev[9/9]: settle remaining (timeout=10s)")
            udevadm("settle", "--timeout=10")
            SpectreDebugStage1.log("UDev[9/9]: remaining settled OK")
          end
        end
      end

      # Keep live kernel/stage-1 console visible and avoid vtcon unbind/rebind issues
      # during debug boots by making the stage-1 boot-splash applet a no-op.
      if Tasks.constants.include?(:Splash)
        class Tasks::Splash
          def run()
            SpectreDebugStage1.log("Debug build: skipping stage-1 LVGUI splash to keep console/fb0 clean")
            @pid = nil
          end
        end
      end

      # Verify nested-GPT root discovery after Tasks::SunfishNestedRoot runs (checked inside
      # initialize() during Tasks::go() so task .rb file load order never matters).
      class Tasks::SpectreDebugVerifyRoot < SingletonTask
        def initialize()
          if Tasks.constants.include?(:SunfishNestedRoot)
            add_dependency(:Task, Tasks::SunfishNestedRoot.instance)
            Targets[:Devices].add_dependency(:Task, self)
            Targets[:SwitchRoot].add_dependency(:Task, self)
          else
            add_dependency(:Mount, "/run")
          end
        end

        def run()
          return unless Tasks.constants.include?(:SunfishNestedRoot)
          if File.exist?("/dev/disk/by-label/NIXOS_SYSTEM")
            SpectreDebugStage1.log("Verified Tasks::SunfishNestedRoot (/dev/disk/by-label/NIXOS_SYSTEM ready)")
          else
            System.failure(
              "SUNFISH_NESTED_ROOT",
              "Nested root mapping failed",
              "Tasks::SunfishNestedRoot finished without creating /dev/disk/by-label/NIXOS_SYSTEM."
            )
          end
        end
      end

      # Disarm the stage-1 watchdog and preserve stage-1 logs into /run/spectre-debug
      # right before switch_root hands off to stage-2 systemd.
      class Tasks::SpectreDebugStage1HandOff < SingletonTask
        def initialize()
          add_dependency(:Mount, "/run")
          add_dependency(:Mount, "/mnt")
          Targets[:SwitchRoot].add_dependency(:Task, self)
        end

        def run()
          SpectreDebugStage1.log("Stage-1 complete; disarming watchdog and handing off to stage-2")
          if File.exist?("/run/log/stage-1.log")
            begin
              File.open(SpectreDebugStage1::LOG_FILE, "a") do |f|
                f.write("\n=== /run/log/stage-1.log ===\n")
                f.write(File.read("/run/log/stage-1.log"))
              end
            rescue
            end
          end
          FileUtils.mkdir_p(SpectreDebugStage1::LOG_DIR)
          File.write(SpectreDebugStage1::SENTINEL, "ok\n")
          SpectreDebugStage1.stop_stage1_watchdog()
        end
      end
    rescue Exception => e
      SpectreDebugStage1.log("Debug hook load exception: #{e.inspect}")
      begin
        SpectreDebugStage1.enter_rescue("DEBUG_HOOK_LOAD", "Stage-1 Debug Hook Error", e.inspect)
      rescue
      end
    end
  '';
in
{
  options.spectre.bootDebug = {
    enable = lib.mkOption {
      type = lib.types.bool;
      default = spectreBuildMode == "debug";
      description = ''
        Enable SpectreOS boot debugging hooks (stage-1 & stage-2 watchdogs,
        failure screen, and clean-room Rust USB Mass Storage rescue mode).
        Must remain false in shipping normal builds.
      '';
    };

    stage1TimeoutSec = lib.mkOption {
      type = lib.types.int;
      default = 180;
      description = "Maximum seconds allowed for stage-1 (including first-boot ext4 resize) before entering UMS rescue.";
    };

    stage2TimeoutSec = lib.mkOption {
      type = lib.types.int;
      default = 180;
      description = "Maximum seconds allowed for stage-2 (systemd + Wisp) before entering UMS rescue.";
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [{
      assertion = bootRescuePackage != null;
      message = "spectre.bootDebug.enable requires bootRescuePackage (pass --argstr buildMode debug).";
    }];

    environment.systemPackages = [ bootRescuePackage ];
    environment.etc."spectre-build-mode".text = "debug\n";
    boot.consoleLogLevel = lib.mkForce 7;

    # --- Stage-1 (Mobile NixOS initrd) debug hooks ---
    mobile.boot.stage-1 = {
      extraUtils = [
        { package = bootRescuePackage; }
      ];

      contents = [
        {
          object = "${extraUtils}/bin/spectre-boot-rescue";
          symlink = "/bin/spectre-boot-rescue";
        }
      ];

      earlyInitScripts = lib.mkAfter ''
        (
          export LD_LIBRARY_PATH="${extraUtils}/lib"
          export PATH="${extraUtils}/bin"
          mkdir -p /proc /sys /run /run/spectre-debug /sys/fs/pstore
          [ -e /proc/cmdline ] || mount -t proc proc /proc 2>/dev/null || true
          [ -d /sys/class ] || mount -t sysfs sysfs /sys 2>/dev/null || true
          grep -qs ' /run ' /proc/mounts || mount -t tmpfs tmpfs /run 2>/dev/null || true
          mkdir -p /run/spectre-debug /sys/fs/pstore
          grep -qs ' /sys/fs/pstore ' /proc/mounts || mount -t pstore pstore /sys/fs/pstore 2>/dev/null || true
          pstore_files=$(ls /sys/fs/pstore 2>/dev/null || true)
          if [ -n "$pstore_files" ]; then
            echo "<6>spectre-debug-pstore: found: $pstore_files" > /dev/kmsg 2>/dev/null || true
            for pf in /sys/fs/pstore/*; do
              [ -f "$pf" ] || continue
              {
                echo "=== $pf ==="
                cat "$pf"
                echo ""
              } >> /run/spectre-debug/pstore-early.log 2>/dev/null || true
            done
            for pf in /sys/fs/pstore/dmesg-ramoops-* /sys/fs/pstore/console-ramoops-*; do
              [ -f "$pf" ] || continue
              echo "<6>spectre-debug-pstore: tail $pf:" > /dev/kmsg 2>/dev/null || true
              tail -n 12 "$pf" 2>/dev/null | while IFS= read -r pline; do
                echo "<6>pstore: $pline" > /dev/kmsg 2>/dev/null || true
              done
            done

            prev_crash=""
            for pf in /sys/fs/pstore/dmesg-ramoops-*; do
              if [ -f "$pf" ]; then
                prev_crash="Kernel oops/panic dump captured in $pf (see PSTORE.LOG)"
                break
              fi
            done
            if [ -z "$prev_crash" ]; then
              for pf in /sys/fs/pstore/console-ramoops-*; do
                [ -f "$pf" ] || continue
                if grep -q "spectre-debug-stage1:" "$pf" 2>/dev/null \
                  && ! grep -q "Stage-1 complete" "$pf" 2>/dev/null \
                  && ! grep -q "spectre-boot-rescue: entering rescue" "$pf" 2>/dev/null; then
                  prev_crash="Previous boot stopped/rebooted in stage-1 (see PSTORE.LOG)"
                  break
                fi
              done
            fi
            if [ -n "$prev_crash" ]; then
              echo "<6>spectre-debug-pstore: AUTO-RESCUE triggered: $prev_crash" > /dev/kmsg 2>/dev/null || true
              echo "[stage1] AUTO-RESCUE: $prev_crash" >> /run/spectre-debug/stage1.log
              ${extraUtils}/bin/spectre-boot-rescue rescue \
                --stage stage1 \
                --code PREV_BOOT_CRASH \
                --title "Previous Boot Crashed" \
                --reason "$prev_crash"
            fi
          else
            echo "<6>spectre-debug-pstore: (empty)" > /dev/kmsg 2>/dev/null || true
          fi
          echo "[stage1] earlyInitScripts: launching spectre-boot-rescue watchdog (${toString cfg.stage1TimeoutSec}s)"
          echo "[stage1] earlyInitScripts: launching spectre-boot-rescue watchdog (${toString cfg.stage1TimeoutSec}s)" >> /run/spectre-debug/stage1.log
          ${extraUtils}/bin/spectre-boot-rescue watchdog \
            --stage stage1 \
            --timeout ${toString cfg.stage1TimeoutSec} \
            --sentinel /run/spectre-debug/stage1-ok \
            >> /run/spectre-debug/watchdog-stage1.log 2>&1 &
          WPID="$!"
          echo "$WPID" > /run/spectre-debug/watchdog-stage1.pid
          echo "[stage1] watchdog pid=$WPID"
          echo "[stage1] watchdog pid=$WPID" >> /run/spectre-debug/stage1.log
        )
      '';

      tasks = [ stage1DebugTask ];
    };

    # --- Stage-2 (systemd / Wisp) debug hooks ---
    systemd.services."spectre-boot-watchdog" = {
      description = "SpectreOS Debug Stage-2 Boot Watchdog";
      wantedBy = [ "sysinit.target" ];
      after = [ "local-fs.target" ];
      unitConfig = {
        DefaultDependencies = false;
      };
      serviceConfig = {
        Type = "simple";
        ExecStart = "${bootRescuePackage}/bin/spectre-boot-rescue watchdog --stage stage2 --timeout ${toString cfg.stage2TimeoutSec} --sentinel /run/spectre-debug/stage2-ok";
        StandardOutput = "journal+console";
        StandardError = "journal+console";
      };
    };

    systemd.services."spectre-boot-healthy" = {
      description = "Disarm SpectreOS Debug Stage-2 Boot Watchdog once Wisp is healthy";
      wantedBy = [ "graphical.target" ];
      after = [ "graphical.target" "wisp.service" ];
      wants = [ "wisp.service" ];
      path = [ pkgs.systemd pkgs.coreutils ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
      };
      script = ''
        set -euo pipefail
        mkdir -p /run/spectre-debug
        for _ in $(seq 1 30); do
          if systemctl is-active --quiet wisp.service && ls /run/user/1000/wayland-* >/dev/null 2>&1; then
            sleep 3
            if systemctl is-active --quiet wisp.service; then
              echo "ok" > /run/spectre-debug/stage2-ok
              echo "SpectreOS debug stage-2 boot healthy; watchdog disarmed."
              exit 0
            fi
          fi
          sleep 1
        done
        echo "Wisp did not become stably active with a Wayland socket." >&2
        exit 1
      '';
      unitConfig.OnFailure = "spectre-boot-rescue@spectre-boot-healthy.service";
    };

    systemd.services."spectre-boot-rescue@" = {
      description = "SpectreOS Debug Boot Rescue (USB Mass Storage + Logs) for %i";
      conflicts = [ "spectre-boot-watchdog.service" ];
      unitConfig = {
        DefaultDependencies = false;
      };
      path = [ pkgs.systemd pkgs.coreutils pkgs.util-linux ];
      serviceConfig = {
        Type = "simple";
        ExecStart = "${bootRescuePackage}/bin/spectre-boot-rescue rescue --stage stage2 --code UNIT_FAILED --title 'Stage-2 Boot Failed' --reason 'Failed unit: %i'";
        StandardOutput = "journal+console";
        StandardError = "journal+console";
      };
    };

    # Hook critical stage-2 services so any crash/failure enters UMS rescue immediately.
    systemd.services.wisp.unitConfig.OnFailure = lib.mkAfter [ "spectre-boot-rescue@wisp.service" ];
    systemd.services."systemd-udevd".unitConfig.OnFailure = lib.mkAfter [ "spectre-boot-rescue@systemd-udevd.service" ];
    systemd.targets."graphical".unitConfig.OnFailure = lib.mkAfter [ "spectre-boot-rescue@graphical.target.service" ];
    systemd.targets."local-fs".unitConfig.OnFailure = lib.mkAfter [ "spectre-boot-rescue@local-fs.target.service" ];

    # If systemd drops into emergency/rescue target during a debug boot, trigger UMS rescue.
    systemd.services.emergency = {
      unitConfig.OnFailure = lib.mkAfter [ "spectre-boot-rescue@emergency.service" ];
      serviceConfig.ExecStartPre = lib.mkBefore [
        "${bootRescuePackage}/bin/spectre-boot-rescue rescue --stage stage2 --code EMERGENCY_TARGET --title 'Systemd Emergency Mode' --reason 'Systemd entered emergency.service'"
      ];
    };
    systemd.services.rescue = {
      serviceConfig.ExecStartPre = lib.mkBefore [
        "${bootRescuePackage}/bin/spectre-boot-rescue rescue --stage stage2 --code RESCUE_TARGET --title 'Systemd Rescue Mode' --reason 'Systemd entered rescue.service'"
      ];
    };
  };
}
