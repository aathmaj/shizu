//! Native `egui` internal pages (`browser://*` and `chrome://*`).

use adblock_engine::AdblockEngine;
use core::{BrowserState, TabId, TabLifecycle};
use egui::{
    Button, CornerRadius, Frame, Id, Margin, RichText, ScrollArea, Stroke, TextEdit, Ui, Vec2,
};

use crate::config::UiConfig;
use crate::retro_audio::RetroAudio;
use crate::storage::{Bookmark, DownloadEntry, DownloadState, HistoryEntry};
use crate::theme::{Palette, CHROME_RADIUS, MODAL_RADIUS, SPACING_ITEM, SPACING_SECTION};
use crate::ui::invaders::InvadersGame;
use crate::ui::settings_page::{show_settings_page, SettingsCategory};
use crate::ui::{BookmarkContextMenu, BookmarkEditState, SidebarAnimState, UiAction};

/// Supported `browser://*` / `chrome://*` internal pages.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum InternalPage {
    Settings,
    Bookmarks,
    History,
    Downloads,
    Discards,
    Gpu,
    About,
    Invaders,
}

/// Parses a `browser://...` or `chrome://...` URL into an [`InternalPage`].
#[must_use]
pub fn parse_internal_url(url: &str) -> Option<InternalPage> {
    let rest = url
        .strip_prefix("browser://")
        .or_else(|| url.strip_prefix("chrome://"))?;
    let slug = rest.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    match slug.as_str() {
        "settings" => Some(InternalPage::Settings),
        "bookmarks" => Some(InternalPage::Bookmarks),
        "history" => Some(InternalPage::History),
        "downloads" => Some(InternalPage::Downloads),
        "discards" => Some(InternalPage::Discards),
        "gpu" => Some(InternalPage::Gpu),
        "about" | "chrome-urls" | "urls" => Some(InternalPage::About),
        "invaders" | "dino" => Some(InternalPage::Invaders),
        _ => None,
    }
}

/// Persistent UI buffers for internal page search/input fields.
pub struct InternalPageState {
    pub bookmark_filter: String,
    pub new_bookmark_title: String,
    pub new_bookmark_url: String,
    pub history_filter: String,
    pub new_allowlist_host: String,
    pub settings_category: SettingsCategory,
    pub settings_search: String,
    pub startup_url_draft: String,
    pub custom_search_draft: String,
    pub download_dir_draft: String,
    pub extension_path_draft: String,
    pub extension_status: String,
    pub language_draft: String,
    pub clear_history: bool,
    pub clear_bookmarks: bool,
    pub clear_downloads: bool,
    pub clear_favicons: bool,
    pub clear_cef_cache: bool,
    pub reset_confirm: bool,
}

impl Default for InternalPageState {
    fn default() -> Self {
        Self {
            bookmark_filter: String::new(),
            new_bookmark_title: String::new(),
            new_bookmark_url: String::new(),
            history_filter: String::new(),
            new_allowlist_host: String::new(),
            settings_category: SettingsCategory::GetStarted,
            settings_search: String::new(),
            startup_url_draft: String::new(),
            custom_search_draft: String::new(),
            download_dir_draft: String::new(),
            extension_path_draft: String::new(),
            extension_status: String::new(),
            language_draft: String::new(),
            clear_history: true,
            clear_bookmarks: false,
            clear_downloads: true,
            clear_favicons: false,
            clear_cef_cache: false,
            reset_confirm: false,
        }
    }
}

