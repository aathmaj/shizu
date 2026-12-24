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
use egui::{Context, CursorIcon, Rect, TextureId, ViewportId};
use egui_wgpu::winit::Painter;
use egui_wgpu::{wgpu, RendererOptions, WgpuConfiguration};
use egui_winit::winit::application::ApplicationHandler;
use egui_winit::winit::dpi::LogicalSize;
use egui_winit::winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use egui_winit::winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use egui_winit::winit::keyboard::{Key, ModifiersState, NamedKey};
use egui_winit::winit::window::{Window, WindowAttributes, WindowId};

#[cfg(feature = "cef")]
use cef_host::{cef_modifiers, winit_key_to_vk, AppEvent, CefHost};
#[cfg(not(feature = "cef"))]
#[derive(Clone, Debug)]
enum AppEvent {}

use config::UiConfig;
use theme::{apply_theme, load_fonts, Palette};
use ui::sidebar::show_sidebar;
use ui::viewport::show_viewport;
use ui::{SidebarAnimState, UiAction, UtilityPopover};

#[cfg(feature = "cef")]
struct NativeOsrTexture {
    _texture: wgpu::Texture,
    _view: wgpu::TextureView,
    id: TextureId,
    width: u32,
    height: u32,
}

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
    anim: SidebarAnimState,
    next_repaint_at: Option<Instant>,

    viewport_rect: Rect,
    pointer_pos: (f32, f32),
    left_button_down: bool,
    #[allow(dead_code)]
    last_click: Option<(Instant, f32, f32)>,
    webview_focused: bool,
    webview_cursor: CursorIcon,
    #[cfg(feature = "cef")]
    cef_texture: Option<NativeOsrTexture>,
    #[cfg(feature = "cef")]
    cef_host: Option<CefHost>,
}

