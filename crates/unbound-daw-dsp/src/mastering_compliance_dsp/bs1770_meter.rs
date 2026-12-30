use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::smoother::flush_denormal;

use super::true_peak_4x::{OversampledTruePeakDetector, linear_peak_to_dbtp};
use super::{ComplianceDspError, validate_stereo_input};

pub const SILENCE_FLOOR_LUFS: f64 = -120.0;
const BS1770_OFFSET_DB: f64 = -0.691;
const ABSOLUTE_GATE_LUFS: f64 = -70.0;
const INTEGRATED_RELATIVE_GATE_LU: f64 = -10.0;
const LRA_RELATIVE_GATE_LU: f64 = -20.0;

const STAGE1_DB_GAIN: f64 = 3.999_843_853_973_347;
const STAGE1_F0_HZ: f64 = 1_681.974_450_955_533;
const STAGE1_Q: f64 = 0.707_175_236_955_419_6;
const STAGE1_VB_EXP: f64 = 0.499_666_774_154_541_6;

const STAGE2_F0_HZ: f64 = 38.135_470_876_024_44;
const STAGE2_Q: f64 = 0.500_327_037_323_877_3;

const MOMENTARY_HOPS: usize = 4;
const SHORT_TERM_HOPS: usize = 30;
const HISTOGRAM_BINS: usize = 1000;
const HISTOGRAM_MIN_LUFS: f64 = -70.0;
const HISTOGRAM_STEP_LU: f64 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bs1770Measurement {
    pub integrated_lufs: f64,
    pub momentary_max_lufs: f64,
    pub short_term_max_lufs: f64,
    pub lra_lu: f64,
    pub true_peak_dbtp: f64,
    pub plr_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn from_unnormalized(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        let inv_a0 = if a0.is_finite() && a0.abs() > 1e-18 {
            1.0 / a0
        } else {
            1.0
        };
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    fn stage1_high_shelf(sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let f0 = STAGE1_F0_HZ.min(sr * 0.45);
        let k = (PI * f0 / sr).tan();
        let vh = 10.0_f64.powf(STAGE1_DB_GAIN / 20.0);
        let vb = vh.powf(STAGE1_VB_EXP);
        let k2 = k * k;
        let a0 = 1.0 + k / STAGE1_Q + k2;
        let b0 = vh + vb * k / STAGE1_Q + k2;
        let b1 = 2.0 * (k2 - vh);
        let b2 = vh - vb * k / STAGE1_Q + k2;
        let a1 = 2.0 * (k2 - 1.0);
        let a2 = 1.0 - k / STAGE1_Q + k2;
        Self::from_unnormalized(b0, b1, b2, a0, a1, a2)
    }

    fn stage2_rlb_highpass(sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let f0 = STAGE2_F0_HZ.min(sr * 0.45);
        let k = (PI * f0 / sr).tan();
        let k2 = k * k;
        let a0 = 1.0 + k / STAGE2_Q + k2;
        let a1 = 2.0 * (k2 - 1.0);
        let a2 = 1.0 - k / STAGE2_Q + k2;
        Self::from_unnormalized(1.0, -2.0, 1.0, a0, a1, a2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadState {
    const fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let x = if input.is_finite() {
            flush_denormal(input)
        } else {
            0.0
        };
        let out = flush_denormal(self.coeffs.b0 * x + self.z1);
        let next_z1 = flush_denormal(self.coeffs.b1 * x - self.coeffs.a1 * out + self.z2);
        let next_z2 = flush_denormal(self.coeffs.b2 * x - self.coeffs.a2 * out);
        self.z1 = if next_z1.is_finite() { next_z1 } else { 0.0 };
        self.z2 = if next_z2.is_finite() { next_z2 } else { 0.0 };
        if out.is_finite() { out } else { 0.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct StereoKWeighting {
    stage1_l: BiquadState,
    stage2_l: BiquadState,
    stage1_r: BiquadState,
    stage2_r: BiquadState,
}

impl StereoKWeighting {
    fn new(sample_rate_hz: f64) -> Self {
        let c1 = BiquadCoeffs::stage1_high_shelf(sample_rate_hz);
        let c2 = BiquadCoeffs::stage2_rlb_highpass(sample_rate_hz);
        Self {
            stage1_l: BiquadState::new(c1),
            stage2_l: BiquadState::new(c2),
            stage1_r: BiquadState::new(c1),
            stage2_r: BiquadState::new(c2),
        }
    }

    fn reset(&mut self) {
        self.stage1_l.reset();
        self.stage2_l.reset();
        self.stage1_r.reset();
        self.stage2_r.reset();
    }

    #[inline]
    fn process(&mut self, left: f64, right: f64) -> (f64, f64) {
        let l1 = self.stage1_l.process(left);
        let r1 = self.stage1_r.process(right);
        (self.stage2_l.process(l1), self.stage2_r.process(r1))
    }
}

pub(crate) fn energy_to_lufs(energy: f64) -> f64 {
    if !energy.is_finite() || energy <= 1e-12 {
        SILENCE_FLOOR_LUFS
    } else {
        (BS1770_OFFSET_DB + 10.0 * energy.log10()).max(SILENCE_FLOOR_LUFS)
    }
}

fn lufs_to_bin(lufs: f64) -> Option<usize> {
    if !lufs.is_finite() || lufs < ABSOLUTE_GATE_LUFS {
        return None;
    }
    let idx = ((lufs - HISTOGRAM_MIN_LUFS) / HISTOGRAM_STEP_LU).floor() as isize;
    if idx < 0 {
        return None;
    }
    Some((idx as usize).min(HISTOGRAM_BINS - 1))
}

fn bin_lower_lufs(bin: usize) -> f64 {
    HISTOGRAM_MIN_LUFS + (bin as f64) * HISTOGRAM_STEP_LU
}

fn bin_center_lufs(bin: usize) -> f64 {
    HISTOGRAM_MIN_LUFS + ((bin as f64) + 0.5) * HISTOGRAM_STEP_LU
}

#[derive(Debug, Clone)]
pub struct Bs1770Meter {
    hop_frames: usize,
    k_filter: StereoKWeighting,
    true_peak: OversampledTruePeakDetector,
    hop_accum_energy: f64,
    hop_sample_count: usize,
    total_energy_sum: f64,
    total_sample_count: u64,
    hop_ring: [f64; SHORT_TERM_HOPS],
    hop_ring_pos: usize,
    completed_hops: u64,
    momentary_lufs: f64,
    momentary_max_lufs: f64,
    short_term_lufs: f64,
    short_term_max_lufs: f64,
    max_true_peak_linear: f64,
    integrated_counts: [u64; HISTOGRAM_BINS],
    integrated_energies: [f64; HISTOGRAM_BINS],
    lra_counts: [u64; HISTOGRAM_BINS],
    lra_energies: [f64; HISTOGRAM_BINS],
}

impl Bs1770Meter {
    pub fn new(sample_rate_hz: u32) -> Self {
        let sr = f64::from(sample_rate_hz.max(8_000));
        let hop_frames = (sr * 0.1).round().max(1.0) as usize;
        Self {
            hop_frames,
            k_filter: StereoKWeighting::new(sr),
            true_peak: OversampledTruePeakDetector::new(),
            hop_accum_energy: 0.0,
            hop_sample_count: 0,
            total_energy_sum: 0.0,
            total_sample_count: 0,
            hop_ring: [0.0; SHORT_TERM_HOPS],
            hop_ring_pos: 0,
            completed_hops: 0,
            momentary_lufs: SILENCE_FLOOR_LUFS,
            momentary_max_lufs: SILENCE_FLOOR_LUFS,
            short_term_lufs: SILENCE_FLOOR_LUFS,
            short_term_max_lufs: SILENCE_FLOOR_LUFS,
            max_true_peak_linear: 0.0,
            integrated_counts: [0; HISTOGRAM_BINS],
            integrated_energies: [0.0; HISTOGRAM_BINS],
            lra_counts: [0; HISTOGRAM_BINS],
            lra_energies: [0.0; HISTOGRAM_BINS],
        }
    }

    pub fn reset(&mut self) {
        self.k_filter.reset();
        self.true_peak.reset();
        self.hop_accum_energy = 0.0;
        self.hop_sample_count = 0;
        self.total_energy_sum = 0.0;
        self.total_sample_count = 0;
        self.hop_ring.fill(0.0);
        self.hop_ring_pos = 0;
        self.completed_hops = 0;
        self.momentary_lufs = SILENCE_FLOOR_LUFS;
        self.momentary_max_lufs = SILENCE_FLOOR_LUFS;
        self.short_term_lufs = SILENCE_FLOOR_LUFS;
        self.short_term_max_lufs = SILENCE_FLOOR_LUFS;
        self.max_true_peak_linear = 0.0;
        self.integrated_counts.fill(0);
        self.integrated_energies.fill(0.0);
        self.lra_counts.fill(0);
        self.lra_energies.fill(0.0);
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) {
        let tp = self.true_peak.process_frame(left, right);
        if tp > self.max_true_peak_linear {
            self.max_true_peak_linear = tp;
        }
        let (kl, kr) = self.k_filter.process(left, right);
        let energy = flush_denormal(kl * kl + kr * kr);
        self.hop_accum_energy += energy;
        self.hop_sample_count += 1;
        self.total_energy_sum += energy;
        self.total_sample_count += 1;

        if self.hop_sample_count >= self.hop_frames {
            let hop_mean = self.hop_accum_energy / (self.hop_sample_count as f64);
            self.hop_accum_energy = 0.0;
            self.hop_sample_count = 0;

            self.hop_ring[self.hop_ring_pos] = hop_mean;
            self.hop_ring_pos = (self.hop_ring_pos + 1) % SHORT_TERM_HOPS;
            self.completed_hops += 1;

            if self.completed_hops >= MOMENTARY_HOPS as u64 {
                let mut sum_m = 0.0;
                for offset in 1..=MOMENTARY_HOPS {
                    let idx = (self.hop_ring_pos + SHORT_TERM_HOPS - offset) % SHORT_TERM_HOPS;
                    sum_m += self.hop_ring[idx];
                }
                let mean_m = sum_m / (MOMENTARY_HOPS as f64);
                let lufs_m = energy_to_lufs(mean_m);
                self.momentary_lufs = lufs_m;
                if lufs_m > self.momentary_max_lufs {
                    self.momentary_max_lufs = lufs_m;
                }
                if let Some(bin) = lufs_to_bin(lufs_m) {
                    self.integrated_counts[bin] += 1;
                    self.integrated_energies[bin] += mean_m;
                }
            }

            if self.completed_hops >= SHORT_TERM_HOPS as u64 {
                let mut sum_s = 0.0;
                for &val in &self.hop_ring {
                    sum_s += val;
                }
                let mean_s = sum_s / (SHORT_TERM_HOPS as f64);
                let lufs_s = energy_to_lufs(mean_s);
                self.short_term_lufs = lufs_s;
                if lufs_s > self.short_term_max_lufs {
                    self.short_term_max_lufs = lufs_s;
                }
                if let Some(bin) = lufs_to_bin(lufs_s) {
                    self.lra_counts[bin] += 1;
                    self.lra_energies[bin] += mean_s;
                }
            }
        }
    }

    pub const fn momentary_lufs(&self) -> f64 {
        self.momentary_lufs
    }

    pub const fn short_term_lufs(&self) -> f64 {
        self.short_term_lufs
    }

    pub fn true_peak_dbtp(&self) -> f64 {
        linear_peak_to_dbtp(self.max_true_peak_linear)
    }

    pub fn integrated_lufs(&self) -> f64 {
        let mut total_count = 0_u64;
        let mut total_energy = 0.0_f64;
        for bin in 0..HISTOGRAM_BINS {
            total_count += self.integrated_counts[bin];
            total_energy += self.integrated_energies[bin];
        }
        if total_count == 0 {
            if self.total_sample_count > 0 && self.completed_hops < MOMENTARY_HOPS as u64 {
                let fallback =
                    energy_to_lufs(self.total_energy_sum / (self.total_sample_count as f64));
                return if fallback >= ABSOLUTE_GATE_LUFS {
                    fallback
                } else {
                    SILENCE_FLOOR_LUFS
                };
            }
            return SILENCE_FLOOR_LUFS;
        }
        let ungated_lufs = energy_to_lufs(total_energy / (total_count as f64));
        let rel_threshold = ungated_lufs + INTEGRATED_RELATIVE_GATE_LU;

        let mut gated_count = 0_u64;
        let mut gated_energy = 0.0_f64;
        for bin in 0..HISTOGRAM_BINS {
            if self.integrated_counts[bin] > 0 && bin_center_lufs(bin) >= rel_threshold {
                gated_count += self.integrated_counts[bin];
                gated_energy += self.integrated_energies[bin];
            }
        }
        if gated_count == 0 {
            SILENCE_FLOOR_LUFS
        } else {
            energy_to_lufs(gated_energy / (gated_count as f64))
        }
    }

    pub fn lra_lu(&self) -> f64 {
        let mut total_count = 0_u64;
        let mut total_energy = 0.0_f64;
        for bin in 0..HISTOGRAM_BINS {
            total_count += self.lra_counts[bin];
            total_energy += self.lra_energies[bin];
        }
        if total_count < 2 {
            return 0.0;
        }
        let ungated_lufs = energy_to_lufs(total_energy / (total_count as f64));
        let rel_threshold = ungated_lufs + LRA_RELATIVE_GATE_LU;

        let mut gated_total = 0_u64;
        for (bin, &count) in self.lra_counts.iter().enumerate() {
            if count > 0 && bin_center_lufs(bin) >= rel_threshold {
                gated_total += count;
            }
        }
        if gated_total < 2 {
            return 0.0;
        }

        let target_low = ((gated_total as f64) * 0.10).ceil().max(1.0) as u64;
        let target_high = ((gated_total as f64) * 0.95).ceil().max(1.0) as u64;
        let mut acc = 0_u64;
        let mut low_lufs = SILENCE_FLOOR_LUFS;
        let mut high_lufs = SILENCE_FLOOR_LUFS;
        let mut low_found = false;
        let mut high_found = false;

        for (bin, &count) in self.lra_counts.iter().enumerate() {
            if count == 0 || bin_center_lufs(bin) < rel_threshold {
                continue;
            }
            acc += count;
            if !low_found && acc >= target_low {
                low_lufs = bin_lower_lufs(bin);
                low_found = true;
            }
            if !high_found && acc >= target_high {
                high_lufs = bin_lower_lufs(bin);
                high_found = true;
                break;
            }
        }
        if low_found && high_found {
            (high_lufs - low_lufs).max(0.0)
        } else {
            0.0
        }
    }

    pub fn measurement(&self) -> Bs1770Measurement {
        let integrated = self.integrated_lufs();
        let true_peak = self.true_peak_dbtp();
        let plr = if integrated > SILENCE_FLOOR_LUFS + 1.0 && true_peak > -119.0 {
            (true_peak - integrated).max(0.0)
        } else {
            0.0
        };
        let momentary_max = if self.momentary_max_lufs > SILENCE_FLOOR_LUFS {
            self.momentary_max_lufs
        } else {
            integrated
        };
        let short_term_max = if self.short_term_max_lufs > SILENCE_FLOOR_LUFS {
            self.short_term_max_lufs
        } else {
            momentary_max
        };
        Bs1770Measurement {
            integrated_lufs: integrated,
            momentary_max_lufs: momentary_max,
            short_term_max_lufs: short_term_max,
            lra_lu: self.lra_lu(),
            true_peak_dbtp: true_peak,
            plr_db: plr,
        }
    }
}

pub fn measure_bs1770_4(
    left: &[f64],
    right: &[f64],
    sample_rate_hz: u32,
) -> Result<Bs1770Measurement, ComplianceDspError> {
    validate_stereo_input(left, right, sample_rate_hz)?;
    let mut meter = Bs1770Meter::new(sample_rate_hz);
    for (&l, &r) in left.iter().zip(right.iter()) {
        meter.process_frame(l, r);
    }
    Ok(meter.measurement())
}
