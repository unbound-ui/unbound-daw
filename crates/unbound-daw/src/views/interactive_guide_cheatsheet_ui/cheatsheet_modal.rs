use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::interactive_guide_cheatsheet_ui::copy::{
    COPY_CHEATSHEET_BTN_CLOSE, COPY_CHEATSHEET_EMPTY_RESULT, COPY_CHEATSHEET_FOOTER_HINT,
    COPY_CHEATSHEET_MATCH_TAG, COPY_CHEATSHEET_PLATFORM_MACOS, COPY_CHEATSHEET_PLATFORM_WIN_LINUX,
    COPY_CHEATSHEET_SEARCH_PLACEHOLDER, COPY_CHEATSHEET_TITLE, category_label_zh,
    format_match_count_zh, format_page_indicator_zh,
};
use crate::views::interactive_guide_cheatsheet_ui::state::{
    CHEATSHEET_COLUMNS, CHEATSHEET_MAX_VISIBLE_CARDS, GuideCheatsheetAction,
    InteractiveGuideCheatsheetState, KeyPlatform, ShortcutCategory,
};
use crate::views::interactive_guide_cheatsheet_ui::theme_bridge::GuideCheatsheetColors;

pub const CATEGORY_TAB_COUNT: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CheatsheetModalLayout {
    pub viewport: Rect,
    pub modal_rect: Rect,
    pub header_rect: Rect,
    pub title_rect: Rect,
    pub platform_win_rect: Rect,
    pub platform_mac_rect: Rect,
    pub close_btn_rect: Rect,
    pub search_rect: Rect,
    pub tabs_bar_rect: Rect,
    pub tab_rects: [Rect; CATEGORY_TAB_COUNT],
    pub grid_rect: Rect,
    pub footer_rect: Rect,
    pub prev_page_rect: Rect,
    pub next_page_rect: Rect,
}

fn filled_rect(rect: Rect, fill: Draw2dColor, stroke: Draw2dColor) -> Draw2dCommand {
    Draw2dCommand::Rect {
        rect,
        fill,
        stroke,
        stroke_width: 0.0,
        opacity: 1.0,
    }
}

fn rounded_box(
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) -> Draw2dCommand {
    Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    }
}

#[must_use]
pub const fn category_for_tab_index(index: usize) -> Option<ShortcutCategory> {
    match index {
        1 => Some(ShortcutCategory::Transport),
        2 => Some(ShortcutCategory::ArrangementEdit),
        3 => Some(ShortcutCategory::PianoRollMidi),
        4 => Some(ShortcutCategory::MixerRouting),
        5 => Some(ShortcutCategory::WorkspaceNavigation),
        6 => Some(ShortcutCategory::ProjectFile),
        _ => None,
    }
}

fn clamp_rect_to_bounds(rect: Rect, bounds: Rect) -> Rect {
    let x = rect
        .origin
        .x
        .clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let y = rect
        .origin
        .y
        .clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - x).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - y).max(0.0);
    Rect::new(
        x,
        y,
        rect.size.x.clamp(0.0, max_w),
        rect.size.y.clamp(0.0, max_h),
    )
}

