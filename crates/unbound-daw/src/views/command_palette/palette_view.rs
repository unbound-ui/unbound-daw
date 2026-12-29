use unbound_app::prelude::{
    Align, BadgeDesc, BadgeVariant, ButtonDesc, ButtonVariant, Dim, DividerDesc, Justify,
    NodeFlags, RawNodeDesc, Role, ScrollViewConfig, TextInputDesc, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::command_palette::copy::{
    COPY_ACC_PALETTE_DIALOG, COPY_ACC_PALETTE_LIST, COPY_ACC_PALETTE_SEARCH,
    COPY_PALETTE_CLEAR_FILTER, COPY_PALETTE_CLOSE, COPY_PALETTE_EMPTY_DESC,
    COPY_PALETTE_EMPTY_TITLE, COPY_PALETTE_EXECUTE, COPY_PALETTE_FOOTER_CLOSE,
    COPY_PALETTE_FOOTER_EXEC, COPY_PALETTE_FOOTER_NAV, COPY_PALETTE_FOOTER_PREFIX,
    COPY_PALETTE_SEARCH_PLACEHOLDER, COPY_PALETTE_SUBTITLE, COPY_PALETTE_TITLE,
    COPY_SECTION_RECENT, COPY_SECTION_RECOMMENDED, format_item_accessible_name,
    format_result_count,
};
use crate::views::command_palette::fuzzy::split_title_by_spans;
use crate::views::command_palette::state::{CommandPaletteState, KEY_PALETTE_SEARCH_INPUT};
use crate::views::command_palette::types::{
    CommandPaletteAction, CommandPaletteMode, CommandPaletteViewportMetrics, CommandScopeFilter,
    RankedCommand, palette_key,
};

pub const KEY_PALETTE_OVERLAY_ROOT: u64 = palette_key("daw_command_palette_overlay_root");
pub const KEY_PALETTE_CARD: u64 = palette_key("daw_command_palette_card");
pub const KEY_PALETTE_CLOSE_BTN: u64 = palette_key("daw_command_palette_close_btn");
pub const KEY_PALETTE_RESULTS_SCROLL: u64 = palette_key("daw_command_palette_results_scroll");
pub const KEY_PALETTE_RESULTS_LIST: u64 = palette_key("daw_command_palette_results_list");
pub const KEY_PALETTE_FOOTER: u64 = palette_key("daw_command_palette_footer");

const KEY_PALETTE_SCOPE_BASE: u64 = palette_key("daw_command_palette_scope_btn");
const KEY_PALETTE_ROW_BASE: u64 = palette_key("daw_command_palette_result_row");
const KEY_PALETTE_ROW_EXEC_BASE: u64 = palette_key("daw_command_palette_row_exec");
const KEY_PALETTE_ROW_SEG_BASE: u64 = palette_key("daw_command_palette_row_seg");
const KEY_PALETTE_ROW_KEYCAP_BASE: u64 = palette_key("daw_command_palette_row_keycap");
const KEY_PALETTE_SECTION_BASE: u64 = palette_key("daw_command_palette_section_hdr");

pub fn build_command_palette_overlay(
    state: &CommandPaletteState,
    metrics: CommandPaletteViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    if state.mode != CommandPaletteMode::CommandSearch {
        return;
    }

    let results = state.visible_results();
    let (active_scope, active_term) = state.effective_scope_and_term();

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

    view.container(KEY_PALETTE_OVERLAY_ROOT, scrim_desc, |scrim| {
        let card_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(metrics.palette_card_width))
            .height(Dim::px(metrics.palette_card_max_height))
            .fill(Token::SURFACE_RAISED.raw())
            .border(Token::OUTLINE_STRONG.raw(), 1.0)
            .radius(12.0)
            .shadow(Token::SHADOW.raw().into(), 24.0, 8.0)
            .padding(Edges::ltrb(14.0, 12.0, 14.0, 10.0))
            .gap(8.0)
            .flags(NodeFlags::CLIP);

        scrim.container(KEY_PALETTE_CARD, card_desc, |card| {
            build_header(results.len(), metrics.compact_layout, card);
            build_search_bar(state, card);
            build_scope_filter_row(active_scope, card);
            card.divider(ui_key!("daw_command_palette_div_top"), DividerDesc::rule());
            build_results_scroll(
                &results,
                state.selected_index,
                active_term.is_empty(),
                metrics,
                card,
            );
            card.divider(
                ui_key!("daw_command_palette_div_bottom"),
                DividerDesc::rule(),
            );
            build_footer(metrics.compact_layout, card);
        });

        scrim.declare_semantic(KEY_PALETTE_CARD, Role::Dialog, COPY_ACC_PALETTE_DIALOG);
    });
}

