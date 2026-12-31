pub const MAX_DRAW2D_COMMANDS_W4: usize = 1150;
pub const MAX_GLACIER_STATIONS_RENDERED: usize = 32;
pub const MAX_CRYOSEISM_SPECTRUM_BINS: usize = 24;
pub const MAX_BUBBLE_SPECTRUM_BINS: usize = 24;

#[derive(Debug, Clone, PartialEq)]
pub struct GlacierRiftMonitorViewModel {
    pub site_name_zh: String,
    pub active_station_count: usize,
    pub latest_mw: f64,
    pub latest_depth_m: f64,
    pub latest_rms_s: f64,
    pub minnaert_peak_hz: f32,
    pub bubble_radius_mm: f64,
    pub melt_flux_kg_m2_s: f64,
    pub cryoseism_triggered: bool,
    pub bubble_burst_active: bool,
}

impl GlacierRiftMonitorViewModel {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            site_name_zh: String::new(),
            active_station_count: 0,
            latest_mw: 0.0,
            latest_depth_m: 0.0,
            latest_rms_s: 0.0,
            minnaert_peak_hz: 0.0,
            bubble_radius_mm: 0.0,
            melt_flux_kg_m2_s: 0.0,
            cryoseism_triggered: false,
            bubble_burst_active: false,
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.active_station_count == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlacierRiftRenderStats {
    pub background_commands: usize,
    pub header_commands: usize,
    pub kpi_commands: usize,
    pub stations_panel_commands: usize,
    pub cryoseism_panel_commands: usize,
    pub bubble_panel_commands: usize,
    pub footer_commands: usize,
    pub total_commands: usize,
    pub stations_rendered: usize,
    pub cryoseism_bars_rendered: usize,
    pub bubble_bars_rendered: usize,
    pub within_budget: bool,
}
