pub mod commands;
pub mod masking;
pub mod objective;
pub mod runner;
pub mod session;
pub mod space;

pub const DEFAULT_AUTOMIX_MAX_ITERATIONS: usize = 20;
pub const HARD_AUTOMIX_MAX_ITERATIONS: usize = 64;
pub const DEFAULT_AUTOMIX_MAX_TOTAL_RENDER_SECS: f64 = 90.0;
pub const HARD_AUTOMIX_MAX_TOTAL_RENDER_SECS: f64 = 180.0;
pub const DEFAULT_AUTOMIX_TARGET_LOSS_THRESHOLD: f64 = 0.08;
pub const DEFAULT_AUTOMIX_PATIENCE: usize = 5;
pub const DEFAULT_AUTOMIX_STEP_BATCH_SIZE: usize = 4;
pub const MAX_AUTOMIX_STEP_BATCH_SIZE: usize = 16;
pub const MAX_AUTOMIX_CANDIDATES: usize = 3;
pub const DEFAULT_AUTOMIX_SINGLE_RENDER_MAX_SECS: f64 = 10.0;

pub(crate) const AUTOMIX_MIN_IMPROVEMENT: f64 = 1e-4;
pub(crate) const AUTOMIX_INITIAL_STEP_SIZE: f64 = 0.25;
pub(crate) const AUTOMIX_MIN_STEP_SIZE: f64 = 0.01;

pub use commands::{
    apply_automix_candidate, build_automix_adjustments, build_automix_commands,
    build_heuristic_candidate_values,
};
pub use masking::{
    ALL_SPECTRAL_BANDS, MASKING_ENERGY_FLOOR_DBFS, MASKING_FINDING_THRESHOLD,
    build_isolated_stem_project, compute_spectral_masking, render_track_stem, role_band_weight,
    role_priority,
};
pub use objective::{
    compute_automix_confidence, compute_automix_loss, is_automix_converged, merge_automix_policy,
};
pub use session::{AutoMixSession, AutoMixSessionConfig, AutoMixStopReason};
pub use space::{AutoMixParam, AutoMixParamTarget, AutoMixSpaceOptions, extract_automix_space};
