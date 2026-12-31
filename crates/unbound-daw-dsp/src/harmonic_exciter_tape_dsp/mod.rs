use core::error::Error;
use core::f32::consts::TAU;
use core::fmt;

pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;

pub const MIN_DRIVE_DB: f32 = 0.0;
pub const MAX_DRIVE_DB: f32 = 36.0;

pub const MIN_BIAS: f32 = -1.0;
pub const MAX_BIAS: f32 = 1.0;

pub const MIN_DC_BLOCK_HZ: f32 = 5.0;
pub const MAX_DC_BLOCK_HZ: f32 = 200.0;
pub const DEFAULT_DC_BLOCK_HZ: f32 = 20.0;

pub const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
pub const MAX_OUTPUT_GAIN_DB: f32 = 24.0;

pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicMode {
    Odd,
    Even,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TapeExciterError {
    InvalidSampleRate { value: f32 },
    InvalidDriveDb { value: f32 },
    InvalidBias { value: f32 },
    InvalidHarmonicAmount { value: f32 },
    InvalidDcBlockHz { value: f32 },
    InvalidOutputGainDb { value: f32 },
    InvalidMix { value: f32 },
    BufferLengthMismatch { input_len: usize, output_len: usize },
    StereoLengthMismatch { left_len: usize, right_len: usize },
}

impl fmt::Display for TapeExciterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率参数无效：{value} Hz，有效范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidDriveDb { value } => {
                write!(
                    f,
                    "激励驱动参数无效：{value} dB，有效范围为 {MIN_DRIVE_DB}..={MAX_DRIVE_DB} dB"
                )
            }
            Self::InvalidBias { value } => {
                write!(
                    f,
                    "偏磁参数无效：{value}，有效范围为 {MIN_BIAS}..={MAX_BIAS}"
                )
            }
            Self::InvalidHarmonicAmount { value } => {
                write!(f, "谐波激励量参数无效：{value}，有效范围为 0.0..=1.0")
            }
            Self::InvalidDcBlockHz { value } => {
                write!(
                    f,
                    "直流阻隔截止频率无效：{value} Hz，有效范围为 {MIN_DC_BLOCK_HZ}..={MAX_DC_BLOCK_HZ} Hz"
                )
            }
            Self::InvalidOutputGainDb { value } => {
                write!(
                    f,
                    "输出补偿增益无效：{value} dB，有效范围为 {MIN_OUTPUT_GAIN_DB}..={MAX_OUTPUT_GAIN_DB} dB"
                )
            }
            Self::InvalidMix { value } => {
                write!(f, "干湿混合比例无效：{value}，有效范围为 0.0..=1.0")
            }
            Self::BufferLengthMismatch {
                input_len,
                output_len,
            } => {
                write!(
                    f,
                    "缓冲区长度不一致：输入长度为 {input_len}，输出长度为 {output_len}"
                )
            }
            Self::StereoLengthMismatch {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "立体声声道长度不一致：左声道为 {left_len}，右声道为 {right_len}"
                )
            }
        }
    }
}

impl Error for TapeExciterError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeExciterConfig {
    pub sample_rate_hz: f32,
    pub mode: HarmonicMode,
    pub drive_db: f32,
    pub bias: f32,
    pub harmonic_amount: f32,
    pub dc_block_hz: f32,
    pub output_gain_db: f32,
    pub mix: f32,
}

impl Default for TapeExciterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            mode: HarmonicMode::Odd,
            drive_db: 6.0,
            bias: 0.0,
            harmonic_amount: 0.5,
            dc_block_hz: DEFAULT_DC_BLOCK_HZ,
            output_gain_db: 0.0,
            mix: 1.0,
        }
    }
}

impl TapeExciterConfig {
    pub fn validate(&self) -> Result<(), TapeExciterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TapeExciterError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(TapeExciterError::InvalidDriveDb {
                value: self.drive_db,
            });
        }
        if !self.bias.is_finite() || self.bias < MIN_BIAS || self.bias > MAX_BIAS {
            return Err(TapeExciterError::InvalidBias { value: self.bias });
        }
        if !self.harmonic_amount.is_finite()
            || self.harmonic_amount < 0.0
            || self.harmonic_amount > 1.0
        {
            return Err(TapeExciterError::InvalidHarmonicAmount {
                value: self.harmonic_amount,
            });
        }
        if !self.dc_block_hz.is_finite()
            || self.dc_block_hz < MIN_DC_BLOCK_HZ
            || self.dc_block_hz > MAX_DC_BLOCK_HZ
        {
            return Err(TapeExciterError::InvalidDcBlockHz {
                value: self.dc_block_hz,
            });
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(TapeExciterError::InvalidOutputGainDb {
                value: self.output_gain_db,
            });
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TapeExciterError::InvalidMix { value: self.mix });
        }
        Ok(())
    }
}

