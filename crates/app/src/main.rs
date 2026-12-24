//! Reactive `egui` 0.38.1 browser shell using direct `winit` + `egui-wgpu` (no `eframe`).

mod config;
mod theme;
mod ui;

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use adblock_engine::{extract_host, AdblockEngine};
use core::{BrowserState, DiscardPolicy, TabLifecycle};
use egui::{Context, ViewportId};
use egui_wgpu::winit::Painter;
use egui_wgpu::{RendererOptions, WgpuConfiguration};
use egui_winit::winit::application::ApplicationHandler;
use egui_winit::winit::dpi::LogicalSize;
use egui_winit::winit::event::{ElementState, KeyEvent, WindowEvent};
use egui_winit::winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use egui_winit::winit::keyboard::{Key, ModifiersState, NamedKey};
use egui_winit::winit::window::{Window, WindowAttributes, WindowId};

use config::UiConfig;
use theme::{apply_theme, load_fonts, Palette};
use ui::sidebar::show_sidebar;
use ui::viewport::show_viewport;
use ui::{UiAction, UtilityPopover};

struct BrowserApp {
    egui_ctx: Context,
    painter: Painter,
    egui_state: Option<egui_winit::State>,
    window: Option<Arc<Window>>,
    modifiers: ModifiersState,

    state: BrowserState,
    adblock: AdblockEngine,
    config: UiConfig,
    url_draft: String,
    focus_url: bool,
    active_popover: Option<UtilityPopover>,
    next_repaint_at: Option<Instant>,
}

impl BrowserApp {
    fn new() -> Self {
        let egui_ctx = Context::default();
        load_fonts(&egui_ctx);

        let config = UiConfig::default();
        apply_theme(&egui_ctx, config.theme);

        let painter = pollster::block_on(Painter::new(
            egui_ctx.clone(),
            WgpuConfiguration::default(),
            false,
            RendererOptions::default(),
        ));

        let state = seed_mock_state();
        let adblock = AdblockEngine::with_default_rules();
        let url_draft = active_tab_url(&state);

        Self {
            egui_ctx,
            painter,
            egui_state: None,
            window: None,
            modifiers: ModifiersState::empty(),
            state,
            adblock,
            config,
            url_draft,
            focus_url: false,
            active_popover: None,
            next_repaint_at: None,
        }
    }

    fn apply_actions(&mut self, actions: Vec<UiAction>) -> bool {
        let mut changed = false;

        for action in actions {
            changed = true;
            match action {
                UiAction::Back | UiAction::Forward => {
                    // Navigation history hooks will wire to CEF in Day 3+.
                }
                UiAction::Reload => {
                    if let Some(tab_id) = self.state.active_tab_id() {
                        self.state.activate_tab(tab_id);
                    }
                }
                UiAction::ToggleSidebar => {
                    self.config.sidebar_collapsed = !self.config.sidebar_collapsed;
                }
                UiAction::NavigateUrl(raw_url) => {
                    if !raw_url.is_empty() {
                        let normalized = if raw_url.contains("://") {
                            raw_url
                        } else {
                            format!("https://{raw_url}")
                        };
                        if let Some(tab_id) = self.state.active_tab_id() {
                            if let Some(tab) = self.state.tab_mut(tab_id) {
                                tab.url = normalized.clone();
                                tab.title = display_title_from_url(&normalized);
                                tab.lifecycle = TabLifecycle::Live;
                            }
                        } else {
                            let ws = self.state.active_workspace_id();
                            let title = display_title_from_url(&normalized);
                            self.state.open_tab(ws, title, normalized, true);
                        }
                        self.sync_url_draft();
                    }
                }
                UiAction::ActivateEssential(slot_idx) => {
                    self.state.activate_essential(slot_idx);
                    self.sync_url_draft();
                }
                UiAction::SwitchWorkspace(ws_id) => {
                    self.state.switch_workspace(ws_id);
                    self.sync_url_draft();
                }
                UiAction::NewTab => {
                    let ws = self.state.active_workspace_id();
                    self.state.open_tab(ws, "New Tab", "", true);
                    self.sync_url_draft();
                    self.focus_url = true;
                }
                UiAction::ActivateTab(tab_id) => {
                    self.state.activate_tab(tab_id);
                    self.sync_url_draft();
                }
                UiAction::CloseTab(tab_id) => {
                    self.state.close_tab(tab_id);
                    self.sync_url_draft();
                }
                UiAction::ToggleSiteBlocking => {
                    let host = self
                        .state
                        .active_tab_id()
                        .and_then(|id| self.state.tab(id))
                        .and_then(|t| extract_host(&t.url));
                    if let Some(host) = host {
                        if !self.adblock.is_enabled() {
                            self.adblock.set_enabled(true);
                            self.adblock.set_allowlisted(&host, false);
                        } else {
                            self.adblock.toggle_allowlist(&host);
                        }
                    } else {
                        let next = !self.adblock.is_enabled();
                        self.adblock.set_enabled(next);
                        self.config.adblock_enabled = next;
                    }
                }
                UiAction::ToggleAdblockDefault => {
                    let next = !self.adblock.is_enabled();
                    self.adblock.set_enabled(next);
                    self.config.adblock_enabled = next;
                }
                UiAction::SetTheme(mode) => {
                    self.config.theme = mode;
                    apply_theme(&self.egui_ctx, self.config.theme);
                }
                UiAction::DiscardIdleNow => {
                    self.state.run_discard_pass(DiscardPolicy {
                        max_live_tabs: 3,
                        max_discards_per_pass: None,
                        protect_muted_audio: false,
                    });
                }
            }
        }

        changed
    }

