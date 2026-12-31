pub const W4_MAX_DRAW2D_COMMANDS: usize = 1150;
pub const W5_MAX_DRAW2D_COMMANDS: usize = 950;
pub const COMBINED_MAX_DRAW2D_COMMANDS: usize = 2100;

pub const MAX_THIRD_OCTAVE_BANDS: usize = 27;
pub const MAX_WIND_BINS: usize = 10;
pub const MAX_HEATMAP_COLS: usize = 24;
pub const MAX_HEATMAP_ROWS: usize = 16;
pub const MAX_MODULATION_POINTS: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindbladeViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TonalityStatusVm {
    BelowAudibility,
    Marginal,
    AudiblePenaltyRequired,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Iec61400BandVm {
    pub center_hz: f32,
    pub lwa_db: f32,
    pub peak_lwa_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindBinPointVm {
    pub wind_speed_ms: u8,
    pub lwa_db: f32,
    pub reference_limit_db: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindbladeAeroSpectrumViewState {
    pub turbine_label_zh: String,
    pub site_label_zh: String,
    pub apparent_sound_power_lwa_db: f32,
    pub tonal_audibility_db: f32,
    pub bpf_modulation_depth_db: f32,
    pub active_wind_bin_ms: u8,
    pub tonality_status: TonalityStatusVm,
    pub tip_vortex_index: f32,
    pub erosion_index: f32,
    pub icing_index: f32,
    pub hub_height_m: f32,
    pub rotor_diameter_m: f32,
    pub slant_distance_m: f32,
    pub ground_plate_correction_db: f32,
    pub air_density_kg_m3: f32,
    pub third_octave_bands: Vec<Iec61400BandVm>,
    pub wind_bin_curve: Vec<WindBinPointVm>,
    pub heatmap_cols: usize,
    pub heatmap_rows: usize,
    pub heatmap_cells: Vec<f32>,
    pub modulation_envelope_norm: Vec<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindbladeAeroRenderStats {
    pub total_commands: usize,
    pub bands_rendered: usize,
    pub wind_bins_rendered: usize,
    pub heatmap_cells_rendered: usize,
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
