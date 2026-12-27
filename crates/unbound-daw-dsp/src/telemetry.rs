use std::f64::consts::{PI, TAU};

pub use unbound_daw_core::acoustic::*;
use unbound_daw_core::timebase::SampleRate;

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

const FFT_SIZE: usize = 2048;
const FFT_HOP: usize = 1024;
const YIN_THRESHOLD: f64 = 0.15;
const YIN_MIN_HZ: f64 = 40.0;
const YIN_MAX_HZ: f64 = 2_000.0;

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
            sample_rate_hz: sample_rate.get(),
            integrated_lufs: SILENCE_DBFS,
            lufs_gated: false,
            true_peak_abs: 0.0,
            true_peak_dbtp: SILENCE_DBFS,
            clip_ratio: 0.0,
            spectral_bands: SpectralBandProfile::silence(),
            acoustic_features: None,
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

    let mut mono_signal = Vec::with_capacity(frame_count);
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
        mono_signal.push(mono);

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
    let clip_ratio = if finite_samples > 0 {
        (clip_sample_count as f64) / (finite_samples as f64)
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
    let features = extract_extended_acoustic_features(&mono_signal, sample_rate, peak_abs, rms_abs);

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
        sample_rate_hz: sample_rate.get(),
        integrated_lufs,
        lufs_gated,
        true_peak_abs,
        true_peak_dbtp: linear_to_dbfs(true_peak_abs),
        clip_ratio,
        spectral_bands,
        acoustic_features: Some(features),
    }
}

fn extract_extended_acoustic_features(
    mono: &[f64],
    sample_rate: SampleRate,
    peak_abs: f64,
    rms_abs: f64,
) -> ExtendedAcousticFeatures {
    let sr = f64::from(sample_rate.get());
    let (centroid, rolloff_85, rolloff_95, flatness) = compute_spectral_features(mono, sr);
    let envelope_profile = compute_envelope_profile(mono, sr, peak_abs, rms_abs);
    let pitch_estimate = compute_yin_pitch_estimate(mono, sr);

    ExtendedAcousticFeatures {
        spectral_centroid_hz: centroid,
        spectral_rolloff_85_hz: rolloff_85,
        spectral_rolloff_95_hz: rolloff_95,
        spectral_flatness: flatness,
        envelope_profile,
        pitch_estimate,
    }
}

fn compute_spectral_features(mono: &[f64], sample_rate_hz: f64) -> (f64, f64, f64, f64) {
    if mono.is_empty() {
        return (0.0, 0.0, 0.0, 0.0);
    }

    let mut hann = [0.0_f64; FFT_SIZE];
    let denom = (FFT_SIZE - 1) as f64;
    for (n, slot) in hann.iter_mut().enumerate() {
        *slot = 0.5 * (1.0 - (TAU * (n as f64) / denom).cos());
    }

    let mut re = [0.0_f64; FFT_SIZE];
    let mut im = [0.0_f64; FFT_SIZE];
    let half = FFT_SIZE / 2;
    let bin_hz = sample_rate_hz / (FFT_SIZE as f64);

    let mut total_weight = 0.0_f64;
    let mut centroid_acc = 0.0_f64;
    let mut rolloff_85_acc = 0.0_f64;
    let mut rolloff_95_acc = 0.0_f64;
    let mut flatness_acc = 0.0_f64;

    let mut starts = Vec::new();
    if mono.len() < FFT_SIZE {
        starts.push(0usize);
    } else {
        let mut s = 0usize;
        while s + FFT_SIZE <= mono.len() {
            starts.push(s);
            s += FFT_HOP;
        }
    }

    for start in starts {
        re.fill(0.0);
        im.fill(0.0);
        let available = (mono.len() - start).min(FFT_SIZE);
        for n in 0..available {
            re[n] = mono[start + n] * hann[n];
        }
        fft_radix2_in_place(&mut re, &mut im);

        let mut mag_sum = 0.0_f64;
        let mut power_sum = 0.0_f64;
        let mut weighted_freq = 0.0_f64;
        let mut log_power_sum = 0.0_f64;
        let mut powers = [0.0_f64; FFT_SIZE / 2 + 1];

        for k in 1..=half {
            let p = re[k] * re[k] + im[k] * im[k];
            let m = p.sqrt();
            powers[k] = p;
            mag_sum += m;
            power_sum += p;
            weighted_freq += (k as f64) * bin_hz * m;
            log_power_sum += p.max(1e-30).ln();
        }

        if mag_sum <= 1e-12 || power_sum <= 1e-24 {
            continue;
        }

        let frame_centroid = weighted_freq / mag_sum;
        let target_85 = power_sum * 0.85;
        let target_95 = power_sum * 0.95;
        let mut cum = 0.0_f64;
        let mut r85 = (half as f64) * bin_hz;
        let mut r95 = (half as f64) * bin_hz;
        let mut found_85 = false;
        for (k, &p) in powers.iter().enumerate().skip(1) {
            cum += p;
            if !found_85 && cum >= target_85 {
                r85 = (k as f64) * bin_hz;
                found_85 = true;
            }
            if cum >= target_95 {
                r95 = (k as f64) * bin_hz;
                break;
            }
        }

        let bin_count = half as f64;
        let geo_mean = (log_power_sum / bin_count).exp();
        let arith_mean = power_sum / bin_count;
        let frame_flatness = if arith_mean > 1e-30 {
            (geo_mean / arith_mean).clamp(0.0, 1.0)
        } else {
            0.0
        };

        total_weight += mag_sum;
        centroid_acc += frame_centroid * mag_sum;
        rolloff_85_acc += r85 * mag_sum;
        rolloff_95_acc += r95 * mag_sum;
        flatness_acc += frame_flatness * mag_sum;
    }

    if total_weight <= 1e-12 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    (
        centroid_acc / total_weight,
        rolloff_85_acc / total_weight,
        rolloff_95_acc / total_weight,
        (flatness_acc / total_weight).clamp(0.0, 1.0),
    )
}

