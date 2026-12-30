pub mod bark_grid;
pub mod error;
pub mod masking_detector;
pub mod report;
pub mod resonance_diagnoser;
pub mod suggestion_planner;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use bark_grid::{
    DOWNWARD_MASKING_SLOPE_DB_PER_BARK, MAX_GRID_FREQ_HZ, MIN_EFFECTIVE_DB, MIN_GRID_FREQ_HZ,
    UPWARD_MASKING_SLOPE_DB_PER_BARK, band_barks, band_center_hz, band_centers_hz,
    compute_effective_masking_db, hz_to_bark, nearest_band_index, schroeder_spread_db,
};
pub use error::MaskingPlannerError;
pub use masking_detector::{
    COLLISION_NORMALIZATION_DB, CollisionCluster, MILD_SEVERITY_THRESHOLD,
    MODERATE_SEVERITY_THRESHOLD, MaskingCollisionBand, MaskingSeverity, SEVERE_SEVERITY_THRESHOLD,
    aggregate_collision_clusters, classify_severity, detect_masking_collisions,
};
pub use report::{
    MaskingDiagnosisReport, build_diagnosis_report, compute_overall_clarity_score,
    format_report_summary_zh,
};
pub use resonance_diagnoser::{ResonanceHotspot, diagnose_resonance_hotspots};
pub use suggestion_planner::{
    PlannerSuggestionKind, SmartDynamicsSuggestion, plan_smart_suggestions,
};

pub const MASKING_BAND_COUNT: usize = 32;
pub const MAX_SUGGESTIONS: usize = 6;

pub const DEFAULT_NOISE_FLOOR_DB: f64 = -36.0;
pub const DEFAULT_RESONANCE_PROMINENCE_THRESHOLD_DB: f64 = 4.5;
pub const DEFAULT_TRANSIENT_CREST_THRESHOLD_DB: f64 = 9.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectrumBandProfile {
    pub band_energy_db: [f64; MASKING_BAND_COUNT],
    pub band_peak_db: [f64; MASKING_BAND_COUNT],
    pub band_crest_db: [f64; MASKING_BAND_COUNT],
    pub valid_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MaskingPlannerConfig {
    pub noise_floor_db: f64,
    pub resonance_prominence_threshold_db: f64,
    pub transient_crest_threshold_db: f64,
}

impl Default for MaskingPlannerConfig {
    fn default() -> Self {
        Self {
            noise_floor_db: DEFAULT_NOISE_FLOOR_DB,
            resonance_prominence_threshold_db: DEFAULT_RESONANCE_PROMINENCE_THRESHOLD_DB,
            transient_crest_threshold_db: DEFAULT_TRANSIENT_CREST_THRESHOLD_DB,
        }
    }
}

pub fn analyze_masking_and_plan(
    main_profile: &SpectrumBandProfile,
    sidechain_profile: Option<&SpectrumBandProfile>,
    config: &MaskingPlannerConfig,
) -> Result<MaskingDiagnosisReport, MaskingPlannerError> {
    validate_config(config)?;
    validate_profile(main_profile, "main")?;
    if let Some(sc) = sidechain_profile {
        validate_profile(sc, "sidechain")?;
    }

    let collision_bands = detect_masking_collisions(main_profile, sidechain_profile, config);
    let clusters = aggregate_collision_clusters(&collision_bands, main_profile, sidechain_profile);
    let hotspots = diagnose_resonance_hotspots(main_profile, config);
    let suggestions = plan_smart_suggestions(&clusters, &hotspots, config);

    Ok(build_diagnosis_report(
        collision_bands,
        hotspots,
        suggestions,
    ))
}

fn validate_config(config: &MaskingPlannerConfig) -> Result<(), MaskingPlannerError> {
    if !config.noise_floor_db.is_finite()
        || config.noise_floor_db < -120.0
        || config.noise_floor_db > -6.0
    {
        return Err(MaskingPlannerError::InvalidConfigValue {
            field: "noise_floor_db",
        });
    }
    if !config.resonance_prominence_threshold_db.is_finite()
        || config.resonance_prominence_threshold_db <= 0.0
        || config.resonance_prominence_threshold_db > 36.0
    {
        return Err(MaskingPlannerError::InvalidConfigValue {
            field: "resonance_prominence_threshold_db",
        });
    }
    if !config.transient_crest_threshold_db.is_finite()
        || config.transient_crest_threshold_db <= 0.0
        || config.transient_crest_threshold_db > 36.0
    {
        return Err(MaskingPlannerError::InvalidConfigValue {
            field: "transient_crest_threshold_db",
        });
    }
    Ok(())
}

fn validate_profile(
    profile: &SpectrumBandProfile,
    track: &'static str,
) -> Result<(), MaskingPlannerError> {
    if profile.valid_frames == 0 {
        return Err(MaskingPlannerError::EmptyProfileFrames { track });
    }
    let mut idx = 0;
    while idx < MASKING_BAND_COUNT {
        if !profile.band_energy_db[idx].is_finite() {
            return Err(MaskingPlannerError::NonFiniteProfileValue {
                track,
                field: "band_energy_db",
                band_index: idx,
            });
        }
        if !profile.band_peak_db[idx].is_finite() {
            return Err(MaskingPlannerError::NonFiniteProfileValue {
                track,
                field: "band_peak_db",
                band_index: idx,
            });
        }
        if !profile.band_crest_db[idx].is_finite() {
            return Err(MaskingPlannerError::NonFiniteProfileValue {
                track,
                field: "band_crest_db",
                band_index: idx,
            });
        }
        idx += 1;
    }
    Ok(())
}
