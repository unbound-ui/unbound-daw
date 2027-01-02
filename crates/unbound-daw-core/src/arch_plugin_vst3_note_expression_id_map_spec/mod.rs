use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const STANDARD_VOLUME_ID: u32 = 0;
const STANDARD_PAN_ID: u32 = 1;
const STANDARD_TUNING_ID: u32 = 2;
const STANDARD_VIBRATO_ID: u32 = 3;
const STANDARD_EXPRESSION_ID: u32 = 4;
const STANDARD_BRIGHTNESS_ID: u32 = 5;
const STANDARD_TEXT_ID: u32 = 6;
const STANDARD_PHONEME_ID: u32 = 7;
const CUSTOM_ID_START: u32 = 100_000;
const INVALID_TYPE_ID: u32 = u32::MAX;
const MAX_MIDI_CHANNEL: u16 = 15;
const MIN_DECIBELS: f64 = -96.0;
const LINEAR_EPSILON: f64 = 1.0e-12;

#[derive(Debug, Clone, PartialEq)]
pub enum NoteExpressionError {
    InvalidTypeId {
        type_id: u32,
    },
    DuplicateTypeId {
        bus_index: u32,
        channel: u16,
        type_id: u32,
    },
    DuplicateCustomSlot {
        bus_index: u32,
        channel: u16,
        slot_name: String,
    },
    TypeNotRegistered {
        bus_index: u32,
        channel: u16,
        type_id: u32,
    },
    InvalidPhysicalRange {
        min: f64,
        max: f64,
        default_value: f64,
    },
    NonFiniteValue {
        field: String,
    },
    InvalidNormalizedValue {
        value: f64,
    },
    InvalidPhysicalValue {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidChannel {
        channel: u16,
    },
    InvalidNoteId {
        note_id: i32,
    },
    InvalidSampleOffset {
        offset: i32,
        block_size: u32,
    },
    NonMonotonicSampleOffset {
        previous: i32,
        current: i32,
    },
    InvalidCurveSteps {
        steps: u32,
    },
    NonNumericExpressionType {
        type_id: u32,
    },
    VoiceAlreadyActive {
        note_id: i32,
    },
    VoiceNotActive {
        note_id: i32,
    },
    RouteCapacityExceeded {
        max_events: usize,
        actual_events: usize,
    },
    InvalidUnitConversion {
        reason: String,
    },
}

impl fmt::Display for NoteExpressionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTypeId { type_id } => {
                write!(f, "无效的音符表情类型 ID: {type_id}")
            }
            Self::DuplicateTypeId {
                bus_index,
                channel,
                type_id,
            } => {
                write!(
                    f,
                    "总线 {bus_index} 通道 {channel} 已注册重复的音符表情类型 ID: {type_id}"
                )
            }
            Self::DuplicateCustomSlot {
                bus_index,
                channel,
                slot_name,
            } => {
                write!(
                    f,
                    "总线 {bus_index} 通道 {channel} 已存在重复的自定义槽位名称: {slot_name}"
                )
            }
            Self::TypeNotRegistered {
                bus_index,
                channel,
                type_id,
            } => {
                write!(
                    f,
                    "总线 {bus_index} 通道 {channel} 未注册音符表情类型 ID: {type_id}"
                )
            }
            Self::InvalidPhysicalRange {
                min,
                max,
                default_value,
            } => {
                write!(
                    f,
                    "无效的物理范围: 最小值 {min}、最大值 {max}、默认值 {default_value}"
                )
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 包含非有限数值")
            }
            Self::InvalidNormalizedValue { value } => {
                write!(f, "归一化数值超出 [0.0, 1.0] 范围: {value}")
            }
            Self::InvalidPhysicalValue { value, min, max } => {
                write!(f, "物理数值 {value} 超出范围 [{min}, {max}]")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "无效的通道编号 {channel}，允许范围为 0..=15")
            }
            Self::InvalidNoteId { note_id } => {
                write!(f, "无效的音符 ID: {note_id}，要求为非负整数")
            }
            Self::InvalidSampleOffset { offset, block_size } => {
                write!(
                    f,
                    "采样偏移 {offset} 超出当前块大小 {block_size} 的有效范围"
                )
            }
            Self::NonMonotonicSampleOffset { previous, current } => {
                write!(
                    f,
                    "采样偏移未保持单调递增: 前值 {previous}，当前值 {current}"
                )
            }
            Self::InvalidCurveSteps { steps } => {
                write!(f, "阶梯曲线步数无效: {steps}，至少需要 1 步")
            }
            Self::NonNumericExpressionType { type_id } => {
                write!(
                    f,
                    "音符表情类型 ID {type_id} 为离散非数值类型，不支持归一化"
                )
            }
            Self::VoiceAlreadyActive { note_id } => {
                write!(f, "音符 ID {note_id} 已处于激活状态")
            }
            Self::VoiceNotActive { note_id } => {
                write!(f, "音符 ID {note_id} 未处于激活状态")
            }
            Self::RouteCapacityExceeded {
                max_events,
                actual_events,
            } => {
                write!(
                    f,
                    "单块路由事件数量超出上限: 上限 {max_events}，实际 {actual_events}"
                )
            }
            Self::InvalidUnitConversion { reason } => {
                write!(f, "物理单位换算失败: {reason}")
            }
        }
    }
}

