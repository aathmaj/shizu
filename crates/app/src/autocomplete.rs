//! Asynchronous omnibox autocomplete combining local matches and live search suggestions.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use core::{BrowserState, TabId};
use egui::{pos2, Area, Color32, Context, CornerRadius, FontId, Frame, Id, Margin, Order, Rect, Stroke, Vec2};

use crate::config::SearchEngine;
use crate::storage::{Bookmark, HistoryEntry};
use crate::theme::{lerp_color, Palette, CHROME_RADIUS};
use crate::ui::icons::{self, IconKind};
use crate::ui::UiAction;

const INTERNAL_PAGES: &[(&str, &str)] = &[
    ("Settings", "browser://settings"),
    ("Bookmarks", "browser://bookmarks"),
    ("History", "browser://history"),
    ("Downloads", "browser://downloads"),
    ("Tab Discards", "browser://discards"),
    ("GPU & System", "browser://gpu"),
    ("About Internal URLs", "browser://about"),
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SuggestionKind {
    OpenTab(TabId),
    Bookmark,
    History,
    Internal,
    Search,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OmniboxSuggestion {
    pub kind: SuggestionKind,
    pub title: String,
    pub url: String,
    pub display_url: String,
}

/// Parses OpenSearch/DuckDuckGo/Brave JSON suggestion format: `["query", ["s1", "s2", ...]]`.
#[must_use]
pub fn parse_opensearch_suggestions(raw: &str) -> Vec<String> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let Some(arr) = val.as_array() else {
        return Vec::new();
    };
    let Some(items) = arr.get(1).and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|v| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned))
        .take(5)
        .collect()
}

/// Builds instant local suggestions from open tabs, bookmarks, history, and `browser://` pages.
#[must_use]
pub fn build_local_suggestions(
    query: &str,
    state: &BrowserState,
    bookmarks: &[Bookmark],
    history: &[HistoryEntry],
) -> Vec<OmniboxSuggestion> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut seen_urls = HashSet::new();

    for &(title, url) in INTERNAL_PAGES {
        if title.to_ascii_lowercase().contains(&q) || url.to_ascii_lowercase().contains(&q) {
            if seen_urls.insert(url.to_owned()) {
                out.push(OmniboxSuggestion {
                    kind: SuggestionKind::Internal,
                    title: title.to_owned(),
                    url: url.to_owned(),
                    display_url: url.to_owned(),
                });
            }
        }
    }

    for bm in bookmarks {
        if bm.title.to_ascii_lowercase().contains(&q) || bm.url.to_ascii_lowercase().contains(&q) {
            if seen_urls.insert(bm.url.clone()) {
                out.push(OmniboxSuggestion {
                    kind: SuggestionKind::Bookmark,
                    title: bm.title.clone(),
                    url: bm.url.clone(),
                    display_url: bm.url.clone(),
                });
            }
        }
        if out.len() >= 5 {
            return out;
        }
    }

    for tab in state.tabs() {
        if tab.url.is_empty() {
            continue;
        }
        if tab.title.to_ascii_lowercase().contains(&q) || tab.url.to_ascii_lowercase().contains(&q) {
            if seen_urls.insert(tab.url.clone()) {
                out.push(OmniboxSuggestion {
                    kind: SuggestionKind::OpenTab(tab.id),
                    title: tab.title.clone(),
                    url: tab.url.clone(),
                    display_url: format!("Switch to tab · {}", tab.url),
                });
            }
        }
        if out.len() >= 5 {
            return out;
        }
    }

    for h in history {
        if h.title.to_ascii_lowercase().contains(&q) || h.url.to_ascii_lowercase().contains(&q) {
            if seen_urls.insert(h.url.clone()) {
                out.push(OmniboxSuggestion {
                    kind: SuggestionKind::History,
                    title: h.title.clone(),
                    url: h.url.clone(),
                    display_url: h.url.clone(),
                });
            }
        }
        if out.len() >= 6 {
            break;
        }
    }

    out
}

/// Percent-encodes a query string for HTTP GET requests.
#[must_use]
pub fn encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Mutable omnibox state owned by `BrowserApp`.
#[derive(Default)]
pub struct OmniboxState {
    pub open: bool,
    pub selected_idx: Option<usize>,
    pub last_query: String,
    pub remote_suggestions: Vec<String>,
    pending_remote: Arc<Mutex<Option<(String, Vec<String>)>>>,
    in_flight_query: Option<String>,
}

impl OmniboxState {
    pub fn reset(&mut self) {
        self.open = false;
        self.selected_idx = None;
    }

