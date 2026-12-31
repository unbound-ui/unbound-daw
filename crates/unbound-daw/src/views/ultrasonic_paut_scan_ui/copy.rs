pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "相控阵超声扇扫与波形检视仪"),
    ("tab_sscan", "扇形截面成像"),
    ("tab_ascan", "实时回波波形"),
    ("metric_gate_a", "缺陷闸门峰值"),
    ("metric_gate_b", "底面回波峰值"),
    ("metric_tof", "渡越时间"),
    ("metric_angle", "当前折射角"),
    ("metric_thickness", "工件壁厚"),
    ("status_coupled", "耦合正常"),
    ("status_decoupled", "耦合丢失告警"),
    ("label_dac_curve", "距离波幅参考线"),
    ("empty_scan", "当前暂无相控阵超声回波数据"),
];

pub const COPY_PLAN_PREFIX: &str = "检测方案";
pub const COPY_MATERIAL_PREFIX: &str = "工件材料";
pub const COPY_PARAM_BAR_PREFIX: &str = "探头与工件参数";
pub const COPY_UNIT_PERCENT: &str = "百分比";
pub const COPY_UNIT_US: &str = "微秒";
pub const COPY_UNIT_DEG: &str = "度";
pub const COPY_UNIT_MM: &str = "毫米";
pub const COPY_SCALE_HIGH: &str = "强波";
pub const COPY_SCALE_LOW: &str = "底噪";
pub const COPY_AXIS_DEPTH: &str = "深度方向（毫米）";
pub const COPY_AXIS_ANGLE: &str = "扇扫折射角（度）";
pub const COPY_AXIS_AMP: &str = "回波波幅（百分比）";
pub const COPY_AXIS_TIME: &str = "声程时基（微秒）";
pub const COPY_GATE_A_SHORT: &str = "缺陷闸门";
pub const COPY_GATE_B_SHORT: &str = "底波闸门";
pub const COPY_GATE_TRIGGERED: &str = "已触发";
pub const COPY_GATE_IDLE: &str = "监测中";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";
pub const COPY_FOOTER_GRID: &str = "扇扫栅格";
pub const COPY_FOOTER_SAMPLES: &str = "波形采样点";

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
