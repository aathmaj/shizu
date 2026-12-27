<p align="center"><img src="assets/shizu.png" alt="Shizu logo" width="140"></p>

<h1 align="center">Shizu</h1>

<p align="center"><b>A calm, resource-conscious desktop web browser written in pure Rust.</b></p>

<p align="center">Pairing prebuilt <b>CEF 158.0.7</b> (Alloy style, Off-Screen Rendering) with a reactive <code>egui</code> (<code>wgpu</code>/Vulkan) UI shell, in-process <code>adblock-rust</code> filtering, adaptive gradients, and proactive LRU tab discarding — built for Linux without Electron bloat.</p>

<p align="center">
  <a href="https://github.com/triadwoozie/shizu/releases/latest">
    <img src="https://img.shields.io/badge/Download-Latest%20Release-2E4E72?style=for-the-badge&logo=github&logoColor=white" alt="Download Latest Release">
  </a>
</p>

<p align="center">
  <a href="#features">Features</a> •
  <a href="#quick-start">Quick Start</a> •
  <a href="#verification--testing">Verification</a> •
  <a href="#architecture">Architecture</a> •
  <a href="#internal-pages">Internal Pages</a> •
  <a href="AGENTS.md">Contributing</a> •
  <a href="#credits--license">Credits & License</a>
</p>

![Shizu: First-run onboarding with icon-matched gradient mesh](docs/screenshots/welcome.png)

<table>
  <tr>
    <td><img src="docs/screenshots/settings.png" alt="Shizu Settings with left navigation rail and searchable categories"></td>
    <td><img src="docs/screenshots/downloads.png" alt="Shizu Download history with status and file-type filters"></td>
  </tr>
  <tr>
    <td align="center">Settings with searchable categories</td>
    <td align="center">Download history with status &amp; file-type filters</td>
  </tr>
</table>

## Features

- **Zero Idle CPU/GPU:** Reactive `egui` event loop (`ControlFlow::Wait` at rest), pre-allocated OSR staging buffer with capped `dirty_rects` partial `wgpu::Queue::write_texture` uploads, background tab frame-rate throttling, and experimental Linux zero-copy DMA-BUF Vulkan import (`SHIZU_DMABUF=1`).
- **Memory Saver & Workspaces:** Proactive LRU tab discarding in `crates/core` keeps 30–50+ tabs flat on RAM while protecting active, pinned, dirty-form, or audio-playing tabs. Supports multiple workspaces, draggable tab reordering with slide animations, tab groups, and Essentials boxed shortcuts (drag a tab up to pin it).
- **Flexible Layouts:** Switchable **Topbar + Vertical Tabs**, **Vertical Sidebar**, and **Horizontal Top Bar** layouts with compact mode, collapsible sidebar, toggleable Bookmarks Bar (`Always` / `Only on New Tab` / `Never`), and a rounded floating viewport card (`0px` edge-to-edge in fullscreen).
- **Theming & Adaptive Gradients:** Multi-stop GPU vertex-mesh gradient presets (`Warm Dusk`, `Slate Lavender`, `Nord Frost`, `Moss`, `Rosewood`, `Obsidian`, `None`), interactive multi-dot **Custom Gradient Maker** (with wave slider & angle dial), Firefox Color `.zip` theme import, custom New Tab background images, and smooth **Adaptive Gradient** mode that samples the active page.
- **First-Run Onboarding:** Arc-inspired 3-step `browser://welcome` flow with icon-matched gradient backdrop, vector search engine picker (defaulting to **Google**, with DuckDuckGo, Brave Search, and Startpage), theme presets, and Adaptive Gradient toggle.
- **Ad & Tracker Blocking:** In-process `adblock-rust` filtering with EasyList + EasyPrivacy FlatBuffers disk cache, cosmetic CSS hiding, YouTube ad interception & orphan grid collapse, and per-site Shields allowlist.
- **Profiles & History:** Multi-profile registry (`profiles.json`) with isolated per-profile data/CEF directories, date-grouped browsing history with search and bulk selection, and Safari-style Downloads popover plus fullscreen `browser://downloads` with date grouping and status/type filters.
- **Extensions & Permissions:** Unpacked extension loading (`manifest.json` parsing, pin/disable state, toolbar popover, and `browser://extensions`), per-origin permission prompts (camera, microphone, screen capture, geolocation, notifications, clipboard, MIDI), native `zenity`/`kdialog` file pickers, JS modals, and `mailto:`/`tel:` confirmation.
- **Typography & Icons:** Uses OS default sans/mono fonts (with CFF2 variable `.otf` safety guard) paired with crisp static Phosphor vector icons.
- **Built-In Updater:** Non-blocking Shizu & CEF runtime update checker under `browser://updates` and **Settings → Updates**.

## Quick Start

### Prerequisites (Linux)

- Rust toolchain (`cargo`, `rustc`)
- Prebuilt **CEF `158.0.7`** (`linux_x86_64`) installed at `~/.local/share/cef/158.0.7/cef_linux_x86_64` (or set `CEF_PATH`)
- `zenity` (or `kdialog`) for native file upload/save dialogs
- Python 3 (for `scripts/verify_browser.py`) and optional `desktop-file-validate`

