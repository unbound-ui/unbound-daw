use std::f64::consts::FRAC_PI_2;

use crate::adaptive_music_rt_dsp::config::{CrossfadeCurveKind, sanitize_sample_f64};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGains {
    pub out_gain: f64,
    pub in_gain: f64,
}

#[inline]
pub fn evaluate_crossfade_gains(progress_norm: f64, curve: CrossfadeCurveKind) -> CrossfadeGains {
    let u = if progress_norm.is_finite() {
        progress_norm.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let (out_raw, in_raw) = match curve {
        CrossfadeCurveKind::EqualPowerCosSin => {
            let angle = u * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        CrossfadeCurveKind::Linear => (1.0 - u, u),
        CrossfadeCurveKind::Logarithmic => ((1.0 - u).sqrt(), u.sqrt()),
        CrossfadeCurveKind::SCurve => {
            let s = u * u * (3.0 - 2.0 * u);
            (1.0 - s, s)
        }
    };
    CrossfadeGains {
        out_gain: sanitize_sample_f64(out_raw),
        in_gain: sanitize_sample_f64(in_raw),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfaderState {
    active: bool,
    elapsed_samples: u32,
    duration_samples: u32,
    curve: CrossfadeCurveKind,
}

impl CrossfaderState {
    pub const fn new(default_curve: CrossfadeCurveKind) -> Self {
        Self {
            active: false,
            elapsed_samples: 0,
            duration_samples: 0,
            curve: default_curve,
        }
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.elapsed_samples = 0;
        self.duration_samples = 0;
    }

    pub fn start(&mut self, duration_samples: u32, curve: CrossfadeCurveKind) -> bool {
        self.curve = curve;
        self.elapsed_samples = 0;
        if duration_samples == 0 {
            self.active = false;
            self.duration_samples = 0;
            return false;
        }
        self.duration_samples = duration_samples;
        self.active = true;
        true
    }

    #[inline]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    #[inline]
    pub fn progress_norm(&self) -> f32 {
        if !self.active || self.duration_samples == 0 {
            return 0.0;
        }
        ((self.elapsed_samples as f64) / (self.duration_samples as f64)).clamp(0.0, 1.0) as f32
    }

    #[inline]
    pub fn next_gains(&mut self) -> (CrossfadeGains, bool) {
        if !self.active || self.duration_samples == 0 {
            self.active = false;
            return (
                CrossfadeGains {
                    out_gain: 0.0,
                    in_gain: 1.0,
                },
                true,
            );
        }
        let u = (self.elapsed_samples as f64) / (self.duration_samples as f64);
        let gains = evaluate_crossfade_gains(u, self.curve);
        self.elapsed_samples = self.elapsed_samples.saturating_add(1);
        let finished = self.elapsed_samples >= self.duration_samples;
        if finished {
            self.active = false;
        }
        (gains, finished)
    }
}
