use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DopplerSpecError {
    InvalidTemperature,
    InvalidHumidity,
    InvalidPressure,
    InvalidSampleRate,
    InvalidDistance,
    InvalidClampRange,
    InvalidMachFraction,
    InvalidRateLimit,
    InvalidDelaySlew,
    InvalidSmoothingCoeff,
    InvalidTimeStep,
    NonFiniteCoordinate,
    NonFiniteVelocity,
    EmptyDelayBuffer,
    InvalidReadIndex,
}

impl fmt::Display for DopplerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidTemperature => "环境温度超出物理有效范围（-60.0 至 60.0 摄氏度）",
            Self::InvalidHumidity => "相对湿度超出有效范围（0.0 至 100.0 百分比）",
            Self::InvalidPressure => "大气压强超出有效范围（500.0 至 1100.0 百帕）",
            Self::InvalidSampleRate => "采样率超出有效范围（8000.0 至 384000.0 赫兹）",
            Self::InvalidDistance => "声源距离必须为有限正数且不超过最大距离上限",
            Self::InvalidClampRange => "多普勒频移钳位倍率区间无效",
            Self::InvalidMachFraction => "马赫数安全上限必须位于 (0.0, 0.99) 区间内",
            Self::InvalidRateLimit => "频移速率变化上限必须为有限正数",
            Self::InvalidDelaySlew => "延迟线单采样步进斜率必须位于 (0.0, 1.0) 区间内",
            Self::InvalidSmoothingCoeff => "平滑系数必须位于 (0.0, 1.0] 区间内",
            Self::InvalidTimeStep => "时间步长必须为有限正数",
            Self::NonFiniteCoordinate => "三维空间坐标包含非有限数值",
            Self::NonFiniteVelocity => "三维运动速度向量包含非有限数值",
            Self::EmptyDelayBuffer => "延迟线缓冲区不能为空",
            Self::InvalidReadIndex => "延迟线读取索引非有限或越界",
        };
        f.write_str(message)
    }
}

impl Error for DopplerSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeedOfSoundConfig {
    pub ambient_temp_celsius: f64,
    pub humidity_percent: f64,
    pub pressure_hpa: f64,
}

impl SpeedOfSoundConfig {
    pub fn standard() -> Self {
        Self {
            ambient_temp_celsius: 20.0,
            humidity_percent: 50.0,
            pressure_hpa: 1013.25,
        }
    }

    pub fn validate(&self) -> Result<(), DopplerSpecError> {
        if !self.ambient_temp_celsius.is_finite()
            || self.ambient_temp_celsius < -60.0
            || self.ambient_temp_celsius > 60.0
        {
            return Err(DopplerSpecError::InvalidTemperature);
        }
        if !self.humidity_percent.is_finite()
            || self.humidity_percent < 0.0
            || self.humidity_percent > 100.0
        {
            return Err(DopplerSpecError::InvalidHumidity);
        }
        if !self.pressure_hpa.is_finite() || self.pressure_hpa < 500.0 || self.pressure_hpa > 1100.0
        {
            return Err(DopplerSpecError::InvalidPressure);
        }
        Ok(())
    }