### Build & Run from Source

```bash
git clone https://github.com/triadwoozie/shizu.git
cd shizu

# Verify CEF_PATH matches Cargo.lock (if CEF_PATH is set)
./scripts/check-cef-version

# Build release binary with CEF enabled
cargo xtask build

# Launch Shizu (with Topbar + Vertical Tabs layout)
./scripts/run-browser.sh --tab-layout topbar-vertical
```

### Optional Environment Flags

- `SHIZU_DMABUF=1` — enables experimental zero-copy Linux DMA-BUF Vulkan import (`on_accelerated_paint` → `vkCmdCopyImage` → `wgpu`).
- `SHIZU_PERF_LOG=1` — prints per-frame FPS and DMA-BUF stage timings to stderr.
- `CEF_PATH=/path/to/cef` — overrides the default CEF runtime lookup path.

## Verification & Testing

This repository enforces a strict bounded verification loop (see [TESTING.md](TESTING.md)):

```bash
cargo xtask verify   # check (--no-default-features & --features cef, -D warnings), tests, verify_browser.py
cargo xtask test     # unit tests across core, adblock-engine, and app
cargo xtask build    # release build with --features cef
cargo xtask smoke    # headless config/layout smoke tests & process cleanup
cargo xtask visual   # capture UI screenshots into /tmp/browser-shots/
```

## Architecture

| Crate | Purpose |
| --- | --- |
| [`crates/core`](crates/core) | Dependency-free tab, workspace, Essentials, and LRU tab discarder state |
| [`crates/adblock`](crates/adblock) | `adblock-rust` engine wrapper, FlatBuffers disk cache, allowlist, and cosmetic CSS |
| [`crates/app`](crates/app) | Reactive `egui` + `winit` + `wgpu` shell, CEF 158 Alloy OSR host, DMA-BUF blitter, themes, profiles, updater, and internal pages |
| [`xtask`](xtask) | Workspace automation (`check`, `test`, `build`, `smoke`, `visual`, `verify`) |
| [`scripts`](scripts) | CEF version guard, portable launcher, and stdlib verification script |

## Internal Pages

| URL | Description |
| --- | --- |
| `browser://welcome` | First-run onboarding flow (search engine, gradient presets, adaptive gradient) |
| `browser://settings` | 12+ categories with live search (Profiles, Appearance, Shields, Performance, Updates, etc.) |
| `browser://extensions` | Load, pin, and enable/disable unpacked extensions |
| `browser://bookmarks` | Persistent bookmarks manager (`Ctrl+Shift+O`) |
| `browser://history` | Date-grouped browsing history with search and selection (`Ctrl+H`) |
| `browser://downloads` | Fullscreen download history with status & file-type filters (`Ctrl+J`) |
| `browser://discards` | Live tab memory and LRU discard controls |
| `browser://gpu` | GPU & WebGPU diagnostic status |
| `browser://updates` | Check & update Shizu and the CEF runtime |
| `browser://about` | Internal URL index (`chrome://chrome-urls`) |

## Known Notes

- **Wayland vs. X11 for Vulkan WebGPU:** On Linux Wayland sessions, Chromium's native Wayland Ozone backend may report `--ozone-platform=wayland is not compatible with Vulkan`. Shizu automatically selects `--ozone-platform=x11` under XWayland when Vulkan WebGPU is enabled, or you can override it in `browser://settings` → **System** → **Ozone platform**.
- **Clearing stale favicon cache:** If migrating from an older profile cache, clear cached `.rgba` favicons with:
  ```bash
  rm -rf ~/.local/share/browser-profile/favicons/*
  ```

## Credits & License

Copyright (C) 2026 Shizu contributors. Original work Copyright (C) 2026 `ICantPlayChess/browser` contributors.

Shizu is free software licensed under the **GNU General Public License v3.0 or later** (**GPL-3.0-or-later**). Per **Section 5 of GPLv3**, Shizu attributes and builds upon:

- **[ICantPlayChess/browser](https://github.com/ICantPlayChess/browser)** (GPL-3.0-or-later): Upstream Rust + CEF + `egui` browser architecture this project grew from.
- **[brave/adblock-rust](https://github.com/brave/adblock-rust)** (MPL-2.0): High-performance content-blocking engine and filter list parser.
- **[Phosphor Icons](https://phosphoricons.com/)** (MIT License, Helena Zhang & Tobias Fried): Crisp static vector UI iconography.
- **[BetterZenGradientPicker](https://github.com/JustAdumbPrsn/BetterZenGradientPicker)**: Interaction inspiration for the multi-dot custom gradient maker.
- **[CEF](https://bitbucket.org/chromiumembedded/cef)** (BSD-3-Clause): Chromium Embedded Framework 158 Alloy runtime.
- **[egui](https://github.com/emilk/egui)**, **[wgpu](https://github.com/gfx-rs/wgpu)**, and **[winit](https://github.com/rust-windowing/winit)** (MIT / Apache-2.0): Pure-Rust UI, GPU, and windowing stack.

See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE) for full license and attribution terms.
