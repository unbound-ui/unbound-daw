use crate::id::TrackId;
use crate::sampler_mastering::MacroCurve;

use super::types::{
    EvaluatedTrackMacroTarget, MAX_MACRO_NORM, MIN_MACRO_NORM, TRACK_MACRO_SLOT_COUNT,
    TrackMacroBankSpec, TrackMacroBindingSpec, TrackMacroError, TrackMacroSlotSpec,
};
use super::validate::{
    validate_norm_value, validate_track_macro_bank, validate_track_macro_binding,
    validate_track_macro_slot,
};

pub fn apply_macro_curve(value_norm: f64, curve: MacroCurve) -> f64 {
    let clamped = value_norm.clamp(MIN_MACRO_NORM, MAX_MACRO_NORM);
    let curved = match curve {
        MacroCurve::Linear => clamped,
        MacroCurve::Logarithmic => (1.0 + 9.0 * clamped).ln() / 10.0_f64.ln(),
        MacroCurve::Bipolar => {
            let signed = 2.0 * clamped - 1.0;
            0.5 + 0.5 * signed.signum() * signed.abs().powf(1.5)
        }
    };
    curved.clamp(MIN_MACRO_NORM, MAX_MACRO_NORM)
}

pub fn evaluate_track_macro_binding_norm(
    slot_index: u8,
    slot_value_norm: f64,
    binding: &TrackMacroBindingSpec,
) -> Result<f64, TrackMacroError> {
    if usize::from(slot_index) >= TRACK_MACRO_SLOT_COUNT {
        return Err(TrackMacroError::InvalidSlotIndex { index: slot_index });
    }
    validate_norm_value("slot.value_norm", slot_value_norm)?;
    validate_track_macro_binding(binding, None)?;

    let curved = apply_macro_curve(slot_value_norm, binding.curve);
    let span = binding.range_end_norm - binding.range_start_norm;
    let raw = binding.range_start_norm + span * curved;
    let low = binding.range_start_norm.min(binding.range_end_norm);
    let high = binding.range_start_norm.max(binding.range_end_norm);
    Ok(raw.clamp(low, high).clamp(MIN_MACRO_NORM, MAX_MACRO_NORM))
}

pub fn evaluate_track_macro_binding_physical(
    slot_index: u8,
    slot_value_norm: f64,
    binding: &TrackMacroBindingSpec,
) -> Result<Option<f64>, TrackMacroError> {
    let norm = evaluate_track_macro_binding_norm(slot_index, slot_value_norm, binding)?;
    let Some(range) = binding.physical_range else {
        return Ok(None);
    };
    if (range.max - range.min).abs() == 0.0 {
        return Ok(Some(range.min));
    }
    let physical = match binding.curve {
        MacroCurve::Logarithmic if range.min > 0.0 && range.max > 0.0 => {
            let linear_t = (binding.range_start_norm
                + (binding.range_end_norm - binding.range_start_norm) * slot_value_norm)
                .clamp(MIN_MACRO_NORM, MAX_MACRO_NORM);
            range.min * (range.max / range.min).powf(linear_t)
        }
        MacroCurve::Linear | MacroCurve::Logarithmic | MacroCurve::Bipolar => {
            range.min + (range.max - range.min) * norm
        }
    };
    Ok(Some(physical.clamp(range.min, range.max)))
}

pub fn evaluate_track_macro_slot(
    track_id: TrackId,
    slot: &TrackMacroSlotSpec,
) -> Result<Vec<EvaluatedTrackMacroTarget>, TrackMacroError> {
    validate_track_macro_slot(slot.index, slot, None)?;
    let mut results = Vec::with_capacity(slot.bindings.len());
    for binding in &slot.bindings {
        if !binding.enabled {
            continue;
        }
        let value_norm = evaluate_track_macro_binding_norm(slot.index, slot.value_norm, binding)?;
        let physical_value =
            evaluate_track_macro_binding_physical(slot.index, slot.value_norm, binding)?;
        results.push(EvaluatedTrackMacroTarget {
            track_id,
            slot_index: slot.index,
            node_id: binding.node_id,
            param_key: binding.param_key.clone(),
            value_norm,
            physical_value,
            inverted: binding.is_inverted(),
        });
    }
    Ok(results)
}

pub fn evaluate_track_macro_bank(
    bank: &TrackMacroBankSpec,
) -> Result<Vec<EvaluatedTrackMacroTarget>, TrackMacroError> {
    validate_track_macro_bank(bank, None)?;
    let mut results = Vec::new();
    for slot in &bank.slots {
        let mut slot_results = evaluate_track_macro_slot(bank.track_id, slot)?;
        results.append(&mut slot_results);
    }
    Ok(results)
}
