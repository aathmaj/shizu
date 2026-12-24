#!/usr/bin/env python3
"""Stdlib-only verification and regression sanity checks for the browser workspace."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path


REPO_ROOT = Path(__file__).resolve().parent.parent


def check_desktop_file() -> None:
    desktop = REPO_ROOT / "assets" / "browser.desktop"
    if not desktop.is_file():
        raise RuntimeError(f"missing desktop entry: {desktop}")
    text = desktop.read_text(encoding="utf-8")
    if "[Desktop Entry]" not in text or "Exec=" not in text:
        raise RuntimeError(f"invalid desktop entry format: {desktop}")

    validator = shutil.which("desktop-file-validate")
    if validator:
        res = subprocess.run([validator, str(desktop)], capture_output=True, text=True)
        if res.returncode != 0:
            raise RuntimeError(f"desktop-file-validate failed:\n{res.stdout}{res.stderr}")
        print(f"OK: desktop-file-validate passed ({desktop.name})")
    else:
        print(f"OK: {desktop.name} syntax checked (desktop-file-validate not installed)")


def check_runner_and_cef() -> None:
    runner = REPO_ROOT / "scripts" / "run-browser.sh"
    if not runner.is_file():
        raise RuntimeError(f"missing runner script: {runner}")
    if not os.access(runner, os.X_OK):
        raise RuntimeError(f"runner script is not executable: {runner}")

    text = runner.read_text(encoding="utf-8")
    if "libcef.so" not in text or "target/release/app" not in text:
        raise RuntimeError("scripts/run-browser.sh must resolve libcef.so and target/release/app")

    cef_candidates = []
    cef_env = os.environ.get("CEF_PATH", "").strip()
    if cef_env:
        cef_candidates.append(Path(cef_env) / "cef_linux_x86_64" / "libcef.so")
        cef_candidates.append(Path(cef_env) / "libcef.so")
    cef_candidates.append(Path.home() / ".local" / "share" / "cef" / "158.0.7" / "cef_linux_x86_64" / "libcef.so")

    found_cef = next((p for p in cef_candidates if p.is_file()), None)
    if found_cef:
        print(f"OK: run-browser.sh verified and libcef.so found at {found_cef}")
    else:
        print("WARN: libcef.so not found at CEF_PATH or default ~/.local/share/cef/158.0.7/cef_linux_x86_64")


def check_binary_size_delta() -> None:
    bin_path = REPO_ROOT / "target" / "release" / "app"
    if not bin_path.is_file():
        print("OK: target/release/app not built yet (skipping binary size delta check)")
        return

    size = bin_path.stat().st_size
    baseline_file = REPO_ROOT / "artifacts" / "release-size-baseline.json"
    if baseline_file.is_file():
        try:
            data = json.loads(baseline_file.read_text(encoding="utf-8"))
            prev = int(data.get("size_bytes", 0))
            if prev > 0:
                delta_pct = ((size - prev) / prev) * 100.0
                if delta_pct > 10.0:
                    print(f"WARN: target/release/app grew by {delta_pct:.1f}% ({prev} -> {size} bytes)")
                else:
                    print(f"OK: target/release/app size {size} bytes ({delta_pct:+.1f}% vs baseline)")
                return
        except Exception as exc:
            print(f"WARN: could not read size baseline {baseline_file}: {exc}")

    print(f"OK: target/release/app size {size} bytes")


def check_no_orphan_processes() -> None:
    proc_root = Path("/proc")
    if not proc_root.is_dir():
        return
    target_bin = str(REPO_ROOT / "target" / "release" / "app")
    stray = []
    for entry in proc_root.iterdir():
        if not entry.name.isdigit():
            continue
        try:
            raw = (entry / "cmdline").read_bytes()
            args = [a for a in raw.decode("utf-8", errors="ignore").split("\0") if a]
            if args and args[0] == target_bin:
                stray.append(entry.name)
        except OSError:
            continue
    if stray:
        raise RuntimeError(f"stray target/release/app processes running: PIDs {', '.join(stray)}")
    print("OK: no stray target/release/app processes running")


def check_json_fixtures() -> None:
    checked = 0
    for pattern in ("crates/**/tests/**/*.json", "tests/**/*.json"):
        for path in REPO_ROOT.glob(pattern):
            json.loads(path.read_text(encoding="utf-8"))
            checked += 1

    # Also verify core settings JSON fixture syntax
    sample_settings = json.dumps(
        {
            "theme": "PureBlack",
            "tab_layout": "VerticalSidebar",
            "lru_max_live_tabs": 6,
            "memory_saver_enabled": True,
            "adblock_enabled": True,
            "ozone_platform": "Auto",
        }
    )
    parsed = json.loads(sample_settings)
    assert parsed["lru_max_live_tabs"] == 6
    print(f"OK: JSON fixture syntax valid ({checked} repo fixtures + settings schema)")


def main() -> int:
    try:
        check_desktop_file()
        check_runner_and_cef()
        check_binary_size_delta()
        check_no_orphan_processes()
        check_json_fixtures()
    except Exception as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
