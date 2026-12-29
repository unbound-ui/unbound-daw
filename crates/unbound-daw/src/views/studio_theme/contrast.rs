use crate::views::studio_theme::palette::{RgbaColor, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;

pub const MIN_BODY_TEXT_CONTRAST: f64 = 4.5;
pub const MIN_HIGH_CONTRAST_BODY_TEXT: f64 = 7.0;
pub const MIN_LARGE_OR_STROKE_CONTRAST: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContrastRequirement {
    BodyText,
    HighContrastBodyText,
    LargeReadoutOrStroke,
}

impl ContrastRequirement {
    pub const fn min_ratio(self) -> f64 {
        match self {
            Self::BodyText => MIN_BODY_TEXT_CONTRAST,
            Self::HighContrastBodyText => MIN_HIGH_CONTRAST_BODY_TEXT,
            Self::LargeReadoutOrStroke => MIN_LARGE_OR_STROKE_CONTRAST,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastCheckEntry {
    pub pair_name: &'static str,
    pub requirement: ContrastRequirement,
    pub ratio: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastCheckReport {
    pub theme_id: StudioThemeId,
    pub entries: Vec<ContrastCheckEntry>,
    pub min_body_ratio: f64,
    pub min_large_or_stroke_ratio: f64,
    pub all_passed: bool,
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let normalized = f64::from(channel) / 255.0;
    if normalized <= 0.04045 {
        normalized / 12.92
    } else {
        ((normalized + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance(color: RgbaColor) -> f64 {
    let r = srgb_channel_to_linear(color.r);
    let g = srgb_channel_to_linear(color.g);
    let b = srgb_channel_to_linear(color.b);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn contrast_ratio(fg: RgbaColor, bg: RgbaColor) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (lighter + 0.05) / (darker + 0.05)
}

pub fn audit_palette_contrast(
    theme_id: StudioThemeId,
    palette: &StudioThemePalette,
) -> ContrastCheckReport {
    let body_req = if theme_id.is_high_contrast() {
        ContrastRequirement::HighContrastBodyText
    } else {
        ContrastRequirement::BodyText
    };

    let pairs: [(&'static str, RgbaColor, RgbaColor, ContrastRequirement); 22] = [
        ("text.primary/surface.base", palette.text.primary, palette.surface.base, body_req),
        ("text.primary/surface.sunken", palette.text.primary, palette.surface.sunken, body_req),
        ("text.primary/surface.raised", palette.text.primary, palette.surface.raised, body_req),
        ("text.primary/surface.overlay", palette.text.primary, palette.surface.overlay, body_req),
        ("text.secondary/surface.base", palette.text.secondary, palette.surface.base, body_req),
        ("text.secondary/surface.sunken", palette.text.secondary, palette.surface.sunken, body_req),
        ("text.secondary/surface.raised", palette.text.secondary, palette.surface.raised, body_req),
        ("text.secondary/surface.overlay", palette.text.secondary, palette.surface.overlay, body_req),
        ("text.on_accent/accent.primary", palette.text.on_accent, palette.accent_primary, body_req),
        (
            "lcd.readout_primary/lcd.panel_bg",
            palette.lcd.readout_primary,
            palette.lcd.panel_bg,
            body_req,
        ),
        (
            "lcd.readout_secondary/lcd.panel_bg",
            palette.lcd.readout_secondary,
            palette.lcd.panel_bg,
            body_req,
        ),
        (
            "border.subtle/surface.base",
            palette.border.subtle,
            palette.surface.base,
            ContrastRequirement::LargeReadoutOrStroke,
        ),
        (
            "border.strong/surface.overlay",
            palette.border.strong,
            palette.surface.overlay,
            ContrastRequirement::LargeReadoutOrStroke,
        ),
        (
            "border.focus_ring/surface.overlay",
            palette.border.focus_ring,
            palette.surface.overlay,
            ContrastRequirement::LargeReadoutOrStroke,
        ),
        (
            "timeline.playhead/surface.sunken",
            palette.timeline.playhead,
            palette.surface.sunken,
            ContrastRequirement::LargeReadoutOrStroke,
        ),
        (
            "meter.led_green/surface.sunken",
            palette.meter.led_green,
            palette.surface.sunken,
            ContrastRequirement::LargeReadoutOrStroke,
        ),
        (
            "meter.led_amber/surface.sunken",
            palette.meter.led_amber,
            palette.surface.sunken,
            ContrastRequirement::LargeReadoutOrStroke,
        ),
        (
            "meter.led_red/surface.sunken",
            palette.meter.led_red,
            palette.surface.sunken,
            ContrastRequirement::LargeReadoutOrStroke,
        ),
        (
            "status.success/surface.raised",
            palette.status.success,
            palette.surface.raised,
            ContrastRequirement::LargeReadoutOrStroke,
        ),
        (
            "status.warning/surface.raised",
            palette.status.warning,
            palette.surface.raised,
            ContrastRequirement::LargeReadoutOrStroke,
        ),
        (
            "status.error/surface.raised",
            palette.status.error,
            palette.surface.raised,
            ContrastRequirement::LargeReadoutOrStroke,
        ),
        (
            "status.collab_diff/surface.raised",
            palette.status.collab_diff,
            palette.surface.raised,
            ContrastRequirement::LargeReadoutOrStroke,
        ),
    ];

    let mut entries = Vec::with_capacity(pairs.len());
    let mut min_body_ratio = f64::INFINITY;
    let mut min_large_or_stroke_ratio = f64::INFINITY;
    let mut all_passed = true;

    for (pair_name, fg, bg, requirement) in pairs {
        let ratio = contrast_ratio(fg, bg);
        let passed = ratio >= requirement.min_ratio();
        if !passed {
            all_passed = false;
        }
        match requirement {
            ContrastRequirement::BodyText | ContrastRequirement::HighContrastBodyText => {
                if ratio < min_body_ratio {
                    min_body_ratio = ratio;
                }
            }
            ContrastRequirement::LargeReadoutOrStroke => {
                if ratio < min_large_or_stroke_ratio {
                    min_large_or_stroke_ratio = ratio;
                }
            }
        }
        entries.push(ContrastCheckEntry {
            pair_name,
            requirement,
            ratio,
            passed,
        });
    }

    ContrastCheckReport {
        theme_id,
        entries,
        min_body_ratio,
        min_large_or_stroke_ratio,
        all_passed,
    }
}
