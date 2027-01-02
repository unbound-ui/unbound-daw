use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompingError {
    InvalidTimeRange {
        start: u64,
        end: u64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidFadeDuration {
        fade_samples: u64,
    },
    InvalidTransientMargin {
        margin_samples: u64,
    },
    InvalidWindowSamples {
        samples: usize,
    },
    LaneNotFound {
        lane_id: u64,
    },
    DuplicateLane {
        lane_id: u64,
    },
    TakeNotFound {
        lane_id: u64,
        take_id: u64,
    },
    DuplicateTake {
        lane_id: u64,
        take_id: u64,
    },
    TakeRangeOutOfBounds {
        lane_id: u64,
        take_id: u64,
        swipe_start: u64,
        swipe_end: u64,
    },
    TimelineRangeExceeded {
        start: u64,
        end: u64,
    },
    SnapshotNotFound {
        snapshot_id: u64,
    },
    EmptySnapshotName,
    AlreadyFlattened {
        flatten_id: u64,
    },
    FlattenRecordNotFound {
        flatten_id: u64,
    },
    FlattenAlreadyRestored {
        flatten_id: u64,
    },
    EmptySelection,
    SplicePointOutOfRange {
        splice_sample: u64,
    },
    OverlapTooShort {
        required: u64,
        available: u64,
    },
    CrossfadeBufferLengthMismatch {
        expected: usize,
        left_len: usize,
        right_len: usize,
    },
    LaneLocked {
        lane_id: u64,
    },
}

impl fmt::Display for CompingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeRange { start, end } => {
                write!(
                    f,
                    "时间区间无效：起始采样点 {start} 必须小于结束采样点 {end}"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz 必须大于 0")
            }
            Self::InvalidFadeDuration { fade_samples } => {
                write!(f, "淡变长度无效：{fade_samples} 采样点不满足最小或最大约束")
            }
            Self::InvalidTransientMargin { margin_samples } => {
                write!(
                    f,
                    "瞬态保护避让参数无效：{margin_samples} 采样点超出允许范围"
                )
            }
            Self::InvalidWindowSamples { samples } => {
                write!(f, "交叠淡变窗采样数无效：{samples} 必须至少为 2")
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到录唱通道：通道编号 {lane_id}")
            }
            Self::DuplicateLane { lane_id } => {
                write!(f, "录唱通道已存在：通道编号 {lane_id}")
            }
            Self::TakeNotFound { lane_id, take_id } => {
                write!(f, "未找到录唱片段：通道 {lane_id}，片段编号 {take_id}")
            }
            Self::DuplicateTake { lane_id, take_id } => {
                write!(f, "录唱片段已存在：通道 {lane_id}，片段编号 {take_id}")
            }
            Self::TakeRangeOutOfBounds {
                lane_id,
                take_id,
                swipe_start,
                swipe_end,
            } => {
                write!(
                    f,
                    "划选区间超出片段范围：通道 {lane_id} 片段 {take_id} 不覆盖 [{swipe_start}, {swipe_end})"
                )
            }
            Self::TimelineRangeExceeded { start, end } => {
                write!(f, "区间超出时间轴范围：[{start}, {end})")
            }
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到版本快照：快照编号 {snapshot_id}")
            }
            Self::EmptySnapshotName => {
                write!(f, "版本快照名称不能为空")
            }
            Self::AlreadyFlattened { flatten_id } => {
                write!(
                    f,
                    "当前已处于展平状态（展平记录 {flatten_id}），请先还原再修改"
                )
            }
            Self::FlattenRecordNotFound { flatten_id } => {
                write!(f, "未找到展平回溯记录：记录编号 {flatten_id}")
            }
            Self::FlattenAlreadyRestored { flatten_id } => {
                write!(f, "展平回溯记录已还原：记录编号 {flatten_id}")
            }
            Self::EmptySelection => {
                write!(f, "当前没有任何划选区间，无法执行该操作")
            }
            Self::SplicePointOutOfRange { splice_sample } => {
                write!(f, "拼接点超出相邻片段边界范围：采样点 {splice_sample}")
            }
            Self::OverlapTooShort {
                required,
                available,
            } => {
                write!(
                    f,
                    "可用交叠长度不足：至少需要 {required} 采样点，实际可用 {available}"
                )
            }
            Self::CrossfadeBufferLengthMismatch {
                expected,
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "交叠淡变音频缓冲长度不匹配：期望 {expected}，左侧为 {left_len}，右侧为 {right_len}"
                )
            }
            Self::LaneLocked { lane_id } => {
                write!(f, "录唱通道处于锁定状态，禁止修改：通道编号 {lane_id}")
            }
        }
    }
}

impl Error for CompingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleRange {
    pub start: u64,
    pub end: u64,
}

impl SampleRange {
    pub fn new(start: u64, end: u64) -> Result<Self, CompingError> {
        if start >= end {
            return Err(CompingError::InvalidTimeRange { start, end });
        }
        Ok(Self { start, end })
    }

