use unbound_app::prelude::{
    Align, BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, Justify, NodeFlags, RawNodeDesc,
    Role, ScrollViewConfig, TextInputDesc, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::command_palette::copy::{
    COPY_ACC_CHEATSHEET_DIALOG, COPY_ACC_CHEATSHEET_LIST, COPY_ACC_CHEATSHEET_SEARCH,
    COPY_CHEATSHEET_EMPTY, COPY_CHEATSHEET_FOOTER_HINT, COPY_CHEATSHEET_SEARCH_PLACEHOLDER,
    COPY_CHEATSHEET_SUBTITLE, COPY_CHEATSHEET_TITLE, COPY_PALETTE_CLEAR_FILTER, COPY_PALETTE_CLOSE,
    COPY_SCOPE_ALL, format_item_accessible_name, format_shortcut_count,
};
use crate::views::command_palette::state::{CommandPaletteState, KEY_CHEATSHEET_SEARCH_INPUT};
use crate::views::command_palette::types::{
    CheatsheetCategory, CheatsheetEntry, CommandPaletteAction, CommandPaletteMode,
    CommandPaletteViewportMetrics, palette_key,
};

pub const KEY_CHEATSHEET_OVERLAY_ROOT: u64 = palette_key("daw_shortcut_cheatsheet_overlay_root");
pub const KEY_CHEATSHEET_CARD: u64 = palette_key("daw_shortcut_cheatsheet_card");
pub const KEY_CHEATSHEET_CLOSE_BTN: u64 = palette_key("daw_shortcut_cheatsheet_close_btn");
pub const KEY_CHEATSHEET_SCROLL: u64 = palette_key("daw_shortcut_cheatsheet_scroll");
pub const KEY_CHEATSHEET_LIST: u64 = palette_key("daw_shortcut_cheatsheet_list");

const KEY_CHEATSHEET_CAT_BTN_BASE: u64 = palette_key("daw_shortcut_cheatsheet_cat_btn");
const KEY_CHEATSHEET_GROUP_BASE: u64 = palette_key("daw_shortcut_cheatsheet_group");
const KEY_CHEATSHEET_ITEM_BASE: u64 = palette_key("daw_shortcut_cheatsheet_item");
const KEY_CHEATSHEET_KEYCAP_BASE: u64 = palette_key("daw_shortcut_cheatsheet_keycap");

pub fn build_shortcut_cheatsheet_overlay(
    state: &CommandPaletteState,
    metrics: CommandPaletteViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    if state.mode != CommandPaletteMode::ShortcutCheatsheet {
        return;
    }

    let groups = state.filtered_cheatsheet_groups();
    let total_count: usize = groups.iter().map(|(_, items)| items.len()).sum();

    let scrim_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SCRIM.raw())
        .align(Align::Center)
        .justify(Justify::Center)
        .padding(Edges::ltrb(16.0, 20.0, 16.0, 20.0))
        .flags(NodeFlags::CLIP)
        .stop_pointer_bubble()
        .stop_wheel_bubble();

    view.container(KEY_CHEATSHEET_OVERLAY_ROOT, scrim_desc, |scrim| {
        let card_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(metrics.cheatsheet_card_width))
            .height(Dim::px(metrics.cheatsheet_card_max_height))
            .fill(Token::SURFACE_RAISED.raw())
            .border(Token::OUTLINE_STRONG.raw(), 1.0)
            .radius(12.0)
            .shadow(Token::SHADOW.raw().into(), 24.0, 8.0)
            .padding(Edges::ltrb(14.0, 12.0, 14.0, 10.0))
            .gap(8.0)
            .flags(NodeFlags::CLIP);

        scrim.container(KEY_CHEATSHEET_CARD, card_desc, |card| {
            build_header(total_count, metrics.compact_layout, card);
            build_filter_bar(state, card);
            card.divider(
                ui_key!("daw_shortcut_cheatsheet_div_top"),
                DividerDesc::rule(),
            );
            build_groups_scroll(&groups, metrics, card);
            card.divider(
                ui_key!("daw_shortcut_cheatsheet_div_bottom"),
                DividerDesc::rule(),
            );
            card.text(
                ui_key!("daw_shortcut_cheatsheet_footer"),
                COPY_CHEATSHEET_FOOTER_HINT,
                TextStyle::sized(11.0),
            );
        });

        scrim.declare_semantic(
            KEY_CHEATSHEET_CARD,
            Role::Dialog,
            COPY_ACC_CHEATSHEET_DIALOG,
        );
    });
}

