use core::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_BIT_DEPTH: f32 = 1.0;
const MAX_BIT_DEPTH: f32 = 24.0;
const MIN_DOWNSAMPLE_FACTOR: f32 = 1.0;
const MAX_DOWNSAMPLE_FACTOR: f32 = 128.0;
const MIN_DRIVE: f32 = 0.1;
const MAX_DRIVE: f32 = 16.0;
const MAX_DITHER_AMOUNT: f32 = 2.0;
const MIN_FILTER_CUTOFF_HZ: f32 = 20.0;
const MAX_OUTPUT_GAIN: f32 = 4.0;
const DEFAULT_DC_BLOCK_HZ: f32 = 15.0;
const TWO_PI: f32 = 6.283_185_5;
const INT_TRUNC_LIMIT: f32 = 2_147_483_520.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitcrusherError {
    InvalidSampleRate,
    InvalidBitDepth,
    InvalidDownsampleFactor,
    InvalidJitter,
    InvalidDrive,
    InvalidDitherAmount,
    InvalidPreFilterCutoff,
    InvalidPostFilterCutoff,
    InvalidMix,
    InvalidOutputGain,
    NonFiniteSample,
}

impl BitcrusherError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出有效范围（8000 至 384000 Hz）",
            Self::InvalidBitDepth => "位深超出有效范围（1 至 24 位）",
            Self::InvalidDownsampleFactor => "降采样倍率超出有效范围（1 至 128）",
            Self::InvalidJitter => "时钟抖动量超出有效范围（0 至 1）",
            Self::InvalidDrive => "输入驱动增益超出有效范围（0.1 至 16）",
            Self::InvalidDitherAmount => "抖动幅度超出有效范围（0 至 2）",
            Self::InvalidPreFilterCutoff => "前置抗混叠滤波截止频率无效",
            Self::InvalidPostFilterCutoff => "后置重建滤波截止频率无效",
            Self::InvalidMix => "干湿比超出有效范围（0 至 1）",
            Self::InvalidOutputGain => "输出增益超出有效范围（0 至 4）",
            Self::NonFiniteSample => "音频采样包含非有限值（NaN 或无穷大）",
        }
    }
}

impl fmt::Display for BitcrusherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for BitcrusherError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuantizeMode {
    #[default]
    MidTread,
    MidRiser,
    Truncate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HoldMode {
    #[default]
    SampleAndHold,
    LinearInterp,
    SlewHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DitherMode {
    #[default]
    Off,
    Rpdf,
    Tpdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreClipMode {
    HardClip,
    #[default]
    SoftTanh,
    Foldback,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitcrusherConfig {
    pub sample_rate_hz: f32,
    pub bit_depth: f32,
    pub downsample_factor: f32,
    pub jitter: f32,
    pub drive: f32,
    pub dither_amount: f32,
    pub pre_filter_cutoff_hz: f32,
    pub post_filter_cutoff_hz: f32,
    pub mix: f32,
    pub output_gain: f32,
    pub quantize_mode: QuantizeMode,
    pub hold_mode: HoldMode,
    pub dither_mode: DitherMode,
    pub pre_clip_mode: PreClipMode,
    pub enable_pre_filter: bool,
    pub enable_post_filter: bool,
    pub dc_block: bool,
    pub seed: u64,
    pub bypass: bool,
}

impl Default for BitcrusherConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            bit_depth: 16.0,
            downsample_factor: 1.0,
            jitter: 0.0,
            drive: 1.0,
            dither_amount: 0.0,
            pre_filter_cutoff_hz: 20_000.0,
            post_filter_cutoff_hz: 20_000.0,
            mix: 1.0,
            output_gain: 1.0,
            quantize_mode: QuantizeMode::MidTread,
            hold_mode: HoldMode::SampleAndHold,
            dither_mode: DitherMode::Off,
            pre_clip_mode: PreClipMode::SoftTanh,
            enable_pre_filter: false,
            enable_post_filter: false,
            dc_block: true,
            seed: 0x5EED_CAFE_1234_5678,
            bypass: false,
        }
    }
}

impl BitcrusherConfig {
    pub fn lo_fi_vintage() -> Self {
        Self {
            bit_depth: 12.0,
            downsample_factor: 3.0,
            jitter: 0.08,
            drive: 1.35,
            dither_amount: 0.65,
            pre_filter_cutoff_hz: 7_500.0,
            post_filter_cutoff_hz: 6_200.0,
            mix: 0.85,
            output_gain: 1.0,
            quantize_mode: QuantizeMode::MidTread,
            hold_mode: HoldMode::SlewHold,
            dither_mode: DitherMode::Tpdf,
            pre_clip_mode: PreClipMode::SoftTanh,
            enable_pre_filter: true,
            enable_post_filter: true,
            ..Self::default()
        }
    }

