pub mod fft;
pub mod partitioned_conv;
pub mod procedural_ir;
pub mod wav_ir_loader;

#[cfg(test)]
mod tests;

use hound::SampleFormat;
use thiserror::Error;

pub use fft::{CAB_BLOCK_SIZE, CAB_FFT_SIZE, CAB_SPECTRUM_BINS, CabRadix2Fft, Complex};
pub use partitioned_conv::{
    HOT_SWAP_CROSSFADE_SAMPLES, MAX_IR_SAMPLES, MAX_PARTITIONS, PartitionedCabConvolver,
    PartitionedIrSpectrum, StereoPartitionedCabConvolver,
};
pub use procedural_ir::{
    CAB_PREVIEW_POINTS, CabModel, DEFAULT_PROCEDURAL_IR_SAMPLES_48K, DualMicSpec,
    FreqResponsePoint, MAX_ANGLE_DEG, MAX_AXIS_OFFSET, MAX_DISTANCE_CM, MAX_MIC_B_DELAY_MS,
    MIN_ANGLE_DEG, MIN_AXIS_OFFSET, MIN_DISTANCE_CM, MIN_MIC_B_DELAY_MS, MicModel,
    MicPlacementSpec, ProceduralCabIr, compute_log_frequency_response_64,
    synthesize_dual_mic_cab_ir,
};
pub use wav_ir_loader::{
    DEFAULT_LEADING_SILENCE_THRESHOLD_DBFS, DEFAULT_TARGET_IR_ENERGY_DB, LoadedWavIr,
    MAX_WAV_IR_BYTES, MAX_WAV_IR_CHANNELS, MAX_WAV_IR_DURATION_MS, MAX_WAV_IR_SAMPLE_RATE_HZ,
    MIN_WAV_IR_DURATION_MS, MIN_WAV_IR_RMS_DBFS, MIN_WAV_IR_SAMPLE_RATE_HZ, WavIrLoadConfig,
    load_user_wav_ir, load_user_wav_ir_bytes,
};

#[derive(Debug, Error)]
pub enum CabConvolverError {
    #[error("invalid fft size {0}: must be a power of two >= 2")]
    InvalidFftSize(usize),
    #[error("invalid max_partitions {0}: must be within 1..={MAX_PARTITIONS}")]
    InvalidPartitionCount(usize),
    #[error(
        "invalid sample rate {0} Hz: must be within {MIN_WAV_IR_SAMPLE_RATE_HZ}..={MAX_WAV_IR_SAMPLE_RATE_HZ}"
    )]
    InvalidSampleRate(u32),
    #[error("invalid parameter '{name}': {value}")]
    InvalidParam { name: &'static str, value: f64 },
    #[error("impulse response is empty")]
    EmptyIr,
    #[error("impulse response length {actual_samples} exceeds maximum {max_samples} samples")]
    IrTooLong {
        actual_samples: usize,
        max_samples: usize,
    },
    #[error("partition count {actual} exceeds convolver capacity {capacity}")]
    PartitionCapacityExceeded { actual: usize, capacity: usize },
    #[error("non-finite sample detected at index {index}")]
    NonFiniteSample { index: usize },
    #[error("block length mismatch: input={input_len}, output={output_len}")]
    BlockLengthMismatch { input_len: usize, output_len: usize },
    #[error("block length {0} must be a multiple of {CAB_BLOCK_SIZE}")]
    InvalidBlockLength(usize),
    #[error("failed to read wav ir file: {0}")]
    Io(#[from] std::io::Error),
    #[error("wav ir size {actual_bytes} bytes exceeds limit {max_bytes} bytes")]
    FileTooLarge { actual_bytes: u64, max_bytes: u64 },
    #[error("malformed or unsupported wav container: {0}")]
    InvalidWav(String),
    #[error("unsupported wav channel count {channels}; allowed 1..={max_channels}")]
    UnsupportedChannels { channels: u16, max_channels: u16 },
    #[error("unsupported wav sample format {format:?} with {bits_per_sample} bits per sample")]
    UnsupportedSampleFormat {
        format: SampleFormat,
        bits_per_sample: u16,
    },
    #[error("wav ir duration {duration_ms:.3} ms is shorter than minimum {min_duration_ms:.3} ms")]
    DurationTooShort {
        duration_ms: f64,
        min_duration_ms: f64,
    },
    #[error("wav ir duration {duration_ms:.3} ms exceeds maximum {max_duration_ms:.3} ms")]
    DurationTooLong {
        duration_ms: f64,
        max_duration_ms: f64,
    },
    #[error("wav ir is effectively silent: rms {rms_dbfs:.2} dBFS < {min_rms_dbfs:.2} dBFS")]
    SilentIr { rms_dbfs: f64, min_rms_dbfs: f64 },
}
