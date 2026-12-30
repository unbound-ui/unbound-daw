use crate::views::render_hidpi_snap::scale::HiDpiPreset;

pub const COPY_PANEL_TITLE: &str = "高分屏像素对齐预览";
pub const COPY_PANEL_SUBTITLE: &str = "标尺刻度、细线网格与文字基线精确对齐";
pub const COPY_SCALE_LABEL: &str = "缩放倍率";
pub const COPY_STATUS_ALL_PASS: &str = "五档缩放全部对齐";
pub const COPY_STATUS_DRIFT_FOUND: &str = "检测到像素偏移";
pub const COPY_SECTION_GRID: &str = "细线与矩形网格对齐";
pub const COPY_SECTION_BASELINE: &str = "标尺与电平文字基线对齐";
pub const COPY_SECTION_PAN_STABILITY: &str = "连续平移无闪烁验证";
pub const COPY_PRESET_100: &str = "标准 100%";
pub const COPY_PRESET_125: &str = "精细 125%";
pub const COPY_PRESET_150: &str = "清晰 150%";
pub const COPY_PRESET_200: &str = "超清 200%";
pub const COPY_PRESET_300: &str = "极清 300%";
pub const COPY_A11Y_PANEL_GROUP: &str = "高分屏像素对齐与文字基线预览面板";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_SCALE_LABEL,
    COPY_STATUS_ALL_PASS,
    COPY_STATUS_DRIFT_FOUND,
    COPY_SECTION_GRID,
    COPY_SECTION_BASELINE,
    COPY_SECTION_PAN_STABILITY,
    COPY_PRESET_100,
    COPY_PRESET_125,
    COPY_PRESET_150,
    COPY_PRESET_200,
    COPY_PRESET_300,
    COPY_A11Y_PANEL_GROUP,
];

#[must_use]
pub const fn preset_display_label(preset: HiDpiPreset) -> &'static str {
    match preset {
        HiDpiPreset::Scale100 => COPY_PRESET_100,
        HiDpiPreset::Scale125 => COPY_PRESET_125,
        HiDpiPreset::Scale150 => COPY_PRESET_150,
        HiDpiPreset::Scale200 => COPY_PRESET_200,
        HiDpiPreset::Scale300 => COPY_PRESET_300,
    }
}

#[must_use]
pub fn format_scale_badge(scale_percent: u16) -> String {
    format!("{COPY_SCALE_LABEL} {scale_percent}%")
}

#[must_use]
pub fn format_audit_summary(is_clean: bool, checked_count: usize) -> String {
    if is_clean {
        format!("{COPY_STATUS_ALL_PASS} · 已核验 {checked_count} 项")
    } else {
        format!("{COPY_STATUS_DRIFT_FOUND} · 已核验 {checked_count} 项")
    }
}
