use std::error::Error;
use std::fmt;

const MIDI_CHANNEL_COUNT: usize = 16;
const MIDI_NOTE_COUNT: usize = 128;
const MAX_MIDI_DATA: u8 = 127;
const MIN_PITCH_BEND: i16 = -8192;
const MAX_PITCH_BEND: i16 = 8191;

const CC_MOD_WHEEL: u8 = 1;
const CC_SUSTAIN: u8 = 64;
const CC_SOSTENUTO: u8 = 66;
const CC_ALL_SOUND_OFF: u8 = 120;
const CC_RESET_ALL_CONTROLLERS: u8 = 121;
const CC_ALL_NOTES_OFF: u8 = 123;

const DEFAULT_STUCK_TIMEOUT_MS: u64 = 15_000;
const DEFAULT_SUSTAIN_GRACE_MS: u64 = 5_000;
const DEFAULT_MAX_EVENTS_PER_FRAME: usize = 32;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanicGuardError {
    InvalidChannel { channel: u8 },
    InvalidNote { note: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidController { controller: u8 },
    InvalidControllerValue { value: u8 },
    InvalidPitchBend { value: i16 },
    InvalidTimeout { timeout_ms: u64 },
    InvalidFrameBudget { max_events: usize },
    TimestampRegression { previous_ms: u64, current_ms: u64 },
    InvalidChannelMask { mask: u16 },
    EmptyResetPlan,
}

impl fmt::Display for PanicGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道号无效：{}，有效范围为 0 到 15", channel)
            }
            Self::InvalidNote { note } => {
                write!(f, "MIDI 音符号无效：{}，有效范围为 0 到 127", note)
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度值无效：{}，有效范围为 0 到 127", velocity)
            }
            Self::InvalidController { controller } => {
                write!(
                    f,
                    "MIDI 控制器编号无效：{}，有效范围为 0 到 127",
                    controller
                )
            }
            Self::InvalidControllerValue { value } => {
                write!(f, "MIDI 控制器数值无效：{}，有效范围为 0 到 127", value)
            }
            Self::InvalidPitchBend { value } => {
                write!(
                    f,
                    "弯音值超出有效范围：{}，应介于 -8192 与 8191 之间",
                    value
                )
            }
            Self::InvalidTimeout { timeout_ms } => {
                write!(f, "挂音判定超时阈值无效：{} 毫秒，必须大于 0", timeout_ms)
            }
            Self::InvalidFrameBudget { max_events } => {
                write!(f, "单帧复位事件上限无效：{}，必须大于 0", max_events)
            }
            Self::TimestampRegression {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "时间戳发生倒退：上一时刻 {} 毫秒，当前时刻 {} 毫秒",
                previous_ms, current_ms
            ),
            Self::InvalidChannelMask { mask } => {
                write!(
                    f,
                    "目标通道掩码为空（0x{:04X}），至少需要选择 1 个通道",
                    mask
                )
            }
            Self::EmptyResetPlan => write!(f, "复位分帧计划为空，无法推进发帧"),
        }
    }
}

impl Error for PanicGuardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanicGuardConfig {
    pub stuck_timeout_ms: u64,
    pub sustain_grace_ms: u64,
    pub max_events_per_frame: usize,
    pub emit_per_note_off: bool,
    pub emit_all_sound_off: bool,
    pub emit_reset_controllers: bool,
    pub include_sustain_held_as_stuck: bool,
}

impl Default for PanicGuardConfig {
    fn default() -> Self {
        Self {
            stuck_timeout_ms: DEFAULT_STUCK_TIMEOUT_MS,
            sustain_grace_ms: DEFAULT_SUSTAIN_GRACE_MS,
            max_events_per_frame: DEFAULT_MAX_EVENTS_PER_FRAME,
            emit_per_note_off: true,
            emit_all_sound_off: true,
            emit_reset_controllers: true,
            include_sustain_held_as_stuck: true,
        }
    }
}

impl PanicGuardConfig {
    pub fn validate(&self) -> Result<(), PanicGuardError> {
        if self.stuck_timeout_ms == 0 {
            return Err(PanicGuardError::InvalidTimeout {
                timeout_ms: self.stuck_timeout_ms,
            });
        }
        if self.max_events_per_frame == 0 {
            return Err(PanicGuardError::InvalidFrameBudget {
                max_events: self.max_events_per_frame,
            });
        }
        Ok(())
    }

