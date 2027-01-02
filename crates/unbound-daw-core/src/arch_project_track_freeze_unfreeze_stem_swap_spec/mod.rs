use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

fn fnv1a_offset() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a_prime() -> u64 {
    0x0100_0000_01b3
}

fn hash_bytes(state: u64, bytes: &[u8]) -> u64 {
    let mut h = state;
    let prime = fnv1a_prime();
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(prime);
    }
    h
}

fn hash_u64(state: u64, value: u64) -> u64 {
    hash_bytes(state, &value.to_le_bytes())
}

fn hash_u32(state: u64, value: u32) -> u64 {
    hash_bytes(state, &value.to_le_bytes())
}

fn hash_i32(state: u64, value: i32) -> u64 {
    hash_bytes(state, &value.to_le_bytes())
}

fn hash_usize(state: u64, value: usize) -> u64 {
    hash_u64(state, value as u64)
}

fn hash_bool(state: u64, value: bool) -> u64 {
    let byte = if value { 1u8 } else { 0u8 };
    hash_bytes(state, &[byte])
}

fn hash_str(state: u64, value: &str) -> u64 {
    let next = hash_usize(state, value.len());
    hash_bytes(next, value.as_bytes())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeSpecError {
    InvalidConfig {
        field: String,
        detail: String,
    },
    TrackNotFound {
        track_id: u64,
    },
    TrackAlreadyExists {
        track_id: u64,
    },
    StemNotFound {
        stem_id: u64,
    },
    SnapshotNotFound {
        track_id: u64,
    },
    InvalidStateTransition {
        track_id: u64,
        from: String,
        to: String,
    },
    RecordArmedBlocked {
        track_id: u64,
    },
    EmptyTrackRegion {
        track_id: u64,
    },
    InvalidScopeSlot {
        track_id: u64,
        slot_index: usize,
        slot_count: usize,
    },
    PartialFreezeDisabled {
        track_id: u64,
    },
    DuplicatePluginId {
        track_id: u64,
        plugin_id: u64,
    },
    SlotLimitExceeded {
        track_id: u64,
        count: usize,
        limit: usize,
    },
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    TrackKindNotFreezable {
        track_id: u64,
        kind: String,
    },
    ChecksumMismatch {
        target: String,
        expected: u64,
        actual: u64,
    },
    RestoreVerificationFailed {
        track_id: u64,
        mismatches: Vec<String>,
    },
    MissingStemArtifact {
        track_id: u64,
        stem_id: u64,
    },
    InvalidEnvelopeOrder {
        previous_offset: u64,
        current_offset: u64,
    },
    MutedTrackBlocked {
        track_id: u64,
    },
    NoEligiblePlugins {
        track_id: u64,
    },
    ArithmeticOverflow {
        context: String,
    },
}

impl fmt::Display for FreezeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, detail } => {
                write!(f, "配置字段 {field} 非法：{detail}")
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到编号为 {track_id} 的工程轨道")
            }
            Self::TrackAlreadyExists { track_id } => {
                write!(f, "编号为 {track_id} 的工程轨道已存在")
            }
            Self::StemNotFound { stem_id } => {
                write!(f, "未找到编号为 {stem_id} 的冻结分轨产物")
            }
            Self::SnapshotNotFound { track_id } => {
                write!(f, "轨道 {track_id} 不存在可用的冻结快照")
            }
            Self::InvalidStateTransition { track_id, from, to } => {
                write!(f, "轨道 {track_id} 不允许从状态 {from} 切换到 {to}")
            }
            Self::RecordArmedBlocked { track_id } => {
                write!(f, "轨道 {track_id} 处于录音预备状态，禁止直接冻结")
            }
            Self::EmptyTrackRegion { track_id } => {
                write!(f, "轨道 {track_id} 的渲染区间为空，无法执行冻结")
            }
            Self::InvalidScopeSlot {
                track_id,
                slot_index,
                slot_count,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 指定的冻结槽位索引 {slot_index} 超出范围（槽位总数 {slot_count}）"
                )
            }
            Self::PartialFreezeDisabled { track_id } => {
                write!(f, "当前配置禁止对轨道 {track_id} 执行局部槽位冻结")
            }
            Self::DuplicatePluginId {
                track_id,
                plugin_id,
            } => {
                write!(f, "轨道 {track_id} 中存在重复的插件编号 {plugin_id}")
            }
            Self::SlotLimitExceeded {
                track_id,
                count,
                limit,
            } => {
                write!(f, "轨道 {track_id} 的插件槽位数量 {count} 超过上限 {limit}")
            }
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(f, "不支持的工程采样率：{sample_rate_hz} 赫兹")
            }
            Self::TrackKindNotFreezable { track_id, kind } => {
                write!(f, "轨道 {track_id} 的类型 {kind} 不支持冻结操作")
            }
            Self::ChecksumMismatch {
                target,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "{target} 校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::RestoreVerificationFailed {
                track_id,
                mismatches,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 插件状态恢复校验失败（共 {} 项不一致）：{}",
                    mismatches.len(),
                    mismatches.join("；")
                )
            }
            Self::MissingStemArtifact { track_id, stem_id } => {
                write!(f, "轨道 {track_id} 关联的冻结分轨 {stem_id} 已缺失")
            }
            Self::InvalidEnvelopeOrder {
                previous_offset,
                current_offset,
            } => {
                write!(
                    f,
                    "尾音包络采样偏移未按升序排列：前一项 {previous_offset}，当前项 {current_offset}"
                )
            }
            Self::MutedTrackBlocked { track_id } => {
                write!(f, "轨道 {track_id} 当前处于静音状态，配置禁止冻结静音轨")
            }
            Self::NoEligiblePlugins { track_id } => {
                write!(f, "轨道 {track_id} 在指定范围内没有可冻结的插件槽位")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "计算发生整数溢出：{context}")
            }
        }
    }
}

impl Error for FreezeSpecError {}