impl BrowserApp {
    fn new(proxy: EventLoopProxy<AppEvent>) -> Self {
        let egui_ctx = Context::default();
        load_fonts(&egui_ctx);

        let config = UiConfig::default();
        apply_theme(&egui_ctx, config.theme, config.accent);

        let painter = pollster::block_on(Painter::new(
            egui_ctx.clone(),
            WgpuConfiguration::default(),
            true,
            RendererOptions::default(),
        ));

        let state = seed_mock_state();
        let adblock = AdblockEngine::with_cached_lists();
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
            anim: SidebarAnimState::default(),
            next_repaint_at: None,
            viewport_rect: Rect::NOTHING,
            pointer_pos: (0.0, 0.0),
            left_button_down: false,
            last_click: None,
            webview_focused: false,
            webview_cursor: CursorIcon::Default,
            #[cfg(feature = "cef")]
            cef_texture: None,
            #[cfg(feature = "cef")]
            cef_host: None,
        }
    }

    #[cfg(feature = "cef")]
    fn clear_cef_texture(&mut self) {
        if let Some(prev) = self.cef_texture.take() {
            if let Some(render_state) = self.painter.render_state() {
                render_state.renderer.write().free_texture(&prev.id);
            }
        }
    }

    #[cfg(feature = "cef")]
    fn upload_osr_frame(&mut self, frame: cef_host::OsrFrame) {
        let Some(render_state) = self.painter.render_state() else {
            return;
        };
        if frame.width == 0 || frame.height == 0 {
            return;
        }

        let needs_recreate = self
            .cef_texture
            .as_ref()
            .is_none_or(|t| t.width != frame.width || t.height != frame.height);

        if needs_recreate {
            let texture = render_state.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("cef_osr_bgra"),
                size: wgpu::Extent3d {
                    width: frame.width,
                    height: frame.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Bgra8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let mut renderer = render_state.renderer.write();
            let id = match &self.cef_texture {
                Some(prev) => {
                    renderer.update_egui_texture_from_wgpu_texture(
                        &render_state.device,
                        &view,
                        wgpu::FilterMode::Linear,
                        prev.id,
                    );
                    prev.id
                }
                None => renderer.register_native_texture(
                    &render_state.device,
                    &view,
                    wgpu::FilterMode::Linear,
                ),
            };
            self.cef_texture = Some(NativeOsrTexture {
                _texture: texture,
                _view: view,
                id,
                width: frame.width,
                height: frame.height,
            });
        }

        let Some(tex) = &self.cef_texture else {
            return;
        };

        if needs_recreate || frame.dirty_rects.is_empty() {
            render_state.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex._texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &frame.bgra,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(frame.width * 4),
                    rows_per_image: Some(frame.height),
                },
                wgpu::Extent3d {
                    width: frame.width,
                    height: frame.height,
                    depth_or_array_layers: 1,
                },
            );
        } else {
            for r in &frame.dirty_rects {
                let start = ((r.y as usize) * (frame.width as usize) + (r.x as usize)) * 4;
                if start >= frame.bgra.len() {
                    continue;
                }
                render_state.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &tex._texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: r.x,
                            y: r.y,
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &frame.bgra[start..],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(frame.width * 4),
                        rows_per_image: Some(frame.height),
                    },
                    wgpu::Extent3d {
                        width: r.width,
                        height: r.height,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
    }

    #[cfg(feature = "cef")]
    fn poll_cef_updates(&mut self) {
        let Some(cef) = &self.cef_host else {
            return;
        };
        let updates = cef.take_updates();
        let active_id = self.state.active_tab_id();

        let mut frame_to_upload = None;
        for upd in updates {
            if let Some(frame) = upd.frame {
                if active_id == Some(upd.tab_id) {
                    frame_to_upload = Some(frame);
                }
            }
            if let Some(cursor) = upd.cursor {
                if active_id == Some(upd.tab_id) {
                    self.webview_cursor = cursor;
                }
            }

            let has_url = self
                .state
                .tab(upd.tab_id)
                .is_some_and(|t| !t.url.is_empty());
            if has_url {
                if let Some(new_title) = upd.title {
                    if let Some(tab) = self.state.tab_mut(upd.tab_id) {
                        tab.title = new_title;
                    }
                }
                if let Some(new_url) = upd.url {
                    if let Some(tab) = self.state.tab_mut(upd.tab_id) {
                        tab.url = new_url;
                    }
                    if active_id == Some(upd.tab_id) {
                        self.sync_url_draft();
                    }
                }
                if let Some(is_loading) = upd.is_loading {
                    if let Some(tab) = self.state.tab_mut(upd.tab_id) {
                        tab.protection.is_loading = is_loading;
                    }
                }
                if let Some(blocked) = upd.blocked_count {
                    if let Some(tab) = self.state.tab_mut(upd.tab_id) {
                        tab.blocked_count = blocked;
                    }
                }
            }
        }

        if let Some(frame) = frame_to_upload {
            self.upload_osr_frame(frame);
        }
    }

    #[cfg(not(feature = "cef"))]
    fn poll_cef_updates(&mut self) {
        let _ = std::mem::size_of::<wgpu::TextureFormat>();
    }

    fn apply_actions(&mut self, actions: Vec<UiAction>) -> bool {
        let mut changed = false;

        for action in actions {
            changed = true;
            match action {
                UiAction::Back => {
                    #[cfg(feature = "cef")]
                    if let (Some(cef), Some(tab_id)) = (&self.cef_host, self.state.active_tab_id()) {
                        cef.go_back(tab_id);
                    }
                }
                UiAction::Forward => {
                    #[cfg(feature = "cef")]
                    if let (Some(cef), Some(tab_id)) = (&self.cef_host, self.state.active_tab_id()) {
                        cef.go_forward(tab_id);
                    }
                }
                UiAction::Reload => {
                    if let Some(tab_id) = self.state.active_tab_id() {
                        self.state.activate_tab(tab_id);
                        #[cfg(feature = "cef")]
                        if let Some(cef) = &self.cef_host {
                            cef.reload(tab_id);
                        }
                    }
                }
                UiAction::ToggleSidebar => {
                    self.config.sidebar_collapsed = !self.config.sidebar_collapsed;
                }
                UiAction::NavigateUrl(raw_input) => {
                    let trimmed = raw_input.trim();
                    if !trimmed.is_empty() {
                        let normalized = normalize_or_search_url(trimmed);
                        let target_id = if let Some(tab_id) = self.state.active_tab_id() {
                            if let Some(tab) = self.state.tab_mut(tab_id) {
                                tab.url = normalized.clone();
                                tab.title = display_title_from_url(&normalized);
                                tab.lifecycle = TabLifecycle::Live;
                                tab.blocked_count = 0;
                            }
                            Some(tab_id)
                        } else {
                            let ws = self.state.active_workspace_id();
                            let title = display_title_from_url(&normalized);
                            self.state.open_tab(ws, title, normalized.clone(), true)
                        };
                        self.sync_url_draft();
                        self.focus_webview();
                        #[cfg(feature = "cef")]
                        if let (Some(cef), Some(tab_id)) = (&self.cef_host, target_id) {
                            cef.set_active_tab(Some(tab_id));
                            cef.navigate(tab_id, &normalized);
                        }
                        #[cfg(not(feature = "cef"))]
                        let _ = target_id;
                    }
                }
                UiAction::ActivateEssential(slot_idx) => {
                    self.state.activate_essential(slot_idx);
                    self.sync_url_draft();
                    self.activate_cef_for_current_tab();
                }
                UiAction::SwitchWorkspace(ws_id) => {
                    self.state.switch_workspace(ws_id);
                    self.sync_url_draft();
                    self.activate_cef_for_current_tab();
                }
                UiAction::NewTab => {
                    let ws = self.state.active_workspace_id();
                    self.state.open_tab(ws, "New Tab", "", true);
                    self.sync_url_draft();
                    self.activate_cef_for_current_tab();
                    self.focus_url_bar();
                }
                UiAction::ActivateTab(tab_id) => {
                    self.state.activate_tab(tab_id);
                    self.sync_url_draft();
                    self.activate_cef_for_current_tab();
                }
                UiAction::CloseTab(tab_id) => {
                    #[cfg(feature = "cef")]
                    if let Some(cef) = &self.cef_host {
                        cef.discard_tab(tab_id);
                    }
                    self.state.close_tab(tab_id);
                    self.sync_url_draft();
                    self.activate_cef_for_current_tab();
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
                    apply_theme(&self.egui_ctx, self.config.theme, self.config.accent);
                }
                UiAction::SetAccent(preset) => {
                    self.config.accent = preset;
                    apply_theme(&self.egui_ctx, self.config.theme, self.config.accent);
                }
                UiAction::DiscardIdleNow => {
                    let evicted = self.state.run_discard_pass(DiscardPolicy {
                        max_live_tabs: 3,
                        max_discards_per_pass: None,
                        protect_muted_audio: false,
                    });
                    #[cfg(feature = "cef")]
                    if let Some(cef) = &self.cef_host {
                        for tab_id in evicted {
                            cef.discard_tab(tab_id);
                        }
                    }
                    #[cfg(not(feature = "cef"))]
                    let _ = evicted;
                }
            }
        }

        changed
    }

    fn focus_url_bar(&mut self) {
        self.focus_url = true;
        self.webview_focused = false;
        #[cfg(feature = "cef")]
        if let (Some(cef), Some(tab_id)) = (&self.cef_host, self.state.active_tab_id()) {
            cef.set_focus(tab_id, false);
        }
    }

    fn focus_webview(&mut self) {
        self.webview_focused = true;
        self.egui_ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        #[cfg(feature = "cef")]
        if let (Some(cef), Some(tab_id)) = (&self.cef_host, self.state.active_tab_id()) {
            cef.set_focus(tab_id, true);
        }
    }

    fn activate_cef_for_current_tab(&mut self) {
        let active = self.state.active_tab_id().and_then(|id| {
            self.state
                .tab(id)
                .filter(|t| !t.url.is_empty())
                .map(|t| (id, t.url.clone()))
        });

        let Some((tab_id, url)) = active else {
            #[cfg(feature = "cef")]
            {
                self.clear_cef_texture();
                if let Some(cef) = &self.cef_host {
                    cef.set_active_tab(None);
                }
            }
            return;
        };

        #[cfg(feature = "cef")]
        {
            let cached = if let Some(cef) = &self.cef_host {
                let c = cef.set_active_tab(Some(tab_id));
                cef.ensure_tab(tab_id, &url);
                c
            } else {
                None
            };
            if let Some((frame, cursor)) = cached {
                self.webview_cursor = cursor;
                self.upload_osr_frame(frame);
            } else {
                self.clear_cef_texture();
            }
        }
        #[cfg(not(feature = "cef"))]
        let _ = (tab_id, url);
    }

    fn sync_url_draft(&mut self) {
        self.url_draft = active_tab_url(&self.state);
    }

    fn handle_shortcut(&mut self, event: &KeyEvent) -> bool {
        if event.state != ElementState::Pressed {
            return false;
        }

        if self.modifiers.control_key() {
            match &event.logical_key {
                Key::Character(c) if c.eq_ignore_ascii_case("t") => {
                    self.apply_actions(vec![UiAction::NewTab]);
                    return true;
                }
                Key::Character(c) if c.eq_ignore_ascii_case("w") => {
                    if let Some(tab_id) = self.state.active_tab_id() {
                        if let Some(tab) = self.state.tab(tab_id) {
                            self.anim.closing_tabs.push(ui::ClosingTabAnim {
                                title: tab.title.clone(),
                                started_at: Instant::now(),
                                burst_origin: egui::pos2(220.0, 220.0),
                            });
                        }
                        self.apply_actions(vec![UiAction::CloseTab(tab_id)]);
                        return true;
                    }
                }
                Key::Character(c) if c.eq_ignore_ascii_case("l") => {
                    self.focus_url_bar();
                    return true;
                }
                Key::Character(c) if c.eq_ignore_ascii_case("r") => {
                    self.apply_actions(vec![UiAction::Reload]);
                    return true;
                }
                _ => {}
            }
        }

        if self.modifiers.alt_key() {
            match &event.logical_key {
                Key::Named(NamedKey::ArrowLeft) => {
                    self.apply_actions(vec![UiAction::Back]);
                    return true;
                }
                Key::Named(NamedKey::ArrowRight) => {
                    self.apply_actions(vec![UiAction::Forward]);
                    return true;
                }
                _ => {}
            }
        }

        if matches!(event.logical_key, Key::Named(NamedKey::F5)) {
            self.apply_actions(vec![UiAction::Reload]);
            return true;
        }

        false
    }

    fn handle_viewport_interaction(&mut self, event: &WindowEvent, scale: f32) {
        let (px, py) = self.pointer_pos;
        let logical_pt = egui::pos2(px / scale, py / scale);
        let in_viewport = self.viewport_rect.contains(logical_pt);
        let vx = (logical_pt.x - self.viewport_rect.left()).round() as i32;
        let vy = (logical_pt.y - self.viewport_rect.top()).round() as i32;

        if let WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button: MouseButton::Left,
            ..
        } = event
        {
            self.left_button_down = true;
            if in_viewport {
                self.focus_webview();
            } else if self.webview_focused {
                self.webview_focused = false;
                #[cfg(feature = "cef")]
                if let (Some(cef), Some(tab_id)) = (&self.cef_host, self.state.active_tab_id()) {
                    cef.set_focus(tab_id, false);
                }
            }
        } else if let WindowEvent::MouseInput {
            state: ElementState::Released,
            button: MouseButton::Left,
            ..
        } = event
        {
            self.left_button_down = false;
        }

        #[cfg(feature = "cef")]
        {
            let (Some(cef), Some(tab_id)) = (&self.cef_host, self.state.active_tab_id()) else {
                return;
            };
            let mods = cef_modifiers(self.modifiers, self.left_button_down);

            match event {
                WindowEvent::CursorMoved { .. } if in_viewport => {
                    cef.send_mouse_move(tab_id, vx, vy, mods);
                }
                WindowEvent::MouseInput { state, button, .. } if in_viewport => {
                    let btn = match button {
                        MouseButton::Left => cef::MouseButtonType::LEFT,
                        MouseButton::Middle => cef::MouseButtonType::MIDDLE,
                        MouseButton::Right => cef::MouseButtonType::RIGHT,
                        _ => return,
                    };
                    let up = *state == ElementState::Released;
                    let click_count = if !up && *button == MouseButton::Left {
                        let now = Instant::now();
                        let is_double = self.last_click.is_some_and(|(t, lx, ly)| {
                            now.duration_since(t) < Duration::from_millis(400)
                                && (lx - px).abs() < 6.0
                                && (ly - py).abs() < 6.0
                        });
                        self.last_click = Some((now, px, py));
                        if is_double { 2 } else { 1 }
                    } else {
                        1
                    };
                    cef.send_mouse_click(tab_id, vx, vy, btn, up, click_count, mods);
                }
                WindowEvent::MouseWheel { delta, .. } if in_viewport => {
                    let (dx, dy) = match delta {
                        MouseScrollDelta::LineDelta(x, y) => {
                            ((*x * 60.0) as i32, (*y * 60.0) as i32)
                        }
                        MouseScrollDelta::PixelDelta(p) => (p.x.round() as i32, p.y.round() as i32),
                    };
                    cef.send_mouse_wheel(tab_id, vx, vy, dx, dy, mods);
                }
                WindowEvent::KeyboardInput { event: key_ev, .. }
                    if self.webview_focused && !self.egui_ctx.egui_wants_keyboard_input() =>
                {
                    let pressed = key_ev.state == ElementState::Pressed;
                    let vk = winit_key_to_vk(&key_ev.logical_key);
                    let ch = key_ev
                        .text
                        .as_ref()
                        .and_then(|s| s.chars().next())
                        .filter(|c| !c.is_control() || *c == '\r' || *c == '\n');
                    cef.send_key_event(tab_id, pressed, vk, ch, mods);
                }
                _ => {}
            }
        }

        #[cfg(not(feature = "cef"))]
        {
            let _ = (in_viewport, vx, vy, MouseScrollDelta::LineDelta(0.0, 0.0));
        }
    }
}

