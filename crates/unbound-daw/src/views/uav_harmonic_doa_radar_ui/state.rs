#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UavRadarTab {
    PolarDoaRadar,
    HarmonicCombSpectrum,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UavRadarViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for UavRadarViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UavRadarTargetVm {
    pub target_id: u64,
    pub label_zh: String,
    pub azimuth_deg: f32,
    pub normalized_range: f32,
    pub critical: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UavHarmonicDoaRadarViewState {
    pub zone_name_zh: String,
    pub active_tab: UavRadarTab,
    pub detected_bpf_hz: f32,
    pub comb_snr_db: f32,
    pub azimuth_deg: f32,
    pub estimated_range_m: f32,
    pub matched_harmonics: u8,
    pub alert_active: bool,
    pub spectrum_bins_norm: Vec<f32>,
    pub targets: Vec<UavRadarTargetVm>,
}

impl UavHarmonicDoaRadarViewState {
    pub fn empty() -> Self {
        Self {
            zone_name_zh: String::from("待接入低空防区"),
            active_tab: UavRadarTab::PolarDoaRadar,
            detected_bpf_hz: 0.0,
            comb_snr_db: 0.0,
            azimuth_deg: 0.0,
            estimated_range_m: 0.0,
            matched_harmonics: 0,
            alert_active: false,
            spectrum_bins_norm: Vec::new(),
            targets: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UavRadarRenderStats {
    pub total_commands: usize,
    pub targets_rendered: usize,
    pub bins_rendered: usize,
    pub within_budget: bool,
}
