"""Opt-in phone timing format regression tests. No real device data is used."""

import json
import runpy
import tempfile
import unittest
from pathlib import Path

PROFILE = runpy.run_path(str(Path(__file__).with_name("profile-phone-animations.py")))


def samples(*rows, wisp=False):
    prefix = "WISP_MOTION " if wisp else "SHIRAZ_MOTION "
    return PROFILE["parse"]((prefix + "event=" + row for row in rows), wisp)[0]


class AnimationAnalysis(unittest.TestCase):
    def test_same_activity_reports_work_after_first_response(self):
        events = samples(
            "up t_us=5",
            "submit t_us=15 dispatch_us=2",
            "swap t_us=25",
            "submit t_us=160005 dispatch_us=50000 decode_us=17000 scale_us=60000 "
            "decode_w=256 decode_h=512 scaled_w=512 scaled_h=1024 upload_us=8000 "
            "upload_w=512 upload_h=1024 decodes=1 filename=private",
            "swap t_us=162005",
        )
        action = PROFILE["actions"](events, 60, 900000)[0]
        self.assertNotIn("launch_ms", action)
        self.assertEqual(action["first_swap_ms"], 0.02)
        self.assertEqual(action["peak_stages"]["dispatch"], {"duration_ms": 50, "submit_ms": 160})
        self.assertEqual(action["peak_stages"]["upload"]["duration_ms"], 8)
        row = PROFILE["app_timeline"](events, 60, 900000, 10)["frames"][1]
        self.assertEqual((row["decode_ms"], row["scale_ms"]), (17, 60))
        self.assertEqual((row["decode_w"], row["upload_h"]), (256, 1024))
        self.assertNotIn("filename", row)

    def test_request_to_swap_counts_each_startup_interval_once(self):
        events = samples(
            "start t_us=3000 request_us=1000",
            "display_ready t_us=5000",
            "app_created t_us=9000",
            "submit t_us=18000",
            "submit t_us=19000",
            "swap t_us=21000",
            "swap t_us=28000",
        )
        report = PROFILE["startup"](events, events[0])
        self.assertEqual(report["request_to_activity_entry_ms"], 2)
        self.assertEqual(report["activity_entry_to_first_swap_ms"], 18)
        self.assertEqual(report["request_to_first_submit_ms"], 17)
        self.assertEqual(report["request_to_first_swap_ms"], 20)
        self.assertEqual(report["stage_ms"]["submit"], 9)
        self.assertEqual(sum(report["stage_ms"].values()), 18)
        events = samples("start t_us=10 request_us=11", "down t_us=12", "swap t_us=14")
        self.assertEqual(PROFILE["startup"](events, events[0]), {})

    def test_inactive_time_never_counts_as_dropped_animation_frames(self):
        events = samples(
            "up t_us=5",
            "swap t_us=15 seq=1",
            "hidden t_us=20",
            "submit t_us=100",
            "swap t_us=200 seq=2",
            "shown t_us=500020",
            "submit t_us=504020",
            "swap t_us=508020 seq=3",
            "hidden t_us=600000",
        )
        a, b = PROFILE["background_windows"](events)
        self.assertEqual((a["hidden_ms"], a["resume_to_swap_ms"]), (500, 8))
        self.assertEqual((a["submits"], a["swaps"]), (1, 1))
        self.assertIsNone(b["hidden_ms"])
        self.assertEqual(b["swaps"], 0)
        result = PROFILE["app_timeline"](events, 60, 900000, 10)
        self.assertEqual([row["frame"] for row in result["frames"]], [1])
        report = PROFILE["actions"](events, 60, 900000)
        self.assertEqual(report[0]["window_swaps"]["frames"], 1)

    def test_real_sequence_keeps_press_and_render_durations(self):
        events = samples(
            "down t_us=5",
            "submit t_us=505 setup_us=10",
            "swap t_us=1005 seq=61 tick_us=300 swap_us=70",
            "up t_us=2005",
            "submit t_us=50505 progress=220 running=1 dispatch_us=28000 draw_us=2000",
            "swap t_us=51005 seq=62 pace_us=100 swap_us=200",
            "swap t_us=67672 seq=63",
            "down t_us=70000",
            "up t_us=72000",
            "swap t_us=75000 seq=65",
        )
        report = PROFILE["app_timeline"](events, 60, 900000, 3, 1, [51000, 53600])
        a, b, c = report["frames"]
        self.assertEqual(a["at_ms"], -1)
        self.assertEqual(b["frame"], 62)
        self.assertEqual(b["missed_intervals"], 2)
        self.assertEqual(b["progress"], 0.22)
        self.assertEqual(b["handoff_ms"], 0.2)
        self.assertEqual(b["dispatch_ms"], 28)
        self.assertEqual(b["next_flip_ms"], 51.595)
        self.assertNotIn("submit_ms", c)
        self.assertFalse(report["truncated"])
        self.assertTrue(PROFILE["app_timeline"](events, 60, 900000, 3)["truncated"])

    def test_display_sequence_uses_hardware_refresh_slots(self):
        events = samples(
            "begin t_us=0 motion=drawer_open",
            "flip t_us=10000 seq=4294967295 progress=115",
            "flip t_us=40000 seq=2 progress=300 ui_us=1240 drm_us=3520",
            "end t_us=40000 motion=drawer_open",
            "flip t_us=75000 seq=4",
            wisp=True,
        )
        a, b = PROFILE["shell_timeline"](events, 60, 10)["frames"]
        self.assertNotIn("interval_ms", a)
        self.assertEqual(b["missed_intervals"], 2)
        self.assertEqual(b["ui_ms"], 1.24)
        self.assertEqual(b["motions"], ["drawer_open"])
        self.assertEqual(
            PROFILE["shell"](events, 60)[0]["display"]["missed_intervals"], 2
        )

    def test_overlapping_display_motions_share_one_continuous_clock(self):
        events = samples(
            "begin t_us=5 motion=keyboard_hide",
            "flip t_us=8005 seq=42",
            "begin t_us=12005 motion=app_close",
            "flip t_us=24005 seq=43",
            "end t_us=24005 motion=keyboard_hide",
            "flip t_us=40005 seq=44",
            wisp=True,
        )
        timeline = PROFILE["shell_timeline"](events, 60, 10)
        self.assertEqual([frame["at_ms"] for frame in timeline["frames"]], [8, 24, 40])
        self.assertEqual(timeline["frames"][-1]["motions"], ["app_close"])

    def test_startup_is_separate_from_taps(self):
        events = samples(
            "start t_us=5",
            "submit t_us=350000 upload_us=7000 upload_pixels=34723",
            "swap t_us=350005 seq=1",
            "down t_us=400000",
            "up t_us=405000",
            "swap t_us=425000 seq=2",
        )
        timeline = PROFILE["app_timeline"](events, 60, 900000, 10, 0)
        (first,) = timeline["frames"]
        self.assertEqual(first["at_ms"], 350)
        self.assertEqual(first["upload_ms"], 7)
        self.assertEqual(first["upload_pixels"], 34723)
        (tap,) = PROFILE["app_timeline"](events, 60, 900000, 10)["frames"]
        self.assertEqual(tap["at_ms"], 20)
        self.assertNotIn("upload_ms", tap)

    def test_text_profile_and_max_render_use_numeric_samples(self):
        events = samples(
            "up t_us=1",
            "submit t_us=10 draw_us=9",
            "text t_us=1010 total_us=1000 shape_us=800 wait_us=150 font_us=50 bucket=2",
            "submit t_us=1300 draw_us=1200",
        )
        row = PROFILE["actions"](events, 60, 900000)[0]
        self.assertEqual(row["slow_text"]["shape_ms"], 0.8)
        self.assertEqual(row["slow_text"]["by_length"], [0, 1, 0, 0])
        self.assertEqual(row["longest_render"]["draw_ms"], 1.2)

    def test_motion_excludes_idle_and_unrelated_frames(self):
        events = samples(
            "up t_us=5",
            "submit t_us=50 running=0",
            "swap t_us=80",
            "launch t_us=105 launch_us=45000 animated=1 back=0",
            "submit t_us=50005 running=1 draw_us=1200",
            "swap t_us=50105",
            "swap t_us=66772",
            "submit t_us=66672 running=1 cached=1",
            "submit t_us=100005 running=0 cached=1",
            "swap t_us=100105",
            "swap t_us=101000",
            "swap t_us=800005",
            "down t_us=810005",
            "up t_us=870005",
        )
        row, empty = PROFILE["actions"](
            events, 60, 900000, [100, 52000, 68667, 102000, 119000]
        )
        self.assertEqual(row["first_submit_ms"], 50)
        self.assertEqual(row["first_swap_ms"], 50.1)
        self.assertEqual(row["first_frame"], {"draw_ms": 1.2})
        self.assertEqual(row["animation"], "played")
        self.assertTrue(row["motion_complete"])
        self.assertEqual(row["motion_swaps"]["frames"], 3)
        self.assertEqual(row["motion_swaps"]["missed_intervals"], 1)
        self.assertEqual(row["motion_swaps"]["fps"], 40)
        self.assertEqual(row["concurrent_display"]["frames"], 3)
        self.assertEqual(row["cached_submissions"], 2)
        self.assertIsNone(empty["first_submit_ms"])

    def test_delayed_or_disabled(self):
        for animated, running, kind in [
            (1, None, "unobserved"),
            (0, 0, "disabled"),
            (1, 0, "skipped"),
            (1, 1, "short"),
        ]:
            events = samples(
                "up t_us=100",
                f"launch t_us=101 animated={animated}",
                f"submit t_us={1001 if running is None else 200} running={running}",
            )
            report = PROFILE["actions"](events, 60, 900)
            self.assertEqual(report[0]["animation"], kind)
            if running:
                self.assertFalse(report[0]["motion_complete"])

    def test_wisp_uses_completed_flips_once(self):
        events = samples(
            "begin t_us=0 motion=keyboard_show",
            "flip t_us=8000 seq=121",
            "flip t_us=24667 seq=122",
            "end t_us=27000 motion=keyboard_show cancelled=1",
            "begin t_us=28000 motion=keyboard_hide",
            "flip t_us=41334 seq=123",
            "begin t_us=45678 motion=sensitive",
            wisp=True,
        )
        a, b = PROFILE["shell"](events, 60)
        self.assertEqual(a["first_flip_ms"], 8)
        self.assertEqual(a["display"]["fps"], 60)
        self.assertTrue(a["cancelled"])
        self.assertTrue(b["incomplete"])
        self.assertEqual(b["display"]["frames"], 1)
        self.assertNotIn("sensitive", json.dumps(events))

    def test_offline_timing_player_is_private_and_never_overwrites(self):
        events = samples("up t_us=5 ignored=private", "swap t_us=50 seq=2")
        frames = PROFILE["app_timeline"](events, 60, 900000, 10)
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "player.html"
            report = {"refresh_hz": 60, "app_frames": frames, "unrelated": "untrusted"}
            PROFILE["write_player"](path, report)
            page = path.read_text()
            self.assertNotIn("untrusted", page)
            self.assertNotIn("ignored=private", page)
            self.assertNotIn("__PROFILE_DATA__", page)
            self.assertIn('"frame":2', page)
            self.assertEqual(path.stat().st_mode & 0o077, 0)
            with self.assertRaises(FileExistsError):
                PROFILE["write_player"](path, report)
            with self.assertRaises(ValueError):
                PROFILE["write_player"](path, {"refresh_hz": 60})

    def test_reader_numeric_fields_only(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "input"
            path.write_bytes(
                b"X" * 5100 + b"SHIRAZ_MOTION event=up t_us=500\n"
                b"SHIRAZ_MOTION event=unknown t_us=1300\n"
                b"SHIRAZ_MOTION event=up t_us=nan\n"
                b"SHIRAZ_MOTION event=up t_us=1200 text=private\n"
                b"SHIRAZ_NAV_TIMING phase=first_frame up_to_first_ms=99 launch_ms=11 transition_running=true\n"
            )
            events, legacy, _ = PROFILE["parse"](PROFILE["read_lines"](path))
            self.assertEqual(events, [{"t_us": 1200, "event": "up"}])
            self.assertEqual(legacy[0]["up_to_first_ms"], 99)
            self.assertTrue(legacy[0]["running_at_first_frame"])

    def test_frame_stats_keep_only_presented_rows_in_range(self):
        data = [
            "0 0 2 3 1 1 10",
            "1 0 4 5 1 1 20",
            "2 0 6 7 1 0 30",
            "3 0 4 5 1 1 36.667",
            "4 0 6 7 1 1 40",
        ]
        window = PROFILE["frame_stats"](data, 60, 20, 20)
        self.assertEqual(window["swaps"]["fps"], 60)
        self.assertEqual(window["tick"]["p50_ms"], 4)
        rows = PROFILE["frame_stats"](data, 60, 20, 20, 10)["timeline"]
        self.assertEqual([frame["frame"] for frame in rows["frames"]], [1, 3])
        self.assertEqual(rows["frames"][0]["at_ms"], 0)
        self.assertEqual(rows["frames"][1]["interval_ms"], 16.667)
        self.assertEqual(rows["frames"][1]["present_ms"], 5)
        self.assertFalse(rows["truncated"])
        self.assertTrue(
            PROFILE["frame_stats"](data, 60, 20, 20, 1)["timeline"]["truncated"]
        )
        with self.assertRaises(ValueError):
            PROFILE["frame_stats"](data + data, 60, 0, None)


if __name__ == "__main__":
    unittest.main()
