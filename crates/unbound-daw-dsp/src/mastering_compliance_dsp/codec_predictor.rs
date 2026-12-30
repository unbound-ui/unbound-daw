use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::smoother::flush_denormal;
use crate::{DeterministicRng, RenderSeed};

use super::bs1770_meter::measure_bs1770_4;
use super::platforms::{
    CodecClipRiskLevel, DeliveryPlatform, LossyCodecKind, compute_platform_normalization_gain_db,
    platform_target_spec,
};
use super::true_peak_4x::{OversampledTruePeakDetector, dbtp_to_linear};
use super::{ComplianceDspError, validate_stereo_input};

const CODEC_FFT_SIZE: usize = 1024;
const CODEC_HOP_SIZE: usize = CODEC_FFT_SIZE / 2;
const BARK_BAND_COUNT: usize = 24;
const BUTTERWORTH_Q1: f64 = 0.541_196_100_146_197;
const BUTTERWORTH_Q2: f64 = 1.306_562_964_876_376_6;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CodecClipPrediction {
    pub codec: LossyCodecKind,
    pub normalized_gain_db: f64,
    pub post_norm_true_peak_dbtp: f64,
    pub predicted_codec_tp_dbtp: f64,
    pub overshoot_margin_db: f64,
    pub risk_level: CodecClipRiskLevel,
    pub recommended_extra_headroom_db: f64,
}

#[derive(Debug, Clone, Copy)]
struct LowpassBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl LowpassBiquad {
    fn new(cutoff_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let fc = cutoff_hz.clamp(20.0, sr * 0.45);
        let omega = 2.0 * PI * fc / sr;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1_raw = 1.0 - cos_w;
        let b0_raw = b1_raw * 0.5;
        Self {
            b0: b0_raw * inv_a0,
            b1: b1_raw * inv_a0,
            b2: b0_raw * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let x = if input.is_finite() {
            flush_denormal(input)
        } else {
            0.0
        };
        let y = flush_denormal(self.b0 * x + self.z1);
        let nz1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        let nz2 = flush_denormal(self.b2 * x - self.a2 * y);
        self.z1 = if nz1.is_finite() { nz1 } else { 0.0 };
        self.z2 = if nz2.is_finite() { nz2 } else { 0.0 };
        if y.is_finite() { y } else { 0.0 }
    }
}

pub(crate) struct Butterworth4Lowpass {
    s1: LowpassBiquad,
    s2: LowpassBiquad,
}

impl Butterworth4Lowpass {
    pub(crate) fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            s1: LowpassBiquad::new(cutoff_hz, sample_rate_hz, BUTTERWORTH_Q1),
            s2: LowpassBiquad::new(cutoff_hz, sample_rate_hz, BUTTERWORTH_Q2),
        }
    }

    pub(crate) fn reset(&mut self) {
        self.s1.z1 = 0.0;
        self.s1.z2 = 0.0;
        self.s2.z1 = 0.0;
        self.s2.z2 = 0.0;
    }

    #[inline]
    pub(crate) fn process(&mut self, input: f64) -> f64 {
        let v = self.s1.process(input);
        self.s2.process(v)
    }
}

fn radix2_fft_in_place(
    re: &mut [f64; CODEC_FFT_SIZE],
    im: &mut [f64; CODEC_FFT_SIZE],
    inverse: bool,
) {
    let n = CODEC_FFT_SIZE;
    let mut j = 0_usize;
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

    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2_usize;
    while len <= n {
        let half = len >> 1;
        let angle = sign * 2.0 * PI / (len as f64);
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();
        let mut start = 0_usize;
        while start < n {
            let mut w_re = 1.0;
            let mut w_im = 0.0;
            for k in 0..half {
                let u_idx = start + k;
                let v_idx = u_idx + half;
                let vr = re[v_idx] * w_re - im[v_idx] * w_im;
                let vi = re[v_idx] * w_im + im[v_idx] * w_re;
                re[v_idx] = re[u_idx] - vr;
                im[v_idx] = im[u_idx] - vi;
                re[u_idx] += vr;
                im[u_idx] += vi;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
            }
            start += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f64);
        for k in 0..n {
            re[k] *= inv_n;
            im[k] *= inv_n;
        }
    }
}

fn hz_to_bark_bin(freq_hz: f64) -> usize {
    let f = freq_hz.max(0.0);
    let bark = 13.0 * (0.000_76 * f).atan() + 3.5 * ((f / 7_500.0).powi(2)).atan();
    (bark.floor() as isize).clamp(0, (BARK_BAND_COUNT - 1) as isize) as usize
}

fn build_hann_window() -> [f64; CODEC_FFT_SIZE] {
    let mut win = [0.0_f64; CODEC_FFT_SIZE];
    let denom = CODEC_FFT_SIZE as f64;
    for (i, w) in win.iter_mut().enumerate() {
        *w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom).cos());
    }
    win
}

