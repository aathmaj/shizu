//! Zen-inspired slim vertical-tab left sidebar (`egui` 0.38.1).

use std::collections::HashMap;
use std::time::Instant;

use adblock_engine::{extract_host, AdblockEngine};
use core::{BrowserState, TabId, TabLifecycle, WorkspaceId};
use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat, TextWrapping};
use egui::{
    pos2, Align, Align2, Area, Button, Color32, CornerRadius, FontId, Frame, Id, Key, Layout,
    Margin, Order, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::config::UiConfig;
use crate::favicons::FaviconCache;
use crate::theme::{
    ease_out_cubic, lerp_color, Palette, CHROME_RADIUS, ESSENTIAL_HEIGHT, NAV_ROW_HEIGHT,
    SIDEBAR_COLLAPSED_WIDTH, SIDEBAR_EXPANDED_WIDTH, SIDEBAR_PADDING, SPACING_ITEM,
    SPACING_SECTION, TAB_ROW_HEIGHT, URL_PILL_HEIGHT,
};
use crate::ui::icons::{self, IconKind};
use crate::ui::internal_pages::parse_internal_url;
use crate::ui::{ClosingTabAnim, SidebarAnimState, TabContextMenu, UiAction};

/// Renders the left vertical sidebar and collects any user-triggered `UiAction`.
#[allow(clippy::too_many_arguments)]
pub fn show_sidebar(
    ui: &mut Ui,
    state: &BrowserState,
    config: &UiConfig,
    adblock: &AdblockEngine,
    favicons: &mut FaviconCache,
    favicon_urls: &HashMap<TabId, String>,
    url_draft: &mut String,
    focus_url: &mut bool,
    menu_open: &mut bool,
    zoom_percent: i32,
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
        0.14,
    );
    let is_collapsed_visual = width < (SIDEBAR_COLLAPSED_WIDTH + SIDEBAR_EXPANDED_WIDTH) * 0.5;

    let frame = Frame::new()
        .fill(p.sidebar_bg)
        .inner_margin(Margin::same(SIDEBAR_PADDING as i8))
        .outer_margin(Margin::ZERO)
        .stroke(Stroke::NONE)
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
                show_collapsed_sidebar(ui, state, &p, menu_open, anim, actions);
            } else {
                show_expanded_sidebar(
                    ui,
                    state,
                    adblock,
                    favicons,
                    favicon_urls,
                    &p,
                    url_draft,
                    focus_url,
                    menu_open,
                    anim,
                    actions,
                );
            }
        });

    if *menu_open {
        show_browser_menu(
            ui.ctx(),
            panel_resp.response.rect,
            &p,
            menu_open,
            zoom_percent,
            anim,
            actions,
        );
    }

    if let Some(ctx_menu) = anim.tab_context_menu.clone() {
        show_tab_context_menu(ui.ctx(), state, &p, &ctx_menu, &mut anim.tab_context_menu, actions);
    }
}

