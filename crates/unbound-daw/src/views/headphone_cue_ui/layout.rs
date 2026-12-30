#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadphoneCueViewportMetrics {
    pub width: f32,
    pub height: f32,
    pub cue_matrix_width: f32,
    pub right_column_width: f32,
    pub content_height: f32,
    pub head_stage_height: f32,
    pub speaker_curve_height: f32,
}

impl HeadphoneCueViewportMetrics {
    #[must_use]
    pub fn from_viewport(width: f32, height: f32) -> Self {
        let w = width.max(760.0);
        let h = height.max(520.0);
        let inner_w = (w - 36.0).max(700.0);
        let cue_matrix_width = (inner_w * 0.52).max(360.0);
        let right_column_width = (inner_w - cue_matrix_width - 12.0).max(320.0);
        let content_height = (h - 116.0).max(380.0);
        let head_stage_height = ((content_height - 10.0) * 0.46).max(170.0);
        let speaker_curve_height = (content_height - head_stage_height - 10.0).max(190.0);
        Self {
            width: w,
            height: h,
            cue_matrix_width,
            right_column_width,
            content_height,
            head_stage_height,
            speaker_curve_height,
        }
    }
}
