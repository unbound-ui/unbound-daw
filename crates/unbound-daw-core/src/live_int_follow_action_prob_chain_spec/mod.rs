use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FollowActionKind {
    NoAction,
    Stop,
    PlayAgain,
    PreviousClip,
    NextClip,
    FirstClip,
    LastClip,
    AnyClip,
    OtherClip,
    JumpToSlot(usize),
}

impl FollowActionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NoAction => "无动作",
            Self::Stop => "停止片段",
            Self::PlayAgain => "重新播放",
            Self::PreviousClip => "上一个片段",
            Self::NextClip => "下一个片段",
            Self::FirstClip => "首个片段",
            Self::LastClip => "末尾片段",
            Self::AnyClip => "任意片段",
            Self::OtherClip => "其他片段",
            Self::JumpToSlot(_) => "跳至指定槽位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionTime {
    pub bars: u32,
    pub beats: u32,
    pub sixteenths: u32,
}

impl FollowActionTime {
    pub fn new(bars: u32, beats: u32, sixteenths: u32) -> Self {
        Self {
            bars,
            beats,
            sixteenths,
        }
    }

    pub fn from_total_sixteenths(
        total: u64,
        beats_per_bar: u32,
    ) -> Result<Self, FollowActionError> {
        if beats_per_bar == 0 || beats_per_bar > 32 {
            return Err(FollowActionError::InvalidBeatsPerBar { beats_per_bar });
        }
        let bar_sixteenths = u64::from(beats_per_bar).saturating_mul(4);
        let bars_u64 = total / bar_sixteenths;
        let rem_after_bars = total % bar_sixteenths;
        let beats_u64 = rem_after_bars / 4;
        let sixteenths_u64 = rem_after_bars % 4;
        let bars = u32::try_from(bars_u64)
            .map_err(|_| FollowActionError::CountdownOverflow { slot: 0 })?;
        let beats = u32::try_from(beats_u64)
            .map_err(|_| FollowActionError::CountdownOverflow { slot: 0 })?;
        let sixteenths = u32::try_from(sixteenths_u64)
            .map_err(|_| FollowActionError::CountdownOverflow { slot: 0 })?;
        Ok(Self {
            bars,
            beats,
            sixteenths,
        })
    }

