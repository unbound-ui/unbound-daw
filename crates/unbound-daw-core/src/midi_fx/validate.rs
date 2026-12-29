use std::collections::BTreeSet;

use crate::id::TrackId;
use crate::midi_fx::types::{
    ArpeggiatorParams, ChordPreset, ChordTriggerParams, MAX_ARP_OCTAVES, MAX_CHORD_INVERSION,
    MAX_CHORD_OFFSET_SEMITONES, MAX_CHORD_VOICES, MAX_GATE_RATIO, MAX_MIDI_FX_SLOTS,
    MAX_NOTE_REPEATS, MAX_STRUM_FRAMES, MAX_SWING_AMOUNT, MAX_VELOCITY_DECAY, MAX_VELOCITY_VALUE,
    MIN_ARP_OCTAVES, MIN_CHORD_INVERSION, MIN_CHORD_OFFSET_SEMITONES, MIN_GATE_RATIO,
    MIN_SWING_AMOUNT, MIN_VELOCITY_VALUE, MidiFxError, MidiFxParams, MidiFxSlotId,
    NoteRepeatParams, ProjectMidiFxState, ScaleQuantizerParams, TrackMidiFxRack,
    VelocityCurveParams,
};
use crate::model::Project;

pub fn validate_finite_in_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), MidiFxError> {
    if !value.is_finite() || value < min || value > max {
        return Err(MidiFxError::InvalidFiniteRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn validate_arpeggiator_params(params: &ArpeggiatorParams) -> Result<(), MidiFxError> {
    if params.octaves < MIN_ARP_OCTAVES || params.octaves > MAX_ARP_OCTAVES {
        return Err(MidiFxError::InvalidIntRange {
            field: "octaves",
            value: i64::from(params.octaves),
            min: i64::from(MIN_ARP_OCTAVES),
            max: i64::from(MAX_ARP_OCTAVES),
        });
    }
    validate_finite_in_range("gate", params.gate, MIN_GATE_RATIO, MAX_GATE_RATIO)?;
    validate_finite_in_range("swing", params.swing, MIN_SWING_AMOUNT, MAX_SWING_AMOUNT)?;
    Ok(())
}

pub fn validate_chord_trigger_params(params: &ChordTriggerParams) -> Result<(), MidiFxError> {
    if params.inversion < MIN_CHORD_INVERSION || params.inversion > MAX_CHORD_INVERSION {
        return Err(MidiFxError::InvalidIntRange {
            field: "inversion",
            value: i64::from(params.inversion),
            min: i64::from(MIN_CHORD_INVERSION),
            max: i64::from(MAX_CHORD_INVERSION),
        });
    }
    if params.strum_frames > MAX_STRUM_FRAMES {
        return Err(MidiFxError::InvalidIntRange {
            field: "strum_frames",
            value: i64::from(params.strum_frames),
            min: 0,
            max: i64::from(MAX_STRUM_FRAMES),
        });
    }
    validate_finite_in_range(
        "velocity_decay",
        params.velocity_decay,
        0.0,
        MAX_VELOCITY_DECAY,
    )?;
    if params.preset == ChordPreset::Custom {
        if params.custom_offsets.is_empty() {
            return Err(MidiFxError::InvalidChordOffsets {
                reason: "custom offset table must not be empty",
            });
        }
        if params.custom_offsets.len() > MAX_CHORD_VOICES {
            return Err(MidiFxError::InvalidChordOffsets {
                reason: "custom offset table exceeds 8 voices",
            });
        }
        let mut seen = BTreeSet::new();
        for &offset in &params.custom_offsets {
            if !(MIN_CHORD_OFFSET_SEMITONES..=MAX_CHORD_OFFSET_SEMITONES).contains(&offset) {
                return Err(MidiFxError::InvalidChordOffsets {
                    reason: "custom offset semitone out of [-36, 36]",
                });
            }
            if !seen.insert(offset) {
                return Err(MidiFxError::InvalidChordOffsets {
                    reason: "duplicate semitone offset in custom chord table",
                });
            }
        }
    }
    Ok(())
}

pub fn validate_scale_quantizer_params(_params: &ScaleQuantizerParams) -> Result<(), MidiFxError> {
    Ok(())
}

pub fn validate_note_repeat_params(params: &NoteRepeatParams) -> Result<(), MidiFxError> {
    validate_finite_in_range("gate", params.gate, MIN_GATE_RATIO, MAX_GATE_RATIO)?;
    validate_finite_in_range("velocity_slope", params.velocity_slope, -1.0, 1.0)?;
    if params.max_repeats > MAX_NOTE_REPEATS {
        return Err(MidiFxError::InvalidIntRange {
            field: "max_repeats",
            value: i64::from(params.max_repeats),
            min: 0,
            max: i64::from(MAX_NOTE_REPEATS),
        });
    }
    Ok(())
}

pub fn validate_velocity_curve_params(params: &VelocityCurveParams) -> Result<(), MidiFxError> {
    validate_finite_in_range("curve_amount", params.curve_amount, -1.0, 1.0)?;
    validate_finite_in_range("randomize_amount", params.randomize_amount, 0.0, 1.0)?;
    if params.fixed_velocity < MIN_VELOCITY_VALUE || params.fixed_velocity > MAX_VELOCITY_VALUE {
        return Err(MidiFxError::InvalidIntRange {
            field: "fixed_velocity",
            value: i64::from(params.fixed_velocity),
            min: i64::from(MIN_VELOCITY_VALUE),
            max: i64::from(MAX_VELOCITY_VALUE),
        });
    }
    if params.in_min < MIN_VELOCITY_VALUE
        || params.in_max > MAX_VELOCITY_VALUE
        || params.in_min > params.in_max
    {
        return Err(MidiFxError::InvalidVelocityRange {
            field: "in_range",
            min: params.in_min,
            max: params.in_max,
        });
    }
    if params.out_min < MIN_VELOCITY_VALUE
        || params.out_max > MAX_VELOCITY_VALUE
        || params.out_min > params.out_max
    {
        return Err(MidiFxError::InvalidVelocityRange {
            field: "out_range",
            min: params.out_min,
            max: params.out_max,
        });
    }
    Ok(())
}

pub fn validate_midi_fx_params(params: &MidiFxParams) -> Result<(), MidiFxError> {
    match params {
        MidiFxParams::Arpeggiator(p) => validate_arpeggiator_params(p),
        MidiFxParams::ChordTrigger(p) => validate_chord_trigger_params(p),
        MidiFxParams::ScaleQuantizer(p) => validate_scale_quantizer_params(p),
        MidiFxParams::NoteRepeat(p) => validate_note_repeat_params(p),
        MidiFxParams::VelocityCurve(p) => validate_velocity_curve_params(p),
    }
}

pub fn validate_track_midi_fx_rack(
    track_id: TrackId,
    rack: &TrackMidiFxRack,
) -> Result<(), MidiFxError> {
    if rack.slots.len() > MAX_MIDI_FX_SLOTS {
        return Err(MidiFxError::RackCapacityExceeded {
            track_id,
            count: rack.slots.len(),
            max: MAX_MIDI_FX_SLOTS,
        });
    }
    let mut seen: BTreeSet<MidiFxSlotId> = BTreeSet::new();
    for slot in &rack.slots {
        if !seen.insert(slot.id) {
            return Err(MidiFxError::DuplicateSlotId {
                track_id,
                slot_id: slot.id,
            });
        }
        validate_midi_fx_params(&slot.params)?;
    }
    Ok(())
}

pub fn validate_project_midi_fx(
    project: &Project,
    state: &ProjectMidiFxState,
) -> Result<(), MidiFxError> {
    for (&track_id, rack) in &state.tracks {
        if !project.tracks.contains_key(&track_id) {
            return Err(MidiFxError::TrackNotFound { track_id });
        }
        validate_track_midi_fx_rack(track_id, rack)?;
    }
    Ok(())
}

pub fn ensure_track_not_frozen(project: &Project, track_id: TrackId) -> Result<(), MidiFxError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(MidiFxError::TrackNotFound { track_id })?;
    if track.freeze_state.is_frozen() {
        return Err(MidiFxError::TrackFrozenWriteProtected { track_id });
    }
    Ok(())
}