fn build_header(result_count: usize, compact: bool, card: &mut ViewBuilder<'_>) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .gap(8.0);
    card.container(ui_key!("daw_command_palette_header"), header_desc, |row| {
        let left_desc = RawNodeDesc::container().row().align(Align::Center).gap(8.0);
        row.container(
            ui_key!("daw_command_palette_header_left"),
            left_desc,
            |left| {
                left.text(
                    ui_key!("daw_command_palette_title"),
                    COPY_PALETTE_TITLE,
                    TextStyle::sized(if compact { 14.0 } else { 15.0 }),
                );
                left.badge(
                    ui_key!("daw_command_palette_count_badge"),
                    BadgeDesc::tag(format_result_count(result_count)).subtle_rect(),
                );
            },
        );

        let close_btn = ButtonDesc::new(Rect::ZERO, COPY_PALETTE_CLOSE)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_PALETTE_CLOSE);
        row.button_action(
            KEY_PALETTE_CLOSE_BTN,
            close_btn,
            CommandPaletteAction::Close,
        );
    });

    if !compact {
        card.text(
            ui_key!("daw_command_palette_subtitle"),
            COPY_PALETTE_SUBTITLE,
            TextStyle::sized(11.5),
        );
    }
}

fn build_search_bar(state: &CommandPaletteState, card: &mut ViewBuilder<'_>) {
    let input_desc = TextInputDesc::new(Rect::ZERO)
        .with_value(state.query.clone())
        .with_placeholder(COPY_PALETTE_SEARCH_PLACEHOLDER)
        .with_accessible_name(COPY_ACC_PALETTE_SEARCH)
        .clearable(true);
    card.text_input_fill(KEY_PALETTE_SEARCH_INPUT, input_desc);
}

fn build_scope_filter_row(active_scope: CommandScopeFilter, card: &mut ViewBuilder<'_>) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .align(Align::Center)
        .gap(6.0);
    card.container(ui_key!("daw_command_palette_scope_row"), row_desc, |row| {
        for (idx, scope) in CommandScopeFilter::ALL.into_iter().enumerate() {
            let is_active = scope == active_scope;
            let label = match scope.prefix_char() {
                Some(prefix) => format!("{prefix} {}", scope.label()),
                None => scope.label().to_string(),
            };
            let btn = ButtonDesc::new(Rect::ZERO, label)
                .with_variant(if is_active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(scope.label());
            row.button_action(
                KEY_PALETTE_SCOPE_BASE ^ (idx as u64 + 1),
                btn,
                CommandPaletteAction::SelectScopeFilter(scope),
            );
        }
    });
}

fn build_results_scroll(
    results: &[RankedCommand],
    selected_index: usize,
    is_default_view: bool,
    metrics: CommandPaletteViewportMetrics,
    card: &mut ViewBuilder<'_>,
) {
    let scroll_cfg = ScrollViewConfig {
        desc: Some(
            RawNodeDesc::container()
                .width(Dim::percent(100.0))
                .height(Dim::px(metrics.palette_list_height))
                .flags(NodeFlags::CLIP),
        ),
        ..ScrollViewConfig::vertical()
    };

    card.scroll_view(KEY_PALETTE_RESULTS_SCROLL, scroll_cfg, |sv| {
        let list_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .gap(4.0)
            .padding(Edges::ltrb(0.0, 2.0, 4.0, 2.0));

        sv.container(KEY_PALETTE_RESULTS_LIST, list_desc, |list| {
            if results.is_empty() {
                build_empty_state(list);
                return;
            }

            let mut last_section: Option<&'static str> = None;
            for (idx, item) in results.iter().enumerate() {
                let section = result_section_label(item, is_default_view);
                if last_section != Some(section) {
                    last_section = Some(section);
                    list.text(
                        KEY_PALETTE_SECTION_BASE ^ (idx as u64 + 1),
                        section,
                        TextStyle::sized(11.0),
                    );
                }
                build_result_row(
                    item,
                    idx,
                    idx == selected_index,
                    metrics.compact_layout,
                    list,
                );
            }
        });

        sv.declare_semantic(KEY_PALETTE_RESULTS_LIST, Role::List, COPY_ACC_PALETTE_LIST);
    });
}

fn result_section_label(item: &RankedCommand, is_default_view: bool) -> &'static str {
    if is_default_view {
        if item.is_recent {
            COPY_SECTION_RECENT
        } else if item.entry.recommended {
            COPY_SECTION_RECOMMENDED
        } else {
            item.entry.category.label()
        }
    } else {
        item.entry.category.label()
    }
}

