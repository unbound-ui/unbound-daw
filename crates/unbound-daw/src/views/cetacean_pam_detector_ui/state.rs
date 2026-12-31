pub const CETACEAN_PAM_VIEW_MAX_DRAW_COMMANDS: usize = 1150;
pub const MAX_TIME_ROWS: usize = 32;
pub const MAX_FREQ_COLS: usize = 32;
pub const MAX_TARGET_BLIPS: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PamDetectorViewport {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PamTargetBlipVm {
    pub bearing_deg: f32,
    pub normalized_range: f32,
    pub inside_exclusion: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CetaceanPamDetectorViewState {
    pub survey_site_zh: String,
    pub click_count: u32,
    pub estimated_ici_ms: f32,
    pub moan_energy_ratio: f32,
    pub exclusion_alert_active: bool,
    pub time_rows: usize,
    pub freq_cols: usize,
    pub normalized_cells: Vec<f32>,
    pub target_blips: Vec<PamTargetBlipVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PamDetectorRenderStats {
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
