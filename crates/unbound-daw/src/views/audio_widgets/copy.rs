use crate::views::audio_widgets::inline_edit::ParamUnit;

pub const COPY_WIDGET_LIBRARY_TITLE: &str = "专业音频精密控件库";
pub const COPY_WIDGET_LIBRARY_SUBTITLE: &str =
    "高精度旋转电位器 · 对数长行程推子 · 分段电平表 · 旁路发光开关";
pub const COPY_SECTION_KNOBS: &str = "旋转电位器";
pub const COPY_SECTION_FADER: &str = "对数长行程推子";
pub const COPY_SECTION_METERS: &str = "分段电平表";
pub const COPY_SECTION_BYPASS: &str = "旁路发光开关";

pub const COPY_KNOB_FINE_ACTIVE: &str = "十倍微调中";
pub const COPY_KNOB_RESET_HINT: &str = "双击复位";
pub const COPY_KNOB_EDIT_VALUE: &str = "输入数值";
pub const COPY_KNOB_CUTOFF_LABEL: &str = "截止频率";
pub const COPY_KNOB_MIX_LABEL: &str = "干湿比";
pub const COPY_KNOB_PAN_LABEL: &str = "声像";
pub const COPY_KNOB_EQ_GAIN_LABEL: &str = "均衡增益";

pub const COPY_VALUE_BUBBLE_FINE_BADGE: &str = "精调 ×0.1";
pub const COPY_VALUE_BUBBLE_DELTA_PREFIX: &str = "Δ";
pub const COPY_MODULATION_ACTIVE_HINT: &str = "调制已激活";
pub const COPY_AUTOMATION_ACTIVE_HINT: &str = "自动化已激活";

pub const COPY_INLINE_EDIT_PLACEHOLDER: &str = "如 -6.5 dB / 1.2 kHz / L35 / 45%";
pub const COPY_INLINE_EDIT_COMMIT: &str = "确定";
pub const COPY_INLINE_EDIT_CANCEL: &str = "取消";
pub const COPY_INLINE_EDIT_EMPTY: &str = "请输入有效数值，已恢复原参数";
pub const COPY_INLINE_EDIT_INVALID: &str = "数值格式无法识别，已恢复原参数";
pub const COPY_INLINE_EDIT_NON_FINITE: &str = "不支持无效数值，已恢复原参数";
pub const COPY_INLINE_EDIT_OUT_OF_RANGE_PREFIX: &str = "超出允许范围，已恢复原参数";

pub const COPY_FADER_MASTER_LABEL: &str = "通道增益推子";
pub const COPY_FADER_UNITY_LABEL: &str = "0 dB 基准";
pub const COPY_FADER_NEG_INF: &str = "-∞";
pub const COPY_FADER_NEG_INF_DB: &str = "-∞ dB";
pub const COPY_FADER_DIFF_PREFIX: &str = "差异对照";
pub const COPY_FADER_DOUBLE_CLICK_RESET_HINT: &str = "双击推子帽或槽位复位至 0.0 dB";

pub const COPY_METER_STEREO_LABEL: &str = "立体声电平 L/R";
pub const COPY_METER_MONO_LABEL: &str = "单声道电平";
pub const COPY_METER_CHANNEL_LEFT: &str = "L";
pub const COPY_METER_CHANNEL_RIGHT: &str = "R";
pub const COPY_METER_CHANNEL_MONO: &str = "M";
pub const COPY_METER_CLIP_IDLE: &str = "未削波";
pub const COPY_METER_CLIP_LATCHED: &str = "已削波 · 点击复位";
pub const COPY_METER_CLIP_LAMP_IDLE: &str = "正常";
pub const COPY_METER_CLIP_LAMP_ACTIVE: &str = "削波";
pub const COPY_METER_PEAK_LABEL: &str = "峰值";
pub const COPY_METER_RMS_LABEL: &str = "均方根";

pub const COPY_BYPASS_ACTIVE: &str = "已启用";
pub const COPY_BYPASS_BYPASSED: &str = "已旁路";
pub const COPY_BYPASS_MAIN_LABEL: &str = "效果器电源";
pub const COPY_BYPASS_COMPACT_LABEL: &str = "旁路";

pub const COPY_PAN_CENTER: &str = "C";
pub const COPY_PAN_LEFT_PREFIX: &str = "L";
pub const COPY_PAN_RIGHT_PREFIX: &str = "R";

pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";

