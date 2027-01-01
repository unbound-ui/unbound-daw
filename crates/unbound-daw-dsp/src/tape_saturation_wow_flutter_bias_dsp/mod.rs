#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const DELAY_LINE_CAPACITY: usize = 2048;
const DELAY_LINE_MASK: usize = DELAY_LINE_CAPACITY - 1;
const TAU: f32 = core::f32::consts::TAU;
const LN_2: f32 = core::f32::consts::LN_2;
const LN_10: f32 = core::f32::consts::LN_10;
const INV_LN_2: f32 = 1.442_695_040_888_963_4;
const SQRT_HALF: f32 = 0.707_106_781_186_547_6;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE_DB: f32 = -12.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_BIAS: f32 = -1.0;
const MAX_BIAS: f32 = 1.0;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const MAX_OUTPUT_TRIM_DB: f32 = 24.0;
const MIN_WOW_RATE_HZ: f32 = 0.05;
const MAX_WOW_RATE_HZ: f32 = 4.0;
const MAX_WOW_DEPTH_MS: f32 = 5.0;
const MIN_FLUTTER_RATE_HZ: f32 = 4.0;
const MAX_FLUTTER_RATE_HZ: f32 = 30.0;
const MAX_FLUTTER_DEPTH_MS: f32 = 2.0;
const MAX_STEREO_PHASE_OFFSET: f32 = 0.5;
const MIN_HEAD_BUMP_FREQ_HZ: f32 = 25.0;
const MAX_HEAD_BUMP_FREQ_HZ: f32 = 300.0;
const MIN_HEAD_BUMP_GAIN_DB: f32 = -6.0;
const MAX_HEAD_BUMP_GAIN_DB: f32 = 12.0;
const MIN_HEAD_BUMP_Q: f32 = 0.3;
const MAX_HEAD_BUMP_Q: f32 = 6.0;
const MIN_HF_ROLLOFF_HZ: f32 = 2_000.0;
const MAX_HF_ROLLOFF_HZ: f32 = 24_000.0;
const MIN_SOFT_CLIP_THRESHOLD: f32 = 0.5;
const MAX_SOFT_CLIP_THRESHOLD: f32 = 1.0;
const DC_BLOCKER_CUTOFF_HZ: f32 = 10.0;
const HYSTERESIS_SLEW_ALPHA: f32 = 0.35;
const HYSTERESIS_FEEDBACK_GAIN: f32 = 0.45;
const BIAS_SCALE: f32 = 0.35;

#[inline]
fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

#[inline]
fn floor_f32(x: f32) -> f32 {
    let i = x as i64;
    if (i as f32) > x {
        (i - 1) as f32
    } else {
        i as f32
    }
}

#[inline]
fn exp_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            f32::INFINITY
        } else {
            0.0
        };
    }
    let clamped = x.clamp(-85.0, 85.0);
    let scaled = clamped * INV_LN_2;
    let k = floor_f32(scaled + 0.5) as i32;
    let r = clamped - (k as f32) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r3 * r3;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r3 * (1.0 / 6.0)
        + r4 * (1.0 / 24.0)
        + r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0);
    let pow2_k = f32::from_bits(((k + 127) as u32) << 23);
    poly * pow2_k
}

#[inline]
fn db_to_linear(db: f32) -> f32 {
    exp_f32(db * (LN_10 * 0.05))
}

#[inline]
fn wrap_unit_phase(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase - floor_f32(phase);
    if !(0.0..1.0).contains(&wrapped) {
        0.0
    } else {
        wrapped
    }
}

#[inline]
fn sin_turns(phase: f32) -> f32 {
    let p = wrap_unit_phase(phase);
    let (sign, q) = if p < 0.25 {
        (1.0_f32, p)
    } else if p < 0.5 {
        (1.0_f32, 0.5 - p)
    } else if p < 0.75 {
        (-1.0_f32, p - 0.5)
    } else {
        (-1.0_f32, 1.0 - p)
    };
    let x = q * TAU;
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    let val =
        x - x3 * (1.0 / 6.0) + x5 * (1.0 / 120.0) - x7 * (1.0 / 5_040.0) + x9 * (1.0 / 362_880.0);
    sign * val
}

