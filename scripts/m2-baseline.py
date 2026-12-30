"""Validate Station x64 host evidence or a separately declared x86 Player profile."""

import argparse
import csv
import json
import math
from pathlib import Path
from statistics import median


def check_run(run, mode, cycle, x86_profile=None):
    """Reject partial/mixed recordings before evaluating any frame-time target."""
    report = run["report"]
    metrics = report["metrics"]
    machine = "0x014c" if x86_profile else "0x8664"
    if (run["exit_code"] or run["pe_machine"] != machine or run["cycle"] != cycle
            or not report["baseline"] or report["mode"] != mode
            or report["preview_mode"] != "Pixel render" or run["elapsed_seconds"] < 150):
        raise ValueError(f"{mode} #{cycle}: wrong host, mode, architecture or duration")
    if mode == "window":
        if (not report["timed_exit"] or report["scene_issues"] or report["scenario"] != "Station"
                or not report["settings_loaded"] or not report["scene_frames"]):
            raise ValueError("Player did not finish Station cleanly")
        cpu = "cpu_update_render_present_ms"
        extra = ("surface_acquire_ms", "encode_submit_present_ms", "runtime_update_ms",
                 "post_present_poll_ms", "extract_resize_acquire_ms")
    else:
        if report["mode_switches"] or report["render_revision"] or not report["last_displayed_frame"]:
            raise ValueError("Editor changed the workload or displayed no image")
        cpu = "cpu_ui_update_ms"
        extra = ("readback_age_submissions", "bridge_to_image_ms", "cpu_bgra_upscale_ms")
    required = ("host_interval_ms", cpu, "gpu_frame_ms", "gpu_room_ms", "readback_ms",
                "objects", "visible", "textures", "materials", "meshes", "pending", "slots", *extra)
    for prefix in [""] + [f"case{i}_" for i in range(8)]:
        for name in required:
            stat = metrics[prefix + name]
            if not (0 < stat["count"] < 20000 and 0 <= stat["p50"] <= stat["p95"]
                    <= stat["p99"] <= stat["max"] and math.isfinite(stat["max"])):
                raise ValueError(f"{mode} #{cycle}: invalid or capped {prefix}{name}")
        for axis, pixels in (("width", 1280), ("height", 720)):
            display = metrics[prefix + "display_" + axis]
            if display["p50"] != pixels or display["max"] != pixels:
                raise ValueError(f"{mode} #{cycle}: changed display {prefix}{axis}")
        if (metrics[prefix + "objects"]["p50"] != 229 or not metrics[prefix + "visible"]["p50"]
                or metrics[prefix + "pending"]["max"] > metrics[prefix + "slots"]["max"]
                or metrics[prefix + "slots"]["max"] > 3):
            raise ValueError(f"{mode} #{cycle}: scene or staging limits changed")
    frame = metrics["host_interval_ms"]
    if sum(metrics[f"case{i}_host_interval_ms"]["count"] for i in range(8)) != frame["count"]:
        raise ValueError("case counts do not match recording")
    costs = {key: metrics[key]["p95"] for key in
             ("host_interval_ms", cpu, "gpu_frame_ms", "gpu_room_ms", "readback_ms", *extra)}
    misses = []
    p95, p99 = 16.67, 33.33
    memory = run["memory"]
    if x86_profile:
        profile = report["target_profile"]
        fps = 60 if x86_profile == "x86-60" else 30
        if fps == 30:
            p95, p99 = 33.33, 66.67
        expected = dict(version=1, name=x86_profile, native_class=True, render_fps=fps,
                        p95_ms=p95, p99_ms=p99, process_mib=768, pixel_bytes=12 << 20,
                        thermal_minutes=60)
        if (any(profile[k] != v for k, v in expected.items()) or profile["peak_pixel_bytes"] <= 0
                or report["viewport"]["logical_insets"] != [0, 0, 0, 0]
                or len(memory) < 120 or memory[-1]["seconds"] < 149):
            raise ValueError("x86 workload, profile or memory sampling mismatch")
        peak = max(m["private_bytes"] for m in memory)
        if peak > 768 << 20:
            misses.append("process_mib")
        if profile["peak_pixel_bytes"] > 12 << 20:
            misses.append("pixel_bytes")
        print(f"{x86_profile} sampled private peak {peak/2**20:.2f} MiB, "
              f"Pixel peak {profile['peak_pixel_bytes']} bytes, thermal soak not assessed")
    elif mode == "window" and "target_profile" in report:
        profile = report["target_profile"]
        if profile["name"] != "desktop-60" or not profile["native_class"]:
            raise ValueError("x64 baseline requires desktop-60")
    if frame["p95"] > p95:
        misses.append("p95")
    if frame["p99"] > p99:
        misses.append("p99")
    if mode == "editor":
        for field, limit in (("readback_age_submissions", 2), ("bridge_to_image_ms", 33.33), (cpu, 8)):
            if costs[field] > limit:
                misses.append(field)
    early, late = [
        median(m["private_bytes"] for m in memory if start <= m["seconds"] < start + 5) / 2**20
        for start in (32, 146)
    ]
    print(f"{mode} #{cycle}: n={frame['count']} interval p50/95/99/max ms "
          f"{frame['p50']:.3f}/{frame['p95']:.3f}/{frame['p99']:.3f}/{frame['max']:.3f} "
          f"CPU/GPU p95 {costs[cpu]:.3f}/{costs['gpu_frame_ms']:.3f} "
          f"private MiB {early:.1f}->{late:.1f} budget: {', '.join(misses) or 'PASS'}")
    return costs, bool(misses)


