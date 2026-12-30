use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum ModFxModelError {
    UnsupportedSchemaVersion {
        found: u32,
        expected: u32,
    },
    ChecksumMismatch {
        expected: u64,
        found: u64,
    },
    InvalidJson(String),
    InvalidTapRange {
        tap_index: usize,
        field: &'static str,
    },
    InvalidFilterOrder {
        context: &'static str,
        low_cut_hz: f32,
        high_cut_hz: f32,
    },
    InvalidPhaserStages {
        stage: usize,
        found: u8,
    },
    InvalidBbdStages {
        found: u16,
    },
    InvalidDuckingParam {
        field: &'static str,
    },
    InvalidFeedbackParam {
        field: &'static str,
    },
    InvalidColorParam {
        field: &'static str,
    },
    InvalidModStageParam {
        stage: usize,
        field: &'static str,
    },
    InvalidGlobalParam {
        field: &'static str,
    },
}

impl fmt::Display for ModFxModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { found, expected } => {
                write!(
                    f,
                    "unsupported multitap_delay_mod_model schema version: found {found}, expected {expected}"
                )
            }
            Self::ChecksumMismatch { expected, found } => {
                write!(
                    f,
                    "multitap_delay_mod_model FNV-1a checksum mismatch: expected 0x{expected:016x}, found 0x{found:016x}"
                )
            }
            Self::InvalidJson(reason) => {
                write!(f, "invalid multitap_delay_mod_model JSON payload: {reason}")
            }
            Self::InvalidTapRange { tap_index, field } => {
                write!(
                    f,
                    "invalid tap {tap_index} parameter range in field {field}"
                )
            }
            Self::InvalidFilterOrder {
                context,
                low_cut_hz,
                high_cut_hz,
            } => {
                write!(
                    f,
                    "invalid filter order in {context}: low_cut_hz ({low_cut_hz}) must be < high_cut_hz ({high_cut_hz})"
                )
            }
            Self::InvalidPhaserStages { stage, found } => {
                write!(
                    f,
                    "invalid phaser_stages {found} in mod stage {stage} (allowed: 4, 6, 8, 10, 12)"
                )
            }
            Self::InvalidBbdStages { found } => {
                write!(
                    f,
                    "invalid bbd_stages {found} (allowed: 512, 1024, 2048, 4096)"
                )
            }
            Self::InvalidDuckingParam { field } => {
                write!(f, "invalid ducking parameter in field {field}")
            }
            Self::InvalidFeedbackParam { field } => {
                write!(f, "invalid feedback matrix parameter in field {field}")
            }
            Self::InvalidColorParam { field } => {
                write!(f, "invalid analog color parameter in field {field}")
            }
            Self::InvalidModStageParam { stage, field } => {
                write!(f, "invalid mod stage {stage} parameter in field {field}")
            }
            Self::InvalidGlobalParam { field } => {
                write!(f, "invalid global patch parameter in field {field}")
            }
        }
    }
}

impl std::error::Error for ModFxModelError {}
