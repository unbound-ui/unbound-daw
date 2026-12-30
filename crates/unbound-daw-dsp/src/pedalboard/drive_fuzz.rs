use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::fx_delay_mod::{OnePoleHighPass, OnePoleLowPass};
use crate::pedalboard::{
    DEFAULT_PARAM_SMOOTH_TAU_MS, PedalboardError, sanitize_sample, validate_range,
    validate_sample_rate,
};
use crate::smoother::{ParamSmoother, flush_denormal};

const HALF_BAND_COEFFS_A: [f64; 3] = [
    0.079_866_426_236_357_51,
    0.545_353_651_071_132_2,
    0.903_647_028_630_033_8,
];

const HALF_BAND_COEFFS_B: [f64; 3] = [
    0.283_829_344_874_109_93,
    0.752_484_410_221_303_1,
    0.977_549_469_506_247_3,
];

#[derive(Debug, Clone, Copy)]
struct AllpassSection {
    coeff: f64,
    x_prev: f64,
    y_prev: f64,
}

impl AllpassSection {
    const fn new(coeff: f64) -> Self {
        Self {
            coeff,
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let y = flush_denormal(self.coeff * (input - self.y_prev) + self.x_prev);
        self.x_prev = flush_denormal(input);
        self.y_prev = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct HalfBandStage2x {
    branch_a: [AllpassSection; 3],
    branch_b: [AllpassSection; 3],
}

impl HalfBandStage2x {
    const fn new() -> Self {
        Self {
            branch_a: [
                AllpassSection::new(HALF_BAND_COEFFS_A[0]),
                AllpassSection::new(HALF_BAND_COEFFS_A[1]),
                AllpassSection::new(HALF_BAND_COEFFS_A[2]),
            ],
            branch_b: [
                AllpassSection::new(HALF_BAND_COEFFS_B[0]),
                AllpassSection::new(HALF_BAND_COEFFS_B[1]),
                AllpassSection::new(HALF_BAND_COEFFS_B[2]),
            ],
        }
    }

    fn reset(&mut self) {
        for section in &mut self.branch_a {
            section.reset();
        }
        for section in &mut self.branch_b {
            section.reset();
        }
    }

    #[inline]
    fn process_branch_a(&mut self, mut x: f64) -> f64 {
        for section in &mut self.branch_a {
            x = section.process(x);
        }
        x
    }

    #[inline]
    fn process_branch_b(&mut self, mut x: f64) -> f64 {
        for section in &mut self.branch_b {
            x = section.process(x);
        }
        x
    }

    #[inline]
    fn upsample(&mut self, input: f64) -> [f64; 2] {
        let y0 = self.process_branch_a(input);
        let y1 = self.process_branch_b(input);
        [y0, y1]
    }

    #[inline]
    fn downsample(&mut self, x0: f64, x1: f64) -> f64 {
        let a = self.process_branch_a(x1);
        let b = self.process_branch_b(x0);
        flush_denormal(0.5 * (a + b))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Oversampler4x {
    up_stage1: HalfBandStage2x,
    up_stage2: HalfBandStage2x,
    down_stage1: HalfBandStage2x,
    down_stage2: HalfBandStage2x,
}

impl Default for Oversampler4x {
    fn default() -> Self {
        Self::new()
    }
}

impl Oversampler4x {
    pub const fn new() -> Self {
        Self {
            up_stage1: HalfBandStage2x::new(),
            up_stage2: HalfBandStage2x::new(),
            down_stage1: HalfBandStage2x::new(),
            down_stage2: HalfBandStage2x::new(),
        }
    }

    pub fn reset(&mut self) {
        self.up_stage1.reset();
        self.up_stage2.reset();
        self.down_stage1.reset();
        self.down_stage2.reset();
    }

    #[inline]
    pub fn upsample(&mut self, input: f64) -> [f64; 4] {
        let s1 = self.up_stage1.upsample(sanitize_sample(input));
        let s2a = self.up_stage2.upsample(s1[0]);
        let s2b = self.up_stage2.upsample(s1[1]);
        [s2a[0], s2a[1], s2b[0], s2b[1]]
    }

    #[inline]
    pub fn downsample(&mut self, samples: [f64; 4]) -> f64 {
        let d0 = self.down_stage1.downsample(samples[0], samples[1]);
        let d1 = self.down_stage1.downsample(samples[2], samples[3]);
        self.down_stage2.downsample(d0, d1)
    }
}

#[derive(Debug, Clone, Copy)]
struct PedalBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl PedalBiquad {
    const fn identity() -> Self {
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

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_peaking(&mut self, freq_hz: f64, q: f64, gain_db: f64, sample_rate_hz: f64) {
        let fc = freq_hz.clamp(20.0, 0.45 * sample_rate_hz);
        let safe_q = q.clamp(0.1, 20.0);
        let amp = 10.0_f64.powf(gain_db / 40.0);
        let omega = TAU * fc / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * safe_q);

        let b0 = 1.0 + alpha * amp;
        let b1 = -2.0 * cos_w;
        let b2 = 1.0 - alpha * amp;
        let a0 = 1.0 + alpha / amp;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha / amp;

        let inv_a0 = 1.0 / a0.max(1e-12);
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_sample(input);
        let y = flush_denormal(self.b0 * x + self.z1);
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OverdriveParams {
    pub drive: f64,
    pub tone: f64,
    pub level: f64,
}

impl Default for OverdriveParams {
    fn default() -> Self {
        Self {
            drive: 0.55,
            tone: 0.55,
            level: 0.65,
        }
    }
}

impl OverdriveParams {
    pub fn validate(&self) -> Result<(), PedalboardError> {
        validate_range("overdrive.drive", self.drive, 0.0, 1.0)?;
        validate_range("overdrive.tone", self.tone, 0.0, 1.0)?;
        validate_range("overdrive.level", self.level, 0.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct OverdriveChannel {
    mid_hump: PedalBiquad,
    oversampler: Oversampler4x,
    dc_blocker: OnePoleHighPass,
    tone_filter: OnePoleLowPass,
}

impl OverdriveChannel {
    fn new(sample_rate_hz: f64, params: OverdriveParams) -> Self {
        let mut mid_hump = PedalBiquad::identity();
        mid_hump.set_peaking(720.0, 0.9, 4.0 + params.drive * 6.5, sample_rate_hz);
        let tone_hz = overdrive_tone_hz(params.tone);
        Self {
            mid_hump,
            oversampler: Oversampler4x::new(),
            dc_blocker: OnePoleHighPass::new(20.0, sample_rate_hz),
            tone_filter: OnePoleLowPass::new(tone_hz, sample_rate_hz),
        }
    }

    fn reset(&mut self) {
        self.mid_hump.reset();
        self.oversampler.reset();
        self.dc_blocker.reset();
        self.tone_filter.reset();
    }

    fn update_filters(&mut self, sample_rate_hz: f64, drive: f64, tone: f64) {
        self.mid_hump
            .set_peaking(720.0, 0.9, 4.0 + drive * 6.5, sample_rate_hz);
        self.tone_filter
            .set_cutoff(overdrive_tone_hz(tone), sample_rate_hz);
    }

    #[inline]
    fn process_sample(&mut self, input: f64, drive: f64, level: f64) -> f64 {
        let shaped = self.mid_hump.process(sanitize_sample(input));
        let pre_gain = 1.4 + drive * 16.0;
        let up = self.oversampler.upsample(shaped);
        let mut clipped = [0.0_f64; 4];
        for i in 0..4 {
            clipped[i] = asymmetric_diode_soft_clip(up[i] * pre_gain);
        }
        let down = self.oversampler.downsample(clipped);
        let dc_free = self.dc_blocker.process(down);
        let toned = self.tone_filter.process(dc_free);
        flush_denormal(toned * (level * 1.6))
    }
}

#[inline]
fn overdrive_tone_hz(tone: f64) -> f64 {
    850.0 * 2.0_f64.powf(tone.clamp(0.0, 1.0) * 3.0)
}

#[inline]
fn asymmetric_diode_soft_clip(x: f64) -> f64 {
    let clipped = if x >= 0.0 {
        x.tanh()
    } else {
        0.62 * (x / 0.62).tanh()
    };
    flush_denormal(clipped)
}

#[derive(Debug, Clone)]
pub struct OverdrivePedal {
    sample_rate_hz: f64,
    params: OverdriveParams,
    drive_smoother: ParamSmoother,
    level_smoother: ParamSmoother,
    left: OverdriveChannel,
    right: OverdriveChannel,
}

impl OverdrivePedal {
    pub fn new(sample_rate_hz: f64, params: OverdriveParams) -> Result<Self, PedalboardError> {
        validate_sample_rate(sample_rate_hz)?;
        params.validate()?;
        Ok(Self {
            sample_rate_hz,
            params,
            drive_smoother: ParamSmoother::new(
                params.drive,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            level_smoother: ParamSmoother::new(
                params.level,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            left: OverdriveChannel::new(sample_rate_hz, params),
            right: OverdriveChannel::new(sample_rate_hz, params),
        })
    }

    pub fn params(&self) -> OverdriveParams {
        self.params
    }

    pub fn set_params(&mut self, params: OverdriveParams) -> Result<(), PedalboardError> {
        params.validate()?;
        self.params = params;
        self.drive_smoother.set_target(params.drive);
        self.level_smoother.set_target(params.level);
        self.left
            .update_filters(self.sample_rate_hz, params.drive, params.tone);
        self.right
            .update_filters(self.sample_rate_hz, params.drive, params.tone);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.drive_smoother.reset(self.params.drive);
        self.level_smoother.reset(self.params.level);
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let drive = self.drive_smoother.next();
        let level = self.level_smoother.next();
        let out_l = self.left.process_sample(in_l, drive, level);
        let out_r = self.right.process_sample(in_r, drive, level);
        (out_l, out_r)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FuzzParams {
    pub fuzz: f64,
    pub bias_sag_gate: f64,
    pub tone: f64,
    pub level: f64,
}

impl Default for FuzzParams {
    fn default() -> Self {
        Self {
            fuzz: 0.7,
            bias_sag_gate: 0.2,
            tone: 0.5,
            level: 0.6,
        }
    }
}

impl FuzzParams {
    pub fn validate(&self) -> Result<(), PedalboardError> {
        validate_range("fuzz.fuzz", self.fuzz, 0.0, 1.0)?;
        validate_range("fuzz.bias_sag_gate", self.bias_sag_gate, 0.0, 1.0)?;
        validate_range("fuzz.tone", self.tone, 0.0, 1.0)?;
        validate_range("fuzz.level", self.level, 0.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct FuzzChannel {
    oversampler: Oversampler4x,
    inter_stage_lp: OnePoleLowPass,
    dc_blocker: OnePoleHighPass,
    tone_lp: OnePoleLowPass,
    tone_hp: OnePoleHighPass,
    env: f64,
    attack_coeff: f64,
    release_coeff: f64,
}

impl FuzzChannel {
    fn new(sample_rate_hz: f64) -> Self {
        let attack_coeff = 1.0 - (-1.0 / (0.0015 * sample_rate_hz).max(1.0)).exp();
        let release_coeff = 1.0 - (-1.0 / (0.040 * sample_rate_hz).max(1.0)).exp();
        Self {
            oversampler: Oversampler4x::new(),
            inter_stage_lp: OnePoleLowPass::new(4_800.0, sample_rate_hz * 4.0),
            dc_blocker: OnePoleHighPass::new(22.0, sample_rate_hz),
            tone_lp: OnePoleLowPass::new(720.0, sample_rate_hz),
            tone_hp: OnePoleHighPass::new(1_650.0, sample_rate_hz),
            env: 0.0,
            attack_coeff,
            release_coeff,
        }
    }

    fn reset(&mut self) {
        self.oversampler.reset();
        self.inter_stage_lp.reset();
        self.dc_blocker.reset();
        self.tone_lp.reset();
        self.tone_hp.reset();
        self.env = 0.0;
    }

    #[inline]
    fn process_sample(
        &mut self,
        input: f64,
        fuzz: f64,
        bias_sag_gate: f64,
        tone: f64,
        level: f64,
    ) -> f64 {
        let x = sanitize_sample(input);
        let abs_x = x.abs();
        let coeff = if abs_x > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env = flush_denormal(self.env + coeff * (abs_x - self.env));

        let gate_gain = if bias_sag_gate <= 1e-6 {
            1.0
        } else {
            let threshold = 0.002 + bias_sag_gate * bias_sag_gate * 0.14;
            let knee = threshold * 0.45;
            if self.env <= threshold - knee {
                0.0
            } else if self.env >= threshold + knee {
                1.0
            } else {
                let u = (self.env - (threshold - knee)) / (2.0 * knee).max(1e-9);
                u * u * (3.0 - 2.0 * u)
            }
        };

        let gated = x * gate_gain;
        let up = self.oversampler.upsample(gated);
        let gain1 = 2.5 + fuzz * 24.0;
        let gain2 = 1.8 + fuzz * 12.0;
        let sag_bias = bias_sag_gate * 0.35;
        let mut out_up = [0.0_f64; 4];

        for i in 0..4 {
            let s1_in = up[i] * gain1 - sag_bias * gate_gain * (1.0 - gate_gain * 0.5);
            let s1 = hard_fuzz_stage(s1_in) * gate_gain;
            let damped = self.inter_stage_lp.process(s1);
            let s2 = hard_fuzz_stage(damped * gain2) * gate_gain;
            out_up[i] = s2;
        }

        let down = self.oversampler.downsample(out_up);
        let dc_free = self.dc_blocker.process(down);
        let low = self.tone_lp.process(dc_free);
        let high = self.tone_hp.process(dc_free);
        let t = tone.clamp(0.0, 1.0);
        let toned = low * (1.0 - t) + high * t + dc_free * 0.25;
        flush_denormal(toned * (level * 1.15))
    }
}

#[inline]
fn hard_fuzz_stage(x: f64) -> f64 {
    let clamped = x.clamp(-1.0, 1.0);
    let soft = (x * 1.6).tanh();
    flush_denormal(0.65 * clamped + 0.35 * soft)
}

#[derive(Debug, Clone)]
pub struct FuzzPedal {
    params: FuzzParams,
    fuzz_smoother: ParamSmoother,
    sag_smoother: ParamSmoother,
    tone_smoother: ParamSmoother,
    level_smoother: ParamSmoother,
    left: FuzzChannel,
    right: FuzzChannel,
}

impl FuzzPedal {
    pub fn new(sample_rate_hz: f64, params: FuzzParams) -> Result<Self, PedalboardError> {
        validate_sample_rate(sample_rate_hz)?;
        params.validate()?;
        Ok(Self {
            params,
            fuzz_smoother: ParamSmoother::new(
                params.fuzz,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            sag_smoother: ParamSmoother::new(
                params.bias_sag_gate,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            tone_smoother: ParamSmoother::new(
                params.tone,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            level_smoother: ParamSmoother::new(
                params.level,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            left: FuzzChannel::new(sample_rate_hz),
            right: FuzzChannel::new(sample_rate_hz),
        })
    }

    pub fn params(&self) -> FuzzParams {
        self.params
    }

    pub fn set_params(&mut self, params: FuzzParams) -> Result<(), PedalboardError> {
        params.validate()?;
        self.params = params;
        self.fuzz_smoother.set_target(params.fuzz);
        self.sag_smoother.set_target(params.bias_sag_gate);
        self.tone_smoother.set_target(params.tone);
        self.level_smoother.set_target(params.level);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.fuzz_smoother.reset(self.params.fuzz);
        self.sag_smoother.reset(self.params.bias_sag_gate);
        self.tone_smoother.reset(self.params.tone);
        self.level_smoother.reset(self.params.level);
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let fuzz = self.fuzz_smoother.next();
        let sag = self.sag_smoother.next();
        let tone = self.tone_smoother.next();
        let level = self.level_smoother.next();
        let out_l = self.left.process_sample(in_l, fuzz, sag, tone, level);
        let out_r = self.right.process_sample(in_r, fuzz, sag, tone, level);
        (out_l, out_r)
    }
}