    pub fn chiptune_8bit() -> Self {
        Self {
            bit_depth: 8.0,
            downsample_factor: 4.0,
            jitter: 0.0,
            drive: 1.15,
            dither_amount: 0.0,
            pre_filter_cutoff_hz: 10_000.0,
            post_filter_cutoff_hz: 8_000.0,
            mix: 1.0,
            output_gain: 0.95,
            quantize_mode: QuantizeMode::MidRiser,
            hold_mode: HoldMode::SampleAndHold,
            dither_mode: DitherMode::Off,
            pre_clip_mode: PreClipMode::HardClip,
            enable_pre_filter: false,
            enable_post_filter: false,
            ..Self::default()
        }
    }

    pub fn gritty_drum_crush() -> Self {
        Self {
            bit_depth: 6.0,
            downsample_factor: 6.0,
            jitter: 0.15,
            drive: 2.2,
            dither_amount: 0.4,
            pre_filter_cutoff_hz: 9_000.0,
            post_filter_cutoff_hz: 7_000.0,
            mix: 0.65,
            output_gain: 0.85,
            quantize_mode: QuantizeMode::Truncate,
            hold_mode: HoldMode::LinearInterp,
            dither_mode: DitherMode::Rpdf,
            pre_clip_mode: PreClipMode::Foldback,
            enable_pre_filter: true,
            enable_post_filter: true,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), BitcrusherError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BitcrusherError::InvalidSampleRate);
        }
        if !self.bit_depth.is_finite()
            || self.bit_depth < MIN_BIT_DEPTH
            || self.bit_depth > MAX_BIT_DEPTH
        {
            return Err(BitcrusherError::InvalidBitDepth);
        }
        if !self.downsample_factor.is_finite()
            || self.downsample_factor < MIN_DOWNSAMPLE_FACTOR
            || self.downsample_factor > MAX_DOWNSAMPLE_FACTOR
        {
            return Err(BitcrusherError::InvalidDownsampleFactor);
        }
        if !self.jitter.is_finite() || self.jitter < 0.0 || self.jitter > 1.0 {
            return Err(BitcrusherError::InvalidJitter);
        }
        if !self.drive.is_finite() || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(BitcrusherError::InvalidDrive);
        }
        if !self.dither_amount.is_finite()
            || self.dither_amount < 0.0
            || self.dither_amount > MAX_DITHER_AMOUNT
        {
            return Err(BitcrusherError::InvalidDitherAmount);
        }
        let max_cutoff = self.sample_rate_hz * 0.49;
        if !self.pre_filter_cutoff_hz.is_finite()
            || self.pre_filter_cutoff_hz < MIN_FILTER_CUTOFF_HZ
            || self.pre_filter_cutoff_hz > max_cutoff
        {
            return Err(BitcrusherError::InvalidPreFilterCutoff);
        }
        if !self.post_filter_cutoff_hz.is_finite()
            || self.post_filter_cutoff_hz < MIN_FILTER_CUTOFF_HZ
            || self.post_filter_cutoff_hz > max_cutoff
        {
            return Err(BitcrusherError::InvalidPostFilterCutoff);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(BitcrusherError::InvalidMix);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(BitcrusherError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BitcrusherTelemetry {
    pub input_peak: f32,
    pub output_peak: f32,
    pub input_rms_sq_sum: f64,
    pub output_rms_sq_sum: f64,
    pub quantization_error_sq_sum: f64,
    pub sample_count: u64,
    pub hold_transitions: u64,
    pub clip_count: u64,
}

impl BitcrusherTelemetry {
    pub fn input_rms(&self) -> f32 {
        if self.sample_count == 0 {
            return 0.0;
        }
        sqrt_f64(self.input_rms_sq_sum / (self.sample_count as f64)) as f32
    }

    pub fn output_rms(&self) -> f32 {
        if self.sample_count == 0 {
            return 0.0;
        }
        sqrt_f64(self.output_rms_sq_sum / (self.sample_count as f64)) as f32
    }

    pub fn quantization_error_rms(&self) -> f32 {
        if self.sample_count == 0 {
            return 0.0;
        }
        sqrt_f64(self.quantization_error_sq_sum / (self.sample_count as f64)) as f32
    }

    pub fn effective_sample_rate(sample_rate_hz: f32, downsample_factor: f32) -> f32 {
        if downsample_factor <= 0.0 {
            return sample_rate_hz;
        }
        sample_rate_hz / downsample_factor
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelState {
    phase: f32,
    held_sample: f32,
    prev_held_sample: f32,
    slew_sample: f32,
    pre_lp_state: f32,
    post_lp_state: f32,
    dc_prev_in: f32,
    dc_prev_out: f32,
    jitter_offset: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct BitcrusherDecimatorDsp {
    config: BitcrusherConfig,
    channels: [ChannelState; 2],
    rng_state: u64,
    quant_step: f32,
    inv_quant_step: f32,
    pre_alpha: f32,
    post_alpha: f32,
    dc_coeff: f32,
    slew_alpha: f32,
    telemetry: BitcrusherTelemetry,
}

impl BitcrusherDecimatorDsp {
    pub fn new(config: BitcrusherConfig) -> Result<Self, BitcrusherError> {
        config.validate()?;
        let (quant_step, inv_quant_step) = compute_quant_step(config.bit_depth);
        let pre_alpha = one_pole_alpha(config.pre_filter_cutoff_hz, config.sample_rate_hz);
        let post_alpha = one_pole_alpha(config.post_filter_cutoff_hz, config.sample_rate_hz);
        let dc_coeff = 1.0 - one_pole_alpha(DEFAULT_DC_BLOCK_HZ, config.sample_rate_hz);
        let slew_alpha = compute_slew_alpha(config.downsample_factor);
        let rng_state = if config.seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            config.seed
        };
        Ok(Self {
            config,
            channels: [ChannelState::default(); 2],
            rng_state,
            quant_step,
            inv_quant_step,
            pre_alpha,
            post_alpha,
            dc_coeff,
            slew_alpha,
            telemetry: BitcrusherTelemetry::default(),
        })
    }

    pub fn update_config(&mut self, config: BitcrusherConfig) -> Result<(), BitcrusherError> {
        config.validate()?;
        let (quant_step, inv_quant_step) = compute_quant_step(config.bit_depth);
        self.quant_step = quant_step;
        self.inv_quant_step = inv_quant_step;
        self.pre_alpha = one_pole_alpha(config.pre_filter_cutoff_hz, config.sample_rate_hz);
        self.post_alpha = one_pole_alpha(config.post_filter_cutoff_hz, config.sample_rate_hz);
        self.dc_coeff = 1.0 - one_pole_alpha(DEFAULT_DC_BLOCK_HZ, config.sample_rate_hz);
        self.slew_alpha = compute_slew_alpha(config.downsample_factor);
        if config.seed != self.config.seed {
            self.rng_state = if config.seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                config.seed
            };
        }
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> &BitcrusherConfig {
        &self.config
    }

    pub fn telemetry(&self) -> &BitcrusherTelemetry {
        &self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = BitcrusherTelemetry::default();
    }

    pub fn reset(&mut self) {
        self.channels = [ChannelState::default(); 2];
        self.rng_state = if self.config.seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            self.config.seed
        };
        self.telemetry = BitcrusherTelemetry::default();
    }

    pub fn process_sample(&mut self, channel: usize, input: f32) -> Result<f32, BitcrusherError> {
        if !input.is_finite() {
            return Err(BitcrusherError::NonFiniteSample);
        }
        let abs_in = abs_f32(input);
        if abs_in > self.telemetry.input_peak {
            self.telemetry.input_peak = abs_in;
        }
        self.telemetry.input_rms_sq_sum += (input as f64) * (input as f64);
        self.telemetry.sample_count = self.telemetry.sample_count.saturating_add(1);

        if self.config.bypass {
            if abs_in > self.telemetry.output_peak {
                self.telemetry.output_peak = abs_in;
            }
            self.telemetry.output_rms_sq_sum += (input as f64) * (input as f64);
            return Ok(input);
        }

        let idx = if channel == 0 { 0 } else { 1 };
        let dither = match self.config.dither_mode {
            DitherMode::Off => 0.0,
            DitherMode::Rpdf => {
                self.next_bipolar() * 0.5 * self.quant_step * self.config.dither_amount
            }
            DitherMode::Tpdf => {
                (self.next_bipolar() + self.next_bipolar())
                    * 0.5
                    * self.quant_step
                    * self.config.dither_amount
            }
        };
        let next_jitter = if self.config.jitter > 0.0 {
            self.next_bipolar() * self.config.jitter * 0.45
        } else {
            0.0
        };

        let ch = &mut self.channels[idx];
        let mut x = input;
        if self.config.enable_pre_filter {
            ch.pre_lp_state += self.pre_alpha * (x - ch.pre_lp_state);
            x = ch.pre_lp_state;
        }

        let driven = x * self.config.drive;
        let clipped = apply_pre_clip(driven, self.config.pre_clip_mode);
        if abs_f32(driven) > 1.0 {
            self.telemetry.clip_count = self.telemetry.clip_count.saturating_add(1);
        }

        let quantized = apply_quantize(
            clipped + dither,
            self.quant_step,
            self.inv_quant_step,
            self.config.quantize_mode,
        );
        let q_err = (quantized - clipped) as f64;
        self.telemetry.quantization_error_sq_sum += q_err * q_err;

        let effective_factor = (self.config.downsample_factor * (1.0 + ch.jitter_offset))
            .clamp(MIN_DOWNSAMPLE_FACTOR, MAX_DOWNSAMPLE_FACTOR);
        ch.phase += 1.0;
        let decimated = if ch.phase >= effective_factor {
            ch.phase -= effective_factor;
            if ch.phase > effective_factor {
                ch.phase = 0.0;
            }
            ch.prev_held_sample = ch.held_sample;
            ch.held_sample = quantized;
            ch.jitter_offset = next_jitter;
            self.telemetry.hold_transitions = self.telemetry.hold_transitions.saturating_add(1);
            match self.config.hold_mode {
                HoldMode::SampleAndHold => ch.held_sample,
                HoldMode::LinearInterp => {
                    let frac = (ch.phase / effective_factor).clamp(0.0, 1.0);
                    ch.prev_held_sample + (ch.held_sample - ch.prev_held_sample) * frac
                }
                HoldMode::SlewHold => {
                    ch.slew_sample += self.slew_alpha * (ch.held_sample - ch.slew_sample);
                    ch.slew_sample
                }
            }
        } else {
            match self.config.hold_mode {
                HoldMode::SampleAndHold => ch.held_sample,
                HoldMode::LinearInterp => {
                    let frac = (ch.phase / effective_factor).clamp(0.0, 1.0);
                    ch.prev_held_sample + (ch.held_sample - ch.prev_held_sample) * frac
                }
                HoldMode::SlewHold => {
                    ch.slew_sample += self.slew_alpha * (ch.held_sample - ch.slew_sample);
                    ch.slew_sample
                }
            }
        };

        let mut wet = decimated;
        if self.config.enable_post_filter {
            ch.post_lp_state += self.post_alpha * (wet - ch.post_lp_state);
            wet = ch.post_lp_state;
        }
        if self.config.dc_block {
            let dc_out = wet - ch.dc_prev_in + self.dc_coeff * ch.dc_prev_out;
            ch.dc_prev_in = wet;
            ch.dc_prev_out = flush_denormal(dc_out);
            wet = ch.dc_prev_out;
        }

        let blended = input + (wet - input) * self.config.mix;
        let out = (blended * self.config.output_gain).clamp(-1.0, 1.0);
        let abs_out = abs_f32(out);
        if abs_out > self.telemetry.output_peak {
            self.telemetry.output_peak = abs_out;
        }
        self.telemetry.output_rms_sq_sum += (out as f64) * (out as f64);
        Ok(out)
    }

    pub fn process_stereo_frame(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), BitcrusherError> {
        let out_l = self.process_sample(0, left)?;
        let out_r = self.process_sample(1, right)?;
        Ok((out_l, out_r))
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) -> Result<(), BitcrusherError> {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(0, *sample)?;
        }
        Ok(())
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BitcrusherError> {
        let frames = left.len().min(right.len());
        for i in 0..frames {
            let (l, r) = self.process_stereo_frame(left[i], right[i])?;
            left[i] = l;
            right[i] = r;
        }
        Ok(())
    }

    fn next_bipolar(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        let y = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        let unit = ((y >> 40) as f32) * (1.0 / 16_777_215.0);
        unit * 2.0 - 1.0
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn trunc_f32(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) >= INT_TRUNC_LIMIT {
        return x;
    }
    (x as i32) as f32
}

fn floor_f32(x: f32) -> f32 {
    let t = trunc_f32(x);
    if x < t { t - 1.0 } else { t }
}

fn round_f32(x: f32) -> f32 {
    if x >= 0.0 {
        floor_f32(x + 0.5)
    } else {
        -floor_f32(-x + 0.5)
    }
}

fn pow2_f32(x: f32) -> f32 {
    let clamped = x.clamp(-24.0, 24.0);
    let n = floor_f32(clamped);
    let f = clamped - n;
    let frac = 1.0 + f * (0.693_147_2 + f * (0.240_226_5 + f * (0.055_504_1 + f * 0.009_618_1)));
    let exp = (n as i32) + 127;
    if exp <= 0 {
        return 0.0;
    }
    if exp >= 255 {
        return f32::MAX;
    }
    let scale = f32::from_bits((exp as u32) << 23);
    scale * frac
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < 1.0e-20 { 0.0 } else { x }
}

fn compute_quant_step(bit_depth: f32) -> (f32, f32) {
    let levels = pow2_f32(bit_depth - 1.0);
    let safe_levels = if levels < 1.0 { 1.0 } else { levels };
    (1.0 / safe_levels, safe_levels)
}

fn one_pole_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let omega = TWO_PI * cutoff_hz / sample_rate_hz;
    (omega / (1.0 + omega)).clamp(0.0, 1.0)
}

fn compute_slew_alpha(downsample_factor: f32) -> f32 {
    let span = if downsample_factor < 1.0 {
        1.0
    } else {
        downsample_factor
    };
    (2.5 / (span + 1.5)).clamp(0.05, 1.0)
}

fn apply_pre_clip(x: f32, mode: PreClipMode) -> f32 {
    match mode {
        PreClipMode::HardClip => x.clamp(-1.0, 1.0),
        PreClipMode::SoftTanh => {
            let c = x.clamp(-3.0, 3.0);
            let c2 = c * c;
            (c * (27.0 + c2) / (27.0 + 9.0 * c2)).clamp(-1.0, 1.0)
        }
        PreClipMode::Foldback => {
            let shifted = (x + 1.0) * 0.25;
            let frac = shifted - floor_f32(shifted);
            let tri = if frac < 0.5 {
                frac * 4.0 - 1.0
            } else {
                3.0 - frac * 4.0
            };
            tri.clamp(-1.0, 1.0)
        }
    }
}

fn apply_quantize(x: f32, step: f32, inv_step: f32, mode: QuantizeMode) -> f32 {
    let clamped = x.clamp(-1.0, 1.0);
    let scaled = clamped * inv_step;
    let q = match mode {
        QuantizeMode::MidTread => round_f32(scaled) * step,
        QuantizeMode::MidRiser => (floor_f32(scaled) + 0.5) * step,
        QuantizeMode::Truncate => trunc_f32(scaled) * step,
    };
    q.clamp(-1.0, 1.0)
}
