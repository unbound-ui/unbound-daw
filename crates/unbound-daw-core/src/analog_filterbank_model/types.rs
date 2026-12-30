use std::error::Error;
use std::fmt;
use std::mem;

use serde::{Deserialize, Serialize};

pub const ANAFILT_SCHEMA_VERSION: u32 = 1;
pub const ANAFILT_EXTRA_FIELD_KEY: &str = "analog_filterbank_studio_v1";
pub const ANAFILT_NODE_COUNT: usize = 4;
pub const ANAFILT_STEP_COUNT: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum FilterCircuitModel {
    #[default]
    MoogLadder24,
    Ms20SallenKey,
    SemStateVariable,
    DiodeLadder303,
    TripleFormantVowel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum FilterResponseMode {
    #[default]
    LowPass,
    HighPass,
    BandPass,
    Notch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum FilterRoutingTopology {
    #[default]
    Serial,
    Parallel,
    DualStereoSplit,
    MidSideMatrix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum ModLfoWaveform {
    #[default]
    Sine,
    Triangle,
    Sawtooth,
    Square,
    SampleHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum AbSlot {
    #[default]
    SlotA,
    SlotB,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FilterNodeConfig {
    pub enabled: bool,
    pub circuit: FilterCircuitModel,
    pub response: FilterResponseMode,
    pub cutoff_hz: f32,
    pub resonance: f32,
    pub drive_db: f32,
    pub sem_morph: f32,
    pub vowel_morph: f32,
    pub pan: f32,
    pub gain_db: f32,
    pub env_mod_depth: f32,
    pub lfo_mod_depth: f32,
    pub step_mod_depth: f32,
}

impl Default for FilterNodeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            circuit: FilterCircuitModel::MoogLadder24,
            response: FilterResponseMode::LowPass,
            cutoff_hz: 1200.0,
            resonance: 0.2,
            drive_db: 0.0,
            sem_morph: 0.0,
            vowel_morph: 0.0,
            pan: 0.0,
            gain_db: 0.0,
            env_mod_depth: 0.0,
            lfo_mod_depth: 0.0,
            step_mod_depth: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnvelopeFollowerConfig {
    pub enabled: bool,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub sensitivity: f32,
    pub sidechain_highpass_hz: f32,
}

impl Default for EnvelopeFollowerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            attack_ms: 10.0,
            release_ms: 120.0,
            sensitivity: 1.0,
            sidechain_highpass_hz: 80.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FilterLfoConfig {
    pub enabled: bool,
    pub waveform: ModLfoWaveform,
    pub rate_hz: f32,
    pub tempo_sync: bool,
    pub sync_division_index: u8,
    pub stereo_phase_deg: f32,
}

impl Default for FilterLfoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            waveform: ModLfoWaveform::Sine,
            rate_hz: 1.0,
            tempo_sync: false,
            sync_division_index: 4,
            stereo_phase_deg: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StepFilterSeqConfig {
    pub enabled: bool,
    pub active_steps: u8,
    pub rate_division_index: u8,
    pub glide_ms: f32,
    pub swing: f32,
    pub steps: [f32; ANAFILT_STEP_COUNT],
}

impl Default for StepFilterSeqConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            active_steps: ANAFILT_STEP_COUNT as u8,
            rate_division_index: 4,
            glide_ms: 15.0,
            swing: 0.0,
            steps: [0.0; ANAFILT_STEP_COUNT],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalogFilterbankEngineState {
    pub routing: FilterRoutingTopology,
    pub nodes: [FilterNodeConfig; ANAFILT_NODE_COUNT],
    pub feedback_amount: f32,
    pub input_gain_db: f32,
    pub output_trim_db: f32,
    pub dry_wet_mix: f32,
    pub envelope: EnvelopeFollowerConfig,
    pub lfo: FilterLfoConfig,
    pub sequencer: StepFilterSeqConfig,
    pub active_preset_id: u16,
}

impl Default for AnalogFilterbankEngineState {
    fn default() -> Self {
        let node_0 = FilterNodeConfig {
            enabled: true,
            circuit: FilterCircuitModel::MoogLadder24,
            response: FilterResponseMode::LowPass,
            cutoff_hz: 1200.0,
            resonance: 0.35,
            drive_db: 4.0,
            ..FilterNodeConfig::default()
        };
        let node_1 = FilterNodeConfig {
            enabled: true,
            circuit: FilterCircuitModel::SemStateVariable,
            response: FilterResponseMode::LowPass,
            cutoff_hz: 3200.0,
            resonance: 0.2,
            drive_db: 0.0,
            ..FilterNodeConfig::default()
        };
        Self {
            routing: FilterRoutingTopology::Serial,
            nodes: [
                node_0,
                node_1,
                FilterNodeConfig::default(),
                FilterNodeConfig::default(),
            ],
            feedback_amount: 0.0,
            input_gain_db: 0.0,
            output_trim_db: 0.0,
            dry_wet_mix: 1.0,
            envelope: EnvelopeFollowerConfig::default(),
            lfo: FilterLfoConfig::default(),
            sequencer: StepFilterSeqConfig::default(),
            active_preset_id: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalogFilterbankStudioState {
    pub schema_version: u32,
    pub active_slot: AbSlot,
    pub slot_a: AnalogFilterbankEngineState,
    pub slot_b: AnalogFilterbankEngineState,
    pub selected_node: u8,
}

impl Default for AnalogFilterbankStudioState {
    fn default() -> Self {
        Self {
            schema_version: ANAFILT_SCHEMA_VERSION,
            active_slot: AbSlot::SlotA,
            slot_a: AnalogFilterbankEngineState::default(),
            slot_b: AnalogFilterbankEngineState::default(),
            selected_node: 0,
        }
    }
}

impl AnalogFilterbankStudioState {
    #[must_use]
    pub fn active_engine(&self) -> &AnalogFilterbankEngineState {
        match self.active_slot {
            AbSlot::SlotA => &self.slot_a,
            AbSlot::SlotB => &self.slot_b,
        }
    }

    pub fn active_engine_mut(&mut self) -> &mut AnalogFilterbankEngineState {
        match self.active_slot {
            AbSlot::SlotA => &mut self.slot_a,
            AbSlot::SlotB => &mut self.slot_b,
        }
    }

    pub fn switch_slot(&mut self, slot: AbSlot) {
        self.active_slot = slot;
    }

    pub fn copy_active_to_inactive(&mut self) {
        match self.active_slot {
            AbSlot::SlotA => self.slot_b = self.slot_a.clone(),
            AbSlot::SlotB => self.slot_a = self.slot_b.clone(),
        }
    }

    pub fn swap_slots(&mut self) {
        mem::swap(&mut self.slot_a, &mut self.slot_b);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedAnalogFilterEnvelope {
    pub schema_version: u32,
    pub payload_canonical_json: String,
    pub fnv1a_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalogFilterModelError {
    UnsupportedSchemaVersion(u32),
    InvalidParameterRange { field: &'static str },
    NonFiniteFloat { field: &'static str },
    InvalidEnvelopeFormat,
    ChecksumMismatch { expected: u64, actual: u64 },
    SerializationFailed(String),
}

impl fmt::Display for AnalogFilterModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion(version) => {
                write!(f, "unsupported analog filterbank schema version: {version}")
            }
            Self::InvalidParameterRange { field } => {
                write!(f, "parameter out of valid range: {field}")
            }
            Self::NonFiniteFloat { field } => {
                write!(f, "non-finite floating-point parameter: {field}")
            }
            Self::InvalidEnvelopeFormat => {
                write!(f, "invalid persisted analog filterbank envelope format")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "analog filterbank checksum mismatch: expected {expected:#018x}, got {actual:#018x}"
                )
            }
            Self::SerializationFailed(detail) => {
                write!(f, "analog filterbank serialization failed: {detail}")
            }
        }
    }
}

impl Error for AnalogFilterModelError {}
