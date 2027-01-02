use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StripModuleKind {
    PreFilter,
    Gate,
    Eq,
    Dynamics,
}

impl StripModuleKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::PreFilter => "前置滤波",
            Self::Gate => "门限",
            Self::Eq => "均衡",
            Self::Dynamics => "动态",
        }
    }

    pub fn canonical_order() -> Vec<Self> {
        vec![Self::PreFilter, Self::Gate, Self::Eq, Self::Dynamics]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    CosineSCurve,
}

impl CrossfadeCurve {
    pub fn evaluate(self, progress: f64) -> (f64, f64) {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => (1.0 - t, t),
            Self::EqualPower => {
                let angle = t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::CosineSCurve => {
                let shaped = 0.5 - 0.5 * (t * std::f64::consts::PI).cos();
                (1.0 - shaped, shaped)
            }
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Linear => "线性淡化",
            Self::EqualPower => "等功率淡化",
            Self::CosineSCurve => "余弦S曲线淡化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyAlignmentMode {
    PreserveDelayLine,
    CompensateCrossfadeWindow,
    ZeroLatencyBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatePreservationPolicy {
    KeepInternalHistory,
    ResetOnMove,
    SoftDrainThenReset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleMigrationAction {
    KeepInPlace,
    CrossfadePreserveState,
    CrossfadeResetState,
    DrainAndReconnect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationPhase {
    Idle,
    SnapshotPrepared,
    Crossfading,
    TailDraining,
    Committed,
    RolledBack,
}

impl MigrationPhase {
    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Idle, Self::SnapshotPrepared)
                | (Self::SnapshotPrepared, Self::Crossfading)
                | (Self::SnapshotPrepared, Self::RolledBack)
                | (Self::Crossfading, Self::TailDraining)
                | (Self::Crossfading, Self::Committed)
                | (Self::Crossfading, Self::RolledBack)
                | (Self::TailDraining, Self::Committed)
                | (Self::TailDraining, Self::RolledBack)
                | (Self::Committed, Self::Idle)
                | (Self::RolledBack, Self::Idle)
        )
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Committed | Self::RolledBack)
    }

    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::SnapshotPrepared | Self::Crossfading | Self::TailDraining
        )
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::SnapshotPrepared => "快照已就绪",
            Self::Crossfading => "双总线交叉淡化中",
            Self::TailDraining => "尾音排空中",
            Self::Committed => "已提交",
            Self::RolledBack => "已回滚",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadePolicy {
    pub curve: CrossfadeCurve,
    pub duration_ms: f64,
    pub min_frames: usize,
    pub max_click_step_db: f64,
    pub latency_mode: LatencyAlignmentMode,
}

impl Default for CrossfadePolicy {
    fn default() -> Self {
        Self {
            curve: CrossfadeCurve::EqualPower,
            duration_ms: 8.0,
            min_frames: 16,
            max_click_step_db: -48.0,
            latency_mode: LatencyAlignmentMode::PreserveDelayLine,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModuleDspState {
    pub module: StripModuleKind,
    pub enabled: bool,
    pub bypassed: bool,
    pub internal_latency_samples: u32,
    pub wet_gain_db: f64,
    pub energy_rms: f64,
    pub state_fingerprint: u64,
    pub preservation: StatePreservationPolicy,
}

impl ModuleDspState {
    pub fn default_for(module: StripModuleKind) -> Self {
        Self {
            module,
            enabled: true,
            bypassed: false,
            internal_latency_samples: match module {
                StripModuleKind::PreFilter => 8,
                StripModuleKind::Gate => 16,
                StripModuleKind::Eq => 24,
                StripModuleKind::Dynamics => 64,
            },
            wet_gain_db: 0.0,
            energy_rms: 0.0,
            state_fingerprint: 0,
            preservation: StatePreservationPolicy::KeepInternalHistory,
        }
    }

    fn is_processing_active(&self) -> bool {
        self.enabled && !self.bypassed
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwapOrderRequest {
    pub strip_id: u64,
    pub source_order: Vec<StripModuleKind>,
    pub target_order: Vec<StripModuleKind>,
    pub sample_rate_hz: u32,
    pub commit_epoch: u64,
}

impl SwapOrderRequest {
    pub fn from_drag_indices(
        strip_id: u64,
        source_order: Vec<StripModuleKind>,
        from_index: usize,
        to_index: usize,
        sample_rate_hz: u32,
        commit_epoch: u64,
    ) -> Result<Self, OrderSwapError> {
        let len = source_order.len();
        if len == 0 {
            return Err(OrderSwapError::EmptyModuleOrder);
        }
        if from_index >= len || to_index >= len {
            return Err(OrderSwapError::DragIndexOutOfBounds {
                from_index,
                to_index,
                order_len: len,
            });
        }
        let mut target_order = source_order.clone();
        let moved = target_order.remove(from_index);
        target_order.insert(to_index, moved);
        Ok(Self {
            strip_id,
            source_order,
            target_order,
            sample_rate_hz,
            commit_epoch,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrderSwapMigrationPlan {
    pub strip_id: u64,
    pub commit_epoch: u64,
    pub source_order: Vec<StripModuleKind>,
    pub target_order: Vec<StripModuleKind>,
    pub moved_modules: BTreeSet<StripModuleKind>,
    pub is_noop: bool,
    pub curve: CrossfadeCurve,
    pub crossfade_frames: usize,
    pub tail_drain_frames: usize,
    pub total_transition_frames: usize,
    pub latency_before_samples: u32,
    pub latency_after_samples: u32,
    pub latency_delta_samples: i64,
    pub estimated_click_step_db: f64,
    pub per_module_actions: BTreeMap<StripModuleKind, ModuleMigrationAction>,
    pub rollback_order: Vec<StripModuleKind>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwapStepOutcome {
    pub phase: MigrationPhase,
    pub processed_frames: usize,
    pub total_frames: usize,
    pub old_bus_gain: f64,
    pub new_bus_gain: f64,
    pub normalized_progress: f64,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RollbackReceipt {
    pub strip_id: u64,
    pub commit_epoch: u64,
    pub restored_order: Vec<StripModuleKind>,
    pub previous_phase: MigrationPhase,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrderSwapAuditRecord {
    pub commit_epoch: u64,
    pub strip_id: u64,
    pub source_order: Vec<StripModuleKind>,
    pub target_order: Vec<StripModuleKind>,
    pub final_phase: MigrationPhase,
    pub crossfade_frames: usize,
    pub tail_drain_frames: usize,
    pub estimated_click_step_db: f64,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveVerification {
    pub curve: CrossfadeCurve,
    pub steps: usize,
    pub max_step_delta: f64,
    pub energy_error_max: f64,
    pub endpoint_continuous: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OrderSwapError {
    EmptyModuleOrder,
    OrderLengthMismatch {
        source_len: usize,
        target_len: usize,
    },
    DuplicateModule {
        module: StripModuleKind,
        in_target: bool,
    },
    PermutationMismatch {
        missing_in_target: Vec<StripModuleKind>,
        unexpected_in_target: Vec<StripModuleKind>,
    },
    DragIndexOutOfBounds {
        from_index: usize,
        to_index: usize,
        order_len: usize,
    },
    MissingModuleState {
        module: StripModuleKind,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidCrossfadeDuration {
        duration_ms: f64,
    },
    InvalidMinFrames {
        min_frames: usize,
    },
    InvalidGainDb {
        module: StripModuleKind,
        wet_gain_db: f64,
    },
    InvalidEnergyRms {
        module: StripModuleKind,
        energy_rms: f64,
    },
    NonMonotonicEpoch {
        current_epoch: u64,
        requested_epoch: u64,
    },
    ConcurrentSwapRejected {
        current_phase: MigrationPhase,
    },
    InvalidPhaseTransition {
        from: MigrationPhase,
        to: MigrationPhase,
    },
    NoActivePlan,
    StripIdMismatch {
        expected: u64,
        actual: u64,
    },
    SourceOrderDrift,
    ZeroAdvanceFrames,
    ClickRiskExceeded {
        estimated_db: f64,
        threshold_db: f64,
    },
    InvalidCurveSteps {
        steps: usize,
    },
}

impl fmt::Display for OrderSwapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyModuleOrder => write!(f, "通道条模块顺序不能为空"),
            Self::OrderLengthMismatch {
                source_len,
                target_len,
            } => write!(
                f,
                "源模块数量与目标模块数量不一致：源 {} 个，目标 {} 个",
                source_len, target_len
            ),
            Self::DuplicateModule { module, in_target } => {
                let side = if *in_target {
                    "目标顺序"
                } else {
                    "源顺序"
                };
                write!(f, "{}存在重复模块：{}", side, module.display_name())
            }
            Self::PermutationMismatch {
                missing_in_target,
                unexpected_in_target,
            } => write!(
                f,
                "目标顺序与源顺序并非合法置换：缺少 {} 项，多出 {} 项",
                missing_in_target.len(),
                unexpected_in_target.len()
            ),
            Self::DragIndexOutOfBounds {
                from_index,
                to_index,
                order_len,
            } => write!(
                f,
                "拖拽索引越界：from={}，to={}，模块总数={}",
                from_index, to_index, order_len
            ),
            Self::MissingModuleState { module } => {
                write!(f, "缺少模块 DSP 状态快照：{}", module.display_name())
            }
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率超出允许范围 [8000, 384000] Hz：当前为 {} Hz",
                sample_rate_hz
            ),
            Self::InvalidCrossfadeDuration { duration_ms } => write!(
                f,
                "交叉淡化时长非法，必须为有限值且位于 [1.0, 50.0] ms：当前为 {}",
                duration_ms
            ),
            Self::InvalidMinFrames { min_frames } => write!(
                f,
                "最小交叉淡化帧数非法，必须至少为 16 帧：当前为 {}",
                min_frames
            ),
            Self::InvalidGainDb {
                module,
                wet_gain_db,
            } => write!(
                f,
                "模块 {} 的湿声增益非法，必须为有限值且位于 [-96.0, 24.0] dB：当前为 {}",
                module.display_name(),
                wet_gain_db
            ),
            Self::InvalidEnergyRms { module, energy_rms } => write!(
                f,
                "模块 {} 的 RMS 能量非法，必须为有限非负值：当前为 {}",
                module.display_name(),
                energy_rms
            ),
            Self::NonMonotonicEpoch {
                current_epoch,
                requested_epoch,
            } => write!(
                f,
                "提交纪元未严格递增：当前纪元={}，请求纪元={}",
                current_epoch, requested_epoch
            ),
            Self::ConcurrentSwapRejected { current_phase } => write!(
                f,
                "已有进行中的换序迁移任务，当前阶段为「{}」，禁止并发提交",
                current_phase.display_name()
            ),
            Self::InvalidPhaseTransition { from, to } => write!(
                f,
                "非法状态迁移：不能从「{}」直接跳转到「{}」",
                from.display_name(),
                to.display_name()
            ),
            Self::NoActivePlan => write!(f, "当前不存在活跃的换序迁移计划"),
            Self::StripIdMismatch { expected, actual } => {
                write!(f, "通道条标识不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::SourceOrderDrift => write!(f, "请求的源顺序与通道条当前生效顺序不一致"),
            Self::ZeroAdvanceFrames => write!(f, "推进帧数必须大于 0"),
            Self::ClickRiskExceeded {
                estimated_db,
                threshold_db,
            } => write!(
                f,
                "估算咔嗒跃变风险超限：{:.2} dB 高于阈值 {:.2} dB",
                estimated_db, threshold_db
            ),
            Self::InvalidCurveSteps { steps } => {
                write!(f, "淡化曲线校验步数非法，必须至少为 2：当前为 {}", steps)
            }
        }
    }
}

impl Error for OrderSwapError {}

pub fn validate_order_permutation(
    source_order: &[StripModuleKind],
    target_order: &[StripModuleKind],
) -> Result<(), OrderSwapError> {
    if source_order.is_empty() || target_order.is_empty() {
        return Err(OrderSwapError::EmptyModuleOrder);
    }
    if source_order.len() != target_order.len() {
        return Err(OrderSwapError::OrderLengthMismatch {
            source_len: source_order.len(),
            target_len: target_order.len(),
        });
    }

    let mut source_set = BTreeSet::new();
    for &module in source_order {
        if !source_set.insert(module) {
            return Err(OrderSwapError::DuplicateModule {
                module,
                in_target: false,
            });
        }
    }

    let mut target_set = BTreeSet::new();
    for &module in target_order {
        if !target_set.insert(module) {
            return Err(OrderSwapError::DuplicateModule {
                module,
                in_target: true,
            });
        }
    }

    if source_set != target_set {
        let missing_in_target: Vec<StripModuleKind> =
            source_set.difference(&target_set).copied().collect();
        let unexpected_in_target: Vec<StripModuleKind> =
            target_set.difference(&source_set).copied().collect();
        return Err(OrderSwapError::PermutationMismatch {
            missing_in_target,
            unexpected_in_target,
        });
    }

    Ok(())
}

pub fn validate_policy(policy: &CrossfadePolicy) -> Result<(), OrderSwapError> {
    if !policy.duration_ms.is_finite() || policy.duration_ms < 1.0 || policy.duration_ms > 50.0 {
        return Err(OrderSwapError::InvalidCrossfadeDuration {
            duration_ms: policy.duration_ms,
        });
    }
    if policy.min_frames < 16 {
        return Err(OrderSwapError::InvalidMinFrames {
            min_frames: policy.min_frames,
        });
    }
    Ok(())
}

pub fn validate_module_states(
    order: &[StripModuleKind],
    states: &BTreeMap<StripModuleKind, ModuleDspState>,
) -> Result<(), OrderSwapError> {
    for &module in order {
        let state = states
            .get(&module)
            .ok_or(OrderSwapError::MissingModuleState { module })?;
        if !state.wet_gain_db.is_finite() || state.wet_gain_db < -96.0 || state.wet_gain_db > 24.0 {
            return Err(OrderSwapError::InvalidGainDb {
                module,
                wet_gain_db: state.wet_gain_db,
            });
        }
        if !state.energy_rms.is_finite() || state.energy_rms < 0.0 {
            return Err(OrderSwapError::InvalidEnergyRms {
                module,
                energy_rms: state.energy_rms,
            });
        }
    }
    Ok(())
}

pub fn validate_click_free_curve(
    curve: CrossfadeCurve,
    steps: usize,
) -> Result<CurveVerification, OrderSwapError> {
    if steps < 2 {
        return Err(OrderSwapError::InvalidCurveSteps { steps });
    }
    let (start_old, start_new) = curve.evaluate(0.0);
    let (end_old, end_new) = curve.evaluate(1.0);
    let endpoint_continuous = (start_old - 1.0).abs() < 1e-9
        && start_new.abs() < 1e-9
        && end_old.abs() < 1e-9
        && (end_new - 1.0).abs() < 1e-9;

    let mut prev_old = start_old;
    let mut prev_new = start_new;
    let mut max_step_delta = 0.0_f64;
    let mut energy_error_max = 0.0_f64;

    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let (old_g, new_g) = curve.evaluate(t);
        let d_old = (old_g - prev_old).abs();
        let d_new = (new_g - prev_new).abs();
        max_step_delta = max_step_delta.max(d_old).max(d_new);
        let energy_err = match curve {
            CrossfadeCurve::EqualPower => (old_g * old_g + new_g * new_g - 1.0).abs(),
            CrossfadeCurve::Linear | CrossfadeCurve::CosineSCurve => (old_g + new_g - 1.0).abs(),
        };
        energy_error_max = energy_error_max.max(energy_err);
        prev_old = old_g;
        prev_new = new_g;
    }

    Ok(CurveVerification {
        curve,
        steps,
        max_step_delta,
        energy_error_max,
        endpoint_continuous,
    })
}

fn compute_crossfade_frames(sample_rate_hz: u32, policy: &CrossfadePolicy) -> usize {
    let raw = ((sample_rate_hz as f64) * (policy.duration_ms / 1000.0)).ceil() as usize;
    raw.max(policy.min_frames)
}

fn estimate_click_step_db(
    crossfade_frames: usize,
    moved_states: &[&ModuleDspState],
    curve: CrossfadeCurve,
) -> f64 {
    let max_rms = moved_states
        .iter()
        .filter(|s| s.is_processing_active())
        .map(|s| s.energy_rms)
        .fold(0.0_f64, f64::max);
    if max_rms <= 1e-6 {
        return -120.0;
    }
    let curve_factor = match curve {
        CrossfadeCurve::CosineSCurve => 0.5,
        CrossfadeCurve::EqualPower => 0.7,
        CrossfadeCurve::Linear => 1.0,
    };
    let step_amp = (max_rms * curve_factor / (crossfade_frames as f64)).max(1e-6);
    20.0 * step_amp.log10()
}

#[derive(Debug, Clone)]
pub struct ChannelStripOrderSwapCoordinator {
    strip_id: u64,
    current_order: Vec<StripModuleKind>,
    module_states: BTreeMap<StripModuleKind, ModuleDspState>,
    current_epoch: u64,
    phase: MigrationPhase,
    active_plan: Option<OrderSwapMigrationPlan>,
    processed_frames: usize,
    audit_log: BTreeMap<u64, OrderSwapAuditRecord>,
}

impl ChannelStripOrderSwapCoordinator {
    pub fn new(
        strip_id: u64,
        initial_order: Vec<StripModuleKind>,
        module_states: BTreeMap<StripModuleKind, ModuleDspState>,
    ) -> Result<Self, OrderSwapError> {
        validate_order_permutation(&initial_order, &initial_order)?;
        validate_module_states(&initial_order, &module_states)?;
        Ok(Self {
            strip_id,
            current_order: initial_order,
            module_states,
            current_epoch: 0,
            phase: MigrationPhase::Idle,
            active_plan: None,
            processed_frames: 0,
            audit_log: BTreeMap::new(),
        })
    }

    pub fn strip_id(&self) -> u64 {
        self.strip_id
    }

    pub fn current_order(&self) -> &[StripModuleKind] {
        &self.current_order
    }

    pub fn current_epoch(&self) -> u64 {
        self.current_epoch
    }

    pub fn phase(&self) -> MigrationPhase {
        self.phase
    }

    pub fn active_plan(&self) -> Option<&OrderSwapMigrationPlan> {
        self.active_plan.as_ref()
    }

    pub fn audit_log(&self) -> &BTreeMap<u64, OrderSwapAuditRecord> {
        &self.audit_log
    }

    pub fn update_module_state(&mut self, state: ModuleDspState) -> Result<(), OrderSwapError> {
        if self.phase.is_active() {
            return Err(OrderSwapError::ConcurrentSwapRejected {
                current_phase: self.phase,
            });
        }
        if !state.wet_gain_db.is_finite() || state.wet_gain_db < -96.0 || state.wet_gain_db > 24.0 {
            return Err(OrderSwapError::InvalidGainDb {
                module: state.module,
                wet_gain_db: state.wet_gain_db,
            });
        }
        if !state.energy_rms.is_finite() || state.energy_rms < 0.0 {
            return Err(OrderSwapError::InvalidEnergyRms {
                module: state.module,
                energy_rms: state.energy_rms,
            });
        }
        self.module_states.insert(state.module, state);
        Ok(())
    }

    pub fn begin_swap(
        &mut self,
        request: &SwapOrderRequest,
        policy: &CrossfadePolicy,
    ) -> Result<OrderSwapMigrationPlan, OrderSwapError> {
        if self.phase != MigrationPhase::Idle {
            return Err(OrderSwapError::ConcurrentSwapRejected {
                current_phase: self.phase,
            });
        }
        if request.strip_id != self.strip_id {
            return Err(OrderSwapError::StripIdMismatch {
                expected: self.strip_id,
                actual: request.strip_id,
            });
        }
        if request.commit_epoch <= self.current_epoch {
            return Err(OrderSwapError::NonMonotonicEpoch {
                current_epoch: self.current_epoch,
                requested_epoch: request.commit_epoch,
            });
        }
        if request.sample_rate_hz < 8_000 || request.sample_rate_hz > 384_000 {
            return Err(OrderSwapError::InvalidSampleRate {
                sample_rate_hz: request.sample_rate_hz,
            });
        }
        validate_policy(policy)?;
        validate_order_permutation(&request.source_order, &request.target_order)?;
        if request.source_order != self.current_order {
            return Err(OrderSwapError::SourceOrderDrift);
        }
        validate_module_states(&self.current_order, &self.module_states)?;

        let mut moved_modules = BTreeSet::new();
        let mut per_module_actions = BTreeMap::new();
        let mut moved_states = Vec::new();
        let mut latency_before_samples = 0_u32;
        let mut latency_after_samples = 0_u32;
        let mut max_moved_latency = 0_u32;

        for (idx, &module) in request.target_order.iter().enumerate() {
            let state = self
                .module_states
                .get(&module)
                .ok_or(OrderSwapError::MissingModuleState { module })?;
            if state.is_processing_active() {
                latency_before_samples =
                    latency_before_samples.saturating_add(state.internal_latency_samples);
                latency_after_samples =
                    latency_after_samples.saturating_add(state.internal_latency_samples);
            }
            if request.source_order[idx] != module {
                moved_modules.insert(module);
                moved_states.push(state);
                if state.is_processing_active() {
                    max_moved_latency = max_moved_latency.max(state.internal_latency_samples);
                }
                let action = match state.preservation {
                    StatePreservationPolicy::KeepInternalHistory => {
                        ModuleMigrationAction::CrossfadePreserveState
                    }
                    StatePreservationPolicy::ResetOnMove => {
                        ModuleMigrationAction::CrossfadeResetState
                    }
                    StatePreservationPolicy::SoftDrainThenReset => {
                        ModuleMigrationAction::DrainAndReconnect
                    }
                };
                per_module_actions.insert(module, action);
            } else {
                per_module_actions.insert(module, ModuleMigrationAction::KeepInPlace);
            }
        }

        let is_noop = moved_modules.is_empty();
        let crossfade_frames = if is_noop {
            0
        } else {
            compute_crossfade_frames(request.sample_rate_hz, policy)
        };
        let tail_drain_frames = if is_noop {
            0
        } else {
            match policy.latency_mode {
                LatencyAlignmentMode::PreserveDelayLine => max_moved_latency as usize,
                LatencyAlignmentMode::CompensateCrossfadeWindow => {
                    (max_moved_latency as usize).saturating_add(crossfade_frames / 2)
                }
                LatencyAlignmentMode::ZeroLatencyBypass => 0,
            }
        };

        let estimated_click_step_db = if is_noop {
            -120.0
        } else {
            estimate_click_step_db(crossfade_frames, &moved_states, policy.curve)
        };

        if !is_noop && estimated_click_step_db > policy.max_click_step_db {
            return Err(OrderSwapError::ClickRiskExceeded {
                estimated_db: estimated_click_step_db,
                threshold_db: policy.max_click_step_db,
            });
        }

        let plan = OrderSwapMigrationPlan {
            strip_id: request.strip_id,
            commit_epoch: request.commit_epoch,
            source_order: request.source_order.clone(),
            target_order: request.target_order.clone(),
            moved_modules,
            is_noop,
            curve: policy.curve,
            crossfade_frames,
            tail_drain_frames,
            total_transition_frames: crossfade_frames.saturating_add(tail_drain_frames),
            latency_before_samples,
            latency_after_samples,
            latency_delta_samples: (latency_after_samples as i64) - (latency_before_samples as i64),
            estimated_click_step_db,
            per_module_actions,
            rollback_order: request.source_order.clone(),
        };

        self.transition_phase(MigrationPhase::SnapshotPrepared)?;
        self.active_plan = Some(plan.clone());
        self.processed_frames = 0;
        Ok(plan)
    }

    pub fn start_crossfade(&mut self) -> Result<(), OrderSwapError> {
        if self.active_plan.is_none() {
            return Err(OrderSwapError::NoActivePlan);
        }
        self.transition_phase(MigrationPhase::Crossfading)
    }

    pub fn advance_frames(&mut self, frames: usize) -> Result<SwapStepOutcome, OrderSwapError> {
        if frames == 0 {
            return Err(OrderSwapError::ZeroAdvanceFrames);
        }
        if !matches!(
            self.phase,
            MigrationPhase::Crossfading | MigrationPhase::TailDraining
        ) {
            return Err(OrderSwapError::InvalidPhaseTransition {
                from: self.phase,
                to: MigrationPhase::Committed,
            });
        }

        let plan = self
            .active_plan
            .clone()
            .ok_or(OrderSwapError::NoActivePlan)?;

        let total = plan.total_transition_frames;
        if plan.is_noop || total == 0 {
            self.current_order = plan.target_order.clone();
            self.current_epoch = plan.commit_epoch;
            self.processed_frames = total;
            self.transition_phase(MigrationPhase::Committed)?;
            self.record_audit(&plan, MigrationPhase::Committed, "空操作换序已直接提交");
            return Ok(SwapStepOutcome {
                phase: self.phase,
                processed_frames: total,
                total_frames: total,
                old_bus_gain: 0.0,
                new_bus_gain: 1.0,
                normalized_progress: 1.0,
                completed: true,
            });
        }

        self.processed_frames = self.processed_frames.saturating_add(frames).min(total);
        let cf = plan.crossfade_frames;
        if self.processed_frames >= total {
            self.current_order = plan.target_order.clone();
            self.current_epoch = plan.commit_epoch;
            self.transition_phase(MigrationPhase::Committed)?;
            self.record_audit(&plan, MigrationPhase::Committed, "无咔嗒换序迁移完成并提交");
            return Ok(SwapStepOutcome {
                phase: self.phase,
                processed_frames: total,
                total_frames: total,
                old_bus_gain: 0.0,
                new_bus_gain: 1.0,
                normalized_progress: 1.0,
                completed: true,
            });
        }

        if self.processed_frames >= cf && self.phase == MigrationPhase::Crossfading {
            self.transition_phase(MigrationPhase::TailDraining)?;
        }

        let (old_bus_gain, new_bus_gain) = if self.processed_frames < cf && cf > 0 {
            let progress = self.processed_frames as f64 / cf as f64;
            plan.curve.evaluate(progress)
        } else {
            (0.0, 1.0)
        };

        Ok(SwapStepOutcome {
            phase: self.phase,
            processed_frames: self.processed_frames,
            total_frames: total,
            old_bus_gain,
            new_bus_gain,
            normalized_progress: self.processed_frames as f64 / total as f64,
            completed: false,
        })
    }

    pub fn rollback(&mut self, reason: &str) -> Result<RollbackReceipt, OrderSwapError> {
        let plan = self
            .active_plan
            .clone()
            .ok_or(OrderSwapError::NoActivePlan)?;
        let previous_phase = self.phase;
        self.transition_phase(MigrationPhase::RolledBack)?;
        self.current_order = plan.rollback_order.clone();
        self.current_epoch = plan.commit_epoch;
        self.processed_frames = 0;
        self.record_audit(&plan, MigrationPhase::RolledBack, reason);

        Ok(RollbackReceipt {
            strip_id: self.strip_id,
            commit_epoch: plan.commit_epoch,
            restored_order: self.current_order.clone(),
            previous_phase,
            reason: reason.to_string(),
        })
    }

    pub fn reset_to_idle(&mut self) -> Result<(), OrderSwapError> {
        if !self.phase.is_terminal() {
            return Err(OrderSwapError::InvalidPhaseTransition {
                from: self.phase,
                to: MigrationPhase::Idle,
            });
        }
        self.phase = MigrationPhase::Idle;
        self.active_plan = None;
        self.processed_frames = 0;
        Ok(())
    }

    pub fn render_summary_report(&self) -> String {
        let order_names: Vec<&str> = self
            .current_order
            .iter()
            .map(|m| m.display_name())
            .collect();
        format!(
            "通道条={} | 纪元={} | 阶段={} | 当前顺序=[{}] | 审计记录数={}",
            self.strip_id,
            self.current_epoch,
            self.phase.display_name(),
            order_names.join(" -> "),
            self.audit_log.len()
        )
    }

    fn transition_phase(&mut self, next: MigrationPhase) -> Result<(), OrderSwapError> {
        if !self.phase.can_transition_to(next) {
            return Err(OrderSwapError::InvalidPhaseTransition {
                from: self.phase,
                to: next,
            });
        }
        self.phase = next;
        Ok(())
    }

    fn record_audit(
        &mut self,
        plan: &OrderSwapMigrationPlan,
        final_phase: MigrationPhase,
        note: &str,
    ) {
        self.audit_log.insert(
            plan.commit_epoch,
            OrderSwapAuditRecord {
                commit_epoch: plan.commit_epoch,
                strip_id: plan.strip_id,
                source_order: plan.source_order.clone(),
                target_order: plan.target_order.clone(),
                final_phase,
                crossfade_frames: plan.crossfade_frames,
                tail_drain_frames: plan.tail_drain_frames,
                estimated_click_step_db: plan.estimated_click_step_db,
                note: note.to_string(),
            },
        );
    }
}

#[cfg(test)]
mod tests;
