use super::types::{
    ExposureComplianceOutcome, ExposureThresholdSpec, MAX_MITIGATION_EVENTS,
    MarineMitigationComplianceModel, MitigationAction, MitigationComplianceError,
    MitigationEventEntry,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn validate_threshold(threshold: &ExposureThresholdSpec) -> Result<(), MitigationComplianceError> {
    if !threshold.pts_sel_cum_db.is_finite()
        || !threshold.tts_sel_cum_db.is_finite()
        || !threshold.pts_spl_pk_db.is_finite()
        || !threshold.tts_spl_pk_db.is_finite()
        || threshold.pts_sel_cum_db <= 0.0
        || threshold.tts_sel_cum_db <= 0.0
        || threshold.pts_spl_pk_db <= 0.0
        || threshold.tts_spl_pk_db <= 0.0
        || threshold.tts_sel_cum_db > threshold.pts_sel_cum_db
        || threshold.tts_spl_pk_db > threshold.pts_spl_pk_db
    {
        return Err(MitigationComplianceError::InvalidThreshold);
    }
    Ok(())
}

fn validate_event_measurement(
    entry: &MitigationEventEntry,
) -> Result<(), MitigationComplianceError> {
    if !entry.estimated_range_meters.is_finite()
        || entry.estimated_range_meters < 0.0
        || !entry.exclusion_radius_meters.is_finite()
        || entry.exclusion_radius_meters <= 0.0
        || !entry.measured_sel_cum_db.is_finite()
        || !entry.measured_spl_pk_db.is_finite()
    {
        return Err(MitigationComplianceError::InvalidEventMeasurement);
    }
    Ok(())
}

pub fn evaluate_mitigation_event(
    entry: &MitigationEventEntry,
    threshold: &ExposureThresholdSpec,
) -> Result<ExposureComplianceOutcome, MitigationComplianceError> {
    validate_threshold(threshold)?;
    validate_event_measurement(entry)?;
    let inside_exclusion_zone = entry.estimated_range_meters <= entry.exclusion_radius_meters;
    let pts_exceeded = entry.measured_sel_cum_db >= threshold.pts_sel_cum_db
        || entry.measured_spl_pk_db >= threshold.pts_spl_pk_db;
    let tts_exceeded = entry.measured_sel_cum_db >= threshold.tts_sel_cum_db
        || entry.measured_spl_pk_db >= threshold.tts_spl_pk_db;
    let (recommended_action, conclusion_zh) = if inside_exclusion_zone || pts_exceeded {
        (
            MitigationAction::ImmediateShutdown,
            String::from("触发禁区入侵或永久听阈偏移限值，必须立即停工"),
        )
    } else if tts_exceeded {
        (
            MitigationAction::SoftStartRampUp,
            String::from("达到暂时听阈偏移预警限值，保持缓升监测并复核距离"),
        )
    } else {
        (
            MitigationAction::ContinueNormal,
            String::from("各项声暴露指标低于阈值且在禁区外，允许正常施工"),
        )
    };
    Ok(ExposureComplianceOutcome {
        event_id: entry.event_id,
        pts_exceeded,
        tts_exceeded,
        inside_exclusion_zone,
        recommended_action,
        conclusion_zh,
    })
}

impl MarineMitigationComplianceModel {
    pub fn validate(&self) -> Result<(), MitigationComplianceError> {
        if self.permit_code.trim().is_empty() {
            return Err(MitigationComplianceError::EmptyPermitCode);
        }
        validate_threshold(&self.threshold)?;
        if self.events.len() > MAX_MITIGATION_EVENTS {
            return Err(MitigationComplianceError::EventCapacityExceeded);
        }
        for entry in self.events.values() {
            validate_event_measurement(entry)?;
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, MitigationComplianceError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| MitigationComplianceError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), MitigationComplianceError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(MitigationComplianceError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, MitigationComplianceError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| MitigationComplianceError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, MitigationComplianceError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| MitigationComplianceError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
