use serde::{Deserialize, Serialize};

use crate::fx_mastering_dynamics::common::{
    DEFAULT_SMOOTHING_TAU_MS, db_to_linear, linear_to_db, sanitize_sample_f64, time_constant_coeff,
    validate_finite_range, validate_sample_rate, validate_stereo_io, validate_stereo_slices,
};
use crate::fx_mastering_dynamics::error::MasteringDynamicsError;
use crate::smoother::{ParamSmoother, flush_denormal};

const SOFT_CLIP_KNEE_START: f64 = 0.85;
const SOFT_CLIP_CEILING: f64 = 0.966;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TransientShaperConfig {
    pub attack_amount: f64,
    pub sustain_amount: f64,
    pub fast_attack_ms: f64,
    pub fast_release_ms: f64,
    pub slow_attack_ms: f64,
    pub slow_release_ms: f64,
    pub output_clip_protect: bool,
    pub output_gain_db: f64,
    pub dry_wet: f64,
    pub smoothing_tau_ms: f64,
}

impl Default for TransientShaperConfig {
    fn default() -> Self {
        Self {
            attack_amount: 0.0,
            sustain_amount: 0.0,
            fast_attack_ms: 1.0,
            fast_release_ms: 30.0,
            slow_attack_ms: 40.0,
            slow_release_ms: 250.0,
            output_clip_protect: true,
            output_gain_db: 0.0,
            dry_wet: 1.0,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        }
    }
}

impl TransientShaperConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), MasteringDynamicsError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_finite_range("attack_amount", self.attack_amount, -1.0, 1.0)?;
        validate_finite_range("sustain_amount", self.sustain_amount, -1.0, 1.0)?;
        validate_finite_range("fast_attack_ms", self.fast_attack_ms, 0.1, 20.0)?;
        validate_finite_range("fast_release_ms", self.fast_release_ms, 5.0, 150.0)?;
        validate_finite_range("slow_attack_ms", self.slow_attack_ms, 10.0, 200.0)?;
        validate_finite_range("slow_release_ms", self.slow_release_ms, 50.0, 1000.0)?;
        validate_finite_range("output_gain_db", self.output_gain_db, -24.0, 24.0)?;
        validate_finite_range("dry_wet", self.dry_wet, 0.0, 1.0)?;
        validate_finite_range("smoothing_tau_ms", self.smoothing_tau_ms, 0.5, 50.0)?;
        Ok(())
    }
}

#[inline]
fn soft_clip_protect(x: f64) -> f64 {
    let abs_x = x.abs();
    if abs_x <= SOFT_CLIP_KNEE_START {
        return x;
    }
    let headroom = SOFT_CLIP_CEILING - SOFT_CLIP_KNEE_START;
    let excess = (abs_x - SOFT_CLIP_KNEE_START) / headroom;
    let shaped = SOFT_CLIP_KNEE_START + headroom * excess.tanh();
    x.signum() * shaped.min(SOFT_CLIP_CEILING)
}

#[derive(Debug, Clone)]
pub struct TransientShaper {
    sample_rate_hz: f64,
    config: TransientShaperConfig,
    fast_env: f64,
    slow_attack_env: f64,
    slow_release_env: f64,
    fast_attack_coeff: f64,
    fast_release_coeff: f64,
    slow_attack_coeff: f64,
    slow_release_coeff: f64,
    gain_slew_coeff: f64,
    smoothed_gain_db: f64,
    attack_amount: ParamSmoother,
    sustain_amount: ParamSmoother,
    output_gain_db: ParamSmoother,
    dry_wet: ParamSmoother,
}

