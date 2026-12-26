#!/usr/bin/env python3
"""Profile phone animations from opt-in Shiraz and Wisp timing events.

Read one app run at a time. Set SHIRAZ_ANIMATION_PROFILE=1 on the daemon
before launching the app. Use WISP_MOTION_PROFILE=1 for DRM flip timestamps.
The two streams share CLOCK_MONOTONIC on Linux. SDL swaps measure app
submission. Wisp measures completed flips for the whole display.

Examples:
  python3 tools/profile-phone-animations.py app-stderr --wisp wisp-log --json
  python3 tools/profile-phone-animations.py --frames frame-stats --from-ms 3000 --duration-ms 1200
"""

import argparse
import json
import math
import os
import re
import statistics
import sys
from bisect import bisect_left, bisect_right
from contextlib import nullcontext
from itertools import pairwise
from pathlib import Path

MAX_EVENTS = 200_000
STARTUP_STAGES = {
    "display_ready",
    "process_ready",
    "app_attached",
    "providers_ready",
    "app_created",
    "activity_created",
    "surface_ready",
}
KINDS = {
    *STARTUP_STAGES,
    "start",
    "down",
    "up",
    "launch",
    "hidden",
    "shown",
    "submit",
    "swap",
    "flip",
    "begin",
    "end",
    "text",
}
MOTIONS = {
    "keyboard_show",
    "keyboard_hide",
    "app_open",
    "app_close",
    "drawer_open",
    "drawer_close",
}
COUNTERS = (
    "decodes",
    "decode_w",
    "decode_h",
    "scaled_w",
    "scaled_h",
    "upload_w",
    "upload_h",
    "measures",
    "shapes",
    "uncached",
    "layouts",
    "lines",
    "narrow_lines",
    "uploads",
    "upload_pixels",
    "flushes",
    "flush_pixels",
    "copies",
    "copy_pixels",
)
FIELDS = {
    "t_us",
    "request_us",
    "launch_us",
    "layout_us",
    "setup_us",
    "draw_us",
    "compose_us",
    "post_us",
    "tick_us",
    "swap_us",
    "running",
    "cached",
    "animated",
    "back",
    "cancelled",
    "seq",
    "up_to_first_ms",
    "launch_ms",
    "layout_draw_ms",
    "font_us",
    "wait_us",
    "shape_us",
    "total_us",
    "bucket",
    "dispatch_us",
    "callbacks_us",
    "pace_us",
    "ui_us",
    "drm_us",
    "render_us",
    "progress",
    *COUNTERS,
    "decode_us",
    "scale_us",
    "upload_us",
    "flush_us",
    "copy_us",
    "measure_us",
    "max_measure_us",
}
NUM = re.compile(r"[0-9]{1,18}\Z")


def number(fields, key):
    raw = fields.get(key, "")
    return int(raw) if NUM.fullmatch(raw) else None


def read_lines(name):
    with (
        nullcontext(sys.stdin.buffer)
        if name == "-"
        else Path(name).open("rb") as stream
    ):
        # Logs are untrusted and may contain private data unrelated to this
        # measurement. Ignore long lines and do not echo raw input on errors.
        while chunk := stream.readline(4097):
            if len(chunk) > 4096:
                while chunk and not chunk.endswith(b"\n"):
                    chunk = stream.readline(4097)
                continue
            yield chunk.decode("ascii", "ignore")


def parse(lines, wisp=False):
    events, legacy, perf = [], [], []
    marker = "WISP_MOTION " if wisp else "SHIRAZ_MOTION "
    for line in lines:
        if len(events) + len(legacy) + len(perf) >= MAX_EVENTS:
            raise ValueError("too many samples, select a shorter recording")
        if marker in line:
            f = dict(
                word.split("=", 1)
                for word in line.split(marker, 1)[1].split()
                if "=" in word
            )
            kind = f.get("event")
            if kind not in KINDS or number(f, "t_us") is None:
                continue
            if (kind in {"flip", "begin", "end"}) != wisp:
                continue
            event = {k: number(f, k) for k in FIELDS if number(f, k) is not None}
            event["event"] = kind
            if f.get("motion") in MOTIONS:
                event["motion"] = f["motion"]
            events.append(event)
        elif not wisp and "SHIRAZ_NAV_TIMING phase=first_frame " in line:
            f = dict(word.split("=", 1) for word in line.split() if "=" in word)
            if number(f, "up_to_first_ms") is not None:
                legacy.append(
                    {
                        "up_to_first_ms": number(f, "up_to_first_ms"),
                        "launch_ms": number(f, "launch_ms"),
                        "layout_draw_ms": number(f, "layout_draw_ms"),
                        "running_at_first_frame": f.get("transition_running") == "true",
                    }
                )
        elif wisp and "PERF anim_fps=" in line:
            match = re.search(
                r"PERF anim_fps=([0-9.]+) total_fps=([0-9.]+) frames=(\d+) missed=(\d+) dropped=(\d+)"
                r" vblank=[0-9.]+ms\(p50=[0-9.]+ p95=([0-9.]+)",
                line,
            )
            if match:
                try:
                    values = list(map(float, match.groups()))
                except ValueError:
                    continue
                if all(math.isfinite(v) for v in values):
                    perf.append(
                        dict(
                            zip(
                                (
                                    "animation_fps",
                                    "total_fps",
                                    "frames",
                                    "missed",
                                    "dropped",
                                    "vblank_p95_ms",
                                ),
                                values,
                            )
                        )
                    )
    events.sort(key=lambda e: e["t_us"])
    return events, legacy, perf


