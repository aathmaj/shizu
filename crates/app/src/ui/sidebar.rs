//! Zen-inspired slim vertical-tab left sidebar (`egui` 0.38.1).

use core::{BrowserState, TabLifecycle, WorkspaceId};
use egui::text::{CCursor, CCursorRange};
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Rect, ScrollArea,
    Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::config::UiConfig;
use crate::theme::{
    lerp_color, Palette, CHROME_RADIUS, ESSENTIAL_HEIGHT, NAV_ROW_HEIGHT,
    SIDEBAR_COLLAPSED_WIDTH, SIDEBAR_EXPANDED_WIDTH, SIDEBAR_PADDING, SPACING_LG, SPACING_MD,
    SPACING_SM, TAB_ROW_HEIGHT, URL_PILL_HEIGHT, UTILITY_ROW_HEIGHT,
};
use crate::ui::icons;
use crate::ui::UiAction;

/// Renders the left vertical sidebar and collects any user-triggered `UiAction`.
pub fn show_sidebar(
    ui: &mut Ui,
    state: &BrowserState,
    config: &UiConfig,
    url_draft: &mut String,
    focus_url: &mut bool,
    actions: &mut Vec<UiAction>,
) {
    let p = Palette::for_mode(config.theme);
    let target_width = if config.sidebar_collapsed {
        SIDEBAR_COLLAPSED_WIDTH
    } else {
        SIDEBAR_EXPANDED_WIDTH
    };
    let width = ui.ctx().animate_value_with_time(
        Id::unique("sidebar_width_anim"),
        target_width,
        0.16,
    );
    let is_collapsed_visual = width < (SIDEBAR_COLLAPSED_WIDTH + SIDEBAR_EXPANDED_WIDTH) * 0.5;

    let frame = Frame::new()
        .fill(p.sidebar_bg)
        .inner_margin(Margin::same(SIDEBAR_PADDING as i8))
        .outer_margin(Margin::ZERO)
        .corner_radius(CornerRadius::ZERO);

    egui::Panel::left(Id::unique("zen_sidebar"))
        .resizable(false)
        .default_size(width)
        .min_size(width)
        .max_size(width)
        .show_separator_line(false)
        .frame(frame)
        .show(ui, |ui| {
            let rect = ui.max_rect();
            ui.painter().line_segment(
                [rect.right_top(), rect.right_bottom()],
                Stroke::new(1.0, p.border),
            );

            if is_collapsed_visual {
                show_collapsed_sidebar(ui, state, config, &p, actions);
            } else {
                show_expanded_sidebar(ui, state, config, &p, url_draft, focus_url, actions);
            }
        });
}

fn show_expanded_sidebar(
    ui: &mut Ui,
    state: &BrowserState,
    config: &UiConfig,
    p: &Palette,
    url_draft: &mut String,
    focus_url: &mut bool,
    actions: &mut Vec<UiAction>,
) {
    // 1. Top navigation row
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), NAV_ROW_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = SPACING_SM;
            if nav_icon_button(ui, p, "back", "Back", icons::paint_arrow_left).clicked() {
                actions.push(UiAction::Back);
            }
            if nav_icon_button(ui, p, "fwd", "Forward", icons::paint_arrow_right).clicked() {
                actions.push(UiAction::Forward);
            }
            if nav_icon_button(ui, p, "reload", "Reload", icons::paint_reload).clicked() {
                actions.push(UiAction::Reload);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if nav_icon_button(
                    ui,
                    p,
                    "collapse",
                    "Collapse sidebar",
                    icons::paint_sidebar_toggle,
                )
                .clicked()
                {
                    actions.push(UiAction::ToggleSidebar);
                }
            });
        },
    );

    ui.add_space(SPACING_MD);

    // 2. Compact URL pill
    show_url_pill(ui, p, url_draft, focus_url, actions);

    ui.add_space(SPACING_MD);

    // 3. 3-across Essentials grid
    show_essentials_grid(ui, state, p, actions);

    ui.add_space(SPACING_LG);

    // 4. Clean evenly-spaced workspace switcher + "+ New Tab"
    show_workspace_switcher(ui, state, p, actions);
    ui.add_space(SPACING_MD);
    if new_tab_button(ui, p).clicked() {
        actions.push(UiAction::NewTab);
    }

    ui.add_space(SPACING_MD);

    // 5. Scrollable vertical tab rows
    let scroll_height = (ui.available_height() - UTILITY_ROW_HEIGHT - SPACING_MD).max(40.0);
    ui.allocate_ui(Vec2::new(ui.available_width(), scroll_height), |ui| {
        ScrollArea::vertical()
            .id_salt(Id::unique("tab_list_scroll"))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let ws = state.active_workspace();
                let active_tab = ws.active_tab;
                for &tab_id in &ws.tab_ids {
                    if let Some(tab) = state.tab(tab_id) {
                        show_tab_row(ui, p, tab, active_tab == Some(tab_id), actions);
                        ui.add_space(SPACING_SM);
                    }
                }
            });
    });

    ui.add_space(SPACING_MD);

    // 6. Bottom utility strip
    show_utility_strip(ui, config, p, actions);
}

