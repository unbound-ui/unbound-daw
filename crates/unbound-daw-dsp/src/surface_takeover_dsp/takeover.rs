use crate::surface_takeover_dsp::types::{
    RelativeAccelCurve, RelativeEncoderConfig, TakeoverConfig, TakeoverMode, TakeoverStatus,
    sanitize_unit,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverEngine {
    config: TakeoverConfig,
    software_value: f64,
    last_hardware_value: Option<f64>,
    scale_hw_anchor: f64,
    scale_sw_anchor: f64,
    locked: bool,
    status: TakeoverStatus,
}

impl TakeoverEngine {
    pub fn new(config: TakeoverConfig, initial_software: f64) -> Self {
        let sw = sanitize_unit(initial_software, 0.0);
        Self {
            config: sanitize_takeover_config(config),
            software_value: sw,
            last_hardware_value: None,
            scale_hw_anchor: sw,
            scale_sw_anchor: sw,
            locked: true,
            status: TakeoverStatus::Locked,
        }
    }

    pub fn reset(&mut self, initial_software: f64) {
        let sw = sanitize_unit(initial_software, 0.0);
        self.software_value = sw;
        self.last_hardware_value = None;
        self.scale_hw_anchor = sw;
        self.scale_sw_anchor = sw;
        self.locked = true;
        self.status = TakeoverStatus::Locked;
    }

    pub fn set_config(&mut self, config: TakeoverConfig) {
        self.config = sanitize_takeover_config(config);
        self.refresh_lock_state();
    }

    pub fn set_mode(&mut self, mode: TakeoverMode) {
        self.config.mode = mode;
        self.refresh_lock_state();
    }

    pub fn set_software_target(&mut self, target: f64) {
        if !target.is_finite() {
            return;
        }
        let next_sw = sanitize_unit(target, self.software_value);
        self.software_value = next_sw;
        self.refresh_lock_state();
    }

    pub fn apply_hardware_absolute(&mut self, raw_normalized: f64) -> f64 {
        if !raw_normalized.is_finite() {
            return self.software_value;
        }
        let hw = sanitize_unit(raw_normalized, self.software_value);
        match self.config.mode {
            TakeoverMode::Jump => {
                self.software_value = hw;
                self.last_hardware_value = Some(hw);
                self.locked = true;
                self.status = TakeoverStatus::Locked;
            }
            TakeoverMode::PickUp => {
                self.apply_pickup(hw);
            }
            TakeoverMode::ValueScaling => {
                self.apply_value_scaling(hw);
            }
            TakeoverMode::RelativeTwosComp
            | TakeoverMode::RelativeBinaryOffset
            | TakeoverMode::RelativeSignMag => {
                self.software_value = hw;
                self.last_hardware_value = Some(hw);
                self.locked = true;
                self.status = TakeoverStatus::Locked;
            }
        }
        self.software_value
    }

    pub fn apply_relative_byte(&mut self, raw_byte: u8) -> f64 {
        let ticks = decode_relative_ticks(self.config.mode, raw_byte);
        let delta = apply_accel_curve(ticks, self.config.relative);
        let next = sanitize_unit(self.software_value + delta, self.software_value);
        self.software_value = next;
        self.last_hardware_value = Some(next);
        self.locked = true;
        self.status = TakeoverStatus::Locked;
        self.software_value
    }

    pub const fn software_value(&self) -> f64 {
        self.software_value
    }

    pub const fn last_hardware_value(&self) -> Option<f64> {
        self.last_hardware_value
    }

    pub const fn status(&self) -> TakeoverStatus {
        self.status
    }

    pub const fn is_locked(&self) -> bool {
        self.locked
    }

    pub const fn config(&self) -> TakeoverConfig {
        self.config
    }

    fn refresh_lock_state(&mut self) {
        match self.config.mode {
            TakeoverMode::Jump
            | TakeoverMode::RelativeTwosComp
            | TakeoverMode::RelativeBinaryOffset
            | TakeoverMode::RelativeSignMag => {
                self.locked = true;
                self.status = TakeoverStatus::Locked;
            }
            TakeoverMode::PickUp => {
                if let Some(hw) = self.last_hardware_value {
                    if (hw - self.software_value).abs() <= self.config.pickup_tolerance {
                        self.locked = true;
                        self.status = TakeoverStatus::Locked;
                    } else {
                        self.locked = false;
                        self.status = if hw < self.software_value {
                            TakeoverStatus::AwaitingMoveUp
                        } else {
                            TakeoverStatus::AwaitingMoveDown
                        };
                    }
                } else {
                    self.locked = false;
                    self.status = TakeoverStatus::AwaitingMoveUp;
                }
            }
            TakeoverMode::ValueScaling => {
                if let Some(hw) = self.last_hardware_value {
                    if (hw - self.software_value).abs() <= self.config.scaling_snap_tolerance {
                        self.locked = true;
                        self.status = TakeoverStatus::Locked;
                    } else {
                        self.locked = false;
                        self.scale_hw_anchor = hw;
                        self.scale_sw_anchor = self.software_value;
                        self.status = TakeoverStatus::Scaling;
                    }
                } else {
                    self.locked = false;
                    self.scale_hw_anchor = self.software_value;
                    self.scale_sw_anchor = self.software_value;
                    self.status = TakeoverStatus::Scaling;
                }
            }
        }
    }

    fn apply_pickup(&mut self, hw: f64) {
        let prev = self.last_hardware_value;
        self.last_hardware_value = Some(hw);

        if self.locked {
            self.software_value = hw;
            self.status = TakeoverStatus::Locked;
            return;
        }

        let sw = self.software_value;
        let within_tol = (hw - sw).abs() <= self.config.pickup_tolerance;
        let crossed = match prev {
            Some(p) => (p - sw) * (hw - sw) <= 0.0,
            None => false,
        };

        if within_tol || crossed {
            self.locked = true;
            self.software_value = hw;
            self.status = TakeoverStatus::Locked;
        } else {
            self.status = if hw < sw {
                TakeoverStatus::AwaitingMoveUp
            } else {
                TakeoverStatus::AwaitingMoveDown
            };
        }
    }

    fn apply_value_scaling(&mut self, hw: f64) {
        let had_prev = self.last_hardware_value.is_some();
        self.last_hardware_value = Some(hw);

        if !had_prev && !self.locked {
            if (hw - self.software_value).abs() <= self.config.scaling_snap_tolerance {
                self.locked = true;
                self.software_value = hw;
                self.status = TakeoverStatus::Locked;
            } else {
                self.scale_hw_anchor = hw;
                self.scale_sw_anchor = self.software_value;
                self.status = TakeoverStatus::Scaling;
            }
            return;
        }

        if self.locked {
            self.software_value = hw;
            self.status = TakeoverStatus::Locked;
            return;
        }

        let scaled = if hw <= self.scale_hw_anchor {
            if self.scale_hw_anchor <= 1e-9 {
                0.0
            } else {
                let ratio = (hw / self.scale_hw_anchor).clamp(0.0, 1.0);
                ratio * self.scale_sw_anchor
            }
        } else {
            let denom = 1.0 - self.scale_hw_anchor;
            if denom <= 1e-9 {
                1.0
            } else {
                let ratio = ((hw - self.scale_hw_anchor) / denom).clamp(0.0, 1.0);
                self.scale_sw_anchor + ratio * (1.0 - self.scale_sw_anchor)
            }
        };

        let clamped_scaled = sanitize_unit(scaled, self.software_value);
        self.software_value = clamped_scaled;

        let at_endpoint = hw <= self.config.scaling_snap_tolerance
            || hw >= 1.0 - self.config.scaling_snap_tolerance;
        let converged = (hw - clamped_scaled).abs() <= self.config.scaling_snap_tolerance;
        if at_endpoint || converged {
            self.locked = true;
            self.software_value = hw;
            self.status = TakeoverStatus::Locked;
        } else {
            self.status = TakeoverStatus::Scaling;
        }
    }
}

pub const fn decode_relative_ticks(mode: TakeoverMode, raw_byte: u8) -> i8 {
    let val = raw_byte & 0x7F;
    match mode {
        TakeoverMode::RelativeTwosComp => {
            if val == 0 || val == 64 {
                0
            } else if val < 64 {
                val as i8
            } else {
                (val as i16 - 128) as i8
            }
        }
        TakeoverMode::RelativeBinaryOffset => (val as i16 - 64) as i8,
        TakeoverMode::RelativeSignMag => {
            let mag = (val & 0x3F) as i8;
            if (val & 0x40) != 0 { -mag } else { mag }
        }
        TakeoverMode::Jump | TakeoverMode::PickUp | TakeoverMode::ValueScaling => 0,
    }
}

pub fn apply_accel_curve(ticks: i8, cfg: RelativeEncoderConfig) -> f64 {
    if ticks == 0 {
        return 0.0;
    }
    let step_size = if cfg.step_size.is_finite() {
        cfg.step_size.clamp(1e-5, 0.5)
    } else {
        1.0 / 128.0
    };
    let gain = if cfg.accel_gain.is_finite() {
        cfg.accel_gain.clamp(0.0, 4.0)
    } else {
        0.0
    };
    let max_delta = if cfg.max_step_delta.is_finite() {
        cfg.max_step_delta.clamp(step_size, 1.0)
    } else {
        0.25
    };

    let sign = if ticks > 0 { 1.0 } else { -1.0 };
    let mag = f64::from(ticks.unsigned_abs());
    let effective = match cfg.accel_curve {
        RelativeAccelCurve::Linear => mag * (1.0 + gain * (mag - 1.0).max(0.0) * 0.25),
        RelativeAccelCurve::Quadratic => mag + gain * (mag - 1.0).max(0.0).powi(2),
        RelativeAccelCurve::SoftKnee => {
            let excess = (mag - 1.0).max(0.0);
            mag + gain * excess * (1.0 + excess).sqrt()
        }
    };
    let delta = (effective * step_size).min(max_delta);
    sign * delta
}

fn sanitize_takeover_config(config: TakeoverConfig) -> TakeoverConfig {
    let pickup_tolerance = if config.pickup_tolerance.is_finite() {
        config.pickup_tolerance.clamp(0.0, 0.25)
    } else {
        4.0 / 16_383.0
    };
    let scaling_snap_tolerance = if config.scaling_snap_tolerance.is_finite() {
        config.scaling_snap_tolerance.clamp(0.0, 0.25)
    } else {
        4.0 / 16_383.0
    };
    TakeoverConfig {
        mode: config.mode,
        pickup_tolerance,
        scaling_snap_tolerance,
        relative: RelativeEncoderConfig {
            step_size: if config.relative.step_size.is_finite() {
                config.relative.step_size.clamp(1e-5, 0.5)
            } else {
                1.0 / 128.0
            },
            accel_curve: config.relative.accel_curve,
            accel_gain: if config.relative.accel_gain.is_finite() {
                config.relative.accel_gain.clamp(0.0, 4.0)
            } else {
                0.35
            },
            max_step_delta: if config.relative.max_step_delta.is_finite() {
                config.relative.max_step_delta.clamp(1e-5, 1.0)
            } else {
                0.25
            },
        },
    }
}
