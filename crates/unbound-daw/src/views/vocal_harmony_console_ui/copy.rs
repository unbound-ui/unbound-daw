use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_harmony_console_ui::state::{AlignAuditionMode, ConsoleScalePreset};

pub const COPY_ACC_ROOT: &str = "人声和声与多轨对齐控制台根容器";
pub const COPY_ACC_CANVAS: &str = "人声和声与多轨对齐控制台画布";
pub const COPY_VIEW_TITLE: &str = "人声和声与多轨对齐控制台";
pub const COPY_VIEW_SUBTITLE: &str = "调式校正宏控 · 四声部和声混音 · 多轨瞬态对齐";

pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";
pub const COPY_THEME_WARM: &str = "暖模拟主题";
pub const COPY_THEME_HC: &str = "高对比度主题";

pub const COPY_SECTION_MACRO: &str = "调式校正宏控条";
pub const COPY_SECTION_MIXER: &str = "四声部和声混音器与主唱干声";
pub const COPY_SECTION_ALIGN: &str = "多轨人声对齐对比控制栏";

pub const COPY_BTN_SNAP_ALL: &str = "一键吸附调式";
pub const COPY_BTN_RUN_ALIGN: &str = "一键对齐";

pub const COPY_LABEL_ROOT: &str = "根音";
pub const COPY_LABEL_SCALE: &str = "调式";
pub const COPY_LABEL_CORRECTION_STRENGTH: &str = "校正强度";
pub const COPY_LABEL_RETUNE_SPEED: &str = "回拉速度";
pub const COPY_LABEL_VIBRATO_PRESERVE: &str = "颤音保留";
pub const COPY_LABEL_NATURAL_DRIFT: &str = "自然漂移";
pub const COPY_LABEL_SIBILANCE_SENS: &str = "气音直通灵敏度";

pub const COPY_LEAD_TITLE: &str = "主唱干声";
pub const COPY_LEAD_SUBTITLE: &str = "直通主声部";
pub const COPY_LEAD_BADGE: &str = "直通监听";
pub const COPY_LEAD_GAIN: &str = "干声增益";

pub const COPY_VOICE_ROLES: [&str; 4] = ["高声部和声", "中声部和声", "次中声部和声", "低声部和声"];

pub const COPY_BADGE_ENABLED: &str = "启";
pub const COPY_BADGE_MUTE: &str = "静";
pub const COPY_BADGE_SOLO: &str = "独";
pub const COPY_LABEL_INTERVAL: &str = "音程";
pub const COPY_LABEL_FORMANT: &str = "共振峰";
pub const COPY_LABEL_PAN: &str = "声像";
pub const COPY_LABEL_GAIN: &str = "增益";

pub const COPY_LABEL_TIME_TIGHTNESS: &str = "时间紧致度";
pub const COPY_LABEL_PITCH_TIGHTNESS: &str = "音高紧致度";
pub const COPY_ALIGN_READY: &str = "已完成对齐";
pub const COPY_ALIGN_PENDING: &str = "等待对齐";
pub const COPY_ALIGN_LEGEND_BEFORE: &str = "对齐前瞬态偏差";
pub const COPY_ALIGN_LEGEND_AFTER: &str = "对齐后瞬态偏差";
pub const COPY_ALIGN_AXIS_START: &str = "瞬态 1";
pub const COPY_ALIGN_AXIS_MID: &str = "瞬态 8";
pub const COPY_ALIGN_AXIS_END: &str = "瞬态 16";

pub const COPY_AUDITION_ORIGINAL: &str = "原声";
pub const COPY_AUDITION_ALIGNED: &str = "对齐";
pub const COPY_AUDITION_COMPARE: &str = "对比";

pub const COPY_SCALE_MAJOR: &str = "自然大调";
pub const COPY_SCALE_NATURAL_MINOR: &str = "自然小调";
pub const COPY_SCALE_PENTATONIC_MAJOR: &str = "大调五声";
pub const COPY_SCALE_DORIAN: &str = "多利亚调式";
pub const COPY_SCALE_CHROMATIC: &str = "半音阶";

pub const COPY_ROOT_NAMES: [&str; 12] = [
    "C 调",
    "升 C 调",
    "D 调",
    "降 E 调",
    "E 调",
    "F 调",
    "升 F 调",
    "G 调",
    "降 A 调",
    "A 调",
    "降 B 调",
    "B 调",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_THEME_WARM,
    COPY_THEME_HC,
    COPY_SECTION_MACRO,
    COPY_SECTION_MIXER,
    COPY_SECTION_ALIGN,
    COPY_BTN_SNAP_ALL,
    COPY_BTN_RUN_ALIGN,
    COPY_LABEL_ROOT,
    COPY_LABEL_SCALE,
    COPY_LABEL_CORRECTION_STRENGTH,
    COPY_LABEL_RETUNE_SPEED,
    COPY_LABEL_VIBRATO_PRESERVE,
    COPY_LABEL_NATURAL_DRIFT,
    COPY_LABEL_SIBILANCE_SENS,
    COPY_LEAD_TITLE,
    COPY_LEAD_SUBTITLE,
    COPY_LEAD_BADGE,
    COPY_LEAD_GAIN,
    COPY_BADGE_ENABLED,
    COPY_BADGE_MUTE,
    COPY_BADGE_SOLO,
    COPY_LABEL_INTERVAL,
    COPY_LABEL_FORMANT,
    COPY_LABEL_PAN,
    COPY_LABEL_GAIN,
    COPY_LABEL_TIME_TIGHTNESS,
    COPY_LABEL_PITCH_TIGHTNESS,
    COPY_ALIGN_READY,
    COPY_ALIGN_PENDING,
    COPY_ALIGN_LEGEND_BEFORE,
    COPY_ALIGN_LEGEND_AFTER,
    COPY_ALIGN_AXIS_START,
    COPY_ALIGN_AXIS_MID,
    COPY_ALIGN_AXIS_END,
    COPY_AUDITION_ORIGINAL,
    COPY_AUDITION_ALIGNED,
    COPY_AUDITION_COMPARE,
    COPY_SCALE_MAJOR,
    COPY_SCALE_NATURAL_MINOR,
    COPY_SCALE_PENTATONIC_MAJOR,
    COPY_SCALE_DORIAN,
    COPY_SCALE_CHROMATIC,
];

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM,
        DawThemeId::HighContrast => COPY_THEME_HC,
    }
}

