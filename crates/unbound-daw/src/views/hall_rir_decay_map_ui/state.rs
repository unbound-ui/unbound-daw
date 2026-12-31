pub const HALL_RIR_DECAY_MAP_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_RENDER_POINTS: usize = 64;
pub const MAX_RENDER_MODES: usize = 48;
pub const EDC_BIN_COUNT: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecayMapViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecayMapTab {
    OctaveDecayCurve,
    SeatHeatmap,
    RoomModalSpectrum,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HallPointMarkerVm {
    pub point_id: u32,
    pub zone_label: String,
    pub norm_x: f32,
    pub norm_y: f32,
    pub mid_t30_s: f32,
    pub c80_db: f32,
    pub sti_score: f32,
    pub inr_valid: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModeBarVm {
    pub freq_hz: f32,
    pub is_axial: bool,
    pub is_clustered: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HallRirDecayMapViewState {
    pub hall_title: String,
    pub active_tab: DecayMapTab,
    pub selected_band_index: usize,
    pub schroeder_freq_hz: f32,
    pub bonello_monotonic: bool,
    pub mid_t30_s: f32,
    pub mid_edt_s: f32,
    pub mid_c80_db: f32,
    pub mid_d50_ratio: f32,
    pub mean_sti: f32,
    pub edc_curve_db: [f32; EDC_BIN_COUNT],
    pub points: Vec<HallPointMarkerVm>,
    pub modes: Vec<ModeBarVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderStats {
    pub total_commands: usize,
    pub points_rendered: usize,
    pub modes_rendered: usize,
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

pub fn sanitize_edc_db(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-65.0, 0.0)
    } else {
        -60.0
    }
}
