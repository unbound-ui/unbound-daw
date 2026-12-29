use std::f64::consts::PI;

use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{KWeightingFilter, SILENCE_DBFS, linear_to_dbfs};

use crate::telemetry_fft::snapshot::LoudnessSnapshot;

const TRUE_PEAK_PHASES: usize = 4;
const TRUE_PEAK_TAPS_PER_PHASE: usize = 12;
const TRUE_PEAK_PROTO_LEN: usize = TRUE_PEAK_PHASES * TRUE_PEAK_TAPS_PER_PHASE;

const BS1770_ABSOLUTE_GATE_LUFS: f64 = -70.0;
const BS1770_RELATIVE_GATE_OFFSET_LU: f64 = -10.0;
const HIST_BINS_PER_LU: f64 = 100.0;
const HIST_BINS: usize = 10_000;

struct TruePeakMeter {
    phases: [[f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES],
    history_l: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    history_r: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    write_idx: usize,
}

impl TruePeakMeter {
    fn new() -> Self {
        let mut proto = [0.0_f64; TRUE_PEAK_PROTO_LEN];
        let center = (TRUE_PEAK_PROTO_LEN as f64 - 1.0) * 0.5;
        let denom = (TRUE_PEAK_PROTO_LEN - 1) as f64;
        for (k, slot) in proto.iter_mut().enumerate() {
            let x = (k as f64) - center;
            let sinc = if x.abs() < 1e-12 {
                1.0
            } else {
                let arg = PI * 0.25 * x;
                arg.sin() / arg
            };
            let w = 0.42
                - 0.5 * (2.0 * PI * (k as f64) / denom).cos()
                + 0.08 * (4.0 * PI * (k as f64) / denom).cos();
            *slot = sinc * w;
        }

        let mut phases = [[0.0_f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES];
        for (p, phase) in phases.iter_mut().enumerate() {
            let mut sum = 0.0;
            for (j, slot) in phase.iter_mut().enumerate() {
                let coeff = proto[p + j * TRUE_PEAK_PHASES];
                *slot = coeff;
                sum += coeff;
            }
            if sum.abs() > 1e-12 {
                for coeff in phase.iter_mut() {
                    *coeff /= sum;
                }
            }
        }

        Self {
            phases,
            history_l: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            history_r: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            write_idx: 0,
        }
    }

    #[inline]
    fn process_frame(&mut self, left: f64, right: f64) -> f64 {
        self.history_l[self.write_idx] = left;
        self.history_r[self.write_idx] = right;

        let mut peak = left.abs().max(right.abs());
        for phase in &self.phases {
            let mut acc_l = 0.0;
            let mut acc_r = 0.0;
            for (j, &coeff) in phase.iter().enumerate() {
                let idx =
                    (self.write_idx + TRUE_PEAK_TAPS_PER_PHASE - j) % TRUE_PEAK_TAPS_PER_PHASE;
                acc_l += self.history_l[idx] * coeff;
                acc_r += self.history_r[idx] * coeff;
            }
            peak = peak.max(acc_l.abs()).max(acc_r.abs());
        }

        self.write_idx += 1;
        if self.write_idx >= TRUE_PEAK_TAPS_PER_PHASE {
            self.write_idx = 0;
        }
        peak
    }

    fn reset(&mut self) {
        self.history_l = [0.0; TRUE_PEAK_TAPS_PER_PHASE];
        self.history_r = [0.0; TRUE_PEAK_TAPS_PER_PHASE];
        self.write_idx = 0;
    }
}

pub(crate) struct LoudnessAndCorrelationMeter {
    sample_rate: SampleRate,
    kw_l: KWeightingFilter,
    kw_r: KWeightingFilter,
    energy_ring: Vec<f64>,
    ring_write_idx: usize,
    ring_filled: usize,
    momentary_len: usize,
    short_term_len: usize,
    hop_len: usize,
    momentary_sum: f64,
    short_term_sum: f64,
    hist_power_sum: Vec<f64>,
    hist_block_count: Vec<u64>,
    abs_power_sum: f64,
    abs_block_count: u64,
    integrated_frames: u64,
    integrated_total_energy: f64,
    frames_since_hop: usize,
    true_peak: TruePeakMeter,
    window_true_peak_linear: f64,
    hold_true_peak_linear: f64,
    corr_coeff: f64,
    cov_lr: f64,
    var_l: f64,
    var_r: f64,
}

impl LoudnessAndCorrelationMeter {
    pub(crate) fn new(sample_rate: SampleRate, correlation_time_constant_sec: f32) -> Self {
        let sr = f64::from(sample_rate.get());
        let momentary_len = ((0.4 * sr).round() as usize).max(1);
        let short_term_len = ((3.0 * sr).round() as usize).max(momentary_len);
        let hop_len = ((0.1 * sr).round() as usize).max(1);
        let tau = f64::from(correlation_time_constant_sec).max(1e-4);
        let corr_coeff = (1.0 - (-1.0 / (tau * sr)).exp()).clamp(1e-6, 1.0);

        Self {
            sample_rate,
            kw_l: KWeightingFilter::new(sample_rate),
            kw_r: KWeightingFilter::new(sample_rate),
            energy_ring: vec![0.0_f64; short_term_len],
            ring_write_idx: 0,
            ring_filled: 0,
            momentary_len,
            short_term_len,
            hop_len,
            momentary_sum: 0.0,
            short_term_sum: 0.0,
            hist_power_sum: vec![0.0_f64; HIST_BINS],
            hist_block_count: vec![0_u64; HIST_BINS],
            abs_power_sum: 0.0,
            abs_block_count: 0,
            integrated_frames: 0,
            integrated_total_energy: 0.0,
            frames_since_hop: 0,
            true_peak: TruePeakMeter::new(),
            window_true_peak_linear: 0.0,
            hold_true_peak_linear: 0.0,
            corr_coeff,
            cov_lr: 0.0,
            var_l: 0.0,
            var_r: 0.0,
        }
    }

