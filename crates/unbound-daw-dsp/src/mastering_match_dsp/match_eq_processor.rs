use crate::smoother::{ParamSmoother, flush_denormal};

use super::match_eq_solver::{
    BiquadCoeffs, MATCH_EQ_BAND_COUNT, MatchEqBandSpec, MatchEqFilterKind,
};

const COEFF_SMOOTH_TAU_MS: f64 = 12.0;

#[derive(Debug, Clone, Copy)]
struct SmoothedStereoBiquad {
    b0: ParamSmoother,
    b1: ParamSmoother,
    b2: ParamSmoother,
    a1: ParamSmoother,
    a2: ParamSmoother,
    z1_l: f64,
    z2_l: f64,
    z1_r: f64,
    z2_r: f64,
}

impl SmoothedStereoBiquad {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            b0: ParamSmoother::new(1.0, COEFF_SMOOTH_TAU_MS, sample_rate_hz),
            b1: ParamSmoother::new(0.0, COEFF_SMOOTH_TAU_MS, sample_rate_hz),
            b2: ParamSmoother::new(0.0, COEFF_SMOOTH_TAU_MS, sample_rate_hz),
            a1: ParamSmoother::new(0.0, COEFF_SMOOTH_TAU_MS, sample_rate_hz),
            a2: ParamSmoother::new(0.0, COEFF_SMOOTH_TAU_MS, sample_rate_hz),
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
        }
    }

    fn set_target(&mut self, coeffs: BiquadCoeffs) {
        self.b0.set_target(coeffs.b0);
        self.b1.set_target(coeffs.b1);
        self.b2.set_target(coeffs.b2);
        self.a1.set_target(coeffs.a1);
        self.a2.set_target(coeffs.a2);
    }

    fn snap_to_target(&mut self) {
        self.b0.reset(self.b0.target());
        self.b1.reset(self.b1.target());
        self.b2.reset(self.b2.target());
        self.a1.reset(self.a1.target());
        self.a2.reset(self.a2.target());
    }

    fn reset_state(&mut self) {
        self.z1_l = 0.0;
        self.z2_l = 0.0;
        self.z1_r = 0.0;
        self.z2_r = 0.0;
    }

    #[inline]
    fn process_sample(&mut self, l: f64, r: f64) -> (f64, f64) {
        let b0 = self.b0.next();
        let b1 = self.b1.next();
        let b2 = self.b2.next();
        let a1 = self.a1.next();
        let a2 = self.a2.next();

        let out_l = b0 * l + self.z1_l;
        self.z1_l = flush_denormal(b1 * l - a1 * out_l + self.z2_l);
        self.z2_l = flush_denormal(b2 * l - a2 * out_l);

        let out_r = b0 * r + self.z1_r;
        self.z1_r = flush_denormal(b1 * r - a1 * out_r + self.z2_r);
        self.z2_r = flush_denormal(b2 * r - a2 * out_r);
        (flush_denormal(out_l), flush_denormal(out_r))
    }
}

#[derive(Debug, Clone)]
pub struct MatchEqProcessor {
    sample_rate_hz: f64,
    stages: [SmoothedStereoBiquad; MATCH_EQ_BAND_COUNT],
    bands: [MatchEqBandSpec; MATCH_EQ_BAND_COUNT],
    amount: f64,
    auto_gain_db: f64,
    bypassed: bool,
    output_gain: ParamSmoother,
}

impl MatchEqProcessor {
    pub fn new(sample_rate_hz: u32) -> Self {
        let sr = f64::from(sample_rate_hz.max(8_000));
        let stage = SmoothedStereoBiquad::new(sr);
        let default_band = MatchEqBandSpec {
            kind: MatchEqFilterKind::Peaking,
            freq_hz: 1000.0,
            gain_db: 0.0,
            q: 1.0,
        };
        Self {
            sample_rate_hz: sr,
            stages: [stage; MATCH_EQ_BAND_COUNT],
            bands: [default_band; MATCH_EQ_BAND_COUNT],
            amount: 0.0,
            auto_gain_db: 0.0,
            bypassed: false,
            output_gain: ParamSmoother::new(1.0, COEFF_SMOOTH_TAU_MS, sr),
        }
    }

    pub fn set_solution(
        &mut self,
        bands: &[MatchEqBandSpec; MATCH_EQ_BAND_COUNT],
        amount: f64,
        auto_gain_db: f64,
    ) {
        self.bands = *bands;
        self.amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.auto_gain_db = if auto_gain_db.is_finite() {
            auto_gain_db.clamp(-24.0, 24.0)
        } else {
            0.0
        };
        self.refresh_targets();
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        if self.bypassed != bypassed {
            self.bypassed = bypassed;
            self.refresh_targets();
        }
    }

    pub fn snap_to_targets(&mut self) {
        for stage in &mut self.stages {
            stage.snap_to_target();
        }
        self.output_gain.reset(self.output_gain.target());
    }

    pub fn process_block(&mut self, left: &mut [f64], right: &mut [f64]) {
        let len = left.len().min(right.len());
        for i in 0..len {
            let mut l = sanitize_sample(left[i]);
            let mut r = sanitize_sample(right[i]);
            for stage in &mut self.stages {
                (l, r) = stage.process_sample(l, r);
            }
            let gain = self.output_gain.next();
            left[i] = flush_denormal(l * gain);
            right[i] = flush_denormal(r * gain);
        }
    }

    pub fn process_offline(&mut self, left: &mut [f64], right: &mut [f64]) {
        self.process_block(left, right);
    }

    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset_state();
            stage.snap_to_target();
        }
        self.output_gain.reset(self.output_gain.target());
    }

    fn refresh_targets(&mut self) {
        if self.bypassed || self.amount <= 1e-6 {
            for stage in &mut self.stages {
                stage.set_target(BiquadCoeffs::unity());
            }
            self.output_gain.set_target(1.0);
            return;
        }
        for (stage, band) in self.stages.iter_mut().zip(self.bands.iter()) {
            let scaled = MatchEqBandSpec {
                kind: band.kind,
                freq_hz: band.freq_hz,
                gain_db: band.gain_db * self.amount,
                q: band.q,
            };
            let coeffs = BiquadCoeffs::from_band(&scaled, self.sample_rate_hz);
            stage.set_target(coeffs);
        }
        let target_gain = 10_f64.powf((self.auto_gain_db * self.amount) / 20.0);
        self.output_gain.set_target(target_gain);
    }
}

#[inline]
fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() { sample } else { 0.0 }
}