fn fft_radix2_in_place(re: &mut [f64; FFT_SIZE], im: &mut [f64; FFT_SIZE]) {
    let n = FFT_SIZE;
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = -TAU / (len as f64);
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();

        let mut i = 0usize;
        while i < n {
            let mut w_re = 1.0_f64;
            let mut w_im = 0.0_f64;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let t_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let t_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + t_re;
                im[i + k] = u_im + t_im;
                re[i + k + half] = u_re - t_re;
                im[i + k + half] = u_im - t_im;

                let next_w_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_w_re;
            }
            i += len;
        }
        len <<= 1;
    }
}

fn compute_envelope_profile(
    mono: &[f64],
    sample_rate_hz: f64,
    peak_abs: f64,
    rms_abs: f64,
) -> EnvelopeProfile {
    let crest_factor_db = if peak_abs > 0.0 && rms_abs > 0.0 {
        (linear_to_dbfs(peak_abs) - linear_to_dbfs(rms_abs)).max(0.0)
    } else {
        0.0
    };

    if mono.is_empty() {
        return EnvelopeProfile {
            attack_time_ms: 0.0,
            decay_time_ms: 0.0,
            crest_factor_db,
            envelope_rms_curve: [0.0; 16],
        };
    }

    let win = ((0.01 * sample_rate_hz).round() as usize).max(1);
    let frame_ms = (win as f64) * 1_000.0 / sample_rate_hz;
    let num_frames = mono.len().div_ceil(win);
    let mut rms_frames = Vec::with_capacity(num_frames);

    let mut peak_rms = 0.0_f64;
    let mut peak_idx = 0usize;
    for f in 0..num_frames {
        let start = f * win;
        let end = (start + win).min(mono.len());
        let mut sq = 0.0_f64;
        for &s in &mono[start..end] {
            sq += s * s;
        }
        let rms = (sq / ((end - start) as f64)).sqrt();
        if rms > peak_rms {
            peak_rms = rms;
            peak_idx = f;
        }
        rms_frames.push(rms);
    }

    let (attack_time_ms, decay_time_ms) = if peak_rms > 1e-12 {
        let onset_thresh = peak_rms * 0.01;
        let reach_thresh = peak_rms * 0.90;
        let onset_idx = rms_frames[..=peak_idx]
            .iter()
            .position(|&v| v >= onset_thresh)
            .unwrap_or(0);
        let reach_idx = rms_frames[onset_idx..=peak_idx]
            .iter()
            .position(|&v| v >= reach_thresh)
            .map_or(peak_idx, |rel| onset_idx + rel);
        let attack_ms = ((reach_idx.saturating_sub(onset_idx)) as f64) * frame_ms;

        let decay_thresh = peak_rms * 0.251_188_643_150_958;
        let decay_idx = if peak_idx + 1 < rms_frames.len() {
            rms_frames[peak_idx + 1..]
                .iter()
                .position(|&v| v <= decay_thresh)
                .map_or(rms_frames.len() - 1, |rel| peak_idx + 1 + rel)
        } else {
            peak_idx
        };
        let decay_ms = ((decay_idx.saturating_sub(peak_idx)) as f64) * frame_ms;
        (attack_ms, decay_ms)
    } else {
        (0.0, 0.0)
    };

    let mut raw_slots = [0.0_f64; 16];
    let mut max_slot = 0.0_f64;
    for (slot_idx, slot) in raw_slots.iter_mut().enumerate() {
        let s_start = (slot_idx * mono.len()) / 16;
        let s_end = (((slot_idx + 1) * mono.len()) / 16).max(s_start + 1).min(mono.len());
        if s_start < s_end {
            let mut sq = 0.0_f64;
            for &v in &mono[s_start..s_end] {
                sq += v * v;
            }
            let r = (sq / ((s_end - s_start) as f64)).sqrt();
            *slot = r;
            if r > max_slot {
                max_slot = r;
            }
        }
    }

    let mut envelope_rms_curve = [0.0_f64; 16];
    if max_slot > 1e-12 {
        for (dst, &src) in envelope_rms_curve.iter_mut().zip(raw_slots.iter()) {
            *dst = (src / max_slot).clamp(0.0, 1.0);
        }
    }

    EnvelopeProfile {
        attack_time_ms,
        decay_time_ms,
        crest_factor_db,
        envelope_rms_curve,
    }
}

