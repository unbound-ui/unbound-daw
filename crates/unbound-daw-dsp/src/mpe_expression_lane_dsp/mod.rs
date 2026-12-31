use core::fmt;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

pub const MPE_LOWER_MASTER_CHANNEL: u8 = 1;
pub const MPE_UPPER_MASTER_CHANNEL: u8 = 16;
pub const MPE_MEMBER_CHANNELS: usize = 15;
pub const COMPILED_MPE_POINTS: usize = 64;
pub const MIN_PITCH_BEND_SEMITONES: f32 = -48.0;
pub const MAX_PITCH_BEND_SEMITONES: f32 = 48.0;
pub const DEFAULT_PITCH_BEND_SEMITONES: f32 = 0.0;
pub const MIN_NORMALIZED_EXPR: f32 = 0.0;
pub const MAX_NORMALIZED_EXPR: f32 = 1.0;
pub const DEFAULT_PRESSURE_VALUE: f32 = 0.0;
pub const DEFAULT_SLIDE_VALUE: f32 = 0.5;
pub const DEFAULT_PITCH_BEND_RANGE_SEMITONES: u8 = 48;
pub const MIN_PITCH_BEND_RANGE_SEMITONES: u8 = 1;
pub const MAX_PITCH_BEND_RANGE_SEMITONES: u8 = 96;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const MIN_SMOOTH_MS: f32 = 0.0;
pub const MAX_SMOOTH_MS: f32 = 500.0;
pub const DEFAULT_PITCH_SMOOTH_MS: f32 = 4.0;
pub const DEFAULT_PRESSURE_SMOOTH_MS: f32 = 6.0;
pub const DEFAULT_SLIDE_SMOOTH_MS: f32 = 5.0;
pub const MIN_EXPONENTIAL_CURVATURE: f32 = -4.0;
pub const MAX_EXPONENTIAL_CURVATURE: f32 = 4.0;
pub const MAX_KEYFRAMES_PER_LANE: usize = 256;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeLaneDspError {
    InvalidSampleRate,
    InvalidMemberChannel { index: usize },
    InvalidPitchBendRange { semitones: u8 },
    InvalidSmoothTime,
    InvalidMidiNote { note: u8 },
    BufferLengthMismatch { expected: usize, actual: usize },
    EmptyKeyframes,
    TooManyKeyframes { count: usize },
    UnsortedKeyframes,
    InvalidKeyframeValue,
}

impl fmt::Display for MpeLaneDspError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate => {
                f.write_str("采样率无效：必须为有限值且位于 8000 至 384000 Hz 之间")
            }
            Self::InvalidMemberChannel { index } => {
                write!(f, "成员通道索引越界：{index}，有效范围为 0 至 14")
            }
            Self::InvalidPitchBendRange { semitones } => {
                write!(f, "弯音范围无效：{semitones} 半音，有效范围为 1 至 96 半音")
            }
            Self::InvalidSmoothTime => {
                f.write_str("平滑时间无效：必须为有限值且位于 0 至 500 毫秒之间")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音符号无效：{note}，有效范围为 0 至 127")
            }
            Self::BufferLengthMismatch { expected, actual } => {
                write!(f, "输出缓冲区长度不匹配：期望 {expected}，实际 {actual}")
            }
            Self::EmptyKeyframes => f.write_str("关键帧列表为空，无法编译表情车道"),
            Self::TooManyKeyframes { count } => {
                write!(
                    f,
                    "关键帧数量超出上限：{count}，单车道最多支持 {MAX_KEYFRAMES_PER_LANE} 个"
                )
            }
            Self::UnsortedKeyframes => f.write_str("关键帧时间未按非递减顺序排列或包含非有限值"),
            Self::InvalidKeyframeValue => f.write_str("关键帧数值无效：包含 NaN 或无穷大"),
        }
    }
}

impl std::error::Error for MpeLaneDspError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum MpeZoneKind {
    #[default]
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub const fn master_channel(self) -> u8 {
        match self {
            Self::Lower => MPE_LOWER_MASTER_CHANNEL,
            Self::Upper => MPE_UPPER_MASTER_CHANNEL,
        }
    }

