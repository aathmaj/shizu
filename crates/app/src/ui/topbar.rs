//! Brave Origin-inspired horizontal top tab strip + navigation toolbar (`TabLayout::HorizontalTopBar`).

use std::collections::HashMap;
use std::time::Instant;

use adblock_engine::{extract_host, AdblockEngine};
use core::{BrowserState, TabId, TabLifecycle};
use egui::{
    pos2, Align, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Rect, ScrollArea,
    Sense, Stroke, Ui, Vec2,
};

use crate::autocomplete::OmniboxState;
use crate::config::{TabLayout, UiConfig};
use crate::favicons::FaviconCache;
use crate::storage::{Bookmark, DownloadEntry, DownloadState, HistoryEntry};
use crate::theme::{
    lerp_color, Palette, CHROME_RADIUS, NAV_TOOLBAR_HEIGHT, SIDEBAR_PADDING, SPACING_ITEM,
    TAB_ROW_HEIGHT, TAB_STRIP_HEIGHT, URL_PILL_HEIGHT,
};
use crate::ui::icons::{self, IconKind};
use crate::ui::internal_pages::parse_internal_url;
use crate::ui::sidebar::{
    internal_tab_icon, morphing_menu_button, nav_icon_button, nav_icon_button_colored,
    reload_icon_button, show_browser_menu, show_tab_context_menu, show_window_controls,
};
use crate::ui::url_bar::{show_bookmarks_bar, show_url_bar};
use crate::ui::{ClosingTabAnim, SidebarAnimState, TabContextMenu, UiAction};

