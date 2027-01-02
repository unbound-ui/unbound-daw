use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_OVERDUB_LAYERS: usize = 32;
const DEFAULT_MAX_UNDO_DEPTH: usize = 32;
const DEFAULT_MAX_PENDING_COMMANDS: usize = 1;
const DEFAULT_MAX_AUDIT_ENTRIES: usize = 256;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BPM_THOUSANDTHS: u32 = 20_000;
const MAX_BPM_THOUSANDTHS: u32 = 400_000;
const MIN_BEATS_PER_BAR: u32 = 1;
const MAX_BEATS_PER_BAR: u32 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoopPhase {
    Empty,
    Armed,
    Recording,
    Playing,
    Overdubbing,
    Muted,
    Stopped,
}

impl LoopPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Empty => "空槽位",
            Self::Armed => "待录",
            Self::Recording => "首次录制",
            Self::Playing => "循环播放",
            Self::Overdubbing => "叠录中",
            Self::Muted => "静音",
            Self::Stopped => "已停止",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantizeBoundary {
    Immediate,
    Beat,
    Bar,
    MultiBar { bars: u32 },
}

impl QuantizeBoundary {
    pub fn validate(self) -> Result<(), LoopSpecError> {
        match self {
            Self::MultiBar { bars } if bars == 0 => Err(LoopSpecError::InvalidBoundary { bars }),
            _ => Ok(()),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即生效",
            Self::Beat => "拍边界",
            Self::Bar => "小节边界",
            Self::MultiBar { .. } => "多小节边界",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoopCommand {
    Arm,
    Record,
    Play,
    Overdub,
    Mute,
    Stop,
    Undo,
    Redo,
    Clear,
    CancelPending,
}

impl LoopCommand {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Arm => "待录切换",
            Self::Record => "开始录制",
            Self::Play => "播放",
            Self::Overdub => "叠录",
            Self::Mute => "静音",
            Self::Stop => "停止",
            Self::Undo => "撤销叠录",
            Self::Redo => "重做叠录",
            Self::Clear => "清空槽位",
            Self::CancelPending => "取消排队",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarClockPosition {
    pub bar: u64,
    pub beat_in_bar: u32,
    pub frame_in_beat: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportSpec {
    pub sample_rate_hz: u32,
    pub bpm_thousandths: u32,
    pub beats_per_bar: u32,
    pub frames_per_beat: u64,
    pub frames_per_bar: u64,
    pub max_overdub_layers: usize,
    pub max_undo_depth: usize,
    pub max_pending_commands: usize,
}

impl TransportSpec {
    pub fn new(
        sample_rate_hz: u32,
        bpm_thousandths: u32,
        beats_per_bar: u32,
    ) -> Result<Self, LoopSpecError> {
        Self::with_limits(
            sample_rate_hz,
            bpm_thousandths,
            beats_per_bar,
            DEFAULT_MAX_OVERDUB_LAYERS,
            DEFAULT_MAX_UNDO_DEPTH,
            DEFAULT_MAX_PENDING_COMMANDS,
        )
    }

    pub fn with_limits(
        sample_rate_hz: u32,
        bpm_thousandths: u32,
        beats_per_bar: u32,
        max_overdub_layers: usize,
        max_undo_depth: usize,
        max_pending_commands: usize,
    ) -> Result<Self, LoopSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(LoopSpecError::InvalidConfig(format!(
                "采样率超出允许范围：{sample_rate_hz} Hz"
            )));
        }
        if !(MIN_BPM_THOUSANDTHS..=MAX_BPM_THOUSANDTHS).contains(&bpm_thousandths) {
            return Err(LoopSpecError::InvalidConfig(format!(
                "速度超出允许范围：{bpm_thousandths} mBPM"
            )));
        }
        if !(MIN_BEATS_PER_BAR..=MAX_BEATS_PER_BAR).contains(&beats_per_bar) {
            return Err(LoopSpecError::InvalidConfig(format!(
                "每小节拍数超出允许范围：{beats_per_bar}"
            )));
        }
        if max_overdub_layers == 0 {
            return Err(LoopSpecError::InvalidConfig(
                "叠录层上限必须大于零".to_string(),
            ));
        }
        if max_undo_depth == 0 {
            return Err(LoopSpecError::InvalidConfig(
                "撤销深度上限必须大于零".to_string(),
            ));
        }
        if max_pending_commands == 0 {
            return Err(LoopSpecError::InvalidConfig(
                "排队指令上限必须大于零".to_string(),
            ));
        }

        let numerator = u128::from(sample_rate_hz)
            .checked_mul(60_000_u128)
            .ok_or_else(|| LoopSpecError::ArithmeticOverflow("计算每拍采样帧数溢出".to_string()))?;
        let raw_fpb = numerator / u128::from(bpm_thousandths);
        let frames_per_beat = u64::try_from(raw_fpb.max(1)).map_err(|_| {
            LoopSpecError::ArithmeticOverflow("每拍采样帧数超出 64 位整数范围".to_string())
        })?;
        let frames_per_bar = frames_per_beat
            .checked_mul(u64::from(beats_per_bar))
            .ok_or_else(|| {
                LoopSpecError::ArithmeticOverflow("计算每小节采样帧数溢出".to_string())
            })?;

        Ok(Self {
            sample_rate_hz,
            bpm_thousandths,
            beats_per_bar,
            frames_per_beat,
            frames_per_bar,
            max_overdub_layers,
            max_undo_depth,
            max_pending_commands,
        })
    }

    pub fn position_at_frame(&self, frame: u64) -> BarClockPosition {
        let bar = frame / self.frames_per_bar;
        let in_bar = frame % self.frames_per_bar;
        let beat_in_bar = (in_bar / self.frames_per_beat) as u32;
        let frame_in_beat = in_bar % self.frames_per_beat;
        BarClockPosition {
            bar,
            beat_in_bar,
            frame_in_beat,
        }
    }

    pub fn next_boundary_frame(
        &self,
        current_frame: u64,
        boundary: QuantizeBoundary,
    ) -> Result<u64, LoopSpecError> {
        boundary.validate()?;
        match boundary {
            QuantizeBoundary::Immediate => Ok(current_frame),
            QuantizeBoundary::Beat => Self::ceil_to_unit(current_frame, self.frames_per_beat),
            QuantizeBoundary::Bar => Self::ceil_to_unit(current_frame, self.frames_per_bar),
            QuantizeBoundary::MultiBar { bars } => {
                let unit = self
                    .frames_per_bar
                    .checked_mul(u64::from(bars))
                    .ok_or_else(|| {
                        LoopSpecError::ArithmeticOverflow("多小节量化步长溢出".to_string())
                    })?;
                Self::ceil_to_unit(current_frame, unit)
            }
        }
    }

    fn ceil_to_unit(frame: u64, unit: u64) -> Result<u64, LoopSpecError> {
        if unit == 0 {
            return Err(LoopSpecError::InvalidConfig("量化步长不能为零".to_string()));
        }
        let rem = frame % unit;
        if rem == 0 {
            return Ok(frame);
        }
        frame
            .checked_add(unit - rem)
            .ok_or_else(|| LoopSpecError::ArithmeticOverflow("量化目标帧号溢出".to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverdubLayer {
    pub layer_id: u64,
    pub recorded_from_frame: u64,
    pub recorded_to_frame: u64,
    pub bar_span: u32,
    pub sample_count: u64,
    pub checksum: u64,
    pub is_base_take: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTransition {
    pub seq: u64,
    pub slot_id: String,
    pub command: LoopCommand,
    pub requested_frame: u64,
    pub target_frame: u64,
    pub boundary: QuantizeBoundary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionOutcome {
    AppliedImmediate {
        slot_id: String,
        from: LoopPhase,
        to: LoopPhase,
        frame: u64,
    },
    Scheduled {
        transition: PendingTransition,
    },
    AppliedQuantized {
        seq: u64,
        slot_id: String,
        command: LoopCommand,
        from: LoopPhase,
        to: LoopPhase,
        frame: u64,
    },
    UndoApplied {
        slot_id: String,
        removed_layer_id: u64,
        remaining_layers: usize,
        frame: u64,
    },
    RedoApplied {
        slot_id: String,
        restored_layer_id: u64,
        total_layers: usize,
        frame: u64,
    },
    PendingCancelled {
        slot_id: String,
        cancelled_count: usize,
        frame: u64,
    },
    Cleared {
        slot_id: String,
        removed_layers: usize,
        frame: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub seq: u64,
    pub frame: u64,
    pub slot_id: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopSlotSnapshot {
    pub slot_id: String,
    pub phase: LoopPhase,
    pub active_layers: usize,
    pub redo_layers: usize,
    pub pending_count: usize,
    pub loop_bars: u32,
    pub base_length_frames: u64,
    pub last_layer_id: Option<u64>,
    pub quantize_boundary: QuantizeBoundary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopSpecError {
    InvalidConfig(String),
    SlotNotFound(String),
    SlotAlreadyExists(String),
    InvalidTransition {
        slot_id: String,
        phase: LoopPhase,
        command: LoopCommand,
    },
    NothingToUndo(String),
    NothingToRedo(String),
    OverdubLimitReached {
        slot_id: String,
        limit: usize,
    },
    PendingQueueFull {
        slot_id: String,
        limit: usize,
    },
    TimeRegression {
        current: u64,
        previous: u64,
    },
    InvalidBoundary {
        bars: u32,
    },
    EmptyLoopDuration {
        slot_id: String,
    },
    ArithmeticOverflow(String),
}

impl fmt::Display for LoopSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "配置无效：{msg}"),
            Self::SlotNotFound(slot_id) => write!(f, "未找到循环槽位：{slot_id}"),
            Self::SlotAlreadyExists(slot_id) => write!(f, "循环槽位已存在：{slot_id}"),
            Self::InvalidTransition {
                slot_id,
                phase,
                command,
            } => write!(
                f,
                "槽位 {slot_id} 在状态「{}」下不允许执行指令「{}」",
                phase.label_zh(),
                command.label_zh()
            ),
            Self::NothingToUndo(slot_id) => write!(f, "槽位 {slot_id} 没有可撤销的叠录层"),
            Self::NothingToRedo(slot_id) => write!(f, "槽位 {slot_id} 没有可重做的叠录层"),
            Self::OverdubLimitReached { slot_id, limit } => {
                write!(f, "槽位 {slot_id} 叠录层已达上限：{limit}")
            }
            Self::PendingQueueFull { slot_id, limit } => {
                write!(f, "槽位 {slot_id} 排队切换指令已达上限：{limit}")
            }
            Self::TimeRegression { current, previous } => {
                write!(
                    f,
                    "时间推进回退：当前目标 {current} 小于已推进帧号 {previous}"
                )
            }
            Self::InvalidBoundary { bars } => {
                write!(f, "多小节量化边界无效，小节数必须大于零，实际为 {bars}")
            }
            Self::EmptyLoopDuration { slot_id } => {
                write!(f, "槽位 {slot_id} 录制或叠录时长为空")
            }
            Self::ArithmeticOverflow(msg) => write!(f, "数值计算溢出：{msg}"),
        }
    }
}

impl Error for LoopSpecError {}

#[derive(Debug, Clone)]
struct LoopSlotState {
    slot_id: String,
    phase: LoopPhase,
    quantize_boundary: QuantizeBoundary,
    base_length_frames: u64,
    loop_bars: u32,
    active_layers: Vec<OverdubLayer>,
    redo_stack: Vec<OverdubLayer>,
    pending_queue: Vec<PendingTransition>,
    active_take_start: Option<u64>,
}

impl LoopSlotState {
    fn snapshot(&self) -> LoopSlotSnapshot {
        LoopSlotSnapshot {
            slot_id: self.slot_id.clone(),
            phase: self.phase,
            active_layers: self.active_layers.len(),
            redo_layers: self.redo_stack.len(),
            pending_count: self.pending_queue.len(),
            loop_bars: self.loop_bars,
            base_length_frames: self.base_length_frames,
            last_layer_id: self.active_layers.last().map(|layer| layer.layer_id),
            quantize_boundary: self.quantize_boundary,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LiveLoopSpecEngine {
    transport: TransportSpec,
    slots: BTreeMap<String, LoopSlotState>,
    groups: BTreeMap<String, BTreeSet<String>>,
    audit_log: Vec<AuditEntry>,
    max_audit_entries: usize,
    current_frame: u64,
    next_seq: u64,
    next_layer_id: u64,
}

impl LiveLoopSpecEngine {
    pub fn new(transport: TransportSpec) -> Self {
        Self {
            transport,
            slots: BTreeMap::new(),
            groups: BTreeMap::new(),
            audit_log: Vec::new(),
            max_audit_entries: DEFAULT_MAX_AUDIT_ENTRIES,
            current_frame: 0,
            next_seq: 1,
            next_layer_id: 1,
        }
    }

    pub fn transport(&self) -> &TransportSpec {
        &self.transport
    }

    pub fn current_frame(&self) -> u64 {
        self.current_frame
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn register_slot(
        &mut self,
        slot_id: &str,
        default_boundary: QuantizeBoundary,
    ) -> Result<(), LoopSpecError> {
        let trimmed = slot_id.trim();
        if trimmed.is_empty() {
            return Err(LoopSpecError::InvalidConfig("槽位标识不能为空".to_string()));
        }
        default_boundary.validate()?;
        if self.slots.contains_key(trimmed) {
            return Err(LoopSpecError::SlotAlreadyExists(trimmed.to_string()));
        }
        self.slots.insert(
            trimmed.to_string(),
            LoopSlotState {
                slot_id: trimmed.to_string(),
                phase: LoopPhase::Empty,
                quantize_boundary: default_boundary,
                base_length_frames: 0,
                loop_bars: 0,
                active_layers: Vec::new(),
                redo_stack: Vec::new(),
                pending_queue: Vec::new(),
                active_take_start: None,
            },
        );
        self.push_audit(trimmed, "注册循环槽位".to_string());
        Ok(())
    }

    pub fn remove_slot(&mut self, slot_id: &str) -> Result<LoopSlotSnapshot, LoopSpecError> {
        let removed = self
            .slots
            .remove(slot_id)
            .ok_or_else(|| LoopSpecError::SlotNotFound(slot_id.to_string()))?;
        for members in self.groups.values_mut() {
            members.remove(slot_id);
        }
        self.push_audit(slot_id, "移除循环槽位".to_string());
        Ok(removed.snapshot())
    }

    pub fn set_slot_boundary(
        &mut self,
        slot_id: &str,
        boundary: QuantizeBoundary,
    ) -> Result<(), LoopSpecError> {
        boundary.validate()?;
        let slot = self
            .slots
            .get_mut(slot_id)
            .ok_or_else(|| LoopSpecError::SlotNotFound(slot_id.to_string()))?;
        slot.quantize_boundary = boundary;
        self.push_audit(slot_id, format!("更新量化边界为{}", boundary.label_zh()));
        Ok(())
    }

    pub fn assign_group(&mut self, group_id: &str, slot_id: &str) -> Result<(), LoopSpecError> {
        let trimmed_group = group_id.trim();
        if trimmed_group.is_empty() {
            return Err(LoopSpecError::InvalidConfig("编组标识不能为空".to_string()));
        }
        if !self.slots.contains_key(slot_id) {
            return Err(LoopSpecError::SlotNotFound(slot_id.to_string()));
        }
        self.groups
            .entry(trimmed_group.to_string())
            .or_default()
            .insert(slot_id.to_string());
        self.push_audit(slot_id, format!("加入编组 {trimmed_group}"));
        Ok(())
    }

    pub fn group_members(&self, group_id: &str) -> Option<&BTreeSet<String>> {
        self.groups.get(group_id)
    }

    pub fn slot_snapshot(&self, slot_id: &str) -> Result<LoopSlotSnapshot, LoopSpecError> {
        self.slots
            .get(slot_id)
            .map(LoopSlotState::snapshot)
            .ok_or_else(|| LoopSpecError::SlotNotFound(slot_id.to_string()))
    }

    pub fn all_snapshots(&self) -> Vec<LoopSlotSnapshot> {
        self.slots.values().map(LoopSlotState::snapshot).collect()
    }

    pub fn is_transition_allowed(phase: LoopPhase, command: LoopCommand) -> bool {
        match (phase, command) {
            (_, LoopCommand::CancelPending) => true,
            (LoopPhase::Empty, LoopCommand::Arm) => true,
            (LoopPhase::Empty, LoopCommand::Record) => true,
            (LoopPhase::Empty, LoopCommand::Clear) => true,
            (LoopPhase::Armed, LoopCommand::Record) => true,
            (LoopPhase::Armed, LoopCommand::Stop) => true,
            (LoopPhase::Armed, LoopCommand::Clear) => true,
            (LoopPhase::Recording, LoopCommand::Play) => true,
            (LoopPhase::Recording, LoopCommand::Overdub) => true,
            (LoopPhase::Recording, LoopCommand::Stop) => true,
            (LoopPhase::Recording, LoopCommand::Clear) => true,
            (LoopPhase::Playing, LoopCommand::Overdub) => true,
            (LoopPhase::Playing, LoopCommand::Mute) => true,
            (LoopPhase::Playing, LoopCommand::Stop) => true,
            (LoopPhase::Playing, LoopCommand::Undo) => true,
            (LoopPhase::Playing, LoopCommand::Redo) => true,
            (LoopPhase::Playing, LoopCommand::Clear) => true,
            (LoopPhase::Overdubbing, LoopCommand::Play) => true,
            (LoopPhase::Overdubbing, LoopCommand::Mute) => true,
            (LoopPhase::Overdubbing, LoopCommand::Stop) => true,
            (LoopPhase::Overdubbing, LoopCommand::Undo) => true,
            (LoopPhase::Overdubbing, LoopCommand::Clear) => true,
            (LoopPhase::Muted, LoopCommand::Play) => true,
            (LoopPhase::Muted, LoopCommand::Overdub) => true,
            (LoopPhase::Muted, LoopCommand::Stop) => true,
            (LoopPhase::Muted, LoopCommand::Undo) => true,
            (LoopPhase::Muted, LoopCommand::Redo) => true,
            (LoopPhase::Muted, LoopCommand::Clear) => true,
            (LoopPhase::Stopped, LoopCommand::Arm) => true,
            (LoopPhase::Stopped, LoopCommand::Record) => true,
            (LoopPhase::Stopped, LoopCommand::Play) => true,
            (LoopPhase::Stopped, LoopCommand::Overdub) => true,
            (LoopPhase::Stopped, LoopCommand::Undo) => true,
            (LoopPhase::Stopped, LoopCommand::Redo) => true,
            (LoopPhase::Stopped, LoopCommand::Clear) => true,
            _ => false,
        }
    }

    pub fn submit_command(
        &mut self,
        slot_id: &str,
        command: LoopCommand,
        override_boundary: Option<QuantizeBoundary>,
    ) -> Result<TransitionOutcome, LoopSpecError> {
        let (phase, default_boundary, pending_len) = {
            let slot = self
                .slots
                .get(slot_id)
                .ok_or_else(|| LoopSpecError::SlotNotFound(slot_id.to_string()))?;
            (slot.phase, slot.quantize_boundary, slot.pending_queue.len())
        };

        if !Self::is_transition_allowed(phase, command) {
            return Err(LoopSpecError::InvalidTransition {
                slot_id: slot_id.to_string(),
                phase,
                command,
            });
        }

        if command == LoopCommand::CancelPending {
            let cancelled_count = {
                let slot = self
                    .slots
                    .get_mut(slot_id)
                    .ok_or_else(|| LoopSpecError::SlotNotFound(slot_id.to_string()))?;
                let count = slot.pending_queue.len();
                slot.pending_queue.clear();
                count
            };
            let frame = self.current_frame;
            self.push_audit(slot_id, format!("取消排队指令 {cancelled_count} 条"));
            return Ok(TransitionOutcome::PendingCancelled {
                slot_id: slot_id.to_string(),
                cancelled_count,
                frame,
            });
        }

        if command == LoopCommand::Undo {
            return self.undo(slot_id);
        }
        if command == LoopCommand::Redo {
            return self.redo(slot_id);
        }

        let boundary = override_boundary.unwrap_or(default_boundary);
        let target_frame = self
            .transport
            .next_boundary_frame(self.current_frame, boundary)?;

        if target_frame == self.current_frame {
            return self.apply_phase_command(slot_id, command, target_frame, None);
        }

        if pending_len >= self.transport.max_pending_commands {
            return Err(LoopSpecError::PendingQueueFull {
                slot_id: slot_id.to_string(),
                limit: self.transport.max_pending_commands,
            });
        }

        let seq = self.alloc_seq();
        let transition = PendingTransition {
            seq,
            slot_id: slot_id.to_string(),
            command,
            requested_frame: self.current_frame,
            target_frame,
            boundary,
        };
        let slot = self
            .slots
            .get_mut(slot_id)
            .ok_or_else(|| LoopSpecError::SlotNotFound(slot_id.to_string()))?;
        slot.pending_queue.push(transition.clone());
        slot.pending_queue
            .sort_by_key(|item| (item.target_frame, item.seq));
        self.push_audit(
            slot_id,
            format!(
                "排队指令「{}」至帧 {target_frame}（{}）",
                command.label_zh(),
                boundary.label_zh()
            ),
        );
        Ok(TransitionOutcome::Scheduled { transition })
    }

    pub fn advance_to_frame(
        &mut self,
        target_frame: u64,
    ) -> Result<Vec<TransitionOutcome>, LoopSpecError> {
        if target_frame < self.current_frame {
            return Err(LoopSpecError::TimeRegression {
                current: target_frame,
                previous: self.current_frame,
            });
        }

        let mut due_items: Vec<PendingTransition> = Vec::new();
        for slot in self.slots.values_mut() {
            let mut remaining = Vec::new();
            for item in slot.pending_queue.drain(..) {
                if item.target_frame <= target_frame {
                    due_items.push(item);
                } else {
                    remaining.push(item);
                }
            }
            slot.pending_queue = remaining;
        }
        due_items.sort_by_key(|item| (item.target_frame, item.seq));

        let mut outcomes = Vec::with_capacity(due_items.len());
        for item in due_items {
            self.current_frame = item.target_frame;
            let outcome = self.apply_phase_command(
                &item.slot_id,
                item.command,
                item.target_frame,
                Some(item.seq),
            )?;
            outcomes.push(outcome);
        }
        self.current_frame = target_frame;
        Ok(outcomes)
    }

    pub fn commit_overdub_layer(
        &mut self,
        slot_id: &str,
        start_frame: u64,
        end_frame: u64,
        sample_count: u64,
        checksum: u64,
        label: &str,
    ) -> Result<OverdubLayer, LoopSpecError> {
        if end_frame <= start_frame || sample_count == 0 {
            return Err(LoopSpecError::EmptyLoopDuration {
                slot_id: slot_id.to_string(),
            });
        }
        let duration = end_frame - start_frame;
        let frames_per_bar = self.transport.frames_per_bar;
        let bar_span_u64 = duration.div_ceil(frames_per_bar).max(1);
        let bar_span = u32::try_from(bar_span_u64)
            .map_err(|_| LoopSpecError::ArithmeticOverflow("小节跨度超出 32 位范围".to_string()))?;

        let (active_len, is_base_take) = {
            let slot = self
                .slots
                .get(slot_id)
                .ok_or_else(|| LoopSpecError::SlotNotFound(slot_id.to_string()))?;
            (slot.active_layers.len(), slot.active_layers.is_empty())
        };
        if active_len >= self.transport.max_overdub_layers {
            return Err(LoopSpecError::OverdubLimitReached {
                slot_id: slot_id.to_string(),
                limit: self.transport.max_overdub_layers,
            });
        }

        let layer_id = self.alloc_layer_id();
        let layer = OverdubLayer {
            layer_id,
            recorded_from_frame: start_frame,
            recorded_to_frame: end_frame,
            bar_span,
            sample_count,
            checksum,
            is_base_take,
            label: if label.trim().is_empty() {
                format!("叠录层-{layer_id}")
            } else {
                label.trim().to_string()
            },
        };

        let slot = self
            .slots
            .get_mut(slot_id)
            .ok_or_else(|| LoopSpecError::SlotNotFound(slot_id.to_string()))?;
        if is_base_take {
            slot.base_length_frames = duration;
            slot.loop_bars = bar_span;
        }
        slot.active_layers.push(layer.clone());
        slot.redo_stack.clear();
        if slot.active_layers.len() > self.transport.max_undo_depth && slot.active_layers.len() > 1
        {
            slot.active_layers.remove(1);
        }
        self.push_audit(
            slot_id,
            format!("提交叠录层 #{layer_id}（{bar_span} 小节）"),
        );
        Ok(layer)
    }

    pub fn undo(&mut self, slot_id: &str) -> Result<TransitionOutcome, LoopSpecError> {
        let (removed_layer_id, remaining_layers) = {
            let slot = self
                .slots
                .get_mut(slot_id)
                .ok_or_else(|| LoopSpecError::SlotNotFound(slot_id.to_string()))?;
            let removed = slot
                .active_layers
                .pop()
                .ok_or_else(|| LoopSpecError::NothingToUndo(slot_id.to_string()))?;
            let removed_id = removed.layer_id;
            slot.redo_stack.push(removed);
            if slot.redo_stack.len() > self.transport.max_undo_depth {
                slot.redo_stack.remove(0);
            }
            if slot.active_layers.is_empty() {
                slot.base_length_frames = 0;
                slot.loop_bars = 0;
                slot.phase = LoopPhase::Empty;
                slot.active_take_start = None;
            }
            (removed_id, slot.active_layers.len())
        };
        let frame = self.current_frame;
        self.push_audit(
            slot_id,
            format!("撤销叠录层 #{removed_layer_id}，剩余 {remaining_layers} 层"),
        );
        Ok(TransitionOutcome::UndoApplied {
            slot_id: slot_id.to_string(),
            removed_layer_id,
            remaining_layers,
            frame,
        })
    }

    pub fn redo(&mut self, slot_id: &str) -> Result<TransitionOutcome, LoopSpecError> {
        let (restored_layer_id, total_layers) = {
            let slot = self
                .slots
                .get_mut(slot_id)
                .ok_or_else(|| LoopSpecError::SlotNotFound(slot_id.to_string()))?;
            let restored = slot
                .redo_stack
                .pop()
                .ok_or_else(|| LoopSpecError::NothingToRedo(slot_id.to_string()))?;
            let restored_id = restored.layer_id;
            if slot.active_layers.is_empty() {
                slot.base_length_frames = restored
                    .recorded_to_frame
                    .saturating_sub(restored.recorded_from_frame);
                slot.loop_bars = restored.bar_span;
                if slot.phase == LoopPhase::Empty {
                    slot.phase = LoopPhase::Playing;
                }
            }
            slot.active_layers.push(restored);
            (restored_id, slot.active_layers.len())
        };
        let frame = self.current_frame;
        self.push_audit(
            slot_id,
            format!("重做叠录层 #{restored_layer_id}，当前共 {total_layers} 层"),
        );
        Ok(TransitionOutcome::RedoApplied {
            slot_id: slot_id.to_string(),
            restored_layer_id,
            total_layers,
            frame,
        })
    }

    pub fn encode_snapshot_summary(&self) -> String {
        let mut lines = Vec::with_capacity(self.slots.len() + 1);
        lines.push(format!(
            "frame={};sr={};bpm_m={};bpb={};slots={}",
            self.current_frame,
            self.transport.sample_rate_hz,
            self.transport.bpm_thousandths,
            self.transport.beats_per_bar,
            self.slots.len()
        ));
        for slot in self.slots.values() {
            lines.push(format!(
                "slot={};phase={};layers={};redo={};pending={};bars={}",
                slot.slot_id,
                slot.phase.label_zh(),
                slot.active_layers.len(),
                slot.redo_stack.len(),
                slot.pending_queue.len(),
                slot.loop_bars
            ));
        }
        lines.join("\n")
    }

    fn apply_phase_command(
        &mut self,
        slot_id: &str,
        command: LoopCommand,
        frame: u64,
        quantized_seq: Option<u64>,
    ) -> Result<TransitionOutcome, LoopSpecError> {
        let (from, to, cleared_layers, finalize_take) = {
            let slot = self
                .slots
                .get_mut(slot_id)
                .ok_or_else(|| LoopSpecError::SlotNotFound(slot_id.to_string()))?;
            let from = slot.phase;
            if !Self::is_transition_allowed(from, command) {
                return Err(LoopSpecError::InvalidTransition {
                    slot_id: slot_id.to_string(),
                    phase: from,
                    command,
                });
            }

            if command == LoopCommand::Clear {
                let removed = slot.active_layers.len();
                slot.active_layers.clear();
                slot.redo_stack.clear();
                slot.pending_queue.clear();
                slot.base_length_frames = 0;
                slot.loop_bars = 0;
                slot.active_take_start = None;
                slot.phase = LoopPhase::Empty;
                (from, LoopPhase::Empty, Some(removed), None)
            } else {
                let previous_take_start = slot.active_take_start.take();
                let next_phase = match command {
                    LoopCommand::Arm => LoopPhase::Armed,
                    LoopCommand::Record => {
                        slot.active_take_start = Some(frame);
                        LoopPhase::Recording
                    }
                    LoopCommand::Play => LoopPhase::Playing,
                    LoopCommand::Overdub => {
                        slot.active_take_start = Some(frame);
                        LoopPhase::Overdubbing
                    }
                    LoopCommand::Mute => LoopPhase::Muted,
                    LoopCommand::Stop => LoopPhase::Stopped,
                    LoopCommand::Undo
                    | LoopCommand::Redo
                    | LoopCommand::Clear
                    | LoopCommand::CancelPending => from,
                };
                let finalized = if matches!(from, LoopPhase::Recording | LoopPhase::Overdubbing)
                    && matches!(
                        next_phase,
                        LoopPhase::Playing | LoopPhase::Overdubbing | LoopPhase::Stopped
                    ) {
                    previous_take_start
                } else {
                    None
                };
                slot.phase = next_phase;
                (from, next_phase, None, finalized)
            }
        };

        if let Some(removed_layers) = cleared_layers {
            self.push_audit(slot_id, format!("清空槽位，移除 {removed_layers} 层"));
            return Ok(TransitionOutcome::Cleared {
                slot_id: slot_id.to_string(),
                removed_layers,
                frame,
            });
        }

        if let Some(start_frame) = finalize_take
            && frame > start_frame
        {
            let duration = frame - start_frame;
            let _ = self.commit_overdub_layer(
                slot_id,
                start_frame,
                frame,
                duration,
                duration ^ start_frame,
                "",
            );
        }

        self.push_audit(
            slot_id,
            format!(
                "状态切换：{} -> {}（帧 {frame}）",
                from.label_zh(),
                to.label_zh()
            ),
        );

        match quantized_seq {
            Some(seq) => Ok(TransitionOutcome::AppliedQuantized {
                seq,
                slot_id: slot_id.to_string(),
                command,
                from,
                to,
                frame,
            }),
            None => Ok(TransitionOutcome::AppliedImmediate {
                slot_id: slot_id.to_string(),
                from,
                to,
                frame,
            }),
        }
    }

    fn alloc_seq(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        seq
    }

    fn alloc_layer_id(&mut self) -> u64 {
        let id = self.next_layer_id;
        self.next_layer_id = self.next_layer_id.saturating_add(1);
        id
    }

    fn push_audit(&mut self, slot_id: &str, summary: String) {
        let seq = self.alloc_seq();
        self.audit_log.push(AuditEntry {
            seq,
            frame: self.current_frame,
            slot_id: slot_id.to_string(),
            summary,
        });
        if self.audit_log.len() > self.max_audit_entries {
            self.audit_log.remove(0);
        }
    }
}

#[cfg(test)]
mod tests;