#[allow(clippy::too_many_arguments)]
fn show_expanded_sidebar(
    ui: &mut Ui,
    state: &BrowserState,
    adblock: &AdblockEngine,
    favicons: &mut FaviconCache,
    favicon_urls: &HashMap<TabId, String>,
    p: &Palette,
    url_draft: &mut String,
    focus_url: &mut bool,
    menu_open: &mut bool,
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
                ui.spacing_mut().item_spacing.x = SPACING_ITEM;
                if nav_icon_button_colored(
                    ui,
                    p,
                    "browser_menu",
                    "Menu",
                    IconKind::DotsVertical,
                    *menu_open,
                )
                .clicked()
                {
                    *menu_open = !*menu_open;
                    if *menu_open {
                        anim.menu_opened_at = Some(Instant::now());
                    }
                }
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
    show_url_pill(ui, state, adblock, p, url_draft, focus_url, actions);

    ui.add_space(SPACING_SECTION);

    // 3. 3-across Essentials grid
    show_essentials_grid(ui, state, favicons, favicon_urls, p, actions);

    ui.add_space(SPACING_SECTION);

    // 4. Clean evenly-spaced workspace switcher + "+ New Tab"
    show_workspace_switcher(ui, state, p, actions);
    ui.add_space(SPACING_SECTION);
    if new_tab_button(ui, p).clicked() {
        actions.push(UiAction::NewTab);
    }

    ui.add_space(SPACING_SECTION);

    // 5. Scrollable vertical tab rows + drag-to-reorder + closing shrink/fade animations
    let scroll_height = ui.available_height().max(40.0);
    ui.allocate_ui(Vec2::new(ui.available_width(), scroll_height), |ui| {
        ScrollArea::vertical()
            .id_salt(Id::unique("tab_list_scroll"))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let ws = state.active_workspace();
                let active_tab = ws.active_tab;
                let pointer_y = ui.input(|i| i.pointer.interact_pos().map(|pt| pt.y));
                let mut drop_target: Option<(usize, f32, f32, f32)> = None;
                let mut drag_from_idx: Option<usize> = None;

                for (idx, &tab_id) in ws.tab_ids.iter().enumerate() {
                    if anim.dragging_tab == Some(tab_id) {
                        drag_from_idx = Some(idx);
                    }
                    if let Some(tab) = state.tab(tab_id) {
                        let row_rect = show_tab_row(
                            ui,
                            p,
                            tab,
                            active_tab == Some(tab_id),
                            favicons,
                            favicon_urls.get(&tab.id).map(String::as_str),
                            anim,
                            actions,
                        );
                        if anim.dragging_tab.is_some() {
                            if let Some(py) = pointer_y {
                                if py >= row_rect.top() - SPACING_ITEM
                                    && py <= row_rect.bottom() + SPACING_ITEM
                                {
                                    let (target_idx, line_y) = if py < row_rect.center().y {
                                        (idx, row_rect.top() - 2.0)
                                    } else {
                                        (idx + 1, row_rect.bottom() + 2.0)
                                    };
                                    drop_target = Some((
                                        target_idx,
                                        line_y,
                                        row_rect.left(),
                                        row_rect.right(),
                                    ));
                                }
                            }
                        }
                        ui.add_space(SPACING_ITEM);
                    }
                }

                if let Some(drag_id) = anim.dragging_tab {
                    if let Some((target_idx, line_y, left, right)) = drop_target {
                        ui.painter().line_segment(
                            [pos2(left, line_y.round()), pos2(right, line_y.round())],
                            Stroke::new(1.0, p.accent),
                        );
                        if ui.input(|i| i.pointer.primary_released()) {
                            let adjusted = match drag_from_idx {
                                Some(from) if target_idx > from => target_idx - 1,
                                _ => target_idx,
                            };
                            actions.push(UiAction::ReorderTab {
                                tab_id: drag_id,
                                target_index: adjusted,
                            });
                            anim.dragging_tab = None;
                        }
                    } else if ui.input(|i| i.pointer.primary_released()) {
                        anim.dragging_tab = None;
                    }
                }

                for closing in &anim.closing_tabs {
                    show_closing_tab_fade(ui, p, closing);
                    ui.add_space(SPACING_ITEM);
                }
            });
    });
}

fn show_collapsed_sidebar(
    ui: &mut Ui,
    state: &BrowserState,
    p: &Palette,
    menu_open: &mut bool,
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
        if nav_icon_button_colored(
            ui,
            p,
            "browser_menu_c",
            "Menu",
            IconKind::DotsVertical,
            *menu_open,
        )
        .clicked()
        {
            *menu_open = !*menu_open;
            if *menu_open {
                anim.menu_opened_at = Some(Instant::now());
            }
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
        let scroll_height = ui.available_height().max(40.0);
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
    });
}

