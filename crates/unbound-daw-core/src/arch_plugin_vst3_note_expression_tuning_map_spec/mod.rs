use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_REFERENCE_A4_HZ: f64 = 20.0;
const MAX_REFERENCE_A4_HZ: f64 = 20_000.0;
const MIN_TUNING_CENTS_LIMIT: f64 = -12_000.0;
const MAX_TUNING_CENTS_LIMIT: f64 = 12_000.0;
const MAX_SCALE_ENTRY_CENTS: f64 = 1_200.0;
const MAX_GLIDE_TIME_MS: f64 = 10_000.0;
const MAX_GLIDE_INTERVAL_SEMITONES: f64 = 120.0;
const MAX_ACTIVE_VOICES_LIMIT: u16 = 1_024;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_CHANNEL: u16 = 15;
const MAX_RULE_MULTIPLIER: f64 = 10.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_EVENTS_PER_BLOCK_LIMIT: u32 = 65_536;
const VST3_CUSTOM_TYPE_ID_MIN: u32 = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteExpressionKind {
    Volume,
    Pan,
    Tuning,
    Vibrato,
    Expression,
    Brightness,
    Custom(u32),
}

impl NoteExpressionKind {
    pub fn canonical_type_id(self) -> u32 {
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TuningCurveMode {
    LinearCents,
    ExponentialRatio,
    StepQuantized,
    CubicHermite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TuningInterpolationPolicy {
    HoldLast,
    LinearRamp,
    SampleAccurate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GlideMode {
    Disabled,
    Portamento,
    Legato,
    PolyphonicPerNote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GlideCurveShape {
    Linear,
    Exponential,
    SCurve,
    Logarithmic,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MicrotonalScaleEntry {
    pub midi_note: u8,
    pub cent_offset: f64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteExpressionTypeDescriptor {
    pub type_id: u32,
    pub kind: NoteExpressionKind,
    pub title: String,
    pub min_normalized: f64,
    pub max_normalized: f64,
    pub default_normalized: f64,
    pub is_bipolar: bool,
    pub step_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TuningRangeSpec {
    pub min_cents: f64,
    pub max_cents: f64,
    pub neutral_normalized: f64,
    pub reference_a4_hz: f64,
    pub curve_mode: TuningCurveMode,
    pub interpolation: TuningInterpolationPolicy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolyphonicGlideSpec {
    pub mode: GlideMode,
    pub curve_shape: GlideCurveShape,
    pub glide_time_ms: f64,
    pub max_glide_interval_semitones: f64,
    pub max_active_voices: u16,
    pub retrigger_on_release: bool,
    pub preserve_tuning_on_steal: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteExpressionMappingRule {
    pub rule_id: String,
    pub bus_index: u16,
    pub channel: u16,
    pub source_type_id: u32,
    pub target_note_min: u8,
    pub target_note_max: u8,
    pub scale_cents_multiplier: f64,
    pub priority: u16,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vst3NoteExpressionTuningMapSpec {
    pub spec_id: String,
    pub schema_version: u32,
    pub tuning_range: TuningRangeSpec,
    pub glide: PolyphonicGlideSpec,
    pub expression_types: BTreeMap<u32, NoteExpressionTypeDescriptor>,
    pub scale_entries: BTreeMap<u8, MicrotonalScaleEntry>,
    pub mapping_rules: BTreeMap<String, NoteExpressionMappingRule>,
    pub active_channels: BTreeSet<u16>,
    pub reserved_type_ids: BTreeSet<u32>,
    pub max_events_per_block: u32,
    pub sample_rate_hz: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TuningMapValidationReport {
    pub expression_type_count: usize,
    pub scale_entry_count: usize,
    pub enabled_rule_count: usize,
    pub disabled_rule_count: usize,
    pub active_channel_count: usize,
    pub tuning_span_cents: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlideStepOutput {
    pub progress: f64,
    pub current_note_position: f64,
    pub current_hz: f64,
    pub clamped_interval_semitones: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TuningMapValidationError {
    EmptySpecId,
    InvalidSchemaVersion(u32),
    InvalidSampleRate(u32),
    InvalidMaxEventsPerBlock(u32),
    InvalidTuningBounds,
    InvalidNeutralNormalized,
    InvalidReferenceFrequency,
    InvalidGlideTime,
    InvalidGlideInterval,
    InvalidActiveVoices(u16),
    EmptyActiveChannels,
    ChannelOutOfRange(u16),
    ExpressionKeyMismatch {
        map_key: u32,
        descriptor_id: u32,
    },
    ReservedExpressionTypeId(u32),
    EmptyExpressionTitle(u32),
    InvalidCustomTypeId(u32),
    ExpressionKindIdMismatch {
        expected: u32,
        actual: u32,
    },
    InvalidExpressionRange(u32),
    InvalidExpressionDefault(u32),
    ScaleKeyMismatch {
        map_key: u8,
        midi_note: u8,
    },
    ScaleNoteOutOfRange(u8),
    ScaleOffsetOutOfRange(u8),
    EmptyScaleLabel(u8),
    RuleKeyMismatch {
        map_key: String,
        rule_id: String,
    },
    EmptyRuleId,
    RuleChannelOutOfRange {
        rule_id: String,
        channel: u16,
    },
    RuleChannelNotActive {
        rule_id: String,
        channel: u16,
    },
    RuleSourceTypeMissing {
        rule_id: String,
        source_type_id: u32,
    },
    RuleNoteRangeInvalid {
        rule_id: String,
        min_note: u8,
        max_note: u8,
    },
    RuleMultiplierInvalid(String),
    NormalizedInputOutOfRange,
    CentsInputOutOfRange,
    MidiNoteOutOfRange(u8),
    ElapsedTimeInvalid,
    MappingRuleNotFound(String),
    DuplicateRulePriorityConflict {
        channel: u16,
        priority: u16,
    },
    MissingTuningExpressionType,
}

impl fmt::Display for TuningMapValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySpecId => write!(f, "调音映射规范标识不能为空"),
            Self::InvalidSchemaVersion(v) => write!(f, "规范架构版本无效：{}，必须大于等于 1", v),
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率超出允许范围：{} Hz，必须在 8000 至 768000 Hz 之间",
                    sr
                )
            }
            Self::InvalidMaxEventsPerBlock(n) => {
                write!(f, "单块最大事件数无效：{}，必须在 1 至 65536 之间", n)
            }
            Self::InvalidTuningBounds => {
                write!(
                    f,
                    "音高偏移范围无效：下限必须小于上限且均位于 -12000 至 12000 音分之间"
                )
            }
            Self::InvalidNeutralNormalized => {
                write!(f, "中性归一化值无效：必须为有限数值且位于 0.0 至 1.0 之间")
            }
            Self::InvalidReferenceFrequency => {
                write!(
                    f,
                    "参考频率 A4 无效：必须为有限数值且位于 20.0 至 20000.0 Hz 之间"
                )
            }
            Self::InvalidGlideTime => {
                write!(
                    f,
                    "滑音时间无效：必须为有限数值且位于 0.0 至 10000.0 毫秒之间"
                )
            }
            Self::InvalidGlideInterval => {
                write!(
                    f,
                    "最大滑音音程无效：必须为有限数值且位于 0.0 至 120.0 半音之间"
                )
            }
            Self::InvalidActiveVoices(v) => {
                write!(
                    f,
                    "复音滑音最大活跃声部数无效：{}，必须在 1 至 1024 之间",
                    v
                )
            }
            Self::EmptyActiveChannels => write!(f, "启用通道集合不能为空"),
            Self::ChannelOutOfRange(ch) => {
                write!(f, "通道编号超出范围：{}，必须在 0 至 15 之间", ch)
            }
            Self::ExpressionKeyMismatch {
                map_key,
                descriptor_id,
            } => {
                write!(
                    f,
                    "表情类型映射键 {} 与描述符标识 {} 不一致",
                    map_key, descriptor_id
                )
            }
            Self::ReservedExpressionTypeId(id) => {
                write!(f, "表情类型标识 {} 已被保留，不能重复注册", id)
            }
            Self::EmptyExpressionTitle(id) => {
                write!(f, "表情类型 {} 的显示名称不能为空", id)
            }
            Self::InvalidCustomTypeId(id) => {
                write!(f, "自定义表情类型标识 {} 无效，必须大于等于 100000", id)
            }
            Self::ExpressionKindIdMismatch { expected, actual } => {
                write!(
                    f,
                    "表情类型语义与标识不匹配：期望 {}，实际 {}",
                    expected, actual
                )
            }
            Self::InvalidExpressionRange(id) => {
                write!(
                    f,
                    "表情类型 {} 的归一化区间无效：最小值必须小于最大值且均位于 0.0 至 1.0",
                    id
                )
            }
            Self::InvalidExpressionDefault(id) => {
                write!(f, "表情类型 {} 的默认值超出其归一化区间", id)
            }
            Self::ScaleKeyMismatch { map_key, midi_note } => {
                write!(
                    f,
                    "微音程音阶表键 {} 与音符编号 {} 不一致",
                    map_key, midi_note
                )
            }
            Self::ScaleNoteOutOfRange(note) => {
                write!(
                    f,
                    "微音程音阶表音符编号超出范围：{}，必须在 0 至 127 之间",
                    note
                )
            }
            Self::ScaleOffsetOutOfRange(note) => {
                write!(
                    f,
                    "音符 {} 的音分偏移超出允许范围：必须在 -1200 至 1200 音分之间",
                    note
                )
            }
            Self::EmptyScaleLabel(note) => {
                write!(f, "音符 {} 的微音程标签不能为空", note)
            }
            Self::RuleKeyMismatch { map_key, rule_id } => {
                write!(
                    f,
                    "映射规则键 '{}' 与规则标识 '{}' 不一致",
                    map_key, rule_id
                )
            }
            Self::EmptyRuleId => write!(f, "映射规则标识不能为空"),
            Self::RuleChannelOutOfRange { rule_id, channel } => {
                write!(
                    f,
                    "映射规则 '{}' 的通道编号 {} 超出 0 至 15 范围",
                    rule_id, channel
                )
            }
            Self::RuleChannelNotActive { rule_id, channel } => {
                write!(
                    f,
                    "映射规则 '{}' 引用的通道 {} 未在启用通道集合中声明",
                    rule_id, channel
                )
            }
            Self::RuleSourceTypeMissing {
                rule_id,
                source_type_id,
            } => {
                write!(
                    f,
                    "映射规则 '{}' 引用的源表情类型 {} 未注册",
                    rule_id, source_type_id
                )
            }
            Self::RuleNoteRangeInvalid {
                rule_id,
                min_note,
                max_note,
            } => {
                write!(
                    f,
                    "映射规则 '{}' 的音符范围无效：{} 至 {}，需满足 0 <= 最小 <= 最大 <= 127",
                    rule_id, min_note, max_note
                )
            }
            Self::RuleMultiplierInvalid(rule_id) => {
                write!(
                    f,
                    "映射规则 '{}' 的音分缩放系数无效：必须为有限正数且不超过 10.0",
                    rule_id
                )
            }
            Self::NormalizedInputOutOfRange => {
                write!(f, "输入归一化值无效：必须为有限数值且位于 0.0 至 1.0 之间")
            }
            Self::CentsInputOutOfRange => {
                write!(f, "输入音分值超出当前调音范围或不是有限数值")
            }
            Self::MidiNoteOutOfRange(note) => {
                write!(f, "音符编号超出范围：{}，必须在 0 至 127 之间", note)
            }
            Self::ElapsedTimeInvalid => {
                write!(f, "滑音已耗时无效：必须为非负有限数值")
            }
            Self::MappingRuleNotFound(rule_id) => {
                write!(f, "未找到指定的映射规则：'{}'", rule_id)
            }
            Self::DuplicateRulePriorityConflict { channel, priority } => {
                write!(
                    f,
                    "通道 {} 上存在冲突的启用规则优先级 {}",
                    channel, priority
                )
            }
            Self::MissingTuningExpressionType => {
                write!(f, "必须注册标准的音高调音表情类型（标识为 2）")
            }
        }
    }
}

pub fn validate_tuning_range(range: &TuningRangeSpec) -> Result<(), TuningMapValidationError> {
    if !range.min_cents.is_finite()
        || !range.max_cents.is_finite()
        || range.min_cents < MIN_TUNING_CENTS_LIMIT
        || range.max_cents > MAX_TUNING_CENTS_LIMIT
        || range.min_cents >= range.max_cents
    {
        return Err(TuningMapValidationError::InvalidTuningBounds);
    }
    if !range.neutral_normalized.is_finite()
        || range.neutral_normalized < 0.0
        || range.neutral_normalized > 1.0
    {
        return Err(TuningMapValidationError::InvalidNeutralNormalized);
    }
    if !range.reference_a4_hz.is_finite()
        || range.reference_a4_hz < MIN_REFERENCE_A4_HZ
        || range.reference_a4_hz > MAX_REFERENCE_A4_HZ
    {
        return Err(TuningMapValidationError::InvalidReferenceFrequency);
    }
    Ok(())
}

pub fn validate_glide_spec(glide: &PolyphonicGlideSpec) -> Result<(), TuningMapValidationError> {
    if !glide.glide_time_ms.is_finite()
        || glide.glide_time_ms < 0.0
        || glide.glide_time_ms > MAX_GLIDE_TIME_MS
    {
        return Err(TuningMapValidationError::InvalidGlideTime);
    }
    if !glide.max_glide_interval_semitones.is_finite()
        || glide.max_glide_interval_semitones < 0.0
        || glide.max_glide_interval_semitones > MAX_GLIDE_INTERVAL_SEMITONES
    {
        return Err(TuningMapValidationError::InvalidGlideInterval);
    }
    if glide.max_active_voices == 0 || glide.max_active_voices > MAX_ACTIVE_VOICES_LIMIT {
        return Err(TuningMapValidationError::InvalidActiveVoices(
            glide.max_active_voices,
        ));
    }
    Ok(())
}

pub fn validate_expression_type(
    map_key: u32,
    desc: &NoteExpressionTypeDescriptor,
    reserved_ids: &BTreeSet<u32>,
) -> Result<(), TuningMapValidationError> {
    if map_key != desc.type_id {
        return Err(TuningMapValidationError::ExpressionKeyMismatch {
            map_key,
            descriptor_id: desc.type_id,
        });
    }
    if reserved_ids.contains(&desc.type_id) {
        return Err(TuningMapValidationError::ReservedExpressionTypeId(
            desc.type_id,
        ));
    }
    if desc.title.trim().is_empty() {
        return Err(TuningMapValidationError::EmptyExpressionTitle(desc.type_id));
    }
    if let NoteExpressionKind::Custom(custom_id) = desc.kind
        && custom_id < VST3_CUSTOM_TYPE_ID_MIN
    {
        return Err(TuningMapValidationError::InvalidCustomTypeId(custom_id));
    }
    let expected_id = desc.kind.canonical_type_id();
    if desc.type_id != expected_id {
        return Err(TuningMapValidationError::ExpressionKindIdMismatch {
            expected: expected_id,
            actual: desc.type_id,
        });
    }
    if !desc.min_normalized.is_finite()
        || !desc.max_normalized.is_finite()
        || desc.min_normalized < 0.0
        || desc.max_normalized > 1.0
        || desc.min_normalized >= desc.max_normalized
    {
        return Err(TuningMapValidationError::InvalidExpressionRange(
            desc.type_id,
        ));
    }
    if !desc.default_normalized.is_finite()
        || desc.default_normalized < desc.min_normalized
        || desc.default_normalized > desc.max_normalized
    {
        return Err(TuningMapValidationError::InvalidExpressionDefault(
            desc.type_id,
        ));
    }
    Ok(())
}

pub fn validate_scale_entry(
    map_key: u8,
    entry: &MicrotonalScaleEntry,
) -> Result<(), TuningMapValidationError> {
    if map_key != entry.midi_note {
        return Err(TuningMapValidationError::ScaleKeyMismatch {
            map_key,
            midi_note: entry.midi_note,
        });
    }
    if entry.midi_note > MAX_MIDI_NOTE {
        return Err(TuningMapValidationError::ScaleNoteOutOfRange(
            entry.midi_note,
        ));
    }
    if !entry.cent_offset.is_finite()
        || entry.cent_offset < -MAX_SCALE_ENTRY_CENTS
        || entry.cent_offset > MAX_SCALE_ENTRY_CENTS
    {
        return Err(TuningMapValidationError::ScaleOffsetOutOfRange(
            entry.midi_note,
        ));
    }
    if entry.label.trim().is_empty() {
        return Err(TuningMapValidationError::EmptyScaleLabel(entry.midi_note));
    }
    Ok(())
}

pub fn validate_mapping_rule(
    map_key: &str,
    rule: &NoteExpressionMappingRule,
    spec: &Vst3NoteExpressionTuningMapSpec,
) -> Result<(), TuningMapValidationError> {
    if rule.rule_id.trim().is_empty() {
        return Err(TuningMapValidationError::EmptyRuleId);
    }
    if map_key != rule.rule_id {
        return Err(TuningMapValidationError::RuleKeyMismatch {
            map_key: map_key.to_string(),
            rule_id: rule.rule_id.clone(),
        });
    }
    if rule.channel > MAX_MIDI_CHANNEL {
        return Err(TuningMapValidationError::RuleChannelOutOfRange {
            rule_id: rule.rule_id.clone(),
            channel: rule.channel,
        });
    }
    if !spec.active_channels.contains(&rule.channel) {
        return Err(TuningMapValidationError::RuleChannelNotActive {
            rule_id: rule.rule_id.clone(),
            channel: rule.channel,
        });
    }
    if !spec.expression_types.contains_key(&rule.source_type_id) {
        return Err(TuningMapValidationError::RuleSourceTypeMissing {
            rule_id: rule.rule_id.clone(),
            source_type_id: rule.source_type_id,
        });
    }
    if rule.target_note_min > MAX_MIDI_NOTE
        || rule.target_note_max > MAX_MIDI_NOTE
        || rule.target_note_min > rule.target_note_max
    {
        return Err(TuningMapValidationError::RuleNoteRangeInvalid {
            rule_id: rule.rule_id.clone(),
            min_note: rule.target_note_min,
            max_note: rule.target_note_max,
        });
    }
    if !rule.scale_cents_multiplier.is_finite()
        || rule.scale_cents_multiplier <= 0.0
        || rule.scale_cents_multiplier > MAX_RULE_MULTIPLIER
    {
        return Err(TuningMapValidationError::RuleMultiplierInvalid(
            rule.rule_id.clone(),
        ));
    }
    Ok(())
}

pub fn validate_tuning_map_spec(
    spec: &Vst3NoteExpressionTuningMapSpec,
) -> Result<TuningMapValidationReport, Vec<TuningMapValidationError>> {
    let mut errors = Vec::new();
    if spec.spec_id.trim().is_empty() {
        errors.push(TuningMapValidationError::EmptySpecId);
    }
    if spec.schema_version == 0 {
        errors.push(TuningMapValidationError::InvalidSchemaVersion(
            spec.schema_version,
        ));
    }
    if spec.sample_rate_hz < MIN_SAMPLE_RATE_HZ || spec.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        errors.push(TuningMapValidationError::InvalidSampleRate(
            spec.sample_rate_hz,
        ));
    }
    if spec.max_events_per_block == 0 || spec.max_events_per_block > MAX_EVENTS_PER_BLOCK_LIMIT {
        errors.push(TuningMapValidationError::InvalidMaxEventsPerBlock(
            spec.max_events_per_block,
        ));
    }
    if let Err(err) = validate_tuning_range(&spec.tuning_range) {
        errors.push(err);
    }
    if let Err(err) = validate_glide_spec(&spec.glide) {
        errors.push(err);
    }
    if spec.active_channels.is_empty() {
        errors.push(TuningMapValidationError::EmptyActiveChannels);
    } else {
        for &ch in &spec.active_channels {
            if ch > MAX_MIDI_CHANNEL {
                errors.push(TuningMapValidationError::ChannelOutOfRange(ch));
            }
        }
    }
    if !spec
        .expression_types
        .contains_key(&NoteExpressionKind::Tuning.canonical_type_id())
    {
        errors.push(TuningMapValidationError::MissingTuningExpressionType);
    }
    for (&key, desc) in &spec.expression_types {
        if let Err(err) = validate_expression_type(key, desc, &spec.reserved_type_ids) {
            errors.push(err);
        }
    }
    for (&key, entry) in &spec.scale_entries {
        if let Err(err) = validate_scale_entry(key, entry) {
            errors.push(err);
        }
    }
    let mut enabled_rule_count = 0usize;
    let mut disabled_rule_count = 0usize;
    let mut seen_priorities: BTreeSet<(u16, u16)> = BTreeSet::new();
    for (key, rule) in &spec.mapping_rules {
        if let Err(err) = validate_mapping_rule(key, rule, spec) {
            errors.push(err);
        }
        if rule.enabled {
            enabled_rule_count += 1;
            if !seen_priorities.insert((rule.channel, rule.priority)) {
                errors.push(TuningMapValidationError::DuplicateRulePriorityConflict {
                    channel: rule.channel,
                    priority: rule.priority,
                });
            }
        } else {
            disabled_rule_count += 1;
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(TuningMapValidationReport {
        expression_type_count: spec.expression_types.len(),
        scale_entry_count: spec.scale_entries.len(),
        enabled_rule_count,
        disabled_rule_count,
        active_channel_count: spec.active_channels.len(),
        tuning_span_cents: spec.tuning_range.max_cents - spec.tuning_range.min_cents,
    })
}

pub fn normalized_to_cents(
    range: &TuningRangeSpec,
    normalized: f64,
) -> Result<f64, TuningMapValidationError> {
    validate_tuning_range(range)?;
    if !normalized.is_finite() || !(0.0..=1.0).contains(&normalized) {
        return Err(TuningMapValidationError::NormalizedInputOutOfRange);
    }
    let ratio = if normalized <= range.neutral_normalized {
        if range.neutral_normalized == 0.0 {
            return Ok(0.0);
        }
        let t = (normalized - range.neutral_normalized) / range.neutral_normalized;
        let shaped = shape_tuning_curve(range.curve_mode, t);
        return Ok(shaped * (-range.min_cents));
    } else {
        let span = 1.0 - range.neutral_normalized;
        if span == 0.0 {
            return Ok(0.0);
        }
        (normalized - range.neutral_normalized) / span
    };
    let shaped = shape_tuning_curve(range.curve_mode, ratio);
    Ok(shaped * range.max_cents)
}

pub fn cents_to_normalized(
    range: &TuningRangeSpec,
    cents: f64,
) -> Result<f64, TuningMapValidationError> {
    validate_tuning_range(range)?;
    if !cents.is_finite() || cents < range.min_cents || cents > range.max_cents {
        return Err(TuningMapValidationError::CentsInputOutOfRange);
    }
    if cents == 0.0 {
        return Ok(range.neutral_normalized);
    }
    if cents < 0.0 {
        let fraction = cents / (-range.min_cents);
        return Ok(
            (range.neutral_normalized + fraction * range.neutral_normalized).clamp(0.0, 1.0),
        );
    }
    let fraction = cents / range.max_cents;
    let upper = 1.0 - range.neutral_normalized;
    Ok((range.neutral_normalized + fraction * upper).clamp(0.0, 1.0))
}

pub fn note_and_cents_to_hz(
    reference_a4_hz: f64,
    midi_note: u8,
    cent_offset: f64,
) -> Result<f64, TuningMapValidationError> {
    if !reference_a4_hz.is_finite()
        || !(MIN_REFERENCE_A4_HZ..=MAX_REFERENCE_A4_HZ).contains(&reference_a4_hz)
    {
        return Err(TuningMapValidationError::InvalidReferenceFrequency);
    }
    if midi_note > MAX_MIDI_NOTE {
        return Err(TuningMapValidationError::MidiNoteOutOfRange(midi_note));
    }
    if !cent_offset.is_finite() {
        return Err(TuningMapValidationError::CentsInputOutOfRange);
    }
    let semitone_distance = (f64::from(midi_note) - 69.0) + (cent_offset / 100.0);
    Ok(reference_a4_hz * 2.0_f64.powf(semitone_distance / 12.0))
}

pub fn compute_glide_progress(
    glide: &PolyphonicGlideSpec,
    elapsed_ms: f64,
) -> Result<f64, TuningMapValidationError> {
    validate_glide_spec(glide)?;
    if !elapsed_ms.is_finite() || elapsed_ms < 0.0 {
        return Err(TuningMapValidationError::ElapsedTimeInvalid);
    }
    if glide.mode == GlideMode::Disabled || glide.glide_time_ms == 0.0 {
        return Ok(1.0);
    }
    let t = (elapsed_ms / glide.glide_time_ms).clamp(0.0, 1.0);
    let progress = match glide.curve_shape {
        GlideCurveShape::Linear => t,
        GlideCurveShape::Exponential => t * t,
        GlideCurveShape::SCurve => t * t * (3.0 - 2.0 * t),
        GlideCurveShape::Logarithmic => t.sqrt(),
    };
    Ok(progress.clamp(0.0, 1.0))
}

pub fn resolve_effective_tuning_cents(
    spec: &Vst3NoteExpressionTuningMapSpec,
    midi_note: u8,
    expression_normalized: f64,
    rule_id: Option<&str>,
) -> Result<f64, TuningMapValidationError> {
    if midi_note > MAX_MIDI_NOTE {
        return Err(TuningMapValidationError::MidiNoteOutOfRange(midi_note));
    }
    let base_cents = normalized_to_cents(&spec.tuning_range, expression_normalized)?;
    let scale_cents = spec
        .scale_entries
        .get(&midi_note)
        .map_or(0.0, |e| e.cent_offset);
    let multiplier = match rule_id {
        Some(id) => {
            let rule = spec
                .mapping_rules
                .get(id)
                .ok_or_else(|| TuningMapValidationError::MappingRuleNotFound(id.to_string()))?;
            if !rule.enabled || midi_note < rule.target_note_min || midi_note > rule.target_note_max
            {
                1.0
            } else {
                rule.scale_cents_multiplier
            }
        }
        None => 1.0,
    };
    Ok(base_cents * multiplier + scale_cents)
}

pub fn compute_polyphonic_glide_target(
    spec: &Vst3NoteExpressionTuningMapSpec,
    from_note: u8,
    to_note: u8,
    elapsed_ms: f64,
) -> Result<GlideStepOutput, TuningMapValidationError> {
    if from_note > MAX_MIDI_NOTE {
        return Err(TuningMapValidationError::MidiNoteOutOfRange(from_note));
    }
    if to_note > MAX_MIDI_NOTE {
        return Err(TuningMapValidationError::MidiNoteOutOfRange(to_note));
    }
    let progress = compute_glide_progress(&spec.glide, elapsed_ms)?;
    let raw_delta = f64::from(to_note) - f64::from(from_note);
    let max_interval = spec.glide.max_glide_interval_semitones;
    let clamped_delta = raw_delta.clamp(-max_interval, max_interval);
    let effective_start = f64::from(to_note) - clamped_delta;
    let current_note_position = effective_start + clamped_delta * progress;
    let current_hz =
        spec.tuning_range.reference_a4_hz * 2.0_f64.powf((current_note_position - 69.0) / 12.0);
    Ok(GlideStepOutput {
        progress,
        current_note_position,
        current_hz,
        clamped_interval_semitones: clamped_delta,
    })
}

pub fn build_default_12tet_spec(spec_id: &str) -> Vst3NoteExpressionTuningMapSpec {
    let mut expression_types = BTreeMap::new();
    expression_types.insert(
        NoteExpressionKind::Tuning.canonical_type_id(),
        NoteExpressionTypeDescriptor {
            type_id: NoteExpressionKind::Tuning.canonical_type_id(),
            kind: NoteExpressionKind::Tuning,
            title: "音高调音".to_string(),
            min_normalized: 0.0,
            max_normalized: 1.0,
            default_normalized: 0.5,
            is_bipolar: true,
            step_count: 0,
        },
    );
    let mut active_channels = BTreeSet::new();
    for ch in 0..=MAX_MIDI_CHANNEL {
        active_channels.insert(ch);
    }
    Vst3NoteExpressionTuningMapSpec {
        spec_id: spec_id.to_string(),
        schema_version: 1,
        tuning_range: TuningRangeSpec {
            min_cents: -1200.0,
            max_cents: 1200.0,
            neutral_normalized: 0.5,
            reference_a4_hz: 440.0,
            curve_mode: TuningCurveMode::LinearCents,
            interpolation: TuningInterpolationPolicy::SampleAccurate,
        },
        glide: PolyphonicGlideSpec {
            mode: GlideMode::PolyphonicPerNote,
            curve_shape: GlideCurveShape::SCurve,
            glide_time_ms: 80.0,
            max_glide_interval_semitones: 24.0,
            max_active_voices: 64,
            retrigger_on_release: false,
            preserve_tuning_on_steal: true,
        },
        expression_types,
        scale_entries: BTreeMap::new(),
        mapping_rules: BTreeMap::new(),
        active_channels,
        reserved_type_ids: BTreeSet::new(),
        max_events_per_block: 1024,
        sample_rate_hz: 48_000,
    }
}

fn shape_tuning_curve(mode: TuningCurveMode, normalized_signed: f64) -> f64 {
    let sign = if normalized_signed < 0.0 { -1.0 } else { 1.0 };
    let mag = normalized_signed.abs().clamp(0.0, 1.0);
    let shaped = match mode {
        TuningCurveMode::LinearCents => mag,
        TuningCurveMode::ExponentialRatio => mag * mag,
        TuningCurveMode::StepQuantized => (mag * 12.0).round() / 12.0,
        TuningCurveMode::CubicHermite => mag * mag * (3.0 - 2.0 * mag),
    };
    sign * shaped
}

#[cfg(test)]
mod tests;
