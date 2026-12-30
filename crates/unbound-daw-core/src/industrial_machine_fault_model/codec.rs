use super::types::{
    INDUSTRIAL_FAULT_SCHEMA_VERSION, IndustrialMachineFaultModel, MachineFaultModelError,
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

impl IndustrialMachineFaultModel {
    pub fn default_nuclear_pump_fleet() -> Self {
        Self {
            schema_version: INDUSTRIAL_FAULT_SCHEMA_VERSION,
            plant_name: "默认工业旋转机械监控群".to_string(),
            assets: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        }
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, MachineFaultModelError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| MachineFaultModelError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), MachineFaultModelError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(MachineFaultModelError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, MachineFaultModelError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| MachineFaultModelError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, MachineFaultModelError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| MachineFaultModelError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
