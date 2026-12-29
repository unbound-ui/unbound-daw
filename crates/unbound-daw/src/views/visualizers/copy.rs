pub const COPY_SUITE_TITLE: &str = "工作室声学可视化仪表组";
pub const COPY_SUITE_SUBTITLE: &str = "实时频谱分析、相位声场示波与广电响度母带监测";

pub const COPY_SECTION_SPECTRUM: &str = "实时频谱分析仪";
pub const COPY_SECTION_GONIOMETER: &str = "相位相关与声场示波器";
pub const COPY_SECTION_LOUDNESS: &str = "广电响度与真峰值母带表";

pub const COPY_SLOPE_FLAT: &str = "平直 0 dB";
pub const COPY_SLOPE_PINK: &str = "粉噪 +3 dB";
pub const COPY_SLOPE_MODERN: &str = "现代 +4.5 dB";

pub const COPY_SMOOTHING_FAST: &str = "快速平滑";
pub const COPY_SMOOTHING_BALANCED: &str = "标准平滑";
pub const COPY_SMOOTHING_SLOW: &str = "柔和慢速";

pub const COPY_BTN_RESET_PEAK_HOLD: &str = "清零峰值保持";
pub const COPY_BTN_RESET_LOUDNESS: &str = "重置集成与削波";
pub const COPY_BTN_CLEAR_TRAIL: &str = "清除余辉轨迹";

pub const COPY_TARGET_STREAMING: &str = "流媒体 -14";
pub const COPY_TARGET_BROADCAST: &str = "广播 -23";
pub const COPY_TARGET_RELEASE: &str = "发行 -9";

pub const COPY_LOUDNESS_MOMENTARY: &str = "瞬时响度";
pub const COPY_LOUDNESS_SHORT_TERM: &str = "短期响度";
pub const COPY_LOUDNESS_INTEGRATED: &str = "集成响度";
pub const COPY_LOUDNESS_RANGE: &str = "响度范围";
pub const COPY_TRUE_PEAK_LABEL: &str = "真峰值 L/R";
pub const COPY_CLIP_SAFE: &str = "无削波";
pub const COPY_CLIP_WARN: &str = "接近上限";
pub const COPY_CLIP_LATCHED: &str = "削波锁存";

pub const COPY_CORRELATION_LABEL: &str = "立体声相位相关";
pub const COPY_CORRELATION_SAFE: &str = "同相安全";
pub const COPY_CORRELATION_WIDE: &str = "宽声场";
pub const COPY_CORRELATION_WARN: &str = "反相告警";

pub const COPY_HOVER_IDLE: &str = "悬停频谱查看频点、音名与电平";
pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";

pub const COPY_STATUS_READY: &str = "声学仪表组已就绪，正在实时监测主总线信号";
pub const COPY_STATUS_PEAK_RESET: &str = "已清零频谱峰值保持包络";
pub const COPY_STATUS_LOUDNESS_RESET: &str = "已重置集成响度累积与真峰值削波锁存";
pub const COPY_STATUS_TRAIL_CLEARED: &str = "已清除声场示波器余辉轨迹";
pub const COPY_STATUS_SLOPE_CHANGED: &str = "已切换频谱倾斜校准斜率";
pub const COPY_STATUS_SMOOTHING_CHANGED: &str = "已切换频谱指数平滑时间常数";
pub const COPY_STATUS_TARGET_CHANGED: &str = "已切换母带目标响度参考线";

pub const COPY_ACC_SUITE_ROOT: &str = "工作室声学可视化仪表组主面板";
pub const COPY_ACC_SPECTRUM_CANVAS: &str = "实时对数频谱分析画布，支持峰值保持与悬停读数";
pub const COPY_ACC_GONIOMETER_CANVAS: &str = "立体声声场示波器与相位相关画布";
pub const COPY_ACC_LOUDNESS_CANVAS: &str = "广电响度与双声道真峰值母带表画布";
pub const COPY_ACC_RESET_PEAK_BTN: &str = "一键清零频谱峰值保持包络线";
pub const COPY_ACC_RESET_LOUDNESS_BTN: &str = "一键重置集成响度与真峰值削波锁存";

