#![cfg_attr(not(test), no_std)]

use core::fmt;
use core::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

const DELAY_LINE_CAPACITY: usize = 8192;
const DELAY_LINE_MASK: usize = DELAY_LINE_CAPACITY - 1;
const MIN_DELAY_SAMPLES: f32 = 2.0;
const MAX_SAFE_DELAY_MARGIN: f32 = 8.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const MAX_OUTPUT_ABS: f32 = 4.0;
const TAU_F64: f64 = core::f64::consts::TAU;
const ONE_THIRD: f64 = 1.0 / 3.0;
const TWO_THIRDS: f64 = 2.0 / 3.0;
const PHASE_GAIN_NORMALIZATION: f32 = 1.0 / 3.0;
const PAN_LEFT_GAINS: [f32; 3] = [1.0, 0.5, 0.12];
const PAN_RIGHT_GAINS: [f32; 3] = [0.12, 0.5, 1.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriPhaseBbdError {
    InvalidSampleRate,
    InvalidLfoRate,
    InvalidBaseDelay,
    InvalidDepth,
    InvalidFeedback,
    InvalidWetMix,
    InvalidBbdDrive,
    InvalidAntiAliasCutoff,
    InvalidHighPassCutoff,
    InvalidStereoWidth,
    InvalidCompanderAmount,
    DelayExceedsCapacity,
    BufferLengthMismatch,
    NonFiniteParameter,
}

impl TriPhaseBbdError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须位于 8000 Hz 至 192000 Hz 之间",
            Self::InvalidLfoRate => "LFO 速率无效，必须位于 0.05 Hz 至 10.0 Hz 之间",
            Self::InvalidBaseDelay => "基础延迟无效，必须位于 2.0 ms 至 40.0 ms 之间",
            Self::InvalidDepth => "调制深度无效，必须位于 0.0 ms 至 15.0 ms 之间",
            Self::InvalidFeedback => "反馈系数无效，必须位于 -0.85 至 0.85 之间",
            Self::InvalidWetMix => "湿声混合比无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidBbdDrive => "BBD 饱和驱动量无效，必须位于 0.0 至 2.0 之间",
            Self::InvalidAntiAliasCutoff => {
                "抗混叠低通截止频率无效，必须位于 500 Hz 至 18000 Hz 之间"
            }
            Self::InvalidHighPassCutoff => "高通截止频率无效，必须位于 20 Hz 至 600 Hz 之间",
            Self::InvalidStereoWidth => "立体声宽度无效，必须位于 0.0 至 1.5 之间",
            Self::InvalidCompanderAmount => "压扩器强度无效，必须位于 0.0 至 1.0 之间",
            Self::DelayExceedsCapacity => "最大调制延迟超出环形缓冲容量",
            Self::BufferLengthMismatch => "输入与输出音频缓冲长度不一致",
            Self::NonFiniteParameter => "参数包含 NaN 或无穷大数值",
        }
    }
}

impl fmt::Display for TriPhaseBbdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum InterpolationMode {
    Linear = 0,
    CubicHermite = 1,
    AllpassThiran = 2,
}