fn show_collapsed_sidebar(
    ui: &mut Ui,
    state: &BrowserState,
    config: &UiConfig,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    ui.vertical_centered(|ui| {
        if nav_icon_button(
            ui,
            p,
            "expand",
            "Expand sidebar",
            icons::paint_sidebar_toggle,
        )
        .clicked()
        {
            actions.push(UiAction::ToggleSidebar);
        }
        ui.add_space(SPACING_SM);
        if nav_icon_button(ui, p, "new_tab_c", "New Tab (Ctrl+T)", icons::paint_plus).clicked() {
            actions.push(UiAction::NewTab);
        }
        ui.add_space(SPACING_MD);

        for slot in state.essentials() {
            let initial = slot.title.chars().next().unwrap_or('?').to_string();
            let is_active = slot.tab_id.is_some() && slot.tab_id == state.active_tab_id();
            let is_discarded = slot
                .tab_id
                .and_then(|id| state.tab(id))
                .is_some_and(core::TabState::is_discarded);

            let btn = compact_tile_button(
                ui,
                p,
                ("ess_c", slot.index),
                &initial,
                is_active,
                is_discarded,
            );
            if btn.on_hover_text(&slot.title).clicked() {
                actions.push(UiAction::ActivateEssential(slot.index));
            }
            ui.add_space(SPACING_SM);
        }

        ui.add_space(SPACING_SM);
        draw_hairline(ui, p);
        ui.add_space(SPACING_SM);

        let ws = state.active_workspace();
        let scroll_height = (ui.available_height() - UTILITY_ROW_HEIGHT - SPACING_MD).max(40.0);
        ui.allocate_ui(Vec2::new(ui.available_width(), scroll_height), |ui| {
            ScrollArea::vertical()
                .id_salt(Id::unique("collapsed_tabs_scroll"))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for &tab_id in &ws.tab_ids {
                        if let Some(tab) = state.tab(tab_id) {
                            let initial = tab.title.chars().next().unwrap_or('T').to_string();
                            let is_active = ws.active_tab == Some(tab_id);
                            let btn = compact_tile_button(
                                ui,
                                p,
                                ("tab_c", tab_id.0),
                                &initial,
                                is_active,
                                tab.is_discarded(),
                            );
                            if btn.on_hover_text(&tab.title).clicked() {
                                actions.push(UiAction::ActivateTab(tab_id));
                            }
                            ui.add_space(SPACING_SM);
                        }
                    }
                });
        });

        ui.add_space(SPACING_MD);
        if nav_icon_button(ui, p, "theme_c", "Switch theme", |painter, c, sz, col| {
            icons::paint_theme(painter, c, sz, col, config.theme);
        })
        .clicked()
        {
            actions.push(UiAction::CycleTheme);
        }
    });
}

