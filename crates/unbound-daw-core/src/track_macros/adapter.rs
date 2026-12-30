use crate::id::{PatchNodeId, TrackId};
use crate::patch::{NonEmptyString, ParamKey, PatchGraph};
use crate::preset_library::{PresetEnvelopeV1, PresetPayload};
use crate::sampler_mastering::{
    MACRO_SLOT_COUNT, MacroBankSpec, MacroBinding, MacroCurve, MacroSlot, validate_macro_bank,
};

use super::types::{
    MAX_BINDINGS_PER_MACRO, MAX_MACRO_NORM, MIN_MACRO_NORM, PhysicalValueRange,
    TRACK_MACRO_SLOT_COUNT, TrackMacroBankSpec, TrackMacroBindingSpec, TrackMacroError,
    TrackMacroSlotSpec,
};
use super::validate::validate_track_macro_bank;

fn required_non_empty(raw: &str) -> Result<NonEmptyString, TrackMacroError> {
    NonEmptyString::new(raw).map_err(|err| TrackMacroError::InvalidExtensionPayload {
        reason: err.to_string(),
    })
}

pub fn build_empty_track_macro_bank(
    track_id: TrackId,
) -> Result<TrackMacroBankSpec, TrackMacroError> {
    let slot_labels = [
        "宏控 1", "宏控 2", "宏控 3", "宏控 4", "宏控 5", "宏控 6", "宏控 7", "宏控 8",
    ];
    let mut slots_vec = Vec::with_capacity(TRACK_MACRO_SLOT_COUNT);
    for (idx, label) in slot_labels.iter().enumerate() {
        let index =
            u8::try_from(idx).map_err(|_| TrackMacroError::InvalidSlotIndex { index: u8::MAX })?;
        slots_vec.push(TrackMacroSlotSpec {
            index,
            label: required_non_empty(label)?,
            value_norm: MIN_MACRO_NORM,
            default_norm: MIN_MACRO_NORM,
            bipolar_display: false,
            midi_cc: None,
            bindings: Vec::new(),
        });
    }
    let slots: [TrackMacroSlotSpec; TRACK_MACRO_SLOT_COUNT] =
        slots_vec
            .try_into()
            .map_err(|_| TrackMacroError::InvalidExtensionPayload {
                reason: "failed to build fixed 8-slot track macro bank".to_string(),
            })?;
    let bank = TrackMacroBankSpec { track_id, slots };
    validate_track_macro_bank(&bank, None)?;
    Ok(bank)
}

pub fn resolve_target_node_for_param(
    patch: &PatchGraph,
    param_key: &ParamKey,
    fallback_node_id: PatchNodeId,
) -> PatchNodeId {
    if let Some((&node_id, _)) = patch
        .nodes
        .iter()
        .find(|(id, node)| **id != patch.output_node && node.params.contains_key(param_key))
    {
        return node_id;
    }

    if let Some((prefix, suffix)) = param_key.as_str().split_once('.') {
        if let Some((&node_id, _)) = patch.nodes.iter().find(|(id, node)| {
            **id != patch.output_node
                && node.kind.as_str().contains(prefix)
                && node.params.keys().any(|k| k.as_str() == suffix)
        }) {
            return node_id;
        }
        if let Some((&node_id, _)) = patch
            .nodes
            .iter()
            .find(|(id, node)| **id != patch.output_node && node.kind.as_str().contains(prefix))
        {
            return node_id;
        }
        if let Some((&node_id, _)) = patch.nodes.iter().find(|(id, node)| {
            **id != patch.output_node && node.params.keys().any(|k| k.as_str() == suffix)
        }) {
            return node_id;
        }
    }

    if let Some((&node_id, _)) = patch
        .nodes
        .iter()
        .find(|(_, node)| node.params.contains_key(param_key))
    {
        return node_id;
    }

    if let Some(&first_non_output) = patch.nodes.keys().find(|&&id| id != patch.output_node) {
        return first_non_output;
    }

    fallback_node_id
}

