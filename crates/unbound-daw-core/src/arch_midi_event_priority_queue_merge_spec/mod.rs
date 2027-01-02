use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiSourceKind {
    HardwareController,
    TrackPlayback,
    MidiPluginOutput,
}

impl MidiSourceKind {
    pub fn rank(self) -> u8 {
        match self {
            Self::HardwareController => 0,
            Self::TrackPlayback => 1,
            Self::MidiPluginOutput => 2,
        }
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Self::HardwareController => "硬件控制器",
            Self::TrackPlayback => "音轨回放",
            Self::MidiPluginOutput => "MIDI插件输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EventPriorityClass {
    SystemReset,
    NoteOff,
    BankAndProgram,
    ControlAndPitch,
    NoteOn,
}

impl EventPriorityClass {
    pub fn rank(self) -> u8 {
        match self {
            Self::SystemReset => 0,
            Self::NoteOff => 1,
            Self::BankAndProgram => 2,
            Self::ControlAndPitch => 3,
            Self::NoteOn => 4,
        }
    }

    pub fn is_critical_release_or_reset(self) -> bool {
        matches!(self, Self::SystemReset | Self::NoteOff)
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Self::SystemReset => "系统复位与紧急止音",
            Self::NoteOff => "音符释放",
            Self::BankAndProgram => "音色库与程序切换",
            Self::ControlAndPitch => "控制器与弯音调制",
            Self::NoteOn => "音符触发",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiMessage {
    SystemReset,
    AllSoundOff {
        channel: u8,
    },
    AllNotesOff {
        channel: u8,
    },
    NoteOff {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    BankSelectMsb {
        channel: u8,
        value: u8,
    },
    BankSelectLsb {
        channel: u8,
        value: u8,
    },
    ProgramChange {
        channel: u8,
        program: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    PitchBend {
        channel: u8,
        value: u16,
    },
    ChannelAftertouch {
        channel: u8,
        pressure: u8,
    },
    PolyAftertouch {
        channel: u8,
        note: u8,
        pressure: u8,
    },
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
}

impl MidiMessage {
    pub fn validate(&self) -> Result<(), MergeSpecError> {
        match *self {
            Self::SystemReset => Ok(()),
            Self::AllSoundOff { channel } | Self::AllNotesOff { channel } => {
                validate_channel(channel)
            }
            Self::NoteOff {
                channel,
                note,
                velocity,
            } => {
                validate_channel(channel)?;
                validate_data_byte("音高", note)?;
                validate_data_byte("释放力度", velocity)
            }
            Self::BankSelectMsb { channel, value } => {
                validate_channel(channel)?;
                validate_data_byte("音色库高字节", value)
            }
            Self::BankSelectLsb { channel, value } => {
                validate_channel(channel)?;
                validate_data_byte("音色库低字节", value)
            }
            Self::ProgramChange { channel, program } => {
                validate_channel(channel)?;
                validate_data_byte("音色编号", program)
            }
            Self::ControlChange {
                channel,
                controller,
                value,
            } => {
                validate_channel(channel)?;
                validate_data_byte("控制器编号", controller)?;
                validate_data_byte("控制器数值", value)
            }
            Self::PitchBend { channel, value } => {
                validate_channel(channel)?;
                if value > 16383 {
                    return Err(MergeSpecError::InvalidMessageData {
                        field: "弯音数值",
                        value: u32::from(value),
                        max_allowed: 16383,
                    });
                }
                Ok(())
            }
            Self::ChannelAftertouch { channel, pressure } => {
                validate_channel(channel)?;
                validate_data_byte("通道触后压力", pressure)
            }
            Self::PolyAftertouch {
                channel,
                note,
                pressure,
            } => {
                validate_channel(channel)?;
                validate_data_byte("音高", note)?;
                validate_data_byte("复音触后压力", pressure)
            }
            Self::NoteOn {
                channel,
                note,
                velocity,
            } => {
                validate_channel(channel)?;
                validate_data_byte("音高", note)?;
                validate_data_byte("触发力度", velocity)
            }
        }
    }

    pub fn normalize(self, normalize_zero_vel_note_on: bool) -> (Self, bool) {
        if normalize_zero_vel_note_on {
            if let Self::NoteOn {
                channel,
                note,
                velocity: 0,
            } = self
            {
                return (
                    Self::NoteOff {
                        channel,
                        note,
                        velocity: 0,
                    },
                    true,
                );
            }
        }
        if let Self::ControlChange {
            channel,
            controller,
            value,
        } = self
        {
            match controller {
                0 => return (Self::BankSelectMsb { channel, value }, false),
                32 => return (Self::BankSelectLsb { channel, value }, false),
                120 => return (Self::AllSoundOff { channel }, false),
                123 => return (Self::AllNotesOff { channel }, false),
                _ => {}
            }
        }
        (self, false)
    }

    pub fn priority_class(self) -> EventPriorityClass {
        match self {
            Self::SystemReset | Self::AllSoundOff { .. } | Self::AllNotesOff { .. } => {
                EventPriorityClass::SystemReset
            }
            Self::NoteOff { .. } => EventPriorityClass::NoteOff,
            Self::BankSelectMsb { .. }
            | Self::BankSelectLsb { .. }
            | Self::ProgramChange { .. } => EventPriorityClass::BankAndProgram,
            Self::ControlChange { .. }
            | Self::PitchBend { .. }
            | Self::ChannelAftertouch { .. }
            | Self::PolyAftertouch { .. } => EventPriorityClass::ControlAndPitch,
            Self::NoteOn { .. } => EventPriorityClass::NoteOn,
        }
    }

    pub fn sub_priority_rank(self) -> u8 {
        match self {
            Self::SystemReset => 0,
            Self::AllSoundOff { .. } => 1,
            Self::AllNotesOff { .. } => 2,
            Self::NoteOff { .. } => 0,
            Self::BankSelectMsb { .. } => 0,
            Self::BankSelectLsb { .. } => 1,
            Self::ProgramChange { .. } => 2,
            Self::ControlChange { .. } => 0,
            Self::PitchBend { .. } => 1,
            Self::ChannelAftertouch { .. } => 2,
            Self::PolyAftertouch { .. } => 3,
            Self::NoteOn { .. } => 0,
        }
    }

    pub fn channel(self) -> Option<u8> {
        match self {
            Self::SystemReset => None,
            Self::AllSoundOff { channel }
            | Self::AllNotesOff { channel }
            | Self::NoteOff { channel, .. }
            | Self::BankSelectMsb { channel, .. }
            | Self::BankSelectLsb { channel, .. }
            | Self::ProgramChange { channel, .. }
            | Self::ControlChange { channel, .. }
            | Self::PitchBend { channel, .. }
            | Self::ChannelAftertouch { channel, .. }
            | Self::PolyAftertouch { channel, .. }
            | Self::NoteOn { channel, .. } => Some(channel),
        }
    }

    pub fn detail_tie_key(self) -> (u8, u16) {
        match self {
            Self::SystemReset => (0, 0),
            Self::AllSoundOff { .. } => (120, 0),
            Self::AllNotesOff { .. } => (123, 0),
            Self::NoteOff { note, velocity, .. } => (note, u16::from(velocity)),
            Self::BankSelectMsb { value, .. } => (0, u16::from(value)),
            Self::BankSelectLsb { value, .. } => (32, u16::from(value)),
            Self::ProgramChange { program, .. } => (program, 0),
            Self::ControlChange {
                controller, value, ..
            } => (controller, u16::from(value)),
            Self::PitchBend { value, .. } => (0, value),
            Self::ChannelAftertouch { pressure, .. } => (0, u16::from(pressure)),
            Self::PolyAftertouch { note, pressure, .. } => (note, u16::from(pressure)),
            Self::NoteOn { note, velocity, .. } => (note, u16::from(velocity)),
        }
    }
}

fn validate_channel(channel: u8) -> Result<(), MergeSpecError> {
    if channel > 15 {
        return Err(MergeSpecError::InvalidMessageData {
            field: "MIDI通道",
            value: u32::from(channel),
            max_allowed: 15,
        });
    }
    Ok(())
}

fn validate_data_byte(field: &'static str, value: u8) -> Result<(), MergeSpecError> {
    if value > 127 {
        return Err(MergeSpecError::InvalidMessageData {
            field,
            value: u32::from(value),
            max_allowed: 127,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NoteKey {
    pub channel: u8,
    pub note: u8,
}

impl NoteKey {
    pub fn new(channel: u8, note: u8) -> Self {
        Self { channel, note }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawMidiEvent {
    pub sample_offset: u32,
    pub input_sequence: u64,
    pub message: MidiMessage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiSourceStream {
    pub source_id: u32,
    pub stream_name: String,
    pub kind: MidiSourceKind,
    pub source_priority: u8,
    pub events: Vec<RawMidiEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutOfBoundsPolicy {
    Reject,
    ClampToBlockEnd,
    DropAndAudit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameSampleNoteOnPolicy {
    KeepFirst,
    KeepHighestVelocity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetriggerNotePolicy {
    InjectSyntheticNoteOff,
    SuppressDuplicate,
    AllowNestedRefCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrphanNoteOffPolicy {
    DropAndAudit,
    PassThrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeConfig {
    pub block_frames: u32,
    pub max_output_events: usize,
    pub normalize_zero_vel_note_on: bool,
    pub reserve_critical_slots: bool,
    pub out_of_bounds_policy: OutOfBoundsPolicy,
    pub same_sample_note_on_policy: SameSampleNoteOnPolicy,
    pub retrigger_note_policy: RetriggerNotePolicy,
    pub orphan_note_off_policy: OrphanNoteOffPolicy,
}

impl MergeConfig {
    pub fn standard(block_frames: u32, max_output_events: usize) -> Self {
        Self {
            block_frames,
            max_output_events,
            normalize_zero_vel_note_on: true,
            reserve_critical_slots: true,
            out_of_bounds_policy: OutOfBoundsPolicy::ClampToBlockEnd,
            same_sample_note_on_policy: SameSampleNoteOnPolicy::KeepHighestVelocity,
            retrigger_note_policy: RetriggerNotePolicy::InjectSyntheticNoteOff,
            orphan_note_off_policy: OrphanNoteOffPolicy::DropAndAudit,
        }
    }

    pub fn validate(&self) -> Result<(), MergeSpecError> {
        if self.block_frames == 0 {
            return Err(MergeSpecError::InvalidBlockFrames);
        }
        if self.max_output_events == 0 {
            return Err(MergeSpecError::InvalidMaxOutputEvents);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicSortKey {
    pub sample_offset: u32,
    pub priority_class_rank: u8,
    pub priority_sub_rank: u8,
    pub source_kind_rank: u8,
    pub source_priority: u8,
    pub source_id: u32,
    pub channel_rank: u8,
    pub detail_primary: u8,
    pub detail_secondary: u16,
    pub input_sequence: u64,
}

impl DeterministicSortKey {
    pub fn from_event(
        sample_offset: u32,
        message: MidiMessage,
        kind: MidiSourceKind,
        source_priority: u8,
        source_id: u32,
        input_sequence: u64,
    ) -> Self {
        let (detail_primary, detail_secondary) = message.detail_tie_key();
        let channel_rank = match message.channel() {
            Some(ch) => ch,
            None => 0,
        };
        Self {
            sample_offset,
            priority_class_rank: message.priority_class().rank(),
            priority_sub_rank: message.sub_priority_rank(),
            source_kind_rank: kind.rank(),
            source_priority,
            source_id,
            channel_rank,
            detail_primary,
            detail_secondary,
            input_sequence,
        }
    }
}

impl Ord for DeterministicSortKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.sample_offset
            .cmp(&other.sample_offset)
            .then_with(|| self.priority_class_rank.cmp(&other.priority_class_rank))
            .then_with(|| self.priority_sub_rank.cmp(&other.priority_sub_rank))
            .then_with(|| self.source_kind_rank.cmp(&other.source_kind_rank))
            .then_with(|| self.source_priority.cmp(&other.source_priority))
            .then_with(|| self.source_id.cmp(&other.source_id))
            .then_with(|| self.channel_rank.cmp(&other.channel_rank))
            .then_with(|| self.detail_primary.cmp(&other.detail_primary))
            .then_with(|| self.detail_secondary.cmp(&other.detail_secondary))
            .then_with(|| self.input_sequence.cmp(&other.input_sequence))
    }
}

impl PartialOrd for DeterministicSortKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergedMidiEvent {
    pub sample_offset: u32,
    pub source_id: u32,
    pub source_kind: MidiSourceKind,
    pub source_priority: u8,
    pub input_sequence: u64,
    pub priority_class: EventPriorityClass,
    pub synthetic: bool,
    pub message: MidiMessage,
}

impl MergedMidiEvent {
    pub fn sort_key(&self) -> DeterministicSortKey {
        DeterministicSortKey::from_event(
            self.sample_offset,
            self.message,
            self.source_kind,
            self.source_priority,
            self.source_id,
            self.input_sequence,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveNoteState {
    pub active_count: u32,
    pub last_source_id: u32,
    pub last_sample_offset: u32,
    pub last_velocity: u8,
    pub blocks_held: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ActiveNoteLedger {
    notes: BTreeMap<NoteKey, ActiveNoteState>,
}

impl ActiveNoteLedger {
    pub fn new() -> Self {
        Self {
            notes: BTreeMap::new(),
        }
    }

    pub fn is_active(&self, key: NoteKey) -> bool {
        self.notes.contains_key(&key)
    }

    pub fn active_note_count(&self) -> usize {
        self.notes.len()
    }

    pub fn snapshot(&self) -> BTreeMap<NoteKey, ActiveNoteState> {
        self.notes.clone()
    }

    pub fn advance_block_age(&mut self) {
        for state in self.notes.values_mut() {
            state.blocks_held = state.blocks_held.saturating_add(1);
        }
    }

    pub fn record_note_on(
        &mut self,
        key: NoteKey,
        source_id: u32,
        sample_offset: u32,
        velocity: u8,
    ) {
        if let Some(existing) = self.notes.get_mut(&key) {
            existing.active_count = existing.active_count.saturating_add(1);
            existing.last_source_id = source_id;
            existing.last_sample_offset = sample_offset;
            existing.last_velocity = velocity;
            existing.blocks_held = 0;
        } else {
            self.notes.insert(
                key,
                ActiveNoteState {
                    active_count: 1,
                    last_source_id: source_id,
                    last_sample_offset: sample_offset,
                    last_velocity: velocity,
                    blocks_held: 0,
                },
            );
        }
    }

    pub fn record_note_off(&mut self, key: NoteKey, nested_ref_count: bool) -> bool {
        if let Some(existing) = self.notes.get_mut(&key) {
            if nested_ref_count && existing.active_count > 1 {
                existing.active_count -= 1;
            } else {
                self.notes.remove(&key);
            }
            true
        } else {
            false
        }
    }

    pub fn clear_channel(&mut self, channel: u8) -> usize {
        let keys_to_remove: Vec<NoteKey> = self
            .notes
            .keys()
            .copied()
            .filter(|k| k.channel == channel)
            .collect();
        let removed = keys_to_remove.len();
        for key in keys_to_remove {
            self.notes.remove(&key);
        }
        removed
    }

    pub fn clear_all(&mut self) -> usize {
        let count = self.notes.len();
        self.notes.clear();
        count
    }

    pub fn detect_stale_notes(&self, min_blocks_held: u32) -> Vec<(NoteKey, ActiveNoteState)> {
        self.notes
            .iter()
            .filter(|(_, state)| state.blocks_held >= min_blocks_held)
            .map(|(k, v)| (*k, *v))
            .collect()
    }

    pub fn build_panic_release_events(&self, sample_offset: u32) -> Vec<MergedMidiEvent> {
        let mut events = Vec::with_capacity(self.notes.len());
        let mut seq: u64 = 0;
        for (key, state) in &self.notes {
            events.push(MergedMidiEvent {
                sample_offset,
                source_id: state.last_source_id,
                source_kind: MidiSourceKind::TrackPlayback,
                source_priority: 0,
                input_sequence: seq,
                priority_class: EventPriorityClass::NoteOff,
                synthetic: true,
                message: MidiMessage::NoteOff {
                    channel: key.channel,
                    note: key.note,
                    velocity: 0,
                },
            });
            seq = seq.saturating_add(1);
        }
        events
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeDiagnostic {
    pub severity: DiagnosticSeverity,
    pub sample_offset: u32,
    pub source_id: u32,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OverflowTruncationAudit {
    pub overflow_triggered: bool,
    pub candidate_count: usize,
    pub emitted_count: usize,
    pub truncated_count: usize,
    pub critical_slot_protection_engaged: bool,
    pub critical_event_dropped: bool,
    pub truncated_by_priority: BTreeMap<EventPriorityClass, usize>,
    pub truncated_by_source: BTreeMap<u32, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeAuditReport {
    pub stream_count: usize,
    pub raw_event_count: usize,
    pub normalized_zero_vel_note_ons: usize,
    pub out_of_bounds_clamped: usize,
    pub out_of_bounds_dropped: usize,
    pub same_sample_note_on_deduped: usize,
    pub same_sample_note_off_deduped: usize,
    pub synthetic_note_offs_injected: usize,
    pub duplicate_retrigger_suppressed: usize,
    pub orphan_note_offs_dropped: usize,
    pub overflow_audit: OverflowTruncationAudit,
    pub active_notes_after_block: BTreeMap<NoteKey, ActiveNoteState>,
    pub diagnostics: Vec<MergeDiagnostic>,
    pub deterministic_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedBlockResult {
    pub events: Vec<MergedMidiEvent>,
    pub audit: MergeAuditReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeSpecError {
    InvalidBlockFrames,
    InvalidMaxOutputEvents,
    DuplicateSourceId {
        source_id: u32,
    },
    EmptyStreamName {
        source_id: u32,
    },
    InvalidMessageData {
        field: &'static str,
        value: u32,
        max_allowed: u32,
    },
    SampleOffsetOutOfBounds {
        source_id: u32,
        sample_offset: u32,
        block_frames: u32,
    },
    InvariantViolation {
        reason_zh: String,
    },
}

impl fmt::Display for MergeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBlockFrames => write!(f, "音频块采样帧数必须大于零"),
            Self::InvalidMaxOutputEvents => write!(f, "单块最大输出事件上限必须大于零"),
            Self::DuplicateSourceId { source_id } => {
                write!(f, "输入流编号重复：source_id={}", source_id)
            }
            Self::EmptyStreamName { source_id } => {
                write!(f, "输入流名称不能为空：source_id={}", source_id)
            }
            Self::InvalidMessageData {
                field,
                value,
                max_allowed,
            } => write!(
                f,
                "MIDI消息字段越界：{}={}，允许最大值={}",
                field, value, max_allowed
            ),
            Self::SampleOffsetOutOfBounds {
                source_id,
                sample_offset,
                block_frames,
            } => write!(
                f,
                "采样偏移超出音频块范围：source_id={}，偏移={}，块长={}",
                source_id, sample_offset, block_frames
            ),
            Self::InvariantViolation { reason_zh } => {
                write!(f, "归并输出不变式审计失败：{}", reason_zh)
            }
        }
    }
}

struct PreparedStream {
    events: Vec<MergedMidiEvent>,
    cursor: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct PriorityQueueKey {
    sort_key: DeterministicSortKey,
    stream_index: usize,
    event_index: usize,
}

pub fn merge_midi_block(
    streams: &[MidiSourceStream],
    config: &MergeConfig,
    ledger: &mut ActiveNoteLedger,
) -> Result<MergedBlockResult, MergeSpecError> {
    config.validate()?;
    ledger.advance_block_age();

    let mut seen_source_ids = BTreeSet::new();
    let mut prepared_streams = Vec::with_capacity(streams.len());
    let mut raw_event_count: usize = 0;
    let mut normalized_zero_vel_note_ons: usize = 0;
    let mut out_of_bounds_clamped: usize = 0;
    let mut out_of_bounds_dropped: usize = 0;
    let mut diagnostics = Vec::new();

    for stream in streams {
        if !seen_source_ids.insert(stream.source_id) {
            return Err(MergeSpecError::DuplicateSourceId {
                source_id: stream.source_id,
            });
        }
        if stream.stream_name.trim().is_empty() {
            return Err(MergeSpecError::EmptyStreamName {
                source_id: stream.source_id,
            });
        }

        let mut local_events = Vec::with_capacity(stream.events.len());
        for raw in &stream.events {
            raw_event_count = raw_event_count.saturating_add(1);
            raw.message.validate()?;

            let effective_offset = if raw.sample_offset >= config.block_frames {
                match config.out_of_bounds_policy {
                    OutOfBoundsPolicy::Reject => {
                        return Err(MergeSpecError::SampleOffsetOutOfBounds {
                            source_id: stream.source_id,
                            sample_offset: raw.sample_offset,
                            block_frames: config.block_frames,
                        });
                    }
                    OutOfBoundsPolicy::ClampToBlockEnd => {
                        let clamped = config.block_frames - 1;
                        out_of_bounds_clamped = out_of_bounds_clamped.saturating_add(1);
                        diagnostics.push(MergeDiagnostic {
                            severity: DiagnosticSeverity::Warning,
                            sample_offset: clamped,
                            source_id: stream.source_id,
                            message_zh: format!(
                                "来源{}（{}）事件偏移{}越界，已钳位至块尾偏移{}",
                                stream.source_id,
                                stream.kind.display_zh(),
                                raw.sample_offset,
                                clamped
                            ),
                        });
                        clamped
                    }
                    OutOfBoundsPolicy::DropAndAudit => {
                        out_of_bounds_dropped = out_of_bounds_dropped.saturating_add(1);
                        diagnostics.push(MergeDiagnostic {
                            severity: DiagnosticSeverity::Warning,
                            sample_offset: config.block_frames - 1,
                            source_id: stream.source_id,
                            message_zh: format!(
                                "来源{}（{}）事件偏移{}越界，已按策略丢弃",
                                stream.source_id,
                                stream.kind.display_zh(),
                                raw.sample_offset
                            ),
                        });
                        continue;
                    }
                }
            } else {
                raw.sample_offset
            };

            let (normalized_msg, was_zero_vel) =
                raw.message.normalize(config.normalize_zero_vel_note_on);
            if was_zero_vel {
                normalized_zero_vel_note_ons = normalized_zero_vel_note_ons.saturating_add(1);
                diagnostics.push(MergeDiagnostic {
                    severity: DiagnosticSeverity::Info,
                    sample_offset: effective_offset,
                    source_id: stream.source_id,
                    message_zh: format!("来源{}零力度音符触发已归一化为音符释放", stream.source_id),
                });
            }

            local_events.push(MergedMidiEvent {
                sample_offset: effective_offset,
                source_id: stream.source_id,
                source_kind: stream.kind,
                source_priority: stream.source_priority,
                input_sequence: raw.input_sequence,
                priority_class: normalized_msg.priority_class(),
                synthetic: false,
                message: normalized_msg,
            });
        }

        local_events.sort_by_key(|ev| ev.sort_key());
        prepared_streams.push(PreparedStream {
            events: local_events,
            cursor: 0,
        });
    }

    let kway_merged = run_kway_priority_queue_merge(&mut prepared_streams);

    let (deduped_events, same_sample_note_on_deduped, same_sample_note_off_deduped) =
        deduplicate_same_sample_notes(
            kway_merged,
            config.same_sample_note_on_policy,
            &mut diagnostics,
        );

    let (
        guarded_events,
        synthetic_note_offs_injected,
        duplicate_retrigger_suppressed,
        orphan_note_offs_dropped,
    ) = apply_stuck_note_guard(deduped_events, config, ledger, &mut diagnostics);

    let (final_events, overflow_audit) =
        apply_overflow_truncation_protection(guarded_events, config, &mut diagnostics);

    let deterministic_fingerprint = compute_sequence_fingerprint(&final_events);

    let result = MergedBlockResult {
        events: final_events,
        audit: MergeAuditReport {
            stream_count: streams.len(),
            raw_event_count,
            normalized_zero_vel_note_ons,
            out_of_bounds_clamped,
            out_of_bounds_dropped,
            same_sample_note_on_deduped,
            same_sample_note_off_deduped,
            synthetic_note_offs_injected,
            duplicate_retrigger_suppressed,
            orphan_note_offs_dropped,
            overflow_audit,
            active_notes_after_block: ledger.snapshot(),
            diagnostics,
            deterministic_fingerprint,
        },
    };

    verify_merged_block_invariants(&result, config)?;
    Ok(result)
}

fn run_kway_priority_queue_merge(streams: &mut [PreparedStream]) -> Vec<MergedMidiEvent> {
    let total_len: usize = streams.iter().map(|s| s.events.len()).sum();
    let mut merged = Vec::with_capacity(total_len);
    let mut queue: BTreeMap<PriorityQueueKey, MergedMidiEvent> = BTreeMap::new();

    for (stream_index, stream) in streams.iter_mut().enumerate() {
        if let Some(&event) = stream.events.first() {
            stream.cursor = 1;
            queue.insert(
                PriorityQueueKey {
                    sort_key: event.sort_key(),
                    stream_index,
                    event_index: 0,
                },
                event,
            );
        }
    }

    while let Some((head_key, head_event)) = queue.pop_first() {
        merged.push(head_event);
        let s_idx = head_key.stream_index;
        if let Some(stream) = streams.get_mut(s_idx) {
            if let Some(&next_event) = stream.events.get(stream.cursor) {
                let ev_idx = stream.cursor;
                stream.cursor += 1;
                queue.insert(
                    PriorityQueueKey {
                        sort_key: next_event.sort_key(),
                        stream_index: s_idx,
                        event_index: ev_idx,
                    },
                    next_event,
                );
            }
        }
    }

    merged
}

fn deduplicate_same_sample_notes(
    events: Vec<MergedMidiEvent>,
    note_on_policy: SameSampleNoteOnPolicy,
    diagnostics: &mut Vec<MergeDiagnostic>,
) -> (Vec<MergedMidiEvent>, usize, usize) {
    let mut output = Vec::with_capacity(events.len());
    let mut note_on_deduped: usize = 0;
    let mut note_off_deduped: usize = 0;

    let mut idx = 0;
    while idx < events.len() {
        let current_offset = events[idx].sample_offset;
        let group_start = idx;
        while idx < events.len() && events[idx].sample_offset == current_offset {
            idx += 1;
        }
        let group = &events[group_start..idx];

        let mut seen_note_offs = BTreeSet::new();
        let mut chosen_note_ons: BTreeMap<NoteKey, (usize, MergedMidiEvent)> = BTreeMap::new();
        let mut non_note_on_events = Vec::new();

        for (pos, &ev) in group.iter().enumerate() {
            match ev.message {
                MidiMessage::NoteOff { channel, note, .. } => {
                    let key = NoteKey::new(channel, note);
                    if seen_note_offs.insert(key) {
                        non_note_on_events.push(ev);
                    } else {
                        note_off_deduped = note_off_deduped.saturating_add(1);
                        diagnostics.push(MergeDiagnostic {
                            severity: DiagnosticSeverity::Info,
                            sample_offset: current_offset,
                            source_id: ev.source_id,
                            message_zh: format!(
                                "同采样点重复音符释放已去重：通道{} 音高{}",
                                channel, note
                            ),
                        });
                    }
                }
                MidiMessage::NoteOn {
                    channel,
                    note,
                    velocity,
                } => {
                    let key = NoteKey::new(channel, note);
                    if let Some((prev_pos, prev_ev)) = chosen_note_ons.get(&key).copied() {
                        note_on_deduped = note_on_deduped.saturating_add(1);
                        let prev_vel = match prev_ev.message {
                            MidiMessage::NoteOn { velocity: v, .. } => v,
                            _ => 0,
                        };
                        let replace = match note_on_policy {
                            SameSampleNoteOnPolicy::KeepFirst => false,
                            SameSampleNoteOnPolicy::KeepHighestVelocity => velocity > prev_vel,
                        };
                        if replace {
                            chosen_note_ons.insert(key, (prev_pos, ev));
                        }
                        diagnostics.push(MergeDiagnostic {
                            severity: DiagnosticSeverity::Warning,
                            sample_offset: current_offset,
                            source_id: ev.source_id,
                            message_zh: format!(
                                "同采样点重复音符触发已仲裁去重：通道{} 音高{}",
                                channel, note
                            ),
                        });
                    } else {
                        chosen_note_ons.insert(key, (pos, ev));
                    }
                }
                _ => {
                    non_note_on_events.push(ev);
                }
            }
        }

        let mut selected_note_ons: Vec<(usize, MergedMidiEvent)> =
            chosen_note_ons.into_values().collect();
        selected_note_ons.sort_by_key(|(pos, ev)| (*pos, ev.sort_key()));

        output.extend(non_note_on_events);
        for (_, ev) in selected_note_ons {
            output.push(ev);
        }
    }

    (output, note_on_deduped, note_off_deduped)
}

fn apply_stuck_note_guard(
    events: Vec<MergedMidiEvent>,
    config: &MergeConfig,
    ledger: &mut ActiveNoteLedger,
    diagnostics: &mut Vec<MergeDiagnostic>,
) -> (Vec<MergedMidiEvent>, usize, usize, usize) {
    let mut guarded = Vec::with_capacity(events.len());
    let mut synthetic_note_offs_injected: usize = 0;
    let mut duplicate_retrigger_suppressed: usize = 0;
    let mut orphan_note_offs_dropped: usize = 0;
    let nested_mode = matches!(
        config.retrigger_note_policy,
        RetriggerNotePolicy::AllowNestedRefCount
    );

    let mut idx = 0;
    while idx < events.len() {
        let current_offset = events[idx].sample_offset;
        let group_start = idx;
        while idx < events.len() && events[idx].sample_offset == current_offset {
            idx += 1;
        }

        let mut group_output = Vec::with_capacity(idx - group_start);
        for &ev in &events[group_start..idx] {
            match ev.message {
                MidiMessage::SystemReset => {
                    let cleared = ledger.clear_all();
                    if cleared > 0 {
                        diagnostics.push(MergeDiagnostic {
                            severity: DiagnosticSeverity::Info,
                            sample_offset: ev.sample_offset,
                            source_id: ev.source_id,
                            message_zh: format!("系统复位已清理全部{}个活跃音符状态", cleared),
                        });
                    }
                    group_output.push(ev);
                }
                MidiMessage::AllSoundOff { channel } | MidiMessage::AllNotesOff { channel } => {
                    let cleared = ledger.clear_channel(channel);
                    if cleared > 0 {
                        diagnostics.push(MergeDiagnostic {
                            severity: DiagnosticSeverity::Info,
                            sample_offset: ev.sample_offset,
                            source_id: ev.source_id,
                            message_zh: format!(
                                "通道{}紧急止音已清理{}个活跃音符状态",
                                channel, cleared
                            ),
                        });
                    }
                    group_output.push(ev);
                }
                MidiMessage::NoteOff { channel, note, .. } => {
                    let key = NoteKey::new(channel, note);
                    let matched = ledger.record_note_off(key, nested_mode);
                    if matched {
                        group_output.push(ev);
                    } else {
                        match config.orphan_note_off_policy {
                            OrphanNoteOffPolicy::DropAndAudit => {
                                orphan_note_offs_dropped =
                                    orphan_note_offs_dropped.saturating_add(1);
                                diagnostics.push(MergeDiagnostic {
                                    severity: DiagnosticSeverity::Info,
                                    sample_offset: ev.sample_offset,
                                    source_id: ev.source_id,
                                    message_zh: format!(
                                        "孤立音符释放已过滤：通道{} 音高{}当前无活跃发声",
                                        channel, note
                                    ),
                                });
                            }
                            OrphanNoteOffPolicy::PassThrough => {
                                group_output.push(ev);
                            }
                        }
                    }
                }
                MidiMessage::NoteOn {
                    channel,
                    note,
                    velocity,
                } => {
                    let key = NoteKey::new(channel, note);
                    if ledger.is_active(key) {
                        match config.retrigger_note_policy {
                            RetriggerNotePolicy::InjectSyntheticNoteOff => {
                                ledger.record_note_off(key, false);
                                let synth_off = MergedMidiEvent {
                                    sample_offset: ev.sample_offset,
                                    source_id: ev.source_id,
                                    source_kind: ev.source_kind,
                                    source_priority: ev.source_priority,
                                    input_sequence: ev.input_sequence,
                                    priority_class: EventPriorityClass::NoteOff,
                                    synthetic: true,
                                    message: MidiMessage::NoteOff {
                                        channel,
                                        note,
                                        velocity: 0,
                                    },
                                };
                                group_output.push(synth_off);
                                synthetic_note_offs_injected =
                                    synthetic_note_offs_injected.saturating_add(1);
                                diagnostics.push(MergeDiagnostic {
                                    severity: DiagnosticSeverity::Warning,
                                    sample_offset: ev.sample_offset,
                                    source_id: ev.source_id,
                                    message_zh: format!(
                                        "检测到同音符重触发挂起风险，已自动注入前置音符释放：通道{} 音高{}",
                                        channel, note
                                    ),
                                });
                                ledger.record_note_on(
                                    key,
                                    ev.source_id,
                                    ev.sample_offset,
                                    velocity,
                                );
                                group_output.push(ev);
                            }
                            RetriggerNotePolicy::SuppressDuplicate => {
                                duplicate_retrigger_suppressed =
                                    duplicate_retrigger_suppressed.saturating_add(1);
                                diagnostics.push(MergeDiagnostic {
                                    severity: DiagnosticSeverity::Warning,
                                    sample_offset: ev.sample_offset,
                                    source_id: ev.source_id,
                                    message_zh: format!(
                                        "同音符重触发已按策略抑制：通道{} 音高{}",
                                        channel, note
                                    ),
                                });
                            }
                            RetriggerNotePolicy::AllowNestedRefCount => {
                                ledger.record_note_on(
                                    key,
                                    ev.source_id,
                                    ev.sample_offset,
                                    velocity,
                                );
                                group_output.push(ev);
                            }
                        }
                    } else {
                        ledger.record_note_on(key, ev.source_id, ev.sample_offset, velocity);
                        group_output.push(ev);
                    }
                }
                _ => {
                    group_output.push(ev);
                }
            }
        }

        group_output.sort_by_key(|ev| (ev.sort_key(), if ev.synthetic { 0u8 } else { 1u8 }));
        guarded.extend(group_output);
    }

    (
        guarded,
        synthetic_note_offs_injected,
        duplicate_retrigger_suppressed,
        orphan_note_offs_dropped,
    )
}

fn apply_overflow_truncation_protection(
    events: Vec<MergedMidiEvent>,
    config: &MergeConfig,
    diagnostics: &mut Vec<MergeDiagnostic>,
) -> (Vec<MergedMidiEvent>, OverflowTruncationAudit) {
    let candidate_count = events.len();
    if candidate_count <= config.max_output_events {
        return (
            events,
            OverflowTruncationAudit {
                overflow_triggered: false,
                candidate_count,
                emitted_count: candidate_count,
                truncated_count: 0,
                critical_slot_protection_engaged: false,
                critical_event_dropped: false,
                truncated_by_priority: BTreeMap::new(),
                truncated_by_source: BTreeMap::new(),
            },
        );
    }

    let mut keep_indices = BTreeSet::new();
    let mut critical_slot_protection_engaged = false;

    if config.reserve_critical_slots {
        critical_slot_protection_engaged = true;
        for (idx, ev) in events.iter().enumerate() {
            if ev.priority_class.is_critical_release_or_reset() {
                if keep_indices.len() < config.max_output_events {
                    keep_indices.insert(idx);
                }
            }
        }
        let non_critical_order = [
            EventPriorityClass::BankAndProgram,
            EventPriorityClass::ControlAndPitch,
            EventPriorityClass::NoteOn,
        ];
        for target_class in non_critical_order {
            if keep_indices.len() >= config.max_output_events {
                break;
            }
            for (idx, ev) in events.iter().enumerate() {
                if keep_indices.len() >= config.max_output_events {
                    break;
                }
                if ev.priority_class == target_class {
                    keep_indices.insert(idx);
                }
            }
        }
    } else {
        for idx in 0..config.max_output_events {
            keep_indices.insert(idx);
        }
    }

    let mut emitted = Vec::with_capacity(keep_indices.len());
    let mut truncated_by_priority: BTreeMap<EventPriorityClass, usize> = BTreeMap::new();
    let mut truncated_by_source: BTreeMap<u32, usize> = BTreeMap::new();
    let mut critical_event_dropped = false;

    for (idx, ev) in events.into_iter().enumerate() {
        if keep_indices.contains(&idx) {
            emitted.push(ev);
        } else {
            *truncated_by_priority.entry(ev.priority_class).or_insert(0) += 1;
            *truncated_by_source.entry(ev.source_id).or_insert(0) += 1;
            if ev.priority_class.is_critical_release_or_reset() {
                critical_event_dropped = true;
            }
        }
    }

    let emitted_count = emitted.len();
    let truncated_count = candidate_count.saturating_sub(emitted_count);
    let severity = if critical_event_dropped {
        DiagnosticSeverity::Critical
    } else {
        DiagnosticSeverity::Warning
    };

    diagnostics.push(MergeDiagnostic {
        severity,
        sample_offset: config.block_frames - 1,
        source_id: 0,
        message_zh: format!(
            "单块事件数{}超出上限{}，已截断{}条事件（关键止音保护={}，关键事件丢失={}）",
            candidate_count,
            config.max_output_events,
            truncated_count,
            if critical_slot_protection_engaged {
                "已启用"
            } else {
                "未启用"
            },
            if critical_event_dropped { "是" } else { "否" }
        ),
    });

    (
        emitted,
        OverflowTruncationAudit {
            overflow_triggered: true,
            candidate_count,
            emitted_count,
            truncated_count,
            critical_slot_protection_engaged,
            critical_event_dropped,
            truncated_by_priority,
            truncated_by_source,
        },
    )
}

pub fn verify_merged_block_invariants(
    result: &MergedBlockResult,
    config: &MergeConfig,
) -> Result<(), MergeSpecError> {
    if result.events.len() > config.max_output_events {
        return Err(MergeSpecError::InvariantViolation {
            reason_zh: format!(
                "输出事件数{}超过上限{}",
                result.events.len(),
                config.max_output_events
            ),
        });
    }

    let mut prev_key: Option<(DeterministicSortKey, u8)> = None;
    for (idx, ev) in result.events.iter().enumerate() {
        ev.message.validate()?;
        if ev.sample_offset >= config.block_frames {
            return Err(MergeSpecError::InvariantViolation {
                reason_zh: format!(
                    "第{}条输出事件采样偏移{}超出块长{}",
                    idx, ev.sample_offset, config.block_frames
                ),
            });
        }
        if ev.priority_class != ev.message.priority_class() {
            return Err(MergeSpecError::InvariantViolation {
                reason_zh: format!("第{}条输出事件优先级分类与消息本体不一致", idx),
            });
        }
        let current_key = (ev.sort_key(), if ev.synthetic { 0u8 } else { 1u8 });
        if let Some(prev) = prev_key {
            if current_key < prev {
                return Err(MergeSpecError::InvariantViolation {
                    reason_zh: format!("第{}条输出事件破坏了确定性全序单调性", idx),
                });
            }
        }
        prev_key = Some(current_key);
    }

    let expected_fp = compute_sequence_fingerprint(&result.events);
    if result.audit.deterministic_fingerprint != expected_fp {
        return Err(MergeSpecError::InvariantViolation {
            reason_zh: "归并结果确定性指纹校验不匹配".to_string(),
        });
    }

    Ok(())
}

pub fn compute_sequence_fingerprint(events: &[MergedMidiEvent]) -> u64 {
    let mut hash: u64 = 14695981039346656037;
    for ev in events {
        let key = ev.sort_key();
        hash = fnv1a_mix_u64(hash, u64::from(key.sample_offset));
        hash = fnv1a_mix_u64(hash, u64::from(key.priority_class_rank));
        hash = fnv1a_mix_u64(hash, u64::from(key.priority_sub_rank));
        hash = fnv1a_mix_u64(hash, u64::from(key.source_kind_rank));
        hash = fnv1a_mix_u64(hash, u64::from(key.source_priority));
        hash = fnv1a_mix_u64(hash, u64::from(key.source_id));
        hash = fnv1a_mix_u64(hash, u64::from(key.channel_rank));
        hash = fnv1a_mix_u64(hash, u64::from(key.detail_primary));
        hash = fnv1a_mix_u64(hash, u64::from(key.detail_secondary));
        hash = fnv1a_mix_u64(hash, key.input_sequence);
        hash = fnv1a_mix_u64(hash, if ev.synthetic { 1 } else { 0 });
    }
    hash
}

fn fnv1a_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}

#[cfg(test)]
mod tests;
