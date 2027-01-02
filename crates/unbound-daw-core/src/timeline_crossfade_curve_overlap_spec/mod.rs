use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurveKind {
    Linear,
    EqualPower,
    SCurve,
}

impl CrossfadeCurveKind {
    pub fn display_name_zh(&self) -> &'static str {
        match self {
            Self::Linear => "线性淡化",
            Self::EqualPower => "等功率淡化",
            Self::SCurve => "S 曲线淡化",
        }
    }

    pub fn evaluate_gains(
        &self,
        normalized_t: f64,
    ) -> Result<CrossfadeGainPair, CrossfadeSpecError> {
        if !normalized_t.is_finite() {
            return Err(CrossfadeSpecError::InvalidParameter(
                "归一化时间参数必须为有限浮点数".to_string(),
            ));
        }
        if !(0.0..=1.0).contains(&normalized_t) {
            return Err(CrossfadeSpecError::InvalidParameter(format!(
                "归一化时间参数超出范围 [0.0, 1.0]：{normalized_t}"
            )));
        }

        let (fade_out_gain, fade_in_gain) = match self {
            Self::Linear => (1.0 - normalized_t, normalized_t),
            Self::EqualPower => {
                let angle = normalized_t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::SCurve => {
                let smooth = normalized_t * normalized_t * (3.0 - 2.0 * normalized_t);
                (1.0 - smooth, smooth)
            }
        };

        let linear_sum = fade_out_gain + fade_in_gain;
        let power_sum = fade_out_gain * fade_out_gain + fade_in_gain * fade_in_gain;

        Ok(CrossfadeGainPair {
            fade_out_gain,
            fade_in_gain,
            linear_sum,
            power_sum,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGainPair {
    pub fade_out_gain: f64,
    pub fade_in_gain: f64,
    pub linear_sum: f64,
    pub power_sum: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioClipSpan {
    pub clip_id: u64,
    pub track_id: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub head_handle_samples: u64,
    pub tail_handle_samples: u64,
    pub priority: u32,
}

impl AudioClipSpan {
    pub fn duration_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }

    pub fn validate(&self) -> Result<(), CrossfadeSpecError> {
        if self.end_sample <= self.start_sample {
            return Err(CrossfadeSpecError::InvalidParameter(format!(
                "音频片段 {} 的结束采样点 {} 必须大于起始采样点 {}",
                self.clip_id, self.end_sample, self.start_sample
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadeOverlapSpec {
    pub spec_id: u64,
    pub track_id: u64,
    pub outgoing_clip_id: u64,
    pub incoming_clip_id: u64,
    pub overlap_start_sample: u64,
    pub overlap_end_sample: u64,
    pub curve: CrossfadeCurveKind,
    pub min_overlap_samples: u64,
    pub max_overlap_samples: u64,
    pub allow_auto_clamp: bool,
    pub enabled: bool,
}

impl CrossfadeOverlapSpec {
    pub fn overlap_len_samples(&self) -> u64 {
        self.overlap_end_sample
            .saturating_sub(self.overlap_start_sample)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolutionStrategy {
    RejectOnConflict,
    ClampToOverlapAndHandles,
    PrioritizeIncomingClip,
    PrioritizeOutgoingClip,
    SplitAtMidpoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadeOverlapPolicy {
    pub default_curve: CrossfadeCurveKind,
    pub min_overlap_samples: u64,
    pub max_overlap_samples: u64,
    pub require_same_track: bool,
    pub enforce_handle_bounds: bool,
    pub strategy: ConflictResolutionStrategy,
}

impl Default for CrossfadeOverlapPolicy {
    fn default() -> Self {
        Self {
            default_curve: CrossfadeCurveKind::EqualPower,
            min_overlap_samples: 16,
            max_overlap_samples: 480_000,
            require_same_track: true,
            enforce_handle_bounds: true,
            strategy: ConflictResolutionStrategy::ClampToOverlapAndHandles,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeConflictKind {
    InvalidClipSpan,
    ZeroOrNegativeOverlap,
    CrossTrackMismatch,
    BelowMinimumOverlap,
    ExceedsMaximumOverlap,
    ExceedsClipDuration,
    ExceedsHandleCapacity,
    ChainedOverlapCollision,
    DuplicateSpecId,
    DuplicateClipId,
    MissingReferencedClip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadeConflict {
    pub kind: CrossfadeConflictKind,
    pub spec_id: Option<u64>,
    pub track_id: u64,
    pub related_clip_ids: BTreeSet<u64>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrossfadeResolutionAction {
    Kept,
    ClampedWindow {
        original_start: u64,
        original_end: u64,
        resolved_start: u64,
        resolved_end: u64,
    },
    ShortenedForChain {
        original_start: u64,
        original_end: u64,
        resolved_start: u64,
        resolved_end: u64,
    },
    Disabled,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCrossfadeSpec {
    pub spec: CrossfadeOverlapSpec,
    pub action: CrossfadeResolutionAction,
    pub midpoint_gains: CrossfadeGainPair,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeBatchReport {
    pub resolved_by_track: BTreeMap<u64, Vec<ResolvedCrossfadeSpec>>,
    pub conflicts: Vec<CrossfadeConflict>,
    pub active_count: usize,
    pub clamped_count: usize,
    pub disabled_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrossfadeSpecError {
    InvalidParameter(String),
    DuplicateClip(u64),
    DuplicateSpec(u64),
    UnresolvedConflict(String),
}

impl fmt::Display for CrossfadeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter(msg) => write!(f, "参数无效：{msg}"),
            Self::DuplicateClip(id) => write!(f, "检测到重复的音频片段标识：{id}"),
            Self::DuplicateSpec(id) => write!(f, "检测到重复的交叉淡化规范标识：{id}"),
            Self::UnresolvedConflict(msg) => write!(f, "存在未消解的交叉淡化冲突：{msg}"),
        }
    }
}

impl std::error::Error for CrossfadeSpecError {}

pub fn sample_curve_table(
    curve: CrossfadeCurveKind,
    steps: usize,
) -> Result<Vec<CrossfadeGainPair>, CrossfadeSpecError> {
    if steps < 2 {
        return Err(CrossfadeSpecError::InvalidParameter(
            "采样表点数必须至少为 2".to_string(),
        ));
    }
    let denom = (steps - 1) as f64;
    let mut table = Vec::with_capacity(steps);
    for idx in 0..steps {
        let t = (idx as f64) / denom;
        table.push(curve.evaluate_gains(t)?);
    }
    Ok(table)
}

pub fn verify_curve_boundary_conditions(
    curve: CrossfadeCurveKind,
    tolerance: f64,
) -> Result<bool, CrossfadeSpecError> {
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(CrossfadeSpecError::InvalidParameter(
            "容差必须为正有限浮点数".to_string(),
        ));
    }

    let start = curve.evaluate_gains(0.0)?;
    let mid = curve.evaluate_gains(0.5)?;
    let end = curve.evaluate_gains(1.0)?;

    let endpoints_ok = (start.fade_out_gain - 1.0).abs() <= tolerance
        && start.fade_in_gain.abs() <= tolerance
        && end.fade_out_gain.abs() <= tolerance
        && (end.fade_in_gain - 1.0).abs() <= tolerance;

    let invariant_ok = match curve {
        CrossfadeCurveKind::EqualPower => {
            (start.power_sum - 1.0).abs() <= tolerance
                && (mid.power_sum - 1.0).abs() <= tolerance
                && (end.power_sum - 1.0).abs() <= tolerance
        }
        CrossfadeCurveKind::Linear | CrossfadeCurveKind::SCurve => {
            (start.linear_sum - 1.0).abs() <= tolerance
                && (mid.linear_sum - 1.0).abs() <= tolerance
                && (end.linear_sum - 1.0).abs() <= tolerance
        }
    };

    Ok(endpoints_ok && invariant_ok)
}

fn compute_effective_bounds(
    outgoing: &AudioClipSpan,
    incoming: &AudioClipSpan,
    policy: &CrossfadeOverlapPolicy,
) -> (u64, u64) {
    let geo_start = outgoing.start_sample.max(incoming.start_sample);
    let geo_end = outgoing.end_sample.min(incoming.end_sample);
    if !policy.enforce_handle_bounds {
        return (geo_start, geo_end);
    }

    let earliest_incoming = incoming
        .start_sample
        .saturating_sub(incoming.head_handle_samples);
    let latest_outgoing = outgoing
        .end_sample
        .saturating_add(outgoing.tail_handle_samples);
    let bounded_start = geo_start.max(earliest_incoming).max(outgoing.start_sample);
    let bounded_end = geo_end.min(latest_outgoing).min(incoming.end_sample);
    (bounded_start, bounded_end)
}

pub fn validate_single_spec(
    outgoing: &AudioClipSpan,
    incoming: &AudioClipSpan,
    spec: &CrossfadeOverlapSpec,
    policy: &CrossfadeOverlapPolicy,
) -> Result<ResolvedCrossfadeSpec, CrossfadeSpecError> {
    if policy.min_overlap_samples > policy.max_overlap_samples {
        return Err(CrossfadeSpecError::InvalidParameter(
            "策略最小重叠长度不能大于最大重叠长度".to_string(),
        ));
    }
    outgoing.validate()?;
    incoming.validate()?;

    if outgoing.clip_id == incoming.clip_id {
        return Err(CrossfadeSpecError::InvalidParameter(
            "淡出片段与淡入片段不能为同一片段".to_string(),
        ));
    }
    if spec.outgoing_clip_id != outgoing.clip_id || spec.incoming_clip_id != incoming.clip_id {
        return Err(CrossfadeSpecError::InvalidParameter(
            "交叉淡化规范引用的片段标识与输入片段不匹配".to_string(),
        ));
    }
    if policy.require_same_track
        && (outgoing.track_id != incoming.track_id || spec.track_id != outgoing.track_id)
    {
        return Err(CrossfadeSpecError::UnresolvedConflict(
            "交叉淡化双方片段必须位于同一音轨".to_string(),
        ));
    }

    let midpoint_gains = spec.curve.evaluate_gains(0.5)?;
    let mut updated = spec.clone();
    let mut notes = Vec::new();

    if !updated.enabled {
        notes.push("该交叉淡化规范已禁用，跳过边界强制调整".to_string());
        return Ok(ResolvedCrossfadeSpec {
            spec: updated,
            action: CrossfadeResolutionAction::Disabled,
            midpoint_gains,
            notes,
        });
    }

    if updated.overlap_end_sample <= updated.overlap_start_sample {
        return Err(CrossfadeSpecError::UnresolvedConflict(
            "交叉淡化重叠区间为空或非法".to_string(),
        ));
    }

    let effective_min = updated.min_overlap_samples.max(policy.min_overlap_samples);
    let effective_max = if updated.max_overlap_samples == 0 {
        policy.max_overlap_samples
    } else {
        updated.max_overlap_samples.min(policy.max_overlap_samples)
    };
    if effective_min > effective_max {
        return Err(CrossfadeSpecError::InvalidParameter(
            "有效最小重叠长度超过有效最大重叠长度".to_string(),
        ));
    }

    let (bound_start, bound_end) = compute_effective_bounds(outgoing, incoming, policy);
    if bound_end <= bound_start {
        return Err(CrossfadeSpecError::UnresolvedConflict(
            "相邻音频片段在当前句柄约束下不存在有效重叠区".to_string(),
        ));
    }

    let original_start = updated.overlap_start_sample;
    let original_end = updated.overlap_end_sample;
    let mut resolved_start = original_start;
    let mut resolved_end = original_end;

    if resolved_start < bound_start || resolved_end > bound_end {
        if policy.strategy == ConflictResolutionStrategy::RejectOnConflict
            || !updated.allow_auto_clamp
        {
            return Err(CrossfadeSpecError::UnresolvedConflict(format!(
                "规范 {} 的重叠区 [{}, {}) 超出有效边界 [{}, {})",
                updated.spec_id, original_start, original_end, bound_start, bound_end
            )));
        }
        resolved_start = resolved_start.max(bound_start);
        resolved_end = resolved_end.min(bound_end);
        notes.push("重叠区已裁剪至相邻片段与句柄允许边界内".to_string());
    }

    if resolved_end <= resolved_start {
        return Err(CrossfadeSpecError::UnresolvedConflict(format!(
            "规范 {} 裁剪后重叠区为空",
            updated.spec_id
        )));
    }

    let max_clip_len = outgoing.duration_samples().min(incoming.duration_samples());
    let allowed_max = effective_max.min(max_clip_len);
    let current_len = resolved_end - resolved_start;

    if current_len > allowed_max {
        if policy.strategy == ConflictResolutionStrategy::RejectOnConflict
            || !updated.allow_auto_clamp
        {
            return Err(CrossfadeSpecError::UnresolvedConflict(format!(
                "规范 {} 的重叠长度 {} 超过允许上限 {}",
                updated.spec_id, current_len, allowed_max
            )));
        }
        let trim = current_len - allowed_max;
        let trim_left = trim / 2;
        let trim_right = trim - trim_left;
        resolved_start = resolved_start.saturating_add(trim_left);
        resolved_end = resolved_end.saturating_sub(trim_right);
        notes.push("重叠长度已对称收缩至最大允许值".to_string());
    }

    let final_len = resolved_end.saturating_sub(resolved_start);
    if final_len < effective_min {
        if policy.strategy == ConflictResolutionStrategy::RejectOnConflict {
            return Err(CrossfadeSpecError::UnresolvedConflict(format!(
                "规范 {} 的重叠长度 {} 小于最小要求 {}",
                updated.spec_id, final_len, effective_min
            )));
        }
        updated.enabled = false;
        notes.push("裁剪后重叠长度低于最小值，已自动禁用该交叉淡化".to_string());
        return Ok(ResolvedCrossfadeSpec {
            spec: updated,
            action: CrossfadeResolutionAction::Disabled,
            midpoint_gains,
            notes,
        });
    }

    updated.overlap_start_sample = resolved_start;
    updated.overlap_end_sample = resolved_end;

    let action = if resolved_start != original_start || resolved_end != original_end {
        CrossfadeResolutionAction::ClampedWindow {
            original_start,
            original_end,
            resolved_start,
            resolved_end,
        }
    } else {
        CrossfadeResolutionAction::Kept
    };

    Ok(ResolvedCrossfadeSpec {
        spec: updated,
        action,
        midpoint_gains,
        notes,
    })
}

fn resolve_chain_collisions(
    items: &mut [ResolvedCrossfadeSpec],
    clips: &BTreeMap<u64, AudioClipSpan>,
    policy: &CrossfadeOverlapPolicy,
    conflicts: &mut Vec<CrossfadeConflict>,
) -> Result<(), CrossfadeSpecError> {
    items.sort_by_key(|item| {
        (
            item.spec.overlap_start_sample,
            item.spec.overlap_end_sample,
            item.spec.spec_id,
        )
    });

    if items.len() < 2 {
        return Ok(());
    }

    for idx in 1..items.len() {
        let prev_enabled = items[idx - 1].spec.enabled;
        let curr_enabled = items[idx].spec.enabled;
        if !prev_enabled || !curr_enabled {
            continue;
        }

        let prev_end = items[idx - 1].spec.overlap_end_sample;
        let curr_start = items[idx].spec.overlap_start_sample;
        if prev_end <= curr_start {
            continue;
        }

        let mut related = BTreeSet::new();
        related.insert(items[idx - 1].spec.outgoing_clip_id);
        related.insert(items[idx - 1].spec.incoming_clip_id);
        related.insert(items[idx].spec.outgoing_clip_id);
        related.insert(items[idx].spec.incoming_clip_id);

        let track_id = items[idx].spec.track_id;
        let prev_id = items[idx - 1].spec.spec_id;
        let curr_id = items[idx].spec.spec_id;

        conflicts.push(CrossfadeConflict {
            kind: CrossfadeConflictKind::ChainedOverlapCollision,
            spec_id: Some(curr_id),
            track_id,
            related_clip_ids: related,
            detail: format!(
                "相邻交叉淡化规范 {} 与 {} 在区间 [{}, {}) 发生链式重叠冲突",
                prev_id, curr_id, curr_start, prev_end
            ),
        });

        match policy.strategy {
            ConflictResolutionStrategy::RejectOnConflict => {
                return Err(CrossfadeSpecError::UnresolvedConflict(format!(
                    "音轨 {} 存在链式交叉淡化冲突：规范 {} 与 {}",
                    track_id, prev_id, curr_id
                )));
            }
            ConflictResolutionStrategy::PrioritizeIncomingClip => {
                let orig_s = items[idx - 1].spec.overlap_start_sample;
                let orig_e = items[idx - 1].spec.overlap_end_sample;
                let new_e = curr_start;
                if new_e <= orig_s
                    || new_e - orig_s
                        < items[idx - 1]
                            .spec
                            .min_overlap_samples
                            .max(policy.min_overlap_samples)
                {
                    items[idx - 1].spec.enabled = false;
                    items[idx - 1].action = CrossfadeResolutionAction::Disabled;
                    items[idx - 1]
                        .notes
                        .push("为优先保留后续淡入区间，前序交叉淡化已禁用".to_string());
                } else {
                    items[idx - 1].spec.overlap_end_sample = new_e;
                    items[idx - 1].action = CrossfadeResolutionAction::ShortenedForChain {
                        original_start: orig_s,
                        original_end: orig_e,
                        resolved_start: orig_s,
                        resolved_end: new_e,
                    };
                    items[idx - 1]
                        .notes
                        .push("为优先保留后续淡入区间，已截短前序淡化终点".to_string());
                }
            }
            ConflictResolutionStrategy::PrioritizeOutgoingClip => {
                let orig_s = items[idx].spec.overlap_start_sample;
                let orig_e = items[idx].spec.overlap_end_sample;
                let new_s = prev_end;
                if orig_e <= new_s
                    || orig_e - new_s
                        < items[idx]
                            .spec
                            .min_overlap_samples
                            .max(policy.min_overlap_samples)
                {
                    items[idx].spec.enabled = false;
                    items[idx].action = CrossfadeResolutionAction::Disabled;
                    items[idx]
                        .notes
                        .push("为优先保留前序淡出区间，后续交叉淡化已禁用".to_string());
                } else {
                    items[idx].spec.overlap_start_sample = new_s;
                    items[idx].action = CrossfadeResolutionAction::ShortenedForChain {
                        original_start: orig_s,
                        original_end: orig_e,
                        resolved_start: new_s,
                        resolved_end: orig_e,
                    };
                    items[idx]
                        .notes
                        .push("为优先保留前序淡出区间，已后移后续淡化起点".to_string());
                }
            }
            ConflictResolutionStrategy::SplitAtMidpoint
            | ConflictResolutionStrategy::ClampToOverlapAndHandles => {
                let mid = curr_start + (prev_end - curr_start) / 2;
                let prev_orig_s = items[idx - 1].spec.overlap_start_sample;
                let prev_orig_e = items[idx - 1].spec.overlap_end_sample;
                let curr_orig_s = items[idx].spec.overlap_start_sample;
                let curr_orig_e = items[idx].spec.overlap_end_sample;

                let prev_min = items[idx - 1]
                    .spec
                    .min_overlap_samples
                    .max(policy.min_overlap_samples);
                let curr_min = items[idx]
                    .spec
                    .min_overlap_samples
                    .max(policy.min_overlap_samples);

                let prev_priority = clips
                    .get(&items[idx - 1].spec.outgoing_clip_id)
                    .map(|c| c.priority)
                    .unwrap_or(0);
                let curr_priority = clips
                    .get(&items[idx].spec.incoming_clip_id)
                    .map(|c| c.priority)
                    .unwrap_or(0);

                if mid > prev_orig_s && mid - prev_orig_s >= prev_min {
                    items[idx - 1].spec.overlap_end_sample = mid;
                    items[idx - 1].action = CrossfadeResolutionAction::ShortenedForChain {
                        original_start: prev_orig_s,
                        original_end: prev_orig_e,
                        resolved_start: prev_orig_s,
                        resolved_end: mid,
                    };
                    items[idx - 1]
                        .notes
                        .push("链式冲突已按中点拆分前序淡化区间".to_string());
                } else if curr_priority >= prev_priority {
                    items[idx - 1].spec.enabled = false;
                    items[idx - 1].action = CrossfadeResolutionAction::Disabled;
                    items[idx - 1]
                        .notes
                        .push("中点拆分后前序淡化不足最小时长，已禁用".to_string());
                }

                if curr_orig_e > mid && curr_orig_e - mid >= curr_min {
                    items[idx].spec.overlap_start_sample = mid;
                    items[idx].action = CrossfadeResolutionAction::ShortenedForChain {
                        original_start: curr_orig_s,
                        original_end: curr_orig_e,
                        resolved_start: mid,
                        resolved_end: curr_orig_e,
                    };
                    items[idx]
                        .notes
                        .push("链式冲突已按中点拆分后续淡化区间".to_string());
                } else if prev_priority > curr_priority {
                    items[idx].spec.enabled = false;
                    items[idx].action = CrossfadeResolutionAction::Disabled;
                    items[idx]
                        .notes
                        .push("中点拆分后后续淡化不足最小时长，已禁用".to_string());
                }
            }
        }
    }

    Ok(())
}

pub fn resolve_track_overlaps(
    clips: &[AudioClipSpan],
    specs: &[CrossfadeOverlapSpec],
    policy: &CrossfadeOverlapPolicy,
) -> Result<CrossfadeBatchReport, CrossfadeSpecError> {
    if policy.min_overlap_samples > policy.max_overlap_samples {
        return Err(CrossfadeSpecError::InvalidParameter(
            "策略最小重叠长度不能大于最大重叠长度".to_string(),
        ));
    }

    let mut clip_map: BTreeMap<u64, AudioClipSpan> = BTreeMap::new();
    let mut conflicts = Vec::new();

    for clip in clips {
        if let Err(err) = clip.validate() {
            if policy.strategy == ConflictResolutionStrategy::RejectOnConflict {
                return Err(err);
            }
            let mut related = BTreeSet::new();
            related.insert(clip.clip_id);
            conflicts.push(CrossfadeConflict {
                kind: CrossfadeConflictKind::InvalidClipSpan,
                spec_id: None,
                track_id: clip.track_id,
                related_clip_ids: related,
                detail: err.to_string(),
            });
            continue;
        }
        if clip_map.contains_key(&clip.clip_id) {
            return Err(CrossfadeSpecError::DuplicateClip(clip.clip_id));
        }
        clip_map.insert(clip.clip_id, clip.clone());
    }

    let mut seen_spec_ids = BTreeSet::new();
    let mut resolved_by_track: BTreeMap<u64, Vec<ResolvedCrossfadeSpec>> = BTreeMap::new();

    for spec in specs {
        if !seen_spec_ids.insert(spec.spec_id) {
            return Err(CrossfadeSpecError::DuplicateSpec(spec.spec_id));
        }

        let outgoing = clip_map.get(&spec.outgoing_clip_id);
        let incoming = clip_map.get(&spec.incoming_clip_id);
        let (Some(out_clip), Some(in_clip)) = (outgoing, incoming) else {
            let mut related = BTreeSet::new();
            related.insert(spec.outgoing_clip_id);
            related.insert(spec.incoming_clip_id);
            let detail = format!("规范 {} 引用的片段不存在", spec.spec_id);
            if policy.strategy == ConflictResolutionStrategy::RejectOnConflict {
                return Err(CrossfadeSpecError::UnresolvedConflict(detail));
            }
            conflicts.push(CrossfadeConflict {
                kind: CrossfadeConflictKind::MissingReferencedClip,
                spec_id: Some(spec.spec_id),
                track_id: spec.track_id,
                related_clip_ids: related,
                detail,
            });
            continue;
        };

        if policy.require_same_track
            && (out_clip.track_id != in_clip.track_id || spec.track_id != out_clip.track_id)
        {
            let mut related = BTreeSet::new();
            related.insert(out_clip.clip_id);
            related.insert(in_clip.clip_id);
            let detail = format!("规范 {} 跨越不同音轨", spec.spec_id);
            if policy.strategy == ConflictResolutionStrategy::RejectOnConflict {
                return Err(CrossfadeSpecError::UnresolvedConflict(detail));
            }
            conflicts.push(CrossfadeConflict {
                kind: CrossfadeConflictKind::CrossTrackMismatch,
                spec_id: Some(spec.spec_id),
                track_id: spec.track_id,
                related_clip_ids: related,
                detail,
            });
            continue;
        }

        match validate_single_spec(out_clip, in_clip, spec, policy) {
            Ok(resolved) => {
                if resolved.spec.overlap_start_sample != spec.overlap_start_sample
                    || resolved.spec.overlap_end_sample != spec.overlap_end_sample
                {
                    let mut related = BTreeSet::new();
                    related.insert(out_clip.clip_id);
                    related.insert(in_clip.clip_id);
                    let kind = if spec.overlap_len_samples()
                        > out_clip.duration_samples().min(in_clip.duration_samples())
                    {
                        CrossfadeConflictKind::ExceedsClipDuration
                    } else if spec.overlap_len_samples() > policy.max_overlap_samples {
                        CrossfadeConflictKind::ExceedsMaximumOverlap
                    } else {
                        CrossfadeConflictKind::ExceedsHandleCapacity
                    };
                    conflicts.push(CrossfadeConflict {
                        kind,
                        spec_id: Some(spec.spec_id),
                        track_id: spec.track_id,
                        related_clip_ids: related,
                        detail: format!(
                            "规范 {} 已自动修正重叠窗口 [{}, {}) -> [{}, {})",
                            spec.spec_id,
                            spec.overlap_start_sample,
                            spec.overlap_end_sample,
                            resolved.spec.overlap_start_sample,
                            resolved.spec.overlap_end_sample
                        ),
                    });
                }
                resolved_by_track
                    .entry(spec.track_id)
                    .or_default()
                    .push(resolved);
            }
            Err(err) => {
                if policy.strategy == ConflictResolutionStrategy::RejectOnConflict {
                    return Err(err);
                }
                let mut related = BTreeSet::new();
                related.insert(out_clip.clip_id);
                related.insert(in_clip.clip_id);
                conflicts.push(CrossfadeConflict {
                    kind: CrossfadeConflictKind::ZeroOrNegativeOverlap,
                    spec_id: Some(spec.spec_id),
                    track_id: spec.track_id,
                    related_clip_ids: related,
                    detail: err.to_string(),
                });
            }
        }
    }

    for items in resolved_by_track.values_mut() {
        resolve_chain_collisions(items, &clip_map, policy, &mut conflicts)?;
    }

    let mut active_count = 0usize;
    let mut clamped_count = 0usize;
    let mut disabled_count = 0usize;

    for items in resolved_by_track.values() {
        for item in items {
            if item.spec.enabled {
                active_count += 1;
            } else {
                disabled_count += 1;
            }
            if matches!(
                item.action,
                CrossfadeResolutionAction::ClampedWindow { .. }
                    | CrossfadeResolutionAction::ShortenedForChain { .. }
            ) {
                clamped_count += 1;
            }
        }
    }

    Ok(CrossfadeBatchReport {
        resolved_by_track,
        conflicts,
        active_count,
        clamped_count,
        disabled_count,
    })
}

#[cfg(test)]
mod tests;
