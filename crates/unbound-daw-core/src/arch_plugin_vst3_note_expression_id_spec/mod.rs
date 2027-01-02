use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const STD_VOLUME_TYPE_ID: u32 = 0;
const STD_PAN_TYPE_ID: u32 = 1;
const STD_TUNING_TYPE_ID: u32 = 2;
const STD_VIBRATO_TYPE_ID: u32 = 3;
const STD_EXPRESSION_TYPE_ID: u32 = 4;
const STD_BRIGHTNESS_TYPE_ID: u32 = 5;
const STD_TEXT_TYPE_ID: u32 = 6;
const STD_PHONEME_TYPE_ID: u32 = 7;
const DEFAULT_CUSTOM_ID_START: u32 = 100_000;
const DEFAULT_CUSTOM_ID_END: u32 = u32::MAX - 1;
const DEFAULT_MAX_REGISTERED_TYPES: usize = 256;
const DEFAULT_MAX_TITLE_BYTES: usize = 128;
const DEFAULT_TUNING_SPAN_SEMITONES: f64 = 240.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteExpressionId(pub u32);

impl NoteExpressionId {
    pub fn raw(self) -> u32 {
        self.0
    }

    pub fn kind(self) -> NoteExpressionKind {
        match self.0 {
            STD_VOLUME_TYPE_ID => NoteExpressionKind::Volume,
            STD_PAN_TYPE_ID => NoteExpressionKind::Pan,
            STD_TUNING_TYPE_ID => NoteExpressionKind::Tuning,
            STD_VIBRATO_TYPE_ID => NoteExpressionKind::Vibrato,
            STD_EXPRESSION_TYPE_ID => NoteExpressionKind::Expression,
            STD_BRIGHTNESS_TYPE_ID => NoteExpressionKind::Brightness,
            STD_TEXT_TYPE_ID => NoteExpressionKind::Text,
            STD_PHONEME_TYPE_ID => NoteExpressionKind::Phoneme,
            id if (DEFAULT_CUSTOM_ID_START..=DEFAULT_CUSTOM_ID_END).contains(&id) => {
                NoteExpressionKind::Custom(id)
            }
            id => NoteExpressionKind::Reserved(id),
        }
    }

    pub fn is_standard(self) -> bool {
        self.0 <= STD_PHONEME_TYPE_ID
    }

    pub fn is_tuning(self) -> bool {
        self.0 == STD_TUNING_TYPE_ID
    }

    pub fn is_custom(self) -> bool {
        (DEFAULT_CUSTOM_ID_START..=DEFAULT_CUSTOM_ID_END).contains(&self.0)
    }

