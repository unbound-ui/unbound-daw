use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::{
    DAYLIGHT_HIGH_CONTRAST_PALETTE, MIDNIGHT_STUDIO_PALETTE, Rgba8,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DspCurvePalette {
    pub bg: Draw2dColor,
    pub border: Draw2dColor,
    pub grid: Draw2dColor,
    pub zero_axis: Draw2dColor,
    pub label: Draw2dColor,
    pub gr_label: Draw2dColor,
    pub composite: Draw2dColor,
    pub spectrum_fill: Draw2dColor,
    pub spectrum_stroke: Draw2dColor,
    pub disabled_band: Draw2dColor,
    pub band_label_on_accent: Draw2dColor,
    pub diag_reference: Draw2dColor,
    pub accent_primary: Draw2dColor,
    pub knee_band: Draw2dColor,
    pub live_dot: Draw2dColor,
    pub handle_stroke_soft: Draw2dColor,
    pub handle_stroke: Draw2dColor,
    pub input_trace: Draw2dColor,
    pub output_trace: Draw2dColor,
    pub gr_fill: Draw2dColor,
    pub gr_stroke: Draw2dColor,
}

const DARK_PLOT_BG: Rgba8 = Rgba8::rgb(16, 20, 29);
const DARK_PLOT_BORDER: Rgba8 = Rgba8::rgb(46, 56, 74);
const LIGHT_PLOT_BORDER: Rgba8 = Rgba8::rgb(206, 214, 226);
const DARK_PLOT_GRID: Rgba8 = Rgba8::rgb(38, 46, 62);
const LIGHT_PLOT_GRID: Rgba8 = Rgba8::rgb(220, 226, 236);
const DARK_ZERO_AXIS: Rgba8 = Rgba8::rgb(92, 108, 136);
const LIGHT_ZERO_AXIS: Rgba8 = Rgba8::rgb(144, 156, 176);
const DARK_LABEL: Rgba8 = Rgba8::rgb(168, 180, 202);
const LIGHT_LABEL: Rgba8 = Rgba8::rgb(76, 88, 108);
const DARK_GR_LABEL: Rgba8 = Rgba8::rgb(176, 188, 208);
const DARK_COMPOSITE: Rgba8 = Rgba8::rgb(240, 248, 255);
const LIGHT_COMPOSITE: Rgba8 = Rgba8::rgb(15, 23, 42);
const LIGHT_SPECTRUM_FILL: Rgba8 = Rgba8::new(14, 116, 144, 34);
const DARK_SPECTRUM_STROKE: Rgba8 = Rgba8::new(125, 211, 252, 95);
const LIGHT_SPECTRUM_STROKE: Rgba8 = Rgba8::new(14, 116, 144, 82);
const DISABLED_BAND: Rgba8 = Rgba8::new(128, 136, 150, 210);
const BAND_LABEL_ON_ACCENT: Rgba8 = Rgba8::rgb(12, 16, 24);
const DARK_DIAG_REF: Rgba8 = Rgba8::new(100, 116, 139, 175);
const LIGHT_DIAG_REF: Rgba8 = Rgba8::new(148, 163, 184, 185);
const LIGHT_ACCENT_CYAN: Rgba8 = Rgba8::rgb(2, 132, 199);
const DARK_KNEE_BAND: Rgba8 = Rgba8::new(251, 146, 60, 42);
const LIGHT_KNEE_BAND: Rgba8 = Rgba8::new(234, 88, 12, 34);
const DARK_ACCENT_ORANGE: Rgba8 = Rgba8::rgb(251, 146, 60);
const LIGHT_ACCENT_ORANGE: Rgba8 = Rgba8::rgb(234, 88, 12);
const HANDLE_STROKE_SOFT: Rgba8 = Rgba8::new(255, 255, 255, 240);
const HANDLE_STROKE_STRONG: Rgba8 = Rgba8::new(255, 255, 255, 245);
const DARK_INPUT_TRACE: Rgba8 = Rgba8::new(162, 174, 194, 210);
const LIGHT_INPUT_TRACE: Rgba8 = Rgba8::new(116, 128, 146, 215);
const DARK_GR_FILL: Rgba8 = Rgba8::new(249, 115, 22, 112);
const LIGHT_GR_FILL: Rgba8 = Rgba8::new(234, 88, 12, 92);
const LIGHT_GR_STROKE: Rgba8 = Rgba8::new(220, 68, 18, 245);

const EQ_BAND_ACCENTS_DARK: [Rgba8; 5] = [
    Rgba8::new(244, 114, 182, 245),
    Rgba8::new(251, 146, 60, 245),
    Rgba8::new(56, 189, 248, 250),
    Rgba8::new(74, 222, 128, 245),
    Rgba8::new(167, 139, 250, 245),
];

const EQ_BAND_ACCENTS_LIGHT: [Rgba8; 5] = [
    Rgba8::new(219, 39, 119, 245),
    Rgba8::new(234, 88, 12, 245),
    Rgba8::new(2, 132, 199, 250),
    Rgba8::new(22, 163, 74, 245),
    Rgba8::new(124, 58, 237, 245),
];

impl DspCurvePalette {
    pub const DARK: Self = Self {
        bg: DARK_PLOT_BG.to_draw2d(),
        border: DARK_PLOT_BORDER.to_draw2d(),
        grid: DARK_PLOT_GRID.to_draw2d(),
        zero_axis: DARK_ZERO_AXIS.to_draw2d(),
        label: DARK_LABEL.to_draw2d(),
        gr_label: DARK_GR_LABEL.to_draw2d(),
        composite: DARK_COMPOSITE.to_draw2d(),
        spectrum_fill: MIDNIGHT_STUDIO_PALETTE
            .timeline
            .loop_region_fill
            .to_draw2d(),
        spectrum_stroke: DARK_SPECTRUM_STROKE.to_draw2d(),
        disabled_band: DISABLED_BAND.to_draw2d(),
        band_label_on_accent: BAND_LABEL_ON_ACCENT.to_draw2d(),
        diag_reference: DARK_DIAG_REF.to_draw2d(),
        accent_primary: MIDNIGHT_STUDIO_PALETTE.accent.primary.to_draw2d(),
        knee_band: DARK_KNEE_BAND.to_draw2d(),
        live_dot: DARK_ACCENT_ORANGE.to_draw2d(),
        handle_stroke_soft: HANDLE_STROKE_SOFT.to_draw2d(),
        handle_stroke: HANDLE_STROKE_STRONG.to_draw2d(),
        input_trace: DARK_INPUT_TRACE.to_draw2d(),
        output_trace: MIDNIGHT_STUDIO_PALETTE
            .accent
            .primary
            .with_alpha(235)
            .to_draw2d(),
        gr_fill: DARK_GR_FILL.to_draw2d(),
        gr_stroke: DARK_ACCENT_ORANGE.with_alpha(245).to_draw2d(),
    };

    pub const LIGHT: Self = Self {
        bg: DAYLIGHT_HIGH_CONTRAST_PALETTE.surface.base.to_draw2d(),
        border: LIGHT_PLOT_BORDER.to_draw2d(),
        grid: LIGHT_PLOT_GRID.to_draw2d(),
        zero_axis: LIGHT_ZERO_AXIS.to_draw2d(),
        label: LIGHT_LABEL.to_draw2d(),
        gr_label: LIGHT_LABEL.to_draw2d(),
        composite: LIGHT_COMPOSITE.to_draw2d(),
        spectrum_fill: LIGHT_SPECTRUM_FILL.to_draw2d(),
        spectrum_stroke: LIGHT_SPECTRUM_STROKE.to_draw2d(),
        disabled_band: DISABLED_BAND.to_draw2d(),
        band_label_on_accent: BAND_LABEL_ON_ACCENT.to_draw2d(),
        diag_reference: LIGHT_DIAG_REF.to_draw2d(),
        accent_primary: LIGHT_ACCENT_CYAN.to_draw2d(),
        knee_band: LIGHT_KNEE_BAND.to_draw2d(),
        live_dot: LIGHT_ACCENT_ORANGE.to_draw2d(),
        handle_stroke_soft: HANDLE_STROKE_SOFT.to_draw2d(),
        handle_stroke: HANDLE_STROKE_STRONG.to_draw2d(),
        input_trace: LIGHT_INPUT_TRACE.to_draw2d(),
        output_trace: LIGHT_ACCENT_CYAN.with_alpha(235).to_draw2d(),
        gr_fill: LIGHT_GR_FILL.to_draw2d(),
        gr_stroke: LIGHT_GR_STROKE.to_draw2d(),
    };

    pub const fn for_theme(dark: bool) -> Self {
        if dark { Self::DARK } else { Self::LIGHT }
    }

    pub const fn eq_band_accent(band_id: u8, dark: bool) -> Draw2dColor {
        let idx = (band_id.saturating_sub(1) % 5) as usize;
        if dark {
            EQ_BAND_ACCENTS_DARK[idx].to_draw2d()
        } else {
            EQ_BAND_ACCENTS_LIGHT[idx].to_draw2d()
        }
    }
}