    /// Drains completed background suggestions and triggers a new fetch if `query` changed.
    pub fn update(
        &mut self,
        ctx: &Context,
        query: &str,
        enabled: bool,
        engine: SearchEngine,
        custom_template: &str,
    ) {
        let ready = {
            let mut guard = self.pending_remote.lock().unwrap_or_else(|e| e.into_inner());
            guard.take()
        };
        if let Some((q, items)) = ready {
            if self.in_flight_query.as_deref() == Some(q.as_str()) {
                self.in_flight_query = None;
            }
            if q == query.trim() {
                self.remote_suggestions = items;
            }
        }

        let trimmed = query.trim();
        if trimmed != self.last_query {
            self.last_query = trimmed.to_owned();
            self.selected_idx = None;
            if trimmed.is_empty() {
                self.remote_suggestions.clear();
                return;
            }
        }

        if !enabled
            || trimmed.len() < 2
            || trimmed.contains("://")
            || self.in_flight_query.as_deref() == Some(trimmed)
        {
            return;
        }

        let encoded = encode_query(trimmed);
        let suggest_url = match engine {
            SearchEngine::BraveSearch => {
                format!("https://search.brave.com/api/suggest?q={encoded}")
            }
            _ => format!("https://duckduckgo.com/ac/?q={encoded}&type=list"),
        };
        let _ = custom_template;

        self.in_flight_query = Some(trimmed.to_owned());
        let q_owned = trimmed.to_owned();
        let pending = Arc::clone(&self.pending_remote);
        let ctx_clone = ctx.clone();

        std::thread::spawn(move || {
            let agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(2)))
                .build()
                .new_agent();
            let items = agent
                .get(&suggest_url)
                .call()
                .ok()
                .and_then(|r| r.into_body().read_to_string().ok())
                .map(|body| parse_opensearch_suggestions(&body))
                .unwrap_or_default();
            if let Ok(mut guard) = pending.lock() {
                *guard = Some((q_owned, items));
            }
            ctx_clone.request_repaint();
        });
    }

    /// Combines local matches with live search suggestions.
    #[must_use]
    pub fn combined_suggestions(
        &self,
        query: &str,
        state: &BrowserState,
        bookmarks: &[Bookmark],
        history: &[HistoryEntry],
        engine: SearchEngine,
        custom_template: &str,
    ) -> Vec<OmniboxSuggestion> {
        let mut list = build_local_suggestions(query, state, bookmarks, history);
        let q = query.trim();
        if !q.is_empty() && !q.contains("://") {
            for s in &self.remote_suggestions {
                if list.len() >= 8 {
                    break;
                }
                let encoded = encode_query(s);
                let url = engine.search_url_with_template(&encoded, custom_template);
                if !list.iter().any(|existing| existing.title.eq_ignore_ascii_case(s)) {
                    list.push(OmniboxSuggestion {
                        kind: SuggestionKind::Search,
                        title: s.clone(),
                        url,
                        display_url: format!("Search {}", engine.label()),
                    });
                }
            }
        }
        list
    }
}

/// Renders the omnibox suggestion dropdown directly beneath `anchor_rect`.
pub fn show_omnibox_dropdown(
    ctx: &Context,
    anchor_rect: Rect,
    p: &Palette,
    suggestions: &[OmniboxSuggestion],
    selected_idx: Option<usize>,
    url_draft: &mut String,
    omnibox: &mut OmniboxState,
    actions: &mut Vec<UiAction>,
) {
    if suggestions.is_empty() {
        return;
    }

    let width = anchor_rect.width().max(300.0).min(540.0);
    let pos = pos2(anchor_rect.left(), anchor_rect.bottom() + 4.0);

    Area::new(Id::unique("omnibox_dropdown"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.surface_elevated)
                .stroke(Stroke::new(1.0, p.border_contrast))
                .corner_radius(CornerRadius::same(CHROME_RADIUS))
                .inner_margin(Margin::same(4))
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);

                    for (idx, item) in suggestions.iter().enumerate() {
                        let is_selected = selected_idx == Some(idx);
                        let (row_rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 28.0),
                            egui::Sense::click(),
                        );
                        let hover_t = ui.ctx().animate_bool_with_time(
                            Id::unique(("omni_row", idx)),
                            resp.hovered() || is_selected,
                            0.08,
                        );
                        if hover_t > 0.01 {
                            let bg = if is_selected {
                                p.surface_active
                            } else {
                                lerp_color(Color32::TRANSPARENT, p.surface_hover, hover_t)
                            };
                            ui.painter().rect_filled(
                                row_rect,
                                CornerRadius::same(CHROME_RADIUS),
                                bg,
                            );
                        }

                        let icon = match item.kind {
                            SuggestionKind::OpenTab(_) => IconKind::Globe,
                            SuggestionKind::Bookmark => IconKind::StarFilled,
                            SuggestionKind::History => IconKind::Clock,
                            SuggestionKind::Internal => IconKind::Sliders,
                            SuggestionKind::Search => IconKind::Search,
                        };
                        let icon_tint = if is_selected { p.accent } else { p.text_secondary };
                        icons::paint(
                            ui,
                            pos2((row_rect.left() + 14.0).round(), row_rect.center().y.round()),
                            icon,
                            icon_tint,
                        );

                        let title_left = row_rect.left() + 28.0;
                        let title_clip = Rect::from_min_size(
                            pos2(title_left, row_rect.top()),
                            Vec2::new((row_rect.width() - 36.0).max(40.0), row_rect.height()),
                        );
                        let title_galley = ui.painter().layout_no_wrap(
                            format!("{}  ·  {}", item.title, item.display_url),
                            FontId::proportional(12.0),
                            if is_selected { p.text_primary } else { p.text_secondary },
                        );
                        let title_pos = pos2(
                            title_left.round(),
                            (row_rect.center().y - title_galley.size().y * 0.5).round(),
                        );
                        ui.painter()
                            .with_clip_rect(title_clip)
                            .galley(title_pos, title_galley, p.text_primary);

                        if resp.clicked() {
                            match item.kind {
                                SuggestionKind::OpenTab(tab_id) => {
                                    actions.push(UiAction::ActivateTab(tab_id));
                                }
                                _ => {
                                    *url_draft = item.url.clone();
                                    actions.push(UiAction::NavigateUrl(item.url.clone()));
                                }
                            }
                            omnibox.reset();
                        }
                    }
                });
        });
}
