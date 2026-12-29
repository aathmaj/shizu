#!/usr/bin/env bash
# Capture one or more Shizu UI screenshots on an isolated empty Hyprland workspace
# (when running under Hyprland), restoring the user's original workspace and cleaning
# up any temporary capture process even on error or interrupt.
#
# Usage:
#   scripts/capture-visual.sh <out_dir> <delay_ms> <spec> [<spec> ...]
#   where each <spec> is "<filename.png>::<arg1> <arg2> ..."
set -euo pipefail

if [[ $# -lt 3 ]]; then
    echo "Usage: $0 <out_dir> <delay_ms> <spec> [<spec> ...]" >&2
    exit 2
fi

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
RUNNER="$REPO_ROOT/scripts/run-browser.sh"
OUT_DIR="$1"
DELAY_MS="$2"
shift 2

mkdir -p "$OUT_DIR"

ORIG_WS=""
CHILD_PID=""

cleanup() {
    local exit_code=$?
    if [[ -n "$CHILD_PID" ]] && kill -0 "$CHILD_PID" 2>/dev/null; then
        kill "$CHILD_PID" 2>/dev/null || true
        wait "$CHILD_PID" 2>/dev/null || true
    fi
    if [[ -n "$ORIG_WS" ]] && command -v hyprctl >/dev/null 2>&1; then
        hyprctl dispatch workspace "$ORIG_WS" >/dev/null 2>&1 || true
        echo "Restored Hyprland workspace $ORIG_WS"
    fi
    exit "$exit_code"
}
trap cleanup EXIT INT TERM

if [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]] && command -v hyprctl >/dev/null 2>&1; then
    ORIG_WS="$(hyprctl activeworkspace -j 2>/dev/null | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])' 2>/dev/null || true)"
    if [[ -n "$ORIG_WS" ]]; then
        hyprctl dispatch workspace empty >/dev/null 2>&1 || true
        echo "Switched to empty Hyprland workspace (from workspace $ORIG_WS)"
    fi
fi

for spec in "$@"; do
    name="${spec%%::*}"
    extra="${spec#*::}"
    if [[ "$name" == "$spec" ]]; then
        extra=""
    fi
    out_path="$OUT_DIR/$name"
    # shellcheck disable=SC2206
    extra_args=($extra)
    "$RUNNER" --screenshot-out "$out_path" --screenshot-delay-ms "$DELAY_MS" "${extra_args[@]}" &
    CHILD_PID=$!
    wait "$CHILD_PID"
    CHILD_PID=""
    echo "Captured $out_path"
done
