#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DB: f64 = -120.0;
const MAX_DB: f64 = 0.0;
const MAX_TIME_MS: f64 = 10_000.0;
const MAX_CHANNELS: usize = 16;
const MIN_LINEAR_FLOOR: f64 = 1e-6;
const OPEN_SETTLE_LINEAR: f64 = 0.9999;
const CLOSE_SETTLE_EPS: f64 = 1e-5;
const LN2: f64 = core::f64::consts::LN_2;
const LN10: f64 = core::f64::consts::LN_10;
const INV_LN2: f64 = core::f64::consts::LOG2_E;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateError {
    InvalidSampleRate,
    InvalidThresholdOrder,
    InvalidThresholdDb,
    InvalidRangeFloorDb,
    InvalidTimeMs,
    NonFiniteInput,
    InvalidChannelCount,
    ChannelIndexOutOfBounds,
    SliceLengthMismatch,
}

impl GateError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidThresholdOrder => "关门阈值不能高于开门阈值",
            Self::InvalidThresholdDb => "门限电平必须为有限数值且位于 -120 dB 至 0 dB 之间",
            Self::InvalidRangeFloorDb => "衰减底限必须为有限数值且位于 -120 dB 至 0 dB 之间",
            Self::InvalidTimeMs => "时间参数必须为有限非负数且不超过 10000 毫秒",
            Self::NonFiniteInput => "输入电平包含非有限数值",
            Self::InvalidChannelCount => "声道数量必须大于零且不超过 16",
            Self::ChannelIndexOutOfBounds => "声道索引超出已配置范围",
            Self::SliceLengthMismatch => "音频与侧链缓冲区长度不一致",
        }
    }
}

impl fmt::Display for GateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateState {
    Closed,
    Attack,
    Open,
    Hold,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateConfig {
    pub sample_rate_hz: f64,
    pub open_threshold_db: f64,
    pub close_threshold_db: f64,
    pub range_floor_db: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub detector_attack_ms: f64,
    pub detector_release_ms: f64,
}

impl GateConfig {
    pub fn new_default(sample_rate_hz: f64) -> Result<Self, GateError> {
        let cfg = Self {
            sample_rate_hz,
            open_threshold_db: -30.0,
            close_threshold_db: -36.0,
            range_floor_db: -40.0,
            attack_ms: 1.0,
            hold_ms: 50.0,
            release_ms: 120.0,
            detector_attack_ms: 0.5,
            detector_release_ms: 20.0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), GateError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(GateError::InvalidSampleRate);
        }
        if !self.open_threshold_db.is_finite()
            || self.open_threshold_db < MIN_DB
            || self.open_threshold_db > MAX_DB
            || !self.close_threshold_db.is_finite()
            || self.close_threshold_db < MIN_DB
            || self.close_threshold_db > MAX_DB
        {
            return Err(GateError::InvalidThresholdDb);
        }
        if self.close_threshold_db > self.open_threshold_db {
            return Err(GateError::InvalidThresholdOrder);
        }
        if !self.range_floor_db.is_finite()
            || self.range_floor_db < MIN_DB
            || self.range_floor_db > MAX_DB
        {
            return Err(GateError::InvalidRangeFloorDb);
        }
        let times = [
            self.attack_ms,
            self.hold_ms,
            self.release_ms,
            self.detector_attack_ms,
            self.detector_release_ms,
        ];
        for t in times {
            if !t.is_finite() || t < 0.0 || t > MAX_TIME_MS {
                return Err(GateError::InvalidTimeMs);
            }
        }
        Ok(())
    }

