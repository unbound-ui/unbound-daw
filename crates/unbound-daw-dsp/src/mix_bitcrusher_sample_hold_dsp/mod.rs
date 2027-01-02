#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_BIT_DEPTH: f32 = 1.0;
const MAX_BIT_DEPTH: f32 = 24.0;
const MIN_DRIVE: f32 = 0.1;
const MAX_DRIVE: f32 = 16.0;
const MIN_OUTPUT_TRIM: f32 = 0.0;
const MAX_OUTPUT_TRIM: f32 = 4.0;
const MIN_DITHER_AMOUNT: f32 = 0.0;
const MAX_DITHER_AMOUNT: f32 = 2.0;
const DEFAULT_LEFT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const DEFAULT_RIGHT_SEED: u64 = 0xD1B5_4A32_D192_ED03;
const LN2: f32 = 0.693_147_2;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum BitcrusherError {
    InvalidSampleRate,
    InvalidBitDepth,
    InvalidHoldRate,
    InvalidMix,
    InvalidDrive,
    InvalidOutputTrim,
    InvalidDitherAmount,
    MismatchedStereoBuffers,
}

impl BitcrusherError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidBitDepth => "位深必须为有限数值且位于 1.0 至 24.0 之间",
            Self::InvalidHoldRate => "保持频率必须为有限正数且不得超过当前采样率",
            Self::InvalidMix => "干湿混合比例必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidDrive => "输入驱动增益必须为有限正数且位于 0.1 至 16.0 之间",
            Self::InvalidOutputTrim => "输出修剪增益必须为有限数值且位于 0.0 至 4.0 之间",
            Self::InvalidDitherAmount => "三角抖动强度必须为有限数值且位于 0.0 至 2.0 之间",
            Self::MismatchedStereoBuffers => "立体声输入缓冲长度不一致",
        }
    }
}

impl fmt::Display for BitcrusherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Error for BitcrusherError {}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum QuantizeMode {
    MidTread,
    MidRise,
    TruncateTowardZero,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum DitherMode {
    Off,
    Tpdf,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BitcrusherParams {
    pub bit_depth: f32,
    pub hold_rate_hz: f32,
    pub mix: f32,
    pub drive: f32,
    pub output_trim: f32,
    pub dither_amount: f32,
    pub quantize_mode: QuantizeMode,
    pub dither_mode: DitherMode,
}

impl Default for BitcrusherParams {
    fn default() -> Self {
        Self {
            bit_depth: 8.0,
            hold_rate_hz: 8_000.0,
            mix: 1.0,
            drive: 1.0,
            output_trim: 1.0,
            dither_amount: 1.0,
            quantize_mode: QuantizeMode::MidTread,
            dither_mode: DitherMode::Tpdf,
        }
    }
}

impl BitcrusherParams {
    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), BitcrusherError> {
        validate_sample_rate(sample_rate_hz)?;
        if !self.bit_depth.is_finite()
            || self.bit_depth < MIN_BIT_DEPTH
            || self.bit_depth > MAX_BIT_DEPTH
        {
            return Err(BitcrusherError::InvalidBitDepth);
        }
        if !self.hold_rate_hz.is_finite()
            || self.hold_rate_hz <= 0.0
            || self.hold_rate_hz > sample_rate_hz
        {
            return Err(BitcrusherError::InvalidHoldRate);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(BitcrusherError::InvalidMix);
        }
        if !self.drive.is_finite() || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(BitcrusherError::InvalidDrive);
        }
        if !self.output_trim.is_finite()
            || self.output_trim < MIN_OUTPUT_TRIM
            || self.output_trim > MAX_OUTPUT_TRIM
        {
            return Err(BitcrusherError::InvalidOutputTrim);
        }
        if !self.dither_amount.is_finite()
            || self.dither_amount < MIN_DITHER_AMOUNT
            || self.dither_amount > MAX_DITHER_AMOUNT
        {
            return Err(BitcrusherError::InvalidDitherAmount);
        }
        Ok(())
    }