    pub fn compute_speed_of_sound_mps(&self) -> Result<f64, DopplerSpecError> {
        self.validate()?;
        let kelvin_ratio = 1.0 + self.ambient_temp_celsius / 273.15;
        let dry_speed = 331.3 * kelvin_ratio.sqrt();
        let thermal_scale = 1.0 + 0.01 * self.ambient_temp_celsius.clamp(-20.0, 40.0);
        let humidity_delta = 0.012 * self.humidity_percent * thermal_scale;
        let pressure_delta = (self.pressure_hpa - 1013.25) * 0.0005;
        Ok(dry_speed + humidity_delta + pressure_delta)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerClampPolicy {
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub max_mach_fraction: f64,
    pub max_rate_per_sec: f64,
    pub max_delay_slew_samples_per_sample: f64,
}

impl DopplerClampPolicy {
    pub fn standard() -> Self {
        Self {
            min_ratio: 0.5,
            max_ratio: 2.0,
            max_mach_fraction: 0.85,
            max_rate_per_sec: 4.0,
            max_delay_slew_samples_per_sample: 0.5,
        }
    }

    pub fn validate(&self) -> Result<(), DopplerSpecError> {
        if !self.min_ratio.is_finite()
            || !self.max_ratio.is_finite()
            || self.min_ratio <= 0.0
            || self.min_ratio > 1.0
            || self.max_ratio < 1.0
            || self.max_ratio > 4.0
            || self.min_ratio >= self.max_ratio
        {
            return Err(DopplerSpecError::InvalidClampRange);
        }
        if !self.max_mach_fraction.is_finite()
            || self.max_mach_fraction <= 0.0
            || self.max_mach_fraction >= 0.99
        {
            return Err(DopplerSpecError::InvalidMachFraction);
        }
        if !self.max_rate_per_sec.is_finite() || self.max_rate_per_sec <= 0.0 {
            return Err(DopplerSpecError::InvalidRateLimit);
        }
        if !self.max_delay_slew_samples_per_sample.is_finite()
            || self.max_delay_slew_samples_per_sample <= 0.0
            || self.max_delay_slew_samples_per_sample >= 1.0
        {
            return Err(DopplerSpecError::InvalidDelaySlew);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelaySmoothingMode {
    Linear,
    Hermite4Point,
    OnePoleAdaptive,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionVector3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl MotionVector3 {
    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn distance_to(&self, other: &Self) -> Result<f64, DopplerSpecError> {
        if !self.is_finite() || !other.is_finite() {
            return Err(DopplerSpecError::NonFiniteCoordinate);
        }
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        Ok((dx * dx + dy * dy + dz * dz).sqrt())
    }

    pub fn radial_velocity(
        source_pos: &Self,
        source_vel: &Self,
        listener_pos: &Self,
        listener_vel: &Self,
    ) -> Result<(f64, f64), DopplerSpecError> {
        if !source_pos.is_finite() || !listener_pos.is_finite() {
            return Err(DopplerSpecError::NonFiniteCoordinate);
        }
        if !source_vel.is_finite() || !listener_vel.is_finite() {
            return Err(DopplerSpecError::NonFiniteVelocity);
        }
        let rx = source_pos.x - listener_pos.x;
        let ry = source_pos.y - listener_pos.y;
        let rz = source_pos.z - listener_pos.z;
        let dist = (rx * rx + ry * ry + rz * rz).sqrt();
        if dist <= 1.0e-9 {
            return Ok((0.0, 0.0));
        }
        let nx = rx / dist;
        let ny = ry / dist;
        let nz = rz / dist;
        let v_source = source_vel.x * nx + source_vel.y * ny + source_vel.z * nz;
        let v_listener = listener_vel.x * nx + listener_vel.y * ny + listener_vel.z * nz;
        Ok((v_source, v_listener))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerSampleState {
    pub current_ratio: f64,
    pub current_delay_samples: f64,
    pub target_delay_samples: f64,
    pub was_clamped: bool,
}

impl DopplerSampleState {
    pub fn neutral() -> Self {
        Self {
            current_ratio: 1.0,
            current_delay_samples: 0.0,
            target_delay_samples: 0.0,
            was_clamped: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerDelayLineSpec {
    pub sample_rate_hz: f64,
    pub max_distance_meters: f64,
    pub sound_config: SpeedOfSoundConfig,
    pub clamp_policy: DopplerClampPolicy,
    pub smoothing_mode: DelaySmoothingMode,
    pub smoothing_coeff: f64,
}

impl DopplerDelayLineSpec {
    pub fn new(
        sample_rate_hz: f64,
        max_distance_meters: f64,
        sound_config: SpeedOfSoundConfig,
        clamp_policy: DopplerClampPolicy,
        smoothing_mode: DelaySmoothingMode,
        smoothing_coeff: f64,
    ) -> Result<Self, DopplerSpecError> {
        let spec = Self {
            sample_rate_hz,
            max_distance_meters,
            sound_config,
            clamp_policy,
            smoothing_mode,
            smoothing_coeff,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), DopplerSpecError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(DopplerSpecError::InvalidSampleRate);
        }
        if !self.max_distance_meters.is_finite()
            || self.max_distance_meters <= 0.0
            || self.max_distance_meters > 10_000.0
        {
            return Err(DopplerSpecError::InvalidDistance);
        }
        if !self.smoothing_coeff.is_finite()
            || self.smoothing_coeff <= 0.0
            || self.smoothing_coeff > 1.0
        {
            return Err(DopplerSpecError::InvalidSmoothingCoeff);
        }
        self.sound_config.validate()?;
        self.clamp_policy.validate()?;
        Ok(())
    }

    pub fn speed_of_sound_mps(&self) -> Result<f64, DopplerSpecError> {
        self.sound_config.compute_speed_of_sound_mps()
    }

    pub fn max_delay_samples(&self) -> Result<usize, DopplerSpecError> {
        self.validate()?;
        let min_speed = SpeedOfSoundConfig {
            ambient_temp_celsius: -60.0,
            humidity_percent: 0.0,
            pressure_hpa: 500.0,
        }
        .compute_speed_of_sound_mps()?;
        let max_seconds = self.max_distance_meters / min_speed;
        Ok((max_seconds * self.sample_rate_hz).ceil() as usize + 4)
    }

    pub fn compute_target_delay_samples(
        &self,
        distance_meters: f64,
    ) -> Result<f64, DopplerSpecError> {
        self.validate()?;
        if !distance_meters.is_finite() || distance_meters < 0.0 {
            return Err(DopplerSpecError::InvalidDistance);
        }
        let clamped_dist = distance_meters.min(self.max_distance_meters);
        let speed = self.speed_of_sound_mps()?;
        Ok((clamped_dist / speed) * self.sample_rate_hz)
    }

    pub fn compute_pitch_ratio(
        &self,
        source_pos: &MotionVector3,
        source_vel: &MotionVector3,
        listener_pos: &MotionVector3,
        listener_vel: &MotionVector3,
    ) -> Result<(f64, bool), DopplerSpecError> {
        self.validate()?;
        let speed = self.speed_of_sound_mps()?;
        let (v_source_raw, v_listener_raw) =
            MotionVector3::radial_velocity(source_pos, source_vel, listener_pos, listener_vel)?;
        let max_vel = speed * self.clamp_policy.max_mach_fraction;
        let v_source = v_source_raw.clamp(-max_vel, max_vel);
        let v_listener = v_listener_raw.clamp(-max_vel, max_vel);
        let mach_clamped = (v_source - v_source_raw).abs() > 1.0e-12
            || (v_listener - v_listener_raw).abs() > 1.0e-12;
        let numerator = speed + v_listener;
        let denominator = speed + v_source;
        let raw_ratio = numerator / denominator;
        let final_ratio = raw_ratio.clamp(self.clamp_policy.min_ratio, self.clamp_policy.max_ratio);
        let ratio_clamped = (final_ratio - raw_ratio).abs() > 1.0e-12;
        Ok((final_ratio, mach_clamped || ratio_clamped))
    }

    pub fn step_smoothed_state(
        &self,
        prev: &DopplerSampleState,
        source_pos: &MotionVector3,
        source_vel: &MotionVector3,
        listener_pos: &MotionVector3,
        listener_vel: &MotionVector3,
        dt_seconds: f64,
    ) -> Result<DopplerSampleState, DopplerSpecError> {
        self.validate()?;
        if !dt_seconds.is_finite() || dt_seconds <= 0.0 {
            return Err(DopplerSpecError::InvalidTimeStep);
        }
        let distance = source_pos.distance_to(listener_pos)?;
        let target_delay = self.compute_target_delay_samples(distance)?;
        let (target_ratio, ratio_clamped) =
            self.compute_pitch_ratio(source_pos, source_vel, listener_pos, listener_vel)?;

        let max_ratio_delta = self.clamp_policy.max_rate_per_sec * dt_seconds;
        let desired_ratio_delta = target_ratio - prev.current_ratio;
        let limited_ratio_delta = desired_ratio_delta.clamp(-max_ratio_delta, max_ratio_delta);
        let rate_clamped = (limited_ratio_delta - desired_ratio_delta).abs() > 1.0e-12;
        let next_ratio = (prev.current_ratio + limited_ratio_delta)
            .clamp(self.clamp_policy.min_ratio, self.clamp_policy.max_ratio);

        let sample_count = (dt_seconds * self.sample_rate_hz).max(1.0);
        let max_delay_delta = self.clamp_policy.max_delay_slew_samples_per_sample * sample_count;
        let blended_delay = match self.smoothing_mode {
            DelaySmoothingMode::Linear => {
                prev.current_delay_samples
                    + (target_delay - prev.current_delay_samples) * self.smoothing_coeff
            }
            DelaySmoothingMode::Hermite4Point => {
                let effective = (self.smoothing_coeff * 1.1).min(1.0);
                prev.current_delay_samples + (target_delay - prev.current_delay_samples) * effective
            }
            DelaySmoothingMode::OnePoleAdaptive => {
                let ratio_diff = (target_ratio - prev.current_ratio).abs();
                let adaptive = (self.smoothing_coeff / (1.0 + ratio_diff)).clamp(0.01, 1.0);
                prev.current_delay_samples + (target_delay - prev.current_delay_samples) * adaptive
            }
        };
        let desired_delay_delta = blended_delay - prev.current_delay_samples;
        let limited_delay_delta = desired_delay_delta.clamp(-max_delay_delta, max_delay_delta);
        let delay_clamped = (limited_delay_delta - desired_delay_delta).abs() > 1.0e-12;
        let next_delay = (prev.current_delay_samples + limited_delay_delta).max(0.0);

        Ok(DopplerSampleState {
            current_ratio: next_ratio,
            current_delay_samples: next_delay,
            target_delay_samples: target_delay,
            was_clamped: ratio_clamped || rate_clamped || delay_clamped,
        })
    }

    pub fn interpolate_sample(
        &self,
        buffer: &[f32],
        read_index: f64,
    ) -> Result<f32, DopplerSpecError> {
        if buffer.is_empty() {
            return Err(DopplerSpecError::EmptyDelayBuffer);
        }
        let len = buffer.len();
        if !read_index.is_finite() || read_index < 0.0 || read_index >= len as f64 {
            return Err(DopplerSpecError::InvalidReadIndex);
        }
        let idx = read_index.floor() as usize;
        let frac = (read_index - idx as f64) as f32;
        let next_idx = (idx + 1) % len;

        match self.smoothing_mode {
            DelaySmoothingMode::Linear | DelaySmoothingMode::OnePoleAdaptive => {
                let a = buffer[idx];
                let b = buffer[next_idx];
                Ok(a + (b - a) * frac)
            }
            DelaySmoothingMode::Hermite4Point => {
                let prev_idx = (idx + len - 1) % len;
                let next2_idx = (idx + 2) % len;
                let xm1 = buffer[prev_idx];
                let x0 = buffer[idx];
                let x1 = buffer[next_idx];
                let x2 = buffer[next2_idx];
                let c0 = x0;
                let c1 = 0.5 * (x1 - xm1);
                let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
                let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
                Ok(((c3 * frac + c2) * frac + c1) * frac + c0)
            }
        }
    }

    pub fn build_telemetry_map(
        &self,
        state: &DopplerSampleState,
    ) -> Result<BTreeMap<String, f64>, DopplerSpecError> {
        let speed = self.speed_of_sound_mps()?;
        let mut map = BTreeMap::new();
        map.insert("current_ratio".to_string(), state.current_ratio);
        map.insert(
            "current_delay_samples".to_string(),
            state.current_delay_samples,
        );
        map.insert(
            "target_delay_samples".to_string(),
            state.target_delay_samples,
        );
        map.insert("speed_of_sound_mps".to_string(), speed);
        map.insert("sample_rate_hz".to_string(), self.sample_rate_hz);
        Ok(map)
    }

    pub fn classify_active_flags(&self, state: &DopplerSampleState) -> BTreeSet<String> {
        let mut flags = BTreeSet::new();
        if state.was_clamped {
            flags.insert("clamped".to_string());
        }
        if (state.current_ratio - 1.0).abs() > 1.0e-4 {
            flags.insert("pitch_shifted".to_string());
        }
        if (state.target_delay_samples - state.current_delay_samples).abs() > 1.0 {
            flags.insert("delay_slewing".to_string());
        }
        if self.smoothing_mode == DelaySmoothingMode::Hermite4Point {
            flags.insert("hermite_4pt".to_string());
        }
        flags
    }
}

#[cfg(test)]
mod tests;
