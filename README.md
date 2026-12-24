# Browser

A resource-conscious desktop web browser written in pure Rust (`GPL-3.0-or-later`), pairing prebuilt **CEF 158.0.7** (`Alloy` style, Off-Screen Rendering) with a reactive **`egui` 0.38.1 + `wgpu`** UI shell and in-process **`adblock-rust`** filtering.

## Overview & Architecture

```text
crates/
├── core/        # Dependency-free tab/workspace/Essentials state & LRU tab discarder
├── adblock/     # adblock-rust wrapper, FlatBuffers disk cache, allowlist & cosmetic CSS
└── app/         # Reactive egui + winit + wgpu shell, CEF 158 OSR host, autocomplete
xtask/           # Workspace automation (check, test, build, smoke, visual, verify)
scripts/         # CEF version guard, portable launcher, stdlib verification script
```

- **Zero idle CPU/GPU:** Reactive `egui` (`ControlFlow::Wait` at rest), pre-allocated OSR staging buffer with `dirty_rects` partial `wgpu::Queue::write_texture` uploads, and background tab frame-rate throttling.
- **Memory Saver:** Proactive LRU tab discarding in `crates/core` keeps 30–50+ tabs flat on RAM while protecting active, pinned, dirty-form, or audio-playing tabs.

## Current Features

- **Layouts & Appearance:** Switchable **Vertical Sidebar** (Zen-style workspaces, 3-across Essentials grid, collapsed mode) and **Horizontal Top Bar** (`TabLayout`), translucent dark/pure-black/light themes, accent presets, compact mode, and a `10px` rounded floating viewport card (`0px` edge-to-edge in fullscreen).
- **Bookmarks & Omnibox:** Toggleable Bookmarks Bar (`Always` / `Only on New Tab` / `Never`), right-click context menus (`Open`, `Open in new tab`, `Edit...`, `Delete`), Edit Bookmark modal, inline URL autofill, frecency-ranked local suggestions, and debounced live search suggestions.
- **Internal Pages:**
  - `browser://settings` — 11 categories (`Get started`, `Appearance`, `Shields`, `Privacy & security`, `Search engine`, `Extensions`, `Downloads`, `Languages`, `Performance`, `System`, `About`) with live search.
  - `browser://bookmarks`, `browser://history`, `browser://downloads`, `browser://discards`, `browser://gpu`, `browser://about`.
- **Ad & Tracker Blocking:** In-process EasyList + EasyPrivacy filtering with FlatBuffers disk cache, cosmetic CSS hiding, and per-site Shields allowlist.
- **Daily-Driver CEF 158 Alloy OSR Handlers:**
  - **Downloads:** Immediate collision-safe saving to `~/Downloads` (or native `zenity`/`kdialog` prompt when *Ask where to save* is enabled) with Pause/Resume/Cancel, progress percentage, and speed. Popups/download triggers route cleanly without spawning blank orphan windows.
  - **File Uploads (`DialogHandler`):** Native `zenity` / `kdialog` picker on a background thread (`OPEN`, `OPEN_MULTIPLE`, `OPEN_FOLDER`, `SAVE`).
  - **Site Permissions (`PermissionHandler`):** Non-blocking popover for camera, microphone, screen capture, geolocation, notifications, clipboard, and MIDI, persisted per origin in `settings.json` with revoke controls in Site Info and Settings.
  - **JS Dialogs & External Protocols:** Native `egui` modals for `alert()`, `confirm()`, `prompt()`, `beforeunload`, and `mailto:` / `tel:` confirmation (`xdg-open`).
  - **WebGPU & Pointer Lock:** Experimental WebGPU (`--enable-unsafe-webgpu`, Vulkan) + `requestPointerLock` / `DeviceEvent::MouseMotion` delta forwarding for 3D/FPS web apps.
  - **Unpacked Extensions:** Passed via `--load-extension` at startup (restart required). Note: Chrome Web Store toolbar popups are not supported under Alloy OSR.

## Quick Start

### Prerequisites
- Rust toolchain (`cargo`, `rustc`)
- Prebuilt **CEF `158.0.7`** (`linux_x86_64`) installed at `~/.local/share/cef/158.0.7/cef_linux_x86_64` (or set `CEF_PATH`)
- `zenity` (or `kdialog`) for native file upload/save dialogs
- Python 3 (for `scripts/verify_browser.py`) and optional `desktop-file-validate`

### Build & Run
```bash
# Verify CEF_PATH matches Cargo.lock (if CEF_PATH is set)
./scripts/check-cef-version

# Build release binary with CEF enabled
cargo xtask build

# Launch the browser
./scripts/run-browser.sh
```

## Verification & Testing Workflow

This repository enforces a strict bounded verification loop (see [TESTING.md](TESTING.md)):

- `cargo xtask verify` — runs `cargo check` for both `--no-default-features` and `--features cef` with `RUSTFLAGS="-D warnings"`, `cargo test --workspace --offline`, and `scripts/verify_browser.py`.
- `cargo xtask test` — runs all unit tests across `core`, `adblock-engine`, and `app`.
- `cargo xtask build` — builds `target/release/app` with `--features cef` and checks `scripts/run-browser.sh`.
- `cargo xtask smoke` — runs `scripts/verify_browser.py` plus headless config/layout smoke tests and ensures no stray browser processes remain.
- `cargo xtask visual` — captures UI screenshots into `/tmp/browser-shots/`.

## Known Notes

- **Wayland vs. X11 for Vulkan WebGPU:** On Linux Wayland sessions, Chromium's native Wayland Ozone backend may report `--ozone-platform=wayland is not compatible with Vulkan`. In `browser://settings` → **System** → **Ozone platform**, select **X11 (recommended for Vulkan WebGPU)** and restart.
- **Clearing stale favicon cache:** If migrating from an older profile cache, clear cached `.rgba` favicons with:
  ```bash
  rm -rf ~/.local/share/browser-profile/favicons/*
  ```

## License

`GPL-3.0-or-later`
