use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

fn max_clip_id_len() -> usize {
    64
}

fn fnv1a_offset_basis() -> u64 {
    0xcbf29ce484222325
}

fn fnv1a_prime() -> u64 {
    0x100000001b3
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowActionSpecError {
    EmptyChainSpec,
    EmptyClipId,
    ClipIdTooLong {
        clip_id: String,
        max_len: usize,
    },
    InvalidClipIdChar {
        clip_id: String,
    },
    ClipKeyMismatch {
        map_key: String,
        rule_clip_id: String,
    },
    InvalidTimeSignature {
        ticks_per_beat: u32,
        beats_per_bar: u32,
    },
    DurationOverflow {
        clip_id: String,
    },
    InvalidChainStepLimit {
        clip_id: String,
    },
    InvalidBranchWeight {
        clip_id: String,
        branch_name: &'static str,
    },
    UnknownTargetClip {
        source_clip: String,
        target_clip: String,
    },
    UnreachableSlotAction {
        source_clip: String,
        action_name: &'static str,
    },
    ZeroDurationSelfLoop {
        clip_id: String,
    },
    ZeroDurationCycle {
        cycle_path: Vec<String>,
    },
    ChainDepthExceeded {
        start_clip: String,
        depth: usize,
        limit: usize,
    },
}

impl FollowActionSpecError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::EmptyChainSpec => "E_FA_EMPTY_SPEC",
            Self::EmptyClipId => "E_FA_EMPTY_CLIP_ID",
            Self::ClipIdTooLong { .. } => "E_FA_CLIP_ID_TOO_LONG",
            Self::InvalidClipIdChar { .. } => "E_FA_INVALID_CLIP_ID",
            Self::ClipKeyMismatch { .. } => "E_FA_KEY_MISMATCH",
            Self::InvalidTimeSignature { .. } => "E_FA_INVALID_TIMESIG",
            Self::DurationOverflow { .. } => "E_FA_DURATION_OVERFLOW",
            Self::InvalidChainStepLimit { .. } => "E_FA_INVALID_STEP_LIMIT",
            Self::InvalidBranchWeight { .. } => "E_FA_INVALID_WEIGHT",
            Self::UnknownTargetClip { .. } => "E_FA_UNKNOWN_TARGET",
            Self::UnreachableSlotAction { .. } => "E_FA_UNREACHABLE_SLOT",
            Self::ZeroDurationSelfLoop { .. } => "E_FA_ZERO_SELF_LOOP",
            Self::ZeroDurationCycle { .. } => "E_FA_ZERO_CYCLE",
            Self::ChainDepthExceeded { .. } => "E_FA_DEPTH_EXCEEDED",
        }
    }
}