    pub const fn member_midi_channel(self, member_index: usize) -> Option<u8> {
        if member_index >= MPE_MEMBER_CHANNELS {
            return None;
        }
        match self {
            Self::Lower => Some((member_index as u8) + 2),
            Self::Upper => Some(15 - (member_index as u8)),
        }
    }

    pub const fn member_index_from_midi_channel(self, midi_channel: u8) -> Option<usize> {
        match self {
            Self::Lower => {
                if midi_channel >= 2 && midi_channel <= 16 {
                    Some((midi_channel - 2) as usize)
                } else {
                    None
                }
            }
            Self::Upper => {
                if midi_channel >= 1 && midi_channel <= 15 {
                    Some((15 - midi_channel) as usize)
                } else {
                    None
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExpressionLaneKind {
    PitchBend,
    Pressure,
    Slide,
}

impl ExpressionLaneKind {
    pub const ALL: [Self; 3] = [Self::PitchBend, Self::Pressure, Self::Slide];

    pub const fn value_bounds(self) -> (f32, f32) {
        match self {
            Self::PitchBend => (MIN_PITCH_BEND_SEMITONES, MAX_PITCH_BEND_SEMITONES),
            Self::Pressure | Self::Slide => (MIN_NORMALIZED_EXPR, MAX_NORMALIZED_EXPR),
        }
    }

    pub const fn default_value(self) -> f32 {
        match self {
            Self::PitchBend => DEFAULT_PITCH_BEND_SEMITONES,
            Self::Pressure => DEFAULT_PRESSURE_VALUE,
            Self::Slide => DEFAULT_SLIDE_VALUE,
        }
    }

    pub fn sanitize(self, value: f32) -> f32 {
        let (min, max) = self.value_bounds();
        sanitize_f32(value, self.default_value(), min, max)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ExpressionCurveMode {
    #[default]
    Linear,
    Exponential {
        curvature: f32,
    },
    SCurve,
    Step,
}

impl ExpressionCurveMode {
    pub fn evaluate_t(self, t: f32) -> f32 {
        let u = sanitize_f32(t, 0.0, 0.0, 1.0);
        match self {
            Self::Linear => u,
            Self::Exponential { curvature } => {
                let k = sanitize_f32(
                    curvature,
                    0.0,
                    MIN_EXPONENTIAL_CURVATURE,
                    MAX_EXPONENTIAL_CURVATURE,
                );
                if k.abs() < 1e-4 {
                    u
                } else {
                    let denom = k.exp() - 1.0;
                    let numer = (k * u).exp() - 1.0;
                    if denom.is_finite() && denom.abs() > 1e-6 && numer.is_finite() {
                        sanitize_f32(numer / denom, u, 0.0, 1.0)
                    } else {
                        u
                    }
                }
            }
            Self::SCurve => sanitize_f32(u * u * (3.0 - 2.0 * u), u, 0.0, 1.0),
            Self::Step => {
                if u < 1.0 {
                    0.0
                } else {
                    1.0
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpressionKeyframeSpec {
    pub time_norm: f32,
    pub value: f32,
    pub curve: ExpressionCurveMode,
}

pub fn sanitize_f32(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
    let safe_fallback = if fallback.is_finite() {
        fallback.clamp(min, max)
    } else if min <= 0.0 && max >= 0.0 {
        0.0
    } else {
        min
    };
    let raw = if value.is_finite() {
        value.clamp(min, max)
    } else {
        safe_fallback
    };
    let flushed = if raw.is_subnormal() || raw.abs() < DENORMAL_FLUSH_THRESHOLD {
        if min <= 0.0 && max >= 0.0 { 0.0 } else { raw }
    } else {
        raw
    };
    if flushed == 0.0 { 0.0 } else { flushed }
}

pub fn sanitize_with_flag(value: f32, fallback: f32, min: f32, max: f32) -> (f32, bool) {
    let was_abnormal = !value.is_finite()
        || value.is_subnormal()
        || (value != 0.0 && value.abs() < DENORMAL_FLUSH_THRESHOLD);
    let clean = sanitize_f32(value, fallback, min, max);
    (clean, was_abnormal)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledNoteExpressionLane {
    pub samples: [f32; COMPILED_MPE_POINTS],
    pub default_value: f32,
    pub min_value: f32,
    pub max_value: f32,
    pub active: bool,
}

impl CompiledNoteExpressionLane {
    pub fn constant(kind: ExpressionLaneKind, value: f32) -> Self {
        let (min_value, max_value) = kind.value_bounds();
        let default_value = kind.default_value();
        let clean = sanitize_f32(value, default_value, min_value, max_value);
        Self {
            samples: [clean; COMPILED_MPE_POINTS],
            default_value,
            min_value,
            max_value,
            active: (clean - default_value).abs() > DENORMAL_FLUSH_THRESHOLD,
        }
    }

    pub fn inactive(kind: ExpressionLaneKind) -> Self {
        let (min_value, max_value) = kind.value_bounds();
        let default_value = kind.default_value();
        Self {
            samples: [default_value; COMPILED_MPE_POINTS],
            default_value,
            min_value,
            max_value,
            active: false,
        }
    }

    pub fn compile_from_keyframes(
        kind: ExpressionLaneKind,
        keyframes: &[ExpressionKeyframeSpec],
    ) -> Result<Self, MpeLaneDspError> {
        if keyframes.is_empty() {
            return Err(MpeLaneDspError::EmptyKeyframes);
        }
        if keyframes.len() > MAX_KEYFRAMES_PER_LANE {
            return Err(MpeLaneDspError::TooManyKeyframes {
                count: keyframes.len(),
            });
        }
        let (min_value, max_value) = kind.value_bounds();
        let default_value = kind.default_value();
        let mut prev_time = -1.0_f32;
        for kf in keyframes {
            if !kf.time_norm.is_finite() || kf.time_norm < 0.0 || kf.time_norm > 1.0 {
                return Err(MpeLaneDspError::UnsortedKeyframes);
            }
            if kf.time_norm < prev_time {
                return Err(MpeLaneDspError::UnsortedKeyframes);
            }
            if !kf.value.is_finite() {
                return Err(MpeLaneDspError::InvalidKeyframeValue);
            }
            prev_time = kf.time_norm;
        }
        let mut samples = [default_value; COMPILED_MPE_POINTS];
        let denom = (COMPILED_MPE_POINTS - 1) as f32;
        let mut i = 0_usize;
        while i < COMPILED_MPE_POINTS {
            let t = (i as f32) / denom;
            let raw = evaluate_keyframes(keyframes, t, default_value);
            samples[i] = sanitize_f32(raw, default_value, min_value, max_value);
            i += 1;
        }
        Ok(Self {
            samples,
            default_value,
            min_value,
            max_value,
            active: true,
        })
    }

    pub fn sample_normalized(&self, time_norm: f32) -> f32 {
        if !self.active {
            return sanitize_f32(
                self.default_value,
                self.default_value,
                self.min_value,
                self.max_value,
            );
        }
        let clamped = sanitize_f32(time_norm, 0.0, 0.0, 1.0);
        let scaled = clamped * ((COMPILED_MPE_POINTS - 1) as f32);
        let base_idx = (scaled as usize).min(COMPILED_MPE_POINTS - 1);
        let next_idx = (base_idx + 1).min(COMPILED_MPE_POINTS - 1);
        let frac = (scaled - (base_idx as f32)).clamp(0.0, 1.0);
        let a = sanitize_f32(
            self.samples[base_idx],
            self.default_value,
            self.min_value,
            self.max_value,
        );
        let b = sanitize_f32(
            self.samples[next_idx],
            self.default_value,
            self.min_value,
            self.max_value,
        );
        sanitize_f32(
            a + (b - a) * frac,
            self.default_value,
            self.min_value,
            self.max_value,
        )
    }

    pub fn sample_shifted(&self, time_norm: f32, groove_offset_norm: f32) -> f32 {
        let safe_offset = sanitize_f32(groove_offset_norm, 0.0, -1.0, 1.0);
        let safe_time = sanitize_f32(time_norm, 0.0, 0.0, 1.0);
        self.sample_normalized((safe_time - safe_offset).clamp(0.0, 1.0))
    }
}

fn evaluate_keyframes(keyframes: &[ExpressionKeyframeSpec], time_norm: f32, fallback: f32) -> f32 {
    let first = match keyframes.first() {
        Some(kf) => kf,
        None => return fallback,
    };
    if time_norm <= first.time_norm {
        return first.value;
    }
    let last = match keyframes.last() {
        Some(kf) => kf,
        None => return fallback,
    };
    if time_norm >= last.time_norm {
        return last.value;
    }
    let mut idx = 0_usize;
    while idx + 1 < keyframes.len() {
        let left = keyframes[idx];
        let right = keyframes[idx + 1];
        if time_norm >= left.time_norm && time_norm <= right.time_norm {
            let span = right.time_norm - left.time_norm;
            if span <= DENORMAL_FLUSH_THRESHOLD {
                return right.value;
            }
            let local_t = (time_norm - left.time_norm) / span;
            let shaped = left.curve.evaluate_t(local_t);
            return left.value + (right.value - left.value) * shaped;
        }
        idx += 1;
    }
    last.value
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeSmoothConfig {
    pub pitch_smooth_ms: f32,
    pub pressure_smooth_ms: f32,
    pub slide_smooth_ms: f32,
}

impl Default for MpeSmoothConfig {
    fn default() -> Self {
        Self {
            pitch_smooth_ms: DEFAULT_PITCH_SMOOTH_MS,
            pressure_smooth_ms: DEFAULT_PRESSURE_SMOOTH_MS,
            slide_smooth_ms: DEFAULT_SLIDE_SMOOTH_MS,
        }
    }
}

impl MpeSmoothConfig {
    pub fn validate(self) -> Result<Self, MpeLaneDspError> {
        let values = [
            self.pitch_smooth_ms,
            self.pressure_smooth_ms,
            self.slide_smooth_ms,
        ];
        for v in values {
            if !v.is_finite() || v < MIN_SMOOTH_MS || v > MAX_SMOOTH_MS {
                return Err(MpeLaneDspError::InvalidSmoothTime);
            }
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnePoleSmoother {
    current: f32,
    target: f32,
    coeff: f32,
    min_value: f32,
    max_value: f32,
    default_value: f32,
}

impl OnePoleSmoother {
    pub fn new(
        min_value: f32,
        max_value: f32,
        default_value: f32,
        sample_rate_hz: f32,
        smooth_ms: f32,
    ) -> Result<Self, MpeLaneDspError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_smooth_ms(smooth_ms)?;
        let clean_default = sanitize_f32(default_value, min_value, min_value, max_value);
        let coeff = compute_one_pole_coeff(sample_rate_hz, smooth_ms);
        Ok(Self {
            current: clean_default,
            target: clean_default,
            coeff,
            min_value,
            max_value,
            default_value: clean_default,
        })
    }

    pub fn set_sample_rate_and_time(
        &mut self,
        sample_rate_hz: f32,
        smooth_ms: f32,
    ) -> Result<(), MpeLaneDspError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_smooth_ms(smooth_ms)?;
        self.coeff = compute_one_pole_coeff(sample_rate_hz, smooth_ms);
        self.current = sanitize_f32(
            self.current,
            self.default_value,
            self.min_value,
            self.max_value,
        );
        self.target = sanitize_f32(
            self.target,
            self.default_value,
            self.min_value,
            self.max_value,
        );
        Ok(())
    }

    pub fn set_target(&mut self, value: f32) -> bool {
        let (clean, abnormal) =
            sanitize_with_flag(value, self.default_value, self.min_value, self.max_value);
        self.target = clean;
        abnormal
    }

    pub fn snap_to(&mut self, value: f32) -> bool {
        let (clean, abnormal) =
            sanitize_with_flag(value, self.default_value, self.min_value, self.max_value);
        self.target = clean;
        self.current = clean;
        abnormal
    }

    pub fn reset(&mut self) {
        self.current = self.default_value;
        self.target = self.default_value;
    }

    pub fn current(&self) -> f32 {
        self.current
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn coeff(&self) -> f32 {
        self.coeff
    }

    pub fn next_sample(&mut self) -> f32 {
        let target = sanitize_f32(
            self.target,
            self.default_value,
            self.min_value,
            self.max_value,
        );
        let cur = sanitize_f32(
            self.current,
            self.default_value,
            self.min_value,
            self.max_value,
        );
        let diff = target - cur;
        if diff.abs() < DENORMAL_FLUSH_THRESHOLD || self.coeff >= 1.0 {
            self.current = target;
        } else {
            let next = cur + self.coeff * diff;
            self.current = sanitize_f32(next, target, self.min_value, self.max_value);
        }
        self.current
    }
}

pub fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), MpeLaneDspError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(MpeLaneDspError::InvalidSampleRate);
    }
    Ok(())
}

pub fn validate_smooth_ms(smooth_ms: f32) -> Result<(), MpeLaneDspError> {
    if !smooth_ms.is_finite() || smooth_ms < MIN_SMOOTH_MS || smooth_ms > MAX_SMOOTH_MS {
        return Err(MpeLaneDspError::InvalidSmoothTime);
    }
    Ok(())
}

pub fn compute_one_pole_coeff(sample_rate_hz: f32, smooth_ms: f32) -> f32 {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 || !smooth_ms.is_finite() {
        return 1.0;
    }
    if smooth_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = (smooth_ms * 0.001) * sample_rate_hz;
    if !tau_samples.is_finite() || tau_samples <= 1e-6 {
        return 1.0;
    }
    let coeff = 1.0 - (-1.0 / tau_samples).exp();
    sanitize_f32(coeff, 1.0, 0.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeExpressionSample {
    pub pitch_bend_semitones: f32,
    pub pressure: f32,
    pub slide: f32,
}

impl Default for MpeExpressionSample {
    fn default() -> Self {
        Self {
            pitch_bend_semitones: DEFAULT_PITCH_BEND_SEMITONES,
            pressure: DEFAULT_PRESSURE_VALUE,
            slide: DEFAULT_SLIDE_VALUE,
        }
    }
}

pub struct AtomicMpeChannelState {
    active: AtomicBool,
    note_number: AtomicU8,
    pitch_bend_bits: AtomicU32,
    pressure_bits: AtomicU32,
    slide_bits: AtomicU32,
    sequence: AtomicU64,
}

impl AtomicMpeChannelState {
    pub fn new() -> Self {
        Self {
            active: AtomicBool::new(false),
            note_number: AtomicU8::new(0),
            pitch_bend_bits: AtomicU32::new(DEFAULT_PITCH_BEND_SEMITONES.to_bits()),
            pressure_bits: AtomicU32::new(DEFAULT_PRESSURE_VALUE.to_bits()),
            slide_bits: AtomicU32::new(DEFAULT_SLIDE_VALUE.to_bits()),
            sequence: AtomicU64::new(0),
        }
    }

    pub fn publish_note_on(
        &self,
        note_number: u8,
        sample: MpeExpressionSample,
    ) -> Result<(), MpeLaneDspError> {
        if note_number > 127 {
            return Err(MpeLaneDspError::InvalidMidiNote { note: note_number });
        }
        let pitch = ExpressionLaneKind::PitchBend.sanitize(sample.pitch_bend_semitones);
        let pressure = ExpressionLaneKind::Pressure.sanitize(sample.pressure);
        let slide = ExpressionLaneKind::Slide.sanitize(sample.slide);
        self.note_number.store(note_number, Ordering::Relaxed);
        self.pitch_bend_bits
            .store(pitch.to_bits(), Ordering::Relaxed);
        self.pressure_bits
            .store(pressure.to_bits(), Ordering::Relaxed);
        self.slide_bits.store(slide.to_bits(), Ordering::Relaxed);
        self.active.store(true, Ordering::Release);
        self.sequence.fetch_add(1, Ordering::Release);
        Ok(())
    }

    pub fn publish_expression(&self, sample: MpeExpressionSample) {
        let pitch = ExpressionLaneKind::PitchBend.sanitize(sample.pitch_bend_semitones);
        let pressure = ExpressionLaneKind::Pressure.sanitize(sample.pressure);
        let slide = ExpressionLaneKind::Slide.sanitize(sample.slide);
        self.pitch_bend_bits
            .store(pitch.to_bits(), Ordering::Relaxed);
        self.pressure_bits
            .store(pressure.to_bits(), Ordering::Relaxed);
        self.slide_bits.store(slide.to_bits(), Ordering::Relaxed);
        self.sequence.fetch_add(1, Ordering::Release);
    }

    pub fn publish_note_off(&self) {
        self.active.store(false, Ordering::Release);
        self.sequence.fetch_add(1, Ordering::Release);
    }

    pub fn snapshot(&self) -> (bool, u8, MpeExpressionSample, u64) {
        let seq = self.sequence.load(Ordering::Acquire);
        let active = self.active.load(Ordering::Acquire);
        let note_number = self.note_number.load(Ordering::Relaxed);
        let pitch = ExpressionLaneKind::PitchBend
            .sanitize(f32::from_bits(self.pitch_bend_bits.load(Ordering::Relaxed)));
        let pressure = ExpressionLaneKind::Pressure
            .sanitize(f32::from_bits(self.pressure_bits.load(Ordering::Relaxed)));
        let slide = ExpressionLaneKind::Slide
            .sanitize(f32::from_bits(self.slide_bits.load(Ordering::Relaxed)));
        (
            active,
            note_number,
            MpeExpressionSample {
                pitch_bend_semitones: pitch,
                pressure,
                slide,
            },
            seq,
        )
    }
}

impl Default for AtomicMpeChannelState {
    fn default() -> Self {
        Self::new()
    }
}

pub struct AtomicMpeMemberZoneState {
    channels: [AtomicMpeChannelState; MPE_MEMBER_CHANNELS],
}

impl AtomicMpeMemberZoneState {
    pub fn new() -> Self {
        Self {
            channels: core::array::from_fn(|_| AtomicMpeChannelState::new()),
        }
    }

    pub fn channel(&self, member_index: usize) -> Result<&AtomicMpeChannelState, MpeLaneDspError> {
        self.channels
            .get(member_index)
            .ok_or(MpeLaneDspError::InvalidMemberChannel {
                index: member_index,
            })
    }

    pub fn active_channel_count(&self) -> usize {
        let mut count = 0_usize;
        for ch in &self.channels {
            if ch.active.load(Ordering::Acquire) {
                count += 1;
            }
        }
        count
    }

    pub fn reset_all(&self) {
        for ch in &self.channels {
            ch.publish_expression(MpeExpressionSample::default());
            ch.publish_note_off();
        }
    }
}

impl Default for AtomicMpeMemberZoneState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SanitizeStats {
    pub abnormal_inputs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeChannelDsp {
    active: bool,
    note_number: u8,
    pitch: OnePoleSmoother,
    pressure: OnePoleSmoother,
    slide: OnePoleSmoother,
    stats: SanitizeStats,
}

impl MpeChannelDsp {
    pub fn new(sample_rate_hz: f32, config: MpeSmoothConfig) -> Result<Self, MpeLaneDspError> {
        let valid_cfg = config.validate()?;
        Ok(Self {
            active: false,
            note_number: 0,
            pitch: OnePoleSmoother::new(
                MIN_PITCH_BEND_SEMITONES,
                MAX_PITCH_BEND_SEMITONES,
                DEFAULT_PITCH_BEND_SEMITONES,
                sample_rate_hz,
                valid_cfg.pitch_smooth_ms,
            )?,
            pressure: OnePoleSmoother::new(
                MIN_NORMALIZED_EXPR,
                MAX_NORMALIZED_EXPR,
                DEFAULT_PRESSURE_VALUE,
                sample_rate_hz,
                valid_cfg.pressure_smooth_ms,
            )?,
            slide: OnePoleSmoother::new(
                MIN_NORMALIZED_EXPR,
                MAX_NORMALIZED_EXPR,
                DEFAULT_SLIDE_VALUE,
                sample_rate_hz,
                valid_cfg.slide_smooth_ms,
            )?,
            stats: SanitizeStats::default(),
        })
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn note_number(&self) -> u8 {
        self.note_number
    }

    pub fn stats(&self) -> SanitizeStats {
        self.stats
    }

    pub fn set_sample_rate_and_config(
        &mut self,
        sample_rate_hz: f32,
        config: MpeSmoothConfig,
    ) -> Result<(), MpeLaneDspError> {
        let valid_cfg = config.validate()?;
        self.pitch
            .set_sample_rate_and_time(sample_rate_hz, valid_cfg.pitch_smooth_ms)?;
        self.pressure
            .set_sample_rate_and_time(sample_rate_hz, valid_cfg.pressure_smooth_ms)?;
        self.slide
            .set_sample_rate_and_time(sample_rate_hz, valid_cfg.slide_smooth_ms)?;
        Ok(())
    }

    pub fn note_on(
        &mut self,
        note_number: u8,
        initial: MpeExpressionSample,
    ) -> Result<(), MpeLaneDspError> {
        if note_number > 127 {
            return Err(MpeLaneDspError::InvalidMidiNote { note: note_number });
        }
        self.active = true;
        self.note_number = note_number;
        if self.pitch.snap_to(initial.pitch_bend_semitones) {
            self.stats.abnormal_inputs += 1;
        }
        if self.pressure.snap_to(initial.pressure) {
            self.stats.abnormal_inputs += 1;
        }
        if self.slide.snap_to(initial.slide) {
            self.stats.abnormal_inputs += 1;
        }
        Ok(())
    }

    pub fn note_off(&mut self) {
        self.active = false;
        self.pressure.set_target(DEFAULT_PRESSURE_VALUE);
    }

    pub fn set_targets(&mut self, target: MpeExpressionSample) {
        if self.pitch.set_target(target.pitch_bend_semitones) {
            self.stats.abnormal_inputs += 1;
        }
        if self.pressure.set_target(target.pressure) {
            self.stats.abnormal_inputs += 1;
        }
        if self.slide.set_target(target.slide) {
            self.stats.abnormal_inputs += 1;
        }
    }

    pub fn next_sample(&mut self) -> MpeExpressionSample {
        MpeExpressionSample {
            pitch_bend_semitones: self.pitch.next_sample(),
            pressure: self.pressure.next_sample(),
            slide: self.slide.next_sample(),
        }
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.note_number = 0;
        self.pitch.reset();
        self.pressure.reset();
        self.slide.reset();
        self.stats = SanitizeStats::default();
    }
}

pub struct MpeLaneProcessor {
    sample_rate_hz: f32,
    zone_kind: MpeZoneKind,
    pitch_bend_range_semitones: u8,
    smooth_config: MpeSmoothConfig,
    channels: [MpeChannelDsp; MPE_MEMBER_CHANNELS],
}

impl MpeLaneProcessor {
    pub fn new(
        sample_rate_hz: f32,
        zone_kind: MpeZoneKind,
        pitch_bend_range_semitones: u8,
        smooth_config: MpeSmoothConfig,
    ) -> Result<Self, MpeLaneDspError> {
        validate_sample_rate(sample_rate_hz)?;
        if pitch_bend_range_semitones < MIN_PITCH_BEND_RANGE_SEMITONES
            || pitch_bend_range_semitones > MAX_PITCH_BEND_RANGE_SEMITONES
        {
            return Err(MpeLaneDspError::InvalidPitchBendRange {
                semitones: pitch_bend_range_semitones,
            });
        }
        let valid_cfg = smooth_config.validate()?;
        let proto = MpeChannelDsp::new(sample_rate_hz, valid_cfg)?;
        Ok(Self {
            sample_rate_hz,
            zone_kind,
            pitch_bend_range_semitones,
            smooth_config: valid_cfg,
            channels: [proto; MPE_MEMBER_CHANNELS],
        })
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn zone_kind(&self) -> MpeZoneKind {
        self.zone_kind
    }

    pub fn pitch_bend_range_semitones(&self) -> u8 {
        self.pitch_bend_range_semitones
    }

    pub fn smooth_config(&self) -> MpeSmoothConfig {
        self.smooth_config
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), MpeLaneDspError> {
        validate_sample_rate(sample_rate_hz)?;
        for ch in &mut self.channels {
            ch.set_sample_rate_and_config(sample_rate_hz, self.smooth_config)?;
        }
        self.sample_rate_hz = sample_rate_hz;
        Ok(())
    }

    pub fn channel(&self, member_index: usize) -> Result<&MpeChannelDsp, MpeLaneDspError> {
        self.channels
            .get(member_index)
            .ok_or(MpeLaneDspError::InvalidMemberChannel {
                index: member_index,
            })
    }

    pub fn channel_mut(
        &mut self,
        member_index: usize,
    ) -> Result<&mut MpeChannelDsp, MpeLaneDspError> {
        self.channels
            .get_mut(member_index)
            .ok_or(MpeLaneDspError::InvalidMemberChannel {
                index: member_index,
            })
    }

    pub fn sync_from_atomic_zone(&mut self, zone: &AtomicMpeMemberZoneState) {
        let mut idx = 0_usize;
        while idx < MPE_MEMBER_CHANNELS {
            if let Ok(atomic_ch) = zone.channel(idx) {
                let (active, note_number, sample, _seq) = atomic_ch.snapshot();
                let ch = &mut self.channels[idx];
                if active && !ch.is_active() {
                    let _ = ch.note_on(note_number, sample);
                } else if !active && ch.is_active() {
                    ch.note_off();
                } else if active {
                    ch.set_targets(sample);
                }
            }
            idx += 1;
        }
    }

    pub fn apply_compiled_lanes(
        &mut self,
        member_index: usize,
        pitch_lane: &CompiledNoteExpressionLane,
        pressure_lane: &CompiledNoteExpressionLane,
        slide_lane: &CompiledNoteExpressionLane,
        time_norm: f32,
        groove_offset_norm: f32,
    ) -> Result<(), MpeLaneDspError> {
        let ch = self.channel_mut(member_index)?;
        let pitch_bend_semitones = pitch_lane.sample_shifted(time_norm, groove_offset_norm);
        let pressure = pressure_lane.sample_shifted(time_norm, groove_offset_norm);
        let slide = slide_lane.sample_shifted(time_norm, groove_offset_norm);
        ch.set_targets(MpeExpressionSample {
            pitch_bend_semitones,
            pressure,
            slide,
        });
        Ok(())
    }

    pub fn process_channel_block(
        &mut self,
        member_index: usize,
        pitch_out: &mut [f32],
        pressure_out: &mut [f32],
        slide_out: &mut [f32],
    ) -> Result<(), MpeLaneDspError> {
        let frames = pitch_out.len();
        if pressure_out.len() != frames {
            return Err(MpeLaneDspError::BufferLengthMismatch {
                expected: frames,
                actual: pressure_out.len(),
            });
        }
        if slide_out.len() != frames {
            return Err(MpeLaneDspError::BufferLengthMismatch {
                expected: frames,
                actual: slide_out.len(),
            });
        }
        let ch = self.channel_mut(member_index)?;
        let mut i = 0_usize;
        while i < frames {
            let sample = ch.next_sample();
            pitch_out[i] = sample.pitch_bend_semitones;
            pressure_out[i] = sample.pressure;
            slide_out[i] = sample.slide;
            i += 1;
        }
        Ok(())
    }

    pub fn reset_all(&mut self) {
        for ch in &mut self.channels {
            ch.reset();
        }
    }
}

pub fn pitch_bend_to_midi14(semitones: f32, bend_range_semitones: u8) -> u16 {
    let range = (bend_range_semitones.clamp(
        MIN_PITCH_BEND_RANGE_SEMITONES,
        MAX_PITCH_BEND_RANGE_SEMITONES,
    )) as f32;
    let clean = sanitize_f32(semitones, 0.0, -range, range);
    let norm = (clean / range).clamp(-1.0, 1.0);
    let scaled = 8192.0 + norm * 8191.0;
    let rounded = (scaled + 0.5).floor();
    (rounded as i32).clamp(0, 16_383) as u16
}

pub fn midi14_to_pitch_bend(raw: u16, bend_range_semitones: u8) -> f32 {
    let range = (bend_range_semitones.clamp(
        MIN_PITCH_BEND_RANGE_SEMITONES,
        MAX_PITCH_BEND_RANGE_SEMITONES,
    )) as f32;
    let clamped = raw.min(16_383) as f32;
    let norm = (clamped - 8192.0) / 8191.0;
    sanitize_f32(norm * range, 0.0, -range, range)
}

pub fn normalized_to_midi7(value: f32) -> u8 {
    let clean = sanitize_f32(value, 0.0, 0.0, 1.0);
    let rounded = (clean * 127.0 + 0.5).floor();
    (rounded as i32).clamp(0, 127) as u8
}

pub fn midi7_to_normalized(raw: u8) -> f32 {
    let clamped = raw.min(127) as f32;
    sanitize_f32(clamped / 127.0, 0.0, 0.0, 1.0)
}

#[cfg(test)]
mod tests;
