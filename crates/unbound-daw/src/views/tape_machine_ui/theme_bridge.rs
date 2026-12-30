use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::contrast::{audit_theme_tokens, contrast_ratio};
use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[must_use]
pub fn lerp_rgba8(a: Rgba8, b: Rgba8, t: f32) -> Rgba8 {
    let clamped = t.clamp(0.0, 1.0);
    let inv = 1.0 - clamped;
    let mix = |c0: u8, c1: u8| -> u8 {
        (f32::from(c0) * inv + f32::from(c1) * clamped)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgba8::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapeThemeBridge {
    pub theme_id: DawThemeId,
    pub chassis_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub recess_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub lcd_label: Rgba8,
    pub reel_flange_fill: Rgba8,
    pub reel_flange_rim: Rgba8,
    pub reel_hub_fill: Rgba8,
    pub reel_cutout_fill: Rgba8,
    pub tape_pack_fill: Rgba8,
    pub tape_pack_ring: Rgba8,
    pub tape_ribbon_stroke: Rgba8,
    pub roller_fill: Rgba8,
    pub head_bridge_fill: Rgba8,
    pub transport_led_on: Rgba8,
    pub transport_led_off: Rgba8,
    pub vu_face_bg: Rgba8,
    pub vu_face_glow: Rgba8,
    pub vu_bezel_stroke: Rgba8,
    pub vu_scale_normal: Rgba8,
    pub vu_scale_red_zone: Rgba8,
    pub vu_needle: Rgba8,
    pub vu_needle_shadow: Rgba8,
    pub vu_pivot: Rgba8,
    pub vu_clip_led_on: Rgba8,
    pub vu_clip_led_off: Rgba8,
    pub knob_body: Rgba8,
    pub knob_rim: Rgba8,
    pub knob_track: Rgba8,
    pub knob_active: Rgba8,
    pub knob_pointer: Rgba8,
    pub knob_disabled: Rgba8,
    pub status_ok: Rgba8,
    pub status_warn: Rgba8,
    pub status_error: Rgba8,
}

impl TapeThemeBridge {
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
        let tape_brown_base = tokens.tracks[8].fill;
        let warm_glow = tokens.status.warning;
        let vu_face_bg = match tokens.id {
            DawThemeId::HighContrast => tokens.surface.canvas,
            DawThemeId::Light => lerp_rgba8(tokens.surface.card, tokens.status.warning_soft, 0.45),
            DawThemeId::Dark => lerp_rgba8(tokens.lcd.background, tokens.status.warning_soft, 0.22),
            DawThemeId::WarmAnalog => {
                lerp_rgba8(tokens.lcd.background, tokens.status.warning_soft, 0.36)
            }
        };
        let vu_face_glow = warm_glow.with_alpha(match tokens.id {
            DawThemeId::HighContrast => 24,
            DawThemeId::Light => 36,
            DawThemeId::Dark | DawThemeId::WarmAnalog => 42,
        });
        let vu_scale_normal = match tokens.id {
            DawThemeId::Light => tokens.text.primary,
            DawThemeId::Dark | DawThemeId::WarmAnalog | DawThemeId::HighContrast => {
                tokens.text.primary
            }
        };
        let vu_scale_red_zone = tokens.acoustic_meter.red;
        let vu_needle = match tokens.id {
            DawThemeId::HighContrast => tokens.accent.primary,
            DawThemeId::Light => tokens.text.primary,
            DawThemeId::Dark | DawThemeId::WarmAnalog => tokens.acoustic_meter.peak_hold,
        };
        let reel_flange_fill = lerp_rgba8(tokens.surface.card, tokens.surface.overlay, 0.65);
        let reel_flange_rim = tokens.border.strong;
        let reel_hub_fill = lerp_rgba8(tokens.surface.panel, tokens.border.strong, 0.35);
        let tape_pack_fill = lerp_rgba8(tokens.surface.canvas, tape_brown_base, 0.55);
        let tape_pack_ring = lerp_rgba8(tape_pack_fill, tokens.border.subtle, 0.45);
        let tape_ribbon_stroke = lerp_rgba8(tape_brown_base, tokens.text.secondary, 0.45);
        let roller_fill = lerp_rgba8(tokens.surface.overlay, tokens.border.strong, 0.5);
        let head_bridge_fill = lerp_rgba8(tokens.surface.panel, tokens.surface.overlay, 0.55);

        Self {
            theme_id: tokens.id,
            chassis_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            recess_bg: palette.surface.sunken,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            divider: tokens.border.divider,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            lcd_label: tokens.lcd.secondary_label,
            reel_flange_fill,
            reel_flange_rim,
            reel_hub_fill,
            reel_cutout_fill: tokens.surface.canvas,
            tape_pack_fill,
            tape_pack_ring,
            tape_ribbon_stroke,
            roller_fill,
            head_bridge_fill,
            transport_led_on: tokens.status.success,
            transport_led_off: tokens.acoustic_meter.segment_off,
            vu_face_bg,
            vu_face_glow,
            vu_bezel_stroke: tokens.border.control_border,
            vu_scale_normal,
            vu_scale_red_zone,
            vu_needle,
            vu_needle_shadow: tokens.surface.canvas.with_alpha(96),
            vu_pivot: tokens.border.strong,
            vu_clip_led_on: tokens.acoustic_meter.clip,
            vu_clip_led_off: tokens.acoustic_meter.segment_off,
            knob_body: tokens.surface.card,
            knob_rim: tokens.border.control_border,
            knob_track: tokens.acoustic_meter.track_bg,
            knob_active: tokens.accent.primary,
            knob_pointer: tokens.text.primary,
            knob_disabled: tokens.text.disabled,
            status_ok: tokens.status.success,
            status_warn: tokens.status.warning,
            status_error: tokens.status.error,
        }
    }

    #[must_use]
    pub const fn draw(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapeThemeContrastAudit {
    pub theme_id: DawThemeId,
    pub ssot_passed: bool,
    pub text_on_panel_ratio: f64,
    pub vu_scale_ratio: f64,
    pub vu_needle_ratio: f64,
    pub vu_red_zone_ratio: f64,
    pub control_border_ratio: f64,
    pub all_passed: bool,
}

#[must_use]
pub fn audit_tape_theme_contrast(theme_id: DawThemeId) -> TapeThemeContrastAudit {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let ssot_report = audit_theme_tokens(tokens);
    let bridge = TapeThemeBridge::from_tokens(tokens);

    let min_body = theme_id.min_body_contrast_ratio();
    let min_ui = theme_id.min_ui_contrast_ratio();

    let text_on_panel_ratio = contrast_ratio(bridge.text_primary, bridge.panel_bg);
    let vu_scale_ratio = contrast_ratio(bridge.vu_scale_normal, bridge.vu_face_bg);
    let vu_needle_ratio = contrast_ratio(bridge.vu_needle, bridge.vu_face_bg);
    let vu_red_zone_ratio = contrast_ratio(bridge.vu_scale_red_zone, bridge.vu_face_bg);
    let control_border_ratio = contrast_ratio(bridge.control_border, bridge.card_bg);

    let all_passed = ssot_report.all_passed()
        && text_on_panel_ratio >= min_body
        && vu_scale_ratio >= min_body
        && vu_needle_ratio >= min_body
        && vu_red_zone_ratio >= min_ui
        && control_border_ratio >= min_ui;

    TapeThemeContrastAudit {
        theme_id,
        ssot_passed: ssot_report.all_passed(),
        text_on_panel_ratio,
        vu_scale_ratio,
        vu_needle_ratio,
        vu_red_zone_ratio,
        control_border_ratio,
        all_passed,
    }
}
