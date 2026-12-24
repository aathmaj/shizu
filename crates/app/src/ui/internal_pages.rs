//! Native `egui` internal pages (`browser://*` and `chrome://*`).

use adblock_engine::AdblockEngine;
use core::{BrowserState, TabId, TabLifecycle};
use egui::{
    Button, CornerRadius, Frame, Id, Margin, RichText, ScrollArea, Stroke, TextEdit, Ui, Vec2,
};

use crate::config::{
    AccentPreset, SearchEngine, StartupBehavior, TabLayout, ThemeMode, UiConfig,
};
use crate::retro_audio::RetroAudio;
use crate::storage::{downloads_dir, Bookmark, DownloadEntry, DownloadState, HistoryEntry};
use crate::theme::{lerp_color, Palette, CHROME_RADIUS, SPACING_ITEM, SPACING_SECTION};
use crate::ui::icons::{self, IconKind};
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

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum SettingsCategory {
    #[default]
    GetStarted,
    Appearance,
    Shields,
    Privacy,
    SearchEngine,
    Downloads,
    Performance,
    System,
    Reset,
    About,
}

impl SettingsCategory {
    const ALL: &[Self] = &[
        Self::GetStarted,
        Self::Appearance,
        Self::Shields,
        Self::Privacy,
        Self::SearchEngine,
        Self::Downloads,
        Self::Performance,
        Self::System,
        Self::Reset,
        Self::About,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::GetStarted => "Get started",
            Self::Appearance => "Appearance",
            Self::Shields => "Shields",
            Self::Privacy => "Privacy & security",
            Self::SearchEngine => "Search engine",
            Self::Downloads => "Downloads",
            Self::Performance => "Performance",
            Self::System => "System",
            Self::Reset => "Reset settings",
            Self::About => "About",
        }
    }

    const fn icon(self) -> IconKind {
        match self {
            Self::GetStarted => IconKind::Globe,
            Self::Appearance => IconKind::Sliders,
            Self::Shields => IconKind::Shield,
            Self::Privacy => IconKind::Lock,
            Self::SearchEngine => IconKind::Search,
            Self::Downloads => IconKind::Download,
            Self::Performance => IconKind::Cpu,
            Self::System => IconKind::Gear,
            Self::Reset => IconKind::Reload,
            Self::About => IconKind::Info,
        }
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
                .inner_margin(Margin::symmetric(28, 24))
                .show(ui, |ui| {
                    if page == InternalPage::Settings {
                        ui.set_max_width(960.0);
                        show_settings(ui, config, adblock, p, page_state, actions);
                        return;
                    }
                    ui.set_max_width(780.0);
                    match page {
                        InternalPage::Settings => {}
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
    if page_state.startup_url_draft.is_empty() && !config.startup_url.is_empty() {
        page_state.startup_url_draft = config.startup_url.clone();
    }
    if page_state.custom_search_draft.is_empty() && !config.custom_search_url.is_empty() {
        page_state.custom_search_draft = config.custom_search_url.clone();
    }
    if page_state.download_dir_draft.is_empty() && !config.custom_download_dir.is_empty() {
        page_state.download_dir_draft = config.custom_download_dir.clone();
    }

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            page_header(ui, p, "BRAVE ORIGIN // CONFIG", "Settings");
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                TextEdit::singleline(&mut page_state.settings_search)
                    .hint_text("Search settings...")
                    .desired_width(240.0),
            );
        });
    });

    let q = page_state.settings_search.trim().to_ascii_lowercase();
    let searching = !q.is_empty();

    ui.horizontal_top(|ui| {
        // Left category navigation
        ui.vertical(|ui| {
            ui.set_width(188.0);
            for &cat in SettingsCategory::ALL {
                let selected = !searching && page_state.settings_category == cat;
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(184.0, 30.0),
                    egui::Sense::click(),
                );
                let hover_t = ui.ctx().animate_bool_with_time(
                    Id::unique(("set_cat", cat as u8)),
                    resp.hovered() && !selected,
                    0.08,
                );
                let bg = if selected {
                    p.surface_active
                } else {
                    lerp_color(egui::Color32::TRANSPARENT, p.surface_hover, hover_t)
                };
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(CHROME_RADIUS), bg);
                if selected {
                    ui.painter().rect_filled(
                        egui::Rect::from_center_size(
                            egui::pos2(rect.left() + 2.0, rect.center().y),
                            Vec2::new(2.0, 14.0),
                        ),
                        CornerRadius::same(1),
                        p.accent,
                    );
                }
                icons::paint(
                    ui,
                    egui::pos2((rect.left() + 16.0).round(), rect.center().y.round()),
                    cat.icon(),
                    if selected { p.accent } else { p.text_secondary },
                );
                ui.painter().text(
                    egui::pos2((rect.left() + 32.0).round(), rect.center().y.round()),
                    egui::Align2::LEFT_CENTER,
                    cat.label(),
                    egui::FontId::proportional(12.5),
                    if selected { p.text_primary } else { p.text_secondary },
                );
                if resp.clicked() {
                    page_state.settings_category = cat;
                    page_state.settings_search.clear();
                }
                ui.add_space(2.0);
            }
        });

        ui.add_space(16.0);

        // Right grouped cards
        let active_cat = page_state.settings_category;
        ui.vertical(|ui| {
            ui.set_min_width(480.0);
            let show_cat = |cat: SettingsCategory, keywords: &str| -> bool {
                if !searching {
                    return active_cat == cat;
                }
                cat.label().to_ascii_lowercase().contains(&q)
                    || keywords.to_ascii_lowercase().contains(&q)
            };

            if show_cat(SettingsCategory::GetStarted, "startup session home new tab url") {
                show_cat_get_started(ui, config, p, page_state, actions);
            }
            if show_cat(
                SettingsCategory::Appearance,
                "layout vertical horizontal top bar theme dark light pure black accent eva amber bookmarks zoom compact",
            ) {
                show_cat_appearance(ui, config, p, actions);
            }
            if show_cat(
                SettingsCategory::Shields,
                "adblock shields tracker cosmetic allowlist filter easylist",
            ) {
                show_cat_shields(ui, config, adblock, p, page_state, actions);
            }
            if show_cat(
                SettingsCategory::Privacy,
                "privacy security clear browsing data history bookmarks cookies do not track https",
            ) {
                show_cat_privacy(ui, config, p, page_state, actions);
            }
            if show_cat(
                SettingsCategory::SearchEngine,
                "search engine duckduckgo brave startpage google custom suggestions autocomplete",
            ) {
                show_cat_search(ui, config, p, page_state, actions);
            }
            if show_cat(SettingsCategory::Downloads, "downloads folder directory path") {
                show_cat_downloads(ui, config, p, page_state, actions);
            }
            if show_cat(
                SettingsCategory::Performance,
                "performance memory saver lru discard idle timeout",
            ) {
                show_cat_performance(ui, config, p, actions);
            }
            if show_cat(
                SettingsCategory::System,
                "system hardware acceleration gpu webgpu vulkan clouds",
            ) {
                show_cat_system(ui, config, p, actions);
            }
            if show_cat(SettingsCategory::Reset, "reset defaults restore") {
                show_cat_reset(ui, p, page_state, actions);
            }
            if show_cat(SettingsCategory::About, "about version cef adblock gpu") {
                show_cat_about(ui, adblock, p, actions);
            }
        });
    });
}

