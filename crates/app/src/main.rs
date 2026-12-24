//! Reactive `egui` 0.38.1 browser shell using direct `winit` + `egui-wgpu` (no `eframe`).

#[cfg(feature = "cef")]
mod cef_host;
mod config;
mod theme;
mod ui;

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use adblock_engine::{extract_host, AdblockEngine};
use core::{BrowserState, DiscardPolicy, TabLifecycle};
use egui::{ColorImage, Context, Rect, TextureHandle, TextureOptions, ViewportId};
use egui_wgpu::winit::Painter;
use egui_wgpu::{RendererOptions, WgpuConfiguration};
use egui_winit::winit::application::ApplicationHandler;
use egui_winit::winit::dpi::LogicalSize;
use egui_winit::winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use egui_winit::winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use egui_winit::winit::keyboard::{Key, ModifiersState, NamedKey};
use egui_winit::winit::window::{Window, WindowAttributes, WindowId};

#[cfg(feature = "cef")]
use cef_host::{AppEvent, CefHost};
#[cfg(not(feature = "cef"))]
#[derive(Clone, Debug)]
enum AppEvent {}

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
    #[allow(dead_code)]
    proxy: EventLoopProxy<AppEvent>,

    state: BrowserState,
    adblock: Arc<AdblockEngine>,
    config: UiConfig,
    url_draft: String,
    focus_url: bool,
    active_popover: Option<UtilityPopover>,
    next_repaint_at: Option<Instant>,

    viewport_rect: Rect,
    pointer_pos: (f32, f32),
    cef_texture: Option<TextureHandle>,
    #[cfg(feature = "cef")]
    cef_host: Option<CefHost>,
}

impl BrowserApp {
    fn new(proxy: EventLoopProxy<AppEvent>) -> Self {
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
        let adblock = Arc::new(AdblockEngine::with_default_rules());
        let url_draft = active_tab_url(&state);

        Self {
            egui_ctx,
            painter,
            egui_state: None,
            window: None,
            modifiers: ModifiersState::empty(),
            proxy,
            state,
            adblock,
            config,
            url_draft,
            focus_url: false,
            active_popover: None,
            next_repaint_at: None,
            viewport_rect: Rect::NOTHING,
            pointer_pos: (0.0, 0.0),
            cef_texture: None,
            #[cfg(feature = "cef")]
            cef_host: None,
        }
    }

    #[cfg(feature = "cef")]
    fn poll_cef_updates(&mut self) {
        let Some(cef) = &self.cef_host else {
            return;
        };
        let (frame, title, url, loading) = cef.take_updates();

        if let Some(frame) = frame {
            let mut rgba = frame.bgra;
            for px in rgba.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            let image =
                ColorImage::from_rgba_unmultiplied([frame.width as usize, frame.height as usize], &rgba);
            match &mut self.cef_texture {
                Some(handle) => handle.set(image, TextureOptions::LINEAR),
                None => {
                    self.cef_texture = Some(self.egui_ctx.load_texture(
                        "cef_osr",
                        image,
                        TextureOptions::LINEAR,
                    ));
                }
            }
        }

        if let Some(tab_id) = self.state.active_tab_id() {
            if let Some(new_title) = title {
                if let Some(tab) = self.state.tab_mut(tab_id) {
                    tab.title = new_title;
                }
            }
            if let Some(new_url) = url {
                if let Some(tab) = self.state.tab_mut(tab_id) {
                    tab.url = new_url;
                }
                self.sync_url_draft();
            }
            if let Some(is_loading) = loading {
                if let Some(tab) = self.state.tab_mut(tab_id) {
                    tab.protection.is_loading = is_loading;
                }
            }
        }
    }

    #[cfg(not(feature = "cef"))]
    fn poll_cef_updates(&mut self) {
        let _ = ColorImage::default();
        let _ = TextureOptions::LINEAR;
    }

