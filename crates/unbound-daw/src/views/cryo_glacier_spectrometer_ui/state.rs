#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CryoSpectrometerTab {
    TimeFrequencyWaterfall,
    StratumVelocityProfile,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CryoSpectrometerViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for CryoSpectrometerViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CryoEventMarkerVm {
    pub normalized_x: f32,
    pub category_label_zh: String,
    pub intensity_norm: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CryoStratumBarVm {
    pub stratum_id: u16,
    pub label_zh: String,
    pub thickness_ratio: f32,
    pub p_wave_speed_m_s: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CryoGlacierSpectrometerViewState {
    pub glacier_name_zh: String,
    pub active_station_zh: String,
    pub active_tab: CryoSpectrometerTab,
    pub sta_lta_ratio: f32,
    pub spectral_centroid_hz: f32,
    pub spectral_flatness: f32,
    pub active_layer_temp_c: f32,
    pub icequake_active: bool,
    pub calving_active: bool,
    pub tremor_active: bool,
    pub time_cols: usize,
    pub freq_rows: usize,
    pub normalized_cells: Vec<f32>,
    pub event_markers: Vec<CryoEventMarkerVm>,
    pub strata_bars: Vec<CryoStratumBarVm>,
}

impl CryoGlacierSpectrometerViewState {
    pub fn empty() -> Self {
        Self {
            glacier_name_zh: String::from("待接入极地冰川监测区"),
            active_station_zh: String::from("未选择台站"),
            active_tab: CryoSpectrometerTab::TimeFrequencyWaterfall,
            sta_lta_ratio: 0.0,
            spectral_centroid_hz: 0.0,
            spectral_flatness: 0.0,
            active_layer_temp_c: 0.0,
            icequake_active: false,
            calving_active: false,
            tremor_active: false,
            time_cols: 0,
            freq_rows: 0,
            normalized_cells: Vec::new(),
            event_markers: Vec::new(),
            strata_bars: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CryoSpectrometerRenderStats {
    pub total_commands: usize,
    pub cells_rendered: usize,
    pub markers_rendered: usize,
    pub within_budget: bool,
}
