use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::DawThemeId;

pub const LPBF_MONITOR_MAX_DRAW2D_OPS: usize = 1150;
pub const MAX_SCAN_TRACKS_HEATMAP: usize = 32;
pub const LPBF_BAND_COUNT: usize = 4;

pub type StudioThemeKind = DawThemeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LpbfMeltPoolRegimeView {
    #[default]
    ConductionNominal,
    TransitionOptimal,
    KeyholePorosityRisk,
    LackOfFusionRisk,
    BallingInstability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LpbfRecoaterSeverityView {
    #[default]
    Clear,
    PowderShortageDrag,
    MinorPartWarpBrush,
    SevereBladeCollision,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl ViewportRect {
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    #[must_use]
    pub const fn from_size(width: f32, height: f32) -> Self {
        Self::new(0.0, 0.0, width, height)
    }
}

impl Default for ViewportRect {
    fn default() -> Self {
        Self::from_size(1280.0, 760.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LpbfMonitorViewState {
    pub current_layer_index: u32,
    pub airborne_ultrasound_level_norm: f32,
    pub substrate_ae_level_norm: f32,
    pub band_energies_norm: [f32; LPBF_BAND_COUNT],
    pub peak_hold_band_norm: [f32; LPBF_BAND_COUNT],
    pub keyhole_band_ratio: f32,
    pub spatter_burst_rate_hz: f32,
    pub porosity_probability: f32,
    pub regime: LpbfMeltPoolRegimeView,
    pub recoater_severity: LpbfRecoaterSeverityView,
    pub scan_track_heat_norm: [f32; MAX_SCAN_TRACKS_HEATMAP],
    pub pause_button_active: bool,
    pub reset_peak_active: bool,
}

impl Default for LpbfMonitorViewState {
    fn default() -> Self {
        Self {
            current_layer_index: 128,
            airborne_ultrasound_level_norm: 0.64,
            substrate_ae_level_norm: 0.71,
            band_energies_norm: [0.34, 0.58, 0.66, 0.79],
            peak_hold_band_norm: [0.46, 0.68, 0.76, 0.91],
            keyhole_band_ratio: 0.84,
            spatter_burst_rate_hz: 18.6,
            porosity_probability: 0.36,
            regime: LpbfMeltPoolRegimeView::KeyholePorosityRisk,
            recoater_severity: LpbfRecoaterSeverityView::MinorPartWarpBrush,
            scan_track_heat_norm: [
                0.28, 0.32, 0.39, 0.44, 0.52, 0.61, 0.73, 0.82, 0.89, 0.77, 0.66, 0.58, 0.49, 0.41,
                0.36, 0.31, 0.35, 0.48, 0.56, 0.69, 0.84, 0.93, 0.86, 0.74, 0.62, 0.53, 0.45, 0.38,
                0.33, 0.42, 0.57, 0.63,
            ],
            pause_button_active: false,
            reset_peak_active: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LpbfMonitorRenderOutput {
    pub commands: Vec<Draw2dCommand>,
    pub op_count: usize,
    pub within_budget: bool,
    pub tracks_rendered: usize,
    pub bands_rendered: usize,
}
