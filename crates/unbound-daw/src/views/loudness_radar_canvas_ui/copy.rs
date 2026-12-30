pub const COPY_ACC_ROOT: &str = "环形响度雷达与实时读数面板";
pub const COPY_ACC_CANVAS: &str = "环形响度雷达画布、响度历史曲线图与实时数字读数区";
pub const COPY_VIEW_TITLE: &str = "广播响度雷达与实时读数工作台";
pub const COPY_VIEW_SUBTITLE: &str = "环形时间扫描雷达 · 响度历史曲线 · 实时多维读数";

pub const COPY_RADAR_PANEL_TITLE: &str = "环形响度雷达";
pub const COPY_RADAR_PANEL_SUBTITLE: &str = "外圈时间轨迹 · 目标参考环 · 舒适动态带 · 超限告警弧";
pub const COPY_RADAR_CENTER_TITLE: &str = "集成响度";
pub const COPY_RADAR_LEGEND_COMFORT: &str = "舒适动态带";
pub const COPY_RADAR_LEGEND_TARGET: &str = "目标参考环";
pub const COPY_RADAR_LEGEND_OVERLOAD: &str = "超限告警弧";
pub const COPY_RADAR_SWEEP_NOTE: &str = "顺时针实时扫描";

pub const COPY_READOUT_PANEL_TITLE: &str = "实时响度读数";
pub const COPY_READOUT_MOMENTARY: &str = "瞬时响度";
pub const COPY_READOUT_SHORT_TERM: &str = "短期响度";
pub const COPY_READOUT_INTEGRATED: &str = "集成响度";
pub const COPY_READOUT_LRA: &str = "响度范围";
pub const COPY_READOUT_TRUE_PEAK: &str = "真峰值";
pub const COPY_READOUT_PHASE: &str = "相位相关度";

pub const COPY_LATCH_NORMAL: &str = "峰值合规 · 未触发超限";
pub const COPY_LATCH_PEAK_ALERT: &str = "真峰值超限已锁存 · 点击复位";
pub const COPY_LATCH_LOUDNESS_ALERT: &str = "响度超限已锁存 · 请回调增益";
pub const COPY_LATCH_BOTH_ALERT: &str = "响度与真峰值双重超限 · 已锁存";
pub const COPY_PHASE_IN_PHASE: &str = "同相稳定";
pub const COPY_PHASE_WIDE: &str = "立体声偏宽";
pub const COPY_PHASE_OUT_OF_PHASE: &str = "反相风险";

pub const COPY_HISTORY_PANEL_TITLE: &str = "响度历史曲线";
pub const COPY_HISTORY_PANEL_SUBTITLE: &str = "瞬时、短期与集成曲线同步追踪 · 真峰值超限竖标";
pub const COPY_HISTORY_LEGEND_MOMENTARY: &str = "瞬时曲线";
pub const COPY_HISTORY_LEGEND_SHORT_TERM: &str = "短期曲线";
pub const COPY_HISTORY_LEGEND_INTEGRATED: &str = "集成曲线";
pub const COPY_HISTORY_LEGEND_TARGET: &str = "目标基线";
pub const COPY_HISTORY_LEGEND_PEAK_EVENT: &str = "真峰值超限";
pub const COPY_HISTORY_TIME_OLD: &str = "60 秒前";
pub const COPY_HISTORY_TIME_MID: &str = "30 秒前";
pub const COPY_HISTORY_TIME_NOW: &str = "当前";

pub const COPY_PRESET_BROADCAST: &str = "广电标准";
pub const COPY_PRESET_TELEVISION: &str = "电视标准";
pub const COPY_PRESET_STREAMING: &str = "流媒体标准";
pub const COPY_PRESET_MASTERING: &str = "母带参考";

pub const COPY_SWEEP_1_MIN: &str = "1 分钟/圈";
pub const COPY_SWEEP_2_MIN: &str = "2 分钟/圈";
pub const COPY_SWEEP_4_MIN: &str = "4 分钟/圈";

pub const COPY_BTN_RESET_LATCH: &str = "复位锁存";
pub const COPY_BTN_CLEAR_METER: &str = "清空计量";