fn build_header(total_count: usize, compact: bool, card: &mut ViewBuilder<'_>) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .gap(8.0);
    card.container(
        ui_key!("daw_shortcut_cheatsheet_header"),
        header_desc,
        |row| {
            let left_desc = RawNodeDesc::container().row().align(Align::Center).gap(8.0);
            row.container(
                ui_key!("daw_shortcut_cheatsheet_header_left"),
                left_desc,
                |left| {
                    left.text(
                        ui_key!("daw_shortcut_cheatsheet_title"),
                        COPY_CHEATSHEET_TITLE,
                        TextStyle::sized(if compact { 14.0 } else { 15.0 }),
                    );
                    left.badge(
                        ui_key!("daw_shortcut_cheatsheet_count"),
                        BadgeDesc::tag(format_shortcut_count(total_count)).subtle_rect(),
                    );
                },
            );

            let close_btn = ButtonDesc::new(Rect::ZERO, COPY_PALETTE_CLOSE)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_PALETTE_CLOSE);
            row.button_action(
                KEY_CHEATSHEET_CLOSE_BTN,
                close_btn,
                CommandPaletteAction::Close,
            );
        },
    );

    if !compact {
        card.text(
            ui_key!("daw_shortcut_cheatsheet_subtitle"),
            COPY_CHEATSHEET_SUBTITLE,
            TextStyle::sized(11.5),
        );
    }
}

