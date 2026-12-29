use std::f64::consts::TAU;
use std::sync::Arc;

use crate::audio_clip::DecodedAudioAsset;

use super::params::GranularBuiltinSource;

pub const DEFAULT_ROOT_PITCH: u8 = 60;

#[derive(Debug, Clone, PartialEq)]
pub struct GranularSourceBuffer {
    left: Arc<[f32]>,
    right: Arc<[f32]>,
    sample_rate_hz: f64,
    root_pitch: u8,
}

impl GranularSourceBuffer {
    pub fn from_stereo_slices(
        left: &[f32],
        right: &[f32],
        sample_rate_hz: f64,
        root_pitch: u8,
    ) -> Self {
        let len = left.len().min(right.len());
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
            sample_rate_hz
        } else {
            48_000.0
        };
        if len == 0 {
            return Self::from_builtin(GranularBuiltinSource::HarmonicPad, sr, 2.0);
        }
        let mut clean_l = Vec::with_capacity(len);
        let mut clean_r = Vec::with_capacity(len);
        for i in 0..len {
            let l = if left[i].is_finite() {
                left[i].clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let r = if right[i].is_finite() {
                right[i].clamp(-1.0, 1.0)
            } else {
                0.0
            };
            clean_l.push(l);
            clean_r.push(r);
        }
        Self {
            left: Arc::from(clean_l),
            right: Arc::from(clean_r),
            sample_rate_hz: sr,
            root_pitch,
        }
    }

    pub fn from_decoded_asset(asset: &DecodedAudioAsset, root_pitch: u8) -> Self {
        let len = asset.left.len().min(asset.right.len());
        let sr = f64::from(asset.sample_rate_hz.max(8_000));
        if len == 0 {
            return Self::from_builtin(GranularBuiltinSource::HarmonicPad, sr, 2.0);
        }
        Self {
            left: Arc::clone(&asset.left),
            right: Arc::clone(&asset.right),
            sample_rate_hz: sr,
            root_pitch,
        }
    }

    pub fn from_builtin(
        kind: GranularBuiltinSource,
        sample_rate_hz: f64,
        duration_secs: f64,
    ) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
            sample_rate_hz
        } else {
            48_000.0
        };
        let dur = if duration_secs.is_finite() {
            duration_secs.clamp(0.1, 30.0)
        } else {
            2.0
        };
        let frames = ((sr * dur).round() as usize).max(256);
        let mut left = Vec::with_capacity(frames);
        let mut right = Vec::with_capacity(frames);

        let root_pitch = match kind {
            GranularBuiltinSource::PureSine440 => 69,
            GranularBuiltinSource::HarmonicPad
            | GranularBuiltinSource::BellChord
            | GranularBuiltinSource::WarmSaw => DEFAULT_ROOT_PITCH,
        };

        for i in 0..frames {
            let t = (i as f64) / sr;
            let (sl, sr_sample) = match kind {
                GranularBuiltinSource::HarmonicPad => {
                    let base = 261.625_565_300_598_6;
                    let mod_l = 0.5 + 0.5 * (TAU * 0.35 * t).sin();
                    let mod_r = 0.5 + 0.5 * (TAU * 0.35 * t + 1.1).sin();
                    let l = 0.45 * (TAU * base * t).sin()
                        + 0.25 * (TAU * base * 1.5 * t + 0.2).sin()
                        + 0.15 * mod_l * (TAU * base * 2.0 * t).sin()
                        + 0.08 * (TAU * base * 3.0 * t + 0.4).sin();
                    let r = 0.45 * (TAU * base * 1.002 * t + 0.3).sin()
                        + 0.25 * (TAU * base * 1.498 * t + 0.7).sin()
                        + 0.15 * mod_r * (TAU * base * 2.003 * t).sin()
                        + 0.08 * (TAU * base * 2.997 * t + 0.9).sin();
                    (l, r)
                }
                GranularBuiltinSource::BellChord => {
                    let base = 261.625_565_300_598_6;
                    let env = (-1.1 * t).exp() * 0.65 + 0.35;
                    let l = env
                        * (0.42 * (TAU * base * t).sin()
                            + 0.28 * (TAU * base * 2.756 * t).sin()
                            + 0.16 * (TAU * base * 5.404 * t).sin());
                    let r = env
                        * (0.42 * (TAU * base * 1.0015 * t + 0.4).sin()
                            + 0.28 * (TAU * base * 2.759 * t + 0.2).sin()
                            + 0.16 * (TAU * base * 5.409 * t + 0.8).sin());
                    (l, r)
                }
                GranularBuiltinSource::WarmSaw => {
                    let base = 261.625_565_300_598_6;
                    let mut sum_l = 0.0;
                    let mut sum_r = 0.0;
                    for h in 1..=8 {
                        let hf = f64::from(h);
                        let amp = 0.55 / hf;
                        sum_l += amp * (TAU * base * hf * t).sin();
                        sum_r += amp * (TAU * base * 1.003 * hf * t + 0.15 * hf).sin();
                    }
                    (sum_l, sum_r)
                }
                GranularBuiltinSource::PureSine440 => {
                    let s = 0.8 * (TAU * 440.0 * t).sin();
                    (s, s)
                }
            };
            left.push(sl.clamp(-0.98, 0.98) as f32);
            right.push(sr_sample.clamp(-0.98, 0.98) as f32);
        }

        Self {
            left: Arc::from(left),
            right: Arc::from(right),
            sample_rate_hz: sr,
            root_pitch,
        }
    }

    #[inline]
    pub fn frame_count(&self) -> usize {
        self.left.len().min(self.right.len())
    }

    #[inline]
    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    #[inline]
    pub const fn root_pitch(&self) -> u8 {
        self.root_pitch
    }

    #[inline]
    pub fn sample_hermite_stereo(&self, pos_frames: f64) -> (f64, f64) {
        let len = self.frame_count();
        if len == 0 || !pos_frames.is_finite() {
            return (0.0, 0.0);
        }
        if len == 1 {
            return (f64::from(self.left[0]), f64::from(self.right[0]));
        }

        let len_f = len as f64;
        let wrapped = pos_frames.rem_euclid(len_f);
        let idx1 = (wrapped.floor() as usize).min(len - 1);
        let frac = (wrapped - (idx1 as f64)).clamp(0.0, 1.0);

        let idx0 = if idx1 == 0 { len - 1 } else { idx1 - 1 };
        let idx2 = if idx1 + 1 >= len { 0 } else { idx1 + 1 };
        let idx3 = if idx2 + 1 >= len { 0 } else { idx2 + 1 };

        let l = hermite4(
            f64::from(self.left[idx0]),
            f64::from(self.left[idx1]),
            f64::from(self.left[idx2]),
            f64::from(self.left[idx3]),
            frac,
        );
        let r = hermite4(
            f64::from(self.right[idx0]),
            f64::from(self.right[idx1]),
            f64::from(self.right[idx2]),
            f64::from(self.right[idx3]),
            frac,
        );
        (l, r)
    }
}

#[inline]
fn hermite4(y0: f64, y1: f64, y2: f64, y3: f64, x: f64) -> f64 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * x + c2) * x + c1) * x + c0
}