def ms(us):
    return round(us / 1000, 3)


def distribution(times):
    if not times:
        return {}
    values = sorted(times)
    # Nearest rank, retaining outliers for short transitions.
    return {
        f"p{q}_ms": ms(values[math.ceil(q / 100 * len(values)) - 1])
        for q in (50, 95, 99)
    }


def pacing(times, hz):
    intervals = [b - a for a, b in pairwise(times) if b > a]
    report = {"frames": len(times)}
    if not intervals:
        return report
    report.update(distribution(intervals))
    report.update(
        {
            "fps": round(1_000_000 * len(intervals) / sum(intervals), 2),
            "max_ms": ms(max(intervals)),
            "missed_intervals": sum(
                max(0, math.floor(t * hz / 1_000_000 + 0.5) - 1) for t in intervals
            ),
        }
    )
    return report


def startup(events, entry):
    """Split startup into non-overlapping intervals up to the first SDL swap."""
    start = previous = entry["t_us"]
    request = entry.get("request_us")
    report = {}
    if request is not None and 0 < request <= start:
        report["request_to_activity_entry_ms"] = ms(start - request)
    phases = {}
    for event in events:
        time = event["t_us"]
        if time < start:
            continue
        kind = event["event"]
        if kind in {"down", "up", "hidden", "shown"}:
            break
        if kind in STARTUP_STAGES or kind in {"submit", "swap"}:
            if kind in phases:
                continue
            phases[kind] = ms(time - previous)
            previous = time
            if kind in {"submit", "swap"}:
                report["activity_entry_to_first_" + kind + "_ms"] = ms(time - start)
                if "request_to_activity_entry_ms" in report:
                    report["request_to_first_" + kind + "_ms"] = ms(time - request)
            if kind == "swap":
                break
    if phases:
        report["stage_ms"] = phases
    return report


def background_windows(events):
    """Keep inactive time out of frame pacing and measure the next repaint."""
    windows = []
    pending = None
    for event in events:
        kind = event["event"]
        when = event["t_us"]
        if kind == "hidden":
            pending = {
                "hidden_at_us": when,
                "hidden_ms": None,
                "submits": 0,
                "swaps": 0,
                "resume_to_swap_ms": None,
            }
            windows.append(pending)
        elif pending is not None:
            if "shown_at_us" in pending:
                if kind == "swap":
                    pending["resume_to_swap_ms"] = ms(when - pending["shown_at_us"])
                    pending = None
            elif kind == "shown":
                pending["shown_at_us"] = when
                pending["hidden_ms"] = ms(when - pending["hidden_at_us"])
            elif kind in {"submit", "swap"}:
                pending[kind + "s"] += 1
    return windows


