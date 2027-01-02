use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceTrackingError {
    InvalidConfig(String),
    InvalidChannel { channel: u8 },
    InvalidPitch { pitch: u8 },
    InvalidSampleRate { sample_rate: u32 },
    InvalidBlockSize { block_size: u32 },
    InvalidSampleOffset { offset: u32, block_size: u32 },
    InvalidNormalizedValue { field: &'static str, detail: String },
    InvalidTuning { detail: String },
    BlockOrderRegression { current: u64, incoming: u64 },
    InvalidNoteId { note_id: i32 },
    DuplicateNoteId { note_id: i32 },
    VoiceLimitExceeded { max_voices: usize },
    VoiceNotFound { slot_id: u32 },
    NoteIdNotFound { note_id: i32 },
    CustomExpressionInvalid { type_id: u32 },
    SnapshotVersionMismatch { expected: u32, actual: u32 },
    SnapshotChecksumMismatch { expected: u64, actual: u64 },
    EmptyExpressionText,
    ExpressionTextTooLong { len: usize, max_len: usize },
}

impl fmt::Display for VoiceTrackingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "声部追踪配置无效：{msg}"),
            Self::InvalidChannel { channel } => {
                write!(f, "通道编号超出有效范围（0 到 15）：{channel}")
            }
            Self::InvalidPitch { pitch } => {
                write!(f, "音高编号超出有效范围（0 到 127）：{pitch}")
            }
            Self::InvalidSampleRate { sample_rate } => {
                write!(f, "采样率必须大于零且不超过 768000 Hz：{sample_rate}")
            }
            Self::InvalidBlockSize { block_size } => {
                write!(f, "音频块大小必须大于零且不超过 65536 帧：{block_size}")
            }
            Self::InvalidSampleOffset { offset, block_size } => {
                write!(f, "采样点偏移量 {offset} 超出当前音频块长度 {block_size}")
            }
            Self::InvalidNormalizedValue { field, detail } => {
                write!(f, "归一化字段 {field} 数值无效：{detail}")
            }
            Self::InvalidTuning { detail } => write!(f, "音分微调数值无效：{detail}"),
            Self::BlockOrderRegression { current, incoming } => {
                write!(f, "音频块序号回退：当前为 {current}，收到 {incoming}")
            }
            Self::InvalidNoteId { note_id } => {
                write!(f, "VST3 NoteId 无效（需大于等于 -1）：{note_id}")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的活动 VST3 NoteId：{note_id}")
            }
            Self::VoiceLimitExceeded { max_voices } => {
                write!(f, "复音声部已达上限（{max_voices}），拒绝新音符")
            }
            Self::VoiceNotFound { slot_id } => {
                write!(f, "未找到对应的声部槽位：{slot_id}")
            }
            Self::NoteIdNotFound { note_id } => {
                write!(f, "未找到 NoteId 为 {note_id} 的活动声部")
            }
            Self::CustomExpressionInvalid { type_id } => {
                write!(
                    f,
                    "自定义表达式类型编号无效（需大于等于 100000）：{type_id}"
                )
            }
            Self::SnapshotVersionMismatch { expected, actual } => {
                write!(
                    f,
                    "声部追踪快照协议版本不匹配：期望 {expected}，实际 {actual}"
                )
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "声部追踪快照校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::EmptyExpressionText => write!(f, "音符表达式文本不能为空"),
            Self::ExpressionTextTooLong { len, max_len } => {
                write!(f, "音符表达式文本过长：{len} 字节（上限 {max_len} 字节）")
            }
        }
    }
}

impl std::error::Error for VoiceTrackingError {}

const SNAPSHOT_SCHEMA_VERSION: u32 = 1;
const MIN_CUSTOM_EXPRESSION_ID: u32 = 100_000;
const MAX_EXPRESSION_TEXT_BYTES: usize = 256;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_BLOCK_SIZE_FRAMES: u32 = 65_536;
const MAX_AUDIT_LOG_ENTRIES: usize = 4_096;
const MAX_DROPPED_RECORDS: usize = 1_024;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VstNoteId(i32);

impl VstNoteId {
    pub fn unassigned() -> Self {
        Self(-1)
    }

    pub fn from_raw(raw: i32) -> Result<Self, VoiceTrackingError> {
        if raw < -1 {
            return Err(VoiceTrackingError::InvalidNoteId { note_id: raw });
        }
        Ok(Self(raw))
    }

