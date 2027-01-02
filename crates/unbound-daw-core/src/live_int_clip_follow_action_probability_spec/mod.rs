use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_TRACKS: u32 = 256;
const MAX_SCENES: u32 = 512;
const MAX_CHAIN_DEPTH: u32 = 32;
const MAX_AUDIT_ENTRIES: usize = 4096;
const MIN_BPM_X100: u32 = 2000;
const MAX_BPM_X100: u32 = 40000;
const MIN_SAMPLE_RATE: u32 = 8000;
const MAX_SAMPLE_RATE: u32 = 384000;
const MIN_PPQ: u64 = 24;
const MAX_PPQ: u64 = 9600;
const SNAPSHOT_MAGIC: &str = "UNBOUND_LIVE_INT_W78_V1";
const FNV1A_OFFSET: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const SPLITMIX_INC: u64 = 0x9e3779b97f4a7c15;
const SPLITMIX_A: u64 = 0xbf58476d1ce4e5b9;
const SPLITMIX_B: u64 = 0x94d049bb133111eb;
const MAX_WEIGHT: u32 = 1_000_000;
const MAX_LOOPS: u32 = 10_000;
const PPM_SCALE: u64 = 1_000_000;

pub fn spec_schema_version() -> &'static str {
    SNAPSHOT_MAGIC
}

pub fn max_supported_tracks() -> u32 {
    MAX_TRACKS
}

pub fn max_supported_scenes() -> u32 {
    MAX_SCENES
}

pub fn max_supported_chain_depth() -> u32 {
    MAX_CHAIN_DEPTH
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowActionError {
    InvalidGridDimension(String),
    TrackOutOfBounds { track_index: u32, limit: u32 },
    SceneOutOfBounds { scene_index: u32, limit: u32 },
    SlotNotFound { track_index: u32, scene_index: u32 },
    InvalidWeight { branch: String, weight: u32 },
    ZeroTotalWeight,
    InvalidLoopCount(u32),
    InvalidFollowLength(String),
    InvalidQuantizationGrid(String),
    InvalidPrngSeed,
    MaxChainDepthExceeded { depth: u32, limit: u32 },
    ChainCycleDetected { track_index: u32, scene_index: u32 },
    EmptyTrackNoCandidate { track_index: u32 },
    InvalidStateTransition { from: String, to: String },
    DuplicateSceneChainRule { scene_index: u32 },
    InvalidSceneChainTarget { target_scene: u32, limit: u32 },
    InvalidTempoBpm(u32),
    InvalidSampleRate(u32),
    InvalidTickPosition(String),
    SerializationError(String),
    ChecksumMismatch { expected: String, actual: String },
    AuditLogCapacityExceeded { limit: usize },
}

impl fmt::Display for FollowActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGridDimension(msg) => write!(f, "网格尺寸配置非法：{}", msg),
            Self::TrackOutOfBounds { track_index, limit } => {
                write!(f, "轨道索引 {} 超出允许范围 [0, {})", track_index, limit)
            }
            Self::SceneOutOfBounds { scene_index, limit } => {
                write!(f, "场景索引 {} 超出允许范围 [0, {})", scene_index, limit)
            }
            Self::SlotNotFound {
                track_index,
                scene_index,
            } => {
                write!(
                    f,
                    "未找到片段槽位：轨道 {} 场景 {}",
                    track_index, scene_index
                )
            }
            Self::InvalidWeight { branch, weight } => {
                write!(f, "分支 {} 概率权重 {} 非法", branch, weight)
            }
            Self::ZeroTotalWeight => write!(f, "跟随动作双分支总权重不能为零"),
            Self::InvalidLoopCount(n) => {
                write!(f, "循环次数 {} 非法，需在 [1, {}] 内", n, MAX_LOOPS)
            }
            Self::InvalidFollowLength(msg) => write!(f, "跟随触发时长非法：{}", msg),
            Self::InvalidQuantizationGrid(msg) => write!(f, "量化网格配置非法：{}", msg),
            Self::InvalidPrngSeed => write!(f, "确定性随机数种子不能为零"),
            Self::MaxChainDepthExceeded { depth, limit } => {
                write!(f, "链式跳转深度 {} 超过上限 {}", depth, limit)
            }
            Self::ChainCycleDetected {
                track_index,
                scene_index,
            } => {
                write!(
                    f,
                    "检测到无限循环跳转链：轨道 {} 场景 {}",
                    track_index, scene_index
                )
            }
            Self::EmptyTrackNoCandidate { track_index } => {
                write!(f, "轨道 {} 无可用非空片段槽位", track_index)
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "状态迁移非法：{} 无法迁移至 {}", from, to)
            }
            Self::DuplicateSceneChainRule { scene_index } => {
                write!(f, "场景 {} 已存在链式跳转规则", scene_index)
            }
            Self::InvalidSceneChainTarget {
                target_scene,
                limit,
            } => {
                write!(f, "场景链式目标 {} 超出范围 [0, {})", target_scene, limit)
            }
            Self::InvalidTempoBpm(b) => {
                write!(
                    f,
                    "速度参数 {} 超出范围 [{}, {}]",
                    b, MIN_BPM_X100, MAX_BPM_X100
                )
            }
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率 {} 超出范围 [{}, {}]",
                    sr, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE
                )
            }
            Self::InvalidTickPosition(msg) => write!(f, "时间轴 Tick 非法：{}", msg),
            Self::SerializationError(msg) => write!(f, "快照序列化或解析失败：{}", msg),
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "快照校验和不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::AuditLogCapacityExceeded { limit } => {
                write!(f, "审计日志条数超过上限 {}", limit)
            }
        }
    }
}

impl Error for FollowActionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipFollowActionKind {
    None,
    Stop,
    PlayAgain,
    Previous,
    Next,
    First,
    Last,
    Any,
    Other,
    JumpToScene(u32),
    JumpToSlot(u32),
}

impl ClipFollowActionKind {
    pub fn label(&self) -> String {
        match self {
            Self::None => String::from("none"),
            Self::Stop => String::from("stop"),
            Self::PlayAgain => String::from("play_again"),
            Self::Previous => String::from("previous"),
            Self::Next => String::from("next"),
            Self::First => String::from("first"),
            Self::Last => String::from("last"),
            Self::Any => String::from("any"),
            Self::Other => String::from("other"),
            Self::JumpToScene(i) => format!("jump_scene:{}", i),
            Self::JumpToSlot(i) => format!("jump_slot:{}", i),
        }
    }

