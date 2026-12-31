pub const CMP_MONITOR_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_ENDPOINT_TREND_POINTS_RENDERED: usize = 48;
pub const MAX_SPECTRUM_BARS_RENDERED: usize = 48;
pub const MAX_WAFER_ZONES_RENDERED: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpMonitorTab {
    EndpointTrajectory,
    ScratchSpectrum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpLayerDisplayKind {
    CopperBulk,
    BarrierTaN,
    ShallowTrenchOxide,
    InterLayerDielectric,
    TungstenPlug,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpEndpointDisplayState {
    RampUp,
    SteadyPolish,
    TransitionApproaching,
    EndpointReached,
    OverpolishWindow,
    Aborted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CmpMonitorViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for CmpMonitorViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CmpEndpointMonitorViewState {
    pub tool_chamber_name_zh: String,
    pub active_tab: CmpMonitorTab,
    pub layer_kind: CmpLayerDisplayKind,
    pub endpoint_state: CmpEndpointDisplayState,
    pub endpoint_confidence_pct: f32,
    pub overpolish_elapsed_ms: u64,
    pub overpolish_limit_ms: u64,
    pub hf_lf_band_ratio: f32,
    pub scratch_risk_score: f32,
    pub pad_wear_index: f32,
    pub scratch_burst_count: u16,
    pub scratch_alert_active: bool,
    pub ae_rms_trend_norm: Vec<f32>,
    pub wafer_zone_friction_norm: Vec<f32>,
    pub spectrum_bins_norm: Vec<f32>,
}

impl CmpEndpointMonitorViewState {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            tool_chamber_name_zh: String::new(),
            active_tab: CmpMonitorTab::EndpointTrajectory,
            layer_kind: CmpLayerDisplayKind::CopperBulk,
            endpoint_state: CmpEndpointDisplayState::RampUp,
            endpoint_confidence_pct: 0.0,
            overpolish_elapsed_ms: 0,
            overpolish_limit_ms: 0,
            hf_lf_band_ratio: 0.0,
            scratch_risk_score: 0.0,
            pad_wear_index: 0.0,
            scratch_burst_count: 0,
            scratch_alert_active: false,
            ae_rms_trend_norm: Vec::new(),
            wafer_zone_friction_norm: Vec::new(),
            spectrum_bins_norm: Vec::new(),
        }
    }

    #[must_use]
    pub fn has_telemetry(&self) -> bool {
        !self.ae_rms_trend_norm.is_empty()
            || !self.wafer_zone_friction_norm.is_empty()
            || !self.spectrum_bins_norm.is_empty()
    }

    #[must_use]
    pub fn overpolish_remaining_ms(&self) -> u64 {
        self.overpolish_limit_ms
            .saturating_sub(self.overpolish_elapsed_ms)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CmpMonitorRenderStats {
    pub total_commands: usize,
    pub trend_points_rendered: usize,
    pub wafer_zones_rendered: usize,
    pub spectrum_bars_rendered: usize,
    pub within_budget: bool,
}
