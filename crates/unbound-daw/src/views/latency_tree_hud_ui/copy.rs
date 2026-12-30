pub const COPY_PANEL_TITLE: &str = "延迟补偿树监测";
pub const COPY_PANEL_SUBTITLE: &str = "轨级插件延迟、总线对齐路径与超阈值预警视图";
pub const COPY_ACC_PANEL_ROOT: &str = "延迟补偿树监测面板";
pub const COPY_ACC_PANEL_CANVAS: &str = "延迟补偿树画布";

pub const COPY_BADGE_TOTAL_COMP_LABEL: &str = "总补偿";
pub const COPY_BADGE_MAX_PATH_LABEL: &str = "最长路径";
pub const COPY_BADGE_SAMPLE_RATE_LABEL: &str = "采样率";
pub const COPY_UNIT_MS: &str = "毫秒";
pub const COPY_UNIT_SAMPLES: &str = "采样";
pub const COPY_UNIT_HZ: &str = "赫兹";

pub const COPY_ALERT_OK: &str = "全部轨道延迟处于安全阈值范围内";
pub const COPY_ALERT_WARNING_PREFIX: &str = "预警：";
pub const COPY_ALERT_WARNING_SUFFIX: &str = "条轨道超过预警阈值";
pub const COPY_ALERT_CRITICAL_PREFIX: &str = "严重超阈值：";
pub const COPY_ALERT_CRITICAL_SUFFIX: &str = "条轨道超过临界阈值，建议检查高延迟插件";

pub const COPY_SUMMARY_NODES: &str = "节点数";
pub const COPY_SUMMARY_OVER_THRESHOLD: &str = "超阈值";
pub const COPY_SUMMARY_WARNING: &str = "预警";
pub const COPY_SUMMARY_CRITICAL: &str = "临界";

pub const COPY_BTN_WARNING_ONLY_OFF: &str = "仅看超阈值";
pub const COPY_BTN_WARNING_ONLY_ON: &str = "显示全部轨道";
pub const COPY_BTN_UNIT_TO_SAMPLES: &str = "切换采样数";
pub const COPY_BTN_UNIT_TO_MS: &str = "切换毫秒数";
pub const COPY_BTN_CYCLE_THEME: &str = "切换主题";

pub const COPY_COL_NODE: &str = "轨道与路由节点";
pub const COPY_COL_KIND: &str = "类型";
pub const COPY_COL_BAR: &str = "延迟与补偿分布";
pub const COPY_COL_READOUT: &str = "补偿读数";
pub const COPY_COL_STATUS: &str = "状态";

pub const COPY_KIND_MASTER: &str = "主总线";
pub const COPY_KIND_BUS: &str = "总线";
pub const COPY_KIND_AUX: &str = "辅助轨";
pub const COPY_KIND_TRACK: &str = "音轨";
pub const COPY_KIND_PLUGIN: &str = "插件";

pub const COPY_STATUS_NORMAL: &str = "正常";
pub const COPY_STATUS_WARNING: &str = "预警";
pub const COPY_STATUS_CRITICAL: &str = "临界";
pub const COPY_STATUS_BYPASSED: &str = "已旁通";

pub const COPY_LEGEND_OWN: &str = "自身延迟";
pub const COPY_LEGEND_COMP: &str = "补偿延时";
pub const COPY_LEGEND_WARN_LINE: &str = "预警线";
pub const COPY_LEGEND_CRIT_LINE: &str = "临界线";

pub const COPY_EMPTY_LIST: &str = "当前没有符合筛选条件的延迟节点";

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM_ANALOG: &str = "暖色模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度";

pub const COPY_DEFAULT_MASTER: &str = "主立体声输出";
pub const COPY_DEFAULT_VOCAL_BUS: &str = "人声编组总线";
pub const COPY_DEFAULT_LEAD_VOCAL: &str = "主唱音轨";
pub const COPY_DEFAULT_VOCAL_LIMITER: &str = "前瞻人声限幅器";
pub const COPY_DEFAULT_DRUMS_BUS: &str = "鼓组编组总线";
pub const COPY_DEFAULT_DRUM_REVERB: &str = "卷积鼓房混响";
pub const COPY_DEFAULT_BASS_TRACK: &str = "贝斯音轨";
pub const COPY_DEFAULT_KEYS_AUX: &str = "键盘辅助轨";

