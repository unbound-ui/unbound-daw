use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_RETIRE_AUDIO_BLOCKS: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelStripId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginSlotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginInstanceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReorderTxId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GraphEpoch(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelStripKind {
    AudioTrack,
    InstrumentTrack,
    AuxBus,
    GroupBus,
    MasterBus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlotStage {
    PreFader,
    PostFader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginSlotState {
    Active,
    Bypassed,
    Offline,
    Locked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginLatencyProfile {
    pub reported_latency_samples: u32,
    pub tail_samples: u32,
    pub supports_zero_click_bypass: bool,
    pub requires_pre_fader_only: bool,
    pub sidechain_source_strip: Option<ChannelStripId>,
}

impl PluginLatencyProfile {
    pub fn zero_latency() -> Self {
        Self {
            reported_latency_samples: 0,
            tail_samples: 0,
            supports_zero_click_bypass: true,
            requires_pre_fader_only: false,
            sidechain_source_strip: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSlotNode {
    pub slot_id: PluginSlotId,
    pub instance_id: PluginInstanceId,
    pub stage: SlotStage,
    pub state: PluginSlotState,
    pub latency: PluginLatencyProfile,
}

impl PluginSlotNode {
    pub fn effective_latency_samples(&self) -> u32 {
        match self.state {
            PluginSlotState::Active | PluginSlotState::Locked => {
                self.latency.reported_latency_samples
            }
            PluginSlotState::Bypassed | PluginSlotState::Offline => 0,
        }
    }

    pub fn is_movable(&self) -> bool {
        self.state != PluginSlotState::Locked
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendTapSpec {
    pub send_id: u32,
    pub target_bus_strip: ChannelStripId,
    pub post_fader: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStripSnapshot {
    pub strip_id: ChannelStripId,
    pub kind: ChannelStripKind,
    pub max_slots: usize,
    pub slots: Vec<PluginSlotNode>,
    pub output_target: Option<ChannelStripId>,
    pub sends: Vec<SendTapSpec>,
    pub is_armed_for_recording: bool,
}

impl ChannelStripSnapshot {
    pub fn pre_fader_latency_samples(&self) -> u32 {
        let mut total: u32 = 0;
        for slot in &self.slots {
            if slot.stage == SlotStage::PreFader {
                total = total.saturating_add(slot.effective_latency_samples());
            }
        }
        total
    }

    pub fn post_fader_latency_samples(&self) -> u32 {
        let mut total: u32 = 0;
        for slot in &self.slots {
            if slot.stage == SlotStage::PostFader {
                total = total.saturating_add(slot.effective_latency_samples());
            }
        }
        total
    }

    pub fn total_latency_samples(&self) -> u32 {
        self.pre_fader_latency_samples()
            .saturating_add(self.post_fader_latency_samples())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotReorderOp {
    MoveWithinStrip {
        strip_id: ChannelStripId,
        source_index: usize,
        target_index: usize,
        target_stage: SlotStage,
    },
    SwapWithinStrip {
        strip_id: ChannelStripId,
        index_a: usize,
        index_b: usize,
    },
    TransferAcrossStrips {
        source_strip: ChannelStripId,
        source_index: usize,
        target_strip: ChannelStripId,
        target_index: usize,
        target_stage: SlotStage,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReorderPolicy {
    pub sample_rate_hz: u32,
    pub audio_block_frames: u32,
    pub min_crossfade_frames: u32,
    pub max_crossfade_frames: u32,
    pub max_total_pdc_latency_samples: u32,
    pub allow_cross_strip_while_armed: bool,
    pub require_block_boundary_commit: bool,
}

impl ReorderPolicy {
    pub fn default_studio() -> Self {
        Self {
            sample_rate_hz: 48_000,
            audio_block_frames: 256,
            min_crossfade_frames: 64,
            max_crossfade_frames: 1_024,
            max_total_pdc_latency_samples: 48_000,
            allow_cross_strip_while_armed: false,
            require_block_boundary_commit: true,
        }
    }

    pub fn validate(&self) -> Result<(), ReorderTxError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ReorderTxError::InvalidPolicy(
                "采样率超出允许范围（8000 至 384000 赫兹）".to_string(),
            ));
        }
        if self.audio_block_frames == 0 || !self.audio_block_frames.is_power_of_two() {
            return Err(ReorderTxError::InvalidPolicy(
                "音频块帧数必须为非零的 2 的整数次幂".to_string(),
            ));
        }
        if self.min_crossfade_frames == 0 || self.min_crossfade_frames > self.max_crossfade_frames {
            return Err(ReorderTxError::InvalidPolicy(
                "交叉淡化最小帧数必须大于零且不超过最大帧数".to_string(),
            ));
        }
        if self.max_total_pdc_latency_samples == 0 {
            return Err(ReorderTxError::InvalidPolicy(
                "全局延迟补偿预算上限必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    EqualPowerCosine,
    LinearRamp,
    SmootherStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeWindowSpec {
    pub ramp_frames: u32,
    pub curve: CrossfadeCurve,
    pub commit_at_block_boundary: bool,
    pub commit_frame_offset: u64,
    pub tail_drain_frames: u32,
    pub requires_delay_line_mute_ramp: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleBufferSwapSpec {
    pub from_epoch: GraphEpoch,
    pub to_epoch: GraphEpoch,
    pub shadow_strip_ids: BTreeSet<ChannelStripId>,
    pub atomic_swap_fence_id: u64,
    pub retire_after_audio_blocks: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripLatencySnapshot {
    pub strip_id: ChannelStripId,
    pub pre_fader_latency_samples: u32,
    pub post_fader_latency_samples: u32,
    pub strip_total_latency_samples: u32,
    pub cumulative_path_latency_samples: u32,
    pub compensation_delay_samples: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripLatencyDelta {
    pub strip_id: ChannelStripId,
    pub old_strip_latency_samples: u32,
    pub new_strip_latency_samples: u32,
    pub old_compensation_delay_samples: u32,
    pub new_compensation_delay_samples: u32,
    pub delay_line_reallocation_required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyRecalculationPlan {
    pub old_global_max_latency_samples: u32,
    pub new_global_max_latency_samples: u32,
    pub global_latency_delta_samples: i64,
    pub affected_strips: BTreeSet<ChannelStripId>,
    pub per_strip_delta: BTreeMap<ChannelStripId, StripLatencyDelta>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReorderTxPhase {
    Prepared,
    ShadowGraphBuilt,
    CrossfadeArmed,
    Committed,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedReorderTx {
    pub tx_id: ReorderTxId,
    pub phase: ReorderTxPhase,
    pub op: SlotReorderOp,
    pub latency_plan: LatencyRecalculationPlan,
    pub crossfade_plan: CrossfadeWindowSpec,
    pub swap_plan: DoubleBufferSwapSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommittedTxReceipt {
    pub tx_id: ReorderTxId,
    pub committed_epoch: GraphEpoch,
    pub committed_at_frame: u64,
    pub new_global_max_latency_samples: u32,
    pub affected_strip_count: usize,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RolledBackTxReceipt {
    pub tx_id: ReorderTxId,
    pub preserved_epoch: GraphEpoch,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReorderEngineDiagnostic {
    pub current_epoch: GraphEpoch,
    pub strip_count: usize,
    pub global_max_latency_samples: u32,
    pub has_pending_tx: bool,
    pub pending_tx_phase: Option<ReorderTxPhase>,
    pub committed_tx_count: usize,
    pub status_summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReorderTxError {
    InvalidPolicy(String),
    StripNotFound(ChannelStripId),
    SlotIndexOutOfBounds {
        strip_id: ChannelStripId,
        index: usize,
        len: usize,
    },
    DuplicateSlotId(PluginSlotId),
    DuplicateInstanceId(PluginInstanceId),
    NoOpReorder(String),
    SlotLocked {
        strip_id: ChannelStripId,
        slot_id: PluginSlotId,
    },
    StageConstraintViolation {
        slot_id: PluginSlotId,
        reason_zh: String,
    },
    TargetStripCapacityExceeded {
        strip_id: ChannelStripId,
        capacity: usize,
    },
    ArmedStripTransferBlocked(ChannelStripId),
    RoutingCycleDetected(String),
    PdcLatencyBudgetExceeded {
        required_samples: u32,
        budget_samples: u32,
    },
    ConcurrentTransactionActive(ReorderTxId),
    TransactionNotFound(ReorderTxId),
    InvalidPhaseTransition {
        tx_id: ReorderTxId,
        current: ReorderTxPhase,
        expected: ReorderTxPhase,
    },
    PrematureCommitBeforeBoundary {
        tx_id: ReorderTxId,
        current_frame: u64,
        required_frame: u64,
    },
}

impl fmt::Display for ReorderTxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "重排策略配置无效：{}", msg),
            Self::StripNotFound(id) => write!(f, "未找到编号为 {} 的混音器通道条", id.0),
            Self::SlotIndexOutOfBounds {
                strip_id,
                index,
                len,
            } => write!(
                f,
                "通道条 {} 的插件槽位索引 {} 越界（当前槽位总数 {}）",
                strip_id.0, index, len
            ),
            Self::DuplicateSlotId(id) => write!(f, "检测到重复的插件槽位标识 {}", id.0),
            Self::DuplicateInstanceId(id) => write!(f, "检测到重复的插件实例标识 {}", id.0),
            Self::NoOpReorder(msg) => write!(f, "无效的空操作重排请求：{}", msg),
            Self::SlotLocked { strip_id, slot_id } => write!(
                f,
                "通道条 {} 中的插件槽位 {} 处于锁定状态，禁止拖拽重排",
                strip_id.0, slot_id.0
            ),
            Self::StageConstraintViolation { slot_id, reason_zh } => {
                write!(f, "插件槽位 {} 违反前后级约束：{}", slot_id.0, reason_zh)
            }
            Self::TargetStripCapacityExceeded { strip_id, capacity } => write!(
                f,
                "目标通道条 {} 已达到最大插件槽位容量上限 {}",
                strip_id.0, capacity
            ),
            Self::ArmedStripTransferBlocked(strip_id) => write!(
                f,
                "通道条 {} 正处于录音待命状态，策略禁止跨通道条迁移插件",
                strip_id.0
            ),
            Self::RoutingCycleDetected(msg) => write!(f, "检测到混音器路由或侧链环路：{}", msg),
            Self::PdcLatencyBudgetExceeded {
                required_samples,
                budget_samples,
            } => write!(
                f,
                "重排后全局延迟补偿需求 {} 采样点超出预算上限 {} 采样点",
                required_samples, budget_samples
            ),
            Self::ConcurrentTransactionActive(tx_id) => write!(
                f,
                "当前已有未完成事务 {}，必须先提交或回滚后方可开启新重排事务",
                tx_id.0
            ),
            Self::TransactionNotFound(tx_id) => {
                write!(f, "未找到编号为 {} 的活跃重排事务", tx_id.0)
            }
            Self::InvalidPhaseTransition {
                tx_id,
                current,
                expected,
            } => write!(
                f,
                "事务 {} 状态跃迁非法：当前处于 {}，预期状态为 {}",
                tx_id.0,
                phase_label_zh(*current),
                phase_label_zh(*expected)
            ),
            Self::PrematureCommitBeforeBoundary {
                tx_id,
                current_frame,
                required_frame,
            } => write!(
                f,
                "事务 {} 尚未到达无爆音提交帧边界：当前帧 {}，要求不早于帧 {}",
                tx_id.0, current_frame, required_frame
            ),
        }
    }
}

impl std::error::Error for ReorderTxError {}

pub fn phase_label_zh(phase: ReorderTxPhase) -> &'static str {
    match phase {
        ReorderTxPhase::Prepared => "已预备",
        ReorderTxPhase::ShadowGraphBuilt => "影子图已就绪",
        ReorderTxPhase::CrossfadeArmed => "交叉淡化已就位",
        ReorderTxPhase::Committed => "已原子提交",
        ReorderTxPhase::RolledBack => "已安全回滚",
    }
}

#[derive(Debug, Clone)]
struct PendingReorderTx {
    prepared: PreparedReorderTx,
    candidate_strips: BTreeMap<ChannelStripId, ChannelStripSnapshot>,
}

#[derive(Debug, Clone)]
pub struct SlotReorderTxCoordinator {
    policy: ReorderPolicy,
    epoch: GraphEpoch,
    strips: BTreeMap<ChannelStripId, ChannelStripSnapshot>,
    next_tx_id: u64,
    next_fence_id: u64,
    pending: Option<PendingReorderTx>,
    commit_history: Vec<CommittedTxReceipt>,
}

impl SlotReorderTxCoordinator {
    pub fn new(
        policy: ReorderPolicy,
        strips: BTreeMap<ChannelStripId, ChannelStripSnapshot>,
    ) -> Result<Self, ReorderTxError> {
        policy.validate()?;
        validate_mixer_topology(&strips)?;
        let initial_pdc = compute_pdc_table(&strips)?;
        if initial_pdc.global_max_latency_samples > policy.max_total_pdc_latency_samples {
            return Err(ReorderTxError::PdcLatencyBudgetExceeded {
                required_samples: initial_pdc.global_max_latency_samples,
                budget_samples: policy.max_total_pdc_latency_samples,
            });
        }
        Ok(Self {
            policy,
            epoch: GraphEpoch(1),
            strips,
            next_tx_id: 1,
            next_fence_id: 100,
            pending: None,
            commit_history: Vec::new(),
        })
    }

    pub fn policy(&self) -> ReorderPolicy {
        self.policy
    }

    pub fn current_epoch(&self) -> GraphEpoch {
        self.epoch
    }

    pub fn strips(&self) -> &BTreeMap<ChannelStripId, ChannelStripSnapshot> {
        &self.strips
    }

    pub fn commit_history(&self) -> &[CommittedTxReceipt] {
        &self.commit_history
    }

    pub fn compute_current_pdc(
        &self,
    ) -> Result<BTreeMap<ChannelStripId, StripLatencySnapshot>, ReorderTxError> {
        let table = compute_pdc_table(&self.strips)?;
        Ok(table.per_strip)
    }

    pub fn begin_tx(
        &mut self,
        op: SlotReorderOp,
        current_audio_frame: u64,
    ) -> Result<PreparedReorderTx, ReorderTxError> {
        if let Some(active) = &self.pending {
            return Err(ReorderTxError::ConcurrentTransactionActive(
                active.prepared.tx_id,
            ));
        }

        let old_pdc = compute_pdc_table(&self.strips)?;
        let (candidate_strips, touched_strips, moved_nodes) =
            apply_reorder_to_shadow(&self.strips, op, &self.policy)?;
        validate_mixer_topology(&candidate_strips)?;

        let new_pdc = compute_pdc_table(&candidate_strips)?;
        if new_pdc.global_max_latency_samples > self.policy.max_total_pdc_latency_samples {
            return Err(ReorderTxError::PdcLatencyBudgetExceeded {
                required_samples: new_pdc.global_max_latency_samples,
                budget_samples: self.policy.max_total_pdc_latency_samples,
            });
        }

        let latency_plan = build_latency_plan(&old_pdc, &new_pdc, &touched_strips);
        let crossfade_plan = build_crossfade_plan(
            &self.policy,
            &latency_plan,
            &moved_nodes,
            current_audio_frame,
        );

        let tx_id = ReorderTxId(self.next_tx_id);
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        let fence_id = self.next_fence_id;
        self.next_fence_id = self.next_fence_id.saturating_add(1);

        let mut shadow_strip_ids = touched_strips;
        for strip_id in &latency_plan.affected_strips {
            shadow_strip_ids.insert(*strip_id);
        }

        let swap_plan = DoubleBufferSwapSpec {
            from_epoch: self.epoch,
            to_epoch: GraphEpoch(self.epoch.0.saturating_add(1)),
            shadow_strip_ids,
            atomic_swap_fence_id: fence_id,
            retire_after_audio_blocks: DEFAULT_RETIRE_AUDIO_BLOCKS,
        };

        let prepared = PreparedReorderTx {
            tx_id,
            phase: ReorderTxPhase::Prepared,
            op,
            latency_plan,
            crossfade_plan,
            swap_plan,
        };

        self.pending = Some(PendingReorderTx {
            prepared: prepared.clone(),
            candidate_strips,
        });
        Ok(prepared)
    }

    pub fn mark_shadow_graph_ready(
        &mut self,
        tx_id: ReorderTxId,
    ) -> Result<ReorderTxPhase, ReorderTxError> {
        let pending = self
            .pending
            .as_mut()
            .filter(|item| item.prepared.tx_id == tx_id)
            .ok_or(ReorderTxError::TransactionNotFound(tx_id))?;

        if pending.prepared.phase != ReorderTxPhase::Prepared {
            return Err(ReorderTxError::InvalidPhaseTransition {
                tx_id,
                current: pending.prepared.phase,
                expected: ReorderTxPhase::Prepared,
            });
        }
        pending.prepared.phase = ReorderTxPhase::ShadowGraphBuilt;
        Ok(pending.prepared.phase)
    }

    pub fn arm_crossfade(
        &mut self,
        tx_id: ReorderTxId,
        current_audio_frame: u64,
    ) -> Result<CrossfadeWindowSpec, ReorderTxError> {
        let policy = self.policy;
        let pending = self
            .pending
            .as_mut()
            .filter(|item| item.prepared.tx_id == tx_id)
            .ok_or(ReorderTxError::TransactionNotFound(tx_id))?;

        if pending.prepared.phase != ReorderTxPhase::ShadowGraphBuilt {
            return Err(ReorderTxError::InvalidPhaseTransition {
                tx_id,
                current: pending.prepared.phase,
                expected: ReorderTxPhase::ShadowGraphBuilt,
            });
        }

        let aligned_commit_frame = compute_commit_frame_offset(
            current_audio_frame,
            pending.prepared.crossfade_plan.ramp_frames,
            policy.audio_block_frames,
            policy.require_block_boundary_commit,
        );
        pending.prepared.crossfade_plan.commit_frame_offset = aligned_commit_frame;
        pending.prepared.phase = ReorderTxPhase::CrossfadeArmed;
        Ok(pending.prepared.crossfade_plan)
    }

    pub fn commit_tx(
        &mut self,
        tx_id: ReorderTxId,
        current_audio_frame: u64,
    ) -> Result<CommittedTxReceipt, ReorderTxError> {
        let Some(active) = &self.pending else {
            return Err(ReorderTxError::TransactionNotFound(tx_id));
        };
        if active.prepared.tx_id != tx_id {
            return Err(ReorderTxError::TransactionNotFound(tx_id));
        }
        if active.prepared.phase != ReorderTxPhase::CrossfadeArmed {
            return Err(ReorderTxError::InvalidPhaseTransition {
                tx_id,
                current: active.prepared.phase,
                expected: ReorderTxPhase::CrossfadeArmed,
            });
        }
        let required_frame = active.prepared.crossfade_plan.commit_frame_offset;
        if current_audio_frame < required_frame {
            return Err(ReorderTxError::PrematureCommitBeforeBoundary {
                tx_id,
                current_frame: current_audio_frame,
                required_frame,
            });
        }

        let Some(taken) = self.pending.take() else {
            return Err(ReorderTxError::TransactionNotFound(tx_id));
        };

        self.strips = taken.candidate_strips;
        self.epoch = taken.prepared.swap_plan.to_epoch;

        let affected_strip_count = taken.prepared.latency_plan.affected_strips.len();
        let new_global_max = taken.prepared.latency_plan.new_global_max_latency_samples;
        let summary_zh = format!(
            "事务 {} 已在帧 {} 原子切换至代际 {}，受影响通道条 {} 个，全局延迟补偿基准 {} 采样点",
            tx_id.0, current_audio_frame, self.epoch.0, affected_strip_count, new_global_max
        );

        let receipt = CommittedTxReceipt {
            tx_id,
            committed_epoch: self.epoch,
            committed_at_frame: current_audio_frame,
            new_global_max_latency_samples: new_global_max,
            affected_strip_count,
            summary_zh,
        };
        self.commit_history.push(receipt.clone());
        Ok(receipt)
    }

    pub fn rollback_tx(
        &mut self,
        tx_id: ReorderTxId,
        reason_zh: &str,
    ) -> Result<RolledBackTxReceipt, ReorderTxError> {
        let Some(active) = &self.pending else {
            return Err(ReorderTxError::TransactionNotFound(tx_id));
        };
        if active.prepared.tx_id != tx_id {
            return Err(ReorderTxError::TransactionNotFound(tx_id));
        }

        let _ = self.pending.take();
        let normalized_reason = if reason_zh.trim().is_empty() {
            "用户或实时引擎取消了本次槽位重排事务".to_string()
        } else {
            reason_zh.to_string()
        };

        Ok(RolledBackTxReceipt {
            tx_id,
            preserved_epoch: self.epoch,
            reason_zh: normalized_reason,
        })
    }

    pub fn evaluate_diagnostic_summary(&self) -> Result<ReorderEngineDiagnostic, ReorderTxError> {
        let pdc = compute_pdc_table(&self.strips)?;
        let pending_phase = self.pending.as_ref().map(|item| item.prepared.phase);
        let status_summary_zh = match pending_phase {
            Some(phase) => format!(
                "混音器处于代际 {}，共 {} 条通道，全局延迟补偿基准 {} 采样点，存在进行中事务（状态：{}）",
                self.epoch.0,
                self.strips.len(),
                pdc.global_max_latency_samples,
                phase_label_zh(phase)
            ),
            None => format!(
                "混音器处于代际 {}，共 {} 条通道，全局延迟补偿基准 {} 采样点，当前无待提交重排事务",
                self.epoch.0,
                self.strips.len(),
                pdc.global_max_latency_samples
            ),
        };

        Ok(ReorderEngineDiagnostic {
            current_epoch: self.epoch,
            strip_count: self.strips.len(),
            global_max_latency_samples: pdc.global_max_latency_samples,
            has_pending_tx: self.pending.is_some(),
            pending_tx_phase: pending_phase,
            committed_tx_count: self.commit_history.len(),
            status_summary_zh,
        })
    }
}

struct PdcTable {
    global_max_latency_samples: u32,
    per_strip: BTreeMap<ChannelStripId, StripLatencySnapshot>,
}

fn validate_mixer_topology(
    strips: &BTreeMap<ChannelStripId, ChannelStripSnapshot>,
) -> Result<(), ReorderTxError> {
    let mut seen_slots = BTreeSet::new();
    let mut seen_instances = BTreeSet::new();

    for (strip_id, strip) in strips {
        if strip.strip_id != *strip_id {
            return Err(ReorderTxError::StripNotFound(strip.strip_id));
        }
        if strip.slots.len() > strip.max_slots {
            return Err(ReorderTxError::TargetStripCapacityExceeded {
                strip_id: *strip_id,
                capacity: strip.max_slots,
            });
        }
        if let Some(target) = strip.output_target {
            if target == *strip_id {
                return Err(ReorderTxError::RoutingCycleDetected(format!(
                    "通道条 {} 不能将主输出指向自身",
                    strip_id.0
                )));
            }
            if !strips.contains_key(&target) {
                return Err(ReorderTxError::StripNotFound(target));
            }
        }
        for send in &strip.sends {
            if send.target_bus_strip == *strip_id {
                return Err(ReorderTxError::RoutingCycleDetected(format!(
                    "通道条 {} 的发送端口 {} 不能指向自身",
                    strip_id.0, send.send_id
                )));
            }
            if !strips.contains_key(&send.target_bus_strip) {
                return Err(ReorderTxError::StripNotFound(send.target_bus_strip));
            }
        }
        for slot in &strip.slots {
            if !seen_slots.insert(slot.slot_id) {
                return Err(ReorderTxError::DuplicateSlotId(slot.slot_id));
            }
            if !seen_instances.insert(slot.instance_id) {
                return Err(ReorderTxError::DuplicateInstanceId(slot.instance_id));
            }
            if slot.latency.requires_pre_fader_only && slot.stage == SlotStage::PostFader {
                return Err(ReorderTxError::StageConstraintViolation {
                    slot_id: slot.slot_id,
                    reason_zh: "该插件仅允许挂载于推子前阶段".to_string(),
                });
            }
            if let Some(sc_src) = slot.latency.sidechain_source_strip {
                if sc_src == *strip_id {
                    return Err(ReorderTxError::RoutingCycleDetected(format!(
                        "通道条 {} 中的插件槽位 {} 侧链源不能指向当前通道条自身",
                        strip_id.0, slot.slot_id.0
                    )));
                }
                if !strips.contains_key(&sc_src) {
                    return Err(ReorderTxError::StripNotFound(sc_src));
                }
            }
        }
    }

    detect_routing_and_sidechain_cycles(strips)
}

fn detect_routing_and_sidechain_cycles(
    strips: &BTreeMap<ChannelStripId, ChannelStripSnapshot>,
) -> Result<(), ReorderTxError> {
    let mut adjacency: BTreeMap<ChannelStripId, BTreeSet<ChannelStripId>> = BTreeMap::new();
    for (strip_id, strip) in strips {
        let entry = adjacency.entry(*strip_id).or_default();
        if let Some(target) = strip.output_target {
            entry.insert(target);
        }
        for send in &strip.sends {
            if send.enabled {
                entry.insert(send.target_bus_strip);
            }
        }
    }

    for (strip_id, strip) in strips {
        for slot in &strip.slots {
            if let Some(sc_src) = slot.latency.sidechain_source_strip {
                adjacency.entry(sc_src).or_default().insert(*strip_id);
            }
        }
    }

    let mut state: BTreeMap<ChannelStripId, u8> = BTreeMap::new();
    for strip_id in strips.keys() {
        if match state.get(strip_id) {
            Some(v) => *v,
            None => 0,
        } == 0
        {
            dfs_cycle_check(*strip_id, &adjacency, &mut state)?;
        }
    }
    Ok(())
}

fn dfs_cycle_check(
    node: ChannelStripId,
    adjacency: &BTreeMap<ChannelStripId, BTreeSet<ChannelStripId>>,
    state: &mut BTreeMap<ChannelStripId, u8>,
) -> Result<(), ReorderTxError> {
    state.insert(node, 1);
    if let Some(neighbors) = adjacency.get(&node) {
        for next in neighbors {
            match match state.get(next) {
                Some(v) => *v,
                None => 0,
            } {
                1 => {
                    return Err(ReorderTxError::RoutingCycleDetected(format!(
                        "通道条 {} 与通道条 {} 之间形成闭环反馈路径",
                        node.0, next.0
                    )));
                }
                0 => dfs_cycle_check(*next, adjacency, state)?,
                _ => {}
            }
        }
    }
    state.insert(node, 2);
    Ok(())
}

fn compute_pdc_table(
    strips: &BTreeMap<ChannelStripId, ChannelStripSnapshot>,
) -> Result<PdcTable, ReorderTxError> {
    let mut memo: BTreeMap<ChannelStripId, u32> = BTreeMap::new();
    let mut visiting: BTreeSet<ChannelStripId> = BTreeSet::new();
    let mut global_max: u32 = 0;

    for strip_id in strips.keys() {
        let path_latency =
            compute_cumulative_path_latency(*strip_id, strips, &mut memo, &mut visiting)?;
        if path_latency > global_max {
            global_max = path_latency;
        }
    }

    let mut per_strip = BTreeMap::new();
    for (strip_id, strip) in strips {
        let pre = strip.pre_fader_latency_samples();
        let post = strip.post_fader_latency_samples();
        let strip_total = pre.saturating_add(post);
        let cumulative = match memo.get(strip_id) {
            Some(v) => *v,
            None => strip_total,
        };
        let compensation = global_max.saturating_sub(cumulative);
        per_strip.insert(
            *strip_id,
            StripLatencySnapshot {
                strip_id: *strip_id,
                pre_fader_latency_samples: pre,
                post_fader_latency_samples: post,
                strip_total_latency_samples: strip_total,
                cumulative_path_latency_samples: cumulative,
                compensation_delay_samples: compensation,
            },
        );
    }

    Ok(PdcTable {
        global_max_latency_samples: global_max,
        per_strip,
    })
}

fn compute_cumulative_path_latency(
    strip_id: ChannelStripId,
    strips: &BTreeMap<ChannelStripId, ChannelStripSnapshot>,
    memo: &mut BTreeMap<ChannelStripId, u32>,
    visiting: &mut BTreeSet<ChannelStripId>,
) -> Result<u32, ReorderTxError> {
    if let Some(cached) = memo.get(&strip_id) {
        return Ok(*cached);
    }
    if !visiting.insert(strip_id) {
        return Err(ReorderTxError::RoutingCycleDetected(format!(
            "计算延迟路径时在通道条 {} 处检测到环路",
            strip_id.0
        )));
    }

    let strip = strips
        .get(&strip_id)
        .ok_or(ReorderTxError::StripNotFound(strip_id))?;
    let pre = strip.pre_fader_latency_samples();
    let total = strip.total_latency_samples();

    let mut max_path = total;
    if let Some(target) = strip.output_target {
        let downstream = compute_cumulative_path_latency(target, strips, memo, visiting)?;
        let candidate = total.saturating_add(downstream);
        if candidate > max_path {
            max_path = candidate;
        }
    }

    for send in &strip.sends {
        if !send.enabled {
            continue;
        }
        let downstream =
            compute_cumulative_path_latency(send.target_bus_strip, strips, memo, visiting)?;
        let tap_latency = if send.post_fader { total } else { pre };
        let candidate = tap_latency.saturating_add(downstream);
        if candidate > max_path {
            max_path = candidate;
        }
    }

    visiting.remove(&strip_id);
    memo.insert(strip_id, max_path);
    Ok(max_path)
}

fn apply_reorder_to_shadow(
    strips: &BTreeMap<ChannelStripId, ChannelStripSnapshot>,
    op: SlotReorderOp,
    policy: &ReorderPolicy,
) -> Result<
    (
        BTreeMap<ChannelStripId, ChannelStripSnapshot>,
        BTreeSet<ChannelStripId>,
        Vec<PluginSlotNode>,
    ),
    ReorderTxError,
> {
    let mut candidate = strips.clone();
    let mut touched = BTreeSet::new();
    let mut moved_nodes = Vec::new();

    match op {
        SlotReorderOp::MoveWithinStrip {
            strip_id,
            source_index,
            target_index,
            target_stage,
        } => {
            let strip = candidate
                .get_mut(&strip_id)
                .ok_or(ReorderTxError::StripNotFound(strip_id))?;
            let len = strip.slots.len();
            if source_index >= len {
                return Err(ReorderTxError::SlotIndexOutOfBounds {
                    strip_id,
                    index: source_index,
                    len,
                });
            }
            if target_index >= len {
                return Err(ReorderTxError::SlotIndexOutOfBounds {
                    strip_id,
                    index: target_index,
                    len,
                });
            }
            let current_slot = &strip.slots[source_index];
            if !current_slot.is_movable() {
                return Err(ReorderTxError::SlotLocked {
                    strip_id,
                    slot_id: current_slot.slot_id,
                });
            }
            if source_index == target_index && current_slot.stage == target_stage {
                return Err(ReorderTxError::NoOpReorder(
                    "目标槽位索引与前后级阶段均未发生变化".to_string(),
                ));
            }
            if current_slot.latency.requires_pre_fader_only && target_stage == SlotStage::PostFader
            {
                return Err(ReorderTxError::StageConstraintViolation {
                    slot_id: current_slot.slot_id,
                    reason_zh: "仅限推子前运行的插件不可拖拽至推子后槽位".to_string(),
                });
            }

            let mut node = strip.slots.remove(source_index);
            node.stage = target_stage;
            moved_nodes.push(node.clone());
            strip.slots.insert(target_index, node);
            touched.insert(strip_id);
        }
        SlotReorderOp::SwapWithinStrip {
            strip_id,
            index_a,
            index_b,
        } => {
            if index_a == index_b {
                return Err(ReorderTxError::NoOpReorder(
                    "交换操作的两个槽位索引相同".to_string(),
                ));
            }
            let strip = candidate
                .get_mut(&strip_id)
                .ok_or(ReorderTxError::StripNotFound(strip_id))?;
            let len = strip.slots.len();
            if index_a >= len {
                return Err(ReorderTxError::SlotIndexOutOfBounds {
                    strip_id,
                    index: index_a,
                    len,
                });
            }
            if index_b >= len {
                return Err(ReorderTxError::SlotIndexOutOfBounds {
                    strip_id,
                    index: index_b,
                    len,
                });
            }
            if !strip.slots[index_a].is_movable() {
                return Err(ReorderTxError::SlotLocked {
                    strip_id,
                    slot_id: strip.slots[index_a].slot_id,
                });
            }
            if !strip.slots[index_b].is_movable() {
                return Err(ReorderTxError::SlotLocked {
                    strip_id,
                    slot_id: strip.slots[index_b].slot_id,
                });
            }

            let stage_a = strip.slots[index_a].stage;
            let stage_b = strip.slots[index_b].stage;
            if strip.slots[index_a].latency.requires_pre_fader_only
                && stage_b == SlotStage::PostFader
            {
                return Err(ReorderTxError::StageConstraintViolation {
                    slot_id: strip.slots[index_a].slot_id,
                    reason_zh: "交换后仅限推子前插件将落入推子后位置".to_string(),
                });
            }
            if strip.slots[index_b].latency.requires_pre_fader_only
                && stage_a == SlotStage::PostFader
            {
                return Err(ReorderTxError::StageConstraintViolation {
                    slot_id: strip.slots[index_b].slot_id,
                    reason_zh: "交换后仅限推子前插件将落入推子后位置".to_string(),
                });
            }

            strip.slots.swap(index_a, index_b);
            strip.slots[index_a].stage = stage_a;
            strip.slots[index_b].stage = stage_b;
            moved_nodes.push(strip.slots[index_a].clone());
            moved_nodes.push(strip.slots[index_b].clone());
            touched.insert(strip_id);
        }
        SlotReorderOp::TransferAcrossStrips {
            source_strip,
            source_index,
            target_strip,
            target_index,
            target_stage,
        } => {
            if source_strip == target_strip {
                return Err(ReorderTxError::NoOpReorder(
                    "跨通道条迁移的源与目标通道条相同，请改用同通道重排".to_string(),
                ));
            }
            let src_snapshot = candidate
                .get(&source_strip)
                .ok_or(ReorderTxError::StripNotFound(source_strip))?;
            let dst_snapshot = candidate
                .get(&target_strip)
                .ok_or(ReorderTxError::StripNotFound(target_strip))?;

            if !policy.allow_cross_strip_while_armed {
                if src_snapshot.is_armed_for_recording {
                    return Err(ReorderTxError::ArmedStripTransferBlocked(source_strip));
                }
                if dst_snapshot.is_armed_for_recording {
                    return Err(ReorderTxError::ArmedStripTransferBlocked(target_strip));
                }
            }

            let src_len = src_snapshot.slots.len();
            if source_index >= src_len {
                return Err(ReorderTxError::SlotIndexOutOfBounds {
                    strip_id: source_strip,
                    index: source_index,
                    len: src_len,
                });
            }
            let dst_len = dst_snapshot.slots.len();
            if dst_len >= dst_snapshot.max_slots {
                return Err(ReorderTxError::TargetStripCapacityExceeded {
                    strip_id: target_strip,
                    capacity: dst_snapshot.max_slots,
                });
            }
            if target_index > dst_len {
                return Err(ReorderTxError::SlotIndexOutOfBounds {
                    strip_id: target_strip,
                    index: target_index,
                    len: dst_len,
                });
            }

            let slot_ref = &src_snapshot.slots[source_index];
            if !slot_ref.is_movable() {
                return Err(ReorderTxError::SlotLocked {
                    strip_id: source_strip,
                    slot_id: slot_ref.slot_id,
                });
            }
            if slot_ref.latency.requires_pre_fader_only && target_stage == SlotStage::PostFader {
                return Err(ReorderTxError::StageConstraintViolation {
                    slot_id: slot_ref.slot_id,
                    reason_zh: "仅限推子前运行的插件不可迁移至目标通道的推子后槽位".to_string(),
                });
            }

            let mut node = match candidate.get_mut(&source_strip) {
                Some(src) => src.slots.remove(source_index),
                None => return Err(ReorderTxError::StripNotFound(source_strip)),
            };
            node.stage = target_stage;
            moved_nodes.push(node.clone());

            match candidate.get_mut(&target_strip) {
                Some(dst) => dst.slots.insert(target_index, node),
                None => return Err(ReorderTxError::StripNotFound(target_strip)),
            }

            touched.insert(source_strip);
            touched.insert(target_strip);
        }
    }

    Ok((candidate, touched, moved_nodes))
}

fn build_latency_plan(
    old_pdc: &PdcTable,
    new_pdc: &PdcTable,
    touched_strips: &BTreeSet<ChannelStripId>,
) -> LatencyRecalculationPlan {
    let mut affected_strips = touched_strips.clone();
    let mut per_strip_delta = BTreeMap::new();

    for (strip_id, new_snap) in &new_pdc.per_strip {
        let old_snap = old_pdc.per_strip.get(strip_id);
        let old_strip_lat = match old_snap {
            Some(s) => s.strip_total_latency_samples,
            None => 0,
        };
        let old_comp = match old_snap {
            Some(s) => s.compensation_delay_samples,
            None => 0,
        };
        let new_strip_lat = new_snap.strip_total_latency_samples;
        let new_comp = new_snap.compensation_delay_samples;
        let realloc = old_comp != new_comp;

        if old_strip_lat != new_strip_lat || realloc || touched_strips.contains(strip_id) {
            affected_strips.insert(*strip_id);
            per_strip_delta.insert(
                *strip_id,
                StripLatencyDelta {
                    strip_id: *strip_id,
                    old_strip_latency_samples: old_strip_lat,
                    new_strip_latency_samples: new_strip_lat,
                    old_compensation_delay_samples: old_comp,
                    new_compensation_delay_samples: new_comp,
                    delay_line_reallocation_required: realloc,
                },
            );
        }
    }

    let global_delta = i64::from(new_pdc.global_max_latency_samples)
        - i64::from(old_pdc.global_max_latency_samples);

    LatencyRecalculationPlan {
        old_global_max_latency_samples: old_pdc.global_max_latency_samples,
        new_global_max_latency_samples: new_pdc.global_max_latency_samples,
        global_latency_delta_samples: global_delta,
        affected_strips,
        per_strip_delta,
    }
}

fn build_crossfade_plan(
    policy: &ReorderPolicy,
    latency_plan: &LatencyRecalculationPlan,
    moved_nodes: &[PluginSlotNode],
    current_audio_frame: u64,
) -> CrossfadeWindowSpec {
    let requires_delay_line_mute_ramp = latency_plan
        .per_strip_delta
        .values()
        .any(|delta| delta.delay_line_reallocation_required);

    let mut max_tail_samples: u32 = 0;
    let mut all_zero_click_capable = true;
    for node in moved_nodes {
        if node.latency.tail_samples > max_tail_samples {
            max_tail_samples = node.latency.tail_samples;
        }
        if !node.latency.supports_zero_click_bypass {
            all_zero_click_capable = false;
        }
    }

    let base_ramp = if requires_delay_line_mute_ramp || !all_zero_click_capable {
        policy.min_crossfade_frames.saturating_mul(2)
    } else {
        policy.min_crossfade_frames
    };
    let tail_assisted = if max_tail_samples > 0 {
        base_ramp.max(max_tail_samples.min(policy.max_crossfade_frames))
    } else {
        base_ramp
    };
    let ramp_frames = tail_assisted.clamp(policy.min_crossfade_frames, policy.max_crossfade_frames);

    let curve = if requires_delay_line_mute_ramp {
        CrossfadeCurve::SmootherStep
    } else if all_zero_click_capable {
        CrossfadeCurve::EqualPowerCosine
    } else {
        CrossfadeCurve::LinearRamp
    };

    let commit_frame_offset = compute_commit_frame_offset(
        current_audio_frame,
        ramp_frames,
        policy.audio_block_frames,
        policy.require_block_boundary_commit,
    );

    CrossfadeWindowSpec {
        ramp_frames,
        curve,
        commit_at_block_boundary: policy.require_block_boundary_commit,
        commit_frame_offset,
        tail_drain_frames: max_tail_samples,
        requires_delay_line_mute_ramp,
    }
}

fn compute_commit_frame_offset(
    current_audio_frame: u64,
    ramp_frames: u32,
    audio_block_frames: u32,
    require_block_boundary: bool,
) -> u64 {
    let earliest = current_audio_frame.saturating_add(u64::from(ramp_frames));
    if !require_block_boundary {
        return earliest;
    }
    let block = u64::from(audio_block_frames);
    let rem = earliest % block;
    if rem == 0 {
        earliest
    } else {
        earliest.saturating_add(block.saturating_sub(rem))
    }
}

#[cfg(test)]
mod tests;
