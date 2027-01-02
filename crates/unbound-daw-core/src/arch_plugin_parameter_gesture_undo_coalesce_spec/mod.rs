use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginInstanceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GestureId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransactionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MacroGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterAddress {
    pub track_id: TrackId,
    pub plugin_id: PluginInstanceId,
    pub param_id: ParameterId,
}

impl ParameterAddress {
    pub fn new(track_id: u64, plugin_id: u64, param_id: u32) -> Self {
        Self {
            track_id: TrackId(track_id),
            plugin_id: PluginInstanceId(plugin_id),
            param_id: ParameterId(param_id),
        }
    }
}

impl fmt::Display for ParameterAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "轨道{}/插件{}/参数{}",
            self.track_id.0, self.plugin_id.0, self.param_id.0
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParameterKind {
    Continuous,
    Stepped,
    Toggle,
    NormalizedDb,
    FrequencyHz,
}

impl ParameterKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Continuous => "连续参数",
            Self::Stepped => "步进参数",
            Self::Toggle => "开关参数",
            Self::NormalizedDb => "分贝增益参数",
            Self::FrequencyHz => "频率对数参数",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterMeta {
    pub address: ParameterAddress,
    pub name: String,
    pub kind: ParameterKind,
    pub min_display: f64,
    pub max_display: f64,
    pub default_normalized: f64,
    pub step_count: Option<u32>,
    pub unit_label: String,
    pub undoable: bool,
    pub locked: bool,
}

impl ParameterMeta {
    pub fn new(
        address: ParameterAddress,
        name: String,
        kind: ParameterKind,
        min_display: f64,
        max_display: f64,
        default_normalized: f64,
        step_count: Option<u32>,
        unit_label: String,
    ) -> Result<Self, GestureSpecError> {
        if name.trim().is_empty() {
            return Err(GestureSpecError::EmptyName {
                field: String::from("参数名称"),
            });
        }
        if !min_display.is_finite() || !max_display.is_finite() || max_display <= min_display {
            return Err(GestureSpecError::InvalidParameterRange {
                address,
                min_display,
                max_display,
            });
        }
        if !default_normalized.is_finite() || !(0.0..=1.0).contains(&default_normalized) {
            return Err(GestureSpecError::ValueOutOfRange {
                address,
                value: default_normalized,
            });
        }
        match kind {
            ParameterKind::Stepped => {
                if let Some(steps) = step_count {
                    if steps < 2 {
                        return Err(GestureSpecError::InvalidStepCount { address, steps });
                    }
                } else {
                    return Err(GestureSpecError::InvalidStepCount { address, steps: 0 });
                }
            }
            ParameterKind::Toggle => {
                if let Some(steps) = step_count {
                    if steps != 2 {
                        return Err(GestureSpecError::InvalidStepCount { address, steps });
                    }
                }
            }
            ParameterKind::FrequencyHz => {
                if min_display <= 0.0 {
                    return Err(GestureSpecError::InvalidParameterRange {
                        address,
                        min_display,
                        max_display,
                    });
                }
            }
            ParameterKind::Continuous | ParameterKind::NormalizedDb => {}
        }
        Ok(Self {
            address,
            name,
            kind,
            min_display,
            max_display,
            default_normalized,
            step_count: match kind {
                ParameterKind::Toggle => Some(2),
                _ => step_count,
            },
            unit_label,
            undoable: true,
            locked: false,
        })
    }

    pub fn normalize_value(&self, raw_normalized: f64) -> Result<ParameterValue, GestureSpecError> {
        if !raw_normalized.is_finite() || !(0.0..=1.0).contains(&raw_normalized) {
            return Err(GestureSpecError::ValueOutOfRange {
                address: self.address,
                value: raw_normalized,
            });
        }
        let (quantized, step_index) = match self.kind {
            ParameterKind::Toggle => {
                let idx = if raw_normalized >= 0.5 { 1_u32 } else { 0_u32 };
                (idx as f64, Some(idx))
            }
            ParameterKind::Stepped => {
                let steps = self.step_count.unwrap_or(2);
                let max_idx = steps.saturating_sub(1);
                let idx = ((raw_normalized * (max_idx as f64)).round() as u32).min(max_idx);
                let q = (idx as f64) / (max_idx as f64);
                (q, Some(idx))
            }
            ParameterKind::Continuous
            | ParameterKind::NormalizedDb
            | ParameterKind::FrequencyHz => (raw_normalized, None),
        };
        let display_value = match self.kind {
            ParameterKind::FrequencyHz => {
                let ratio = self.max_display / self.min_display;
                self.min_display * ratio.powf(quantized)
            }
            _ => self.min_display + (self.max_display - self.min_display) * quantized,
        };
        Ok(ParameterValue {
            normalized: quantized,
            display_value,
            step_index,
        })
    }

