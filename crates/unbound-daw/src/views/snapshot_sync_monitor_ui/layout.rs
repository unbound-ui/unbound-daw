use unbound_ui::math::{Rect, Vec2};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapshotSyncLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub tab_rects: [Rect; 3],
    pub swap_btn_rect: Rect,
    pub apply_btn_rect: Rect,
    pub export_btn_rect: Rect,
    pub resync_btn_rect: Rect,
    pub body_rect: Rect,
    pub chart_rect: Rect,
    pub footer_rect: Rect,
}

impl SnapshotSyncLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = if viewport_size.x.is_finite() {
            viewport_size.x.max(640.0)
        } else {
            1280.0
        };
        let height = if viewport_size.y.is_finite() {
            viewport_size.y.max(480.0)
        } else {
            720.0
        };
        let pad = 16.0;
        let gap = 12.0;

        let root_rect = Rect::new(0.0, 0.0, width, height);
        let inner_x = pad;
        let inner_w = (width - pad * 2.0).max(608.0);

        let header_h = 68.0;
        let header_rect = Rect::new(inner_x, pad, inner_w, header_h);

        let tab_y = header_rect.origin.y + header_h + gap;
        let tab_h = 34.0;
        let tab_w = 136.0;
        let tab_gap = 8.0;
        let tab_rects = [
            Rect::new(inner_x, tab_y, tab_w, tab_h),
            Rect::new(inner_x + tab_w + tab_gap, tab_y, tab_w, tab_h),
            Rect::new(inner_x + (tab_w + tab_gap) * 2.0, tab_y, tab_w, tab_h),
        ];

        let swap_btn_w = 124.0;
        let swap_btn_rect = Rect::new(inner_x + inner_w - swap_btn_w, tab_y, swap_btn_w, tab_h);

        let footer_h = 54.0;
        let footer_y = height - pad - footer_h;
        let footer_rect = Rect::new(inner_x, footer_y, inner_w, footer_h);

        let body_y = tab_y + tab_h + gap;
        let body_h = (footer_y - gap - body_y).max(200.0);
        let body_rect = Rect::new(inner_x, body_y, inner_w, body_h);

        let chart_pad = 16.0;
        let chart_top = body_y + 116.0;
        let chart_h = (body_y + body_h - chart_top - chart_pad).max(110.0);
        let chart_rect = Rect::new(
            inner_x + chart_pad,
            chart_top,
            (inner_w - chart_pad * 2.0).max(320.0),
            chart_h,
        );

        let btn_h = 34.0;
        let btn_y = footer_y + (footer_h - btn_h) * 0.5;
        let btn_gap = 10.0;
        let resync_w = 132.0;
        let export_w = 112.0;
        let apply_w = 140.0;

        let apply_x = inner_x + inner_w - 14.0 - apply_w;
        let export_x = apply_x - btn_gap - export_w;
        let resync_x = export_x - btn_gap - resync_w;

        let apply_btn_rect = Rect::new(apply_x, btn_y, apply_w, btn_h);
        let export_btn_rect = Rect::new(export_x, btn_y, export_w, btn_h);
        let resync_btn_rect = Rect::new(resync_x, btn_y, resync_w, btn_h);

        Self {
            root_rect,
            header_rect,
            tab_rects,
            swap_btn_rect,
            apply_btn_rect,
            export_btn_rect,
            resync_btn_rect,
            body_rect,
            chart_rect,
            footer_rect,
        }
    }
}

#[must_use]
pub fn rect_contains(rect: Rect, point: Vec2) -> bool {
    if !point.x.is_finite() || !point.y.is_finite() {
        return false;
    }
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}