#[inline]
fn cos_turns(phase: f32) -> f32 {
    sin_turns(phase + 0.25)
}

#[inline]
fn sin_rad(rad: f32) -> f32 {
    sin_turns(rad / TAU)
}

#[inline]
fn cos_rad(rad: f32) -> f32 {
    cos_turns(rad / TAU)
}

#[inline]
fn tanh_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return if x.is_nan() {
            0.0
        } else if x.is_sign_positive() {
            1.0
        } else {
            -1.0
        };
    }
    if x >= 10.0 {
        return 1.0;
    }
    if x <= -10.0 {
        return -1.0;
    }
    if x >= 0.0 {
        let em2 = exp_f32(-2.0 * x);
        (1.0 - em2) / (1.0 + em2)
    } else {
        let e2 = exp_f32(2.0 * x);
        (e2 - 1.0) / (e2 + 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeSpeedPreset {
    Ips7_5,
    Ips15,
    Ips30,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FractionalInterpolation {
    Linear,
    CubicHermite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighFreqFilterOrder {
    FirstOrder,
    SecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeDspError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidBias,
    InvalidHysteresis,
    InvalidOutputTrimDb,
    InvalidWowRate,
    InvalidWowDepth,
    InvalidFlutterRate,
    InvalidFlutterDepth,
    InvalidStereoPhaseOffset,
    InvalidHeadBumpFreq,
    InvalidHeadBumpGain,
    InvalidHeadBumpQ,
    InvalidHfRolloffFreq,
    InvalidWetMix,
    InvalidSoftClipThreshold,
    DelayCapacityExceeded,
    StereoBufferLengthMismatch,
    InterleavedBufferLengthOdd,
}

impl fmt::Display for TapeDspError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率参数无效，必须为有限值且在允许范围内",
            Self::InvalidDriveDb => "磁带驱动增益参数无效，必须为有限值且在允许范围内",
            Self::InvalidBias => "偏磁参数无效，必须为有限值且在允许范围内",
            Self::InvalidHysteresis => "磁滞系数参数无效，必须为有限值且在允许范围内",
            Self::InvalidOutputTrimDb => "输出微调增益参数无效，必须为有限值且在允许范围内",
            Self::InvalidWowRate => "低频抖晃速率参数无效，必须为有限值且在允许范围内",
            Self::InvalidWowDepth => "低频抖晃深度参数无效，必须为有限值且在允许范围内",
            Self::InvalidFlutterRate => "高频颤动速率参数无效，必须为有限值且在允许范围内",
            Self::InvalidFlutterDepth => "高频颤动深度参数无效，必须为有限值且在允许范围内",
            Self::InvalidStereoPhaseOffset => "立体声相位错位参数无效，必须为有限值且在允许范围内",
            Self::InvalidHeadBumpFreq => "磁头低频凸起中心频率参数无效，必须为有限值且在允许范围内",
            Self::InvalidHeadBumpGain => "磁头低频凸起增益参数无效，必须为有限值且在允许范围内",
            Self::InvalidHeadBumpQ => "磁头低频凸起品质因数参数无效，必须为有限值且在允许范围内",
            Self::InvalidHfRolloffFreq => {
                "高频磁损滚降截止频率参数无效，必须为有限值且在允许范围内"
            }
            Self::InvalidWetMix => "干湿混音比例参数无效，必须为有限值且在允许范围内",
            Self::InvalidSoftClipThreshold => "软限幅阈值参数无效，必须为有限值且在允许范围内",
            Self::DelayCapacityExceeded => "调制延迟总量超出固定延迟线安全容量上限",
            Self::StereoBufferLengthMismatch => "立体声左右声道缓冲区长度不一致",
            Self::InterleavedBufferLengthOdd => "交错立体声缓冲区长度必须为偶数",
        };
        f.write_str(msg)
    }
}

impl core::error::Error for TapeDspError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeSaturationConfig {
    pub sample_rate_hz: f32,
    pub speed_preset: TapeSpeedPreset,
    pub drive_db: f32,
    pub bias: f32,
    pub hysteresis_amount: f32,
    pub output_trim_db: f32,
    pub wow_rate_hz: f32,
    pub wow_depth_ms: f32,
    pub flutter_rate_hz: f32,
    pub flutter_depth_ms: f32,
    pub stereo_phase_offset_cycles: f32,
    pub interpolation: FractionalInterpolation,
    pub head_bump_freq_hz: f32,
    pub head_bump_gain_db: f32,
    pub head_bump_q: f32,
    pub hf_rolloff_hz: f32,
    pub hf_filter_order: HighFreqFilterOrder,
    pub wet_mix: f32,
    pub soft_clip_threshold: f32,
}

impl TapeSaturationConfig {
    pub fn from_speed_preset(preset: TapeSpeedPreset, sample_rate_hz: f32) -> Self {
        match preset {
            TapeSpeedPreset::Ips7_5 => Self {
                sample_rate_hz,
                speed_preset: preset,
                drive_db: 6.0,
                bias: 0.15,
                hysteresis_amount: 0.45,
                output_trim_db: 0.0,
                wow_rate_hz: 0.65,
                wow_depth_ms: 1.4,
                flutter_rate_hz: 9.5,
                flutter_depth_ms: 0.35,
                stereo_phase_offset_cycles: 0.25,
                interpolation: FractionalInterpolation::CubicHermite,
                head_bump_freq_hz: 65.0,
                head_bump_gain_db: 3.5,
                head_bump_q: 1.4,
                hf_rolloff_hz: 10_500.0,
                hf_filter_order: HighFreqFilterOrder::SecondOrder,
                wet_mix: 1.0,
                soft_clip_threshold: 0.92,
            },
            TapeSpeedPreset::Ips15 => Self {
                sample_rate_hz,
                speed_preset: preset,
                drive_db: 4.5,
                bias: 0.1,
                hysteresis_amount: 0.35,
                output_trim_db: 0.0,
                wow_rate_hz: 0.45,
                wow_depth_ms: 0.8,
                flutter_rate_hz: 12.0,
                flutter_depth_ms: 0.18,
                stereo_phase_offset_cycles: 0.25,
                interpolation: FractionalInterpolation::CubicHermite,
                head_bump_freq_hz: 95.0,
                head_bump_gain_db: 2.2,
                head_bump_q: 1.2,
                hf_rolloff_hz: 16_000.0,
                hf_filter_order: HighFreqFilterOrder::SecondOrder,
                wet_mix: 1.0,
                soft_clip_threshold: 0.95,
            },
            TapeSpeedPreset::Ips30 => Self {
                sample_rate_hz,
                speed_preset: preset,
                drive_db: 3.0,
                bias: 0.05,
                hysteresis_amount: 0.25,
                output_trim_db: 0.0,
                wow_rate_hz: 0.3,
                wow_depth_ms: 0.35,
                flutter_rate_hz: 15.0,
                flutter_depth_ms: 0.08,
                stereo_phase_offset_cycles: 0.2,
                interpolation: FractionalInterpolation::CubicHermite,
                head_bump_freq_hz: 140.0,
                head_bump_gain_db: 1.2,
                head_bump_q: 1.0,
                hf_rolloff_hz: 21_000.0,
                hf_filter_order: HighFreqFilterOrder::FirstOrder,
                wet_mix: 1.0,
                soft_clip_threshold: 0.98,
            },
        }
    }

    pub fn validate(&self) -> Result<(), TapeDspError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TapeDspError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(TapeDspError::InvalidDriveDb);
        }
        if !self.bias.is_finite() || self.bias < MIN_BIAS || self.bias > MAX_BIAS {
            return Err(TapeDspError::InvalidBias);
        }
        if !self.hysteresis_amount.is_finite()
            || self.hysteresis_amount < 0.0
            || self.hysteresis_amount > 1.0
        {
            return Err(TapeDspError::InvalidHysteresis);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(TapeDspError::InvalidOutputTrimDb);
        }
        if !self.wow_rate_hz.is_finite()
            || self.wow_rate_hz < MIN_WOW_RATE_HZ
            || self.wow_rate_hz > MAX_WOW_RATE_HZ
        {
            return Err(TapeDspError::InvalidWowRate);
        }
        if !self.wow_depth_ms.is_finite()
            || self.wow_depth_ms < 0.0
            || self.wow_depth_ms > MAX_WOW_DEPTH_MS
        {
            return Err(TapeDspError::InvalidWowDepth);
        }
        if !self.flutter_rate_hz.is_finite()
            || self.flutter_rate_hz < MIN_FLUTTER_RATE_HZ
            || self.flutter_rate_hz > MAX_FLUTTER_RATE_HZ
        {
            return Err(TapeDspError::InvalidFlutterRate);
        }
        if !self.flutter_depth_ms.is_finite()
            || self.flutter_depth_ms < 0.0
            || self.flutter_depth_ms > MAX_FLUTTER_DEPTH_MS
        {
            return Err(TapeDspError::InvalidFlutterDepth);
        }
        if !self.stereo_phase_offset_cycles.is_finite()
            || self.stereo_phase_offset_cycles < 0.0
            || self.stereo_phase_offset_cycles > MAX_STEREO_PHASE_OFFSET
        {
            return Err(TapeDspError::InvalidStereoPhaseOffset);
        }
        if !self.head_bump_freq_hz.is_finite()
            || self.head_bump_freq_hz < MIN_HEAD_BUMP_FREQ_HZ
            || self.head_bump_freq_hz > MAX_HEAD_BUMP_FREQ_HZ
        {
            return Err(TapeDspError::InvalidHeadBumpFreq);
        }
        if !self.head_bump_gain_db.is_finite()
            || self.head_bump_gain_db < MIN_HEAD_BUMP_GAIN_DB
            || self.head_bump_gain_db > MAX_HEAD_BUMP_GAIN_DB
        {
            return Err(TapeDspError::InvalidHeadBumpGain);
        }
        if !self.head_bump_q.is_finite()
            || self.head_bump_q < MIN_HEAD_BUMP_Q
            || self.head_bump_q > MAX_HEAD_BUMP_Q
        {
            return Err(TapeDspError::InvalidHeadBumpQ);
        }
        if !self.hf_rolloff_hz.is_finite()
            || self.hf_rolloff_hz < MIN_HF_ROLLOFF_HZ
            || self.hf_rolloff_hz > MAX_HF_ROLLOFF_HZ
        {
            return Err(TapeDspError::InvalidHfRolloffFreq);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(TapeDspError::InvalidWetMix);
        }
        if !self.soft_clip_threshold.is_finite()
            || self.soft_clip_threshold < MIN_SOFT_CLIP_THRESHOLD
            || self.soft_clip_threshold > MAX_SOFT_CLIP_THRESHOLD
        {
            return Err(TapeDspError::InvalidSoftClipThreshold);
        }
        let max_mod_samples =
            (self.wow_depth_ms + self.flutter_depth_ms) * 0.001 * self.sample_rate_hz;
        let max_total_delay = 2.0 * max_mod_samples + 4.0;
        if max_total_delay > (DELAY_LINE_CAPACITY - 4) as f32 {
            return Err(TapeDspError::DelayCapacityExceeded);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeAuditState {
    pub processed_frames: u64,
    pub peak_input_abs: f32,
    pub peak_output_abs: f32,
    pub soft_clip_triggers: u64,
    pub non_finite_inputs_sanitized: u64,
    pub last_delay_samples_left: f32,
    pub last_delay_samples_right: f32,
}

impl TapeAuditState {
    fn new() -> Self {
        Self {
            processed_frames: 0,
            peak_input_abs: 0.0,
            peak_output_abs: 0.0,
            soft_clip_triggers: 0,
            non_finite_inputs_sanitized: 0,
            last_delay_samples_left: 0.0,
            last_delay_samples_right: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct FixedDelayLine {
    buffer: [f32; DELAY_LINE_CAPACITY],
    write_index: usize,
}

impl FixedDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_LINE_CAPACITY],
            write_index: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
    }

    #[inline]
    fn write(&mut self, sample: f32) {
        self.buffer[self.write_index] = sample;
        self.write_index = (self.write_index + 1) & DELAY_LINE_MASK;
    }

    #[inline]
    fn read_at_offset(&self, delay_int: usize) -> f32 {
        let idx = self
            .write_index
            .wrapping_add(DELAY_LINE_CAPACITY - 1)
            .wrapping_sub(delay_int)
            & DELAY_LINE_MASK;
        self.buffer[idx]
    }

    #[inline]
    fn read_fractional(&self, delay_samples: f32, mode: FractionalInterpolation) -> f32 {
        let max_delay = (DELAY_LINE_CAPACITY - 4) as f32;
        let clamped = if delay_samples.is_finite() {
            delay_samples.clamp(1.0, max_delay)
        } else {
            1.0
        };
        let int_delay = floor_f32(clamped) as usize;
        let t = clamped - (int_delay as f32);
        match mode {
            FractionalInterpolation::Linear => {
                let y0 = self.read_at_offset(int_delay);
                let y1 = self.read_at_offset(int_delay + 1);
                y0 + t * (y1 - y0)
            }
            FractionalInterpolation::CubicHermite => {
                let y_m1 = self.read_at_offset(int_delay - 1);
                let y0 = self.read_at_offset(int_delay);
                let y1 = self.read_at_offset(int_delay + 1);
                let y2 = self.read_at_offset(int_delay + 2);
                let c0 = y0;
                let c1 = 0.5 * (y1 - y_m1);
                let c2 = y_m1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
                let c3 = 0.5 * (y2 - y_m1) + 1.5 * (y0 - y1);
                ((c3 * t + c2) * t + c1) * t + c0
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn peaking(sample_rate_hz: f32, freq_hz: f32, q: f32, gain_db: f32) -> Self {
        let safe_freq = freq_hz.clamp(20.0, sample_rate_hz * 0.42);
        let safe_q = q.clamp(MIN_HEAD_BUMP_Q, MAX_HEAD_BUMP_Q);
        let w0 = TAU * safe_freq / sample_rate_hz;
        let sin_w0 = sin_rad(w0);
        let cos_w0 = cos_rad(w0);
        let alpha = sin_w0 / (2.0 * safe_q);
        let amp = exp_f32(gain_db * (LN_10 * 0.025));
        let b0 = 1.0 + alpha * amp;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * amp;
        let a0 = 1.0 + alpha / amp;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / amp;
        if abs_f32(a0) < 1.0e-12 {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    fn lowpass_second_order(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let safe_freq = cutoff_hz.clamp(20.0, sample_rate_hz * 0.45);
        let w0 = TAU * safe_freq / sample_rate_hz;
        let sin_w0 = sin_rad(w0);
        let cos_w0 = cos_rad(w0);
        let alpha = sin_w0 / (2.0 * SQRT_HALF);
        let one_minus_cos = 1.0 - cos_w0;
        let b0 = 0.5 * one_minus_cos;
        let b1 = one_minus_cos;
        let b2 = 0.5 * one_minus_cos;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        if abs_f32(a0) < 1.0e-12 {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f32,
    z2: f32,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32, c: BiquadCoeffs) -> f32 {
        let y = c.b0 * input + self.z1;
        self.z1 = c.b1 * input - c.a1 * y + self.z2;
        self.z2 = c.b2 * input - c.a2 * y;
        if !y.is_finite() {
            self.reset();
            0.0
        } else {
            y
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpassState {
    y1: f32,
}

impl OnePoleLowpassState {
    fn new() -> Self {
        Self { y1: 0.0 }
    }

    fn reset(&mut self) {
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32, coeff_a: f32) -> f32 {
        let y = (1.0 - coeff_a) * input + coeff_a * self.y1;
        self.y1 = if y.is_finite() { y } else { 0.0 };
        self.y1
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlockerState {
    x1: f32,
    y1: f32,
}

impl DcBlockerState {
    fn new() -> Self {
        Self { x1: 0.0, y1: 0.0 }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32, coeff_r: f32) -> f32 {
        let y = input - self.x1 + coeff_r * self.y1;
        self.x1 = input;
        self.y1 = if y.is_finite() { y } else { 0.0 };
        self.y1
    }
}

#[derive(Debug, Clone, Copy)]
struct DualLfoState {
    wow_phase: f32,
    flutter_phase: f32,
}

impl DualLfoState {
    fn new(phase_offset: f32) -> Self {
        let p = wrap_unit_phase(phase_offset);
        Self {
            wow_phase: p,
            flutter_phase: p,
        }
    }

    fn reset(&mut self, phase_offset: f32) {
        let p = wrap_unit_phase(phase_offset);
        self.wow_phase = p;
        self.flutter_phase = p;
    }

    #[inline]
    fn next_modulation_samples(&mut self, coeffs: &DerivedCoeffs) -> f32 {
        let wow_val = sin_turns(self.wow_phase);
        let flutter_val = sin_turns(self.flutter_phase);
        self.wow_phase = wrap_unit_phase(self.wow_phase + coeffs.wow_phase_inc);
        self.flutter_phase = wrap_unit_phase(self.flutter_phase + coeffs.flutter_phase_inc);
        coeffs.base_delay_samples
            + wow_val * coeffs.wow_depth_samples
            + flutter_val * coeffs.flutter_depth_samples
    }
}

#[derive(Debug, Clone, Copy)]
struct DerivedCoeffs {
    drive_linear: f32,
    bias_offset: f32,
    hysteresis_amount: f32,
    output_trim_linear: f32,
    wow_phase_inc: f32,
    wow_depth_samples: f32,
    flutter_phase_inc: f32,
    flutter_depth_samples: f32,
    base_delay_samples: f32,
    head_bump_biquad: BiquadCoeffs,
    hf_biquad: BiquadCoeffs,
    hf_one_pole_a: f32,
    dc_blocker_r: f32,
    wet_mix: f32,
    soft_clip_threshold: f32,
}

impl DerivedCoeffs {
    fn from_config(config: &TapeSaturationConfig) -> Self {
        let fs = config.sample_rate_hz;
        let wow_depth_samples = config.wow_depth_ms * 0.001 * fs;
        let flutter_depth_samples = config.flutter_depth_ms * 0.001 * fs;
        let base_delay_samples = wow_depth_samples + flutter_depth_samples + 2.0;
        let safe_hf = config.hf_rolloff_hz.clamp(20.0, fs * 0.45);
        let hf_one_pole_a = exp_f32(-TAU * safe_hf / fs).clamp(0.0, 0.9999);
        let dc_blocker_r = exp_f32(-TAU * DC_BLOCKER_CUTOFF_HZ / fs).clamp(0.9, 0.9999);
        Self {
            drive_linear: db_to_linear(config.drive_db),
            bias_offset: config.bias * BIAS_SCALE,
            hysteresis_amount: config.hysteresis_amount,
            output_trim_linear: db_to_linear(config.output_trim_db),
            wow_phase_inc: config.wow_rate_hz / fs,
            wow_depth_samples,
            flutter_phase_inc: config.flutter_rate_hz / fs,
            flutter_depth_samples,
            base_delay_samples,
            head_bump_biquad: BiquadCoeffs::peaking(
                fs,
                config.head_bump_freq_hz,
                config.head_bump_q,
                config.head_bump_gain_db,
            ),
            hf_biquad: BiquadCoeffs::lowpass_second_order(fs, safe_hf),
            hf_one_pole_a,
            dc_blocker_r,
            wet_mix: config.wet_mix,
            soft_clip_threshold: config.soft_clip_threshold,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct TapeChannelState {
    delay: FixedDelayLine,
    lfo: DualLfoState,
    prev_flux: f32,
    dc_blocker: DcBlockerState,
    head_bump: BiquadState,
    hf_biquad: BiquadState,
    hf_one_pole: OnePoleLowpassState,
}

impl TapeChannelState {
    fn new(phase_offset: f32) -> Self {
        Self {
            delay: FixedDelayLine::new(),
            lfo: DualLfoState::new(phase_offset),
            prev_flux: 0.0,
            dc_blocker: DcBlockerState::new(),
            head_bump: BiquadState::new(),
            hf_biquad: BiquadState::new(),
            hf_one_pole: OnePoleLowpassState::new(),
        }
    }

    fn reset(&mut self, phase_offset: f32) {
        self.delay.reset();
        self.lfo.reset(phase_offset);
        self.prev_flux = 0.0;
        self.dc_blocker.reset();
        self.head_bump.reset();
        self.hf_biquad.reset();
        self.hf_one_pole.reset();
    }

    #[inline]
    fn process_sample(
        &mut self,
        dry_sanitized: f32,
        config: &TapeSaturationConfig,
        coeffs: &DerivedCoeffs,
    ) -> (f32, f32, bool) {
        self.delay.write(dry_sanitized);
        let delay_samples = self.lfo.next_modulation_samples(coeffs);
        let modulated = self
            .delay
            .read_fractional(delay_samples, config.interpolation);

        let driven = modulated * coeffs.drive_linear;
        let biased = driven + coeffs.bias_offset;
        let static_sat = tanh_f32(biased);
        let h_field = biased + HYSTERESIS_FEEDBACK_GAIN * self.prev_flux;
        let anhysteretic = tanh_f32(h_field);
        let next_flux = self.prev_flux + HYSTERESIS_SLEW_ALPHA * (anhysteretic - self.prev_flux);
        self.prev_flux = if next_flux.is_finite() {
            next_flux
        } else {
            0.0
        };

        let hysteresis_mix = (1.0 - coeffs.hysteresis_amount) * static_sat
            + coeffs.hysteresis_amount * self.prev_flux;
        let dc_removed = self.dc_blocker.process(hysteresis_mix, coeffs.dc_blocker_r);

        let head_bumped = self.head_bump.process(dc_removed, coeffs.head_bump_biquad);
        let hf_filtered = match config.hf_filter_order {
            HighFreqFilterOrder::FirstOrder => {
                self.hf_one_pole.process(head_bumped, coeffs.hf_one_pole_a)
            }
            HighFreqFilterOrder::SecondOrder => {
                self.hf_biquad.process(head_bumped, coeffs.hf_biquad)
            }
        };

        let trimmed = hf_filtered * coeffs.output_trim_linear;
        let mixed = dry_sanitized * (1.0 - coeffs.wet_mix) + trimmed * coeffs.wet_mix;

        let mut clipped = false;
        let final_out = if !mixed.is_finite() {
            0.0
        } else {
            let abs_val = abs_f32(mixed);
            if abs_val > coeffs.soft_clip_threshold {
                clipped = true;
                let excess = abs_val - coeffs.soft_clip_threshold;
                let headroom = (1.0 - coeffs.soft_clip_threshold).max(1.0e-4);
                let limited = coeffs.soft_clip_threshold + headroom * tanh_f32(excess / headroom);
                if mixed < 0.0 { -limited } else { limited }
            } else {
                mixed
            }
        };

        (final_out, delay_samples, clipped)
    }
}

#[derive(Debug, Clone)]
pub struct TapeSaturationProcessor {
    config: TapeSaturationConfig,
    coeffs: DerivedCoeffs,
    left: TapeChannelState,
    right: TapeChannelState,
    audit: TapeAuditState,
}

impl TapeSaturationProcessor {
    pub fn new(config: TapeSaturationConfig) -> Result<Self, TapeDspError> {
        config.validate()?;
        let coeffs = DerivedCoeffs::from_config(&config);
        let left = TapeChannelState::new(0.0);
        let right = TapeChannelState::new(config.stereo_phase_offset_cycles);
        Ok(Self {
            config,
            coeffs,
            left,
            right,
            audit: TapeAuditState::new(),
        })
    }

    pub fn config(&self) -> TapeSaturationConfig {
        self.config
    }

    pub fn audit_state(&self) -> TapeAuditState {
        self.audit
    }

    pub fn reset_audit(&mut self) {
        self.audit = TapeAuditState::new();
    }

    pub fn reset(&mut self) {
        self.left.reset(0.0);
        self.right.reset(self.config.stereo_phase_offset_cycles);
        self.audit = TapeAuditState::new();
    }

    pub fn update_config(&mut self, config: TapeSaturationConfig) -> Result<(), TapeDspError> {
        config.validate()?;
        let prev_offset = self.config.stereo_phase_offset_cycles;
        self.config = config;
        self.coeffs = DerivedCoeffs::from_config(&config);
        if abs_f32(prev_offset - config.stereo_phase_offset_cycles) > 1.0e-6 {
            let delta = config.stereo_phase_offset_cycles - prev_offset;
            self.right.lfo.wow_phase = wrap_unit_phase(self.right.lfo.wow_phase + delta);
            self.right.lfo.flutter_phase = wrap_unit_phase(self.right.lfo.flutter_phase + delta);
        }
        Ok(())
    }

    #[inline]
    fn sanitize_input(&mut self, sample: f32) -> f32 {
        if sample.is_finite() {
            let a = abs_f32(sample);
            if a > self.audit.peak_input_abs {
                self.audit.peak_input_abs = a;
            }
            sample
        } else {
            self.audit.non_finite_inputs_sanitized =
                self.audit.non_finite_inputs_sanitized.saturating_add(1);
            0.0
        }
    }

    #[inline]
    fn record_output(&mut self, sample: f32, clipped: bool) {
        let a = abs_f32(sample);
        if a > self.audit.peak_output_abs {
            self.audit.peak_output_abs = a;
        }
        if clipped {
            self.audit.soft_clip_triggers = self.audit.soft_clip_triggers.saturating_add(1);
        }
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let dry = self.sanitize_input(input);
        let (out, delay_l, clipped) = self.left.process_sample(dry, &self.config, &self.coeffs);
        self.record_output(out, clipped);
        self.audit.last_delay_samples_left = delay_l;
        self.audit.processed_frames = self.audit.processed_frames.saturating_add(1);
        out
    }

    pub fn process_frame_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = self.sanitize_input(left);
        let dry_r = self.sanitize_input(right);
        let (out_l, delay_l, clip_l) = self.left.process_sample(dry_l, &self.config, &self.coeffs);
        let (out_r, delay_r, clip_r) = self.right.process_sample(dry_r, &self.config, &self.coeffs);
        self.record_output(out_l, clip_l);
        self.record_output(out_r, clip_r);
        self.audit.last_delay_samples_left = delay_l;
        self.audit.last_delay_samples_right = delay_r;
        self.audit.processed_frames = self.audit.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TapeDspError> {
        if left.len() != right.len() {
            return Err(TapeDspError::StereoBufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_block_interleaved_stereo(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), TapeDspError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(TapeDspError::InterleavedBufferLengthOdd);
        }
        for frame in interleaved.chunks_exact_mut(2) {
            let (out_l, out_r) = self.process_frame_stereo(frame[0], frame[1]);
            frame[0] = out_l;
            frame[1] = out_r;
        }
        Ok(())
    }
}
