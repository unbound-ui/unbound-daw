use super::{MotorizedFaderJogError, sanitize_f32, sanitize_f64, validate_sample_rate};

const MIN_DT_SECONDS: f32 = 1.0e-4;
const DEFAULT_DT_SECONDS: f32 = 0.01;
const MIN_TAU_SECONDS: f32 = 1.0e-6;
const SHUTTLE_DEADZONE: f32 = 1.0e-3;
const SHUTTLE_ACTIVE_EPS: f32 = 1.0e-4;
const DECAY_SNAP_EPS: f32 = 1.0e-5;
const JOG_SMOOTH_BLEND: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JogShuttleConfig {
    pub sample_rate_hz: f32,
    pub ticks_per_revolution: u16,
    pub base_scrub_seconds_per_tick: f32,
    pub max_shuttle_speed_ratio: f32,
    pub accel_gain: f32,
    pub decay_time_ms: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JogShuttleOutput {
    pub delta_frames: f64,
    pub instantaneous_speed_ratio: f32,
    pub shuttle_active: bool,
}

pub struct JogShuttleIntegratorDsp {
    config: JogShuttleConfig,
    velocity_ratio: f32,
    smoothed_ratio: f32,
}

impl JogShuttleIntegratorDsp {
    pub fn new(config: JogShuttleConfig) -> Result<Self, MotorizedFaderJogError> {
        let sr = validate_sample_rate(config.sample_rate_hz)?;
        if config.ticks_per_revolution == 0 {
            return Err(MotorizedFaderJogError::InvalidTicksPerRevolution);
        }
        let clean_cfg = JogShuttleConfig {
            sample_rate_hz: sr,
            ticks_per_revolution: config.ticks_per_revolution,
            base_scrub_seconds_per_tick: sanitize_f32(config.base_scrub_seconds_per_tick).max(0.0),
            max_shuttle_speed_ratio: sanitize_f32(config.max_shuttle_speed_ratio).max(0.0),
            accel_gain: sanitize_f32(config.accel_gain).max(0.0),
            decay_time_ms: sanitize_f32(config.decay_time_ms).max(0.0),
        };
        Ok(Self {
            config: clean_cfg,
            velocity_ratio: 0.0,
            smoothed_ratio: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.velocity_ratio = 0.0;
        self.smoothed_ratio = 0.0;
    }

    pub fn push_jog_delta(&mut self, signed_ticks: i16, dt_ms: f32) -> JogShuttleOutput {
        if signed_ticks == 0 {
            return JogShuttleOutput {
                delta_frames: 0.0,
                instantaneous_speed_ratio: self.smoothed_ratio,
                shuttle_active: self.smoothed_ratio.abs() > SHUTTLE_ACTIVE_EPS,
            };
        }
        let dt_s = if dt_ms.is_finite() && dt_ms > 0.0 {
            (dt_ms * 0.001).max(MIN_DT_SECONDS)
        } else {
            DEFAULT_DT_SECONDS
        };
        let ticks = signed_ticks as f32;
        let norm_rate = (ticks / dt_s).abs() / self.config.ticks_per_revolution as f32;
        let accel = 1.0 + norm_rate * self.config.accel_gain;
        let scrub_seconds = sanitize_f32(ticks * self.config.base_scrub_seconds_per_tick * accel);
        let max_ratio = self.config.max_shuttle_speed_ratio;
        let inst_ratio = sanitize_f32((scrub_seconds / dt_s).clamp(-max_ratio, max_ratio));
        self.velocity_ratio = inst_ratio;
        self.smoothed_ratio = sanitize_f32(
            self.smoothed_ratio + (inst_ratio - self.smoothed_ratio) * JOG_SMOOTH_BLEND,
        )
        .clamp(-max_ratio, max_ratio);
        let delta_frames = sanitize_f64(scrub_seconds as f64 * self.config.sample_rate_hz as f64);
        JogShuttleOutput {
            delta_frames,
            instantaneous_speed_ratio: self.smoothed_ratio,
            shuttle_active: self.smoothed_ratio.abs() > SHUTTLE_ACTIVE_EPS,
        }
    }

    pub fn set_shuttle_ring(&mut self, deflection_norm: f32) -> JogShuttleOutput {
        let clamped = sanitize_f32(deflection_norm).clamp(-1.0, 1.0);
        if clamped.abs() < SHUTTLE_DEADZONE {
            self.velocity_ratio = 0.0;
            self.smoothed_ratio = 0.0;
            return JogShuttleOutput {
                delta_frames: 0.0,
                instantaneous_speed_ratio: 0.0,
                shuttle_active: false,
            };
        }
        let ratio = sanitize_f32(clamped * self.config.max_shuttle_speed_ratio);
        self.velocity_ratio = ratio;
        self.smoothed_ratio = ratio;
        JogShuttleOutput {
            delta_frames: 0.0,
            instantaneous_speed_ratio: self.smoothed_ratio,
            shuttle_active: self.smoothed_ratio.abs() > SHUTTLE_ACTIVE_EPS,
        }
    }

    pub fn tick_decay(&mut self, block_frames: usize) -> JogShuttleOutput {
        if block_frames == 0 {
            return JogShuttleOutput {
                delta_frames: 0.0,
                instantaneous_speed_ratio: self.smoothed_ratio,
                shuttle_active: self.smoothed_ratio.abs() > SHUTTLE_ACTIVE_EPS,
            };
        }
        if self.config.decay_time_ms <= 0.0 {
            self.velocity_ratio = 0.0;
            self.smoothed_ratio = 0.0;
        } else {
            let tau_s = (self.config.decay_time_ms * 0.001).max(MIN_TAU_SECONDS);
            let dt_s = block_frames as f32 / self.config.sample_rate_hz;
            let decay = (-dt_s / tau_s).exp();
            self.velocity_ratio = sanitize_f32(self.velocity_ratio * decay);
            self.smoothed_ratio = sanitize_f32(self.smoothed_ratio * decay);
            if self.velocity_ratio.abs() < DECAY_SNAP_EPS {
                self.velocity_ratio = 0.0;
            }
            if self.smoothed_ratio.abs() < DECAY_SNAP_EPS {
                self.smoothed_ratio = 0.0;
            }
        }
        let delta_frames = sanitize_f64(self.smoothed_ratio as f64 * block_frames as f64);
        JogShuttleOutput {
            delta_frames,
            instantaneous_speed_ratio: self.smoothed_ratio,
            shuttle_active: self.smoothed_ratio.abs() > SHUTTLE_ACTIVE_EPS,
        }
    }
}
