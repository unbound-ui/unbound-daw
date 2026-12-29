use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, ScrollViewConfig,
    TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::preset_library::TagMatchMode;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::content_browser::audition::AuditionStatus;
use crate::views::content_browser::copy::{
    COPY_ACC_AUDITION_METER, COPY_ACC_BROWSER_ROOT, COPY_ACC_CATEGORY_TREE, COPY_ACC_CONTENT_LIST,
    COPY_ACC_STOP_AUDITION, COPY_ACTION_AUDITION, COPY_ACTION_AUDITIONING, COPY_ACTION_DRAG_CANCEL,
    COPY_ACTION_DRAG_START, COPY_ACTION_FAVORITE, COPY_ACTION_QUICK_LOAD,
    COPY_ACTION_STOP_AUDITION, COPY_ACTION_UNFAVORITE, COPY_AUDITION_AUTO_OFF,
    COPY_AUDITION_AUTO_ON, COPY_AUDITION_IDLE, COPY_AUDITION_VOLUME_LABEL, COPY_EMPTY_FAVORITES,
    COPY_EMPTY_LIST, COPY_FILTER_CLEAR, COPY_FILTER_FAVORITES_ONLY, COPY_FILTER_MATCH_ALL,
    COPY_FILTER_MATCH_ANY, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SECTION_AUDITION,
    COPY_SECTION_LIST, COPY_SECTION_TAGS, COPY_SECTION_TREE, COPY_THEME_DARK, COPY_THEME_LIGHT,
    format_audition_progress, format_bpm, format_item_count, format_search_badge, format_volume_db,
};
use crate::views::content_browser::state::ContentBrowserViewState;
use crate::views::content_browser::types::{
    BrowserItem, BrowserRootKind, ContentBrowserAction, KEY_BROWSER_AUDITION_AUTO_BTN,
    KEY_BROWSER_AUDITION_CANVAS, KEY_BROWSER_AUDITION_DOCK, KEY_BROWSER_AUDITION_STOP_BTN,
    KEY_BROWSER_CLEAR_FILTERS_BTN, KEY_BROWSER_DRAG_BANNER, KEY_BROWSER_FAVORITES_TOGGLE,
    KEY_BROWSER_HEADER, KEY_BROWSER_LIST_PANEL, KEY_BROWSER_LIST_SCROLL, KEY_BROWSER_MAIN_ROW,
    KEY_BROWSER_ROOT, KEY_BROWSER_STATUS, KEY_BROWSER_TAG_MODE_TOGGLE, KEY_BROWSER_TAGS_ROW,
    KEY_BROWSER_TOOLBAR, KEY_BROWSER_TREE_PANEL, TreeNodeKey, browser_key, indexed_key,
};
use crate::views::tracks::is_dark_theme;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContentBrowserViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub tree_width_px: f32,
    pub audition_meter_size: Vec2,
}

impl ContentBrowserViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let w = width_logical.max(320.0);
        let h = height_logical.max(480.0);
        let compact = w < 1100.0 || h < 760.0;
        let tree_width_px = if compact {
            (w * 0.34).clamp(150.0, 220.0)
        } else {
            (w * 0.30).clamp(190.0, 260.0)
        };
        let meter_w = (w - 220.0).clamp(120.0, 420.0);
        let meter_h = if compact { 14.0 } else { 18.0 };
        Self {
            width_logical: w,
            height_logical: h,
            scale_factor: scale_factor.max(1.0),
            compact,
            tree_width_px,
            audition_meter_size: Vec2::new(meter_w, meter_h),
        }
    }
}

pub fn build_audition_meter_commands(
    state: &ContentBrowserViewState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([236, 240, 246, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([54, 64, 84, 255])
    } else {
        Draw2dColor::Rgba([196, 204, 218, 255])
    };
    let progress_color = if dark {
        Draw2dColor::Rgba([56, 189, 248, 230])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 220])
    };
    let level_color = if dark {
        Draw2dColor::Rgba([52, 211, 153, 240])
    } else {
        Draw2dColor::Rgba([16, 185, 129, 230])
    };

    let w = width.max(24.0);
    let h = height.max(8.0);
    let mut cmds = Vec::with_capacity(6);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let progress_w = (w - 4.0) * state.audition.progress_ratio();
    if progress_w > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 2.0, progress_w, (h * 0.45).max(3.0)),
            fill: progress_color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.9,
        });
    }

    let level_w = (w - 4.0) * state.audition.level_meter();
    if level_w > 0.5 {
        let level_y = h * 0.52;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, level_y, level_w, (h - level_y - 2.0).max(3.0)),
            fill: level_color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.95,
        });
    }

    cmds
}

