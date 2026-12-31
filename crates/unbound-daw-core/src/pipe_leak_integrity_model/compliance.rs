use super::types::{
    DispatchReviewStatus, IntegrityStandardProfile, LeakEventObservation, LeakIntegrityAssessment,
    LeakSeverityGrade, MAX_LEAK_DISPATCH_RECORDS, PIPE_INTEGRITY_SCHEMA_VERSION,
    PipeIntegrityError, PipeIntegrityThresholds, PipeLeakIntegrityModel,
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

pub fn grade_label_zh(severity: LeakSeverityGrade) -> &'static str {
    match severity {
        LeakSeverityGrade::NormalMonitor => "常规监测",
        LeakSeverityGrade::ScheduledInspect => "计划复核",
        LeakSeverityGrade::PriorityExcavation => "优先开挖",
        LeakSeverityGrade::EmergencyIsolation => "应急隔离",
    }
}

pub fn review_status_label_zh(status: DispatchReviewStatus) -> &'static str {
    match status {
        DispatchReviewStatus::PendingVerification => "待现场复核",
        DispatchReviewStatus::CrewDispatched => "已派员抢修",
        DispatchReviewStatus::ValveIsolated => "已关阀隔离",
        DispatchReviewStatus::ConfirmedFalseAlarm => "已确认误报",
    }
}

pub fn validate_integrity_thresholds(
    thresholds: &PipeIntegrityThresholds,
) -> Result<(), PipeIntegrityError> {
    if !thresholds.min_coherence_score.is_finite()
        || !(0.0..=1.0).contains(&thresholds.min_coherence_score)
        || !thresholds.min_psr_db.is_finite()
        || thresholds.min_psr_db <= 0.0
        || !thresholds.inspect_leak_rate_lpm.is_finite()
        || !thresholds.excavation_leak_rate_lpm.is_finite()
        || !thresholds.emergency_leak_rate_lpm.is_finite()
        || !thresholds.high_pressure_mpa_guard.is_finite()
        || thresholds.inspect_leak_rate_lpm <= 0.0
        || thresholds.excavation_leak_rate_lpm <= thresholds.inspect_leak_rate_lpm
        || thresholds.emergency_leak_rate_lpm <= thresholds.excavation_leak_rate_lpm
        || thresholds.high_pressure_mpa_guard <= 0.0
    {
        return Err(PipeIntegrityError::InvalidThresholdOrder);
    }
    Ok(())
}

pub fn evaluate_leak_integrity(
    obs: &LeakEventObservation,
    thresholds: &PipeIntegrityThresholds,
) -> Result<LeakIntegrityAssessment, PipeIntegrityError> {
    validate_integrity_thresholds(thresholds)?;
    if !obs.estimated_chainage_m.is_finite()
        || !obs.uncertainty_m.is_finite()
        || obs.uncertainty_m < 0.0
        || !obs.peak_coherence.is_finite()
        || !(0.0..=1.0).contains(&obs.peak_coherence)
        || !obs.peak_to_sidelobe_db.is_finite()
        || !obs.acoustic_rms_dbfs.is_finite()
        || !obs.operating_pressure_mpa.is_finite()
        || obs.operating_pressure_mpa < 0.0
        || !obs.estimated_leak_rate_lpm.is_finite()
        || obs.estimated_leak_rate_lpm < 0.0
    {
        return Err(PipeIntegrityError::InvalidObservationMetric);
    }
    let annual_loss_m3 = obs.estimated_leak_rate_lpm * 60.0 * 24.0 * 365.0 / 1000.0;
    if obs.peak_coherence < thresholds.min_coherence_score
        || obs.peak_to_sidelobe_db < thresholds.min_psr_db
    {
        return Ok(LeakIntegrityAssessment {
            event_id: obs.event_id,
            severity: LeakSeverityGrade::NormalMonitor,
            response_sla_hours: 168,
            annual_loss_m3,
            verdict_zh: String::from("互相关置信度未达确认门限，继续在线监测"),
        });
    }
    let high_pressure = obs.operating_pressure_mpa >= thresholds.high_pressure_mpa_guard;
    let (severity, response_sla_hours, verdict_zh) = if obs.estimated_leak_rate_lpm
        >= thresholds.emergency_leak_rate_lpm
        || (high_pressure && obs.estimated_leak_rate_lpm >= thresholds.excavation_leak_rate_lpm)
    {
        (
            LeakSeverityGrade::EmergencyIsolation,
            2,
            String::from("判定高压或大流量泄漏风险，立即启动应急关阀隔离"),
        )
    } else if obs.estimated_leak_rate_lpm >= thresholds.excavation_leak_rate_lpm {
        (
            LeakSeverityGrade::PriorityExcavation,
            24,
            String::from("确认中等以上持续漏损，安排优先开挖抢修"),
        )
    } else if obs.estimated_leak_rate_lpm >= thresholds.inspect_leak_rate_lpm {
        (
            LeakSeverityGrade::ScheduledInspect,
            72,
            String::from("检出疑似微漏特征，纳入计划现场听音复核"),
        )
    } else {
        (
            LeakSeverityGrade::NormalMonitor,
            168,
            String::from("当前漏损估算处于允许本底范围，保持常规巡检"),
        )
    };
    Ok(LeakIntegrityAssessment {
        event_id: obs.event_id,
        severity,
        response_sla_hours,
        annual_loss_m3,
        verdict_zh,
    })
}