fn show_cat_get_started(
    ui: &mut Ui,
    config: &UiConfig,
    p: &Palette,
    page_state: &mut InternalPageState,
    actions: &mut Vec<UiAction>,
) {
    section_card(ui, p, |ui| {
        ui.label(RichText::new("ON STARTUP").size(11.0).monospace().color(p.accent));
        ui.add_space(SPACING_ITEM);
        for behavior in [
            StartupBehavior::NewTab,
            StartupBehavior::RestoreSession,
            StartupBehavior::SpecificUrl,
        ] {
            if pill_btn(ui, p, behavior.label(), config.startup_behavior == behavior).clicked() {
                actions.push(UiAction::SetStartupBehavior(behavior));
            }
            ui.add_space(4.0);
        }
        if config.startup_behavior == StartupBehavior::SpecificUrl {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut page_state.startup_url_draft)
                        .hint_text("https://example.com")
                        .desired_width(280.0),
                );
                if pill_btn(ui, p, "Save URL", false).clicked() {
                    actions.push(UiAction::SetStartupUrl(
                        page_state.startup_url_draft.trim().to_owned(),
                    ));
                }
            });
        }
    });
}

fn show_cat_appearance(
    ui: &mut Ui,
    config: &UiConfig,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    section_card(ui, p, |ui| {
        ui.label(RichText::new("LAYOUT & THEME").size(11.0).monospace().color(p.accent));
        ui.add_space(SPACING_ITEM);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Layout:").size(12.0).color(p.text_secondary));
            for layout in [TabLayout::VerticalSidebar, TabLayout::HorizontalTopBar] {
                if pill_btn(ui, p, layout.label(), config.tab_layout == layout).clicked() {
                    actions.push(UiAction::SetTabLayout(layout));
                }
            }
        });
        ui.add_space(SPACING_ITEM);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Theme:").size(12.0).color(p.text_secondary));
            for mode in [ThemeMode::PureBlack, ThemeMode::Dark, ThemeMode::Light] {
                if pill_btn(ui, p, mode.label(), config.theme == mode).clicked() {
                    actions.push(UiAction::SetTheme(mode));
                }
            }
        });
        ui.add_space(SPACING_ITEM);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Accent:").size(12.0).color(p.text_secondary));
            if pill_btn(ui, p, "Default", config.accent == AccentPreset::Default).clicked() {
                actions.push(UiAction::SetAccent(AccentPreset::Default));
            }
            if pill_btn(ui, p, "EVA Amber", config.accent == AccentPreset::EvaAmber).clicked() {
                actions.push(UiAction::SetAccent(AccentPreset::EvaAmber));
            }
        });
        ui.add_space(SPACING_SECTION);
        ui.horizontal(|ui| {
            if pill_btn(
                ui,
                p,
                if config.show_bookmarks_bar {
                    "Bookmarks Bar: ON"
                } else {
                    "Bookmarks Bar: OFF"
                },
                config.show_bookmarks_bar,
            )
            .clicked()
            {
                actions.push(UiAction::ToggleBookmarksBar);
            }
            if pill_btn(
                ui,
                p,
                if config.compact_mode {
                    "Compact Mode: ON"
                } else {
                    "Compact Mode: OFF"
                },
                config.compact_mode,
            )
            .clicked()
            {
                actions.push(UiAction::ToggleCompactMode);
            }
        });
        ui.add_space(SPACING_ITEM);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Default Page Zoom: {}%", config.default_zoom_percent))
                    .size(12.0)
                    .color(p.text_primary),
            );
            if pill_btn(ui, p, "-", false).clicked() {
                actions.push(UiAction::SetDefaultZoom((config.default_zoom_percent - 10).max(50)));
            }
            if pill_btn(ui, p, "100%", config.default_zoom_percent == 100).clicked() {
                actions.push(UiAction::SetDefaultZoom(100));
            }
            if pill_btn(ui, p, "+", false).clicked() {
                actions.push(UiAction::SetDefaultZoom((config.default_zoom_percent + 10).min(200)));
            }
        });
    });
}

