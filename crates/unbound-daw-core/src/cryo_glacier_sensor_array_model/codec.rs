use super::types::{
    CRYO_ARRAY_SCHEMA_VERSION, CryoArrayModelError, CryoGlacierSensorArrayModel, CryoMediumZone,
    CryoSensorModality, CryoStationNode, CryoStratumSpec, MAX_CRYO_STATIONS, MAX_ICE_STRATA,
};
use super::velocity::compute_stratum_wave_velocity;
use std::collections::{BTreeMap, BTreeSet};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl CryoGlacierSensorArrayModel {
    pub fn default_polar_outlet_glacier() -> Self {
        let mut strata = BTreeMap::new();
        let mut stations = BTreeMap::new();
        let mut active_station_ids = BTreeSet::new();
        strata.insert(
            1,
            CryoStratumSpec {
                stratum_id: 1,
                label_zh: String::from("表层压实粒雪过渡带"),
                medium: CryoMediumZone::CompactedFirnLayer,
                thickness_m: 35.0,
                temperature_c: -12.0,
                firn_porosity_fraction: 0.35,
                liquid_water_fraction: 0.02,
                quality_factor_q: 80.0,
            },
        );
        strata.insert(
            2,
            CryoStratumSpec {
                stratum_id: 2,
                label_zh: String::from("主冰川冷多晶冰体"),
                medium: CryoMediumZone::ColdPolycrystallineIce,
                thickness_m: 260.0,
                temperature_c: -15.0,
                firn_porosity_fraction: 0.0,
                liquid_water_fraction: 0.0,
                quality_factor_q: 240.0,
            },
        );
        stations.insert(
            1,
            CryoStationNode {
                station_id: 1,
                station_name_zh: String::from("冰舌前缘冰面地震站"),
                modality: CryoSensorModality::IceSurfaceSeismometer,
                east_m: 0.0,
                north_m: 0.0,
                elevation_m: 120.0,
                sample_rate_hz: 1_000,
                borehole_depth_m: 0.0,
                enabled: true,
            },
        );
        stations.insert(
            2,
            CryoStationNode {
                station_id: 2,
                station_name_zh: String::from("冰下融水通道水听站"),
                modality: CryoSensorModality::SubglacialHydrophone,
                east_m: 420.0,
                north_m: 180.0,
                elevation_m: 18.0,
                sample_rate_hz: 2_000,
                borehole_depth_m: 95.0,
                enabled: true,
            },
        );
        active_station_ids.insert(1);
        active_station_ids.insert(2);
        Self {
            schema_version: CRYO_ARRAY_SCHEMA_VERSION,
            glacier_sector_code: String::from("极地入海冰川联合观测扇区"),
            glacier_name_zh: String::from("极地末端崩解与冰下水文示范冰川"),
            strata,
            stations,
            active_station_ids,
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), CryoArrayModelError> {
        if self.glacier_sector_code.trim().is_empty() {
            return Err(CryoArrayModelError::EmptySectorCode);
        }
        if self.strata.len() > MAX_ICE_STRATA {
            return Err(CryoArrayModelError::StratumCapacityExceeded);
        }
        if self.stations.len() > MAX_CRYO_STATIONS {
            return Err(CryoArrayModelError::StationCapacityExceeded);
        }
        for stratum in self.strata.values() {
            let _ = compute_stratum_wave_velocity(stratum)?;
        }
        for station in self.stations.values() {
            if !(100..=48_000).contains(&station.sample_rate_hz)
                || !station.east_m.is_finite()
                || !station.north_m.is_finite()
                || !station.elevation_m.is_finite()
                || !station.borehole_depth_m.is_finite()
                || station.borehole_depth_m < 0.0
            {
                return Err(CryoArrayModelError::InvalidStationNode);
            }
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, CryoArrayModelError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| CryoArrayModelError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), CryoArrayModelError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(CryoArrayModelError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, CryoArrayModelError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| CryoArrayModelError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, CryoArrayModelError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| CryoArrayModelError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
