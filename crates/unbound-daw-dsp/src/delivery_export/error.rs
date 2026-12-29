use thiserror::Error;

#[derive(Debug, Error)]
pub enum DeliveryExportError {
    #[error("invalid render range: start {start} must be strictly less than end {end}")]
    InvalidRenderRange { start: u64, end: u64 },
    #[error("invalid sample rate {0} Hz")]
    InvalidSampleRate(u32),
    #[error("invalid loudness target {0} LUFS")]
    InvalidLoudnessTarget(f64),
    #[error("invalid true peak ceiling {0} dBTP")]
    InvalidTruePeakCeiling(f64),
    #[error("invalid output directory")]
    InvalidOutputDir,
    #[error("invalid file prefix '{0}'")]
    InvalidFilePrefix(String),
    #[error("no stems selected for SelectedStems export mode")]
    EmptyStemSelection,
    #[error("unknown track id {0}")]
    UnknownTrackId(u64),
    #[error("invalid flac parameters: {0}")]
    InvalidFlacSpec(String),
    #[error("invalid flac stream: {0}")]
    InvalidFlacStream(String),
    #[error("invalid vorbis parameters: {0}")]
    InvalidVorbisSpec(String),
    #[error("invalid vorbis stream: {0}")]
    InvalidVorbisStream(String),
    #[error("invalid mp3 parameters: {0}")]
    InvalidMp3Spec(String),
    #[error("invalid mp3 stream: {0}")]
    InvalidMp3Stream(String),
    #[error("atomic delivery bundle failed and rolled back: {0}")]
    AtomicBundleRollback(String),
    #[error("dsp error: {0}")]
    Dsp(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("wav error: {0}")]
    Wav(String),
}
