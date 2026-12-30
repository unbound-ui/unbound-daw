pub const COPY_ACC_ROOT: &str = "多频段瞬态与延音整形机架主视图";
pub const COPY_ACC_CANVAS: &str = "多频段瞬态整形与等响对比交互画布";

pub const COPY_PANEL_TITLE: &str = "多频段瞬态整形";
pub const COPY_RACK_SECTION_TITLE: &str = "四频段瞬态与延音分离机架";
pub const COPY_CROSSOVER_TITLE: &str = "分频点标尺";

pub const COPY_BAND_LOW: &str = "低频";
pub const COPY_BAND_LOW_MID: &str = "中低频";
pub const COPY_BAND_HIGH_MID: &str = "中高频";
pub const COPY_BAND_HIGH: &str = "高频";

pub const COPY_LABEL_TRANSIENT: &str = "瞬态冲击";
pub const COPY_LABEL_SUSTAIN: &str = "延音尾音";
pub const COPY_LABEL_SENSITIVITY: &str = "触发灵敏度";
pub const COPY_LABEL_TRANSIENT_METER: &str = "瞬态活动";
pub const COPY_LABEL_SUSTAIN_METER: &str = "延音活动";

pub const COPY_BTN_SOLO: &str = "独奏";
pub const COPY_BTN_MUTE: &str = "静音";
pub const COPY_BTN_ACTIVE: &str = "启用";
pub const COPY_BTN_BYPASSED: &str = "旁路";

pub const COPY_LISTEN_SECTION_TITLE: &str = "侧链与差值聆听";
pub const COPY_LISTEN_PROGRAM: &str = "主输出";
pub const COPY_LISTEN_RESONANCE_DELTA: &str = "共振差值聆听";
pub const COPY_LISTEN_TRANSIENT_DELTA: &str = "瞬态差值聆听";
pub const COPY_LISTEN_SUSTAIN_DELTA: &str = "延音差值聆听";
pub const COPY_LISTEN_SIDECHAIN: &str = "侧链聆听";
pub const COPY_LISTEN_DELTA_SHORT: &str = "差值聆听";

pub const COPY_SIDECHAIN_FILTER_TITLE: &str = "侧链滤波范围";
pub const COPY_SIDECHAIN_HPF: &str = "高通";
pub const COPY_SIDECHAIN_LPF: &str = "低通";

pub const COPY_AB_COMPARE_TITLE: &str = "等响对比";
pub const COPY_AB_SLOT_A: &str = "槽位甲";
pub const COPY_AB_SLOT_B: &str = "槽位乙";
pub const COPY_BTN_COPY_A_TO_B: &str = "拷至乙";
pub const COPY_BTN_COPY_B_TO_A: &str = "拷至甲";
pub const COPY_BTN_AUTO_GAIN: &str = "自动增益匹配";
pub const COPY_BTN_SHAPER_ON: &str = "整形开启";
pub const COPY_BTN_SHAPER_OFF: &str = "整形关闭";
pub const COPY_BTN_GLOBAL_BYPASS: &str = "全局旁路";
pub const COPY_BTN_GLOBAL_ACTIVE: &str = "处理激活";

pub const COPY_SUGGESTIONS_TITLE: &str = "智能掩蔽建议";
pub const COPY_BTN_APPLY_SUGGESTION: &str = "一键应用建议";
pub const COPY_BTN_UNDO_SUGGESTION: &str = "撤销已用建议";
pub const COPY_SUGGESTIONS_EMPTY: &str = "当前频谱清晰度良好，暂无待处理掩蔽建议";

pub const COPY_DEMO_SUGGESTION_1_TITLE: &str = "收紧低频底鼓尾音";
pub const COPY_DEMO_SUGGESTION_1_SUMMARY: &str =
    "低频段延音与贝斯基频重叠，适度衰减延音以提升低频紧致度";
