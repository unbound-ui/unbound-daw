pub mod bake;
pub mod capture;
pub mod dto;
pub mod error;
pub mod setlist;
pub mod snapshot;

#[cfg(test)]
mod tests;

pub use bake::{
    ArrangementBakeOptions, ArrangementBakePlan, ArrangementBakeReceipt, BakedArrangementClip,
    BakedClipPayload, TrackBakeRollbackDelta, apply_arrangement_bake_plan,
    build_arrangement_bake_plan, rollback_arrangement_bake,
};
pub use capture::{
    CaptureNormalizationReport, CapturedClipSegment, CapturedEventKind, CapturedPerformanceEvent,
    LiveCaptureStream, clamp_crossfade_pair,
};
pub use dto::{
    BRIDGE_SCHEMA_VERSION_V1, DEFAULT_CROSSFADE_TICKS, DEFAULT_UNCLOSED_TAIL_TICKS,
    LaunchQuantizeDto, MAX_CROSSFADE_TICKS, MidiNoteTemplate, SlotCatalog, SlotCoordinate,
    SlotMediaSource,
};
pub use error::SessionBridgeError;
pub use setlist::{
    LiveSetlist, SetlistController, SetlistEntry, SetlistProgress, SetlistTransitionAction,
    SetlistTransitionPolicy,
};
pub use snapshot::{
    MatrixCaptureInput, PerformanceSnapshot, SlotPlaybackState, TrackPerformanceState,
};
