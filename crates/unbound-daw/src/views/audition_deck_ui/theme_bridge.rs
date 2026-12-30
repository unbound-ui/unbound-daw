use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::{audit_theme_tokens, contrast_ratio};
use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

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
pub struct AuditionDeckThemeBridge {
    pub theme_id: DawThemeId,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub recess_bg: Rgba8,
    pub waveform_bg: Rgba8,
    pub waveform_fill: Rgba8,
    pub waveform_peak: Rgba8,
    pub waveform_centerline: Rgba8,
    pub beat_grid: Rgba8,
    pub beat_grid_bar: Rgba8,
    pub transient_marker: Rgba8,
    pub transient_selected: Rgba8,
    pub loop_region_fill: Rgba8,
    pub loop_region_border: Rgba8,
    pub loop_outside_shade: Rgba8,
    pub loop_handle_fill: Rgba8,
    pub loop_handle_active: Rgba8,
    pub playhead: Rgba8,
    pub waiting_pulse: Rgba8,
    pub control_bg: Rgba8,
    pub control_active_bg: Rgba8,
    pub control_border: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub divider: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub status_ok: Rgba8,
    pub status_warn: Rgba8,
    pub status_error: Rgba8,
    pub meter_track_bg: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub drag_overlay_bg: Rgba8,
    pub drag_overlay_border: Rgba8,
}

impl AuditionDeckThemeBridge {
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
        let waveform_bg = match tokens.id {
            DawThemeId::HighContrast => tokens.surface.canvas,
            DawThemeId::Light => blend_rgba8(tokens.surface.card, palette.surface.sunken, 0.35),
            DawThemeId::Dark | DawThemeId::WarmAnalog => tokens.lcd.background,
        };
        let waveform_peak = match tokens.id {
            DawThemeId::HighContrast => tokens.accent.primary,
            DawThemeId::Light => tokens.accent.primary,
            DawThemeId::Dark | DawThemeId::WarmAnalog => tokens.lcd.primary_digits,
        };
        let waveform_fill = waveform_peak.with_alpha(match tokens.id {
            DawThemeId::HighContrast => 140,
            DawThemeId::Light => 120,
            DawThemeId::Dark | DawThemeId::WarmAnalog => 132,
        });
        let waveform_centerline = blend_rgba8(waveform_bg, tokens.border.strong, 0.50);
        let beat_grid = blend_rgba8(waveform_bg, tokens.timeline.grid_beat, 0.45);
        let beat_grid_bar = blend_rgba8(waveform_bg, tokens.timeline.grid_bar, 0.72);
        let transient_marker = match tokens.id {
            DawThemeId::HighContrast => tokens.status.warning,
            DawThemeId::Light => tokens.status.warning,
            DawThemeId::Dark | DawThemeId::WarmAnalog => tokens.waveform.envelope_node,
        };
        let transient_selected = tokens.status.error;
        let loop_region_fill = tokens.accent.primary.with_alpha(match tokens.id {
            DawThemeId::HighContrast => 46,
            DawThemeId::Light => 38,
            DawThemeId::Dark | DawThemeId::WarmAnalog => 42,
        });
        let loop_outside_shade = tokens.surface.canvas.with_alpha(match tokens.id {
            DawThemeId::HighContrast => 110,
            DawThemeId::Light => 76,
            DawThemeId::Dark | DawThemeId::WarmAnalog => 96,
        });
        let control_bg = blend_rgba8(tokens.surface.card, tokens.surface.overlay, 0.45);
        let drag_overlay_bg = tokens.surface.overlay.with_alpha(230);

        Self {
            theme_id: tokens.id,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            recess_bg: palette.surface.sunken,
            waveform_bg,
            waveform_fill,
            waveform_peak,
            waveform_centerline,
            beat_grid,
            beat_grid_bar,
            transient_marker,
            transient_selected,
            loop_region_fill,
            loop_region_border: tokens.accent.primary,
            loop_outside_shade,
            loop_handle_fill: tokens.accent.primary,
            loop_handle_active: tokens.status.warning,
            playhead: tokens.timeline.playhead,
            waiting_pulse: tokens.status.warning,
            control_bg,
            control_active_bg: tokens.accent.primary,
            control_border: tokens.border.control_border,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            divider: tokens.border.divider,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            status_ok: tokens.status.success,
            status_warn: tokens.status.warning,
            status_error: tokens.status.error,
            meter_track_bg: tokens.acoustic_meter.track_bg,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            drag_overlay_bg,
            drag_overlay_border: tokens.accent.primary,
        }
    }

    #[must_use]
    pub const fn draw(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditionDeckThemeContrastAudit {
    pub theme_id: DawThemeId,
    pub ssot_passed: bool,
    pub text_on_panel_ratio: f64,
    pub text_on_card_ratio: f64,
    pub secondary_on_card_ratio: f64,
    pub waveform_peak_on_bg_ratio: f64,
    pub playhead_on_bg_ratio: f64,
    pub text_on_accent_ratio: f64,
    pub control_border_ratio: f64,
    pub all_passed: bool,
}

#[must_use]
pub fn audit_audition_deck_theme_contrast(theme_id: DawThemeId) -> AuditionDeckThemeContrastAudit {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let ssot_report = audit_theme_tokens(tokens);
    let bridge = AuditionDeckThemeBridge::from_tokens(tokens);

    let min_body = theme_id.min_body_contrast_ratio();
    let min_ui = theme_id.min_ui_contrast_ratio();

    let text_on_panel_ratio = contrast_ratio(bridge.text_primary, bridge.panel_bg);
    let text_on_card_ratio = contrast_ratio(bridge.text_primary, bridge.card_bg);
    let secondary_on_card_ratio = contrast_ratio(bridge.text_secondary, bridge.card_bg);
    let waveform_peak_on_bg_ratio = contrast_ratio(bridge.waveform_peak, bridge.waveform_bg);
    let playhead_on_bg_ratio = contrast_ratio(bridge.playhead, bridge.waveform_bg);
    let text_on_accent_ratio = contrast_ratio(bridge.text_on_accent, bridge.control_active_bg);
    let control_border_ratio = contrast_ratio(bridge.control_border, bridge.card_bg);

    let all_passed = ssot_report.all_passed()
        && text_on_panel_ratio >= min_body
        && text_on_card_ratio >= min_body
        && secondary_on_card_ratio >= min_ui
        && waveform_peak_on_bg_ratio >= min_ui
        && playhead_on_bg_ratio >= min_ui
        && text_on_accent_ratio >= min_body
        && control_border_ratio >= min_ui;

    AuditionDeckThemeContrastAudit {
        theme_id,
        ssot_passed: ssot_report.all_passed(),
        text_on_panel_ratio,
        text_on_card_ratio,
        secondary_on_card_ratio,
        waveform_peak_on_bg_ratio,
        playhead_on_bg_ratio,
        text_on_accent_ratio,
        control_border_ratio,
        all_passed,
    }
}
