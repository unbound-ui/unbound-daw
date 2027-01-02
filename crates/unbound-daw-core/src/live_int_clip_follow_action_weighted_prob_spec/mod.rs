use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_WEIGHT_BPS: u32 = 10_000;
const BEATS_PER_BAR_DEFAULT: u64 = 4;
const SIXTEENTHS_PER_BEAT: u64 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionLaunchMode {
    Linked,
    Unlinked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionTriggerSpec {
    pub bars: u32,
    pub beats: u8,
    pub sixteenths: u8,
    pub mode: FollowActionLaunchMode,
    pub enabled: bool,
}

impl FollowActionTriggerSpec {
    pub fn total_sixteenths(&self) -> u64 {
        let bars_part = u64::from(self.bars)
            .saturating_mul(BEATS_PER_BAR_DEFAULT)
            .saturating_mul(SIXTEENTHS_PER_BEAT);
        let beats_part = u64::from(self.beats).saturating_mul(SIXTEENTHS_PER_BEAT);
        bars_part
            .saturating_add(beats_part)
            .saturating_add(u64::from(self.sixteenths))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedFollowActionBranch {
    pub id: String,
    pub action: FollowActionKind,
    pub weight: u32,
    pub enabled: bool,
    pub exclusive_group: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionClipConfig {
    pub clip_slot: usize,
    pub scene_count: usize,
    pub trigger: FollowActionTriggerSpec,
    pub branches: Vec<WeightedFollowActionBranch>,
    pub exclusive_lock: bool,
    pub cooldown_beats: u32,
    pub max_consecutive_repeats: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionRuntimeState {
    pub current_slot: usize,
    pub last_target_slot: Option<usize>,
    pub consecutive_same_target: u32,
    pub last_triggered_beat: Option<u64>,
    pub active_exclusive_groups: BTreeSet<u32>,
    pub action_hit_counts: BTreeMap<String, u64>,
    pub total_transitions: u64,
    pub prng_state: u64,
}

impl FollowActionRuntimeState {
    pub fn new(current_slot: usize, seed: u64) -> Self {
        let initial_seed = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self {
            current_slot,
            last_target_slot: None,
            consecutive_same_target: 0,
            last_triggered_beat: None,
            active_exclusive_groups: BTreeSet::new(),
            action_hit_counts: BTreeMap::new(),
            total_transitions: 0,
            prng_state: initial_seed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionDecision {
    pub selected_branch_id: String,
    pub action: FollowActionKind,
    pub target_slot: Option<usize>,
    pub effective_weight: u32,
    pub total_weight: u32,
    pub probability_bps: u32,
    pub exclusive_preempted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowActionError {
    InvalidSceneCount,
    ClipSlotOutOfRange { slot: usize, scene_count: usize },
    InvalidTriggerDuration,
    EmptyBranches,
    ZeroTotalWeight,
    InvalidTargetSlot { target: usize, scene_count: usize },
    DuplicateBranchId(String),
    TriggerDisabled,
    CooldownActive { current_beat: u64, ready_beat: u64 },
    ExclusiveGroupBlocked(u32),
}

impl fmt::Display for FollowActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSceneCount => write!(f, "场景槽位总数必须大于零"),
            Self::ClipSlotOutOfRange { slot, scene_count } => {
                write!(
                    f,
                    "当前片段槽位 {} 超出场景范围（总数 {}）",
                    slot, scene_count
                )
            }
            Self::InvalidTriggerDuration => write!(f, "后续动作触发时长必须大于零"),
            Self::EmptyBranches => write!(f, "后续动作分支列表不能为空"),
            Self::ZeroTotalWeight => write!(f, "可用后续动作分支的总权重必须大于零"),
            Self::InvalidTargetSlot {
                target,
                scene_count,
            } => {
                write!(
                    f,
                    "目标片段槽位 {} 超出场景范围（总数 {}）",
                    target, scene_count
                )
            }
            Self::DuplicateBranchId(id) => write!(f, "后续动作分支标识重复：{}", id),
            Self::TriggerDisabled => write!(f, "当前片段的后续动作触发器未启用"),
            Self::CooldownActive {
                current_beat,
                ready_beat,
            } => write!(
                f,
                "后续动作仍处于冷却期：当前拍 {}，就绪拍 {}",
                current_beat, ready_beat
            ),
            Self::ExclusiveGroupBlocked(group) => {
                write!(f, "排他跳转组 {} 已被占用且禁止抢占", group)
            }
        }
    }
}

impl std::error::Error for FollowActionError {}

pub fn next_deterministic_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn trigger_duration_sixteenths(
    trigger: &FollowActionTriggerSpec,
) -> Result<u64, FollowActionError> {
    if !trigger.enabled {
        return Err(FollowActionError::TriggerDisabled);
    }
    let total = trigger.total_sixteenths();
    if total == 0 {
        return Err(FollowActionError::InvalidTriggerDuration);
    }
    Ok(total)
}

pub fn validate_config(config: &FollowActionClipConfig) -> Result<(), FollowActionError> {
    if config.scene_count == 0 {
        return Err(FollowActionError::InvalidSceneCount);
    }
    if config.clip_slot >= config.scene_count {
        return Err(FollowActionError::ClipSlotOutOfRange {
            slot: config.clip_slot,
            scene_count: config.scene_count,
        });
    }
    if config.trigger.total_sixteenths() == 0 {
        return Err(FollowActionError::InvalidTriggerDuration);
    }
    if config.branches.is_empty() {
        return Err(FollowActionError::EmptyBranches);
    }
    let mut seen_ids = BTreeSet::new();
    let mut total_weight: u64 = 0;
    for branch in &config.branches {
        if !seen_ids.insert(branch.id.clone()) {
            return Err(FollowActionError::DuplicateBranchId(branch.id.clone()));
        }
        if let FollowActionKind::JumpToSlot(target) = branch.action
            && target >= config.scene_count
        {
            return Err(FollowActionError::InvalidTargetSlot {
                target,
                scene_count: config.scene_count,
            });
        }
        if branch.enabled {
            total_weight = total_weight.saturating_add(u64::from(branch.weight));
        }
    }
    if total_weight == 0 {
        return Err(FollowActionError::ZeroTotalWeight);
    }
    Ok(())
}

pub fn normalize_weights_bps(
    branches: &[WeightedFollowActionBranch],
) -> Result<BTreeMap<String, u32>, FollowActionError> {
    if branches.is_empty() {
        return Err(FollowActionError::EmptyBranches);
    }
    let active: Vec<&WeightedFollowActionBranch> = branches
        .iter()
        .filter(|item| item.enabled && item.weight > 0)
        .collect();
    let total_weight: u64 = active
        .iter()
        .map(|item| u64::from(item.weight))
        .fold(0_u64, u64::saturating_add);
    if total_weight == 0 {
        return Err(FollowActionError::ZeroTotalWeight);
    }

    let mut result = BTreeMap::new();
    let mut assigned: u32 = 0;
    let mut remainders: Vec<(u64, String)> = Vec::with_capacity(active.len());

    for item in active {
        let numerator = u64::from(item.weight).saturating_mul(u64::from(MAX_WEIGHT_BPS));
        let floor_bps = (numerator / total_weight) as u32;
        let rem = numerator % total_weight;
        assigned = assigned.saturating_add(floor_bps);
        result.insert(item.id.clone(), floor_bps);
        remainders.push((rem, item.id.clone()));
    }

    remainders.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
    let mut leftover = MAX_WEIGHT_BPS.saturating_sub(assigned);
    for (_, id) in remainders {
        if leftover == 0 {
            break;
        }
        if let Some(entry) = result.get_mut(&id) {
            *entry = entry.saturating_add(1);
            leftover = leftover.saturating_sub(1);
        }
    }

    Ok(result)
}

pub fn resolve_target_slot(
    action: &FollowActionKind,
    current_slot: usize,
    scene_count: usize,
    sample: u64,
) -> Result<Option<usize>, FollowActionError> {
    if scene_count == 0 {
        return Err(FollowActionError::InvalidSceneCount);
    }
    if current_slot >= scene_count {
        return Err(FollowActionError::ClipSlotOutOfRange {
            slot: current_slot,
            scene_count,
        });
    }
    let resolved = match *action {
        FollowActionKind::NoAction | FollowActionKind::Stop => None,
        FollowActionKind::PlayAgain => Some(current_slot),
        FollowActionKind::PreviousClip => {
            if current_slot == 0 {
                Some(scene_count - 1)
            } else {
                Some(current_slot - 1)
            }
        }
        FollowActionKind::NextClip => Some((current_slot + 1) % scene_count),
        FollowActionKind::FirstClip => Some(0),
        FollowActionKind::LastClip => Some(scene_count - 1),
        FollowActionKind::AnyClip => Some((sample as usize) % scene_count),
        FollowActionKind::OtherClip => {
            if scene_count == 1 {
                None
            } else {
                let offset = 1 + ((sample as usize) % (scene_count - 1));
                Some((current_slot + offset) % scene_count)
            }
        }
        FollowActionKind::JumpToSlot(target) => {
            if target >= scene_count {
                return Err(FollowActionError::InvalidTargetSlot {
                    target,
                    scene_count,
                });
            }
            Some(target)
        }
    };
    Ok(resolved)
}

pub fn release_exclusive_group(state: &mut FollowActionRuntimeState, group_id: u32) -> bool {
    state.active_exclusive_groups.remove(&group_id)
}

fn branch_blocked_by_repeat_limit(
    config: &FollowActionClipConfig,
    state: &FollowActionRuntimeState,
    action: &FollowActionKind,
) -> bool {
    let Some(limit) = config.max_consecutive_repeats else {
        return false;
    };
    if state.consecutive_same_target < limit {
        return false;
    }
    match (*action, state.last_target_slot) {
        (FollowActionKind::PlayAgain, Some(last)) => last == state.current_slot,
        (FollowActionKind::JumpToSlot(target), Some(last)) => target == last,
        _ => false,
    }
}

pub fn select_weighted_branch(
    config: &FollowActionClipConfig,
    state: &mut FollowActionRuntimeState,
    current_beat: u64,
) -> Result<FollowActionDecision, FollowActionError> {
    validate_config(config)?;
    let _ = trigger_duration_sixteenths(&config.trigger)?;

    if let Some(last_beat) = state.last_triggered_beat {
        let ready_beat = last_beat.saturating_add(u64::from(config.cooldown_beats));
        if current_beat < ready_beat {
            return Err(FollowActionError::CooldownActive {
                current_beat,
                ready_beat,
            });
        }
    }

    let mut eligible: Vec<&WeightedFollowActionBranch> = Vec::new();
    for branch in &config.branches {
        if !branch.enabled || branch.weight == 0 {
            continue;
        }
        if branch_blocked_by_repeat_limit(config, state, &branch.action) {
            continue;
        }
        if let Some(group) = branch.exclusive_group
            && config.exclusive_lock
            && state.active_exclusive_groups.contains(&group)
        {
            continue;
        }
        eligible.push(branch);
    }

    if eligible.is_empty() {
        let fallback_blocked = config.branches.iter().find_map(|branch| {
            if branch.enabled && branch.weight > 0 {
                branch.exclusive_group
            } else {
                None
            }
        });
        if config.exclusive_lock
            && let Some(group) = fallback_blocked
            && state.active_exclusive_groups.contains(&group)
        {
            return Err(FollowActionError::ExclusiveGroupBlocked(group));
        }
        return Err(FollowActionError::ZeroTotalWeight);
    }

    let total_weight: u64 = eligible
        .iter()
        .map(|item| u64::from(item.weight))
        .fold(0_u64, u64::saturating_add);
    if total_weight == 0 {
        return Err(FollowActionError::ZeroTotalWeight);
    }

    let roll = next_deterministic_u64(&mut state.prng_state) % total_weight;
    let mut cumulative: u64 = 0;
    let mut chosen = eligible[0];
    for branch in &eligible {
        cumulative = cumulative.saturating_add(u64::from(branch.weight));
        if roll < cumulative {
            chosen = branch;
            break;
        }
    }

    let target_sample = next_deterministic_u64(&mut state.prng_state);
    let target_slot = resolve_target_slot(
        &chosen.action,
        state.current_slot,
        config.scene_count,
        target_sample,
    )?;

    let mut exclusive_preempted = false;
    if let Some(group) = chosen.exclusive_group {
        if !config.exclusive_lock && state.active_exclusive_groups.contains(&group) {
            exclusive_preempted = true;
        }
        state.active_exclusive_groups.insert(group);
    }

    if target_slot == state.last_target_slot && target_slot.is_some() {
        state.consecutive_same_target = state.consecutive_same_target.saturating_add(1);
    } else if target_slot.is_some() {
        state.consecutive_same_target = 1;
    } else {
        state.consecutive_same_target = 0;
    }

    if let Some(next_slot) = target_slot {
        state.current_slot = next_slot;
    }
    state.last_target_slot = target_slot;
    state.last_triggered_beat = Some(current_beat);
    state.total_transitions = state.total_transitions.saturating_add(1);
    let hit_entry = state
        .action_hit_counts
        .entry(chosen.id.clone())
        .or_insert(0);
    *hit_entry = hit_entry.saturating_add(1);

    let probability_bps =
        (u64::from(chosen.weight).saturating_mul(u64::from(MAX_WEIGHT_BPS)) / total_weight) as u32;

    Ok(FollowActionDecision {
        selected_branch_id: chosen.id.clone(),
        action: chosen.action,
        target_slot,
        effective_weight: chosen.weight,
        total_weight: total_weight.min(u64::from(u32::MAX)) as u32,
        probability_bps,
        exclusive_preempted,
    })
}

#[cfg(test)]
mod tests;
