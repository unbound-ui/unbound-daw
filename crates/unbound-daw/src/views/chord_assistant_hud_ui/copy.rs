use crate::views::chord_assistant_hud_ui::{
    HarmonicRole, ScaleQuality, TensionLevel, VoiceLeadingMetric,
};

pub const COPY_ACC_ROOT: &str = "和弦助手浮窗面板";
pub const COPY_ACC_KEY_BADGE: &str = "当前调性与调式徽章";
pub const COPY_ACC_CHORD_CARDS: &str = "推荐和弦卡片列表";
pub const COPY_ACC_VOICE_LEADING: &str = "声部导音评分面板";

pub const COPY_HUD_TITLE: &str = "和弦助手";
pub const COPY_HUD_SUBTITLE: &str = "实时调性分析、功能性推荐和弦与声部导音平滑度评估";

pub const COPY_SECTION_KEY_CONTEXT: &str = "当前调性";
pub const COPY_SECTION_RECOMMENDED: &str = "推荐和弦进行";
pub const COPY_SECTION_VOICE_LEADING: &str = "声部导音评分";
pub const COPY_SECTION_PREVIEW: &str = "当前和弦进行预览";

pub const COPY_KEY_CONFIDENCE_LABEL: &str = "调性置信度";
pub const COPY_KEY_RELATIVE_LABEL: &str = "关系调性";

pub const COPY_SCALE_MAJOR: &str = "大调";
pub const COPY_SCALE_MINOR: &str = "小调";
pub const COPY_SCALE_DORIAN: &str = "多利亚调式";
pub const COPY_SCALE_MIXOLYDIAN: &str = "混合利底亚调式";

pub const COPY_ROLE_TONIC: &str = "主功能";
pub const COPY_ROLE_SUBDOMINANT: &str = "下属功能";
pub const COPY_ROLE_DOMINANT: &str = "属功能";
pub const COPY_ROLE_BORROWED: &str = "借用和弦";

pub const COPY_TENSION_LOW: &str = "张力低";
pub const COPY_TENSION_MEDIUM: &str = "张力中";
pub const COPY_TENSION_HIGH: &str = "张力高";

pub const COPY_STATUS_SELECTED: &str = "已选中";
pub const COPY_STATUS_AUDITIONING: &str = "试听中";
pub const COPY_STATUS_TOP_PICK: &str = "首选推荐";
pub const COPY_STATUS_CANDIDATE: &str = "候选推荐";

pub const COPY_METRIC_OVERALL: &str = "综合平滑度";
pub const COPY_METRIC_COMMON_TONES: &str = "共同音保持";
pub const COPY_METRIC_STEPWISE: &str = "声部级进率";
pub const COPY_METRIC_BASS_CONTINUITY: &str = "低音走向连贯";
pub const COPY_METRIC_LEADING_TONE: &str = "导音倾向解决";

pub const COPY_EMPTY_RECOMMENDATIONS: &str = "暂无推荐和弦，请先输入音符或选定调性";
pub const COPY_FOOTER_HINT: &str = "点击和弦卡片试听并查看声部导音评分明细";

