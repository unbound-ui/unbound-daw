use unbound_ui::math::{Rect, Vec2};

use crate::views::master_delivery_console_ui::state::{
    MASTER_DELIVERY_MAX_VISIBLE_ROWS, MasterDeliveryAction, MasterDeliveryConsoleState,
    QcFilterMode,
};

#[derive(Debug, Clone, PartialEq)]
pub struct MasterDeliveryLayout {
    pub viewport: Rect,
    pub panel_rect: Rect,
    pub header_rect: Rect,
    pub state_badge_rect: Rect,
    pub summary_badge_rect: Rect,
    pub theme_btn_rect: Rect,
    pub filter_bar_rect: Rect,
    pub filter_pills: [Rect; 4],
    pub table_rect: Rect,
    pub table_header_rect: Rect,
    pub row_rects: Vec<Rect>,
    pub pagination_rect: Rect,
    pub prev_page_rect: Rect,
    pub page_indicator_rect: Rect,
    pub next_page_rect: Rect,
    pub detail_bar_rect: Rect,
    pub detail_text_rect: Rect,
    pub btn_toggle_details_rect: Rect,
    pub btn_recheck_rect: Rect,
    pub btn_submit_qc_rect: Rect,
    pub btn_request_changes_rect: Rect,
    pub btn_approve_rect: Rect,
}

fn safe_viewport(size: Vec2) -> Rect {
    let w = if size.x.is_finite() {
        size.x.max(640.0)
    } else {
        1280.0
    };
    let h = if size.y.is_finite() {
        size.y.max(480.0)
    } else {
        720.0
    };
    Rect::new(0.0, 0.0, w, h)
}

fn point_in_rect(point: Vec2, rect: Rect) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn compute_master_delivery_layout(
    viewport_size: Vec2,
    visible_row_count: usize,
    details_expanded: bool,
) -> MasterDeliveryLayout {
    let viewport = safe_viewport(viewport_size);
    let pad = 16.0;
    let panel_rect = Rect::new(
        pad,
        pad,
        (viewport.size.x - pad * 2.0).max(608.0),
        (viewport.size.y - pad * 2.0).max(448.0),
    );

    let header_h = 62.0;
    let header_rect = Rect::new(
        panel_rect.origin.x + 12.0,
        panel_rect.origin.y + 12.0,
        (panel_rect.size.x - 24.0).max(584.0),
        header_h,
    );

    let theme_w = 88.0;
    let theme_btn_rect = Rect::new(
        header_rect.origin.x + header_rect.size.x - theme_w - 12.0,
        header_rect.origin.y + 16.0,
        theme_w,
        30.0,
    );

    let summary_w = 212.0;
    let summary_badge_rect = Rect::new(
        (theme_btn_rect.origin.x - summary_w - 10.0).max(header_rect.origin.x + 220.0),
        header_rect.origin.y + 16.0,
        summary_w,
        30.0,
    );

    let state_w = 104.0;
    let state_badge_rect = Rect::new(
        (summary_badge_rect.origin.x - state_w - 10.0).max(header_rect.origin.x + 120.0),
        header_rect.origin.y + 16.0,
        state_w,
        30.0,
    );

    let filter_bar_rect = Rect::new(
        header_rect.origin.x,
        header_rect.origin.y + header_rect.size.y + 8.0,
        header_rect.size.x,
        38.0,
    );

    let pill_w = 96.0;
    let pill_gap = 8.0;
    let filter_pills = [
        Rect::new(
            filter_bar_rect.origin.x + 8.0,
            filter_bar_rect.origin.y + 6.0,
            pill_w,
            26.0,
        ),
        Rect::new(
            filter_bar_rect.origin.x + 8.0 + (pill_w + pill_gap),
            filter_bar_rect.origin.y + 6.0,
            pill_w,
            26.0,
        ),
        Rect::new(
            filter_bar_rect.origin.x + 8.0 + (pill_w + pill_gap) * 2.0,
            filter_bar_rect.origin.y + 6.0,
            pill_w,
            26.0,
        ),
        Rect::new(
            filter_bar_rect.origin.x + 8.0 + (pill_w + pill_gap) * 3.0,
            filter_bar_rect.origin.y + 6.0,
            pill_w,
            26.0,
        ),
    ];

    let detail_h = if details_expanded { 98.0 } else { 52.0 };
    let pagination_h = 34.0;
    let detail_bar_rect = Rect::new(
        header_rect.origin.x,
        panel_rect.origin.y + panel_rect.size.y - detail_h - 12.0,
        header_rect.size.x,
        detail_h,
    );

    let pagination_rect = Rect::new(
        header_rect.origin.x,
        detail_bar_rect.origin.y - pagination_h - 8.0,
        header_rect.size.x,
        pagination_h,
    );

    let table_top = filter_bar_rect.origin.y + filter_bar_rect.size.y + 8.0;
    let table_h = (pagination_rect.origin.y - table_top - 8.0).max(120.0);
    let table_rect = Rect::new(header_rect.origin.x, table_top, header_rect.size.x, table_h);
    let table_header_rect = Rect::new(
        table_rect.origin.x,
        table_rect.origin.y,
        table_rect.size.x,
        32.0,
    );

    let capped_rows = visible_row_count.min(MASTER_DELIVERY_MAX_VISIBLE_ROWS);
    let avail_h = (table_rect.size.y - table_header_rect.size.y - 6.0).max(32.0);
    let row_step = (avail_h / MASTER_DELIVERY_MAX_VISIBLE_ROWS as f32).clamp(24.0, 44.0);
    let mut row_rects = Vec::with_capacity(capped_rows);
    for idx in 0..capped_rows {
        let y = table_header_rect.origin.y + table_header_rect.size.y + 4.0 + idx as f32 * row_step;
        if y + 20.0 > table_rect.origin.y + table_rect.size.y {
            break;
        }
        row_rects.push(Rect::new(
            table_rect.origin.x + 6.0,
            y,
            (table_rect.size.x - 12.0).max(100.0),
            (row_step - 4.0).max(20.0),
        ));
    }

    let next_page_rect = Rect::new(
        pagination_rect.origin.x + pagination_rect.size.x - 86.0,
        pagination_rect.origin.y + 4.0,
        78.0,
        26.0,
    );
    let page_indicator_rect = Rect::new(
        next_page_rect.origin.x - 104.0,
        pagination_rect.origin.y + 4.0,
        96.0,
        26.0,
    );
    let prev_page_rect = Rect::new(
        page_indicator_rect.origin.x - 86.0,
        pagination_rect.origin.y + 4.0,
        78.0,
        26.0,
    );

    let btn_y = detail_bar_rect.origin.y + detail_bar_rect.size.y - 38.0;
    let btn_h = 28.0;
    let btn_w = 88.0;
    let btn_gap = 8.0;
    let btn_approve_rect = Rect::new(
        detail_bar_rect.origin.x + detail_bar_rect.size.x - btn_w - 12.0,
        btn_y,
        btn_w,
        btn_h,
    );
    let btn_request_changes_rect = Rect::new(
        btn_approve_rect.origin.x - btn_w - btn_gap,
        btn_y,
        btn_w,
        btn_h,
    );
    let btn_submit_qc_rect = Rect::new(
        btn_request_changes_rect.origin.x - btn_w - btn_gap,
        btn_y,
        btn_w,
        btn_h,
    );
    let btn_recheck_rect = Rect::new(
        btn_submit_qc_rect.origin.x - btn_w - btn_gap,
        btn_y,
        btn_w,
        btn_h,
    );
    let btn_toggle_details_rect = Rect::new(
        btn_recheck_rect.origin.x - btn_w - btn_gap,
        btn_y,
        btn_w,
        btn_h,
    );

    let detail_text_rect = Rect::new(
        detail_bar_rect.origin.x + 12.0,
        detail_bar_rect.origin.y + 10.0,
        (detail_bar_rect.size.x - 24.0).max(200.0),
        if details_expanded { 44.0 } else { 24.0 },
    );

    MasterDeliveryLayout {
        viewport,
        panel_rect,
        header_rect,
        state_badge_rect,
        summary_badge_rect,
        theme_btn_rect,
        filter_bar_rect,
        filter_pills,
        table_rect,
        table_header_rect,
        row_rects,
        pagination_rect,
        prev_page_rect,
        page_indicator_rect,
        next_page_rect,
        detail_bar_rect,
        detail_text_rect,
        btn_toggle_details_rect,
        btn_recheck_rect,
        btn_submit_qc_rect,
        btn_request_changes_rect,
        btn_approve_rect,
    }
}