/// Renders the horizontal top tab strip, navigation toolbar, and optional Bookmarks Bar.
#[allow(clippy::too_many_arguments)]
pub fn show_topbar(
    ui: &mut Ui,
    state: &BrowserState,
    config: &UiConfig,
    adblock: &AdblockEngine,
    favicons: &mut FaviconCache,
    favicon_urls: &HashMap<TabId, String>,
    bookmarks: &[Bookmark],
    history: &[HistoryEntry],
    downloads: &[DownloadEntry],
    url_draft: &mut String,
    focus_url: &mut bool,
    omnibox: &mut OmniboxState,
    menu_open: &mut bool,
    zoom_percent: i32,
    anim: &mut SidebarAnimState,
    actions: &mut Vec<UiAction>,
) {
    let p = Palette::for_ctx(ui.ctx(), config);
    let pad = if config.compact_mode { 6 } else { SIDEBAR_PADDING as i8 };
    let show_horiz_strip = config.tab_layout == TabLayout::HorizontalTopBar;
    let bar_bg = if show_horiz_strip {
        p.sidebar_bg
    } else if ui.ctx().data(|d| {
        d.get_temp::<std::sync::Arc<crate::fx_theme::FxTheme>>(Id::unique("active_fx_theme"))
            .is_some()
    }) {
        p.sidebar_bg
    } else {
        p.sidebar_bg
    };

    let frame = Frame::new()
        .fill(bar_bg)
        .inner_margin(Margin {
            left: pad,
            right: pad,
            top: 8,
            bottom: if show_horiz_strip { 4 } else { 0 },
        })
        .outer_margin(Margin::ZERO)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::ZERO);

    let panel_resp = egui::Panel::top(Id::unique("horizontal_topbar"))
        .resizable(false)
        .show_separator_line(false)
        .frame(frame)
        .show(ui, |ui| {
            let is_fullscreen = ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));

            // 1. Sleek centered-pill navigation toolbar (matching reference topbar)
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), NAV_TOOLBAR_HEIGHT),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let row_rect = ui.max_rect();

                    // Sidebar toggle button inside a soft circular pill (matches reference left icon)
                    let (sb_rect, sb_resp) =
                        ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                    let sb_bg = if sb_resp.hovered() {
                        p.surface_active
                    } else {
                        p.surface_elevated
                    };
                    ui.painter()
                        .circle_filled(sb_rect.center(), 14.0, sb_bg);
                    icons::paint_sized(
                        ui.painter(),
                        sb_rect.center(),
                        IconKind::SidebarLeft,
                        15.0,
                        if sb_resp.hovered() {
                            p.text_primary
                        } else {
                            p.text_secondary
                        },
                    );
                    let sb_tip = if config.tab_layout == TabLayout::TopbarWithVerticalTabs {
                        "Collapse / expand vertical tabs"
                    } else {
                        "Switch to vertical sidebar"
                    };
                    if sb_resp.on_hover_text(sb_tip).clicked() {
                        if config.tab_layout == TabLayout::TopbarWithVerticalTabs {
                            actions.push(UiAction::ToggleSidebar);
                        } else {
                            actions.push(UiAction::ToggleTabLayout);
                        }
                    }

                    if nav_icon_button(ui, &p, "top_back", "Back (Alt+Left)", IconKind::ArrowLeft)
                        .clicked()
                    {
                        actions.push(UiAction::Back);
                    }
                    if nav_icon_button(ui, &p, "top_fwd", "Forward (Alt+Right)", IconKind::ArrowRight)
                        .clicked()
                    {
                        actions.push(UiAction::Forward);
                    }
                    let active_loading = state
                        .active_tab_id()
                        .and_then(|id| state.tab(id))
                        .is_some_and(|t| t.protection.is_loading);
                    if reload_icon_button(ui, &p, "top_reload", active_loading).clicked() {
                        actions.push(UiAction::Reload);
                    }
                    if config.show_home_button
                        && nav_icon_button(ui, &p, "top_home", "Home", IconKind::Globe).clicked()
                    {
                        let target = if config.startup_url.trim().is_empty() {
                            String::new()
                        } else {
                            config.startup_url.clone()
                        };
                        actions.push(UiAction::NavigateUrl(target));
                    }

                    // Center the rounded URL pill strictly on the window's horizontal center.
                    let active_dl = downloads.iter().any(|d| d.state == DownloadState::InProgress);
                    let pinned_exts: Vec<&str> = config
                        .pinned_extensions
                        .iter()
                        .filter(|ep| {
                            config.unpacked_extensions.contains(*ep)
                                && !config.disabled_extensions.contains(*ep)
                        })
                        .map(String::as_str)
                        .collect();
                    let ext_reserve = 30.0 + (pinned_exts.len() as f32) * 26.0;
                    let right_reserve = if is_fullscreen { 66.0 } else { 154.0 } + ext_reserve;
                    let left_end = ui.cursor().left();
                    let right_start = (row_rect.right() - right_reserve).max(left_end + 8.0);
                    let max_url_w = (right_start - left_end - 16.0).max(160.0);
                    let url_w = if config.wide_address_bar {
                        max_url_w
                    } else {
                        max_url_w.min(620.0)
                    };
                    let desired_left = (row_rect.center().x - url_w * 0.5).round();
                    let clamped_left = desired_left
                        .max(left_end + 8.0)
                        .min((right_start - url_w - 8.0).max(left_end + 8.0));
                    let lead_gap = (clamped_left - left_end).max(0.0);
                    if lead_gap > 4.0 {
                        let drag_rect = Rect::from_min_size(
                            pos2(left_end, row_rect.top()),
                            Vec2::new(lead_gap, row_rect.height()),
                        );
                        let drag_resp = ui.interact(
                            drag_rect,
                            Id::unique("topbar_nav_drag_l"),
                            Sense::click_and_drag(),
                        );
                        if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                            actions.push(UiAction::DragWindow);
                        }
                        if drag_resp.double_clicked() {
                            actions.push(UiAction::ToggleMaximizeWindow);
                        }
                        ui.add_space(lead_gap);
                    }

                    ui.allocate_ui(Vec2::new(url_w, URL_PILL_HEIGHT), |ui| {
                        show_url_bar(
                            ui,
                            state,
                            config,
                            adblock,
                            bookmarks,
                            history,
                            &p,
                            url_draft,
                            focus_url,
                            omnibox,
                            anim,
                            actions,
                        );
                    });

                    // Trailing drag gap between URL pill and right controls
                    let trail_left = ui.cursor().left();
                    let trail_right = (row_rect.right() - right_reserve).max(trail_left);
                    if trail_right > trail_left + 4.0 {
                        let drag_rect = Rect::from_min_max(
                            pos2(trail_left, row_rect.top()),
                            pos2(trail_right, row_rect.bottom()),
                        );
                        let drag_resp = ui.interact(
                            drag_rect,
                            Id::unique("topbar_nav_drag_r"),
                            Sense::click_and_drag(),
                        );
                        if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                            actions.push(UiAction::DragWindow);
                        }
                        if drag_resp.double_clicked() {
                            actions.push(UiAction::ToggleMaximizeWindow);
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if !is_fullscreen {
                            show_window_controls(ui, &p, actions);
                            ui.add_space(4.0);
                        }
                        if morphing_menu_button(ui, &p, "top_browser_menu", *menu_open).clicked() {
                            *menu_open = !*menu_open;
                            if *menu_open {
                                anim.menu_opened_at = Some(Instant::now());
                            }
                        }
                        let dl_btn = nav_icon_button_colored(
                            ui,
                            &p,
                            "top_dl_active",
                            if active_dl {
                                "Downloads (in progress)"
                            } else {
                                "Downloads (Ctrl+J for full view)"
                            },
                            IconKind::Download,
                            active_dl || anim.downloads_popover_open,
                        );
                        if dl_btn.clicked() {
                            anim.downloads_popover_open = !anim.downloads_popover_open;
                            if anim.downloads_popover_open {
                                anim.extensions_popover_open = false;
                                anim.extensions_menu_for = None;
                                *menu_open = false;
                            }
                        }
                        anim.downloads_popover_anchor = Some(dl_btn.rect);
                        let ext_btn = nav_icon_button_colored(
                            ui,
                            &p,
                            "top_extensions_btn",
                            "Extensions",
                            IconKind::PuzzlePiece,
                            anim.extensions_popover_open,
                        );
                        if ext_btn.clicked() {
                            anim.extensions_popover_open = !anim.extensions_popover_open;
                            anim.extensions_menu_for = None;
                            if anim.extensions_popover_open {
                                *menu_open = false;
                            }
                        }
                        anim.extensions_popover_anchor = Some(ext_btn.rect);
                        // Render pinned enabled extension badges
                        for ext_path in pinned_exts.iter().rev() {
                            let info = crate::config::read_extension_manifest(ext_path);
                            let initial = info
                                .name
                                .chars()
                                .next()
                                .unwrap_or('E')
                                .to_ascii_uppercase()
                                .to_string();
                            let badge_col = extension_badge_color(&info.name);
                            let (br, bresp) =
                                ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                            if bresp.hovered() {
                                ui.painter().rect_filled(
                                    br,
                                    CornerRadius::same(6),
                                    p.surface_hover,
                                );
                            }
                            let dot = Rect::from_center_size(br.center(), Vec2::splat(17.0));
                            ui.painter().rect_filled(dot, CornerRadius::same(4), badge_col);
                            ui.painter().text(
                                dot.center(),
                                egui::Align2::CENTER_CENTER,
                                initial,
                                egui::FontId::proportional(10.0),
                                Color32::WHITE,
                            );
                            if bresp.on_hover_text(&info.name).clicked() {
                                anim.extensions_popover_open = true;
                                anim.extensions_menu_for = None;
                            }
                        }
                    });
                },
            );

            let ext_fade = ui.ctx().animate_bool_with_time(
                Id::unique("ext_pop_fade"),
                anim.extensions_popover_open,
                0.13,
            );
            if anim.extensions_popover_open || ext_fade > 0.01 {
                show_extensions_popover(ui, state, config, &p, anim, ext_fade, actions);
            }
            let dl_fade = ui.ctx().animate_bool_with_time(
                Id::unique("dl_pop_fade"),
                anim.downloads_popover_open,
                0.13,
            );
            if anim.downloads_popover_open || dl_fade > 0.01 {
                show_downloads_popover(ui, downloads, &p, anim, dl_fade, actions);
            }

            // 2. Slim horizontal tab strip below toolbar (only in HorizontalTopBar mode)
            if show_horiz_strip {
                ui.add_space(4.0);
                show_horizontal_tab_strip(ui, state, &p, favicons, favicon_urls, anim, actions);
            }

            // 3. Optional Bookmarks Bar
            let is_new_tab = state
                .active_tab_id()
                .and_then(|id| state.tab(id))
                .is_some_and(|t| t.url.is_empty());
            if config.is_bookmarks_bar_visible(is_new_tab) {
                ui.add_space(4.0);
                show_bookmarks_bar(ui, bookmarks, favicons, &p, anim, actions);
            }
        });

    if *menu_open {
        let r = panel_resp.response.rect;
        let anchor = Rect::from_min_max(
            pos2((r.right() - 236.0).max(r.left() + 8.0), r.top() + 4.0),
            pos2(r.right(), r.top() + 4.0),
        );
        show_browser_menu(
            ui.ctx(),
            anchor,
            config.tab_layout,
            &p,
            menu_open,
            zoom_percent,
            anim,
            actions,
        );
    }

    if let Some(ctx_menu) = anim.tab_context_menu.clone() {
        show_tab_context_menu(
            ui.ctx(),
            state,
            &p,
            &ctx_menu,
            anim,
            actions,
        );
    }
}

