use std::fmt;

const MAX_SLOTS: usize = 512;
const MAX_WEIGHT: u32 = 100_000;
const MAX_HISTORY: usize = 1024;
const MAX_CHAIN_STEPS: u64 = 1_000_000;
const MAX_BEATS_PER_BAR: u8 = 32;
const MAX_SUB_BEATS: u16 = 96;
const MAX_DELAY_BARS: u32 = 1024;
const DEFAULT_TICKS_PER_BEAT: u32 = 960;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowActionError {
    EmptySlotList,
    TooManySlots {
        count: usize,
        limit: usize,
    },
    DuplicateSlotIndex {
        slot_index: usize,
    },
    SlotOutOfRange {
        slot_index: usize,
        slot_count: usize,
    },
    InvalidBeatsPerBar {
        beats_per_bar: u8,
    },
    InvalidTicksPerBeat {
        ticks_per_beat: u32,
    },
    InvalidSubBeat {
        sub_beats: u16,
        limit: u16,
    },
    DelayOutOfRange {
        bars: u32,
        limit: u32,
    },
    DelayZeroWhenRequired,
    DelayOverflow,
    ZeroTotalWeight,
    WeightOutOfRange {
        weight: u32,
        limit: u32,
    },
    InvalidJumpTarget {
        target: usize,
        slot_count: usize,
    },
    EmptyLabel {
        slot_index: usize,
    },
    ZeroSeed,
    InvalidMaxHistory {
        max_history: usize,
        limit: usize,
    },
    InvalidMaxChainSteps {
        max_chain_steps: u64,
        limit: u64,
    },
    InactiveSlot,
    StepLimitReached {
        limit: u64,
    },
}

impl FollowActionError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptySlotList => "片段槽位列表不能为空".to_string(),
            Self::TooManySlots { count, limit } => {
                format!("片段槽位数量 {count} 超出上限 {limit}")
            }
            Self::DuplicateSlotIndex { slot_index } => {
                format!("存在重复的片段槽位索引 {slot_index}")
            }
            Self::SlotOutOfRange {
                slot_index,
                slot_count,
            } => format!("片段槽位索引 {slot_index} 超出有效范围 0..{slot_count}"),
            Self::InvalidBeatsPerBar { beats_per_bar } => {
                format!("每小节拍数 {beats_per_bar} 无效，必须在 1..={MAX_BEATS_PER_BAR} 之间")
            }
            Self::InvalidTicksPerBeat { ticks_per_beat } => {
                format!("每拍刻度数 {ticks_per_beat} 无效，必须大于 0")
            }
            Self::InvalidSubBeat { sub_beats, limit } => {
                format!("细分拍数 {sub_beats} 超出上限 {limit}")
            }
            Self::DelayOutOfRange { bars, limit } => {
                format!("延迟小节数 {bars} 超出上限 {limit}")
            }
            Self::DelayZeroWhenRequired => "启用跟随动作时延迟时间必须大于 0".to_string(),
            Self::DelayOverflow => "延迟刻度换算发生整数溢出".to_string(),
            Self::ZeroTotalWeight => "双分支跟随动作权重之和必须大于 0".to_string(),
            Self::WeightOutOfRange { weight, limit } => {
                format!("分支权重 {weight} 超出上限 {limit}")
            }
            Self::InvalidJumpTarget { target, slot_count } => {
                format!("跳转目标槽位 {target} 超出有效范围 0..{slot_count}")
            }
            Self::EmptyLabel { slot_index } => {
                format!("片段槽位 {slot_index} 的名称不能为空")
            }
            Self::ZeroSeed => "确定性随机数种子不能为 0".to_string(),
            Self::InvalidMaxHistory { max_history, limit } => {
                format!("历史记录容量 {max_history} 无效，必须在 1..={limit} 之间")
            }
            Self::InvalidMaxChainSteps {
                max_chain_steps,
                limit,
            } => format!("最大链推进步数 {max_chain_steps} 无效，必须在 1..={limit} 之间"),
            Self::InactiveSlot => "当前没有处于播放状态的片段槽位".to_string(),
            Self::StepLimitReached { limit } => {
                format!("已达到最大链推进步数上限 {limit}")
            }
        }
    }
}

