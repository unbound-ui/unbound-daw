pub const COMBUSTOR_MODAL_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_SPECTRUM_BINS_RENDERED: usize = 32;
pub const MAX_TRACKED_MODES_RENDERED: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombustorModalTab {
    ModalSpectrum,
    RayleighPolar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombustorModalViewport {
    pub width: f32,
    pub height: f32,
}

impl CombustorModalViewport {
    #[must_use]
    pub const fn default_desktop() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CombustorModeBarVm {
    pub mode_id: u16,
    pub label_zh: String,
    pub eigenfrequency_hz: f32,
    pub pressure_kpa_rms: f32,
    pub rayleigh_index: f32,
    pub phase_lag_deg: f32,
    pub over_warn_limit: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CombustorModalLcoViewState {
    pub unit_name_zh: String,
    pub active_tab: CombustorModalTab,
    pub broadband_pressure_kpa_rms: f32,
    pub global_rayleigh_index: f32,
    pub dominant_phase_lag_deg: f32,
    pub lco_growth_rate_per_s: f32,
    pub precursor_alert_active: bool,
    pub trip_alert_active: bool,
    pub spectrum_bins_norm: Vec<f32>,
    pub tracked_modes: Vec<CombustorModeBarVm>,
}

impl CombustorModalLcoViewState {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            unit_name_zh: String::new(),
            active_tab: CombustorModalTab::ModalSpectrum,
            broadband_pressure_kpa_rms: 0.0,
            global_rayleigh_index: 0.0,
            dominant_phase_lag_deg: 0.0,
            lco_growth_rate_per_s: 0.0,
            precursor_alert_active: false,
            trip_alert_active: false,
            spectrum_bins_norm: Vec::new(),
            tracked_modes: Vec::new(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.spectrum_bins_norm.is_empty() && self.tracked_modes.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CombustorModalRenderStats {
    pub total_commands: usize,
    pub spectrum_bars_rendered: usize,
    pub modes_rendered: usize,
    pub within_budget: bool,
}