def actions(events, hz, window_us, display_times=()):
    starts = [i for i, e in enumerate(events) if e["event"] == "up"]
    reports = []
    for index in starts:
        start = events[index]["t_us"]
        end = start + window_us
        group = []
        for i in range(index + 1, len(events)):
            e = events[i]
            if e["event"] in {"down", "up", "hidden", "shown"} or e["t_us"] > end:
                break
            group.append(e)
        launch = next((e for e in group if e["event"] == "launch"), None)
        first = launch["t_us"] if launch else start
        draws = [e for e in group if e["event"] == "submit" and e["t_us"] >= first]
        swaps = [
            e["t_us"] for e in group if e["event"] == "swap" and e["t_us"] >= first
        ]
        frames = [e["t_us"] for e in draws]
        row = {
            "action": len(reports) + 1,
            "first_submit_ms": ms(frames[0] - start) if frames else None,
            "first_swap_ms": ms(swaps[0] - start) if swaps else None,
            "window_submissions": pacing(frames, hz),
            "window_swaps": pacing(swaps, hz),
        }
        if launch:
            running = [e for e in draws if e.get("running")]
            row["release_to_launch_ms"] = ms(first - start)
            row["launch_ms"] = ms(launch.get("launch_us", 0))
            row["back"] = bool(launch.get("back"))
            row["animation"] = (
                "disabled"
                if not launch.get("animated")
                else "unobserved"
                if not draws
                else "played"
                if len(running) > 1
                else "short"
                if running
                else "skipped"
            )
            row["animated_submissions"] = len(running)
            row["cached_submissions"] = sum(bool(e.get("cached")) for e in draws)
            if running:
                stop = next(
                    (
                        e
                        for e in draws
                        if e["t_us"] >= running[0]["t_us"] and not e.get("running")
                    ),
                    None,
                )
                through = stop["t_us"] if stop else running[-1]["t_us"]
                # The final non-animating frame still needs its own swap. Stop
                # there so caret blinks and other work after motion stay out.
                a = bisect_left(swaps, running[0]["t_us"])
                b = bisect_left(swaps, through)
                motion = swaps[a : b + 1]
                row["motion_complete"] = stop is not None and b < len(swaps)
                row["motion_swaps"] = pacing(motion, hz)
                row["motion_submissions"] = pacing(
                    [t for t in frames if running[0]["t_us"] <= t <= through], hz
                )
                if display_times and motion:
                    # These are all compositor flips in the same interval.
                    # Other surfaces may be included. This is not a buffer ID.
                    lo = bisect_left(display_times, motion[0])
                    hi = bisect_left(display_times, motion[-1])
                    cap = bisect_right(
                        display_times, min(end, motion[-1] + round(3_000_000 / hz))
                    )
                    overlap = display_times[lo : min(hi + 1, cap)]
                    row["concurrent_display"] = pacing(overlap, hz)
                    if overlap:
                        row["next_display_after_release_ms"] = ms(overlap[0] - start)
                row["motion_ms"] = ms(through - running[0]["t_us"])
        if draws:
            keys = ("setup_us", "layout_us", "draw_us", "compose_us", "post_us")
            longest = max(draws, key=lambda e: sum(e.get(k, 0) for k in keys))
            # Compose can change screens without an Activity launch. Keep the
            # slowest callback, upload or decode visible even when that work
            # happens after the first response and before the next layout.
            peaks = {}
            for key in ("callbacks_us", "dispatch_us", "decode_us", "scale_us", "upload_us"):
                peak = max(draws, key=lambda e: e.get(key, 0))
                if peak.get(key):
                    peaks[key.removesuffix("_us")] = {
                        "duration_ms": ms(peak[key]),
                        "submit_ms": ms(peak["t_us"] - start),
                    }
            if peaks:
                row["peak_stages"] = peaks
            for name, frame in (("first_frame", draws[0]), ("longest_render", longest)):
                row[name] = {
                    k.removesuffix("_us") + "_ms": ms(frame[k])
                    for k in keys
                    if k in frame
                }
            row["longest_render_at_ms"] = ms(longest["t_us"] - start)
        measurements = [
            e for e in group if e["event"] == "text" and e.get("total_us", 0) >= 1000
        ]
        if measurements:
            # Measurements can overlap across threads. They cannot be added
            # to the wall time for a frame.
            row["slow_text"] = {
                "count": len(measurements),
                "max_ms": ms(max(e["total_us"] for e in measurements)),
                "by_length": [
                    sum(e.get("bucket") == i for e in measurements) for i in range(1, 5)
                ],
                **{
                    k.removesuffix("_us") + "_ms": ms(
                        sum(e.get(k, 0) for e in measurements)
                    )
                    for k in ("font_us", "wait_us", "shape_us")
                },
            }
        reports.append(row)
    return reports


def slots_between(previous, event, hz):
    if event["event"] == "flip" and "seq" in previous and "seq" in event:
        # A DRM sequence is a wrapping 32-bit vblank counter. Zero may also
        # be a missing sequence. Ignore repeated and implausible deltas.
        delta = (event["seq"] - previous["seq"]) & 0xFFFFFFFF
        if 0 < delta < 10000:
            return delta
    return math.floor((event["t_us"] - previous["t_us"]) * hz / 1_000_000 + 0.5)


