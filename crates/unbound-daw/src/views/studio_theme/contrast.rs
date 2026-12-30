use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContrastCheckCategory {
    BodyText,
    LargeReadout,
    UiComponentBorder,
    AccentText,
    TrackLabel,
    MeterIndicator,
    SemanticStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastCheckItem {
    pub slot_name: String,
    pub category: ContrastCheckCategory,
    pub foreground: Rgba8,
    pub background: Rgba8,
    pub ratio: f64,
    pub min_required: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastAuditReport {
    pub theme_id: StudioThemeId,
    pub checks: Vec<ContrastCheckItem>,
    pub min_observed_body_ratio: f64,
    pub min_observed_ui_ratio: f64,
}

impl ContrastAuditReport {
    pub fn all_passed(&self) -> bool {
        self.checks.iter().all(|item| item.passed)
    }

    pub fn failures(&self) -> Vec<&ContrastCheckItem> {
        self.checks.iter().filter(|item| !item.passed).collect()
    }
}

pub fn srgb_channel_to_linear(channel: u8) -> f64 {
    let normalized = f64::from(channel) / 255.0;
    if normalized <= 0.04045 {
        normalized / 12.92
    } else {
        ((normalized + 0.055) / 1.055).powf(2.4)
    }
}

pub fn composite_over(foreground: Rgba8, background: Rgba8) -> Rgba8 {
    if foreground.a == 255 {
        return foreground;
    }
    let alpha = f64::from(foreground.a) / 255.0;
    let inv = 1.0 - alpha;
    let blend = |fg: u8, bg: u8| -> u8 {
        (f64::from(fg) * alpha + f64::from(bg) * inv)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgba8::rgb(
        blend(foreground.r, background.r),
        blend(foreground.g, background.g),
        blend(foreground.b, background.b),
    )
}

pub fn relative_luminance(color: Rgba8) -> f64 {
    let r = srgb_channel_to_linear(color.r);
    let g = srgb_channel_to_linear(color.g);
    let b = srgb_channel_to_linear(color.b);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn contrast_ratio(foreground: Rgba8, background: Rgba8) -> f64 {
    let composited_fg = composite_over(foreground, background);
    let l_fg = relative_luminance(composited_fg);
    let l_bg = relative_luminance(background);
    let (lighter, darker) = if l_fg >= l_bg {
        (l_fg, l_bg)
    } else {
        (l_bg, l_fg)
    };
    (lighter + 0.05) / (darker + 0.05)
}

fn push_check(
    checks: &mut Vec<ContrastCheckItem>,
    slot_name: impl Into<String>,
    category: ContrastCheckCategory,
    foreground: Rgba8,
    background: Rgba8,
    min_required: f64,
) {
    let ratio = contrast_ratio(foreground, background);
    checks.push(ContrastCheckItem {
        slot_name: slot_name.into(),
        category,
        foreground,
        background,
        ratio,
        min_required,
        passed: ratio >= min_required,
    });
}

pub fn audit_palette(palette: &StudioThemePalette) -> ContrastAuditReport {
    let body_min = palette.id.min_body_contrast_ratio();
    let ui_min = palette.id.min_ui_contrast_ratio();
    let mut checks = Vec::with_capacity(40);

    let surfaces = [
        ("surface.base", palette.surface.base),
        ("surface.sunken", palette.surface.sunken),
        ("surface.raised", palette.surface.raised),
        ("surface.overlay", palette.surface.overlay),
    ];

    for (surface_name, bg) in surfaces {
        push_check(
            &mut checks,
            format!("text.primary/{surface_name}"),
            ContrastCheckCategory::BodyText,
            palette.text.primary,
            bg,
            body_min,
        );
        push_check(
            &mut checks,
            format!("text.secondary/{surface_name}"),
            ContrastCheckCategory::BodyText,
            palette.text.secondary,
            bg,
            body_min,
        );
    }

    push_check(
        &mut checks,
        "text.on_accent/accent.primary",
        ContrastCheckCategory::AccentText,
        palette.text.on_accent,
        palette.accent.primary,
        body_min,
    );
    push_check(
        &mut checks,
        "text.on_accent/accent.hover",
        ContrastCheckCategory::AccentText,
        palette.text.on_accent,
        palette.accent.hover,
        body_min,
    );
    push_check(
        &mut checks,
        "timeline.ruler_text/timeline.ruler_bg",
        ContrastCheckCategory::BodyText,
        palette.timeline.ruler_text,
        palette.timeline.ruler_bg,
        body_min,
    );
    push_check(
        &mut checks,
        "meter.scale_text/surface.raised",
        ContrastCheckCategory::BodyText,
        palette.meter.scale_text,
        palette.surface.raised,
        body_min,
    );

    push_check(
        &mut checks,
        "lcd.primary_digits/lcd.background",
        ContrastCheckCategory::LargeReadout,
        palette.lcd.primary_digits,
        palette.lcd.background,
        body_min,
    );
    push_check(
        &mut checks,
        "lcd.secondary_label/lcd.background",
        ContrastCheckCategory::LargeReadout,
        palette.lcd.secondary_label,
        palette.lcd.background,
        body_min,
    );

    push_check(
        &mut checks,
        "border.strong/surface.raised",
        ContrastCheckCategory::UiComponentBorder,
        palette.border.strong,
        palette.surface.raised,
        ui_min,
    );
    push_check(
        &mut checks,
        "border.focus_ring/surface.base",
        ContrastCheckCategory::UiComponentBorder,
        palette.border.focus_ring,
        palette.surface.base,
        ui_min,
    );
    push_check(
        &mut checks,
        "border.focus_ring/surface.raised",
        ContrastCheckCategory::UiComponentBorder,
        palette.border.focus_ring,
        palette.surface.raised,
        ui_min,
    );
    push_check(
        &mut checks,
        "timeline.playhead/surface.sunken",
        ContrastCheckCategory::UiComponentBorder,
        palette.timeline.playhead,
        palette.surface.sunken,
        ui_min,
    );
    push_check(
        &mut checks,
        "waveform.peak_stroke/surface.sunken",
        ContrastCheckCategory::UiComponentBorder,
        palette.waveform.peak_stroke,
        palette.surface.sunken,
        ui_min,
    );
    push_check(
        &mut checks,
        "waveform.envelope_line/surface.sunken",
        ContrastCheckCategory::UiComponentBorder,
        palette.waveform.envelope_line,
        palette.surface.sunken,
        ui_min,
    );

    push_check(
        &mut checks,
        "meter.green/meter.track_bg",
        ContrastCheckCategory::MeterIndicator,
        palette.meter.green,
        palette.meter.track_bg,
        ui_min,
    );
    push_check(
        &mut checks,
        "meter.amber/meter.track_bg",
        ContrastCheckCategory::MeterIndicator,
        palette.meter.amber,
        palette.meter.track_bg,
        ui_min,
    );
    push_check(
        &mut checks,
        "meter.red/meter.track_bg",
        ContrastCheckCategory::MeterIndicator,
        palette.meter.red,
        palette.meter.track_bg,
        ui_min,
    );
    push_check(
        &mut checks,
        "meter.peak_hold/meter.track_bg",
        ContrastCheckCategory::MeterIndicator,
        palette.meter.peak_hold,
        palette.meter.track_bg,
        ui_min,
    );

    for (idx, swatch) in palette.tracks.iter().enumerate() {
        push_check(
            &mut checks,
            format!("tracks[{idx}].label_on_fill/fill"),
            ContrastCheckCategory::TrackLabel,
            swatch.label_on_fill,
            swatch.fill,
            4.5,
        );
    }

    push_check(
        &mut checks,
        "status.success/surface.raised",
        ContrastCheckCategory::SemanticStatus,
        palette.status.success,
        palette.surface.raised,
        ui_min,
    );
    push_check(
        &mut checks,
        "status.warning/surface.raised",
        ContrastCheckCategory::SemanticStatus,
        palette.status.warning,
        palette.surface.raised,
        ui_min,
    );
    push_check(
        &mut checks,
        "status.error/surface.raised",
        ContrastCheckCategory::SemanticStatus,
        palette.status.error,
        palette.surface.raised,
        ui_min,
    );
    push_check(
        &mut checks,
        "status.collab_diff/surface.raised",
        ContrastCheckCategory::SemanticStatus,
        palette.status.collab_diff,
        palette.surface.raised,
        ui_min,
    );

    let min_observed_body_ratio = checks
        .iter()
        .filter(|c| {
            matches!(
                c.category,
                ContrastCheckCategory::BodyText | ContrastCheckCategory::AccentText
            )
        })
        .map(|c| c.ratio)
        .fold(f64::INFINITY, f64::min);

    let min_observed_ui_ratio = checks
        .iter()
        .filter(|c| {
            matches!(
                c.category,
                ContrastCheckCategory::UiComponentBorder
                    | ContrastCheckCategory::MeterIndicator
                    | ContrastCheckCategory::SemanticStatus
            )
        })
        .map(|c| c.ratio)
        .fold(f64::INFINITY, f64::min);

    ContrastAuditReport {
        theme_id: palette.id,
        checks,
        min_observed_body_ratio,
        min_observed_ui_ratio,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThemeTokenContrastReport {
    pub theme_id: DawThemeId,
    pub checks: Vec<ContrastCheckItem>,
    pub min_observed_primary_text_ratio: f64,
    pub min_observed_body_ratio: f64,
    pub min_observed_control_border_ratio: f64,
    pub min_observed_ui_ratio: f64,
}

impl ThemeTokenContrastReport {
    #[must_use]
    pub fn all_passed(&self) -> bool {
        self.checks.iter().all(|item| item.passed)
    }

    #[must_use]
    pub fn failures(&self) -> Vec<&ContrastCheckItem> {
        self.checks.iter().filter(|item| !item.passed).collect()
    }
}

#[must_use]
pub fn audit_theme_tokens(tokens: &StudioThemeTokens) -> ThemeTokenContrastReport {
    let body_min = tokens.id.min_body_contrast_ratio();
    let border_min = tokens.id.min_control_border_contrast_ratio();
    let ui_min = tokens.id.min_ui_contrast_ratio();
    let mut checks = Vec::with_capacity(56);

    let surfaces = [
        ("surface.canvas", tokens.surface.canvas),
        ("surface.panel", tokens.surface.panel),
        ("surface.card", tokens.surface.card),
        ("surface.overlay", tokens.surface.overlay),
    ];

    let mut min_primary_text = f64::INFINITY;
    for (surface_name, bg) in surfaces {
        let primary_ratio = contrast_ratio(tokens.text.primary, bg);
        if primary_ratio < min_primary_text {
            min_primary_text = primary_ratio;
        }
        push_check(
            &mut checks,
            format!("text.primary/{surface_name}"),
            ContrastCheckCategory::BodyText,
            tokens.text.primary,
            bg,
            body_min,
        );
        push_check(
            &mut checks,
            format!("text.secondary/{surface_name}"),
            ContrastCheckCategory::BodyText,
            tokens.text.secondary,
            bg,
            body_min,
        );
    }

    push_check(
        &mut checks,
        "text.on_accent/accent.primary",
        ContrastCheckCategory::AccentText,
        tokens.text.on_accent,
        tokens.accent.primary,
        body_min,
    );
    push_check(
        &mut checks,
        "text.on_accent/accent.hover",
        ContrastCheckCategory::AccentText,
        tokens.text.on_accent,
        tokens.accent.hover,
        body_min,
    );
    push_check(
        &mut checks,
        "timeline.ruler_text/timeline.ruler_bg",
        ContrastCheckCategory::BodyText,
        tokens.timeline.ruler_text,
        tokens.timeline.ruler_bg,
        body_min,
    );
    push_check(
        &mut checks,
        "acoustic_meter.scale_text/surface.panel",
        ContrastCheckCategory::BodyText,
        tokens.acoustic_meter.scale_text,
        tokens.surface.panel,
        body_min,
    );
    push_check(
        &mut checks,
        "lcd.primary_digits/lcd.background",
        ContrastCheckCategory::LargeReadout,
        tokens.lcd.primary_digits,
        tokens.lcd.background,
        body_min,
    );
    push_check(
        &mut checks,
        "lcd.secondary_label/lcd.background",
        ContrastCheckCategory::LargeReadout,
        tokens.lcd.secondary_label,
        tokens.lcd.background,
        body_min,
    );

    let mut min_control_border = f64::INFINITY;
    for (surface_name, bg) in [
        ("surface.canvas", tokens.surface.canvas),
        ("surface.panel", tokens.surface.panel),
        ("surface.card", tokens.surface.card),
    ] {
        let cb_ratio = contrast_ratio(tokens.border.control_border, bg);
        if cb_ratio < min_control_border {
            min_control_border = cb_ratio;
        }
        push_check(
            &mut checks,
            format!("border.control_border/{surface_name}"),
            ContrastCheckCategory::UiComponentBorder,
            tokens.border.control_border,
            bg,
            border_min,
        );
        push_check(
            &mut checks,
            format!("border.strong/{surface_name}"),
            ContrastCheckCategory::UiComponentBorder,
            tokens.border.strong,
            bg,
            border_min,
        );
        push_check(
            &mut checks,
            format!("border.focus_ring/{surface_name}"),
            ContrastCheckCategory::UiComponentBorder,
            tokens.border.focus_ring,
            bg,
            border_min,
        );
    }

    push_check(
        &mut checks,
        "timeline.playhead/surface.canvas",
        ContrastCheckCategory::UiComponentBorder,
        tokens.timeline.playhead,
        tokens.surface.canvas,
        ui_min,
    );
    push_check(
        &mut checks,
        "waveform.peak_stroke/surface.canvas",
        ContrastCheckCategory::UiComponentBorder,
        tokens.waveform.peak_stroke,
        tokens.surface.canvas,
        ui_min,
    );
    push_check(
        &mut checks,
        "waveform.envelope_line/surface.canvas",
        ContrastCheckCategory::UiComponentBorder,
        tokens.waveform.envelope_line,
        tokens.surface.canvas,
        ui_min,
    );

    push_check(
        &mut checks,
        "acoustic_meter.green/track_bg",
        ContrastCheckCategory::MeterIndicator,
        tokens.acoustic_meter.green,
        tokens.acoustic_meter.track_bg,
        ui_min,
    );
    push_check(
        &mut checks,
        "acoustic_meter.yellow/track_bg",
        ContrastCheckCategory::MeterIndicator,
        tokens.acoustic_meter.yellow,
        tokens.acoustic_meter.track_bg,
        ui_min,
    );
    push_check(
        &mut checks,
        "acoustic_meter.red/track_bg",
        ContrastCheckCategory::MeterIndicator,
        tokens.acoustic_meter.red,
        tokens.acoustic_meter.track_bg,
        ui_min,
    );
    push_check(
        &mut checks,
        "acoustic_meter.clip/track_bg",
        ContrastCheckCategory::MeterIndicator,
        tokens.acoustic_meter.clip,
        tokens.acoustic_meter.track_bg,
        ui_min,
    );
    push_check(
        &mut checks,
        "acoustic_meter.peak_hold/track_bg",
        ContrastCheckCategory::MeterIndicator,
        tokens.acoustic_meter.peak_hold,
        tokens.acoustic_meter.track_bg,
        ui_min,
    );

    for (idx, swatch) in tokens.tracks.iter().enumerate() {
        push_check(
            &mut checks,
            format!("tracks[{idx}].label_on_fill/fill"),
            ContrastCheckCategory::TrackLabel,
            swatch.label_on_fill,
            swatch.fill,
            body_min,
        );
    }

    push_check(
        &mut checks,
        "status.success/surface.card",
        ContrastCheckCategory::SemanticStatus,
        tokens.status.success,
        tokens.surface.card,
        ui_min,
    );
    push_check(
        &mut checks,
        "status.warning/surface.card",
        ContrastCheckCategory::SemanticStatus,
        tokens.status.warning,
        tokens.surface.card,
        ui_min,
    );
    push_check(
        &mut checks,
        "status.error/surface.card",
        ContrastCheckCategory::SemanticStatus,
        tokens.status.error,
        tokens.surface.card,
        ui_min,
    );
    push_check(
        &mut checks,
        "status.collab_diff/surface.card",
        ContrastCheckCategory::SemanticStatus,
        tokens.status.collab_diff,
        tokens.surface.card,
        ui_min,
    );

    let min_observed_body_ratio = checks
        .iter()
        .filter(|c| {
            matches!(
                c.category,
                ContrastCheckCategory::BodyText | ContrastCheckCategory::AccentText
            )
        })
        .map(|c| c.ratio)
        .fold(f64::INFINITY, f64::min);

    let min_observed_ui_ratio = checks
        .iter()
        .filter(|c| {
            matches!(
                c.category,
                ContrastCheckCategory::UiComponentBorder
                    | ContrastCheckCategory::MeterIndicator
                    | ContrastCheckCategory::SemanticStatus
            )
        })
        .map(|c| c.ratio)
        .fold(f64::INFINITY, f64::min);

    ThemeTokenContrastReport {
        theme_id: tokens.id,
        checks,
        min_observed_primary_text_ratio: min_primary_text,
        min_observed_body_ratio,
        min_observed_control_border_ratio: min_control_border,
        min_observed_ui_ratio,
    }
}
