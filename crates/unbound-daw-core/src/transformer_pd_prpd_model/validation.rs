use super::types::{
    MAX_PD_SENSORS, PD_PRPD_SCHEMA_VERSION, PRPD_HISTOGRAM_LEN, PdMeasurementSession, PdModelError,
    SensorPlacement,
};

const MIN_RATED_VOLTAGE_KV: f32 = 0.4;
const MAX_RATED_VOLTAGE_KV: f32 = 1200.0;
const MIN_AMBIENT_TEMP_C: f32 = -50.0;
const MAX_AMBIENT_TEMP_C: f32 = 120.0;
const MIN_HUMIDITY_PCT: f32 = 0.0;
const MAX_HUMIDITY_PCT: f32 = 100.0;
const MAX_BACKGROUND_NOISE_PC: f32 = 100_000.0;
const MIN_CALIBRATION_PC: f32 = 1.0;
const MAX_CALIBRATION_PC: f32 = 100_000.0;
const MIN_PROPAGATION_SPEED_M_S: f32 = 100.0;
const MAX_PROPAGATION_SPEED_M_S: f32 = 300_000_000.0;
const MIN_CAL_PC_PER_MV: f32 = 0.01;
const MAX_CAL_PC_PER_MV: f32 = 10_000.0;
const MIN_CABLE_DELAY_NS: f32 = -10_000.0;
const MAX_CABLE_DELAY_NS: f32 = 10_000.0;
const MIN_SENSOR_COORD_M: f32 = -1000.0;
const MAX_SENSOR_COORD_M: f32 = 1000.0;
const MAX_CHARGE_PC: f32 = 1_000_000.0;
const MAX_DISCHARGE_RATE_PPS: f32 = 1_000_000.0;

fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}

fn sanitize_sensor(sensor: &mut SensorPlacement) {
    for coord in &mut sensor.pos_m {
        *coord = clamp_finite(*coord, MIN_SENSOR_COORD_M, MAX_SENSOR_COORD_M, 0.0);
    }
    sensor.propagation_speed_m_s = clamp_finite(
        sensor.propagation_speed_m_s,
        MIN_PROPAGATION_SPEED_M_S,
        MAX_PROPAGATION_SPEED_M_S,
        1420.0,
    );
    sensor.calibration_pc_per_mv = clamp_finite(
        sensor.calibration_pc_per_mv,
        MIN_CAL_PC_PER_MV,
        MAX_CAL_PC_PER_MV,
        1.0,
    );
    sensor.cable_delay_ns = clamp_finite(
        sensor.cable_delay_ns,
        MIN_CABLE_DELAY_NS,
        MAX_CABLE_DELAY_NS,
        0.0,
    );
}

impl PdMeasurementSession {
    pub fn sanitize(&mut self) {
        self.schema_version = PD_PRPD_SCHEMA_VERSION;
        self.rated_voltage_kv = clamp_finite(
            self.rated_voltage_kv,
            MIN_RATED_VOLTAGE_KV,
            MAX_RATED_VOLTAGE_KV,
            220.0,
        );
        self.ambient_temp_c = clamp_finite(
            self.ambient_temp_c,
            MIN_AMBIENT_TEMP_C,
            MAX_AMBIENT_TEMP_C,
            25.0,
        );
        self.humidity_pct =
            clamp_finite(self.humidity_pct, MIN_HUMIDITY_PCT, MAX_HUMIDITY_PCT, 50.0);
        self.background_noise_pc =
            clamp_finite(self.background_noise_pc, 0.0, MAX_BACKGROUND_NOISE_PC, 10.0);
        self.calibration_reference_pc = clamp_finite(
            self.calibration_reference_pc,
            MIN_CALIBRATION_PC,
            MAX_CALIBRATION_PC,
            500.0,
        );
        self.peak_apparent_charge_pc =
            clamp_finite(self.peak_apparent_charge_pc, 0.0, MAX_CHARGE_PC, 0.0);
        self.average_discharge_rate_pps = clamp_finite(
            self.average_discharge_rate_pps,
            0.0,
            MAX_DISCHARGE_RATE_PPS,
            0.0,
        );

        if self.sensors.len() > MAX_PD_SENSORS {
            self.sensors.truncate(MAX_PD_SENSORS);
        }
        for sensor in &mut self.sensors {
            sanitize_sensor(sensor);
        }

        if self.phase_charge_histogram.len() != PRPD_HISTOGRAM_LEN {
            self.phase_charge_histogram.resize(PRPD_HISTOGRAM_LEN, 0);
        }
    }

    pub fn validate(&self) -> Result<(), PdModelError> {
        if self.schema_version != PD_PRPD_SCHEMA_VERSION {
            return Err(PdModelError::UnsupportedSchemaVersion(self.schema_version));
        }

        if self.sensors.is_empty() {
            return Err(PdModelError::EmptySensors);
        }
        if self.sensors.len() > MAX_PD_SENSORS {
            return Err(PdModelError::TooManySensors(self.sensors.len()));
        }

        if self.phase_charge_histogram.len() != PRPD_HISTOGRAM_LEN {
            return Err(PdModelError::InvalidHistogramLength(
                self.phase_charge_histogram.len(),
            ));
        }

        let session_scalars = [
            self.rated_voltage_kv,
            self.ambient_temp_c,
            self.humidity_pct,
            self.background_noise_pc,
            self.calibration_reference_pc,
            self.peak_apparent_charge_pc,
            self.average_discharge_rate_pps,
        ];
        if session_scalars.iter().any(|value| !value.is_finite()) {
            return Err(PdModelError::NonFiniteParameter);
        }

        if self.calibration_reference_pc <= 0.0 || self.rated_voltage_kv <= 0.0 {
            return Err(PdModelError::InvalidCalibrationValue);
        }

        for sensor in &self.sensors {
            if sensor.pos_m.iter().any(|coord| !coord.is_finite())
                || !sensor.propagation_speed_m_s.is_finite()
                || !sensor.calibration_pc_per_mv.is_finite()
                || !sensor.cable_delay_ns.is_finite()
            {
                return Err(PdModelError::NonFiniteParameter);
            }
            if sensor.propagation_speed_m_s <= 0.0 || sensor.calibration_pc_per_mv <= 0.0 {
                return Err(PdModelError::InvalidCalibrationValue);
            }
        }

        Ok(())
    }
}
