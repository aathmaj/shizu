//! Sharp-cornered main webview placeholder (`0px` corner radius, `0px` outer padding).

use core::{BrowserState, TabLifecycle};
use egui::{Button, CentralPanel, CornerRadius, Frame, Margin, RichText, Stroke, Ui, Vec2};

use crate::config::UiConfig;
use crate::theme::{Palette, CHROME_RADIUS, VIEWPORT_RADIUS};
use crate::ui::UiAction;

/// Renders the sharp-cornered main viewport area.
pub fn show_viewport(
    ui: &mut Ui,
    state: &BrowserState,
    config: &UiConfig,
    actions: &mut Vec<UiAction>,
) {
    let p = Palette::for_mode(config.theme);

    let frame = Frame::new()
        .fill(p.viewport_bg)
        .inner_margin(Margin::ZERO)
        .outer_margin(Margin::ZERO)
        .corner_radius(CornerRadius::same(VIEWPORT_RADIUS as u8));

    CentralPanel::default().frame(frame).show(ui, |ui| {
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.35);

                let Some(tab_id) = state.active_tab_id() else {
                    ui.label(
                        RichText::new("No active tab — press Ctrl+T to open one")
                            .size(15.0)
                            .color(p.text_secondary),
                    );
                    return;
                };

                let Some(tab) = state.tab(tab_id) else {
                    return;
                };

                if tab.url.is_empty() {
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
                    TabLifecycle::Live => ("LIVE RENDERER", p.accent),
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
                    .corner_radius(CornerRadius::same(CHROME_RADIUS as u8))
                    .min_size(Vec2::new(150.0, 32.0));

                    if ui.add(wake_btn).clicked() {
                        actions.push(UiAction::ActivateTab(tab_id));
                    }
                }
            });
        });
    });
}