#[must_use]
pub const fn root_name_zh(root_pc: u8) -> &'static str {
    COPY_ROOT_NAMES[(root_pc as usize) % COPY_ROOT_NAMES.len()]
}

#[must_use]
pub const fn scale_name_zh(preset: ConsoleScalePreset) -> &'static str {
    match preset {
        ConsoleScalePreset::Major => COPY_SCALE_MAJOR,
        ConsoleScalePreset::NaturalMinor => COPY_SCALE_NATURAL_MINOR,
        ConsoleScalePreset::PentatonicMajor => COPY_SCALE_PENTATONIC_MAJOR,
        ConsoleScalePreset::Dorian => COPY_SCALE_DORIAN,
        ConsoleScalePreset::Chromatic => COPY_SCALE_CHROMATIC,
    }
}

#[must_use]
pub const fn audition_mode_zh(mode: AlignAuditionMode) -> &'static str {
    match mode {
        AlignAuditionMode::Original => COPY_AUDITION_ORIGINAL,
        AlignAuditionMode::Aligned => COPY_AUDITION_ALIGNED,
        AlignAuditionMode::SplitCompare => COPY_AUDITION_COMPARE,
    }
}

#[must_use]
pub const fn voice_role_zh(voice_index: u8) -> &'static str {
    COPY_VOICE_ROLES[(voice_index as usize) % COPY_VOICE_ROLES.len()]
}

#[must_use]
pub fn format_key_summary_zh(root_pc: u8, preset: ConsoleScalePreset) -> String {
    format!("主调：{} {}", root_name_zh(root_pc), scale_name_zh(preset))
}

#[must_use]
pub fn format_root_selector_zh(root_pc: u8) -> String {
    format!("根音：{}", root_name_zh(root_pc))
}

#[must_use]
pub fn format_scale_selector_zh(preset: ConsoleScalePreset) -> String {
    format!("调式：{}", scale_name_zh(preset))
}

#[must_use]
pub fn format_percent_zh(value: u8) -> String {
    format!("{value}%")
}

#[must_use]
pub fn format_retune_ms_zh(ms: u16) -> String {
    format!("{ms} 毫秒")
}

#[must_use]
pub fn format_interval_zh(semitones: i8) -> String {
    if semitones > 0 {
        format!("+{semitones} 半音")
    } else if semitones < 0 {
        format!("{semitones} 半音")
    } else {
        String::from("同度 0 半音")
    }
}

#[must_use]
pub fn format_formant_zh(cents: i16) -> String {
    if cents > 0 {
        format!("共振峰 +{cents} 音分")
    } else if cents < 0 {
        format!("共振峰 {cents} 音分")
    } else {
        String::from("共振峰 0 音分")
    }
}

#[must_use]
pub fn format_pan_zh(pan: f32) -> String {
    let pct = (pan.clamp(-1.0, 1.0) * 100.0).round() as i32;
    if pct < -1 {
        format!("左 {}%", pct.abs())
    } else if pct > 1 {
        format!("右 {pct}%")
    } else {
        String::from("居中")
    }
}

#[must_use]
pub fn format_gain_db_zh(gain_db: f32) -> String {
    let clamped = gain_db.clamp(-24.0, 6.0);
    if clamped >= 0.05 {
        format!("+{clamped:.1} 分贝")
    } else {
        format!("{clamped:.1} 分贝")
    }
}

#[must_use]
pub fn format_guide_track_zh(guide_index: usize) -> String {
    format!("参考轨：第 {} 轨", guide_index.saturating_add(1))
}

#[must_use]
pub fn format_follow_track_zh(follow_index: usize, track_count: usize) -> String {
    format!(
        "跟唱轨：第 {} 轨 / 共 {} 轨",
        follow_index.saturating_add(1),
        track_count.max(1)
    )
}

#[must_use]
pub fn format_mean_before_zh(ms: f32) -> String {
    format!("对齐前均差：{:.1} 毫秒", ms.max(0.0))
}

#[must_use]
pub fn format_mean_after_zh(ms: f32) -> String {
    format!("对齐后均差：{:.1} 毫秒", ms.max(0.0))
}

#[must_use]
pub fn format_tighten_ratio_zh(before_ms: f32, after_ms: f32) -> String {
    let before = before_ms.max(0.0);
    let after = after_ms.max(0.0);
    if before <= 0.01 {
        return String::from("已锁定零差");
    }
    let ratio = (((before - after).max(0.0) / before) * 100.0).round() as u32;
    format!("收紧 {ratio}%")
}