pub fn build_content_browser_view(
    state: &ContentBrowserViewState,
    metrics: ContentBrowserViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let filtered = state.filtered_items();
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .padding(Edges::all(if metrics.compact { 8.0 } else { 10.0 }))
        .gap(if metrics.compact { 6.0 } else { 8.0 })
        .fill(Token::SURFACE_SUNKEN.raw());

    root.container(KEY_BROWSER_ROOT, root_desc, |panel| {
        build_header(state, filtered.len(), metrics, panel);
        build_filter_toolbar(state, metrics, panel);
        if state.active_drag.is_some() {
            build_drag_banner(state, panel);
        }
        panel.divider(
            browser_key("daw_content_browser_div_top"),
            DividerDesc::rule(),
        );
        build_main_split(state, &filtered, metrics, panel);
        panel.divider(
            browser_key("daw_content_browser_div_bottom"),
            DividerDesc::rule(),
        );
        build_audition_dock(state, metrics, panel);
    });
    root.declare_semantic(KEY_BROWSER_ROOT, Role::Group, COPY_ACC_BROWSER_ROOT);
}

fn build_header(
    state: &ContentBrowserViewState,
    filtered_count: usize,
    metrics: ContentBrowserViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(10.0, 6.0))
        .gap(8.0)
        .fill(Token::SURFACE.raw());

    root.container(KEY_BROWSER_HEADER, header_desc, |header| {
        let title_col = RawNodeDesc::container().column().flex_grow(1.0).gap(2.0);
        header.container(browser_key("daw_cb_header_titles"), title_col, |col| {
            col.text(
                browser_key("daw_cb_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(if metrics.compact { 14.0 } else { 15.5 }),
            );
            col.text(
                browser_key("daw_cb_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(10.5),
            );
        });

        let pills = RawNodeDesc::container().row().gap(6.0);
        header.container(browser_key("daw_cb_header_badges"), pills, |row| {
            row.badge(
                browser_key("daw_cb_count_badge"),
                BadgeDesc::label(format_item_count(filtered_count)),
            );
            row.badge(
                browser_key("daw_cb_theme_badge"),
                BadgeDesc::label(if is_dark_theme(state.theme) {
                    COPY_THEME_DARK
                } else {
                    COPY_THEME_LIGHT
                }),
            );
        });
    });

    let status_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(8.0, 4.0))
        .fill(Token::SURFACE.raw());
    root.container(KEY_BROWSER_STATUS, status_desc, |bar| {
        bar.text(
            browser_key("daw_cb_status_text"),
            state.status_message.clone(),
            TextStyle::sized(10.5),
        );
    });
}

