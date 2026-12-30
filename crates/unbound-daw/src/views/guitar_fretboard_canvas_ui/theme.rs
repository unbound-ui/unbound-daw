use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuitarFretboardStyle {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub header_bg: Rgba8,
    pub board_bg: Rgba8,
    pub board_edge: Rgba8,
    pub nut_fill: Rgba8,
    pub nut_border: Rgba8,
    pub fret_wire: Rgba8,
    pub fret_wire_octave: Rgba8,
    pub inlay_dot: Rgba8,
    pub string_treble: Rgba8,
    pub string_bass: Rgba8,
    pub capo_fill: Rgba8,
    pub capo_border: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub root_fill: Rgba8,
    pub root_ring: Rgba8,
    pub chord_fill: Rgba8,
    pub chord_border: Rgba8,
    pub heat_low: Rgba8,
    pub heat_mid: Rgba8,
    pub heat_high: Rgba8,
    pub audition_fill: Rgba8,
    pub audition_ripple: Rgba8,
    pub hover_ring: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub slider_track: Rgba8,
    pub slider_fill: Rgba8,
}

impl GuitarFretboardStyle {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let legacy = StudioThemePalette::for_theme(tokens.id.to_legacy_studio_theme_id());
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            header_bg: tokens.surface.panel,
            board_bg: tokens.surface.card,
            board_edge: tokens.border.strong,
            nut_fill: tokens.surface.overlay,
            nut_border: tokens.border.strong,
            fret_wire: tokens.timeline.grid_beat,
            fret_wire_octave: tokens.timeline.grid_bar,
            inlay_dot: tokens.border.strong,
            string_treble: tokens.text.secondary,
            string_bass: tokens.text.primary,
            capo_fill: tokens.status.warning,
            capo_border: tokens.border.strong,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            root_fill: tokens.accent.primary,
            root_ring: tokens.border.focus_ring,
            chord_fill: tokens.tracks[3].accent_bar,
            chord_border: tokens.border.strong,
            heat_low: tokens.acoustic_meter.green,
            heat_mid: tokens.acoustic_meter.yellow,
            heat_high: tokens.acoustic_meter.red,
            audition_fill: tokens.timeline.playhead,
            audition_ripple: legacy.status.collab_diff,
            hover_ring: tokens.border.focus_ring,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            slider_track: tokens.acoustic_meter.track_bg,
            slider_fill: tokens.accent.primary,
        }
    }

    #[must_use]
    pub const fn from_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn from_studio_theme(theme_id: StudioThemeId) -> Self {
        Self::from_theme(DawThemeId::from_studio_theme_id(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub fn heatmap_color(&self, weight: f32) -> Rgba8 {
        let clamped = if weight.is_finite() {
            weight.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if clamped < 0.5 {
            blend_rgba8(self.heat_low, self.heat_mid, clamped * 2.0)
        } else {
            blend_rgba8(self.heat_mid, self.heat_high, (clamped - 0.5) * 2.0)
        }
    }

    #[must_use]
    pub fn string_color(&self, string_index: usize, string_count: usize) -> Rgba8 {
        let denom = string_count.saturating_sub(1).max(1) as f32;
        let t = (string_index as f32 / denom).clamp(0.0, 1.0);
        blend_rgba8(self.string_treble, self.string_bass, t)
    }

    #[must_use]
    pub fn readable_text_on(&self, background: Rgba8) -> Rgba8 {
        let candidates = [self.text_on_accent, self.text_primary, self.canvas_bg];
        let mut best = self.text_primary;
        let mut best_ratio = contrast_ratio(best, background);
        for candidate in candidates {
            let ratio = contrast_ratio(candidate, background);
            if ratio > best_ratio {
                best = candidate;
                best_ratio = ratio;
            }
        }
        best
    }
}

#[must_use]
pub fn blend_rgba8(a: Rgba8, b: Rgba8, t: f32) -> Rgba8 {
    let k = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let inv = 1.0 - k;
    let r = (f32::from(a.r) * inv + f32::from(b.r) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    let g = (f32::from(a.g) * inv + f32::from(b.g) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    let bl = (f32::from(a.b) * inv + f32::from(b.b) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    let al = (f32::from(a.a) * inv + f32::from(b.a) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    Rgba8::new(r, g, bl, al)
}
