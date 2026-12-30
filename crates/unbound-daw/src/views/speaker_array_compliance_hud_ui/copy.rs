pub const COPY_HUD_TITLE: &str = "扬声器阵列校准与合规监测";
pub const COPY_HUD_SUBTITLE: &str = "多声道延时对齐、电平微调、极性相位与响度合规视图";
pub const COPY_ACC_HUD_ROOT: &str = "扬声器阵列校准与合规监测面板";
pub const COPY_ACC_HUD_TABLE: &str = "扬声器声道校准表";

pub const COPY_LAYOUT_PREFIX: &str = "当前阵型：";
pub const COPY_LAYOUT_FALLBACK: &str = "未命名阵型";

pub const COPY_COMPLIANCE_PASS: &str = "合规";
pub const COPY_COMPLIANCE_WARNING: &str = "预警";
pub const COPY_COMPLIANCE_FAIL: &str = "超限";

pub const COPY_BINAURAL_ACTIVE: &str = "双耳监听：已启用";
pub const COPY_BINAURAL_BYPASSED: &str = "双耳监听：已旁通";
pub const COPY_BINAURAL_NOTE_ACTIVE: &str = "头相关传递函数双耳折叠输出正常";
pub const COPY_BINAURAL_NOTE_BYPASSED: &str = "当前为多声道物理扬声器直出校验模式";

pub const COPY_KPI_INTEGRATED: &str = "综合响度";
pub const COPY_KPI_TARGET: &str = "目标响度";
pub const COPY_KPI_DELTA: &str = "响度偏差";
pub const COPY_KPI_TRUE_PEAK: &str = "真峰值";

pub const COPY_UNIT_DB: &str = "分贝";
pub const COPY_UNIT_MS: &str = "毫秒";
pub const COPY_UNIT_LKFS: &str = "响度单位";
pub const COPY_UNIT_DBTP: &str = "真峰值分贝";

pub const COPY_COL_CHANNEL: &str = "声道";
pub const COPY_COL_TRIM: &str = "电平微调";
pub const COPY_COL_DELAY: &str = "延时对齐";
pub const COPY_COL_POLARITY: &str = "极性";
pub const COPY_COL_MUTE: &str = "静音";
pub const COPY_COL_PEAK: &str = "峰值电平";

pub const COPY_POLARITY_NORMAL: &str = "正相";
pub const COPY_POLARITY_INVERTED: &str = "反相";

pub const COPY_STATE_ACTIVE: &str = "启用";
pub const COPY_STATE_MUTED: &str = "静音";

pub const COPY_EMPTY_SPEAKERS: &str = "当前阵列没有可显示的扬声器声道数据";
pub const COPY_CHANNEL_FALLBACK: &str = "未命名声道";

pub const COPY_LEGEND_PASS: &str = "正常合规";
pub const COPY_LEGEND_WARN: &str = "阈值预警";
pub const COPY_LEGEND_FAIL: &str = "超出上限";
pub const COPY_FOOTER_COUNT_PREFIX: &str = "已渲染声道：";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_HUD_TITLE,
    COPY_HUD_SUBTITLE,
    COPY_ACC_HUD_ROOT,
    COPY_ACC_HUD_TABLE,
    COPY_LAYOUT_PREFIX,
    COPY_LAYOUT_FALLBACK,
    COPY_COMPLIANCE_PASS,
    COPY_COMPLIANCE_WARNING,
    COPY_COMPLIANCE_FAIL,
    COPY_BINAURAL_ACTIVE,
    COPY_BINAURAL_BYPASSED,
    COPY_BINAURAL_NOTE_ACTIVE,
    COPY_BINAURAL_NOTE_BYPASSED,
    COPY_KPI_INTEGRATED,
    COPY_KPI_TARGET,
    COPY_KPI_DELTA,
    COPY_KPI_TRUE_PEAK,
    COPY_UNIT_DB,
    COPY_UNIT_MS,
    COPY_UNIT_LKFS,
    COPY_UNIT_DBTP,
    COPY_COL_CHANNEL,
    COPY_COL_TRIM,
    COPY_COL_DELAY,
    COPY_COL_POLARITY,
    COPY_COL_MUTE,
    COPY_COL_PEAK,
    COPY_POLARITY_NORMAL,
    COPY_POLARITY_INVERTED,
    COPY_STATE_ACTIVE,
    COPY_STATE_MUTED,
    COPY_EMPTY_SPEAKERS,
    COPY_CHANNEL_FALLBACK,
    COPY_LEGEND_PASS,
    COPY_LEGEND_WARN,
    COPY_LEGEND_FAIL,
    COPY_FOOTER_COUNT_PREFIX,
];

#[must_use]
pub fn format_layout_badge(layout_label: &str) -> String {
    let trimmed = layout_label.trim();
    if trimmed.is_empty() {
        format!("{COPY_LAYOUT_PREFIX}{COPY_LAYOUT_FALLBACK}")
    } else {
        format!("{COPY_LAYOUT_PREFIX}{trimmed}")
    }
}

#[must_use]
pub fn format_lkfs(value: f32) -> String {
    let safe = if value.is_finite() { value } else { 0.0 };
    format!("{safe:.1} {COPY_UNIT_LKFS}")
}

#[must_use]
pub fn format_delta_lkfs(integrated: f32, target: f32) -> String {
    let safe_i = if integrated.is_finite() {
        integrated
    } else {
        0.0
    };
    let safe_t = if target.is_finite() { target } else { 0.0 };
    let delta = safe_i - safe_t;
    format!("{delta:+.1} {COPY_UNIT_LKFS}")
}

#[must_use]
pub fn format_dbtp(value: f32) -> String {
    let safe = if value.is_finite() { value } else { 0.0 };
    format!("{safe:.1} {COPY_UNIT_DBTP}")
}

#[must_use]
pub fn format_signed_db(value: f32) -> String {
    let safe = if value.is_finite() { value } else { 0.0 };
    format!("{safe:+.1} {COPY_UNIT_DB}")
}

#[must_use]
pub fn format_db(value: f32) -> String {
    let safe = if value.is_finite() { value } else { 0.0 };
    format!("{safe:.1} {COPY_UNIT_DB}")
}

#[must_use]
pub fn format_delay_ms(value: f32) -> String {
    let safe = if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
    };
    format!("{safe:.2} {COPY_UNIT_MS}")
}

#[must_use]
pub fn format_rendered_count(rendered: usize, total: usize) -> String {
    format!("{COPY_FOOTER_COUNT_PREFIX}{rendered}/{total}")
}
