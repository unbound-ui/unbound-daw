use std::collections::BTreeMap;

use thiserror::Error;

use crate::modular_patch_graph::model::{
    MACRO_SLOT_COUNT, MacroBinding, MacroCurve, MacroSlot, ModuleId, ModuleInstance,
};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum MacroError {
    #[error("macro slot index mismatch: expected {expected}, found {found}")]
    SlotIndexMismatch { expected: u8, found: u8 },
    #[error("macro slot {slot_index} value {value} is out of normalized range 0.0..=1.0")]
    SlotValueOutOfRange { slot_index: u8, value: f32 },
    #[error("macro slot {slot_index} binding {binding_index} has empty param_key")]
    EmptyParamKey {
        slot_index: u8,
        binding_index: usize,
    },
    #[error(
        "macro slot {slot_index} binding {binding_index} targets missing module {target_module:?}"
    )]
    MissingTargetModule {
        slot_index: u8,
        binding_index: usize,
        target_module: ModuleId,
    },
    #[error("macro slot {slot_index} binding {binding_index} has non-finite range bounds")]
    NonFiniteRange {
        slot_index: u8,
        binding_index: usize,
    },
    #[error(
        "macro slot {slot_index} binding {binding_index} violates monotonicity: min {min_value} > max {max_value}"
    )]
    NonMonotonicRange {
        slot_index: u8,
        binding_index: usize,
        min_value: f32,
        max_value: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedMacroTarget {
    pub slot_index: u8,
    pub target_module: ModuleId,
    pub param_key: String,
    pub mapped_value: f32,
}

pub fn normalize_macro_input(value: f32) -> Option<f32> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return None;
    }
    Some(value)
}

pub fn evaluate_macro_curve(normalized: f32, curve: MacroCurve) -> f32 {
    let t = normalized.clamp(0.0, 1.0);
    match curve {
        MacroCurve::Linear => t,
        MacroCurve::Exponential => t * t,
        MacroCurve::Logarithmic => t.sqrt(),
    }
}

pub fn validate_macro_binding(
    slot_index: u8,
    binding_index: usize,
    binding: &MacroBinding,
    modules: Option<&BTreeMap<ModuleId, ModuleInstance>>,
) -> Result<(), MacroError> {
    if binding.param_key.trim().is_empty() {
        return Err(MacroError::EmptyParamKey {
            slot_index,
            binding_index,
        });
    }
    if !binding.min_value.is_finite() || !binding.max_value.is_finite() {
        return Err(MacroError::NonFiniteRange {
            slot_index,
            binding_index,
        });
    }
    if binding.min_value > binding.max_value {
        return Err(MacroError::NonMonotonicRange {
            slot_index,
            binding_index,
            min_value: binding.min_value,
            max_value: binding.max_value,
        });
    }
    if let Some(module_map) = modules
        && !module_map.contains_key(&binding.target_module)
    {
        return Err(MacroError::MissingTargetModule {
            slot_index,
            binding_index,
            target_module: binding.target_module,
        });
    }
    Ok(())
}

pub fn validate_macro_slot(
    expected_index: u8,
    slot: &MacroSlot,
    modules: Option<&BTreeMap<ModuleId, ModuleInstance>>,
) -> Result<(), MacroError> {
    if slot.index != expected_index {
        return Err(MacroError::SlotIndexMismatch {
            expected: expected_index,
            found: slot.index,
        });
    }
    if normalize_macro_input(slot.value).is_none() {
        return Err(MacroError::SlotValueOutOfRange {
            slot_index: slot.index,
            value: slot.value,
        });
    }
    for (binding_index, binding) in slot.bindings.iter().enumerate() {
        validate_macro_binding(slot.index, binding_index, binding, modules)?;
    }
    Ok(())
}

pub fn validate_macro_bank(
    macros: &[MacroSlot; MACRO_SLOT_COUNT],
    modules: Option<&BTreeMap<ModuleId, ModuleInstance>>,
) -> Result<(), MacroError> {
    for (idx, slot) in macros.iter().enumerate() {
        let expected_index = u8::try_from(idx).unwrap_or(u8::MAX);
        validate_macro_slot(expected_index, slot, modules)?;
    }
    Ok(())
}

pub fn evaluate_macro_binding(
    slot_index: u8,
    binding_index: usize,
    normalized_value: f32,
    binding: &MacroBinding,
) -> Result<f32, MacroError> {
    let Some(t) = normalize_macro_input(normalized_value) else {
        return Err(MacroError::SlotValueOutOfRange {
            slot_index,
            value: normalized_value,
        });
    };
    validate_macro_binding(slot_index, binding_index, binding, None)?;
    let shaped = evaluate_macro_curve(t, binding.curve);
    let span = binding.max_value - binding.min_value;
    let mapped = binding.min_value + span * shaped;
    if !mapped.is_finite() {
        return Err(MacroError::NonFiniteRange {
            slot_index,
            binding_index,
        });
    }
    Ok(mapped.clamp(binding.min_value, binding.max_value))
}

pub fn evaluate_macro_slot(slot: &MacroSlot) -> Result<Vec<EvaluatedMacroTarget>, MacroError> {
    validate_macro_slot(slot.index, slot, None)?;
    let mut results = Vec::with_capacity(slot.bindings.len());
    for (binding_index, binding) in slot.bindings.iter().enumerate() {
        let mapped_value = evaluate_macro_binding(slot.index, binding_index, slot.value, binding)?;
        results.push(EvaluatedMacroTarget {
            slot_index: slot.index,
            target_module: binding.target_module,
            param_key: binding.param_key.clone(),
            mapped_value,
        });
    }
    Ok(results)
}

pub fn evaluate_all_macros(
    macros: &[MacroSlot; MACRO_SLOT_COUNT],
) -> Result<Vec<EvaluatedMacroTarget>, MacroError> {
    validate_macro_bank(macros, None)?;
    let mut all = Vec::new();
    for slot in macros {
        all.extend(evaluate_macro_slot(slot)?);
    }
    Ok(all)
}
