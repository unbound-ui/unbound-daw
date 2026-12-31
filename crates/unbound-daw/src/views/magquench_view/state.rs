use crate::views::magquench_view::copy::copy_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagquenchMonitorTab {
    SectorEventMap,
    AcousticEmissionSpectrum,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MagquenchMonitorViewport {
    pub width: f32,
    pub height: f32,
}

impl MagquenchMonitorViewport {
    pub const fn default_desktop() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MagquenchMonitorViewState {
    pub magnet_name_zh: String,
    pub active_tab: MagquenchMonitorTab,
    pub current_a: f32,
    pub felicity_ratio: f32,
    pub boiling_floor_db: f32,
    pub burst_count_block: u32,
    pub boiling_onset_active: bool,
    pub risk_label_zh: String,
    pub spectrum_bins_norm: Vec<f32>,
    pub sector_heat_norm: Vec<f32>,
}

impl MagquenchMonitorViewState {
    pub fn empty() -> Self {
        Self {
            magnet_name_zh: String::from("待接入超导磁体装置"),
            active_tab: MagquenchMonitorTab::SectorEventMap,
            current_a: 0.0,
            felicity_ratio: 1.0,
            boiling_floor_db: -90.0,
            burst_count_block: 0,
            boiling_onset_active: false,
            risk_label_zh: String::from(copy_text("risk_nominal")),
            spectrum_bins_norm: Vec::new(),
            sector_heat_norm: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MagquenchMonitorRenderStats {
    pub total_commands: usize,
    pub sectors_rendered: usize,
    pub spectrum_bars_rendered: usize,
    pub within_budget: bool,
}
