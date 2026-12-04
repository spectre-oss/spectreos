"""Unit tests for scripts/mask_system_info.py."""

import unittest

import mask_system_info as msi


class MaskSystemInfoTests(unittest.TestCase):
    def setUp(self) -> None:
        self.home_dir = "/home/" + "alice"
        self.other_home = "/Users/" + "bob"
        self.rt_dir = "/run/user/" + "1000/wl"
        self.drm_sysfs = "/sys/class/drm/" + "card0/gt/gt0/metric"
        self.host = msi.HostFingerprint(
            home=self.home_dir,
            user="alice",
            hostname="workstation42",
            cpu_model="Example CPU Model 9000",
            gpu_models=("Example GPU Integrated 100",),
        )

    def test_masks_paths_host_hardware_and_gl_fields(self) -> None:
        sample = (
            f'{{"path": "{self.home_dir}/repo", "other": "{self.other_home}/app", '
            f'"rt": "{self.rt_dir}", "sys": "{self.drm_sysfs}", '
            '"host": "workstation42", "cpu": "Example CPU Model 9000", '
            '"gpu": "Example GPU Integrated 100", '
            '"gl_renderer": "Example GL", "gl_version": "OpenGL ES 3.2"}'
        )
        masked = msi.mask_text(sample, self.host)
        self.assertNotIn(self.home_dir, masked)
        self.assertNotIn(self.other_home, masked)
        self.assertNotIn("workstation42", masked)
        self.assertNotIn("Example CPU Model 9000", masked)
        self.assertNotIn("Example GPU Integrated 100", masked)
        self.assertNotIn("gt0/metric", masked)
        self.assertIn("<HOME>/repo", masked)
        self.assertIn("/Users/<USER>/app", masked)
        self.assertIn("<GL_RENDERER>", masked)
        self.assertIn("<GL_VERSION>", masked)

    def test_allows_placeholder_users_and_clean_diffs(self) -> None:
        clean_diff = (
            "+++ b/README.md\n"
            "@@ -1,0 +1,2 @@\n"
            "+Use /home/user/project or relative paths.\n"
            "+BHOO_PROFILE=/tmp/trace.json\n"
        )
        self.assertEqual(msi.audit_diff(clean_diff, self.host), [])

    def test_flags_leaked_paths_and_hardware_in_added_diff_lines(self) -> None:
        leaky_diff = (
            "+++ b/src/demo.rs\n"
            "@@ -1,1 +1,3 @@\n"
            f"-// removed {self.home_dir}/old\n"
            f'+let p = "{self.home_dir}/project";\n'
            f'+let s = "{self.drm_sysfs}";\n'
            "+// tested on workstation42 with Example GPU Integrated 100\n"
        )
        findings = msi.audit_diff(leaky_diff, self.host)
        self.assertGreaterEqual(len(findings), 4)
        self.assertTrue(all("src/demo.rs:" in item for item in findings))


if __name__ == "__main__":
    unittest.main()