#[inline]
pub fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        sample
    }
}

#[inline]
fn db_to_linear(db: f32) -> f32 {
    let val = 10.0_f32.powf(db * 0.05);
    sanitize_sample(val)
}

#[inline]
pub fn soft_clip_approx(x: f32) -> f32 {
    let clean = sanitize_sample(x);
    if clean >= 3.0 {
        return 1.0;
    }
    if clean <= -3.0 {
        return -1.0;
    }
    let x2 = clean * clean;
    let y = clean * (27.0 + x2) / (27.0 + 9.0 * x2);
    sanitize_sample(y.clamp(-1.0, 1.0))
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct DcBlocker {
    coeff: f32,
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let mut blocker = Self {
            coeff: 0.995,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        blocker.update(cutoff_hz, sample_rate_hz);
        blocker
    }

    fn update(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let omega = TAU * (cutoff_hz / sample_rate_hz);
        let r = (-omega).exp();
        self.coeff = r.clamp(0.5, 0.999_95);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let y = sanitize_sample(x - self.prev_in + self.coeff * self.prev_out);
        self.prev_in = x;
        self.prev_out = y;
        y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeExciterDsp {
    config: TapeExciterConfig,
    drive_linear: f32,
    output_gain_linear: f32,
    bias_shift: f32,
    bias_dc_offset: f32,
    dc_blocker: DcBlocker,
}

impl TapeExciterDsp {
    pub fn new(config: TapeExciterConfig) -> Result<Self, TapeExciterError> {
        config.validate()?;
        let bias_shift = compute_bias_shift(config.mode, config.bias);
        Ok(Self {
            config,
            drive_linear: db_to_linear(config.drive_db),
            output_gain_linear: db_to_linear(config.output_gain_db),
            bias_shift,
            bias_dc_offset: soft_clip_approx(bias_shift),
            dc_blocker: DcBlocker::new(config.dc_block_hz, config.sample_rate_hz),
        })
    }

    pub fn update_config(&mut self, config: TapeExciterConfig) -> Result<(), TapeExciterError> {
        config.validate()?;
        self.config = config;
        self.drive_linear = db_to_linear(config.drive_db);
        self.output_gain_linear = db_to_linear(config.output_gain_db);
        self.bias_shift = compute_bias_shift(config.mode, config.bias);
        self.bias_dc_offset = soft_clip_approx(self.bias_shift);
        self.dc_blocker
            .update(config.dc_block_hz, config.sample_rate_hz);
        Ok(())
    }

    pub fn config(&self) -> TapeExciterConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.dc_blocker.reset();
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        let driven = sanitize_sample(dry * self.drive_linear);
        let amount = self.config.harmonic_amount;

        let shaped = match self.config.mode {
            HarmonicMode::Odd => {
                let saturated = soft_clip_approx(driven + self.bias_shift) - self.bias_dc_offset;
                let linear_ref = soft_clip_approx(driven * 0.5) * 2.0;
                linear_ref * (1.0 - amount) + saturated * amount
            }
            HarmonicMode::Even => {
                let biased = soft_clip_approx(driven + self.bias_shift) - self.bias_dc_offset;
                let even_component = biased * biased * 0.6;
                biased + amount * even_component
            }
        };

        let blocked = self.dc_blocker.process(shaped);
        let wet = sanitize_sample(blocked * self.output_gain_linear);
        let mix = self.config.mix;
        sanitize_sample(dry * (1.0 - mix) + wet * mix)
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), TapeExciterError> {
        if input.len() != output.len() {
            return Err(TapeExciterError::BufferLengthMismatch {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        for (in_s, out_s) in input.iter().zip(output.iter_mut()) {
            *out_s = self.process_sample(*in_s);
        }
        Ok(())
    }
}

#[inline]
fn compute_bias_shift(mode: HarmonicMode, bias: f32) -> f32 {
    match mode {
        HarmonicMode::Odd => bias * 0.25,
        HarmonicMode::Even => {
            let sign = if bias < 0.0 { -1.0 } else { 1.0 };
            sign * 0.35 + bias * 0.45
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoTapeExciterDsp {
    left: TapeExciterDsp,
    right: TapeExciterDsp,
}

impl StereoTapeExciterDsp {
    pub fn new(config: TapeExciterConfig) -> Result<Self, TapeExciterError> {
        Ok(Self {
            left: TapeExciterDsp::new(config)?,
            right: TapeExciterDsp::new(config)?,
        })
    }

    pub fn update_config(&mut self, config: TapeExciterConfig) -> Result<(), TapeExciterError> {
        self.left.update_config(config)?;
        self.right.update_config(config)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TapeExciterError> {
        if left.len() != right.len() {
            return Err(TapeExciterError::StereoLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        self.left.process_in_place(left);
        self.right.process_in_place(right);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
