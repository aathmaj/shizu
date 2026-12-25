#!/usr/bin/env python3
"""Stdlib-only RAM, idle CPU, thread, and GPU telemetry benchmark suite for Shizu."""

from __future__ import annotations

import json
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
CLK_TCK = os.sysconf("SC_CLK_TCK")


def collect_tree(root_pid: int) -> list[int]:
    """Returns root_pid and all descendant PIDs currently alive."""
    children: dict[int, list[int]] = {}
    proc = Path("/proc")
    for entry in proc.iterdir():
        if not entry.name.isdigit():
            continue
        pid = int(entry.name)
        try:
            stat = (entry / "stat").read_text(encoding="utf-8", errors="ignore")
            after = stat.rsplit(")", 1)[1].split()
            ppid = int(after[1])
            children.setdefault(ppid, []).append(pid)
        except OSError:
            continue

    result = []
    stack = [root_pid]
    seen = set()
    while stack:
        cur = stack.pop()
        if cur in seen:
            continue
        seen.add(cur)
        result.append(cur)
        stack.extend(children.get(cur, []))
    return result


def read_cpu_ticks(pid: int) -> int:
    try:
        stat = Path(f"/proc/{pid}/stat").read_text(encoding="utf-8", errors="ignore")
        fields = stat.rsplit(")", 1)[1].split()
        return int(fields[11]) + int(fields[12])  # utime + stime
    except OSError:
        return 0


def read_rss_kb(pid: int) -> int:
    try:
        for line in Path(f"/proc/{pid}/status").read_text(encoding="utf-8", errors="ignore").splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except OSError:
        pass
    return 0


def read_threads(pid: int) -> int:
    try:
        for line in Path(f"/proc/{pid}/status").read_text(encoding="utf-8", errors="ignore").splitlines():
            if line.startswith("Threads:"):
                return int(line.split()[1])
    except OSError:
        pass
    return 0


def read_gpu_vram_mb() -> float | None:
    for p in sorted(Path("/sys/class/drm").glob("card*/device/mem_info_vram_used")):
        try:
            val = int(p.read_text(encoding="utf-8").strip())
            return round(val / (1024.0 * 1024.0), 1)
        except (OSError, ValueError):
            continue
    return None


def main() -> int:
    runner = REPO_ROOT / "scripts" / "run-browser.sh"
    if not runner.is_file():
        print(f"error: missing {runner}", file=sys.stderr)
        return 1

    env = os.environ.copy()
    if "CEF_PATH" not in env:
        candidate = REPO_ROOT / "target" / "release"
        if (candidate / "libcef.so").is_file():
            env["CEF_PATH"] = str(candidate)

    open_url = sys.argv[1] if len(sys.argv) > 1 else ""
    args = [str(runner), "--tab-layout", "topbar-vertical"]
    if open_url:
        args.extend(["--open-url", open_url])

    t0 = time.monotonic()
    proc = subprocess.Popen(
        args,
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        start_new_session=True,
    )
    try:
        # Wait for cold start + settle
        time.sleep(2.5)
        startup_ms = round((time.monotonic() - t0) * 1000.0)
        if proc.poll() is not None:
            print("error: browser exited prematurely during benchmark", file=sys.stderr)
            return 1

        pids = collect_tree(proc.pid)
        ticks_start = {pid: read_cpu_ticks(pid) for pid in pids}
        sample_wall = 3.0
        time.sleep(sample_wall)
        pids_end = collect_tree(proc.pid)
        ticks_end = {pid: read_cpu_ticks(pid) for pid in pids_end}

        total_ticks = sum(max(0, ticks_end.get(p, 0) - ticks_start.get(p, 0)) for p in pids_end)
        idle_cpu_pct = round((total_ticks / CLK_TCK) / sample_wall * 100.0, 2)

        main_rss_mb = round(read_rss_kb(proc.pid) / 1024.0, 1)
        total_rss_mb = round(sum(read_rss_kb(p) for p in pids_end) / 1024.0, 1)
        total_threads = sum(read_threads(p) for p in pids_end)
        vram_mb = read_gpu_vram_mb()

        report = {
            "url": open_url or "session/newtab",
            "startup_settle_ms": startup_ms,
            "process_count": len(pids_end),
            "thread_count": total_threads,
            "main_rss_mb": main_rss_mb,
            "total_rss_mb": total_rss_mb,
            "idle_cpu_pct": idle_cpu_pct,
            "system_vram_mb": vram_mb,
        }

        print("=== Shizu Browser Benchmark ===")
        print(f"Target:        {report['url']}")
        print(f"Processes:     {report['process_count']} ({report['thread_count']} threads)")
        print(f"Main RSS:      {report['main_rss_mb']} MB")
        print(f"Total RSS:     {report['total_rss_mb']} MB (all CEF child processes)")
        print(f"Idle CPU:      {report['idle_cpu_pct']}% (3s sample)")
        if vram_mb is not None:
            print(f"System VRAM:   {vram_mb} MB")
        print(json.dumps(report, indent=2))
    finally:
        try:
            os.killpg(os.getpgid(proc.pid), signal.SIGTERM)
        except OSError:
            pass
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            try:
                os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
            except OSError:
                pass
    return 0


if __name__ == "__main__":
    sys.exit(main())
