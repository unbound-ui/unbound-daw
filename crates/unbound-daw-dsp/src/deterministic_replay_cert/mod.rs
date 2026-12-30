pub mod automation_eval;
pub mod bus_128;
pub mod checksum;
pub mod error;
pub mod verifier;

#[cfg(test)]
mod tests;

pub use automation_eval::{
    MAX_AUTO_CUTOFF_HZ, MAX_AUTO_GAIN, MIN_AUTO_CUTOFF_HZ, MIN_AUTO_GAIN, TrackAutomationParams,
    evaluate_track_cutoff_hz, evaluate_track_gain, one_pole_alpha,
};
pub use bus_128::{
    CertTrackState, Deterministic128TrackKernel, REPLAY_CERT_CEILING_LINEAR,
    REPLAY_CERT_DEFAULT_BLOCK, REPLAY_CERT_TRACKS, ReplayCertConfig, SoftCeilingGuard,
};
pub use checksum::{
    REPLAY_CERT_QUANTIZATION_STEP, StreamingGoldenChecksum, compute_stereo_golden_checksum,
    quantize_sample_for_checksum,
};
pub use error::ReplayCertError;
pub use verifier::{
    BlockSizeComparison, DualPathCertReport, NumericImmunityReport, REPLAY_CERT_MAX_ABS_DIFF,
    REPLAY_CERT_STANDARD_BLOCK_SIZES, ReplayComparisonResult, compare_stereo_paths,
    run_dual_path_certification, run_dual_path_certification_detailed,
    verify_numeric_hazard_immunity,
};
