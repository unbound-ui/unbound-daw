use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_TUNING_RANGE_SEMITONES: f64 = 120.0;
const DEFAULT_BRIGHTNESS_OCTAVE_SPAN: f64 = 4.0;
const DEFAULT_VOLUME_MAX_DB: f64 = 6.0;
const DEFAULT_VOLUME_MIN_DB: f64 = -96.0;
const DEFAULT_VIBRATO_MAX_SEMITONES: f64 = 2.0;
const MPE_PITCH_BEND_CENTER: u16 = 8192;
const MPE_PITCH_BEND_MAX: u16 = 16383;
const MPE_7BIT_MAX: u8 = 127;
const MPE_14BIT_MAX: u16 = 16383;
const CUSTOM_TYPE_ID_MIN: u32 = 100000;

#[derive(Debug, Clone, PartialEq)]
pub enum NoteExpressionError {
    InvalidNormalizedValue {
        value: f64,
    },
    InvalidPhysicalValue {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidRange {
        min: f64,
        max: f64,
    },
    InvalidNoteId {
        note_id: i32,
    },
    InvalidCustomTypeId {
        raw_id: u32,
    },
    UnknownTypeId {
        type_id: NoteExpressionTypeId,
    },
    InvalidCurveParameter {
        shape: f64,
    },
    InvalidBlockLength {
        block_len: usize,
    },
    InvalidMpeZoneConfig {
        reason: String,
    },
    InvalidMpeChannel {
        channel: u8,
    },
    InvalidMpeDataValue {
        field: String,
        value: u16,
        max_allowed: u16,
    },
    ChannelNotAllocated {
        channel: u8,
    },
    NoteNotAllocated {
        note_id: NoteId,
    },
    NoAvailableMpeChannel,
    InvalidRouteWeight {
        weight: f64,
    },
    EmptyArbitrationBatch,
    UnsupportedBridgeType {
        type_id: NoteExpressionTypeId,
    },
}

impl fmt::Display for NoteExpressionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNormalizedValue { value } => {
                write!(f, "归一化表达值非法（需在 [0.0, 1.0] 有限范围内）：{value}")
            }
            Self::InvalidPhysicalValue { value, min, max } => {
                write!(f, "物理表达值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidRange { min, max } => {
                write!(
                    f,
                    "物理值域配置无效：下限 {min} 必须严格小于上限 {max} 且均为有限数"
                )
            }
            Self::InvalidNoteId { note_id } => {
                write!(f, "音符标识无效（必须为非负整数）：{note_id}")
            }
            Self::InvalidCustomTypeId { raw_id } => {
                write!(
                    f,
                    "自定义表达类型编号 {raw_id} 非法（必须不小于 {CUSTOM_TYPE_ID_MIN}）"
                )
            }
            Self::UnknownTypeId { type_id } => {
                write!(f, "未注册的 VST3 音符表达类型：{:?}", type_id)
            }
            Self::InvalidCurveParameter { shape } => {
                write!(f, "指数曲线形状参数非法（需为正有限数）：{shape}")
            }
            Self::InvalidBlockLength { block_len } => {
                write!(f, "音频块采样长度无效（必须大于 0）：{block_len}")
            }
            Self::InvalidMpeZoneConfig { reason } => {
                write!(f, "MPE 分区配置无效：{reason}")
            }
            Self::InvalidMpeChannel { channel } => {
                write!(
                    f,
                    "MIDI 通道编号 {channel} 超出 0..=15 或不属于当前 MPE 成员通道"
                )
            }
            Self::InvalidMpeDataValue {
                field,
                value,
                max_allowed,
            } => {
                write!(
                    f,
                    "MPE 字段「{field}」取值 {value} 超出允许上限 {max_allowed}"
                )
            }
            Self::ChannelNotAllocated { channel } => {
                write!(f, "MPE 成员通道 {channel} 当前未绑定任何活动音符")
            }
            Self::NoteNotAllocated { note_id } => {
                write!(f, "音符 {} 当前未映射到任何 MPE 成员通道", note_id.as_i32())
            }
            Self::NoAvailableMpeChannel => {
                write!(f, "MPE 分区无可用成员通道且未启用声部抢占策略")
            }
            Self::InvalidRouteWeight { weight } => {
                write!(f, "并发路由权重非法（需为非负有限数）：{weight}")
            }
            Self::EmptyArbitrationBatch => {
                write!(f, "并发路由冲突仲裁批次为空，无法执行仲裁")
            }
            Self::UnsupportedBridgeType { type_id } => {
                write!(f, "当前 MPE 桥接配置不支持映射表达类型：{:?}", type_id)
            }
        }
    }
}

impl Error for NoteExpressionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteId(i32);

impl NoteId {
    pub fn new(raw: i32) -> Result<Self, NoteExpressionError> {
        if raw < 0 {
            return Err(NoteExpressionError::InvalidNoteId { note_id: raw });
        }
        Ok(Self(raw))
    }

    pub fn as_i32(self) -> i32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteExpressionTypeId {
    Volume,
    Pan,
    Tuning,
    Vibrato,
    Expression,
    Brightness,
    Custom(u32),
}

impl NoteExpressionTypeId {
    pub fn custom(raw_id: u32) -> Result<Self, NoteExpressionError> {
        if raw_id < CUSTOM_TYPE_ID_MIN {
            return Err(NoteExpressionError::InvalidCustomTypeId { raw_id });
        }
        Ok(Self::Custom(raw_id))
    }

    pub fn to_vst3_raw_id(self) -> u32 {
        match self {
            Self::Volume => 0,
            Self::Pan => 1,
            Self::Tuning => 2,
            Self::Vibrato => 3,
            Self::Expression => 4,
            Self::Brightness => 5,
            Self::Custom(id) => id,
        }
    }

