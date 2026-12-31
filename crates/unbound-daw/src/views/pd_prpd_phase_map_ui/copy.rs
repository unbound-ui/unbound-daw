use crate::views::studio_theme::DawThemeId;

use super::state::PdPrpdOverlayMode;

pub const COPY_VIEW_TITLE: &str = "局放相位分辨图谱监测工作台";
pub const COPY_VIEW_SUBTITLE: &str = "高压电力设备绝缘局部放电在线监测与声电联合三维定位";
pub const COPY_MODE_DENSITY: &str = "密度分布";
pub const COPY_MODE_ENVELOPE: &str = "包络轮廓";
pub const COPY_MODE_DUAL_HALF: &str = "双半周对比";
pub const COPY_ACTION_RECALIBRATE: &str = "重新标定";
pub const COPY_ACTION_CLEAR_PHASE: &str = "清除选区";
pub const COPY_KPI_PEAK_CHARGE: &str = "峰值视在电荷";
pub const COPY_KPI_PULSE_RATE: &str = "平均放电频次";
pub const COPY_KPI_HALF_PEAKS: &str = "正负半周峰值";
pub const COPY_KPI_NOISE_FLOOR: &str = "背景噪声基底";
pub const COPY_KPI_DEFECT: &str = "缺陷识别结论";
pub const COPY_PANEL_PRPD: &str = "工频相位分辨局放图谱";
pub const COPY_PANEL_RADAR: &str = "声电联合三维定位雷达";
pub const COPY_PANEL_LOCALIZATION: &str = "定位解算与高度分布";
pub const COPY_AXIS_PHASE: &str = "工频相位角";
pub const COPY_AXIS_CHARGE: &str = "视在放电量";
pub const COPY_AXIS_DEPTH: &str = "空间高度剖面";
pub const COPY_LEGEND_LOW: &str = "低密度";
pub const COPY_LEGEND_MID: &str = "中密度";
pub const COPY_LEGEND_HIGH: &str = "高密度";
pub const COPY_LEGEND_PEAK: &str = "强放电";
pub const COPY_LEGEND_POS_HALF: &str = "正半周";
pub const COPY_LEGEND_NEG_HALF: &str = "负半周";
pub const COPY_LEGEND_SINE_REF: &str = "工频参考";
pub const COPY_LEGEND_ENVELOPE: &str = "峰值包络";
pub const COPY_PHASE_HINT: &str = "点击图谱选定相位扇区";
pub const COPY_PHASE_SELECTED_PREFIX: &str = "已选相位";
pub const COPY_SENSOR_PREFIX: &str = "传";
pub const COPY_SOURCE_LABEL: &str = "放电点";
pub const COPY_ROW_COORDS: &str = "三维坐标";
pub const COPY_ROW_RMSE: &str = "拟合残差";
pub const COPY_ROW_FREQ: &str = "工频基准";
pub const COPY_ROW_CONFIDENCE: &str = "识别置信度";
pub const COPY_FOOTER_HINT: &str =
    "点击图谱选定相位扇区，切换顶部模式查看包络或正负半周对比，点击右上按钮发起重新标定";
