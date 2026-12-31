use thiserror::Error;

pub const SCENE_GRID_MAX_DRAW_PRIMITIVES: usize = 1150;
pub const SCENE_GRID_VISIBLE_TRACK_CAP: usize = 8;
pub const SCENE_GRID_VISIBLE_SCENE_CAP: usize = 16;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SceneGridUiError {
    #[error("场景矩阵图元数量超限：{count}（预算上限 {limit}）")]
    PrimitiveBudgetExceeded { count: usize, limit: usize },
    #[error("视口尺寸非法：{width}x{height}")]
    InvalidViewport { width: u32, height: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellPlaybackState {
    Empty,
    Recording,
    Overdub,
    Playing,
    Queued,
    Stopped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneGridCellView {
    pub track_index: usize,
    pub scene_index: usize,
    pub label: String,
    pub state_key: &'static str,
    pub countdown_0_to_1: f32,
    pub active: bool,
    pub queued: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneGridSnapshot {
    pub title_key: &'static str,
    pub track_count: usize,
    pub scene_count: usize,
    pub active_scene_index: Option<usize>,
    pub cells: Vec<SceneGridCellView>,
    pub armed_tracks: Vec<bool>,
    pub muted_tracks: Vec<bool>,
    pub soloed_tracks: Vec<bool>,
}

impl Default for SceneGridSnapshot {
    fn default() -> Self {
        Self {
            title_key: "panel_title",
            track_count: 4,
            scene_count: 4,
            active_scene_index: None,
            cells: Vec::new(),
            armed_tracks: vec![false; 4],
            muted_tracks: vec![false; 4],
            soloed_tracks: vec![false; 4],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneGridRenderReport {
    pub primitive_count: usize,
    pub rect_count: usize,
    pub text_count: usize,
    pub progress_count: usize,
    pub theme_token_refs: usize,
    pub rgba_literal_count: usize,
}

#[must_use]
pub fn classify_cell_state(state_key: &str) -> CellPlaybackState {
    match state_key {
        "state_recording" | "recording" => CellPlaybackState::Recording,
        "state_overdub" | "overdub" => CellPlaybackState::Overdub,
        "state_playing" | "playing" => CellPlaybackState::Playing,
        "state_queued" | "queued" => CellPlaybackState::Queued,
        "state_stopped" | "stopped" => CellPlaybackState::Stopped,
        _ => CellPlaybackState::Empty,
    }
}

#[must_use]
pub fn canonical_state_key(state_key: &str) -> &'static str {
    match classify_cell_state(state_key) {
        CellPlaybackState::Empty => "state_empty",
        CellPlaybackState::Recording => "state_recording",
        CellPlaybackState::Overdub => "state_overdub",
        CellPlaybackState::Playing => "state_playing",
        CellPlaybackState::Queued => "state_queued",
        CellPlaybackState::Stopped => "state_stopped",
    }
}

#[must_use]
pub fn clamp_countdown(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

#[must_use]
pub fn track_indicator_counts(snapshot: &SceneGridSnapshot) -> (usize, usize, usize) {
    let armed = snapshot
        .armed_tracks
        .iter()
        .copied()
        .filter(|flag| *flag)
        .count();
    let muted = snapshot
        .muted_tracks
        .iter()
        .copied()
        .filter(|flag| *flag)
        .count();
    let soloed = snapshot
        .soloed_tracks
        .iter()
        .copied()
        .filter(|flag| *flag)
        .count();
    (armed, muted, soloed)
}
