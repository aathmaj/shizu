#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
DEFAULT_CEF_LIB_DIR="$DATA_HOME/cef/158.0.7/cef_linux_x86_64"

if [[ -n "${CEF_PATH:-}" && -f "$CEF_PATH/cef_linux_x86_64/libcef.so" ]]; then
    CEF_LIB_DIR="$CEF_PATH/cef_linux_x86_64"
elif [[ -n "${CEF_PATH:-}" && -f "$CEF_PATH/libcef.so" ]]; then
    CEF_LIB_DIR="$CEF_PATH"
elif [[ -f "$DEFAULT_CEF_LIB_DIR/libcef.so" ]]; then
    CEF_LIB_DIR="$DEFAULT_CEF_LIB_DIR"
else
    echo "Error: CEF 158.0.7 (libcef.so) not found." >&2
    echo "Set CEF_PATH or install CEF 158.0.7 to $DEFAULT_CEF_LIB_DIR" >&2
    exit 1
fi

BIN_PATH="$REPO_ROOT/target/release/app"

export LD_LIBRARY_PATH="${CEF_LIB_DIR}${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

if [[ ! -x "$BIN_PATH" ]]; then
    echo "Release binary not found at $BIN_PATH; building with CEF enabled..." >&2
    cargo build --manifest-path "$REPO_ROOT/Cargo.toml" --release -p app --features cef
fi

exec "$BIN_PATH" "$@"
