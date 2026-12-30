use std::f64::consts::FRAC_1_SQRT_2;

use serde::{Deserialize, Serialize};

use crate::fx_mastering_dynamics::common::{
    Biquad, DEFAULT_SMOOTHING_TAU_MS, db_to_linear, sanitize_sample_f64, validate_finite_range,
    validate_freq_below_nyquist, validate_sample_rate, validate_stereo_io, validate_stereo_slices,
};
use crate::fx_mastering_dynamics::error::MasteringDynamicsError;
use crate::smoother::{ParamSmoother, flush_denormal};
use crate::{DeterministicRng, RenderSeed};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LoFiBitcrusherConfig {
    pub bit_depth: f64,
    pub dither_enabled: bool,
    pub downsample_factor: f64,
    pub vintage_lpf_enabled: bool,
    pub vintage_lpf_hz: f64,
    pub vintage_lpf_q: f64,
    pub output_gain_db: f64,
    pub dry_wet: f64,
    pub smoothing_tau_ms: f64,
}

impl Default for LoFiBitcrusherConfig {
    fn default() -> Self {
        Self {
            bit_depth: 24.0,
            dither_enabled: true,
            downsample_factor: 1.0,
            vintage_lpf_enabled: false,
            vintage_lpf_hz: 8000.0,
            vintage_lpf_q: FRAC_1_SQRT_2,
            output_gain_db: 0.0,
            dry_wet: 1.0,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        }
    }
}

