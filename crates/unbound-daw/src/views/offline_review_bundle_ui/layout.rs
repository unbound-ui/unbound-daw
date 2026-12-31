use unbound_ui::math::{Rect, Vec2};

use crate::views::offline_review_bundle_ui::state::{
    FILTER_TAB_COUNT, MAX_VISIBLE_ANNOTATION_ROWS, OfflineReviewAction, ReviewFilterStatus,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnSpans {
    pub timecode_x: f32,
    pub timecode_w: f32,
    pub stem_x: f32,
    pub stem_w: f32,
    pub author_x: f32,
    pub author_w: f32,
    pub note_x: f32,
    pub note_w: f32,
    pub status_x: f32,
    pub status_w: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OfflineReviewLayout {
    pub viewport: Rect,
    pub header_rect: Rect,
    pub title_rect: Rect,
    pub subtitle_rect: Rect,
    pub summary_rect: Rect,
    pub tabs_bar_rect: Rect,
    pub tab_rects: [Rect; FILTER_TAB_COUNT],
    pub table_rect: Rect,
    pub table_header_rect: Rect,
    pub columns: ColumnSpans,
    pub row_rects: [Rect; MAX_VISIBLE_ANNOTATION_ROWS],
    pub visible_row_capacity: usize,
    pub footer_rect: Rect,
    pub action_ack_rect: Rect,
    pub action_resolve_rect: Rect,
    pub action_reject_rect: Rect,
    pub action_export_rect: Rect,
    pub prev_page_rect: Rect,
    pub page_indicator_rect: Rect,
    pub next_page_rect: Rect,
}

#[must_use]
pub fn rect_contains_point(rect: Rect, point: Vec2) -> bool {
    if !point.x.is_finite() || !point.y.is_finite() {
        return false;
    }
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn compute_offline_review_layout(viewport_w: f32, viewport_h: f32) -> OfflineReviewLayout {
    let w = if viewport_w.is_finite() {
        viewport_w.max(360.0)
    } else {
        1280.0
    };
    let h = if viewport_h.is_finite() {
        viewport_h.max(320.0)
    } else {
        720.0
    };
    let pad = (w * 0.015).clamp(10.0, 24.0);
    let inner_w = (w - pad * 2.0).max(200.0);

    let header_h = 56.0;
    let header_rect = Rect::new(pad, pad, inner_w, header_h);
    let summary_w = (inner_w * 0.36).clamp(160.0, 360.0);
    let title_w = (inner_w - summary_w - 16.0).max(120.0);
    let title_rect = Rect::new(pad + 14.0, pad + 8.0, title_w, 22.0);
    let subtitle_rect = Rect::new(pad + 14.0, pad + 32.0, title_w, 16.0);
    let summary_rect = Rect::new(
        pad + inner_w - summary_w - 12.0,
        pad + 16.0,
        summary_w,
        24.0,
    );

    let tabs_y = pad + header_h + 10.0;
    let tabs_h = 34.0;
    let tabs_bar_rect = Rect::new(pad, tabs_y, inner_w, tabs_h);
    let tab_gap = 8.0;
    let tab_w = ((inner_w - tab_gap * (FILTER_TAB_COUNT as f32 - 1.0)) / FILTER_TAB_COUNT as f32)
        .clamp(60.0, 128.0);
    let mut tab_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); FILTER_TAB_COUNT];
    for (idx, slot) in tab_rects.iter_mut().enumerate() {
        let tx = pad + (tab_w + tab_gap) * idx as f32;
        *slot = Rect::new(tx, tabs_y + 2.0, tab_w, tabs_h - 4.0);
    }

    let footer_h = 52.0;
    let footer_y = (h - pad - footer_h).max(tabs_y + tabs_h + 80.0);
    let footer_rect = Rect::new(pad, footer_y, inner_w, footer_h);

    let table_y = tabs_y + tabs_h + 10.0;
    let table_h = (footer_y - table_y - 10.0).max(60.0);
    let table_rect = Rect::new(pad, table_y, inner_w, table_h);
    let table_header_h = 30.0;
    let table_header_rect = Rect::new(pad, table_y, inner_w, table_header_h);

    let content_x = pad + 12.0;
    let content_w = (inner_w - 24.0).max(160.0);
    let timecode_w = (content_w * 0.12).clamp(64.0, 120.0);
    let stem_w = (content_w * 0.16).clamp(72.0, 170.0);
    let author_w = (content_w * 0.12).clamp(56.0, 130.0);
    let status_w = (content_w * 0.12).clamp(64.0, 120.0);
    let note_w = (content_w - timecode_w - stem_w - author_w - status_w).max(60.0);

    let columns = ColumnSpans {
        timecode_x: content_x,
        timecode_w,
        stem_x: content_x + timecode_w,
        stem_w,
        author_x: content_x + timecode_w + stem_w,
        author_w,
        note_x: content_x + timecode_w + stem_w + author_w,
        note_w,
        status_x: content_x + timecode_w + stem_w + author_w + note_w,
        status_w,
    };

    let body_y = table_y + table_header_h + 4.0;
    let body_h = (table_h - table_header_h - 8.0).max(28.0);
    let row_h = 28.0;
    let visible_row_capacity =
        ((body_h / row_h).floor() as usize).clamp(1, MAX_VISIBLE_ANNOTATION_ROWS);
    let mut row_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); MAX_VISIBLE_ANNOTATION_ROWS];
    for (idx, slot) in row_rects.iter_mut().enumerate() {
        let ry = body_y + row_h * idx as f32;
        *slot = Rect::new(pad + 4.0, ry, inner_w - 8.0, row_h - 2.0);
    }

    let btn_h = 30.0;
    let btn_y = footer_y + (footer_h - btn_h) * 0.5;
    let btn_gap = 8.0;
    let action_btn_w = ((inner_w * 0.13).clamp(76.0, 126.0)).min(inner_w * 0.18);
    let action_ack_rect = Rect::new(pad + 10.0, btn_y, action_btn_w, btn_h);
    let action_resolve_rect = Rect::new(
        action_ack_rect.origin.x + action_btn_w + btn_gap,
        btn_y,
        action_btn_w,
        btn_h,
    );
    let action_reject_rect = Rect::new(
        action_resolve_rect.origin.x + action_btn_w + btn_gap,
        btn_y,
        action_btn_w,
        btn_h,
    );
    let action_export_rect = Rect::new(
        action_reject_rect.origin.x + action_btn_w + btn_gap,
        btn_y,
        action_btn_w + 10.0,
        btn_h,
    );

    let nav_btn_w = 64.0;
    let indicator_w = 88.0;
    let next_page_rect = Rect::new(pad + inner_w - nav_btn_w - 10.0, btn_y, nav_btn_w, btn_h);
    let page_indicator_rect = Rect::new(
        next_page_rect.origin.x - indicator_w - btn_gap,
        btn_y,
        indicator_w,
        btn_h,
    );
    let prev_page_rect = Rect::new(
        page_indicator_rect.origin.x - nav_btn_w - btn_gap,
        btn_y,
        nav_btn_w,
        btn_h,
    );

    OfflineReviewLayout {
        viewport: Rect::new(0.0, 0.0, w, h),
        header_rect,
        title_rect,
        subtitle_rect,
        summary_rect,
        tabs_bar_rect,
        tab_rects,
        table_rect,
        table_header_rect,
        columns,
        row_rects,
        visible_row_capacity,
        footer_rect,
        action_ack_rect,
        action_resolve_rect,
        action_reject_rect,
        action_export_rect,
        prev_page_rect,
        page_indicator_rect,
        next_page_rect,
    }
}

