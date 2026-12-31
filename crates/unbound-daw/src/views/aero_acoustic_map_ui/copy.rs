pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "风洞气动声源波束成像仪"),
    ("tab_source_map", "声源云图"),
    ("tab_hotspots", "气动热点标尺"),
    ("metric_mach", "来流马赫数"),
    ("metric_oaspl", "总声压级"),
    ("metric_peak_source", "主声源坐标"),
    ("metric_diag_removal", "对角卸载降噪"),
    ("status_enabled", "已启用"),
    ("status_bypassed", "已旁路"),
    ("badge_tonal_alert", "纯音啸叫告警"),
    ("label_dynamic_range", "云图动态范围"),
    ("empty_map", "当前暂无风洞相控阵声源云图数据"),
];

pub const COPY_CAMPAIGN_PREFIX: &str = "试验方案";
pub const COPY_STATUS_TONAL_CALM: &str = "频谱平稳";
pub const COPY_UNIT_DB: &str = "分贝";
pub const COPY_UNIT_MACH: &str = "马赫";
pub const COPY_NO_HOTSPOT: &str = "未检出热点";
pub const COPY_EMPTY_HOTSPOTS: &str = "当前未检出显著气动声源热点";
pub const COPY_AXIS_STREAMWISE: &str = "流向坐标（归一化）";
pub const COPY_AXIS_SPANWISE: &str = "展向坐标（归一化）";
pub const COPY_FLOW_DIRECTION: &str = "来流方向";
pub const COPY_SCALE_PEAK: &str = "峰值";
pub const COPY_SCALE_MID: &str = "中值";
pub const COPY_SCALE_FLOOR: &str = "底限";
pub const COPY_HOTSPOT_COUNT_PREFIX: &str = "检出热点";
pub const COPY_HOTSPOT_POS_PREFIX: &str = "坐标";
pub const COPY_FOOTER_GRID: &str = "成像栅格";
pub const COPY_FOOTER_CELLS: &str = "渲染单元";
pub const COPY_FOOTER_BUDGET: &str = "图元预算";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub fn copy_value(key: &str) -> &'static str {
    for &(k, v) in UI_COPY_CATALOG {
        if k == key {
            return v;
        }
    }
    ""
}