impl TransientShaper {
    pub fn new(
        config: TransientShaperConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, MasteringDynamicsError> {
        config.validate(sample_rate_hz)?;
        let tau = config.smoothing_tau_ms;
        Ok(Self {
            sample_rate_hz,
            fast_env: 0.0,
            slow_attack_env: 0.0,
            slow_release_env: 0.0,
            fast_attack_coeff: time_constant_coeff(config.fast_attack_ms, sample_rate_hz),
            fast_release_coeff: time_constant_coeff(config.fast_release_ms, sample_rate_hz),
            slow_attack_coeff: time_constant_coeff(config.slow_attack_ms, sample_rate_hz),
            slow_release_coeff: time_constant_coeff(config.slow_release_ms, sample_rate_hz),
            gain_slew_coeff: time_constant_coeff(0.5, sample_rate_hz),
            smoothed_gain_db: 0.0,
            attack_amount: ParamSmoother::new(config.attack_amount, tau, sample_rate_hz),
            sustain_amount: ParamSmoother::new(config.sustain_amount, tau, sample_rate_hz),
            output_gain_db: ParamSmoother::new(config.output_gain_db, tau, sample_rate_hz),
            dry_wet: ParamSmoother::new(config.dry_wet, tau, sample_rate_hz),
            config,
        })
    }

    pub fn config(&self) -> &TransientShaperConfig {
        &self.config
    }

    pub fn set_attack_amount(&mut self, amount: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("attack_amount", amount, -1.0, 1.0)?;
        self.config.attack_amount = amount;
        self.attack_amount.set_target(amount);
        Ok(())
    }

    pub fn set_sustain_amount(&mut self, amount: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("sustain_amount", amount, -1.0, 1.0)?;
        self.config.sustain_amount = amount;
        self.sustain_amount.set_target(amount);
        Ok(())
    }

    pub fn set_output_clip_protect(&mut self, enabled: bool) {
        self.config.output_clip_protect = enabled;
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

    pub fn set_envelope_times(
        &mut self,
        fast_attack_ms: f64,
        fast_release_ms: f64,
        slow_attack_ms: f64,
        slow_release_ms: f64,
    ) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("fast_attack_ms", fast_attack_ms, 0.1, 20.0)?;
        validate_finite_range("fast_release_ms", fast_release_ms, 5.0, 150.0)?;
        validate_finite_range("slow_attack_ms", slow_attack_ms, 10.0, 200.0)?;
        validate_finite_range("slow_release_ms", slow_release_ms, 50.0, 1000.0)?;
        self.config.fast_attack_ms = fast_attack_ms;
        self.config.fast_release_ms = fast_release_ms;
        self.config.slow_attack_ms = slow_attack_ms;
        self.config.slow_release_ms = slow_release_ms;
        self.fast_attack_coeff = time_constant_coeff(fast_attack_ms, self.sample_rate_hz);
        self.fast_release_coeff = time_constant_coeff(fast_release_ms, self.sample_rate_hz);
        self.slow_attack_coeff = time_constant_coeff(slow_attack_ms, self.sample_rate_hz);
        self.slow_release_coeff = time_constant_coeff(slow_release_ms, self.sample_rate_hz);
        Ok(())
    }

    pub fn last_gain_db(&self) -> f64 {
        self.smoothed_gain_db
    }

    pub fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_attack_env = 0.0;
        self.slow_release_env = 0.0;
        self.smoothed_gain_db = 0.0;
    }

    #[inline]
    pub fn process_frame_f64(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let dry_l = sanitize_sample_f64(in_l);
        let dry_r = sanitize_sample_f64(in_r);

        let attack_amt = self.attack_amount.next();
        let sustain_amt = self.sustain_amount.next();
        let out_gain = db_to_linear(self.output_gain_db.next());
        let mix = self.dry_wet.next();

        let det = dry_l.abs().max(dry_r.abs());
        let fast_c = if det > self.fast_env {
            self.fast_attack_coeff
        } else {
            self.fast_release_coeff
        };
        let slow_atk_c = if det > self.slow_attack_env {
            self.slow_attack_coeff
        } else {
            self.fast_release_coeff
        };
        let slow_rel_c = if det > self.slow_release_env {
            self.fast_attack_coeff
        } else {
            self.slow_release_coeff
        };

        self.fast_env = flush_denormal(det + fast_c * (self.fast_env - det));
        self.slow_attack_env = flush_denormal(det + slow_atk_c * (self.slow_attack_env - det));
        self.slow_release_env = flush_denormal(det + slow_rel_c * (self.slow_release_env - det));

        let fast_db = linear_to_db(self.fast_env).max(-60.0);
        let slow_attack_db = linear_to_db(self.slow_attack_env).max(-60.0);
        let slow_release_db = linear_to_db(self.slow_release_env).max(-60.0);

        let attack_diff_db = (fast_db - slow_attack_db).max(0.0);
        let sustain_diff_db = (slow_release_db - fast_db).max(0.0);

        let atk_db = attack_diff_db.min(18.0) * attack_amt * 0.65;
        let sus_db = sustain_diff_db.min(18.0) * sustain_amt * 0.75;
        let target_gain_db = (atk_db + sus_db).clamp(-15.0, 15.0);

        self.smoothed_gain_db = flush_denormal(
            target_gain_db + self.gain_slew_coeff * (self.smoothed_gain_db - target_gain_db),
        );
        let dyn_gain = db_to_linear(self.smoothed_gain_db);

        let mut out_l = (dry_l * (1.0 - mix) + dry_l * dyn_gain * mix) * out_gain;
        let mut out_r = (dry_r * (1.0 - mix) + dry_r * dyn_gain * mix) * out_gain;

        if self.config.output_clip_protect {
            out_l = soft_clip_protect(out_l);
            out_r = soft_clip_protect(out_r);
        }

        (flush_denormal(out_l), flush_denormal(out_r))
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
