pub const COPY_TITLE: &str = "声学校准控制台";
pub const COPY_TAB_POINTS: &str = "测点加权";
pub const COPY_TAB_PHASE: &str = "听音位相位";
pub const COPY_TARGET_LABEL: &str = "目标响应曲线";
pub const COPY_SMOOTHING_LABEL: &str = "平滑倍频程";
pub const COPY_BYPASS_ON: &str = "校准已旁路";
pub const COPY_BYPASS_OFF: &str = "校准生效中";
pub const COPY_DELAY_MS: &str = "延迟（毫秒）";
pub const COPY_PHASE_DEG: &str = "相位（度）";
pub const COPY_WEIGHT_LABEL: &str = "权重";
pub const COPY_POLARITY_LABEL: &str = "极性";
pub const COPY_POLARITY_NORMAL: &str = "正相";
pub const COPY_POLARITY_INVERTED: &str = "反相";
pub const COPY_EMPTY_POINTS: &str = "暂无测点数据";
pub const COPY_EMPTY_CURVE: &str = "暂无响应曲线数据";
pub const COPY_CURVE_SECTION: &str = "目标曲线与修正响应";
pub const COPY_TABLE_SECTION_POINTS: &str = "多测点位置加权列表";
pub const COPY_TABLE_SECTION_PHASE: &str = "扬声器延迟与相位偏差表";
pub const COPY_ROW_NAME: &str = "通道与测点";
pub const COPY_SUMMARY_READY: &str = "声学校准参数已就绪";
pub const COPY_SUMMARY_BYPASS: &str = "当前直通监听，未施加校准修正";
pub const COPY_LEGEND_CORRECTION: &str = "修正响应";
pub const COPY_LEGEND_TARGET: &str = "目标参考";
pub const COPY_FREQ_LOW: &str = "20赫兹";
pub const COPY_FREQ_MID_LOW: &str = "200赫兹";
pub const COPY_FREQ_MID_HIGH: &str = "2千赫";
pub const COPY_FREQ_HIGH: &str = "20千赫";
pub const COPY_GAIN_TOP: &str = "+9分贝";
pub const COPY_GAIN_ZERO: &str = "0分贝";
pub const COPY_GAIN_BOTTOM: &str = "-18分贝";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", COPY_TITLE),
    ("tab_points", COPY_TAB_POINTS),
    ("tab_phase", COPY_TAB_PHASE),
    ("target_label", COPY_TARGET_LABEL),
    ("smoothing_label", COPY_SMOOTHING_LABEL),
    ("bypass_on", COPY_BYPASS_ON),
    ("bypass_off", COPY_BYPASS_OFF),
    ("delay_ms", COPY_DELAY_MS),
    ("phase_deg", COPY_PHASE_DEG),
    ("weight_label", COPY_WEIGHT_LABEL),
    ("polarity_label", COPY_POLARITY_LABEL),
    ("polarity_normal", COPY_POLARITY_NORMAL),
    ("polarity_inverted", COPY_POLARITY_INVERTED),
    ("empty_points", COPY_EMPTY_POINTS),
    ("empty_curve", COPY_EMPTY_CURVE),
    ("curve_section", COPY_CURVE_SECTION),
    ("table_section_points", COPY_TABLE_SECTION_POINTS),
    ("table_section_phase", COPY_TABLE_SECTION_PHASE),
    ("row_name", COPY_ROW_NAME),
    ("summary_ready", COPY_SUMMARY_READY),
    ("summary_bypass", COPY_SUMMARY_BYPASS),
    ("legend_correction", COPY_LEGEND_CORRECTION),
    ("legend_target", COPY_LEGEND_TARGET),
];

#[must_use]
pub fn format_delay_readout(delay_ms: f64) -> String {
    let safe = if delay_ms.is_finite() {
        delay_ms.clamp(0.0, 999.9)
    } else {
        0.0
    };
    format!("{safe:.2} 毫秒")
}

#[must_use]
pub fn format_phase_readout(phase_deg: f64) -> String {
    let safe = if phase_deg.is_finite() {
        phase_deg.clamp(-360.0, 360.0)
    } else {
        0.0
    };
    format!("{safe:+.1}°")
}

#[must_use]
pub fn format_weight_readout(weight: f64) -> String {
    let safe = if weight.is_finite() {
        (weight.clamp(0.0, 1.0) * 100.0).round()
    } else {
        0.0
    };
    format!("{safe:.0}%")
}

#[must_use]
pub fn format_target_badge(target_name: &str) -> String {
    format!("{COPY_TARGET_LABEL}：{target_name}")
}

#[must_use]
pub fn format_smoothing_badge(smoothing_label: &str) -> String {
    format!("{COPY_SMOOTHING_LABEL}：{smoothing_label}")
}

#[must_use]
pub fn format_footer_metrics(row_count: usize, max_delay_ms: f64, bypass: bool) -> String {
    let status = if bypass {
        COPY_BYPASS_ON
    } else {
        COPY_BYPASS_OFF
    };
    let safe_delay = if max_delay_ms.is_finite() {
        max_delay_ms.clamp(0.0, 999.9)
    } else {
        0.0
    };
    format!("{status} · 共 {row_count} 项 · 最大延迟 {safe_delay:.2} 毫秒")
}

#[must_use]
pub fn format_selected_summary(
    label: &str,
    delay_ms: f64,
    phase_deg: f64,
    inverted: bool,
) -> String {
    let polarity = if inverted {
        COPY_POLARITY_INVERTED
    } else {
        COPY_POLARITY_NORMAL
    };
    format!(
        "当前选中：{label} · 延迟 {} · 相位 {} · {polarity}",
        format_delay_readout(delay_ms),
        format_phase_readout(phase_deg),
    )
}
