#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VocalAlignCompareMode {
    Aligned,
    Original,
}

impl VocalAlignCompareMode {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Aligned => Self::Original,
            Self::Original => Self::Aligned,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientAnchor {
    pub id: u64,
    pub dub_track_index: usize,
    pub guide_frame: u64,
    pub dub_frame: u64,
    pub locked: bool,
}

impl TransientAnchor {
    #[must_use]
    pub fn offset_ms(&self, sample_rate: u32) -> f32 {
        let sr = sample_rate.max(1) as f64;
        let diff_frames = self.dub_frame as f64 - self.guide_frame as f64;
        ((diff_frames / sr) * 1000.0) as f32
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpCurvePoint {
    pub frame_ratio: f32,
    pub stretch_ratio: f32,
    pub pitch_shift_cents: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalAlignDubStripVm {
    pub track_label: String,
    pub raw_peaks: Vec<(f32, f32)>,
    pub aligned_peaks: Vec<(f32, f32)>,
    pub offset_ms_bins: Vec<f32>,
    pub warp_curve: Vec<WarpCurvePoint>,
    pub mean_residual_ms: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalAlignOverlayInput {
    pub guide_track_name: String,
    pub guide_peaks: Vec<(f32, f32)>,
    pub dub_tracks: Vec<VocalAlignDubStripVm>,
    pub total_frames: u64,
    pub visible_start_frame: u64,
    pub visible_end_frame: u64,
    pub sample_rate: u32,
    pub time_tightness: f32,
    pub pitch_tightness: f32,
    pub formant_preserve: f32,
    pub max_offset_ms: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalAlignCommitPayload {
    pub revision: u64,
    pub time_tightness: f32,
    pub pitch_tightness: f32,
    pub formant_preserve: f32,
    pub max_offset_ms: f32,
    pub anchors: Vec<TransientAnchor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalAlignUndoPayload {
    pub restored_revision: u64,
    pub is_redo: bool,
    pub time_tightness: f32,
    pub pitch_tightness: f32,
    pub formant_preserve: f32,
    pub max_offset_ms: f32,
    pub anchors: Vec<TransientAnchor>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VocalAlignActionEffect {
    StateUpdated,
    AutoAlignRequested {
        time_tightness: f32,
        pitch_tightness: f32,
        formant_preserve: f32,
        max_offset_ms: f32,
    },
    ApplyCommitted(VocalAlignCommitPayload),
    HistoryRestored(VocalAlignUndoPayload),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VocalAlignStateError {
    ReadOnlyMode,
    InvalidDubTrackIndex {
        index: usize,
        count: usize,
    },
    AnchorNotFound {
        anchor_id: u64,
    },
    AnchorLocked {
        anchor_id: u64,
    },
    DuplicateAnchorPosition {
        dub_track_index: usize,
        guide_frame: u64,
    },
    NoUndoAvailable,
    NoRedoAvailable,
    NoDubTracksLoaded,
}
