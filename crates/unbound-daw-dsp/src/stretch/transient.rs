use unbound_daw_core::audio_clip::{
    MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};

use super::StretchError;

const HIGH_SR_THRESHOLD_HZ: u32 = 48_000;
const DEFAULT_FRAME_SIZE_LOW_SR: usize = 256;
const DEFAULT_FRAME_SIZE_HIGH_SR: usize = 512;
const DEFAULT_SENSITIVITY: f64 = 2.2;
const DEFAULT_MIN_GAP_MS: f64 = 35.0;
const DEFAULT_HF_WEIGHT: f64 = 0.65;
const DEFAULT_NOISE_FLOOR: f64 = 1e-4;
const ADAPTIVE_WINDOW_HOPS: usize = 4;
const ONSET_PEAK_THRESHOLD_RATIO: f64 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientDetectorConfig {
    pub sample_rate_hz: u32,
    pub frame_size: usize,
    pub hop_size: usize,
    pub sensitivity: f64,
    pub min_gap_ms: f64,
    pub hf_weight: f64,
    pub noise_floor: f64,
}

impl TransientDetectorConfig {
    pub fn new(sample_rate_hz: u32) -> Result<Self, StretchError> {
        if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ)
            .contains(&sample_rate_hz)
        {
            return Err(StretchError::InvalidSampleRate { sample_rate_hz });
        }
        let frame_size = if sample_rate_hz > HIGH_SR_THRESHOLD_HZ {
            DEFAULT_FRAME_SIZE_HIGH_SR
        } else {
            DEFAULT_FRAME_SIZE_LOW_SR
        };
        let hop_size = (frame_size / 2).max(1);
        Ok(Self {
            sample_rate_hz,
            frame_size,
            hop_size,
            sensitivity: DEFAULT_SENSITIVITY,
            min_gap_ms: DEFAULT_MIN_GAP_MS,
            hf_weight: DEFAULT_HF_WEIGHT,
            noise_floor: DEFAULT_NOISE_FLOOR,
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
        if self.frame_size < 16 || self.frame_size > 4096 {
            return Err(StretchError::InvalidWindowLen {
                window_len: self.frame_size,
            });
        }
        if self.hop_size == 0 || self.hop_size > self.frame_size {
            return Err(StretchError::InvalidParameter {
                name: "hop_size",
                value: self.hop_size as f64,
            });
        }
        if !self.sensitivity.is_finite() || self.sensitivity <= 0.0 {
            return Err(StretchError::InvalidParameter {
                name: "sensitivity",
                value: self.sensitivity,
            });
        }
        if !self.min_gap_ms.is_finite() || self.min_gap_ms < 0.0 {
            return Err(StretchError::InvalidParameter {
                name: "min_gap_ms",
                value: self.min_gap_ms,
            });
        }
        if !self.hf_weight.is_finite() || !(0.0..=1.0).contains(&self.hf_weight) {
            return Err(StretchError::InvalidParameter {
                name: "hf_weight",
                value: self.hf_weight,
            });
        }
        if !self.noise_floor.is_finite() || self.noise_floor < 0.0 {
            return Err(StretchError::InvalidParameter {
                name: "noise_floor",
                value: self.noise_floor,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientMarker {
    pub sample_frame: usize,
    pub strength: f64,
    pub hf_flux: f64,
}

pub fn detect_transients(
    left: &[f32],
    right: &[f32],
    config: &TransientDetectorConfig,
) -> Result<Vec<TransientMarker>, StretchError> {
    config.validate()?;
    let len = left.len().min(right.len());
    if len < config.frame_size {
        return Ok(Vec::new());
    }

    let num_hops = ((len - config.frame_size) / config.hop_size) + 1;
    let mut novelty = vec![0.0_f64; num_hops];
    let mut hf_flux_series = vec![0.0_f64; num_hops];

    let mut prev_bb_rms = 0.0_f64;
    let mut prev_hf_rms = 0.0_f64;
    let inv_frame = 1.0 / (config.frame_size as f64);

    for hop_idx in 0..num_hops {
        let start = hop_idx * config.hop_size;
        let end = start + config.frame_size;
        let mut bb_sum = 0.0_f64;
        let mut hf_sum = 0.0_f64;
        let mut prev_mono = if start > 0 {
            mono_at(left, right, start - 1)
        } else {
            0.0
        };

        for idx in start..end {
            let m = mono_at(left, right, idx);
            bb_sum += m * m;
            let diff = m - prev_mono;
            hf_sum += diff * diff;
            prev_mono = m;
        }

        let bb_rms = (bb_sum * inv_frame).sqrt();
        let hf_rms = (hf_sum * inv_frame).sqrt();

        let bb_flux = (bb_rms - prev_bb_rms).max(0.0);
        let hf_flux = (hf_rms - prev_hf_rms).max(0.0);
        hf_flux_series[hop_idx] = hf_flux;
        novelty[hop_idx] = (1.0 - config.hf_weight) * bb_flux + config.hf_weight * hf_flux;

        prev_bb_rms = bb_rms;
        prev_hf_rms = hf_rms;
    }

    let min_gap_frames = ((config.min_gap_ms / 1_000.0) * f64::from(config.sample_rate_hz))
        .round()
        .max(1.0) as usize;

    let mut markers: Vec<TransientMarker> = Vec::new();
    for hop_idx in 0..num_hops {
        let val = novelty[hop_idx];
        if val <= config.noise_floor {
            continue;
        }
        let is_left_ok = hop_idx == 0 || val >= novelty[hop_idx - 1];
        let is_right_ok = hop_idx + 1 >= num_hops || val > novelty[hop_idx + 1];
        if !is_left_ok || !is_right_ok {
            continue;
        }

        let win_start = hop_idx.saturating_sub(ADAPTIVE_WINDOW_HOPS);
        let win_end = (hop_idx + ADAPTIVE_WINDOW_HOPS + 1).min(num_hops);
        let mut local_sum = 0.0_f64;
        let mut local_count = 0usize;
        for (j, &n) in novelty[win_start..win_end].iter().enumerate() {
            if win_start + j != hop_idx {
                local_sum += n;
                local_count += 1;
            }
        }
        let local_mean = if local_count > 0 {
            local_sum / (local_count as f64)
        } else {
            0.0
        };
        let threshold = local_mean * config.sensitivity + config.noise_floor;
        if val <= threshold {
            continue;
        }

        let refined = refine_onset_frame(
            left,
            right,
            len,
            hop_idx * config.hop_size,
            config.frame_size,
        );
        let strength = val / threshold.max(1e-12);
        let candidate = TransientMarker {
            sample_frame: refined,
            strength,
            hf_flux: hf_flux_series[hop_idx],
        };

        if let Some(last) = markers.last_mut()
            && refined.saturating_sub(last.sample_frame) < min_gap_frames
        {
            if candidate.strength > last.strength {
                *last = candidate;
            }
            continue;
        }
        markers.push(candidate);
    }

    Ok(markers)
}

fn refine_onset_frame(
    left: &[f32],
    right: &[f32],
    len: usize,
    hop_start: usize,
    frame_size: usize,
) -> usize {
    let end = (hop_start + frame_size).min(len);
    let mut peak_abs = 0.0_f64;
    for idx in hop_start..end {
        let amp = mono_at(left, right, idx).abs();
        if amp > peak_abs {
            peak_abs = amp;
        }
    }
    if peak_abs <= 1e-9 {
        return hop_start;
    }
    let trigger = peak_abs * ONSET_PEAK_THRESHOLD_RATIO;
    for idx in hop_start..end {
        if mono_at(left, right, idx).abs() >= trigger {
            return idx;
        }
    }
    hop_start
}

fn mono_at(left: &[f32], right: &[f32], idx: usize) -> f64 {
    let l = f64::from(left[idx]);
    let r = f64::from(right[idx]);
    let sl = if l.is_finite() { l } else { 0.0 };
    let sr = if r.is_finite() { r } else { 0.0 };
    0.5 * (sl + sr)
}
