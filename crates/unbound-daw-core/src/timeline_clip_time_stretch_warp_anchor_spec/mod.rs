use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WarpAnchorId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WarpAnchorRole {
    StartBoundary,
    Interior,
    EndBoundary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarpAnchor {
    pub id: WarpAnchorId,
    pub role: WarpAnchorRole,
    pub source_sample: u64,
    pub timeline_tick: u64,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarpStretchPolicy {
    pub min_ratio_bps: u32,
    pub max_ratio_bps: u32,
    pub min_source_gap_samples: u64,
    pub min_timeline_gap_ticks: u64,
    pub require_boundary_anchors_locked: bool,
    pub sample_rate_hz: u32,
    pub ticks_per_second: u32,
}

impl WarpStretchPolicy {
    pub fn default_policy() -> Self {
        Self {
            min_ratio_bps: 2_500,
            max_ratio_bps: 40_000,
            min_source_gap_samples: 1,
            min_timeline_gap_ticks: 1,
            require_boundary_anchors_locked: true,
            sample_rate_hz: 48_000,
            ticks_per_second: 48_000,
        }
    }

    pub fn new(
        min_ratio_bps: u32,
        max_ratio_bps: u32,
        min_source_gap_samples: u64,
        min_timeline_gap_ticks: u64,
        require_boundary_anchors_locked: bool,
        sample_rate_hz: u32,
        ticks_per_second: u32,
    ) -> Result<Self, WarpAnchorError> {
        let policy = Self {
            min_ratio_bps,
            max_ratio_bps,
            min_source_gap_samples,
            min_timeline_gap_ticks,
            require_boundary_anchors_locked,
            sample_rate_hz,
            ticks_per_second,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), WarpAnchorError> {
        if self.min_ratio_bps == 0 {
            return Err(WarpAnchorError::InvalidPolicy {
                reason: "最小局部拉伸倍率必须大于 0".to_string(),
            });
        }
        if self.max_ratio_bps < self.min_ratio_bps {
            return Err(WarpAnchorError::InvalidPolicy {
                reason: "最大局部拉伸倍率不能小于最小局部拉伸倍率".to_string(),
            });
        }
        if self.min_source_gap_samples == 0 {
            return Err(WarpAnchorError::InvalidPolicy {
                reason: "相邻锚点最小源采样间隔必须大于 0".to_string(),
            });
        }
        if self.min_timeline_gap_ticks == 0 {
            return Err(WarpAnchorError::InvalidPolicy {
                reason: "相邻锚点最小时间线刻间隔必须大于 0".to_string(),
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(WarpAnchorError::InvalidPolicy {
                reason: "采样率必须大于 0".to_string(),
            });
        }
        if self.ticks_per_second == 0 {
            return Err(WarpAnchorError::InvalidPolicy {
                reason: "每秒时间线刻数必须大于 0".to_string(),
            });
        }
        Ok(())
    }

    pub fn compute_ratio_bps(
        &self,
        source_gap_samples: u64,
        timeline_gap_ticks: u64,
        left_id: WarpAnchorId,
        right_id: WarpAnchorId,
    ) -> Result<u32, WarpAnchorError> {
        if source_gap_samples == 0 {
            return Err(WarpAnchorError::SourceGapTooSmall {
                left_id,
                right_id,
                gap: 0,
                min_gap: self.min_source_gap_samples,
            });
        }
        let numerator = (timeline_gap_ticks as u128)
            .checked_mul(self.sample_rate_hz as u128)
            .and_then(|v| v.checked_mul(10_000))
            .ok_or(WarpAnchorError::RatioOverflow { left_id, right_id })?;
        let denominator = (source_gap_samples as u128)
            .checked_mul(self.ticks_per_second as u128)
            .ok_or(WarpAnchorError::RatioOverflow { left_id, right_id })?;
        let raw = numerator
            .checked_div(denominator)
            .ok_or(WarpAnchorError::RatioOverflow { left_id, right_id })?;
        if raw > u32::MAX as u128 {
            return Err(WarpAnchorError::RatioOverflow { left_id, right_id });
        }
        Ok(raw as u32)
    }

    fn min_timeline_gap_for_source(&self, source_gap_samples: u64) -> Option<u64> {
        let num = (self.min_ratio_bps as u128)
            .checked_mul(source_gap_samples as u128)?
            .checked_mul(self.ticks_per_second as u128)?;
        let den = (self.sample_rate_hz as u128).checked_mul(10_000)?;
        let ratio_gap = num.checked_add(den.checked_sub(1)?)?.checked_div(den)?;
        let ratio_gap_u64 = u64::try_from(ratio_gap).ok()?;
        Some(ratio_gap_u64.max(self.min_timeline_gap_ticks))
    }

    fn max_timeline_gap_for_source(&self, source_gap_samples: u64) -> Option<u64> {
        let num = (self.max_ratio_bps as u128)
            .checked_mul(source_gap_samples as u128)?
            .checked_mul(self.ticks_per_second as u128)?;
        let den = (self.sample_rate_hz as u128).checked_mul(10_000)?;
        let ratio_gap = num.checked_div(den)?;
        u64::try_from(ratio_gap).ok()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarpSegmentReport {
    pub left_id: WarpAnchorId,
    pub right_id: WarpAnchorId,
    pub source_gap_samples: u64,
    pub timeline_gap_ticks: u64,
    pub ratio_bps: u32,
    pub within_bounds: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WarpAnchorError {
    InvalidPolicy {
        reason: String,
    },
    EmptyAnchors,
    TooFewAnchors {
        count: usize,
    },
    DuplicateAnchorId {
        id: WarpAnchorId,
    },
    MissingStartBoundary,
    MissingEndBoundary,
    BoundaryRoleMisplaced {
        id: WarpAnchorId,
        role: WarpAnchorRole,
        index: usize,
    },
    BoundaryNotLocked {
        id: WarpAnchorId,
        role: WarpAnchorRole,
    },
    NonMonotonicSource {
        prev_id: WarpAnchorId,
        next_id: WarpAnchorId,
        prev_sample: u64,
        next_sample: u64,
    },
    NonMonotonicTimeline {
        prev_id: WarpAnchorId,
        next_id: WarpAnchorId,
        prev_tick: u64,
        next_tick: u64,
    },
    SourceGapTooSmall {
        left_id: WarpAnchorId,
        right_id: WarpAnchorId,
        gap: u64,
        min_gap: u64,
    },
    TimelineGapTooSmall {
        left_id: WarpAnchorId,
        right_id: WarpAnchorId,
        gap: u64,
        min_gap: u64,
    },
    RatioBelowMinimum {
        left_id: WarpAnchorId,
        right_id: WarpAnchorId,
        ratio_bps: u32,
        min_ratio_bps: u32,
    },
    RatioAboveMaximum {
        left_id: WarpAnchorId,
        right_id: WarpAnchorId,
        ratio_bps: u32,
        max_ratio_bps: u32,
    },
    AnchorNotFound {
        id: WarpAnchorId,
    },
    LockedAnchorImmutable {
        id: WarpAnchorId,
    },
    BoundaryAnchorImmutable {
        id: WarpAnchorId,
        role: WarpAnchorRole,
    },
    RatioOverflow {
        left_id: WarpAnchorId,
        right_id: WarpAnchorId,
    },
    NoFeasibleRange {
        id: WarpAnchorId,
    },
    SourceOutOfRange {
        source_sample: u64,
        start_sample: u64,
        end_sample: u64,
    },
    TimelineOutOfRange {
        timeline_tick: u64,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidInteriorRole {
        id: WarpAnchorId,
        role: WarpAnchorRole,
    },
}

impl fmt::Display for WarpAnchorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy { reason } => write!(f, "弯曲拉伸策略无效：{reason}"),
            Self::EmptyAnchors => write!(f, "弯曲锚点列表不能为空"),
            Self::TooFewAnchors { count } => {
                write!(f, "弯曲锚点数量不足：至少需要 2 个锚点，当前为 {count} 个")
            }
            Self::DuplicateAnchorId { id } => write!(f, "检测到重复的弯曲锚点标识：{}", id.0),
            Self::MissingStartBoundary => write!(f, "缺少起始边界弯曲锚点"),
            Self::MissingEndBoundary => write!(f, "缺少结束边界弯曲锚点"),
            Self::BoundaryRoleMisplaced { id, role, index } => {
                write!(
                    f,
                    "边界锚点位置错误：锚点 {} 的角色 {:?} 不应位于索引 {index}",
                    id.0, role
                )
            }
            Self::BoundaryNotLocked { id, role } => {
                write!(
                    f,
                    "边界锚点必须锁定：锚点 {}（{:?}）未处于锁定状态",
                    id.0, role
                )
            }
            Self::NonMonotonicSource {
                prev_id,
                next_id,
                prev_sample,
                next_sample,
            } => write!(
                f,
                "源音频采样位置未严格单调递增：锚点 {}（{prev_sample}）到锚点 {}（{next_sample}）",
                prev_id.0, next_id.0
            ),
            Self::NonMonotonicTimeline {
                prev_id,
                next_id,
                prev_tick,
                next_tick,
            } => write!(
                f,
                "时间线位置未严格单调递增：锚点 {}（{prev_tick}）到锚点 {}（{next_tick}）",
                prev_id.0, next_id.0
            ),
            Self::SourceGapTooSmall {
                left_id,
                right_id,
                gap,
                min_gap,
            } => write!(
                f,
                "相邻锚点源采样间隔过小：{} 到 {} 为 {gap}，最小要求 {min_gap}",
                left_id.0, right_id.0
            ),
            Self::TimelineGapTooSmall {
                left_id,
                right_id,
                gap,
                min_gap,
            } => write!(
                f,
                "相邻锚点时间线刻间隔过小：{} 到 {} 为 {gap}，最小要求 {min_gap}",
                left_id.0, right_id.0
            ),
            Self::RatioBelowMinimum {
                left_id,
                right_id,
                ratio_bps,
                min_ratio_bps,
            } => write!(
                f,
                "局部拉伸倍率低于下限：{} 到 {} 为 {ratio_bps} bps，最小允许 {min_ratio_bps} bps",
                left_id.0, right_id.0
            ),
            Self::RatioAboveMaximum {
                left_id,
                right_id,
                ratio_bps,
                max_ratio_bps,
            } => write!(
                f,
                "局部拉伸倍率超过上限：{} 到 {} 为 {ratio_bps} bps，最大允许 {max_ratio_bps} bps",
                left_id.0, right_id.0
            ),
            Self::AnchorNotFound { id } => write!(f, "未找到弯曲锚点：{}", id.0),
            Self::LockedAnchorImmutable { id } => write!(f, "弯曲锚点 {} 已锁定，禁止修改", id.0),
            Self::BoundaryAnchorImmutable { id, role } => {
                write!(
                    f,
                    "边界锚点 {}（{:?}）受边界锁定策略保护，禁止操作",
                    id.0, role
                )
            }
            Self::RatioOverflow { left_id, right_id } => {
                write!(
                    f,
                    "计算局部拉伸倍率时发生数值溢出：{} 到 {}",
                    left_id.0, right_id.0
                )
            }
            Self::NoFeasibleRange { id } => {
                write!(f, "锚点 {} 在当前策略下不存在合法的时间线移动区间", id.0)
            }
            Self::SourceOutOfRange {
                source_sample,
                start_sample,
                end_sample,
            } => write!(
                f,
                "源采样位置 {source_sample} 超出片段范围 [{start_sample}, {end_sample}]"
            ),
            Self::TimelineOutOfRange {
                timeline_tick,
                start_tick,
                end_tick,
            } => write!(
                f,
                "时间线刻 {timeline_tick} 超出片段范围 [{start_tick}, {end_tick}]"
            ),
            Self::InvalidInteriorRole { id, role } => {
                write!(
                    f,
                    "内部锚点操作仅允许 Interior 角色：锚点 {} 当前为 {:?}",
                    id.0, role
                )
            }
        }
    }
}

impl std::error::Error for WarpAnchorError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WarpAnchorMap {
    clip_id: ClipId,
    policy: WarpStretchPolicy,
    anchors: BTreeMap<WarpAnchorId, WarpAnchor>,
    order: Vec<WarpAnchorId>,
}

impl WarpAnchorMap {
    pub fn new(
        clip_id: ClipId,
        policy: WarpStretchPolicy,
        ordered_anchors: Vec<WarpAnchor>,
    ) -> Result<Self, WarpAnchorError> {
        policy.validate()?;
        if ordered_anchors.is_empty() {
            return Err(WarpAnchorError::EmptyAnchors);
        }
        if ordered_anchors.len() < 2 {
            return Err(WarpAnchorError::TooFewAnchors {
                count: ordered_anchors.len(),
            });
        }
        let mut anchors = BTreeMap::new();
        let mut order = Vec::with_capacity(ordered_anchors.len());
        for anchor in ordered_anchors {
            if anchors.contains_key(&anchor.id) {
                return Err(WarpAnchorError::DuplicateAnchorId { id: anchor.id });
            }
            order.push(anchor.id);
            anchors.insert(anchor.id, anchor);
        }
        let map = Self {
            clip_id,
            policy,
            anchors,
            order,
        };
        map.validate()?;
        Ok(map)
    }

    pub fn clip_id(&self) -> ClipId {
        self.clip_id
    }

    pub fn policy(&self) -> WarpStretchPolicy {
        self.policy
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn get(&self, id: WarpAnchorId) -> Option<&WarpAnchor> {
        self.anchors.get(&id)
    }

    pub fn ordered_ids(&self) -> &[WarpAnchorId] {
        &self.order
    }

    pub fn anchor_ids_by_role(&self, role: WarpAnchorRole) -> BTreeSet<WarpAnchorId> {
        let mut result = BTreeSet::new();
        for (id, anchor) in &self.anchors {
            if anchor.role == role {
                result.insert(*id);
            }
        }
        result
    }

    pub fn validate(&self) -> Result<Vec<WarpSegmentReport>, WarpAnchorError> {
        self.policy.validate()?;
        let count = self.order.len();
        if count == 0 {
            return Err(WarpAnchorError::EmptyAnchors);
        }
        if count < 2 {
            return Err(WarpAnchorError::TooFewAnchors { count });
        }
        if self.anchors.len() != count {
            return Err(WarpAnchorError::InvalidPolicy {
                reason: "锚点索引与顺序表长度不一致".to_string(),
            });
        }

        let last_idx = count - 1;
        let first_id = self.order[0];
        let last_id = self.order[last_idx];
        let first = self
            .anchors
            .get(&first_id)
            .ok_or(WarpAnchorError::AnchorNotFound { id: first_id })?;
        let last = self
            .anchors
            .get(&last_id)
            .ok_or(WarpAnchorError::AnchorNotFound { id: last_id })?;

        if first.role != WarpAnchorRole::StartBoundary {
            return Err(WarpAnchorError::MissingStartBoundary);
        }
        if last.role != WarpAnchorRole::EndBoundary {
            return Err(WarpAnchorError::MissingEndBoundary);
        }
        if self.policy.require_boundary_anchors_locked && !first.locked {
            return Err(WarpAnchorError::BoundaryNotLocked {
                id: first.id,
                role: first.role,
            });
        }
        if self.policy.require_boundary_anchors_locked && !last.locked {
            return Err(WarpAnchorError::BoundaryNotLocked {
                id: last.id,
                role: last.role,
            });
        }

        let mut seen = BTreeSet::new();
        for (idx, id) in self.order.iter().enumerate() {
            if !seen.insert(*id) {
                return Err(WarpAnchorError::DuplicateAnchorId { id: *id });
            }
            let anchor = self
                .anchors
                .get(id)
                .ok_or(WarpAnchorError::AnchorNotFound { id: *id })?;
            match (idx, anchor.role) {
                (0, WarpAnchorRole::StartBoundary) => {}
                (i, WarpAnchorRole::EndBoundary) if i == last_idx => {}
                (i, WarpAnchorRole::Interior) if i > 0 && i < last_idx => {}
                _ => {
                    return Err(WarpAnchorError::BoundaryRoleMisplaced {
                        id: anchor.id,
                        role: anchor.role,
                        index: idx,
                    });
                }
            }
        }

        let mut gaps = Vec::with_capacity(count - 1);
        for pair in self.order.windows(2) {
            let left_id = pair[0];
            let right_id = pair[1];
            let left = self
                .anchors
                .get(&left_id)
                .ok_or(WarpAnchorError::AnchorNotFound { id: left_id })?;
            let right = self
                .anchors
                .get(&right_id)
                .ok_or(WarpAnchorError::AnchorNotFound { id: right_id })?;

            if right.source_sample <= left.source_sample {
                return Err(WarpAnchorError::NonMonotonicSource {
                    prev_id: left_id,
                    next_id: right_id,
                    prev_sample: left.source_sample,
                    next_sample: right.source_sample,
                });
            }
            if right.timeline_tick <= left.timeline_tick {
                return Err(WarpAnchorError::NonMonotonicTimeline {
                    prev_id: left_id,
                    next_id: right_id,
                    prev_tick: left.timeline_tick,
                    next_tick: right.timeline_tick,
                });
            }

            let source_gap_samples = right.source_sample - left.source_sample;
            if source_gap_samples < self.policy.min_source_gap_samples {
                return Err(WarpAnchorError::SourceGapTooSmall {
                    left_id,
                    right_id,
                    gap: source_gap_samples,
                    min_gap: self.policy.min_source_gap_samples,
                });
            }
            let timeline_gap_ticks = right.timeline_tick - left.timeline_tick;
            if timeline_gap_ticks < self.policy.min_timeline_gap_ticks {
                return Err(WarpAnchorError::TimelineGapTooSmall {
                    left_id,
                    right_id,
                    gap: timeline_gap_ticks,
                    min_gap: self.policy.min_timeline_gap_ticks,
                });
            }
            gaps.push((left_id, right_id, source_gap_samples, timeline_gap_ticks));
        }

        let mut reports = Vec::with_capacity(gaps.len());
        for (left_id, right_id, source_gap_samples, timeline_gap_ticks) in gaps {
            let ratio_bps = self.policy.compute_ratio_bps(
                source_gap_samples,
                timeline_gap_ticks,
                left_id,
                right_id,
            )?;
            if ratio_bps < self.policy.min_ratio_bps {
                return Err(WarpAnchorError::RatioBelowMinimum {
                    left_id,
                    right_id,
                    ratio_bps,
                    min_ratio_bps: self.policy.min_ratio_bps,
                });
            }
            if ratio_bps > self.policy.max_ratio_bps {
                return Err(WarpAnchorError::RatioAboveMaximum {
                    left_id,
                    right_id,
                    ratio_bps,
                    max_ratio_bps: self.policy.max_ratio_bps,
                });
            }

            reports.push(WarpSegmentReport {
                left_id,
                right_id,
                source_gap_samples,
                timeline_gap_ticks,
                ratio_bps,
                within_bounds: true,
            });
        }

        Ok(reports)
    }

    pub fn set_anchor_lock(
        &mut self,
        id: WarpAnchorId,
        locked: bool,
    ) -> Result<(), WarpAnchorError> {
        let anchor = self
            .anchors
            .get_mut(&id)
            .ok_or(WarpAnchorError::AnchorNotFound { id })?;
        if !locked
            && self.policy.require_boundary_anchors_locked
            && anchor.role != WarpAnchorRole::Interior
        {
            return Err(WarpAnchorError::BoundaryAnchorImmutable {
                id,
                role: anchor.role,
            });
        }
        anchor.locked = locked;
        Ok(())
    }

    pub fn move_anchor_timeline(
        &mut self,
        id: WarpAnchorId,
        new_timeline_tick: u64,
    ) -> Result<Vec<WarpSegmentReport>, WarpAnchorError> {
        let prev = {
            let anchor = self
                .anchors
                .get(&id)
                .ok_or(WarpAnchorError::AnchorNotFound { id })?;
            if anchor.role != WarpAnchorRole::Interior
                && self.policy.require_boundary_anchors_locked
            {
                return Err(WarpAnchorError::BoundaryAnchorImmutable {
                    id,
                    role: anchor.role,
                });
            }
            if anchor.locked {
                return Err(WarpAnchorError::LockedAnchorImmutable { id });
            }
            anchor.timeline_tick
        };

        if let Some(anchor) = self.anchors.get_mut(&id) {
            anchor.timeline_tick = new_timeline_tick;
        }
        match self.validate() {
            Ok(reports) => Ok(reports),
            Err(err) => {
                if let Some(anchor) = self.anchors.get_mut(&id) {
                    anchor.timeline_tick = prev;
                }
                Err(err)
            }
        }
    }

    pub fn insert_interior_anchor(
        &mut self,
        anchor: WarpAnchor,
    ) -> Result<Vec<WarpSegmentReport>, WarpAnchorError> {
        if anchor.role != WarpAnchorRole::Interior {
            return Err(WarpAnchorError::InvalidInteriorRole {
                id: anchor.id,
                role: anchor.role,
            });
        }
        if self.anchors.contains_key(&anchor.id) {
            return Err(WarpAnchorError::DuplicateAnchorId { id: anchor.id });
        }

        let mut insert_pos = self.order.len();
        for (idx, existing_id) in self.order.iter().enumerate() {
            if let Some(existing) = self.anchors.get(existing_id) {
                if anchor.source_sample <= existing.source_sample {
                    insert_pos = idx;
                    break;
                }
            }
        }

        self.order.insert(insert_pos, anchor.id);
        self.anchors.insert(anchor.id, anchor);
        match self.validate() {
            Ok(reports) => Ok(reports),
            Err(err) => {
                self.order.remove(insert_pos);
                self.anchors.remove(&anchor.id);
                Err(err)
            }
        }
    }

    pub fn remove_interior_anchor(
        &mut self,
        id: WarpAnchorId,
    ) -> Result<Vec<WarpSegmentReport>, WarpAnchorError> {
        let pos = self
            .order
            .iter()
            .position(|existing| *existing == id)
            .ok_or(WarpAnchorError::AnchorNotFound { id })?;
        let anchor = self
            .anchors
            .get(&id)
            .copied()
            .ok_or(WarpAnchorError::AnchorNotFound { id })?;
        if anchor.role != WarpAnchorRole::Interior {
            return Err(WarpAnchorError::BoundaryAnchorImmutable {
                id,
                role: anchor.role,
            });
        }
        if anchor.locked {
            return Err(WarpAnchorError::LockedAnchorImmutable { id });
        }

        self.order.remove(pos);
        self.anchors.remove(&id);
        match self.validate() {
            Ok(reports) => Ok(reports),
            Err(err) => {
                self.order.insert(pos, id);
                self.anchors.insert(id, anchor);
                Err(err)
            }
        }
    }

    pub fn clamp_timeline_range(&self, id: WarpAnchorId) -> Result<(u64, u64), WarpAnchorError> {
        let pos = self
            .order
            .iter()
            .position(|existing| *existing == id)
            .ok_or(WarpAnchorError::AnchorNotFound { id })?;
        let anchor = self
            .anchors
            .get(&id)
            .ok_or(WarpAnchorError::AnchorNotFound { id })?;
        if anchor.role != WarpAnchorRole::Interior {
            return Err(WarpAnchorError::BoundaryAnchorImmutable {
                id,
                role: anchor.role,
            });
        }
        if anchor.locked {
            return Err(WarpAnchorError::LockedAnchorImmutable { id });
        }
        let left_id = self.order[pos - 1];
        let right_id = self.order[pos + 1];
        let left = self
            .anchors
            .get(&left_id)
            .ok_or(WarpAnchorError::AnchorNotFound { id: left_id })?;
        let right = self
            .anchors
            .get(&right_id)
            .ok_or(WarpAnchorError::AnchorNotFound { id: right_id })?;

        let left_src_gap = anchor.source_sample - left.source_sample;
        let right_src_gap = right.source_sample - anchor.source_sample;

        let left_min_gap = self
            .policy
            .min_timeline_gap_for_source(left_src_gap)
            .ok_or(WarpAnchorError::RatioOverflow {
                left_id,
                right_id: id,
            })?;
        let left_max_gap = self
            .policy
            .max_timeline_gap_for_source(left_src_gap)
            .ok_or(WarpAnchorError::RatioOverflow {
                left_id,
                right_id: id,
            })?;
        let right_min_gap = self
            .policy
            .min_timeline_gap_for_source(right_src_gap)
            .ok_or(WarpAnchorError::RatioOverflow {
                left_id: id,
                right_id,
            })?;
        let right_max_gap = self
            .policy
            .max_timeline_gap_for_source(right_src_gap)
            .ok_or(WarpAnchorError::RatioOverflow {
                left_id: id,
                right_id,
            })?;

        let lo_from_left = left
            .timeline_tick
            .checked_add(left_min_gap)
            .ok_or(WarpAnchorError::NoFeasibleRange { id })?;
        let hi_from_left = left.timeline_tick.saturating_add(left_max_gap);
        let lo_from_right = right.timeline_tick.saturating_sub(right_max_gap);
        let hi_from_right = right
            .timeline_tick
            .checked_sub(right_min_gap)
            .ok_or(WarpAnchorError::NoFeasibleRange { id })?;

        let lo = lo_from_left.max(lo_from_right);
        let hi = hi_from_left.min(hi_from_right);
        if lo > hi {
            return Err(WarpAnchorError::NoFeasibleRange { id });
        }
        Ok((lo, hi))
    }

    pub fn map_source_to_timeline(&self, source_sample: u64) -> Result<u64, WarpAnchorError> {
        let first_id = self.order[0];
        let last_id = self.order[self.order.len() - 1];
        let first = self
            .anchors
            .get(&first_id)
            .ok_or(WarpAnchorError::AnchorNotFound { id: first_id })?;
        let last = self
            .anchors
            .get(&last_id)
            .ok_or(WarpAnchorError::AnchorNotFound { id: last_id })?;
        if source_sample < first.source_sample || source_sample > last.source_sample {
            return Err(WarpAnchorError::SourceOutOfRange {
                source_sample,
                start_sample: first.source_sample,
                end_sample: last.source_sample,
            });
        }
        for pair in self.order.windows(2) {
            let left = self
                .anchors
                .get(&pair[0])
                .ok_or(WarpAnchorError::AnchorNotFound { id: pair[0] })?;
            let right = self
                .anchors
                .get(&pair[1])
                .ok_or(WarpAnchorError::AnchorNotFound { id: pair[1] })?;
            if source_sample >= left.source_sample && source_sample <= right.source_sample {
                let offset = (source_sample - left.source_sample) as u128;
                let src_gap = (right.source_sample - left.source_sample) as u128;
                let tl_gap = (right.timeline_tick - left.timeline_tick) as u128;
                let delta = offset
                    .checked_mul(tl_gap)
                    .and_then(|v| v.checked_div(src_gap))
                    .ok_or(WarpAnchorError::RatioOverflow {
                        left_id: left.id,
                        right_id: right.id,
                    })?;
                let delta_u64 =
                    u64::try_from(delta).map_err(|_| WarpAnchorError::RatioOverflow {
                        left_id: left.id,
                        right_id: right.id,
                    })?;
                return left.timeline_tick.checked_add(delta_u64).ok_or(
                    WarpAnchorError::RatioOverflow {
                        left_id: left.id,
                        right_id: right.id,
                    },
                );
            }
        }
        Err(WarpAnchorError::SourceOutOfRange {
            source_sample,
            start_sample: first.source_sample,
            end_sample: last.source_sample,
        })
    }

    pub fn map_timeline_to_source(&self, timeline_tick: u64) -> Result<u64, WarpAnchorError> {
        let first_id = self.order[0];
        let last_id = self.order[self.order.len() - 1];
        let first = self
            .anchors
            .get(&first_id)
            .ok_or(WarpAnchorError::AnchorNotFound { id: first_id })?;
        let last = self
            .anchors
            .get(&last_id)
            .ok_or(WarpAnchorError::AnchorNotFound { id: last_id })?;
        if timeline_tick < first.timeline_tick || timeline_tick > last.timeline_tick {
            return Err(WarpAnchorError::TimelineOutOfRange {
                timeline_tick,
                start_tick: first.timeline_tick,
                end_tick: last.timeline_tick,
            });
        }
        for pair in self.order.windows(2) {
            let left = self
                .anchors
                .get(&pair[0])
                .ok_or(WarpAnchorError::AnchorNotFound { id: pair[0] })?;
            let right = self
                .anchors
                .get(&pair[1])
                .ok_or(WarpAnchorError::AnchorNotFound { id: pair[1] })?;
            if timeline_tick >= left.timeline_tick && timeline_tick <= right.timeline_tick {
                let offset = (timeline_tick - left.timeline_tick) as u128;
                let tl_gap = (right.timeline_tick - left.timeline_tick) as u128;
                let src_gap = (right.source_sample - left.source_sample) as u128;
                let delta = offset
                    .checked_mul(src_gap)
                    .and_then(|v| v.checked_div(tl_gap))
                    .ok_or(WarpAnchorError::RatioOverflow {
                        left_id: left.id,
                        right_id: right.id,
                    })?;
                let delta_u64 =
                    u64::try_from(delta).map_err(|_| WarpAnchorError::RatioOverflow {
                        left_id: left.id,
                        right_id: right.id,
                    })?;
                return left.source_sample.checked_add(delta_u64).ok_or(
                    WarpAnchorError::RatioOverflow {
                        left_id: left.id,
                        right_id: right.id,
                    },
                );
            }
        }
        Err(WarpAnchorError::TimelineOutOfRange {
            timeline_tick,
            start_tick: first.timeline_tick,
            end_tick: last.timeline_tick,
        })
    }
}

#[cfg(test)]
mod tests;
