use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CC_BANK_MSB: u8 = 0;
const CC_BANK_LSB: u8 = 32;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA: u8 = 127;
const MAX_PITCH_BEND: u16 = 16383;
const MAX_COMBINED_BANK: u16 = 16383;
const MAX_SETTLE_DELAY_FRAMES: u64 = 48_000;
const DEFAULT_MAX_PENDING_PER_CHANNEL: usize = 4096;

pub fn cc_bank_msb() -> u8 {
    CC_BANK_MSB
}

pub fn cc_bank_lsb() -> u8 {
    CC_BANK_LSB
}

pub fn max_midi_channel() -> u8 {
    MAX_MIDI_CHANNEL
}

pub fn max_midi_data() -> u8 {
    MAX_MIDI_DATA
}

pub fn max_combined_bank() -> u16 {
    MAX_COMBINED_BANK
}

pub fn max_settle_delay_frames() -> u64 {
    MAX_SETTLE_DELAY_FRAMES
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BankSelectError {
    InvalidChannel {
        channel: u8,
    },
    InvalidDataByte {
        field: &'static str,
        value: u8,
    },
    InvalidPitchBend {
        value: u16,
    },
    InvalidCombinedBank {
        bank: u16,
    },
    InvalidSettleDelay {
        frames: u64,
        max_frames: u64,
    },
    InvalidPendingCapacity {
        capacity: usize,
    },
    IncompleteTriplet {
        channel: u8,
        missing_msb: bool,
        missing_lsb: bool,
        missing_program: bool,
    },
    TimestampRegression {
        channel: u8,
        previous: u64,
        current: u64,
    },
    FrameOverflow {
        switch_frame: u64,
        settle_delay_frames: u64,
    },
    BufferOverflow {
        channel: u8,
        capacity: usize,
    },
    EmptyEventBatch,
}

impl fmt::Display for BankSelectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道越界：{channel}（允许范围 0..=15）")
            }
            Self::InvalidDataByte { field, value } => {
                write!(f, "MIDI 数据字节越界：{field}={value}（允许范围 0..=127）")
            }
            Self::InvalidPitchBend { value } => {
                write!(f, "MIDI 弯音轮数值越界：{value}（允许范围 0..=16383）")
            }
            Self::InvalidCombinedBank { bank } => {
                write!(f, "合成音色库编号越界：{bank}（允许范围 0..=16383）")
            }
            Self::InvalidSettleDelay { frames, max_frames } => {
                write!(
                    f,
                    "音色库切换延迟缓冲帧数越界：{frames}（最大允许 {max_frames}）"
                )
            }
            Self::InvalidPendingCapacity { capacity } => {
                write!(f, "每通道缓冲容量必须大于 0，当前值为 {capacity}")
            }
            Self::IncompleteTriplet {
                channel,
                missing_msb,
                missing_lsb,
                missing_program,
            } => {
                let mut missing = Vec::new();
                if *missing_msb {
                    missing.push("CC0(Bank MSB)");
                }
                if *missing_lsb {
                    missing.push("CC32(Bank LSB)");
                }
                if *missing_program {
                    missing.push("Program Change");
                }
                write!(
                    f,
                    "MIDI 音色库切换三元组不完整（通道 {channel}）：缺少 {}",
                    missing.join("、")
                )
            }
            Self::TimestampRegression {
                channel,
                previous,
                current,
            } => {
                write!(
                    f,
                    "事件时间戳回退（通道 {channel}）：前一帧 {previous} 大于当前帧 {current}"
                )
            }
            Self::FrameOverflow {
                switch_frame,
                settle_delay_frames,
            } => {
                write!(
                    f,
                    "延迟缓冲帧数溢出：切换帧 {switch_frame} + 延迟 {settle_delay_frames}"
                )
            }
            Self::BufferOverflow { channel, capacity } => {
                write!(f, "延迟缓冲容量已满（通道 {channel}）：上限 {capacity}")
            }
            Self::EmptyEventBatch => write!(f, "待处理的音色库切换事件批次为空"),
        }
    }
}

impl Error for BankSelectError {}

pub fn validate_channel(channel: u8) -> Result<(), BankSelectError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(BankSelectError::InvalidChannel { channel });
    }
    Ok(())
}

pub fn validate_data_byte(field: &'static str, value: u8) -> Result<(), BankSelectError> {
    if value > MAX_MIDI_DATA {
        return Err(BankSelectError::InvalidDataByte { field, value });
    }
    Ok(())
}

