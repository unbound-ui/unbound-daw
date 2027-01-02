#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_OUTPUT_GAIN: f32 = 0.001;
const MAX_OUTPUT_GAIN: f32 = 4.0;
const TAU_F64: f64 = core::f64::consts::TAU;
const HB_UP_TAPS: usize = 8;
const HB_TAPS: usize = 15;
const HB_HALF: usize = 7;

const HB_ODD_TAPS: [f32; 4] = [0.312_933_98, -0.088_013_59, 0.029_361_45, -0.004_281_84];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarrierWaveform {
    Sine,
    Triangle,
    Sawtooth,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversampleMode {
    Off,
    X2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingModError {
    InvalidSampleRate,
    InvalidCarrierFreq,
    InvalidMix,
    InvalidCarrierDepth,
    InvalidOutputGain,
    InvalidStereoPhaseOffset,
    InvalidBufferLength,
    InvalidSample,
}

impl RingModError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且不超过 384000 Hz",
            Self::InvalidCarrierFreq => "载波频率必须为有限非负数且低于奈奎斯特频率",
            Self::InvalidMix => "混合度必须在 0.0 到 1.0 之间",
            Self::InvalidCarrierDepth => "载波深度必须在 0.0 到 1.0 之间",
            Self::InvalidOutputGain => "输出增益必须为有限正数且在 0.001 到 4.0 之间",
            Self::InvalidStereoPhaseOffset => "立体声相位偏移必须在 0.0 到 1.0 之间",
            Self::InvalidBufferLength => "输入与输出缓冲长度不一致",
            Self::InvalidSample => "音频样本包含非有限值",
        }
    }
}

impl fmt::Display for RingModError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingModConfig {
    pub sample_rate: f32,
    pub carrier_freq_hz: f32,
    pub waveform: CarrierWaveform,
    pub mix: f32,
    pub carrier_depth: f32,
    pub output_gain: f32,
    pub stereo_phase_offset: f32,
    pub oversample: OversampleMode,
}

impl Default for RingModConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            carrier_freq_hz: 440.0,
            waveform: CarrierWaveform::Sine,
            mix: 1.0,
            carrier_depth: 1.0,
            output_gain: 1.0,
            stereo_phase_offset: 0.0,
            oversample: OversampleMode::X2,
        }
    }
}

