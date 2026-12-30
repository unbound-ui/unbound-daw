#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlRoomLayoutMode {
    ThreeColumn,
    CompactTwoRow,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlRoomViewportMetrics {
    pub width: f32,
    pub height: f32,
    pub mode: ControlRoomLayoutMode,
    pub knob_width: f32,
    pub matrix_width: f32,
    pub meter_width: f32,
    pub content_height: f32,
    pub top_row_height: f32,
    pub bottom_row_height: f32,
}

impl ControlRoomViewportMetrics {
    pub fn from_viewport(width: f32, height: f32) -> Self {
        let w = width.max(640.0);
        let h = height.max(480.0);
        let inner_w = (w - 32.0).max(608.0);
        let content_height = (h - 108.0).max(360.0);

        if w < 860.0 {
            let knob_width = ((inner_w - 10.0) * 0.52).max(260.0);
            let meter_width = (inner_w - knob_width - 10.0).max(220.0);
            let top_row_height = (content_height * 0.48).max(200.0);
            let bottom_row_height = (content_height - top_row_height - 10.0).max(200.0);
            Self {
                width: w,
                height: h,
                mode: ControlRoomLayoutMode::CompactTwoRow,
                knob_width,
                matrix_width: inner_w,
                meter_width,
                content_height,
                top_row_height,
                bottom_row_height,
            }
        } else {
            let gaps = 20.0;
            let avail_w = (inner_w - gaps).max(780.0);
            let knob_width = (avail_w * 0.27).clamp(250.0, 340.0);
            let meter_width = (avail_w * 0.24).clamp(220.0, 310.0);
            let matrix_width = (avail_w - knob_width - meter_width).max(310.0);
            Self {
                width: w,
                height: h,
                mode: ControlRoomLayoutMode::ThreeColumn,
                knob_width,
                matrix_width,
                meter_width,
                content_height,
                top_row_height: content_height,
                bottom_row_height: content_height,
            }
        }
    }
}
