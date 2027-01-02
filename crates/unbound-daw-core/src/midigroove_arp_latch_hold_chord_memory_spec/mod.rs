use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const PPQ_BASE: u32 = 960;
const MAX_CHORD_NOTES: usize = 32;
const MAX_OCTAVE_SPAN: u8 = 4;
const MAX_HISTORY_SNAPSHOTS: usize = 64;
const MAX_MEMORY_SLOTS: usize = 64;
const MAX_MIDI_NOTE: u8 = 127;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpLatchMode {
    Off,
    HoldWhileAnyPressed,
    LatchToggle,
    LatchAccumulate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpTriggerOrder {
    AsPlayed,
    Up,
    Down,
    UpDownInclusive,
    UpDownExclusive,
    Converge,
    Diverge,
    RandomSeeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrderSwitchPolicy {
    Immediate,
    NextStep,
    NextBeat,
    CycleEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordMemoryMode {
    Disabled,
    SnapshotSingle,
    BankRecall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordTransitionPolicy {
    ReplaceNow,
    CrossfadeCycle,
    RetainCommonTones,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArpLatchSpecError {
    InvalidNote { note: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidOctaveSpan { span: u8, max_span: u8 },
    InvalidStepTicks { step_ticks: u64 },
    InvalidPpq { ppq: u32 },
    ChordCapacityExceeded { current: usize, max_notes: usize },
    MemorySlotNotFound { slot_id: u16 },
    MemorySlotLimitExceeded { max_slots: usize },
    MemoryDisabled,
    EmptyChordSnapshot,
    InvalidTransitionTick { current_tick: u64, target_tick: u64 },
}

impl Display for ArpLatchSpecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNote { note } => write!(f, "音符号超出合法范围（0..=127）：{note}"),
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值超出合法范围（1..=127）：{velocity}")
            }
            Self::InvalidOctaveSpan { span, max_span } => {
                write!(f, "八度跨度非法：{span}，允许范围为 1..={max_span}")
            }
            Self::InvalidStepTicks { step_ticks } => {
                write!(f, "步进时长必须大于 0 ticks：{step_ticks}")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "时间基准 PPQ 必须为正整数：{ppq}")
            }
            Self::ChordCapacityExceeded { current, max_notes } => {
                write!(f, "和弦音符数量超出上限：{current} > {max_notes}")
            }
            Self::MemorySlotNotFound { slot_id } => {
                write!(f, "未找到和弦记忆槽位：{slot_id}")
            }
            Self::MemorySlotLimitExceeded { max_slots } => {
                write!(f, "和弦记忆槽位数量超出上限：{max_slots}")
            }
            Self::MemoryDisabled => write!(f, "当前配置已禁用和弦记忆功能"),
            Self::EmptyChordSnapshot => write!(f, "无法保存空的和弦记忆快照"),
            Self::InvalidTransitionTick {
                current_tick,
                target_tick,
            } => write!(
                f,
                "切换目标时刻早于当前时刻：当前 {current_tick}，目标 {target_tick}"
            ),
        }
    }
}

impl Error for ArpLatchSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldNote {
    pub note: u8,
    pub velocity: u8,
    pub order_index: u64,
    pub pressed_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSnapshot {
    pub notes: Vec<HeldNote>,
    pub captured_tick: u64,
    pub root_pitch_class: u8,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingOrderSwitch {
    pub target_order: ArpTriggerOrder,
    pub policy: OrderSwitchPolicy,
    pub requested_tick: u64,
    pub effective_tick: u64,
    pub preserve_phase: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpLatchConfig {
    pub latch_mode: ArpLatchMode,
    pub trigger_order: ArpTriggerOrder,
    pub switch_policy: OrderSwitchPolicy,
    pub chord_memory_mode: ChordMemoryMode,
    pub transition_policy: ChordTransitionPolicy,
    pub octave_span: u8,
    pub step_ticks: u64,
    pub seed: u64,
    pub ppq: u32,
}

impl Default for ArpLatchConfig {
    fn default() -> Self {
        Self {
            latch_mode: ArpLatchMode::LatchToggle,
            trigger_order: ArpTriggerOrder::Up,
            switch_policy: OrderSwitchPolicy::NextBeat,
            chord_memory_mode: ChordMemoryMode::BankRecall,
            transition_policy: ChordTransitionPolicy::RetainCommonTones,
            octave_span: 1,
            step_ticks: u64::from(PPQ_BASE / 4),
            seed: 0x5EED_CAFE_1701_0216,
            ppq: PPQ_BASE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpStepEvent {
    pub step_index: u64,
    pub tick: u64,
    pub note: u8,
    pub velocity: u8,
    pub source_order: u64,
    pub active_order: ArpTriggerOrder,
    pub switched_on_step: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwitchAuditEntry {
    pub tick: u64,
    pub from_order: ArpTriggerOrder,
    pub to_order: ArpTriggerOrder,
    pub policy: OrderSwitchPolicy,
    pub applied_tick: u64,
    pub retained_notes: usize,
}

pub fn validate_config(config: &ArpLatchConfig) -> Result<(), ArpLatchSpecError> {
    if config.ppq == 0 {
        return Err(ArpLatchSpecError::InvalidPpq { ppq: config.ppq });
    }
    if config.octave_span == 0 || config.octave_span > MAX_OCTAVE_SPAN {
        return Err(ArpLatchSpecError::InvalidOctaveSpan {
            span: config.octave_span,
            max_span: MAX_OCTAVE_SPAN,
        });
    }
    if config.step_ticks == 0 {
        return Err(ArpLatchSpecError::InvalidStepTicks {
            step_ticks: config.step_ticks,
        });
    }
    Ok(())
}

pub fn splitmix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

pub fn compute_effective_tick(
    current_tick: u64,
    step_ticks: u64,
    cycle_steps: usize,
    step_cursor: usize,
    policy: OrderSwitchPolicy,
    ppq: u32,
) -> Result<u64, ArpLatchSpecError> {
    if step_ticks == 0 {
        return Err(ArpLatchSpecError::InvalidStepTicks { step_ticks });
    }
    if ppq == 0 {
        return Err(ArpLatchSpecError::InvalidPpq { ppq });
    }
    let effective = match policy {
        OrderSwitchPolicy::Immediate => current_tick,
        OrderSwitchPolicy::NextStep => {
            let rem = current_tick % step_ticks;
            if rem == 0 {
                current_tick.saturating_add(step_ticks)
            } else {
                current_tick.saturating_add(step_ticks - rem)
            }
        }
        OrderSwitchPolicy::NextBeat => {
            let beat = u64::from(ppq);
            let rem = current_tick % beat;
            if rem == 0 {
                current_tick.saturating_add(beat)
            } else {
                current_tick.saturating_add(beat - rem)
            }
        }
        OrderSwitchPolicy::CycleEnd => {
            if cycle_steps == 0 {
                current_tick
            } else {
                let remaining = cycle_steps.saturating_sub(step_cursor % cycle_steps);
                current_tick.saturating_add(step_ticks.saturating_mul(remaining as u64))
            }
        }
    };
    if effective < current_tick {
        return Err(ArpLatchSpecError::InvalidTransitionTick {
            current_tick,
            target_tick: effective,
        });
    }
    Ok(effective)
}

pub fn build_ordered_sequence(
    notes: &BTreeMap<u8, HeldNote>,
    order: ArpTriggerOrder,
    octave_span: u8,
    seed: u64,
) -> Vec<HeldNote> {
    if notes.is_empty() || octave_span == 0 {
        return Vec::new();
    }
    let mut base: Vec<HeldNote> = notes.values().copied().collect();
    if order == ArpTriggerOrder::AsPlayed {
        base.sort_by_key(|item| (item.order_index, item.note));
    } else {
        base.sort_by_key(|item| (item.note, item.order_index));
    }

    let mut expanded = Vec::with_capacity(base.len().saturating_mul(usize::from(octave_span)));
    for octave in 0..octave_span {
        let shift = octave.saturating_mul(12);
        for item in &base {
            let shifted = item.note.saturating_add(shift).min(MAX_MIDI_NOTE);
            expanded.push(HeldNote {
                note: shifted,
                velocity: item.velocity,
                order_index: item.order_index,
                pressed_tick: item.pressed_tick,
            });
        }
    }

    match order {
        ArpTriggerOrder::AsPlayed | ArpTriggerOrder::Up => expanded,
        ArpTriggerOrder::Down => {
            expanded.reverse();
            expanded
        }
        ArpTriggerOrder::UpDownInclusive => {
            if expanded.len() <= 1 {
                return expanded;
            }
            let mut down = expanded.clone();
            down.reverse();
            expanded.extend(down);
            expanded
        }
        ArpTriggerOrder::UpDownExclusive => {
            if expanded.len() <= 2 {
                return expanded;
            }
            let mut down: Vec<HeldNote> = expanded[1..expanded.len() - 1].to_vec();
            down.reverse();
            expanded.extend(down);
            expanded
        }
        ArpTriggerOrder::Converge => {
            let mut out = Vec::with_capacity(expanded.len());
            let mut left = 0usize;
            let mut right = expanded.len().saturating_sub(1);
            let mut take_left = true;
            while left <= right {
                if take_left {
                    out.push(expanded[left]);
                    left = left.saturating_add(1);
                } else {
                    out.push(expanded[right]);
                    if right == 0 {
                        break;
                    }
                    right = right.saturating_sub(1);
                }
                take_left = !take_left;
            }
            out
        }
        ArpTriggerOrder::Diverge => {
            let len = expanded.len();
            if len <= 1 {
                return expanded;
            }
            let mut out = Vec::with_capacity(len);
            let mid = (len - 1) / 2;
            out.push(expanded[mid]);
            let mut offset = 1usize;
            while out.len() < len {
                if let Some(next_right) = mid.checked_add(offset)
                    && next_right < len
                {
                    out.push(expanded[next_right]);
                }
                if let Some(next_left) = mid.checked_sub(offset) {
                    out.push(expanded[next_left]);
                }
                offset = offset.saturating_add(1);
            }
            out
        }
        ArpTriggerOrder::RandomSeeded => {
            let mut keyed: Vec<(u64, u8, HeldNote)> = expanded
                .into_iter()
                .enumerate()
                .map(|(idx, item)| {
                    let mixed = splitmix64(
                        seed ^ u64::from(item.note).rotate_left(17)
                            ^ (idx as u64).wrapping_mul(0x517C_C1B7_2722_0A95),
                    );
                    (mixed, item.note, item)
                })
                .collect();
            keyed.sort_by_key(|(hash, note, _)| (*hash, *note));
            keyed.into_iter().map(|(_, _, item)| item).collect()
        }
    }
}

pub fn common_tone_partition(
    current: &BTreeSet<u8>,
    incoming: &BTreeSet<u8>,
) -> (BTreeSet<u8>, BTreeSet<u8>, BTreeSet<u8>) {
    let retained: BTreeSet<u8> = current.intersection(incoming).copied().collect();
    let added: BTreeSet<u8> = incoming.difference(current).copied().collect();
    let removed: BTreeSet<u8> = current.difference(incoming).copied().collect();
    (retained, added, removed)
}

#[derive(Debug, Clone)]
pub struct ArpLatchEngine {
    config: ArpLatchConfig,
    physical_held: BTreeMap<u8, HeldNote>,
    latched_notes: BTreeMap<u8, HeldNote>,
    memory_bank: BTreeMap<u16, ChordSnapshot>,
    active_order: ArpTriggerOrder,
    pending_switch: Option<PendingOrderSwitch>,
    pending_chord: Option<ChordSnapshot>,
    step_cursor: usize,
    total_steps: u64,
    next_order_index: u64,
    history: Vec<SwitchAuditEntry>,
}

impl ArpLatchEngine {
    pub fn new(config: ArpLatchConfig) -> Result<Self, ArpLatchSpecError> {
        validate_config(&config)?;
        Ok(Self {
            active_order: config.trigger_order,
            config,
            physical_held: BTreeMap::new(),
            latched_notes: BTreeMap::new(),
            memory_bank: BTreeMap::new(),
            pending_switch: None,
            pending_chord: None,
            step_cursor: 0,
            total_steps: 0,
            next_order_index: 0,
            history: Vec::new(),
        })
    }

    pub fn config(&self) -> &ArpLatchConfig {
        &self.config
    }

    pub fn active_order(&self) -> ArpTriggerOrder {
        self.active_order
    }

    pub fn pending_switch(&self) -> Option<&PendingOrderSwitch> {
        self.pending_switch.as_ref()
    }

    pub fn physical_count(&self) -> usize {
        self.physical_held.len()
    }

    pub fn latched_count(&self) -> usize {
        self.latched_notes.len()
    }

    pub fn step_cursor(&self) -> usize {
        self.step_cursor
    }

    pub fn audit_history(&self) -> &[SwitchAuditEntry] {
        &self.history
    }

    pub fn active_notes_set(&self) -> BTreeSet<u8> {
        self.latched_notes.keys().copied().collect()
    }

    pub fn active_sequence(&self) -> Vec<HeldNote> {
        build_ordered_sequence(
            &self.latched_notes,
            self.active_order,
            self.config.octave_span,
            self.config.seed,
        )
    }

    pub fn note_on(&mut self, note: u8, velocity: u8, tick: u64) -> Result<(), ArpLatchSpecError> {
        if note > MAX_MIDI_NOTE {
            return Err(ArpLatchSpecError::InvalidNote { note });
        }
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&velocity) {
            return Err(ArpLatchSpecError::InvalidVelocity { velocity });
        }

        let was_physical_empty = self.physical_held.is_empty();
        let entry = HeldNote {
            note,
            velocity,
            order_index: self.next_order_index,
            pressed_tick: tick,
        };
        self.next_order_index = self.next_order_index.saturating_add(1);

        if !self.physical_held.contains_key(&note) && self.physical_held.len() >= MAX_CHORD_NOTES {
            return Err(ArpLatchSpecError::ChordCapacityExceeded {
                current: self.physical_held.len() + 1,
                max_notes: MAX_CHORD_NOTES,
            });
        }
        self.physical_held.insert(note, entry);

        match self.config.latch_mode {
            ArpLatchMode::Off | ArpLatchMode::HoldWhileAnyPressed => {
                if !self.latched_notes.contains_key(&note)
                    && self.latched_notes.len() >= MAX_CHORD_NOTES
                {
                    return Err(ArpLatchSpecError::ChordCapacityExceeded {
                        current: self.latched_notes.len() + 1,
                        max_notes: MAX_CHORD_NOTES,
                    });
                }
                self.latched_notes.insert(note, entry);
            }
            ArpLatchMode::LatchToggle => {
                if was_physical_empty && !self.latched_notes.is_empty() {
                    let mut incoming = BTreeMap::new();
                    incoming.insert(note, entry);
                    self.apply_chord_transition(incoming, tick);
                } else {
                    if !self.latched_notes.contains_key(&note)
                        && self.latched_notes.len() >= MAX_CHORD_NOTES
                    {
                        return Err(ArpLatchSpecError::ChordCapacityExceeded {
                            current: self.latched_notes.len() + 1,
                            max_notes: MAX_CHORD_NOTES,
                        });
                    }
                    self.latched_notes.insert(note, entry);
                }
            }
            ArpLatchMode::LatchAccumulate => {
                if !self.latched_notes.contains_key(&note)
                    && self.latched_notes.len() >= MAX_CHORD_NOTES
                {
                    return Err(ArpLatchSpecError::ChordCapacityExceeded {
                        current: self.latched_notes.len() + 1,
                        max_notes: MAX_CHORD_NOTES,
                    });
                }
                self.latched_notes.insert(note, entry);
            }
        }
        Ok(())
    }

    pub fn note_off(&mut self, note: u8, _tick: u64) -> Result<(), ArpLatchSpecError> {
        if note > MAX_MIDI_NOTE {
            return Err(ArpLatchSpecError::InvalidNote { note });
        }
        self.physical_held.remove(&note);
        match self.config.latch_mode {
            ArpLatchMode::Off => {
                self.latched_notes.remove(&note);
            }
            ArpLatchMode::HoldWhileAnyPressed => {
                if self.physical_held.is_empty() {
                    self.latched_notes.clear();
                    self.step_cursor = 0;
                }
            }
            ArpLatchMode::LatchToggle | ArpLatchMode::LatchAccumulate => {}
        }
        Ok(())
    }

    pub fn clear_latch(&mut self) {
        self.latched_notes.clear();
        self.pending_chord = None;
        self.step_cursor = 0;
    }

    pub fn save_chord_memory(
        &mut self,
        slot_id: u16,
        label: String,
        tick: u64,
    ) -> Result<ChordSnapshot, ArpLatchSpecError> {
        if self.config.chord_memory_mode == ChordMemoryMode::Disabled {
            return Err(ArpLatchSpecError::MemoryDisabled);
        }
        if self.latched_notes.is_empty() {
            return Err(ArpLatchSpecError::EmptyChordSnapshot);
        }
        let target_slot = match self.config.chord_memory_mode {
            ChordMemoryMode::Disabled => return Err(ArpLatchSpecError::MemoryDisabled),
            ChordMemoryMode::SnapshotSingle => 0,
            ChordMemoryMode::BankRecall => slot_id,
        };
        if !self.memory_bank.contains_key(&target_slot)
            && self.memory_bank.len() >= MAX_MEMORY_SLOTS
        {
            return Err(ArpLatchSpecError::MemorySlotLimitExceeded {
                max_slots: MAX_MEMORY_SLOTS,
            });
        }
        let mut notes: Vec<HeldNote> = self.latched_notes.values().copied().collect();
        notes.sort_by_key(|item| (item.order_index, item.note));
        let root_pitch_class = notes.iter().map(|item| item.note).min().unwrap_or(0) % 12;
        let snapshot = ChordSnapshot {
            notes,
            captured_tick: tick,
            root_pitch_class,
            label,
        };
        self.memory_bank.insert(target_slot, snapshot.clone());
        Ok(snapshot)
    }

    pub fn recall_chord_memory(
        &mut self,
        slot_id: u16,
        tick: u64,
    ) -> Result<(), ArpLatchSpecError> {
        if self.config.chord_memory_mode == ChordMemoryMode::Disabled {
            return Err(ArpLatchSpecError::MemoryDisabled);
        }
        let target_slot = match self.config.chord_memory_mode {
            ChordMemoryMode::Disabled => return Err(ArpLatchSpecError::MemoryDisabled),
            ChordMemoryMode::SnapshotSingle => 0,
            ChordMemoryMode::BankRecall => slot_id,
        };
        let snapshot = self.memory_bank.get(&target_slot).cloned().ok_or(
            ArpLatchSpecError::MemorySlotNotFound {
                slot_id: target_slot,
            },
        )?;
        match self.config.transition_policy {
            ChordTransitionPolicy::CrossfadeCycle => {
                self.pending_chord = Some(snapshot);
            }
            ChordTransitionPolicy::ReplaceNow | ChordTransitionPolicy::RetainCommonTones => {
                let mut incoming = BTreeMap::new();
                for item in snapshot.notes {
                    incoming.insert(item.note, item);
                }
                self.apply_chord_transition(incoming, tick);
            }
        }
        Ok(())
    }

    pub fn request_order_switch(
        &mut self,
        target_order: ArpTriggerOrder,
        policy: OrderSwitchPolicy,
        current_tick: u64,
        preserve_phase: bool,
    ) -> Result<PendingOrderSwitch, ArpLatchSpecError> {
        let cycle_steps = self.active_sequence().len();
        let effective_tick = compute_effective_tick(
            current_tick,
            self.config.step_ticks,
            cycle_steps,
            self.step_cursor,
            policy,
            self.config.ppq,
        )?;
        let pending = PendingOrderSwitch {
            target_order,
            policy,
            requested_tick: current_tick,
            effective_tick,
            preserve_phase,
        };
        if policy == OrderSwitchPolicy::Immediate {
            self.apply_order_switch(pending, current_tick);
        } else {
            self.pending_switch = Some(pending);
        }
        Ok(pending)
    }

    pub fn advance_step(
        &mut self,
        current_tick: u64,
    ) -> Result<Option<ArpStepEvent>, ArpLatchSpecError> {
        let mut switched_on_step = false;
        let pre_seq_len = self.active_sequence().len();
        if let Some(pending_chord) = self.pending_chord.clone()
            && (pre_seq_len == 0 || self.step_cursor == 0)
        {
            let mut incoming = BTreeMap::new();
            for item in pending_chord.notes {
                incoming.insert(item.note, item);
            }
            self.apply_chord_transition(incoming, current_tick);
            self.pending_chord = None;
        }

        if let Some(pending) = self.pending_switch
            && current_tick >= pending.effective_tick
        {
            self.apply_order_switch(pending, current_tick);
            switched_on_step = true;
        }

        let seq = self.active_sequence();
        if seq.is_empty() {
            return Ok(None);
        }
        let idx = self.step_cursor % seq.len();
        let chosen = seq[idx];
        let event = ArpStepEvent {
            step_index: self.total_steps,
            tick: current_tick,
            note: chosen.note,
            velocity: chosen.velocity,
            source_order: chosen.order_index,
            active_order: self.active_order,
            switched_on_step,
        };
        self.total_steps = self.total_steps.saturating_add(1);
        self.step_cursor = (idx + 1) % seq.len();
        Ok(Some(event))
    }

    fn apply_chord_transition(&mut self, incoming: BTreeMap<u8, HeldNote>, _tick: u64) {
        match self.config.transition_policy {
            ChordTransitionPolicy::ReplaceNow | ChordTransitionPolicy::CrossfadeCycle => {
                self.latched_notes = incoming;
                self.step_cursor = 0;
            }
            ChordTransitionPolicy::RetainCommonTones => {
                let current_keys: BTreeSet<u8> = self.latched_notes.keys().copied().collect();
                let incoming_keys: BTreeSet<u8> = incoming.keys().copied().collect();
                let (retained, added, removed) =
                    common_tone_partition(&current_keys, &incoming_keys);
                for note in removed {
                    self.latched_notes.remove(&note);
                }
                for note in added {
                    if let Some(item) = incoming.get(&note) {
                        self.latched_notes.insert(note, *item);
                    }
                }
                for note in retained {
                    if let (Some(existing), Some(next_item)) =
                        (self.latched_notes.get_mut(&note), incoming.get(&note))
                    {
                        existing.velocity = next_item.velocity;
                    }
                }
                let seq_len = self.active_sequence().len();
                if seq_len == 0 {
                    self.step_cursor = 0;
                } else {
                    self.step_cursor %= seq_len;
                }
            }
        }
    }

    fn apply_order_switch(&mut self, pending: PendingOrderSwitch, applied_tick: u64) {
        let from_order = self.active_order;
        self.active_order = pending.target_order;
        self.pending_switch = None;
        let next_len = self.active_sequence().len();
        if !pending.preserve_phase || next_len == 0 {
            self.step_cursor = 0;
        } else {
            self.step_cursor %= next_len;
        }
        let entry = SwitchAuditEntry {
            tick: pending.requested_tick,
            from_order,
            to_order: pending.target_order,
            policy: pending.policy,
            applied_tick,
            retained_notes: self.latched_notes.len(),
        };
        if self.history.len() >= MAX_HISTORY_SNAPSHOTS {
            self.history.remove(0);
        }
        self.history.push(entry);
    }
}

#[cfg(test)]
mod tests;
