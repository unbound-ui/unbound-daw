use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION: u16 = 1;
pub const LIVE_SETLIST_EXT_KEY: &str = "live_setlist_engine_v1";
pub const HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY: &str = "hardware_redundancy_failover_v1";
pub const LIVE_PERFORMANCE_BRIDGE_EXT_KEY: &str = "live_performance_bridge_v1";
pub const MAX_SETLIST_SONGS: usize = 50;
pub const MAX_TOPOLOGY_NODES: usize = 4;
pub const DEFAULT_FAILOVER_RAMP_MS_X100: u32 = 800;
pub const MIN_BPM_MILLIES: u32 = 20_000;
pub const MAX_BPM_MILLIES: u32 = 400_000;
pub const MAX_PRELOAD_PERMILLE: u16 = 1_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LivePerformanceBridgeError {
    UnsupportedSchemaVersion {
        found: u16,
        expected: u16,
    },
    EmptyIdentifier {
        field: &'static str,
    },
    SetlistTooLarge {
        count: usize,
        max: usize,
    },
    DuplicateSongId {
        song_id: String,
    },
    InvalidBpm {
        song_id: String,
        bpm_millies: u32,
    },
    InvalidTimeSignature {
        song_id: String,
        numerator: u8,
        denominator: u8,
    },
    InvalidCueRange {
        song_id: String,
        cue_id: String,
        start_tick: u64,
        end_tick: u64,
    },
    DuplicateCueId {
        song_id: String,
        cue_id: String,
    },
    InvalidPreloadProgress {
        progress_permille: u16,
    },
    IndexOutOfBounds {
        index: usize,
        len: usize,
    },
    EmptyTopology,
    TopologyNodeLimitExceeded {
        count: usize,
        max: usize,
    },
    DuplicateNodeId {
        node_id: String,
    },
    InvalidNodeAudioSpec {
        node_id: String,
        reason: String,
    },
    InvalidWatchdogPolicy {
        reason: String,
    },
    MissingNode {
        node_id: String,
    },
    NodeNotPromotable {
        node_id: String,
        role: NodeRole,
    },
    InvalidFailoverRamp {
        ramp_ms_x100: u32,
    },
    JsonParseError {
        detail: String,
    },
    MissingField {
        field: &'static str,
    },
    InvalidFieldType {
        field: &'static str,
        expected: &'static str,
    },
    InvalidEnumValue {
        field: &'static str,
        value: String,
    },
}

impl fmt::Display for LivePerformanceBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { found, expected } => {
                write!(f, "不支持的架构版本：{found}，期望版本：{expected}")
            }
            Self::EmptyIdentifier { field } => write!(f, "标识字段不能为空：{field}"),
            Self::SetlistTooLarge { count, max } => {
                write!(f, "演出曲目数量超限：当前 {count} 首，上限 {max} 首")
            }
            Self::DuplicateSongId { song_id } => write!(f, "存在重复曲目标识：{song_id}"),
            Self::InvalidBpm {
                song_id,
                bpm_millies,
            } => write!(f, "曲目 {song_id} 的速度值无效：{bpm_millies}"),
            Self::InvalidTimeSignature {
                song_id,
                numerator,
                denominator,
            } => write!(f, "曲目 {song_id} 的拍号无效：{numerator}/{denominator}"),
            Self::InvalidCueRange {
                song_id,
                cue_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "曲目 {song_id} 的段落标记 {cue_id} 区间无效：{start_tick}..{end_tick}"
            ),
            Self::DuplicateCueId { song_id, cue_id } => {
                write!(f, "曲目 {song_id} 存在重复段落标记：{cue_id}")
            }
            Self::InvalidPreloadProgress { progress_permille } => {
                write!(f, "预加载进度超出范围：{progress_permille}（上限 1000）")
            }
            Self::IndexOutOfBounds { index, len } => {
                write!(f, "曲目索引越界：{index}，当前曲目总数：{len}")
            }
            Self::EmptyTopology => write!(f, "冗余拓扑至少需要包含一个节点"),
            Self::TopologyNodeLimitExceeded { count, max } => {
                write!(f, "冗余拓扑节点数量超限：当前 {count} 个，上限 {max} 个")
            }
            Self::DuplicateNodeId { node_id } => write!(f, "存在重复冗余节点标识：{node_id}"),
            Self::InvalidNodeAudioSpec { node_id, reason } => {
                write!(f, "节点 {node_id} 音频规格无效：{reason}")
            }
            Self::InvalidWatchdogPolicy { reason } => write!(f, "看门狗策略无效：{reason}"),
            Self::MissingNode { node_id } => write!(f, "未找到冗余节点：{node_id}"),
            Self::NodeNotPromotable { node_id, role } => {
                write!(f, "节点 {node_id}（{}）不可提升为活跃主控", role.label_zh())
            }
            Self::InvalidFailoverRamp { ramp_ms_x100 } => {
                write!(f, "倒换交叉淡化斜坡时长必须大于 0：{ramp_ms_x100}")
            }
            Self::JsonParseError { detail } => write!(f, "JSON 解析失败：{detail}"),
            Self::MissingField { field } => write!(f, "缺少必填字段：{field}"),
            Self::InvalidFieldType { field, expected } => {
                write!(f, "字段 {field} 类型无效，期望类型：{expected}")
            }
            Self::InvalidEnumValue { field, value } => {
                write!(f, "字段 {field} 枚举值无效：{value}")
            }
        }
    }
}

impl Error for LivePerformanceBridgeError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SongTransitionMode {
    Immediate,
    BarQuantized,
    EndOfSection,
    EndOfSong,
    ManualArmOnly,
}

impl SongTransitionMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Immediate => "immediate",
            Self::BarQuantized => "bar_quantized",
            Self::EndOfSection => "end_of_section",
            Self::EndOfSong => "end_of_song",
            Self::ManualArmOnly => "manual_arm_only",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "immediate" => Some(Self::Immediate),
            "bar_quantized" => Some(Self::BarQuantized),
            "end_of_section" => Some(Self::EndOfSection),
            "end_of_song" => Some(Self::EndOfSong),
            "manual_arm_only" => Some(Self::ManualArmOnly),
            _ => None,
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即切换",
            Self::BarQuantized => "小节边界切换",
            Self::EndOfSection => "段落结束切换",
            Self::EndOfSong => "曲目结束切换",
            Self::ManualArmOnly => "仅手动确认切换",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreloadSlotState {
    Empty,
    Preloading { progress_permille: u16 },
    Ready,
    Active,
    Cooldown,
    Failed { code: u16 },
}

