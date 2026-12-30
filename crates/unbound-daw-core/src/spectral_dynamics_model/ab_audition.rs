use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::dynamic_eq::{DynamicEqNodeSpec, validate_dynamic_eq_nodes};
use super::error::{SpectralDynamicsModelError, validate_finite_in_range};
use super::resonance_suppressor::{SpectralResonanceConfig, validate_resonance_config};
use super::transient_shaper::{MultibandTransientConfig, validate_multiband_transient_config};
use super::types::{
    AbComparisonSlot, AuditionListenMode, MAX_FREQ_HZ, MIN_FREQ_HZ,
    SPECTRAL_DYNAMICS_SCHEMA_VERSION,
};

pub const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
pub const MAX_OUTPUT_TRIM_DB: f64 = 24.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralDynamicsSlotState {
    pub eq_nodes: Vec<DynamicEqNodeSpec>,
    pub resonance: SpectralResonanceConfig,
    pub transient: MultibandTransientConfig,
    pub sidechain_hpf_hz: f64,
    pub sidechain_lpf_hz: f64,
    pub output_trim_db: f64,
}

impl Default for SpectralDynamicsSlotState {
    fn default() -> Self {
        Self {
            eq_nodes: Vec::new(),
            resonance: SpectralResonanceConfig::default(),
            transient: MultibandTransientConfig::default(),
            sidechain_hpf_hz: 20.0,
            sidechain_lpf_hz: 20_000.0,
            output_trim_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralDynamicsStudioState {
    pub schema_version: u32,
    pub active_slot: AbComparisonSlot,
    pub slot_a: SpectralDynamicsSlotState,
    pub slot_b: SpectralDynamicsSlotState,
    pub auto_gain_match: bool,
    pub bypass: bool,
    pub listen_mode: AuditionListenMode,
    pub active_preset_id: Option<String>,
    pub custom_presets: BTreeMap<String, SpectralDynamicsSlotState>,
}

impl Default for SpectralDynamicsStudioState {
    fn default() -> Self {
        Self {
            schema_version: SPECTRAL_DYNAMICS_SCHEMA_VERSION,
            active_slot: AbComparisonSlot::SlotA,
            slot_a: SpectralDynamicsSlotState::default(),
            slot_b: SpectralDynamicsSlotState::default(),
            auto_gain_match: true,
            bypass: false,
            listen_mode: AuditionListenMode::Program,
            active_preset_id: None,
            custom_presets: BTreeMap::new(),
        }
    }
}

impl SpectralDynamicsStudioState {
    #[must_use]
    pub fn active_slot_state(&self) -> &SpectralDynamicsSlotState {
        match self.active_slot {
            AbComparisonSlot::SlotA => &self.slot_a,
            AbComparisonSlot::SlotB => &self.slot_b,
        }
    }

    pub fn active_slot_state_mut(&mut self) -> &mut SpectralDynamicsSlotState {
        match self.active_slot {
            AbComparisonSlot::SlotA => &mut self.slot_a,
            AbComparisonSlot::SlotB => &mut self.slot_b,
        }
    }

    pub fn copy_slot_a_to_b(&mut self) {
        self.slot_b = self.slot_a.clone();
    }

    pub fn copy_slot_b_to_a(&mut self) {
        self.slot_a = self.slot_b.clone();
    }

    pub fn swap_ab_slots(&mut self) {
        std::mem::swap(&mut self.slot_a, &mut self.slot_b);
    }
}

pub fn validate_slot_state(
    slot: &SpectralDynamicsSlotState,
) -> Result<(), SpectralDynamicsModelError> {
    validate_dynamic_eq_nodes(&slot.eq_nodes)?;
    validate_resonance_config(&slot.resonance)?;
    validate_multiband_transient_config(&slot.transient)?;
    validate_finite_in_range(
        "slot.sidechain_hpf_hz",
        slot.sidechain_hpf_hz,
        MIN_FREQ_HZ,
        MAX_FREQ_HZ,
    )?;
    validate_finite_in_range(
        "slot.sidechain_lpf_hz",
        slot.sidechain_lpf_hz,
        MIN_FREQ_HZ,
        MAX_FREQ_HZ,
    )?;
    if slot.sidechain_hpf_hz >= slot.sidechain_lpf_hz {
        return Err(SpectralDynamicsModelError::InvalidCutoffOrder {
            low_field: "slot.sidechain_hpf_hz",
            low_hz: slot.sidechain_hpf_hz,
            high_field: "slot.sidechain_lpf_hz",
            high_hz: slot.sidechain_lpf_hz,
        });
    }
    validate_finite_in_range(
        "slot.output_trim_db",
        slot.output_trim_db,
        MIN_OUTPUT_TRIM_DB,
        MAX_OUTPUT_TRIM_DB,
    )?;
    Ok(())
}

pub fn validate_studio_state(
    state: &SpectralDynamicsStudioState,
) -> Result<(), SpectralDynamicsModelError> {
    if state.schema_version != SPECTRAL_DYNAMICS_SCHEMA_VERSION {
        return Err(SpectralDynamicsModelError::UnsupportedSchemaVersion {
            found: state.schema_version,
            supported: SPECTRAL_DYNAMICS_SCHEMA_VERSION,
        });
    }
    validate_slot_state(&state.slot_a)?;
    validate_slot_state(&state.slot_b)?;
    if let Some(preset_id) = &state.active_preset_id
        && preset_id.trim().is_empty()
    {
        return Err(SpectralDynamicsModelError::EmptyPresetId);
    }
    for (preset_id, preset_slot) in &state.custom_presets {
        if preset_id.trim().is_empty() {
            return Err(SpectralDynamicsModelError::EmptyPresetId);
        }
        validate_slot_state(preset_slot)?;
    }
    Ok(())
}
