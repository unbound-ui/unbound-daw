use std::collections::{BTreeMap, BTreeSet};

use super::modal_solver::{compute_hot_gas_sound_speed, solve_combustor_eigenmode};
use super::types::{
    AcousticModeFamily, COMBUSTOR_MODEL_SCHEMA_VERSION, CombustorArchitectureKind,
    CombustorGasGeometry, CombustorModelError, CombustorSensorChannel,
    CombustorThermoacousticModel, MAX_COMBUSTOR_MODES, MAX_COMBUSTOR_SENSORS,
    ThermoacousticBandKind, TrackedCombustorModeSpec,
};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl CombustorThermoacousticModel {
    pub fn default_heavy_duty_annular() -> Self {
        let mut modes = BTreeMap::new();
        let mut active_mode_ids = BTreeSet::new();
        let mut sensors = BTreeMap::new();
        modes.insert(
            1,
            TrackedCombustorModeSpec {
                mode_id: 1,
                label_zh: String::from("一阶纵向嗡鸣模态"),
                family: AcousticModeFamily::LongitudinalAxial,
                band: ThermoacousticBandKind::MidFreqHumming,
                axial_order: 1,
                azimuthal_order: 0,
                pressure_warn_kpa_rms: 4.5,
                pressure_trip_kpa_rms: 10.0,
                damping_ratio: 0.08,
            },
        );
        modes.insert(
            2,
            TrackedCombustorModeSpec {
                mode_id: 2,
                label_zh: String::from("一阶周向旋转模态"),
                family: AcousticModeFamily::AzimuthalSpinning,
                band: ThermoacousticBandKind::MidFreqHumming,
                axial_order: 0,
                azimuthal_order: 1,
                pressure_warn_kpa_rms: 3.5,
                pressure_trip_kpa_rms: 8.5,
                damping_ratio: 0.06,
            },
        );
        active_mode_ids.insert(1);
        active_mode_ids.insert(2);
        sensors.insert(
            1,
            CombustorSensorChannel {
                sensor_id: 1,
                location_label_zh: String::from("一号火焰筒动态压力测点"),
                azimuth_deg: 0.0,
                sample_rate_hz: 16_000,
                is_optical_heat_release: false,
                sensitivity_kpa_per_v: 12.5,
                enabled: true,
            },
        );
        sensors.insert(
            2,
            CombustorSensorChannel {
                sensor_id: 2,
                location_label_zh: String::from("一号火焰筒化学发光释热探头"),
                azimuth_deg: 0.0,
                sample_rate_hz: 16_000,
                is_optical_heat_release: true,
                sensitivity_kpa_per_v: 1.0,
                enabled: true,
            },
        );
        Self {
            schema_version: COMBUSTOR_MODEL_SCHEMA_VERSION,
            turbine_unit_code: String::from("重型燃机环形燃烧室示范机组"),
            unit_name_zh: String::from("一号联合循环重型燃机燃烧室"),
            geometry: CombustorGasGeometry {
                architecture: CombustorArchitectureKind::AnnularAeroEngine,
                axial_length_m: 1.45,
                mean_annulus_radius_m: 0.82,
                gas_temp_kelvin: 1_650.0,
                gamma_heat_ratio: 1.31,
                specific_gas_const_j_kg_k: 287.0,
                mean_chamber_pressure_mpa: 1.85,
            },
            modes,
            active_mode_ids,
            sensors,
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), CombustorModelError> {
        if self.turbine_unit_code.trim().is_empty() {
            return Err(CombustorModelError::EmptyTurbineUnitCode);
        }
        let _ = compute_hot_gas_sound_speed(&self.geometry)?;
        if self.modes.len() > MAX_COMBUSTOR_MODES {
            return Err(CombustorModelError::ModeCapacityExceeded);
        }
        if self.sensors.len() > MAX_COMBUSTOR_SENSORS {
            return Err(CombustorModelError::SensorCapacityExceeded);
        }
        for mode in self.modes.values() {
            let _ = solve_combustor_eigenmode(&self.geometry, mode)?;
        }
        for sensor in self.sensors.values() {
            if !(2_000..=96_000).contains(&sensor.sample_rate_hz)
                || !sensor.azimuth_deg.is_finite()
                || !(0.0..=360.0).contains(&sensor.azimuth_deg)
                || !sensor.sensitivity_kpa_per_v.is_finite()
                || sensor.sensitivity_kpa_per_v <= 0.0
            {
                return Err(CombustorModelError::InvalidSensorChannel);
            }
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, CombustorModelError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| CombustorModelError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), CombustorModelError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(CombustorModelError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, CombustorModelError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| CombustorModelError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, CombustorModelError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| CombustorModelError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
