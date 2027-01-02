#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, LN_10, PI, SQRT_2, TAU};
use core::fmt;

const MAX_SECTIONS: usize = 8;
const MAX_ORDER: u8 = 16;
const MIN_ORDER: u8 = 1;
const MAX_CHANNELS: usize = 8;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_SMOOTHING_MS: f64 = 1_000.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const EPS_DIV: f64 = 1.0e-30;
const NYQUIST_SAFETY_RATIO: f64 = 0.495;
const MIN_DB: f64 = -180.0;
const SMOOTH_SNAP_EPS: f64 = 1.0e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButterworthHpError {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidOrder,
    InvalidChannelCount,
    InvalidSmoothingMs,
    InvalidFrequencyHz,
    NonFiniteInput,
}

impl ButterworthHpError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 Hz 至 384000 Hz 范围内",
            Self::InvalidCutoffHz => "截止频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidOrder => "滤波器阶数必须处于 1 至 16 之间",
            Self::InvalidChannelCount => "声道数必须处于 1 至 8 之间",
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限非负数且不超过 1000 ms",
            Self::InvalidFrequencyHz => "查询频率必须为有限非负数且不超过奈奎斯特频率",
            Self::NonFiniteInput => "输入音频样本包含非有限值（NaN 或 Inf）",
        }
    }
}

impl fmt::Display for ButterworthHpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for ButterworthHpError {}

pub fn max_order() -> u8 {
    MAX_ORDER
}

pub fn max_sections() -> usize {
    MAX_SECTIONS
}

