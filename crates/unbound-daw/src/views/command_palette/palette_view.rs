use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, ScrollViewConfig,
    TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::command_palette::copy::{
    COPY_ACC_PALETTE_CLOSE, COPY_ACC_PALETTE_DIALOG, COPY_ACC_PALETTE_LIST,
    COPY_ACC_PALETTE_SEARCH, COPY_FOOTER_CANCEL, COPY_FOOTER_NAV, COPY_FOOTER_PAGE,
    COPY_FOOTER_RUN, COPY_PALETTE_BADGE_MRU, COPY_PALETTE_CLOSE, COPY_PALETTE_EMPTY_HINT,
    COPY_PALETTE_EMPTY_TITLE, COPY_PALETTE_PLACEHOLDER, COPY_PALETTE_SECTION_RECENT,
    COPY_PALETTE_SECTION_RECOMMENDED, COPY_PALETTE_SECTION_RESULTS, COPY_PALETTE_TITLE,
    category_label, format_result_count, prefix_label,
};
use crate::views::command_palette::fuzzy::{parse_prefix, split_title_segments};
use crate::views::command_palette::registry::split_key_caps;
use crate::views::command_palette::state::CommandPaletteState;
use crate::views::command_palette::types::{
    CommandCategory, CommandPaletteAction, CommandPaletteViewportMetrics, KEY_PALETTE_CLOSE_BTN,
    KEY_PALETTE_COUNT_BADGE, KEY_PALETTE_DIALOG, KEY_PALETTE_EMPTY_STATE, KEY_PALETTE_FILTER_BAR,
    KEY_PALETTE_FOOTER, KEY_PALETTE_OVERLAY, KEY_PALETTE_PREFIX_BADGE, KEY_PALETTE_RESULTS_LIST,
    KEY_PALETTE_RESULTS_SCROLL, KEY_PALETTE_ROW_BASE, KEY_PALETTE_ROW_SPAN_BASE,
    KEY_PALETTE_SEARCH_BAR, KEY_PALETTE_SEARCH_INPUT, SearchPrefix, indexed_palette_key,
    palette_key,
};
use crate::views::tracks::is_dark_theme;

fn scrim_color(_dark: bool) -> Token {
    Token::SURFACE_SUNKEN
}

fn dialog_bg(dark: bool) -> Token {
    if dark {
        Token::SURFACE_RAISED
    } else {
        Token::SURFACE
    }
}

fn keycap_fill(dark: bool) -> Token {
    if dark {
        Token::SURFACE_SUNKEN
    } else {
        Token::SURFACE_RAISED
    }
}

pub fn build_command_palette_overlay(
    state: &CommandPaletteState,
    metrics: CommandPaletteViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let dark = is_dark_theme(state.theme);
    let overlay_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .padding(Edges::ltrb(
            ((metrics.width_logical - metrics.dialog_width) * 0.5).max(16.0),
            if metrics.compact { 28.0 } else { 56.0 },
            ((metrics.width_logical - metrics.dialog_width) * 0.5).max(16.0),
            if metrics.compact { 24.0 } else { 40.0 },
        ))
        .fill(scrim_color(dark).raw());

    view.container(KEY_PALETTE_OVERLAY, overlay_desc, |overlay| {
        let dialog_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(metrics.dialog_width))
            .height(Dim::px(metrics.dialog_max_height))
            .padding(Edges::all(if metrics.compact { 10.0 } else { 14.0 }))
            .gap(if metrics.compact { 6.0 } else { 8.0 })
            .fill(dialog_bg(dark).raw());

        overlay.container(KEY_PALETTE_DIALOG, dialog_desc, |dialog| {
            build_header_and_search(state, metrics, dark, dialog);
            build_filter_bar(state, dialog);
            dialog.divider(ui_key!("daw_cmd_palette_div_top"), DividerDesc::rule());
            build_results_list(state, metrics, dark, dialog);
            dialog.divider(ui_key!("daw_cmd_palette_div_bot"), DividerDesc::rule());
            build_footer(dialog);
        });
        overlay.declare_semantic(KEY_PALETTE_DIALOG, Role::Dialog, COPY_ACC_PALETTE_DIALOG);
    });
}

