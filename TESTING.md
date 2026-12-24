# Testing & Verification Loop

This repository uses a Cargo `xtask` + Python verification harness (`scripts/verify_browser.py`) to enforce zero-warning builds and prevent regressions.

## Commands
- `cargo xtask check` — runs `cargo check -p app --no-default-features --offline` and `cargo check -p app --features cef --offline` with `RUSTFLAGS="-D warnings"`.
- `cargo xtask test` — runs `cargo test --workspace --offline` (`core`, `adblock-engine`, and `app`).
- `cargo xtask build` — builds `cargo build --release -p app --features cef` and verifies `scripts/run-browser.sh` is executable.
- `cargo xtask smoke` — runs `scripts/verify_browser.py` plus headless config/layout smoke tests and ensures no stray `target/release/app` processes are running.
- `cargo xtask verify` — runs `check`, `test`, and `scripts/verify_browser.py` in sequence (fails fast).

## Strict Bounded Loop Rule
- Run `cargo xtask verify` after **every** compile or edit batch.
- Keep fixes in a strict bounded loop: **maximum 3 edit→verify iterations** per issue. If a check still fails after 3 attempts, stop and report the exact failure output.
- Do not introduce performance regressions (no unnecessary per-frame allocations in `on_paint`, no continuous idle `request_repaint()` loops, and zero compiler warnings).
