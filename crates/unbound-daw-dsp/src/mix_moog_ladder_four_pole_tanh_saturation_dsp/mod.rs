#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_RESONANCE: f64 = 0.0;
const MAX_RESONANCE: f64 = 4.0;
const MIN_DRIVE: f64 = 0.1;
const MAX_DRIVE: f64 = 12.0;
const MIN_OUTPUT_TRIM: f64 = 0.0;
const MAX_OUTPUT_TRIM: f64 = 4.0;
const MIN_MIX: f64 = 0.0;
const MAX_MIX: f64 = 1.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-18;
const MAX_ABS_EXP_ARG: f64 = 40.0;
const MAX_INTEGRATOR_GAIN: f64 = 0.85;
const PASSBAND_COMP_FACTOR: f64 = 0.5;
const CLIP_THRESHOLD: f64 = 1.0;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum LadderError {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidResonance,
    InvalidDrive,
    InvalidOutputTrim,
    InvalidMix,
    InvalidOversample,
    InvalidSlope,
    InvalidBufferLength,
    NonFiniteInput,
}

impl LadderError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCutoffHz => {
                "截止频率无效，必须为有限数值且位于 10 Hz 至奈奎斯特频率的 45% 之间"
            }
            Self::InvalidResonance => "共振参数无效，必须为有限数值且位于 0.0 至 4.0 之间",
            Self::InvalidDrive => "驱动增益无效，必须为有限数值且位于 0.1 至 12.0 之间",
            Self::InvalidOutputTrim => "输出补偿无效，必须为有限数值且位于 0.0 至 4.0 之间",
            Self::InvalidMix => "干湿比无效，必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidOversample => "过采样倍率无效，仅支持 1、2 或 4",
            Self::InvalidSlope => "滤波斜率无效，仅支持一阶至四阶",
            Self::InvalidBufferLength => "输入与输出缓冲区长度不一致",
            Self::NonFiniteInput => "输入信号包含非有限数值",
        }
    }
}

impl fmt::Display for LadderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum LadderSlope {
    OnePole,
    TwoPole,
    ThreePole,
    FourPole,
}

impl LadderSlope {
    pub fn from_poles(poles: usize) -> Result<Self, LadderError> {
        match poles {
            1 => Ok(Self::OnePole),
            2 => Ok(Self::TwoPole),
            3 => Ok(Self::ThreePole),
            4 => Ok(Self::FourPole),
            _ => Err(LadderError::InvalidSlope),
        }
    }

    pub fn poles(self) -> usize {
        match self {
            Self::OnePole => 1,
            Self::TwoPole => 2,
            Self::ThreePole => 3,
            Self::FourPole => 4,
        }
    }

