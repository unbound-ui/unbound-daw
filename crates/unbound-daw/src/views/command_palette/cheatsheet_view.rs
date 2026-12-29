use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, ScrollViewConfig,
    TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::command_palette::copy::{
    COPY_ACC_CHEATSHEET_CLOSE, COPY_ACC_CHEATSHEET_DIALOG, COPY_ACC_CHEATSHEET_LIST,
    COPY_CHEATSHEET_ALL_CATEGORIES, COPY_CHEATSHEET_CLOSE, COPY_CHEATSHEET_EMPTY,
    COPY_CHEATSHEET_FILTER_PLACEHOLDER, COPY_CHEATSHEET_FOOTER, COPY_CHEATSHEET_SUBTITLE,
    COPY_CHEATSHEET_TITLE, COPY_THEME_DARK, COPY_THEME_LIGHT, format_cheatsheet_count,
    shortcut_category_label,
};
use crate::views::command_palette::state::CommandPaletteState;
use crate::views::command_palette::types::{
    CommandPaletteAction, CommandPaletteViewportMetrics, KEY_CHEATSHEET_CAT_BTN_BASE,
    KEY_CHEATSHEET_CLOSE_BTN, KEY_CHEATSHEET_DIALOG, KEY_CHEATSHEET_EMPTY,
    KEY_CHEATSHEET_FILTER_BAR, KEY_CHEATSHEET_FILTER_INPUT, KEY_CHEATSHEET_GRID,
    KEY_CHEATSHEET_GROUP_BASE, KEY_CHEATSHEET_HEADER, KEY_CHEATSHEET_KEYCAP_BASE,
    KEY_CHEATSHEET_OVERLAY, KEY_CHEATSHEET_ROW_BASE, KEY_CHEATSHEET_SCROLL, ShortcutCategory,
    ShortcutCheatsheetItem, indexed_palette_key, palette_key,
};
use crate::views::tracks::is_dark_theme;

fn scrim_color(_dark: bool) -> Token {
    Token::SURFACE_SUNKEN
}

fn dialog_fill(dark: bool) -> Token {
    if dark {
        Token::SURFACE_RAISED
    } else {
        Token::SURFACE
    }
}

fn card_fill(dark: bool) -> Token {
    if dark {
        Token::SURFACE
    } else {
        Token::SURFACE_RAISED
    }
}

fn keycap_fill(dark: bool) -> Token {
    if dark {
        Token::SURFACE_SUNKEN
    } else {
        Token::SURFACE
    }
}

pub fn build_shortcuts_cheatsheet_overlay(
    state: &CommandPaletteState,
    metrics: CommandPaletteViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let dark = is_dark_theme(state.theme);
    let filtered = state.filtered_cheatsheet();
    let pad_x = ((metrics.width_logical - metrics.cheatsheet_width) * 0.5).max(16.0);
    let pad_top = if metrics.compact { 22.0 } else { 40.0 };

    let overlay_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .padding(Edges::ltrb(pad_x, pad_top, pad_x, 20.0))
        .fill(scrim_color(dark).raw());

    view.container(KEY_CHEATSHEET_OVERLAY, overlay_desc, |overlay| {
        let dialog_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(metrics.cheatsheet_width))
            .height(Dim::px(metrics.cheatsheet_height))
            .padding(Edges::all(if metrics.compact { 10.0 } else { 14.0 }))
            .gap(if metrics.compact { 6.0 } else { 8.0 })
            .fill(dialog_fill(dark).raw());

        overlay.container(KEY_CHEATSHEET_DIALOG, dialog_desc, |dialog| {
            build_header(filtered.len(), metrics, dark, dialog);
            build_filter_and_categories(state, dark, dialog);
            dialog.divider(ui_key!("daw_cheatsheet_div_top"), DividerDesc::rule());

            let scroll_h = (metrics.cheatsheet_height
                - if metrics.compact { 156.0 } else { 168.0 })
            .max(180.0);
            let scroll_cfg = ScrollViewConfig {
                desc: Some(
                    RawNodeDesc::container()
                        .column()
                        .width(Dim::percent(100.0))
                        .height(Dim::px(scroll_h))
                        .gap(8.0),
                ),
                ..ScrollViewConfig::vertical()
            };

            dialog.scroll_view(KEY_CHEATSHEET_SCROLL, scroll_cfg, |sv| {
                if filtered.is_empty() {
                    let empty_desc = RawNodeDesc::container()
                        .column()
                        .width(Dim::percent(100.0))
                        .padding(Edges::all(20.0))
                        .fill(card_fill(dark).raw());
                    sv.container(KEY_CHEATSHEET_EMPTY, empty_desc, |empty| {
                        empty.text(
                            palette_key("daw_cheatsheet_empty_txt"),
                            COPY_CHEATSHEET_EMPTY,
                            TextStyle::sized(13.0),
                        );
                    });
                    return;
                }

                build_category_grid(&filtered, metrics, dark, sv);
            });

            dialog.divider(ui_key!("daw_cheatsheet_div_bot"), DividerDesc::rule());
            dialog.text(
                palette_key("daw_cheatsheet_footer"),
                COPY_CHEATSHEET_FOOTER,
                TextStyle::sized(11.0),
            );
        });
        overlay.declare_semantic(
            KEY_CHEATSHEET_DIALOG,
            Role::Dialog,
            COPY_ACC_CHEATSHEET_DIALOG,
        );
    });
}

