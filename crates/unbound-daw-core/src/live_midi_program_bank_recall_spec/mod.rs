use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const CC_BANK_SELECT_MSB: u8 = 0;
const CC_BANK_SELECT_LSB: u8 = 32;
const STATUS_CONTROL_CHANGE: u8 = 0xB0;
const STATUS_PROGRAM_CHANGE: u8 = 0xC0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn try_new(channel: u8) -> Result<Self, ProgramBankRecallError> {
        if (1..=16).contains(&channel) {
            Ok(Self(channel))
        } else {
            Err(ProgramBankRecallError::InvalidMidiChannel(channel))
        }
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn zero_based(self) -> u8 {
        self.0.saturating_sub(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BankProgramAddress {
    pub bank_msb: u8,
    pub bank_lsb: u8,
    pub program: u8,
}

impl BankProgramAddress {
    pub fn try_new(
        bank_msb: u8,
        bank_lsb: u8,
        program: u8,
    ) -> Result<Self, ProgramBankRecallError> {
        let addr = Self {
            bank_msb,
            bank_lsb,
            program,
        };
        addr.validate()?;
        Ok(addr)
    }

    pub fn validate(&self) -> Result<(), ProgramBankRecallError> {
        validate_data_byte("音色库高位", self.bank_msb)?;
        validate_data_byte("音色库低位", self.bank_lsb)?;
        validate_data_byte("音色编号", self.program)?;
        Ok(())
    }

    pub fn bank_14bit(&self) -> u16 {
        (u16::from(self.bank_msb) << 7) | u16::from(self.bank_lsb)
    }

    pub fn to_full_messages(&self, channel: MidiChannel) -> [MidiControlMessage; 3] {
        [
            MidiControlMessage {
                channel,
                kind: MidiMessageKind::ControlChange,
                data1: CC_BANK_SELECT_MSB,
                data2: Some(self.bank_msb),
            },
            MidiControlMessage {
                channel,
                kind: MidiMessageKind::ControlChange,
                data1: CC_BANK_SELECT_LSB,
                data2: Some(self.bank_lsb),
            },
            MidiControlMessage {
                channel,
                kind: MidiMessageKind::ProgramChange,
                data1: self.program,
                data2: None,
            },
        ]
    }

    pub fn to_program_only_message(&self, channel: MidiChannel) -> MidiControlMessage {
        MidiControlMessage {
            channel,
            kind: MidiMessageKind::ProgramChange,
            data1: self.program,
            data2: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiMessageKind {
    ControlChange,
    ProgramChange,
}

impl MidiMessageKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ControlChange => "控制器变更",
            Self::ProgramChange => "音色切换",
        }
    }
}

impl fmt::Display for MidiMessageKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MidiControlMessage {
    pub channel: MidiChannel,
    pub kind: MidiMessageKind,
    pub data1: u8,
    pub data2: Option<u8>,
}

impl MidiControlMessage {
    pub fn status_byte(&self) -> u8 {
        match self.kind {
            MidiMessageKind::ControlChange => STATUS_CONTROL_CHANGE | self.channel.zero_based(),
            MidiMessageKind::ProgramChange => STATUS_PROGRAM_CHANGE | self.channel.zero_based(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecallTimingMode {
    Immediate,
    QuantizedBeat,
    QuantizedBar,
    SafeTailBoundary,
}

impl RecallTimingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即发送",
            Self::QuantizedBeat => "按拍量化",
            Self::QuantizedBar => "按小节量化",
            Self::SafeTailBoundary => "尾音安全边界",
        }
    }
}

impl fmt::Display for RecallTimingMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecallDispatchPolicy {
    pub timing_mode: RecallTimingMode,
    pub dedup_identical_address: bool,
    pub send_bank_select: bool,
    pub max_messages_per_tick: usize,
    pub cooldown_ms: u32,
}

impl Default for RecallDispatchPolicy {
    fn default() -> Self {
        Self {
            timing_mode: RecallTimingMode::SafeTailBoundary,
            dedup_identical_address: true,
            send_bank_select: true,
            max_messages_per_tick: 48,
            cooldown_ms: 20,
        }
    }
}

impl RecallDispatchPolicy {
    pub fn validate(&self) -> Result<(), ProgramBankRecallError> {
        if self.max_messages_per_tick == 0 {
            return Err(ProgramBankRecallError::InvalidPolicy(
                "单帧最大消息数必须大于零",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelProgramState {
    pub channel: MidiChannel,
    pub address: BankProgramAddress,
    pub patch_label: String,
    pub muted: bool,
    pub volume_cc7: u8,
    pub expression_cc11: u8,
}

impl ChannelProgramState {
    pub fn try_new(
        channel: MidiChannel,
        address: BankProgramAddress,
        patch_label: String,
        muted: bool,
        volume_cc7: u8,
        expression_cc11: u8,
    ) -> Result<Self, ProgramBankRecallError> {
        let state = Self {
            channel,
            address,
            patch_label,
            muted,
            volume_cc7,
            expression_cc11,
        };
        state.validate()?;
        Ok(state)
    }

    pub fn validate(&self) -> Result<(), ProgramBankRecallError> {
        self.address.validate()?;
        validate_data_byte("音量控制器", self.volume_cc7)?;
        validate_data_byte("表情控制器", self.expression_cc11)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramBankSnapshot {
    pub id: String,
    pub name: String,
    pub song_index: u32,
    pub cue_index: u32,
    pub channels: BTreeMap<u8, ChannelProgramState>,
    pub created_revision: u64,
}

impl ProgramBankSnapshot {
    pub fn validate(&self) -> Result<(), ProgramBankRecallError> {
        if self.id.trim().is_empty() {
            return Err(ProgramBankRecallError::EmptyIdentifier {
                field: "快照编号"
            });
        }
        if self.name.trim().is_empty() {
            return Err(ProgramBankRecallError::EmptyIdentifier {
                field: "快照名称"
            });
        }
        for (&key, state) in &self.channels {
            if key != state.channel.value() {
                return Err(ProgramBankRecallError::ChannelMismatch {
                    key,
                    actual: state.channel.value(),
                });
            }
            state.validate()?;
        }
        Ok(())
    }

    pub fn canonical_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash_str(&mut hash, &self.id);
        hash_str(&mut hash, &self.name);
        hash_u32(&mut hash, self.song_index);
        hash_u32(&mut hash, self.cue_index);
        hash_u64(&mut hash, self.created_revision);
        for (&ch, state) in &self.channels {
            hash_u8(&mut hash, ch);
            hash_u8(&mut hash, state.address.bank_msb);
            hash_u8(&mut hash, state.address.bank_lsb);
            hash_u8(&mut hash, state.address.program);
            hash_str(&mut hash, &state.patch_label);
            hash_u8(&mut hash, u8::from(state.muted));
            hash_u8(&mut hash, state.volume_cc7);
            hash_u8(&mut hash, state.expression_cc11);
        }
        hash
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapshotFieldKind {
    BankMsb,
    BankLsb,
    Program,
    PatchLabel,
    Muted,
    VolumeCc7,
    ExpressionCc11,
}

impl SnapshotFieldKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BankMsb => "音色库高位",
            Self::BankLsb => "音色库低位",
            Self::Program => "音色编号",
            Self::PatchLabel => "音色名称",
            Self::Muted => "静音状态",
            Self::VolumeCc7 => "音量控制器",
            Self::ExpressionCc11 => "表情控制器",
        }
    }
}

impl fmt::Display for SnapshotFieldKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiffEntry {
    pub channel: u8,
    pub previous: Option<BankProgramAddress>,
    pub target: Option<BankProgramAddress>,
    pub changed_fields: BTreeSet<SnapshotFieldKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecallTransitionPlan {
    pub target_snapshot_id: String,
    pub timing_mode: RecallTimingMode,
    pub messages: Vec<MidiControlMessage>,
    pub skipped_channels: BTreeSet<u8>,
    pub deferred_messages: usize,
    pub diffs: Vec<SnapshotDiffEntry>,
}

impl RecallTransitionPlan {
    pub fn plan_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash_str(&mut hash, &self.target_snapshot_id);
        hash_str(&mut hash, self.timing_mode.label_zh());
        hash_usize(&mut hash, self.deferred_messages);
        for msg in &self.messages {
            hash_u8(&mut hash, msg.status_byte());
            hash_u8(&mut hash, msg.data1);
            hash_u8(&mut hash, u8::from(msg.data2.is_some()));
            if let Some(d2) = msg.data2 {
                hash_u8(&mut hash, d2);
            }
        }
        for &ch in &self.skipped_channels {
            hash_u8(&mut hash, ch);
        }
        for diff in &self.diffs {
            hash_u8(&mut hash, diff.channel);
            for field in &diff.changed_fields {
                hash_str(&mut hash, field.label_zh());
            }
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecallAuditEntry {
    pub revision: u64,
    pub snapshot_id: String,
    pub timestamp_ms: u64,
    pub emitted_message_count: usize,
    pub skipped_channel_count: usize,
    pub was_rollback: bool,
    pub digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramBankRecallError {
    InvalidMidiChannel(u8),
    InvalidDataByte { field: &'static str, value: u8 },
    EmptyIdentifier { field: &'static str },
    DuplicateSnapshotId(String),
    SnapshotNotFound(String),
    LiveShowProtected,
    ChannelLocked(u8),
    ChannelMismatch { key: u8, actual: u8 },
    InvalidPolicy(&'static str),
    CooldownActive { remaining_ms: u64 },
    RollbackStackEmpty,
}

impl ProgramBankRecallError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidMidiChannel(ch) => {
                format!("通道编号超出有效范围（1 至 16）：{ch}")
            }
            Self::InvalidDataByte { field, value } => {
                format!("{field}超出有效范围（0 至 127）：{value}")
            }
            Self::EmptyIdentifier { field } => format!("{field}不能为空"),
            Self::DuplicateSnapshotId(id) => format!("快照编号已存在：{id}"),
            Self::SnapshotNotFound(id) => format!("未找到指定快照：{id}"),
            Self::LiveShowProtected => "演出现场保护锁已启用，禁止执行变更操作".to_string(),
            Self::ChannelLocked(ch) => format!("通道 {ch} 已锁定，禁止修改音色"),
            Self::ChannelMismatch { key, actual } => {
                format!("通道映射键 {key} 与状态通道 {actual} 不一致")
            }
            Self::InvalidPolicy(reason) => format!("召回分发策略无效：{reason}"),
            Self::CooldownActive { remaining_ms } => {
                format!("召回冷却中，剩余 {remaining_ms} 毫秒")
            }
            Self::RollbackStackEmpty => "回滚历史栈为空，无法执行回退".to_string(),
        }
    }
}

impl fmt::Display for ProgramBankRecallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ProgramBankRecallError {}

#[derive(Debug, Clone)]
pub struct LiveMidiProgramBankRecallEngine {
    policy: RecallDispatchPolicy,
    show_protected: bool,
    locked_channels: BTreeSet<u8>,
    snapshots: BTreeMap<String, ProgramBankSnapshot>,
    current_channels: BTreeMap<u8, ChannelProgramState>,
    active_snapshot_id: Option<String>,
    rollback_stack: Vec<ProgramBankSnapshot>,
    max_rollback_depth: usize,
    last_recall_timestamp_ms: Option<u64>,
    revision: u64,
    audit_log: Vec<RecallAuditEntry>,
}

impl LiveMidiProgramBankRecallEngine {
    pub fn new(
        policy: RecallDispatchPolicy,
        max_rollback_depth: usize,
    ) -> Result<Self, ProgramBankRecallError> {
        policy.validate()?;
        if max_rollback_depth == 0 {
            return Err(ProgramBankRecallError::InvalidPolicy(
                "回滚历史深度必须大于零",
            ));
        }
        Ok(Self {
            policy,
            show_protected: false,
            locked_channels: BTreeSet::new(),
            snapshots: BTreeMap::new(),
            current_channels: BTreeMap::new(),
            active_snapshot_id: None,
            rollback_stack: Vec::new(),
            max_rollback_depth,
            last_recall_timestamp_ms: None,
            revision: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> RecallDispatchPolicy {
        self.policy
    }

    pub fn update_policy(
        &mut self,
        policy: RecallDispatchPolicy,
    ) -> Result<(), ProgramBankRecallError> {
        if self.show_protected {
            return Err(ProgramBankRecallError::LiveShowProtected);
        }
        policy.validate()?;
        self.policy = policy;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_show_protected(&mut self, protected: bool) {
        self.show_protected = protected;
    }

    pub fn is_show_protected(&self) -> bool {
        self.show_protected
    }

    pub fn lock_channel(&mut self, channel: MidiChannel) {
        self.locked_channels.insert(channel.value());
    }

    pub fn unlock_channel(&mut self, channel: MidiChannel) {
        self.locked_channels.remove(&channel.value());
    }

    pub fn is_channel_locked(&self, channel: MidiChannel) -> bool {
        self.locked_channels.contains(&channel.value())
    }

    pub fn register_snapshot(
        &mut self,
        snapshot: ProgramBankSnapshot,
    ) -> Result<(), ProgramBankRecallError> {
        if self.show_protected {
            return Err(ProgramBankRecallError::LiveShowProtected);
        }
        snapshot.validate()?;
        if self.snapshots.contains_key(&snapshot.id) {
            return Err(ProgramBankRecallError::DuplicateSnapshotId(snapshot.id));
        }
        self.snapshots.insert(snapshot.id.clone(), snapshot);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_snapshot(
        &mut self,
        id: &str,
    ) -> Result<ProgramBankSnapshot, ProgramBankRecallError> {
        if self.show_protected {
            return Err(ProgramBankRecallError::LiveShowProtected);
        }
        self.snapshots
            .remove(id)
            .ok_or_else(|| ProgramBankRecallError::SnapshotNotFound(id.to_string()))
    }

    pub fn snapshot(&self, id: &str) -> Option<&ProgramBankSnapshot> {
        self.snapshots.get(id)
    }

    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    pub fn active_snapshot_id(&self) -> Option<&str> {
        self.active_snapshot_id.as_deref()
    }

    pub fn current_channel_state(&self, channel: MidiChannel) -> Option<&ChannelProgramState> {
        self.current_channels.get(&channel.value())
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn rollback_depth(&self) -> usize {
        self.rollback_stack.len()
    }

    pub fn audit_log(&self) -> &[RecallAuditEntry] {
        &self.audit_log
    }

    pub fn capture_current_snapshot(
        &mut self,
        id: String,
        name: String,
        song_index: u32,
        cue_index: u32,
    ) -> Result<ProgramBankSnapshot, ProgramBankRecallError> {
        if self.show_protected {
            return Err(ProgramBankRecallError::LiveShowProtected);
        }
        let next_rev = self.revision.saturating_add(1);
        let snap = ProgramBankSnapshot {
            id,
            name,
            song_index,
            cue_index,
            channels: self.current_channels.clone(),
            created_revision: next_rev,
        };
        snap.validate()?;
        if self.snapshots.contains_key(&snap.id) {
            return Err(ProgramBankRecallError::DuplicateSnapshotId(snap.id));
        }
        self.snapshots.insert(snap.id.clone(), snap.clone());
        self.revision = next_rev;
        Ok(snap)
    }

    pub fn diff_snapshots(
        &self,
        from_id: &str,
        to_id: &str,
    ) -> Result<Vec<SnapshotDiffEntry>, ProgramBankRecallError> {
        let from_snap = self
            .snapshots
            .get(from_id)
            .ok_or_else(|| ProgramBankRecallError::SnapshotNotFound(from_id.to_string()))?;
        let to_snap = self
            .snapshots
            .get(to_id)
            .ok_or_else(|| ProgramBankRecallError::SnapshotNotFound(to_id.to_string()))?;
        Ok(compute_channel_diff(&from_snap.channels, &to_snap.channels))
    }

    pub fn plan_recall(
        &self,
        target_id: &str,
    ) -> Result<RecallTransitionPlan, ProgramBankRecallError> {
        let target = self
            .snapshots
            .get(target_id)
            .ok_or_else(|| ProgramBankRecallError::SnapshotNotFound(target_id.to_string()))?;
        Ok(self.build_transition_plan(target))
    }

    pub fn execute_recall(
        &mut self,
        target_id: &str,
        timestamp_ms: u64,
    ) -> Result<RecallTransitionPlan, ProgramBankRecallError> {
        self.check_cooldown(timestamp_ms)?;
        let target = self
            .snapshots
            .get(target_id)
            .ok_or_else(|| ProgramBankRecallError::SnapshotNotFound(target_id.to_string()))?
            .clone();
        let plan = self.build_transition_plan(&target);
        self.push_rollback_snapshot();
        self.apply_snapshot_channels(&target);
        self.active_snapshot_id = Some(target.id.clone());
        self.last_recall_timestamp_ms = Some(timestamp_ms);
        self.revision = self.revision.saturating_add(1);
        self.record_audit(&target.id, timestamp_ms, &plan, false);
        Ok(plan)
    }

    pub fn rollback(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<RecallTransitionPlan, ProgramBankRecallError> {
        self.check_cooldown(timestamp_ms)?;
        let previous = self
            .rollback_stack
            .pop()
            .ok_or(ProgramBankRecallError::RollbackStackEmpty)?;
        let plan = self.build_transition_plan(&previous);
        self.apply_snapshot_channels(&previous);
        self.active_snapshot_id = if previous.id == "__rollback__" {
            None
        } else {
            Some(previous.id.clone())
        };
        self.last_recall_timestamp_ms = Some(timestamp_ms);
        self.revision = self.revision.saturating_add(1);
        self.record_audit(&previous.id, timestamp_ms, &plan, true);
        Ok(plan)
    }

    pub fn set_channel_state(
        &mut self,
        state: ChannelProgramState,
    ) -> Result<(), ProgramBankRecallError> {
        if self.show_protected {
            return Err(ProgramBankRecallError::LiveShowProtected);
        }
        if self.locked_channels.contains(&state.channel.value()) {
            return Err(ProgramBankRecallError::ChannelLocked(state.channel.value()));
        }
        state.validate()?;
        self.current_channels.insert(state.channel.value(), state);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn state_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash_str(&mut hash, self.policy.timing_mode.label_zh());
        hash_u8(&mut hash, u8::from(self.policy.dedup_identical_address));
        hash_u8(&mut hash, u8::from(self.policy.send_bank_select));
        hash_usize(&mut hash, self.policy.max_messages_per_tick);
        hash_u32(&mut hash, self.policy.cooldown_ms);
        hash_u8(&mut hash, u8::from(self.show_protected));
        hash_u64(&mut hash, self.revision);
        for &ch in &self.locked_channels {
            hash_u8(&mut hash, ch);
        }
        if let Some(id) = &self.active_snapshot_id {
            hash_str(&mut hash, id);
        }
        for (&ch, state) in &self.current_channels {
            hash_u8(&mut hash, ch);
            hash_u8(&mut hash, state.address.bank_msb);
            hash_u8(&mut hash, state.address.bank_lsb);
            hash_u8(&mut hash, state.address.program);
            hash_str(&mut hash, &state.patch_label);
            hash_u8(&mut hash, u8::from(state.muted));
            hash_u8(&mut hash, state.volume_cc7);
            hash_u8(&mut hash, state.expression_cc11);
        }
        hash
    }

    fn check_cooldown(&self, timestamp_ms: u64) -> Result<(), ProgramBankRecallError> {
        if self.policy.cooldown_ms == 0 {
            return Ok(());
        }
        if let Some(last_ts) = self.last_recall_timestamp_ms {
            let cooldown = u64::from(self.policy.cooldown_ms);
            let elapsed = timestamp_ms.saturating_sub(last_ts);
            if elapsed < cooldown {
                return Err(ProgramBankRecallError::CooldownActive {
                    remaining_ms: cooldown.saturating_sub(elapsed),
                });
            }
        }
        Ok(())
    }

    fn build_transition_plan(&self, target: &ProgramBankSnapshot) -> RecallTransitionPlan {
        let mut all_messages = Vec::new();
        let mut skipped_channels = BTreeSet::new();
        let diffs = compute_channel_diff(&self.current_channels, &target.channels);

        for (&ch, target_state) in &target.channels {
            if self.locked_channels.contains(&ch) {
                skipped_channels.insert(ch);
                continue;
            }
            if self.policy.dedup_identical_address
                && let Some(cur) = self.current_channels.get(&ch)
                && cur.address == target_state.address
            {
                skipped_channels.insert(ch);
                continue;
            }
            if self.policy.send_bank_select {
                all_messages.extend_from_slice(
                    &target_state.address.to_full_messages(target_state.channel),
                );
            } else {
                all_messages.push(
                    target_state
                        .address
                        .to_program_only_message(target_state.channel),
                );
            }
        }

        let limit = self.policy.max_messages_per_tick;
        let deferred_messages = all_messages.len().saturating_sub(limit);
        all_messages.truncate(limit);

        RecallTransitionPlan {
            target_snapshot_id: target.id.clone(),
            timing_mode: self.policy.timing_mode,
            messages: all_messages,
            skipped_channels,
            deferred_messages,
            diffs,
        }
    }

    fn apply_snapshot_channels(&mut self, target: &ProgramBankSnapshot) {
        for (&ch, target_state) in &target.channels {
            if self.locked_channels.contains(&ch) {
                continue;
            }
            self.current_channels.insert(ch, target_state.clone());
        }
    }

    fn push_rollback_snapshot(&mut self) {
        let id = self
            .active_snapshot_id
            .clone()
            .unwrap_or_else(|| "__rollback__".to_string());
        let snap = ProgramBankSnapshot {
            id,
            name: "回退前现场状态".to_string(),
            song_index: 0,
            cue_index: 0,
            channels: self.current_channels.clone(),
            created_revision: self.revision,
        };
        if self.rollback_stack.len() >= self.max_rollback_depth {
            self.rollback_stack.remove(0);
        }
        self.rollback_stack.push(snap);
    }

    fn record_audit(
        &mut self,
        snapshot_id: &str,
        timestamp_ms: u64,
        plan: &RecallTransitionPlan,
        was_rollback: bool,
    ) {
        let entry = RecallAuditEntry {
            revision: self.revision,
            snapshot_id: snapshot_id.to_string(),
            timestamp_ms,
            emitted_message_count: plan.messages.len(),
            skipped_channel_count: plan.skipped_channels.len(),
            was_rollback,
            digest: plan.plan_digest(),
        };
        self.audit_log.push(entry);
    }
}

fn validate_data_byte(field: &'static str, value: u8) -> Result<(), ProgramBankRecallError> {
    if value <= 127 {
        Ok(())
    } else {
        Err(ProgramBankRecallError::InvalidDataByte { field, value })
    }
}

fn compute_channel_diff(
    from: &BTreeMap<u8, ChannelProgramState>,
    to: &BTreeMap<u8, ChannelProgramState>,
) -> Vec<SnapshotDiffEntry> {
    let mut channels = BTreeSet::new();
    for &ch in from.keys() {
        channels.insert(ch);
    }
    for &ch in to.keys() {
        channels.insert(ch);
    }
    let mut diffs = Vec::new();
    for ch in channels {
        let prev = from.get(&ch);
        let next = to.get(&ch);
        let mut changed_fields = BTreeSet::new();
        match (prev, next) {
            (Some(a), Some(b)) => {
                if a.address.bank_msb != b.address.bank_msb {
                    changed_fields.insert(SnapshotFieldKind::BankMsb);
                }
                if a.address.bank_lsb != b.address.bank_lsb {
                    changed_fields.insert(SnapshotFieldKind::BankLsb);
                }
                if a.address.program != b.address.program {
                    changed_fields.insert(SnapshotFieldKind::Program);
                }
                if a.patch_label != b.patch_label {
                    changed_fields.insert(SnapshotFieldKind::PatchLabel);
                }
                if a.muted != b.muted {
                    changed_fields.insert(SnapshotFieldKind::Muted);
                }
                if a.volume_cc7 != b.volume_cc7 {
                    changed_fields.insert(SnapshotFieldKind::VolumeCc7);
                }
                if a.expression_cc11 != b.expression_cc11 {
                    changed_fields.insert(SnapshotFieldKind::ExpressionCc11);
                }
            }
            (Some(_), None) | (None, Some(_)) => {
                changed_fields.insert(SnapshotFieldKind::BankMsb);
                changed_fields.insert(SnapshotFieldKind::BankLsb);
                changed_fields.insert(SnapshotFieldKind::Program);
                changed_fields.insert(SnapshotFieldKind::PatchLabel);
                changed_fields.insert(SnapshotFieldKind::Muted);
                changed_fields.insert(SnapshotFieldKind::VolumeCc7);
                changed_fields.insert(SnapshotFieldKind::ExpressionCc11);
            }
            (None, None) => {}
        }
        if !changed_fields.is_empty() {
            diffs.push(SnapshotDiffEntry {
                channel: ch,
                previous: prev.map(|s| s.address),
                target: next.map(|s| s.address),
                changed_fields,
            });
        }
    }
    diffs
}

fn hash_u8(hash: &mut u64, value: u8) {
    *hash ^= u64::from(value);
    *hash = hash.wrapping_mul(FNV_PRIME);
}

fn hash_u32(hash: &mut u64, value: u32) {
    for b in value.to_le_bytes() {
        hash_u8(hash, b);
    }
}

fn hash_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        hash_u8(hash, b);
    }
}

fn hash_usize(hash: &mut u64, value: usize) {
    hash_u64(hash, value as u64);
}

fn hash_str(hash: &mut u64, value: &str) {
    hash_usize(hash, value.len());
    for b in value.as_bytes() {
        hash_u8(hash, *b);
    }
}

#[cfg(test)]
mod tests;