impl fmt::Display for FollowActionSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] ", self.code())?;
        match self {
            Self::EmptyChainSpec => write!(f, "跟进动作链规范不能为空"),
            Self::EmptyClipId => write!(f, "片段标识不能为空"),
            Self::ClipIdTooLong { clip_id, max_len } => {
                write!(f, "片段标识 {clip_id} 长度超过上限 {max_len}")
            }
            Self::InvalidClipIdChar { clip_id } => {
                write!(
                    f,
                    "片段标识 {clip_id} 含有非法字符，仅允许 ASCII 字母、数字、下划线或连字符"
                )
            }
            Self::ClipKeyMismatch {
                map_key,
                rule_clip_id,
            } => {
                write!(f, "映射键 {map_key} 与规则内片段标识 {rule_clip_id} 不一致")
            }
            Self::InvalidTimeSignature {
                ticks_per_beat,
                beats_per_bar,
            } => {
                write!(
                    f,
                    "时间基准非法：每拍时值 {ticks_per_beat} 与每小节拍数 {beats_per_bar} 均须大于 0"
                )
            }
            Self::DurationOverflow { clip_id } => {
                write!(f, "片段 {clip_id} 的跟进等待时值计算溢出")
            }
            Self::InvalidChainStepLimit { clip_id } => {
                write!(f, "片段 {clip_id} 的链条步数上限必须大于 0")
            }
            Self::InvalidBranchWeight {
                clip_id,
                branch_name,
            } => {
                write!(f, "片段 {clip_id} 的{branch_name}权重必须为非负有限数")
            }
            Self::UnknownTargetClip {
                source_clip,
                target_clip,
            } => {
                write!(
                    f,
                    "片段 {source_clip} 的跟进动作引用了不存在的目标片段 {target_clip}"
                )
            }
            Self::UnreachableSlotAction {
                source_clip,
                action_name,
            } => {
                write!(
                    f,
                    "片段 {source_clip} 的动作 {action_name} 在未启用回绕时无法到达有效槽位"
                )
            }
            Self::ZeroDurationSelfLoop { clip_id } => {
                write!(
                    f,
                    "片段 {clip_id} 存在零时值自跳转，可能导致现场演播无限循环"
                )
            }
            Self::ZeroDurationCycle { cycle_path } => {
                write!(f, "检测到零时值跟进动作死循环：{}", cycle_path.join(" -> "))
            }
            Self::ChainDepthExceeded {
                start_clip,
                depth,
                limit,
            } => {
                write!(
                    f,
                    "从片段 {start_clip} 出发的链条深度 {depth} 超过上限 {limit}"
                )
            }
        }
    }
}

