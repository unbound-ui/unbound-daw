pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "电驱阶次跟踪与瀑布图监测仪"),
    ("tab_campbell", "转速频率瀑布图"),
    ("tab_orders", "斜线阶次轨迹"),
    ("metric_rpm", "当前实时转速"),
    ("metric_dominant_order", "主啸叫阶次"),
    ("metric_peak_level", "峰值声压级"),
    ("badge_whine_alert", "高频啸叫告警"),
    ("badge_nominal", "工况运行平稳"),
    ("label_resonance", "结构共振交叉点"),
    ("empty_waterfall", "当前暂无阶次跟踪瀑布图数据"),
];

pub const COPY_UNIT_RPM: &str = "转/分";
pub const COPY_UNIT_DBFS: &str = "分贝";
pub const COPY_UNIT_HZ: &str = "赫兹";
pub const COPY_UNIT_ORDER: &str = "阶";
pub const COPY_UNIT_COUNT: &str = "项";
pub const COPY_AXIS_FREQ: &str = "频率轴（赫兹）";
pub const COPY_AXIS_RPM: &str = "转速轴（转/分）";
pub const COPY_RANGE_LOW: &str = "底噪";
pub const COPY_RANGE_MID: &str = "中值";
pub const COPY_RANGE_HIGH: &str = "强谱";
pub const COPY_DYNAMIC_LABEL: &str = "声压热力标尺";
pub const COPY_GRID_LABEL: &str = "瀑布栅格";
pub const COPY_NO_ORDERS: &str = "暂无追踪阶次轨迹";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";
pub const COPY_PROGRAM_PREFIX: &str = "台架方案";

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