def display_pacing(flips, hz):
    report = pacing([e["t_us"] for e in flips], hz)
    if len(flips) > 1:
        report["missed_intervals"] = sum(
            max(0, slots_between(a, b, hz) - 1) for a, b in pairwise(flips)
        )
    return report


def shell(events, hz):
    reports, active = [], {}
    for e in events:
        kind, name = e["event"], e.get("motion")
        if kind == "begin" and name:
            active[name] = (e["t_us"], [])
        elif kind == "flip":
            for _, flips in active.values():
                flips.append(e)
        elif kind == "end" and name in active:
            start, flips = active.pop(name)
            reports.append(
                {
                    "motion": name,
                    "duration_ms": ms(e["t_us"] - start),
                    "first_flip_ms": ms(flips[0]["t_us"] - start) if flips else None,
                    "cancelled": bool(e.get("cancelled")),
                    "display": display_pacing(flips, hz),
                }
            )
    for name, (_, flips) in active.items():
        reports.append(
            {"motion": name, "incomplete": True, "display": display_pacing(flips, hz)}
        )
    return reports


def frame_stats(lines, hz, start_ms, duration_ms, limit=0):
    times, ticks, present = [], [], []
    rows = []
    previous = None
    for line in lines:
        parts = line.split()
        if len(parts) != 7 or parts[5] != "1" or not NUM.fullmatch(parts[0]):
            continue
        try:
            tick, submit, end = [float(parts[i]) for i in (2, 3, 6)]
        except ValueError:
            continue
        if not all(math.isfinite(x) and 0 <= x < 1e10 for x in (tick, submit, end)):
            continue
        if end < start_ms or (
            duration_ms is not None and end >= start_ms + duration_ms
        ):
            continue
        if len(times) >= MAX_EVENTS or (times and end * 1000 <= times[-1]):
            raise ValueError(
                "frame timestamps must increase within a single bounded run"
            )
        times.append(end * 1000)
        ticks.append(tick * 1000)
        present.append(submit * 1000)
        if len(rows) < limit:
            sample = {
                "event": "swap",
                "seq": int(parts[0]),
                "t_us": times[-1],
                "tick_us": ticks[-1],
                "present_us": present[-1],
            }
            rows.append(frame_row(sample, previous, start_ms * 1000, hz, len(rows) + 1))
            previous = sample
    result = {
        "swaps": pacing(times, hz),
        "tick": distribution(ticks),
        "present": distribution(present),
    }
    if limit:
        result["timeline"] = {"frames": rows, "truncated": len(times) > limit}
    return result


FRAME_STAGES = (
    "decode_us",
    "scale_us",
    "upload_us",
    "flush_us",
    "copy_us",
    "measure_us",
    "max_measure_us",
    "dispatch_us",
    "callbacks_us",
    "setup_us",
    "layout_us",
    "draw_us",
    "compose_us",
    "post_us",
    "tick_us",
    "pace_us",
    "swap_us",
    "present_us",
    "ui_us",
    "drm_us",
    "render_us",
)


def frame_row(event, previous, start, hz, index):
    # Keep real inter-frame time. Gaps are measured even when the producer
    # missed several refresh periods. No synthetic frames fill those gaps.
    now = event["t_us"]
    row = {"frame": event.get("seq", index), "at_ms": ms(now - start)}
    if previous is not None:
        elapsed = now - previous["t_us"]
        row["interval_ms"] = ms(elapsed)
        slots = slots_between(previous, event, hz)
        row["missed_intervals"] = max(0, slots - 1)
    for k in FRAME_STAGES:
        if k in event:
            row[k.removesuffix("_us") + "_ms"] = ms(event[k])
    if 0 <= event.get("progress", -1) <= 1000:
        row["progress"] = event["progress"] / 1000
    for k in COUNTERS:
        if k in event:
            row[k] = event[k]
    return row