impl InterpolationMode {
    fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::CubicHermite,
            2 => Self::AllpassThiran,
            _ => Self::Linear,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum LfoWaveform {
    Sine = 0,
    Triangle = 1,
    SoftRounded = 2,
}

impl LfoWaveform {
    fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Triangle,
            2 => Self::SoftRounded,
            _ => Self::Sine,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdVoicePhase {
    Phase0,
    Phase120,
    Phase240,
}

impl BbdVoicePhase {
    pub fn offset_turns(self) -> f64 {
        match self {
            Self::Phase0 => 0.0,
            Self::Phase120 => ONE_THIRD,
            Self::Phase240 => TWO_THIRDS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriPhaseBbdParams {
    pub sample_rate_hz: f32,
    pub lfo_rate_hz: f32,
    pub base_delay_ms: f32,
    pub depth_ms: f32,
    pub feedback: f32,
    pub wet_mix: f32,
    pub bbd_drive: f32,
    pub anti_alias_hz: f32,
    pub high_pass_hz: f32,
    pub stereo_width: f32,
    pub compander_amount: f32,
    pub interpolation: InterpolationMode,
    pub waveform: LfoWaveform,
}

impl TriPhaseBbdParams {
    pub fn classic_tri_stereo(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            lfo_rate_hz: 0.65,
            base_delay_ms: 11.5,
            depth_ms: 3.8,
            feedback: 0.22,
            wet_mix: 0.55,
            bbd_drive: 0.45,
            anti_alias_hz: 7200.0,
            high_pass_hz: 110.0,
            stereo_width: 1.15,
            compander_amount: 0.5,
            interpolation: InterpolationMode::CubicHermite,
            waveform: LfoWaveform::SoftRounded,
        }
    }

    pub fn subtle_ensemble(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            lfo_rate_hz: 0.42,
            base_delay_ms: 9.0,
            depth_ms: 2.1,
            feedback: 0.10,
            wet_mix: 0.40,
            bbd_drive: 0.20,
            anti_alias_hz: 9500.0,
            high_pass_hz: 90.0,
            stereo_width: 0.90,
            compander_amount: 0.35,
            interpolation: InterpolationMode::AllpassThiran,
            waveform: LfoWaveform::Sine,
        }
    }

    pub fn wide_analog_pad(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            lfo_rate_hz: 0.28,
            base_delay_ms: 15.0,
            depth_ms: 6.2,
            feedback: 0.35,
            wet_mix: 0.65,
            bbd_drive: 0.85,
            anti_alias_hz: 5200.0,
            high_pass_hz: 140.0,
            stereo_width: 1.35,
            compander_amount: 0.65,
            interpolation: InterpolationMode::CubicHermite,
            waveform: LfoWaveform::Triangle,
        }
    }

    pub fn validate(&self) -> Result<(), TriPhaseBbdError> {
        let all_finite = self.sample_rate_hz.is_finite()
            && self.lfo_rate_hz.is_finite()
            && self.base_delay_ms.is_finite()
            && self.depth_ms.is_finite()
            && self.feedback.is_finite()
            && self.wet_mix.is_finite()
            && self.bbd_drive.is_finite()
            && self.anti_alias_hz.is_finite()
            && self.high_pass_hz.is_finite()
            && self.stereo_width.is_finite()
            && self.compander_amount.is_finite();
        if !all_finite {
            return Err(TriPhaseBbdError::NonFiniteParameter);
        }
        if !(8000.0..=192_000.0).contains(&self.sample_rate_hz) {
            return Err(TriPhaseBbdError::InvalidSampleRate);
        }
        if !(0.05..=10.0).contains(&self.lfo_rate_hz) {
            return Err(TriPhaseBbdError::InvalidLfoRate);
        }
        if !(2.0..=40.0).contains(&self.base_delay_ms) {
            return Err(TriPhaseBbdError::InvalidBaseDelay);
        }
        if !(0.0..=15.0).contains(&self.depth_ms) {
            return Err(TriPhaseBbdError::InvalidDepth);
        }
        if !(-0.85..=0.85).contains(&self.feedback) {
            return Err(TriPhaseBbdError::InvalidFeedback);
        }
        if !(0.0..=1.0).contains(&self.wet_mix) {
            return Err(TriPhaseBbdError::InvalidWetMix);
        }
        if !(0.0..=2.0).contains(&self.bbd_drive) {
            return Err(TriPhaseBbdError::InvalidBbdDrive);
        }
        if !(500.0..=18_000.0).contains(&self.anti_alias_hz) {
            return Err(TriPhaseBbdError::InvalidAntiAliasCutoff);
        }
        if !(20.0..=600.0).contains(&self.high_pass_hz) {
            return Err(TriPhaseBbdError::InvalidHighPassCutoff);
        }
        if !(0.0..=1.5).contains(&self.stereo_width) {
            return Err(TriPhaseBbdError::InvalidStereoWidth);
        }
        if !(0.0..=1.0).contains(&self.compander_amount) {
            return Err(TriPhaseBbdError::InvalidCompanderAmount);
        }
        let max_delay_samples = (self.base_delay_ms + self.depth_ms) * 0.001 * self.sample_rate_hz;
        let usable_capacity = (DELAY_LINE_CAPACITY as f32) - MAX_SAFE_DELAY_MARGIN;
        if max_delay_samples > usable_capacity {
            return Err(TriPhaseBbdError::DelayExceedsCapacity);
        }
        Ok(())
    }
}

pub struct LockFreeParamBank {
    epoch: AtomicU64,
    sample_rate_bits: AtomicU32,
    lfo_rate_bits: AtomicU32,
    base_delay_bits: AtomicU32,
    depth_bits: AtomicU32,
    feedback_bits: AtomicU32,
    wet_mix_bits: AtomicU32,
    bbd_drive_bits: AtomicU32,
    anti_alias_bits: AtomicU32,
    high_pass_bits: AtomicU32,
    stereo_width_bits: AtomicU32,
    compander_bits: AtomicU32,
    interpolation: AtomicU8,
    waveform: AtomicU8,
}

impl LockFreeParamBank {
    pub fn new(initial: TriPhaseBbdParams) -> Result<Self, TriPhaseBbdError> {
        initial.validate()?;
        Ok(Self {
            epoch: AtomicU64::new(1),
            sample_rate_bits: AtomicU32::new(initial.sample_rate_hz.to_bits()),
            lfo_rate_bits: AtomicU32::new(initial.lfo_rate_hz.to_bits()),
            base_delay_bits: AtomicU32::new(initial.base_delay_ms.to_bits()),
            depth_bits: AtomicU32::new(initial.depth_ms.to_bits()),
            feedback_bits: AtomicU32::new(initial.feedback.to_bits()),
            wet_mix_bits: AtomicU32::new(initial.wet_mix.to_bits()),
            bbd_drive_bits: AtomicU32::new(initial.bbd_drive.to_bits()),
            anti_alias_bits: AtomicU32::new(initial.anti_alias_hz.to_bits()),
            high_pass_bits: AtomicU32::new(initial.high_pass_hz.to_bits()),
            stereo_width_bits: AtomicU32::new(initial.stereo_width.to_bits()),
            compander_bits: AtomicU32::new(initial.compander_amount.to_bits()),
            interpolation: AtomicU8::new(initial.interpolation as u8),
            waveform: AtomicU8::new(initial.waveform as u8),
        })
    }

