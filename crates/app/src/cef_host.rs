//! CEF Off-Screen Rendering (OSR) host, persistent profile, input, and adblock integration.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use adblock_engine::AdblockEngine;
use cef::args::Args;
use cef::*;
use egui::CursorIcon;
use egui_winit::winit::event_loop::EventLoopProxy;
use egui_winit::winit::keyboard::{Key, ModifiersState, NamedKey};

/// Custom wake-up event sent from CEF's UI thread to `winit` (reactive, zero polling).
#[derive(Clone, Debug)]
pub enum AppEvent {
    CefDirty,
}

/// Raw BGRA frame delivered by CEF `OnPaint`.
pub struct OsrFrame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Updates drained from CEF on `RedrawRequested`.
pub struct CefUpdates {
    pub frame: Option<OsrFrame>,
    pub title: Option<String>,
    pub url: Option<String>,
    pub is_loading: Option<bool>,
    pub cursor: Option<CursorIcon>,
}

#[derive(Default)]
struct CefShared {
    latest_frame: Option<OsrFrame>,
    pending_title: Option<String>,
    pending_url: Option<String>,
    is_loading: Option<bool>,
    pending_cursor: Option<CursorIcon>,
    view_width: u32,
    view_height: u32,
    scale_factor: f32,
}

#[derive(Clone)]
struct SharedState {
    inner: Arc<Mutex<CefShared>>,
    proxy: EventLoopProxy<AppEvent>,
    browser: Arc<Mutex<Option<Browser>>>,
}

impl SharedState {
    fn notify(&self) {
        let _ = self.proxy.send_event(AppEvent::CefDirty);
    }
}

wrap_app! {
    struct BrowserCefApp;

    impl App {
        fn on_before_command_line_processing(
            &self,
            _process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            if let Some(cmd) = command_line {
                cmd.append_switch(Some(&CefString::from("process-per-site")));
                cmd.append_switch_with_value(
                    Some(&CefString::from("renderer-process-limit")),
                    Some(&CefString::from("4")),
                );
                cmd.append_switch_with_value(
                    Some(&CefString::from("enable-features")),
                    Some(&CefString::from(
                        "AcceleratedVideoDecodeLinuxGL,AcceleratedVideoDecodeLinuxZeroCopyGL",
                    )),
                );
            }
        }
    }
}

wrap_render_handler! {
    struct OsrRenderHandler {
        shared: SharedState,
    }

    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            if let Some(rect) = rect {
                let guard = self.shared.inner.lock().unwrap();
                let scale = guard.scale_factor.max(1.0);
                rect.x = 0;
                rect.y = 0;
                rect.width = ((guard.view_width as f32 / scale).round() as i32).max(1);
                rect.height = ((guard.view_height as f32 / scale).round() as i32).max(1);
            }
        }

        fn screen_info(
            &self,
            _browser: Option<&mut Browser>,
            screen_info: Option<&mut ScreenInfo>,
        ) -> i32 {
            if let Some(info) = screen_info {
                let guard = self.shared.inner.lock().unwrap();
                info.device_scale_factor = guard.scale_factor.max(1.0);
                return 1;
            }
            0
        }

        fn on_paint(
            &self,
            _browser: Option<&mut Browser>,
            type_: PaintElementType,
            _dirty_rects: Option<&[Rect]>,
            buffer: *const u8,
            width: i32,
            height: i32,
        ) {
            if type_ != PaintElementType::VIEW || buffer.is_null() || width <= 0 || height <= 0 {
                return;
            }
            let w = width as u32;
            let h = height as u32;
            let byte_len = (w as usize) * (h as usize) * 4;
            let slice = unsafe { std::slice::from_raw_parts(buffer, byte_len) };

            {
                let mut guard = self.shared.inner.lock().unwrap();
                guard.latest_frame = Some(OsrFrame {
                    width: w,
                    height: h,
                    bgra: slice.to_vec(),
                });
            }
            self.shared.notify();
        }
    }
}

