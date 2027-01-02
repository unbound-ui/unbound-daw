use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const CC_SOSTENUTO: u8 = 66;
const DEFAULT_ENGAGE_THRESHOLD: u8 = 64;
const DEFAULT_RELEASE_THRESHOLD: u8 = 63;
const MIDI_CHANNEL_MAX: u8 = 15;
const MIDI_PITCH_MAX: u8 = 127;
const MIDI_VELOCITY_MAX: u8 = 127;
const MIDI_CC_MAX: u8 = 127;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SostenutoError {
    InvalidChannel(u8),
    InvalidPitch(u8),
    InvalidVelocity(u8),
    InvalidCcNumber(u8),
    InvalidCcValue(u8),
    InvalidThresholdOrder { engage: u8, release: u8 },
    InvalidEngageThreshold(u8),
    InvalidReleaseThreshold(u8),
    NonMonotonicTick { previous: u64, current: u64 },
    DuplicateNoteOn { channel: u8, pitch: u8 },
    OrphanNoteOff { channel: u8, pitch: u8 },
    ZeroVelocityNoteOn { channel: u8, pitch: u8 },
}

impl fmt::Display for SostenutoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "无效的 MIDI 通道号: {ch}（有效范围 0..=15）")
            }
            Self::InvalidPitch(pitch) => {
                write!(f, "无效的 MIDI 音高: {pitch}（有效范围 0..=127）")
            }
            Self::InvalidVelocity(vel) => {
                write!(f, "无效的 MIDI 力度: {vel}（有效范围 0..=127）")
            }
            Self::InvalidCcNumber(cc) => {
                write!(f, "无效的 MIDI 控制器编号: {cc}（有效范围 0..=127）")
            }
            Self::InvalidCcValue(val) => {
                write!(f, "无效的 MIDI 控制器数值: {val}（有效范围 0..=127）")
            }
            Self::InvalidThresholdOrder { engage, release } => {
                write!(
                    f,
                    "踏板阈值关系无效: 松开阈值 {release} 必须小于踩下阈值 {engage}"
                )
            }
            Self::InvalidEngageThreshold(val) => {
                write!(f, "无效的踩下阈值: {val}（有效范围 1..=127）")
            }
            Self::InvalidReleaseThreshold(val) => {
                write!(f, "无效的松开阈值: {val}（有效范围 0..=126）")
            }
            Self::NonMonotonicTick { previous, current } => {
                write!(
                    f,
                    "事件时间戳非单调递增: 上一事件 tick={previous}，当前事件 tick={current}"
                )
            }
            Self::DuplicateNoteOn { channel, pitch } => {
                write!(
                    f,
                    "严格模式下检测到重复 NoteOn: 通道 {channel}，音高 {pitch}"
                )
            }
            Self::OrphanNoteOff { channel, pitch } => {
                write!(
                    f,
                    "严格模式下检测到孤立 NoteOff: 通道 {channel}，音高 {pitch}"
                )
            }
            Self::ZeroVelocityNoteOn { channel, pitch } => {
                write!(f, "当前策略拒绝零力度 NoteOn: 通道 {channel}，音高 {pitch}")
            }
        }
    }
}

impl std::error::Error for SostenutoError {}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PedalPolicy {
    pub engage_threshold: u8,
    pub release_threshold: u8,
    pub strict_note_lifecycle: bool,
    pub reject_zero_velocity_note_on: bool,
    pub release_latched_on_reset: bool,
}

impl Default for PedalPolicy {
    fn default() -> Self {
        Self {
            engage_threshold: DEFAULT_ENGAGE_THRESHOLD,
            release_threshold: DEFAULT_RELEASE_THRESHOLD,
            strict_note_lifecycle: false,
            reject_zero_velocity_note_on: false,
            release_latched_on_reset: true,
        }
    }
}

