use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use super::radix2_fft::real_to_magnitude_spectrum;
use super::{FORMANT_BANDS, FRAME_SAMPLES, MAX_HARMONICS, PlannerError, WAVETABLE_FRAMES};

const LOG_INTERP_EPSILON: f64 = 1e-6;
const MIN_HARMONIC_TILT: f64 = -2.0;
const MAX_HARMONIC_TILT: f64 = 2.0;
const MIN_ODD_EVEN_BALANCE: f64 = -1.0;
const MAX_ODD_EVEN_BALANCE: f64 = 1.0;
const MIN_WARP_AMOUNT: f64 = -1.0;
const MAX_WARP_AMOUNT: f64 = 1.0;
const MAX_FORMANT_EMPHASIS: f64 = 4.0;
const MAX_FORMANT_SMOOTHING_PASSES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SpectralInterpMode {
    #[default]
    Linear,
    LogPerceptual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ZeroPhaseMode {
    #[default]
    ZeroPhase,
    MinimumPhaseAligned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SpectralWarpMode {
    #[default]
    None,
    Bend,
    Fold,
    Comb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuiltinWaveformKind {
    Sine,
    Saw,
    Square,
    Triangle,
    Pulse,
    FormantVowel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum WavetableKeyframeSource {
    Harmonics(Vec<f64>),
    TimeDomainSamples(Vec<f64>),
    Builtin(BuiltinWaveformKind),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WavetableKeyframeSpec {
    pub frame_index: usize,
    pub source: WavetableKeyframeSource,
}

impl WavetableKeyframeSpec {
    pub fn from_harmonics(frame_index: usize, harmonics: Vec<f64>) -> Self {
        Self {
            frame_index,
            source: WavetableKeyframeSource::Harmonics(harmonics),
        }
    }

    pub fn from_samples(frame_index: usize, samples: Vec<f64>) -> Self {
        Self {
            frame_index,
            source: WavetableKeyframeSource::TimeDomainSamples(samples),
        }
    }

    pub fn from_builtin(frame_index: usize, kind: BuiltinWaveformKind) -> Self {
        Self {
            frame_index,
            source: WavetableKeyframeSource::Builtin(kind),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FormantEnvelopeSpec {
    pub min_bin: usize,
    pub max_bin: usize,
    pub smoothing_passes: usize,
    pub emphasis: f64,
}

impl Default for FormantEnvelopeSpec {
    fn default() -> Self {
        Self {
            min_bin: 1,
            max_bin: MAX_HARMONICS - 1,
            smoothing_passes: 2,
            emphasis: 1.0,
        }
    }
}

impl FormantEnvelopeSpec {
    pub fn validate(&self) -> Result<(), PlannerError> {
        if self.min_bin == 0 || self.min_bin >= self.max_bin || self.max_bin >= MAX_HARMONICS {
            return Err(PlannerError::InvalidSpec {
                field: "formant_spec.bin_range",
            });
        }
        if self.smoothing_passes > MAX_FORMANT_SMOOTHING_PASSES {
            return Err(PlannerError::InvalidSpec {
                field: "formant_spec.smoothing_passes",
            });
        }
        if !self.emphasis.is_finite() || self.emphasis < 0.0 || self.emphasis > MAX_FORMANT_EMPHASIS
        {
            return Err(PlannerError::InvalidSpec {
                field: "formant_spec.emphasis",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpectralMorphSpec {
    pub interp_mode: SpectralInterpMode,
    pub harmonic_tilt: f64,
    pub odd_even_balance: f64,
    pub warp_mode: SpectralWarpMode,
    pub warp_amount: f64,
    pub phase_mode: ZeroPhaseMode,
    pub formant_spec: FormantEnvelopeSpec,
}

impl Default for SpectralMorphSpec {
    fn default() -> Self {
        Self {
            interp_mode: SpectralInterpMode::Linear,
            harmonic_tilt: 0.0,
            odd_even_balance: 0.0,
            warp_mode: SpectralWarpMode::None,
            warp_amount: 0.0,
            phase_mode: ZeroPhaseMode::ZeroPhase,
            formant_spec: FormantEnvelopeSpec::default(),
        }
    }
}

impl SpectralMorphSpec {
    pub fn validate(&self) -> Result<(), PlannerError> {
        if !self.harmonic_tilt.is_finite()
            || self.harmonic_tilt < MIN_HARMONIC_TILT
            || self.harmonic_tilt > MAX_HARMONIC_TILT
        {
            return Err(PlannerError::InvalidSpec {
                field: "harmonic_tilt",
            });
        }
        if !self.odd_even_balance.is_finite()
            || self.odd_even_balance < MIN_ODD_EVEN_BALANCE
            || self.odd_even_balance > MAX_ODD_EVEN_BALANCE
        {
            return Err(PlannerError::InvalidSpec {
                field: "odd_even_balance",
            });
        }
        if !self.warp_amount.is_finite()
            || self.warp_amount < MIN_WARP_AMOUNT
            || self.warp_amount > MAX_WARP_AMOUNT
        {
            return Err(PlannerError::InvalidSpec {
                field: "warp_amount",
            });
        }
        self.formant_spec.validate()
    }
}

pub fn extract_keyframe_magnitudes(
    keyframe: &WavetableKeyframeSpec,
) -> Result<[f64; MAX_HARMONICS], PlannerError> {
    if keyframe.frame_index >= WAVETABLE_FRAMES {
        return Err(PlannerError::InvalidKeyframeIndex {
            index: keyframe.frame_index,
        });
    }
    let mut mags = [0.0; MAX_HARMONICS];
    match &keyframe.source {
        WavetableKeyframeSource::Harmonics(harmonics) => {
            if harmonics.is_empty() {
                return Err(PlannerError::InvalidKeyframeData {
                    index: keyframe.frame_index,
                    reason: "harmonics list is empty",
                });
            }
            for (idx, &amp) in harmonics.iter().enumerate() {
                if !amp.is_finite() {
                    return Err(PlannerError::InvalidKeyframeData {
                        index: keyframe.frame_index,
                        reason: "harmonic amplitude is non-finite",
                    });
                }
                let bin = idx + 1;
                if bin < MAX_HARMONICS {
                    mags[bin] = amp.abs();
                }
            }
        }
        WavetableKeyframeSource::TimeDomainSamples(samples) => {
            if samples.len() != FRAME_SAMPLES {
                return Err(PlannerError::InvalidKeyframeData {
                    index: keyframe.frame_index,
                    reason: "time-domain keyframe must have exactly 2048 samples",
                });
            }
            if samples.iter().any(|v| !v.is_finite()) {
                return Err(PlannerError::InvalidKeyframeData {
                    index: keyframe.frame_index,
                    reason: "time-domain sample is non-finite",
                });
            }
            let raw = real_to_magnitude_spectrum(samples)?;
            for (k, &val) in raw.iter().enumerate().take(MAX_HARMONICS).skip(1) {
                mags[k] = val;
            }
        }
        WavetableKeyframeSource::Builtin(kind) => {
            fill_builtin_magnitudes(*kind, &mut mags);
        }
    }
    mags[0] = 0.0;
    Ok(mags)
}

fn fill_builtin_magnitudes(kind: BuiltinWaveformKind, mags: &mut [f64; MAX_HARMONICS]) {
    mags.fill(0.0);
    match kind {
        BuiltinWaveformKind::Sine => {
            mags[1] = 1.0;
        }
        BuiltinWaveformKind::Saw => {
            for (k, slot) in mags.iter_mut().enumerate().skip(1) {
                *slot = 1.0 / (k as f64);
            }
        }
        BuiltinWaveformKind::Square => {
            for (k, slot) in mags.iter_mut().enumerate().skip(1) {
                if k % 2 == 1 {
                    *slot = 1.0 / (k as f64);
                }
            }
        }
        BuiltinWaveformKind::Triangle => {
            for (k, slot) in mags.iter_mut().enumerate().skip(1) {
                if k % 2 == 1 {
                    let kf = k as f64;
                    *slot = 1.0 / (kf * kf);
                }
            }
        }
        BuiltinWaveformKind::Pulse => {
            let duty = 0.25;
            for (k, slot) in mags.iter_mut().enumerate().skip(1) {
                let kf = k as f64;
                *slot = ((PI * kf * duty).sin() / (PI * kf * duty)).abs();
            }
        }
        BuiltinWaveformKind::FormantVowel => {
            for (k, slot) in mags.iter_mut().enumerate().skip(1) {
                let kf = k as f64;
                let base = 1.0 / kf.powf(0.85);
                let f1 = (-((kf - 4.0) / 2.2).powi(2)).exp();
                let f2 = 0.8 * (-((kf - 11.0) / 3.5).powi(2)).exp();
                let f3 = 0.45 * (-((kf - 23.0) / 5.0).powi(2)).exp();
                *slot = base * (0.15 + f1 + f2 + f3);
            }
        }
    }
    mags[0] = 0.0;
}

pub fn interpolate_spectra(
    a: &[f64; MAX_HARMONICS],
    b: &[f64; MAX_HARMONICS],
    u: f64,
    mode: SpectralInterpMode,
) -> [f64; MAX_HARMONICS] {
    let clamped_u = if u.is_finite() {
        u.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut out = [0.0; MAX_HARMONICS];
    if clamped_u <= 0.0 {
        out.copy_from_slice(a);
        out[0] = 0.0;
        return out;
    }
    if clamped_u >= 1.0 {
        out.copy_from_slice(b);
        out[0] = 0.0;
        return out;
    }
    let inv_u = 1.0 - clamped_u;
    match mode {
        SpectralInterpMode::Linear => {
            for k in 1..MAX_HARMONICS {
                let va = a[k].max(0.0);
                let vb = b[k].max(0.0);
                out[k] = inv_u * va + clamped_u * vb;
            }
        }
        SpectralInterpMode::LogPerceptual => {
            for k in 1..MAX_HARMONICS {
                let va = a[k].max(0.0);
                let vb = b[k].max(0.0);
                let log_a = (va + LOG_INTERP_EPSILON).ln();
                let log_b = (vb + LOG_INTERP_EPSILON).ln();
                let interp = (inv_u * log_a + clamped_u * log_b).exp() - LOG_INTERP_EPSILON;
                out[k] = interp.max(0.0);
            }
        }
    }
    out[0] = 0.0;
    out
}

fn fold_harmonic_bin(pos: f64, max_bin: usize) -> f64 {
    let span = (max_bin - 1) as f64;
    if span <= 0.0 {
        return 1.0;
    }
    let shifted = (pos - 1.0).abs();
    let period = 2.0 * span;
    let rem = shifted % period;
    let folded = if rem <= span { rem } else { period - rem };
    1.0 + folded.clamp(0.0, span)
}

pub fn apply_harmonic_warp(
    mags: &[f64; MAX_HARMONICS],
    spec: &SpectralMorphSpec,
) -> [f64; MAX_HARMONICS] {
    let mut tilted = [0.0; MAX_HARMONICS];
    let tilt = spec.harmonic_tilt;
    let balance = spec.odd_even_balance;
    let odd_gain = if balance > 0.0 { 1.0 - balance } else { 1.0 };
    let even_gain = if balance < 0.0 { 1.0 + balance } else { 1.0 };

    for k in 1..MAX_HARMONICS {
        let base = mags[k].max(0.0);
        if base <= 0.0 {
            continue;
        }
        let tilt_gain = if tilt == 0.0 {
            1.0
        } else {
            (k as f64).powf(tilt)
        };
        let parity_gain = if k % 2 == 1 { odd_gain } else { even_gain };
        let val = base * tilt_gain * parity_gain;
        if val.is_finite() && val > 0.0 {
            tilted[k] = val;
        }
    }
    tilted[0] = 0.0;

    if spec.warp_mode == SpectralWarpMode::None || spec.warp_amount.abs() < 1e-12 {
        return tilted;
    }

    let max_bin = MAX_HARMONICS - 1;
    let mut warped = [0.0; MAX_HARMONICS];
    match spec.warp_mode {
        SpectralWarpMode::None => {
            return tilted;
        }
        SpectralWarpMode::Bend => {
            let energy_before: f64 = tilted.iter().skip(1).map(|v| v * v).sum();
            let gamma = 2.0_f64.powf(-spec.warp_amount);
            let span = (max_bin - 1) as f64;
            for (k, &amp) in tilted.iter().enumerate().skip(1) {
                if amp <= 0.0 {
                    continue;
                }
                let norm = ((k - 1) as f64) / span;
                let dst = 1.0 + norm.powf(gamma) * span;
                distribute_to_bins(&mut warped, dst, amp, max_bin);
            }
            renormalize_energy(&mut warped, energy_before);
        }
        SpectralWarpMode::Fold => {
            let energy_before: f64 = tilted.iter().skip(1).map(|v| v * v).sum();
            let scale = 1.0 + 3.0 * spec.warp_amount.abs();
            for (k, &amp) in tilted.iter().enumerate().skip(1) {
                if amp <= 0.0 {
                    continue;
                }
                let dst = fold_harmonic_bin((k as f64) * scale, max_bin);
                distribute_to_bins(&mut warped, dst, amp, max_bin);
            }
            renormalize_energy(&mut warped, energy_before);
        }
        SpectralWarpMode::Comb => {
            let freq = PI * (0.25 + 2.0 * spec.warp_amount.abs());
            let depth = spec.warp_amount.abs().clamp(0.0, 1.0);
            for k in 1..MAX_HARMONICS {
                let comb = 0.5 + 0.5 * ((k as f64) * freq).cos();
                let gain = (1.0 - depth) + depth * comb;
                warped[k] = tilted[k] * gain;
            }
        }
    }
    warped[0] = 0.0;
    warped
}

fn distribute_to_bins(dst: &mut [f64; MAX_HARMONICS], pos: f64, amp: f64, max_bin: usize) {
    let clamped = pos.clamp(1.0, max_bin as f64);
    let lo = (clamped.floor() as usize).clamp(1, max_bin);
    let hi = (lo + 1).min(max_bin);
    let frac = clamped - (lo as f64);
    dst[lo] += amp * (1.0 - frac);
    dst[hi] += amp * frac;
}

fn renormalize_energy(mags: &mut [f64; MAX_HARMONICS], target_energy: f64) {
    if target_energy <= 1e-24 {
        return;
    }
    let current_energy: f64 = mags.iter().skip(1).map(|v| v * v).sum();
    if current_energy <= 1e-24 {
        return;
    }
    let scale = (target_energy / current_energy).sqrt();
    if scale.is_finite() {
        for slot in mags.iter_mut().skip(1) {
            *slot *= scale;
        }
    }
}

pub fn extract_formant_envelope(
    mags: &[f64; MAX_HARMONICS],
    spec: &FormantEnvelopeSpec,
) -> [f32; FORMANT_BANDS] {
    let min_b = spec.min_bin.clamp(1, MAX_HARMONICS - 2) as f64;
    let max_b = spec.max_bin.clamp(spec.min_bin + 1, MAX_HARMONICS - 1) as f64;
    let ratio = max_b / min_b;
    let mut bands = [0.0_f64; FORMANT_BANDS];

    for (band_idx, slot) in bands.iter_mut().enumerate() {
        let t0 = (band_idx as f64) / (FORMANT_BANDS as f64);
        let t1 = ((band_idx + 1) as f64) / (FORMANT_BANDS as f64);
        let start = (min_b * ratio.powf(t0)).floor() as usize;
        let end = ((min_b * ratio.powf(t1)).ceil() as usize).max(start + 1);
        let lo = start.clamp(1, MAX_HARMONICS - 1);
        let hi = end.clamp(lo + 1, MAX_HARMONICS);
        let count = (hi - lo) as f64;
        let mut sum_sq = 0.0;
        for &m in mags.iter().take(hi).skip(lo) {
            let v = m.max(0.0);
            sum_sq += v * v;
        }
        let rms = (sum_sq / count).sqrt();
        *slot = (1.0 + rms * 64.0).ln();
    }

    for _ in 0..spec.smoothing_passes {
        let prev = bands;
        for i in 0..FORMANT_BANDS {
            let left = if i > 0 { prev[i - 1] } else { prev[i] };
            let right = if i + 1 < FORMANT_BANDS {
                prev[i + 1]
            } else {
                prev[i]
            };
            bands[i] = 0.25 * left + 0.5 * prev[i] + 0.25 * right;
        }
    }

    let max_val = bands.iter().copied().fold(0.0_f64, f64::max);
    let mut out = [0.0_f32; FORMANT_BANDS];
    if max_val > 1e-12 {
        let emphasis = spec.emphasis.clamp(0.0, MAX_FORMANT_EMPHASIS);
        for (dst, &val) in out.iter_mut().zip(bands.iter()) {
            let norm = (val / max_val).clamp(0.0, 1.0);
            let shaped = if emphasis == 1.0 {
                norm
            } else {
                norm.powf(emphasis)
            };
            *dst = (shaped as f32).clamp(0.0, 1.0);
        }
    }
    out
}