pub type FreezeSpecResult<T> = Result<T, FreezeSpecError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PluginId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct StemId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SendId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackSourceHash(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackKind {
    Audio,
    Instrument,
    Midi,
    Bus,
    Vca,
    Folder,
}

impl TrackKind {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Instrument => "乐器轨",
            Self::Midi => "MIDI轨",
            Self::Bus => "总线轨",
            Self::Vca => "VCA编组轨",
            Self::Folder => "文件夹轨",
        }
    }

    pub fn is_freezable(&self) -> bool {
        match self {
            Self::Audio | Self::Instrument | Self::Midi | Self::Bus => true,
            Self::Vca | Self::Folder => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FreezeScope {
    UpToSlot(usize),
    FullInsertChain,
    PreFaderWithInstrument,
    PostFaderStem,
}

impl FreezeScope {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::UpToSlot(_) => "指定槽位及之前",
            Self::FullInsertChain => "全部插入效果链",
            Self::PreFaderWithInstrument => "推子前含乐器与插入链",
            Self::PostFaderStem => "推子后完整分轨",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::UpToSlot(_) => 1,
            Self::FullInsertChain => 2,
            Self::PreFaderWithInstrument => 3,
            Self::PostFaderStem => 4,
        }
    }

    fn extra_index(&self) -> u64 {
        match self {
            Self::UpToSlot(idx) => *idx as u64,
            Self::FullInsertChain | Self::PreFaderWithInstrument | Self::PostFaderStem => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FreezeState {
    Live,
    Freezing,
    Frozen,
    Unfreezing,
    DirtySourceModified,
    MissingStem,
    Faulted,
}

impl FreezeState {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::Live => "实时运算",
            Self::Freezing => "冻结中",
            Self::Frozen => "已冻结",
            Self::Unfreezing => "解冻中",
            Self::DirtySourceModified => "源已变更待重冻",
            Self::MissingStem => "分轨缺失",
            Self::Faulted => "异常锁定",
        }
    }

    pub fn is_frozen_like(&self) -> bool {
        match self {
            Self::Frozen | Self::DirtySourceModified | Self::MissingStem => true,
            Self::Live | Self::Freezing | Self::Unfreezing | Self::Faulted => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginSlotKind {
    Instrument,
    InsertEffect,
    MidiEffect,
    SidechainProcessor,
    MeteringOnly,
}

impl PluginSlotKind {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::Instrument => "虚拟乐器",
            Self::InsertEffect => "插入效果器",
            Self::MidiEffect => "MIDI效果器",
            Self::SidechainProcessor => "侧链处理器",
            Self::MeteringOnly => "纯计量表头",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Instrument => 1,
            Self::InsertEffect => 2,
            Self::MidiEffect => 3,
            Self::SidechainProcessor => 4,
            Self::MeteringOnly => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginSuspendMode {
    Active,
    Bypassed,
    SuspendedKeepState,
    UnloadedWithSnapshot,
    SkippedByScope,
}

impl PluginSuspendMode {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::Active => "活跃运行",
            Self::Bypassed => "旁通",
            Self::SuspendedKeepState => "挂起并保留状态",
            Self::UnloadedWithSnapshot => "卸载并保留快照",
            Self::SkippedByScope => "范围外保持实时",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Active => 1,
            Self::Bypassed => 2,
            Self::SuspendedKeepState => 3,
            Self::UnloadedWithSnapshot => 4,
            Self::SkippedByScope => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BitDepthFormat {
    Pcm16,
    Pcm24,
    Float32,
    Float64,
}

impl BitDepthFormat {
    pub fn bytes_per_sample(&self) -> u64 {
        match self {
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
            Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }

    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::Pcm16 => "16位整数PCM",
            Self::Pcm24 => "24位整数PCM",
            Self::Float32 => "32位浮点",
            Self::Float64 => "64位浮点",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Pcm16 => 1,
            Self::Pcm24 => 2,
            Self::Float32 => 3,
            Self::Float64 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Quad,
    Surround51,
    Surround71,
}

impl ChannelLayout {
    pub fn channel_count(&self) -> u64 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
        }
    }

    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Quad => "四声道",
            Self::Surround51 => "5.1环绕声",
            Self::Surround71 => "7.1环绕声",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Quad => 3,
            Self::Surround51 => 4,
            Self::Surround71 => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailTrimPolicy {
    KeepFullDeclaredTail,
    EnergyThresholdTrim,
    FixedExtraTail,
    HardCutAtRegionEnd,
    HybridThresholdWithGuard,
}

impl TailTrimPolicy {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::KeepFullDeclaredTail => "保留插件声明全尾音",
            Self::EnergyThresholdTrim => "按能量阈值裁剪尾音",
            Self::FixedExtraTail => "固定附加尾音长度",
            Self::HardCutAtRegionEnd => "区间结尾硬裁剪",
            Self::HybridThresholdWithGuard => "阈值裁剪加安全余量",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::KeepFullDeclaredTail => 1,
            Self::EnergyThresholdTrim => 2,
            Self::FixedExtraTail => 3,
            Self::HardCutAtRegionEnd => 4,
            Self::HybridThresholdWithGuard => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemSwapDirection {
    LiveToFrozen,
    FrozenToLive,
    RefreshStemInPlace,
}

impl StemSwapDirection {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::LiveToFrozen => "实时链替换为冻结分轨",
            Self::FrozenToLive => "冻结分轨恢复为实时链",
            Self::RefreshStemInPlace => "原地刷新冻结分轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnfreezeMode {
    RestoreExactSnapshot,
    RestoreBypassedForReview,
    KeepRenderedClipsAndUnfreeze,
    DiscardModifiedStem,
}

impl UnfreezeMode {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::RestoreExactSnapshot => "按冻结前快照精确恢复",
            Self::RestoreBypassedForReview => "恢复后全部旁通供核查",
            Self::KeepRenderedClipsAndUnfreeze => "保留分轨片段并解冻",
            Self::DiscardModifiedStem => "丢弃失效分轨并恢复",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeCurveShape {
    Linear,
    EqualPower,
    ExponentialOut,
    CosineSCurve,
}

impl FadeCurveShape {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::Linear => "线性淡出",
            Self::EqualPower => "等功率淡出",
            Self::ExponentialOut => "指数淡出",
            Self::CosineSCurve => "余弦S型淡出",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::Linear => 1,
            Self::EqualPower => 2,
            Self::ExponentialOut => 3,
            Self::CosineSCurve => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

impl AuditSeverity {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginParameterSnapshot {
    pub param_id: u32,
    pub normalized_bps: u32,
    pub display_value: String,
}

impl PluginParameterSnapshot {
    fn mix_hash(&self, state: u64) -> u64 {
        let mut h = hash_u32(state, self.param_id);
        h = hash_u32(h, self.normalized_bps);
        hash_str(h, &self.display_value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSlotState {
    pub plugin_id: PluginId,
    pub slot_index: usize,
    pub name: String,
    pub kind: PluginSlotKind,
    pub vendor_code: String,
    pub preset_hash: u64,
    pub enabled: bool,
    pub bypassed: bool,
    pub suspend_mode: PluginSuspendMode,
    pub latency_samples: u64,
    pub declared_tail_samples: u64,
    pub estimated_cpu_bps: u32,
    pub parameters: BTreeMap<u32, PluginParameterSnapshot>,
    pub state_blob_hash: u64,
    pub requires_offline_render: bool,
    pub has_sidechain_input: bool,
}

impl PluginSlotState {
    pub fn compute_state_fingerprint(&self) -> u64 {
        let mut h = fnv1a_offset();
        h = hash_u64(h, self.plugin_id.0);
        h = hash_usize(h, self.slot_index);
        h = hash_str(h, &self.name);
        h = hash_bytes(h, &[self.kind.tag_byte()]);
        h = hash_str(h, &self.vendor_code);
        h = hash_u64(h, self.preset_hash);
        h = hash_u64(h, self.latency_samples);
        h = hash_u64(h, self.declared_tail_samples);
        h = hash_u32(h, self.estimated_cpu_bps);
        h = hash_u64(h, self.state_blob_hash);
        h = hash_bool(h, self.requires_offline_render);
        h = hash_bool(h, self.has_sidechain_input);
        h = hash_usize(h, self.parameters.len());
        for param in self.parameters.values() {
            h = param.mix_hash(h);
        }
        h
    }

    pub fn is_metering_only(&self) -> bool {
        match self.kind {
            PluginSlotKind::MeteringOnly => true,
            PluginSlotKind::Instrument
            | PluginSlotKind::InsertEffect
            | PluginSlotKind::MidiEffect
            | PluginSlotKind::SidechainProcessor => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSuspendRecord {
    pub plugin_id: PluginId,
    pub slot_index: usize,
    pub previous_enabled: bool,
    pub previous_bypassed: bool,
    pub previous_suspend_mode: PluginSuspendMode,
    pub applied_suspend_mode: PluginSuspendMode,
    pub state_blob_hash: u64,
    pub parameter_count: usize,
    pub saved_latency_samples: u64,
    pub saved_cpu_bps: u32,
    pub fingerprint: u64,
}

impl PluginSuspendRecord {
    fn mix_hash(&self, state: u64) -> u64 {
        let mut h = hash_u64(state, self.plugin_id.0);
        h = hash_usize(h, self.slot_index);
        h = hash_bool(h, self.previous_enabled);
        h = hash_bool(h, self.previous_bypassed);
        h = hash_bytes(h, &[self.previous_suspend_mode.tag_byte()]);
        h = hash_bytes(h, &[self.applied_suspend_mode.tag_byte()]);
        h = hash_u64(h, self.state_blob_hash);
        h = hash_usize(h, self.parameter_count);
        h = hash_u64(h, self.saved_latency_samples);
        h = hash_u32(h, self.saved_cpu_bps);
        hash_u64(h, self.fingerprint)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRestoreVerification {
    pub plugin_id: PluginId,
    pub slot_index: usize,
    pub state_matched: bool,
    pub enabled_matched: bool,
    pub bypassed_matched: bool,
    pub suspend_mode_matched: bool,
    pub param_count_matched: bool,
    pub latency_matched: bool,
    pub detail_zh: String,
}

impl PluginRestoreVerification {
    pub fn is_ok(&self) -> bool {
        self.state_matched
            && self.enabled_matched
            && self.bypassed_matched
            && self.suspend_mode_matched
            && self.param_count_matched
            && self.latency_matched
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendRouteState {
    pub send_id: SendId,
    pub target_bus: TrackId,
    pub pre_fader: bool,
    pub gain_db_milli: i32,
    pub muted: bool,
    pub preserved_during_freeze: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationLaneRef {
    pub lane_id: u64,
    pub target_param_key: String,
    pub point_count: usize,
    pub is_volume_or_pan: bool,
    pub locked_by_freeze: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnvelopeFrame {
    pub sample_offset: u64,
    pub peak_abs_permille: u32,
    pub rms_dbfs_milli: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailTrimConfig {
    pub policy: TailTrimPolicy,
    pub threshold_dbfs_milli: i32,
    pub min_silence_hold_samples: u64,
    pub fixed_extra_tail_samples: u64,
    pub guard_padding_samples: u64,
    pub max_tail_samples: u64,
    pub fade_out_samples: u64,
    pub fade_curve: FadeCurveShape,
    pub align_to_block_samples: u64,
}

impl TailTrimConfig {
    pub fn default_studio(sample_rate_hz: u32) -> Self {
        let sr = u64::from(sample_rate_hz);
        Self {
            policy: TailTrimPolicy::HybridThresholdWithGuard,
            threshold_dbfs_milli: -72_000,
            min_silence_hold_samples: sr / 10,
            fixed_extra_tail_samples: sr * 2,
            guard_padding_samples: sr / 20,
            max_tail_samples: sr * 12,
            fade_out_samples: sr / 50,
            fade_curve: FadeCurveShape::CosineSCurve,
            align_to_block_samples: 512,
        }
    }

    pub fn validate(&self) -> FreezeSpecResult<()> {
        if self.threshold_dbfs_milli > 0 || self.threshold_dbfs_milli < -144_000 {
            return Err(FreezeSpecError::InvalidConfig {
                field: String::from("threshold_dbfs_milli"),
                detail: String::from("尾音能量阈值必须位于 -144000 至 0 毫分贝之间"),
            });
        }
        if self.align_to_block_samples > 65_536 {
            return Err(FreezeSpecError::InvalidConfig {
                field: String::from("align_to_block_samples"),
                detail: String::from("块对齐采样数不能超过 65536"),
            });
        }
        if self.fade_out_samples > self.max_tail_samples && self.max_tail_samples > 0 {
            return Err(FreezeSpecError::InvalidConfig {
                field: String::from("fade_out_samples"),
                detail: String::from("淡出长度不能超过最大允许尾音长度"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailTrimPlan {
    pub policy: TailTrimPolicy,
    pub region_end_sample: u64,
    pub declared_tail_samples: u64,
    pub below_threshold_at_sample: Option<u64>,
    pub recommended_tail_samples: u64,
    pub final_end_sample: u64,
    pub trimmed_samples: u64,
    pub applied_fade_samples: u64,
    pub fade_curve: FadeCurveShape,
    pub hit_max_cap: bool,
    pub aligned_to_block: bool,
    pub reason_zh: String,
}

impl TailTrimPlan {
    fn mix_hash(&self, state: u64) -> u64 {
        let mut h = hash_bytes(state, &[self.policy.tag_byte()]);
        h = hash_u64(h, self.region_end_sample);
        h = hash_u64(h, self.declared_tail_samples);
        h = hash_u64(h, self.recommended_tail_samples);
        h = hash_u64(h, self.final_end_sample);
        h = hash_u64(h, self.trimmed_samples);
        h = hash_u64(h, self.applied_fade_samples);
        h = hash_bytes(h, &[self.fade_curve.tag_byte()]);
        h = hash_bool(h, self.hit_max_cap);
        hash_bool(h, self.aligned_to_block)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioStemArtifact {
    pub stem_id: StemId,
    pub track_id: TrackId,
    pub file_key: String,
    pub sample_rate_hz: u32,
    pub bit_depth: BitDepthFormat,
    pub channel_layout: ChannelLayout,
    pub source_start_sample: u64,
    pub source_end_sample: u64,
    pub rendered_end_sample: u64,
    pub tail_samples_included: u64,
    pub trimmed_tail_samples: u64,
    pub fade_out_samples: u64,
    pub fade_curve: FadeCurveShape,
    pub peak_dbfs_milli: i32,
    pub rms_tail_dbfs_milli: i32,
    pub source_fingerprint: TrackSourceHash,
    pub bytes_estimated: u64,
    pub checksum_fnv1a64: u64,
}

impl AudioStemArtifact {
    pub fn compute_checksum(&self) -> u64 {
        let mut h = fnv1a_offset();
        h = hash_u64(h, self.stem_id.0);
        h = hash_u64(h, self.track_id.0);
        h = hash_str(h, &self.file_key);
        h = hash_u32(h, self.sample_rate_hz);
        h = hash_bytes(h, &[self.bit_depth.tag_byte()]);
        h = hash_bytes(h, &[self.channel_layout.tag_byte()]);
        h = hash_u64(h, self.source_start_sample);
        h = hash_u64(h, self.source_end_sample);
        h = hash_u64(h, self.rendered_end_sample);
        h = hash_u64(h, self.tail_samples_included);
        h = hash_u64(h, self.trimmed_tail_samples);
        h = hash_u64(h, self.fade_out_samples);
        h = hash_bytes(h, &[self.fade_curve.tag_byte()]);
        h = hash_i32(h, self.peak_dbfs_milli);
        h = hash_i32(h, self.rms_tail_dbfs_milli);
        h = hash_u64(h, self.source_fingerprint.0);
        hash_u64(h, self.bytes_estimated)
    }

    pub fn verify_checksum(&self) -> FreezeSpecResult<()> {
        let actual = self.compute_checksum();
        if actual != self.checksum_fnv1a64 {
            return Err(FreezeSpecError::ChecksumMismatch {
                target: format!("冻结分轨 {}", self.stem_id.0),
                expected: self.checksum_fnv1a64,
                actual,
            });
        }
        Ok(())
    }

    pub fn total_rendered_samples(&self) -> u64 {
        self.rendered_end_sample
            .saturating_sub(self.source_start_sample)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackLiveState {
    pub track_id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub sample_rate_hz: u32,
    pub channel_layout: ChannelLayout,
    pub region_start_sample: u64,
    pub region_end_sample: u64,
    pub gain_db_milli: i32,
    pub pan_permille: i32,
    pub muted: bool,
    pub soloed: bool,
    pub record_armed: bool,
    pub input_monitoring: bool,
    pub plugins: BTreeMap<usize, PluginSlotState>,
    pub sends: BTreeMap<SendId, SendRouteState>,
    pub automation_lanes: BTreeMap<u64, AutomationLaneRef>,
    pub source_hash: TrackSourceHash,
    pub freeze_state: FreezeState,
    pub active_stem_id: Option<StemId>,
    pub last_freeze_revision: u64,
}

impl TrackLiveState {
    pub fn total_latency_samples(&self) -> u64 {
        let mut total = 0u64;
        for plugin in self.plugins.values() {
            if plugin.enabled && !plugin.bypassed {
                match plugin.suspend_mode {
                    PluginSuspendMode::Active | PluginSuspendMode::SkippedByScope => {
                        total = total.saturating_add(plugin.latency_samples);
                    }
                    PluginSuspendMode::Bypassed
                    | PluginSuspendMode::SuspendedKeepState
                    | PluginSuspendMode::UnloadedWithSnapshot => {}
                }
            }
        }
        total
    }

    pub fn active_cpu_bps(&self) -> u32 {
        let mut total = 0u32;
        for plugin in self.plugins.values() {
            if plugin.enabled && !plugin.bypassed {
                match plugin.suspend_mode {
                    PluginSuspendMode::Active | PluginSuspendMode::SkippedByScope => {
                        total = total.saturating_add(plugin.estimated_cpu_bps);
                    }
                    PluginSuspendMode::Bypassed
                    | PluginSuspendMode::SuspendedKeepState
                    | PluginSuspendMode::UnloadedWithSnapshot => {}
                }
            }
        }
        total
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeSnapshot {
    pub revision: u64,
    pub track_id: TrackId,
    pub scope: FreezeScope,
    pub source_hash: TrackSourceHash,
    pub active_stem_id: StemId,
    pub plugin_records: BTreeMap<usize, PluginSuspendRecord>,
    pub frozen_slot_indices: BTreeSet<usize>,
    pub live_slot_indices: BTreeSet<usize>,
    pub disabled_automation_lanes: BTreeSet<u64>,
    pub bypassed_sends: BTreeSet<SendId>,
    pub original_latency_samples: u64,
    pub replaced_latency_samples: u64,
    pub original_cpu_bps: u32,
    pub replaced_cpu_bps: u32,
    pub tail_plan: TailTrimPlan,
    pub snapshot_checksum: u64,
}

impl FreezeSnapshot {
    pub fn compute_checksum(&self) -> u64 {
        let mut h = fnv1a_offset();
        h = hash_u64(h, self.revision);
        h = hash_u64(h, self.track_id.0);
        h = hash_bytes(h, &[self.scope.tag_byte()]);
        h = hash_u64(h, self.scope.extra_index());
        h = hash_u64(h, self.source_hash.0);
        h = hash_u64(h, self.active_stem_id.0);
        h = hash_usize(h, self.plugin_records.len());
        for record in self.plugin_records.values() {
            h = record.mix_hash(h);
        }
        for idx in &self.frozen_slot_indices {
            h = hash_usize(h, *idx);
        }
        for idx in &self.live_slot_indices {
            h = hash_usize(h, *idx);
        }
        for lane_id in &self.disabled_automation_lanes {
            h = hash_u64(h, *lane_id);
        }
        for send_id in &self.bypassed_sends {
            h = hash_u64(h, send_id.0);
        }
        h = hash_u64(h, self.original_latency_samples);
        h = hash_u64(h, self.replaced_latency_samples);
        h = hash_u32(h, self.original_cpu_bps);
        h = hash_u32(h, self.replaced_cpu_bps);
        self.tail_plan.mix_hash(h)
    }

    pub fn verify_checksum(&self) -> FreezeSpecResult<()> {
        let actual = self.compute_checksum();
        if actual != self.snapshot_checksum {
            return Err(FreezeSpecError::ChecksumMismatch {
                target: format!("轨道 {} 冻结快照", self.track_id.0),
                expected: self.snapshot_checksum,
                actual,
            });
        }
        Ok(())
    }

    pub fn cpu_saved_bps(&self) -> u32 {
        self.original_cpu_bps.saturating_sub(self.replaced_cpu_bps)
    }

    pub fn latency_delta_samples(&self) -> i64 {
        let orig = self.original_latency_samples as i128;
        let repl = self.replaced_latency_samples as i128;
        let diff = repl.saturating_sub(orig);
        diff.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemSwapOperation {
    pub operation_seq: u64,
    pub track_id: TrackId,
    pub direction: StemSwapDirection,
    pub stem_id: StemId,
    pub previous_state: FreezeState,
    pub next_state: FreezeState,
    pub latency_before_samples: u64,
    pub latency_after_samples: u64,
    pub cpu_saved_bps: u32,
    pub plugin_verifications: Vec<PluginRestoreVerification>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeEngineConfig {
    pub supported_sample_rates_hz: BTreeSet<u32>,
    pub max_plugins_per_track: usize,
    pub bit_depth: BitDepthFormat,
    pub default_tail_config: TailTrimConfig,
    pub allow_freeze_muted_tracks: bool,
    pub allow_freeze_record_armed: bool,
    pub auto_disarm_on_freeze: bool,
    pub unload_plugins_instead_of_suspend: bool,
    pub keep_metering_plugins_live: bool,
    pub allow_partial_slot_freeze: bool,
    pub verify_stem_checksum_on_unfreeze: bool,
    pub verify_snapshot_checksum_on_unfreeze: bool,
}

impl FreezeEngineConfig {
    pub fn default_config() -> Self {
        let mut rates = BTreeSet::new();
        rates.insert(44_100);
        rates.insert(48_000);
        rates.insert(88_200);
        rates.insert(96_000);
        rates.insert(176_400);
        rates.insert(192_000);
        Self {
            supported_sample_rates_hz: rates,
            max_plugins_per_track: 64,
            bit_depth: BitDepthFormat::Float32,
            default_tail_config: TailTrimConfig::default_studio(48_000),
            allow_freeze_muted_tracks: true,
            allow_freeze_record_armed: false,
            auto_disarm_on_freeze: false,
            unload_plugins_instead_of_suspend: false,
            keep_metering_plugins_live: true,
            allow_partial_slot_freeze: true,
            verify_stem_checksum_on_unfreeze: true,
            verify_snapshot_checksum_on_unfreeze: true,
        }
    }

    pub fn validate(&self) -> FreezeSpecResult<()> {
        if self.supported_sample_rates_hz.is_empty() {
            return Err(FreezeSpecError::InvalidConfig {
                field: String::from("supported_sample_rates_hz"),
                detail: String::from("支持采样率集合不能为空"),
            });
        }
        if self.max_plugins_per_track == 0 {
            return Err(FreezeSpecError::InvalidConfig {
                field: String::from("max_plugins_per_track"),
                detail: String::from("单轨最大插件槽位数量必须大于零"),
            });
        }
        self.default_tail_config.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub track_id: Option<TrackId>,
    pub code: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFreezeAuditEntry {
    pub track_id: TrackId,
    pub track_name: String,
    pub state: FreezeState,
    pub plugin_count: usize,
    pub suspended_or_unloaded_count: usize,
    pub active_stem_id: Option<StemId>,
    pub latency_samples: u64,
    pub active_cpu_bps: u32,
    pub saved_cpu_bps: u32,
    pub stem_bytes_estimated: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeAuditReport {
    pub spec_id: String,
    pub total_tracks: usize,
    pub live_tracks: usize,
    pub frozen_tracks: usize,
    pub dirty_tracks: usize,
    pub missing_stem_tracks: usize,
    pub total_cpu_saved_bps: u32,
    pub total_stem_bytes_estimated: u64,
    pub entries: BTreeMap<TrackId, TrackFreezeAuditEntry>,
    pub findings: Vec<AuditFinding>,
    pub report_checksum: u64,
}

pub fn compute_tail_trim_plan(
    region_end_sample: u64,
    declared_tail_samples: u64,
    envelope_frames: &[EnvelopeFrame],
    config: &TailTrimConfig,
) -> FreezeSpecResult<TailTrimPlan> {
    config.validate()?;
    let mut prev_offset = 0u64;
    let mut has_prev = false;
    for frame in envelope_frames {
        if has_prev && frame.sample_offset < prev_offset {
            return Err(FreezeSpecError::InvalidEnvelopeOrder {
                previous_offset: prev_offset,
                current_offset: frame.sample_offset,
            });
        }
        prev_offset = frame.sample_offset;
        has_prev = true;
    }

    let below_threshold_at_sample = detect_silence_start(
        envelope_frames,
        config.threshold_dbfs_milli,
        config.min_silence_hold_samples,
    );

    let (raw_tail, reason_zh) = match config.policy {
        TailTrimPolicy::KeepFullDeclaredTail => (
            declared_tail_samples,
            String::from("保留插件声明的完整尾音时长"),
        ),
        TailTrimPolicy::HardCutAtRegionEnd => {
            (0u64, String::from("按策略在渲染区间结尾硬裁剪尾音"))
        }
        TailTrimPolicy::FixedExtraTail => (
            config.fixed_extra_tail_samples,
            String::from("按固定附加尾音长度扩展渲染结尾"),
        ),
        TailTrimPolicy::EnergyThresholdTrim => match below_threshold_at_sample {
            Some(offset) => (offset, String::from("检测到尾音持续低于阈值并执行裁剪")),
            None => (
                declared_tail_samples,
                String::from("未检测到持续静音区，回退为插件声明尾音"),
            ),
        },
        TailTrimPolicy::HybridThresholdWithGuard => match below_threshold_at_sample {
            Some(offset) => (
                offset.saturating_add(config.guard_padding_samples),
                String::from("检测到静音阈值点并附加安全保护余量"),
            ),
            None => (
                declared_tail_samples.max(config.fixed_extra_tail_samples),
                String::from("未检测到静音阈值点，保留声明与默认尾音中的较长值"),
            ),
        },
    };

    let mut hit_max_cap = false;
    let capped_tail = if config.max_tail_samples > 0 && raw_tail > config.max_tail_samples {
        hit_max_cap = true;
        config.max_tail_samples
    } else {
        raw_tail
    };

    let mut aligned_to_block = false;
    let final_tail = if config.align_to_block_samples > 0 && capped_tail > 0 {
        let block = config.align_to_block_samples;
        let rem = capped_tail % block;
        if rem == 0 {
            capped_tail
        } else {
            let candidate = capped_tail.saturating_add(block - rem);
            aligned_to_block = true;
            if config.max_tail_samples > 0 && candidate > config.max_tail_samples {
                hit_max_cap = true;
                config.max_tail_samples
            } else {
                candidate
            }
        }
    } else {
        capped_tail
    };

    let final_end_sample = region_end_sample.checked_add(final_tail).ok_or_else(|| {
        FreezeSpecError::ArithmeticOverflow {
            context: String::from("计算尾音裁剪后最终结束采样位置"),
        }
    })?;

    let trimmed_samples = declared_tail_samples.saturating_sub(final_tail);
    let applied_fade_samples = config.fade_out_samples.min(final_tail);

    Ok(TailTrimPlan {
        policy: config.policy,
        region_end_sample,
        declared_tail_samples,
        below_threshold_at_sample,
        recommended_tail_samples: final_tail,
        final_end_sample,
        trimmed_samples,
        applied_fade_samples,
        fade_curve: config.fade_curve,
        hit_max_cap,
        aligned_to_block,
        reason_zh,
    })
}

fn detect_silence_start(
    envelope_frames: &[EnvelopeFrame],
    threshold_dbfs_milli: i32,
    min_silence_hold_samples: u64,
) -> Option<u64> {
    let mut candidate_start: Option<u64> = None;
    for frame in envelope_frames {
        if frame.rms_dbfs_milli <= threshold_dbfs_milli {
            match candidate_start {
                None => {
                    candidate_start = Some(frame.sample_offset);
                    if min_silence_hold_samples == 0 {
                        return Some(frame.sample_offset);
                    }
                }
                Some(start) => {
                    if frame.sample_offset.saturating_sub(start) >= min_silence_hold_samples {
                        return Some(start);
                    }
                }
            }
        } else {
            candidate_start = None;
        }
    }
    None
}

fn estimate_stem_bytes(
    total_samples: u64,
    bit_depth: BitDepthFormat,
    channel_layout: ChannelLayout,
) -> FreezeSpecResult<u64> {
    let frame_bytes = bit_depth
        .bytes_per_sample()
        .checked_mul(channel_layout.channel_count())
        .ok_or_else(|| FreezeSpecError::ArithmeticOverflow {
            context: String::from("计算每帧音频字节数"),
        })?;
    total_samples
        .checked_mul(frame_bytes)
        .ok_or_else(|| FreezeSpecError::ArithmeticOverflow {
            context: String::from("计算冻结分轨总字节数"),
        })
}

fn should_freeze_slot(
    slot: &PluginSlotState,
    scope: FreezeScope,
    keep_metering_live: bool,
) -> bool {
    if keep_metering_live && slot.is_metering_only() {
        return false;
    }
    match scope {
        FreezeScope::UpToSlot(max_index) => slot.slot_index <= max_index,
        FreezeScope::FullInsertChain => true,
        FreezeScope::PreFaderWithInstrument => true,
        FreezeScope::PostFaderStem => true,
    }
}

#[derive(Debug, Clone)]
pub struct TrackFreezeCoordinator {
    config: FreezeEngineConfig,
    tracks: BTreeMap<TrackId, TrackLiveState>,
    snapshots: BTreeMap<TrackId, FreezeSnapshot>,
    stems: BTreeMap<StemId, AudioStemArtifact>,
    operations: Vec<StemSwapOperation>,
    next_stem_seq: u64,
    next_op_seq: u64,
}

impl TrackFreezeCoordinator {
    pub fn new(config: FreezeEngineConfig) -> FreezeSpecResult<Self> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            stems: BTreeMap::new(),
            operations: Vec::new(),
            next_stem_seq: 1,
            next_op_seq: 1,
        })
    }

    pub fn config(&self) -> &FreezeEngineConfig {
        &self.config
    }

    pub fn track(&self, track_id: TrackId) -> FreezeSpecResult<&TrackLiveState> {
        match self.tracks.get(&track_id) {
            Some(track) => Ok(track),
            None => Err(FreezeSpecError::TrackNotFound {
                track_id: track_id.0,
            }),
        }
    }

    pub fn snapshot(&self, track_id: TrackId) -> FreezeSpecResult<&FreezeSnapshot> {
        match self.snapshots.get(&track_id) {
            Some(snap) => Ok(snap),
            None => Err(FreezeSpecError::SnapshotNotFound {
                track_id: track_id.0,
            }),
        }
    }

    pub fn stem(&self, stem_id: StemId) -> FreezeSpecResult<&AudioStemArtifact> {
        match self.stems.get(&stem_id) {
            Some(stem) => Ok(stem),
            None => Err(FreezeSpecError::StemNotFound { stem_id: stem_id.0 }),
        }
    }

    pub fn operations(&self) -> &[StemSwapOperation] {
        &self.operations
    }

    pub fn register_track(&mut self, track: TrackLiveState) -> FreezeSpecResult<()> {
        if self.tracks.contains_key(&track.track_id) {
            return Err(FreezeSpecError::TrackAlreadyExists {
                track_id: track.track_id.0,
            });
        }
        if !self
            .config
            .supported_sample_rates_hz
            .contains(&track.sample_rate_hz)
        {
            return Err(FreezeSpecError::UnsupportedSampleRate {
                sample_rate_hz: track.sample_rate_hz,
            });
        }
        if track.plugins.len() > self.config.max_plugins_per_track {
            return Err(FreezeSpecError::SlotLimitExceeded {
                track_id: track.track_id.0,
                count: track.plugins.len(),
                limit: self.config.max_plugins_per_track,
            });
        }
        let mut seen_ids = BTreeSet::new();
        for plugin in track.plugins.values() {
            if !seen_ids.insert(plugin.plugin_id) {
                return Err(FreezeSpecError::DuplicatePluginId {
                    track_id: track.track_id.0,
                    plugin_id: plugin.plugin_id.0,
                });
            }
        }
        self.tracks.insert(track.track_id, track);
        Ok(())
    }

    pub fn freeze_track(
        &mut self,
        track_id: TrackId,
        scope: FreezeScope,
        envelope_frames: &[EnvelopeFrame],
        tail_override: Option<&TailTrimConfig>,
        peak_dbfs_milli: i32,
        rms_tail_dbfs_milli: i32,
    ) -> FreezeSpecResult<StemSwapOperation> {
        let track_snapshot = match self.tracks.get(&track_id) {
            Some(t) => t.clone(),
            None => {
                return Err(FreezeSpecError::TrackNotFound {
                    track_id: track_id.0,
                });
            }
        };

        if !track_snapshot.kind.is_freezable() {
            return Err(FreezeSpecError::TrackKindNotFreezable {
                track_id: track_id.0,
                kind: String::from(track_snapshot.kind.as_zh()),
            });
        }
        if track_snapshot.freeze_state != FreezeState::Live {
            return Err(FreezeSpecError::InvalidStateTransition {
                track_id: track_id.0,
                from: String::from(track_snapshot.freeze_state.as_zh()),
                to: String::from(FreezeState::Frozen.as_zh()),
            });
        }
        if track_snapshot.region_end_sample <= track_snapshot.region_start_sample {
            return Err(FreezeSpecError::EmptyTrackRegion {
                track_id: track_id.0,
            });
        }
        if track_snapshot.muted && !self.config.allow_freeze_muted_tracks {
            return Err(FreezeSpecError::MutedTrackBlocked {
                track_id: track_id.0,
            });
        }
        if track_snapshot.record_armed
            && !self.config.allow_freeze_record_armed
            && !self.config.auto_disarm_on_freeze
        {
            return Err(FreezeSpecError::RecordArmedBlocked {
                track_id: track_id.0,
            });
        }

        if let FreezeScope::UpToSlot(target_slot) = scope {
            if !self.config.allow_partial_slot_freeze {
                return Err(FreezeSpecError::PartialFreezeDisabled {
                    track_id: track_id.0,
                });
            }
            if !track_snapshot.plugins.contains_key(&target_slot) {
                return Err(FreezeSpecError::InvalidScopeSlot {
                    track_id: track_id.0,
                    slot_index: target_slot,
                    slot_count: track_snapshot.plugins.len(),
                });
            }
        }

        let mut frozen_slot_indices = BTreeSet::new();
        let mut live_slot_indices = BTreeSet::new();
        let mut declared_tail_samples = 0u64;
        for (slot_idx, slot) in &track_snapshot.plugins {
            if should_freeze_slot(slot, scope, self.config.keep_metering_plugins_live) {
                frozen_slot_indices.insert(*slot_idx);
                if slot.enabled && !slot.bypassed {
                    declared_tail_samples = declared_tail_samples.max(slot.declared_tail_samples);
                }
            } else {
                live_slot_indices.insert(*slot_idx);
            }
        }

        if frozen_slot_indices.is_empty() {
            return Err(FreezeSpecError::NoEligiblePlugins {
                track_id: track_id.0,
            });
        }

        let tail_cfg = match tail_override {
            Some(cfg) => cfg,
            None => &self.config.default_tail_config,
        };
        let tail_plan = compute_tail_trim_plan(
            track_snapshot.region_end_sample,
            declared_tail_samples,
            envelope_frames,
            tail_cfg,
        )?;

        let original_latency = track_snapshot.total_latency_samples();
        let original_cpu = track_snapshot.active_cpu_bps();
        let stem_id = StemId(self.next_stem_seq);
        self.next_stem_seq = self.next_stem_seq.saturating_add(1);
        let revision = track_snapshot.last_freeze_revision.saturating_add(1);

        let total_rendered = tail_plan
            .final_end_sample
            .saturating_sub(track_snapshot.region_start_sample);
        let bytes_estimated = estimate_stem_bytes(
            total_rendered,
            self.config.bit_depth,
            track_snapshot.channel_layout,
        )?;

        let mut artifact = AudioStemArtifact {
            stem_id,
            track_id,
            file_key: format!("freeze_t{}_r{}_s{}.stem", track_id.0, revision, stem_id.0),
            sample_rate_hz: track_snapshot.sample_rate_hz,
            bit_depth: self.config.bit_depth,
            channel_layout: track_snapshot.channel_layout,
            source_start_sample: track_snapshot.region_start_sample,
            source_end_sample: track_snapshot.region_end_sample,
            rendered_end_sample: tail_plan.final_end_sample,
            tail_samples_included: tail_plan.recommended_tail_samples,
            trimmed_tail_samples: tail_plan.trimmed_samples,
            fade_out_samples: tail_plan.applied_fade_samples,
            fade_curve: tail_plan.fade_curve,
            peak_dbfs_milli,
            rms_tail_dbfs_milli,
            source_fingerprint: track_snapshot.source_hash,
            bytes_estimated,
            checksum_fnv1a64: 0,
        };
        artifact.checksum_fnv1a64 = artifact.compute_checksum();

        let applied_mode = if self.config.unload_plugins_instead_of_suspend {
            PluginSuspendMode::UnloadedWithSnapshot
        } else {
            PluginSuspendMode::SuspendedKeepState
        };

        let mut plugin_records = BTreeMap::new();
        let mut disabled_automation_lanes = BTreeSet::new();
        let mut bypassed_sends = BTreeSet::new();

        let track_mut = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => {
                return Err(FreezeSpecError::TrackNotFound {
                    track_id: track_id.0,
                });
            }
        };

        if track_mut.record_armed && self.config.auto_disarm_on_freeze {
            track_mut.record_armed = false;
            track_mut.input_monitoring = false;
        }

        for (slot_idx, slot) in track_mut.plugins.iter_mut() {
            if frozen_slot_indices.contains(slot_idx) {
                let record = PluginSuspendRecord {
                    plugin_id: slot.plugin_id,
                    slot_index: *slot_idx,
                    previous_enabled: slot.enabled,
                    previous_bypassed: slot.bypassed,
                    previous_suspend_mode: slot.suspend_mode,
                    applied_suspend_mode: applied_mode,
                    state_blob_hash: slot.state_blob_hash,
                    parameter_count: slot.parameters.len(),
                    saved_latency_samples: slot.latency_samples,
                    saved_cpu_bps: slot.estimated_cpu_bps,
                    fingerprint: slot.compute_state_fingerprint(),
                };
                slot.suspend_mode = applied_mode;
                slot.enabled = false;
                plugin_records.insert(*slot_idx, record);
            } else {
                slot.suspend_mode = PluginSuspendMode::SkippedByScope;
            }
        }

        for (lane_id, lane) in track_mut.automation_lanes.iter_mut() {
            let should_lock = match scope {
                FreezeScope::PostFaderStem => true,
                FreezeScope::PreFaderWithInstrument
                | FreezeScope::FullInsertChain
                | FreezeScope::UpToSlot(_) => !lane.is_volume_or_pan,
            };
            if should_lock {
                lane.locked_by_freeze = true;
                disabled_automation_lanes.insert(*lane_id);
            }
        }

        if let FreezeScope::PostFaderStem = scope {
            for (send_id, send) in track_mut.sends.iter_mut() {
                if !send.preserved_during_freeze && !send.muted {
                    send.muted = true;
                    bypassed_sends.insert(*send_id);
                }
            }
        }

        let replaced_latency = track_mut.total_latency_samples();
        let replaced_cpu = track_mut.active_cpu_bps();
        track_mut.freeze_state = FreezeState::Frozen;
        track_mut.active_stem_id = Some(stem_id);
        track_mut.last_freeze_revision = revision;

        let mut snapshot = FreezeSnapshot {
            revision,
            track_id,
            scope,
            source_hash: track_snapshot.source_hash,
            active_stem_id: stem_id,
            plugin_records,
            frozen_slot_indices,
            live_slot_indices,
            disabled_automation_lanes,
            bypassed_sends,
            original_latency_samples: original_latency,
            replaced_latency_samples: replaced_latency,
            original_cpu_bps: original_cpu,
            replaced_cpu_bps: replaced_cpu,
            tail_plan,
            snapshot_checksum: 0,
        };
        snapshot.snapshot_checksum = snapshot.compute_checksum();
        let cpu_saved_bps = snapshot.cpu_saved_bps();

        self.stems.insert(stem_id, artifact);
        self.snapshots.insert(track_id, snapshot);

        let op_seq = self.next_op_seq;
        self.next_op_seq = self.next_op_seq.saturating_add(1);
        let operation = StemSwapOperation {
            operation_seq: op_seq,
            track_id,
            direction: StemSwapDirection::LiveToFrozen,
            stem_id,
            previous_state: FreezeState::Live,
            next_state: FreezeState::Frozen,
            latency_before_samples: original_latency,
            latency_after_samples: replaced_latency,
            cpu_saved_bps,
            plugin_verifications: Vec::new(),
            detail_zh: format!(
                "轨道 {} 已按「{}」冻结，挂起 {} 个槽位，节省 CPU {} 基点",
                track_id.0,
                scope.as_zh(),
                self.snapshots
                    .get(&track_id)
                    .map_or(0usize, |s| s.frozen_slot_indices.len()),
                cpu_saved_bps
            ),
        };
        self.operations.push(operation.clone());
        Ok(operation)
    }

    pub fn unfreeze_track(
        &mut self,
        track_id: TrackId,
        mode: UnfreezeMode,
    ) -> FreezeSpecResult<StemSwapOperation> {
        let track_state = match self.tracks.get(&track_id) {
            Some(t) => t.freeze_state,
            None => {
                return Err(FreezeSpecError::TrackNotFound {
                    track_id: track_id.0,
                });
            }
        };
        if !track_state.is_frozen_like() {
            return Err(FreezeSpecError::InvalidStateTransition {
                track_id: track_id.0,
                from: String::from(track_state.as_zh()),
                to: String::from(FreezeState::Live.as_zh()),
            });
        }

        let snapshot = match self.snapshots.get(&track_id) {
            Some(snap) => snap.clone(),
            None => {
                return Err(FreezeSpecError::SnapshotNotFound {
                    track_id: track_id.0,
                });
            }
        };

        if self.config.verify_snapshot_checksum_on_unfreeze {
            snapshot.verify_checksum()?;
        }

        let stem_id = snapshot.active_stem_id;
        if self.config.verify_stem_checksum_on_unfreeze && track_state != FreezeState::MissingStem {
            let artifact = match self.stems.get(&stem_id) {
                Some(a) => a,
                None => {
                    return Err(FreezeSpecError::MissingStemArtifact {
                        track_id: track_id.0,
                        stem_id: stem_id.0,
                    });
                }
            };
            artifact.verify_checksum()?;
        }

        let latency_before = match self.tracks.get(&track_id) {
            Some(t) => t.total_latency_samples(),
            None => {
                return Err(FreezeSpecError::TrackNotFound {
                    track_id: track_id.0,
                });
            }
        };

        let mut verifications = Vec::new();
        let mut mismatches = Vec::new();

        let track_mut = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => {
                return Err(FreezeSpecError::TrackNotFound {
                    track_id: track_id.0,
                });
            }
        };

        for (slot_idx, record) in &snapshot.plugin_records {
            let slot = match track_mut.plugins.get_mut(slot_idx) {
                Some(s) => s,
                None => {
                    mismatches.push(format!("槽位 {slot_idx} 在恢复时已丢失"));
                    continue;
                }
            };
            slot.enabled = record.previous_enabled;
            slot.suspend_mode = record.previous_suspend_mode;
            match mode {
                UnfreezeMode::RestoreExactSnapshot
                | UnfreezeMode::KeepRenderedClipsAndUnfreeze
                | UnfreezeMode::DiscardModifiedStem => {
                    slot.bypassed = record.previous_bypassed;
                }
                UnfreezeMode::RestoreBypassedForReview => {
                    slot.bypassed = true;
                }
            }

            let state_matched = slot.state_blob_hash == record.state_blob_hash
                && slot.compute_state_fingerprint() == record.fingerprint;
            let enabled_matched = slot.enabled == record.previous_enabled;
            let expected_bypass = match mode {
                UnfreezeMode::RestoreBypassedForReview => true,
                UnfreezeMode::RestoreExactSnapshot
                | UnfreezeMode::KeepRenderedClipsAndUnfreeze
                | UnfreezeMode::DiscardModifiedStem => record.previous_bypassed,
            };
            let bypassed_matched = slot.bypassed == expected_bypass;
            let suspend_mode_matched = slot.suspend_mode == record.previous_suspend_mode;
            let param_count_matched = slot.parameters.len() == record.parameter_count;
            let latency_matched = slot.latency_samples == record.saved_latency_samples;

            let verification = PluginRestoreVerification {
                plugin_id: slot.plugin_id,
                slot_index: *slot_idx,
                state_matched,
                enabled_matched,
                bypassed_matched,
                suspend_mode_matched,
                param_count_matched,
                latency_matched,
                detail_zh: if state_matched
                    && enabled_matched
                    && bypassed_matched
                    && suspend_mode_matched
                    && param_count_matched
                    && latency_matched
                {
                    format!("槽位 {slot_idx}（{}）状态已精确恢复", slot.name)
                } else {
                    format!("槽位 {slot_idx}（{}）恢复校验存在偏差", slot.name)
                },
            };
            if !verification.is_ok() {
                mismatches.push(verification.detail_zh.clone());
            }
            verifications.push(verification);
        }

        for slot_idx in &snapshot.live_slot_indices {
            if let Some(slot) = track_mut.plugins.get_mut(slot_idx)
                && slot.suspend_mode == PluginSuspendMode::SkippedByScope
            {
                slot.suspend_mode = PluginSuspendMode::Active;
            }
        }

        for lane_id in &snapshot.disabled_automation_lanes {
            if let Some(lane) = track_mut.automation_lanes.get_mut(lane_id) {
                lane.locked_by_freeze = false;
            }
        }

        for send_id in &snapshot.bypassed_sends {
            if let Some(send) = track_mut.sends.get_mut(send_id) {
                send.muted = false;
            }
        }

        if !mismatches.is_empty() {
            track_mut.freeze_state = FreezeState::Faulted;
            return Err(FreezeSpecError::RestoreVerificationFailed {
                track_id: track_id.0,
                mismatches,
            });
        }

        let latency_after = track_mut.total_latency_samples();
        track_mut.freeze_state = FreezeState::Live;
        match mode {
            UnfreezeMode::KeepRenderedClipsAndUnfreeze => {}
            UnfreezeMode::RestoreExactSnapshot
            | UnfreezeMode::RestoreBypassedForReview
            | UnfreezeMode::DiscardModifiedStem => {
                track_mut.active_stem_id = None;
            }
        }

        self.snapshots.remove(&track_id);
        match mode {
            UnfreezeMode::DiscardModifiedStem => {
                self.stems.remove(&stem_id);
            }
            UnfreezeMode::RestoreExactSnapshot
            | UnfreezeMode::RestoreBypassedForReview
            | UnfreezeMode::KeepRenderedClipsAndUnfreeze => {}
        }

        let op_seq = self.next_op_seq;
        self.next_op_seq = self.next_op_seq.saturating_add(1);
        let operation = StemSwapOperation {
            operation_seq: op_seq,
            track_id,
            direction: StemSwapDirection::FrozenToLive,
            stem_id,
            previous_state: track_state,
            next_state: FreezeState::Live,
            latency_before_samples: latency_before,
            latency_after_samples: latency_after,
            cpu_saved_bps: 0,
            plugin_verifications: verifications,
            detail_zh: format!(
                "轨道 {} 已按「{}」解冻，全部 {} 个冻结槽位通过恢复校验",
                track_id.0,
                mode.as_zh(),
                snapshot.plugin_records.len()
            ),
        };
        self.operations.push(operation.clone());
        Ok(operation)
    }

    pub fn mark_source_modified(
        &mut self,
        track_id: TrackId,
        new_source_hash: TrackSourceHash,
    ) -> FreezeSpecResult<FreezeState> {
        let track = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => {
                return Err(FreezeSpecError::TrackNotFound {
                    track_id: track_id.0,
                });
            }
        };
        let changed = track.source_hash != new_source_hash;
        track.source_hash = new_source_hash;
        if changed && track.freeze_state == FreezeState::Frozen {
            track.freeze_state = FreezeState::DirtySourceModified;
        }
        Ok(track.freeze_state)
    }

    pub fn mark_stem_missing(&mut self, track_id: TrackId) -> FreezeSpecResult<()> {
        let track = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => {
                return Err(FreezeSpecError::TrackNotFound {
                    track_id: track_id.0,
                });
            }
        };
        if !track.freeze_state.is_frozen_like() {
            return Err(FreezeSpecError::InvalidStateTransition {
                track_id: track_id.0,
                from: String::from(track.freeze_state.as_zh()),
                to: String::from(FreezeState::MissingStem.as_zh()),
            });
        }
        track.freeze_state = FreezeState::MissingStem;
        Ok(())
    }

    pub fn refresh_frozen_stem(
        &mut self,
        track_id: TrackId,
        envelope_frames: &[EnvelopeFrame],
        tail_override: Option<&TailTrimConfig>,
        peak_dbfs_milli: i32,
        rms_tail_dbfs_milli: i32,
    ) -> FreezeSpecResult<StemSwapOperation> {
        let previous_state = match self.tracks.get(&track_id) {
            Some(t) => t.freeze_state,
            None => {
                return Err(FreezeSpecError::TrackNotFound {
                    track_id: track_id.0,
                });
            }
        };
        if !previous_state.is_frozen_like() {
            return Err(FreezeSpecError::InvalidStateTransition {
                track_id: track_id.0,
                from: String::from(previous_state.as_zh()),
                to: String::from(FreezeState::Frozen.as_zh()),
            });
        }

        let old_snap = match self.snapshots.get(&track_id) {
            Some(s) => s.clone(),
            None => {
                return Err(FreezeSpecError::SnapshotNotFound {
                    track_id: track_id.0,
                });
            }
        };
        let track_snapshot = match self.tracks.get(&track_id) {
            Some(t) => t.clone(),
            None => {
                return Err(FreezeSpecError::TrackNotFound {
                    track_id: track_id.0,
                });
            }
        };

        let tail_cfg = match tail_override {
            Some(cfg) => cfg,
            None => &self.config.default_tail_config,
        };
        let tail_plan = compute_tail_trim_plan(
            track_snapshot.region_end_sample,
            old_snap.tail_plan.declared_tail_samples,
            envelope_frames,
            tail_cfg,
        )?;

        let new_stem_id = StemId(self.next_stem_seq);
        self.next_stem_seq = self.next_stem_seq.saturating_add(1);
        let new_revision = old_snap.revision.saturating_add(1);
        let total_rendered = tail_plan
            .final_end_sample
            .saturating_sub(track_snapshot.region_start_sample);
        let bytes_estimated = estimate_stem_bytes(
            total_rendered,
            self.config.bit_depth,
            track_snapshot.channel_layout,
        )?;

        let mut new_artifact = AudioStemArtifact {
            stem_id: new_stem_id,
            track_id,
            file_key: format!(
                "freeze_t{}_r{}_s{}.stem",
                track_id.0, new_revision, new_stem_id.0
            ),
            sample_rate_hz: track_snapshot.sample_rate_hz,
            bit_depth: self.config.bit_depth,
            channel_layout: track_snapshot.channel_layout,
            source_start_sample: track_snapshot.region_start_sample,
            source_end_sample: track_snapshot.region_end_sample,
            rendered_end_sample: tail_plan.final_end_sample,
            tail_samples_included: tail_plan.recommended_tail_samples,
            trimmed_tail_samples: tail_plan.trimmed_samples,
            fade_out_samples: tail_plan.applied_fade_samples,
            fade_curve: tail_plan.fade_curve,
            peak_dbfs_milli,
            rms_tail_dbfs_milli,
            source_fingerprint: track_snapshot.source_hash,
            bytes_estimated,
            checksum_fnv1a64: 0,
        };
        new_artifact.checksum_fnv1a64 = new_artifact.compute_checksum();

        let mut new_snap = old_snap;
        new_snap.revision = new_revision;
        new_snap.source_hash = track_snapshot.source_hash;
        new_snap.active_stem_id = new_stem_id;
        new_snap.tail_plan = tail_plan;
        new_snap.snapshot_checksum = new_snap.compute_checksum();

        let cpu_saved_bps = new_snap.cpu_saved_bps();
        let latency = new_snap.replaced_latency_samples;

        if let Some(track_mut) = self.tracks.get_mut(&track_id) {
            track_mut.freeze_state = FreezeState::Frozen;
            track_mut.active_stem_id = Some(new_stem_id);
            track_mut.last_freeze_revision = new_revision;
        }
        self.stems.insert(new_stem_id, new_artifact);
        self.snapshots.insert(track_id, new_snap);

        let op_seq = self.next_op_seq;
        self.next_op_seq = self.next_op_seq.saturating_add(1);
        let operation = StemSwapOperation {
            operation_seq: op_seq,
            track_id,
            direction: StemSwapDirection::RefreshStemInPlace,
            stem_id: new_stem_id,
            previous_state,
            next_state: FreezeState::Frozen,
            latency_before_samples: latency,
            latency_after_samples: latency,
            cpu_saved_bps,
            plugin_verifications: Vec::new(),
            detail_zh: format!(
                "轨道 {} 已原地刷新冻结分轨至修订 {}（新分轨 {}）",
                track_id.0, new_revision, new_stem_id.0
            ),
        };
        self.operations.push(operation.clone());
        Ok(operation)
    }

    pub fn tamper_snapshot_checksum_for_test(&mut self, track_id: TrackId, new_checksum: u64) {
        if let Some(snap) = self.snapshots.get_mut(&track_id) {
            snap.snapshot_checksum = new_checksum;
        }
    }

    pub fn export_audit_report(&self) -> FreezeAuditReport {
        let mut live_tracks = 0usize;
        let mut frozen_tracks = 0usize;
        let mut dirty_tracks = 0usize;
        let mut missing_stem_tracks = 0usize;
        let mut total_cpu_saved_bps = 0u32;
        let mut total_stem_bytes_estimated = 0u64;
        let mut entries = BTreeMap::new();
        let mut findings = Vec::new();
        let mut hash = hash_str(fnv1a_offset(), "ARCH_TRACK_FREEZE_STEM_SWAP_SPEC_V1");

        for (track_id, track) in &self.tracks {
            match track.freeze_state {
                FreezeState::Live => live_tracks += 1,
                FreezeState::Frozen => frozen_tracks += 1,
                FreezeState::DirtySourceModified => {
                    frozen_tracks += 1;
                    dirty_tracks += 1;
                    findings.push(AuditFinding {
                        severity: AuditSeverity::Warning,
                        track_id: Some(*track_id),
                        code: String::from("SOURCE_MODIFIED"),
                        message_zh: format!(
                            "轨道 {}（{}）已冻结但源内容已变更，建议原地刷新分轨",
                            track_id.0, track.name
                        ),
                    });
                }
                FreezeState::MissingStem => {
                    frozen_tracks += 1;
                    missing_stem_tracks += 1;
                    findings.push(AuditFinding {
                        severity: AuditSeverity::Critical,
                        track_id: Some(*track_id),
                        code: String::from("MISSING_STEM"),
                        message_zh: format!(
                            "轨道 {}（{}）缺少冻结分轨产物，请重新冻结或丢弃并解冻",
                            track_id.0, track.name
                        ),
                    });
                }
                FreezeState::Faulted => {
                    findings.push(AuditFinding {
                        severity: AuditSeverity::Critical,
                        track_id: Some(*track_id),
                        code: String::from("FAULTED_TRACK"),
                        message_zh: format!(
                            "轨道 {}（{}）处于异常锁定状态，需要人工核查插件快照",
                            track_id.0, track.name
                        ),
                    });
                }
                FreezeState::Freezing | FreezeState::Unfreezing => {}
            }

            let suspended_or_unloaded_count = track
                .plugins
                .values()
                .filter(|p| {
                    matches!(
                        p.suspend_mode,
                        PluginSuspendMode::SuspendedKeepState
                            | PluginSuspendMode::UnloadedWithSnapshot
                    )
                })
                .count();

            let saved_cpu_bps = match self.snapshots.get(track_id) {
                Some(snap) => snap.cpu_saved_bps(),
                None => 0,
            };
            let stem_bytes_estimated = match track.active_stem_id {
                Some(sid) => match self.stems.get(&sid) {
                    Some(art) => art.bytes_estimated,
                    None => 0,
                },
                None => 0,
            };

            total_cpu_saved_bps = total_cpu_saved_bps.saturating_add(saved_cpu_bps);
            total_stem_bytes_estimated =
                total_stem_bytes_estimated.saturating_add(stem_bytes_estimated);

            let entry = TrackFreezeAuditEntry {
                track_id: *track_id,
                track_name: track.name.clone(),
                state: track.freeze_state,
                plugin_count: track.plugins.len(),
                suspended_or_unloaded_count,
                active_stem_id: track.active_stem_id,
                latency_samples: track.total_latency_samples(),
                active_cpu_bps: track.active_cpu_bps(),
                saved_cpu_bps,
                stem_bytes_estimated,
            };
            hash = hash_u64(hash, entry.track_id.0);
            hash = hash_str(hash, &entry.track_name);
            hash = hash_str(hash, entry.state.as_zh());
            hash = hash_usize(hash, entry.plugin_count);
            hash = hash_usize(hash, entry.suspended_or_unloaded_count);
            hash = hash_u64(hash, entry.latency_samples);
            hash = hash_u32(hash, entry.active_cpu_bps);
            hash = hash_u32(hash, entry.saved_cpu_bps);
            hash = hash_u64(hash, entry.stem_bytes_estimated);
            entries.insert(*track_id, entry);
        }

        if findings.is_empty() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Info,
                track_id: None,
                code: String::from("ALL_HEALTHY"),
                message_zh: String::from("全部工程轨道冻结状态与分轨校验均正常"),
            });
        }

        FreezeAuditReport {
            spec_id: String::from("ARCH_TRACK_FREEZE_STEM_SWAP_SPEC_V1"),
            total_tracks: self.tracks.len(),
            live_tracks,
            frozen_tracks,
            dirty_tracks,
            missing_stem_tracks,
            total_cpu_saved_bps,
            total_stem_bytes_estimated,
            entries,
            findings,
            report_checksum: hash,
        }
    }

    pub fn render_summary_zh(&self) -> String {
        let report = self.export_audit_report();
        let mut lines = Vec::new();
        lines.push(format!(
            "工程轨道冻结审计报告（总轨 {}，实时 {}，已冻结 {}，待重冻 {}，缺失分轨 {}）",
            report.total_tracks,
            report.live_tracks,
            report.frozen_tracks,
            report.dirty_tracks,
            report.missing_stem_tracks
        ));
        lines.push(format!(
            "累计节省 CPU：{} 基点；估算分轨占用：{} 字节；校验和：{:#018x}",
            report.total_cpu_saved_bps, report.total_stem_bytes_estimated, report.report_checksum
        ));
        for entry in report.entries.values() {
            lines.push(format!(
                "- 轨道 {}「{}」：{}，插件 {}/{} 挂起，延迟 {} 采样，节省 CPU {} 基点",
                entry.track_id.0,
                entry.track_name,
                entry.state.as_zh(),
                entry.suspended_or_unloaded_count,
                entry.plugin_count,
                entry.latency_samples,
                entry.saved_cpu_bps
            ));
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests;