    pub fn to_sixteenths(self, slot: usize, beats_per_bar: u32) -> Result<u64, FollowActionError> {
        if beats_per_bar == 0 || beats_per_bar > 32 {
            return Err(FollowActionError::InvalidBeatsPerBar { beats_per_bar });
        }
        if self.beats >= beats_per_bar {
            return Err(FollowActionError::InvalidBeatComponent {
                slot,
                beats: self.beats,
                beats_per_bar,
            });
        }
        if self.sixteenths >= 4 {
            return Err(FollowActionError::InvalidSixteenthComponent {
                slot,
                sixteenths: self.sixteenths,
            });
        }
        let bar_sixteenths = u64::from(beats_per_bar)
            .checked_mul(4)
            .ok_or(FollowActionError::CountdownOverflow { slot })?;
        let from_bars = u64::from(self.bars)
            .checked_mul(bar_sixteenths)
            .ok_or(FollowActionError::CountdownOverflow { slot })?;
        let from_beats = u64::from(self.beats)
            .checked_mul(4)
            .ok_or(FollowActionError::CountdownOverflow { slot })?;
        from_bars
            .checked_add(from_beats)
            .and_then(|v| v.checked_add(u64::from(self.sixteenths)))
            .ok_or(FollowActionError::CountdownOverflow { slot })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionConfig {
    pub enabled: bool,
    pub action_a: FollowActionKind,
    pub action_b: FollowActionKind,
    pub weight_a: u32,
    pub weight_b: u32,
    pub trigger_time: FollowActionTime,
    pub linked_to_clip_length: bool,
    pub chain_group: Option<String>,
}

impl FollowActionConfig {
    pub fn total_weight(&self) -> u64 {
        u64::from(self.weight_a) + u64::from(self.weight_b)
    }

    pub fn chance_a_bps(&self) -> u16 {
        let total = self.total_weight();
        if total == 0 {
            return 0;
        }
        let scaled = u128::from(self.weight_a) * 10_000 / u128::from(total);
        u16::try_from(scaled).unwrap_or(10_000)
    }

    pub fn chance_b_bps(&self) -> u16 {
        let total = self.total_weight();
        if total == 0 {
            return 0;
        }
        10_000u16.saturating_sub(self.chance_a_bps())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionTrackSpec {
    pub track_id: String,
    pub beats_per_bar: u32,
    pub total_slots: usize,
    pub occupied_slots: BTreeSet<usize>,
    pub configs: BTreeMap<usize, FollowActionConfig>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionBranchKind {
    BranchA,
    BranchB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectedFollowAction {
    pub branch: FollowActionBranchKind,
    pub action: FollowActionKind,
    pub weight_a: u32,
    pub weight_b: u32,
    pub normalized_roll: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountdownSnapshot {
    pub total_sixteenths: u64,
    pub elapsed_sixteenths: u64,
    pub remaining_sixteenths: u64,
    pub remaining_time: FollowActionTime,
    pub progress_bps: u16,
    pub is_due: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedTransition {
    NoAction,
    Stop,
    PlaySlot(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChainStopReason {
    Disabled,
    NoAction,
    Stopped,
    CycleDetected { repeated_slot: usize },
    NonDeterministicBranch { slot: usize },
    MaxStepsReached,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainStep {
    pub from_slot: usize,
    pub action: FollowActionKind,
    pub transition: ResolvedTransition,
    pub duration_sixteenths: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainPlanReport {
    pub start_slot: usize,
    pub steps: Vec<ChainStep>,
    pub visited_slots: Vec<usize>,
    pub total_sixteenths: u64,
    pub stop_reason: ChainStopReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowActionError {
    EmptyTrackId,
    InvalidBeatsPerBar {
        beats_per_bar: u32,
    },
    ZeroTotalSlots,
    SlotOutOfRange {
        slot: usize,
        total_slots: usize,
    },
    UnoccupiedSlot {
        slot: usize,
    },
    TargetSlotOutOfRange {
        slot: usize,
        target: usize,
        total_slots: usize,
    },
    TargetSlotUnoccupied {
        slot: usize,
        target: usize,
    },
    InvalidTriggerTime {
        slot: usize,
    },
    InvalidBeatComponent {
        slot: usize,
        beats: u32,
        beats_per_bar: u32,
    },
    InvalidSixteenthComponent {
        slot: usize,
        sixteenths: u32,
    },
    ZeroTotalWeight {
        slot: usize,
    },
    ZeroClipLength {
        slot: usize,
    },
    MissingConfig {
        slot: usize,
    },
    CountdownOverflow {
        slot: usize,
    },
    EmptyChainLimit,
}

impl fmt::Display for FollowActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackId => write!(f, "轨道标识不能为空"),
            Self::InvalidBeatsPerBar { beats_per_bar } => {
                write!(f, "每小节拍数无效：{}，须在 1..=32 范围内", beats_per_bar)
            }
            Self::ZeroTotalSlots => write!(f, "轨道槽位总数必须大于 0"),
            Self::SlotOutOfRange { slot, total_slots } => {
                write!(f, "槽位索引 {} 超出轨道总槽位范围（{}）", slot, total_slots)
            }
            Self::UnoccupiedSlot { slot } => write!(f, "槽位 {} 当前未放置片段", slot),
            Self::TargetSlotOutOfRange {
                slot,
                target,
                total_slots,
            } => write!(
                f,
                "槽位 {} 的跳槽目标 {} 超出轨道总槽位范围（{}）",
                slot, target, total_slots
            ),
            Self::TargetSlotUnoccupied { slot, target } => {
                write!(f, "槽位 {} 的跳槽目标 {} 未放置片段", slot, target)
            }
            Self::InvalidTriggerTime { slot } => {
                write!(
                    f,
                    "槽位 {} 的后续动作倒计时不能为 0 小节 0 拍 0 十六分音符",
                    slot
                )
            }
            Self::InvalidBeatComponent {
                slot,
                beats,
                beats_per_bar,
            } => write!(
                f,
                "槽位 {} 的拍数分量 {} 超过每小节拍数上限（{}）",
                slot, beats, beats_per_bar
            ),
            Self::InvalidSixteenthComponent { slot, sixteenths } => {
                write!(
                    f,
                    "槽位 {} 的十六分音符分量 {} 无效，须在 0..=3 范围内",
                    slot, sixteenths
                )
            }
            Self::ZeroTotalWeight { slot } => {
                write!(f, "槽位 {} 的 A/B 概率权重之和必须大于 0", slot)
            }
            Self::ZeroClipLength { slot } => {
                write!(f, "槽位 {} 启用片段长度联动时，片段长度必须大于 0", slot)
            }
            Self::MissingConfig { slot } => write!(f, "槽位 {} 缺少后续动作配置", slot),
            Self::CountdownOverflow { slot } => write!(f, "槽位 {} 的小节倒计时计算发生溢出", slot),
            Self::EmptyChainLimit => write!(f, "跳槽链路最大步数必须大于 0"),
        }
    }
}

impl Error for FollowActionError {}

pub fn validate_track_spec(spec: &FollowActionTrackSpec) -> Result<(), FollowActionError> {
    if spec.track_id.trim().is_empty() {
        return Err(FollowActionError::EmptyTrackId);
    }
    if spec.beats_per_bar == 0 || spec.beats_per_bar > 32 {
        return Err(FollowActionError::InvalidBeatsPerBar {
            beats_per_bar: spec.beats_per_bar,
        });
    }
    if spec.total_slots == 0 {
        return Err(FollowActionError::ZeroTotalSlots);
    }

    for &slot in &spec.occupied_slots {
        if slot >= spec.total_slots {
            return Err(FollowActionError::SlotOutOfRange {
                slot,
                total_slots: spec.total_slots,
            });
        }
    }

    for (&slot, cfg) in &spec.configs {
        if slot >= spec.total_slots {
            return Err(FollowActionError::SlotOutOfRange {
                slot,
                total_slots: spec.total_slots,
            });
        }
        if !spec.occupied_slots.contains(&slot) {
            return Err(FollowActionError::UnoccupiedSlot { slot });
        }
        validate_slot_config(spec, slot, cfg)?;
    }

    Ok(())
}

fn validate_slot_config(
    spec: &FollowActionTrackSpec,
    slot: usize,
    cfg: &FollowActionConfig,
) -> Result<(), FollowActionError> {
    if !cfg.enabled {
        return Ok(());
    }

    if cfg.total_weight() == 0 {
        return Err(FollowActionError::ZeroTotalWeight { slot });
    }

    if !cfg.linked_to_clip_length {
        let total_sixteenths = cfg.trigger_time.to_sixteenths(slot, spec.beats_per_bar)?;
        if total_sixteenths == 0 {
            return Err(FollowActionError::InvalidTriggerTime { slot });
        }
    }

    for action in [cfg.action_a, cfg.action_b] {
        if let FollowActionKind::JumpToSlot(target) = action {
            if target >= spec.total_slots {
                return Err(FollowActionError::TargetSlotOutOfRange {
                    slot,
                    target,
                    total_slots: spec.total_slots,
                });
            }
            if !spec.occupied_slots.contains(&target) {
                return Err(FollowActionError::TargetSlotUnoccupied { slot, target });
            }
        }
    }

    Ok(())
}

pub fn countdown_sixteenths(
    slot: usize,
    cfg: &FollowActionConfig,
    clip_length_sixteenths: u64,
    beats_per_bar: u32,
) -> Result<u64, FollowActionError> {
    if beats_per_bar == 0 || beats_per_bar > 32 {
        return Err(FollowActionError::InvalidBeatsPerBar { beats_per_bar });
    }
    if cfg.linked_to_clip_length {
        if clip_length_sixteenths == 0 {
            return Err(FollowActionError::ZeroClipLength { slot });
        }
        return Ok(clip_length_sixteenths);
    }
    let total = cfg.trigger_time.to_sixteenths(slot, beats_per_bar)?;
    if total == 0 {
        return Err(FollowActionError::InvalidTriggerTime { slot });
    }
    Ok(total)
}

pub fn evaluate_countdown(
    slot: usize,
    cfg: &FollowActionConfig,
    elapsed_sixteenths: u64,
    clip_length_sixteenths: u64,
    beats_per_bar: u32,
) -> Result<CountdownSnapshot, FollowActionError> {
    let total_sixteenths = countdown_sixteenths(slot, cfg, clip_length_sixteenths, beats_per_bar)?;
    let remaining_sixteenths = total_sixteenths.saturating_sub(elapsed_sixteenths);
    let remaining_time =
        FollowActionTime::from_total_sixteenths(remaining_sixteenths, beats_per_bar)?;
    let clamped_elapsed = elapsed_sixteenths.min(total_sixteenths);
    let progress_u128 = u128::from(clamped_elapsed) * 10_000 / u128::from(total_sixteenths);
    let progress_bps = u16::try_from(progress_u128).unwrap_or(10_000);
    Ok(CountdownSnapshot {
        total_sixteenths,
        elapsed_sixteenths,
        remaining_sixteenths,
        remaining_time,
        progress_bps,
        is_due: elapsed_sixteenths >= total_sixteenths,
    })
}

pub fn select_ab_branch(
    slot: usize,
    cfg: &FollowActionConfig,
    roll: u64,
) -> Result<SelectedFollowAction, FollowActionError> {
    let total = cfg.total_weight();
    if total == 0 {
        return Err(FollowActionError::ZeroTotalWeight { slot });
    }
    let normalized_roll = roll % total;
    if normalized_roll < u64::from(cfg.weight_a) {
        Ok(SelectedFollowAction {
            branch: FollowActionBranchKind::BranchA,
            action: cfg.action_a,
            weight_a: cfg.weight_a,
            weight_b: cfg.weight_b,
            normalized_roll,
        })
    } else {
        Ok(SelectedFollowAction {
            branch: FollowActionBranchKind::BranchB,
            action: cfg.action_b,
            weight_a: cfg.weight_a,
            weight_b: cfg.weight_b,
            normalized_roll,
        })
    }
}

pub fn resolve_transition(
    spec: &FollowActionTrackSpec,
    current_slot: usize,
    action: FollowActionKind,
    pick_index: usize,
) -> Result<ResolvedTransition, FollowActionError> {
    if current_slot >= spec.total_slots {
        return Err(FollowActionError::SlotOutOfRange {
            slot: current_slot,
            total_slots: spec.total_slots,
        });
    }
    if !spec.occupied_slots.contains(&current_slot) {
        return Err(FollowActionError::UnoccupiedSlot { slot: current_slot });
    }

    let ordered: Vec<usize> = spec.occupied_slots.iter().copied().collect();
    match action {
        FollowActionKind::NoAction => Ok(ResolvedTransition::NoAction),
        FollowActionKind::Stop => Ok(ResolvedTransition::Stop),
        FollowActionKind::PlayAgain => Ok(ResolvedTransition::PlaySlot(current_slot)),
        FollowActionKind::PreviousClip => {
            if let Some(prev) = spec
                .occupied_slots
                .range(..current_slot)
                .next_back()
                .copied()
            {
                Ok(ResolvedTransition::PlaySlot(prev))
            } else {
                Ok(ResolvedTransition::Stop)
            }
        }
        FollowActionKind::NextClip => {
            if let Some(next) = spec
                .occupied_slots
                .range(current_slot.saturating_add(1)..)
                .next()
                .copied()
            {
                Ok(ResolvedTransition::PlaySlot(next))
            } else {
                Ok(ResolvedTransition::Stop)
            }
        }
        FollowActionKind::FirstClip => match ordered.first().copied() {
            Some(first) => Ok(ResolvedTransition::PlaySlot(first)),
            None => Ok(ResolvedTransition::Stop),
        },
        FollowActionKind::LastClip => match ordered.last().copied() {
            Some(last) => Ok(ResolvedTransition::PlaySlot(last)),
            None => Ok(ResolvedTransition::Stop),
        },
        FollowActionKind::AnyClip => {
            let idx = pick_index % ordered.len();
            Ok(ResolvedTransition::PlaySlot(ordered[idx]))
        }
        FollowActionKind::OtherClip => {
            let others: Vec<usize> = ordered.into_iter().filter(|&s| s != current_slot).collect();
            if others.is_empty() {
                Ok(ResolvedTransition::PlaySlot(current_slot))
            } else {
                let idx = pick_index % others.len();
                Ok(ResolvedTransition::PlaySlot(others[idx]))
            }
        }
        FollowActionKind::JumpToSlot(target) => {
            if target >= spec.total_slots {
                return Err(FollowActionError::TargetSlotOutOfRange {
                    slot: current_slot,
                    target,
                    total_slots: spec.total_slots,
                });
            }
            if !spec.occupied_slots.contains(&target) {
                return Err(FollowActionError::TargetSlotUnoccupied {
                    slot: current_slot,
                    target,
                });
            }
            Ok(ResolvedTransition::PlaySlot(target))
        }
    }
}

pub fn deterministic_action(cfg: &FollowActionConfig) -> Option<FollowActionKind> {
    if !cfg.enabled || cfg.total_weight() == 0 {
        return None;
    }
    if cfg.weight_a > 0 && cfg.weight_b == 0 {
        Some(cfg.action_a)
    } else if cfg.weight_b > 0 && cfg.weight_a == 0 {
        Some(cfg.action_b)
    } else if cfg.action_a == cfg.action_b {
        Some(cfg.action_a)
    } else {
        None
    }
}

pub fn detect_deterministic_cycles(spec: &FollowActionTrackSpec) -> Vec<Vec<usize>> {
    let mut edges: BTreeMap<usize, usize> = BTreeMap::new();
    for (&slot, cfg) in &spec.configs {
        if let Some(action) = deterministic_action(cfg)
            && let Ok(ResolvedTransition::PlaySlot(next)) =
                resolve_transition(spec, slot, action, 0)
            && !matches!(
                action,
                FollowActionKind::AnyClip | FollowActionKind::OtherClip
            )
        {
            edges.insert(slot, next);
        }
    }

    let mut seen_signatures: BTreeSet<Vec<usize>> = BTreeSet::new();
    let mut cycles: Vec<Vec<usize>> = Vec::new();

    for &start in edges.keys() {
        let mut path: Vec<usize> = Vec::new();
        let mut pos_map: BTreeMap<usize, usize> = BTreeMap::new();
        let mut cur = start;
        loop {
            if let Some(&idx) = pos_map.get(&cur) {
                let mut cycle: Vec<usize> = path[idx..].to_vec();
                if let Some((min_pos, _)) = cycle.iter().enumerate().min_by_key(|&(_, v)| *v) {
                    cycle.rotate_left(min_pos);
                }
                if seen_signatures.insert(cycle.clone()) {
                    cycles.push(cycle);
                }
                break;
            }
            pos_map.insert(cur, path.len());
            path.push(cur);
            if let Some(&next) = edges.get(&cur) {
                cur = next;
            } else {
                break;
            }
        }
    }

    cycles
}

pub fn trace_deterministic_chain(
    spec: &FollowActionTrackSpec,
    start_slot: usize,
    clip_lengths_sixteenths: &BTreeMap<usize, u64>,
    max_steps: usize,
) -> Result<ChainPlanReport, FollowActionError> {
    if max_steps == 0 {
        return Err(FollowActionError::EmptyChainLimit);
    }
    validate_track_spec(spec)?;
    if start_slot >= spec.total_slots {
        return Err(FollowActionError::SlotOutOfRange {
            slot: start_slot,
            total_slots: spec.total_slots,
        });
    }
    if !spec.occupied_slots.contains(&start_slot) {
        return Err(FollowActionError::UnoccupiedSlot { slot: start_slot });
    }

    let mut steps: Vec<ChainStep> = Vec::new();
    let mut visited_slots: Vec<usize> = vec![start_slot];
    let mut visited_set: BTreeSet<usize> = BTreeSet::new();
    visited_set.insert(start_slot);
    let mut total_sixteenths: u64 = 0;
    let mut current = start_slot;

    for _ in 0..max_steps {
        let Some(cfg) = spec.configs.get(&current) else {
            return Ok(ChainPlanReport {
                start_slot,
                steps,
                visited_slots,
                total_sixteenths,
                stop_reason: ChainStopReason::Disabled,
            });
        };
        if !cfg.enabled {
            return Ok(ChainPlanReport {
                start_slot,
                steps,
                visited_slots,
                total_sixteenths,
                stop_reason: ChainStopReason::Disabled,
            });
        }
        let Some(action) = deterministic_action(cfg) else {
            return Ok(ChainPlanReport {
                start_slot,
                steps,
                visited_slots,
                total_sixteenths,
                stop_reason: ChainStopReason::NonDeterministicBranch { slot: current },
            });
        };
        if matches!(
            action,
            FollowActionKind::AnyClip | FollowActionKind::OtherClip
        ) {
            return Ok(ChainPlanReport {
                start_slot,
                steps,
                visited_slots,
                total_sixteenths,
                stop_reason: ChainStopReason::NonDeterministicBranch { slot: current },
            });
        }

        let clip_len = clip_lengths_sixteenths.get(&current).copied().unwrap_or(0);
        let duration = countdown_sixteenths(current, cfg, clip_len, spec.beats_per_bar)?;
        let transition = resolve_transition(spec, current, action, 0)?;
        total_sixteenths = total_sixteenths
            .checked_add(duration)
            .ok_or(FollowActionError::CountdownOverflow { slot: current })?;

        steps.push(ChainStep {
            from_slot: current,
            action,
            transition,
            duration_sixteenths: duration,
        });

        match transition {
            ResolvedTransition::NoAction => {
                return Ok(ChainPlanReport {
                    start_slot,
                    steps,
                    visited_slots,
                    total_sixteenths,
                    stop_reason: ChainStopReason::NoAction,
                });
            }
            ResolvedTransition::Stop => {
                return Ok(ChainPlanReport {
                    start_slot,
                    steps,
                    visited_slots,
                    total_sixteenths,
                    stop_reason: ChainStopReason::Stopped,
                });
            }
            ResolvedTransition::PlaySlot(next_slot) => {
                if !visited_set.insert(next_slot) {
                    return Ok(ChainPlanReport {
                        start_slot,
                        steps,
                        visited_slots,
                        total_sixteenths,
                        stop_reason: ChainStopReason::CycleDetected {
                            repeated_slot: next_slot,
                        },
                    });
                }
                visited_slots.push(next_slot);
                current = next_slot;
            }
        }
    }

    Ok(ChainPlanReport {
        start_slot,
        steps,
        visited_slots,
        total_sixteenths,
        stop_reason: ChainStopReason::MaxStepsReached,
    })
}

pub fn summarize_track_action_links(
    spec: &FollowActionTrackSpec,
) -> Result<BTreeMap<usize, Vec<usize>>, FollowActionError> {
    validate_track_spec(spec)?;
    let mut links: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (&slot, cfg) in &spec.configs {
        if !cfg.enabled {
            continue;
        }
        let mut targets: BTreeSet<usize> = BTreeSet::new();
        for (weight, action) in [(cfg.weight_a, cfg.action_a), (cfg.weight_b, cfg.action_b)] {
            if weight == 0 {
                continue;
            }
            if let FollowActionKind::JumpToSlot(target) = action {
                targets.insert(target);
            } else if matches!(
                action,
                FollowActionKind::PreviousClip
                    | FollowActionKind::NextClip
                    | FollowActionKind::FirstClip
                    | FollowActionKind::LastClip
                    | FollowActionKind::PlayAgain
            ) && let ResolvedTransition::PlaySlot(target) =
                resolve_transition(spec, slot, action, 0)?
            {
                targets.insert(target);
            }
        }
        links.insert(slot, targets.into_iter().collect());
    }
    Ok(links)
}

#[cfg(test)]
mod tests;
