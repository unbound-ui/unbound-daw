use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BreakpointCurveKind {
    Linear,
    Hold,
    FastLog,
    SlowExp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlignmentOrigin {
    MemberOnly,
    VcaOnly,
    AlignedPair,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationBreakpoint {
    pub sample_pos: u64,
    pub gain_db: f64,
    pub curve: BreakpointCurveKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLane {
    pub lane_id: String,
    pub points: Vec<AutomationBreakpoint>,
    pub is_armed_read: bool,
}

impl AutomationLane {
    pub fn validate(&self, max_points: usize) -> Result<(), CoalesceSpecError> {
        if self.lane_id.trim().is_empty() {
            return Err(CoalesceSpecError::InvalidChannelId);
        }
        if self.points.len() > max_points {
            return Err(CoalesceSpecError::TooManyBreakpoints {
                lane_id: self.lane_id.clone(),
                count: self.points.len(),
                limit: max_points,
            });
        }
        let mut prev_pos: Option<u64> = None;
        for pt in &self.points {
            if !pt.gain_db.is_finite() {
                return Err(CoalesceSpecError::NonFiniteValue {
                    context: format!("通道 {} 的断点增益非有限值", self.lane_id),
                });
            }
            if let Some(prev) = prev_pos {
                if pt.sample_pos < prev {
                    return Err(CoalesceSpecError::UnsortedBreakpoints {
                        lane_id: self.lane_id.clone(),
                        prev,
                        curr: pt.sample_pos,
                    });
                }
                if pt.sample_pos == prev {
                    return Err(CoalesceSpecError::DuplicateBreakpoint {
                        lane_id: self.lane_id.clone(),
                        sample_pos: pt.sample_pos,
                    });
                }
            }
            prev_pos = Some(pt.sample_pos);
        }
        Ok(())
    }

    pub fn sample_at(&self, pos: u64) -> f64 {
        let Some(first) = self.points.first() else {
            return 0.0;
        };
        if pos <= first.sample_pos {
            return first.gain_db;
        }
        let Some(last) = self.points.last() else {
            return 0.0;
        };
        if pos >= last.sample_pos {
            return last.gain_db;
        }
        let mut idx = 0usize;
        while idx + 1 < self.points.len() {
            let left = self.points[idx];
            let right = self.points[idx + 1];
            if pos >= left.sample_pos && pos <= right.sample_pos {
                return evaluate_curve_db(left, right, pos);
            }
            idx += 1;
        }
        last.gain_db
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalescePolicy {
    pub min_gain_db: f64,
    pub max_gain_db: f64,
    pub headroom_ceiling_db: f64,
    pub align_tolerance_samples: u64,
    pub max_breakpoints_per_lane: usize,
    pub drop_redundant_epsilon_db: f64,
    pub preserve_boundary_anchors: bool,
    pub clear_vca_lane_after_commit: bool,
}

impl Default for CoalescePolicy {
    fn default() -> Self {
        Self {
            min_gain_db: -96.0,
            max_gain_db: 12.0,
            headroom_ceiling_db: 6.0,
            align_tolerance_samples: 64,
            max_breakpoints_per_lane: 4096,
            drop_redundant_epsilon_db: 0.01,
            preserve_boundary_anchors: true,
            clear_vca_lane_after_commit: true,
        }
    }
}

impl CoalescePolicy {
    pub fn validate(&self) -> Result<(), CoalesceSpecError> {
        if !self.min_gain_db.is_finite()
            || !self.max_gain_db.is_finite()
            || !self.headroom_ceiling_db.is_finite()
            || !self.drop_redundant_epsilon_db.is_finite()
        {
            return Err(CoalesceSpecError::InvalidPolicy(
                "策略参数必须为有限数值".to_string(),
            ));
        }
        if self.min_gain_db >= self.max_gain_db {
            return Err(CoalesceSpecError::InvalidPolicy(
                "最小增益必须严格小于最大增益".to_string(),
            ));
        }
        if self.headroom_ceiling_db < self.min_gain_db
            || self.headroom_ceiling_db > self.max_gain_db
        {
            return Err(CoalesceSpecError::InvalidPolicy(
                "余量上限必须位于最小与最大增益之间".to_string(),
            ));
        }
        if self.max_breakpoints_per_lane < 2 {
            return Err(CoalesceSpecError::InvalidPolicy(
                "每条曲线断点上限至少为 2".to_string(),
            ));
        }
        if self.drop_redundant_epsilon_db < 0.0 {
            return Err(CoalesceSpecError::InvalidPolicy(
                "冗余断点剔除阈值不能为负数".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MemberFaderChannel {
    pub channel_id: String,
    pub label: String,
    pub lane: AutomationLane,
    pub trim_offset_db: f64,
    pub min_gain_db: f64,
    pub max_gain_db: f64,
    pub is_locked: bool,
    pub is_muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaCoalesceRequest {
    pub vca_id: String,
    pub vca_lane: AutomationLane,
    pub members: BTreeMap<String, MemberFaderChannel>,
    pub range_start: u64,
    pub range_end: u64,
    pub policy: CoalescePolicy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MergedBreakpoint {
    pub sample_pos: u64,
    pub base_member_db: f64,
    pub vca_delta_db: f64,
    pub raw_sum_db: f64,
    pub committed_db: f64,
    pub clamped_headroom: bool,
    pub clamped_floor: bool,
    pub origin: AlignmentOrigin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelCommitPlan {
    pub channel_id: String,
    pub merged_points: Vec<MergedBreakpoint>,
    pub aligned_pair_count: usize,
    pub headroom_clamp_count: usize,
    pub floor_clamp_count: usize,
    pub pruned_count: usize,
    pub max_peak_delta_db: f64,
    pub min_committed_db: f64,
    pub max_committed_db: f64,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedChannel {
    pub channel_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceCommitReport {
    pub vca_id: String,
    pub range_start: u64,
    pub range_end: u64,
    pub plans: BTreeMap<String, ChannelCommitPlan>,
    pub skipped: BTreeMap<String, SkippedChannel>,
    pub reset_vca_lane_recommended: bool,
    pub total_merged_points: usize,
    pub total_headroom_clamps: usize,
    pub total_floor_clamps: usize,
    pub total_aligned_pairs: usize,
    pub total_pruned_points: usize,
    pub report_checksum: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CoalesceSpecError {
    InvalidRange {
        start: u64,
        end: u64,
    },
    InvalidPolicy(String),
    EmptyVcaId,
    EmptyMembers,
    InvalidChannelId,
    NonFiniteValue {
        context: String,
    },
    UnsortedBreakpoints {
        lane_id: String,
        prev: u64,
        curr: u64,
    },
    DuplicateBreakpoint {
        lane_id: String,
        sample_pos: u64,
    },
    TooManyBreakpoints {
        lane_id: String,
        count: usize,
        limit: usize,
    },
    ChannelBoundsInvalid {
        channel_id: String,
        min_db: f64,
        max_db: f64,
    },
}

impl fmt::Display for CoalesceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { start, end } => {
                write!(f, "合并时间区间无效：起点 {start} 必须小于终点 {end}")
            }
            Self::InvalidPolicy(msg) => write!(f, "合并策略配置无效：{msg}"),
            Self::EmptyVcaId => write!(f, "VCA 标识不能为空"),
            Self::EmptyMembers => write!(f, "VCA 成员推子通道列表不能为空"),
            Self::InvalidChannelId => write!(f, "通道标识或曲线标识不能为空"),
            Self::NonFiniteValue { context } => write!(f, "检测到非法浮点数值：{context}"),
            Self::UnsortedBreakpoints {
                lane_id,
                prev,
                curr,
            } => write!(
                f,
                "曲线 {lane_id} 断点未按采样位置升序排列：前值 {prev} 大于当前值 {curr}"
            ),
            Self::DuplicateBreakpoint {
                lane_id,
                sample_pos,
            } => write!(f, "曲线 {lane_id} 在采样位置 {sample_pos} 存在重复断点"),
            Self::TooManyBreakpoints {
                lane_id,
                count,
                limit,
            } => write!(f, "曲线 {lane_id} 断点数量 {count} 超出上限 {limit}"),
            Self::ChannelBoundsInvalid {
                channel_id,
                min_db,
                max_db,
            } => write!(
                f,
                "成员通道 {channel_id} 增益边界无效：最小值 {min_db} 必须小于最大值 {max_db}"
            ),
        }
    }
}

impl std::error::Error for CoalesceSpecError {}

pub fn evaluate_curve_db(left: AutomationBreakpoint, right: AutomationBreakpoint, pos: u64) -> f64 {
    if pos <= left.sample_pos {
        return left.gain_db;
    }
    if pos >= right.sample_pos || right.sample_pos <= left.sample_pos {
        return right.gain_db;
    }
    let span = (right.sample_pos - left.sample_pos) as f64;
    let raw_t = ((pos - left.sample_pos) as f64 / span).clamp(0.0, 1.0);
    let shaped_t = match left.curve {
        BreakpointCurveKind::Linear => raw_t,
        BreakpointCurveKind::Hold => 0.0,
        BreakpointCurveKind::FastLog => raw_t.sqrt(),
        BreakpointCurveKind::SlowExp => raw_t * raw_t,
    };
    left.gain_db + (right.gain_db - left.gain_db) * shaped_t
}

pub fn clamp_with_headroom(
    value_db: f64,
    floor_db: f64,
    ceil_db: f64,
    headroom_db: f64,
) -> (f64, bool, bool) {
    let effective_ceil = ceil_db.min(headroom_db);
    if value_db < floor_db {
        return (floor_db, false, true);
    }
    if value_db > effective_ceil {
        return (effective_ceil, true, false);
    }
    (value_db, false, false)
}

pub fn align_breakpoints(
    vca_points: &[AutomationBreakpoint],
    member_points: &[AutomationBreakpoint],
    range_start: u64,
    range_end: u64,
    tolerance_samples: u64,
) -> Vec<(u64, AlignmentOrigin)> {
    let mut member_positions = BTreeSet::new();
    for pt in member_points {
        if pt.sample_pos >= range_start && pt.sample_pos <= range_end {
            member_positions.insert(pt.sample_pos);
        }
    }
    member_positions.insert(range_start);
    member_positions.insert(range_end);

    let mut timeline: BTreeMap<u64, AlignmentOrigin> = BTreeMap::new();
    for pos in &member_positions {
        timeline.insert(*pos, AlignmentOrigin::MemberOnly);
    }

    for pt in vca_points {
        if pt.sample_pos < range_start || pt.sample_pos > range_end {
            continue;
        }
        let mut matched: Option<(u64, u64)> = None;
        for member_pos in &member_positions {
            let diff = pt.sample_pos.abs_diff(*member_pos);
            if diff <= tolerance_samples {
                match matched {
                    Some((_, best_diff)) if diff >= best_diff => {}
                    _ => matched = Some((*member_pos, diff)),
                }
            }
        }
        if let Some((target_pos, _)) = matched {
            timeline.insert(target_pos, AlignmentOrigin::AlignedPair);
        } else {
            timeline
                .entry(pt.sample_pos)
                .and_modify(|origin| *origin = AlignmentOrigin::AlignedPair)
                .or_insert(AlignmentOrigin::VcaOnly);
        }
    }

    timeline.into_iter().collect()
}

pub fn prune_collinear_points(
    points: Vec<MergedBreakpoint>,
    epsilon_db: f64,
    preserve_boundaries: bool,
) -> (Vec<MergedBreakpoint>, usize) {
    if points.len() <= 2 || epsilon_db <= 0.0 {
        return (points, 0);
    }
    let mut kept = Vec::with_capacity(points.len());
    let mut pruned = 0usize;
    kept.push(points[0]);
    let last_idx = points.len() - 1;
    for idx in 1..last_idx {
        let prev = kept[kept.len() - 1];
        let curr = points[idx];
        let next = points[idx + 1];
        let must_keep = preserve_boundaries && curr.origin == AlignmentOrigin::AlignedPair;
        let clamp_edge = curr.clamped_headroom != prev.clamped_headroom
            || curr.clamped_headroom != next.clamped_headroom
            || curr.clamped_floor != prev.clamped_floor
            || curr.clamped_floor != next.clamped_floor;
        if must_keep || clamp_edge || next.sample_pos <= prev.sample_pos {
            kept.push(curr);
            continue;
        }
        let ratio =
            (curr.sample_pos - prev.sample_pos) as f64 / (next.sample_pos - prev.sample_pos) as f64;
        let expected = prev.committed_db + (next.committed_db - prev.committed_db) * ratio;
        if (curr.committed_db - expected).abs() <= epsilon_db {
            pruned += 1;
        } else {
            kept.push(curr);
        }
    }
    kept.push(points[last_idx]);
    (kept, pruned)
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= *byte as u64;
        *hash = hash.wrapping_mul(1_099_511_628_211);
    }
}

pub fn compute_plan_checksum(channel_id: &str, points: &[MergedBreakpoint]) -> u64 {
    let mut hash = 14_695_981_039_346_656_037u64;
    fnv1a_update(&mut hash, channel_id.as_bytes());
    for pt in points {
        fnv1a_update(&mut hash, &pt.sample_pos.to_le_bytes());
        fnv1a_update(&mut hash, &pt.committed_db.to_bits().to_le_bytes());
        let flags = (pt.clamped_headroom as u8) | ((pt.clamped_floor as u8) << 1);
        fnv1a_update(&mut hash, &[flags]);
    }
    hash
}

pub fn compute_report_checksum(report: &CoalesceCommitReport) -> u64 {
    let mut hash = 14_695_981_039_346_656_037u64;
    fnv1a_update(&mut hash, report.vca_id.as_bytes());
    fnv1a_update(&mut hash, &report.range_start.to_le_bytes());
    fnv1a_update(&mut hash, &report.range_end.to_le_bytes());
    for (id, plan) in &report.plans {
        fnv1a_update(&mut hash, id.as_bytes());
        fnv1a_update(&mut hash, &plan.checksum.to_le_bytes());
    }
    for (id, skipped) in &report.skipped {
        fnv1a_update(&mut hash, id.as_bytes());
        fnv1a_update(&mut hash, skipped.reason.as_bytes());
    }
    hash
}

pub fn plan_vca_coalesce_commit(
    request: &VcaCoalesceRequest,
) -> Result<CoalesceCommitReport, CoalesceSpecError> {
    if request.vca_id.trim().is_empty() {
        return Err(CoalesceSpecError::EmptyVcaId);
    }
    if request.range_start >= request.range_end {
        return Err(CoalesceSpecError::InvalidRange {
            start: request.range_start,
            end: request.range_end,
        });
    }
    request.policy.validate()?;
    request
        .vca_lane
        .validate(request.policy.max_breakpoints_per_lane)?;
    if request.members.is_empty() {
        return Err(CoalesceSpecError::EmptyMembers);
    }

    let mut plans = BTreeMap::new();
    let mut skipped = BTreeMap::new();
    let mut total_merged_points = 0usize;
    let mut total_headroom_clamps = 0usize;
    let mut total_floor_clamps = 0usize;
    let mut total_aligned_pairs = 0usize;
    let mut total_pruned_points = 0usize;

    for (key, member) in &request.members {
        if key.trim().is_empty() || member.channel_id.trim().is_empty() {
            return Err(CoalesceSpecError::InvalidChannelId);
        }
        if !member.trim_offset_db.is_finite()
            || !member.min_gain_db.is_finite()
            || !member.max_gain_db.is_finite()
        {
            return Err(CoalesceSpecError::NonFiniteValue {
                context: format!("成员通道 {} 存在非有限增益参数", member.channel_id),
            });
        }
        if member.min_gain_db >= member.max_gain_db {
            return Err(CoalesceSpecError::ChannelBoundsInvalid {
                channel_id: member.channel_id.clone(),
                min_db: member.min_gain_db,
                max_db: member.max_gain_db,
            });
        }
        member
            .lane
            .validate(request.policy.max_breakpoints_per_lane)?;

        if member.is_locked {
            skipped.insert(
                member.channel_id.clone(),
                SkippedChannel {
                    channel_id: member.channel_id.clone(),
                    reason: "通道已锁定，跳过 VCA 自动化合并写入".to_string(),
                },
            );
            continue;
        }
        if !member.lane.is_armed_read {
            skipped.insert(
                member.channel_id.clone(),
                SkippedChannel {
                    channel_id: member.channel_id.clone(),
                    reason: "通道未开启自动化读取，跳过合并写入".to_string(),
                },
            );
            continue;
        }

        let effective_floor = member.min_gain_db.max(request.policy.min_gain_db);
        let effective_ceil = member.max_gain_db.min(request.policy.max_gain_db);
        let aligned = align_breakpoints(
            &request.vca_lane.points,
            &member.lane.points,
            request.range_start,
            request.range_end,
            request.policy.align_tolerance_samples,
        );

        let mut merged_raw = Vec::with_capacity(aligned.len());
        for (pos, origin) in aligned {
            let base_member_db = member.lane.sample_at(pos) + member.trim_offset_db;
            let vca_delta_db = request.vca_lane.sample_at(pos);
            let raw_sum_db = base_member_db + vca_delta_db;
            let (committed_db, clamped_headroom, clamped_floor) = clamp_with_headroom(
                raw_sum_db,
                effective_floor,
                effective_ceil,
                request.policy.headroom_ceiling_db,
            );
            merged_raw.push(MergedBreakpoint {
                sample_pos: pos,
                base_member_db,
                vca_delta_db,
                raw_sum_db,
                committed_db,
                clamped_headroom,
                clamped_floor,
                origin,
            });
        }

        let (merged_points, pruned_count) = prune_collinear_points(
            merged_raw,
            request.policy.drop_redundant_epsilon_db,
            request.policy.preserve_boundary_anchors,
        );

        let mut aligned_pair_count = 0usize;
        let mut headroom_clamp_count = 0usize;
        let mut floor_clamp_count = 0usize;
        let mut max_peak_delta_db = 0.0f64;
        let mut min_committed_db = f64::INFINITY;
        let mut max_committed_db = f64::NEG_INFINITY;

        for pt in &merged_points {
            if pt.origin == AlignmentOrigin::AlignedPair {
                aligned_pair_count += 1;
            }
            if pt.clamped_headroom {
                headroom_clamp_count += 1;
            }
            if pt.clamped_floor {
                floor_clamp_count += 1;
            }
            let delta = pt.vca_delta_db.abs();
            if delta > max_peak_delta_db {
                max_peak_delta_db = delta;
            }
            if pt.committed_db < min_committed_db {
                min_committed_db = pt.committed_db;
            }
            if pt.committed_db > max_committed_db {
                max_committed_db = pt.committed_db;
            }
        }
        if merged_points.is_empty() {
            min_committed_db = 0.0;
            max_committed_db = 0.0;
        }

        let checksum = compute_plan_checksum(&member.channel_id, &merged_points);
        total_merged_points += merged_points.len();
        total_headroom_clamps += headroom_clamp_count;
        total_floor_clamps += floor_clamp_count;
        total_aligned_pairs += aligned_pair_count;
        total_pruned_points += pruned_count;

        plans.insert(
            member.channel_id.clone(),
            ChannelCommitPlan {
                channel_id: member.channel_id.clone(),
                merged_points,
                aligned_pair_count,
                headroom_clamp_count,
                floor_clamp_count,
                pruned_count,
                max_peak_delta_db,
                min_committed_db,
                max_committed_db,
                checksum,
            },
        );
    }

    let mut report = CoalesceCommitReport {
        vca_id: request.vca_id.clone(),
        range_start: request.range_start,
        range_end: request.range_end,
        plans,
        skipped,
        reset_vca_lane_recommended: request.policy.clear_vca_lane_after_commit,
        total_merged_points,
        total_headroom_clamps,
        total_floor_clamps,
        total_aligned_pairs,
        total_pruned_points,
        report_checksum: 0,
    };
    report.report_checksum = compute_report_checksum(&report);
    Ok(report)
}

pub fn apply_commit_plan_to_member(
    member: &MemberFaderChannel,
    plan: &ChannelCommitPlan,
    range_start: u64,
    range_end: u64,
) -> AutomationLane {
    let mut updated = Vec::new();
    for pt in &member.lane.points {
        if pt.sample_pos < range_start {
            updated.push(*pt);
        }
    }
    for merged in &plan.merged_points {
        updated.push(AutomationBreakpoint {
            sample_pos: merged.sample_pos,
            gain_db: merged.committed_db,
            curve: BreakpointCurveKind::Linear,
        });
    }
    for pt in &member.lane.points {
        if pt.sample_pos > range_end {
            updated.push(*pt);
        }
    }
    updated.sort_by_key(|pt| pt.sample_pos);
    updated.dedup_by_key(|pt| pt.sample_pos);
    AutomationLane {
        lane_id: member.lane.lane_id.clone(),
        points: updated,
        is_armed_read: member.lane.is_armed_read,
    }
}

#[cfg(test)]
mod tests;