    pub fn default_value(&self) -> Result<ParameterValue, GestureSpecError> {
        self.normalize_value(self.default_normalized)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterValue {
    pub normalized: f64,
    pub display_value: f64,
    pub step_index: Option<u32>,
}

impl ParameterValue {
    pub fn approx_eq(&self, other: &Self, epsilon: f64) -> bool {
        (self.normalized - other.normalized).abs() <= epsilon && self.step_index == other.step_index
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GestureSource {
    MouseDrag,
    MouseWheel,
    KeyboardStep,
    HardwareEncoder,
    TouchControl,
    AutomationWrite,
    TextInput,
    PresetReset,
}

impl GestureSource {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::MouseDrag => "鼠标拖拽",
            Self::MouseWheel => "鼠标滚轮",
            Self::KeyboardStep => "键盘步进",
            Self::HardwareEncoder => "硬件旋钮",
            Self::TouchControl => "触摸控台",
            Self::AutomationWrite => "自动化写入",
            Self::TextInput => "文本输入",
            Self::PresetReset => "恢复默认",
        }
    }

    pub fn is_window_coalesceable(&self) -> bool {
        matches!(
            self,
            Self::MouseWheel | Self::KeyboardStep | Self::HardwareEncoder
        )
    }

    pub fn requires_explicit_pairing(&self) -> bool {
        matches!(
            self,
            Self::MouseDrag | Self::TouchControl | Self::AutomationWrite
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureState {
    Active,
    Committed,
    Cancelled,
}

impl GestureState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Active => "进行中",
            Self::Committed => "已提交",
            Self::Cancelled => "已取消",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveGestureSession {
    pub gesture_id: GestureId,
    pub address: ParameterAddress,
    pub source: GestureSource,
    pub start_time_ms: u64,
    pub last_event_ms: u64,
    pub start_value: ParameterValue,
    pub current_value: ParameterValue,
    pub min_seen: f64,
    pub max_seen: f64,
    pub event_count: u32,
    pub fine_adjust: bool,
    pub macro_group: Option<MacroGroupId>,
    pub state: GestureState,
}

impl ActiveGestureSession {
    pub fn has_effective_change(&self, epsilon: f64) -> bool {
        !self.start_value.approx_eq(&self.current_value, epsilon)
    }

    pub fn duration_ms(&self) -> u64 {
        self.last_event_ms.saturating_sub(self.start_time_ms)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalescePolicy {
    pub idle_timeout_ms: u64,
    pub wheel_merge_window_ms: u64,
    pub epsilon: f64,
    pub max_undo_entries: usize,
    pub max_updates_per_gesture: u32,
    pub allow_cross_source_merge: bool,
    pub require_gesture_token_for_drag: bool,
    pub cancel_restores_initial_value: bool,
    pub record_no_op_transactions: bool,
    pub allow_multi_param_macro: bool,
}

impl CoalescePolicy {
    pub fn validate(&self) -> Result<(), GestureSpecError> {
        if self.idle_timeout_ms == 0 {
            return Err(GestureSpecError::InvalidPolicy {
                reason: String::from("手势空闲超时阈值必须大于零"),
            });
        }
        if self.wheel_merge_window_ms == 0 {
            return Err(GestureSpecError::InvalidPolicy {
                reason: String::from("离散微调合并窗口必须大于零"),
            });
        }
        if !self.epsilon.is_finite() || self.epsilon < 0.0 || self.epsilon >= 0.5 {
            return Err(GestureSpecError::InvalidPolicy {
                reason: String::from("有效变化死区阈值必须为有限浮点数且位于 [0.0, 0.5) 区间"),
            });
        }
        if self.max_undo_entries == 0 {
            return Err(GestureSpecError::InvalidPolicy {
                reason: String::from("撤销栈最大容量必须大于零"),
            });
        }
        if self.max_updates_per_gesture == 0 {
            return Err(GestureSpecError::InvalidPolicy {
                reason: String::from("单次手势最大更新采样上限必须大于零"),
            });
        }
        Ok(())
    }
}

pub fn default_studio_policy() -> CoalescePolicy {
    CoalescePolicy {
        idle_timeout_ms: 800,
        wheel_merge_window_ms: 450,
        epsilon: 1e-5,
        max_undo_entries: 256,
        max_updates_per_gesture: 4096,
        allow_cross_source_merge: false,
        require_gesture_token_for_drag: true,
        cancel_restores_initial_value: true,
        record_no_op_transactions: false,
        allow_multi_param_macro: true,
    }
}

pub fn tight_live_policy() -> CoalescePolicy {
    CoalescePolicy {
        idle_timeout_ms: 400,
        wheel_merge_window_ms: 250,
        epsilon: 5e-5,
        max_undo_entries: 128,
        max_updates_per_gesture: 1024,
        allow_cross_source_merge: false,
        require_gesture_token_for_drag: true,
        cancel_restores_initial_value: true,
        record_no_op_transactions: false,
        allow_multi_param_macro: true,
    }
}

pub fn granular_audit_policy() -> CoalescePolicy {
    CoalescePolicy {
        idle_timeout_ms: 1200,
        wheel_merge_window_ms: 100,
        epsilon: 1e-6,
        max_undo_entries: 512,
        max_updates_per_gesture: 8192,
        allow_cross_source_merge: false,
        require_gesture_token_for_drag: true,
        cancel_restores_initial_value: true,
        record_no_op_transactions: false,
        allow_multi_param_macro: true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalesceDecision {
    StartedActive,
    MergedIntoActive,
    CreatedTransaction,
    MergedIntoTopTransaction,
    IgnoredNoOp,
    IgnoredNonUndoable,
    CancelledRolledBack,
    CancelledNoRollback,
}

impl CoalesceDecision {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::StartedActive => "已开启活跃手势",
            Self::MergedIntoActive => "已并入当前活跃手势",
            Self::CreatedTransaction => "已创建新撤销事务",
            Self::MergedIntoTopTransaction => "已合并至栈顶撤销事务",
            Self::IgnoredNoOp => "无实质变化已忽略",
            Self::IgnoredNonUndoable => "参数不可撤销已跳过入栈",
            Self::CancelledRolledBack => "手势取消并回滚初始值",
            Self::CancelledNoRollback => "手势取消未回滚参数值",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSnapshotChange {
    pub address: ParameterAddress,
    pub parameter_name: String,
    pub before: ParameterValue,
    pub after: ParameterValue,
    pub sample_count: u32,
}

impl ParameterSnapshotChange {
    pub fn is_effective(&self, epsilon: f64) -> bool {
        !self.before.approx_eq(&self.after, epsilon)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoTransaction {
    pub tx_id: TransactionId,
    pub label: String,
    pub source: GestureSource,
    pub started_ms: u64,
    pub committed_ms: u64,
    pub sealed: bool,
    pub changes: BTreeMap<ParameterAddress, ParameterSnapshotChange>,
    pub gesture_ids: BTreeSet<GestureId>,
    pub macro_group: Option<MacroGroupId>,
    pub total_input_events: u64,
}

impl UndoTransaction {
    pub fn can_merge_window(
        &self,
        address: ParameterAddress,
        source: GestureSource,
        now_ms: u64,
        policy: &CoalescePolicy,
    ) -> bool {
        if self.sealed || self.macro_group.is_some() {
            return false;
        }
        if !source.is_window_coalesceable() {
            return false;
        }
        if !policy.allow_cross_source_merge && self.source != source {
            return false;
        }
        if self.changes.len() != 1 || !self.changes.contains_key(&address) {
            return false;
        }
        now_ms >= self.committed_ms
            && now_ms.saturating_sub(self.committed_ms) <= policy.wheel_merge_window_ms
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GestureDispatchOutcome {
    pub decision: CoalesceDecision,
    pub gesture_id: Option<GestureId>,
    pub tx_id: Option<TransactionId>,
    pub applied_value: ParameterValue,
    pub auto_sealed_tx_ids: Vec<TransactionId>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoRedoOutcome {
    pub tx_id: TransactionId,
    pub label: String,
    pub applied_changes: Vec<(ParameterAddress, ParameterValue)>,
    pub undo_depth: usize,
    pub redo_depth: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransactionTimelineEntry {
    pub tx_id: TransactionId,
    pub label: String,
    pub source: GestureSource,
    pub started_ms: u64,
    pub committed_ms: u64,
    pub parameter_count: usize,
    pub total_input_events: u64,
    pub sealed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoordinatorAuditReport {
    pub registered_parameter_count: usize,
    pub active_gesture_count: usize,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub evicted_transaction_count: u64,
    pub total_input_events: u64,
    pub total_committed_transactions: u64,
    pub coalesce_ratio: f64,
    pub open_macro_group: Option<MacroGroupId>,
    pub state_checksum: u64,
    pub issues: Vec<String>,
}

impl CoordinatorAuditReport {
    pub fn is_healthy(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GestureSpecError {
    EmptyName {
        field: String,
    },
    InvalidParameterRange {
        address: ParameterAddress,
        min_display: f64,
        max_display: f64,
    },
    InvalidStepCount {
        address: ParameterAddress,
        steps: u32,
    },
    ValueOutOfRange {
        address: ParameterAddress,
        value: f64,
    },
    InvalidPolicy {
        reason: String,
    },
    DuplicateParameter {
        address: ParameterAddress,
    },
    ParameterNotFound {
        address: ParameterAddress,
    },
    ParameterLocked {
        address: ParameterAddress,
    },
    GestureNotFound {
        gesture_id: GestureId,
    },
    GestureConflict {
        address: ParameterAddress,
        existing_gesture_id: GestureId,
    },
    GestureAlreadyFinished {
        gesture_id: GestureId,
        state: GestureState,
    },
    GestureTokenRequired {
        source: GestureSource,
    },
    UpdateLimitExceeded {
        gesture_id: GestureId,
        limit: u32,
    },
    NonMonotonicTimestamp {
        previous_ms: u64,
        current_ms: u64,
    },
    MacroGroupDisabled,
    MacroGroupAlreadyActive {
        group_id: MacroGroupId,
    },
    MacroGroupNotFound {
        group_id: MacroGroupId,
    },
    NothingToUndo,
    NothingToRedo,
}

impl GestureSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyName { field } => format!("{field}不能为空"),
            Self::InvalidParameterRange {
                address,
                min_display,
                max_display,
            } => format!(
                "参数 {address} 显示范围非法：最小值 {min_display} 与最大值 {max_display} 不满足有限递增约束"
            ),
            Self::InvalidStepCount { address, steps } => {
                format!("参数 {address} 的步进数量 {steps} 非法，步进参数至少需要 2 个挡位")
            }
            Self::ValueOutOfRange { address, value } => {
                format!("参数 {address} 归一化取值 {value} 超出 [0.0, 1.0] 或非有限数值")
            }
            Self::InvalidPolicy { reason } => format!("手势与撤销合并策略无效：{reason}"),
            Self::DuplicateParameter { address } => format!("参数 {address} 已注册，禁止重复注册"),
            Self::ParameterNotFound { address } => format!("未找到已注册的参数：{address}"),
            Self::ParameterLocked { address } => {
                format!("参数 {address} 当前处于锁定状态，禁止修改")
            }
            Self::GestureNotFound { gesture_id } => {
                format!("未找到编号为 {} 的活跃手势", gesture_id.0)
            }
            Self::GestureConflict {
                address,
                existing_gesture_id,
            } => format!(
                "参数 {address} 已被手势 {} 占用，禁止并发开启第二个拖拽手势",
                existing_gesture_id.0
            ),
            Self::GestureAlreadyFinished { gesture_id, state } => {
                format!(
                    "手势 {} 已处于{}状态，禁止继续写入事件",
                    gesture_id.0,
                    state.label_zh()
                )
            }
            Self::GestureTokenRequired { source } => {
                format!(
                    "交互来源「{}」必须通过配对手势起止令牌执行，禁止直接调用离散编辑接口",
                    source.label_zh()
                )
            }
            Self::UpdateLimitExceeded { gesture_id, limit } => {
                format!("手势 {} 的更新采样次数超出上限 {limit}", gesture_id.0)
            }
            Self::NonMonotonicTimestamp {
                previous_ms,
                current_ms,
            } => format!("时间戳未保持单调不减：上一时刻 {previous_ms}ms，当前时刻 {current_ms}ms"),
            Self::MacroGroupDisabled => String::from("当前策略未启用多参数宏分组事务"),
            Self::MacroGroupAlreadyActive { group_id } => {
                format!("已有活跃宏分组 {}，请先提交或取消该分组", group_id.0)
            }
            Self::MacroGroupNotFound { group_id } => format!("未找到活跃宏分组 {}", group_id.0),
            Self::NothingToUndo => String::from("撤销栈为空，当前没有可撤销的参数事务"),
            Self::NothingToRedo => String::from("重做栈为空，当前没有可重做的参数事务"),
        }
    }
}

impl fmt::Display for GestureSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl std::error::Error for GestureSpecError {}

#[derive(Debug, Clone)]
struct ActiveMacroGroup {
    group_id: MacroGroupId,
    label: String,
    source: GestureSource,
    started_ms: u64,
    last_event_ms: u64,
    changes: BTreeMap<ParameterAddress, ParameterSnapshotChange>,
    gesture_ids: BTreeSet<GestureId>,
    total_input_events: u64,
}

#[derive(Debug, Clone)]
pub struct GestureUndoCoordinator {
    policy: CoalescePolicy,
    params: BTreeMap<ParameterAddress, ParameterMeta>,
    current_values: BTreeMap<ParameterAddress, ParameterValue>,
    active_gestures: BTreeMap<GestureId, ActiveGestureSession>,
    param_to_gesture: BTreeMap<ParameterAddress, GestureId>,
    active_macro: Option<ActiveMacroGroup>,
    undo_stack: Vec<UndoTransaction>,
    redo_stack: Vec<UndoTransaction>,
    next_gesture_id: u64,
    next_tx_id: u64,
    next_macro_id: u64,
    evicted_tx_count: u64,
    total_input_events: u64,
    total_committed_tx_count: u64,
}

impl GestureUndoCoordinator {
    pub fn new(policy: CoalescePolicy) -> Result<Self, GestureSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            params: BTreeMap::new(),
            current_values: BTreeMap::new(),
            active_gestures: BTreeMap::new(),
            param_to_gesture: BTreeMap::new(),
            active_macro: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            next_gesture_id: 1,
            next_tx_id: 1,
            next_macro_id: 1,
            evicted_tx_count: 0,
            total_input_events: 0,
            total_committed_tx_count: 0,
        })
    }

    pub fn policy(&self) -> &CoalescePolicy {
        &self.policy
    }

    pub fn register_parameter(
        &mut self,
        meta: ParameterMeta,
    ) -> Result<ParameterValue, GestureSpecError> {
        if self.params.contains_key(&meta.address) {
            return Err(GestureSpecError::DuplicateParameter {
                address: meta.address,
            });
        }
        let default_val = meta.default_value()?;
        let addr = meta.address;
        self.params.insert(addr, meta);
        self.current_values.insert(addr, default_val);
        Ok(default_val)
    }

    pub fn set_parameter_locked(
        &mut self,
        address: ParameterAddress,
        locked: bool,
    ) -> Result<(), GestureSpecError> {
        let meta = self
            .params
            .get_mut(&address)
            .ok_or(GestureSpecError::ParameterNotFound { address })?;
        meta.locked = locked;
        Ok(())
    }

    pub fn set_parameter_undoable(
        &mut self,
        address: ParameterAddress,
        undoable: bool,
    ) -> Result<(), GestureSpecError> {
        let meta = self
            .params
            .get_mut(&address)
            .ok_or(GestureSpecError::ParameterNotFound { address })?;
        meta.undoable = undoable;
        Ok(())
    }

    pub fn get_parameter_value(
        &self,
        address: ParameterAddress,
    ) -> Result<ParameterValue, GestureSpecError> {
        self.current_values
            .get(&address)
            .copied()
            .ok_or(GestureSpecError::ParameterNotFound { address })
    }

    pub fn active_gesture_count(&self) -> usize {
        self.active_gestures.len()
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn begin_macro_group(
        &mut self,
        label: String,
        source: GestureSource,
        now_ms: u64,
    ) -> Result<MacroGroupId, GestureSpecError> {
        if !self.policy.allow_multi_param_macro {
            return Err(GestureSpecError::MacroGroupDisabled);
        }
        if label.trim().is_empty() {
            return Err(GestureSpecError::EmptyName {
                field: String::from("宏分组名称"),
            });
        }
        if let Some(existing) = &self.active_macro {
            return Err(GestureSpecError::MacroGroupAlreadyActive {
                group_id: existing.group_id,
            });
        }
        let group_id = MacroGroupId(self.next_macro_id);
        self.next_macro_id = self.next_macro_id.saturating_add(1);
        self.active_macro = Some(ActiveMacroGroup {
            group_id,
            label,
            source,
            started_ms: now_ms,
            last_event_ms: now_ms,
            changes: BTreeMap::new(),
            gesture_ids: BTreeSet::new(),
            total_input_events: 0,
        });
        Ok(group_id)
    }

    pub fn end_macro_group(
        &mut self,
        group_id: MacroGroupId,
        now_ms: u64,
    ) -> Result<Option<TransactionId>, GestureSpecError> {
        let macro_group = self
            .active_macro
            .take()
            .ok_or(GestureSpecError::MacroGroupNotFound { group_id })?;
        if macro_group.group_id != group_id {
            self.active_macro = Some(macro_group);
            return Err(GestureSpecError::MacroGroupNotFound { group_id });
        }
        if now_ms < macro_group.last_event_ms {
            let prev = macro_group.last_event_ms;
            self.active_macro = Some(macro_group);
            return Err(GestureSpecError::NonMonotonicTimestamp {
                previous_ms: prev,
                current_ms: now_ms,
            });
        }
        let mut effective_changes = BTreeMap::new();
        for (addr, ch) in macro_group.changes {
            if self.policy.record_no_op_transactions || ch.is_effective(self.policy.epsilon) {
                effective_changes.insert(addr, ch);
            }
        }
        if effective_changes.is_empty() {
            return Ok(None);
        }
        let tx_id = TransactionId(self.next_tx_id);
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        let tx = UndoTransaction {
            tx_id,
            label: macro_group.label,
            source: macro_group.source,
            started_ms: macro_group.started_ms,
            committed_ms: now_ms,
            sealed: true,
            changes: effective_changes,
            gesture_ids: macro_group.gesture_ids,
            macro_group: Some(group_id),
            total_input_events: macro_group.total_input_events,
        };
        self.push_undo_transaction(tx);
        Ok(Some(tx_id))
    }

    pub fn cancel_macro_group(
        &mut self,
        group_id: MacroGroupId,
    ) -> Result<usize, GestureSpecError> {
        let macro_group = self
            .active_macro
            .take()
            .ok_or(GestureSpecError::MacroGroupNotFound { group_id })?;
        if macro_group.group_id != group_id {
            self.active_macro = Some(macro_group);
            return Err(GestureSpecError::MacroGroupNotFound { group_id });
        }
        let affected_gestures: Vec<GestureId> = self
            .active_gestures
            .iter()
            .filter(|(_, s)| s.macro_group == Some(group_id))
            .map(|(gid, _)| *gid)
            .collect();
        for gid in affected_gestures {
            if let Some(session) = self.active_gestures.remove(&gid) {
                self.param_to_gesture.remove(&session.address);
            }
        }
        let rollback_count = macro_group.changes.len();
        if self.policy.cancel_restores_initial_value {
            for (addr, ch) in macro_group.changes {
                self.current_values.insert(addr, ch.before);
            }
        }
        Ok(rollback_count)
    }

    pub fn begin_gesture(
        &mut self,
        address: ParameterAddress,
        source: GestureSource,
        now_ms: u64,
        fine_adjust: bool,
    ) -> Result<GestureDispatchOutcome, GestureSpecError> {
        let auto_sealed_tx_ids = self.flush_expired_internal(now_ms);
        let meta = self
            .params
            .get(&address)
            .ok_or(GestureSpecError::ParameterNotFound { address })?;
        if meta.locked {
            return Err(GestureSpecError::ParameterLocked { address });
        }
        if let Some(existing) = self.param_to_gesture.get(&address).copied() {
            return Err(GestureSpecError::GestureConflict {
                address,
                existing_gesture_id: existing,
            });
        }
        let start_val = self
            .current_values
            .get(&address)
            .copied()
            .ok_or(GestureSpecError::ParameterNotFound { address })?;
        let gesture_id = GestureId(self.next_gesture_id);
        self.next_gesture_id = self.next_gesture_id.saturating_add(1);
        let macro_group = self.active_macro.as_ref().map(|g| g.group_id);
        let session = ActiveGestureSession {
            gesture_id,
            address,
            source,
            start_time_ms: now_ms,
            last_event_ms: now_ms,
            start_value: start_val,
            current_value: start_val,
            min_seen: start_val.normalized,
            max_seen: start_val.normalized,
            event_count: 1,
            fine_adjust,
            macro_group,
            state: GestureState::Active,
        };
        self.active_gestures.insert(gesture_id, session);
        self.param_to_gesture.insert(address, gesture_id);
        self.total_input_events = self.total_input_events.saturating_add(1);
        Ok(GestureDispatchOutcome {
            decision: CoalesceDecision::StartedActive,
            gesture_id: Some(gesture_id),
            tx_id: None,
            applied_value: start_val,
            auto_sealed_tx_ids,
            warnings: Vec::new(),
        })
    }

    pub fn update_gesture(
        &mut self,
        gesture_id: GestureId,
        raw_normalized: f64,
        now_ms: u64,
    ) -> Result<GestureDispatchOutcome, GestureSpecError> {
        let (address, prev_ms, event_count, state) = {
            let s = self
                .active_gestures
                .get(&gesture_id)
                .ok_or(GestureSpecError::GestureNotFound { gesture_id })?;
            (s.address, s.last_event_ms, s.event_count, s.state)
        };
        if state != GestureState::Active {
            return Err(GestureSpecError::GestureAlreadyFinished { gesture_id, state });
        }
        if now_ms < prev_ms {
            return Err(GestureSpecError::NonMonotonicTimestamp {
                previous_ms: prev_ms,
                current_ms: now_ms,
            });
        }
        if event_count >= self.policy.max_updates_per_gesture {
            return Err(GestureSpecError::UpdateLimitExceeded {
                gesture_id,
                limit: self.policy.max_updates_per_gesture,
            });
        }
        let meta = self
            .params
            .get(&address)
            .ok_or(GestureSpecError::ParameterNotFound { address })?;
        if meta.locked {
            return Err(GestureSpecError::ParameterLocked { address });
        }
        let next_val = meta.normalize_value(raw_normalized)?;
        self.current_values.insert(address, next_val);
        if let Some(session) = self.active_gestures.get_mut(&gesture_id) {
            session.current_value = next_val;
            session.last_event_ms = now_ms;
            session.min_seen = session.min_seen.min(next_val.normalized);
            session.max_seen = session.max_seen.max(next_val.normalized);
            session.event_count = session.event_count.saturating_add(1);
        }
        self.total_input_events = self.total_input_events.saturating_add(1);
        Ok(GestureDispatchOutcome {
            decision: CoalesceDecision::MergedIntoActive,
            gesture_id: Some(gesture_id),
            tx_id: None,
            applied_value: next_val,
            auto_sealed_tx_ids: Vec::new(),
            warnings: Vec::new(),
        })
    }

    pub fn end_gesture(
        &mut self,
        gesture_id: GestureId,
        now_ms: u64,
    ) -> Result<GestureDispatchOutcome, GestureSpecError> {
        let session = self
            .active_gestures
            .get(&gesture_id)
            .cloned()
            .ok_or(GestureSpecError::GestureNotFound { gesture_id })?;
        if session.state != GestureState::Active {
            return Err(GestureSpecError::GestureAlreadyFinished {
                gesture_id,
                state: session.state,
            });
        }
        if now_ms < session.last_event_ms {
            return Err(GestureSpecError::NonMonotonicTimestamp {
                previous_ms: session.last_event_ms,
                current_ms: now_ms,
            });
        }
        self.active_gestures.remove(&gesture_id);
        self.param_to_gesture.remove(&session.address);
        let outcome = self.commit_finished_session(session, now_ms)?;
        Ok(outcome)
    }

    pub fn cancel_gesture(
        &mut self,
        gesture_id: GestureId,
    ) -> Result<GestureDispatchOutcome, GestureSpecError> {
        let session = self
            .active_gestures
            .remove(&gesture_id)
            .ok_or(GestureSpecError::GestureNotFound { gesture_id })?;
        self.param_to_gesture.remove(&session.address);
        if self.policy.cancel_restores_initial_value {
            self.current_values
                .insert(session.address, session.start_value);
            Ok(GestureDispatchOutcome {
                decision: CoalesceDecision::CancelledRolledBack,
                gesture_id: Some(gesture_id),
                tx_id: None,
                applied_value: session.start_value,
                auto_sealed_tx_ids: Vec::new(),
                warnings: Vec::new(),
            })
        } else {
            Ok(GestureDispatchOutcome {
                decision: CoalesceDecision::CancelledNoRollback,
                gesture_id: Some(gesture_id),
                tx_id: None,
                applied_value: session.current_value,
                auto_sealed_tx_ids: Vec::new(),
                warnings: vec![String::from("策略已关闭取消回滚，保留当前参数值")],
            })
        }
    }

    pub fn apply_discrete_edit(
        &mut self,
        address: ParameterAddress,
        source: GestureSource,
        raw_normalized: f64,
        now_ms: u64,
    ) -> Result<GestureDispatchOutcome, GestureSpecError> {
        if self.policy.require_gesture_token_for_drag && source.requires_explicit_pairing() {
            return Err(GestureSpecError::GestureTokenRequired { source });
        }
        let auto_sealed_tx_ids = self.flush_expired_internal(now_ms);
        if let Some(existing) = self.param_to_gesture.get(&address).copied() {
            return Err(GestureSpecError::GestureConflict {
                address,
                existing_gesture_id: existing,
            });
        }
        let (meta_name, undoable, locked, next_val) = {
            let meta = self
                .params
                .get(&address)
                .ok_or(GestureSpecError::ParameterNotFound { address })?;
            if meta.locked {
                return Err(GestureSpecError::ParameterLocked { address });
            }
            let val = meta.normalize_value(raw_normalized)?;
            (meta.name.clone(), meta.undoable, meta.locked, val)
        };
        let _ = locked;
        let before_val = self
            .current_values
            .get(&address)
            .copied()
            .ok_or(GestureSpecError::ParameterNotFound { address })?;
        self.current_values.insert(address, next_val);
        self.total_input_events = self.total_input_events.saturating_add(1);

        if !undoable {
            return Ok(GestureDispatchOutcome {
                decision: CoalesceDecision::IgnoredNonUndoable,
                gesture_id: None,
                tx_id: None,
                applied_value: next_val,
                auto_sealed_tx_ids,
                warnings: Vec::new(),
            });
        }

        if let Some(macro_group) = self.active_macro.as_mut() {
            macro_group.last_event_ms = now_ms;
            macro_group.total_input_events = macro_group.total_input_events.saturating_add(1);
            let entry =
                macro_group
                    .changes
                    .entry(address)
                    .or_insert_with(|| ParameterSnapshotChange {
                        address,
                        parameter_name: meta_name.clone(),
                        before: before_val,
                        after: next_val,
                        sample_count: 0,
                    });
            entry.after = next_val;
            entry.sample_count = entry.sample_count.saturating_add(1);
            return Ok(GestureDispatchOutcome {
                decision: CoalesceDecision::MergedIntoActive,
                gesture_id: None,
                tx_id: None,
                applied_value: next_val,
                auto_sealed_tx_ids,
                warnings: Vec::new(),
            });
        }

        let is_effective = !before_val.approx_eq(&next_val, self.policy.epsilon);
        if !is_effective && !self.policy.record_no_op_transactions {
            return Ok(GestureDispatchOutcome {
                decision: CoalesceDecision::IgnoredNoOp,
                gesture_id: None,
                tx_id: None,
                applied_value: next_val,
                auto_sealed_tx_ids,
                warnings: Vec::new(),
            });
        }

        let can_merge = self
            .undo_stack
            .last()
            .is_some_and(|top| top.can_merge_window(address, source, now_ms, &self.policy));
        if can_merge {
            if let Some(top) = self.undo_stack.last_mut() {
                if let Some(ch) = top.changes.get_mut(&address) {
                    ch.after = next_val;
                    ch.sample_count = ch.sample_count.saturating_add(1);
                }
                top.committed_ms = now_ms;
                top.total_input_events = top.total_input_events.saturating_add(1);
                self.redo_stack.clear();
                let merged_id = top.tx_id;
                return Ok(GestureDispatchOutcome {
                    decision: CoalesceDecision::MergedIntoTopTransaction,
                    gesture_id: None,
                    tx_id: Some(merged_id),
                    applied_value: next_val,
                    auto_sealed_tx_ids,
                    warnings: Vec::new(),
                });
            }
        }

        let tx_id = TransactionId(self.next_tx_id);
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        let mut changes = BTreeMap::new();
        changes.insert(
            address,
            ParameterSnapshotChange {
                address,
                parameter_name: meta_name.clone(),
                before: before_val,
                after: next_val,
                sample_count: 1,
            },
        );
        let tx = UndoTransaction {
            tx_id,
            label: format!("{}「{}」", source.label_zh(), meta_name),
            source,
            started_ms: now_ms,
            committed_ms: now_ms,
            sealed: !source.is_window_coalesceable(),
            changes,
            gesture_ids: BTreeSet::new(),
            macro_group: None,
            total_input_events: 1,
        };
        self.push_undo_transaction(tx);
        Ok(GestureDispatchOutcome {
            decision: CoalesceDecision::CreatedTransaction,
            gesture_id: None,
            tx_id: Some(tx_id),
            applied_value: next_val,
            auto_sealed_tx_ids,
            warnings: Vec::new(),
        })
    }

    pub fn flush_expired_gestures(&mut self, now_ms: u64) -> Vec<TransactionId> {
        self.flush_expired_internal(now_ms)
    }

    pub fn seal_top_transaction(&mut self) -> Option<TransactionId> {
        let top = self.undo_stack.last_mut()?;
        top.sealed = true;
        Some(top.tx_id)
    }

    pub fn undo(&mut self) -> Result<UndoRedoOutcome, GestureSpecError> {
        let tx = self
            .undo_stack
            .pop()
            .ok_or(GestureSpecError::NothingToUndo)?;
        let mut applied_changes = Vec::new();
        for (addr, ch) in &tx.changes {
            self.current_values.insert(*addr, ch.before);
            applied_changes.push((*addr, ch.before));
        }
        let tx_id = tx.tx_id;
        let label = tx.label.clone();
        self.redo_stack.push(tx);
        Ok(UndoRedoOutcome {
            tx_id,
            label,
            applied_changes,
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
        })
    }

    pub fn redo(&mut self) -> Result<UndoRedoOutcome, GestureSpecError> {
        let tx = self
            .redo_stack
            .pop()
            .ok_or(GestureSpecError::NothingToRedo)?;
        let mut applied_changes = Vec::new();
        for (addr, ch) in &tx.changes {
            self.current_values.insert(*addr, ch.after);
            applied_changes.push((*addr, ch.after));
        }
        let tx_id = tx.tx_id;
        let label = tx.label.clone();
        self.undo_stack.push(tx);
        Ok(UndoRedoOutcome {
            tx_id,
            label,
            applied_changes,
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
        })
    }

    pub fn clear_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn export_timeline_summary(&self) -> Vec<TransactionTimelineEntry> {
        self.undo_stack
            .iter()
            .map(|tx| TransactionTimelineEntry {
                tx_id: tx.tx_id,
                label: tx.label.clone(),
                source: tx.source,
                started_ms: tx.started_ms,
                committed_ms: tx.committed_ms,
                parameter_count: tx.changes.len(),
                total_input_events: tx.total_input_events,
                sealed: tx.sealed,
            })
            .collect()
    }

    pub fn audit(&self) -> CoordinatorAuditReport {
        let mut issues = Vec::new();
        if self.active_gestures.len() != self.param_to_gesture.len() {
            issues.push(String::from("活跃手势表与参数占用索引数量不一致"));
        }
        for (gid, session) in &self.active_gestures {
            match self.param_to_gesture.get(&session.address) {
                Some(mapped) if mapped == gid => {}
                _ => issues.push(format!(
                    "手势 {} 对应的参数 {} 缺少一致的反向占用映射",
                    gid.0, session.address
                )),
            }
            if !self.params.contains_key(&session.address) {
                issues.push(format!(
                    "活跃手势 {} 引用了未注册的参数 {}",
                    gid.0, session.address
                ));
            }
        }
        for (addr, meta) in &self.params {
            if !self.current_values.contains_key(addr) {
                issues.push(format!("已注册参数 {} ({}) 缺失当前值", addr, meta.name));
            }
        }
        if self.undo_stack.len() > self.policy.max_undo_entries {
            issues.push(format!(
                "撤销栈深度 {} 超出策略上限 {}",
                self.undo_stack.len(),
                self.policy.max_undo_entries
            ));
        }
        for tx in &self.undo_stack {
            if tx.changes.is_empty() {
                issues.push(format!("撤销事务 {} 不包含任何参数变更", tx.tx_id.0));
            }
        }
        let coalesce_ratio = if self.total_input_events == 0 {
            1.0
        } else {
            let committed = self.total_committed_tx_count as f64;
            let events = self.total_input_events as f64;
            (1.0 - (committed / events)).clamp(0.0, 1.0)
        };
        let state_checksum = self.compute_state_checksum();
        CoordinatorAuditReport {
            registered_parameter_count: self.params.len(),
            active_gesture_count: self.active_gestures.len(),
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
            evicted_transaction_count: self.evicted_tx_count,
            total_input_events: self.total_input_events,
            total_committed_transactions: self.total_committed_tx_count,
            coalesce_ratio,
            open_macro_group: self.active_macro.as_ref().map(|m| m.group_id),
            state_checksum,
            issues,
        }
    }

    fn flush_expired_internal(&mut self, now_ms: u64) -> Vec<TransactionId> {
        let expired: Vec<GestureId> = self
            .active_gestures
            .iter()
            .filter(|(_, s)| {
                now_ms >= s.last_event_ms
                    && now_ms.saturating_sub(s.last_event_ms) >= self.policy.idle_timeout_ms
            })
            .map(|(gid, _)| *gid)
            .collect();
        let mut sealed_ids = Vec::new();
        for gid in expired {
            if let Some(session) = self.active_gestures.remove(&gid) {
                self.param_to_gesture.remove(&session.address);
                if let Ok(outcome) = self.commit_finished_session(session, now_ms) {
                    if let Some(tx_id) = outcome.tx_id {
                        sealed_ids.push(tx_id);
                    }
                }
            }
        }
        sealed_ids
    }

    fn commit_finished_session(
        &mut self,
        session: ActiveGestureSession,
        committed_ms: u64,
    ) -> Result<GestureDispatchOutcome, GestureSpecError> {
        let meta =
            self.params
                .get(&session.address)
                .ok_or(GestureSpecError::ParameterNotFound {
                    address: session.address,
                })?;
        let meta_name = meta.name.clone();
        let undoable = meta.undoable;

        if !undoable {
            return Ok(GestureDispatchOutcome {
                decision: CoalesceDecision::IgnoredNonUndoable,
                gesture_id: Some(session.gesture_id),
                tx_id: None,
                applied_value: session.current_value,
                auto_sealed_tx_ids: Vec::new(),
                warnings: Vec::new(),
            });
        }

        if let Some(group_id) = session.macro_group {
            if let Some(macro_group) = self.active_macro.as_mut() {
                if macro_group.group_id == group_id {
                    macro_group.last_event_ms = committed_ms.max(macro_group.last_event_ms);
                    macro_group.gesture_ids.insert(session.gesture_id);
                    macro_group.total_input_events = macro_group
                        .total_input_events
                        .saturating_add(session.event_count as u64);
                    let entry = macro_group
                        .changes
                        .entry(session.address)
                        .or_insert_with(|| ParameterSnapshotChange {
                            address: session.address,
                            parameter_name: meta_name.clone(),
                            before: session.start_value,
                            after: session.current_value,
                            sample_count: 0,
                        });
                    entry.after = session.current_value;
                    entry.sample_count = entry.sample_count.saturating_add(session.event_count);
                    return Ok(GestureDispatchOutcome {
                        decision: CoalesceDecision::MergedIntoActive,
                        gesture_id: Some(session.gesture_id),
                        tx_id: None,
                        applied_value: session.current_value,
                        auto_sealed_tx_ids: Vec::new(),
                        warnings: Vec::new(),
                    });
                }
            }
        }

        if !session.has_effective_change(self.policy.epsilon)
            && !self.policy.record_no_op_transactions
        {
            return Ok(GestureDispatchOutcome {
                decision: CoalesceDecision::IgnoredNoOp,
                gesture_id: Some(session.gesture_id),
                tx_id: None,
                applied_value: session.current_value,
                auto_sealed_tx_ids: Vec::new(),
                warnings: Vec::new(),
            });
        }

        let tx_id = TransactionId(self.next_tx_id);
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        let mut changes = BTreeMap::new();
        changes.insert(
            session.address,
            ParameterSnapshotChange {
                address: session.address,
                parameter_name: meta_name.clone(),
                before: session.start_value,
                after: session.current_value,
                sample_count: session.event_count,
            },
        );
        let mut gesture_ids = BTreeSet::new();
        gesture_ids.insert(session.gesture_id);
        let tx = UndoTransaction {
            tx_id,
            label: format!("{}「{}」", session.source.label_zh(), meta_name),
            source: session.source,
            started_ms: session.start_time_ms,
            committed_ms,
            sealed: true,
            changes,
            gesture_ids,
            macro_group: None,
            total_input_events: session.event_count as u64,
        };
        self.push_undo_transaction(tx);
        Ok(GestureDispatchOutcome {
            decision: CoalesceDecision::CreatedTransaction,
            gesture_id: Some(session.gesture_id),
            tx_id: Some(tx_id),
            applied_value: session.current_value,
            auto_sealed_tx_ids: Vec::new(),
            warnings: Vec::new(),
        })
    }

    fn push_undo_transaction(&mut self, tx: UndoTransaction) {
        self.redo_stack.clear();
        self.undo_stack.push(tx);
        self.total_committed_tx_count = self.total_committed_tx_count.saturating_add(1);
        while self.undo_stack.len() > self.policy.max_undo_entries {
            self.undo_stack.remove(0);
            self.evicted_tx_count = self.evicted_tx_count.saturating_add(1);
        }
    }

    fn compute_state_checksum(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let prime: u64 = 0x0100_0000_01b3;
        for (addr, val) in &self.current_values {
            for b in addr.track_id.0.to_le_bytes() {
                hash ^= b as u64;
                hash = hash.wrapping_mul(prime);
            }
            for b in addr.plugin_id.0.to_le_bytes() {
                hash ^= b as u64;
                hash = hash.wrapping_mul(prime);
            }
            for b in addr.param_id.0.to_le_bytes() {
                hash ^= b as u64;
                hash = hash.wrapping_mul(prime);
            }
            for b in val.normalized.to_bits().to_le_bytes() {
                hash ^= b as u64;
                hash = hash.wrapping_mul(prime);
            }
        }
        for b in (self.undo_stack.len() as u64).to_le_bytes() {
            hash ^= b as u64;
            hash = hash.wrapping_mul(prime);
        }
        for b in (self.redo_stack.len() as u64).to_le_bytes() {
            hash ^= b as u64;
            hash = hash.wrapping_mul(prime);
        }
        hash
    }
}

#[cfg(test)]
mod tests;