fn build_filter_bar(state: &CommandPaletteState, card: &mut ViewBuilder<'_>) {
    let input_desc = TextInputDesc::new(Rect::ZERO)
        .with_value(state.cheatsheet_query.clone())
        .with_placeholder(COPY_CHEATSHEET_SEARCH_PLACEHOLDER)
        .with_accessible_name(COPY_ACC_CHEATSHEET_SEARCH)
        .clearable(true);
    card.text_input_fill(KEY_CHEATSHEET_SEARCH_INPUT, input_desc);

    let tabs_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .align(Align::Center)
        .gap(6.0);
    card.container(ui_key!("daw_shortcut_cheatsheet_tabs"), tabs_desc, |row| {
        let all_btn = ButtonDesc::new(Rect::ZERO, COPY_SCOPE_ALL)
            .with_variant(if state.cheatsheet_category.is_none() {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(COPY_SCOPE_ALL);
        row.button_action(
            KEY_CHEATSHEET_CAT_BTN_BASE,
            all_btn,
            CommandPaletteAction::SelectCheatsheetCategory(None),
        );

        for (idx, cat) in CheatsheetCategory::ALL.into_iter().enumerate() {
            let active = state.cheatsheet_category == Some(cat);
            let btn = ButtonDesc::new(Rect::ZERO, cat.label())
                .with_variant(if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(cat.label());
            row.button_action(
                KEY_CHEATSHEET_CAT_BTN_BASE ^ (idx as u64 + 1),
                btn,
                CommandPaletteAction::SelectCheatsheetCategory(Some(cat)),
            );
        }
    });
}

fn build_groups_scroll(
    groups: &[(CheatsheetCategory, Vec<CheatsheetEntry>)],
    metrics: CommandPaletteViewportMetrics,
    card: &mut ViewBuilder<'_>,
) {
    let scroll_cfg = ScrollViewConfig {
        desc: Some(
            RawNodeDesc::container()
                .width(Dim::percent(100.0))
                .height(Dim::px(metrics.cheatsheet_list_height))
                .flags(NodeFlags::CLIP),
        ),
        ..ScrollViewConfig::vertical()
    };

    card.scroll_view(KEY_CHEATSHEET_SCROLL, scroll_cfg, |sv| {
        let root_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .gap(8.0)
            .padding(Edges::ltrb(0.0, 2.0, 4.0, 2.0));

        sv.container(KEY_CHEATSHEET_LIST, root_desc, |list| {
            if groups.is_empty() {
                let empty_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .fill(Token::SURFACE.raw())
                    .radius(8.0)
                    .padding(Edges::ltrb(16.0, 20.0, 16.0, 20.0))
                    .align(Align::Center)
                    .gap(8.0);
                list.container(
                    ui_key!("daw_shortcut_cheatsheet_empty"),
                    empty_desc,
                    |empty| {
                        empty.text(
                            ui_key!("daw_shortcut_cheatsheet_empty_text"),
                            COPY_CHEATSHEET_EMPTY,
                            TextStyle::sized(13.0),
                        );
                        let clear_btn = ButtonDesc::new(Rect::ZERO, COPY_PALETTE_CLEAR_FILTER)
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(COPY_PALETTE_CLEAR_FILTER);
                        empty.button_action(
                            ui_key!("daw_shortcut_cheatsheet_clear_btn"),
                            clear_btn,
                            CommandPaletteAction::ClearQuery,
                        );
                    },
                );
                return;
            }

            if metrics.cheatsheet_two_column && groups.len() > 1 {
                let columns_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(10.0);
                list.container(
                    ui_key!("daw_shortcut_cheatsheet_two_col"),
                    columns_desc,
                    |cols| {
                        let col_desc = RawNodeDesc::container()
                            .column()
                            .flex_grow(1.0)
                            .gap(10.0)
                            .flags(NodeFlags::CLIP);
                        cols.container(
                            ui_key!("daw_shortcut_cheatsheet_col_left"),
                            col_desc,
                            |left_col| {
                                for (idx, (cat, items)) in groups.iter().enumerate() {
                                    if idx % 2 == 0 {
                                        build_category_card(*cat, items, idx, left_col);
                                    }
                                }
                            },
                        );
                        cols.container(
                            ui_key!("daw_shortcut_cheatsheet_col_right"),
                            col_desc,
                            |right_col| {
                                for (idx, (cat, items)) in groups.iter().enumerate() {
                                    if idx % 2 == 1 {
                                        build_category_card(*cat, items, idx, right_col);
                                    }
                                }
                            },
                        );
                    },
                );
            } else {
                for (idx, (cat, items)) in groups.iter().enumerate() {
                    build_category_card(*cat, items, idx, list);
                }
            }
        });

        sv.declare_semantic(KEY_CHEATSHEET_LIST, Role::List, COPY_ACC_CHEATSHEET_LIST);
    });
}

fn build_category_card(
    category: CheatsheetCategory,
    items: &[CheatsheetEntry],
    group_idx: usize,
    parent: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .border(Token::OUTLINE.raw(), 1.0)
        .radius(8.0)
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0)
        .flags(NodeFlags::CLIP);

    parent.container(
        KEY_CHEATSHEET_GROUP_BASE ^ (group_idx as u64 + 1),
        card_desc,
        |group| {
            let hdr_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .gap(6.0);
            group.container(
                ui_key!("daw_shortcut_cheatsheet_group_hdr") ^ (group_idx as u64 + 1),
                hdr_desc,
                |hdr| {
                    hdr.text(
                        ui_key!("daw_shortcut_cheatsheet_group_title") ^ (group_idx as u64 + 1),
                        category.label(),
                        TextStyle::sized(13.0),
                    );
                    hdr.badge(
                        ui_key!("daw_shortcut_cheatsheet_group_cnt") ^ (group_idx as u64 + 1),
                        BadgeDesc::tag(format!("{} 项", items.len())).subtle_rect(),
                    );
                },
            );

            group.divider(
                ui_key!("daw_shortcut_cheatsheet_group_div") ^ (group_idx as u64 + 1),
                DividerDesc::rule(),
            );

            for (item_idx, entry) in items.iter().enumerate() {
                let row_key = KEY_CHEATSHEET_ITEM_BASE
                    ^ (((group_idx as u64 + 1) << 12) | (item_idx as u64 + 1));
                let row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .align(Align::Center)
                    .justify(Justify::SpaceBetween)
                    .padding(Edges::ltrb(4.0, 3.0, 4.0, 3.0))
                    .gap(8.0);
                group.container(row_key, row_desc, |row| {
                    row.text(
                        ui_key!("daw_shortcut_cheatsheet_item_label")
                            ^ (((group_idx as u64 + 1) << 12) | (item_idx as u64 + 1)),
                        entry.label.clone(),
                        TextStyle::sized(12.0),
                    );

                    let caps_desc = RawNodeDesc::container().row().align(Align::Center).gap(4.0);
                    row.container(
                        ui_key!("daw_shortcut_cheatsheet_item_caps")
                            ^ (((group_idx as u64 + 1) << 12) | (item_idx as u64 + 1)),
                        caps_desc,
                        |caps| {
                            for (part_idx, part) in
                                split_keycap_parts(&entry.key_hint).into_iter().enumerate()
                            {
                                let cap_key = KEY_CHEATSHEET_KEYCAP_BASE
                                    ^ (((group_idx as u64 + 1) << 16)
                                        | ((item_idx as u64 + 1) << 6)
                                        | (part_idx as u64 + 1));
                                caps.badge(
                                    cap_key,
                                    BadgeDesc::tag(part)
                                        .subtle_rect()
                                        .with_border(Token::OUTLINE_STRONG),
                                );
                            }
                        },
                    );
                });

                group.declare_semantic(
                    row_key,
                    Role::ListItem,
                    format_item_accessible_name(
                        category.label(),
                        &entry.label,
                        Some(entry.key_hint.as_str()),
                    ),
                );
            }
        },
    );
}

pub fn split_keycap_parts(key_hint: &str) -> Vec<String> {
    let trimmed = key_hint.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.contains(" / ") {
        return trimmed
            .split(" / ")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
    if let Some(prefix) = trimmed.strip_suffix("++") {
        let mut parts: Vec<String> = prefix
            .split('+')
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        parts.push("+".to_string());
        return parts;
    }
    if let Some(prefix) = trimmed.strip_suffix("+-") {
        let mut parts: Vec<String> = prefix
            .split('+')
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        parts.push("-".to_string());
        return parts;
    }
    trimmed
        .split('+')
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}
