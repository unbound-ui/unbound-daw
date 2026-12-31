pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", "桥梁斜拉索声发射裂缝模态视图"),
    ("subtitle", "基于上升角与平均频率分布判别拉伸及剪切裂缝"),
    ("b_value_card", "古登堡斜率趋势"),
    ("ra_af_card", "拉伸与剪切判别图"),
    ("tdoa_card", "斜拉索断丝位置分布"),
    ("mode_tensile", "拉伸裂缝"),
    ("mode_mixed", "混合模态"),
    ("mode_shear", "剪切裂缝"),
    ("wire_break", "钢索断丝事件"),
    ("empty_hint", "暂无声发射撞击记录"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_RISK_HIGH: &str = "高风险";
pub const COPY_RISK_WATCH: &str = "关注";
pub const COPY_RISK_STABLE: &str = "稳定";

pub const COPY_KPI_B_VALUE: &str = "古登堡斜率";
pub const COPY_KPI_TENSILE: &str = "拉伸裂缝占比";
pub const COPY_KPI_SHEAR: &str = "剪切裂缝占比";
pub const COPY_KPI_WIRE_BREAK: &str = "钢索断丝事件";

pub const COPY_UNIT_COUNT: &str = "次";
pub const COPY_UNIT_PERCENT: &str = "%";

pub const COPY_AXIS_RA: &str = "上升角（毫秒/伏）";
pub const COPY_AXIS_AF: &str = "平均频率（千赫）";
pub const COPY_AXIS_B_TIME: &str = "监测批次";
pub const COPY_AXIS_B_VAL: &str = "斜率数值";
pub const COPY_BOUNDARY_LABEL: &str = "判别分界线";

pub const COPY_BAND_HIGH: &str = "高风险阈值 1.2";
pub const COPY_BAND_WATCH: &str = "关注阈值 1.8";
pub const COPY_CABLE_LEFT_ANCHOR: &str = "塔端锚固";
pub const COPY_CABLE_RIGHT_ANCHOR: &str = "梁端锚固";

pub const COPY_FOOTER_MEMBER: &str = "监测构件";
pub const COPY_FOOTER_POINTS: &str = "有效撞击";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";

pub const RA_TICKS_ZH: [&str; 5] = ["0", "2", "4", "6", "8"];
pub const AF_TICKS_ZH: [&str; 5] = ["0", "200", "400", "600", "800"];
pub const B_TICKS_ZH: [&str; 4] = ["0.6", "1.2", "1.8", "2.4"];
pub const SPAN_TICKS_ZH: [&str; 5] = ["0 米", "25 米", "50 米", "75 米", "100 米"];

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
