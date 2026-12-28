mod fixtures;
mod gate;
mod report;
mod runner;

use thiserror::Error;

use crate::DspError;
use crate::mastering_chain::MasteringChainError;
use crate::sampler_matrix::SamplerMatrixError;
use crate::stretch::StretchError;

pub use fixtures::{
    DEFAULT_BENCH_SEED, ElasticStretchFixture, PerfBenchConfig, SUPPORTED_BLOCK_SIZES,
    SUPPORTED_SAMPLE_RATES_HZ, StressFixture, StressProfile, SubsystemTrackCounts,
    build_stress_fixture,
};
pub use gate::{
    BenchGateVerdict, BenchGateViolation, DEFAULT_PARITY_MAX_ABS_DIFF, DEFAULT_PARITY_MAX_RMS_DIFF,
    ParityMetrics, PerfBenchBudget, compute_stereo_parity, default_perf_acoustic_policy,
    enforce_perf_gate, evaluate_perf_gate,
};
pub use report::{
    AcousticSummary, BlockTimingStats, HotspotCategory, HotspotEntry, PerfBenchReport,
};
pub use runner::{
    PerfBenchSession, render_offline_reference, run_benchmark, run_benchmark_with_block_hook,
};

#[derive(Debug, Error)]
pub enum PerfBenchError {
    #[error("unsupported sample rate {sample_rate_hz} Hz; expected 44100 or 48000")]
    UnsupportedSampleRate { sample_rate_hz: u32 },
    #[error("unsupported block size {block_frames}; expected one of 64, 128, 256, 512")]
    UnsupportedBlockSize { block_frames: usize },
    #[error("invalid block count {block_count}; expected at least 1")]
    InvalidBlockCount { block_count: usize },
    #[error("output buffer length mismatch: left={left}, right={right}, expected={expected}")]
    OutputBufferLengthMismatch {
        left: usize,
        right: usize,
        expected: usize,
    },
    #[error("invalid budget parameter '{field}': {value}")]
    InvalidBudget { field: &'static str, value: f64 },
    #[error("performance regression gate failed with {count} violation(s): {summary}")]
    GateFailed {
        count: usize,
        summary: String,
        violations: Vec<BenchGateViolation>,
    },
    #[error(transparent)]
    Dsp(#[from] DspError),
    #[error(transparent)]
    SamplerMatrix(#[from] SamplerMatrixError),
    #[error(transparent)]
    Stretch(#[from] StretchError),
    #[error(transparent)]
    Mastering(#[from] MasteringChainError),
}