    pub fn from_assigned(raw: i32) -> Result<Self, VoiceTrackingError> {
        if raw < 0 {
            return Err(VoiceTrackingError::InvalidNoteId { note_id: raw });
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> i32 {
        self.0
    }

    pub fn is_assigned(self) -> bool {
        self.0 >= 0
    }

    pub fn is_wildcard(self) -> bool {
        self.0 == -1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VoiceSlotId(u32);

impl VoiceSlotId {
    pub fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelIndex(u8);

impl ChannelIndex {
    pub fn new(channel: u8) -> Result<Self, VoiceTrackingError> {
        if channel > 15 {
            return Err(VoiceTrackingError::InvalidChannel { channel });
        }
        Ok(Self(channel))
    }

    pub fn raw(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchValue(u8);

impl PitchValue {
    pub fn new(pitch: u8) -> Result<Self, VoiceTrackingError> {
        if pitch > 127 {
            return Err(VoiceTrackingError::InvalidPitch { pitch });
        }
        Ok(Self(pitch))
    }

    pub fn raw(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VoiceKey {
    pub bus_index: u16,
    pub channel: ChannelIndex,
    pub pitch: PitchValue,
}

impl VoiceKey {
    pub fn new(bus_index: u16, channel: u8, pitch: u8) -> Result<Self, VoiceTrackingError> {
        Ok(Self {
            bus_index,
            channel: ChannelIndex::new(channel)?,
            pitch: PitchValue::new(pitch)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelKey {
    pub bus_index: u16,
    pub channel: ChannelIndex,
}

impl ChannelKey {
    pub fn new(bus_index: u16, channel: u8) -> Result<Self, VoiceTrackingError> {
        Ok(Self {
            bus_index,
            channel: ChannelIndex::new(channel)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BlockTime {
    pub block_index: u64,
    pub sample_offset: u32,
    pub absolute_sample: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteExpressionTypeId {
    Volume,
    Pan,
    Tuning,
    Vibrato,
    Expression,
    Brightness,
    Text,
    Phoneme,
    Custom(u32),
}

impl NoteExpressionTypeId {
    pub fn from_vst_id(raw: u32) -> Result<Self, VoiceTrackingError> {
        match raw {
            0 => Ok(Self::Volume),
            1 => Ok(Self::Pan),
            2 => Ok(Self::Tuning),
            3 => Ok(Self::Vibrato),
            4 => Ok(Self::Expression),
            5 => Ok(Self::Brightness),
            6 => Ok(Self::Text),
            7 => Ok(Self::Phoneme),
            id if id >= MIN_CUSTOM_EXPRESSION_ID => Ok(Self::Custom(id)),
            id => Err(VoiceTrackingError::CustomExpressionInvalid { type_id: id }),
        }
    }

    pub fn to_vst_id(self) -> u32 {
        match self {
            Self::Volume => 0,
            Self::Pan => 1,
            Self::Tuning => 2,
            Self::Vibrato => 3,
            Self::Expression => 4,
            Self::Brightness => 5,
            Self::Text => 6,
            Self::Phoneme => 7,
            Self::Custom(id) => id,
        }
    }

    pub fn is_text_type(self) -> bool {
        matches!(self, Self::Text | Self::Phoneme)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Volume => "音量",
            Self::Pan => "声像",
            Self::Tuning => "音准微调",
            Self::Vibrato => "颤音",
            Self::Expression => "表现力",
            Self::Brightness => "明亮度",
            Self::Text => "文本",
            Self::Phoneme => "音素",
            Self::Custom(_) => "自定义",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExpressionSource {
    HostAutomation,
    MidiController,
    MpeExpression,
    PolyPressure,
    PluginFeedback,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CustomExpressionSpec {
    pub type_id: u32,
    pub title: String,
    pub short_title: String,
    pub default_normalized: f64,
    pub step_count: u32,
    pub is_bipolar: bool,
}

impl CustomExpressionSpec {
    pub fn validate(&self) -> Result<(), VoiceTrackingError> {
        if self.type_id < MIN_CUSTOM_EXPRESSION_ID {
            return Err(VoiceTrackingError::CustomExpressionInvalid {
                type_id: self.type_id,
            });
        }
        if self.title.trim().is_empty() {
            return Err(VoiceTrackingError::InvalidConfig(
                "自定义表达式标题不能为空".to_string(),
            ));
        }
        validate_unit_interval("default_normalized", self.default_normalized)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceState {
    Active,
    SustainedByPedal,
    Releasing,
    ForceStopped,
}

impl VoiceState {
    pub fn is_sound_active(self) -> bool {
        matches!(
            self,
            Self::Active | Self::SustainedByPedal | Self::Releasing
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "发声中",
            Self::SustainedByPedal => "踏板延音",
            Self::Releasing => "释放尾音",
            Self::ForceStopped => "已强制停止",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceAllocationPolicy {
    RejectWhenFull,
    StealOldest,
    StealOldestReleasing,
    StealLowestVelocity,
    StealQuietestPriority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteIdCollisionPolicy {
    RejectDuplicate,
    AllocateFreshId,
    ReplaceExisting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpressionRoutingPolicy {
    ExactOnly,
    FallbackNewestOnPitch,
    FallbackOldestOnPitch,
    FallbackBroadcastOnPitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpressionMatchKind {
    ExactNoteId,
    FallbackNewestPitch,
    FallbackOldestPitch,
    FallbackBroadcastPitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CleanupReason {
    AllNotesOff,
    AllSoundOff,
    TransportStop,
    TransportSeek,
    LoopBoundaryWrap,
    PluginBypass,
    PluginSuspend,
    PresetChange,
    PedalRelease,
    ReleaseTailExpired,
    MaxLifetimeExceeded,
    DuplicateNoteIdReplaced,
    VoiceStealing,
    ManualForceKill,
}

impl CleanupReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AllNotesOff => "全部音符关闭",
            Self::AllSoundOff => "全部声音静音",
            Self::TransportStop => "走带停止",
            Self::TransportSeek => "走带跳转",
            Self::LoopBoundaryWrap => "循环边界回绕",
            Self::PluginBypass => "插件旁通",
            Self::PluginSuspend => "插件挂起",
            Self::PresetChange => "预设切换",
            Self::PedalRelease => "踏板松开",
            Self::ReleaseTailExpired => "释放尾音超时",
            Self::MaxLifetimeExceeded => "声部存活超时",
            Self::DuplicateNoteIdReplaced => "重复 NoteId 替换",
            Self::VoiceStealing => "声部抢占",
            Self::ManualForceKill => "手动强制终止",
        }
    }

    pub fn is_emergency(self) -> bool {
        matches!(
            self,
            Self::AllSoundOff
                | Self::PluginSuspend
                | Self::MaxLifetimeExceeded
                | Self::ManualForceKill
        )
    }

    pub fn clears_pedals(self) -> bool {
        matches!(
            self,
            Self::AllNotesOff
                | Self::AllSoundOff
                | Self::TransportStop
                | Self::TransportSeek
                | Self::LoopBoundaryWrap
                | Self::PluginBypass
                | Self::PluginSuspend
                | Self::PresetChange
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceTrackingConfig {
    pub max_voices: usize,
    pub sample_rate: u32,
    pub block_size: u32,
    pub release_tail_max_samples: u64,
    pub max_voice_lifetime_samples: u64,
    pub next_auto_note_id_start: i32,
    pub allocation_policy: VoiceAllocationPolicy,
    pub collision_policy: NoteIdCollisionPolicy,
    pub routing_policy: ExpressionRoutingPolicy,
    pub allow_expression_during_release: bool,
    pub auto_assign_missing_note_id: bool,
    pub max_expression_drop_warn_bps: u32,
}

impl Default for VoiceTrackingConfig {
    fn default() -> Self {
        Self {
            max_voices: 128,
            sample_rate: 48_000,
            block_size: 512,
            release_tail_max_samples: 48_000 * 8,
            max_voice_lifetime_samples: 48_000 * 600,
            next_auto_note_id_start: 1,
            allocation_policy: VoiceAllocationPolicy::StealOldestReleasing,
            collision_policy: NoteIdCollisionPolicy::AllocateFreshId,
            routing_policy: ExpressionRoutingPolicy::FallbackNewestOnPitch,
            allow_expression_during_release: true,
            auto_assign_missing_note_id: true,
            max_expression_drop_warn_bps: 500,
        }
    }
}

impl VoiceTrackingConfig {
    pub fn validate(&self) -> Result<(), VoiceTrackingError> {
        if self.max_voices == 0 || self.max_voices > 4_096 {
            return Err(VoiceTrackingError::InvalidConfig(format!(
                "最大复音声部数必须在 1 到 4096 之间，当前为 {}",
                self.max_voices
            )));
        }
        if self.sample_rate == 0 || self.sample_rate > MAX_SAMPLE_RATE_HZ {
            return Err(VoiceTrackingError::InvalidSampleRate {
                sample_rate: self.sample_rate,
            });
        }
        if self.block_size == 0 || self.block_size > MAX_BLOCK_SIZE_FRAMES {
            return Err(VoiceTrackingError::InvalidBlockSize {
                block_size: self.block_size,
            });
        }
        if self.next_auto_note_id_start < 0 {
            return Err(VoiceTrackingError::InvalidNoteId {
                note_id: self.next_auto_note_id_start,
            });
        }
        if self.release_tail_max_samples == 0 {
            return Err(VoiceTrackingError::InvalidConfig(
                "释放尾音最长采样数必须大于零".to_string(),
            ));
        }
        if self.max_voice_lifetime_samples < self.release_tail_max_samples {
            return Err(VoiceTrackingError::InvalidConfig(
                "声部最大存活采样数不能小于释放尾音最长采样数".to_string(),
            ));
        }
        if self.max_expression_drop_warn_bps > 10_000 {
            return Err(VoiceTrackingError::InvalidConfig(
                "表达式丢弃告警阈值基点不能超过 10000".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VstNoteOnEvent {
    pub bus_index: u16,
    pub channel: u8,
    pub pitch: u8,
    pub tuning_cents: f32,
    pub velocity: f32,
    pub length_samples: i32,
    pub note_id: VstNoteId,
    pub sample_offset: u32,
    pub priority: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VstNoteOffEvent {
    pub bus_index: u16,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: f32,
    pub tuning_cents: f32,
    pub note_id: VstNoteId,
    pub sample_offset: u32,
    pub immediate_stop: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VstNoteExpressionEvent {
    pub bus_index: u16,
    pub channel: u8,
    pub pitch: Option<u8>,
    pub note_id: VstNoteId,
    pub type_id: NoteExpressionTypeId,
    pub value: f64,
    pub sample_offset: u32,
    pub source: ExpressionSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VstNoteExpressionTextEvent {
    pub bus_index: u16,
    pub channel: u8,
    pub pitch: Option<u8>,
    pub note_id: VstNoteId,
    pub type_id: NoteExpressionTypeId,
    pub text: String,
    pub sample_offset: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VstPolyPressureEvent {
    pub bus_index: u16,
    pub channel: u8,
    pub pitch: u8,
    pub pressure: f32,
    pub note_id: VstNoteId,
    pub sample_offset: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteExpressionSnapshot {
    pub type_id: NoteExpressionTypeId,
    pub last_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub update_count: u64,
    pub last_updated: BlockTime,
    pub source: ExpressionSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackedVoice {
    pub slot_id: VoiceSlotId,
    pub key: VoiceKey,
    pub note_id: VstNoteId,
    pub assigned_by_host: bool,
    pub state: VoiceState,
    pub velocity: f32,
    pub tuning_cents: f32,
    pub expected_length_samples: i32,
    pub priority: u8,
    pub started_at: BlockTime,
    pub release_started_at: Option<BlockTime>,
    pub sustain_latched: bool,
    pub sostenuto_latched: bool,
    pub expressions: BTreeMap<NoteExpressionTypeId, NoteExpressionSnapshot>,
    pub expression_texts: BTreeMap<NoteExpressionTypeId, String>,
}

impl TrackedVoice {
    pub fn total_expression_updates(&self) -> u64 {
        self.expressions.values().map(|s| s.update_count).sum()
    }

    pub fn age_samples(&self, current_sample: u64) -> u64 {
        current_sample.saturating_sub(self.started_at.absolute_sample)
    }

    pub fn release_elapsed_samples(&self, current_sample: u64) -> Option<u64> {
        self.release_started_at
            .map(|t| current_sample.saturating_sub(t.absolute_sample))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyntheticNoteOffEvent {
    pub slot_id: VoiceSlotId,
    pub bus_index: u16,
    pub channel: u8,
    pub pitch: u8,
    pub note_id: VstNoteId,
    pub velocity: f32,
    pub sample_offset: u32,
    pub reason: CleanupReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteOnOutcome {
    pub slot_id: VoiceSlotId,
    pub resolved_note_id: VstNoteId,
    pub reassigned_id: bool,
    pub cleanup_events: Vec<SyntheticNoteOffEvent>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteOffOutcome {
    pub matched_slots: Vec<VoiceSlotId>,
    pub deferred_to_pedal: bool,
    pub release_events: Vec<SyntheticNoteOffEvent>,
    pub unmatched: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutedExpressionTarget {
    pub slot_id: VoiceSlotId,
    pub resolved_note_id: VstNoteId,
    pub match_kind: ExpressionMatchKind,
    pub type_id: NoteExpressionTypeId,
    pub value: f64,
    pub sample_offset: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionRouteOutcome {
    pub routed_targets: Vec<RoutedExpressionTarget>,
    pub dropped_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedExpressionRecord {
    pub block_time: BlockTime,
    pub bus_index: u16,
    pub channel: u8,
    pub note_id: VstNoteId,
    pub type_id: NoteExpressionTypeId,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupAuditEntry {
    pub block_time: BlockTime,
    pub slot_id: VoiceSlotId,
    pub note_id: VstNoteId,
    pub bus_index: u16,
    pub channel: u8,
    pub pitch: u8,
    pub reason: CleanupReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PedalState {
    pub sustain_engaged: bool,
    pub sostenuto_engaged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrackerCounters {
    pub total_note_ons: u64,
    pub total_note_offs: u64,
    pub total_unmatched_note_offs: u64,
    pub total_auto_assigned_ids: u64,
    pub total_collision_resolutions: u64,
    pub total_voices_stolen: u64,
    pub total_cleanup_note_offs: u64,
    pub total_watchdog_reaps: u64,
    pub total_expressions_routed: u64,
    pub total_expressions_dropped: u64,
    pub total_text_expressions_routed: u64,
    pub total_poly_pressure_routed: u64,
    pub peak_active_voices: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackerStats {
    pub active_voices: usize,
    pub sounding_voices: usize,
    pub sustained_voices: usize,
    pub releasing_voices: usize,
    pub registered_custom_expressions: usize,
    pub engaged_sustain_channels: usize,
    pub engaged_sostenuto_channels: usize,
    pub current_block_index: u64,
    pub current_sample_cursor: u64,
    pub counters: TrackerCounters,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditSeverity {
    Healthy,
    Warning,
    Critical,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceTrackingAuditReport {
    pub severity: AuditSeverity,
    pub index_inconsistencies: usize,
    pub stale_releasing_voices: usize,
    pub over_lifetime_voices: usize,
    pub expression_drop_bps: u32,
    pub active_voice_count: usize,
    pub peak_active_voices: usize,
    pub findings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackerSnapshot {
    pub schema_version: u32,
    pub block_index: u64,
    pub current_sample: u64,
    pub active_slots: Vec<VoiceSlotId>,
    pub active_note_ids: Vec<VstNoteId>,
    pub total_note_ons: u64,
    pub total_note_offs: u64,
    pub total_cleanup_note_offs: u64,
    pub total_expressions_routed: u64,
    pub total_expressions_dropped: u64,
    pub checksum: u64,
}

pub struct Vst3NoteIdVoiceTracker {
    config: VoiceTrackingConfig,
    block_index: u64,
    block_base_sample: u64,
    current_sample: u64,
    next_slot_id: u32,
    next_auto_note_id: i32,
    voices: BTreeMap<VoiceSlotId, TrackedVoice>,
    note_id_index: BTreeMap<VstNoteId, VoiceSlotId>,
    pitch_index: BTreeMap<VoiceKey, Vec<VoiceSlotId>>,
    channel_pedals: BTreeMap<ChannelKey, PedalState>,
    custom_expressions: BTreeMap<u32, CustomExpressionSpec>,
    cleanup_log: Vec<CleanupAuditEntry>,
    dropped_expressions: Vec<DroppedExpressionRecord>,
    counters: TrackerCounters,
}

impl Vst3NoteIdVoiceTracker {
    pub fn new(config: VoiceTrackingConfig) -> Result<Self, VoiceTrackingError> {
        config.validate()?;
        let next_auto_note_id = config.next_auto_note_id_start;
        Ok(Self {
            config,
            block_index: 0,
            block_base_sample: 0,
            current_sample: 0,
            next_slot_id: 1,
            next_auto_note_id,
            voices: BTreeMap::new(),
            note_id_index: BTreeMap::new(),
            pitch_index: BTreeMap::new(),
            channel_pedals: BTreeMap::new(),
            custom_expressions: BTreeMap::new(),
            cleanup_log: Vec::new(),
            dropped_expressions: Vec::new(),
            counters: TrackerCounters::default(),
        })
    }

    pub fn config(&self) -> &VoiceTrackingConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.block_index = 0;
        self.block_base_sample = 0;
        self.current_sample = 0;
        self.next_slot_id = 1;
        self.next_auto_note_id = self.config.next_auto_note_id_start;
        self.voices.clear();
        self.note_id_index.clear();
        self.pitch_index.clear();
        self.channel_pedals.clear();
        self.cleanup_log.clear();
        self.dropped_expressions.clear();
        self.counters = TrackerCounters::default();
    }

    pub fn register_custom_expression(
        &mut self,
        spec: CustomExpressionSpec,
    ) -> Result<(), VoiceTrackingError> {
        spec.validate()?;
        self.custom_expressions.insert(spec.type_id, spec);
        Ok(())
    }

    pub fn custom_expression(&self, type_id: u32) -> Option<&CustomExpressionSpec> {
        self.custom_expressions.get(&type_id)
    }

    pub fn begin_block(
        &mut self,
        block_index: u64,
        block_size: u32,
    ) -> Result<(), VoiceTrackingError> {
        if block_size == 0 || block_size > MAX_BLOCK_SIZE_FRAMES {
            return Err(VoiceTrackingError::InvalidBlockSize { block_size });
        }
        if block_index < self.block_index {
            return Err(VoiceTrackingError::BlockOrderRegression {
                current: self.block_index,
                incoming: block_index,
            });
        }
        if block_index > self.block_index {
            let delta_blocks = block_index.saturating_sub(self.block_index);
            let advance = delta_blocks.saturating_mul(u64::from(self.config.block_size));
            self.block_base_sample = self.block_base_sample.saturating_add(advance);
            self.block_index = block_index;
            if self.block_base_sample > self.current_sample {
                self.current_sample = self.block_base_sample;
            }
        }
        self.config.block_size = block_size;
        Ok(())
    }

    pub fn process_note_on(
        &mut self,
        event: &VstNoteOnEvent,
    ) -> Result<NoteOnOutcome, VoiceTrackingError> {
        let key = VoiceKey::new(event.bus_index, event.channel, event.pitch)?;
        self.validate_sample_offset(event.sample_offset)?;
        validate_velocity("velocity", event.velocity)?;
        validate_tuning(event.tuning_cents)?;

        let block_time = self.make_block_time(event.sample_offset);
        let mut cleanup_events = Vec::new();
        let mut reassigned_id = false;
        let mut assigned_by_host = false;

        let resolved_note_id = if event.note_id.is_wildcard() {
            if self.config.auto_assign_missing_note_id {
                reassigned_id = true;
                assigned_by_host = true;
                self.counters.total_auto_assigned_ids += 1;
                self.allocate_fresh_note_id()
            } else {
                VstNoteId::unassigned()
            }
        } else if let Some(&existing_slot) = self.note_id_index.get(&event.note_id) {
            self.counters.total_collision_resolutions += 1;
            match self.config.collision_policy {
                NoteIdCollisionPolicy::RejectDuplicate => {
                    return Err(VoiceTrackingError::DuplicateNoteId {
                        note_id: event.note_id.raw(),
                    });
                }
                NoteIdCollisionPolicy::AllocateFreshId => {
                    reassigned_id = true;
                    assigned_by_host = true;
                    self.allocate_fresh_note_id()
                }
                NoteIdCollisionPolicy::ReplaceExisting => {
                    let removed = self.remove_voice_with_reason(
                        existing_slot,
                        CleanupReason::DuplicateNoteIdReplaced,
                        event.sample_offset,
                    );
                    if let Some(ev) = removed {
                        cleanup_events.push(ev);
                    }
                    event.note_id
                }
            }
        } else {
            event.note_id
        };

        if self.voices.len() >= self.config.max_voices {
            let victim = self.select_steal_victim();
            match victim {
                Some(slot_id) => {
                    if let Some(ev) = self.remove_voice_with_reason(
                        slot_id,
                        CleanupReason::VoiceStealing,
                        event.sample_offset,
                    ) {
                        self.counters.total_voices_stolen += 1;
                        cleanup_events.push(ev);
                    }
                }
                None => {
                    return Err(VoiceTrackingError::VoiceLimitExceeded {
                        max_voices: self.config.max_voices,
                    });
                }
            }
        }

        let slot_id = self.allocate_slot_id();
        let voice = TrackedVoice {
            slot_id,
            key,
            note_id: resolved_note_id,
            assigned_by_host,
            state: VoiceState::Active,
            velocity: event.velocity,
            tuning_cents: event.tuning_cents,
            expected_length_samples: event.length_samples,
            priority: event.priority,
            started_at: block_time,
            release_started_at: None,
            sustain_latched: false,
            sostenuto_latched: false,
            expressions: BTreeMap::new(),
            expression_texts: BTreeMap::new(),
        };

        self.voices.insert(slot_id, voice);
        if resolved_note_id.is_assigned() {
            self.note_id_index.insert(resolved_note_id, slot_id);
        }
        self.pitch_index.entry(key).or_default().push(slot_id);

        self.counters.total_note_ons += 1;
        if self.voices.len() > self.counters.peak_active_voices {
            self.counters.peak_active_voices = self.voices.len();
        }

        Ok(NoteOnOutcome {
            slot_id,
            resolved_note_id,
            reassigned_id,
            cleanup_events,
        })
    }

    pub fn process_note_off(
        &mut self,
        event: &VstNoteOffEvent,
    ) -> Result<NoteOffOutcome, VoiceTrackingError> {
        let key = VoiceKey::new(event.bus_index, event.channel, event.pitch)?;
        self.validate_sample_offset(event.sample_offset)?;
        validate_velocity("velocity", event.velocity)?;
        validate_tuning(event.tuning_cents)?;

        let block_time = self.make_block_time(event.sample_offset);
        let channel_key = ChannelKey {
            bus_index: key.bus_index,
            channel: key.channel,
        };
        let pedal = self
            .channel_pedals
            .get(&channel_key)
            .copied()
            .unwrap_or_default();

        let target_slots = self.find_note_off_targets(event.note_id, key);
        if target_slots.is_empty() {
            self.counters.total_unmatched_note_offs += 1;
            return Ok(NoteOffOutcome {
                matched_slots: Vec::new(),
                deferred_to_pedal: false,
                release_events: Vec::new(),
                unmatched: true,
            });
        }

        self.counters.total_note_offs += 1;

        let mut deferred_to_pedal = false;
        let mut release_events = Vec::new();
        let mut matched_slots = Vec::new();

        for slot_id in target_slots {
            matched_slots.push(slot_id);
            if event.immediate_stop {
                if let Some(ev) = self.remove_voice_with_reason(
                    slot_id,
                    CleanupReason::ManualForceKill,
                    event.sample_offset,
                ) {
                    release_events.push(ev);
                }
                continue;
            }

            let hold_by_sustain = pedal.sustain_engaged;
            let hold_by_sostenuto = self
                .voices
                .get(&slot_id)
                .map(|v| v.sostenuto_latched && pedal.sostenuto_engaged)
                .unwrap_or(false);

            if hold_by_sustain || hold_by_sostenuto {
                deferred_to_pedal = true;
                if let Some(voice) = self.voices.get_mut(&slot_id) {
                    voice.state = VoiceState::SustainedByPedal;
                    if hold_by_sustain {
                        voice.sustain_latched = true;
                    }
                }
            } else if let Some(voice) = self.voices.get_mut(&slot_id) {
                voice.state = VoiceState::Releasing;
                voice.release_started_at = Some(block_time);
                voice.sustain_latched = false;
                voice.sostenuto_latched = false;
                release_events.push(SyntheticNoteOffEvent {
                    slot_id,
                    bus_index: voice.key.bus_index,
                    channel: voice.key.channel.raw(),
                    pitch: voice.key.pitch.raw(),
                    note_id: voice.note_id,
                    velocity: event.velocity,
                    sample_offset: event.sample_offset,
                    reason: CleanupReason::ReleaseTailExpired,
                });
            }
        }

        Ok(NoteOffOutcome {
            matched_slots,
            deferred_to_pedal,
            release_events,
            unmatched: false,
        })
    }

    pub fn process_poly_pressure(
        &mut self,
        event: &VstPolyPressureEvent,
    ) -> Result<ExpressionRouteOutcome, VoiceTrackingError> {
        let _ = PitchValue::new(event.pitch)?;
        let _ = ChannelIndex::new(event.channel)?;
        self.validate_sample_offset(event.sample_offset)?;
        validate_velocity("pressure", event.pressure)?;

        let expr_event = VstNoteExpressionEvent {
            bus_index: event.bus_index,
            channel: event.channel,
            pitch: Some(event.pitch),
            note_id: event.note_id,
            type_id: NoteExpressionTypeId::Expression,
            value: f64::from(event.pressure),
            sample_offset: event.sample_offset,
            source: ExpressionSource::PolyPressure,
        };
        let outcome = self.process_note_expression(&expr_event)?;
        if !outcome.routed_targets.is_empty() {
            self.counters.total_poly_pressure_routed += 1;
        }
        Ok(outcome)
    }

    pub fn process_note_expression(
        &mut self,
        event: &VstNoteExpressionEvent,
    ) -> Result<ExpressionRouteOutcome, VoiceTrackingError> {
        let _ = ChannelIndex::new(event.channel)?;
        if let Some(pitch) = event.pitch {
            let _ = PitchValue::new(pitch)?;
        }
        self.validate_sample_offset(event.sample_offset)?;
        validate_unit_interval("value", event.value)?;

        let block_time = self.make_block_time(event.sample_offset);
        let targets = self.resolve_expression_targets(
            event.bus_index,
            event.channel,
            event.pitch,
            event.note_id,
        );

        if targets.is_empty() {
            let reason = format!(
                "无法匹配{}表达式目标（NoteId={}）",
                event.type_id.label_zh(),
                event.note_id.raw()
            );
            self.record_dropped_expression(
                block_time,
                event.bus_index,
                event.channel,
                event.note_id,
                event.type_id,
                reason.clone(),
            );
            return Ok(ExpressionRouteOutcome {
                routed_targets: Vec::new(),
                dropped_reason: Some(reason),
            });
        }

        let mut routed_targets = Vec::new();
        for (slot_id, match_kind) in targets {
            if let Some(voice) = self.voices.get_mut(&slot_id) {
                let resolved_note_id = voice.note_id;
                let entry = voice.expressions.entry(event.type_id).or_insert_with(|| {
                    NoteExpressionSnapshot {
                        type_id: event.type_id,
                        last_value: event.value,
                        min_value: event.value,
                        max_value: event.value,
                        update_count: 0,
                        last_updated: block_time,
                        source: event.source,
                    }
                });
                entry.last_value = event.value;
                if event.value < entry.min_value {
                    entry.min_value = event.value;
                }
                if event.value > entry.max_value {
                    entry.max_value = event.value;
                }
                entry.update_count += 1;
                entry.last_updated = block_time;
                entry.source = event.source;

                routed_targets.push(RoutedExpressionTarget {
                    slot_id,
                    resolved_note_id,
                    match_kind,
                    type_id: event.type_id,
                    value: event.value,
                    sample_offset: event.sample_offset,
                });
                self.counters.total_expressions_routed += 1;
            }
        }

        Ok(ExpressionRouteOutcome {
            routed_targets,
            dropped_reason: None,
        })
    }

    pub fn process_note_expression_text(
        &mut self,
        event: &VstNoteExpressionTextEvent,
    ) -> Result<ExpressionRouteOutcome, VoiceTrackingError> {
        let _ = ChannelIndex::new(event.channel)?;
        if let Some(pitch) = event.pitch {
            let _ = PitchValue::new(pitch)?;
        }
        self.validate_sample_offset(event.sample_offset)?;
        if event.text.is_empty() {
            return Err(VoiceTrackingError::EmptyExpressionText);
        }
        if event.text.len() > MAX_EXPRESSION_TEXT_BYTES {
            return Err(VoiceTrackingError::ExpressionTextTooLong {
                len: event.text.len(),
                max_len: MAX_EXPRESSION_TEXT_BYTES,
            });
        }
        if !event.type_id.is_text_type() {
            return Err(VoiceTrackingError::InvalidConfig(format!(
                "类型 {} 不是文本类音符表达式",
                event.type_id.label_zh()
            )));
        }

        let block_time = self.make_block_time(event.sample_offset);
        let targets = self.resolve_expression_targets(
            event.bus_index,
            event.channel,
            event.pitch,
            event.note_id,
        );
        if targets.is_empty() {
            let reason = format!(
                "无法匹配{}文本表达式目标（NoteId={}）",
                event.type_id.label_zh(),
                event.note_id.raw()
            );
            self.record_dropped_expression(
                block_time,
                event.bus_index,
                event.channel,
                event.note_id,
                event.type_id,
                reason.clone(),
            );
            return Ok(ExpressionRouteOutcome {
                routed_targets: Vec::new(),
                dropped_reason: Some(reason),
            });
        }

        let mut routed_targets = Vec::new();
        for (slot_id, match_kind) in targets {
            if let Some(voice) = self.voices.get_mut(&slot_id) {
                let resolved_note_id = voice.note_id;
                voice
                    .expression_texts
                    .insert(event.type_id, event.text.clone());
                routed_targets.push(RoutedExpressionTarget {
                    slot_id,
                    resolved_note_id,
                    match_kind,
                    type_id: event.type_id,
                    value: 1.0,
                    sample_offset: event.sample_offset,
                });
                self.counters.total_text_expressions_routed += 1;
            }
        }

        Ok(ExpressionRouteOutcome {
            routed_targets,
            dropped_reason: None,
        })
    }

    pub fn set_sustain_pedal(
        &mut self,
        bus_index: u16,
        channel: u8,
        engaged: bool,
        sample_offset: u32,
    ) -> Result<Vec<SyntheticNoteOffEvent>, VoiceTrackingError> {
        let key = ChannelKey::new(bus_index, channel)?;
        self.validate_sample_offset(sample_offset)?;

        let prev = self.channel_pedals.entry(key).or_default();
        let was_engaged = prev.sustain_engaged;
        prev.sustain_engaged = engaged;

        if was_engaged && !engaged {
            let mut to_release = Vec::new();
            let block_time = self.make_block_time(sample_offset);
            let sostenuto_engaged = self
                .channel_pedals
                .get(&key)
                .map(|p| p.sostenuto_engaged)
                .unwrap_or(false);

            for (&slot_id, voice) in &mut self.voices {
                if voice.key.bus_index == bus_index
                    && voice.key.channel == key.channel
                    && voice.state == VoiceState::SustainedByPedal
                    && voice.sustain_latched
                {
                    voice.sustain_latched = false;
                    if !(voice.sostenuto_latched && sostenuto_engaged) {
                        voice.state = VoiceState::Releasing;
                        voice.release_started_at = Some(block_time);
                        to_release.push(SyntheticNoteOffEvent {
                            slot_id,
                            bus_index,
                            channel,
                            pitch: voice.key.pitch.raw(),
                            note_id: voice.note_id,
                            velocity: 0.0,
                            sample_offset,
                            reason: CleanupReason::PedalRelease,
                        });
                    }
                }
            }
            return Ok(to_release);
        }

        Ok(Vec::new())
    }

    pub fn set_sostenuto_pedal(
        &mut self,
        bus_index: u16,
        channel: u8,
        engaged: bool,
        sample_offset: u32,
    ) -> Result<Vec<SyntheticNoteOffEvent>, VoiceTrackingError> {
        let key = ChannelKey::new(bus_index, channel)?;
        self.validate_sample_offset(sample_offset)?;

        let prev = self.channel_pedals.entry(key).or_default();
        let was_engaged = prev.sostenuto_engaged;
        prev.sostenuto_engaged = engaged;

        if !was_engaged && engaged {
            for voice in self.voices.values_mut() {
                if voice.key.bus_index == bus_index
                    && voice.key.channel == key.channel
                    && voice.state == VoiceState::Active
                {
                    voice.sostenuto_latched = true;
                }
            }
            return Ok(Vec::new());
        }

        if was_engaged && !engaged {
            let mut to_release = Vec::new();
            let block_time = self.make_block_time(sample_offset);
            let sustain_engaged = self
                .channel_pedals
                .get(&key)
                .map(|p| p.sustain_engaged)
                .unwrap_or(false);

            for (&slot_id, voice) in &mut self.voices {
                if voice.key.bus_index == bus_index
                    && voice.key.channel == key.channel
                    && voice.sostenuto_latched
                {
                    voice.sostenuto_latched = false;
                    if voice.state == VoiceState::SustainedByPedal
                        && !(voice.sustain_latched && sustain_engaged)
                    {
                        voice.state = VoiceState::Releasing;
                        voice.release_started_at = Some(block_time);
                        to_release.push(SyntheticNoteOffEvent {
                            slot_id,
                            bus_index,
                            channel,
                            pitch: voice.key.pitch.raw(),
                            note_id: voice.note_id,
                            velocity: 0.0,
                            sample_offset,
                            reason: CleanupReason::PedalRelease,
                        });
                    }
                }
            }
            return Ok(to_release);
        }

        Ok(Vec::new())
    }

    pub fn tick_watchdog(
        &mut self,
        sample_offset: u32,
    ) -> Result<Vec<SyntheticNoteOffEvent>, VoiceTrackingError> {
        self.validate_sample_offset(sample_offset)?;
        let now = self.make_block_time(sample_offset).absolute_sample;

        let mut victims: Vec<(VoiceSlotId, CleanupReason)> = Vec::new();
        for (&slot_id, voice) in &self.voices {
            if let Some(elapsed) = voice.release_elapsed_samples(now)
                && elapsed >= self.config.release_tail_max_samples
            {
                victims.push((slot_id, CleanupReason::ReleaseTailExpired));
                continue;
            }
            if voice.age_samples(now) >= self.config.max_voice_lifetime_samples {
                victims.push((slot_id, CleanupReason::MaxLifetimeExceeded));
            }
        }

        let mut events = Vec::new();
        for (slot_id, reason) in victims {
            if let Some(ev) = self.remove_voice_with_reason(slot_id, reason, sample_offset) {
                self.counters.total_watchdog_reaps += 1;
                events.push(ev);
            }
        }
        Ok(events)
    }

    pub fn flush_for_reason(
        &mut self,
        reason: CleanupReason,
        sample_offset: u32,
    ) -> Result<Vec<SyntheticNoteOffEvent>, VoiceTrackingError> {
        self.validate_sample_offset(sample_offset)?;
        let slot_ids: Vec<VoiceSlotId> = self.voices.keys().copied().collect();
        let mut events = Vec::new();
        for slot_id in slot_ids {
            if let Some(ev) = self.remove_voice_with_reason(slot_id, reason, sample_offset) {
                events.push(ev);
            }
        }
        if reason.clears_pedals() {
            self.channel_pedals.clear();
        }
        Ok(events)
    }

    pub fn flush_channel(
        &mut self,
        bus_index: u16,
        channel: u8,
        reason: CleanupReason,
        sample_offset: u32,
    ) -> Result<Vec<SyntheticNoteOffEvent>, VoiceTrackingError> {
        let ch = ChannelIndex::new(channel)?;
        self.validate_sample_offset(sample_offset)?;
        let slot_ids: Vec<VoiceSlotId> = self
            .voices
            .iter()
            .filter(|(_, v)| v.key.bus_index == bus_index && v.key.channel == ch)
            .map(|(&id, _)| id)
            .collect();
        let mut events = Vec::new();
        for slot_id in slot_ids {
            if let Some(ev) = self.remove_voice_with_reason(slot_id, reason, sample_offset) {
                events.push(ev);
            }
        }
        if reason.clears_pedals() {
            self.channel_pedals.remove(&ChannelKey {
                bus_index,
                channel: ch,
            });
        }
        Ok(events)
    }

    pub fn force_kill_voice(
        &mut self,
        slot_id: VoiceSlotId,
        reason: CleanupReason,
        sample_offset: u32,
    ) -> Result<SyntheticNoteOffEvent, VoiceTrackingError> {
        self.validate_sample_offset(sample_offset)?;
        self.remove_voice_with_reason(slot_id, reason, sample_offset)
            .ok_or(VoiceTrackingError::VoiceNotFound {
                slot_id: slot_id.raw(),
            })
    }

    pub fn voice(&self, slot_id: VoiceSlotId) -> Option<&TrackedVoice> {
        self.voices.get(&slot_id)
    }

    pub fn voice_by_note_id(&self, note_id: VstNoteId) -> Option<&TrackedVoice> {
        let &slot_id = self.note_id_index.get(&note_id)?;
        self.voices.get(&slot_id)
    }

    pub fn active_voices(&self) -> Vec<&TrackedVoice> {
        self.voices.values().collect()
    }

    pub fn cleanup_log(&self) -> &[CleanupAuditEntry] {
        &self.cleanup_log
    }

    pub fn dropped_expressions(&self) -> &[DroppedExpressionRecord] {
        &self.dropped_expressions
    }

    pub fn stats(&self) -> TrackerStats {
        let mut sounding_voices = 0usize;
        let mut sustained_voices = 0usize;
        let mut releasing_voices = 0usize;

        for voice in self.voices.values() {
            match voice.state {
                VoiceState::Active => sounding_voices += 1,
                VoiceState::SustainedByPedal => sustained_voices += 1,
                VoiceState::Releasing => releasing_voices += 1,
                VoiceState::ForceStopped => {}
            }
        }

        let engaged_sustain_channels = self
            .channel_pedals
            .values()
            .filter(|p| p.sustain_engaged)
            .count();
        let engaged_sostenuto_channels = self
            .channel_pedals
            .values()
            .filter(|p| p.sostenuto_engaged)
            .count();

        TrackerStats {
            active_voices: self.voices.len(),
            sounding_voices,
            sustained_voices,
            releasing_voices,
            registered_custom_expressions: self.custom_expressions.len(),
            engaged_sustain_channels,
            engaged_sostenuto_channels,
            current_block_index: self.block_index,
            current_sample_cursor: self.current_sample,
            counters: self.counters,
        }
    }

    pub fn audit(&self) -> VoiceTrackingAuditReport {
        let mut index_inconsistencies = 0usize;
        let mut stale_releasing_voices = 0usize;
        let mut over_lifetime_voices = 0usize;
        let mut findings = Vec::new();
        let mut seen_slots = BTreeSet::new();

        for (&note_id, &slot_id) in &self.note_id_index {
            match self.voices.get(&slot_id) {
                Some(voice) if voice.note_id == note_id => {}
                _ => {
                    index_inconsistencies += 1;
                    findings.push(format!(
                        "NoteId 索引不一致：note_id={} -> slot={}",
                        note_id.raw(),
                        slot_id.raw()
                    ));
                }
            }
        }

        for (&key, slots) in &self.pitch_index {
            for &slot_id in slots {
                match self.voices.get(&slot_id) {
                    Some(voice) if voice.key == key => {
                        seen_slots.insert(slot_id);
                    }
                    _ => {
                        index_inconsistencies += 1;
                        findings.push(format!(
                            "音高索引存在失效槽位：slot={} pitch={}",
                            slot_id.raw(),
                            key.pitch.raw()
                        ));
                    }
                }
            }
        }

        for (&slot_id, voice) in &self.voices {
            if !seen_slots.contains(&slot_id) {
                index_inconsistencies += 1;
                findings.push(format!("声部槽位 {} 缺失音高反向索引", slot_id.raw()));
            }
            if voice.note_id.is_assigned()
                && self.note_id_index.get(&voice.note_id) != Some(&slot_id)
            {
                index_inconsistencies += 1;
                findings.push(format!(
                    "声部槽位 {} 缺失 NoteId 反向索引（note_id={}）",
                    slot_id.raw(),
                    voice.note_id.raw()
                ));
            }
            if let Some(elapsed) = voice.release_elapsed_samples(self.current_sample)
                && elapsed >= self.config.release_tail_max_samples
            {
                stale_releasing_voices += 1;
                findings.push(format!(
                    "声部槽位 {} 释放尾音已超时（{} 采样）",
                    slot_id.raw(),
                    elapsed
                ));
            }
            if voice.age_samples(self.current_sample) >= self.config.max_voice_lifetime_samples {
                over_lifetime_voices += 1;
                findings.push(format!(
                    "声部槽位 {} 存活时长已超限（{} 采样）",
                    slot_id.raw(),
                    voice.age_samples(self.current_sample)
                ));
            }
        }

        let total_expr = self
            .counters
            .total_expressions_routed
            .saturating_add(self.counters.total_expressions_dropped);
        let expression_drop_bps = if total_expr == 0 {
            0
        } else {
            let scaled = self
                .counters
                .total_expressions_dropped
                .saturating_mul(10_000)
                / total_expr;
            scaled.min(10_000) as u32
        };

        if expression_drop_bps > self.config.max_expression_drop_warn_bps {
            findings.push(format!(
                "表达式丢弃率偏高：{} bps（告警阈值 {} bps）",
                expression_drop_bps, self.config.max_expression_drop_warn_bps
            ));
        }

        let severity = if index_inconsistencies > 0 || over_lifetime_voices > 0 {
            AuditSeverity::Critical
        } else if stale_releasing_voices > 0
            || expression_drop_bps > self.config.max_expression_drop_warn_bps
        {
            AuditSeverity::Warning
        } else {
            AuditSeverity::Healthy
        };

        VoiceTrackingAuditReport {
            severity,
            index_inconsistencies,
            stale_releasing_voices,
            over_lifetime_voices,
            expression_drop_bps,
            active_voice_count: self.voices.len(),
            peak_active_voices: self.counters.peak_active_voices,
            findings,
        }
    }

    pub fn export_snapshot(&self) -> TrackerSnapshot {
        let active_slots: Vec<VoiceSlotId> = self.voices.keys().copied().collect();
        let active_note_ids: Vec<VstNoteId> = self.voices.values().map(|v| v.note_id).collect();
        let mut snap = TrackerSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            block_index: self.block_index,
            current_sample: self.current_sample,
            active_slots,
            active_note_ids,
            total_note_ons: self.counters.total_note_ons,
            total_note_offs: self.counters.total_note_offs,
            total_cleanup_note_offs: self.counters.total_cleanup_note_offs,
            total_expressions_routed: self.counters.total_expressions_routed,
            total_expressions_dropped: self.counters.total_expressions_dropped,
            checksum: 0,
        };
        snap.checksum = compute_snapshot_checksum(&snap);
        snap
    }

    pub fn verify_snapshot(&self, snapshot: &TrackerSnapshot) -> Result<(), VoiceTrackingError> {
        if snapshot.schema_version != SNAPSHOT_SCHEMA_VERSION {
            return Err(VoiceTrackingError::SnapshotVersionMismatch {
                expected: SNAPSHOT_SCHEMA_VERSION,
                actual: snapshot.schema_version,
            });
        }
        let expected = compute_snapshot_checksum(snapshot);
        if snapshot.checksum != expected {
            return Err(VoiceTrackingError::SnapshotChecksumMismatch {
                expected,
                actual: snapshot.checksum,
            });
        }
        Ok(())
    }

    fn validate_sample_offset(&self, offset: u32) -> Result<(), VoiceTrackingError> {
        if offset >= self.config.block_size {
            return Err(VoiceTrackingError::InvalidSampleOffset {
                offset,
                block_size: self.config.block_size,
            });
        }
        Ok(())
    }

    fn make_block_time(&mut self, sample_offset: u32) -> BlockTime {
        let absolute_sample = self
            .block_base_sample
            .saturating_add(u64::from(sample_offset));
        if absolute_sample > self.current_sample {
            self.current_sample = absolute_sample;
        }
        BlockTime {
            block_index: self.block_index,
            sample_offset,
            absolute_sample,
        }
    }

    fn allocate_slot_id(&mut self) -> VoiceSlotId {
        let id = VoiceSlotId::new(self.next_slot_id);
        self.next_slot_id = self.next_slot_id.saturating_add(1);
        id
    }

    fn allocate_fresh_note_id(&mut self) -> VstNoteId {
        let mut candidate = self.next_auto_note_id.max(0);
        loop {
            let id = VstNoteId(candidate);
            if !self.note_id_index.contains_key(&id) {
                self.next_auto_note_id = if candidate == i32::MAX {
                    self.config.next_auto_note_id_start.max(0)
                } else {
                    candidate + 1
                };
                return id;
            }
            candidate = if candidate == i32::MAX {
                0
            } else {
                candidate + 1
            };
        }
    }

    fn select_steal_victim(&self) -> Option<VoiceSlotId> {
        match self.config.allocation_policy {
            VoiceAllocationPolicy::RejectWhenFull => None,
            VoiceAllocationPolicy::StealOldest => self
                .voices
                .iter()
                .min_by_key(|(slot, v)| (v.started_at.absolute_sample, **slot))
                .map(|(&slot, _)| slot),
            VoiceAllocationPolicy::StealOldestReleasing => self
                .voices
                .iter()
                .min_by_key(|(slot, v)| {
                    let rank = match v.state {
                        VoiceState::Releasing => 0u8,
                        VoiceState::SustainedByPedal => 1u8,
                        VoiceState::Active => 2u8,
                        VoiceState::ForceStopped => 0u8,
                    };
                    (rank, v.started_at.absolute_sample, **slot)
                })
                .map(|(&slot, _)| slot),
            VoiceAllocationPolicy::StealLowestVelocity => self
                .voices
                .iter()
                .min_by(|(sa, va), (sb, vb)| {
                    va.velocity
                        .total_cmp(&vb.velocity)
                        .then_with(|| {
                            va.started_at
                                .absolute_sample
                                .cmp(&vb.started_at.absolute_sample)
                        })
                        .then_with(|| sa.cmp(&sb))
                })
                .map(|(&slot, _)| slot),
            VoiceAllocationPolicy::StealQuietestPriority => self
                .voices
                .iter()
                .min_by(|(sa, va), (sb, vb)| {
                    va.priority
                        .cmp(&vb.priority)
                        .then_with(|| va.velocity.total_cmp(&vb.velocity))
                        .then_with(|| {
                            va.started_at
                                .absolute_sample
                                .cmp(&vb.started_at.absolute_sample)
                        })
                        .then_with(|| sa.cmp(&sb))
                })
                .map(|(&slot, _)| slot),
        }
    }

    fn find_note_off_targets(&self, note_id: VstNoteId, key: VoiceKey) -> Vec<VoiceSlotId> {
        if note_id.is_assigned()
            && let Some(&slot_id) = self.note_id_index.get(&note_id)
        {
            return vec![slot_id];
        }
        if let Some(slots) = self.pitch_index.get(&key) {
            let candidate = slots
                .iter()
                .copied()
                .filter(|id| {
                    self.voices
                        .get(id)
                        .map(|v| {
                            matches!(v.state, VoiceState::Active | VoiceState::SustainedByPedal)
                        })
                        .unwrap_or(false)
                })
                .next();
            if let Some(slot_id) = candidate {
                return vec![slot_id];
            }
            return slots.first().copied().into_iter().collect();
        }
        Vec::new()
    }

    fn resolve_expression_targets(
        &self,
        bus_index: u16,
        channel: u8,
        pitch: Option<u8>,
        note_id: VstNoteId,
    ) -> Vec<(VoiceSlotId, ExpressionMatchKind)> {
        if note_id.is_assigned() {
            if let Some(&slot_id) = self.note_id_index.get(&note_id)
                && self.is_voice_expression_eligible(slot_id)
            {
                return vec![(slot_id, ExpressionMatchKind::ExactNoteId)];
            }
            return Vec::new();
        }

        if self.config.routing_policy == ExpressionRoutingPolicy::ExactOnly {
            return Vec::new();
        }

        let Some(p) = pitch else {
            return Vec::new();
        };
        let Ok(key) = VoiceKey::new(bus_index, channel, p) else {
            return Vec::new();
        };
        let Some(slots) = self.pitch_index.get(&key) else {
            return Vec::new();
        };

        let eligible: Vec<VoiceSlotId> = slots
            .iter()
            .copied()
            .filter(|&slot_id| self.is_voice_expression_eligible(slot_id))
            .collect();

        if eligible.is_empty() {
            return Vec::new();
        }

        match self.config.routing_policy {
            ExpressionRoutingPolicy::ExactOnly => Vec::new(),
            ExpressionRoutingPolicy::FallbackNewestOnPitch => eligible
                .last()
                .copied()
                .map(|id| vec![(id, ExpressionMatchKind::FallbackNewestPitch)])
                .unwrap_or_default(),
            ExpressionRoutingPolicy::FallbackOldestOnPitch => eligible
                .first()
                .copied()
                .map(|id| vec![(id, ExpressionMatchKind::FallbackOldestPitch)])
                .unwrap_or_default(),
            ExpressionRoutingPolicy::FallbackBroadcastOnPitch => eligible
                .into_iter()
                .map(|id| (id, ExpressionMatchKind::FallbackBroadcastPitch))
                .collect(),
        }
    }

    fn is_voice_expression_eligible(&self, slot_id: VoiceSlotId) -> bool {
        let Some(voice) = self.voices.get(&slot_id) else {
            return false;
        };
        match voice.state {
            VoiceState::Active | VoiceState::SustainedByPedal => true,
            VoiceState::Releasing => self.config.allow_expression_during_release,
            VoiceState::ForceStopped => false,
        }
    }

    fn remove_voice_with_reason(
        &mut self,
        slot_id: VoiceSlotId,
        reason: CleanupReason,
        sample_offset: u32,
    ) -> Option<SyntheticNoteOffEvent> {
        let voice = self.voices.remove(&slot_id)?;
        if voice.note_id.is_assigned() && self.note_id_index.get(&voice.note_id) == Some(&slot_id) {
            self.note_id_index.remove(&voice.note_id);
        }
        if let Some(slots) = self.pitch_index.get_mut(&voice.key) {
            slots.retain(|&id| id != slot_id);
            if slots.is_empty() {
                self.pitch_index.remove(&voice.key);
            }
        }

        let block_time = self.make_block_time(sample_offset);
        self.counters.total_cleanup_note_offs += 1;

        if self.cleanup_log.len() >= MAX_AUDIT_LOG_ENTRIES {
            self.cleanup_log.remove(0);
        }
        self.cleanup_log.push(CleanupAuditEntry {
            block_time,
            slot_id,
            note_id: voice.note_id,
            bus_index: voice.key.bus_index,
            channel: voice.key.channel.raw(),
            pitch: voice.key.pitch.raw(),
            reason,
        });

        Some(SyntheticNoteOffEvent {
            slot_id,
            bus_index: voice.key.bus_index,
            channel: voice.key.channel.raw(),
            pitch: voice.key.pitch.raw(),
            note_id: voice.note_id,
            velocity: 0.0,
            sample_offset,
            reason,
        })
    }

    fn record_dropped_expression(
        &mut self,
        block_time: BlockTime,
        bus_index: u16,
        channel: u8,
        note_id: VstNoteId,
        type_id: NoteExpressionTypeId,
        reason: String,
    ) {
        self.counters.total_expressions_dropped += 1;
        if self.dropped_expressions.len() >= MAX_DROPPED_RECORDS {
            self.dropped_expressions.remove(0);
        }
        self.dropped_expressions.push(DroppedExpressionRecord {
            block_time,
            bus_index,
            channel,
            note_id,
            type_id,
            reason,
        });
    }
}

fn validate_velocity(field: &'static str, value: f32) -> Result<(), VoiceTrackingError> {
    if !value.is_finite() {
        return Err(VoiceTrackingError::InvalidNormalizedValue {
            field,
            detail: "数值必须为有限浮点数".to_string(),
        });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(VoiceTrackingError::InvalidNormalizedValue {
            field,
            detail: format!("数值 {value} 超出 [0.0, 1.0] 范围"),
        });
    }
    Ok(())
}

fn validate_unit_interval(field: &'static str, value: f64) -> Result<(), VoiceTrackingError> {
    if !value.is_finite() {
        return Err(VoiceTrackingError::InvalidNormalizedValue {
            field,
            detail: "数值必须为有限浮点数".to_string(),
        });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(VoiceTrackingError::InvalidNormalizedValue {
            field,
            detail: format!("数值 {value} 超出 [0.0, 1.0] 范围"),
        });
    }
    Ok(())
}

fn validate_tuning(tuning_cents: f32) -> Result<(), VoiceTrackingError> {
    if !tuning_cents.is_finite() {
        return Err(VoiceTrackingError::InvalidTuning {
            detail: "音分微调必须为有限浮点数".to_string(),
        });
    }
    if !(-12_000.0..=12_000.0).contains(&tuning_cents) {
        return Err(VoiceTrackingError::InvalidTuning {
            detail: format!("音分微调 {tuning_cents} 超出 [-12000, 12000] 范围"),
        });
    }
    Ok(())
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_snapshot_checksum(snapshot: &TrackerSnapshot) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update(&mut hash, &snapshot.schema_version.to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.block_index.to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.current_sample.to_le_bytes());
    fnv1a_update(
        &mut hash,
        &(snapshot.active_slots.len() as u64).to_le_bytes(),
    );
    for slot in &snapshot.active_slots {
        fnv1a_update(&mut hash, &slot.raw().to_le_bytes());
    }
    fnv1a_update(
        &mut hash,
        &(snapshot.active_note_ids.len() as u64).to_le_bytes(),
    );
    for nid in &snapshot.active_note_ids {
        fnv1a_update(&mut hash, &nid.raw().to_le_bytes());
    }
    fnv1a_update(&mut hash, &snapshot.total_note_ons.to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.total_note_offs.to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.total_cleanup_note_offs.to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.total_expressions_routed.to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.total_expressions_dropped.to_le_bytes());
    hash
}

#[cfg(test)]
mod tests;