wrap_display_handler! {
    struct OsrDisplayHandler {
        shared: SharedState,
    }

    impl DisplayHandler {
        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            if let Some(title) = title {
                let text = title.to_string();
                if !text.is_empty() {
                    self.shared.inner.lock().unwrap().pending_title = Some(text);
                    self.shared.notify();
                }
            }
        }

        fn on_address_change(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            url: Option<&CefString>,
        ) {
            if frame.as_ref().is_some_and(|f| f.is_main() != 0) {
                if let Some(url) = url {
                    self.shared.inner.lock().unwrap().pending_url = Some(url.to_string());
                    self.shared.notify();
                }
            }
        }

        fn on_cursor_change(
            &self,
            _browser: Option<&mut Browser>,
            _cursor: ::std::os::raw::c_ulong,
            type_: CursorType,
            _custom_cursor_info: Option<&CursorInfo>,
        ) -> i32 {
            let icon = map_cef_cursor(type_);
            self.shared.inner.lock().unwrap().pending_cursor = Some(icon);
            self.shared.notify();
            1
        }
    }
}

wrap_load_handler! {
    struct OsrLoadHandler {
        shared: SharedState,
    }

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            _browser: Option<&mut Browser>,
            is_loading: i32,
            _can_go_back: i32,
            _can_go_forward: i32,
        ) {
            self.shared.inner.lock().unwrap().is_loading = Some(is_loading != 0);
            self.shared.notify();
        }
    }
}

wrap_life_span_handler! {
    struct OsrLifeSpanHandler {
        shared: SharedState,
    }

    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                *self.shared.browser.lock().unwrap() = Some(browser.clone());
            }
        }
    }
}

wrap_resource_request_handler! {
    struct OsrResourceRequestHandler {
        adblock: Arc<AdblockEngine>,
    }

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let Some(req) = request else {
                return ReturnValue::CONTINUE;
            };
            let url = CefString::from(&req.url()).to_string();
            let source_url = CefString::from(&req.first_party_for_cookies()).to_string();
            let rtype = resource_type_str(req.resource_type());

            if self.adblock.should_block(&url, &source_url, rtype).blocked {
                ReturnValue::CANCEL
            } else {
                ReturnValue::CONTINUE
            }
        }
    }
}

wrap_request_handler! {
    struct OsrRequestHandler {
        adblock: Arc<AdblockEngine>,
    }

    impl RequestHandler {
        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            _is_navigation: i32,
            _is_download: i32,
            _request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut i32>,
        ) -> Option<ResourceRequestHandler> {
            Some(OsrResourceRequestHandler::new(Arc::clone(&self.adblock)))
        }
    }
}

wrap_client! {
    struct OsrClient {
        render: RenderHandler,
        display: DisplayHandler,
        load: LoadHandler,
        life_span: LifeSpanHandler,
        request: RequestHandler,
    }

    impl Client {
        fn render_handler(&self) -> Option<RenderHandler> {
            Some(self.render.clone())
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(self.display.clone())
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(self.load.clone())
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(self.life_span.clone())
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(self.request.clone())
        }
    }
}

/// Runs CEF's subprocess hook at the very top of `main()`.
///
/// Returns `Some(exit_code)` if this process is a CEF child subprocess and should exit.
pub fn try_execute_subprocess() -> Option<i32> {
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = Args::new();
    let mut app = BrowserCefApp::new();
    let code = execute_process(Some(args.as_main_args()), Some(&mut app), std::ptr::null_mut());
    if code >= 0 {
        Some(code)
    } else {
        None
    }
}

/// Manages the CEF runtime and active OSR browser instance.
pub struct CefHost {
    shared: SharedState,
}