    #[inline]
    pub(crate) fn process_frame(&mut self, left: f64, right: f64) {
        let tp = self.true_peak.process_frame(left, right);
        if tp > self.window_true_peak_linear {
            self.window_true_peak_linear = tp;
        }
        if tp > self.hold_true_peak_linear {
            self.hold_true_peak_linear = tp;
        }

        let c = self.corr_coeff;
        self.cov_lr += c * (left * right - self.cov_lr);
        self.var_l += c * (left * left - self.var_l);
        self.var_r += c * (right * right - self.var_r);

        let fl = self.kw_l.process(left);
        let fr = self.kw_r.process(right);
        let energy = fl * fl + fr * fr;

        if self.ring_filled == self.short_term_len {
            self.short_term_sum =
                (self.short_term_sum - self.energy_ring[self.ring_write_idx]).max(0.0);
        }
        if self.ring_filled >= self.momentary_len {
            let mom_old_idx = (self.ring_write_idx + self.short_term_len - self.momentary_len)
                % self.short_term_len;
            self.momentary_sum = (self.momentary_sum - self.energy_ring[mom_old_idx]).max(0.0);
        }

        self.energy_ring[self.ring_write_idx] = energy;
        self.ring_write_idx += 1;
        if self.ring_write_idx >= self.short_term_len {
            self.ring_write_idx = 0;
        }
        if self.ring_filled < self.short_term_len {
            self.ring_filled += 1;
        }
        self.short_term_sum += energy;
        self.momentary_sum += energy;

        self.integrated_frames = self.integrated_frames.saturating_add(1);
        self.integrated_total_energy += energy;

        let block_len_u64 = self.momentary_len as u64;
        if self.integrated_frames == block_len_u64 {
            self.frames_since_hop = 0;
            self.record_gating_block(self.momentary_sum / (self.momentary_len as f64));
        } else if self.integrated_frames > block_len_u64 {
            self.frames_since_hop += 1;
            if self.frames_since_hop >= self.hop_len {
                self.frames_since_hop = 0;
                self.record_gating_block(self.momentary_sum / (self.momentary_len as f64));
            }
        }
    }

    #[inline]
    fn record_gating_block(&mut self, block_power: f64) {
        if block_power <= 0.0 || !block_power.is_finite() {
            return;
        }
        let lufs = -0.691 + 10.0 * block_power.log10();
        if lufs <= BS1770_ABSOLUTE_GATE_LUFS {
            return;
        }
        self.abs_power_sum += block_power;
        self.abs_block_count = self.abs_block_count.saturating_add(1);

        let bin = (((lufs - BS1770_ABSOLUTE_GATE_LUFS) * HIST_BINS_PER_LU).floor() as isize)
            .clamp(0, (HIST_BINS - 1) as isize) as usize;
        self.hist_power_sum[bin] += block_power;
        self.hist_block_count[bin] = self.hist_block_count[bin].saturating_add(1);
    }

