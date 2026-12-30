use std::f64::consts::PI;

use super::sanitize_f64;

const VOWEL_COUNT: usize = 5;
const FORMANT_COUNT: usize = 3;

const VOWEL_FORMANTS: [[FormantBand; FORMANT_COUNT]; VOWEL_COUNT] = [
    [
        FormantBand {
            freq_hz: 730.0,
            bandwidth_hz: 90.0,
            gain: 1.0,
        },
        FormantBand {
            freq_hz: 1_090.0,
            bandwidth_hz: 110.0,
            gain: 0.8,
        },
        FormantBand {
            freq_hz: 2_440.0,
            bandwidth_hz: 170.0,
            gain: 0.45,
        },
    ],
    [
        FormantBand {
            freq_hz: 530.0,
            bandwidth_hz: 75.0,
            gain: 1.0,
        },
        FormantBand {
            freq_hz: 1_840.0,
            bandwidth_hz: 100.0,
            gain: 0.78,
        },
        FormantBand {
            freq_hz: 2_480.0,
            bandwidth_hz: 160.0,
            gain: 0.45,
        },
    ],
    [
        FormantBand {
            freq_hz: 270.0,
            bandwidth_hz: 60.0,
            gain: 1.0,
        },
        FormantBand {
            freq_hz: 2_290.0,
            bandwidth_hz: 100.0,
            gain: 0.72,
        },
        FormantBand {
            freq_hz: 3_010.0,
            bandwidth_hz: 180.0,
            gain: 0.42,
        },
    ],
    [
        FormantBand {
            freq_hz: 570.0,
            bandwidth_hz: 80.0,
            gain: 1.0,
        },
        FormantBand {
            freq_hz: 840.0,
            bandwidth_hz: 95.0,
            gain: 0.75,
        },
        FormantBand {
            freq_hz: 2_410.0,
            bandwidth_hz: 160.0,
            gain: 0.4,
        },
    ],
    [
        FormantBand {
            freq_hz: 300.0,
            bandwidth_hz: 65.0,
            gain: 1.0,
        },
        FormantBand {
            freq_hz: 870.0,
            bandwidth_hz: 95.0,
            gain: 0.72,
        },
        FormantBand {
            freq_hz: 2_240.0,
            bandwidth_hz: 160.0,
            gain: 0.38,
        },
    ],
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FormantBand {
    pub freq_hz: f64,
    pub bandwidth_hz: f64,
    pub gain: f64,
}

fn safe_sample_rate(sample_rate: f64) -> f64 {
    if sample_rate.is_finite() {
        sample_rate.clamp(8_000.0, 384_000.0)
    } else {
        48_000.0
    }
}

fn enforce_formant_order(bands: &mut [FormantBand; FORMANT_COUNT], max_freq: f64) {
    let min_gap = (max_freq * 0.015).clamp(20.0, 80.0);
    let f2_cap = max_freq;
    let f1_cap = (f2_cap - min_gap).max(80.0);
    let f0_cap = (f1_cap - min_gap).max(40.0);

    bands[0].freq_hz = bands[0].freq_hz.clamp(20.0, f0_cap);
    bands[1].freq_hz = bands[1].freq_hz.clamp(bands[0].freq_hz + min_gap, f1_cap);
    bands[2].freq_hz = bands[2].freq_hz.clamp(bands[1].freq_hz + min_gap, f2_cap);

    for band in bands.iter_mut() {
        band.bandwidth_hz = band.bandwidth_hz.clamp(20.0, 2_000.0);
        band.gain = band.gain.clamp(0.0, 2.0);
    }
}

fn scale_and_clamp_bands(
    mut bands: [FormantBand; FORMANT_COUNT],
    cutoff_hz: f64,
    sample_rate: f64,
) -> [FormantBand; FORMANT_COUNT] {
    let sr = safe_sample_rate(sample_rate);
    let max_freq = (sr * 0.45).max(300.0);
    let cutoff = if cutoff_hz.is_finite() {
        cutoff_hz
    } else {
        1_000.0
    };
    let scale = (cutoff / 1_000.0).clamp(0.45, 2.2);

    for band in &mut bands {
        band.freq_hz *= scale;
        band.bandwidth_hz *= scale;
    }

    enforce_formant_order(&mut bands, max_freq);
    bands
}

pub(crate) fn evaluate_vowel_formants(vowel_morph: f64, sample_rate: f64) -> [FormantBand; 3] {
    let sr = safe_sample_rate(sample_rate);
    let max_freq = (sr * 0.45).max(300.0);
    let morph = if vowel_morph.is_finite() {
        vowel_morph.clamp(0.0, 4.0)
    } else {
        0.0
    };

    let idx0 = (morph.floor() as usize).min(VOWEL_COUNT - 1);
    let idx1 = (idx0 + 1).min(VOWEL_COUNT - 1);
    let t = (morph - idx0 as f64).clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);

    let mut result = VOWEL_FORMANTS[idx0];
    for (i, band) in result.iter_mut().enumerate() {
        let a = VOWEL_FORMANTS[idx0][i];
        let b = VOWEL_FORMANTS[idx1][i];
        band.freq_hz = a.freq_hz + (b.freq_hz - a.freq_hz) * smooth;
        band.bandwidth_hz = a.bandwidth_hz + (b.bandwidth_hz - a.bandwidth_hz) * smooth;
        band.gain = a.gain + (b.gain - a.gain) * smooth;
    }

    enforce_formant_order(&mut result, max_freq);
    result
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TripleFormantFilter {
    ic1eq: [f64; FORMANT_COUNT],
    ic2eq: [f64; FORMANT_COUNT],
}

impl Default for TripleFormantFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl TripleFormantFilter {
    pub(crate) fn new() -> Self {
        Self {
            ic1eq: [0.0; FORMANT_COUNT],
            ic2eq: [0.0; FORMANT_COUNT],
        }
    }

    pub(crate) fn reset(&mut self) {
        self.ic1eq = [0.0; FORMANT_COUNT];
        self.ic2eq = [0.0; FORMANT_COUNT];
    }

    pub(crate) fn process(
        &mut self,
        input: f64,
        cutoff_hz: f64,
        vowel_morph: f64,
        resonance: f64,
        sample_rate: f64,
    ) -> f64 {
        let sr = safe_sample_rate(sample_rate);
        let x = sanitize_f64(input).clamp(-8.0, 8.0);
        let res = if resonance.is_finite() {
            resonance.clamp(0.0, 0.99)
        } else {
            0.0
        };

        let base_bands = evaluate_vowel_formants(vowel_morph, sr);
        let bands = scale_and_clamp_bands(base_bands, cutoff_hz, sr);

        let mut sum = 0.0;
        for (i, band) in bands.iter().enumerate() {
            let g = (PI * band.freq_hz / sr).tan().clamp(1e-5, 20.0);
            let q = ((band.freq_hz / band.bandwidth_hz).clamp(1.2, 24.0) * (1.0 + 1.8 * res))
                .clamp(1.2, 40.0);
            let k = 1.0 / q;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;

            let v3 = x - self.ic2eq[i];
            let v1 = a1 * self.ic1eq[i] + a2 * v3;
            let v2 = self.ic2eq[i] + a2 * self.ic1eq[i] + a3 * v3;

            self.ic1eq[i] = sanitize_f64((2.0 * v1 - self.ic1eq[i]).clamp(-16.0, 16.0));
            self.ic2eq[i] = sanitize_f64((2.0 * v2 - self.ic2eq[i]).clamp(-16.0, 16.0));

            let bp = k * v1;
            sum += band.gain * bp;
        }

        let shaped = (sum * 0.9).tanh() / 0.9;
        sanitize_f64(shaped.clamp(-8.0, 8.0))
    }

    pub(crate) fn complex_response(
        cutoff_hz: f64,
        vowel_morph: f64,
        resonance: f64,
        freq_hz: f64,
        sample_rate: f64,
    ) -> (f64, f64) {
        let sr = safe_sample_rate(sample_rate);
        let f = if freq_hz.is_finite() {
            freq_hz.clamp(1.0, sr * 0.49)
        } else {
            1_000.0
        };
        let res = if resonance.is_finite() {
            resonance.clamp(0.0, 0.99)
        } else {
            0.0
        };

        let base_bands = evaluate_vowel_formants(vowel_morph, sr);
        let bands = scale_and_clamp_bands(base_bands, cutoff_hz, sr);
        let w = (PI * f / sr).tan().clamp(1e-6, 1e4);

        let mut re_sum = 0.0;
        let mut im_sum = 0.0;
        for band in &bands {
            let g = (PI * band.freq_hz / sr).tan().clamp(1e-5, 20.0);
            let q = ((band.freq_hz / band.bandwidth_hz).clamp(1.2, 24.0) * (1.0 + 1.8 * res))
                .clamp(1.2, 40.0);
            let k = 1.0 / q;

            let num_im = k * w * g;
            let den_re = g * g - w * w;
            let den_im = num_im;
            let den_mag_sq = den_re * den_re + den_im * den_im;
            if den_mag_sq > 1e-30 {
                let re = (num_im * den_im) / den_mag_sq;
                let im = (num_im * den_re) / den_mag_sq;
                re_sum += band.gain * re;
                im_sum += band.gain * im;
            }
        }

        (sanitize_f64(re_sum), sanitize_f64(im_sum))
    }
}