/// Renders the requested internal page natively inside the viewport.
#[allow(clippy::too_many_arguments)]
pub fn show_internal_page(
    ui: &mut Ui,
    page: InternalPage,
    state: &BrowserState,
    config: &UiConfig,
    adblock: &AdblockEngine,
    p: &Palette,
    bookmarks: &[Bookmark],
    history: &[HistoryEntry],
    downloads: &[DownloadEntry],
    page_state: &mut InternalPageState,
    anim: &mut SidebarAnimState,
    invaders: &mut InvadersGame,
    audio: &mut RetroAudio,
    actions: &mut Vec<UiAction>,
) {
    if page == InternalPage::Invaders {
        invaders.show(ui, p, audio);
        return;
    }
    if page == InternalPage::Settings {
        show_settings_page(ui, config, adblock, p, page_state, actions);
        return;
    }

    ScrollArea::vertical()
        .id_salt(Id::unique(("internal_page", page as u8)))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::symmetric(28, 24))
                .show(ui, |ui| {
                    ui.set_max_width(680.0);
                    match page {
                        InternalPage::Settings => {}
                        InternalPage::Bookmarks => {
                            show_bookmarks(ui, p, bookmarks, page_state, anim, actions);
                        }
                        InternalPage::History => {
                            show_history(ui, p, history, page_state, actions);
                        }
                        InternalPage::Downloads => {
                            show_downloads(ui, p, downloads, actions);
                        }
                        InternalPage::Discards => {
                            show_discards(ui, state, p, actions);
                        }
                        InternalPage::Gpu => {
                            show_gpu(ui, config, p);
                        }
                        InternalPage::About => {
                            show_about(ui, p, actions);
                        }
                        InternalPage::Invaders => {}
                    }
                });
        });
}

fn page_header(ui: &mut Ui, p: &Palette, subtitle: &str, title: &str) {
    ui.label(
        RichText::new(title)
            .size(20.0)
            .strong()
            .color(p.text_primary),
    );
    ui.add_space(4.0);
    ui.label(RichText::new(subtitle).size(12.5).color(p.text_secondary));
    ui.add_space(SPACING_SECTION * 1.5);
}

fn section_card(ui: &mut Ui, p: &Palette, add_contents: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(p.surface_elevated)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(MODAL_RADIUS))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
    ui.add_space(SPACING_SECTION);
}

fn pill_btn(ui: &mut Ui, p: &Palette, label: &str, selected: bool) -> egui::Response {
    let btn = Button::new(RichText::new(label).size(12.0).color(if selected {
        p.accent
    } else {
        p.text_primary
    }))
    .fill(if selected {
        p.surface_active
    } else {
        p.sidebar_bg
    })
    .stroke(Stroke::new(
        1.0,
        if selected { p.accent } else { p.border },
    ))
    .corner_radius(CornerRadius::same(CHROME_RADIUS))
    .min_size(Vec2::new(0.0, 26.0));
    ui.add(btn)
}

fn show_gpu(ui: &mut Ui, config: &UiConfig, p: &Palette) {
    page_header(ui, p, "Graphics diagnostics and feature flags", "GPU & WebGPU Status");
    section_card(ui, p, |ui| {
        for (k, v) in [
            ("CEF Version", "158.0.7 (Alloy OSR)".to_owned()),
            (
                "Hardware Acceleration",
                if config.hardware_accel { "Enabled" } else { "Disabled" }.to_owned(),
            ),
            (
                "Experimental WebGPU",
                if config.experimental_webgpu {
                    "Enabled (--enable-unsafe-webgpu, --use-angle=vulkan / --enable-features=Vulkan)"
                } else {
                    "Disabled"
                }
                .to_owned(),
            ),
            ("OSR Frame Path", "Direct BGRA wgpu::Texture + dirty_rects".to_owned()),
            ("UI Renderer", "winit + egui-wgpu 0.38.1 (Reactive)".to_owned()),
        ] {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{k}:")).size(12.0).monospace().color(p.text_secondary));
                ui.label(RichText::new(v).size(12.0).color(p.text_primary));
            });
            ui.add_space(4.0);
        }
    });
}

