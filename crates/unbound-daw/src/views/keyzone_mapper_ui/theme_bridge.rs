use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::{audit_theme_tokens, contrast_ratio};
use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const ROUND_ROBIN_COLOR_SLOTS: usize = 6;

#[must_use]
pub fn blend_rgba8(a: Rgba8, b: Rgba8, t: f32) -> Rgba8 {
    let clamped = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let inv = 1.0 - clamped;
    let mix = |c0: u8, c1: u8| -> u8 {
        (f32::from(c0) * inv + f32::from(c1) * clamped)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgba8::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoundRobinSwatch {
    pub fill: Rgba8,
    pub border: Rgba8,
    pub label: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyzoneMapperThemeBridge {
    pub theme_id: DawThemeId,
    pub panel_bg: Rgba8,
    pub toolbar_bg: Rgba8,
    pub matrix_bg: Rgba8,
    pub grid_minor: Rgba8,
    pub grid_octave: Rgba8,
    pub grid_velocity: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub control_bg: Rgba8,
    pub control_active_bg: Rgba8,
    pub control_border: Rgba8,
    pub status_ok: Rgba8,
    pub status_warn: Rgba8,
    pub status_error: Rgba8,
    pub zone_selected_border: Rgba8,
    pub zone_active_fill: Rgba8,
    pub zone_release_border: Rgba8,
    pub zone_root_marker: Rgba8,
    pub white_key_bg: Rgba8,
    pub white_key_border: Rgba8,
    pub black_key_bg: Rgba8,
    pub black_key_border: Rgba8,
    pub key_active_bg: Rgba8,
    pub key_keyswitch_band: Rgba8,
    pub key_keyswitch_border: Rgba8,
    pub key_root_dot: Rgba8,
    pub rr_swatches: [RoundRobinSwatch; ROUND_ROBIN_COLOR_SLOTS],
}

impl KeyzoneMapperThemeBridge {
    #[must_use]
    pub fn from_theme_id(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self::from_tokens(tokens)
    }

    #[must_use]
    pub fn from_theme_kind(kind: ThemeKind) -> Self {
        Self::from_theme_id(DawThemeId::from_theme_kind(kind))
    }

    #[must_use]
    pub fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let palette: StudioThemePalette = tokens.to_studio_palette();
        let matrix_bg = blend_rgba8(tokens.surface.canvas, palette.surface.sunken, 0.55);
        let grid_minor = blend_rgba8(matrix_bg, tokens.timeline.grid_beat, 0.28);
        let grid_octave = blend_rgba8(matrix_bg, tokens.timeline.grid_bar, 0.65);
        let grid_velocity = blend_rgba8(matrix_bg, tokens.border.strong, 0.45);
        let control_bg = blend_rgba8(tokens.surface.card, tokens.surface.overlay, 0.50);

        let track_indices = [0usize, 2, 3, 5, 7, 10];
        let mut rr_swatches = [RoundRobinSwatch {
            fill: tokens.accent.primary,
            border: tokens.border.strong,
            label: tokens.text.on_accent,
        }; ROUND_ROBIN_COLOR_SLOTS];
        for (slot_idx, &track_idx) in track_indices.iter().enumerate() {
            let swatch = tokens.tracks[track_idx];
            rr_swatches[slot_idx] = RoundRobinSwatch {
                fill: blend_rgba8(swatch.fill, matrix_bg, 0.25),
                border: swatch.border,
                label: swatch.label_on_fill,
            };
        }

        let white_key_bg = match tokens.id {
            DawThemeId::Light => blend_rgba8(tokens.surface.card, tokens.text.on_accent, 0.35),
            DawThemeId::HighContrast => tokens.text.primary,
            DawThemeId::Dark | DawThemeId::WarmAnalog => {
                blend_rgba8(tokens.text.primary, tokens.surface.card, 0.14)
            }
        };
        let black_key_bg = match tokens.id {
            DawThemeId::Light => blend_rgba8(tokens.text.primary, tokens.surface.canvas, 0.18),
            DawThemeId::HighContrast => tokens.surface.canvas,
            DawThemeId::Dark | DawThemeId::WarmAnalog => {
                blend_rgba8(tokens.surface.canvas, tokens.border.subtle, 0.12)
            }
        };
        let white_key_border = tokens.border.strong;
        let black_key_border = tokens.border.strong;
        let key_keyswitch_band = blend_rgba8(tokens.status.warning, tokens.surface.canvas, 0.42);
        let key_keyswitch_border = tokens.status.warning;

        Self {
            theme_id: tokens.id,
            panel_bg: tokens.surface.panel,
            toolbar_bg: tokens.surface.card,
            matrix_bg,
            grid_minor,
            grid_octave,
            grid_velocity,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            control_bg,
            control_active_bg: tokens.accent.primary,
            control_border: tokens.border.control_border,
            status_ok: tokens.status.success,
            status_warn: tokens.status.warning,
            status_error: tokens.status.error,
            zone_selected_border: tokens.accent.primary,
            zone_active_fill: tokens.status.success,
            zone_release_border: tokens.status.warning,
            zone_root_marker: tokens.timeline.playhead,
            white_key_bg,
            white_key_border,
            black_key_bg,
            black_key_border,
            key_active_bg: tokens.accent.primary,
            key_keyswitch_band,
            key_keyswitch_border,
            key_root_dot: tokens.status.error,
            rr_swatches,
        }
    }

    #[must_use]
    pub const fn rr_swatch(&self, rr_group: u8) -> RoundRobinSwatch {
        let idx = (rr_group as usize) % ROUND_ROBIN_COLOR_SLOTS;
        self.rr_swatches[idx]
    }

    #[must_use]
    pub const fn draw(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyzoneThemeContrastAudit {
    pub theme_id: DawThemeId,
    pub ssot_passed: bool,
    pub text_on_panel_ratio: f64,
    pub text_on_toolbar_ratio: f64,
    pub secondary_on_toolbar_ratio: f64,
    pub text_on_accent_ratio: f64,
    pub control_border_ratio: f64,
    pub key_black_vs_white_ratio: f64,
    pub all_passed: bool,
}

#[must_use]
pub fn audit_keyzone_mapper_theme_contrast(theme_id: DawThemeId) -> KeyzoneThemeContrastAudit {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let ssot_report = audit_theme_tokens(tokens);
    let bridge = KeyzoneMapperThemeBridge::from_tokens(tokens);

    let min_body = theme_id.min_body_contrast_ratio();
    let min_ui = theme_id.min_ui_contrast_ratio();

    let text_on_panel_ratio = contrast_ratio(bridge.text_primary, bridge.panel_bg);
    let text_on_toolbar_ratio = contrast_ratio(bridge.text_primary, bridge.toolbar_bg);
    let secondary_on_toolbar_ratio = contrast_ratio(bridge.text_secondary, bridge.toolbar_bg);
    let text_on_accent_ratio = contrast_ratio(bridge.text_on_accent, bridge.control_active_bg);
    let control_border_ratio = contrast_ratio(bridge.control_border, bridge.toolbar_bg);
    let key_black_vs_white_ratio = contrast_ratio(bridge.black_key_bg, bridge.white_key_bg);

    let all_passed = ssot_report.all_passed()
        && text_on_panel_ratio >= min_body
        && text_on_toolbar_ratio >= min_body
        && secondary_on_toolbar_ratio >= min_ui
        && text_on_accent_ratio >= min_body
        && control_border_ratio >= min_ui
        && key_black_vs_white_ratio >= min_ui;

    KeyzoneThemeContrastAudit {
        theme_id,
        ssot_passed: ssot_report.all_passed(),
        text_on_panel_ratio,
        text_on_toolbar_ratio,
        secondary_on_toolbar_ratio,
        text_on_accent_ratio,
        control_border_ratio,
        key_black_vs_white_ratio,
        all_passed,
    }
}