pub const COPY_DEMO_SUGGESTION_2_TITLE: &str = "增强中低频军鼓起音";
pub const COPY_DEMO_SUGGESTION_2_SUMMARY: &str = "中低频段瞬态边缘偏软，提升瞬态冲击以突出节奏骨架";
pub const COPY_DEMO_SUGGESTION_3_TITLE: &str = "柔化中高频拨弦毛刺";
pub const COPY_DEMO_SUGGESTION_3_SUMMARY: &str =
    "中高频段窄带瞬态尖峰显著，轻微削减瞬态减轻听觉疲劳";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_RACK_SECTION_TITLE,
    COPY_CROSSOVER_TITLE,
    COPY_BAND_LOW,
    COPY_BAND_LOW_MID,
    COPY_BAND_HIGH_MID,
    COPY_BAND_HIGH,
    COPY_LABEL_TRANSIENT,
    COPY_LABEL_SUSTAIN,
    COPY_LABEL_SENSITIVITY,
    COPY_LABEL_TRANSIENT_METER,
    COPY_LABEL_SUSTAIN_METER,
    COPY_BTN_SOLO,
    COPY_BTN_MUTE,
    COPY_BTN_ACTIVE,
    COPY_BTN_BYPASSED,
    COPY_LISTEN_SECTION_TITLE,
    COPY_LISTEN_PROGRAM,
    COPY_LISTEN_RESONANCE_DELTA,
    COPY_LISTEN_TRANSIENT_DELTA,
    COPY_LISTEN_SUSTAIN_DELTA,
    COPY_LISTEN_SIDECHAIN,
    COPY_LISTEN_DELTA_SHORT,
    COPY_SIDECHAIN_FILTER_TITLE,
    COPY_SIDECHAIN_HPF,
    COPY_SIDECHAIN_LPF,
    COPY_AB_COMPARE_TITLE,
    COPY_AB_SLOT_A,
    COPY_AB_SLOT_B,
    COPY_BTN_COPY_A_TO_B,
    COPY_BTN_COPY_B_TO_A,
    COPY_BTN_AUTO_GAIN,
    COPY_BTN_SHAPER_ON,
    COPY_BTN_SHAPER_OFF,
    COPY_BTN_GLOBAL_BYPASS,
    COPY_BTN_GLOBAL_ACTIVE,
    COPY_SUGGESTIONS_TITLE,
    COPY_BTN_APPLY_SUGGESTION,
    COPY_BTN_UNDO_SUGGESTION,
    COPY_SUGGESTIONS_EMPTY,
    COPY_DEMO_SUGGESTION_1_TITLE,
    COPY_DEMO_SUGGESTION_1_SUMMARY,
    COPY_DEMO_SUGGESTION_2_TITLE,
    COPY_DEMO_SUGGESTION_2_SUMMARY,
    COPY_DEMO_SUGGESTION_3_TITLE,
    COPY_DEMO_SUGGESTION_3_SUMMARY,
];

#[must_use]
pub const fn listen_mode_label(mode_index: u8) -> &'static str {
    match mode_index {
        0 => COPY_LISTEN_PROGRAM,
        1 => COPY_LISTEN_RESONANCE_DELTA,
        2 => COPY_LISTEN_TRANSIENT_DELTA,
        3 => COPY_LISTEN_SUSTAIN_DELTA,
        _ => COPY_LISTEN_SIDECHAIN,
    }
}

#[must_use]
pub fn format_signed_db(value: f32, min_db: f32, max_db: f32) -> String {
    let clean = if value.is_finite() {
        value.clamp(min_db, max_db)
    } else {
        0.0
    };
    if clean.abs() < 0.05 {
        String::from("0.0 dB")
    } else if clean > 0.0 {
        format!("+{clean:.1} dB")
    } else {
        format!("{clean:.1} dB")
    }
}

#[must_use]
pub fn format_freq_hz(freq_hz: f32) -> String {
    let clamped = if freq_hz.is_finite() {
        freq_hz.clamp(20.0, 20_000.0)
    } else {
        1_000.0
    };
    if clamped >= 1_000.0 {
        format!("{:.1} kHz", clamped / 1_000.0)
    } else {
        format!("{:.0} Hz", clamped)
    }
}

#[must_use]
pub fn format_freq_range(low_hz: f32, high_hz: f32) -> String {
    format!("{} – {}", format_freq_hz(low_hz), format_freq_hz(high_hz))
}

#[must_use]
pub fn format_percent_norm(norm: f32) -> String {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{}%", (clamped * 100.0).round() as u32)
}

#[must_use]
pub fn format_clarity_badge(score_percent: u8) -> String {
    let clamped = score_percent.min(100);
    format!("清晰度 {clamped}%")
}

#[must_use]
pub fn format_auto_gain_badge(comp_db: f32) -> String {
    format!(
        "{COPY_BTN_AUTO_GAIN} {}",
        format_signed_db(comp_db, -12.0, 12.0)
    )
}

#[must_use]
pub fn format_confidence_badge(percent: u8) -> String {
    format!("置信度 {}%", percent.min(100))
}

#[must_use]
pub fn format_applied_summary(applied_count: usize, total_count: usize) -> String {
    format!("已应用 {applied_count}/{total_count}")
}

#[must_use]
pub fn format_crossover_marker(index: usize, freq_hz: f32) -> String {
    let label = match index {
        0 => "分频一",
        1 => "分频二",
        _ => "分频三",
    };
    format!("{label} {}", format_freq_hz(freq_hz))
}

#[must_use]
pub fn format_sidechain_hpf(freq_hz: f32) -> String {
    format!("{COPY_SIDECHAIN_HPF} {}", format_freq_hz(freq_hz))
}

#[must_use]
pub fn format_sidechain_lpf(freq_hz: f32) -> String {
    format!("{COPY_SIDECHAIN_LPF} {}", format_freq_hz(freq_hz))
}