fn show_horizontal_tab_strip(
    ui: &mut Ui,
    state: &BrowserState,
    p: &Palette,
    favicons: &mut FaviconCache,
    favicon_urls: &HashMap<TabId, String>,
    anim: &mut SidebarAnimState,
    actions: &mut Vec<UiAction>,
) {
    let ws = state.active_workspace();
    let active_tab = ws.active_tab;
    let tab_count = ws.tab_ids.len().max(1) as f32;
    let avail_w = (ui.available_width() - 36.0).max(120.0);
    let tab_w = ((avail_w - SPACING_ITEM * tab_count) / tab_count).clamp(96.0, 200.0);

    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), TAB_STRIP_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = SPACING_ITEM;
            let row_rect = ui.max_rect();
            let drag_resp = ui.interact(
                row_rect,
                Id::unique("topbar_window_drag"),
                Sense::click_and_drag(),
            );
            if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                actions.push(UiAction::DragWindow);
            }
            if drag_resp.double_clicked() {
                actions.push(UiAction::ToggleMaximizeWindow);
            }
            ScrollArea::horizontal()
                .id_salt(Id::unique("horiz_tab_scroll"))
                .max_width(avail_w)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACING_ITEM;
                        let pointer_x = ui.input(|i| i.pointer.interact_pos().map(|pt| pt.x));
                        let mut drop_target: Option<(usize, f32, f32, f32)> = None;
                        let mut drag_from_idx: Option<usize> = None;

                        for (idx, &tab_id) in ws.tab_ids.iter().enumerate() {
                            if anim.dragging_tab == Some(tab_id) {
                                drag_from_idx = Some(idx);
                            }
                            let Some(tab) = state.tab(tab_id) else {
                                continue;
                            };
                            let is_active = active_tab == Some(tab_id);
                            let (rect, row_resp) = ui.allocate_exact_size(
                                Vec2::new(tab_w, TAB_ROW_HEIGHT),
                                Sense::click_and_drag(),
                            );
                            if row_resp.drag_started_by(egui::PointerButton::Primary) {
                                anim.dragging_tab = Some(tab.id);
                            }

                            let close_rect = Rect::from_center_size(
                                pos2((rect.right() - 14.0).round(), rect.center().y.round()),
                                Vec2::splat(18.0),
                            );
                            let close_resp = ui.interact(
                                close_rect,
                                Id::unique(("htab_close", tab.id.0)),
                                Sense::click(),
                            );

                            let hovered = row_resp.hovered() || close_resp.hovered();
                            let hover_t = ui.ctx().animate_bool_with_time(
                                Id::unique(("htab_hover", tab.id.0)),
                                hovered && !is_active,
                                0.10,
                            );
                            let active_t = ui.ctx().animate_bool_with_time(
                                Id::unique(("htab_active", tab.id.0)),
                                is_active,
                                0.12,
                            );
                            let bg = lerp_color(
                                lerp_color(Color32::TRANSPARENT, p.surface_hover, hover_t),
                                p.surface_active,
                                active_t,
                            );
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(CHROME_RADIUS), bg);

                            let icon_center = pos2((rect.left() + 14.0).round(), rect.center().y.round());
                            let is_discarded = tab.lifecycle == TabLifecycle::Discarded;
                            let fallback_icon = internal_tab_icon(&tab.url);
                            if is_discarded {
                                icons::paint_sized(ui.painter(), icon_center, fallback_icon, 14.0, p.text_discarded);
                            } else if tab.protection.is_muted {
                                icons::paint(ui, icon_center, IconKind::VolumeOff, p.text_secondary);
                            } else if tab.protection.playing_audio {
                                icons::paint(ui, icon_center, IconKind::Volume2, p.accent);
                            } else if tab.protection.is_loading {
                                icons::paint(ui, icon_center, IconKind::Loader, p.accent);
                            } else if tab.url.is_empty() {
                                if let Some(tex) = crate::ui::viewport::shizu_logo_texture(ui.ctx()) {
                                    ui.painter().image(
                                        tex.id(),
                                        Rect::from_center_size(icon_center, Vec2::splat(16.0)),
                                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                } else {
                                    icons::paint_sized(ui.painter(), icon_center, fallback_icon, 14.0, p.text_secondary);
                                }
                            } else if parse_internal_url(&tab.url).is_none() {
                                let host = extract_host(&tab.url).unwrap_or_default();
                                if let Some(tex) = favicons.get_or_fetch(
                                    ui.ctx(),
                                    &host,
                                    favicon_urls.get(&tab.id).map(String::as_str),
                                ) {
                                    ui.painter().image(
                                        tex.id(),
                                        Rect::from_center_size(icon_center, Vec2::splat(16.0)),
                                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                } else {
                                    icons::paint(ui, icon_center, fallback_icon, p.text_secondary);
                                }
                            } else {
                                icons::paint_sized(ui.painter(), icon_center, fallback_icon, 14.0, p.text_secondary);
                            }

                            let title_color = if is_discarded {
                                p.text_discarded
                            } else {
                                lerp_color(p.text_secondary, p.text_primary, active_t.max(hover_t * 0.6))
                            };
                            let title_left = rect.left() + 26.0;
                            let title_clip = Rect::from_min_size(
                                pos2(title_left, rect.top()),
                                Vec2::new((rect.width() - 50.0).max(20.0), rect.height()),
                            );
                            let galley = ui.painter().layout_no_wrap(
                                tab.title.clone(),
                                FontId::proportional(12.5),
                                title_color,
                            );
                            let title_pos = pos2(
                                title_left.round(),
                                (rect.center().y - galley.size().y * 0.5).round(),
                            );
                            ui.painter()
                                .with_clip_rect(title_clip)
                                .galley(title_pos, galley, title_color);

                            if hovered || is_active {
                                let x_col = if close_resp.hovered() {
                                    p.danger
                                } else {
                                    p.text_secondary
                                };
                                icons::paint(ui, close_rect.center(), IconKind::Close, x_col);
                            }

                            if close_resp.clicked() {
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
                                        .unwrap_or_else(|| rect.center_bottom()),
                                });
                            }

                            if anim.dragging_tab.is_some() {
                                if let Some(px) = pointer_x {
                                    if px >= rect.left() - SPACING_ITEM
                                        && px <= rect.right() + SPACING_ITEM
                                    {
                                        let (tidx, lx) = if px < rect.center().x {
                                            (idx, rect.left() - 2.0)
                                        } else {
                                            (idx + 1, rect.right() + 2.0)
                                        };
                                        drop_target = Some((tidx, lx, rect.top(), rect.bottom()));
                                    }
                                }
                            }
                        }

                        if let Some(drag_id) = anim.dragging_tab {
                            if let Some((target_idx, lx, top, bottom)) = drop_target {
                                ui.painter().line_segment(
                                    [pos2(lx.round(), top), pos2(lx.round(), bottom)],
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
                    });
                });

            if nav_icon_button(ui, p, "htab_new", "New Tab (Ctrl+T)", IconKind::Plus).clicked() {
                actions.push(UiAction::NewTab);
            }
        },
    );
}

