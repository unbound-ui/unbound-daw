use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const BASIS_POINTS_FULL: u32 = 10_000;
const BASIS_POINTS_FULL_U64: u64 = 10_000;
const SPLITMIX_GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;
const SPLITMIX_MUL_A: u64 = 0xbf58_476d_1ce4_e5b9;
const SPLITMIX_MUL_B: u64 = 0x94d0_49bb_1331_11eb;
const TRACK_SALT: u64 = 0xd6e8_feb8_6659_fd93;
const SLOT_SALT: u64 = 0xa076_1d64_78bd_642f;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowActionKind {
    Stop,
    PlayAgain,
    NextClip,
    PreviousClip,
    FirstClip,
    LastClip,
    AnyClip,
    OtherClip,
    JumpToSlot { slot_index: u32 },
    JumpToScene { scene_index: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionBranch {
    pub id: String,
    pub action: FollowActionKind,
    pub weight: u32,
    pub probability_bp: u32,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipFollowActionPlan {
    pub clip_id: String,
    pub track_index: u32,
    pub slot_index: u32,
    pub action_after_beats: u32,
    pub base_seed: u64,
    pub branches: Vec<FollowActionBranch>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedBranch {
    pub id: String,
    pub action: FollowActionKind,
    pub raw_weight: u32,
    pub normalized_bp: u32,
    pub cumulative_upper_bp: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedFollowSpec {
    pub clip_id: String,
    pub base_seed: u64,
    pub total_weight: u64,
    pub total_bp: u32,
    pub branches: Vec<NormalizedBranch>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowRouletteDraw {
    pub clip_id: String,
    pub trigger_count: u64,
    pub derived_seed: u64,
    pub roll_bp: u32,
    pub selected_branch_id: String,
    pub selected_action: FollowActionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionSeedAudit {
    pub valid: bool,
    pub active_branch_count: usize,
    pub disabled_branch_count: usize,
    pub total_weight: u64,
    pub total_probability_bp: u32,
    pub max_drift_bp: u32,
    pub branch_counts: BTreeMap<String, u64>,
    pub unique_actions: BTreeSet<FollowActionKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicSeedState {
    state: u64,
}

impl DeterministicSeedState {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        splitmix64_next(&mut self.state)
    }

    pub fn next_basis_point(&mut self) -> u32 {
        (self.next_u64() % BASIS_POINTS_FULL_U64) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowActionSeedError {
    EmptyClipId,
    ZeroActionDuration,
    EmptyBranches,
    EmptyBranchId,
    DuplicateBranchId(String),
    AllBranchesDisabled,
    ZeroTotalWeight,
    ZeroSimulationRounds,
    ProbabilityOutOfRange {
        branch_id: String,
        probability_bp: u32,
    },
    ProbabilitySumMismatch {
        total_bp: u32,
        expected_bp: u32,
        tolerance_bp: u32,
    },
    SelfJumpDisallowed {
        branch_id: String,
        slot_index: u32,
    },
    EmptyNormalizedSpec,
    InvalidCumulativeBounds {
        total_bp: u32,
    },
}

impl fmt::Display for FollowActionSeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipId => write!(f, "片段标识不能为空"),
            Self::ZeroActionDuration => write!(f, "后续动作触发拍数必须大于零"),
            Self::EmptyBranches => write!(f, "后续动作分支列表不能为空"),
            Self::EmptyBranchId => write!(f, "后续动作分支标识不能为空"),
            Self::DuplicateBranchId(id) => write!(f, "后续动作分支标识重复：{}", id),
            Self::AllBranchesDisabled => write!(f, "至少需要一个已启用的后续动作分支"),
            Self::ZeroTotalWeight => write!(f, "已启用分支的权重总和必须大于零"),
            Self::ZeroSimulationRounds => write!(f, "轮盘模拟次数必须大于零"),
            Self::ProbabilityOutOfRange {
                branch_id,
                probability_bp,
            } => write!(
                f,
                "分支 {} 的概率万分比超出范围 0..=10000：{}",
                branch_id, probability_bp
            ),
            Self::ProbabilitySumMismatch {
                total_bp,
                expected_bp,
                tolerance_bp,
            } => write!(
                f,
                "归一化概率万分比总和 {} 与基准 {} 的偏差超出容差 {}",
                total_bp, expected_bp, tolerance_bp
            ),
            Self::SelfJumpDisallowed {
                branch_id,
                slot_index,
            } => write!(
                f,
                "分支 {} 不允许在非重播动作下跳转至当前槽位 {}",
                branch_id, slot_index
            ),
            Self::EmptyNormalizedSpec => write!(f, "归一化后续动作规范为空，无法执行轮盘抽取"),
            Self::InvalidCumulativeBounds { total_bp } => {
                write!(f, "归一化累计概率上界异常：{}（预期为 10000）", total_bp)
            }
        }
    }
}

impl Error for FollowActionSeedError {}

pub fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(SPLITMIX_GAMMA);
    let mut mixed = *state;
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(SPLITMIX_MUL_A);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(SPLITMIX_MUL_B);
    mixed ^ (mixed >> 31)
}

pub fn derive_clip_seed(
    base_seed: u64,
    track_index: u32,
    slot_index: u32,
    trigger_count: u64,
) -> u64 {
    let mut state = base_seed
        ^ u64::from(track_index).wrapping_mul(TRACK_SALT)
        ^ u64::from(slot_index).wrapping_mul(SLOT_SALT)
        ^ trigger_count;
    splitmix64_next(&mut state)
}

pub fn validate_and_normalize_plan(
    plan: &ClipFollowActionPlan,
    tolerance_bp: u32,
) -> Result<NormalizedFollowSpec, FollowActionSeedError> {
    if plan.clip_id.trim().is_empty() {
        return Err(FollowActionSeedError::EmptyClipId);
    }
    if plan.action_after_beats == 0 {
        return Err(FollowActionSeedError::ZeroActionDuration);
    }
    if plan.branches.is_empty() {
        return Err(FollowActionSeedError::EmptyBranches);
    }

    let mut seen_ids = BTreeSet::new();
    let mut active = Vec::new();
    let mut total_weight: u64 = 0;
    let mut declared_prob_sum: u64 = 0;
    let mut has_declared_prob = false;

    for branch in &plan.branches {
        let trimmed = branch.id.trim();
        if trimmed.is_empty() {
            return Err(FollowActionSeedError::EmptyBranchId);
        }
        if !seen_ids.insert(branch.id.clone()) {
            return Err(FollowActionSeedError::DuplicateBranchId(branch.id.clone()));
        }
        if branch.probability_bp > BASIS_POINTS_FULL {
            return Err(FollowActionSeedError::ProbabilityOutOfRange {
                branch_id: branch.id.clone(),
                probability_bp: branch.probability_bp,
            });
        }
        if !branch.enabled {
            continue;
        }
        if let FollowActionKind::JumpToSlot { slot_index } = branch.action
            && slot_index == plan.slot_index
        {
            return Err(FollowActionSeedError::SelfJumpDisallowed {
                branch_id: branch.id.clone(),
                slot_index,
            });
        }
        total_weight = total_weight.saturating_add(u64::from(branch.weight));
        if branch.probability_bp > 0 {
            has_declared_prob = true;
        }
        declared_prob_sum = declared_prob_sum.saturating_add(u64::from(branch.probability_bp));
        active.push(branch);
    }

    if active.is_empty() {
        return Err(FollowActionSeedError::AllBranchesDisabled);
    }
    if total_weight == 0 {
        return Err(FollowActionSeedError::ZeroTotalWeight);
    }

    if has_declared_prob {
        let sum_u32 = u32::try_from(declared_prob_sum).unwrap_or(u32::MAX);
        let diff = sum_u32.abs_diff(BASIS_POINTS_FULL);
        if diff > tolerance_bp {
            return Err(FollowActionSeedError::ProbabilitySumMismatch {
                total_bp: sum_u32,
                expected_bp: BASIS_POINTS_FULL,
                tolerance_bp,
            });
        }
    }

    let mut shares = Vec::with_capacity(active.len());
    let mut remainders = Vec::with_capacity(active.len());
    let mut assigned_sum: u32 = 0;

    for (index, branch) in active.iter().enumerate() {
        let numerator = u128::from(branch.weight) * u128::from(BASIS_POINTS_FULL_U64);
        let denom = u128::from(total_weight);
        let floor_bp = (numerator / denom) as u32;
        let rem = numerator % denom;
        shares.push(floor_bp);
        remainders.push((rem, index));
        assigned_sum = assigned_sum.saturating_add(floor_bp);
    }

    remainders.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));

    let leftover = BASIS_POINTS_FULL.saturating_sub(assigned_sum) as usize;
    for item in remainders.iter().take(leftover) {
        if let Some(slot) = shares.get_mut(item.1) {
            *slot = slot.saturating_add(1);
        }
    }

    let mut normalized = Vec::with_capacity(active.len());
    let mut cumulative: u32 = 0;
    for (branch, share) in active.iter().zip(shares.into_iter()) {
        cumulative = cumulative.saturating_add(share);
        normalized.push(NormalizedBranch {
            id: branch.id.clone(),
            action: branch.action,
            raw_weight: branch.weight,
            normalized_bp: share,
            cumulative_upper_bp: cumulative,
        });
    }

    if cumulative != BASIS_POINTS_FULL {
        return Err(FollowActionSeedError::InvalidCumulativeBounds {
            total_bp: cumulative,
        });
    }

    Ok(NormalizedFollowSpec {
        clip_id: plan.clip_id.clone(),
        base_seed: plan.base_seed,
        total_weight,
        total_bp: cumulative,
        branches: normalized,
    })
}

pub fn spin_follow_roulette(
    spec: &NormalizedFollowSpec,
    track_index: u32,
    slot_index: u32,
    trigger_count: u64,
) -> Result<FollowRouletteDraw, FollowActionSeedError> {
    if spec.branches.is_empty() {
        return Err(FollowActionSeedError::EmptyNormalizedSpec);
    }
    if spec.total_bp != BASIS_POINTS_FULL {
        return Err(FollowActionSeedError::InvalidCumulativeBounds {
            total_bp: spec.total_bp,
        });
    }
    let last_upper = spec
        .branches
        .last()
        .map(|branch| branch.cumulative_upper_bp)
        .unwrap_or(0);
    if last_upper != BASIS_POINTS_FULL {
        return Err(FollowActionSeedError::InvalidCumulativeBounds {
            total_bp: last_upper,
        });
    }

    let derived_seed = derive_clip_seed(spec.base_seed, track_index, slot_index, trigger_count);
    let mut state = DeterministicSeedState::new(derived_seed);
    let roll_bp = state.next_basis_point();

    for branch in &spec.branches {
        if roll_bp < branch.cumulative_upper_bp {
            return Ok(FollowRouletteDraw {
                clip_id: spec.clip_id.clone(),
                trigger_count,
                derived_seed,
                roll_bp,
                selected_branch_id: branch.id.clone(),
                selected_action: branch.action,
            });
        }
    }

    let fallback = spec
        .branches
        .last()
        .ok_or(FollowActionSeedError::EmptyNormalizedSpec)?;
    Ok(FollowRouletteDraw {
        clip_id: spec.clip_id.clone(),
        trigger_count,
        derived_seed,
        roll_bp,
        selected_branch_id: fallback.id.clone(),
        selected_action: fallback.action,
    })
}

pub fn simulate_roulette_audit(
    plan: &ClipFollowActionPlan,
    tolerance_bp: u32,
    rounds: u64,
) -> Result<FollowActionSeedAudit, FollowActionSeedError> {
    if rounds == 0 {
        return Err(FollowActionSeedError::ZeroSimulationRounds);
    }
    let spec = validate_and_normalize_plan(plan, tolerance_bp)?;
    let disabled_branch_count = plan
        .branches
        .iter()
        .filter(|branch| !branch.enabled)
        .count();

    let mut branch_counts = BTreeMap::new();
    let mut unique_actions = BTreeSet::new();
    for branch in &spec.branches {
        branch_counts.insert(branch.id.clone(), 0_u64);
        unique_actions.insert(branch.action);
    }

    for count in 0..rounds {
        let draw = spin_follow_roulette(&spec, plan.track_index, plan.slot_index, count)?;
        if let Some(entry) = branch_counts.get_mut(&draw.selected_branch_id) {
            *entry = entry.saturating_add(1);
        }
    }

    let mut max_drift_bp: u32 = 0;
    for branch in &spec.branches {
        let hits = branch_counts.get(&branch.id).copied().unwrap_or(0);
        let empirical_bp =
            ((u128::from(hits) * u128::from(BASIS_POINTS_FULL_U64)) / u128::from(rounds)) as u32;
        let drift = empirical_bp.abs_diff(branch.normalized_bp);
        if drift > max_drift_bp {
            max_drift_bp = drift;
        }
    }

    Ok(FollowActionSeedAudit {
        valid: spec.total_bp == BASIS_POINTS_FULL,
        active_branch_count: spec.branches.len(),
        disabled_branch_count,
        total_weight: spec.total_weight,
        total_probability_bp: spec.total_bp,
        max_drift_bp,
        branch_counts,
        unique_actions,
    })
}

pub fn verify_seed_replay_stability(
    spec: &NormalizedFollowSpec,
    track_index: u32,
    slot_index: u32,
    trigger_counts: &[u64],
) -> Result<bool, FollowActionSeedError> {
    for &trigger_count in trigger_counts {
        let first = spin_follow_roulette(spec, track_index, slot_index, trigger_count)?;
        let second = spin_follow_roulette(spec, track_index, slot_index, trigger_count)?;
        if first != second {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests;
