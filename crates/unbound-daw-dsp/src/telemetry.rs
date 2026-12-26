use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use unbound_daw_core::timebase::SampleRate;

pub const SILENCE_DBFS: f64 = -144.0;

const LOW_CROSSOVER_HZ: f64 = 200.0;
const HIGH_CROSSOVER_HZ: f64 = 4000.0;

const SUB_BASS_CUTOFF_HZ: f64 = 60.0;
const BASS_CUTOFF_HZ: f64 = 250.0;
const LOW_MID_CUTOFF_HZ: f64 = 1_000.0;
const HIGH_MID_CUTOFF_HZ: f64 = 4_000.0;
const PRESENCE_CUTOFF_HZ: f64 = 8_000.0;

const TRUE_PEAK_PHASES: usize = 4;
const TRUE_PEAK_TAPS_PER_PHASE: usize = 12;
const TRUE_PEAK_PROTO_LEN: usize = TRUE_PEAK_PHASES * TRUE_PEAK_TAPS_PER_PHASE;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BandEnergies {
    pub low_dbfs: f64,
    pub mid_dbfs: f64,
    pub high_dbfs: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpectralBandProfile {
    pub sub_bass_dbfs: f64,
    pub bass_dbfs: f64,
    pub low_mid_dbfs: f64,
    pub high_mid_dbfs: f64,
    pub presence_dbfs: f64,
    pub brilliance_dbfs: f64,
}

impl SpectralBandProfile {
    pub const fn silence() -> Self {
        Self {
            sub_bass_dbfs: SILENCE_DBFS,
            bass_dbfs: SILENCE_DBFS,
            low_mid_dbfs: SILENCE_DBFS,
            high_mid_dbfs: SILENCE_DBFS,
            presence_dbfs: SILENCE_DBFS,
            brilliance_dbfs: SILENCE_DBFS,
        }
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DetailedAcousticReport {
    pub core: AcousticReport,
    pub integrated_lufs: f64,
    pub lufs_gated: bool,
    pub true_peak_abs: f64,
    pub true_peak_dbtp: f64,
    pub spectral_bands: SpectralBandProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AcousticGatePolicy {
    pub min_rms_dbfs: f64,
    pub max_true_peak_dbtp: f64,
    pub max_dc_offset: f64,
    pub max_clip_samples: u64,
    pub max_nan_inf: u64,
    pub max_step_delta: Option<f64>,
}

impl AcousticGatePolicy {
    pub const fn clean_mix() -> Self {
        Self {
            min_rms_dbfs: -60.0,
            max_true_peak_dbtp: -0.05,
            max_dc_offset: 0.005,
            max_clip_samples: 0,
            max_nan_inf: 0,
            max_step_delta: None,
        }
    }

    pub const fn saturated_creative() -> Self {
        Self {
            min_rms_dbfs: -60.0,
            max_true_peak_dbtp: 0.5,
            max_dc_offset: 0.01,
            max_clip_samples: 64,
            max_nan_inf: 0,
            max_step_delta: None,
        }
    }

    pub fn evaluate(&self, report: &DetailedAcousticReport) -> AcousticGateResult {
        let core = &report.core;
        let mut violations = Vec::new();
        if core.frame_count == 0 {
            violations.push("empty audio buffer".to_owned());
        }
        if core.nan_inf_count > self.max_nan_inf {
            violations.push(format!(
                "nan_inf_count {} exceeds {}",
                core.nan_inf_count, self.max_nan_inf
            ));
        }
        if core.clip_sample_count > self.max_clip_samples {
            violations.push(format!(
                "clip_sample_count {} exceeds {}",
                core.clip_sample_count, self.max_clip_samples
            ));
        }
        if core.rms_dbfs < self.min_rms_dbfs {
            violations.push(format!(
                "rms_dbfs {:.2} below minimum {:.2}",
                core.rms_dbfs, self.min_rms_dbfs
            ));
        }
        if report.true_peak_dbtp > self.max_true_peak_dbtp {
            violations.push(format!(
                "true_peak_dbtp {:.2} exceeds {:.2}",
                report.true_peak_dbtp, self.max_true_peak_dbtp
            ));
        }
        if core.dc_offset_l.abs() > self.max_dc_offset {
            violations.push(format!(
                "dc_offset_l {:.5} exceeds {:.5}",
                core.dc_offset_l, self.max_dc_offset
            ));
        }
        if core.dc_offset_r.abs() > self.max_dc_offset {
            violations.push(format!(
                "dc_offset_r {:.5} exceeds {:.5}",
                core.dc_offset_r, self.max_dc_offset
            ));
        }
        if let Some(limit) = self.max_step_delta
            && core.max_step_delta > limit
        {
            violations.push(format!(
                "max_step_delta {:.5} exceeds {:.5}",
                core.max_step_delta, limit
            ));
        }
        AcousticGateResult {
            passed: violations.is_empty(),
            violations,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcousticGateResult {
    pub passed: bool,
    pub violations: Vec<String>,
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
pub struct SixBandCrossover {
    sub_lp_a: Biquad,
    sub_lp_b: Biquad,
    bass_hp: Biquad,
    bass_lp: Biquad,
    low_mid_hp: Biquad,
    low_mid_lp: Biquad,
    high_mid_hp: Biquad,
    high_mid_lp: Biquad,
    presence_hp: Biquad,
    presence_lp: Biquad,
    brilliance_hp_a: Biquad,
    brilliance_hp_b: Biquad,
}

impl SixBandCrossover {
    pub fn new(sample_rate: SampleRate) -> Self {
        let sr = f64::from(sample_rate.get());
        Self {
            sub_lp_a: Biquad::butterworth_lowpass(SUB_BASS_CUTOFF_HZ, sr),
            sub_lp_b: Biquad::butterworth_lowpass(SUB_BASS_CUTOFF_HZ, sr),
            bass_hp: Biquad::butterworth_highpass(SUB_BASS_CUTOFF_HZ, sr),
            bass_lp: Biquad::butterworth_lowpass(BASS_CUTOFF_HZ, sr),
            low_mid_hp: Biquad::butterworth_highpass(BASS_CUTOFF_HZ, sr),
            low_mid_lp: Biquad::butterworth_lowpass(LOW_MID_CUTOFF_HZ, sr),
            high_mid_hp: Biquad::butterworth_highpass(LOW_MID_CUTOFF_HZ, sr),
            high_mid_lp: Biquad::butterworth_lowpass(HIGH_MID_CUTOFF_HZ, sr),
            presence_hp: Biquad::butterworth_highpass(HIGH_MID_CUTOFF_HZ, sr),
            presence_lp: Biquad::butterworth_lowpass(PRESENCE_CUTOFF_HZ, sr),
            brilliance_hp_a: Biquad::butterworth_highpass(PRESENCE_CUTOFF_HZ, sr),
            brilliance_hp_b: Biquad::butterworth_highpass(PRESENCE_CUTOFF_HZ, sr),
        }
    }

    pub fn process_mono(&mut self, sample: f64) -> [f64; 6] {
        let sub = self.sub_lp_b.process(self.sub_lp_a.process(sample));
        let bass = self.bass_lp.process(self.bass_hp.process(sample));
        let low_mid = self.low_mid_lp.process(self.low_mid_hp.process(sample));
        let high_mid = self.high_mid_lp.process(self.high_mid_hp.process(sample));
        let presence = self.presence_lp.process(self.presence_hp.process(sample));
        let brilliance = self
            .brilliance_hp_b
            .process(self.brilliance_hp_a.process(sample));
        [sub, bass, low_mid, high_mid, presence, brilliance]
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

#[derive(Debug, Clone)]
struct TruePeakDetector {
    phases: [[f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES],
    history_l: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    history_r: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    write_idx: usize,
}

impl TruePeakDetector {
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
            let w = 0.42 - 0.5 * (2.0 * PI * (k as f64) / denom).cos()
                + 0.08 * (4.0 * PI * (k as f64) / denom).cos();
            *slot = sinc * w;
        }

        let mut phases = [[0.0_f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES];
        for p in 0..TRUE_PEAK_PHASES {
            let mut sum = 0.0;
            for j in 0..TRUE_PEAK_TAPS_PER_PHASE {
                let coeff = proto[p + j * TRUE_PEAK_PHASES];
                phases[p][j] = coeff;
                sum += coeff;
            }
            if sum.abs() > 1e-12 {
                for coeff in &mut phases[p] {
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

    fn process_frame(&mut self, left: f64, right: f64) -> f64 {
        self.history_l[self.write_idx] = left;
        self.history_r[self.write_idx] = right;

        let mut peak = left.abs().max(right.abs());
        for p in 0..TRUE_PEAK_PHASES {
            let mut acc_l = 0.0;
            let mut acc_r = 0.0;
            for j in 0..TRUE_PEAK_TAPS_PER_PHASE {
                let idx =
                    (self.write_idx + TRUE_PEAK_TAPS_PER_PHASE - j) % TRUE_PEAK_TAPS_PER_PHASE;
                let coeff = self.phases[p][j];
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
}

pub fn analyze_interleaved_stereo(samples: &[f32], sample_rate: SampleRate) -> AcousticReport {
    analyze_interleaved_stereo_detailed(samples, sample_rate).core
}

pub fn analyze_interleaved_stereo_detailed(
    samples: &[f32],
    sample_rate: SampleRate,
) -> DetailedAcousticReport {
    let frame_count = samples.len() / 2;
    let mut left = Vec::with_capacity(frame_count);
    let mut right = Vec::with_capacity(frame_count);
    for &[l, r] in samples.as_chunks::<2>().0 {
        left.push(l);
        right.push(r);
    }
    analyze_stereo_slices_detailed(&left, &right, sample_rate)
}

pub fn analyze_stereo_slices(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> AcousticReport {
    analyze_stereo_slices_detailed(left, right, sample_rate).core
}

pub fn analyze_stereo_slices_detailed(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> DetailedAcousticReport {
    let frame_count = left.len().min(right.len());
    if frame_count == 0 {
        return DetailedAcousticReport {
            core: AcousticReport {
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
            },
            integrated_lufs: SILENCE_DBFS,
            lufs_gated: false,
            true_peak_abs: 0.0,
            true_peak_dbtp: SILENCE_DBFS,
            spectral_bands: SpectralBandProfile::silence(),
        };
    }

    let mut peak_abs = 0.0_f64;
    let mut true_peak_abs = 0.0_f64;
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

    let mut six_band = SixBandCrossover::new(sample_rate);
    let mut six_sq = [0.0_f64; 6];

    let mut kw_l = KWeightingFilter::new(sample_rate);
    let mut kw_r = KWeightingFilter::new(sample_rate);
    let mut kw_prefix = Vec::with_capacity(frame_count + 1);
    kw_prefix.push(0.0_f64);

    let mut true_peak = TruePeakDetector::new();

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

        let tp = true_peak.process_frame(clean_l, clean_r);
        if tp > true_peak_abs {
            true_peak_abs = tp;
        }

        let mono = 0.5 * (clean_l + clean_r);
        let (low, mid, high) = crossover.process_mono(mono);
        low_sq += low * low;
        mid_sq += mid * mid;
        high_sq += high * high;

        let bands6 = six_band.process_mono(mono);
        for (acc, b) in six_sq.iter_mut().zip(bands6.iter()) {
            *acc += b * b;
        }

        let filtered_l = kw_l.process(clean_l);
        let filtered_r = kw_r.process(clean_r);
        let frame_kw_energy = filtered_l * filtered_l + filtered_r * filtered_r;
        let last_acc = kw_prefix[kw_prefix.len() - 1];
        kw_prefix.push(last_acc + frame_kw_energy);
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

    let spectral_bands = SpectralBandProfile {
        sub_bass_dbfs: linear_to_dbfs((six_sq[0] / frames_f64).sqrt()),
        bass_dbfs: linear_to_dbfs((six_sq[1] / frames_f64).sqrt()),
        low_mid_dbfs: linear_to_dbfs((six_sq[2] / frames_f64).sqrt()),
        high_mid_dbfs: linear_to_dbfs((six_sq[3] / frames_f64).sqrt()),
        presence_dbfs: linear_to_dbfs((six_sq[4] / frames_f64).sqrt()),
        brilliance_dbfs: linear_to_dbfs((six_sq[5] / frames_f64).sqrt()),
    };

    let (integrated_lufs, lufs_gated) =
        compute_bs1770_4_integrated_lufs(&kw_prefix, frame_count, sample_rate);

    DetailedAcousticReport {
        core: AcousticReport {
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
            approx_lufs: integrated_lufs,
            max_step_delta,
        },
        integrated_lufs,
        lufs_gated,
        true_peak_abs,
        true_peak_dbtp: linear_to_dbfs(true_peak_abs),
        spectral_bands,
    }
}

fn compute_bs1770_4_integrated_lufs(
    kw_prefix: &[f64],
    frame_count: usize,
    sample_rate: SampleRate,
) -> (f64, bool) {
    let sr = f64::from(sample_rate.get());
    let block_len = ((0.4 * sr).round() as usize).max(1);
    let hop_len = ((0.1 * sr).round() as usize).max(1);

    if frame_count < block_len {
        let mean_power = kw_prefix[frame_count] / (frame_count as f64);
        let lufs = if mean_power > 0.0 && mean_power.is_finite() {
            (-0.691 + 10.0 * mean_power.log10()).max(SILENCE_DBFS)
        } else {
            SILENCE_DBFS
        };
        return (lufs, false);
    }

    let mut block_powers = Vec::new();
    let mut start = 0usize;
    while start + block_len <= frame_count {
        let power = (kw_prefix[start + block_len] - kw_prefix[start]) / (block_len as f64);
        block_powers.push(power);
        start += hop_len;
    }

    let mut abs_sum = 0.0_f64;
    let mut abs_count = 0usize;
    for &p in &block_powers {
        if p > 0.0 && (-0.691 + 10.0 * p.log10()) > -70.0 {
            abs_sum += p;
            abs_count += 1;
        }
    }

    if abs_count == 0 {
        return (SILENCE_DBFS, true);
    }

    let abs_mean = abs_sum / (abs_count as f64);
    let rel_threshold_lufs = -0.691 + 10.0 * abs_mean.log10() - 10.0;

    let mut rel_sum = 0.0_f64;
    let mut rel_count = 0usize;
    for &p in &block_powers {
        if p > 0.0 {
            let l = -0.691 + 10.0 * p.log10();
            if l > -70.0 && l > rel_threshold_lufs {
                rel_sum += p;
                rel_count += 1;
            }
        }
    }

    if rel_count == 0 {
        return (SILENCE_DBFS, true);
    }

    let rel_mean = rel_sum / (rel_count as f64);
    let integrated = (-0.691 + 10.0 * rel_mean.log10()).max(SILENCE_DBFS);
    (integrated, true)
}
