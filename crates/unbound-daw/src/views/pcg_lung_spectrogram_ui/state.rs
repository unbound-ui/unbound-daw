pub const PCG_LUNG_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_TIME_COLS: usize = 32;
pub const MAX_FREQ_ROWS: usize = 24;
pub const MAX_HEART_MARKERS: usize = 24;
pub const MAX_ENVELOPE_SAMPLES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PcgLungViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardiacEventMarkerVm {
    pub normalized_x: f32,
    pub is_first_heart_sound: bool,
    pub amplitude_norm: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PcgLungSpectrogramViewState {
    pub active_site_label_zh: String,
    pub filter_mode_label_zh: String,
    pub heart_rate_bpm: f32,
    pub murmur_energy_ratio: f32,
    pub signal_quality_index: f32,
    pub wheeze_active: bool,
    pub crackle_count: u32,
    pub time_cols: usize,
    pub freq_rows: usize,
    pub normalized_cells: Vec<f32>,
    pub cardiac_envelope_norm: Vec<f32>,
    pub heart_markers: Vec<CardiacEventMarkerVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcgLungRenderStats {
    pub total_commands: usize,
    pub cells_rendered: usize,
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
