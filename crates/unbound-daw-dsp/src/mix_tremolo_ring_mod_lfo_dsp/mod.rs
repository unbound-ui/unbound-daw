#![cfg_attr(not(test), no_std)]

use core::f32::consts::PI;

const MIN_RATE_HZ: f32 = 0.01;
const MAX_RATE_HZ: f32 = 50.0;
const MIN_CARRIER_HZ: f32 = 1.0;
const MAX_STEREO_PHASE_DEG: f32 = 360.0;
const MIN_SYMMETRY: f32 = 0.05;
const MAX_SYMMETRY: f32 = 0.95;
const MAX_SMOOTHING_MS: f32 = 500.0;
const MAX_OUTPUT_GAIN: f32 = 4.0;
const INITIAL_RNG_STATE: u32 = 0x5F37_59DF;
const HALF_PI: f32 = PI * 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TremoloRingModError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidDepth,
    InvalidMix,
    InvalidStereoPhaseDeg,
    InvalidSymmetry,
    InvalidSmoothingMs,
    InvalidCarrierFreqHz,
    InvalidDrive,
    InvalidOutputGain,
    InvalidTempoBpm,
    BufferLengthMismatch,
}

impl TremoloRingModError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数",
            Self::InvalidRateHz => "调制频率超出有效范围（0.01 至 50.0 Hz）",
            Self::InvalidDepth => "调制深度必须在 0.0 到 1.0 之间",
            Self::InvalidMix => "干湿比必须在 0.0 到 1.0 之间",
            Self::InvalidStereoPhaseDeg => "立体声相位差必须在 0.0 到 360.0 度之间",
            Self::InvalidSymmetry => "波形对称度必须在 0.05 到 0.95 之间",
            Self::InvalidSmoothingMs => "平滑时间必须在 0.0 到 500.0 毫秒之间",
            Self::InvalidCarrierFreqHz => "载波频率超出有效范围且需低于奈奎斯特频率",
            Self::InvalidDrive => "驱动强度必须在 0.0 到 1.0 之间",
            Self::InvalidOutputGain => "输出增益必须在 0.0 到 4.0 之间",
            Self::InvalidTempoBpm => "速度 BPM 必须为有限正数",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleAndHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationMode {
    Tremolo,
    RingMod,
    AutoPan,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    EighthTriplet,
    DottedEighth,
}

