#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 1000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MAX_OUTPUT_GAIN: f32 = 4.0;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModulationMode {
    RingMod,
    UnipolarTremolo,
    BipolarAm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingModError {
    InvalidSampleRate,
    InvalidCarrierFrequency,
    InvalidDepth,
    InvalidMix,
    InvalidBias,
    InvalidPhaseOffset,
    InvalidOutputGain,
    InvalidSample,
    BufferLengthMismatch,
    OddInterleavedLength,
}

impl RingModError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于 1000.0 Hz 至 768000.0 Hz 之间",
            Self::InvalidCarrierFrequency => "载波频率必须为有限非负数且严格低于奈奎斯特频率",
            Self::InvalidDepth => "调制深度必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿混合比例必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidBias => "双极性偏置必须为有限数值且位于 -1.0 至 1.0 之间",
            Self::InvalidPhaseOffset => "相位偏移必须为有限数值",
            Self::InvalidOutputGain => "输出增益必须为有限非负数且不超过 4.0",
            Self::InvalidSample => "输入音频采样包含非有限数值",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for RingModError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for RingModError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingModConfig {
    pub sample_rate_hz: f64,
    pub carrier_freq_hz: f64,
    pub depth: f32,
    pub mix: f32,
    pub bipolar_bias: f32,
    pub phase_offset_turns: f64,
    pub stereo_phase_spread_turns: f64,
    pub output_gain: f32,
    pub mode: ModulationMode,
}

impl Default for RingModConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            carrier_freq_hz: 440.0,
            depth: 1.0,
            mix: 1.0,
            bipolar_bias: 0.0,
            phase_offset_turns: 0.0,
            stereo_phase_spread_turns: 0.0,
            output_gain: 1.0,
            mode: ModulationMode::RingMod,
        }
    }
}

impl RingModConfig {
    pub fn validate(&self) -> Result<(), RingModError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(RingModError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.carrier_freq_hz.is_finite()
            || self.carrier_freq_hz < 0.0
            || self.carrier_freq_hz >= nyquist
        {
            return Err(RingModError::InvalidCarrierFrequency);
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(RingModError::InvalidDepth);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(RingModError::InvalidMix);
        }
        if !self.bipolar_bias.is_finite() || self.bipolar_bias < -1.0 || self.bipolar_bias > 1.0 {
            return Err(RingModError::InvalidBias);
        }
        if !self.phase_offset_turns.is_finite() || !self.stereo_phase_spread_turns.is_finite() {
            return Err(RingModError::InvalidPhaseOffset);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(RingModError::InvalidOutputGain);
        }
        Ok(())
    }

