use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use serde::{Deserialize, Serialize};

use crate::amp_sim::{AmpSimError, DEFAULT_SMOOTHING_TAU_MS, validate_finite_range};
use crate::smoother::{ParamSmoother, flush_denormal};

#[derive(Debug, Clone, Copy)]
pub struct BiquadF64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for BiquadF64 {
    fn default() -> Self {
        Self::identity()
    }
}

impl BiquadF64 {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let out = flush_denormal(self.b0 * input + self.z1);
        self.z1 = flush_denormal(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * out);
        out
    }

    fn set_normalized(&mut self, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        let inv_a0 = 1.0 / a0;
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    pub fn set_low_pass(&mut self, freq_hz: f64, q: f64, sample_rate_hz: f64) {
        let fs = sample_rate_hz.max(1.0);
        let fc = freq_hz.clamp(10.0, fs * 0.45);
        let w0 = TAU * fc / fs;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let b1 = 1.0 - cos_w0;
        let b0 = 0.5 * b1;
        let b2 = b0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_high_pass(&mut self, freq_hz: f64, q: f64, sample_rate_hz: f64) {
        let fs = sample_rate_hz.max(1.0);
        let fc = freq_hz.clamp(5.0, fs * 0.45);
        let w0 = TAU * fc / fs;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let b0 = 0.5 * (1.0 + cos_w0);
        let b1 = -(1.0 + cos_w0);
        let b2 = b0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_peaking(&mut self, freq_hz: f64, gain_db: f64, q: f64, sample_rate_hz: f64) {
        let fs = sample_rate_hz.max(1.0);
        let fc = freq_hz.clamp(20.0, fs * 0.45);
        let a_amp = 10.0_f64.powf(gain_db * 0.025);
        let w0 = TAU * fc / fs;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let b0 = 1.0 + alpha * a_amp;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a_amp;
        let a0 = 1.0 + alpha / a_amp;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a_amp;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_low_shelf(&mut self, freq_hz: f64, gain_db: f64, slope: f64, sample_rate_hz: f64) {
        let fs = sample_rate_hz.max(1.0);
        let fc = freq_hz.clamp(20.0, fs * 0.45);
        let a_amp = 10.0_f64.powf(gain_db * 0.025);
        let w0 = TAU * fc / fs;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let s = slope.clamp(0.2, 2.0);
        let beta = ((a_amp + 1.0 / a_amp) * (1.0 / s - 1.0) + 2.0)
            .max(0.0)
            .sqrt();
        let alpha_term = sin_w0 * 0.5 * beta;
        let two_sqrt_a_alpha = 2.0 * a_amp.sqrt() * alpha_term;
        let b0 = a_amp * ((a_amp + 1.0) - (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a_amp * ((a_amp - 1.0) - (a_amp + 1.0) * cos_w0);
        let b2 = a_amp * ((a_amp + 1.0) - (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a_amp + 1.0) + (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a_amp - 1.0) + (a_amp + 1.0) * cos_w0);
        let a2 = (a_amp + 1.0) + (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_high_shelf(&mut self, freq_hz: f64, gain_db: f64, slope: f64, sample_rate_hz: f64) {
        let fs = sample_rate_hz.max(1.0);
        let fc = freq_hz.clamp(20.0, fs * 0.45);
        let a_amp = 10.0_f64.powf(gain_db * 0.025);
        let w0 = TAU * fc / fs;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let s = slope.clamp(0.2, 2.0);
        let beta = ((a_amp + 1.0 / a_amp) * (1.0 / s - 1.0) + 2.0)
            .max(0.0)
            .sqrt();
        let alpha_term = sin_w0 * 0.5 * beta;
        let two_sqrt_a_alpha = 2.0 * a_amp.sqrt() * alpha_term;
        let b0 = a_amp * ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a_amp * ((a_amp - 1.0) + (a_amp + 1.0) * cos_w0);
        let b2 = a_amp * ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a_amp + 1.0) - (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a_amp - 1.0) - (a_amp + 1.0) * cos_w0);
        let a2 = (a_amp + 1.0) - (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha;
        self.set_normalized(b0, b1, b2, a0, a1, a2);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ToneStackTopology {
    AmericanScooped,
    BritishJames,
    ModernHighGain,
    ClassicBassBaxandall,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ToneStackParams {
    pub bass: f64,
    pub mid: f64,
    pub treble: f64,
    pub bright_cap: bool,
}

impl ToneStackParams {
    pub fn validate(&self) -> Result<(), AmpSimError> {
        validate_finite_range("tone_stack.bass", self.bass, 0.0, 1.0)?;
        validate_finite_range("tone_stack.mid", self.mid, 0.0, 1.0)?;
        validate_finite_range("tone_stack.treble", self.treble, 0.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ToneStack {
    topology: ToneStackTopology,
    sample_rate_hz: f64,
    bass_smoother: ParamSmoother,
    mid_smoother: ParamSmoother,
    treble_smoother: ParamSmoother,
    bright_smoother: ParamSmoother,
    low_band: BiquadF64,
    mid_band: BiquadF64,
    high_band: BiquadF64,
    bright_band: BiquadF64,
}

impl ToneStack {
    pub fn new(
        topology: ToneStackTopology,
        params: ToneStackParams,
        sample_rate_hz: f64,
    ) -> Result<Self, AmpSimError> {
        params.validate()?;
        let bright_val = if params.bright_cap { 1.0 } else { 0.0 };
        let mut stack = Self {
            topology,
            sample_rate_hz,
            bass_smoother: ParamSmoother::new(
                params.bass,
                DEFAULT_SMOOTHING_TAU_MS,
                sample_rate_hz,
            ),
            mid_smoother: ParamSmoother::new(params.mid, DEFAULT_SMOOTHING_TAU_MS, sample_rate_hz),
            treble_smoother: ParamSmoother::new(
                params.treble,
                DEFAULT_SMOOTHING_TAU_MS,
                sample_rate_hz,
            ),
            bright_smoother: ParamSmoother::new(
                bright_val,
                DEFAULT_SMOOTHING_TAU_MS,
                sample_rate_hz,
            ),
            low_band: BiquadF64::identity(),
            mid_band: BiquadF64::identity(),
            high_band: BiquadF64::identity(),
            bright_band: BiquadF64::identity(),
        };
        stack.recompute_coeffs(params.bass, params.mid, params.treble, bright_val);
        Ok(stack)
    }

    pub fn set_params(&mut self, params: ToneStackParams) -> Result<(), AmpSimError> {
        params.validate()?;
        self.bass_smoother.set_target(params.bass);
        self.mid_smoother.set_target(params.mid);
        self.treble_smoother.set_target(params.treble);
        self.bright_smoother
            .set_target(if params.bright_cap { 1.0 } else { 0.0 });
        Ok(())
    }

    pub fn reset(&mut self) {
        self.low_band.reset();
        self.mid_band.reset();
        self.high_band.reset();
        self.bright_band.reset();
        let bass = self.bass_smoother.target();
        let mid = self.mid_smoother.target();
        let treble = self.treble_smoother.target();
        let bright = self.bright_smoother.target();
        self.bass_smoother.reset(bass);
        self.mid_smoother.reset(mid);
        self.treble_smoother.reset(treble);
        self.bright_smoother.reset(bright);
        self.recompute_coeffs(bass, mid, treble, bright);
    }

    fn recompute_coeffs(&mut self, bass: f64, mid: f64, treble: f64, bright: f64) {
        let b_norm = bass * 2.0 - 1.0;
        let m_norm = mid * 2.0 - 1.0;
        let t_norm = treble * 2.0 - 1.0;

        match self.topology {
            ToneStackTopology::AmericanScooped => {
                let coupling_scoop = -3.8 - 1.4 * b_norm.max(0.0) - 1.2 * t_norm.max(0.0);
                let low_db = b_norm * 8.5 - 0.8 * m_norm.max(0.0);
                let mid_db = coupling_scoop + m_norm * 7.5;
                let high_db = t_norm * 8.5 - 0.6 * b_norm.max(0.0);
                let mid_freq = 440.0 + 90.0 * t_norm;
                self.low_band
                    .set_low_shelf(115.0, low_db, 0.72, self.sample_rate_hz);
                self.mid_band
                    .set_peaking(mid_freq, mid_db, 0.85, self.sample_rate_hz);
                self.high_band
                    .set_high_shelf(2_100.0, high_db, 0.75, self.sample_rate_hz);
                self.bright_band
                    .set_high_shelf(3_600.0, bright * 4.5, 0.8, self.sample_rate_hz);
            }
            ToneStackTopology::BritishJames => {
                let low_db = b_norm * 8.0 - 0.9 * t_norm.max(0.0);
                let mid_db = 2.2 + m_norm * 8.5 - 1.0 * b_norm.max(0.0);
                let high_db = 1.4 + t_norm * 9.0;
                let mid_freq = 780.0 + 160.0 * m_norm;
                self.low_band
                    .set_low_shelf(140.0, low_db, 0.78, self.sample_rate_hz);
                self.mid_band
                    .set_peaking(mid_freq, mid_db, 0.95, self.sample_rate_hz);
                self.high_band
                    .set_high_shelf(2_600.0, high_db, 0.78, self.sample_rate_hz);
                self.bright_band
                    .set_high_shelf(4_200.0, bright * 3.0, 0.85, self.sample_rate_hz);
            }
            ToneStackTopology::ModernHighGain => {
                let low_db = b_norm * 7.5;
                let mid_db = -1.5 + m_norm * 9.0 - 0.9 * (b_norm.abs() + t_norm.abs()) * 0.5;
                let high_db = t_norm * 8.0;
                let mid_freq = 640.0 + 120.0 * t_norm;
                self.low_band
                    .set_low_shelf(125.0, low_db, 0.82, self.sample_rate_hz);
                self.mid_band
                    .set_peaking(mid_freq, mid_db, 1.05, self.sample_rate_hz);
                self.high_band
                    .set_high_shelf(2_800.0, high_db, 0.8, self.sample_rate_hz);
                self.bright_band
                    .set_high_shelf(4_500.0, bright * 2.5, 0.85, self.sample_rate_hz);
            }
            ToneStackTopology::ClassicBassBaxandall => {
                let low_db = b_norm * 10.0;
                let mid_db = m_norm * 8.0;
                let high_db = t_norm * 9.0;
                self.low_band
                    .set_low_shelf(60.0, low_db, 0.70, self.sample_rate_hz);
                self.mid_band
                    .set_peaking(400.0, mid_db, 0.80, self.sample_rate_hz);
                self.high_band
                    .set_high_shelf(3_200.0, high_db, 0.72, self.sample_rate_hz);
                self.bright_band
                    .set_high_shelf(4_800.0, bright * 3.0, 0.8, self.sample_rate_hz);
            }
        }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let needs_update = !self.bass_smoother.is_settled()
            || !self.mid_smoother.is_settled()
            || !self.treble_smoother.is_settled()
            || !self.bright_smoother.is_settled();
        if needs_update {
            let bass = self.bass_smoother.next();
            let mid = self.mid_smoother.next();
            let treble = self.treble_smoother.next();
            let bright = self.bright_smoother.next();
            self.recompute_coeffs(bass, mid, treble, bright);
        }
        let s1 = self.low_band.process(input);
        let s2 = self.mid_band.process(s1);
        let s3 = self.high_band.process(s2);
        self.bright_band.process(s3)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PresenceDepthEq {
    sample_rate_hz: f64,
    presence_smoother: ParamSmoother,
    depth_smoother: ParamSmoother,
    depth_band: BiquadF64,
    presence_band: BiquadF64,
}

impl PresenceDepthEq {
    pub fn new(presence: f64, depth: f64, sample_rate_hz: f64) -> Result<Self, AmpSimError> {
        validate_finite_range("presence", presence, 0.0, 1.0)?;
        validate_finite_range("depth", depth, 0.0, 1.0)?;
        let mut eq = Self {
            sample_rate_hz,
            presence_smoother: ParamSmoother::new(
                presence,
                DEFAULT_SMOOTHING_TAU_MS,
                sample_rate_hz,
            ),
            depth_smoother: ParamSmoother::new(depth, DEFAULT_SMOOTHING_TAU_MS, sample_rate_hz),
            depth_band: BiquadF64::identity(),
            presence_band: BiquadF64::identity(),
        };
        eq.recompute_coeffs(presence, depth);
        Ok(eq)
    }

    pub fn set_params(&mut self, presence: f64, depth: f64) -> Result<(), AmpSimError> {
        validate_finite_range("presence", presence, 0.0, 1.0)?;
        validate_finite_range("depth", depth, 0.0, 1.0)?;
        self.presence_smoother.set_target(presence);
        self.depth_smoother.set_target(depth);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.depth_band.reset();
        self.presence_band.reset();
        let presence = self.presence_smoother.target();
        let depth = self.depth_smoother.target();
        self.presence_smoother.reset(presence);
        self.depth_smoother.reset(depth);
        self.recompute_coeffs(presence, depth);
    }

    fn recompute_coeffs(&mut self, presence: f64, depth: f64) {
        let depth_db = (depth * 2.0 - 1.0) * 6.0;
        let presence_db = (presence * 2.0 - 1.0) * 7.0;
        self.depth_band
            .set_low_shelf(95.0, depth_db, 0.85, self.sample_rate_hz);
        self.presence_band
            .set_high_shelf(3_800.0, presence_db, 0.82, self.sample_rate_hz);
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        if !self.presence_smoother.is_settled() || !self.depth_smoother.is_settled() {
            let presence = self.presence_smoother.next();
            let depth = self.depth_smoother.next();
            self.recompute_coeffs(presence, depth);
        }
        let low = self.depth_band.process(input);
        self.presence_band.process(low)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LinkwitzRiley4Crossover {
    lp1: BiquadF64,
    lp2: BiquadF64,
    hp1: BiquadF64,
    hp2: BiquadF64,
}

impl LinkwitzRiley4Crossover {
    pub fn new(crossover_hz: f64, sample_rate_hz: f64) -> Result<Self, AmpSimError> {
        validate_finite_range("bass_crossover_hz", crossover_hz, 80.0, 180.0)?;
        let mut xover = Self {
            lp1: BiquadF64::identity(),
            lp2: BiquadF64::identity(),
            hp1: BiquadF64::identity(),
            hp2: BiquadF64::identity(),
        };
        xover.set_crossover_hz(crossover_hz, sample_rate_hz)?;
        Ok(xover)
    }

    pub fn set_crossover_hz(
        &mut self,
        crossover_hz: f64,
        sample_rate_hz: f64,
    ) -> Result<(), AmpSimError> {
        validate_finite_range("bass_crossover_hz", crossover_hz, 80.0, 180.0)?;
        self.lp1
            .set_low_pass(crossover_hz, FRAC_1_SQRT_2, sample_rate_hz);
        self.lp2
            .set_low_pass(crossover_hz, FRAC_1_SQRT_2, sample_rate_hz);
        self.hp1
            .set_high_pass(crossover_hz, FRAC_1_SQRT_2, sample_rate_hz);
        self.hp2
            .set_high_pass(crossover_hz, FRAC_1_SQRT_2, sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    #[inline]
    pub fn split(&mut self, input: f64) -> (f64, f64) {
        let low = self.lp2.process(self.lp1.process(input));
        let high = self.hp2.process(self.hp1.process(input));
        (low, high)
    }
}