impl SyncDivision {
    pub fn beats(&self) -> f32 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::DottedEighth => 0.75,
        }
    }

    pub fn to_hz(&self, tempo_bpm: f32) -> Result<f32, TremoloRingModError> {
        if !tempo_bpm.is_finite() || tempo_bpm <= 0.0 {
            return Err(TremoloRingModError::InvalidTempoBpm);
        }
        let hz = (tempo_bpm / 60.0) / self.beats();
        if !(MIN_RATE_HZ..=MAX_RATE_HZ).contains(&hz) {
            return Err(TremoloRingModError::InvalidRateHz);
        }
        Ok(hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TremoloRingModConfig {
    pub sample_rate: f32,
    pub mode: ModulationMode,
    pub waveform: LfoWaveform,
    pub rate_hz: f32,
    pub carrier_freq_hz: f32,
    pub depth: f32,
    pub mix: f32,
    pub stereo_phase_deg: f32,
    pub symmetry: f32,
    pub drive: f32,
    pub smoothing_ms: f32,
    pub output_gain: f32,
}

impl TremoloRingModConfig {
    pub fn new(sample_rate: f32) -> Result<Self, TremoloRingModError> {
        let config = Self {
            sample_rate,
            mode: ModulationMode::Tremolo,
            waveform: LfoWaveform::Sine,
            rate_hz: 4.0,
            carrier_freq_hz: 220.0,
            depth: 0.5,
            mix: 1.0,
            stereo_phase_deg: 0.0,
            symmetry: 0.5,
            drive: 0.0,
            smoothing_ms: 10.0,
            output_gain: 1.0,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), TremoloRingModError> {
        if !self.sample_rate.is_finite() || self.sample_rate <= 0.0 {
            return Err(TremoloRingModError::InvalidSampleRate);
        }
        if !self.rate_hz.is_finite() || !(MIN_RATE_HZ..=MAX_RATE_HZ).contains(&self.rate_hz) {
            return Err(TremoloRingModError::InvalidRateHz);
        }
        let nyquist = self.sample_rate * 0.5;
        if !self.carrier_freq_hz.is_finite()
            || self.carrier_freq_hz < MIN_CARRIER_HZ
            || self.carrier_freq_hz >= nyquist
        {
            return Err(TremoloRingModError::InvalidCarrierFreqHz);
        }
        if !self.depth.is_finite() || !(0.0..=1.0).contains(&self.depth) {
            return Err(TremoloRingModError::InvalidDepth);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(TremoloRingModError::InvalidMix);
        }
        if !self.stereo_phase_deg.is_finite()
            || !(0.0..=MAX_STEREO_PHASE_DEG).contains(&self.stereo_phase_deg)
        {
            return Err(TremoloRingModError::InvalidStereoPhaseDeg);
        }
        if !self.symmetry.is_finite() || !(MIN_SYMMETRY..=MAX_SYMMETRY).contains(&self.symmetry) {
            return Err(TremoloRingModError::InvalidSymmetry);
        }
        if !self.drive.is_finite() || !(0.0..=1.0).contains(&self.drive) {
            return Err(TremoloRingModError::InvalidDrive);
        }
        if !self.smoothing_ms.is_finite() || !(0.0..=MAX_SMOOTHING_MS).contains(&self.smoothing_ms)
        {
            return Err(TremoloRingModError::InvalidSmoothingMs);
        }
        if !self.output_gain.is_finite() || !(0.0..=MAX_OUTPUT_GAIN).contains(&self.output_gain) {
            return Err(TremoloRingModError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrame {
    pub left: f32,
    pub right: f32,
}

impl StereoFrame {
    pub fn zero() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }

    pub fn mono(value: f32) -> Self {
        Self {
            left: value,
            right: value,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoSnapshot {
    pub phase_left: f32,
    pub phase_right: f32,
    pub value_left: f32,
    pub value_right: f32,
    pub carrier_left: f32,
    pub carrier_right: f32,
}

#[derive(Debug, Clone)]
pub struct TremoloRingModProcessor {
    config: TremoloRingModConfig,
    lfo_phase: f32,
    carrier_phase: f32,
    smooth_coeff: f32,
    smoothed_depth: f32,
    smoothed_mix: f32,
    smoothed_rate_hz: f32,
    smoothed_carrier_hz: f32,
    smoothed_output_gain: f32,
    rng_state: u32,
    prev_phase_left: f32,
    prev_phase_right: f32,
    held_left: f32,
    held_right: f32,
    last_snapshot: LfoSnapshot,
}

impl TremoloRingModProcessor {
    pub fn new(config: TremoloRingModConfig) -> Result<Self, TremoloRingModError> {
        config.validate()?;
        let mut processor = Self {
            config,
            lfo_phase: 0.0,
            carrier_phase: 0.0,
            smooth_coeff: compute_smoothing_coeff(config.sample_rate, config.smoothing_ms),
            smoothed_depth: config.depth,
            smoothed_mix: config.mix,
            smoothed_rate_hz: config.rate_hz,
            smoothed_carrier_hz: config.carrier_freq_hz,
            smoothed_output_gain: config.output_gain,
            rng_state: INITIAL_RNG_STATE,
            prev_phase_left: 0.0,
            prev_phase_right: wrap_phase(config.stereo_phase_deg / MAX_STEREO_PHASE_DEG),
            held_left: 0.0,
            held_right: 0.0,
            last_snapshot: LfoSnapshot {
                phase_left: 0.0,
                phase_right: wrap_phase(config.stereo_phase_deg / MAX_STEREO_PHASE_DEG),
                value_left: 0.0,
                value_right: 0.0,
                carrier_left: 0.0,
                carrier_right: 0.0,
            },
        };
        processor.held_left = processor.next_random_bipolar();
        processor.held_right = processor.next_random_bipolar();
        Ok(processor)
    }

    pub fn update_config(
        &mut self,
        config: TremoloRingModConfig,
    ) -> Result<(), TremoloRingModError> {
        config.validate()?;
        self.config = config;
        self.smooth_coeff = compute_smoothing_coeff(config.sample_rate, config.smoothing_ms);
        Ok(())
    }

    pub fn set_tempo_sync(
        &mut self,
        tempo_bpm: f32,
        division: SyncDivision,
    ) -> Result<f32, TremoloRingModError> {
        let rate_hz = division.to_hz(tempo_bpm)?;
        self.config.rate_hz = rate_hz;
        Ok(rate_hz)
    }

    pub fn reset(&mut self) {
        self.lfo_phase = 0.0;
        self.carrier_phase = 0.0;
        self.smoothed_depth = self.config.depth;
        self.smoothed_mix = self.config.mix;
        self.smoothed_rate_hz = self.config.rate_hz;
        self.smoothed_carrier_hz = self.config.carrier_freq_hz;
        self.smoothed_output_gain = self.config.output_gain;
        self.rng_state = INITIAL_RNG_STATE;
        self.prev_phase_left = 0.0;
        self.prev_phase_right = wrap_phase(self.config.stereo_phase_deg / MAX_STEREO_PHASE_DEG);
        self.held_left = self.next_random_bipolar();
        self.held_right = self.next_random_bipolar();
        self.last_snapshot = LfoSnapshot {
            phase_left: 0.0,
            phase_right: self.prev_phase_right,
            value_left: 0.0,
            value_right: 0.0,
            carrier_left: 0.0,
            carrier_right: 0.0,
        };
    }

    pub fn reset_phase(&mut self, phase: f32) {
        let wrapped = wrap_phase(phase);
        self.lfo_phase = wrapped;
        self.carrier_phase = wrapped;
        self.prev_phase_left = wrapped;
        self.prev_phase_right =
            wrap_phase(wrapped + self.config.stereo_phase_deg / MAX_STEREO_PHASE_DEG);
    }

    pub fn config(&self) -> TremoloRingModConfig {
        self.config
    }

    pub fn last_snapshot(&self) -> LfoSnapshot {
        self.last_snapshot
    }

    pub fn process_sample(&mut self, input: StereoFrame) -> StereoFrame {
        let in_l = sanitize_sample(input.left);
        let in_r = sanitize_sample(input.right);

        self.smoothed_depth =
            smooth_step(self.smoothed_depth, self.config.depth, self.smooth_coeff);
        self.smoothed_mix = smooth_step(self.smoothed_mix, self.config.mix, self.smooth_coeff);
        self.smoothed_rate_hz = smooth_step(
            self.smoothed_rate_hz,
            self.config.rate_hz,
            self.smooth_coeff,
        );
        self.smoothed_carrier_hz = smooth_step(
            self.smoothed_carrier_hz,
            self.config.carrier_freq_hz,
            self.smooth_coeff,
        );
        self.smoothed_output_gain = smooth_step(
            self.smoothed_output_gain,
            self.config.output_gain,
            self.smooth_coeff,
        );

        let stereo_offset = self.config.stereo_phase_deg / MAX_STEREO_PHASE_DEG;
        let phase_l = self.lfo_phase;
        let phase_r = wrap_phase(phase_l + stereo_offset);

        if phase_l < self.prev_phase_left {
            self.held_left = self.next_random_bipolar();
        }
        if phase_r < self.prev_phase_right {
            self.held_right = self.next_random_bipolar();
        }
        self.prev_phase_left = phase_l;
        self.prev_phase_right = phase_r;

        let lfo_l = evaluate_waveform(
            self.config.waveform,
            phase_l,
            self.config.symmetry,
            self.held_left,
        );
        let lfo_r = evaluate_waveform(
            self.config.waveform,
            phase_r,
            self.config.symmetry,
            self.held_right,
        );

        let c_phase_l = self.carrier_phase;
        let c_phase_r = wrap_phase(c_phase_l + stereo_offset);
        let carrier_l = sin_turns(c_phase_l);
        let carrier_r = sin_turns(c_phase_r);

        let depth = self.smoothed_depth;
        let (wet_l, wet_r) = match self.config.mode {
            ModulationMode::Tremolo => {
                let gain_l = 1.0 - depth * (0.5 * (1.0 - lfo_l));
                let gain_r = 1.0 - depth * (0.5 * (1.0 - lfo_r));
                (in_l * gain_l, in_r * gain_r)
            }
            ModulationMode::RingMod => {
                let mod_l = apply_diode_drive(in_l * carrier_l, self.config.drive);
                let mod_r = apply_diode_drive(in_r * carrier_r, self.config.drive);
                (
                    in_l * (1.0 - depth) + mod_l * depth,
                    in_r * (1.0 - depth) + mod_r * depth,
                )
            }
            ModulationMode::AutoPan => {
                let mono = 0.5 * (in_l + in_r);
                let pan = 0.5 * (1.0 + lfo_l * depth);
                let angle = pan * HALF_PI;
                (
                    mono * cos_turns(angle / (2.0 * PI)),
                    mono * sin_turns(angle / (2.0 * PI)),
                )
            }
            ModulationMode::Hybrid => {
                let env_l = 1.0 - depth * (0.5 * (1.0 - lfo_l));
                let env_r = 1.0 - depth * (0.5 * (1.0 - lfo_r));
                let rm_l = apply_diode_drive(in_l * carrier_l, self.config.drive);
                let rm_r = apply_diode_drive(in_r * carrier_r, self.config.drive);
                let blended_l = 0.5 * (in_l * env_l + rm_l * env_l);
                let blended_r = 0.5 * (in_r * env_r + rm_r * env_r);
                (
                    in_l * (1.0 - depth) + blended_l * depth,
                    in_r * (1.0 - depth) + blended_r * depth,
                )
            }
        };

        let mix = self.smoothed_mix;
        let gain = self.smoothed_output_gain;
        let out_l = sanitize_sample((in_l * (1.0 - mix) + wet_l * mix) * gain);
        let out_r = sanitize_sample((in_r * (1.0 - mix) + wet_r * mix) * gain);

        self.last_snapshot = LfoSnapshot {
            phase_left: phase_l,
            phase_right: phase_r,
            value_left: lfo_l,
            value_right: lfo_r,
            carrier_left: carrier_l,
            carrier_right: carrier_r,
        };

        self.lfo_phase =
            wrap_phase(self.lfo_phase + self.smoothed_rate_hz / self.config.sample_rate);
        self.carrier_phase =
            wrap_phase(self.carrier_phase + self.smoothed_carrier_hz / self.config.sample_rate);

        StereoFrame {
            left: out_l,
            right: out_r,
        }
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let out = self.process_sample(StereoFrame::mono(input));
        0.5 * (out.left + out.right)
    }

    pub fn process_stereo_buffers(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), TremoloRingModError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(TremoloRingModError::BufferLengthMismatch);
        }
        for i in 0..len {
            let frame = self.process_sample(StereoFrame {
                left: in_l[i],
                right: in_r[i],
            });
            out_l[i] = frame.left;
            out_r[i] = frame.right;
        }
        Ok(())
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TremoloRingModError> {
        let len = left.len();
        if right.len() != len {
            return Err(TremoloRingModError::BufferLengthMismatch);
        }
        for i in 0..len {
            let frame = self.process_sample(StereoFrame {
                left: left[i],
                right: right[i],
            });
            left[i] = frame.left;
            right[i] = frame.right;
        }
        Ok(())
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
    }

    fn next_random_bipolar(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        let norm = (x as f32) / (u32::MAX as f32);
        norm * 2.0 - 1.0
    }
}

pub fn wrap_phase(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let frac = phase - floor_f32(phase);
    if frac >= 1.0 || frac < 0.0 { 0.0 } else { frac }
}

pub fn sin_turns(phase: f32) -> f32 {
    let p = wrap_phase(phase);
    let (quarter, sign) = if p < 0.25 {
        (p, 1.0)
    } else if p < 0.5 {
        (0.5 - p, 1.0)
    } else if p < 0.75 {
        (p - 0.5, -1.0)
    } else {
        (1.0 - p, -1.0)
    };
    let x = quarter * (2.0 * PI);
    let x2 = x * x;
    let poly = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0)))));
    (poly * sign).clamp(-1.0, 1.0)
}

pub fn cos_turns(phase: f32) -> f32 {
    sin_turns(phase + 0.25)
}

pub fn tanh_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-3.0, 3.0);
    let x2 = clamped * clamped;
    (clamped * (27.0 + x2) / (27.0 + 9.0 * x2)).clamp(-1.0, 1.0)
}

pub fn evaluate_waveform(waveform: LfoWaveform, phase: f32, symmetry: f32, held_value: f32) -> f32 {
    let p = wrap_phase(phase);
    let sym = symmetry.clamp(MIN_SYMMETRY, MAX_SYMMETRY);
    match waveform {
        LfoWaveform::Sine => {
            let shaped = if p < sym {
                0.5 * (p / sym)
            } else {
                0.5 + 0.5 * ((p - sym) / (1.0 - sym))
            };
            sin_turns(shaped)
        }
        LfoWaveform::Triangle => {
            let raw = if p < sym {
                p / sym
            } else {
                1.0 - (p - sym) / (1.0 - sym)
            };
            raw * 2.0 - 1.0
        }
        LfoWaveform::SawUp => (p * 2.0 - 1.0).clamp(-1.0, 1.0),
        LfoWaveform::SawDown => (1.0 - p * 2.0).clamp(-1.0, 1.0),
        LfoWaveform::Square => {
            if p < sym {
                1.0
            } else {
                -1.0
            }
        }
        LfoWaveform::SampleAndHold => held_value.clamp(-1.0, 1.0),
    }
}

fn apply_diode_drive(sample: f32, drive: f32) -> f32 {
    if drive <= 0.0 {
        return sample;
    }
    let gain = 1.0 + drive * 3.0;
    let saturated = tanh_approx(sample * gain);
    sample * (1.0 - drive) + saturated * drive
}

fn compute_smoothing_coeff(sample_rate: f32, smoothing_ms: f32) -> f32 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let samples = sample_rate * smoothing_ms * 0.001;
    if samples <= 1.0 {
        1.0
    } else {
        (1.0 / samples).clamp(0.0001, 1.0)
    }
}

fn smooth_step(current: f32, target: f32, coeff: f32) -> f32 {
    current + (target - current) * coeff
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

fn floor_f32(x: f32) -> f32 {
    let truncated = x as i64 as f32;
    if truncated > x {
        truncated - 1.0
    } else {
        truncated
    }
}

#[cfg(test)]
mod tests;