fn show_url_pill(
    ui: &mut Ui,
    state: &BrowserState,
    adblock: &AdblockEngine,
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

    let icon_center = pos2((pill_rect.left() + 16.0).round(), pill_rect.center().y.round());
    let leading_kind = if url_draft.starts_with("https://") {
        IconKind::Lock
    } else {
        IconKind::Search
    };
    icons::paint(ui, icon_center, leading_kind, p.text_secondary);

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
        0.10,
    );
    if shield_hover_t > 0.01 {
        ui.painter().rect_filled(
            shield_rect,
            CornerRadius::same(CHROME_RADIUS),
            lerp_color(Color32::TRANSPARENT, p.surface_hover, shield_hover_t),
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
        actions.push(UiAction::ToggleSiteBlocking);
    }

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
    favicons: &mut FaviconCache,
    favicon_urls: &HashMap<TabId, String>,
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
                    0.10,
                );
                let active_t = ui.ctx().animate_bool_with_time(
                    Id::unique(("ess_active", slot.index)),
                    is_active,
                    0.12,
                );

                let bg = lerp_color(
                    lerp_color(p.surface_elevated, p.surface_hover, hover_t),
                    p.surface_active,
                    active_t,
                );
                let border_col = lerp_color(p.border, p.border_contrast, active_t.max(hover_t));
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

                let host = extract_host(&slot.url).unwrap_or_default();
                let fav_url = slot
                    .tab_id
                    .and_then(|id| favicon_urls.get(&id).map(String::as_str));
                if let Some(tex) = favicons.get_or_fetch(ui.ctx(), &host, fav_url) {
                    let icon_rect = Rect::from_center_size(
                        pos2(rect.center().x.round(), rect.center().y.round()),
                        Vec2::splat(16.0),
                    );
                    let tint = if is_discarded {
                        Color32::from_white_alpha(120)
                    } else {
                        Color32::WHITE
                    };
                    ui.painter().image(
                        tex.id(),
                        icon_rect,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        tint,
                    );
                } else {
                    let monogram = slot.title.chars().next().unwrap_or('E').to_string();
                    ui.painter().text(
                        pos2(rect.center().x.round(), rect.center().y.round()),
                        Align2::CENTER_CENTER,
                        monogram,
                        FontId::proportional(14.0),
                        text_color,
                    );
                }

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
                0.10,
            );
            let active_t = ui.ctx().animate_bool_with_time(
                Id::unique(("ws_active", ws_id.0)),
                selected,
                0.12,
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
        0.10,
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

#[allow(clippy::too_many_arguments)]
fn show_tab_row(
    ui: &mut Ui,
    p: &Palette,
    tab: &core::TabState,
    is_active: bool,
    favicons: &mut FaviconCache,
    favicon_url: Option<&str>,
    anim: &mut SidebarAnimState,
    actions: &mut Vec<UiAction>,
) -> Rect {
    let row_width = ui.available_width();
    let (rect, row_resp) =
        ui.allocate_exact_size(Vec2::new(row_width, TAB_ROW_HEIGHT), Sense::click_and_drag());

    if row_resp.drag_started_by(egui::PointerButton::Primary) {
        anim.dragging_tab = Some(tab.id);
    }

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

    let icon_center = pos2((rect.left() + 16.0).round(), rect.center().y.round());
    let mute_icon_rect = Rect::from_center_size(icon_center, Vec2::splat(18.0));
    let can_toggle_mute = tab.protection.playing_audio || tab.protection.is_muted;
    let mute_resp = if can_toggle_mute {
        Some(ui.interact(
            mute_icon_rect,
            Id::unique(("tab_mute_btn", tab.id.0)),
            Sense::click(),
        ))
    } else {
        None
    };

    let hovered = row_resp.hovered()
        || close_resp.hovered()
        || mute_resp.as_ref().is_some_and(egui::Response::hovered);
    let hover_t = ui.ctx().animate_bool_with_time(
        Id::unique(("tab_hover", tab.id.0)),
        hovered && !is_active,
        0.10,
    );
    let active_t = ui.ctx().animate_bool_with_time(
        Id::unique(("tab_active", tab.id.0)),
        is_active,
        0.12,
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

    if is_discarded {
        icons::paint(ui, icon_center, IconKind::Moon, p.text_discarded);
    } else if tab.protection.is_muted {
        icons::paint(ui, icon_center, IconKind::VolumeOff, p.text_secondary);
    } else if tab.protection.playing_audio {
        icons::paint(ui, icon_center, IconKind::Volume2, p.accent);
    } else if tab.protection.is_loading {
        icons::paint(ui, icon_center, IconKind::Loader, p.accent);
    } else if !tab.url.is_empty() && parse_internal_url(&tab.url).is_none() {
        let host = extract_host(&tab.url).unwrap_or_default();
        if let Some(tex) = favicons.get_or_fetch(ui.ctx(), &host, favicon_url) {
            let img_rect = Rect::from_center_size(icon_center, Vec2::splat(16.0));
            ui.painter().image(
                tex.id(),
                img_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            icons::paint(ui, icon_center, IconKind::Globe, p.text_secondary);
        }
    } else {
        icons::paint(ui, icon_center, IconKind::Globe, p.text_secondary);
    }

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

    if mute_resp.is_some_and(|r| r.clicked()) {
        actions.push(UiAction::ToggleMuteTab(tab.id));
    } else if close_resp.clicked() {
        anim.closing_tabs.push(ClosingTabAnim {
            title: tab.title.clone(),
            started_at: Instant::now(),
        });
        actions.push(UiAction::CloseTab(tab.id));
    } else if row_resp.clicked() {
        actions.push(UiAction::ActivateTab(tab.id));
    } else if row_resp.secondary_clicked() {
        anim.tab_context_menu = Some(TabContextMenu {
            tab_id: tab.id,
            screen_pos: row_resp
                .interact_pointer_pos()
                .unwrap_or_else(|| rect.right_center()),
        });
    }

    rect
}

/// Clean ~140ms vertical shrink + alpha fade on tab close.
fn show_closing_tab_fade(ui: &mut Ui, p: &Palette, closing: &ClosingTabAnim) {
    let raw_t = (closing.started_at.elapsed().as_secs_f32() / 0.14).clamp(0.0, 1.0);
    let ease = ease_out_cubic(raw_t);
    let h = (TAB_ROW_HEIGHT * (1.0 - ease)).max(1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());

    let alpha = 1.0 - ease;
    let fill = lerp_color(Color32::TRANSPARENT, p.surface_hover, alpha);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(CHROME_RADIUS), fill);

    if h > 12.0 {
        let text_col = lerp_color(Color32::TRANSPARENT, p.text_secondary, alpha);
        ui.painter().text(
            pos2((rect.left() + 30.0).round(), rect.center().y.round()),
            Align2::LEFT_CENTER,
            &closing.title,
            FontId::proportional(13.0),
            text_col,
        );
    }
}

/// Standard three-dots (`⋮`) browser dropdown menu (~220px wide, 4px radius, 1px border).
fn show_browser_menu(
    ctx: &egui::Context,
    sidebar_rect: Rect,
    p: &Palette,
    menu_open: &mut bool,
    zoom_percent: i32,
    anim: &SidebarAnimState,
    actions: &mut Vec<UiAction>,
) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        *menu_open = false;
        return;
    }

    let fade = anim
        .menu_opened_at
        .map_or(1.0, |t| (t.elapsed().as_secs_f32() / 0.10).clamp(0.0, 1.0));
    let bg = lerp_color(Color32::TRANSPARENT, p.popover_bg, fade);
    let border = lerp_color(Color32::TRANSPARENT, p.border_contrast, fade);

    let pos = pos2(
        (sidebar_rect.right() - 8.0).round(),
        (sidebar_rect.top() + SIDEBAR_PADDING + NAV_ROW_HEIGHT + 4.0).round(),
    );

    let area_resp = Area::new(Id::unique("three_dots_browser_menu"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .pivot(Align2::RIGHT_TOP)
        .show(ctx, |ui| {
            Frame::new()
                .fill(bg)
                .stroke(Stroke::new(1.0, border))
                .corner_radius(CornerRadius::same(CHROME_RADIUS))
                .inner_margin(Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(216.0);

                    if menu_row(ui, p, "New Tab", "Ctrl+T").clicked() {
                        actions.push(UiAction::NewTab);
                        *menu_open = false;
                    }
                    if menu_row(ui, p, "Reopen Closed Tab", "Ctrl+Shift+T").clicked() {
                        actions.push(UiAction::ReopenClosedTab);
                        *menu_open = false;
                    }

                    menu_separator(ui, p);

                    if menu_row(ui, p, "Bookmarks", "Ctrl+Shift+O").clicked() {
                        actions.push(UiAction::OpenInternal {
                            url: "browser://bookmarks",
                            title: "Bookmarks",
                        });
                        *menu_open = false;
                    }
                    if menu_row(ui, p, "History", "Ctrl+H").clicked() {
                        actions.push(UiAction::OpenInternal {
                            url: "browser://history",
                            title: "History",
                        });
                        *menu_open = false;
                    }
                    if menu_row(ui, p, "Downloads", "Ctrl+J").clicked() {
                        actions.push(UiAction::OpenInternal {
                            url: "browser://downloads",
                            title: "Downloads",
                        });
                        *menu_open = false;
                    }
                    if menu_row(ui, p, "Tab Discards", "browser://discards").clicked() {
                        actions.push(UiAction::OpenInternal {
                            url: "browser://discards",
                            title: "Tab Discards",
                        });
                        *menu_open = false;
                    }

                    menu_separator(ui, p);

                    if menu_row(ui, p, "Find in Page", "Ctrl+F").clicked() {
                        actions.push(UiAction::OpenFind);
                        *menu_open = false;
                    }

                    // Inline Zoom row: - / 100% / +
                    ui.horizontal(|ui| {
                        ui.set_height(26.0);
                        ui.add_space(8.0);
                        ui.label(RichText::new("Zoom").size(12.0).color(p.text_primary));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if zoom_mini_btn(ui, p, "+").clicked() {
                                actions.push(UiAction::ZoomIn);
                            }
                            if zoom_mini_btn(ui, p, &format!("{zoom_percent}%")).clicked() {
                                actions.push(UiAction::ZoomReset);
                            }
                            if zoom_mini_btn(ui, p, "-").clicked() {
                                actions.push(UiAction::ZoomOut);
                            }
                        });
                    });

                    if menu_row(ui, p, "Fullscreen", "F11").clicked() {
                        actions.push(UiAction::ToggleFullscreen);
                        *menu_open = false;
                    }

                    menu_separator(ui, p);

                    if menu_row(ui, p, "Settings", "Ctrl+,").clicked() {
                        actions.push(UiAction::OpenInternal {
                            url: "browser://settings",
                            title: "Settings",
                        });
                        *menu_open = false;
                    }
                    if menu_row(ui, p, "Quit", "").clicked() {
                        actions.push(UiAction::Quit);
                        *menu_open = false;
                    }
                });
        });

    let clicked_outside = ctx.input(|i| {
        i.pointer.primary_clicked()
            && i.pointer.interact_pos().is_some_and(|pt| {
                !area_resp.response.rect.contains(pt)
                    && pt.y > sidebar_rect.top() + SIDEBAR_PADDING + NAV_ROW_HEIGHT
            })
    });
    if clicked_outside {
        *menu_open = false;
    }
}