fn show_url_pill(
    ui: &mut Ui,
    p: &Palette,
    url_draft: &mut String,
    focus_url: &mut bool,
    actions: &mut Vec<UiAction>,
) {
    let url_id = Id::unique("compact_url_pill");
    let was_focused = ui.ctx().memory(|m| m.has_focus(url_id));
    let mut select_all_on_focus = false;

    if *focus_url {
        ui.ctx().memory_mut(|m| m.request_focus(url_id));
        *focus_url = false;
        select_all_on_focus = true;
    }

    let has_focus = ui.ctx().memory(|m| m.has_focus(url_id));
    let focus_t = ui
        .ctx()
        .animate_bool_with_time(Id::unique("url_focus_anim"), has_focus, 0.10);
    let border_color = lerp_color(p.border, p.accent, focus_t);

    let (pill_rect, pill_resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), URL_PILL_HEIGHT),
        Sense::click(),
    );

    ui.painter().rect(
        pill_rect,
        CornerRadius::same(CHROME_RADIUS as u8),
        p.surface_elevated,
        Stroke::new(1.0, border_color),
        egui::StrokeKind::Inside,
    );

    // Leading security/globe icon (14px, 8px left padding)
    let icon_center = egui::pos2(pill_rect.left() + 15.0, pill_rect.center().y);
    if url_draft.starts_with("https://") {
        icons::paint_lock(ui.painter(), icon_center, 14.0, p.text_secondary);
    } else {
        icons::paint_globe(ui.painter(), icon_center, 14.0, p.text_secondary);
    }

    let text_rect = Rect::from_min_max(
        egui::pos2(pill_rect.left() + 28.0, pill_rect.top() + 6.0),
        egui::pos2(pill_rect.right() - 8.0, pill_rect.bottom() - 6.0),
    );

    if has_focus {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(text_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let output = TextEdit::singleline(url_draft)
            .id(url_id)
            .frame(Frame::NONE)
            .align(Align2::LEFT_CENTER)
            .hint_text("Search or enter URL...")
            .text_color(p.text_primary)
            .desired_width(text_rect.width())
            .show(&mut child);

        if (!was_focused && output.response.has_focus()) || select_all_on_focus {
            let mut state = output.state;
            let len = url_draft.chars().count();
            state
                .cursor
                .set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(len))));
            state.store(ui.ctx(), url_id);
        }

        if output.response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            actions.push(UiAction::NavigateUrl(url_draft.trim().to_owned()));
        }
    } else {
        // Unfocused: hide text caret completely, show stripped URL or placeholder left-aligned.
        let (display, text_color) = if url_draft.is_empty() {
            ("Search or enter URL...".to_owned(), p.text_discarded)
        } else {
            (format_display_url(url_draft), p.text_secondary)
        };

        let galley = ui
            .painter()
            .layout_no_wrap(display, FontId::proportional(13.0), text_color);
        let text_pos = egui::pos2(
            text_rect.left(),
            text_rect.center().y - galley.size().y * 0.5,
        );
        ui.painter()
            .with_clip_rect(text_rect)
            .galley(text_pos, galley, text_color);

        if pill_resp.clicked() {
            *focus_url = true;
            ui.ctx().memory_mut(|m| m.request_focus(url_id));
        }
        if !url_draft.is_empty() {
            pill_resp.on_hover_text(url_draft.as_str());
        }
    }
}

fn format_display_url(raw: &str) -> String {
    let stripped = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))
        .unwrap_or(raw);

    if let Some(domain) = stripped.strip_suffix('/') {
        if !domain.contains('/') {
            return domain.to_owned();
        }
    }
    stripped.to_owned()
}

