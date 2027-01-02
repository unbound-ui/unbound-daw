use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const VST3_TUNING_SPAN_SEMITONES: f64 = 240.0;
const VST3_TUNING_HALF_SPAN_SEMITONES: f64 = 120.0;
const CLAP_VOLUME_MAX_GAIN: f64 = 4.0;
const MIDI_MAX_CHANNEL: i16 = 15;
const MIDI_MAX_KEY: i16 = 127;
const MIDI_PITCH_BEND_CENTER: u16 = 8192;
const MIDI_PITCH_BEND_MAX: u16 = 16383;
const MIDI_CC_VOLUME: u8 = 7;
const MIDI_CC_PAN: u8 = 10;
const MIDI_CC_BRIGHTNESS: u8 = 74;
const MIDI_CC_VIBRATO: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CanonicalNoteId(u64);

impl CanonicalNoteId {
    pub fn new(raw: u64) -> Result<Self, BridgeError> {
        if raw == 0 {
            return Err(BridgeError::InvalidCanonicalNoteId(raw));
        }
        Ok(Self(raw))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Vst3NoteId(i32);

impl Vst3NoteId {
    pub fn new(raw: i32) -> Result<Self, BridgeError> {
        if raw < 0 {
            return Err(BridgeError::InvalidVst3NoteId(raw));
        }
        Ok(Self(raw))
    }

    pub fn get(self) -> i32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteKeySlot {
    pub port_index: i16,
    pub channel: i16,
    pub key: i16,
}

impl NoteKeySlot {
    pub fn new(port_index: i16, channel: i16, key: i16) -> Result<Self, BridgeError> {
        if port_index < 0 {
            return Err(BridgeError::InvalidClapPort(port_index));
        }
        if !(0..=MIDI_MAX_CHANNEL).contains(&channel) {
            return Err(BridgeError::InvalidMidiChannel(channel));
        }
        if !(0..=MIDI_MAX_KEY).contains(&key) {
            return Err(BridgeError::InvalidMidiKey(key));
        }
        Ok(Self {
            port_index,
            channel,
            key,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClapNoteTuple {
    pub port_index: i16,
    pub channel: i16,
    pub key: i16,
    pub note_id: i32,
}

impl ClapNoteTuple {
    pub fn new(port_index: i16, channel: i16, key: i16, note_id: i32) -> Result<Self, BridgeError> {
        let slot = NoteKeySlot::new(port_index, channel, key)?;
        if note_id < 0 {
            return Err(BridgeError::InvalidClapNoteId(note_id));
        }
        Ok(Self {
            port_index: slot.port_index,
            channel: slot.channel,
            key: slot.key,
            note_id,
        })
    }

    pub fn key_slot(self) -> NoteKeySlot {
        NoteKeySlot {
            port_index: self.port_index,
            channel: self.channel,
            key: self.key,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExpressionDimension {
    Volume,
    Pan,
    Tuning,
    Brightness,
    Vibrato,
    Pressure,
}

impl ExpressionDimension {
    pub fn neutral_vst3_value(self) -> f64 {
        match self {
            Self::Volume => 0.25,
            Self::Pan => 0.5,
            Self::Tuning => 0.5,
            Self::Brightness => 0.5,
            Self::Vibrato => 0.0,
            Self::Pressure => 0.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Volume => "音量",
            Self::Pan => "声像",
            Self::Tuning => "音高微调",
            Self::Brightness => "明亮度",
            Self::Vibrato => "颤音",
            Self::Pressure => "触后压力",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClapPolyModValue {
    pub dimension: ExpressionDimension,
    pub amount: f64,
    pub sensitivity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapDisambiguationPolicy {
    NewestFirst,
    OldestFirst,
    LowestVelocity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealPolicy {
    OldestActive,
    QuietFirst,
    SameKeyFirstThenOldest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonoFallbackPolicy {
    LatestVoiceWins,
    HighestPitchWins,
    LowestPitchWins,
    AverageActiveVoices,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceLifecycleState {
    Active,
    Releasing,
    Ended,
    Stolen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPluginFormat {
    Vst3,
    Clap,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginCapabilityProfile {
    pub format: TargetPluginFormat,
    pub supports_polyphonic_expression: bool,
    pub supports_clap_poly_modulation: bool,
    pub supported_dimensions: BTreeSet<ExpressionDimension>,
    pub fallback_policy: MonoFallbackPolicy,
    pub pitch_bend_range_semitones: f64,
}

impl PluginCapabilityProfile {
    pub fn full_vst3() -> Self {
        Self {
            format: TargetPluginFormat::Vst3,
            supports_polyphonic_expression: true,
            supports_clap_poly_modulation: false,
            supported_dimensions: all_expression_dimensions(),
            fallback_policy: MonoFallbackPolicy::LatestVoiceWins,
            pitch_bend_range_semitones: 48.0,
        }
    }

    pub fn full_clap() -> Self {
        Self {
            format: TargetPluginFormat::Clap,
            supports_polyphonic_expression: true,
            supports_clap_poly_modulation: true,
            supported_dimensions: all_expression_dimensions(),
            fallback_policy: MonoFallbackPolicy::LatestVoiceWins,
            pitch_bend_range_semitones: 48.0,
        }
    }

    pub fn mono_only(
        format: TargetPluginFormat,
        fallback_policy: MonoFallbackPolicy,
        pitch_bend_range_semitones: f64,
    ) -> Result<Self, BridgeError> {
        validate_positive_finite(pitch_bend_range_semitones, "弯音轮半音范围")?;
        Ok(Self {
            format,
            supports_polyphonic_expression: false,
            supports_clap_poly_modulation: false,
            supported_dimensions: BTreeSet::new(),
            fallback_policy,
            pitch_bend_range_semitones,
        })
    }

    pub fn validate(&self) -> Result<(), BridgeError> {
        validate_positive_finite(self.pitch_bend_range_semitones, "弯音轮半音范围")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeConfig {
    pub max_polyphony: usize,
    pub overlap_policy: OverlapDisambiguationPolicy,
    pub steal_policy: VoiceStealPolicy,
    pub target_profile: PluginCapabilityProfile,
}

impl BridgeConfig {
    pub fn new(
        max_polyphony: usize,
        overlap_policy: OverlapDisambiguationPolicy,
        steal_policy: VoiceStealPolicy,
        target_profile: PluginCapabilityProfile,
    ) -> Result<Self, BridgeError> {
        if max_polyphony == 0 {
            return Err(BridgeError::InvalidMaxPolyphony(max_polyphony));
        }
        target_profile.validate()?;
        Ok(Self {
            max_polyphony,
            overlap_policy,
            steal_policy,
            target_profile,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveVoiceRecord {
    pub canonical_id: CanonicalNoteId,
    pub vst3_id: Vst3NoteId,
    pub clap_tuple: ClapNoteTuple,
    pub velocity: f64,
    pub started_at_sample: u64,
    pub state: VoiceLifecycleState,
    pub expressions: BTreeMap<ExpressionDimension, f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceStealCleanupReport {
    pub stolen_canonical_id: CanonicalNoteId,
    pub stolen_vst3_id: Vst3NoteId,
    pub stolen_clap_tuple: ClapNoteTuple,
    pub emit_vst3_note_off: bool,
    pub emit_clap_note_end: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteAllocationResult {
    pub canonical_id: CanonicalNoteId,
    pub vst3_id: Vst3NoteId,
    pub clap_tuple: ClapNoteTuple,
    pub stolen_voice: Option<VoiceStealCleanupReport>,
    pub same_key_overlap_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonoChannelController {
    PitchBend14Bit { channel: i16, value: u16 },
    ControlChange7Bit { channel: i16, cc: u8, value: u8 },
    ChannelPressure7Bit { channel: i16, value: u8 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum RoutedExpressionEvent {
    Vst3Polyphonic {
        note_id: Vst3NoteId,
        dimension: ExpressionDimension,
        normalized_value: f64,
    },
    ClapPolyphonic {
        tuple: ClapNoteTuple,
        dimension: ExpressionDimension,
        clap_value: f64,
    },
    ClapPolyMod {
        tuple: ClapNoteTuple,
        poly_mod: ClapPolyModValue,
    },
    MonoChannelFallback {
        source_canonical_id: CanonicalNoteId,
        port_index: i16,
        controller: MonoChannelController,
        policy: MonoFallbackPolicy,
        suppressed: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeDiagnostics {
    pub active_voice_count: usize,
    pub releasing_voice_count: usize,
    pub vst3_map_len: usize,
    pub clap_tuple_map_len: usize,
    pub clap_id_map_len: usize,
    pub key_slot_ref_count: usize,
    pub total_stolen_count: u64,
    pub total_ended_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BridgeError {
    InvalidCanonicalNoteId(u64),
    InvalidVst3NoteId(i32),
    InvalidClapNoteId(i32),
    InvalidClapPort(i16),
    InvalidMidiChannel(i16),
    InvalidMidiKey(i16),
    InvalidMaxPolyphony(usize),
    InvalidVelocity(f64),
    InvalidPositiveParameter {
        name: &'static str,
        value: f64,
    },
    InvalidExpressionValue {
        dimension: ExpressionDimension,
        value: f64,
        allowed_range: &'static str,
    },
    UnknownCanonicalNoteId(CanonicalNoteId),
    UnknownVst3NoteId(Vst3NoteId),
    UnknownClapTuple(ClapNoteTuple),
    UnknownClapNoteId(i32),
    NoActiveNoteOnKeySlot(NoteKeySlot),
    DuplicateCanonicalNoteId(CanonicalNoteId),
    DuplicateVst3NoteId(Vst3NoteId),
    DuplicateClapNoteId(i32),
    IdentifierSpaceExhausted,
    InvalidStateTransition {
        canonical_id: CanonicalNoteId,
        current: VoiceLifecycleState,
        target: VoiceLifecycleState,
    },
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCanonicalNoteId(id) => {
                write!(f, "非法的统一内部音符标识：{id}（必须大于 0）")
            }
            Self::InvalidVst3NoteId(id) => {
                write!(f, "非法的 VST3 音符标识：{id}（必须为非负整数）")
            }
            Self::InvalidClapNoteId(id) => {
                write!(f, "非法的 CLAP 音符标识：{id}（必须为非负整数）")
            }
            Self::InvalidClapPort(port) => {
                write!(f, "非法的 CLAP 端口索引：{port}（必须为非负整数）")
            }
            Self::InvalidMidiChannel(channel) => {
                write!(f, "非法的 MIDI 通道号：{channel}（允许范围 0 至 15）")
            }
            Self::InvalidMidiKey(key) => {
                write!(f, "非法的 MIDI 音高键号：{key}（允许范围 0 至 127）")
            }
            Self::InvalidMaxPolyphony(limit) => {
                write!(f, "非法的最大复音数上限：{limit}（必须至少为 1）")
            }
            Self::InvalidVelocity(velocity) => {
                write!(
                    f,
                    "非法的音符力度值：{velocity}（必须为 0.0 至 1.0 的有限小数）"
                )
            }
            Self::InvalidPositiveParameter { name, value } => {
                write!(f, "参数“{name}”非法：{value}（必须为大于 0 的有限小数）")
            }
            Self::InvalidExpressionValue {
                dimension,
                value,
                allowed_range,
            } => write!(
                f,
                "表情维度“{}”数值越界或非法：{value}（允许范围：{allowed_range}）",
                dimension.label_zh()
            ),
            Self::UnknownCanonicalNoteId(id) => {
                write!(f, "未找到统一内部音符标识：{}", id.get())
            }
            Self::UnknownVst3NoteId(id) => {
                write!(f, "未找到 VST3 音符标识：{}", id.get())
            }
            Self::UnknownClapTuple(tuple) => write!(
                f,
                "未找到 CLAP 音符四元组：(端口 {}, 通道 {}, 键号 {}, 音符标识 {})",
                tuple.port_index, tuple.channel, tuple.key, tuple.note_id
            ),
            Self::UnknownClapNoteId(id) => {
                write!(f, "未找到 CLAP 音符标识：{id}")
            }
            Self::NoActiveNoteOnKeySlot(slot) => write!(
                f,
                "指定音高槽位当前无活跃音符：(端口 {}, 通道 {}, 键号 {})",
                slot.port_index, slot.channel, slot.key
            ),
            Self::DuplicateCanonicalNoteId(id) => {
                write!(f, "统一内部音符标识重复注册：{}", id.get())
            }
            Self::DuplicateVst3NoteId(id) => {
                write!(f, "VST3 音符标识重复注册：{}", id.get())
            }
            Self::DuplicateClapNoteId(id) => {
                write!(f, "CLAP 音符标识重复注册：{id}")
            }
            Self::IdentifierSpaceExhausted => write!(f, "音符标识分配空间已耗尽"),
            Self::InvalidStateTransition {
                canonical_id,
                current,
                target,
            } => write!(
                f,
                "音符 {} 的生命周期状态迁移非法：当前状态 {:?} 无法转为 {:?}",
                canonical_id.get(),
                current,
                target
            ),
        }
    }
}

impl std::error::Error for BridgeError {}

pub fn vst3_to_clap_expression(
    dimension: ExpressionDimension,
    vst3_normalized: f64,
) -> Result<f64, BridgeError> {
    validate_unit_interval(dimension, vst3_normalized)?;
    let converted = match dimension {
        ExpressionDimension::Tuning => (vst3_normalized - 0.5) * VST3_TUNING_SPAN_SEMITONES,
        ExpressionDimension::Volume => vst3_normalized * CLAP_VOLUME_MAX_GAIN,
        ExpressionDimension::Pan
        | ExpressionDimension::Brightness
        | ExpressionDimension::Vibrato
        | ExpressionDimension::Pressure => vst3_normalized,
    };
    Ok(converted)
}

pub fn clap_to_vst3_expression(
    dimension: ExpressionDimension,
    clap_value: f64,
) -> Result<f64, BridgeError> {
    if !clap_value.is_finite() {
        return Err(BridgeError::InvalidExpressionValue {
            dimension,
            value: clap_value,
            allowed_range: clap_allowed_range_label(dimension),
        });
    }
    let normalized = match dimension {
        ExpressionDimension::Tuning => {
            if !(-VST3_TUNING_HALF_SPAN_SEMITONES..=VST3_TUNING_HALF_SPAN_SEMITONES)
                .contains(&clap_value)
            {
                return Err(BridgeError::InvalidExpressionValue {
                    dimension,
                    value: clap_value,
                    allowed_range: clap_allowed_range_label(dimension),
                });
            }
            0.5 + (clap_value / VST3_TUNING_SPAN_SEMITONES)
        }
        ExpressionDimension::Volume => {
            if !(0.0..=CLAP_VOLUME_MAX_GAIN).contains(&clap_value) {
                return Err(BridgeError::InvalidExpressionValue {
                    dimension,
                    value: clap_value,
                    allowed_range: clap_allowed_range_label(dimension),
                });
            }
            clap_value / CLAP_VOLUME_MAX_GAIN
        }
        ExpressionDimension::Pan
        | ExpressionDimension::Brightness
        | ExpressionDimension::Vibrato
        | ExpressionDimension::Pressure => {
            if !(0.0..=1.0).contains(&clap_value) {
                return Err(BridgeError::InvalidExpressionValue {
                    dimension,
                    value: clap_value,
                    allowed_range: clap_allowed_range_label(dimension),
                });
            }
            clap_value
        }
    };
    Ok(normalized.clamp(0.0, 1.0))
}

pub fn vst3_to_clap_poly_mod(
    dimension: ExpressionDimension,
    vst3_normalized: f64,
    sensitivity: f64,
) -> Result<ClapPolyModValue, BridgeError> {
    validate_unit_interval(dimension, vst3_normalized)?;
    validate_positive_finite(sensitivity, "复音调制灵敏度")?;
    let neutral = dimension.neutral_vst3_value();
    let raw_delta = match dimension {
        ExpressionDimension::Pan
        | ExpressionDimension::Tuning
        | ExpressionDimension::Brightness => (vst3_normalized - neutral) * 2.0,
        ExpressionDimension::Volume => {
            if vst3_normalized >= neutral {
                (vst3_normalized - neutral) / (1.0 - neutral)
            } else {
                (vst3_normalized - neutral) / neutral
            }
        }
        ExpressionDimension::Vibrato | ExpressionDimension::Pressure => vst3_normalized - neutral,
    };
    Ok(ClapPolyModValue {
        dimension,
        amount: raw_delta * sensitivity,
        sensitivity,
    })
}

pub fn clap_poly_mod_to_vst3(poly_mod: ClapPolyModValue) -> Result<f64, BridgeError> {
    validate_positive_finite(poly_mod.sensitivity, "复音调制灵敏度")?;
    if !poly_mod.amount.is_finite() {
        return Err(BridgeError::InvalidExpressionValue {
            dimension: poly_mod.dimension,
            value: poly_mod.amount,
            allowed_range: "有限复音调制增量",
        });
    }
    let unit_delta = poly_mod.amount / poly_mod.sensitivity;
    let neutral = poly_mod.dimension.neutral_vst3_value();
    let vst3_value = match poly_mod.dimension {
        ExpressionDimension::Pan
        | ExpressionDimension::Tuning
        | ExpressionDimension::Brightness => {
            if !(-1.0..=1.0).contains(&unit_delta) {
                return Err(BridgeError::InvalidExpressionValue {
                    dimension: poly_mod.dimension,
                    value: unit_delta,
                    allowed_range: "-1.0 至 1.0",
                });
            }
            neutral + unit_delta * 0.5
        }
        ExpressionDimension::Volume => {
            if !(-1.0..=1.0).contains(&unit_delta) {
                return Err(BridgeError::InvalidExpressionValue {
                    dimension: poly_mod.dimension,
                    value: unit_delta,
                    allowed_range: "-1.0 至 1.0",
                });
            }
            if unit_delta >= 0.0 {
                neutral + unit_delta * (1.0 - neutral)
            } else {
                neutral + unit_delta * neutral
            }
        }
        ExpressionDimension::Vibrato | ExpressionDimension::Pressure => {
            if !(0.0..=1.0).contains(&unit_delta) {
                return Err(BridgeError::InvalidExpressionValue {
                    dimension: poly_mod.dimension,
                    value: unit_delta,
                    allowed_range: "0.0 至 1.0",
                });
            }
            neutral + unit_delta
        }
    };
    Ok(vst3_value.clamp(0.0, 1.0))
}

pub struct NoteExpressionBridge {
    config: BridgeConfig,
    next_canonical_raw: u64,
    next_plugin_note_id: i32,
    canonical_to_voice: BTreeMap<CanonicalNoteId, ActiveVoiceRecord>,
    vst3_to_canonical: BTreeMap<Vst3NoteId, CanonicalNoteId>,
    clap_tuple_to_canonical: BTreeMap<ClapNoteTuple, CanonicalNoteId>,
    clap_id_to_canonical: BTreeMap<i32, CanonicalNoteId>,
    key_slot_stacks: BTreeMap<NoteKeySlot, Vec<CanonicalNoteId>>,
    total_stolen_count: u64,
    total_ended_count: u64,
}

impl NoteExpressionBridge {
    pub fn new(config: BridgeConfig) -> Self {
        Self {
            config,
            next_canonical_raw: 1,
            next_plugin_note_id: 1,
            canonical_to_voice: BTreeMap::new(),
            vst3_to_canonical: BTreeMap::new(),
            clap_tuple_to_canonical: BTreeMap::new(),
            clap_id_to_canonical: BTreeMap::new(),
            key_slot_stacks: BTreeMap::new(),
            total_stolen_count: 0,
            total_ended_count: 0,
        }
    }

    pub fn config(&self) -> &BridgeConfig {
        &self.config
    }

    pub fn note_on(
        &mut self,
        slot: NoteKeySlot,
        velocity: f64,
        started_at_sample: u64,
    ) -> Result<NoteAllocationResult, BridgeError> {
        validate_velocity(velocity)?;
        let canonical_id = self.allocate_canonical_id()?;
        let ext_id = self.allocate_plugin_note_id()?;
        let vst3_id = Vst3NoteId::new(ext_id)?;
        let clap_tuple = ClapNoteTuple::new(slot.port_index, slot.channel, slot.key, ext_id)?;
        self.register_explicit_note(
            canonical_id,
            vst3_id,
            clap_tuple,
            velocity,
            started_at_sample,
        )
    }

    pub fn register_explicit_note(
        &mut self,
        canonical_id: CanonicalNoteId,
        vst3_id: Vst3NoteId,
        clap_tuple: ClapNoteTuple,
        velocity: f64,
        started_at_sample: u64,
    ) -> Result<NoteAllocationResult, BridgeError> {
        validate_velocity(velocity)?;
        let slot = NoteKeySlot::new(clap_tuple.port_index, clap_tuple.channel, clap_tuple.key)?;
        if self.canonical_to_voice.contains_key(&canonical_id) {
            return Err(BridgeError::DuplicateCanonicalNoteId(canonical_id));
        }
        if self.vst3_to_canonical.contains_key(&vst3_id) {
            return Err(BridgeError::DuplicateVst3NoteId(vst3_id));
        }
        if self.clap_id_to_canonical.contains_key(&clap_tuple.note_id) {
            return Err(BridgeError::DuplicateClapNoteId(clap_tuple.note_id));
        }

        let stolen_voice = if self.canonical_to_voice.len() >= self.config.max_polyphony {
            Some(self.steal_one_voice(slot)?)
        } else {
            None
        };

        let mut expressions = BTreeMap::new();
        for dim in all_expression_dimensions() {
            expressions.insert(dim, dim.neutral_vst3_value());
        }

        let record = ActiveVoiceRecord {
            canonical_id,
            vst3_id,
            clap_tuple,
            velocity,
            started_at_sample,
            state: VoiceLifecycleState::Active,
            expressions,
        };

        self.canonical_to_voice.insert(canonical_id, record);
        self.vst3_to_canonical.insert(vst3_id, canonical_id);
        self.clap_tuple_to_canonical
            .insert(clap_tuple, canonical_id);
        self.clap_id_to_canonical
            .insert(clap_tuple.note_id, canonical_id);

        let stack = self.key_slot_stacks.entry(slot).or_default();
        stack.push(canonical_id);
        let same_key_overlap_count = stack.len();

        Ok(NoteAllocationResult {
            canonical_id,
            vst3_id,
            clap_tuple,
            stolen_voice,
            same_key_overlap_count,
        })
    }

    pub fn canonical_to_vst3(
        &self,
        canonical_id: CanonicalNoteId,
    ) -> Result<Vst3NoteId, BridgeError> {
        self.canonical_to_voice
            .get(&canonical_id)
            .map(|record| record.vst3_id)
            .ok_or(BridgeError::UnknownCanonicalNoteId(canonical_id))
    }

    pub fn canonical_to_clap(
        &self,
        canonical_id: CanonicalNoteId,
    ) -> Result<ClapNoteTuple, BridgeError> {
        self.canonical_to_voice
            .get(&canonical_id)
            .map(|record| record.clap_tuple)
            .ok_or(BridgeError::UnknownCanonicalNoteId(canonical_id))
    }

    pub fn vst3_to_canonical(&self, vst3_id: Vst3NoteId) -> Result<CanonicalNoteId, BridgeError> {
        self.vst3_to_canonical
            .get(&vst3_id)
            .copied()
            .ok_or(BridgeError::UnknownVst3NoteId(vst3_id))
    }

    pub fn clap_tuple_to_canonical(
        &self,
        tuple: ClapNoteTuple,
    ) -> Result<CanonicalNoteId, BridgeError> {
        self.clap_tuple_to_canonical
            .get(&tuple)
            .copied()
            .ok_or(BridgeError::UnknownClapTuple(tuple))
    }

    pub fn clap_note_id_to_canonical(&self, note_id: i32) -> Result<CanonicalNoteId, BridgeError> {
        if note_id < 0 {
            return Err(BridgeError::InvalidClapNoteId(note_id));
        }
        self.clap_id_to_canonical
            .get(&note_id)
            .copied()
            .ok_or(BridgeError::UnknownClapNoteId(note_id))
    }

    pub fn voice_record(
        &self,
        canonical_id: CanonicalNoteId,
    ) -> Result<&ActiveVoiceRecord, BridgeError> {
        self.canonical_to_voice
            .get(&canonical_id)
            .ok_or(BridgeError::UnknownCanonicalNoteId(canonical_id))
    }

    pub fn active_notes_on_key_slot(&self, slot: NoteKeySlot) -> Vec<CanonicalNoteId> {
        match self.key_slot_stacks.get(&slot) {
            Some(ids) => ids.clone(),
            None => Vec::new(),
        }
    }

    pub fn resolve_wildcard_key_slot(
        &self,
        slot: NoteKeySlot,
    ) -> Result<CanonicalNoteId, BridgeError> {
        let candidates = self
            .key_slot_stacks
            .get(&slot)
            .ok_or(BridgeError::NoActiveNoteOnKeySlot(slot))?;
        let mut active_records = Vec::new();
        for id in candidates {
            if let Some(record) = self.canonical_to_voice.get(id)
                && record.state == VoiceLifecycleState::Active
            {
                active_records.push(record);
            }
        }
        if active_records.is_empty() {
            for id in candidates {
                if let Some(record) = self.canonical_to_voice.get(id) {
                    active_records.push(record);
                }
            }
        }
        let chosen = match self.config.overlap_policy {
            OverlapDisambiguationPolicy::NewestFirst => active_records
                .into_iter()
                .max_by_key(|r| (r.started_at_sample, r.canonical_id)),
            OverlapDisambiguationPolicy::OldestFirst => active_records
                .into_iter()
                .min_by_key(|r| (r.started_at_sample, r.canonical_id)),
            OverlapDisambiguationPolicy::LowestVelocity => {
                active_records.into_iter().min_by(|a, b| {
                    a.velocity
                        .total_cmp(&b.velocity)
                        .then_with(|| a.started_at_sample.cmp(&b.started_at_sample))
                        .then_with(|| a.canonical_id.cmp(&b.canonical_id))
                })
            }
        };
        chosen
            .map(|record| record.canonical_id)
            .ok_or(BridgeError::NoActiveNoteOnKeySlot(slot))
    }

    pub fn apply_vst3_expression(
        &mut self,
        vst3_id: Vst3NoteId,
        dimension: ExpressionDimension,
        vst3_normalized: f64,
    ) -> Result<RoutedExpressionEvent, BridgeError> {
        let canonical_id = self.vst3_to_canonical(vst3_id)?;
        self.apply_canonical_expression(canonical_id, dimension, vst3_normalized)
    }

    pub fn apply_clap_expression(
        &mut self,
        tuple: ClapNoteTuple,
        dimension: ExpressionDimension,
        clap_value: f64,
    ) -> Result<RoutedExpressionEvent, BridgeError> {
        let canonical_id = self.clap_tuple_to_canonical(tuple)?;
        let vst3_normalized = clap_to_vst3_expression(dimension, clap_value)?;
        self.apply_canonical_expression(canonical_id, dimension, vst3_normalized)
    }

    pub fn apply_canonical_expression(
        &mut self,
        canonical_id: CanonicalNoteId,
        dimension: ExpressionDimension,
        vst3_normalized: f64,
    ) -> Result<RoutedExpressionEvent, BridgeError> {
        validate_unit_interval(dimension, vst3_normalized)?;
        let (vst3_id, clap_tuple) = {
            let record = self
                .canonical_to_voice
                .get_mut(&canonical_id)
                .ok_or(BridgeError::UnknownCanonicalNoteId(canonical_id))?;
            record.expressions.insert(dimension, vst3_normalized);
            (record.vst3_id, record.clap_tuple)
        };

        let profile = &self.config.target_profile;
        let poly_capable = profile.supports_polyphonic_expression
            && profile.supported_dimensions.contains(&dimension);

        if poly_capable {
            match profile.format {
                TargetPluginFormat::Vst3 => {
                    return Ok(RoutedExpressionEvent::Vst3Polyphonic {
                        note_id: vst3_id,
                        dimension,
                        normalized_value: vst3_normalized,
                    });
                }
                TargetPluginFormat::Clap => {
                    if profile.supports_clap_poly_modulation {
                        let poly_mod = vst3_to_clap_poly_mod(dimension, vst3_normalized, 1.0)?;
                        return Ok(RoutedExpressionEvent::ClapPolyMod {
                            tuple: clap_tuple,
                            poly_mod,
                        });
                    }
                    let clap_value = vst3_to_clap_expression(dimension, vst3_normalized)?;
                    return Ok(RoutedExpressionEvent::ClapPolyphonic {
                        tuple: clap_tuple,
                        dimension,
                        clap_value,
                    });
                }
            }
        }

        self.build_mono_fallback_event(canonical_id, clap_tuple, dimension)
    }

    pub fn release_note(&mut self, canonical_id: CanonicalNoteId) -> Result<(), BridgeError> {
        let record = self
            .canonical_to_voice
            .get_mut(&canonical_id)
            .ok_or(BridgeError::UnknownCanonicalNoteId(canonical_id))?;
        if record.state != VoiceLifecycleState::Active {
            return Err(BridgeError::InvalidStateTransition {
                canonical_id,
                current: record.state,
                target: VoiceLifecycleState::Releasing,
            });
        }
        record.state = VoiceLifecycleState::Releasing;
        Ok(())
    }

    pub fn finalize_note_end(
        &mut self,
        canonical_id: CanonicalNoteId,
    ) -> Result<ActiveVoiceRecord, BridgeError> {
        let mut removed = self.remove_voice_from_all_maps(canonical_id)?;
        removed.state = VoiceLifecycleState::Ended;
        self.total_ended_count += 1;
        Ok(removed)
    }

    pub fn diagnostics(&self) -> BridgeDiagnostics {
        let mut active_voice_count = 0;
        let mut releasing_voice_count = 0;
        for record in self.canonical_to_voice.values() {
            match record.state {
                VoiceLifecycleState::Active => active_voice_count += 1,
                VoiceLifecycleState::Releasing => releasing_voice_count += 1,
                VoiceLifecycleState::Ended | VoiceLifecycleState::Stolen => {}
            }
        }
        let key_slot_ref_count = self.key_slot_stacks.values().map(Vec::len).sum();
        BridgeDiagnostics {
            active_voice_count,
            releasing_voice_count,
            vst3_map_len: self.vst3_to_canonical.len(),
            clap_tuple_map_len: self.clap_tuple_to_canonical.len(),
            clap_id_map_len: self.clap_id_to_canonical.len(),
            key_slot_ref_count,
            total_stolen_count: self.total_stolen_count,
            total_ended_count: self.total_ended_count,
        }
    }

    fn allocate_canonical_id(&mut self) -> Result<CanonicalNoteId, BridgeError> {
        let raw = self.next_canonical_raw;
        self.next_canonical_raw = self
            .next_canonical_raw
            .checked_add(1)
            .ok_or(BridgeError::IdentifierSpaceExhausted)?;
        CanonicalNoteId::new(raw)
    }

    fn allocate_plugin_note_id(&mut self) -> Result<i32, BridgeError> {
        let raw = self.next_plugin_note_id;
        self.next_plugin_note_id = self
            .next_plugin_note_id
            .checked_add(1)
            .ok_or(BridgeError::IdentifierSpaceExhausted)?;
        Ok(raw)
    }

    fn steal_one_voice(
        &mut self,
        incoming_slot: NoteKeySlot,
    ) -> Result<VoiceStealCleanupReport, BridgeError> {
        let victim_id = self
            .select_steal_victim(incoming_slot)
            .ok_or(BridgeError::NoActiveNoteOnKeySlot(incoming_slot))?;
        let removed = self.remove_voice_from_all_maps(victim_id)?;
        self.total_stolen_count += 1;
        Ok(VoiceStealCleanupReport {
            stolen_canonical_id: removed.canonical_id,
            stolen_vst3_id: removed.vst3_id,
            stolen_clap_tuple: removed.clap_tuple,
            emit_vst3_note_off: removed.state == VoiceLifecycleState::Active,
            emit_clap_note_end: true,
        })
    }

    fn select_steal_victim(&self, incoming_slot: NoteKeySlot) -> Option<CanonicalNoteId> {
        let releasing_first = |state: VoiceLifecycleState| match state {
            VoiceLifecycleState::Releasing => 0u8,
            VoiceLifecycleState::Active => 1u8,
            VoiceLifecycleState::Ended | VoiceLifecycleState::Stolen => 2u8,
        };

        match self.config.steal_policy {
            VoiceStealPolicy::OldestActive => self
                .canonical_to_voice
                .values()
                .min_by_key(|r| {
                    (
                        releasing_first(r.state),
                        r.started_at_sample,
                        r.canonical_id,
                    )
                })
                .map(|r| r.canonical_id),
            VoiceStealPolicy::QuietFirst => self
                .canonical_to_voice
                .values()
                .min_by(|a, b| {
                    releasing_first(a.state)
                        .cmp(&releasing_first(b.state))
                        .then_with(|| a.velocity.total_cmp(&b.velocity))
                        .then_with(|| a.started_at_sample.cmp(&b.started_at_sample))
                        .then_with(|| a.canonical_id.cmp(&b.canonical_id))
                })
                .map(|r| r.canonical_id),
            VoiceStealPolicy::SameKeyFirstThenOldest => {
                if let Some(same_key_ids) = self.key_slot_stacks.get(&incoming_slot) {
                    let same_key_victim = same_key_ids
                        .iter()
                        .filter_map(|id| self.canonical_to_voice.get(id))
                        .min_by_key(|r| {
                            (
                                releasing_first(r.state),
                                r.started_at_sample,
                                r.canonical_id,
                            )
                        })
                        .map(|r| r.canonical_id);
                    if same_key_victim.is_some() {
                        return same_key_victim;
                    }
                }
                self.canonical_to_voice
                    .values()
                    .min_by_key(|r| {
                        (
                            releasing_first(r.state),
                            r.started_at_sample,
                            r.canonical_id,
                        )
                    })
                    .map(|r| r.canonical_id)
            }
        }
    }

    fn remove_voice_from_all_maps(
        &mut self,
        canonical_id: CanonicalNoteId,
    ) -> Result<ActiveVoiceRecord, BridgeError> {
        let removed = self
            .canonical_to_voice
            .remove(&canonical_id)
            .ok_or(BridgeError::UnknownCanonicalNoteId(canonical_id))?;
        self.vst3_to_canonical.remove(&removed.vst3_id);
        self.clap_tuple_to_canonical.remove(&removed.clap_tuple);
        self.clap_id_to_canonical
            .remove(&removed.clap_tuple.note_id);

        let slot = removed.clap_tuple.key_slot();
        if let Some(stack) = self.key_slot_stacks.get_mut(&slot) {
            stack.retain(|id| *id != canonical_id);
            if stack.is_empty() {
                self.key_slot_stacks.remove(&slot);
            }
        }
        Ok(removed)
    }

    fn build_mono_fallback_event(
        &self,
        source_canonical_id: CanonicalNoteId,
        clap_tuple: ClapNoteTuple,
        dimension: ExpressionDimension,
    ) -> Result<RoutedExpressionEvent, BridgeError> {
        let policy = self.config.target_profile.fallback_policy;
        let same_channel_voices: Vec<&ActiveVoiceRecord> = self
            .canonical_to_voice
            .values()
            .filter(|r| {
                r.clap_tuple.port_index == clap_tuple.port_index
                    && r.clap_tuple.channel == clap_tuple.channel
            })
            .collect();

        let (effective_vst3_value, suppressed) = match policy {
            MonoFallbackPolicy::AverageActiveVoices => {
                let mut sum = 0.0;
                let mut count = 0usize;
                for voice in &same_channel_voices {
                    let val = match voice.expressions.get(&dimension).copied() {
                        Some(v) => v,
                        None => dimension.neutral_vst3_value(),
                    };
                    sum += val;
                    count += 1;
                }
                let avg = if count == 0 {
                    dimension.neutral_vst3_value()
                } else {
                    sum / (count as f64)
                };
                (avg, false)
            }
            MonoFallbackPolicy::LatestVoiceWins => {
                let winner = same_channel_voices
                    .iter()
                    .copied()
                    .max_by_key(|r| (r.started_at_sample, r.canonical_id));
                resolve_winner_value(winner, source_canonical_id, dimension)
            }
            MonoFallbackPolicy::HighestPitchWins => {
                let winner = same_channel_voices
                    .iter()
                    .copied()
                    .max_by_key(|r| (r.clap_tuple.key, r.started_at_sample, r.canonical_id));
                resolve_winner_value(winner, source_canonical_id, dimension)
            }
            MonoFallbackPolicy::LowestPitchWins => {
                let winner = same_channel_voices
                    .iter()
                    .copied()
                    .min_by_key(|r| (r.clap_tuple.key, r.started_at_sample, r.canonical_id));
                resolve_winner_value(winner, source_canonical_id, dimension)
            }
        };

        let controller = vst3_value_to_mono_controller(
            dimension,
            clap_tuple.channel,
            effective_vst3_value,
            self.config.target_profile.pitch_bend_range_semitones,
        )?;

        Ok(RoutedExpressionEvent::MonoChannelFallback {
            source_canonical_id,
            port_index: clap_tuple.port_index,
            controller,
            policy,
            suppressed,
        })
    }
}

fn resolve_winner_value(
    winner: Option<&ActiveVoiceRecord>,
    source_canonical_id: CanonicalNoteId,
    dimension: ExpressionDimension,
) -> (f64, bool) {
    match winner {
        Some(record) => {
            let value = match record.expressions.get(&dimension).copied() {
                Some(v) => v,
                None => dimension.neutral_vst3_value(),
            };
            (value, record.canonical_id != source_canonical_id)
        }
        None => (dimension.neutral_vst3_value(), true),
    }
}

fn vst3_value_to_mono_controller(
    dimension: ExpressionDimension,
    channel: i16,
    vst3_normalized: f64,
    pitch_bend_range_semitones: f64,
) -> Result<MonoChannelController, BridgeError> {
    validate_unit_interval(dimension, vst3_normalized)?;
    let controller = match dimension {
        ExpressionDimension::Tuning => {
            let semitones = vst3_to_clap_expression(ExpressionDimension::Tuning, vst3_normalized)?;
            let ratio = (semitones / pitch_bend_range_semitones).clamp(-1.0, 1.0);
            let raw = ((MIDI_PITCH_BEND_CENTER as f64) + ratio * 8191.0)
                .round()
                .clamp(0.0, MIDI_PITCH_BEND_MAX as f64) as u16;
            MonoChannelController::PitchBend14Bit {
                channel,
                value: raw,
            }
        }
        ExpressionDimension::Volume => MonoChannelController::ControlChange7Bit {
            channel,
            cc: MIDI_CC_VOLUME,
            value: normalized_to_midi7(vst3_normalized),
        },
        ExpressionDimension::Pan => MonoChannelController::ControlChange7Bit {
            channel,
            cc: MIDI_CC_PAN,
            value: normalized_to_midi7(vst3_normalized),
        },
        ExpressionDimension::Brightness => MonoChannelController::ControlChange7Bit {
            channel,
            cc: MIDI_CC_BRIGHTNESS,
            value: normalized_to_midi7(vst3_normalized),
        },
        ExpressionDimension::Vibrato => MonoChannelController::ControlChange7Bit {
            channel,
            cc: MIDI_CC_VIBRATO,
            value: normalized_to_midi7(vst3_normalized),
        },
        ExpressionDimension::Pressure => MonoChannelController::ChannelPressure7Bit {
            channel,
            value: normalized_to_midi7(vst3_normalized),
        },
    };
    Ok(controller)
}

fn normalized_to_midi7(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 127.0).round() as u8
}

fn all_expression_dimensions() -> BTreeSet<ExpressionDimension> {
    let mut set = BTreeSet::new();
    set.insert(ExpressionDimension::Volume);
    set.insert(ExpressionDimension::Pan);
    set.insert(ExpressionDimension::Tuning);
    set.insert(ExpressionDimension::Brightness);
    set.insert(ExpressionDimension::Vibrato);
    set.insert(ExpressionDimension::Pressure);
    set
}

fn validate_unit_interval(dimension: ExpressionDimension, value: f64) -> Result<(), BridgeError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(BridgeError::InvalidExpressionValue {
            dimension,
            value,
            allowed_range: "0.0 至 1.0",
        });
    }
    Ok(())
}

fn validate_velocity(velocity: f64) -> Result<(), BridgeError> {
    if !velocity.is_finite() || !(0.0..=1.0).contains(&velocity) {
        return Err(BridgeError::InvalidVelocity(velocity));
    }
    Ok(())
}

fn validate_positive_finite(value: f64, name: &'static str) -> Result<(), BridgeError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(BridgeError::InvalidPositiveParameter { name, value });
    }
    Ok(())
}

fn clap_allowed_range_label(dimension: ExpressionDimension) -> &'static str {
    match dimension {
        ExpressionDimension::Tuning => "-120.0 至 120.0 半音",
        ExpressionDimension::Volume => "0.0 至 4.0 线性增益",
        ExpressionDimension::Pan
        | ExpressionDimension::Brightness
        | ExpressionDimension::Vibrato
        | ExpressionDimension::Pressure => "0.0 至 1.0",
    }
}

#[cfg(test)]
mod tests;