    pub fn clamped(&self, sample_rate_hz: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        Self {
            bit_depth: clamp_finite(self.bit_depth, MIN_BIT_DEPTH, MAX_BIT_DEPTH, 8.0),
            hold_rate_hz: clamp_finite(self.hold_rate_hz, 1.0, sr, sr),
            mix: clamp_finite(self.mix, 0.0, 1.0, 1.0),
            drive: clamp_finite(self.drive, MIN_DRIVE, MAX_DRIVE, 1.0),
            output_trim: clamp_finite(self.output_trim, MIN_OUTPUT_TRIM, MAX_OUTPUT_TRIM, 1.0),
            dither_amount: clamp_finite(
                self.dither_amount,
                MIN_DITHER_AMOUNT,
                MAX_DITHER_AMOUNT,
                1.0,
            ),
            quantize_mode: self.quantize_mode,
            dither_mode: self.dither_mode,
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
struct SplitMixRng {
    state: u64,
}

impl SplitMixRng {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { DEFAULT_LEFT_SEED } else { seed },
        }
    }

    fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }

    fn next_unit_centered(&mut self) -> f32 {
        let bits = self.next_u32() >> 8;
        let scaled = (bits as f32) * (1.0 / 16_777_216.0);
        scaled - 0.5
    }

    fn next_tpdf(&mut self) -> f32 {
        self.next_unit_centered() - self.next_unit_centered()
    }
}

#[derive(Copy, Clone, Debug)]
struct ChannelState {
    held_sample: f32,
    hold_phase: f32,
    seed: u64,
    rng: SplitMixRng,
}

impl ChannelState {
    fn new(seed: u64) -> Self {
        Self {
            held_sample: 0.0,
            hold_phase: 1.0,
            seed,
            rng: SplitMixRng::new(seed),
        }
    }

    fn reset(&mut self) {
        self.held_sample = 0.0;
        self.hold_phase = 1.0;
        self.rng = SplitMixRng::new(self.seed);
    }

    fn process(
        &mut self,
        dry: f32,
        params: BitcrusherParams,
        step: f32,
        phase_inc: f32,
        bypass: bool,
    ) -> f32 {
        let clean = if dry.is_finite() { dry } else { 0.0 };
        if bypass {
            return clean;
        }

        let driven = (clean * params.drive).clamp(-1.0, 1.0);
        if self.hold_phase >= 1.0 {
            self.hold_phase -= floor_f32(self.hold_phase);
            let dither = match params.dither_mode {
                DitherMode::Off => 0.0,
                DitherMode::Tpdf => self.rng.next_tpdf() * step * params.dither_amount,
            };
            let quantized = quantize_sample(driven + dither, step, params.quantize_mode);
            self.held_sample = quantized.clamp(-1.0, 1.0);
        }
        self.hold_phase += phase_inc;

        let wet = self.held_sample * params.output_trim;
        let mixed = clean + (wet - clean) * params.mix;
        if mixed.is_finite() { mixed } else { 0.0 }
    }
}

#[derive(Clone, Debug)]
pub struct BitcrusherProcessor {
    sample_rate_hz: f32,
    params: BitcrusherParams,
    quantization_step: f32,
    hold_phase_increment: f32,
    bypass: bool,
    left: ChannelState,
    right: ChannelState,
}

impl BitcrusherProcessor {
    pub fn new(sample_rate_hz: f32, params: BitcrusherParams) -> Result<Self, BitcrusherError> {
        Self::with_seeds(
            sample_rate_hz,
            params,
            DEFAULT_LEFT_SEED,
            DEFAULT_RIGHT_SEED,
        )
    }

    pub fn with_seeds(
        sample_rate_hz: f32,
        params: BitcrusherParams,
        left_seed: u64,
        right_seed: u64,
    ) -> Result<Self, BitcrusherError> {
        params.validate(sample_rate_hz)?;
        let quantization_step = compute_quantization_step(params.bit_depth);
        let hold_phase_increment =
            compute_hold_phase_increment(params.hold_rate_hz, sample_rate_hz);
        Ok(Self {
            sample_rate_hz,
            params,
            quantization_step,
            hold_phase_increment,
            bypass: false,
            left: ChannelState::new(left_seed),
            right: ChannelState::new(right_seed),
        })
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), BitcrusherError> {
        self.params.validate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.hold_phase_increment =
            compute_hold_phase_increment(self.params.hold_rate_hz, sample_rate_hz);
        Ok(())
    }

