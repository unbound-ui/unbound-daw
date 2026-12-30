use std::f64::consts::TAU;

use crate::numeric_stability::sanitize_and_flush_f64;

pub const BODY_FORMANT_COUNT: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WaveguideBodyPreset {
    #[default]
    AcousticWood,
    SpruceTop,
    BambooTube,
    Bypass,
}

#[derive(Debug, Clone, Copy)]
struct FormantSpec {
    freq_hz: f64,
    q: f64,
    gain: f64,
}

#[derive(Debug, Clone, Copy, Default)]
struct FormantBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl FormantBiquad {
    fn configure_bandpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64, gain: f64) {
        let sr = sample_rate.max(8_000.0);
        let fc = freq_hz.clamp(40.0, sr * 0.44);
        let safe_q = q.clamp(0.6, 24.0);
        let safe_gain = gain.clamp(0.0, 2.0);

        let omega = TAU * fc / sr;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0.max(1e-12);

        self.b0 = (alpha * safe_gain) * inv_a0;
        self.b1 = 0.0;
        self.b2 = (-alpha * safe_gain) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_and_flush_f64(input);
        let y = self.b0 * x + self.z1;
        let next_z1 = self.b1 * x - self.a1 * y + self.z2;
        let next_z2 = self.b2 * x - self.a2 * y;
        self.z1 = sanitize_and_flush_f64(next_z1);
        self.z2 = sanitize_and_flush_f64(next_z2);
        sanitize_and_flush_f64(y)
    }
}

#[derive(Debug, Clone)]
pub struct AcousticBodyFilter {
    sample_rate: f64,
    preset: WaveguideBodyPreset,
    size_scale: f64,
    left_bank: [FormantBiquad; BODY_FORMANT_COUNT],
    right_bank: [FormantBiquad; BODY_FORMANT_COUNT],
}

impl AcousticBodyFilter {
    pub fn new(sample_rate: f64, preset: WaveguideBodyPreset) -> Self {
        let sr = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 192_000.0)
        } else {
            48_000.0
        };
        let mut body = Self {
            sample_rate: sr,
            preset,
            size_scale: 1.0,
            left_bank: [FormantBiquad::default(); BODY_FORMANT_COUNT],
            right_bank: [FormantBiquad::default(); BODY_FORMANT_COUNT],
        };
        body.rebuild_coefficients();
        body
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 192_000.0)
        } else {
            48_000.0
        };
        self.rebuild_coefficients();
    }

    pub fn set_preset_and_size(&mut self, preset: WaveguideBodyPreset, size_scale: f64) {
        let safe_size = if size_scale.is_finite() {
            size_scale.clamp(0.5, 1.5)
        } else {
            1.0
        };
        if self.preset != preset || (self.size_scale - safe_size).abs() > 1e-4 {
            self.preset = preset;
            self.size_scale = safe_size;
            self.rebuild_coefficients();
        }
    }

    pub fn reset(&mut self) {
        for f in &mut self.left_bank {
            f.reset();
        }
        for f in &mut self.right_bank {
            f.reset();
        }
    }

    #[inline]
    pub fn process_stereo(&mut self, in_l: f64, in_r: f64, mix: f64) -> (f64, f64) {
        let safe_l = sanitize_and_flush_f64(in_l);
        let safe_r = sanitize_and_flush_f64(in_r);
        let safe_mix = if mix.is_finite() {
            mix.clamp(0.0, 1.0)
        } else {
            0.0
        };

        if self.preset == WaveguideBodyPreset::Bypass || safe_mix <= 1e-6 {
            return (safe_l, safe_r);
        }

        let mut wet_l = 0.0_f64;
        let mut wet_r = 0.0_f64;
        for i in 0..BODY_FORMANT_COUNT {
            wet_l += self.left_bank[i].process(safe_l);
            wet_r += self.right_bank[i].process(safe_r);
        }

        let dry = 1.0 - safe_mix * 0.55;
        let out_l = sanitize_and_flush_f64(safe_l * dry + wet_l * safe_mix * 0.62);
        let out_r = sanitize_and_flush_f64(safe_r * dry + wet_r * safe_mix * 0.62);
        (out_l, out_r)
    }

    fn rebuild_coefficients(&mut self) {
        let specs = preset_formants(self.preset);
        let freq_mult = 1.0 / self.size_scale.clamp(0.5, 1.5);
        for (i, spec) in specs.iter().enumerate() {
            let f_l = spec.freq_hz * freq_mult;
            let f_r = spec.freq_hz * freq_mult * (1.0 + if i % 2 == 0 { 0.014 } else { -0.012 });
            self.left_bank[i].configure_bandpass(self.sample_rate, f_l, spec.q, spec.gain);
            self.right_bank[i].configure_bandpass(self.sample_rate, f_r, spec.q, spec.gain);
        }
    }
}

