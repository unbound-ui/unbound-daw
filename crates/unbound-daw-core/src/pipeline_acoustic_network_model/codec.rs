use super::dispersion::compute_dispersed_wave_speed;
use super::types::{
    ConveyedFluidKind, MAX_PIPE_SEGMENTS, MAX_PIPE_SENSORS, PIPE_NETWORK_SCHEMA_VERSION,
    PipeConstraintMode, PipeMaterialKind, PipeNetworkModelError, PipeSegmentSpec, PipeSensorNode,
    PipelineAcousticNetworkModel,
};
use std::collections::{BTreeMap, BTreeSet};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl PipelineAcousticNetworkModel {
    pub fn default_municipal_trunk_line() -> Self {
        let mut segments = BTreeMap::new();
        let mut sensors = BTreeMap::new();
        let mut active_sensor_ids = BTreeSet::new();
        segments.insert(
            1,
            PipeSegmentSpec {
                segment_id: 1,
                label_zh: String::from("一号球墨铸铁主干管段"),
                material: PipeMaterialKind::DuctileIron,
                fluid: ConveyedFluidKind::PotableWater,
                constraint: PipeConstraintMode::BuriedAnchored,
                length_m: 320.0,
                inner_diameter_m: 0.4,
                wall_thickness_m: 0.012,
                elastic_modulus_pa: 1.7e11,
                fluid_bulk_modulus_pa: 2.15e9,
                fluid_free_wave_speed_m_s: 1480.0,
                operating_pressure_mpa: 0.45,
                fluid_temp_c: 20.0,
                attenuation_db_per_100m: 3.2,
            },
        );
        sensors.insert(
            1,
            PipeSensorNode {
                sensor_id: 1,
                station_label_zh: String::from("上游阀门井监测站"),
                chainage_m: 0.0,
                sample_rate_hz: 16_000,
                clock_offset_us: 0.0,
                enabled: true,
            },
        );
        sensors.insert(
            2,
            PipeSensorNode {
                sensor_id: 2,
                station_label_zh: String::from("下游消火栓监测站"),
                chainage_m: 320.0,
                sample_rate_hz: 16_000,
                clock_offset_us: 0.0,
                enabled: true,
            },
        );
        active_sensor_ids.insert(1);
        active_sensor_ids.insert(2);
        Self {
            schema_version: PIPE_NETWORK_SCHEMA_VERSION,
            corridor_code: String::from("市政供水干管测漏示范段"),
            corridor_name_zh: String::from("城区主干供水管网声学监测走廊"),
            segments,
            sensors,
            active_sensor_ids,
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), PipeNetworkModelError> {
        if self.corridor_code.trim().is_empty() {
            return Err(PipeNetworkModelError::EmptyCorridorCode);
        }
        if self.segments.len() > MAX_PIPE_SEGMENTS {
            return Err(PipeNetworkModelError::SegmentCapacityExceeded);
        }
        if self.sensors.len() > MAX_PIPE_SENSORS {
            return Err(PipeNetworkModelError::SensorCapacityExceeded);
        }
        for seg in self.segments.values() {
            let _ = compute_dispersed_wave_speed(seg)?;
        }
        for sensor in self.sensors.values() {
            if !(2_000..=192_000).contains(&sensor.sample_rate_hz)
                || !sensor.chainage_m.is_finite()
                || !sensor.clock_offset_us.is_finite()
            {
                return Err(PipeNetworkModelError::InvalidSensorNode);
            }
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, PipeNetworkModelError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| PipeNetworkModelError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), PipeNetworkModelError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(PipeNetworkModelError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, PipeNetworkModelError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| PipeNetworkModelError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, PipeNetworkModelError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| PipeNetworkModelError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
