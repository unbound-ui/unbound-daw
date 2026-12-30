use thiserror::Error;

use crate::film_timecode::frame_rate::{FilmFrameRate, SubframeMode};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum FilmTimecodeError {
    #[error("hours {hours} out of range 0..24")]
    InvalidHours { hours: u8 },
    #[error("minutes {minutes} out of range 0..60")]
    InvalidMinutes { minutes: u8 },
    #[error("seconds {seconds} out of range 0..60")]
    InvalidSeconds { seconds: u8 },
    #[error("frames {frames} out of range 0..{nominal_fps} for rate {rate}")]
    InvalidFrames {
        frames: u8,
        nominal_fps: u8,
        rate: FilmFrameRate,
    },
    #[error("subframes {subframes} out of range 0..{subframes_per_frame}")]
    InvalidSubframes {
        subframes: u8,
        subframes_per_frame: u8,
    },
    #[error(
        "dropped frame {hours:02}:{minutes:02}:{seconds:02};{frames:02} is invalid in 29.97 DF"
    )]
    DroppedFrame {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    #[error("frame index {frame} out of 24-hour range 0..{max_exclusive}")]
    FrameOutOfRange { frame: u64, max_exclusive: u64 },
    #[error("subframe index {subframe} out of 24-hour range 0..{max_exclusive}")]
    SubframeOutOfRange { subframe: u128, max_exclusive: u128 },
    #[error("offset {offset} from {base} is out of valid 24-hour range 0..{max_exclusive}")]
    OffsetOutOfRange {
        base: i128,
        offset: i128,
        max_exclusive: i128,
    },
    #[error("arithmetic overflow during exact timecode conversion")]
    ArithmeticOverflow,
    #[error("invalid timecode format: {input}")]
    ParseError { input: String },
    #[error("invalid ruler view range: start {start} > end {end}")]
    InvalidViewRange { start: u64, end: u64 },
    #[error("invalid ruler width: {width_px}")]
    InvalidRulerWidth { width_px: f32 },
    #[error("invalid max_ticks {max_ticks}: must be at least 1")]
    InvalidMaxTicks { max_ticks: usize },
    #[error("unsupported film_scoring_v1 schema version {found}, expected {expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("missing schema_version in film_scoring_v1 payload")]
    MissingSchemaVersion,
    #[error("frame rate mismatch: expected {expected}, found {found}")]
    FrameRateMismatch {
        expected: FilmFrameRate,
        found: FilmFrameRate,
    },
    #[error("subframe mode mismatch: expected {expected:?}, found {found:?}")]
    SubframeModeMismatch {
        expected: SubframeMode,
        found: SubframeMode,
    },
    #[error("frame offset {frame_offset} exceeds 24-hour bound {max_abs}")]
    InvalidFrameOffset { frame_offset: i64, max_abs: i64 },
    #[error("persistence serialization error: {message}")]
    PersistenceError { message: String },
}