    pub fn set_params(&mut self, params: BitcrusherParams) -> Result<(), BitcrusherError> {
        params.validate(self.sample_rate_hz)?;
        self.params = params;
        self.quantization_step = compute_quantization_step(params.bit_depth);
        self.hold_phase_increment =
            compute_hold_phase_increment(params.hold_rate_hz, self.sample_rate_hz);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypass
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn params(&self) -> BitcrusherParams {
        self.params
    }

    pub fn quantization_step(&self) -> f32 {
        self.quantization_step
    }

    pub fn hold_phase_increment(&self) -> f32 {
        self.hold_phase_increment
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        self.left.process(
            input,
            self.params,
            self.quantization_step,
            self.hold_phase_increment,
            self.bypass,
        )
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let out_l = self.left.process(
            left,
            self.params,
            self.quantization_step,
            self.hold_phase_increment,
            self.bypass,
        );
        let out_r = self.right.process(
            right,
            self.params,
            self.quantization_step,
            self.hold_phase_increment,
            self.bypass,
        );
        (out_l, out_r)
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BitcrusherError> {
        if left.len() != right.len() {
            return Err(BitcrusherError::MismatchedStereoBuffers);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }
}

pub fn compute_quantization_step(bit_depth: f32) -> f32 {
    let bits = clamp_finite(bit_depth, MIN_BIT_DEPTH, MAX_BIT_DEPTH, 8.0);
    let half_levels = pow2_f32(bits - 1.0);
    if half_levels <= 0.0 || !half_levels.is_finite() {
        1.0
    } else {
        1.0 / half_levels
    }
}

pub fn compute_hold_phase_increment(hold_rate_hz: f32, sample_rate_hz: f32) -> f32 {
    let sr = sanitize_sample_rate(sample_rate_hz);
    let hr = clamp_finite(hold_rate_hz, 1.0, sr, sr);
    (hr / sr).clamp(0.0, 1.0)
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), BitcrusherError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(BitcrusherError::InvalidSampleRate);
    }
    Ok(())
}

fn sanitize_sample_rate(sample_rate_hz: f32) -> f32 {
    clamp_finite(
        sample_rate_hz,
        MIN_SAMPLE_RATE_HZ,
        MAX_SAMPLE_RATE_HZ,
        48_000.0,
    )
}

fn clamp_finite(value: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(lo, hi)
    } else {
        fallback.clamp(lo, hi)
    }
}

fn quantize_sample(sample: f32, step: f32, mode: QuantizeMode) -> f32 {
    let inv_step = 1.0 / step;
    let scaled = sample * inv_step;
    match mode {
        QuantizeMode::MidTread => round_half_away_f32(scaled) * step,
        QuantizeMode::MidRise => (floor_f32(scaled) + 0.5) * step,
        QuantizeMode::TruncateTowardZero => trunc_f32(scaled) * step,
    }
}

fn trunc_f32(x: f32) -> f32 {
    if !x.is_finite() || x.abs() >= 8_388_608.0 {
        return x;
    }
    (x as i32) as f32
}

fn floor_f32(x: f32) -> f32 {
    let t = trunc_f32(x);
    if t > x { t - 1.0 } else { t }
}

fn round_half_away_f32(x: f32) -> f32 {
    if x >= 0.0 {
        trunc_f32(x + 0.5)
    } else {
        trunc_f32(x - 0.5)
    }
}

fn pow2_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 1.0;
    }
    let clamped = x.clamp(-126.0, 126.0);
    let n_f = floor_f32(clamped);
    let n = n_f as i32;
    let frac = clamped - n_f;
    let exp_bits = ((n + 127) as u32) << 23;
    let pow2_int = f32::from_bits(exp_bits);
    if frac == 0.0 {
        return pow2_int;
    }
    let y = frac * LN2;
    let p = 1.0 + y * (1.0 + y * (0.5 + y * (1.0 / 6.0 + y * (1.0 / 24.0 + y * (1.0 / 120.0)))));
    pow2_int * p
}

#[cfg(test)]
mod tests;
