use unbound_ui::widgets::Draw2dCommand;

use crate::views::speaker_array_compliance_hud_ui::copy::{
    COPY_COMPLIANCE_FAIL, COPY_COMPLIANCE_PASS, COPY_COMPLIANCE_WARNING,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dCommandList = Vec<Draw2dCommand>;

pub const MAX_SPEAKER_HUD_PRIMITIVES: usize = 950;
pub const MAX_VISIBLE_SPEAKER_ROWS: usize = 16;

pub const MIN_HUD_VIEWPORT_W: f32 = 640.0;
pub const MIN_HUD_VIEWPORT_H: f32 = 360.0;

pub const TRIM_MIN_DB: f32 = -12.0;
pub const TRIM_MAX_DB: f32 = 12.0;
pub const DELAY_MAX_MS: f32 = 50.0;
pub const PEAK_MIN_DBFS: f32 = -60.0;
pub const PEAK_MAX_DBFS: f32 = 0.0;
pub const LOUDNESS_MIN_LKFS: f32 = -48.0;
pub const LOUDNESS_MAX_LKFS: f32 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComplianceLevel {
    Pass,
    Warning,
    Fail,
}

impl ComplianceLevel {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => COPY_COMPLIANCE_PASS,
            Self::Warning => COPY_COMPLIANCE_WARNING,
            Self::Fail => COPY_COMPLIANCE_FAIL,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerHudRowView {
    pub channel_label: String,
    pub trim_gain_db: f32,
    pub delay_ms: f32,
    pub invert_polarity: bool,
    pub muted: bool,
    pub peak_dbfs: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerArrayComplianceHudViewModel {
    pub theme_id: DawThemeId,
    pub layout_label: String,
    pub integrated_lkfs: f32,
    pub target_lkfs: f32,
    pub true_peak_dbtp: f32,
    pub compliance: ComplianceLevel,
    pub binaural_bypassed: bool,
    pub speakers: Vec<SpeakerHudRowView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeakerHudRenderStats {
    pub primitive_count: usize,
    pub rendered_speaker_rows: usize,
    pub theme_id: DawThemeId,
}

#[must_use]
pub fn sanitize_viewport_dim(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value.max(fallback)
    } else {
        fallback
    }
}

#[must_use]
pub fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[must_use]
pub fn normalized_ratio(value: f32, min_val: f32, max_val: f32) -> f32 {
    let span = max_val - min_val;
    if !span.is_finite() || span <= 0.0 {
        return 0.0;
    }
    let safe = sanitize_finite(value, min_val);
    ((safe - min_val) / span).clamp(0.0, 1.0)
}

#[must_use]
pub fn peak_level_compliance(peak_dbfs: f32) -> ComplianceLevel {
    let safe = sanitize_finite(peak_dbfs, PEAK_MIN_DBFS);
    if safe > -1.0 {
        ComplianceLevel::Fail
    } else if safe > -6.0 {
        ComplianceLevel::Warning
    } else {
        ComplianceLevel::Pass
    }
}

#[must_use]
pub fn sample_9_1_6_view_model(theme_id: DawThemeId) -> SpeakerArrayComplianceHudViewModel {
    let labels = [
        "左前",
        "右前",
        "中置",
        "低频效果",
        "左环绕",
        "右环绕",
        "左后环绕",
        "右后环绕",
        "左宽",
        "右宽",
        "左前顶置",
        "右前顶置",
        "左中顶置",
        "右中顶置",
        "左后顶置",
        "右后顶置",
    ];
    let mut speakers = Vec::with_capacity(labels.len());
    for (idx, label) in labels.iter().enumerate() {
        let idx_f = idx as f32;
        speakers.push(SpeakerHudRowView {
            channel_label: (*label).to_string(),
            trim_gain_db: ((idx_f % 5.0) - 2.0) * 0.5,
            delay_ms: idx_f * 1.25,
            invert_polarity: idx == 3,
            muted: idx == 15,
            peak_dbfs: -18.0 + idx_f * 1.15,
        });
    }
    SpeakerArrayComplianceHudViewModel {
        theme_id,
        layout_label: "9.1.6".to_string(),
        integrated_lkfs: -24.2,
        target_lkfs: -24.0,
        true_peak_dbtp: -2.1,
        compliance: ComplianceLevel::Pass,
        binaural_bypassed: false,
        speakers,
    }
}
