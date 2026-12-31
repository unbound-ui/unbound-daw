use super::grading::{classify_who_2021_grade, evaluate_oae_point, evaluate_rem_deviation};
use super::types::{
    AudiologyLedgerError, AudiologyOaeRemLedgerModel, MAX_OAE_POINTS, MAX_REM_ENTRIES,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn export_audiology_ledger_csv(
    model: &AudiologyOaeRemLedgerModel,
) -> Result<String, AudiologyLedgerError> {
    let mut out = String::from("频点_赫兹,原耳增益_分贝,实测增益_分贝,目标偏差_分贝,验收结论\n");
    for point in model.rem_points.values() {
        let (reig_db, err_db, ok) = evaluate_rem_deviation(point)?;
        let verdict_zh = if ok { "达标" } else { "超差待调" };
        out.push_str(&format!(
            "{},{:.2},{:.2},{:.2},{}\n",
            point.freq_hz, point.reug_db, reig_db, err_db, verdict_zh
        ));
    }
    Ok(out)
}

impl AudiologyOaeRemLedgerModel {
    pub fn validate(&self) -> Result<(), AudiologyLedgerError> {
        if self.clinic_session_code.trim().is_empty() {
            return Err(AudiologyLedgerError::EmptySessionCode);
        }
        let _ = classify_who_2021_grade(self.better_ear_pta4_db_hl)?;
        let speech = &self.speech_record;
        if !speech.srt_db_hl.is_finite()
            || !speech.wrs_percent.is_finite()
            || !speech.presentation_level_db_hl.is_finite()
            || !(0.0..=100.0).contains(&speech.wrs_percent)
        {
            return Err(AudiologyLedgerError::InvalidClinicalMetric);
        }
        if self.oae_points.len() > MAX_OAE_POINTS {
            return Err(AudiologyLedgerError::OaeCapacityExceeded);
        }
        for point in self.oae_points.values() {
            let _ = evaluate_oae_point(point)?;
        }
        if self.rem_points.len() > MAX_REM_ENTRIES {
            return Err(AudiologyLedgerError::RemCapacityExceeded);
        }
        for point in self.rem_points.values() {
            let _ = evaluate_rem_deviation(point)?;
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, AudiologyLedgerError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| AudiologyLedgerError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), AudiologyLedgerError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(AudiologyLedgerError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, AudiologyLedgerError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| AudiologyLedgerError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, AudiologyLedgerError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| AudiologyLedgerError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