pub fn convert_legacy_macro_bank(
    track_id: TrackId,
    default_node_id: PatchNodeId,
    legacy: &MacroBankSpec,
    patch: Option<&PatchGraph>,
) -> Result<TrackMacroBankSpec, TrackMacroError> {
    validate_macro_bank(legacy)
        .map_err(|source| TrackMacroError::LegacyMacroBankInvalid { source })?;

    let mut slots_vec = Vec::with_capacity(TRACK_MACRO_SLOT_COUNT);
    for slot in &legacy.slots {
        if slot.bindings.len() > MAX_BINDINGS_PER_MACRO {
            return Err(TrackMacroError::TooManyBindings {
                slot_index: slot.index,
                count: slot.bindings.len(),
                max: MAX_BINDINGS_PER_MACRO,
            });
        }
        let bipolar_display = !slot.bindings.is_empty()
            && slot
                .bindings
                .iter()
                .all(|binding| binding.curve == MacroCurve::Bipolar);

        let mut bindings = Vec::with_capacity(slot.bindings.len());
        for legacy_binding in &slot.bindings {
            let node_id = match patch {
                Some(graph) => resolve_target_node_for_param(
                    graph,
                    &legacy_binding.target_param,
                    default_node_id,
                ),
                None => default_node_id,
            };
            bindings.push(TrackMacroBindingSpec {
                node_id,
                param_key: legacy_binding.target_param.clone(),
                range_start_norm: MIN_MACRO_NORM,
                range_end_norm: MAX_MACRO_NORM,
                curve: legacy_binding.curve,
                enabled: true,
                physical_range: Some(PhysicalValueRange {
                    min: legacy_binding.min_value,
                    max: legacy_binding.max_value,
                }),
            });
        }

        slots_vec.push(TrackMacroSlotSpec {
            index: slot.index,
            label: slot.name.clone(),
            value_norm: slot.value,
            default_norm: slot.value,
            bipolar_display,
            midi_cc: None,
            bindings,
        });
    }

    let slots: [TrackMacroSlotSpec; TRACK_MACRO_SLOT_COUNT] =
        slots_vec
            .try_into()
            .map_err(|_| TrackMacroError::InvalidExtensionPayload {
                reason: "failed to convert legacy macro bank into 8 slots".to_string(),
            })?;
    let bank = TrackMacroBankSpec { track_id, slots };
    validate_track_macro_bank(&bank, None)?;
    Ok(bank)
}

pub fn import_preset_macro_bank(
    track_id: TrackId,
    default_node_id: PatchNodeId,
    preset: &PresetEnvelopeV1,
) -> Result<TrackMacroBankSpec, TrackMacroError> {
    let (legacy_bank, patch) = match &preset.payload {
        PresetPayload::SynthPatch(payload) => (payload.macro_bank.as_ref(), Some(&payload.patch)),
        PresetPayload::DrumSamplerKit(payload) => (payload.macro_bank.as_ref(), None),
        PresetPayload::MasteringChain(payload) => (payload.macro_bank.as_ref(), None),
    };
    let legacy = legacy_bank.ok_or_else(|| TrackMacroError::PresetMissingMacroBank {
        preset_id: preset.metadata.id.as_str().to_string(),
    })?;
    convert_legacy_macro_bank(track_id, default_node_id, legacy, patch)
}

pub fn export_to_legacy_macro_bank(
    bank: &TrackMacroBankSpec,
) -> Result<MacroBankSpec, TrackMacroError> {
    validate_track_macro_bank(bank, None)?;

    let mut slots_vec = Vec::with_capacity(MACRO_SLOT_COUNT);
    for slot in &bank.slots {
        let mut bindings = Vec::with_capacity(slot.bindings.len());
        for binding in &slot.bindings {
            let (min_value, max_value) = match binding.physical_range {
                Some(range) => (range.min, range.max),
                None => (
                    binding.range_start_norm.min(binding.range_end_norm),
                    binding.range_start_norm.max(binding.range_end_norm),
                ),
            };
            bindings.push(MacroBinding {
                target_param: binding.param_key.clone(),
                min_value,
                max_value,
                curve: binding.curve,
            });
        }
        slots_vec.push(MacroSlot {
            index: slot.index,
            name: slot.label.clone(),
            value: slot.value_norm,
            bindings,
        });
    }

    let slots: [MacroSlot; MACRO_SLOT_COUNT] =
        slots_vec
            .try_into()
            .map_err(|_| TrackMacroError::InvalidExtensionPayload {
                reason: "failed to export 8-slot legacy macro bank".to_string(),
            })?;
    let legacy = MacroBankSpec { slots };
    validate_macro_bank(&legacy)
        .map_err(|source| TrackMacroError::LegacyMacroBankInvalid { source })?;
    Ok(legacy)
}