    fn apply_actions(&mut self, actions: Vec<UiAction>) -> bool {
        let mut changed = false;

        for action in actions {
            changed = true;
            match action {
                UiAction::Back => {
                    #[cfg(feature = "cef")]
                    if let Some(cef) = &self.cef_host {
                        cef.go_back();
                    }
                }
                UiAction::Forward => {
                    #[cfg(feature = "cef")]
                    if let Some(cef) = &self.cef_host {
                        cef.go_forward();
                    }
                }
                UiAction::Reload => {
                    if let Some(tab_id) = self.state.active_tab_id() {
                        self.state.activate_tab(tab_id);
                    }
                    #[cfg(feature = "cef")]
                    if let Some(cef) = &self.cef_host {
                        cef.reload();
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
                            self.state.open_tab(ws, title, normalized.clone(), true);
                        }
                        self.sync_url_draft();
                        #[cfg(feature = "cef")]
                        if let Some(cef) = &self.cef_host {
                            cef.navigate(&normalized);
                        }
                    }
                }
                UiAction::ActivateEssential(slot_idx) => {
                    self.state.activate_essential(slot_idx);
                    self.sync_url_draft();
                    self.navigate_cef_to_active();
                }
                UiAction::SwitchWorkspace(ws_id) => {
                    self.state.switch_workspace(ws_id);
                    self.sync_url_draft();
                    self.navigate_cef_to_active();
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
                    self.navigate_cef_to_active();
                }
                UiAction::CloseTab(tab_id) => {
                    self.state.close_tab(tab_id);
                    self.sync_url_draft();
                    self.navigate_cef_to_active();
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

    fn navigate_cef_to_active(&self) {
        #[cfg(feature = "cef")]
        if let Some(cef) = &self.cef_host {
            let url = active_tab_url(&self.state);
            if !url.is_empty() {
                cef.navigate(&url);
            }
        }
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

    #[cfg(feature = "cef")]
    fn forward_viewport_event(&self, event: &WindowEvent, scale: f32) {
        let Some(cef) = &self.cef_host else {
            return;
        };
        if self.egui_ctx.egui_wants_keyboard_input() {
            return;
        }

        let (px, py) = self.pointer_pos;
        let logical_pt = egui::pos2(px / scale, py / scale);
        let in_viewport = self.viewport_rect.contains(logical_pt);
        let vx = (logical_pt.x - self.viewport_rect.left()).round() as i32;
        let vy = (logical_pt.y - self.viewport_rect.top()).round() as i32;

        match event {
            WindowEvent::CursorMoved { .. } if in_viewport => {
                cef.send_mouse_move(vx, vy);
            }
            WindowEvent::MouseInput { state, button, .. } if in_viewport => {
                let btn = match button {
                    MouseButton::Left => cef::MouseButtonType::LEFT,
                    MouseButton::Middle => cef::MouseButtonType::MIDDLE,
                    MouseButton::Right => cef::MouseButtonType::RIGHT,
                    _ => return,
                };
                cef.send_mouse_click(vx, vy, btn, *state == ElementState::Released);
            }
            WindowEvent::MouseWheel { delta, .. } if in_viewport => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => ((*x * 40.0) as i32, (*y * 40.0) as i32),
                    MouseScrollDelta::PixelDelta(p) => (p.x as i32, p.y as i32),
                };
                cef.send_mouse_wheel(vx, vy, dx, dy);
            }
            WindowEvent::KeyboardInput { event: key_ev, .. }
                if key_ev.state == ElementState::Pressed =>
            {
                if let Some(txt) = &key_ev.text {
                    for ch in txt.chars() {
                        cef.send_char(ch);
                    }
                }
            }
            _ => {}
        }
    }

    #[cfg(not(feature = "cef"))]
    fn forward_viewport_event(&self, _event: &WindowEvent, _scale: f32) {
        let _ = (MouseButton::Left, MouseScrollDelta::LineDelta(0.0, 0.0));
    }
}

impl ApplicationHandler<AppEvent> for BrowserApp {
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

        #[cfg(feature = "cef")]
        {
            let size = window.inner_size();
            let scale = window.scale_factor() as f32;
            let initial_url = active_tab_url(&self.state);
            let url = if initial_url.is_empty() {
                "https://en.wikipedia.org/wiki/Rust"
            } else {
                &initial_url
            };
            match CefHost::new(
                Arc::clone(&self.adblock),
                self.proxy.clone(),
                url,
                size.width.saturating_sub(248),
                size.height,
                scale,
            ) {
                Ok(host) => self.cef_host = Some(host),
                Err(err) => eprintln!("CEF initialization error: {err}"),
            }
        }

        self.egui_state = Some(egui_state);
        window.request_redraw();
        self.window = Some(window);
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            #[cfg(feature = "cef")]
            AppEvent::CefDirty => {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
        }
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
        if let WindowEvent::CursorMoved { position, .. } = &event {
            self.pointer_pos = (position.x as f32, position.y as f32);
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

        self.forward_viewport_event(&event, window.scale_factor() as f32);

        match event {
            WindowEvent::CloseRequested => {
                #[cfg(feature = "cef")]
                if let Some(cef) = self.cef_host.take() {
                    cef.shutdown();
                }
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
                self.poll_cef_updates();

                let Some(egui_state) = self.egui_state.as_mut() else {
                    return;
                };
                let raw_input = egui_state.take_egui_input(&window);
                let mut actions = Vec::new();
                let tex_id = self.cef_texture.as_ref().map(TextureHandle::id);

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
                    self.viewport_rect = show_viewport(
                        ui,
                        &self.state,
                        &self.config,
                        tex_id,
                        &mut actions,
                    );
                });

                #[cfg(feature = "cef")]
                if let Some(cef) = &self.cef_host {
                    let scale = window.scale_factor() as f32;
                    let w = (self.viewport_rect.width() * scale).round().max(1.0) as u32;
                    let h = (self.viewport_rect.height() * scale).round().max(1.0) as u32;
                    cef.resize(w, h, scale);
                }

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
    state.open_tab(ws_personal, "Arch Wiki", "https://wiki.archlinux.org", false);
    state.open_tab(ws_personal, "Rust Docs", "https://doc.rust-lang.org/std/", false);
    state.open_tab(
        ws_personal,
        "Rust — Wikipedia",
        "https://en.wikipedia.org/wiki/Rust",
        true,
    );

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
    #[cfg(feature = "cef")]
    if let Some(exit_code) = cef_host::try_execute_subprocess() {
        std::process::exit(exit_code);
    }

    let event_loop = EventLoop::<AppEvent>::with_user_event()
        .build()
        .expect("failed to create winit event loop");
    event_loop.set_control_flow(ControlFlow::Wait);

    let proxy = event_loop.create_proxy();
    let mut app = BrowserApp::new(proxy);
    event_loop.run_app(&mut app).expect("event loop failed");
}