    pub fn hysteresis_width_db(&self) -> f64 {
        self.open_threshold_db - self.close_threshold_db
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateTelemetry {
    pub state: GateState,
    pub detector_db: f64,
    pub gain_linear: f64,
    pub gain_reduction_db: f64,
    pub hold_remaining_samples: u32,
    pub open_transitions: u64,
    pub close_transitions: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateSampleOutput {
    pub sample: f64,
    pub gain_linear: f64,
    pub state: GateState,
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn round_nearest_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x < -708.0 {
        return 0.0;
    }
    if x > 709.0 {
        return f64::MAX;
    }
    let k = round_nearest_i64(x * INV_LN2);
    let r = x - (k as f64) * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let biased = (k + 1023) as u64;
    let scale = f64::from_bits(biased << 52);
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_unbiased = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & ((1u64 << 52) - 1)) | (1023u64 << 52);
    let m = f64::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut pow = y;
    let mut sum = y;
    let mut denom = 3.0;
    let mut step = 0;
    while step < 12 {
        pow *= y2;
        sum += pow / denom;
        denom += 2.0;
        step += 1;
    }
    (exp_unbiased as f64) * LN2 + 2.0 * sum
}

fn db_to_linear(db: f64) -> f64 {
    if db <= MIN_DB {
        return MIN_LINEAR_FLOOR;
    }
    if db >= MAX_DB {
        return 1.0;
    }
    exp_f64(db * (LN10 / 20.0)).clamp(MIN_LINEAR_FLOOR, 1.0)
}

fn linear_to_db(lin: f64) -> f64 {
    if lin <= MIN_LINEAR_FLOOR {
        return MIN_DB;
    }
    let db = 20.0 * ln_f64(lin) / LN10;
    db.clamp(MIN_DB, MAX_DB)
}

fn time_ms_to_coeff(ms: f64, sample_rate_hz: f64) -> f64 {
    if ms <= 0.0 {
        return 0.0;
    }
    let samples = ms * 0.001 * sample_rate_hz;
    if samples <= 1.0 {
        return 0.0;
    }
    exp_f64(-1.0 / samples).clamp(0.0, 0.999999)
}

fn ms_to_samples(ms: f64, sample_rate_hz: f64) -> u32 {
    if ms <= 0.0 {
        return 0;
    }
    let raw = ms * 0.001 * sample_rate_hz;
    if raw >= (u32::MAX as f64) {
        return u32::MAX;
    }
    round_nearest_i64(raw) as u32
}

#[derive(Clone, Copy, Debug)]
pub struct NoiseGateEnvelope {
    config: GateConfig,
    detector_attack_coeff: f64,
    detector_release_coeff: f64,
    gate_attack_coeff: f64,
    gate_release_coeff: f64,
    floor_linear: f64,
    hold_samples: u32,
    state: GateState,
    detector_env: f64,
    gain_linear: f64,
    hold_counter: u32,
    open_transitions: u64,
    close_transitions: u64,
}

impl NoiseGateEnvelope {
    pub fn new(config: GateConfig) -> Result<Self, GateError> {
        config.validate()?;
        let floor_linear = db_to_linear(config.range_floor_db);
        Ok(Self {
            detector_attack_coeff: time_ms_to_coeff(
                config.detector_attack_ms,
                config.sample_rate_hz,
            ),
            detector_release_coeff: time_ms_to_coeff(
                config.detector_release_ms,
                config.sample_rate_hz,
            ),
            gate_attack_coeff: time_ms_to_coeff(config.attack_ms, config.sample_rate_hz),
            gate_release_coeff: time_ms_to_coeff(config.release_ms, config.sample_rate_hz),
            floor_linear,
            hold_samples: ms_to_samples(config.hold_ms, config.sample_rate_hz),
            config,
            state: GateState::Closed,
            detector_env: 0.0,
            gain_linear: floor_linear,
            hold_counter: 0,
            open_transitions: 0,
            close_transitions: 0,
        })
    }

    pub fn reconfigure(&mut self, config: GateConfig) -> Result<(), GateError> {
        config.validate()?;
        self.config = config;
        self.detector_attack_coeff =
            time_ms_to_coeff(config.detector_attack_ms, config.sample_rate_hz);
        self.detector_release_coeff =
            time_ms_to_coeff(config.detector_release_ms, config.sample_rate_hz);
        self.gate_attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        self.gate_release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        self.floor_linear = db_to_linear(config.range_floor_db);
        self.hold_samples = ms_to_samples(config.hold_ms, config.sample_rate_hz);
        self.gain_linear = self.gain_linear.clamp(self.floor_linear, 1.0);
        if self.hold_counter > self.hold_samples {
            self.hold_counter = self.hold_samples;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.state = GateState::Closed;
        self.detector_env = 0.0;
        self.gain_linear = self.floor_linear;
        self.hold_counter = 0;
        self.open_transitions = 0;
        self.close_transitions = 0;
    }

    pub fn config(&self) -> GateConfig {
        self.config
    }

    pub fn state(&self) -> GateState {
        self.state
    }

    pub fn current_gain(&self) -> f64 {
        self.gain_linear
    }

    pub fn floor_linear(&self) -> f64 {
        self.floor_linear
    }

    pub fn telemetry(&self) -> GateTelemetry {
        let detector_db = linear_to_db(self.detector_env);
        let gain_reduction_db = linear_to_db(self.gain_linear);
        GateTelemetry {
            state: self.state,
            detector_db,
            gain_linear: self.gain_linear,
            gain_reduction_db,
            hold_remaining_samples: self.hold_counter,
            open_transitions: self.open_transitions,
            close_transitions: self.close_transitions,
        }
    }

    pub fn process_sample(
        &mut self,
        input: f64,
        sidechain: f64,
    ) -> Result<GateSampleOutput, GateError> {
        if !input.is_finite() || !sidechain.is_finite() {
            return Err(GateError::NonFiniteInput);
        }

        let level = abs_f64(sidechain);
        if level > self.detector_env {
            self.detector_env = self.detector_attack_coeff * self.detector_env
                + (1.0 - self.detector_attack_coeff) * level;
        } else {
            self.detector_env = self.detector_release_coeff * self.detector_env
                + (1.0 - self.detector_release_coeff) * level;
        }

        let det_db = linear_to_db(self.detector_env);
        let open_db = self.config.open_threshold_db;
        let close_db = self.config.close_threshold_db;

        match self.state {
            GateState::Closed => {
                self.gain_linear = self.floor_linear;
                if det_db >= open_db {
                    self.open_transitions = self.open_transitions.saturating_add(1);
                    self.hold_counter = 0;
                    self.step_attack();
                }
            }
            GateState::Attack => {
                if det_db >= close_db {
                    self.step_attack();
                } else {
                    self.enter_hold_or_release();
                }
            }
            GateState::Open => {
                self.gain_linear = 1.0;
                if det_db < close_db {
                    self.enter_hold_or_release();
                }
            }
            GateState::Hold => {
                if det_db >= open_db {
                    self.hold_counter = 0;
                    if self.gain_linear >= OPEN_SETTLE_LINEAR {
                        self.gain_linear = 1.0;
                        self.state = GateState::Open;
                    } else {
                        self.step_attack();
                    }
                } else if self.hold_counter > 0 {
                    self.hold_counter -= 1;
                } else {
                    self.state = GateState::Release;
                    self.step_release();
                }
            }
            GateState::Release => {
                if det_db >= open_db {
                    self.open_transitions = self.open_transitions.saturating_add(1);
                    self.hold_counter = 0;
                    self.step_attack();
                } else {
                    self.step_release();
                }
            }
        }

        self.gain_linear = self.gain_linear.clamp(self.floor_linear, 1.0);
        Ok(GateSampleOutput {
            sample: input * self.gain_linear,
            gain_linear: self.gain_linear,
            state: self.state,
        })
    }

    pub fn process_block_in_place(
        &mut self,
        audio: &mut [f64],
        sidechain: &[f64],
    ) -> Result<(), GateError> {
        if audio.len() != sidechain.len() {
            return Err(GateError::SliceLengthMismatch);
        }
        for (sample_slot, sc) in audio.iter_mut().zip(sidechain.iter()) {
            let out = self.process_sample(*sample_slot, *sc)?;
            *sample_slot = out.sample;
        }
        Ok(())
    }

    pub fn process_stereo_linked_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), GateError> {
        if left.len() != right.len() {
            return Err(GateError::SliceLengthMismatch);
        }
        for (l_slot, r_slot) in left.iter_mut().zip(right.iter_mut()) {
            if !l_slot.is_finite() || !r_slot.is_finite() {
                return Err(GateError::NonFiniteInput);
            }
            let linked = abs_f64(*l_slot).max(abs_f64(*r_slot));
            let out = self.process_sample(*l_slot, linked)?;
            *l_slot = out.sample;
            *r_slot *= out.gain_linear;
        }
        Ok(())
    }

    fn step_attack(&mut self) {
        self.gain_linear =
            self.gate_attack_coeff * self.gain_linear + (1.0 - self.gate_attack_coeff);
        if self.gain_linear >= OPEN_SETTLE_LINEAR {
            self.gain_linear = 1.0;
            self.state = GateState::Open;
        } else {
            self.state = GateState::Attack;
        }
    }

    fn enter_hold_or_release(&mut self) {
        if self.hold_samples > 0 {
            self.hold_counter = self.hold_samples;
            self.state = GateState::Hold;
        } else {
            self.state = GateState::Release;
            self.step_release();
        }
    }

    fn step_release(&mut self) {
        self.gain_linear = self.gate_release_coeff * self.gain_linear
            + (1.0 - self.gate_release_coeff) * self.floor_linear;
        if self.gain_linear <= self.floor_linear + CLOSE_SETTLE_EPS {
            self.gain_linear = self.floor_linear;
            self.state = GateState::Closed;
            self.close_transitions = self.close_transitions.saturating_add(1);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MultiChannelGateBank {
    channels: [NoiseGateEnvelope; MAX_CHANNELS],
    channel_count: usize,
}

impl MultiChannelGateBank {
    pub fn new(config: GateConfig, channel_count: usize) -> Result<Self, GateError> {
        if channel_count == 0 || channel_count > MAX_CHANNELS {
            return Err(GateError::InvalidChannelCount);
        }
        let unit = NoiseGateEnvelope::new(config)?;
        Ok(Self {
            channels: [unit; MAX_CHANNELS],
            channel_count,
        })
    }

    pub fn channel_count(&self) -> usize {
        self.channel_count
    }

    pub fn reset(&mut self) {
        for ch in self.channels.iter_mut().take(self.channel_count) {
            ch.reset();
        }
    }

    pub fn reconfigure(&mut self, config: GateConfig) -> Result<(), GateError> {
        config.validate()?;
        for ch in self.channels.iter_mut().take(self.channel_count) {
            ch.reconfigure(config)?;
        }
        Ok(())
    }

    pub fn process_frame_linked(&mut self, frame: &mut [f64]) -> Result<f64, GateError> {
        if frame.len() != self.channel_count {
            return Err(GateError::SliceLengthMismatch);
        }
        let mut peak = 0.0;
        for sample in frame.iter() {
            if !sample.is_finite() {
                return Err(GateError::NonFiniteInput);
            }
            let mag = abs_f64(*sample);
            if mag > peak {
                peak = mag;
            }
        }
        let mut gain_out = 1.0;
        for (idx, sample_slot) in frame.iter_mut().enumerate() {
            let out = self.channels[idx].process_sample(*sample_slot, peak)?;
            *sample_slot = out.sample;
            if idx == 0 {
                gain_out = out.gain_linear;
            }
        }
        Ok(gain_out)
    }

    pub fn channel_telemetry(&self, index: usize) -> Result<GateTelemetry, GateError> {
        if index >= self.channel_count {
            return Err(GateError::ChannelIndexOutOfBounds);
        }
        Ok(self.channels[index].telemetry())
    }
}

#[cfg(test)]
mod tests;
