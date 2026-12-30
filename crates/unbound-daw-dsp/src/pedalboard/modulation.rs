use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::fx_delay_mod::{FractionalDelayLine, InterpolationMode, OnePoleLowPass, PhaseLfo};
use crate::pedalboard::{
    DEFAULT_PARAM_SMOOTH_TAU_MS, PedalboardError, equal_power_mix, sanitize_sample, soft_limit,
    validate_range, validate_sample_rate,
};
use crate::smoother::{ParamSmoother, flush_denormal};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChorusParams {
    pub rate_hz: f64,
    pub depth: f64,
    pub tone: f64,
    pub mix: f64,
}

impl Default for ChorusParams {
    fn default() -> Self {
        Self {
            rate_hz: 0.9,
            depth: 0.55,
            tone: 0.65,
            mix: 0.5,
        }
    }
}

impl ChorusParams {
    pub fn validate(&self) -> Result<(), PedalboardError> {
        validate_range("chorus.rate_hz", self.rate_hz, 0.05, 8.0)?;
        validate_range("chorus.depth", self.depth, 0.0, 1.0)?;
        validate_range("chorus.tone", self.tone, 0.0, 1.0)?;
        validate_range("chorus.mix", self.mix, 0.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct ChorusChannel {
    delay: FractionalDelayLine,
    bbd_lp: OnePoleLowPass,
    lfo: PhaseLfo,
    feedback_state: f64,
}

impl ChorusChannel {
    fn new(sample_rate_hz: f64, initial_phase: f64, tone: f64) -> Self {
        let max_delay_samples = ((0.045 * sample_rate_hz).ceil() as usize).max(32);
        Self {
            delay: FractionalDelayLine::new(max_delay_samples),
            bbd_lp: OnePoleLowPass::new(chorus_tone_hz(tone), sample_rate_hz),
            lfo: PhaseLfo::new(initial_phase),
            feedback_state: 0.0,
        }
    }

    fn reset(&mut self) {
        self.delay.reset();
        self.bbd_lp.reset();
        self.lfo.reset();
        self.feedback_state = 0.0;
    }

    fn set_tone(&mut self, tone: f64, sample_rate_hz: f64) {
        self.bbd_lp.set_cutoff(chorus_tone_hz(tone), sample_rate_hz);
    }

    #[inline]
    fn process_sample(
        &mut self,
        input: f64,
        sample_rate_hz: f64,
        rate_hz: f64,
        depth: f64,
        mix: f64,
    ) -> f64 {
        let dry = sanitize_sample(input);
        let write_in = soft_limit(dry + self.feedback_state * 0.18);
        self.delay.write(write_in);

        let phase = self.lfo.advance(rate_hz, sample_rate_hz);
        let lfo1 = PhaseLfo::sine_at(phase);
        let lfo2 = PhaseLfo::sine_at(phase + 0.5);

        let base1_ms = 8.0;
        let base2_ms = 13.5;
        let swing_ms = depth * 4.8;
        let d1_samples = ((base1_ms + swing_ms * lfo1) * 0.001 * sample_rate_hz).max(1.0);
        let d2_samples = ((base2_ms + swing_ms * 0.85 * lfo2) * 0.001 * sample_rate_hz).max(1.0);

        let v1 = self.delay.read(d1_samples, InterpolationMode::Hermite);
        let v2 = self.delay.read(d2_samples, InterpolationMode::Hermite);
        let wet_raw = 0.5 * (v1 + v2);
        let wet = self.bbd_lp.process(wet_raw);
        self.feedback_state = flush_denormal(wet);

        flush_denormal(equal_power_mix(dry, wet, mix))
    }
}

#[inline]
fn chorus_tone_hz(tone: f64) -> f64 {
    1_800.0 * 2.0_f64.powf(tone.clamp(0.0, 1.0) * 2.3)
}

#[derive(Debug, Clone)]
pub struct ChorusPedal {
    sample_rate_hz: f64,
    params: ChorusParams,
    rate_smoother: ParamSmoother,
    depth_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    left: ChorusChannel,
    right: ChorusChannel,
}

impl ChorusPedal {
    pub fn new(sample_rate_hz: f64, params: ChorusParams) -> Result<Self, PedalboardError> {
        validate_sample_rate(sample_rate_hz)?;
        params.validate()?;
        Ok(Self {
            sample_rate_hz,
            params,
            rate_smoother: ParamSmoother::new(
                params.rate_hz,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            depth_smoother: ParamSmoother::new(
                params.depth,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            mix_smoother: ParamSmoother::new(
                params.mix,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            left: ChorusChannel::new(sample_rate_hz, 0.0, params.tone),
            right: ChorusChannel::new(sample_rate_hz, 0.25, params.tone),
        })
    }

    pub fn params(&self) -> ChorusParams {
        self.params
    }

    pub fn set_params(&mut self, params: ChorusParams) -> Result<(), PedalboardError> {
        params.validate()?;
        self.params = params;
        self.rate_smoother.set_target(params.rate_hz);
        self.depth_smoother.set_target(params.depth);
        self.mix_smoother.set_target(params.mix);
        self.left.set_tone(params.tone, self.sample_rate_hz);
        self.right.set_tone(params.tone, self.sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.rate_smoother.reset(self.params.rate_hz);
        self.depth_smoother.reset(self.params.depth);
        self.mix_smoother.reset(self.params.mix);
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let rate = self.rate_smoother.next();
        let depth = self.depth_smoother.next();
        let mix = self.mix_smoother.next();
        let out_l = self
            .left
            .process_sample(in_l, self.sample_rate_hz, rate, depth, mix);
        let out_r = self
            .right
            .process_sample(in_r, self.sample_rate_hz, rate, depth, mix);
        (out_l, out_r)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaserStages {
    Four,
    Six,
    Eight,
}

impl PhaserStages {
    pub const fn count(self) -> usize {
        match self {
            Self::Four => 4,
            Self::Six => 6,
            Self::Eight => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhaserParams {
    pub stages: PhaserStages,
    pub rate_hz: f64,
    pub depth: f64,
    pub feedback: f64,
    pub mix: f64,
}

impl Default for PhaserParams {
    fn default() -> Self {
        Self {
            stages: PhaserStages::Four,
            rate_hz: 0.65,
            depth: 0.7,
            feedback: 0.45,
            mix: 0.5,
        }
    }
}

impl PhaserParams {
    pub fn validate(&self) -> Result<(), PedalboardError> {
        validate_range("phaser.rate_hz", self.rate_hz, 0.05, 10.0)?;
        validate_range("phaser.depth", self.depth, 0.0, 1.0)?;
        validate_range("phaser.feedback", self.feedback, -0.85, 0.85)?;
        validate_range("phaser.mix", self.mix, 0.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct FirstOrderAllpass {
    x_prev: f64,
    y_prev: f64,
}

impl FirstOrderAllpass {
    const fn new() -> Self {
        Self {
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let y = flush_denormal(-coeff * input + self.x_prev + coeff * self.y_prev);
        self.x_prev = flush_denormal(input);
        self.y_prev = y;
        y
    }
}

#[derive(Debug, Clone)]
struct PhaserChannel {
    stages: [FirstOrderAllpass; 8],
    lfo: PhaseLfo,
    feedback_state: f64,
}

impl PhaserChannel {
    fn new(initial_phase: f64) -> Self {
        Self {
            stages: [FirstOrderAllpass::new(); 8],
            lfo: PhaseLfo::new(initial_phase),
            feedback_state: 0.0,
        }
    }

    fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
        self.lfo.reset();
        self.feedback_state = 0.0;
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn process_sample(
        &mut self,
        input: f64,
        sample_rate_hz: f64,
        stage_count: usize,
        rate_hz: f64,
        depth: f64,
        feedback: f64,
        mix: f64,
    ) -> f64 {
        let dry = sanitize_sample(input);
        let phase = self.lfo.advance(rate_hz, sample_rate_hz);
        let lfo_unipolar = 0.5 * (PhaseLfo::sine_at(phase) + 1.0);
        let sweep_octaves = depth * 4.2 * lfo_unipolar;
        let center_hz = (220.0 * 2.0_f64.powf(sweep_octaves)).clamp(80.0, 0.42 * sample_rate_hz);
        let tan_val = (PI * center_hz / sample_rate_hz).tan();
        let coeff = (1.0 - tan_val) / (1.0 + tan_val);

        let mut sig = soft_limit(dry + self.feedback_state * feedback);
        for stage in self.stages.iter_mut().take(stage_count) {
            sig = stage.process(sig, coeff);
        }
        self.feedback_state = flush_denormal(sig);
        let out = dry * (1.0 - 0.5 * mix) + sig * (0.5 * mix);
        flush_denormal(out)
    }
}

#[derive(Debug, Clone)]
pub struct PhaserPedal {
    sample_rate_hz: f64,
    params: PhaserParams,
    rate_smoother: ParamSmoother,
    depth_smoother: ParamSmoother,
    feedback_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    left: PhaserChannel,
    right: PhaserChannel,
}

impl PhaserPedal {
    pub fn new(sample_rate_hz: f64, params: PhaserParams) -> Result<Self, PedalboardError> {
        validate_sample_rate(sample_rate_hz)?;
        params.validate()?;
        Ok(Self {
            sample_rate_hz,
            params,
            rate_smoother: ParamSmoother::new(
                params.rate_hz,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            depth_smoother: ParamSmoother::new(
                params.depth,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            feedback_smoother: ParamSmoother::new(
                params.feedback,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            mix_smoother: ParamSmoother::new(
                params.mix,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            left: PhaserChannel::new(0.0),
            right: PhaserChannel::new(0.25),
        })
    }

    pub fn params(&self) -> PhaserParams {
        self.params
    }

    pub fn set_params(&mut self, params: PhaserParams) -> Result<(), PedalboardError> {
        params.validate()?;
        self.params = params;
        self.rate_smoother.set_target(params.rate_hz);
        self.depth_smoother.set_target(params.depth);
        self.feedback_smoother.set_target(params.feedback);
        self.mix_smoother.set_target(params.mix);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.rate_smoother.reset(self.params.rate_hz);
        self.depth_smoother.reset(self.params.depth);
        self.feedback_smoother.reset(self.params.feedback);
        self.mix_smoother.reset(self.params.mix);
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let rate = self.rate_smoother.next();
        let depth = self.depth_smoother.next();
        let feedback = self.feedback_smoother.next();
        let mix = self.mix_smoother.next();
        let count = self.params.stages.count();
        let out_l =
            self.left
                .process_sample(in_l, self.sample_rate_hz, count, rate, depth, feedback, mix);
        let out_r =
            self.right
                .process_sample(in_r, self.sample_rate_hz, count, rate, depth, feedback, mix);
        (out_l, out_r)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FlangerParams {
    pub rate_hz: f64,
    pub depth: f64,
    pub manual_ms: f64,
    pub feedback: f64,
    pub through_zero: bool,
    pub mix: f64,
}

impl Default for FlangerParams {
    fn default() -> Self {
        Self {
            rate_hz: 0.45,
            depth: 0.7,
            manual_ms: 2.5,
            feedback: 0.45,
            through_zero: true,
            mix: 0.5,
        }
    }
}

impl FlangerParams {
    pub fn validate(&self) -> Result<(), PedalboardError> {
        validate_range("flanger.rate_hz", self.rate_hz, 0.05, 8.0)?;
        validate_range("flanger.depth", self.depth, 0.0, 1.0)?;
        validate_range("flanger.manual_ms", self.manual_ms, 0.3, 10.0)?;
        validate_range("flanger.feedback", self.feedback, -0.85, 0.85)?;
        validate_range("flanger.mix", self.mix, 0.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct FlangerChannel {
    wet_delay: FractionalDelayLine,
    ref_delay: FractionalDelayLine,
    lfo: PhaseLfo,
    feedback_state: f64,
}

impl FlangerChannel {
    fn new(sample_rate_hz: f64, initial_phase: f64) -> Self {
        let max_delay_samples = ((0.025 * sample_rate_hz).ceil() as usize).max(32);
        Self {
            wet_delay: FractionalDelayLine::new(max_delay_samples),
            ref_delay: FractionalDelayLine::new(max_delay_samples),
            lfo: PhaseLfo::new(initial_phase),
            feedback_state: 0.0,
        }
    }

    fn reset(&mut self) {
        self.wet_delay.reset();
        self.ref_delay.reset();
        self.lfo.reset();
        self.feedback_state = 0.0;
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn process_sample(
        &mut self,
        input: f64,
        sample_rate_hz: f64,
        rate_hz: f64,
        depth: f64,
        manual_ms: f64,
        feedback: f64,
        through_zero: bool,
        mix: f64,
    ) -> f64 {
        let dry = sanitize_sample(input);
        let phase = self.lfo.advance(rate_hz, sample_rate_hz);
        let lfo = PhaseLfo::triangle_at(phase);

        let write_wet = soft_limit(dry + self.feedback_state * feedback);
        self.wet_delay.write(write_wet);
        self.ref_delay.write(dry);

        let (dry_aligned, wet_signed) = if through_zero {
            let center_ms = manual_ms.clamp(1.2, 8.0);
            let span_ms = (center_ms - 0.3).min(4.0) * depth;
            let wet_ms = (center_ms + lfo * span_ms).clamp(0.3, 10.0);
            let ref_samples = (center_ms * 0.001 * sample_rate_hz).max(1.0);
            let wet_samples = (wet_ms * 0.001 * sample_rate_hz).max(1.0);
            let ref_sig = self.ref_delay.read(ref_samples, InterpolationMode::Hermite);
            let wet_sig = self.wet_delay.read(wet_samples, InterpolationMode::Hermite);
            (ref_sig, -wet_sig)
        } else {
            let lfo_uni = 0.5 * (lfo + 1.0);
            let max_span_ms = (10.0 - manual_ms).max(0.0);
            let wet_ms = (manual_ms + lfo_uni * depth * max_span_ms).clamp(0.3, 10.0);
            let wet_samples = (wet_ms * 0.001 * sample_rate_hz).max(1.0);
            let wet_sig = self.wet_delay.read(wet_samples, InterpolationMode::Hermite);
            (dry, wet_sig)
        };

        self.feedback_state = flush_denormal(wet_signed);
        let out = dry_aligned * (1.0 - 0.5 * mix) + wet_signed * (0.5 * mix);
        flush_denormal(out)
    }
}

#[derive(Debug, Clone)]
pub struct FlangerPedal {
    sample_rate_hz: f64,
    params: FlangerParams,
    rate_smoother: ParamSmoother,
    depth_smoother: ParamSmoother,
    manual_smoother: ParamSmoother,
    feedback_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    left: FlangerChannel,
    right: FlangerChannel,
}

impl FlangerPedal {
    pub fn new(sample_rate_hz: f64, params: FlangerParams) -> Result<Self, PedalboardError> {
        validate_sample_rate(sample_rate_hz)?;
        params.validate()?;
        Ok(Self {
            sample_rate_hz,
            params,
            rate_smoother: ParamSmoother::new(
                params.rate_hz,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            depth_smoother: ParamSmoother::new(
                params.depth,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            manual_smoother: ParamSmoother::new(
                params.manual_ms,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            feedback_smoother: ParamSmoother::new(
                params.feedback,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            mix_smoother: ParamSmoother::new(
                params.mix,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            left: FlangerChannel::new(sample_rate_hz, 0.0),
            right: FlangerChannel::new(sample_rate_hz, 0.125),
        })
    }

    pub fn params(&self) -> FlangerParams {
        self.params
    }

    pub fn set_params(&mut self, params: FlangerParams) -> Result<(), PedalboardError> {
        params.validate()?;
        self.params = params;
        self.rate_smoother.set_target(params.rate_hz);
        self.depth_smoother.set_target(params.depth);
        self.manual_smoother.set_target(params.manual_ms);
        self.feedback_smoother.set_target(params.feedback);
        self.mix_smoother.set_target(params.mix);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.rate_smoother.reset(self.params.rate_hz);
        self.depth_smoother.reset(self.params.depth);
        self.manual_smoother.reset(self.params.manual_ms);
        self.feedback_smoother.reset(self.params.feedback);
        self.mix_smoother.reset(self.params.mix);
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let rate = self.rate_smoother.next();
        let depth = self.depth_smoother.next();
        let manual_ms = self.manual_smoother.next();
        let feedback = self.feedback_smoother.next();
        let mix = self.mix_smoother.next();
        let out_l = self.left.process_sample(
            in_l,
            self.sample_rate_hz,
            rate,
            depth,
            manual_ms,
            feedback,
            self.params.through_zero,
            mix,
        );
        let out_r = self.right.process_sample(
            in_r,
            self.sample_rate_hz,
            rate,
            depth,
            manual_ms,
            feedback,
            self.params.through_zero,
            mix,
        );
        (out_l, out_r)
    }
}