    pub fn len(self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(self) -> bool {
        self.start >= self.end
    }

    pub fn contains_sample(self, sample: u64) -> bool {
        sample >= self.start && sample < self.end
    }

    pub fn contains_range(self, other: Self) -> bool {
        other.start >= self.start && other.end <= self.end
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let start = self.start.max(other.start);
        let end = self.end.min(other.end);
        if start < end {
            Some(Self { start, end })
        } else {
            None
        }
    }

    pub fn subtract(self, cut: Self) -> Vec<Self> {
        if !self.overlaps(cut) {
            return vec![self];
        }
        let mut remain = Vec::new();
        if self.start < cut.start {
            remain.push(Self {
                start: self.start,
                end: cut.start,
            });
        }
        if cut.end < self.end {
            remain.push(Self {
                start: cut.end,
                end: self.end,
            });
        }
        remain
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientMarker {
    pub sample_pos: u64,
    pub strength: f64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeClip {
    pub take_id: u64,
    pub lane_id: u64,
    pub name: String,
    pub range: SampleRange,
    pub gain_db: f64,
    pub muted: bool,
    pub transients: Vec<TransientMarker>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeLane {
    pub lane_id: u64,
    pub name: String,
    pub priority: i32,
    pub visible: bool,
    pub locked: bool,
    pub takes: BTreeMap<u64, TakeClip>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwipeSegment {
    pub lane_id: u64,
    pub take_id: u64,
    pub range: SampleRange,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpliceBoundary {
    pub splice_sample: u64,
    pub left_lane_id: u64,
    pub left_take_id: u64,
    pub left_range: SampleRange,
    pub right_lane_id: u64,
    pub right_take_id: u64,
    pub right_range: SampleRange,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SwipeSelectionMap {
    segments: BTreeMap<u64, SwipeSegment>,
}

impl SwipeSelectionMap {
    pub fn new() -> Self {
        Self {
            segments: BTreeMap::new(),
        }
    }

    pub fn apply_swipe(&mut self, incoming: SwipeSegment) -> Vec<SwipeSegment> {
        let mut displaced = Vec::new();
        let mut next = BTreeMap::new();

        for seg in self.segments.values() {
            if seg.range.overlaps(incoming.range) {
                if let Some(overlap) = seg.range.intersection(incoming.range) {
                    displaced.push(SwipeSegment {
                        lane_id: seg.lane_id,
                        take_id: seg.take_id,
                        range: overlap,
                        locked: seg.locked,
                    });
                }
                for rem in seg.range.subtract(incoming.range) {
                    next.insert(
                        rem.start,
                        SwipeSegment {
                            lane_id: seg.lane_id,
                            take_id: seg.take_id,
                            range: rem,
                            locked: seg.locked,
                        },
                    );
                }
            } else {
                next.insert(seg.range.start, seg.clone());
            }
        }

        next.insert(incoming.range.start, incoming);
        self.segments = coalesce_segments(next);
        displaced
    }

    pub fn clear_range(&mut self, range: SampleRange) -> Vec<SwipeSegment> {
        let mut removed = Vec::new();
        let mut next = BTreeMap::new();

        for seg in self.segments.values() {
            if seg.range.overlaps(range) {
                if let Some(overlap) = seg.range.intersection(range) {
                    removed.push(SwipeSegment {
                        lane_id: seg.lane_id,
                        take_id: seg.take_id,
                        range: overlap,
                        locked: seg.locked,
                    });
                }
                for rem in seg.range.subtract(range) {
                    next.insert(
                        rem.start,
                        SwipeSegment {
                            lane_id: seg.lane_id,
                            take_id: seg.take_id,
                            range: rem,
                            locked: seg.locked,
                        },
                    );
                }
            } else {
                next.insert(seg.range.start, seg.clone());
            }
        }

        self.segments = coalesce_segments(next);
        removed
    }

    pub fn shift_boundary(
        &mut self,
        original_splice: u64,
        adjusted_splice: u64,
    ) -> Result<bool, CompingError> {
        if original_splice == adjusted_splice {
            return Ok(false);
        }
        let ordered: Vec<SwipeSegment> = self.segments.values().cloned().collect();
        let mut left_idx = None;
        for (idx, pair) in ordered.windows(2).enumerate() {
            if pair[0].range.end == original_splice && pair[1].range.start == original_splice {
                left_idx = Some(idx);
                break;
            }
        }
        let Some(idx) = left_idx else {
            return Err(CompingError::SplicePointOutOfRange {
                splice_sample: original_splice,
            });
        };
        let left = &ordered[idx];
        let right = &ordered[idx + 1];
        if adjusted_splice <= left.range.start || adjusted_splice >= right.range.end {
            return Err(CompingError::SplicePointOutOfRange {
                splice_sample: adjusted_splice,
            });
        }
        let mut next = BTreeMap::new();
        for (i, seg) in ordered.into_iter().enumerate() {
            if i == idx {
                let updated = SwipeSegment {
                    lane_id: seg.lane_id,
                    take_id: seg.take_id,
                    range: SampleRange::new(seg.range.start, adjusted_splice)?,
                    locked: seg.locked,
                };
                next.insert(updated.range.start, updated);
            } else if i == idx + 1 {
                let updated = SwipeSegment {
                    lane_id: seg.lane_id,
                    take_id: seg.take_id,
                    range: SampleRange::new(adjusted_splice, seg.range.end)?,
                    locked: seg.locked,
                };
                next.insert(updated.range.start, updated);
            } else {
                next.insert(seg.range.start, seg);
            }
        }
        self.segments = coalesce_segments(next);
        Ok(true)
    }

    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    pub fn len(&self) -> usize {
        self.segments.len()
    }

    pub fn segments(&self) -> Vec<&SwipeSegment> {
        self.segments.values().collect()
    }

    pub fn verify_mutual_exclusivity(&self) -> bool {
        let mut prev_end: Option<u64> = None;
        for seg in self.segments.values() {
            if seg.range.is_empty() {
                return false;
            }
            if let Some(end) = prev_end
                && seg.range.start < end
            {
                return false;
            }
            prev_end = Some(seg.range.end);
        }
        true
    }

    pub fn coverage_ratio(&self, total: SampleRange) -> f64 {
        let total_len = total.len();
        if total_len == 0 {
            return 0.0;
        }
        let mut covered = 0u64;
        for seg in self.segments.values() {
            if let Some(hit) = seg.range.intersection(total) {
                covered = covered.saturating_add(hit.len());
            }
        }
        covered as f64 / total_len as f64
    }

    pub fn gaps_within(&self, total: SampleRange) -> Vec<SampleRange> {
        let mut gaps = Vec::new();
        let mut cursor = total.start;
        for seg in self.segments.values() {
            let Some(hit) = seg.range.intersection(total) else {
                continue;
            };
            if hit.start > cursor {
                gaps.push(SampleRange {
                    start: cursor,
                    end: hit.start,
                });
            }
            if hit.end > cursor {
                cursor = hit.end;
            }
        }
        if cursor < total.end {
            gaps.push(SampleRange {
                start: cursor,
                end: total.end,
            });
        }
        gaps
    }

    pub fn splice_boundaries(&self) -> Vec<SpliceBoundary> {
        let ordered: Vec<&SwipeSegment> = self.segments.values().collect();
        let mut boundaries = Vec::new();
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if left.range.end == right.range.start
                && (left.lane_id != right.lane_id || left.take_id != right.take_id)
            {
                boundaries.push(SpliceBoundary {
                    splice_sample: left.range.end,
                    left_lane_id: left.lane_id,
                    left_take_id: left.take_id,
                    left_range: left.range,
                    right_lane_id: right.lane_id,
                    right_take_id: right.take_id,
                    right_range: right.range,
                });
            }
        }
        boundaries
    }

    pub fn used_lanes(&self) -> BTreeSet<u64> {
        let mut set = BTreeSet::new();
        for seg in self.segments.values() {
            set.insert(seg.lane_id);
        }
        set
    }
}

fn coalesce_segments(raw: BTreeMap<u64, SwipeSegment>) -> BTreeMap<u64, SwipeSegment> {
    let mut merged: Vec<SwipeSegment> = Vec::new();
    for seg in raw.into_values() {
        if let Some(last) = merged.last_mut()
            && last.range.end == seg.range.start
            && last.lane_id == seg.lane_id
            && last.take_id == seg.take_id
            && last.locked == seg.locked
        {
            last.range.end = seg.range.end;
            continue;
        }
        merged.push(seg);
    }
    let mut result = BTreeMap::new();
    for seg in merged {
        result.insert(seg.range.start, seg);
    }
    result
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientGuardConfig {
    pub sample_rate_hz: u32,
    pub pre_transient_guard_samples: u64,
    pub post_transient_guard_samples: u64,
    pub max_shift_samples: u64,
    pub min_transient_strength: f64,
    pub prefer_earlier: bool,
}

impl TransientGuardConfig {
    pub fn default_for_rate(sample_rate_hz: u32) -> Result<Self, CompingError> {
        if sample_rate_hz == 0 {
            return Err(CompingError::InvalidSampleRate { sample_rate_hz });
        }
        let rate = sample_rate_hz as u64;
        Ok(Self {
            sample_rate_hz,
            pre_transient_guard_samples: (rate * 5) / 1000,
            post_transient_guard_samples: (rate * 8) / 1000,
            max_shift_samples: (rate * 30) / 1000,
            min_transient_strength: 0.25,
            prefer_earlier: true,
        })
    }

    pub fn validate(&self) -> Result<(), CompingError> {
        if self.sample_rate_hz == 0 {
            return Err(CompingError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.pre_transient_guard_samples == 0 && self.post_transient_guard_samples == 0 {
            return Err(CompingError::InvalidTransientMargin { margin_samples: 0 });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientShiftDecision {
    pub original_splice: u64,
    pub adjusted_splice: u64,
    pub shift_samples: i64,
    pub avoided_transient_sample: Option<u64>,
    pub avoided_strength: f64,
    pub clamped_by_bounds: bool,
    pub resolved_safe: bool,
}

fn find_conflicting_transients<'a>(
    candidate: u64,
    transients: &'a [TransientMarker],
    config: &TransientGuardConfig,
) -> Vec<&'a TransientMarker> {
    let mut hits = Vec::new();
    for tr in transients {
        if tr.strength < config.min_transient_strength {
            continue;
        }
        let guard_start = tr
            .sample_pos
            .saturating_sub(config.pre_transient_guard_samples);
        let guard_end = tr
            .sample_pos
            .saturating_add(config.post_transient_guard_samples);
        if candidate > guard_start && candidate < guard_end {
            hits.push(tr);
        }
    }
    hits
}

pub fn compute_transient_avoidance_offset(
    splice_sample: u64,
    left_range: SampleRange,
    right_range: SampleRange,
    transients: &[TransientMarker],
    config: &TransientGuardConfig,
) -> Result<TransientShiftDecision, CompingError> {
    config.validate()?;
    if splice_sample <= left_range.start || splice_sample >= right_range.end {
        return Err(CompingError::SplicePointOutOfRange { splice_sample });
    }

    let conflicts = find_conflicting_transients(splice_sample, transients, config);
    if conflicts.is_empty() {
        return Ok(TransientShiftDecision {
            original_splice: splice_sample,
            adjusted_splice: splice_sample,
            shift_samples: 0,
            avoided_transient_sample: None,
            avoided_strength: 0.0,
            clamped_by_bounds: false,
            resolved_safe: true,
        });
    }

    let mut primary = conflicts[0];
    for tr in &conflicts[1..] {
        if tr.strength > primary.strength {
            primary = tr;
        }
    }

    let min_allowed = left_range
        .start
        .saturating_add(1)
        .max(splice_sample.saturating_sub(config.max_shift_samples));
    let max_allowed = right_range
        .end
        .saturating_sub(1)
        .min(splice_sample.saturating_add(config.max_shift_samples));

    let mut raw_candidates = Vec::new();
    for tr in &conflicts {
        raw_candidates.push(
            tr.sample_pos
                .saturating_sub(config.pre_transient_guard_samples),
        );
        raw_candidates.push(
            tr.sample_pos
                .saturating_add(config.post_transient_guard_samples),
        );
    }

    let mut safe_candidates: Vec<u64> = Vec::new();
    for cand in raw_candidates {
        if cand >= min_allowed
            && cand <= max_allowed
            && find_conflicting_transients(cand, transients, config).is_empty()
        {
            safe_candidates.push(cand);
        }
    }

    if let Some(best) = pick_best_candidate(splice_sample, &safe_candidates, config.prefer_earlier)
    {
        let shift = best as i64 - splice_sample as i64;
        return Ok(TransientShiftDecision {
            original_splice: splice_sample,
            adjusted_splice: best,
            shift_samples: shift,
            avoided_transient_sample: Some(primary.sample_pos),
            avoided_strength: primary.strength,
            clamped_by_bounds: false,
            resolved_safe: true,
        });
    }

    let earlier_edge = primary
        .sample_pos
        .saturating_sub(config.pre_transient_guard_samples)
        .clamp(min_allowed, max_allowed);
    let later_edge = primary
        .sample_pos
        .saturating_add(config.post_transient_guard_samples)
        .clamp(min_allowed, max_allowed);

    let fallback = pick_best_candidate(
        splice_sample,
        &[earlier_edge, later_edge],
        config.prefer_earlier,
    );
    let chosen = match fallback {
        Some(value) => value,
        None => splice_sample,
    };
    let still_safe = find_conflicting_transients(chosen, transients, config).is_empty();
    let shift = chosen as i64 - splice_sample as i64;

    Ok(TransientShiftDecision {
        original_splice: splice_sample,
        adjusted_splice: chosen,
        shift_samples: shift,
        avoided_transient_sample: Some(primary.sample_pos),
        avoided_strength: primary.strength,
        clamped_by_bounds: true,
        resolved_safe: still_safe,
    })
}

fn pick_best_candidate(origin: u64, candidates: &[u64], prefer_earlier: bool) -> Option<u64> {
    let mut best: Option<(u64, u64)> = None;
    for &cand in candidates {
        let dist = cand.abs_diff(origin);
        match best {
            None => best = Some((cand, dist)),
            Some((cur, cur_dist)) => {
                if dist < cur_dist {
                    best = Some((cand, dist));
                } else if dist == cur_dist {
                    if prefer_earlier && cand < cur {
                        best = Some((cand, dist));
                    } else if !prefer_earlier && cand > cur {
                        best = Some((cand, dist));
                    }
                }
            }
        }
    }
    best.map(|(cand, _)| cand)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurveKind {
    EqualPowerSineCos,
    EqualPowerSqrt,
    SCurveEqualPower,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeAlignment {
    Centered,
    PreSplice,
    PostSplice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeConfig {
    pub default_fade_samples: u64,
    pub min_fade_samples: u64,
    pub max_fade_samples: u64,
    pub curve: CrossfadeCurveKind,
    pub alignment: CrossfadeAlignment,
}

impl CrossfadeConfig {
    pub fn default_for_rate(sample_rate_hz: u32) -> Result<Self, CompingError> {
        if sample_rate_hz == 0 {
            return Err(CompingError::InvalidSampleRate { sample_rate_hz });
        }
        let rate = sample_rate_hz as u64;
        let default_fade = ((rate * 10) / 1000).max(4);
        let min_fade = ((rate * 2) / 1000).max(2);
        let max_fade = ((rate * 100) / 1000).max(default_fade);
        Ok(Self {
            default_fade_samples: default_fade,
            min_fade_samples: min_fade,
            max_fade_samples: max_fade,
            curve: CrossfadeCurveKind::EqualPowerSineCos,
            alignment: CrossfadeAlignment::Centered,
        })
    }

    pub fn validate(&self) -> Result<(), CompingError> {
        if self.min_fade_samples < 2
            || self.default_fade_samples < self.min_fade_samples
            || self.default_fade_samples > self.max_fade_samples
        {
            return Err(CompingError::InvalidFadeDuration {
                fade_samples: self.default_fade_samples,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeWindow {
    pub splice_sample: u64,
    pub window_range: SampleRange,
    pub curve: CrossfadeCurveKind,
    pub fade_out_gains: Vec<f64>,
    pub fade_in_gains: Vec<f64>,
    pub min_energy: f64,
    pub max_energy: f64,
    pub peak_energy_error: f64,
}

pub fn generate_crossfade_window(
    splice_sample: u64,
    left_range: SampleRange,
    right_range: SampleRange,
    config: &CrossfadeConfig,
) -> Result<CrossfadeWindow, CompingError> {
    config.validate()?;
    if splice_sample < left_range.start || splice_sample > right_range.end {
        return Err(CompingError::SplicePointOutOfRange { splice_sample });
    }

    let left_avail = splice_sample.saturating_sub(left_range.start);
    let right_avail = right_range.end.saturating_sub(splice_sample);
    let total_avail = left_avail.saturating_add(right_avail);

    let (desired_left, desired_right) = match config.alignment {
        CrossfadeAlignment::Centered => {
            let half_left = config.default_fade_samples / 2;
            let half_right = config.default_fade_samples.saturating_sub(half_left);
            (half_left, half_right)
        }
        CrossfadeAlignment::PreSplice => (config.default_fade_samples, 0),
        CrossfadeAlignment::PostSplice => (0, config.default_fade_samples),
    };

    let mut actual_left = desired_left.min(left_avail);
    let mut actual_right = desired_right.min(right_avail);
    let deficit = config
        .default_fade_samples
        .saturating_sub(actual_left.saturating_add(actual_right));
    if deficit > 0 {
        let extra_left = left_avail.saturating_sub(actual_left).min(deficit);
        actual_left = actual_left.saturating_add(extra_left);
        let rem_deficit = deficit.saturating_sub(extra_left);
        let extra_right = right_avail.saturating_sub(actual_right).min(rem_deficit);
        actual_right = actual_right.saturating_add(extra_right);
    }

    let actual_total = actual_left.saturating_add(actual_right);
    if actual_total < config.min_fade_samples {
        return Err(CompingError::OverlapTooShort {
            required: config.min_fade_samples,
            available: total_avail,
        });
    }

    let count = actual_total as usize;
    if count < 2 {
        return Err(CompingError::InvalidWindowSamples { samples: count });
    }

    let denom = (count - 1) as f64;
    let mut fade_out_gains = Vec::with_capacity(count);
    let mut fade_in_gains = Vec::with_capacity(count);
    let mut min_energy = f64::INFINITY;
    let mut max_energy = f64::NEG_INFINITY;
    let mut peak_energy_error = 0.0f64;

    for i in 0..count {
        let t = i as f64 / denom;
        let (out_g, in_g) = match config.curve {
            CrossfadeCurveKind::EqualPowerSineCos => {
                let angle = t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            CrossfadeCurveKind::EqualPowerSqrt => ((1.0 - t).max(0.0).sqrt(), t.max(0.0).sqrt()),
            CrossfadeCurveKind::SCurveEqualPower => {
                let s = t * t * (3.0 - 2.0 * t);
                let angle = s * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            CrossfadeCurveKind::Linear => (1.0 - t, t),
        };
        let energy = out_g * out_g + in_g * in_g;
        let err = (energy - 1.0).abs();
        if energy < min_energy {
            min_energy = energy;
        }
        if energy > max_energy {
            max_energy = energy;
        }
        if err > peak_energy_error {
            peak_energy_error = err;
        }
        fade_out_gains.push(out_g);
        fade_in_gains.push(in_g);
    }

    let window_start = splice_sample.saturating_sub(actual_left);
    let window_end = splice_sample.saturating_add(actual_right);
    let window_range = SampleRange::new(window_start, window_end)?;

    Ok(CrossfadeWindow {
        splice_sample,
        window_range,
        curve: config.curve,
        fade_out_gains,
        fade_in_gains,
        min_energy,
        max_energy,
        peak_energy_error,
    })
}

pub fn apply_crossfade(
    window: &CrossfadeWindow,
    left_samples: &[f64],
    right_samples: &[f64],
) -> Result<Vec<f64>, CompingError> {
    let expected = window.fade_out_gains.len();
    if left_samples.len() != expected || right_samples.len() != expected {
        return Err(CompingError::CrossfadeBufferLengthMismatch {
            expected,
            left_len: left_samples.len(),
            right_len: right_samples.len(),
        });
    }
    let mut mixed = Vec::with_capacity(expected);
    for i in 0..expected {
        mixed.push(
            left_samples[i] * window.fade_out_gains[i] + right_samples[i] * window.fade_in_gains[i],
        );
    }
    Ok(mixed)
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompSnapshot {
    pub snapshot_id: u64,
    pub name: String,
    pub note: String,
    pub created_at_seq: u64,
    pub selection: SwipeSelectionMap,
    pub crossfades: BTreeMap<u64, CrossfadeWindow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedClip {
    pub clip_id: u64,
    pub source_lane_id: u64,
    pub source_take_id: u64,
    pub range: SampleRange,
    pub gain_db: f64,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenRecord {
    pub flatten_id: u64,
    pub source_snapshot_id: Option<u64>,
    pub flattened_clips: Vec<FlattenedClip>,
    pub flattened_crossfades: Vec<CrossfadeWindow>,
    pub preserved_selection: SwipeSelectionMap,
    pub preserved_crossfades: BTreeMap<u64, CrossfadeWindow>,
    pub preserved_lanes: BTreeMap<u64, TakeLane>,
    pub restored: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpliceBuildReport {
    pub original_boundaries: usize,
    pub shift_decisions: Vec<TransientShiftDecision>,
    pub crossfade_windows: Vec<CrossfadeWindow>,
    pub adjusted_count: usize,
    pub unresolved_transient_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompingSummary {
    pub sample_rate_hz: u32,
    pub lane_count: usize,
    pub total_takes: usize,
    pub active_segment_count: usize,
    pub active_splice_count: usize,
    pub active_crossfade_count: usize,
    pub coverage_ratio: f64,
    pub snapshot_count: usize,
    pub active_snapshot_id: Option<u64>,
    pub is_flattened: bool,
    pub active_flatten_id: Option<u64>,
    pub flatten_record_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompingSession {
    pub sample_rate_hz: u32,
    pub timeline_range: SampleRange,
    pub lanes: BTreeMap<u64, TakeLane>,
    pub active_selection: SwipeSelectionMap,
    pub active_crossfades: BTreeMap<u64, CrossfadeWindow>,
    pub active_snapshot_id: Option<u64>,
    pub snapshots: BTreeMap<u64, CompSnapshot>,
    pub flatten_history: BTreeMap<u64, FlattenRecord>,
    pub active_flatten_id: Option<u64>,
    next_snapshot_id: u64,
    next_flatten_id: u64,
    next_seq: u64,
}

impl CompingSession {
    pub fn new(sample_rate_hz: u32, timeline_range: SampleRange) -> Result<Self, CompingError> {
        if sample_rate_hz == 0 {
            return Err(CompingError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            sample_rate_hz,
            timeline_range,
            lanes: BTreeMap::new(),
            active_selection: SwipeSelectionMap::new(),
            active_crossfades: BTreeMap::new(),
            active_snapshot_id: None,
            snapshots: BTreeMap::new(),
            flatten_history: BTreeMap::new(),
            active_flatten_id: None,
            next_snapshot_id: 1,
            next_flatten_id: 1,
            next_seq: 1,
        })
    }

    pub fn add_lane(&mut self, lane: TakeLane) -> Result<(), CompingError> {
        if self.lanes.contains_key(&lane.lane_id) {
            return Err(CompingError::DuplicateLane {
                lane_id: lane.lane_id,
            });
        }
        self.lanes.insert(lane.lane_id, lane);
        Ok(())
    }

    pub fn add_take(&mut self, take: TakeClip) -> Result<(), CompingError> {
        if !self.timeline_range.contains_range(take.range) {
            return Err(CompingError::TimelineRangeExceeded {
                start: take.range.start,
                end: take.range.end,
            });
        }
        let Some(lane) = self.lanes.get_mut(&take.lane_id) else {
            return Err(CompingError::LaneNotFound {
                lane_id: take.lane_id,
            });
        };
        if lane.locked {
            return Err(CompingError::LaneLocked {
                lane_id: lane.lane_id,
            });
        }
        if lane.takes.contains_key(&take.take_id) {
            return Err(CompingError::DuplicateTake {
                lane_id: lane.lane_id,
                take_id: take.take_id,
            });
        }
        lane.takes.insert(take.take_id, take);
        Ok(())
    }

    pub fn swipe_select(
        &mut self,
        lane_id: u64,
        take_id: u64,
        range: SampleRange,
    ) -> Result<Vec<SwipeSegment>, CompingError> {
        if let Some(flatten_id) = self.active_flatten_id {
            return Err(CompingError::AlreadyFlattened { flatten_id });
        }
        let Some(lane) = self.lanes.get(&lane_id) else {
            return Err(CompingError::LaneNotFound { lane_id });
        };
        if lane.locked {
            return Err(CompingError::LaneLocked { lane_id });
        }
        let Some(take) = lane.takes.get(&take_id) else {
            return Err(CompingError::TakeNotFound { lane_id, take_id });
        };
        if !take.range.contains_range(range) {
            return Err(CompingError::TakeRangeOutOfBounds {
                lane_id,
                take_id,
                swipe_start: range.start,
                swipe_end: range.end,
            });
        }
        let displaced = self.active_selection.apply_swipe(SwipeSegment {
            lane_id,
            take_id,
            range,
            locked: false,
        });
        self.active_crossfades.clear();
        Ok(displaced)
    }

    pub fn rebuild_splices_and_crossfades(
        &mut self,
        fade_config: &CrossfadeConfig,
        transient_config: &TransientGuardConfig,
    ) -> Result<SpliceBuildReport, CompingError> {
        fade_config.validate()?;
        transient_config.validate()?;
        let initial_boundaries = self.active_selection.splice_boundaries();
        let mut shift_decisions = Vec::with_capacity(initial_boundaries.len());
        let mut adjusted_count = 0usize;
        let mut unresolved_transient_count = 0usize;

        for boundary in &initial_boundaries {
            let mut combined_transients = Vec::new();
            if let Some(left_lane) = self.lanes.get(&boundary.left_lane_id)
                && let Some(left_take) = left_lane.takes.get(&boundary.left_take_id)
            {
                combined_transients.extend(left_take.transients.iter().cloned());
            }
            if let Some(right_lane) = self.lanes.get(&boundary.right_lane_id)
                && let Some(right_take) = right_lane.takes.get(&boundary.right_take_id)
            {
                combined_transients.extend(right_take.transients.iter().cloned());
            }
            let decision = compute_transient_avoidance_offset(
                boundary.splice_sample,
                boundary.left_range,
                boundary.right_range,
                &combined_transients,
                transient_config,
            )?;
            if !decision.resolved_safe {
                unresolved_transient_count += 1;
            }
            if decision.adjusted_splice != decision.original_splice {
                let left_ok = match self
                    .lanes
                    .get(&boundary.left_lane_id)
                    .and_then(|l| l.takes.get(&boundary.left_take_id))
                {
                    Some(t) => t.range.end >= decision.adjusted_splice,
                    None => false,
                };
                let right_ok = match self
                    .lanes
                    .get(&boundary.right_lane_id)
                    .and_then(|l| l.takes.get(&boundary.right_take_id))
                {
                    Some(t) => t.range.start <= decision.adjusted_splice,
                    None => false,
                };
                if left_ok && right_ok {
                    let moved = self
                        .active_selection
                        .shift_boundary(decision.original_splice, decision.adjusted_splice)?;
                    if moved {
                        adjusted_count += 1;
                    }
                }
            }
            shift_decisions.push(decision);
        }

        let updated_boundaries = self.active_selection.splice_boundaries();
        let mut crossfade_windows = Vec::with_capacity(updated_boundaries.len());
        let mut new_map = BTreeMap::new();
        for boundary in &updated_boundaries {
            let win = generate_crossfade_window(
                boundary.splice_sample,
                boundary.left_range,
                boundary.right_range,
                fade_config,
            )?;
            new_map.insert(win.splice_sample, win.clone());
            crossfade_windows.push(win);
        }
        self.active_crossfades = new_map;

        Ok(SpliceBuildReport {
            original_boundaries: initial_boundaries.len(),
            shift_decisions,
            crossfade_windows,
            adjusted_count,
            unresolved_transient_count,
        })
    }

    pub fn save_snapshot(&mut self, name: &str, note: &str) -> Result<u64, CompingError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(CompingError::EmptySnapshotName);
        }
        let snapshot_id = self.next_snapshot_id;
        self.next_snapshot_id += 1;
        let seq = self.next_seq;
        self.next_seq += 1;
        let snapshot = CompSnapshot {
            snapshot_id,
            name: trimmed.to_string(),
            note: note.to_string(),
            created_at_seq: seq,
            selection: self.active_selection.clone(),
            crossfades: self.active_crossfades.clone(),
        };
        self.snapshots.insert(snapshot_id, snapshot);
        self.active_snapshot_id = Some(snapshot_id);
        Ok(snapshot_id)
    }

    pub fn switch_snapshot(&mut self, snapshot_id: u64) -> Result<(), CompingError> {
        if let Some(flatten_id) = self.active_flatten_id {
            return Err(CompingError::AlreadyFlattened { flatten_id });
        }
        let Some(snapshot) = self.snapshots.get(&snapshot_id) else {
            return Err(CompingError::SnapshotNotFound { snapshot_id });
        };
        self.active_selection = snapshot.selection.clone();
        self.active_crossfades = snapshot.crossfades.clone();
        self.active_snapshot_id = Some(snapshot_id);
        Ok(())
    }

    pub fn delete_snapshot(&mut self, snapshot_id: u64) -> Result<CompSnapshot, CompingError> {
        let Some(removed) = self.snapshots.remove(&snapshot_id) else {
            return Err(CompingError::SnapshotNotFound { snapshot_id });
        };
        if self.active_snapshot_id == Some(snapshot_id) {
            self.active_snapshot_id = None;
        }
        Ok(removed)
    }

    pub fn flatten_non_destructive(
        &mut self,
        fade_config: &CrossfadeConfig,
        transient_config: &TransientGuardConfig,
    ) -> Result<u64, CompingError> {
        if let Some(flatten_id) = self.active_flatten_id {
            return Err(CompingError::AlreadyFlattened { flatten_id });
        }
        if self.active_selection.is_empty() {
            return Err(CompingError::EmptySelection);
        }

        let preserved_selection = self.active_selection.clone();
        let preserved_crossfades = self.active_crossfades.clone();
        let preserved_lanes = self.lanes.clone();

        let report = self.rebuild_splices_and_crossfades(fade_config, transient_config)?;
        let segments = self.active_selection.segments();
        let mut flattened_clips = Vec::with_capacity(segments.len());

        for (idx, seg) in segments.iter().enumerate() {
            let gain_db = match self
                .lanes
                .get(&seg.lane_id)
                .and_then(|lane| lane.takes.get(&seg.take_id))
            {
                Some(take) => take.gain_db,
                None => 0.0,
            };
            let fade_in_samples = match self.active_crossfades.get(&seg.range.start) {
                Some(w) => seg.range.start.saturating_sub(w.window_range.start),
                None => 0,
            };
            let fade_out_samples = match self.active_crossfades.get(&seg.range.end) {
                Some(w) => w.window_range.end.saturating_sub(seg.range.end),
                None => 0,
            };
            flattened_clips.push(FlattenedClip {
                clip_id: (idx as u64) + 1,
                source_lane_id: seg.lane_id,
                source_take_id: seg.take_id,
                range: seg.range,
                gain_db,
                fade_in_samples,
                fade_out_samples,
            });
        }

        let flatten_id = self.next_flatten_id;
        self.next_flatten_id += 1;
        let record = FlattenRecord {
            flatten_id,
            source_snapshot_id: self.active_snapshot_id,
            flattened_clips,
            flattened_crossfades: report.crossfade_windows,
            preserved_selection,
            preserved_crossfades,
            preserved_lanes,
            restored: false,
        };
        self.flatten_history.insert(flatten_id, record);
        self.active_flatten_id = Some(flatten_id);
        Ok(flatten_id)
    }

    pub fn restore_from_flatten(&mut self, flatten_id: u64) -> Result<(), CompingError> {
        let Some(record) = self.flatten_history.get_mut(&flatten_id) else {
            return Err(CompingError::FlattenRecordNotFound { flatten_id });
        };
        if record.restored {
            return Err(CompingError::FlattenAlreadyRestored { flatten_id });
        }
        self.lanes = record.preserved_lanes.clone();
        self.active_selection = record.preserved_selection.clone();
        self.active_crossfades = record.preserved_crossfades.clone();
        self.active_snapshot_id = record.source_snapshot_id;
        record.restored = true;
        self.active_flatten_id = None;
        Ok(())
    }

    pub fn summarize(&self) -> CompingSummary {
        let mut total_takes = 0usize;
        for lane in self.lanes.values() {
            total_takes += lane.takes.len();
        }
        CompingSummary {
            sample_rate_hz: self.sample_rate_hz,
            lane_count: self.lanes.len(),
            total_takes,
            active_segment_count: self.active_selection.len(),
            active_splice_count: self.active_selection.splice_boundaries().len(),
            active_crossfade_count: self.active_crossfades.len(),
            coverage_ratio: self.active_selection.coverage_ratio(self.timeline_range),
            snapshot_count: self.snapshots.len(),
            active_snapshot_id: self.active_snapshot_id,
            is_flattened: self.active_flatten_id.is_some(),
            active_flatten_id: self.active_flatten_id,
            flatten_record_count: self.flatten_history.len(),
        }
    }
}

#[cfg(test)]
mod tests;