fn show_essentials_grid(
    ui: &mut Ui,
    state: &BrowserState,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let slots = state.essentials();
    if slots.is_empty() {
        return;
    }

    let avail = ui.available_width();
    let gap = SPACING_SM;
    let tile_w = ((avail - gap * 2.0) / 3.0).floor().max(24.0);

    for row in slots.chunks(3) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for slot in row {
                let is_active = slot.tab_id.is_some() && slot.tab_id == state.active_tab_id();
                let is_discarded = slot
                    .tab_id
                    .and_then(|id| state.tab(id))
                    .is_some_and(core::TabState::is_discarded);

                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(tile_w, ESSENTIAL_HEIGHT), Sense::click());

                let hover_t = ui.ctx().animate_bool_with_time(
                    Id::unique(("ess_hover", slot.index)),
                    resp.hovered() && !is_active,
                    0.10,
                );
                let active_t = ui.ctx().animate_bool_with_time(
                    Id::unique(("ess_active", slot.index)),
                    is_active,
                    0.14,
                );

                let bg = lerp_color(
                    lerp_color(p.surface_elevated, p.surface_hover, hover_t),
                    p.surface_active,
                    active_t,
                );
                let text_color = if is_discarded {
                    p.text_discarded
                } else {
                    p.text_primary
                };

                // Subtle borderless surface fill (no heavy boxes).
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::same(CHROME_RADIUS as u8),
                    bg,
                );

                let monogram = slot.title.chars().next().unwrap_or('E').to_string();
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    monogram,
                    FontId::proportional(14.0),
                    text_color,
                );

                if resp.on_hover_text(&slot.title).clicked() {
                    actions.push(UiAction::ActivateEssential(slot.index));
                }
            }
        });
        ui.add_space(gap);
    }
}

fn show_workspace_switcher(
    ui: &mut Ui,
    state: &BrowserState,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let active_ws_id = state.active_workspace_id();
    let workspaces: Vec<(WorkspaceId, &str)> =
        state.workspaces().map(|w| (w.id, w.name.as_str())).collect();
    if workspaces.is_empty() {
        return;
    }

    let gap = SPACING_SM;
    let count = workspaces.len() as f32;
    let pill_w = ((ui.available_width() - gap * (count - 1.0)) / count)
        .floor()
        .max(40.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (ws_id, ws_name) in workspaces {
            let selected = ws_id == active_ws_id;
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(pill_w, 26.0), Sense::click());

            let hover_t = ui.ctx().animate_bool_with_time(
                Id::unique(("ws_hover", ws_id.0)),
                resp.hovered() && !selected,
                0.10,
            );
            let active_t = ui.ctx().animate_bool_with_time(
                Id::unique(("ws_active", ws_id.0)),
                selected,
                0.14,
            );

            let bg = lerp_color(
                lerp_color(p.surface_elevated, p.surface_hover, hover_t),
                p.surface_active,
                active_t,
            );
            let stroke_col = lerp_color(p.border, p.border_contrast, active_t);
            let text_col = lerp_color(p.text_secondary, p.text_primary, active_t);

            ui.painter().rect(
                rect,
                CornerRadius::same(CHROME_RADIUS as u8),
                bg,
                Stroke::new(1.0, stroke_col),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                ws_name,
                FontId::proportional(12.0),
                text_col,
            );

            if resp.clicked() && !selected {
                actions.push(UiAction::SwitchWorkspace(ws_id));
            }
        }
    });
}

fn new_tab_button(ui: &mut Ui, p: &Palette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), TAB_ROW_HEIGHT),
        Sense::click(),
    );
    let hover_t = ui.ctx().animate_bool_with_time(
        Id::unique("new_tab_hover"),
        resp.hovered(),
        0.10,
    );
    let bg = lerp_color(p.sidebar_bg, p.surface_hover, hover_t);
    let text_col = lerp_color(p.text_secondary, p.text_primary, hover_t);

    ui.painter().rect(
        rect,
        CornerRadius::same(CHROME_RADIUS as u8),
        bg,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );

    icons::paint_plus(
        ui.painter(),
        egui::pos2(rect.left() + 15.0, rect.center().y),
        14.0,
        text_col,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 28.0, rect.center().y),
        Align2::LEFT_CENTER,
        "New Tab",
        FontId::proportional(13.0),
        text_col,
    );
    resp
}

