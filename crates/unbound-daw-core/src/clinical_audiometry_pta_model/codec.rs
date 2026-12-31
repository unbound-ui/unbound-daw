use super::types::{
    AudiometryPtaError, ClinicalAudiometryPtaModel, MAX_HEARING_LEVEL_DB_HL,
    MIN_HEARING_LEVEL_DB_HL, STANDARD_TEST_FREQS_HZ,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl ClinicalAudiometryPtaModel {
    pub fn validate(&self) -> Result<(), AudiometryPtaError> {
        if self.subject_case_code.trim().is_empty() {
            return Err(AudiometryPtaError::EmptySubjectCaseCode);
        }
        if self.calibration_cert_code.trim().is_empty() {
            return Err(AudiometryPtaError::EmptyCalibrationCertCode);
        }
        for ear in [&self.left_ear, &self.right_ear] {
            for pt in ear
                .air_thresholds
                .values()
                .chain(ear.bone_thresholds.values())
            {
                if !STANDARD_TEST_FREQS_HZ.contains(&pt.freq_hz) {
                    return Err(AudiometryPtaError::UnsupportedTestFrequency);
                }
                if !pt.threshold_db_hl.is_finite()
                    || !(MIN_HEARING_LEVEL_DB_HL..=MAX_HEARING_LEVEL_DB_HL)
                        .contains(&pt.threshold_db_hl)
                {
                    return Err(AudiometryPtaError::ThresholdOutOfRange);
                }
            }
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, AudiometryPtaError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| AudiometryPtaError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), AudiometryPtaError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(AudiometryPtaError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, AudiometryPtaError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| AudiometryPtaError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, AudiometryPtaError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| AudiometryPtaError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