fn menu_row(ui: &mut Ui, p: &Palette, label: &str, shortcut: &str) -> egui::Response {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
    let hover_t = ui.ctx().animate_bool_with_time(
        Id::unique(("bmenu_hover", label)),
        resp.hovered(),
        0.09,
    );
    if hover_t > 0.01 {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(CHROME_RADIUS),
            lerp_color(Color32::TRANSPARENT, p.surface_hover, hover_t),
        );
    }
    ui.painter().text(
        pos2((rect.left() + 8.0).round(), rect.center().y.round()),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        p.text_primary,
    );
    if !shortcut.is_empty() {
        ui.painter().text(
            pos2((rect.right() - 8.0).round(), rect.center().y.round()),
            Align2::RIGHT_CENTER,
            shortcut,
            FontId::monospace(10.5),
            p.text_secondary,
        );
    }
    resp
}

fn zoom_mini_btn(ui: &mut Ui, p: &Palette, label: &str) -> egui::Response {
    ui.add(
        Button::new(RichText::new(label).size(11.0).monospace().color(p.text_primary))
            .fill(p.surface_elevated)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(CHROME_RADIUS))
            .min_size(Vec2::new(24.0, 22.0)),
    )
}

fn menu_separator(ui: &mut Ui, p: &Palette) {
    ui.add_space(4.0);
    draw_hairline(ui, p);
    ui.add_space(4.0);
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
        0.10,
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
        0.10,
    );
    let active_t = ui.ctx().animate_bool_with_time(
        Id::unique(("compact_active", &id_salt)),
        is_active,
        0.12,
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

fn show_tab_context_menu(
    ctx: &egui::Context,
    state: &BrowserState,
    p: &Palette,
    menu: &TabContextMenu,
    slot: &mut Option<TabContextMenu>,
    actions: &mut Vec<UiAction>,
) {
    let Some(tab) = state.tab(menu.tab_id) else {
        *slot = None;
        return;
    };

    let screen = ctx.content_rect();
    let menu_w = 196.0;
    let menu_pos = pos2(
        menu.screen_pos.x.min((screen.right() - menu_w - 8.0).max(8.0)),
        menu.screen_pos.y.min((screen.bottom() - 200.0).max(8.0)),
    );

    let is_pinned = state.is_pinned_essential(tab.id);
    let is_protected = tab.protection.is_user_protected;
    let is_muted = tab.protection.is_muted;
    let is_discarded = tab.is_discarded();

    let area_resp = Area::new(Id::unique("tab_row_context_menu"))
        .order(Order::Foreground)
        .fixed_pos(menu_pos)
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.surface_elevated)
                .stroke(Stroke::new(1.0, p.border_contrast))
                .corner_radius(CornerRadius::same(CHROME_RADIUS))
                .inner_margin(Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(menu_w);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);

                    let pin_label = if is_pinned {
                        "Unpin from Essentials"
                    } else {
                        "Pin to Essentials"
                    };
                    if menu_row(ui, p, pin_label, "").clicked() {
                        if is_pinned {
                            actions.push(UiAction::UnpinEssential(tab.id));
                        } else {
                            actions.push(UiAction::PinEssential(tab.id));
                        }
                        *slot = None;
                    }

                    if menu_row(ui, p, "Duplicate tab", "").clicked() {
                        actions.push(UiAction::DuplicateTab(tab.id));
                        *slot = None;
                    }

                    let prot_label = if is_protected {
                        "Unprotect"
                    } else {
                        "Protect from discard"
                    };
                    if menu_row(ui, p, prot_label, "").clicked() {
                        actions.push(UiAction::ToggleTabProtect(tab.id));
                        *slot = None;
                    }

                    let mute_label = if is_muted { "Unmute tab" } else { "Mute tab" };
                    if menu_row(ui, p, mute_label, "").clicked() {
                        actions.push(UiAction::ToggleMuteTab(tab.id));
                        *slot = None;
                    }

                    menu_separator(ui, p);

                    if !is_discarded && menu_row(ui, p, "Discard now", "").clicked() {
                        actions.push(UiAction::DiscardTab(tab.id));
                        *slot = None;
                    }
                    if menu_row(ui, p, "Close tab", "").clicked() {
                        actions.push(UiAction::CloseTab(tab.id));
                        *slot = None;
                    }
                });
        });

    let clicked_outside = ctx.input(|i| {
        i.pointer.primary_clicked()
            && i.pointer
                .interact_pos()
                .is_some_and(|pt| !area_resp.response.rect.contains(pt))
    });
    if clicked_outside || ctx.input(|i| i.key_pressed(Key::Escape)) {
        *slot = None;
    }
}
