pub mod bench_64track;
pub mod block_smoother;
pub mod route_mod_eval;
pub mod sliding_max_limiter;
pub mod soa_voice_bank;
pub mod stereo_biquad;

pub use bench_64track::{
    BENCH_BLOCK_FRAMES, BENCH_SAMPLE_RATE_HZ, BENCH_TRACK_COUNT, Bench64TrackConfig,
    Bench64TrackReport, run_64track_benchmark,
};
pub use block_smoother::{
    BlockGainRamp, BranchlessBlockSmoother, EngineScratchBuffers, SIMD_LANE_WIDTH,
    fill_ramp_buffer, mix_add_mono_ramp, mix_add_stereo_pan_send, mix_add_stereo_ramp,
};
pub use route_mod_eval::{
    DEFAULT_MOD_CONTROL_INTERVAL, ResolvedModRoute, ResolvedModTarget, RouteDrivenModEvaluator,
};
pub use sliding_max_limiter::{FastMasteringLimiter, FastSidechainCompressor, MonotonicMaxWindow};
pub use soa_voice_bank::{SOA_MAX_VOICES, SoaVoiceBank, VoiceEnvStage};
pub use stereo_biquad::{
    DEFAULT_EQ_CONTROL_INTERVAL, StereoBiquadCoeffs, StereoBiquadState, StereoMultiBandEq,
    StereoThreeBandEq,
};