fn show_cat_shields(
    ui: &mut Ui,
    config: &UiConfig,
    adblock: &AdblockEngine,
    p: &Palette,
    page_state: &mut InternalPageState,
    actions: &mut Vec<UiAction>,
) {
    section_card(ui, p, |ui| {
        ui.label(
            RichText::new("SHIELDS (EASYLIST + EASYPRIVACY)")
                .size(11.0)
                .monospace()
                .color(p.accent),
        );
        ui.add_space(SPACING_ITEM);
        let blocking = adblock.is_enabled();
        ui.horizontal(|ui| {
            if pill_btn(
                ui,
                p,
                if blocking { "Global Blocking: ON" } else { "Global Blocking: OFF" },
                blocking,
            )
            .clicked()
            {
                actions.push(UiAction::ToggleAdblockDefault);
            }
            if pill_btn(
                ui,
                p,
                if config.cosmetic_filtering {
                    "Cosmetic CSS: ON"
                } else {
                    "Cosmetic CSS: OFF"
                },
                config.cosmetic_filtering,
            )
            .clicked()
            {
                actions.push(UiAction::ToggleCosmeticFiltering);
            }
        });
        ui.add_space(SPACING_ITEM);
        ui.horizontal(|ui| {
            if pill_btn(ui, p, "Update filter lists now", false).clicked() {
                actions.push(UiAction::UpdateFilterListsNow);
            }
            let cache_txt = match adblock.cache_info() {
                Some((bytes, hrs)) => format!("Cache: {} ({hrs}h old)", format_bytes(bytes as i64)),
                None => "Using built-in rules (fetching cache...)".to_owned(),
            };
            ui.label(RichText::new(cache_txt).size(11.5).color(p.text_secondary));
        });
        ui.add_space(SPACING_SECTION);
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut page_state.new_allowlist_host)
                    .hint_text("Allowlist host (e.g. example.com)")
                    .desired_width(220.0),
            );
            if pill_btn(ui, p, "Add", false).clicked() {
                let host = page_state.new_allowlist_host.trim().to_owned();
                if !host.is_empty() {
                    adblock.set_allowlisted(&host, true);
                    page_state.new_allowlist_host.clear();
                }
            }
        });
        let hosts = adblock.allowlisted_hosts();
        if !hosts.is_empty() {
            ui.add_space(6.0);
            for h in hosts {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&h).size(12.0).monospace().color(p.text_primary));
                    if pill_btn(ui, p, "Remove", false).clicked() {
                        adblock.set_allowlisted(&h, false);
                    }
                });
            }
        }
    });
}