fn build_header(
    count: usize,
    metrics: CommandPaletteViewportMetrics,
    dark: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(8.0);
    parent.container(KEY_CHEATSHEET_HEADER, header_desc, |hdr| {
        let title_col = RawNodeDesc::container().column().flex_grow(1.0).gap(2.0);
        hdr.container(palette_key("daw_cheatsheet_title_col"), title_col, |col| {
            col.text(
                palette_key("daw_cheatsheet_title"),
                COPY_CHEATSHEET_TITLE,
                TextStyle::sized(if metrics.compact { 14.0 } else { 16.0 }),
            );
            col.text(
                palette_key("daw_cheatsheet_subtitle"),
                COPY_CHEATSHEET_SUBTITLE,
                TextStyle::sized(11.0),
            );
        });
        hdr.badge(
            palette_key("daw_cheatsheet_count"),
            BadgeDesc::label(format_cheatsheet_count(count)),
        );
        hdr.badge(
            palette_key("daw_cheatsheet_theme"),
            BadgeDesc::label(if dark {
                COPY_THEME_DARK
            } else {
                COPY_THEME_LIGHT
            }),
        );
        let close_btn = ButtonDesc::new(Rect::ZERO, COPY_CHEATSHEET_CLOSE)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_ACC_CHEATSHEET_CLOSE);
        hdr.button_action(
            KEY_CHEATSHEET_CLOSE_BTN,
            close_btn,
            CommandPaletteAction::CloseCheatsheet,
        );
    });
}