pub const COPY_ACC_SHOWCASE_ROOT: &str = "专业音频精密控件面板";
pub const COPY_ACC_INLINE_INPUT: &str = "参数数值输入框";
pub const COPY_ACC_INLINE_COMMIT: &str = "确认提交参数数值";
pub const COPY_ACC_INLINE_CANCEL: &str = "取消数值编辑";
pub const COPY_ACC_METER_CLIP_RESET: &str = "点击复位电平表削波锁定指示灯";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WIDGET_LIBRARY_TITLE,
    COPY_WIDGET_LIBRARY_SUBTITLE,
    COPY_SECTION_KNOBS,
    COPY_SECTION_FADER,
    COPY_SECTION_METERS,
    COPY_SECTION_BYPASS,
    COPY_KNOB_FINE_ACTIVE,
    COPY_KNOB_RESET_HINT,
    COPY_KNOB_EDIT_VALUE,
    COPY_KNOB_CUTOFF_LABEL,
    COPY_KNOB_MIX_LABEL,
    COPY_KNOB_PAN_LABEL,
    COPY_KNOB_EQ_GAIN_LABEL,
    COPY_VALUE_BUBBLE_FINE_BADGE,
    COPY_VALUE_BUBBLE_DELTA_PREFIX,
    COPY_MODULATION_ACTIVE_HINT,
    COPY_AUTOMATION_ACTIVE_HINT,
    COPY_INLINE_EDIT_PLACEHOLDER,
    COPY_INLINE_EDIT_COMMIT,
    COPY_INLINE_EDIT_CANCEL,
    COPY_INLINE_EDIT_EMPTY,
    COPY_INLINE_EDIT_INVALID,
    COPY_INLINE_EDIT_NON_FINITE,
    COPY_INLINE_EDIT_OUT_OF_RANGE_PREFIX,
    COPY_FADER_MASTER_LABEL,
    COPY_FADER_UNITY_LABEL,
    COPY_FADER_NEG_INF,
    COPY_FADER_NEG_INF_DB,
    COPY_FADER_DIFF_PREFIX,
    COPY_FADER_DOUBLE_CLICK_RESET_HINT,
    COPY_METER_STEREO_LABEL,
    COPY_METER_MONO_LABEL,
    COPY_METER_CLIP_IDLE,
    COPY_METER_CLIP_LATCHED,
    COPY_METER_CLIP_LAMP_IDLE,
    COPY_METER_CLIP_LAMP_ACTIVE,
    COPY_METER_PEAK_LABEL,
    COPY_METER_RMS_LABEL,
    COPY_BYPASS_ACTIVE,
    COPY_BYPASS_BYPASSED,
    COPY_BYPASS_MAIN_LABEL,
    COPY_BYPASS_COMPACT_LABEL,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_ACC_SHOWCASE_ROOT,
    COPY_ACC_INLINE_INPUT,
    COPY_ACC_INLINE_COMMIT,
    COPY_ACC_INLINE_CANCEL,
    COPY_ACC_METER_CLIP_RESET,
];

pub fn format_decibel(value_db: f64, floor_db: f64) -> String {
    if !value_db.is_finite() || value_db <= floor_db {
        COPY_FADER_NEG_INF_DB.to_string()
    } else if value_db > 0.05 {
        format!("+{value_db:.1} dB")
    } else if value_db.abs() <= 0.05 {
        "0.0 dB".to_string()
    } else {
        format!("{value_db:.1} dB")
    }
}

pub fn format_hertz(value_hz: f64) -> String {
    if !value_hz.is_finite() {
        return "0 Hz".to_string();
    }
    if value_hz.abs() >= 1000.0 {
        format!("{:.2} kHz", value_hz / 1000.0)
    } else {
        format!("{value_hz:.0} Hz")
    }
}

pub fn format_pan(pan: f64) -> String {
    if !pan.is_finite() || pan.abs() < 0.005 {
        return COPY_PAN_CENTER.to_string();
    }
    let pct = (pan.abs() * 100.0).round().clamp(1.0, 100.0) as u32;
    if pan < 0.0 {
        format!("{COPY_PAN_LEFT_PREFIX}{pct}")
    } else {
        format!("{COPY_PAN_RIGHT_PREFIX}{pct}")
    }
}

pub fn format_percent(value: f64, max_value: f64) -> String {
    if !value.is_finite() {
        return "0%".to_string();
    }
    let scaled = if max_value <= 1.0 + 1e-6 {
        value * 100.0
    } else {
        value
    };
    format!("{scaled:.0}%")
}

