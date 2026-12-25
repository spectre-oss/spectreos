#!/usr/bin/env python3
"""Unit tests for the unified multi-device SpectreOS layout (`codes/os/spectre-nix` + `codes/kernel` submodule)."""
from __future__ import annotations

import json
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REPO = ROOT.parents[2]
KERNEL = REPO / "codes/kernel"


class UnifiedOSLayoutTest(unittest.TestCase):
    def test_common_layer_has_no_device_specific_services(self) -> None:
        wisp = (ROOT / "common/modules/wisp.nix").read_text()
        self.assertNotIn("poco-bt-addr", wisp)
        self.assertNotIn("sunfish", wisp)
        self.assertIn("spectre.wisp", wisp)
        self.assertIn("wallpaperPackage", wisp)
        self.assertIn("updaterPackage", wisp)
        self.assertIn('systemd.defaultUnit = "graphical.target";', wisp)
        self.assertIn('systemd.services."autovt@tty1".enable = false;', wisp)
        self.assertIn("systemd.services.wisp-boot.enable = false;", wisp)
        self.assertIn("hardware.bluetooth.enable = lib.mkDefault true;", wisp)
        self.assertIn("services.upower.enable = lib.mkDefault true;", wisp)
        self.assertIn("plymouth-quit-wait.service", wisp)

        common_cfg = (ROOT / "common/configuration.nix").read_text()
        self.assertNotIn("networking.hostName", common_cfg)
        self.assertIn("lib.mkDefault true", common_cfg)

    def test_both_devices_use_common_kernel_builder_and_configs_in_repo(self) -> None:
        builder = (ROOT / "common/kernel-builder.nix").read_text()
        self.assertIn("../kernel/configs", builder)
        self.assertIn("common-nixos.config", builder)
        self.assertNotIn("patches =", builder)
        self.assertNotIn("kernel/patches", builder)
        for dev in ("poco-f1", "pixel-4a"):
            dev_nix = (ROOT / "devices" / dev / "device.nix").read_text()
            cfg_nix = (ROOT / "devices" / dev / "config.nix").read_text()
            self.assertIn("pkgs.callPackage ../../common/kernel-builder.nix", dev_nix)
            self.assertIn(f'device = "{dev}"', dev_nix)
            self.assertIn("networking.hostName =", cfg_nix)

    def test_pixel4a_boot_fixes_baked_in(self) -> None:
        p4a_cfg = (ROOT / "devices/pixel-4a/config.nix").read_text()
        p4a_dev = (ROOT / "devices/pixel-4a/device.nix").read_text()
        p4a_stage1 = (ROOT / "devices/pixel-4a/stage1-nested-root.nix").read_text()

        # 1. Early audio/LPASS boot-hang blacklist
        for mod in (
            "snd_soc_cs35l41_i2c",
            "snd_soc_cs35l41",
            "snd_soc_sm8250",
            "lpasscorecc_sc7180",
            "pinctrl_lpass_lpi",
            "pinctrl_sm7150_lpass_lpi",
        ):
            self.assertIn(f'"{mod}"', p4a_cfg)

        # 2. Stage-1 splash disabled for AMS581VF01 OLED safety
        self.assertIn("splash = lib.mkForce false;", p4a_cfg)
        self.assertIn("silentBoot = lib.mkForce false;", p4a_cfg)
        self.assertIn("stmfts.coord_map=1", p4a_dev)
        self.assertNotIn('"splash"', p4a_dev)

        # 3. Early GPU GMU + CDSP firmware present
        self.assertIn("a630_gmu.bin", p4a_dev)
        self.assertIn("cdsp.mbn", p4a_dev)

        # 4. Native stage-1 nested-GPT loop mount + autoResize override + fail-closed evdev/splash/udev safety
        self.assertIn('fileSystems."/".autoResize = lib.mkForce false;', p4a_stage1)
        self.assertIn("Tasks::SunfishNestedRoot", p4a_stage1)
        self.assertIn("sunfish-root-loop.c", p4a_stage1)
        self.assertIn('return false unless File.directory?("/sys/class/input")', p4a_stage1)
        self.assertIn('return false unless File.exist?(name_path)', p4a_stage1)
        self.assertIn('return false if (caps & 0x8) != 0', p4a_stage1)
        self.assertIn("skipping stage-1 LVGUI splash", p4a_stage1)
        self.assertIn("50-sunfish-skip-stmfts.rules", p4a_stage1)
        self.assertIn('"--subsystem-match=block"', p4a_stage1)
        self.assertIn("alias_method :sunfish_orig_teardown, :teardown", p4a_stage1)
        self.assertIn('udevadm("settle", "--timeout=15")', p4a_stage1)
        self.assertIn('System.run("cp", "-rf", source + "/.", destination)', p4a_stage1)
        self.assertIn("cp -rfL --no-preserve=mode", p4a_dev)
        self.assertNotIn("/home/", p4a_stage1)

        # 5. Wi-Fi / WCN3990 fixes from context/pixel-4a (rfkill built-in, rmtfs
        #    fsg/fsc symlinks + writable EFS, uncompressed /var/lib/sunfish-firmware
        #    wired into tqftpserv, rmtfs ordered after tqftpserv, and CDT wlan_mac1)
        p4a_kcfg = (ROOT / "kernel/configs/sm7150-sunfish.config").read_text()
        self.assertIn("CONFIG_RFKILL=y", p4a_kcfg)
        self.assertIn('ACTION=="add|change", SUBSYSTEM=="block", ENV{ID_PART_ENTRY_NAME}=="fsg", SYMLINK+="disk/by-partlabel/modem_fsg"', p4a_cfg)
        self.assertIn('ACTION=="add|change", SUBSYSTEM=="block", ENV{ID_PART_ENTRY_NAME}=="fsc", SYMLINK+="disk/by-partlabel/modem_fsc"', p4a_cfg)
        self.assertIn("rmtfs -P -s", p4a_cfg)
        self.assertNotIn("rmtfs -r -P -s", p4a_cfg)
        self.assertIn('wants = [ "tqftpserv.service" ];', p4a_cfg)
        self.assertIn('after = [ "local-fs.target" "tqftpserv.service" ];', p4a_cfg)
        self.assertIn('ln -sfn /var/lib/sunfish-firmware "$out/share/uncompressed-firmware"', p4a_cfg)
        self.assertIn('pkgs/by-name/tq/tqftpserv/package.nix', p4a_cfg)
        self.assertIn('ExecStart = "${tqftpservPkg}/bin/tqftpserv";', p4a_cfg)
        self.assertIn("commonFirmware}/lib/firmware/.", p4a_dev)
        self.assertIn("pkgs.wireless-regdb}/lib/firmware/.", p4a_dev)
        self.assertIn("-name '*.zst' -delete", p4a_dev)
        self.assertIn("sunfish-wlan-mac.service", p4a_cfg)
        wlan_mac_sh = (ROOT / "devices/pixel-4a/hardware/sunfish-wlan-mac.sh").read_text()
        self.assertIn("/proc/device-tree/chosen/cdt/cdb2/wlan_mac1", wlan_mac_sh)
        stage_fw = (ROOT / "scripts/stage-pixel4a-firmware.sh").read_text()
        self.assertIn("ath10k/WCN3990/hw1.0/board-2.bin", stage_fw)
        self.assertIn("find \"$fw\" -name '*.zst' -exec zstd -d --rm {} +", stage_fw)
        self.assertIn("sunfish-bt-addr", p4a_cfg)
        bt_addr_sh = (ROOT / "devices/pixel-4a/hardware/sunfish-bt-addr.sh").read_text()
        self.assertIn("btmgmt --index 0 public-addr", bt_addr_sh)
        self.assertIn("sunfish-fpc-service", p4a_cfg)
        fpc_svc = (ROOT / "devices/pixel-4a/hardware/fingerprint/sunfish-fpc-service.py").read_text()
        self.assertIn("/run/spectre-fingerprint/control.sock", fpc_svc)
        self.assertIn("NAV_CODE_DOWN = 4", fpc_svc)

    def test_sunfish_root_loop_compiles_cleanly(self) -> None:
        src = ROOT / "devices/pixel-4a/sunfish-root-loop.c"
        self.assertTrue(src.is_file())
        cc = shutil.which("aarch64-linux-gnu-gcc") or shutil.which("gcc") or shutil.which("cc")
        if not cc:
            self.skipTest("No C compiler available on host")
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "sunfish-root-loop"
            subprocess.run(
                [cc, "-O2", "-Wall", "-Wextra", "-Werror", str(src), "-o", str(out)],
                check=True,
            )
            self.assertTrue(out.is_file())

    def test_normal_vs_debug_build_modes(self) -> None:
        default_nix = (ROOT / "default.nix").read_text()
        self.assertIn('buildMode ? "normal"', default_nix)
        self.assertIn('supportedBuildModes = [ "normal" "debug" ];', default_nix)
        self.assertIn('if buildMode == "debug"', default_nix)

        boot_dbg = (ROOT / "common/modules/boot-debug.nix").read_text()
        self.assertIn('default = spectreBuildMode == "debug";', boot_dbg)
        self.assertIn("config = lib.mkIf cfg.enable {", boot_dbg)
        self.assertIn("spectre-boot-watchdog", boot_dbg)
        self.assertIn("spectre-boot-rescue@", boot_dbg)
        self.assertIn("SpectreDebugStage1", boot_dbg)

        pkg_nix = (ROOT / "common/boot-rescue-pkg.nix").read_text()
        self.assertIn('buildFeatures = [ "debug-hooks" ];', pkg_nix)

        p4a_build = (ROOT / "scripts/build-pixel4a.sh").read_text()
        self.assertIn("build_mode=${BUILD_MODE:-normal}", p4a_build)
        self.assertIn('--argstr buildMode "$build_mode"', p4a_build)

    def test_kernel_submodule_and_configs_in_sync(self) -> None:
        os_src = json.loads((ROOT / "sources.json").read_text())
        self.assertEqual(os_src["kernel"]["submodule"], "codes/kernel")
        self.assertEqual(os_src["kernel"]["repository"], "https://github.com/spectre-oss/spectre-kernel")
        self.assertEqual(os_src["kernel"]["upstream"], "https://github.com/torvalds/linux")
        gitmodules = (REPO / ".gitmodules").read_text()
        self.assertIn("codes/kernel", gitmodules)
        self.assertTrue((ROOT / "kernel/configs/common-nixos.config").is_file())
        self.assertTrue((ROOT / "scripts/build-kernel.sh").is_file())
        self.assertTrue((ROOT / "scripts/update-kernel-upstream.sh").is_file())
        if (KERNEL / "Makefile").is_file():
            subprocess.run(["python3", str(ROOT / "scripts/verify-kernel.py")], check=True)

    def test_shiraz_module_exports_nixos_runtime_loader_and_home_root(self) -> None:
        shiraz_nix = (ROOT / "common/modules/shiraz.nix").read_text()
        shiraz_pkg = (ROOT / "common/shiraz-pkg.nix").read_text()
        wisp_nix = (ROOT / "common/modules/wisp.nix").read_text()
        default_nix = (ROOT / "default.nix").read_text()
        self.assertIn('"/home/spectre/shiraz"', shiraz_nix)
        self.assertIn("SHIRAZ_RUNTIME_LOADER", shiraz_nix)
        self.assertIn("SHIRAZ_PREPEND_LIBRARY_PATH", shiraz_nix)
        self.assertIn("/run/opengl-driver/lib", shiraz_nix)
        self.assertIn("__EGL_VENDOR_LIBRARY_FILENAMES", shiraz_nix)
        self.assertIn("SHIRAZ_EGL_LIBRARY", shiraz_nix)
        self.assertIn("SHIRAZ_LOCAL_LIB_DIR", shiraz_nix)
        self.assertIn("SHIRAZ_FAST_INSPECT", shiraz_nix)
        self.assertIn("SHIRAZ_CACHE_NATIVE_LIBS", shiraz_nix)
        self.assertIn("shirazSandboxExec", shiraz_nix)
        self.assertIn("shirazCli", shiraz_nix)
        self.assertIn("shiraz-preinstall-apks", shiraz_nix)
        self.assertIn("shirazPreinstalledApks", shiraz_nix)
        self.assertIn("system.activationScripts.shirazRuntime", shiraz_nix)
        self.assertIn("$shiraz_root/build/runs", shiraz_nix)
        self.assertIn("$shiraz_root/build/host-sessions", shiraz_nix)
        self.assertIn("$shiraz_root/build/warm-pool", shiraz_nix)
        self.assertIn("$shiraz_root/data/apps", shiraz_nix)
        self.assertIn("pkgs.gst_all_1.gstreamer", shiraz_nix)
        self.assertIn("pkgs.systemdLibs", shiraz_nix)
        self.assertIn("spectreos-shiraz-runtime", shiraz_pkg)
        self.assertIn("libshiraz-power.so", shiraz_pkg)
        self.assertIn("libshiraz-warm-pool.so", shiraz_pkg)
        self.assertIn("shiraz-sandbox-exec", shiraz_pkg)
        self.assertIn("shirazPackage = pkgs.callPackage ./common/shiraz-pkg.nix", default_nix)
        self.assertIn("shirazPreinstalledApks = pkgs.callPackage ./common/shiraz-preinstalled-apks.nix", default_nix)
        self.assertIn("${config.spectre.shiraz.root}", wisp_nix)

        preinstalled = (ROOT / "common/shiraz-preinstalled-apks.nix").read_text()
        self.assertIn("zed.rainxch.githubstore", preinstalled)
        self.assertIn("Komi-Store-1.9.4.apk", preinstalled)
        self.assertIn("org.fdroid.fdroid", preinstalled)
        self.assertIn("org.fdroid.fdroid_2000053.apk", preinstalled)


if __name__ == "__main__":
    unittest.main()
