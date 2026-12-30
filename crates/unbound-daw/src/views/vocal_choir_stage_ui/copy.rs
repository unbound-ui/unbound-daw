pub const COPY_ACC_ROOT: &str = "人声合唱舞台与共振峰工作台";
pub const COPY_ACC_CANVAS: &str = "人声合唱声像舞台与共振峰包络对比画布";
pub const COPY_VIEW_TITLE: &str = "合唱舞台与共振峰对比";
pub const COPY_STAGE_TITLE: &str = "合唱舞台声像";
pub const COPY_STAGE_SUBTITLE: &str = "主唱参考点 · 八声部声像与纵深分布";
pub const COPY_LEAD_LABEL: &str = "主唱";
pub const COPY_AXIS_LEFT: &str = "左声道";
pub const COPY_AXIS_CENTER: &str = "中置";
pub const COPY_AXIS_RIGHT: &str = "右声道";
pub const COPY_RING_NEAR: &str = "近场";
pub const COPY_RING_MID: &str = "中场";
pub const COPY_RING_FAR: &str = "远场";
pub const COPY_EMPTY_STAGE_HINT: &str = "当前未启用和声声部，开启任意声部后将在此显示舞台站位";

pub const COPY_FORMANT_TITLE: &str = "共振峰包络对比";
pub const COPY_FORMANT_DRY_LEGEND: &str = "原声包络";
pub const COPY_FORMANT_SHIFTED_LEGEND: &str = "偏移包络";
pub const COPY_FORMANT_SHIFT_LABEL: &str = "共振峰偏移";
pub const COPY_THROAT_RATIO_LABEL: &str = "咽喉长度倍率";
pub const COPY_FORMANT_EMPTY_VOICE: &str = "未选中和声声部，当前仅显示原声参考包络";

pub const COPY_PROTECTION_TITLE: &str = "呼吸与齿音保护";
pub const COPY_PROTECTION_ON: &str = "保护开启";
pub const COPY_PROTECTION_BYPASSING: &str = "齿音直通中";
pub const COPY_PROTECTION_OFF: &str = "保护关闭";
pub const COPY_SIBILANCE_ACTIVITY_LABEL: &str = "瞬态旁通活跃度";
pub const COPY_BREATH_FLOOR_LABEL: &str = "呼吸底噪门限";
pub const COPY_UNVOICED_DRY_LABEL: &str = "清音干声直通";
pub const COPY_LEAD_PASSTHROUGH_ON: &str = "主唱直通已开启";
pub const COPY_LEAD_PASSTHROUGH_OFF: &str = "主唱直通已关闭";

pub const COPY_PRESET_EMPTY: &str = "空舞台参考";
pub const COPY_PRESET_SATB: &str = "四部圣咏合唱";
pub const COPY_PRESET_EIGHT_VOICE: &str = "八声部宽幅合唱";
pub const COPY_VOICE_MUTED: &str = "静音";
pub const COPY_VOICE_SOLO: &str = "独奏";
pub const COPY_VOICE_ACTIVE: &str = "发声中";
pub const COPY_VOICE_IDLE: &str = "待机";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_STAGE_TITLE,
    COPY_STAGE_SUBTITLE,
    COPY_LEAD_LABEL,
    COPY_AXIS_LEFT,
    COPY_AXIS_CENTER,
    COPY_AXIS_RIGHT,
    COPY_RING_NEAR,
    COPY_RING_MID,
    COPY_RING_FAR,
    COPY_EMPTY_STAGE_HINT,
    COPY_FORMANT_TITLE,
    COPY_FORMANT_DRY_LEGEND,
    COPY_FORMANT_SHIFTED_LEGEND,
    COPY_FORMANT_SHIFT_LABEL,
    COPY_THROAT_RATIO_LABEL,
    COPY_FORMANT_EMPTY_VOICE,
    COPY_PROTECTION_TITLE,
    COPY_PROTECTION_ON,
    COPY_PROTECTION_BYPASSING,
    COPY_PROTECTION_OFF,
    COPY_SIBILANCE_ACTIVITY_LABEL,
    COPY_BREATH_FLOOR_LABEL,
    COPY_UNVOICED_DRY_LABEL,
    COPY_LEAD_PASSTHROUGH_ON,
    COPY_LEAD_PASSTHROUGH_OFF,
    COPY_PRESET_EMPTY,
    COPY_PRESET_SATB,
    COPY_PRESET_EIGHT_VOICE,
    COPY_VOICE_MUTED,
    COPY_VOICE_SOLO,
    COPY_VOICE_ACTIVE,
    COPY_VOICE_IDLE,
];

#[must_use]
pub fn format_header_voice_badge(active_count: usize, total_slots: usize) -> String {
    format!("启用声部 {active_count}/{total_slots}")
}

#[must_use]
pub fn format_pan_zh(pan_norm: f32) -> String {
    let clamped = if pan_norm.is_finite() {
        pan_norm.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped.abs() * 100.0).round() as i32;
    if pct <= 2 {
        "居中".to_string()
    } else if clamped < 0.0 {
        format!("左 {pct}%")
    } else {
        format!("右 {pct}%")
    }
}

#[must_use]
pub fn format_depth_zh(depth_norm: f32) -> String {
    let clamped = if depth_norm.is_finite() {
        depth_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as i32;
    format!("纵深 {pct}%")
}

#[must_use]
pub fn format_formant_shift_zh(semitones: f32) -> String {
    let clamped = if semitones.is_finite() {
        semitones.clamp(-12.0, 12.0)
    } else {
        0.0
    };
    if clamped >= 0.05 {
        format!("+{clamped:.1} 半音")
    } else if clamped <= -0.05 {
        format!("{clamped:.1} 半音")
    } else {
        "0.0 半音".to_string()
    }
}

#[must_use]
pub fn format_throat_ratio_zh(ratio: f32) -> String {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.5, 2.0)
    } else {
        1.0
    };
    format!("{clamped:.2} 倍")
}

#[must_use]
pub fn format_selected_voice_summary(
    slot: u8,
    name_zh: &str,
    pan_norm: f32,
    depth_norm: f32,
    micro_delay_ms: f32,
) -> String {
    let delay = if micro_delay_ms.is_finite() {
        micro_delay_ms.clamp(0.0, 40.0)
    } else {
        0.0
    };
    format!(
        "声部 {} · {} · {} · {} · 微延迟 {:.1} 毫秒",
        slot + 1,
        name_zh,
        format_pan_zh(pan_norm),
        format_depth_zh(depth_norm),
        delay
    )
}

#[must_use]
pub fn format_percent_zh(norm: f32) -> String {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{}%", (clamped * 100.0).round() as i32)
}

#[must_use]
pub fn format_db_zh(db: f32) -> String {
    let clamped = if db.is_finite() {
        db.clamp(-96.0, 12.0)
    } else {
        -96.0
    };
    format!("{clamped:.1} 分贝")
}