fn point_in_rect(point: Vec2, rect: Rect) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn compute_cheatsheet_modal_layout(viewport_size: Vec2) -> CheatsheetModalLayout {
    let vw = viewport_size.x.max(480.0);
    let vh = viewport_size.y.max(360.0);
    let viewport = Rect::new(0.0, 0.0, vw, vh);

    let modal_w = (vw * 0.78).clamp(440.0, 1120.0).min(vw - 24.0);
    let modal_h = (vh * 0.78).clamp(320.0, 740.0).min(vh - 24.0);
    let modal_x = ((vw - modal_w) * 0.5).max(0.0);
    let modal_y = ((vh - modal_h) * 0.5).max(0.0);
    let modal_rect = clamp_rect_to_bounds(Rect::new(modal_x, modal_y, modal_w, modal_h), viewport);

    let pad = 16.0_f32;
    let inner_x = modal_rect.origin.x + pad;
    let inner_w = (modal_rect.size.x - pad * 2.0).max(0.0);

    let header_rect = clamp_rect_to_bounds(
        Rect::new(
            modal_rect.origin.x,
            modal_rect.origin.y,
            modal_rect.size.x,
            48.0,
        ),
        modal_rect,
    );

    let close_w = 64.0_f32;
    let close_btn_rect = clamp_rect_to_bounds(
        Rect::new(
            modal_rect.origin.x + modal_rect.size.x - pad - close_w,
            modal_rect.origin.y + 10.0,
            close_w,
            28.0,
        ),
        header_rect,
    );
    let plat_w = 136.0_f32;
    let platform_mac_rect = clamp_rect_to_bounds(
        Rect::new(
            close_btn_rect.origin.x - 10.0 - plat_w,
            modal_rect.origin.y + 10.0,
            plat_w,
            28.0,
        ),
        header_rect,
    );
    let platform_win_rect = clamp_rect_to_bounds(
        Rect::new(
            platform_mac_rect.origin.x - 6.0 - plat_w,
            modal_rect.origin.y + 10.0,
            plat_w,
            28.0,
        ),
        header_rect,
    );
    let title_rect = clamp_rect_to_bounds(
        Rect::new(
            inner_x,
            modal_rect.origin.y + 12.0,
            (platform_win_rect.origin.x - inner_x - 12.0).max(80.0),
            24.0,
        ),
        header_rect,
    );

    let search_rect = clamp_rect_to_bounds(
        Rect::new(
            inner_x,
            header_rect.origin.y + header_rect.size.y + 10.0,
            inner_w,
            32.0,
        ),
        modal_rect,
    );

    let tabs_bar_rect = clamp_rect_to_bounds(
        Rect::new(
            inner_x,
            search_rect.origin.y + search_rect.size.y + 8.0,
            inner_w,
            28.0,
        ),
        modal_rect,
    );

    let tab_gap = 6.0_f32;
    let tab_w = ((inner_w - tab_gap * (CATEGORY_TAB_COUNT as f32 - 1.0))
        / CATEGORY_TAB_COUNT as f32)
        .max(40.0);
    let mut tab_rects = [Rect::ZERO; CATEGORY_TAB_COUNT];
    for (idx, slot) in tab_rects.iter_mut().enumerate() {
        let tx = tabs_bar_rect.origin.x + (tab_w + tab_gap) * idx as f32;
        *slot = clamp_rect_to_bounds(
            Rect::new(tx, tabs_bar_rect.origin.y, tab_w, tabs_bar_rect.size.y),
            tabs_bar_rect,
        );
    }

    let footer_h = 34.0_f32;
    let footer_rect = clamp_rect_to_bounds(
        Rect::new(
            modal_rect.origin.x,
            modal_rect.origin.y + modal_rect.size.y - footer_h,
            modal_rect.size.x,
            footer_h,
        ),
        modal_rect,
    );
    let page_btn_w = 64.0_f32;
    let next_page_rect = clamp_rect_to_bounds(
        Rect::new(
            footer_rect.origin.x + footer_rect.size.x - pad - page_btn_w,
            footer_rect.origin.y + 5.0,
            page_btn_w,
            24.0,
        ),
        footer_rect,
    );
    let prev_page_rect = clamp_rect_to_bounds(
        Rect::new(
            next_page_rect.origin.x - 8.0 - page_btn_w,
            footer_rect.origin.y + 5.0,
            page_btn_w,
            24.0,
        ),
        footer_rect,
    );

    let grid_top = tabs_bar_rect.origin.y + tabs_bar_rect.size.y + 10.0;
    let grid_bottom = (footer_rect.origin.y - 8.0).max(grid_top);
    let grid_rect = clamp_rect_to_bounds(
        Rect::new(
            inner_x,
            grid_top,
            inner_w,
            (grid_bottom - grid_top).max(0.0),
        ),
        modal_rect,
    );

    CheatsheetModalLayout {
        viewport,
        modal_rect,
        header_rect,
        title_rect,
        platform_win_rect,
        platform_mac_rect,
        close_btn_rect,
        search_rect,
        tabs_bar_rect,
        tab_rects,
        grid_rect,
        footer_rect,
        prev_page_rect,
        next_page_rect,
    }
}

#[must_use]
pub fn hit_test_cheatsheet_modal(
    state: &InteractiveGuideCheatsheetState,
    viewport_size: Vec2,
    point: Vec2,
) -> Option<GuideCheatsheetAction> {
    if !state.cheatsheet_visible {
        return None;
    }
    let layout = compute_cheatsheet_modal_layout(viewport_size);
    if !point_in_rect(point, layout.modal_rect) {
        return Some(GuideCheatsheetAction::SetCheatsheetVisible(false));
    }
    if point_in_rect(point, layout.close_btn_rect) {
        return Some(GuideCheatsheetAction::SetCheatsheetVisible(false));
    }
    if point_in_rect(point, layout.platform_win_rect) {
        return Some(GuideCheatsheetAction::SetPlatform(KeyPlatform::WinLinux));
    }
    if point_in_rect(point, layout.platform_mac_rect) {
        return Some(GuideCheatsheetAction::SetPlatform(KeyPlatform::MacOs));
    }
    if point_in_rect(point, layout.prev_page_rect) {
        return Some(GuideCheatsheetAction::PrevCheatsheetPage);
    }
    if point_in_rect(point, layout.next_page_rect) {
        return Some(GuideCheatsheetAction::NextCheatsheetPage);
    }
    for (idx, rect) in layout.tab_rects.iter().enumerate() {
        if point_in_rect(point, *rect) {
            return Some(GuideCheatsheetAction::SelectShortcutCategory(
                category_for_tab_index(idx),
            ));
        }
    }
    None
}