const fn preset_formants(preset: WaveguideBodyPreset) -> [FormantSpec; BODY_FORMANT_COUNT] {
    match preset {
        WaveguideBodyPreset::AcousticWood => [
            FormantSpec {
                freq_hz: 102.0,
                q: 4.5,
                gain: 0.45,
            },
            FormantSpec {
                freq_hz: 215.0,
                q: 5.2,
                gain: 0.55,
            },
            FormantSpec {
                freq_hz: 430.0,
                q: 6.0,
                gain: 0.48,
            },
            FormantSpec {
                freq_hz: 860.0,
                q: 5.5,
                gain: 0.36,
            },
            FormantSpec {
                freq_hz: 1620.0,
                q: 4.8,
                gain: 0.28,
            },
            FormantSpec {
                freq_hz: 3150.0,
                q: 4.0,
                gain: 0.20,
            },
        ],
        WaveguideBodyPreset::SpruceTop => [
            FormantSpec {
                freq_hz: 118.0,
                q: 5.0,
                gain: 0.40,
            },
            FormantSpec {
                freq_hz: 258.0,
                q: 5.8,
                gain: 0.52,
            },
            FormantSpec {
                freq_hz: 525.0,
                q: 6.4,
                gain: 0.50,
            },
            FormantSpec {
                freq_hz: 1080.0,
                q: 5.6,
                gain: 0.42,
            },
            FormantSpec {
                freq_hz: 2180.0,
                q: 4.6,
                gain: 0.34,
            },
            FormantSpec {
                freq_hz: 4050.0,
                q: 3.8,
                gain: 0.24,
            },
        ],
        WaveguideBodyPreset::BambooTube => [
            FormantSpec {
                freq_hz: 275.0,
                q: 7.0,
                gain: 0.50,
            },
            FormantSpec {
                freq_hz: 640.0,
                q: 7.5,
                gain: 0.46,
            },
            FormantSpec {
                freq_hz: 1260.0,
                q: 6.8,
                gain: 0.40,
            },
            FormantSpec {
                freq_hz: 2380.0,
                q: 6.0,
                gain: 0.32,
            },
            FormantSpec {
                freq_hz: 3850.0,
                q: 5.2,
                gain: 0.24,
            },
            FormantSpec {
                freq_hz: 5600.0,
                q: 4.5,
                gain: 0.16,
            },
        ],
        WaveguideBodyPreset::Bypass => [
            FormantSpec {
                freq_hz: 200.0,
                q: 2.0,
                gain: 0.0,
            },
            FormantSpec {
                freq_hz: 400.0,
                q: 2.0,
                gain: 0.0,
            },
            FormantSpec {
                freq_hz: 800.0,
                q: 2.0,
                gain: 0.0,
            },
            FormantSpec {
                freq_hz: 1600.0,
                q: 2.0,
                gain: 0.0,
            },
            FormantSpec {
                freq_hz: 3200.0,
                q: 2.0,
                gain: 0.0,
            },
            FormantSpec {
                freq_hz: 6400.0,
                q: 2.0,
                gain: 0.0,
            },
        ],
    }
}
