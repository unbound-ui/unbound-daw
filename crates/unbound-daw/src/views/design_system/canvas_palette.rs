use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;

pub const EQ_SEMANTIC_CHANNEL_COUNT: usize = 6;
pub const MIN_GRID_CONTRAST_RATIO: f64 = 3.0;
pub const MIN_TEXT_CONTRAST_RATIO_STANDARD: f64 = 4.5;
pub const MIN_TEXT_CONTRAST_RATIO_HIGH_CONTRAST: f64 = 7.0;

#[derive(Debug, Clone, PartialEq)]
pub struct CanvasContrastCheck {
    pub slot_name: &'static str,
    pub foreground: Rgba8,
    pub background: Rgba8,
    pub observed_ratio: f64,
    pub required_ratio: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CanvasContrastReport {
    pub theme_id: StudioThemeId,
    pub checks: Vec<CanvasContrastCheck>,
}

impl CanvasContrastReport {
    pub fn all_passed(&self) -> bool {
        self.checks.iter().all(|c| c.passed)
    }

    pub fn failures(&self) -> Vec<&CanvasContrastCheck> {
        self.checks.iter().filter(|c| !c.passed).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasSemanticPalette {
    pub theme_id: StudioThemeId,
    pub canvas_bg: Rgba8,
    pub surface_base: Rgba8,
    pub surface_raised: Rgba8,
    pub surface_overlay: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub zero_db_reference: Rgba8,
    pub axis_text: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub playhead: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub automation_curve: Rgba8,
    pub automation_node: Rgba8,
    pub spectrum_fill: Rgba8,
    pub spectrum_stroke: Rgba8,
    pub eq_band_channels: [Rgba8; EQ_SEMANTIC_CHANNEL_COUNT],
    pub meter_track_bg: Rgba8,
    pub meter_segment_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_amber: Rgba8,
    pub meter_red: Rgba8,
    pub meter_peak_hold: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub status_collab_diff: Rgba8,
}

fn blend_rgba8(a: Rgba8, b: Rgba8, t: f64) -> Rgba8 {
    let clamped = t.clamp(0.0, 1.0);
    let inv = 1.0 - clamped;
    let lerp = |ca: u8, cb: u8| -> u8 {
        (f64::from(ca) * inv + f64::from(cb) * clamped)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgba8::new(lerp(a.r, b.r), lerp(a.g, b.g), lerp(a.b, b.b), a.a)
}

fn ensure_min_contrast(base: Rgba8, background: Rgba8, toward: Rgba8, min_ratio: f64) -> Rgba8 {
    if contrast_ratio(base, background) >= min_ratio {
        return base;
    }
    let mut low = 0.0_f64;
    let mut high = 1.0_f64;
    let mut best = toward.with_alpha(base.a);
    for _ in 0..16 {
        let mid = 0.5 * (low + high);
        let candidate = blend_rgba8(base, toward, mid);
        if contrast_ratio(candidate, background) >= min_ratio {
            best = candidate;
            high = mid;
        } else {
            low = mid;
        }
    }
    best
}

fn ensure_min_contrast_against_all(
    base: Rgba8,
    backgrounds: &[Rgba8],
    toward: Rgba8,
    min_ratio: f64,
) -> Rgba8 {
    let mut current = base;
    for &bg in backgrounds {
        current = ensure_min_contrast(current, bg, toward, min_ratio);
    }
    current
}

impl CanvasSemanticPalette {
    pub fn from_theme(theme_id: StudioThemeId) -> Self {
        let source = StudioThemePalette::for_theme(theme_id);
        let canvas_bg = source.surface.sunken;
        let text_min = match theme_id {
            StudioThemeId::DaylightHighContrast => MIN_TEXT_CONTRAST_RATIO_HIGH_CONTRAST,
            StudioThemeId::MidnightStudio | StudioThemeId::WarmAnalog => {
                MIN_TEXT_CONTRAST_RATIO_STANDARD
            }
        };
        let all_surfaces = [
            source.surface.sunken,
            source.surface.base,
            source.surface.raised,
            source.surface.overlay,
        ];
        let toward_text = source.text.primary;

        let grid_minor = ensure_min_contrast(
            source.timeline.grid_beat,
            canvas_bg,
            toward_text,
            MIN_GRID_CONTRAST_RATIO,
        );
        let grid_major = ensure_min_contrast(
            source.timeline.grid_bar,
            canvas_bg,
            toward_text,
            MIN_GRID_CONTRAST_RATIO + 0.5,
        );
        let zero_db_reference = ensure_min_contrast(
            source.border.strong,
            canvas_bg,
            toward_text,
            MIN_GRID_CONTRAST_RATIO + 1.2,
        );
        let axis_text =
            ensure_min_contrast(source.timeline.ruler_text, canvas_bg, toward_text, text_min);
        let text_primary = ensure_min_contrast_against_all(
            source.text.primary,
            &all_surfaces,
            toward_text,
            text_min,
        );
        let text_secondary = ensure_min_contrast_against_all(
            source.text.secondary,
            &all_surfaces,
            toward_text,
            text_min,
        );
        let text_disabled = ensure_min_contrast_against_all(
            source.text.disabled,
            &all_surfaces,
            toward_text,
            text_min,
        );
        let playhead = ensure_min_contrast(
            source.timeline.playhead,
            canvas_bg,
            toward_text,
            MIN_GRID_CONTRAST_RATIO,
        );
        let selection_border = ensure_min_contrast(
            source.accent.selection_border,
            canvas_bg,
            toward_text,
            MIN_GRID_CONTRAST_RATIO,
        );
        let automation_curve = ensure_min_contrast(
            source.waveform.envelope_line,
            canvas_bg,
            toward_text,
            MIN_GRID_CONTRAST_RATIO,
        );
        let automation_node = ensure_min_contrast(
            source.waveform.envelope_node,
            canvas_bg,
            toward_text,
            MIN_GRID_CONTRAST_RATIO,
        );
        let spectrum_stroke = ensure_min_contrast(
            source.waveform.peak_stroke,
            canvas_bg,
            toward_text,
            MIN_GRID_CONTRAST_RATIO,
        );

        let eq_band_channels = [
            ensure_min_contrast(
                source.tracks[0].border,
                canvas_bg,
                toward_text,
                MIN_GRID_CONTRAST_RATIO,
            ),
            ensure_min_contrast(
                source.tracks[1].border,
                canvas_bg,
                toward_text,
                MIN_GRID_CONTRAST_RATIO,
            ),
            ensure_min_contrast(
                source.tracks[2].border,
                canvas_bg,
                toward_text,
                MIN_GRID_CONTRAST_RATIO,
            ),
            ensure_min_contrast(
                source.tracks[3].border,
                canvas_bg,
                toward_text,
                MIN_GRID_CONTRAST_RATIO,
            ),
            ensure_min_contrast(
                source.tracks[4].border,
                canvas_bg,
                toward_text,
                MIN_GRID_CONTRAST_RATIO,
            ),
            ensure_min_contrast(
                source.tracks[5].border,
                canvas_bg,
                toward_text,
                MIN_GRID_CONTRAST_RATIO,
            ),
        ];

        let meter_green = ensure_min_contrast(
            source.meter.green,
            source.meter.track_bg,
            toward_text,
            MIN_GRID_CONTRAST_RATIO,
        );
        let meter_amber = ensure_min_contrast(
            source.meter.amber,
            source.meter.track_bg,
            toward_text,
            MIN_GRID_CONTRAST_RATIO,
        );
        let meter_red = ensure_min_contrast(
            source.meter.red,
            source.meter.track_bg,
            toward_text,
            MIN_GRID_CONTRAST_RATIO,
        );
        let meter_peak_hold = ensure_min_contrast(
            source.meter.peak_hold,
            source.meter.track_bg,
            toward_text,
            MIN_GRID_CONTRAST_RATIO,
        );

        Self {
            theme_id,
            canvas_bg,
            surface_base: source.surface.base,
            surface_raised: source.surface.raised,
            surface_overlay: source.surface.overlay,
            border_subtle: source.border.subtle,
            border_strong: source.border.strong,
            grid_major,
            grid_minor,
            zero_db_reference,
            axis_text,
            text_primary,
            text_secondary,
            text_disabled,
            playhead,
            selection_fill: source.accent.selection_fill.with_alpha(96),
            selection_border,
            automation_curve,
            automation_node,
            spectrum_fill: source.waveform.fill.with_alpha(72),
            spectrum_stroke,
            eq_band_channels,
            meter_track_bg: source.meter.track_bg,
            meter_segment_off: source.meter.segment_off,
            meter_green,
            meter_amber,
            meter_red,
            meter_peak_hold,
            status_success: source.status.success,
            status_warning: source.status.warning,
            status_error: source.status.error,
            status_collab_diff: source.status.collab_diff,
        }
    }

    pub fn from_theme_kind(theme_kind: ThemeKind) -> Self {
        let id = match theme_kind {
            ThemeKind::Dark | ThemeKind::HighContrast => StudioThemeId::MidnightStudio,
            ThemeKind::Light => StudioThemeId::DaylightHighContrast,
        };
        Self::from_theme(id)
    }

    pub const fn transparent() -> Draw2dColor {
        Draw2dColor::Token(Token::NONE)
    }

    pub const fn eq_channel(&self, band_index: usize) -> Rgba8 {
        self.eq_band_channels[band_index % EQ_SEMANTIC_CHANNEL_COUNT]
    }

    pub const fn eq_channel_draw2d(&self, band_index: usize) -> Draw2dColor {
        self.eq_channel(band_index).to_draw2d()
    }

    pub fn audit_contrast(&self) -> CanvasContrastReport {
        let text_min = match self.theme_id {
            StudioThemeId::DaylightHighContrast => MIN_TEXT_CONTRAST_RATIO_HIGH_CONTRAST,
            StudioThemeId::MidnightStudio | StudioThemeId::WarmAnalog => {
                MIN_TEXT_CONTRAST_RATIO_STANDARD
            }
        };
        let mut checks = Vec::with_capacity(24);
        let mut record = |slot_name: &'static str, fg: Rgba8, bg: Rgba8, required: f64| {
            let observed = contrast_ratio(fg, bg);
            checks.push(CanvasContrastCheck {
                slot_name,
                foreground: fg,
                background: bg,
                observed_ratio: observed,
                required_ratio: required,
                passed: observed >= required,
            });
        };

        record(
            "axis_text_on_canvas",
            self.axis_text,
            self.canvas_bg,
            text_min,
        );
        record(
            "text_primary_on_canvas",
            self.text_primary,
            self.canvas_bg,
            text_min,
        );
        record(
            "text_primary_on_raised",
            self.text_primary,
            self.surface_raised,
            text_min,
        );
        record(
            "text_secondary_on_canvas",
            self.text_secondary,
            self.canvas_bg,
            text_min,
        );
        record(
            "text_secondary_on_raised",
            self.text_secondary,
            self.surface_raised,
            text_min,
        );
        record(
            "text_disabled_on_raised",
            self.text_disabled,
            self.surface_raised,
            text_min,
        );
        record(
            "text_disabled_on_overlay",
            self.text_disabled,
            self.surface_overlay,
            text_min,
        );

        record(
            "grid_major_on_canvas",
            self.grid_major,
            self.canvas_bg,
            MIN_GRID_CONTRAST_RATIO,
        );
        record(
            "grid_minor_on_canvas",
            self.grid_minor,
            self.canvas_bg,
            MIN_GRID_CONTRAST_RATIO,
        );
        record(
            "zero_db_reference_on_canvas",
            self.zero_db_reference,
            self.canvas_bg,
            MIN_GRID_CONTRAST_RATIO,
        );
        record(
            "playhead_on_canvas",
            self.playhead,
            self.canvas_bg,
            MIN_GRID_CONTRAST_RATIO,
        );
        record(
            "selection_border_on_canvas",
            self.selection_border,
            self.canvas_bg,
            MIN_GRID_CONTRAST_RATIO,
        );
        record(
            "automation_curve_on_canvas",
            self.automation_curve,
            self.canvas_bg,
            MIN_GRID_CONTRAST_RATIO,
        );
        record(
            "automation_node_on_canvas",
            self.automation_node,
            self.canvas_bg,
            MIN_GRID_CONTRAST_RATIO,
        );
        record(
            "spectrum_stroke_on_canvas",
            self.spectrum_stroke,
            self.canvas_bg,
            MIN_GRID_CONTRAST_RATIO,
        );

        let eq_slot_names = [
            "eq_channel_0_on_canvas",
            "eq_channel_1_on_canvas",
            "eq_channel_2_on_canvas",
            "eq_channel_3_on_canvas",
            "eq_channel_4_on_canvas",
            "eq_channel_5_on_canvas",
        ];
        for (idx, slot) in eq_slot_names.into_iter().enumerate() {
            record(
                slot,
                self.eq_band_channels[idx],
                self.canvas_bg,
                MIN_GRID_CONTRAST_RATIO,
            );
        }

        record(
            "meter_peak_hold_on_track",
            self.meter_peak_hold,
            self.meter_track_bg,
            MIN_GRID_CONTRAST_RATIO,
        );

        CanvasContrastReport {
            theme_id: self.theme_id,
            checks,
        }
    }
}
