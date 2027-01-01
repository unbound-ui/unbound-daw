use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SACN_UNIVERSE: u16 = 1;
const MAX_SACN_UNIVERSE: u16 = 63_999;
const SACN_DISCOVERY_UNIVERSE: u16 = 64_214;
const MAX_SACN_PRIORITY: u8 = 200;
const DEFAULT_SACN_PRIORITY: u8 = 100;
const DMX_CHANNEL_COUNT: usize = 512;
const MAX_DMX_ADDRESS: u16 = 512;
const SACN_OUT_OF_ORDER_WINDOW: u8 = 19;
const DEFAULT_SOURCE_TIMEOUT_MS: u64 = 2_500;
const RDM_MAX_PDL: usize = 231;
const RDM_MAX_SUB_DEVICE: u16 = 512;
const RDM_ALL_SUB_DEVICES: u16 = 0xFFFF;
const RDM_BROADCAST_MANUFACTURER: u16 = 0xFFFF;
const RDM_BROADCAST_DEVICE: u32 = 0xFFFF_FFFF;
const RDM_MAX_UID_VALUE: u64 = 0x0000_FFFF_FFFF_FFFF;
const RDM_MAX_TREE_DEPTH: u8 = 48;
const RDM_MANUFACTURER_PID_MIN: u16 = 0x8000;
const RDM_MANUFACTURER_PID_MAX: u16 = 0xFFDF;
const HIGH_UTILIZATION_WARN_BPS: u32 = 8_500;
const LOW_CONTIGUOUS_FREE_WARN: u16 = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightingSpecError {
    InvalidUniverse(u16),
    InvalidPriority(u8),
    InvalidCid,
    InvalidSourceName,
    InvalidDmxSlotCount(usize),
    InvalidPerChannelPriority {
        channel: usize,
        priority: u8,
    },
    InvalidTimeout(u64),
    InvalidFailsafeSnapshot(usize),
    InvalidRdmUid {
        manufacturer_id: u16,
        device_id: u32,
    },
    InvalidRdmDiscoveryTransition(String),
    InvalidRdmRequest(String),
    InvalidFixtureEntry(String),
    DuplicateFixtureId(String),
    DuplicateRdmUid(String),
    FixtureAddressOverlap {
        universe: u16,
        existing_id: String,
        incoming_id: String,
        overlap_start: u16,
        overlap_end: u16,
    },
}

impl fmt::Display for LightingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUniverse(u) => {
                write!(f, "无效的 sACN 域编号 {}，允许范围为 1 至 63999", u)
            }
            Self::InvalidPriority(p) => {
                write!(f, "无效的 sACN 优先级 {}，允许范围为 0 至 200", p)
            }
            Self::InvalidCid => write!(f, "无效的 sACN 组件标识符，不可为全零字节"),
            Self::InvalidSourceName => write!(f, "sACN 信号源名称不能为空"),
            Self::InvalidDmxSlotCount(n) => {
                write!(f, "无效的 DMX512 通道数量 {}，允许范围为 1 至 512", n)
            }
            Self::InvalidPerChannelPriority { channel, priority } => write!(
                f,
                "第 {} 通道的逐通道优先级 {} 无效，允许范围为 0 至 200",
                channel, priority
            ),
            Self::InvalidTimeout(ms) => write!(f, "信号源超时阈值 {} 毫秒无效，必须大于 0", ms),
            Self::InvalidFailsafeSnapshot(n) => {
                write!(f, "失联安全快照通道数 {} 超过 DMX512 上限 512", n)
            }
            Self::InvalidRdmUid {
                manufacturer_id,
                device_id,
            } => write!(
                f,
                "无效的 RDM 设备唯一标识 {:04X}:{:08X}",
                manufacturer_id, device_id
            ),
            Self::InvalidRdmDiscoveryTransition(msg) => {
                write!(f, "RDM 设备发现状态机非法流转：{}", msg)
            }
            Self::InvalidRdmRequest(msg) => write!(f, "RDM 参数请求校验失败：{}", msg),
            Self::InvalidFixtureEntry(msg) => write!(f, "灯具配接条目无效：{}", msg),
            Self::DuplicateFixtureId(id) => write!(f, "灯具编号重复：{}", id),
            Self::DuplicateRdmUid(uid) => write!(f, "RDM 设备唯一标识重复：{}", uid),
            Self::FixtureAddressOverlap {
                universe,
                existing_id,
                incoming_id,
                overlap_start,
                overlap_end,
            } => write!(
                f,
                "域 {} 中灯具 {} 与 {} 在通道 {} 至 {} 发生地址重叠",
                universe, existing_id, incoming_id, overlap_start, overlap_end
            ),
        }
    }
}

impl Error for LightingSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SacnUniverse(u16);

impl SacnUniverse {
    pub fn new(id: u16) -> Result<Self, LightingSpecError> {
        if !(MIN_SACN_UNIVERSE..=MAX_SACN_UNIVERSE).contains(&id) {
            return Err(LightingSpecError::InvalidUniverse(id));
        }
        Ok(Self(id))
    }

    pub fn value(self) -> u16 {
        self.0
    }

    pub fn multicast_ipv4(self) -> [u8; 4] {
        [239, 255, (self.0 >> 8) as u8, (self.0 & 0x00FF) as u8]
    }

    pub fn multicast_ipv4_string(self) -> String {
        let [a, b, c, d] = self.multicast_ipv4();
        format!("{}.{}.{}.{}", a, b, c, d)
    }

