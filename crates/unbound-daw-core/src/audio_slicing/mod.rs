pub mod ops;
pub mod types;
pub mod validate;

pub use ops::{
    AudioSlicingHistory, apply_audio_slicing_command, clip_slice_plan, load_project_audio_slicing,
    redo_audio_slicing_record, store_project_audio_slicing, undo_audio_slicing_record,
};
pub use types::{
    AUDIO_SLICING_EXTENSION_KEY, AudioSlicePlan, AudioSlicingCommand, AudioSlicingError,
    AudioSlicingUndoRecord, AutoCrossfadeConfig, AutoCrossfadeCurve, BeatGridDivision,
    DEFAULT_DRUM_PAD_BASE_MIDI_KEY, DEFAULT_ZERO_CROSSING_SNAP_FRAMES,
    MAX_AUTO_CROSSFADE_OVERLAP_MS, MAX_DRUM_PAD_SLICES, MAX_EDGE_FADE_MS, MAX_EQUAL_DIVISIONS,
    MAX_SLICES_PER_PLAN, MAX_STRIP_DURATION_MS, MAX_STRIP_PAD_MS, MAX_STRIP_THRESHOLD_DB,
    MAX_TRANSIENT_GAP_MS, MAX_TRANSIENT_SENSITIVITY, MAX_ZERO_CROSSING_SNAP_FRAMES,
    MIN_EQUAL_DIVISIONS, MIN_STRIP_THRESHOLD_DB, MIN_TRANSIENT_GAP_MS, MIN_TRANSIENT_SENSITIVITY,
    ProjectAudioSlicingState, SliceMarker, SliceMarkerId, SliceMode, SliceToDrumPadSpec,
    SlicedAudioRegion, StripSilenceConfig,
};
pub use validate::{
    ensure_track_not_frozen, find_audio_clip_with_track, validate_audio_slice_plan,
    validate_auto_crossfade_config, validate_project_audio_slicing, validate_slice_markers,
    validate_slice_mode, validate_slice_to_drum_pad_spec, validate_sliced_audio_regions,
    validate_strip_silence_config,
};
