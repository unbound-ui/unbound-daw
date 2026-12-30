use std::f64::consts::PI;

pub const GRANMORPH_WINDOW_LUT_LEN: usize = 2048;
pub const GRANMORPH_TUKEY_TIERS: usize = 8;
pub const GRANMORPH_GAUSSIAN_TIERS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GrainWindowKind {
    #[default]
    Hann,
    Tukey,
    Blackman,
    Gaussian,
}

#[derive(Debug, Clone)]
pub struct WindowLutBank {
    hann: Vec<f32>,
    blackman: Vec<f32>,
    tukey: Vec<Vec<f32>>,
    gaussian: Vec<Vec<f32>>,
}

impl WindowLutBank {
    pub fn new() -> Self {
        let mut hann = vec![0.0_f32; GRANMORPH_WINDOW_LUT_LEN];
        let mut blackman = vec![0.0_f32; GRANMORPH_WINDOW_LUT_LEN];
        let denom = (GRANMORPH_WINDOW_LUT_LEN - 1) as f64;

        for idx in 0..GRANMORPH_WINDOW_LUT_LEN {
            let u = (idx as f64) / denom;
            let h = 0.5 * (1.0 - (2.0 * PI * u).cos());
            let b = 0.42 - 0.5 * (2.0 * PI * u).cos() + 0.08 * (4.0 * PI * u).cos();
            hann[idx] = if idx == 0 || idx == GRANMORPH_WINDOW_LUT_LEN - 1 {
                0.0
            } else {
                h.clamp(0.0, 1.0) as f32
            };
            blackman[idx] = if idx == 0 || idx == GRANMORPH_WINDOW_LUT_LEN - 1 {
                0.0
            } else {
                b.clamp(0.0, 1.0) as f32
            };
        }

        let mut tukey = Vec::with_capacity(GRANMORPH_TUKEY_TIERS);
        for tier in 0..GRANMORPH_TUKEY_TIERS {
            let alpha = 0.1 + 0.9 * (tier as f64) / ((GRANMORPH_TUKEY_TIERS - 1) as f64);
            let mut lut = vec![0.0_f32; GRANMORPH_WINDOW_LUT_LEN];
            let half_alpha = 0.5 * alpha;
            for (idx, slot) in lut.iter_mut().enumerate() {
                if idx == 0 || idx == GRANMORPH_WINDOW_LUT_LEN - 1 {
                    *slot = 0.0;
                    continue;
                }
                let u = (idx as f64) / denom;
                let v = if u < half_alpha {
                    0.5 * (1.0 - (PI * u / half_alpha).cos())
                } else if u > 1.0 - half_alpha {
                    0.5 * (1.0 - (PI * (1.0 - u) / half_alpha).cos())
                } else {
                    1.0
                };
                *slot = v.clamp(0.0, 1.0) as f32;
            }
            tukey.push(lut);
        }

        let mut gaussian = Vec::with_capacity(GRANMORPH_GAUSSIAN_TIERS);
        for tier in 0..GRANMORPH_GAUSSIAN_TIERS {
            let sigma = 0.38 + 0.24 * (tier as f64) / ((GRANMORPH_GAUSSIAN_TIERS - 1) as f64);
            let half_sigma = 0.5 * sigma;
            let edge = (-0.5 * (0.5 / half_sigma).powi(2)).exp();
            let scale = 1.0 / (1.0 - edge).max(1e-12);
            let mut lut = vec![0.0_f32; GRANMORPH_WINDOW_LUT_LEN];
            for (idx, slot) in lut.iter_mut().enumerate() {
                if idx == 0 || idx == GRANMORPH_WINDOW_LUT_LEN - 1 {
                    *slot = 0.0;
                    continue;
                }
                let u = (idx as f64) / denom;
                let centered = (u - 0.5) / half_sigma;
                let raw = (-0.5 * centered * centered).exp();
                let normalized = ((raw - edge) * scale).clamp(0.0, 1.0);
                *slot = normalized as f32;
            }
            gaussian.push(lut);
        }

        Self {
            hann,
            blackman,
            tukey,
            gaussian,
        }
    }

    #[inline]
    pub fn evaluate(&self, kind: GrainWindowKind, shape: f64, u: f64) -> f64 {
        if !u.is_finite() || u <= 0.0 || u >= 1.0 {
            return 0.0;
        }
        let safe_shape = if shape.is_finite() {
            shape.clamp(0.0, 1.0)
        } else {
            0.5
        };
        match kind {
            GrainWindowKind::Hann => sample_lut_linear(&self.hann, u),
            GrainWindowKind::Blackman => sample_lut_linear(&self.blackman, u),
            GrainWindowKind::Tukey => {
                let tier_pos = safe_shape * ((GRANMORPH_TUKEY_TIERS - 1) as f64);
                let lo = (tier_pos.floor() as usize).min(GRANMORPH_TUKEY_TIERS - 1);
                let hi = (lo + 1).min(GRANMORPH_TUKEY_TIERS - 1);
                let frac = tier_pos - (lo as f64);
                let a = sample_lut_linear(&self.tukey[lo], u);
                let b = sample_lut_linear(&self.tukey[hi], u);
                a + (b - a) * frac
            }
            GrainWindowKind::Gaussian => {
                let tier_pos = safe_shape * ((GRANMORPH_GAUSSIAN_TIERS - 1) as f64);
                let lo = (tier_pos.floor() as usize).min(GRANMORPH_GAUSSIAN_TIERS - 1);
                let hi = (lo + 1).min(GRANMORPH_GAUSSIAN_TIERS - 1);
                let frac = tier_pos - (lo as f64);
                let a = sample_lut_linear(&self.gaussian[lo], u);
                let b = sample_lut_linear(&self.gaussian[hi], u);
                a + (b - a) * frac
            }
        }
    }
}

impl Default for WindowLutBank {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn sample_lut_linear(lut: &[f32], u: f64) -> f64 {
    let max_idx = lut.len().saturating_sub(1);
    if max_idx == 0 {
        return 0.0;
    }
    let pos = u.clamp(0.0, 1.0) * (max_idx as f64);
    let idx0 = (pos.floor() as usize).min(max_idx);
    let idx1 = (idx0 + 1).min(max_idx);
    let frac = pos - (idx0 as f64);
    let a = f64::from(lut[idx0]);
    let b = f64::from(lut[idx1]);
    a + (b - a) * frac
}
