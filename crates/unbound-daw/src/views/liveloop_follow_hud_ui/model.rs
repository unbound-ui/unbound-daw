use thiserror::Error;

pub const FOLLOW_HUD_MAX_DRAW_PRIMITIVES: usize = 950;
pub const SCENE_GRID_BUDGET_REFERENCE: usize = 1150;
pub const FOLLOW_HUD_JOINT_BUDGET_LIMIT: usize = 2400;
pub const FOLLOW_HUD_MIN_BPM: f32 = 20.0;
pub const FOLLOW_HUD_MAX_BPM: f32 = 300.0;
pub const FOLLOW_HUD_MIN_PEAK_DB: f32 = -60.0;
pub const FOLLOW_HUD_MAX_PEAK_DB: f32 = 6.0;
pub const FOLLOW_HUD_MAX_VISIBLE_QUEUE: usize = 16;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FollowHudUiError {
    #[error("跟拍 HUD 图元数量超限：{count}（预算上限 {limit}）")]
    PrimitiveBudgetExceeded { count: usize, limit: usize },
    #[error("视口尺寸非法：{width}x{height}")]
    InvalidViewport { width: u32, height: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowQueueItemView {
    pub scene_label: String,
    pub countdown_beats: f32,
    pub action_key: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowHudSnapshot {
    pub current_bpm: f32,
    pub target_bpm: f32,
    pub beat_in_bar: u8,
    pub time_sig_num: u8,
    pub beat_phase_0_to_1: f32,
    pub bar_phase_0_to_1: f32,
    pub locked: bool,
    pub looper_mode_key: &'static str,
    pub peak_out_db: f32,
    pub limiter_active: bool,
    pub sanitized_samples: u64,
    pub queue: Vec<FollowQueueItemView>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowHudRenderReport {
    pub primitive_count: usize,
    pub rect_count: usize,
    pub text_count: usize,
    pub bar_count: usize,
    pub theme_token_refs: usize,
    pub rgba_literal_count: usize,
}

#[must_use]
pub fn sanitize_bpm(raw: f32) -> f32 {
    if raw.is_finite() {
        raw.clamp(FOLLOW_HUD_MIN_BPM, FOLLOW_HUD_MAX_BPM)
    } else {
        120.0
    }
}

#[must_use]
pub fn sanitize_phase(raw: f32) -> f32 {
    if raw.is_finite() {
        raw.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[must_use]
pub fn sanitize_peak_db(raw: f32) -> f32 {
    if raw.is_finite() {
        raw.clamp(FOLLOW_HUD_MIN_PEAK_DB, FOLLOW_HUD_MAX_PEAK_DB)
    } else {
        FOLLOW_HUD_MIN_PEAK_DB
    }
}

#[must_use]
pub fn sanitize_countdown_beats(raw: f32) -> f32 {
    if raw.is_finite() {
        raw.clamp(0.0, 64.0)
    } else {
        0.0
    }
}

#[must_use]
pub fn peak_db_to_ratio(peak_db: f32) -> f32 {
    let clamped = sanitize_peak_db(peak_db);
    ((clamped - FOLLOW_HUD_MIN_PEAK_DB) / (FOLLOW_HUD_MAX_PEAK_DB - FOLLOW_HUD_MIN_PEAK_DB))
        .clamp(0.0, 1.0)
}

#[must_use]
pub fn normalized_time_sig_num(time_sig_num: u8) -> u8 {
    time_sig_num.clamp(1, 16)
}

#[must_use]
pub fn normalized_beat_in_bar(beat_in_bar: u8, time_sig_num: u8) -> u8 {
    let max_beats = normalized_time_sig_num(time_sig_num);
    beat_in_bar.clamp(1, max_beats)
}

impl Default for FollowHudSnapshot {
    fn default() -> Self {
        Self {
            current_bpm: 120.0,
            target_bpm: 120.0,
            beat_in_bar: 1,
            time_sig_num: 4,
            beat_phase_0_to_1: 0.0,
            bar_phase_0_to_1: 0.0,
            locked: true,
            looper_mode_key: "mode_idle",
            peak_out_db: -18.0,
            limiter_active: true,
            sanitized_samples: 0,
            queue: Vec::new(),
        }
    }
}
