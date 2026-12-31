use unbound_ui::math::Rect;

use super::state::{MAX_VISIBLE_QUEUE_ROWS, QueueFilterTab};

pub const MIN_VIEWPORT_W: f32 = 360.0;
pub const MIN_VIEWPORT_H: f32 = 260.0;
pub const OUTER_PAD: f32 = 12.0;
pub const SECTION_GAP: f32 = 8.0;
pub const HEADER_HEIGHT: f32 = 64.0;
pub const TAB_BAR_HEIGHT: f32 = 34.0;
pub const TABLE_HEADER_HEIGHT: f32 = 28.0;
pub const FOOTER_HEIGHT: f32 = 42.0;
pub const ROW_HEIGHT: f32 = 38.0;
pub const ROW_GAP: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudStemQueueHitTarget {
    FilterTab(QueueFilterTab),
    Row(usize),
    ActionPause,
    ActionResume,
    ActionRetry,
    ActionCancel,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CloudStemQueueLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub tab_bar_rect: Rect,
    pub filter_tab_rects: [Rect; 6],
    pub table_rect: Rect,
    pub table_header_rect: Rect,
    pub list_rect: Rect,
    pub footer_rect: Rect,
    pub action_rects: [Rect; 4],
    pub visible_row_capacity: usize,
    pub row_rects: Vec<Rect>,
}

pub fn sanitize_dimension(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value >= fallback {
        value
    } else {
        fallback
    }
}

pub fn bounded_rect(x: f32, y: f32, w: f32, h: f32, bounds: Rect) -> Rect {
    let bx = bounds.origin.x;
    let by = bounds.origin.y;
    let max_x = bx + bounds.size.x.max(0.0);
    let max_y = by + bounds.size.y.max(0.0);
    let cx = x.clamp(bx, max_x);
    let cy = y.clamp(by, max_y);
    let cw = w.max(0.0).min((max_x - cx).max(0.0));
    let ch = h.max(0.0).min((max_y - cy).max(0.0));
    Rect::new(cx, cy, cw, ch)
}

pub fn point_in_rect(x: f32, y: f32, rect: Rect) -> bool {
    if !x.is_finite() || !y.is_finite() {
        return false;
    }
    x >= rect.origin.x
        && y >= rect.origin.y
        && x <= rect.origin.x + rect.size.x
        && y <= rect.origin.y + rect.size.y
}