impl fmt::Display for FollowActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for FollowActionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowAction {
    Next,
    Prev,
    First,
    Last,
    Any,
    Other,
    Stop,
    Jump { slot_index: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowBranch {
    BranchA,
    BranchB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingSpec {
    pub beats_per_bar: u8,
    pub ticks_per_beat: u32,
}

impl TimingSpec {
    pub fn new(beats_per_bar: u8, ticks_per_beat: u32) -> Result<Self, FollowActionError> {
        if beats_per_bar == 0 || beats_per_bar > MAX_BEATS_PER_BAR {
            return Err(FollowActionError::InvalidBeatsPerBar { beats_per_bar });
        }
        if ticks_per_beat == 0 {
            return Err(FollowActionError::InvalidTicksPerBeat { ticks_per_beat });
        }
        Ok(Self {
            beats_per_bar,
            ticks_per_beat,
        })
    }

    pub fn four_four() -> Self {
        Self {
            beats_per_bar: 4,
            ticks_per_beat: DEFAULT_TICKS_PER_BEAT,
        }
    }

    pub fn ticks_per_bar(self) -> Result<u64, FollowActionError> {
        u64::from(self.beats_per_bar)
            .checked_mul(u64::from(self.ticks_per_beat))
            .ok_or(FollowActionError::DelayOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerDelay {
    pub bars: u32,
    pub beats: u32,
    pub sub_beats: u16,
}

impl TriggerDelay {
    pub fn from_bars(bars: u32) -> Self {
        Self {
            bars,
            beats: 0,
            sub_beats: 0,
        }
    }

    pub fn from_beats(beats: u32) -> Self {
        Self {
            bars: 0,
            beats,
            sub_beats: 0,
        }
    }

    pub fn total_ticks(self, timing: TimingSpec) -> Result<u64, FollowActionError> {
        if self.bars > MAX_DELAY_BARS {
            return Err(FollowActionError::DelayOutOfRange {
                bars: self.bars,
                limit: MAX_DELAY_BARS,
            });
        }
        if self.sub_beats > MAX_SUB_BEATS {
            return Err(FollowActionError::InvalidSubBeat {
                sub_beats: self.sub_beats,
                limit: MAX_SUB_BEATS,
            });
        }
        let bar_ticks = timing.ticks_per_bar()?;
        let from_bars = u64::from(self.bars)
            .checked_mul(bar_ticks)
            .ok_or(FollowActionError::DelayOverflow)?;
        let from_beats = u64::from(self.beats)
            .checked_mul(u64::from(timing.ticks_per_beat))
            .ok_or(FollowActionError::DelayOverflow)?;
        let from_sub_beats = u64::from(self.sub_beats)
            .checked_mul(u64::from(timing.ticks_per_beat))
            .ok_or(FollowActionError::DelayOverflow)?
            / u64::from(MAX_SUB_BEATS);
        let total = from_bars
            .checked_add(from_beats)
            .and_then(|v| v.checked_add(from_sub_beats))
            .ok_or(FollowActionError::DelayOverflow)?;
        let max_total = u64::from(MAX_DELAY_BARS)
            .checked_mul(bar_ticks)
            .ok_or(FollowActionError::DelayOverflow)?;
        if total > max_total {
            let approx_bars = total / bar_ticks;
            let bars = match u32::try_from(approx_bars) {
                Ok(v) => v,
                Err(_) => u32::MAX,
            };
            return Err(FollowActionError::DelayOutOfRange {
                bars,
                limit: MAX_DELAY_BARS,
            });
        }
        Ok(total)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BranchWeights {
    pub action_a: FollowAction,
    pub action_b: FollowAction,
    pub chance_a: u32,
    pub chance_b: u32,
}

impl BranchWeights {
    pub fn new(
        action_a: FollowAction,
        action_b: FollowAction,
        chance_a: u32,
        chance_b: u32,
    ) -> Result<Self, FollowActionError> {
        if chance_a > MAX_WEIGHT {
            return Err(FollowActionError::WeightOutOfRange {
                weight: chance_a,
                limit: MAX_WEIGHT,
            });
        }
        if chance_b > MAX_WEIGHT {
            return Err(FollowActionError::WeightOutOfRange {
                weight: chance_b,
                limit: MAX_WEIGHT,
            });
        }
        let total = chance_a
            .checked_add(chance_b)
            .ok_or(FollowActionError::WeightOutOfRange {
                weight: u32::MAX,
                limit: MAX_WEIGHT,
            })?;
        if total == 0 {
            return Err(FollowActionError::ZeroTotalWeight);
        }
        Ok(Self {
            action_a,
            action_b,
            chance_a,
            chance_b,
        })
    }

    pub fn single(action: FollowAction) -> Self {
        Self {
            action_a: action,
            action_b: FollowAction::Stop,
            chance_a: 1,
            chance_b: 0,
        }
    }

    pub fn total_weight(self) -> u64 {
        u64::from(self.chance_a) + u64::from(self.chance_b)
    }

    pub fn probability_a(self) -> f64 {
        f64::from(self.chance_a) / (self.total_weight() as f64)
    }

    pub fn probability_b(self) -> f64 {
        f64::from(self.chance_b) / (self.total_weight() as f64)
    }

    pub fn choose_branch(self, roll: u64) -> (FollowBranch, FollowAction) {
        let total = self.total_weight();
        let bucket = roll % total;
        if bucket < u64::from(self.chance_a) {
            (FollowBranch::BranchA, self.action_a)
        } else {
            (FollowBranch::BranchB, self.action_b)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipFollowConfig {
    pub enabled: bool,
    pub delay: TriggerDelay,
    pub weights: BranchWeights,
}

impl ClipFollowConfig {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            delay: TriggerDelay::from_bars(1),
            weights: BranchWeights::single(FollowAction::Stop),
        }
    }

    pub fn enabled(delay: TriggerDelay, weights: BranchWeights) -> Self {
        Self {
            enabled: true,
            delay,
            weights,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSlotSpec {
    pub slot_index: usize,
    pub label: String,
    pub follow: ClipFollowConfig,
}

impl ClipSlotSpec {
    pub fn new(
        slot_index: usize,
        label: impl Into<String>,
        follow: ClipFollowConfig,
    ) -> Result<Self, FollowActionError> {
        let text = label.into();
        if text.trim().is_empty() {
            return Err(FollowActionError::EmptyLabel { slot_index });
        }
        Ok(Self {
            slot_index,
            label: text,
            follow,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    pub fn new(seed: u64) -> Result<Self, FollowActionError> {
        if seed == 0 {
            return Err(FollowActionError::ZeroSeed);
        }
        Ok(Self { state: seed })
    }

    pub fn state(self) -> u64 {
        self.state
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_index(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        (self.next_u64() % (bound as u64)) as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionOutcome {
    Switched { to_slot: usize },
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowTransitionEvent {
    pub step: u64,
    pub from_slot: usize,
    pub branch: FollowBranch,
    pub action: FollowAction,
    pub outcome: TransitionOutcome,
    pub elapsed_ticks: u64,
    pub rng_state_after: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainConfig {
    pub timing: TimingSpec,
    pub seed: u64,
    pub max_history: usize,
    pub max_chain_steps: u64,
}

impl ChainConfig {
    pub fn new(
        timing: TimingSpec,
        seed: u64,
        max_history: usize,
        max_chain_steps: u64,
    ) -> Result<Self, FollowActionError> {
        if seed == 0 {
            return Err(FollowActionError::ZeroSeed);
        }
        if max_history == 0 || max_history > MAX_HISTORY {
            return Err(FollowActionError::InvalidMaxHistory {
                max_history,
                limit: MAX_HISTORY,
            });
        }
        if max_chain_steps == 0 || max_chain_steps > MAX_CHAIN_STEPS {
            return Err(FollowActionError::InvalidMaxChainSteps {
                max_chain_steps,
                limit: MAX_CHAIN_STEPS,
            });
        }
        Ok(Self {
            timing,
            seed,
            max_history,
            max_chain_steps,
        })
    }
}

#[derive(Debug, Clone)]
pub struct FollowActionChainMachine {
    config: ChainConfig,
    slots: Vec<ClipSlotSpec>,
    active_slot: Option<usize>,
    pending_ticks: Option<u64>,
    elapsed_ticks: u64,
    chain_steps: u64,
    rng: DeterministicPrng,
    history: Vec<FollowTransitionEvent>,
}

impl FollowActionChainMachine {
    pub fn new(config: ChainConfig, slots: Vec<ClipSlotSpec>) -> Result<Self, FollowActionError> {
        if slots.is_empty() {
            return Err(FollowActionError::EmptySlotList);
        }
        if slots.len() > MAX_SLOTS {
            return Err(FollowActionError::TooManySlots {
                count: slots.len(),
                limit: MAX_SLOTS,
            });
        }
        let mut sorted = slots;
        sorted.sort_by_key(|s| s.slot_index);
        for (pos, slot) in sorted.iter().enumerate() {
            if pos > 0 && sorted[pos - 1].slot_index == slot.slot_index {
                return Err(FollowActionError::DuplicateSlotIndex {
                    slot_index: slot.slot_index,
                });
            }
            if slot.slot_index != pos {
                return Err(FollowActionError::SlotOutOfRange {
                    slot_index: slot.slot_index,
                    slot_count: sorted.len(),
                });
            }
            if slot.label.trim().is_empty() {
                return Err(FollowActionError::EmptyLabel {
                    slot_index: slot.slot_index,
                });
            }
            if slot.follow.enabled {
                let ticks = slot.follow.delay.total_ticks(config.timing)?;
                if ticks == 0 {
                    return Err(FollowActionError::DelayZeroWhenRequired);
                }
            }
            let _ = BranchWeights::new(
                slot.follow.weights.action_a,
                slot.follow.weights.action_b,
                slot.follow.weights.chance_a,
                slot.follow.weights.chance_b,
            )?;
            validate_jump_target(slot.follow.weights.action_a, sorted.len())?;
            validate_jump_target(slot.follow.weights.action_b, sorted.len())?;
        }
        let rng = DeterministicPrng::new(config.seed)?;
        Ok(Self {
            config,
            slots: sorted,
            active_slot: None,
            pending_ticks: None,
            elapsed_ticks: 0,
            chain_steps: 0,
            rng,
            history: Vec::new(),
        })
    }

    pub fn slots(&self) -> &[ClipSlotSpec] {
        &self.slots
    }

    pub fn active_slot(&self) -> Option<usize> {
        self.active_slot
    }

    pub fn elapsed_ticks(&self) -> u64 {
        self.elapsed_ticks
    }

    pub fn chain_steps(&self) -> u64 {
        self.chain_steps
    }

    pub fn rng_state(&self) -> u64 {
        self.rng.state()
    }

    pub fn history(&self) -> &[FollowTransitionEvent] {
        &self.history
    }

    pub fn pending_ticks(&self) -> Option<u64> {
        self.pending_ticks
    }

    pub fn select_slot(&mut self, slot_index: usize) -> Result<(), FollowActionError> {
        let slot = self
            .slots
            .get(slot_index)
            .ok_or(FollowActionError::SlotOutOfRange {
                slot_index,
                slot_count: self.slots.len(),
            })?;
        self.active_slot = Some(slot_index);
        self.pending_ticks = if slot.follow.enabled {
            Some(slot.follow.delay.total_ticks(self.config.timing)?)
        } else {
            None
        };
        Ok(())
    }

    pub fn stop(&mut self) {
        self.active_slot = None;
        self.pending_ticks = None;
    }

    pub fn reset(&mut self) -> Result<(), FollowActionError> {
        self.active_slot = None;
        self.pending_ticks = None;
        self.elapsed_ticks = 0;
        self.chain_steps = 0;
        self.rng = DeterministicPrng::new(self.config.seed)?;
        self.history.clear();
        Ok(())
    }

    pub fn trigger_now(&mut self) -> Result<FollowTransitionEvent, FollowActionError> {
        let from_slot = self.active_slot.ok_or(FollowActionError::InactiveSlot)?;
        if self.chain_steps >= self.config.max_chain_steps {
            return Err(FollowActionError::StepLimitReached {
                limit: self.config.max_chain_steps,
            });
        }
        let weights = self.slots[from_slot].follow.weights;
        let roll = self.rng.next_u64();
        let (branch, action) = weights.choose_branch(roll);
        let outcome = self.resolve_action(from_slot, action);
        self.chain_steps += 1;
        let event = FollowTransitionEvent {
            step: self.chain_steps,
            from_slot,
            branch,
            action,
            outcome,
            elapsed_ticks: self.elapsed_ticks,
            rng_state_after: self.rng.state(),
        };
        match outcome {
            TransitionOutcome::Switched { to_slot } => {
                self.select_slot(to_slot)?;
            }
            TransitionOutcome::Stopped => {
                self.stop();
            }
        }
        self.push_history(event);
        Ok(event)
    }

    pub fn advance_ticks(
        &mut self,
        delta_ticks: u64,
    ) -> Result<Vec<FollowTransitionEvent>, FollowActionError> {
        let mut remaining = delta_ticks;
        let mut emitted = Vec::new();
        while remaining > 0 {
            match self.pending_ticks {
                None => {
                    self.elapsed_ticks = self.elapsed_ticks.saturating_add(remaining);
                    break;
                }
                Some(wait) if remaining < wait => {
                    self.elapsed_ticks = self.elapsed_ticks.saturating_add(remaining);
                    self.pending_ticks = Some(wait - remaining);
                    break;
                }
                Some(wait) => {
                    self.elapsed_ticks = self.elapsed_ticks.saturating_add(wait);
                    remaining -= wait;
                    let ev = self.trigger_now()?;
                    emitted.push(ev);
                }
            }
        }
        Ok(emitted)
    }

    pub fn digest_fnv1a(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut feed = |bytes: &[u8]| {
            for b in bytes {
                hash ^= u64::from(*b);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        };
        feed(&self.elapsed_ticks.to_le_bytes());
        feed(&self.chain_steps.to_le_bytes());
        feed(&self.rng.state().to_le_bytes());
        let active_byte = match self.active_slot {
            Some(idx) => idx as u64,
            None => u64::MAX,
        };
        feed(&active_byte.to_le_bytes());
        for ev in &self.history {
            feed(&ev.step.to_le_bytes());
            feed(&(ev.from_slot as u64).to_le_bytes());
            let branch_byte = match ev.branch {
                FollowBranch::BranchA => 0u8,
                FollowBranch::BranchB => 1u8,
            };
            feed(&[branch_byte]);
            let outcome_val = match ev.outcome {
                TransitionOutcome::Switched { to_slot } => to_slot as u64,
                TransitionOutcome::Stopped => u64::MAX,
            };
            feed(&outcome_val.to_le_bytes());
        }
        hash
    }

    fn resolve_action(&mut self, from_slot: usize, action: FollowAction) -> TransitionOutcome {
        let count = self.slots.len();
        match action {
            FollowAction::Next => TransitionOutcome::Switched {
                to_slot: (from_slot + 1) % count,
            },
            FollowAction::Prev => TransitionOutcome::Switched {
                to_slot: (from_slot + count - 1) % count,
            },
            FollowAction::First => TransitionOutcome::Switched { to_slot: 0 },
            FollowAction::Last => TransitionOutcome::Switched { to_slot: count - 1 },
            FollowAction::Any => TransitionOutcome::Switched {
                to_slot: self.rng.next_index(count),
            },
            FollowAction::Other => {
                if count <= 1 {
                    TransitionOutcome::Stopped
                } else {
                    let pick = self.rng.next_index(count - 1);
                    let to_slot = if pick >= from_slot { pick + 1 } else { pick };
                    TransitionOutcome::Switched { to_slot }
                }
            }
            FollowAction::Stop => TransitionOutcome::Stopped,
            FollowAction::Jump { slot_index } => TransitionOutcome::Switched {
                to_slot: slot_index,
            },
        }
    }

    fn push_history(&mut self, event: FollowTransitionEvent) {
        if self.history.len() == self.config.max_history {
            self.history.remove(0);
        }
        self.history.push(event);
    }
}

fn validate_jump_target(action: FollowAction, slot_count: usize) -> Result<(), FollowActionError> {
    if let FollowAction::Jump { slot_index } = action
        && slot_index >= slot_count
    {
        return Err(FollowActionError::InvalidJumpTarget {
            target: slot_index,
            slot_count,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