    pub fn is_discovery_universe(id: u16) -> bool {
        id == SACN_DISCOVERY_UNIVERSE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SacnPriority(u8);

impl SacnPriority {
    pub fn new(value: u8) -> Result<Self, LightingSpecError> {
        if value > MAX_SACN_PRIORITY {
            return Err(LightingSpecError::InvalidPriority(value));
        }
        Ok(Self(value))
    }

    pub fn default_priority() -> Self {
        Self(DEFAULT_SACN_PRIORITY)
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SacnCid([u8; 16]);

impl SacnCid {
    pub fn new(bytes: [u8; 16]) -> Result<Self, LightingSpecError> {
        if bytes.iter().all(|&b| b == 0) {
            return Err(LightingSpecError::InvalidCid);
        }
        Ok(Self(bytes))
    }

    pub fn bytes(&self) -> &[u8; 16] {
        &self.0
    }

    pub fn to_hex_string(&self) -> String {
        let mut out = String::with_capacity(32);
        for byte in self.0 {
            out.push_str(&format!("{:02X}", byte));
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceDecision {
    Accepted { delta: u8 },
    Duplicate,
    OutOfOrderDropped { lag: u8 },
    ResyncAccepted { jump: u8 },
}

pub fn validate_sequence_order(last_seq: u8, incoming_seq: u8) -> SequenceDecision {
    if incoming_seq == last_seq {
        return SequenceDecision::Duplicate;
    }
    let lag = last_seq.wrapping_sub(incoming_seq);
    if lag <= SACN_OUT_OF_ORDER_WINDOW {
        return SequenceDecision::OutOfOrderDropped { lag };
    }
    let forward = incoming_seq.wrapping_sub(last_seq);
    if forward <= 127 {
        SequenceDecision::Accepted { delta: forward }
    } else {
        SequenceDecision::ResyncAccepted { jump: lag }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SacnSourceFrame {
    pub cid: SacnCid,
    pub source_name: String,
    pub universe: SacnUniverse,
    pub priority: SacnPriority,
    pub sequence: u8,
    pub sync_universe: Option<SacnUniverse>,
    pub preview_data: bool,
    pub stream_terminated: bool,
    pub per_channel_priority: Option<Vec<u8>>,
    pub dmx_slots: Vec<u8>,
    pub timestamp_ms: u64,
}

impl SacnSourceFrame {
    pub fn validate(&self) -> Result<(), LightingSpecError> {
        if self.source_name.trim().is_empty() {
            return Err(LightingSpecError::InvalidSourceName);
        }
        if self.dmx_slots.is_empty() || self.dmx_slots.len() > DMX_CHANNEL_COUNT {
            return Err(LightingSpecError::InvalidDmxSlotCount(self.dmx_slots.len()));
        }
        if let Some(priorities) = &self.per_channel_priority {
            if priorities.len() > DMX_CHANNEL_COUNT {
                return Err(LightingSpecError::InvalidDmxSlotCount(priorities.len()));
            }
            for (idx, &prio) in priorities.iter().enumerate() {
                if prio > MAX_SACN_PRIORITY {
                    return Err(LightingSpecError::InvalidPerChannelPriority {
                        channel: idx + 1,
                        priority: prio,
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceConflict {
    EqualHighestPriority {
        universe: SacnUniverse,
        priority: SacnPriority,
        conflicting_cids: Vec<SacnCid>,
    },
    DuplicateSourceName {
        universe: SacnUniverse,
        source_name: String,
        conflicting_cids: Vec<SacnCid>,
    },
    SyncUniverseMismatch {
        universe: SacnUniverse,
        cids_by_sync: BTreeMap<Option<SacnUniverse>, Vec<SacnCid>>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriorityArbitrationResult {
    pub universe: SacnUniverse,
    pub winning_priority: Option<SacnPriority>,
    pub active_cids: Vec<SacnCid>,
    pub conflicts: Vec<SourceConflict>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmxMergePolicy {
    Htp,
    Ltp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FailsafeMode {
    HoldLastLook,
    Blackout,
    Snapshot(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngestOutcome {
    AcceptedLive {
        sequence_decision: SequenceDecision,
    },
    StagedForSync {
        sync_universe: SacnUniverse,
        sequence_decision: SequenceDecision,
    },
    DroppedSequence {
        sequence_decision: SequenceDecision,
    },
    IgnoredPreview,
    StreamTerminated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncCommitReport {
    pub sync_universe: SacnUniverse,
    pub committed_frames: usize,
    pub affected_universes: Vec<SacnUniverse>,
    pub committed_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedDmxFrame {
    pub universe: SacnUniverse,
    pub slots: Vec<u8>,
    pub active_source_count: usize,
    pub failsafe_engaged: bool,
    pub conflicts: Vec<SourceConflict>,
}

#[derive(Debug, Clone)]
struct TrackedSource {
    frame: SacnSourceFrame,
}

#[derive(Debug, Clone)]
pub struct DmxMergeEngine {
    merge_policy: DmxMergePolicy,
    source_timeout_ms: u64,
    failsafe_mode: FailsafeMode,
    ignore_preview_data: bool,
    active_sources: BTreeMap<SacnUniverse, BTreeMap<SacnCid, TrackedSource>>,
    staged_sync_sources: BTreeMap<SacnUniverse, BTreeMap<(SacnUniverse, SacnCid), TrackedSource>>,
    last_sequences: BTreeMap<(SacnUniverse, SacnCid), u8>,
    last_outputs: BTreeMap<SacnUniverse, Vec<u8>>,
}

impl DmxMergeEngine {
    pub fn new(
        merge_policy: DmxMergePolicy,
        source_timeout_ms: u64,
        failsafe_mode: FailsafeMode,
        ignore_preview_data: bool,
    ) -> Result<Self, LightingSpecError> {
        if source_timeout_ms == 0 {
            return Err(LightingSpecError::InvalidTimeout(source_timeout_ms));
        }
        if let FailsafeMode::Snapshot(snapshot) = &failsafe_mode
            && snapshot.len() > DMX_CHANNEL_COUNT
        {
            return Err(LightingSpecError::InvalidFailsafeSnapshot(snapshot.len()));
        }
        Ok(Self {
            merge_policy,
            source_timeout_ms,
            failsafe_mode,
            ignore_preview_data,
            active_sources: BTreeMap::new(),
            staged_sync_sources: BTreeMap::new(),
            last_sequences: BTreeMap::new(),
            last_outputs: BTreeMap::new(),
        })
    }

    pub fn default_engine() -> Self {
        Self {
            merge_policy: DmxMergePolicy::Htp,
            source_timeout_ms: DEFAULT_SOURCE_TIMEOUT_MS,
            failsafe_mode: FailsafeMode::HoldLastLook,
            ignore_preview_data: true,
            active_sources: BTreeMap::new(),
            staged_sync_sources: BTreeMap::new(),
            last_sequences: BTreeMap::new(),
            last_outputs: BTreeMap::new(),
        }
    }

    pub fn ingest_frame(
        &mut self,
        frame: SacnSourceFrame,
    ) -> Result<IngestOutcome, LightingSpecError> {
        frame.validate()?;
        if frame.preview_data && self.ignore_preview_data {
            return Ok(IngestOutcome::IgnoredPreview);
        }

        let seq_key = (frame.universe, frame.cid);
        if frame.stream_terminated {
            if let Some(map) = self.active_sources.get_mut(&frame.universe) {
                map.remove(&frame.cid);
            }
            for staged in self.staged_sync_sources.values_mut() {
                staged.remove(&seq_key);
            }
            self.last_sequences.remove(&seq_key);
            return Ok(IngestOutcome::StreamTerminated);
        }

        let seq_decision = match self.last_sequences.get(&seq_key) {
            Some(&last_seq) => validate_sequence_order(last_seq, frame.sequence),
            None => SequenceDecision::Accepted { delta: 1 },
        };

        match seq_decision {
            SequenceDecision::Duplicate | SequenceDecision::OutOfOrderDropped { .. } => {
                return Ok(IngestOutcome::DroppedSequence {
                    sequence_decision: seq_decision,
                });
            }
            SequenceDecision::Accepted { .. } | SequenceDecision::ResyncAccepted { .. } => {
                self.last_sequences.insert(seq_key, frame.sequence);
            }
        }

        if let Some(sync_universe) = frame.sync_universe {
            self.staged_sync_sources
                .entry(sync_universe)
                .or_default()
                .insert(seq_key, TrackedSource { frame });
            return Ok(IngestOutcome::StagedForSync {
                sync_universe,
                sequence_decision: seq_decision,
            });
        }

        self.active_sources
            .entry(frame.universe)
            .or_default()
            .insert(frame.cid, TrackedSource { frame });

        Ok(IngestOutcome::AcceptedLive {
            sequence_decision: seq_decision,
        })
    }

    pub fn trigger_sync_frame(
        &mut self,
        sync_universe: SacnUniverse,
        now_ms: u64,
    ) -> SyncCommitReport {
        let staged = match self.staged_sync_sources.remove(&sync_universe) {
            Some(map) => map,
            None => BTreeMap::new(),
        };
        let mut affected = BTreeSet::new();
        let mut committed = 0usize;

        for ((universe, cid), mut tracked) in staged {
            tracked.frame.timestamp_ms = now_ms;
            self.active_sources
                .entry(universe)
                .or_default()
                .insert(cid, tracked);
            affected.insert(universe);
            committed += 1;
        }

        SyncCommitReport {
            sync_universe,
            committed_frames: committed,
            affected_universes: affected.into_iter().collect(),
            committed_at_ms: now_ms,
        }
    }

    pub fn prune_expired_sources(&mut self, now_ms: u64) -> Vec<(SacnUniverse, SacnCid)> {
        let mut expired = Vec::new();
        let timeout = self.source_timeout_ms;

        for (&universe, sources) in &mut self.active_sources {
            let dead_cids: Vec<SacnCid> = sources
                .iter()
                .filter(|(_, tracked)| now_ms.saturating_sub(tracked.frame.timestamp_ms) > timeout)
                .map(|(&cid, _)| cid)
                .collect();
            for cid in dead_cids {
                sources.remove(&cid);
                self.last_sequences.remove(&(universe, cid));
                expired.push((universe, cid));
            }
        }

        expired
    }

    pub fn arbitrate_universe(
        &self,
        universe: SacnUniverse,
        now_ms: u64,
    ) -> PriorityArbitrationResult {
        let active: Vec<&SacnSourceFrame> = match self.active_sources.get(&universe) {
            Some(sources) => sources
                .values()
                .map(|t| &t.frame)
                .filter(|f| now_ms.saturating_sub(f.timestamp_ms) <= self.source_timeout_ms)
                .collect(),
            None => Vec::new(),
        };

        if active.is_empty() {
            return PriorityArbitrationResult {
                universe,
                winning_priority: None,
                active_cids: Vec::new(),
                conflicts: Vec::new(),
            };
        }

        let mut max_priority = SacnPriority(0);
        for frame in &active {
            if frame.priority > max_priority {
                max_priority = frame.priority;
            }
        }

        let mut winners = Vec::new();
        let mut by_name: BTreeMap<String, Vec<SacnCid>> = BTreeMap::new();
        let mut by_sync: BTreeMap<Option<SacnUniverse>, Vec<SacnCid>> = BTreeMap::new();

        for frame in &active {
            if frame.priority == max_priority {
                winners.push(frame.cid);
            }
            by_name
                .entry(frame.source_name.clone())
                .or_default()
                .push(frame.cid);
            by_sync
                .entry(frame.sync_universe)
                .or_default()
                .push(frame.cid);
        }

        let mut conflicts = Vec::new();
        if winners.len() > 1 {
            conflicts.push(SourceConflict::EqualHighestPriority {
                universe,
                priority: max_priority,
                conflicting_cids: winners.clone(),
            });
        }
        for (source_name, cids) in by_name {
            if cids.len() > 1 {
                conflicts.push(SourceConflict::DuplicateSourceName {
                    universe,
                    source_name,
                    conflicting_cids: cids,
                });
            }
        }
        if by_sync.len() > 1 {
            conflicts.push(SourceConflict::SyncUniverseMismatch {
                universe,
                cids_by_sync: by_sync,
            });
        }

        PriorityArbitrationResult {
            universe,
            winning_priority: Some(max_priority),
            active_cids: active.iter().map(|f| f.cid).collect(),
            conflicts,
        }
    }

    pub fn merge_universe(&mut self, universe: SacnUniverse, now_ms: u64) -> MergedDmxFrame {
        self.prune_expired_sources(now_ms);
        let arbitration = self.arbitrate_universe(universe, now_ms);

        let active: Vec<&SacnSourceFrame> = match self.active_sources.get(&universe) {
            Some(sources) => sources.values().map(|t| &t.frame).collect(),
            None => Vec::new(),
        };

        if active.is_empty() {
            let fallback = match &self.failsafe_mode {
                FailsafeMode::HoldLastLook => match self.last_outputs.get(&universe) {
                    Some(prev) => prev.clone(),
                    None => vec![0u8; DMX_CHANNEL_COUNT],
                },
                FailsafeMode::Blackout => vec![0u8; DMX_CHANNEL_COUNT],
                FailsafeMode::Snapshot(snapshot) => {
                    let mut out = vec![0u8; DMX_CHANNEL_COUNT];
                    for (idx, &val) in snapshot.iter().enumerate() {
                        out[idx] = val;
                    }
                    out
                }
            };
            return MergedDmxFrame {
                universe,
                slots: fallback,
                active_source_count: 0,
                failsafe_engaged: true,
                conflicts: Vec::new(),
            };
        }

        let mut slots = vec![0u8; DMX_CHANNEL_COUNT];
        for (ch, slot_out) in slots.iter_mut().enumerate() {
            let mut best_prio: Option<u8> = None;
            let mut chosen_val: u8 = 0;
            let mut chosen_ts: u64 = 0;
            let mut chosen_cid: Option<SacnCid> = None;

            for frame in &active {
                let Some(&val) = frame.dmx_slots.get(ch) else {
                    continue;
                };
                let effective_prio = match &frame.per_channel_priority {
                    Some(priorities) => {
                        let p = match priorities.get(ch) {
                            Some(&v) => v,
                            None => 0,
                        };
                        if p == 0 {
                            continue;
                        }
                        p
                    }
                    None => frame.priority.value(),
                };

                match best_prio {
                    None => {
                        best_prio = Some(effective_prio);
                        chosen_val = val;
                        chosen_ts = frame.timestamp_ms;
                        chosen_cid = Some(frame.cid);
                    }
                    Some(cur_prio) if effective_prio > cur_prio => {
                        best_prio = Some(effective_prio);
                        chosen_val = val;
                        chosen_ts = frame.timestamp_ms;
                        chosen_cid = Some(frame.cid);
                    }
                    Some(cur_prio) if effective_prio == cur_prio => match self.merge_policy {
                        DmxMergePolicy::Htp => {
                            if val > chosen_val {
                                chosen_val = val;
                            }
                        }
                        DmxMergePolicy::Ltp => {
                            let replace = frame.timestamp_ms > chosen_ts
                                || (frame.timestamp_ms == chosen_ts
                                    && chosen_cid.is_none_or(|c| frame.cid > c));
                            if replace {
                                chosen_val = val;
                                chosen_ts = frame.timestamp_ms;
                                chosen_cid = Some(frame.cid);
                            }
                        }
                    },
                    _ => {}
                }
            }
            *slot_out = chosen_val;
        }

        self.last_outputs.insert(universe, slots.clone());

        MergedDmxFrame {
            universe,
            slots,
            active_source_count: active.len(),
            failsafe_engaged: false,
            conflicts: arbitration.conflicts,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RdmUid {
    manufacturer_id: u16,
    device_id: u32,
}

impl RdmUid {
    pub fn new(manufacturer_id: u16, device_id: u32) -> Result<Self, LightingSpecError> {
        let is_zero = manufacturer_id == 0 && device_id == 0;
        let is_broadcast =
            manufacturer_id == RDM_BROADCAST_MANUFACTURER || device_id == RDM_BROADCAST_DEVICE;
        if is_zero || is_broadcast {
            return Err(LightingSpecError::InvalidRdmUid {
                manufacturer_id,
                device_id,
            });
        }
        Ok(Self {
            manufacturer_id,
            device_id,
        })
    }

    pub fn broadcast_all() -> Self {
        Self {
            manufacturer_id: RDM_BROADCAST_MANUFACTURER,
            device_id: RDM_BROADCAST_DEVICE,
        }
    }

    pub fn broadcast_vendor(manufacturer_id: u16) -> Result<Self, LightingSpecError> {
        if manufacturer_id == 0 || manufacturer_id == RDM_BROADCAST_MANUFACTURER {
            return Err(LightingSpecError::InvalidRdmUid {
                manufacturer_id,
                device_id: RDM_BROADCAST_DEVICE,
            });
        }
        Ok(Self {
            manufacturer_id,
            device_id: RDM_BROADCAST_DEVICE,
        })
    }

    pub fn manufacturer_id(self) -> u16 {
        self.manufacturer_id
    }

    pub fn device_id(self) -> u32 {
        self.device_id
    }

    pub fn is_broadcast(self) -> bool {
        self.manufacturer_id == RDM_BROADCAST_MANUFACTURER || self.device_id == RDM_BROADCAST_DEVICE
    }

    pub fn to_u64_key(self) -> u64 {
        ((self.manufacturer_id as u64) << 32) | (self.device_id as u64)
    }

    pub fn format_canonical(self) -> String {
        format!("{:04X}:{:08X}", self.manufacturer_id, self.device_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RdmDiscoveryState {
    Idle,
    UnmutingAll,
    SearchingBranch { lower: u64, upper: u64, depth: u8 },
    MutingDiscovered { uid: RdmUid },
    Completed { discovered_count: usize },
    Faulted { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RdmDiscoveryCommand {
    BroadcastUnmute,
    UniqueBranch { lower: u64, upper: u64 },
    MuteDevice(RdmUid),
    Finish { discovered_count: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RdmBranchResponse {
    NoResponse,
    SingleDevice(RdmUid),
    Collision,
}

#[derive(Debug, Clone)]
pub struct RdmDiscoveryMachine {
    state: RdmDiscoveryState,
    pending_ranges: Vec<(u64, u64, u8)>,
    discovered: BTreeSet<RdmUid>,
    muted: BTreeSet<RdmUid>,
    collision_count: usize,
}

impl RdmDiscoveryMachine {
    pub fn new() -> Self {
        Self {
            state: RdmDiscoveryState::Idle,
            pending_ranges: Vec::new(),
            discovered: BTreeSet::new(),
            muted: BTreeSet::new(),
            collision_count: 0,
        }
    }

    pub fn reset(&mut self) {
        self.state = RdmDiscoveryState::Idle;
        self.pending_ranges.clear();
        self.discovered.clear();
        self.muted.clear();
        self.collision_count = 0;
    }

    pub fn state(&self) -> &RdmDiscoveryState {
        &self.state
    }

    pub fn discovered_uids(&self) -> &BTreeSet<RdmUid> {
        &self.discovered
    }

    pub fn muted_uids(&self) -> &BTreeSet<RdmUid> {
        &self.muted
    }

    pub fn collision_count(&self) -> usize {
        self.collision_count
    }

    pub fn start_discovery(&mut self) -> Result<RdmDiscoveryCommand, LightingSpecError> {
        match self.state {
            RdmDiscoveryState::Idle
            | RdmDiscoveryState::Completed { .. }
            | RdmDiscoveryState::Faulted { .. } => {
                self.reset();
                self.state = RdmDiscoveryState::UnmutingAll;
                Ok(RdmDiscoveryCommand::BroadcastUnmute)
            }
            _ => Err(LightingSpecError::InvalidRdmDiscoveryTransition(
                "当前设备发现流程尚未结束，无法重复启动".to_string(),
            )),
        }
    }

    pub fn on_unmute_complete(&mut self) -> Result<RdmDiscoveryCommand, LightingSpecError> {
        if self.state != RdmDiscoveryState::UnmutingAll {
            return Err(LightingSpecError::InvalidRdmDiscoveryTransition(
                "仅在全网解除静默阶段可进入分支二分搜索".to_string(),
            ));
        }
        self.pending_ranges.push((0, RDM_MAX_UID_VALUE, 0));
        Ok(self.advance_next_branch())
    }

    pub fn on_branch_response(
        &mut self,
        response: RdmBranchResponse,
    ) -> Result<RdmDiscoveryCommand, LightingSpecError> {
        let (lower, upper, depth) = match self.state {
            RdmDiscoveryState::SearchingBranch {
                lower,
                upper,
                depth,
            } => (lower, upper, depth),
            _ => {
                return Err(LightingSpecError::InvalidRdmDiscoveryTransition(
                    "当前未处于分支探测状态，无法处理探测响应".to_string(),
                ));
            }
        };

        match response {
            RdmBranchResponse::NoResponse => Ok(self.advance_next_branch()),
            RdmBranchResponse::SingleDevice(uid) => {
                if uid.is_broadcast() {
                    let msg = "分支探测返回了非法的广播唯一标识".to_string();
                    self.state = RdmDiscoveryState::Faulted {
                        reason: msg.clone(),
                    };
                    return Err(LightingSpecError::InvalidRdmDiscoveryTransition(msg));
                }
                let key = uid.to_u64_key();
                if key < lower || key > upper {
                    let msg = format!("发现的设备 {} 超出当前二分探测区间", uid.format_canonical());
                    self.state = RdmDiscoveryState::Faulted {
                        reason: msg.clone(),
                    };
                    return Err(LightingSpecError::InvalidRdmDiscoveryTransition(msg));
                }
                self.discovered.insert(uid);
                self.pending_ranges.push((lower, upper, depth));
                self.state = RdmDiscoveryState::MutingDiscovered { uid };
                Ok(RdmDiscoveryCommand::MuteDevice(uid))
            }
            RdmBranchResponse::Collision => {
                self.collision_count += 1;
                if lower >= upper || depth >= RDM_MAX_TREE_DEPTH {
                    let msg = "二分探测达到最大深度仍存在总线冲突".to_string();
                    self.state = RdmDiscoveryState::Faulted {
                        reason: msg.clone(),
                    };
                    return Err(LightingSpecError::InvalidRdmDiscoveryTransition(msg));
                }
                let mid = lower + (upper - lower) / 2;
                self.pending_ranges.push((mid + 1, upper, depth + 1));
                self.pending_ranges.push((lower, mid, depth + 1));
                Ok(self.advance_next_branch())
            }
        }
    }

    pub fn on_mute_ack(
        &mut self,
        uid: RdmUid,
        accepted: bool,
    ) -> Result<RdmDiscoveryCommand, LightingSpecError> {
        match self.state {
            RdmDiscoveryState::MutingDiscovered { uid: target_uid } if target_uid == uid => {
                if !accepted {
                    let msg = format!("设备 {} 拒绝静默应答，发现中断", uid.format_canonical());
                    self.state = RdmDiscoveryState::Faulted {
                        reason: msg.clone(),
                    };
                    return Err(LightingSpecError::InvalidRdmDiscoveryTransition(msg));
                }
                self.muted.insert(uid);
                Ok(self.advance_next_branch())
            }
            _ => Err(LightingSpecError::InvalidRdmDiscoveryTransition(
                "当前未处于等待该设备静默确认的状态".to_string(),
            )),
        }
    }

    fn advance_next_branch(&mut self) -> RdmDiscoveryCommand {
        if let Some((lower, upper, depth)) = self.pending_ranges.pop() {
            self.state = RdmDiscoveryState::SearchingBranch {
                lower,
                upper,
                depth,
            };
            RdmDiscoveryCommand::UniqueBranch { lower, upper }
        } else {
            let count = self.discovered.len();
            self.state = RdmDiscoveryState::Completed {
                discovered_count: count,
            };
            RdmDiscoveryCommand::Finish {
                discovered_count: count,
            }
        }
    }
}

impl Default for RdmDiscoveryMachine {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RdmCommandClass {
    GetCommand,
    SetCommand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RdmPid {
    SupportedParameters,
    DeviceInfo,
    DeviceLabel,
    DmxPersonality,
    DmxStartAddress,
    SensorValue,
    IdentifyDevice,
    ManufacturerSpecific(u16),
}

impl RdmPid {
    pub fn code(self) -> u16 {
        match self {
            Self::SupportedParameters => 0x0050,
            Self::DeviceInfo => 0x0060,
            Self::DeviceLabel => 0x0082,
            Self::DmxPersonality => 0x00E0,
            Self::DmxStartAddress => 0x00F0,
            Self::SensorValue => 0x0201,
            Self::IdentifyDevice => 0x1000,
            Self::ManufacturerSpecific(code) => code,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RdmParameterRequest {
    pub destination: RdmUid,
    pub sub_device: u16,
    pub command_class: RdmCommandClass,
    pub pid: RdmPid,
    pub parameter_data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedRdmRequest {
    pub pid_code: u16,
    pub command_class: RdmCommandClass,
    pub destination: RdmUid,
    pub sub_device: u16,
    pub payload_len: usize,
}

pub fn validate_rdm_request(
    req: &RdmParameterRequest,
) -> Result<ValidatedRdmRequest, LightingSpecError> {
    if req.sub_device > RDM_MAX_SUB_DEVICE && req.sub_device != RDM_ALL_SUB_DEVICES {
        return Err(LightingSpecError::InvalidRdmRequest(format!(
            "子设备编号 {} 超出允许范围（0 至 512 或全子设备 65535）",
            req.sub_device
        )));
    }
    if req.parameter_data.len() > RDM_MAX_PDL {
        return Err(LightingSpecError::InvalidRdmRequest(format!(
            "参数载荷长度 {} 超过 E1.20 上限 231 字节",
            req.parameter_data.len()
        )));
    }
    if req.command_class == RdmCommandClass::GetCommand && req.destination.is_broadcast() {
        return Err(LightingSpecError::InvalidRdmRequest(
            "RDM 查询命令禁止发送至广播唯一标识".to_string(),
        ));
    }
    if req.command_class == RdmCommandClass::GetCommand && req.sub_device == RDM_ALL_SUB_DEVICES {
        return Err(LightingSpecError::InvalidRdmRequest(
            "RDM 查询命令禁止指向全子设备通配编号".to_string(),
        ));
    }

    match (req.pid, req.command_class) {
        (RdmPid::SupportedParameters | RdmPid::DeviceInfo, RdmCommandClass::SetCommand) => {
            return Err(LightingSpecError::InvalidRdmRequest(
                "该 RDM 参数为只读属性，不支持设置命令".to_string(),
            ));
        }
        (RdmPid::SupportedParameters | RdmPid::DeviceInfo, RdmCommandClass::GetCommand) => {
            if !req.parameter_data.is_empty() {
                return Err(LightingSpecError::InvalidRdmRequest(
                    "只读基础参数查询请求必须携带空载荷".to_string(),
                ));
            }
        }
        (RdmPid::DmxStartAddress, RdmCommandClass::GetCommand) => {
            if !req.parameter_data.is_empty() {
                return Err(LightingSpecError::InvalidRdmRequest(
                    "查询 DMX 起始地址时载荷长度必须为 0".to_string(),
                ));
            }
        }
        (RdmPid::DmxStartAddress, RdmCommandClass::SetCommand) => {
            if req.parameter_data.len() != 2 {
                return Err(LightingSpecError::InvalidRdmRequest(
                    "设置 DMX 起始地址时载荷长度必须为 2 字节".to_string(),
                ));
            }
            let address = u16::from_be_bytes([req.parameter_data[0], req.parameter_data[1]]);
            if !(1..=MAX_DMX_ADDRESS).contains(&address) {
                return Err(LightingSpecError::InvalidRdmRequest(format!(
                    "DMX 起始地址 {} 无效，允许范围为 1 至 512",
                    address
                )));
            }
        }
        (RdmPid::DmxPersonality, RdmCommandClass::GetCommand) => {
            if !req.parameter_data.is_empty() {
                return Err(LightingSpecError::InvalidRdmRequest(
                    "查询灯具工作模式时载荷长度必须为 0".to_string(),
                ));
            }
        }
        (RdmPid::DmxPersonality, RdmCommandClass::SetCommand) => {
            if req.parameter_data.len() != 1 || req.parameter_data[0] == 0 {
                return Err(LightingSpecError::InvalidRdmRequest(
                    "设置灯具工作模式需要 1 字节且编号必须大于 0".to_string(),
                ));
            }
        }
        (RdmPid::IdentifyDevice, RdmCommandClass::GetCommand) => {
            if !req.parameter_data.is_empty() {
                return Err(LightingSpecError::InvalidRdmRequest(
                    "查询设备定位状态时载荷长度必须为 0".to_string(),
                ));
            }
        }
        (RdmPid::IdentifyDevice, RdmCommandClass::SetCommand) => {
            if req.parameter_data.len() != 1 || req.parameter_data[0] > 1 {
                return Err(LightingSpecError::InvalidRdmRequest(
                    "设置设备定位状态载荷必须为单字节 0 或 1".to_string(),
                ));
            }
        }
        (RdmPid::DeviceLabel, RdmCommandClass::GetCommand) => {
            if !req.parameter_data.is_empty() {
                return Err(LightingSpecError::InvalidRdmRequest(
                    "查询设备标签时载荷长度必须为 0".to_string(),
                ));
            }
        }
        (RdmPid::DeviceLabel, RdmCommandClass::SetCommand) => {
            if req.parameter_data.is_empty() || req.parameter_data.len() > 32 {
                return Err(LightingSpecError::InvalidRdmRequest(
                    "设置设备标签长度必须在 1 至 32 字节之间".to_string(),
                ));
            }
            let Ok(text) = std::str::from_utf8(&req.parameter_data) else {
                return Err(LightingSpecError::InvalidRdmRequest(
                    "设备标签载荷不是有效的文本编码".to_string(),
                ));
            };
            if text.chars().any(|c| c.is_control()) {
                return Err(LightingSpecError::InvalidRdmRequest(
                    "设备标签不能包含控制字符".to_string(),
                ));
            }
        }
        (RdmPid::SensorValue, _) => {
            if req.parameter_data.len() != 1 {
                return Err(LightingSpecError::InvalidRdmRequest(
                    "传感器数值请求必须携带 1 字节传感器索引".to_string(),
                ));
            }
        }
        (RdmPid::ManufacturerSpecific(code), _) => {
            if !(RDM_MANUFACTURER_PID_MIN..=RDM_MANUFACTURER_PID_MAX).contains(&code) {
                return Err(LightingSpecError::InvalidRdmRequest(format!(
                    "厂商自定义参数编号 0x{:04X} 超出允许区间 0x8000 至 0xFFDF",
                    code
                )));
            }
        }
    }

    Ok(ValidatedRdmRequest {
        pid_code: req.pid.code(),
        command_class: req.command_class,
        destination: req.destination,
        sub_device: req.sub_device,
        payload_len: req.parameter_data.len(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixturePatchEntry {
    pub fixture_id: String,
    pub fixture_name: String,
    pub model_name: String,
    pub rdm_uid: Option<RdmUid>,
    pub universe: SacnUniverse,
    pub dmx_start_address: u16,
    pub footprint: u16,
    pub personality_index: u8,
    pub group_tag: String,
}

impl FixturePatchEntry {
    pub fn validate(&self) -> Result<(), LightingSpecError> {
        if self.fixture_id.trim().is_empty() {
            return Err(LightingSpecError::InvalidFixtureEntry(
                "灯具编号不能为空".to_string(),
            ));
        }
        if self.fixture_name.trim().is_empty() {
            return Err(LightingSpecError::InvalidFixtureEntry(
                "灯具名称不能为空".to_string(),
            ));
        }
        if self.model_name.trim().is_empty() {
            return Err(LightingSpecError::InvalidFixtureEntry(
                "灯具型号不能为空".to_string(),
            ));
        }
        if self.personality_index == 0 {
            return Err(LightingSpecError::InvalidFixtureEntry(
                "灯具工作模式编号必须大于 0".to_string(),
            ));
        }
        if !(1..=MAX_DMX_ADDRESS).contains(&self.dmx_start_address) {
            return Err(LightingSpecError::InvalidFixtureEntry(format!(
                "灯具 {} 的 DMX 起始地址 {} 超出 1 至 512 范围",
                self.fixture_id, self.dmx_start_address
            )));
        }
        if !(1..=MAX_DMX_ADDRESS).contains(&self.footprint) {
            return Err(LightingSpecError::InvalidFixtureEntry(format!(
                "灯具 {} 的通道占用数 {} 超出 1 至 512 范围",
                self.fixture_id, self.footprint
            )));
        }
        let end = self.dmx_start_address as u32 + self.footprint as u32 - 1;
        if end > MAX_DMX_ADDRESS as u32 {
            return Err(LightingSpecError::InvalidFixtureEntry(format!(
                "灯具 {} 的结束通道 {} 超出域上限 512",
                self.fixture_id, end
            )));
        }
        if let Some(uid) = self.rdm_uid
            && uid.is_broadcast()
        {
            return Err(LightingSpecError::InvalidFixtureEntry(format!(
                "灯具 {} 不得绑定广播 RDM 唯一标识",
                self.fixture_id
            )));
        }
        Ok(())
    }

    pub fn end_address(&self) -> u16 {
        self.dmx_start_address + self.footprint - 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FixtureAddressConflict {
    pub universe: SacnUniverse,
    pub overlap_start: u16,
    pub overlap_end: u16,
    pub fixture_a_id: String,
    pub fixture_b_id: String,
}

pub fn detect_fixture_address_conflicts(
    entries: &[FixturePatchEntry],
) -> Result<Vec<FixtureAddressConflict>, LightingSpecError> {
    for entry in entries {
        entry.validate()?;
    }

    let mut by_universe: BTreeMap<SacnUniverse, Vec<&FixturePatchEntry>> = BTreeMap::new();
    for entry in entries {
        by_universe.entry(entry.universe).or_default().push(entry);
    }

    let mut conflicts = Vec::new();
    for (universe, mut list) in by_universe {
        list.sort_by(|a, b| {
            a.dmx_start_address
                .cmp(&b.dmx_start_address)
                .then_with(|| a.fixture_id.cmp(&b.fixture_id))
        });

        for i in 0..list.len() {
            let a = list[i];
            let a_end = a.end_address();
            for b in list.iter().skip(i + 1) {
                if b.dmx_start_address > a_end {
                    break;
                }
                let overlap_start = a.dmx_start_address.max(b.dmx_start_address);
                let overlap_end = a_end.min(b.end_address());
                let (id_a, id_b) = if a.fixture_id <= b.fixture_id {
                    (a.fixture_id.clone(), b.fixture_id.clone())
                } else {
                    (b.fixture_id.clone(), a.fixture_id.clone())
                };
                conflicts.push(FixtureAddressConflict {
                    universe,
                    overlap_start,
                    overlap_end,
                    fixture_a_id: id_a,
                    fixture_b_id: id_b,
                });
            }
        }
    }

    conflicts.sort();
    Ok(conflicts)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchExportRow {
    pub universe: u16,
    pub start_address: u16,
    pub end_address: u16,
    pub footprint: u16,
    pub fixture_id: String,
    pub fixture_name: String,
    pub model_name: String,
    pub personality_index: u8,
    pub rdm_uid: String,
    pub group_tag: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniverseUtilizationAudit {
    pub universe: SacnUniverse,
    pub fixture_count: usize,
    pub used_channels: u16,
    pub free_channels: u16,
    pub utilization_bps: u32,
    pub largest_contiguous_free_block: u16,
    pub largest_free_block_start: Option<u16>,
    pub rdm_capable_fixtures: usize,
    pub occupied_ranges: Vec<(u16, u16)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelUtilizationAuditReport {
    pub total_universes: usize,
    pub total_fixtures: usize,
    pub total_used_channels: usize,
    pub total_capacity_channels: usize,
    pub overall_utilization_bps: u32,
    pub rdm_coverage_bps: u32,
    pub per_universe: BTreeMap<SacnUniverse, UniverseUtilizationAudit>,
    pub warnings: Vec<String>,
}

impl ChannelUtilizationAuditReport {
    pub fn format_deterministic_report(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "演出现场通道利用率审计报告：总域数={}，总灯具数={}，已用通道={}/{}（{}.{:02}%），RDM 覆盖率={}.{:02}%",
            self.total_universes,
            self.total_fixtures,
            self.total_used_channels,
            self.total_capacity_channels,
            self.overall_utilization_bps / 100,
            self.overall_utilization_bps % 100,
            self.rdm_coverage_bps / 100,
            self.rdm_coverage_bps % 100
        ));
        for audit in self.per_universe.values() {
            let block_desc = match audit.largest_free_block_start {
                Some(start) => format!(
                    "最大连续空闲={}（起始通道 {}）",
                    audit.largest_contiguous_free_block, start
                ),
                None => "无空闲通道".to_string(),
            };
            lines.push(format!(
                "域 {}（{}）：灯具={}，已用={}/512（{}.{:02}%），RDM={}，{}",
                audit.universe.value(),
                audit.universe.multicast_ipv4_string(),
                audit.fixture_count,
                audit.used_channels,
                audit.utilization_bps / 100,
                audit.utilization_bps % 100,
                audit.rdm_capable_fixtures,
                block_desc
            ));
        }
        for warn in &self.warnings {
            lines.push(format!("告警：{}", warn));
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, Default)]
pub struct FixturePatchTable {
    entries: BTreeMap<String, FixturePatchEntry>,
    uid_index: BTreeMap<RdmUid, String>,
}

impl FixturePatchTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_fixture(&mut self, entry: FixturePatchEntry) -> Result<(), LightingSpecError> {
        entry.validate()?;
        if self.entries.contains_key(&entry.fixture_id) {
            return Err(LightingSpecError::DuplicateFixtureId(entry.fixture_id));
        }
        if let Some(uid) = entry.rdm_uid
            && self.uid_index.contains_key(&uid)
        {
            return Err(LightingSpecError::DuplicateRdmUid(uid.format_canonical()));
        }

        let new_start = entry.dmx_start_address;
        let new_end = entry.end_address();
        for existing in self.entries.values() {
            if existing.universe != entry.universe {
                continue;
            }
            let ex_start = existing.dmx_start_address;
            let ex_end = existing.end_address();
            if new_start <= ex_end && ex_start <= new_end {
                return Err(LightingSpecError::FixtureAddressOverlap {
                    universe: entry.universe.value(),
                    existing_id: existing.fixture_id.clone(),
                    incoming_id: entry.fixture_id,
                    overlap_start: new_start.max(ex_start),
                    overlap_end: new_end.min(ex_end),
                });
            }
        }

        if let Some(uid) = entry.rdm_uid {
            self.uid_index.insert(uid, entry.fixture_id.clone());
        }
        self.entries.insert(entry.fixture_id.clone(), entry);
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn export_patch_rows(&self) -> Vec<PatchExportRow> {
        let mut sorted: Vec<&FixturePatchEntry> = self.entries.values().collect();
        sorted.sort_by(|a, b| {
            a.universe
                .cmp(&b.universe)
                .then_with(|| a.dmx_start_address.cmp(&b.dmx_start_address))
                .then_with(|| a.fixture_id.cmp(&b.fixture_id))
        });

        sorted
            .into_iter()
            .map(|e| PatchExportRow {
                universe: e.universe.value(),
                start_address: e.dmx_start_address,
                end_address: e.end_address(),
                footprint: e.footprint,
                fixture_id: e.fixture_id.clone(),
                fixture_name: e.fixture_name.clone(),
                model_name: e.model_name.clone(),
                personality_index: e.personality_index,
                rdm_uid: match e.rdm_uid {
                    Some(u) => u.format_canonical(),
                    None => "-".to_string(),
                },
                group_tag: e.group_tag.clone(),
            })
            .collect()
    }

    pub fn export_patch_csv(&self) -> String {
        let mut lines = Vec::new();
        lines.push(
            "universe,start_address,end_address,footprint,fixture_id,fixture_name,model_name,personality,rdm_uid,group_tag"
                .to_string(),
        );
        for row in self.export_patch_rows() {
            lines.push(format!(
                "{},{},{},{},{},{},{},{},{},{}",
                row.universe,
                row.start_address,
                row.end_address,
                row.footprint,
                escape_csv_field(&row.fixture_id),
                escape_csv_field(&row.fixture_name),
                escape_csv_field(&row.model_name),
                row.personality_index,
                row.rdm_uid,
                escape_csv_field(&row.group_tag)
            ));
        }
        lines.join("\n")
    }

    pub fn audit_utilization(&self) -> ChannelUtilizationAuditReport {
        let mut by_universe: BTreeMap<SacnUniverse, Vec<&FixturePatchEntry>> = BTreeMap::new();
        for entry in self.entries.values() {
            by_universe.entry(entry.universe).or_default().push(entry);
        }

        let mut per_universe = BTreeMap::new();
        let mut total_used_channels = 0usize;
        let mut total_rdm_fixtures = 0usize;
        let mut warnings = Vec::new();

        for (universe, list) in by_universe {
            let mut occupied = [false; DMX_CHANNEL_COUNT];
            let mut rdm_count = 0usize;
            for entry in &list {
                if entry.rdm_uid.is_some() {
                    rdm_count += 1;
                }
                let start_idx = (entry.dmx_start_address - 1) as usize;
                let end_idx = (entry.end_address() - 1) as usize;
                for slot in &mut occupied[start_idx..=end_idx] {
                    *slot = true;
                }
            }

            let used_channels = occupied.iter().filter(|&&used| used).count() as u16;
            let free_channels = MAX_DMX_ADDRESS - used_channels;
            let utilization_bps = ((used_channels as u32) * 10_000) / (MAX_DMX_ADDRESS as u32);

            let mut occupied_ranges = Vec::new();
            let mut current_occ_start: Option<u16> = None;
            let mut best_free_len: u16 = 0;
            let mut best_free_start: Option<u16> = None;
            let mut cur_free_len: u16 = 0;
            let mut cur_free_start: u16 = 0;

            for (idx, &is_used) in occupied.iter().enumerate() {
                let addr = (idx + 1) as u16;
                if is_used {
                    if current_occ_start.is_none() {
                        current_occ_start = Some(addr);
                    }
                    if cur_free_len > best_free_len {
                        best_free_len = cur_free_len;
                        best_free_start = Some(cur_free_start);
                    }
                    cur_free_len = 0;
                } else {
                    if let Some(occ_start) = current_occ_start.take() {
                        occupied_ranges.push((occ_start, addr - 1));
                    }
                    if cur_free_len == 0 {
                        cur_free_start = addr;
                    }
                    cur_free_len += 1;
                }
            }
            if let Some(occ_start) = current_occ_start {
                occupied_ranges.push((occ_start, MAX_DMX_ADDRESS));
            }
            if cur_free_len > best_free_len {
                best_free_len = cur_free_len;
                best_free_start = Some(cur_free_start);
            }

            if utilization_bps >= HIGH_UTILIZATION_WARN_BPS {
                warnings.push(format!(
                    "域 {} 通道利用率已达 {}.{:02}%，建议提前规划扩容域",
                    universe.value(),
                    utilization_bps / 100,
                    utilization_bps % 100
                ));
            }
            if free_channels > 0 && best_free_len < LOW_CONTIGUOUS_FREE_WARN {
                warnings.push(format!(
                    "域 {} 最大连续空闲通道仅剩 {} 路，存在地址碎片化风险",
                    universe.value(),
                    best_free_len
                ));
            }

            total_used_channels += used_channels as usize;
            total_rdm_fixtures += rdm_count;

            per_universe.insert(
                universe,
                UniverseUtilizationAudit {
                    universe,
                    fixture_count: list.len(),
                    used_channels,
                    free_channels,
                    utilization_bps,
                    largest_contiguous_free_block: best_free_len,
                    largest_free_block_start: best_free_start,
                    rdm_capable_fixtures: rdm_count,
                    occupied_ranges,
                },
            );
        }

        let total_universes = per_universe.len();
        let total_fixtures = self.entries.len();
        let total_capacity_channels = total_universes * DMX_CHANNEL_COUNT;
        let overall_utilization_bps = if total_capacity_channels == 0 {
            0
        } else {
            ((total_used_channels as u64 * 10_000) / total_capacity_channels as u64) as u32
        };
        let rdm_coverage_bps = if total_fixtures == 0 {
            0
        } else {
            ((total_rdm_fixtures as u64 * 10_000) / total_fixtures as u64) as u32
        };

        ChannelUtilizationAuditReport {
            total_universes,
            total_fixtures,
            total_used_channels,
            total_capacity_channels,
            overall_utilization_bps,
            rdm_coverage_bps,
            per_universe,
            warnings,
        }
    }
}

fn escape_csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests;