fn build_filter_toolbar(
    state: &ContentBrowserViewState,
    metrics: ContentBrowserViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let toolbar_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(8.0, 6.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    root.container(KEY_BROWSER_TOOLBAR, toolbar_desc, |bar| {
        let controls_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        bar.container(
            browser_key("daw_cb_toolbar_controls"),
            controls_row,
            |row| {
                row.badge(
                    browser_key("daw_cb_search_badge"),
                    BadgeDesc::label(format_search_badge(&state.filter.search_query)),
                );
                row.button_action(
                    KEY_BROWSER_FAVORITES_TOGGLE,
                    ButtonDesc::new(Rect::ZERO, COPY_FILTER_FAVORITES_ONLY)
                        .with_variant(if state.filter.favorites_only {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact(),
                    ContentBrowserAction::ToggleFavoritesOnly,
                );
                let mode_label = match state.filter.tag_match_mode {
                    TagMatchMode::All => COPY_FILTER_MATCH_ALL,
                    TagMatchMode::Any => COPY_FILTER_MATCH_ANY,
                };
                let next_mode = match state.filter.tag_match_mode {
                    TagMatchMode::All => TagMatchMode::Any,
                    TagMatchMode::Any => TagMatchMode::All,
                };
                row.button_action(
                    KEY_BROWSER_TAG_MODE_TOGGLE,
                    ButtonDesc::new(Rect::ZERO, mode_label)
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    ContentBrowserAction::SetTagMatchMode(next_mode),
                );
                row.button_action(
                    browser_key("daw_cb_sort_btn"),
                    ButtonDesc::new(Rect::ZERO, state.filter.sort_order.label())
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    ContentBrowserAction::SetSortOrder(state.filter.sort_order.next()),
                );
                row.button_action(
                    KEY_BROWSER_CLEAR_FILTERS_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_FILTER_CLEAR)
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    ContentBrowserAction::ClearFilters,
                );
            },
        );

        let tags = state.available_tags();
        let max_tags = if metrics.compact { 6 } else { 10 };
        let tags_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        bar.container(KEY_BROWSER_TAGS_ROW, tags_row, |row| {
            row.text(
                browser_key("daw_cb_tags_label"),
                COPY_SECTION_TAGS,
                TextStyle::sized(10.5),
            );
            for (idx, tag) in tags.iter().take(max_tags).enumerate() {
                let active = state.filter.selected_tags.contains(tag);
                row.button_action(
                    indexed_key("daw_cb_tag_pill", idx as u64 + 1),
                    ButtonDesc::new(Rect::ZERO, tag.clone())
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact(),
                    ContentBrowserAction::ToggleTag(tag.clone()),
                );
            }
        });
    });
}

fn build_drag_banner(state: &ContentBrowserViewState, root: &mut ViewBuilder<'_>) {
    let Some(drag) = &state.active_drag else {
        return;
    };
    let banner_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(8.0, 5.0))
        .gap(8.0)
        .fill(Token::ACCENT_SOFT.raw());
    root.container(KEY_BROWSER_DRAG_BANNER, banner_desc, |row| {
        let feedback = drag.compatibility.map_or_else(
            || format!("正在拖拽：{}", drag.payload.item_name),
            |compat| format!("{} · {}", drag.payload.item_name, compat.message()),
        );
        row.text(
            browser_key("daw_cb_drag_feedback_text"),
            feedback,
            TextStyle::sized(11.0),
        );
        row.button_action(
            browser_key("daw_cb_drag_cancel_btn"),
            ButtonDesc::new(Rect::ZERO, COPY_ACTION_DRAG_CANCEL)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            ContentBrowserAction::CancelDrag,
        );
    });
}

fn build_main_split(
    state: &ContentBrowserViewState,
    filtered: &[&BrowserItem],
    metrics: ContentBrowserViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let split_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .flex_grow(1.0)
        .gap(8.0);
    root.container(KEY_BROWSER_MAIN_ROW, split_desc, |row| {
        build_category_tree_panel(state, metrics, row);
        build_content_list_panel(state, filtered, metrics, row);
    });
}

fn build_category_tree_panel(
    state: &ContentBrowserViewState,
    metrics: ContentBrowserViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let visible_rows = state.visible_tree_rows();
    let tree_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.tree_width_px))
        .height(Dim::percent(100.0))
        .padding(Edges::all(6.0))
        .gap(4.0)
        .fill(Token::SURFACE.raw());

    root.container(KEY_BROWSER_TREE_PANEL, tree_desc, |panel| {
        panel.text(
            browser_key("daw_cb_tree_heading"),
            COPY_SECTION_TREE,
            TextStyle::sized(11.5),
        );
        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(2.0),
            ),
            ..ScrollViewConfig::vertical()
        };
        panel.scroll_view(browser_key("daw_cb_tree_scroll"), scroll_cfg, |sv| {
            for (idx, row_item) in visible_rows.iter().enumerate() {
                let is_selected = row_item.key == state.selected_node;
                let indent = (row_item.depth as f32) * 10.0;
                let row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .padding(Edges::ltrb(4.0 + indent, 2.0, 4.0, 2.0))
                    .gap(4.0)
                    .fill(if is_selected {
                        Token::ACCENT_SOFT.raw()
                    } else {
                        Token::SURFACE.raw()
                    });
                let row_id = idx as u64 + 1;
                sv.container(indexed_key("daw_cb_tree_row", row_id), row_desc, |r| {
                    if row_item.has_children {
                        let chevron = if row_item.expanded { "▾" } else { "▸" };
                        r.button_action(
                            indexed_key("daw_cb_tree_toggle", row_id),
                            ButtonDesc::new(Rect::ZERO, chevron)
                                .with_variant(ButtonVariant::Subtle)
                                .compact(),
                            ContentBrowserAction::ToggleTreeNodeExpand(row_item.key.clone()),
                        );
                    }
                    r.button_action(
                        indexed_key("daw_cb_tree_select", row_id),
                        ButtonDesc::new(Rect::ZERO, row_item.label.clone())
                            .with_variant(if is_selected {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact(),
                        ContentBrowserAction::SelectTreeNode(row_item.key.clone()),
                    );
                    r.badge(
                        indexed_key("daw_cb_tree_count", row_id),
                        BadgeDesc::label(row_item.item_count.to_string()),
                    );
                });
            }
        });
    });
    root.declare_semantic(KEY_BROWSER_TREE_PANEL, Role::Group, COPY_ACC_CATEGORY_TREE);
}

