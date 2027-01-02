use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const PPQ_BASE: u64 = 960;
const MAX_MIDI_VALUE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MIN_TEMPO_BPM_MILLI: u32 = 20_000;
const MAX_TEMPO_BPM_MILLI: u32 = 400_000;
const MAX_PRE_TRIGGER_TICKS: u64 = 960;
const MAX_PRE_TRIGGER_MS: u32 = 250;
const MIN_KEYSWITCH_HOLD_TICKS: u64 = 1;
const MAX_ARTICULATIONS_PER_MAP: usize = 128;
const MAX_TRIGGERS_PER_ARTICULATION: usize = 8;
const CC_BANK_SELECT_MSB: u8 = 0;
const CC_BANK_SELECT_LSB: u8 = 32;

pub fn ppq_base() -> u64 {
    PPQ_BASE
}

pub fn max_pre_trigger_ticks() -> u64 {
    MAX_PRE_TRIGGER_TICKS
}

pub fn max_pre_trigger_ms() -> u32 {
    MAX_PRE_TRIGGER_MS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArticulationCategory {
    Sustain,
    Legato,
    Staccato,
    Spiccato,
    Pizzicato,
    Tremolo,
    Trill,
    Harmonics,
    Sforzando,
    Muted,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TriggerMode {
    Latching,
    Momentary,
    Attribute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyswitchTrigger {
    NoteKeyswitch {
        pitch: u8,
        velocity: u8,
        channel: Option<u8>,
    },
    ControlChange {
        controller: u8,
        value: u8,
        channel: Option<u8>,
    },
    ProgramChange {
        program: u8,
        bank_msb: Option<u8>,
        bank_lsb: Option<u8>,
        channel: Option<u8>,
    },
    ChannelRedirect {
        target_channel: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LookaheadUnit {
    Ticks(u64),
    Milliseconds(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreTriggerSpec {
    pub lookahead: LookaheadUnit,
    pub hold_ticks: u64,
    pub clamp_to_zero: bool,
    pub dedup_window_ticks: u64,
}

impl PreTriggerSpec {
    pub fn default_orchestral() -> Self {
        Self {
            lookahead: LookaheadUnit::Ticks(24),
            hold_ticks: 24,
            clamp_to_zero: true,
            dedup_window_ticks: 12,
        }
    }

    pub fn validate(&self) -> Result<(), KeyswitchSpecError> {
        match self.lookahead {
            LookaheadUnit::Ticks(ticks) => {
                if ticks > MAX_PRE_TRIGGER_TICKS {
                    return Err(KeyswitchSpecError::InvalidPreTriggerLookaheadTicks {
                        ticks,
                        max: MAX_PRE_TRIGGER_TICKS,
                    });
                }
            }
            LookaheadUnit::Milliseconds(ms) => {
                if ms > MAX_PRE_TRIGGER_MS {
                    return Err(KeyswitchSpecError::InvalidPreTriggerLookaheadMs {
                        ms,
                        max: MAX_PRE_TRIGGER_MS,
                    });
                }
            }
        }
        if self.hold_ticks < MIN_KEYSWITCH_HOLD_TICKS {
            return Err(KeyswitchSpecError::InvalidHoldTicks {
                ticks: self.hold_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticulationSlot {
    pub slot_id: u16,
    pub name: String,
    pub category: ArticulationCategory,
    pub group_id: u8,
    pub mode: TriggerMode,
    pub triggers: Vec<KeyswitchTrigger>,
    pub pre_trigger_override: Option<PreTriggerSpec>,
    pub chase_enabled: bool,
    pub pitch_range_low: u8,
    pub pitch_range_high: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyswitchConflictPolicy {
    RejectOverlap,
    PrioritizeKeyswitch,
    PrioritizePlayableNote,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyswitchArticulationMap {
    pub map_id: String,
    pub instrument_name: String,
    pub default_channel: u8,
    pub default_pre_trigger: PreTriggerSpec,
    pub conflict_policy: KeyswitchConflictPolicy,
    pub slots: BTreeMap<u16, ArticulationSlot>,
    pub default_slot_by_group: BTreeMap<u8, u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArticulationChangeEvent {
    pub tick: u64,
    pub slot_id: u16,
    pub note_end_tick: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayableNoteEvent {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub attribute_slot_id: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DispatchPriority {
    BankSelect = 0,
    ProgramSwitch = 1,
    ControlSwitch = 2,
    KeyswitchNoteOn = 3,
    PlayableNoteOn = 4,
    KeyswitchNoteOff = 5,
    PlayableNoteOff = 6,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduledMidiMessage {
    NoteOn {
        channel: u8,
        pitch: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        pitch: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    ProgramChange {
        channel: u8,
        program: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledMidiEvent {
    pub tick: u64,
    pub priority: DispatchPriority,
    pub sequence_index: u32,
    pub source_slot_id: Option<u16>,
    pub is_chase_event: bool,
    pub message: ScheduledMidiMessage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChasePolicy {
    pub chase_latching: bool,
    pub chase_momentary_if_spanning: bool,
    pub fallback_to_group_default: bool,
    pub emit_bank_and_program: bool,
    pub max_lookback_ticks: Option<u64>,
    pub chase_pre_roll_ticks: u64,
}

impl ChasePolicy {
    pub fn standard() -> Self {
        Self {
            chase_latching: true,
            chase_momentary_if_spanning: true,
            fallback_to_group_default: true,
            emit_bank_and_program: true,
            max_lookback_ticks: None,
            chase_pre_roll_ticks: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaseResolution {
    pub locate_tick: u64,
    pub active_slots_by_group: BTreeMap<u8, u16>,
    pub emitted_events: Vec<ScheduledMidiEvent>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileScheduleReport {
    pub events: Vec<ScheduledMidiEvent>,
    pub effective_channel_by_note: BTreeMap<u64, u8>,
    pub suppressed_redundant_count: usize,
    pub clamped_pre_trigger_count: usize,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyswitchSpecError {
    EmptyMapIdentifier,
    EmptyInstrumentName,
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidMidiValue {
        field: &'static str,
        value: u8,
    },
    EmptySlotName {
        slot_id: u16,
    },
    TooManySlots {
        count: usize,
        max: usize,
    },
    EmptyTriggers {
        slot_id: u16,
    },
    TooManyTriggers {
        slot_id: u16,
        count: usize,
        max: usize,
    },
    InvalidPitchRange {
        slot_id: u16,
        low: u8,
        high: u8,
    },
    KeyswitchPitchConflict {
        channel: u8,
        pitch: u8,
        first_slot_id: u16,
        second_slot_id: u16,
    },
    KeyswitchOverlapsPlayableRange {
        slot_id: u16,
        pitch: u8,
        low: u8,
        high: u8,
    },
    InvalidPreTriggerLookaheadTicks {
        ticks: u64,
        max: u64,
    },
    InvalidPreTriggerLookaheadMs {
        ms: u32,
        max: u32,
    },
    InvalidHoldTicks {
        ticks: u64,
    },
    PreTriggerBeforeTimelineStart {
        target_tick: u64,
        lead_ticks: u64,
    },
    InvalidTempoBpmMilli {
        bpm_milli: u32,
    },
    UnknownArticulationSlot {
        slot_id: u16,
    },
    DefaultSlotGroupMismatch {
        group_id: u8,
        slot_id: u16,
        actual_group_id: u8,
    },
    InvalidMomentarySpan {
        slot_id: u16,
        start_tick: u64,
        end_tick: u64,
    },
}

impl fmt::Display for KeyswitchSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMapIdentifier => write!(f, "奏法映射表标识不能为空"),
            Self::EmptyInstrumentName => write!(f, "管弦乐音源名称不能为空"),
            Self::InvalidMidiChannel { channel } => {
                write!(f, "通道编号 {} 超出合法范围（0 至 15）", channel)
            }
            Self::InvalidMidiValue { field, value } => {
                write!(
                    f,
                    "字段「{}」数值 {} 超出合法范围（0 至 127）",
                    field, value
                )
            }
            Self::EmptySlotName { slot_id } => {
                write!(f, "奏法槽位 {} 的名称不能为空", slot_id)
            }
            Self::TooManySlots { count, max } => {
                write!(f, "奏法槽位总数 {} 超出上限 {}", count, max)
            }
            Self::EmptyTriggers { slot_id } => {
                write!(f, "奏法槽位 {} 至少需要配置一个触发指令", slot_id)
            }
            Self::TooManyTriggers {
                slot_id,
                count,
                max,
            } => {
                write!(
                    f,
                    "奏法槽位 {} 的触发指令数量 {} 超出上限 {}",
                    slot_id, count, max
                )
            }
            Self::InvalidPitchRange { slot_id, low, high } => {
                write!(
                    f,
                    "奏法槽位 {} 的可演奏音域区间非法：下限 {}，上限 {}",
                    slot_id, low, high
                )
            }
            Self::KeyswitchPitchConflict {
                channel,
                pitch,
                first_slot_id,
                second_slot_id,
            } => {
                write!(
                    f,
                    "通道 {} 的键位切换音高 {} 在槽位 {} 与槽位 {} 之间发生冲突",
                    channel, pitch, first_slot_id, second_slot_id
                )
            }
            Self::KeyswitchOverlapsPlayableRange {
                slot_id,
                pitch,
                low,
                high,
            } => {
                write!(
                    f,
                    "奏法槽位 {} 的键位切换音高 {} 落入可演奏音域（{} 至 {}）",
                    slot_id, pitch, low, high
                )
            }
            Self::InvalidPreTriggerLookaheadTicks { ticks, max } => {
                write!(f, "预触发提前量 {} 刻度超出上限 {} 刻度", ticks, max)
            }
            Self::InvalidPreTriggerLookaheadMs { ms, max } => {
                write!(f, "预触发提前量 {} 毫秒超出上限 {} 毫秒", ms, max)
            }
            Self::InvalidHoldTicks { ticks } => {
                write!(f, "键位切换保持时长 {} 刻度非法，必须至少为 1 刻度", ticks)
            }
            Self::PreTriggerBeforeTimelineStart {
                target_tick,
                lead_ticks,
            } => {
                write!(
                    f,
                    "目标时刻 {} 减去预触发提前量 {} 后早于时间轴零点",
                    target_tick, lead_ticks
                )
            }
            Self::InvalidTempoBpmMilli { bpm_milli } => {
                write!(
                    f,
                    "速度千分值 {} 超出合法范围（{} 至 {}）",
                    bpm_milli, MIN_TEMPO_BPM_MILLI, MAX_TEMPO_BPM_MILLI
                )
            }
            Self::UnknownArticulationSlot { slot_id } => {
                write!(f, "未找到编号为 {} 的奏法槽位", slot_id)
            }
            Self::DefaultSlotGroupMismatch {
                group_id,
                slot_id,
                actual_group_id,
            } => {
                write!(
                    f,
                    "互斥分组 {} 的默认槽位 {} 实际归属分组 {}",
                    group_id, slot_id, actual_group_id
                )
            }
            Self::InvalidMomentarySpan {
                slot_id,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "瞬时奏法槽位 {} 的持续区间非法：起始 {}，结束 {}",
                    slot_id, start_tick, end_tick
                )
            }
        }
    }
}

impl std::error::Error for KeyswitchSpecError {}

fn resolve_channel(override_channel: Option<u8>, default_channel: u8) -> u8 {
    match override_channel {
        Some(ch) => ch,
        None => default_channel,
    }
}

fn validate_channel(channel: u8) -> Result<(), KeyswitchSpecError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(KeyswitchSpecError::InvalidMidiChannel { channel });
    }
    Ok(())
}

fn validate_midi_7bit(field: &'static str, value: u8) -> Result<(), KeyswitchSpecError> {
    if value > MAX_MIDI_VALUE {
        return Err(KeyswitchSpecError::InvalidMidiValue { field, value });
    }
    Ok(())
}

fn validate_tempo(tempo_bpm_milli: u32) -> Result<(), KeyswitchSpecError> {
    if !(MIN_TEMPO_BPM_MILLI..=MAX_TEMPO_BPM_MILLI).contains(&tempo_bpm_milli) {
        return Err(KeyswitchSpecError::InvalidTempoBpmMilli {
            bpm_milli: tempo_bpm_milli,
        });
    }
    Ok(())
}

pub fn ms_to_ticks_rounded(ms: u32, tempo_bpm_milli: u32) -> Result<u64, KeyswitchSpecError> {
    validate_tempo(tempo_bpm_milli)?;
    let numerator = u128::from(ms) * u128::from(tempo_bpm_milli) * u128::from(PPQ_BASE);
    let denominator: u128 = 60_000_000;
    let rounded = (numerator + denominator / 2) / denominator;
    Ok(rounded as u64)
}

pub fn resolve_pre_trigger_tick(
    target_tick: u64,
    spec: &PreTriggerSpec,
    tempo_bpm_milli: u32,
) -> Result<(u64, bool), KeyswitchSpecError> {
    spec.validate()?;
    validate_tempo(tempo_bpm_milli)?;
    let lead_ticks = match spec.lookahead {
        LookaheadUnit::Ticks(ticks) => ticks,
        LookaheadUnit::Milliseconds(ms) => ms_to_ticks_rounded(ms, tempo_bpm_milli)?,
    };
    if target_tick >= lead_ticks {
        Ok((target_tick - lead_ticks, false))
    } else if spec.clamp_to_zero {
        Ok((0, true))
    } else {
        Err(KeyswitchSpecError::PreTriggerBeforeTimelineStart {
            target_tick,
            lead_ticks,
        })
    }
}

impl KeyswitchArticulationMap {
    pub fn validate(&self) -> Result<(), KeyswitchSpecError> {
        if self.map_id.trim().is_empty() {
            return Err(KeyswitchSpecError::EmptyMapIdentifier);
        }
        if self.instrument_name.trim().is_empty() {
            return Err(KeyswitchSpecError::EmptyInstrumentName);
        }
        validate_channel(self.default_channel)?;
        self.default_pre_trigger.validate()?;
        if self.slots.len() > MAX_ARTICULATIONS_PER_MAP {
            return Err(KeyswitchSpecError::TooManySlots {
                count: self.slots.len(),
                max: MAX_ARTICULATIONS_PER_MAP,
            });
        }

        let mut keyswitch_owners: BTreeMap<(u8, u8), u16> = BTreeMap::new();
        for (&map_key, slot) in &self.slots {
            if slot.name.trim().is_empty() {
                return Err(KeyswitchSpecError::EmptySlotName { slot_id: map_key });
            }
            if slot.triggers.is_empty() {
                return Err(KeyswitchSpecError::EmptyTriggers { slot_id: map_key });
            }
            if slot.triggers.len() > MAX_TRIGGERS_PER_ARTICULATION {
                return Err(KeyswitchSpecError::TooManyTriggers {
                    slot_id: map_key,
                    count: slot.triggers.len(),
                    max: MAX_TRIGGERS_PER_ARTICULATION,
                });
            }
            if slot.pitch_range_low > slot.pitch_range_high
                || slot.pitch_range_high > MAX_MIDI_VALUE
            {
                return Err(KeyswitchSpecError::InvalidPitchRange {
                    slot_id: map_key,
                    low: slot.pitch_range_low,
                    high: slot.pitch_range_high,
                });
            }
            if let Some(override_spec) = &slot.pre_trigger_override {
                override_spec.validate()?;
            }

            for trigger in &slot.triggers {
                match *trigger {
                    KeyswitchTrigger::NoteKeyswitch {
                        pitch,
                        velocity,
                        channel,
                    } => {
                        validate_midi_7bit("键位切换音高", pitch)?;
                        validate_midi_7bit("键位切换力度", velocity)?;
                        if velocity == 0 {
                            return Err(KeyswitchSpecError::InvalidMidiValue {
                                field: "键位切换力度",
                                value: velocity,
                            });
                        }
                        let effective_ch = resolve_channel(channel, self.default_channel);
                        validate_channel(effective_ch)?;
                        if let Some(&existing_slot) = keyswitch_owners.get(&(effective_ch, pitch)) {
                            if existing_slot != map_key {
                                return Err(KeyswitchSpecError::KeyswitchPitchConflict {
                                    channel: effective_ch,
                                    pitch,
                                    first_slot_id: existing_slot,
                                    second_slot_id: map_key,
                                });
                            }
                        } else {
                            keyswitch_owners.insert((effective_ch, pitch), map_key);
                        }
                        if self.conflict_policy == KeyswitchConflictPolicy::RejectOverlap
                            && pitch >= slot.pitch_range_low
                            && pitch <= slot.pitch_range_high
                        {
                            return Err(KeyswitchSpecError::KeyswitchOverlapsPlayableRange {
                                slot_id: map_key,
                                pitch,
                                low: slot.pitch_range_low,
                                high: slot.pitch_range_high,
                            });
                        }
                    }
                    KeyswitchTrigger::ControlChange {
                        controller,
                        value,
                        channel,
                    } => {
                        validate_midi_7bit("控制器编号", controller)?;
                        validate_midi_7bit("控制器数值", value)?;
                        if let Some(ch) = channel {
                            validate_channel(ch)?;
                        }
                    }
                    KeyswitchTrigger::ProgramChange {
                        program,
                        bank_msb,
                        bank_lsb,
                        channel,
                    } => {
                        validate_midi_7bit("音色编号", program)?;
                        if let Some(msb) = bank_msb {
                            validate_midi_7bit("音色库高位", msb)?;
                        }
                        if let Some(lsb) = bank_lsb {
                            validate_midi_7bit("音色库低位", lsb)?;
                        }
                        if let Some(ch) = channel {
                            validate_channel(ch)?;
                        }
                    }
                    KeyswitchTrigger::ChannelRedirect { target_channel } => {
                        validate_channel(target_channel)?;
                    }
                }
            }
        }

        for (&group_id, &default_slot_id) in &self.default_slot_by_group {
            let Some(slot) = self.slots.get(&default_slot_id) else {
                return Err(KeyswitchSpecError::UnknownArticulationSlot {
                    slot_id: default_slot_id,
                });
            };
            if slot.group_id != group_id {
                return Err(KeyswitchSpecError::DefaultSlotGroupMismatch {
                    group_id,
                    slot_id: default_slot_id,
                    actual_group_id: slot.group_id,
                });
            }
        }

        Ok(())
    }

    pub fn effective_pre_trigger(&self, slot: &ArticulationSlot) -> PreTriggerSpec {
        match slot.pre_trigger_override {
            Some(spec) => spec,
            None => self.default_pre_trigger,
        }
    }

    pub fn collect_keyswitch_pitches(&self) -> BTreeSet<(u8, u8)> {
        let mut set = BTreeSet::new();
        for slot in self.slots.values() {
            for trigger in &slot.triggers {
                if let KeyswitchTrigger::NoteKeyswitch { pitch, channel, .. } = *trigger {
                    let ch = resolve_channel(channel, self.default_channel);
                    set.insert((ch, pitch));
                }
            }
        }
        set
    }
}

fn slot_redirect_channel(slot: &ArticulationSlot) -> Option<u8> {
    for trigger in &slot.triggers {
        if let KeyswitchTrigger::ChannelRedirect { target_channel } = *trigger {
            return Some(target_channel);
        }
    }
    None
}

fn emit_slot_triggers(
    map: &KeyswitchArticulationMap,
    slot: &ArticulationSlot,
    trigger_tick: u64,
    release_tick: u64,
    is_chase_event: bool,
    emit_bank_and_program: bool,
    next_seq: &mut u32,
    out: &mut Vec<ScheduledMidiEvent>,
) {
    for trigger in &slot.triggers {
        match *trigger {
            KeyswitchTrigger::NoteKeyswitch {
                pitch,
                velocity,
                channel,
            } => {
                let ch = resolve_channel(channel, map.default_channel);
                let seq_on = *next_seq;
                *next_seq = next_seq.saturating_add(1);
                out.push(ScheduledMidiEvent {
                    tick: trigger_tick,
                    priority: DispatchPriority::KeyswitchNoteOn,
                    sequence_index: seq_on,
                    source_slot_id: Some(slot.slot_id),
                    is_chase_event,
                    message: ScheduledMidiMessage::NoteOn {
                        channel: ch,
                        pitch,
                        velocity,
                    },
                });
                let seq_off = *next_seq;
                *next_seq = next_seq.saturating_add(1);
                out.push(ScheduledMidiEvent {
                    tick: release_tick,
                    priority: DispatchPriority::KeyswitchNoteOff,
                    sequence_index: seq_off,
                    source_slot_id: Some(slot.slot_id),
                    is_chase_event,
                    message: ScheduledMidiMessage::NoteOff { channel: ch, pitch },
                });
            }
            KeyswitchTrigger::ControlChange {
                controller,
                value,
                channel,
            } => {
                let ch = resolve_channel(channel, map.default_channel);
                let seq = *next_seq;
                *next_seq = next_seq.saturating_add(1);
                out.push(ScheduledMidiEvent {
                    tick: trigger_tick,
                    priority: DispatchPriority::ControlSwitch,
                    sequence_index: seq,
                    source_slot_id: Some(slot.slot_id),
                    is_chase_event,
                    message: ScheduledMidiMessage::ControlChange {
                        channel: ch,
                        controller,
                        value,
                    },
                });
            }
            KeyswitchTrigger::ProgramChange {
                program,
                bank_msb,
                bank_lsb,
                channel,
            } => {
                if !emit_bank_and_program {
                    continue;
                }
                let ch = resolve_channel(channel, map.default_channel);
                if let Some(msb) = bank_msb {
                    let seq = *next_seq;
                    *next_seq = next_seq.saturating_add(1);
                    out.push(ScheduledMidiEvent {
                        tick: trigger_tick,
                        priority: DispatchPriority::BankSelect,
                        sequence_index: seq,
                        source_slot_id: Some(slot.slot_id),
                        is_chase_event,
                        message: ScheduledMidiMessage::ControlChange {
                            channel: ch,
                            controller: CC_BANK_SELECT_MSB,
                            value: msb,
                        },
                    });
                }
                if let Some(lsb) = bank_lsb {
                    let seq = *next_seq;
                    *next_seq = next_seq.saturating_add(1);
                    out.push(ScheduledMidiEvent {
                        tick: trigger_tick,
                        priority: DispatchPriority::BankSelect,
                        sequence_index: seq,
                        source_slot_id: Some(slot.slot_id),
                        is_chase_event,
                        message: ScheduledMidiMessage::ControlChange {
                            channel: ch,
                            controller: CC_BANK_SELECT_LSB,
                            value: lsb,
                        },
                    });
                }
                let seq = *next_seq;
                *next_seq = next_seq.saturating_add(1);
                out.push(ScheduledMidiEvent {
                    tick: trigger_tick,
                    priority: DispatchPriority::ProgramSwitch,
                    sequence_index: seq,
                    source_slot_id: Some(slot.slot_id),
                    is_chase_event,
                    message: ScheduledMidiMessage::ProgramChange {
                        channel: ch,
                        program,
                    },
                });
            }
            KeyswitchTrigger::ChannelRedirect { .. } => {}
        }
    }
}

fn sort_scheduled_events(events: &mut [ScheduledMidiEvent]) {
    events.sort_by_key(|ev| (ev.tick, ev.priority, ev.sequence_index));
}

pub fn compile_articulation_schedule(
    map: &KeyswitchArticulationMap,
    changes: &[ArticulationChangeEvent],
    notes: &[PlayableNoteEvent],
    tempo_bpm_milli: u32,
) -> Result<CompileScheduleReport, KeyswitchSpecError> {
    map.validate()?;
    validate_tempo(tempo_bpm_milli)?;

    let mut sorted_changes: Vec<ArticulationChangeEvent> = changes.to_vec();
    sorted_changes.sort_by_key(|c| (c.tick, c.slot_id));

    let mut events: Vec<ScheduledMidiEvent> = Vec::new();
    let mut diagnostics: Vec<String> = Vec::new();
    let mut suppressed_redundant_count: usize = 0;
    let mut clamped_pre_trigger_count: usize = 0;
    let mut next_seq: u32 = 0;

    let mut last_latch_by_group: BTreeMap<u8, (u16, u64)> = BTreeMap::new();
    let mut latch_timeline_by_group: BTreeMap<u8, Vec<(u64, u16)>> = BTreeMap::new();

    for change in &sorted_changes {
        let Some(slot) = map.slots.get(&change.slot_id) else {
            return Err(KeyswitchSpecError::UnknownArticulationSlot {
                slot_id: change.slot_id,
            });
        };
        let spec = map.effective_pre_trigger(slot);

        if slot.mode == TriggerMode::Latching {
            if let Some(&(prev_slot, prev_tick)) = last_latch_by_group.get(&slot.group_id)
                && prev_slot == slot.slot_id
                && change.tick.saturating_sub(prev_tick) <= spec.dedup_window_ticks
            {
                suppressed_redundant_count += 1;
                diagnostics.push(format!(
                    "已抑制时刻 {} 处重复的锁定奏法「{}」（槽位 {}）",
                    change.tick, slot.name, slot.slot_id
                ));
                continue;
            }
            last_latch_by_group.insert(slot.group_id, (slot.slot_id, change.tick));
            latch_timeline_by_group
                .entry(slot.group_id)
                .or_default()
                .push((change.tick, slot.slot_id));
        }

        let (trigger_tick, clamped) =
            resolve_pre_trigger_tick(change.tick, &spec, tempo_bpm_milli)?;
        if clamped {
            clamped_pre_trigger_count += 1;
            diagnostics.push(format!(
                "奏法「{}」在时刻 {} 的预触发点已钳位至时间轴零点",
                slot.name, change.tick
            ));
        }

        let release_tick = match slot.mode {
            TriggerMode::Momentary => {
                let end_tick = match change.note_end_tick {
                    Some(end) => end,
                    None => change.tick.saturating_add(spec.hold_ticks),
                };
                if end_tick <= change.tick {
                    return Err(KeyswitchSpecError::InvalidMomentarySpan {
                        slot_id: slot.slot_id,
                        start_tick: change.tick,
                        end_tick,
                    });
                }
                end_tick
            }
            TriggerMode::Latching | TriggerMode::Attribute => {
                trigger_tick.saturating_add(spec.hold_ticks)
            }
        };

        emit_slot_triggers(
            map,
            slot,
            trigger_tick,
            release_tick,
            false,
            true,
            &mut next_seq,
            &mut events,
        );
    }

    let keyswitch_pitches = map.collect_keyswitch_pitches();
    let mut effective_channel_by_note: BTreeMap<u64, u8> = BTreeMap::new();

    let mut sorted_notes: Vec<PlayableNoteEvent> = notes.to_vec();
    sorted_notes.sort_by_key(|n| (n.start_tick, n.note_id));

    for note in &sorted_notes {
        validate_midi_7bit("音符音高", note.pitch)?;
        validate_midi_7bit("音符力度", note.velocity)?;
        validate_channel(note.channel)?;

        let mut resolved_channel = note.channel;

        for (&group_id, timeline) in &latch_timeline_by_group {
            let active_slot_id = timeline
                .iter()
                .rev()
                .find(|&&(t, _)| t <= note.start_tick)
                .map(|&(_, id)| id)
                .or_else(|| map.default_slot_by_group.get(&group_id).copied());
            if let Some(active_id) = active_slot_id
                && let Some(active_slot) = map.slots.get(&active_id)
                && let Some(redir) = slot_redirect_channel(active_slot)
            {
                resolved_channel = redir;
            }
        }

        if let Some(attr_slot_id) = note.attribute_slot_id {
            let Some(attr_slot) = map.slots.get(&attr_slot_id) else {
                return Err(KeyswitchSpecError::UnknownArticulationSlot {
                    slot_id: attr_slot_id,
                });
            };
            if let Some(redir) = slot_redirect_channel(attr_slot) {
                resolved_channel = redir;
            }
            let attr_spec = map.effective_pre_trigger(attr_slot);
            let (trigger_tick, clamped) =
                resolve_pre_trigger_tick(note.start_tick, &attr_spec, tempo_bpm_milli)?;
            if clamped {
                clamped_pre_trigger_count += 1;
                diagnostics.push(format!(
                    "音符 {} 的属性奏法「{}」预触发点已钳位至时间轴零点",
                    note.note_id, attr_slot.name
                ));
            }
            let release_tick = trigger_tick.saturating_add(attr_spec.hold_ticks);
            emit_slot_triggers(
                map,
                attr_slot,
                trigger_tick,
                release_tick,
                false,
                true,
                &mut next_seq,
                &mut events,
            );

            if attr_slot.mode == TriggerMode::Attribute {
                let restore_slot_id = latch_timeline_by_group
                    .get(&attr_slot.group_id)
                    .and_then(|tl| {
                        tl.iter()
                            .rev()
                            .find(|&&(t, _)| t <= note.start_tick)
                            .map(|&(_, id)| id)
                    })
                    .or_else(|| map.default_slot_by_group.get(&attr_slot.group_id).copied());
                if let Some(restore_id) = restore_slot_id
                    && restore_id != attr_slot.slot_id
                    && let Some(restore_slot) = map.slots.get(&restore_id)
                {
                    let restore_tick = note.start_tick.saturating_add(note.duration_ticks);
                    let restore_spec = map.effective_pre_trigger(restore_slot);
                    let restore_release = restore_tick.saturating_add(restore_spec.hold_ticks);
                    emit_slot_triggers(
                        map,
                        restore_slot,
                        restore_tick,
                        restore_release,
                        false,
                        true,
                        &mut next_seq,
                        &mut events,
                    );
                }
            }
        }

        if keyswitch_pitches.contains(&(resolved_channel, note.pitch)) {
            match map.conflict_policy {
                KeyswitchConflictPolicy::PrioritizeKeyswitch => {
                    diagnostics.push(format!(
                        "音符 {}（音高 {}）与键位切换键重叠，按键位优先策略已跳过该演奏音符",
                        note.note_id, note.pitch
                    ));
                    continue;
                }
                KeyswitchConflictPolicy::RejectOverlap => {
                    return Err(KeyswitchSpecError::KeyswitchOverlapsPlayableRange {
                        slot_id: 0,
                        pitch: note.pitch,
                        low: note.pitch,
                        high: note.pitch,
                    });
                }
                KeyswitchConflictPolicy::PrioritizePlayableNote => {
                    diagnostics.push(format!(
                        "音符 {}（音高 {}）与键位切换键重叠，按演奏音符优先策略保留输出",
                        note.note_id, note.pitch
                    ));
                }
            }
        }

        effective_channel_by_note.insert(note.note_id, resolved_channel);

        let seq_on = next_seq;
        next_seq = next_seq.saturating_add(1);
        events.push(ScheduledMidiEvent {
            tick: note.start_tick,
            priority: DispatchPriority::PlayableNoteOn,
            sequence_index: seq_on,
            source_slot_id: note.attribute_slot_id,
            is_chase_event: false,
            message: ScheduledMidiMessage::NoteOn {
                channel: resolved_channel,
                pitch: note.pitch,
                velocity: note.velocity,
            },
        });

        let seq_off = next_seq;
        next_seq = next_seq.saturating_add(1);
        events.push(ScheduledMidiEvent {
            tick: note.start_tick.saturating_add(note.duration_ticks),
            priority: DispatchPriority::PlayableNoteOff,
            sequence_index: seq_off,
            source_slot_id: note.attribute_slot_id,
            is_chase_event: false,
            message: ScheduledMidiMessage::NoteOff {
                channel: resolved_channel,
                pitch: note.pitch,
            },
        });
    }

    sort_scheduled_events(&mut events);

    Ok(CompileScheduleReport {
        events,
        effective_channel_by_note,
        suppressed_redundant_count,
        clamped_pre_trigger_count,
        diagnostics,
    })
}

pub fn resolve_playback_chase(
    map: &KeyswitchArticulationMap,
    changes: &[ArticulationChangeEvent],
    locate_tick: u64,
    policy: &ChasePolicy,
    tempo_bpm_milli: u32,
) -> Result<ChaseResolution, KeyswitchSpecError> {
    map.validate()?;
    validate_tempo(tempo_bpm_milli)?;

    let mut sorted_changes: Vec<ArticulationChangeEvent> = changes.to_vec();
    sorted_changes.sort_by_key(|c| (c.tick, c.slot_id));

    let min_allowed_tick = match policy.max_lookback_ticks {
        Some(lb) => locate_tick.saturating_sub(lb),
        None => 0,
    };

    let mut latest_latch_by_group: BTreeMap<u8, (u64, u16)> = BTreeMap::new();
    let mut spanning_momentary_by_group: BTreeMap<u8, (u64, u16, u64)> = BTreeMap::new();

    for change in &sorted_changes {
        let Some(slot) = map.slots.get(&change.slot_id) else {
            return Err(KeyswitchSpecError::UnknownArticulationSlot {
                slot_id: change.slot_id,
            });
        };
        if change.tick > locate_tick {
            continue;
        }
        if change.tick < min_allowed_tick {
            continue;
        }
        if !slot.chase_enabled {
            continue;
        }
        match slot.mode {
            TriggerMode::Latching => {
                if policy.chase_latching {
                    latest_latch_by_group.insert(slot.group_id, (change.tick, slot.slot_id));
                }
            }
            TriggerMode::Momentary => {
                if policy.chase_momentary_if_spanning {
                    let spec = map.effective_pre_trigger(slot);
                    let end_tick = match change.note_end_tick {
                        Some(end) => end,
                        None => change.tick.saturating_add(spec.hold_ticks),
                    };
                    if end_tick <= change.tick {
                        return Err(KeyswitchSpecError::InvalidMomentarySpan {
                            slot_id: slot.slot_id,
                            start_tick: change.tick,
                            end_tick,
                        });
                    }
                    if change.tick <= locate_tick && locate_tick < end_tick {
                        spanning_momentary_by_group
                            .insert(slot.group_id, (change.tick, slot.slot_id, end_tick));
                    }
                }
            }
            TriggerMode::Attribute => {}
        }
    }

    let mut all_groups: BTreeSet<u8> = BTreeSet::new();
    for slot in map.slots.values() {
        all_groups.insert(slot.group_id);
    }

    let mut active_slots_by_group: BTreeMap<u8, u16> = BTreeMap::new();
    let mut emitted_events: Vec<ScheduledMidiEvent> = Vec::new();
    let mut diagnostics: Vec<String> = Vec::new();
    let mut next_seq: u32 = 0;

    let chase_tick = locate_tick.saturating_sub(policy.chase_pre_roll_ticks);

    for group_id in all_groups {
        if let Some(&(_, slot_id, end_tick)) = spanning_momentary_by_group.get(&group_id)
            && let Some(slot) = map.slots.get(&slot_id)
        {
            active_slots_by_group.insert(group_id, slot_id);
            emit_slot_triggers(
                map,
                slot,
                chase_tick,
                end_tick,
                true,
                policy.emit_bank_and_program,
                &mut next_seq,
                &mut emitted_events,
            );
            diagnostics.push(format!(
                "分组 {} 在定位时刻 {} 追赶跨越中的瞬时奏法「{}」（槽位 {}）",
                group_id, locate_tick, slot.name, slot_id
            ));
            continue;
        }

        if let Some(&(_, slot_id)) = latest_latch_by_group.get(&group_id)
            && let Some(slot) = map.slots.get(&slot_id)
        {
            let spec = map.effective_pre_trigger(slot);
            active_slots_by_group.insert(group_id, slot_id);
            emit_slot_triggers(
                map,
                slot,
                chase_tick,
                chase_tick.saturating_add(spec.hold_ticks),
                true,
                policy.emit_bank_and_program,
                &mut next_seq,
                &mut emitted_events,
            );
            diagnostics.push(format!(
                "分组 {} 在定位时刻 {} 追赶锁定奏法「{}」（槽位 {}）",
                group_id, locate_tick, slot.name, slot_id
            ));
            continue;
        }

        if policy.fallback_to_group_default
            && let Some(&default_slot_id) = map.default_slot_by_group.get(&group_id)
            && let Some(slot) = map.slots.get(&default_slot_id)
            && slot.chase_enabled
        {
            let spec = map.effective_pre_trigger(slot);
            active_slots_by_group.insert(group_id, default_slot_id);
            emit_slot_triggers(
                map,
                slot,
                chase_tick,
                chase_tick.saturating_add(spec.hold_ticks),
                true,
                policy.emit_bank_and_program,
                &mut next_seq,
                &mut emitted_events,
            );
            diagnostics.push(format!(
                "分组 {} 在定位时刻 {} 无历史奏法，已回退至默认奏法「{}」（槽位 {}）",
                group_id, locate_tick, slot.name, default_slot_id
            ));
        }
    }

    sort_scheduled_events(&mut emitted_events);

    Ok(ChaseResolution {
        locate_tick,
        active_slots_by_group,
        emitted_events,
        diagnostics,
    })
}

#[cfg(test)]
mod tests;
