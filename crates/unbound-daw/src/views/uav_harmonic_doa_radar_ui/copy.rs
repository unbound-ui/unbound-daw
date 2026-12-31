pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "低空多旋翼谐波与方位角雷达"),
    ("tab_doa_radar", "极坐标方位角雷达"),
    ("tab_bpf_comb", "旋翼谐波梳状谱"),
    ("metric_bpf", "检出基频"),
    ("metric_comb_snr", "梳状信噪比"),
    ("metric_azimuth", "目标方位角"),
    ("metric_range", "估算距离"),
    ("metric_harmonics", "匹配谐波阶数"),
    ("badge_alert", "检出低空多旋翼入侵"),
    ("badge_clear", "空域声学环境平稳"),
    ("label_north", "正北方向"),
    ("empty_radar", "当前暂无低空无人机声学阵列数据"),
];

pub const COPY_EAST: &str = "正东";
pub const COPY_SOUTH: &str = "正南";
pub const COPY_WEST: &str = "正西";
pub const COPY_NORTH_SHORT: &str = "正北";
pub const COPY_SECTOR_TITLE: &str = "极坐标来波方位分布";
pub const COPY_SPECTRUM_TITLE: &str = "桨叶通过频率谐波梳状能量谱";
pub const COPY_LEGEND_CRITICAL: &str = "紧急告警目标";
pub const COPY_LEGEND_TRACKED: &str = "常规跟踪目标";
pub const COPY_LEGEND_HARMONIC: &str = "谐波峰值门限";
pub const COPY_UNIT_HZ: &str = "赫兹";
pub const COPY_UNIT_DB: &str = "分贝";
pub const COPY_UNIT_DEG: &str = "度";
pub const COPY_UNIT_METER: &str = "米";
pub const COPY_UNIT_ORDER: &str = "阶";
pub const COPY_THEME_DARK: &str = "暗夜主题";
pub const COPY_THEME_LIGHT: &str = "日光主题";
pub const COPY_THEME_WARM: &str = "暖色模拟";
pub const COPY_THEME_HC: &str = "高对比度";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";
pub const COPY_FOOTER_BUDGET_OVER: &str = "图元预算超限";
pub const COPY_FOOTER_TARGETS: &str = "渲染目标数";
pub const COPY_FOOTER_BINS: &str = "渲染频点数";
pub const COPY_FOOTER_COMMANDS: &str = "绘制指令数";

pub fn copy_value(key: &str) -> &'static str {
    for (entry_key, entry_val) in UI_COPY_CATALOG {
        if *entry_key == key {
            return entry_val;
        }
    }
    ""
}
