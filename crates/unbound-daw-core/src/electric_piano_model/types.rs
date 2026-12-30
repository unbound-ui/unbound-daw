use std::fmt;

use super::EPNO_SCHEMA_VERSION;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum ElectricPianoModelKind {
    Stage1973Tine,
    MarkI1978Bark,
    Reed200AClassic,
    ClavinetD6Funk,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum PickupSwitchMode {
    FullPass,
    LowCut,
    MidScoop,
    BrightBoost,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum TremoloMode {
    Off,
    MonoBiasTremolo,
    StereoAutoPan,
    HarmonicTremolo,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum AbSlot {
    SlotA,
    SlotB,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PickupGeometryConfig {
    pub horizontal_offset: f32,
    pub vertical_distance: f32,
    pub pickup_bias: f32,
    pub switch_mode: PickupSwitchMode,
}

impl Default for PickupGeometryConfig {
    fn default() -> Self {
        Self {
            horizontal_offset: 0.0,
            vertical_distance: 0.45,
            pickup_bias: 0.0,
            switch_mode: PickupSwitchMode::FullPass,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HammerActionConfig {
    pub hammer_hardness: f32,
    pub bell_mix: f32,
    pub damper_noise_level: f32,
    pub mechanical_click: f32,
    pub velocity_curve: f32,
    pub key_release_decay_ms: f32,
}

impl Default for HammerActionConfig {
    fn default() -> Self {
        Self {
            hammer_hardness: 0.45,
            bell_mix: 0.35,
            damper_noise_level: 0.25,
            mechanical_click: 0.2,
            velocity_curve: 0.0,
            key_release_decay_ms: 140.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PreampTremoloConfig {
    pub drive_db: f32,
    pub bass_db: f32,
    pub treble_db: f32,
    pub tremolo_mode: TremoloMode,
    pub tremolo_rate_hz: f32,
    pub tremolo_depth: f32,
    pub stereo_spread: f32,
}

impl Default for PreampTremoloConfig {
    fn default() -> Self {
        Self {
            drive_db: 3.0,
            bass_db: 0.0,
            treble_db: 0.0,
            tremolo_mode: TremoloMode::StereoAutoPan,
            tremolo_rate_hz: 4.5,
            tremolo_depth: 0.42,
            stereo_spread: 0.75,
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ElectricPianoEngineState {
    pub model: ElectricPianoModelKind,
    pub pickup: PickupGeometryConfig,
    pub action: HammerActionConfig,
    pub preamp: PreampTremoloConfig,
    pub decay_scale: f32,
    pub stereo_width: f32,
    pub tuning_cents: f32,
    pub output_trim_db: f32,
    pub active_preset_id: u16,
}

impl Default for ElectricPianoEngineState {
    fn default() -> Self {
        Self {
            model: ElectricPianoModelKind::Stage1973Tine,
            pickup: PickupGeometryConfig::default(),
            action: HammerActionConfig::default(),
            preamp: PreampTremoloConfig::default(),
            decay_scale: 1.0,
            stereo_width: 0.85,
            tuning_cents: 0.0,
            output_trim_db: 0.0,
            active_preset_id: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ElectricPianoStudioState {
    pub schema_version: u32,
    pub active_slot: AbSlot,
    pub slot_a: ElectricPianoEngineState,
    pub slot_b: ElectricPianoEngineState,
    pub selected_preview_note: u8,
}

impl Default for ElectricPianoStudioState {
    fn default() -> Self {
        Self {
            schema_version: EPNO_SCHEMA_VERSION,
            active_slot: AbSlot::SlotA,
            slot_a: ElectricPianoEngineState::default(),
            slot_b: ElectricPianoEngineState::default(),
            selected_preview_note: 60,
        }
    }
}

impl ElectricPianoStudioState {
    pub fn active_engine(&self) -> &ElectricPianoEngineState {
        match self.active_slot {
            AbSlot::SlotA => &self.slot_a,
            AbSlot::SlotB => &self.slot_b,
        }
    }

    pub fn active_engine_mut(&mut self) -> &mut ElectricPianoEngineState {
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
            AbSlot::SlotA => {
                self.slot_b = self.slot_a.clone();
            }
            AbSlot::SlotB => {
                self.slot_a = self.slot_b.clone();
            }
        }
    }

    pub fn swap_slots(&mut self) {
        std::mem::swap(&mut self.slot_a, &mut self.slot_b);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PersistedElectricPianoEnvelope {
    pub schema_version: u32,
    pub payload_canonical_json: String,
    pub fnv1a_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElectricPianoModelError {
    UnsupportedSchemaVersion(u32),
    InvalidParameterRange { field: &'static str },
    NonFiniteFloat { field: &'static str },
    InvalidEnvelopeFormat,
    ChecksumMismatch { expected: u64, actual: u64 },
    SerializationFailed(String),
}

impl fmt::Display for ElectricPianoModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion(version) => {
                write!(f, "unsupported electric piano schema version: {version}")
            }
            Self::InvalidParameterRange { field } => {
                write!(f, "electric piano parameter out of range: {field}")
            }
            Self::NonFiniteFloat { field } => {
                write!(f, "electric piano parameter is non-finite: {field}")
            }
            Self::InvalidEnvelopeFormat => {
                write!(f, "invalid electric piano persisted envelope format")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "electric piano checksum mismatch: expected {expected:#018x}, actual {actual:#018x}"
                )
            }
            Self::SerializationFailed(detail) => {
                write!(f, "electric piano serialization failed: {detail}")
            }
        }
    }
}

impl std::error::Error for ElectricPianoModelError {}
