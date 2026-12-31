pub const COPY_VIEW_TITLE: &str = "动态频谱瀑布与多轨叠加分析";
pub const COPY_ACC_ROOT: &str = "动态频谱瀑布图与多轨频谱叠加工作区";
pub const COPY_ACC_CANVAS: &str = "频谱瀑布与多轨对比交互画布";

pub const COPY_MODE_WATERFALL: &str = "频谱瀑布";
pub const COPY_MODE_OVERLAY: &str = "多轨叠加";
pub const COPY_MODE_DUAL: &str = "双栏视图";

pub const COPY_TOGGLE_FREEZE: &str = "冻结画面";
pub const COPY_TOGGLE_FROZEN: &str = "已冻结";
pub const COPY_TOGGLE_PEAK_HOLD: &str = "峰值保持";
pub const COPY_TOGGLE_GRID: &str = "参考网格";

pub const COPY_WATERFALL_HEADING: &str = "三维动态频谱瀑布图";
pub const COPY_OVERLAY_HEADING: &str = "多轨实时频谱叠加对比";
pub const COPY_LEGEND_HEADING: &str = "轨道频谱图层";

pub const COPY_AXIS_FREQ: &str = "频率轴";
pub const COPY_AXIS_TIME: &str = "时间轴";
pub const COPY_AXIS_LEVEL: &str = "电平幅度";

pub const COPY_TRACK_STATE_VISIBLE: &str = "显示";
pub const COPY_TRACK_STATE_HIDDEN: &str = "隐藏";
pub const COPY_TRACK_STATE_SOLO: &str = "独奏";
pub const COPY_TRACK_STATE_MUTED: &str = "静音";

pub const COPY_EMPTY_WATERFALL_HINT: &str = "暂无频谱切片历史数据";
pub const COPY_EMPTY_OVERLAY_HINT: &str = "暂无可叠加轨道频谱数据";

pub const COPY_STATUS_RUNNING: &str = "实时分析中";
pub const COPY_STATUS_PAUSED: &str = "画面已冻结";
pub const COPY_PEAK_LABEL: &str = "当前峰值";
pub const COPY_FLOOR_LABEL: &str = "底噪下限";
pub const COPY_CEILING_LABEL: &str = "显示上限";
pub const COPY_SMOOTHING_LABEL: &str = "平滑系数";
pub const COPY_UNIT_HZ: &str = "赫兹";
pub const COPY_UNIT_DB: &str = "分贝";
pub const COPY_UNIT_MS: &str = "毫秒";
pub const COPY_UNIT_SEC: &str = "秒";

pub const COPY_DEMO_TRACK_MASTER: &str = "主总线";
pub const COPY_DEMO_TRACK_DRUMS: &str = "鼓组";
pub const COPY_DEMO_TRACK_BASS: &str = "贝斯";
pub const COPY_DEMO_TRACK_VOCAL: &str = "人声";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_MODE_WATERFALL,
    COPY_MODE_OVERLAY,
    COPY_MODE_DUAL,
    COPY_TOGGLE_FREEZE,
    COPY_TOGGLE_FROZEN,
    COPY_TOGGLE_PEAK_HOLD,
    COPY_TOGGLE_GRID,
    COPY_WATERFALL_HEADING,
    COPY_OVERLAY_HEADING,
    COPY_LEGEND_HEADING,
    COPY_AXIS_FREQ,
    COPY_AXIS_TIME,
    COPY_AXIS_LEVEL,
    COPY_TRACK_STATE_VISIBLE,
    COPY_TRACK_STATE_HIDDEN,
    COPY_TRACK_STATE_SOLO,
    COPY_TRACK_STATE_MUTED,
    COPY_EMPTY_WATERFALL_HINT,
    COPY_EMPTY_OVERLAY_HINT,
    COPY_STATUS_RUNNING,
    COPY_STATUS_PAUSED,
    COPY_PEAK_LABEL,
    COPY_FLOOR_LABEL,
    COPY_CEILING_LABEL,
    COPY_SMOOTHING_LABEL,
    COPY_UNIT_HZ,
    COPY_UNIT_DB,
    COPY_UNIT_MS,
    COPY_UNIT_SEC,
    COPY_DEMO_TRACK_MASTER,
    COPY_DEMO_TRACK_DRUMS,
    COPY_DEMO_TRACK_BASS,
    COPY_DEMO_TRACK_VOCAL,
];

#[must_use]
pub fn format_db_readout(db: f32) -> String {
    if !db.is_finite() || db <= -96.0 {
        format!("-96.0 {COPY_UNIT_DB}")
    } else {
        format!("{db:+.1} {COPY_UNIT_DB}")
    }
}

#[must_use]
pub fn format_freq_readout(freq_hz: f32) -> String {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        format!("20 {COPY_UNIT_HZ}")
    } else if freq_hz >= 1000.0 {
        format!("{:.1} 千{COPY_UNIT_HZ}", freq_hz / 1000.0)
    } else {
        format!("{freq_hz:.0} {COPY_UNIT_HZ}")
    }
}

#[must_use]
pub fn format_time_readout(ms: f64) -> String {
    let safe = if ms.is_finite() && ms >= 0.0 { ms } else { 0.0 };
    if safe >= 1000.0 {
        format!("{:.2} {COPY_UNIT_SEC}", safe / 1000.0)
    } else {
        format!("{safe:.0} {COPY_UNIT_MS}")
    }
}

#[must_use]
pub fn format_waterfall_summary(slice_count: usize, span_ms: f64) -> String {
    format!("{slice_count} 切片 · {}", format_time_readout(span_ms))
}

#[must_use]
pub fn format_overlay_summary(visible_count: usize, total_count: usize) -> String {
    format!("叠加 {visible_count}/{total_count} 轨")
}

#[must_use]
pub fn format_status_line(frozen: bool, peak_db: f32, band_count: usize) -> String {
    let state = if frozen {
        COPY_STATUS_PAUSED
    } else {
        COPY_STATUS_RUNNING
    };
    format!(
        "{state} · {COPY_PEAK_LABEL} {} · {band_count} 频段",
        format_db_readout(peak_db)
    )
}
