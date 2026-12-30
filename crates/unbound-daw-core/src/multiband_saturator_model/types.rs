use std::fmt;

pub const SATURATOR_SCHEMA_VERSION: u32 = 1;
pub const SATURATOR_EXTRA_FIELD_KEY: &str = "multiband_harmonic_saturator_v1";
pub const SATURATOR_BAND_COUNT: usize = 4;
pub const SATURATOR_SPLIT_COUNT: usize = 3;

pub(crate) const DEFAULT_SPLIT_HZ: [f32; SATURATOR_SPLIT_COUNT] = [160.0, 1200.0, 5600.0];
pub(crate) const MIN_SPLIT_HZ: f32 = 40.0;
pub(crate) const MAX_SPLIT_HZ: f32 = 18_000.0;
pub(crate) const MIN_SPLIT_RATIO: f32 = 1.25;
pub(crate) const MAX_SPLIT_1_HZ: f32 = 14_400.0;
pub(crate) const MAX_SPLIT_0_HZ: f32 = 11_520.0;

pub(crate) const MIN_DRIVE_DB: f32 = 0.0;
pub(crate) const MAX_DRIVE_DB: f32 = 36.0;
pub(crate) const DEFAULT_DRIVE_DB: f32 = 0.0;

pub(crate) const MIN_BIAS_DC: f32 = -1.0;
pub(crate) const MAX_BIAS_DC: f32 = 1.0;
pub(crate) const DEFAULT_BIAS_DC: f32 = 0.0;

pub(crate) const MIN_DYNAMICS_DEPTH: f32 = -1.0;
pub(crate) const MAX_DYNAMICS_DEPTH: f32 = 1.0;
pub(crate) const DEFAULT_DYNAMICS_DEPTH: f32 = 0.0;

pub(crate) const MIN_ENV_ATTACK_MS: f32 = 0.5;
pub(crate) const MAX_ENV_ATTACK_MS: f32 = 250.0;
pub(crate) const DEFAULT_ENV_ATTACK_MS: f32 = 10.0;

pub(crate) const MIN_ENV_RELEASE_MS: f32 = 10.0;
pub(crate) const MAX_ENV_RELEASE_MS: f32 = 2000.0;
pub(crate) const DEFAULT_ENV_RELEASE_MS: f32 = 100.0;

pub(crate) const MIN_MS_RATIO: f32 = -1.0;
pub(crate) const MAX_MS_RATIO: f32 = 1.0;
pub(crate) const DEFAULT_MS_RATIO: f32 = 0.0;

pub(crate) const MIN_MIX: f32 = 0.0;
pub(crate) const MAX_MIX: f32 = 1.0;
pub(crate) const DEFAULT_MIX: f32 = 1.0;

pub(crate) const MIN_TRIM_DB: f32 = -24.0;
pub(crate) const MAX_TRIM_DB: f32 = 24.0;
pub(crate) const DEFAULT_TRIM_DB: f32 = 0.0;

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
pub enum SaturationTopology {
    #[default]
    Triode,
    Pentode,
    Jfet,
    Transformer,
    Wavefolder,
    Bitcrusher,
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
pub enum CrossoverPhaseMode {
    #[default]
    MinimumPhaseLr4,
    LinearPhaseFirLr4,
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
pub enum AdaaOrder {
    Off,
    #[default]
    FirstOrder,
    SecondOrder,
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
pub struct SaturatorBandConfig {
    pub topology: SaturationTopology,
    pub adaa_order: AdaaOrder,
    pub drive_db: f32,
    pub bias_dc: f32,
    pub dynamics_depth: f32,
    pub env_attack_ms: f32,
    pub env_release_ms: f32,
    pub ms_ratio: f32,
    pub band_mix: f32,
    pub output_trim_db: f32,
    pub solo: bool,
    pub mute: bool,
    pub bypass: bool,
}

impl Default for SaturatorBandConfig {
    fn default() -> Self {
        Self {
            topology: SaturationTopology::default(),
            adaa_order: AdaaOrder::default(),
            drive_db: DEFAULT_DRIVE_DB,
            bias_dc: DEFAULT_BIAS_DC,
            dynamics_depth: DEFAULT_DYNAMICS_DEPTH,
            env_attack_ms: DEFAULT_ENV_ATTACK_MS,
            env_release_ms: DEFAULT_ENV_RELEASE_MS,
            ms_ratio: DEFAULT_MS_RATIO,
            band_mix: DEFAULT_MIX,
            output_trim_db: DEFAULT_TRIM_DB,
            solo: false,
            mute: false,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SaturatorEngineState {
    pub split_hz: [f32; SATURATOR_SPLIT_COUNT],
    pub crossover_mode: CrossoverPhaseMode,
    pub bands: [SaturatorBandConfig; SATURATOR_BAND_COUNT],
    pub auto_level_compensation: bool,
    pub input_trim_db: f32,
    pub output_trim_db: f32,
    pub global_mix: f32,
    pub active_preset_id: u16,
}

impl Default for SaturatorEngineState {
    fn default() -> Self {
        Self {
            split_hz: DEFAULT_SPLIT_HZ,
            crossover_mode: CrossoverPhaseMode::default(),
            bands: [SaturatorBandConfig::default(); SATURATOR_BAND_COUNT],
            auto_level_compensation: true,
            input_trim_db: DEFAULT_TRIM_DB,
            output_trim_db: DEFAULT_TRIM_DB,
            global_mix: DEFAULT_MIX,
            active_preset_id: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SaturatorStudioState {
    pub schema_version: u32,
    pub active_slot: AbSlot,
    pub slot_a: SaturatorEngineState,
    pub slot_b: SaturatorEngineState,
    pub selected_band: u8,
}

impl Default for SaturatorStudioState {
    fn default() -> Self {
        Self {
            schema_version: SATURATOR_SCHEMA_VERSION,
            active_slot: AbSlot::SlotA,
            slot_a: SaturatorEngineState::default(),
            slot_b: SaturatorEngineState::default(),
            selected_band: 0,
        }
    }
}

impl SaturatorStudioState {
    #[must_use]
    pub fn active_engine(&self) -> &SaturatorEngineState {
        match self.active_slot {
            AbSlot::SlotA => &self.slot_a,
            AbSlot::SlotB => &self.slot_b,
        }
    }

    pub fn active_engine_mut(&mut self) -> &mut SaturatorEngineState {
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
pub struct PersistedSaturatorEnvelope {
    pub schema_version: u32,
    pub payload_canonical_json: String,
    pub fnv1a_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaturatorModelError {
    UnsupportedSchemaVersion(u32),
    ChecksumMismatch { expected: u64, actual: u64 },
    InvalidJson(String),
    NonFiniteParameter,
}

impl fmt::Display for SaturatorModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion(version) => {
                write!(
                    f,
                    "unsupported saturator schema version {version}, expected {SATURATOR_SCHEMA_VERSION}"
                )
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "saturator envelope checksum mismatch: expected {expected:#018x}, actual {actual:#018x}"
                )
            }
            Self::InvalidJson(message) => {
                write!(f, "invalid saturator json payload: {message}")
            }
            Self::NonFiniteParameter => {
                write!(f, "non-finite or out-of-range saturator parameter")
            }
        }
    }
}

impl std::error::Error for SaturatorModelError {}