    pub fn with_stuck_timeout_ms(mut self, timeout_ms: u64) -> Self {
        self.stuck_timeout_ms = timeout_ms;
        self
    }

    pub fn with_sustain_grace_ms(mut self, grace_ms: u64) -> Self {
        self.sustain_grace_ms = grace_ms;
        self
    }

    pub fn with_max_events_per_frame(mut self, max_events: usize) -> Self {
        self.max_events_per_frame = max_events;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetReason {
    ManualPanic,
    StuckTimeout,
    DisconnectRecovery,
    TransportStop,
    ChannelOverflow,
}

impl ResetReason {
    fn code(self) -> u8 {
        match self {
            Self::ManualPanic => 1,
            Self::StuckTimeout => 2,
            Self::DisconnectRecovery => 3,
            Self::TransportStop => 4,
            Self::ChannelOverflow => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanicMessageKind {
    NoteOff { note: u8, velocity: u8 },
    ControlChange { controller: u8, value: u8 },
    PitchBendCenter,
    ChannelPressureZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanicMidiEvent {
    pub channel: u8,
    pub kind: PanicMessageKind,
    pub frame_index: usize,
    pub reason: ResetReason,
}

impl PanicMidiEvent {
    pub fn to_status_bytes(&self) -> [u8; 3] {
        let ch = self.channel & 0x0F;
        match self.kind {
            PanicMessageKind::NoteOff { note, velocity } => {
                [0x80 | ch, note & 0x7F, velocity & 0x7F]
            }
            PanicMessageKind::ControlChange { controller, value } => {
                [0xB0 | ch, controller & 0x7F, value & 0x7F]
            }
            PanicMessageKind::PitchBendCenter => [0xE0 | ch, 0x00, 0x40],
            PanicMessageKind::ChannelPressureZero => [0xD0 | ch, 0x00, 0x00],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteSlot {
    pub active: bool,
    pub velocity: u8,
    pub started_at_ms: u64,
    pub retrigger_count: u32,
    pub latched_by_sustain: bool,
}

impl Default for NoteSlot {
    fn default() -> Self {
        Self {
            active: false,
            velocity: 0,
            started_at_ms: 0,
            retrigger_count: 0,
            latched_by_sustain: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelState {
    notes: [NoteSlot; MIDI_NOTE_COUNT],
    pub sustain_down: bool,
    pub sustain_pressed_at_ms: Option<u64>,
    pub sostenuto_down: bool,
    pub mod_wheel: u8,
    pub pitch_bend: i16,
    pub channel_pressure: u8,
    pub active_note_count: usize,
    pub sustained_note_count: usize,
}

impl Default for ChannelState {
    fn default() -> Self {
        Self {
            notes: [NoteSlot::default(); MIDI_NOTE_COUNT],
            sustain_down: false,
            sustain_pressed_at_ms: None,
            sostenuto_down: false,
            mod_wheel: 0,
            pitch_bend: 0,
            channel_pressure: 0,
            active_note_count: 0,
            sustained_note_count: 0,
        }
    }
}

impl ChannelState {
    pub fn note_slot(&self, note: u8) -> Result<&NoteSlot, PanicGuardError> {
        let idx = validate_note(note)?;
        Ok(&self.notes[idx])
    }

    pub fn clear_notes(&mut self) -> usize {
        let mut cleared = 0usize;
        for slot in &mut self.notes {
            if slot.active || slot.latched_by_sustain {
                cleared = cleared.saturating_add(1);
                *slot = NoteSlot::default();
            }
        }
        self.active_note_count = 0;
        self.sustained_note_count = 0;
        cleared
    }

    pub fn clear_all(&mut self) -> usize {
        let cleared = self.clear_notes();
        self.sustain_down = false;
        self.sustain_pressed_at_ms = None;
        self.sostenuto_down = false;
        self.mod_wheel = 0;
        self.pitch_bend = 0;
        self.channel_pressure = 0;
        cleared
    }

    pub fn is_clean(&self) -> bool {
        self.active_note_count == 0
            && self.sustained_note_count == 0
            && !self.sustain_down
            && !self.sostenuto_down
            && self.mod_wheel == 0
            && self.pitch_bend == 0
            && self.channel_pressure == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StuckNoteRecord {
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub age_ms: u64,
    pub retrigger_count: u32,
    pub latched_by_sustain: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StuckScanReport {
    pub scanned_at_ms: u64,
    pub total_active_notes: usize,
    pub total_sustained_notes: usize,
    pub stuck_notes: Vec<StuckNoteRecord>,
    pub affected_channel_mask: u16,
}

impl StuckScanReport {
    pub fn has_stuck_notes(&self) -> bool {
        !self.stuck_notes.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetFrame {
    pub frame_index: usize,
    pub events: Vec<PanicMidiEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetPlan {
    pub reason: ResetReason,
    pub channel_mask: u16,
    pub max_events_per_frame: usize,
    pub total_events: usize,
    pub frames: Vec<ResetFrame>,
    pub cleared_channels: usize,
    pub cleared_notes: usize,
    pub digest_fnv1a64: u64,
}

impl ResetPlan {
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn next_frame(&self, cursor: usize) -> Result<Option<&ResetFrame>, PanicGuardError> {
        if self.frames.is_empty() {
            return Err(PanicGuardError::EmptyResetPlan);
        }
        Ok(self.frames.get(cursor))
    }

    pub fn flatten_events(&self) -> Vec<PanicMidiEvent> {
        let mut out = Vec::with_capacity(self.total_events);
        for frame in &self.frames {
            out.extend_from_slice(&frame.events);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiPanicGuard {
    config: PanicGuardConfig,
    channels: [ChannelState; MIDI_CHANNEL_COUNT],
    last_timestamp_ms: Option<u64>,
    last_plan_digest: u64,
    total_panics_executed: u64,
    total_notes_cleared: u64,
}

impl Default for MidiPanicGuard {
    fn default() -> Self {
        Self {
            config: PanicGuardConfig::default(),
            channels: core_empty_channels(),
            last_timestamp_ms: None,
            last_plan_digest: 0,
            total_panics_executed: 0,
            total_notes_cleared: 0,
        }
    }
}

fn core_empty_channels() -> [ChannelState; MIDI_CHANNEL_COUNT] {
    std::array::from_fn(|_| ChannelState::default())
}

fn validate_channel(channel: u8) -> Result<usize, PanicGuardError> {
    if usize::from(channel) >= MIDI_CHANNEL_COUNT {
        return Err(PanicGuardError::InvalidChannel { channel });
    }
    Ok(usize::from(channel))
}

fn validate_note(note: u8) -> Result<usize, PanicGuardError> {
    if note > MAX_MIDI_DATA {
        return Err(PanicGuardError::InvalidNote { note });
    }
    Ok(usize::from(note))
}

fn validate_velocity(velocity: u8) -> Result<(), PanicGuardError> {
    if velocity > MAX_MIDI_DATA {
        return Err(PanicGuardError::InvalidVelocity { velocity });
    }
    Ok(())
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_plan_digest(
    reason: ResetReason,
    channel_mask: u16,
    cleared_channels: usize,
    cleared_notes: usize,
    events: &[PanicMidiEvent],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update(&mut hash, &[reason.code()]);
    fnv1a_update(&mut hash, &channel_mask.to_le_bytes());
    fnv1a_update(&mut hash, &(cleared_channels as u64).to_le_bytes());
    fnv1a_update(&mut hash, &(cleared_notes as u64).to_le_bytes());
    for event in events {
        let bytes = event.to_status_bytes();
        fnv1a_update(&mut hash, &bytes);
        fnv1a_update(&mut hash, &(event.frame_index as u64).to_le_bytes());
    }
    hash
}

impl MidiPanicGuard {
    pub fn new(config: PanicGuardConfig) -> Result<Self, PanicGuardError> {
        config.validate()?;
        Ok(Self {
            config,
            channels: core_empty_channels(),
            last_timestamp_ms: None,
            last_plan_digest: 0,
            total_panics_executed: 0,
            total_notes_cleared: 0,
        })
    }

    pub fn config(&self) -> &PanicGuardConfig {
        &self.config
    }

    pub fn last_timestamp_ms(&self) -> Option<u64> {
        self.last_timestamp_ms
    }

    pub fn last_plan_digest(&self) -> u64 {
        self.last_plan_digest
    }

    pub fn total_panics_executed(&self) -> u64 {
        self.total_panics_executed
    }

    pub fn total_notes_cleared(&self) -> u64 {
        self.total_notes_cleared
    }

    pub fn channel_state(&self, channel: u8) -> Result<&ChannelState, PanicGuardError> {
        let ch = validate_channel(channel)?;
        Ok(&self.channels[ch])
    }

    pub fn total_active_notes(&self) -> usize {
        self.channels.iter().map(|c| c.active_note_count).sum()
    }

    pub fn total_sustained_notes(&self) -> usize {
        self.channels.iter().map(|c| c.sustained_note_count).sum()
    }

    pub fn all_channels_clean(&self) -> bool {
        self.channels.iter().all(ChannelState::is_clean)
    }

    fn advance_timestamp(&mut self, timestamp_ms: u64) -> Result<(), PanicGuardError> {
        if let Some(prev) = self.last_timestamp_ms
            && timestamp_ms < prev
        {
            return Err(PanicGuardError::TimestampRegression {
                previous_ms: prev,
                current_ms: timestamp_ms,
            });
        }
        self.last_timestamp_ms = Some(timestamp_ms);
        Ok(())
    }

    fn check_timestamp(&self, timestamp_ms: u64) -> Result<(), PanicGuardError> {
        if let Some(prev) = self.last_timestamp_ms
            && timestamp_ms < prev
        {
            return Err(PanicGuardError::TimestampRegression {
                previous_ms: prev,
                current_ms: timestamp_ms,
            });
        }
        Ok(())
    }

    pub fn record_note_on(
        &mut self,
        channel: u8,
        note: u8,
        velocity: u8,
        timestamp_ms: u64,
    ) -> Result<(), PanicGuardError> {
        let ch = validate_channel(channel)?;
        let note_idx = validate_note(note)?;
        validate_velocity(velocity)?;
        if velocity == 0 {
            return self.record_note_off(channel, note, timestamp_ms);
        }
        self.advance_timestamp(timestamp_ms)?;
        let state = &mut self.channels[ch];
        let slot = &mut state.notes[note_idx];
        if slot.active {
            slot.retrigger_count = slot.retrigger_count.saturating_add(1);
            if slot.latched_by_sustain {
                slot.latched_by_sustain = false;
                state.sustained_note_count = state.sustained_note_count.saturating_sub(1);
            }
        } else {
            slot.active = true;
            slot.retrigger_count = 0;
            state.active_note_count = state.active_note_count.saturating_add(1);
        }
        slot.velocity = velocity;
        slot.started_at_ms = timestamp_ms;
        Ok(())
    }

    pub fn record_note_off(
        &mut self,
        channel: u8,
        note: u8,
        timestamp_ms: u64,
    ) -> Result<(), PanicGuardError> {
        let ch = validate_channel(channel)?;
        let note_idx = validate_note(note)?;
        self.advance_timestamp(timestamp_ms)?;
        let state = &mut self.channels[ch];
        let slot = &mut state.notes[note_idx];
        if !slot.active {
            return Ok(());
        }
        if state.sustain_down {
            if !slot.latched_by_sustain {
                slot.latched_by_sustain = true;
                state.sustained_note_count = state.sustained_note_count.saturating_add(1);
            }
        } else {
            if slot.latched_by_sustain {
                state.sustained_note_count = state.sustained_note_count.saturating_sub(1);
            }
            *slot = NoteSlot::default();
            state.active_note_count = state.active_note_count.saturating_sub(1);
        }
        Ok(())
    }

    pub fn record_control_change(
        &mut self,
        channel: u8,
        controller: u8,
        value: u8,
        timestamp_ms: u64,
    ) -> Result<(), PanicGuardError> {
        let ch = validate_channel(channel)?;
        if controller > MAX_MIDI_DATA {
            return Err(PanicGuardError::InvalidController { controller });
        }
        if value > MAX_MIDI_DATA {
            return Err(PanicGuardError::InvalidControllerValue { value });
        }
        self.advance_timestamp(timestamp_ms)?;
        let state = &mut self.channels[ch];
        match controller {
            CC_MOD_WHEEL => {
                state.mod_wheel = value;
            }
            CC_SUSTAIN => {
                let down = value >= 64;
                if down {
                    if !state.sustain_down {
                        state.sustain_down = true;
                        state.sustain_pressed_at_ms = Some(timestamp_ms);
                    }
                } else {
                    state.sustain_down = false;
                    state.sustain_pressed_at_ms = None;
                    for slot in &mut state.notes {
                        if slot.latched_by_sustain {
                            *slot = NoteSlot::default();
                            state.active_note_count = state.active_note_count.saturating_sub(1);
                            state.sustained_note_count =
                                state.sustained_note_count.saturating_sub(1);
                        }
                    }
                }
            }
            CC_SOSTENUTO => {
                state.sostenuto_down = value >= 64;
            }
            CC_ALL_SOUND_OFF | CC_ALL_NOTES_OFF => {
                state.clear_notes();
            }
            CC_RESET_ALL_CONTROLLERS => {
                state.mod_wheel = 0;
                state.pitch_bend = 0;
                state.channel_pressure = 0;
                state.sostenuto_down = false;
            }
            _ => {}
        }
        Ok(())
    }

    pub fn record_pitch_bend(
        &mut self,
        channel: u8,
        value: i16,
        timestamp_ms: u64,
    ) -> Result<(), PanicGuardError> {
        let ch = validate_channel(channel)?;
        if !(MIN_PITCH_BEND..=MAX_PITCH_BEND).contains(&value) {
            return Err(PanicGuardError::InvalidPitchBend { value });
        }
        self.advance_timestamp(timestamp_ms)?;
        self.channels[ch].pitch_bend = value;
        Ok(())
    }

    pub fn record_channel_pressure(
        &mut self,
        channel: u8,
        value: u8,
        timestamp_ms: u64,
    ) -> Result<(), PanicGuardError> {
        let ch = validate_channel(channel)?;
        if value > MAX_MIDI_DATA {
            return Err(PanicGuardError::InvalidControllerValue { value });
        }
        self.advance_timestamp(timestamp_ms)?;
        self.channels[ch].channel_pressure = value;
        Ok(())
    }

    pub fn detect_stuck_notes(&self, now_ms: u64) -> Result<StuckScanReport, PanicGuardError> {
        self.check_timestamp(now_ms)?;
        let mut stuck_notes = Vec::new();
        let mut affected_channel_mask = 0u16;
        let mut total_active_notes = 0usize;
        let mut total_sustained_notes = 0usize;

        for (ch_idx, state) in self.channels.iter().enumerate() {
            total_active_notes = total_active_notes.saturating_add(state.active_note_count);
            total_sustained_notes =
                total_sustained_notes.saturating_add(state.sustained_note_count);
            for (note_idx, slot) in state.notes.iter().enumerate() {
                if !slot.active {
                    continue;
                }
                let age_ms = now_ms.saturating_sub(slot.started_at_ms);
                let timed_out = age_ms >= self.config.stuck_timeout_ms;
                let sustain_overdue = self.config.include_sustain_held_as_stuck
                    && slot.latched_by_sustain
                    && state.sustain_pressed_at_ms.is_some_and(|pressed| {
                        now_ms.saturating_sub(pressed) >= self.config.sustain_grace_ms
                    });
                if timed_out || sustain_overdue {
                    affected_channel_mask |= 1u16 << ch_idx;
                    stuck_notes.push(StuckNoteRecord {
                        channel: ch_idx as u8,
                        note: note_idx as u8,
                        velocity: slot.velocity,
                        age_ms,
                        retrigger_count: slot.retrigger_count,
                        latched_by_sustain: slot.latched_by_sustain,
                    });
                }
            }
        }

        Ok(StuckScanReport {
            scanned_at_ms: now_ms,
            total_active_notes,
            total_sustained_notes,
            stuck_notes,
            affected_channel_mask,
        })
    }

    pub fn plan_and_clear(
        &mut self,
        channel_mask: u16,
        reason: ResetReason,
        now_ms: u64,
    ) -> Result<ResetPlan, PanicGuardError> {
        if channel_mask == 0 {
            return Err(PanicGuardError::InvalidChannelMask { mask: channel_mask });
        }
        self.advance_timestamp(now_ms)?;

        let mut all_events = Vec::new();
        let mut cleared_channels = 0usize;
        let mut cleared_notes = 0usize;

        for ch_idx in 0..MIDI_CHANNEL_COUNT {
            if (channel_mask & (1u16 << ch_idx)) == 0 {
                continue;
            }
            let ch = ch_idx as u8;
            let state = &mut self.channels[ch_idx];
            cleared_channels = cleared_channels.saturating_add(1);

            if self.config.emit_per_note_off {
                for (note_idx, slot) in state.notes.iter().enumerate() {
                    if slot.active || slot.latched_by_sustain {
                        all_events.push(PanicMidiEvent {
                            channel: ch,
                            kind: PanicMessageKind::NoteOff {
                                note: note_idx as u8,
                                velocity: 0,
                            },
                            frame_index: 0,
                            reason,
                        });
                    }
                }
            }

            all_events.push(PanicMidiEvent {
                channel: ch,
                kind: PanicMessageKind::ControlChange {
                    controller: CC_SUSTAIN,
                    value: 0,
                },
                frame_index: 0,
                reason,
            });
            all_events.push(PanicMidiEvent {
                channel: ch,
                kind: PanicMessageKind::ControlChange {
                    controller: CC_SOSTENUTO,
                    value: 0,
                },
                frame_index: 0,
                reason,
            });
            all_events.push(PanicMidiEvent {
                channel: ch,
                kind: PanicMessageKind::ControlChange {
                    controller: CC_ALL_NOTES_OFF,
                    value: 0,
                },
                frame_index: 0,
                reason,
            });

            if self.config.emit_all_sound_off {
                all_events.push(PanicMidiEvent {
                    channel: ch,
                    kind: PanicMessageKind::ControlChange {
                        controller: CC_ALL_SOUND_OFF,
                        value: 0,
                    },
                    frame_index: 0,
                    reason,
                });
            }

            if self.config.emit_reset_controllers {
                all_events.push(PanicMidiEvent {
                    channel: ch,
                    kind: PanicMessageKind::ControlChange {
                        controller: CC_RESET_ALL_CONTROLLERS,
                        value: 0,
                    },
                    frame_index: 0,
                    reason,
                });
                all_events.push(PanicMidiEvent {
                    channel: ch,
                    kind: PanicMessageKind::PitchBendCenter,
                    frame_index: 0,
                    reason,
                });
                all_events.push(PanicMidiEvent {
                    channel: ch,
                    kind: PanicMessageKind::ChannelPressureZero,
                    frame_index: 0,
                    reason,
                });
            }

            let notes_on_ch = state.clear_all();
            cleared_notes = cleared_notes.saturating_add(notes_on_ch);
        }

        let budget = self.config.max_events_per_frame;
        let mut frames = Vec::new();
        for (frame_idx, chunk) in all_events.chunks_mut(budget).enumerate() {
            let mut frame_events = Vec::with_capacity(chunk.len());
            for event in chunk.iter_mut() {
                event.frame_index = frame_idx;
                frame_events.push(*event);
            }
            frames.push(ResetFrame {
                frame_index: frame_idx,
                events: frame_events,
            });
        }

        let digest_fnv1a64 = compute_plan_digest(
            reason,
            channel_mask,
            cleared_channels,
            cleared_notes,
            &all_events,
        );
        self.last_plan_digest = digest_fnv1a64;
        self.total_panics_executed = self.total_panics_executed.saturating_add(1);
        self.total_notes_cleared = self
            .total_notes_cleared
            .saturating_add(cleared_notes as u64);

        Ok(ResetPlan {
            reason,
            channel_mask,
            max_events_per_frame: budget,
            total_events: all_events.len(),
            frames,
            cleared_channels,
            cleared_notes,
            digest_fnv1a64,
        })
    }

    pub fn plan_and_clear_stuck(
        &mut self,
        reason: ResetReason,
        now_ms: u64,
    ) -> Result<Option<ResetPlan>, PanicGuardError> {
        let report = self.detect_stuck_notes(now_ms)?;
        if !report.has_stuck_notes() {
            return Ok(None);
        }
        let plan = self.plan_and_clear(report.affected_channel_mask, reason, now_ms)?;
        Ok(Some(plan))
    }
}

#[cfg(test)]
mod tests;
