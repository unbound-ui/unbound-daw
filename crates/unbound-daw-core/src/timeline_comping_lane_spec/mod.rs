use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_CROSSFADE_MS: f64 = 0.0;
const DEFAULT_CROSSFADE_MS: f64 = 5.0;
const MAX_CROSSFADE_MS: f64 = 500.0;
const MIN_GAIN_DB: f64 = -96.0;
const MAX_GAIN_DB: f64 = 24.0;
const MAX_TAKE_RATING: u8 = 5;
const MAX_TAKE_LANES: usize = 64;
const MAX_SEGMENTS_PER_LANE: usize = 1_024;
const MAX_COMP_SELECTIONS: usize = 2_048;
const EPSILON_F64: f64 = 1e-9;

#[derive(Clone, Debug, PartialEq)]
pub enum CompingError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidCrossfadeDuration {
        value_ms: f64,
    },
    EmptyTakeLabel {
        take_id: u32,
    },
    DuplicateTakeId {
        take_id: u32,
    },
    TooManyTakes {
        count: usize,
        limit: usize,
    },
    TakeNotFound {
        take_id: u32,
    },
    MutedTakeSelected {
        take_id: u32,
    },
    InvalidTimeRange {
        start: u64,
        end: u64,
    },
    RangeOutOfTakeBounds {
        take_id: u32,
        start: u64,
        end: u64,
    },
    InvalidGainDb {
        value_db: f64,
    },
    InvalidRating {
        value: u8,
    },
    InvalidSourceBounds {
        source_offset: u64,
        duration: u64,
        source_total_frames: u64,
    },
    TooManySegments {
        take_id: u32,
        count: usize,
        limit: usize,
    },
    OverlappingTakeSpan {
        take_id: u32,
        first_end: u64,
        second_start: u64,
    },
    EmptySelectionPlan,
    TooManySelections {
        count: usize,
        limit: usize,
    },
    InsufficientMediaHandle {
        seam_position: u64,
        take_id: u32,
        required_samples: u64,
        available_samples: u64,
    },
    CoverageIncomplete {
        gap_start: u64,
        gap_end: u64,
    },
    InvariantViolation {
        reason: String,
    },
    TimelineOverflow,
}

impl fmt::Display for CompingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => write!(
                f,
                "采样率无效：{value} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
            ),
            Self::InvalidCrossfadeDuration { value_ms } => write!(
                f,
                "交叉淡化时长无效：{value_ms} ms，允许范围为 {MIN_CROSSFADE_MS}..={MAX_CROSSFADE_MS} ms"
            ),
            Self::EmptyTakeLabel { take_id } => {
                write!(f, "录音轨 {take_id} 的名称不能为空")
            }
            Self::DuplicateTakeId { take_id } => {
                write!(f, "存在重复的录音轨编号：{take_id}")
            }
            Self::TooManyTakes { count, limit } => {
                write!(f, "录音轨数量超限：当前 {count} 条，上限 {limit} 条")
            }
            Self::TakeNotFound { take_id } => {
                write!(f, "未找到编号为 {take_id} 的录音轨")
            }
            Self::MutedTakeSelected { take_id } => {
                write!(f, "录音轨 {take_id} 已静音，禁止纳入拼轨选段")
            }
            Self::InvalidTimeRange { start, end } => {
                write!(f, "时间区间无效：起点 {start} 必须小于终点 {end}")
            }
            Self::RangeOutOfTakeBounds {
                take_id,
                start,
                end,
            } => write!(
                f,
                "拼轨选段 [{start}, {end}) 超出录音轨 {take_id} 的有效素材范围"
            ),
            Self::InvalidGainDb { value_db } => write!(
                f,
                "片段增益无效：{value_db} dB，允许范围为 {MIN_GAIN_DB}..={MAX_GAIN_DB} dB"
            ),
            Self::InvalidRating { value } => {
                write!(
                    f,
                    "录音轨评分无效：{value}，允许范围为 0..={MAX_TAKE_RATING}"
                )
            }
            Self::InvalidSourceBounds {
                source_offset,
                duration,
                source_total_frames,
            } => write!(
                f,
                "素材源区间越界：偏移 {source_offset}，长度 {duration}，总帧数 {source_total_frames}"
            ),
            Self::TooManySegments {
                take_id,
                count,
                limit,
            } => write!(
                f,
                "录音轨 {take_id} 的素材片段数量超限：当前 {count} 个，上限 {limit} 个"
            ),
            Self::OverlappingTakeSpan {
                take_id,
                first_end,
                second_start,
            } => write!(
                f,
                "录音轨 {take_id} 内存在重叠素材片段：前段终点 {first_end} 大于后段起点 {second_start}"
            ),
            Self::EmptySelectionPlan => write!(f, "拼轨选段列表为空，无法生成拼轨方案"),
            Self::TooManySelections { count, limit } => {
                write!(f, "拼轨选段数量超限：当前 {count} 个，上限 {limit} 个")
            }
            Self::InsufficientMediaHandle {
                seam_position,
                take_id,
                required_samples,
                available_samples,
            } => write!(
                f,
                "衔接点 {seam_position} 处录音轨 {take_id} 的可用余量不足：需要 {required_samples} 采样，实际可用 {available_samples} 采样"
            ),
            Self::CoverageIncomplete { gap_start, gap_end } => {
                write!(f, "目标时间窗口存在未覆盖空隙：[{gap_start}, {gap_end})")
            }
            Self::InvariantViolation { reason } => write!(f, "拼轨不变量校验失败：{reason}"),
            Self::TimelineOverflow => write!(f, "时间轴采样位置计算溢出"),
        }
    }
}

