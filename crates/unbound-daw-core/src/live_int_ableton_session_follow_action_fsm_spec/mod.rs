use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FollowActionKind {
    NoAction,
    Stop,
    PlayAgain,
    Previous,
    Next,
    First,
    Last,
    Any,
    Other,
    JumpToSlot(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FollowActionQuantization {
    Immediate,
    EighthNote,
    QuarterNote,
    HalfNote,
    OneBar,
    TwoBars,
    FourBars,
    EightBars,
    CustomBeats(u32),
}

impl FollowActionQuantization {
    pub fn grid_ticks(self, ppq: u32, beats_per_bar: u32) -> u64 {
        let ppq_u64 = u64::from(ppq);
        let bar_ticks = ppq_u64.saturating_mul(u64::from(beats_per_bar));
        match self {
            Self::Immediate => 0,
            Self::EighthNote => (ppq_u64 / 2).max(1),
            Self::QuarterNote => ppq_u64.max(1),
            Self::HalfNote => ppq_u64.saturating_mul(2).max(1),
            Self::OneBar => bar_ticks.max(1),
            Self::TwoBars => bar_ticks.saturating_mul(2).max(1),
            Self::FourBars => bar_ticks.saturating_mul(4).max(1),
            Self::EightBars => bar_ticks.saturating_mul(8).max(1),
            Self::CustomBeats(beats) => ppq_u64.saturating_mul(u64::from(beats.max(1))).max(1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FollowActionTriggerMode {
    Unlinked,
    LinkedToClipLength,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionChancePair {
    pub action_a: FollowActionKind,
    pub action_b: FollowActionKind,
    pub weight_a: u32,
    pub weight_b: u32,
    pub enabled: bool,
}

impl FollowActionChancePair {
    pub fn total_weight(&self) -> u64 {
        u64::from(self.weight_a).saturating_add(u64::from(self.weight_b))
    }

    pub fn select_for_roll(&self, roll: u64) -> Option<FollowActionKind> {
        if !self.enabled {
            return Some(FollowActionKind::NoAction);
        }
        let total = self.total_weight();
        if total == 0 {
            return None;
        }
        let normalized = roll % total;
        if normalized < u64::from(self.weight_a) {
            Some(self.action_a)
        } else {
            Some(self.action_b)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionSlotConfig {
    pub slot_index: usize,
    pub has_clip: bool,
    pub clip_length_ticks: u64,
    pub trigger_mode: FollowActionTriggerMode,
    pub action_time_ticks: u64,
    pub quantization: FollowActionQuantization,
    pub chance_pair: FollowActionChancePair,
    pub max_consecutive_plays: Option<u32>,
    pub follow_after_max: FollowActionKind,
}

impl FollowActionSlotConfig {
    pub fn effective_eval_offset_ticks(&self) -> u64 {
        match self.trigger_mode {
            FollowActionTriggerMode::Unlinked => self.action_time_ticks,
            FollowActionTriggerMode::LinkedToClipLength => self.clip_length_ticks,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FollowActionPhase {
    Idle,
    Armed,
    Counting,
    QuantizeWait,
    Triggered,
    Stopped,
    Suppressed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowActionError {
    InvalidPpq(u32),
    InvalidBeatsPerBar(u32),
    EmptyTrackSlots,
    DuplicateSlotIndex(usize),
    SlotNotRegistered(usize),
    SlotHasNoClip(usize),
    InvalidActionTime {
        slot_index: usize,
        ticks: u64,
    },
    InvalidClipLength {
        slot_index: usize,
        ticks: u64,
    },
    ZeroTotalWeight(usize),
    InvalidMaxConsecutive(usize),
    InvalidJumpTarget {
        from_slot: usize,
        target_slot: usize,
    },
    NoSelectableTarget(usize),
    TickRegression {
        current_tick: u64,
        next_tick: u64,
    },
    InvalidPhase {
        current: FollowActionPhase,
        action: &'static str,
    },
}

impl fmt::Display for FollowActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => write!(f, "无效的每四分音符刻度数：{ppq}"),
            Self::InvalidBeatsPerBar(beats) => write!(f, "无效的每小节拍数：{beats}"),
            Self::EmptyTrackSlots => write!(f, "轨道网格槽位集合为空，无法校验后继动作"),
            Self::DuplicateSlotIndex(slot) => write!(f, "槽位索引重复注册：{slot}"),
            Self::SlotNotRegistered(slot) => write!(f, "槽位未注册：{slot}"),
            Self::SlotHasNoClip(slot) => write!(f, "槽位 {slot} 不包含有效片段，无法触发播放"),
            Self::InvalidActionTime { slot_index, ticks } => {
                write!(f, "槽位 {slot_index} 的后继触发偏移无效：{ticks}")
            }
            Self::InvalidClipLength { slot_index, ticks } => {
                write!(f, "槽位 {slot_index} 的片段长度无效：{ticks}")
            }
            Self::ZeroTotalWeight(slot) => {
                write!(f, "槽位 {slot} 已启用后继动作但总权重为 0")
            }
            Self::InvalidMaxConsecutive(slot) => {
                write!(f, "槽位 {slot} 的连拍上限必须大于 0")
            }
            Self::InvalidJumpTarget {
                from_slot,
                target_slot,
            } => write!(
                f,
                "槽位 {from_slot} 的显式跳转目标 {target_slot} 不存在或无有效片段"
            ),
            Self::NoSelectableTarget(slot) => {
                write!(f, "槽位 {slot} 的后继动作没有可选目标片段")
            }
            Self::TickRegression {
                current_tick,
                next_tick,
            } => write!(f, "时钟刻度不可回退：当前 {current_tick}，目标 {next_tick}"),
            Self::InvalidPhase { current, action } => {
                write!(f, "当前状态 {current:?} 不允许执行操作：{action}")
            }
        }
    }
}

impl Error for FollowActionError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionTransitionRecord {
    pub sequence: u64,
    pub tick: u64,
    pub from_slot: Option<usize>,
    pub to_slot: Option<usize>,
    pub chosen_action: FollowActionKind,
    pub from_phase: FollowActionPhase,
    pub to_phase: FollowActionPhase,
    pub consecutive_count_at_trigger: u32,
    pub forced_by_consecutive_cap: bool,
    pub prng_roll: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionSnapshot {
    pub phase: FollowActionPhase,
    pub active_slot: Option<usize>,
    pub pending_target_slot: Option<usize>,
    pub pending_action: Option<FollowActionKind>,
    pub current_tick: u64,
    pub slot_start_tick: u64,
    pub next_eval_tick: Option<u64>,
    pub quantized_launch_tick: Option<u64>,
    pub consecutive_plays: u32,
    pub total_triggers: u64,
    pub total_suppressions: u64,
    pub prng_state: u64,
    pub slot_play_counts: BTreeMap<usize, u64>,
}

pub fn step_prng(state: u64) -> u64 {
    let mut x = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

pub fn quantize_up_to_grid(tick: u64, grid_ticks: u64) -> u64 {
    if grid_ticks == 0 {
        return tick;
    }
    let rem = tick % grid_ticks;
    if rem == 0 {
        tick
    } else {
        tick.saturating_add(grid_ticks - rem)
    }
}

pub fn build_default_slot_config(
    slot_index: usize,
    clip_length_ticks: u64,
    action_a: FollowActionKind,
    action_b: FollowActionKind,
    weight_a: u32,
    weight_b: u32,
) -> FollowActionSlotConfig {
    FollowActionSlotConfig {
        slot_index,
        has_clip: true,
        clip_length_ticks,
        trigger_mode: FollowActionTriggerMode::LinkedToClipLength,
        action_time_ticks: clip_length_ticks,
        quantization: FollowActionQuantization::OneBar,
        chance_pair: FollowActionChancePair {
            action_a,
            action_b,
            weight_a,
            weight_b,
            enabled: true,
        },
        max_consecutive_plays: None,
        follow_after_max: FollowActionKind::Next,
    }
}

#[derive(Debug, Clone)]
pub struct FollowActionFsm {
    ppq: u32,
    beats_per_bar: u32,
    initial_seed: u64,
    prng_state: u64,
    max_history: usize,
    slots: BTreeMap<usize, FollowActionSlotConfig>,
    phase: FollowActionPhase,
    active_slot: Option<usize>,
    pending_action: Option<FollowActionKind>,
    pending_target_slot: Option<usize>,
    current_tick: u64,
    slot_start_tick: u64,
    next_eval_tick: Option<u64>,
    quantized_launch_tick: Option<u64>,
    consecutive_plays: u32,
    total_triggers: u64,
    total_suppressions: u64,
    sequence: u64,
    slot_play_counts: BTreeMap<usize, u64>,
    history: Vec<FollowActionTransitionRecord>,
}

impl FollowActionFsm {
    pub fn new(
        ppq: u32,
        beats_per_bar: u32,
        seed: u64,
        max_history: usize,
    ) -> Result<Self, FollowActionError> {
        if ppq == 0 {
            return Err(FollowActionError::InvalidPpq(ppq));
        }
        if beats_per_bar == 0 {
            return Err(FollowActionError::InvalidBeatsPerBar(beats_per_bar));
        }
        Ok(Self {
            ppq,
            beats_per_bar,
            initial_seed: seed,
            prng_state: seed,
            max_history,
            slots: BTreeMap::new(),
            phase: FollowActionPhase::Idle,
            active_slot: None,
            pending_action: None,
            pending_target_slot: None,
            current_tick: 0,
            slot_start_tick: 0,
            next_eval_tick: None,
            quantized_launch_tick: None,
            consecutive_plays: 0,
            total_triggers: 0,
            total_suppressions: 0,
            sequence: 0,
            slot_play_counts: BTreeMap::new(),
            history: Vec::new(),
        })
    }

    pub fn register_slot(
        &mut self,
        config: FollowActionSlotConfig,
    ) -> Result<(), FollowActionError> {
        if self.slots.contains_key(&config.slot_index) {
            return Err(FollowActionError::DuplicateSlotIndex(config.slot_index));
        }
        self.validate_slot_local(&config)?;
        self.slots.insert(config.slot_index, config);
        Ok(())
    }

    fn validate_slot_local(
        &self,
        config: &FollowActionSlotConfig,
    ) -> Result<(), FollowActionError> {
        if config.has_clip && config.clip_length_ticks == 0 {
            return Err(FollowActionError::InvalidClipLength {
                slot_index: config.slot_index,
                ticks: config.clip_length_ticks,
            });
        }
        if config.has_clip
            && config.trigger_mode == FollowActionTriggerMode::Unlinked
            && config.action_time_ticks == 0
        {
            return Err(FollowActionError::InvalidActionTime {
                slot_index: config.slot_index,
                ticks: config.action_time_ticks,
            });
        }
        if config.chance_pair.enabled && config.chance_pair.total_weight() == 0 {
            return Err(FollowActionError::ZeroTotalWeight(config.slot_index));
        }
        if let Some(cap) = config.max_consecutive_plays
            && cap == 0
        {
            return Err(FollowActionError::InvalidMaxConsecutive(config.slot_index));
        }
        Ok(())
    }

    pub fn validate_all(&self) -> Result<(), FollowActionError> {
        if self.slots.is_empty() {
            return Err(FollowActionError::EmptyTrackSlots);
        }
        for config in self.slots.values() {
            self.validate_slot_local(config)?;
            for action in [
                config.chance_pair.action_a,
                config.chance_pair.action_b,
                config.follow_after_max,
            ] {
                if let FollowActionKind::JumpToSlot(target) = action {
                    match self.slots.get(&target) {
                        Some(slot) if slot.has_clip => {}
                        _ => {
                            return Err(FollowActionError::InvalidJumpTarget {
                                from_slot: config.slot_index,
                                target_slot: target,
                            });
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn populated_slots(&self) -> BTreeSet<usize> {
        self.slots
            .iter()
            .filter_map(|(&idx, cfg)| if cfg.has_clip { Some(idx) } else { None })
            .collect()
    }

    pub fn phase(&self) -> FollowActionPhase {
        self.phase
    }

    pub fn active_slot(&self) -> Option<usize> {
        self.active_slot
    }

    pub fn consecutive_plays(&self) -> u32 {
        self.consecutive_plays
    }

    pub fn history(&self) -> &[FollowActionTransitionRecord] {
        &self.history
    }

    pub fn snapshot(&self) -> FollowActionSnapshot {
        FollowActionSnapshot {
            phase: self.phase,
            active_slot: self.active_slot,
            pending_target_slot: self.pending_target_slot,
            pending_action: self.pending_action,
            current_tick: self.current_tick,
            slot_start_tick: self.slot_start_tick,
            next_eval_tick: self.next_eval_tick,
            quantized_launch_tick: self.quantized_launch_tick,
            consecutive_plays: self.consecutive_plays,
            total_triggers: self.total_triggers,
            total_suppressions: self.total_suppressions,
            prng_state: self.prng_state,
            slot_play_counts: self.slot_play_counts.clone(),
        }
    }

    pub fn reset(&mut self, seed: Option<u64>) {
        let next_seed = seed.unwrap_or(self.initial_seed);
        self.initial_seed = next_seed;
        self.prng_state = next_seed;
        self.phase = FollowActionPhase::Idle;
        self.active_slot = None;
        self.pending_action = None;
        self.pending_target_slot = None;
        self.current_tick = 0;
        self.slot_start_tick = 0;
        self.next_eval_tick = None;
        self.quantized_launch_tick = None;
        self.consecutive_plays = 0;
        self.total_triggers = 0;
        self.total_suppressions = 0;
        self.sequence = 0;
        self.slot_play_counts.clear();
        self.history.clear();
    }

    fn check_tick(&mut self, tick: u64) -> Result<(), FollowActionError> {
        if tick < self.current_tick {
            return Err(FollowActionError::TickRegression {
                current_tick: self.current_tick,
                next_tick: tick,
            });
        }
        self.current_tick = tick;
        Ok(())
    }

    fn next_roll(&mut self) -> u64 {
        let value = step_prng(self.prng_state);
        self.prng_state = value;
        value
    }

    fn push_record(
        &mut self,
        tick: u64,
        from_slot: Option<usize>,
        to_slot: Option<usize>,
        chosen_action: FollowActionKind,
        from_phase: FollowActionPhase,
        to_phase: FollowActionPhase,
        consecutive_count_at_trigger: u32,
        forced_by_consecutive_cap: bool,
        prng_roll: Option<u64>,
    ) -> FollowActionTransitionRecord {
        self.sequence = self.sequence.saturating_add(1);
        let record = FollowActionTransitionRecord {
            sequence: self.sequence,
            tick,
            from_slot,
            to_slot,
            chosen_action,
            from_phase,
            to_phase,
            consecutive_count_at_trigger,
            forced_by_consecutive_cap,
            prng_roll,
        };
        if self.max_history > 0 {
            if self.history.len() >= self.max_history {
                self.history.remove(0);
            }
            self.history.push(record.clone());
        }
        record
    }

    fn enter_slot(
        &mut self,
        slot_index: usize,
        tick: u64,
        from_slot: Option<usize>,
        chosen_action: FollowActionKind,
        forced_by_cap: bool,
        prng_roll: Option<u64>,
    ) -> Result<FollowActionTransitionRecord, FollowActionError> {
        let cfg = self
            .slots
            .get(&slot_index)
            .ok_or(FollowActionError::SlotNotRegistered(slot_index))?
            .clone();
        if !cfg.has_clip {
            return Err(FollowActionError::SlotHasNoClip(slot_index));
        }
        let from_phase = self.phase;
        if from_slot == Some(slot_index) {
            self.consecutive_plays = self.consecutive_plays.saturating_add(1);
        } else {
            self.consecutive_plays = 1;
        }
        self.active_slot = Some(slot_index);
        self.slot_start_tick = tick;
        self.pending_action = None;
        self.pending_target_slot = None;
        self.quantized_launch_tick = None;
        let entry = self.slot_play_counts.entry(slot_index).or_insert(0);
        *entry = entry.saturating_add(1);

        let to_phase = if cfg.chance_pair.enabled || cfg.max_consecutive_plays.is_some() {
            let offset = cfg.effective_eval_offset_ticks();
            self.next_eval_tick = Some(tick.saturating_add(offset));
            FollowActionPhase::Counting
        } else {
            self.next_eval_tick = None;
            FollowActionPhase::Armed
        };
        self.phase = to_phase;

        let count_snapshot = self.consecutive_plays;
        Ok(self.push_record(
            tick,
            from_slot,
            Some(slot_index),
            chosen_action,
            from_phase,
            to_phase,
            count_snapshot,
            forced_by_cap,
            prng_roll,
        ))
    }

    pub fn launch_slot(
        &mut self,
        slot_index: usize,
        tick: u64,
    ) -> Result<FollowActionTransitionRecord, FollowActionError> {
        self.check_tick(tick)?;
        let from_slot = self.active_slot;
        self.enter_slot(
            slot_index,
            tick,
            from_slot,
            FollowActionKind::JumpToSlot(slot_index),
            false,
            None,
        )
    }

    pub fn stop(&mut self, tick: u64) -> Result<FollowActionTransitionRecord, FollowActionError> {
        self.check_tick(tick)?;
        let from_phase = self.phase;
        let from_slot = self.active_slot;
        let count_snapshot = self.consecutive_plays;
        self.phase = FollowActionPhase::Stopped;
        self.active_slot = None;
        self.pending_action = None;
        self.pending_target_slot = None;
        self.next_eval_tick = None;
        self.quantized_launch_tick = None;
        self.consecutive_plays = 0;
        Ok(self.push_record(
            tick,
            from_slot,
            None,
            FollowActionKind::Stop,
            from_phase,
            FollowActionPhase::Stopped,
            count_snapshot,
            false,
            None,
        ))
    }

    pub fn suppress(
        &mut self,
        tick: u64,
    ) -> Result<FollowActionTransitionRecord, FollowActionError> {
        self.check_tick(tick)?;
        if self.phase == FollowActionPhase::Idle || self.phase == FollowActionPhase::Stopped {
            return Err(FollowActionError::InvalidPhase {
                current: self.phase,
                action: "抑制后继动作",
            });
        }
        let from_phase = self.phase;
        let from_slot = self.active_slot;
        let count_snapshot = self.consecutive_plays;
        self.phase = FollowActionPhase::Suppressed;
        self.pending_action = None;
        self.pending_target_slot = None;
        self.quantized_launch_tick = None;
        self.total_suppressions = self.total_suppressions.saturating_add(1);
        Ok(self.push_record(
            tick,
            from_slot,
            from_slot,
            FollowActionKind::NoAction,
            from_phase,
            FollowActionPhase::Suppressed,
            count_snapshot,
            false,
            None,
        ))
    }

    pub fn resume(&mut self, tick: u64) -> Result<FollowActionTransitionRecord, FollowActionError> {
        self.check_tick(tick)?;
        if self.phase != FollowActionPhase::Suppressed {
            return Err(FollowActionError::InvalidPhase {
                current: self.phase,
                action: "恢复后继动作",
            });
        }
        let active = self.active_slot.ok_or(FollowActionError::InvalidPhase {
            current: self.phase,
            action: "恢复后继动作",
        })?;
        let cfg = self
            .slots
            .get(&active)
            .ok_or(FollowActionError::SlotNotRegistered(active))?
            .clone();
        let offset = cfg.effective_eval_offset_ticks();
        let next_eval = if self.next_eval_tick.unwrap_or(0) > tick {
            self.next_eval_tick
        } else {
            Some(tick.saturating_add(offset))
        };
        let from_phase = self.phase;
        self.phase = FollowActionPhase::Counting;
        self.next_eval_tick = next_eval;
        let count_snapshot = self.consecutive_plays;
        Ok(self.push_record(
            tick,
            Some(active),
            Some(active),
            FollowActionKind::NoAction,
            from_phase,
            FollowActionPhase::Counting,
            count_snapshot,
            false,
            None,
        ))
    }

    fn resolve_target_slot(
        &mut self,
        from_slot: usize,
        action: FollowActionKind,
    ) -> Result<(Option<usize>, Option<u64>), FollowActionError> {
        let populated: Vec<usize> = self.populated_slots().into_iter().collect();
        if populated.is_empty() {
            return Err(FollowActionError::NoSelectableTarget(from_slot));
        }
        let current_pos = populated.iter().position(|&idx| idx == from_slot);
        match action {
            FollowActionKind::NoAction => Ok((Some(from_slot), None)),
            FollowActionKind::Stop => Ok((None, None)),
            FollowActionKind::PlayAgain => Ok((Some(from_slot), None)),
            FollowActionKind::First => Ok((populated.first().copied(), None)),
            FollowActionKind::Last => Ok((populated.last().copied(), None)),
            FollowActionKind::Next => {
                let target = match current_pos {
                    Some(pos) => populated[(pos + 1) % populated.len()],
                    None => populated[0],
                };
                Ok((Some(target), None))
            }
            FollowActionKind::Previous => {
                let target = match current_pos {
                    Some(pos) => {
                        if pos == 0 {
                            populated[populated.len() - 1]
                        } else {
                            populated[pos - 1]
                        }
                    }
                    None => populated[populated.len() - 1],
                };
                Ok((Some(target), None))
            }
            FollowActionKind::Any => {
                let roll = self.next_roll();
                let idx = (roll as usize) % populated.len();
                Ok((Some(populated[idx]), Some(roll)))
            }
            FollowActionKind::Other => {
                let candidates: Vec<usize> = populated
                    .into_iter()
                    .filter(|&idx| idx != from_slot)
                    .collect();
                if candidates.is_empty() {
                    return Err(FollowActionError::NoSelectableTarget(from_slot));
                }
                let roll = self.next_roll();
                let idx = (roll as usize) % candidates.len();
                Ok((Some(candidates[idx]), Some(roll)))
            }
            FollowActionKind::JumpToSlot(target) => match self.slots.get(&target) {
                Some(slot) if slot.has_clip => Ok((Some(target), None)),
                _ => Err(FollowActionError::InvalidJumpTarget {
                    from_slot,
                    target_slot: target,
                }),
            },
        }
    }

    pub fn advance_to(
        &mut self,
        target_tick: u64,
    ) -> Result<Vec<FollowActionTransitionRecord>, FollowActionError> {
        if target_tick < self.current_tick {
            return Err(FollowActionError::TickRegression {
                current_tick: self.current_tick,
                next_tick: target_tick,
            });
        }
        let mut records = Vec::new();
        let max_steps = 1024usize;
        let mut steps = 0usize;

        while steps < max_steps {
            steps = steps.saturating_add(1);
            match self.phase {
                FollowActionPhase::Counting => {
                    let Some(eval_tick) = self.next_eval_tick else {
                        break;
                    };
                    if eval_tick > target_tick {
                        break;
                    }
                    let Some(active) = self.active_slot else {
                        break;
                    };
                    let cfg = self
                        .slots
                        .get(&active)
                        .ok_or(FollowActionError::SlotNotRegistered(active))?
                        .clone();
                    self.current_tick = eval_tick;

                    let forced_by_cap = match cfg.max_consecutive_plays {
                        Some(cap) => self.consecutive_plays >= cap,
                        None => false,
                    };

                    let (chosen_action, mut prng_roll) = if forced_by_cap {
                        (cfg.follow_after_max, None)
                    } else if cfg.chance_pair.enabled {
                        let roll = self.next_roll();
                        let picked = cfg
                            .chance_pair
                            .select_for_roll(roll)
                            .ok_or(FollowActionError::ZeroTotalWeight(active))?;
                        (picked, Some(roll))
                    } else {
                        (FollowActionKind::NoAction, None)
                    };

                    let (resolved_target, target_roll) =
                        self.resolve_target_slot(active, chosen_action)?;
                    if target_roll.is_some() {
                        prng_roll = target_roll;
                    }

                    let grid = cfg.quantization.grid_ticks(self.ppq, self.beats_per_bar);
                    let launch_tick = quantize_up_to_grid(eval_tick, grid);

                    if chosen_action == FollowActionKind::NoAction {
                        let offset = cfg.effective_eval_offset_ticks();
                        self.next_eval_tick = Some(eval_tick.saturating_add(offset));
                        let count_snapshot = self.consecutive_plays;
                        let rec = self.push_record(
                            eval_tick,
                            Some(active),
                            Some(active),
                            FollowActionKind::NoAction,
                            FollowActionPhase::Counting,
                            FollowActionPhase::Counting,
                            count_snapshot,
                            forced_by_cap,
                            prng_roll,
                        );
                        records.push(rec);
                        continue;
                    }

                    self.pending_action = Some(chosen_action);
                    self.pending_target_slot = resolved_target;
                    self.next_eval_tick = None;
                    self.quantized_launch_tick = Some(launch_tick);
                    self.phase = FollowActionPhase::QuantizeWait;
                    let count_snapshot = self.consecutive_plays;
                    let rec = self.push_record(
                        eval_tick,
                        Some(active),
                        resolved_target,
                        chosen_action,
                        FollowActionPhase::Counting,
                        FollowActionPhase::QuantizeWait,
                        count_snapshot,
                        forced_by_cap,
                        prng_roll,
                    );
                    records.push(rec);
                }
                FollowActionPhase::QuantizeWait => {
                    let Some(launch_tick) = self.quantized_launch_tick else {
                        break;
                    };
                    if launch_tick > target_tick {
                        break;
                    }
                    self.current_tick = launch_tick;
                    let from_slot = self.active_slot;
                    let chosen_action = self.pending_action.unwrap_or(FollowActionKind::NoAction);
                    let target_slot = self.pending_target_slot;
                    self.phase = FollowActionPhase::Triggered;
                    self.total_triggers = self.total_triggers.saturating_add(1);

                    match target_slot {
                        None => {
                            let count_snapshot = self.consecutive_plays;
                            self.active_slot = None;
                            self.pending_action = None;
                            self.pending_target_slot = None;
                            self.next_eval_tick = None;
                            self.quantized_launch_tick = None;
                            self.consecutive_plays = 0;
                            self.phase = FollowActionPhase::Stopped;
                            let rec = self.push_record(
                                launch_tick,
                                from_slot,
                                None,
                                FollowActionKind::Stop,
                                FollowActionPhase::Triggered,
                                FollowActionPhase::Stopped,
                                count_snapshot,
                                false,
                                None,
                            );
                            records.push(rec);
                            break;
                        }
                        Some(target) => {
                            let rec = self.enter_slot(
                                target,
                                launch_tick,
                                from_slot,
                                chosen_action,
                                false,
                                None,
                            )?;
                            records.push(rec);
                        }
                    }
                }
                FollowActionPhase::Idle
                | FollowActionPhase::Armed
                | FollowActionPhase::Triggered
                | FollowActionPhase::Stopped
                | FollowActionPhase::Suppressed => break,
            }
        }

        self.current_tick = target_tick;
        Ok(records)
    }
}

#[cfg(test)]
mod tests;