fn show_bookmarks(
    ui: &mut Ui,
    p: &Palette,
    bookmarks: &[Bookmark],
    page_state: &mut InternalPageState,
    anim: &mut SidebarAnimState,
    actions: &mut Vec<UiAction>,
) {
    page_header(ui, p, "Saved pages and bookmarks bar items", "Bookmarks");

    section_card(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut page_state.bookmark_filter)
                    .hint_text("Filter bookmarks...")
                    .desired_width(200.0),
            );
            ui.add(
                TextEdit::singleline(&mut page_state.new_bookmark_title)
                    .hint_text("Title")
                    .desired_width(140.0),
            );
            ui.add(
                TextEdit::singleline(&mut page_state.new_bookmark_url)
                    .hint_text("https://...")
                    .desired_width(200.0),
            );
            if pill_btn(ui, p, "+ Add", false).clicked() {
                let url = page_state.new_bookmark_url.trim().to_owned();
                if !url.is_empty() {
                    let title = if page_state.new_bookmark_title.trim().is_empty() {
                        url.clone()
                    } else {
                        page_state.new_bookmark_title.trim().to_owned()
                    };
                    actions.push(UiAction::AddBookmark { title, url });
                    page_state.new_bookmark_title.clear();
                    page_state.new_bookmark_url.clear();
                }
            }
        });
    });

    let q = page_state.bookmark_filter.to_ascii_lowercase();
    section_card(ui, p, |ui| {
        if bookmarks.is_empty() {
            ui.label(
                RichText::new("No bookmarks saved yet (press Ctrl+D on any page).")
                    .size(12.5)
                    .color(p.text_secondary),
            );
            return;
        }
        for bm in bookmarks {
            if !q.is_empty()
                && !bm.title.to_ascii_lowercase().contains(&q)
                && !bm.url.to_ascii_lowercase().contains(&q)
            {
                continue;
            }
            let row_resp = ui.horizontal(|ui| {
                let open_btn = pill_btn(ui, p, &bm.title, false).on_hover_text(&bm.url);
                if open_btn.clicked() {
                    actions.push(UiAction::NavigateUrl(bm.url.clone()));
                }
                if open_btn.secondary_clicked() {
                    if let Some(pos) = ui.ctx().pointer_latest_pos() {
                        anim.bookmark_context_menu = Some(BookmarkContextMenu {
                            url: bm.url.clone(),
                            screen_pos: pos,
                        });
                    }
                }
                ui.label(RichText::new(&bm.url).size(11.5).color(p.text_secondary));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill_btn(ui, p, "Delete", false).clicked() {
                        actions.push(UiAction::RemoveBookmark(bm.url.clone()));
                    }
                    if pill_btn(ui, p, "Edit", false).clicked() {
                        anim.bookmark_edit = Some(BookmarkEditState {
                            original_url: bm.url.clone(),
                            title: bm.title.clone(),
                            url: bm.url.clone(),
                            pinned_to_bar: bm.pinned_to_bar,
                            screen_pos: ui.ctx().pointer_latest_pos(),
                        });
                    }
                    if pill_btn(
                        ui,
                        p,
                        if bm.pinned_to_bar { "Pinned" } else { "Pin to bar" },
                        bm.pinned_to_bar,
                    )
                    .clicked()
                    {
                        actions.push(UiAction::ToggleBookmarkPinned(bm.url.clone()));
                    }
                });
            });
            if row_resp.response.secondary_clicked() {
                if let Some(pos) = ui.ctx().pointer_latest_pos() {
                    anim.bookmark_context_menu = Some(BookmarkContextMenu {
                        url: bm.url.clone(),
                        screen_pos: pos,
                    });
                }
            }
            ui.add_space(SPACING_ITEM);
        }
    });
}

fn show_history(
    ui: &mut Ui,
    p: &Palette,
    history: &[HistoryEntry],
    page_state: &mut InternalPageState,
    actions: &mut Vec<UiAction>,
) {
    page_header(ui, p, "Session navigation history", "History");

    section_card(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut page_state.history_filter)
                    .hint_text("Search history...")
                    .desired_width(260.0),
            );
            if pill_btn(ui, p, "Clear History", false).clicked() {
                actions.push(UiAction::ClearHistory);
            }
        });
    });

    let q = page_state.history_filter.to_ascii_lowercase();
    section_card(ui, p, |ui| {
        if history.is_empty() {
            ui.label(
                RichText::new("History is empty.")
                    .size(12.5)
                    .color(p.text_secondary),
            );
            return;
        }
        for entry in history.iter().rev() {
            if !q.is_empty()
                && !entry.title.to_ascii_lowercase().contains(&q)
                && !entry.url.to_ascii_lowercase().contains(&q)
            {
                continue;
            }
            ui.horizontal(|ui| {
                if pill_btn(ui, p, &entry.title, false)
                    .on_hover_text(&entry.url)
                    .clicked()
                {
                    actions.push(UiAction::NavigateUrl(entry.url.clone()));
                }
                ui.label(RichText::new(&entry.url).size(11.0).color(p.text_secondary));
            });
            ui.add_space(SPACING_ITEM);
        }
    });
}

