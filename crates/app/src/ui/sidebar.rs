//! Zen-inspired slim vertical-tab left sidebar with EVA-UI tactical precision (`egui` 0.38.1).

use std::time::Instant;

use adblock_engine::{extract_host, AdblockEngine};
use core::{BrowserState, TabLifecycle, WorkspaceId};
use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat, TextWrapping};
use egui::{
    pos2, vec2, Align, Align2, Area, Button, Color32, CornerRadius, FontId, Frame, Id, Key,
    Layout, Margin, Order, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::config::{AccentPreset, ThemeMode, UiConfig};
use crate::theme::{
    ease_out_cubic, lerp_color, paint_corner_ticks, Palette, CHROME_RADIUS, ESSENTIAL_HEIGHT,
    NAV_ROW_HEIGHT, SIDEBAR_COLLAPSED_WIDTH, SIDEBAR_EXPANDED_WIDTH, SIDEBAR_PADDING,
    SPACING_ITEM, SPACING_SECTION, TAB_ROW_HEIGHT, URL_PILL_HEIGHT, UTILITY_ROW_HEIGHT,
};
use crate::ui::icons::{self, IconKind};
use crate::ui::{ClosingTabAnim, SidebarAnimState, UiAction, UtilityPopover};

/// Renders the left vertical sidebar and collects any user-triggered `UiAction`.
#[allow(clippy::too_many_arguments)]
pub fn show_sidebar(
    ui: &mut Ui,
    state: &BrowserState,
    config: &UiConfig,
    adblock: &AdblockEngine,
    url_draft: &mut String,
    focus_url: &mut bool,
    active_popover: &mut Option<UtilityPopover>,
    anim: &mut SidebarAnimState,
    actions: &mut Vec<UiAction>,
) {
    let p = Palette::for_mode(config.theme, config.accent);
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

    let panel_resp = egui::Panel::left(Id::unique("zen_sidebar"))
        .resizable(false)
        .default_size(width)
        .min_size(width)
        .max_size(width)
        .show_separator_line(false)
        .frame(frame)
        .show(ui, |ui| {
            let rect = ui.max_rect();
            ui.painter().line_segment(
                [pos2(rect.right().round(), rect.top()), pos2(rect.right().round(), rect.bottom())],
                Stroke::new(1.0, p.border),
            );

            if is_collapsed_visual {
                show_collapsed_sidebar(ui, state, &p, active_popover, anim, actions);
            } else {
                show_expanded_sidebar(
                    ui,
                    state,
                    config,
                    adblock,
                    &p,
                    url_draft,
                    focus_url,
                    active_popover,
                    anim,
                    actions,
                );
            }
        });

    if let Some(kind) = *active_popover {
        show_utility_popover(
            ui.ctx(),
            panel_resp.response.rect,
            kind,
            state,
            config,
            adblock,
            &p,
            active_popover,
            anim,
            actions,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn show_expanded_sidebar(
    ui: &mut Ui,
    state: &BrowserState,
    _config: &UiConfig,
    adblock: &AdblockEngine,
    p: &Palette,
    url_draft: &mut String,
    focus_url: &mut bool,
    active_popover: &mut Option<UtilityPopover>,
    anim: &mut SidebarAnimState,
    actions: &mut Vec<UiAction>,
) {
    // 1. Top navigation row
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), NAV_ROW_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = SPACING_ITEM;
            if nav_icon_button(ui, p, "back", "Back (Alt+Left)", IconKind::ArrowLeft).clicked() {
                actions.push(UiAction::Back);
            }
            if nav_icon_button(ui, p, "fwd", "Forward (Alt+Right)", IconKind::ArrowRight).clicked() {
                actions.push(UiAction::Forward);
            }
            if nav_icon_button(ui, p, "reload", "Reload (Ctrl+R)", IconKind::Reload).clicked() {
                actions.push(UiAction::Reload);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if nav_icon_button(
                    ui,
                    p,
                    "collapse",
                    "Collapse sidebar",
                    IconKind::SidebarLeft,
                )
                .clicked()
                {
                    actions.push(UiAction::ToggleSidebar);
                }
            });
        },
    );

    ui.add_space(SPACING_SECTION);

    // 2. Compact URL pill
    show_url_pill(ui, state, adblock, p, url_draft, focus_url, anim, actions);

    ui.add_space(SPACING_SECTION);

    // 3. 3-across Essentials grid
    show_essentials_grid(ui, state, p, actions);

    ui.add_space(SPACING_SECTION);

    // 4. Clean evenly-spaced workspace switcher + "+ New Tab"
    show_workspace_switcher(ui, state, p, actions);
    ui.add_space(SPACING_SECTION);
    if new_tab_button(ui, p).clicked() {
        actions.push(UiAction::NewTab);
    }

    ui.add_space(SPACING_SECTION);

    // 5. Scrollable vertical tab rows + closing "poof" animations
    let scroll_height = (ui.available_height() - UTILITY_ROW_HEIGHT - SPACING_SECTION).max(40.0);
    ui.allocate_ui(Vec2::new(ui.available_width(), scroll_height), |ui| {
        ScrollArea::vertical()
            .id_salt(Id::unique("tab_list_scroll"))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let ws = state.active_workspace();
                let active_tab = ws.active_tab;
                for &tab_id in &ws.tab_ids {
                    if let Some(tab) = state.tab(tab_id) {
                        show_tab_row(ui, p, tab, active_tab == Some(tab_id), anim, actions);
                        ui.add_space(SPACING_ITEM);
                    }
                }
                for closing in &anim.closing_tabs {
                    show_closing_tab_poof(ui, p, closing);
                    ui.add_space(SPACING_ITEM);
                }
            });
    });

    ui.add_space(SPACING_SECTION);

    // 6. Bottom utility strip
    show_utility_strip(ui, p, active_popover, anim);
}

