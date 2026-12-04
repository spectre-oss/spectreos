#!/usr/bin/env python3
"""Reproducible CPU-rendered benchmark & profiler for Settings -> Apps and libbhoo Android lists.

Spawns an isolated headless Weston 15 compositor at a fixed refresh rate (default 60 Hz)
and drives `wisp-list-bench` with Mesa CPU software GLES (`llvmpipe`). Uses Python stdlib only.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
WISP_MANIFEST = ROOT / "codes/apps/wisp/Cargo.toml"
DEFAULT_FONT = Path("/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf")


def build_binary(target_dir: Path, debug_symbols: bool = False) -> Path:
    env = dict(os.environ, CARGO_TARGET_DIR=str(target_dir))
    if debug_symbols:
        env["CARGO_PROFILE_RELEASE_DEBUG"] = "true"
    cmd = [
        "cargo", "build",
        "--manifest-path", str(WISP_MANIFEST),
        "--locked", "--release",
        "--features", "bench",
        "--bin", "wisp-list-bench",
    ]
    subprocess.run(cmd, env=env, check=True)
    return target_dir / "release/wisp-list-bench"


def run_in_weston(
    binary: Path,
    profile: str,
    width: int,
    height: int,
    scale: int,
    refresh_mhz: int,
    bench_args: list[str],
    gprofng_dir: Path | None = None,
    timeout_s: int = 900,
):
    if not shutil.which("weston"):
        raise RuntimeError("weston is required in PATH")
    font = os.environ.get("BHOO_FONT", str(DEFAULT_FONT))
    if not Path(font).is_file():
        raise RuntimeError(f"Font not found at {font}")

    with tempfile.TemporaryDirectory(prefix="bhoo-list-bench-") as tmp:
        root = Path(tmp)
        runtime = root / "runtime"
        cfg = root / "config"
        data = root / "data"
        cache = root / "cache"
        for d in (runtime, cfg, data, cache):
            d.mkdir(parents=True, exist_ok=True)
        runtime.chmod(0o700)

        socket_name = "bhoo-list-bench-0"
        weston_log = root / "weston.log"
        base_env = dict(
            os.environ,
            XDG_RUNTIME_DIR=str(runtime),
            XDG_CONFIG_HOME=str(cfg),
            XDG_DATA_HOME=str(data),
            XDG_CACHE_HOME=str(cache),
            WAYLAND_DISPLAY=socket_name,
            BHOO_FONT=font,
            LIBGL_ALWAYS_SOFTWARE="1",
            GALLIUM_DRIVER="llvmpipe",
            WISP_DISPLAY_CORNER_RADIUS="26",
        )
        if profile == "lowend":
            base_env["LP_NUM_THREADS"] = "1"
        else:
            base_env.pop("LP_NUM_THREADS", None)

        weston_w = max(width * scale + 200, 1200)
        weston_h = max(height * scale + 200, 2000)
        weston = subprocess.Popen(
            [
                "weston",
                "--backend=headless",
                "--renderer=pixman",
                "--no-config",
                "--shell=desktop",
                f"--socket={socket_name}",
                "--idle-time=0",
                f"--width={weston_w}",
                f"--height={weston_h}",
                f"--scale={scale}",
                f"--refresh-rate={refresh_mhz}",
                f"--log={weston_log}",
            ],
            env=base_env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            deadline = time.monotonic() + 10.0
            while not (runtime / socket_name).exists():
                if weston.poll() is not None or time.monotonic() >= deadline:
                    raise RuntimeError(
                        weston_log.read_text() if weston_log.exists() else "Weston failed to start"
                    )
                time.sleep(0.05)

            cmd = [
                str(binary),
                "--width", str(width),
                "--height", str(height),
                "--scale", str(scale),
                "--profile-label", profile,
                "--require-software",
                *bench_args,
            ]
            if gprofng_dir is not None:
                er_dir = gprofng_dir / f"profile_{profile}.er"
                if er_dir.exists():
                    shutil.rmtree(er_dir)
                cmd = ["gprofng", "collect", "app", "-p", "on", "-o", str(er_dir), "--", *cmd]
            run_env = dict(base_env)
            if profile == "lowend":
                if shutil.which("taskset"):
                    cmd = ["taskset", "-c", "0", *cmd]
                if shutil.which("systemd-run") and gprofng_dir is None:
                    probe = subprocess.run(
                        ["systemd-run", "--user", "--scope", "-p", "CPUQuota=100%", "true"],
                        stdout=subprocess.DEVNULL,
                        stderr=subprocess.DEVNULL,
                    )
                    if probe.returncode == 0:
                        inner_env = [
                            "env",
                            f"XDG_RUNTIME_DIR={runtime}",
                            f"XDG_CONFIG_HOME={cfg}",
                            f"XDG_DATA_HOME={data}",
                            f"XDG_CACHE_HOME={cache}",
                            f"WAYLAND_DISPLAY={socket_name}",
                            f"BHOO_FONT={font}",
                            "LIBGL_ALWAYS_SOFTWARE=1",
                            "GALLIUM_DRIVER=llvmpipe",
                            "LP_NUM_THREADS=1",
                            "WISP_DISPLAY_CORNER_RADIUS=26",
                        ]
                        cmd = [
                            "systemd-run", "--user", "--scope",
                            "-p", "CPUQuota=100%", "--quiet",
                            "--", *inner_env, *cmd,
                        ]
                        run_env = dict(os.environ)

            res = subprocess.run(
                cmd,
                env=run_env,
                capture_output=True,
                text=True,
                timeout=timeout_s,
            )
            if res.returncode != 0:
                raise RuntimeError(
                    f"wisp-list-bench failed (exit={res.returncode}):\nSTDOUT:\n{res.stdout}\nSTDERR:\n{res.stderr}"
                )
            json_line = None
            for line in reversed(res.stdout.splitlines()):
                s = line.strip()
                if s.startswith("{") and s.endswith("}"):
                    json_line = s
                    break
            if json_line is None:
                raise RuntimeError(
                    f"No JSON output from wisp-list-bench:\nSTDOUT:\n{res.stdout}\nSTDERR:\n{res.stderr}"
                )
            return json.loads(json_line)
        finally:
            weston.terminate()
            try:
                weston.wait(timeout=5)
            except subprocess.TimeoutExpired:
                weston.kill()
                weston.wait()


def format_markdown(report: dict) -> str:
    env = report["env"]
    lines = [
        f"### Profile: `{report['profile']}` (telemetry=`{report['telemetry']}`)",
        "",
        f"- **Renderer**: `{env['gl_renderer']}` (`{env['gl_version']}`)",
        f"- **CPU**: `{env['cpu_model']}` ({env['logical_cores']} logical cores, affinity `{env['affinity_cpus']}`, `LP_NUM_THREADS={env['lp_num_threads']}`)",
        f"- **Output**: logical `{env['logical_size'][0]}x{env['logical_size'][1]}` @ scale `{env['scale']}` -> physical `{env['phys_size'][0]}x{env['phys_size'][1]}`, `{env['output_refresh_hz']:.2f} Hz` (budget `{1000.0 / env['output_refresh_hz']:.2f} ms`, `wp_presentation={env['wp_presentation']}`)",
        f"- **Repeats**: `{env['repeats']}`",
        "",
        "#### Startup (Cold Setup + First Frame)",
        "",
        "| Scenario | Rows | Setup (ms) | First Frame (ms) | CPU (ms) | UI (ms) | Render (ms) | Built | Measured | Retained Rows (Ctrl) | Retained KB | Allocs | RSS (MB) |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for s in report["scenarios"]:
        st = s["startup_summary"]
        lines.append(
            f"| `{s['id']}` | {s['rows']} | {st['median_setup_ms']:.2f} | {st['median_first_frame_ms']:.2f} | "
            f"{st['median_cpu_process_ms']:.2f} | {st['median_ui_ms']:.2f} | {st['median_render_total_ms']:.2f} | "
            f"{st['median_rows_built']} | {st['median_rows_measured']} | "
            f"{st['peak_retained_rows']} ({st['peak_retained_control_rows']}) | {st['peak_retained_bytes'] / 1024.0:.1f} | "
            f"{st['median_rust_alloc_count']} | {st['max_rss_kb'] / 1024.0:.1f} |"
        )
    lines.append("")

    for key, title in [("cold_summary", "Cold-Cache Scroll (Slow Drag + Fast Fling + Reversal)"),
                       ("warm_summary", "Warm-Cache Scroll (Slow Drag + Fast Fling + Reversal)")]:
        lines.append(f"#### {title}")
        lines.append("")
        lines.append(
            "| Scenario | Avg FPS | p50 (ms) | p95 (ms) | p99 (ms) | Missed | CPU/scroll (ms) | CPU/f (ms) | UI mean/p95 (ms) | Render (ms) | Built | Meas | Hits | Clones | Retained Rows (Ctrl) | Retained KB | Allocs |"
        )
        lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for s in report["scenarios"]:
            m = s[key]
            lines.append(
                f"| `{s['id']}` | {m['median_avg_fps']:.1f} | {m['pooled_p50_ms']:.2f} | {m['pooled_p95_ms']:.2f} | {m['pooled_p99_ms']:.2f} | "
                f"{m['total_missed_deadlines']}/{m['total_presented_frames']} ({m['median_missed_deadline_pct']:.1f}%) | "
                f"{m['median_cpu_process_ms']:.1f} | {m['median_cpu_ms_per_frame']:.2f} | "
                f"{m['median_ui_ms']:.2f}/{m['median_ui_p95_ms']:.2f} | {m['median_render_total_ms']:.2f} | "
                f"{m['median_rows_built']} | {m['median_rows_measured']} | {m['median_measure_cache_hits']} | "
                f"{m['median_row_state_clones']} | {m['peak_retained_rows']} ({m['peak_retained_control_rows']}) | "
                f"{m['peak_retained_bytes'] / 1024.0:.1f} | {m['median_rust_alloc_count']} |"
            )
        lines.append("")
    return "\n".join(lines)


def main():
    ap = argparse.ArgumentParser(description="Run reproducible libbhoo & Settings Apps list benchmarks.")
    ap.add_argument("--target-dir", type=Path, default=ROOT / "dist/cargo/bhoo-list-bench")
    ap.add_argument("--skip-build", action="store_true")
    ap.add_argument("--profile", choices=["host", "lowend", "both"], default="both")
    ap.add_argument("--repeats", type=int, default=3)
    ap.add_argument("--width", type=int, default=400)
    ap.add_argument("--height", type=int, default=832)
    ap.add_argument("--scale", type=int, default=2)
    ap.add_argument("--refresh-mhz", type=int, default=60000)
    ap.add_argument("--scenarios", type=str, default="")
    ap.add_argument("--telemetry", choices=["full", "minimal"], default="full")
    ap.add_argument("--output", type=Path, default=None)
    ap.add_argument("--gprofng", action="store_true")
    args = ap.parse_args()

    binary = (
        args.target_dir / "release/wisp-list-bench"
        if args.skip_build
        else build_binary(args.target_dir, debug_symbols=args.gprofng)
    )

    profiles = ["host", "lowend"] if args.profile == "both" else [args.profile]
    if args.output is not None:
        args.output.mkdir(parents=True, exist_ok=True)

    md_parts = []
    for prof in profiles:
        bench_args = ["--repeats", str(args.repeats), "--telemetry", args.telemetry]
        if args.scenarios:
            bench_args += ["--scenarios", args.scenarios]
        gprof_dir = args.output if args.gprofng else None
        report = run_in_weston(
            binary,
            prof,
            args.width,
            args.height,
            args.scale,
            args.refresh_mhz,
            bench_args,
            gprofng_dir=gprof_dir,
            timeout_s=1200,
        )
        if args.output is not None:
            (args.output / f"{prof}.json").write_text(json.dumps(report, indent=2))
        md = format_markdown(report)
        md_parts.append(md)
        print(md)
        if args.gprofng and gprof_dir is not None:
            er_dir = gprof_dir / f"profile_{prof}.er"
            funcs = subprocess.run(
                ["gprofng", "display", "text", "-functions", "-limit", "40", str(er_dir)],
                capture_output=True,
                text=True,
                check=True,
            )
            (gprof_dir / f"gprofng_functions_{prof}.txt").write_text(funcs.stdout)
            print(f"\n=== gprofng top functions ({prof}) ===\n{funcs.stdout}")

    if args.output is not None and md_parts:
        (args.output / "summary.md").write_text("\n\n".join(md_parts))


if __name__ == "__main__":
    main()
