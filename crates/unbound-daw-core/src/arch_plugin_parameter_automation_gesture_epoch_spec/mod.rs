use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;
const QUANT_SCALE: f64 = 1_000_000.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GestureEpochError {
    InvalidParameterValue {
        detail: String,
    },
    InvalidConfig {
        detail: String,
    },
    InvalidLabel {
        detail: String,
    },
    SurfaceAlreadyRegistered {
        surface_id: u64,
    },
    SurfaceNotFound {
        surface_id: u64,
    },
    SurfaceOffline {
        surface_id: u64,
    },
    ParameterAlreadyRegistered {
        plugin_id: u64,
        param_id: u32,
    },
    ParameterNotFound {
        plugin_id: u64,
        param_id: u32,
    },
    FrameNotMonotonic {
        previous_frame: u64,
        incoming_frame: u64,
    },
    EpochOverflow {
        plugin_id: u64,
        param_id: u32,
    },
    GestureIdOverflow,
    StaleEpoch {
        plugin_id: u64,
        param_id: u32,
        expected_epoch: u64,
        incoming_epoch: u64,
    },
    GestureNotFound {
        plugin_id: u64,
        param_id: u32,
        gesture_id: u64,
    },
    OwnerMismatch {
        plugin_id: u64,
        param_id: u32,
        owner_surface_id: u64,
        incoming_surface_id: u64,
    },
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    SnapshotIntegrityError {
        detail: String,
    },
}

impl fmt::Display for GestureEpochError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameterValue { detail } => {
                write!(f, "参数归一化数值非法：{}", detail)
            }
            Self::InvalidConfig { detail } => {
                write!(f, "仲裁策略配置非法：{}", detail)
            }
            Self::InvalidLabel { detail } => {
                write!(f, "名称标识非法：{}", detail)
            }
            Self::SurfaceAlreadyRegistered { surface_id } => {
                write!(f, "控台已重复注册：控台编号 {}", surface_id)
            }
            Self::SurfaceNotFound { surface_id } => {
                write!(f, "未找到指定控台：控台编号 {}", surface_id)
            }
            Self::SurfaceOffline { surface_id } => {
                write!(f, "控台当前处于离线状态：控台编号 {}", surface_id)
            }
            Self::ParameterAlreadyRegistered {
                plugin_id,
                param_id,
            } => {
                write!(
                    f,
                    "插件参数已重复注册：插件 {} 参数 {}",
                    plugin_id, param_id
                )
            }
            Self::ParameterNotFound {
                plugin_id,
                param_id,
            } => {
                write!(
                    f,
                    "未找到指定插件参数：插件 {} 参数 {}",
                    plugin_id, param_id
                )
            }
            Self::FrameNotMonotonic {
                previous_frame,
                incoming_frame,
            } => {
                write!(
                    f,
                    "时间戳帧号倒退：上一帧 {}，当前帧 {}",
                    previous_frame, incoming_frame
                )
            }
            Self::EpochOverflow {
                plugin_id,
                param_id,
            } => {
                write!(
                    f,
                    "手势纪元计数器溢出：插件 {} 参数 {}",
                    plugin_id, param_id
                )
            }
            Self::GestureIdOverflow => {
                write!(f, "手势唯一编号计数器溢出")
            }
            Self::StaleEpoch {
                plugin_id,
                param_id,
                expected_epoch,
                incoming_epoch,
            } => {
                write!(
                    f,
                    "手势纪元已过期：插件 {} 参数 {}，期望纪元 {}，传入纪元 {}",
                    plugin_id, param_id, expected_epoch, incoming_epoch
                )
            }
            Self::GestureNotFound {
                plugin_id,
                param_id,
                gesture_id,
            } => {
                write!(
                    f,
                    "未找到对应活动手势：插件 {} 参数 {}，手势编号 {}",
                    plugin_id, param_id, gesture_id
                )
            }
            Self::OwnerMismatch {
                plugin_id,
                param_id,
                owner_surface_id,
                incoming_surface_id,
            } => {
                write!(
                    f,
                    "手势持有控台不匹配：插件 {} 参数 {}，当前持有 {}，传入 {}",
                    plugin_id, param_id, owner_surface_id, incoming_surface_id
                )
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                write!(f, "快照校验和不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::SnapshotIntegrityError { detail } => {
                write!(f, "快照完整性校验失败：{}", detail)
            }
        }
    }
}

impl Error for GestureEpochError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginInstanceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterKey {
    pub plugin_id: PluginInstanceId,
    pub param_id: ParameterId,
}

