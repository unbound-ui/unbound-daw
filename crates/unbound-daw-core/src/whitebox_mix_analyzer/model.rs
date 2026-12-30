use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION: u32 = 1;
pub const WHITEBOX_MIX_ADVISOR_STORAGE_KEY: &str = "whitebox_mix_advisor_v1";
pub const WHITEBOX_MIX_ADVISOR_RULESET_VERSION: &str = "1.0.0-whitebox";
pub const MAX_DIAGNOSTIC_FINDINGS: usize = 64;
pub const MAX_PROPOSED_PARAMS_PER_FINDING: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DiagnosticCategory {
    SpectralBalance,
    LowEndMono,
    FrequencyMasking,
    DynamicRange,
    SibilanceControl,
    ResonancePeak,
    HeadroomSafety,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DiagnosticSeverity {
    Info,
    Notice,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticFeatureSnapshot {
    pub track_id: String,
    pub sample_rate_hz: u32,
    pub spectral_tilt_db_per_oct: f32,
    pub low_mid_ratio_db: f32,
    pub masking_index: f32,
    pub crest_factor_db: f32,
    pub low_band_correlation: f32,
    pub sibilance_ratio_db: f32,
    pub max_resonance_prominence_db: f32,
    pub resonance_freq_hz: f32,
    pub true_peak_dbfs: f32,
    pub integrated_lufs: f32,
    pub band_energies_db: [f32; 8],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticEvidence {
    pub rule_id: String,
    pub metric_key: String,
    pub measured_value: f32,
    pub target_low: f32,
    pub target_high: f32,
    pub deviation: f32,
    pub unit: String,
    pub explanation_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProposedParameterDelta {
    pub target_track_id: String,
    pub processor_slot: String,
    pub param_id: String,
    pub current_value: f32,
    pub suggested_value: f32,
    pub min_value: f32,
    pub max_value: f32,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticFinding {
    pub finding_id: String,
    pub track_id: String,
    pub category: DiagnosticCategory,
    pub severity: DiagnosticSeverity,
    pub confidence_bps: u16,
    pub priority_score: u32,
    pub title_key: String,
    pub rationale_key: String,
    pub evidence: Vec<DiagnosticEvidence>,
    pub proposed_deltas: Vec<ProposedParameterDelta>,
    pub suppressed_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MixAdvisorRuleThresholds {
    pub tilt_low_db_per_oct: f32,
    pub tilt_high_db_per_oct: f32,
    pub masking_warn_threshold: f32,
    pub low_corr_warn_threshold: f32,
    pub crest_min_db: f32,
    pub sibilance_warn_db: f32,
    pub resonance_warn_db: f32,
    pub true_peak_ceiling_dbfs: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MixAdvisorReport {
    pub schema_version: u32,
    pub ruleset_version: String,
    pub analyzed_tracks: Vec<String>,
    pub findings: Vec<DiagnosticFinding>,
    pub suppressed_count: usize,
    pub rule_hit_counts: BTreeMap<String, u32>,
}

pub fn default_rule_thresholds() -> MixAdvisorRuleThresholds {
    MixAdvisorRuleThresholds {
        tilt_low_db_per_oct: -6.5,
        tilt_high_db_per_oct: -2.0,
        masking_warn_threshold: 0.55,
        low_corr_warn_threshold: 0.50,
        crest_min_db: 7.0,
        sibilance_warn_db: -6.0,
        resonance_warn_db: 8.0,
        true_peak_ceiling_dbfs: -1.0,
    }
}

pub fn finite_or_default(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

pub fn sanitize_feature_snapshot(snapshot: &AcousticFeatureSnapshot) -> AcousticFeatureSnapshot {
    let mut band_energies_db = [0.0; 8];
    let mut idx = 0;
    while idx < 8 {
        band_energies_db[idx] = finite_or_default(snapshot.band_energies_db[idx], -90.0);
        idx += 1;
    }

    AcousticFeatureSnapshot {
        track_id: snapshot.track_id.clone(),
        sample_rate_hz: snapshot.sample_rate_hz,
        spectral_tilt_db_per_oct: finite_or_default(snapshot.spectral_tilt_db_per_oct, -4.25),
        low_mid_ratio_db: finite_or_default(snapshot.low_mid_ratio_db, 0.0),
        masking_index: finite_or_default(snapshot.masking_index, 0.0).clamp(0.0, 1.0),
        crest_factor_db: finite_or_default(snapshot.crest_factor_db, 10.0).max(0.0),
        low_band_correlation: finite_or_default(snapshot.low_band_correlation, 1.0)
            .clamp(-1.0, 1.0),
        sibilance_ratio_db: finite_or_default(snapshot.sibilance_ratio_db, -18.0),
        max_resonance_prominence_db: finite_or_default(snapshot.max_resonance_prominence_db, 0.0)
            .max(0.0),
        resonance_freq_hz: finite_or_default(snapshot.resonance_freq_hz, 1000.0)
            .clamp(20.0, 20000.0),
        true_peak_dbfs: finite_or_default(snapshot.true_peak_dbfs, -6.0),
        integrated_lufs: finite_or_default(snapshot.integrated_lufs, -14.0),
        band_energies_db,
    }
}