fn build_header_and_search(
    state: &CommandPaletteState,
    metrics: CommandPaletteViewportMetrics,
    dark: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(8.0);
    parent.container(palette_key("daw_cmd_palette_header"), header_desc, |hdr| {
        hdr.text(
            palette_key("daw_cmd_palette_title"),
            COPY_PALETTE_TITLE,
            TextStyle::sized(if metrics.compact { 14.0 } else { 15.0 }),
        );
        hdr.badge(
            KEY_PALETTE_COUNT_BADGE,
            BadgeDesc::label(format_result_count(state.cached_matches.len())),
        );
        let close_btn = ButtonDesc::new(Rect::ZERO, COPY_PALETTE_CLOSE)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_ACC_PALETTE_CLOSE);
        hdr.button_action(
            KEY_PALETTE_CLOSE_BTN,
            close_btn,
            CommandPaletteAction::Close,
        );
    });

    let search_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::ltrb(10.0, 7.0, 10.0, 7.0))
        .gap(8.0)
        .fill(if dark {
            Token::SURFACE_SUNKEN.raw()
        } else {
            Token::SURFACE_RAISED.raw()
        });
    parent.container(KEY_PALETTE_SEARCH_BAR, search_desc, |bar| {
        bar.badge(
            KEY_PALETTE_PREFIX_BADGE,
            BadgeDesc::label(prefix_label(state.prefix)),
        );
        let display_query = if state.query.is_empty() {
            COPY_PALETTE_PLACEHOLDER
        } else {
            state.query.as_str()
        };
        bar.text(
            KEY_PALETTE_SEARCH_INPUT,
            display_query,
            TextStyle::sized(if metrics.compact { 12.0 } else { 13.0 }),
        );
    });
    parent.declare_semantic(
        KEY_PALETTE_SEARCH_INPUT,
        Role::Group,
        COPY_ACC_PALETTE_SEARCH,
    );
}

fn build_filter_bar(state: &CommandPaletteState, parent: &mut ViewBuilder<'_>) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    parent.container(KEY_PALETTE_FILTER_BAR, row_desc, |bar| {
        let prefixes = [
            SearchPrefix::All,
            SearchPrefix::CommandOnly,
            SearchPrefix::TrackOnly,
            SearchPrefix::PresetOnly,
        ];
        for (idx, p) in prefixes.iter().enumerate() {
            let active = state.prefix == *p;
            let btn = ButtonDesc::new(Rect::ZERO, prefix_label(*p))
                .with_variant(if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(prefix_label(*p));
            bar.button_action(
                indexed_palette_key(palette_key("daw_cmd_palette_prefix_btn"), idx),
                btn,
                CommandPaletteAction::ApplyPrefix(*p),
            );
        }
    });
}

