use std::fmt;
use std::mem;

use serde::{Deserialize, Serialize};

pub const ORGAN_SCHEMA_VERSION: u32 = 1;
pub const ORGAN_EXTRA_FIELD_KEY: &str = "tonewheel_organ_rotary_v1";
pub const ORGAN_DRAWBAR_COUNT: usize = 9;
pub const ORGAN_PEDAL_DRAWBAR_COUNT: usize = 2;
pub const ORGAN_TONEWHEEL_COUNT: usize = 91;
pub const ORGAN_DRAWBAR_MAX_STEP: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum TonewheelModelKind {
    #[default]
    Vintage1958B3,
    Clean1965A100,
    MellowC3,
    StudioModernEqual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum OrganManualKind {
    #[default]
    Upper,
    Lower,
    Pedal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum ScannerVibratoMode {
    #[default]
    Off,
    Vibrato1,
    Vibrato2,
    Vibrato3,
    Chorus1,
    Chorus2,
    Chorus3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum PercussionHarmonic {
    Second,
    #[default]
    Third,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum RotarySpeedMode {
    BrakeStop,
    #[default]
    ChoraleSlow,
    TremoloFast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum RotaryCabinetModel {
    #[default]
    Classic122Wood,
    Studio147Bright,
    DirectLineBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum AbSlot {
    #[default]
    SlotA,
    SlotB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PercussionConfig {
    pub enabled: bool,
    pub soft_volume: bool,
    pub fast_decay: bool,
    pub harmonic: PercussionHarmonic,
}

impl Default for PercussionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            soft_volume: false,
            fast_decay: true,
            harmonic: PercussionHarmonic::Third,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RotaryCabinetConfig {
    pub model: RotaryCabinetModel,
    pub speed_mode: RotarySpeedMode,
    pub horn_slow_rpm: f32,
    pub horn_fast_rpm: f32,
    pub drum_slow_rpm: f32,
    pub drum_fast_rpm: f32,
    pub horn_accel_sec: f32,
    pub horn_decel_sec: f32,
    pub drum_accel_sec: f32,
    pub drum_decel_sec: f32,
    pub crossover_hz: f32,
    pub mic_angle_deg: f32,
    pub mic_distance_m: f32,
    pub room_reflection: f32,
    pub wet_mix: f32,
}

impl Default for RotaryCabinetConfig {
    fn default() -> Self {
        Self {
            model: RotaryCabinetModel::Classic122Wood,
            speed_mode: RotarySpeedMode::ChoraleSlow,
            horn_slow_rpm: 48.0,
            horn_fast_rpm: 400.0,
            drum_slow_rpm: 40.0,
            drum_fast_rpm: 342.0,
            horn_accel_sec: 1.2,
            horn_decel_sec: 1.6,
            drum_accel_sec: 4.5,
            drum_decel_sec: 5.5,
            crossover_hz: 800.0,
            mic_angle_deg: 120.0,
            mic_distance_m: 0.6,
            room_reflection: 0.25,
            wet_mix: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrganEngineState {
    pub tonewheel_model: TonewheelModelKind,
    pub upper_drawbars: [u8; ORGAN_DRAWBAR_COUNT],
    pub lower_drawbars: [u8; ORGAN_DRAWBAR_COUNT],
    pub pedal_drawbars: [u8; ORGAN_PEDAL_DRAWBAR_COUNT],
    pub percussion: PercussionConfig,
    pub scanner_mode: ScannerVibratoMode,
    pub scanner_upper_enabled: bool,
    pub scanner_lower_enabled: bool,
    pub key_click_level: f32,
    pub tonewheel_leakage: f32,
    pub condition_age: f32,
    pub tube_drive_db: f32,
    pub swell_pedal: f32,
    pub rotary: RotaryCabinetConfig,
    pub output_trim_db: f32,
    pub active_preset_id: u16,
}

impl Default for OrganEngineState {
    fn default() -> Self {
        Self {
            tonewheel_model: TonewheelModelKind::Vintage1958B3,
            upper_drawbars: [8, 8, 8, 0, 0, 0, 0, 0, 0],
            lower_drawbars: [8, 4, 8, 0, 0, 0, 0, 0, 0],
            pedal_drawbars: [8, 4],
            percussion: PercussionConfig::default(),
            scanner_mode: ScannerVibratoMode::Chorus3,
            scanner_upper_enabled: true,
            scanner_lower_enabled: false,
            key_click_level: 0.35,
            tonewheel_leakage: 0.15,
            condition_age: 0.25,
            tube_drive_db: 4.5,
            swell_pedal: 0.85,
            rotary: RotaryCabinetConfig::default(),
            output_trim_db: 0.0,
            active_preset_id: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrganStudioState {
    pub schema_version: u32,
    pub active_slot: AbSlot,
    pub slot_a: OrganEngineState,
    pub slot_b: OrganEngineState,
    pub active_manual: OrganManualKind,
    pub selected_drawbar: u8,
}

impl Default for OrganStudioState {
    fn default() -> Self {
        Self {
            schema_version: ORGAN_SCHEMA_VERSION,
            active_slot: AbSlot::SlotA,
            slot_a: OrganEngineState::default(),
            slot_b: OrganEngineState::default(),
            active_manual: OrganManualKind::Upper,
            selected_drawbar: 0,
        }
    }
}

impl OrganStudioState {
    #[must_use]
    pub fn active_engine(&self) -> &OrganEngineState {
        match self.active_slot {
            AbSlot::SlotA => &self.slot_a,
            AbSlot::SlotB => &self.slot_b,
        }
    }

    pub fn active_engine_mut(&mut self) -> &mut OrganEngineState {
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
pub struct PersistedOrganEnvelope {
    pub schema_version: u32,
    pub payload_canonical_json: String,
    pub fnv1a_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrganModelError {
    UnsupportedSchemaVersion(u32),
    InvalidDrawbarStep {
        manual: OrganManualKind,
        index: u8,
        step: u8,
    },
    InvalidParameterRange {
        field: &'static str,
    },
    NonFiniteFloat {
        field: &'static str,
    },
    InvalidEnvelopeFormat,
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    SerializationFailed(String),
}

impl fmt::Display for OrganModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion(version) => {
                write!(f, "unsupported organ schema version: {version}")
            }
            Self::InvalidDrawbarStep {
                manual,
                index,
                step,
            } => write!(
                f,
                "invalid drawbar step {step} for {manual:?} manual index {index}"
            ),
            Self::InvalidParameterRange { field } => {
                write!(f, "parameter out of range: {field}")
            }
            Self::NonFiniteFloat { field } => {
                write!(f, "non-finite float value for parameter: {field}")
            }
            Self::InvalidEnvelopeFormat => write!(f, "invalid organ persistence envelope format"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "checksum mismatch: expected {expected:#x}, got {actual:#x}"
                )
            }
            Self::SerializationFailed(reason) => {
                write!(f, "organ state serialization failed: {reason}")
            }
        }
    }
}

impl std::error::Error for OrganModelError {}
