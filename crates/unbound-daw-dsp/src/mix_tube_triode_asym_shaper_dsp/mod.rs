#![cfg_attr(not(test), no_std)]

const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const TAU: f64 = core::f64::consts::TAU;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DRIVE_DB: f64 = 0.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_BIAS: f64 = -1.0;
const MAX_BIAS: f64 = 1.0;
const MIN_UNIT: f64 = 0.0;
const MAX_UNIT: f64 = 1.0;
const MIN_DC_BLOCK_HZ: f64 = 2.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const POS_KNEE_FACTOR: f64 = 0.65;
const NEG_KNEE_FACTOR: f64 = 0.35;
const EVEN_GAIN_FACTOR: f64 = 0.22;
const EVEN_DAMP_FACTOR: f64 = 0.35;
const DC_EMA_ALPHA: f64 = 0.002;
const SAT_CLIP_THRESHOLD: f64 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TubeShaperError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidBias,
    InvalidAsymmetry,
    InvalidEvenHarmonicAmount,
    InvalidDcBlockHz,
    InvalidMix,
    InvalidOutputTrimDb,
    NonFiniteSample,
    ChannelMismatch,
}

impl TubeShaperError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidDriveDb => "驱动增益必须为有限数值且在 0.0 dB 至 36.0 dB 之间",
            Self::InvalidBias => "偏置工作点必须为有限数值且在 -1.0 至 1.0 之间",
            Self::InvalidAsymmetry => "非对称度必须为有限数值且在 0.0 至 1.0 之间",
            Self::InvalidEvenHarmonicAmount => "偶次谐波注入量必须为有限数值且在 0.0 至 1.0 之间",
            Self::InvalidDcBlockHz => "隔直滤波截止频率必须为有限正数且小于采样率的一半",
            Self::InvalidMix => "干湿混合比必须为有限数值且在 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出补偿增益必须为有限数值且在 -24.0 dB 至 24.0 dB 之间",
            Self::NonFiniteSample => "输入音频采样包含非有限数值",
            Self::ChannelMismatch => "双声道缓冲区长度不一致",
        }
    }
}

impl core::fmt::Display for TubeShaperError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for TubeShaperError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TubeTriodeConfig {
    pub sample_rate_hz: f64,
    pub drive_db: f64,
    pub bias_point: f64,
    pub asymmetry: f64,
    pub even_harmonic_amount: f64,
    pub dc_block_hz: f64,
    pub mix: f64,
    pub output_trim_db: f64,
    pub bypass: bool,
}