impl CefHost {
    /// Initializes CEF in OSR (`windowless_rendering_enabled`) + `Alloy` style
    /// with a persistent XDG profile directory.
    pub fn new(
        adblock: Arc<AdblockEngine>,
        proxy: EventLoopProxy<AppEvent>,
        initial_url: &str,
        width: u32,
        height: u32,
        scale_factor: f32,
    ) -> Result<Self, String> {
        let profile_dir = persistent_profile_dir();
        if let Err(err) = std::fs::create_dir_all(&profile_dir) {
            return Err(format!("failed to create CEF profile dir {}: {err}", profile_dir.display()));
        }
        let profile_str = profile_dir.to_string_lossy().into_owned();

        let args = Args::new();
        let mut app = BrowserCefApp::new();
        let settings = Settings {
            windowless_rendering_enabled: 1,
            multi_threaded_message_loop: 1,
            no_sandbox: 1,
            persist_session_cookies: 1,
            root_cache_path: CefString::from(profile_str.as_str()),
            cache_path: CefString::from(profile_str.as_str()),
            ..Default::default()
        };

        let ok = initialize(
            Some(args.as_main_args()),
            Some(&settings),
            Some(&mut app),
            std::ptr::null_mut(),
        );
        if ok == 0 {
            return Err("cef::initialize failed".to_owned());
        }

        let shared = SharedState {
            inner: Arc::new(Mutex::new(CefShared {
                view_width: width.max(1),
                view_height: height.max(1),
                scale_factor: scale_factor.max(1.0),
                ..Default::default()
            })),
            proxy,
            browser: Arc::new(Mutex::new(None)),
        };

        let mut client = OsrClient::new(
            OsrRenderHandler::new(shared.clone()),
            OsrDisplayHandler::new(shared.clone()),
            OsrLoadHandler::new(shared.clone()),
            OsrLifeSpanHandler::new(shared.clone()),
            OsrRequestHandler::new(adblock),
        );

        let window_info = WindowInfo {
            windowless_rendering_enabled: 1,
            runtime_style: RuntimeStyle::ALLOY,
            ..Default::default()
        };
        let browser_settings = BrowserSettings {
            windowless_frame_rate: 60,
            ..Default::default()
        };

        let url_str = CefString::from(initial_url);
        let created = browser_host_create_browser(
            Some(&window_info),
            Some(&mut client),
            Some(&url_str),
            Some(&browser_settings),
            None,
            None,
        );
        if created == 0 {
            return Err("cef::browser_host_create_browser failed".to_owned());
        }

        Ok(Self { shared })
    }

    pub fn resize(&self, width: u32, height: u32, scale_factor: f32) {
        let mut guard = self.shared.inner.lock().unwrap();
        let changed = guard.view_width != width.max(1)
            || guard.view_height != height.max(1)
            || (guard.scale_factor - scale_factor.max(1.0)).abs() > 0.01;
        guard.view_width = width.max(1);
        guard.view_height = height.max(1);
        guard.scale_factor = scale_factor.max(1.0);
        drop(guard);

        if changed {
            if let Some(browser) = self.shared.browser.lock().unwrap().as_ref() {
                if let Some(host) = browser.host() {
                    host.was_resized();
                }
            }
        }
    }

    pub fn set_focus(&self, focused: bool) {
        if let Some(browser) = self.shared.browser.lock().unwrap().as_ref() {
            if let Some(host) = browser.host() {
                host.set_focus(i32::from(focused));
            }
        }
    }

    pub fn navigate(&self, url: &str) {
        if let Some(browser) = self.shared.browser.lock().unwrap().as_ref() {
            if let Some(frame) = browser.main_frame() {
                let cef_url = CefString::from(url);
                frame.load_url(Some(&cef_url));
            }
        }
    }

    pub fn go_back(&self) {
        if let Some(browser) = self.shared.browser.lock().unwrap().as_ref() {
            browser.go_back();
        }
    }

    pub fn go_forward(&self) {
        if let Some(browser) = self.shared.browser.lock().unwrap().as_ref() {
            browser.go_forward();
        }
    }

