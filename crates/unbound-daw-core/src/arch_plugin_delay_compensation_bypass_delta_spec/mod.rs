use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassMode {
    Active,
    SoftBypassPreserveLatency,
    HardBypassReleaseLatency,
    OfflineSuspended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeltaHoldPolicy {
    AlwaysPreserveDuringPlayback,
    PreserveWithinThreshold { max_hold_samples: u64 },
    ReleaseAtTransportStop,
    ReleaseImmediatelyWithCrossfade,
    StrictZeroGlitchLock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DriftReconciliationPolicy {
    HoldLatchedUntilActive,
    UpdateHoldLineOnTransportStop,
    TrackReportedLatencyWithRamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    RaisedCosine,
    SmoothStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportState {
    Stopped,
    Playing,
    Recording,
    OfflineBouncing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackKind {
    AudioTrack,
    InstrumentTrack,
    GroupBus,
    AuxSendBus,
    SidechainBus,
    MasterBus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RouteKind {
    MainOutput,
    PreFaderSend,
    PostFaderSend,
    SidechainTap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DelayLineState {
    BypassedZero,
    Prewarming,
    Primed,
    ActiveHolding,
    Draining,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GlitchRiskLevel {
    ZeroGlitch,
    CrossfadeMitigated,
    TopologyRebalanceRequired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdcBypassDeltaError {
    InvalidSampleRate(u32),
    InvalidCrossfadeRange {
        min_samples: u32,
        max_samples: u32,
    },
    CrossfadeOutOfRange {
        requested: u32,
        min_samples: u32,
        max_samples: u32,
    },
    InvalidLatencyLimit {
        latency_samples: u64,
        max_samples: u64,
    },
    EmptyIdentifier {
        field: String,
    },
    TrackAlreadyExists(String),
    TrackNotFound(String),
    PluginSlotAlreadyExists {
        track_id: String,
        slot_index: u16,
    },
    PluginSlotNotFound {
        track_id: String,
        slot_index: u16,
    },
    SelfRoutingDisallowed(String),
    DuplicateRoute {
        source_track: String,
        target_track: String,
        kind: RouteKind,
    },
    RouteNotFound {
        source_track: String,
        target_track: String,
        kind: RouteKind,
    },
    CyclicRoutingGraph {
        source_track: String,
        target_track: String,
    },
    StrictZeroGlitchLockViolation {
        track_id: String,
        slot_index: u16,
    },
    SampleClockRegression {
        previous_sample: u64,
        provided_sample: u64,
    },
    EmptyBatchToggleRequest,
    SnapshotNotFound(u64),
    InvalidCrossfadePosition {
        step: u32,
        total_steps: u32,
    },
    DelayLineCapacityExceeded {
        required_samples: u64,
        capacity_samples: u64,
    },
    TransportNotStoppedForFlush(TransportState),
}

impl fmt::Display for PdcBypassDeltaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "无效的工程采样率：{} 赫兹，必须在 8000 至 384000 赫兹范围内",
                    rate
                )
            }
            Self::InvalidCrossfadeRange {
                min_samples,
                max_samples,
            } => write!(
                f,
                "交叉淡化样本区间无效：最小 {} 样本大于最大 {} 样本或上限为零",
                min_samples, max_samples
            ),
            Self::CrossfadeOutOfRange {
                requested,
                min_samples,
                max_samples,
            } => write!(
                f,
                "请求的交叉淡化长度 {} 样本超出允许区间 [{}..={}]",
                requested, min_samples, max_samples
            ),
            Self::InvalidLatencyLimit {
                latency_samples,
                max_samples,
            } => write!(
                f,
                "插件延迟 {} 样本超过系统允许上限 {} 样本",
                latency_samples, max_samples
            ),
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段“{}”不能为空或仅包含空白字符", field)
            }
            Self::TrackAlreadyExists(track_id) => {
                write!(f, "轨道或总线“{}”已存在，禁止重复注册", track_id)
            }
            Self::TrackNotFound(track_id) => {
                write!(f, "未找到指定的轨道或总线“{}”", track_id)
            }
            Self::PluginSlotAlreadyExists {
                track_id,
                slot_index,
            } => write!(
                f,
                "轨道“{}”的插槽 {} 已存在插件实例，禁止重复占用",
                track_id, slot_index
            ),
            Self::PluginSlotNotFound {
                track_id,
                slot_index,
            } => write!(
                f,
                "轨道“{}”中未找到插槽 {} 的插件实例",
                track_id, slot_index
            ),
            Self::SelfRoutingDisallowed(track_id) => {
                write!(f, "轨道“{}”不允许路由至自身形成自环", track_id)
            }
            Self::DuplicateRoute {
                source_track,
                target_track,
                kind,
            } => write!(
                f,
                "路由连接已存在：{} -> {}（类型：{:?}）",
                source_track, target_track, kind
            ),
            Self::RouteNotFound {
                source_track,
                target_track,
                kind,
            } => write!(
                f,
                "未找到路由连接：{} -> {}（类型：{:?}）",
                source_track, target_track, kind
            ),
            Self::CyclicRoutingGraph {
                source_track,
                target_track,
            } => write!(
                f,
                "添加路由 {} -> {} 将在延迟补偿图中引入环路，已被拒绝",
                source_track, target_track
            ),
            Self::StrictZeroGlitchLockViolation {
                track_id,
                slot_index,
            } => write!(
                f,
                "当前处于严格零毛刺锁定策略，禁止对轨道“{}”插槽 {} 执行会改变全局延迟拓扑的硬旁路释放",
                track_id, slot_index
            ),
            Self::SampleClockRegression {
                previous_sample,
                provided_sample,
            } => write!(
                f,
                "采样时钟发生倒退：上次记录为 {}，本次传入为 {}",
                previous_sample, provided_sample
            ),
            Self::EmptyBatchToggleRequest => {
                write!(f, "批量旁路切换请求不能为空列表")
            }
            Self::SnapshotNotFound(snapshot_id) => {
                write!(f, "未找到编号为 {} 的延迟补偿状态快照", snapshot_id)
            }
            Self::InvalidCrossfadePosition { step, total_steps } => write!(
                f,
                "交叉淡化采样步进位置无效：当前步 {}，总步数 {}",
                step, total_steps
            ),
            Self::DelayLineCapacityExceeded {
                required_samples,
                capacity_samples,
            } => write!(
                f,
                "旁路延迟线缓冲需求 {} 样本超过预分配容量上限 {} 样本",
                required_samples, capacity_samples
            ),
            Self::TransportNotStoppedForFlush(state) => write!(
                f,
                "仅允许在走带停止状态下收敛释放挂起的延迟差值，当前走带状态为 {:?}",
                state
            ),
        }
    }
}

impl Error for PdcBypassDeltaError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcBypassConfig {
    pub sample_rate_hz: u32,
    pub max_plugin_latency_samples: u64,
    pub delay_line_capacity_samples: u64,
    pub min_crossfade_samples: u32,
    pub max_crossfade_samples: u32,
    pub default_crossfade_samples: u32,
    pub default_crossfade_curve: CrossfadeCurve,
    pub default_hold_policy: DeltaHoldPolicy,
    pub drift_policy: DriftReconciliationPolicy,
    pub preserve_latency_for_offline_suspend: bool,
}

impl PdcBypassConfig {
    pub fn studio_default(sample_rate_hz: u32) -> Result<Self, PdcBypassDeltaError> {
        let default_cf = sample_rate_hz / 200;
        let config = Self {
            sample_rate_hz,
            max_plugin_latency_samples: u64::from(sample_rate_hz) * 4,
            delay_line_capacity_samples: u64::from(sample_rate_hz) * 4,
            min_crossfade_samples: 16,
            max_crossfade_samples: sample_rate_hz / 10,
            default_crossfade_samples: default_cf.clamp(16, sample_rate_hz / 10),
            default_crossfade_curve: CrossfadeCurve::EqualPower,
            default_hold_policy: DeltaHoldPolicy::AlwaysPreserveDuringPlayback,
            drift_policy: DriftReconciliationPolicy::HoldLatchedUntilActive,
            preserve_latency_for_offline_suspend: false,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), PdcBypassDeltaError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(PdcBypassDeltaError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.max_crossfade_samples == 0
            || self.min_crossfade_samples > self.max_crossfade_samples
        {
            return Err(PdcBypassDeltaError::InvalidCrossfadeRange {
                min_samples: self.min_crossfade_samples,
                max_samples: self.max_crossfade_samples,
            });
        }
        if self.default_crossfade_samples < self.min_crossfade_samples
            || self.default_crossfade_samples > self.max_crossfade_samples
        {
            return Err(PdcBypassDeltaError::CrossfadeOutOfRange {
                requested: self.default_crossfade_samples,
                min_samples: self.min_crossfade_samples,
                max_samples: self.max_crossfade_samples,
            });
        }
        if self.max_plugin_latency_samples == 0 {
            return Err(PdcBypassDeltaError::InvalidLatencyLimit {
                latency_samples: 0,
                max_samples: 0,
            });
        }
        if self.delay_line_capacity_samples < self.max_plugin_latency_samples {
            return Err(PdcBypassDeltaError::DelayLineCapacityExceeded {
                required_samples: self.max_plugin_latency_samples,
                capacity_samples: self.delay_line_capacity_samples,
            });
        }
        Ok(())
    }

    pub fn crossfade_duration_ms(&self, samples: u32) -> f64 {
        f64::from(samples) * 1_000.0 / f64::from(self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGainPair {
    pub wet_gain: f64,
    pub dry_delay_gain: f64,
}

pub fn evaluate_crossfade_gains(
    curve: CrossfadeCurve,
    step: u32,
    total_steps: u32,
    entering_bypass: bool,
) -> Result<CrossfadeGainPair, PdcBypassDeltaError> {
    if total_steps == 0 || step > total_steps {
        return Err(PdcBypassDeltaError::InvalidCrossfadePosition { step, total_steps });
    }
    let t = f64::from(step) / f64::from(total_steps);
    let (from_gain, to_gain) = match curve {
        CrossfadeCurve::Linear => (1.0 - t, t),
        CrossfadeCurve::EqualPower => {
            let angle = t * core::f64::consts::FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        CrossfadeCurve::RaisedCosine => {
            let w = 0.5 * (1.0 - (core::f64::consts::PI * t).cos());
            (1.0 - w, w)
        }
        CrossfadeCurve::SmoothStep => {
            let w = t * t * (3.0 - 2.0 * t);
            (1.0 - w, w)
        }
    };
    if entering_bypass {
        Ok(CrossfadeGainPair {
            wet_gain: from_gain,
            dry_delay_gain: to_gain,
        })
    } else {
        Ok(CrossfadeGainPair {
            wet_gain: to_gain,
            dry_delay_gain: from_gain,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSlotDescriptor {
    pub track_id: String,
    pub slot_index: u16,
    pub plugin_id: String,
    pub plugin_name: String,
    pub reported_latency_samples: u64,
    pub supports_native_pdc_bypass: bool,
    pub policy_override: Option<DeltaHoldPolicy>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginLatencyNode {
    pub slot_index: u16,
    pub plugin_id: String,
    pub plugin_name: String,
    pub reported_latency_samples: u64,
    pub latched_latency_samples: u64,
    pub effective_dsp_latency_samples: u64,
    pub bypass_hold_delta_samples: u64,
    pub pending_release_samples: u64,
    pub mode: BypassMode,
    pub delay_line_state: DelayLineState,
    pub supports_native_pdc_bypass: bool,
    pub policy_override: Option<DeltaHoldPolicy>,
    pub last_toggle_sample: u64,
    pub toggle_count: u64,
}

impl PluginLatencyNode {
    pub fn total_compensated_latency_samples(&self) -> u64 {
        self.effective_dsp_latency_samples
            .saturating_add(self.bypass_hold_delta_samples)
    }

    pub fn latency_drift_samples(&self) -> i64 {
        let reported = self.reported_latency_samples as i128;
        let latched = self.latched_latency_samples as i128;
        (reported - latched).clamp(i64::MIN as i128, i64::MAX as i128) as i64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackNode {
    pub track_id: String,
    pub kind: TrackKind,
    pub slots: BTreeMap<u16, PluginLatencyNode>,
}

impl TrackNode {
    pub fn local_active_dsp_latency_samples(&self) -> u64 {
        self.slots.values().fold(0u64, |acc, s| {
            acc.saturating_add(s.effective_dsp_latency_samples)
        })
    }

    pub fn local_bypass_hold_delta_samples(&self) -> u64 {
        self.slots.values().fold(0u64, |acc, s| {
            acc.saturating_add(s.bypass_hold_delta_samples)
        })
    }

    pub fn local_total_latency_samples(&self) -> u64 {
        self.slots.values().fold(0u64, |acc, s| {
            acc.saturating_add(s.total_compensated_latency_samples())
        })
    }

    pub fn local_pending_release_samples(&self) -> u64 {
        self.slots
            .values()
            .fold(0u64, |acc, s| acc.saturating_add(s.pending_release_samples))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RouteEdge {
    pub source_track: String,
    pub target_track: String,
    pub kind: RouteKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPdcEvaluation {
    pub track_id: String,
    pub kind: TrackKind,
    pub local_dsp_latency_samples: u64,
    pub local_bypass_hold_delta_samples: u64,
    pub local_total_latency_samples: u64,
    pub upstream_max_latency_samples: u64,
    pub cumulative_output_latency_samples: u64,
    pub pending_release_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeAlignmentCompensation {
    pub edge: RouteEdge,
    pub source_cumulative_latency_samples: u64,
    pub target_max_upstream_latency_samples: u64,
    pub alignment_compensation_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcGraphEvaluation {
    pub tracks: BTreeMap<String, TrackPdcEvaluation>,
    pub edge_alignments: Vec<EdgeAlignmentCompensation>,
    pub global_max_latency_samples: u64,
    pub total_bypass_hold_delta_samples: u64,
    pub total_pending_release_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BypassToggleRequest {
    pub track_id: String,
    pub slot_index: u16,
    pub target_mode: BypassMode,
    pub sample_clock: u64,
    pub crossfade_override_samples: Option<u32>,
    pub curve_override: Option<CrossfadeCurve>,
    pub force_immediate_release: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BypassTransitionPlan {
    pub track_id: String,
    pub slot_index: u16,
    pub plugin_id: String,
    pub from_mode: BypassMode,
    pub applied_mode: BypassMode,
    pub reported_latency_samples: u64,
    pub hold_delta_before_samples: u64,
    pub hold_delta_after_samples: u64,
    pub net_slot_latency_shift_samples: i64,
    pub global_max_latency_before_samples: u64,
    pub global_max_latency_after_samples: u64,
    pub crossfade_samples: u32,
    pub crossfade_curve: CrossfadeCurve,
    pub delay_line_state_after: DelayLineState,
    pub requires_global_pdc_rebalance: bool,
    pub deferred_release_pending: bool,
    pub glitch_risk: GlitchRiskLevel,
    pub affected_tracks: BTreeSet<String>,
    pub edge_delta_shifts: BTreeMap<RouteEdge, i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchBypassReport {
    pub sample_clock: u64,
    pub plans: Vec<BypassTransitionPlan>,
    pub global_max_latency_before_samples: u64,
    pub global_max_latency_after_samples: u64,
    pub any_global_rebalance_required: bool,
    pub highest_glitch_risk: GlitchRiskLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeferredReleaseFlushReport {
    pub sample_clock: u64,
    pub flushed_slots: Vec<(String, u16, u64)>,
    pub total_released_samples: u64,
    pub global_max_latency_before_samples: u64,
    pub global_max_latency_after_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyDriftReport {
    pub track_id: String,
    pub slot_index: u16,
    pub previous_reported_samples: u64,
    pub new_reported_samples: u64,
    pub latched_samples: u64,
    pub hold_delta_before_samples: u64,
    pub hold_delta_after_samples: u64,
    pub net_slot_latency_shift_samples: i64,
    pub deferred_reconciliation_pending: bool,
    pub requires_global_pdc_rebalance: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BypassDeltaAuditEntry {
    pub sequence_id: u64,
    pub sample_clock: u64,
    pub transport_state: TransportState,
    pub track_id: String,
    pub slot_index: u16,
    pub action_label: String,
    pub net_latency_shift_samples: i64,
    pub hold_delta_after_samples: u64,
    pub glitch_risk: GlitchRiskLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcBypassSnapshot {
    pub snapshot_id: u64,
    pub label: String,
    pub sample_clock: u64,
    pub transport_state: TransportState,
    pub tracks: BTreeMap<String, TrackNode>,
    pub routes: BTreeSet<RouteEdge>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcBypassEngine {
    config: PdcBypassConfig,
    transport_state: TransportState,
    last_sample_clock: u64,
    tracks: BTreeMap<String, TrackNode>,
    routes: BTreeSet<RouteEdge>,
    audit_log: Vec<BypassDeltaAuditEntry>,
    next_audit_sequence: u64,
    snapshots: BTreeMap<u64, PdcBypassSnapshot>,
    next_snapshot_id: u64,
}

impl PdcBypassEngine {
    pub fn new(config: PdcBypassConfig) -> Result<Self, PdcBypassDeltaError> {
        config.validate()?;
        Ok(Self {
            config,
            transport_state: TransportState::Stopped,
            last_sample_clock: 0,
            tracks: BTreeMap::new(),
            routes: BTreeSet::new(),
            audit_log: Vec::new(),
            next_audit_sequence: 1,
            snapshots: BTreeMap::new(),
            next_snapshot_id: 1,
        })
    }

    pub fn config(&self) -> &PdcBypassConfig {
        &self.config
    }

    pub fn transport_state(&self) -> TransportState {
        self.transport_state
    }

    pub fn last_sample_clock(&self) -> u64 {
        self.last_sample_clock
    }

    pub fn audit_log(&self) -> &[BypassDeltaAuditEntry] {
        &self.audit_log
    }

    pub fn set_transport_state(
        &mut self,
        state: TransportState,
        sample_clock: u64,
    ) -> Result<(), PdcBypassDeltaError> {
        self.advance_clock(sample_clock)?;
        self.transport_state = state;
        Ok(())
    }

    pub fn register_track(
        &mut self,
        track_id: impl Into<String>,
        kind: TrackKind,
    ) -> Result<(), PdcBypassDeltaError> {
        let track_id = track_id.into();
        validate_non_empty(&track_id, "track_id")?;
        if self.tracks.contains_key(&track_id) {
            return Err(PdcBypassDeltaError::TrackAlreadyExists(track_id));
        }
        self.tracks.insert(
            track_id.clone(),
            TrackNode {
                track_id,
                kind,
                slots: BTreeMap::new(),
            },
        );
        Ok(())
    }

    pub fn add_route(
        &mut self,
        source_track: impl Into<String>,
        target_track: impl Into<String>,
        kind: RouteKind,
    ) -> Result<(), PdcBypassDeltaError> {
        let source_track = source_track.into();
        let target_track = target_track.into();
        if !self.tracks.contains_key(&source_track) {
            return Err(PdcBypassDeltaError::TrackNotFound(source_track));
        }
        if !self.tracks.contains_key(&target_track) {
            return Err(PdcBypassDeltaError::TrackNotFound(target_track));
        }
        if source_track == target_track {
            return Err(PdcBypassDeltaError::SelfRoutingDisallowed(source_track));
        }
        let edge = RouteEdge {
            source_track: source_track.clone(),
            target_track: target_track.clone(),
            kind,
        };
        if self.routes.contains(&edge) {
            return Err(PdcBypassDeltaError::DuplicateRoute {
                source_track,
                target_track,
                kind,
            });
        }
        if self.is_reachable(&target_track, &source_track) {
            return Err(PdcBypassDeltaError::CyclicRoutingGraph {
                source_track,
                target_track,
            });
        }
        self.routes.insert(edge);
        Ok(())
    }

    pub fn remove_route(
        &mut self,
        source_track: &str,
        target_track: &str,
        kind: RouteKind,
    ) -> Result<(), PdcBypassDeltaError> {
        let edge = RouteEdge {
            source_track: source_track.to_string(),
            target_track: target_track.to_string(),
            kind,
        };
        if !self.routes.remove(&edge) {
            return Err(PdcBypassDeltaError::RouteNotFound {
                source_track: edge.source_track,
                target_track: edge.target_track,
                kind,
            });
        }
        Ok(())
    }

    pub fn insert_plugin(
        &mut self,
        descriptor: PluginSlotDescriptor,
    ) -> Result<(), PdcBypassDeltaError> {
        validate_non_empty(&descriptor.track_id, "track_id")?;
        validate_non_empty(&descriptor.plugin_id, "plugin_id")?;
        validate_non_empty(&descriptor.plugin_name, "plugin_name")?;
        if descriptor.reported_latency_samples > self.config.max_plugin_latency_samples {
            return Err(PdcBypassDeltaError::InvalidLatencyLimit {
                latency_samples: descriptor.reported_latency_samples,
                max_samples: self.config.max_plugin_latency_samples,
            });
        }
        let Some(track) = self.tracks.get_mut(&descriptor.track_id) else {
            return Err(PdcBypassDeltaError::TrackNotFound(descriptor.track_id));
        };
        if track.slots.contains_key(&descriptor.slot_index) {
            return Err(PdcBypassDeltaError::PluginSlotAlreadyExists {
                track_id: descriptor.track_id,
                slot_index: descriptor.slot_index,
            });
        }
        let delay_line_state = if descriptor.reported_latency_samples == 0 {
            DelayLineState::BypassedZero
        } else {
            DelayLineState::Primed
        };
        let node = PluginLatencyNode {
            slot_index: descriptor.slot_index,
            plugin_id: descriptor.plugin_id,
            plugin_name: descriptor.plugin_name,
            reported_latency_samples: descriptor.reported_latency_samples,
            latched_latency_samples: descriptor.reported_latency_samples,
            effective_dsp_latency_samples: descriptor.reported_latency_samples,
            bypass_hold_delta_samples: 0,
            pending_release_samples: 0,
            mode: BypassMode::Active,
            delay_line_state,
            supports_native_pdc_bypass: descriptor.supports_native_pdc_bypass,
            policy_override: descriptor.policy_override,
            last_toggle_sample: self.last_sample_clock,
            toggle_count: 0,
        };
        track.slots.insert(descriptor.slot_index, node);
        Ok(())
    }

    pub fn plugin_node(
        &self,
        track_id: &str,
        slot_index: u16,
    ) -> Result<&PluginLatencyNode, PdcBypassDeltaError> {
        let Some(track) = self.tracks.get(track_id) else {
            return Err(PdcBypassDeltaError::TrackNotFound(track_id.to_string()));
        };
        match track.slots.get(&slot_index) {
            Some(node) => Ok(node),
            None => Err(PdcBypassDeltaError::PluginSlotNotFound {
                track_id: track_id.to_string(),
                slot_index,
            }),
        }
    }

    pub fn evaluate_graph(&self) -> PdcGraphEvaluation {
        let order = self.topological_order();
        let mut incoming_map: BTreeMap<String, Vec<RouteEdge>> = BTreeMap::new();
        for edge in &self.routes {
            incoming_map
                .entry(edge.target_track.clone())
                .or_default()
                .push(edge.clone());
        }

        let mut evaluations: BTreeMap<String, TrackPdcEvaluation> = BTreeMap::new();
        let mut edge_alignments: Vec<EdgeAlignmentCompensation> = Vec::new();
        let mut global_max = 0u64;
        let mut total_hold = 0u64;
        let mut total_pending = 0u64;

        for track_id in order {
            let Some(track) = self.tracks.get(&track_id) else {
                continue;
            };
            let local_dsp = track.local_active_dsp_latency_samples();
            let local_hold = track.local_bypass_hold_delta_samples();
            let local_total = track.local_total_latency_samples();
            let local_pending = track.local_pending_release_samples();

            let mut upstream_max = 0u64;
            if let Some(in_edges) = incoming_map.get(&track_id) {
                for edge in in_edges {
                    if let Some(src_eval) = evaluations.get(&edge.source_track) {
                        if src_eval.cumulative_output_latency_samples > upstream_max {
                            upstream_max = src_eval.cumulative_output_latency_samples;
                        }
                    }
                }
                for edge in in_edges {
                    let src_cum = match evaluations.get(&edge.source_track) {
                        Some(eval) => eval.cumulative_output_latency_samples,
                        None => 0,
                    };
                    let comp = upstream_max.saturating_sub(src_cum);
                    edge_alignments.push(EdgeAlignmentCompensation {
                        edge: edge.clone(),
                        source_cumulative_latency_samples: src_cum,
                        target_max_upstream_latency_samples: upstream_max,
                        alignment_compensation_samples: comp,
                    });
                }
            }

            let cumulative_output = upstream_max.saturating_add(local_total);
            if cumulative_output > global_max {
                global_max = cumulative_output;
            }
            total_hold = total_hold.saturating_add(local_hold);
            total_pending = total_pending.saturating_add(local_pending);

            evaluations.insert(
                track_id.clone(),
                TrackPdcEvaluation {
                    track_id,
                    kind: track.kind,
                    local_dsp_latency_samples: local_dsp,
                    local_bypass_hold_delta_samples: local_hold,
                    local_total_latency_samples: local_total,
                    upstream_max_latency_samples: upstream_max,
                    cumulative_output_latency_samples: cumulative_output,
                    pending_release_samples: local_pending,
                },
            );
        }

        edge_alignments.sort_by(|a, b| a.edge.cmp(&b.edge));

        PdcGraphEvaluation {
            tracks: evaluations,
            edge_alignments,
            global_max_latency_samples: global_max,
            total_bypass_hold_delta_samples: total_hold,
            total_pending_release_samples: total_pending,
        }
    }

    pub fn apply_bypass_toggle(
        &mut self,
        request: BypassToggleRequest,
    ) -> Result<BypassTransitionPlan, PdcBypassDeltaError> {
        self.advance_clock(request.sample_clock)?;
        let crossfade_samples = match request.crossfade_override_samples {
            Some(v) => {
                if v < self.config.min_crossfade_samples || v > self.config.max_crossfade_samples {
                    return Err(PdcBypassDeltaError::CrossfadeOutOfRange {
                        requested: v,
                        min_samples: self.config.min_crossfade_samples,
                        max_samples: self.config.max_crossfade_samples,
                    });
                }
                v
            }
            None => self.config.default_crossfade_samples,
        };
        let crossfade_curve = match request.curve_override {
            Some(c) => c,
            None => self.config.default_crossfade_curve,
        };

        let before_eval = self.evaluate_graph();
        let before_edge_map = edge_compensation_map(&before_eval);

        let (
            plugin_id,
            from_mode,
            reported_latency,
            latched_latency,
            hold_before,
            total_before,
            effective_policy,
        ) = {
            let node = self.plugin_node(&request.track_id, request.slot_index)?;
            let policy = match node.policy_override {
                Some(p) => p,
                None => self.config.default_hold_policy,
            };
            (
                node.plugin_id.clone(),
                node.mode,
                node.reported_latency_samples,
                node.latched_latency_samples,
                node.bypass_hold_delta_samples,
                node.total_compensated_latency_samples(),
                policy,
            )
        };

        let is_realtime_running = matches!(
            self.transport_state,
            TransportState::Playing | TransportState::Recording
        );

        let mut applied_mode = request.target_mode;
        let new_dsp_latency: u64;
        let new_hold_delta: u64;
        let new_pending_release: u64;
        let mut new_latched = latched_latency;
        let new_delay_line_state: DelayLineState;

        match request.target_mode {
            BypassMode::Active => {
                new_dsp_latency = reported_latency;
                new_hold_delta = 0;
                new_pending_release = 0;
                new_latched = reported_latency;
                new_delay_line_state = if reported_latency == 0 {
                    DelayLineState::BypassedZero
                } else {
                    DelayLineState::Primed
                };
            }
            BypassMode::SoftBypassPreserveLatency => {
                let target_hold = match effective_policy {
                    DeltaHoldPolicy::PreserveWithinThreshold { max_hold_samples }
                        if !is_realtime_running && latched_latency > max_hold_samples =>
                    {
                        0
                    }
                    _ => latched_latency,
                };
                if target_hold > self.config.delay_line_capacity_samples {
                    return Err(PdcBypassDeltaError::DelayLineCapacityExceeded {
                        required_samples: target_hold,
                        capacity_samples: self.config.delay_line_capacity_samples,
                    });
                }
                new_dsp_latency = 0;
                new_hold_delta = target_hold;
                new_pending_release = 0;
                new_delay_line_state = if target_hold == 0 {
                    DelayLineState::BypassedZero
                } else {
                    DelayLineState::ActiveHolding
                };
            }
            BypassMode::HardBypassReleaseLatency => match effective_policy {
                DeltaHoldPolicy::StrictZeroGlitchLock => {
                    if total_before > 0 {
                        return Err(PdcBypassDeltaError::StrictZeroGlitchLockViolation {
                            track_id: request.track_id,
                            slot_index: request.slot_index,
                        });
                    }
                    new_dsp_latency = 0;
                    new_hold_delta = 0;
                    new_pending_release = 0;
                    new_delay_line_state = DelayLineState::BypassedZero;
                }
                DeltaHoldPolicy::AlwaysPreserveDuringPlayback
                | DeltaHoldPolicy::ReleaseAtTransportStop
                    if is_realtime_running && !request.force_immediate_release =>
                {
                    applied_mode = BypassMode::SoftBypassPreserveLatency;
                    new_dsp_latency = 0;
                    new_hold_delta = latched_latency;
                    new_pending_release = latched_latency;
                    new_delay_line_state = if latched_latency == 0 {
                        DelayLineState::BypassedZero
                    } else {
                        DelayLineState::Draining
                    };
                }
                DeltaHoldPolicy::PreserveWithinThreshold { max_hold_samples }
                    if is_realtime_running
                        && !request.force_immediate_release
                        && latched_latency <= max_hold_samples =>
                {
                    applied_mode = BypassMode::SoftBypassPreserveLatency;
                    new_dsp_latency = 0;
                    new_hold_delta = latched_latency;
                    new_pending_release = latched_latency;
                    new_delay_line_state = if latched_latency == 0 {
                        DelayLineState::BypassedZero
                    } else {
                        DelayLineState::Draining
                    };
                }
                _ => {
                    new_dsp_latency = 0;
                    new_hold_delta = 0;
                    new_pending_release = 0;
                    new_delay_line_state = DelayLineState::BypassedZero;
                }
            },
            BypassMode::OfflineSuspended => {
                if self.config.preserve_latency_for_offline_suspend
                    || (is_realtime_running
                        && matches!(
                            effective_policy,
                            DeltaHoldPolicy::StrictZeroGlitchLock
                                | DeltaHoldPolicy::AlwaysPreserveDuringPlayback
                        ))
                {
                    new_dsp_latency = 0;
                    new_hold_delta = latched_latency;
                    new_pending_release = if self.config.preserve_latency_for_offline_suspend {
                        0
                    } else {
                        latched_latency
                    };
                    new_delay_line_state = if latched_latency == 0 {
                        DelayLineState::BypassedZero
                    } else {
                        DelayLineState::ActiveHolding
                    };
                } else {
                    new_dsp_latency = 0;
                    new_hold_delta = 0;
                    new_pending_release = 0;
                    new_delay_line_state = DelayLineState::BypassedZero;
                }
            }
        }

        if let Some(track) = self.tracks.get_mut(&request.track_id) {
            if let Some(slot) = track.slots.get_mut(&request.slot_index) {
                slot.mode = applied_mode;
                slot.effective_dsp_latency_samples = new_dsp_latency;
                slot.bypass_hold_delta_samples = new_hold_delta;
                slot.pending_release_samples = new_pending_release;
                slot.latched_latency_samples = new_latched;
                slot.delay_line_state = new_delay_line_state;
                slot.last_toggle_sample = request.sample_clock;
                slot.toggle_count = slot.toggle_count.saturating_add(1);
            }
        }

        let after_eval = self.evaluate_graph();
        let after_edge_map = edge_compensation_map(&after_eval);

        let total_after = new_dsp_latency.saturating_add(new_hold_delta);
        let net_shift = (total_after as i128 - total_before as i128)
            .clamp(i64::MIN as i128, i64::MAX as i128) as i64;

        let mut edge_delta_shifts: BTreeMap<RouteEdge, i64> = BTreeMap::new();
        let mut affected_tracks: BTreeSet<String> = BTreeSet::new();
        affected_tracks.insert(request.track_id.clone());

        for (edge, after_comp) in &after_edge_map {
            let before_comp = match before_edge_map.get(edge) {
                Some(v) => *v,
                None => 0,
            };
            let diff = (*after_comp as i128 - before_comp as i128)
                .clamp(i64::MIN as i128, i64::MAX as i128) as i64;
            if diff != 0 {
                edge_delta_shifts.insert(edge.clone(), diff);
                affected_tracks.insert(edge.source_track.clone());
                affected_tracks.insert(edge.target_track.clone());
            }
        }

        let requires_rebalance = net_shift != 0 || !edge_delta_shifts.is_empty();
        let glitch_risk = if !requires_rebalance {
            GlitchRiskLevel::ZeroGlitch
        } else if !is_realtime_running {
            GlitchRiskLevel::CrossfadeMitigated
        } else {
            GlitchRiskLevel::TopologyRebalanceRequired
        };

        self.push_audit_entry(
            request.sample_clock,
            request.track_id.clone(),
            request.slot_index,
            format!("旁路切换:{:?}->{:?}", from_mode, applied_mode),
            net_shift,
            new_hold_delta,
            glitch_risk,
        );

        Ok(BypassTransitionPlan {
            track_id: request.track_id,
            slot_index: request.slot_index,
            plugin_id,
            from_mode,
            applied_mode,
            reported_latency_samples: reported_latency,
            hold_delta_before_samples: hold_before,
            hold_delta_after_samples: new_hold_delta,
            net_slot_latency_shift_samples: net_shift,
            global_max_latency_before_samples: before_eval.global_max_latency_samples,
            global_max_latency_after_samples: after_eval.global_max_latency_samples,
            crossfade_samples,
            crossfade_curve,
            delay_line_state_after: new_delay_line_state,
            requires_global_pdc_rebalance: requires_rebalance,
            deferred_release_pending: new_pending_release > 0,
            glitch_risk,
            affected_tracks,
            edge_delta_shifts,
        })
    }

    pub fn apply_batch_bypass_toggle(
        &mut self,
        requests: Vec<BypassToggleRequest>,
    ) -> Result<BatchBypassReport, PdcBypassDeltaError> {
        if requests.is_empty() {
            return Err(PdcBypassDeltaError::EmptyBatchToggleRequest);
        }
        let backup_tracks = self.tracks.clone();
        let backup_clock = self.last_sample_clock;
        let backup_audit_len = self.audit_log.len();
        let backup_seq = self.next_audit_sequence;

        let before_global = self.evaluate_graph().global_max_latency_samples;
        let mut plans = Vec::with_capacity(requests.len());
        let mut final_clock = self.last_sample_clock;
        let mut any_rebalance = false;
        let mut highest_risk = GlitchRiskLevel::ZeroGlitch;

        for req in requests {
            final_clock = req.sample_clock;
            match self.apply_bypass_toggle(req) {
                Ok(plan) => {
                    if plan.requires_global_pdc_rebalance {
                        any_rebalance = true;
                    }
                    if risk_rank(plan.glitch_risk) > risk_rank(highest_risk) {
                        highest_risk = plan.glitch_risk;
                    }
                    plans.push(plan);
                }
                Err(err) => {
                    self.tracks = backup_tracks;
                    self.last_sample_clock = backup_clock;
                    self.audit_log.truncate(backup_audit_len);
                    self.next_audit_sequence = backup_seq;
                    return Err(err);
                }
            }
        }

        let after_global = self.evaluate_graph().global_max_latency_samples;
        Ok(BatchBypassReport {
            sample_clock: final_clock,
            plans,
            global_max_latency_before_samples: before_global,
            global_max_latency_after_samples: after_global,
            any_global_rebalance_required: any_rebalance,
            highest_glitch_risk: highest_risk,
        })
    }

    pub fn report_plugin_latency_change(
        &mut self,
        track_id: &str,
        slot_index: u16,
        new_reported_samples: u64,
        sample_clock: u64,
    ) -> Result<LatencyDriftReport, PdcBypassDeltaError> {
        self.advance_clock(sample_clock)?;
        if new_reported_samples > self.config.max_plugin_latency_samples {
            return Err(PdcBypassDeltaError::InvalidLatencyLimit {
                latency_samples: new_reported_samples,
                max_samples: self.config.max_plugin_latency_samples,
            });
        }
        let drift_policy = self.config.drift_policy;
        let transport_stopped = self.transport_state == TransportState::Stopped;

        let Some(track) = self.tracks.get_mut(track_id) else {
            return Err(PdcBypassDeltaError::TrackNotFound(track_id.to_string()));
        };
        let Some(slot) = track.slots.get_mut(&slot_index) else {
            return Err(PdcBypassDeltaError::PluginSlotNotFound {
                track_id: track_id.to_string(),
                slot_index,
            });
        };

        let previous_reported = slot.reported_latency_samples;
        let hold_before = slot.bypass_hold_delta_samples;
        let total_before = slot.total_compensated_latency_samples();
        slot.reported_latency_samples = new_reported_samples;

        let mut deferred_pending = false;
        match slot.mode {
            BypassMode::Active => {
                slot.latched_latency_samples = new_reported_samples;
                slot.effective_dsp_latency_samples = new_reported_samples;
                slot.bypass_hold_delta_samples = 0;
                slot.delay_line_state = if new_reported_samples == 0 {
                    DelayLineState::BypassedZero
                } else {
                    DelayLineState::Primed
                };
            }
            BypassMode::SoftBypassPreserveLatency => match drift_policy {
                DriftReconciliationPolicy::HoldLatchedUntilActive => {
                    deferred_pending = new_reported_samples != slot.latched_latency_samples;
                }
                DriftReconciliationPolicy::UpdateHoldLineOnTransportStop => {
                    if transport_stopped {
                        slot.latched_latency_samples = new_reported_samples;
                        slot.bypass_hold_delta_samples = new_reported_samples;
                        slot.delay_line_state = if new_reported_samples == 0 {
                            DelayLineState::BypassedZero
                        } else {
                            DelayLineState::ActiveHolding
                        };
                    } else {
                        deferred_pending = new_reported_samples != slot.latched_latency_samples;
                    }
                }
                DriftReconciliationPolicy::TrackReportedLatencyWithRamp => {
                    slot.latched_latency_samples = new_reported_samples;
                    slot.bypass_hold_delta_samples = new_reported_samples;
                    slot.delay_line_state = if new_reported_samples == 0 {
                        DelayLineState::BypassedZero
                    } else {
                        DelayLineState::ActiveHolding
                    };
                }
            },
            BypassMode::HardBypassReleaseLatency | BypassMode::OfflineSuspended => {
                slot.latched_latency_samples = new_reported_samples;
                if slot.bypass_hold_delta_samples > 0 && transport_stopped {
                    slot.bypass_hold_delta_samples = new_reported_samples;
                }
            }
        }

        let latched_after = slot.latched_latency_samples;
        let hold_after = slot.bypass_hold_delta_samples;
        let total_after = slot.total_compensated_latency_samples();
        let net_shift = (total_after as i128 - total_before as i128)
            .clamp(i64::MIN as i128, i64::MAX as i128) as i64;
        let requires_rebalance = net_shift != 0;
        let risk = if !requires_rebalance {
            GlitchRiskLevel::ZeroGlitch
        } else if transport_stopped {
            GlitchRiskLevel::CrossfadeMitigated
        } else {
            GlitchRiskLevel::TopologyRebalanceRequired
        };

        self.push_audit_entry(
            sample_clock,
            track_id.to_string(),
            slot_index,
            format!(
                "动态延迟变更:{}->{}",
                previous_reported, new_reported_samples
            ),
            net_shift,
            hold_after,
            risk,
        );

        Ok(LatencyDriftReport {
            track_id: track_id.to_string(),
            slot_index,
            previous_reported_samples: previous_reported,
            new_reported_samples,
            latched_samples: latched_after,
            hold_delta_before_samples: hold_before,
            hold_delta_after_samples: hold_after,
            net_slot_latency_shift_samples: net_shift,
            deferred_reconciliation_pending: deferred_pending,
            requires_global_pdc_rebalance: requires_rebalance,
        })
    }

    pub fn flush_deferred_releases_on_stop(
        &mut self,
        sample_clock: u64,
    ) -> Result<DeferredReleaseFlushReport, PdcBypassDeltaError> {
        self.advance_clock(sample_clock)?;
        if self.transport_state != TransportState::Stopped {
            return Err(PdcBypassDeltaError::TransportNotStoppedForFlush(
                self.transport_state,
            ));
        }

        let before_global = self.evaluate_graph().global_max_latency_samples;
        let mut flushed_slots = Vec::new();
        let mut total_released = 0u64;

        for (track_id, track) in &mut self.tracks {
            for (&slot_index, slot) in &mut track.slots {
                if slot.pending_release_samples > 0 {
                    let released = slot.bypass_hold_delta_samples;
                    slot.bypass_hold_delta_samples = 0;
                    slot.pending_release_samples = 0;
                    slot.delay_line_state = DelayLineState::BypassedZero;
                    if slot.mode == BypassMode::SoftBypassPreserveLatency {
                        slot.mode = BypassMode::HardBypassReleaseLatency;
                    }
                    total_released = total_released.saturating_add(released);
                    flushed_slots.push((track_id.clone(), slot_index, released));
                }
            }
        }

        for (track_id, slot_index, released) in &flushed_slots {
            self.push_audit_entry(
                sample_clock,
                track_id.clone(),
                *slot_index,
                "停机收敛释放挂起差值".to_string(),
                -(*released as i64),
                0,
                GlitchRiskLevel::CrossfadeMitigated,
            );
        }

        let after_global = self.evaluate_graph().global_max_latency_samples;
        Ok(DeferredReleaseFlushReport {
            sample_clock,
            flushed_slots,
            total_released_samples: total_released,
            global_max_latency_before_samples: before_global,
            global_max_latency_after_samples: after_global,
        })
    }

    pub fn capture_snapshot(
        &mut self,
        label: impl Into<String>,
    ) -> Result<PdcBypassSnapshot, PdcBypassDeltaError> {
        let label = label.into();
        validate_non_empty(&label, "snapshot_label")?;
        let snapshot_id = self.next_snapshot_id;
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let fingerprint = self.compute_state_fingerprint();
        let snapshot = PdcBypassSnapshot {
            snapshot_id,
            label,
            sample_clock: self.last_sample_clock,
            transport_state: self.transport_state,
            tracks: self.tracks.clone(),
            routes: self.routes.clone(),
            fingerprint,
        };
        self.snapshots.insert(snapshot_id, snapshot.clone());
        Ok(snapshot)
    }

    pub fn rollback_to_snapshot(
        &mut self,
        snapshot_id: u64,
        sample_clock: u64,
    ) -> Result<String, PdcBypassDeltaError> {
        self.advance_clock(sample_clock)?;
        let Some(snapshot) = self.snapshots.get(&snapshot_id).cloned() else {
            return Err(PdcBypassDeltaError::SnapshotNotFound(snapshot_id));
        };
        self.tracks = snapshot.tracks;
        self.routes = snapshot.routes;
        self.transport_state = snapshot.transport_state;
        let fingerprint = self.compute_state_fingerprint();
        self.push_audit_entry(
            sample_clock,
            "__global__".to_string(),
            0,
            format!("回滚至快照:{}({})", snapshot_id, snapshot.label),
            0,
            self.evaluate_graph().total_bypass_hold_delta_samples,
            GlitchRiskLevel::CrossfadeMitigated,
        );
        Ok(fingerprint)
    }

    pub fn compute_state_fingerprint(&self) -> String {
        let mut canonical = String::new();
        canonical.push_str(&format!(
            "sr={};tr={:?};",
            self.config.sample_rate_hz, self.transport_state
        ));
        for (track_id, track) in &self.tracks {
            canonical.push_str(&format!("T:{}:{:?}[", track_id, track.kind));
            for (&slot_index, slot) in &track.slots {
                canonical.push_str(&format!(
                    "{}:{}:{:?}:{}:{}:{}:{}:{:?};",
                    slot_index,
                    slot.plugin_id,
                    slot.mode,
                    slot.reported_latency_samples,
                    slot.latched_latency_samples,
                    slot.effective_dsp_latency_samples,
                    slot.bypass_hold_delta_samples,
                    slot.delay_line_state
                ));
            }
            canonical.push(']');
        }
        for edge in &self.routes {
            canonical.push_str(&format!(
                "R:{}->{}:{:?};",
                edge.source_track, edge.target_track, edge.kind
            ));
        }
        format!(
            "pdc-bypass-delta-v1:{:016x}",
            fnv1a_64(canonical.as_bytes())
        )
    }

    fn advance_clock(&mut self, sample_clock: u64) -> Result<(), PdcBypassDeltaError> {
        if sample_clock < self.last_sample_clock {
            return Err(PdcBypassDeltaError::SampleClockRegression {
                previous_sample: self.last_sample_clock,
                provided_sample: sample_clock,
            });
        }
        self.last_sample_clock = sample_clock;
        Ok(())
    }

    fn push_audit_entry(
        &mut self,
        sample_clock: u64,
        track_id: String,
        slot_index: u16,
        action_label: String,
        net_latency_shift_samples: i64,
        hold_delta_after_samples: u64,
        glitch_risk: GlitchRiskLevel,
    ) {
        let seq = self.next_audit_sequence;
        self.next_audit_sequence = self.next_audit_sequence.saturating_add(1);
        self.audit_log.push(BypassDeltaAuditEntry {
            sequence_id: seq,
            sample_clock,
            transport_state: self.transport_state,
            track_id,
            slot_index,
            action_label,
            net_latency_shift_samples,
            hold_delta_after_samples,
            glitch_risk,
        });
    }

    fn is_reachable(&self, start: &str, goal: &str) -> bool {
        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut stack: Vec<String> = vec![start.to_string()];
        while let Some(current) = stack.pop() {
            if current == goal {
                return true;
            }
            if !visited.insert(current.clone()) {
                continue;
            }
            for edge in &self.routes {
                if edge.source_track == current && !visited.contains(&edge.target_track) {
                    stack.push(edge.target_track.clone());
                }
            }
        }
        false
    }

    fn topological_order(&self) -> Vec<String> {
        let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for track_id in self.tracks.keys() {
            in_degree.insert(track_id.clone(), 0);
            adjacency.insert(track_id.clone(), BTreeSet::new());
        }
        for edge in &self.routes {
            if let Some(targets) = adjacency.get_mut(&edge.source_track) {
                if targets.insert(edge.target_track.clone()) {
                    if let Some(deg) = in_degree.get_mut(&edge.target_track) {
                        *deg += 1;
                    }
                }
            }
        }

        let mut ready: BTreeSet<String> = BTreeSet::new();
        for (track_id, &deg) in &in_degree {
            if deg == 0 {
                ready.insert(track_id.clone());
            }
        }

        let mut order = Vec::with_capacity(self.tracks.len());
        while let Some(next_id) = ready.pop_first() {
            order.push(next_id.clone());
            if let Some(targets) = adjacency.get(&next_id) {
                for target in targets {
                    if let Some(deg) = in_degree.get_mut(target) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(target.clone());
                        }
                    }
                }
            }
        }
        order
    }
}

fn validate_non_empty(value: &str, field: &str) -> Result<(), PdcBypassDeltaError> {
    if value.trim().is_empty() {
        return Err(PdcBypassDeltaError::EmptyIdentifier {
            field: field.to_string(),
        });
    }
    Ok(())
}

fn edge_compensation_map(eval: &PdcGraphEvaluation) -> BTreeMap<RouteEdge, u64> {
    let mut map = BTreeMap::new();
    for item in &eval.edge_alignments {
        map.insert(item.edge.clone(), item.alignment_compensation_samples);
    }
    map
}

fn risk_rank(level: GlitchRiskLevel) -> u8 {
    match level {
        GlitchRiskLevel::ZeroGlitch => 0,
        GlitchRiskLevel::CrossfadeMitigated => 1,
        GlitchRiskLevel::TopologyRebalanceRequired => 2,
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests;