pub fn compute_settle_frame(
    switch_frame: u64,
    settle_delay_frames: u64,
) -> Result<u64, BankSelectError> {
    if settle_delay_frames > MAX_SETTLE_DELAY_FRAMES {
        return Err(BankSelectError::InvalidSettleDelay {
            frames: settle_delay_frames,
            max_frames: MAX_SETTLE_DELAY_FRAMES,
        });
    }
    switch_frame
        .checked_add(settle_delay_frames)
        .ok_or(BankSelectError::FrameOverflow {
            switch_frame,
            settle_delay_frames,
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BankSelectStage {
    BankMsb = 0,
    BankLsb = 1,
    ProgramChange = 2,
    OtherEvent = 3,
}

impl BankSelectStage {
    pub fn priority(self) -> u8 {
        match self {
            Self::BankMsb => 0,
            Self::BankLsb => 1,
            Self::ProgramChange => 2,
            Self::OtherEvent => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BankMsb => "CC0 音色库高位",
            Self::BankLsb => "CC32 音色库低位",
            Self::ProgramChange => "音色切换",
            Self::OtherEvent => "后续演奏事件",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiBankEventKind {
    ControlChange { controller: u8, value: u8 },
    ProgramChange { program: u8 },
    NoteOn { note: u8, velocity: u8 },
    NoteOff { note: u8, velocity: u8 },
    PitchBend { value: u16 },
}

impl MidiBankEventKind {
    pub fn stage(self) -> BankSelectStage {
        match self {
            Self::ControlChange {
                controller: CC_BANK_MSB,
                ..
            } => BankSelectStage::BankMsb,
            Self::ControlChange {
                controller: CC_BANK_LSB,
                ..
            } => BankSelectStage::BankLsb,
            Self::ProgramChange { .. } => BankSelectStage::ProgramChange,
            Self::ControlChange { .. }
            | Self::NoteOn { .. }
            | Self::NoteOff { .. }
            | Self::PitchBend { .. } => BankSelectStage::OtherEvent,
        }
    }

    pub fn validate(self) -> Result<(), BankSelectError> {
        match self {
            Self::ControlChange { controller, value } => {
                validate_data_byte("controller", controller)?;
                validate_data_byte("value", value)
            }
            Self::ProgramChange { program } => validate_data_byte("program", program),
            Self::NoteOn { note, velocity } => {
                validate_data_byte("note", note)?;
                validate_data_byte("velocity", velocity)
            }
            Self::NoteOff { note, velocity } => {
                validate_data_byte("note", note)?;
                validate_data_byte("velocity", velocity)
            }
            Self::PitchBend { value } => {
                if value > MAX_PITCH_BEND {
                    return Err(BankSelectError::InvalidPitchBend { value });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiBankEvent {
    pub frame: u64,
    pub channel: u8,
    pub sequence: u64,
    pub kind: MidiBankEventKind,
}

impl MidiBankEvent {
    pub fn new(
        frame: u64,
        channel: u8,
        sequence: u64,
        kind: MidiBankEventKind,
    ) -> Result<Self, BankSelectError> {
        validate_channel(channel)?;
        kind.validate()?;
        Ok(Self {
            frame,
            channel,
            sequence,
            kind,
        })
    }

    pub fn cc0_bank_msb(
        frame: u64,
        channel: u8,
        sequence: u64,
        msb: u8,
    ) -> Result<Self, BankSelectError> {
        Self::new(
            frame,
            channel,
            sequence,
            MidiBankEventKind::ControlChange {
                controller: CC_BANK_MSB,
                value: msb,
            },
        )
    }

    pub fn cc32_bank_lsb(
        frame: u64,
        channel: u8,
        sequence: u64,
        lsb: u8,
    ) -> Result<Self, BankSelectError> {
        Self::new(
            frame,
            channel,
            sequence,
            MidiBankEventKind::ControlChange {
                controller: CC_BANK_LSB,
                value: lsb,
            },
        )
    }

    pub fn program_change(
        frame: u64,
        channel: u8,
        sequence: u64,
        program: u8,
    ) -> Result<Self, BankSelectError> {
        Self::new(
            frame,
            channel,
            sequence,
            MidiBankEventKind::ProgramChange { program },
        )
    }

    pub fn sort_key(self) -> (u64, u8, u8, u64) {
        (
            self.frame,
            self.channel,
            self.kind.stage().priority(),
            self.sequence,
        )
    }

    pub fn validate(self) -> Result<(), BankSelectError> {
        validate_channel(self.channel)?;
        self.kind.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BankAddress {
    msb: u8,
    lsb: u8,
    program: u8,
}

impl BankAddress {
    pub fn new(msb: u8, lsb: u8, program: u8) -> Result<Self, BankSelectError> {
        validate_data_byte("msb", msb)?;
        validate_data_byte("lsb", lsb)?;
        validate_data_byte("program", program)?;
        Ok(Self { msb, lsb, program })
    }

    pub fn from_combined_bank(bank: u16, program: u8) -> Result<Self, BankSelectError> {
        if bank > MAX_COMBINED_BANK {
            return Err(BankSelectError::InvalidCombinedBank { bank });
        }
        validate_data_byte("program", program)?;
        let msb = (bank >> 7) as u8;
        let lsb = (bank & 0x7F) as u8;
        Ok(Self { msb, lsb, program })
    }

    pub fn msb(self) -> u8 {
        self.msb
    }

    pub fn lsb(self) -> u8 {
        self.lsb
    }

    pub fn program(self) -> u8 {
        self.program
    }

    pub fn combined_bank(self) -> u16 {
        ((self.msb as u16) << 7) | (self.lsb as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtomicBankTriplet {
    pub frame: u64,
    pub channel: u8,
    pub address: BankAddress,
}

impl AtomicBankTriplet {
    pub fn new(frame: u64, channel: u8, address: BankAddress) -> Result<Self, BankSelectError> {
        validate_channel(channel)?;
        Ok(Self {
            frame,
            channel,
            address,
        })
    }

    pub fn emit_events(self, base_sequence: u64) -> [MidiBankEvent; 3] {
        [
            MidiBankEvent {
                frame: self.frame,
                channel: self.channel,
                sequence: base_sequence,
                kind: MidiBankEventKind::ControlChange {
                    controller: CC_BANK_MSB,
                    value: self.address.msb(),
                },
            },
            MidiBankEvent {
                frame: self.frame,
                channel: self.channel,
                sequence: base_sequence.saturating_add(1),
                kind: MidiBankEventKind::ControlChange {
                    controller: CC_BANK_LSB,
                    value: self.address.lsb(),
                },
            },
            MidiBankEvent {
                frame: self.frame,
                channel: self.channel,
                sequence: base_sequence.saturating_add(2),
                kind: MidiBankEventKind::ProgramChange {
                    program: self.address.program(),
                },
            },
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelayBufferPolicy {
    pub settle_delay_frames: u64,
    pub max_pending_per_channel: usize,
    pub strict_complete_triplet: bool,
    pub deduplicate_same_address: bool,
}

impl DelayBufferPolicy {
    pub fn default_policy() -> Self {
        Self {
            settle_delay_frames: 0,
            max_pending_per_channel: DEFAULT_MAX_PENDING_PER_CHANNEL,
            strict_complete_triplet: true,
            deduplicate_same_address: false,
        }
    }

    pub fn validate(self) -> Result<(), BankSelectError> {
        if self.settle_delay_frames > MAX_SETTLE_DELAY_FRAMES {
            return Err(BankSelectError::InvalidSettleDelay {
                frames: self.settle_delay_frames,
                max_frames: MAX_SETTLE_DELAY_FRAMES,
            });
        }
        if self.max_pending_per_channel == 0 {
            return Err(BankSelectError::InvalidPendingCapacity {
                capacity: self.max_pending_per_channel,
            });
        }
        Ok(())
    }
}

impl Default for DelayBufferPolicy {
    fn default() -> Self {
        Self::default_policy()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChannelBankState {
    pub last_msb: Option<u8>,
    pub last_lsb: Option<u8>,
    pub active_address: Option<BankAddress>,
    pub last_switch_frame: Option<u64>,
    pub last_event_frame: Option<u64>,
    pub switch_count: u64,
    pub deduplicated_count: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BankSelectReport {
    pub emitted_events: Vec<MidiBankEvent>,
    pub emitted_triplets: Vec<AtomicBankTriplet>,
    pub delayed_event_count: usize,
    pub deduplicated_triplet_count: usize,
    pub reordered_event_count: usize,
    pub active_channels: BTreeSet<u8>,
}

pub fn sort_events_atomically(
    events: &[MidiBankEvent],
) -> Result<Vec<MidiBankEvent>, BankSelectError> {
    if events.is_empty() {
        return Err(BankSelectError::EmptyEventBatch);
    }
    for event in events {
        event.validate()?;
    }
    let mut sorted = events.to_vec();
    sorted.sort_by_key(|event| event.sort_key());
    Ok(sorted)
}

fn count_reordered(original: &[MidiBankEvent], sorted: &[MidiBankEvent]) -> usize {
    let mut count = 0usize;
    for (orig, curr) in original.iter().zip(sorted.iter()) {
        if orig != curr {
            count += 1;
        }
    }
    count
}

#[derive(Debug, Clone)]
pub struct BankSelectSequencer {
    policy: DelayBufferPolicy,
    channels: BTreeMap<u8, ChannelBankState>,
    deferred_events: BTreeMap<u8, Vec<MidiBankEvent>>,
    next_sequence: u64,
}

impl BankSelectSequencer {
    pub fn new(policy: DelayBufferPolicy) -> Result<Self, BankSelectError> {
        policy.validate()?;
        Ok(Self {
            policy,
            channels: BTreeMap::new(),
            deferred_events: BTreeMap::new(),
            next_sequence: 0,
        })
    }

    pub fn policy(&self) -> DelayBufferPolicy {
        self.policy
    }

    pub fn channel_state(&self, channel: u8) -> Option<&ChannelBankState> {
        self.channels.get(&channel)
    }

    pub fn active_channels(&self) -> BTreeSet<u8> {
        self.channels.keys().copied().collect()
    }

    pub fn pending_count(&self, channel: u8) -> usize {
        self.deferred_events.get(&channel).map_or(0, Vec::len)
    }

    pub fn total_pending_count(&self) -> usize {
        self.deferred_events.values().map(Vec::len).sum()
    }

    pub fn reset(&mut self) {
        self.channels.clear();
        self.deferred_events.clear();
        self.next_sequence = 0;
    }

    pub fn reset_channel(&mut self, channel: u8) {
        self.channels.remove(&channel);
        self.deferred_events.remove(&channel);
    }

    pub fn enqueue_triplet(&mut self, triplet: AtomicBankTriplet) -> Result<bool, BankSelectError> {
        validate_channel(triplet.channel)?;
        if self.policy.deduplicate_same_address
            && let Some(state) = self.channels.get(&triplet.channel)
            && state.active_address == Some(triplet.address)
        {
            let entry = self.channels.entry(triplet.channel).or_default();
            entry.deduplicated_count = entry.deduplicated_count.saturating_add(1);
            return Ok(false);
        }

        let current_len = self.pending_count(triplet.channel);
        if current_len.saturating_add(3) > self.policy.max_pending_per_channel {
            return Err(BankSelectError::BufferOverflow {
                channel: triplet.channel,
                capacity: self.policy.max_pending_per_channel,
            });
        }

        let events = triplet.emit_events(self.next_sequence);
        self.next_sequence = self.next_sequence.saturating_add(3);
        let queue = self.deferred_events.entry(triplet.channel).or_default();
        for event in events {
            queue.push(event);
        }
        self.channels.entry(triplet.channel).or_default();
        Ok(true)
    }

    pub fn push_event(&mut self, event: MidiBankEvent) -> Result<(), BankSelectError> {
        event.validate()?;
        if let Some(state) = self.channels.get(&event.channel)
            && let Some(previous) = state.last_event_frame
            && event.frame < previous
        {
            return Err(BankSelectError::TimestampRegression {
                channel: event.channel,
                previous,
                current: event.frame,
            });
        }
        let current_len = self.pending_count(event.channel);
        if current_len >= self.policy.max_pending_per_channel {
            return Err(BankSelectError::BufferOverflow {
                channel: event.channel,
                capacity: self.policy.max_pending_per_channel,
            });
        }
        let queue = self.deferred_events.entry(event.channel).or_default();
        queue.push(event);
        let state = self.channels.entry(event.channel).or_default();
        state.last_event_frame = Some(event.frame);
        Ok(())
    }

    pub fn flush_channel(
        &mut self,
        channel: u8,
        current_frame: u64,
    ) -> Result<BankSelectReport, BankSelectError> {
        validate_channel(channel)?;
        let Some(raw_events) = self.deferred_events.remove(&channel) else {
            return Ok(BankSelectReport::default());
        };
        if raw_events.is_empty() {
            return Ok(BankSelectReport::default());
        }

        let mut sorted = raw_events.clone();
        sorted.sort_by_key(|event| event.sort_key());
        let reordered_event_count = count_reordered(&raw_events, &sorted);

        let mut remaining = Vec::new();
        let mut emitted_events = Vec::new();
        let mut emitted_triplets = Vec::new();
        let mut delayed_event_count = 0usize;
        let mut deduplicated_triplet_count = 0usize;

        let state = self.channels.entry(channel).or_default();

        for mut event in sorted {
            if event.frame > current_frame {
                remaining.push(event);
                continue;
            }

            match event.kind {
                MidiBankEventKind::ControlChange {
                    controller: CC_BANK_MSB,
                    value,
                } => {
                    state.last_msb = Some(value);
                    emitted_events.push(event);
                }
                MidiBankEventKind::ControlChange {
                    controller: CC_BANK_LSB,
                    value,
                } => {
                    state.last_lsb = Some(value);
                    emitted_events.push(event);
                }
                MidiBankEventKind::ProgramChange { program } => {
                    let missing_msb = state.last_msb.is_none();
                    let missing_lsb = state.last_lsb.is_none();
                    if self.policy.strict_complete_triplet && (missing_msb || missing_lsb) {
                        return Err(BankSelectError::IncompleteTriplet {
                            channel,
                            missing_msb,
                            missing_lsb,
                            missing_program: false,
                        });
                    }
                    let msb = state.last_msb.unwrap_or(0);
                    let lsb = state.last_lsb.unwrap_or(0);
                    let address = BankAddress::new(msb, lsb, program)?;
                    if self.policy.deduplicate_same_address && state.active_address == Some(address)
                    {
                        deduplicated_triplet_count += 1;
                        state.deduplicated_count = state.deduplicated_count.saturating_add(1);
                        continue;
                    }
                    state.active_address = Some(address);
                    state.last_switch_frame = Some(event.frame);
                    state.switch_count = state.switch_count.saturating_add(1);
                    emitted_triplets.push(AtomicBankTriplet {
                        frame: event.frame,
                        channel,
                        address,
                    });
                    emitted_events.push(event);
                }
                _ => {
                    if self.policy.settle_delay_frames > 0
                        && let Some(switch_frame) = state.last_switch_frame
                    {
                        let settle_frame =
                            compute_settle_frame(switch_frame, self.policy.settle_delay_frames)?;
                        if event.frame < settle_frame {
                            event.frame = settle_frame;
                            delayed_event_count += 1;
                        }
                    }
                    if event.frame > current_frame {
                        remaining.push(event);
                    } else {
                        emitted_events.push(event);
                    }
                }
            }
        }

        if !remaining.is_empty() {
            self.deferred_events.insert(channel, remaining);
        }

        let mut active_channels = BTreeSet::new();
        if !emitted_events.is_empty() {
            active_channels.insert(channel);
        }

        Ok(BankSelectReport {
            emitted_events,
            emitted_triplets,
            delayed_event_count,
            deduplicated_triplet_count,
            reordered_event_count,
            active_channels,
        })
    }

    pub fn flush_all(&mut self, current_frame: u64) -> Result<BankSelectReport, BankSelectError> {
        let channel_keys: Vec<u8> = self.deferred_events.keys().copied().collect();
        let mut combined = BankSelectReport::default();

        for channel in channel_keys {
            let report = self.flush_channel(channel, current_frame)?;
            combined.emitted_events.extend(report.emitted_events);
            combined.emitted_triplets.extend(report.emitted_triplets);
            combined.delayed_event_count += report.delayed_event_count;
            combined.deduplicated_triplet_count += report.deduplicated_triplet_count;
            combined.reordered_event_count += report.reordered_event_count;
            combined.active_channels.extend(report.active_channels);
        }

        combined
            .emitted_events
            .sort_by_key(|event| event.sort_key());
        Ok(combined)
    }
}

pub fn apply_settle_delay(
    events: &[MidiBankEvent],
    settle_delay_frames: u64,
) -> Result<BankSelectReport, BankSelectError> {
    if events.is_empty() {
        return Err(BankSelectError::EmptyEventBatch);
    }
    let policy = DelayBufferPolicy {
        settle_delay_frames,
        max_pending_per_channel: events.len().saturating_add(3),
        strict_complete_triplet: false,
        deduplicate_same_address: false,
    };
    let mut sequencer = BankSelectSequencer::new(policy)?;
    let mut max_frame = 0u64;
    for event in events {
        event.validate()?;
        if event.frame > max_frame {
            max_frame = event.frame;
        }
        let queue = sequencer.deferred_events.entry(event.channel).or_default();
        queue.push(*event);
        sequencer.channels.entry(event.channel).or_default();
    }
    let flush_horizon = compute_settle_frame(max_frame, settle_delay_frames)?;
    sequencer.flush_all(flush_horizon)
}

#[cfg(test)]
mod tests;