pub fn max_channels() -> usize {
    MAX_CHANNELS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ButterworthHpOrder(u8);

impl ButterworthHpOrder {
    pub fn new(order: u8) -> Result<Self, ButterworthHpError> {
        if !(MIN_ORDER..=MAX_ORDER).contains(&order) {
            return Err(ButterworthHpError::InvalidOrder);
        }
        Ok(Self(order))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn section_count(self) -> usize {
        (self.0 as usize).div_ceil(2)
    }

    pub fn is_odd(self) -> bool {
        !self.0.is_multiple_of(2)
    }

    pub fn slope_db_per_oct(self) -> f64 {
        (self.0 as f64) * 6.020599913279624
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButterworthHpSlope {
    Slope6Db,
    Slope12Db,
    Slope18Db,
    Slope24Db,
    Slope36Db,
    Slope48Db,
    Slope72Db,
    Slope96Db,
}

impl ButterworthHpSlope {
    pub fn to_order(self) -> ButterworthHpOrder {
        let raw = match self {
            Self::Slope6Db => 1,
            Self::Slope12Db => 2,
            Self::Slope18Db => 3,
            Self::Slope24Db => 4,
            Self::Slope36Db => 6,
            Self::Slope48Db => 8,
            Self::Slope72Db => 12,
            Self::Slope96Db => 16,
        };
        ButterworthHpOrder(raw)
    }

    pub fn db_per_oct(self) -> f64 {
        self.to_order().slope_db_per_oct()
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Slope6Db => "6 dB/倍频程（1 阶）",
            Self::Slope12Db => "12 dB/倍频程（2 阶）",
            Self::Slope18Db => "18 dB/倍频程（3 阶）",
            Self::Slope24Db => "24 dB/倍频程（4 阶）",
            Self::Slope36Db => "36 dB/倍频程（6 阶）",
            Self::Slope48Db => "48 dB/倍频程（8 阶）",
            Self::Slope72Db => "72 dB/倍频程（12 阶）",
            Self::Slope96Db => "96 dB/倍频程（16 阶）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButterworthHpConfig {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub order: u8,
    pub channels: usize,
    pub smoothing_ms: f64,
    pub bypassed: bool,
}

impl Default for ButterworthHpConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            cutoff_hz: 80.0,
            order: 4,
            channels: 2,
            smoothing_ms: 10.0,
            bypassed: false,
        }
    }
}

impl ButterworthHpConfig {
    pub fn validate(&self) -> Result<(), ButterworthHpError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_cutoff(self.cutoff_hz, self.sample_rate_hz)?;
        if !(MIN_ORDER..=MAX_ORDER).contains(&self.order) {
            return Err(ButterworthHpError::InvalidOrder);
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(ButterworthHpError::InvalidChannelCount);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(ButterworthHpError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoefficients {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Default for BiquadCoefficients {
    fn default() -> Self {
        Self::identity()
    }
}

impl BiquadCoefficients {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn is_finite(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }

    pub fn pole_radius(&self) -> f64 {
        let disc = self.a1 * self.a1 - 4.0 * self.a2;
        if disc < 0.0 {
            if self.a2 <= 0.0 {
                0.0
            } else {
                sqrt_f64(self.a2)
            }
        } else {
            let s = sqrt_f64(disc);
            let r1 = abs_f64(-self.a1 + s) * 0.5;
            let r2 = abs_f64(-self.a1 - s) * 0.5;
            if r1 > r2 { r1 } else { r2 }
        }
    }

    pub fn is_stable(&self) -> bool {
        self.is_finite() && self.pole_radius() < 1.0
    }

    pub fn complex_response(&self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let omega = TAU * freq_hz / sample_rate_hz;
        let (s1, c1) = sin_cos_f64(omega);
        let (s2, c2) = sin_cos_f64(2.0 * omega);

        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -self.b1 * s1 - self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -self.a1 * s1 - self.a2 * s2;

        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= EPS_DIV {
            return (0.0, 0.0);
        }
        let re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let im = (num_im * den_re - num_re * den_im) / den_mag_sq;
        (re, im)
    }

    pub fn magnitude_response(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let (re, im) = self.complex_response(freq_hz, sample_rate_hz);
        sqrt_f64(re * re + im * im)
    }

    pub fn phase_response_rad(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let (re, im) = self.complex_response(freq_hz, sample_rate_hz);
        atan2_f64(im, re)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BiquadState {
    pub z1: f64,
    pub z2: f64,
}

impl BiquadState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, input: f64, c: &BiquadCoefficients) -> f64 {
        let y = c.b0 * input + self.z1;
        let next_z1 = c.b1 * input - c.a1 * y + self.z2;
        let next_z2 = c.b2 * input - c.a2 * y;

        self.z1 = if abs_f64(next_z1) < DENORMAL_FLOOR {
            0.0
        } else {
            next_z1
        };
        self.z2 = if abs_f64(next_z2) < DENORMAL_FLOOR {
            0.0
        } else {
            next_z2
        };

        if y.is_finite() {
            y
        } else {
            self.reset();
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SosCascadeSpec {
    sections: [BiquadCoefficients; MAX_SECTIONS],
    active_sections: usize,
    order: u8,
    cutoff_hz: f64,
    sample_rate_hz: f64,
}

impl SosCascadeSpec {
    pub fn design(
        sample_rate_hz: f64,
        cutoff_hz: f64,
        order: u8,
    ) -> Result<Self, ButterworthHpError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_cutoff(cutoff_hz, sample_rate_hz)?;
        let validated_order = ButterworthHpOrder::new(order)?;

        let mut sections = [BiquadCoefficients::identity(); MAX_SECTIONS];
        let mut active_sections = 0usize;
        let n = validated_order.value() as usize;
        let pairs = n / 2;
        let k = tan_f64(PI * cutoff_hz / sample_rate_hz);
        let k_sq = k * k;

        let mut pair_idx = 0usize;
        while pair_idx < pairs {
            let theta = PI * (2.0 * (pair_idx as f64) + 1.0) / (2.0 * (n as f64));
            let damping = 2.0 * sin_f64(theta);
            let denom = 1.0 + damping * k + k_sq;
            let norm = 1.0 / denom;
            sections[active_sections] = BiquadCoefficients {
                b0: norm,
                b1: -2.0 * norm,
                b2: norm,
                a1: 2.0 * (k_sq - 1.0) * norm,
                a2: (1.0 - damping * k + k_sq) * norm,
            };
            active_sections += 1;
            pair_idx += 1;
        }

        if validated_order.is_odd() {
            let norm = 1.0 / (1.0 + k);
            sections[active_sections] = BiquadCoefficients {
                b0: norm,
                b1: -norm,
                b2: 0.0,
                a1: (k - 1.0) * norm,
                a2: 0.0,
            };
            active_sections += 1;
        }

        Ok(Self {
            sections,
            active_sections,
            order: validated_order.value(),
            cutoff_hz,
            sample_rate_hz,
        })
    }

    pub fn section(&self, index: usize) -> Option<&BiquadCoefficients> {
        if index < self.active_sections {
            Some(&self.sections[index])
        } else {
            None
        }
    }

    pub fn active_sections(&self) -> usize {
        self.active_sections
    }

    pub fn order(&self) -> u8 {
        self.order
    }

    pub fn cutoff_hz(&self) -> f64 {
        self.cutoff_hz
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn is_all_stable(&self) -> bool {
        let mut i = 0usize;
        while i < self.active_sections {
            if !self.sections[i].is_stable() {
                return false;
            }
            i += 1;
        }
        true
    }

    pub fn max_pole_radius(&self) -> f64 {
        let mut max_r = 0.0;
        let mut i = 0usize;
        while i < self.active_sections {
            let r = self.sections[i].pole_radius();
            if r > max_r {
                max_r = r;
            }
            i += 1;
        }
        max_r
    }

    pub fn magnitude_at(&self, freq_hz: f64) -> Result<f64, ButterworthHpError> {
        validate_frequency(freq_hz, self.sample_rate_hz)?;
        let mut mag = 1.0;
        let mut i = 0usize;
        while i < self.active_sections {
            mag *= self.sections[i].magnitude_response(freq_hz, self.sample_rate_hz);
            i += 1;
        }
        Ok(mag)
    }

    pub fn magnitude_db_at(&self, freq_hz: f64) -> Result<f64, ButterworthHpError> {
        let mag = self.magnitude_at(freq_hz)?;
        Ok(linear_to_db(mag))
    }

    pub fn phase_rad_at(&self, freq_hz: f64) -> Result<f64, ButterworthHpError> {
        validate_frequency(freq_hz, self.sample_rate_hz)?;
        let mut re = 1.0;
        let mut im = 0.0;
        let mut i = 0usize;
        while i < self.active_sections {
            let (s_re, s_im) = self.sections[i].complex_response(freq_hz, self.sample_rate_hz);
            let next_re = re * s_re - im * s_im;
            let next_im = re * s_im + im * s_re;
            re = next_re;
            im = next_im;
            i += 1;
        }
        Ok(atan2_f64(im, re))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButterworthHpTelemetry {
    pub cutoff_hz: f64,
    pub order: u8,
    pub active_sections: usize,
    pub peak_in: f64,
    pub peak_out: f64,
    pub rms_in: f64,
    pub rms_out: f64,
    pub max_pole_radius: f64,
    pub nan_guard_triggers: u64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone)]
pub struct ButterworthHighpassSosDsp {
    config: ButterworthHpConfig,
    spec: SosCascadeSpec,
    states: [[BiquadState; MAX_SECTIONS]; MAX_CHANNELS],
    current_cutoff_hz: f64,
    target_cutoff_hz: f64,
    smoothing_coeff: f64,
    peak_in: f64,
    peak_out: f64,
    sum_sq_in: f64,
    sum_sq_out: f64,
    sample_count_accum: u64,
    nan_guard_triggers: u64,
    processed_frames: u64,
}

impl ButterworthHighpassSosDsp {
    pub fn new(config: ButterworthHpConfig) -> Result<Self, ButterworthHpError> {
        config.validate()?;
        let spec = SosCascadeSpec::design(config.sample_rate_hz, config.cutoff_hz, config.order)?;
        let smoothing_coeff = compute_smoothing_coeff(config.smoothing_ms, config.sample_rate_hz);
        Ok(Self {
            config,
            spec,
            states: [[BiquadState::default(); MAX_SECTIONS]; MAX_CHANNELS],
            current_cutoff_hz: config.cutoff_hz,
            target_cutoff_hz: config.cutoff_hz,
            smoothing_coeff,
            peak_in: 0.0,
            peak_out: 0.0,
            sum_sq_in: 0.0,
            sum_sq_out: 0.0,
            sample_count_accum: 0,
            nan_guard_triggers: 0,
            processed_frames: 0,
        })
    }

    pub fn reconfigure(&mut self, config: ButterworthHpConfig) -> Result<(), ButterworthHpError> {
        config.validate()?;
        let sample_rate_changed = abs_f64(self.config.sample_rate_hz - config.sample_rate_hz) > 0.0;
        let order_changed = self.config.order != config.order;
        self.config = config;
        self.target_cutoff_hz = config.cutoff_hz;
        self.smoothing_coeff = compute_smoothing_coeff(config.smoothing_ms, config.sample_rate_hz);
        if sample_rate_changed || order_changed || self.smoothing_coeff >= 1.0 {
            self.current_cutoff_hz = config.cutoff_hz;
            self.spec =
                SosCascadeSpec::design(config.sample_rate_hz, config.cutoff_hz, config.order)?;
            if sample_rate_changed || order_changed {
                self.reset_state();
            }
        }
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), ButterworthHpError> {
        validate_cutoff(cutoff_hz, self.config.sample_rate_hz)?;
        self.config.cutoff_hz = cutoff_hz;
        self.target_cutoff_hz = cutoff_hz;
        if self.smoothing_coeff >= 1.0 {
            self.current_cutoff_hz = cutoff_hz;
            self.spec =
                SosCascadeSpec::design(self.config.sample_rate_hz, cutoff_hz, self.config.order)?;
        }
        Ok(())
    }

    pub fn set_order(&mut self, order: u8) -> Result<(), ButterworthHpError> {
        let validated = ButterworthHpOrder::new(order)?;
        self.config.order = validated.value();
        self.spec = SosCascadeSpec::design(
            self.config.sample_rate_hz,
            self.current_cutoff_hz,
            self.config.order,
        )?;
        self.reset_state();
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    pub fn reset_state(&mut self) {
        let mut ch = 0usize;
        while ch < MAX_CHANNELS {
            let mut sec = 0usize;
            while sec < MAX_SECTIONS {
                self.states[ch][sec].reset();
                sec += 1;
            }
            ch += 1;
        }
    }

    pub fn reset_telemetry(&mut self) {
        self.peak_in = 0.0;
        self.peak_out = 0.0;
        self.sum_sq_in = 0.0;
        self.sum_sq_out = 0.0;
        self.sample_count_accum = 0;
        self.nan_guard_triggers = 0;
        self.processed_frames = 0;
    }

    pub fn process_sample(&mut self, channel: usize, input: f64) -> f64 {
        let x = if input.is_finite() {
            input
        } else {
            self.nan_guard_triggers = self.nan_guard_triggers.saturating_add(1);
            0.0
        };

        let abs_in = abs_f64(x);
        if abs_in > self.peak_in {
            self.peak_in = abs_in;
        }
        self.sum_sq_in += x * x;

        let out = if self.config.bypassed || channel >= self.config.channels {
            x
        } else {
            let mut sample = x;
            let count = self.spec.active_sections;
            let mut sec = 0usize;
            while sec < count {
                sample = self.states[channel][sec].process_sample(sample, &self.spec.sections[sec]);
                sec += 1;
            }
            if sample.is_finite() {
                sample
            } else {
                self.nan_guard_triggers = self.nan_guard_triggers.saturating_add(1);
                0.0
            }
        };

        let abs_out = abs_f64(out);
        if abs_out > self.peak_out {
            self.peak_out = abs_out;
        }
        self.sum_sq_out += out * out;
        self.sample_count_accum = self.sample_count_accum.saturating_add(1);

        out
    }

    pub fn process_sample_f32(&mut self, channel: usize, input: f32) -> f32 {
        self.process_sample(channel, input as f64) as f32
    }

    pub fn advance_smoothing(&mut self) {
        let diff = self.target_cutoff_hz - self.current_cutoff_hz;
        if abs_f64(diff) <= SMOOTH_SNAP_EPS {
            if abs_f64(diff) > 0.0 {
                self.current_cutoff_hz = self.target_cutoff_hz;
                if let Ok(updated) = SosCascadeSpec::design(
                    self.config.sample_rate_hz,
                    self.current_cutoff_hz,
                    self.config.order,
                ) {
                    self.spec = updated;
                }
            }
            return;
        }

        let next = self.current_cutoff_hz + diff * self.smoothing_coeff;
        self.current_cutoff_hz = clamp_f64(
            next,
            EPS_DIV,
            self.config.sample_rate_hz * NYQUIST_SAFETY_RATIO,
        );
        if let Ok(updated) = SosCascadeSpec::design(
            self.config.sample_rate_hz,
            self.current_cutoff_hz,
            self.config.order,
        ) {
            self.spec = updated;
        }
    }

    pub fn process_frame(&mut self, frame: &mut [f64]) {
        self.advance_smoothing();
        let ch_count = if frame.len() < self.config.channels {
            frame.len()
        } else {
            self.config.channels
        };
        let mut ch = 0usize;
        while ch < ch_count {
            let y = self.process_sample(ch, frame[ch]);
            frame[ch] = y;
            ch += 1;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);
    }

    pub fn process_block_interleaved(
        &mut self,
        buffer: &mut [f64],
        channels: usize,
    ) -> Result<(), ButterworthHpError> {
        if channels == 0
            || channels != self.config.channels
            || !buffer.len().is_multiple_of(channels)
        {
            return Err(ButterworthHpError::InvalidChannelCount);
        }
        let frames = buffer.len() / channels;
        let mut frame_idx = 0usize;
        while frame_idx < frames {
            let start = frame_idx * channels;
            let end = start + channels;
            self.process_frame(&mut buffer[start..end]);
            frame_idx += 1;
        }
        Ok(())
    }

    pub fn process_block_planar(
        &mut self,
        channels: &mut [&mut [f64]],
    ) -> Result<(), ButterworthHpError> {
        if channels.is_empty() || channels.len() != self.config.channels {
            return Err(ButterworthHpError::InvalidChannelCount);
        }
        let frames = channels[0].len();
        let mut ch = 1usize;
        while ch < channels.len() {
            if channels[ch].len() != frames {
                return Err(ButterworthHpError::InvalidChannelCount);
            }
            ch += 1;
        }

        let mut frame_idx = 0usize;
        while frame_idx < frames {
            self.advance_smoothing();
            let mut c = 0usize;
            while c < channels.len() {
                let x = channels[c][frame_idx];
                channels[c][frame_idx] = self.process_sample(c, x);
                c += 1;
            }
            self.processed_frames = self.processed_frames.saturating_add(1);
            frame_idx += 1;
        }
        Ok(())
    }

    pub fn spec(&self) -> &SosCascadeSpec {
        &self.spec
    }

    pub fn config(&self) -> &ButterworthHpConfig {
        &self.config
    }

    pub fn current_cutoff_hz(&self) -> f64 {
        self.current_cutoff_hz
    }

    pub fn telemetry(&self) -> ButterworthHpTelemetry {
        let rms_in = if self.sample_count_accum > 0 {
            sqrt_f64(self.sum_sq_in / (self.sample_count_accum as f64))
        } else {
            0.0
        };
        let rms_out = if self.sample_count_accum > 0 {
            sqrt_f64(self.sum_sq_out / (self.sample_count_accum as f64))
        } else {
            0.0
        };
        ButterworthHpTelemetry {
            cutoff_hz: self.current_cutoff_hz,
            order: self.config.order,
            active_sections: self.spec.active_sections,
            peak_in: self.peak_in,
            peak_out: self.peak_out,
            rms_in,
            rms_out,
            max_pole_radius: self.spec.max_pole_radius(),
            nan_guard_triggers: self.nan_guard_triggers,
            processed_frames: self.processed_frames,
        }
    }
}

pub fn butterworth_magnitude_theoretical(freq_hz: f64, cutoff_hz: f64, order: u8) -> f64 {
    if freq_hz <= 0.0 || cutoff_hz <= 0.0 || order == 0 {
        return 0.0;
    }
    let ratio = cutoff_hz / freq_hz;
    let mut pow = 1.0;
    let mut i = 0u16;
    let exp = (order as u16) * 2;
    while i < exp {
        pow *= ratio;
        if pow > 1.0e150 {
            return 0.0;
        }
        i += 1;
    }
    1.0 / sqrt_f64(1.0 + pow)
}

pub fn linear_to_db(magnitude: f64) -> f64 {
    if !magnitude.is_finite() || magnitude <= 1.0e-9 {
        return MIN_DB;
    }
    20.0 * log10_f64(magnitude)
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), ButterworthHpError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(ButterworthHpError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_cutoff(cutoff_hz: f64, sample_rate_hz: f64) -> Result<(), ButterworthHpError> {
    if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= sample_rate_hz * 0.5 {
        return Err(ButterworthHpError::InvalidCutoffHz);
    }
    Ok(())
}

fn validate_frequency(freq_hz: f64, sample_rate_hz: f64) -> Result<(), ButterworthHpError> {
    if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > sample_rate_hz * 0.5 {
        return Err(ButterworthHpError::InvalidFrequencyHz);
    }
    Ok(())
}

fn compute_smoothing_coeff(smoothing_ms: f64, sample_rate_hz: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = (smoothing_ms * 0.001) * sample_rate_hz;
    if tau_samples <= 1.0 {
        1.0
    } else {
        1.0 - exp_f64(-1.0 / tau_samples)
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f64(x: f64, low: f64, high: f64) -> f64 {
    if x < low {
        low
    } else if x > high {
        high
    } else {
        x
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return if x.is_nan() { f64::NAN } else { 0.0 };
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    if !guess.is_finite() || guess <= 0.0 {
        guess = x * 0.5 + 1.0;
    }
    let mut i = 0usize;
    while i < 8 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let mut r = x % TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }

    let mut sign_s = 1.0;
    let mut sign_c = 1.0;
    if r < 0.0 {
        r = -r;
        sign_s = -1.0;
    }
    if r > FRAC_PI_2 {
        r = PI - r;
        sign_c = -1.0;
    }

    let (s, c) = if r > FRAC_PI_4 {
        let u = FRAC_PI_2 - r;
        let (su, cu) = sin_cos_reduced(u);
        (cu, su)
    } else {
        sin_cos_reduced(r)
    };
    (s * sign_s, c * sign_c)
}

fn sin_cos_reduced(u: f64) -> (f64, f64) {
    let u2 = u * u;
    let s = u
        * (1.0
            - u2 / 6.0
                * (1.0
                    - u2 / 20.0
                        * (1.0
                            - u2 / 42.0
                                * (1.0 - u2 / 72.0 * (1.0 - u2 / 110.0 * (1.0 - u2 / 156.0))))));
    let c = 1.0
        - u2 * 0.5
            * (1.0
                - u2 / 12.0
                    * (1.0
                        - u2 / 30.0 * (1.0 - u2 / 56.0 * (1.0 - u2 / 90.0 * (1.0 - u2 / 132.0)))));
    (s, c)
}

fn sin_f64(x: f64) -> f64 {
    sin_cos_f64(x).0
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    if abs_f64(c) <= EPS_DIV {
        if s >= 0.0 { 1.0e15 } else { -1.0e15 }
    } else {
        s / c
    }
}

fn atan_unit(x: f64) -> f64 {
    let mut t = x;
    let mut offset = 0.0;
    let mut sign = 1.0;
    if t < 0.0 {
        t = -t;
        sign = -1.0;
    }
    if t > 1.0 {
        t = 1.0 / t;
        offset = FRAC_PI_2;
    }
    let mut folded = false;
    let threshold = 2.0 - 1.7320508075688772;
    let base = if t > threshold {
        folded = true;
        let sqrt3 = 1.7320508075688772;
        (sqrt3 * t - 1.0) / (sqrt3 + t)
    } else {
        t
    };

    let b2 = base * base;
    let mut poly = 0.0;
    let mut k = 15i32;
    while k >= 1 {
        poly = poly * b2 + 1.0 / (k as f64);
        if k > 1 {
            poly = -poly;
        }
        k -= 2;
    }
    let mut res = base * poly;
    if folded {
        res += PI / 6.0;
    }
    if offset > 0.0 {
        res = offset - res;
    }
    res * sign
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_unit(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_unit(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_unit(y / x) - PI
    } else if x == 0.0 && y > 0.0 {
        FRAC_PI_2
    } else if x == 0.0 && y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::MAX;
    }
    let n = (x / LN_2) as i64;
    let k = if x - (n as f64) * LN_2 > 0.5 * LN_2 {
        n + 1
    } else if x - (n as f64) * LN_2 < -0.5 * LN_2 {
        n - 1
    } else {
        n
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut i = 1usize;
    while i <= 14 {
        term *= r / (i as f64);
        sum += term;
        i += 1;
    }
    let bits = (((k + 1023) as u64) & 0x7ff) << 52;
    let pow2 = f64::from_bits(bits);
    sum * pow2
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -1.0e9;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i64;
    let mut exp = exp_biased - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut poly = 1.0 / 15.0;
    let mut k = 13i32;
    while k >= 1 {
        poly = poly * t2 + 1.0 / (k as f64);
        k -= 2;
    }
    2.0 * t * poly + (exp as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

#[cfg(test)]
mod tests;
