use super::types::{
    AuscultationEvaluationOutcome, AuscultationFindingClass, AuscultationSiteObservation,
    ClinicalAcousticThresholds, ClinicalAlertSeverity, ClinicalAuscultationReportModel,
    ClinicalReportError, validate_observation, validate_thresholds,
};

pub fn evaluate_site_observation(
    obs: &AuscultationSiteObservation,
    thresholds: &ClinicalAcousticThresholds,
) -> Result<AuscultationEvaluationOutcome, ClinicalReportError> {
    validate_thresholds(thresholds)?;
    validate_observation(obs)?;
    if obs.signal_quality_index < thresholds.min_signal_quality_index {
        return Ok(AuscultationEvaluationOutcome {
            observation_id: obs.observation_id,
            finding_class: AuscultationFindingClass::NormalVesicularAndHeart,
            severity: ClinicalAlertSeverity::BorderlineObservation,
            summary_zh: String::from("听诊信号质量指数偏低，建议贴紧胸壁重新采集"),
        });
    }
    let has_sys_murmur = obs.systolic_murmur_ratio >= thresholds.murmur_energy_ratio_threshold;
    let has_dia_murmur = obs.diastolic_murmur_ratio >= thresholds.murmur_energy_ratio_threshold;
    let has_wheeze = obs.wheeze_duty_cycle_pct >= thresholds.wheeze_duty_cycle_threshold_pct
        && obs.wheeze_duration_ms >= thresholds.wheeze_min_duration_ms;
    let has_crackle = obs.crackle_count_per_breath >= thresholds.crackle_rate_per_breath_threshold;
    let flags = usize::from(has_sys_murmur)
        + usize::from(has_dia_murmur)
        + usize::from(has_wheeze)
        + usize::from(has_crackle);
    let (finding_class, severity, summary_zh) = match flags {
        0 => (
            AuscultationFindingClass::NormalVesicularAndHeart,
            ClinicalAlertSeverity::NormalReference,
            String::from("心音节律与呼吸音定量指标位于参考区间"),
        ),
        1 => {
            if has_sys_murmur {
                (
                    AuscultationFindingClass::SystolicMurmurSuspect,
                    ClinicalAlertSeverity::ClinicalReviewNeeded,
                    String::from("检出疑似收缩期心音杂音能量升高，建议结合超声复核"),
                )
            } else if has_dia_murmur {
                (
                    AuscultationFindingClass::DiastolicMurmurSuspect,
                    ClinicalAlertSeverity::PriorityEscalation,
                    String::from("检出疑似舒张期心音杂音特征，建议优先临床复核"),
                )
            } else if has_wheeze {
                (
                    AuscultationFindingClass::ContinuousWheezeSuspect,
                    ClinicalAlertSeverity::ClinicalReviewNeeded,
                    String::from("检出持续性窄带哮鸣音特征，提示气道狭窄可能"),
                )
            } else if obs.crackle_mean_freq_hz >= 500.0 {
                (
                    AuscultationFindingClass::FineCrackleSuspect,
                    ClinicalAlertSeverity::ClinicalReviewNeeded,
                    String::from("检出高频细湿啰音短时爆裂特征，建议肺部影像复核"),
                )
            } else {
                (
                    AuscultationFindingClass::CoarseCrackleSuspect,
                    ClinicalAlertSeverity::ClinicalReviewNeeded,
                    String::from("检出低频粗湿啰音特征，提示大气道分泌物积聚可能"),
                )
            }
        }
        _ => (
            AuscultationFindingClass::MixedAdventitiousSound,
            ClinicalAlertSeverity::PriorityEscalation,
            String::from("同时检出多项心肺异常声学特征，建议优先专科会诊"),
        ),
    };
    Ok(AuscultationEvaluationOutcome {
        observation_id: obs.observation_id,
        finding_class,
        severity,
        summary_zh,
    })
}

pub fn evaluate_clinical_report(
    model: &ClinicalAuscultationReportModel,
) -> Result<Vec<AuscultationEvaluationOutcome>, ClinicalReportError> {
    model.validate()?;
    let mut outcomes = Vec::with_capacity(model.observations.len());
    for obs in model.observations.values() {
        outcomes.push(evaluate_site_observation(obs, &model.thresholds)?);
    }
    Ok(outcomes)
}
