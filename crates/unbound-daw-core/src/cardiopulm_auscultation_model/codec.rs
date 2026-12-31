use std::collections::{BTreeMap, BTreeSet};

use super::cycle_solver::compute_cardiac_cycle_summary;
use super::types::{
    AuscultationAnatomicalSite, AuscultationCaptureMode, AuscultationSiteSpec,
    CARDIOPULM_SCHEMA_VERSION, CardiopulmAuscultationModel, CardiopulmModelError,
    MAX_AUSCULTATION_SITES, MAX_CARDIAC_CYCLES, StethoscopeFilterMode,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl CardiopulmAuscultationModel {
    pub fn default_standard_chest_exam() -> Self {
        let mut sites = BTreeMap::new();
        let mut active_site_ids = BTreeSet::new();
        sites.insert(
            1,
            AuscultationSiteSpec {
                site_id: 1,
                anatomical_site: AuscultationAnatomicalSite::MitralApexArea,
                label_zh: String::from("二尖瓣心尖听诊区"),
                filter_mode: StethoscopeFilterMode::BellCardiacLow,
                sample_rate_hz: 4_000,
                gain_calibration_db: 0.0,
            },
        );
        sites.insert(
            2,
            AuscultationSiteSpec {
                site_id: 2,
                anatomical_site: AuscultationAnatomicalSite::RightLowerLungLobe,
                label_zh: String::from("右下肺叶背侧听诊区"),
                filter_mode: StethoscopeFilterMode::DiaphragmPulmonaryMid,
                sample_rate_hz: 4_000,
                gain_calibration_db: 0.0,
            },
        );
        active_site_ids.insert(1);
        active_site_ids.insert(2);
        Self {
            schema_version: CARDIOPULM_SCHEMA_VERSION,
            session_code: String::from("临床心肺听诊标准采集会话"),
            capture_mode: AuscultationCaptureMode::SimultaneousCardiopulm,
            sites,
            active_site_ids,
            cardiac_cycles: Vec::new(),
            calibration_notes_zh: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), CardiopulmModelError> {
        if self.session_code.trim().is_empty() {
            return Err(CardiopulmModelError::EmptySessionCode);
        }
        if self.sites.len() > MAX_AUSCULTATION_SITES {
            return Err(CardiopulmModelError::SiteCapacityExceeded);
        }
        if self.cardiac_cycles.len() > MAX_CARDIAC_CYCLES {
            return Err(CardiopulmModelError::CycleCapacityExceeded);
        }
        for site in self.sites.values() {
            if !(2_000..=48_000).contains(&site.sample_rate_hz) {
                return Err(CardiopulmModelError::InvalidSampleRate);
            }
            if !site.gain_calibration_db.is_finite()
                || !(-30.0..=30.0).contains(&site.gain_calibration_db)
            {
                return Err(CardiopulmModelError::InvalidGainCalibration);
            }
        }
        if !self.cardiac_cycles.is_empty() {
            let _ = compute_cardiac_cycle_summary(&self.cardiac_cycles)?;
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, CardiopulmModelError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| CardiopulmModelError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), CardiopulmModelError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(CardiopulmModelError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, CardiopulmModelError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| CardiopulmModelError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, CardiopulmModelError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| CardiopulmModelError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