fn build_content_list_panel(
    state: &ContentBrowserViewState,
    filtered: &[&BrowserItem],
    metrics: ContentBrowserViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let list_panel_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .height(Dim::percent(100.0))
        .padding(Edges::all(6.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    root.container(KEY_BROWSER_LIST_PANEL, list_panel_desc, |panel| {
        panel.text(
            browser_key("daw_cb_list_heading"),
            COPY_SECTION_LIST,
            TextStyle::sized(11.5),
        );

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(4.0),
            ),
            ..ScrollViewConfig::vertical()
        };
        panel.scroll_view(KEY_BROWSER_LIST_SCROLL, scroll_cfg, |sv| {
            if filtered.is_empty() {
                let empty_msg = if state.filter.favorites_only
                    || state.selected_node == TreeNodeKey::Root(BrowserRootKind::Favorites)
                {
                    COPY_EMPTY_FAVORITES
                } else {
                    COPY_EMPTY_LIST
                };
                sv.text(
                    browser_key("daw_cb_empty_text"),
                    empty_msg,
                    TextStyle::sized(11.5),
                );
                return;
            }

            for (idx, item) in filtered.iter().enumerate() {
                build_item_card(state, item, idx as u64 + 1, metrics, sv);
            }
        });
    });
    root.declare_semantic(KEY_BROWSER_LIST_PANEL, Role::Group, COPY_ACC_CONTENT_LIST);
}

