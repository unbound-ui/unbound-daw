use crate::views::console_strip_ui::state::ConsoleTopologyKind;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[must_use]
pub fn lerp_rgba8(a: Rgba8, b: Rgba8, t: f32) -> Rgba8 {
    let clamped = t.clamp(0.0, 1.0);
    let mix = |ca: u8, cb: u8| -> u8 {
        (f32::from(ca) + (f32::from(cb) - f32::from(ca)) * clamped)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgba8::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsoleStripPalette {
    pub theme_id: DawThemeId,
    pub panel_bg: Rgba8,
    pub chassis_bg: Rgba8,
    pub chassis_border: Rgba8,
    pub section_bg: Rgba8,
    pub section_border: Rgba8,
    pub plot_bg: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_primary: Rgba8,
    pub lcd_secondary: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub text_muted: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub zero_line: Rgba8,
    pub eq_curve_total: Rgba8,
    pub eq_curve_filter: Rgba8,
    pub eq_band_colors: [Rgba8; 4],
    pub gr_trace: Rgba8,
    pub gr_peak: Rgba8,
    pub gr_meter_bg: Rgba8,
    pub gr_meter_green: Rgba8,
    pub gr_meter_yellow: Rgba8,
    pub gr_meter_red: Rgba8,
    pub knob_outer_ring: Rgba8,
    pub knob_outer_active: Rgba8,
    pub knob_inner_cap: Rgba8,
    pub knob_inner_active: Rgba8,
    pub knob_pointer: Rgba8,
    pub knob_detent: Rgba8,
    pub knob_arc_bg: Rgba8,
    pub topology_british: Rgba8,
    pub topology_classic: Rgba8,
    pub topology_american: Rgba8,
    pub flow_active: Rgba8,
    pub flow_arrow: Rgba8,
    pub bypass_muted: Rgba8,
    pub focus_ring: Rgba8,
}

impl ConsoleStripPalette {
    #[must_use]
    pub fn from_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let knob_outer_ring = lerp_rgba8(tokens.surface.overlay, tokens.border.strong, 0.25);
        let knob_inner_cap = lerp_rgba8(tokens.surface.card, tokens.surface.panel, 0.35);
        let eq_band_colors = [
            tokens.tracks[0].accent_bar,
            tokens.tracks[1].accent_bar,
            tokens.tracks[2].accent_bar,
            tokens.tracks[4].accent_bar,
        ];
        Self {
            theme_id,
            panel_bg: tokens.surface.panel,
            chassis_bg: tokens.surface.card,
            chassis_border: tokens.border.strong,
            section_bg: tokens.surface.panel,
            section_border: tokens.border.control_border,
            plot_bg: tokens.surface.canvas,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_primary: tokens.lcd.primary_digits,
            lcd_secondary: tokens.lcd.secondary_label,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            text_muted: tokens.text.disabled,
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            zero_line: tokens.border.strong,
            eq_curve_total: tokens.waveform.envelope_line,
            eq_curve_filter: tokens.waveform.peak_stroke,
            eq_band_colors,
            gr_trace: tokens.status.warning,
            gr_peak: tokens.status.error,
            gr_meter_bg: tokens.acoustic_meter.track_bg,
            gr_meter_green: tokens.acoustic_meter.green,
            gr_meter_yellow: tokens.acoustic_meter.yellow,
            gr_meter_red: tokens.acoustic_meter.red,
            knob_outer_ring,
            knob_outer_active: tokens.accent.hover,
            knob_inner_cap,
            knob_inner_active: tokens.accent.primary,
            knob_pointer: tokens.text.primary,
            knob_detent: tokens.border.strong,
            knob_arc_bg: tokens.acoustic_meter.segment_off,
            topology_british: tokens.accent.primary,
            topology_classic: tokens.status.warning,
            topology_american: tokens.status.error,
            flow_active: tokens.accent.primary,
            flow_arrow: tokens.border.strong,
            bypass_muted: tokens.text.disabled,
            focus_ring: tokens.border.focus_ring,
        }
    }

    #[must_use]
    pub const fn topology_accent(self, topology: ConsoleTopologyKind) -> Rgba8 {
        match topology {
            ConsoleTopologyKind::British4000 => self.topology_british,
            ConsoleTopologyKind::Classic1073 => self.topology_classic,
            ConsoleTopologyKind::AmericanApi => self.topology_american,
        }
    }

    #[must_use]
    pub fn contrast_audit_pairs(self) -> [(&'static str, Rgba8, Rgba8, bool); 8] {
        [
            ("主正文/面板底色", self.text_primary, self.panel_bg, true),
            ("主正文/机箱底色", self.text_primary, self.chassis_bg, true),
            ("次正文/面板底色", self.text_secondary, self.panel_bg, true),
            ("屏显数字/屏显底色", self.lcd_primary, self.lcd_bg, true),
            ("屏显辅字/屏显底色", self.lcd_secondary, self.lcd_bg, true),
            (
                "强调文字/强调按钮",
                self.text_on_accent,
                self.flow_active,
                true,
            ),
            (
                "机箱边框/面板底色",
                self.chassis_border,
                self.panel_bg,
                false,
            ),
            (
                "总合曲线/绘图底色",
                self.eq_curve_total,
                self.plot_bg,
                false,
            ),
        ]
    }
}