    pub fn reload(&self) {
        if let Some(browser) = self.shared.browser.lock().unwrap().as_ref() {
            browser.reload();
        }
    }

    pub fn send_mouse_move(&self, x: i32, y: i32, modifiers: u32) {
        if let Some(browser) = self.shared.browser.lock().unwrap().as_ref() {
            if let Some(host) = browser.host() {
                let ev = MouseEvent { x, y, modifiers };
                host.send_mouse_move_event(Some(&ev), 0);
            }
        }
    }

    pub fn send_mouse_click(
        &self,
        x: i32,
        y: i32,
        button: MouseButtonType,
        up: bool,
        click_count: i32,
        modifiers: u32,
    ) {
        if let Some(browser) = self.shared.browser.lock().unwrap().as_ref() {
            if let Some(host) = browser.host() {
                let ev = MouseEvent { x, y, modifiers };
                host.send_mouse_click_event(Some(&ev), button, i32::from(up), click_count);
            }
        }
    }

    pub fn send_mouse_wheel(&self, x: i32, y: i32, dx: i32, dy: i32, modifiers: u32) {
        if let Some(browser) = self.shared.browser.lock().unwrap().as_ref() {
            if let Some(host) = browser.host() {
                let ev = MouseEvent { x, y, modifiers };
                host.send_mouse_wheel_event(Some(&ev), dx, dy);
            }
        }
    }

    pub fn send_key_event(
        &self,
        pressed: bool,
        windows_vk: i32,
        text_char: Option<char>,
        modifiers: u32,
    ) {
        if let Some(browser) = self.shared.browser.lock().unwrap().as_ref() {
            if let Some(host) = browser.host() {
                let ev = KeyEvent {
                    size: std::mem::size_of::<KeyEvent>(),
                    type_: if pressed {
                        KeyEventType::RAWKEYDOWN
                    } else {
                        KeyEventType::KEYUP
                    },
                    modifiers,
                    windows_key_code: windows_vk,
                    ..Default::default()
                };
                host.send_key_event(Some(&ev));

                let has_cmd = (modifiers & (4 | 8)) != 0;
                if pressed && !has_cmd {
                    if let Some(ch) = text_char {
                        let char_ev = KeyEvent {
                            size: std::mem::size_of::<KeyEvent>(),
                            type_: KeyEventType::CHAR,
                            modifiers,
                            windows_key_code: ch as i32,
                            character: ch as u16,
                            unmodified_character: ch as u16,
                            ..Default::default()
                        };
                        host.send_key_event(Some(&char_ev));
                    }
                }
            }
        }
    }

    pub fn take_updates(&self) -> CefUpdates {
        let mut guard = self.shared.inner.lock().unwrap();
        CefUpdates {
            frame: guard.latest_frame.take(),
            title: guard.pending_title.take(),
            url: guard.pending_url.take(),
            is_loading: guard.is_loading.take(),
            cursor: guard.pending_cursor.take(),
        }
    }

    pub fn shutdown(self) {
        if let Some(browser) = self.shared.browser.lock().unwrap().take() {
            if let Some(host) = browser.host() {
                host.close_browser(1);
            }
        }
        shutdown();
    }
}

/// Converts `winit` modifiers and mouse button state into CEF `EVENTFLAG_*` bitmask.
#[must_use]
pub fn cef_modifiers(mods: ModifiersState, left_down: bool) -> u32 {
    let mut flags = 0u32;
    if mods.shift_key() {
        flags |= 2;
    }
    if mods.control_key() {
        flags |= 4;
    }
    if mods.alt_key() {
        flags |= 8;
    }
    if left_down {
        flags |= 16;
    }
    flags
}