#[must_use]
pub fn hit_test_offline_review(
    layout: &OfflineReviewLayout,
    visible_indices: &[usize],
    point: Vec2,
) -> Option<OfflineReviewAction> {
    if !rect_contains_point(layout.viewport, point) {
        return None;
    }
    for (idx, rect) in layout.tab_rects.iter().enumerate() {
        if rect_contains_point(*rect, point) {
            return ReviewFilterStatus::from_tab_index(idx).map(OfflineReviewAction::SelectFilter);
        }
    }
    let rendered_count = visible_indices.len().min(layout.visible_row_capacity);
    for (slot_idx, &row_index) in visible_indices.iter().take(rendered_count).enumerate() {
        if rect_contains_point(layout.row_rects[slot_idx], point) {
            return Some(OfflineReviewAction::SelectRow(row_index));
        }
    }
    if rect_contains_point(layout.action_ack_rect, point) {
        return Some(OfflineReviewAction::AcknowledgeSelected);
    }
    if rect_contains_point(layout.action_resolve_rect, point) {
        return Some(OfflineReviewAction::ResolveSelected);
    }
    if rect_contains_point(layout.action_reject_rect, point) {
        return Some(OfflineReviewAction::RejectSelected);
    }
    if rect_contains_point(layout.action_export_rect, point) {
        return Some(OfflineReviewAction::ExportBundle);
    }
    if rect_contains_point(layout.prev_page_rect, point) {
        return Some(OfflineReviewAction::PrevPage);
    }
    if rect_contains_point(layout.next_page_rect, point) {
        return Some(OfflineReviewAction::NextPage);
    }
    None
}
