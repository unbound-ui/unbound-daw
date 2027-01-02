use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiChaseError {
    ChannelOutOfRange(u8),
    ControllerOutOfRange(u8),
    DataValueOutOfRange(u8),
    ProgramOutOfRange(u8),
    PitchBendOutOfRange(i16),
    TimelineLimitExceeded { max: usize, actual: usize },
    EmittedMessageLimitExceeded { max: usize, actual: usize },
    DuplicateSequenceAtTick { tick: u64, sequence: u64 },
    TargetTickOutOfBounds { target: u64, max_allowed: u64 },
    InvalidPolicy(String),
}

impl fmt::Display for MidiChaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChannelOutOfRange(ch) => {
                write!(f, "MIDI 通道编号超出有效范围 0..=15：{ch}")
            }
            Self::ControllerOutOfRange(cc) => {
                write!(f, "MIDI 控制器编号超出有效范围 0..=127：{cc}")
            }
            Self::DataValueOutOfRange(val) => {
                write!(f, "MIDI 数据值超出有效范围 0..=127：{val}")
            }
            Self::ProgramOutOfRange(pgm) => {
                write!(f, "MIDI 程序号超出有效范围 0..=127：{pgm}")
            }
            Self::PitchBendOutOfRange(bend) => {
                write!(f, "MIDI 弯音值超出有效范围 -8192..=8191：{bend}")
            }
            Self::TimelineLimitExceeded { max, actual } => {
                write!(f, "事件时间线数量超过上限 {max}，当前为 {actual}")
            }
            Self::EmittedMessageLimitExceeded { max, actual } => {
                write!(f, "追赶输出消息数量超过上限 {max}，当前为 {actual}")
            }
            Self::DuplicateSequenceAtTick { tick, sequence } => {
                write!(f, "时间刻 {tick} 存在重复的事件序号：{sequence}")
            }
            Self::TargetTickOutOfBounds {
                target,
                max_allowed,
            } => {
                write!(f, "跳转目标时间刻 {target} 超出允许上限 {max_allowed}")
            }
            Self::InvalidPolicy(reason) => {
                write!(f, "MIDI 追赶策略配置无效：{reason}")
            }
        }
    }
}

impl Error for MidiChaseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(channel: u8) -> Result<Self, MidiChaseError> {
        if channel > 15 {
            return Err(MidiChaseError::ChannelOutOfRange(channel));
        }
        Ok(Self(channel))
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiData7(u8);

impl MidiData7 {
    pub fn new_data(value: u8) -> Result<Self, MidiChaseError> {
        if value > 127 {
            return Err(MidiChaseError::DataValueOutOfRange(value));
        }
        Ok(Self(value))
    }

    pub fn new_controller(controller: u8) -> Result<Self, MidiChaseError> {
        if controller > 127 {
            return Err(MidiChaseError::ControllerOutOfRange(controller));
        }
        Ok(Self(controller))
    }