fn build_filter_and_categories(
    state: &CommandPaletteState,
    dark: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let filter_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
        .gap(8.0)
        .fill(if dark {
            Token::SURFACE_SUNKEN.raw()
        } else {
            Token::SURFACE_RAISED.raw()
        });
    parent.container(KEY_CHEATSHEET_FILTER_BAR, filter_desc, |bar| {
        let display_filter = if state.cheatsheet_filter.is_empty() {
            COPY_CHEATSHEET_FILTER_PLACEHOLDER
        } else {
            state.cheatsheet_filter.as_str()
        };
        bar.text(
            KEY_CHEATSHEET_FILTER_INPUT,
            display_filter,
            TextStyle::sized(12.0),
        );
    });

    let chips_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    parent.container(palette_key("daw_cheatsheet_chips"), chips_desc, |row| {
        let all_active = state.cheatsheet_category.is_none();
        let all_btn = ButtonDesc::new(Rect::ZERO, COPY_CHEATSHEET_ALL_CATEGORIES)
            .with_variant(if all_active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(COPY_CHEATSHEET_ALL_CATEGORIES);
        row.button_action(
            KEY_CHEATSHEET_CAT_BTN_BASE,
            all_btn,
            CommandPaletteAction::SelectCheatsheetCategory(None),
        );

        for (idx, cat) in ShortcutCategory::ALL.iter().enumerate() {
            let active = state.cheatsheet_category == Some(*cat);
            let label = shortcut_category_label(*cat);
            let btn = ButtonDesc::new(Rect::ZERO, label)
                .with_variant(if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(label);
            row.button_action(
                indexed_palette_key(KEY_CHEATSHEET_CAT_BTN_BASE, idx + 1),
                btn,
                CommandPaletteAction::SelectCheatsheetCategory(Some(*cat)),
            );
        }
    });
}

fn build_category_grid(
    filtered: &[&ShortcutCheatsheetItem],
    metrics: CommandPaletteViewportMetrics,
    dark: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let grid_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .gap(8.0);
    parent.container(KEY_CHEATSHEET_GRID, grid_desc, |grid| {
        let groups: Vec<(ShortcutCategory, Vec<&ShortcutCheatsheetItem>)> = ShortcutCategory::ALL
            .iter()
            .filter_map(|&cat| {
                let items: Vec<&ShortcutCheatsheetItem> = filtered
                    .iter()
                    .copied()
                    .filter(|item| item.category == cat)
                    .collect();
                if items.is_empty() {
                    None
                } else {
                    Some((cat, items))
                }
            })
            .collect();

        if metrics.cheatsheet_cols >= 2 {
            for (pair_idx, pair) in groups.chunks(2).enumerate() {
                let row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(8.0);
                grid.container(
                    indexed_palette_key(palette_key("daw_cheatsheet_pair_row"), pair_idx),
                    row_desc,
                    |row| {
                        for (col_idx, (cat, items)) in pair.iter().enumerate() {
                            build_category_card(
                                *cat,
                                items,
                                pair_idx * 2 + col_idx,
                                dark,
                                true,
                                row,
                            );
                        }
                    },
                );
            }
        } else {
            for (g_idx, (cat, items)) in groups.iter().enumerate() {
                build_category_card(*cat, items, g_idx, dark, false, grid);
            }
        }
    });
    parent.declare_semantic(KEY_CHEATSHEET_GRID, Role::List, COPY_ACC_CHEATSHEET_LIST);
}

fn build_category_card(
    category: ShortcutCategory,
    items: &[&ShortcutCheatsheetItem],
    group_idx: usize,
    dark: bool,
    equal_width: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let mut card_desc = RawNodeDesc::container()
        .column()
        .padding(Edges::all(10.0))
        .gap(5.0)
        .fill(card_fill(dark).raw());
    if equal_width {
        card_desc = card_desc.flex_grow(1.0);
    } else {
        card_desc = card_desc.width(Dim::percent(100.0));
    }

    let group_key = indexed_palette_key(KEY_CHEATSHEET_GROUP_BASE, group_idx);
    parent.container(group_key, card_desc, |card| {
        let title_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(group_key ^ 0x11, title_row, |tr| {
            tr.text(
                group_key ^ 0x12,
                shortcut_category_label(category),
                TextStyle::sized(13.0),
            );
            tr.badge(
                group_key ^ 0x13,
                BadgeDesc::label(format_cheatsheet_count(items.len())),
            );
        });

        for (r_idx, item) in items.iter().enumerate() {
            let row_key =
                indexed_palette_key(KEY_CHEATSHEET_ROW_BASE ^ (group_idx as u64 * 101), r_idx);
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .padding(Edges::ltrb(4.0, 2.0, 4.0, 2.0))
                .gap(6.0);
            card.container(row_key, row_desc, |row| {
                let lbl_desc = RawNodeDesc::container().row().flex_grow(1.0);
                row.container(row_key ^ 0x21, lbl_desc, |lc| {
                    lc.text(row_key ^ 0x22, item.label.as_str(), TextStyle::sized(12.0));
                });

                let caps_desc = RawNodeDesc::container().row().gap(3.0);
                row.container(row_key ^ 0x23, caps_desc, |caps| {
                    for (c_idx, cap) in item.key_caps.iter().enumerate() {
                        let cap_key =
                            indexed_palette_key(KEY_CHEATSHEET_KEYCAP_BASE ^ row_key, c_idx);
                        let cap_desc = RawNodeDesc::container()
                            .row()
                            .padding(Edges::ltrb(6.0, 2.0, 6.0, 2.0))
                            .fill(keycap_fill(dark).raw());
                        caps.container(cap_key, cap_desc, |c| {
                            c.text(cap_key ^ 0x31, cap.as_str(), TextStyle::sized(11.0));
                        });
                    }
                });
            });
            card.declare_semantic(row_key, Role::ListItem, item.label.as_str());
        }
    });
}
