use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::offline_review_bundle_ui::copy::{
    COPY_BTN_NEXT_PAGE, COPY_BTN_PREV_PAGE, UI_COPY_CATALOG, format_bundle_meta_zh,
    format_page_indicator_zh, format_summary_counts_zh,
};
use crate::views::offline_review_bundle_ui::layout::{
    OfflineReviewLayout, compute_offline_review_layout,
};
use crate::views::offline_review_bundle_ui::state::{
    MAX_DRAW2D_PRIMITIVES_W5, OfflineReviewBundleViewModel, OfflineReviewColors, ReviewFilterStatus,
};

pub type Draw2dCommandList = Vec<Draw2dCommand>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OfflineReviewRenderStats {
    pub background_primitives: usize,
    pub header_primitives: usize,
    pub tab_primitives: usize,
    pub table_primitives: usize,
    pub row_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
    pub rendered_rows: usize,
}

fn filled_rect(
    rect: Rect,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) -> Draw2dCommand {
    Draw2dCommand::Rect {
        rect,
        fill,
        stroke,
        stroke_width,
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

fn divider_line(x1: f32, y: f32, x2: f32, color: Draw2dColor) -> Draw2dCommand {
    Draw2dCommand::Line {
        start: Vec2::new(x1, y),
        end: Vec2::new(x2, y),
        color,
        width: 1.0,
        opacity: 1.0,
    }
}

fn push_button(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    label: &str,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    text_color: Draw2dColor,
) {
    cmds.push(rounded_box(rect, 6.0, fill, stroke, 1.0));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 7.0,
            (rect.size.x - 12.0).max(8.0),
            16.0,
        ),
        label,
        11.0,
        text_color,
    ));
}

fn render_header(
    cmds: &mut Draw2dCommandList,
    layout: &OfflineReviewLayout,
    colors: &OfflineReviewColors,
    vm: &OfflineReviewBundleViewModel,
) -> usize {
    let start = cmds.len();
    cmds.push(rounded_box(
        layout.header_rect,
        8.0,
        OfflineReviewColors::draw2d(colors.panel_bg),
        OfflineReviewColors::draw2d(colors.border_subtle),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        layout.title_rect,
        UI_COPY_CATALOG.title,
        16.0,
        OfflineReviewColors::draw2d(colors.text_primary),
    ));
    let meta = format_bundle_meta_zh(&vm.bundle_id, vm.session_revision, &vm.digest_short);
    cmds.push(Draw2dCommand::text(
        layout.subtitle_rect,
        meta,
        11.0,
        OfflineReviewColors::draw2d(colors.text_secondary),
    ));
    let summary = format_summary_counts_zh(vm.open_count, vm.resolved_count, vm.rows.len());
    cmds.push(rounded_box(
        layout.summary_rect,
        6.0,
        OfflineReviewColors::draw2d(colors.card_bg),
        OfflineReviewColors::draw2d(colors.border_subtle),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.summary_rect.origin.x + 10.0,
            layout.summary_rect.origin.y + 4.0,
            (layout.summary_rect.size.x - 20.0).max(20.0),
            16.0,
        ),
        summary,
        11.0,
        OfflineReviewColors::draw2d(colors.text_primary),
    ));
    cmds.len().saturating_sub(start)
}

fn render_tabs(
    cmds: &mut Draw2dCommandList,
    layout: &OfflineReviewLayout,
    colors: &OfflineReviewColors,
    active_filter: ReviewFilterStatus,
) -> usize {
    let start = cmds.len();
    cmds.push(rounded_box(
        layout.tabs_bar_rect,
        6.0,
        OfflineReviewColors::draw2d(colors.panel_bg),
        OfflineReviewColors::draw2d(colors.border_subtle),
        1.0,
    ));
    for (idx, filter) in ReviewFilterStatus::ALL.iter().enumerate() {
        let is_active = *filter == active_filter;
        let fill = if is_active {
            OfflineReviewColors::draw2d(colors.accent_primary)
        } else {
            OfflineReviewColors::draw2d(colors.card_bg)
        };
        let stroke = if is_active {
            OfflineReviewColors::draw2d(colors.focus_ring)
        } else {
            OfflineReviewColors::draw2d(colors.border_subtle)
        };
        let text_color = if is_active {
            OfflineReviewColors::draw2d(colors.text_on_accent)
        } else {
            OfflineReviewColors::draw2d(colors.text_secondary)
        };
        push_button(
            cmds,
            layout.tab_rects[idx],
            filter.label_zh(),
            fill,
            stroke,
            text_color,
        );
    }
    cmds.len().saturating_sub(start)
}

