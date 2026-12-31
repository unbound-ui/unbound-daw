pub const COPY_PANEL_TITLE: &str = "回转窑耐火砖剥落与燃烧监测台";
pub const COPY_TAB_SHELL_MAP: &str = "窑体周向剥落热区图";
pub const COPY_TAB_BURNER_SPECTRUM: &str = "燃烧脉动声谱分析";
pub const COPY_METRIC_SPALL_RATE: &str = "每转剥落冲击率";
pub const COPY_METRIC_BRICK_RATIO: &str = "剩余砖厚占比";
pub const COPY_METRIC_SHELL_TEMP: &str = "壳体峰值温度";
pub const COPY_METRIC_BURNER_RMS: &str = "燃烧脉动均方根";
pub const COPY_STAGE_INTACT: &str = "衬里完好";
pub const COPY_STAGE_WATCH: &str = "窑皮变薄关注";
pub const COPY_STAGE_WARNING: &str = "耐火砖剥落预警";
pub const COPY_STAGE_EMERGENCY: &str = "红窑急停告警";
pub const COPY_BADGE_SURGE: &str = "检出燃烧喘振";
pub const COPY_BADGE_STEADY: &str = "火焰状态平稳";
pub const COPY_EMPTY_TELEMETRY: &str = "当前暂无回转窑声学采集数据";

pub const COPY_SUBTITLE: &str = "耐火衬里声发射剥落定位与燃烧脉动联合监测";
pub const COPY_DEFAULT_KILN_NAME: &str = "未命名水泥回转窑机组";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM_ANALOG: &str = "暖模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";
pub const COPY_ZONE_COUNT_PREFIX: &str = "监测热区";
pub const COPY_ZONE_COUNT_UNIT: &str = "处";
pub const COPY_AXIS_TOP: &str = "窑顶";
pub const COPY_AXIS_BOTTOM: &str = "窑底";
pub const COPY_AXIS_LEFT: &str = "上行侧";
pub const COPY_AXIS_RIGHT: &str = "下行侧";
pub const COPY_UNWRAPPED_STRIP_TITLE: &str = "周向展开热区分布";
pub const COPY_BAND_LOW_SURGE: &str = "低频喘振段";
pub const COPY_BAND_MAIN_FLAME: &str = "主燃脉动段";
pub const COPY_BAND_HIGH_NOISE: &str = "高频火焰噪声段";
pub const COPY_SURGE_THRESHOLD_LABEL: &str = "喘振警戒阈值";
pub const COPY_STABILITY_BAR_LABEL: &str = "燃烧稳定度综合指示";
pub const COPY_CORE_BRICK_LABEL: &str = "剩余衬里";
pub const COPY_FOOTER_HINT: &str =
    "回转窑耐火砖剥落声发射与燃烧脉动双通道实时监测，配色由主题令牌统一驱动";
pub const COPY_BUDGET_OK: &str = "图元预算合规";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("tab_shell_map", COPY_TAB_SHELL_MAP),
    ("tab_burner_spectrum", COPY_TAB_BURNER_SPECTRUM),
    ("metric_spall_rate", COPY_METRIC_SPALL_RATE),
    ("metric_brick_ratio", COPY_METRIC_BRICK_RATIO),
    ("metric_shell_temp", COPY_METRIC_SHELL_TEMP),
    ("metric_burner_rms", COPY_METRIC_BURNER_RMS),
    ("stage_intact", COPY_STAGE_INTACT),
    ("stage_watch", COPY_STAGE_WATCH),
    ("stage_warning", COPY_STAGE_WARNING),
    ("stage_emergency", COPY_STAGE_EMERGENCY),
    ("badge_surge", COPY_BADGE_SURGE),
    ("badge_steady", COPY_BADGE_STEADY),
    ("empty_telemetry", COPY_EMPTY_TELEMETRY),
];

#[must_use]
pub fn format_spall_rate(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 999.99)
    } else {
        0.0
    };
    format!("{clamped:.2} 次/转")
}

#[must_use]
pub fn format_brick_ratio(ratio: f32) -> String {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{:.1}%", clamped * 100.0)
}

#[must_use]
pub fn format_shell_temp_c(temp_c: f32) -> String {
    let clamped = if temp_c.is_finite() {
        temp_c.clamp(0.0, 1200.0)
    } else {
        0.0
    };
    format!("{clamped:.1} 摄氏度")
}

#[must_use]
pub fn format_burner_rms_db(rms_db: f32) -> String {
    let clamped = if rms_db.is_finite() {
        rms_db.clamp(-120.0, 160.0)
    } else {
        0.0
    };
    format!("{clamped:.1} 分贝")
}

#[must_use]
pub fn format_zone_count(count: usize) -> String {
    format!("{COPY_ZONE_COUNT_PREFIX} {count} {COPY_ZONE_COUNT_UNIT}")
}
