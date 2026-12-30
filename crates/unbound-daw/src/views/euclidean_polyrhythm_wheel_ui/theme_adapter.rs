use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WheelThemeColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub wheel_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub playhead: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub lcd_label: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub meter_track: Rgba8,
    pub lane_accents: [Rgba8; 8],
}

impl WheelThemeColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            wheel_bg: tokens.surface.panel,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            playhead: tokens.timeline.playhead,
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            lcd_label: tokens.lcd.secondary_label,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            meter_track: tokens.acoustic_meter.track_bg,
            lane_accents: [
                tokens.tracks[0].accent_bar,
                tokens.tracks[1].accent_bar,
                tokens.tracks[2].accent_bar,
                tokens.tracks[3].accent_bar,
                tokens.tracks[4].accent_bar,
                tokens.tracks[5].accent_bar,
                tokens.tracks[6].accent_bar,
                tokens.tracks[7].accent_bar,
            ],
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn draw2d_alpha(color: Rgba8, alpha: u8) -> Draw2dColor {
        color.with_alpha(alpha).to_draw2d()
    }

    #[must_use]
    pub const fn lane_color(&self, lane_index: usize) -> Rgba8 {
        self.lane_accents[lane_index % 8]
    }
}

#[must_use]
pub const fn wheel_lane_color(tokens: &StudioThemeTokens, lane_index: usize) -> Rgba8 {
    tokens.tracks[lane_index % 8].accent_bar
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

#[must_use]
pub fn wheel_contrast_pairs(tokens: &StudioThemeTokens) -> Vec<(&'static str, Rgba8, Rgba8, bool)> {
    let c = WheelThemeColors::from_tokens(tokens);
    vec![
        ("header_title_on_card", c.text_primary, c.card_bg, true),
        ("header_subtitle_on_card", c.text_secondary, c.card_bg, true),
        ("lcd_digits_on_lcd", c.lcd_digits, c.lcd_bg, true),
        ("lcd_label_on_lcd", c.lcd_label, c.lcd_bg, true),
        ("panel_title_on_panel", c.text_primary, c.panel_bg, true),
        ("panel_label_on_panel", c.text_secondary, c.panel_bg, true),
        (
            "selected_text_on_fill",
            c.text_primary,
            c.selection_fill,
            true,
        ),
        (
            "accent_button_text",
            c.text_on_accent,
            c.accent_primary,
            true,
        ),
        ("wheel_border_on_panel", c.border_strong, c.panel_bg, false),
        ("footer_hint_on_card", c.text_secondary, c.card_bg, true),
    ]
}
