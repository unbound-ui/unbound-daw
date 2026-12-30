use crate::surface_takeover_dsp::types::{
    DEFAULT_SAMPLE_RATE_HZ, FeedbackSuppressReason, MotorFeedbackConfig, MotorFeedbackFrame,
    sanitize_unit, unit_to_u14,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorFeedbackController {
    channel: u8,
    config: MotorFeedbackConfig,
    sample_rate_hz: f64,
    min_interval_samples: u64,
    touch_release_hold_samples: u64,
    echo_suppress_samples: u64,
    is_touched: bool,
    touch_release_until_sample: u64,
    echo_suppress_until_sample: u64,
    last_hw_value: f64,
    last_sent_value: f64,
    has_sent_initial: bool,
    last_emit_sample: u64,
    last_delta_sign: i8,
    reversal_count: u32,
    reversal_window_start: u64,
    loop_guard_until_sample: u64,
    feedback_sent_count: u64,
    feedback_suppressed_count: u64,
    last_suppress_reason: FeedbackSuppressReason,
}

impl MotorFeedbackController {
    pub fn new(
        channel: u8,
        config: MotorFeedbackConfig,
        sample_rate_hz: f64,
        initial_value: f64,
    ) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 1_000.0 {
            sample_rate_hz
        } else {
            DEFAULT_SAMPLE_RATE_HZ
        };
        let cfg = sanitize_feedback_config(config);
        let init = sanitize_unit(initial_value, 0.0);
        Self {
            channel,
            config: cfg,
            sample_rate_hz: sr,
            min_interval_samples: ms_to_samples(cfg.min_interval_ms, sr).max(1),
            touch_release_hold_samples: ms_to_samples(cfg.touch_release_hold_ms, sr),
            echo_suppress_samples: ms_to_samples(cfg.echo_suppress_window_ms, sr),
            is_touched: false,
            touch_release_until_sample: 0,
            echo_suppress_until_sample: 0,
            last_hw_value: init,
            last_sent_value: init,
            has_sent_initial: false,
            last_emit_sample: 0,
            last_delta_sign: 0,
            reversal_count: 0,
            reversal_window_start: 0,
            loop_guard_until_sample: 0,
            feedback_sent_count: 0,
            feedback_suppressed_count: 0,
            last_suppress_reason: FeedbackSuppressReason::None,
        }
    }

    pub fn reset(&mut self, initial_value: f64) {
        let init = sanitize_unit(initial_value, 0.0);
        self.is_touched = false;
        self.touch_release_until_sample = 0;
        self.echo_suppress_until_sample = 0;
        self.last_hw_value = init;
        self.last_sent_value = init;
        self.has_sent_initial = false;
        self.last_emit_sample = 0;
        self.last_delta_sign = 0;
        self.reversal_count = 0;
        self.reversal_window_start = 0;
        self.loop_guard_until_sample = 0;
        self.feedback_sent_count = 0;
        self.feedback_suppressed_count = 0;
        self.last_suppress_reason = FeedbackSuppressReason::None;
    }

    pub fn set_config(&mut self, config: MotorFeedbackConfig) {
        let cfg = sanitize_feedback_config(config);
        self.config = cfg;
        self.min_interval_samples = ms_to_samples(cfg.min_interval_ms, self.sample_rate_hz).max(1);
        self.touch_release_hold_samples =
            ms_to_samples(cfg.touch_release_hold_ms, self.sample_rate_hz);
        self.echo_suppress_samples =
            ms_to_samples(cfg.echo_suppress_window_ms, self.sample_rate_hz);
    }

    pub fn set_touched(&mut self, touched: bool, current_sample: u64) {
        if self.is_touched && !touched {
            self.touch_release_until_sample =
                current_sample.saturating_add(self.touch_release_hold_samples);
        }
        self.is_touched = touched;
        if touched {
            self.reversal_count = 0;
        }
    }

    pub fn notify_hardware_move(&mut self, hw_value: f64, current_sample: u64) {
        if !hw_value.is_finite() {
            return;
        }
        let clean = sanitize_unit(hw_value, self.last_hw_value);
        self.last_hw_value = clean;
        self.echo_suppress_until_sample = current_sample.saturating_add(self.echo_suppress_samples);
    }

    pub fn poll_sample(
        &mut self,
        host_target: f64,
        current_sample: u64,
    ) -> Option<MotorFeedbackFrame> {
        if !host_target.is_finite() {
            return None;
        }
        let target = sanitize_unit(host_target, self.last_sent_value);
        let diff = target - self.last_sent_value;
        let has_diff = diff.abs() > 1e-12;

        if self.is_touched || current_sample < self.touch_release_until_sample {
            if has_diff {
                self.last_suppress_reason = FeedbackSuppressReason::Touched;
                self.feedback_suppressed_count = self.feedback_suppressed_count.saturating_add(1);
            }
            return None;
        }

        if current_sample < self.loop_guard_until_sample {
            if has_diff {
                self.last_suppress_reason = FeedbackSuppressReason::LoopGuard;
                self.feedback_suppressed_count = self.feedback_suppressed_count.saturating_add(1);
            }
            return None;
        }

        if current_sample < self.echo_suppress_until_sample
            && (target - self.last_hw_value).abs() <= self.config.hysteresis_deadband
        {
            if has_diff {
                self.last_suppress_reason = FeedbackSuppressReason::LoopGuard;
                self.feedback_suppressed_count = self.feedback_suppressed_count.saturating_add(1);
            }
            return None;
        }

        let at_endpoint = (target <= 1e-12 && self.last_sent_value > 1e-12)
            || (target >= 1.0 - 1e-12 && self.last_sent_value < 1.0 - 1e-12);
        if self.has_sent_initial && diff.abs() <= self.config.hysteresis_deadband && !at_endpoint {
            if has_diff {
                self.last_suppress_reason = FeedbackSuppressReason::WithinDeadband;
                self.feedback_suppressed_count = self.feedback_suppressed_count.saturating_add(1);
            }
            return None;
        }

        if !self.has_sent_initial && !has_diff {
            return None;
        }

        if self.has_sent_initial
            && current_sample.saturating_sub(self.last_emit_sample) < self.min_interval_samples
        {
            self.last_suppress_reason = FeedbackSuppressReason::Throttled;
            self.feedback_suppressed_count = self.feedback_suppressed_count.saturating_add(1);
            return None;
        }

        let sign: i8 = if diff > 0.0 {
            1
        } else if diff < 0.0 {
            -1
        } else {
            0
        };

        let reversal_window = self.min_interval_samples.saturating_mul(6);
        if self.has_sent_initial
            && sign != 0
            && self.last_delta_sign != 0
            && sign != self.last_delta_sign
            && current_sample.saturating_sub(self.reversal_window_start) <= reversal_window
        {
            self.reversal_count = self.reversal_count.saturating_add(1);
            if self.reversal_count >= self.config.max_oscillation_reversals {
                self.loop_guard_until_sample =
                    current_sample.saturating_add(self.min_interval_samples.saturating_mul(4));
                self.reversal_count = 0;
                self.last_suppress_reason = FeedbackSuppressReason::LoopGuard;
                self.feedback_suppressed_count = self.feedback_suppressed_count.saturating_add(1);
                return None;
            }
        } else if current_sample.saturating_sub(self.reversal_window_start) > reversal_window {
            self.reversal_count = 0;
            self.reversal_window_start = current_sample;
        }

        self.has_sent_initial = true;
        self.last_sent_value = target;
        self.last_emit_sample = current_sample;
        if sign != 0 {
            self.last_delta_sign = sign;
        }
        self.feedback_sent_count = self.feedback_sent_count.saturating_add(1);
        self.last_suppress_reason = FeedbackSuppressReason::None;

        Some(MotorFeedbackFrame {
            channel: self.channel,
            target_normalized: target,
            target_14bit: unit_to_u14(target),
            emit_sample: current_sample,
        })
    }

    pub const fn is_touched(&self) -> bool {
        self.is_touched
    }

    pub const fn min_interval_samples(&self) -> u64 {
        self.min_interval_samples
    }

    pub const fn feedback_sent_count(&self) -> u64 {
        self.feedback_sent_count
    }

    pub const fn feedback_suppressed_count(&self) -> u64 {
        self.feedback_suppressed_count
    }

    pub const fn last_suppress_reason(&self) -> FeedbackSuppressReason {
        self.last_suppress_reason
    }

    pub const fn last_sent_value(&self) -> f64 {
        self.last_sent_value
    }
}