fn simulate_lossy_channel(
    input: &[f64],
    sample_rate_hz: u32,
    codec: LossyCodecKind,
    seed: RenderSeed,
    channel_salt: u64,
) -> Vec<f64> {
    let Some(cutoff_hz) = codec.cutoff_hz() else {
        return input.to_vec();
    };
    let sr = f64::from(sample_rate_hz);
    let mut lpf = Butterworth4Lowpass::new(cutoff_hz, sr);
    let mut filtered = Vec::with_capacity(input.len());
    for &x in input {
        filtered.push(lpf.process(x));
    }

    let noise_scale = codec.quantization_noise_scale();
    if noise_scale <= 0.0 {
        return filtered;
    }

    let win = build_hann_window();
    let half_bins = CODEC_FFT_SIZE / 2;
    let mut bin_to_bark = [0_usize; CODEC_FFT_SIZE / 2 + 1];
    let mut bark_bin_counts = [0_usize; BARK_BAND_COUNT];
    for (k, slot) in bin_to_bark.iter_mut().enumerate() {
        let freq = (k as f64) * sr / (CODEC_FFT_SIZE as f64);
        let b = hz_to_bark_bin(freq);
        *slot = b;
        bark_bin_counts[b] += 1;
    }

    let mut output = vec![0.0_f64; filtered.len()];
    let mut rng = DeterministicRng::derive(seed, channel_salt);
    let mut re = [0.0_f64; CODEC_FFT_SIZE];
    let mut im = [0.0_f64; CODEC_FFT_SIZE];

    let mut frame_start = 0_usize;
    while frame_start < filtered.len() {
        re.fill(0.0);
        im.fill(0.0);
        let available = (filtered.len() - frame_start).min(CODEC_FFT_SIZE);
        for i in 0..available {
            re[i] = filtered[frame_start + i] * win[i];
        }

        radix2_fft_in_place(&mut re, &mut im, false);

        let mut bark_energy = [0.0_f64; BARK_BAND_COUNT];
        for k in 0..=half_bins {
            let b = bin_to_bark[k];
            bark_energy[b] += re[k] * re[k] + im[k] * im[k];
        }
        let mut bark_rms = [0.0_f64; BARK_BAND_COUNT];
        for b in 0..BARK_BAND_COUNT {
            if bark_bin_counts[b] > 0 {
                bark_rms[b] = (bark_energy[b] / (bark_bin_counts[b] as f64)).sqrt();
            }
        }

        for k in 1..half_bins {
            let b = bin_to_bark[k];
            let amp = bark_rms[b] * noise_scale;
            if amp > 1e-12 {
                let dr = rng.next_f64_bipolar() * amp;
                let di = rng.next_f64_bipolar() * amp;
                re[k] += dr;
                im[k] += di;
                re[CODEC_FFT_SIZE - k] += dr;
                im[CODEC_FFT_SIZE - k] -= di;
            }
        }

        radix2_fft_in_place(&mut re, &mut im, true);

        for i in 0..available {
            output[frame_start + i] += re[i];
        }
        frame_start += CODEC_HOP_SIZE;
    }

    output
}

pub fn predict_lossy_codec_clipping(
    left: &[f64],
    right: &[f64],
    sample_rate_hz: u32,
    platform: DeliveryPlatform,
    seed: RenderSeed,
) -> Result<CodecClipPrediction, ComplianceDspError> {
    validate_stereo_input(left, right, sample_rate_hz)?;
    let measurement = measure_bs1770_4(left, right, sample_rate_hz)?;
    let spec = platform_target_spec(platform);
    let normalized_gain_db = compute_platform_normalization_gain_db(
        platform,
        measurement.integrated_lufs,
        Some(measurement.true_peak_dbtp),
    );
    let gain_lin = dbtp_to_linear(normalized_gain_db);

    let mut scaled_l = Vec::with_capacity(left.len());
    let mut scaled_r = Vec::with_capacity(right.len());
    for (&l, &r) in left.iter().zip(right.iter()) {
        scaled_l.push(if l.is_finite() { l * gain_lin } else { 0.0 });
        scaled_r.push(if r.is_finite() { r * gain_lin } else { 0.0 });
    }

    let post_norm_true_peak_dbtp =
        OversampledTruePeakDetector::measure_slice_dbtp(&scaled_l, &scaled_r);
    let codec = spec.default_codec;
    let predicted_codec_tp_dbtp = if codec == LossyCodecKind::LosslessPcm {
        post_norm_true_peak_dbtp
    } else {
        let recon_l = simulate_lossy_channel(&scaled_l, sample_rate_hz, codec, seed, 0xC0DE_0001);
        let recon_r = simulate_lossy_channel(&scaled_r, sample_rate_hz, codec, seed, 0xC0DE_0002);
        let recon_tp = OversampledTruePeakDetector::measure_slice_dbtp(&recon_l, &recon_r);
        recon_tp.max(post_norm_true_peak_dbtp)
    };

    let overshoot_margin_db = (predicted_codec_tp_dbtp - post_norm_true_peak_dbtp).max(0.0);
    let ceiling = spec.true_peak_ceiling_dbtp;
    let (risk_level, recommended_extra_headroom_db) =
        if predicted_codec_tp_dbtp > ceiling || predicted_codec_tp_dbtp > 0.0 {
            let excess = (predicted_codec_tp_dbtp - ceiling).max(0.0);
            (CodecClipRiskLevel::CodecClipRisk, excess + 0.2)
        } else if predicted_codec_tp_dbtp > ceiling - 0.5 {
            let shortfall = (0.5 - (ceiling - predicted_codec_tp_dbtp)).max(0.1);
            (CodecClipRiskLevel::HeadroomTight, shortfall)
        } else {
            (CodecClipRiskLevel::Safe, 0.0)
        };

    Ok(CodecClipPrediction {
        codec,
        normalized_gain_db,
        post_norm_true_peak_dbtp,
        predicted_codec_tp_dbtp,
        overshoot_margin_db,
        risk_level,
        recommended_extra_headroom_db,
    })
}