pub fn compute_layout(
    viewport_w: f32,
    viewport_h: f32,
    filtered_row_count: usize,
) -> CloudStemQueueLayout {
    let safe_w = sanitize_dimension(viewport_w, MIN_VIEWPORT_W);
    let safe_h = sanitize_dimension(viewport_h, MIN_VIEWPORT_H);
    let root_rect = Rect::new(0.0, 0.0, safe_w, safe_h);
    let inner_w = (safe_w - OUTER_PAD * 2.0).max(0.0);

    let header_rect = bounded_rect(OUTER_PAD, OUTER_PAD, inner_w, HEADER_HEIGHT, root_rect);
    let tab_y = header_rect.origin.y + header_rect.size.y + SECTION_GAP;
    let tab_bar_rect = bounded_rect(OUTER_PAD, tab_y, inner_w, TAB_BAR_HEIGHT, root_rect);

    let tab_gap = 6.0;
    let tab_count = QueueFilterTab::ALL.len();
    let total_tab_gap = tab_gap * (tab_count.saturating_sub(1) as f32);
    let tab_w = ((tab_bar_rect.size.x - total_tab_gap) / (tab_count as f32)).max(0.0);
    let mut filter_tab_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 6];
    for (idx, slot) in filter_tab_rects.iter_mut().enumerate() {
        let tx = tab_bar_rect.origin.x + (idx as f32) * (tab_w + tab_gap);
        *slot = bounded_rect(
            tx,
            tab_bar_rect.origin.y + 3.0,
            tab_w,
            TAB_BAR_HEIGHT - 6.0,
            tab_bar_rect,
        );
    }

    let table_y = tab_bar_rect.origin.y + tab_bar_rect.size.y + SECTION_GAP;
    let footer_y = (safe_h - OUTER_PAD - FOOTER_HEIGHT).max(table_y + TABLE_HEADER_HEIGHT + 24.0);
    let table_h = (footer_y - SECTION_GAP - table_y).max(TABLE_HEADER_HEIGHT + 16.0);
    let table_rect = bounded_rect(OUTER_PAD, table_y, inner_w, table_h, root_rect);
    let table_header_rect = bounded_rect(
        table_rect.origin.x,
        table_rect.origin.y,
        table_rect.size.x,
        TABLE_HEADER_HEIGHT,
        table_rect,
    );
    let list_y = table_header_rect.origin.y + table_header_rect.size.y + 4.0;
    let list_h = (table_rect.origin.y + table_rect.size.y - list_y - 4.0).max(0.0);
    let list_rect = bounded_rect(
        table_rect.origin.x + 6.0,
        list_y,
        (table_rect.size.x - 12.0).max(0.0),
        list_h,
        table_rect,
    );

    let footer_rect = bounded_rect(OUTER_PAD, footer_y, inner_w, FOOTER_HEIGHT, root_rect);
    let action_gap = 8.0;
    let action_w = ((footer_rect.size.x * 0.14).clamp(64.0, 120.0))
        .min(((footer_rect.size.x - 16.0 - action_gap * 3.0) / 4.0).max(0.0));
    let mut action_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 4];
    let actions_total_w = action_w * 4.0 + action_gap * 3.0;
    let actions_start_x = (footer_rect.origin.x + footer_rect.size.x - actions_total_w - 8.0)
        .max(footer_rect.origin.x + 8.0);
    for (idx, slot) in action_rects.iter_mut().enumerate() {
        let ax = actions_start_x + (idx as f32) * (action_w + action_gap);
        *slot = bounded_rect(
            ax,
            footer_rect.origin.y + 7.0,
            action_w,
            FOOTER_HEIGHT - 14.0,
            footer_rect,
        );
    }

    let raw_capacity = if list_rect.size.y <= 0.0 {
        0
    } else {
        (((list_rect.size.y + ROW_GAP) / (ROW_HEIGHT + ROW_GAP))
            .floor()
            .max(0.0)) as usize
    };
    let visible_row_capacity = raw_capacity.min(MAX_VISIBLE_QUEUE_ROWS);
    let row_count = filtered_row_count.min(visible_row_capacity);
    let mut row_rects = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        let ry = list_rect.origin.y + (idx as f32) * (ROW_HEIGHT + ROW_GAP);
        row_rects.push(bounded_rect(
            list_rect.origin.x,
            ry,
            list_rect.size.x,
            ROW_HEIGHT,
            list_rect,
        ));
    }

    CloudStemQueueLayout {
        root_rect,
        header_rect,
        tab_bar_rect,
        filter_tab_rects,
        table_rect,
        table_header_rect,
        list_rect,
        footer_rect,
        action_rects,
        visible_row_capacity,
        row_rects,
    }
}

pub fn hit_test_queue_ui(
    layout: &CloudStemQueueLayout,
    x: f32,
    y: f32,
) -> Option<CloudStemQueueHitTarget> {
    for (idx, rect) in layout.filter_tab_rects.iter().enumerate() {
        if point_in_rect(x, y, *rect) {
            return QueueFilterTab::from_index(idx).map(CloudStemQueueHitTarget::FilterTab);
        }
    }
    for (idx, rect) in layout.row_rects.iter().enumerate() {
        if point_in_rect(x, y, *rect) {
            return Some(CloudStemQueueHitTarget::Row(idx));
        }
    }
    if point_in_rect(x, y, layout.action_rects[0]) {
        return Some(CloudStemQueueHitTarget::ActionPause);
    }
    if point_in_rect(x, y, layout.action_rects[1]) {
        return Some(CloudStemQueueHitTarget::ActionResume);
    }
    if point_in_rect(x, y, layout.action_rects[2]) {
        return Some(CloudStemQueueHitTarget::ActionRetry);
    }
    if point_in_rect(x, y, layout.action_rects[3]) {
        return Some(CloudStemQueueHitTarget::ActionCancel);
    }
    None
}
