use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RegionLayerKind {
    Structure,
    Loop,
    Punch,
    Cue,
    TempoHint,
    Lyrics,
    Custom,
}

impl RegionLayerKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Structure => "structure",
            Self::Loop => "loop",
            Self::Punch => "punch",
            Self::Cue => "cue",
            Self::TempoHint => "tempo_hint",
            Self::Lyrics => "lyrics",
            Self::Custom => "custom",
        }
    }

    pub fn display_label(&self) -> &'static str {
        match self {
            Self::Structure => "曲式结构",
            Self::Loop => "循环区间",
            Self::Punch => "穿插录制",
            Self::Cue => "提示点区间",
            Self::TempoHint => "速度提示",
            Self::Lyrics => "歌词区间",
            Self::Custom => "自定义层级",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerRegionPriority {
    Low,
    Normal,
    High,
    Critical,
}

impl MarkerRegionPriority {
    pub fn weight(self) -> u32 {
        match self {
            Self::Low => 10,
            Self::Normal => 50,
            Self::High => 100,
            Self::Critical => 200,
        }
    }

    pub fn from_weight(value: u32) -> Self {
        if value >= 200 {
            Self::Critical
        } else if value >= 100 {
            Self::High
        } else if value >= 50 {
            Self::Normal
        } else {
            Self::Low
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapRelation {
    PartialOverlap,
    Contained,
    IdenticalSpan,
    Touching,
}

impl OverlapRelation {
    pub fn display_label(self) -> &'static str {
        match self {
            Self::PartialOverlap => "部分重叠",
            Self::Contained => "完全包含",
            Self::IdenticalSpan => "区间完全一致",
            Self::Touching => "端点相接",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapResolutionPolicy {
    Reject,
    KeepHigherPriority,
    TrimLowerPriority,
    SplitAroundHigherPriority,
    MergeSameLayer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionMarkerEntry {
    pub id: String,
    pub label: String,
    pub track_id: Option<String>,
    pub layer: RegionLayerKind,
    pub start_tick: u64,
    pub end_tick: u64,
    pub priority: u32,
    pub created_order: u64,
    pub locked: bool,
}

impl RegionMarkerEntry {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        layer: RegionLayerKind,
        start_tick: u64,
        end_tick: u64,
        priority: u32,
        created_order: u64,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            track_id: None,
            layer,
            start_tick,
            end_tick,
            priority,
            created_order,
            locked: false,
        }
    }

    pub fn with_track(mut self, track_id: impl Into<String>) -> Self {
        self.track_id = Some(track_id.into());
        self
    }

    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub fn duration_ticks(&self) -> Result<u64, RegionOverlapError> {
        self.end_tick
            .checked_sub(self.start_tick)
            .ok_or_else(|| RegionOverlapError::InvalidSpan {
                id: self.id.clone(),
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapConfig {
    pub policy: OverlapResolutionPolicy,
    pub allow_touching_boundary: bool,
    pub per_layer_isolation: bool,
    pub per_track_isolation: bool,
    pub min_fragment_ticks: u64,
    pub max_regions: usize,
}

impl Default for OverlapConfig {
    fn default() -> Self {
        Self {
            policy: OverlapResolutionPolicy::SplitAroundHigherPriority,
            allow_touching_boundary: true,
            per_layer_isolation: true,
            per_track_isolation: true,
            min_fragment_ticks: 1,
            max_regions: 4096,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapConflict {
    pub first_id: String,
    pub second_id: String,
    pub relation: OverlapRelation,
    pub overlap_start_tick: u64,
    pub overlap_end_tick: u64,
    pub overlap_ticks: u64,
    pub scope_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRegionSegment {
    pub source_id: String,
    pub label: String,
    pub layer: RegionLayerKind,
    pub track_id: Option<String>,
    pub start_tick: u64,
    pub end_tick: u64,
    pub priority: u32,
    pub modified: bool,
    pub merged_from: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedRegionRecord {
    pub source_id: String,
    pub reason: String,
    pub replaced_by_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapAuditReport {
    pub conflicts: Vec<OverlapConflict>,
    pub resolved: Vec<ResolvedRegionSegment>,
    pub dropped: Vec<DroppedRegionRecord>,
    pub scope_counts: BTreeMap<String, usize>,
    pub layer_counts: BTreeMap<String, usize>,
    pub total_overlap_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegionOverlapError {
    EmptyRegionId,
    DuplicateRegionId(String),
    EmptyRegionLabel(String),
    InvalidSpan {
        id: String,
        start_tick: u64,
        end_tick: u64,
    },
    TooManyRegions {
        count: usize,
        max: usize,
    },
    InvalidMaxRegions {
        max_regions: usize,
    },
    InvalidMinFragmentTicks {
        min_fragment_ticks: u64,
    },
    LockedRegionConflict {
        locked_id: String,
        other_id: String,
    },
    ForbiddenOverlap {
        first_id: String,
        second_id: String,
        overlap_ticks: u64,
    },
    ArithmeticOverflow(String),
}

impl fmt::Display for RegionOverlapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyRegionId => write!(f, "区间标记编号不能为空"),
            Self::DuplicateRegionId(id) => write!(f, "区间标记编号重复：{id}"),
            Self::EmptyRegionLabel(id) => write!(f, "区间标记 {id} 的名称不能为空"),
            Self::InvalidSpan {
                id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "区间标记 {id} 的时间范围无效：起始刻点 {start_tick} 必须小于结束刻点 {end_tick}"
            ),
            Self::TooManyRegions { count, max } => {
                write!(f, "区间标记数量 {count} 超过上限 {max}")
            }
            Self::InvalidMaxRegions { max_regions } => {
                write!(f, "最大区间标记数量配置无效：{max_regions}，必须大于 0")
            }
            Self::InvalidMinFragmentTicks { min_fragment_ticks } => {
                write!(
                    f,
                    "最小保留片段刻点长度配置无效：{min_fragment_ticks}，必须大于 0"
                )
            }
            Self::LockedRegionConflict {
                locked_id,
                other_id,
            } => write!(
                f,
                "已锁定区间标记 {locked_id} 与 {other_id} 存在重叠冲突，禁止自动改写"
            ),
            Self::ForbiddenOverlap {
                first_id,
                second_id,
                overlap_ticks,
            } => write!(
                f,
                "拒绝重叠策略下检测到区间标记 {first_id} 与 {second_id} 存在 {overlap_ticks} 刻点重叠"
            ),
            Self::ArithmeticOverflow(ctx) => write!(f, "时间轴刻点计算发生溢出：{ctx}"),
        }
    }
}

impl Error for RegionOverlapError {}

pub fn validate_config(config: &OverlapConfig) -> Result<(), RegionOverlapError> {
    if config.max_regions == 0 {
        return Err(RegionOverlapError::InvalidMaxRegions {
            max_regions: config.max_regions,
        });
    }
    if config.min_fragment_ticks == 0 {
        return Err(RegionOverlapError::InvalidMinFragmentTicks {
            min_fragment_ticks: config.min_fragment_ticks,
        });
    }
    Ok(())
}

pub fn validate_regions(
    regions: &[RegionMarkerEntry],
    config: &OverlapConfig,
) -> Result<(), RegionOverlapError> {
    validate_config(config)?;
    if regions.len() > config.max_regions {
        return Err(RegionOverlapError::TooManyRegions {
            count: regions.len(),
            max: config.max_regions,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for entry in regions {
        if entry.id.trim().is_empty() {
            return Err(RegionOverlapError::EmptyRegionId);
        }
        if !seen_ids.insert(entry.id.clone()) {
            return Err(RegionOverlapError::DuplicateRegionId(entry.id.clone()));
        }
        if entry.label.trim().is_empty() {
            return Err(RegionOverlapError::EmptyRegionLabel(entry.id.clone()));
        }
        if entry.start_tick >= entry.end_tick {
            return Err(RegionOverlapError::InvalidSpan {
                id: entry.id.clone(),
                start_tick: entry.start_tick,
                end_tick: entry.end_tick,
            });
        }
    }
    Ok(())
}

pub fn compute_scope_key(entry: &RegionMarkerEntry, config: &OverlapConfig) -> String {
    let track_part = if config.per_track_isolation {
        match entry.track_id.as_deref() {
            Some(tid) if !tid.trim().is_empty() => format!("track:{tid}"),
            _ => "track:global".to_string(),
        }
    } else {
        "track:all".to_string()
    };
    let layer_part = if config.per_layer_isolation {
        format!("layer:{}", entry.layer.as_str())
    } else {
        "layer:all".to_string()
    };
    format!("{track_part}|{layer_part}")
}

pub fn classify_overlap(
    a_start: u64,
    a_end: u64,
    b_start: u64,
    b_end: u64,
    allow_touching: bool,
) -> Option<(OverlapRelation, u64, u64)> {
    let overlap_start = a_start.max(b_start);
    let overlap_end = a_end.min(b_end);
    if overlap_start < overlap_end {
        let relation = if a_start == b_start && a_end == b_end {
            OverlapRelation::IdenticalSpan
        } else if (a_start <= b_start && b_end <= a_end) || (b_start <= a_start && a_end <= b_end) {
            OverlapRelation::Contained
        } else {
            OverlapRelation::PartialOverlap
        };
        Some((relation, overlap_start, overlap_end))
    } else if overlap_start == overlap_end && !allow_touching {
        Some((OverlapRelation::Touching, overlap_start, overlap_end))
    } else {
        None
    }
}

pub fn is_higher_priority(a: &RegionMarkerEntry, b: &RegionMarkerEntry) -> bool {
    if a.locked != b.locked {
        return a.locked;
    }
    if a.priority != b.priority {
        return a.priority > b.priority;
    }
    if a.created_order != b.created_order {
        return a.created_order > b.created_order;
    }
    a.id < b.id
}

pub fn detect_overlaps(
    regions: &[RegionMarkerEntry],
    config: &OverlapConfig,
) -> Result<Vec<OverlapConflict>, RegionOverlapError> {
    validate_regions(regions, config)?;
    let mut scoped: BTreeMap<String, Vec<&RegionMarkerEntry>> = BTreeMap::new();
    for entry in regions {
        let key = compute_scope_key(entry, config);
        scoped.entry(key).or_default().push(entry);
    }

    let mut conflicts = Vec::new();
    for (scope_key, mut group) in scoped {
        group.sort_by(|a, b| {
            a.start_tick
                .cmp(&b.start_tick)
                .then_with(|| a.end_tick.cmp(&b.end_tick))
                .then_with(|| a.id.cmp(&b.id))
        });

        for i in 0..group.len() {
            let first = group[i];
            for second in group.iter().skip(i + 1) {
                if second.start_tick > first.end_tick {
                    break;
                }
                if second.start_tick == first.end_tick && config.allow_touching_boundary {
                    break;
                }
                if let Some((relation, ov_start, ov_end)) = classify_overlap(
                    first.start_tick,
                    first.end_tick,
                    second.start_tick,
                    second.end_tick,
                    config.allow_touching_boundary,
                ) {
                    let overlap_ticks = ov_end.checked_sub(ov_start).ok_or_else(|| {
                        RegionOverlapError::ArithmeticOverflow("计算重叠刻点长度".to_string())
                    })?;
                    conflicts.push(OverlapConflict {
                        first_id: first.id.clone(),
                        second_id: second.id.clone(),
                        relation,
                        overlap_start_tick: ov_start,
                        overlap_end_tick: ov_end,
                        overlap_ticks,
                        scope_key: scope_key.clone(),
                    });
                }
            }
        }
    }

    conflicts.sort_by(|a, b| {
        a.scope_key
            .cmp(&b.scope_key)
            .then_with(|| a.overlap_start_tick.cmp(&b.overlap_start_tick))
            .then_with(|| a.first_id.cmp(&b.first_id))
            .then_with(|| a.second_id.cmp(&b.second_id))
    });

    Ok(conflicts)
}

#[derive(Debug, Clone)]
struct WorkingSegment {
    source_id: String,
    label: String,
    layer: RegionLayerKind,
    track_id: Option<String>,
    start_tick: u64,
    end_tick: u64,
    priority: u32,
    created_order: u64,
    locked: bool,
    modified: bool,
    merged_from: Vec<String>,
}

impl WorkingSegment {
    fn from_entry(entry: &RegionMarkerEntry) -> Self {
        Self {
            source_id: entry.id.clone(),
            label: entry.label.clone(),
            layer: entry.layer,
            track_id: entry.track_id.clone(),
            start_tick: entry.start_tick,
            end_tick: entry.end_tick,
            priority: entry.priority,
            created_order: entry.created_order,
            locked: entry.locked,
            modified: false,
            merged_from: vec![entry.id.clone()],
        }
    }

    fn into_resolved(self) -> ResolvedRegionSegment {
        ResolvedRegionSegment {
            source_id: self.source_id,
            label: self.label,
            layer: self.layer,
            track_id: self.track_id,
            start_tick: self.start_tick,
            end_tick: self.end_tick,
            priority: self.priority,
            modified: self.modified,
            merged_from: self.merged_from,
        }
    }
}

fn winner_cmp(a: &WorkingSegment, b: &WorkingSegment) -> std::cmp::Ordering {
    b.locked
        .cmp(&a.locked)
        .then_with(|| b.priority.cmp(&a.priority))
        .then_with(|| b.created_order.cmp(&a.created_order))
        .then_with(|| a.source_id.cmp(&b.source_id))
}

fn subtract_interval(
    base_start: u64,
    base_end: u64,
    cut_start: u64,
    cut_end: u64,
    split_allowed: bool,
) -> Vec<(u64, u64)> {
    if cut_end <= base_start || cut_start >= base_end {
        return vec![(base_start, base_end)];
    }
    let mut out = Vec::new();
    let has_left = base_start < cut_start;
    let has_right = cut_end < base_end;
    if has_left && has_right {
        if split_allowed {
            out.push((base_start, cut_start));
            out.push((cut_end, base_end));
        } else {
            let left_len = cut_start.saturating_sub(base_start);
            let right_len = base_end.saturating_sub(cut_end);
            if left_len >= right_len {
                out.push((base_start, cut_start));
            } else {
                out.push((cut_end, base_end));
            }
        }
    } else if has_left {
        out.push((base_start, cut_start));
    } else if has_right {
        out.push((cut_end, base_end));
    }
    out
}

pub fn resolve_overlaps(
    regions: &[RegionMarkerEntry],
    config: &OverlapConfig,
) -> Result<OverlapAuditReport, RegionOverlapError> {
    let conflicts = detect_overlaps(regions, config)?;
    let mut total_overlap_ticks = 0u64;
    for conflict in &conflicts {
        total_overlap_ticks = total_overlap_ticks
            .checked_add(conflict.overlap_ticks)
            .ok_or_else(|| RegionOverlapError::ArithmeticOverflow("累加总重叠刻点".to_string()))?;
    }

    let mut scope_counts = BTreeMap::new();
    let mut layer_counts = BTreeMap::new();
    let mut scoped: BTreeMap<String, Vec<&RegionMarkerEntry>> = BTreeMap::new();
    for entry in regions {
        let key = compute_scope_key(entry, config);
        *scope_counts.entry(key.clone()).or_insert(0) += 1;
        *layer_counts
            .entry(entry.layer.as_str().to_string())
            .or_insert(0) += 1;
        scoped.entry(key).or_default().push(entry);
    }

    if config.policy == OverlapResolutionPolicy::Reject
        && let Some(first_conflict) = conflicts.first()
    {
        return Err(RegionOverlapError::ForbiddenOverlap {
            first_id: first_conflict.first_id.clone(),
            second_id: first_conflict.second_id.clone(),
            overlap_ticks: first_conflict.overlap_ticks,
        });
    }

    let mut resolved = Vec::new();
    let mut dropped = Vec::new();

    for (_scope_key, group) in scoped {
        for i in 0..group.len() {
            for j in (i + 1)..group.len() {
                if group[i].locked
                    && group[j].locked
                    && classify_overlap(
                        group[i].start_tick,
                        group[i].end_tick,
                        group[j].start_tick,
                        group[j].end_tick,
                        config.allow_touching_boundary,
                    )
                    .is_some()
                {
                    return Err(RegionOverlapError::LockedRegionConflict {
                        locked_id: group[i].id.clone(),
                        other_id: group[j].id.clone(),
                    });
                }
            }
        }

        match config.policy {
            OverlapResolutionPolicy::Reject => {
                for entry in group {
                    resolved.push(WorkingSegment::from_entry(entry).into_resolved());
                }
            }
            OverlapResolutionPolicy::KeepHigherPriority => {
                let mut ordered: Vec<WorkingSegment> =
                    group.into_iter().map(WorkingSegment::from_entry).collect();
                ordered.sort_by(winner_cmp);
                let mut accepted: Vec<WorkingSegment> = Vec::new();
                for candidate in ordered {
                    let blocker = accepted.iter().find(|existing| {
                        classify_overlap(
                            existing.start_tick,
                            existing.end_tick,
                            candidate.start_tick,
                            candidate.end_tick,
                            config.allow_touching_boundary,
                        )
                        .is_some()
                    });
                    if let Some(win) = blocker {
                        dropped.push(DroppedRegionRecord {
                            source_id: candidate.source_id,
                            reason: "与更高优先级区间重叠，按保留高优先级策略丢弃".to_string(),
                            replaced_by_id: Some(win.source_id.clone()),
                        });
                    } else {
                        accepted.push(candidate);
                    }
                }
                for item in accepted {
                    resolved.push(item.into_resolved());
                }
            }
            OverlapResolutionPolicy::TrimLowerPriority
            | OverlapResolutionPolicy::SplitAroundHigherPriority => {
                let split_allowed =
                    config.policy == OverlapResolutionPolicy::SplitAroundHigherPriority;
                let mut ordered: Vec<WorkingSegment> =
                    group.into_iter().map(WorkingSegment::from_entry).collect();
                ordered.sort_by(winner_cmp);
                let mut accepted: Vec<WorkingSegment> = Vec::new();

                for candidate in ordered {
                    let mut pieces = vec![(candidate.start_tick, candidate.end_tick)];
                    let mut first_blocker: Option<String> = None;

                    for existing in &accepted {
                        let mut next_pieces = Vec::new();
                        for (ps, pe) in pieces {
                            if classify_overlap(
                                ps,
                                pe,
                                existing.start_tick,
                                existing.end_tick,
                                config.allow_touching_boundary,
                            )
                            .is_some()
                            {
                                if first_blocker.is_none() {
                                    first_blocker = Some(existing.source_id.clone());
                                }
                                let remain = subtract_interval(
                                    ps,
                                    pe,
                                    existing.start_tick,
                                    existing.end_tick,
                                    split_allowed,
                                );
                                next_pieces.extend(remain);
                            } else {
                                next_pieces.push((ps, pe));
                            }
                        }
                        pieces = next_pieces;
                    }

                    let mut kept_any = false;
                    for (ps, pe) in pieces {
                        let len = pe.saturating_sub(ps);
                        if len >= config.min_fragment_ticks {
                            let modified = ps != candidate.start_tick || pe != candidate.end_tick;
                            let mut seg = candidate.clone();
                            seg.start_tick = ps;
                            seg.end_tick = pe;
                            seg.modified = modified;
                            accepted.push(seg);
                            kept_any = true;
                        }
                    }

                    if !kept_any {
                        dropped.push(DroppedRegionRecord {
                            source_id: candidate.source_id,
                            reason: "裁切后无满足最小长度要求的剩余片段".to_string(),
                            replaced_by_id: first_blocker,
                        });
                    }
                }

                for item in accepted {
                    resolved.push(item.into_resolved());
                }
            }
            OverlapResolutionPolicy::MergeSameLayer => {
                let mut ordered: Vec<WorkingSegment> =
                    group.into_iter().map(WorkingSegment::from_entry).collect();
                ordered.sort_by(|a, b| {
                    a.layer
                        .cmp(&b.layer)
                        .then_with(|| a.start_tick.cmp(&b.start_tick))
                        .then_with(|| a.end_tick.cmp(&b.end_tick))
                        .then_with(|| a.source_id.cmp(&b.source_id))
                });
                let mut merged: Vec<WorkingSegment> = Vec::new();
                for candidate in ordered {
                    let can_merge = merged.last().is_some_and(|prev| {
                        prev.layer == candidate.layer
                            && (candidate.start_tick < prev.end_tick
                                || (!config.allow_touching_boundary
                                    && candidate.start_tick == prev.end_tick))
                    });
                    if can_merge && let Some(prev) = merged.last_mut() {
                        let winner_is_candidate = winner_cmp(&candidate, prev).is_lt();
                        prev.end_tick = prev.end_tick.max(candidate.end_tick);
                        prev.modified = true;
                        let loser_id = if winner_is_candidate {
                            let old_id = prev.source_id.clone();
                            prev.source_id = candidate.source_id.clone();
                            prev.label = candidate.label.clone();
                            prev.priority = candidate.priority;
                            prev.created_order = candidate.created_order;
                            prev.locked = prev.locked || candidate.locked;
                            old_id
                        } else {
                            candidate.source_id.clone()
                        };
                        prev.merged_from.push(candidate.source_id);
                        prev.merged_from.sort();
                        prev.merged_from.dedup();
                        dropped.push(DroppedRegionRecord {
                            source_id: loser_id,
                            reason: "按同层合并策略并入目标区间".to_string(),
                            replaced_by_id: Some(prev.source_id.clone()),
                        });
                    } else {
                        merged.push(candidate);
                    }
                }
                for item in merged {
                    resolved.push(item.into_resolved());
                }
            }
        }
    }

    resolved.sort_by(|a, b| {
        a.start_tick
            .cmp(&b.start_tick)
            .then_with(|| a.end_tick.cmp(&b.end_tick))
            .then_with(|| a.source_id.cmp(&b.source_id))
    });
    dropped.sort_by(|a, b| a.source_id.cmp(&b.source_id));

    Ok(OverlapAuditReport {
        conflicts,
        resolved,
        dropped,
        scope_counts,
        layer_counts,
        total_overlap_ticks,
    })
}

#[cfg(test)]
mod tests;
