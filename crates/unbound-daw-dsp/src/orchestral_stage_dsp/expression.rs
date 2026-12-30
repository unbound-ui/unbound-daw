use std::f32::consts::TAU;

use crate::orchestral_stage_dsp::params::{ExpressionControlFrame, flush_denormal_f32};
use crate::smoother::ParamSmoother;

const TIMBRE_MIN_CUTOFF_HZ: f32 = 700.0;
const TIMBRE_MAX_CUTOFF_HZ: f32 = 18_000.0;
const EXPRESSION_SMOOTH_TAU_MS: f64 = 10.0;
const VIBRATO_AMPLITUDE_DEPTH: f32 = 0.08;

#[derive(Debug, Clone)]
pub struct SectionExpressionProcessor {
    sample_rate: f32,
    cc1_smoother: ParamSmoother,
    cc11_smoother: ParamSmoother,
    cc7_smoother: ParamSmoother,
    vib_depth_smoother: ParamSmoother,
    vib_rate_smoother: ParamSmoother,
    mute_gain_smoother: ParamSmoother,
    timbre_lp_state: f32,
    vibrato_phase: f32,
}

impl SectionExpressionProcessor {
    pub fn new(sample_rate: f32) -> Self {
        let defaults = ExpressionControlFrame::default();
        let sr64 = f64::from(sample_rate);
        Self {
            sample_rate,
            cc1_smoother: ParamSmoother::new(
                f64::from(defaults.cc1_dynamics),
                EXPRESSION_SMOOTH_TAU_MS,
                sr64,
            ),
            cc11_smoother: ParamSmoother::new(
                f64::from(defaults.cc11_expression),
                EXPRESSION_SMOOTH_TAU_MS,
                sr64,
            ),
            cc7_smoother: ParamSmoother::new(
                f64::from(defaults.cc7_volume),
                EXPRESSION_SMOOTH_TAU_MS,
                sr64,
            ),
            vib_depth_smoother: ParamSmoother::new(
                f64::from(defaults.vibrato_depth),
                EXPRESSION_SMOOTH_TAU_MS,
                sr64,
            ),
            vib_rate_smoother: ParamSmoother::new(
                f64::from(defaults.vibrato_rate_hz),
                EXPRESSION_SMOOTH_TAU_MS,
                sr64,
            ),
            mute_gain_smoother: ParamSmoother::new(1.0, EXPRESSION_SMOOTH_TAU_MS, sr64),
            timbre_lp_state: 0.0,
            vibrato_phase: 0.0,
        }
    }

    pub fn set_expression(&mut self, expr: ExpressionControlFrame, snap: bool) {
        let clean = expr.sanitized();
        if snap {
            self.cc1_smoother.reset(f64::from(clean.cc1_dynamics));
            self.cc11_smoother.reset(f64::from(clean.cc11_expression));
            self.cc7_smoother.reset(f64::from(clean.cc7_volume));
            self.vib_depth_smoother
                .reset(f64::from(clean.vibrato_depth));
            self.vib_rate_smoother
                .reset(f64::from(clean.vibrato_rate_hz));
        } else {
            self.cc1_smoother.set_target(f64::from(clean.cc1_dynamics));
            self.cc11_smoother
                .set_target(f64::from(clean.cc11_expression));
            self.cc7_smoother.set_target(f64::from(clean.cc7_volume));
            self.vib_depth_smoother
                .set_target(f64::from(clean.vibrato_depth));
            self.vib_rate_smoother
                .set_target(f64::from(clean.vibrato_rate_hz));
        }
    }

    pub fn set_solo_or_mute_gain(&mut self, gain: f32, snap: bool) {
        let clamped = if gain.is_finite() {
            gain.clamp(0.0, 2.0)
        } else {
            0.0
        };
        if snap {
            self.mute_gain_smoother.reset(f64::from(clamped));
        } else {
            self.mute_gain_smoother.set_target(f64::from(clamped));
        }
    }

    pub fn reset(&mut self) {
        self.timbre_lp_state = 0.0;
        self.vibrato_phase = 0.0;
        self.cc1_smoother.reset(self.cc1_smoother.target());
        self.cc11_smoother.reset(self.cc11_smoother.target());
        self.cc7_smoother.reset(self.cc7_smoother.target());
        self.vib_depth_smoother
            .reset(self.vib_depth_smoother.target());
        self.vib_rate_smoother
            .reset(self.vib_rate_smoother.target());
        self.mute_gain_smoother
            .reset(self.mute_gain_smoother.target());
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let cc1 = self.cc1_smoother.next() as f32;
        let cc11 = self.cc11_smoother.next() as f32;
        let cc7 = self.cc7_smoother.next() as f32;
        let vib_depth = self.vib_depth_smoother.next() as f32;
        let vib_rate = self.vib_rate_smoother.next() as f32;
        let mute_gain = self.mute_gain_smoother.next() as f32;

        let max_cutoff = (self.sample_rate * 0.45).min(TIMBRE_MAX_CUTOFF_HZ);
        let min_cutoff = TIMBRE_MIN_CUTOFF_HZ.min(max_cutoff);
        let ratio = (max_cutoff / min_cutoff).max(1.0);
        let cutoff_hz = min_cutoff * ratio.powf(cc1.clamp(0.0, 1.0));
        let coeff = (1.0 - (-TAU * cutoff_hz / self.sample_rate).exp()).clamp(0.001, 1.0);

        self.timbre_lp_state =
            flush_denormal_f32(self.timbre_lp_state + coeff * (input - self.timbre_lp_state));

        self.vibrato_phase += vib_rate / self.sample_rate;
        if self.vibrato_phase >= 1.0 {
            self.vibrato_phase -= 1.0;
        }
        let vib_mod = 1.0 + VIBRATO_AMPLITUDE_DEPTH * vib_depth * (TAU * self.vibrato_phase).sin();

        let dynamic_gain = (0.25 + 0.75 * cc1) * cc11 * cc7 * mute_gain * vib_mod;
        flush_denormal_f32(self.timbre_lp_state * dynamic_gain)
    }
}