def app_timeline(events, hz, window_us, limit, action=None, display_times=()):
    rows = []
    down = None
    records = []
    number = 0
    for i, e in enumerate(events):
        if e["event"] == "start" and action == 0:
            records.append((0, i, i))
        elif e["event"] in {"hidden", "shown"}:
            down = None
        elif e["event"] == "down":
            down = i
        elif e["event"] == "up":
            number += 1
            if action is None or number == action:
                records.append((number, down if down is not None else i, i))
            down = None
    for number, begin, release in records:
        start = events[release]["t_us"]
        previous = pending = None
        for i in range(begin + 1, len(events)):
            e = events[i]
            if (
                e["event"] in {"down", "start", "hidden", "shown"}
                or (e["event"] == "up" and i != release)
                or e["t_us"] > start + window_us
            ):
                break
            if e["event"] == "submit":
                pending = e
                continue
            if e["event"] != "swap":
                continue
            if len(rows) >= limit:
                return {"frames": rows, "truncated": True}
            # The Java tick runs synchronously on the SDL presentation thread.
            # A resize or external repaint may swap without a Java traversal.
            row = frame_row(
                {**(pending or {}), **e}, previous, start, hz, len(rows) + 1
            )
            row["action"] = number
            if pending is not None:
                row["submit_ms"] = ms(pending["t_us"] - start)
                row["running"] = bool(pending.get("running"))
                row["cached"] = bool(pending.get("cached"))
                if "pace_us" in e and "swap_us" in e:
                    row["handoff_ms"] = ms(
                        max(
                            0, e["t_us"] - pending["t_us"] - e["pace_us"] - e["swap_us"]
                        )
                    )
            flip = bisect_left(display_times, e["t_us"])
            if (
                flip < len(display_times)
                and display_times[flip] - e["t_us"] <= 3_000_000 / hz
            ):
                row["next_flip_ms"] = ms(display_times[flip] - start)
            rows.append(row)
            previous = e
            pending = None
    return {"frames": rows, "truncated": False}


def shell_timeline(events, hz, limit):
    rows = []
    active = {}
    previous = None
    origin = 0
    for e in events:
        kind, name = e["event"], e.get("motion")
        if kind == "begin" and name:
            if not active:
                previous = None
                origin = e["t_us"]
            active[name] = e["t_us"]
        elif kind == "end" and name in active:
            del active[name]
        elif kind == "flip" and active:
            if len(rows) >= limit:
                return {"frames": rows, "truncated": True}
            row = frame_row(e, previous, origin, hz, len(rows) + 1)
            row["motions"] = sorted(active)
            rows.append(row)
            previous = e
    return {"frames": rows, "truncated": False}


def print_frames(section, timeline):
    columns = ["at_ms", "interval_ms", "missed_intervals", "progress"]
    columns += [k.removesuffix("_us") + "_ms" for k in FRAME_STAGES]
    columns += COUNTERS
    columns += ["handoff_ms", "next_flip_ms"]
    columns = [k for k in columns if any(k in r for r in timeline["frames"])]
    print(section, "frame", *columns)
    for row in timeline["frames"]:
        label = "+".join(row.get("motions", [])) or str(row.get("action", "-"))
        print(
            label,
            row["frame"],
            *(
                f"{row[k]:.3f}" if isinstance(row.get(k), float) else row.get(k, "-")
                for k in columns
            ),
        )
    if timeline["truncated"]:
        print("Frame limit reached")


