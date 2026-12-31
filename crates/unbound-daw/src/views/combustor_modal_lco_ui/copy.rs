pub const COPY_PANEL_TITLE: &str = "燃烧室热声模态与瑞利判据监测仪";
pub const COPY_TAB_MODAL_SPECTRUM: &str = "压力脉动模态谱";
pub const COPY_TAB_RAYLEIGH_POLAR: &str = "瑞利相位稳定圆盘";
pub const COPY_METRIC_BROADBAND_RMS: &str = "宽频脉动压力";
pub const COPY_METRIC_RAYLEIGH_INDEX: &str = "归一化瑞利指数";
pub const COPY_METRIC_PHASE_LAG: &str = "压力释热相位差";
pub const COPY_METRIC_GROWTH_RATE: &str = "振荡增长速率";
pub const COPY_BADGE_STABLE: &str = "燃烧热声阻尼稳定";
pub const COPY_BADGE_PRECURSOR: &str = "检出极限环前兆";
pub const COPY_BADGE_TRIP_LOCK: &str = "极限环振荡越限";
pub const COPY_ZONE_DRIVING: &str = "正瑞利驱动区";
pub const COPY_ZONE_DAMPING: &str = "负瑞利阻尼区";
pub const COPY_EMPTY_TELEMETRY: &str = "当前暂无燃烧室压力与释热同步采集数据";

pub const COPY_BAND_RUMBLE: &str = "低频轰鸣";
pub const COPY_BAND_HUMMING: &str = "中频嗡鸣";
pub const COPY_BAND_SCREECH: &str = "高频尖啸";
pub const COPY_MODES_SECTION: &str = "追踪声学模态与前兆状态";
pub const COPY_UNIT_HZ: &str = "赫兹";
pub const COPY_UNIT_KPA: &str = "千帕";
pub const COPY_UNIT_DEG: &str = "度";
pub const COPY_UNIT_PER_SEC: &str = "每秒";
pub const COPY_MODE_WARN: &str = "越限预警";
pub const COPY_MODE_OK: &str = "稳定受控";
pub const COPY_FOOTER_HINT: &str = "热声监测双通道同步采集中，所有配色均由主题令牌驱动";
pub const COPY_BUDGET_OK: &str = "图元预算合规";
pub const COPY_EMPTY_UNIT: &str = "未命名燃烧室监测机组";
pub const COPY_ANGLE_ZERO: &str = "零度";
pub const COPY_ANGLE_POS_90: &str = "正九十度";
pub const COPY_ANGLE_NEG_90: &str = "负九十度";
pub const COPY_ANGLE_180: &str = "一百八十度";

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM_ANALOG: &str = "暖模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("tab_modal_spectrum", COPY_TAB_MODAL_SPECTRUM),
    ("tab_rayleigh_polar", COPY_TAB_RAYLEIGH_POLAR),
    ("metric_broadband_rms", COPY_METRIC_BROADBAND_RMS),
    ("metric_rayleigh_index", COPY_METRIC_RAYLEIGH_INDEX),
    ("metric_phase_lag", COPY_METRIC_PHASE_LAG),
    ("metric_growth_rate", COPY_METRIC_GROWTH_RATE),
    ("badge_stable", COPY_BADGE_STABLE),
    ("badge_precursor", COPY_BADGE_PRECURSOR),
    ("badge_trip_lock", COPY_BADGE_TRIP_LOCK),
    ("zone_driving", COPY_ZONE_DRIVING),
    ("zone_damping", COPY_ZONE_DAMPING),
    ("empty_telemetry", COPY_EMPTY_TELEMETRY),
];

#[must_use]
pub fn format_kpa(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    };
    format!("{clamped:.2} {COPY_UNIT_KPA}")
}

#[must_use]
pub fn format_signed_index(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    format!("{clamped:+.2}")
}

#[must_use]
pub fn format_deg(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(-180.0, 180.0)
    } else {
        0.0
    };
    format!("{clamped:+.1} {COPY_UNIT_DEG}")
}

#[must_use]
pub fn format_growth_rate(value: f32) -> String {
    let clamped = if value.is_finite() { value } else { 0.0 };
    format!("{clamped:+.2} {COPY_UNIT_PER_SEC}")
}

#[must_use]
pub fn format_hz(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    };
    format!("{clamped:.0} {COPY_UNIT_HZ}")
}