impl TubeTriodeConfig {
    pub fn default_warm_triode(sample_rate_hz: f64) -> Result<Self, TubeShaperError> {
        let cfg = Self {
            sample_rate_hz,
            drive_db: 6.0,
            bias_point: 0.15,
            asymmetry: 0.35,
            even_harmonic_amount: 0.25,
            dc_block_hz: 20.0,
            mix: 1.0,
            output_trim_db: 0.0,
            bypass: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn default_hot_triode(sample_rate_hz: f64) -> Result<Self, TubeShaperError> {
        let cfg = Self {
            sample_rate_hz,
            drive_db: 18.0,
            bias_point: 0.28,
            asymmetry: 0.65,
            even_harmonic_amount: 0.55,
            dc_block_hz: 25.0,
            mix: 1.0,
            output_trim_db: -6.0,
            bypass: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), TubeShaperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TubeShaperError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(TubeShaperError::InvalidDriveDb);
        }
        if !self.bias_point.is_finite() || self.bias_point < MIN_BIAS || self.bias_point > MAX_BIAS
        {
            return Err(TubeShaperError::InvalidBias);
        }
        if !self.asymmetry.is_finite() || self.asymmetry < MIN_UNIT || self.asymmetry > MAX_UNIT {
            return Err(TubeShaperError::InvalidAsymmetry);
        }
        if !self.even_harmonic_amount.is_finite()
            || self.even_harmonic_amount < MIN_UNIT
            || self.even_harmonic_amount > MAX_UNIT
        {
            return Err(TubeShaperError::InvalidEvenHarmonicAmount);
        }
        if !self.dc_block_hz.is_finite()
            || self.dc_block_hz < MIN_DC_BLOCK_HZ
            || self.dc_block_hz >= 0.5 * self.sample_rate_hz
        {
            return Err(TubeShaperError::InvalidDcBlockHz);
        }
        if !self.mix.is_finite() || self.mix < MIN_UNIT || self.mix > MAX_UNIT {
            return Err(TubeShaperError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(TubeShaperError::InvalidOutputTrimDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TubeShaperTelemetry {
    pub peak_input_abs: f64,
    pub peak_output_abs: f64,
    pub dc_offset_estimate: f64,
    pub processed_samples: u64,
    pub sat_clipped_count: u64,
}

impl TubeShaperTelemetry {
    fn zeroed() -> Self {
        Self {
            peak_input_abs: 0.0,
            peak_output_abs: 0.0,
            dc_offset_estimate: 0.0,
            processed_samples: 0,
            sat_clipped_count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DcBlockerState {
    x_prev: f64,
    y_prev: f64,
}

impl DcBlockerState {
    fn zeroed() -> Self {
        Self {
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    fn process_sample(&mut self, input: f64, pole: f64) -> f64 {
        let output = input - self.x_prev + pole * self.y_prev;
        self.x_prev = input;
        self.y_prev = if output.is_finite() { output } else { 0.0 };
        self.y_prev
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MixTubeTriodeAsymShaperDsp {
    config: TubeTriodeConfig,
    drive_lin: f64,
    output_trim_lin: f64,
    dc_pole: f64,
    bias_offset_ref: f64,
    dc_left: DcBlockerState,
    dc_right: DcBlockerState,
    telemetry: TubeShaperTelemetry,
}

impl MixTubeTriodeAsymShaperDsp {
    pub fn new(config: TubeTriodeConfig) -> Result<Self, TubeShaperError> {
        config.validate()?;
        let drive_lin = db_to_linear(config.drive_db);
        let output_trim_lin = db_to_linear(config.output_trim_db);
        let dc_pole = compute_dc_pole(config.dc_block_hz, config.sample_rate_hz);
        let bias_offset_ref = triode_core_curve(config.bias_point, config.asymmetry);
        Ok(Self {
            config,
            drive_lin,
            output_trim_lin,
            dc_pole,
            bias_offset_ref,
            dc_left: DcBlockerState::zeroed(),
            dc_right: DcBlockerState::zeroed(),
            telemetry: TubeShaperTelemetry::zeroed(),
        })
    }

    pub fn update_config(&mut self, config: TubeTriodeConfig) -> Result<(), TubeShaperError> {
        config.validate()?;
        self.config = config;
        self.drive_lin = db_to_linear(config.drive_db);
        self.output_trim_lin = db_to_linear(config.output_trim_db);
        self.dc_pole = compute_dc_pole(config.dc_block_hz, config.sample_rate_hz);
        self.bias_offset_ref = triode_core_curve(config.bias_point, config.asymmetry);
        Ok(())
    }

    pub fn config(&self) -> TubeTriodeConfig {
        self.config
    }

    pub fn telemetry(&self) -> TubeShaperTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.dc_left.reset();
        self.dc_right.reset();
        self.telemetry = TubeShaperTelemetry::zeroed();
    }

    pub fn evaluate_transfer(&self, input: f64) -> f64 {
        if !input.is_finite() {
            return 0.0;
        }
        let driven = input * self.drive_lin;
        let biased = driven + self.config.bias_point;
        let centered = triode_core_curve(biased, self.config.asymmetry) - self.bias_offset_ref;
        let shaped = inject_even_harmonics(centered, self.config.even_harmonic_amount);
        let blended = input * (1.0 - self.config.mix) + shaped * self.config.mix;
        let out = blended * self.output_trim_lin;
        if out.is_finite() { out } else { 0.0 }
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let safe_in = if input.is_finite() { input } else { 0.0 };
        self.process_channel_sample(safe_in, true)
    }

    pub fn process_sample_f32(&mut self, input: f32) -> f32 {
        let out = self.process_sample(input as f64);
        if out.is_finite() { out as f32 } else { 0.0 }
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f64]) -> Result<(), TubeShaperError> {
        for sample in buffer.iter() {
            if !sample.is_finite() {
                return Err(TubeShaperError::NonFiniteSample);
            }
        }
        for sample in buffer.iter_mut() {
            *sample = self.process_channel_sample(*sample, true);
        }
        Ok(())
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), TubeShaperError> {
        if left.len() != right.len() {
            return Err(TubeShaperError::ChannelMismatch);
        }
        for sample in left.iter().chain(right.iter()) {
            if !sample.is_finite() {
                return Err(TubeShaperError::NonFiniteSample);
            }
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            *l = self.process_channel_sample(*l, true);
            *r = self.process_channel_sample(*r, false);
        }
        Ok(())
    }

    fn process_channel_sample(&mut self, input: f64, is_left: bool) -> f64 {
        let in_abs = input.abs();
        if in_abs > self.telemetry.peak_input_abs {
            self.telemetry.peak_input_abs = in_abs;
        }
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);

        if self.config.bypass {
            if in_abs > self.telemetry.peak_output_abs {
                self.telemetry.peak_output_abs = in_abs;
            }
            return input;
        }

        let driven = input * self.drive_lin;
        let biased = driven + self.config.bias_point;
        if biased.abs() >= SAT_CLIP_THRESHOLD {
            self.telemetry.sat_clipped_count = self.telemetry.sat_clipped_count.saturating_add(1);
        }

        let centered = triode_core_curve(biased, self.config.asymmetry) - self.bias_offset_ref;
        let enriched = inject_even_harmonics(centered, self.config.even_harmonic_amount);
        let dc_cleaned = if is_left {
            self.dc_left.process_sample(enriched, self.dc_pole)
        } else {
            self.dc_right.process_sample(enriched, self.dc_pole)
        };

        let mixed = input * (1.0 - self.config.mix) + dc_cleaned * self.config.mix;
        let output = mixed * self.output_trim_lin;
        let safe_out = if output.is_finite() { output } else { 0.0 };

        let out_abs = safe_out.abs();
        if out_abs > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = out_abs;
        }
        self.telemetry.dc_offset_estimate =
            self.telemetry.dc_offset_estimate * (1.0 - DC_EMA_ALPHA) + safe_out * DC_EMA_ALPHA;

        safe_out
    }
}

fn triode_core_curve(voltage: f64, asymmetry: f64) -> f64 {
    if voltage >= 0.0 {
        let pos_slope = 1.0 + POS_KNEE_FACTOR * asymmetry;
        approx_tanh(voltage * pos_slope)
    } else {
        let neg_slope = 1.0 - NEG_KNEE_FACTOR * asymmetry;
        approx_tanh(voltage * neg_slope)
    }
}

fn inject_even_harmonics(signal: f64, amount: f64) -> f64 {
    if amount <= 0.0 {
        return signal;
    }
    let square = signal * signal;
    let damp = 1.0 - EVEN_DAMP_FACTOR * signal.abs();
    let clamped_damp = if damp > 0.0 { damp } else { 0.0 };
    signal + amount * EVEN_GAIN_FACTOR * square * clamped_damp
}

fn compute_dc_pole(dc_block_hz: f64, sample_rate_hz: f64) -> f64 {
    let exponent = -(TAU * dc_block_hz) / sample_rate_hz;
    let raw = approx_exp(exponent);
    if raw < 0.5 {
        0.5
    } else if raw > 0.99995 {
        0.99995
    } else {
        raw
    }
}

fn db_to_linear(db: f64) -> f64 {
    approx_exp(db * (LN_10 / 20.0))
}

fn approx_tanh(x: f64) -> f64 {
    if x >= 10.0 {
        return 1.0;
    }
    if x <= -10.0 {
        return -1.0;
    }
    let e2x = approx_exp(2.0 * x);
    let num = e2x - 1.0;
    let den = e2x + 1.0;
    if den == 0.0 { 0.0 } else { num / den }
}

fn approx_exp(x: f64) -> f64 {
    if !x.is_finite() {
        return 1.0;
    }
    let clamped = if x > 40.0 {
        40.0
    } else if x < -40.0 {
        -40.0
    } else {
        x
    };
    let k_float = (clamped / LN_2) + if clamped >= 0.0 { 0.5 } else { -0.5 };
    let k = k_float as i32;
    let r = clamped - (k as f64) * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut idx = 1;
    while idx <= 12 {
        term *= r / (idx as f64);
        sum += term;
        idx += 1;
    }

    let mut result = sum;
    if k > 0 {
        let mut i = 0;
        while i < k {
            result *= 2.0;
            i += 1;
        }
    } else if k < 0 {
        let mut i = 0;
        let limit = -k;
        while i < limit {
            result *= 0.5;
            i += 1;
        }
    }
    result
}

#[cfg(test)]
mod tests;
