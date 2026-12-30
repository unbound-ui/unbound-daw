use std::f64::consts::PI;

use unbound_daw_core::sidechain_routing::{SidechainFilterMode, SidechainFilterSpec};

use crate::smoother::flush_denormal;

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    fn from_spec(spec: SidechainFilterSpec, sample_rate_hz: f64) -> Self {
        if spec.mode == SidechainFilterMode::Off {
            return Self::IDENTITY;
        }
        let sr = sample_rate_hz.clamp(8_000.0, 384_000.0);
        let cutoff = spec.cutoff_hz.clamp(20.0, (sr * 0.45).min(18_000.0));
        let q = spec.q.clamp(0.3, 12.0);
        let w0 = 2.0 * PI * cutoff / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;

        match spec.mode {
            SidechainFilterMode::Off => Self::IDENTITY,
            SidechainFilterMode::HighPass => {
                let half_one_plus_cos = 0.5 * (1.0 + cos_w0);
                Self {
                    b0: half_one_plus_cos * inv_a0,
                    b1: -(1.0 + cos_w0) * inv_a0,
                    b2: half_one_plus_cos * inv_a0,
                    a1: (-2.0 * cos_w0) * inv_a0,
                    a2: (1.0 - alpha) * inv_a0,
                }
            }
            SidechainFilterMode::BandPass => Self {
                b0: alpha * inv_a0,
                b1: 0.0,
                b2: -alpha * inv_a0,
                a1: (-2.0 * cos_w0) * inv_a0,
                a2: (1.0 - alpha) * inv_a0,
            },
        }
    }

    fn magnitude_db(self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let sr = sample_rate_hz.clamp(8_000.0, 384_000.0);
        let w = 2.0 * PI * freq_hz.clamp(1.0, sr * 0.499) / sr;
        let cos_w = w.cos();
        let sin_w = w.sin();
        let cos_2w = (2.0 * w).cos();
        let sin_2w = (2.0 * w).sin();

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -(self.b1 * sin_w + self.b2 * sin_2w);
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -(self.a1 * sin_w + self.a2 * sin_2w);

        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = (den_re * den_re + den_im * den_im).max(1e-24);
        let mag = (num_sq / den_sq).sqrt().max(1e-6);
        (20.0 * mag.log10()).clamp(-48.0, 18.0)
    }
}

pub fn evaluate_sidechain_filter_magnitude_db(
    spec: SidechainFilterSpec,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> f64 {
    if spec.mode == SidechainFilterMode::Off {
        return 0.0;
    }
    BiquadCoeffs::from_spec(spec, sample_rate_hz).magnitude_db(freq_hz, sample_rate_hz)
}

#[derive(Debug, Clone)]
pub struct SidechainKeyFilter {
    sample_rate_hz: f64,
    spec: SidechainFilterSpec,
    coeffs: BiquadCoeffs,
    z1_l: f64,
    z2_l: f64,
    z1_r: f64,
    z2_r: f64,
}

impl SidechainKeyFilter {
    pub fn new(spec: SidechainFilterSpec, sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.clamp(8_000.0, 384_000.0);
        let coeffs = BiquadCoeffs::from_spec(spec, sr);
        Self {
            sample_rate_hz: sr,
            spec,
            coeffs,
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
        }
    }

    pub const fn spec(&self) -> SidechainFilterSpec {
        self.spec
    }

    pub fn set_spec(&mut self, spec: SidechainFilterSpec) {
        self.spec = spec;
        self.coeffs = BiquadCoeffs::from_spec(spec, self.sample_rate_hz);
    }

    pub fn reset(&mut self) {
        self.z1_l = 0.0;
        self.z2_l = 0.0;
        self.z1_r = 0.0;
        self.z2_r = 0.0;
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        if self.spec.mode == SidechainFilterMode::Off {
            return (in_l, in_r);
        }
        let c = self.coeffs;
        let out_l = flush_denormal(c.b0 * in_l + self.z1_l);
        self.z1_l = flush_denormal(c.b1 * in_l - c.a1 * out_l + self.z2_l);
        self.z2_l = flush_denormal(c.b2 * in_l - c.a2 * out_l);

        let out_r = flush_denormal(c.b0 * in_r + self.z1_r);
        self.z1_r = flush_denormal(c.b1 * in_r - c.a1 * out_r + self.z2_r);
        self.z2_r = flush_denormal(c.b2 * in_r - c.a2 * out_r);
        (out_l, out_r)
    }

    pub fn magnitude_response_db(&self, freq_hz: f64) -> f64 {
        if self.spec.mode == SidechainFilterMode::Off {
            return 0.0;
        }
        self.coeffs.magnitude_db(freq_hz, self.sample_rate_hz)
    }
}
