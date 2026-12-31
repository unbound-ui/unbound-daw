use super::attenuation::{validate_grain_bulk_state, validate_probe_spec};
use super::types::{
    GrainBulkPhysicalState, MAX_SILO_PEST_PROBES, SILO_PEST_MODEL_EXTRA_KEY,
    SILO_PEST_MODEL_SCHEMA_VERSION, SiloGrainPestAcousticModel, SiloPestAcousticProbe,
    SiloPestModelError, fnv1a_64,
};
use std::collections::{BTreeMap, BTreeSet};

pub fn compute_model_checksum(
    model: &SiloGrainPestAcousticModel,
) -> Result<u64, SiloPestModelError> {
    let mut normalized = model.clone();
    normalized.checksum_fnv1a_64 = 0;
    let payload = serde_json::to_vec(&normalized)
        .map_err(|err| SiloPestModelError::CodecFailed(err.to_string()))?;
    Ok(fnv1a_64(&payload))
}

impl SiloGrainPestAcousticModel {
    pub fn new(
        silo_code: String,
        silo_name_zh: String,
        bulk_state: GrainBulkPhysicalState,
    ) -> Result<Self, SiloPestModelError> {
        if silo_code.trim().is_empty() {
            return Err(SiloPestModelError::EmptySiloCode);
        }
        validate_grain_bulk_state(&bulk_state)?;
        let mut model = Self {
            schema_version: SILO_PEST_MODEL_SCHEMA_VERSION,
            silo_code,
            silo_name_zh,
            bulk_state,
            probes: BTreeMap::new(),
            active_probe_ids: BTreeSet::new(),
            checksum_fnv1a_64: 0,
        };
        model.refresh_checksum()?;
        Ok(model)
    }

    pub fn upsert_probe(&mut self, probe: SiloPestAcousticProbe) -> Result<(), SiloPestModelError> {
        validate_probe_spec(&probe, &self.bulk_state)?;
        if !self.probes.contains_key(&probe.probe_id) && self.probes.len() >= MAX_SILO_PEST_PROBES {
            return Err(SiloPestModelError::ProbeCapacityExceeded);
        }
        let probe_id = probe.probe_id;
        let enabled = probe.enabled;
        self.probes.insert(probe_id, probe);
        if enabled {
            self.active_probe_ids.insert(probe_id);
        } else {
            self.active_probe_ids.remove(&probe_id);
        }
        self.refresh_checksum()?;
        Ok(())
    }

    pub fn refresh_checksum(&mut self) -> Result<u64, SiloPestModelError> {
        let checksum = compute_model_checksum(self)?;
        self.checksum_fnv1a_64 = checksum;
        Ok(checksum)
    }

    pub fn verify_checksum(&self) -> Result<(), SiloPestModelError> {
        let actual = compute_model_checksum(self)?;
        if self.checksum_fnv1a_64 != actual {
            return Err(SiloPestModelError::ChecksumMismatch {
                expected: self.checksum_fnv1a_64,
                actual,
            });
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SiloPestModelError> {
        if self.schema_version != SILO_PEST_MODEL_SCHEMA_VERSION {
            return Err(SiloPestModelError::CodecFailed(format!(
                "不支持的模型版本：{}",
                self.schema_version
            )));
        }
        if self.silo_code.trim().is_empty() {
            return Err(SiloPestModelError::EmptySiloCode);
        }
        validate_grain_bulk_state(&self.bulk_state)?;
        if self.probes.len() > MAX_SILO_PEST_PROBES {
            return Err(SiloPestModelError::ProbeCapacityExceeded);
        }
        for probe in self.probes.values() {
            validate_probe_spec(probe, &self.bulk_state)?;
        }
        Ok(())
    }

    pub fn to_json_string(&self) -> Result<String, SiloPestModelError> {
        self.validate()?;
        let mut verified = self.clone();
        verified.refresh_checksum()?;
        serde_json::to_string(&verified)
            .map_err(|err| SiloPestModelError::CodecFailed(err.to_string()))
    }

    pub fn from_json_str(raw: &str) -> Result<Self, SiloPestModelError> {
        let model: Self = serde_json::from_str(raw)
            .map_err(|err| SiloPestModelError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}

pub fn encode_extra_field(
    model: &SiloGrainPestAcousticModel,
) -> Result<(&'static str, String), SiloPestModelError> {
    let encoded = model.to_json_string()?;
    Ok((SILO_PEST_MODEL_EXTRA_KEY, encoded))
}

pub fn decode_extra_field(
    extra_fields: &BTreeMap<String, String>,
) -> Result<Option<SiloGrainPestAcousticModel>, SiloPestModelError> {
    let Some(raw) = extra_fields.get(SILO_PEST_MODEL_EXTRA_KEY) else {
        return Ok(None);
    };
    let model = SiloGrainPestAcousticModel::from_json_str(raw)?;
    Ok(Some(model))
}