pub const COPY_AXIS_LEFT: &str = "L";
pub const COPY_AXIS_RIGHT: &str = "R";
pub const COPY_AXIS_MID: &str = "+M";
pub const COPY_AXIS_SIDE: &str = "S";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_SUITE_TITLE,
    COPY_SUITE_SUBTITLE,
    COPY_SECTION_SPECTRUM,
    COPY_SECTION_GONIOMETER,
    COPY_SECTION_LOUDNESS,
    COPY_SLOPE_FLAT,
    COPY_SLOPE_PINK,
    COPY_SLOPE_MODERN,
    COPY_SMOOTHING_FAST,
    COPY_SMOOTHING_BALANCED,
    COPY_SMOOTHING_SLOW,
    COPY_BTN_RESET_PEAK_HOLD,
    COPY_BTN_RESET_LOUDNESS,
    COPY_BTN_CLEAR_TRAIL,
    COPY_TARGET_STREAMING,
    COPY_TARGET_BROADCAST,
    COPY_TARGET_RELEASE,
    COPY_LOUDNESS_MOMENTARY,
    COPY_LOUDNESS_SHORT_TERM,
    COPY_LOUDNESS_INTEGRATED,
    COPY_LOUDNESS_RANGE,
    COPY_TRUE_PEAK_LABEL,
    COPY_CLIP_SAFE,
    COPY_CLIP_WARN,
    COPY_CLIP_LATCHED,
    COPY_CORRELATION_LABEL,
    COPY_CORRELATION_SAFE,
    COPY_CORRELATION_WIDE,
    COPY_CORRELATION_WARN,
    COPY_HOVER_IDLE,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_STATUS_READY,
    COPY_STATUS_PEAK_RESET,
    COPY_STATUS_LOUDNESS_RESET,
    COPY_STATUS_TRAIL_CLEARED,
    COPY_STATUS_SLOPE_CHANGED,
    COPY_STATUS_SMOOTHING_CHANGED,
    COPY_STATUS_TARGET_CHANGED,
    COPY_ACC_SUITE_ROOT,
    COPY_ACC_SPECTRUM_CANVAS,
    COPY_ACC_GONIOMETER_CANVAS,
    COPY_ACC_LOUDNESS_CANVAS,
    COPY_ACC_RESET_PEAK_BTN,
    COPY_ACC_RESET_LOUDNESS_BTN,
];

pub fn format_frequency_hz(freq_hz: f32) -> String {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return "20 Hz".to_string();
    }
    if freq_hz >= 1000.0 {
        format!("{:.2} kHz", freq_hz / 1000.0)
    } else if freq_hz >= 100.0 {
        format!("{:.0} Hz", freq_hz)
    } else {
        format!("{:.1} Hz", freq_hz)
    }
}

pub fn format_db_value(db: f32) -> String {
    if !db.is_finite() || db <= -89.95 {
        return "-∞ dB".to_string();
    }
    format!("{:+.1} dB", db)
}

pub fn format_loudness_value(val: f32) -> String {
    if !val.is_finite() || val <= -69.95 {
        return "--.-".to_string();
    }
    format!("{:.1}", val)
}

pub fn format_lra_value(lra: f32) -> String {
    if !lra.is_finite() || lra < 0.0 {
        return "0.0".to_string();
    }
    format!("{:.1}", lra.min(60.0))
}

pub fn format_correlation_value(corr: f32) -> String {
    let clamped = if corr.is_finite() {
        corr.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    format!("{:+.2}", clamped)
}

pub fn format_hover_readout(freq_hz: f32, note_name: &str, db: f32) -> String {
    format!(
        "{} ({})  {}",
        note_name,
        format_frequency_hz(freq_hz),
        format_db_value(db)
    )
}
