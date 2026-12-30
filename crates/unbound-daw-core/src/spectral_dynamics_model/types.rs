use serde::{Deserialize, Serialize};

pub const SPECTRAL_DYNAMICS_EXTENSION_KEY: &str = "spectral_dynamics_studio_v1";
pub const SPECTRAL_DYNAMICS_SCHEMA_VERSION: u32 = 1;
pub const MAX_DYNAMIC_EQ_NODES: usize = 12;
pub const MAX_RESONANCE_WEIGHT_NODES: usize = 4;
pub const TRANSIENT_BAND_COUNT: usize = 4;

pub const MIN_FREQ_HZ: f64 = 20.0;
pub const MAX_FREQ_HZ: f64 = 20_000.0;
pub const MIN_UNIT_RATIO: f64 = 0.0;
pub const MAX_UNIT_RATIO: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EqFilterShape {
    Bell,
    LowShelf,
    HighShelf,
    LowCut,
    HighCut,
    TiltShelf,
    Notch,
    BandPass,
}

impl EqFilterShape {
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Bell => 0,
            Self::LowShelf => 1,
            Self::HighShelf => 2,
            Self::LowCut => 3,
            Self::HighCut => 4,
            Self::TiltShelf => 5,
            Self::Notch => 6,
            Self::BandPass => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ChannelProcessingMode {
    Stereo,
    Mid,
    Side,
    Left,
    Right,
}

impl ChannelProcessingMode {
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Stereo => 0,
            Self::Mid => 1,
            Self::Side => 2,
            Self::Left => 3,
            Self::Right => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ResonanceCharacterMode {
    Soft,
    Hard,
}

impl ResonanceCharacterMode {
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Soft => 0,
            Self::Hard => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AuditionListenMode {
    Program,
    ResonanceDelta,
    TransientDelta,
    SustainDelta,
    ExternalSidechain,
}

impl AuditionListenMode {
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Program => 0,
            Self::ResonanceDelta => 1,
            Self::TransientDelta => 2,
            Self::SustainDelta => 3,
            Self::ExternalSidechain => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AbComparisonSlot {
    SlotA,
    SlotB,
}

impl AbComparisonSlot {
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::SlotA => 0,
            Self::SlotB => 1,
        }
    }
}

#[must_use]
pub fn normalize_signed_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}
