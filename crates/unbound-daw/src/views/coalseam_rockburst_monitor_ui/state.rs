use crate::views::coalseam_rockburst_monitor_ui::copy::copy_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalseamMonitorTab {
    FractureSpectrum,
    EnergyTrend,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoalseamMonitorViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for CoalseamMonitorViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalseamRockburstMonitorViewState {
    pub workface_code: String,
    pub active_tab: CoalseamMonitorTab,
    pub b_value: f32,
    pub energy_index: f32,
    pub event_rate_per_hour: f32,
    pub sta_lta_ratio: f32,
    pub hazard_label_zh: String,
    pub burst_triggered: bool,
    pub spectrum_bins_norm: Vec<f32>,
}

impl CoalseamRockburstMonitorViewState {
    pub fn empty() -> Self {
        Self {
            workface_code: String::from("待接入工作面"),
            active_tab: CoalseamMonitorTab::FractureSpectrum,
            b_value: 0.0,
            energy_index: 0.0,
            event_rate_per_hour: 0.0,
            sta_lta_ratio: 0.0,
            hazard_label_zh: String::from(copy_text("grade_none")),
            burst_triggered: false,
            spectrum_bins_norm: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.spectrum_bins_norm.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoalseamMonitorRenderStats {
    pub total_commands: usize,
    pub bars_rendered: usize,
    pub within_budget: bool,
}
