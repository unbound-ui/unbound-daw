use serde::{Deserialize, Serialize};

use super::ab_audition::{
    SpectralDynamicsSlotState, SpectralDynamicsStudioState, validate_studio_state,
};
use super::dynamic_eq::DynamicEqNodeSpec;
use super::error::SpectralDynamicsModelError;
use super::presets::find_builtin_preset;
use super::resonance_suppressor::SpectralResonanceConfig;
use super::transient_shaper::MultibandTransientConfig;
use super::types::{AbComparisonSlot, AuditionListenMode};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SpectralDynamicsCommand {
    UpsertEqNode(DynamicEqNodeSpec),
    RemoveEqNode { node_id: u8 },
    SetResonanceConfig(SpectralResonanceConfig),
    SetTransientConfig(MultibandTransientConfig),
    SetSidechainFilter { hpf_hz: f64, lpf_hz: f64 },
    SetOutputTrimDb(f64),
    SwitchAbSlot(AbComparisonSlot),
    CopySlotAToB,
    CopySlotBToA,
    SwapAbSlots,
    SetAutoGainMatch(bool),
    SetBypass(bool),
    SetListenMode(AuditionListenMode),
    ApplyBuiltinPreset { preset_id: String },
    SaveCustomPreset { preset_id: String },
    LoadCustomPreset { preset_id: String },
    DeleteCustomPreset { preset_id: String },
    ReplaceActiveSlot(Box<SpectralDynamicsSlotState>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralDynamicsUndoRecord {
    pub command: SpectralDynamicsCommand,
    pub before_state: SpectralDynamicsStudioState,
    pub after_state: SpectralDynamicsStudioState,
}

pub fn apply_studio_command(
    state: &mut SpectralDynamicsStudioState,
    cmd: SpectralDynamicsCommand,
) -> Result<SpectralDynamicsUndoRecord, SpectralDynamicsModelError> {
    let before_state = state.clone();
    let mut next = state.clone();

    match &cmd {
        SpectralDynamicsCommand::UpsertEqNode(node) => {
            let slot = next.active_slot_state_mut();
            if let Some(existing) = slot
                .eq_nodes
                .iter_mut()
                .find(|existing| existing.node_id == node.node_id)
            {
                *existing = node.clone();
            } else {
                slot.eq_nodes.push(node.clone());
            }
            next.active_preset_id = None;
        }
        SpectralDynamicsCommand::RemoveEqNode { node_id } => {
            let slot = next.active_slot_state_mut();
            let before_len = slot.eq_nodes.len();
            slot.eq_nodes.retain(|node| node.node_id != *node_id);
            if slot.eq_nodes.len() == before_len {
                return Err(SpectralDynamicsModelError::EqNodeNotFound { node_id: *node_id });
            }
            next.active_preset_id = None;
        }
        SpectralDynamicsCommand::SetResonanceConfig(config) => {
            next.active_slot_state_mut().resonance = config.clone();
            next.active_preset_id = None;
        }
        SpectralDynamicsCommand::SetTransientConfig(config) => {
            next.active_slot_state_mut().transient = config.clone();
            next.active_preset_id = None;
        }
        SpectralDynamicsCommand::SetSidechainFilter { hpf_hz, lpf_hz } => {
            let slot = next.active_slot_state_mut();
            slot.sidechain_hpf_hz = *hpf_hz;
            slot.sidechain_lpf_hz = *lpf_hz;
            next.active_preset_id = None;
        }
        SpectralDynamicsCommand::SetOutputTrimDb(trim_db) => {
            next.active_slot_state_mut().output_trim_db = *trim_db;
            next.active_preset_id = None;
        }
        SpectralDynamicsCommand::SwitchAbSlot(slot) => {
            next.active_slot = *slot;
        }
        SpectralDynamicsCommand::CopySlotAToB => {
            next.copy_slot_a_to_b();
        }
        SpectralDynamicsCommand::CopySlotBToA => {
            next.copy_slot_b_to_a();
        }
        SpectralDynamicsCommand::SwapAbSlots => {
            next.swap_ab_slots();
        }
        SpectralDynamicsCommand::SetAutoGainMatch(enabled) => {
            next.auto_gain_match = *enabled;
        }
        SpectralDynamicsCommand::SetBypass(bypass) => {
            next.bypass = *bypass;
        }
        SpectralDynamicsCommand::SetListenMode(mode) => {
            next.listen_mode = *mode;
        }
        SpectralDynamicsCommand::ApplyBuiltinPreset { preset_id } => {
            let preset = find_builtin_preset(preset_id).ok_or_else(|| {
                SpectralDynamicsModelError::PresetNotFound {
                    preset_id: preset_id.clone(),
                }
            })?;
            *next.active_slot_state_mut() = preset.slot;
            next.active_preset_id = Some(preset.id);
        }
        SpectralDynamicsCommand::SaveCustomPreset { preset_id } => {
            if preset_id.trim().is_empty() {
                return Err(SpectralDynamicsModelError::EmptyPresetId);
            }
            let current_slot = next.active_slot_state().clone();
            next.custom_presets.insert(preset_id.clone(), current_slot);
            next.active_preset_id = Some(preset_id.clone());
        }
        SpectralDynamicsCommand::LoadCustomPreset { preset_id } => {
            let preset_slot = next.custom_presets.get(preset_id).cloned().ok_or_else(|| {
                SpectralDynamicsModelError::PresetNotFound {
                    preset_id: preset_id.clone(),
                }
            })?;
            *next.active_slot_state_mut() = preset_slot;
            next.active_preset_id = Some(preset_id.clone());
        }
        SpectralDynamicsCommand::DeleteCustomPreset { preset_id } => {
            if next.custom_presets.remove(preset_id).is_none() {
                return Err(SpectralDynamicsModelError::PresetNotFound {
                    preset_id: preset_id.clone(),
                });
            }
            if next.active_preset_id.as_deref() == Some(preset_id.as_str()) {
                next.active_preset_id = None;
            }
        }
        SpectralDynamicsCommand::ReplaceActiveSlot(slot) => {
            *next.active_slot_state_mut() = slot.as_ref().clone();
            next.active_preset_id = None;
        }
    }

    validate_studio_state(&next)?;
    *state = next.clone();

    Ok(SpectralDynamicsUndoRecord {
        command: cmd,
        before_state,
        after_state: next,
    })
}

pub fn undo_studio_command(
    state: &mut SpectralDynamicsStudioState,
    record: &SpectralDynamicsUndoRecord,
) -> Result<(), SpectralDynamicsModelError> {
    validate_studio_state(&record.before_state)?;
    *state = record.before_state.clone();
    Ok(())
}

pub fn redo_studio_command(
    state: &mut SpectralDynamicsStudioState,
    record: &SpectralDynamicsUndoRecord,
) -> Result<(), SpectralDynamicsModelError> {
    validate_studio_state(&record.after_state)?;
    *state = record.after_state.clone();
    Ok(())
}