fn show_downloads(
    ui: &mut Ui,
    p: &Palette,
    downloads: &[DownloadEntry],
    actions: &mut Vec<UiAction>,
) {
    page_header(ui, p, "Active and recent file transfers", "Downloads");
    section_card(ui, p, |ui| {
        if pill_btn(ui, p, "Clear Downloads", false).clicked() {
            actions.push(UiAction::ClearDownloads);
        }
        ui.add_space(SPACING_SECTION);
        if downloads.is_empty() {
            ui.label(
                RichText::new("No recent downloads.")
                    .size(12.5)
                    .color(p.text_secondary),
            );
            return;
        }
        for dl in downloads {
            let (status_label, status_col) = match dl.state {
                DownloadState::InProgress if dl.is_paused => ("PAUSED", p.text_secondary),
                DownloadState::InProgress => ("DOWNLOADING", p.accent),
                DownloadState::Completed => ("COMPLETED", p.text_primary),
                DownloadState::Canceled => ("CANCELED", p.danger),
            };
            let bytes_label = if dl.total_bytes > 0 {
                format!(
                    "{} / {} ({:.0}%)",
                    format_bytes(dl.received_bytes),
                    format_bytes(dl.total_bytes),
                    dl.percent()
                )
            } else {
                format_bytes(dl.received_bytes)
            };
            let speed_label = if dl.state == DownloadState::InProgress && !dl.is_paused && dl.speed_bps > 0 {
                format!("{}/s", format_bytes(dl.speed_bps))
            } else {
                String::new()
            };

            ui.horizontal(|ui| {
                ui.label(RichText::new(&dl.filename).size(12.5).color(p.text_primary));
                ui.label(RichText::new(status_label).size(10.5).monospace().color(status_col));
                ui.label(RichText::new(&bytes_label).size(11.0).monospace().color(p.text_secondary));
                if !speed_label.is_empty() {
                    ui.label(RichText::new(&speed_label).size(11.0).monospace().color(p.accent));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if dl.state == DownloadState::InProgress {
                        if pill_btn(ui, p, "Cancel", false).clicked() {
                            actions.push(UiAction::DownloadCancel(dl.id));
                        }
                        if dl.is_paused {
                            if pill_btn(ui, p, "Resume", false).clicked() {
                                actions.push(UiAction::DownloadResume(dl.id));
                            }
                        } else if pill_btn(ui, p, "Pause", false).clicked() {
                            actions.push(UiAction::DownloadPause(dl.id));
                        }
                    } else if pill_btn(ui, p, "Remove", false).clicked() {
                        actions.push(UiAction::RemoveDownload(dl.id));
                    }
                    if pill_btn(ui, p, "Open folder", false).clicked() {
                        actions.push(UiAction::OpenDownloadFolder(dl.path.clone()));
                    }
                });
            });
            ui.add_space(SPACING_ITEM);
        }
    });
}