fn show_tab_row(
    ui: &mut Ui,
    p: &Palette,
    tab: &core::TabState,
    is_active: bool,
    actions: &mut Vec<UiAction>,
) {
    let row_width = ui.available_width();
    let (rect, row_resp) =
        ui.allocate_exact_size(Vec2::new(row_width, TAB_ROW_HEIGHT), Sense::click());

    let close_size = 20.0;
    let close_rect = Rect::from_center_size(
        egui::pos2(rect.right() - 16.0, rect.center().y),
        Vec2::splat(close_size),
    );
    let close_resp = ui.interact(
        close_rect,
        Id::unique(("tab_close", tab.id.0)),
        Sense::click(),
    );

    let hovered = row_resp.hovered() || close_resp.hovered();
    let hover_t = ui.ctx().animate_bool_with_time(
        Id::unique(("tab_hover", tab.id.0)),
        hovered && !is_active,
        0.10,
    );
    let active_t = ui.ctx().animate_bool_with_time(
        Id::unique(("tab_active", tab.id.0)),
        is_active,
        0.14,
    );

    let bg = lerp_color(
        lerp_color(p.sidebar_bg, p.surface_hover, hover_t),
        p.surface_active,
        active_t,
    );
    let stroke_col = lerp_color(bg, p.border_contrast, active_t);

    ui.painter().rect(
        rect,
        CornerRadius::same(CHROME_RADIUS as u8),
        bg,
        Stroke::new(1.0, stroke_col),
        egui::StrokeKind::Inside,
    );

    // Subtle animated left indicator pill for active tab
    if active_t > 0.01 {
        let bar_h = 14.0 * active_t;
        let bar_rect = Rect::from_center_size(
            egui::pos2(rect.left() + 2.5, rect.center().y),
            Vec2::new(2.5, bar_h),
        );
        ui.painter().rect_filled(
            bar_rect,
            CornerRadius::same(1),
            lerp_color(bg, p.accent, active_t),
        );
    }

    let is_discarded = tab.lifecycle == TabLifecycle::Discarded;
    let title_color = if is_discarded {
        p.text_discarded
    } else {
        lerp_color(p.text_secondary, p.text_primary, active_t.max(hover_t * 0.6))
    };

    let icon_center = egui::pos2(rect.left() + 16.0, rect.center().y);
    if is_discarded {
        icons::paint_moon(ui.painter(), icon_center, 14.0, p.text_discarded);
    } else if tab.protection.playing_audio && !tab.protection.is_muted {
        icons::paint_speaker(ui.painter(), icon_center, 14.0, p.accent);
    } else if tab.protection.is_loading {
        icons::paint_spinner(ui.painter(), icon_center, 14.0, p.accent);
    } else {
        icons::paint_globe(ui.painter(), icon_center, 14.0, p.text_secondary);
    }

    // Truncated single-line tab title with right padding so close button never hugs border.
    let title_left = rect.left() + 30.0;
    let title_right = rect.right() - 32.0;
    let max_title_w = (title_right - title_left).max(20.0);
    let galley = ui.painter().layout_no_wrap(
        tab.title.clone(),
        FontId::proportional(13.0),
        title_color,
    );
    let title_pos = egui::pos2(title_left, rect.center().y - galley.size().y * 0.5);
    let title_clip = Rect::from_min_size(
        egui::pos2(title_left, rect.top()),
        Vec2::new(max_title_w, rect.height()),
    );
    ui.painter()
        .with_clip_rect(title_clip)
        .galley(title_pos, galley, title_color);

    let close_fade = ui.ctx().animate_bool_with_time(
        Id::unique(("tab_close_fade", tab.id.0)),
        hovered || is_active,
        0.10,
    );
    if close_fade > 0.01 {
        let base_x = if close_resp.hovered() {
            p.danger
        } else {
            p.text_secondary
        };
        let x_color = lerp_color(bg, base_x, close_fade);
        icons::paint_close(ui.painter(), close_rect.center(), 13.0, x_color);
    }

    if close_resp.clicked() {
        actions.push(UiAction::CloseTab(tab.id));
    } else if row_resp.clicked() {
        actions.push(UiAction::ActivateTab(tab.id));
    }
}