impl PedalPolicy {
    pub fn validate(&self) -> Result<(), SostenutoError> {
        if self.engage_threshold == 0 || self.engage_threshold > MIDI_CC_MAX {
            return Err(SostenutoError::InvalidEngageThreshold(
                self.engage_threshold,
            ));
        }
        if self.release_threshold >= MIDI_CC_MAX {
            return Err(SostenutoError::InvalidReleaseThreshold(
                self.release_threshold,
            ));
        }
        if self.release_threshold >= self.engage_threshold {
            return Err(SostenutoError::InvalidThresholdOrder {
                engage: self.engage_threshold,
                release: self.release_threshold,
            });
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NoteKey {
    pub channel: u8,
    pub pitch: u8,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NotePhase {
    KeyHeld,
    LatchedAndHeld,
    LatchedSustaining,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveNoteState {
    pub key: NoteKey,
    pub velocity: u8,
    pub started_at_tick: u64,
    pub latched_at_tick: Option<u64>,
    pub key_released_at_tick: Option<u64>,
    pub phase: NotePhase,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ReleaseReason {
    KeyUpUnlatched,
    PedalUpLatched,
    AllNotesOff,
    ChannelReset,
    Retriggered,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SostenutoEvent {
    NoteOn {
        tick: u64,
        channel: u8,
        pitch: u8,
        velocity: u8,
    },
    NoteOff {
        tick: u64,
        channel: u8,
        pitch: u8,
    },
    ControlChange {
        tick: u64,
        channel: u8,
        controller: u8,
        value: u8,
    },
    AllNotesOff {
        tick: u64,
        channel: u8,
    },
    ResetAllControllers {
        tick: u64,
        channel: u8,
    },
}

impl SostenutoEvent {
    pub fn tick(&self) -> u64 {
        match self {
            Self::NoteOn { tick, .. }
            | Self::NoteOff { tick, .. }
            | Self::ControlChange { tick, .. }
            | Self::AllNotesOff { tick, .. }
            | Self::ResetAllControllers { tick, .. } => *tick,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SostenutoAction {
    StartVoice {
        tick: u64,
        key: NoteKey,
        velocity: u8,
        exempt_from_latch: bool,
    },
    ReleaseVoice {
        tick: u64,
        key: NoteKey,
        reason: ReleaseReason,
    },
    PedalEngaged {
        tick: u64,
        channel: u8,
        latched_count: usize,
    },
    PedalReleased {
        tick: u64,
        channel: u8,
        released_count: usize,
    },
    NoteLatched {
        tick: u64,
        key: NoteKey,
    },
    NoteDeferredByLatch {
        tick: u64,
        key: NoteKey,
    },
    NoteRetriggeredWhileLatched {
        tick: u64,
        key: NoteKey,
        velocity: u8,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ChannelSostenutoState {
    pedal_down: bool,
    pedal_engaged_at_tick: Option<u64>,
    last_cc_value: u8,
    held_keys: BTreeSet<NoteKey>,
    latched_keys: BTreeSet<NoteKey>,
    exempt_keys: BTreeSet<NoteKey>,
    active_notes: BTreeMap<NoteKey, ActiveNoteState>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SostenutoSnapshot {
    pub channel: u8,
    pub pedal_down: bool,
    pub pedal_engaged_at_tick: Option<u64>,
    pub last_cc_value: u8,
    pub held_count: usize,
    pub latched_count: usize,
    pub exempt_count: usize,
    pub sustaining_only_count: usize,
    pub active_keys: Vec<NoteKey>,
}

pub fn sostenuto_cc_number() -> u8 {
    CC_SOSTENUTO
}

pub fn is_sostenuto_controller(controller: u8) -> bool {
    controller == CC_SOSTENUTO
}

pub fn validate_channel(channel: u8) -> Result<(), SostenutoError> {
    if channel > MIDI_CHANNEL_MAX {
        return Err(SostenutoError::InvalidChannel(channel));
    }
    Ok(())
}

pub fn validate_pitch(pitch: u8) -> Result<(), SostenutoError> {
    if pitch > MIDI_PITCH_MAX {
        return Err(SostenutoError::InvalidPitch(pitch));
    }
    Ok(())
}

pub fn validate_velocity(velocity: u8) -> Result<(), SostenutoError> {
    if velocity > MIDI_VELOCITY_MAX {
        return Err(SostenutoError::InvalidVelocity(velocity));
    }
    Ok(())
}

pub fn evaluate_pedal_transition(
    was_down: bool,
    value: u8,
    engage_threshold: u8,
    release_threshold: u8,
) -> Option<bool> {
    if !was_down && value >= engage_threshold {
        Some(true)
    } else if was_down && value <= release_threshold {
        Some(false)
    } else {
        None
    }
}

#[derive(Clone, Debug)]
pub struct SostenutoEngine {
    policy: PedalPolicy,
    last_tick: Option<u64>,
    channels: BTreeMap<u8, ChannelSostenutoState>,
}

impl SostenutoEngine {
    pub fn new(policy: PedalPolicy) -> Result<Self, SostenutoError> {
        policy.validate()?;
        Ok(Self {
            policy,
            last_tick: None,
            channels: BTreeMap::new(),
        })
    }

    pub fn with_default_policy() -> Self {
        Self {
            policy: PedalPolicy::default(),
            last_tick: None,
            channels: BTreeMap::new(),
        }
    }

    pub fn policy(&self) -> PedalPolicy {
        self.policy
    }

    pub fn last_tick(&self) -> Option<u64> {
        self.last_tick
    }

    pub fn clear(&mut self) {
        self.last_tick = None;
        self.channels.clear();
    }

    pub fn apply(&mut self, event: SostenutoEvent) -> Result<Vec<SostenutoAction>, SostenutoError> {
        let tick = event.tick();
        if let Some(previous) = self.last_tick
            && tick < previous
        {
            return Err(SostenutoError::NonMonotonicTick {
                previous,
                current: tick,
            });
        }

        let actions = match event {
            SostenutoEvent::NoteOn {
                tick,
                channel,
                pitch,
                velocity,
            } => {
                validate_channel(channel)?;
                validate_pitch(pitch)?;
                validate_velocity(velocity)?;
                if velocity == 0 {
                    if self.policy.reject_zero_velocity_note_on {
                        return Err(SostenutoError::ZeroVelocityNoteOn { channel, pitch });
                    }
                    self.handle_note_off(tick, channel, pitch)?
                } else {
                    self.handle_note_on(tick, channel, pitch, velocity)?
                }
            }
            SostenutoEvent::NoteOff {
                tick,
                channel,
                pitch,
            } => {
                validate_channel(channel)?;
                validate_pitch(pitch)?;
                self.handle_note_off(tick, channel, pitch)?
            }
            SostenutoEvent::ControlChange {
                tick,
                channel,
                controller,
                value,
            } => {
                validate_channel(channel)?;
                if controller > MIDI_CC_MAX {
                    return Err(SostenutoError::InvalidCcNumber(controller));
                }
                if value > MIDI_CC_MAX {
                    return Err(SostenutoError::InvalidCcValue(value));
                }
                if is_sostenuto_controller(controller) {
                    self.handle_sostenuto_cc(tick, channel, value)
                } else {
                    Vec::new()
                }
            }
            SostenutoEvent::AllNotesOff { tick, channel } => {
                validate_channel(channel)?;
                self.handle_all_notes_off(tick, channel)
            }
            SostenutoEvent::ResetAllControllers { tick, channel } => {
                validate_channel(channel)?;
                self.handle_reset_all_controllers(tick, channel)
            }
        };

        self.last_tick = Some(tick);
        Ok(actions)
    }

    pub fn apply_batch(
        &mut self,
        events: &[SostenutoEvent],
    ) -> Result<Vec<SostenutoAction>, SostenutoError> {
        let mut all_actions = Vec::new();
        for event in events {
            let mut produced = self.apply(event.clone())?;
            all_actions.append(&mut produced);
        }
        Ok(all_actions)
    }

    pub fn snapshot(&self, channel: u8) -> Result<SostenutoSnapshot, SostenutoError> {
        validate_channel(channel)?;
        let Some(state) = self.channels.get(&channel) else {
            return Ok(SostenutoSnapshot {
                channel,
                pedal_down: false,
                pedal_engaged_at_tick: None,
                last_cc_value: 0,
                held_count: 0,
                latched_count: 0,
                exempt_count: 0,
                sustaining_only_count: 0,
                active_keys: Vec::new(),
            });
        };

        let sustaining_only_count = state
            .active_notes
            .values()
            .filter(|note| note.phase == NotePhase::LatchedSustaining)
            .count();

        Ok(SostenutoSnapshot {
            channel,
            pedal_down: state.pedal_down,
            pedal_engaged_at_tick: state.pedal_engaged_at_tick,
            last_cc_value: state.last_cc_value,
            held_count: state.held_keys.len(),
            latched_count: state.latched_keys.len(),
            exempt_count: state.exempt_keys.len(),
            sustaining_only_count,
            active_keys: state.active_notes.keys().copied().collect(),
        })
    }

    pub fn is_note_sounding(&self, channel: u8, pitch: u8) -> Result<bool, SostenutoError> {
        validate_channel(channel)?;
        validate_pitch(pitch)?;
        let key = NoteKey { channel, pitch };
        Ok(self
            .channels
            .get(&channel)
            .is_some_and(|state| state.active_notes.contains_key(&key)))
    }

    pub fn is_note_latched(&self, channel: u8, pitch: u8) -> Result<bool, SostenutoError> {
        validate_channel(channel)?;
        validate_pitch(pitch)?;
        let key = NoteKey { channel, pitch };
        Ok(self
            .channels
            .get(&channel)
            .is_some_and(|state| state.latched_keys.contains(&key)))
    }

    pub fn is_note_exempt(&self, channel: u8, pitch: u8) -> Result<bool, SostenutoError> {
        validate_channel(channel)?;
        validate_pitch(pitch)?;
        let key = NoteKey { channel, pitch };
        Ok(self
            .channels
            .get(&channel)
            .is_some_and(|state| state.exempt_keys.contains(&key)))
    }

    pub fn is_pedal_down(&self, channel: u8) -> Result<bool, SostenutoError> {
        validate_channel(channel)?;
        Ok(self
            .channels
            .get(&channel)
            .is_some_and(|state| state.pedal_down))
    }

    pub fn active_note_state(
        &self,
        channel: u8,
        pitch: u8,
    ) -> Result<Option<ActiveNoteState>, SostenutoError> {
        validate_channel(channel)?;
        validate_pitch(pitch)?;
        let key = NoteKey { channel, pitch };
        Ok(self
            .channels
            .get(&channel)
            .and_then(|state| state.active_notes.get(&key).cloned()))
    }

    fn handle_note_on(
        &mut self,
        tick: u64,
        channel: u8,
        pitch: u8,
        velocity: u8,
    ) -> Result<Vec<SostenutoAction>, SostenutoError> {
        let key = NoteKey { channel, pitch };
        let state = self.channels.entry(channel).or_default();
        let mut actions = Vec::new();

        if state.held_keys.contains(&key) {
            if self.policy.strict_note_lifecycle {
                return Err(SostenutoError::DuplicateNoteOn { channel, pitch });
            }
            actions.push(SostenutoAction::ReleaseVoice {
                tick,
                key,
                reason: ReleaseReason::Retriggered,
            });
        }

        if state.latched_keys.contains(&key) {
            if !state.held_keys.contains(&key) {
                actions.push(SostenutoAction::ReleaseVoice {
                    tick,
                    key,
                    reason: ReleaseReason::Retriggered,
                });
            }
            state.held_keys.insert(key);
            state.exempt_keys.remove(&key);
            let latched_at_tick = state
                .active_notes
                .get(&key)
                .and_then(|note| note.latched_at_tick)
                .or(state.pedal_engaged_at_tick);
            state.active_notes.insert(
                key,
                ActiveNoteState {
                    key,
                    velocity,
                    started_at_tick: tick,
                    latched_at_tick,
                    key_released_at_tick: None,
                    phase: NotePhase::LatchedAndHeld,
                },
            );
            actions.push(SostenutoAction::NoteRetriggeredWhileLatched {
                tick,
                key,
                velocity,
            });
            actions.push(SostenutoAction::StartVoice {
                tick,
                key,
                velocity,
                exempt_from_latch: false,
            });
            return Ok(actions);
        }

        let exempt_from_latch = state.pedal_down;
        state.held_keys.insert(key);
        if exempt_from_latch {
            state.exempt_keys.insert(key);
        } else {
            state.exempt_keys.remove(&key);
        }
        state.active_notes.insert(
            key,
            ActiveNoteState {
                key,
                velocity,
                started_at_tick: tick,
                latched_at_tick: None,
                key_released_at_tick: None,
                phase: NotePhase::KeyHeld,
            },
        );
        actions.push(SostenutoAction::StartVoice {
            tick,
            key,
            velocity,
            exempt_from_latch,
        });
        Ok(actions)
    }

    fn handle_note_off(
        &mut self,
        tick: u64,
        channel: u8,
        pitch: u8,
    ) -> Result<Vec<SostenutoAction>, SostenutoError> {
        let key = NoteKey { channel, pitch };
        let state = self.channels.entry(channel).or_default();

        if !state.held_keys.remove(&key) {
            if self.policy.strict_note_lifecycle {
                return Err(SostenutoError::OrphanNoteOff { channel, pitch });
            }
            return Ok(Vec::new());
        }

        if state.pedal_down && state.latched_keys.contains(&key) {
            if let Some(note) = state.active_notes.get_mut(&key) {
                note.key_released_at_tick = Some(tick);
                note.phase = NotePhase::LatchedSustaining;
            }
            return Ok(vec![SostenutoAction::NoteDeferredByLatch { tick, key }]);
        }

        state.exempt_keys.remove(&key);
        state.active_notes.remove(&key);
        Ok(vec![SostenutoAction::ReleaseVoice {
            tick,
            key,
            reason: ReleaseReason::KeyUpUnlatched,
        }])
    }

    fn handle_sostenuto_cc(&mut self, tick: u64, channel: u8, value: u8) -> Vec<SostenutoAction> {
        let state = self.channels.entry(channel).or_default();
        state.last_cc_value = value;

        let transition = evaluate_pedal_transition(
            state.pedal_down,
            value,
            self.policy.engage_threshold,
            self.policy.release_threshold,
        );

        match transition {
            Some(true) => {
                state.pedal_down = true;
                state.pedal_engaged_at_tick = Some(tick);
                state.latched_keys.clear();
                state.exempt_keys.clear();

                let to_latch: Vec<NoteKey> = state.held_keys.iter().copied().collect();
                let mut actions = Vec::with_capacity(to_latch.len() + 1);
                for key in &to_latch {
                    state.latched_keys.insert(*key);
                    if let Some(note) = state.active_notes.get_mut(key) {
                        note.latched_at_tick = Some(tick);
                        note.phase = NotePhase::LatchedAndHeld;
                    }
                    actions.push(SostenutoAction::NoteLatched { tick, key: *key });
                }
                actions.push(SostenutoAction::PedalEngaged {
                    tick,
                    channel,
                    latched_count: to_latch.len(),
                });
                actions
            }
            Some(false) => {
                state.pedal_down = false;
                state.pedal_engaged_at_tick = None;
                state.exempt_keys.clear();

                let latched_snapshot: Vec<NoteKey> = state.latched_keys.iter().copied().collect();
                state.latched_keys.clear();

                let mut actions = Vec::new();
                let mut released_count = 0usize;
                for key in latched_snapshot {
                    if state.held_keys.contains(&key) {
                        if let Some(note) = state.active_notes.get_mut(&key) {
                            note.latched_at_tick = None;
                            note.phase = NotePhase::KeyHeld;
                        }
                    } else if state.active_notes.remove(&key).is_some() {
                        released_count += 1;
                        actions.push(SostenutoAction::ReleaseVoice {
                            tick,
                            key,
                            reason: ReleaseReason::PedalUpLatched,
                        });
                    }
                }
                actions.push(SostenutoAction::PedalReleased {
                    tick,
                    channel,
                    released_count,
                });
                actions
            }
            None => Vec::new(),
        }
    }

    fn handle_all_notes_off(&mut self, tick: u64, channel: u8) -> Vec<SostenutoAction> {
        let Some(state) = self.channels.get_mut(&channel) else {
            return Vec::new();
        };

        let keys: Vec<NoteKey> = state.active_notes.keys().copied().collect();
        state.held_keys.clear();
        state.latched_keys.clear();
        state.exempt_keys.clear();
        state.active_notes.clear();

        keys.into_iter()
            .map(|key| SostenutoAction::ReleaseVoice {
                tick,
                key,
                reason: ReleaseReason::AllNotesOff,
            })
            .collect()
    }

    fn handle_reset_all_controllers(&mut self, tick: u64, channel: u8) -> Vec<SostenutoAction> {
        let Some(state) = self.channels.get_mut(&channel) else {
            return Vec::new();
        };

        let was_down = state.pedal_down;
        state.pedal_down = false;
        state.pedal_engaged_at_tick = None;
        state.last_cc_value = 0;
        state.exempt_keys.clear();

        let mut actions = Vec::new();
        let latched_snapshot: Vec<NoteKey> = state.latched_keys.iter().copied().collect();
        state.latched_keys.clear();

        let mut released_count = 0usize;
        if self.policy.release_latched_on_reset {
            for key in latched_snapshot {
                if state.held_keys.contains(&key) {
                    if let Some(note) = state.active_notes.get_mut(&key) {
                        note.latched_at_tick = None;
                        note.phase = NotePhase::KeyHeld;
                    }
                } else if state.active_notes.remove(&key).is_some() {
                    released_count += 1;
                    actions.push(SostenutoAction::ReleaseVoice {
                        tick,
                        key,
                        reason: ReleaseReason::ChannelReset,
                    });
                }
            }
        } else {
            for key in latched_snapshot {
                if let Some(note) = state.active_notes.get_mut(&key) {
                    note.latched_at_tick = None;
                    note.phase = NotePhase::KeyHeld;
                }
            }
        }

        if was_down {
            actions.push(SostenutoAction::PedalReleased {
                tick,
                channel,
                released_count,
            });
        }
        actions
    }
}

#[cfg(test)]
mod tests;
