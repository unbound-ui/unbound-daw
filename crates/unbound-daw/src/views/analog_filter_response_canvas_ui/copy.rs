use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_VIEW_TITLE: &str = "模拟滤波器组频响与律动调制主画布";
pub const COPY_VIEW_SUBTITLE: &str =
    "四路交互式复合频响雕刻 · 十六步律动滤波音序 · 实时调制示波与五元音形态坐标";
pub const COPY_ACC_ROOT: &str = "模拟滤波器组频响与律动调制主画布根容器";
pub const COPY_ACC_CANVAS: &str = "模拟滤波器组交互式矢量频响与调制示波画布";
pub const COPY_FOOTER_HINT: &str =
    "拖拽节点调节截止与共振 · 点击步进条编辑律动 · 拖动元音坐标连续变形";

pub const COPY_RESPONSE_TITLE: &str = "四路复合频率响应画布";
pub const COPY_RESPONSE_LEGEND_TOTAL: &str = "合成总频响";
pub const COPY_RESPONSE_LEGEND_MOD: &str = "实时调制偏移";

pub const COPY_STEP_SEQ_TITLE: &str = "十六步律动滤波编辑条";
pub const COPY_STEP_SEQ_STATUS_ON: &str = "律动步进：已开启";
pub const COPY_STEP_SEQ_STATUS_OFF: &str = "律动步进：已旁通";
pub const COPY_STEP_ZERO_LABEL: &str = "零位";
pub const COPY_STEP_POS_LABEL: &str = "正百";
pub const COPY_STEP_NEG_LABEL: &str = "负百";

pub const COPY_MOD_SCOPE_TITLE: &str = "实时调制示波与五元音形态";
pub const COPY_VOWEL_AXIS_TITLE: &str = "五元音形态坐标";
pub const COPY_METER_SECTION_TITLE: &str = "立体声输入输出峰值";
pub const COPY_METER_IN_L: &str = "入左";
pub const COPY_METER_IN_R: &str = "入右";
pub const COPY_METER_OUT_L: &str = "出左";
pub const COPY_METER_OUT_R: &str = "出右";

pub const COPY_NODE_NAMES: [&str; 4] = ["节点一", "节点二", "节点三", "节点四"];
pub const COPY_NODE_BADGES: [&str; 4] = ["1", "2", "3", "4"];
pub const COPY_VOWEL_LABELS: [&str; 5] = ["啊", "呃", "衣", "喔", "乌"];

pub const COPY_FREQ_TICKS: [&str; 9] = [
    "20 赫兹",
    "50 赫兹",
    "100 赫兹",
    "200 赫兹",
    "500 赫兹",
    "1 千赫",
    "2 千赫",
    "5 千赫",
    "20 千赫",
];

pub const COPY_DB_TICKS: [&str; 5] = ["+24 分贝", "+12 分贝", "0 分贝", "-12 分贝", "-24 分贝"];

pub const COPY_STEP_NUMBERS: [&str; 16] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_FOOTER_HINT,
    COPY_RESPONSE_TITLE,
    COPY_RESPONSE_LEGEND_TOTAL,
    COPY_RESPONSE_LEGEND_MOD,
    COPY_STEP_SEQ_TITLE,
    COPY_STEP_SEQ_STATUS_ON,
    COPY_STEP_SEQ_STATUS_OFF,
    COPY_STEP_ZERO_LABEL,
    COPY_STEP_POS_LABEL,
    COPY_STEP_NEG_LABEL,
    COPY_MOD_SCOPE_TITLE,
    COPY_VOWEL_AXIS_TITLE,
    COPY_METER_SECTION_TITLE,
    COPY_METER_IN_L,
    COPY_METER_IN_R,
    COPY_METER_OUT_L,
    COPY_METER_OUT_R,
];

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "暗夜工作室",
        DawThemeId::Light => "日光工作室",
        DawThemeId::WarmAnalog => "暖色模拟",
        DawThemeId::HighContrast => "高对比度",
    }
}

#[must_use]
pub const fn node_name_zh(index: usize) -> &'static str {
    COPY_NODE_NAMES[index % 4]
}

#[must_use]
pub const fn node_badge_zh(index: usize) -> &'static str {
    COPY_NODE_BADGES[index % 4]
}

#[must_use]
pub fn format_freq_hz_zh(hz: f32) -> String {
    let clamped = if hz.is_finite() {
        hz.clamp(20.0, 20_000.0)
    } else {
        1_000.0
    };
    if clamped >= 1_000.0 {
        format!("{:.2} 千赫", clamped / 1_000.0)
    } else {
        format!("{:.0} 赫兹", clamped)
    }
}

#[must_use]
pub fn format_resonance_pct_zh(resonance: f32) -> String {
    let clamped = if resonance.is_finite() {
        resonance.clamp(0.0, 0.99)
    } else {
        0.0
    };
    format!("{:.0}%", clamped * 100.0)
}

#[must_use]
pub fn format_node_readout_zh(index: usize, cutoff_hz: f32, resonance: f32) -> String {
    format!(
        "{} · {} · 共振 {}",
        node_name_zh(index),
        format_freq_hz_zh(cutoff_hz),
        format_resonance_pct_zh(resonance),
    )
}

#[must_use]
pub fn format_mod_telemetry_zh(envelope_level: f32, lfo_value: f32) -> String {
    let env_pct = if envelope_level.is_finite() {
        envelope_level.clamp(0.0, 1.0) * 100.0
    } else {
        0.0
    };
    let osc_pct = if lfo_value.is_finite() {
        lfo_value.clamp(-1.0, 1.0) * 100.0
    } else {
        0.0
    };
    format!("包络 {:.0}% · 振荡 {:+.0}%", env_pct, osc_pct)
}

#[must_use]
pub fn format_vowel_readout_zh(vowel_morph: f32) -> String {
    let clamped = if vowel_morph.is_finite() {
        vowel_morph.clamp(0.0, 4.0)
    } else {
        0.0
    };
    let nearest = clamped.round() as usize;
    let label = COPY_VOWEL_LABELS[nearest.min(4)];
    format!("当前元音：{}（{:.2}）", label, clamped)
}

#[must_use]
pub fn format_footer_summary_zh(
    selected_node: usize,
    cutoff_hz: f32,
    resonance: f32,
    active_step: usize,
) -> String {
    format!(
        "当前：{} {} 共振{} · 走带第 {} 步",
        node_name_zh(selected_node),
        format_freq_hz_zh(cutoff_hz),
        format_resonance_pct_zh(resonance),
        active_step + 1,
    )
}