/// Maps `winit::keyboard::Key` to Chromium/Windows `VK_*` virtual key code.
#[must_use]
pub fn winit_key_to_vk(key: &Key) -> i32 {
    match key {
        Key::Named(named) => match named {
            NamedKey::Backspace => 0x08,
            NamedKey::Tab => 0x09,
            NamedKey::Enter => 0x0D,
            NamedKey::Shift => 0x10,
            NamedKey::Control => 0x11,
            NamedKey::Alt => 0x12,
            NamedKey::Escape => 0x1B,
            NamedKey::Space => 0x20,
            NamedKey::PageUp => 0x21,
            NamedKey::PageDown => 0x22,
            NamedKey::End => 0x23,
            NamedKey::Home => 0x24,
            NamedKey::ArrowLeft => 0x25,
            NamedKey::ArrowUp => 0x26,
            NamedKey::ArrowRight => 0x27,
            NamedKey::ArrowDown => 0x28,
            NamedKey::Delete => 0x2E,
            NamedKey::F5 => 0x74,
            _ => 0,
        },
        Key::Character(s) => {
            let Some(ch) = s.chars().next() else {
                return 0;
            };
            let upper = ch.to_ascii_uppercase();
            if upper.is_ascii_alphanumeric() {
                upper as i32
            } else {
                match ch {
                    ';' | ':' => 0xBA,
                    '=' | '+' => 0xBB,
                    ',' | '<' => 0xBC,
                    '-' | '_' => 0xBD,
                    '.' | '>' => 0xBE,
                    '/' | '?' => 0xBF,
                    '`' | '~' => 0xC0,
                    '[' | '{' => 0xDB,
                    '\\' | '|' => 0xDC,
                    ']' | '}' => 0xDD,
                    '\'' | '"' => 0xDE,
                    _ => ch as i32,
                }
            }
        }
        _ => 0,
    }
}

fn persistent_profile_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("browser-cef-profile");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home).join(".local/share/browser-cef-profile");
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        return PathBuf::from(local).join("browser-cef-profile");
    }
    std::env::temp_dir().join("browser-cef-profile")
}

fn map_cef_cursor(kind: CursorType) -> CursorIcon {
    if kind == CursorType::HAND {
        CursorIcon::PointingHand
    } else if kind == CursorType::IBEAM {
        CursorIcon::Text
    } else if kind == CursorType::CROSS {
        CursorIcon::Crosshair
    } else if kind == CursorType::WAIT {
        CursorIcon::Wait
    } else if kind == CursorType::HELP {
        CursorIcon::Help
    } else if kind == CursorType::EASTRESIZE || kind == CursorType::WESTRESIZE || kind == CursorType::EASTWESTRESIZE {
        CursorIcon::ResizeHorizontal
    } else if kind == CursorType::NORTHRESIZE || kind == CursorType::SOUTHRESIZE || kind == CursorType::NORTHSOUTHRESIZE {
        CursorIcon::ResizeVertical
    } else if kind == CursorType::NOTALLOWED {
        CursorIcon::NotAllowed
    } else if kind == CursorType::NONE {
        CursorIcon::None
    } else if kind == CursorType::GRAB {
        CursorIcon::Grab
    } else if kind == CursorType::GRABBING {
        CursorIcon::Grabbing
    } else {
        CursorIcon::Default
    }
}

fn resource_type_str(rt: ResourceType) -> &'static str {
    match rt {
        ResourceType::MAIN_FRAME => "document",
        ResourceType::SUB_FRAME => "subdocument",
        ResourceType::STYLESHEET => "stylesheet",
        ResourceType::SCRIPT => "script",
        ResourceType::IMAGE => "image",
        ResourceType::FONT_RESOURCE => "font",
        ResourceType::SUB_RESOURCE => "other",
        ResourceType::OBJECT => "object",
        ResourceType::MEDIA => "media",
        ResourceType::XHR => "xmlhttprequest",
        ResourceType::PING => "ping",
        ResourceType::CSP_REPORT => "csp_report",
        _ => "other",
    }
}