    pub fn store_params(&self, params: TriPhaseBbdParams) -> Result<u64, TriPhaseBbdError> {
        params.validate()?;
        self.sample_rate_bits
            .store(params.sample_rate_hz.to_bits(), Ordering::Relaxed);
        self.lfo_rate_bits
            .store(params.lfo_rate_hz.to_bits(), Ordering::Relaxed);
        self.base_delay_bits
            .store(params.base_delay_ms.to_bits(), Ordering::Relaxed);
        self.depth_bits
            .store(params.depth_ms.to_bits(), Ordering::Relaxed);
        self.feedback_bits
            .store(params.feedback.to_bits(), Ordering::Relaxed);
        self.wet_mix_bits
            .store(params.wet_mix.to_bits(), Ordering::Relaxed);
        self.bbd_drive_bits
            .store(params.bbd_drive.to_bits(), Ordering::Relaxed);
        self.anti_alias_bits
            .store(params.anti_alias_hz.to_bits(), Ordering::Relaxed);
        self.high_pass_bits
            .store(params.high_pass_hz.to_bits(), Ordering::Relaxed);
        self.stereo_width_bits
            .store(params.stereo_width.to_bits(), Ordering::Relaxed);
        self.compander_bits
            .store(params.compander_amount.to_bits(), Ordering::Relaxed);
        self.interpolation
            .store(params.interpolation as u8, Ordering::Relaxed);
        self.waveform
            .store(params.waveform as u8, Ordering::Relaxed);
        let prev = self.epoch.fetch_add(1, Ordering::Release);
        Ok(prev.wrapping_add(1))
    }

    pub fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::Acquire)
    }