fn show_discards(
    ui: &mut Ui,
    state: &BrowserState,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    page_header(ui, p, "TELEMETRY // MEMORY", "Tab Discards & LRU");

    let live_count = state
        .tabs()
        .filter(|t| !t.url.is_empty() && t.lifecycle != TabLifecycle::Discarded)
        .count();
    let discarded_count = state
        .tabs()
        .filter(|t| t.lifecycle == TabLifecycle::Discarded)
        .count();
    let total_blocked: u64 = state.tabs().map(|t| t.blocked_count as u64).sum();

    section_card(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("LIVE {live_count:02}"))
                    .size(11.5)
                    .monospace()
                    .strong()
                    .color(p.accent),
            );
            ui.add_space(14.0);
            ui.label(
                RichText::new(format!("DISCARDED {discarded_count:02}"))
                    .size(11.5)
                    .monospace()
                    .color(p.text_secondary),
            );
            ui.add_space(14.0);
            ui.label(
                RichText::new(format!("BLOCKED {total_blocked}"))
                    .size(11.5)
                    .monospace()
                    .color(p.text_discarded),
            );
        });
        ui.add_space(8.0);
        // EVA-UI inspired segmented telemetry bar (pure egui, zero JS/CSS)
        let segs = 20usize;
        let max_ref = (live_count + discarded_count).max(6);
        let filled = ((live_count as f32 / max_ref as f32) * segs as f32).round() as usize;
        let bar_w = ui.available_width().clamp(180.0, 520.0);
        let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 12.0), egui::Sense::hover());
        let gap = 3.0;
        let seg_w = (bar_w - gap * (segs as f32 - 1.0)) / segs as f32;
        for i in 0..segs {
            let x = bar_rect.left() + i as f32 * (seg_w + gap);
            let sr = egui::Rect::from_min_size(egui::pos2(x, bar_rect.top()), Vec2::new(seg_w, 12.0));
            let col = if i < filled {
                p.accent
            } else {
                p.surface_elevated
            };
            ui.painter().rect_filled(sr, CornerRadius::same(2), col);
        }
    });
    ui.add_space(12.0);

    section_card(ui, p, |ui| {
        let mut tabs: Vec<_> = state.tabs().collect();
        tabs.sort_by(|a, b| b.last_accessed_seq.cmp(&a.last_accessed_seq));

        for tab in tabs {
            let status = if tab.url.is_empty() {
                "STANDBY"
            } else if tab.lifecycle == TabLifecycle::Discarded {
                "DISCARDED"
            } else {
                "LIVE"
            };
            let status_col = if status == "DISCARDED" {
                p.text_discarded
            } else {
                p.accent
            };

            ui.horizontal(|ui| {
                ui.label(RichText::new(status).size(11.0).monospace().color(status_col));
                ui.label(RichText::new(&tab.title).size(12.5).color(p.text_primary));
                ui.label(
                    RichText::new(format!("blk:{} seq:{}", tab.blocked_count, tab.last_accessed_seq))
                        .size(11.0)
                        .monospace()
                        .color(p.text_secondary),
                );
                if tab.is_discarded() {
                    if pill_btn(ui, p, "Wake", false).clicked() {
                        actions.push(UiAction::ActivateTab(tab.id));
                    }
                } else if !tab.protection.is_active {
                    if pill_btn(ui, p, "Discard", false).clicked() {
                        actions.push(UiAction::DiscardTab(tab.id));
                    }
                }
                let protected = tab.protection.is_user_protected;
                if pill_btn(
                    ui,
                    p,
                    if protected { "Protected" } else { "Protect" },
                    protected,
                )
                .clicked()
                {
                    actions.push(UiAction::ToggleTabProtect(tab.id));
                }
            });
            ui.add_space(SPACING_ITEM);
        }
    });
}

fn show_about(ui: &mut Ui, p: &Palette, actions: &mut Vec<UiAction>) {
    page_header(ui, p, "INDEX // INTERNAL", "Shizu Internal URLs");
    section_card(ui, p, |ui| {
        for (url, desc) in [
            ("browser://settings", "Appearance, search engine, LRU & adblock settings"),
            ("browser://bookmarks", "Persistent bookmarks manager (Ctrl+Shift+O)"),
            ("browser://history", "Session navigation history (Ctrl+H)"),
            ("browser://downloads", "Downloads queue (Ctrl+J)"),
            ("browser://discards", "Live tab memory & LRU discard controls"),
            ("browser://gpu", "GPU & WebGPU diagnostic status"),
            ("browser://about", "This internal URL index (chrome://chrome-urls)"),
        ] {
            ui.horizontal(|ui| {
                if pill_btn(ui, p, url, false).clicked() {
                    actions.push(UiAction::NavigateUrl(url.to_owned()));
                }
                ui.label(RichText::new(desc).size(12.0).color(p.text_secondary));
            });
            ui.add_space(SPACING_ITEM);
        }
    });
}

/// Formats a byte count into human-readable units.
fn format_bytes(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    if b < 1024.0 {
        format!("{bytes} B")
    } else if b < 1024.0 * 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", b / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", b / (1024.0 * 1024.0 * 1024.0))
    }
}

/// Helper to avoid unused `TabId` warning in non-cef builds if needed.
#[allow(dead_code)]
fn _keep_tab_id(_id: TabId) {}
