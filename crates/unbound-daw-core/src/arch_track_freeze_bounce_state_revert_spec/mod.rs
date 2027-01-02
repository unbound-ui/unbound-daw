use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const MAX_TAIL_DURATION_MS: u32 = 300_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNEL_COUNT: u16 = 64;
const MAX_PLUGIN_SLOTS: usize = 64;
const MIN_RECOMMENDED_SAVINGS_MILLI: i64 = 150;

pub fn max_tail_duration_ms_limit() -> u32 {
    MAX_TAIL_DURATION_MS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackFreezeState {
    Active,
    Freezing,
    Frozen,
    Unfreezing,
}

impl TrackFreezeState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "实时激活",
            Self::Freezing => "离线冻结渲染中",
            Self::Frozen => "已冻结",
            Self::Unfreezing => "解冻回滚中",
        }
    }

    pub fn can_transition_to(self, target: Self) -> bool {
        matches!(
            (self, target),
            (Self::Active, Self::Freezing)
                | (Self::Freezing, Self::Frozen | Self::Active)
                | (Self::Frozen, Self::Unfreezing)
                | (Self::Unfreezing, Self::Active | Self::Frozen)
        )
    }

    pub fn is_audio_locked(self) -> bool {
        !matches!(self, Self::Active)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreezeTransitionTrigger {
    BeginFreezeRender,
    CommitFrozenCache,
    AbortFreezeRender,
    BeginUnfreezeRevert,
    CommitUnfreezeActive,
    RollbackUnfreezeToFrozen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginSlotKind {
    VirtualInstrument,
    InsertEffect,
    UtilityProcessor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotExecutionDomain {
    FrozenOffline,
    LivePostFreeze,
    Bypassed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSlotSpec {
    pub slot_index: usize,
    pub plugin_id: String,
    pub display_name: String,
    pub kind: PluginSlotKind,
    pub bypassed: bool,
    pub cpu_cost_milli_percent: u32,
    pub latency_samples: u32,
    pub declared_tail_ms: u32,
    pub parameters: BTreeMap<String, i64>,
    pub preset_tag: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TailRenderPolicy {
    FixedMs(u32),
    PluginDeclaredMax {
        safety_margin_ms: u32,
        hard_cap_ms: u32,
    },
    AutoSilenceFloor {
        threshold_mdb: i32,
        probe_window_ms: u32,
        detected_tail_ms: u32,
        hard_cap_ms: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailRenderPlan {
    pub tail_ms: u32,
    pub tail_samples: u64,
    pub render_end_sample: u64,
    pub clamped_by_cap: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendTapPoint {
    PreFader,
    PostFader,
    PostPan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendRouteSpec {
    pub route_id: String,
    pub target_bus_id: String,
    pub tap_point: SendTapPoint,
    pub enabled: bool,
    pub tap_slot_index: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainInputSpec {
    pub route_id: String,
    pub source_track_id: String,
    pub target_slot_index: usize,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalDownstreamTapSpec {
    pub consumer_track_id: String,
    pub tap_slot_index: Option<usize>,
    pub requires_live_dry_signal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackRoutingTopology {
    pub sends: Vec<SendRouteSpec>,
    pub sidechain_inputs: Vec<SidechainInputSpec>,
    pub downstream_taps: Vec<ExternalDownstreamTapSpec>,
    pub feedback_cycle_tracks: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutingConflictSeverity {
    Blocking,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutingConflictKind {
    FeedbackLoopDetected,
    PreFreezeSidechainLiveDependency,
    PreFaderSendInsideFrozenZone,
    DownstreamDryTapBroken,
    DisabledExternalRouteNotice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingConflictItem {
    pub kind: RoutingConflictKind,
    pub severity: RoutingConflictSeverity,
    pub route_id: String,
    pub slot_index: Option<usize>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingConflictReport {
    pub freeze_point_slot_index: usize,
    pub items: Vec<RoutingConflictItem>,
    pub blocking_count: usize,
    pub warning_count: usize,
}

impl RoutingConflictReport {
    pub fn has_blocking_conflicts(&self) -> bool {
        self.blocking_count > 0
    }

    pub fn can_proceed(&self, allow_warnings: bool) -> bool {
        self.blocking_count == 0 && (allow_warnings || self.warning_count == 0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioBitDepth {
    Pcm24,
    Float32,
    Float64,
}

impl AudioBitDepth {
    pub fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Pcm24 => 3,
            Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }

    pub fn playback_cpu_factor_milli(self) -> u32 {
        match self {
            Self::Pcm24 => 22,
            Self::Float32 => 18,
            Self::Float64 => 30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioCacheStatus {
    Allocating,
    Verified,
    Evicted,
    Corrupted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrozenAudioCacheHandle {
    pub cache_id: String,
    pub channel_count: u16,
    pub bit_depth: AudioBitDepth,
    pub total_samples: u64,
    pub payload_bytes: u64,
    pub audio_checksum: u64,
    pub status: AudioCacheStatus,
}

impl FrozenAudioCacheHandle {
    pub fn computed_payload_bytes(&self) -> Option<u64> {
        self.total_samples
            .checked_mul(u64::from(self.channel_count))?
            .checked_mul(self.bit_depth.bytes_per_sample())
    }

    pub fn metadata_digest(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        fnv_str(&mut h, &self.cache_id);
        fnv_u64(
            &mut h,
            u64::from(self.channel_count) ^ self.bit_depth.bytes_per_sample().rotate_left(16),
        );
        fnv_u64(
            &mut h,
            self.total_samples
                ^ self.payload_bytes.rotate_left(7)
                ^ self.audio_checksum.rotate_left(19),
        );
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiClipSnapshot {
    pub clip_id: String,
    pub start_sample: u64,
    pub end_sample: u64,
    pub muted: bool,
    pub transpose_semitones: i8,
    pub notes: Vec<MidiNoteEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationCurveMode {
    Step,
    Linear,
    Smooth,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationPoint {
    pub sample_pos: u64,
    pub value_ppm: i64,
    pub curve: AutomationCurveMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationLaneSnapshot {
    pub lane_id: String,
    pub target_slot_index: usize,
    pub parameter_key: String,
    pub enabled: bool,
    pub points: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrozenTrackSnapshot {
    pub snapshot_id: String,
    pub freeze_point_slot_index: usize,
    pub plugin_chain: Vec<PluginSlotSpec>,
    pub midi_clips: Vec<MidiClipSnapshot>,
    pub automation_lanes: Vec<AutomationLaneSnapshot>,
    pub tail_plan: TailRenderPlan,
    pub snapshot_checksum: u64,
}

impl FrozenTrackSnapshot {
    pub fn compute_checksum(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        fnv_str(&mut h, &self.snapshot_id);
        fnv_u64(&mut h, self.freeze_point_slot_index as u64);
        for s in &self.plugin_chain {
            fnv_str(&mut h, &s.plugin_id);
            fnv_u64(
                &mut h,
                (s.slot_index as u64) ^ u64::from(s.bypassed) ^ u64::from(s.declared_tail_ms),
            );
            s.parameters.iter().for_each(|(k, v)| {
                fnv_str(&mut h, k);
                fnv_u64(&mut h, *v as u64);
            });
        }
        for c in &self.midi_clips {
            fnv_str(&mut h, &c.clip_id);
            fnv_u64(&mut h, c.start_sample ^ c.end_sample ^ u64::from(c.muted));
            c.notes.iter().for_each(|n| {
                fnv_u64(
                    &mut h,
                    n.note_id ^ n.start_tick ^ n.duration_ticks ^ u64::from(n.pitch),
                )
            });
        }
        for l in &self.automation_lanes {
            fnv_str(&mut h, &l.lane_id);
            fnv_u64(&mut h, (l.target_slot_index as u64) ^ u64::from(l.enabled));
            l.points.iter().for_each(|p| {
                fnv_u64(
                    &mut h,
                    p.sample_pos ^ (p.value_ppm as u64) ^ (p.curve as u64),
                )
            });
        }
        fnv_u64(
            &mut h,
            self.tail_plan.render_end_sample ^ u64::from(self.tail_plan.tail_ms),
        );
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuSavingsReport {
    pub pre_freeze_cpu_milli: u32,
    pub frozen_zone_plugin_cpu_milli: u32,
    pub cache_playback_overhead_milli: u32,
    pub net_saved_cpu_milli: i64,
    pub pdc_latency_saved_samples: u32,
    pub recommended: bool,
    pub recommendation_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrityViolationKind {
    SnapshotChecksumMismatch,
    FrozenPluginSlotTampered,
    FrozenMidiClipTampered,
    FrozenAutomationLaneTampered,
    AudioCacheMetadataTampered,
    AudioCacheCorruptedStatus,
    MissingSnapshotInFrozenState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityViolation {
    pub kind: IntegrityViolationKind,
    pub target_id: String,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirtyStateAuditReport {
    pub clean: bool,
    pub snapshot_checksum_recorded: Option<u64>,
    pub snapshot_checksum_recomputed: Option<u64>,
    pub violations: Vec<IntegrityViolation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnfreezeRevertMode {
    PreservePostFreezeEdits,
    FullRevertToSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnfreezeRevertReceipt {
    pub restored_frozen_slots: usize,
    pub preserved_post_freeze_slots: usize,
    pub final_state: TrackFreezeState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeBeginRequest {
    pub freeze_point_slot_index: usize,
    pub content_start_sample: u64,
    pub content_end_sample: u64,
    pub tail_policy: TailRenderPolicy,
    pub bit_depth: AudioBitDepth,
    pub allow_routing_warnings: bool,
    pub cache_id: String,
    pub snapshot_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeBeginReceipt {
    pub frozen_slot_count: usize,
    pub live_post_freeze_slot_count: usize,
    pub tail_plan: TailRenderPlan,
    pub state: TrackFreezeState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeCommitReceipt {
    pub payload_bytes: u64,
    pub state: TrackFreezeState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeSpecError {
    InvalidInput(&'static str, String),
    EmptyPluginChain,
    SlotOutOfRange {
        slot_index: usize,
        slot_count: usize,
    },
    InvalidStateTransition {
        current: TrackFreezeState,
        target: TrackFreezeState,
        trigger: FreezeTransitionTrigger,
    },
    RoutingConflictBlocked {
        blocking_count: usize,
        warning_count: usize,
        first_detail_zh: String,
    },
    FrozenZoneMutationDenied {
        slot_index: usize,
        freeze_point_slot_index: usize,
    },
    MutationDeniedInTransientState(TrackFreezeState),
    CacheHandleMismatch {
        requested: String,
        active: Option<String>,
    },
    ArithmeticOverflow(&'static str),
    DirtyStateTamperDetected {
        violation_count: usize,
        first_detail_zh: String,
    },
    MissingFrozenSnapshot,
}

impl fmt::Display for FreezeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(k, v) => write!(f, "参数校验失败（{}）：{}", k, v),
            Self::EmptyPluginChain => write!(f, "轨道插件链为空，无法冻结"),
            Self::SlotOutOfRange {
                slot_index,
                slot_count,
            } => write!(f, "槽位 {} 越界（共 {}）", slot_index, slot_count),
            Self::InvalidStateTransition {
                current, target, ..
            } => {
                write!(
                    f,
                    "非法状态迁移：{} -> {}",
                    current.label_zh(),
                    target.label_zh()
                )
            }
            Self::RoutingConflictBlocked {
                blocking_count,
                warning_count,
                first_detail_zh,
            } => {
                write!(
                    f,
                    "路由冲突阻断冻结（阻断 {} 告警 {}）：{}",
                    blocking_count, warning_count, first_detail_zh
                )
            }
            Self::FrozenZoneMutationDenied {
                slot_index,
                freeze_point_slot_index,
            } => {
                write!(
                    f,
                    "槽位 {} 位于截断点 {} 内，冻结期间禁止修改",
                    slot_index, freeze_point_slot_index
                )
            }
            Self::MutationDeniedInTransientState(s) => {
                write!(f, "过渡状态「{}」禁止修改", s.label_zh())
            }
            Self::CacheHandleMismatch { requested, active } => {
                write!(
                    f,
                    "冻结音频缓存句柄不匹配：{} / {}",
                    requested,
                    active.as_deref().map_or("无", |v| v)
                )
            }
            Self::ArithmeticOverflow(op) => write!(f, "数值计算溢出：{}", op),
            Self::DirtyStateTamperDetected {
                violation_count,
                first_detail_zh,
            } => {
                write!(
                    f,
                    "检测到脏状态篡改（{} 项）：{}",
                    violation_count, first_detail_zh
                )
            }
            Self::MissingFrozenSnapshot => write!(f, "缺少已封存的轨道冻结快照"),
        }
    }
}

impl std::error::Error for FreezeSpecError {}

fn fnv_u64(h: &mut u64, v: u64) {
    for b in v.to_le_bytes() {
        *h = (*h ^ u64::from(b)).wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv_str(h: &mut u64, s: &str) {
    fnv_u64(h, s.len() as u64);
    for b in s.as_bytes() {
        *h = (*h ^ u64::from(*b)).wrapping_mul(FNV1A_PRIME);
    }
}

fn err_in(k: &'static str, v: impl Into<String>) -> FreezeSpecError {
    FreezeSpecError::InvalidInput(k, v.into())
}

fn err_tr(
    current: TrackFreezeState,
    target: TrackFreezeState,
    trigger: FreezeTransitionTrigger,
) -> FreezeSpecError {
    FreezeSpecError::InvalidStateTransition {
        current,
        target,
        trigger,
    }
}

fn mk_rc(
    kind: RoutingConflictKind,
    severity: RoutingConflictSeverity,
    route_id: String,
    slot_index: Option<usize>,
    detail_zh: String,
) -> RoutingConflictItem {
    RoutingConflictItem {
        kind,
        severity,
        route_id,
        slot_index,
        detail_zh,
    }
}

fn mk_iv(kind: IntegrityViolationKind, target_id: &str, detail_zh: &str) -> IntegrityViolation {
    IntegrityViolation {
        kind,
        target_id: target_id.to_string(),
        detail_zh: detail_zh.to_string(),
    }
}

fn check_slot(slot_index: usize, slot_count: usize) -> Result<(), FreezeSpecError> {
    if slot_index >= slot_count {
        return Err(FreezeSpecError::SlotOutOfRange {
            slot_index,
            slot_count,
        });
    }
    Ok(())
}

fn check_rate(hz: u32) -> Result<(), FreezeSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&hz) {
        return Err(err_in("采样率", format!("{} Hz 超出允许范围", hz)));
    }
    Ok(())
}

pub fn ms_to_samples_ceil(sample_rate_hz: u32, duration_ms: u32) -> Result<u64, FreezeSpecError> {
    check_rate(sample_rate_hz)?;
    let scaled = u64::from(sample_rate_hz)
        .checked_mul(u64::from(duration_ms))
        .ok_or(FreezeSpecError::ArithmeticOverflow("毫秒转采样数"))?;
    let rounded = scaled
        .checked_add(999)
        .ok_or(FreezeSpecError::ArithmeticOverflow("采样取整"))?;
    Ok(rounded / 1_000)
}

pub fn compute_tail_render_plan(
    sample_rate_hz: u32,
    content_start_sample: u64,
    content_end_sample: u64,
    frozen_slots: &[PluginSlotSpec],
    policy: &TailRenderPolicy,
) -> Result<TailRenderPlan, FreezeSpecError> {
    check_rate(sample_rate_hz)?;
    if content_start_sample >= content_end_sample {
        return Err(err_in("渲染区间", "起始采样必须小于结束采样"));
    }
    let (raw_ms, cap_ms, mode_zh) = match policy {
        TailRenderPolicy::FixedMs(ms) if *ms <= MAX_TAIL_DURATION_MS => {
            (*ms, MAX_TAIL_DURATION_MS, "固定尾音")
        }
        TailRenderPolicy::PluginDeclaredMax {
            safety_margin_ms,
            hard_cap_ms,
        } if (1..=MAX_TAIL_DURATION_MS).contains(hard_cap_ms) => {
            let m = frozen_slots
                .iter()
                .filter(|s| !s.bypassed)
                .map(|s| s.declared_tail_ms)
                .max()
                .map_or(0, |v| v);
            (
                m.saturating_add(*safety_margin_ms),
                *hard_cap_ms,
                "按插件声明尾音",
            )
        }
        TailRenderPolicy::AutoSilenceFloor {
            threshold_mdb,
            probe_window_ms,
            detected_tail_ms,
            hard_cap_ms,
        } if (-14_400..=0).contains(threshold_mdb)
            && *probe_window_ms > 0
            && (1..=MAX_TAIL_DURATION_MS).contains(hard_cap_ms) =>
        {
            (
                detected_tail_ms.saturating_add(*probe_window_ms),
                *hard_cap_ms,
                "静音探测尾音",
            )
        }
        _ => return Err(err_in("尾音策略", "尾音参数或硬上限无效")),
    };
    let clamped_by_cap = raw_ms > cap_ms;
    let tail_ms = raw_ms.min(cap_ms);
    let tail_samples = ms_to_samples_ceil(sample_rate_hz, tail_ms)?;
    let render_end_sample = content_end_sample
        .checked_add(tail_samples)
        .ok_or(FreezeSpecError::ArithmeticOverflow("尾音结束采样"))?;
    let summary_zh = if clamped_by_cap {
        format!("{}：{}ms 已按上限裁剪为 {}ms", mode_zh, raw_ms, tail_ms)
    } else {
        format!("{}：延长 {}ms（{} 采样）", mode_zh, tail_ms, tail_samples)
    };
    Ok(TailRenderPlan {
        tail_ms,
        tail_samples,
        render_end_sample,
        clamped_by_cap,
        summary_zh,
    })
}

pub fn analyze_routing_conflicts(
    track_id: &str,
    fp: usize,
    slot_count: usize,
    topology: &TrackRoutingTopology,
) -> Result<RoutingConflictReport, FreezeSpecError> {
    use RoutingConflictKind as K;
    use RoutingConflictSeverity as S;
    if track_id.trim().is_empty() {
        return Err(err_in("轨道标识", "不能为空"));
    }
    if slot_count == 0 {
        return Err(FreezeSpecError::EmptyPluginChain);
    }
    check_slot(fp, slot_count)?;
    let mut items = Vec::new();
    if topology.feedback_cycle_tracks.contains(track_id) {
        let id = format!("fb-{}", track_id);
        items.push(mk_rc(
            K::FeedbackLoopDetected,
            S::Blocking,
            id,
            None,
            "路由反馈环路".into(),
        ));
    }
    for sc in &topology.sidechain_inputs {
        check_slot(sc.target_slot_index, slot_count)?;
        if sc.target_slot_index <= fp {
            let idx = Some(sc.target_slot_index);
            let id = sc.route_id.clone();
            let (k, s, m) = if sc.enabled {
                (
                    K::PreFreezeSidechainLiveDependency,
                    S::Blocking,
                    "冻结区段存在实时侧链".into(),
                )
            } else {
                (
                    K::DisabledExternalRouteNotice,
                    S::Warning,
                    "冻结区段存在已禁用侧链".into(),
                )
            };
            items.push(mk_rc(k, s, id, idx, m));
        }
    }
    for send in &topology.sends {
        let id = send.route_id.clone();
        if let Some(t) = send.tap_slot_index {
            check_slot(t, slot_count)?;
            if send.enabled && t < fp {
                items.push(mk_rc(
                    K::PreFaderSendInsideFrozenZone,
                    S::Blocking,
                    id,
                    Some(t),
                    "发送位于冻结区段内".into(),
                ));
            }
        } else if send.enabled && matches!(send.tap_point, SendTapPoint::PreFader) {
            items.push(mk_rc(
                K::PreFaderSendInsideFrozenZone,
                S::Warning,
                id,
                None,
                "推子前发送改读截断点输出".into(),
            ));
        }
    }
    for tap in &topology.downstream_taps {
        if let Some(s) = tap.tap_slot_index {
            check_slot(s, slot_count)?;
            if tap.requires_live_dry_signal && s < fp {
                let id = format!("ds-{}", tap.consumer_track_id);
                items.push(mk_rc(
                    K::DownstreamDryTapBroken,
                    S::Blocking,
                    id,
                    Some(s),
                    "下游干声监听被阻断".into(),
                ));
            }
        }
    }
    let blocking_count = items
        .iter()
        .filter(|i| matches!(i.severity, S::Blocking))
        .count();
    let warning_count = items.len().saturating_sub(blocking_count);
    Ok(RoutingConflictReport {
        freeze_point_slot_index: fp,
        items,
        blocking_count,
        warning_count,
    })
}

pub fn estimate_cpu_savings(
    slots: &[PluginSlotSpec],
    fp: usize,
    sample_rate_hz: u32,
    channel_count: u16,
    bit_depth: AudioBitDepth,
) -> Result<CpuSavingsReport, FreezeSpecError> {
    if slots.is_empty() {
        return Err(FreezeSpecError::EmptyPluginChain);
    }
    check_slot(fp, slots.len())?;
    check_rate(sample_rate_hz)?;
    if channel_count == 0 || channel_count > MAX_CHANNEL_COUNT {
        return Err(err_in("声道数", format!("{} 无效", channel_count)));
    }
    let (mut frozen_cpu, mut post_cpu, mut pdc) = (0u32, 0u32, 0u32);
    for (i, s) in slots.iter().enumerate().filter(|(_, s)| !s.bypassed) {
        if i <= fp {
            frozen_cpu = frozen_cpu.saturating_add(s.cpu_cost_milli_percent);
            pdc = pdc.saturating_add(s.latency_samples);
        } else {
            post_cpu = post_cpu.saturating_add(s.cpu_cost_milli_percent);
        }
    }
    let pre_cpu = frozen_cpu.saturating_add(post_cpu);
    let scale = (u64::from(sample_rate_hz).saturating_add(47_999) / 48_000).max(1);
    let raw_oh = u64::from(bit_depth.playback_cpu_factor_milli())
        .saturating_mul(u64::from(channel_count))
        .saturating_mul(scale);
    let cache_oh = u32::try_from(raw_oh).map_or(u32::MAX, |v| v);
    let net = i64::from(pre_cpu) - i64::from(post_cpu.saturating_add(cache_oh));
    let recommended = net >= MIN_RECOMMENDED_SAVINGS_MILLI;
    let recommendation_zh = if recommended {
        format!(
            "建议冻结：净释放 CPU {:.2}%（延迟减少 {} 采样）",
            (net as f64) / 1000.0,
            pdc
        )
    } else if net > 0 {
        format!("收益有限：仅净释放 CPU {:.2}%", (net as f64) / 1000.0)
    } else {
        format!(
            "不建议冻结：回放开销高于释放算力（净变化 {:.2}%）",
            (net as f64) / 1000.0
        )
    };
    Ok(CpuSavingsReport {
        pre_freeze_cpu_milli: pre_cpu,
        frozen_zone_plugin_cpu_milli: frozen_cpu,
        cache_playback_overhead_milli: cache_oh,
        net_saved_cpu_milli: net,
        pdc_latency_saved_samples: pdc,
        recommended,
        recommendation_zh,
    })
}

#[derive(Debug, Clone)]
pub struct TrackFreezeSession {
    pub track_id: String,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub state: TrackFreezeState,
    pub freeze_point_slot_index: Option<usize>,
    pub plugin_chain: Vec<PluginSlotSpec>,
    pub midi_clips: Vec<MidiClipSnapshot>,
    pub automation_lanes: Vec<AutomationLaneSnapshot>,
    pub routing: TrackRoutingTopology,
    pub active_snapshot: Option<FrozenTrackSnapshot>,
    pub audio_cache: Option<FrozenAudioCacheHandle>,
    pub recorded_cache_digest: Option<u64>,
    pub transition_log: Vec<(TrackFreezeState, TrackFreezeState, FreezeTransitionTrigger)>,
}

use FreezeSpecError as Er;
use FreezeTransitionTrigger as Tr;
use TrackFreezeState as St;

impl TrackFreezeSession {
    pub fn new(
        track_id: String,
        sample_rate_hz: u32,
        channel_count: u16,
        plugin_chain: Vec<PluginSlotSpec>,
        midi_clips: Vec<MidiClipSnapshot>,
        automation_lanes: Vec<AutomationLaneSnapshot>,
        routing: TrackRoutingTopology,
    ) -> Result<Self, FreezeSpecError> {
        if track_id.trim().is_empty() {
            return Err(err_in("轨道标识", "不能为空"));
        }
        check_rate(sample_rate_hz)?;
        if channel_count == 0 || channel_count > MAX_CHANNEL_COUNT {
            return Err(err_in("声道数", format!("{} 无效", channel_count)));
        }
        if plugin_chain.len() > MAX_PLUGIN_SLOTS
            || plugin_chain
                .iter()
                .enumerate()
                .any(|(i, s)| s.slot_index != i)
        {
            return Err(err_in("插件槽位", "槽位数量超限或索引不连续"));
        }
        Ok(Self {
            track_id,
            sample_rate_hz,
            channel_count,
            state: St::Active,
            freeze_point_slot_index: None,
            plugin_chain,
            midi_clips,
            automation_lanes,
            routing,
            active_snapshot: None,
            audio_cache: None,
            recorded_cache_digest: None,
            transition_log: Vec::new(),
        })
    }

    pub fn slot_domain(&self, slot_index: usize) -> Result<SlotExecutionDomain, FreezeSpecError> {
        let slot = self
            .plugin_chain
            .get(slot_index)
            .ok_or(Er::SlotOutOfRange {
                slot_index,
                slot_count: self.plugin_chain.len(),
            })?;
        if slot.bypassed {
            return Ok(SlotExecutionDomain::Bypassed);
        }
        match self.freeze_point_slot_index {
            Some(fp) if self.state.is_audio_locked() && slot_index <= fp => {
                Ok(SlotExecutionDomain::FrozenOffline)
            }
            _ => Ok(SlotExecutionDomain::LivePostFreeze),
        }
    }

    pub fn preview_routing_conflicts(
        &self,
        fp: usize,
    ) -> Result<RoutingConflictReport, FreezeSpecError> {
        analyze_routing_conflicts(&self.track_id, fp, self.plugin_chain.len(), &self.routing)
    }

    pub fn preview_cpu_savings(
        &self,
        fp: usize,
        bit_depth: AudioBitDepth,
    ) -> Result<CpuSavingsReport, FreezeSpecError> {
        estimate_cpu_savings(
            &self.plugin_chain,
            fp,
            self.sample_rate_hz,
            self.channel_count,
            bit_depth,
        )
    }

    fn transition(
        &mut self,
        to: TrackFreezeState,
        trigger: FreezeTransitionTrigger,
    ) -> Result<(), FreezeSpecError> {
        if !self.state.can_transition_to(to) {
            return Err(err_tr(self.state, to, trigger));
        }
        let from = self.state;
        self.state = to;
        self.transition_log.push((from, to, trigger));
        Ok(())
    }

    pub fn begin_freeze(
        &mut self,
        req: FreezeBeginRequest,
    ) -> Result<FreezeBeginReceipt, FreezeSpecError> {
        if req.cache_id.trim().is_empty() || req.snapshot_id.trim().is_empty() {
            return Err(err_in("缓存或快照标识", "不能为空"));
        }
        if !self.state.can_transition_to(St::Freezing) {
            return Err(err_tr(self.state, St::Freezing, Tr::BeginFreezeRender));
        }
        let report = self.preview_routing_conflicts(req.freeze_point_slot_index)?;
        if !report.can_proceed(req.allow_routing_warnings) {
            let first = report
                .items
                .first()
                .map_or_else(|| "存在路由冲突".into(), |i| i.detail_zh.clone());
            return Err(Er::RoutingConflictBlocked {
                blocking_count: report.blocking_count,
                warning_count: report.warning_count,
                first_detail_zh: first,
            });
        }
        let fp = req.freeze_point_slot_index;
        let tail_plan = compute_tail_render_plan(
            self.sample_rate_hz,
            req.content_start_sample,
            req.content_end_sample,
            &self.plugin_chain[..=fp],
            &req.tail_policy,
        )?;
        let total_samples = req
            .content_end_sample
            .saturating_sub(req.content_start_sample)
            .checked_add(tail_plan.tail_samples)
            .ok_or(Er::ArithmeticOverflow("总采样数"))?;
        let payload_bytes = total_samples
            .checked_mul(u64::from(self.channel_count))
            .and_then(|v| v.checked_mul(req.bit_depth.bytes_per_sample()))
            .ok_or(Er::ArithmeticOverflow("缓存字节数"))?;
        let mut snap = FrozenTrackSnapshot {
            snapshot_id: req.snapshot_id,
            freeze_point_slot_index: fp,
            plugin_chain: self.plugin_chain.clone(),
            midi_clips: self.midi_clips.clone(),
            automation_lanes: self.automation_lanes.clone(),
            tail_plan: tail_plan.clone(),
            snapshot_checksum: 0,
        };
        snap.snapshot_checksum = snap.compute_checksum();
        let cache = FrozenAudioCacheHandle {
            cache_id: req.cache_id,
            channel_count: self.channel_count,
            bit_depth: req.bit_depth,
            total_samples,
            payload_bytes,
            audio_checksum: 0,
            status: AudioCacheStatus::Allocating,
        };
        self.transition(St::Freezing, Tr::BeginFreezeRender)?;
        self.freeze_point_slot_index = Some(fp);
        self.active_snapshot = Some(snap);
        self.audio_cache = Some(cache);
        self.recorded_cache_digest = None;
        let frozen = fp + 1;
        Ok(FreezeBeginReceipt {
            frozen_slot_count: frozen,
            live_post_freeze_slot_count: self.plugin_chain.len().saturating_sub(frozen),
            tail_plan,
            state: self.state,
        })
    }

    pub fn commit_freeze_render(
        &mut self,
        cache_id: &str,
        checksum: u64,
    ) -> Result<FreezeCommitReceipt, FreezeSpecError> {
        if checksum == 0 {
            return Err(err_in("音频校验和", "不能为零"));
        }
        if !self.state.can_transition_to(St::Frozen) {
            return Err(err_tr(self.state, St::Frozen, Tr::CommitFrozenCache));
        }
        if self.active_snapshot.is_none() {
            return Err(Er::MissingFrozenSnapshot);
        }
        let cache = match self.audio_cache.as_mut() {
            Some(h) if h.cache_id == cache_id => h,
            other => {
                return Err(Er::CacheHandleMismatch {
                    requested: cache_id.into(),
                    active: other.map(|h| h.cache_id.clone()),
                });
            }
        };
        cache.audio_checksum = checksum;
        cache.status = AudioCacheStatus::Verified;
        let payload_bytes = cache.payload_bytes;
        self.recorded_cache_digest = Some(cache.metadata_digest());
        self.transition(St::Frozen, Tr::CommitFrozenCache)?;
        Ok(FreezeCommitReceipt {
            payload_bytes,
            state: self.state,
        })
    }

    pub fn abort_freeze_render(&mut self, _reason_zh: &str) -> Result<(), FreezeSpecError> {
        if !matches!(self.state, St::Freezing) {
            return Err(err_tr(self.state, St::Active, Tr::AbortFreezeRender));
        }
        if let Some(c) = self.audio_cache.as_mut() {
            c.status = AudioCacheStatus::Evicted;
        }
        (
            self.freeze_point_slot_index,
            self.active_snapshot,
            self.audio_cache,
            self.recorded_cache_digest,
        ) = (None, None, None, None);
        self.transition(St::Active, Tr::AbortFreezeRender)
    }

    fn verify_slot_mutable(&self, slot_index: usize) -> Result<(), FreezeSpecError> {
        check_slot(slot_index, self.plugin_chain.len())?;
        match self.state {
            St::Active => Ok(()),
            St::Frozen => {
                let fp = self
                    .freeze_point_slot_index
                    .ok_or(Er::MissingFrozenSnapshot)?;
                if slot_index <= fp {
                    return Err(Er::FrozenZoneMutationDenied {
                        slot_index,
                        freeze_point_slot_index: fp,
                    });
                }
                Ok(())
            }
            St::Freezing | St::Unfreezing => Err(Er::MutationDeniedInTransientState(self.state)),
        }
    }

    pub fn update_post_freeze_plugin_param(
        &mut self,
        slot_index: usize,
        param_key: &str,
        value: i64,
    ) -> Result<(), FreezeSpecError> {
        if param_key.trim().is_empty() {
            return Err(err_in("插件参数键名", "不能为空"));
        }
        self.verify_slot_mutable(slot_index)?;
        if let Some(slot) = self.plugin_chain.get_mut(slot_index) {
            slot.parameters.insert(param_key.to_string(), value);
        }
        Ok(())
    }

    pub fn set_post_freeze_plugin_bypass(
        &mut self,
        slot_index: usize,
        bypassed: bool,
    ) -> Result<(), FreezeSpecError> {
        self.verify_slot_mutable(slot_index)?;
        if let Some(slot) = self.plugin_chain.get_mut(slot_index) {
            slot.bypassed = bypassed;
        }
        Ok(())
    }

    pub fn audit_dirty_state(&self) -> DirtyStateAuditReport {
        use IntegrityViolationKind as V;
        let mut vs = Vec::new();
        let (mut rec, mut recomp) = (None, None);
        let mut add = |k, t: &str, d: &str| vs.push(mk_iv(k, t, d));
        if matches!(self.state, St::Frozen | St::Unfreezing) {
            if let Some(snap) = &self.active_snapshot {
                let cs = snap.compute_checksum();
                (rec, recomp) = (Some(snap.snapshot_checksum), Some(cs));
                if cs != snap.snapshot_checksum {
                    add(
                        V::SnapshotChecksumMismatch,
                        &snap.snapshot_id,
                        "快照校验和不匹配",
                    );
                }
                let fp = snap.freeze_point_slot_index;
                for i in 0..=fp {
                    if self.plugin_chain.get(i) != snap.plugin_chain.get(i) {
                        add(
                            V::FrozenPluginSlotTampered,
                            &format!("slot-{i}"),
                            "冻结槽位被篡改",
                        );
                    }
                }
                if self.midi_clips != snap.midi_clips {
                    add(V::FrozenMidiClipTampered, &self.track_id, "MIDI 片段被篡改");
                }
                let cur_lanes = self
                    .automation_lanes
                    .iter()
                    .filter(|l| l.target_slot_index <= fp);
                let snap_lanes = snap
                    .automation_lanes
                    .iter()
                    .filter(|l| l.target_slot_index <= fp);
                if cur_lanes.ne(snap_lanes) {
                    add(
                        V::FrozenAutomationLaneTampered,
                        &self.track_id,
                        "自动化包络被篡改",
                    );
                }
            } else {
                add(
                    V::MissingSnapshotInFrozenState,
                    &self.track_id,
                    "冻结态缺失无损快照",
                );
            }
            if let Some(c) = &self.audio_cache {
                if !matches!(c.status, AudioCacheStatus::Verified) {
                    add(
                        V::AudioCacheCorruptedStatus,
                        &c.cache_id,
                        "音频缓存状态异常",
                    );
                }
                if c.computed_payload_bytes() != Some(c.payload_bytes)
                    || self
                        .recorded_cache_digest
                        .is_some_and(|d| d != c.metadata_digest())
                {
                    add(
                        V::AudioCacheMetadataTampered,
                        &c.cache_id,
                        "缓存元数据摘要不匹配",
                    );
                }
            } else {
                add(V::AudioCacheCorruptedStatus, &self.track_id, "音频缓存缺失");
            }
        }
        DirtyStateAuditReport {
            clean: vs.is_empty(),
            snapshot_checksum_recorded: rec,
            snapshot_checksum_recomputed: recomp,
            violations: vs,
        }
    }

    pub fn unfreeze_revert(
        &mut self,
        mode: UnfreezeRevertMode,
        force_on_dirty: bool,
    ) -> Result<UnfreezeRevertReceipt, FreezeSpecError> {
        if !matches!(self.state, St::Frozen) {
            return Err(err_tr(self.state, St::Unfreezing, Tr::BeginUnfreezeRevert));
        }
        let audit = self.audit_dirty_state();
        if !audit.clean && !force_on_dirty {
            let first = audit
                .violations
                .first()
                .map_or_else(|| "脏状态校验失败".into(), |v| v.detail_zh.clone());
            return Err(Er::DirtyStateTamperDetected {
                violation_count: audit.violations.len(),
                first_detail_zh: first,
            });
        }
        self.transition(St::Unfreezing, Tr::BeginUnfreezeRevert)?;
        let Some(snapshot) = self.active_snapshot.clone() else {
            let _ = self.transition(St::Frozen, Tr::RollbackUnfreezeToFrozen);
            return Err(Er::MissingFrozenSnapshot);
        };
        let fp = snapshot.freeze_point_slot_index;
        let frozen_count = fp.saturating_add(1);
        let mut preserved = 0usize;
        if matches!(mode, UnfreezeRevertMode::FullRevertToSnapshot) {
            self.plugin_chain = snapshot.plugin_chain;
            self.automation_lanes = snapshot.automation_lanes;
        } else {
            self.plugin_chain = snapshot
                .plugin_chain
                .into_iter()
                .enumerate()
                .map(|(i, s)| {
                    if i > fp {
                        if let Some(live) = self.plugin_chain.get(i) {
                            preserved = preserved.saturating_add(1);
                            return live.clone();
                        }
                    }
                    s
                })
                .collect();
            let mut lanes: Vec<_> = snapshot
                .automation_lanes
                .into_iter()
                .filter(|l| l.target_slot_index <= fp)
                .collect();
            lanes.extend(
                self.automation_lanes
                    .iter()
                    .filter(|l| l.target_slot_index > fp)
                    .cloned(),
            );
            self.automation_lanes = lanes;
        }
        self.midi_clips = snapshot.midi_clips;
        if let Some(c) = self.audio_cache.as_mut() {
            c.status = AudioCacheStatus::Evicted;
        }
        (
            self.audio_cache,
            self.recorded_cache_digest,
            self.active_snapshot,
            self.freeze_point_slot_index,
        ) = (None, None, None, None);
        self.transition(St::Active, Tr::CommitUnfreezeActive)?;
        Ok(UnfreezeRevertReceipt {
            restored_frozen_slots: frozen_count,
            preserved_post_freeze_slots: preserved,
            final_state: self.state,
        })
    }
}

#[cfg(test)]
mod tests;