impl ApplicationHandler<AppEvent> for BrowserApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attrs = WindowAttributes::default()
            .with_title("Browser")
            .with_transparent(true)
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
            match CefHost::new(
                Arc::clone(&self.adblock),
                self.proxy.clone(),
                size.width.saturating_sub(248),
                size.height,
                scale,
            ) {
                Ok(host) => {
                    self.cef_host = Some(host);
                    self.activate_cef_for_current_tab();
                }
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

        self.handle_viewport_interaction(&event, window.scale_factor() as f32);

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
                #[cfg(feature = "cef")]
                let tex_id = self.cef_texture.as_ref().map(|t| t.id);
                #[cfg(not(feature = "cef"))]
                let tex_id: Option<TextureId> = None;

                let full_output = self.egui_ctx.run_ui(raw_input, |ui| {
                    show_sidebar(
                        ui,
                        &self.state,
                        &self.config,
                        &self.adblock,
                        &mut self.url_draft,
                        &mut self.focus_url,
                        &mut self.active_popover,
                        &mut self.anim,
                        &mut actions,
                    );
                    self.viewport_rect = show_viewport(
                        ui,
                        &self.state,
                        &self.config,
                        tex_id,
                        self.webview_cursor,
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
                let clear = Palette::for_mode(self.config.theme, self.config.accent).clear_rgba;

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
                let anim_active = self.anim.prune_and_is_active(Instant::now());
                let repaint_delay = full_output
                    .viewport_output
                    .get(&ViewportId::ROOT)
                    .map_or(Duration::MAX, |v| v.repaint_delay);

                if state_changed || anim_active || repaint_delay.is_zero() {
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

fn normalize_or_search_url(raw: &str) -> String {
    if raw.contains("://") {
        return raw.to_owned();
    }
    if !raw.contains(' ') {
        if raw.starts_with("localhost") || raw.starts_with("127.0.0.1") {
            return format!("http://{raw}");
        }
        if raw.contains('.') {
            return format!("https://{raw}");
        }
    }
    format!("https://duckduckgo.com/?q={}", percent_encode_query(raw))
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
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

    let t_code = state
        .open_tab(ws_work, "GitHub — browser", "https://github.com/ICantPlayChess/browser", true)
        .unwrap();
    state.open_tab(ws_work, "Linear Issues", "https://linear.app", false);
    state.open_tab(ws_work, "CEF 158 C++ API", "https://cef-builds.spotifycdn.com", false);
    state.open_tab(ws_work, "egui 0.38 Changelog", "https://docs.rs/egui/0.38.1", false);

    state.set_essential(0, "Docs", "https://doc.rust-lang.org/std/", None);
    state.set_essential(1, "Mail", "https://mail.example", None);
    state.set_essential(2, "Code", "https://github.com/ICantPlayChess/browser", Some(t_code));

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