    pub fn is_reserved(self) -> bool {
        !self.is_standard() && !self.is_custom()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteExpressionKind {
    Volume,
    Pan,
    Tuning,
    Vibrato,
    Expression,
    Brightness,
    Text,
    Phoneme,
    Custom(u32),
    Reserved(u32),
}

impl NoteExpressionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Volume => "音量",
            Self::Pan => "声像",
            Self::Tuning => "调音",
            Self::Vibrato => "颤音",
            Self::Expression => "表情",
            Self::Brightness => "明亮度",
            Self::Text => "文本",
            Self::Phoneme => "音素",
            Self::Custom(_) => "自定义",
            Self::Reserved(_) => "保留",
        }
    }

    pub fn default_bipolar(self) -> bool {
        matches!(self, Self::Pan | Self::Tuning)
    }

    pub fn default_normalized(self) -> f64 {
        match self {
            Self::Pan | Self::Tuning => 0.5,
            Self::Volume | Self::Expression => 1.0,
            _ => 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteExpressionError {
    ReservedTypeId {
        id: u32,
    },
    CustomIdOutOfRange {
        id: u32,
        start: u32,
        end: u32,
    },
    DuplicateTypeId {
        id: u32,
    },
    UnknownTypeId {
        id: u32,
    },
    RegistryLimitExceeded {
        limit: usize,
    },
    EmptyTitle,
    TitleTooLong {
        len: usize,
        limit: usize,
    },
    NonFiniteValue,
    NormalizedOutOfBounds {
        value: String,
    },
    InvalidValueRange {
        min: String,
        max: String,
    },
    DefaultOutOfRange {
        default_value: String,
    },
    InvalidTuningSpan {
        span: String,
    },
    SemitonesOutOfRange {
        semitones: String,
        max_abs: String,
    },
    InvalidFrequencyRatio {
        ratio: String,
    },
    InvalidBaseFrequency {
        hz: String,
    },
    ValueOutsideDescriptor {
        value: String,
        min: String,
        max: String,
    },
    InvalidSampleOffset {
        offset: i64,
    },
    InvalidPolicyBounds {
        start: u32,
        end: u32,
    },
    EmptyPolicyLimit,
}

impl fmt::Display for NoteExpressionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReservedTypeId { id } => {
                write!(f, "音符表情类型编号 {id} 位于保留区间，不允许注册")
            }
            Self::CustomIdOutOfRange { id, start, end } => {
                write!(f, "自定义表情编号 {id} 超出允许范围 [{start}, {end}]")
            }
            Self::DuplicateTypeId { id } => {
                write!(f, "音符表情类型编号 {id} 重复注册")
            }
            Self::UnknownTypeId { id } => {
                write!(f, "未找到已注册的音符表情类型编号 {id}")
            }
            Self::RegistryLimitExceeded { limit } => {
                write!(f, "已注册的音符表情类型数量超出上限 {limit}")
            }
            Self::EmptyTitle => write!(f, "音符表情类型标题不能为空"),
            Self::TitleTooLong { len, limit } => {
                write!(f, "音符表情类型标题字节长度 {len} 超出上限 {limit}")
            }
            Self::NonFiniteValue => write!(f, "数值必须为有限浮点数，不能为 NaN 或无穷大"),
            Self::NormalizedOutOfBounds { value } => {
                write!(f, "归一化数值 {value} 超出有效范围 [0.0, 1.0]")
            }
            Self::InvalidValueRange { min, max } => {
                write!(
                    f,
                    "归一化值域非法：最小值 {min} 必须小于最大值 {max} 且位于 [0.0, 1.0]"
                )
            }
            Self::DefaultOutOfRange { default_value } => {
                write!(f, "归一化默认值 {default_value} 超出描述符定义的值域")
            }
            Self::InvalidTuningSpan { span } => {
                write!(f, "调音跨度 {span} 非法，必须为正的有限半音数")
            }
            Self::SemitonesOutOfRange { semitones, max_abs } => {
                write!(
                    f,
                    "半音偏移 {semitones} 超出调音映射范围 [-{max_abs}, +{max_abs}]"
                )
            }
            Self::InvalidFrequencyRatio { ratio } => {
                write!(f, "频率倍率 {ratio} 非法，必须为正的有限浮点数")
            }
            Self::InvalidBaseFrequency { hz } => {
                write!(f, "基准频率 {hz} 非法，必须为正的有限赫兹值")
            }
            Self::ValueOutsideDescriptor { value, min, max } => {
                write!(
                    f,
                    "事件归一化值 {value} 超出类型描述符允许范围 [{min}, {max}]"
                )
            }
            Self::InvalidSampleOffset { offset } => {
                write!(f, "事件采样偏移 {offset} 非法，不能为负数")
            }
            Self::InvalidPolicyBounds { start, end } => {
                write!(f, "策略自定义编号区间非法：起始 {start} 不能大于结束 {end}")
            }
            Self::EmptyPolicyLimit => write!(f, "注册表上限与标题长度上限必须大于零"),
        }
    }
}

impl core::error::Error for NoteExpressionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteExpressionIdPolicy {
    pub allow_reserved: bool,
    pub custom_id_start: u32,
    pub custom_id_end: u32,
    pub max_registered_types: usize,
    pub max_title_bytes: usize,
}