    pub fn from_vst3_raw_id(raw_id: u32) -> Result<Self, NoteExpressionTypeIdError> {
        match raw_id {
            0 => Ok(Self::Volume),
            1 => Ok(Self::Pan),
            2 => Ok(Self::Tuning),
            3 => Ok(Self::Vibrato),
            4 => Ok(Self::Expression),
            5 => Ok(Self::Brightness),
            id if id >= CUSTOM_TYPE_ID_MIN => Ok(Self::Custom(id)),
            id => Err(NoteExpressionTypeIdError { raw_id: id }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteExpressionTypeIdError {
    pub raw_id: u32,
}

impl fmt::Display for NoteExpressionTypeIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "未知或保留的 VST3 音符表达类型编号：{}", self.raw_id)
    }
}

impl Error for NoteExpressionTypeIdError {}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteExpressionTypeDescriptor {
    pub type_id: NoteExpressionTypeId,
    pub normalized_default: f64,
    pub min_physical: f64,
    pub max_physical: f64,
    pub unit_label: String,
    pub is_bipolar: bool,
    pub is_absolute: bool,
    pub is_one_shot: bool,
    pub step_count: u32,
}

impl NoteExpressionTypeDescriptor {
    pub fn standard(type_id: NoteExpressionTypeId) -> Self {
        match type_id {
            NoteExpressionTypeId::Volume => Self {
                type_id,
                normalized_default: 0.5,
                min_physical: DEFAULT_VOLUME_MIN_DB,
                max_physical: DEFAULT_VOLUME_MAX_DB,
                unit_label: String::from("dB"),
                is_bipolar: false,
                is_absolute: false,
                is_one_shot: false,
                step_count: 0,
            },
            NoteExpressionTypeId::Pan => Self {
                type_id,
                normalized_default: 0.5,
                min_physical: -1.0,
                max_physical: 1.0,
                unit_label: String::from("声像"),
                is_bipolar: true,
                is_absolute: true,
                is_one_shot: false,
                step_count: 0,
            },
            NoteExpressionTypeId::Tuning => Self {
                type_id,
                normalized_default: 0.5,
                min_physical: -DEFAULT_TUNING_RANGE_SEMITONES,
                max_physical: DEFAULT_TUNING_RANGE_SEMITONES,
                unit_label: String::from("半音"),
                is_bipolar: true,
                is_absolute: false,
                is_one_shot: false,
                step_count: 0,
            },
            NoteExpressionTypeId::Vibrato => Self {
                type_id,
                normalized_default: 0.0,
                min_physical: 0.0,
                max_physical: DEFAULT_VIBRATO_MAX_SEMITONES,
                unit_label: String::from("半音深度"),
                is_bipolar: false,
                is_absolute: false,
                is_one_shot: false,
                step_count: 0,
            },
            NoteExpressionTypeId::Expression => Self {
                type_id,
                normalized_default: 1.0,
                min_physical: 0.0,
                max_physical: 1.0,
                unit_label: String::from("表情系数"),
                is_bipolar: false,
                is_absolute: true,
                is_one_shot: false,
                step_count: 0,
            },
            NoteExpressionTypeId::Brightness => Self {
                type_id,
                normalized_default: 0.5,
                min_physical: -DEFAULT_BRIGHTNESS_OCTAVE_SPAN * 0.5,
                max_physical: DEFAULT_BRIGHTNESS_OCTAVE_SPAN * 0.5,
                unit_label: String::from("倍频程倾斜"),
                is_bipolar: true,
                is_absolute: false,
                is_one_shot: false,
                step_count: 0,
            },
            NoteExpressionTypeId::Custom(id) => Self {
                type_id: NoteExpressionTypeId::Custom(id),
                normalized_default: 0.0,
                min_physical: 0.0,
                max_physical: 1.0,
                unit_label: String::from("自定义"),
                is_bipolar: false,
                is_absolute: true,
                is_one_shot: false,
                step_count: 0,
            },
        }
    }

    pub fn validate(&self) -> Result<(), NoteExpressionError> {
        validate_normalized(self.normalized_default)?;
        if !self.min_physical.is_finite()
            || !self.max_physical.is_finite()
            || self.min_physical >= self.max_physical
        {
            return Err(NoteExpressionError::InvalidRange {
                min: self.min_physical,
                max: self.max_physical,
            });
        }
        if let NoteExpressionTypeId::Custom(raw_id) = self.type_id
            && raw_id < CUSTOM_TYPE_ID_MIN
        {
            return Err(NoteExpressionError::InvalidCustomTypeId { raw_id });
        }
        Ok(())
    }

    pub fn normalized_to_physical(&self, normalized: f64) -> Result<f64, NoteExpressionError> {
        self.validate()?;
        validate_normalized(normalized)?;
        let span = self.max_physical - self.min_physical;
        Ok(self.min_physical + normalized * span)
    }