impl std::error::Error for CompingError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Logarithmic,
}

impl CrossfadeCurve {
    pub fn gain_pair(self, progress: f64) -> (f64, f64) {
        let t = if progress.is_nan() {
            0.0
        } else {
            progress.clamp(0.0, 1.0)
        };
        if t <= EPSILON_F64 {
            return (1.0, 0.0);
        }
        if t >= 1.0 - EPSILON_F64 {
            return (0.0, 1.0);
        }
        match self {
            Self::Linear => (1.0 - t, t),
            Self::EqualPower => {
                let angle = t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::SCurve => {
                let s = 0.5 - 0.5 * (t * std::f64::consts::PI).cos();
                (1.0 - s, s)
            }
            Self::Logarithmic => {
                let fade_in = t.powi(2);
                let fade_out = (1.0 - t).powi(2);
                let norm = (fade_in * fade_in + fade_out * fade_out).sqrt();
                if norm <= EPSILON_F64 {
                    (0.0, 0.0)
                } else {
                    (fade_out / norm, fade_in / norm)
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeamAlignment {
    Centered,
    PreBoundary,
    PostBoundary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GapFillPolicy {
    LeaveSilence,
    RejectOnGap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeRange {
    pub start: u64,
    pub end: u64,
}

impl TimeRange {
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

    pub fn contains(self, pos: u64) -> bool {
        pos >= self.start && pos < self.end
    }

    pub fn covers(self, other: Self) -> bool {
        self.start <= other.start && self.end >= other.end
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn touches_or_overlaps(self, other: Self) -> bool {
        self.start <= other.end && other.start <= self.end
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
        let mut remainder = Vec::with_capacity(2);
        if self.start < cut.start {
            remainder.push(Self {
                start: self.start,
                end: cut.start,
            });
        }
        if cut.end < self.end {
            remainder.push(Self {
                start: cut.end,
                end: self.end,
            });
        }
        remainder
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TakeMediaSpan {
    pub timeline_range: TimeRange,
    pub source_offset: u64,
    pub source_total_frames: u64,
    pub gain_db: f64,
}

impl TakeMediaSpan {
    pub fn validate(&self) -> Result<(), CompingError> {
        if self.timeline_range.is_empty() {
            return Err(CompingError::InvalidTimeRange {
                start: self.timeline_range.start,
                end: self.timeline_range.end,
            });
        }
        let duration = self.timeline_range.len();
        let source_end = self
            .source_offset
            .checked_add(duration)
            .ok_or(CompingError::TimelineOverflow)?;
        if source_end > self.source_total_frames {
            return Err(CompingError::InvalidSourceBounds {
                source_offset: self.source_offset,
                duration,
                source_total_frames: self.source_total_frames,
            });
        }
        if !self.gain_db.is_finite() || self.gain_db < MIN_GAIN_DB || self.gain_db > MAX_GAIN_DB {
            return Err(CompingError::InvalidGainDb {
                value_db: self.gain_db,
            });
        }
        Ok(())
    }

    pub fn source_position_at(&self, timeline_pos: u64) -> Option<u64> {
        if timeline_pos < self.timeline_range.start || timeline_pos > self.timeline_range.end {
            return None;
        }
        let delta = timeline_pos.checked_sub(self.timeline_range.start)?;
        self.source_offset.checked_add(delta)
    }

    pub fn head_handle_at(&self, timeline_pos: u64) -> Option<u64> {
        self.source_position_at(timeline_pos)
    }

    pub fn tail_handle_at(&self, timeline_pos: u64) -> Option<u64> {
        let src_pos = self.source_position_at(timeline_pos)?;
        self.source_total_frames.checked_sub(src_pos)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TakeLaneSpec {
    pub take_id: u32,
    pub label: String,
    pub rating: u8,
    pub muted: bool,
    pub locked: bool,
    pub color_index: u8,
    pub spans: Vec<TakeMediaSpan>,
}

impl TakeLaneSpec {
    pub fn validate(&self) -> Result<(), CompingError> {
        if self.label.trim().is_empty() {
            return Err(CompingError::EmptyTakeLabel {
                take_id: self.take_id,
            });
        }
        if self.rating > MAX_TAKE_RATING {
            return Err(CompingError::InvalidRating { value: self.rating });
        }
        if self.spans.len() > MAX_SEGMENTS_PER_LANE {
            return Err(CompingError::TooManySegments {
                take_id: self.take_id,
                count: self.spans.len(),
                limit: MAX_SEGMENTS_PER_LANE,
            });
        }
        let mut sorted: Vec<&TakeMediaSpan> = self.spans.iter().collect();
        sorted.sort_by_key(|span| (span.timeline_range.start, span.timeline_range.end));
        for span in &sorted {
            span.validate()?;
        }
        for pair in sorted.windows(2) {
            let first = pair[0];
            let second = pair[1];
            if first.timeline_range.end > second.timeline_range.start {
                return Err(CompingError::OverlappingTakeSpan {
                    take_id: self.take_id,
                    first_end: first.timeline_range.end,
                    second_start: second.timeline_range.start,
                });
            }
        }
        Ok(())
    }

    pub fn find_span_covering(&self, range: TimeRange) -> Option<&TakeMediaSpan> {
        self.spans
            .iter()
            .find(|span| span.timeline_range.covers(range))
    }

    pub fn covered_ranges_in(&self, window: TimeRange) -> Vec<TimeRange> {
        let mut clipped: Vec<TimeRange> = self
            .spans
            .iter()
            .filter_map(|span| span.timeline_range.intersection(window))
            .collect();
        merge_time_ranges(&mut clipped)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompSelection {
    pub take_id: u32,
    pub range: TimeRange,
    pub priority: u64,
    pub curve_in: CrossfadeCurve,
    pub curve_out: CrossfadeCurve,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompRegion {
    pub take_id: u32,
    pub range: TimeRange,
    pub source_start: u64,
    pub gain_db: f64,
    pub curve_in: CrossfadeCurve,
    pub curve_out: CrossfadeCurve,
    pub merged_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrossfadeSeam {
    pub boundary: u64,
    pub fade_start: u64,
    pub fade_end: u64,
    pub duration_samples: u64,
    pub from_take_id: u32,
    pub to_take_id: u32,
    pub curve: CrossfadeCurve,
    pub alignment: SeamAlignment,
    pub clipped_by_region: bool,
    pub clipped_by_handle: bool,
}

impl CrossfadeSeam {
    pub fn evaluate_gain_pair(&self, timeline_pos: u64) -> Option<(f64, f64)> {
        if self.duration_samples == 0 {
            return None;
        }
        if timeline_pos < self.fade_start || timeline_pos > self.fade_end {
            return None;
        }
        let elapsed = timeline_pos.saturating_sub(self.fade_start);
        let progress = elapsed as f64 / self.duration_samples as f64;
        Some(self.curve.gain_pair(progress))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverageGap {
    pub range: TimeRange,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoverageReport {
    pub window: TimeRange,
    pub covered_samples: u64,
    pub uncovered_samples: u64,
    pub coverage_ratio: f64,
    pub gaps: Vec<CoverageGap>,
    pub is_complete: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompingConfig {
    pub sample_rate_hz: u32,
    pub default_crossfade_ms: f64,
    pub default_curve: CrossfadeCurve,
    pub alignment: SeamAlignment,
    pub allow_handle_clipping: bool,
    pub merge_adjacent_same_take: bool,
    pub reject_muted_takes: bool,
    pub gap_policy: GapFillPolicy,
}

impl CompingConfig {
    pub fn default_48k() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            default_crossfade_ms: DEFAULT_CROSSFADE_MS,
            default_curve: CrossfadeCurve::EqualPower,
            alignment: SeamAlignment::Centered,
            allow_handle_clipping: true,
            merge_adjacent_same_take: true,
            reject_muted_takes: true,
            gap_policy: GapFillPolicy::LeaveSilence,
        }
    }

    pub fn validate(&self) -> Result<(), CompingError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(CompingError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.default_crossfade_ms.is_finite()
            || self.default_crossfade_ms < MIN_CROSSFADE_MS
            || self.default_crossfade_ms > MAX_CROSSFADE_MS
        {
            return Err(CompingError::InvalidCrossfadeDuration {
                value_ms: self.default_crossfade_ms,
            });
        }
        Ok(())
    }

    pub fn crossfade_samples(&self) -> Result<u64, CompingError> {
        self.validate()?;
        let raw = (self.default_crossfade_ms * self.sample_rate_hz as f64) / 1_000.0;
        if !raw.is_finite() || raw < 0.0 {
            return Err(CompingError::InvalidCrossfadeDuration {
                value_ms: self.default_crossfade_ms,
            });
        }
        Ok(raw.round() as u64)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompingPlan {
    pub window: TimeRange,
    pub regions: Vec<CompRegion>,
    pub seams: Vec<CrossfadeSeam>,
    pub coverage: CoverageReport,
    pub total_merged_selections: usize,
    pub active_take_ids: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq)]
struct PrioritySlice {
    range: TimeRange,
    take_id: u32,
    priority: u64,
    curve_in: CrossfadeCurve,
    curve_out: CrossfadeCurve,
}

#[derive(Clone, Debug)]
pub struct CompingProjectSpec {
    config: CompingConfig,
    takes: BTreeMap<u32, TakeLaneSpec>,
}

impl CompingProjectSpec {
    pub fn new(config: CompingConfig) -> Result<Self, CompingError> {
        config.validate()?;
        Ok(Self {
            config,
            takes: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &CompingConfig {
        &self.config
    }

    pub fn take_count(&self) -> usize {
        self.takes.len()
    }

    pub fn add_take_lane(&mut self, lane: TakeLaneSpec) -> Result<(), CompingError> {
        if self.takes.len() >= MAX_TAKE_LANES {
            return Err(CompingError::TooManyTakes {
                count: self.takes.len().saturating_add(1),
                limit: MAX_TAKE_LANES,
            });
        }
        if self.takes.contains_key(&lane.take_id) {
            return Err(CompingError::DuplicateTakeId {
                take_id: lane.take_id,
            });
        }
        lane.validate()?;
        self.takes.insert(lane.take_id, lane);
        Ok(())
    }

    pub fn get_take_lane(&self, take_id: u32) -> Option<&TakeLaneSpec> {
        self.takes.get(&take_id)
    }

    pub fn validate_all_takes(&self) -> Result<(), CompingError> {
        self.config.validate()?;
        for lane in self.takes.values() {
            lane.validate()?;
        }
        Ok(())
    }

    pub fn apply_swipe(
        &self,
        existing: &[CompSelection],
        new_selection: CompSelection,
    ) -> Result<Vec<CompSelection>, CompingError> {
        if existing.len().saturating_add(1) > MAX_COMP_SELECTIONS {
            return Err(CompingError::TooManySelections {
                count: existing.len().saturating_add(1),
                limit: MAX_COMP_SELECTIONS,
            });
        }
        self.validate_selection(&new_selection)?;
        let mut updated = Vec::with_capacity(existing.len().saturating_add(2));
        for item in existing {
            self.validate_selection(item)?;
            for rem in item.range.subtract(new_selection.range) {
                updated.push(CompSelection {
                    take_id: item.take_id,
                    range: rem,
                    priority: item.priority,
                    curve_in: item.curve_in,
                    curve_out: item.curve_out,
                });
            }
        }
        updated.push(new_selection);
        updated.sort_by_key(|item| (item.range.start, item.range.end, item.priority));
        Ok(updated)
    }

    pub fn resolve_comp(
        &self,
        window: TimeRange,
        selections: &[CompSelection],
    ) -> Result<CompingPlan, CompingError> {
        self.config.validate()?;
        if window.is_empty() {
            return Err(CompingError::InvalidTimeRange {
                start: window.start,
                end: window.end,
            });
        }
        if selections.is_empty() {
            return Err(CompingError::EmptySelectionPlan);
        }
        if selections.len() > MAX_COMP_SELECTIONS {
            return Err(CompingError::TooManySelections {
                count: selections.len(),
                limit: MAX_COMP_SELECTIONS,
            });
        }

        let mut layers: Vec<PrioritySlice> = Vec::with_capacity(selections.len());
        for sel in selections {
            self.validate_selection(sel)?;
            if let Some(clipped) = sel.range.intersection(window) {
                layers.push(PrioritySlice {
                    range: clipped,
                    take_id: sel.take_id,
                    priority: sel.priority,
                    curve_in: sel.curve_in,
                    curve_out: sel.curve_out,
                });
            }
        }

        if layers.is_empty() {
            return Err(CompingError::EmptySelectionPlan);
        }

        layers.sort_by_key(|layer| (layer.priority, layer.take_id, layer.range.start));

        let mut resolved_slices: Vec<PrioritySlice> = Vec::new();
        for incoming in layers {
            let mut next_slices: Vec<PrioritySlice> =
                Vec::with_capacity(resolved_slices.len().saturating_add(2));
            for current in resolved_slices {
                let remainders = current.range.subtract(incoming.range);
                for rem in remainders {
                    next_slices.push(PrioritySlice {
                        range: rem,
                        take_id: current.take_id,
                        priority: current.priority,
                        curve_in: current.curve_in,
                        curve_out: current.curve_out,
                    });
                }
            }
            next_slices.push(incoming);
            resolved_slices = next_slices;
        }

        resolved_slices.sort_by_key(|slice| (slice.range.start, slice.range.end, slice.priority));

        let mut regions: Vec<CompRegion> = Vec::with_capacity(resolved_slices.len());
        let mut total_merged_selections: usize = 0;

        for slice in resolved_slices {
            let lane = self
                .takes
                .get(&slice.take_id)
                .ok_or(CompingError::TakeNotFound {
                    take_id: slice.take_id,
                })?;
            let span =
                lane.find_span_covering(slice.range)
                    .ok_or(CompingError::RangeOutOfTakeBounds {
                        take_id: slice.take_id,
                        start: slice.range.start,
                        end: slice.range.end,
                    })?;
            let source_start = span.source_position_at(slice.range.start).ok_or(
                CompingError::RangeOutOfTakeBounds {
                    take_id: slice.take_id,
                    start: slice.range.start,
                    end: slice.range.end,
                },
            )?;

            if self.config.merge_adjacent_same_take
                && let Some(last) = regions.last_mut()
                && last.take_id == slice.take_id
                && last.range.end == slice.range.start
                && (last.gain_db - span.gain_db).abs() <= EPSILON_F64
                && last.source_start.saturating_add(last.range.len()) == source_start
            {
                last.range.end = slice.range.end;
                last.curve_out = slice.curve_out;
                last.merged_count = last.merged_count.saturating_add(1);
                total_merged_selections = total_merged_selections.saturating_add(1);
                continue;
            }

            regions.push(CompRegion {
                take_id: slice.take_id,
                range: slice.range,
                source_start,
                gain_db: span.gain_db,
                curve_in: slice.curve_in,
                curve_out: slice.curve_out,
                merged_count: 1,
            });
        }

        let coverage = self.compute_coverage(window, &regions)?;
        if self.config.gap_policy == GapFillPolicy::RejectOnGap
            && let Some(first_gap) = coverage.gaps.first()
        {
            return Err(CompingError::CoverageIncomplete {
                gap_start: first_gap.range.start,
                gap_end: first_gap.range.end,
            });
        }

        let seams = self.compute_seams(&regions)?;
        let mut take_set = BTreeSet::new();
        for region in &regions {
            take_set.insert(region.take_id);
        }
        let active_take_ids: Vec<u32> = take_set.into_iter().collect();

        let plan = CompingPlan {
            window,
            regions,
            seams,
            coverage,
            total_merged_selections,
            active_take_ids,
        };
        self.verify_invariants(&plan)?;
        Ok(plan)
    }

    pub fn compute_coverage(
        &self,
        window: TimeRange,
        regions: &[CompRegion],
    ) -> Result<CoverageReport, CompingError> {
        if window.is_empty() {
            return Err(CompingError::InvalidTimeRange {
                start: window.start,
                end: window.end,
            });
        }
        let mut clipped: Vec<TimeRange> = regions
            .iter()
            .filter_map(|region| region.range.intersection(window))
            .collect();
        let merged = merge_time_ranges(&mut clipped);

        let mut covered_samples: u64 = 0;
        let mut gaps: Vec<CoverageGap> = Vec::new();
        let mut cursor = window.start;

        for range in merged {
            if range.start > cursor {
                gaps.push(CoverageGap {
                    range: TimeRange {
                        start: cursor,
                        end: range.start,
                    },
                });
            }
            covered_samples = covered_samples
                .checked_add(range.len())
                .ok_or(CompingError::TimelineOverflow)?;
            cursor = range.end;
        }
        if cursor < window.end {
            gaps.push(CoverageGap {
                range: TimeRange {
                    start: cursor,
                    end: window.end,
                },
            });
        }

        let total = window.len();
        let uncovered_samples = total.saturating_sub(covered_samples);
        let coverage_ratio = if total == 0 {
            0.0
        } else {
            covered_samples as f64 / total as f64
        };
        let is_complete = gaps.is_empty();

        Ok(CoverageReport {
            window,
            covered_samples,
            uncovered_samples,
            coverage_ratio,
            gaps,
            is_complete,
        })
    }

    pub fn compute_seams(
        &self,
        regions: &[CompRegion],
    ) -> Result<Vec<CrossfadeSeam>, CompingError> {
        let requested_total = self.config.crossfade_samples()?;
        if requested_total == 0 || regions.len() < 2 {
            return Ok(Vec::new());
        }

        let mut seams: Vec<CrossfadeSeam> = Vec::new();
        for pair in regions.windows(2) {
            let left = &pair[0];
            let right = &pair[1];
            if left.range.end != right.range.start {
                continue;
            }
            let boundary = left.range.end;
            let (raw_pre, raw_post) = match self.config.alignment {
                SeamAlignment::Centered => {
                    let pre = requested_total / 2;
                    let post = requested_total.saturating_sub(pre);
                    (pre, post)
                }
                SeamAlignment::PreBoundary => (requested_total, 0),
                SeamAlignment::PostBoundary => (0, requested_total),
            };

            let left_lane = self
                .takes
                .get(&left.take_id)
                .ok_or(CompingError::TakeNotFound {
                    take_id: left.take_id,
                })?;
            let right_lane = self
                .takes
                .get(&right.take_id)
                .ok_or(CompingError::TakeNotFound {
                    take_id: right.take_id,
                })?;
            let left_span = left_lane.find_span_covering(left.range).ok_or(
                CompingError::RangeOutOfTakeBounds {
                    take_id: left.take_id,
                    start: left.range.start,
                    end: left.range.end,
                },
            )?;
            let right_span = right_lane.find_span_covering(right.range).ok_or(
                CompingError::RangeOutOfTakeBounds {
                    take_id: right.take_id,
                    start: right.range.start,
                    end: right.range.end,
                },
            )?;

            let left_region_limit = left.range.len() / 2;
            let right_region_limit = right.range.len() / 2;

            let max_pre_from_region = raw_pre.min(left_region_limit.max(if raw_post == 0 {
                left.range.len()
            } else {
                left_region_limit
            }));
            let max_post_from_region = raw_post.min(right_region_limit.max(if raw_pre == 0 {
                right.range.len()
            } else {
                right_region_limit
            }));

            let clipped_by_region =
                max_pre_from_region < raw_pre || max_post_from_region < raw_post;

            let avail_right_head = right_span.head_handle_at(boundary).unwrap_or(0);
            let avail_left_tail = left_span.tail_handle_at(boundary).unwrap_or(0);

            if !self.config.allow_handle_clipping {
                if avail_right_head < max_pre_from_region {
                    return Err(CompingError::InsufficientMediaHandle {
                        seam_position: boundary,
                        take_id: right.take_id,
                        required_samples: max_pre_from_region,
                        available_samples: avail_right_head,
                    });
                }
                if avail_left_tail < max_post_from_region {
                    return Err(CompingError::InsufficientMediaHandle {
                        seam_position: boundary,
                        take_id: left.take_id,
                        required_samples: max_post_from_region,
                        available_samples: avail_left_tail,
                    });
                }
            }

            let actual_pre = max_pre_from_region.min(avail_right_head);
            let actual_post = max_post_from_region.min(avail_left_tail);
            let clipped_by_handle =
                actual_pre < max_pre_from_region || actual_post < max_post_from_region;
            let duration_samples = actual_pre.saturating_add(actual_post);

            if duration_samples == 0 {
                continue;
            }

            let fade_start = boundary.saturating_sub(actual_pre);
            let fade_end = boundary
                .checked_add(actual_post)
                .ok_or(CompingError::TimelineOverflow)?;

            seams.push(CrossfadeSeam {
                boundary,
                fade_start,
                fade_end,
                duration_samples,
                from_take_id: left.take_id,
                to_take_id: right.take_id,
                curve: self.config.default_curve,
                alignment: self.config.alignment,
                clipped_by_region,
                clipped_by_handle,
            });
        }
        Ok(seams)
    }

    pub fn verify_invariants(&self, plan: &CompingPlan) -> Result<(), CompingError> {
        for region in &plan.regions {
            if region.range.is_empty() {
                return Err(CompingError::InvariantViolation {
                    reason: String::from("拼轨结果存在空区间片段"),
                });
            }
            if !plan.window.covers(region.range) {
                return Err(CompingError::InvariantViolation {
                    reason: String::from("拼轨片段超出目标时间窗口边界"),
                });
            }
            if region.merged_count == 0 {
                return Err(CompingError::InvariantViolation {
                    reason: String::from("拼轨片段合并计数不能为零"),
                });
            }
        }
        for pair in plan.regions.windows(2) {
            let left = &pair[0];
            let right = &pair[1];
            if left.range.end > right.range.start {
                return Err(CompingError::InvariantViolation {
                    reason: String::from("拼轨结果存在重叠区间"),
                });
            }
            if self.config.merge_adjacent_same_take
                && left.range.end == right.range.start
                && left.take_id == right.take_id
                && (left.gain_db - right.gain_db).abs() <= EPSILON_F64
                && left.source_start.saturating_add(left.range.len()) == right.source_start
            {
                return Err(CompingError::InvariantViolation {
                    reason: String::from("相邻同轨且源素材连续的片段未完成合并"),
                });
            }
        }
        for seam in &plan.seams {
            if seam.fade_start >= seam.fade_end {
                return Err(CompingError::InvariantViolation {
                    reason: String::from("交叉淡化区间起点必须小于终点"),
                });
            }
            if seam.fade_end.saturating_sub(seam.fade_start) != seam.duration_samples {
                return Err(CompingError::InvariantViolation {
                    reason: String::from("交叉淡化持续采样数与起止差值不一致"),
                });
            }
            if seam.boundary < seam.fade_start || seam.boundary > seam.fade_end {
                return Err(CompingError::InvariantViolation {
                    reason: String::from("衔接边界点未落在交叉淡化区间内"),
                });
            }
        }
        Ok(())
    }

    pub fn auto_fill_gaps(
        &self,
        window: TimeRange,
        base_selections: &[CompSelection],
    ) -> Result<Vec<CompSelection>, CompingError> {
        let mut combined: Vec<CompSelection> = base_selections.to_vec();
        let mut covered_ranges: Vec<TimeRange> = Vec::new();
        let mut next_priority: u64 = 1;

        for sel in base_selections {
            self.validate_selection(sel)?;
            next_priority = next_priority.max(sel.priority.saturating_add(1));
            if let Some(clipped) = sel.range.intersection(window) {
                covered_ranges.push(clipped);
            }
        }
        let merged_covered = merge_time_ranges(&mut covered_ranges);

        let mut gaps: Vec<TimeRange> = Vec::new();
        let mut cursor = window.start;
        for range in merged_covered {
            if range.start > cursor {
                gaps.push(TimeRange {
                    start: cursor,
                    end: range.start,
                });
            }
            cursor = range.end;
        }
        if cursor < window.end {
            gaps.push(TimeRange {
                start: cursor,
                end: window.end,
            });
        }

        if gaps.is_empty() {
            return Ok(combined);
        }

        let mut candidate_lanes: Vec<&TakeLaneSpec> = self
            .takes
            .values()
            .filter(|lane| !(self.config.reject_muted_takes && lane.muted))
            .collect();
        candidate_lanes.sort_by(|a, b| b.rating.cmp(&a.rating).then(a.take_id.cmp(&b.take_id)));

        for gap in gaps {
            let mut pending: Vec<TimeRange> = vec![gap];
            for lane in &candidate_lanes {
                let mut still_uncovered: Vec<TimeRange> = Vec::new();
                for sub in pending {
                    let lane_cov = lane.covered_ranges_in(sub);
                    let mut remainder = vec![sub];
                    for hit in lane_cov {
                        combined.push(CompSelection {
                            take_id: lane.take_id,
                            range: hit,
                            priority: next_priority,
                            curve_in: self.config.default_curve,
                            curve_out: self.config.default_curve,
                        });
                        next_priority = next_priority.saturating_add(1);
                        let mut next_remainder = Vec::new();
                        for r in remainder {
                            next_remainder.extend(r.subtract(hit));
                        }
                        remainder = next_remainder;
                    }
                    still_uncovered.extend(remainder);
                }
                pending = still_uncovered;
                if pending.is_empty() {
                    break;
                }
            }
        }

        if combined.len() > MAX_COMP_SELECTIONS {
            return Err(CompingError::TooManySelections {
                count: combined.len(),
                limit: MAX_COMP_SELECTIONS,
            });
        }
        Ok(combined)
    }

    fn validate_selection(&self, sel: &CompSelection) -> Result<(), CompingError> {
        if sel.range.is_empty() {
            return Err(CompingError::InvalidTimeRange {
                start: sel.range.start,
                end: sel.range.end,
            });
        }
        let lane = self
            .takes
            .get(&sel.take_id)
            .ok_or(CompingError::TakeNotFound {
                take_id: sel.take_id,
            })?;
        if self.config.reject_muted_takes && lane.muted {
            return Err(CompingError::MutedTakeSelected {
                take_id: sel.take_id,
            });
        }
        if lane.find_span_covering(sel.range).is_none() {
            return Err(CompingError::RangeOutOfTakeBounds {
                take_id: sel.take_id,
                start: sel.range.start,
                end: sel.range.end,
            });
        }
        Ok(())
    }
}

fn merge_time_ranges(ranges: &mut [TimeRange]) -> Vec<TimeRange> {
    if ranges.is_empty() {
        return Vec::new();
    }
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut merged: Vec<TimeRange> = Vec::with_capacity(ranges.len());
    for range in ranges.iter().copied() {
        if range.is_empty() {
            continue;
        }
        if let Some(last) = merged.last_mut()
            && last.touches_or_overlaps(range)
        {
            last.end = last.end.max(range.end);
            continue;
        }
        merged.push(range);
    }
    merged
}

#[cfg(test)]
mod tests;