    fn sync_url_draft(&mut self) {
        self.url_draft = active_tab_url(&self.state);
    }

    fn handle_shortcut(&mut self, event: &KeyEvent) -> bool {
        if event.state != ElementState::Pressed || !self.modifiers.control_key() {
            return false;
        }

        match &event.logical_key {
            Key::Character(c) if c.eq_ignore_ascii_case("t") => {
                self.apply_actions(vec![UiAction::NewTab]);
                true
            }
            Key::Character(c) if c.eq_ignore_ascii_case("w") => {
                if let Some(tab_id) = self.state.active_tab_id() {
                    self.apply_actions(vec![UiAction::CloseTab(tab_id)]);
                    return true;
                }
                false
            }
            Key::Character(c) if c.eq_ignore_ascii_case("l") => {
                self.focus_url = true;
                true
            }
            Key::Named(NamedKey::Escape) => false,
            _ => false,
        }
    }
}

impl ApplicationHandler for BrowserApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attrs = WindowAttributes::default()
            .with_title("Browser")
            .with_inner_size(LogicalSize::new(1280.0, 800.0));

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create winit window"),
        );

        pollster::block_on(
            self.painter
                .set_window(ViewportId::ROOT, Some(Arc::clone(&window))),
        )
        .expect("failed to initialize wgpu surface");

        let egui_state = egui_winit::State::new(
            self.egui_ctx.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );

        self.egui_state = Some(egui_state);
        window.request_redraw();
        self.window = Some(window);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.as_ref().map(Arc::clone) else {
            return;
        };

        if let WindowEvent::ModifiersChanged(new_mods) = &event {
            self.modifiers = new_mods.state();
        }

        if let WindowEvent::KeyboardInput { event: key_ev, .. } = &event {
            if self.handle_shortcut(key_ev) {
                window.request_redraw();
                return;
            }
        }

        let mut needs_redraw = false;
        if let Some(egui_state) = self.egui_state.as_mut() {
            let resp = egui_state.on_window_event(&window, &event);
            needs_redraw |= resp.repaint;
        }

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            }
            WindowEvent::Resized(size) => {
                if let (Some(w), Some(h)) =
                    (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                {
                    self.painter.on_window_resized(ViewportId::ROOT, w, h);
                }
                needs_redraw = true;
            }
            WindowEvent::RedrawRequested => {
                let Some(egui_state) = self.egui_state.as_mut() else {
                    return;
                };
                let raw_input = egui_state.take_egui_input(&window);
                let mut actions = Vec::new();

                let full_output = self.egui_ctx.run_ui(raw_input, |ui| {
                    show_sidebar(
                        ui,
                        &self.state,
                        &self.config,
                        &self.adblock,
                        &mut self.url_draft,
                        &mut self.focus_url,
                        &mut self.active_popover,
                        &mut actions,
                    );
                    show_viewport(ui, &self.state, &self.config, &mut actions);
                });

                egui_state.handle_platform_output(&window, full_output.platform_output);

                let clipped = self
                    .egui_ctx
                    .tessellate(full_output.shapes, full_output.pixels_per_point);
                let mut textures_delta = full_output.textures_delta;
                let bg = Palette::for_mode(self.config.theme).sidebar_bg;
                let clear = [
                    bg.r() as f32 / 255.0,
                    bg.g() as f32 / 255.0,
                    bg.b() as f32 / 255.0,
                    1.0,
                ];

                self.painter.paint_and_update_textures(
                    ViewportId::ROOT,
                    full_output.pixels_per_point,
                    clear,
                    &clipped,
                    &mut textures_delta,
                    Vec::new(),
                    &window,
                );

                let state_changed = self.apply_actions(actions);
                let repaint_delay = full_output
                    .viewport_output
                    .get(&ViewportId::ROOT)
                    .map_or(Duration::MAX, |v| v.repaint_delay);

                if state_changed || repaint_delay.is_zero() {
                    self.next_repaint_at = None;
                    window.request_redraw();
                } else if repaint_delay < Duration::from_secs(1) {
                    let deadline = Instant::now() + repaint_delay;
                    self.next_repaint_at = Some(deadline);
                    event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                } else {
                    self.next_repaint_at = None;
                    event_loop.set_control_flow(ControlFlow::Wait);
                }
                return;
            }
            _ => {}
        }

        if needs_redraw {
            window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(deadline) = self.next_repaint_at {
            if Instant::now() >= deadline {
                self.next_repaint_at = None;
                event_loop.set_control_flow(ControlFlow::Wait);
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
        }
    }
}

