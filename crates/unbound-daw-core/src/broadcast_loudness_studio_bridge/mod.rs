use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::broadcast_loudness_spec::{
    BROADCAST_LOUDNESS_QC_EXTENSION_KEY, BROADCAST_LOUDNESS_SCHEMA_VERSION_V1,
    BroadcastLoudnessConfig, BroadcastLoudnessError, LoudnessMeasurement, LoudnessPenaltyEvaluator,
    LoudnessPenaltyMatrix, LoudnessStandardId, MasterMetadata, QcCertificate,
    load_broadcast_loudness_config, remove_broadcast_loudness_config,
    save_broadcast_loudness_config,
};
use crate::model::Project;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BroadcastLoudnessHealthReport {
    pub valid: bool,
    pub present_in_project: bool,
    pub extra_key: String,
    pub schema_version: u32,
    pub primary_standard_code: String,
    pub comparison_count: usize,
    pub fnv1a_checksum: u64,
    pub error_message: Option<String>,
}

pub fn compute_broadcast_loudness_checksum(
    config: &BroadcastLoudnessConfig,
) -> Result<u64, BroadcastLoudnessError> {
    config.validate()?;
    let payload = serde_json::to_string(config).map_err(|err| {
        BroadcastLoudnessError::SerializationFailed {
            message: err.to_string(),
        }
    })?;
    Ok(fnv1a_64(payload.as_bytes()))
}

pub fn load_project_broadcast_loudness_config(
    project: &Project,
) -> Result<Option<BroadcastLoudnessConfig>, BroadcastLoudnessError> {
    load_broadcast_loudness_config(project)
}

#[must_use]
pub fn load_project_broadcast_loudness_config_with_fallback(
    project: &Project,
) -> (BroadcastLoudnessConfig, Option<BroadcastLoudnessError>) {
    match load_project_broadcast_loudness_config(project) {
        Ok(Some(cfg)) => (cfg, None),
        Ok(None) => (BroadcastLoudnessConfig::default(), None),
        Err(err) => (BroadcastLoudnessConfig::default(), Some(err)),
    }
}

pub fn save_project_broadcast_loudness_config(
    project: &mut Project,
    config: &BroadcastLoudnessConfig,
) -> Result<u64, BroadcastLoudnessError> {
    config.validate()?;
    let checksum = compute_broadcast_loudness_checksum(config)?;
    save_broadcast_loudness_config(project, config)?;
    Ok(checksum)
}

pub fn store_project_broadcast_loudness_optional(
    project: &mut Project,
    config: Option<&BroadcastLoudnessConfig>,
) -> Result<(), BroadcastLoudnessError> {
    match config {
        Some(cfg) => {
            cfg.validate()?;
            save_broadcast_loudness_config(project, cfg)
        }
        None => {
            remove_broadcast_loudness_config(project);
            Ok(())
        }
    }
}

pub fn project_broadcast_loudness_checksum(
    project: &Project,
) -> Result<Option<u64>, BroadcastLoudnessError> {
    match load_project_broadcast_loudness_config(project)? {
        Some(cfg) => Ok(Some(compute_broadcast_loudness_checksum(&cfg)?)),
        None => Ok(None),
    }
}

#[must_use]
pub fn broadcast_loudness_health_check(project: &Project) -> BroadcastLoudnessHealthReport {
    let present_in_project = project
        .extra_fields
        .contains_key(BROADCAST_LOUDNESS_QC_EXTENSION_KEY);
    match load_project_broadcast_loudness_config(project) {
        Ok(Some(cfg)) => {
            let checksum = compute_broadcast_loudness_checksum(&cfg).unwrap_or(0);
            BroadcastLoudnessHealthReport {
                valid: checksum != 0,
                present_in_project,
                extra_key: BROADCAST_LOUDNESS_QC_EXTENSION_KEY.to_owned(),
                schema_version: cfg.schema_version,
                primary_standard_code: cfg.primary_standard.code().to_owned(),
                comparison_count: cfg.comparison_standards.len(),
                fnv1a_checksum: checksum,
                error_message: None,
            }
        }
        Ok(None) => BroadcastLoudnessHealthReport {
            valid: true,
            present_in_project: false,
            extra_key: BROADCAST_LOUDNESS_QC_EXTENSION_KEY.to_owned(),
            schema_version: BROADCAST_LOUDNESS_SCHEMA_VERSION_V1,
            primary_standard_code: LoudnessStandardId::EbuR128.code().to_owned(),
            comparison_count: 0,
            fnv1a_checksum: 0,
            error_message: None,
        },
        Err(err) => BroadcastLoudnessHealthReport {
            valid: false,
            present_in_project,
            extra_key: BROADCAST_LOUDNESS_QC_EXTENSION_KEY.to_owned(),
            schema_version: BROADCAST_LOUDNESS_SCHEMA_VERSION_V1,
            primary_standard_code: LoudnessStandardId::EbuR128.code().to_owned(),
            comparison_count: 0,
            fnv1a_checksum: 0,
            error_message: Some(err.to_string()),
        },
    }
}

#[must_use]
pub fn evaluate_config_penalties(
    config: &BroadcastLoudnessConfig,
) -> Option<LoudnessPenaltyMatrix> {
    let measurement = config.last_measurement.as_ref()?;
    Some(LoudnessPenaltyEvaluator::evaluate_all(measurement))
}

pub fn generate_config_qc_certificate(
    config: &BroadcastLoudnessConfig,
    metadata: MasterMetadata,
) -> Result<QcCertificate, BroadcastLoudnessError> {
    config.validate()?;
    let measurement = config
        .last_measurement
        .unwrap_or_else(showcase_loudness_measurement);
    QcCertificate::generate(metadata, config.primary_standard, measurement)
}

#[must_use]
pub fn showcase_loudness_measurement() -> LoudnessMeasurement {
    LoudnessMeasurement {
        integrated_lufs: -14.2,
        true_peak_dbtp: -1.1,
        lra_lu: 7.4,
        plr_lu: 13.1,
        momentary_max_lufs: Some(-10.8),
        short_term_max_lufs: Some(-12.1),
        dialogue_gated_lufs: Some(-15.0),
    }
}

#[must_use]
pub fn showcase_broadcast_loudness_config() -> BroadcastLoudnessConfig {
    let measurement = showcase_loudness_measurement();
    let metadata = MasterMetadata {
        project_title: "广播母带质检示范工程".to_owned(),
        track_title: "主轨母带示范".to_owned(),
        artist: "母带总控席".to_owned(),
        isrc: None,
        sample_rate_hz: 48_000,
        bit_depth: 24,
        channel_count: 2,
        duration_ms: 214_500,
        timestamp_utc: "2026-12-30T12:00:00Z".to_owned(),
    };
    let checksum_hex = QcCertificate::generate(metadata, LoudnessStandardId::EbuR128, measurement)
        .map(|cert| cert.fnv1a_checksum_hex)
        .ok();

    let mut cfg = BroadcastLoudnessConfig {
        schema_version: BROADCAST_LOUDNESS_SCHEMA_VERSION_V1,
        primary_standard: LoudnessStandardId::EbuR128,
        comparison_standards: LoudnessStandardId::ALL.into_iter().collect::<BTreeSet<_>>(),
        limiter_ceiling_dbtp: -1.0,
        norm_audition_enabled: false,
        dialogue_gating_enabled: true,
        custom_target_lufs: None,
        last_measurement: Some(measurement),
        last_certificate_checksum_hex: checksum_hex,
        extra_metadata: BTreeMap::new(),
    };
    cfg = cfg.sanitized();
    cfg
}
