pub const BOREHOLE_LOG_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_VDL_ROWS: usize = 32;
pub const MAX_VDL_COLS: usize = 24;
pub const MAX_STC_BINS: usize = 48;
pub const MAX_DEPTH_SAMPLES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoreholeLogTab {
    CblVdlImaging,
    StcSlownessMap,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoreholeLogViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthLogSampleVm {
    pub depth_m: f32,
    pub cbl_amplitude_norm: f32,
    pub bond_index: f32,
    pub dt_p_us_m: f32,
    pub dt_s_us_m: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoreholeCblVdlLogViewState {
    pub well_name_zh: String,
    pub active_tab: BoreholeLogTab,
    pub current_depth_m: f32,
    pub dt_compressional_us_m: f32,
    pub dt_shear_us_m: f32,
    pub current_bond_index: f32,
    pub current_cbl_mv: f32,
    pub mud_pulse_snr_db: f32,
    pub mud_frame_locked: bool,
    pub vdl_rows: usize,
    pub vdl_cols: usize,
    pub vdl_normalized_cells: Vec<f32>,
    pub stc_semblance_norm: Vec<f32>,
    pub depth_samples: Vec<DepthLogSampleVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoreholeLogRenderStats {
    pub total_commands: usize,
    pub cells_rendered: usize,
    pub depth_points_rendered: usize,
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