fn build_item_card(
    state: &ContentBrowserViewState,
    item: &BrowserItem,
    row_id: u64,
    metrics: ContentBrowserViewportMetrics,
    parent: &mut ViewBuilder<'_>,
) {
    let is_selected = state.selected_item_id.as_deref() == Some(item.id.as_str());
    let is_auditioning = state.audition.active_item_id() == Some(item.id.as_str());
    let is_fav = state.favorites.contains(&item.id);

    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .padding(Edges::ltrb(8.0, 5.0, 8.0, 5.0))
        .gap(4.0)
        .fill(if is_selected {
            Token::ACCENT_SOFT.raw()
        } else {
            Token::SURFACE_RAISED.raw()
        });

    parent.container(indexed_key("daw_cb_item_card", row_id), card_desc, |card| {
        let top_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(indexed_key("daw_cb_item_top", row_id), top_row, |row| {
            row.badge(
                indexed_key("daw_cb_item_kind", row_id),
                BadgeDesc::label(item.kind.label()),
            );
            row.badge(
                indexed_key("daw_cb_item_src", row_id),
                BadgeDesc::label(item.source.label()),
            );
            row.text(
                indexed_key("daw_cb_item_name", row_id),
                item.name.clone(),
                TextStyle::sized(if metrics.compact { 11.5 } else { 12.5 }),
            );
            if let Some(bpm) = item.bpm {
                row.badge(
                    indexed_key("daw_cb_item_bpm", row_id),
                    BadgeDesc::label(format_bpm(bpm)),
                );
            }
        });

        let actions_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        card.container(
            indexed_key("daw_cb_item_actions", row_id),
            actions_row,
            |row| {
                row.button_action(
                    indexed_key("daw_cb_item_audition_btn", row_id),
                    ButtonDesc::new(
                        Rect::ZERO,
                        if is_auditioning {
                            COPY_ACTION_AUDITIONING
                        } else {
                            COPY_ACTION_AUDITION
                        },
                    )
                    .with_variant(if is_auditioning {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact(),
                    ContentBrowserAction::SelectItem(item.id.clone()),
                );
                row.button_action(
                    indexed_key("daw_cb_item_load_btn", row_id),
                    ButtonDesc::new(Rect::ZERO, COPY_ACTION_QUICK_LOAD)
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    ContentBrowserAction::QuickLoadItem(item.id.clone()),
                );
                row.button_action(
                    indexed_key("daw_cb_item_drag_btn", row_id),
                    ButtonDesc::new(Rect::ZERO, COPY_ACTION_DRAG_START)
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    ContentBrowserAction::BeginDrag(item.id.clone()),
                );
                row.button_action(
                    indexed_key("daw_cb_item_fav_btn", row_id),
                    ButtonDesc::new(
                        Rect::ZERO,
                        if is_fav {
                            COPY_ACTION_UNFAVORITE
                        } else {
                            COPY_ACTION_FAVORITE
                        },
                    )
                    .with_variant(if is_fav {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact(),
                    ContentBrowserAction::ToggleFavorite(item.id.clone()),
                );
            },
        );
    });
}

fn build_audition_dock(
    state: &ContentBrowserViewState,
    metrics: ContentBrowserViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let dock_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(8.0, 6.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    root.container(KEY_BROWSER_AUDITION_DOCK, dock_desc, |dock| {
        let top = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        dock.container(browser_key("daw_cb_audition_top"), top, |row| {
            row.text(
                browser_key("daw_cb_audition_title"),
                COPY_SECTION_AUDITION,
                TextStyle::sized(11.5),
            );
            row.button_action(
                KEY_BROWSER_AUDITION_AUTO_BTN,
                ButtonDesc::new(
                    Rect::ZERO,
                    if state.audition.auto_audition {
                        COPY_AUDITION_AUTO_ON
                    } else {
                        COPY_AUDITION_AUTO_OFF
                    },
                )
                .with_variant(if state.audition.auto_audition {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
                ContentBrowserAction::SetAutoAudition(!state.audition.auto_audition),
            );
            row.text(
                browser_key("daw_cb_audition_vol_label"),
                format!(
                    "{COPY_AUDITION_VOLUME_LABEL}：{}",
                    format_volume_db(state.audition.volume_db)
                ),
                TextStyle::sized(10.5),
            );
            row.button_action(
                browser_key("daw_cb_audition_vol_down"),
                ButtonDesc::new(Rect::ZERO, "−")
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                ContentBrowserAction::SetAuditionVolumeDb(state.audition.volume_db - 3.0),
            );
            row.button_action(
                browser_key("daw_cb_audition_vol_up"),
                ButtonDesc::new(Rect::ZERO, "+")
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                ContentBrowserAction::SetAuditionVolumeDb(state.audition.volume_db + 3.0),
            );
            row.button_action(
                KEY_BROWSER_AUDITION_STOP_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_ACTION_STOP_AUDITION)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_ACC_STOP_AUDITION),
                ContentBrowserAction::StopAudition,
            );
        });

        let meter_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        dock.container(browser_key("daw_cb_audition_meter_row"), meter_row, |row| {
            let status_text = match &state.audition.status {
                AuditionStatus::Idle => COPY_AUDITION_IDLE.to_string(),
                AuditionStatus::Playing {
                    item_id,
                    elapsed_ms,
                    duration_ms,
                    ..
                } => {
                    let name = state
                        .find_item(item_id)
                        .map_or(item_id.as_str(), |item| item.name.as_str());
                    format!(
                        "{name} · {}",
                        format_audition_progress(*elapsed_ms, *duration_ms)
                    )
                }
            };
            row.text(
                browser_key("daw_cb_audition_status_text"),
                status_text,
                TextStyle::sized(10.5),
            );
            let cmds = build_audition_meter_commands(
                state,
                metrics.audition_meter_size.x,
                metrics.audition_meter_size.y,
            );
            row.canvas_draw_list(
                KEY_BROWSER_AUDITION_CANVAS,
                Some(metrics.audition_meter_size),
                cmds,
            );
            row.declare_semantic(
                KEY_BROWSER_AUDITION_CANVAS,
                Role::Canvas,
                COPY_ACC_AUDITION_METER,
            );
        });
    });
}