fn render_table_shell(
    cmds: &mut Draw2dCommandList,
    layout: &OfflineReviewLayout,
    colors: &OfflineReviewColors,
) -> usize {
    let start = cmds.len();
    cmds.push(rounded_box(
        layout.table_rect,
        8.0,
        OfflineReviewColors::draw2d(colors.panel_bg),
        OfflineReviewColors::draw2d(colors.border_subtle),
        1.0,
    ));
    cmds.push(filled_rect(
        layout.table_header_rect,
        OfflineReviewColors::draw2d(colors.header_bg),
        Draw2dColor::Token(Token::NONE),
        0.0,
    ));
    let hy = layout.table_header_rect.origin.y + 8.0;
    let hc = OfflineReviewColors::draw2d(colors.text_secondary);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.columns.timecode_x,
            hy,
            layout.columns.timecode_w,
            16.0,
        ),
        UI_COPY_CATALOG.col_timecode,
        11.0,
        hc,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(layout.columns.stem_x, hy, layout.columns.stem_w, 16.0),
        UI_COPY_CATALOG.col_stem,
        11.0,
        hc,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(layout.columns.author_x, hy, layout.columns.author_w, 16.0),
        UI_COPY_CATALOG.col_author,
        11.0,
        hc,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(layout.columns.note_x, hy, layout.columns.note_w, 16.0),
        UI_COPY_CATALOG.col_note,
        11.0,
        hc,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(layout.columns.status_x, hy, layout.columns.status_w, 16.0),
        UI_COPY_CATALOG.col_status,
        11.0,
        hc,
    ));
    cmds.push(divider_line(
        layout.table_rect.origin.x,
        layout.table_header_rect.origin.y + layout.table_header_rect.size.y,
        layout.table_rect.origin.x + layout.table_rect.size.x,
        OfflineReviewColors::draw2d(colors.divider),
    ));
    cmds.len().saturating_sub(start)
}

fn render_rows(
    cmds: &mut Draw2dCommandList,
    layout: &OfflineReviewLayout,
    colors: &OfflineReviewColors,
    vm: &OfflineReviewBundleViewModel,
    visible_indices: &[usize],
) -> (usize, usize) {
    let start = cmds.len();
    if visible_indices.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.table_rect.origin.x + 20.0,
                layout.table_rect.origin.y + 52.0,
                (layout.table_rect.size.x - 40.0).max(100.0),
                20.0,
            ),
            UI_COPY_CATALOG.empty_state,
            12.0,
            OfflineReviewColors::draw2d(colors.text_secondary),
        ));
        return (cmds.len().saturating_sub(start), 0);
    }

    let count = visible_indices.len().min(layout.visible_row_capacity);
    for (slot_idx, &row_idx) in visible_indices.iter().take(count).enumerate() {
        let row = &vm.rows[row_idx];
        let r = layout.row_rects[slot_idx];
        let row_fill = if row.selected {
            OfflineReviewColors::draw2d(colors.selection_fill)
        } else if slot_idx % 2 == 0 {
            OfflineReviewColors::draw2d(colors.card_bg)
        } else {
            OfflineReviewColors::draw2d(colors.panel_bg)
        };
        let row_stroke = if row.selected {
            OfflineReviewColors::draw2d(colors.selection_border)
        } else {
            Draw2dColor::Token(Token::NONE)
        };
        cmds.push(rounded_box(
            r,
            4.0,
            row_fill,
            row_stroke,
            if row.selected { 1.5 } else { 0.0 },
        ));
        let ty = r.origin.y + 6.0;
        let primary = OfflineReviewColors::draw2d(colors.text_primary);
        let secondary = OfflineReviewColors::draw2d(colors.text_secondary);
        let status_color = OfflineReviewColors::draw2d(colors.status_color(&row.status_label));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.columns.timecode_x,
                ty,
                layout.columns.timecode_w - 6.0,
                14.0,
            ),
            row.timecode_label.as_str(),
            11.0,
            primary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(layout.columns.stem_x, ty, layout.columns.stem_w - 6.0, 14.0),
            row.stem_name.as_str(),
            11.0,
            primary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.columns.author_x,
                ty,
                layout.columns.author_w - 6.0,
                14.0,
            ),
            row.author_name.as_str(),
            11.0,
            secondary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(layout.columns.note_x, ty, layout.columns.note_w - 6.0, 14.0),
            row.excerpt.as_str(),
            11.0,
            secondary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.columns.status_x,
                ty,
                layout.columns.status_w - 4.0,
                14.0,
            ),
            row.status_label.as_str(),
            11.0,
            status_color,
        ));
    }
    (cmds.len().saturating_sub(start), count)
}

