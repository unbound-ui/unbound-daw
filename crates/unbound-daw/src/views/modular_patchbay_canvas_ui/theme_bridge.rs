use unbound_ui::widgets::Draw2dColor;

use crate::views::modular_patchbay_canvas_ui::state::SignalDomain;
use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignalDomainColors {
    pub audio: Rgba8,
    pub pitch_voct: Rgba8,
    pub gate: Rgba8,
    pub trigger: Rgba8,
    pub cv_bipolar: Rgba8,
    pub cv_unipolar: Rgba8,
}

impl SignalDomainColors {
    #[must_use]
    pub const fn for_domain(&self, domain: SignalDomain) -> Rgba8 {
        match domain {
            SignalDomain::Audio => self.audio,
            SignalDomain::PitchVOct => self.pitch_voct,
            SignalDomain::Gate => self.gate,
            SignalDomain::Trigger => self.trigger,
            SignalDomain::CvBipolar => self.cv_bipolar,
            SignalDomain::CvUnipolar => self.cv_unipolar,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModularPatchbayColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub rack_well_bg: Rgba8,
    pub rack_rail_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub panel_header_bg: Rgba8,
    pub card_bg: Rgba8,
    pub knob_body: Rgba8,
    pub jack_socket: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
    pub meter_bg: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub cable_shadow: Rgba8,
    pub feedback_edge: Rgba8,
    pub signal_domains: SignalDomainColors,
}

impl ModularPatchbayColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let legacy = StudioThemePalette::for_theme(tokens.id.to_legacy_studio_theme_id());
        let signal_domains = SignalDomainColors {
            audio: tokens.tracks[0].accent_bar,
            pitch_voct: tokens.accent.primary,
            gate: tokens.status.warning,
            trigger: tokens.status.error,
            cv_bipolar: tokens.status.success,
            cv_unipolar: tokens.tracks[5].accent_bar,
        };
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            rack_well_bg: tokens.surface.canvas,
            rack_rail_bg: tokens.surface.panel,
            panel_bg: tokens.surface.card,
            panel_header_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            knob_body: tokens.surface.panel,
            jack_socket: tokens.surface.canvas,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            status_error_soft: legacy.status.error_soft,
            meter_bg: tokens.acoustic_meter.track_bg,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            cable_shadow: tokens.border.strong,
            feedback_edge: tokens.timeline.playhead,
            signal_domains,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(tokens_for(theme_id))
    }

    #[must_use]
    pub const fn for_studio_theme(theme_id: StudioThemeId) -> Self {
        Self::for_theme(DawThemeId::from_studio_theme_id(theme_id))
    }

    #[must_use]
    pub const fn signal_color(&self, domain: SignalDomain) -> Rgba8 {
        self.signal_domains.for_domain(domain)
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}
