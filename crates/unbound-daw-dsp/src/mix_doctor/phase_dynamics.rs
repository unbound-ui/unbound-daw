use std::f64::consts::PI;

use unbound_daw_core::acoustic::SILENCE_DBFS;
use unbound_daw_core::timebase::SampleRate;

use crate::telemetry::{KWeightingFilter, linear_to_dbfs};

use super::filter_bank::BiquadFilter;

pub const DEFAULT_LOW_FREQ_PHASE_CUTOFF_HZ: f64 = 120.0;
pub const HARSHNESS_LOW_CUTOFF_HZ: f64 = 2_000.0;
pub const HARSHNESS_HIGH_CUTOFF_HZ: f64 = 5_000.0;
pub const DEFAULT_HARSHNESS_RATIO_THRESHOLD_DB: f64 = -6.0;
pub const DEFAULT_HARSHNESS_MIN_LEVEL_DBFS: f64 = -36.0;

const TRUE_PEAK_PHASES: usize = 4;
const TRUE_PEAK_TAPS_PER_PHASE: usize = 12;
const TRUE_PEAK_PROTO_LEN: usize = TRUE_PEAK_PHASES * TRUE_PEAK_TAPS_PER_PHASE;
const CORRELATION_ENERGY_FLOOR: f64 = 1.0e-14;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LowFreqPhaseSnapshot {
    pub full_band_correlation: f64,
    pub low_freq_correlation: f64,
    pub low_freq_mono_loss_db: f64,
    pub low_freq_negative_frame_ratio: f64,
    pub has_low_freq_phase_cancellation: bool,
    pub low_freq_energy_dbfs: f64,
    pub frame_count: u64,
}