fn render_footer(
    cmds: &mut Draw2dCommandList,
    layout: &OfflineReviewLayout,
    colors: &OfflineReviewColors,
    page_index: usize,
    page_count: usize,
    has_selection: bool,
) -> usize {
    let start = cmds.len();
    cmds.push(rounded_box(
        layout.footer_rect,
        8.0,
        OfflineReviewColors::draw2d(colors.panel_bg),
        OfflineReviewColors::draw2d(colors.border_subtle),
        1.0,
    ));
    let btn_fill = OfflineReviewColors::draw2d(colors.card_bg);
    let btn_stroke = OfflineReviewColors::draw2d(colors.border_strong);
    let active_text = if has_selection {
        OfflineReviewColors::draw2d(colors.text_primary)
    } else {
        OfflineReviewColors::draw2d(colors.text_disabled)
    };
    push_button(
        cmds,
        layout.action_ack_rect,
        UI_COPY_CATALOG.action_acknowledge,
        btn_fill,
        btn_stroke,
        active_text,
    );
    push_button(
        cmds,
        layout.action_resolve_rect,
        UI_COPY_CATALOG.action_resolve,
        btn_fill,
        btn_stroke,
        active_text,
    );
    push_button(
        cmds,
        layout.action_reject_rect,
        UI_COPY_CATALOG.action_reject,
        btn_fill,
        btn_stroke,
        active_text,
    );
    push_button(
        cmds,
        layout.action_export_rect,
        UI_COPY_CATALOG.action_export_bundle,
        OfflineReviewColors::draw2d(colors.accent_primary),
        OfflineReviewColors::draw2d(colors.focus_ring),
        OfflineReviewColors::draw2d(colors.text_on_accent),
    );
    push_button(
        cmds,
        layout.prev_page_rect,
        COPY_BTN_PREV_PAGE,
        btn_fill,
        btn_stroke,
        OfflineReviewColors::draw2d(colors.text_primary),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.page_indicator_rect.origin.x + 6.0,
            layout.page_indicator_rect.origin.y + 7.0,
            (layout.page_indicator_rect.size.x - 12.0).max(16.0),
            16.0,
        ),
        format_page_indicator_zh(page_index, page_count),
        11.0,
        OfflineReviewColors::draw2d(colors.text_secondary),
    ));
    push_button(
        cmds,
        layout.next_page_rect,
        COPY_BTN_NEXT_PAGE,
        btn_fill,
        btn_stroke,
        OfflineReviewColors::draw2d(colors.text_primary),
    );
    cmds.len().saturating_sub(start)
}

#[must_use]
pub fn build_offline_review_bundle_commands_with_stats(
    vm: &OfflineReviewBundleViewModel,
    viewport_w: f32,
    viewport_h: f32,
    page_index: usize,
) -> (Draw2dCommandList, OfflineReviewRenderStats) {
    let layout = compute_offline_review_layout(viewport_w, viewport_h);
    let colors = OfflineReviewColors::for_theme(vm.theme_id);
    let visible_indices = vm.visible_slice_indices(page_index);
    let page_count = vm.page_count();
    let has_selection = vm.selected_row_index().is_some();

    let mut cmds = Vec::with_capacity(200);
    cmds.push(filled_rect(
        layout.viewport,
        OfflineReviewColors::draw2d(colors.canvas_bg),
        Draw2dColor::Token(Token::NONE),
        0.0,
    ));
    let background_primitives = cmds.len();
    let header_primitives = render_header(&mut cmds, &layout, &colors, vm);
    let tab_primitives = render_tabs(&mut cmds, &layout, &colors, vm.active_status_filter);
    let table_primitives = render_table_shell(&mut cmds, &layout, &colors);
    let (row_primitives, rendered_rows) =
        render_rows(&mut cmds, &layout, &colors, vm, &visible_indices);
    let footer_primitives = render_footer(
        &mut cmds,
        &layout,
        &colors,
        page_index.min(page_count.saturating_sub(1)),
        page_count,
        has_selection,
    );

    debug_assert!(cmds.len() <= MAX_DRAW2D_PRIMITIVES_W5);
    let stats = OfflineReviewRenderStats {
        background_primitives,
        header_primitives,
        tab_primitives,
        table_primitives,
        row_primitives,
        footer_primitives,
        total_primitives: cmds.len(),
        rendered_rows,
    };
    (cmds, stats)
}

#[must_use]
pub fn build_offline_review_bundle_commands(
    vm: &OfflineReviewBundleViewModel,
    viewport_w: f32,
    viewport_h: f32,
    page_index: usize,
) -> Draw2dCommandList {
    build_offline_review_bundle_commands_with_stats(vm, viewport_w, viewport_h, page_index).0
}

#[must_use]
pub fn build_offline_review_bundle_draw_list(
    vm: &OfflineReviewBundleViewModel,
    viewport_w: f32,
    viewport_h: f32,
) -> Draw2dCommandList {
    build_offline_review_bundle_commands(vm, viewport_w, viewport_h, 0)
}
