use std::collections::{BTreeMap, BTreeSet};

use super::petrophysics::{compute_mud_sound_speed_m_s, derive_petrophysics};
use super::types::{
    BOREHOLE_LWD_SCHEMA_VERSION, BoreholeLwdError, BoreholeLwdSonicModel, BoreholeToolGeometry,
    MAX_DEPTH_STATIONS, MAX_LWD_RECEIVERS, WellboreFluidKind,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl BoreholeLwdSonicModel {
    pub fn default_exploration_well() -> Self {
        let mut active_receiver_indices = BTreeSet::new();
        for idx in 0..8_u8 {
            active_receiver_indices.insert(idx);
        }
        Self {
            schema_version: BOREHOLE_LWD_SCHEMA_VERSION,
            well_code: String::from("探井一号随钻声波测井任务"),
            well_name_zh: String::from("深层页岩气水平井随钻声波测井井段"),
            geometry: BoreholeToolGeometry {
                borehole_diameter_mm: 215.9,
                collar_outer_diameter_mm: 171.4,
                tx_to_first_rx_m: 2.74,
                rx_spacing_m: 0.1524,
                receiver_count: 8,
                mud_fluid: WellboreFluidKind::WaterBasedMud,
                mud_density_g_cm3: 1.28,
                bottomhole_temp_c: 115.0,
                hydrostatic_pressure_mpa: 38.5,
            },
            stations: BTreeMap::new(),
            active_receiver_indices,
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), BoreholeLwdError> {
        if self.well_code.trim().is_empty() {
            return Err(BoreholeLwdError::EmptyWellCode);
        }
        if !(2..=MAX_LWD_RECEIVERS).contains(&usize::from(self.geometry.receiver_count)) {
            return Err(BoreholeLwdError::InvalidReceiverCount);
        }
        let _ = compute_mud_sound_speed_m_s(&self.geometry)?;
        if self.stations.len() > MAX_DEPTH_STATIONS {
            return Err(BoreholeLwdError::StationCapacityExceeded);
        }
        for station in self.stations.values() {
            let _ = derive_petrophysics(station, &self.geometry)?;
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, BoreholeLwdError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| BoreholeLwdError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), BoreholeLwdError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(BoreholeLwdError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, BoreholeLwdError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| BoreholeLwdError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, BoreholeLwdError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| BoreholeLwdError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
