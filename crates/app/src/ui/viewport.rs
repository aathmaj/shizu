//! Sharp-cornered main webview viewport (`0px` corner radius, `0px` outer padding)
//! plus native `browser://*` / `chrome://*` internal pages.

use adblock_engine::AdblockEngine;
use core::{BrowserState, TabLifecycle};
use egui::{
    pos2, Button, CentralPanel, Color32, CornerRadius, CursorIcon, Frame, Margin, Rect, RichText,
    Sense, Stroke, TextureId, Ui, Vec2,
};

use crate::config::UiConfig;
use crate::retro_audio::RetroAudio;
use crate::storage::{Bookmark, DownloadEntry, HistoryEntry};
use crate::theme::{Palette, CHROME_RADIUS, VIEWPORT_RADIUS};
use crate::ui::internal_pages::{parse_internal_url, show_internal_page, InternalPageState};
use crate::ui::invaders::InvadersGame;
use crate::ui::UiAction;

/// Renders the main viewport area (native internal page, opaque CEF webview, or New Tab standby)
/// and returns its `Rect` in logical points.
#[allow(clippy::too_many_arguments)]
pub fn show_viewport(
    ui: &mut Ui,
    state: &BrowserState,
    config: &UiConfig,
    adblock: &AdblockEngine,
    cef_texture: Option<TextureId>,
    webview_cursor: CursorIcon,
    bookmarks: &[Bookmark],
    history: &[HistoryEntry],
    downloads: &[DownloadEntry],
    page_state: &mut InternalPageState,
    invaders: &mut InvadersGame,
    audio: &mut RetroAudio,
    actions: &mut Vec<UiAction>,
) -> Rect {
    let p = Palette::for_mode(config.theme, config.accent);

    let active_tab = state.active_tab_id().and_then(|id| state.tab(id));
    let internal_page = active_tab.and_then(|t| parse_internal_url(&t.url));
    let has_opaque_page = internal_page.is_none()
        && cef_texture.is_some()
        && active_tab.is_some_and(|t| !t.url.is_empty() && !t.is_discarded());

    let frame = Frame::new()
        .fill(if has_opaque_page {
            Color32::BLACK
        } else {
            p.viewport_bg
        })
        .inner_margin(Margin::ZERO)
        .outer_margin(Margin::ZERO)
        .corner_radius(CornerRadius::same(VIEWPORT_RADIUS));

    let resp = CentralPanel::default().frame(frame).show(ui, |ui| {
        if let Some(page) = internal_page {
            show_internal_page(
                ui,
                page,
                state,
                config,
                adblock,
                &p,
                bookmarks,
                history,
                downloads,
                page_state,
                invaders,
                audio,
                actions,
            );
            return;
        }

        let avail_rect = ui.available_rect_before_wrap();

        if let (Some(tex_id), Some(tab)) = (cef_texture, active_tab) {
            if !tab.url.is_empty() && !tab.is_discarded() {
                let (rect, resp) =
                    ui.allocate_exact_size(avail_rect.size(), Sense::click_and_drag());
                ui.painter().image(
                    tex_id,
                    rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(webview_cursor);
                }
                return;
            }
        }

        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.35);

                let Some(tab) = active_tab else {
                    ui.label(
                        RichText::new("No active tab — press Ctrl+T to open one")
                            .size(15.0)
                            .color(p.text_secondary),
                    );
                    return;
                };

                if tab.url.is_empty() {
                    ui.label(
                        RichText::new("STANDBY")
                            .size(10.5)
                            .monospace()
                            .color(p.accent),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("New Tab")
                            .size(22.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Press Ctrl+L to search or enter a URL")
                            .size(13.0)
                            .color(p.text_secondary),
                    );
                    return;
                }

                let (status_text, status_color) = match tab.lifecycle {
                    TabLifecycle::Live => ("LIVE", p.accent),
                    TabLifecycle::Discarded => ("DISCARDED (0 MB)", p.text_discarded),
                };

                ui.label(RichText::new(status_text).size(11.0).color(status_color));
                ui.add_space(8.0);
                ui.label(
                    RichText::new(&tab.title)
                        .size(20.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(&tab.url)
                        .size(13.0)
                        .monospace()
                        .color(p.text_secondary),
                );
                ui.add_space(12.0);
                ui.label(
                    RichText::new(format!(
                        "Workspace: {}  |  Adblock: {}",
                        state.active_workspace().name,
                        if config.adblock_enabled { "Active" } else { "Paused" }
                    ))
                    .size(12.0)
                    .color(p.text_secondary),
                );

                if tab.is_discarded() {
                    ui.add_space(16.0);
                    let wake_btn = Button::new(
                        RichText::new("Wake / Reload Tab")
                            .size(13.0)
                            .color(p.text_primary),
                    )
                    .fill(p.surface_active)
                    .stroke(Stroke::new(1.0, p.border_contrast))
                    .corner_radius(CornerRadius::same(CHROME_RADIUS))
                    .min_size(Vec2::new(150.0, 32.0));

                    if ui.add(wake_btn).clicked() {
                        actions.push(UiAction::ActivateTab(tab.id));
                    }
                }
            });
        });
    });

    resp.response.rect
}
