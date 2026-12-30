pub mod align_engine;
pub mod mel_envelope;
pub mod sakoe_chiba_dtw;
pub mod transient_guard;
pub mod wsola_psola;

#[cfg(test)]
mod tests;

pub use align_engine::{
    PitchAlignContour, TimeWarpCurve, VocalAlignAnalyzer, VocalAlignDspConfig, VocalAlignDspError,
    VocalAlignWarper,
};
pub use mel_envelope::{
    DEFAULT_MEL_BANDS, HF_TRANSIENT_CUTOFF_HZ, MAX_MEL_HZ, MIN_MEL_HZ,
    MelBandpassEnvelopeExtractor, MelEnvelopeFeatures,
};
pub use sakoe_chiba_dtw::{DtwSolveParams, SakoeChibaDtwSolver};
pub use transient_guard::{apply_transient_protection, detect_transients};
pub use wsola_psola::{TransientFormantWarper, estimate_local_period_samples};
