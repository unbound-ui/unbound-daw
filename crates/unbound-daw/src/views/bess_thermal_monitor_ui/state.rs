pub const BESS_MONITOR_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_RACK_MATRIX_CELLS_RENDERED: usize = 32;
pub const MAX_AE_TREND_POINTS_RENDERED: usize = 48;
pub const MAX_SPECTRUM_BARS_RENDERED: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BessMonitorTab {
    RackRiskMatrix,
    BoilingVentSpectrum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BessCellChemistryDisplay {
    LfpPrismatic,
    NcmPouch,
    NcmCylindrical,
    SodiumIon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BessThermalStageDisplay {
    NominalIdle,
    SwellingStrainPrecursor,
    ElectrolyteBoilingWarning,
    SafetyValveVentingAlarm,
    PropagatingRunawayCritical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BessRackCellTelemetry {
    pub rack_id: u16,
    pub risk_norm: f32,
    pub peak_temp_c: f32,
    pub valve_pop_count: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BessMonitorViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for BessMonitorViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BessThermalMonitorViewState {
    pub station_name_zh: String,
    pub active_tab: BessMonitorTab,
    pub chemistry: BessCellChemistryDisplay,
    pub stage: BessThermalStageDisplay,
    pub highest_risk_rack_id: u16,
    pub risk_score_pct: f32,
    pub boiling_hf_ratio: f32,
    pub boiling_ratio_threshold: f32,
    pub venting_crest_factor: f32,
    pub venting_crest_threshold: f32,
    pub kurtosis: f32,
    pub estimated_lead_time_sec: u32,
    pub peak_temp_c: f32,
    pub temp_rise_c_per_min: f32,
    pub valve_pop_burst_count: u16,
    pub valve_vent_detected: bool,
    pub rack_cells: Vec<BessRackCellTelemetry>,
    pub ae_rms_trend_norm: Vec<f32>,
    pub spectrum_bins_norm: Vec<f32>,
}

impl BessThermalMonitorViewState {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            station_name_zh: String::new(),
            active_tab: BessMonitorTab::RackRiskMatrix,
            chemistry: BessCellChemistryDisplay::LfpPrismatic,
            stage: BessThermalStageDisplay::NominalIdle,
            highest_risk_rack_id: 0,
            risk_score_pct: 0.0,
            boiling_hf_ratio: 0.0,
            boiling_ratio_threshold: 1.8,
            venting_crest_factor: 0.0,
            venting_crest_threshold: 6.5,
            kurtosis: 0.0,
            estimated_lead_time_sec: 0,
            peak_temp_c: 25.0,
            temp_rise_c_per_min: 0.0,
            valve_pop_burst_count: 0,
            valve_vent_detected: false,
            rack_cells: Vec::new(),
            ae_rms_trend_norm: Vec::new(),
            spectrum_bins_norm: Vec::new(),
        }
    }

    #[must_use]
    pub fn has_telemetry(&self) -> bool {
        !self.rack_cells.is_empty()
            || !self.ae_rms_trend_norm.is_empty()
            || !self.spectrum_bins_norm.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BessMonitorRenderStats {
    pub total_commands: usize,
    pub rack_cells_rendered: usize,
    pub trend_points_rendered: usize,
    pub spectrum_bars_rendered: usize,
    pub within_budget: bool,
}
