use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const EDL_AAF_SCHEMA_KEY: &str = "edl_aaf_interchange_model_v1";
pub const MAX_INTERCHANGE_EVENTS: usize = 32_768;
pub const MAX_FOLEY_MARKERS: usize = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EditEventNumber(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FoleyMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterchangeFormat {
    Cmx3600Edl,
    AafManifestV1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackLaneKind {
    Video,
    Dialogue,
    Adr,
    Foley,
    Ambience,
    Music,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransitionKind {
    Cut,
    Dissolve { duration_frames: u32 },
    Wipe { code: u16, duration_frames: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterchangeEditEvent {
    pub event_no: EditEventNumber,
    pub reel: String,
    pub lane: TrackLaneKind,
    pub channel_mask: u16,
    pub transition: TransitionKind,
    pub src_in_frames: u64,
    pub src_out_frames: u64,
    pub rec_in_frames: u64,
    pub rec_out_frames: u64,
    pub clip_name: String,
    pub comment: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FoleyLayerKind {
    Footsteps,
    Cloth,
    Props,
    Impacts,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoleyLayerMarker {
    pub marker_id: FoleyMarkerId,
    pub rec_frame: u64,
    pub duration_frames: u32,
    pub layer: FoleyLayerKind,
    pub ucs_category: String,
    pub label: String,
    pub confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterchangeDocument {
    pub schema_key: String,
    pub format: InterchangeFormat,
    pub title: String,
    pub drop_frame: bool,
    pub fps_num: u32,
    pub fps_den: u32,
    pub events: BTreeMap<EditEventNumber, InterchangeEditEvent>,
    pub foley_markers: BTreeMap<FoleyMarkerId, FoleyLayerMarker>,
    pub source_reels: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConformChangeKind {
    Added,
    Removed,
    Slipped { delta_src_frames: i64 },
    Shifted { delta_rec_frames: i64 },
    Retimed { old_len_frames: u64, new_len_frames: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConformDiffItem {
    pub event_no: EditEventNumber,
    pub clip_name: String,
    pub kind: ConformChangeKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConformDiffReport {
    pub added_count: usize,
    pub removed_count: usize,
    pub slipped_count: usize,
    pub shifted_count: usize,
    pub retimed_count: usize,
    pub items: Vec<ConformDiffItem>,
}