impl PreloadSlotState {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Empty => "未加载",
            Self::Preloading { .. } => "预加载中",
            Self::Ready => "已就绪",
            Self::Active => "演出中",
            Self::Cooldown => "冷却回收",
            Self::Failed { .. } => "加载失败",
        }
    }

    pub const fn kind_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Preloading { .. } => "preloading",
            Self::Ready => "ready",
            Self::Active => "active",
            Self::Cooldown => "cooldown",
            Self::Failed { .. } => "failed",
        }
    }

    pub fn validate(self) -> Result<(), LivePerformanceBridgeError> {
        if let Self::Preloading { progress_permille } = self
            && progress_permille > MAX_PRELOAD_PERMILLE
        {
            return Err(LivePerformanceBridgeError::InvalidPreloadProgress { progress_permille });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum NodeRole {
    Primary,
    HotStandby,
    ColdSpare,
    Observer,
}

impl NodeRole {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::HotStandby => "hot_standby",
            Self::ColdSpare => "cold_spare",
            Self::Observer => "observer",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "primary" => Some(Self::Primary),
            "hot_standby" => Some(Self::HotStandby),
            "cold_spare" => Some(Self::ColdSpare),
            "observer" => Some(Self::Observer),
            _ => None,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => "主节点",
            Self::HotStandby => "热备节点",
            Self::ColdSpare => "冷备节点",
            Self::Observer => "观察节点",
        }
    }

    pub const fn can_become_active(self) -> bool {
        !matches!(self, Self::Observer)
    }

    pub const fn promotion_tier(self) -> u8 {
        match self {
            Self::Primary => 0,
            Self::HotStandby => 1,
            Self::ColdSpare => 2,
            Self::Observer => 255,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeHealthStatus {
    Healthy,
    Degraded,
    MissedHeartbeat,
    Isolated,
    Offline,
}

impl NodeHealthStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::Degraded => "degraded",
            Self::MissedHeartbeat => "missed_heartbeat",
            Self::Isolated => "isolated",
            Self::Offline => "offline",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "healthy" => Some(Self::Healthy),
            "degraded" => Some(Self::Degraded),
            "missed_heartbeat" => Some(Self::MissedHeartbeat),
            "isolated" => Some(Self::Isolated),
            "offline" => Some(Self::Offline),
            _ => None,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Degraded => "降级",
            Self::MissedHeartbeat => "心跳丢失",
            Self::Isolated => "已隔离",
            Self::Offline => "离线",
        }
    }

    pub const fn is_promotable(self) -> bool {
        matches!(self, Self::Healthy)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FailoverMode {
    Automatic,
    ManualConfirm,
    LockedOnPrimary,
}

impl FailoverMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::ManualConfirm => "manual_confirm",
            Self::LockedOnPrimary => "locked_on_primary",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "automatic" => Some(Self::Automatic),
            "manual_confirm" => Some(Self::ManualConfirm),
            "locked_on_primary" => Some(Self::LockedOnPrimary),
            _ => None,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Automatic => "自动切换",
            Self::ManualConfirm => "人工确认",
            Self::LockedOnPrimary => "锁定主节点",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FailoverReason {
    HeartbeatTimeout,
    XrunSpike,
    ClockDriftExceeded,
    SplitBrainFenced,
    ManualSwitch,
    AudioSpecMismatch,
    PrimaryOffline,
}

impl FailoverReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HeartbeatTimeout => "heartbeat_timeout",
            Self::XrunSpike => "xrun_spike",
            Self::ClockDriftExceeded => "clock_drift_exceeded",
            Self::SplitBrainFenced => "split_brain_fenced",
            Self::ManualSwitch => "manual_switch",
            Self::AudioSpecMismatch => "audio_spec_mismatch",
            Self::PrimaryOffline => "primary_offline",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "heartbeat_timeout" => Some(Self::HeartbeatTimeout),
            "xrun_spike" => Some(Self::XrunSpike),
            "clock_drift_exceeded" => Some(Self::ClockDriftExceeded),
            "split_brain_fenced" => Some(Self::SplitBrainFenced),
            "manual_switch" => Some(Self::ManualSwitch),
            "audio_spec_mismatch" => Some(Self::AudioSpecMismatch),
            "primary_offline" => Some(Self::PrimaryOffline),
            _ => None,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::HeartbeatTimeout => "心跳超时",
            Self::XrunSpike => "欠载毛刺超限",
            Self::ClockDriftExceeded => "时钟漂移超限",
            Self::SplitBrainFenced => "裂脑防护隔离",
            Self::ManualSwitch => "手动切换",
            Self::AudioSpecMismatch => "音频规格不匹配",
            Self::PrimaryOffline => "主节点离线",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActiveBusSource {
    PrimaryBus,
    StandbyBus,
}

impl ActiveBusSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PrimaryBus => "primary_bus",
            Self::StandbyBus => "standby_bus",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "primary_bus" => Some(Self::PrimaryBus),
            "standby_bus" => Some(Self::StandbyBus),
            _ => None,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PrimaryBus => "主总线",
            Self::StandbyBus => "备总线",
        }
    }

    pub const fn from_role(role: NodeRole) -> Self {
        match role {
            NodeRole::Primary => Self::PrimaryBus,
            NodeRole::HotStandby | NodeRole::ColdSpare | NodeRole::Observer => Self::StandbyBus,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetlistSectionCue {
    pub cue_id: String,
    pub label: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub loop_enabled: bool,
    pub jump_allowed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetlistSongEntry {
    pub song_id: String,
    pub title: String,
    pub bpm_millies: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub key_signature: String,
    pub transition_mode: SongTransitionMode,
    pub crossfade_ms: u32,
    pub preload_lead_ms: u32,
    pub target_latency_us: u32,
    pub cues: Vec<SetlistSectionCue>,
    pub notes: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetlistSnapshot {
    pub schema_version: u16,
    pub setlist_id: String,
    pub display_name: String,
    pub show_locked: bool,
    pub songs: Vec<SetlistSongEntry>,
    pub active_index: Option<usize>,
    pub armed_index: Option<usize>,
    pub extra_metadata: BTreeMap<String, String>,
}

impl SetlistSnapshot {
    pub fn empty_default() -> Self {
        Self {
            schema_version: LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION,
            setlist_id: "default-setlist".to_string(),
            display_name: "默认演出曲单".to_string(),
            show_locked: false,
            songs: Vec::new(),
            active_index: None,
            armed_index: None,
            extra_metadata: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), LivePerformanceBridgeError> {
        if self.schema_version != LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION {
            return Err(LivePerformanceBridgeError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION,
            });
        }
        if self.setlist_id.trim().is_empty() {
            return Err(LivePerformanceBridgeError::EmptyIdentifier {
                field: "setlist_id",
            });
        }
        if self.songs.len() > MAX_SETLIST_SONGS {
            return Err(LivePerformanceBridgeError::SetlistTooLarge {
                count: self.songs.len(),
                max: MAX_SETLIST_SONGS,
            });
        }
        let mut seen_songs = BTreeSet::new();
        for song in &self.songs {
            validate_song_entry(song)?;
            if !seen_songs.insert(song.song_id.as_str()) {
                return Err(LivePerformanceBridgeError::DuplicateSongId {
                    song_id: song.song_id.clone(),
                });
            }
        }
        if let Some(index) = self.active_index
            && index >= self.songs.len()
        {
            return Err(LivePerformanceBridgeError::IndexOutOfBounds {
                index,
                len: self.songs.len(),
            });
        }
        if let Some(index) = self.armed_index
            && index >= self.songs.len()
        {
            return Err(LivePerformanceBridgeError::IndexOutOfBounds {
                index,
                len: self.songs.len(),
            });
        }
        Ok(())
    }
}

pub fn validate_song_entry(song: &SetlistSongEntry) -> Result<(), LivePerformanceBridgeError> {
    if song.song_id.trim().is_empty() {
        return Err(LivePerformanceBridgeError::EmptyIdentifier { field: "song_id" });
    }
    if !(MIN_BPM_MILLIES..=MAX_BPM_MILLIES).contains(&song.bpm_millies) {
        return Err(LivePerformanceBridgeError::InvalidBpm {
            song_id: song.song_id.clone(),
            bpm_millies: song.bpm_millies,
        });
    }
    if song.time_sig_num == 0 || song.time_sig_den == 0 || !song.time_sig_den.is_power_of_two() {
        return Err(LivePerformanceBridgeError::InvalidTimeSignature {
            song_id: song.song_id.clone(),
            numerator: song.time_sig_num,
            denominator: song.time_sig_den,
        });
    }
    let mut seen_cues = BTreeSet::new();
    for cue in &song.cues {
        if cue.cue_id.trim().is_empty() {
            return Err(LivePerformanceBridgeError::EmptyIdentifier { field: "cue_id" });
        }
        if cue.end_tick <= cue.start_tick {
            return Err(LivePerformanceBridgeError::InvalidCueRange {
                song_id: song.song_id.clone(),
                cue_id: cue.cue_id.clone(),
                start_tick: cue.start_tick,
                end_tick: cue.end_tick,
            });
        }
        if !seen_cues.insert(cue.cue_id.as_str()) {
            return Err(LivePerformanceBridgeError::DuplicateCueId {
                song_id: song.song_id.clone(),
                cue_id: cue.cue_id.clone(),
            });
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedundancyNodeSpec {
    pub node_id: String,
    pub display_name: String,
    pub role: NodeRole,
    pub device_fingerprint: String,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub priority: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WatchdogPolicy {
    pub heartbeat_interval_ms: u32,
    pub missed_threshold: u8,
    pub xrun_spike_limit: u16,
    pub max_clock_drift_ppm: u16,
    pub cooldown_ms: u32,
    pub failover_mode: FailoverMode,
    pub fencing_enabled: bool,
}

impl WatchdogPolicy {
    pub const fn default_live_policy() -> Self {
        Self {
            heartbeat_interval_ms: 250,
            missed_threshold: 3,
            xrun_spike_limit: 4,
            max_clock_drift_ppm: 50,
            cooldown_ms: 5_000,
            failover_mode: FailoverMode::Automatic,
            fencing_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), LivePerformanceBridgeError> {
        if self.heartbeat_interval_ms == 0 {
            return Err(LivePerformanceBridgeError::InvalidWatchdogPolicy {
                reason: "心跳间隔必须大于 0 毫秒".to_string(),
            });
        }
        if self.missed_threshold == 0 {
            return Err(LivePerformanceBridgeError::InvalidWatchdogPolicy {
                reason: "心跳丢失阈值必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedundancyTopologySnapshot {
    pub schema_version: u16,
    pub cluster_id: String,
    pub display_name: String,
    pub nodes: Vec<RedundancyNodeSpec>,
    pub policy: WatchdogPolicy,
    pub extra_metadata: BTreeMap<String, String>,
}

impl RedundancyTopologySnapshot {
    pub fn single_node_default() -> Self {
        Self {
            schema_version: LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION,
            cluster_id: "single-host".to_string(),
            display_name: "单机主节点".to_string(),
            nodes: vec![RedundancyNodeSpec {
                node_id: "node-primary".to_string(),
                display_name: "主演出机".to_string(),
                role: NodeRole::Primary,
                device_fingerprint: "local-primary".to_string(),
                sample_rate_hz: 48_000,
                buffer_frames: 128,
                priority: 100,
            }],
            policy: WatchdogPolicy::default_live_policy(),
            extra_metadata: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), LivePerformanceBridgeError> {
        if self.schema_version != LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION {
            return Err(LivePerformanceBridgeError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION,
            });
        }
        if self.cluster_id.trim().is_empty() {
            return Err(LivePerformanceBridgeError::EmptyIdentifier {
                field: "cluster_id",
            });
        }
        if self.display_name.trim().is_empty() {
            return Err(LivePerformanceBridgeError::EmptyIdentifier {
                field: "display_name",
            });
        }
        self.policy.validate()?;
        if self.nodes.is_empty() {
            return Err(LivePerformanceBridgeError::EmptyTopology);
        }
        if self.nodes.len() > MAX_TOPOLOGY_NODES {
            return Err(LivePerformanceBridgeError::TopologyNodeLimitExceeded {
                count: self.nodes.len(),
                max: MAX_TOPOLOGY_NODES,
            });
        }
        let mut seen = BTreeSet::new();
        for node in &self.nodes {
            if node.node_id.trim().is_empty() {
                return Err(LivePerformanceBridgeError::EmptyIdentifier { field: "node_id" });
            }
            if !seen.insert(node.node_id.as_str()) {
                return Err(LivePerformanceBridgeError::DuplicateNodeId {
                    node_id: node.node_id.clone(),
                });
            }
            if node.display_name.trim().is_empty() {
                return Err(LivePerformanceBridgeError::EmptyIdentifier {
                    field: "node.display_name",
                });
            }
            if node.device_fingerprint.trim().is_empty() {
                return Err(LivePerformanceBridgeError::EmptyIdentifier {
                    field: "device_fingerprint",
                });
            }
            if node.sample_rate_hz == 0 {
                return Err(LivePerformanceBridgeError::InvalidNodeAudioSpec {
                    node_id: node.node_id.clone(),
                    reason: "采样率必须大于 0".to_string(),
                });
            }
            if node.buffer_frames == 0 {
                return Err(LivePerformanceBridgeError::InvalidNodeAudioSpec {
                    node_id: node.node_id.clone(),
                    reason: "缓冲帧数必须大于 0".to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn find_node(&self, node_id: &str) -> Option<&RedundancyNodeSpec> {
        self.nodes.iter().find(|node| node.node_id == node_id)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiveTransitionIntent {
    pub song_id: String,
    pub crossfade_ms: u32,
    pub target_latency_us: u32,
    pub transition_mode: SongTransitionMode,
    pub preload_state: PreloadSlotState,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiveBusSwitchCommand {
    pub target_bus: ActiveBusSource,
    pub active_node_id: String,
    pub previous_node_id: Option<String>,
    pub reason: FailoverReason,
    pub ramp_ms_x100: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetlistReadonlySummary {
    pub setlist_id: String,
    pub display_name: String,
    pub total_songs: usize,
    pub active_song_id: Option<String>,
    pub armed_song_id: Option<String>,
    pub total_cues: usize,
    pub show_locked: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LivePerformanceCoordinator {
    pub schema_version: u16,
    pub setlist: SetlistSnapshot,
    pub topology: RedundancyTopologySnapshot,
    pub active_node_id: String,
    pub active_bus: ActiveBusSource,
    pub pending_transition: Option<LiveTransitionIntent>,
    pub pending_bus_switch: Option<LiveBusSwitchCommand>,
    pub extra_metadata: BTreeMap<String, String>,
}

impl LivePerformanceCoordinator {
    pub fn new(
        setlist: SetlistSnapshot,
        topology: RedundancyTopologySnapshot,
        active_node_id: String,
    ) -> Result<Self, LivePerformanceBridgeError> {
        setlist.validate()?;
        topology.validate()?;
        let active_node = topology.find_node(&active_node_id).ok_or_else(|| {
            LivePerformanceBridgeError::MissingNode {
                node_id: active_node_id.clone(),
            }
        })?;
        let active_bus = ActiveBusSource::from_role(active_node.role);
        Ok(Self {
            schema_version: LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION,
            setlist,
            topology,
            active_node_id,
            active_bus,
            pending_transition: None,
            pending_bus_switch: None,
            extra_metadata: BTreeMap::new(),
        })
    }

    pub fn single_node_default() -> Self {
        let topology = RedundancyTopologySnapshot::single_node_default();
        Self {
            schema_version: LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION,
            setlist: SetlistSnapshot::empty_default(),
            topology,
            active_node_id: "node-primary".to_string(),
            active_bus: ActiveBusSource::PrimaryBus,
            pending_transition: None,
            pending_bus_switch: None,
            extra_metadata: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), LivePerformanceBridgeError> {
        if self.schema_version != LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION {
            return Err(LivePerformanceBridgeError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION,
            });
        }
        self.setlist.validate()?;
        self.topology.validate()?;
        if self.topology.find_node(&self.active_node_id).is_none() {
            return Err(LivePerformanceBridgeError::MissingNode {
                node_id: self.active_node_id.clone(),
            });
        }
        if let Some(intent) = &self.pending_transition {
            intent.preload_state.validate()?;
        }
        if let Some(cmd) = &self.pending_bus_switch {
            if cmd.ramp_ms_x100 == 0 {
                return Err(LivePerformanceBridgeError::InvalidFailoverRamp {
                    ramp_ms_x100: cmd.ramp_ms_x100,
                });
            }
            if self.topology.find_node(&cmd.active_node_id).is_none() {
                return Err(LivePerformanceBridgeError::MissingNode {
                    node_id: cmd.active_node_id.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn trigger_song_transition(
        &mut self,
        target_index: usize,
    ) -> Result<LiveTransitionIntent, LivePerformanceBridgeError> {
        let song = self.setlist.songs.get(target_index).ok_or(
            LivePerformanceBridgeError::IndexOutOfBounds {
                index: target_index,
                len: self.setlist.songs.len(),
            },
        )?;
        let intent = LiveTransitionIntent {
            song_id: song.song_id.clone(),
            crossfade_ms: song.crossfade_ms,
            target_latency_us: song.target_latency_us,
            transition_mode: song.transition_mode,
            preload_state: PreloadSlotState::Active,
        };
        self.setlist.active_index = Some(target_index);
        self.pending_transition = Some(intent.clone());
        Ok(intent)
    }

    pub fn plan_failover(
        &mut self,
        target_node_id: &str,
        reason: FailoverReason,
        ramp_ms_x100: u32,
    ) -> Result<LiveBusSwitchCommand, LivePerformanceBridgeError> {
        if ramp_ms_x100 == 0 {
            return Err(LivePerformanceBridgeError::InvalidFailoverRamp { ramp_ms_x100 });
        }
        let target_node = self.topology.find_node(target_node_id).ok_or_else(|| {
            LivePerformanceBridgeError::MissingNode {
                node_id: target_node_id.to_string(),
            }
        })?;
        if !target_node.role.can_become_active() {
            return Err(LivePerformanceBridgeError::NodeNotPromotable {
                node_id: target_node.node_id.clone(),
                role: target_node.role,
            });
        }
        let target_bus = ActiveBusSource::from_role(target_node.role);
        let command = LiveBusSwitchCommand {
            target_bus,
            active_node_id: target_node.node_id.clone(),
            previous_node_id: Some(self.active_node_id.clone()),
            reason,
            ramp_ms_x100,
        };
        self.active_node_id = target_node.node_id.clone();
        self.active_bus = target_bus;
        self.pending_bus_switch = Some(command.clone());
        Ok(command)
    }

    pub fn setlist_summary(&self) -> SetlistReadonlySummary {
        let active_song_id = self
            .setlist
            .active_index
            .and_then(|idx| self.setlist.songs.get(idx))
            .map(|song| song.song_id.clone());
        let armed_song_id = self
            .setlist
            .armed_index
            .and_then(|idx| self.setlist.songs.get(idx))
            .map(|song| song.song_id.clone());
        let total_cues = self.setlist.songs.iter().map(|song| song.cues.len()).sum();
        SetlistReadonlySummary {
            setlist_id: self.setlist.setlist_id.clone(),
            display_name: self.setlist.display_name.clone(),
            total_songs: self.setlist.songs.len(),
            active_song_id,
            armed_song_id,
            total_cues,
            show_locked: self.setlist.show_locked,
        }
    }
}

pub fn save_setlist_snapshot(
    extra_fields: &mut BTreeMap<String, String>,
    snapshot: &SetlistSnapshot,
) -> Result<(), LivePerformanceBridgeError> {
    let encoded = encode_setlist_json(snapshot)?;
    extra_fields.insert(LIVE_SETLIST_EXT_KEY.to_string(), encoded);
    Ok(())
}

pub fn load_setlist_snapshot(
    extra_fields: &BTreeMap<String, String>,
) -> Result<Option<SetlistSnapshot>, LivePerformanceBridgeError> {
    let Some(raw) = extra_fields.get(LIVE_SETLIST_EXT_KEY) else {
        return Ok(None);
    };
    decode_setlist_json(raw).map(Some)
}

pub fn remove_setlist_snapshot(extra_fields: &mut BTreeMap<String, String>) -> bool {
    extra_fields.remove(LIVE_SETLIST_EXT_KEY).is_some()
}

pub fn save_redundancy_topology(
    extra_fields: &mut BTreeMap<String, String>,
    topology: &RedundancyTopologySnapshot,
) -> Result<(), LivePerformanceBridgeError> {
    let encoded = encode_topology_json(topology)?;
    extra_fields.insert(HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY.to_string(), encoded);
    Ok(())
}

pub fn load_redundancy_topology(
    extra_fields: &BTreeMap<String, String>,
) -> Result<Option<RedundancyTopologySnapshot>, LivePerformanceBridgeError> {
    let Some(raw) = extra_fields.get(HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY) else {
        return Ok(None);
    };
    decode_topology_json(raw).map(Some)
}

pub fn remove_redundancy_topology(extra_fields: &mut BTreeMap<String, String>) -> bool {
    extra_fields
        .remove(HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY)
        .is_some()
}

pub fn save_live_performance(
    extra_fields: &mut BTreeMap<String, String>,
    coordinator: &LivePerformanceCoordinator,
) -> Result<(), LivePerformanceBridgeError> {
    coordinator.validate()?;
    let encoded = encode_coordinator_json(coordinator)?;
    extra_fields.insert(LIVE_PERFORMANCE_BRIDGE_EXT_KEY.to_string(), encoded);
    save_setlist_snapshot(extra_fields, &coordinator.setlist)?;
    save_redundancy_topology(extra_fields, &coordinator.topology)?;
    Ok(())
}

pub fn load_live_performance(
    extra_fields: &BTreeMap<String, String>,
) -> Result<Option<LivePerformanceCoordinator>, LivePerformanceBridgeError> {
    if let Some(raw) = extra_fields.get(LIVE_PERFORMANCE_BRIDGE_EXT_KEY) {
        return decode_coordinator_json(raw).map(Some);
    }
    let setlist = load_setlist_snapshot(extra_fields)?;
    let topology = load_redundancy_topology(extra_fields)?;
    if setlist.is_none() && topology.is_none() {
        return Ok(None);
    }
    let resolved_setlist = setlist.unwrap_or_else(SetlistSnapshot::empty_default);
    let resolved_topology =
        topology.unwrap_or_else(RedundancyTopologySnapshot::single_node_default);
    let active_node_id = resolved_topology
        .nodes
        .first()
        .map(|node| node.node_id.clone())
        .ok_or(LivePerformanceBridgeError::EmptyTopology)?;
    LivePerformanceCoordinator::new(resolved_setlist, resolved_topology, active_node_id).map(Some)
}

pub fn load_live_performance_or_default(
    extra_fields: &BTreeMap<String, String>,
) -> Result<LivePerformanceCoordinator, LivePerformanceBridgeError> {
    match load_live_performance(extra_fields)? {
        Some(coordinator) => Ok(coordinator),
        None => Ok(LivePerformanceCoordinator::single_node_default()),
    }
}

pub fn remove_live_performance(extra_fields: &mut BTreeMap<String, String>) -> bool {
    let removed_bridge = extra_fields
        .remove(LIVE_PERFORMANCE_BRIDGE_EXT_KEY)
        .is_some();
    let removed_setlist = remove_setlist_snapshot(extra_fields);
    let removed_topology = remove_redundancy_topology(extra_fields);
    removed_bridge || removed_setlist || removed_topology
}

pub fn encode_setlist_json(
    snapshot: &SetlistSnapshot,
) -> Result<String, LivePerformanceBridgeError> {
    snapshot.validate()?;
    let mut out = String::new();
    write_setlist_json(&mut out, snapshot);
    Ok(out)
}

pub fn decode_setlist_json(raw: &str) -> Result<SetlistSnapshot, LivePerformanceBridgeError> {
    let value = parse_json(raw)?;
    let snapshot = parse_setlist_value(&value)?;
    snapshot.validate()?;
    Ok(snapshot)
}

pub fn encode_topology_json(
    topology: &RedundancyTopologySnapshot,
) -> Result<String, LivePerformanceBridgeError> {
    topology.validate()?;
    let mut out = String::new();
    write_topology_json(&mut out, topology);
    Ok(out)
}

pub fn decode_topology_json(
    raw: &str,
) -> Result<RedundancyTopologySnapshot, LivePerformanceBridgeError> {
    let value = parse_json(raw)?;
    let topology = parse_topology_value(&value)?;
    topology.validate()?;
    Ok(topology)
}

pub fn encode_coordinator_json(
    coordinator: &LivePerformanceCoordinator,
) -> Result<String, LivePerformanceBridgeError> {
    coordinator.validate()?;
    let mut out = String::new();
    out.push('{');
    write_field_u64(
        &mut out,
        true,
        "schema_version",
        u64::from(coordinator.schema_version),
    );
    write_key(&mut out, false, "setlist");
    write_setlist_json(&mut out, &coordinator.setlist);
    write_key(&mut out, false, "topology");
    write_topology_json(&mut out, &coordinator.topology);
    write_field_str(
        &mut out,
        false,
        "active_node_id",
        &coordinator.active_node_id,
    );
    write_field_str(
        &mut out,
        false,
        "active_bus",
        coordinator.active_bus.as_str(),
    );
    write_key(&mut out, false, "pending_transition");
    match &coordinator.pending_transition {
        Some(intent) => write_transition_intent_json(&mut out, intent),
        None => out.push_str("null"),
    }
    write_key(&mut out, false, "pending_bus_switch");
    match &coordinator.pending_bus_switch {
        Some(cmd) => write_bus_switch_json(&mut out, cmd),
        None => out.push_str("null"),
    }
    write_key(&mut out, false, "extra_metadata");
    write_string_map(&mut out, &coordinator.extra_metadata);
    out.push('}');
    Ok(out)
}

pub fn decode_coordinator_json(
    raw: &str,
) -> Result<LivePerformanceCoordinator, LivePerformanceBridgeError> {
    let value = parse_json(raw)?;
    let map = expect_object(&value, "root")?;
    let schema_version = read_u16(map, "schema_version")?;
    if schema_version != LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION {
        return Err(LivePerformanceBridgeError::UnsupportedSchemaVersion {
            found: schema_version,
            expected: LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION,
        });
    }
    let setlist_val = require_field(map, "setlist")?;
    let setlist = parse_setlist_value(setlist_val)?;
    let topology_val = require_field(map, "topology")?;
    let topology = parse_topology_value(topology_val)?;
    let active_node_id = read_string(map, "active_node_id")?;
    let bus_raw = read_string(map, "active_bus")?;
    let active_bus = ActiveBusSource::parse(&bus_raw).ok_or_else(|| {
        LivePerformanceBridgeError::InvalidEnumValue {
            field: "active_bus",
            value: bus_raw,
        }
    })?;
    let pending_transition = match require_field(map, "pending_transition")? {
        JsonValue::Null => None,
        other => Some(parse_transition_intent_value(other)?),
    };
    let pending_bus_switch = match require_field(map, "pending_bus_switch")? {
        JsonValue::Null => None,
        other => Some(parse_bus_switch_value(other)?),
    };
    let extra_metadata = read_string_map(map, "extra_metadata")?;
    let coordinator = LivePerformanceCoordinator {
        schema_version,
        setlist,
        topology,
        active_node_id,
        active_bus,
        pending_transition,
        pending_bus_switch,
        extra_metadata,
    };
    coordinator.validate()?;
    Ok(coordinator)
}

fn write_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let code = c as u32;
                let _ = fmt::Write::write_fmt(out, format_args!("\\u{code:04x}"));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_key(out: &mut String, first: bool, key: &str) {
    if !first {
        out.push(',');
    }
    write_json_str(out, key);
    out.push(':');
}

fn write_field_str(out: &mut String, first: bool, key: &str, value: &str) {
    write_key(out, first, key);
    write_json_str(out, value);
}

fn write_field_u64(out: &mut String, first: bool, key: &str, value: u64) {
    write_key(out, first, key);
    let _ = fmt::Write::write_fmt(out, format_args!("{value}"));
}

fn write_field_bool(out: &mut String, first: bool, key: &str, value: bool) {
    write_key(out, first, key);
    out.push_str(if value { "true" } else { "false" });
}

fn write_field_opt_usize(out: &mut String, first: bool, key: &str, value: Option<usize>) {
    write_key(out, first, key);
    match value {
        Some(v) => {
            let _ = fmt::Write::write_fmt(out, format_args!("{v}"));
        }
        None => out.push_str("null"),
    }
}

fn write_string_map(out: &mut String, map: &BTreeMap<String, String>) {
    out.push('{');
    for (idx, (k, v)) in map.iter().enumerate() {
        write_field_str(out, idx == 0, k, v);
    }
    out.push('}');
}

fn write_setlist_json(out: &mut String, snapshot: &SetlistSnapshot) {
    out.push('{');
    write_field_u64(
        out,
        true,
        "schema_version",
        u64::from(snapshot.schema_version),
    );
    write_field_str(out, false, "setlist_id", &snapshot.setlist_id);
    write_field_str(out, false, "display_name", &snapshot.display_name);
    write_field_bool(out, false, "show_locked", snapshot.show_locked);
    write_key(out, false, "songs");
    out.push('[');
    for (idx, song) in snapshot.songs.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_song_json(out, song);
    }
    out.push(']');
    write_field_opt_usize(out, false, "active_index", snapshot.active_index);
    write_field_opt_usize(out, false, "armed_index", snapshot.armed_index);
    write_key(out, false, "extra_metadata");
    write_string_map(out, &snapshot.extra_metadata);
    out.push('}');
}

fn write_song_json(out: &mut String, song: &SetlistSongEntry) {
    out.push('{');
    write_field_str(out, true, "song_id", &song.song_id);
    write_field_str(out, false, "title", &song.title);
    write_field_u64(out, false, "bpm_millies", u64::from(song.bpm_millies));
    write_field_u64(out, false, "time_sig_num", u64::from(song.time_sig_num));
    write_field_u64(out, false, "time_sig_den", u64::from(song.time_sig_den));
    write_field_str(out, false, "key_signature", &song.key_signature);
    write_field_str(out, false, "transition_mode", song.transition_mode.as_str());
    write_field_u64(out, false, "crossfade_ms", u64::from(song.crossfade_ms));
    write_field_u64(
        out,
        false,
        "preload_lead_ms",
        u64::from(song.preload_lead_ms),
    );
    write_field_u64(
        out,
        false,
        "target_latency_us",
        u64::from(song.target_latency_us),
    );
    write_key(out, false, "cues");
    out.push('[');
    for (idx, cue) in song.cues.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push('{');
        write_field_str(out, true, "cue_id", &cue.cue_id);
        write_field_str(out, false, "label", &cue.label);
        write_field_u64(out, false, "start_tick", cue.start_tick);
        write_field_u64(out, false, "end_tick", cue.end_tick);
        write_field_bool(out, false, "loop_enabled", cue.loop_enabled);
        write_field_bool(out, false, "jump_allowed", cue.jump_allowed);
        out.push('}');
    }
    out.push(']');
    write_field_str(out, false, "notes", &song.notes);
    out.push('}');
}

fn write_topology_json(out: &mut String, topology: &RedundancyTopologySnapshot) {
    out.push('{');
    write_field_u64(
        out,
        true,
        "schema_version",
        u64::from(topology.schema_version),
    );
    write_field_str(out, false, "cluster_id", &topology.cluster_id);
    write_field_str(out, false, "display_name", &topology.display_name);
    write_key(out, false, "nodes");
    out.push('[');
    for (idx, node) in topology.nodes.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push('{');
        write_field_str(out, true, "node_id", &node.node_id);
        write_field_str(out, false, "display_name", &node.display_name);
        write_field_str(out, false, "role", node.role.as_str());
        write_field_str(out, false, "device_fingerprint", &node.device_fingerprint);
        write_field_u64(out, false, "sample_rate_hz", u64::from(node.sample_rate_hz));
        write_field_u64(out, false, "buffer_frames", u64::from(node.buffer_frames));
        write_field_u64(out, false, "priority", u64::from(node.priority));
        out.push('}');
    }
    out.push(']');
    write_key(out, false, "policy");
    out.push('{');
    write_field_u64(
        out,
        true,
        "heartbeat_interval_ms",
        u64::from(topology.policy.heartbeat_interval_ms),
    );
    write_field_u64(
        out,
        false,
        "missed_threshold",
        u64::from(topology.policy.missed_threshold),
    );
    write_field_u64(
        out,
        false,
        "xrun_spike_limit",
        u64::from(topology.policy.xrun_spike_limit),
    );
    write_field_u64(
        out,
        false,
        "max_clock_drift_ppm",
        u64::from(topology.policy.max_clock_drift_ppm),
    );
    write_field_u64(
        out,
        false,
        "cooldown_ms",
        u64::from(topology.policy.cooldown_ms),
    );
    write_field_str(
        out,
        false,
        "failover_mode",
        topology.policy.failover_mode.as_str(),
    );
    write_field_bool(
        out,
        false,
        "fencing_enabled",
        topology.policy.fencing_enabled,
    );
    out.push('}');
    write_key(out, false, "extra_metadata");
    write_string_map(out, &topology.extra_metadata);
    out.push('}');
}

fn write_transition_intent_json(out: &mut String, intent: &LiveTransitionIntent) {
    out.push('{');
    write_field_str(out, true, "song_id", &intent.song_id);
    write_field_u64(out, false, "crossfade_ms", u64::from(intent.crossfade_ms));
    write_field_u64(
        out,
        false,
        "target_latency_us",
        u64::from(intent.target_latency_us),
    );
    write_field_str(
        out,
        false,
        "transition_mode",
        intent.transition_mode.as_str(),
    );
    write_key(out, false, "preload_state");
    out.push('{');
    write_field_str(out, true, "kind", intent.preload_state.kind_str());
    match intent.preload_state {
        PreloadSlotState::Preloading { progress_permille } => {
            write_field_u64(out, false, "value", u64::from(progress_permille));
        }
        PreloadSlotState::Failed { code } => {
            write_field_u64(out, false, "value", u64::from(code));
        }
        PreloadSlotState::Empty
        | PreloadSlotState::Ready
        | PreloadSlotState::Active
        | PreloadSlotState::Cooldown => {
            write_field_u64(out, false, "value", 0);
        }
    }
    out.push('}');
    out.push('}');
}

fn write_bus_switch_json(out: &mut String, cmd: &LiveBusSwitchCommand) {
    out.push('{');
    write_field_str(out, true, "target_bus", cmd.target_bus.as_str());
    write_field_str(out, false, "active_node_id", &cmd.active_node_id);
    write_key(out, false, "previous_node_id");
    match &cmd.previous_node_id {
        Some(prev) => write_json_str(out, prev),
        None => out.push_str("null"),
    }
    write_field_str(out, false, "reason", cmd.reason.as_str());
    write_field_u64(out, false, "ramp_ms_x100", u64::from(cmd.ramp_ms_x100));
    out.push('}');
}

enum JsonValue {
    Null,
    Bool(bool),
    Number(u64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(raw: &'a str) -> Self {
        Self {
            bytes: raw.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\n' | b'\r' | b'\t' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Result<u8, LivePerformanceBridgeError> {
        let byte = self.bytes.get(self.pos).copied().ok_or_else(|| {
            LivePerformanceBridgeError::JsonParseError {
                detail: "意外的输入结尾".to_string(),
            }
        })?;
        self.pos += 1;
        Ok(byte)
    }

    fn parse_value(&mut self) -> Result<JsonValue, LivePerformanceBridgeError> {
        self.skip_ws();
        let byte = self
            .peek()
            .ok_or_else(|| LivePerformanceBridgeError::JsonParseError {
                detail: "缺少 JSON 值".to_string(),
            })?;
        match byte {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(JsonValue::String),
            b't' => self.expect_literal(b"true", JsonValue::Bool(true)),
            b'f' => self.expect_literal(b"false", JsonValue::Bool(false)),
            b'n' => self.expect_literal(b"null", JsonValue::Null),
            b'0'..=b'9' => self.parse_u64().map(JsonValue::Number),
            other => Err(LivePerformanceBridgeError::JsonParseError {
                detail: format!("非法字符字节：{other}"),
            }),
        }
    }

    fn expect_literal(
        &mut self,
        expected: &[u8],
        value: JsonValue,
    ) -> Result<JsonValue, LivePerformanceBridgeError> {
        for &byte in expected {
            if self.next_byte()? != byte {
                return Err(LivePerformanceBridgeError::JsonParseError {
                    detail: "关键字字面量解析失败".to_string(),
                });
            }
        }
        Ok(value)
    }

    fn parse_u64(&mut self) -> Result<u64, LivePerformanceBridgeError> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        let slice = self.bytes.get(start..self.pos).ok_or_else(|| {
            LivePerformanceBridgeError::JsonParseError {
                detail: "数字切片越界".to_string(),
            }
        })?;
        let text =
            std::str::from_utf8(slice).map_err(|_| LivePerformanceBridgeError::JsonParseError {
                detail: "数字不是合法 UTF-8".to_string(),
            })?;
        text.parse::<u64>()
            .map_err(|_| LivePerformanceBridgeError::JsonParseError {
                detail: format!("无法解析无符号整数：{text}"),
            })
    }

    fn parse_string(&mut self) -> Result<String, LivePerformanceBridgeError> {
        if self.next_byte()? != b'"' {
            return Err(LivePerformanceBridgeError::JsonParseError {
                detail: "字符串必须以双引号开头".to_string(),
            });
        }
        let mut out = String::new();
        loop {
            let byte = self.next_byte()?;
            match byte {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self.next_byte()?;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            let ch = char::from_u32(code).ok_or_else(|| {
                                LivePerformanceBridgeError::JsonParseError {
                                    detail: format!("非法 Unicode 转义：{code:#x}"),
                                }
                            })?;
                            out.push(ch);
                        }
                        other => {
                            return Err(LivePerformanceBridgeError::JsonParseError {
                                detail: format!("非法转义字节：{other}"),
                            });
                        }
                    }
                }
                b if b < 0x80 => out.push(b as char),
                b => {
                    let utf8_start = self.pos - 1;
                    let width = if b & 0xE0 == 0xC0 {
                        2
                    } else if b & 0xF0 == 0xE0 {
                        3
                    } else if b & 0xF8 == 0xF0 {
                        4
                    } else {
                        return Err(LivePerformanceBridgeError::JsonParseError {
                            detail: "非法 UTF-8 起始字节".to_string(),
                        });
                    };
                    let utf8_end = utf8_start + width;
                    let slice = self.bytes.get(utf8_start..utf8_end).ok_or_else(|| {
                        LivePerformanceBridgeError::JsonParseError {
                            detail: "UTF-8 字符被截断".to_string(),
                        }
                    })?;
                    let text = std::str::from_utf8(slice).map_err(|_| {
                        LivePerformanceBridgeError::JsonParseError {
                            detail: "非法 UTF-8 序列".to_string(),
                        }
                    })?;
                    out.push_str(text);
                    self.pos = utf8_end;
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, LivePerformanceBridgeError> {
        let mut value = 0u32;
        for _ in 0..4 {
            let b = self.next_byte()?;
            let digit = match b {
                b'0'..=b'9' => u32::from(b - b'0'),
                b'a'..=b'f' => u32::from(b - b'a' + 10),
                b'A'..=b'F' => u32::from(b - b'A' + 10),
                _ => {
                    return Err(LivePerformanceBridgeError::JsonParseError {
                        detail: "Unicode 转义包含非十六进制字符".to_string(),
                    });
                }
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn parse_array(&mut self) -> Result<JsonValue, LivePerformanceBridgeError> {
        if self.next_byte()? != b'[' {
            return Err(LivePerformanceBridgeError::JsonParseError {
                detail: "数组必须以 '[' 开头".to_string(),
            });
        }
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.next_byte()? {
                b',' => continue,
                b']' => return Ok(JsonValue::Array(items)),
                _ => {
                    return Err(LivePerformanceBridgeError::JsonParseError {
                        detail: "数组元素分隔符无效".to_string(),
                    });
                }
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, LivePerformanceBridgeError> {
        if self.next_byte()? != b'{' {
            return Err(LivePerformanceBridgeError::JsonParseError {
                detail: "对象必须以 '{' 开头".to_string(),
            });
        }
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.next_byte()? != b':' {
                return Err(LivePerformanceBridgeError::JsonParseError {
                    detail: "对象键值缺少冒号".to_string(),
                });
            }
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.next_byte()? {
                b',' => continue,
                b'}' => return Ok(JsonValue::Object(map)),
                _ => {
                    return Err(LivePerformanceBridgeError::JsonParseError {
                        detail: "对象字段分隔符无效".to_string(),
                    });
                }
            }
        }
    }
}

fn parse_json(raw: &str) -> Result<JsonValue, LivePerformanceBridgeError> {
    let mut parser = JsonParser::new(raw);
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(LivePerformanceBridgeError::JsonParseError {
            detail: "JSON 末尾存在多余字符".to_string(),
        });
    }
    Ok(value)
}

fn expect_object<'a>(
    value: &'a JsonValue,
    field: &'static str,
) -> Result<&'a BTreeMap<String, JsonValue>, LivePerformanceBridgeError> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(LivePerformanceBridgeError::InvalidFieldType {
            field,
            expected: "object",
        }),
    }
}

fn require_field<'a>(
    map: &'a BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<&'a JsonValue, LivePerformanceBridgeError> {
    map.get(field)
        .ok_or(LivePerformanceBridgeError::MissingField { field })
}

fn read_string(
    map: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<String, LivePerformanceBridgeError> {
    match require_field(map, field)? {
        JsonValue::String(s) => Ok(s.clone()),
        _ => Err(LivePerformanceBridgeError::InvalidFieldType {
            field,
            expected: "string",
        }),
    }
}

fn read_bool(
    map: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<bool, LivePerformanceBridgeError> {
    match require_field(map, field)? {
        JsonValue::Bool(b) => Ok(*b),
        _ => Err(LivePerformanceBridgeError::InvalidFieldType {
            field,
            expected: "bool",
        }),
    }
}

fn read_u64(
    map: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u64, LivePerformanceBridgeError> {
    match require_field(map, field)? {
        JsonValue::Number(n) => Ok(*n),
        _ => Err(LivePerformanceBridgeError::InvalidFieldType {
            field,
            expected: "u64",
        }),
    }
}

fn read_u32(
    map: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u32, LivePerformanceBridgeError> {
    let raw = read_u64(map, field)?;
    u32::try_from(raw).map_err(|_| LivePerformanceBridgeError::InvalidFieldType {
        field,
        expected: "u32",
    })
}

fn read_u16(
    map: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u16, LivePerformanceBridgeError> {
    let raw = read_u64(map, field)?;
    u16::try_from(raw).map_err(|_| LivePerformanceBridgeError::InvalidFieldType {
        field,
        expected: "u16",
    })
}

fn read_u8(
    map: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u8, LivePerformanceBridgeError> {
    let raw = read_u64(map, field)?;
    u8::try_from(raw).map_err(|_| LivePerformanceBridgeError::InvalidFieldType {
        field,
        expected: "u8",
    })
}

fn read_opt_usize(
    map: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<Option<usize>, LivePerformanceBridgeError> {
    match require_field(map, field)? {
        JsonValue::Null => Ok(None),
        JsonValue::Number(n) => usize::try_from(*n).map(Some).map_err(|_| {
            LivePerformanceBridgeError::InvalidFieldType {
                field,
                expected: "usize",
            }
        }),
        _ => Err(LivePerformanceBridgeError::InvalidFieldType {
            field,
            expected: "usize|null",
        }),
    }
}

fn read_string_map(
    map: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<BTreeMap<String, String>, LivePerformanceBridgeError> {
    let obj = expect_object(require_field(map, field)?, field)?;
    let mut out = BTreeMap::new();
    for (k, v) in obj {
        match v {
            JsonValue::String(s) => {
                out.insert(k.clone(), s.clone());
            }
            _ => {
                return Err(LivePerformanceBridgeError::InvalidFieldType {
                    field,
                    expected: "map<string,string>",
                });
            }
        }
    }
    Ok(out)
}

fn parse_setlist_value(value: &JsonValue) -> Result<SetlistSnapshot, LivePerformanceBridgeError> {
    let map = expect_object(value, "setlist")?;
    let schema_version = read_u16(map, "schema_version")?;
    let setlist_id = read_string(map, "setlist_id")?;
    let display_name = read_string(map, "display_name")?;
    let show_locked = read_bool(map, "show_locked")?;
    let songs_arr = match require_field(map, "songs")? {
        JsonValue::Array(items) => items,
        _ => {
            return Err(LivePerformanceBridgeError::InvalidFieldType {
                field: "songs",
                expected: "array",
            });
        }
    };
    let mut songs = Vec::with_capacity(songs_arr.len());
    for item in songs_arr {
        songs.push(parse_song_value(item)?);
    }
    let active_index = read_opt_usize(map, "active_index")?;
    let armed_index = read_opt_usize(map, "armed_index")?;
    let extra_metadata = read_string_map(map, "extra_metadata")?;
    Ok(SetlistSnapshot {
        schema_version,
        setlist_id,
        display_name,
        show_locked,
        songs,
        active_index,
        armed_index,
        extra_metadata,
    })
}

fn parse_song_value(value: &JsonValue) -> Result<SetlistSongEntry, LivePerformanceBridgeError> {
    let map = expect_object(value, "song")?;
    let mode_raw = read_string(map, "transition_mode")?;
    let transition_mode = SongTransitionMode::parse(&mode_raw).ok_or_else(|| {
        LivePerformanceBridgeError::InvalidEnumValue {
            field: "transition_mode",
            value: mode_raw,
        }
    })?;
    let cues_arr = match require_field(map, "cues")? {
        JsonValue::Array(items) => items,
        _ => {
            return Err(LivePerformanceBridgeError::InvalidFieldType {
                field: "cues",
                expected: "array",
            });
        }
    };
    let mut cues = Vec::with_capacity(cues_arr.len());
    for item in cues_arr {
        let cmap = expect_object(item, "cue")?;
        cues.push(SetlistSectionCue {
            cue_id: read_string(cmap, "cue_id")?,
            label: read_string(cmap, "label")?,
            start_tick: read_u64(cmap, "start_tick")?,
            end_tick: read_u64(cmap, "end_tick")?,
            loop_enabled: read_bool(cmap, "loop_enabled")?,
            jump_allowed: read_bool(cmap, "jump_allowed")?,
        });
    }
    Ok(SetlistSongEntry {
        song_id: read_string(map, "song_id")?,
        title: read_string(map, "title")?,
        bpm_millies: read_u32(map, "bpm_millies")?,
        time_sig_num: read_u8(map, "time_sig_num")?,
        time_sig_den: read_u8(map, "time_sig_den")?,
        key_signature: read_string(map, "key_signature")?,
        transition_mode,
        crossfade_ms: read_u32(map, "crossfade_ms")?,
        preload_lead_ms: read_u32(map, "preload_lead_ms")?,
        target_latency_us: read_u32(map, "target_latency_us")?,
        cues,
        notes: read_string(map, "notes")?,
    })
}

fn parse_topology_value(
    value: &JsonValue,
) -> Result<RedundancyTopologySnapshot, LivePerformanceBridgeError> {
    let map = expect_object(value, "topology")?;
    let schema_version = read_u16(map, "schema_version")?;
    let cluster_id = read_string(map, "cluster_id")?;
    let display_name = read_string(map, "display_name")?;
    let nodes_arr = match require_field(map, "nodes")? {
        JsonValue::Array(items) => items,
        _ => {
            return Err(LivePerformanceBridgeError::InvalidFieldType {
                field: "nodes",
                expected: "array",
            });
        }
    };
    let mut nodes = Vec::with_capacity(nodes_arr.len());
    for item in nodes_arr {
        let nmap = expect_object(item, "node")?;
        let role_raw = read_string(nmap, "role")?;
        let role = NodeRole::parse(&role_raw).ok_or_else(|| {
            LivePerformanceBridgeError::InvalidEnumValue {
                field: "role",
                value: role_raw,
            }
        })?;
        nodes.push(RedundancyNodeSpec {
            node_id: read_string(nmap, "node_id")?,
            display_name: read_string(nmap, "display_name")?,
            role,
            device_fingerprint: read_string(nmap, "device_fingerprint")?,
            sample_rate_hz: read_u32(nmap, "sample_rate_hz")?,
            buffer_frames: read_u32(nmap, "buffer_frames")?,
            priority: read_u8(nmap, "priority")?,
        });
    }
    let pmap = expect_object(require_field(map, "policy")?, "policy")?;
    let fm_raw = read_string(pmap, "failover_mode")?;
    let failover_mode = FailoverMode::parse(&fm_raw).ok_or_else(|| {
        LivePerformanceBridgeError::InvalidEnumValue {
            field: "failover_mode",
            value: fm_raw,
        }
    })?;
    let policy = WatchdogPolicy {
        heartbeat_interval_ms: read_u32(pmap, "heartbeat_interval_ms")?,
        missed_threshold: read_u8(pmap, "missed_threshold")?,
        xrun_spike_limit: read_u16(pmap, "xrun_spike_limit")?,
        max_clock_drift_ppm: read_u16(pmap, "max_clock_drift_ppm")?,
        cooldown_ms: read_u32(pmap, "cooldown_ms")?,
        failover_mode,
        fencing_enabled: read_bool(pmap, "fencing_enabled")?,
    };
    let extra_metadata = read_string_map(map, "extra_metadata")?;
    Ok(RedundancyTopologySnapshot {
        schema_version,
        cluster_id,
        display_name,
        nodes,
        policy,
        extra_metadata,
    })
}

fn parse_transition_intent_value(
    value: &JsonValue,
) -> Result<LiveTransitionIntent, LivePerformanceBridgeError> {
    let map = expect_object(value, "pending_transition")?;
    let mode_raw = read_string(map, "transition_mode")?;
    let transition_mode = SongTransitionMode::parse(&mode_raw).ok_or_else(|| {
        LivePerformanceBridgeError::InvalidEnumValue {
            field: "transition_mode",
            value: mode_raw,
        }
    })?;
    let pmap = expect_object(require_field(map, "preload_state")?, "preload_state")?;
    let kind = read_string(pmap, "kind")?;
    let val = read_u16(pmap, "value")?;
    let preload_state = match kind.as_str() {
        "empty" => PreloadSlotState::Empty,
        "preloading" => PreloadSlotState::Preloading {
            progress_permille: val,
        },
        "ready" => PreloadSlotState::Ready,
        "active" => PreloadSlotState::Active,
        "cooldown" => PreloadSlotState::Cooldown,
        "failed" => PreloadSlotState::Failed { code: val },
        _ => {
            return Err(LivePerformanceBridgeError::InvalidEnumValue {
                field: "preload_state.kind",
                value: kind,
            });
        }
    };
    Ok(LiveTransitionIntent {
        song_id: read_string(map, "song_id")?,
        crossfade_ms: read_u32(map, "crossfade_ms")?,
        target_latency_us: read_u32(map, "target_latency_us")?,
        transition_mode,
        preload_state,
    })
}

fn parse_bus_switch_value(
    value: &JsonValue,
) -> Result<LiveBusSwitchCommand, LivePerformanceBridgeError> {
    let map = expect_object(value, "pending_bus_switch")?;
    let bus_raw = read_string(map, "target_bus")?;
    let target_bus = ActiveBusSource::parse(&bus_raw).ok_or_else(|| {
        LivePerformanceBridgeError::InvalidEnumValue {
            field: "target_bus",
            value: bus_raw,
        }
    })?;
    let previous_node_id = match require_field(map, "previous_node_id")? {
        JsonValue::Null => None,
        JsonValue::String(s) => Some(s.clone()),
        _ => {
            return Err(LivePerformanceBridgeError::InvalidFieldType {
                field: "previous_node_id",
                expected: "string|null",
            });
        }
    };
    let reason_raw = read_string(map, "reason")?;
    let reason = FailoverReason::parse(&reason_raw).ok_or_else(|| {
        LivePerformanceBridgeError::InvalidEnumValue {
            field: "reason",
            value: reason_raw,
        }
    })?;
    Ok(LiveBusSwitchCommand {
        target_bus,
        active_node_id: read_string(map, "active_node_id")?,
        previous_node_id,
        reason,
        ramp_ms_x100: read_u32(map, "ramp_ms_x100")?,
    })
}

#[cfg(test)]
mod tests;
