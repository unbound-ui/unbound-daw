use unbound_ui::math::Rect;

use crate::views::archive_delivery_ui::state::MAX_VISIBLE_STEM_ROWS;

#[derive(Debug, Clone, Copy)]
pub struct ArchiveDeliveryLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub stepper_rect: Rect,
    pub body_rect: Rect,
    pub footer_rect: Rect,
    pub step_tab_rects: [Rect; 4],
    pub stem_list_rect: Rect,
    pub stem_row_rects: [Rect; MAX_VISIBLE_STEM_ROWS],
    pub encryption_toggle_rect: Rect,
    pub kdf_toggle_rect: Rect,
    pub prev_btn_rect: Rect,
    pub next_btn_rect: Rect,
    pub verify_btn_rect: Rect,
    pub reset_btn_rect: Rect,
    pub start_seal_btn_rect: Rect,
    pub progress_bar_rect: Rect,
}

impl ArchiveDeliveryLayout {
    #[must_use]
    pub fn compute(viewport_w: f32, viewport_h: f32) -> Self {
        let w = if viewport_w.is_finite() {
            viewport_w.max(640.0)
        } else {
            1280.0
        };
        let h = if viewport_h.is_finite() {
            viewport_h.max(480.0)
        } else {
            720.0
        };
        let pad = 12.0;
        let gap = 8.0;
        let root_rect = Rect::new(0.0, 0.0, w, h);
        let inner_w = (w - pad * 2.0).max(480.0);

        let header_h = 54.0;
        let header_rect = Rect::new(pad, pad, inner_w, header_h);

        let stepper_y = header_rect.origin.y + header_h + gap;
        let stepper_h = 40.0;
        let stepper_rect = Rect::new(pad, stepper_y, inner_w, stepper_h);

        let tab_gap = 8.0;
        let tab_w = ((inner_w - 16.0 - tab_gap * 3.0) / 4.0).max(96.0);
        let tab_y = stepper_y + 6.0;
        let tab_h = stepper_h - 12.0;
        let step_tab_rects = [
            Rect::new(pad + 8.0, tab_y, tab_w, tab_h),
            Rect::new(pad + 8.0 + (tab_w + tab_gap), tab_y, tab_w, tab_h),
            Rect::new(pad + 8.0 + (tab_w + tab_gap) * 2.0, tab_y, tab_w, tab_h),
            Rect::new(pad + 8.0 + (tab_w + tab_gap) * 3.0, tab_y, tab_w, tab_h),
        ];

        let footer_h = 68.0;
        let footer_y = h - pad - footer_h;
        let footer_rect = Rect::new(pad, footer_y, inner_w, footer_h);

        let body_y = stepper_y + stepper_h + gap;
        let body_h = (footer_y - gap - body_y).max(260.0);
        let body_rect = Rect::new(pad, body_y, inner_w, body_h);

        let stem_list_rect = Rect::new(
            body_rect.origin.x + 14.0,
            body_rect.origin.y + 52.0,
            (body_rect.size.x - 28.0).max(400.0),
            (body_rect.size.y - 64.0).max(192.0),
        );
        let row_gap = 2.0;
        let row_h = ((stem_list_rect.size.y - row_gap * (MAX_VISIBLE_STEM_ROWS - 1) as f32)
            / MAX_VISIBLE_STEM_ROWS as f32)
            .max(12.0);
        let stem_row_rects = core::array::from_fn(|idx| {
            let ry = stem_list_rect.origin.y + idx as f32 * (row_h + row_gap);
            Rect::new(stem_list_rect.origin.x, ry, stem_list_rect.size.x, row_h)
        });

        let card_inner_x = body_rect.origin.x + 18.0;
        let card_inner_w = (body_rect.size.x - 36.0).max(360.0);
        let encryption_toggle_rect =
            Rect::new(card_inner_x, body_rect.origin.y + 66.0, card_inner_w, 46.0);
        let kdf_toggle_rect =
            Rect::new(card_inner_x, body_rect.origin.y + 124.0, card_inner_w, 46.0);

        let progress_bar_rect = Rect::new(
            footer_rect.origin.x + 14.0,
            footer_rect.origin.y + 12.0,
            (footer_rect.size.x - 28.0).max(320.0),
            8.0,
        );

        let btn_y = footer_rect.origin.y + 30.0;
        let btn_h = 28.0;
        let left_x = footer_rect.origin.x + 14.0;
        let prev_btn_rect = Rect::new(left_x, btn_y, 76.0, btn_h);
        let next_btn_rect = Rect::new(left_x + 84.0, btn_y, 76.0, btn_h);

        let right_edge = footer_rect.origin.x + footer_rect.size.x - 14.0;
        let start_w = 132.0;
        let verify_w = 112.0;
        let reset_w = 84.0;
        let start_seal_btn_rect = Rect::new(right_edge - start_w, btn_y, start_w, btn_h);
        let verify_btn_rect = Rect::new(
            start_seal_btn_rect.origin.x - 8.0 - verify_w,
            btn_y,
            verify_w,
            btn_h,
        );
        let reset_btn_rect = Rect::new(
            verify_btn_rect.origin.x - 8.0 - reset_w,
            btn_y,
            reset_w,
            btn_h,
        );

        Self {
            root_rect,
            header_rect,
            stepper_rect,
            body_rect,
            footer_rect,
            step_tab_rects,
            stem_list_rect,
            stem_row_rects,
            encryption_toggle_rect,
            kdf_toggle_rect,
            prev_btn_rect,
            next_btn_rect,
            verify_btn_rect,
            reset_btn_rect,
            start_seal_btn_rect,
            progress_bar_rect,
        }
    }
}

#[must_use]
pub fn rect_contains_point(rect: Rect, x: f32, y: f32) -> bool {
    if !x.is_finite() || !y.is_finite() {
        return false;
    }
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