pub fn render_cheatsheet_modal(
    state: &InteractiveGuideCheatsheetState,
    viewport_size: Vec2,
    colors: &GuideCheatsheetColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> (usize, usize) {
    if !state.cheatsheet_visible {
        return (0, 0);
    }
    let start_len = cmds.len();
    let layout = compute_cheatsheet_modal_layout(viewport_size);
    let mut highlighted_cards: usize = 0;

    cmds.push(filled_rect(
        layout.viewport,
        GuideCheatsheetColors::draw2d_alpha(colors.backdrop_base, 176),
        GuideCheatsheetColors::draw2d(colors.border_subtle),
    ));
    cmds.push(rounded_box(
        layout.modal_rect,
        12.0,
        GuideCheatsheetColors::draw2d(colors.panel_bg),
        GuideCheatsheetColors::draw2d(colors.border_strong),
        1.0,
    ));
    cmds.push(rounded_box(
        layout.header_rect,
        12.0,
        GuideCheatsheetColors::draw2d(colors.card_bg),
        GuideCheatsheetColors::draw2d(colors.border_subtle),
        0.0,
    ));

    cmds.push(Draw2dCommand::text(
        layout.title_rect,
        COPY_CHEATSHEET_TITLE,
        15.0,
        GuideCheatsheetColors::draw2d(colors.text_primary),
    ));

    let win_active = state.platform == KeyPlatform::WinLinux;
    cmds.push(rounded_box(
        layout.platform_win_rect,
        6.0,
        GuideCheatsheetColors::draw2d(if win_active {
            colors.accent_primary
        } else {
            colors.card_elevated_bg
        }),
        GuideCheatsheetColors::draw2d(colors.control_border),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        layout.platform_win_rect,
        COPY_CHEATSHEET_PLATFORM_WIN_LINUX,
        11.0,
        GuideCheatsheetColors::draw2d(if win_active {
            colors.text_on_accent
        } else {
            colors.text_secondary
        }),
    ));

    let mac_active = state.platform == KeyPlatform::MacOs;
    cmds.push(rounded_box(
        layout.platform_mac_rect,
        6.0,
        GuideCheatsheetColors::draw2d(if mac_active {
            colors.accent_primary
        } else {
            colors.card_elevated_bg
        }),
        GuideCheatsheetColors::draw2d(colors.control_border),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        layout.platform_mac_rect,
        COPY_CHEATSHEET_PLATFORM_MACOS,
        11.0,
        GuideCheatsheetColors::draw2d(if mac_active {
            colors.text_on_accent
        } else {
            colors.text_secondary
        }),
    ));

    cmds.push(rounded_box(
        layout.close_btn_rect,
        6.0,
        GuideCheatsheetColors::draw2d(colors.card_elevated_bg),
        GuideCheatsheetColors::draw2d(colors.control_border),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        layout.close_btn_rect,
        COPY_CHEATSHEET_BTN_CLOSE,
        12.0,
        GuideCheatsheetColors::draw2d(colors.text_primary),
    ));

    cmds.push(rounded_box(
        layout.search_rect,
        6.0,
        GuideCheatsheetColors::draw2d(colors.search_bg),
        GuideCheatsheetColors::draw2d(colors.control_border),
        1.0,
    ));
    let all_matches = state.filtered_shortcuts();
    let count_text = format_match_count_zh(all_matches.len(), state.shortcuts.len());
    let search_text_rect = clamp_rect_to_bounds(
        Rect::new(
            layout.search_rect.origin.x + 10.0,
            layout.search_rect.origin.y + 6.0,
            (layout.search_rect.size.x - 160.0).max(80.0),
            20.0,
        ),
        layout.search_rect,
    );
    if state.search_query.trim().is_empty() {
        cmds.push(Draw2dCommand::text(
            search_text_rect,
            COPY_CHEATSHEET_SEARCH_PLACEHOLDER,
            12.0,
            GuideCheatsheetColors::draw2d(colors.text_disabled),
        ));
    } else {
        cmds.push(Draw2dCommand::text(
            search_text_rect,
            state.search_query.as_str(),
            12.0,
            GuideCheatsheetColors::draw2d(colors.text_primary),
        ));
    }
    let count_rect = clamp_rect_to_bounds(
        Rect::new(
            layout.search_rect.origin.x + (layout.search_rect.size.x - 144.0).max(0.0),
            layout.search_rect.origin.y + 6.0,
            134.0,
            20.0,
        ),
        layout.search_rect,
    );
    cmds.push(Draw2dCommand::text(
        count_rect,
        count_text,
        11.0,
        GuideCheatsheetColors::draw2d(colors.text_secondary),
    ));

    for (idx, rect) in layout.tab_rects.iter().enumerate() {
        let cat = category_for_tab_index(idx);
        let selected = state.selected_category == cat;
        cmds.push(rounded_box(
            *rect,
            5.0,
            GuideCheatsheetColors::draw2d(if selected {
                colors.accent_primary
            } else {
                colors.card_bg
            }),
            GuideCheatsheetColors::draw2d(if selected {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            1.0,
        ));
        cmds.push(Draw2dCommand::text(
            *rect,
            category_label_zh(cat),
            11.0,
            GuideCheatsheetColors::draw2d(if selected {
                colors.text_on_accent
            } else {
                colors.text_secondary
            }),
        ));
    }

    let visible = state.visible_shortcuts_page();
    if visible.is_empty() {
        let empty_rect = clamp_rect_to_bounds(
            Rect::new(
                layout.grid_rect.origin.x + 16.0,
                layout.grid_rect.origin.y + 24.0,
                (layout.grid_rect.size.x - 32.0).max(40.0),
                28.0,
            ),
            layout.grid_rect,
        );
        cmds.push(Draw2dCommand::text(
            empty_rect,
            COPY_CHEATSHEET_EMPTY_RESULT,
            13.0,
            GuideCheatsheetColors::draw2d(colors.text_secondary),
        ));
    } else {
        let cols = CHEATSHEET_COLUMNS;
        let col_gap = 10.0_f32;
        let row_gap = 6.0_f32;
        let col_w =
            ((layout.grid_rect.size.x - col_gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
        let row_count = visible.len().div_ceil(cols).max(1);
        let row_h = ((layout.grid_rect.size.y - row_gap * (row_count as f32 - 1.0))
            / row_count as f32)
            .clamp(22.0, 56.0);

        for (slot_idx, item) in visible
            .iter()
            .take(CHEATSHEET_MAX_VISIBLE_CARDS)
            .enumerate()
        {
            let Some(entry) = state.shortcuts.get(item.entry_index) else {
                continue;
            };
            let col = slot_idx % cols;
            let row = slot_idx / cols;
            let cx = layout.grid_rect.origin.x + (col_w + col_gap) * col as f32;
            let cy = layout.grid_rect.origin.y + (row_h + row_gap) * row as f32;
            if cy + row_h > layout.grid_rect.origin.y + layout.grid_rect.size.y + 0.5 {
                break;
            }
            let card_rect = clamp_rect_to_bounds(Rect::new(cx, cy, col_w, row_h), layout.grid_rect);
            let card_bg = if item.matched_by_query {
                highlighted_cards += 1;
                colors.selection_fill
            } else {
                colors.card_bg
            };
            let card_border = if item.matched_by_query {
                colors.selection_border
            } else {
                colors.border_subtle
            };
            cmds.push(rounded_box(
                card_rect,
                6.0,
                GuideCheatsheetColors::draw2d(card_bg),
                GuideCheatsheetColors::draw2d(card_border),
                1.0,
            ));

            if item.matched_by_query {
                let accent_bar = clamp_rect_to_bounds(
                    Rect::new(
                        card_rect.origin.x,
                        card_rect.origin.y + 3.0,
                        3.0,
                        (card_rect.size.y - 6.0).max(0.0),
                    ),
                    card_rect,
                );
                cmds.push(filled_rect(
                    accent_bar,
                    GuideCheatsheetColors::draw2d(colors.accent_primary),
                    GuideCheatsheetColors::draw2d(colors.accent_primary),
                ));
            }

            let combo = entry.key_combo_for(state.platform);
            let keycap_w = ((combo.chars().count() as f32) * 8.0 + 18.0).clamp(42.0, 128.0);
            let keycap_h = (card_rect.size.y - 8.0).clamp(18.0, 26.0);
            let keycap_rect = clamp_rect_to_bounds(
                Rect::new(
                    card_rect.origin.x + (card_rect.size.x - keycap_w - 8.0).max(0.0),
                    card_rect.origin.y + ((card_rect.size.y - keycap_h) * 0.5).max(0.0),
                    keycap_w,
                    keycap_h,
                ),
                card_rect,
            );
            cmds.push(rounded_box(
                keycap_rect,
                4.0,
                GuideCheatsheetColors::draw2d(colors.keycap_bg),
                GuideCheatsheetColors::draw2d(colors.keycap_border),
                1.0,
            ));
            cmds.push(Draw2dCommand::text(
                keycap_rect,
                combo,
                11.0,
                GuideCheatsheetColors::draw2d(colors.text_primary),
            ));

            let title_x = card_rect.origin.x + 10.0;
            let title_w = (keycap_rect.origin.x - title_x - 8.0).max(40.0);
            let title_h = if card_rect.size.y >= 36.0 {
                18.0
            } else {
                (card_rect.size.y - 4.0).max(12.0)
            };
            let title_rect = clamp_rect_to_bounds(
                Rect::new(title_x, card_rect.origin.y + 4.0, title_w, title_h),
                card_rect,
            );
            let title_text = if item.matched_by_query {
                format!("{} · {COPY_CHEATSHEET_MATCH_TAG}", entry.action_title_zh)
            } else {
                entry.action_title_zh.clone()
            };
            cmds.push(Draw2dCommand::text(
                title_rect,
                title_text,
                12.0,
                GuideCheatsheetColors::draw2d(colors.text_primary),
            ));

            if card_rect.size.y >= 38.0 {
                let desc_rect = clamp_rect_to_bounds(
                    Rect::new(
                        title_x,
                        title_rect.origin.y + title_rect.size.y + 1.0,
                        title_w,
                        (card_rect.origin.y + card_rect.size.y
                            - (title_rect.origin.y + title_rect.size.y)
                            - 3.0)
                            .max(10.0),
                    ),
                    card_rect,
                );
                cmds.push(Draw2dCommand::text(
                    desc_rect,
                    entry.description_zh.as_str(),
                    10.0,
                    GuideCheatsheetColors::draw2d(colors.text_secondary),
                ));
            }
        }
    }

    cmds.push(filled_rect(
        layout.footer_rect,
        GuideCheatsheetColors::draw2d(colors.card_bg),
        GuideCheatsheetColors::draw2d(colors.border_subtle),
    ));
    let hint_rect = clamp_rect_to_bounds(
        Rect::new(
            layout.footer_rect.origin.x + 16.0,
            layout.footer_rect.origin.y + 8.0,
            (layout.prev_page_rect.origin.x - layout.footer_rect.origin.x - 120.0).max(80.0),
            18.0,
        ),
        layout.footer_rect,
    );
    cmds.push(Draw2dCommand::text(
        hint_rect,
        COPY_CHEATSHEET_FOOTER_HINT,
        11.0,
        GuideCheatsheetColors::draw2d(colors.text_secondary),
    ));

    let total_pages = state.total_cheatsheet_pages();
    let page_text = format_page_indicator_zh(state.cheatsheet_page + 1, total_pages);
    let page_rect = clamp_rect_to_bounds(
        Rect::new(
            layout.prev_page_rect.origin.x - 96.0,
            layout.footer_rect.origin.y + 8.0,
            88.0,
            18.0,
        ),
        layout.footer_rect,
    );
    cmds.push(Draw2dCommand::text(
        page_rect,
        page_text,
        11.0,
        GuideCheatsheetColors::draw2d(colors.text_secondary),
    ));

    cmds.push(rounded_box(
        layout.prev_page_rect,
        4.0,
        GuideCheatsheetColors::draw2d(colors.card_elevated_bg),
        GuideCheatsheetColors::draw2d(colors.control_border),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        layout.prev_page_rect,
        "上一页",
        11.0,
        GuideCheatsheetColors::draw2d(colors.text_primary),
    ));
    cmds.push(rounded_box(
        layout.next_page_rect,
        4.0,
        GuideCheatsheetColors::draw2d(colors.card_elevated_bg),
        GuideCheatsheetColors::draw2d(colors.control_border),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        layout.next_page_rect,
        "下一页",
        11.0,
        GuideCheatsheetColors::draw2d(colors.text_primary),
    ));

    (cmds.len().saturating_sub(start_len), highlighted_cards)
}