#[must_use]
pub fn hit_test_master_delivery_console(
    state: &MasterDeliveryConsoleState,
    viewport_size: Vec2,
    point: Vec2,
) -> Option<MasterDeliveryAction> {
    let visible_count = state.visible_rows().len();
    let layout =
        compute_master_delivery_layout(viewport_size, visible_count, state.details_expanded);

    if point_in_rect(point, layout.theme_btn_rect) {
        return Some(MasterDeliveryAction::CycleTheme);
    }
    for (idx, pill) in layout.filter_pills.iter().enumerate() {
        if point_in_rect(point, *pill) {
            return QcFilterMode::ALL
                .get(idx)
                .copied()
                .map(MasterDeliveryAction::SetFilter);
        }
    }
    for (idx, row_rect) in layout.row_rects.iter().enumerate() {
        if point_in_rect(point, *row_rect) {
            return Some(MasterDeliveryAction::SelectRow(idx));
        }
    }
    if point_in_rect(point, layout.prev_page_rect) {
        return Some(MasterDeliveryAction::PrevPage);
    }
    if point_in_rect(point, layout.next_page_rect) {
        return Some(MasterDeliveryAction::NextPage);
    }
    if point_in_rect(point, layout.btn_toggle_details_rect) {
        return Some(MasterDeliveryAction::ToggleDetails);
    }
    if point_in_rect(point, layout.btn_recheck_rect) {
        return Some(MasterDeliveryAction::Recheck);
    }
    if point_in_rect(point, layout.btn_submit_qc_rect) {
        return Some(MasterDeliveryAction::SubmitQc);
    }
    if point_in_rect(point, layout.btn_request_changes_rect) {
        return Some(MasterDeliveryAction::RequestChanges);
    }
    if point_in_rect(point, layout.btn_approve_rect) {
        return Some(MasterDeliveryAction::ApproveRelease);
    }
    None
}