pub const COPY_STATUS_IDLE: &str = "计量就绪 · 等待音频信号输入，点击预设或复位按钮可即时切换";
pub const COPY_STATUS_COMPLIANT: &str = "响度与真峰值均处于目标舒适动态带内，满足交付合规要求";
pub const COPY_STATUS_LATCH_CLEARED: &str = "已清除超限锁存高亮，继续实时监测真峰值与响度波动";
pub const COPY_STATUS_METER_CLEARED: &str = "已重置历史轨迹与集成读数，重新开始统计当前片段响度";
pub const COPY_STATUS_OVERLOAD: &str =
    "检测到真峰值或响度超出目标上限，建议降低输出驱动或启用砖墙限幅";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_RADAR_PANEL_TITLE,
    COPY_RADAR_PANEL_SUBTITLE,
    COPY_RADAR_CENTER_TITLE,
    COPY_RADAR_LEGEND_COMFORT,
    COPY_RADAR_LEGEND_TARGET,
    COPY_RADAR_LEGEND_OVERLOAD,
    COPY_RADAR_SWEEP_NOTE,
    COPY_READOUT_PANEL_TITLE,
    COPY_READOUT_MOMENTARY,
    COPY_READOUT_SHORT_TERM,
    COPY_READOUT_INTEGRATED,
    COPY_READOUT_LRA,
    COPY_READOUT_TRUE_PEAK,
    COPY_READOUT_PHASE,
    COPY_LATCH_NORMAL,
    COPY_LATCH_PEAK_ALERT,
    COPY_LATCH_LOUDNESS_ALERT,
    COPY_LATCH_BOTH_ALERT,
    COPY_PHASE_IN_PHASE,
    COPY_PHASE_WIDE,
    COPY_PHASE_OUT_OF_PHASE,
    COPY_HISTORY_PANEL_TITLE,
    COPY_HISTORY_PANEL_SUBTITLE,
    COPY_HISTORY_LEGEND_MOMENTARY,
    COPY_HISTORY_LEGEND_SHORT_TERM,
    COPY_HISTORY_LEGEND_INTEGRATED,
    COPY_HISTORY_LEGEND_TARGET,
    COPY_HISTORY_LEGEND_PEAK_EVENT,
    COPY_HISTORY_TIME_OLD,
    COPY_HISTORY_TIME_MID,
    COPY_HISTORY_TIME_NOW,
    COPY_PRESET_BROADCAST,
    COPY_PRESET_TELEVISION,
    COPY_PRESET_STREAMING,
    COPY_PRESET_MASTERING,
    COPY_SWEEP_1_MIN,
    COPY_SWEEP_2_MIN,
    COPY_SWEEP_4_MIN,
    COPY_BTN_RESET_LATCH,
    COPY_BTN_CLEAR_METER,
    COPY_STATUS_IDLE,
    COPY_STATUS_COMPLIANT,
    COPY_STATUS_LATCH_CLEARED,
    COPY_STATUS_METER_CLEARED,
    COPY_STATUS_OVERLOAD,
];

#[must_use]
pub fn format_lufs_readout(value: f32) -> String {
    if !value.is_finite() || value <= -69.5 {
        return "静音".to_string();
    }
    let clamped = value.clamp(-60.0, 0.0);
    format!("{clamped:.1} LUFS")
}

#[must_use]
pub fn format_lra_readout(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 30.0)
    } else {
        0.0
    };
    format!("{clamped:.1} LU")
}

#[must_use]
pub fn format_true_peak_readout(value: f32) -> String {
    if !value.is_finite() || value <= -69.5 {
        return "静音".to_string();
    }
    let clamped = value.clamp(-60.0, 6.0);
    if clamped >= 0.05 {
        format!("+{clamped:.1} dBTP")
    } else {
        format!("{clamped:.1} dBTP")
    }
}

#[must_use]
pub fn format_phase_readout(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    if clamped >= 0.005 {
        format!("+{clamped:.2}")
    } else if clamped <= -0.005 {
        format!("{clamped:.2}")
    } else {
        "0.00".to_string()
    }
}

#[must_use]
pub fn format_target_summary_zh(label_zh: &str, target_lufs: f32, ceiling_dbtp: f32) -> String {
    let t = if target_lufs.is_finite() {
        target_lufs.clamp(-36.0, -6.0)
    } else {
        -23.0
    };
    let c = if ceiling_dbtp.is_finite() {
        ceiling_dbtp.clamp(-6.0, 0.0)
    } else {
        -1.0
    };
    format!("目标 {label_zh} · {t:.0} LUFS / 上限 {c:.1} dBTP")
}

#[must_use]
pub fn format_scale_lufs_tick(value: f32) -> String {
    let rounded = if value.is_finite() {
        value.clamp(-60.0, 0.0)
    } else {
        -23.0
    };
    format!("{rounded:.0}")
}

#[must_use]
pub fn format_phase_status_zh(value: f32) -> &'static str {
    if !value.is_finite() || value >= 0.35 {
        COPY_PHASE_IN_PHASE
    } else if value >= 0.0 {
        COPY_PHASE_WIDE
    } else {
        COPY_PHASE_OUT_OF_PHASE
    }
}
