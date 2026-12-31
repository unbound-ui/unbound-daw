use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
pub const DEFAULT_MAX_STEPS: usize = 128;
pub const HARD_MAX_STEPS: usize = 4_096;
pub const DEFAULT_MAX_LOG_ENTRIES: usize = 8_192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunnerPhase {
    Idle,
    Validating,
    Running,
    RollingBack,
    Completed,
    DryRunCompleted,
    RolledBack,
    Failed,
}

impl RunnerPhase {
    pub const fn as_label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Validating => "校验中",
            Self::Running => "执行中",
            Self::RollingBack => "回滚中",
            Self::Completed => "已完成",
            Self::DryRunCompleted => "干跑完成",
            Self::RolledBack => "已回滚",
            Self::Failed => "已失败",
        }
    }

    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::DryRunCompleted | Self::RolledBack | Self::Failed
        )
    }

    pub const fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Idle, Self::Validating)
                | (Self::Validating, Self::Running)
                | (Self::Validating, Self::DryRunCompleted)
                | (Self::Validating, Self::Failed)
                | (Self::Running, Self::Completed)
                | (Self::Running, Self::DryRunCompleted)
                | (Self::Running, Self::RollingBack)
                | (Self::Running, Self::Failed)
                | (Self::RollingBack, Self::RolledBack)
                | (Self::RollingBack, Self::Failed)
        )
    }

    const fn discriminant(self) -> u8 {
        match self {
            Self::Idle => 1,
            Self::Validating => 2,
            Self::Running => 3,
            Self::RollingBack => 4,
            Self::Completed => 5,
            Self::DryRunCompleted => 6,
            Self::RolledBack => 7,
            Self::Failed => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMode {
    Execute,
    DryRun,
}

impl RunMode {
    pub const fn as_label(self) -> &'static str {
        match self {
            Self::Execute => "实际执行",
            Self::DryRun => "干跑预演",
        }
    }

    const fn discriminant(self) -> u8 {
        match self {
            Self::Execute => 1,
            Self::DryRun => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepPhase {
    Forward,
    Rollback,
    DryRun,
}

impl StepPhase {
    pub const fn as_label(self) -> &'static str {
        match self {
            Self::Forward => "正向执行",
            Self::Rollback => "逆向回滚",
            Self::DryRun => "干跑模拟",
        }
    }

    const fn discriminant(self) -> u8 {
        match self {
            Self::Forward => 1,
            Self::Rollback => 2,
            Self::DryRun => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
    Succeeded,
    Simulated,
    Failed,
    RolledBack,
    RollbackFailed,
    Skipped,
}

impl StepOutcome {
    pub const fn as_label(self) -> &'static str {
        match self {
            Self::Succeeded => "成功",
            Self::Simulated => "已模拟",
            Self::Failed => "失败",
            Self::RolledBack => "已回滚",
            Self::RollbackFailed => "回滚失败",
            Self::Skipped => "已跳过",
        }
    }

    const fn discriminant(self) -> u8 {
        match self {
            Self::Succeeded => 1,
            Self::Simulated => 2,
            Self::Failed => 3,
            Self::RolledBack => 4,
            Self::RollbackFailed => 5,
            Self::Skipped => 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroActionKind {
    SetKey { key: String, value: String },
    RemoveKey { key: String },
    CopyKey { from_key: String, to_key: String },
    AssertEquals { key: String, required_value: String },
    AppendTag { key: String, tag: String },
    IncrementCounter { key: String, delta: i64 },
    FailInjected { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroStep {
    pub action_id: String,
    pub label: String,
    pub kind: MacroActionKind,
    pub reversible: bool,
}

impl MacroStep {
    pub fn new(
        action_id: impl Into<String>,
        label: impl Into<String>,
        kind: MacroActionKind,
        reversible: bool,
    ) -> Self {
        Self {
            action_id: action_id.into(),
            label: label.into(),
            kind,
            reversible,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunnerConfig {
    pub max_steps: usize,
    pub mode: RunMode,
    pub rollback_on_failure: bool,
    pub rollback_on_step_limit: bool,
    pub max_log_entries: usize,
}

impl Default for RunnerConfig {
    fn default() -> Self {
        Self {
            max_steps: DEFAULT_MAX_STEPS,
            mode: RunMode::Execute,
            rollback_on_failure: true,
            rollback_on_step_limit: true,
            max_log_entries: DEFAULT_MAX_LOG_ENTRIES,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroRunnerError {
    InvalidMaxSteps {
        limit: usize,
        hard_cap: usize,
    },
    InvalidMaxLogEntries {
        limit: usize,
    },
    EmptyActionId {
        step_index: usize,
    },
    EmptyActionLabel {
        step_index: usize,
    },
    EmptyKey {
        step_index: usize,
    },
    EmptyTag {
        step_index: usize,
    },
    InvalidTransition {
        from: &'static str,
        to: &'static str,
    },
    RunnerNotIdle {
        current: &'static str,
    },
    StepLimitExceeded {
        limit: usize,
        step_index: usize,
    },
    LogCapacityExceeded {
        limit: usize,
    },
    ActionFailed {
        step_index: usize,
        action_id: String,
        reason: String,
    },
    RollbackFailed {
        step_index: usize,
        action_id: String,
        reason: String,
    },
}

impl fmt::Display for MacroRunnerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMaxSteps { limit, hard_cap } => {
                write!(
                    f,
                    "步进上限配置无效：当前值 {limit}，允许范围为 1..={hard_cap}"
                )
            }
            Self::InvalidMaxLogEntries { limit } => {
                write!(f, "日志容量上限配置无效：当前值 {limit}，必须大于 0")
            }
            Self::EmptyActionId { step_index } => {
                write!(f, "第 {step_index} 步动作编号不能为空")
            }
            Self::EmptyActionLabel { step_index } => {
                write!(f, "第 {step_index} 步动作名称不能为空")
            }
            Self::EmptyKey { step_index } => {
                write!(f, "第 {step_index} 步目标键名不能为空")
            }
            Self::EmptyTag { step_index } => {
                write!(f, "第 {step_index} 步追加标签不能为空")
            }
            Self::InvalidTransition { from, to } => {
                write!(f, "非法状态机迁移：无法从「{from}」切换到「{to}」")
            }
            Self::RunnerNotIdle { current } => {
                write!(f, "执行器当前处于「{current}」状态，请先重置后再启动")
            }
            Self::StepLimitExceeded { limit, step_index } => {
                write!(
                    f,
                    "触发步进上限保护：上限为 {limit} 步，在第 {step_index} 步中止"
                )
            }
            Self::LogCapacityExceeded { limit } => {
                write!(f, "执行日志超出容量上限：{limit} 条")
            }
            Self::ActionFailed {
                step_index,
                action_id,
                reason,
            } => {
                write!(f, "第 {step_index} 步动作「{action_id}」执行失败：{reason}")
            }
            Self::RollbackFailed {
                step_index,
                action_id,
                reason,
            } => {
                write!(f, "第 {step_index} 步动作「{action_id}」回滚失败：{reason}")
            }
        }
    }
}

impl Error for MacroRunnerError {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MacroState {
    entries: BTreeMap<String, String>,
}

impl MacroState {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) -> Option<String> {
        self.entries.insert(key.into(), value.into())
    }

    pub fn remove(&mut self, key: &str) -> Option<String> {
        self.entries.remove(key)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }

    pub fn state_hash(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.entries.len() as u64);
        for (key, value) in &self.entries {
            hash = fnv1a_str(hash, key);
            hash = fnv1a_byte(hash, 0x1f);
            hash = fnv1a_str(hash, value);
            hash = fnv1a_byte(hash, 0x1e);
        }
        hash
    }

    pub fn hex_hash(&self) -> String {
        format!("{:016x}", self.state_hash())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunLogEntry {
    pub seq: usize,
    pub step_index: usize,
    pub action_id: String,
    pub label: String,
    pub phase: StepPhase,
    pub outcome: StepOutcome,
    pub state_hash_before: u64,
    pub state_hash_after: u64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSummary {
    pub final_phase: RunnerPhase,
    pub mode: RunMode,
    pub total_planned: usize,
    pub executed_steps: usize,
    pub simulated_steps: usize,
    pub skipped_steps: usize,
    pub rolled_back_steps: usize,
    pub rollback_failures: usize,
    pub failed_step_index: Option<usize>,
    pub aborted_reason: Option<String>,
    pub initial_state_hash: u64,
    pub final_state_hash: u64,
    pub log_checksum: u64,
    pub log_hex_checksum: String,
    pub entries: Vec<RunLogEntry>,
}

impl RunSummary {
    pub fn format_compact_zh(&self) -> String {
        let status = self.final_phase.as_label();
        let mode = self.mode.as_label();
        format!(
            "状态：{status} | 模式：{mode} | 计划：{}/已执行：{}/已模拟：{}/已回滚：{}/回滚失败：{}/已跳过：{} | 日志摘要：{}",
            self.total_planned,
            self.executed_steps,
            self.simulated_steps,
            self.rolled_back_steps,
            self.rollback_failures,
            self.skipped_steps,
            self.log_hex_checksum,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum UndoOp {
    NoOp,
    RestoreKey {
        key: String,
        previous: Option<String>,
    },
    NonReversible {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RollbackRecord {
    step_index: usize,
    action_id: String,
    label: String,
    undo: UndoOp,
}

#[derive(Debug, Clone)]
pub struct MacroActionRunner {
    config: RunnerConfig,
    phase: RunnerPhase,
}

impl MacroActionRunner {
    pub fn new(config: RunnerConfig) -> Result<Self, MacroRunnerError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            phase: RunnerPhase::Idle,
        })
    }

    pub const fn config(&self) -> &RunnerConfig {
        &self.config
    }

    pub const fn phase(&self) -> RunnerPhase {
        self.phase
    }

    pub fn reset(&mut self) {
        self.phase = RunnerPhase::Idle;
    }

    pub fn run(
        &mut self,
        state: &mut MacroState,
        steps: &[MacroStep],
    ) -> Result<RunSummary, MacroRunnerError> {
        if self.phase != RunnerPhase::Idle {
            return Err(MacroRunnerError::RunnerNotIdle {
                current: self.phase.as_label(),
            });
        }
        self.transition_to(RunnerPhase::Validating)?;
        if let Err(err) = validate_steps(steps) {
            let _ = self.transition_to(RunnerPhase::Failed);
            return Err(err);
        }

        let initial_state_hash = state.state_hash();
        let mut working_state = match self.config.mode {
            RunMode::Execute => None,
            RunMode::DryRun => Some(state.clone()),
        };

        let mut entries = Vec::new();
        let mut rollback_stack = Vec::new();
        let mut executed_steps = 0usize;
        let mut simulated_steps = 0usize;
        let mut skipped_steps = 0usize;
        let mut rolled_back_steps = 0usize;
        let mut rollback_failures = 0usize;
        let mut failed_step_index = None;
        let mut aborted_reason = None;
        let mut should_rollback = false;

        self.transition_to(RunnerPhase::Running)?;

        for (step_index, step) in steps.iter().enumerate() {
            let target_state = match working_state.as_mut() {
                Some(dry_state) => dry_state,
                None => &mut *state,
            };

            if step_index >= self.config.max_steps {
                let hash = target_state.state_hash();
                let reason = MacroRunnerError::StepLimitExceeded {
                    limit: self.config.max_steps,
                    step_index,
                }
                .to_string();
                push_log(
                    &mut entries,
                    self.config.max_log_entries,
                    step_index,
                    &step.action_id,
                    &step.label,
                    if self.config.mode == RunMode::DryRun {
                        StepPhase::DryRun
                    } else {
                        StepPhase::Forward
                    },
                    StepOutcome::Failed,
                    hash,
                    hash,
                    reason.clone(),
                )?;
                failed_step_index = Some(step_index);
                aborted_reason = Some(reason);
                skipped_steps = steps.len().saturating_sub(step_index + 1);
                should_rollback =
                    self.config.mode == RunMode::Execute && self.config.rollback_on_step_limit;
                break;
            }

            let before_hash = target_state.state_hash();
            match apply_action(target_state, step, step_index) {
                Ok((undo_op, detail)) => {
                    let after_hash = target_state.state_hash();
                    match self.config.mode {
                        RunMode::DryRun => {
                            simulated_steps += 1;
                            push_log(
                                &mut entries,
                                self.config.max_log_entries,
                                step_index,
                                &step.action_id,
                                &step.label,
                                StepPhase::DryRun,
                                StepOutcome::Simulated,
                                before_hash,
                                after_hash,
                                format!("干跑预演通过：{detail}"),
                            )?;
                        }
                        RunMode::Execute => {
                            executed_steps += 1;
                            rollback_stack.push(RollbackRecord {
                                step_index,
                                action_id: step.action_id.clone(),
                                label: step.label.clone(),
                                undo: undo_op,
                            });
                            push_log(
                                &mut entries,
                                self.config.max_log_entries,
                                step_index,
                                &step.action_id,
                                &step.label,
                                StepPhase::Forward,
                                StepOutcome::Succeeded,
                                before_hash,
                                after_hash,
                                detail,
                            )?;
                        }
                    }
                }
                Err(reason) => {
                    let after_hash = target_state.state_hash();
                    let err_text = MacroRunnerError::ActionFailed {
                        step_index,
                        action_id: step.action_id.clone(),
                        reason,
                    }
                    .to_string();
                    push_log(
                        &mut entries,
                        self.config.max_log_entries,
                        step_index,
                        &step.action_id,
                        &step.label,
                        if self.config.mode == RunMode::DryRun {
                            StepPhase::DryRun
                        } else {
                            StepPhase::Forward
                        },
                        StepOutcome::Failed,
                        before_hash,
                        after_hash,
                        err_text.clone(),
                    )?;
                    failed_step_index = Some(step_index);
                    aborted_reason = Some(err_text);
                    skipped_steps = steps.len().saturating_sub(step_index + 1);
                    should_rollback =
                        self.config.mode == RunMode::Execute && self.config.rollback_on_failure;
                    break;
                }
            }
        }

        if failed_step_index.is_some() {
            if should_rollback {
                self.transition_to(RunnerPhase::RollingBack)?;
                while let Some(record) = rollback_stack.pop() {
                    let before_hash = state.state_hash();
                    match apply_undo(state, &record.undo) {
                        Ok(detail) => {
                            let after_hash = state.state_hash();
                            rolled_back_steps += 1;
                            push_log(
                                &mut entries,
                                self.config.max_log_entries,
                                record.step_index,
                                &record.action_id,
                                &record.label,
                                StepPhase::Rollback,
                                StepOutcome::RolledBack,
                                before_hash,
                                after_hash,
                                detail,
                            )?;
                        }
                        Err(reason) => {
                            let after_hash = state.state_hash();
                            rollback_failures += 1;
                            let detail = MacroRunnerError::RollbackFailed {
                                step_index: record.step_index,
                                action_id: record.action_id.clone(),
                                reason,
                            }
                            .to_string();
                            push_log(
                                &mut entries,
                                self.config.max_log_entries,
                                record.step_index,
                                &record.action_id,
                                &record.label,
                                StepPhase::Rollback,
                                StepOutcome::RollbackFailed,
                                before_hash,
                                after_hash,
                                detail,
                            )?;
                        }
                    }
                }
                if rollback_failures == 0 {
                    self.transition_to(RunnerPhase::RolledBack)?;
                } else {
                    self.transition_to(RunnerPhase::Failed)?;
                }
            } else {
                self.transition_to(RunnerPhase::Failed)?;
            }
        } else {
            let next_phase = match self.config.mode {
                RunMode::Execute => RunnerPhase::Completed,
                RunMode::DryRun => RunnerPhase::DryRunCompleted,
            };
            self.transition_to(next_phase)?;
        }

        let final_state_hash = state.state_hash();
        let log_checksum = compute_log_checksum(
            self.phase,
            self.config.mode,
            steps.len(),
            initial_state_hash,
            final_state_hash,
            &entries,
        );
        let log_hex_checksum = format!("{log_checksum:016x}");

        Ok(RunSummary {
            final_phase: self.phase,
            mode: self.config.mode,
            total_planned: steps.len(),
            executed_steps,
            simulated_steps,
            skipped_steps,
            rolled_back_steps,
            rollback_failures,
            failed_step_index,
            aborted_reason,
            initial_state_hash,
            final_state_hash,
            log_checksum,
            log_hex_checksum,
            entries,
        })
    }

    fn transition_to(&mut self, next: RunnerPhase) -> Result<(), MacroRunnerError> {
        if !self.phase.can_transition_to(next) {
            return Err(MacroRunnerError::InvalidTransition {
                from: self.phase.as_label(),
                to: next.as_label(),
            });
        }
        self.phase = next;
        Ok(())
    }
}

fn validate_config(config: &RunnerConfig) -> Result<(), MacroRunnerError> {
    if config.max_steps == 0 || config.max_steps > HARD_MAX_STEPS {
        return Err(MacroRunnerError::InvalidMaxSteps {
            limit: config.max_steps,
            hard_cap: HARD_MAX_STEPS,
        });
    }
    if config.max_log_entries == 0 {
        return Err(MacroRunnerError::InvalidMaxLogEntries {
            limit: config.max_log_entries,
        });
    }
    Ok(())
}

fn validate_steps(steps: &[MacroStep]) -> Result<(), MacroRunnerError> {
    for (step_index, step) in steps.iter().enumerate() {
        if step.action_id.trim().is_empty() {
            return Err(MacroRunnerError::EmptyActionId { step_index });
        }
        if step.label.trim().is_empty() {
            return Err(MacroRunnerError::EmptyActionLabel { step_index });
        }
        match &step.kind {
            MacroActionKind::SetKey { key, .. }
            | MacroActionKind::RemoveKey { key }
            | MacroActionKind::AssertEquals { key, .. }
            | MacroActionKind::IncrementCounter { key, .. } => {
                if key.trim().is_empty() {
                    return Err(MacroRunnerError::EmptyKey { step_index });
                }
            }
            MacroActionKind::CopyKey { from_key, to_key } => {
                if from_key.trim().is_empty() || to_key.trim().is_empty() {
                    return Err(MacroRunnerError::EmptyKey { step_index });
                }
            }
            MacroActionKind::AppendTag { key, tag } => {
                if key.trim().is_empty() {
                    return Err(MacroRunnerError::EmptyKey { step_index });
                }
                if tag.trim().is_empty() {
                    return Err(MacroRunnerError::EmptyTag { step_index });
                }
            }
            MacroActionKind::FailInjected { .. } => {}
        }
    }
    Ok(())
}

fn apply_action(
    state: &mut MacroState,
    step: &MacroStep,
    _step_index: usize,
) -> Result<(UndoOp, String), String> {
    match &step.kind {
        MacroActionKind::SetKey { key, value } => {
            let previous = state.set(key.clone(), value.clone());
            let undo = if step.reversible {
                UndoOp::RestoreKey {
                    key: key.clone(),
                    previous,
                }
            } else {
                UndoOp::NonReversible {
                    reason: "该动作已标记为不可回滚".to_owned(),
                }
            };
            Ok((undo, format!("设置键「{key}」为「{value}」")))
        }
        MacroActionKind::RemoveKey { key } => {
            let previous = state.remove(key);
            let undo = if step.reversible {
                UndoOp::RestoreKey {
                    key: key.clone(),
                    previous: previous.clone(),
                }
            } else {
                UndoOp::NonReversible {
                    reason: "该动作已标记为不可回滚".to_owned(),
                }
            };
            let detail = match previous {
                Some(_) => format!("移除键「{key}」"),
                None => format!("移除键「{key}」（原不存在）"),
            };
            Ok((undo, detail))
        }
        MacroActionKind::CopyKey { from_key, to_key } => {
            let Some(copied) = state.get(from_key).map(ToOwned::to_owned) else {
                return Err(format!("源键「{from_key}」不存在"));
            };
            let previous = state.set(to_key.clone(), copied.clone());
            let undo = if step.reversible {
                UndoOp::RestoreKey {
                    key: to_key.clone(),
                    previous,
                }
            } else {
                UndoOp::NonReversible {
                    reason: "该动作已标记为不可回滚".to_owned(),
                }
            };
            Ok((
                undo,
                format!("复制键「{from_key}」到「{to_key}」（值：{copied}）"),
            ))
        }
        MacroActionKind::AssertEquals {
            key,
            required_value,
        } => match state.get(key) {
            Some(actual) if actual == required_value => Ok((
                UndoOp::NoOp,
                format!("断言键「{key}」等于「{required_value}」通过"),
            )),
            Some(actual) => Err(format!(
                "断言失败：键「{key}」要求值为「{required_value}」，实际为「{actual}」"
            )),
            None => Err(format!(
                "断言失败：键「{key}」不存在，要求值为「{required_value}」"
            )),
        },
        MacroActionKind::AppendTag { key, tag } => {
            let previous = state.get(key).map(ToOwned::to_owned);
            let next_value = match previous.as_deref() {
                None | Some("") => tag.clone(),
                Some(existing) => {
                    if existing.split(',').any(|item| item == tag) {
                        existing.to_owned()
                    } else {
                        format!("{existing},{tag}")
                    }
                }
            };
            state.set(key.clone(), next_value.clone());
            let undo = if step.reversible {
                UndoOp::RestoreKey {
                    key: key.clone(),
                    previous,
                }
            } else {
                UndoOp::NonReversible {
                    reason: "该动作已标记为不可回滚".to_owned(),
                }
            };
            Ok((undo, format!("向键「{key}」追加标签「{tag}」")))
        }
        MacroActionKind::IncrementCounter { key, delta } => {
            let previous = state.get(key).map(ToOwned::to_owned);
            let current = match previous.as_deref() {
                None => 0i64,
                Some(raw) => raw
                    .parse::<i64>()
                    .map_err(|_| format!("键「{key}」的值「{raw}」不是合法整数"))?,
            };
            let next = current
                .checked_add(*delta)
                .ok_or_else(|| format!("键「{key}」整数计数溢出"))?;
            state.set(key.clone(), next.to_string());
            let undo = if step.reversible {
                UndoOp::RestoreKey {
                    key: key.clone(),
                    previous,
                }
            } else {
                UndoOp::NonReversible {
                    reason: "该动作已标记为不可回滚".to_owned(),
                }
            };
            Ok((undo, format!("键「{key}」计数变化 {delta}，新值为 {next}")))
        }
        MacroActionKind::FailInjected { reason } => Err(if reason.trim().is_empty() {
            "触发注入失败".to_owned()
        } else {
            reason.clone()
        }),
    }
}

fn apply_undo(state: &mut MacroState, undo: &UndoOp) -> Result<String, String> {
    match undo {
        UndoOp::NoOp => Ok("无需状态还原".to_owned()),
        UndoOp::RestoreKey { key, previous } => match previous {
            Some(value) => {
                state.set(key.clone(), value.clone());
                Ok(format!("已恢复键「{key}」为「{value}」"))
            }
            None => {
                state.remove(key);
                Ok(format!("已删除新建键「{key}」"))
            }
        },
        UndoOp::NonReversible { reason } => Err(reason.clone()),
    }
}

#[allow(clippy::too_many_arguments)]
fn push_log(
    entries: &mut Vec<RunLogEntry>,
    max_log_entries: usize,
    step_index: usize,
    action_id: &str,
    label: &str,
    phase: StepPhase,
    outcome: StepOutcome,
    state_hash_before: u64,
    state_hash_after: u64,
    detail: String,
) -> Result<(), MacroRunnerError> {
    if entries.len() >= max_log_entries {
        return Err(MacroRunnerError::LogCapacityExceeded {
            limit: max_log_entries,
        });
    }
    let seq = entries.len();
    entries.push(RunLogEntry {
        seq,
        step_index,
        action_id: action_id.to_owned(),
        label: label.to_owned(),
        phase,
        outcome,
        state_hash_before,
        state_hash_after,
        detail,
    });
    Ok(())
}

fn compute_log_checksum(
    final_phase: RunnerPhase,
    mode: RunMode,
    total_planned: usize,
    initial_state_hash: u64,
    final_state_hash: u64,
    entries: &[RunLogEntry],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_byte(hash, final_phase.discriminant());
    hash = fnv1a_byte(hash, mode.discriminant());
    hash = fnv1a_u64(hash, total_planned as u64);
    hash = fnv1a_u64(hash, initial_state_hash);
    hash = fnv1a_u64(hash, final_state_hash);
    hash = fnv1a_u64(hash, entries.len() as u64);
    for entry in entries {
        hash = fnv1a_u64(hash, entry.seq as u64);
        hash = fnv1a_u64(hash, entry.step_index as u64);
        hash = fnv1a_str(hash, &entry.action_id);
        hash = fnv1a_str(hash, &entry.label);
        hash = fnv1a_byte(hash, entry.phase.discriminant());
        hash = fnv1a_byte(hash, entry.outcome.discriminant());
        hash = fnv1a_u64(hash, entry.state_hash_before);
        hash = fnv1a_u64(hash, entry.state_hash_after);
        hash = fnv1a_str(hash, &entry.detail);
    }
    hash
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV_PRIME)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash = fnv1a_byte(hash, byte);
    }
    hash
}

fn fnv1a_str(mut hash: u64, text: &str) -> u64 {
    hash = fnv1a_u64(hash, text.len() as u64);
    for byte in text.as_bytes() {
        hash = fnv1a_byte(hash, *byte);
    }
    hash
}
