use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use super::RecordingDspError;

pub const DEFAULT_SOFT_CLIP_THRESHOLD_DBFS: f32 = -0.3;
const MAX_OUTPUT_CEILING: f64 = 0.988;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HpfCutoff {
    #[default]
    Off,
    Hz80,
    Hz120,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct InputSafetyConfig {
    pub sample_rate_hz: u32,
    pub polarity_invert: bool,
    pub mono_sum: bool,
    pub hpf: HpfCutoff,
    pub input_trim_db: f32,
    pub soft_clip_enabled: bool,
    pub soft_clip_threshold_dbfs: f32,
}

impl InputSafetyConfig {
    pub fn new(sample_rate_hz: u32) -> Result<Self, RecordingDspError> {
        if !(8_000..=192_000).contains(&sample_rate_hz) {
            return Err(RecordingDspError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            sample_rate_hz,
            polarity_invert: false,
            mono_sum: false,
            hpf: HpfCutoff::Hz80,
            input_trim_db: 0.0,
            soft_clip_enabled: true,
            soft_clip_threshold_dbfs: DEFAULT_SOFT_CLIP_THRESHOLD_DBFS,
        })
    }

    pub fn validate(&self) -> Result<(), RecordingDspError> {
        if !(8_000..=192_000).contains(&self.sample_rate_hz) {
            return Err(RecordingDspError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.input_trim_db.is_finite() || !(-24.0..=24.0).contains(&self.input_trim_db) {
            return Err(RecordingDspError::InvalidParameter {
                name: "input_trim_db",
                value: f64::from(self.input_trim_db),
            });
        }
        if !self.soft_clip_threshold_dbfs.is_finite()
            || !(-12.0..=0.0).contains(&self.soft_clip_threshold_dbfs)
        {
            return Err(RecordingDspError::InvalidParameter {
                name: "soft_clip_threshold_dbfs",
                value: f64::from(self.soft_clip_threshold_dbfs),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn butterworth_hpf(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * PI * (cutoff_hz / sample_rate_hz).clamp(0.0001, 0.45);
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0_f64.sqrt());
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w) * 0.5) / a0,
            b1: (-(1.0 + cos_w)) / a0,
            b2: ((1.0 + cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * out + self.z2;
        self.z2 = self.b2 * input - self.a2 * out;
        out
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct InputSafetyGuard {
    config: InputSafetyConfig,
    hpf_l: BiquadState,
    hpf_r: BiquadState,
    trim_linear: f64,
    clip_threshold_linear: f64,
    clipped_sample_count: u64,
}

impl InputSafetyGuard {
    pub fn new(config: InputSafetyConfig) -> Result<Self, RecordingDspError> {
        config.validate()?;
        let (hpf_l, hpf_r) = build_hpf_pair(config.hpf, config.sample_rate_hz);
        let trim_linear = 10.0_f64.powf(f64::from(config.input_trim_db) / 20.0);
        let clip_threshold_linear =
            10.0_f64.powf(f64::from(config.soft_clip_threshold_dbfs) / 20.0);
        Ok(Self {
            config,
            hpf_l,
            hpf_r,
            trim_linear,
            clip_threshold_linear,
            clipped_sample_count: 0,
        })
    }

    #[must_use]
    pub const fn clipped_sample_count(&self) -> u64 {
        self.clipped_sample_count
    }

    pub fn reset(&mut self) {
        self.hpf_l.reset();
        self.hpf_r.reset();
        self.clipped_sample_count = 0;
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let len = left.len().min(right.len());
        let polarity = if self.config.polarity_invert {
            -1.0_f64
        } else {
            1.0_f64
        };
        let use_hpf = self.config.hpf != HpfCutoff::Off;
        let knee_start = self.clip_threshold_linear * 0.90;
        let headroom = (MAX_OUTPUT_CEILING - knee_start).max(1e-4);

        for i in 0..len {
            let mut l = if left[i].is_finite() {
                f64::from(left[i])
            } else {
                0.0
            };
            let mut r = if right[i].is_finite() {
                f64::from(right[i])
            } else {
                0.0
            };

            if self.config.mono_sum {
                let mono = 0.5 * (l + r);
                l = mono;
                r = mono;
            }

            l *= polarity * self.trim_linear;
            r *= polarity * self.trim_linear;

            if use_hpf {
                l = self.hpf_l.process(l);
                r = self.hpf_r.process(r);
            }

            if self.config.soft_clip_enabled {
                let (cl, clipped_l) = apply_soft_clip(l, knee_start, headroom);
                let (cr, clipped_r) = apply_soft_clip(r, knee_start, headroom);
                if clipped_l {
                    self.clipped_sample_count = self.clipped_sample_count.saturating_add(1);
                }
                if clipped_r {
                    self.clipped_sample_count = self.clipped_sample_count.saturating_add(1);
                }
                l = cl;
                r = cr;
            }

            left[i] = if l.is_finite() { l as f32 } else { 0.0 };
            right[i] = if r.is_finite() { r as f32 } else { 0.0 };
        }
    }
}

fn build_hpf_pair(hpf: HpfCutoff, sample_rate_hz: u32) -> (BiquadState, BiquadState) {
    let sr = f64::from(sample_rate_hz);
    match hpf {
        HpfCutoff::Off => (BiquadState::default(), BiquadState::default()),
        HpfCutoff::Hz80 => (
            BiquadState::butterworth_hpf(80.0, sr),
            BiquadState::butterworth_hpf(80.0, sr),
        ),
        HpfCutoff::Hz120 => (
            BiquadState::butterworth_hpf(120.0, sr),
            BiquadState::butterworth_hpf(120.0, sr),
        ),
    }
}

#[inline]
fn apply_soft_clip(sample: f64, knee_start: f64, headroom: f64) -> (f64, bool) {
    let mag = sample.abs();
    if mag <= knee_start {
        return (sample, false);
    }
    let excess = (mag - knee_start) / headroom;
    let shaped = knee_start + headroom * excess.tanh();
    (sample.signum() * shaped.min(MAX_OUTPUT_CEILING), true)
}
