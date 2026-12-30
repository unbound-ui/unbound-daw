use crate::smoother::flush_denormal;

use super::audition::LoudnessNormAudition;
use super::oversampler::PolyphaseTruePeakDetector4x;
use super::params::{
    CEILING_SAFETY_FACTOR, LimiterTelemetry, MAX_ATTACK_SMOOTH_SAMPLES, MAX_LOOKAHEAD_SAMPLES,
    MIN_INTERNAL_LOOKAHEAD_SAMPLES, POLYPHASE_TAPS_PER_PHASE, SILENCE_DBTP, SILENCE_LINEAR_FLOOR,
    TruePeakLimiterParams, db_to_linear, linear_to_dbtp, sanitize_sample, sanitize_sample_rate,
};

#[derive(Debug, Clone)]
struct SlidingMaxDeque {
    indices: Vec<u64>,
    values: Vec<f64>,
    head: usize,
    tail: usize,
    len: usize,
    capacity: usize,
}

impl SlidingMaxDeque {
    fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            indices: vec![0; cap],
            values: vec![0.0; cap],
            head: 0,
            tail: 0,
            len: 0,
            capacity: cap,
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
        let win = window_len.clamp(1, self.capacity) as u64;
        let min_valid_index = sample_index.saturating_sub(win.saturating_sub(1));

        while self.len > 0 && self.indices[self.head] < min_valid_index {
            self.head += 1;
            if self.head >= self.capacity {
                self.head = 0;
            }
            self.len -= 1;
        }

        while self.len > 0 {
            let back = if self.tail == 0 {
                self.capacity - 1
            } else {
                self.tail - 1
            };
            if self.values[back] <= value {
                self.tail = back;
                self.len -= 1;
            } else {
                break;
            }
        }

        if self.len < self.capacity {
            self.indices[self.tail] = sample_index;
            self.values[self.tail] = value;
            self.tail += 1;
            if self.tail >= self.capacity {
                self.tail = 0;
            }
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
}

impl ChannelEnvelope {
    fn new() -> Self {
        Self {
            sliding_max: SlidingMaxDeque::new(MAX_LOOKAHEAD_SAMPLES),
            fast_env: 0.0,
            slow_env: 0.0,
            hold_remaining: 0,
            gain_ring: [1.0; MAX_ATTACK_SMOOTH_SAMPLES],
            gain_write: 0,
        }
    }

    fn reset(&mut self) {
        self.sliding_max.reset();
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.hold_remaining = 0;
        self.gain_ring.fill(1.0);
        self.gain_write = 0;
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

        self.gain_ring[self.gain_write] = g_target;
        let smooth_len = attack_smooth_len.clamp(1, MAX_ATTACK_SMOOTH_SAMPLES);
        let smoothed_gain = if smooth_len <= 1 {
            g_target
        } else {
            let mut sum = 0.0_f64;
            let mut idx = self.gain_write;
            for _ in 0..smooth_len {
                sum += self.gain_ring[idx];
                if idx == 0 {
                    idx = MAX_ATTACK_SMOOTH_SAMPLES - 1;
                } else {
                    idx -= 1;
                }
            }
            sum / (smooth_len as f64)
        };

        self.gain_write += 1;
        if self.gain_write >= MAX_ATTACK_SMOOTH_SAMPLES {
            self.gain_write = 0;
        }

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
    delay_l: Vec<f64>,
    delay_r: Vec<f64>,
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
            delay_l: vec![0.0; MAX_LOOKAHEAD_SAMPLES],
            delay_r: vec![0.0; MAX_LOOKAHEAD_SAMPLES],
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

        let mut block_in_tp = 0.0_f64;
        let mut block_out_tp = 0.0_f64;
        let mut min_gain = 1.0_f64;

        for i in 0..frames {
            let l_in = sanitize_sample(left[i]);
            let r_in = sanitize_sample(right[i]);
            let l_drv = flush_denormal(l_in * self.drive_linear);
            let r_drv = flush_denormal(r_in * self.drive_linear);

            let tp_l = self.detector_in_l.process_sample(l_drv);
            let tp_r = self.detector_in_r.process_sample(r_drv);
            let tp_pair = tp_l.max(tp_r);
            if tp_pair > block_in_tp {
                block_in_tp = tp_pair;
            }

            self.delay_l[self.delay_write] = l_drv;
            self.delay_r[self.delay_write] = r_drv;
            let read_idx = if self.delay_write >= self.total_delay_samples {
                self.delay_write - self.total_delay_samples
            } else {
                self.delay_write + MAX_LOOKAHEAD_SAMPLES - self.total_delay_samples
            };
            let l_del = self.delay_l[read_idx];
            let r_del = self.delay_r[read_idx];

            self.delay_write += 1;
            if self.delay_write >= MAX_LOOKAHEAD_SAMPLES {
                self.delay_write = 0;
            }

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
