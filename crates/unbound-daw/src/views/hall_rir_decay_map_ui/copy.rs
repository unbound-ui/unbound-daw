pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", "建筑声学脉冲响应与多测点声场分析台"),
    ("tab_decay", "倍频程衰减曲线"),
    ("tab_floorplan", "厅堂测点热力图"),
    ("tab_modes", "房间低频模态分布"),
    ("metric_rt60", "混响时间"),
    ("metric_edt", "早期衰减时间"),
    ("metric_c80", "音乐清晰度"),
    ("metric_d50", "语音明晰度"),
    ("metric_sti", "语音传输指数"),
    ("schroeder_cutoff", "施罗德截止频率"),
    ("bonello_pass", "模态分布单调正常"),
    ("bonello_warn", "检测到低频模态聚簇"),
    ("empty_points", "当前尚未导入厅堂脉冲响应测点"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_UNIT_SEC: &str = "秒";
pub const COPY_UNIT_DB: &str = "分贝";
pub const COPY_UNIT_PERCENT: &str = "百分比";
pub const COPY_UNIT_HZ: &str = "赫兹";

pub const COPY_STAGE: &str = "舞台声源区";
pub const COPY_PARTERRE: &str = "池座测区";
pub const COPY_BALCONY: &str = "楼座测区";
pub const COPY_SOURCE: &str = "全向声源";
pub const COPY_LEGEND_SHORT: &str = "偏短";
pub const COPY_LEGEND_MID: &str = "均衡";
pub const COPY_LEGEND_LONG: &str = "偏长";
pub const COPY_LEGEND_INR_BAD: &str = "底噪不足";

pub const COPY_DECAY_AXIS_DB: &str = "归一化衰减能级（分贝）";
pub const COPY_DECAY_AXIS_TIME: &str = "脉冲响应时间窗";
pub const COPY_FIT_T20: &str = "二十衰减拟合区";
pub const COPY_FIT_T30: &str = "三十衰减拟合区";

pub const COPY_MODE_AXIS_FREQ: &str = "简正模态频率（赫兹）";
pub const COPY_MODE_AXIAL: &str = "轴向模态";
pub const COPY_MODE_OTHER: &str = "切斜模态";
pub const COPY_MODE_CLUSTER: &str = "聚簇告警";
pub const COPY_EMPTY_MODES: &str = "当前暂无房间低频模态数据";

pub const COPY_OCTAVE_LABEL: &str = "分析倍频程";
pub const COPY_FOOTER_POINTS: &str = "渲染测点";
pub const COPY_FOOTER_MODES: &str = "渲染模态";
pub const COPY_FOOTER_BAND: &str = "当前中心频段";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";

pub const OCTAVE_BAND_LABELS_ZH: [&str; 6] = [
    "125 赫兹",
    "250 赫兹",
    "500 赫兹",
    "1000 赫兹",
    "2000 赫兹",
    "4000 赫兹",
];

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
