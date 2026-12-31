pub const UAV_RADAR_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_RADAR_TARGETS: usize = 16;
pub const MAX_SPECTRUM_BINS: usize = 48;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UavRadarRenderStats {
    pub total_commands: usize,
    pub targets_rendered: usize,
    pub bins_rendered: usize,
    pub within_budget: bool,
}

pub fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

pub fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn sanitize_azimuth_deg(deg: f32) -> f32 {
    if !deg.is_finite() {
        return 0.0;
    }
    let mut wrapped = deg % 360.0;
    if wrapped > 180.0 {
        wrapped -= 360.0;
    } else if wrapped < -180.0 {
        wrapped += 360.0;
    }
    wrapped
}
