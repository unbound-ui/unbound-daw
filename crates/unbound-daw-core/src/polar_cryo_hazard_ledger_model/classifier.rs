use super::types::{
    CryoEventCategory, CryoEventObservation, CryoHazardAssessment, CryoHazardThresholds,
    PolarHazardLedgerError, PolarHazardSeverity,
};

pub(crate) fn validate_observation_metrics(
    obs: &CryoEventObservation,
) -> Result<(), PolarHazardLedgerError> {
    if !obs.dominant_freq_hz.is_finite()
        || obs.dominant_freq_hz < 0.0
        || !obs.duration_s.is_finite()
        || obs.duration_s < 0.0
        || !obs.sta_lta_peak.is_finite()
        || obs.sta_lta_peak < 0.0
        || !obs.spectral_flatness.is_finite()
        || !(0.0..=1.0).contains(&obs.spectral_flatness)
        || !obs.radiated_energy_log10_j.is_finite()
        || !obs.permafrost_ae_rate_per_min.is_finite()
        || obs.permafrost_ae_rate_per_min < 0.0
        || !obs.active_layer_temp_c.is_finite()
        || !obs.snr_db.is_finite()
    {
        return Err(PolarHazardLedgerError::InvalidObservationMetric);
    }
    Ok(())
}

pub fn validate_cryo_thresholds(
    thresholds: &CryoHazardThresholds,
) -> Result<(), PolarHazardLedgerError> {
    if !thresholds.icequake_sta_lta_min.is_finite()
        || thresholds.icequake_sta_lta_min <= 1.0
        || !thresholds.calving_duration_min_s.is_finite()
        || thresholds.calving_duration_min_s <= 0.0
        || !thresholds.calving_energy_log10_min.is_finite()
        || !thresholds.tremor_flatness_max.is_finite()
        || !(0.0..=1.0).contains(&thresholds.tremor_flatness_max)
        || !thresholds.tremor_duration_min_s.is_finite()
        || thresholds.tremor_duration_min_s <= 0.0
        || !thresholds.permafrost_ae_rate_per_min.is_finite()
        || thresholds.permafrost_ae_rate_per_min <= 0.0
        || !thresholds.permafrost_thaw_temp_c.is_finite()
        || !(-20.0..=10.0).contains(&thresholds.permafrost_thaw_temp_c)
        || !thresholds.min_snr_db.is_finite()
        || thresholds.min_snr_db < 0.0
    {
        return Err(PolarHazardLedgerError::InvalidThreshold);
    }
    Ok(())
}

pub fn classify_and_assess_cryo_event(
    obs: &CryoEventObservation,
    thresholds: &CryoHazardThresholds,
) -> Result<CryoHazardAssessment, PolarHazardLedgerError> {
    validate_cryo_thresholds(thresholds)?;
    validate_observation_metrics(obs)?;
    if obs.snr_db < thresholds.min_snr_db {
        return Ok(CryoHazardAssessment {
            event_id: obs.event_id,
            category: CryoEventCategory::BackgroundIceNoise,
            severity: PolarHazardSeverity::RoutineObservation,
            response_window_min: 720,
            verdict_zh: String::from("信噪比低于确认门限，归类为极地风雪本底噪声"),
        });
    }
    let is_tremor = obs.duration_s >= thresholds.tremor_duration_min_s
        && obs.spectral_flatness <= thresholds.tremor_flatness_max
        && (1.5..=12.0).contains(&obs.dominant_freq_hz);
    let is_calving = obs.duration_s >= thresholds.calving_duration_min_s
        && obs.radiated_energy_log10_j >= thresholds.calving_energy_log10_min
        && obs.dominant_freq_hz <= 10.0;
    let is_thaw_slump = obs.dominant_freq_hz >= 80.0
        && obs.permafrost_ae_rate_per_min >= thresholds.permafrost_ae_rate_per_min
        && obs.active_layer_temp_c >= thresholds.permafrost_thaw_temp_c;
    let is_icequake = obs.sta_lta_peak >= thresholds.icequake_sta_lta_min
        && obs.duration_s < thresholds.calving_duration_min_s
        && (10.0..=80.0).contains(&obs.dominant_freq_hz);

    let (category, severity, response_window_min, verdict_zh) = if is_tremor
        && obs.radiated_energy_log10_j >= thresholds.calving_energy_log10_min
        && obs.sta_lta_peak >= thresholds.icequake_sta_lta_min
    {
        (
            CryoEventCategory::GlacialLakeOutburstPrecursor,
            PolarHazardSeverity::PolarEmergencyEvacuation,
            15,
            String::from("检出冰下水道持续震颤叠加高能破裂暴发，立即发布冰湖溃决紧急避险"),
        )
    } else if is_calving {
        (
            CryoEventCategory::GlacierFrontCalving,
            PolarHazardSeverity::CalvingOutburstWarning,
            30,
            String::from("确认冰川末端大规模崩解事件，通知近岸作业与航道警戒"),
        )
    } else if is_tremor {
        (
            CryoEventCategory::SubglacialConduitTremor,
            PolarHazardSeverity::CalvingOutburstWarning,
            60,
            String::from("检出冰下融水通道持续湍流震颤，加密监测冰坝水压演变"),
        )
    } else if is_thaw_slump {
        (
            CryoEventCategory::PermafrostThawSlumpAe,
            PolarHazardSeverity::ThawAccelerationWatch,
            180,
            String::from("冻土活动层升温伴随高频微裂声发射加剧，启动融沉滑移关注"),
        )
    } else if is_icequake {
        (
            CryoEventCategory::CrevasseIcequakeImpulse,
            PolarHazardSeverity::ThawAccelerationWatch,
            240,
            String::from("检出浅层冰裂脉冲事件，纳入冰裂缝扩展连续跟踪"),
        )
    } else {
        (
            CryoEventCategory::BackgroundIceNoise,
            PolarHazardSeverity::RoutineObservation,
            720,
            String::from("冰冻圈地震声学监测指标平稳，维持常规观测"),
        )
    };
    Ok(CryoHazardAssessment {
        event_id: obs.event_id,
        category,
        severity,
        response_window_min,
        verdict_zh,
    })
}
