use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use unbound_daw_core::timebase::SampleRate;

pub const SILENCE_DBFS: f64 = -144.0;

const LOW_CROSSOVER_HZ: f64 = 200.0;
const HIGH_CROSSOVER_HZ: f64 = 4000.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BandEnergies {
    pub low_dbfs: f64,
    pub mid_dbfs: f64,
    pub high_dbfs: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AcousticReport {
    pub frame_count: usize,
    pub peak_abs: f64,
    pub peak_dbfs: f64,
    pub rms_abs: f64,
    pub rms_dbfs: f64,
    pub dc_offset_l: f64,
    pub dc_offset_r: f64,
    pub clip_sample_count: u64,
    pub nan_inf_count: u64,
    pub band_energies: BandEnergies,
    pub approx_lufs: f64,
    pub max_step_delta: f64,
}

pub fn linear_to_dbfs(amplitude: f64) -> f64 {
    if !amplitude.is_finite() || amplitude <= 0.0 {
        return SILENCE_DBFS;
    }
    let db = 20.0 * amplitude.log10();
    db.max(SILENCE_DBFS)
}

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn new(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * out + self.z2;
        self.z2 = self.b2 * input - self.a2 * out;
        out
    }

    fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let k = (PI * clamped / sample_rate_hz).tan();
        let k2 = k * k;
        let sqrt2 = std::f64::consts::SQRT_2;
        let a0 = 1.0 + sqrt2 * k + k2;
        Self::new(k2, 2.0 * k2, k2, a0, 2.0 * (k2 - 1.0), 1.0 - sqrt2 * k + k2)
    }

    fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let k = (PI * clamped / sample_rate_hz).tan();
        let k2 = k * k;
        let sqrt2 = std::f64::consts::SQRT_2;
        let a0 = 1.0 + sqrt2 * k + k2;
        Self::new(1.0, -2.0, 1.0, a0, 2.0 * (k2 - 1.0), 1.0 - sqrt2 * k + k2)
    }

    fn high_shelf_bs1770(sample_rate_hz: f64) -> Self {
        let db_gain = 3.999_843_853_973_347;
        let f0 = 1_681.974_450_955_533_f64.min(sample_rate_hz * 0.45);
        let q = 0.707_175_236_955_419_6;
        let k = (PI * f0 / sample_rate_hz).tan();
        let vh = 10.0_f64.powf(db_gain / 20.0);
        let vb = vh.powf(0.499_666_774_154_541_6);
        let k2 = k * k;
        let a0 = 1.0 + k / q + k2;
        let b0 = vh + vb * k / q + k2;
        let b1 = 2.0 * (k2 - vh);
        let b2 = vh - vb * k / q + k2;
        let a1 = 2.0 * (k2 - 1.0);
        let a2 = 1.0 - k / q + k2;
        Self::new(b0, b1, b2, a0, a1, a2)
    }

    fn rlb_highpass_bs1770(sample_rate_hz: f64) -> Self {
        let f0 = 38.135_470_876_024_44_f64.min(sample_rate_hz * 0.45);
        let q = 0.500_327_037_323_877_3;
        let k = (PI * f0 / sample_rate_hz).tan();
        let k2 = k * k;
        let a0 = 1.0 + k / q + k2;
        let a1 = 2.0 * (k2 - 1.0);
        let a2 = 1.0 - k / q + k2;
        Self::new(1.0, -2.0, 1.0, a0, a1, a2)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThreeBandCrossover {
    low_stage_a: Biquad,
    low_stage_b: Biquad,
    mid_hp: Biquad,
    mid_lp: Biquad,
    high_stage_a: Biquad,
    high_stage_b: Biquad,
}

impl ThreeBandCrossover {
    pub fn new(sample_rate: SampleRate) -> Self {
        let sr = f64::from(sample_rate.get());
        Self {
            low_stage_a: Biquad::butterworth_lowpass(LOW_CROSSOVER_HZ, sr),
            low_stage_b: Biquad::butterworth_lowpass(LOW_CROSSOVER_HZ, sr),
            mid_hp: Biquad::butterworth_highpass(LOW_CROSSOVER_HZ, sr),
            mid_lp: Biquad::butterworth_lowpass(HIGH_CROSSOVER_HZ, sr),
            high_stage_a: Biquad::butterworth_highpass(HIGH_CROSSOVER_HZ, sr),
            high_stage_b: Biquad::butterworth_highpass(HIGH_CROSSOVER_HZ, sr),
        }
    }

    pub fn process_mono(&mut self, sample: f64) -> (f64, f64, f64) {
        let low = self.low_stage_b.process(self.low_stage_a.process(sample));
        let mid = self.mid_lp.process(self.mid_hp.process(sample));
        let high = self.high_stage_b.process(self.high_stage_a.process(sample));
        (low, mid, high)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct KWeightingFilter {
    shelf: Biquad,
    highpass: Biquad,
}

impl KWeightingFilter {
    pub fn new(sample_rate: SampleRate) -> Self {
        let sr = f64::from(sample_rate.get());
        Self {
            shelf: Biquad::high_shelf_bs1770(sr),
            highpass: Biquad::rlb_highpass_bs1770(sr),
        }
    }

    pub fn process(&mut self, sample: f64) -> f64 {
        self.highpass.process(self.shelf.process(sample))
    }
}

pub fn analyze_interleaved_stereo(samples: &[f32], sample_rate: SampleRate) -> AcousticReport {
    let frame_count = samples.len() / 2;
    let mut left = Vec::with_capacity(frame_count);
    let mut right = Vec::with_capacity(frame_count);
    for &[l, r] in samples.as_chunks::<2>().0 {
        left.push(l);
        right.push(r);
    }
    analyze_stereo_slices(&left, &right, sample_rate)
}

pub fn analyze_stereo_slices(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> AcousticReport {
    let frame_count = left.len().min(right.len());
    if frame_count == 0 {
        return AcousticReport {
            frame_count: 0,
            peak_abs: 0.0,
            peak_dbfs: SILENCE_DBFS,
            rms_abs: 0.0,
            rms_dbfs: SILENCE_DBFS,
            dc_offset_l: 0.0,
            dc_offset_r: 0.0,
            clip_sample_count: 0,
            nan_inf_count: 0,
            band_energies: BandEnergies {
                low_dbfs: SILENCE_DBFS,
                mid_dbfs: SILENCE_DBFS,
                high_dbfs: SILENCE_DBFS,
            },
            approx_lufs: SILENCE_DBFS,
            max_step_delta: 0.0,
        };
    }

    let mut peak_abs = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut sum_l = 0.0_f64;
    let mut sum_r = 0.0_f64;
    let mut finite_l = 0_u64;
    let mut finite_r = 0_u64;
    let mut clip_sample_count = 0_u64;
    let mut nan_inf_count = 0_u64;
    let mut max_step_delta = 0.0_f64;

    let mut prev_l: Option<f64> = None;
    let mut prev_r: Option<f64> = None;

    let mut crossover = ThreeBandCrossover::new(sample_rate);
    let mut low_sq = 0.0_f64;
    let mut mid_sq = 0.0_f64;
    let mut high_sq = 0.0_f64;

    let mut kw_l = KWeightingFilter::new(sample_rate);
    let mut kw_r = KWeightingFilter::new(sample_rate);
    let mut kw_sq_l = 0.0_f64;
    let mut kw_sq_r = 0.0_f64;

    for i in 0..frame_count {
        let raw_l = f64::from(left[i]);
        let raw_r = f64::from(right[i]);

        let clean_l = if raw_l.is_finite() {
            let abs_l = raw_l.abs();
            if abs_l > peak_abs {
                peak_abs = abs_l;
            }
            if abs_l >= 1.0 {
                clip_sample_count += 1;
            }
            sum_sq += raw_l * raw_l;
            sum_l += raw_l;
            finite_l += 1;
            if let Some(prev) = prev_l {
                let delta = (raw_l - prev).abs();
                if delta > max_step_delta {
                    max_step_delta = delta;
                }
            }
            prev_l = Some(raw_l);
            raw_l
        } else {
            nan_inf_count += 1;
            prev_l = None;
            0.0
        };

        let clean_r = if raw_r.is_finite() {
            let abs_r = raw_r.abs();
            if abs_r > peak_abs {
                peak_abs = abs_r;
            }
            if abs_r >= 1.0 {
                clip_sample_count += 1;
            }
            sum_sq += raw_r * raw_r;
            sum_r += raw_r;
            finite_r += 1;
            if let Some(prev) = prev_r {
                let delta = (raw_r - prev).abs();
                if delta > max_step_delta {
                    max_step_delta = delta;
                }
            }
            prev_r = Some(raw_r);
            raw_r
        } else {
            nan_inf_count += 1;
            prev_r = None;
            0.0
        };

        let mono = 0.5 * (clean_l + clean_r);
        let (low, mid, high) = crossover.process_mono(mono);
        low_sq += low * low;
        mid_sq += mid * mid;
        high_sq += high * high;

        let filtered_l = kw_l.process(clean_l);
        let filtered_r = kw_r.process(clean_r);
        kw_sq_l += filtered_l * filtered_l;
        kw_sq_r += filtered_r * filtered_r;
    }

    let finite_samples = finite_l + finite_r;
    let rms_abs = if finite_samples > 0 {
        (sum_sq / (finite_samples as f64)).sqrt()
    } else {
        0.0
    };
    let dc_offset_l = if finite_l > 0 {
        sum_l / (finite_l as f64)
    } else {
        0.0
    };
    let dc_offset_r = if finite_r > 0 {
        sum_r / (finite_r as f64)
    } else {
        0.0
    };

    let frames_f64 = frame_count as f64;
    let low_rms = (low_sq / frames_f64).sqrt();
    let mid_rms = (mid_sq / frames_f64).sqrt();
    let high_rms = (high_sq / frames_f64).sqrt();

    let mean_kw_power = (kw_sq_l + kw_sq_r) / frames_f64;
    let approx_lufs = if mean_kw_power > 0.0 && mean_kw_power.is_finite() {
        (-0.691 + 10.0 * mean_kw_power.log10()).max(SILENCE_DBFS)
    } else {
        SILENCE_DBFS
    };

    AcousticReport {
        frame_count,
        peak_abs,
        peak_dbfs: linear_to_dbfs(peak_abs),
        rms_abs,
        rms_dbfs: linear_to_dbfs(rms_abs),
        dc_offset_l,
        dc_offset_r,
        clip_sample_count,
        nan_inf_count,
        band_energies: BandEnergies {
            low_dbfs: linear_to_dbfs(low_rms),
            mid_dbfs: linear_to_dbfs(mid_rms),
            high_dbfs: linear_to_dbfs(high_rms),
        },
        approx_lufs,
        max_step_delta,
    }
}