fn display_title_from_url(url: &str) -> String {
    let stripped = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let stripped = stripped.strip_prefix("www.").unwrap_or(stripped);
    let host = stripped.split('/').next().unwrap_or(stripped);
    let name = host.split('.').next().unwrap_or(host);
    if name.is_empty() {
        return stripped.trim_end_matches('/').to_owned();
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn active_tab_url(state: &BrowserState) -> String {
    state
        .active_tab_id()
        .and_then(|id| state.tab(id))
        .map(|t| t.url.clone())
        .unwrap_or_default()
}

fn seed_mock_state() -> BrowserState {
    let mut state = BrowserState::new("Personal");
    let ws_personal = state.active_workspace_id();
    let ws_work = state.create_workspace("Work");

    // Personal workspace tabs (6 tabs, 2 discarded, 1 playing audio)
    let t_music = state
        .open_tab(ws_personal, "Lo-Fi Radio", "https://radio.example", false)
        .unwrap();
    state.tab_mut(t_music).unwrap().protection.playing_audio = true;

    state.open_tab(ws_personal, "Fastmail", "https://mail.example", false);
    state.open_tab(ws_personal, "Hacker News", "https://news.ycombinator.com", false);
    state.open_tab(ws_personal, "Wikipedia — Rust", "https://en.wikipedia.org/wiki/Rust", false);
    state.open_tab(ws_personal, "Arch Wiki", "https://wiki.archlinux.org", false);
    state.open_tab(ws_personal, "Rust Docs", "https://doc.rust-lang.org/std/", true);

    // Work workspace tabs (4 tabs)
    let t_code = state
        .open_tab(ws_work, "GitHub — browser", "https://github.com/ICantPlayChess/browser", true)
        .unwrap();
    state.open_tab(ws_work, "Linear Issues", "https://linear.app", false);
    state.open_tab(ws_work, "CEF 158 C++ API", "https://cef-builds.spotifycdn.com", false);
    state.open_tab(ws_work, "egui 0.38 Changelog", "https://docs.rs/egui/0.38.1", false);

    // 3 Essentials
    state.set_essential(0, "Docs", "https://doc.rust-lang.org/std/", None);
    state.set_essential(1, "Mail", "https://mail.example", None);
    state.set_essential(2, "Code", "https://github.com/ICantPlayChess/browser", Some(t_code));

    // Discard 2 oldest unprotected tabs in Personal so Discarded styling is visible immediately.
    state.run_discard_pass(DiscardPolicy {
        max_live_tabs: 8,
        max_discards_per_pass: Some(2),
        protect_muted_audio: false,
    });

    state
}

fn main() {
    let event_loop = EventLoop::new().expect("failed to create winit event loop");
    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = BrowserApp::new();
    event_loop.run_app(&mut app).expect("event loop failed");
}
