#!/usr/bin/env python3
"""Reproducible software-rendering benchmark, profiler, and visual-diff runner for Wisp animations.

Spawns an isolated headless Weston 15 compositor at a fixed refresh rate (default 60 Hz)
and drives `wisp-bench` with Mesa CPU software GLES (`llvmpipe`). Uses Python stdlib only.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
WISP_MANIFEST = ROOT / "codes/apps/wisp/Cargo.toml"
DEFAULT_FONT = Path("/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf")


def read_ppm(path: Path):
    with path.open("rb") as f:
        magic = f.readline().strip()
        if magic != b"P6":
            raise ValueError(f"{path}: expected P6 PPM, got {magic!r}")
        line = f.readline()
        while line.startswith(b"#"):
            line = f.readline()
        w, h = map(int, line.split())
        maxval = int(f.readline().strip())
        if maxval != 255:
            raise ValueError(f"{path}: expected maxval 255, got {maxval}")
        data = f.read()
        expected = w * h * 3
        if len(data) != expected:
            raise ValueError(f"{path}: expected {expected} bytes, got {len(data)}")
        return w, h, data


def compare_capture_dirs(before_dir: Path, after_dir: Path):
    before_files = sorted(before_dir.glob("*.ppm"))
    if not before_files:
        raise RuntimeError(f"No .ppm captures found in {before_dir}")
    results = []
    for bf in before_files:
        af = after_dir / bf.name
        if not af.exists():
            raise RuntimeError(f"Missing matching after-capture: {af}")
        bw, bh, bdata = read_ppm(bf)
        aw, ah, adata = read_ppm(af)
        if (bw, bh) != (aw, ah):
            raise RuntimeError(f"Dimension mismatch for {bf.name}: {(bw, bh)} vs {(aw, ah)}")
        total_px = bw * bh
        max_ch_diff = 0
        sum_ch_diff = 0
        gt0 = 0
        gt2 = 0
        gt8 = 0
        gt16 = 0
        bmv = memoryview(bdata)
        amv = memoryview(adata)
        if bdata != adata:
            for i in range(0, len(bdata), 3):
                dr = abs(bmv[i] - amv[i])
                dg = abs(bmv[i + 1] - amv[i + 1])
                db = abs(bmv[i + 2] - amv[i + 2])
                m = dr if dr >= dg else dg
                if db > m:
                    m = db
                if m > 0:
                    gt0 += 1
                    sum_ch_diff += dr + dg + db
                    if m > max_ch_diff:
                        max_ch_diff = m
                    if m > 2:
                        gt2 += 1
                    if m > 8:
                        gt8 += 1
                    if m > 16:
                        gt16 += 1
        results.append({
            "frame": bf.stem,
            "width": bw,
            "height": bh,
            "total_pixels": total_px,
            "max_channel_diff": max_ch_diff,
            "mean_channel_diff": round(sum_ch_diff / (total_px * 3), 5),
            "diff_gt0_px": gt0,
            "diff_gt0_pct": round(gt0 * 100.0 / total_px, 4),
            "diff_gt2_px": gt2,
            "diff_gt2_pct": round(gt2 * 100.0 / total_px, 4),
            "diff_gt8_px": gt8,
            "diff_gt8_pct": round(gt8 * 100.0 / total_px, 4),
            "diff_gt16_px": gt16,
            "diff_gt16_pct": round(gt16 * 100.0 / total_px, 4),
        })
    return results


def build_binary(target_dir: Path, debug_symbols: bool = False) -> Path:
    env = dict(os.environ, CARGO_TARGET_DIR=str(target_dir))
    if debug_symbols:
        env["CARGO_PROFILE_RELEASE_DEBUG"] = "true"
    cmd = [
        "cargo", "build",
        "--manifest-path", str(WISP_MANIFEST),
        "--locked", "--release",
        "--features", "bench",
        "--bin", "wisp-bench",
    ]
    subprocess.run(cmd, env=env, check=True)
    return target_dir / "release/wisp-bench"


def run_in_weston(
    binary: Path,
    profile: str,
    width: int,
    height: int,
    scale: int,
    refresh_mhz: int,
    bench_args: list[str],
    gprofng_dir: Path | None = None,
    timeout_s: int = 300,
):
    if not shutil.which("weston"):
        raise RuntimeError("weston is required in PATH")
    font = os.environ.get("BHOO_FONT", str(DEFAULT_FONT))
    if not Path(font).is_file():
        raise RuntimeError(f"Font not found at {font}")

    with tempfile.TemporaryDirectory(prefix="wisp-bench-") as tmp:
        root = Path(tmp)
        runtime = root / "runtime"
        cfg = root / "config"
        data = root / "data"
        cache = root / "cache"
        for d in (runtime, cfg, data, cache):
            d.mkdir(parents=True, exist_ok=True)
        runtime.chmod(0o700)

        socket_name = "wisp-bench-0"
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
                        # Keep host XDG_RUNTIME_DIR for systemd-run, override inside the scoped process.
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
                    f"wisp-bench failed (exit={res.returncode}):\nSTDOUT:\n{res.stdout}\nSTDERR:\n{res.stderr}"
                )
            # Find the JSON payload line on stdout.
            json_line = None
            for line in reversed(res.stdout.splitlines()):
                s = line.strip()
                if s.startswith("{") and s.endswith("}"):
                    json_line = s
                    break
            if json_line is None:
                raise RuntimeError(f"No JSON output from wisp-bench:\nSTDOUT:\n{res.stdout}\nSTDERR:\n{res.stderr}")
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
    lines = []
    lines.append(f"### Profile: `{report['profile']}` (telemetry=`{report['telemetry']}`)")
    lines.append("")
    lines.append(
        f"- **Renderer**: `{env['gl_renderer']}` (`{env['gl_version']}`)"
    )
    lines.append(
        f"- **CPU**: `{env['cpu_model']}` ({env['logical_cores']} logical cores, affinity `{env['affinity_cpus']}`, `LP_NUM_THREADS={env['lp_num_threads']}`)"
    )
    lines.append(
        f"- **Output**: logical `{env['logical_size'][0]}×{env['logical_size'][1]}` @ scale `{env['scale']}` -> physical `{env['phys_size'][0]}×{env['phys_size'][1]}`, `{env['output_refresh_hz']:.2f} Hz` (budget `{1000.0 / env['output_refresh_hz']:.2f} ms`, `wp_presentation={env['wp_presentation']}`)"
    )
    lines.append(
        f"- **Workload**: `anim_scale={env['anim_scale']}x`, warmup `{env['warmup']}`, repeats `{env['repeats']}`"
    )
    lines.append("")

    for cat, heading in [
        ("single_transition", "Single-Transition Results"),
        ("continuous_stress", "Continuous Stress Results"),
    ]:
        items = [s for s in report["scenarios"] if s["category"] == cat]
        if not items:
            continue
        lines.append(f"#### {heading}")
        lines.append("")
        lines.append(
            "| Scenario | Style | Scene | Avg FPS | p50 (ms) | p95 (ms) | p99 (ms) | Missed Deadlines | CPU/anim (ms) | CPU/frame (ms) | UI (ms) | Render (ms) | Submit (ms) | Cmds | Quads | Layers |"
        )
        lines.append("|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for s in items:
            m = s["summary"]
            lines.append(
                f"| `{s['id']}` | {s['style']} | {s['scene']} | {m['median_avg_fps']:.1f} | "
                f"{m['pooled_p50_ms']:.2f} | {m['pooled_p95_ms']:.2f} | {m['pooled_p99_ms']:.2f} | "
                f"{m['total_missed_deadlines']}/{m['total_presented_frames']} ({m['median_missed_deadline_pct']:.1f}%) | "
                f"{m['median_cpu_process_ms']:.1f} | {m['median_cpu_ms_per_frame']:.2f} | "
                f"{m['median_ui_ms']:.2f} | {m['median_render_total_ms']:.2f} | {m['median_submit_ms']:.2f} | "
                f"{m['median_cmds']:.0f} | {m['median_quads']:.0f} | {m['median_layers']:.1f} |"
            )
        lines.append("")
    return "\n".join(lines)


def main():
    ap = argparse.ArgumentParser(description="Run reproducible Wisp software-rendering benchmarks.")
    ap.add_argument("--target-dir", type=Path, default=ROOT / "dist/cargo/wisp-anim-bench")
    ap.add_argument("--skip-build", action="store_true")
    ap.add_argument("--profile", choices=["host", "lowend", "both"], default="both")
    ap.add_argument("--repeats", type=int, default=5)
    ap.add_argument("--warmup", type=int, default=1)
    ap.add_argument("--width", type=int, default=400)
    ap.add_argument("--height", type=int, default=832)
    ap.add_argument("--scale", type=int, default=2)
    ap.add_argument("--refresh-mhz", type=int, default=60000)
    ap.add_argument("--scenarios", type=str, default="")
    ap.add_argument("--output", type=Path, default=None)
    ap.add_argument("--overhead-check", action="store_true")
    ap.add_argument("--gprofng", action="store_true")
    ap.add_argument("--capture-dir", type=Path, default=None)
    ap.add_argument("--compare-captures", type=Path, default=None)
    args = ap.parse_args()

    binary = (
        args.target_dir / "release/wisp-bench"
        if args.skip_build
        else build_binary(args.target_dir, debug_symbols=args.gprofng)
    )

    if args.capture_dir is not None:
        info = run_in_weston(
            binary,
            "host",
            args.width,
            args.height,
            args.scale,
            args.refresh_mhz,
            ["--capture-dir", str(args.capture_dir)],
        )
        print(json.dumps(info, indent=2))
        if args.compare_captures is not None:
            diffs = compare_capture_dirs(args.compare_captures, args.capture_dir)
            diff_out = args.capture_dir / "visual_diff.json"
            diff_out.write_text(json.dumps(diffs, indent=2))
            print("\n| Frame | Max RGB Diff | Mean Diff | >0 px (%) | >2 px (%) | >16 px (%) |")
            print("|---|---:|---:|---:|---:|---:|")
            for r in diffs:
                print(
                    f"| `{r['frame']}` | {r['max_channel_diff']} | {r['mean_channel_diff']:.4f} | "
                    f"{r['diff_gt0_pct']:.3f}% | {r['diff_gt2_pct']:.3f}% | {r['diff_gt16_pct']:.3f}% |"
                )
        return

    profiles = ["host", "lowend"] if args.profile == "both" else [args.profile]
    if args.output is not None:
        args.output.mkdir(parents=True, exist_ok=True)

    if args.overhead_check:
        for prof in profiles:
            base_args = ["--repeats", str(args.repeats), "--warmup", str(args.warmup)]
            if args.scenarios:
                base_args += ["--scenarios", args.scenarios]
            full = run_in_weston(binary, prof, args.width, args.height, args.scale, args.refresh_mhz, [*base_args, "--telemetry", "full"])
            minimal = run_in_weston(binary, prof, args.width, args.height, args.scale, args.refresh_mhz, [*base_args, "--telemetry", "minimal"])
            out = {"profile": prof, "full": full, "minimal": minimal}
            if args.output is not None:
                (args.output / f"overhead_{prof}.json").write_text(json.dumps(out, indent=2))
            print(f"=== Instrumentation Overhead ({prof}) ===")
            for f_s, m_s in zip(full["scenarios"], minimal["scenarios"]):
                fm, mm = f_s["summary"], m_s["summary"]
                cpu_delta = fm["median_cpu_process_ms"] - mm["median_cpu_process_ms"]
                cpu_pct = cpu_delta * 100.0 / max(mm["median_cpu_process_ms"], 0.001)
                wall_delta = fm["median_wall_ms"] - mm["median_wall_ms"]
                print(
                    f"  {f_s['id']}: full cpu={fm['median_cpu_process_ms']:.2f}ms vs minimal={mm['median_cpu_process_ms']:.2f}ms "
                    f"(delta={cpu_delta:+.2f}ms / {cpu_pct:+.2f}%), "
                    f"full p95={fm['pooled_p95_ms']:.2f}ms vs minimal p95={mm['pooled_p95_ms']:.2f}ms, "
                    f"wall delta={wall_delta:+.2f}ms"
                )
        return

    md_parts = []
    for prof in profiles:
        bench_args = ["--repeats", str(args.repeats), "--warmup", str(args.warmup), "--telemetry", "full"]
        if args.scenarios:
            bench_args += ["--scenarios", args.scenarios]
        gprof_dir = args.output if args.gprofng else None
        if gprof_dir is not None:
            gprof_dir.mkdir(parents=True, exist_ok=True)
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