def write_player(path, report):
    streams = {
        key: report[key]
        for key in ("app_frames", "display_frames", "continuous_frames")
        if key in report
    }
    if not any(item["frames"] for item in streams.values()):
        raise ValueError("no frames to replay in the selected window")
    streams["refresh_hz"] = report["refresh_hz"]
    payload = json.dumps(streams, separators=(",", ":"), allow_nan=False).replace(
        "<", "\\u003c"
    )
    template = Path(__file__).with_name("phone-frames.html").read_text(encoding="utf-8")
    page = template.replace("__PROFILE_DATA__", payload)
    with open(
        path,
        "x",
        opener=lambda name, flags: os.open(name, flags, 0o600),
        encoding="utf-8",
    ) as file:
        file.write(page)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("app", nargs="?", help="Shiraz stderr, or - for stdin")
    parser.add_argument("--wisp", help="Wisp log with motion events or PERF lines")
    parser.add_argument(
        "--frames", help="SHIRAZ_FRAME_STATS data for one continuous gesture"
    )
    parser.add_argument(
        "--from-ms", default=0.0, type=float, help="start relative to the frame loop"
    )
    parser.add_argument("--duration-ms", type=float)
    parser.add_argument(
        "--window-ms", default=900.0, type=float, help="maximum time after each release"
    )
    parser.add_argument("--hz", default=60.0, type=float)
    parser.add_argument("--json", action="store_true")
    parser.add_argument(
        "--html",
        type=Path,
        help="Create a new private HTML file to replay the timing sequence offline",
    )
    parser.add_argument(
        "--timeline",
        action="store_true",
        help="Include the recorded frame sequence with timing in milliseconds",
    )
    parser.add_argument(
        "--action",
        type=int,
        help="Limit app frames to an action (1-based), or 0 for startup",
    )
    parser.add_argument(
        "--frame-limit",
        type=int,
        default=360,
        help="Maximum timeline rows per stream (1–4096)",
    )
    args = parser.parse_args()
    if not 1 <= args.frame_limit <= 4096 or (
        args.action is not None and (args.action < 0 or not args.app)
    ):
        parser.error("invalid action or frame limit")
    if args.action is not None or args.html:
        args.timeline = True
    if not any((args.app, args.wisp, args.frames)):
        parser.error("provide a Shiraz log, Wisp log or frame data")
    if not (
        1 <= args.hz <= 1000
        and 1 <= args.window_ms <= 60000
        and 0 <= args.from_ms < 1e10
    ):
        parser.error("invalid refresh rate or time range")
    if args.duration_ms is not None and not 0 < args.duration_ms < 1e10:
        parser.error("invalid duration")
    if (args.app, args.wisp, args.frames).count("-") > 1:
        parser.error("only one stream can use stdin")
    report = {"refresh_hz": args.hz}
    flips = []
    if args.wisp:
        wisp, _, perf = parse(read_lines(args.wisp), True)
        report["shell"] = shell(wisp, args.hz)
        if args.timeline:
            report["display_frames"] = shell_timeline(wisp, args.hz, args.frame_limit)
        report["compositor_windows"] = perf
        flips = [e["t_us"] for e in wisp if e["event"] == "flip"]
    if args.app:
        events, legacy, _ = parse(read_lines(args.app))
        starts = [e for e in events if e["event"] == "start"]
        if len(starts) > 1:
            parser.error("select a single app run")
        report["background"] = background_windows(events)
        if starts:
            report["startup"] = startup(events, starts[0])
        if args.timeline:
            report["app_frames"] = app_timeline(
                events,
                args.hz,
                args.window_ms * 1000,
                args.frame_limit,
                args.action,
                flips,
            )
        report["actions"] = actions(events, args.hz, args.window_ms * 1000, flips)
        report["navigation"] = legacy
        latencies = [
            r["first_submit_ms"]
            for r in report["actions"]
            if r["first_submit_ms"] is not None
        ]
        if latencies:
            report["median_release_to_submit_ms"] = round(
                statistics.median(latencies), 3
            )
        report["skipped_transitions"] = sum(
            r.get("animation") == "skipped" for r in report["actions"]
        )
        report["single_frame_transitions"] = sum(
            r.get("animation") == "short" for r in report["actions"]
        )
    if args.frames:
        report["continuous"] = frame_stats(
            read_lines(args.frames),
            args.hz,
            args.from_ms,
            args.duration_ms,
            args.frame_limit if args.timeline else 0,
        )
        if args.timeline:
            report["continuous_frames"] = report["continuous"].pop("timeline")
    if args.html:
        write_player(args.html, report)
    if args.json:
        print(json.dumps(report, indent=2, allow_nan=False))
        return
    if "startup" in report:
        print("Startup", report["startup"])
    for row in report.get("background", []):
        print("Background", row)
    for row in report.get("actions", []):
        print(
            f"Tap {row['action']}  first submit {row['first_submit_ms']} ms  first swap {row['first_swap_ms']} ms  "
            f"{row.get('animation', 'in-page')}  {row.get('motion_swaps', row['window_swaps'])}"
        )
        if "longest_render" in row:
            print("  Longest render", row["longest_render"])
        if "slow_text" in row:
            print("  Slow text", row["slow_text"])
    if not report.get("actions"):
        for row in report.get("navigation", []):
            print("Navigation", row)
    for row in report.get("shell", []):
        print(row["motion"], row)
    for row in report.get("compositor_windows", []):
        print("Wisp", row)
    if "continuous" in report:
        print("Continuous gesture", report["continuous"])
    if args.html:
        print("Saved the frame timing player")
        return
    if "continuous_frames" in report:
        print_frames("gesture", report["continuous_frames"])
    if "app_frames" in report:
        print_frames("action", report["app_frames"])
    if "display_frames" in report:
        print_frames("motion", report["display_frames"])


if __name__ == "__main__":
    try:
        main()
    except FileExistsError:
        sys.exit("Use a new output file for the timing player")
    except (ValueError, OSError) as exc:
        sys.exit(
            str(exc)
            if isinstance(exc, ValueError)
            else "Cannot read timing input or write the timing player"
        )