impl LowFreqPhaseSnapshot {
    pub const fn silent() -> Self {
        Self {
            full_band_correlation: 1.0,
            low_freq_correlation: 1.0,
            low_freq_mono_loss_db: 0.0,
            low_freq_negative_frame_ratio: 0.0,
            has_low_freq_phase_cancellation: false,
            low_freq_energy_dbfs: SILENCE_DBFS,
            frame_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LowFreqPhaseAnalyzer {
    lpf_l_a: BiquadFilter,
    lpf_l_b: BiquadFilter,
    lpf_r_a: BiquadFilter,
    lpf_r_b: BiquadFilter,
    full_lr: f64,
    full_ll: f64,
    full_rr: f64,
    low_lr: f64,
    low_ll: f64,
    low_rr: f64,
    low_mono_sq: f64,
    low_negative_frames: u64,
    frame_count: u64,
}

impl LowFreqPhaseAnalyzer {
    pub fn new(sample_rate: SampleRate, cutoff_hz: f64) -> Self {
        let sr = f64::from(sample_rate.get());
        let cutoff = cutoff_hz.clamp(40.0, 300.0);
        Self {
            lpf_l_a: BiquadFilter::butterworth_lowpass(cutoff, sr),
            lpf_l_b: BiquadFilter::butterworth_lowpass(cutoff, sr),
            lpf_r_a: BiquadFilter::butterworth_lowpass(cutoff, sr),
            lpf_r_b: BiquadFilter::butterworth_lowpass(cutoff, sr),
            full_lr: 0.0,
            full_ll: 0.0,
            full_rr: 0.0,
            low_lr: 0.0,
            low_ll: 0.0,
            low_rr: 0.0,
            low_mono_sq: 0.0,
            low_negative_frames: 0,
            frame_count: 0,
        }
    }

    pub fn reset(&mut self) {
        self.lpf_l_a.reset();
        self.lpf_l_b.reset();
        self.lpf_r_a.reset();
        self.lpf_r_b.reset();
        self.full_lr = 0.0;
        self.full_ll = 0.0;
        self.full_rr = 0.0;
        self.low_lr = 0.0;
        self.low_ll = 0.0;
        self.low_rr = 0.0;
        self.low_mono_sq = 0.0;
        self.low_negative_frames = 0;
        self.frame_count = 0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) {
        let l = if left.is_finite() {
            f64::from(left)
        } else {
            0.0
        };
        let r = if right.is_finite() {
            f64::from(right)
        } else {
            0.0
        };
        self.full_lr += l * r;
        self.full_ll += l * l;
        self.full_rr += r * r;

        let low_l = self.lpf_l_b.process(self.lpf_l_a.process(l));
        let low_r = self.lpf_r_b.process(self.lpf_r_a.process(r));
        self.low_lr += low_l * low_r;
        self.low_ll += low_l * low_l;
        self.low_rr += low_r * low_r;
        let mono = 0.5 * (low_l + low_r);
        self.low_mono_sq += mono * mono;
        if low_l * low_r < -CORRELATION_ENERGY_FLOOR {
            self.low_negative_frames += 1;
        }
        self.frame_count += 1;
    }

    pub fn process_block(&mut self, left: &[f32], right: &[f32]) {
        let frames = left.len().min(right.len());
        for idx in 0..frames {
            self.process_frame(left[idx], right[idx]);
        }
    }

    pub fn snapshot(&self) -> LowFreqPhaseSnapshot {
        if self.frame_count == 0 {
            return LowFreqPhaseSnapshot::silent();
        }
        let full_denom = (self.full_ll * self.full_rr).sqrt();
        let full_band_correlation = if full_denom > CORRELATION_ENERGY_FLOOR {
            (self.full_lr / full_denom).clamp(-1.0, 1.0)
        } else {
            1.0
        };
        let low_denom = (self.low_ll * self.low_rr).sqrt();
        let low_freq_correlation = if low_denom > CORRELATION_ENERGY_FLOOR {
            (self.low_lr / low_denom).clamp(-1.0, 1.0)
        } else {
            1.0
        };
        let low_stereo_power = 0.5 * (self.low_ll + self.low_rr);
        let low_freq_energy_dbfs =
            linear_to_dbfs((low_stereo_power / (self.frame_count as f64)).sqrt());
        let low_freq_mono_loss_db = if low_stereo_power > CORRELATION_ENERGY_FLOOR {
            let ratio = (self.low_mono_sq / low_stereo_power).max(1.0e-12);
            (-10.0 * ratio.log10()).max(0.0)
        } else {
            0.0
        };
        let low_freq_negative_frame_ratio =
            (self.low_negative_frames as f64) / (self.frame_count as f64);
        let has_low_freq_phase_cancellation =
            low_freq_energy_dbfs > -54.0 && low_freq_correlation < 0.0;

        LowFreqPhaseSnapshot {
            full_band_correlation,
            low_freq_correlation,
            low_freq_mono_loss_db,
            low_freq_negative_frame_ratio,
            has_low_freq_phase_cancellation,
            low_freq_energy_dbfs,
            frame_count: self.frame_count,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PolyphaseTruePeak {
    coeffs: [[f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES],
    ring_l: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    ring_r: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    cursor: usize,
    peak_abs: f64,
}

impl PolyphaseTruePeak {
    fn new() -> Self {
        let mut proto = [0.0; TRUE_PEAK_PROTO_LEN];
        let half = (TRUE_PEAK_PROTO_LEN as f64 - 1.0) * 0.5;
        let denom = (TRUE_PEAK_PROTO_LEN - 1) as f64;
        for (idx, slot) in proto.iter_mut().enumerate() {
            let offset = idx as f64 - half;
            let x = offset / (TRUE_PEAK_PHASES as f64);
            let sinc = if x.abs() < 1.0e-12 {
                1.0
            } else {
                (PI * x).sin() / (PI * x)
            };
            let w = 0.54 - 0.46 * (2.0 * PI * (idx as f64) / denom).cos();
            *slot = sinc * w;
        }
        let mut coeffs = [[0.0; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES];
        for (phase, phase_coeffs) in coeffs.iter_mut().enumerate() {
            let mut sum = 0.0;
            for (tap, coeff) in phase_coeffs.iter_mut().enumerate() {
                let value = proto[tap * TRUE_PEAK_PHASES + phase];
                *coeff = value;
                sum += value;
            }
            if sum.abs() > 1.0e-12 {
                for coeff in phase_coeffs.iter_mut() {
                    *coeff /= sum;
                }
            }
        }
        Self {
            coeffs,
            ring_l: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            ring_r: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            cursor: 0,
            peak_abs: 0.0,
        }
    }

    fn reset(&mut self) {
        self.ring_l = [0.0; TRUE_PEAK_TAPS_PER_PHASE];
        self.ring_r = [0.0; TRUE_PEAK_TAPS_PER_PHASE];
        self.cursor = 0;
        self.peak_abs = 0.0;
    }

    fn push_frame(&mut self, left: f64, right: f64) {
        self.ring_l[self.cursor] = left;
        self.ring_r[self.cursor] = right;
        if left.abs() > self.peak_abs {
            self.peak_abs = left.abs();
        }
        if right.abs() > self.peak_abs {
            self.peak_abs = right.abs();
        }
        for phase_coeffs in &self.coeffs {
            let mut acc_l = 0.0;
            let mut acc_r = 0.0;
            for (tap, &c) in phase_coeffs.iter().enumerate() {
                let idx = (self.cursor + TRUE_PEAK_TAPS_PER_PHASE - tap) % TRUE_PEAK_TAPS_PER_PHASE;
                acc_l += self.ring_l[idx] * c;
                acc_r += self.ring_r[idx] * c;
            }
            if acc_l.abs() > self.peak_abs {
                self.peak_abs = acc_l.abs();
            }
            if acc_r.abs() > self.peak_abs {
                self.peak_abs = acc_r.abs();
            }
        }
        self.cursor = (self.cursor + 1) % TRUE_PEAK_TAPS_PER_PHASE;
    }

    fn peak_abs(&self) -> f64 {
        self.peak_abs
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicsHeadroomSnapshot {
    pub sample_peak_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub rms_dbfs: f64,
    pub crest_factor_db: f64,
    pub integrated_lufs: f64,
    pub max_short_term_lufs: f64,
    pub frame_count: u64,
}

impl DynamicsHeadroomSnapshot {
    pub const fn silent() -> Self {
        Self {
            sample_peak_dbfs: SILENCE_DBFS,
            true_peak_dbtp: SILENCE_DBFS,
            rms_dbfs: SILENCE_DBFS,
            crest_factor_db: 0.0,
            integrated_lufs: SILENCE_DBFS,
            max_short_term_lufs: SILENCE_DBFS,
            frame_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DynamicsHeadroomAnalyzer {
    k_filter_l: KWeightingFilter,
    k_filter_r: KWeightingFilter,
    true_peak: PolyphaseTruePeak,
    sample_peak_abs: f64,
    rms_sum_sq: f64,
    k_weighted_sum_sq: f64,
    window_sum_sq: f64,
    window_frames: u64,
    window_target_frames: u64,
    max_window_lufs: f64,
    frame_count: u64,
}

impl DynamicsHeadroomAnalyzer {
    pub fn new(sample_rate: SampleRate) -> Self {
        let short_term_frames = u64::from(sample_rate.get()).saturating_mul(3).max(1);
        Self {
            k_filter_l: KWeightingFilter::new(sample_rate),
            k_filter_r: KWeightingFilter::new(sample_rate),
            true_peak: PolyphaseTruePeak::new(),
            sample_peak_abs: 0.0,
            rms_sum_sq: 0.0,
            k_weighted_sum_sq: 0.0,
            window_sum_sq: 0.0,
            window_frames: 0,
            window_target_frames: short_term_frames,
            max_window_lufs: SILENCE_DBFS,
            frame_count: 0,
        }
    }

    pub fn reset(&mut self) {
        self.true_peak.reset();
        self.sample_peak_abs = 0.0;
        self.rms_sum_sq = 0.0;
        self.k_weighted_sum_sq = 0.0;
        self.window_sum_sq = 0.0;
        self.window_frames = 0;
        self.max_window_lufs = SILENCE_DBFS;
        self.frame_count = 0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) {
        let l = if left.is_finite() {
            f64::from(left)
        } else {
            0.0
        };
        let r = if right.is_finite() {
            f64::from(right)
        } else {
            0.0
        };
        let abs_peak = l.abs().max(r.abs());
        if abs_peak > self.sample_peak_abs {
            self.sample_peak_abs = abs_peak;
        }
        self.rms_sum_sq += 0.5 * (l * l + r * r);
        self.true_peak.push_frame(l, r);

        let kl = self.k_filter_l.process(l);
        let kr = self.k_filter_r.process(r);
        let k_power = kl * kl + kr * kr;
        self.k_weighted_sum_sq += k_power;
        self.window_sum_sq += k_power;
        self.window_frames += 1;
        if self.window_frames >= self.window_target_frames {
            let mean_power = self.window_sum_sq / (self.window_frames as f64);
            let win_lufs = k_power_to_lufs(mean_power);
            if win_lufs > self.max_window_lufs {
                self.max_window_lufs = win_lufs;
            }
            self.window_sum_sq = 0.0;
            self.window_frames = 0;
        }
        self.frame_count += 1;
    }

    pub fn process_block(&mut self, left: &[f32], right: &[f32]) {
        let frames = left.len().min(right.len());
        for idx in 0..frames {
            self.process_frame(left[idx], right[idx]);
        }
    }

    pub fn snapshot(&self) -> DynamicsHeadroomSnapshot {
        if self.frame_count == 0 {
            return DynamicsHeadroomSnapshot::silent();
        }
        let sample_peak_dbfs = linear_to_dbfs(self.sample_peak_abs);
        let true_peak_dbtp = linear_to_dbfs(self.true_peak.peak_abs());
        let rms = (self.rms_sum_sq / (self.frame_count as f64)).sqrt();
        let rms_dbfs = linear_to_dbfs(rms);
        let crest_factor_db = if rms_dbfs <= SILENCE_DBFS + 1.0e-6 {
            0.0
        } else {
            (sample_peak_dbfs - rms_dbfs).max(0.0)
        };
        let integrated_lufs = k_power_to_lufs(self.k_weighted_sum_sq / (self.frame_count as f64));
        let partial_window_lufs = if self.window_frames > 0 {
            k_power_to_lufs(self.window_sum_sq / (self.window_frames as f64))
        } else {
            SILENCE_DBFS
        };
        let max_short_term_lufs = self
            .max_window_lufs
            .max(partial_window_lufs)
            .max(integrated_lufs);

        DynamicsHeadroomSnapshot {
            sample_peak_dbfs,
            true_peak_dbtp,
            rms_dbfs,
            crest_factor_db,
            integrated_lufs,
            max_short_term_lufs,
            frame_count: self.frame_count,
        }
    }
}

fn k_power_to_lufs(mean_sum_power: f64) -> f64 {
    if !mean_sum_power.is_finite() || mean_sum_power <= 1.0e-12 {
        return SILENCE_DBFS;
    }
    (-0.691 + 10.0 * mean_sum_power.log10()).max(SILENCE_DBFS)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarshnessSnapshot {
    pub harsh_band_dbfs: f64,
    pub broadband_dbfs: f64,
    pub harshness_ratio_db: f64,
    pub peak_harsh_hz: f64,
    pub harshness_score: f64,
    pub is_harsh: bool,
    pub frame_count: u64,
}

impl HarshnessSnapshot {
    pub const fn silent() -> Self {
        Self {
            harsh_band_dbfs: SILENCE_DBFS,
            broadband_dbfs: SILENCE_DBFS,
            harshness_ratio_db: -60.0,
            peak_harsh_hz: 3_150.0,
            harshness_score: 0.0,
            is_harsh: false,
            frame_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HarshnessAnalyzer {
    hpf_a: BiquadFilter,
    hpf_b: BiquadFilter,
    lpf_a: BiquadFilter,
    lpf_b: BiquadFilter,
    harsh_sum_sq: f64,
    broadband_sum_sq: f64,
    ratio_threshold_db: f64,
    frame_count: u64,
}

impl HarshnessAnalyzer {
    pub fn new(sample_rate: SampleRate, ratio_threshold_db: f64) -> Self {
        let sr = f64::from(sample_rate.get());
        Self {
            hpf_a: BiquadFilter::butterworth_highpass(HARSHNESS_LOW_CUTOFF_HZ, sr),
            hpf_b: BiquadFilter::butterworth_highpass(HARSHNESS_LOW_CUTOFF_HZ, sr),
            lpf_a: BiquadFilter::butterworth_lowpass(HARSHNESS_HIGH_CUTOFF_HZ, sr),
            lpf_b: BiquadFilter::butterworth_lowpass(HARSHNESS_HIGH_CUTOFF_HZ, sr),
            harsh_sum_sq: 0.0,
            broadband_sum_sq: 0.0,
            ratio_threshold_db,
            frame_count: 0,
        }
    }

    pub fn reset(&mut self) {
        self.hpf_a.reset();
        self.hpf_b.reset();
        self.lpf_a.reset();
        self.lpf_b.reset();
        self.harsh_sum_sq = 0.0;
        self.broadband_sum_sq = 0.0;
        self.frame_count = 0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) {
        let l = if left.is_finite() {
            f64::from(left)
        } else {
            0.0
        };
        let r = if right.is_finite() {
            f64::from(right)
        } else {
            0.0
        };
        let mono = 0.5 * (l + r);
        self.broadband_sum_sq += mono * mono;
        let hp = self.hpf_b.process(self.hpf_a.process(mono));
        let bp = self.lpf_b.process(self.lpf_a.process(hp));
        self.harsh_sum_sq += bp * bp;
        self.frame_count += 1;
    }

    pub fn process_block(&mut self, left: &[f32], right: &[f32]) {
        let frames = left.len().min(right.len());
        for idx in 0..frames {
            self.process_frame(left[idx], right[idx]);
        }
    }

    pub fn snapshot(&self, peak_harsh_hz: f64) -> HarshnessSnapshot {
        if self.frame_count == 0 {
            return HarshnessSnapshot::silent();
        }
        let inv = 1.0 / (self.frame_count as f64);
        let harsh_rms = (self.harsh_sum_sq * inv).sqrt();
        let broad_rms = (self.broadband_sum_sq * inv).sqrt();
        let harsh_band_dbfs = linear_to_dbfs(harsh_rms);
        let broadband_dbfs = linear_to_dbfs(broad_rms);
        let harshness_ratio_db = if broadband_dbfs <= SILENCE_DBFS + 1.0e-6 {
            -60.0
        } else {
            harsh_band_dbfs - broadband_dbfs
        };
        let excess_db = (harshness_ratio_db - self.ratio_threshold_db).max(0.0);
        let is_harsh = harsh_band_dbfs > DEFAULT_HARSHNESS_MIN_LEVEL_DBFS && excess_db > 0.0;
        let headroom_span_db = (-self.ratio_threshold_db).max(1.0);
        let harshness_score = if harsh_band_dbfs <= DEFAULT_HARSHNESS_MIN_LEVEL_DBFS {
            0.0
        } else {
            (excess_db / headroom_span_db).clamp(0.0, 1.0)
        };
        HarshnessSnapshot {
            harsh_band_dbfs,
            broadband_dbfs,
            harshness_ratio_db,
            peak_harsh_hz: peak_harsh_hz.clamp(HARSHNESS_LOW_CUTOFF_HZ, HARSHNESS_HIGH_CUTOFF_HZ),
            harshness_score,
            is_harsh,
            frame_count: self.frame_count,
        }
    }
}