impl RingModConfig {
    pub fn validate(&self) -> Result<(), RingModError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate <= 0.0
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(RingModError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate * 0.5;
        if !self.carrier_freq_hz.is_finite()
            || self.carrier_freq_hz < 0.0
            || self.carrier_freq_hz >= nyquist
        {
            return Err(RingModError::InvalidCarrierFreq);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(RingModError::InvalidMix);
        }
        if !self.carrier_depth.is_finite() || !(0.0..=1.0).contains(&self.carrier_depth) {
            return Err(RingModError::InvalidCarrierDepth);
        }
        if !self.output_gain.is_finite()
            || !(MIN_OUTPUT_GAIN..=MAX_OUTPUT_GAIN).contains(&self.output_gain)
        {
            return Err(RingModError::InvalidOutputGain);
        }
        if !self.stereo_phase_offset.is_finite() || !(0.0..=1.0).contains(&self.stereo_phase_offset)
        {
            return Err(RingModError::InvalidStereoPhaseOffset);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct HalfBandUpsampler {
    history: [f32; HB_UP_TAPS],
    pos: usize,
}

impl HalfBandUpsampler {
    fn new() -> Self {
        Self {
            history: [0.0; HB_UP_TAPS],
            pos: 0,
        }
    }

    fn reset(&mut self) {
        self.history = [0.0; HB_UP_TAPS];
        self.pos = 0;
    }

    fn push_and_upsample(&mut self, input: f32) -> [f32; 2] {
        self.history[self.pos] = input;
        let get =
            |delay: usize| -> f32 { self.history[(self.pos + HB_UP_TAPS - delay) % HB_UP_TAPS] };
        let interp = 2.0_f32
            * (HB_ODD_TAPS[0] * (get(4) + get(3))
                + HB_ODD_TAPS[1] * (get(5) + get(2))
                + HB_ODD_TAPS[2] * (get(6) + get(1))
                + HB_ODD_TAPS[3] * (get(7) + get(0)));
        let delayed = get(3);
        self.pos = (self.pos + 1) % HB_UP_TAPS;
        [interp, delayed]
    }
}

#[derive(Debug, Clone, Copy)]
struct HalfBandDownsampler {
    history: [f32; HB_TAPS],
    pos: usize,
}

impl HalfBandDownsampler {
    fn new() -> Self {
        Self {
            history: [0.0; HB_TAPS],
            pos: 0,
        }
    }

    fn reset(&mut self) {
        self.history = [0.0; HB_TAPS];
        self.pos = 0;
    }

    fn push(&mut self, sample: f32) {
        self.history[self.pos] = sample;
        self.pos = (self.pos + 1) % HB_TAPS;
    }

    fn push_pair_and_downsample(&mut self, first: f32, second: f32) -> f32 {
        self.push(first);
        self.push(second);
        let newest = (self.pos + HB_TAPS - 1) % HB_TAPS;
        let center_idx = (newest + HB_TAPS - HB_HALF) % HB_TAPS;
        let mut acc = 0.5_f32 * self.history[center_idx];
        let mut k = 0_usize;
        while k < 4 {
            let offset = k * 2 + 1;
            let idx_a = (newest + HB_TAPS - (HB_HALF - offset)) % HB_TAPS;
            let idx_b = (newest + HB_TAPS - (HB_HALF + offset)) % HB_TAPS;
            acc += HB_ODD_TAPS[k] * (self.history[idx_a] + self.history[idx_b]);
            k += 1;
        }
        acc
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RingModulator {
    config: RingModConfig,
    phase_left: f64,
    phase_right: f64,
    up_left: HalfBandUpsampler,
    up_right: HalfBandUpsampler,
    down_left: HalfBandDownsampler,
    down_right: HalfBandDownsampler,
}

impl RingModulator {
    pub fn new(config: RingModConfig) -> Result<Self, RingModError> {
        config.validate()?;
        Ok(Self {
            config,
            phase_left: 0.0,
            phase_right: wrap_phase(config.stereo_phase_offset as f64),
            up_left: HalfBandUpsampler::new(),
            up_right: HalfBandUpsampler::new(),
            down_left: HalfBandDownsampler::new(),
            down_right: HalfBandDownsampler::new(),
        })
    }

    pub fn config(&self) -> RingModConfig {
        self.config
    }

    pub fn set_config(&mut self, config: RingModConfig) -> Result<(), RingModError> {
        config.validate()?;
        let offset_delta = (config.stereo_phase_offset - self.config.stereo_phase_offset) as f64;
        self.config = config;
        if offset_delta != 0.0 {
            self.phase_right = wrap_phase(self.phase_right + offset_delta);
        }
        Ok(())
    }

    pub fn set_carrier_freq_hz(&mut self, freq_hz: f32) -> Result<(), RingModError> {
        let mut next = self.config;
        next.carrier_freq_hz = freq_hz;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_waveform(&mut self, waveform: CarrierWaveform) {
        self.config.waveform = waveform;
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), RingModError> {
        let mut next = self.config;
        next.mix = mix;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_carrier_depth(&mut self, depth: f32) -> Result<(), RingModError> {
        let mut next = self.config;
        next.carrier_depth = depth;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_output_gain(&mut self, gain: f32) -> Result<(), RingModError> {
        let mut next = self.config;
        next.output_gain = gain;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_oversample(&mut self, mode: OversampleMode) {
        self.config.oversample = mode;
    }

    pub fn reset(&mut self) {
        self.phase_left = 0.0;
        self.phase_right = wrap_phase(self.config.stereo_phase_offset as f64);
        self.up_left.reset();
        self.up_right.reset();
        self.down_left.reset();
        self.down_right.reset();
    }

    pub fn carrier_phase(&self) -> (f32, f32) {
        (self.phase_left as f32, self.phase_right as f32)
    }

    pub fn latency_samples(&self) -> usize {
        match self.config.oversample {
            OversampleMode::Off => 0,
            OversampleMode::X2 => HB_HALF,
        }
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let step = self.phase_step();
        let out = match self.config.oversample {
            OversampleMode::Off => {
                let wet = modulate_sample(
                    input,
                    self.phase_left,
                    self.config.waveform,
                    self.config.carrier_depth,
                );
                self.phase_left = wrap_phase(self.phase_left + step);
                self.phase_right = wrap_phase(self.phase_right + step);
                blend_and_gain(input, wet, self.config.mix, self.config.output_gain)
            }
            OversampleMode::X2 => {
                let half_step = step * 0.5;
                let pair = self.up_left.push_and_upsample(input);
                let wet_0 = modulate_sample(
                    pair[0],
                    self.phase_left,
                    self.config.waveform,
                    self.config.carrier_depth,
                );
                let phase_mid = wrap_phase(self.phase_left + half_step);
                let wet_1 = modulate_sample(
                    pair[1],
                    phase_mid,
                    self.config.waveform,
                    self.config.carrier_depth,
                );
                self.phase_left = wrap_phase(self.phase_left + step);
                self.phase_right = wrap_phase(self.phase_right + step);
                let wet = self.down_left.push_pair_and_downsample(wet_0, wet_1);
                blend_and_gain(input, wet, self.config.mix, self.config.output_gain)
            }
        };
        sanitize_output(out)
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let step = self.phase_step();
        let (out_l, out_r) = match self.config.oversample {
            OversampleMode::Off => {
                let wet_l = modulate_sample(
                    left,
                    self.phase_left,
                    self.config.waveform,
                    self.config.carrier_depth,
                );
                let wet_r = modulate_sample(
                    right,
                    self.phase_right,
                    self.config.waveform,
                    self.config.carrier_depth,
                );
                self.phase_left = wrap_phase(self.phase_left + step);
                self.phase_right = wrap_phase(self.phase_right + step);
                (
                    blend_and_gain(left, wet_l, self.config.mix, self.config.output_gain),
                    blend_and_gain(right, wet_r, self.config.mix, self.config.output_gain),
                )
            }
            OversampleMode::X2 => {
                let half_step = step * 0.5;
                let pair_l = self.up_left.push_and_upsample(left);
                let pair_r = self.up_right.push_and_upsample(right);

                let phase_l_mid = wrap_phase(self.phase_left + half_step);
                let phase_r_mid = wrap_phase(self.phase_right + half_step);

                let wet_l_0 = modulate_sample(
                    pair_l[0],
                    self.phase_left,
                    self.config.waveform,
                    self.config.carrier_depth,
                );
                let wet_l_1 = modulate_sample(
                    pair_l[1],
                    phase_l_mid,
                    self.config.waveform,
                    self.config.carrier_depth,
                );
                let wet_r_0 = modulate_sample(
                    pair_r[0],
                    self.phase_right,
                    self.config.waveform,
                    self.config.carrier_depth,
                );
                let wet_r_1 = modulate_sample(
                    pair_r[1],
                    phase_r_mid,
                    self.config.waveform,
                    self.config.carrier_depth,
                );

                self.phase_left = wrap_phase(self.phase_left + step);
                self.phase_right = wrap_phase(self.phase_right + step);

                let wet_l = self.down_left.push_pair_and_downsample(wet_l_0, wet_l_1);
                let wet_r = self.down_right.push_pair_and_downsample(wet_r_0, wet_r_1);
                (
                    blend_and_gain(left, wet_l, self.config.mix, self.config.output_gain),
                    blend_and_gain(right, wet_r, self.config.mix, self.config.output_gain),
                )
            }
        };
        (sanitize_output(out_l), sanitize_output(out_r))
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), RingModError> {
        if input.len() != output.len() {
            return Err(RingModError::InvalidBufferLength);
        }
        let mut idx = 0_usize;
        while idx < input.len() {
            if !input[idx].is_finite() {
                return Err(RingModError::InvalidSample);
            }
            idx += 1;
        }
        idx = 0;
        while idx < input.len() {
            output[idx] = self.process_sample(input[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), RingModError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(RingModError::InvalidBufferLength);
        }
        let mut idx = 0_usize;
        while idx < len {
            if !in_left[idx].is_finite() || !in_right[idx].is_finite() {
                return Err(RingModError::InvalidSample);
            }
            idx += 1;
        }
        idx = 0;
        while idx < len {
            let (l, r) = self.process_stereo_sample(in_left[idx], in_right[idx]);
            out_left[idx] = l;
            out_right[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    fn phase_step(&self) -> f64 {
        (self.config.carrier_freq_hz as f64) / (self.config.sample_rate as f64)
    }
}

fn wrap_phase(phase: f64) -> f64 {
    let mut p = phase % 1.0;
    if p < 0.0 {
        p += 1.0;
    }
    if p >= 1.0 {
        p = 0.0;
    }
    p
}

fn sin_turns(phase: f64) -> f32 {
    let p = wrap_phase(phase);
    let mut u = p;
    let mut sign = 1.0_f64;
    if u >= 0.5 {
        u -= 0.5;
        sign = -1.0;
    }
    if u > 0.25 {
        u = 0.5 - u;
    }
    let x = u * TAU_F64;
    let x2 = x * x;
    let poly = 1.0
        + x2 * (-1.0 / 6.0
            + x2 * (1.0 / 120.0
                + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0))));
    (sign * x * poly) as f32
}

fn sample_carrier(phase: f64, waveform: CarrierWaveform) -> f32 {
    let p = wrap_phase(phase);
    match waveform {
        CarrierWaveform::Sine => sin_turns(p),
        CarrierWaveform::Triangle => {
            if p < 0.25 {
                (p * 4.0) as f32
            } else if p < 0.75 {
                (2.0 - p * 4.0) as f32
            } else {
                (p * 4.0 - 4.0) as f32
            }
        }
        CarrierWaveform::Sawtooth => (2.0 * p - 1.0) as f32,
        CarrierWaveform::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
    }
}

fn modulate_sample(input: f32, phase: f64, waveform: CarrierWaveform, depth: f32) -> f32 {
    let carrier = sample_carrier(phase, waveform);
    let mod_factor = (1.0 - depth) + depth * carrier;
    input * mod_factor
}

fn blend_and_gain(dry: f32, wet: f32, mix: f32, gain: f32) -> f32 {
    (dry * (1.0 - mix) + wet * mix) * gain
}

fn sanitize_output(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[cfg(test)]
mod tests;
