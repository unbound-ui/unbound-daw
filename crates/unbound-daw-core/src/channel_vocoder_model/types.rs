use std::error::Error;
use std::fmt;

use super::{VOCODER_MAX_BANDS, VOCODER_SCHEMA_VERSION};

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum VocoderEngineMode {
    AnalogFilterBank,
    #[default]
    ModernErbBank,
    LpcTalkbox,
    SpectralCrossSynth,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum BandCountPreset {
    Bands8,
    Bands16,
    Bands24,
    #[default]
    Bands32,
}

impl BandCountPreset {
    #[must_use]
    pub const fn as_usize(self) -> usize {
        match self {
            Self::Bands8 => 8,
            Self::Bands16 => 16,
            Self::Bands24 => 24,
            Self::Bands32 => 32,
        }
    }
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum BandScaleDistribution {
    AnalogLog,
    BarkPerceptual,
    #[default]
    ErbModern,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum CarrierSourceKind {
    #[default]
    PolySaw,
    PolyPulsePwm,
    SuperSaw,
    ChoirNoise,
    ExternalSidechain,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum UnvoicedSibilanceMode {
    Off,
    #[default]
    NoiseInjection,
    HighPassDryBypass,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum AbSlot {
    #[default]
    SlotA,
    SlotB,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VocoderBandStripConfig {
    pub gain_db: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
}

impl Default for VocoderBandStripConfig {
    fn default() -> Self {
        Self {
            gain_db: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VocoderCarrierConfig {
    pub source: CarrierSourceKind,
    pub octave_shift: i8,
    pub detune_cents: f32,
    pub pulse_width: f32,
    pub stereo_spread: f32,
    pub chord_hold: bool,
    pub level_db: f32,
}

impl Default for VocoderCarrierConfig {
    fn default() -> Self {
        Self {
            source: CarrierSourceKind::default(),
            octave_shift: 0,
            detune_cents: 0.0,
            pulse_width: 0.5,
            stereo_spread: 0.0,
            chord_hold: false,
            level_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VocoderEngineState {
    pub mode: VocoderEngineMode,
    pub band_count: BandCountPreset,
    pub scale_distribution: BandScaleDistribution,
    pub min_hz: f32,
    pub max_hz: f32,
    pub env_attack_ms: f32,
    pub env_release_ms: f32,
    pub formant_shift_semitones: f32,
    pub bandwidth_scale: f32,
    pub freeze_enabled: bool,
    pub lpc_order: u8,
    pub sibilance_mode: UnvoicedSibilanceMode,
    pub sibilance_sensitivity: f32,
    pub sibilance_level_db: f32,
    pub carrier: VocoderCarrierConfig,
    pub bands: [VocoderBandStripConfig; VOCODER_MAX_BANDS],
    pub dry_wet_mix: f32,
    pub output_trim_db: f32,
    pub active_preset_id: u16,
}

impl Default for VocoderEngineState {
    fn default() -> Self {
        Self {
            mode: VocoderEngineMode::default(),
            band_count: BandCountPreset::default(),
            scale_distribution: BandScaleDistribution::default(),
            min_hz: 80.0,
            max_hz: 12_000.0,
            env_attack_ms: 5.0,
            env_release_ms: 60.0,
            formant_shift_semitones: 0.0,
            bandwidth_scale: 1.0,
            freeze_enabled: false,
            lpc_order: 12,
            sibilance_mode: UnvoicedSibilanceMode::default(),
            sibilance_sensitivity: 0.5,
            sibilance_level_db: -12.0,
            carrier: VocoderCarrierConfig::default(),
            bands: [VocoderBandStripConfig::default(); VOCODER_MAX_BANDS],
            dry_wet_mix: 1.0,
            output_trim_db: 0.0,
            active_preset_id: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VocoderStudioState {
    pub schema_version: u32,
    pub active_slot: AbSlot,
    pub slot_a: VocoderEngineState,
    pub slot_b: VocoderEngineState,
    pub selected_band: u8,
}

impl Default for VocoderStudioState {
    fn default() -> Self {
        Self {
            schema_version: VOCODER_SCHEMA_VERSION,
            active_slot: AbSlot::SlotA,
            slot_a: VocoderEngineState::default(),
            slot_b: VocoderEngineState::default(),
            selected_band: 0,
        }
    }
}

impl VocoderStudioState {
    #[must_use]
    pub const fn active_engine(&self) -> &VocoderEngineState {
        match self.active_slot {
            AbSlot::SlotA => &self.slot_a,
            AbSlot::SlotB => &self.slot_b,
        }
    }

    pub fn active_engine_mut(&mut self) -> &mut VocoderEngineState {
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
        std::mem::swap(&mut self.slot_a, &mut self.slot_b);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PersistedVocoderEnvelope {
    pub schema_version: u32,
    pub payload_canonical_json: String,
    pub fnv1a_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VocoderModelError {
    UnsupportedSchemaVersion(u32),
    ChecksumMismatch { expected: u64, actual: u64 },
    InvalidJson(String),
    NonFiniteParameter,
    InvalidFrequencyBounds,
}

impl fmt::Display for VocoderModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion(version) => {
                write!(f, "unsupported vocoder schema version: {version}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "vocoder payload checksum mismatch: expected {expected:#018x}, got {actual:#018x}"
                )
            }
            Self::InvalidJson(message) => {
                write!(f, "invalid vocoder JSON payload: {message}")
            }
            Self::NonFiniteParameter => {
                write!(f, "vocoder parameter is non-finite or out of range")
            }
            Self::InvalidFrequencyBounds => {
                write!(f, "vocoder frequency bounds are invalid")
            }
        }
    }
}

impl Error for VocoderModelError {}
