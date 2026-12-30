use unbound_daw_core::timebase::PPQ;

use crate::smoother::{ParamSmoother, flush_denormal};

use super::config::{
    DEFAULT_PHASE_LOCK_GAIN, DEFAULT_TEMPO_SMOOTH_TAU_MS, TAP_MAX_INTERVAL_MS, TAP_MIN_INTERVAL_MS,
    TAP_TEMPO_WINDOW_SIZE, clamp_bpm_milli,
};

const PHASE_LOCK_EPSILON_BEATS: f64 = 1e-6;
const PHASE_LOCK_THRESHOLD_BEATS: f64 = 0.02;
const MAX_PHASE_CORRECTION_RATIO: f64 = 0.15;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapTempoPhaseSmoother {
    sample_rate_hz: f64,
    intervals_ms: [f64; TAP_TEMPO_WINDOW_SIZE],
    interval_count: usize,
    write_index: usize,
    last_tap_sample: Option<u64>,
    estimated_bpm_milli: u32,
    target_bpm_milli: u32,
    bpm_smoother: ParamSmoother,
    total_beats: f64,
    phase_error_beats: f64,
    phase_lock_gain: f64,
    tap_confidence: f32,
    phase_locked: bool,
}

impl TapTempoPhaseSmoother {
    pub fn new(
        initial_bpm_milli: u32,
        sample_rate_hz: u32,
        smooth_tau_ms: f64,
        phase_lock_gain: f64,
    ) -> Self {
        let safe_sr = f64::from(sample_rate_hz.max(8_000));
        let clamped_bpm = clamp_bpm_milli(initial_bpm_milli);
        let initial_bpm = f64::from(clamped_bpm) * 0.001;
        let tau = if smooth_tau_ms.is_finite() {
            smooth_tau_ms.clamp(1.0, 2_000.0)
        } else {
            DEFAULT_TEMPO_SMOOTH_TAU_MS
        };
        let lock_gain = if phase_lock_gain.is_finite() {
            phase_lock_gain.clamp(0.0, 1.0)
        } else {
            DEFAULT_PHASE_LOCK_GAIN
        };
        Self {
            sample_rate_hz: safe_sr,
            intervals_ms: [0.0; TAP_TEMPO_WINDOW_SIZE],
            interval_count: 0,
            write_index: 0,
            last_tap_sample: None,
            estimated_bpm_milli: clamped_bpm,
            target_bpm_milli: clamped_bpm,
            bpm_smoother: ParamSmoother::new(initial_bpm, tau, safe_sr),
            total_beats: 0.0,
            phase_error_beats: 0.0,
            phase_lock_gain: lock_gain,
            tap_confidence: 0.0,
            phase_locked: true,
        }
    }

    pub fn reset(&mut self, bpm_milli: u32) {
        let clamped = clamp_bpm_milli(bpm_milli);
        let bpm = f64::from(clamped) * 0.001;
        self.intervals_ms = [0.0; TAP_TEMPO_WINDOW_SIZE];
        self.interval_count = 0;
        self.write_index = 0;
        self.last_tap_sample = None;
        self.estimated_bpm_milli = clamped;
        self.target_bpm_milli = clamped;
        self.bpm_smoother.reset(bpm);
        self.total_beats = 0.0;
        self.phase_error_beats = 0.0;
        self.tap_confidence = 0.0;
        self.phase_locked = true;
    }

    pub fn reset_phase_only(&mut self) {
        self.total_beats = 0.0;
        self.phase_error_beats = 0.0;
        self.phase_locked = true;
    }

    pub fn set_target_bpm(&mut self, bpm_milli: u32, immediate: bool) {
        let clamped = clamp_bpm_milli(bpm_milli);
        let bpm = f64::from(clamped) * 0.001;
        self.target_bpm_milli = clamped;
        self.estimated_bpm_milli = clamped;
        if immediate {
            self.bpm_smoother.reset(bpm);
        } else {
            self.bpm_smoother.set_target(bpm);
        }
    }

    pub fn register_tap(&mut self, abs_sample: u64) -> bool {
        let Some(prev) = self.last_tap_sample else {
            self.last_tap_sample = Some(abs_sample);
            self.update_phase_error_from_tap();
            return false;
        };

        if abs_sample <= prev {
            return false;
        }

        let delta_samples = abs_sample.saturating_sub(prev);
        let interval_ms = (delta_samples as f64) * 1_000.0 / self.sample_rate_hz;

        if !interval_ms.is_finite() || interval_ms < TAP_MIN_INTERVAL_MS {
            return false;
        }

        if interval_ms > TAP_MAX_INTERVAL_MS {
            self.intervals_ms = [0.0; TAP_TEMPO_WINDOW_SIZE];
            self.interval_count = 0;
            self.write_index = 0;
            self.tap_confidence = 0.0;
            self.last_tap_sample = Some(abs_sample);
            self.update_phase_error_from_tap();
            return false;
        }

        self.last_tap_sample = Some(abs_sample);
        self.intervals_ms[self.write_index] = interval_ms;
        self.write_index = (self.write_index + 1) % TAP_TEMPO_WINDOW_SIZE;
        if self.interval_count < TAP_TEMPO_WINDOW_SIZE {
            self.interval_count += 1;
        }

        let estimated_ms = self.compute_robust_interval_ms();
        if estimated_ms.is_finite() && estimated_ms >= TAP_MIN_INTERVAL_MS {
            let raw_bpm_milli = (60_000_000.0 / estimated_ms).round();
            let bpm_milli = if raw_bpm_milli.is_finite() && raw_bpm_milli >= 0.0 {
                clamp_bpm_milli(raw_bpm_milli as u32)
            } else {
                self.target_bpm_milli
            };
            self.estimated_bpm_milli = bpm_milli;
            self.target_bpm_milli = bpm_milli;
            self.bpm_smoother.set_target(f64::from(bpm_milli) * 0.001);
        }

        self.update_confidence(estimated_ms);
        self.update_phase_error_from_tap();
        true
    }