    pub fn physical_to_normalized(&self, physical: f64) -> Result<f64, NoteExpressionError> {
        self.validate()?;
        if !physical.is_finite() || physical < self.min_physical || physical > self.max_physical {
            return Err(NoteExpressionError::InvalidPhysicalValue {
                value: physical,
                min: self.min_physical,
                max: self.max_physical,
            });
        }
        let span = self.max_physical - self.min_physical;
        Ok(((physical - self.min_physical) / span).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TuningPhysicalValue {
    pub semitones: f64,
    pub cents: f64,
    pub frequency_ratio: f64,
}

impl TuningPhysicalValue {
    pub fn from_normalized(
        normalized: f64,
        range_semitones: f64,
    ) -> Result<Self, NoteExpressionError> {
        validate_normalized(normalized)?;
        if !range_semitones.is_finite() || range_semitones <= 0.0 {
            return Err(NoteExpressionError::InvalidRange {
                min: -range_semitones,
                max: range_semitones,
            });
        }
        let semitones = (normalized - 0.5) * 2.0 * range_semitones;
        let cents = semitones * 100.0;
        let frequency_ratio = 2.0_f64.powf(semitones / 12.0);
        Ok(Self {
            semitones,
            cents,
            frequency_ratio,
        })
    }

    pub fn to_normalized(semitones: f64, range_semitones: f64) -> Result<f64, NoteExpressionError> {
        if !range_semitones.is_finite() || range_semitones <= 0.0 {
            return Err(NoteExpressionError::InvalidRange {
                min: -range_semitones,
                max: range_semitones,
            });
        }
        if !semitones.is_finite() || semitones < -range_semitones || semitones > range_semitones {
            return Err(NoteExpressionError::InvalidPhysicalValue {
                value: semitones,
                min: -range_semitones,
                max: range_semitones,
            });
        }
        Ok((0.5 + semitones / (2.0 * range_semitones)).clamp(0.0, 1.0))
    }

    pub fn target_frequency_hz(
        self,
        base_midi_pitch: u8,
        reference_a4_hz: f64,
    ) -> Result<f64, NoteExpressionError> {
        if !reference_a4_hz.is_finite() || reference_a4_hz <= 0.0 {
            return Err(NoteExpressionError::InvalidPhysicalValue {
                value: reference_a4_hz,
                min: f64::MIN_POSITIVE,
                max: f64::MAX,
            });
        }
        let base_semitones_from_a4 = f64::from(base_midi_pitch) - 69.0;
        let base_hz = reference_a4_hz * 2.0_f64.powf(base_semitones_from_a4 / 12.0);
        Ok(base_hz * self.frequency_ratio)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicBrightnessProfile {
    pub normalized_brightness: f64,
    pub spectral_tilt_octaves: f64,
    pub cutoff_multiplier: f64,
    pub upper_harmonic_gain: f64,
    pub odd_harmonic_emphasis: f64,
}

impl HarmonicBrightnessProfile {
    pub fn from_normalized(
        normalized_brightness: f64,
        octave_span: f64,
    ) -> Result<Self, NoteExpressionError> {
        validate_normalized(normalized_brightness)?;
        if !octave_span.is_finite() || octave_span <= 0.0 {
            return Err(NoteExpressionError::InvalidRange {
                min: -octave_span * 0.5,
                max: octave_span * 0.5,
            });
        }
        let centered = normalized_brightness - 0.5;
        let spectral_tilt_octaves = centered * octave_span;
        let cutoff_multiplier = 2.0_f64.powf(spectral_tilt_octaves);
        let upper_harmonic_gain = normalized_brightness.powf(1.5);
        let odd_harmonic_emphasis = (0.5 + centered * 0.8).clamp(0.1, 0.9);
        Ok(Self {
            normalized_brightness,
            spectral_tilt_octaves,
            cutoff_multiplier,
            upper_harmonic_gain,
            odd_harmonic_emphasis,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveInterpolation {
    Step,
    Linear,
    SmoothCubic,
    Exponential(f64),
}

impl CurveInterpolation {
    pub fn validate(self) -> Result<(), NoteExpressionError> {
        if let Self::Exponential(shape) = self
            && (!shape.is_finite() || shape <= 0.0)
        {
            return Err(NoteExpressionError::InvalidCurveParameter { shape });
        }
        Ok(())
    }

    pub fn interpolate(self, start: f64, end: f64, t: f64) -> f64 {
        let clamped_t = t.clamp(0.0, 1.0);
        match self {
            Self::Step => {
                if clamped_t >= 1.0 {
                    end
                } else {
                    start
                }
            }
            Self::Linear => start + (end - start) * clamped_t,
            Self::SmoothCubic => {
                let s = clamped_t * clamped_t * (3.0 - 2.0 * clamped_t);
                start + (end - start) * s
            }
            Self::Exponential(shape) => {
                let shaped_t = clamped_t.powf(shape);
                start + (end - start) * shaped_t
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpressionBreakpoint {
    pub sample_offset: u64,
    pub normalized_value: f64,
    pub interpolation: CurveInterpolation,
}

impl ExpressionBreakpoint {
    pub fn new(
        sample_offset: u64,
        normalized_value: f64,
        interpolation: CurveInterpolation,
    ) -> Result<Self, NoteExpressionError> {
        validate_normalized(normalized_value)?;
        interpolation.validate()?;
        Ok(Self {
            sample_offset,
            normalized_value,
            interpolation,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleAccurateExpressionEvent {
    pub note_id: NoteId,
    pub type_id: NoteExpressionTypeId,
    pub sample_offset_in_block: u32,
    pub normalized_value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteExpressionEnvelope {
    note_id: NoteId,
    type_id: NoteExpressionTypeId,
    default_value: f64,
    breakpoints: BTreeMap<u64, ExpressionBreakpoint>,
}

impl NoteExpressionEnvelope {
    pub fn new(
        note_id: NoteId,
        type_id: NoteExpressionTypeId,
        default_value: f64,
    ) -> Result<Self, NoteExpressionError> {
        validate_normalized(default_value)?;
        Ok(Self {
            note_id,
            type_id,
            default_value,
            breakpoints: BTreeMap::new(),
        })
    }

    pub fn note_id(&self) -> NoteId {
        self.note_id
    }

    pub fn type_id(&self) -> NoteExpressionTypeId {
        self.type_id
    }

    pub fn default_value(&self) -> f64 {
        self.default_value
    }

    pub fn breakpoint_count(&self) -> usize {
        self.breakpoints.len()
    }

    pub fn insert_breakpoint(
        &mut self,
        breakpoint: ExpressionBreakpoint,
    ) -> Result<(), NoteExpressionError> {
        validate_normalized(breakpoint.normalized_value)?;
        breakpoint.interpolation.validate()?;
        self.breakpoints
            .insert(breakpoint.sample_offset, breakpoint);
        Ok(())
    }

    pub fn evaluate_at_sample(&self, sample_pos: u64) -> f64 {
        if let Some(exact) = self.breakpoints.get(&sample_pos) {
            return exact.normalized_value;
        }
        let prev = self
            .breakpoints
            .range(..sample_pos)
            .next_back()
            .map(|(_, bp)| *bp);
        let next = self
            .breakpoints
            .range(sample_pos..)
            .next()
            .map(|(_, bp)| *bp);
        match (prev, next) {
            (None, None) => self.default_value,
            (None, Some(_)) => self.default_value,
            (Some(p0), None) => p0.normalized_value,
            (Some(p0), Some(p1)) => {
                let span = p1.sample_offset.saturating_sub(p0.sample_offset);
                if span == 0 {
                    return p1.normalized_value;
                }
                let elapsed = sample_pos.saturating_sub(p0.sample_offset);
                let t = (elapsed as f64) / (span as f64);
                p0.interpolation
                    .interpolate(p0.normalized_value, p1.normalized_value, t)
                    .clamp(0.0, 1.0)
            }
        }
    }

    pub fn sample_block(
        &self,
        block_start: u64,
        block_len: usize,
    ) -> Result<Vec<f64>, NoteExpressionError> {
        if block_len == 0 {
            return Err(NoteExpressionError::InvalidBlockLength { block_len });
        }
        let mut out = Vec::with_capacity(block_len);
        for offset in 0..block_len {
            let sample_pos = block_start.saturating_add(offset as u64);
            out.push(self.evaluate_at_sample(sample_pos));
        }
        Ok(out)
    }

    pub fn slice_events_in_block(
        &self,
        block_start: u64,
        block_len: usize,
    ) -> Result<Vec<SampleAccurateExpressionEvent>, NoteExpressionError> {
        if block_len == 0 {
            return Err(NoteExpressionError::InvalidBlockLength { block_len });
        }
        let block_end = block_start.saturating_add(block_len as u64);
        let mut events = Vec::new();
        for (&sample_pos, bp) in self.breakpoints.range(block_start..block_end) {
            let rel = sample_pos.saturating_sub(block_start);
            if let Ok(sample_offset_in_block) = u32::try_from(rel) {
                events.push(SampleAccurateExpressionEvent {
                    note_id: self.note_id,
                    type_id: self.type_id,
                    sample_offset_in_block,
                    normalized_value: bp.normalized_value,
                });
            }
        }
        Ok(events)
    }

    pub fn prune_before(&mut self, sample_pos: u64) {
        let anchor_key = self
            .breakpoints
            .range(..=sample_pos)
            .next_back()
            .map(|(&k, _)| k);
        let keys_to_remove: Vec<u64> = self
            .breakpoints
            .range(..sample_pos)
            .map(|(&k, _)| k)
            .filter(|&k| anchor_key != Some(k))
            .collect();
        for key in keys_to_remove {
            self.breakpoints.remove(&key);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeResolution {
    SevenBit,
    FourteenBit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeZoneConfig {
    pub zone: MpeZoneKind,
    pub member_channel_count: u8,
    pub pitch_bend_range_semitones: f64,
    pub vst3_tuning_range_semitones: f64,
    pub timbre_resolution: MpeResolution,
    pub pressure_resolution: MpeResolution,
    pub pressure_target_type: NoteExpressionTypeId,
    pub allow_voice_stealing: bool,
}

impl MpeZoneConfig {
    pub fn default_lower() -> Self {
        Self {
            zone: MpeZoneKind::Lower,
            member_channel_count: 15,
            pitch_bend_range_semitones: 48.0,
            vst3_tuning_range_semitones: DEFAULT_TUNING_RANGE_SEMITONES,
            timbre_resolution: MpeResolution::FourteenBit,
            pressure_resolution: MpeResolution::FourteenBit,
            pressure_target_type: NoteExpressionTypeId::Expression,
            allow_voice_stealing: true,
        }
    }

    pub fn validate(&self) -> Result<(), NoteExpressionError> {
        if self.member_channel_count == 0 || self.member_channel_count > 15 {
            return Err(NoteExpressionError::InvalidMpeZoneConfig {
                reason: format!(
                    "成员通道数量 {} 必须在 1..=15 之间",
                    self.member_channel_count
                ),
            });
        }
        if !self.pitch_bend_range_semitones.is_finite() || self.pitch_bend_range_semitones <= 0.0 {
            return Err(NoteExpressionError::InvalidMpeZoneConfig {
                reason: format!(
                    "MPE 弯音范围 {} 必须为正有限数",
                    self.pitch_bend_range_semitones
                ),
            });
        }
        if !self.vst3_tuning_range_semitones.is_finite()
            || self.vst3_tuning_range_semitones < self.pitch_bend_range_semitones
        {
            return Err(NoteExpressionError::InvalidMpeZoneConfig {
                reason: format!(
                    "VST3 微音调范围 {} 不得小于 MPE 弯音范围 {}",
                    self.vst3_tuning_range_semitones, self.pitch_bend_range_semitones
                ),
            });
        }
        Ok(())
    }

    pub fn master_channel(&self) -> u8 {
        match self.zone {
            MpeZoneKind::Lower => 0,
            MpeZoneKind::Upper => 15,
        }
    }

    pub fn member_channels(&self) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        match self.zone {
            MpeZoneKind::Lower => {
                for ch in 1..=self.member_channel_count {
                    set.insert(ch);
                }
            }
            MpeZoneKind::Upper => {
                let start = 15u8.saturating_sub(self.member_channel_count);
                for ch in start..15 {
                    set.insert(ch);
                }
            }
        }
        set
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpePerNotePayload {
    PitchBend14(u16),
    TimbreCc74 {
        value: u16,
        resolution: MpeResolution,
    },
    ChannelPressure {
        value: u16,
        resolution: MpeResolution,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpePerNoteMessage {
    pub channel: u8,
    pub sample_offset: u64,
    pub payload: MpePerNotePayload,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vst3NoteExpressionEvent {
    pub note_id: NoteId,
    pub type_id: NoteExpressionTypeId,
    pub sample_offset: u64,
    pub normalized_value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveMpeVoice {
    note_id: NoteId,
    channel: u8,
    midi_pitch: u8,
    allocated_order: u64,
}

#[derive(Debug, Clone)]
pub struct MpeVst3Bridge {
    config: MpeZoneConfig,
    member_channels: BTreeSet<u8>,
    free_channels: BTreeSet<u8>,
    channel_to_voice: BTreeMap<u8, ActiveMpeVoice>,
    note_to_channel: BTreeMap<NoteId, u8>,
    next_note_id: i32,
    allocation_counter: u64,
}

impl MpeVst3Bridge {
    pub fn new(config: MpeZoneConfig) -> Result<Self, NoteExpressionError> {
        config.validate()?;
        let member_channels = config.member_channels();
        let free_channels = member_channels.clone();
        Ok(Self {
            config,
            member_channels,
            free_channels,
            channel_to_voice: BTreeMap::new(),
            note_to_channel: BTreeMap::new(),
            next_note_id: 1,
            allocation_counter: 0,
        })
    }

    pub fn config(&self) -> &MpeZoneConfig {
        &self.config
    }

    pub fn active_voice_count(&self) -> usize {
        self.channel_to_voice.len()
    }

    pub fn channel_for_note(&self, note_id: NoteId) -> Option<u8> {
        self.note_to_channel.get(&note_id).copied()
    }

    pub fn note_for_channel(&self, channel: u8) -> Option<NoteId> {
        self.channel_to_voice.get(&channel).map(|v| v.note_id)
    }

    pub fn midi_pitch_for_channel(&self, channel: u8) -> Option<u8> {
        self.channel_to_voice.get(&channel).map(|v| v.midi_pitch)
    }

    pub fn note_on_mpe(
        &mut self,
        channel: u8,
        midi_pitch: u8,
    ) -> Result<NoteId, NoteExpressionError> {
        if !self.member_channels.contains(&channel) {
            return Err(NoteExpressionError::InvalidMpeChannel { channel });
        }
        if let Some(existing) = self.channel_to_voice.remove(&channel) {
            self.note_to_channel.remove(&existing.note_id);
        }
        let note_id = NoteId::new(self.next_note_id)?;
        self.next_note_id = self.next_note_id.saturating_add(1);
        self.allocation_counter = self.allocation_counter.saturating_add(1);
        self.free_channels.remove(&channel);
        let voice = ActiveMpeVoice {
            note_id,
            channel,
            midi_pitch,
            allocated_order: self.allocation_counter,
        };
        self.channel_to_voice.insert(channel, voice);
        self.note_to_channel.insert(note_id, channel);
        Ok(note_id)
    }

    pub fn note_off_mpe(&mut self, channel: u8) -> Result<NoteId, NoteExpressionError> {
        if !self.member_channels.contains(&channel) {
            return Err(NoteExpressionError::InvalidMpeChannel { channel });
        }
        let voice = self
            .channel_to_voice
            .remove(&channel)
            .ok_or(NoteExpressionError::ChannelNotAllocated { channel })?;
        self.note_to_channel.remove(&voice.note_id);
        self.free_channels.insert(channel);
        Ok(voice.note_id)
    }

    pub fn bind_vst3_note(
        &mut self,
        note_id: NoteId,
        midi_pitch: u8,
    ) -> Result<u8, NoteExpressionError> {
        if let Some(&existing_ch) = self.note_to_channel.get(&note_id) {
            return Ok(existing_ch);
        }
        let channel = if let Some(&free_ch) = self.free_channels.iter().next() {
            self.free_channels.remove(&free_ch);
            free_ch
        } else if self.config.allow_voice_stealing {
            let oldest_channel = self
                .channel_to_voice
                .values()
                .min_by_key(|v| (v.allocated_order, v.channel))
                .map(|v| v.channel)
                .ok_or(NoteExpressionError::NoAvailableMpeChannel)?;
            if let Some(stolen) = self.channel_to_voice.remove(&oldest_channel) {
                self.note_to_channel.remove(&stolen.note_id);
            }
            oldest_channel
        } else {
            return Err(NoteExpressionError::NoAvailableMpeChannel);
        };
        self.allocation_counter = self.allocation_counter.saturating_add(1);
        let voice = ActiveMpeVoice {
            note_id,
            channel,
            midi_pitch,
            allocated_order: self.allocation_counter,
        };
        self.channel_to_voice.insert(channel, voice);
        self.note_to_channel.insert(note_id, channel);
        Ok(channel)
    }

    pub fn release_vst3_note(&mut self, note_id: NoteId) -> Result<u8, NoteExpressionError> {
        let channel = self
            .note_to_channel
            .remove(&note_id)
            .ok_or(NoteExpressionError::NoteNotAllocated { note_id })?;
        self.channel_to_voice.remove(&channel);
        self.free_channels.insert(channel);
        Ok(channel)
    }

    pub fn mpe_pitch_bend_to_vst3_tuning(
        &self,
        bend_14bit: u16,
    ) -> Result<f64, NoteExpressionError> {
        if bend_14bit > MPE_PITCH_BEND_MAX {
            return Err(NoteExpressionError::InvalidMpeDataValue {
                field: String::from("PitchBend14"),
                value: bend_14bit,
                max_allowed: MPE_PITCH_BEND_MAX,
            });
        }
        let ratio = if bend_14bit < MPE_PITCH_BEND_CENTER {
            (f64::from(bend_14bit) - f64::from(MPE_PITCH_BEND_CENTER))
                / f64::from(MPE_PITCH_BEND_CENTER)
        } else {
            (f64::from(bend_14bit) - f64::from(MPE_PITCH_BEND_CENTER))
                / f64::from(MPE_PITCH_BEND_MAX - MPE_PITCH_BEND_CENTER)
        };
        let semitones = ratio * self.config.pitch_bend_range_semitones;
        TuningPhysicalValue::to_normalized(semitones, self.config.vst3_tuning_range_semitones)
    }

    pub fn vst3_tuning_to_mpe_pitch_bend(
        &self,
        normalized_tuning: f64,
    ) -> Result<u16, NoteExpressionError> {
        let tuning = TuningPhysicalValue::from_normalized(
            normalized_tuning,
            self.config.vst3_tuning_range_semitones,
        )?;
        let ratio = (tuning.semitones / self.config.pitch_bend_range_semitones).clamp(-1.0, 1.0);
        let raw = if ratio < 0.0 {
            f64::from(MPE_PITCH_BEND_CENTER) + ratio * f64::from(MPE_PITCH_BEND_CENTER)
        } else {
            f64::from(MPE_PITCH_BEND_CENTER)
                + ratio * f64::from(MPE_PITCH_BEND_MAX - MPE_PITCH_BEND_CENTER)
        };
        let rounded = raw.round().clamp(0.0, f64::from(MPE_PITCH_BEND_MAX)) as u16;
        Ok(rounded)
    }

    pub fn mpe_message_to_vst3(
        &self,
        message: MpePerNoteMessage,
    ) -> Result<Vst3NoteExpressionEvent, NoteExpressionError> {
        if !self.member_channels.contains(&message.channel) {
            return Err(NoteExpressionError::InvalidMpeChannel {
                channel: message.channel,
            });
        }
        let voice = self.channel_to_voice.get(&message.channel).ok_or(
            NoteExpressionError::ChannelNotAllocated {
                channel: message.channel,
            },
        )?;
        let (type_id, normalized_value) = match message.payload {
            MpePerNotePayload::PitchBend14(bend) => (
                NoteExpressionTypeId::Tuning,
                self.mpe_pitch_bend_to_vst3_tuning(bend)?,
            ),
            MpePerNotePayload::TimbreCc74 { value, resolution } => (
                NoteExpressionTypeId::Brightness,
                mpe_scalar_to_normalized("TimbreCc74", value, resolution)?,
            ),
            MpePerNotePayload::ChannelPressure { value, resolution } => (
                self.config.pressure_target_type,
                mpe_scalar_to_normalized("ChannelPressure", value, resolution)?,
            ),
        };
        Ok(Vst3NoteExpressionEvent {
            note_id: voice.note_id,
            type_id,
            sample_offset: message.sample_offset,
            normalized_value,
        })
    }

    pub fn vst3_event_to_mpe(
        &self,
        event: Vst3NoteExpressionEvent,
    ) -> Result<MpePerNoteMessage, NoteExpressionError> {
        validate_normalized(event.normalized_value)?;
        let channel = self.note_to_channel.get(&event.note_id).copied().ok_or(
            NoteExpressionError::NoteNotAllocated {
                note_id: event.note_id,
            },
        )?;
        let payload = if event.type_id == NoteExpressionTypeId::Tuning {
            let bend = self.vst3_tuning_to_mpe_pitch_bend(event.normalized_value)?;
            MpePerNotePayload::PitchBend14(bend)
        } else if event.type_id == NoteExpressionTypeId::Brightness {
            let value =
                normalized_to_mpe_scalar(event.normalized_value, self.config.timbre_resolution)?;
            MpePerNotePayload::TimbreCc74 {
                value,
                resolution: self.config.timbre_resolution,
            }
        } else if event.type_id == self.config.pressure_target_type {
            let value =
                normalized_to_mpe_scalar(event.normalized_value, self.config.pressure_resolution)?;
            MpePerNotePayload::ChannelPressure {
                value,
                resolution: self.config.pressure_resolution,
            }
        } else {
            return Err(NoteExpressionError::UnsupportedBridgeType {
                type_id: event.type_id,
            });
        };
        Ok(MpePerNoteMessage {
            channel,
            sample_offset: event.sample_offset,
            payload,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RouteSourceId {
    pub track_id: u32,
    pub lane_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictArbitrationPolicy {
    HighestPriorityWins,
    LastWriterWins,
    AdditiveSumClamped,
    WeightedAverage,
    MinValue,
    MaxValue,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultiTrackRouteEntry {
    pub source: RouteSourceId,
    pub note_id: NoteId,
    pub type_id: NoteExpressionTypeId,
    pub sample_offset: u64,
    pub normalized_value: f64,
    pub interpolation: CurveInterpolation,
    pub priority: u16,
    pub weight: f64,
    pub sequence_order: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArbitrationAuditRecord {
    pub note_id: NoteId,
    pub type_id: NoteExpressionTypeId,
    pub sample_offset: u64,
    pub resolved_value: f64,
    pub policy_applied: ConflictArbitrationPolicy,
    pub conflict_detected: bool,
    pub winning_sources: Vec<RouteSourceId>,
    pub dropped_sources: Vec<RouteSourceId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteExpressionSnapshot {
    pub note_id: NoteId,
    pub sample_offset: u64,
    pub normalized_values: BTreeMap<NoteExpressionTypeId, f64>,
    pub physical_values: BTreeMap<NoteExpressionTypeId, f64>,
    pub tuning: TuningPhysicalValue,
    pub brightness_profile: HarmonicBrightnessProfile,
}

#[derive(Debug, Clone)]
pub struct NoteExpressionRouter {
    descriptors: BTreeMap<NoteExpressionTypeId, NoteExpressionTypeDescriptor>,
    envelopes: BTreeMap<(NoteId, NoteExpressionTypeId), NoteExpressionEnvelope>,
    default_policy: ConflictArbitrationPolicy,
    type_policies: BTreeMap<NoteExpressionTypeId, ConflictArbitrationPolicy>,
    audit_log: Vec<ArbitrationAuditRecord>,
}

impl NoteExpressionRouter {
    pub fn new(default_policy: ConflictArbitrationPolicy) -> Self {
        let mut descriptors = BTreeMap::new();
        for standard_type in [
            NoteExpressionTypeId::Volume,
            NoteExpressionTypeId::Pan,
            NoteExpressionTypeId::Tuning,
            NoteExpressionTypeId::Vibrato,
            NoteExpressionTypeId::Expression,
            NoteExpressionTypeId::Brightness,
        ] {
            descriptors.insert(
                standard_type,
                NoteExpressionTypeDescriptor::standard(standard_type),
            );
        }
        Self {
            descriptors,
            envelopes: BTreeMap::new(),
            default_policy,
            type_policies: BTreeMap::new(),
            audit_log: Vec::new(),
        }
    }

    pub fn register_descriptor(
        &mut self,
        descriptor: NoteExpressionTypeDescriptor,
    ) -> Result<(), NoteExpressionError> {
        descriptor.validate()?;
        self.descriptors.insert(descriptor.type_id, descriptor);
        Ok(())
    }

    pub fn descriptor(
        &self,
        type_id: NoteExpressionTypeId,
    ) -> Result<&NoteExpressionTypeDescriptor, NoteExpressionError> {
        self.descriptors
            .get(&type_id)
            .ok_or(NoteExpressionError::UnknownTypeId { type_id })
    }

    pub fn set_policy_for_type(
        &mut self,
        type_id: NoteExpressionTypeId,
        policy: ConflictArbitrationPolicy,
    ) -> Result<(), NoteExpressionError> {
        if !self.descriptors.contains_key(&type_id) {
            return Err(NoteExpressionError::UnknownTypeId { type_id });
        }
        self.type_policies.insert(type_id, policy);
        Ok(())
    }

    pub fn policy_for_type(&self, type_id: NoteExpressionTypeId) -> ConflictArbitrationPolicy {
        match self.type_policies.get(&type_id) {
            Some(&policy) => policy,
            None => self.default_policy,
        }
    }

    pub fn audit_log(&self) -> &[ArbitrationAuditRecord] {
        &self.audit_log
    }

    pub fn envelope(
        &self,
        note_id: NoteId,
        type_id: NoteExpressionTypeId,
    ) -> Option<&NoteExpressionEnvelope> {
        self.envelopes.get(&(note_id, type_id))
    }

    pub fn submit_concurrent_routes(
        &mut self,
        entries: &[MultiTrackRouteEntry],
    ) -> Result<Vec<ArbitrationAuditRecord>, NoteExpressionError> {
        if entries.is_empty() {
            return Err(NoteExpressionError::EmptyArbitrationBatch);
        }
        let mut grouped: BTreeMap<(NoteId, NoteExpressionTypeId, u64), Vec<MultiTrackRouteEntry>> =
            BTreeMap::new();
        for &entry in entries {
            if !self.descriptors.contains_key(&entry.type_id) {
                return Err(NoteExpressionError::UnknownTypeId {
                    type_id: entry.type_id,
                });
            }
            validate_normalized(entry.normalized_value)?;
            entry.interpolation.validate()?;
            if !entry.weight.is_finite() || entry.weight < 0.0 {
                return Err(NoteExpressionError::InvalidRouteWeight {
                    weight: entry.weight,
                });
            }
            grouped
                .entry((entry.note_id, entry.type_id, entry.sample_offset))
                .or_default()
                .push(entry);
        }

        let mut batch_records = Vec::with_capacity(grouped.len());
        for ((note_id, type_id, sample_offset), mut candidates) in grouped {
            candidates.sort_by_key(|e| (e.sequence_order, e.source.track_id, e.source.lane_id));
            let descriptor = self.descriptor(type_id)?.clone();
            let policy = self.policy_for_type(type_id);
            let distinct_sources: BTreeSet<RouteSourceId> =
                candidates.iter().map(|c| c.source).collect();
            let conflict_detected = distinct_sources.len() > 1 || candidates.len() > 1;

            let (resolved_value, resolved_interp, winning_sources, dropped_sources) =
                arbitrate_candidates(&candidates, descriptor.normalized_default, policy)?;

            let envelope = match self.envelopes.entry((note_id, type_id)) {
                std::collections::btree_map::Entry::Occupied(occ) => occ.into_mut(),
                std::collections::btree_map::Entry::Vacant(vac) => {
                    let created = NoteExpressionEnvelope::new(
                        note_id,
                        type_id,
                        descriptor.normalized_default,
                    )?;
                    vac.insert(created)
                }
            };
            let bp = ExpressionBreakpoint::new(sample_offset, resolved_value, resolved_interp)?;
            envelope.insert_breakpoint(bp)?;

            let record = ArbitrationAuditRecord {
                note_id,
                type_id,
                sample_offset,
                resolved_value,
                policy_applied: policy,
                conflict_detected,
                winning_sources,
                dropped_sources,
            };
            self.audit_log.push(record.clone());
            batch_records.push(record);
        }
        Ok(batch_records)
    }

    pub fn evaluate_note_snapshot(
        &self,
        note_id: NoteId,
        sample_offset: u64,
    ) -> Result<NoteExpressionSnapshot, NoteExpressionError> {
        let mut normalized_values = BTreeMap::new();
        let mut physical_values = BTreeMap::new();
        for (&type_id, descriptor) in &self.descriptors {
            let norm = match self.envelopes.get(&(note_id, type_id)) {
                Some(env) => env.evaluate_at_sample(sample_offset),
                None => descriptor.normalized_default,
            };
            let phys = descriptor.normalized_to_physical(norm)?;
            normalized_values.insert(type_id, norm);
            physical_values.insert(type_id, phys);
        }

        let tuning_desc = self.descriptor(NoteExpressionTypeId::Tuning)?;
        let tuning_norm = match normalized_values.get(&NoteExpressionTypeId::Tuning) {
            Some(&v) => v,
            None => tuning_desc.normalized_default,
        };
        let tuning_range = (tuning_desc.max_physical - tuning_desc.min_physical) * 0.5;
        let tuning = TuningPhysicalValue::from_normalized(tuning_norm, tuning_range)?;

        let bright_desc = self.descriptor(NoteExpressionTypeId::Brightness)?;
        let bright_norm = match normalized_values.get(&NoteExpressionTypeId::Brightness) {
            Some(&v) => v,
            None => bright_desc.normalized_default,
        };
        let octave_span = bright_desc.max_physical - bright_desc.min_physical;
        let brightness_profile =
            HarmonicBrightnessProfile::from_normalized(bright_norm, octave_span)?;

        Ok(NoteExpressionSnapshot {
            note_id,
            sample_offset,
            normalized_values,
            physical_values,
            tuning,
            brightness_profile,
        })
    }
}

fn validate_normalized(value: f64) -> Result<(), NoteExpressionError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(NoteExpressionError::InvalidNormalizedValue { value });
    }
    Ok(())
}

fn mpe_scalar_to_normalized(
    field: &str,
    value: u16,
    resolution: MpeResolution,
) -> Result<f64, NoteExpressionError> {
    let max_allowed = match resolution {
        MpeResolution::SevenBit => u16::from(MPE_7BIT_MAX),
        MpeResolution::FourteenBit => MPE_14BIT_MAX,
    };
    if value > max_allowed {
        return Err(NoteExpressionError::InvalidMpeDataValue {
            field: String::from(field),
            value,
            max_allowed,
        });
    }
    Ok((f64::from(value) / f64::from(max_allowed)).clamp(0.0, 1.0))
}

fn normalized_to_mpe_scalar(
    normalized: f64,
    resolution: MpeResolution,
) -> Result<u16, NoteExpressionError> {
    validate_normalized(normalized)?;
    let max_allowed = match resolution {
        MpeResolution::SevenBit => u16::from(MPE_7BIT_MAX),
        MpeResolution::FourteenBit => MPE_14BIT_MAX,
    };
    let scaled = (normalized * f64::from(max_allowed)).round();
    Ok(scaled.clamp(0.0, f64::from(max_allowed)) as u16)
}

fn arbitrate_candidates(
    candidates: &[MultiTrackRouteEntry],
    neutral_default: f64,
    policy: ConflictArbitrationPolicy,
) -> Result<
    (
        f64,
        CurveInterpolation,
        Vec<RouteSourceId>,
        Vec<RouteSourceId>,
    ),
    NoteExpressionError,
> {
    let first = candidates
        .first()
        .ok_or(NoteExpressionError::EmptyArbitrationBatch)?;
    match policy {
        ConflictArbitrationPolicy::HighestPriorityWins => {
            let mut winner_idx = 0usize;
            for (idx, item) in candidates.iter().enumerate().skip(1) {
                let best = &candidates[winner_idx];
                let item_key = (
                    item.priority,
                    item.sequence_order,
                    item.source.track_id,
                    item.source.lane_id,
                );
                let best_key = (
                    best.priority,
                    best.sequence_order,
                    best.source.track_id,
                    best.source.lane_id,
                );
                if item_key > best_key {
                    winner_idx = idx;
                }
            }
            let winner = candidates[winner_idx];
            let mut dropped = Vec::new();
            for (idx, item) in candidates.iter().enumerate() {
                if idx != winner_idx {
                    dropped.push(item.source);
                }
            }
            Ok((
                winner.normalized_value,
                winner.interpolation,
                vec![winner.source],
                dropped,
            ))
        }
        ConflictArbitrationPolicy::LastWriterWins => {
            let winner_idx = candidates.len().saturating_sub(1);
            let winner = candidates[winner_idx];
            let mut dropped = Vec::new();
            for (idx, item) in candidates.iter().enumerate() {
                if idx != winner_idx {
                    dropped.push(item.source);
                }
            }
            Ok((
                winner.normalized_value,
                winner.interpolation,
                vec![winner.source],
                dropped,
            ))
        }
        ConflictArbitrationPolicy::AdditiveSumClamped => {
            let mut delta_sum = 0.0;
            let mut winners = Vec::with_capacity(candidates.len());
            for item in candidates {
                delta_sum += item.normalized_value - neutral_default;
                winners.push(item.source);
            }
            let resolved = (neutral_default + delta_sum).clamp(0.0, 1.0);
            let last_interp = match candidates.last() {
                Some(entry) => entry.interpolation,
                None => first.interpolation,
            };
            Ok((resolved, last_interp, winners, Vec::new()))
        }
        ConflictArbitrationPolicy::WeightedAverage => {
            let mut weight_sum = 0.0;
            let mut value_sum = 0.0;
            let mut winners = Vec::new();
            let mut dropped = Vec::new();
            for item in candidates {
                if item.weight > 0.0 {
                    weight_sum += item.weight;
                    value_sum += item.normalized_value * item.weight;
                    winners.push(item.source);
                } else {
                    dropped.push(item.source);
                }
            }
            let resolved = if weight_sum > 0.0 {
                (value_sum / weight_sum).clamp(0.0, 1.0)
            } else {
                neutral_default
            };
            let last_interp = match candidates.last() {
                Some(entry) => entry.interpolation,
                None => first.interpolation,
            };
            Ok((resolved, last_interp, winners, dropped))
        }
        ConflictArbitrationPolicy::MinValue => {
            let mut winner_idx = 0usize;
            for (idx, item) in candidates.iter().enumerate().skip(1) {
                if item.normalized_value < candidates[winner_idx].normalized_value {
                    winner_idx = idx;
                }
            }
            let winner = candidates[winner_idx];
            let mut dropped = Vec::new();
            for (idx, item) in candidates.iter().enumerate() {
                if idx != winner_idx {
                    dropped.push(item.source);
                }
            }
            Ok((
                winner.normalized_value,
                winner.interpolation,
                vec![winner.source],
                dropped,
            ))
        }
        ConflictArbitrationPolicy::MaxValue => {
            let mut winner_idx = 0usize;
            for (idx, item) in candidates.iter().enumerate().skip(1) {
                if item.normalized_value > candidates[winner_idx].normalized_value {
                    winner_idx = idx;
                }
            }
            let winner = candidates[winner_idx];
            let mut dropped = Vec::new();
            for (idx, item) in candidates.iter().enumerate() {
                if idx != winner_idx {
                    dropped.push(item.source);
                }
            }
            Ok((
                winner.normalized_value,
                winner.interpolation,
                vec![winner.source],
                dropped,
            ))
        }
    }
}

#[cfg(test)]
mod tests;
