use thiserror::Error;

#[derive(Debug, Error)]
pub enum StreamingStemExportError {
    #[error("invalid chunk_frames {chunk_frames}: must be within [{min}, {max}]")]
    InvalidChunkFrames {
        chunk_frames: usize,
        min: usize,
        max: usize,
    },
    #[error("invalid render range: start {start} must be strictly less than end {end}")]
    InvalidRenderRange { start: u64, end: u64 },
    #[error("invalid sample rate {0} Hz")]
    InvalidSampleRate(u32),
    #[error("invalid loudness target {0} LUFS")]
    InvalidLoudnessTarget(f64),
    #[error("invalid true peak ceiling {0} dBTP")]
    InvalidTruePeakCeiling(f64),
    #[error("invalid tail trim config: {0}")]
    InvalidTailTrimConfig(String),
    #[error("invalid disk safety margin {0}%")]
    InvalidDiskSafetyMargin(u32),
    #[error("output directory must not be empty")]
    InvalidOutputDir,
    #[error("invalid file prefix '{0}'")]
    InvalidFilePrefix(String),
    #[error("stem target list must not be empty")]
    EmptyStemList,
    #[error("duplicate stem id '{0}'")]
    DuplicateStemId(String),
    #[error(
        "insufficient disk space: required {required_bytes} bytes, available {available_bytes} bytes"
    )]
    InsufficientDiskSpace {
        required_bytes: u64,
        available_bytes: u64,
    },
    #[error(
        "export cancelled after {completed_stems}/{total_stems} stems ({completed_frames} frames)"
    )]
    Cancelled {
        completed_stems: usize,
        total_stems: usize,
        completed_frames: u64,
    },
    #[error("render source failed on stem '{stem_id}': {reason}")]
    RenderSourceFailed { stem_id: String, reason: String },
    #[error(
        "chunk length mismatch: expected {expected} frames, got left={actual_left} right={actual_right}"
    )]
    ChunkLengthMismatch {
        expected: usize,
        actual_left: usize,
        actual_right: usize,
    },
    #[error("wav encoding error: {0}")]
    Wav(String),
    #[error("checkpoint journal parse error: {0}")]
    CheckpointParse(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
