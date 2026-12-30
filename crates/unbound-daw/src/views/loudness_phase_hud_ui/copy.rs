pub const COPY_ACC_ROOT: &str = "相位相关仪与响度历史曲线平视显示器";
pub const COPY_ACC_CANVAS: &str = "相位条、短期与集成响度数值卡片、真峰值告警灯与历史曲线画布";
pub const COPY_HUD_TITLE: &str = "相位与响度平视仪表";
pub const COPY_HUD_SUBTITLE: &str = "相位相关条 · 短期与集成响度 · 历史曲线 · 真峰值告警";

pub const COPY_PHASE_TITLE: &str = "相位相关仪";
pub const COPY_PHASE_IN_PHASE: &str = "同相稳定";
pub const COPY_PHASE_WIDE: &str = "声场偏宽";
pub const COPY_PHASE_OUT_OF_PHASE: &str = "反相告警";
pub const COPY_PHASE_TICK_NEG: &str = "反相";
pub const COPY_PHASE_TICK_ZERO: &str = "零点";
pub const COPY_PHASE_TICK_POS: &str = "同相";

pub const COPY_SHORT_TERM_TITLE: &str = "短期响度";
pub const COPY_SHORT_TERM_SUB: &str = "三秒滑动窗口";
pub const COPY_INTEGRATED_TITLE: &str = "集成响度";
pub const COPY_INTEGRATED_SUB: &str = "全段门控平均";
pub const COPY_SILENCE_LABEL: &str = "静音";

pub const COPY_TRUE_PEAK_TITLE: &str = "真峰值告警灯";
pub const COPY_TRUE_PEAK_OK: &str = "峰值正常";
pub const COPY_TRUE_PEAK_ALERT: &str = "峰值超标";
pub const COPY_TRUE_PEAK_LATCHED: &str = "超标已锁存";
pub const COPY_BTN_RESET_PEAK: &str = "复位告警";

pub const COPY_HISTORY_TITLE: &str = "响度历史曲线";
pub const COPY_LEGEND_SHORT_TERM: &str = "短期";
pub const COPY_LEGEND_INTEGRATED: &str = "集成";
pub const COPY_LEGEND_TARGET: &str = "目标";
pub const COPY_LEGEND_PEAK_EVENT: &str = "超标";
pub const COPY_HISTORY_OLD: &str = "较早";
pub const COPY_HISTORY_MID: &str = "中段";
pub const COPY_HISTORY_NOW: &str = "当前";

pub const COPY_PRESET_STREAMING: &str = "流媒体";
pub const COPY_PRESET_BROADCAST: &str = "广电";
pub const COPY_PRESET_MASTERING: &str = "母带";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_HUD_TITLE,
    COPY_HUD_SUBTITLE,
    COPY_PHASE_TITLE,
    COPY_PHASE_IN_PHASE,
    COPY_PHASE_WIDE,
    COPY_PHASE_OUT_OF_PHASE,
    COPY_PHASE_TICK_NEG,
    COPY_PHASE_TICK_ZERO,
    COPY_PHASE_TICK_POS,
    COPY_SHORT_TERM_TITLE,
    COPY_SHORT_TERM_SUB,
    COPY_INTEGRATED_TITLE,
    COPY_INTEGRATED_SUB,
    COPY_SILENCE_LABEL,
    COPY_TRUE_PEAK_TITLE,
    COPY_TRUE_PEAK_OK,
    COPY_TRUE_PEAK_ALERT,
    COPY_TRUE_PEAK_LATCHED,
    COPY_BTN_RESET_PEAK,
    COPY_HISTORY_TITLE,
    COPY_LEGEND_SHORT_TERM,
    COPY_LEGEND_INTEGRATED,
    COPY_LEGEND_TARGET,
    COPY_LEGEND_PEAK_EVENT,
    COPY_HISTORY_OLD,
    COPY_HISTORY_MID,
    COPY_HISTORY_NOW,
    COPY_PRESET_STREAMING,
    COPY_PRESET_BROADCAST,
    COPY_PRESET_MASTERING,
];

#[must_use]
pub fn format_lufs_zh(value: f32) -> String {
    if !value.is_finite() || value <= -69.5 {
        return COPY_SILENCE_LABEL.to_string();
    }
    let clamped = value.clamp(-60.0, 0.0);
    format!("{clamped:.1} LUFS")
}

#[must_use]
pub fn format_true_peak_zh(value: f32) -> String {
    if !value.is_finite() || value <= -69.5 {
        return COPY_SILENCE_LABEL.to_string();
    }
    let clamped = value.clamp(-60.0, 6.0);
    if clamped >= 0.05 {
        format!("+{clamped:.1} dBTP")
    } else {
        format!("{clamped:.1} dBTP")
    }
}

#[must_use]
pub fn format_phase_zh(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    if clamped >= 0.005 {
        format!("+{clamped:.2}")
    } else if clamped <= -0.005 {
        format!("{clamped:.2}")
    } else {
        "0.00".to_string()
    }
}

#[must_use]
pub fn format_phase_state_zh(value: f32) -> &'static str {
    if !value.is_finite() || value >= 0.35 {
        COPY_PHASE_IN_PHASE
    } else if value >= 0.0 {
        COPY_PHASE_WIDE
    } else {
        COPY_PHASE_OUT_OF_PHASE
    }
}

#[must_use]
pub fn format_scale_tick(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(-60.0, 0.0)
    } else {
        -14.0
    };
    format!("{clamped:.0}")
}

#[must_use]
pub fn format_target_badge_zh(label_zh: &str, target_lufs: f32, ceiling_dbtp: f32) -> String {
    let target = if target_lufs.is_finite() {
        target_lufs.clamp(-36.0, -6.0)
    } else {
        -14.0
    };
    let ceiling = if ceiling_dbtp.is_finite() {
        ceiling_dbtp.clamp(-6.0, 0.0)
    } else {
        -1.0
    };
    format!("{label_zh} {target:.0} / {ceiling:.1}")
}