impl LoFiBitcrusherConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), MasteringDynamicsError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_finite_range("bit_depth", self.bit_depth, 1.0, 24.0)?;
        validate_finite_range("downsample_factor", self.downsample_factor, 1.0, 64.0)?;
        validate_freq_below_nyquist("vintage_lpf_hz", self.vintage_lpf_hz, 200.0, sample_rate_hz)?;
        validate_finite_range("vintage_lpf_q", self.vintage_lpf_q, 0.5, 8.0)?;
        validate_finite_range("output_gain_db", self.output_gain_db, -24.0, 24.0)?;
        validate_finite_range("dry_wet", self.dry_wet, 0.0, 1.0)?;
        validate_finite_range("smoothing_tau_ms", self.smoothing_tau_ms, 0.5, 50.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct LoFiBitcrusher {
    sample_rate_hz: f64,
    seed: RenderSeed,
    config: LoFiBitcrusherConfig,
    rng: DeterministicRng,
    bit_depth: ParamSmoother,
    downsample_factor: ParamSmoother,
    output_gain_db: ParamSmoother,
    dry_wet: ParamSmoother,
    hold_phase: f64,
    held_l: f64,
    held_r: f64,
    has_held: bool,
    lpf_l: Biquad,
    lpf_r: Biquad,
}

impl LoFiBitcrusher {
    pub fn new(
        config: LoFiBitcrusherConfig,
        sample_rate_hz: f64,
        seed: RenderSeed,
    ) -> Result<Self, MasteringDynamicsError> {
        config.validate(sample_rate_hz)?;
        let tau = config.smoothing_tau_ms;
        let mut lpf_l = Biquad::bypass();
        let mut lpf_r = Biquad::bypass();
        if config.vintage_lpf_enabled {
            lpf_l.set_low_pass(sample_rate_hz, config.vintage_lpf_hz, config.vintage_lpf_q);
            lpf_r.set_low_pass(sample_rate_hz, config.vintage_lpf_hz, config.vintage_lpf_q);
        }
        Ok(Self {
            sample_rate_hz,
            seed,
            rng: DeterministicRng::from_seed(seed),
            bit_depth: ParamSmoother::new(config.bit_depth, tau, sample_rate_hz),
            downsample_factor: ParamSmoother::new(config.downsample_factor, tau, sample_rate_hz),
            output_gain_db: ParamSmoother::new(config.output_gain_db, tau, sample_rate_hz),
            dry_wet: ParamSmoother::new(config.dry_wet, tau, sample_rate_hz),
            hold_phase: 0.0,
            held_l: 0.0,
            held_r: 0.0,
            has_held: false,
            lpf_l,
            lpf_r,
            config,
        })
    }

    pub fn config(&self) -> &LoFiBitcrusherConfig {
        &self.config
    }

    pub fn set_bit_depth(&mut self, bit_depth: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("bit_depth", bit_depth, 1.0, 24.0)?;
        self.config.bit_depth = bit_depth;
        self.bit_depth.set_target(bit_depth);
        Ok(())
    }

    pub fn set_dither_enabled(&mut self, enabled: bool) {
        self.config.dither_enabled = enabled;
    }

    pub fn set_downsample_factor(&mut self, factor: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("downsample_factor", factor, 1.0, 64.0)?;
        self.config.downsample_factor = factor;
        self.downsample_factor.set_target(factor);
        Ok(())
    }

    pub fn set_vintage_lpf(
        &mut self,
        enabled: bool,
        freq_hz: f64,
        q: f64,
    ) -> Result<(), MasteringDynamicsError> {
        validate_freq_below_nyquist("vintage_lpf_hz", freq_hz, 200.0, self.sample_rate_hz)?;
        validate_finite_range("vintage_lpf_q", q, 0.5, 8.0)?;
        self.config.vintage_lpf_enabled = enabled;
        self.config.vintage_lpf_hz = freq_hz;
        self.config.vintage_lpf_q = q;
        if enabled {
            self.lpf_l.set_low_pass(self.sample_rate_hz, freq_hz, q);
            self.lpf_r.set_low_pass(self.sample_rate_hz, freq_hz, q);
        } else {
            self.lpf_l.set_bypass();
            self.lpf_r.set_bypass();
        }
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("output_gain_db", gain_db, -24.0, 24.0)?;
        self.config.output_gain_db = gain_db;
        self.output_gain_db.set_target(gain_db);
        Ok(())
    }

    pub fn set_dry_wet(&mut self, dry_wet: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("dry_wet", dry_wet, 0.0, 1.0)?;
        self.config.dry_wet = dry_wet;
        self.dry_wet.set_target(dry_wet);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.rng = DeterministicRng::from_seed(self.seed);
        self.hold_phase = 0.0;
        self.held_l = 0.0;
        self.held_r = 0.0;
        self.has_held = false;
        self.lpf_l.reset();
        self.lpf_r.reset();
    }

    #[inline]
    fn quantize(&mut self, x: f64, steps: f64) -> f64 {
        let dither = if self.config.dither_enabled {
            let r1 = self.rng.next_f64_unit();
            let r2 = self.rng.next_f64_unit();
            (r1 - r2) / steps
        } else {
            0.0
        };
        (((x + dither) * steps).round() / steps).clamp(-1.0, 1.0)
    }

    #[inline]
    pub fn process_frame_f64(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let dry_l = sanitize_sample_f64(in_l);
        let dry_r = sanitize_sample_f64(in_r);

        let bits = self.bit_depth.next().clamp(1.0, 24.0);
        let factor = self.downsample_factor.next().clamp(1.0, 64.0);
        let out_gain = db_to_linear(self.output_gain_db.next());
        let mix = self.dry_wet.next();

        let steps = 2.0_f64.powf(bits - 1.0);
        let q_l = self.quantize(dry_l, steps);
        let q_r = self.quantize(dry_r, steps);

        if !self.has_held {
            self.held_l = q_l;
            self.held_r = q_r;
            self.has_held = true;
            self.hold_phase = 0.0;
        } else {
            self.hold_phase += 1.0;
            if self.hold_phase >= factor {
                self.hold_phase -= factor;
                self.held_l = q_l;
                self.held_r = q_r;
            }
        }

        let mut wet_l = self.held_l;
        let mut wet_r = self.held_r;
        if self.config.vintage_lpf_enabled {
            wet_l = self.lpf_l.process(wet_l);
            wet_r = self.lpf_r.process(wet_r);
        }

        let out_l = flush_denormal((dry_l * (1.0 - mix) + wet_l * mix) * out_gain);
        let out_r = flush_denormal((dry_r * (1.0 - mix) + wet_r * mix) * out_gain);
        (out_l, out_r)
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_frame_f64(f64::from(in_l), f64::from(in_r));
        (out_l as f32, out_r as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), MasteringDynamicsError> {
        validate_stereo_slices(left, right)?;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_frame(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn process_offline(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), MasteringDynamicsError> {
        validate_stereo_io(in_l, in_r, out_l, out_r)?;
        for (((&il, &ir), ol), or) in in_l
            .iter()
            .zip(in_r.iter())
            .zip(out_l.iter_mut())
            .zip(out_r.iter_mut())
        {
            let (yl, yr) = self.process_frame(il, ir);
            *ol = yl;
            *or = yr;
        }
        Ok(())
    }
}