fn show_utility_strip(
    ui: &mut Ui,
    config: &UiConfig,
    p: &Palette,
    actions: &mut Vec<UiAction>,
) {
    draw_hairline(ui, p);
    ui.add_space(SPACING_SM);

    let avail = ui.available_width();
    let btn_size = 28.0;
    let gap = 16.0;
    let total_w = btn_size * 3.0 + gap * 2.0;
    let left_pad = ((avail - total_w) * 0.5).max(0.0);

    ui.allocate_ui_with_layout(
        Vec2::new(avail, btn_size),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add_space(left_pad);
            ui.spacing_mut().item_spacing.x = gap;

            let shield_tip = if config.adblock_enabled {
                "Content blocking: On"
            } else {
                "Content blocking: Off"
            };
            if utility_icon_button(
                ui,
                p,
                "util_shield",
                shield_tip,
                config.adblock_enabled,
                |painter, c, col| {
                    icons::paint_shield(painter, c, 15.0, col, config.adblock_enabled);
                },
            )
            .clicked()
            {
                actions.push(UiAction::ToggleShield);
            }

            let theme_tip = format!("Switch theme ({})", config.theme.label());
            if utility_icon_button(
                ui,
                p,
                "util_theme",
                &theme_tip,
                false,
                |painter, c, col| icons::paint_theme(painter, c, 15.0, col, config.theme),
            )
            .clicked()
            {
                actions.push(UiAction::CycleTheme);
            }

            if utility_icon_button(
                ui,
                p,
                "util_trim",
                "Discard idle tabs",
                false,
                |painter, c, col| icons::paint_broom(painter, c, 15.0, col),
            )
            .clicked()
            {
                actions.push(UiAction::DiscardIdleNow);
            }
        },
    );
}

fn draw_hairline(ui: &mut Ui, p: &Palette) {
    let rect = ui.available_rect_before_wrap();
    let y = rect.top().round();
    ui.painter().line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(1.0, p.border),
    );
    ui.add_space(1.0);
}

fn nav_icon_button(
    ui: &mut Ui,
    p: &Palette,
    id_tag: &str,
    tooltip: &str,
    paint_icon: impl FnOnce(&egui::Painter, egui::Pos2, f32, Color32),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(
        Id::unique(("nav_hover", id_tag)),
        resp.hovered(),
        0.10,
    );
    let bg = lerp_color(p.sidebar_bg, p.surface_hover, hover_t);
    let icon_col = lerp_color(p.text_secondary, p.text_primary, hover_t);

    ui.painter().rect_filled(
        rect,
        CornerRadius::same(CHROME_RADIUS as u8),
        bg,
    );
    paint_icon(ui.painter(), rect.center(), 15.0, icon_col);
    resp.on_hover_text(tooltip)
}

fn compact_tile_button(
    ui: &mut Ui,
    p: &Palette,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    is_active: bool,
    is_discarded: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(
        Id::unique(("compact_hover", &id_salt)),
        resp.hovered() && !is_active,
        0.10,
    );
    let active_t = ui.ctx().animate_bool_with_time(
        Id::unique(("compact_active", &id_salt)),
        is_active,
        0.14,
    );
    let bg = lerp_color(
        lerp_color(p.sidebar_bg, p.surface_hover, hover_t),
        p.surface_active,
        active_t,
    );
    let text_color = if is_discarded {
        p.text_discarded
    } else {
        lerp_color(p.text_secondary, p.text_primary, active_t.max(hover_t))
    };

    ui.painter()
        .rect_filled(rect, CornerRadius::same(CHROME_RADIUS as u8), bg);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.0),
        text_color,
    );
    resp
}

fn utility_icon_button(
    ui: &mut Ui,
    p: &Palette,
    id_tag: &str,
    tooltip: &str,
    highlighted: bool,
    paint_icon: impl FnOnce(&egui::Painter, egui::Pos2, Color32),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(
        Id::unique(("util_hover", id_tag)),
        resp.hovered(),
        0.10,
    );
    let bg = lerp_color(p.sidebar_bg, p.surface_hover, hover_t);
    let fg_base = if highlighted {
        p.accent
    } else {
        p.text_secondary
    };
    let fg = lerp_color(fg_base, p.text_primary, if highlighted { 0.0 } else { hover_t });

    ui.painter()
        .rect_filled(rect, CornerRadius::same(CHROME_RADIUS as u8), bg);
    paint_icon(ui.painter(), rect.center(), fg);
    resp.on_hover_text(tooltip)
}