    pub fn load_if_changed(&self, current_epoch: u64) -> Option<(u64, TriPhaseBbdParams)> {
        let latest = self.epoch.load(Ordering::Acquire);
        if latest == current_epoch {
            return None;
        }
        let params = TriPhaseBbdParams {
            sample_rate_hz: f32::from_bits(self.sample_rate_bits.load(Ordering::Relaxed)),
            lfo_rate_hz: f32::from_bits(self.lfo_rate_bits.load(Ordering::Relaxed)),
            base_delay_ms: f32::from_bits(self.base_delay_bits.load(Ordering::Relaxed)),
            depth_ms: f32::from_bits(self.depth_bits.load(Ordering::Relaxed)),
            feedback: f32::from_bits(self.feedback_bits.load(Ordering::Relaxed)),
            wet_mix: f32::from_bits(self.wet_mix_bits.load(Ordering::Relaxed)),
            bbd_drive: f32::from_bits(self.bbd_drive_bits.load(Ordering::Relaxed)),
            anti_alias_hz: f32::from_bits(self.anti_alias_bits.load(Ordering::Relaxed)),
            high_pass_hz: f32::from_bits(self.high_pass_bits.load(Ordering::Relaxed)),
            stereo_width: f32::from_bits(self.stereo_width_bits.load(Ordering::Relaxed)),
            compander_amount: f32::from_bits(self.compander_bits.load(Ordering::Relaxed)),
            interpolation: InterpolationMode::from_u8(self.interpolation.load(Ordering::Relaxed)),
            waveform: LfoWaveform::from_u8(self.waveform.load(Ordering::Relaxed)),
        };
        if params.validate().is_ok() {
            Some((latest, params))
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriPhaseBbdTelemetry {
    pub frames_processed: u64,
    pub peak_output_abs: f32,
    pub mean_delay_samples: f32,
    pub last_lfo_phases: [f32; 3],
    pub active_epoch: u64,
    pub non_finite_clamps: u64,
}

impl Default for TriPhaseBbdTelemetry {
    fn default() -> Self {
        Self {
            frames_processed: 0,
            peak_output_abs: 0.0,
            mean_delay_samples: 0.0,
            last_lfo_phases: [0.0; 3],
            active_epoch: 0,
            non_finite_clamps: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    fn new(initial: f32, sample_rate_hz: f32, smoothing_ms: f32) -> Self {
        let mut s = Self {
            current: initial,
            coeff: 1.0,
        };
        s.set_time_ms(sample_rate_hz, smoothing_ms);
        s
    }

    fn set_time_ms(&mut self, sample_rate_hz: f32, smoothing_ms: f32) {
        let samples = (smoothing_ms * 0.001 * sample_rate_hz).max(1.0);
        self.coeff = 1.0 / samples;
    }

    fn next(&mut self, target: f32) -> f32 {
        self.current += self.coeff * (target - self.current);
        self.current = flush_denormal(self.current);
        self.current
    }

    fn reset(&mut self, value: f32) {
        self.current = value;
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    state: f32,
    coeff: f32,
}

impl OnePoleLowpass {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let mut f = Self {
            state: 0.0,
            coeff: 1.0,
        };
        f.set_cutoff(cutoff_hz, sample_rate_hz);
        f
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let nyquist = sample_rate_hz * 0.45;
        let fc = cutoff_hz.clamp(20.0, nyquist);
        let omega = (TAU_F64 * (fc as f64) / (sample_rate_hz as f64)).clamp(0.0, 3.0);
        self.coeff = (omega / (1.0 + omega)) as f32;
    }

    fn process(&mut self, input: f32) -> f32 {
        self.state += self.coeff * (input - self.state);
        self.state = flush_denormal(self.state);
        self.state
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHighpass {
    prev_in: f32,
    prev_out: f32,
    coeff: f32,
}

impl OnePoleHighpass {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let mut f = Self {
            prev_in: 0.0,
            prev_out: 0.0,
            coeff: 0.995,
        };
        f.set_cutoff(cutoff_hz, sample_rate_hz);
        f
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let fc = cutoff_hz.clamp(10.0, sample_rate_hz * 0.4);
        let omega = (TAU_F64 * (fc as f64) / (sample_rate_hz as f64)).clamp(0.0, 3.0);
        self.coeff = (1.0 / (1.0 + omega)) as f32;
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = self.coeff * (self.prev_out + input - self.prev_in);
        self.prev_in = flush_denormal(input);
        self.prev_out = flush_denormal(out);
        self.prev_out
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct BbdCompander {
    env: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl BbdCompander {
    fn new(sample_rate_hz: f32) -> Self {
        let mut c = Self {
            env: 0.0,
            attack_coeff: 0.01,
            release_coeff: 0.001,
        };
        c.update_rate(sample_rate_hz);
        c
    }

    fn update_rate(&mut self, sample_rate_hz: f32) {
        self.attack_coeff = (1.0 / (0.006 * sample_rate_hz).max(1.0)).clamp(0.0001, 0.5);
        self.release_coeff = (1.0 / (0.085 * sample_rate_hz).max(1.0)).clamp(0.00001, 0.2);
    }

    fn track(&mut self, x: f32) -> f32 {
        let abs_x = x.abs();
        let coeff = if abs_x > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env += coeff * (abs_x - self.env);
        self.env = flush_denormal(self.env);
        self.env
    }

    fn compress(&mut self, input: f32, amount: f32) -> f32 {
        let env = self.track(input);
        let gain = 1.0 / (1.0 + amount * env * 0.85);
        input * gain
    }

    fn expand(&self, input: f32, amount: f32) -> f32 {
        let gain = 1.0 + amount * self.env * 0.85;
        input * gain
    }

    fn reset(&mut self) {
        self.env = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct ThiranAllpassState {
    prev_in: f32,
    prev_out: f32,
}

impl ThiranAllpassState {
    fn new() -> Self {
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn process(&mut self, input: f32, frac: f32) -> f32 {
        let d = frac.clamp(0.0, 1.0);
        let a = (1.0 - d) / (1.0 + d);
        let out = a * input + self.prev_in - a * self.prev_out;
        self.prev_in = flush_denormal(input);
        self.prev_out = flush_denormal(out);
        self.prev_out
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }
}

#[derive(Debug, Clone)]
struct RingDelayLine {
    buffer: [f32; DELAY_LINE_CAPACITY],
    write_idx: usize,
}

impl RingDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_LINE_CAPACITY],
            write_idx: 0,
        }
    }

    fn write(&mut self, sample: f32) {
        self.buffer[self.write_idx & DELAY_LINE_MASK] = flush_denormal(sample);
        self.write_idx = self.write_idx.wrapping_add(1);
    }

    fn tap(&self, offset_samples: usize) -> f32 {
        let idx = self.write_idx.wrapping_sub(offset_samples) & DELAY_LINE_MASK;
        self.buffer[idx]
    }

    fn read_linear(&self, delay_samples: f32) -> f32 {
        let clamped = delay_samples.clamp(
            MIN_DELAY_SAMPLES,
            (DELAY_LINE_CAPACITY as f32) - MAX_SAFE_DELAY_MARGIN,
        );
        let int_part = clamped as usize;
        let frac = clamped - (int_part as f32);
        let s0 = self.tap(int_part);
        let s1 = self.tap(int_part.wrapping_add(1));
        s0 + frac * (s1 - s0)
    }

    fn read_cubic_hermite(&self, delay_samples: f32) -> f32 {
        let clamped = delay_samples.clamp(
            MIN_DELAY_SAMPLES,
            (DELAY_LINE_CAPACITY as f32) - MAX_SAFE_DELAY_MARGIN,
        );
        let int_part = clamped as usize;
        let t = clamped - (int_part as f32);
        let y0 = self.tap(int_part.wrapping_sub(1));
        let y1 = self.tap(int_part);
        let y2 = self.tap(int_part.wrapping_add(1));
        let y3 = self.tap(int_part.wrapping_add(2));
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * t + c2) * t + c1) * t + c0
    }

    fn read_allpass_thiran(&self, delay_samples: f32, state: &mut ThiranAllpassState) -> f32 {
        let clamped = delay_samples.clamp(
            MIN_DELAY_SAMPLES,
            (DELAY_LINE_CAPACITY as f32) - MAX_SAFE_DELAY_MARGIN,
        );
        let int_part = clamped as usize;
        let frac = clamped - (int_part as f32);
        let x = self.tap(int_part);
        state.process(x, frac)
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_idx = 0;
    }
}

#[derive(Debug, Clone, Copy)]
struct TriPhaseLfo {
    phase: f64,
    phase_inc: f64,
    waveform: LfoWaveform,
}

impl TriPhaseLfo {
    fn new(rate_hz: f32, sample_rate_hz: f32, waveform: LfoWaveform) -> Self {
        let mut lfo = Self {
            phase: 0.0,
            phase_inc: 0.0,
            waveform,
        };
        lfo.configure(rate_hz, sample_rate_hz, waveform);
        lfo
    }

    fn configure(&mut self, rate_hz: f32, sample_rate_hz: f32, waveform: LfoWaveform) {
        self.phase_inc = (rate_hz as f64) / (sample_rate_hz as f64);
        self.waveform = waveform;
    }

    fn next_tri_phase(&mut self) -> [f32; 3] {
        let p0 = self.phase;
        let p1 = wrap_unit_phase(p0 + BbdVoicePhase::Phase120.offset_turns());
        let p2 = wrap_unit_phase(p0 + BbdVoicePhase::Phase240.offset_turns());
        self.phase = wrap_unit_phase(p0 + self.phase_inc);
        [
            eval_lfo_waveform(p0, self.waveform) as f32,
            eval_lfo_waveform(p1, self.waveform) as f32,
            eval_lfo_waveform(p2, self.waveform) as f32,
        ]
    }

    fn reset(&mut self) {
        self.phase = 0.0;
    }
}

pub struct TriPhaseBbdChorus {
    params: TriPhaseBbdParams,
    lfo: TriPhaseLfo,
    left_line: RingDelayLine,
    right_line: RingDelayLine,
    thiran_left: [ThiranAllpassState; 3],
    thiran_right: [ThiranAllpassState; 3],
    aa_left: OnePoleLowpass,
    aa_right: OnePoleLowpass,
    hp_left: OnePoleHighpass,
    hp_right: OnePoleHighpass,
    comp_left: BbdCompander,
    comp_right: BbdCompander,
    fb_left_prev: f32,
    fb_right_prev: f32,
    base_delay_smoother: OnePoleSmoother,
    depth_smoother: OnePoleSmoother,
    feedback_smoother: OnePoleSmoother,
    wet_smoother: OnePoleSmoother,
    width_smoother: OnePoleSmoother,
    telemetry: TriPhaseBbdTelemetry,
}

impl TriPhaseBbdChorus {
    pub fn new(params: TriPhaseBbdParams) -> Result<Self, TriPhaseBbdError> {
        params.validate()?;
        let sr = params.sample_rate_hz;
        let base_samples = params.base_delay_ms * 0.001 * sr;
        let depth_samples = params.depth_ms * 0.001 * sr;
        Ok(Self {
            params,
            lfo: TriPhaseLfo::new(params.lfo_rate_hz, sr, params.waveform),
            left_line: RingDelayLine::new(),
            right_line: RingDelayLine::new(),
            thiran_left: [ThiranAllpassState::new(); 3],
            thiran_right: [ThiranAllpassState::new(); 3],
            aa_left: OnePoleLowpass::new(params.anti_alias_hz, sr),
            aa_right: OnePoleLowpass::new(params.anti_alias_hz, sr),
            hp_left: OnePoleHighpass::new(params.high_pass_hz, sr),
            hp_right: OnePoleHighpass::new(params.high_pass_hz, sr),
            comp_left: BbdCompander::new(sr),
            comp_right: BbdCompander::new(sr),
            fb_left_prev: 0.0,
            fb_right_prev: 0.0,
            base_delay_smoother: OnePoleSmoother::new(base_samples, sr, 8.0),
            depth_smoother: OnePoleSmoother::new(depth_samples, sr, 8.0),
            feedback_smoother: OnePoleSmoother::new(params.feedback, sr, 6.0),
            wet_smoother: OnePoleSmoother::new(params.wet_mix, sr, 6.0),
            width_smoother: OnePoleSmoother::new(params.stereo_width, sr, 6.0),
            telemetry: TriPhaseBbdTelemetry {
                active_epoch: 1,
                mean_delay_samples: base_samples,
                ..TriPhaseBbdTelemetry::default()
            },
        })
    }

    pub fn params(&self) -> TriPhaseBbdParams {
        self.params
    }

    pub fn telemetry(&self) -> TriPhaseBbdTelemetry {
        self.telemetry
    }

    pub fn set_params(&mut self, params: TriPhaseBbdParams) -> Result<(), TriPhaseBbdError> {
        params.validate()?;
        let sr = params.sample_rate_hz;
        self.params = params;
        self.lfo.configure(params.lfo_rate_hz, sr, params.waveform);
        self.aa_left.set_cutoff(params.anti_alias_hz, sr);
        self.aa_right.set_cutoff(params.anti_alias_hz, sr);
        self.hp_left.set_cutoff(params.high_pass_hz, sr);
        self.hp_right.set_cutoff(params.high_pass_hz, sr);
        self.comp_left.update_rate(sr);
        self.comp_right.update_rate(sr);
        self.base_delay_smoother.set_time_ms(sr, 8.0);
        self.depth_smoother.set_time_ms(sr, 8.0);
        self.feedback_smoother.set_time_ms(sr, 6.0);
        self.wet_smoother.set_time_ms(sr, 6.0);
        self.width_smoother.set_time_ms(sr, 6.0);
        Ok(())
    }

    pub fn apply_atomic_updates(&mut self, bank: &LockFreeParamBank) -> bool {
        if let Some((epoch, updated)) = bank.load_if_changed(self.telemetry.active_epoch) {
            if self.set_params(updated).is_ok() {
                self.telemetry.active_epoch = epoch;
                return true;
            }
        }
        false
    }

    pub fn reset(&mut self) {
        self.lfo.reset();
        self.left_line.reset();
        self.right_line.reset();
        for s in &mut self.thiran_left {
            s.reset();
        }
        for s in &mut self.thiran_right {
            s.reset();
        }
        self.aa_left.reset();
        self.aa_right.reset();
        self.hp_left.reset();
        self.hp_right.reset();
        self.comp_left.reset();
        self.comp_right.reset();
        self.fb_left_prev = 0.0;
        self.fb_right_prev = 0.0;
        let sr = self.params.sample_rate_hz;
        self.base_delay_smoother
            .reset(self.params.base_delay_ms * 0.001 * sr);
        self.depth_smoother.reset(self.params.depth_ms * 0.001 * sr);
        self.feedback_smoother.reset(self.params.feedback);
        self.wet_smoother.reset(self.params.wet_mix);
        self.width_smoother.reset(self.params.stereo_width);
        let active_epoch = self.telemetry.active_epoch;
        self.telemetry = TriPhaseBbdTelemetry {
            active_epoch,
            mean_delay_samples: self.params.base_delay_ms * 0.001 * sr,
            ..TriPhaseBbdTelemetry::default()
        };
    }

    pub fn process_sample(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let dry_l = self.sanitize_input(left_in);
        let dry_r = self.sanitize_input(right_in);
        let sr = self.params.sample_rate_hz;
        let base_target = self.params.base_delay_ms * 0.001 * sr;
        let depth_target = self.params.depth_ms * 0.001 * sr;
        let base_delay = self.base_delay_smoother.next(base_target);
        let depth = self.depth_smoother.next(depth_target);
        let feedback = self.feedback_smoother.next(self.params.feedback);
        let wet_mix = self.wet_smoother.next(self.params.wet_mix);
        let width = self.width_smoother.next(self.params.stereo_width);
        let drive = self.params.bbd_drive;
        let comp_amt = self.params.compander_amount;

        let in_l = soft_clip_bbd(dry_l + feedback * self.fb_left_prev, drive);
        let in_r = soft_clip_bbd(dry_r + feedback * self.fb_right_prev, drive);
        let comp_l = self.comp_left.compress(in_l, comp_amt);
        let comp_r = self.comp_right.compress(in_r, comp_amt);
        self.left_line.write(comp_l);
        self.right_line.write(comp_r);

        let phases = self.lfo.next_tri_phase();
        let max_usable = (DELAY_LINE_CAPACITY as f32) - MAX_SAFE_DELAY_MARGIN;
        let mut delay_sum = 0.0;
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;

        for idx in 0..3 {
            let d = (base_delay + phases[idx] * depth).clamp(MIN_DELAY_SAMPLES, max_usable);
            delay_sum += d;
            let tap_l = match self.params.interpolation {
                InterpolationMode::Linear => self.left_line.read_linear(d),
                InterpolationMode::CubicHermite => self.left_line.read_cubic_hermite(d),
                InterpolationMode::AllpassThiran => self
                    .left_line
                    .read_allpass_thiran(d, &mut self.thiran_left[idx]),
            };
            let tap_r = match self.params.interpolation {
                InterpolationMode::Linear => self.right_line.read_linear(d),
                InterpolationMode::CubicHermite => self.right_line.read_cubic_hermite(d),
                InterpolationMode::AllpassThiran => self
                    .right_line
                    .read_allpass_thiran(d, &mut self.thiran_right[idx]),
            };
            let voice_mono = 0.5 * (tap_l + tap_r);
            sum_l += tap_l * 0.55 + voice_mono * PAN_LEFT_GAINS[idx] * 0.45;
            sum_r += tap_r * 0.55 + voice_mono * PAN_RIGHT_GAINS[idx] * 0.45;
        }

        let norm_l = self
            .comp_left
            .expand(sum_l * PHASE_GAIN_NORMALIZATION, comp_amt);
        let norm_r = self
            .comp_right
            .expand(sum_r * PHASE_GAIN_NORMALIZATION, comp_amt);
        let aa_l = self.aa_left.process(norm_l);
        let aa_r = self.aa_right.process(norm_r);
        let wet_l_filt = self.hp_left.process(aa_l);
        let wet_r_filt = self.hp_right.process(aa_r);

        let mid = 0.5 * (wet_l_filt + wet_r_filt);
        let side = 0.5 * (wet_l_filt - wet_r_filt) * width;
        let wet_l = mid + side;
        let wet_r = mid - side;

        self.fb_left_prev = wet_r_filt.clamp(-MAX_OUTPUT_ABS, MAX_OUTPUT_ABS);
        self.fb_right_prev = wet_l_filt.clamp(-MAX_OUTPUT_ABS, MAX_OUTPUT_ABS);

        let dry_mix = 1.0 - wet_mix * 0.5;
        let out_l = self.sanitize_output(dry_l * dry_mix + wet_l * wet_mix);
        let out_r = self.sanitize_output(dry_r * dry_mix + wet_r * wet_mix);

        self.telemetry.frames_processed = self.telemetry.frames_processed.wrapping_add(1);
        self.telemetry.last_lfo_phases = phases;
        self.telemetry.mean_delay_samples = delay_sum * PHASE_GAIN_NORMALIZATION;
        let peak = out_l.abs().max(out_r.abs());
        if peak > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = peak;
        }

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<usize, TriPhaseBbdError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(TriPhaseBbdError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (ol, or) = self.process_sample(left_in[i], right_in[i]);
            left_out[i] = ol;
            right_out[i] = or;
        }
        Ok(len)
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<usize, TriPhaseBbdError> {
        let len = left.len();
        if right.len() != len {
            return Err(TriPhaseBbdError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (ol, or) = self.process_sample(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(len)
    }

    fn sanitize_input(&mut self, sample: f32) -> f32 {
        if sample.is_finite() {
            flush_denormal(sample.clamp(-MAX_OUTPUT_ABS, MAX_OUTPUT_ABS))
        } else {
            self.telemetry.non_finite_clamps = self.telemetry.non_finite_clamps.wrapping_add(1);
            0.0
        }
    }

    fn sanitize_output(&mut self, sample: f32) -> f32 {
        if sample.is_finite() {
            flush_denormal(sample.clamp(-MAX_OUTPUT_ABS, MAX_OUTPUT_ABS))
        } else {
            self.telemetry.non_finite_clamps = self.telemetry.non_finite_clamps.wrapping_add(1);
            0.0
        }
    }
}

fn wrap_unit_phase(phase: f64) -> f64 {
    let mut p = phase % 1.0;
    if p < 0.0 {
        p += 1.0;
    }
    p
}

fn eval_lfo_waveform(phase: f64, waveform: LfoWaveform) -> f64 {
    match waveform {
        LfoWaveform::Sine => sin_turns(phase),
        LfoWaveform::Triangle => triangle_turns(phase),
        LfoWaveform::SoftRounded => 0.65 * sin_turns(phase) + 0.35 * triangle_turns(phase),
    }
}

fn triangle_turns(phase: f64) -> f64 {
    let p = wrap_unit_phase(phase);
    if p < 0.25 {
        4.0 * p
    } else if p < 0.75 {
        2.0 - 4.0 * p
    } else {
        4.0 * p - 4.0
    }
}

fn sin_turns(phase: f64) -> f64 {
    let p = wrap_unit_phase(phase);
    let (sign, reduced) = if p <= 0.25 {
        (1.0, p)
    } else if p <= 0.5 {
        (1.0, 0.5 - p)
    } else if p <= 0.75 {
        (-1.0, p - 0.5)
    } else {
        (-1.0, 1.0 - p)
    };
    let x = reduced * TAU_F64;
    let x2 = x * x;
    let poly = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
    sign * poly
}

fn soft_clip_bbd(input: f32, drive: f32) -> f32 {
    if drive <= 0.001 {
        return input.clamp(-MAX_OUTPUT_ABS, MAX_OUTPUT_ABS);
    }
    let scale = 1.0 + drive * 1.15;
    let x = (input * scale).clamp(-3.0, 3.0);
    let x2 = x * x;
    let y = x * (27.0 + x2) / (27.0 + 9.0 * x2);
    let compensate = 1.0 / (1.0 + drive * 0.35);
    y * compensate
}

fn flush_denormal(value: f32) -> f32 {
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[cfg(test)]
mod tests;