fn show_cat_privacy(
    ui: &mut Ui,
    config: &UiConfig,
    p: &Palette,
    page_state: &mut InternalPageState,
    actions: &mut Vec<UiAction>,
) {
    section_card(ui, p, |ui| {
        ui.label(RichText::new("PRIVACY & SECURITY").size(11.0).monospace().color(p.accent));
        ui.add_space(SPACING_ITEM);
        ui.horizontal(|ui| {
            if pill_btn(
                ui,
                p,
                if config.do_not_track { "Do Not Track: ON" } else { "Do Not Track: OFF" },
                config.do_not_track,
            )
            .clicked()
            {
                actions.push(UiAction::ToggleDoNotTrack);
            }
            if pill_btn(
                ui,
                p,
                if config.https_first { "HTTPS-First: ON" } else { "HTTPS-First: OFF" },
                config.https_first,
            )
            .clicked()
            {
                actions.push(UiAction::ToggleHttpsFirst);
            }
        });
        ui.add_space(SPACING_SECTION);
        ui.label(RichText::new("CLEAR BROWSING DATA").size(11.0).monospace().color(p.text_secondary));
        ui.checkbox(&mut page_state.clear_history, "Session history");
        ui.checkbox(&mut page_state.clear_downloads, "Downloads list");
        ui.checkbox(&mut page_state.clear_favicons, "Cached favicons");
        ui.checkbox(&mut page_state.clear_bookmarks, "Bookmarks");
        ui.checkbox(&mut page_state.clear_cef_cache, "CEF cookies & HTTP cache");
        ui.add_space(6.0);
        if pill_btn(ui, p, "Clear selected data", false).clicked() {
            actions.push(UiAction::ClearBrowsingDataSelective {
                history: page_state.clear_history,
                bookmarks: page_state.clear_bookmarks,
                downloads: page_state.clear_downloads,
                favicons: page_state.clear_favicons,
                cef_cache: page_state.clear_cef_cache,
            });
        }
    });
}