impl ParameterKey {
    pub fn new(plugin_id: u64, param_id: u32) -> Self {
        Self {
            plugin_id: PluginInstanceId(plugin_id),
            param_id: ParameterId(param_id),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SurfaceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GestureId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GestureEpoch(pub u64);

impl GestureEpoch {
    pub fn next_checked(self, key: ParameterKey) -> Result<Self, GestureEpochError> {
        let next = self
            .0
            .checked_add(1)
            .ok_or(GestureEpochError::EpochOverflow {
                plugin_id: key.plugin_id.0,
                param_id: key.param_id.0,
            })?;
        Ok(Self(next))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizedValue(f64);

impl NormalizedValue {
    pub fn new(value: f64) -> Result<Self, GestureEpochError> {
        if !value.is_finite() {
            return Err(GestureEpochError::InvalidParameterValue {
                detail: String::from("数值必须为有限浮点数"),
            });
        }
        if !(0.0..=1.0).contains(&value) {
            return Err(GestureEpochError::InvalidParameterValue {
                detail: format!("数值 {} 超出归一化范围 [0.0, 1.0]", value),
            });
        }
        Ok(Self(value))
    }

    pub fn clamped(value: f64) -> Result<Self, GestureEpochError> {
        if !value.is_finite() {
            return Err(GestureEpochError::InvalidParameterValue {
                detail: String::from("数值必须为有限浮点数"),
            });
        }
        Ok(Self(value.clamp(0.0, 1.0)))
    }

    pub fn get(self) -> f64 {
        self.0
    }

    pub fn quantized(self) -> u64 {
        (self.0 * QUANT_SCALE).round() as u64
    }

    pub fn abs_diff(self, other: Self) -> f64 {
        (self.0 - other.0).abs()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurfaceKind {
    MousePointer,
    TouchDisplay,
    HardwareFader,
    HardwareEncoder,
    MidiController,
    OscNetwork,
    ScriptBridge,
    AutomationPlayback,
    PresetRecall,
}

impl SurfaceKind {
    pub fn default_priority(self) -> u16 {
        match self {
            Self::HardwareFader => 900,
            Self::TouchDisplay => 820,
            Self::HardwareEncoder => 800,
            Self::MousePointer => 780,
            Self::MidiController => 680,
            Self::OscNetwork => 620,
            Self::ScriptBridge => 500,
            Self::PresetRecall => 450,
            Self::AutomationPlayback => 200,
        }
    }

    pub fn is_physical_touch_class(self) -> bool {
        matches!(
            self,
            Self::HardwareFader | Self::TouchDisplay | Self::HardwareEncoder | Self::MousePointer
        )
    }

    pub fn code(self) -> u8 {
        match self {
            Self::MousePointer => 1,
            Self::TouchDisplay => 2,
            Self::HardwareFader => 3,
            Self::HardwareEncoder => 4,
            Self::MidiController => 5,
            Self::OscNetwork => 6,
            Self::ScriptBridge => 7,
            Self::AutomationPlayback => 8,
            Self::PresetRecall => 9,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationMode {
    Read,
    Touch,
    Latch,
    LatchPreview,
    Write,
    Trim,
}

impl AutomationMode {
    pub fn allows_gesture_write(self) -> bool {
        !matches!(self, Self::Read)
    }

    pub fn releases_on_touch_end(self) -> bool {
        matches!(self, Self::Touch | Self::Trim)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Read => 1,
            Self::Touch => 2,
            Self::Latch => 3,
            Self::LatchPreview => 4,
            Self::Write => 5,
            Self::Trim => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreemptionPolicy {
    StrictPriority,
    FirstTouchWins,
    LastTouchWins,
    PriorityWithIdleGrace,
    ExclusiveLock,
    CooperativeRelease,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GesturePhase {
    Idle,
    Active,
    Holding,
    Releasing,
    Preempted,
    TimedOut,
    Cancelled,
    Committed,
}

impl GesturePhase {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Preempted | Self::TimedOut | Self::Cancelled | Self::Committed
        )
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Active => 1,
            Self::Holding => 2,
            Self::Releasing => 3,
            Self::Preempted => 4,
            Self::TimedOut => 5,
            Self::Cancelled => 6,
            Self::Committed => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictOutcome {
    Accepted,
    PreemptedPrevious,
    Coalesced,
    RejectedLowerPriority,
    RejectedEqualPriority,
    RejectedFirstTouchActive,
    RejectedLocked,
    RejectedStaleEpoch,
    RejectedReadOnlyMode,
    RejectedQuotaExceeded,
    RejectedCooperativeBusy,
    RejectedBypassed,
    RejectedNoActiveGesture,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceDescriptor {
    pub surface_id: SurfaceId,
    pub label: String,
    pub kind: SurfaceKind,
    pub base_priority: u16,
    pub touch_capable: bool,
    pub can_preempt_same_priority: bool,
    pub heartbeat_timeout_frames: u64,
    pub is_online: bool,
    pub last_heartbeat_frame: u64,
}

impl SurfaceDescriptor {
    pub fn new(
        surface_id: u64,
        label: impl Into<String>,
        kind: SurfaceKind,
        base_priority: u16,
        touch_capable: bool,
        can_preempt_same_priority: bool,
        heartbeat_timeout_frames: u64,
        now_frame: u64,
    ) -> Result<Self, GestureEpochError> {
        let label = label.into();
        if label.trim().is_empty() {
            return Err(GestureEpochError::InvalidLabel {
                detail: String::from("控台名称不能为空"),
            });
        }
        if heartbeat_timeout_frames == 0 {
            return Err(GestureEpochError::InvalidConfig {
                detail: String::from("控台心跳超时帧数必须大于零"),
            });
        }
        Ok(Self {
            surface_id: SurfaceId(surface_id),
            label,
            kind,
            base_priority,
            touch_capable,
            can_preempt_same_priority,
            heartbeat_timeout_frames,
            is_online: true,
            last_heartbeat_frame: now_frame,
        })
    }

    pub fn effective_priority(&self) -> u16 {
        let touch_bonus = if self.touch_capable && self.kind.is_physical_touch_class() {
            10
        } else {
            0
        };
        self.base_priority.saturating_add(touch_bonus)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSpec {
    pub key: ParameterKey,
    pub label: String,
    pub default_value: NormalizedValue,
    pub min_step: f64,
    pub is_discrete: bool,
    pub automation_mode: AutomationMode,
    pub bypass_write: bool,
    pub locked_by_surface: Option<SurfaceId>,
}

impl ParameterSpec {
    pub fn new(
        key: ParameterKey,
        label: impl Into<String>,
        default_value: NormalizedValue,
        min_step: f64,
        is_discrete: bool,
        automation_mode: AutomationMode,
    ) -> Result<Self, GestureEpochError> {
        let label = label.into();
        if label.trim().is_empty() {
            return Err(GestureEpochError::InvalidLabel {
                detail: String::from("参数名称不能为空"),
            });
        }
        if !min_step.is_finite() || !(0.0..=1.0).contains(&min_step) {
            return Err(GestureEpochError::InvalidConfig {
                detail: String::from("参数最小步进必须为 [0.0, 1.0] 范围内的有限值"),
            });
        }
        Ok(Self {
            key,
            label,
            default_value,
            min_step,
            is_discrete,
            automation_mode,
            bypass_write: false,
            locked_by_surface: None,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArbitrationPolicy {
    pub preemption_policy: PreemptionPolicy,
    pub idle_grace_frames: u64,
    pub max_active_gestures_per_surface: usize,
    pub max_total_active_gestures: usize,
    pub max_wait_queue_per_parameter: usize,
    pub coalesce_min_delta: f64,
    pub max_write_log_entries: usize,
    pub max_audit_entries: usize,
    pub enforce_monotonic_frame: bool,
    pub emit_end_frame_on_preempt: bool,
}

impl ArbitrationPolicy {
    pub fn balanced() -> Self {
        Self {
            preemption_policy: PreemptionPolicy::StrictPriority,
            idle_grace_frames: 24_000,
            max_active_gestures_per_surface: 64,
            max_total_active_gestures: 512,
            max_wait_queue_per_parameter: 8,
            coalesce_min_delta: 0.0005,
            max_write_log_entries: 4096,
            max_audit_entries: 2048,
            enforce_monotonic_frame: true,
            emit_end_frame_on_preempt: true,
        }
    }

    pub fn validate(&self) -> Result<(), GestureEpochError> {
        if self.max_active_gestures_per_surface == 0 {
            return Err(GestureEpochError::InvalidConfig {
                detail: String::from("单控台最大并发手势数必须大于零"),
            });
        }
        if self.max_total_active_gestures < self.max_active_gestures_per_surface {
            return Err(GestureEpochError::InvalidConfig {
                detail: String::from("全局最大并发手势数不能小于单控台上限"),
            });
        }
        if !self.coalesce_min_delta.is_finite() || !(0.0..=1.0).contains(&self.coalesce_min_delta) {
            return Err(GestureEpochError::InvalidConfig {
                detail: String::from("抽稀合并阈值必须为 [0.0, 1.0] 范围内的有限值"),
            });
        }
        if self.max_write_log_entries == 0 {
            return Err(GestureEpochError::InvalidConfig {
                detail: String::from("写入流日志上限必须大于零"),
            });
        }
        if self.max_audit_entries == 0 {
            return Err(GestureEpochError::InvalidConfig {
                detail: String::from("审计日志上限必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GestureLease {
    pub gesture_id: GestureId,
    pub key: ParameterKey,
    pub surface_id: SurfaceId,
    pub surface_kind: SurfaceKind,
    pub effective_priority: u16,
    pub epoch: GestureEpoch,
    pub phase: GesturePhase,
    pub started_frame: u64,
    pub last_update_frame: u64,
    pub initial_value: NormalizedValue,
    pub current_value: NormalizedValue,
    pub last_emitted_value: NormalizedValue,
    pub min_value: NormalizedValue,
    pub max_value: NormalizedValue,
    pub update_count: u64,
    pub coalesced_count: u64,
    pub stale_reject_count: u64,
    pub is_touch_held: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationWriteFrame {
    pub key: ParameterKey,
    pub epoch: GestureEpoch,
    pub gesture_id: GestureId,
    pub surface_id: SurfaceId,
    pub frame: u64,
    pub value: NormalizedValue,
    pub phase: GesturePhase,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GestureBeginRequest {
    pub key: ParameterKey,
    pub surface_id: SurfaceId,
    pub frame: u64,
    pub value: NormalizedValue,
    pub is_touch_held: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GestureUpdateRequest {
    pub key: ParameterKey,
    pub surface_id: SurfaceId,
    pub gesture_id: GestureId,
    pub epoch: GestureEpoch,
    pub frame: u64,
    pub value: NormalizedValue,
    pub force_emit: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GestureEndRequest {
    pub key: ParameterKey,
    pub surface_id: SurfaceId,
    pub gesture_id: GestureId,
    pub epoch: GestureEpoch,
    pub frame: u64,
    pub final_value: NormalizedValue,
    pub cancel: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArbitrationDecision {
    pub outcome: ConflictOutcome,
    pub active_epoch: GestureEpoch,
    pub granted_gesture_id: Option<GestureId>,
    pub preempted_gesture_id: Option<GestureId>,
    pub preempted_surface_id: Option<SurfaceId>,
    pub next_waiting_surface: Option<SurfaceId>,
    pub emitted_frame: Option<AutomationWriteFrame>,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditEventKind {
    SurfaceRegistered,
    SurfaceStatusChanged,
    ParameterRegistered,
    ParameterModeChanged,
    ParameterLockChanged,
    GestureBegan,
    GestureUpdated,
    GestureCoalesced,
    GestureEnded,
    GestureCancelled,
    GesturePreempted,
    GestureTimedOut,
    StaleEpochRejected,
    PolicyRejected,
    SnapshotRestored,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub sequence: u64,
    pub frame: u64,
    pub kind: AuditEventKind,
    pub key: Option<ParameterKey>,
    pub surface_id: Option<SurfaceId>,
    pub epoch: Option<GestureEpoch>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArbitrationMetrics {
    pub registered_surfaces: usize,
    pub online_surfaces: usize,
    pub registered_parameters: usize,
    pub active_gestures: usize,
    pub total_begun: u64,
    pub total_updated: u64,
    pub total_coalesced: u64,
    pub total_ended: u64,
    pub total_cancelled: u64,
    pub total_preempted: u64,
    pub total_timed_out: u64,
    pub total_stale_rejected: u64,
    pub total_policy_rejected: u64,
    pub total_emitted_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthReport {
    pub is_healthy: bool,
    pub checked_at_frame: u64,
    pub active_lease_count: usize,
    pub findings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StateSnapshot {
    pub snapshot_frame: u64,
    pub next_gesture_id: u64,
    pub parameter_values: BTreeMap<ParameterKey, u64>,
    pub epoch_counters: BTreeMap<ParameterKey, u64>,
    pub parameter_modes: BTreeMap<ParameterKey, u8>,
    pub parameter_locks: BTreeMap<ParameterKey, u64>,
    pub checksum: u64,
}

struct Fnv1aHasher {
    state: u64,
}

impl Fnv1aHasher {
    fn new() -> Self {
        Self {
            state: FNV1A_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(FNV1A_PRIME);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

fn compute_snapshot_checksum(
    snapshot_frame: u64,
    next_gesture_id: u64,
    parameter_values: &BTreeMap<ParameterKey, u64>,
    epoch_counters: &BTreeMap<ParameterKey, u64>,
    parameter_modes: &BTreeMap<ParameterKey, u8>,
    parameter_locks: &BTreeMap<ParameterKey, u64>,
) -> u64 {
    let mut hasher = Fnv1aHasher::new();
    hasher.write_u64(snapshot_frame);
    hasher.write_u64(next_gesture_id);
    hasher.write_u64(parameter_values.len() as u64);
    for (key, value) in parameter_values {
        hasher.write_u64(key.plugin_id.0);
        hasher.write_u32(key.param_id.0);
        hasher.write_u64(*value);
    }
    hasher.write_u64(epoch_counters.len() as u64);
    for (key, epoch) in epoch_counters {
        hasher.write_u64(key.plugin_id.0);
        hasher.write_u32(key.param_id.0);
        hasher.write_u64(*epoch);
    }
    hasher.write_u64(parameter_modes.len() as u64);
    for (key, mode_code) in parameter_modes {
        hasher.write_u64(key.plugin_id.0);
        hasher.write_u32(key.param_id.0);
        hasher.write_u8(*mode_code);
    }
    hasher.write_u64(parameter_locks.len() as u64);
    for (key, surface_id) in parameter_locks {
        hasher.write_u64(key.plugin_id.0);
        hasher.write_u32(key.param_id.0);
        hasher.write_u64(*surface_id);
    }
    hasher.finish()
}

fn mode_from_code(code: u8) -> Result<AutomationMode, GestureEpochError> {
    match code {
        1 => Ok(AutomationMode::Read),
        2 => Ok(AutomationMode::Touch),
        3 => Ok(AutomationMode::Latch),
        4 => Ok(AutomationMode::LatchPreview),
        5 => Ok(AutomationMode::Write),
        6 => Ok(AutomationMode::Trim),
        other => Err(GestureEpochError::SnapshotIntegrityError {
            detail: format!("未知的自动化模式编码：{}", other),
        }),
    }
}

pub struct GestureEpochArbiter {
    policy: ArbitrationPolicy,
    surfaces: BTreeMap<SurfaceId, SurfaceDescriptor>,
    parameters: BTreeMap<ParameterKey, ParameterSpec>,
    parameter_values: BTreeMap<ParameterKey, NormalizedValue>,
    epoch_counters: BTreeMap<ParameterKey, GestureEpoch>,
    active_leases: BTreeMap<ParameterKey, GestureLease>,
    wait_queues: BTreeMap<ParameterKey, Vec<SurfaceId>>,
    write_log: Vec<AutomationWriteFrame>,
    audit_log: Vec<AuditRecord>,
    last_frame: u64,
    next_gesture_id: u64,
    next_audit_sequence: u64,
    metrics: ArbitrationMetrics,
}

impl GestureEpochArbiter {
    pub fn new(policy: ArbitrationPolicy) -> Result<Self, GestureEpochError> {
        policy.validate()?;
        Ok(Self {
            policy,
            surfaces: BTreeMap::new(),
            parameters: BTreeMap::new(),
            parameter_values: BTreeMap::new(),
            epoch_counters: BTreeMap::new(),
            active_leases: BTreeMap::new(),
            wait_queues: BTreeMap::new(),
            write_log: Vec::new(),
            audit_log: Vec::new(),
            last_frame: 0,
            next_gesture_id: 1,
            next_audit_sequence: 1,
            metrics: ArbitrationMetrics::default(),
        })
    }

    pub fn policy(&self) -> &ArbitrationPolicy {
        &self.policy
    }

    pub fn set_policy(&mut self, policy: ArbitrationPolicy) -> Result<(), GestureEpochError> {
        policy.validate()?;
        self.policy = policy;
        Ok(())
    }

    pub fn register_surface(
        &mut self,
        descriptor: SurfaceDescriptor,
    ) -> Result<(), GestureEpochError> {
        if self.surfaces.contains_key(&descriptor.surface_id) {
            return Err(GestureEpochError::SurfaceAlreadyRegistered {
                surface_id: descriptor.surface_id.0,
            });
        }
        let surface_id = descriptor.surface_id;
        let frame = descriptor.last_heartbeat_frame;
        let label = descriptor.label.clone();
        self.surfaces.insert(surface_id, descriptor);
        self.sync_registry_metrics();
        self.record_audit(
            frame,
            AuditEventKind::SurfaceRegistered,
            None,
            Some(surface_id),
            None,
            format!("已注册控台：{}（编号 {}）", label, surface_id.0),
        );
        Ok(())
    }

    pub fn register_parameter(&mut self, spec: ParameterSpec) -> Result<(), GestureEpochError> {
        if self.parameters.contains_key(&spec.key) {
            return Err(GestureEpochError::ParameterAlreadyRegistered {
                plugin_id: spec.key.plugin_id.0,
                param_id: spec.key.param_id.0,
            });
        }
        let key = spec.key;
        let initial_value = spec.default_value;
        let label = spec.label.clone();
        self.parameters.insert(key, spec);
        self.parameter_values.insert(key, initial_value);
        self.epoch_counters.insert(key, GestureEpoch(0));
        self.sync_registry_metrics();
        self.record_audit(
            self.last_frame,
            AuditEventKind::ParameterRegistered,
            Some(key),
            None,
            Some(GestureEpoch(0)),
            format!(
                "已注册参数：{}（插件 {} 参数 {}）",
                label, key.plugin_id.0, key.param_id.0
            ),
        );
        Ok(())
    }

    pub fn set_parameter_mode(
        &mut self,
        key: ParameterKey,
        mode: AutomationMode,
        now_frame: u64,
    ) -> Result<Option<AutomationWriteFrame>, GestureEpochError> {
        self.check_and_advance_frame(now_frame)?;
        let spec = self
            .parameters
            .get_mut(&key)
            .ok_or(GestureEpochError::ParameterNotFound {
                plugin_id: key.plugin_id.0,
                param_id: key.param_id.0,
            })?;
        spec.automation_mode = mode;
        self.record_audit(
            now_frame,
            AuditEventKind::ParameterModeChanged,
            Some(key),
            None,
            self.epoch_counters.get(&key).copied(),
            format!("参数自动化模式已切换为 {:?}", mode),
        );
        if !mode.allows_gesture_write() && self.active_leases.contains_key(&key) {
            let emitted = self.terminate_lease(
                key,
                GesturePhase::Cancelled,
                now_frame,
                AuditEventKind::GestureCancelled,
                String::from("参数切换为只读模式，强制结束活动手势"),
            )?;
            return Ok(emitted);
        }
        Ok(None)
    }

    pub fn set_parameter_lock(
        &mut self,
        key: ParameterKey,
        lock_owner: Option<SurfaceId>,
        now_frame: u64,
    ) -> Result<Option<AutomationWriteFrame>, GestureEpochError> {
        self.check_and_advance_frame(now_frame)?;
        if !self.parameters.contains_key(&key) {
            return Err(GestureEpochError::ParameterNotFound {
                plugin_id: key.plugin_id.0,
                param_id: key.param_id.0,
            });
        }
        if let Some(surface_id) = lock_owner
            && !self.surfaces.contains_key(&surface_id)
        {
            return Err(GestureEpochError::SurfaceNotFound {
                surface_id: surface_id.0,
            });
        }
        if let Some(spec) = self.parameters.get_mut(&key) {
            spec.locked_by_surface = lock_owner;
        }
        self.record_audit(
            now_frame,
            AuditEventKind::ParameterLockChanged,
            Some(key),
            lock_owner,
            self.epoch_counters.get(&key).copied(),
            match lock_owner {
                Some(id) => format!("参数已被控台 {} 独占锁定", id.0),
                None => String::from("参数独占锁已解除"),
            },
        );
        if let Some(owner) = lock_owner
            && let Some(lease) = self.active_leases.get(&key)
            && lease.surface_id != owner
        {
            let emitted = self.terminate_lease(
                key,
                GesturePhase::Preempted,
                now_frame,
                AuditEventKind::GesturePreempted,
                format!("参数已锁定给控台 {}，强制抢占原手势", owner.0),
            )?;
            return Ok(emitted);
        }
        Ok(None)
    }

    pub fn set_surface_online(
        &mut self,
        surface_id: SurfaceId,
        online: bool,
        now_frame: u64,
    ) -> Result<Vec<AutomationWriteFrame>, GestureEpochError> {
        self.check_and_advance_frame(now_frame)?;
        let surface =
            self.surfaces
                .get_mut(&surface_id)
                .ok_or(GestureEpochError::SurfaceNotFound {
                    surface_id: surface_id.0,
                })?;
        surface.is_online = online;
        if online {
            surface.last_heartbeat_frame = now_frame;
        }
        self.sync_registry_metrics();
        self.record_audit(
            now_frame,
            AuditEventKind::SurfaceStatusChanged,
            None,
            Some(surface_id),
            None,
            if online {
                format!("控台 {} 已恢复上线", surface_id.0)
            } else {
                format!("控台 {} 已离线，开始回收其活动手势", surface_id.0)
            },
        );
        if online {
            return Ok(Vec::new());
        }
        self.release_all_for_surface_internal(
            surface_id,
            now_frame,
            GesturePhase::TimedOut,
            AuditEventKind::GestureTimedOut,
            String::from("控台离线自动回收手势租约"),
        )
    }

    pub fn record_heartbeat(
        &mut self,
        surface_id: SurfaceId,
        now_frame: u64,
    ) -> Result<(), GestureEpochError> {
        self.check_and_advance_frame(now_frame)?;
        let surface =
            self.surfaces
                .get_mut(&surface_id)
                .ok_or(GestureEpochError::SurfaceNotFound {
                    surface_id: surface_id.0,
                })?;
        if !surface.is_online {
            return Err(GestureEpochError::SurfaceOffline {
                surface_id: surface_id.0,
            });
        }
        surface.last_heartbeat_frame = now_frame;
        Ok(())
    }

    pub fn begin_gesture(
        &mut self,
        request: GestureBeginRequest,
    ) -> Result<ArbitrationDecision, GestureEpochError> {
        self.check_and_advance_frame(request.frame)?;

        let surface = self
            .surfaces
            .get(&request.surface_id)
            .ok_or(GestureEpochError::SurfaceNotFound {
                surface_id: request.surface_id.0,
            })?
            .clone();
        if !surface.is_online {
            return Err(GestureEpochError::SurfaceOffline {
                surface_id: request.surface_id.0,
            });
        }

        let spec = self
            .parameters
            .get(&request.key)
            .ok_or(GestureEpochError::ParameterNotFound {
                plugin_id: request.key.plugin_id.0,
                param_id: request.key.param_id.0,
            })?
            .clone();

        let current_epoch = self.current_epoch(request.key);

        if spec.bypass_write {
            self.metrics.total_policy_rejected += 1;
            let reason = String::from("参数已启用旁路写入保护，拒绝开启手势");
            self.record_audit(
                request.frame,
                AuditEventKind::PolicyRejected,
                Some(request.key),
                Some(request.surface_id),
                Some(current_epoch),
                reason.clone(),
            );
            return Ok(ArbitrationDecision {
                outcome: ConflictOutcome::RejectedBypassed,
                active_epoch: current_epoch,
                granted_gesture_id: None,
                preempted_gesture_id: None,
                preempted_surface_id: None,
                next_waiting_surface: None,
                emitted_frame: None,
                reason,
            });
        }

        if !spec.automation_mode.allows_gesture_write() {
            self.metrics.total_policy_rejected += 1;
            let reason = String::from("参数处于只读自动化模式，禁止写入手势");
            self.record_audit(
                request.frame,
                AuditEventKind::PolicyRejected,
                Some(request.key),
                Some(request.surface_id),
                Some(current_epoch),
                reason.clone(),
            );
            return Ok(ArbitrationDecision {
                outcome: ConflictOutcome::RejectedReadOnlyMode,
                active_epoch: current_epoch,
                granted_gesture_id: None,
                preempted_gesture_id: None,
                preempted_surface_id: None,
                next_waiting_surface: None,
                emitted_frame: None,
                reason,
            });
        }

        if let Some(lock_owner) = spec.locked_by_surface
            && lock_owner != request.surface_id
        {
            self.metrics.total_policy_rejected += 1;
            let reason = format!(
                "参数已被控台 {} 独占锁定，拒绝控台 {} 申请",
                lock_owner.0, request.surface_id.0
            );
            self.record_audit(
                request.frame,
                AuditEventKind::PolicyRejected,
                Some(request.key),
                Some(request.surface_id),
                Some(current_epoch),
                reason.clone(),
            );
            return Ok(ArbitrationDecision {
                outcome: ConflictOutcome::RejectedLocked,
                active_epoch: current_epoch,
                granted_gesture_id: None,
                preempted_gesture_id: None,
                preempted_surface_id: None,
                next_waiting_surface: None,
                emitted_frame: None,
                reason,
            });
        }

        if !self.active_leases.contains_key(&request.key) {
            if let Some(reason) = self.check_quota_for_surface(request.surface_id) {
                self.metrics.total_policy_rejected += 1;
                self.record_audit(
                    request.frame,
                    AuditEventKind::PolicyRejected,
                    Some(request.key),
                    Some(request.surface_id),
                    Some(current_epoch),
                    reason.clone(),
                );
                return Ok(ArbitrationDecision {
                    outcome: ConflictOutcome::RejectedQuotaExceeded,
                    active_epoch: current_epoch,
                    granted_gesture_id: None,
                    preempted_gesture_id: None,
                    preempted_surface_id: None,
                    next_waiting_surface: None,
                    emitted_frame: None,
                    reason,
                });
            }
            return self.grant_new_lease(
                &surface,
                request.key,
                request.frame,
                request.value,
                request.is_touch_held,
                ConflictOutcome::Accepted,
                None,
                None,
                String::from("已授予新手势租约并递增纪元"),
            );
        }

        let existing = match self.active_leases.get(&request.key) {
            Some(lease) => lease.clone(),
            None => {
                return Err(GestureEpochError::InvalidConfig {
                    detail: String::from("内部租约状态不一致"),
                });
            }
        };

        if existing.surface_id == request.surface_id {
            let preempted_gid = existing.gesture_id;
            let preempted_sid = existing.surface_id;
            let _ = self.terminate_lease(
                request.key,
                GesturePhase::Cancelled,
                request.frame,
                AuditEventKind::GestureCancelled,
                String::from("同一控台发起新手势，替换旧手势并递增纪元"),
            )?;
            return self.grant_new_lease(
                &surface,
                request.key,
                request.frame,
                request.value,
                request.is_touch_held,
                ConflictOutcome::PreemptedPrevious,
                Some(preempted_gid),
                Some(preempted_sid),
                String::from("同控台重入已替换旧手势并递增纪元"),
            );
        }

        let incoming_priority = surface.effective_priority();
        let can_preempt = self.evaluate_preemption(
            &existing,
            &surface,
            incoming_priority,
            request.frame,
            spec.locked_by_surface,
        );

        match can_preempt {
            Ok(reason) => {
                if let Some(quota_reason) =
                    self.check_quota_for_surface_ignoring_key(request.surface_id, request.key)
                {
                    self.metrics.total_policy_rejected += 1;
                    self.record_audit(
                        request.frame,
                        AuditEventKind::PolicyRejected,
                        Some(request.key),
                        Some(request.surface_id),
                        Some(current_epoch),
                        quota_reason.clone(),
                    );
                    return Ok(ArbitrationDecision {
                        outcome: ConflictOutcome::RejectedQuotaExceeded,
                        active_epoch: current_epoch,
                        granted_gesture_id: None,
                        preempted_gesture_id: None,
                        preempted_surface_id: None,
                        next_waiting_surface: None,
                        emitted_frame: None,
                        reason: quota_reason,
                    });
                }
                let preempted_gid = existing.gesture_id;
                let preempted_sid = existing.surface_id;
                let _ = self.terminate_lease(
                    request.key,
                    GesturePhase::Preempted,
                    request.frame,
                    AuditEventKind::GesturePreempted,
                    format!(
                        "被控台 {}（优先级 {}）抢占",
                        request.surface_id.0, incoming_priority
                    ),
                )?;
                self.grant_new_lease(
                    &surface,
                    request.key,
                    request.frame,
                    request.value,
                    request.is_touch_held,
                    ConflictOutcome::PreemptedPrevious,
                    Some(preempted_gid),
                    Some(preempted_sid),
                    reason,
                )
            }
            Err((outcome, reason)) => {
                if outcome == ConflictOutcome::RejectedCooperativeBusy {
                    self.enqueue_waiter(request.key, request.surface_id);
                }
                self.metrics.total_policy_rejected += 1;
                self.record_audit(
                    request.frame,
                    AuditEventKind::PolicyRejected,
                    Some(request.key),
                    Some(request.surface_id),
                    Some(current_epoch),
                    reason.clone(),
                );
                Ok(ArbitrationDecision {
                    outcome,
                    active_epoch: current_epoch,
                    granted_gesture_id: None,
                    preempted_gesture_id: None,
                    preempted_surface_id: None,
                    next_waiting_surface: self
                        .wait_queues
                        .get(&request.key)
                        .and_then(|q| q.first().copied()),
                    emitted_frame: None,
                    reason,
                })
            }
        }
    }

    pub fn update_gesture(
        &mut self,
        request: GestureUpdateRequest,
    ) -> Result<ArbitrationDecision, GestureEpochError> {
        self.check_and_advance_frame(request.frame)?;

        if !self.parameters.contains_key(&request.key) {
            return Err(GestureEpochError::ParameterNotFound {
                plugin_id: request.key.plugin_id.0,
                param_id: request.key.param_id.0,
            });
        }
        if let Some(surface) = self.surfaces.get_mut(&request.surface_id) {
            if !surface.is_online {
                return Err(GestureEpochError::SurfaceOffline {
                    surface_id: request.surface_id.0,
                });
            }
            surface.last_heartbeat_frame = request.frame;
        } else {
            return Err(GestureEpochError::SurfaceNotFound {
                surface_id: request.surface_id.0,
            });
        }

        let current_epoch = self.current_epoch(request.key);
        let coalesce_delta = self.policy.coalesce_min_delta;

        let lease = match self.active_leases.get_mut(&request.key) {
            Some(active) => active,
            None => {
                if request.epoch.0 < current_epoch.0 || request.epoch.0 == 0 {
                    self.metrics.total_stale_rejected += 1;
                    let reason = format!(
                        "更新携带过期纪元 {}，当前纪元 {}，无活动手势",
                        request.epoch.0, current_epoch.0
                    );
                    self.record_audit(
                        request.frame,
                        AuditEventKind::StaleEpochRejected,
                        Some(request.key),
                        Some(request.surface_id),
                        Some(request.epoch),
                        reason.clone(),
                    );
                    return Ok(ArbitrationDecision {
                        outcome: ConflictOutcome::RejectedStaleEpoch,
                        active_epoch: current_epoch,
                        granted_gesture_id: None,
                        preempted_gesture_id: None,
                        preempted_surface_id: None,
                        next_waiting_surface: None,
                        emitted_frame: None,
                        reason,
                    });
                }
                return Ok(ArbitrationDecision {
                    outcome: ConflictOutcome::RejectedNoActiveGesture,
                    active_epoch: current_epoch,
                    granted_gesture_id: None,
                    preempted_gesture_id: None,
                    preempted_surface_id: None,
                    next_waiting_surface: None,
                    emitted_frame: None,
                    reason: String::from("目标参数当前无活动手势租约"),
                });
            }
        };

        if lease.epoch != request.epoch || lease.gesture_id != request.gesture_id {
            lease.stale_reject_count += 1;
            self.metrics.total_stale_rejected += 1;
            let active_epoch = lease.epoch;
            let reason = format!(
                "拦截过期手势更新：传入纪元 {}，当前有效纪元 {}",
                request.epoch.0, active_epoch.0
            );
            self.record_audit(
                request.frame,
                AuditEventKind::StaleEpochRejected,
                Some(request.key),
                Some(request.surface_id),
                Some(request.epoch),
                reason.clone(),
            );
            return Ok(ArbitrationDecision {
                outcome: ConflictOutcome::RejectedStaleEpoch,
                active_epoch,
                granted_gesture_id: None,
                preempted_gesture_id: None,
                preempted_surface_id: None,
                next_waiting_surface: None,
                emitted_frame: None,
                reason,
            });
        }

        if lease.surface_id != request.surface_id {
            return Err(GestureEpochError::OwnerMismatch {
                plugin_id: request.key.plugin_id.0,
                param_id: request.key.param_id.0,
                owner_surface_id: lease.surface_id.0,
                incoming_surface_id: request.surface_id.0,
            });
        }

        lease.last_update_frame = request.frame;
        lease.current_value = request.value;
        if request.value.get() < lease.min_value.get() {
            lease.min_value = request.value;
        }
        if request.value.get() > lease.max_value.get() {
            lease.max_value = request.value;
        }
        lease.update_count += 1;

        let delta = request.value.abs_diff(lease.last_emitted_value);
        if !request.force_emit && delta < coalesce_delta {
            lease.coalesced_count += 1;
            self.metrics.total_coalesced += 1;
            let epoch = lease.epoch;
            let gesture_id = lease.gesture_id;
            self.parameter_values.insert(request.key, request.value);
            self.record_audit(
                request.frame,
                AuditEventKind::GestureCoalesced,
                Some(request.key),
                Some(request.surface_id),
                Some(epoch),
                format!("更新变化量 {:.6} 小于抽稀阈值，已合并", delta),
            );
            return Ok(ArbitrationDecision {
                outcome: ConflictOutcome::Coalesced,
                active_epoch: epoch,
                granted_gesture_id: Some(gesture_id),
                preempted_gesture_id: None,
                preempted_surface_id: None,
                next_waiting_surface: None,
                emitted_frame: None,
                reason: String::from("更新幅值低于抽稀阈值，已原地合并"),
            });
        }

        lease.last_emitted_value = request.value;
        let epoch = lease.epoch;
        let gesture_id = lease.gesture_id;
        let emitted = AutomationWriteFrame {
            key: request.key,
            epoch,
            gesture_id,
            surface_id: request.surface_id,
            frame: request.frame,
            value: request.value,
            phase: GesturePhase::Active,
        };
        self.parameter_values.insert(request.key, request.value);
        self.push_write_frame(emitted.clone());
        self.metrics.total_updated += 1;
        self.record_audit(
            request.frame,
            AuditEventKind::GestureUpdated,
            Some(request.key),
            Some(request.surface_id),
            Some(epoch),
            format!("手势值已更新为 {:.4}", request.value.get()),
        );
        Ok(ArbitrationDecision {
            outcome: ConflictOutcome::Accepted,
            active_epoch: epoch,
            granted_gesture_id: Some(gesture_id),
            preempted_gesture_id: None,
            preempted_surface_id: None,
            next_waiting_surface: None,
            emitted_frame: Some(emitted),
            reason: String::from("手势更新已校验纪元并写入自动化流"),
        })
    }

    pub fn end_gesture(
        &mut self,
        request: GestureEndRequest,
    ) -> Result<ArbitrationDecision, GestureEpochError> {
        self.check_and_advance_frame(request.frame)?;

        if !self.parameters.contains_key(&request.key) {
            return Err(GestureEpochError::ParameterNotFound {
                plugin_id: request.key.plugin_id.0,
                param_id: request.key.param_id.0,
            });
        }

        let current_epoch = self.current_epoch(request.key);
        let existing = match self.active_leases.get(&request.key) {
            Some(lease) => lease.clone(),
            None => {
                if request.epoch != current_epoch || request.epoch.0 == 0 {
                    self.metrics.total_stale_rejected += 1;
                    return Ok(ArbitrationDecision {
                        outcome: ConflictOutcome::RejectedStaleEpoch,
                        active_epoch: current_epoch,
                        granted_gesture_id: None,
                        preempted_gesture_id: None,
                        preempted_surface_id: None,
                        next_waiting_surface: None,
                        emitted_frame: None,
                        reason: String::from("结束请求携带过期纪元或手势已释放"),
                    });
                }
                return Ok(ArbitrationDecision {
                    outcome: ConflictOutcome::RejectedNoActiveGesture,
                    active_epoch: current_epoch,
                    granted_gesture_id: None,
                    preempted_gesture_id: None,
                    preempted_surface_id: None,
                    next_waiting_surface: None,
                    emitted_frame: None,
                    reason: String::from("目标参数当前无活动手势"),
                });
            }
        };

        if existing.epoch != request.epoch || existing.gesture_id != request.gesture_id {
            if let Some(lease) = self.active_leases.get_mut(&request.key) {
                lease.stale_reject_count += 1;
            }
            self.metrics.total_stale_rejected += 1;
            return Ok(ArbitrationDecision {
                outcome: ConflictOutcome::RejectedStaleEpoch,
                active_epoch: existing.epoch,
                granted_gesture_id: None,
                preempted_gesture_id: None,
                preempted_surface_id: None,
                next_waiting_surface: None,
                emitted_frame: None,
                reason: format!(
                    "拦截过期结束请求：传入纪元 {}，当前纪元 {}",
                    request.epoch.0, existing.epoch.0
                ),
            });
        }

        if existing.surface_id != request.surface_id {
            return Err(GestureEpochError::OwnerMismatch {
                plugin_id: request.key.plugin_id.0,
                param_id: request.key.param_id.0,
                owner_surface_id: existing.surface_id.0,
                incoming_surface_id: request.surface_id.0,
            });
        }

        let target_value = if request.cancel {
            existing.initial_value
        } else {
            request.final_value
        };
        let phase = if request.cancel {
            GesturePhase::Cancelled
        } else {
            GesturePhase::Committed
        };
        let audit_kind = if request.cancel {
            AuditEventKind::GestureCancelled
        } else {
            AuditEventKind::GestureEnded
        };
        let next_epoch = existing.epoch.next_checked(request.key)?;
        self.active_leases.remove(&request.key);
        self.epoch_counters.insert(request.key, next_epoch);
        self.parameter_values.insert(request.key, target_value);
        let emitted = AutomationWriteFrame {
            key: request.key,
            epoch: existing.epoch,
            gesture_id: existing.gesture_id,
            surface_id: existing.surface_id,
            frame: request.frame,
            value: target_value,
            phase,
        };
        self.push_write_frame(emitted.clone());
        if request.cancel {
            self.metrics.total_cancelled += 1;
        } else {
            self.metrics.total_ended += 1;
        }
        self.sync_active_metric();
        let next_waiting = self.pop_next_waiter(request.key);
        let message = if request.cancel {
            format!("手势已取消并回滚至初始值 {:.4}", target_value.get())
        } else {
            format!("手势已提交终值 {:.4}", target_value.get())
        };
        self.record_audit(
            request.frame,
            audit_kind,
            Some(request.key),
            Some(request.surface_id),
            Some(next_epoch),
            message.clone(),
        );
        Ok(ArbitrationDecision {
            outcome: ConflictOutcome::Accepted,
            active_epoch: next_epoch,
            granted_gesture_id: Some(existing.gesture_id),
            preempted_gesture_id: None,
            preempted_surface_id: None,
            next_waiting_surface: next_waiting,
            emitted_frame: Some(emitted),
            reason: message,
        })
    }

    pub fn sweep_expired_gestures(
        &mut self,
        now_frame: u64,
    ) -> Result<Vec<AutomationWriteFrame>, GestureEpochError> {
        self.check_and_advance_frame(now_frame)?;
        let mut expired_keys = Vec::new();
        for (key, lease) in &self.active_leases {
            let surface = self.surfaces.get(&lease.surface_id);
            let is_expired = match surface {
                None => true,
                Some(desc) => {
                    !desc.is_online
                        || now_frame.saturating_sub(desc.last_heartbeat_frame)
                            > desc.heartbeat_timeout_frames
                }
            };
            if is_expired {
                expired_keys.push(*key);
            }
        }
        let mut emitted = Vec::new();
        for key in expired_keys {
            if let Some(frame) = self.terminate_lease(
                key,
                GesturePhase::TimedOut,
                now_frame,
                AuditEventKind::GestureTimedOut,
                String::from("心跳超时自动回收悬空手势租约"),
            )? {
                emitted.push(frame);
            }
        }
        Ok(emitted)
    }

    pub fn release_all_for_surface(
        &mut self,
        surface_id: SurfaceId,
        now_frame: u64,
    ) -> Result<Vec<AutomationWriteFrame>, GestureEpochError> {
        self.check_and_advance_frame(now_frame)?;
        if !self.surfaces.contains_key(&surface_id) {
            return Err(GestureEpochError::SurfaceNotFound {
                surface_id: surface_id.0,
            });
        }
        self.release_all_for_surface_internal(
            surface_id,
            now_frame,
            GesturePhase::Committed,
            AuditEventKind::GestureEnded,
            String::from("控台主动批量释放全部手势租约"),
        )
    }

    pub fn current_epoch(&self, key: ParameterKey) -> GestureEpoch {
        self.epoch_counters
            .get(&key)
            .copied()
            .unwrap_or(GestureEpoch(0))
    }

    pub fn current_value(&self, key: ParameterKey) -> Option<NormalizedValue> {
        self.parameter_values.get(&key).copied()
    }

    pub fn active_lease(&self, key: ParameterKey) -> Option<&GestureLease> {
        self.active_leases.get(&key)
    }

    pub fn active_lease_count(&self) -> usize {
        self.active_leases.len()
    }

    pub fn write_log(&self) -> &[AutomationWriteFrame] {
        &self.write_log
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit_log
    }

    pub fn metrics(&self) -> &ArbitrationMetrics {
        &self.metrics
    }

    pub fn wait_queue(&self, key: ParameterKey) -> &[SurfaceId] {
        self.wait_queues.get(&key).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn run_health_audit(&self, now_frame: u64) -> HealthReport {
        let mut findings = Vec::new();
        let mut seen_gesture_ids = BTreeSet::new();
        let mut per_surface_counts: BTreeMap<SurfaceId, usize> = BTreeMap::new();

        if self.active_leases.len() > self.policy.max_total_active_gestures {
            findings.push(format!(
                "全局活动手势数 {} 超过上限 {}",
                self.active_leases.len(),
                self.policy.max_total_active_gestures
            ));
        }

        for (key, lease) in &self.active_leases {
            if !self.parameters.contains_key(key) {
                findings.push(format!(
                    "活动手势引用了未注册参数：插件 {} 参数 {}",
                    key.plugin_id.0, key.param_id.0
                ));
            }
            if !seen_gesture_ids.insert(lease.gesture_id) {
                findings.push(format!("检测到重复的活动手势编号：{}", lease.gesture_id.0));
            }
            match self.surfaces.get(&lease.surface_id) {
                None => {
                    findings.push(format!("活动手势引用了未注册控台：{}", lease.surface_id.0));
                }
                Some(desc) => {
                    if !desc.is_online {
                        findings.push(format!(
                            "离线控台 {} 仍持有活动手势（插件 {} 参数 {}）",
                            lease.surface_id.0, key.plugin_id.0, key.param_id.0
                        ));
                    }
                    if now_frame.saturating_sub(desc.last_heartbeat_frame)
                        > desc.heartbeat_timeout_frames
                    {
                        findings.push(format!(
                            "控台 {} 心跳已超时但租约尚未回收",
                            lease.surface_id.0
                        ));
                    }
                }
            }
            let current_epoch = self.current_epoch(*key);
            if lease.epoch != current_epoch {
                findings.push(format!(
                    "活动租约纪元 {} 与参数纪元计数器 {} 不一致",
                    lease.epoch.0, current_epoch.0
                ));
            }
            let count = per_surface_counts.entry(lease.surface_id).or_insert(0);
            *count += 1;
        }

        for (surface_id, count) in per_surface_counts {
            if count > self.policy.max_active_gestures_per_surface {
                findings.push(format!(
                    "控台 {} 当前并发手势数 {} 超过单控台上限 {}",
                    surface_id.0, count, self.policy.max_active_gestures_per_surface
                ));
            }
        }

        for (key, value) in &self.parameter_values {
            if !value.get().is_finite() || !(0.0..=1.0).contains(&value.get()) {
                findings.push(format!(
                    "参数值非法越界：插件 {} 参数 {}",
                    key.plugin_id.0, key.param_id.0
                ));
            }
        }

        HealthReport {
            is_healthy: findings.is_empty(),
            checked_at_frame: now_frame,
            active_lease_count: self.active_leases.len(),
            findings,
        }
    }

    pub fn export_snapshot(&self) -> StateSnapshot {
        let mut parameter_values = BTreeMap::new();
        for (key, value) in &self.parameter_values {
            parameter_values.insert(*key, value.quantized());
        }
        let mut epoch_counters = BTreeMap::new();
        for (key, epoch) in &self.epoch_counters {
            epoch_counters.insert(*key, epoch.0);
        }
        let mut parameter_modes = BTreeMap::new();
        let mut parameter_locks = BTreeMap::new();
        for (key, spec) in &self.parameters {
            parameter_modes.insert(*key, spec.automation_mode.code());
            if let Some(lock_owner) = spec.locked_by_surface {
                parameter_locks.insert(*key, lock_owner.0);
            }
        }
        let checksum = compute_snapshot_checksum(
            self.last_frame,
            self.next_gesture_id,
            &parameter_values,
            &epoch_counters,
            &parameter_modes,
            &parameter_locks,
        );
        StateSnapshot {
            snapshot_frame: self.last_frame,
            next_gesture_id: self.next_gesture_id,
            parameter_values,
            epoch_counters,
            parameter_modes,
            parameter_locks,
            checksum,
        }
    }

    pub fn verify_snapshot(snapshot: &StateSnapshot) -> Result<(), GestureEpochError> {
        let actual = compute_snapshot_checksum(
            snapshot.snapshot_frame,
            snapshot.next_gesture_id,
            &snapshot.parameter_values,
            &snapshot.epoch_counters,
            &snapshot.parameter_modes,
            &snapshot.parameter_locks,
        );
        if actual != snapshot.checksum {
            return Err(GestureEpochError::SnapshotChecksumMismatch {
                expected: snapshot.checksum,
                actual,
            });
        }
        for (key, mode_code) in &snapshot.parameter_modes {
            let _ = mode_from_code(*mode_code)?;
            if !snapshot.epoch_counters.contains_key(key) {
                return Err(GestureEpochError::SnapshotIntegrityError {
                    detail: format!(
                        "快照缺少参数纪元记录：插件 {} 参数 {}",
                        key.plugin_id.0, key.param_id.0
                    ),
                });
            }
        }
        Ok(())
    }

    pub fn restore_snapshot(&mut self, snapshot: &StateSnapshot) -> Result<(), GestureEpochError> {
        Self::verify_snapshot(snapshot)?;
        for key in snapshot.parameter_values.keys() {
            if !self.parameters.contains_key(key) {
                return Err(GestureEpochError::ParameterNotFound {
                    plugin_id: key.plugin_id.0,
                    param_id: key.param_id.0,
                });
            }
        }
        for surface_id in snapshot.parameter_locks.values() {
            if !self.surfaces.contains_key(&SurfaceId(*surface_id)) {
                return Err(GestureEpochError::SurfaceNotFound {
                    surface_id: *surface_id,
                });
            }
        }

        self.active_leases.clear();
        self.wait_queues.clear();

        for (key, quantized) in &snapshot.parameter_values {
            let restored = NormalizedValue::new((*quantized as f64) / QUANT_SCALE)?;
            self.parameter_values.insert(*key, restored);
        }
        for (key, epoch) in &snapshot.epoch_counters {
            self.epoch_counters.insert(*key, GestureEpoch(*epoch));
        }
        for (key, mode_code) in &snapshot.parameter_modes {
            let mode = mode_from_code(*mode_code)?;
            if let Some(spec) = self.parameters.get_mut(key) {
                spec.automation_mode = mode;
                spec.locked_by_surface = snapshot.parameter_locks.get(key).map(|id| SurfaceId(*id));
            }
        }

        if snapshot.snapshot_frame > self.last_frame {
            self.last_frame = snapshot.snapshot_frame;
        }
        if snapshot.next_gesture_id > self.next_gesture_id {
            self.next_gesture_id = snapshot.next_gesture_id;
        }
        self.sync_active_metric();
        self.record_audit(
            self.last_frame,
            AuditEventKind::SnapshotRestored,
            None,
            None,
            None,
            format!("已从校验通过的快照恢复状态（校验和 {}）", snapshot.checksum),
        );
        Ok(())
    }

    fn evaluate_preemption(
        &self,
        existing: &GestureLease,
        incoming: &SurfaceDescriptor,
        incoming_priority: u16,
        now_frame: u64,
        _lock_owner: Option<SurfaceId>,
    ) -> Result<String, (ConflictOutcome, String)> {
        match self.policy.preemption_policy {
            PreemptionPolicy::StrictPriority => {
                if incoming_priority > existing.effective_priority {
                    Ok(format!(
                        "高优先级控台 {}（{}）抢占低优先级控台 {}（{}）",
                        incoming.surface_id.0,
                        incoming_priority,
                        existing.surface_id.0,
                        existing.effective_priority
                    ))
                } else if incoming_priority == existing.effective_priority {
                    if incoming.can_preempt_same_priority {
                        Ok(format!(
                            "同优先级控台 {} 允许接管当前持有控台 {}",
                            incoming.surface_id.0, existing.surface_id.0
                        ))
                    } else {
                        Err((
                            ConflictOutcome::RejectedEqualPriority,
                            format!(
                                "控台 {} 与当前持有控台 {} 优先级相同且不允许抢占",
                                incoming.surface_id.0, existing.surface_id.0
                            ),
                        ))
                    }
                } else {
                    Err((
                        ConflictOutcome::RejectedLowerPriority,
                        format!(
                            "控台 {}（优先级 {}）低于当前持有控台 {}（优先级 {}）",
                            incoming.surface_id.0,
                            incoming_priority,
                            existing.surface_id.0,
                            existing.effective_priority
                        ),
                    ))
                }
            }
            PreemptionPolicy::FirstTouchWins => Err((
                ConflictOutcome::RejectedFirstTouchActive,
                format!(
                    "先触优先策略生效，控台 {} 持有期间禁止抢占",
                    existing.surface_id.0
                ),
            )),
            PreemptionPolicy::LastTouchWins => Ok(format!(
                "后触优先策略生效，控台 {} 接管并抢占控台 {}",
                incoming.surface_id.0, existing.surface_id.0
            )),
            PreemptionPolicy::PriorityWithIdleGrace => {
                let idle_elapsed = now_frame.saturating_sub(existing.last_update_frame);
                if incoming_priority > existing.effective_priority {
                    Ok(format!(
                        "高优先级控台 {} 立即抢占控台 {}",
                        incoming.surface_id.0, existing.surface_id.0
                    ))
                } else if idle_elapsed >= self.policy.idle_grace_frames {
                    Ok(format!(
                        "原控台 {} 空闲 {} 帧超过宽限期，允许控台 {} 接管",
                        existing.surface_id.0, idle_elapsed, incoming.surface_id.0
                    ))
                } else {
                    Err((
                        ConflictOutcome::RejectedLowerPriority,
                        format!(
                            "原控台 {} 仍在空闲宽限期内（已空闲 {} / {} 帧）",
                            existing.surface_id.0, idle_elapsed, self.policy.idle_grace_frames
                        ),
                    ))
                }
            }
            PreemptionPolicy::ExclusiveLock => Err((
                ConflictOutcome::RejectedLocked,
                format!(
                    "独占锁策略生效，需等待控台 {} 释放后方可申请",
                    existing.surface_id.0
                ),
            )),
            PreemptionPolicy::CooperativeRelease => Err((
                ConflictOutcome::RejectedCooperativeBusy,
                format!(
                    "协作释放策略生效，控台 {} 已加入等待队列",
                    incoming.surface_id.0
                ),
            )),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn grant_new_lease(
        &mut self,
        surface: &SurfaceDescriptor,
        key: ParameterKey,
        frame: u64,
        value: NormalizedValue,
        is_touch_held: bool,
        outcome: ConflictOutcome,
        preempted_gesture_id: Option<GestureId>,
        preempted_surface_id: Option<SurfaceId>,
        reason: String,
    ) -> Result<ArbitrationDecision, GestureEpochError> {
        let current_epoch = self.current_epoch(key);
        let next_epoch = current_epoch.next_checked(key)?;
        let gesture_id = GestureId(self.next_gesture_id);
        self.next_gesture_id = self
            .next_gesture_id
            .checked_add(1)
            .ok_or(GestureEpochError::GestureIdOverflow)?;

        let lease = GestureLease {
            gesture_id,
            key,
            surface_id: surface.surface_id,
            surface_kind: surface.kind,
            effective_priority: surface.effective_priority(),
            epoch: next_epoch,
            phase: GesturePhase::Active,
            started_frame: frame,
            last_update_frame: frame,
            initial_value: value,
            current_value: value,
            last_emitted_value: value,
            min_value: value,
            max_value: value,
            update_count: 1,
            coalesced_count: 0,
            stale_reject_count: 0,
            is_touch_held,
        };
        let emitted = AutomationWriteFrame {
            key,
            epoch: next_epoch,
            gesture_id,
            surface_id: surface.surface_id,
            frame,
            value,
            phase: GesturePhase::Active,
        };

        self.epoch_counters.insert(key, next_epoch);
        self.parameter_values.insert(key, value);
        self.active_leases.insert(key, lease);
        self.push_write_frame(emitted.clone());
        self.metrics.total_begun += 1;
        self.sync_active_metric();
        self.record_audit(
            frame,
            AuditEventKind::GestureBegan,
            Some(key),
            Some(surface.surface_id),
            Some(next_epoch),
            reason.clone(),
        );

        Ok(ArbitrationDecision {
            outcome,
            active_epoch: next_epoch,
            granted_gesture_id: Some(gesture_id),
            preempted_gesture_id,
            preempted_surface_id,
            next_waiting_surface: None,
            emitted_frame: Some(emitted),
            reason,
        })
    }

    fn terminate_lease(
        &mut self,
        key: ParameterKey,
        phase: GesturePhase,
        frame: u64,
        audit_kind: AuditEventKind,
        reason: String,
    ) -> Result<Option<AutomationWriteFrame>, GestureEpochError> {
        let lease = match self.active_leases.remove(&key) {
            Some(active) => active,
            None => return Ok(None),
        };
        let next_epoch = lease.epoch.next_checked(key)?;
        self.epoch_counters.insert(key, next_epoch);

        match phase {
            GesturePhase::Preempted => self.metrics.total_preempted += 1,
            GesturePhase::TimedOut => self.metrics.total_timed_out += 1,
            GesturePhase::Cancelled => self.metrics.total_cancelled += 1,
            GesturePhase::Committed => self.metrics.total_ended += 1,
            _ => {}
        }
        self.sync_active_metric();

        let emitted = if self.policy.emit_end_frame_on_preempt || phase == GesturePhase::Committed {
            let write_frame = AutomationWriteFrame {
                key,
                epoch: lease.epoch,
                gesture_id: lease.gesture_id,
                surface_id: lease.surface_id,
                frame,
                value: lease.current_value,
                phase,
            };
            self.push_write_frame(write_frame.clone());
            Some(write_frame)
        } else {
            None
        };

        self.record_audit(
            frame,
            audit_kind,
            Some(key),
            Some(lease.surface_id),
            Some(next_epoch),
            reason,
        );
        Ok(emitted)
    }

    fn release_all_for_surface_internal(
        &mut self,
        surface_id: SurfaceId,
        now_frame: u64,
        phase: GesturePhase,
        audit_kind: AuditEventKind,
        reason: String,
    ) -> Result<Vec<AutomationWriteFrame>, GestureEpochError> {
        let target_keys: Vec<ParameterKey> = self
            .active_leases
            .iter()
            .filter(|(_, lease)| lease.surface_id == surface_id)
            .map(|(key, _)| *key)
            .collect();
        let mut emitted = Vec::new();
        for key in target_keys {
            if let Some(frame) =
                self.terminate_lease(key, phase, now_frame, audit_kind, reason.clone())?
            {
                emitted.push(frame);
            }
        }
        Ok(emitted)
    }

    fn check_and_advance_frame(&mut self, incoming_frame: u64) -> Result<(), GestureEpochError> {
        if self.policy.enforce_monotonic_frame && incoming_frame < self.last_frame {
            return Err(GestureEpochError::FrameNotMonotonic {
                previous_frame: self.last_frame,
                incoming_frame,
            });
        }
        if incoming_frame > self.last_frame {
            self.last_frame = incoming_frame;
        }
        Ok(())
    }

    fn check_quota_for_surface(&self, surface_id: SurfaceId) -> Option<String> {
        if self.active_leases.len() >= self.policy.max_total_active_gestures {
            return Some(format!(
                "全局活动手势数已达上限 {}",
                self.policy.max_total_active_gestures
            ));
        }
        let surface_count = self
            .active_leases
            .values()
            .filter(|lease| lease.surface_id == surface_id)
            .count();
        if surface_count >= self.policy.max_active_gestures_per_surface {
            return Some(format!(
                "控台 {} 活动手势数已达上限 {}",
                surface_id.0, self.policy.max_active_gestures_per_surface
            ));
        }
        None
    }

    fn check_quota_for_surface_ignoring_key(
        &self,
        surface_id: SurfaceId,
        key: ParameterKey,
    ) -> Option<String> {
        let total = self
            .active_leases
            .keys()
            .filter(|existing_key| **existing_key != key)
            .count();
        if total >= self.policy.max_total_active_gestures {
            return Some(format!(
                "全局活动手势数已达上限 {}",
                self.policy.max_total_active_gestures
            ));
        }
        let surface_count = self
            .active_leases
            .iter()
            .filter(|(existing_key, lease)| **existing_key != key && lease.surface_id == surface_id)
            .count();
        if surface_count >= self.policy.max_active_gestures_per_surface {
            return Some(format!(
                "控台 {} 活动手势数已达上限 {}",
                surface_id.0, self.policy.max_active_gestures_per_surface
            ));
        }
        None
    }

    fn enqueue_waiter(&mut self, key: ParameterKey, surface_id: SurfaceId) {
        let queue = self.wait_queues.entry(key).or_default();
        if queue.contains(&surface_id) {
            return;
        }
        if queue.len() < self.policy.max_wait_queue_per_parameter {
            queue.push(surface_id);
        }
    }

    fn pop_next_waiter(&mut self, key: ParameterKey) -> Option<SurfaceId> {
        let queue = self.wait_queues.get_mut(&key)?;
        let next = if queue.is_empty() {
            None
        } else {
            Some(queue.remove(0))
        };
        if queue.is_empty() {
            self.wait_queues.remove(&key);
        }
        next
    }

    fn push_write_frame(&mut self, frame: AutomationWriteFrame) {
        if self.write_log.len() >= self.policy.max_write_log_entries {
            self.write_log.remove(0);
        }
        self.write_log.push(frame);
        self.metrics.total_emitted_frames += 1;
    }

    fn record_audit(
        &mut self,
        frame: u64,
        kind: AuditEventKind,
        key: Option<ParameterKey>,
        surface_id: Option<SurfaceId>,
        epoch: Option<GestureEpoch>,
        message: String,
    ) {
        if self.audit_log.len() >= self.policy.max_audit_entries {
            self.audit_log.remove(0);
        }
        let record = AuditRecord {
            sequence: self.next_audit_sequence,
            frame,
            kind,
            key,
            surface_id,
            epoch,
            message,
        };
        self.next_audit_sequence += 1;
        self.audit_log.push(record);
    }

    fn sync_registry_metrics(&mut self) {
        self.metrics.registered_surfaces = self.surfaces.len();
        self.metrics.online_surfaces = self.surfaces.values().filter(|s| s.is_online).count();
        self.metrics.registered_parameters = self.parameters.len();
    }

    fn sync_active_metric(&mut self) {
        self.metrics.active_gestures = self.active_leases.len();
    }
}
