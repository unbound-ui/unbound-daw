use crate::low_alt_uav_incident_model::types::{
    AirspaceZonePolicy, UavAcousticIncidentRecord, UavIncidentModelError, UavThreatAssessment,
    UavThreatLevel, UavThreatThresholds,
};

pub fn validate_threat_thresholds(
    thresholds: &UavThreatThresholds,
) -> Result<(), UavIncidentModelError> {
    if thresholds.min_harmonic_count < 2
        || !thresholds.min_comb_snr_db.is_finite()
        || thresholds.min_comb_snr_db <= 0.0
        || !thresholds.min_track_persistence_s.is_finite()
        || thresholds.min_track_persistence_s < 0.0
        || !thresholds.alert_range_m.is_finite()
        || !thresholds.critical_range_m.is_finite()
        || thresholds.critical_range_m <= 0.0
        || thresholds.alert_range_m <= thresholds.critical_range_m
    {
        return Err(UavIncidentModelError::InvalidThreatThreshold);
    }
    Ok(())
}

pub fn evaluate_uav_incident_threat(
    record: &UavAcousticIncidentRecord,
    policy: AirspaceZonePolicy,
    thresholds: &UavThreatThresholds,
) -> Result<UavThreatAssessment, UavIncidentModelError> {
    validate_threat_thresholds(thresholds)?;
    if !record.fundamental_bpf_hz.is_finite()
        || record.fundamental_bpf_hz <= 0.0
        || !record.comb_snr_db.is_finite()
        || !record.doa_azimuth_deg.is_finite()
        || !(-180.0..=180.0).contains(&record.doa_azimuth_deg)
        || !record.estimated_range_m.is_finite()
        || record.estimated_range_m < 0.0
        || !record.track_persistence_s.is_finite()
        || record.track_persistence_s < 0.0
    {
        return Err(UavIncidentModelError::InvalidIncidentMetric);
    }
    if record.matched_harmonics < thresholds.min_harmonic_count
        || record.comb_snr_db < thresholds.min_comb_snr_db
    {
        return Ok(UavThreatAssessment {
            incident_id: record.incident_id,
            threat_level: UavThreatLevel::RoutineWatch,
            response_sla_seconds: 300,
            verdict_zh: String::from("谐波匹配阶数或梳状信噪比未达确认门限，维持常规监听"),
        });
    }
    let strict_zone = matches!(
        policy,
        AirspaceZonePolicy::CoreNoFlyZone | AirspaceZonePolicy::AirportApproachBuffer
    );
    let persistent = record.track_persistence_s >= thresholds.min_track_persistence_s;
    let (threat_level, response_sla_seconds, verdict_zh) = if persistent
        && record.estimated_range_m <= thresholds.critical_range_m
    {
        (
            UavThreatLevel::CriticalCountermeasure,
            15,
            String::from("多旋翼持续逼近核心警戒半径，立即启动反制联动处置"),
        )
    } else if persistent && (strict_zone || record.estimated_range_m <= thresholds.alert_range_m) {
        (
            UavThreatLevel::TrackedAlert,
            45,
            String::from("确认多旋翼稳定航迹并进入警戒区，通知值班组持续跟踪"),
        )
    } else {
        (
            UavThreatLevel::SuspiciousReview,
            120,
            String::from("检出疑似旋翼谐波特征，建议结合光电设备交叉复核"),
        )
    };
    Ok(UavThreatAssessment {
        incident_id: record.incident_id,
        threat_level,
        response_sla_seconds,
        verdict_zh,
    })
}
