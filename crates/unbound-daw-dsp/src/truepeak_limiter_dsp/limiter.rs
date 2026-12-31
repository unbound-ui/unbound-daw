use crate::numeric_stability::denormal_guard::sanitize_slice_f64_fast;
use crate::smoother::flush_denormal;

use super::audition::LoudnessNormAudition;
use super::oversampler::PolyphaseTruePeakDetector4x;
use super::params::{
    CEILING_SAFETY_FACTOR, LimiterTelemetry, MAX_ATTACK_SMOOTH_SAMPLES, MAX_LOOKAHEAD_SAMPLES,
    MIN_INTERNAL_LOOKAHEAD_SAMPLES, POLYPHASE_TAPS_PER_PHASE, SILENCE_DBTP, SILENCE_LINEAR_FLOOR,
    TruePeakLimiterParams, db_to_linear, linear_to_dbtp, sanitize_sample_rate,
};

const LOOKAHEAD_MASK: usize = MAX_LOOKAHEAD_SAMPLES - 1;
const GAIN_RING_MASK: usize = MAX_ATTACK_SMOOTH_SAMPLES - 1;
const SMOOTH_RESYNC_INTERVAL: u32 = 4096;

const _: () = {
    assert!(MAX_LOOKAHEAD_SAMPLES.is_power_of_two());
    assert!(MAX_ATTACK_SMOOTH_SAMPLES.is_power_of_two());
};

#[derive(Debug, Clone)]
struct SlidingMaxDeque {
    indices: Box<[u64; MAX_LOOKAHEAD_SAMPLES]>,
    values: Box<[f64; MAX_LOOKAHEAD_SAMPLES]>,
    head: usize,
    tail: usize,
    len: usize,
}