fn show_collapsed_sidebar(
    ui: &mut Ui,
    state: &BrowserState,
    p: &Palette,
    active_popover: &mut Option<UtilityPopover>,
    anim: &mut SidebarAnimState,
    actions: &mut Vec<UiAction>,
) {
    ui.vertical_centered(|ui| {
        if nav_icon_button(
            ui,
            p,
            "expand",
            "Expand sidebar",
            IconKind::SidebarLeft,
        )
        .clicked()
        {
            actions.push(UiAction::ToggleSidebar);
        }
        ui.add_space(SPACING_ITEM);
        if nav_icon_button(ui, p, "new_tab_c", "New Tab (Ctrl+T)", IconKind::Plus).clicked() {
            actions.push(UiAction::NewTab);
        }
        ui.add_space(SPACING_SECTION);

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
            ui.add_space(SPACING_ITEM);
        }

        ui.add_space(SPACING_ITEM);
        draw_hairline(ui, p);
        ui.add_space(SPACING_SECTION);

        let ws = state.active_workspace();
        let scroll_height = (ui.available_height() - UTILITY_ROW_HEIGHT - SPACING_SECTION).max(40.0);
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
                            ui.add_space(SPACING_ITEM);
                        }
                    }
                });
        });

        ui.add_space(SPACING_SECTION);
        let settings_open = *active_popover == Some(UtilityPopover::Settings);
        if nav_icon_button_colored(
            ui,
            p,
            "settings_c",
            "Settings",
            IconKind::Sliders,
            settings_open,
        )
        .clicked()
        {
            *active_popover = if settings_open {
                None
            } else {
                anim.popover_opened_at = Some(Instant::now());
                Some(UtilityPopover::Settings)
            };
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn show_url_pill(
    ui: &mut Ui,
    state: &BrowserState,
    adblock: &AdblockEngine,
    p: &Palette,
    url_draft: &mut String,
    focus_url: &mut bool,
    anim: &mut SidebarAnimState,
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
        .animate_bool_with_time(Id::unique("url_focus_anim"), has_focus, 0.09);
    let border_color = lerp_color(p.border, p.accent, focus_t);

    let (pill_rect, pill_resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), URL_PILL_HEIGHT),
        Sense::click(),
    );

    // 8px right padding + 16x16 shield icon inside a 24x24 hit target.
    let shield_rect = Rect::from_center_size(
        pos2((pill_rect.right() - 16.0).round(), pill_rect.center().y.round()),
        Vec2::splat(22.0),
    );
    let shield_resp = ui.interact(
        shield_rect,
        Id::unique("url_pill_shield"),
        Sense::click(),
    );

    ui.painter().rect(
        pill_rect,
        CornerRadius::same(CHROME_RADIUS),
        p.surface_elevated,
        Stroke::new(1.0, border_color),
        egui::StrokeKind::Inside,
    );

    if focus_t > 0.05 {
        paint_corner_ticks(
            ui.painter(),
            pill_rect,
            4.0,
            lerp_color(Color32::TRANSPARENT, p.accent, focus_t),
        );
    }

    // 8px left padding + 16x16 leading lock/search icon.
    let icon_center = pos2((pill_rect.left() + 16.0).round(), pill_rect.center().y.round());
    let leading_kind = if url_draft.starts_with("https://") {
        IconKind::Lock
    } else {
        IconKind::Search
    };
    icons::paint(ui, icon_center, leading_kind, p.text_secondary);

    // Right-side content blocking shield icon inside URL pill
    let active_host = state
        .active_tab_id()
        .and_then(|id| state.tab(id))
        .and_then(|t| extract_host(&t.url));
    let site_blocking = adblock.is_enabled()
        && active_host
            .as_deref()
            .is_none_or(|h| !adblock.is_allowlisted(h));
    let shield_hovered = shield_resp.hovered();
    let shield_hover_t = ui.ctx().animate_bool_with_time(
        Id::unique("url_shield_hover"),
        shield_hovered,
        0.09,
    );
    if shield_hover_t > 0.01 {
        ui.painter().rect_filled(
            shield_rect,
            CornerRadius::same(CHROME_RADIUS),
            lerp_color(Color32::TRANSPARENT, p.surface_hover, shield_hover_t),
        );
    }

    // Brief pixel pulse ring on shield toggle
    if let Some(pulse_at) = anim.shield_pulse_at {
        let t = (pulse_at.elapsed().as_secs_f32() / 0.16).min(1.0);
        let ring_r = 8.0 + ease_out_cubic(t) * 6.0;
        let ring_col = lerp_color(p.accent, Color32::TRANSPARENT, t);
        ui.painter().rect_stroke(
            Rect::from_center_size(shield_rect.center(), Vec2::splat(ring_r * 2.0)),
            CornerRadius::same(CHROME_RADIUS),
            Stroke::new(1.0, ring_col),
            egui::StrokeKind::Inside,
        );
    }

    let shield_col = if site_blocking {
        p.accent
    } else {
        p.text_discarded
    };
    let shield_kind = if site_blocking {
        IconKind::Shield
    } else {
        IconKind::ShieldOff
    };
    icons::paint(ui, shield_rect.center(), shield_kind, shield_col);
    let blocked_count = state
        .active_tab_id()
        .and_then(|id| state.tab(id))
        .map_or(0, |t| t.blocked_count);
    let shield_tip = if site_blocking {
        format!("BLOCKING ON · {blocked_count} blocked")
    } else {
        "ALLOWLISTED".to_owned()
    };
    if shield_resp.on_hover_text(shield_tip).clicked() {
        anim.shield_pulse_at = Some(Instant::now());
        actions.push(UiAction::ToggleSiteBlocking);
    }

    // 8px left + 16px icon + 4px gap = 28px; 4px gap + 16px shield + 8px right = 28px
    let text_rect = Rect::from_min_max(
        pos2(pill_rect.left() + 28.0, pill_rect.top() + 6.0),
        pos2(pill_rect.right() - 28.0, pill_rect.bottom() - 6.0),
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

        if output.response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            actions.push(UiAction::NavigateUrl(url_draft.trim().to_owned()));
        }
    } else {
        let (display, text_color) = if url_draft.is_empty() {
            ("Search or enter URL...".to_owned(), p.text_discarded)
        } else {
            (format_display_url(url_draft), p.text_secondary)
        };

        let mut job = LayoutJob::single_section(
            display,
            TextFormat {
                font_id: FontId::proportional(13.0),
                color: text_color,
                ..Default::default()
            },
        );
        job.wrap = TextWrapping::truncate_at_width(text_rect.width());
        let galley = ui.painter().layout_job(job);
        let text_pos = pos2(
            text_rect.left().round(),
            (text_rect.center().y - galley.size().y * 0.5).round(),
        );
        ui.painter()
            .with_clip_rect(text_rect)
            .galley(text_pos, galley, text_color);

        if pill_resp.clicked() && !shield_hovered {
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
    let gap = SPACING_ITEM;
    let tile_w = ((avail - gap * 2.0) / 3.0).floor().max(24.0);

    for (row_idx, row) in slots.chunks(3).enumerate() {
        if row_idx > 0 {
            ui.add_space(gap);
        }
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
                    0.09,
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
                let border_col = lerp_color(
                    lerp_color(p.border, p.border_contrast, hover_t),
                    p.accent,
                    active_t * 0.5,
                );
                let text_color = if is_discarded {
                    p.text_discarded
                } else {
                    p.text_primary
                };

                ui.painter().rect(
                    rect,
                    CornerRadius::same(CHROME_RADIUS),
                    bg,
                    Stroke::new(1.0, border_col),
                    egui::StrokeKind::Inside,
                );

                let monogram = slot.title.chars().next().unwrap_or('E').to_string();
                ui.painter().text(
                    pos2(rect.center().x.round(), rect.center().y.round()),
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

    let gap = SPACING_ITEM;
    let count = workspaces.len() as f32;
    let pill_w = ((ui.available_width() - gap * (count - 1.0)) / count)
        .floor()
        .max(40.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (ws_id, ws_name) in workspaces {
            let selected = ws_id == active_ws_id;
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(pill_w, 28.0), Sense::click());

            let hover_t = ui.ctx().animate_bool_with_time(
                Id::unique(("ws_hover", ws_id.0)),
                resp.hovered() && !selected,
                0.09,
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
            let stroke_col = lerp_color(p.border, p.border_contrast, active_t.max(hover_t));
            let text_col = lerp_color(p.text_secondary, p.text_primary, active_t);

            ui.painter().rect(
                rect,
                CornerRadius::same(CHROME_RADIUS),
                bg,
                Stroke::new(1.0, stroke_col),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                pos2(rect.center().x.round(), rect.center().y.round()),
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
        0.09,
    );
    let bg = lerp_color(Color32::TRANSPARENT, p.surface_hover, hover_t);
    let border_col = lerp_color(p.border, p.border_contrast, hover_t);
    let text_col = lerp_color(p.text_secondary, p.text_primary, hover_t);

    ui.painter().rect(
        rect,
        CornerRadius::same(CHROME_RADIUS),
        bg,
        Stroke::new(1.0, border_col),
        egui::StrokeKind::Inside,
    );

    icons::paint(
        ui,
        pos2((rect.left() + 16.0).round(), rect.center().y.round()),
        IconKind::Plus,
        text_col,
    );
    ui.painter().text(
        pos2((rect.left() + 30.0).round(), rect.center().y.round()),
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
    anim: &mut SidebarAnimState,
    actions: &mut Vec<UiAction>,
) {
    let row_width = ui.available_width();
    let (rect, row_resp) =
        ui.allocate_exact_size(Vec2::new(row_width, TAB_ROW_HEIGHT), Sense::click());

    let close_size = 20.0;
    let close_rect = Rect::from_center_size(
        pos2((rect.right() - 16.0).round(), rect.center().y.round()),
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
        0.09,
    );
    let active_t = ui.ctx().animate_bool_with_time(
        Id::unique(("tab_active", tab.id.0)),
        is_active,
        0.14,
    );

    let bg = lerp_color(
        lerp_color(Color32::TRANSPARENT, p.surface_hover, hover_t),
        p.surface_active,
        active_t,
    );
    let stroke_col = lerp_color(
        lerp_color(Color32::TRANSPARENT, p.border, hover_t),
        p.border_contrast,
        active_t,
    );

    ui.painter().rect(
        rect,
        CornerRadius::same(CHROME_RADIUS),
        bg,
        Stroke::new(1.0, stroke_col),
        egui::StrokeKind::Inside,
    );

    // Subtle animated left indicator bar for active tab
    if active_t > 0.01 {
        let bar_h = (14.0 * ease_out_cubic(active_t)).round();
        let bar_rect = Rect::from_center_size(
            pos2((rect.left() + 2.5).round(), rect.center().y.round()),
            Vec2::new(2.0, bar_h),
        );
        ui.painter().rect_filled(
            bar_rect,
            CornerRadius::same(1),
            lerp_color(Color32::TRANSPARENT, p.accent, active_t),
        );
    }

    let is_discarded = tab.lifecycle == TabLifecycle::Discarded;
    let title_color = if is_discarded {
        p.text_discarded
    } else {
        lerp_color(p.text_secondary, p.text_primary, active_t.max(hover_t * 0.6))
    };

    let icon_center = pos2((rect.left() + 16.0).round(), rect.center().y.round());
    if is_discarded {
        icons::paint(ui, icon_center, IconKind::Moon, p.text_discarded);
    } else if tab.protection.playing_audio && !tab.protection.is_muted {
        icons::paint(ui, icon_center, IconKind::Volume2, p.accent);
    } else if tab.protection.is_loading {
        icons::paint(ui, icon_center, IconKind::Loader, p.accent);
    } else {
        icons::paint(ui, icon_center, IconKind::Globe, p.text_secondary);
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
    let title_pos = pos2(
        title_left.round(),
        (rect.center().y - galley.size().y * 0.5).round(),
    );
    let title_clip = Rect::from_min_size(
        pos2(title_left, rect.top()),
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
        let x_color = lerp_color(Color32::TRANSPARENT, base_x, close_fade);
        icons::paint(ui, close_rect.center(), IconKind::Close, x_color);
    }

    if close_resp.clicked() {
        anim.closing_tabs.push(ClosingTabAnim {
            title: tab.title.clone(),
            started_at: Instant::now(),
            burst_origin: close_rect.center(),
        });
        actions.push(UiAction::CloseTab(tab.id));
    } else if row_resp.clicked() {
        actions.push(UiAction::ActivateTab(tab.id));
    }
}

/// Renders the ~160ms tab-close "poof" (collapsing row + 6 pixel-snapped square particles).
fn show_closing_tab_poof(ui: &mut Ui, p: &Palette, closing: &ClosingTabAnim) {
    let raw_t = (closing.started_at.elapsed().as_secs_f32() / 0.16).clamp(0.0, 1.0);
    let ease = ease_out_cubic(raw_t);
    let h = (TAB_ROW_HEIGHT * (1.0 - ease)).max(1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());

    let alpha = 1.0 - ease;
    let fill = lerp_color(Color32::TRANSPARENT, p.surface_hover, alpha);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(CHROME_RADIUS), fill);

    if h > 10.0 {
        let text_col = lerp_color(Color32::TRANSPARENT, p.text_secondary, alpha);
        ui.painter().text(
            pos2((rect.left() + 30.0).round(), rect.center().y.round()),
            Align2::LEFT_CENTER,
            &closing.title,
            FontId::proportional(13.0),
            text_col,
        );
    }

    // 6 crisp pixel-snapped square particles bursting outward near the close button.
    let dirs = [
        vec2(-1.0, -0.8),
        vec2(0.9, -0.9),
        vec2(-1.3, 0.2),
        vec2(1.2, 0.3),
        vec2(-0.6, 1.1),
        vec2(0.7, 1.0),
    ];
    let p_col = lerp_color(Color32::TRANSPARENT, p.accent, alpha);
    for dir in dirs {
        let dist = 14.0 * ease;
        let center = pos2(
            (closing.burst_origin.x + dir.x * dist).round(),
            (closing.burst_origin.y + dir.y * dist).round(),
        );
        let sz = if raw_t < 0.5 { 3.0 } else { 2.0 };
        ui.painter().rect_filled(
            Rect::from_center_size(center, Vec2::splat(sz)),
            CornerRadius::ZERO,
            p_col,
        );
    }
}

fn show_utility_strip(
    ui: &mut Ui,
    p: &Palette,
    active_popover: &mut Option<UtilityPopover>,
    anim: &mut SidebarAnimState,
) {
    draw_hairline(ui, p);
    ui.add_space(SPACING_SECTION);

    let avail = ui.available_width();
    let btn_size = 28.0;
    let gap = ((avail - btn_size * 3.0) * 0.5).max(8.0);

    ui.allocate_ui_with_layout(
        Vec2::new(avail, btn_size),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = gap;

            let dl_open = *active_popover == Some(UtilityPopover::Downloads);
            if nav_icon_button_colored(
                ui,
                p,
                "util_downloads",
                "Downloads",
                IconKind::Download,
                dl_open,
            )
            .clicked()
            {
                *active_popover = if dl_open {
                    None
                } else {
                    anim.popover_opened_at = Some(Instant::now());
                    Some(UtilityPopover::Downloads)
                };
            }

            let hist_open = *active_popover == Some(UtilityPopover::History);
            if nav_icon_button_colored(
                ui,
                p,
                "util_history",
                "History",
                IconKind::Clock,
                hist_open,
            )
            .clicked()
            {
                *active_popover = if hist_open {
                    None
                } else {
                    anim.popover_opened_at = Some(Instant::now());
                    Some(UtilityPopover::History)
                };
            }

            let set_open = *active_popover == Some(UtilityPopover::Settings);
            if nav_icon_button_colored(
                ui,
                p,
                "util_settings",
                "Settings",
                IconKind::Sliders,
                set_open,
            )
            .clicked()
            {
                *active_popover = if set_open {
                    None
                } else {
                    anim.popover_opened_at = Some(Instant::now());
                    Some(UtilityPopover::Settings)
                };
            }
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn show_utility_popover(
    ctx: &egui::Context,
    sidebar_rect: Rect,
    kind: UtilityPopover,
    state: &BrowserState,
    config: &UiConfig,
    adblock: &AdblockEngine,
    p: &Palette,
    active_popover: &mut Option<UtilityPopover>,
    anim: &mut SidebarAnimState,
    actions: &mut Vec<UiAction>,
) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        *active_popover = None;
        return;
    }

    let pop_t = anim
        .popover_opened_at
        .map_or(1.0, |t| ease_out_cubic(t.elapsed().as_secs_f32() / 0.12));
    let y_offset = (1.0 - pop_t) * 6.0;

    let pop_width = SIDEBAR_EXPANDED_WIDTH - SIDEBAR_PADDING * 2.0;
    let pos = pos2(
        (sidebar_rect.left() + SIDEBAR_PADDING).round(),
        (sidebar_rect.bottom() - 46.0 + y_offset).max(60.0).round(),
    );

    let area_resp = Area::new(Id::unique("utility_popover"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .pivot(Align2::LEFT_BOTTOM)
        .show(ctx, |ui| {
            let border_col = lerp_color(p.accent, p.border_contrast, pop_t);
            let frame_resp = Frame::new()
                .fill(p.popover_bg)
                .stroke(Stroke::new(1.0, border_col))
                .corner_radius(CornerRadius::same(CHROME_RADIUS))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(pop_width - 20.0);
                    match kind {
                        UtilityPopover::Downloads => {
                            ui.label(
                                RichText::new("DOWNLOADS")
                                    .size(11.5)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.add_space(SPACING_ITEM);
                            ui.label(
                                RichText::new("No recent downloads")
                                    .size(12.0)
                                    .color(p.text_secondary),
                            );
                        }
                        UtilityPopover::History => {
                            ui.label(
                                RichText::new("HISTORY")
                                    .size(11.5)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.add_space(SPACING_ITEM);
                            let mut recent: Vec<_> = state
                                .tabs()
                                .filter(|t| !t.url.is_empty())
                                .collect();
                            recent.sort_by(|a, b| b.last_accessed_seq.cmp(&a.last_accessed_seq));

                            for tab in recent.into_iter().take(6) {
                                let btn = Button::new(
                                    RichText::new(&tab.title)
                                        .size(12.0)
                                        .color(p.text_primary),
                                )
                                .fill(Color32::TRANSPARENT)
                                .corner_radius(CornerRadius::same(CHROME_RADIUS))
                                .min_size(Vec2::new(ui.available_width(), 24.0));
                                if ui.add(btn).on_hover_text(&tab.url).clicked() {
                                    actions.push(UiAction::ActivateTab(tab.id));
                                    *active_popover = None;
                                }
                            }
                        }
                        UtilityPopover::Settings => {
                            ui.label(
                                RichText::new("SETTINGS")
                                    .size(11.5)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.add_space(SPACING_SECTION);
                            ui.label(
                                RichText::new("THEME")
                                    .size(10.5)
                                    .color(p.text_secondary),
                            );
                            ui.add_space(SPACING_ITEM);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = SPACING_ITEM;
                                for (mode, label) in [
                                    (ThemeMode::PureBlack, "Pure Black"),
                                    (ThemeMode::Dark, "Dark"),
                                    (ThemeMode::Light, "Light"),
                                ] {
                                    let selected = config.theme == mode;
                                    let btn = Button::new(
                                        RichText::new(label).size(11.0).color(if selected {
                                            p.text_primary
                                        } else {
                                            p.text_secondary
                                        }),
                                    )
                                    .fill(if selected {
                                        p.surface_active
                                    } else {
                                        p.surface_elevated
                                    })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if selected { p.border_contrast } else { p.border },
                                    ))
                                    .corner_radius(CornerRadius::same(CHROME_RADIUS))
                                    .min_size(Vec2::new(0.0, 24.0));
                                    if ui.add(btn).clicked() && !selected {
                                        actions.push(UiAction::SetTheme(mode));
                                    }
                                }
                            });

                            ui.add_space(SPACING_SECTION);
                            ui.label(
                                RichText::new("ACCENT")
                                    .size(10.5)
                                    .color(p.text_secondary),
                            );
                            ui.add_space(SPACING_ITEM);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = SPACING_ITEM;
                                for (preset, label) in [
                                    (AccentPreset::Default, "Default"),
                                    (AccentPreset::EvaAmber, "EVA Amber"),
                                ] {
                                    let selected = config.accent == preset;
                                    let btn = Button::new(
                                        RichText::new(label).size(11.0).color(if selected {
                                            p.accent
                                        } else {
                                            p.text_secondary
                                        }),
                                    )
                                    .fill(if selected {
                                        p.surface_active
                                    } else {
                                        p.surface_elevated
                                    })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if selected { p.accent } else { p.border },
                                    ))
                                    .corner_radius(CornerRadius::same(CHROME_RADIUS))
                                    .min_size(Vec2::new(0.0, 24.0));
                                    if ui.add(btn).clicked() && !selected {
                                        actions.push(UiAction::SetAccent(preset));
                                    }
                                }
                            });

                            ui.add_space(SPACING_SECTION);
                            let blocking_on = adblock.is_enabled();
                            let block_btn = Button::new(
                                RichText::new(if blocking_on {
                                    "BLOCKING ON"
                                } else {
                                    "ALLOWLISTED"
                                })
                                .size(11.5)
                                .color(if blocking_on {
                                    p.accent
                                } else {
                                    p.text_secondary
                                }),
                            )
                            .fill(p.surface_elevated)
                            .stroke(Stroke::new(1.0, p.border))
                            .corner_radius(CornerRadius::same(CHROME_RADIUS))
                            .min_size(Vec2::new(ui.available_width(), 26.0));
                            if ui.add(block_btn).clicked() {
                                anim.shield_pulse_at = Some(Instant::now());
                                actions.push(UiAction::ToggleAdblockDefault);
                            }

                            ui.add_space(SPACING_ITEM);
                            let discard_btn = Button::new(
                                RichText::new("Discard idle tabs")
                                    .size(12.0)
                                    .color(p.text_primary),
                            )
                            .fill(p.surface_elevated)
                            .stroke(Stroke::new(1.0, p.border))
                            .corner_radius(CornerRadius::same(CHROME_RADIUS))
                            .min_size(Vec2::new(ui.available_width(), 26.0));
                            if ui.add(discard_btn).clicked() {
                                anim.trim_pulse_at = Some(Instant::now());
                                actions.push(UiAction::DiscardIdleNow);
                                *active_popover = None;
                            }
                        }
                    }
                });
            paint_corner_ticks(ui.painter(), frame_resp.response.rect, 5.0, p.accent);
        });

    let clicked_outside = ctx.input(|i| {
        i.pointer.primary_clicked()
            && i.pointer.interact_pos().is_some_and(|pt| {
                !area_resp.response.rect.contains(pt)
                    && pt.y < sidebar_rect.bottom() - UTILITY_ROW_HEIGHT - 8.0
            })
    });
    if clicked_outside {
        *active_popover = None;
    }
}

fn draw_hairline(ui: &mut Ui, p: &Palette) {
    let rect = ui.available_rect_before_wrap();
    let y = rect.top().round();
    ui.painter().line_segment(
        [pos2(rect.left(), y), pos2(rect.right(), y)],
        Stroke::new(1.0, p.border),
    );
    ui.add_space(1.0);
}

fn nav_icon_button(
    ui: &mut Ui,
    p: &Palette,
    id_tag: &str,
    tooltip: &str,
    kind: IconKind,
) -> egui::Response {
    nav_icon_button_colored(ui, p, id_tag, tooltip, kind, false)
}

fn nav_icon_button_colored(
    ui: &mut Ui,
    p: &Palette,
    id_tag: &str,
    tooltip: &str,
    kind: IconKind,
    highlighted: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(
        Id::unique(("nav_hover", id_tag)),
        resp.hovered(),
        0.09,
    );
    let bg = lerp_color(Color32::TRANSPARENT, p.surface_hover, hover_t);
    let base_col = if highlighted {
        p.accent
    } else {
        p.text_secondary
    };
    let icon_col = lerp_color(base_col, p.text_primary, if highlighted { 0.0 } else { hover_t });

    ui.painter()
        .rect_filled(rect, CornerRadius::same(CHROME_RADIUS), bg);
    icons::paint(ui, rect.center(), kind, icon_col);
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
        0.09,
    );
    let active_t = ui.ctx().animate_bool_with_time(
        Id::unique(("compact_active", &id_salt)),
        is_active,
        0.14,
    );
    let bg = lerp_color(
        lerp_color(Color32::TRANSPARENT, p.surface_hover, hover_t),
        p.surface_active,
        active_t,
    );
    let text_color = if is_discarded {
        p.text_discarded
    } else {
        lerp_color(p.text_secondary, p.text_primary, active_t.max(hover_t))
    };

    ui.painter()
        .rect_filled(rect, CornerRadius::same(CHROME_RADIUS), bg);
    ui.painter().text(
        pos2(rect.center().x.round(), rect.center().y.round()),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.0),
        text_color,
    );
    resp
}
