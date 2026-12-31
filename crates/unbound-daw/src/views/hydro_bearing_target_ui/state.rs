pub const HYDRO_BEARING_TARGET_MAX_DRAW_COMMANDS: usize = 950;
pub const HYDROSONAR_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;

pub const MAX_VISIBLE_BEARING_SECTORS: usize = 48;
pub const MAX_VISIBLE_TARGET_ROWS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BearingTargetViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BearingSectorVm {
    pub azimuth_deg: f32,
    pub energy_norm: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetTrackRowVm {
    pub target_id: String,
    pub target_name: String,
    pub bearing_deg: f32,
    pub range_m: f32,
    pub signal_excess_db: f32,
    pub radial_velocity_m_s: f32,
    pub motion_label_zh: String,
    pub detected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HydroBearingTargetViewState {
    pub mission_name: String,
    pub sectors: Vec<BearingSectorVm>,
    pub targets: Vec<TargetTrackRowVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BearingTargetRenderStats {
    pub total_commands: usize,
    pub rows_rendered: usize,
    pub within_budget: bool,
}
