use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FmAdditiveModelError {
    UnsupportedSchemaVersion {
        found: u32,
        expected: u32,
    },
    ChecksumMismatch {
        expected: u64,
        found: u64,
    },
    InvalidJson(String),
    InvalidMsegPoints {
        channel: usize,
        reason: String,
    },
    InvalidOperatorIndex {
        channel: usize,
        index: u8,
        max_exclusive: u8,
    },
    InvalidPolyphonyLimit {
        found: u8,
        min: u8,
        max: u8,
    },
    NonFiniteParameter {
        field: &'static str,
    },
}

impl fmt::Display for FmAdditiveModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { found, expected } => {
                write!(
                    f,
                    "unsupported fm_additive_synth schema version: found {found}, expected {expected}"
                )
            }
            Self::ChecksumMismatch { expected, found } => {
                write!(
                    f,
                    "fm_additive_synth FNV-1a checksum mismatch: expected 0x{expected:016x}, found 0x{found:016x}"
                )
            }
            Self::InvalidJson(reason) => {
                write!(f, "invalid fm_additive_synth JSON payload: {reason}")
            }
            Self::InvalidMsegPoints { channel, reason } => {
                write!(f, "invalid MSEG channel {channel}: {reason}")
            }
            Self::InvalidOperatorIndex {
                channel,
                index,
                max_exclusive,
            } => {
                write!(
                    f,
                    "invalid operator index {index} in MSEG channel {channel} (must be < {max_exclusive})"
                )
            }
            Self::InvalidPolyphonyLimit { found, min, max } => {
                write!(
                    f,
                    "invalid polyphony limit {found} (must be within {min}..={max})"
                )
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "non-finite floating-point value in field {field}")
            }
        }
    }
}

impl std::error::Error for FmAdditiveModelError {}
