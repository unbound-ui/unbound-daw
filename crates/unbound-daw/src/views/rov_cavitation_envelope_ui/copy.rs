pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", "推进器空化与辐射噪声监测"),
    ("subtitle", "ISO 17208 声源级与空化包络解调"),
    ("panel_sigma", "空化数与起始余量"),
    ("panel_envelope", "DEMON 包络解调谱"),
    ("panel_iso17208", "1/3 倍频程辐射噪声级"),
    ("stage_silent", "无空化"),
    ("stage_incipient", "空化起始"),
    ("stage_developed", "发展空化"),
    ("stage_super", "超空化告警"),
    ("metric_bpf", "叶频（BPF）"),
    ("metric_sr", "轴频（SR）"),
    ("metric_depth", "工作水深"),
    ("metric_sl", "宽带声源级"),
    ("metric_lloyd", "海面镜像修正"),
    ("empty_state", "等待水听器实时遥测数据"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_UNIT_HZ: &str = "赫兹";
pub const COPY_UNIT_METER: &str = "米";
pub const COPY_UNIT_DB: &str = "分贝";

pub const COPY_LLOYD_OFF: &str = "已关闭";
pub const COPY_THRESHOLD_LEGEND: &str = "起始阈值线";
pub const COPY_LLOYD_LEGEND: &str = "镜像修正包络";

pub const COPY_HARMONIC_SR: &str = "一倍轴频";
pub const COPY_HARMONIC_BPF1: &str = "一倍叶频";
pub const COPY_HARMONIC_BPF2: &str = "二倍叶频";

pub const COPY_FOOTER_VESSEL: &str = "载体编号";
pub const COPY_FOOTER_RANGE: &str = "水听器斜距";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";
pub const COPY_FOOTER_BUDGET_OVER: &str = "图元超出预算";

pub const COPY_ERR_INVALID_THEME: &str = "主题索引超出四主题有效范围";
pub const COPY_ERR_BUDGET_EXCEEDED: &str = "图元指令数量超出渲染预算上限";

pub const DEMON_FREQ_TICKS_ZH: [&str; 4] = ["5 赫兹", "40 赫兹", "100 赫兹", "180 赫兹"];
pub const ISO_FREQ_TICKS_ZH: [&str; 4] = ["10 赫兹", "63 赫兹", "400 赫兹", "2 千赫"];

pub const THRUSTER_MOUNT_LABELS_ZH: [&str; 8] = [
    "右前主推",
    "左前主推",
    "右后主推",
    "左后主推",
    "垂向首推",
    "垂向尾推",
    "侧向首推",
    "侧向尾推",
];

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