fn build_result_row(
    item: &RankedCommand,
    idx: usize,
    selected: bool,
    compact: bool,
    list: &mut ViewBuilder<'_>,
) {
    let row_key = KEY_PALETTE_ROW_BASE ^ (idx as u64 + 1);
    let mut row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(if selected {
            Token::PRIMARY_SOFT.raw()
        } else {
            Token::SURFACE.raw()
        })
        .radius(8.0)
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .gap(8.0)
        .flags(NodeFlags::CLIP);
    if selected {
        row_desc = row_desc.border(Token::ACCENT.raw(), 1.0);
    }

    list.container(row_key, row_desc, |row| {
        let left_desc = RawNodeDesc::container()
            .column()
            .flex_grow(1.0)
            .gap(2.0)
            .flags(NodeFlags::CLIP);
        row.container(
            ui_key!("daw_command_palette_row_left") ^ (idx as u64 + 1),
            left_desc,
            |left| {
                let title_row_desc = RawNodeDesc::container().row().align(Align::Center).gap(4.0);
                left.container(
                    ui_key!("daw_command_palette_row_title") ^ (idx as u64 + 1),
                    title_row_desc,
                    |title_row| {
                        title_row.badge(
                            ui_key!("daw_command_palette_row_cat") ^ (idx as u64 + 1),
                            BadgeDesc::tag(item.entry.category.label()).subtle_rect(),
                        );
                        let segments = split_title_by_spans(&item.entry.title, &item.matched_spans);
                        for (seg_idx, (text, highlighted)) in segments.into_iter().enumerate() {
                            let seg_key = KEY_PALETTE_ROW_SEG_BASE
                                ^ (((idx as u64 + 1) << 12) | (seg_idx as u64 + 1));
                            if highlighted {
                                title_row.badge(
                                    seg_key,
                                    BadgeDesc::tag(text).variant(BadgeVariant::Primary),
                                );
                            } else {
                                title_row.text(seg_key, text, TextStyle::sized(13.0));
                            }
                        }
                    },
                );

                if !compact && !item.entry.subtitle.is_empty() {
                    left.text(
                        ui_key!("daw_command_palette_row_sub") ^ (idx as u64 + 1),
                        item.entry.subtitle.clone(),
                        TextStyle::sized(11.0),
                    );
                }
            },
        );

        let right_desc = RawNodeDesc::container().row().align(Align::Center).gap(6.0);
        row.container(
            ui_key!("daw_command_palette_row_right") ^ (idx as u64 + 1),
            right_desc,
            |right| {
                if let Some(hint) = &item.entry.shortcut_hint {
                    right.badge(
                        KEY_PALETTE_ROW_KEYCAP_BASE ^ (idx as u64 + 1),
                        BadgeDesc::tag(hint.clone())
                            .subtle_rect()
                            .with_border(Token::OUTLINE),
                    );
                }
                let exec_btn = ButtonDesc::new(Rect::ZERO, COPY_PALETTE_EXECUTE)
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format_item_accessible_name(
                        item.entry.category.label(),
                        &item.entry.title,
                        item.entry.shortcut_hint.as_deref(),
                    ));
                right.button_action(
                    KEY_PALETTE_ROW_EXEC_BASE ^ (idx as u64 + 1),
                    exec_btn,
                    CommandPaletteAction::ExecuteById(item.entry.id.clone()),
                );
            },
        );
    });

    list.declare_semantic(
        row_key,
        Role::ListItem,
        format_item_accessible_name(
            item.entry.category.label(),
            &item.entry.title,
            item.entry.shortcut_hint.as_deref(),
        ),
    );
}

fn build_empty_state(list: &mut ViewBuilder<'_>) {
    let empty_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .radius(8.0)
        .padding(Edges::ltrb(16.0, 20.0, 16.0, 20.0))
        .align(Align::Center)
        .gap(8.0);
    list.container(ui_key!("daw_command_palette_empty"), empty_desc, |empty| {
        empty.text(
            ui_key!("daw_command_palette_empty_title"),
            COPY_PALETTE_EMPTY_TITLE,
            TextStyle::sized(14.0),
        );
        empty.text(
            ui_key!("daw_command_palette_empty_desc"),
            COPY_PALETTE_EMPTY_DESC,
            TextStyle::sized(12.0),
        );
        let clear_btn = ButtonDesc::new(Rect::ZERO, COPY_PALETTE_CLEAR_FILTER)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_PALETTE_CLEAR_FILTER);
        empty.button_action(
            ui_key!("daw_command_palette_clear_btn"),
            clear_btn,
            CommandPaletteAction::ClearQuery,
        );
    });
}

fn build_footer(compact: bool, card: &mut ViewBuilder<'_>) {
    let footer_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .gap(8.0);
    card.container(KEY_PALETTE_FOOTER, footer_desc, |footer| {
        let hints = if compact {
            format!("{COPY_PALETTE_FOOTER_NAV} · {COPY_PALETTE_FOOTER_EXEC}")
        } else {
            format!(
                "{COPY_PALETTE_FOOTER_NAV} · {COPY_PALETTE_FOOTER_EXEC} · {COPY_PALETTE_FOOTER_CLOSE}"
            )
        };
        footer.text(
            ui_key!("daw_command_palette_footer_hints"),
            hints,
            TextStyle::sized(11.0),
        );
        if !compact {
            footer.text(
                ui_key!("daw_command_palette_footer_prefix"),
                COPY_PALETTE_FOOTER_PREFIX,
                TextStyle::sized(11.0),
            );
        }
    });
}