    pub fn new_program(program: u8) -> Result<Self, MidiChaseError> {
        if program > 127 {
            return Err(MidiChaseError::ProgramOutOfRange(program));
        }
        Ok(Self(program))
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchBend14(i16);

impl PitchBend14 {
    pub fn new(value: i16) -> Result<Self, MidiChaseError> {
        if !(-8192..=8191).contains(&value) {
            return Err(MidiChaseError::PitchBendOutOfRange(value));
        }
        Ok(Self(value))
    }

    pub fn center() -> Self {
        Self(0)
    }

    pub fn value(self) -> i16 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChaseEventPayload {
    ControlChange {
        controller: MidiData7,
        value: MidiData7,
    },
    PitchBend(PitchBend14),
    ProgramChange(MidiData7),
    ChannelPressure(MidiData7),
    ResetAllControllers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiChaseEvent {
    pub tick: u64,
    pub sequence: u64,
    pub channel: MidiChannel,
    pub payload: ChaseEventPayload,
}

impl MidiChaseEvent {
    pub fn control_change(
        tick: u64,
        sequence: u64,
        channel: u8,
        controller: u8,
        value: u8,
    ) -> Result<Self, MidiChaseError> {
        Ok(Self {
            tick,
            sequence,
            channel: MidiChannel::new(channel)?,
            payload: ChaseEventPayload::ControlChange {
                controller: MidiData7::new_controller(controller)?,
                value: MidiData7::new_data(value)?,
            },
        })
    }

    pub fn pitch_bend(
        tick: u64,
        sequence: u64,
        channel: u8,
        bend: i16,
    ) -> Result<Self, MidiChaseError> {
        Ok(Self {
            tick,
            sequence,
            channel: MidiChannel::new(channel)?,
            payload: ChaseEventPayload::PitchBend(PitchBend14::new(bend)?),
        })
    }

    pub fn program_change(
        tick: u64,
        sequence: u64,
        channel: u8,
        program: u8,
    ) -> Result<Self, MidiChaseError> {
        Ok(Self {
            tick,
            sequence,
            channel: MidiChannel::new(channel)?,
            payload: ChaseEventPayload::ProgramChange(MidiData7::new_program(program)?),
        })
    }

    pub fn channel_pressure(
        tick: u64,
        sequence: u64,
        channel: u8,
        pressure: u8,
    ) -> Result<Self, MidiChaseError> {
        Ok(Self {
            tick,
            sequence,
            channel: MidiChannel::new(channel)?,
            payload: ChaseEventPayload::ChannelPressure(MidiData7::new_data(pressure)?),
        })
    }

    pub fn reset_all_controllers(
        tick: u64,
        sequence: u64,
        channel: u8,
    ) -> Result<Self, MidiChaseError> {
        Ok(Self {
            tick,
            sequence,
            channel: MidiChannel::new(channel)?,
            payload: ChaseEventPayload::ResetAllControllers,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChasePolicy {
    pub chase_control_changes: bool,
    pub chase_pitch_bend: bool,
    pub chase_program_change: bool,
    pub chase_channel_pressure: bool,
    pub include_target_tick: bool,
    pub reset_clears_control_changes: bool,
    pub preserve_bank_select_on_reset: bool,
    pub preserve_volume_pan_on_reset: bool,
    pub preserve_program_on_reset: bool,
    pub excluded_controllers: BTreeSet<u8>,
    pub max_emitted_messages: usize,
    pub max_timeline_events: usize,
    pub max_allowed_tick: u64,
}

impl ChasePolicy {
    pub fn default_playback_jump() -> Self {
        let mut excluded_controllers = BTreeSet::new();
        excluded_controllers.insert(120);
        excluded_controllers.insert(123);
        Self {
            chase_control_changes: true,
            chase_pitch_bend: true,
            chase_program_change: true,
            chase_channel_pressure: true,
            include_target_tick: true,
            reset_clears_control_changes: true,
            preserve_bank_select_on_reset: true,
            preserve_volume_pan_on_reset: true,
            preserve_program_on_reset: true,
            excluded_controllers,
            max_emitted_messages: 4096,
            max_timeline_events: 100_000,
            max_allowed_tick: u64::MAX / 2,
        }
    }

    pub fn validate(&self) -> Result<(), MidiChaseError> {
        if self.max_emitted_messages == 0 {
            return Err(MidiChaseError::InvalidPolicy(
                "最大输出消息数必须大于 0".to_string(),
            ));
        }
        if self.max_timeline_events == 0 {
            return Err(MidiChaseError::InvalidPolicy(
                "最大时间线事件数必须大于 0".to_string(),
            ));
        }
        for cc in &self.excluded_controllers {
            if *cc > 127 {
                return Err(MidiChaseError::ControllerOutOfRange(*cc));
            }
        }
        Ok(())
    }

    fn is_controller_preserved_on_reset(&self, controller: u8) -> bool {
        if self.preserve_bank_select_on_reset && (controller == 0 || controller == 32) {
            return true;
        }
        if self.preserve_volume_pan_on_reset && (controller == 7 || controller == 10) {
            return true;
        }
        false
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChasedMessageKind {
    BankSelectMsb(u8),
    BankSelectLsb(u8),
    ProgramChange(u8),
    ControlChange { controller: u8, value: u8 },
    PitchBend(i16),
    ChannelPressure(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChasedMessage {
    pub channel: u8,
    pub kind: ChasedMessageKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChannelChaseState {
    pub control_changes: BTreeMap<u8, u8>,
    pub pitch_bend: Option<i16>,
    pub program: Option<u8>,
    pub channel_pressure: Option<u8>,
    pub last_event_tick: Option<u64>,
    pub last_sequence: Option<u64>,
}

impl ChannelChaseState {
    pub fn is_empty(&self) -> bool {
        self.control_changes.is_empty()
            && self.pitch_bend.is_none()
            && self.program.is_none()
            && self.channel_pressure.is_none()
    }

    pub fn message_count(&self) -> usize {
        self.control_changes.len()
            + usize::from(self.pitch_bend.is_some())
            + usize::from(self.program.is_some())
            + usize::from(self.channel_pressure.is_some())
    }

    fn append_ordered_messages(&self, channel: u8, out: &mut Vec<ChasedMessage>) {
        if let Some(msb) = self.control_changes.get(&0) {
            out.push(ChasedMessage {
                channel,
                kind: ChasedMessageKind::BankSelectMsb(*msb),
            });
        }
        if let Some(lsb) = self.control_changes.get(&32) {
            out.push(ChasedMessage {
                channel,
                kind: ChasedMessageKind::BankSelectLsb(*lsb),
            });
        }
        if let Some(pgm) = self.program {
            out.push(ChasedMessage {
                channel,
                kind: ChasedMessageKind::ProgramChange(pgm),
            });
        }
        for (controller, value) in &self.control_changes {
            if *controller == 0 || *controller == 32 {
                continue;
            }
            out.push(ChasedMessage {
                channel,
                kind: ChasedMessageKind::ControlChange {
                    controller: *controller,
                    value: *value,
                },
            });
        }
        if let Some(bend) = self.pitch_bend {
            out.push(ChasedMessage {
                channel,
                kind: ChasedMessageKind::PitchBend(bend),
            });
        }
        if let Some(pressure) = self.channel_pressure {
            out.push(ChasedMessage {
                channel,
                kind: ChasedMessageKind::ChannelPressure(pressure),
            });
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiChaseSnapshot {
    pub target_tick: u64,
    pub channels: BTreeMap<u8, ChannelChaseState>,
    pub processed_events: usize,
    pub skipped_events: usize,
    pub reset_events: usize,
}

impl MidiChaseSnapshot {
    pub fn total_message_count(&self) -> usize {
        self.channels
            .values()
            .map(ChannelChaseState::message_count)
            .sum()
    }

    pub fn to_ordered_messages(&self) -> Vec<ChasedMessage> {
        let mut out = Vec::with_capacity(self.total_message_count());
        for (channel, state) in &self.channels {
            state.append_ordered_messages(*channel, &mut out);
        }
        out
    }

    pub fn channel_state(&self, channel: u8) -> Option<&ChannelChaseState> {
        self.channels.get(&channel)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpDeltaReport {
    pub from_tick: u64,
    pub to_tick: u64,
    pub is_backward_jump: bool,
    pub delta_messages: Vec<ChasedMessage>,
    pub cleared_controllers: BTreeMap<u8, BTreeSet<u8>>,
    pub reset_pitch_bend_channels: BTreeSet<u8>,
    pub reset_pressure_channels: BTreeSet<u8>,
    pub target_snapshot: MidiChaseSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiChaseTimeline {
    events: Vec<MidiChaseEvent>,
}

impl MidiChaseTimeline {
    pub fn from_events(
        mut events: Vec<MidiChaseEvent>,
        policy: &ChasePolicy,
    ) -> Result<Self, MidiChaseError> {
        policy.validate()?;
        if events.len() > policy.max_timeline_events {
            return Err(MidiChaseError::TimelineLimitExceeded {
                max: policy.max_timeline_events,
                actual: events.len(),
            });
        }
        events.sort_by_key(|ev| (ev.tick, ev.sequence, ev.channel.value()));
        for pair in events.windows(2) {
            if let [left, right] = pair {
                if left.tick == right.tick && left.sequence == right.sequence {
                    return Err(MidiChaseError::DuplicateSequenceAtTick {
                        tick: left.tick,
                        sequence: left.sequence,
                    });
                }
            }
        }
        Ok(Self { events })
    }

    pub fn events(&self) -> &[MidiChaseEvent] {
        &self.events
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn rebuild_snapshot_at(
        &self,
        target_tick: u64,
        policy: &ChasePolicy,
    ) -> Result<MidiChaseSnapshot, MidiChaseError> {
        policy.validate()?;
        if target_tick > policy.max_allowed_tick {
            return Err(MidiChaseError::TargetTickOutOfBounds {
                target: target_tick,
                max_allowed: policy.max_allowed_tick,
            });
        }

        let mut channels: BTreeMap<u8, ChannelChaseState> = BTreeMap::new();
        let mut processed_events: usize = 0;
        let mut skipped_events: usize = 0;
        let mut reset_events: usize = 0;

        for event in &self.events {
            let within_target = if policy.include_target_tick {
                event.tick <= target_tick
            } else {
                event.tick < target_tick
            };
            if !within_target {
                break;
            }

            let ch = event.channel.value();
            match event.payload {
                ChaseEventPayload::ControlChange { controller, value } => {
                    let cc = controller.value();
                    if !policy.chase_control_changes || policy.excluded_controllers.contains(&cc) {
                        skipped_events = skipped_events.saturating_add(1);
                        continue;
                    }
                    let state = channels.entry(ch).or_default();
                    state.control_changes.insert(cc, value.value());
                    state.last_event_tick = Some(event.tick);
                    state.last_sequence = Some(event.sequence);
                    processed_events = processed_events.saturating_add(1);
                }
                ChaseEventPayload::PitchBend(bend) => {
                    if !policy.chase_pitch_bend {
                        skipped_events = skipped_events.saturating_add(1);
                        continue;
                    }
                    let state = channels.entry(ch).or_default();
                    state.pitch_bend = Some(bend.value());
                    state.last_event_tick = Some(event.tick);
                    state.last_sequence = Some(event.sequence);
                    processed_events = processed_events.saturating_add(1);
                }
                ChaseEventPayload::ProgramChange(pgm) => {
                    if !policy.chase_program_change {
                        skipped_events = skipped_events.saturating_add(1);
                        continue;
                    }
                    let state = channels.entry(ch).or_default();
                    state.program = Some(pgm.value());
                    state.last_event_tick = Some(event.tick);
                    state.last_sequence = Some(event.sequence);
                    processed_events = processed_events.saturating_add(1);
                }
                ChaseEventPayload::ChannelPressure(pressure) => {
                    if !policy.chase_channel_pressure {
                        skipped_events = skipped_events.saturating_add(1);
                        continue;
                    }
                    let state = channels.entry(ch).or_default();
                    state.channel_pressure = Some(pressure.value());
                    state.last_event_tick = Some(event.tick);
                    state.last_sequence = Some(event.sequence);
                    processed_events = processed_events.saturating_add(1);
                }
                ChaseEventPayload::ResetAllControllers => {
                    reset_events = reset_events.saturating_add(1);
                    let state = channels.entry(ch).or_default();
                    if policy.reset_clears_control_changes {
                        state
                            .control_changes
                            .retain(|cc, _| policy.is_controller_preserved_on_reset(*cc));
                    }
                    state.pitch_bend = Some(PitchBend14::center().value());
                    state.channel_pressure = None;
                    if !policy.preserve_program_on_reset {
                        state.program = None;
                    }
                    state.last_event_tick = Some(event.tick);
                    state.last_sequence = Some(event.sequence);
                    processed_events = processed_events.saturating_add(1);
                }
            }
        }

        channels.retain(|_, state| !state.is_empty());

        let snapshot = MidiChaseSnapshot {
            target_tick,
            channels,
            processed_events,
            skipped_events,
            reset_events,
        };
        let total = snapshot.total_message_count();
        if total > policy.max_emitted_messages {
            return Err(MidiChaseError::EmittedMessageLimitExceeded {
                max: policy.max_emitted_messages,
                actual: total,
            });
        }
        Ok(snapshot)
    }

    pub fn rebuild_jump_delta(
        &self,
        previous: &MidiChaseSnapshot,
        target_tick: u64,
        policy: &ChasePolicy,
    ) -> Result<JumpDeltaReport, MidiChaseError> {
        let target_snapshot = self.rebuild_snapshot_at(target_tick, policy)?;
        let mut all_channels: BTreeSet<u8> = BTreeSet::new();
        for ch in previous.channels.keys() {
            all_channels.insert(*ch);
        }
        for ch in target_snapshot.channels.keys() {
            all_channels.insert(*ch);
        }

        let mut delta_messages = Vec::new();
        let mut cleared_controllers: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();
        let mut reset_pitch_bend_channels: BTreeSet<u8> = BTreeSet::new();
        let mut reset_pressure_channels: BTreeSet<u8> = BTreeSet::new();

        for ch in all_channels {
            let prev_state = previous.channels.get(&ch);
            let next_state = target_snapshot.channels.get(&ch);

            let prev_cc_0 = prev_state.and_then(|s| s.control_changes.get(&0)).copied();
            let next_cc_0 = next_state.and_then(|s| s.control_changes.get(&0)).copied();
            if next_cc_0 != prev_cc_0 {
                if let Some(val) = next_cc_0 {
                    delta_messages.push(ChasedMessage {
                        channel: ch,
                        kind: ChasedMessageKind::BankSelectMsb(val),
                    });
                } else {
                    cleared_controllers.entry(ch).or_default().insert(0);
                }
            }

            let prev_cc_32 = prev_state.and_then(|s| s.control_changes.get(&32)).copied();
            let next_cc_32 = next_state.and_then(|s| s.control_changes.get(&32)).copied();
            if next_cc_32 != prev_cc_32 {
                if let Some(val) = next_cc_32 {
                    delta_messages.push(ChasedMessage {
                        channel: ch,
                        kind: ChasedMessageKind::BankSelectLsb(val),
                    });
                } else {
                    cleared_controllers.entry(ch).or_default().insert(32);
                }
            }

            let prev_pgm = prev_state.and_then(|s| s.program);
            let next_pgm = next_state.and_then(|s| s.program);
            if next_pgm != prev_pgm {
                if let Some(pgm) = next_pgm {
                    delta_messages.push(ChasedMessage {
                        channel: ch,
                        kind: ChasedMessageKind::ProgramChange(pgm),
                    });
                }
            }

            if let Some(prev) = prev_state {
                for cc in prev.control_changes.keys() {
                    if *cc == 0 || *cc == 32 {
                        continue;
                    }
                    let present_in_next = next_state
                        .map(|s| s.control_changes.contains_key(cc))
                        .unwrap_or(false);
                    if !present_in_next {
                        cleared_controllers.entry(ch).or_default().insert(*cc);
                    }
                }
            }

            if let Some(next) = next_state {
                for (cc, val) in &next.control_changes {
                    if *cc == 0 || *cc == 32 {
                        continue;
                    }
                    let prev_val = prev_state.and_then(|s| s.control_changes.get(cc)).copied();
                    if prev_val != Some(*val) {
                        delta_messages.push(ChasedMessage {
                            channel: ch,
                            kind: ChasedMessageKind::ControlChange {
                                controller: *cc,
                                value: *val,
                            },
                        });
                    }
                }
            }

            let prev_bend = prev_state.and_then(|s| s.pitch_bend);
            let next_bend = next_state.and_then(|s| s.pitch_bend);
            if next_bend != prev_bend {
                if let Some(bend) = next_bend {
                    delta_messages.push(ChasedMessage {
                        channel: ch,
                        kind: ChasedMessageKind::PitchBend(bend),
                    });
                } else {
                    reset_pitch_bend_channels.insert(ch);
                    delta_messages.push(ChasedMessage {
                        channel: ch,
                        kind: ChasedMessageKind::PitchBend(PitchBend14::center().value()),
                    });
                }
            }

            let prev_pressure = prev_state.and_then(|s| s.channel_pressure);
            let next_pressure = next_state.and_then(|s| s.channel_pressure);
            if next_pressure != prev_pressure {
                if let Some(pressure) = next_pressure {
                    delta_messages.push(ChasedMessage {
                        channel: ch,
                        kind: ChasedMessageKind::ChannelPressure(pressure),
                    });
                } else {
                    reset_pressure_channels.insert(ch);
                    delta_messages.push(ChasedMessage {
                        channel: ch,
                        kind: ChasedMessageKind::ChannelPressure(0),
                    });
                }
            }
        }

        if delta_messages.len() > policy.max_emitted_messages {
            return Err(MidiChaseError::EmittedMessageLimitExceeded {
                max: policy.max_emitted_messages,
                actual: delta_messages.len(),
            });
        }

        Ok(JumpDeltaReport {
            from_tick: previous.target_tick,
            to_tick: target_tick,
            is_backward_jump: target_tick < previous.target_tick,
            delta_messages,
            cleared_controllers,
            reset_pitch_bend_channels,
            reset_pressure_channels,
            target_snapshot,
        })
    }
}

#[cfg(test)]
mod tests;
