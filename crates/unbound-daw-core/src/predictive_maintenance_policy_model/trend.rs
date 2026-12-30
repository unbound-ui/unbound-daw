use super::iso20816::{
    classify_asset_priority, classify_iso20816_zone, default_iso20816_thresholds,
    recommendation_for_priority, validate_threshold_band,
};
use super::types::{
    AssetDiagnosticSnapshot, MAX_TELEMETRY_RECORDS, MaintenanceEvaluationResult,
    PDM_POLICY_SCHEMA_VERSION, PdmPolicyError, PredictiveMaintenancePolicyModel,
    SupportMountingKind,
};
use std::collections::BTreeMap;

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn estimate_days_to_limit(
    velocity_rms_mm_s: f64,
    zone_c_max_mm_s: f64,
    trend_slope_mm_s_per_day: f64,
) -> Option<f64> {
    if trend_slope_mm_s_per_day.is_finite()
        && trend_slope_mm_s_per_day > 0.0
        && velocity_rms_mm_s.is_finite()
        && zone_c_max_mm_s.is_finite()
        && velocity_rms_mm_s < zone_c_max_mm_s
    {
        Some((zone_c_max_mm_s - velocity_rms_mm_s) / trend_slope_mm_s_per_day)
    } else {
        None
    }
}

pub fn validate_snapshot_metrics(snap: &AssetDiagnosticSnapshot) -> Result<(), PdmPolicyError> {
    if !snap.velocity_rms_mm_s.is_finite() || snap.velocity_rms_mm_s < 0.0 {
        return Err(PdmPolicyError::NonFiniteMetric {
            asset_id: snap.asset_id.clone(),
            metric: "速度有效值".to_string(),
        });
    }
    if !snap.acoustic_rms_dbfs.is_finite() {
        return Err(PdmPolicyError::NonFiniteMetric {
            asset_id: snap.asset_id.clone(),
            metric: "声学有效值".to_string(),
        });
    }
    if !snap.crest_factor.is_finite() {
        return Err(PdmPolicyError::NonFiniteMetric {
            asset_id: snap.asset_id.clone(),
            metric: "波峰因数".to_string(),
        });
    }
    if !snap.spectral_kurtosis.is_finite() {
        return Err(PdmPolicyError::NonFiniteMetric {
            asset_id: snap.asset_id.clone(),
            metric: "谱峭度".to_string(),
        });
    }
    if !snap.trend_slope_mm_s_per_day.is_finite() {
        return Err(PdmPolicyError::NonFiniteMetric {
            asset_id: snap.asset_id.clone(),
            metric: "日退化斜率".to_string(),
        });
    }
    Ok(())
}

pub fn evaluate_fleet_maintenance(
    model: &PredictiveMaintenancePolicyModel,
) -> Result<Vec<MaintenanceEvaluationResult>, PdmPolicyError> {
    model.validate()?;
    let mut results = Vec::with_capacity(model.snapshots.len());
    for snap in model.snapshots.values() {
        let zone = classify_iso20816_zone(snap.velocity_rms_mm_s, &model.thresholds)?;
        let priority = classify_asset_priority(
            zone,
            snap.crest_factor,
            snap.spectral_kurtosis,
            model.crest_factor_alert,
            model.kurtosis_alert,
        );
        let estimated_days_to_limit = estimate_days_to_limit(
            snap.velocity_rms_mm_s,
            model.thresholds.zone_c_max_mm_s,
            snap.trend_slope_mm_s_per_day,
        );
        let recommendation_zh = recommendation_for_priority(priority);
        results.push(MaintenanceEvaluationResult {
            asset_id: snap.asset_id.clone(),
            iso_zone: zone,
            priority,
            estimated_days_to_limit,
            recommendation_zh,
        });
    }
    Ok(results)
}

impl PredictiveMaintenancePolicyModel {
    pub fn default_policy(support_kind: SupportMountingKind) -> Self {
        Self {
            schema_version: PDM_POLICY_SCHEMA_VERSION,
            policy_name: "默认预测性维护策略".to_string(),
            support_kind,
            thresholds: default_iso20816_thresholds(support_kind),
            crest_factor_alert: 4.0,
            kurtosis_alert: 5.0,
            snapshots: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), PdmPolicyError> {
        validate_threshold_band(&self.thresholds)?;
        if self.snapshots.len() > MAX_TELEMETRY_RECORDS {
            return Err(PdmPolicyError::TelemetryCapacityExceeded);
        }
        if !self.crest_factor_alert.is_finite() {
            return Err(PdmPolicyError::NonFiniteMetric {
                asset_id: "global".to_string(),
                metric: "波峰因数告警门限".to_string(),
            });
        }
        if !self.kurtosis_alert.is_finite() {
            return Err(PdmPolicyError::NonFiniteMetric {
                asset_id: "global".to_string(),
                metric: "谱峭度告警门限".to_string(),
            });
        }
        for snap in self.snapshots.values() {
            validate_snapshot_metrics(snap)?;
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, PdmPolicyError> {
        self.checksum_fnv1a_64 = 0;
        let bytes =
            serde_json::to_vec(self).map_err(|err| PdmPolicyError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), PdmPolicyError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(PdmPolicyError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, PdmPolicyError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| PdmPolicyError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, PdmPolicyError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| PdmPolicyError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
