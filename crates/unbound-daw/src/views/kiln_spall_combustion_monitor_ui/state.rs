pub const KILN_MONITOR_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_SHELL_ZONES_RENDERED: usize = 48;
pub const MAX_SPECTRUM_BARS_RENDERED: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KilnMonitorTab {
    ShellCircumferentialMap,
    BurnerAcousticSpectrum,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KilnMonitorViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for KilnMonitorViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KilnSpallCombustionViewState {
    pub kiln_name_zh: String,
    pub active_tab: KilnMonitorTab,
    pub impact_rate_per_rev: f32,
    pub remaining_brick_ratio: f32,
    pub shell_peak_temp_c: f32,
    pub burner_rms_db: f32,
    pub burner_surge_active: bool,
    pub severity_label_zh: String,
    pub spectrum_bins_norm: Vec<f32>,
    pub shell_zone_heat_norm: Vec<f32>,
}

impl KilnSpallCombustionViewState {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            kiln_name_zh: String::new(),
            active_tab: KilnMonitorTab::ShellCircumferentialMap,
            impact_rate_per_rev: 0.0,
            remaining_brick_ratio: 0.0,
            shell_peak_temp_c: 0.0,
            burner_rms_db: 0.0,
            burner_surge_active: false,
            severity_label_zh: String::new(),
            spectrum_bins_norm: Vec::new(),
            shell_zone_heat_norm: Vec::new(),
        }
    }

    #[must_use]
    pub fn has_telemetry(&self) -> bool {
        !self.shell_zone_heat_norm.is_empty() || !self.spectrum_bins_norm.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KilnMonitorRenderStats {
    pub total_commands: usize,
    pub zones_rendered: usize,
    pub spectrum_bars_rendered: usize,
    pub within_budget: bool,
}