pub(crate) fn extension_badge_color(name: &str) -> Color32 {
    const PALETTE: &[Color32] = &[
        Color32::from_rgb(0xC9, 0x3B, 0x3B),
        Color32::from_rgb(0x3B, 0x82, 0xF6),
        Color32::from_rgb(0x10, 0xB9, 0x81),
        Color32::from_rgb(0x8B, 0x5C, 0xF6),
        Color32::from_rgb(0xF5, 0x9E, 0x0B),
        Color32::from_rgb(0xEC, 0x48, 0x99),
        Color32::from_rgb(0x64, 0x74, 0x8B),
    ];
    let hash = name
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    PALETTE[hash % PALETTE.len()]
}

fn show_extensions_popover(
    ui: &mut Ui,
    state: &BrowserState,
    config: &UiConfig,
    p: &Palette,
    anim: &mut SidebarAnimState,
    fade: f32,
    actions: &mut Vec<UiAction>,
) {
    let anchor = anim
        .extensions_popover_anchor
        .unwrap_or_else(|| Rect::from_min_size(pos2(ui.ctx().content_rect().right() - 180.0, 40.0), Vec2::splat(24.0)));
    let pop_w = 296.0;
    let pop_x = (anchor.right() - pop_w)
        .max(12.0)
        .min((ui.ctx().content_rect().right() - pop_w - 12.0).max(12.0));
    let pop_y = anchor.bottom() + 6.0 + (1.0 - fade) * -6.0;

    let active_url = state
        .active_tab_id()
        .and_then(|id| state.tab(id))
        .map(|t| t.url.as_str())
        .unwrap_or("");

    let area_resp = egui::Area::new(Id::unique("extensions_toolbar_popover"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(pop_x.round(), pop_y.round()))
        .show(ui.ctx(), |ui| {
            ui.set_opacity(fade);
            Frame::new()
                .fill(p.surface_elevated)
                .stroke(Stroke::new(1.0, p.border_contrast))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::ZERO)
                .shadow(egui::Shadow {
                    offset: [0, 8],
                    blur: 20,
                    spread: 0,
                    color: Color32::from_black_alpha(110),
                })
                .show(ui, |ui| {
                    ui.set_width(pop_w);

                    // Header: "Extensions" + X close button
                    Frame::new()
                        .inner_margin(egui::Margin {
                            left: 16,
                            right: 12,
                            top: 12,
                            bottom: 8,
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Extensions")
                                        .size(16.0)
                                        .color(p.text_primary),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let (xr, xresp) =
                                        ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                                    if xresp.hovered() {
                                        ui.painter().rect_filled(
                                            xr,
                                            CornerRadius::same(6),
                                            p.surface_hover,
                                        );
                                    }
                                    crate::ui::icons::paint_sized(
                                        ui.painter(),
                                        xr.center(),
                                        IconKind::Close,
                                        14.0,
                                        if xresp.hovered() {
                                            p.text_primary
                                        } else {
                                            p.text_secondary
                                        },
                                    );
                                    if xresp.clicked() {
                                        anim.extensions_popover_open = false;
                                        anim.extensions_menu_for = None;
                                    }
                                });
                            });
                        });

                    // Extension access summary + list
                    let mut with_access = Vec::new();
                    let mut no_access = Vec::new();
                    for path in &config.unpacked_extensions {
                        let info = crate::config::read_extension_manifest(path);
                        if info.accesses_url(active_url) {
                            with_access.push((path.clone(), info));
                        } else {
                            no_access.push((path.clone(), info));
                        }
                    }

                    Frame::new()
                        .inner_margin(egui::Margin {
                            left: 16,
                            right: 12,
                            top: 2,
                            bottom: 10,
                        })
                        .show(ui, |ui| {
                            if config.unpacked_extensions.is_empty() {
                                ui.label(
                                    egui::RichText::new("No extensions installed")
                                        .size(13.0)
                                        .color(p.text_primary),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    egui::RichText::new(
                                        "Load unpacked Chromium extensions from Manage extensions.",
                                    )
                                    .size(12.0)
                                    .color(p.text_secondary),
                                );
                            } else {
                                if !with_access.is_empty() {
                                    ui.label(
                                        egui::RichText::new("Full access")
                                            .size(12.5)
                                            .color(p.text_primary),
                                    );
                                    ui.label(
                                        egui::RichText::new(
                                            "These extensions can see and change information on this site.",
                                        )
                                        .size(11.5)
                                        .color(p.text_secondary),
                                    );
                                    ui.add_space(6.0);
                                    for (path, info) in &with_access {
                                        show_extension_popover_row(ui, config, p, anim, path, info, actions);
                                    }
                                    if !no_access.is_empty() {
                                        ui.add_space(8.0);
                                    }
                                }
                                if !no_access.is_empty() {
                                    ui.label(
                                        egui::RichText::new("No access needed")
                                            .size(12.5)
                                            .color(p.text_primary),
                                    );
                                    ui.label(
                                        egui::RichText::new(
                                            "These extensions don't need to see and change information on this site.",
                                        )
                                        .size(11.5)
                                        .color(p.text_secondary),
                                    );
                                    ui.add_space(6.0);
                                    for (path, info) in &no_access {
                                        show_extension_popover_row(ui, config, p, anim, path, info, actions);
                                    }
                                }
                            }
                        });

                    // Hairline divider
                    let (sep, _) =
                        ui.allocate_exact_size(Vec2::new(pop_w, 1.0), Sense::hover());
                    ui.painter().line_segment(
                        [pos2(sep.left(), sep.center().y), pos2(sep.right(), sep.center().y)],
                        Stroke::new(1.0, p.border),
                    );

                    // Footer: "Manage extensions"
                    let (row_r, row_resp) =
                        ui.allocate_exact_size(Vec2::new(pop_w, 40.0), Sense::click());
                    if row_resp.hovered() {
                        ui.painter().rect_filled(
                            row_r,
                            CornerRadius {
                                nw: 0,
                                ne: 0,
                                sw: 12,
                                se: 12,
                            },
                            p.surface_hover,
                        );
                    }
                    crate::ui::icons::paint_sized(
                        ui.painter(),
                        pos2(row_r.left() + 24.0, row_r.center().y),
                        IconKind::Gear,
                        15.0,
                        p.text_secondary,
                    );
                    ui.painter().text(
                        pos2(row_r.left() + 44.0, row_r.center().y),
                        egui::Align2::LEFT_CENTER,
                        "Manage extensions",
                        egui::FontId::proportional(13.0),
                        p.text_primary,
                    );
                    if row_resp.clicked() {
                        anim.extensions_popover_open = false;
                        anim.extensions_menu_for = None;
                        actions.push(UiAction::OpenInternal {
                            url: "browser://extensions",
                            title: "Extensions",
                        });
                    }
                });
        });

    // Dismiss on outside click or Escape
    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let outside_click = ui.input(|i| i.pointer.primary_clicked())
        && !area_resp.response.rect.contains(
            ui.input(|i| i.pointer.interact_pos())
                .unwrap_or(pos2(-999.0, -999.0)),
        )
        && !anchor.contains(
            ui.input(|i| i.pointer.interact_pos())
                .unwrap_or(pos2(-999.0, -999.0)),
        );
    if esc || outside_click {
        anim.extensions_popover_open = false;
        anim.extensions_menu_for = None;
    }
}

