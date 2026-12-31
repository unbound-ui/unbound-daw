pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "心肺听诊时频与心音包络监测仪"),
    ("tab_pcg_envelope", "心音包络切分"),
    ("tab_lung_spectrogram", "肺音时频热力图"),
    ("metric_heart_rate", "实时估算心率"),
    ("metric_murmur_ratio", "心音杂音能量比"),
    ("metric_signal_quality", "采集信号质量"),
    ("badge_wheeze_alert", "检出疑似哮鸣音"),
    ("badge_crackle_alert", "检出疑似湿啰音"),
    ("badge_nominal", "心肺听诊信号平稳"),
    ("label_s1_marker", "第一心音"),
    ("label_s2_marker", "第二心音"),
    ("empty_spectrogram", "当前暂无心肺听诊时频采集数据"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_METRIC_CRACKLE_COUNT: &str = "湿啰音爆裂计数";
pub const COPY_UNIT_BPM: &str = "次每分";
pub const COPY_UNIT_PERCENT: &str = "百分比";
pub const COPY_UNIT_COUNT: &str = "次";

pub const COPY_AXIS_FREQ: &str = "频率刻度（赫兹）";
pub const COPY_AXIS_TIME: &str = "采集时间窗口";
pub const COPY_AXIS_ENVELOPE: &str = "归一化香农包络";

pub const COPY_LEGEND_LOW: &str = "弱能";
pub const COPY_LEGEND_MID: &str = "中能";
pub const COPY_LEGEND_HIGH: &str = "强能";
pub const COPY_LEGEND_WHEEZE: &str = "哮鸣频带";
pub const COPY_LEGEND_CRACKLE: &str = "爆裂冲击";

pub const COPY_FOOTER_SITE: &str = "当前听诊点";
pub const COPY_FOOTER_CELLS: &str = "渲染时频格";
pub const COPY_FOOTER_MARKERS: &str = "心音标记数";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";
pub const COPY_EMPTY_ENVELOPE: &str = "当前暂无心音包络曲线数据";

pub const FREQ_TICKS_ZH: [&str; 5] = ["2000 赫兹", "1200 赫兹", "600 赫兹", "200 赫兹", "20 赫兹"];
pub const TIME_TICKS_ZH: [&str; 5] = ["0 秒", "2 秒", "4 秒", "6 秒", "8 秒"];

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
