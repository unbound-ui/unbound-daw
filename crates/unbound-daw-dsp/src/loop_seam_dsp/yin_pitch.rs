use super::error::LoopSeamDspError;
use super::{MAX_YIN_WINDOW_FRAMES, sanitize_f32};

const YIN_ABSOLUTE_THRESHOLD: f64 = 0.12;
const YIN_FALLBACK_THRESHOLD: f64 = 0.35;
const YIN_SILENCE_RMS_THRESHOLD: f64 = 1.0e-5;
const MIN_VALID_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_VALID_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_YIN_LAG: usize = MAX_YIN_WINDOW_FRAMES / 2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YinPitchResult {
    pub detected_hz: f64,
    pub nearest_midi_key: u8,
    pub fine_tune_cents: i16,
    pub confidence: f32,
    pub voiced: bool,
}

impl YinPitchResult {
    pub const fn unvoiced() -> Self {
        Self {
            detected_hz: 0.0,
            nearest_midi_key: 0,
            fine_tune_cents: 0,
            confidence: 0.0,
            voiced: false,
        }
    }
}

pub(crate) struct YinScratch {
    pub(crate) diff: [f64; MAX_YIN_LAG + 1],
    pub(crate) cmndf: [f64; MAX_YIN_LAG + 1],
}

impl YinScratch {
    pub(crate) fn new() -> Self {
        Self {
            diff: [0.0; MAX_YIN_LAG + 1],
            cmndf: [0.0; MAX_YIN_LAG + 1],
        }
    }
}

pub(crate) fn detect_pitch_yin_with_scratch(
    scratch: &mut YinScratch,
    mono_samples: &[f32],
    sample_rate_hz: f64,
    min_hz: f64,
    max_hz: f64,
) -> Result<YinPitchResult, LoopSeamDspError> {
    if mono_samples.is_empty() {
        return Err(LoopSeamDspError::EmptyBuffer);
    }
    if mono_samples.len() < 4 {
        return Err(LoopSeamDspError::BufferTooShort {
            len: mono_samples.len(),
            min_required: 4,
        });
    }
    if !sample_rate_hz.is_finite()
        || !(MIN_VALID_SAMPLE_RATE_HZ..=MAX_VALID_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(LoopSeamDspError::InvalidSampleRate { sample_rate_hz });
    }
    if !min_hz.is_finite()
        || !max_hz.is_finite()
        || min_hz <= 0.0
        || min_hz >= max_hz
        || max_hz >= sample_rate_hz * 0.5
    {
        return Err(LoopSeamDspError::InvalidFrequencyRange { min_hz, max_hz });
    }

    let window_len = mono_samples.len().min(MAX_YIN_WINDOW_FRAMES);
    let offset = (mono_samples.len() - window_len) / 2;
    let slice = &mono_samples[offset..offset + window_len];

    let mut energy_sum = 0.0_f64;
    for &s in slice {
        let v = sanitize_f32(s) as f64;
        energy_sum += v * v;
    }
    let rms = (energy_sum / (window_len as f64)).sqrt();
    if rms < YIN_SILENCE_RMS_THRESHOLD {
        return Ok(YinPitchResult::unvoiced());
    }

    let tau_min = ((sample_rate_hz / max_hz).floor() as usize).max(2);
    let tau_max = ((sample_rate_hz / min_hz).ceil() as usize)
        .min(MAX_YIN_LAG)
        .min(window_len / 2);

    if tau_min >= tau_max {
        return Ok(YinPitchResult::unvoiced());
    }

    let integration_len = (window_len - tau_max).min(MAX_YIN_LAG);
    if integration_len < 2 {
        return Ok(YinPitchResult::unvoiced());
    }

    scratch.diff[0] = 0.0;
    scratch.cmndf[0] = 1.0;

    let mut running_sum = 0.0_f64;
    for tau in 1..=tau_max {
        let mut sum = 0.0_f64;
        for j in 0..integration_len {
            let a = sanitize_f32(slice[j]) as f64;
            let b = sanitize_f32(slice[j + tau]) as f64;
            let d = a - b;
            sum += d * d;
        }
        scratch.diff[tau] = sum;
        running_sum += sum;
        scratch.cmndf[tau] = if running_sum > 1.0e-24 {
            sum * (tau as f64) / running_sum
        } else {
            1.0
        };
    }

    let mut chosen_tau: Option<usize> = None;
    let mut tau = tau_min;
    while tau <= tau_max {
        if scratch.cmndf[tau] < YIN_ABSOLUTE_THRESHOLD {
            while tau < tau_max && scratch.cmndf[tau + 1] < scratch.cmndf[tau] {
                tau += 1;
            }
            chosen_tau = Some(tau);
            break;
        }
        tau += 1;
    }

    let best_tau = match chosen_tau {
        Some(t) => t,
        None => {
            let mut min_t = tau_min;
            let mut min_val = scratch.cmndf[tau_min];
            for (t, &val) in scratch
                .cmndf
                .iter()
                .enumerate()
                .take(tau_max + 1)
                .skip(tau_min + 1)
            {
                if val < min_val {
                    min_val = val;
                    min_t = t;
                }
            }
            if min_val < YIN_FALLBACK_THRESHOLD {
                min_t
            } else {
                return Ok(YinPitchResult::unvoiced());
            }
        }
    };

    let refined_tau = if best_tau > tau_min && best_tau < tau_max {
        let s0 = scratch.cmndf[best_tau - 1];
        let s1 = scratch.cmndf[best_tau];
        let s2 = scratch.cmndf[best_tau + 1];
        let denom = 2.0 * (s0 - 2.0 * s1 + s2);
        let shift = if denom.abs() > 1.0e-18 {
            ((s0 - s2) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        (best_tau as f64) + shift
    } else {
        best_tau as f64
    };

    if !refined_tau.is_finite() || refined_tau <= 0.0 {
        return Ok(YinPitchResult::unvoiced());
    }

    let detected_hz = sample_rate_hz / refined_tau;
    if !detected_hz.is_finite() || detected_hz < min_hz * 0.95 || detected_hz > max_hz * 1.05 {
        return Ok(YinPitchResult::unvoiced());
    }

    let midi_float = 69.0 + 12.0 * (detected_hz / 440.0).log2();
    let nearest_midi_key = midi_float.round().clamp(0.0, 127.0) as u8;
    let deviation_cents = (100.0 * (midi_float - (nearest_midi_key as f64))).round();
    let fine_tune_cents = (-deviation_cents).clamp(-50.0, 50.0) as i16;
    let confidence = (1.0 - scratch.cmndf[best_tau]).clamp(0.0, 1.0) as f32;

    Ok(YinPitchResult {
        detected_hz,
        nearest_midi_key,
        fine_tune_cents,
        confidence,
        voiced: true,
    })
}