impl SlidingMaxDeque {
    fn new() -> Self {
        Self {
            indices: Box::new([0; MAX_LOOKAHEAD_SAMPLES]),
            values: Box::new([0.0; MAX_LOOKAHEAD_SAMPLES]),
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    fn reset(&mut self) {
        self.indices.fill(0);
        self.values.fill(0.0);
        self.head = 0;
        self.tail = 0;
        self.len = 0;
    }

    #[inline]
    fn push_and_max(&mut self, sample_index: u64, value: f64, window_len: usize) -> f64 {
        let win = window_len.clamp(1, MAX_LOOKAHEAD_SAMPLES) as u64;
        let min_valid_index = sample_index.saturating_sub(win.saturating_sub(1));

        while self.len > 0 && self.indices[self.head] < min_valid_index {
            self.head = (self.head + 1) & LOOKAHEAD_MASK;
            self.len -= 1;
        }

        while self.len > 0 {
            let back = self.tail.wrapping_sub(1) & LOOKAHEAD_MASK;
            if self.values[back] <= value {
                self.tail = back;
                self.len -= 1;
            } else {
                break;
            }
        }

        if self.len < MAX_LOOKAHEAD_SAMPLES {
            self.indices[self.tail] = sample_index;
            self.values[self.tail] = value;
            self.tail = (self.tail + 1) & LOOKAHEAD_MASK;
            self.len += 1;
        }

        if self.len > 0 {
            self.values[self.head]
        } else {
            value
        }
    }
}

#[derive(Debug, Clone)]
struct ChannelEnvelope {
    sliding_max: SlidingMaxDeque,
    fast_env: f64,
    slow_env: f64,
    hold_remaining: usize,
    gain_ring: [f64; MAX_ATTACK_SMOOTH_SAMPLES],
    gain_write: usize,
    gain_sum: f64,
    active_smooth_len: usize,
    resync_counter: u32,
}

impl ChannelEnvelope {
    fn new() -> Self {
        Self {
            sliding_max: SlidingMaxDeque::new(),
            fast_env: 0.0,
            slow_env: 0.0,
            hold_remaining: 0,
            gain_ring: [1.0; MAX_ATTACK_SMOOTH_SAMPLES],
            gain_write: 0,
            gain_sum: 0.0,
            active_smooth_len: 0,
            resync_counter: 0,
        }
    }

    fn reset(&mut self) {
        self.sliding_max.reset();
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.hold_remaining = 0;
        self.gain_ring.fill(1.0);
        self.gain_write = 0;
        self.gain_sum = 0.0;
        self.active_smooth_len = 0;
        self.resync_counter = 0;
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        sample_index: u64,
        tp_in: f64,
        window_len: usize,
        hold_samples: usize,
        release_fast_coeff: f64,
        release_slow_coeff: f64,
        slow_attack_coeff: f64,
        ceiling_linear: f64,
        attack_smooth_len: usize,
    ) -> f64 {
        let peak_in = self
            .sliding_max
            .push_and_max(sample_index, tp_in, window_len);

        if peak_in >= self.fast_env {
            self.fast_env = peak_in;
            self.hold_remaining = hold_samples;
        } else if self.hold_remaining > 0 {
            self.hold_remaining -= 1;
        } else {
            self.fast_env =
                flush_denormal(peak_in + (self.fast_env - peak_in) * release_fast_coeff);
        }

        if peak_in >= self.slow_env {
            self.slow_env =
                flush_denormal(self.slow_env + (peak_in - self.slow_env) * slow_attack_coeff);
        } else if self.hold_remaining == 0 {
            self.slow_env =
                flush_denormal(peak_in + (self.slow_env - peak_in) * release_slow_coeff);
        }

        let tp_env = self.fast_env.max(self.slow_env).max(peak_in);
        let g_target = if tp_env > ceiling_linear {
            (ceiling_linear / tp_env.max(SILENCE_LINEAR_FLOOR)).min(1.0)
        } else {
            1.0
        };

        let smooth_len = attack_smooth_len.clamp(1, MAX_ATTACK_SMOOTH_SAMPLES);
        let write_idx = self.gain_write;
        let evicted_idx = write_idx.wrapping_sub(smooth_len) & GAIN_RING_MASK;
        let evicted_val = self.gain_ring[evicted_idx];
        self.gain_ring[write_idx] = g_target;

        let smoothed_gain = if smooth_len <= 1 {
            self.active_smooth_len = 1;
            self.gain_sum = g_target;
            self.resync_counter = 0;
            g_target
        } else {
            if smooth_len != self.active_smooth_len || self.resync_counter >= SMOOTH_RESYNC_INTERVAL
            {
                let mut sum = 0.0_f64;
                for offset in 0..smooth_len {
                    sum += self.gain_ring[write_idx.wrapping_sub(offset) & GAIN_RING_MASK];
                }
                self.gain_sum = sum;
                self.active_smooth_len = smooth_len;
                self.resync_counter = 0;
            } else {
                self.gain_sum += g_target - evicted_val;
                self.resync_counter += 1;
            }
            self.gain_sum / (smooth_len as f64)
        };

        self.gain_write = (write_idx + 1) & GAIN_RING_MASK;

        smoothed_gain.clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone)]
pub struct TruePeakLimiterDsp {
    sample_rate_hz: f64,
    params: TruePeakLimiterParams,
    drive_linear: f64,
    ceiling_linear: f64,
    total_delay_samples: usize,
    window_len_samples: usize,
    attack_smooth_len: usize,
    hold_samples: usize,
    release_fast_coeff: f64,
    release_slow_coeff: f64,
    slow_attack_coeff: f64,
    delay_l: Box<[f64; MAX_LOOKAHEAD_SAMPLES]>,
    delay_r: Box<[f64; MAX_LOOKAHEAD_SAMPLES]>,
    delay_write: usize,
    detector_in_l: PolyphaseTruePeakDetector4x,
    detector_in_r: PolyphaseTruePeakDetector4x,
    detector_out_l: PolyphaseTruePeakDetector4x,
    detector_out_r: PolyphaseTruePeakDetector4x,
    env_l: ChannelEnvelope,
    env_r: ChannelEnvelope,
    sample_counter: u64,
    telemetry: LimiterTelemetry,
    peak_gain_reduction_db: f64,
}

impl TruePeakLimiterDsp {
    pub fn new(sample_rate_hz: f64, params: TruePeakLimiterParams) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let clean_params = params.sanitized();
        let mut limiter = Self {
            sample_rate_hz: sr,
            params: clean_params,
            drive_linear: 1.0,
            ceiling_linear: 1.0,
            total_delay_samples: MIN_INTERNAL_LOOKAHEAD_SAMPLES,
            window_len_samples: MIN_INTERNAL_LOOKAHEAD_SAMPLES + 1,
            attack_smooth_len: 1,
            hold_samples: POLYPHASE_TAPS_PER_PHASE,
            release_fast_coeff: 0.0,
            release_slow_coeff: 0.0,
            slow_attack_coeff: 0.0,
            delay_l: Box::new([0.0; MAX_LOOKAHEAD_SAMPLES]),
            delay_r: Box::new([0.0; MAX_LOOKAHEAD_SAMPLES]),
            delay_write: 0,
            detector_in_l: PolyphaseTruePeakDetector4x::new(),
            detector_in_r: PolyphaseTruePeakDetector4x::new(),
            detector_out_l: PolyphaseTruePeakDetector4x::new(),
            detector_out_r: PolyphaseTruePeakDetector4x::new(),
            env_l: ChannelEnvelope::new(),
            env_r: ChannelEnvelope::new(),
            sample_counter: 0,
            telemetry: LimiterTelemetry::default(),
            peak_gain_reduction_db: 0.0,
        };
        limiter.recompute_coefficients();
        limiter.telemetry.latency_samples = limiter.total_delay_samples;
        limiter
    }

    pub fn set_params(&mut self, params: TruePeakLimiterParams) {
        self.params = params.sanitized();
        self.recompute_coefficients();
        self.telemetry.latency_samples = self.total_delay_samples;
    }

    pub const fn params(&self) -> TruePeakLimiterParams {
        self.params
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn latency_samples(&self) -> usize {
        self.total_delay_samples
    }

    pub const fn telemetry(&self) -> LimiterTelemetry {
        self.telemetry
    }

    pub fn reset_peak_hold(&mut self) {
        self.peak_gain_reduction_db = 0.0;
        self.telemetry.peak_gain_reduction_db = 0.0;
    }

    pub fn reset(&mut self) {
        self.delay_l.fill(0.0);
        self.delay_r.fill(0.0);
        self.delay_write = 0;
        self.detector_in_l.reset();
        self.detector_in_r.reset();
        self.detector_out_l.reset();
        self.detector_out_r.reset();
        self.env_l.reset();
        self.env_r.reset();
        self.sample_counter = 0;
        self.peak_gain_reduction_db = 0.0;
        self.telemetry = LimiterTelemetry {
            gain_reduction_db: 0.0,
            peak_gain_reduction_db: 0.0,
            input_true_peak_dbtp: SILENCE_DBTP,
            output_true_peak_dbtp: SILENCE_DBTP,
            limiter_active: false,
            latency_samples: self.total_delay_samples,
        };
    }

    pub fn process_block(&mut self, left: &mut [f64], right: &mut [f64]) -> LimiterTelemetry {
        let frames = left.len().min(right.len());
        if frames == 0 {
            return self.telemetry;
        }

        sanitize_slice_f64_fast(&mut left[..frames]);
        sanitize_slice_f64_fast(&mut right[..frames]);

        let mut block_in_tp = 0.0_f64;
        let mut block_out_tp = 0.0_f64;
        let mut min_gain = 1.0_f64;

        for i in 0..frames {
            let l_drv = flush_denormal(left[i] * self.drive_linear);
            let r_drv = flush_denormal(right[i] * self.drive_linear);

            let tp_l = self.detector_in_l.process_sample(l_drv);
            let tp_r = self.detector_in_r.process_sample(r_drv);
            let tp_pair = tp_l.max(tp_r);
            if tp_pair > block_in_tp {
                block_in_tp = tp_pair;
            }

            self.delay_l[self.delay_write] = l_drv;
            self.delay_r[self.delay_write] = r_drv;
            let read_idx = self.delay_write.wrapping_sub(self.total_delay_samples) & LOOKAHEAD_MASK;
            let l_del = self.delay_l[read_idx];
            let r_del = self.delay_r[read_idx];

            self.delay_write = (self.delay_write + 1) & LOOKAHEAD_MASK;

            let sample_idx = self.sample_counter;
            self.sample_counter = self.sample_counter.wrapping_add(1);

            let (g_l, g_r) = if self.params.stereo_linked {
                let g = self.env_l.step(
                    sample_idx,
                    tp_pair,
                    self.window_len_samples,
                    self.hold_samples,
                    self.release_fast_coeff,
                    self.release_slow_coeff,
                    self.slow_attack_coeff,
                    self.ceiling_linear,
                    self.attack_smooth_len,
                );
                (g, g)
            } else {
                let gl = self.env_l.step(
                    sample_idx,
                    tp_l,
                    self.window_len_samples,
                    self.hold_samples,
                    self.release_fast_coeff,
                    self.release_slow_coeff,
                    self.slow_attack_coeff,
                    self.ceiling_linear,
                    self.attack_smooth_len,
                );
                let gr = self.env_r.step(
                    sample_idx,
                    tp_r,
                    self.window_len_samples,
                    self.hold_samples,
                    self.release_fast_coeff,
                    self.release_slow_coeff,
                    self.slow_attack_coeff,
                    self.ceiling_linear,
                    self.attack_smooth_len,
                );
                (gl, gr)
            };

            let pair_gain = g_l.min(g_r);
            if pair_gain < min_gain {
                min_gain = pair_gain;
            }

            let l_out = flush_denormal(l_del * g_l);
            let r_out = flush_denormal(r_del * g_r);
            left[i] = l_out;
            right[i] = r_out;

            let out_tp_l = self.detector_out_l.process_sample(l_out);
            let out_tp_r = self.detector_out_r.process_sample(r_out);
            let out_tp = out_tp_l.max(out_tp_r);
            if out_tp > block_out_tp {
                block_out_tp = out_tp;
            }
        }

        sanitize_slice_f64_fast(&mut left[..frames]);
        sanitize_slice_f64_fast(&mut right[..frames]);

        let gr_db = if min_gain < 1.0 - 1e-12 {
            (-20.0 * min_gain.max(SILENCE_LINEAR_FLOOR).log10()).max(0.0)
        } else {
            0.0
        };
        if gr_db > self.peak_gain_reduction_db {
            self.peak_gain_reduction_db = gr_db;
        }

        self.telemetry = LimiterTelemetry {
            gain_reduction_db: gr_db,
            peak_gain_reduction_db: self.peak_gain_reduction_db,
            input_true_peak_dbtp: linear_to_dbtp(block_in_tp),
            output_true_peak_dbtp: linear_to_dbtp(block_out_tp),
            limiter_active: gr_db > 1e-4,
            latency_samples: self.total_delay_samples,
        };
        self.telemetry
    }

    pub fn process_block_with_audition(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        audition: &mut LoudnessNormAudition,
    ) -> LimiterTelemetry {
        let telemetry = self.process_block(left, right);
        audition.process_block(left, right);
        telemetry
    }

    pub fn process_offline(
        sample_rate_hz: f64,
        params: TruePeakLimiterParams,
        input_left: &[f64],
        input_right: &[f64],
    ) -> (Vec<f64>, Vec<f64>, LimiterTelemetry) {
        let frames = input_left.len().min(input_right.len());
        let mut out_l = input_left[..frames].to_vec();
        let mut out_r = input_right[..frames].to_vec();
        let mut limiter = Self::new(sample_rate_hz, params);
        let telemetry = limiter.process_block(&mut out_l, &mut out_r);
        (out_l, out_r, telemetry)
    }

    fn recompute_coefficients(&mut self) {
        self.drive_linear = db_to_linear(self.params.drive_db);
        self.ceiling_linear = db_to_linear(self.params.ceiling_dbtp) * CEILING_SAFETY_FACTOR;

        let max_user_lookahead = MAX_LOOKAHEAD_SAMPLES
            .saturating_sub(MIN_INTERNAL_LOOKAHEAD_SAMPLES)
            .saturating_sub(1);
        let user_lookahead = ((self.params.lookahead_ms * 0.001 * self.sample_rate_hz).round()
            as usize)
            .min(max_user_lookahead);
        self.total_delay_samples = user_lookahead + MIN_INTERNAL_LOOKAHEAD_SAMPLES;
        self.window_len_samples = (self.total_delay_samples + 1).min(MAX_LOOKAHEAD_SAMPLES);
        self.attack_smooth_len = (user_lookahead / 2).clamp(16, MAX_ATTACK_SMOOTH_SAMPLES);

        let user_hold_samples =
            (self.params.hold_ms * 0.001 * self.sample_rate_hz).round() as usize;
        self.hold_samples = user_hold_samples.max(POLYPHASE_TAPS_PER_PHASE);

        self.release_fast_coeff = tau_ms_to_coeff(self.params.release_fast_ms, self.sample_rate_hz);
        self.release_slow_coeff = tau_ms_to_coeff(self.params.release_slow_ms, self.sample_rate_hz);
        let slow_attack_tau_ms = (self.params.release_fast_ms * 0.5).max(10.0);
        self.slow_attack_coeff = 1.0 - tau_ms_to_coeff(slow_attack_tau_ms, self.sample_rate_hz);
    }
}

pub fn process_stereo_offline(
    sample_rate_hz: f64,
    params: TruePeakLimiterParams,
    input_left: &[f64],
    input_right: &[f64],
) -> (Vec<f64>, Vec<f64>, LimiterTelemetry) {
    TruePeakLimiterDsp::process_offline(sample_rate_hz, params, input_left, input_right)
}

#[inline]
fn tau_ms_to_coeff(tau_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (tau_ms * 0.001 * sample_rate_hz).max(1.0);
    (-1.0 / samples).exp().clamp(0.0, 0.999_999_9)
}
