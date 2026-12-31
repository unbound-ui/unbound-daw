use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const RIPPLE_MODEL_SCHEMA_KEY: &str = "ripple_edit_model_v1";
pub const MAX_RIPPLE_CLIPS_PER_TRACK: usize = 4096;
pub const MAX_UNDO_JOURNAL_ENTRIES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RippleTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RippleClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RippleGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RippleScope {
    Off,
    SingleTrack,
    LockedGroup(RippleGroupId),
    AllUnlockedTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleSpan {
    pub start_samples: u64,
    pub len_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RippleClipRecord {
    pub clip_id: RippleClipId,
    pub track_id: RippleTrackId,
    pub span: SampleSpan,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub locked: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RippleTrackState {
    pub track_id: RippleTrackId,
    pub group_id: Option<RippleGroupId>,
    pub ripple_protected: bool,
    pub clips: BTreeMap<RippleClipId, RippleClipRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RippleEditCommand {
    InsertGap {
        anchor_track: RippleTrackId,
        at_samples: u64,
        gap_samples: u64,
    },
    DeleteRange {
        anchor_track: RippleTrackId,
        range: SampleSpan,
    },
    SlipTrimEnd {
        track_id: RippleTrackId,
        clip_id: RippleClipId,
        delta_samples: i64,
    },
    MoveClip {
        track_id: RippleTrackId,
        clip_id: RippleClipId,
        new_start_samples: u64,
    },
    SplitClipAt {
        track_id: RippleTrackId,
        clip_id: RippleClipId,
        split_at_samples: u64,
        right_clip_id: RippleClipId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RippleClipDelta {
    pub track_id: RippleTrackId,
    pub clip_id: RippleClipId,
    pub before: Option<RippleClipRecord>,
    pub after: Option<RippleClipRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RippleTransaction {
    pub seq: u64,
    pub scope: RippleScope,
    pub deltas: Vec<RippleClipDelta>,
    pub affected_tracks: BTreeSet<RippleTrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RippleModelState {
    pub scope: RippleScope,
    pub tracks: BTreeMap<RippleTrackId, RippleTrackState>,
    pub journal: Vec<RippleTransaction>,
    pub next_seq: u64,
}