impl Error for FollowActionSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClipSlotCoord {
    pub track_index: u32,
    pub scene_index: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowActionKind {
    NoAction,
    Stop,
    PlayAgain,
    PreviousClip,
    NextClip,
    FirstClip,
    LastClip,
    AnyOtherClip,
    JumpToClip { target_id: String },
}

impl FollowActionKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::NoAction => "无动作",
            Self::Stop => "停止",
            Self::PlayAgain => "重播当前片段",
            Self::PreviousClip => "切换至上一片段",
            Self::NextClip => "切换至下一片段",
            Self::FirstClip => "切换至首片段",
            Self::LastClip => "切换至末片段",
            Self::AnyOtherClip => "随机切换至其他片段",
            Self::JumpToClip { .. } => "精确跳转至目标片段",
        }
    }

    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::NoAction | Self::Stop)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowActionBranch {
    pub action: FollowActionKind,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedBranchPair {
    pub primary_probability: f64,
    pub secondary_probability: f64,
    pub primary_action: FollowActionKind,
    pub secondary_action: FollowActionKind,
    pub active_branch_count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionTiming {
    pub bars: u32,
    pub beats: u32,
    pub sub_ticks: u32,
    pub ticks_per_beat: u32,
    pub beats_per_bar: u32,
}

impl FollowActionTiming {
    pub fn total_ticks(&self, clip_id: &str) -> Result<u64, FollowActionSpecError> {
        if self.ticks_per_beat == 0 || self.beats_per_bar == 0 {
            return Err(FollowActionSpecError::InvalidTimeSignature {
                ticks_per_beat: self.ticks_per_beat,
                beats_per_bar: self.beats_per_bar,
            });
        }
        let bar_beats = u64::from(self.bars)
            .checked_mul(u64::from(self.beats_per_bar))
            .ok_or_else(|| FollowActionSpecError::DurationOverflow {
                clip_id: clip_id.to_owned(),
            })?;
        let all_beats = bar_beats
            .checked_add(u64::from(self.beats))
            .ok_or_else(|| FollowActionSpecError::DurationOverflow {
                clip_id: clip_id.to_owned(),
            })?;
        let beat_ticks = all_beats
            .checked_mul(u64::from(self.ticks_per_beat))
            .ok_or_else(|| FollowActionSpecError::DurationOverflow {
                clip_id: clip_id.to_owned(),
            })?;
        beat_ticks
            .checked_add(u64::from(self.sub_ticks))
            .ok_or_else(|| FollowActionSpecError::DurationOverflow {
                clip_id: clip_id.to_owned(),
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionLinkPolicy {
    Unlinked,
    LinkedToClipLength,
    LoopCountThenFollow { loop_count: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipFollowActionRule {
    pub clip_id: String,
    pub slot: ClipSlotCoord,
    pub clip_length_ticks: u64,
    pub enabled: bool,
    pub timing: FollowActionTiming,
    pub link_policy: FollowActionLinkPolicy,
    pub primary: FollowActionBranch,
    pub secondary: FollowActionBranch,
    pub allow_wrap_around: bool,
    pub max_chain_steps: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowActionChainSpec {
    pub rules: BTreeMap<String, ClipFollowActionRule>,
    pub default_ticks_per_beat: u32,
    pub default_beats_per_bar: u32,
    pub max_global_chain_depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainAuditWarning {
    pub clip_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowActionAuditReport {
    pub total_clips: usize,
    pub enabled_clips: usize,
    pub normalized_pairs: BTreeMap<String, NormalizedBranchPair>,
    pub zero_duration_edges: BTreeMap<String, Vec<String>>,
    pub warnings: Vec<ChainAuditWarning>,
    pub max_observed_depth: usize,
    pub deterministic_fingerprint: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VisitState {
    Unvisited,
    Visiting,
    Visited,
}

fn validate_clip_id(clip_id: &str) -> Result<(), FollowActionSpecError> {
    if clip_id.is_empty() {
        return Err(FollowActionSpecError::EmptyClipId);
    }
    let max_len = max_clip_id_len();
    if clip_id.len() > max_len {
        return Err(FollowActionSpecError::ClipIdTooLong {
            clip_id: clip_id.to_owned(),
            max_len,
        });
    }
    if !clip_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(FollowActionSpecError::InvalidClipIdChar {
            clip_id: clip_id.to_owned(),
        });
    }
    Ok(())
}

pub fn normalize_dual_branches(
    clip_id: &str,
    primary: &FollowActionBranch,
    secondary: &FollowActionBranch,
) -> Result<NormalizedBranchPair, FollowActionSpecError> {
    if !primary.weight.is_finite() || primary.weight < 0.0 {
        return Err(FollowActionSpecError::InvalidBranchWeight {
            clip_id: clip_id.to_owned(),
            branch_name: "主分支",
        });
    }
    if !secondary.weight.is_finite() || secondary.weight < 0.0 {
        return Err(FollowActionSpecError::InvalidBranchWeight {
            clip_id: clip_id.to_owned(),
            branch_name: "副分支",
        });
    }
    let sum = primary.weight + secondary.weight;
    if !sum.is_finite() {
        return Err(FollowActionSpecError::InvalidBranchWeight {
            clip_id: clip_id.to_owned(),
            branch_name: "双分支总",
        });
    }
    if sum == 0.0 {
        return Ok(NormalizedBranchPair {
            primary_probability: 0.0,
            secondary_probability: 0.0,
            primary_action: FollowActionKind::NoAction,
            secondary_action: FollowActionKind::NoAction,
            active_branch_count: 0,
        });
    }
    if primary.weight > 0.0 && secondary.weight == 0.0 {
        return Ok(NormalizedBranchPair {
            primary_probability: 1.0,
            secondary_probability: 0.0,
            primary_action: primary.action.clone(),
            secondary_action: FollowActionKind::NoAction,
            active_branch_count: 1,
        });
    }
    if primary.weight == 0.0 && secondary.weight > 0.0 {
        return Ok(NormalizedBranchPair {
            primary_probability: 0.0,
            secondary_probability: 1.0,
            primary_action: FollowActionKind::NoAction,
            secondary_action: secondary.action.clone(),
            active_branch_count: 1,
        });
    }
    let p = primary.weight / sum;
    let q = 1.0 - p;
    Ok(NormalizedBranchPair {
        primary_probability: p,
        secondary_probability: q,
        primary_action: primary.action.clone(),
        secondary_action: secondary.action.clone(),
        active_branch_count: 2,
    })
}

pub fn resolve_effective_trigger_ticks(
    rule: &ClipFollowActionRule,
) -> Result<u64, FollowActionSpecError> {
    let explicit_ticks = rule.timing.total_ticks(&rule.clip_id)?;
    match rule.link_policy {
        FollowActionLinkPolicy::Unlinked => Ok(explicit_ticks),
        FollowActionLinkPolicy::LinkedToClipLength => Ok(rule.clip_length_ticks),
        FollowActionLinkPolicy::LoopCountThenFollow { loop_count } => rule
            .clip_length_ticks
            .checked_mul(u64::from(loop_count))
            .ok_or_else(|| FollowActionSpecError::DurationOverflow {
                clip_id: rule.clip_id.clone(),
            }),
    }
}

fn build_track_slots(
    rules: &BTreeMap<String, ClipFollowActionRule>,
) -> BTreeMap<u32, Vec<(u32, String)>> {
    let mut by_track: BTreeMap<u32, Vec<(u32, String)>> = BTreeMap::new();
    for (id, rule) in rules {
        by_track
            .entry(rule.slot.track_index)
            .or_default()
            .push((rule.slot.scene_index, id.clone()));
    }
    for slots in by_track.values_mut() {
        slots.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    }
    by_track
}

fn resolve_single_action_targets(
    rule: &ClipFollowActionRule,
    action: &FollowActionKind,
    all_rules: &BTreeMap<String, ClipFollowActionRule>,
    track_slots: &BTreeMap<u32, Vec<(u32, String)>>,
) -> Result<Vec<String>, FollowActionSpecError> {
    let track: &[(u32, String)] = match track_slots.get(&rule.slot.track_index) {
        Some(items) => items.as_slice(),
        None => &[],
    };
    let current_pos = track.iter().position(|(_, id)| id == &rule.clip_id);

    match action {
        FollowActionKind::NoAction | FollowActionKind::Stop => Ok(Vec::new()),
        FollowActionKind::PlayAgain => Ok(vec![rule.clip_id.clone()]),
        FollowActionKind::JumpToClip { target_id } => {
            if !all_rules.contains_key(target_id) {
                return Err(FollowActionSpecError::UnknownTargetClip {
                    source_clip: rule.clip_id.clone(),
                    target_clip: target_id.clone(),
                });
            }
            Ok(vec![target_id.clone()])
        }
        FollowActionKind::FirstClip => match track.first() {
            Some((_, id)) => Ok(vec![id.clone()]),
            None => Err(FollowActionSpecError::UnreachableSlotAction {
                source_clip: rule.clip_id.clone(),
                action_name: action.label_zh(),
            }),
        },
        FollowActionKind::LastClip => match track.last() {
            Some((_, id)) => Ok(vec![id.clone()]),
            None => Err(FollowActionSpecError::UnreachableSlotAction {
                source_clip: rule.clip_id.clone(),
                action_name: action.label_zh(),
            }),
        },
        FollowActionKind::PreviousClip => {
            let Some(pos) = current_pos else {
                return Err(FollowActionSpecError::UnreachableSlotAction {
                    source_clip: rule.clip_id.clone(),
                    action_name: action.label_zh(),
                });
            };
            if pos > 0 {
                Ok(vec![track[pos - 1].1.clone()])
            } else if rule.allow_wrap_around && !track.is_empty() {
                Ok(vec![track[track.len() - 1].1.clone()])
            } else {
                Err(FollowActionSpecError::UnreachableSlotAction {
                    source_clip: rule.clip_id.clone(),
                    action_name: action.label_zh(),
                })
            }
        }
        FollowActionKind::NextClip => {
            let Some(pos) = current_pos else {
                return Err(FollowActionSpecError::UnreachableSlotAction {
                    source_clip: rule.clip_id.clone(),
                    action_name: action.label_zh(),
                });
            };
            if pos + 1 < track.len() {
                Ok(vec![track[pos + 1].1.clone()])
            } else if rule.allow_wrap_around && !track.is_empty() {
                Ok(vec![track[0].1.clone()])
            } else {
                Err(FollowActionSpecError::UnreachableSlotAction {
                    source_clip: rule.clip_id.clone(),
                    action_name: action.label_zh(),
                })
            }
        }
        FollowActionKind::AnyOtherClip => {
            let others: Vec<String> = track
                .iter()
                .filter(|(_, id)| id != &rule.clip_id)
                .map(|(_, id)| id.clone())
                .collect();
            if others.is_empty() {
                return Err(FollowActionSpecError::UnreachableSlotAction {
                    source_clip: rule.clip_id.clone(),
                    action_name: action.label_zh(),
                });
            }
            Ok(others)
        }
    }
}

fn find_zero_duration_cycle(adjacency: &BTreeMap<String, BTreeSet<String>>) -> Option<Vec<String>> {
    let mut state: BTreeMap<String, VisitState> = BTreeMap::new();
    for node in adjacency.keys() {
        state.insert(node.clone(), VisitState::Unvisited);
    }

    let nodes: Vec<String> = adjacency.keys().cloned().collect();
    for start in nodes {
        if state.get(&start).copied() != Some(VisitState::Unvisited) {
            continue;
        }
        let mut path: Vec<String> = Vec::new();
        let mut stack: Vec<(String, usize)> = vec![(start.clone(), 0)];
        state.insert(start.clone(), VisitState::Visiting);
        path.push(start);

        while let Some((node, next_idx)) = stack.last_mut() {
            let neighbors: Vec<String> = match adjacency.get(node) {
                Some(s) => s.iter().cloned().collect(),
                None => Vec::new(),
            };
            if *next_idx >= neighbors.len() {
                let finished = node.clone();
                state.insert(finished, VisitState::Visited);
                path.pop();
                stack.pop();
                continue;
            }
            let neighbor = neighbors[*next_idx].clone();
            *next_idx += 1;

            let visit_state = match state.get(&neighbor) {
                Some(v) => *v,
                None => VisitState::Visited,
            };
            match visit_state {
                VisitState::Visiting => {
                    let start_pos = match path.iter().position(|n| n == &neighbor) {
                        Some(pos) => pos,
                        None => 0,
                    };
                    let mut cycle = path[start_pos..].to_vec();
                    cycle.push(neighbor);
                    return Some(cycle);
                }
                VisitState::Unvisited => {
                    state.insert(neighbor.clone(), VisitState::Visiting);
                    path.push(neighbor.clone());
                    stack.push((neighbor, 0));
                }
                VisitState::Visited => {}
            }
        }
    }
    None
}

fn compute_max_chain_depth(
    adjacency: &BTreeMap<String, BTreeSet<String>>,
    limit: usize,
) -> Result<usize, FollowActionSpecError> {
    let mut global_max = 0usize;
    for start in adjacency.keys() {
        let mut stack: Vec<(String, usize, BTreeSet<String>)> = Vec::new();
        let mut initial_visited = BTreeSet::new();
        initial_visited.insert(start.clone());
        stack.push((start.clone(), 0, initial_visited));

        while let Some((node, depth, visited)) = stack.pop() {
            if depth > limit {
                return Err(FollowActionSpecError::ChainDepthExceeded {
                    start_clip: start.clone(),
                    depth,
                    limit,
                });
            }
            if depth > global_max {
                global_max = depth;
            }
            let Some(neighbors) = adjacency.get(&node) else {
                continue;
            };
            for next in neighbors {
                if visited.contains(next) {
                    continue;
                }
                let mut next_visited = visited.clone();
                next_visited.insert(next.clone());
                stack.push((next.clone(), depth + 1, next_visited));
            }
        }
    }
    Ok(global_max)
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    let prime = fnv1a_prime();
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

fn compute_report_fingerprint(
    normalized_pairs: &BTreeMap<String, NormalizedBranchPair>,
    zero_duration_edges: &BTreeMap<String, Vec<String>>,
) -> u64 {
    let mut hash = fnv1a_offset_basis();
    for (clip_id, pair) in normalized_pairs {
        hash = fnv1a_update_bytes(hash, clip_id.as_bytes());
        hash = fnv1a_update_bytes(hash, &pair.primary_probability.to_bits().to_le_bytes());
        hash = fnv1a_update_bytes(hash, &pair.secondary_probability.to_bits().to_le_bytes());
        hash = fnv1a_update_bytes(hash, &[pair.active_branch_count]);
    }
    for (source, targets) in zero_duration_edges {
        hash = fnv1a_update_bytes(hash, b"Z:");
        hash = fnv1a_update_bytes(hash, source.as_bytes());
        for target in targets {
            hash = fnv1a_update_bytes(hash, b"->");
            hash = fnv1a_update_bytes(hash, target.as_bytes());
        }
    }
    hash
}

pub fn validate_follow_action_chain(
    spec: &FollowActionChainSpec,
) -> Result<FollowActionAuditReport, FollowActionSpecError> {
    if spec.rules.is_empty() {
        return Err(FollowActionSpecError::EmptyChainSpec);
    }
    if spec.default_ticks_per_beat == 0 || spec.default_beats_per_bar == 0 {
        return Err(FollowActionSpecError::InvalidTimeSignature {
            ticks_per_beat: spec.default_ticks_per_beat,
            beats_per_bar: spec.default_beats_per_bar,
        });
    }

    let track_slots = build_track_slots(&spec.rules);
    let mut normalized_pairs: BTreeMap<String, NormalizedBranchPair> = BTreeMap::new();
    let mut zero_adj: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut full_adj: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut warnings: Vec<ChainAuditWarning> = Vec::new();
    let mut enabled_clips = 0usize;

    for (map_key, rule) in &spec.rules {
        validate_clip_id(map_key)?;
        validate_clip_id(&rule.clip_id)?;
        if map_key != &rule.clip_id {
            return Err(FollowActionSpecError::ClipKeyMismatch {
                map_key: map_key.clone(),
                rule_clip_id: rule.clip_id.clone(),
            });
        }
        if rule.max_chain_steps == 0 {
            return Err(FollowActionSpecError::InvalidChainStepLimit {
                clip_id: rule.clip_id.clone(),
            });
        }

        let normalized = normalize_dual_branches(&rule.clip_id, &rule.primary, &rule.secondary)?;
        let effective_ticks = resolve_effective_trigger_ticks(rule)?;

        if !rule.enabled {
            normalized_pairs.insert(rule.clip_id.clone(), normalized);
            full_adj.entry(rule.clip_id.clone()).or_default();
            continue;
        }
        enabled_clips += 1;

        if normalized.active_branch_count == 0 {
            warnings.push(ChainAuditWarning {
                clip_id: rule.clip_id.clone(),
                message: "已启用跟进动作但双分支权重均为 0，将回退为无动作".to_owned(),
            });
        }

        let mut target_set: BTreeSet<String> = BTreeSet::new();
        if normalized.primary_probability > 0.0 && !normalized.primary_action.is_terminal() {
            let targets = resolve_single_action_targets(
                rule,
                &normalized.primary_action,
                &spec.rules,
                &track_slots,
            )?;
            for t in targets {
                target_set.insert(t);
            }
        }
        if normalized.secondary_probability > 0.0 && !normalized.secondary_action.is_terminal() {
            let targets = resolve_single_action_targets(
                rule,
                &normalized.secondary_action,
                &spec.rules,
                &track_slots,
            )?;
            for t in targets {
                target_set.insert(t);
            }
        }

        if effective_ticks == 0 && !target_set.is_empty() {
            if target_set.contains(&rule.clip_id) {
                return Err(FollowActionSpecError::ZeroDurationSelfLoop {
                    clip_id: rule.clip_id.clone(),
                });
            }
            zero_adj.insert(rule.clip_id.clone(), target_set.clone());
        } else if effective_ticks == 0 && target_set.is_empty() {
            warnings.push(ChainAuditWarning {
                clip_id: rule.clip_id.clone(),
                message: "零时值跟进动作仅包含停止或无动作，已安全放行".to_owned(),
            });
        }

        full_adj.insert(rule.clip_id.clone(), target_set);
        normalized_pairs.insert(rule.clip_id.clone(), normalized);
    }

    if let Some(cycle_path) = find_zero_duration_cycle(&zero_adj) {
        return Err(FollowActionSpecError::ZeroDurationCycle { cycle_path });
    }

    let max_observed_depth = compute_max_chain_depth(&full_adj, spec.max_global_chain_depth)?;

    let zero_duration_edges: BTreeMap<String, Vec<String>> = zero_adj
        .into_iter()
        .map(|(k, v)| (k, v.into_iter().collect()))
        .collect();

    let deterministic_fingerprint =
        compute_report_fingerprint(&normalized_pairs, &zero_duration_edges);

    Ok(FollowActionAuditReport {
        total_clips: spec.rules.len(),
        enabled_clips,
        normalized_pairs,
        zero_duration_edges,
        warnings,
        max_observed_depth,
        deterministic_fingerprint,
    })
}

#[derive(Debug, Clone, Default)]
pub struct FollowActionChainRegistry {
    rules: BTreeMap<String, ClipFollowActionRule>,
}

impl FollowActionChainRegistry {
    pub fn new() -> Self {
        Self {
            rules: BTreeMap::new(),
        }
    }

    pub fn insert_rule(&mut self, rule: ClipFollowActionRule) -> Result<(), FollowActionSpecError> {
        validate_clip_id(&rule.clip_id)?;
        let _ = normalize_dual_branches(&rule.clip_id, &rule.primary, &rule.secondary)?;
        let _ = resolve_effective_trigger_ticks(&rule)?;
        self.rules.insert(rule.clip_id.clone(), rule);
        Ok(())
    }

    pub fn remove_rule(&mut self, clip_id: &str) -> Option<ClipFollowActionRule> {
        self.rules.remove(clip_id)
    }

    pub fn get_rule(&self, clip_id: &str) -> Option<&ClipFollowActionRule> {
        self.rules.get(clip_id)
    }

    pub fn clips_on_track(&self, track_index: u32) -> Vec<String> {
        let mut items: Vec<(u32, String)> = self
            .rules
            .values()
            .filter(|r| r.slot.track_index == track_index)
            .map(|r| (r.slot.scene_index, r.clip_id.clone()))
            .collect();
        items.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        items.into_iter().map(|(_, id)| id).collect()
    }

    pub fn build_spec(
        &self,
        default_ticks_per_beat: u32,
        default_beats_per_bar: u32,
        max_global_chain_depth: usize,
    ) -> FollowActionChainSpec {
        FollowActionChainSpec {
            rules: self.rules.clone(),
            default_ticks_per_beat,
            default_beats_per_bar,
            max_global_chain_depth,
        }
    }

    pub fn audit(
        &self,
        default_ticks_per_beat: u32,
        default_beats_per_bar: u32,
        max_global_chain_depth: usize,
    ) -> Result<FollowActionAuditReport, FollowActionSpecError> {
        let spec = self.build_spec(
            default_ticks_per_beat,
            default_beats_per_bar,
            max_global_chain_depth,
        );
        validate_follow_action_chain(&spec)
    }
}

#[cfg(test)]
mod tests;
