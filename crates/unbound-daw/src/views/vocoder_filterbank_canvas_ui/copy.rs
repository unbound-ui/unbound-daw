use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_ACC_ROOT: &str = "声码滤波组与声道分析主画布";
pub const COPY_ACC_CANVAS: &str = "三十二段声码频谱、共振峰映射矩阵与声道包络交互画布";
pub const COPY_VIEW_TITLE: &str = "声码滤波组与声道分析";
pub const COPY_VIEW_SUBTITLE: &str =
    "调制载波三层叠绘 · 增益雕刻 · 共振峰映射 · 声道包络与齿音监测";
pub const COPY_FOOTER_HINT: &str =
    "点击频段选中并拖动增益点 · 拖拽共振峰矩阵中心偏移声道 · 点击频段冻结锁存包络";

pub const COPY_SECTION_SPECTRUM_TITLE: &str = "三十二段调制 / 载波 / 合成叠绘频谱与增益雕刻";
pub const COPY_SECTION_FORMANT_MAP_TITLE: &str = "共振峰频段映射矩阵";
pub const COPY_SECTION_TRACT_TITLE: &str = "声道共振峰包络";
pub const COPY_SECTION_SIBILANCE_TITLE: &str = "齿音清晰度";

pub const COPY_LEGEND_MODULATOR: &str = "调制底柱";
pub const COPY_LEGEND_OUTPUT: &str = "合成输出";
pub const COPY_LEGEND_CARRIER: &str = "载波顶标";
pub const COPY_LEGEND_GAIN_CURVE: &str = "增益雕刻";

pub const COPY_BTN_FREEZE_ON: &str = "频段冻结：已锁存";
pub const COPY_BTN_FREEZE_OFF: &str = "频段冻结";
pub const COPY_BTN_SOLO: &str = "独奏";
pub const COPY_BTN_MUTE: &str = "静音";

pub const COPY_AXIS_INPUT_BAND: &str = "输入频段";
pub const COPY_AXIS_OUTPUT_BAND: &str = "输出频段";
pub const COPY_REF_DIAGONAL: &str = "直通参考";
pub const COPY_MAPPING_CURVE: &str = "偏移映射";

pub const COPY_FORMANT_NAMES: [&str; 4] = ["第一共振峰", "第二共振峰", "第三共振峰", "第四共振峰"];

pub const COPY_FREQ_TICKS: [&str; 6] = ["80Hz", "200Hz", "500Hz", "1.2kHz", "3.2kHz", "8kHz"];
pub const COPY_DB_TICKS: [&str; 5] = ["0dB", "-15dB", "-30dB", "-45dB", "-60dB"];
pub const COPY_TRACT_FREQ_TICKS: [&str; 4] = ["200Hz", "1kHz", "3kHz", "6kHz"];
pub const COPY_MAP_AXIS_TICKS: [&str; 4] = ["1", "11", "22", "32"];

pub const COPY_THEME_DARK: &str = "深色工作室";
pub const COPY_THEME_LIGHT: &str = "明亮工作室";
pub const COPY_THEME_WARM: &str = "暖色模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度";

pub const UI_COPY_CATALOG: [&str; 22] = [
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_SECTION_SPECTRUM_TITLE,
    COPY_SECTION_FORMANT_MAP_TITLE,
    COPY_SECTION_TRACT_TITLE,
    COPY_SECTION_SIBILANCE_TITLE,
    COPY_LEGEND_MODULATOR,
    COPY_LEGEND_OUTPUT,
    COPY_LEGEND_CARRIER,
    COPY_LEGEND_GAIN_CURVE,
    COPY_BTN_FREEZE_ON,
    COPY_BTN_FREEZE_OFF,
    COPY_BTN_SOLO,
    COPY_BTN_MUTE,
    COPY_AXIS_INPUT_BAND,
    COPY_AXIS_OUTPUT_BAND,
    COPY_REF_DIAGONAL,
    COPY_MAPPING_CURVE,
    COPY_THEME_DARK,
];

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

#[must_use]
pub fn format_freq_hz_zh(hz: f32) -> String {
    let clamped = if hz.is_finite() {
        hz.clamp(20.0, 20_000.0)
    } else {
        1_000.0
    };
    if clamped >= 1_000.0 {
        format!("{:.2}kHz", clamped / 1_000.0)
    } else {
        format!("{:.0}Hz", clamped)
    }
}

#[must_use]
pub fn format_gain_db_zh(db: f32) -> String {
    let v = if db.is_finite() { db } else { 0.0 };
    if v >= 0.0 {
        format!("+{v:.1}dB")
    } else {
        format!("{v:.1}dB")
    }
}

#[must_use]
pub fn format_selected_band_readout_zh(
    band_index: u8,
    center_hz: f32,
    gain_db: f32,
    mute: bool,
    solo: bool,
) -> String {
    let status = if mute {
        " · 已静音"
    } else if solo {
        " · 独奏中"
    } else {
        ""
    };
    format!(
        "第{}段 · {} · 增益 {}{}",
        usize::from(band_index) + 1,
        format_freq_hz_zh(center_hz),
        format_gain_db_zh(gain_db),
        status,
    )
}

#[must_use]
pub fn format_formant_shift_zh(semitones: f32, bandwidth_scale: f32) -> String {
    let st = if semitones.is_finite() {
        semitones
    } else {
        0.0
    };
    let bw = if bandwidth_scale.is_finite() {
        bandwidth_scale
    } else {
        1.0
    };
    let sign = if st >= 0.0 { "+" } else { "" };
    format!("偏移 {sign}{st:.1} 半音 · 带宽 {bw:.2}倍")
}

#[must_use]
pub fn format_formant_peak_zh(index: usize, hz: f32) -> String {
    let name = COPY_FORMANT_NAMES[index.min(COPY_FORMANT_NAMES.len() - 1)];
    format!("{name} {}", format_freq_hz_zh(hz))
}

#[must_use]
pub fn format_sibilance_pct_zh(activity: f32) -> String {
    let pct = if activity.is_finite() {
        activity.clamp(0.0, 1.0) * 100.0
    } else {
        0.0
    };
    format!("{pct:.0}%")
}

#[must_use]
pub fn format_footer_summary_zh(
    active_bands: usize,
    selected_band: u8,
    freeze_enabled: bool,
    formant_shift_semitones: f32,
) -> String {
    let freeze_text = if freeze_enabled {
        "已锁存"
    } else {
        "实时"
    };
    let st = if formant_shift_semitones.is_finite() {
        formant_shift_semitones
    } else {
        0.0
    };
    let sign = if st >= 0.0 { "+" } else { "" };
    format!(
        "启用 {active_bands} 段 · 当前第{}段 · 包络{freeze_text} · 偏移 {sign}{st:.1} 半音",
        usize::from(selected_band) + 1
    )
}