fn build_results_list(
    state: &CommandPaletteState,
    metrics: CommandPaletteViewportMetrics,
    dark: bool,
    parent: &mut ViewBuilder<'_>,
) {
    let (_, stripped) = parse_prefix(&state.query);
    let is_empty_query = stripped.is_empty();

    let scroll_cfg = ScrollViewConfig {
        desc: Some(
            RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .height(Dim::px(metrics.list_height))
                .gap(4.0),
        ),
        ..ScrollViewConfig::vertical()
    };

    parent.scroll_view(KEY_PALETTE_RESULTS_SCROLL, scroll_cfg, |sv| {
        if state.cached_matches.is_empty() {
            let empty_desc = RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .padding(Edges::all(20.0))
                .gap(6.0)
                .fill(Token::SURFACE_SUNKEN.raw());
            sv.container(KEY_PALETTE_EMPTY_STATE, empty_desc, |empty| {
                empty.text(
                    palette_key("daw_cmd_palette_empty_title"),
                    COPY_PALETTE_EMPTY_TITLE,
                    TextStyle::sized(14.0),
                );
                empty.text(
                    palette_key("daw_cmd_palette_empty_hint"),
                    COPY_PALETTE_EMPTY_HINT,
                    TextStyle::sized(12.0),
                );
            });
            return;
        }

        let list_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .gap(4.0);
        sv.container(KEY_PALETTE_RESULTS_LIST, list_desc, |list| {
            let mut shown_recent_header = false;
            let mut shown_recommended_header = false;
            let mut shown_results_header = false;
            let mut last_category: Option<CommandCategory> = None;

            for (row_idx, matched) in state.cached_matches.iter().enumerate() {
                let Some(entry) = state.registry.get(matched.entry_index) else {
                    continue;
                };

                if is_empty_query {
                    if matched.matched_via_mru && !shown_recent_header {
                        shown_recent_header = true;
                        list.text(
                            palette_key("daw_cmd_palette_sec_recent"),
                            COPY_PALETTE_SECTION_RECENT,
                            TextStyle::sized(11.0),
                        );
                    } else if !matched.matched_via_mru && !shown_recommended_header {
                        shown_recommended_header = true;
                        list.text(
                            palette_key("daw_cmd_palette_sec_recommended"),
                            COPY_PALETTE_SECTION_RECOMMENDED,
                            TextStyle::sized(11.0),
                        );
                    }
                } else {
                    if !shown_results_header {
                        shown_results_header = true;
                        list.text(
                            palette_key("daw_cmd_palette_sec_results"),
                            COPY_PALETTE_SECTION_RESULTS,
                            TextStyle::sized(11.0),
                        );
                    }
                    if last_category != Some(entry.category) {
                        last_category = Some(entry.category);
                        list.text(
                            indexed_palette_key(palette_key("daw_cmd_palette_cat_hdr"), row_idx),
                            category_label(entry.category),
                            TextStyle::sized(11.0),
                        );
                    }
                }

                let selected = row_idx == state.selected_index;
                let row_key = indexed_palette_key(KEY_PALETTE_ROW_BASE, row_idx);
                let row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
                    .gap(8.0)
                    .fill(if selected {
                        Token::ACCENT_SOFT.raw()
                    } else if dark {
                        Token::SURFACE.raw()
                    } else {
                        Token::SURFACE_RAISED.raw()
                    });

                list.container(row_key, row_desc, |row| {
                    row.badge(
                        indexed_palette_key(palette_key("daw_cmd_palette_cat_badge"), row_idx),
                        BadgeDesc::label(category_label(entry.category)),
                    );

                    let text_col_desc = RawNodeDesc::container().column().flex_grow(1.0).gap(2.0);
                    row.container(
                        indexed_palette_key(palette_key("daw_cmd_palette_text_col"), row_idx),
                        text_col_desc,
                        |col| {
                            let title_row = RawNodeDesc::container().row().gap(1.0);
                            col.container(
                                indexed_palette_key(
                                    palette_key("daw_cmd_palette_title_row"),
                                    row_idx,
                                ),
                                title_row,
                                |tr| {
                                    let segments = split_title_segments(
                                        &entry.title,
                                        &matched.title_highlights,
                                    );
                                    for (seg_idx, (text_slice, is_hit)) in
                                        segments.into_iter().enumerate()
                                    {
                                        let span_key = indexed_palette_key(
                                            KEY_PALETTE_ROW_SPAN_BASE ^ (row_idx as u64 * 31),
                                            seg_idx,
                                        );
                                        if is_hit {
                                            let hl_desc = RawNodeDesc::container()
                                                .row()
                                                .padding(Edges::ltrb(2.0, 0.0, 2.0, 0.0))
                                                .fill(Token::PRIMARY_SOFT.raw());
                                            tr.container(span_key, hl_desc, |hl| {
                                                hl.text(
                                                    span_key ^ 0x55,
                                                    text_slice,
                                                    TextStyle::sized(13.0),
                                                );
                                            });
                                        } else {
                                            tr.text(span_key, text_slice, TextStyle::sized(13.0));
                                        }
                                    }
                                },
                            );
                            col.text(
                                indexed_palette_key(
                                    palette_key("daw_cmd_palette_subtitle"),
                                    row_idx,
                                ),
                                entry.subtitle.as_str(),
                                TextStyle::sized(11.0),
                            );
                        },
                    );

                    if matched.matched_via_mru {
                        row.badge(
                            indexed_palette_key(palette_key("daw_cmd_palette_mru_badge"), row_idx),
                            BadgeDesc::label(COPY_PALETTE_BADGE_MRU),
                        );
                    }

                    if let Some(hint) = &entry.shortcut_hint {
                        let caps = split_key_caps(hint);
                        let cap_row = RawNodeDesc::container().row().gap(3.0);
                        row.container(
                            indexed_palette_key(palette_key("daw_cmd_palette_sc_row"), row_idx),
                            cap_row,
                            |cr| {
                                for (c_idx, cap) in caps.iter().enumerate() {
                                    let cap_key = indexed_palette_key(
                                        palette_key("daw_cmd_palette_sc_cap")
                                            ^ (row_idx as u64 * 17),
                                        c_idx,
                                    );
                                    let cap_desc = RawNodeDesc::container()
                                        .row()
                                        .padding(Edges::ltrb(5.0, 2.0, 5.0, 2.0))
                                        .fill(keycap_fill(dark).raw());
                                    cr.container(cap_key, cap_desc, |c| {
                                        c.text(
                                            cap_key ^ 0x33,
                                            cap.as_str(),
                                            TextStyle::sized(11.0),
                                        );
                                    });
                                }
                            },
                        );
                    }
                });
                list.declare_semantic(row_key, Role::ListItem, entry.title.as_str());
            }
        });
        sv.declare_semantic(KEY_PALETTE_RESULTS_LIST, Role::List, COPY_ACC_PALETTE_LIST);
    });
}

fn build_footer(parent: &mut ViewBuilder<'_>) {
    let footer_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(12.0);
    parent.container(KEY_PALETTE_FOOTER, footer_desc, |footer| {
        footer.text(
            palette_key("daw_cmd_palette_hint_nav"),
            COPY_FOOTER_NAV,
            TextStyle::sized(11.0),
        );
        footer.text(
            palette_key("daw_cmd_palette_hint_page"),
            COPY_FOOTER_PAGE,
            TextStyle::sized(11.0),
        );
        footer.text(
            palette_key("daw_cmd_palette_hint_run"),
            COPY_FOOTER_RUN,
            TextStyle::sized(11.0),
        );
        footer.text(
            palette_key("daw_cmd_palette_hint_cancel"),
            COPY_FOOTER_CANCEL,
            TextStyle::sized(11.0),
        );
    });
}
