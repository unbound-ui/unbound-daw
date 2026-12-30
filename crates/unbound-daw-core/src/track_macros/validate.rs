use std::collections::BTreeSet;

use crate::model::{Project, Track};

use super::types::{
    MAX_BINDINGS_PER_MACRO, MAX_MACRO_NORM, MAX_MIDI_CC, MIN_MACRO_NORM, PhysicalValueRange,
    ProjectTrackMacrosState, TRACK_MACRO_SLOT_COUNT, TrackMacroBankSpec, TrackMacroBindingSpec,
    TrackMacroError, TrackMacroSlotSpec,
};

pub fn validate_norm_value(field: &'static str, value: f64) -> Result<(), TrackMacroError> {
    if !value.is_finite() {
        return Err(TrackMacroError::NonFiniteFloat { field, value });
    }
    if !(MIN_MACRO_NORM..=MAX_MACRO_NORM).contains(&value) {
        return Err(TrackMacroError::FloatOutOfRange {
            field,
            value,
            min: MIN_MACRO_NORM,
            max: MAX_MACRO_NORM,
        });
    }
    Ok(())
}

pub fn validate_physical_range(range: PhysicalValueRange) -> Result<(), TrackMacroError> {
    if !range.min.is_finite() || !range.max.is_finite() || range.min > range.max {
        return Err(TrackMacroError::InvalidPhysicalRange {
            min: range.min,
            max: range.max,
        });
    }
    Ok(())
}

pub fn validate_track_macro_binding(
    binding: &TrackMacroBindingSpec,
    track: Option<&Track>,
) -> Result<(), TrackMacroError> {
    validate_norm_value("binding.range_start_norm", binding.range_start_norm)?;
    validate_norm_value("binding.range_end_norm", binding.range_end_norm)?;
    if let Some(physical_range) = binding.physical_range {
        validate_physical_range(physical_range)?;
    }
    if let Some(track) = track
        && !track.patch.nodes.contains_key(&binding.node_id)
    {
        return Err(TrackMacroError::PatchNodeNotFound {
            track_id: track.id,
            node_id: binding.node_id,
        });
    }
    Ok(())
}

pub fn validate_track_macro_slot(
    expected_index: u8,
    slot: &TrackMacroSlotSpec,
    track: Option<&Track>,
) -> Result<(), TrackMacroError> {
    if usize::from(slot.index) >= TRACK_MACRO_SLOT_COUNT {
        return Err(TrackMacroError::InvalidSlotIndex { index: slot.index });
    }
    if slot.index != expected_index {
        return Err(TrackMacroError::SlotIndexMismatch {
            expected: expected_index,
            actual: slot.index,
        });
    }
    validate_norm_value("slot.value_norm", slot.value_norm)?;
    validate_norm_value("slot.default_norm", slot.default_norm)?;
    if let Some(cc) = slot.midi_cc
        && cc > MAX_MIDI_CC
    {
        return Err(TrackMacroError::InvalidMidiCc { cc });
    }
    if slot.bindings.len() > MAX_BINDINGS_PER_MACRO {
        return Err(TrackMacroError::TooManyBindings {
            slot_index: slot.index,
            count: slot.bindings.len(),
            max: MAX_BINDINGS_PER_MACRO,
        });
    }
    let mut seen_targets = BTreeSet::new();
    for binding in &slot.bindings {
        if !seen_targets.insert((binding.node_id, binding.param_key.as_str())) {
            return Err(TrackMacroError::DuplicateBindingTarget {
                slot_index: slot.index,
                node_id: binding.node_id,
                param_key: binding.param_key.as_str().to_string(),
            });
        }
        validate_track_macro_binding(binding, track)?;
    }
    Ok(())
}

pub fn validate_track_macro_bank(
    bank: &TrackMacroBankSpec,
    project: Option<&Project>,
) -> Result<(), TrackMacroError> {
    let track = if let Some(project) = project {
        let found = project
            .tracks
            .get(&bank.track_id)
            .ok_or(TrackMacroError::TrackNotFound(bank.track_id))?;
        Some(found)
    } else {
        None
    };

    for (idx, slot) in bank.slots.iter().enumerate() {
        let expected =
            u8::try_from(idx).map_err(|_| TrackMacroError::InvalidSlotIndex { index: u8::MAX })?;
        validate_track_macro_slot(expected, slot, track)?;
    }
    Ok(())
}

pub fn validate_project_track_macros(
    project: &Project,
    state: &ProjectTrackMacrosState,
) -> Result<(), TrackMacroError> {
    for (&track_id, bank) in &state.banks {
        if track_id != bank.track_id {
            return Err(TrackMacroError::TrackBankIdMismatch {
                key: track_id,
                spec: bank.track_id,
            });
        }
        validate_track_macro_bank(bank, Some(project))?;
    }
    Ok(())
}
