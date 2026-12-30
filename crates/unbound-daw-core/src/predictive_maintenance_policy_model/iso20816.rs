use super::types::{
    Iso20816ThresholdBand, Iso20816Zone, PdmPolicyError, SupportMountingKind, WorkOrderPriority,
};

pub fn default_iso20816_thresholds(support_kind: SupportMountingKind) -> Iso20816ThresholdBand {
    match support_kind {
        SupportMountingKind::RigidFoundation => Iso20816ThresholdBand {
            zone_a_max_mm_s: 2.3,
            zone_b_max_mm_s: 4.5,
            zone_c_max_mm_s: 7.1,
        },
        SupportMountingKind::FlexibleFoundation => Iso20816ThresholdBand {
            zone_a_max_mm_s: 3.5,
            zone_b_max_mm_s: 7.1,
            zone_c_max_mm_s: 11.0,
        },
    }
}

pub fn validate_threshold_band(band: &Iso20816ThresholdBand) -> Result<(), PdmPolicyError> {
    if !band.zone_a_max_mm_s.is_finite()
        || !band.zone_b_max_mm_s.is_finite()
        || !band.zone_c_max_mm_s.is_finite()
        || band.zone_a_max_mm_s <= 0.0
        || band.zone_b_max_mm_s <= band.zone_a_max_mm_s
        || band.zone_c_max_mm_s <= band.zone_b_max_mm_s
    {
        return Err(PdmPolicyError::InvalidThresholdBand);
    }
    Ok(())
}

pub fn classify_iso20816_zone(
    velocity_rms_mm_s: f64,
    band: &Iso20816ThresholdBand,
) -> Result<Iso20816Zone, PdmPolicyError> {
    validate_threshold_band(band)?;
    if !velocity_rms_mm_s.is_finite() || velocity_rms_mm_s < 0.0 {
        return Err(PdmPolicyError::NonFiniteMetric {
            asset_id: "global".to_string(),
            metric: "速度有效值".to_string(),
        });
    }
    if velocity_rms_mm_s <= band.zone_a_max_mm_s {
        Ok(Iso20816Zone::ZoneAGood)
    } else if velocity_rms_mm_s <= band.zone_b_max_mm_s {
        Ok(Iso20816Zone::ZoneBAcceptable)
    } else if velocity_rms_mm_s <= band.zone_c_max_mm_s {
        Ok(Iso20816Zone::ZoneCAlert)
    } else {
        Ok(Iso20816Zone::ZoneDDanger)
    }
}

pub fn classify_asset_priority(
    zone: Iso20816Zone,
    crest_factor: f64,
    spectral_kurtosis: f64,
    crest_factor_alert: f64,
    kurtosis_alert: f64,
) -> WorkOrderPriority {
    match zone {
        Iso20816Zone::ZoneDDanger => WorkOrderPriority::ImmediateShutdown,
        Iso20816Zone::ZoneCAlert => WorkOrderPriority::UrgentMaintenance,
        Iso20816Zone::ZoneBAcceptable => {
            if crest_factor >= crest_factor_alert || spectral_kurtosis >= kurtosis_alert {
                WorkOrderPriority::ScheduledInspection
            } else {
                WorkOrderPriority::RoutineObservation
            }
        }
        Iso20816Zone::ZoneAGood => WorkOrderPriority::RoutineObservation,
    }
}

pub fn recommendation_for_priority(priority: WorkOrderPriority) -> String {
    match priority {
        WorkOrderPriority::ImmediateShutdown => "超过危险红线，建议立即停机检查".to_string(),
        WorkOrderPriority::UrgentMaintenance => "进入预警区间，建议安排加急检修".to_string(),
        WorkOrderPriority::ScheduledInspection => "冲击指标抬升，建议纳入计划点检".to_string(),
        WorkOrderPriority::RoutineObservation => "运行状态稳定，保持常规监测".to_string(),
    }
}