    pub fn stage_index(self) -> usize {
        self.poles() - 1
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OnePole => "一阶 6 dB/倍频程",
            Self::TwoPole => "二阶 12 dB/倍频程",
            Self::ThreePole => "三阶 18 dB/倍频程",
            Self::FourPole => "四阶 24 dB/倍频程",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LadderParams {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub drive: f64,
    pub output_trim: f64,
    pub mix: f64,
    pub oversample: u8,
    pub passband_compensation: bool,
    pub slope: LadderSlope,
}

impl LadderParams {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Result<Self, LadderError> {
        validate_sample_rate(sample_rate_hz)?;
        let params = Self {
            sample_rate_hz,
            cutoff_hz: 1_200.0,
            resonance: 0.7,
            drive: 1.5,
            output_trim: 1.0,
            mix: 1.0,
            oversample: 2,
            passband_compensation: true,
            slope: LadderSlope::FourPole,
        };
        params.validate()?;
        Ok(params)
    }

    pub fn validate(&self) -> Result<(), LadderError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_cutoff(self.cutoff_hz, self.sample_rate_hz)?;
        validate_range(
            self.resonance,
            MIN_RESONANCE,
            MAX_RESONANCE,
            LadderError::InvalidResonance,
        )?;
        validate_range(self.drive, MIN_DRIVE, MAX_DRIVE, LadderError::InvalidDrive)?;
        validate_range(
            self.output_trim,
            MIN_OUTPUT_TRIM,
            MAX_OUTPUT_TRIM,
            LadderError::InvalidOutputTrim,
        )?;
        validate_range(self.mix, MIN_MIX, MAX_MIX, LadderError::InvalidMix)?;
        if !matches!(self.oversample, 1 | 2 | 4) {
            return Err(LadderError::InvalidOversample);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LadderTelemetry {
    pub peak_abs: f64,
    pub rms: f64,
    pub clip_count: u64,
    pub processed_frames: u64,
    pub effective_cutoff_hz: f64,
    pub effective_resonance: f64,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MoogLadderSaturationDsp {
    params: LadderParams,
    integrator: [f64; 4],
    stage_tanh: [f64; 4],
    coeff_g: f64,
    comp_gain: f64,
    processed_frames: u64,
    last_output: f64,
}

impl MoogLadderSaturationDsp {
    pub fn new(params: LadderParams) -> Result<Self, LadderError> {
        params.validate()?;
        let coeff_g =
            compute_integrator_gain(params.cutoff_hz, params.sample_rate_hz, params.oversample);
        let comp_gain = if params.passband_compensation {
            PASSBAND_COMP_FACTOR
        } else {
            0.0
        };
        Ok(Self {
            params,
            integrator: [0.0; 4],
            stage_tanh: [0.0; 4],
            coeff_g,
            comp_gain,
            processed_frames: 0,
            last_output: 0.0,
        })
    }

    pub fn params(&self) -> LadderParams {
        self.params
    }

    pub fn set_params(&mut self, params: LadderParams) -> Result<(), LadderError> {
        params.validate()?;
        self.params = params;
        self.refresh_coefficients();
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), LadderError> {
        validate_cutoff(cutoff_hz, self.params.sample_rate_hz)?;
        self.params.cutoff_hz = cutoff_hz;
        self.refresh_coefficients();
        Ok(())
    }

    pub fn set_resonance(&mut self, resonance: f64) -> Result<(), LadderError> {
        validate_range(
            resonance,
            MIN_RESONANCE,
            MAX_RESONANCE,
            LadderError::InvalidResonance,
        )?;
        self.params.resonance = resonance;
        Ok(())
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), LadderError> {
        validate_range(drive, MIN_DRIVE, MAX_DRIVE, LadderError::InvalidDrive)?;
        self.params.drive = drive;
        Ok(())
    }

    pub fn set_output_trim(&mut self, output_trim: f64) -> Result<(), LadderError> {
        validate_range(
            output_trim,
            MIN_OUTPUT_TRIM,
            MAX_OUTPUT_TRIM,
            LadderError::InvalidOutputTrim,
        )?;
        self.params.output_trim = output_trim;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), LadderError> {
        validate_range(mix, MIN_MIX, MAX_MIX, LadderError::InvalidMix)?;
        self.params.mix = mix;
        Ok(())
    }

    pub fn set_slope(&mut self, slope: LadderSlope) {
        self.params.slope = slope;
    }

    pub fn set_oversample(&mut self, oversample: u8) -> Result<(), LadderError> {
        if !matches!(oversample, 1 | 2 | 4) {
            return Err(LadderError::InvalidOversample);
        }
        self.params.oversample = oversample;
        self.refresh_coefficients();
        Ok(())
    }

    pub fn set_passband_compensation(&mut self, enabled: bool) {
        self.params.passband_compensation = enabled;
        self.comp_gain = if enabled { PASSBAND_COMP_FACTOR } else { 0.0 };
    }

    pub fn reset(&mut self) {
        self.integrator = [0.0; 4];
        self.stage_tanh = [0.0; 4];
        self.processed_frames = 0;
        self.last_output = 0.0;
    }

    pub fn state_snapshot(&self) -> [f64; 4] {
        self.integrator
    }

    pub fn stage_outputs(&self) -> [f64; 4] {
        self.stage_tanh
    }

    pub fn processed_frames(&self) -> u64 {
        self.processed_frames
    }

    pub fn last_output(&self) -> f64 {
        self.last_output
    }

    pub fn effective_integrator_gain(&self) -> f64 {
        self.coeff_g
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let dry = sanitize_sample(input);
        let driven = dry * self.params.drive;
        let tap_idx = self.params.slope.stage_index();
        let steps = self.params.oversample as usize;
        let g = self.coeff_g;
        let k = self.params.resonance;
        let comp = self.comp_gain;

        let mut acc_wet = 0.0;
        let mut step = 0usize;
        while step < steps {
            let feedback = k * (self.stage_tanh[3] - comp * driven);
            let x0 = tanh_core(driven - feedback);
            let mut stage = 0usize;
            while stage < 4 {
                let src = if stage == 0 {
                    x0
                } else {
                    self.stage_tanh[stage - 1]
                };
                let next_state =
                    flush_denormal(self.integrator[stage] + g * (src - self.stage_tanh[stage]));
                let bounded_state = sanitize_sample(next_state).clamp(-16.0, 16.0);
                self.integrator[stage] = bounded_state;
                self.stage_tanh[stage] = tanh_core(bounded_state);
                stage += 1;
            }
            acc_wet += self.stage_tanh[tap_idx];
            step += 1;
        }

        let inv_steps = 1.0 / (steps as f64);
        let wet_raw = acc_wet * inv_steps;
        let wet = wet_raw * self.params.output_trim;
        let mixed = dry * (1.0 - self.params.mix) + wet * self.params.mix;
        let out = sanitize_sample(mixed);
        self.last_output = out;
        self.processed_frames = self.processed_frames.saturating_add(1);
        out
    }

    pub fn process_sample_f32(&mut self, input: f32) -> f32 {
        self.process_sample(input as f64) as f32
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<LadderTelemetry, LadderError> {
        if input.len() != output.len() {
            return Err(LadderError::InvalidBufferLength);
        }
        let mut peak_abs = 0.0;
        let mut sum_sq = 0.0;
        let mut clip_count = 0u64;
        let mut idx = 0usize;
        while idx < input.len() {
            let sample = input[idx];
            if !sample.is_finite() {
                return Err(LadderError::NonFiniteInput);
            }
            let out = self.process_sample(sample);
            output[idx] = out;
            let mag = abs_f64(out);
            if mag > peak_abs {
                peak_abs = mag;
            }
            if mag >= CLIP_THRESHOLD {
                clip_count = clip_count.saturating_add(1);
            }
            sum_sq += out * out;
            idx += 1;
        }
        let rms = if input.is_empty() {
            0.0
        } else {
            sqrt_core(sum_sq / (input.len() as f64))
        };
        Ok(LadderTelemetry {
            peak_abs,
            rms,
            clip_count,
            processed_frames: self.processed_frames,
            effective_cutoff_hz: self.params.cutoff_hz,
            effective_resonance: self.params.resonance,
        })
    }

    pub fn process_block_in_place(
        &mut self,
        buffer: &mut [f64],
    ) -> Result<LadderTelemetry, LadderError> {
        let mut peak_abs = 0.0;
        let mut sum_sq = 0.0;
        let mut clip_count = 0u64;
        let mut idx = 0usize;
        while idx < buffer.len() {
            let sample = buffer[idx];
            if !sample.is_finite() {
                return Err(LadderError::NonFiniteInput);
            }
            let out = self.process_sample(sample);
            buffer[idx] = out;
            let mag = abs_f64(out);
            if mag > peak_abs {
                peak_abs = mag;
            }
            if mag >= CLIP_THRESHOLD {
                clip_count = clip_count.saturating_add(1);
            }
            sum_sq += out * out;
            idx += 1;
        }
        let rms = if buffer.is_empty() {
            0.0
        } else {
            sqrt_core(sum_sq / (buffer.len() as f64))
        };
        Ok(LadderTelemetry {
            peak_abs,
            rms,
            clip_count,
            processed_frames: self.processed_frames,
            effective_cutoff_hz: self.params.cutoff_hz,
            effective_resonance: self.params.resonance,
        })
    }

    pub fn process_block_f32(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<LadderTelemetry, LadderError> {
        if input.len() != output.len() {
            return Err(LadderError::InvalidBufferLength);
        }
        let mut peak_abs = 0.0;
        let mut sum_sq = 0.0;
        let mut clip_count = 0u64;
        let mut idx = 0usize;
        while idx < input.len() {
            let sample = input[idx] as f64;
            if !sample.is_finite() {
                return Err(LadderError::NonFiniteInput);
            }
            let out = self.process_sample(sample);
            output[idx] = out as f32;
            let mag = abs_f64(out);
            if mag > peak_abs {
                peak_abs = mag;
            }
            if mag >= CLIP_THRESHOLD {
                clip_count = clip_count.saturating_add(1);
            }
            sum_sq += out * out;
            idx += 1;
        }
        let rms = if input.is_empty() {
            0.0
        } else {
            sqrt_core(sum_sq / (input.len() as f64))
        };
        Ok(LadderTelemetry {
            peak_abs,
            rms,
            clip_count,
            processed_frames: self.processed_frames,
            effective_cutoff_hz: self.params.cutoff_hz,
            effective_resonance: self.params.resonance,
        })
    }

    fn refresh_coefficients(&mut self) {
        self.coeff_g = compute_integrator_gain(
            self.params.cutoff_hz,
            self.params.sample_rate_hz,
            self.params.oversample,
        );
        self.comp_gain = if self.params.passband_compensation {
            PASSBAND_COMP_FACTOR
        } else {
            0.0
        };
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct StereoMoogLadderSaturationDsp {
    left: MoogLadderSaturationDsp,
    right: MoogLadderSaturationDsp,
}

impl StereoMoogLadderSaturationDsp {
    pub fn new(params: LadderParams) -> Result<Self, LadderError> {
        let left = MoogLadderSaturationDsp::new(params)?;
        let right = MoogLadderSaturationDsp::new(params)?;
        Ok(Self { left, right })
    }

    pub fn params(&self) -> LadderParams {
        self.left.params()
    }

    pub fn set_params(&mut self, params: LadderParams) -> Result<(), LadderError> {
        self.left.set_params(params)?;
        self.right.set_params(params)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(LadderTelemetry, LadderTelemetry), LadderError> {
        if left_in.len() != left_out.len()
            || right_in.len() != right_out.len()
            || left_in.len() != right_in.len()
        {
            return Err(LadderError::InvalidBufferLength);
        }
        let left_tel = self.left.process_block(left_in, left_out)?;
        let right_tel = self.right.process_block(right_in, right_out)?;
        Ok((left_tel, right_tel))
    }
}

pub fn tanh_core(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_nan() {
            0.0
        } else if x > 0.0 {
            1.0
        } else {
            -1.0
        };
    }
    if x >= 0.0 {
        let e = exp_neg_core(2.0 * x);
        (1.0 - e) / (1.0 + e)
    } else {
        let e = exp_neg_core(-2.0 * x);
        (e - 1.0) / (1.0 + e)
    }
}

fn exp_neg_core(u: f64) -> f64 {
    if u <= 0.0 {
        return 1.0;
    }
    if u >= MAX_ABS_EXP_ARG {
        return 0.0;
    }
    let r = -u / 64.0;
    let mut t = 1.0 + r * 0.125;
    t = 1.0 + r * (t / 7.0);
    t = 1.0 + r * (t / 6.0);
    t = 1.0 + r * (t / 5.0);
    t = 1.0 + r * (t / 4.0);
    t = 1.0 + r * (t / 3.0);
    t = 1.0 + r * (t / 2.0);
    t = 1.0 + r * t;
    let mut i = 0u8;
    while i < 6 {
        t *= t;
        i += 1;
    }
    if t < 0.0 {
        0.0
    } else if t > 1.0 {
        1.0
    } else {
        t
    }
}

fn sqrt_core(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x } else { 1.0 };
    let mut i = 0u8;
    while i < 24 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

fn compute_integrator_gain(cutoff_hz: f64, sample_rate_hz: f64, oversample: u8) -> f64 {
    let sub_rate = sample_rate_hz * (oversample as f64);
    let omega = (2.0 * PI * cutoff_hz) / sub_rate;
    let g = 1.0 - exp_neg_core(omega);
    g.clamp(1.0e-6, MAX_INTEGRATOR_GAIN)
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), LadderError> {
    validate_range(
        sample_rate_hz,
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
        LadderError::InvalidSampleRate,
    )
}

fn validate_cutoff(cutoff_hz: f64, sample_rate_hz: f64) -> Result<(), LadderError> {
    let max_cutoff = sample_rate_hz * MAX_NYQUIST_RATIO;
    validate_range(
        cutoff_hz,
        MIN_CUTOFF_HZ,
        max_cutoff,
        LadderError::InvalidCutoffHz,
    )
}

fn validate_range(value: f64, min: f64, max: f64, err: LadderError) -> Result<(), LadderError> {
    if !value.is_finite() || value < min || value > max {
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