    pub fn parse_label(raw: &str) -> Result<Self, FollowActionError> {
        match raw {
            "none" => Ok(Self::None),
            "stop" => Ok(Self::Stop),
            "play_again" => Ok(Self::PlayAgain),
            "previous" => Ok(Self::Previous),
            "next" => Ok(Self::Next),
            "first" => Ok(Self::First),
            "last" => Ok(Self::Last),
            "any" => Ok(Self::Any),
            "other" => Ok(Self::Other),
            _ if raw.starts_with("jump_scene:") => {
                let s = &raw[11..];
                let idx = s.parse::<u32>().map_err(|_| {
                    FollowActionError::SerializationError(format!("无效场景跳转索引：{}", s))
                })?;
                Ok(Self::JumpToScene(idx))
            }
            _ if raw.starts_with("jump_slot:") => {
                let s = &raw[10..];
                let idx = s.parse::<u32>().map_err(|_| {
                    FollowActionError::SerializationError(format!("无效槽位跳转索引：{}", s))
                })?;
                Ok(Self::JumpToSlot(idx))
            }
            _ => Err(FollowActionError::SerializationError(format!(
                "未知跟随动作标签：{}",
                raw
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EmptySlotPolicy {
    StopOnEmpty,
    SkipEmptyWrap,
    SkipEmptyClamp,
    TreatEmptyAsSelf,
    FallbackPlayAgain,
}

impl EmptySlotPolicy {
    pub fn label(&self) -> &'static str {
        match self {
            Self::StopOnEmpty => "stop_on_empty",
            Self::SkipEmptyWrap => "skip_empty_wrap",
            Self::SkipEmptyClamp => "skip_empty_clamp",
            Self::TreatEmptyAsSelf => "treat_empty_as_self",
            Self::FallbackPlayAgain => "fallback_play_again",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowTriggerMode {
    LoopCount(u32),
    FixedBeats { numerator: u32, denominator: u32 },
    FixedTicks(u64),
    EndOfClip,
    ManualOverride,
}

impl FollowTriggerMode {
    pub fn validate(&self) -> Result<(), FollowActionError> {
        match *self {
            Self::LoopCount(c) if c == 0 || c > MAX_LOOPS => {
                Err(FollowActionError::InvalidLoopCount(c))
            }
            Self::FixedBeats {
                numerator,
                denominator,
            } if numerator == 0 || denominator == 0 => Err(FollowActionError::InvalidFollowLength(
                String::from("拍数分子分母需大于零"),
            )),
            Self::FixedTicks(0) => Err(FollowActionError::InvalidFollowLength(String::from(
                "固定 Tick 数需大于零",
            ))),
            _ => Ok(()),
        }
    }

    pub fn resolve_duration_ticks(
        &self,
        ppq: u64,
        clip_len: u64,
    ) -> Result<u64, FollowActionError> {
        self.validate()?;
        if ppq == 0 {
            return Err(FollowActionError::InvalidQuantizationGrid(String::from(
                "PPQ 不能为零",
            )));
        }
        match *self {
            Self::LoopCount(c) => clip_len
                .checked_mul(u64::from(c))
                .filter(|&v| v > 0)
                .ok_or_else(|| {
                    FollowActionError::InvalidFollowLength(String::from("循环时长非法"))
                }),
            Self::FixedBeats {
                numerator,
                denominator,
            } => {
                let total = u128::from(ppq)
                    .checked_mul(u128::from(numerator))
                    .ok_or_else(|| {
                        FollowActionError::InvalidFollowLength(String::from("拍数溢出"))
                    })?;
                let ticks = total / u128::from(denominator);
                if ticks == 0 || ticks > u128::from(u64::MAX) {
                    return Err(FollowActionError::InvalidFollowLength(String::from(
                        "换算 Tick 越界",
                    )));
                }
                Ok(ticks as u64)
            }
            Self::FixedTicks(t) => Ok(t),
            Self::EndOfClip if clip_len > 0 => Ok(clip_len),
            Self::EndOfClip => Err(FollowActionError::InvalidFollowLength(String::from(
                "片段长度需大于零",
            ))),
            Self::ManualOverride => Ok(0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizationGrid {
    None,
    Ticks(u64),
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    Bar,
    TwoBars,
    FourBars,
    EightBars,
}

impl QuantizationGrid {
    pub fn validate(&self) -> Result<(), FollowActionError> {
        if let Self::Ticks(0) = *self {
            return Err(FollowActionError::InvalidQuantizationGrid(String::from(
                "自定义量化 Tick 步长需大于零",
            )));
        }
        Ok(())
    }

    pub fn ticks_per_grid(&self, ppq: u64, beats_per_bar: u32) -> Result<u64, FollowActionError> {
        self.validate()?;
        if ppq == 0 || beats_per_bar == 0 {
            return Err(FollowActionError::InvalidQuantizationGrid(String::from(
                "PPQ 与每小节拍数需大于零",
            )));
        }
        let bar = ppq
            .checked_mul(u64::from(beats_per_bar))
            .ok_or_else(|| FollowActionError::InvalidQuantizationGrid(String::from("小节溢出")))?;
        match *self {
            Self::None => Ok(0),
            Self::Ticks(t) => Ok(t),
            Self::Sixteenth => (ppq / 4).checked_mul(1).filter(|&v| v > 0).ok_or_else(|| {
                FollowActionError::InvalidQuantizationGrid(String::from("PPQ 过小"))
            }),
            Self::Eighth => (ppq / 2).checked_mul(1).filter(|&v| v > 0).ok_or_else(|| {
                FollowActionError::InvalidQuantizationGrid(String::from("PPQ 过小"))
            }),
            Self::Quarter => Ok(ppq),
            Self::Half => ppq.checked_mul(2).ok_or_else(|| {
                FollowActionError::InvalidQuantizationGrid(String::from("二分音符溢出"))
            }),
            Self::Bar => Ok(bar),
            Self::TwoBars => bar.checked_mul(2).ok_or_else(|| {
                FollowActionError::InvalidQuantizationGrid(String::from("两小节溢出"))
            }),
            Self::FourBars => bar.checked_mul(4).ok_or_else(|| {
                FollowActionError::InvalidQuantizationGrid(String::from("四小节溢出"))
            }),
            Self::EightBars => bar.checked_mul(8).ok_or_else(|| {
                FollowActionError::InvalidQuantizationGrid(String::from("八小节溢出"))
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipSlotState {
    Empty,
    Stopped,
    Queued,
    Playing,
    Stopping,
    Disabled,
}

impl ClipSlotState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Stopped => "stopped",
            Self::Queued => "queued",
            Self::Playing => "playing",
            Self::Stopping => "stopping",
            Self::Disabled => "disabled",
        }
    }

    pub fn can_transition_to(&self, next: Self) -> bool {
        if *self == next {
            return true;
        }
        matches!(
            (*self, next),
            (Self::Empty, Self::Stopped | Self::Disabled)
                | (
                    Self::Stopped,
                    Self::Empty | Self::Queued | Self::Playing | Self::Disabled
                )
                | (Self::Queued, Self::Playing | Self::Stopped | Self::Stopping)
                | (Self::Playing, Self::Stopping | Self::Stopped | Self::Queued)
                | (Self::Stopping, Self::Stopped | Self::Playing | Self::Queued)
                | (Self::Disabled, Self::Stopped | Self::Empty)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipLaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowBranchId {
    BranchA,
    BranchB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowBranchConfig {
    pub kind: ClipFollowActionKind,
    pub weight: u32,
    pub enabled: bool,
}

impl FollowBranchConfig {
    pub fn new(kind: ClipFollowActionKind, weight: u32, enabled: bool) -> Self {
        Self {
            kind,
            weight,
            enabled,
        }
    }

    pub fn disabled() -> Self {
        Self::new(ClipFollowActionKind::None, 0, false)
    }

    pub fn effective_weight(&self) -> u32 {
        if self.enabled { self.weight } else { 0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionRule {
    pub enabled: bool,
    pub trigger_mode: FollowTriggerMode,
    pub branch_a: FollowBranchConfig,
    pub branch_b: FollowBranchConfig,
    pub empty_policy: EmptySlotPolicy,
    pub quantization: QuantizationGrid,
    pub allow_self_on_fallback: bool,
    pub linked_scene_chain: bool,
    pub priority: u16,
}

impl FollowActionRule {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            trigger_mode: FollowTriggerMode::LoopCount(1),
            branch_a: FollowBranchConfig::disabled(),
            branch_b: FollowBranchConfig::disabled(),
            empty_policy: EmptySlotPolicy::StopOnEmpty,
            quantization: QuantizationGrid::Bar,
            allow_self_on_fallback: false,
            linked_scene_chain: false,
            priority: 0,
        }
    }

    pub fn single_branch(
        action: ClipFollowActionKind,
        trigger_mode: FollowTriggerMode,
        empty_policy: EmptySlotPolicy,
        quantization: QuantizationGrid,
    ) -> Self {
        Self {
            enabled: true,
            trigger_mode,
            branch_a: FollowBranchConfig::new(action, 100, true),
            branch_b: FollowBranchConfig::disabled(),
            empty_policy,
            quantization,
            allow_self_on_fallback: true,
            linked_scene_chain: false,
            priority: 100,
        }
    }

    pub fn dual_branch(
        action_a: ClipFollowActionKind,
        weight_a: u32,
        action_b: ClipFollowActionKind,
        weight_b: u32,
        trigger_mode: FollowTriggerMode,
        empty_policy: EmptySlotPolicy,
        quantization: QuantizationGrid,
    ) -> Self {
        Self {
            enabled: true,
            trigger_mode,
            branch_a: FollowBranchConfig::new(action_a, weight_a, weight_a > 0),
            branch_b: FollowBranchConfig::new(action_b, weight_b, weight_b > 0),
            empty_policy,
            quantization,
            allow_self_on_fallback: true,
            linked_scene_chain: false,
            priority: 100,
        }
    }

    pub fn total_weight(&self) -> Result<u32, FollowActionError> {
        if self.branch_a.weight > MAX_WEIGHT {
            return Err(FollowActionError::InvalidWeight {
                branch: String::from("A"),
                weight: self.branch_a.weight,
            });
        }
        if self.branch_b.weight > MAX_WEIGHT {
            return Err(FollowActionError::InvalidWeight {
                branch: String::from("B"),
                weight: self.branch_b.weight,
            });
        }
        let total = self
            .branch_a
            .effective_weight()
            .checked_add(self.branch_b.effective_weight())
            .ok_or(FollowActionError::ZeroTotalWeight)?;
        if total == 0 {
            return Err(FollowActionError::ZeroTotalWeight);
        }
        Ok(total)
    }

    pub fn validate(&self) -> Result<(), FollowActionError> {
        self.trigger_mode.validate()?;
        self.quantization.validate()?;
        if self.enabled {
            let _ = self.total_weight()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SlotCoordinate {
    pub track_index: u32,
    pub scene_index: u32,
}

impl SlotCoordinate {
    pub fn new(track_index: u32, scene_index: u32) -> Self {
        Self {
            track_index,
            scene_index,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSlotSpec {
    pub coord: SlotCoordinate,
    pub clip_id: String,
    pub occupied: bool,
    pub length_ticks: u64,
    pub loop_enabled: bool,
    pub launch_mode: ClipLaunchMode,
    pub state: ClipSlotState,
    pub follow_rule: FollowActionRule,
    pub muted: bool,
    pub chain_group: Option<String>,
}

impl ClipSlotSpec {
    pub fn empty(coord: SlotCoordinate) -> Self {
        Self {
            coord,
            clip_id: String::new(),
            occupied: false,
            length_ticks: 0,
            loop_enabled: false,
            launch_mode: ClipLaunchMode::Trigger,
            state: ClipSlotState::Empty,
            follow_rule: FollowActionRule::disabled(),
            muted: false,
            chain_group: None,
        }
    }

    pub fn occupied(
        coord: SlotCoordinate,
        clip_id: &str,
        length_ticks: u64,
        loop_enabled: bool,
        follow_rule: FollowActionRule,
    ) -> Self {
        Self {
            coord,
            clip_id: String::from(clip_id),
            occupied: true,
            length_ticks,
            loop_enabled,
            launch_mode: ClipLaunchMode::Trigger,
            state: ClipSlotState::Stopped,
            follow_rule,
            muted: false,
            chain_group: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneChainMode {
    AdvanceNext,
    JumpSpecific(u32),
    WrapFirst,
    PingPong,
    StopAll,
    HoldCurrent,
}

impl SceneChainMode {
    pub fn label(&self) -> String {
        match self {
            Self::AdvanceNext => String::from("advance_next"),
            Self::JumpSpecific(t) => format!("jump_specific:{}", t),
            Self::WrapFirst => String::from("wrap_first"),
            Self::PingPong => String::from("ping_pong"),
            Self::StopAll => String::from("stop_all"),
            Self::HoldCurrent => String::from("hold_current"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneChainRule {
    pub source_scene: u32,
    pub enabled: bool,
    pub trigger_after_loops: u32,
    pub mode: SceneChainMode,
    pub quantization: QuantizationGrid,
    pub wait_all_tracks_idle: bool,
    pub priority: u16,
}

impl SceneChainRule {
    pub fn new(
        source_scene: u32,
        trigger_after_loops: u32,
        mode: SceneChainMode,
        quantization: QuantizationGrid,
    ) -> Self {
        Self {
            source_scene,
            enabled: true,
            trigger_after_loops,
            mode,
            quantization,
            wait_all_tracks_idle: false,
            priority: 100,
        }
    }

    pub fn validate(&self, scene_count: u32) -> Result<(), FollowActionError> {
        if self.source_scene >= scene_count {
            return Err(FollowActionError::SceneOutOfBounds {
                scene_index: self.source_scene,
                limit: scene_count,
            });
        }
        if self.trigger_after_loops == 0 || self.trigger_after_loops > MAX_LOOPS {
            return Err(FollowActionError::InvalidLoopCount(
                self.trigger_after_loops,
            ));
        }
        self.quantization.validate()?;
        if let SceneChainMode::JumpSpecific(target) = self.mode {
            if target >= scene_count {
                return Err(FollowActionError::InvalidSceneChainTarget {
                    target_scene: target,
                    limit: scene_count,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridConfig {
    pub track_count: u32,
    pub scene_count: u32,
    pub ppq: u64,
    pub beats_per_bar: u32,
    pub tempo_bpm_x100: u32,
    pub sample_rate_hz: u32,
    pub max_chain_depth: u32,
    pub default_quantization: QuantizationGrid,
    pub default_empty_policy: EmptySlotPolicy,
}

impl GridConfig {
    pub fn new(track_count: u32, scene_count: u32) -> Self {
        Self {
            track_count,
            scene_count,
            ppq: 960,
            beats_per_bar: 4,
            tempo_bpm_x100: 12000,
            sample_rate_hz: 48000,
            max_chain_depth: MAX_CHAIN_DEPTH,
            default_quantization: QuantizationGrid::Bar,
            default_empty_policy: EmptySlotPolicy::SkipEmptyWrap,
        }
    }

    pub fn validate(&self) -> Result<(), FollowActionError> {
        if self.track_count == 0 || self.track_count > MAX_TRACKS {
            return Err(FollowActionError::InvalidGridDimension(format!(
                "轨道数 {} 超出 [1, {}]",
                self.track_count, MAX_TRACKS
            )));
        }
        if self.scene_count == 0 || self.scene_count > MAX_SCENES {
            return Err(FollowActionError::InvalidGridDimension(format!(
                "场景数 {} 超出 [1, {}]",
                self.scene_count, MAX_SCENES
            )));
        }
        if self.ppq < MIN_PPQ || self.ppq > MAX_PPQ {
            return Err(FollowActionError::InvalidQuantizationGrid(format!(
                "PPQ {} 超出 [{}, {}]",
                self.ppq, MIN_PPQ, MAX_PPQ
            )));
        }
        if self.beats_per_bar == 0 || self.beats_per_bar > 32 {
            return Err(FollowActionError::InvalidQuantizationGrid(format!(
                "每小节拍数 {} 超出 [1, 32]",
                self.beats_per_bar
            )));
        }
        if self.tempo_bpm_x100 < MIN_BPM_X100 || self.tempo_bpm_x100 > MAX_BPM_X100 {
            return Err(FollowActionError::InvalidTempoBpm(self.tempo_bpm_x100));
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE || self.sample_rate_hz > MAX_SAMPLE_RATE {
            return Err(FollowActionError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.max_chain_depth == 0 || self.max_chain_depth > 256 {
            return Err(FollowActionError::InvalidGridDimension(format!(
                "最大链式深度 {} 超出 [1, 256]",
                self.max_chain_depth
            )));
        }
        self.default_quantization.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicPrng {
    state: u64,
    initial_seed: u64,
    step_count: u64,
}

impl DeterministicPrng {
    pub fn from_seed(seed: u64) -> Result<Self, FollowActionError> {
        if seed == 0 {
            return Err(FollowActionError::InvalidPrngSeed);
        }
        Ok(Self {
            state: seed,
            initial_seed: seed,
            step_count: 0,
        })
    }

    pub fn initial_seed(&self) -> u64 {
        self.initial_seed
    }

    pub fn current_state(&self) -> u64 {
        self.state
    }

    pub fn step_count(&self) -> u64 {
        self.step_count
    }

    pub fn reset(&mut self) {
        self.state = self.initial_seed;
        self.step_count = 0;
    }

    pub fn restore_state(&mut self, state: u64) -> Result<(), FollowActionError> {
        if state == 0 {
            return Err(FollowActionError::InvalidPrngSeed);
        }
        self.state = state;
        Ok(())
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(SPLITMIX_INC);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(SPLITMIX_A);
        z = (z ^ (z >> 27)).wrapping_mul(SPLITMIX_B);
        self.step_count = self.step_count.wrapping_add(1);
        z ^ (z >> 31)
    }

    pub fn next_bounded_u32(&mut self, bound: u32) -> Result<u32, FollowActionError> {
        if bound == 0 {
            return Err(FollowActionError::ZeroTotalWeight);
        }
        Ok(((u128::from(self.next_u64()) * u128::from(bound)) >> 64) as u32)
    }

    pub fn next_weighted_index(&mut self, weights: &[u32]) -> Result<usize, FollowActionError> {
        let total = weights.iter().try_fold(0u64, |acc, &w| {
            acc.checked_add(u64::from(w))
                .ok_or(FollowActionError::ZeroTotalWeight)
        })?;
        if total == 0 {
            return Err(FollowActionError::ZeroTotalWeight);
        }
        let target = ((u128::from(self.next_u64()) * u128::from(total)) >> 64) as u64;
        let mut acc = 0u64;
        for (i, &w) in weights.iter().enumerate() {
            if w > 0 {
                acc = acc.saturating_add(u64::from(w));
                if target < acc {
                    return Ok(i);
                }
            }
        }
        Err(FollowActionError::ZeroTotalWeight)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizationBoundary {
    pub scheduled_tick: u64,
    pub delta_ticks: u64,
    pub aligned: bool,
    pub bar_index: u64,
    pub beat_index: u32,
    pub sample_offset: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BranchSelectionRecord {
    pub branch: FollowBranchId,
    pub selected_action: ClipFollowActionKind,
    pub roll: u32,
    pub total_weight: u32,
    pub weight_a: u32,
    pub weight_b: u32,
    pub prng_before: u64,
    pub prng_after: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowResolutionResult {
    pub source: SlotCoordinate,
    pub target: Option<SlotCoordinate>,
    pub action: ClipFollowActionKind,
    pub branch_record: BranchSelectionRecord,
    pub boundary: QuantizationBoundary,
    pub skipped_empty_slots: Vec<SlotCoordinate>,
    pub stopped_track: bool,
    pub retriggered_self: bool,
    pub scene_chain_triggered: Option<u32>,
    pub chain_depth: u32,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingFollowTransition {
    pub source: SlotCoordinate,
    pub target: Option<SlotCoordinate>,
    pub action: ClipFollowActionKind,
    pub branch: FollowBranchId,
    pub execute_at_tick: u64,
    pub stop_track: bool,
    pub chain_depth: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditEventKind {
    ClipStarted,
    ClipStopped,
    LoopCompleted,
    FollowActionQueued,
    FollowActionExecuted,
    EmptySlotSkipped,
    SceneChainTriggered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionAuditEvent {
    pub sequence_id: u64,
    pub event_tick: u64,
    pub kind: AuditEventKind,
    pub source: SlotCoordinate,
    pub target: Option<SlotCoordinate>,
    pub branch: Option<FollowBranchId>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowProbabilitySummary {
    pub total_evaluations: u64,
    pub branch_a_count: u64,
    pub branch_b_count: u64,
    pub stop_count: u64,
    pub retrigger_count: u64,
    pub skip_empty_count: u64,
    pub scene_chain_count: u64,
    pub action_histogram: BTreeMap<String, u64>,
    pub active_tracks: BTreeMap<u32, u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicStats {
    pub iterations: u64,
    pub branch_a_hits: u64,
    pub branch_b_hits: u64,
    pub expected_ratio_a_ppm: u64,
    pub actual_ratio_a_ppm: u64,
    pub abs_error_ppm: u64,
    pub within_tolerance: bool,
}

pub fn ticks_to_sample_offset(
    ticks: u64,
    ppq: u64,
    tempo_bpm_x100: u32,
    sample_rate_hz: u32,
) -> Result<u64, FollowActionError> {
    if ppq == 0 {
        return Err(FollowActionError::InvalidQuantizationGrid(String::from(
            "PPQ 不能为零",
        )));
    }
    if tempo_bpm_x100 < MIN_BPM_X100 || tempo_bpm_x100 > MAX_BPM_X100 {
        return Err(FollowActionError::InvalidTempoBpm(tempo_bpm_x100));
    }
    if sample_rate_hz < MIN_SAMPLE_RATE || sample_rate_hz > MAX_SAMPLE_RATE {
        return Err(FollowActionError::InvalidSampleRate(sample_rate_hz));
    }
    let num = u128::from(ticks)
        .checked_mul(u128::from(sample_rate_hz))
        .and_then(|v| v.checked_mul(6000))
        .ok_or_else(|| FollowActionError::InvalidTickPosition(String::from("采样偏移溢出")))?;
    let den = u128::from(ppq)
        .checked_mul(u128::from(tempo_bpm_x100))
        .ok_or_else(|| FollowActionError::InvalidTickPosition(String::from("分母溢出")))?;
    let offset = num / den;
    if offset > u128::from(u64::MAX) {
        return Err(FollowActionError::InvalidTickPosition(String::from(
            "采样偏移越界",
        )));
    }
    Ok(offset as u64)
}

pub fn fnv1a_hex(input: &str) -> String {
    let mut hash = FNV1A_OFFSET;
    for &b in input.as_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    format!("{:016x}", hash)
}

#[derive(Debug, Clone)]
pub struct FollowActionEngine {
    config: GridConfig,
    slots: BTreeMap<SlotCoordinate, ClipSlotSpec>,
    scene_chains: BTreeMap<u32, SceneChainRule>,
    active_track_slots: BTreeMap<u32, u32>,
    pending_transitions: BTreeMap<u32, PendingFollowTransition>,
    loop_counters: BTreeMap<SlotCoordinate, u32>,
    active_scene: u32,
    ping_pong_direction: i8,
    current_tick: u64,
    prng: DeterministicPrng,
    prng_snapshot_stack: Vec<u64>,
    audit_log: Vec<TransitionAuditEvent>,
    next_audit_seq: u64,
    total_evaluations: u64,
    branch_a_count: u64,
    branch_b_count: u64,
    stop_count: u64,
    retrigger_count: u64,
    skip_empty_count: u64,
    scene_chain_count: u64,
    action_histogram: BTreeMap<String, u64>,
}

impl FollowActionEngine {
    pub fn new(config: GridConfig, seed: u64) -> Result<Self, FollowActionError> {
        config.validate()?;
        Ok(Self {
            config,
            slots: BTreeMap::new(),
            scene_chains: BTreeMap::new(),
            active_track_slots: BTreeMap::new(),
            pending_transitions: BTreeMap::new(),
            loop_counters: BTreeMap::new(),
            active_scene: 0,
            ping_pong_direction: 1,
            current_tick: 0,
            prng: DeterministicPrng::from_seed(seed)?,
            prng_snapshot_stack: Vec::new(),
            audit_log: Vec::new(),
            next_audit_seq: 1,
            total_evaluations: 0,
            branch_a_count: 0,
            branch_b_count: 0,
            stop_count: 0,
            retrigger_count: 0,
            skip_empty_count: 0,
            scene_chain_count: 0,
            action_histogram: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> GridConfig {
        self.config
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn active_scene(&self) -> u32 {
        self.active_scene
    }

    pub fn ping_pong_direction(&self) -> i8 {
        self.ping_pong_direction
    }

    pub fn prng_state(&self) -> u64 {
        self.prng.current_state()
    }

    pub fn audit_log(&self) -> &[TransitionAuditEvent] {
        &self.audit_log
    }

    pub fn active_slot_on_track(&self, track_index: u32) -> Option<u32> {
        self.active_track_slots.get(&track_index).copied()
    }

    pub fn push_prng_snapshot(&mut self) {
        self.prng_snapshot_stack.push(self.prng.current_state());
    }

    pub fn pop_prng_snapshot(&mut self) -> Result<u64, FollowActionError> {
        let saved = self.prng_snapshot_stack.pop().ok_or_else(|| {
            FollowActionError::SerializationError(String::from("随机数快照栈为空"))
        })?;
        self.prng.restore_state(saved)?;
        Ok(saved)
    }

    fn validate_coord(&self, coord: SlotCoordinate) -> Result<(), FollowActionError> {
        if coord.track_index >= self.config.track_count {
            return Err(FollowActionError::TrackOutOfBounds {
                track_index: coord.track_index,
                limit: self.config.track_count,
            });
        }
        if coord.scene_index >= self.config.scene_count {
            return Err(FollowActionError::SceneOutOfBounds {
                scene_index: coord.scene_index,
                limit: self.config.scene_count,
            });
        }
        Ok(())
    }

    fn record_audit(
        &mut self,
        event_tick: u64,
        kind: AuditEventKind,
        source: SlotCoordinate,
        target: Option<SlotCoordinate>,
        branch: Option<FollowBranchId>,
        detail: String,
    ) -> Result<(), FollowActionError> {
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            return Err(FollowActionError::AuditLogCapacityExceeded {
                limit: MAX_AUDIT_ENTRIES,
            });
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(TransitionAuditEvent {
            sequence_id: seq,
            event_tick,
            kind,
            source,
            target,
            branch,
            detail,
        });
        Ok(())
    }

    pub fn register_slot(&mut self, spec: ClipSlotSpec) -> Result<(), FollowActionError> {
        self.validate_coord(spec.coord)?;
        spec.follow_rule.validate()?;
        for action in [
            spec.follow_rule.branch_a.kind,
            spec.follow_rule.branch_b.kind,
        ] {
            if let ClipFollowActionKind::JumpToScene(i) | ClipFollowActionKind::JumpToSlot(i) =
                action
            {
                if i >= self.config.scene_count {
                    return Err(FollowActionError::SceneOutOfBounds {
                        scene_index: i,
                        limit: self.config.scene_count,
                    });
                }
            }
        }
        self.slots.insert(spec.coord, spec);
        Ok(())
    }

    pub fn is_slot_occupied(&self, coord: SlotCoordinate) -> bool {
        self.slots
            .get(&coord)
            .map(|s| s.occupied && s.state != ClipSlotState::Disabled)
            .unwrap_or(false)
    }

    pub fn occupied_scenes_on_track(&self, track_index: u32) -> Vec<u32> {
        (0..self.config.scene_count)
            .filter(|&s| self.is_slot_occupied(SlotCoordinate::new(track_index, s)))
            .collect()
    }

    pub fn register_scene_chain(&mut self, rule: SceneChainRule) -> Result<(), FollowActionError> {
        rule.validate(self.config.scene_count)?;
        if self.scene_chains.contains_key(&rule.source_scene) {
            return Err(FollowActionError::DuplicateSceneChainRule {
                scene_index: rule.source_scene,
            });
        }
        self.scene_chains.insert(rule.source_scene, rule);
        Ok(())
    }

    pub fn start_clip(
        &mut self,
        coord: SlotCoordinate,
        tick: u64,
    ) -> Result<(), FollowActionError> {
        self.validate_coord(coord)?;
        if let Some(prev) = self.active_track_slots.get(&coord.track_index).copied() {
            if prev != coord.scene_index {
                let prev_coord = SlotCoordinate::new(coord.track_index, prev);
                if let Some(ps) = self.slots.get_mut(&prev_coord) {
                    if ps.state.can_transition_to(ClipSlotState::Stopped) {
                        ps.state = ClipSlotState::Stopped;
                    }
                }
            }
        }
        let slot = self
            .slots
            .get_mut(&coord)
            .ok_or(FollowActionError::SlotNotFound {
                track_index: coord.track_index,
                scene_index: coord.scene_index,
            })?;
        if !slot.occupied {
            return Err(FollowActionError::SlotNotFound {
                track_index: coord.track_index,
                scene_index: coord.scene_index,
            });
        }
        if !slot.state.can_transition_to(ClipSlotState::Playing) {
            return Err(FollowActionError::InvalidStateTransition {
                from: String::from(slot.state.label()),
                to: String::from(ClipSlotState::Playing.label()),
            });
        }
        slot.state = ClipSlotState::Playing;
        self.active_track_slots
            .insert(coord.track_index, coord.scene_index);
        self.loop_counters.insert(coord, 0);
        self.current_tick = self.current_tick.max(tick);
        self.record_audit(
            tick,
            AuditEventKind::ClipStarted,
            coord,
            None,
            None,
            format!("启动片段 {}", coord.scene_index),
        )
    }

    pub fn stop_track(&mut self, track_index: u32, tick: u64) -> Result<(), FollowActionError> {
        if track_index >= self.config.track_count {
            return Err(FollowActionError::TrackOutOfBounds {
                track_index,
                limit: self.config.track_count,
            });
        }
        if let Some(prev) = self.active_track_slots.remove(&track_index) {
            let coord = SlotCoordinate::new(track_index, prev);
            if let Some(slot) = self.slots.get_mut(&coord) {
                slot.state = ClipSlotState::Stopped;
            }
            self.record_audit(
                tick,
                AuditEventKind::ClipStopped,
                coord,
                None,
                None,
                format!("停止轨道 {}", track_index),
            )?;
        }
        self.pending_transitions.remove(&track_index);
        Ok(())
    }

    pub fn compute_quantization_boundary(
        &self,
        current_tick: u64,
        grid: QuantizationGrid,
    ) -> Result<QuantizationBoundary, FollowActionError> {
        let step = grid.ticks_per_grid(self.config.ppq, self.config.beats_per_bar)?;
        let bar = self
            .config
            .ppq
            .checked_mul(u64::from(self.config.beats_per_bar))
            .ok_or_else(|| FollowActionError::InvalidQuantizationGrid(String::from("小节溢出")))?;
        let scheduled_tick = if step == 0 || current_tick % step == 0 {
            current_tick
        } else {
            current_tick
                .checked_add(step - (current_tick % step))
                .ok_or_else(|| FollowActionError::InvalidTickPosition(String::from("量化溢出")))?
        };
        let delta_ticks = scheduled_tick.saturating_sub(current_tick);
        let sample_offset = ticks_to_sample_offset(
            scheduled_tick,
            self.config.ppq,
            self.config.tempo_bpm_x100,
            self.config.sample_rate_hz,
        )?;
        Ok(QuantizationBoundary {
            scheduled_tick,
            delta_ticks,
            aligned: delta_ticks == 0,
            bar_index: scheduled_tick / bar,
            beat_index: ((scheduled_tick % bar) / self.config.ppq) as u32,
            sample_offset,
        })
    }

    pub fn select_branch(
        rule: &FollowActionRule,
        prng: &mut DeterministicPrng,
    ) -> Result<BranchSelectionRecord, FollowActionError> {
        let total_weight = rule.total_weight()?;
        let weight_a = rule.branch_a.effective_weight();
        let weight_b = rule.branch_b.effective_weight();
        let prng_before = prng.current_state();
        let roll = prng.next_bounded_u32(total_weight)?;
        let prng_after = prng.current_state();
        let (branch, selected_action) = if roll < weight_a {
            (FollowBranchId::BranchA, rule.branch_a.kind)
        } else {
            (FollowBranchId::BranchB, rule.branch_b.kind)
        };
        Ok(BranchSelectionRecord {
            branch,
            selected_action,
            roll,
            total_weight,
            weight_a,
            weight_b,
            prng_before,
            prng_after,
        })
    }

    fn step_with_policy(
        &self,
        track: u32,
        start: u32,
        dir: i64,
        policy: EmptySlotPolicy,
    ) -> (Option<SlotCoordinate>, Vec<SlotCoordinate>, bool) {
        let count = i64::from(self.config.scene_count);
        let mut skipped = Vec::new();
        let mut cursor = i64::from(start);
        for _ in 0..self.config.scene_count {
            let next = cursor + dir;
            if next < 0 || next >= count {
                match policy {
                    EmptySlotPolicy::SkipEmptyWrap => cursor = if next < 0 { count - 1 } else { 0 },
                    EmptySlotPolicy::SkipEmptyClamp | EmptySlotPolicy::StopOnEmpty => {
                        return (None, skipped, true);
                    }
                    EmptySlotPolicy::TreatEmptyAsSelf | EmptySlotPolicy::FallbackPlayAgain => {
                        return (Some(SlotCoordinate::new(track, start)), skipped, false);
                    }
                }
            } else {
                cursor = next;
            }
            let cand = SlotCoordinate::new(track, cursor as u32);
            if self.is_slot_occupied(cand) {
                return (Some(cand), skipped, false);
            }
            skipped.push(cand);
            match policy {
                EmptySlotPolicy::StopOnEmpty => return (None, skipped, true),
                EmptySlotPolicy::TreatEmptyAsSelf | EmptySlotPolicy::FallbackPlayAgain => {
                    return (Some(SlotCoordinate::new(track, start)), skipped, false);
                }
                EmptySlotPolicy::SkipEmptyWrap | EmptySlotPolicy::SkipEmptyClamp => {}
            }
        }
        match policy {
            EmptySlotPolicy::FallbackPlayAgain | EmptySlotPolicy::TreatEmptyAsSelf => {
                (Some(SlotCoordinate::new(track, start)), skipped, false)
            }
            _ => (None, skipped, true),
        }
    }

    fn fallback_from_empty(
        &self,
        source: SlotCoordinate,
        target: SlotCoordinate,
        step_dir: i64,
        policy: EmptySlotPolicy,
    ) -> (Option<SlotCoordinate>, Vec<SlotCoordinate>, bool, bool) {
        let mut skipped = vec![target];
        match policy {
            EmptySlotPolicy::StopOnEmpty => (None, skipped, true, false),
            EmptySlotPolicy::SkipEmptyWrap | EmptySlotPolicy::SkipEmptyClamp => {
                let (t, mut rest, stopped) =
                    self.step_with_policy(source.track_index, target.scene_index, step_dir, policy);
                skipped.append(&mut rest);
                (t, skipped, stopped, t == Some(source))
            }
            EmptySlotPolicy::TreatEmptyAsSelf | EmptySlotPolicy::FallbackPlayAgain => {
                (Some(source), skipped, false, true)
            }
        }
    }

    pub fn resolve_action_target(
        &self,
        source: SlotCoordinate,
        action: ClipFollowActionKind,
        policy: EmptySlotPolicy,
        prng: &mut DeterministicPrng,
    ) -> Result<(Option<SlotCoordinate>, Vec<SlotCoordinate>, bool, bool), FollowActionError> {
        self.validate_coord(source)?;
        match action {
            ClipFollowActionKind::None => Ok((None, Vec::new(), false, false)),
            ClipFollowActionKind::Stop => Ok((None, Vec::new(), true, false)),
            ClipFollowActionKind::PlayAgain => Ok((Some(source), Vec::new(), false, true)),
            ClipFollowActionKind::Previous => {
                let (t, sk, s) =
                    self.step_with_policy(source.track_index, source.scene_index, -1, policy);
                Ok((t, sk, s, t == Some(source)))
            }
            ClipFollowActionKind::Next => {
                let (t, sk, s) =
                    self.step_with_policy(source.track_index, source.scene_index, 1, policy);
                Ok((t, sk, s, t == Some(source)))
            }
            ClipFollowActionKind::First => {
                let first = SlotCoordinate::new(source.track_index, 0);
                if self.is_slot_occupied(first) {
                    Ok((Some(first), Vec::new(), false, first == source))
                } else {
                    Ok(self.fallback_from_empty(source, first, 1, policy))
                }
            }
            ClipFollowActionKind::Last => {
                let last = SlotCoordinate::new(source.track_index, self.config.scene_count - 1);
                if self.is_slot_occupied(last) {
                    Ok((Some(last), Vec::new(), false, last == source))
                } else {
                    Ok(self.fallback_from_empty(source, last, -1, policy))
                }
            }
            ClipFollowActionKind::Any | ClipFollowActionKind::Other => {
                let cands: Vec<u32> = self
                    .occupied_scenes_on_track(source.track_index)
                    .into_iter()
                    .filter(|&s| action == ClipFollowActionKind::Any || s != source.scene_index)
                    .collect();
                if cands.is_empty() {
                    return match policy {
                        EmptySlotPolicy::FallbackPlayAgain | EmptySlotPolicy::TreatEmptyAsSelf => {
                            Ok((Some(source), Vec::new(), false, true))
                        }
                        _ => Ok((None, Vec::new(), true, false)),
                    };
                }
                let chosen = SlotCoordinate::new(
                    source.track_index,
                    cands[prng.next_bounded_u32(cands.len() as u32)? as usize],
                );
                Ok((Some(chosen), Vec::new(), false, chosen == source))
            }
            ClipFollowActionKind::JumpToScene(idx) | ClipFollowActionKind::JumpToSlot(idx) => {
                if idx >= self.config.scene_count {
                    return Err(FollowActionError::SceneOutOfBounds {
                        scene_index: idx,
                        limit: self.config.scene_count,
                    });
                }
                let target = SlotCoordinate::new(source.track_index, idx);
                if self.is_slot_occupied(target) {
                    Ok((Some(target), Vec::new(), false, target == source))
                } else {
                    Ok(self.fallback_from_empty(source, target, 1, policy))
                }
            }
        }
    }

    pub fn evaluate_scene_chain(
        &mut self,
        source_scene: u32,
        current_tick: u64,
        completed_loops: u32,
    ) -> Result<Option<(u32, QuantizationBoundary)>, FollowActionError> {
        if source_scene >= self.config.scene_count {
            return Err(FollowActionError::SceneOutOfBounds {
                scene_index: source_scene,
                limit: self.config.scene_count,
            });
        }
        let rule = match self.scene_chains.get(&source_scene) {
            Some(r) if r.enabled && completed_loops >= r.trigger_after_loops => r.clone(),
            _ => return Ok(None),
        };
        let target_scene = match rule.mode {
            SceneChainMode::AdvanceNext => {
                if source_scene + 1 < self.config.scene_count {
                    source_scene + 1
                } else {
                    0
                }
            }
            SceneChainMode::JumpSpecific(t) => t,
            SceneChainMode::WrapFirst => 0,
            SceneChainMode::PingPong => {
                if self.config.scene_count == 1 {
                    0
                } else if self.ping_pong_direction >= 0 {
                    if source_scene + 1 < self.config.scene_count {
                        source_scene + 1
                    } else {
                        self.ping_pong_direction = -1;
                        source_scene - 1
                    }
                } else if source_scene > 0 {
                    source_scene - 1
                } else {
                    self.ping_pong_direction = 1;
                    source_scene + 1
                }
            }
            SceneChainMode::StopAll => {
                for t in 0..self.config.track_count {
                    self.stop_track(t, current_tick)?;
                }
                self.scene_chain_count = self.scene_chain_count.saturating_add(1);
                return Ok(None);
            }
            SceneChainMode::HoldCurrent => source_scene,
        };
        let boundary = self.compute_quantization_boundary(current_tick, rule.quantization)?;
        self.active_scene = target_scene;
        self.scene_chain_count = self.scene_chain_count.saturating_add(1);
        self.record_audit(
            boundary.scheduled_tick,
            AuditEventKind::SceneChainTriggered,
            SlotCoordinate::new(0, source_scene),
            Some(SlotCoordinate::new(0, target_scene)),
            None,
            format!("场景链 {} -> {}", source_scene, target_scene),
        )?;
        Ok(Some((target_scene, boundary)))
    }

    pub fn evaluate_clip_trigger(
        &mut self,
        source: SlotCoordinate,
        current_tick: u64,
        completed_loops: u32,
        chain_depth: u32,
    ) -> Result<FollowResolutionResult, FollowActionError> {
        self.validate_coord(source)?;
        if chain_depth >= self.config.max_chain_depth {
            return Err(FollowActionError::MaxChainDepthExceeded {
                depth: chain_depth,
                limit: self.config.max_chain_depth,
            });
        }
        let rule = self
            .slots
            .get(&source)
            .ok_or(FollowActionError::SlotNotFound {
                track_index: source.track_index,
                scene_index: source.scene_index,
            })?
            .follow_rule;
        let boundary = self.compute_quantization_boundary(current_tick, rule.quantization)?;
        let noop_record = BranchSelectionRecord {
            branch: FollowBranchId::BranchA,
            selected_action: ClipFollowActionKind::None,
            roll: 0,
            total_weight: 0,
            weight_a: 0,
            weight_b: 0,
            prng_before: self.prng.current_state(),
            prng_after: self.prng.current_state(),
        };
        if !rule.enabled {
            return Ok(FollowResolutionResult {
                source,
                target: None,
                action: ClipFollowActionKind::None,
                branch_record: noop_record,
                boundary,
                skipped_empty_slots: Vec::new(),
                stopped_track: false,
                retriggered_self: false,
                scene_chain_triggered: None,
                chain_depth,
                reason: String::from("跟随动作未启用"),
            });
        }
        if let FollowTriggerMode::LoopCount(req) = rule.trigger_mode {
            if completed_loops < req {
                return Ok(FollowResolutionResult {
                    source,
                    target: None,
                    action: ClipFollowActionKind::None,
                    branch_record: noop_record,
                    boundary,
                    skipped_empty_slots: Vec::new(),
                    stopped_track: false,
                    retriggered_self: false,
                    scene_chain_triggered: None,
                    chain_depth,
                    reason: format!("循环未达标：{}/{}", completed_loops, req),
                });
            }
        }
        let branch_record = Self::select_branch(&rule, &mut self.prng)?;
        let mut tmp_prng = DeterministicPrng::from_seed(self.prng.current_state())?;
        let (target, skipped_empty_slots, stopped_track, retriggered_self) = self
            .resolve_action_target(
                source,
                branch_record.selected_action,
                rule.empty_policy,
                &mut tmp_prng,
            )?;
        let _ = self.prng.restore_state(tmp_prng.current_state());

        self.total_evaluations = self.total_evaluations.saturating_add(1);
        match branch_record.branch {
            FollowBranchId::BranchA => self.branch_a_count = self.branch_a_count.saturating_add(1),
            FollowBranchId::BranchB => self.branch_b_count = self.branch_b_count.saturating_add(1),
        }
        if stopped_track {
            self.stop_count = self.stop_count.saturating_add(1);
        }
        if retriggered_self {
            self.retrigger_count = self.retrigger_count.saturating_add(1);
        }
        self.skip_empty_count = self
            .skip_empty_count
            .saturating_add(skipped_empty_slots.len() as u64);
        let entry = self
            .action_histogram
            .entry(branch_record.selected_action.label())
            .or_insert(0);
        *entry = entry.saturating_add(1);

        let scene_chain_triggered = if rule.linked_scene_chain {
            self.evaluate_scene_chain(source.scene_index, boundary.scheduled_tick, completed_loops)?
                .map(|(s, _)| s)
        } else {
            None
        };
        let pending = PendingFollowTransition {
            source,
            target,
            action: branch_record.selected_action,
            branch: branch_record.branch,
            execute_at_tick: boundary.scheduled_tick,
            stop_track: stopped_track,
            chain_depth: chain_depth.saturating_add(1),
        };
        self.pending_transitions.insert(source.track_index, pending);
        self.record_audit(
            current_tick,
            AuditEventKind::FollowActionQueued,
            source,
            target,
            Some(branch_record.branch),
            format!(
                "排队 {} 至 tick {}",
                branch_record.selected_action.label(),
                boundary.scheduled_tick
            ),
        )?;
        Ok(FollowResolutionResult {
            source,
            target,
            action: branch_record.selected_action,
            branch_record,
            boundary,
            skipped_empty_slots,
            stopped_track,
            retriggered_self,
            scene_chain_triggered,
            chain_depth,
            reason: String::from("跟随动作解析成功"),
        })
    }

    pub fn advance_tick(
        &mut self,
        target_tick: u64,
    ) -> Result<Vec<PendingFollowTransition>, FollowActionError> {
        if target_tick < self.current_tick {
            return Err(FollowActionError::InvalidTickPosition(format!(
                "目标 tick {} 小于当前 tick {}",
                target_tick, self.current_tick
            )));
        }
        let keys: Vec<u32> = self.pending_transitions.keys().copied().collect();
        let mut ready = Vec::new();
        for t in keys {
            if let Some(p) = self.pending_transitions.get(&t) {
                if p.execute_at_tick <= target_tick {
                    if let Some(rem) = self.pending_transitions.remove(&t) {
                        ready.push(rem);
                    }
                }
            }
        }
        for tr in &ready {
            if tr.stop_track {
                self.stop_track(tr.source.track_index, tr.execute_at_tick)?;
            } else if let Some(tgt) = tr.target {
                self.start_clip(tgt, tr.execute_at_tick)?;
            }
            self.record_audit(
                tr.execute_at_tick,
                AuditEventKind::FollowActionExecuted,
                tr.source,
                tr.target,
                Some(tr.branch),
                format!("执行 {}", tr.action.label()),
            )?;
        }
        self.current_tick = target_tick;
        Ok(ready)
    }

    pub fn simulate_distribution(
        &self,
        source: SlotCoordinate,
        iterations: u64,
        tolerance_ppm: u64,
    ) -> Result<DeterministicStats, FollowActionError> {
        self.validate_coord(source)?;
        if iterations == 0 {
            return Err(FollowActionError::InvalidLoopCount(0));
        }
        let rule = self
            .slots
            .get(&source)
            .ok_or(FollowActionError::SlotNotFound {
                track_index: source.track_index,
                scene_index: source.scene_index,
            })?
            .follow_rule;
        let total = rule.total_weight()?;
        let weight_a = rule.branch_a.effective_weight();
        let mut sim = self.prng.clone();
        let (mut ha, mut hb) = (0u64, 0u64);
        for _ in 0..iterations {
            match Self::select_branch(&rule, &mut sim)?.branch {
                FollowBranchId::BranchA => ha = ha.saturating_add(1),
                FollowBranchId::BranchB => hb = hb.saturating_add(1),
            }
        }
        let expected_ratio_a_ppm =
            ((u128::from(weight_a) * u128::from(PPM_SCALE)) / u128::from(total)) as u64;
        let actual_ratio_a_ppm =
            ((u128::from(ha) * u128::from(PPM_SCALE)) / u128::from(iterations)) as u64;
        let abs_error_ppm = expected_ratio_a_ppm.abs_diff(actual_ratio_a_ppm);
        Ok(DeterministicStats {
            iterations,
            branch_a_hits: ha,
            branch_b_hits: hb,
            expected_ratio_a_ppm,
            actual_ratio_a_ppm,
            abs_error_ppm,
            within_tolerance: abs_error_ppm <= tolerance_ppm,
        })
    }

    pub fn detect_potential_cycles(&self, track_index: u32) -> Vec<Vec<SlotCoordinate>> {
        let mut cycles = Vec::new();
        let mut visited = BTreeSet::new();
        for s in 0..self.config.scene_count {
            let start = SlotCoordinate::new(track_index, s);
            if self.is_slot_occupied(start) && !visited.contains(&start) {
                let mut path = Vec::new();
                let mut on_path = BTreeSet::new();
                self.dfs_cycles(start, &mut path, &mut on_path, &mut visited, &mut cycles);
            }
        }
        cycles
    }

    fn dfs_cycles(
        &self,
        node: SlotCoordinate,
        path: &mut Vec<SlotCoordinate>,
        on_path: &mut BTreeSet<SlotCoordinate>,
        visited: &mut BTreeSet<SlotCoordinate>,
        cycles: &mut Vec<Vec<SlotCoordinate>>,
    ) {
        visited.insert(node);
        on_path.insert(node);
        path.push(node);
        if let Some(slot) = self.slots.get(&node) {
            if slot.follow_rule.enabled {
                for br in [slot.follow_rule.branch_a, slot.follow_rule.branch_b] {
                    if !br.enabled || br.weight == 0 {
                        continue;
                    }
                    let next = match br.kind {
                        ClipFollowActionKind::Next
                            if node.scene_index + 1 < self.config.scene_count =>
                        {
                            Some(SlotCoordinate::new(node.track_index, node.scene_index + 1))
                        }
                        ClipFollowActionKind::Previous => node
                            .scene_index
                            .checked_sub(1)
                            .map(|s| SlotCoordinate::new(node.track_index, s)),
                        ClipFollowActionKind::First => {
                            Some(SlotCoordinate::new(node.track_index, 0))
                        }
                        ClipFollowActionKind::Last => Some(SlotCoordinate::new(
                            node.track_index,
                            self.config.scene_count - 1,
                        )),
                        ClipFollowActionKind::JumpToSlot(s)
                        | ClipFollowActionKind::JumpToScene(s)
                            if s < self.config.scene_count =>
                        {
                            Some(SlotCoordinate::new(node.track_index, s))
                        }
                        ClipFollowActionKind::PlayAgain => Some(node),
                        _ => None,
                    };
                    if let Some(n) = next {
                        if self.is_slot_occupied(n) {
                            if on_path.contains(&n) {
                                if let Some(pos) = path.iter().position(|c| *c == n) {
                                    cycles.push(path[pos..].to_vec());
                                }
                            } else if !visited.contains(&n) {
                                self.dfs_cycles(n, path, on_path, visited, cycles);
                            }
                        }
                    }
                }
            }
        }
        path.pop();
        on_path.remove(&node);
    }

    pub fn build_summary(&self) -> FollowProbabilitySummary {
        FollowProbabilitySummary {
            total_evaluations: self.total_evaluations,
            branch_a_count: self.branch_a_count,
            branch_b_count: self.branch_b_count,
            stop_count: self.stop_count,
            retrigger_count: self.retrigger_count,
            skip_empty_count: self.skip_empty_count,
            scene_chain_count: self.scene_chain_count,
            action_histogram: self.action_histogram.clone(),
            active_tracks: self.active_track_slots.clone(),
        }
    }

    fn canonical_body(&self) -> String {
        let mut lines = vec![
            format!("schema={}", SNAPSHOT_MAGIC),
            format!("track_count={}", self.config.track_count),
            format!("scene_count={}", self.config.scene_count),
            format!("ppq={}", self.config.ppq),
            format!("beats_per_bar={}", self.config.beats_per_bar),
            format!("tempo_bpm_x100={}", self.config.tempo_bpm_x100),
            format!("sample_rate_hz={}", self.config.sample_rate_hz),
            format!("active_scene={}", self.active_scene),
            format!("current_tick={}", self.current_tick),
            format!("prng_seed={}", self.prng.initial_seed()),
            format!("prng_state={}", self.prng.current_state()),
            format!("total_evaluations={}", self.total_evaluations),
        ];
        for (c, s) in &self.slots {
            lines.push(format!(
                "slot={},{},{},{},{}",
                c.track_index,
                c.scene_index,
                u8::from(s.occupied),
                s.length_ticks,
                s.state.label()
            ));
        }
        for (sc, r) in &self.scene_chains {
            lines.push(format!(
                "scene_chain={},{},{}",
                sc,
                r.trigger_after_loops,
                r.mode.label()
            ));
        }
        lines.join("\n")
    }

    pub fn encode_canonical_snapshot(&self) -> String {
        let body = self.canonical_body();
        format!("{}\nchecksum={}\n", body, fnv1a_hex(&body))
    }

    pub fn verify_canonical_snapshot(
        payload: &str,
    ) -> Result<BTreeMap<String, String>, FollowActionError> {
        let mut body_lines = Vec::new();
        let mut expected = None;
        let mut parsed = BTreeMap::new();
        for line in payload.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if let Some(cs) = line.strip_prefix("checksum=") {
                expected = Some(String::from(cs));
            } else {
                body_lines.push(line);
                if let Some((k, v)) = line.split_once('=') {
                    if !k.starts_with("slot") && !k.starts_with("scene_chain") {
                        parsed.insert(String::from(k), String::from(v));
                    }
                }
            }
        }
        let exp = expected.ok_or_else(|| {
            FollowActionError::SerializationError(String::from("快照缺少 checksum 字段"))
        })?;
        let actual = fnv1a_hex(&body_lines.join("\n"));
        if exp != actual {
            return Err(FollowActionError::ChecksumMismatch {
                expected: exp,
                actual,
            });
        }
        let schema = parsed.get("schema").map(String::as_str).unwrap_or("");
        if schema != SNAPSHOT_MAGIC {
            return Err(FollowActionError::SerializationError(format!(
                "快照协议版本不兼容：{}",
                schema
            )));
        }
        Ok(parsed)
    }
}

#[cfg(test)]
mod tests;