pub const COPY_ACC_ROOT: &str = "局放相位分辨图谱主视图";
pub const COPY_ACC_CANVAS: &str = "局放相位图谱与声电定位画布";
pub const COPY_DEFAULT_EQUIPMENT: &str = "主变压器一号";
pub const COPY_DEFAULT_SUBSTATION: &str = "中心变电站";
pub const COPY_DEFAULT_DEFECT: &str = "内部气隙放电";
pub const COPY_UNIT_CHARGE: &str = "皮库";
pub const COPY_UNIT_RATE: &str = "次/秒";
pub const COPY_UNIT_METER: &str = "米";
pub const COPY_UNIT_HZ: &str = "赫兹";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖金模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";
pub const COPY_RADAR_PLANE_LABEL: &str = "水平投影平面";
pub const COPY_RADAR_RING_LABEL: &str = "定位范围环";
pub const COPY_BUDGET_VERIFIED: &str = "渲染预算正常";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("view_title", COPY_VIEW_TITLE),
    ("view_subtitle", COPY_VIEW_SUBTITLE),
    ("mode_density", COPY_MODE_DENSITY),
    ("mode_envelope", COPY_MODE_ENVELOPE),
    ("mode_dual_half", COPY_MODE_DUAL_HALF),
    ("action_recalibrate", COPY_ACTION_RECALIBRATE),
    ("action_clear_phase", COPY_ACTION_CLEAR_PHASE),
    ("kpi_peak_charge", COPY_KPI_PEAK_CHARGE),
    ("kpi_pulse_rate", COPY_KPI_PULSE_RATE),
    ("kpi_half_peaks", COPY_KPI_HALF_PEAKS),
    ("kpi_noise_floor", COPY_KPI_NOISE_FLOOR),
    ("kpi_defect", COPY_KPI_DEFECT),
    ("panel_prpd", COPY_PANEL_PRPD),
    ("panel_radar", COPY_PANEL_RADAR),
    ("panel_localization", COPY_PANEL_LOCALIZATION),
    ("axis_phase", COPY_AXIS_PHASE),
    ("axis_charge", COPY_AXIS_CHARGE),
    ("axis_depth", COPY_AXIS_DEPTH),
    ("legend_low", COPY_LEGEND_LOW),
    ("legend_mid", COPY_LEGEND_MID),
    ("legend_high", COPY_LEGEND_HIGH),
    ("legend_peak", COPY_LEGEND_PEAK),
    ("legend_pos_half", COPY_LEGEND_POS_HALF),
    ("legend_neg_half", COPY_LEGEND_NEG_HALF),
    ("legend_sine_ref", COPY_LEGEND_SINE_REF),
    ("legend_envelope", COPY_LEGEND_ENVELOPE),
    ("phase_hint", COPY_PHASE_HINT),
    ("phase_selected_prefix", COPY_PHASE_SELECTED_PREFIX),
    ("sensor_prefix", COPY_SENSOR_PREFIX),
    ("source_label", COPY_SOURCE_LABEL),
    ("row_coords", COPY_ROW_COORDS),
    ("row_rmse", COPY_ROW_RMSE),
    ("row_freq", COPY_ROW_FREQ),
    ("row_confidence", COPY_ROW_CONFIDENCE),
    ("footer_hint", COPY_FOOTER_HINT),
    ("acc_root", COPY_ACC_ROOT),
    ("acc_canvas", COPY_ACC_CANVAS),
    ("default_equipment", COPY_DEFAULT_EQUIPMENT),
    ("default_substation", COPY_DEFAULT_SUBSTATION),
    ("default_defect", COPY_DEFAULT_DEFECT),
    ("unit_charge", COPY_UNIT_CHARGE),
    ("unit_rate", COPY_UNIT_RATE),
    ("unit_meter", COPY_UNIT_METER),
    ("unit_hz", COPY_UNIT_HZ),
    ("theme_dark", COPY_THEME_DARK),
    ("theme_light", COPY_THEME_LIGHT),
    ("theme_warm", COPY_THEME_WARM),
    ("theme_high_contrast", COPY_THEME_HIGH_CONTRAST),
    ("radar_plane_label", COPY_RADAR_PLANE_LABEL),
    ("radar_ring_label", COPY_RADAR_RING_LABEL),
    ("budget_verified", COPY_BUDGET_VERIFIED),
];

#[must_use]
pub const fn overlay_mode_label_zh(mode: PdPrpdOverlayMode) -> &'static str {
    match mode {
        PdPrpdOverlayMode::PrpdDensity => COPY_MODE_DENSITY,
        PdPrpdOverlayMode::PhaseEnvelope => COPY_MODE_ENVELOPE,
        PdPrpdOverlayMode::DualHalfCycleCompare => COPY_MODE_DUAL_HALF,
    }
}

#[must_use]
pub const fn theme_label_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

#[must_use]
pub fn format_charge_zh(value: f32) -> String {
    let safe = if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    };
    format!("{safe:.1} {COPY_UNIT_CHARGE}")
}

#[must_use]
pub fn format_rate_zh(value: f32) -> String {
    let safe = if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    };
    format!("{safe:.1} {COPY_UNIT_RATE}")
}

#[must_use]
pub fn format_phase_range_zh(bin: u8) -> String {
    let clamped = (bin as usize).min(super::state::UI_PRPD_PHASE_BINS.saturating_sub(1));
    let start_deg = clamped * 5;
    let end_deg = start_deg + 5;
    format!("{COPY_PHASE_SELECTED_PREFIX} {start_deg}°-{end_deg}°")
}

#[must_use]
pub fn format_coords_zh(pos: [f32; 3]) -> String {
    let x = if pos[0].is_finite() { pos[0] } else { 0.0 };
    let y = if pos[1].is_finite() { pos[1] } else { 0.0 };
    let z = if pos[2].is_finite() { pos[2] } else { 0.0 };
    format!("({x:.2}, {y:.2}, {z:.2}) {COPY_UNIT_METER}")
}

#[must_use]
pub fn format_rmse_zh(rmse: f32) -> String {
    let safe = if rmse.is_finite() { rmse.max(0.0) } else { 0.0 };
    format!("{safe:.3} {COPY_UNIT_METER}")
}

#[must_use]
pub fn format_confidence_zh(pct: f32) -> String {
    let safe = if pct.is_finite() {
        pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{safe:.1}%")
}