pub const COPY_EXPAND_OPEN: &str = "收";
pub const COPY_EXPAND_CLOSED: &str = "展";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_PANEL_CANVAS,
    COPY_BADGE_TOTAL_COMP_LABEL,
    COPY_BADGE_MAX_PATH_LABEL,
    COPY_BADGE_SAMPLE_RATE_LABEL,
    COPY_UNIT_MS,
    COPY_UNIT_SAMPLES,
    COPY_UNIT_HZ,
    COPY_ALERT_OK,
    COPY_ALERT_WARNING_PREFIX,
    COPY_ALERT_WARNING_SUFFIX,
    COPY_ALERT_CRITICAL_PREFIX,
    COPY_ALERT_CRITICAL_SUFFIX,
    COPY_SUMMARY_NODES,
    COPY_SUMMARY_OVER_THRESHOLD,
    COPY_SUMMARY_WARNING,
    COPY_SUMMARY_CRITICAL,
    COPY_BTN_WARNING_ONLY_OFF,
    COPY_BTN_WARNING_ONLY_ON,
    COPY_BTN_UNIT_TO_SAMPLES,
    COPY_BTN_UNIT_TO_MS,
    COPY_BTN_CYCLE_THEME,
    COPY_COL_NODE,
    COPY_COL_KIND,
    COPY_COL_BAR,
    COPY_COL_READOUT,
    COPY_COL_STATUS,
    COPY_KIND_MASTER,
    COPY_KIND_BUS,
    COPY_KIND_AUX,
    COPY_KIND_TRACK,
    COPY_KIND_PLUGIN,
    COPY_STATUS_NORMAL,
    COPY_STATUS_WARNING,
    COPY_STATUS_CRITICAL,
    COPY_STATUS_BYPASSED,
    COPY_LEGEND_OWN,
    COPY_LEGEND_COMP,
    COPY_LEGEND_WARN_LINE,
    COPY_LEGEND_CRIT_LINE,
    COPY_EMPTY_LIST,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_THEME_WARM_ANALOG,
    COPY_THEME_HIGH_CONTRAST,
    COPY_DEFAULT_MASTER,
    COPY_DEFAULT_VOCAL_BUS,
    COPY_DEFAULT_LEAD_VOCAL,
    COPY_DEFAULT_VOCAL_LIMITER,
    COPY_DEFAULT_DRUMS_BUS,
    COPY_DEFAULT_DRUM_REVERB,
    COPY_DEFAULT_BASS_TRACK,
    COPY_DEFAULT_KEYS_AUX,
    COPY_EXPAND_OPEN,
    COPY_EXPAND_CLOSED,
];

#[must_use]
pub fn format_ms(ms: f32) -> String {
    let safe = if ms.is_finite() && ms > 0.0 { ms } else { 0.0 };
    format!("{safe:.2} {COPY_UNIT_MS}")
}

#[must_use]
pub fn format_samples(samples: u32) -> String {
    format!("{samples} {COPY_UNIT_SAMPLES}")
}

#[must_use]
pub fn format_sample_rate(sample_rate_hz: u32) -> String {
    format!("{COPY_BADGE_SAMPLE_RATE_LABEL} {sample_rate_hz} {COPY_UNIT_HZ}")
}

#[must_use]
pub fn format_count_label(label: &str, count: usize) -> String {
    format!("{label} {count}")
}

#[must_use]
pub fn format_alert_message(warning_count: usize, critical_count: usize) -> String {
    if critical_count > 0 {
        format!("{COPY_ALERT_CRITICAL_PREFIX}{critical_count}{COPY_ALERT_CRITICAL_SUFFIX}")
    } else if warning_count > 0 {
        format!("{COPY_ALERT_WARNING_PREFIX}{warning_count}{COPY_ALERT_WARNING_SUFFIX}")
    } else {
        COPY_ALERT_OK.to_string()
    }
}