    pub(crate) fn phase_correlation(&self) -> f32 {
        let denom = (self.var_l.max(0.0) * self.var_r.max(0.0)).sqrt();
        if !denom.is_finite() || denom <= 1e-18 {
            return 0.0;
        }
        let corr = self.cov_lr / denom;
        if corr.is_finite() {
            corr.clamp(-1.0, 1.0) as f32
        } else {
            0.0
        }
    }

    pub(crate) fn take_snapshot(&mut self) -> LoudnessSnapshot {
        let momentary_lufs = self.momentary_lufs();
        let short_term_lufs = self.short_term_lufs();
        let (integrated_lufs, integrated_gated) = self.integrated_lufs();
        let true_peak_dbtp = linear_to_dbfs(self.window_true_peak_linear);
        let true_peak_hold_dbtp = linear_to_dbfs(self.hold_true_peak_linear);
        self.window_true_peak_linear = 0.0;

        LoudnessSnapshot {
            momentary_lufs,
            short_term_lufs,
            integrated_lufs,
            integrated_gated,
            true_peak_dbtp,
            true_peak_hold_dbtp,
        }
    }

    fn momentary_lufs(&self) -> f64 {
        let count = self.ring_filled.min(self.momentary_len);
        if count == 0 {
            return SILENCE_DBFS;
        }
        power_to_lufs(self.momentary_sum / (count as f64))
    }

    fn short_term_lufs(&self) -> f64 {
        if self.ring_filled == 0 {
            return SILENCE_DBFS;
        }
        power_to_lufs(self.short_term_sum / (self.ring_filled as f64))
    }

    fn integrated_lufs(&self) -> (f64, bool) {
        if self.integrated_frames == 0 {
            return (SILENCE_DBFS, true);
        }
        if self.integrated_frames < self.momentary_len as u64 {
            let mean_power = self.integrated_total_energy / (self.integrated_frames as f64);
            if mean_power > 0.0 {
                return (power_to_lufs(mean_power), false);
            }
            return (SILENCE_DBFS, true);
        }
        if self.abs_block_count == 0 {
            return (SILENCE_DBFS, true);
        }
        let abs_mean = self.abs_power_sum / (self.abs_block_count as f64);
        if abs_mean <= 0.0 {
            return (SILENCE_DBFS, true);
        }
        let rel_threshold_lufs =
            -0.691 + 10.0 * abs_mean.log10() + BS1770_RELATIVE_GATE_OFFSET_LU;

        let rel_pos = (rel_threshold_lufs - BS1770_ABSOLUTE_GATE_LUFS) * HIST_BINS_PER_LU;
        let start_bin = if rel_pos <= 0.0 {
            0
        } else {
            (rel_pos.ceil() as usize).min(HIST_BINS)
        };

        let mut rel_sum = 0.0_f64;
        let mut rel_count = 0_u64;
        for bin in start_bin..HIST_BINS {
            rel_sum += self.hist_power_sum[bin];
            rel_count = rel_count.saturating_add(self.hist_block_count[bin]);
        }
        if rel_count == 0 || rel_sum <= 0.0 {
            return (SILENCE_DBFS, true);
        }
        (power_to_lufs(rel_sum / (rel_count as f64)), false)
    }

    pub(crate) fn reset_integrated(&mut self) {
        self.hist_power_sum.fill(0.0);
        self.hist_block_count.fill(0);
        self.abs_power_sum = 0.0;
        self.abs_block_count = 0;
        self.integrated_frames = 0;
        self.integrated_total_energy = 0.0;
        self.frames_since_hop = 0;
    }

    pub(crate) fn reset_peak_hold(&mut self) {
        self.hold_true_peak_linear = 0.0;
        self.window_true_peak_linear = 0.0;
    }

    pub(crate) fn reset_all(&mut self) {
        self.kw_l = KWeightingFilter::new(self.sample_rate);
        self.kw_r = KWeightingFilter::new(self.sample_rate);
        self.energy_ring.fill(0.0);
        self.ring_write_idx = 0;
        self.ring_filled = 0;
        self.momentary_sum = 0.0;
        self.short_term_sum = 0.0;
        self.reset_integrated();
        self.true_peak.reset();
        self.reset_peak_hold();
        self.cov_lr = 0.0;
        self.var_l = 0.0;
        self.var_r = 0.0;
    }
}

#[inline]
fn power_to_lufs(mean_power: f64) -> f64 {
    if mean_power > 0.0 && mean_power.is_finite() {
        (-0.691 + 10.0 * mean_power.log10()).max(SILENCE_DBFS)
    } else {
        SILENCE_DBFS
    }
}
