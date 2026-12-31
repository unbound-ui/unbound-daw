pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title_spectrum", "风电叶片气动声学频谱监测"),
    ("title_ledger", "结冰声纹预警与运维台账"),
    ("section_iec61400", "表观声功率级监测"),
    ("section_tip_vortex", "叶尖涡噪与调制深度"),
    ("section_tonality", "窄带音调性审计"),
    ("section_power_curve", "参考风速声功率归一化曲线"),
    ("section_spectrum", "三分之一倍频程气动声谱"),
    ("section_bands", "特征频带能量与站点参数"),
    ("verdict_below", "音调低于可听阈值"),
    ("verdict_marginal", "音调处于临界区间"),
    ("verdict_penalty", "需计入音调惩罚"),
    ("badge_normal", "气动声学运行平稳"),
    ("badge_icing_hint", "检出结冰啸叫频带抬升"),
    ("badge_erosion_hint", "检出前缘侵蚀高频抬升"),
    ("empty_spectrum", "当前暂无风电叶片气动声学监测数据"),
    ("empty_curve", "当前暂无参考风速声功率归一化数据"),
    ("empty_heatmap", "当前暂无叶尖涡噪时频调制数据"),
    ("metric_lwa", "表观声功率级"),
    ("metric_tonal", "音调可听度"),
    ("metric_bpf_mod", "叶片通过调制深度"),
    ("metric_wind_bin", "参考风速分箱"),
    ("action_verify_sum", "校验档案完整性"),
    ("action_export_ledger", "导出运维台账"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_UNIT_DB: &str = "分贝";
pub const COPY_UNIT_MS: &str = "米每秒";
pub const COPY_UNIT_METER: &str = "米";
pub const COPY_UNIT_DENSITY: &str = "千克每立方米";

pub const COPY_BAND_TIP_VORTEX: &str = "叶尖涡噪频带";
pub const COPY_BAND_EROSION: &str = "前缘侵蚀频带";
pub const COPY_BAND_ICING: &str = "结冰啸叫频带";

pub const COPY_PARAM_HUB_HEIGHT: &str = "轮毂高度";
pub const COPY_PARAM_ROTOR_DIAMETER: &str = "叶轮直径";
pub const COPY_PARAM_SLANT_DIST: &str = "测点斜距";
pub const COPY_PARAM_GROUND_PLATE: &str = "地面板修正";
pub const COPY_PARAM_AIR_DENSITY: &str = "空气密度";

pub const COPY_AXIS_LWA: &str = "声功率级（分贝）";
pub const COPY_AXIS_WIND: &str = "参考风速（米每秒）";
pub const COPY_AXIS_BAND: &str = "三分之一倍频程中心频点";
pub const COPY_LEGEND_CURVE: &str = "实测归一化曲线";
pub const COPY_LEGEND_LIMIT: &str = "参考上限门限";
pub const COPY_LEGEND_MODULATION: &str = "调制包络";

pub const COPY_FOOTER_TURBINE: &str = "当前机组";
pub const COPY_FOOTER_BANDS: &str = "渲染频带";
pub const COPY_FOOTER_CELLS: &str = "时频格数";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";
pub const COPY_FOOTER_BUDGET_OVER: &str = "图元超出预算";

pub const BAND_TICKS_ZH: [&str; 6] = [
    "25 赫兹",
    "63 赫兹",
    "200 赫兹",
    "630 赫兹",
    "2000 赫兹",
    "6300 赫兹",
];

pub const WIND_TICKS_ZH: [&str; 5] = ["3 米", "5 米", "7 米", "10 米", "12 米"];

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