pub fn format_knob_value(value: f64, unit: ParamUnit, min_value: f64, max_value: f64) -> String {
    match unit {
        ParamUnit::Decibel => format_decibel(value, min_value - 1.0),
        ParamUnit::Hertz => format_hertz(value),
        ParamUnit::Pan => format_pan(value),
        ParamUnit::Percent => format_percent(value, max_value),
        ParamUnit::Raw => {
            if value.is_finite() {
                format!("{value:.2}")
            } else {
                "0.00".to_string()
            }
        }
    }
}

pub fn format_value_delta(delta: f64, unit: ParamUnit, max_value: f64) -> String {
    if !delta.is_finite() {
        return format!("{COPY_VALUE_BUBBLE_DELTA_PREFIX} 0");
    }
    match unit {
        ParamUnit::Decibel => {
            if delta.abs() < 0.05 {
                format!("{COPY_VALUE_BUBBLE_DELTA_PREFIX} 0.0 dB")
            } else {
                format!("{COPY_VALUE_BUBBLE_DELTA_PREFIX} {delta:+.1} dB")
            }
        }
        ParamUnit::Hertz => {
            if delta.abs() >= 1000.0 {
                format!(
                    "{COPY_VALUE_BUBBLE_DELTA_PREFIX} {:+.2} kHz",
                    delta / 1000.0
                )
            } else if delta.abs() < 0.5 {
                format!("{COPY_VALUE_BUBBLE_DELTA_PREFIX} 0 Hz")
            } else {
                format!("{COPY_VALUE_BUBBLE_DELTA_PREFIX} {delta:+.0} Hz")
            }
        }
        ParamUnit::Pan => {
            let pct = (delta * 100.0).round() as i32;
            if pct == 0 {
                format!("{COPY_VALUE_BUBBLE_DELTA_PREFIX} 0")
            } else {
                format!("{COPY_VALUE_BUBBLE_DELTA_PREFIX} {pct:+}")
            }
        }
        ParamUnit::Percent => {
            let scaled = if max_value <= 1.0 + 1e-6 {
                delta * 100.0
            } else {
                delta
            };
            if scaled.abs() < 0.5 {
                format!("{COPY_VALUE_BUBBLE_DELTA_PREFIX} 0%")
            } else {
                format!("{COPY_VALUE_BUBBLE_DELTA_PREFIX} {scaled:+.0}%")
            }
        }
        ParamUnit::Raw => {
            if delta.abs() < 0.005 {
                format!("{COPY_VALUE_BUBBLE_DELTA_PREFIX} 0.00")
            } else {
                format!("{COPY_VALUE_BUBBLE_DELTA_PREFIX} {delta:+.2}")
            }
        }
    }
}

pub fn format_inline_out_of_range(min: f64, max: f64, unit: ParamUnit) -> String {
    let min_text = format_knob_value(min, unit, min, max);
    let max_text = format_knob_value(max, unit, min, max);
    format!("{COPY_INLINE_EDIT_OUT_OF_RANGE_PREFIX}（{min_text} ~ {max_text}）")
}

pub fn format_fader_diff_badge(before_db: f64, after_db: f64, floor_db: f64) -> String {
    format!(
        "{COPY_FADER_DIFF_PREFIX}：{} → {}",
        format_decibel(before_db, floor_db),
        format_decibel(after_db, floor_db)
    )
}

pub fn format_fader_edit_accessible_name(label: &str, value_text: &str) -> String {
    format!("编辑{label}增益数值，当前为 {value_text}")
}

pub fn format_knob_accessible_name(label: &str, value_text: &str, fine_mode: bool) -> String {
    if fine_mode {
        format!("{label}旋转电位器，当前值 {value_text}，{COPY_KNOB_FINE_ACTIVE}")
    } else {
        format!("{label}旋转电位器，当前值 {value_text}")
    }
}

pub fn format_fader_accessible_name(label: &str, value_text: &str, fine_mode: bool) -> String {
    if fine_mode {
        format!("{label}，当前增益 {value_text}，{COPY_KNOB_FINE_ACTIVE}")
    } else {
        format!("{label}，当前增益 {value_text}")
    }
}

pub fn format_meter_accessible_name(label: &str, clipped: bool) -> String {
    if clipped {
        format!("{label}，{COPY_METER_CLIP_LATCHED}")
    } else {
        format!("{label}，{COPY_METER_CLIP_IDLE}")
    }
}

pub fn format_bypass_accessible_name(label: &str, active: bool) -> String {
    let state_text = if active {
        COPY_BYPASS_ACTIVE
    } else {
        COPY_BYPASS_BYPASSED
    };
    format!("{label}，当前状态：{state_text}")
}