fn ms_to_samples(ms: f64, sample_rate_hz: f64) -> u64 {
    if !ms.is_finite() || ms <= 0.0 {
        return 0;
    }
    let samples = (ms * 0.001 * sample_rate_hz).round();
    if samples <= 0.0 {
        0
    } else if samples >= (u64::MAX as f64) {
        u64::MAX
    } else {
        samples as u64
    }
}

fn sanitize_feedback_config(config: MotorFeedbackConfig) -> MotorFeedbackConfig {
    let min_interval_ms = if config.min_interval_ms.is_finite() {
        config.min_interval_ms.clamp(0.5, 500.0)
    } else {
        8.0
    };
    let hysteresis_deadband = if config.hysteresis_deadband.is_finite() {
        config.hysteresis_deadband.clamp(0.0, 0.1)
    } else {
        2.5 / 16_383.0
    };
    let touch_release_hold_ms = if config.touch_release_hold_ms.is_finite() {
        config.touch_release_hold_ms.clamp(0.0, 500.0)
    } else {
        16.0
    };
    let echo_suppress_window_ms = if config.echo_suppress_window_ms.is_finite() {
        config.echo_suppress_window_ms.clamp(0.0, 500.0)
    } else {
        12.0
    };
    let max_oscillation_reversals = config.max_oscillation_reversals.clamp(2, 64);
    MotorFeedbackConfig {
        min_interval_ms,
        hysteresis_deadband,
        touch_release_hold_ms,
        echo_suppress_window_ms,
        max_oscillation_reversals,
    }
}
