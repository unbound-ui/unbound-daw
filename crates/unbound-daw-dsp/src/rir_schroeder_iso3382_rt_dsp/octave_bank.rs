use super::config::{DSP_OCTAVE_BANDS, DSP_OCTAVE_CENTERS_HZ, SUBNORMAL_FLUSH_THRESHOLD};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BandBiquadCoeffs {
    pub(crate) b0: f32,
    pub(crate) b2: f32,
    pub(crate) a1: f32,
    pub(crate) a2: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct OctaveBankCoeffs {
    pub(crate) bands: [BandBiquadCoeffs; DSP_OCTAVE_BANDS],
}

impl OctaveBankCoeffs {
    pub(crate) fn from_sample_rate(sample_rate_hz: f32) -> Self {
        let fs = f64::from(sample_rate_hz);
        let q = std::f64::consts::SQRT_2;
        let mut bands = [BandBiquadCoeffs {
            b0: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }; DSP_OCTAVE_BANDS];

        let mut idx = 0usize;
        while idx < DSP_OCTAVE_BANDS {
            let fc = f64::from(DSP_OCTAVE_CENTERS_HZ[idx]).min(fs * 0.45);
            let w0 = 2.0 * std::f64::consts::PI * fc / fs;
            let sin_w0 = w0.sin();
            let cos_w0 = w0.cos();
            let alpha = sin_w0 / (2.0 * q);
            let a0 = 1.0 + alpha;
            bands[idx] = BandBiquadCoeffs {
                b0: (alpha / a0) as f32,
                b2: (-alpha / a0) as f32,
                a1: (-2.0 * cos_w0 / a0) as f32,
                a2: ((1.0 - alpha) / a0) as f32,
            };
            idx += 1;
        }
        Self { bands }
    }

    pub(crate) fn process_sample(
        &self,
        input: f32,
        z1: &mut [f32; DSP_OCTAVE_BANDS],
        z2: &mut [f32; DSP_OCTAVE_BANDS],
    ) -> [f32; DSP_OCTAVE_BANDS] {
        let mut out = [0.0f32; DSP_OCTAVE_BANDS];
        let mut idx = 0usize;
        while idx < DSP_OCTAVE_BANDS {
            let c = self.bands[idx];
            let y = c.b0 * input + z1[idx];
            let next_z1 = -c.a1 * y + z2[idx];
            let next_z2 = c.b2 * input - c.a2 * y;
            z1[idx] = flush_state(next_z1);
            z2[idx] = flush_state(next_z2);
            out[idx] = flush_state(y);
            idx += 1;
        }
        out
    }
}

#[inline]
fn flush_state(v: f32) -> f32 {
    if !v.is_finite() || v.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        v
    }
}