fn show_cat_search(
    ui: &mut Ui,
    config: &UiConfig,
    p: &Palette,
    page_state: &mut InternalPageState,
    actions: &mut Vec<UiAction>,
) {
    section_card(ui, p, |ui| {
        ui.label(RichText::new("SEARCH ENGINE").size(11.0).monospace().color(p.accent));
        ui.add_space(SPACING_ITEM);
        ui.horizontal_wrapped(|ui| {
            for eng in [
                SearchEngine::DuckDuckGo,
                SearchEngine::BraveSearch,
                SearchEngine::Startpage,
                SearchEngine::Google,
                SearchEngine::Custom,
            ] {
                if pill_btn(ui, p, eng.label(), config.search_engine == eng).clicked() {
                    actions.push(UiAction::SetSearchEngine(eng));
                }
            }
        });
        if config.search_engine == SearchEngine::Custom {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut page_state.custom_search_draft)
                        .hint_text("https://example.com/search?q={q}")
                        .desired_width(300.0),
                );
                if pill_btn(ui, p, "Save template", false).clicked() {
                    actions.push(UiAction::SetCustomSearchUrl(
                        page_state.custom_search_draft.trim().to_owned(),
                    ));
                }
            });
        }
        ui.add_space(SPACING_ITEM);
        if pill_btn(
            ui,
            p,
            if config.search_suggestions {
                "Omnibox Search Suggestions: ON"
            } else {
                "Omnibox Search Suggestions: OFF"
            },
            config.search_suggestions,
        )
        .clicked()
        {
            actions.push(UiAction::ToggleSearchSuggestions);
        }
    });
}

fn show_cat_downloads(
    ui: &mut Ui,
    config: &UiConfig,
    p: &Palette,
    page_state: &mut InternalPageState,
    actions: &mut Vec<UiAction>,
) {
    section_card(ui, p, |ui| {
        ui.label(RichText::new("DOWNLOADS").size(11.0).monospace().color(p.accent));
        ui.add_space(SPACING_ITEM);
        let default_dir = downloads_dir().display().to_string();
        ui.label(
            RichText::new(format!("Default: {default_dir}"))
                .size(11.5)
                .color(p.text_secondary),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut page_state.download_dir_draft)
                    .hint_text("Custom download directory (blank = default)")
                    .desired_width(280.0),
            );
            if pill_btn(ui, p, "Save", false).clicked() {
                actions.push(UiAction::SetDownloadDir(
                    page_state.download_dir_draft.trim().to_owned(),
                ));
            }
            if pill_btn(ui, p, "Open folder", false).clicked() {
                let dir = if config.custom_download_dir.trim().is_empty() {
                    downloads_dir()
                } else {
                    std::path::PathBuf::from(config.custom_download_dir.trim())
                };
                actions.push(UiAction::OpenDownloadFolder(dir.join("file")));
            }
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new("Filename collisions are automatically renamed (e.g. file (1).zip).")
                .size(11.5)
                .color(p.text_discarded),
        );
    });
}

fn show_cat_performance(
    ui: &mut Ui,
    config: &UiConfig,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    section_card(ui, p, |ui| {
        ui.label(RichText::new("MEMORY SAVER & LRU").size(11.0).monospace().color(p.accent));
        ui.add_space(SPACING_ITEM);
        if pill_btn(
            ui,
            p,
            if config.memory_saver_enabled {
                "Memory Saver (LRU Discarding): ON"
            } else {
                "Memory Saver (LRU Discarding): OFF"
            },
            config.memory_saver_enabled,
        )
        .clicked()
        {
            actions.push(UiAction::ToggleMemorySaver);
        }
        ui.add_space(SPACING_ITEM);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Max Live Tabs: {}", config.lru_max_live_tabs))
                    .size(12.0)
                    .color(p.text_primary),
            );
            if pill_btn(ui, p, "-", false).clicked() {
                actions.push(UiAction::SetLruLimit(config.lru_max_live_tabs.saturating_sub(1).max(2)));
            }
            if pill_btn(ui, p, "+", false).clicked() {
                actions.push(UiAction::SetLruLimit((config.lru_max_live_tabs + 1).min(32)));
            }
            if pill_btn(ui, p, "Discard idle tabs now", false).clicked() {
                actions.push(UiAction::DiscardIdleNow);
            }
        });
        ui.add_space(SPACING_ITEM);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Idle timeout:").size(12.0).color(p.text_secondary));
            for mins in [5, 15, 30, 60] {
                if pill_btn(ui, p, &format!("{mins}m"), config.auto_discard_minutes == mins).clicked() {
                    actions.push(UiAction::SetAutoDiscardMinutes(mins));
                }
            }
        });
        ui.add_space(SPACING_ITEM);
        if pill_btn(ui, p, "Open Tab Discards (browser://discards)", false).clicked() {
            actions.push(UiAction::OpenInternal {
                url: "browser://discards",
                title: "Tab Discards",
            });
        }
    });
}