fn compute_yin_pitch_estimate(mono: &[f64], sample_rate_hz: f64) -> PitchEstimate {
    if mono.len() < 64 {
        return PitchEstimate {
            fundamental_hz: None,
            confidence: 0.0,
            voiced_ratio: 0.0,
        };
    }

    let tau_min = ((sample_rate_hz / YIN_MAX_HZ).floor() as usize).max(2);
    let tau_max = ((sample_rate_hz / YIN_MIN_HZ).ceil() as usize).min(1_200);
    if tau_max <= tau_min + 2 || FFT_SIZE <= tau_max + 32 {
        return PitchEstimate {
            fundamental_hz: None,
            confidence: 0.0,
            voiced_ratio: 0.0,
        };
    }
    let diff_window = FFT_SIZE - tau_max;

    let mut starts = Vec::new();
    if mono.len() < FFT_SIZE {
        starts.push(0usize);
    } else {
        let mut s = 0usize;
        while s + FFT_SIZE <= mono.len() {
            starts.push(s);
            s += FFT_HOP;
        }
    }

    let mut frame_buf = [0.0_f64; FFT_SIZE];
    let mut diff = vec![0.0_f64; tau_max + 1];
    let mut cmndf = vec![0.0_f64; tau_max + 1];

    let mut voiced_estimates: Vec<(f64, f64, f64)> = Vec::new();
    let total_frames = starts.len();

    for start in starts {
        frame_buf.fill(0.0);
        let avail = (mono.len() - start).min(FFT_SIZE);
        frame_buf[..avail].copy_from_slice(&mono[start..start + avail]);

        let mut energy = 0.0_f64;
        for &s in &frame_buf[..avail] {
            energy += s * s;
        }
        let rms = (energy / (avail as f64)).sqrt();
        if rms < 1e-4 {
            continue;
        }

        diff[0] = 0.0;
        cmndf[0] = 1.0;
        let mut running_sum = 0.0_f64;
        for tau in 1..=tau_max {
            let mut sum = 0.0_f64;
            for j in 0..diff_window {
                let d = frame_buf[j] - frame_buf[j + tau];
                sum += d * d;
            }
            diff[tau] = sum;
            running_sum += sum;
            cmndf[tau] = if running_sum > 1e-20 {
                sum * (tau as f64) / running_sum
            } else {
                1.0
            };
        }

        let mut chosen_tau: Option<usize> = None;
        let mut tau = tau_min;
        while tau <= tau_max {
            if cmndf[tau] < YIN_THRESHOLD {
                while tau + 1 <= tau_max && cmndf[tau + 1] < cmndf[tau] {
                    tau += 1;
                }
                chosen_tau = Some(tau);
                break;
            }
            tau += 1;
        }

        if let Some(best_tau) = chosen_tau {
            let refined_tau = if best_tau > 1 && best_tau < tau_max {
                let y0 = cmndf[best_tau - 1];
                let y1 = cmndf[best_tau];
                let y2 = cmndf[best_tau + 1];
                let denom = 2.0 * (y0 - 2.0 * y1 + y2);
                let delta = if denom.abs() > 1e-12 {
                    ((y0 - y2) / denom).clamp(-0.5, 0.5)
                } else {
                    0.0
                };
                (best_tau as f64) + delta
            } else {
                best_tau as f64
            };
            if refined_tau > 0.0 {
                let f0 = sample_rate_hz / refined_tau;
                let conf = (1.0 - cmndf[best_tau]).clamp(0.0, 1.0);
                if (YIN_MIN_HZ..=YIN_MAX_HZ).contains(&f0) {
                    voiced_estimates.push((f0, energy, conf));
                }
            }
        }
    }

    if voiced_estimates.is_empty() || total_frames == 0 {
        return PitchEstimate {
            fundamental_hz: None,
            confidence: 0.0,
            voiced_ratio: 0.0,
        };
    }

    let voiced_ratio = ((voiced_estimates.len() as f64) / (total_frames as f64)).clamp(0.0, 1.0);
    let total_energy: f64 = voiced_estimates.iter().map(|e| e.1).sum();
    let confidence = if total_energy > 1e-20 {
        voiced_estimates
            .iter()
            .map(|e| e.2 * e.1)
            .sum::<f64>()
            / total_energy
    } else {
        0.0
    }
    .clamp(0.0, 1.0);

    voiced_estimates.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half_energy = total_energy * 0.5;
    let mut acc = 0.0_f64;
    let mut median_hz = voiced_estimates[voiced_estimates.len() / 2].0;
    for &(f0, e, _) in &voiced_estimates {
        acc += e;
        if acc >= half_energy {
            median_hz = f0;
            break;
        }
    }

    PitchEstimate {
        fundamental_hz: Some(median_hz),
        confidence,
        voiced_ratio,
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
