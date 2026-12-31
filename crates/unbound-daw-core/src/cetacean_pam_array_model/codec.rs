use super::types::{
    CetaceanPamArrayModel, CetaceanPamModelError, MAX_HYDROPHONES, MAX_SPECIES_PROFILES,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl CetaceanPamArrayModel {
    pub fn validate(&self) -> Result<(), CetaceanPamModelError> {
        if self.survey_site_zh.trim().is_empty() {
            return Err(CetaceanPamModelError::EmptySurveySite);
        }
        if !self.water_depth_meters.is_finite() || self.water_depth_meters <= 0.0 {
            return Err(CetaceanPamModelError::InvalidWaterDepth);
        }
        if !self.zone_geometry.exclusion_radius_meters.is_finite()
            || !self.zone_geometry.monitoring_radius_meters.is_finite()
            || self.zone_geometry.exclusion_radius_meters <= 0.0
            || self.zone_geometry.monitoring_radius_meters
                < self.zone_geometry.exclusion_radius_meters
        {
            return Err(CetaceanPamModelError::InvalidZoneRadii);
        }
        if self.hydrophones.len() > MAX_HYDROPHONES {
            return Err(CetaceanPamModelError::HydrophoneCapacityExceeded);
        }
        if self.species_profiles.len() > MAX_SPECIES_PROFILES {
            return Err(CetaceanPamModelError::SpeciesCapacityExceeded);
        }
        for node in self.hydrophones.values() {
            if !node.x_meters.is_finite()
                || !node.y_meters.is_finite()
                || !node.depth_meters.is_finite()
                || node.depth_meters < 0.0
                || node.sample_rate_hz == 0
            {
                return Err(CetaceanPamModelError::InvalidHydrophoneSpec);
            }
        }
        for species in self.species_profiles.values() {
            if !species.band_low_hz.is_finite()
                || !species.band_high_hz.is_finite()
                || species.band_low_hz <= 0.0
                || species.band_high_hz <= species.band_low_hz
            {
                return Err(CetaceanPamModelError::InvalidSpeciesBand);
            }
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, CetaceanPamModelError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| CetaceanPamModelError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), CetaceanPamModelError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(CetaceanPamModelError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, CetaceanPamModelError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| CetaceanPamModelError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, CetaceanPamModelError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| CetaceanPamModelError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
