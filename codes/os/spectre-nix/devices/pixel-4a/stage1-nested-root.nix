# Native Mobile NixOS stage-1 support for Pixel 4a's nested GPT inside Android `userdata`.
# Every fresh Pixel 4a build produces a self-booting initramfs directly from Nix.
{ lib, pkgs, localSunfishFirmware ? false, ... }:
let
  sunfishRootLoop = pkgs.pkgsStatic.runCommand "sunfish-root-loop" {
    nativeBuildInputs = [ pkgs.pkgsStatic.stdenv.cc ];
  } ''
    mkdir -p "$out/bin"
    $CC -static -O2 -Wall -Wextra -Werror ${./sunfish-root-loop.c} -o "$out/bin/sunfish-root-loop"
  '';
in {
  # Disable Mobile NixOS's generic auto_resize.rb on `/` because bounded loop
  # devices have no `/sys/block/*/<part>` child partition entry in sysfs (which
  # crashed auto_resize.rb with NilClass). Our stage-1 task grows ext4 cleanly
  # on the bounded loop device before root mount.
  fileSystems."/".autoResize = lib.mkForce false;

  mobile.boot.stage-1.contents = [
    { object = "${sunfishRootLoop}/bin/sunfish-root-loop"; symlink = "/bin/sunfish-root-loop"; }
  ];

  mobile.boot.stage-1.tasks = [
    (pkgs.writeText "sunfish-nested-root.rb" ''
      module SunfishStage1Log
        def self.kmsg(msg)
          $logger.info("sunfish-stage1: #{msg}")
          begin
            File.open("/dev/kmsg", "w") { |f| f.write("<6>sunfish-stage1: #{msg}\n") }
          rescue
          end
        end
      end

      # Do not open touchscreen input devices (e.g. stmfts I2C FTM5) during
      # Mobile NixOS stage-1 recovery key polling — stage-1 only needs hardware
      # button/keyboard nodes, and opening stmfts early in initrd hangs boot.
      # CRITICAL: Tasks::go() polls Hal::Recovery.wants_recovery? on iteration 1
      # BEFORE Tasks::Mount("/sys") has run. Always fail CLOSED when sysfs is not
      # mounted yet or device metadata is unavailable, otherwise built-in stmfts
      # (/dev/input/event* already present in devtmpfs) is opened and stalls boot
      # right after "Using CONFIGFS USB Gadget." before any stage-1 task runs.
      if Object.const_defined?(:Evdev)
        module Evdev
          def self.sunfish_button_device?(dev_path)
            return false unless File.directory?("/sys/class/input")
            base = File.basename(dev_path)
            name_path = "/sys/class/input/#{base}/device/name"
            return false unless File.exist?(name_path)
            name = begin
              File.read(name_path).strip
            rescue
              ""
            end
            return false if name.empty?
            lower = name.downcase
            return false if lower.include?("stmfts") || lower.include?("touch") ||
                            lower.include?("fpc") || lower.include?("fingerprint")
            ev_path = "/sys/class/input/#{base}/device/capabilities/ev"
            return false unless File.exist?(ev_path)
            caps = begin
              File.read(ev_path).strip.to_i(16)
            rescue
              0
            end
            # Require EV_KEY (bit 1 = 0x2) and reject EV_ABS (bit 3 = 0x8, touchscreens/sensors).
            return false if (caps & 0x2) == 0
            return false if (caps & 0x8) != 0
            true
          end

          def self.keys_held(keys)
            return false unless File.directory?("/sys/class/input")
            ret = false
            Dir.glob("/dev/input/event*").sort.each do |dev_path|
              next unless sunfish_button_device?(dev_path)
              begin
                File.open(dev_path, "r") do |dev|
                  fd = dev.fileno
                  evdev = FFI.libevdev_new()
                  if FFI.libevdev_set_fd(evdev, fd) == 0
                    buf = FFI::Int.malloc(0)
                    keys.each do |key_name|
                      FFI.libevdev_fetch_event_value(
                        evdev,
                        Linux::InputEventCodes::EV_KEY,
                        Linux::InputEventCodes.const_get(key_name),
                        buf
                      )
                      ret = true if buf.value == 1
                    end
                  end
                  FFI.libevdev_free(evdev)
                  return ret if ret
                end
              rescue => e
                $logger.warn("sunfish: skipping evdev #{dev_path}: #{e.inspect}")
              end
            end
            false
          end
        end
      end

      # Never spawn Mobile NixOS stage-1 LVGUI boot-splash on Pixel 4a:
      # 1) AMS581VF01 OLED simple-framebuffer handoff breaks on fbcon/DRM transitions.
      # 2) LVGUI opens every /dev/input/event* node including stmfts.
      # (mobile.beautification.splash only disables stage-2 Plymouth, not Tasks::Splash.)
      if Tasks.constants.include?(:Splash) && !Object.const_defined?(:SpectreDebugStage1)
        class Tasks::Splash
          def run()
            SunfishStage1Log.kmsg("skipping stage-1 LVGUI splash (OLED/stmfts safety)")
            @pid = nil
          end
        end
      end

      # Stage-1 only needs block/SCSI udev rules to discover userdata and mount
      # NIXOS_SYSTEM (stage-1 has no loadable kernel modules and skips LVGUI splash).
      # Also guard against 60-input-id.rules invoking `input_id` (ioctl EVIOCGABS)
      # on `stmfts` during stage-1, and remove the temporary /run rule on teardown
      # before Tasks::SwitchRoot moves /run into stage-2 so Wisp touch works normally.
      if Tasks.constants.include?(:UDev) && !Object.const_defined?(:SpectreDebugStage1)
        class Tasks::UDev
          SUNFISH_STAGE1_UDEV_RULE = "/run/udev/rules.d/50-sunfish-skip-stmfts.rules"

          alias_method :sunfish_orig_teardown, :teardown

          def run()
            begin
              FileUtils.mkdir_p(File.dirname(SUNFISH_STAGE1_UDEV_RULE))
              File.write(
                SUNFISH_STAGE1_UDEV_RULE,
                "SUBSYSTEM==\"input\", ATTRS{name}==\"stmfts\", ENV{ID_INPUT}=\"1\"\n"
              )
            rescue => e
              SunfishStage1Log.kmsg("warning: failed to write stage-1 stmfts udev rule: #{e.inspect}")
            end
            SunfishStage1Log.kmsg("udev: starting systemd-udevd")
            udevd
            SunfishStage1Log.kmsg("udev: triggering block/scsi devices")
            udevadm(
              "trigger", "--action=add", "--wait-daemon=5",
              "--subsystem-match=block",
              "--subsystem-match=scsi",
              "--subsystem-match=scsi_disk",
              "--subsystem-match=scsi_device"
            )
            SunfishStage1Log.kmsg("udev: settling block/scsi devices (timeout=15s)")
            begin
              udevadm("settle", "--timeout=15")
            rescue System::CommandError => e
              SunfishStage1Log.kmsg("udevadm settle timed out/warned (#{e.message}); continuing")
            end
            SunfishStage1Log.kmsg("udev: block/scsi ready")
          end

          def teardown()
            begin
              File.delete(SUNFISH_STAGE1_UDEV_RULE) if File.exist?(SUNFISH_STAGE1_UDEV_RULE)
            rescue
              System.run("rm", "-f", SUNFISH_STAGE1_UDEV_RULE) rescue nil
            end
            sunfish_orig_teardown()
          end
        end
      end

      # Record stage-1 task progression to /dev/kmsg (captured by pstore/ramoops)
      # in normal builds without duplicating boot-debug.nix's tracer in debug builds.
      class Task
        alias_method :sunfish_orig_try_run_task, :_try_run_task
        def _try_run_task()
          if !Object.const_defined?(:SpectreDebugStage1) && !@ran && dependencies_fulfilled?
            SunfishStage1Log.kmsg("START #{name}")
            res = sunfish_orig_try_run_task()
            SunfishStage1Log.kmsg("DONE  #{name}")
            return res
          end
          sunfish_orig_try_run_task()
        end
      end

      class Tasks::SunfishNestedRoot < SingletonTask
        def initialize()
          add_dependency(:Target, :Environment)
          add_dependency(:Mount, "/dev")
          add_dependency(:Mount, "/proc")
          add_dependency(:Mount, "/run")
          add_dependency(:Mount, "/sys")
          add_dependency(:Task, Tasks::UDev.instance)
          # Run right after udev/environment is up so /dev/disk/by-label/NIXOS_SYSTEM
          # appears for Tasks::Mount("/mnt") without modifying upstream mobile-nixos.
          Targets[:Devices].add_dependency(:Task, self)
          Targets[:SwitchRoot].add_dependency(:Task, self)
        end

        def run()
          return if File.exist?("/dev/disk/by-label/NIXOS_SYSTEM")
          SunfishStage1Log.kmsg("mapping nested GPT root partition inside userdata...")
          output = `/bin/sunfish-root-loop`.strip
          parts = output.split
          if parts.length != 3
            $logger.error("sunfish-root-loop failed: #{output}")
            return
          end
          dev, _offset, size_str = parts
          root_size = size_str.to_i
          SunfishStage1Log.kmsg("mapped nested root on #{dev} (#{root_size} bytes)")

          geom = `dumpe2fs -h #{dev} 2>/dev/null`
          label = geom[/^Filesystem volume name:\s*(\S+)/, 1]
          blocks = geom[/^Block count:\s*(\d+)/, 1].to_i
          block_size = geom[/^Block size:\s*(\d+)/, 1].to_i
          if label == "NIXOS_SYSTEM" && block_size > 0 && blocks > 0 && blocks < (root_size / block_size)
            SunfishStage1Log.kmsg("growing ext4 on #{dev} to fill nested partition...")
            begin
              System.run("e2fsck", "-p", dev)
            rescue System::CommandError
              # e2fsck exits 1 when filesystem errors were corrected; verify once more
              System.run("e2fsck", "-p", dev)
            end
            System.run("resize2fs", dev)
          end

          # Notify udev so /dev/disk/by-label/NIXOS_SYSTEM symlink is created promptly
          System.run("udevadm", "trigger", "--action=change", dev) rescue nil
          System.run("udevadm", "settle", "--timeout=10") rescue nil
          unless File.exist?("/dev/disk/by-label/NIXOS_SYSTEM")
            $logger.warn("sunfish: udev did not populate /dev/disk/by-label/NIXOS_SYSTEM; linking #{dev} directly")
            FileUtils.mkdir_p("/dev/disk/by-label")
            File.symlink(dev, "/dev/disk/by-label/NIXOS_SYSTEM") rescue nil
          end
        end
      end
    '')
  ] ++ lib.optional localSunfishFirmware (pkgs.writeText "sunfish-local-firmware.rb" ''
    class Tasks::SunfishLocalFirmware < SingletonTask
      def initialize()
        add_dependency(:Target, :Environment)
        add_dependency(:Mount, "/mnt")
        Targets[:SwitchRoot].add_dependency(:Task, self)
      end

      def run()
        source = "/var/lib/sunfish-firmware"
        destination = "/mnt/var/lib/sunfish-firmware"
        unless File.file?(File.join(source, "qcom/sm7150/google/sunfish/cdsp.mbn"))
          raise "Sunfish installer firmware is missing from this boot image"
        end
        SunfishStage1Log.kmsg("staging local firmware blobs to #{destination}...")
        FileUtils.mkdir_p(destination)
        System.run("cp", "-rf", source + "/.", destination)
        SunfishStage1Log.kmsg("local firmware staged OK")
      end
    end
  '');
}
