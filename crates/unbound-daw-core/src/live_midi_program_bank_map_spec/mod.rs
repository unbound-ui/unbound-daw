use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_DATA_BYTE: u8 = 127;
const MIN_MIDI_CHANNEL: u8 = 1;
const MAX_MIDI_CHANNEL: u8 = 16;
const MAX_SETTLE_TIME_MS: u32 = 10_000;
const MIDI_CC_BANK_SELECT_MSB: u8 = 0;
const MIDI_CC_BANK_SELECT_LSB: u8 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BankSelectMode {
    MsbAndLsb,
    MsbOnly,
    LsbOnly,
    ProgramOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiEndpointKey {
    pub port_id: String,
    pub channel: u8,
}

impl MidiEndpointKey {
    pub fn new(port_id: impl Into<String>, channel: u8) -> Self {
        Self {
            port_id: port_id.into(),
            channel,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiProgramBankAddress {
    pub port_id: String,
    pub channel: u8,
    pub bank_msb: u8,
    pub bank_lsb: u8,
    pub program: u8,
    pub mode: BankSelectMode,
}

impl MidiProgramBankAddress {
    pub fn endpoint(&self) -> MidiEndpointKey {
        MidiEndpointKey {
            port_id: self.port_id.clone(),
            channel: self.channel,
        }
    }

    pub fn hardware_key(&self) -> (String, u8, u8, u8, u8) {
        (
            self.port_id.clone(),
            self.channel,
            self.bank_msb,
            self.bank_lsb,
            self.program,
        )
    }

    pub fn validate(&self) -> Result<(), ProgramBankMapError> {
        if self.port_id.trim().is_empty() {
            return Err(ProgramBankMapError::EmptyField {
                field_name: String::from("端口标识"),
            });
        }
        if self.channel < MIN_MIDI_CHANNEL || self.channel > MAX_MIDI_CHANNEL {
            return Err(ProgramBankMapError::InvalidMidiChannel {
                channel: self.channel,
            });
        }
        if self.bank_msb > MAX_MIDI_DATA_BYTE {
            return Err(ProgramBankMapError::MidiValueOutOfRange {
                field_name: String::from("音色库高位(CC0 MSB)"),
                value: self.bank_msb,
            });
        }
        if self.bank_lsb > MAX_MIDI_DATA_BYTE {
            return Err(ProgramBankMapError::MidiValueOutOfRange {
                field_name: String::from("音色库低位(CC32 LSB)"),
                value: self.bank_lsb,
            });
        }
        if self.program > MAX_MIDI_DATA_BYTE {
            return Err(ProgramBankMapError::MidiValueOutOfRange {
                field_name: String::from("音色编号(Program Change)"),
                value: self.program,
            });
        }
        match self.mode {
            BankSelectMode::MsbAndLsb => Ok(()),
            BankSelectMode::MsbOnly => {
                if self.bank_lsb != 0 {
                    return Err(ProgramBankMapError::BankModeMismatch {
                        mode: self.mode,
                        bank_msb: self.bank_msb,
                        bank_lsb: self.bank_lsb,
                    });
                }
                Ok(())
            }
            BankSelectMode::LsbOnly => {
                if self.bank_msb != 0 {
                    return Err(ProgramBankMapError::BankModeMismatch {
                        mode: self.mode,
                        bank_msb: self.bank_msb,
                        bank_lsb: self.bank_lsb,
                    });
                }
                Ok(())
            }
            BankSelectMode::ProgramOnly => {
                if self.bank_msb != 0 || self.bank_lsb != 0 {
                    return Err(ProgramBankMapError::BankModeMismatch {
                        mode: self.mode,
                        bank_msb: self.bank_msb,
                        bank_lsb: self.bank_lsb,
                    });
                }
                Ok(())
            }
        }
    }

    pub fn build_wire_messages(&self) -> Vec<MidiWireMessage> {
        let mut messages = Vec::new();
        match self.mode {
            BankSelectMode::MsbAndLsb => {
                messages.push(MidiWireMessage::ControlChange {
                    port_id: self.port_id.clone(),
                    channel: self.channel,
                    controller: MIDI_CC_BANK_SELECT_MSB,
                    value: self.bank_msb,
                });
                messages.push(MidiWireMessage::ControlChange {
                    port_id: self.port_id.clone(),
                    channel: self.channel,
                    controller: MIDI_CC_BANK_SELECT_LSB,
                    value: self.bank_lsb,
                });
            }
            BankSelectMode::MsbOnly => {
                messages.push(MidiWireMessage::ControlChange {
                    port_id: self.port_id.clone(),
                    channel: self.channel,
                    controller: MIDI_CC_BANK_SELECT_MSB,
                    value: self.bank_msb,
                });
            }
            BankSelectMode::LsbOnly => {
                messages.push(MidiWireMessage::ControlChange {
                    port_id: self.port_id.clone(),
                    channel: self.channel,
                    controller: MIDI_CC_BANK_SELECT_LSB,
                    value: self.bank_lsb,
                });
            }
            BankSelectMode::ProgramOnly => {}
        }
        messages.push(MidiWireMessage::ProgramChange {
            port_id: self.port_id.clone(),
            channel: self.channel,
            program: self.program,
        });
        messages
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiWireMessage {
    ControlChange {
        port_id: String,
        channel: u8,
        controller: u8,
        value: u8,
    },
    ProgramChange {
        port_id: String,
        channel: u8,
        program: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetSlotSpec {
    pub slot_id: String,
    pub display_name: String,
    pub address: MidiProgramBankAddress,
    pub min_settle_ms: u32,
    pub protected: bool,
    pub tags: BTreeSet<String>,
}

impl PresetSlotSpec {
    pub fn validate(&self) -> Result<(), ProgramBankMapError> {
        if self.slot_id.trim().is_empty() {
            return Err(ProgramBankMapError::EmptyField {
                field_name: String::from("预设槽位编号"),
            });
        }
        if self.display_name.trim().is_empty() {
            return Err(ProgramBankMapError::EmptyField {
                field_name: String::from("预设显示名称"),
            });
        }
        if self.min_settle_ms > MAX_SETTLE_TIME_MS {
            return Err(ProgramBankMapError::SettleTimeExceeded {
                slot_id: self.slot_id.clone(),
                settle_ms: self.min_settle_ms,
                limit_ms: MAX_SETTLE_TIME_MS,
            });
        }
        self.address.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveChannelPreset {
    pub slot_id: String,
    pub address: MidiProgramBankAddress,
    pub applied_by_tx: String,
    pub applied_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramSwitchStep {
    pub order_index: u32,
    pub slot_id: String,
    pub allow_override_protected: bool,
    pub pre_delay_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramSwitchTransaction {
    pub transaction_id: String,
    pub cue_name: String,
    pub requested_at_ms: u64,
    pub operator: String,
    pub max_total_latency_ms: u32,
    pub steps: Vec<ProgramSwitchStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedSwitchStep {
    pub order_index: u32,
    pub slot_id: String,
    pub endpoint: MidiEndpointKey,
    pub pre_delay_ms: u32,
    pub min_settle_ms: u32,
    pub wire_messages: Vec<MidiWireMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchExecutionPlan {
    pub transaction_id: String,
    pub cue_name: String,
    pub total_estimated_ms: u32,
    pub steps: Vec<PlannedSwitchStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchSnapshot {
    pub snapshot_id: String,
    pub transaction_id: String,
    pub captured_at_ms: u64,
    pub previous_states: BTreeMap<MidiEndpointKey, Option<ActiveChannelPreset>>,
    pub rolled_back: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitReceipt {
    pub transaction_id: String,
    pub snapshot_id: String,
    pub affected_channels: usize,
    pub total_estimated_ms: u32,
    pub wire_messages: Vec<MidiWireMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackReceipt {
    pub snapshot_id: String,
    pub origin_transaction_id: String,
    pub restored_channels: usize,
    pub cleared_channels: usize,
    pub wire_messages: Vec<MidiWireMessage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditAction {
    RegisterSlot,
    LockChannel,
    UnlockChannel,
    Commit,
    Rollback,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub transaction_id: String,
    pub snapshot_id: Option<String>,
    pub action: AuditAction,
    pub affected_endpoints: BTreeSet<MidiEndpointKey>,
    pub message_count: usize,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditSummary {
    pub registered_slots: usize,
    pub active_channels: usize,
    pub locked_channels: usize,
    pub total_records: usize,
    pub commit_count: usize,
    pub rollback_count: usize,
    pub rejected_count: usize,
    pub active_snapshots: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramBankMapError {
    EmptyField {
        field_name: String,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    MidiValueOutOfRange {
        field_name: String,
        value: u8,
    },
    BankModeMismatch {
        mode: BankSelectMode,
        bank_msb: u8,
        bank_lsb: u8,
    },
    SettleTimeExceeded {
        slot_id: String,
        settle_ms: u32,
        limit_ms: u32,
    },
    DuplicateSlotId {
        slot_id: String,
    },
    DuplicateHardwareAddress {
        existing_slot_id: String,
        new_slot_id: String,
        port_id: String,
        channel: u8,
        bank_msb: u8,
        bank_lsb: u8,
        program: u8,
    },
    SlotNotFound {
        slot_id: String,
    },
    DuplicateTransactionId {
        transaction_id: String,
    },
    EmptyTransactionSteps {
        transaction_id: String,
    },
    InvalidStepOrder {
        transaction_id: String,
        required_index: u32,
        actual_index: u32,
    },
    ChannelConflictInBatch {
        transaction_id: String,
        port_id: String,
        channel: u8,
        first_slot_id: String,
        second_slot_id: String,
    },
    ChannelLocked {
        port_id: String,
        channel: u8,
        reason: String,
    },
    ProtectedSlotRequiresOverride {
        port_id: String,
        channel: u8,
        active_slot_id: String,
        target_slot_id: String,
    },
    LatencyBudgetExceeded {
        transaction_id: String,
        estimated_ms: u32,
        budget_ms: u32,
    },
    LatencyOverflow {
        transaction_id: String,
    },
    SnapshotNotFound {
        snapshot_id: String,
    },
    SnapshotAlreadyRolledBack {
        snapshot_id: String,
    },
    NoRollbackableSnapshot,
    AuditIntegrityViolation {
        reason: String,
    },
}

impl fmt::Display for ProgramBankMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field_name } => {
                write!(f, "字段「{field_name}」不能为空或仅包含空白字符")
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道号无效：{channel}，有效范围为 1 至 16")
            }
            Self::MidiValueOutOfRange { field_name, value } => {
                write!(f, "{field_name}数值越界：{value}，有效范围为 0 至 127")
            }
            Self::BankModeMismatch {
                mode,
                bank_msb,
                bank_lsb,
            } => {
                let mode_text = match mode {
                    BankSelectMode::MsbAndLsb => "双字节 CC0+CC32 模式",
                    BankSelectMode::MsbOnly => "仅高位 CC0 模式",
                    BankSelectMode::LsbOnly => "仅低位 CC32 模式",
                    BankSelectMode::ProgramOnly => "纯 Program Change 模式",
                };
                write!(
                    f,
                    "音色库选择模式与参数不匹配（{mode_text}），当前 MSB={bank_msb}、LSB={bank_lsb}"
                )
            }
            Self::SettleTimeExceeded {
                slot_id,
                settle_ms,
                limit_ms,
            } => {
                write!(
                    f,
                    "预设槽位「{slot_id}」稳定时间 {settle_ms}ms 超出允许上限 {limit_ms}ms"
                )
            }
            Self::DuplicateSlotId { slot_id } => {
                write!(f, "预设槽位编号「{slot_id}」已存在，禁止重复注册")
            }
            Self::DuplicateHardwareAddress {
                existing_slot_id,
                new_slot_id,
                port_id,
                channel,
                bank_msb,
                bank_lsb,
                program,
            } => {
                write!(
                    f,
                    "硬件地址冲突：端口「{port_id}」通道 {channel}（MSB={bank_msb}，LSB={bank_lsb}，PC={program}）已绑定至槽位「{existing_slot_id}」，无法重复绑定至「{new_slot_id}」"
                )
            }
            Self::SlotNotFound { slot_id } => {
                write!(f, "未找到指定的音色预设槽位：「{slot_id}」")
            }
            Self::DuplicateTransactionId { transaction_id } => {
                write!(f, "切换事务编号「{transaction_id}」已提交，禁止重复执行")
            }
            Self::EmptyTransactionSteps { transaction_id } => {
                write!(f, "切换事务「{transaction_id}」不包含任何切换步骤")
            }
            Self::InvalidStepOrder {
                transaction_id,
                required_index,
                actual_index,
            } => {
                write!(
                    f,
                    "切换事务「{transaction_id}」批量顺序不合法：期望步骤序号 {required_index}，实际为 {actual_index}"
                )
            }
            Self::ChannelConflictInBatch {
                transaction_id,
                port_id,
                channel,
                first_slot_id,
                second_slot_id,
            } => {
                write!(
                    f,
                    "切换事务「{transaction_id}」存在同通道冲突：端口「{port_id}」通道 {channel} 同时被槽位「{first_slot_id}」与「{second_slot_id}」占用"
                )
            }
            Self::ChannelLocked {
                port_id,
                channel,
                reason,
            } => {
                write!(
                    f,
                    "端口「{port_id}」通道 {channel} 处于演出锁定状态，禁止切换（原因：{reason}）"
                )
            }
            Self::ProtectedSlotRequiresOverride {
                port_id,
                channel,
                active_slot_id,
                target_slot_id,
            } => {
                write!(
                    f,
                    "端口「{port_id}」通道 {channel} 当前激活受保护槽位「{active_slot_id}」，切换至「{target_slot_id}」必须显式启用覆盖保护标志"
                )
            }
            Self::LatencyBudgetExceeded {
                transaction_id,
                estimated_ms,
                budget_ms,
            } => {
                write!(
                    f,
                    "切换事务「{transaction_id}」预计总耗时 {estimated_ms}ms 超出预算上限 {budget_ms}ms"
                )
            }
            Self::LatencyOverflow { transaction_id } => {
                write!(f, "切换事务「{transaction_id}」预计总耗时计算发生数值溢出")
            }
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到指定的预切换快照：「{snapshot_id}」")
            }
            Self::SnapshotAlreadyRolledBack { snapshot_id } => {
                write!(f, "预切换快照「{snapshot_id}」已完成回滚，禁止重复回滚")
            }
            Self::NoRollbackableSnapshot => {
                write!(f, "当前不存在可回滚的预切换快照")
            }
            Self::AuditIntegrityViolation { reason } => {
                write!(f, "审计日志一致性校验失败：{reason}")
            }
        }
    }
}

impl Error for ProgramBankMapError {}

#[derive(Debug, Clone, Default)]
pub struct ProgramBankMapRegistry {
    slots: BTreeMap<String, PresetSlotSpec>,
    address_index: BTreeMap<(String, u8, u8, u8, u8), String>,
    active_by_endpoint: BTreeMap<MidiEndpointKey, ActiveChannelPreset>,
    channel_locks: BTreeMap<MidiEndpointKey, String>,
    committed_transactions: BTreeSet<String>,
    snapshots: BTreeMap<String, SwitchSnapshot>,
    snapshot_history: Vec<String>,
    audit_log: Vec<AuditRecord>,
    next_snapshot_seq: u64,
    next_audit_seq: u64,
}

impl ProgramBankMapRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_slot(
        &mut self,
        slot: PresetSlotSpec,
        timestamp_ms: u64,
    ) -> Result<(), ProgramBankMapError> {
        slot.validate()?;
        if self.slots.contains_key(&slot.slot_id) {
            return Err(ProgramBankMapError::DuplicateSlotId {
                slot_id: slot.slot_id,
            });
        }
        let hw_key = slot.address.hardware_key();
        if let Some(existing_slot_id) = self.address_index.get(&hw_key) {
            return Err(ProgramBankMapError::DuplicateHardwareAddress {
                existing_slot_id: existing_slot_id.clone(),
                new_slot_id: slot.slot_id,
                port_id: slot.address.port_id,
                channel: slot.address.channel,
                bank_msb: slot.address.bank_msb,
                bank_lsb: slot.address.bank_lsb,
                program: slot.address.program,
            });
        }

        let endpoint = slot.address.endpoint();
        let slot_id = slot.slot_id.clone();
        let display_name = slot.display_name.clone();
        self.address_index.insert(hw_key, slot_id.clone());
        self.slots.insert(slot_id.clone(), slot);

        let mut affected = BTreeSet::new();
        affected.insert(endpoint);
        self.push_audit(
            timestamp_ms,
            format!("reg:{slot_id}"),
            None,
            AuditAction::RegisterSlot,
            affected,
            0,
            format!("注册音色预设槽位「{slot_id}」（{display_name}）"),
        );
        Ok(())
    }

    pub fn lock_channel(
        &mut self,
        endpoint: MidiEndpointKey,
        reason: impl Into<String>,
        timestamp_ms: u64,
    ) -> Result<(), ProgramBankMapError> {
        validate_endpoint(&endpoint)?;
        let reason_text = reason.into();
        if reason_text.trim().is_empty() {
            return Err(ProgramBankMapError::EmptyField {
                field_name: String::from("通道锁定原因"),
            });
        }
        self.channel_locks
            .insert(endpoint.clone(), reason_text.clone());

        let mut affected = BTreeSet::new();
        affected.insert(endpoint.clone());
        self.push_audit(
            timestamp_ms,
            format!("lock:{}:{}", endpoint.port_id, endpoint.channel),
            None,
            AuditAction::LockChannel,
            affected,
            0,
            format!(
                "锁定端口「{}」通道 {}，原因：{}",
                endpoint.port_id, endpoint.channel, reason_text
            ),
        );
        Ok(())
    }

    pub fn unlock_channel(
        &mut self,
        endpoint: &MidiEndpointKey,
        timestamp_ms: u64,
    ) -> Result<bool, ProgramBankMapError> {
        validate_endpoint(endpoint)?;
        let removed = self.channel_locks.remove(endpoint).is_some();
        if removed {
            let mut affected = BTreeSet::new();
            affected.insert(endpoint.clone());
            self.push_audit(
                timestamp_ms,
                format!("unlock:{}:{}", endpoint.port_id, endpoint.channel),
                None,
                AuditAction::UnlockChannel,
                affected,
                0,
                format!(
                    "解除端口「{}」通道 {} 锁定",
                    endpoint.port_id, endpoint.channel
                ),
            );
        }
        Ok(removed)
    }

    pub fn slot(&self, slot_id: &str) -> Option<&PresetSlotSpec> {
        self.slots.get(slot_id)
    }

    pub fn active_preset(&self, endpoint: &MidiEndpointKey) -> Option<&ActiveChannelPreset> {
        self.active_by_endpoint.get(endpoint)
    }

    pub fn snapshot(&self, snapshot_id: &str) -> Option<&SwitchSnapshot> {
        self.snapshots.get(snapshot_id)
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit_log
    }

    pub fn plan_transaction(
        &self,
        tx: &ProgramSwitchTransaction,
    ) -> Result<SwitchExecutionPlan, ProgramBankMapError> {
        if tx.transaction_id.trim().is_empty() {
            return Err(ProgramBankMapError::EmptyField {
                field_name: String::from("切换事务编号"),
            });
        }
        if tx.cue_name.trim().is_empty() {
            return Err(ProgramBankMapError::EmptyField {
                field_name: String::from("演出场次标识"),
            });
        }
        if tx.operator.trim().is_empty() {
            return Err(ProgramBankMapError::EmptyField {
                field_name: String::from("操作员标识"),
            });
        }
        if self.committed_transactions.contains(&tx.transaction_id) {
            return Err(ProgramBankMapError::DuplicateTransactionId {
                transaction_id: tx.transaction_id.clone(),
            });
        }
        if tx.steps.is_empty() {
            return Err(ProgramBankMapError::EmptyTransactionSteps {
                transaction_id: tx.transaction_id.clone(),
            });
        }

        let mut seen_endpoints: BTreeMap<MidiEndpointKey, String> = BTreeMap::new();
        let mut planned_steps = Vec::with_capacity(tx.steps.len());
        let mut total_estimated_ms: u32 = 0;

        for (idx, step) in tx.steps.iter().enumerate() {
            let required_index =
                u32::try_from(idx + 1).map_err(|_| ProgramBankMapError::LatencyOverflow {
                    transaction_id: tx.transaction_id.clone(),
                })?;
            if step.order_index != required_index {
                return Err(ProgramBankMapError::InvalidStepOrder {
                    transaction_id: tx.transaction_id.clone(),
                    required_index,
                    actual_index: step.order_index,
                });
            }

            let slot =
                self.slots
                    .get(&step.slot_id)
                    .ok_or_else(|| ProgramBankMapError::SlotNotFound {
                        slot_id: step.slot_id.clone(),
                    })?;
            let endpoint = slot.address.endpoint();

            if let Some(first_slot_id) = seen_endpoints.get(&endpoint) {
                return Err(ProgramBankMapError::ChannelConflictInBatch {
                    transaction_id: tx.transaction_id.clone(),
                    port_id: endpoint.port_id,
                    channel: endpoint.channel,
                    first_slot_id: first_slot_id.clone(),
                    second_slot_id: slot.slot_id.clone(),
                });
            }
            seen_endpoints.insert(endpoint.clone(), slot.slot_id.clone());

            if let Some(reason) = self.channel_locks.get(&endpoint) {
                return Err(ProgramBankMapError::ChannelLocked {
                    port_id: endpoint.port_id,
                    channel: endpoint.channel,
                    reason: reason.clone(),
                });
            }

            if let Some(active) = self.active_by_endpoint.get(&endpoint)
                && let Some(active_slot) = self.slots.get(&active.slot_id)
                && active_slot.protected
                && !step.allow_override_protected
            {
                return Err(ProgramBankMapError::ProtectedSlotRequiresOverride {
                    port_id: endpoint.port_id,
                    channel: endpoint.channel,
                    active_slot_id: active_slot.slot_id.clone(),
                    target_slot_id: slot.slot_id.clone(),
                });
            }

            let step_cost = step
                .pre_delay_ms
                .checked_add(slot.min_settle_ms)
                .ok_or_else(|| ProgramBankMapError::LatencyOverflow {
                    transaction_id: tx.transaction_id.clone(),
                })?;
            total_estimated_ms = total_estimated_ms.checked_add(step_cost).ok_or_else(|| {
                ProgramBankMapError::LatencyOverflow {
                    transaction_id: tx.transaction_id.clone(),
                }
            })?;

            planned_steps.push(PlannedSwitchStep {
                order_index: step.order_index,
                slot_id: slot.slot_id.clone(),
                endpoint,
                pre_delay_ms: step.pre_delay_ms,
                min_settle_ms: slot.min_settle_ms,
                wire_messages: slot.address.build_wire_messages(),
            });
        }

        if total_estimated_ms > tx.max_total_latency_ms {
            return Err(ProgramBankMapError::LatencyBudgetExceeded {
                transaction_id: tx.transaction_id.clone(),
                estimated_ms: total_estimated_ms,
                budget_ms: tx.max_total_latency_ms,
            });
        }

        Ok(SwitchExecutionPlan {
            transaction_id: tx.transaction_id.clone(),
            cue_name: tx.cue_name.clone(),
            total_estimated_ms,
            steps: planned_steps,
        })
    }

    pub fn commit_transaction(
        &mut self,
        tx: &ProgramSwitchTransaction,
    ) -> Result<CommitReceipt, ProgramBankMapError> {
        let plan = match self.plan_transaction(tx) {
            Ok(plan) => plan,
            Err(err) => {
                let tx_label = if tx.transaction_id.trim().is_empty() {
                    String::from("未命名事务")
                } else {
                    tx.transaction_id.clone()
                };
                self.push_audit(
                    tx.requested_at_ms,
                    tx_label,
                    None,
                    AuditAction::Rejected,
                    BTreeSet::new(),
                    0,
                    format!("事务校验被拒绝：{err}"),
                );
                return Err(err);
            }
        };

        self.next_snapshot_seq += 1;
        let snapshot_id = format!("snap-{:06}", self.next_snapshot_seq);
        let mut previous_states = BTreeMap::new();
        let mut affected_endpoints = BTreeSet::new();
        let mut wire_messages = Vec::new();

        for step in &plan.steps {
            let prev = self.active_by_endpoint.get(&step.endpoint).cloned();
            previous_states.insert(step.endpoint.clone(), prev);
            affected_endpoints.insert(step.endpoint.clone());
            wire_messages.extend(step.wire_messages.clone());
        }

        for step in &plan.steps {
            if let Some(slot) = self.slots.get(&step.slot_id) {
                self.active_by_endpoint.insert(
                    step.endpoint.clone(),
                    ActiveChannelPreset {
                        slot_id: slot.slot_id.clone(),
                        address: slot.address.clone(),
                        applied_by_tx: plan.transaction_id.clone(),
                        applied_at_ms: tx.requested_at_ms,
                    },
                );
            }
        }

        let snapshot = SwitchSnapshot {
            snapshot_id: snapshot_id.clone(),
            transaction_id: plan.transaction_id.clone(),
            captured_at_ms: tx.requested_at_ms,
            previous_states,
            rolled_back: false,
        };
        self.snapshots.insert(snapshot_id.clone(), snapshot);
        self.snapshot_history.push(snapshot_id.clone());
        self.committed_transactions
            .insert(plan.transaction_id.clone());

        let affected_channels = affected_endpoints.len();
        let message_count = wire_messages.len();
        self.push_audit(
            tx.requested_at_ms,
            plan.transaction_id.clone(),
            Some(snapshot_id.clone()),
            AuditAction::Commit,
            affected_endpoints,
            message_count,
            format!(
                "操作员「{}」提交场次「{}」切换事务，影响 {} 个通道，预计耗时 {}ms",
                tx.operator, plan.cue_name, affected_channels, plan.total_estimated_ms
            ),
        );

        Ok(CommitReceipt {
            transaction_id: plan.transaction_id,
            snapshot_id,
            affected_channels,
            total_estimated_ms: plan.total_estimated_ms,
            wire_messages,
        })
    }

    pub fn rollback_last(
        &mut self,
        timestamp_ms: u64,
        force_ignore_locks: bool,
    ) -> Result<RollbackReceipt, ProgramBankMapError> {
        let target_id = self
            .snapshot_history
            .iter()
            .rev()
            .find(|id| {
                self.snapshots
                    .get(*id)
                    .is_some_and(|snap| !snap.rolled_back)
            })
            .cloned()
            .ok_or(ProgramBankMapError::NoRollbackableSnapshot)?;
        self.rollback_by_snapshot(&target_id, timestamp_ms, force_ignore_locks)
    }

    pub fn rollback_by_snapshot(
        &mut self,
        snapshot_id: &str,
        timestamp_ms: u64,
        force_ignore_locks: bool,
    ) -> Result<RollbackReceipt, ProgramBankMapError> {
        let snapshot_clone = self
            .snapshots
            .get(snapshot_id)
            .ok_or_else(|| ProgramBankMapError::SnapshotNotFound {
                snapshot_id: String::from(snapshot_id),
            })?
            .clone();

        if snapshot_clone.rolled_back {
            return Err(ProgramBankMapError::SnapshotAlreadyRolledBack {
                snapshot_id: String::from(snapshot_id),
            });
        }

        if !force_ignore_locks {
            for endpoint in snapshot_clone.previous_states.keys() {
                if let Some(reason) = self.channel_locks.get(endpoint) {
                    return Err(ProgramBankMapError::ChannelLocked {
                        port_id: endpoint.port_id.clone(),
                        channel: endpoint.channel,
                        reason: reason.clone(),
                    });
                }
            }
        }

        let mut restored_channels = 0usize;
        let mut cleared_channels = 0usize;
        let mut wire_messages = Vec::new();
        let mut affected_endpoints = BTreeSet::new();

        for (endpoint, prev_state) in &snapshot_clone.previous_states {
            affected_endpoints.insert(endpoint.clone());
            match prev_state {
                Some(prev_preset) => {
                    wire_messages.extend(prev_preset.address.build_wire_messages());
                    self.active_by_endpoint
                        .insert(endpoint.clone(), prev_preset.clone());
                    restored_channels += 1;
                }
                None => {
                    self.active_by_endpoint.remove(endpoint);
                    cleared_channels += 1;
                }
            }
        }

        if let Some(entry) = self.snapshots.get_mut(snapshot_id) {
            entry.rolled_back = true;
        }

        let message_count = wire_messages.len();
        self.push_audit(
            timestamp_ms,
            format!("rollback:{}", snapshot_clone.transaction_id),
            Some(snapshot_clone.snapshot_id.clone()),
            AuditAction::Rollback,
            affected_endpoints,
            message_count,
            format!(
                "回滚快照「{}」（原事务「{}」）：恢复 {} 个通道，清空 {} 个初始空白通道",
                snapshot_clone.snapshot_id,
                snapshot_clone.transaction_id,
                restored_channels,
                cleared_channels
            ),
        );

        Ok(RollbackReceipt {
            snapshot_id: snapshot_clone.snapshot_id,
            origin_transaction_id: snapshot_clone.transaction_id,
            restored_channels,
            cleared_channels,
            wire_messages,
        })
    }

    pub fn audit_summary(&self) -> AuditSummary {
        let mut commit_count = 0usize;
        let mut rollback_count = 0usize;
        let mut rejected_count = 0usize;
        for record in &self.audit_log {
            match record.action {
                AuditAction::Commit => commit_count += 1,
                AuditAction::Rollback => rollback_count += 1,
                AuditAction::Rejected => rejected_count += 1,
                AuditAction::RegisterSlot
                | AuditAction::LockChannel
                | AuditAction::UnlockChannel => {}
            }
        }
        let active_snapshots = self
            .snapshots
            .values()
            .filter(|snap| !snap.rolled_back)
            .count();
        AuditSummary {
            registered_slots: self.slots.len(),
            active_channels: self.active_by_endpoint.len(),
            locked_channels: self.channel_locks.len(),
            total_records: self.audit_log.len(),
            commit_count,
            rollback_count,
            rejected_count,
            active_snapshots,
        }
    }

    pub fn verify_audit_integrity(&self) -> Result<(), ProgramBankMapError> {
        let mut next_seq = 1u64;
        let mut prev_ts = 0u64;
        let mut rolled_back_in_log: BTreeSet<String> = BTreeSet::new();

        for record in &self.audit_log {
            if record.sequence != next_seq {
                return Err(ProgramBankMapError::AuditIntegrityViolation {
                    reason: format!(
                        "审计序号不连续：期望 {}，实际为 {}",
                        next_seq, record.sequence
                    ),
                });
            }
            if record.timestamp_ms < prev_ts {
                return Err(ProgramBankMapError::AuditIntegrityViolation {
                    reason: format!(
                        "审计时间戳出现倒退：序号 {} 时间 {}ms 小于前序 {}ms",
                        record.sequence, record.timestamp_ms, prev_ts
                    ),
                });
            }
            if record.action == AuditAction::Rollback
                && let Some(snap_id) = &record.snapshot_id
            {
                if !rolled_back_in_log.insert(snap_id.clone()) {
                    return Err(ProgramBankMapError::AuditIntegrityViolation {
                        reason: format!("快照「{snap_id}」在审计日志中出现重复回滚记录"),
                    });
                }
                let Some(snap) = self.snapshots.get(snap_id) else {
                    return Err(ProgramBankMapError::AuditIntegrityViolation {
                        reason: format!("审计回滚引用的快照「{snap_id}」不存在"),
                    });
                };
                if !snap.rolled_back {
                    return Err(ProgramBankMapError::AuditIntegrityViolation {
                        reason: format!("快照「{snap_id}」状态未标记为已回滚"),
                    });
                }
            }
            next_seq += 1;
            prev_ts = record.timestamp_ms;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn push_audit(
        &mut self,
        timestamp_ms: u64,
        transaction_id: String,
        snapshot_id: Option<String>,
        action: AuditAction,
        affected_endpoints: BTreeSet<MidiEndpointKey>,
        message_count: usize,
        detail: String,
    ) {
        self.next_audit_seq += 1;
        self.audit_log.push(AuditRecord {
            sequence: self.next_audit_seq,
            timestamp_ms,
            transaction_id,
            snapshot_id,
            action,
            affected_endpoints,
            message_count,
            detail,
        });
    }
}

fn validate_endpoint(endpoint: &MidiEndpointKey) -> Result<(), ProgramBankMapError> {
    if endpoint.port_id.trim().is_empty() {
        return Err(ProgramBankMapError::EmptyField {
            field_name: String::from("端口标识"),
        });
    }
    if endpoint.channel < MIN_MIDI_CHANNEL || endpoint.channel > MAX_MIDI_CHANNEL {
        return Err(ProgramBankMapError::InvalidMidiChannel {
            channel: endpoint.channel,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