impl std::error::Error for NoteExpressionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteExpressionKind {
    Volume,
    Pan,
    Tuning,
    Vibrato,
    Expression,
    Brightness,
    Text,
    Phoneme,
    Custom,
}

impl NoteExpressionKind {
    pub fn is_numeric(self) -> bool {
        !matches!(self, Self::Text | Self::Phoneme)
    }

    pub fn standard_id(self) -> Option<u32> {
        match self {
            Self::Volume => Some(STANDARD_VOLUME_ID),
            Self::Pan => Some(STANDARD_PAN_ID),
            Self::Tuning => Some(STANDARD_TUNING_ID),
            Self::Vibrato => Some(STANDARD_VIBRATO_ID),
            Self::Expression => Some(STANDARD_EXPRESSION_ID),
            Self::Brightness => Some(STANDARD_BRIGHTNESS_ID),
            Self::Text => Some(STANDARD_TEXT_ID),
            Self::Phoneme => Some(STANDARD_PHONEME_ID),
            Self::Custom => None,
        }
    }

    pub fn from_type_id(type_id: u32) -> Result<Self, NoteExpressionError> {
        match type_id {
            STANDARD_VOLUME_ID => Ok(Self::Volume),
            STANDARD_PAN_ID => Ok(Self::Pan),
            STANDARD_TUNING_ID => Ok(Self::Tuning),
            STANDARD_VIBRATO_ID => Ok(Self::Vibrato),
            STANDARD_EXPRESSION_ID => Ok(Self::Expression),
            STANDARD_BRIGHTNESS_ID => Ok(Self::Brightness),
            STANDARD_TEXT_ID => Ok(Self::Text),
            STANDARD_PHONEME_ID => Ok(Self::Phoneme),
            id if id >= CUSTOM_ID_START && id < INVALID_TYPE_ID => Ok(Self::Custom),
            _ => Err(NoteExpressionError::InvalidTypeId { type_id }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhysicalUnit {
    LinearGain,
    Decibels,
    PanRatio,
    Semitones,
    Cents,
    NormalizedRatio,
    TextToken,
    CustomUnit(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ValueCurve {
    Linear,
    Quadratic,
    Cubic,
    LogarithmicDecibel,
    ExponentialGain,
    Stepped { steps: u32 },
}

impl ValueCurve {
    pub fn validate(self) -> Result<(), NoteExpressionError> {
        if let Self::Stepped { steps } = self
            && steps == 0
        {
            return Err(NoteExpressionError::InvalidCurveSteps { steps });
        }
        Ok(())
    }

    pub fn apply_normalize(self, linear_t: f64) -> Result<f64, NoteExpressionError> {
        self.validate()?;
        let t = linear_t.clamp(0.0, 1.0);
        let mapped = match self {
            Self::Linear => t,
            Self::Quadratic => t.sqrt(),
            Self::Cubic => t.cbrt(),
            Self::LogarithmicDecibel => {
                let db = MIN_DECIBELS + t * (-MIN_DECIBELS);
                let gain = 10.0_f64.powf(db / 20.0);
                gain.clamp(0.0, 1.0)
            }
            Self::ExponentialGain => {
                let gain = t.max(LINEAR_EPSILON);
                let db = (20.0 * gain.log10()).clamp(MIN_DECIBELS, 0.0);
                ((db - MIN_DECIBELS) / (-MIN_DECIBELS)).clamp(0.0, 1.0)
            }
            Self::Stepped { steps } => {
                let s = steps as f64;
                (t * s).floor().min(s) / s
            }
        };
        Ok(mapped.clamp(0.0, 1.0))
    }

    pub fn apply_denormalize(self, normalized: f64) -> Result<f64, NoteExpressionError> {
        self.validate()?;
        let n = normalized.clamp(0.0, 1.0);
        let mapped = match self {
            Self::Linear => n,
            Self::Quadratic => n * n,
            Self::Cubic => n * n * n,
            Self::LogarithmicDecibel => {
                let gain = n.max(LINEAR_EPSILON);
                let db = (20.0 * gain.log10()).clamp(MIN_DECIBELS, 0.0);
                ((db - MIN_DECIBELS) / (-MIN_DECIBELS)).clamp(0.0, 1.0)
            }
            Self::ExponentialGain => {
                let db = MIN_DECIBELS + n * (-MIN_DECIBELS);
                10.0_f64.powf(db / 20.0).clamp(0.0, 1.0)
            }
            Self::Stepped { steps } => {
                let s = steps as f64;
                (n * s).round().min(s) / s
            }
        };
        Ok(mapped.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NoteExpressionFlags {
    pub is_bipolar: bool,
    pub is_one_shot: bool,
    pub is_absolute: bool,
    pub associated_parameter_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteExpressionValueDesc {
    pub minimum: f64,
    pub maximum: f64,
    pub default_value: f64,
    pub step_count: u32,
    pub unit: PhysicalUnit,
    pub curve: ValueCurve,
}

impl NoteExpressionValueDesc {
    pub fn validate(&self) -> Result<(), NoteExpressionError> {
        if !self.minimum.is_finite() {
            return Err(NoteExpressionError::NonFiniteValue {
                field: String::from("minimum"),
            });
        }
        if !self.maximum.is_finite() {
            return Err(NoteExpressionError::NonFiniteValue {
                field: String::from("maximum"),
            });
        }
        if !self.default_value.is_finite() {
            return Err(NoteExpressionError::NonFiniteValue {
                field: String::from("default_value"),
            });
        }
        if self.maximum <= self.minimum
            || self.default_value < self.minimum
            || self.default_value > self.maximum
        {
            return Err(NoteExpressionError::InvalidPhysicalRange {
                min: self.minimum,
                max: self.maximum,
                default_value: self.default_value,
            });
        }
        self.curve.validate()
    }

    pub fn normalize(&self, plain_value: f64) -> Result<f64, NoteExpressionError> {
        self.validate()?;
        if !plain_value.is_finite() {
            return Err(NoteExpressionError::NonFiniteValue {
                field: String::from("plain_value"),
            });
        }
        if plain_value < self.minimum || plain_value > self.maximum {
            return Err(NoteExpressionError::InvalidPhysicalValue {
                value: plain_value,
                min: self.minimum,
                max: self.maximum,
            });
        }
        let span = self.maximum - self.minimum;
        let linear_t = (plain_value - self.minimum) / span;
        self.curve.apply_normalize(linear_t)
    }

    pub fn normalize_clamped(&self, plain_value: f64) -> Result<f64, NoteExpressionError> {
        self.validate()?;
        if !plain_value.is_finite() {
            return Err(NoteExpressionError::NonFiniteValue {
                field: String::from("plain_value"),
            });
        }
        let clamped = plain_value.clamp(self.minimum, self.maximum);
        self.normalize(clamped)
    }

    pub fn denormalize(&self, normalized: f64) -> Result<f64, NoteExpressionError> {
        self.validate()?;
        if !normalized.is_finite() {
            return Err(NoteExpressionError::NonFiniteValue {
                field: String::from("normalized"),
            });
        }
        if !(0.0..=1.0).contains(&normalized) {
            return Err(NoteExpressionError::InvalidNormalizedValue { value: normalized });
        }
        let linear_t = self.curve.apply_denormalize(normalized)?;
        let span = self.maximum - self.minimum;
        let raw = self.minimum + linear_t * span;
        let quantized = if self.step_count > 0 {
            let steps = self.step_count as f64;
            let idx = (linear_t * steps).round().clamp(0.0, steps);
            self.minimum + (idx / steps) * span
        } else {
            raw
        };
        Ok(quantized.clamp(self.minimum, self.maximum))
    }

    pub fn denormalize_clamped(&self, normalized: f64) -> Result<f64, NoteExpressionError> {
        self.validate()?;
        if !normalized.is_finite() {
            return Err(NoteExpressionError::NonFiniteValue {
                field: String::from("normalized"),
            });
        }
        let clamped = normalized.clamp(0.0, 1.0);
        self.denormalize(clamped)
    }

    pub fn convert_to_unit(
        &self,
        plain_value: f64,
        target_unit: &PhysicalUnit,
    ) -> Result<f64, NoteExpressionError> {
        if !plain_value.is_finite() {
            return Err(NoteExpressionError::NonFiniteValue {
                field: String::from("plain_value"),
            });
        }
        if &self.unit == target_unit {
            return Ok(plain_value);
        }
        match (&self.unit, target_unit) {
            (PhysicalUnit::LinearGain, PhysicalUnit::Decibels) => {
                if plain_value < 0.0 {
                    return Err(NoteExpressionError::InvalidUnitConversion {
                        reason: String::from("线性增益不能为负数"),
                    });
                }
                if plain_value <= LINEAR_EPSILON {
                    Ok(MIN_DECIBELS)
                } else {
                    Ok(20.0 * plain_value.log10())
                }
            }
            (PhysicalUnit::Decibels, PhysicalUnit::LinearGain) => {
                if plain_value <= MIN_DECIBELS {
                    Ok(0.0)
                } else {
                    Ok(10.0_f64.powf(plain_value / 20.0))
                }
            }
            (PhysicalUnit::Semitones, PhysicalUnit::Cents) => Ok(plain_value * 100.0),
            (PhysicalUnit::Cents, PhysicalUnit::Semitones) => Ok(plain_value / 100.0),
            _ => Err(NoteExpressionError::InvalidUnitConversion {
                reason: String::from("不支持的物理单位换算组合"),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteExpressionTypeInfo {
    pub type_id: u32,
    pub kind: NoteExpressionKind,
    pub title: String,
    pub short_title: String,
    pub unit_label: String,
    pub value_desc: NoteExpressionValueDesc,
    pub flags: NoteExpressionFlags,
}

impl NoteExpressionTypeInfo {
    pub fn validate(&self) -> Result<(), NoteExpressionError> {
        let inferred = NoteExpressionKind::from_type_id(self.type_id)?;
        if inferred != self.kind {
            return Err(NoteExpressionError::InvalidTypeId {
                type_id: self.type_id,
            });
        }
        if self.kind.is_numeric() {
            self.value_desc.validate()?;
        }
        Ok(())
    }

    pub fn standard_default(kind: NoteExpressionKind) -> Result<Self, NoteExpressionError> {
        let (type_id, title, short_title, unit_label, value_desc, flags) = match kind {
            NoteExpressionKind::Volume => (
                STANDARD_VOLUME_ID,
                "音量",
                "Vol",
                "gain",
                NoteExpressionValueDesc {
                    minimum: 0.0,
                    maximum: 4.0,
                    default_value: 1.0,
                    step_count: 0,
                    unit: PhysicalUnit::LinearGain,
                    curve: ValueCurve::Linear,
                },
                NoteExpressionFlags {
                    is_bipolar: false,
                    is_one_shot: false,
                    is_absolute: false,
                    associated_parameter_id: None,
                },
            ),
            NoteExpressionKind::Pan => (
                STANDARD_PAN_ID,
                "声像",
                "Pan",
                "",
                NoteExpressionValueDesc {
                    minimum: -1.0,
                    maximum: 1.0,
                    default_value: 0.0,
                    step_count: 0,
                    unit: PhysicalUnit::PanRatio,
                    curve: ValueCurve::Linear,
                },
                NoteExpressionFlags {
                    is_bipolar: true,
                    is_one_shot: false,
                    is_absolute: false,
                    associated_parameter_id: None,
                },
            ),
            NoteExpressionKind::Tuning => (
                STANDARD_TUNING_ID,
                "音高偏移",
                "Tune",
                "st",
                NoteExpressionValueDesc {
                    minimum: -120.0,
                    maximum: 120.0,
                    default_value: 0.0,
                    step_count: 0,
                    unit: PhysicalUnit::Semitones,
                    curve: ValueCurve::Linear,
                },
                NoteExpressionFlags {
                    is_bipolar: true,
                    is_one_shot: false,
                    is_absolute: false,
                    associated_parameter_id: None,
                },
            ),
            NoteExpressionKind::Vibrato => (
                STANDARD_VIBRATO_ID,
                "颤音",
                "Vib",
                "",
                NoteExpressionValueDesc {
                    minimum: 0.0,
                    maximum: 1.0,
                    default_value: 0.0,
                    step_count: 0,
                    unit: PhysicalUnit::NormalizedRatio,
                    curve: ValueCurve::Linear,
                },
                NoteExpressionFlags {
                    is_bipolar: false,
                    is_one_shot: false,
                    is_absolute: false,
                    associated_parameter_id: None,
                },
            ),
            NoteExpressionKind::Expression => (
                STANDARD_EXPRESSION_ID,
                "表情",
                "Expr",
                "",
                NoteExpressionValueDesc {
                    minimum: 0.0,
                    maximum: 1.0,
                    default_value: 1.0,
                    step_count: 0,
                    unit: PhysicalUnit::NormalizedRatio,
                    curve: ValueCurve::Linear,
                },
                NoteExpressionFlags {
                    is_bipolar: false,
                    is_one_shot: false,
                    is_absolute: false,
                    associated_parameter_id: None,
                },
            ),
            NoteExpressionKind::Brightness => (
                STANDARD_BRIGHTNESS_ID,
                "明亮度",
                "Brt",
                "",
                NoteExpressionValueDesc {
                    minimum: 0.0,
                    maximum: 1.0,
                    default_value: 0.5,
                    step_count: 0,
                    unit: PhysicalUnit::NormalizedRatio,
                    curve: ValueCurve::Linear,
                },
                NoteExpressionFlags {
                    is_bipolar: false,
                    is_one_shot: false,
                    is_absolute: false,
                    associated_parameter_id: None,
                },
            ),
            NoteExpressionKind::Text => (
                STANDARD_TEXT_ID,
                "文本表情",
                "Txt",
                "",
                NoteExpressionValueDesc {
                    minimum: 0.0,
                    maximum: 1.0,
                    default_value: 0.0,
                    step_count: 0,
                    unit: PhysicalUnit::TextToken,
                    curve: ValueCurve::Linear,
                },
                NoteExpressionFlags {
                    is_bipolar: false,
                    is_one_shot: true,
                    is_absolute: false,
                    associated_parameter_id: None,
                },
            ),
            NoteExpressionKind::Phoneme => (
                STANDARD_PHONEME_ID,
                "音素表情",
                "Phn",
                "",
                NoteExpressionValueDesc {
                    minimum: 0.0,
                    maximum: 1.0,
                    default_value: 0.0,
                    step_count: 0,
                    unit: PhysicalUnit::TextToken,
                    curve: ValueCurve::Linear,
                },
                NoteExpressionFlags {
                    is_bipolar: false,
                    is_one_shot: true,
                    is_absolute: false,
                    associated_parameter_id: None,
                },
            ),
            NoteExpressionKind::Custom => {
                return Err(NoteExpressionError::InvalidTypeId {
                    type_id: INVALID_TYPE_ID,
                });
            }
        };
        Ok(Self {
            type_id,
            kind,
            title: String::from(title),
            short_title: String::from(short_title),
            unit_label: String::from(unit_label),
            value_desc,
            flags,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NoteExpressionKey {
    pub bus_index: u32,
    pub channel: u16,
    pub type_id: u32,
}

#[derive(Debug, Clone, Default)]
pub struct NoteExpressionRegistry {
    entries: BTreeMap<NoteExpressionKey, NoteExpressionTypeInfo>,
    custom_slots: BTreeMap<(u32, u16, String), u32>,
}

impl NoteExpressionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_type(
        &mut self,
        bus_index: u32,
        channel: u16,
        info: NoteExpressionTypeInfo,
    ) -> Result<(), NoteExpressionError> {
        validate_channel(channel)?;
        info.validate()?;
        let key = NoteExpressionKey {
            bus_index,
            channel,
            type_id: info.type_id,
        };
        if self.entries.contains_key(&key) {
            return Err(NoteExpressionError::DuplicateTypeId {
                bus_index,
                channel,
                type_id: info.type_id,
            });
        }
        if info.kind == NoteExpressionKind::Custom {
            let slot_key = (bus_index, channel, info.title.clone());
            if self.custom_slots.contains_key(&slot_key) {
                return Err(NoteExpressionError::DuplicateCustomSlot {
                    bus_index,
                    channel,
                    slot_name: info.title,
                });
            }
            self.custom_slots.insert(slot_key, info.type_id);
        }
        self.entries.insert(key, info);
        Ok(())
    }

    pub fn register_standard_defaults(
        &mut self,
        bus_index: u32,
        channel: u16,
    ) -> Result<(), NoteExpressionError> {
        let standard_kinds = [
            NoteExpressionKind::Volume,
            NoteExpressionKind::Pan,
            NoteExpressionKind::Tuning,
            NoteExpressionKind::Vibrato,
            NoteExpressionKind::Expression,
            NoteExpressionKind::Brightness,
        ];
        for kind in standard_kinds {
            let info = NoteExpressionTypeInfo::standard_default(kind)?;
            self.register_type(bus_index, channel, info)?;
        }
        Ok(())
    }

    pub fn get_type(
        &self,
        bus_index: u32,
        channel: u16,
        type_id: u32,
    ) -> Option<&NoteExpressionTypeInfo> {
        self.entries.get(&NoteExpressionKey {
            bus_index,
            channel,
            type_id,
        })
    }

    pub fn resolve_by_slot_name(
        &self,
        bus_index: u32,
        channel: u16,
        slot_name: &str,
    ) -> Option<&NoteExpressionTypeInfo> {
        let slot_key = (bus_index, channel, String::from(slot_name));
        let type_id = self.custom_slots.get(&slot_key)?;
        self.get_type(bus_index, channel, *type_id)
    }

    pub fn list_for_channel(&self, bus_index: u32, channel: u16) -> Vec<&NoteExpressionTypeInfo> {
        self.entries
            .iter()
            .filter(|(key, _)| key.bus_index == bus_index && key.channel == channel)
            .map(|(_, value)| value)
            .collect()
    }

    pub fn count_for_channel(&self, bus_index: u32, channel: u16) -> usize {
        self.entries
            .keys()
            .filter(|key| key.bus_index == bus_index && key.channel == channel)
            .count()
    }

    pub fn normalize_event_value(
        &self,
        bus_index: u32,
        channel: u16,
        type_id: u32,
        plain_value: f64,
    ) -> Result<f64, NoteExpressionError> {
        let info = self.get_type(bus_index, channel, type_id).ok_or(
            NoteExpressionError::TypeNotRegistered {
                bus_index,
                channel,
                type_id,
            },
        )?;
        if !info.kind.is_numeric() {
            return Err(NoteExpressionError::NonNumericExpressionType { type_id });
        }
        info.value_desc.normalize(plain_value)
    }

    pub fn denormalize_event_value(
        &self,
        bus_index: u32,
        channel: u16,
        type_id: u32,
        normalized: f64,
    ) -> Result<f64, NoteExpressionError> {
        let info = self.get_type(bus_index, channel, type_id).ok_or(
            NoteExpressionError::TypeNotRegistered {
                bus_index,
                channel,
                type_id,
            },
        )?;
        if !info.kind.is_numeric() {
            return Err(NoteExpressionError::NonNumericExpressionType { type_id });
        }
        info.value_desc.denormalize(normalized)
    }

    pub fn clear_channel(&mut self, bus_index: u32, channel: u16) -> usize {
        let keys_to_remove: Vec<NoteExpressionKey> = self
            .entries
            .keys()
            .copied()
            .filter(|key| key.bus_index == bus_index && key.channel == channel)
            .collect();
        let removed_count = keys_to_remove.len();
        for key in keys_to_remove {
            self.entries.remove(&key);
        }
        let slot_keys_to_remove: Vec<(u32, u16, String)> = self
            .custom_slots
            .keys()
            .filter(|(b, c, _)| *b == bus_index && *c == channel)
            .cloned()
            .collect();
        for slot_key in slot_keys_to_remove {
            self.custom_slots.remove(&slot_key);
        }
        removed_count
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteExpressionRouteTarget {
    NoteId { note_id: i32 },
    ChannelBroadcast { bus_index: u32, channel: u16 },
    AllActiveNotesOnBus { bus_index: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteExpressionEvent {
    pub sample_offset: i32,
    pub bus_index: u32,
    pub channel: u16,
    pub type_id: u32,
    pub note_id: i32,
    pub normalized_value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoutedNoteExpressionEvent {
    pub sample_offset: i32,
    pub bus_index: u32,
    pub channel: u16,
    pub type_id: u32,
    pub target_note_id: i32,
    pub normalized_value: f64,
    pub physical_value: f64,
    pub associated_parameter_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveVoiceState {
    pub note_id: i32,
    pub bus_index: u32,
    pub channel: u16,
    pub pitch: u8,
    pub latest_values: BTreeMap<u32, f64>,
}

#[derive(Debug, Clone)]
pub struct PolyphonicExpressionRouter {
    active_voices: BTreeMap<i32, ActiveVoiceState>,
    voice_keys_by_channel: BTreeMap<(u32, u16), BTreeSet<i32>>,
    max_events_per_block: usize,
}

impl PolyphonicExpressionRouter {
    pub fn new(max_events_per_block: usize) -> Self {
        Self {
            active_voices: BTreeMap::new(),
            voice_keys_by_channel: BTreeMap::new(),
            max_events_per_block,
        }
    }

    pub fn note_on(
        &mut self,
        note_id: i32,
        bus_index: u32,
        channel: u16,
        pitch: u8,
    ) -> Result<(), NoteExpressionError> {
        validate_note_id(note_id)?;
        validate_channel(channel)?;
        if self.active_voices.contains_key(&note_id) {
            return Err(NoteExpressionError::VoiceAlreadyActive { note_id });
        }
        self.active_voices.insert(
            note_id,
            ActiveVoiceState {
                note_id,
                bus_index,
                channel,
                pitch,
                latest_values: BTreeMap::new(),
            },
        );
        self.voice_keys_by_channel
            .entry((bus_index, channel))
            .or_default()
            .insert(note_id);
        Ok(())
    }

    pub fn note_off(&mut self, note_id: i32) -> Result<ActiveVoiceState, NoteExpressionError> {
        validate_note_id(note_id)?;
        let state = self
            .active_voices
            .remove(&note_id)
            .ok_or(NoteExpressionError::VoiceNotActive { note_id })?;
        let key = (state.bus_index, state.channel);
        if let Some(set) = self.voice_keys_by_channel.get_mut(&key) {
            set.remove(&note_id);
            if set.is_empty() {
                self.voice_keys_by_channel.remove(&key);
            }
        }
        Ok(state)
    }

    pub fn active_voice_count(&self) -> usize {
        self.active_voices.len()
    }

    pub fn latest_expression(&self, note_id: i32, type_id: u32) -> Option<f64> {
        self.active_voices
            .get(&note_id)
            .and_then(|voice| voice.latest_values.get(&type_id).copied())
    }

    pub fn resolve_targets(&self, target: NoteExpressionRouteTarget) -> Vec<i32> {
        match target {
            NoteExpressionRouteTarget::NoteId { note_id } => {
                if self.active_voices.contains_key(&note_id) {
                    vec![note_id]
                } else {
                    Vec::new()
                }
            }
            NoteExpressionRouteTarget::ChannelBroadcast { bus_index, channel } => self
                .voice_keys_by_channel
                .get(&(bus_index, channel))
                .map(|set| set.iter().copied().collect())
                .unwrap_or_default(),
            NoteExpressionRouteTarget::AllActiveNotesOnBus { bus_index } => {
                let mut result = BTreeSet::new();
                for ((b, _), notes) in &self.voice_keys_by_channel {
                    if *b == bus_index {
                        for id in notes {
                            result.insert(*id);
                        }
                    }
                }
                result.into_iter().collect()
            }
        }
    }

    pub fn validate_monotonic_events(
        events: &[NoteExpressionEvent],
        block_size: u32,
    ) -> Result<(), NoteExpressionError> {
        let mut prev_offset: Option<i32> = None;
        for event in events {
            validate_channel(event.channel)?;
            validate_note_id(event.note_id)?;
            validate_sample_offset(event.sample_offset, block_size)?;
            if !event.normalized_value.is_finite() {
                return Err(NoteExpressionError::NonFiniteValue {
                    field: String::from("normalized_value"),
                });
            }
            if !(0.0..=1.0).contains(&event.normalized_value) {
                return Err(NoteExpressionError::InvalidNormalizedValue {
                    value: event.normalized_value,
                });
            }
            if let Some(prev) = prev_offset
                && event.sample_offset < prev
            {
                return Err(NoteExpressionError::NonMonotonicSampleOffset {
                    previous: prev,
                    current: event.sample_offset,
                });
            }
            prev_offset = Some(event.sample_offset);
        }
        Ok(())
    }

    pub fn route_block(
        &mut self,
        registry: &NoteExpressionRegistry,
        events: &[NoteExpressionEvent],
        block_size: u32,
    ) -> Result<Vec<RoutedNoteExpressionEvent>, NoteExpressionError> {
        if events.len() > self.max_events_per_block {
            return Err(NoteExpressionError::RouteCapacityExceeded {
                max_events: self.max_events_per_block,
                actual_events: events.len(),
            });
        }
        Self::validate_monotonic_events(events, block_size)?;
        let mut routed = Vec::with_capacity(events.len());
        for event in events {
            let info = registry
                .get_type(event.bus_index, event.channel, event.type_id)
                .ok_or(NoteExpressionError::TypeNotRegistered {
                    bus_index: event.bus_index,
                    channel: event.channel,
                    type_id: event.type_id,
                })?;
            if !info.kind.is_numeric() {
                return Err(NoteExpressionError::NonNumericExpressionType {
                    type_id: event.type_id,
                });
            }
            let voice = self.active_voices.get_mut(&event.note_id).ok_or(
                NoteExpressionError::VoiceNotActive {
                    note_id: event.note_id,
                },
            )?;
            let physical_value = info.value_desc.denormalize(event.normalized_value)?;
            voice
                .latest_values
                .insert(event.type_id, event.normalized_value);
            routed.push(RoutedNoteExpressionEvent {
                sample_offset: event.sample_offset,
                bus_index: event.bus_index,
                channel: event.channel,
                type_id: event.type_id,
                target_note_id: event.note_id,
                normalized_value: event.normalized_value,
                physical_value,
                associated_parameter_id: info.flags.associated_parameter_id,
            });
        }
        Ok(routed)
    }
}

fn validate_channel(channel: u16) -> Result<(), NoteExpressionError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(NoteExpressionError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_note_id(note_id: i32) -> Result<(), NoteExpressionError> {
    if note_id < 0 {
        return Err(NoteExpressionError::InvalidNoteId { note_id });
    }
    Ok(())
}

fn validate_sample_offset(offset: i32, block_size: u32) -> Result<(), NoteExpressionError> {
    if offset < 0 || (offset as u64) >= (block_size as u64) {
        return Err(NoteExpressionError::InvalidSampleOffset { offset, block_size });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