    fn update_phase_error_from_tap(&mut self) {
        let frac = self.total_beats.rem_euclid(1.0);
        let err = if frac >= 0.5 { frac - 1.0 } else { frac };
        self.phase_error_beats = flush_denormal(err.clamp(-0.5, 0.5 - 1e-12));
        self.phase_locked = self.phase_error_beats.abs() <= PHASE_LOCK_THRESHOLD_BEATS;
    }

    fn compute_robust_interval_ms(&self) -> f64 {
        let count = self.interval_count.min(TAP_TEMPO_WINDOW_SIZE);
        if count == 0 {
            return 60_000.0 / self.current_bpm();
        }

        let mut sorted = [0.0_f64; TAP_TEMPO_WINDOW_SIZE];
        let mut idx = 0;
        while idx < count {
            sorted[idx] = self.intervals_ms[idx];
            idx += 1;
        }

        let mut i = 1;
        while i < count {
            let key = sorted[i];
            let mut j = i;
            while j > 0 && sorted[j - 1] > key {
                sorted[j] = sorted[j - 1];
                j -= 1;
            }
            sorted[j] = key;
            i += 1;
        }

        let median = if count % 2 == 1 {
            sorted[count / 2]
        } else {
            0.5 * (sorted[count / 2 - 1] + sorted[count / 2])
        };

        let mut weighted_sum = 0.0_f64;
        let mut weight_total = 0.0_f64;
        let mut k = 0;
        while k < count {
            let v = sorted[k];
            let rel_dev = ((v - median) / median.max(1.0)).abs();
            if rel_dev <= 0.35 {
                let w = 1.0 / (1.0 + rel_dev * 4.0);
                weighted_sum += v * w;
                weight_total += w;
            }
            k += 1;
        }

        if weight_total > 0.0 {
            weighted_sum / weight_total
        } else {
            median
        }
    }

    fn update_confidence(&mut self, center_ms: f64) {
        let count = self.interval_count.min(TAP_TEMPO_WINDOW_SIZE);
        if count == 0 || !center_ms.is_finite() || center_ms <= 0.0 {
            self.tap_confidence = 0.0;
            return;
        }
        let mut sum_rel_err = 0.0_f64;
        let mut i = 0;
        while i < count {
            sum_rel_err += ((self.intervals_ms[i] - center_ms) / center_ms).abs();
            i += 1;
        }
        let mean_rel_err = sum_rel_err / (count as f64);
        let fill_factor = (count as f64 / 4.0).clamp(0.25, 1.0);
        let stability = (1.0 - mean_rel_err * 3.0).clamp(0.0, 1.0);
        self.tap_confidence = (fill_factor * stability) as f32;
    }

    #[inline]
    pub fn advance_sample(&mut self) -> f64 {
        let current_bpm = self.bpm_smoother.next().clamp(20.0, 400.0);
        let base_beat_inc = current_bpm / (60.0 * self.sample_rate_hz);

        let correction = if self.phase_error_beats.abs() > PHASE_LOCK_EPSILON_BEATS {
            let desired = -self.phase_error_beats * self.phase_lock_gain * base_beat_inc;
            let max_step = MAX_PHASE_CORRECTION_RATIO * base_beat_inc;
            let clamped = desired.clamp(-max_step, max_step);
            let next_err = self.phase_error_beats + clamped;
            if (self.phase_error_beats > 0.0 && next_err <= 0.0)
                || (self.phase_error_beats < 0.0 && next_err >= 0.0)
            {
                let exact = -self.phase_error_beats;
                self.phase_error_beats = 0.0;
                exact.clamp(-max_step, max_step)
            } else {
                self.phase_error_beats = flush_denormal(next_err);
                clamped
            }
        } else {
            self.phase_error_beats = 0.0;
            0.0
        };

        self.total_beats += (base_beat_inc + correction).max(0.0);
        self.phase_locked = self.phase_error_beats.abs() <= PHASE_LOCK_THRESHOLD_BEATS;
        current_bpm
    }

    pub const fn current_bpm(&self) -> f64 {
        self.bpm_smoother.current()
    }

    pub fn current_bpm_milli(&self) -> u32 {
        let raw = (self.bpm_smoother.current() * 1_000.0).round();
        if raw.is_finite() && raw >= 0.0 {
            clamp_bpm_milli(raw as u32)
        } else {
            self.target_bpm_milli
        }
    }

    pub const fn target_bpm_milli(&self) -> u32 {
        self.target_bpm_milli
    }

    pub const fn estimated_bpm_milli(&self) -> u32 {
        self.estimated_bpm_milli
    }

    pub const fn total_beats(&self) -> f64 {
        self.total_beats
    }

    pub fn current_tick(&self) -> u64 {
        let ticks = (self.total_beats * (PPQ as f64)).floor();
        if ticks.is_finite() && ticks >= 0.0 {
            ticks as u64
        } else {
            0
        }
    }

    pub const fn phase_error_beats(&self) -> f64 {
        self.phase_error_beats
    }

    pub const fn tap_confidence(&self) -> f32 {
        self.tap_confidence
    }

    pub const fn is_phase_locked(&self) -> bool {
        self.phase_locked
    }

    pub const fn interval_count(&self) -> usize {
        self.interval_count
    }
}
