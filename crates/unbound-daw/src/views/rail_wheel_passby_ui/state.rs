use crate::views::rail_wheel_passby_ui::render::W4_MAX_DRAW2D_OPS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassbySeverityTier {
    Normal,
    Watch,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PassbyUiViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for PassbyUiViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PassbyImpactBarVm {
    pub axle_index: u16,
    pub side_left: bool,
    pub peak_impact_db_re_20upa: f32,
    pub estimated_flat_length_mm: f32,
    pub crest_factor: f32,
    pub severity: PassbySeverityTier,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CorrugationBandBarVm {
    pub wavelength_mm: f32,
    pub roughness_level_db_re_1um: f32,
    pub en15610_limit_db_re_1um: f32,
    pub exceeds_limit: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RailWheelPassbyViewState {
    pub station_name_zh: String,
    pub train_speed_kmh: f32,
    pub peak_sound_pressure_db: f32,
    pub crest_factor: f32,
    pub alert_active: bool,
    pub doppler_track_ratios: Vec<f32>,
    pub impact_bars: Vec<PassbyImpactBarVm>,
    pub corrugation_bands: Vec<CorrugationBandBarVm>,
}

impl RailWheelPassbyViewState {
    pub fn empty() -> Self {
        Self {
            station_name_zh: String::from("待接入轨旁监测站"),
            train_speed_kmh: 0.0,
            peak_sound_pressure_db: 0.0,
            crest_factor: 0.0,
            alert_active: false,
            doppler_track_ratios: Vec::new(),
            impact_bars: Vec::new(),
            corrugation_bands: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.doppler_track_ratios.is_empty()
            && self.impact_bars.is_empty()
            && self.corrugation_bands.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PassbyUiFrameBudget {
    pub background_ops: usize,
    pub doppler_curve_ops: usize,
    pub impact_bar_ops: usize,
    pub corrugation_spectrum_ops: usize,
    pub label_ops: usize,
}

impl PassbyUiFrameBudget {
    pub fn total(&self) -> usize {
        self.background_ops
            .saturating_add(self.doppler_curve_ops)
            .saturating_add(self.impact_bar_ops)
            .saturating_add(self.corrugation_spectrum_ops)
            .saturating_add(self.label_ops)
    }

    pub fn within_budget(&self) -> bool {
        self.total() <= W4_MAX_DRAW2D_OPS
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassbyRenderStats {
    pub budget: PassbyUiFrameBudget,
    pub total_commands: usize,
    pub doppler_points_rendered: usize,
    pub impact_bars_rendered: usize,
    pub corrugation_bands_rendered: usize,
    pub within_budget: bool,
}
