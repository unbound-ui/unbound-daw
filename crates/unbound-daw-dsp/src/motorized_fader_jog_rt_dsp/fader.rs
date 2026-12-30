use super::{
    FADER_14BIT_MAX, MAX_FADER_CHANNELS, MotorizedFaderJogError, sanitize_f32, validate_sample_rate,
};

const DEFAULT_SMOOTHING_TIME_MS: f32 = 15.0;
const DEFAULT_DEADZONE_COUNTS: u16 = 16;
const DEFAULT_TOUCH_RELEASE_HOLD_MS: f32 = 25.0;
const CONVERGENCE_SNAP_EPS: f32 = 1.0e-5;
const MIN_TAU_SECONDS: f32 = 1.0e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderFeedbackDecision {
    HoldTouchLocked,
    SuppressWithinDeadzone,
    EmitMotorTarget { target_14bit: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorizedFaderChannelConfig {
    pub sample_rate_hz: f32,
    pub smoothing_time_ms: f32,
    pub deadzone_counts: u16,
    pub touch_release_hold_ms: f32,
}

impl MotorizedFaderChannelConfig {
    #[inline]
    pub const fn with_sample_rate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            smoothing_time_ms: DEFAULT_SMOOTHING_TIME_MS,
            deadzone_counts: DEFAULT_DEADZONE_COUNTS,
            touch_release_hold_ms: DEFAULT_TOUCH_RELEASE_HOLD_MS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorizedFaderChannelState {
    smoothed_norm: f32,
    last_sent_14bit: u16,
    touch_active: bool,
    hold_samples_remaining: u32,
}

impl MotorizedFaderChannelState {
    #[inline]
    const fn cleared() -> Self {
        Self {
            smoothed_norm: 0.0,
            last_sent_14bit: 0,
            touch_active: false,
            hold_samples_remaining: 0,
        }
    }
}

pub struct MotorizedFaderBankDsp {
    configs: [MotorizedFaderChannelConfig; MAX_FADER_CHANNELS],
    states: [MotorizedFaderChannelState; MAX_FADER_CHANNELS],
}

impl MotorizedFaderBankDsp {
    pub fn new(sample_rate_hz: f32) -> Result<Self, MotorizedFaderJogError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        let default_cfg = MotorizedFaderChannelConfig::with_sample_rate(sr);
        Ok(Self {
            configs: [default_cfg; MAX_FADER_CHANNELS],
            states: [MotorizedFaderChannelState::cleared(); MAX_FADER_CHANNELS],
        })
    }

    pub fn reset(&mut self) {
        self.states = [MotorizedFaderChannelState::cleared(); MAX_FADER_CHANNELS];
    }

    pub fn set_channel_config(
        &mut self,
        ch: usize,
        cfg: MotorizedFaderChannelConfig,
    ) -> Result<(), MotorizedFaderJogError> {
        if ch >= MAX_FADER_CHANNELS {
            return Err(MotorizedFaderJogError::InvalidChannelIndex(ch));
        }
        let sr = validate_sample_rate(cfg.sample_rate_hz)?;
        if !cfg.smoothing_time_ms.is_finite() || cfg.smoothing_time_ms < 0.0 {
            return Err(MotorizedFaderJogError::InvalidSmoothingTime);
        }
        let hold_ms = if cfg.touch_release_hold_ms.is_finite() && cfg.touch_release_hold_ms > 0.0 {
            cfg.touch_release_hold_ms
        } else {
            0.0
        };
        self.configs[ch] = MotorizedFaderChannelConfig {
            sample_rate_hz: sr,
            smoothing_time_ms: sanitize_f32(cfg.smoothing_time_ms),
            deadzone_counts: cfg.deadzone_counts.min(FADER_14BIT_MAX),
            touch_release_hold_ms: sanitize_f32(hold_ms),
        };
        Ok(())
    }

    pub fn set_touch(&mut self, ch: usize, touched: bool) -> Result<(), MotorizedFaderJogError> {
        if ch >= MAX_FADER_CHANNELS {
            return Err(MotorizedFaderJogError::InvalidChannelIndex(ch));
        }
        let cfg = self.configs[ch];
        let state = &mut self.states[ch];
        if touched {
            state.touch_active = true;
            state.hold_samples_remaining = 0;
        } else if state.touch_active {
            state.touch_active = false;
            let hold_samples = (cfg.touch_release_hold_ms * 0.001) * cfg.sample_rate_hz;
            state.hold_samples_remaining = if hold_samples.is_finite() && hold_samples > 0.0 {
                hold_samples.round().clamp(0.0, u32::MAX as f32) as u32
            } else {
                0
            };
        }
        Ok(())
    }

    pub fn process_feedback(
        &mut self,
        ch: usize,
        automation_norm: f32,
        hardware_reported_14bit: u16,
        block_frames: usize,
    ) -> Result<FaderFeedbackDecision, MotorizedFaderJogError> {
        if ch >= MAX_FADER_CHANNELS {
            return Err(MotorizedFaderJogError::InvalidChannelIndex(ch));
        }
        let cfg = self.configs[ch];
        let state = &mut self.states[ch];
        let hw = hardware_reported_14bit.min(FADER_14BIT_MAX);
        let hw_norm = hw as f32 / FADER_14BIT_MAX as f32;

        if state.touch_active {
            state.smoothed_norm = hw_norm;
            state.last_sent_14bit = hw;
            return Ok(FaderFeedbackDecision::HoldTouchLocked);
        }

        if state.hold_samples_remaining > 0 {
            let frames = block_frames.min(u32::MAX as usize) as u32;
            state.hold_samples_remaining = state.hold_samples_remaining.saturating_sub(frames);
            state.smoothed_norm = hw_norm;
            state.last_sent_14bit = hw;
            return Ok(FaderFeedbackDecision::HoldTouchLocked);
        }

        let target_norm = sanitize_f32(automation_norm).clamp(0.0, 1.0);
        let current = sanitize_f32(state.smoothed_norm).clamp(0.0, 1.0);

        let alpha = if cfg.smoothing_time_ms <= 0.0 {
            1.0
        } else if block_frames == 0 {
            0.0
        } else {
            let tau_s = (cfg.smoothing_time_ms * 0.001).max(MIN_TAU_SECONDS);
            let dt_s = block_frames as f32 / cfg.sample_rate_hz;
            (1.0 - (-dt_s / tau_s).exp()).clamp(0.0, 1.0)
        };

        let mut next = sanitize_f32(current + (target_norm - current) * alpha).clamp(0.0, 1.0);
        if (target_norm - next).abs() < CONVERGENCE_SNAP_EPS {
            next = target_norm;
        }
        state.smoothed_norm = next;

        let target_14bit = (next * FADER_14BIT_MAX as f32)
            .round()
            .clamp(0.0, FADER_14BIT_MAX as f32) as u16;
        let diff_hw = target_14bit.abs_diff(hw);
        let diff_last = target_14bit.abs_diff(state.last_sent_14bit);

        if diff_hw <= cfg.deadzone_counts && diff_last <= cfg.deadzone_counts {
            Ok(FaderFeedbackDecision::SuppressWithinDeadzone)
        } else {
            state.last_sent_14bit = target_14bit;
            Ok(FaderFeedbackDecision::EmitMotorTarget { target_14bit })
        }
    }

    pub fn current_smoothed_norm(&self, ch: usize) -> Result<f32, MotorizedFaderJogError> {
        if ch >= MAX_FADER_CHANNELS {
            return Err(MotorizedFaderJogError::InvalidChannelIndex(ch));
        }
        Ok(self.states[ch].smoothed_norm)
    }
}