    pub fn preset_ring_mod(sample_rate_hz: f64, carrier_freq_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            carrier_freq_hz,
            depth: 1.0,
            mix: 1.0,
            bipolar_bias: 0.0,
            phase_offset_turns: 0.0,
            stereo_phase_spread_turns: 0.0,
            output_gain: 1.0,
            mode: ModulationMode::RingMod,
        }
    }

    pub fn preset_tremolo(
        sample_rate_hz: f64,
        rate_hz: f64,
        depth: f32,
        stereo_spread_turns: f64,
    ) -> Self {
        Self {
            sample_rate_hz,
            carrier_freq_hz: rate_hz,
            depth,
            mix: 1.0,
            bipolar_bias: 1.0,
            phase_offset_turns: 0.0,
            stereo_phase_spread_turns: stereo_spread_turns,
            output_gain: 1.0,
            mode: ModulationMode::UnipolarTremolo,
        }
    }

    pub fn preset_bipolar_am(
        sample_rate_hz: f64,
        carrier_freq_hz: f64,
        depth: f32,
        bipolar_bias: f32,
        mix: f32,
    ) -> Self {
        Self {
            sample_rate_hz,
            carrier_freq_hz,
            depth,
            mix,
            bipolar_bias,
            phase_offset_turns: 0.0,
            stereo_phase_spread_turns: 0.0,
            output_gain: 1.0,
            mode: ModulationMode::BipolarAm,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingModMetrics {
    pub samples_processed: u64,
    pub peak_input: f32,
    pub peak_output: f32,
    pub peak_carrier: f32,
    pub rms_output: f32,
}

impl Default for RingModMetrics {
    fn default() -> Self {
        Self {
            samples_processed: 0,
            peak_input: 0.0,
            peak_output: 0.0,
            peak_carrier: 0.0,
            rms_output: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RingModCarrierProcessor {
    config: RingModConfig,
    phase_turns: f64,
    phase_inc_turns: f64,
    last_metrics: RingModMetrics,
}

impl RingModCarrierProcessor {
    pub fn new(config: RingModConfig) -> Result<Self, RingModError> {
        config.validate()?;
        let phase_inc_turns = config.carrier_freq_hz / config.sample_rate_hz;
        Ok(Self {
            config,
            phase_turns: 0.0,
            phase_inc_turns,
            last_metrics: RingModMetrics::default(),
        })
    }

    pub fn reset(&mut self) {
        self.phase_turns = 0.0;
        self.last_metrics = RingModMetrics::default();
    }

    pub fn config(&self) -> RingModConfig {
        self.config
    }

    pub fn update_config(&mut self, config: RingModConfig) -> Result<(), RingModError> {
        config.validate()?;
        self.config = config;
        self.phase_inc_turns = config.carrier_freq_hz / config.sample_rate_hz;
        Ok(())
    }

    pub fn set_carrier_frequency(&mut self, carrier_freq_hz: f64) -> Result<(), RingModError> {
        let nyquist = self.config.sample_rate_hz * 0.5;
        if !carrier_freq_hz.is_finite() || carrier_freq_hz < 0.0 || carrier_freq_hz >= nyquist {
            return Err(RingModError::InvalidCarrierFrequency);
        }
        self.config.carrier_freq_hz = carrier_freq_hz;
        self.phase_inc_turns = carrier_freq_hz / self.config.sample_rate_hz;
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f32) -> Result<(), RingModError> {
        if !depth.is_finite() || depth < 0.0 || depth > 1.0 {
            return Err(RingModError::InvalidDepth);
        }
        self.config.depth = depth;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), RingModError> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(RingModError::InvalidMix);
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_bipolar_bias(&mut self, bipolar_bias: f32) -> Result<(), RingModError> {
        if !bipolar_bias.is_finite() || bipolar_bias < -1.0 || bipolar_bias > 1.0 {
            return Err(RingModError::InvalidBias);
        }
        self.config.bipolar_bias = bipolar_bias;
        Ok(())
    }

    pub fn set_mode(&mut self, mode: ModulationMode) {
        self.config.mode = mode;
    }

    pub fn phase_turns(&self) -> f64 {
        self.phase_turns
    }

    pub fn phase_increment_turns(&self) -> f64 {
        self.phase_inc_turns
    }

    pub fn last_metrics(&self) -> RingModMetrics {
        self.last_metrics
    }

    pub fn sample_carrier_mono(&self) -> f32 {
        let phase = wrap_phase_01(self.phase_turns + self.config.phase_offset_turns);
        sin_turns_f64(phase) as f32
    }

    pub fn sample_carrier_stereo(&self) -> (f32, f32) {
        let left_phase = wrap_phase_01(self.phase_turns + self.config.phase_offset_turns);
        let right_phase = wrap_phase_01(left_phase + self.config.stereo_phase_spread_turns);
        (
            sin_turns_f64(left_phase) as f32,
            sin_turns_f64(right_phase) as f32,
        )
    }

    pub fn process_sample_mono(&mut self, input: f32) -> Result<f32, RingModError> {
        if !input.is_finite() {
            return Err(RingModError::InvalidSample);
        }
        let carrier = self.sample_carrier_mono();
        let output = self.apply_modulation(input, carrier);
        self.advance_phase();
        Ok(output)
    }

    pub fn process_sample_stereo(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), RingModError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(RingModError::InvalidSample);
        }
        let (carrier_l, carrier_r) = self.sample_carrier_stereo();
        let out_l = self.apply_modulation(left, carrier_l);
        let out_r = self.apply_modulation(right, carrier_r);
        self.advance_phase();
        Ok((out_l, out_r))
    }

    pub fn process_mono_in_place(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<RingModMetrics, RingModError> {
        let mut metrics = RingModMetrics::default();
        let mut energy = 0.0_f64;

        for sample in buffer.iter_mut() {
            let dry = *sample;
            if !dry.is_finite() {
                return Err(RingModError::InvalidSample);
            }
            let carrier = self.sample_carrier_mono();
            let wet = self.apply_modulation(dry, carrier);
            *sample = wet;
            self.advance_phase();

            metrics.samples_processed += 1;
            let abs_in = abs_f32(dry);
            let abs_out = abs_f32(wet);
            let abs_car = abs_f32(carrier);
            if abs_in > metrics.peak_input {
                metrics.peak_input = abs_in;
            }
            if abs_out > metrics.peak_output {
                metrics.peak_output = abs_out;
            }
            if abs_car > metrics.peak_carrier {
                metrics.peak_carrier = abs_car;
            }
            let out_f64 = wet as f64;
            energy += out_f64 * out_f64;
        }

        if metrics.samples_processed > 0 {
            metrics.rms_output = sqrt_f64(energy / (metrics.samples_processed as f64)) as f32;
        }
        self.last_metrics = metrics;
        Ok(metrics)
    }

    pub fn process_mono_slice(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<RingModMetrics, RingModError> {
        if input.len() != output.len() {
            return Err(RingModError::BufferLengthMismatch);
        }
        output.copy_from_slice(input);
        self.process_mono_in_place(output)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<RingModMetrics, RingModError> {
        if left.len() != right.len() {
            return Err(RingModError::BufferLengthMismatch);
        }
        let mut metrics = RingModMetrics::default();
        let mut energy = 0.0_f64;
        let mut total_scalars = 0_u64;

        for (l_slot, r_slot) in left.iter_mut().zip(right.iter_mut()) {
            let dry_l = *l_slot;
            let dry_r = *r_slot;
            if !dry_l.is_finite() || !dry_r.is_finite() {
                return Err(RingModError::InvalidSample);
            }
            let (car_l, car_r) = self.sample_carrier_stereo();
            let out_l = self.apply_modulation(dry_l, car_l);
            let out_r = self.apply_modulation(dry_r, car_r);
            *l_slot = out_l;
            *r_slot = out_r;
            self.advance_phase();

            metrics.samples_processed += 1;
            total_scalars += 2;
            let max_in = max_f32(abs_f32(dry_l), abs_f32(dry_r));
            let max_out = max_f32(abs_f32(out_l), abs_f32(out_r));
            let max_car = max_f32(abs_f32(car_l), abs_f32(car_r));
            if max_in > metrics.peak_input {
                metrics.peak_input = max_in;
            }
            if max_out > metrics.peak_output {
                metrics.peak_output = max_out;
            }
            if max_car > metrics.peak_carrier {
                metrics.peak_carrier = max_car;
            }
            let l64 = out_l as f64;
            let r64 = out_r as f64;
            energy += l64 * l64 + r64 * r64;
        }

        if total_scalars > 0 {
            metrics.rms_output = sqrt_f64(energy / (total_scalars as f64)) as f32;
        }
        self.last_metrics = metrics;
        Ok(metrics)
    }

    pub fn process_interleaved_stereo_in_place(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<RingModMetrics, RingModError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(RingModError::OddInterleavedLength);
        }
        let mut metrics = RingModMetrics::default();
        let mut energy = 0.0_f64;
        let mut total_scalars = 0_u64;

        for frame in buffer.chunks_exact_mut(2) {
            let dry_l = frame[0];
            let dry_r = frame[1];
            if !dry_l.is_finite() || !dry_r.is_finite() {
                return Err(RingModError::InvalidSample);
            }
            let (car_l, car_r) = self.sample_carrier_stereo();
            let out_l = self.apply_modulation(dry_l, car_l);
            let out_r = self.apply_modulation(dry_r, car_r);
            frame[0] = out_l;
            frame[1] = out_r;
            self.advance_phase();

            metrics.samples_processed += 1;
            total_scalars += 2;
            let max_in = max_f32(abs_f32(dry_l), abs_f32(dry_r));
            let max_out = max_f32(abs_f32(out_l), abs_f32(out_r));
            let max_car = max_f32(abs_f32(car_l), abs_f32(car_r));
            if max_in > metrics.peak_input {
                metrics.peak_input = max_in;
            }
            if max_out > metrics.peak_output {
                metrics.peak_output = max_out;
            }
            if max_car > metrics.peak_carrier {
                metrics.peak_carrier = max_car;
            }
            let l64 = out_l as f64;
            let r64 = out_r as f64;
            energy += l64 * l64 + r64 * r64;
        }

        if total_scalars > 0 {
            metrics.rms_output = sqrt_f64(energy / (total_scalars as f64)) as f32;
        }
        self.last_metrics = metrics;
        Ok(metrics)
    }

    fn apply_modulation(&self, dry: f32, carrier: f32) -> f32 {
        let depth = self.config.depth;
        let mod_gain = match self.config.mode {
            ModulationMode::RingMod => (1.0 - depth) + depth * carrier,
            ModulationMode::UnipolarTremolo => {
                let unipolar = 0.5 * (1.0 + carrier);
                (1.0 - depth) + depth * unipolar
            }
            ModulationMode::BipolarAm => {
                let bias = self.config.bipolar_bias;
                let denom = abs_f32(bias) + depth;
                let raw = bias + depth * carrier;
                if denom <= f32::EPSILON {
                    1.0
                } else {
                    raw / denom
                }
            }
        };
        let wet = dry * mod_gain;
        let mix = self.config.mix;
        let blended = dry * (1.0 - mix) + wet * mix;
        blended * self.config.output_gain
    }

    fn advance_phase(&mut self) {
        self.phase_turns = wrap_phase_01(self.phase_turns + self.phase_inc_turns);
    }
}

pub fn wrap_phase_01(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let frac = phase - (phase as i64 as f64);
    if frac < 0.0 {
        let wrapped = frac + 1.0;
        if wrapped >= 1.0 { 0.0 } else { wrapped }
    } else if frac >= 1.0 {
        0.0
    } else {
        frac
    }
}

pub fn sin_turns_f64(turns: f64) -> f64 {
    let t = wrap_phase_01(turns);
    let angle = t * TAU;
    let reduced = if angle <= HALF_PI {
        angle
    } else if angle <= PI {
        PI - angle
    } else if angle <= PI + HALF_PI {
        PI - angle
    } else {
        angle - TAU
    };
    sin_reduced_f64(reduced)
}

pub fn cos_turns_f64(turns: f64) -> f64 {
    sin_turns_f64(turns + 0.25)
}

fn sin_reduced_f64(x: f64) -> f64 {
    let x2 = x * x;
    let x3 = x * x2;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    let x11 = x9 * x2;
    let x13 = x11 * x2;
    let x15 = x13 * x2;
    let x17 = x15 * x2;
    x - x3 / 6.0 + x5 / 120.0 - x7 / 5040.0 + x9 / 362_880.0 - x11 / 39_916_800.0
        + x13 / 6_227_020_800.0
        - x15 / 1_307_674_368_000.0
        + x17 / 355_687_428_096_000.0
}

fn abs_f32(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

fn sqrt_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let mut guess = if value >= 1.0 { value * 0.5 } else { 1.0 };
    let mut i = 0_u8;
    while i < 16 {
        let next = 0.5 * (guess + value / guess);
        if next == guess {
            break;
        }
        guess = next;
        i += 1;
    }
    guess
}

#[cfg(test)]
mod tests;