impl Default for NoteExpressionIdPolicy {
    fn default() -> Self {
        Self {
            allow_reserved: false,
            custom_id_start: DEFAULT_CUSTOM_ID_START,
            custom_id_end: DEFAULT_CUSTOM_ID_END,
            max_registered_types: DEFAULT_MAX_REGISTERED_TYPES,
            max_title_bytes: DEFAULT_MAX_TITLE_BYTES,
        }
    }
}

impl NoteExpressionIdPolicy {
    pub fn validate(self) -> Result<Self, NoteExpressionError> {
        if self.custom_id_start > self.custom_id_end {
            return Err(NoteExpressionError::InvalidPolicyBounds {
                start: self.custom_id_start,
                end: self.custom_id_end,
            });
        }
        if self.custom_id_start <= STD_PHONEME_TYPE_ID {
            return Err(NoteExpressionError::InvalidPolicyBounds {
                start: self.custom_id_start,
                end: self.custom_id_end,
            });
        }
        if self.max_registered_types == 0 || self.max_title_bytes == 0 {
            return Err(NoteExpressionError::EmptyPolicyLimit);
        }
        Ok(self)
    }

    pub fn check_id(self, id: NoteExpressionId) -> Result<(), NoteExpressionError> {
        if id.is_standard() {
            return Ok(());
        }
        if id.raw() >= self.custom_id_start && id.raw() <= self.custom_id_end {
            return Ok(());
        }
        if self.allow_reserved {
            return Ok(());
        }
        if id.raw() < self.custom_id_start {
            return Err(NoteExpressionError::ReservedTypeId { id: id.raw() });
        }
        Err(NoteExpressionError::CustomIdOutOfRange {
            id: id.raw(),
            start: self.custom_id_start,
            end: self.custom_id_end,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteExpressionValueDesc {
    pub default_value: f64,
    pub minimum: f64,
    pub maximum: f64,
    pub step_count: u32,
}

impl NoteExpressionValueDesc {
    pub fn new(
        default_value: f64,
        minimum: f64,
        maximum: f64,
        step_count: u32,
    ) -> Result<Self, NoteExpressionError> {
        let desc = Self {
            default_value,
            minimum,
            maximum,
            step_count,
        };
        desc.validate()?;
        Ok(desc)
    }

    pub fn continuous_full(default_value: f64) -> Result<Self, NoteExpressionError> {
        Self::new(default_value, 0.0, 1.0, 0)
    }

    pub fn validate(&self) -> Result<(), NoteExpressionError> {
        if !self.minimum.is_finite() || !self.maximum.is_finite() || !self.default_value.is_finite()
        {
            return Err(NoteExpressionError::NonFiniteValue);
        }
        if self.minimum < 0.0 || self.maximum > 1.0 || self.minimum >= self.maximum {
            return Err(NoteExpressionError::InvalidValueRange {
                min: format!("{:.6}", self.minimum),
                max: format!("{:.6}", self.maximum),
            });
        }
        if self.default_value < self.minimum || self.default_value > self.maximum {
            return Err(NoteExpressionError::DefaultOutOfRange {
                default_value: format!("{:.6}", self.default_value),
            });
        }
        Ok(())
    }

    pub fn quantize(&self, normalized: f64) -> Result<f64, NoteExpressionError> {
        self.validate()?;
        let checked = validate_normalized(normalized)?;
        if checked < self.minimum || checked > self.maximum {
            return Err(NoteExpressionError::ValueOutsideDescriptor {
                value: format!("{checked:.6}"),
                min: format!("{:.6}", self.minimum),
                max: format!("{:.6}", self.maximum),
            });
        }
        if self.step_count == 0 {
            return Ok(checked);
        }
        let span = self.maximum - self.minimum;
        let ratio = (checked - self.minimum) / span;
        let steps = self.step_count as f64;
        let snapped = (ratio * steps).round().clamp(0.0, steps) / steps;
        Ok((self.minimum + snapped * span).clamp(self.minimum, self.maximum))
    }

    pub fn normalize_plain(
        &self,
        plain: f64,
        plain_min: f64,
        plain_max: f64,
    ) -> Result<f64, NoteExpressionError> {
        self.validate()?;
        if !plain.is_finite() || !plain_min.is_finite() || !plain_max.is_finite() {
            return Err(NoteExpressionError::NonFiniteValue);
        }
        if plain_min >= plain_max {
            return Err(NoteExpressionError::InvalidValueRange {
                min: format!("{plain_min:.6}"),
                max: format!("{plain_max:.6}"),
            });
        }
        let unit = ((plain - plain_min) / (plain_max - plain_min)).clamp(0.0, 1.0);
        let mapped = self.minimum + unit * (self.maximum - self.minimum);
        self.quantize(mapped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NoteExpressionTypeFlags {
    pub is_bipolar: bool,
    pub is_one_shot: bool,
    pub is_absolute: bool,
    pub has_associated_parameter: bool,
}

impl NoteExpressionTypeFlags {
    pub fn to_bits(self) -> u32 {
        let mut bits = 0u32;
        if self.is_bipolar {
            bits |= 1 << 0;
        }
        if self.is_one_shot {
            bits |= 1 << 1;
        }
        if self.is_absolute {
            bits |= 1 << 2;
        }
        if self.has_associated_parameter {
            bits |= 1 << 3;
        }
        bits
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteExpressionTypeInfo {
    pub id: NoteExpressionId,
    pub title: String,
    pub short_title: String,
    pub units: String,
    pub unit_id: i32,
    pub value_desc: NoteExpressionValueDesc,
    pub associated_parameter_id: Option<u32>,
    pub flags: NoteExpressionTypeFlags,
}

impl NoteExpressionTypeInfo {
    pub fn standard_tuning() -> Self {
        Self {
            id: NoteExpressionId(STD_TUNING_TYPE_ID),
            title: String::from("Tuning"),
            short_title: String::from("Tune"),
            units: String::from("st"),
            unit_id: 0,
            value_desc: NoteExpressionValueDesc {
                default_value: 0.5,
                minimum: 0.0,
                maximum: 1.0,
                step_count: 0,
            },
            associated_parameter_id: None,
            flags: NoteExpressionTypeFlags {
                is_bipolar: true,
                is_one_shot: false,
                is_absolute: false,
                has_associated_parameter: false,
            },
        }
    }

    pub fn validate(&self, policy: NoteExpressionIdPolicy) -> Result<(), NoteExpressionError> {
        policy.check_id(self.id)?;
        let trimmed = self.title.trim();
        if trimmed.is_empty() {
            return Err(NoteExpressionError::EmptyTitle);
        }
        if self.title.len() > policy.max_title_bytes {
            return Err(NoteExpressionError::TitleTooLong {
                len: self.title.len(),
                limit: policy.max_title_bytes,
            });
        }
        if self.short_title.len() > policy.max_title_bytes {
            return Err(NoteExpressionError::TitleTooLong {
                len: self.short_title.len(),
                limit: policy.max_title_bytes,
            });
        }
        self.value_desc.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TuningMappingSpec {
    pub span_semitones: f64,
}

impl Default for TuningMappingSpec {
    fn default() -> Self {
        Self {
            span_semitones: DEFAULT_TUNING_SPAN_SEMITONES,
        }
    }
}

impl TuningMappingSpec {
    pub fn new(span_semitones: f64) -> Result<Self, NoteExpressionError> {
        let spec = Self { span_semitones };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(self) -> Result<(), NoteExpressionError> {
        if !self.span_semitones.is_finite() || self.span_semitones <= 0.0 {
            return Err(NoteExpressionError::InvalidTuningSpan {
                span: format!("{:.6}", self.span_semitones),
            });
        }
        Ok(())
    }

    pub fn max_abs_semitones(self) -> f64 {
        self.span_semitones * 0.5
    }

    pub fn normalized_to_semitones(self, normalized: f64) -> Result<f64, NoteExpressionError> {
        self.validate()?;
        let checked = validate_normalized(normalized)?;
        Ok((checked - 0.5) * self.span_semitones)
    }

    pub fn semitones_to_normalized(self, semitones: f64) -> Result<f64, NoteExpressionError> {
        self.validate()?;
        if !semitones.is_finite() {
            return Err(NoteExpressionError::NonFiniteValue);
        }
        let max_abs = self.max_abs_semitones();
        if semitones < -max_abs || semitones > max_abs {
            return Err(NoteExpressionError::SemitonesOutOfRange {
                semitones: format!("{semitones:.6}"),
                max_abs: format!("{max_abs:.6}"),
            });
        }
        Ok((semitones / self.span_semitones + 0.5).clamp(0.0, 1.0))
    }

    pub fn normalized_to_cents(self, normalized: f64) -> Result<f64, NoteExpressionError> {
        Ok(self.normalized_to_semitones(normalized)? * 100.0)
    }

    pub fn cents_to_normalized(self, cents: f64) -> Result<f64, NoteExpressionError> {
        if !cents.is_finite() {
            return Err(NoteExpressionError::NonFiniteValue);
        }
        self.semitones_to_normalized(cents / 100.0)
    }

    pub fn normalized_to_freq_ratio(self, normalized: f64) -> Result<f64, NoteExpressionError> {
        let semitones = self.normalized_to_semitones(normalized)?;
        Ok(2.0_f64.powf(semitones / 12.0))
    }

    pub fn freq_ratio_to_normalized(self, ratio: f64) -> Result<f64, NoteExpressionError> {
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(NoteExpressionError::InvalidFrequencyRatio {
                ratio: format!("{ratio:.6}"),
            });
        }
        let semitones = 12.0 * ratio.log2();
        self.semitones_to_normalized(semitones)
    }

    pub fn normalized_to_hz(
        self,
        base_hz: f64,
        normalized: f64,
    ) -> Result<f64, NoteExpressionError> {
        if !base_hz.is_finite() || base_hz <= 0.0 {
            return Err(NoteExpressionError::InvalidBaseFrequency {
                hz: format!("{base_hz:.6}"),
            });
        }
        let ratio = self.normalized_to_freq_ratio(normalized)?;
        Ok(base_hz * ratio)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteExpressionEvent {
    pub sample_offset: i64,
    pub note_id: i32,
    pub type_id: NoteExpressionId,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValidatedNoteExpressionEvent {
    pub sample_offset: i64,
    pub note_id: i32,
    pub type_id: NoteExpressionId,
    pub normalized_value: f64,
    pub tuning_semitones: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct NoteExpressionRegistry {
    policy: NoteExpressionIdPolicy,
    tuning_spec: TuningMappingSpec,
    types: BTreeMap<u32, NoteExpressionTypeInfo>,
    associated_params: BTreeSet<u32>,
}

impl NoteExpressionRegistry {
    pub fn new(
        policy: NoteExpressionIdPolicy,
        tuning_spec: TuningMappingSpec,
    ) -> Result<Self, NoteExpressionError> {
        let checked_policy = policy.validate()?;
        tuning_spec.validate()?;
        Ok(Self {
            policy: checked_policy,
            tuning_spec,
            types: BTreeMap::new(),
            associated_params: BTreeSet::new(),
        })
    }

    pub fn with_defaults() -> Self {
        Self {
            policy: NoteExpressionIdPolicy::default(),
            tuning_spec: TuningMappingSpec::default(),
            types: BTreeMap::new(),
            associated_params: BTreeSet::new(),
        }
    }

    pub fn policy(&self) -> NoteExpressionIdPolicy {
        self.policy
    }

    pub fn tuning_spec(&self) -> TuningMappingSpec {
        self.tuning_spec
    }

    pub fn register_type(
        &mut self,
        info: NoteExpressionTypeInfo,
    ) -> Result<(), NoteExpressionError> {
        info.validate(self.policy)?;
        let raw_id = info.id.raw();
        if self.types.contains_key(&raw_id) {
            return Err(NoteExpressionError::DuplicateTypeId { id: raw_id });
        }
        if self.types.len() >= self.policy.max_registered_types {
            return Err(NoteExpressionError::RegistryLimitExceeded {
                limit: self.policy.max_registered_types,
            });
        }
        if let Some(param_id) = info.associated_parameter_id {
            self.associated_params.insert(param_id);
        }
        self.types.insert(raw_id, info);
        Ok(())
    }

    pub fn remove_type(&mut self, id: NoteExpressionId) -> Option<NoteExpressionTypeInfo> {
        let removed = self.types.remove(&id.raw())?;
        if let Some(param_id) = removed.associated_parameter_id {
            let still_used = self
                .types
                .values()
                .any(|item| item.associated_parameter_id == Some(param_id));
            if !still_used {
                self.associated_params.remove(&param_id);
            }
        }
        Some(removed)
    }

    pub fn get_type(&self, id: NoteExpressionId) -> Option<&NoteExpressionTypeInfo> {
        self.types.get(&id.raw())
    }

    pub fn len(&self) -> usize {
        self.types.len()
    }

    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }

    pub fn type_ids(&self) -> Vec<NoteExpressionId> {
        self.types.keys().copied().map(NoteExpressionId).collect()
    }

    pub fn associated_parameter_ids(&self) -> &BTreeSet<u32> {
        &self.associated_params
    }

    pub fn validate_event(
        &self,
        event: &NoteExpressionEvent,
    ) -> Result<ValidatedNoteExpressionEvent, NoteExpressionError> {
        if event.sample_offset < 0 {
            return Err(NoteExpressionError::InvalidSampleOffset {
                offset: event.sample_offset,
            });
        }
        let info =
            self.types
                .get(&event.type_id.raw())
                .ok_or(NoteExpressionError::UnknownTypeId {
                    id: event.type_id.raw(),
                })?;
        let normalized_value = info.value_desc.quantize(event.value)?;
        let tuning_semitones = if event.type_id.is_tuning() {
            Some(self.tuning_spec.normalized_to_semitones(normalized_value)?)
        } else {
            None
        };
        Ok(ValidatedNoteExpressionEvent {
            sample_offset: event.sample_offset,
            note_id: event.note_id,
            type_id: event.type_id,
            normalized_value,
            tuning_semitones,
        })
    }

    pub fn batch_validate_events(
        &self,
        events: &[NoteExpressionEvent],
    ) -> Result<Vec<ValidatedNoteExpressionEvent>, NoteExpressionError> {
        let mut out = Vec::with_capacity(events.len());
        for event in events {
            out.push(self.validate_event(event)?);
        }
        Ok(out)
    }

    pub fn digest_hex(&self) -> String {
        let mut hash = FNV_OFFSET_BASIS;
        for (id, info) in &self.types {
            hash = fnv1a_update(hash, &id.to_le_bytes());
            hash = fnv1a_update(hash, info.title.as_bytes());
            hash = fnv1a_update(hash, &info.value_desc.minimum.to_le_bytes());
            hash = fnv1a_update(hash, &info.value_desc.maximum.to_le_bytes());
            hash = fnv1a_update(hash, &info.value_desc.default_value.to_le_bytes());
            hash = fnv1a_update(hash, &info.value_desc.step_count.to_le_bytes());
            hash = fnv1a_update(hash, &info.flags.to_bits().to_le_bytes());
        }
        format!("{hash:016x}")
    }
}

pub fn validate_normalized(value: f64) -> Result<f64, NoteExpressionError> {
    if !value.is_finite() {
        return Err(NoteExpressionError::NonFiniteValue);
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(NoteExpressionError::NormalizedOutOfBounds {
            value: format!("{value:.6}"),
        });
    }
    Ok(value)
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
