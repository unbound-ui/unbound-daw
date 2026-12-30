use serde::{Deserialize, Serialize};

use crate::id::TrackId;

pub const MAX_AB_COMPENSATION_DB: f32 = 18.0;
pub const PEAK_DIFF_WARNING_THRESHOLD_DB: f32 = 1.0;
pub const TRUE_PEAK_CLIP_THRESHOLD_DBTP: f32 = -0.1;
pub const TAIL_TRUNCATION_TOLERANCE_MS: u32 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbListenSource {
    #[default]
    FrozenAudio,
    LiveSource,
}

impl AbListenSource {
    pub const fn toggled(self) -> Self {
        match self {
            Self::FrozenAudio => Self::LiveSource,
            Self::LiveSource => Self::FrozenAudio,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoudnessMatchedAbState {
    pub track_id: TrackId,
    pub active_source: AbListenSource,
    pub loudness_match_enabled: bool,
    pub frozen_lufs: f32,
    pub live_lufs: f32,
    pub frozen_true_peak_dbtp: f32,
    pub live_true_peak_dbtp: f32,
    pub frozen_tail_ms: u32,
    pub live_tail_ms: u32,
}

impl LoudnessMatchedAbState {
    pub fn new(
        track_id: TrackId,
        frozen_lufs: f32,
        live_lufs: f32,
        frozen_true_peak_dbtp: f32,
        live_true_peak_dbtp: f32,
        frozen_tail_ms: u32,
        live_tail_ms: u32,
    ) -> Self {
        Self {
            track_id,
            active_source: AbListenSource::FrozenAudio,
            loudness_match_enabled: true,
            frozen_lufs,
            live_lufs,
            frozen_true_peak_dbtp,
            live_true_peak_dbtp,
            frozen_tail_ms,
            live_tail_ms,
        }
    }

    pub fn compensation_gain_db(&self) -> f32 {
        if !self.loudness_match_enabled
            || !self.frozen_lufs.is_finite()
            || !self.live_lufs.is_finite()
        {
            return 0.0;
        }
        (self.live_lufs - self.frozen_lufs).clamp(-MAX_AB_COMPENSATION_DB, MAX_AB_COMPENSATION_DB)
    }

    pub fn toggle_source(&mut self) -> AbListenSource {
        self.active_source = self.active_source.toggled();
        self.active_source
    }

    pub fn set_loudness_match(&mut self, enabled: bool) {
        self.loudness_match_enabled = enabled;
    }

    pub fn difference_summary(&self) -> AbDifferenceSummary {
        compute_ab_difference_summary(self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbDifferenceSummary {
    pub loudness_delta_lu: f32,
    pub peak_delta_db: f32,
    pub tail_delta_ms: i32,
    pub compensation_gain_db: f32,
    pub peak_warning: bool,
    pub tail_truncated_warning: bool,
}

pub fn compute_ab_difference_summary(state: &LoudnessMatchedAbState) -> AbDifferenceSummary {
    let loudness_delta_lu = if state.frozen_lufs.is_finite() && state.live_lufs.is_finite() {
        state.frozen_lufs - state.live_lufs
    } else {
        0.0
    };
    let peak_delta_db =
        if state.frozen_true_peak_dbtp.is_finite() && state.live_true_peak_dbtp.is_finite() {
            state.frozen_true_peak_dbtp - state.live_true_peak_dbtp
        } else {
            0.0
        };
    let tail_delta_ms = i64::from(state.frozen_tail_ms) - i64::from(state.live_tail_ms);
    let tail_delta_ms = tail_delta_ms.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let compensation_gain_db = state.compensation_gain_db();
    let peak_warning = peak_delta_db.abs() > PEAK_DIFF_WARNING_THRESHOLD_DB
        || (state.frozen_true_peak_dbtp.is_finite()
            && state.frozen_true_peak_dbtp > TRUE_PEAK_CLIP_THRESHOLD_DBTP);
    let tail_truncated_warning = state
        .frozen_tail_ms
        .saturating_add(TAIL_TRUNCATION_TOLERANCE_MS)
        < state.live_tail_ms;
    AbDifferenceSummary {
        loudness_delta_lu,
        peak_delta_db,
        tail_delta_ms,
        compensation_gain_db,
        peak_warning,
        tail_truncated_warning,
    }
}
