//! Native `egui` internal pages (`browser://*` and `chrome://*`).

use adblock_engine::AdblockEngine;
use core::{BrowserState, TabId, TabLifecycle};
use egui::{
    Button, CornerRadius, Frame, Id, Margin, RichText, ScrollArea, Stroke, TextEdit, Ui, Vec2,
};

use crate::config::{AccentPreset, SearchEngine, ThemeMode, UiConfig};
use crate::retro_audio::RetroAudio;
use crate::storage::{Bookmark, DownloadEntry, DownloadState, HistoryEntry};
use crate::theme::{Palette, CHROME_RADIUS, SPACING_ITEM, SPACING_SECTION};
use crate::ui::invaders::InvadersGame;
use crate::ui::UiAction;

/// Supported `browser://*` / `chrome://*` internal pages.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum InternalPage {
    Settings,
    Bookmarks,
    History,
    Downloads,
    Discards,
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
        "about" | "chrome-urls" | "urls" => Some(InternalPage::About),
        "invaders" | "dino" => Some(InternalPage::Invaders),
        _ => None,
    }
}

/// Persistent UI buffers for internal page search/input fields.
#[derive(Default)]
pub struct InternalPageState {
    pub bookmark_filter: String,
    pub new_bookmark_title: String,
    pub new_bookmark_url: String,
    pub history_filter: String,
    pub new_allowlist_host: String,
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
    invaders: &mut InvadersGame,
    audio: &mut RetroAudio,
    actions: &mut Vec<UiAction>,
) {
    if page == InternalPage::Invaders {
        invaders.show(ui, p, audio);
        return;
    }

    ScrollArea::vertical()
        .id_salt(Id::unique(("internal_page", page as u8)))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::symmetric(32, 24))
                .show(ui, |ui| {
                    ui.set_max_width(760.0);
                    match page {
                        InternalPage::Settings => {
                            show_settings(ui, config, adblock, p, page_state, actions);
                        }
                        InternalPage::Bookmarks => {
                            show_bookmarks(ui, p, bookmarks, page_state, actions);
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
                        InternalPage::About => {
                            show_about(ui, p, actions);
                        }
                        InternalPage::Invaders => {}
                    }
                });
        });
}

fn page_header(ui: &mut Ui, p: &Palette, tag: &str, title: &str) {
    ui.label(RichText::new(tag).size(10.5).monospace().color(p.accent));
    ui.add_space(2.0);
    ui.label(
        RichText::new(title)
            .size(20.0)
            .strong()
            .color(p.text_primary),
    );
    ui.add_space(SPACING_SECTION);
}

fn section_card(ui: &mut Ui, p: &Palette, add_contents: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(p.surface_elevated)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(CHROME_RADIUS))
        .inner_margin(Margin::same(14))
        .show(ui, add_contents);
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