pub const COPY_QUALITY_MAJOR_SEVENTH: &str = "大七和弦";
pub const COPY_QUALITY_MINOR_SEVENTH: &str = "小七和弦";
pub const COPY_QUALITY_DOMINANT_SEVENTH: &str = "属七和弦";
pub const COPY_QUALITY_HALF_DIMINISHED: &str = "半减七和弦";
pub const COPY_QUALITY_MAJOR_TRIAD: &str = "大三和弦";
pub const COPY_QUALITY_MINOR_TRIAD: &str = "小三和弦";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_KEY_BADGE,
    COPY_ACC_CHORD_CARDS,
    COPY_ACC_VOICE_LEADING,
    COPY_HUD_TITLE,
    COPY_HUD_SUBTITLE,
    COPY_SECTION_KEY_CONTEXT,
    COPY_SECTION_RECOMMENDED,
    COPY_SECTION_VOICE_LEADING,
    COPY_SECTION_PREVIEW,
    COPY_KEY_CONFIDENCE_LABEL,
    COPY_KEY_RELATIVE_LABEL,
    COPY_SCALE_MAJOR,
    COPY_SCALE_MINOR,
    COPY_SCALE_DORIAN,
    COPY_SCALE_MIXOLYDIAN,
    COPY_ROLE_TONIC,
    COPY_ROLE_SUBDOMINANT,
    COPY_ROLE_DOMINANT,
    COPY_ROLE_BORROWED,
    COPY_TENSION_LOW,
    COPY_TENSION_MEDIUM,
    COPY_TENSION_HIGH,
    COPY_STATUS_SELECTED,
    COPY_STATUS_AUDITIONING,
    COPY_STATUS_TOP_PICK,
    COPY_STATUS_CANDIDATE,
    COPY_METRIC_OVERALL,
    COPY_METRIC_COMMON_TONES,
    COPY_METRIC_STEPWISE,
    COPY_METRIC_BASS_CONTINUITY,
    COPY_METRIC_LEADING_TONE,
    COPY_EMPTY_RECOMMENDATIONS,
    COPY_FOOTER_HINT,
    COPY_QUALITY_MAJOR_SEVENTH,
    COPY_QUALITY_MINOR_SEVENTH,
    COPY_QUALITY_DOMINANT_SEVENTH,
    COPY_QUALITY_HALF_DIMINISHED,
    COPY_QUALITY_MAJOR_TRIAD,
    COPY_QUALITY_MINOR_TRIAD,
];

#[must_use]
pub const fn scale_quality_label(quality: ScaleQuality) -> &'static str {
    match quality {
        ScaleQuality::Major => COPY_SCALE_MAJOR,
        ScaleQuality::Minor => COPY_SCALE_MINOR,
        ScaleQuality::Dorian => COPY_SCALE_DORIAN,
        ScaleQuality::Mixolydian => COPY_SCALE_MIXOLYDIAN,
    }
}

#[must_use]
pub const fn harmonic_role_label(role: HarmonicRole) -> &'static str {
    match role {
        HarmonicRole::Tonic => COPY_ROLE_TONIC,
        HarmonicRole::Subdominant => COPY_ROLE_SUBDOMINANT,
        HarmonicRole::Dominant => COPY_ROLE_DOMINANT,
        HarmonicRole::Borrowed => COPY_ROLE_BORROWED,
    }
}

#[must_use]
pub const fn tension_level_label(level: TensionLevel) -> &'static str {
    match level {
        TensionLevel::Low => COPY_TENSION_LOW,
        TensionLevel::Medium => COPY_TENSION_MEDIUM,
        TensionLevel::High => COPY_TENSION_HIGH,
    }
}

#[must_use]
pub const fn voice_leading_metric_label(metric: VoiceLeadingMetric) -> &'static str {
    match metric {
        VoiceLeadingMetric::OverallSmoothness => COPY_METRIC_OVERALL,
        VoiceLeadingMetric::CommonToneRetention => COPY_METRIC_COMMON_TONES,
        VoiceLeadingMetric::StepwiseMotion => COPY_METRIC_STEPWISE,
        VoiceLeadingMetric::BassContinuity => COPY_METRIC_BASS_CONTINUITY,
        VoiceLeadingMetric::LeadingToneResolution => COPY_METRIC_LEADING_TONE,
    }
}

#[must_use]
pub fn format_percent_int(score: f32) -> String {
    let clamped = if score.is_finite() {
        score.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as u32;
    format!("{pct}%")
}

#[must_use]
pub fn format_key_badge_title(root_name: &str, quality: ScaleQuality) -> String {
    format!("{root_name} {}", scale_quality_label(quality))
}

#[must_use]
pub fn format_key_confidence(confidence: f32) -> String {
    format!(
        "{COPY_KEY_CONFIDENCE_LABEL} {}",
        format_percent_int(confidence)
    )
}

#[must_use]
pub fn format_relative_key(relative_key_label: &str) -> String {
    format!("{COPY_KEY_RELATIVE_LABEL}：{relative_key_label}")
}

#[must_use]
pub fn format_chord_meta(common_tones: u8, avg_semitone_step: f32) -> String {
    let step = if avg_semitone_step.is_finite() {
        avg_semitone_step.max(0.0)
    } else {
        0.0
    };
    format!("共同音 {common_tones} · 均移 {step:.1} 半音")
}