fn show_cat_system(
    ui: &mut Ui,
    config: &UiConfig,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    section_card(ui, p, |ui| {
        ui.label(RichText::new("SYSTEM & WEBGPU").size(11.0).monospace().color(p.accent));
        ui.add_space(SPACING_ITEM);
        if pill_btn(
            ui,
            p,
            if config.hardware_accel {
                "Hardware Acceleration (GPU): ON"
            } else {
                "Hardware Acceleration (GPU): OFF"
            },
            config.hardware_accel,
        )
        .clicked()
        {
            actions.push(UiAction::ToggleHardwareAccel);
        }
        ui.add_space(SPACING_ITEM);
        if pill_btn(
            ui,
            p,
            if config.experimental_webgpu {
                "Experimental WebGPU (--enable-unsafe-webgpu): ON"
            } else {
                "Experimental WebGPU (--enable-unsafe-webgpu): OFF"
            },
            config.experimental_webgpu,
        )
        .clicked()
        {
            actions.push(UiAction::ToggleExperimentalWebgpu);
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new("Restart required after changing GPU / WebGPU flags. Required for WebGPU/WASM apps like clouds.")
                .size(11.5)
                .color(p.text_secondary),
        );
        ui.add_space(SPACING_ITEM);
        ui.label(
            RichText::new("Background processes stop immediately when the window closes.")
                .size(11.5)
                .color(p.text_discarded),
        );
    });
}

fn show_cat_reset(
    ui: &mut Ui,
    p: &Palette,
    page_state: &mut InternalPageState,
    actions: &mut Vec<UiAction>,
) {
    section_card(ui, p, |ui| {
        ui.label(RichText::new("RESET SETTINGS").size(11.0).monospace().color(p.accent));
        ui.add_space(SPACING_ITEM);
        ui.label(
            RichText::new("Restore all appearance, search, shields, and system flags to defaults.")
                .size(12.0)
                .color(p.text_secondary),
        );
        ui.add_space(SPACING_ITEM);
        if !page_state.reset_confirm {
            if pill_btn(ui, p, "Reset settings to defaults", false).clicked() {
                page_state.reset_confirm = true;
            }
        } else {
            ui.horizontal(|ui| {
                if pill_btn(ui, p, "Confirm Reset", true).clicked() {
                    actions.push(UiAction::ResetAllSettings);
                    page_state.reset_confirm = false;
                }
                if pill_btn(ui, p, "Cancel", false).clicked() {
                    page_state.reset_confirm = false;
                }
            });
        }
    });
}

fn show_cat_about(
    ui: &mut Ui,
    adblock: &AdblockEngine,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    section_card(ui, p, |ui| {
        ui.label(RichText::new("ABOUT BROWSER").size(11.0).monospace().color(p.accent));
        ui.add_space(SPACING_ITEM);
        ui.label(RichText::new("Browser v0.1.0 (GPL-3.0-or-later)").size(13.0).strong().color(p.text_primary));
        ui.label(RichText::new("Engine: CEF 158.0.7 (Alloy style OSR)").size(12.0).color(p.text_secondary));
        let filter_status = if adblock.is_enabled() {
            "adblock-engine active (EasyList + EasyPrivacy)"
        } else {
            "adblock-engine paused"
        };
        ui.label(RichText::new(filter_status).size(12.0).color(p.text_secondary));
        ui.add_space(SPACING_ITEM);
        if pill_btn(ui, p, "Open GPU Diagnostics (browser://gpu)", false).clicked() {
            actions.push(UiAction::OpenInternal {
                url: "browser://gpu",
                title: "GPU & System",
            });
        }
    });
}

fn show_gpu(ui: &mut Ui, config: &UiConfig, p: &Palette) {
    page_header(ui, p, "DIAGNOSTICS // GPU", "GPU & WebGPU Status");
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
    page_header(ui, p, "INDEX // INTERNAL", "Browser Internal URLs");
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
