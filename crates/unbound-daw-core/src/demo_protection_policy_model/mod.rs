pub mod schedule;
pub mod types;

#[cfg(test)]
mod tests;

pub use schedule::{build_guard_schedule, is_isrc_exempt, validate_policy};
pub use types::{
    DemoGuardMode, DemoPolicyError, DemoProtectionPolicy, GuardEventSegment, GuardWindowSpec,
    MAX_DURATION_MS, MAX_INTERVAL_MS, MAX_LEVEL_DBFS, MIN_CUTOFF_LIMIT_MS, MIN_DURATION_MS,
    MIN_INTERVAL_MS, MIN_LEVEL_DBFS, SILENCE_DROP_ATTENUATION_DB,
};
