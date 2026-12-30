use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const PLAYLIST_VERSION_SCHEMA_KEY: &str = "playlist_version_planner_v1";
pub const MAX_VERSIONS_PER_TRACK: usize = 32;
pub const MAX_ITEMS_PER_VERSION: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PlaylistTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PlaylistVersionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PlaylistItemId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionClipPlacement {
    pub item_id: PlaylistItemId,
    pub source_tag: String,
    pub start_samples: u64,
    pub len_samples: u64,
    pub gain_millidb: i32,
    pub muted: bool,
    pub fade_curve_kind: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistVersionSnapshot {
    pub version_id: PlaylistVersionId,
    pub name: String,
    pub parent_version: Option<PlaylistVersionId>,
    pub pinned: bool,
    pub items: BTreeMap<PlaylistItemId, VersionClipPlacement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackPlaylistBank {
    pub track_id: PlaylistTrackId,
    pub active_version: PlaylistVersionId,
    pub versions: BTreeMap<PlaylistVersionId, PlaylistVersionSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionDiffKind {
    Added,
    Removed,
    Modified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionDiffEntry {
    pub item_id: PlaylistItemId,
    pub kind: VersionDiffKind,
    pub base_span: Option<(u64, u64)>,
    pub target_span: Option<(u64, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionDiffReport {
    pub track_id: PlaylistTrackId,
    pub base_version: PlaylistVersionId,
    pub target_version: PlaylistVersionId,
    pub entries: Vec<VersionDiffEntry>,
    pub changed_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotePlan {
    pub track_id: PlaylistTrackId,
    pub from_version: PlaylistVersionId,
    pub to_version: PlaylistVersionId,
    pub window_start: u64,
    pub window_len: u64,
    pub replaced_items: BTreeSet<PlaylistItemId>,
    pub inserted_items: Vec<VersionClipPlacement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistVersionStore {
    pub banks: BTreeMap<PlaylistTrackId, TrackPlaylistBank>,
    pub next_version_seq: u64,
}