fn show_extension_popover_row(
    ui: &mut Ui,
    config: &UiConfig,
    p: &Palette,
    anim: &mut SidebarAnimState,
    path: &str,
    info: &crate::config::ExtensionManifestInfo,
    actions: &mut Vec<UiAction>,
) {
    let is_pinned = config.pinned_extensions.iter().any(|ep| ep == path);
    let is_disabled = config.disabled_extensions.iter().any(|ep| ep == path);
    let menu_open = anim.extensions_menu_for.as_deref() == Some(path);

    let (row_r, row_resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
    if row_resp.hovered() {
        ui.painter()
            .rect_filled(row_r, CornerRadius::same(7), p.surface_hover);
    }

    // Extension monogram icon
    let badge_r = Rect::from_center_size(
        pos2(row_r.left() + 12.0, row_r.center().y),
        Vec2::splat(20.0),
    );
    let badge_col = if is_disabled {
        p.text_discarded
    } else {
        extension_badge_color(&info.name)
    };
    ui.painter()
        .rect_filled(badge_r, CornerRadius::same(5), badge_col);
    let initial = info
        .name
        .chars()
        .next()
        .unwrap_or('E')
        .to_ascii_uppercase()
        .to_string();
    ui.painter().text(
        badge_r.center(),
        egui::Align2::CENTER_CENTER,
        initial,
        egui::FontId::proportional(11.0),
        Color32::WHITE,
    );

    // Name (truncated cleanly)
    let mut display_name = info.name.clone();
    if display_name.chars().count() > 22 {
        display_name = format!(
            "{}...",
            display_name.chars().take(19).collect::<String>()
        );
    }
    let name_col = if is_disabled {
        p.text_discarded
    } else {
        p.text_primary
    };
    ui.painter().text(
        pos2(badge_r.right() + 10.0, row_r.center().y),
        egui::Align2::LEFT_CENTER,
        display_name,
        egui::FontId::proportional(13.0),
        name_col,
    );

    // Pin button & overflow menu button on right
    let more_r = Rect::from_center_size(
        pos2(row_r.right() - 12.0, row_r.center().y),
        Vec2::splat(24.0),
    );
    let pin_r = Rect::from_center_size(
        pos2(more_r.left() - 16.0, row_r.center().y),
        Vec2::splat(24.0),
    );
    let pin_resp = ui.interact(pin_r, Id::unique(("ext_pin", path)), Sense::click());
    if pin_resp.hovered() {
        ui.painter()
            .rect_filled(pin_r, CornerRadius::same(5), p.surface_active);
    }
    crate::ui::icons::paint_sized(
        ui.painter(),
        pin_r.center(),
        if is_pinned {
            IconKind::PushPinSlash
        } else {
            IconKind::PushPin
        },
        14.0,
        if is_pinned {
            p.accent
        } else if pin_resp.hovered() {
            p.text_primary
        } else {
            p.text_secondary
        },
    );
    if pin_resp
        .on_hover_text(if is_pinned { "Unpin" } else { "Pin to toolbar" })
        .clicked()
    {
        actions.push(UiAction::TogglePinExtension(path.to_owned()));
    }

    let more_resp = ui.interact(more_r, Id::unique(("ext_more", path)), Sense::click());
    if more_resp.hovered() || menu_open {
        ui.painter()
            .rect_filled(more_r, CornerRadius::same(5), p.surface_active);
    }
    crate::ui::icons::paint_sized(
        ui.painter(),
        more_r.center(),
        IconKind::DotsVertical,
        14.0,
        if more_resp.hovered() || menu_open {
            p.text_primary
        } else {
            p.text_secondary
        },
    );
    if more_resp.on_hover_text("More options").clicked() {
        anim.extensions_menu_for = if menu_open {
            None
        } else {
            Some(path.to_owned())
        };
    }

    // Inline expanded options strip when overflow menu is open
    if menu_open {
        ui.horizontal(|ui| {
            ui.add_space(30.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            let toggle_label = if is_disabled { "Enable" } else { "Disable" };
            if ui
                .small_button(egui::RichText::new(toggle_label).size(11.5))
                .clicked()
            {
                actions.push(UiAction::ToggleEnableExtension(path.to_owned()));
                anim.extensions_menu_for = None;
            }
            if ui
                .small_button(egui::RichText::new("Folder").size(11.5))
                .clicked()
            {
                actions.push(UiAction::OpenDownloadFolder(std::path::PathBuf::from(path)));
                anim.extensions_menu_for = None;
            }
            if ui
                .small_button(egui::RichText::new("Remove").size(11.5).color(p.danger))
                .clicked()
            {
                actions.push(UiAction::RemoveUnpackedExtension(path.to_owned()));
                anim.extensions_menu_for = None;
            }
        });
        ui.add_space(4.0);
    }
}

fn show_downloads_popover(
    ui: &mut Ui,
    downloads: &[DownloadEntry],
    p: &Palette,
    anim: &mut SidebarAnimState,
    fade: f32,
    actions: &mut Vec<UiAction>,
) {
    let anchor = anim.downloads_popover_anchor.unwrap_or_else(|| {
        Rect::from_min_size(
            pos2(ui.ctx().content_rect().right() - 150.0, 40.0),
            Vec2::splat(24.0),
        )
    });
    let pop_w = 320.0;
    let pop_x = (anchor.right() - pop_w)
        .max(12.0)
        .min((ui.ctx().content_rect().right() - pop_w - 12.0).max(12.0));
    let pop_y = anchor.bottom() + 6.0 + (1.0 - fade) * -6.0;

    let area_resp = egui::Area::new(Id::unique("downloads_toolbar_popover"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(pop_x.round(), pop_y.round()))
        .show(ui.ctx(), |ui| {
            ui.set_opacity(fade);
            Frame::new()
                .fill(p.popover_bg)
                .stroke(Stroke::new(1.0, p.border_contrast))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(egui::Margin::ZERO)
                .shadow(egui::Shadow {
                    offset: [0, 8],
                    blur: 22,
                    spread: 0,
                    color: Color32::from_black_alpha(115),
                })
                .show(ui, |ui| {
                    ui.set_width(pop_w);

                    // Recent downloads list (up to 5)
                    Frame::new()
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            if downloads.is_empty() {
                                ui.horizontal(|ui| {
                                    ui.add_space(4.0);
                                    let (ir, _) =
                                        ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                                    crate::ui::icons::paint_sized(
                                        ui.painter(),
                                        ir.center(),
                                        IconKind::Download,
                                        16.0,
                                        p.text_discarded,
                                    );
                                    ui.add_space(8.0);
                                    ui.label(
                                        egui::RichText::new("No recent downloads")
                                            .size(13.0)
                                            .color(p.text_secondary),
                                    );
                                });
                            } else {
                                for (idx, dl) in downloads.iter().take(5).enumerate() {
                                    if idx > 0 {
                                        ui.add_space(6.0);
                                    }
                                    let is_deleted = dl.is_deleted();
                                    let file_exists =
                                        dl.state == DownloadState::Completed && !is_deleted;
                                    let (row_r, row_resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 44.0),
                                        Sense::click(),
                                    );
                                    if row_resp.hovered() && file_exists {
                                        ui.painter().rect_filled(
                                            row_r,
                                            CornerRadius::same(8),
                                            p.surface_hover,
                                        );
                                    }

                                    // Left file icon badge
                                    let badge_r = Rect::from_center_size(
                                        pos2(row_r.left() + 18.0, row_r.center().y),
                                        Vec2::splat(30.0),
                                    );
                                    ui.painter().rect_filled(
                                        badge_r,
                                        CornerRadius::same(7),
                                        p.surface_elevated,
                                    );
                                    crate::ui::icons::paint_sized(
                                        ui.painter(),
                                        badge_r.center(),
                                        IconKind::File,
                                        17.0,
                                        if file_exists {
                                            p.accent
                                        } else {
                                            p.text_discarded
                                        },
                                    );

                                    // Right folder icon button (when file exists)
                                    let folder_r = Rect::from_center_size(
                                        pos2(row_r.right() - 16.0, row_r.center().y),
                                        Vec2::splat(26.0),
                                    );
                                    let mut folder_clicked = false;
                                    if file_exists {
                                        let fresp = ui.interact(
                                            folder_r,
                                            Id::unique(("dl_pop_dir", dl.id)),
                                            Sense::click(),
                                        );
                                        if fresp.hovered() {
                                            ui.painter().rect_filled(
                                                folder_r,
                                                CornerRadius::same(6),
                                                p.surface_active,
                                            );
                                        }
                                        crate::ui::icons::paint_sized(
                                            ui.painter(),
                                            folder_r.center(),
                                            IconKind::Folder,
                                            15.0,
                                            if fresp.hovered() {
                                                p.text_primary
                                            } else {
                                                p.text_secondary
                                            },
                                        );
                                        if fresp.on_hover_text("Show in folder").clicked() {
                                            actions.push(UiAction::OpenDownloadFolder(
                                                dl.path.clone(),
                                            ));
                                            folder_clicked = true;
                                            anim.downloads_popover_open = false;
                                        }
                                    }

                                    // Filename + status subtitle
                                    let text_left = badge_r.right() + 12.0;
                                    let mut short_name = dl.filename.clone();
                                    if short_name.chars().count() > 28 {
                                        short_name = format!(
                                            "{}...",
                                            short_name.chars().take(25).collect::<String>()
                                        );
                                    }
                                    ui.painter().text(
                                        pos2(text_left, row_r.top() + 13.0),
                                        egui::Align2::LEFT_CENTER,
                                        short_name,
                                        egui::FontId::proportional(13.0),
                                        if is_deleted || dl.state == DownloadState::Canceled {
                                            p.text_discarded
                                        } else {
                                            p.text_primary
                                        },
                                    );
                                    let size_mb = dl.total_bytes.max(dl.received_bytes) as f64
                                        / (1024.0 * 1024.0);
                                    let size_str = if size_mb >= 0.1 {
                                        format!("{size_mb:.1} MB")
                                    } else {
                                        format!(
                                            "{} KB",
                                            (dl.total_bytes.max(dl.received_bytes) / 1024).max(1)
                                        )
                                    };
                                    let status = match dl.state {
                                        DownloadState::Completed if is_deleted => {
                                            "Deleted".to_owned()
                                        }
                                        DownloadState::Completed => {
                                            format!("Completed — {size_str}")
                                        }
                                        DownloadState::Canceled => "Canceled".to_owned(),
                                        DownloadState::InProgress if dl.is_paused => {
                                            format!("Paused — {:.0}%", dl.percent())
                                        }
                                        DownloadState::InProgress => {
                                            format!("Downloading — {:.0}%", dl.percent())
                                        }
                                    };
                                    ui.painter().text(
                                        pos2(text_left, row_r.top() + 31.0),
                                        egui::Align2::LEFT_CENTER,
                                        status,
                                        egui::FontId::proportional(11.5),
                                        p.text_secondary,
                                    );

                                    if row_resp.clicked() && !folder_clicked && file_exists {
                                        actions.push(UiAction::OpenDownloadFile(dl.path.clone()));
                                        anim.downloads_popover_open = false;
                                    }
                                }
                            }
                        });

                    // Hairline divider
                    let (sep, _) =
                        ui.allocate_exact_size(Vec2::new(pop_w, 1.0), Sense::hover());
                    ui.painter().line_segment(
                        [pos2(sep.left() + 14.0, sep.center().y), pos2(sep.right() - 14.0, sep.center().y)],
                        Stroke::new(1.0, p.border),
                    );

                    // Footer: "Show all downloads"
                    let (foot_r, foot_resp) =
                        ui.allocate_exact_size(Vec2::new(pop_w, 42.0), Sense::click());
                    if foot_resp.hovered() {
                        ui.painter().rect_filled(
                            foot_r,
                            CornerRadius {
                                nw: 0,
                                ne: 0,
                                sw: 14,
                                se: 14,
                            },
                            p.surface_hover,
                        );
                    }
                    ui.painter().text(
                        pos2(foot_r.left() + 16.0, foot_r.center().y),
                        egui::Align2::LEFT_CENTER,
                        "Show all downloads",
                        egui::FontId::proportional(13.0),
                        p.text_primary,
                    );
                    if foot_resp.clicked() {
                        anim.downloads_popover_open = false;
                        actions.push(UiAction::OpenInternal {
                            url: "browser://downloads",
                            title: "Downloads",
                        });
                    }
                });
        });

    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let ptr = ui
        .input(|i| i.pointer.interact_pos())
        .unwrap_or(pos2(-999.0, -999.0));
    let outside_click = ui.input(|i| i.pointer.primary_clicked())
        && !area_resp.response.rect.contains(ptr)
        && !anchor.contains(ptr);
    if esc || outside_click {
        anim.downloads_popover_open = false;
    }
}