pub fn evaluate_model_assessments(
    model: &PipeLeakIntegrityModel,
) -> Result<Vec<LeakIntegrityAssessment>, PipeIntegrityError> {
    model.validate()?;
    let mut assessments = Vec::with_capacity(model.events.len());
    for obs in model.events.values() {
        assessments.push(evaluate_leak_integrity(obs, &model.thresholds)?);
    }
    Ok(assessments)
}

pub fn rank_assessments_by_risk(
    model: &PipeLeakIntegrityModel,
) -> Result<Vec<LeakIntegrityAssessment>, PipeIntegrityError> {
    let mut assessments = evaluate_model_assessments(model)?;
    assessments.sort_by(|left, right| {
        right
            .severity
            .cmp(&left.severity)
            .then_with(|| left.response_sla_hours.cmp(&right.response_sla_hours))
            .then_with(|| right.annual_loss_m3.total_cmp(&left.annual_loss_m3))
            .then_with(|| left.event_id.cmp(&right.event_id))
    });
    Ok(assessments)
}

impl PipeIntegrityThresholds {
    pub fn default_for_profile(profile: IntegrityStandardProfile) -> Self {
        match profile {
            IntegrityStandardProfile::AstmE1002AcousticLeak => Self {
                min_coherence_score: 0.65,
                min_psr_db: 8.0,
                inspect_leak_rate_lpm: 2.0,
                excavation_leak_rate_lpm: 12.0,
                emergency_leak_rate_lpm: 45.0,
                high_pressure_mpa_guard: 1.6,
            },
            IntegrityStandardProfile::Iso18211BuriedPipeCorrelation => Self {
                min_coherence_score: 0.70,
                min_psr_db: 9.0,
                inspect_leak_rate_lpm: 1.5,
                excavation_leak_rate_lpm: 10.0,
                emergency_leak_rate_lpm: 40.0,
                high_pressure_mpa_guard: 1.2,
            },
            IntegrityStandardProfile::Iso24516WaterNetworkAsset => Self {
                min_coherence_score: 0.60,
                min_psr_db: 7.5,
                inspect_leak_rate_lpm: 3.0,
                excavation_leak_rate_lpm: 15.0,
                emergency_leak_rate_lpm: 60.0,
                high_pressure_mpa_guard: 0.8,
            },
            IntegrityStandardProfile::Api1130LongHaulLiquid => Self {
                min_coherence_score: 0.75,
                min_psr_db: 10.0,
                inspect_leak_rate_lpm: 1.0,
                excavation_leak_rate_lpm: 8.0,
                emergency_leak_rate_lpm: 25.0,
                high_pressure_mpa_guard: 2.5,
            },
        }
    }
}

impl PipeLeakIntegrityModel {
    pub fn default_municipal_patrol() -> Self {
        Self {
            schema_version: PIPE_INTEGRITY_SCHEMA_VERSION,
            patrol_batch_code: String::from("市政供水主干管巡检批次"),
            standard: IntegrityStandardProfile::Iso24516WaterNetworkAsset,
            thresholds: PipeIntegrityThresholds::default_for_profile(
                IntegrityStandardProfile::Iso24516WaterNetworkAsset,
            ),
            events: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), PipeIntegrityError> {
        if self.patrol_batch_code.trim().is_empty() {
            return Err(PipeIntegrityError::EmptyPatrolBatchCode);
        }
        validate_integrity_thresholds(&self.thresholds)?;
        if self.events.len() > MAX_LEAK_DISPATCH_RECORDS {
            return Err(PipeIntegrityError::EventCapacityExceeded);
        }
        for obs in self.events.values() {
            let _ = evaluate_leak_integrity(obs, &self.thresholds)?;
        }
        Ok(())
    }

    pub fn upsert_event(&mut self, obs: LeakEventObservation) -> Result<(), PipeIntegrityError> {
        if !self.events.contains_key(&obs.event_id)
            && self.events.len() >= MAX_LEAK_DISPATCH_RECORDS
        {
            return Err(PipeIntegrityError::EventCapacityExceeded);
        }
        let _ = evaluate_leak_integrity(&obs, &self.thresholds)?;
        self.events.insert(obs.event_id, obs);
        Ok(())
    }

    pub fn update_review_status(
        &mut self,
        event_id: u64,
        status: DispatchReviewStatus,
        note_zh: String,
    ) -> Result<bool, PipeIntegrityError> {
        let Some(obs) = self.events.get_mut(&event_id) else {
            return Ok(false);
        };
        obs.review_status = status;
        obs.dispatcher_note_zh = note_zh;
        Ok(true)
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, PipeIntegrityError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| PipeIntegrityError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), PipeIntegrityError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(PipeIntegrityError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, PipeIntegrityError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| PipeIntegrityError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, PipeIntegrityError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| PipeIntegrityError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
