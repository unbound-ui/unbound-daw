pub mod bounded_undo;
pub mod budget;
pub mod estimator;
pub mod peak_lru;
pub mod shared_project;
pub mod telemetry;

#[cfg(test)]
mod tests;

pub use bounded_undo::{
    AutomationLaneChange, AutomationLaneDelta, BoundedUndoArena, CompressedUndoDelta,
    DEFAULT_HOT_SNAPSHOT_COUNT, EntitySwap, FieldSwap, MidiClipChange, MidiClipDelta, TrackChange,
    TrackDelta, UndoEntryMetadata,
};
pub use budget::{
    DEFAULT_GLOBAL_HARD_CAP_BYTES, DEFAULT_GLOBAL_SOFT_CAP_BYTES, DEFAULT_PCM_CACHE_MAX_BYTES,
    DEFAULT_PEAK_CACHE_MAX_BYTES, DEFAULT_REDO_STACK_MAX_BYTES, DEFAULT_UNDO_STACK_MAX_BYTES,
    MemoryBudgetCategory, MemoryBudgetCenter, MemoryBudgetError, MemoryBudgetPolicy,
    MemoryTelemetryCounters,
};
pub use estimator::{
    ARC_CONTROL_BLOCK_BYTES, BTREE_ENTRY_OVERHEAD_BYTES, estimate_audio_asset_ref_bytes,
    estimate_audio_clip_bytes, estimate_automation_lane_bytes, estimate_automation_point_bytes,
    estimate_bus_send_bytes, estimate_extra_fields_bytes, estimate_freeze_state_bytes,
    estimate_group_bus_meta_bytes, estimate_json_value_bytes, estimate_midi_clip_bytes,
    estimate_midi_note_bytes, estimate_mixer_bus_bytes, estimate_modulation_route_bytes,
    estimate_modulator_bytes, estimate_param_value_bytes, estimate_patch_edge_bytes,
    estimate_patch_graph_bytes, estimate_patch_node_bytes, estimate_project_bytes,
    estimate_string_bytes, estimate_tempo_map_bytes, estimate_track_bytes,
    estimate_waveform_peaks_bytes,
};
pub use peak_lru::{PeakCacheEntry, PeakInsertReport, PeakLookupOutcome, WaveformPeakLruCache};
pub use shared_project::{ProjectMetadata, StructuralProjectSnapshot};
pub use telemetry::{MemoryBudgetSnapshot, MemoryPressureLevel};