def check_visual(path):
    """Check frame order, resolution and cross-backend differences before video encoding."""
    changed = affected = peak = count = 0
    with path.open(encoding="utf-8", newline="") as stream:
        for row in csv.DictReader(stream):
            values = {k: int(v) for k, v in row.items()}
            case = count // 360
            w = 320 if case % 2 == 0 else 640
            h = w * 9 // 16
            pad = 0 if case & 2 else 10
            if (values["frame"] != count or values["case"] != case or values["objects"] != 229
                    or not 0 < values["visible"] <= 229 or values["width"] != w
                    or values["height"] != h or values["raster_width"] != w + pad
                    or values["raster_height"] != h + pad):
                raise ValueError(f"wrong workload at frame {count}")
            if (not 0 <= values["changed_pixels"] <= 1280 * 720
                    or not 0 <= values["peak_channel_delta"] <= 255
                    or bool(values["changed_pixels"]) != bool(values["peak_channel_delta"])):
                raise ValueError(f"inconsistent RGBA difference at frame {count}")
            changed += values["changed_pixels"]
            affected += values["changed_pixels"] > 0
            peak = max(peak, values["peak_channel_delta"])
            count += 1
    if count != 2880:
        raise ValueError(f"expected 2880 frame pairs, got {count}")
    print(f"RGBA: {affected}/{count} pairs differ, {changed} pixels, max channel delta {peak}/255")


def main():
    """Read both host logs, optionally compare a reference, and distinguish budget failures."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("player", type=Path)
    parser.add_argument("editor", type=Path, nargs="?")
    parser.add_argument("--x86-profile", choices=("x86-60", "x86-30"),
                        help="validate three x86 Player cycles without an Editor")
    parser.add_argument("--visual", type=Path, help="comparison.csv from visual_baseline_readback")
    parser.add_argument("--reference", type=Path, help="folder containing player.json and editor.json")
    parser.add_argument("--require-budget", action="store_true")
    args = parser.parse_args()
    if args.x86_profile:
        if args.editor or args.reference:
            parser.error("x86 evidence cannot be paired with the x64 Editor or reference")
    elif not args.editor:
        parser.error("supply Editor evidence for x64 or name the x86 profile")
    if args.visual:
        check_visual(args.visual)
    failed = False
    backend = None
    for mode, path in (("window", args.player), ("editor", args.editor)):
        if path is None:
            continue
        samples = []
        for source in ([args.reference / ("player.json" if mode == "window" else "editor.json"), path]
                       if args.reference else [path]):
            runs = json.loads(source.read_text(encoding="utf-8-sig"))
            if not isinstance(runs, list) or len(runs) != 3 or len({r["executable_sha256"] for r in runs}) != 1:
                raise ValueError(f"{source}: need three cycles of one executable")
            print(source)
            group = []
            for cycle, run in enumerate(runs, 1):
                report = run["report"]
                if mode == "window":
                    backend = backend or report["backend"]
                    if report["backend"] != backend:
                        raise ValueError("Player backend mismatch")
                elif f"backend: {backend}," not in report["adapter"].lower():
                    raise ValueError("Editor backend mismatch")
                costs, missed = check_run(run, mode, cycle, args.x86_profile)
                group.append(costs)
                if source == path:
                    failed |= missed
            samples.append(group)
        if args.reference:
            for key in samples[0][0]:
                old, new = [median(row[key] for row in group) for group in samples]
                print(f"{mode} {key} median p95 delta: {new - old:+.4f}")
    return int(args.require_budget and failed)


if __name__ == "__main__":
    raise SystemExit(main())
