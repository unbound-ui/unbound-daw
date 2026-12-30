use crate::views::notation_canvas_ui::state::MeasureItem;

pub const PLAYHEAD_ALERT_RIGHT_RATIO: f32 = 0.80;
pub const PLAYHEAD_PAGE_TARGET_RATIO: f32 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportWindow {
    pub scroll_x_px: f32,
    pub viewport_width_px: f32,
    pub sp_px: f32,
    pub start_sp: f32,
    pub end_sp: f32,
}

impl ViewportWindow {
    #[must_use]
    pub fn new(scroll_x_px: f32, viewport_width_px: f32, sp_px: f32) -> Self {
        let safe_sp = sp_px.max(2.0);
        let safe_w = viewport_width_px.max(64.0);
        let safe_scroll = scroll_x_px.max(0.0);
        Self {
            scroll_x_px: safe_scroll,
            viewport_width_px: safe_w,
            sp_px: safe_sp,
            start_sp: safe_scroll / safe_sp,
            end_sp: (safe_scroll + safe_w) / safe_sp,
        }
    }

    #[must_use]
    pub fn sp_to_screen_x(self, x_sp: f32, origin_x: f32) -> f32 {
        origin_x + x_sp * self.sp_px - self.scroll_x_px
    }

    #[must_use]
    pub fn is_range_visible(self, start_sp: f32, end_sp: f32, margin_sp: f32) -> bool {
        end_sp >= (self.start_sp - margin_sp) && start_sp <= (self.end_sp + margin_sp)
    }

    #[must_use]
    pub fn visible_measure_range(
        self,
        measures: &[MeasureItem],
        clef_gutter_sp: f32,
    ) -> (usize, usize) {
        let mut cursor = clef_gutter_sp;
        let mut first = measures.len();
        let mut last = 0usize;
        for (idx, m) in measures.iter().enumerate() {
            let m_start = cursor;
            let m_end = cursor + m.width_sp;
            if self.is_range_visible(m_start, m_end, 2.0) {
                if first == measures.len() {
                    first = idx;
                }
                last = idx + 1;
            }
            cursor = m_end;
        }
        if first >= last { (0, 0) } else { (first, last) }
    }
}

#[must_use]
pub fn compute_follow_scroll_x_px(
    playhead_x_sp: f32,
    current_scroll_x_px: f32,
    viewport_width_px: f32,
    sp_px: f32,
    total_width_sp: f32,
) -> f32 {
    let safe_w = viewport_width_px.max(64.0);
    let safe_sp = sp_px.max(2.0);
    let max_scroll = (total_width_sp * safe_sp - safe_w).max(0.0);
    let playhead_px = playhead_x_sp * safe_sp;
    let rel_px = playhead_px - current_scroll_x_px;
    let alert_right = safe_w * PLAYHEAD_ALERT_RIGHT_RATIO;
    if rel_px >= alert_right || rel_px < 0.0 {
        let target = playhead_px - safe_w * PLAYHEAD_PAGE_TARGET_RATIO;
        target.clamp(0.0, max_scroll)
    } else {
        current_scroll_x_px.clamp(0.0, max_scroll)
    }
}
