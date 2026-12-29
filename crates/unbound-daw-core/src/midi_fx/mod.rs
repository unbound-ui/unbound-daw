pub mod ops;
pub mod types;
pub mod validate;

pub use ops::{
    MidiFxHistory, apply_midi_fx_command, load_project_midi_fx, redo_midi_fx_record,
    store_project_midi_fx, track_midi_fx_rack, undo_midi_fx_record,
};
pub use types::{
    ArpMode, ArpeggiatorParams, ChordPreset, ChordTriggerParams, MAX_ARP_OCTAVES,
    MAX_CHORD_INVERSION, MAX_CHORD_OFFSET_SEMITONES, MAX_CHORD_VOICES, MAX_GATE_RATIO,
    MAX_MIDI_FX_SLOTS, MAX_NOTE_REPEATS, MAX_STRUM_FRAMES, MAX_SWING_AMOUNT, MAX_VELOCITY_DECAY,
    MAX_VELOCITY_VALUE, MIDI_FX_RACK_EXTENSION_KEY, MIN_ARP_OCTAVES, MIN_CHORD_INVERSION,
    MIN_CHORD_OFFSET_SEMITONES, MIN_GATE_RATIO, MIN_SWING_AMOUNT, MIN_VELOCITY_VALUE,
    MidiFxCommand, MidiFxError, MidiFxKind, MidiFxParams, MidiFxSlot, MidiFxSlotId,
    MidiFxUndoRecord, NoteRepeatParams, PitchClass, ProjectMidiFxState, ScaleQuantizerParams,
    ScaleSnapMode, ScaleType, StrumDirection, SyncRate, TrackMidiFxRack, VelocityCurveMode,
    VelocityCurveParams,
};
pub use validate::{
    ensure_track_not_frozen, validate_arpeggiator_params, validate_chord_trigger_params,
    validate_finite_in_range, validate_midi_fx_params, validate_note_repeat_params,
    validate_project_midi_fx, validate_scale_quantizer_params, validate_track_midi_fx_rack,
    validate_velocity_curve_params,
};
