use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_VIEW_TITLE: &str = "原声鼓舞台与串音工作室";
pub const COPY_VIEW_SUBTITLE: &str = "俯视舞台摆位 · 鼓面模态频谱 · 多麦串音热力矩阵";
pub const COPY_STAGE_TITLE: &str = "原声鼓舞台与麦克风摆位";
pub const COPY_MODAL_TITLE: &str = "鼓面模态频谱";
pub const COPY_STRIKE_TITLE: &str = "击打靶盘";
pub const COPY_BLEED_TITLE: &str = "串音热力矩阵";
pub const COPY_SNARE_SYMPATHY_LABEL: &str = "响弦交感";
pub const COPY_MASTER_OUT_LABEL: &str = "主输出电平";
pub const COPY_LEFT_SHORT: &str = "左";
pub const COPY_RIGHT_SHORT: &str = "右";
pub const COPY_CENTER_LABEL: &str = "中心";
pub const COPY_EDGE_LABEL: &str = "边缘";
pub const COPY_ACC_ROOT: &str = "原声鼓舞台主画布";
pub const COPY_ACC_CANVAS: &str = "原声鼓摆位频谱与串音画布";

pub const DRUM_PIECE_NAMES_ZH: [&str; 8] = [
    "底鼓",
    "军鼓",
    "踩镲",
    "高音通",
    "中音通",
    "落地通",
    "吊镲",
    "叮叮镲",
];

pub const DRUM_PIECE_SHORT_ZH: [&str; 8] = ["底", "军", "踩", "高", "中", "落", "吊", "叮"];

pub const MIC_HANDLE_NAMES_ZH: [&str; 4] = ["顶置左麦", "顶置右麦", "房间左麦", "房间右麦"];

pub const MIC_HANDLE_SHORT_ZH: [&str; 4] = ["顶左", "顶右", "房左", "房右"];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_STAGE_TITLE,
    COPY_MODAL_TITLE,
    COPY_STRIKE_TITLE,
    COPY_BLEED_TITLE,
    COPY_SNARE_SYMPATHY_LABEL,
    COPY_MASTER_OUT_LABEL,
    COPY_LEFT_SHORT,
    COPY_RIGHT_SHORT,
    COPY_CENTER_LABEL,
    COPY_EDGE_LABEL,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    "底鼓",
    "军鼓",
    "踩镲",
    "高音通",
    "中音通",
    "落地通",
    "吊镲",
    "叮叮镲",
    "底",
    "军",
    "踩",
    "高",
    "中",
    "落",
    "吊",
    "叮",
    "顶置左麦",
    "顶置右麦",
    "房间左麦",
    "房间右麦",
    "顶左",
    "顶右",
    "房左",
    "房右",
    "深色工作室",
    "明亮日间",
    "暖色模拟",
    "高对比度",
    "静音",
];

#[must_use]
pub const fn theme_name_zh(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => "深色工作室",
        DawThemeId::Light => "明亮日间",
        DawThemeId::WarmAnalog => "暖色模拟",
        DawThemeId::HighContrast => "高对比度",
    }
}

#[must_use]
pub fn format_delay_ms_zh(ms: f32) -> String {
    let safe = if ms.is_finite() {
        ms.clamp(0.0, 999.9)
    } else {
        0.0
    };
    format!("{safe:.1} 毫秒")
}

#[must_use]
pub fn format_freq_zh(hz: f32) -> String {
    if !hz.is_finite() || hz <= 0.0 {
        return "0 赫兹".to_string();
    }
    if hz >= 1000.0 {
        let khz = (hz / 1000.0).clamp(1.0, 99.9);
        format!("{khz:.1} 千赫")
    } else {
        let clamped = hz.clamp(0.0, 999.0);
        format!("{clamped:.0} 赫兹")
    }
}

#[must_use]
pub fn format_percent_zh(norm: f32) -> String {
    let safe = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{:.0}%", safe * 100.0)
}

#[must_use]
pub fn format_db_zh(norm: f32) -> String {
    if !norm.is_finite() || norm <= 0.0001 {
        return "静音".to_string();
    }
    let db = (20.0 * norm.clamp(0.0001, 2.0).log10()).clamp(-80.0, 6.0);
    format!("{db:.1} 分贝")
}
