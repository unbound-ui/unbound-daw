use std::f64::consts::PI;

use serde::{Deserialize, Serialize};
use unbound_daw_core::audio_clip::{
    MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};

use crate::stretch::StretchError;

const LOW_CROSSOVER_HZ: f64 = 250.0;
const HIGH_CROSSOVER_HZ: f64 = 4_000.0;
const HOP_MS: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransientBand {
    Low,
    Mid,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MultibandTransient {
    pub sample_frame: usize,
    pub band: TransientBand,
    pub confidence: f64,
    pub strength: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MultibandTransientConfig {
    pub sample_rate_hz: u32,
    pub sensitivity: f64,
    pub min_gap_ms: f64,
    pub low_weight: f64,
    pub mid_weight: f64,
    pub high_weight: f64,
}

impl MultibandTransientConfig {
    pub fn new(sample_rate_hz: u32) -> Result<Self, StretchError> {
        if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ)
            .contains(&sample_rate_hz)
        {
            return Err(StretchError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            sample_rate_hz,
            sensitivity: 0.65,
            min_gap_ms: 35.0,
            low_weight: 1.0,
            mid_weight: 1.0,
            high_weight: 1.0,
        })
    }

    pub fn validate(&self) -> Result<(), StretchError> {
        if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ)
            .contains(&self.sample_rate_hz)
        {
            return Err(StretchError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.sensitivity.is_finite() || !(0.0..=1.0).contains(&self.sensitivity) {
            return Err(StretchError::InvalidParameter {
                name: "sensitivity",
                value: self.sensitivity,
            });
        }
        if !self.min_gap_ms.is_finite() || !(5.0..=500.0).contains(&self.min_gap_ms) {
            return Err(StretchError::InvalidParameter {
                name: "min_gap_ms",
                value: self.min_gap_ms,
            });
        }
        for (name, val) in [
            ("low_weight", self.low_weight),
            ("mid_weight", self.mid_weight),
            ("high_weight", self.high_weight),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(StretchError::InvalidParameter { name, value: val });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct Biquad2 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad2 {
    fn lowpass(cutoff_hz: f64, sr: f64) -> Self {
        let w = 2.0 * PI * (cutoff_hz / sr).clamp(0.0001, 0.45);
        let cw = w.cos();
        let sw = w.sin();
        let alpha = sw / 2.0_f64.sqrt();
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cw) * 0.5) / a0,
            b1: (1.0 - cw) / a0,
            b2: ((1.0 - cw) * 0.5) / a0,
            a1: (-2.0 * cw) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highpass(cutoff_hz: f64, sr: f64) -> Self {
        let w = 2.0 * PI * (cutoff_hz / sr).clamp(0.0001, 0.45);
        let cw = w.cos();
        let sw = w.sin();
        let alpha = sw / 2.0_f64.sqrt();
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cw) * 0.5) / a0,
            b1: (-(1.0 + cw)) / a0,
            b2: ((1.0 + cw) * 0.5) / a0,
            a1: (-2.0 * cw) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4Filter {
    s1: Biquad2,
    s2: Biquad2,
}

impl Lr4Filter {
    fn lowpass(cutoff_hz: f64, sr: f64) -> Self {
        Self {
            s1: Biquad2::lowpass(cutoff_hz, sr),
            s2: Biquad2::lowpass(cutoff_hz, sr),
        }
    }

    fn highpass(cutoff_hz: f64, sr: f64) -> Self {
        Self {
            s1: Biquad2::highpass(cutoff_hz, sr),
            s2: Biquad2::highpass(cutoff_hz, sr),
        }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        self.s2.process(self.s1.process(x))
    }
}

pub struct MultibandTransientDetector;

impl MultibandTransientDetector {
    pub fn detect(
        left: &[f32],
        right: &[f32],
        cfg: &MultibandTransientConfig,
    ) -> Result<Vec<MultibandTransient>, StretchError> {
        detect_multiband_transients(left, right, cfg)
    }
}

pub fn detect_multiband_transients(
    left: &[f32],
    right: &[f32],
    cfg: &MultibandTransientConfig,
) -> Result<Vec<MultibandTransient>, StretchError> {
    cfg.validate()?;
    let len = left.len().min(right.len());
    if len == 0 {
        return Err(StretchError::EmptySource);
    }

    let sr = f64::from(cfg.sample_rate_hz);
    let hop = ((HOP_MS / 1_000.0) * sr).round().max(1.0) as usize;
    let num_hops = len.div_ceil(hop);
    if num_hops < 3 {
        return Ok(Vec::new());
    }

    let mut lp_low = Lr4Filter::lowpass(LOW_CROSSOVER_HZ, sr);
    let mut hp_low = Lr4Filter::highpass(LOW_CROSSOVER_HZ, sr);
    let mut lp_high = Lr4Filter::lowpass(HIGH_CROSSOVER_HZ, sr);
    let mut hp_high = Lr4Filter::highpass(HIGH_CROSSOVER_HZ, sr);

    let mut env_low = vec![0.0_f64; num_hops];
    let mut env_mid = vec![0.0_f64; num_hops];
    let mut env_high = vec![0.0_f64; num_hops];
    let mut mono = vec![0.0_f64; len];

    for h in 0..num_hops {
        let start = h * hop;
        let end = (start + hop).min(len);
        let count = (end - start).max(1) as f64;
        let mut e_l = 0.0_f64;
        let mut e_m = 0.0_f64;
        let mut e_h = 0.0_f64;
        for i in start..end {
            let l = if left[i].is_finite() {
                f64::from(left[i])
            } else {
                0.0
            };
            let r = if right[i].is_finite() {
                f64::from(right[i])
            } else {
                0.0
            };
            let x = 0.5 * (l + r);
            mono[i] = x;
            let low = lp_low.process(x);
            let above_low = hp_low.process(x);
            let mid = lp_high.process(above_low);
            let high = hp_high.process(above_low);
            e_l += low * low;
            e_m += mid * mid;
            e_h += high * high;
        }
        env_low[h] = (e_l / count).sqrt();
        env_mid[h] = (e_m / count).sqrt();
        env_high[h] = (e_h / count).sqrt();
    }

    let mut flux_low = vec![0.0_f64; num_hops];
    let mut flux_mid = vec![0.0_f64; num_hops];
    let mut flux_high = vec![0.0_f64; num_hops];
    let mut combined = vec![0.0_f64; num_hops];

    for h in 1..num_hops {
        flux_low[h] = (env_low[h] - env_low[h - 1]).max(0.0) * cfg.low_weight;
        flux_mid[h] = (env_mid[h] - env_mid[h - 1]).max(0.0) * cfg.mid_weight;
        flux_high[h] = (env_high[h] - env_high[h - 1]).max(0.0) * cfg.high_weight;
        combined[h] = flux_low[h] + flux_mid[h] + flux_high[h];
    }

    let max_flux = combined.iter().copied().fold(0.0_f64, f64::max);
    if max_flux <= 1e-6 {
        return Ok(Vec::new());
    }

    let min_gap_frames = ((cfg.min_gap_ms / 1_000.0) * sr).round().max(1.0) as usize;
    let median_radius = 12_usize;
    let sens_scale = 3.2 - 2.4 * cfg.sensitivity;
    let noise_floor = max_flux * (0.14 - 0.10 * cfg.sensitivity).max(0.02);

    let mut transients = Vec::new();
    let mut last_frame: Option<usize> = None;

    for h in 1..num_hops - 1 {
        let val = combined[h];
        if val < combined[h - 1] || val < combined[h + 1] || val <= noise_floor {
            continue;
        }
        let win_start = h.saturating_sub(median_radius);
        let win_end = (h + median_radius + 1).min(num_hops);
        let mut window: Vec<f64> = combined[win_start..win_end].to_vec();
        window.sort_by(|a, b| a.total_cmp(b));
        let median = window[window.len() / 2];
        let threshold = (median * sens_scale + noise_floor).max(noise_floor);
        if val < threshold {
            continue;
        }

        let approx_frame = h * hop;
        let refined_frame = refine_onset_frame(&mono, approx_frame, hop * 2);

        if let Some(prev) = last_frame
            && refined_frame.saturating_sub(prev) < min_gap_frames
        {
            continue;
        }

        let band = if flux_low[h] >= flux_mid[h] && flux_low[h] >= flux_high[h] {
            TransientBand::Low
        } else if flux_mid[h] >= flux_high[h] {
            TransientBand::Mid
        } else {
            TransientBand::High
        };

        let confidence = (val / max_flux).clamp(0.0, 1.0);
        transients.push(MultibandTransient {
            sample_frame: refined_frame,
            band,
            confidence,
            strength: val,
        });
        last_frame = Some(refined_frame);
    }

    Ok(transients)
}

fn refine_onset_frame(mono: &[f64], approx_frame: usize, lookback: usize) -> usize {
    let start = approx_frame.saturating_sub(lookback);
    let end = (approx_frame + lookback).min(mono.len());
    if start >= end {
        return approx_frame.min(mono.len().saturating_sub(1));
    }
    let mut peak = 0.0_f64;
    for &s in &mono[start..end] {
        peak = peak.max(s.abs());
    }
    let onset_thresh = peak * 0.12;
    for (idx, &s) in mono[start..end].iter().enumerate() {
        if s.abs() >= onset_thresh {
            return start + idx;
        }
    }
    approx_frame
}