fn show_settings(
    ui: &mut Ui,
    config: &UiConfig,
    adblock: &AdblockEngine,
    p: &Palette,
    page_state: &mut InternalPageState,
    actions: &mut Vec<UiAction>,
) {
    page_header(ui, p, "SYSTEM // CONFIG", "Settings");

    section_card(ui, p, |ui| {
        ui.label(RichText::new("APPEARANCE").size(11.0).monospace().color(p.text_secondary));
        ui.add_space(SPACING_ITEM);
        ui.horizontal(|ui| {
            for (mode, label) in [
                (ThemeMode::PureBlack, "Pure Black"),
                (ThemeMode::Dark, "Dark"),
                (ThemeMode::Light, "Light"),
            ] {
                if pill_btn(ui, p, label, config.theme == mode).clicked() {
                    actions.push(UiAction::SetTheme(mode));
                }
            }
        });
        ui.add_space(SPACING_SECTION);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Accent:").size(12.0).color(p.text_secondary));
            if pill_btn(ui, p, "Default", config.accent == AccentPreset::Default).clicked() {
                actions.push(UiAction::SetAccent(AccentPreset::Default));
            }
            if pill_btn(ui, p, "EVA Amber", config.accent == AccentPreset::EvaAmber).clicked() {
                actions.push(UiAction::SetAccent(AccentPreset::EvaAmber));
            }
        });
    });

    section_card(ui, p, |ui| {
        ui.label(
            RichText::new("SEARCH & MEMORY")
                .size(11.0)
                .monospace()
                .color(p.text_secondary),
        );
        ui.add_space(SPACING_ITEM);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Search Engine:")
                    .size(12.0)
                    .color(p.text_secondary),
            );
            for eng in [SearchEngine::DuckDuckGo, SearchEngine::BraveSearch] {
                if pill_btn(ui, p, eng.label(), config.search_engine == eng).clicked() {
                    actions.push(UiAction::SetSearchEngine(eng));
                }
            }
        });
        ui.add_space(SPACING_SECTION);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("LRU Max Live Tabs: {}", config.lru_max_live_tabs))
                    .size(12.0)
                    .color(p.text_primary),
            );
            if pill_btn(ui, p, "-", false).clicked() {
                let next = config.lru_max_live_tabs.saturating_sub(1).max(2);
                actions.push(UiAction::SetLruLimit(next));
            }
            if pill_btn(ui, p, "+", false).clicked() {
                let next = (config.lru_max_live_tabs + 1).min(32);
                actions.push(UiAction::SetLruLimit(next));
            }
            if pill_btn(ui, p, "Discard idle tabs now", false).clicked() {
                actions.push(UiAction::DiscardIdleNow);
            }
        });
        ui.add_space(SPACING_ITEM);
        if pill_btn(
            ui,
            p,
            if config.restore_session {
                "Restore previous session on startup: ON"
            } else {
                "Restore previous session on startup: OFF"
            },
            config.restore_session,
        )
        .clicked()
        {
            actions.push(UiAction::ToggleRestoreSession);
        }
    });

    section_card(ui, p, |ui| {
        ui.label(
            RichText::new("CONTENT BLOCKING (EASYLIST + EASYPRIVACY)")
                .size(11.0)
                .monospace()
                .color(p.text_secondary),
        );
        ui.add_space(SPACING_ITEM);
        let blocking = adblock.is_enabled();
        if pill_btn(
            ui,
            p,
            if blocking { "BLOCKING ON" } else { "BLOCKING PAUSED" },
            blocking,
        )
        .clicked()
        {
            actions.push(UiAction::ToggleAdblockDefault);
        }
        ui.add_space(SPACING_SECTION);
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut page_state.new_allowlist_host)
                    .hint_text("Allowlist host (e.g. example.com)")
                    .desired_width(220.0),
            );
            if pill_btn(ui, p, "Add to Allowlist", false).clicked() {
                let host = page_state.new_allowlist_host.trim().to_owned();
                if !host.is_empty() {
                    adblock.set_allowlisted(&host, true);
                    page_state.new_allowlist_host.clear();
                }
            }
        });
    });

    section_card(ui, p, |ui| {
        if pill_btn(ui, p, "Clear session history & downloads", false).clicked() {
            actions.push(UiAction::ClearBrowsingData);
        }
    });
}

fn show_bookmarks(
    ui: &mut Ui,
    p: &Palette,
    bookmarks: &[Bookmark],
    page_state: &mut InternalPageState,
    actions: &mut Vec<UiAction>,
) {
    page_header(ui, p, "ARCHIVE // SAVED", "Bookmarks");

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
            ui.horizontal(|ui| {
                if pill_btn(ui, p, &bm.title, false)
                    .on_hover_text(&bm.url)
                    .clicked()
                {
                    actions.push(UiAction::NavigateUrl(bm.url.clone()));
                }
                ui.label(RichText::new(&bm.url).size(11.0).color(p.text_secondary));
                if pill_btn(ui, p, "Remove", false).clicked() {
                    actions.push(UiAction::RemoveBookmark(bm.url.clone()));
                }
            });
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
    page_header(ui, p, "LOG // NAVIGATION", "History");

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
    page_header(ui, p, "TRANSFER // QUEUE", "Downloads");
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
                DownloadState::InProgress => ("DOWNLOADING", p.accent),
                DownloadState::Completed => ("COMPLETED", p.text_primary),
                DownloadState::Canceled => ("CANCELED", p.danger),
            };
            let bytes_label = if dl.total_bytes > 0 {
                format!(
                    "{} / {}",
                    format_bytes(dl.received_bytes),
                    format_bytes(dl.total_bytes)
                )
            } else {
                format_bytes(dl.received_bytes)
            };

            ui.horizontal(|ui| {
                ui.label(RichText::new(&dl.filename).size(12.5).color(p.text_primary));
                ui.label(RichText::new(status_label).size(10.5).monospace().color(status_col));
                ui.label(RichText::new(&bytes_label).size(11.0).monospace().color(p.text_secondary));
                if pill_btn(ui, p, "Open folder", false).clicked() {
                    actions.push(UiAction::OpenDownloadFolder(dl.path.clone()));
                }
                if pill_btn(ui, p, "Remove", false).clicked() {
                    actions.push(UiAction::RemoveDownload(dl.id));
                }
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
                let protected = tab.protection.has_dirty_forms;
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
    page_header(ui, p, "INDEX // INTERNAL", "Browser Internal URLs");
    section_card(ui, p, |ui| {
        for (url, desc) in [
            ("browser://settings", "Appearance, search engine, LRU & adblock settings"),
            ("browser://bookmarks", "Persistent bookmarks manager (Ctrl+Shift+O)"),
            ("browser://history", "Session navigation history (Ctrl+H)"),
            ("browser://downloads", "Downloads queue (Ctrl+J)"),
            ("browser://discards", "Live tab memory & LRU discard controls"),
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
