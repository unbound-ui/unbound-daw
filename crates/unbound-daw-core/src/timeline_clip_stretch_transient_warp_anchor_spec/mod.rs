use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const RATIO_SCALE_PPM: u64 = 1_000_000;
const DEFAULT_MIN_RATIO_PPM: u64 = 250_000;
const DEFAULT_MAX_RATIO_PPM: u64 = 4_000_000;
const DEFAULT_MIN_SEGMENT_SAMPLES: u64 = 1;
const MAX_TRANSIENT_STRENGTH_PER_MILLE: u16 = 1_000;
const START_ANCHOR_ID: u64 = 1;
const END_ANCHOR_ID: u64 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StretchRatioBounds {
    pub min_ratio_ppm: u64,
    pub max_ratio_ppm: u64,
    pub min_segment_samples: u64,
}

impl Default for StretchRatioBounds {
    fn default() -> Self {
        Self {
            min_ratio_ppm: DEFAULT_MIN_RATIO_PPM,
            max_ratio_ppm: DEFAULT_MAX_RATIO_PPM,
            min_segment_samples: DEFAULT_MIN_SEGMENT_SAMPLES,
        }
    }
}

impl StretchRatioBounds {
    pub fn new(
        min_ratio_ppm: u64,
        max_ratio_ppm: u64,
        min_segment_samples: u64,
    ) -> Result<Self, WarpAnchorError> {
        let bounds = Self {
            min_ratio_ppm,
            max_ratio_ppm,
            min_segment_samples,
        };
        bounds.validate()?;
        Ok(bounds)
    }

    pub fn ratio_scale_ppm() -> u64 {
        RATIO_SCALE_PPM
    }

    pub fn validate(&self) -> Result<(), WarpAnchorError> {
        if self.min_ratio_ppm == 0
            || self.min_ratio_ppm > RATIO_SCALE_PPM
            || self.max_ratio_ppm < RATIO_SCALE_PPM
            || self.min_ratio_ppm > self.max_ratio_ppm
            || self.min_segment_samples == 0
        {
            return Err(WarpAnchorError::InvalidStretchRatioBounds {
                min_ratio_ppm: self.min_ratio_ppm,
                max_ratio_ppm: self.max_ratio_ppm,
                min_segment_samples: self.min_segment_samples,
            });
        }
        Ok(())
    }

    pub fn compute_ratio_ppm(source_span: u64, timeline_span: u64) -> Result<u64, WarpAnchorError> {
        if source_span == 0 || timeline_span == 0 {
            return Err(WarpAnchorError::SegmentLengthBelowMinimum {
                left_anchor_id: 0,
                right_anchor_id: 0,
                span_samples: source_span.min(timeline_span),
                min_segment_samples: 1,
            });
        }
        let numerator = u128::from(timeline_span) * u128::from(RATIO_SCALE_PPM);
        let denom = u128::from(source_span);
        let rounded = (numerator + denom / 2) / denom;
        match u64::try_from(rounded) {
            Ok(val) => Ok(val),
            Err(_) => Err(WarpAnchorError::TimelineOverflow { anchor_id: 0 }),
        }
    }

    pub fn allowed_timeline_span(&self, source_span: u64) -> Result<(u64, u64), WarpAnchorError> {
        self.validate()?;
        if source_span < self.min_segment_samples {
            return Err(WarpAnchorError::SegmentSpanTooShortForBounds {
                source_span,
                min_ratio_ppm: self.min_ratio_ppm,
                max_ratio_ppm: self.max_ratio_ppm,
            });
        }
        let scale = u128::from(RATIO_SCALE_PPM);
        let min_num = u128::from(source_span) * u128::from(self.min_ratio_ppm);
        let min_ceil = (min_num + scale - 1) / scale;
        let max_num = u128::from(source_span) * u128::from(self.max_ratio_ppm);
        let max_floor = max_num / scale;
        let min_span = match u64::try_from(min_ceil) {
            Ok(v) => v.max(self.min_segment_samples),
            Err(_) => return Err(WarpAnchorError::TimelineOverflow { anchor_id: 0 }),
        };
        let max_span = match u64::try_from(max_floor) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        };
        if min_span > max_span {
            return Err(WarpAnchorError::SegmentSpanTooShortForBounds {
                source_span,
                min_ratio_ppm: self.min_ratio_ppm,
                max_ratio_ppm: self.max_ratio_ppm,
            });
        }
        Ok((min_span, max_span))
    }

    fn verify_segment_span(
        &self,
        left_anchor_id: u64,
        right_anchor_id: u64,
        source_span: u64,
        timeline_span: u64,
    ) -> Result<u64, WarpAnchorError> {
        if source_span < self.min_segment_samples {
            return Err(WarpAnchorError::SegmentLengthBelowMinimum {
                left_anchor_id,
                right_anchor_id,
                span_samples: source_span,
                min_segment_samples: self.min_segment_samples,
            });
        }
        if timeline_span < self.min_segment_samples {
            return Err(WarpAnchorError::SegmentLengthBelowMinimum {
                left_anchor_id,
                right_anchor_id,
                span_samples: timeline_span,
                min_segment_samples: self.min_segment_samples,
            });
        }
        let ratio_ppm = Self::compute_ratio_ppm(source_span, timeline_span)?;
        let lhs_min = u128::from(timeline_span) * u128::from(RATIO_SCALE_PPM);
        let rhs_min = u128::from(source_span) * u128::from(self.min_ratio_ppm);
        let rhs_max = u128::from(source_span) * u128::from(self.max_ratio_ppm);
        if lhs_min < rhs_min || lhs_min > rhs_max {
            return Err(WarpAnchorError::StretchRatioOutOfBounds {
                left_anchor_id,
                right_anchor_id,
                ratio_ppm,
                min_ratio_ppm: self.min_ratio_ppm,
                max_ratio_ppm: self.max_ratio_ppm,
            });
        }
        Ok(ratio_ppm)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransientMarker {
    pub id: u64,
    pub source_sample: u64,
    pub strength_per_mille: u16,
    pub locked: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpAnchor {
    pub id: u64,
    pub transient_id: Option<u64>,
    pub source_sample: u64,
    pub timeline_sample: u64,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpSegment {
    pub segment_index: usize,
    pub left_anchor_id: u64,
    pub right_anchor_id: u64,
    pub source_start_sample: u64,
    pub source_end_sample: u64,
    pub timeline_start_sample: u64,
    pub timeline_end_sample: u64,
    pub stretch_ratio_ppm: u64,
}

impl WarpSegment {
    pub fn source_span(&self) -> u64 {
        self.source_end_sample - self.source_start_sample
    }

    pub fn timeline_span(&self) -> u64 {
        self.timeline_end_sample - self.timeline_start_sample
    }

    pub fn stretch_ratio(&self) -> f64 {
        self.stretch_ratio_ppm as f64 / RATIO_SCALE_PPM as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorDragMode {
    LocalAdjacent,
    RippleShift,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorDragWindow {
    pub anchor_id: u64,
    pub mode: AnchorDragMode,
    pub min_timeline_sample: u64,
    pub max_timeline_sample: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorDragReport {
    pub anchor_id: u64,
    pub mode: AnchorDragMode,
    pub previous_timeline_sample: u64,
    pub applied_timeline_sample: u64,
    pub clamped: bool,
    pub delta_samples: i64,
    pub shifted_anchor_ids: Vec<u64>,
    pub recalculated_segments: Vec<WarpSegment>,
    pub diagnostic_message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampleMappingResult {
    pub query_sample: u64,
    pub mapped_sample: u64,
    pub fractional_position: f64,
    pub segment_index: usize,
    pub left_anchor_id: u64,
    pub right_anchor_id: u64,
    pub local_stretch_ratio_ppm: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpMapDiagnostic {
    pub anchor_count: usize,
    pub segment_count: usize,
    pub transient_count: usize,
    pub source_total_samples: u64,
    pub timeline_total_samples: u64,
    pub global_stretch_ratio_ppm: u64,
    pub min_local_stretch_ratio_ppm: u64,
    pub max_local_stretch_ratio_ppm: u64,
    pub pinned_anchor_ids: Vec<u64>,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WarpAnchorError {
    InvalidStretchRatioBounds {
        min_ratio_ppm: u64,
        max_ratio_ppm: u64,
        min_segment_samples: u64,
    },
    InvalidClipBoundary {
        source_start: u64,
        source_end: u64,
        timeline_start: u64,
        timeline_end: u64,
    },
    DuplicateTransientId(u64),
    DuplicateTransientPosition(u64),
    TransientOutOfSourceRange {
        transient_id: u64,
        source_sample: u64,
        source_start: u64,
        source_end: u64,
    },
    InvalidTransientStrength {
        transient_id: u64,
        strength_per_mille: u16,
    },
    TransientNotFound(u64),
    AnchorNotFound(u64),
    DuplicateAnchorId(u64),
    NonMonotonicAnchorPosition {
        anchor_id: u64,
        source_sample: u64,
        timeline_sample: u64,
    },
    BoundaryAnchorImmutable(u64),
    AnchorPinned(u64),
    StretchRatioOutOfBounds {
        left_anchor_id: u64,
        right_anchor_id: u64,
        ratio_ppm: u64,
        min_ratio_ppm: u64,
        max_ratio_ppm: u64,
    },
    SegmentLengthBelowMinimum {
        left_anchor_id: u64,
        right_anchor_id: u64,
        span_samples: u64,
        min_segment_samples: u64,
    },
    SegmentSpanTooShortForBounds {
        source_span: u64,
        min_ratio_ppm: u64,
        max_ratio_ppm: u64,
    },
    TimelineOverflow {
        anchor_id: u64,
    },
    SourceSampleOutOfRange {
        sample: u64,
        start: u64,
        end: u64,
    },
    TimelineSampleOutOfRange {
        sample: u64,
        start: u64,
        end: u64,
    },
    NoTransientWithinTolerance {
        source_sample: u64,
        tolerance_samples: u64,
    },
}

impl fmt::Display for WarpAnchorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStretchRatioBounds {
                min_ratio_ppm,
                max_ratio_ppm,
                min_segment_samples,
            } => write!(
                f,
                "非法拉伸倍率上下限配置：最小倍率 {} ppm、最大倍率 {} ppm、最小段长 {} 采样",
                min_ratio_ppm, max_ratio_ppm, min_segment_samples
            ),
            Self::InvalidClipBoundary {
                source_start,
                source_end,
                timeline_start,
                timeline_end,
            } => write!(
                f,
                "非法音频片段边界：源区间 [{}, {}]，目标时间轴区间 [{}, {}]",
                source_start, source_end, timeline_start, timeline_end
            ),
            Self::DuplicateTransientId(id) => write!(f, "瞬态标记编号重复：{}", id),
            Self::DuplicateTransientPosition(pos) => {
                write!(f, "瞬态标记源采样位置重复：{}", pos)
            }
            Self::TransientOutOfSourceRange {
                transient_id,
                source_sample,
                source_start,
                source_end,
            } => write!(
                f,
                "瞬态标记 {} 的源采样位置 {} 超出片段源区间 [{}, {}]",
                transient_id, source_sample, source_start, source_end
            ),
            Self::InvalidTransientStrength {
                transient_id,
                strength_per_mille,
            } => write!(
                f,
                "瞬态标记 {} 的强度值 {} 超出允许范围 0..=1000",
                transient_id, strength_per_mille
            ),
            Self::TransientNotFound(id) => write!(f, "未找到指定瞬态标记：{}", id),
            Self::AnchorNotFound(id) => write!(f, "未找到指定拉伸锚点：{}", id),
            Self::DuplicateAnchorId(id) => write!(f, "拉伸锚点编号重复：{}", id),
            Self::NonMonotonicAnchorPosition {
                anchor_id,
                source_sample,
                timeline_sample,
            } => write!(
                f,
                "锚点 {} 的位置破坏严格单调双射关系（源采样 {}，时间轴采样 {}）",
                anchor_id, source_sample, timeline_sample
            ),
            Self::BoundaryAnchorImmutable(id) => {
                write!(f, "边界锚点 {} 不允许执行当前修改或删除操作", id)
            }
            Self::AnchorPinned(id) => write!(f, "锚点 {} 已锁定，禁止拖动、连锁平移或删除", id),
            Self::StretchRatioOutOfBounds {
                left_anchor_id,
                right_anchor_id,
                ratio_ppm,
                min_ratio_ppm,
                max_ratio_ppm,
            } => write!(
                f,
                "锚点 {} 与 {} 之间的局部拉伸倍率 {} ppm 超出安全区间 [{}, {}] ppm",
                left_anchor_id, right_anchor_id, ratio_ppm, min_ratio_ppm, max_ratio_ppm
            ),
            Self::SegmentLengthBelowMinimum {
                left_anchor_id,
                right_anchor_id,
                span_samples,
                min_segment_samples,
            } => write!(
                f,
                "锚点 {} 与 {} 之间的段长度 {} 采样低于最小保护值 {} 采样",
                left_anchor_id, right_anchor_id, span_samples, min_segment_samples
            ),
            Self::SegmentSpanTooShortForBounds {
                source_span,
                min_ratio_ppm,
                max_ratio_ppm,
            } => write!(
                f,
                "源段长 {} 采样在倍率区间 [{}, {}] ppm 下无法构成合法目标采样区间",
                source_span, min_ratio_ppm, max_ratio_ppm
            ),
            Self::TimelineOverflow { anchor_id } => {
                write!(f, "锚点 {} 在时间轴平移或计算过程中发生数值溢出", anchor_id)
            }
            Self::SourceSampleOutOfRange { sample, start, end } => write!(
                f,
                "查询源采样位置 {} 超出片段源区间 [{}, {}]",
                sample, start, end
            ),
            Self::TimelineSampleOutOfRange { sample, start, end } => write!(
                f,
                "查询时间轴采样位置 {} 超出片段时间轴区间 [{}, {}]",
                sample, start, end
            ),
            Self::NoTransientWithinTolerance {
                source_sample,
                tolerance_samples,
            } => write!(
                f,
                "在源采样位置 {} 左右 {} 采样容差内未检测到可吸附的瞬态标记",
                source_sample, tolerance_samples
            ),
        }
    }
}

impl std::error::Error for WarpAnchorError {}

#[derive(Debug, Clone)]
pub struct ClipTransientWarpAnchorMap {
    bounds: StretchRatioBounds,
    start_anchor_id: u64,
    end_anchor_id: u64,
    transients: BTreeMap<u64, TransientMarker>,
    transient_by_source: BTreeMap<u64, u64>,
    anchors_by_id: BTreeMap<u64, WarpAnchor>,
    anchor_by_source: BTreeMap<u64, u64>,
    anchor_by_timeline: BTreeMap<u64, u64>,
    pinned_anchor_ids: BTreeSet<u64>,
}

impl ClipTransientWarpAnchorMap {
    pub fn new(
        source_start_sample: u64,
        source_end_sample: u64,
        timeline_start_sample: u64,
        timeline_end_sample: u64,
        bounds: StretchRatioBounds,
    ) -> Result<Self, WarpAnchorError> {
        bounds.validate()?;
        if source_end_sample <= source_start_sample || timeline_end_sample <= timeline_start_sample
        {
            return Err(WarpAnchorError::InvalidClipBoundary {
                source_start: source_start_sample,
                source_end: source_end_sample,
                timeline_start: timeline_start_sample,
                timeline_end: timeline_end_sample,
            });
        }
        let source_span = source_end_sample - source_start_sample;
        let timeline_span = timeline_end_sample - timeline_start_sample;
        bounds.verify_segment_span(START_ANCHOR_ID, END_ANCHOR_ID, source_span, timeline_span)?;

        let start_anchor = WarpAnchor {
            id: START_ANCHOR_ID,
            transient_id: None,
            source_sample: source_start_sample,
            timeline_sample: timeline_start_sample,
            pinned: true,
        };
        let end_anchor = WarpAnchor {
            id: END_ANCHOR_ID,
            transient_id: None,
            source_sample: source_end_sample,
            timeline_sample: timeline_end_sample,
            pinned: false,
        };

        let mut anchors_by_id = BTreeMap::new();
        anchors_by_id.insert(START_ANCHOR_ID, start_anchor);
        anchors_by_id.insert(END_ANCHOR_ID, end_anchor);

        let mut anchor_by_source = BTreeMap::new();
        anchor_by_source.insert(source_start_sample, START_ANCHOR_ID);
        anchor_by_source.insert(source_end_sample, END_ANCHOR_ID);

        let mut anchor_by_timeline = BTreeMap::new();
        anchor_by_timeline.insert(timeline_start_sample, START_ANCHOR_ID);
        anchor_by_timeline.insert(timeline_end_sample, END_ANCHOR_ID);

        let mut pinned_anchor_ids = BTreeSet::new();
        pinned_anchor_ids.insert(START_ANCHOR_ID);

        Ok(Self {
            bounds,
            start_anchor_id: START_ANCHOR_ID,
            end_anchor_id: END_ANCHOR_ID,
            transients: BTreeMap::new(),
            transient_by_source: BTreeMap::new(),
            anchors_by_id,
            anchor_by_source,
            anchor_by_timeline,
            pinned_anchor_ids,
        })
    }

    pub fn bounds(&self) -> StretchRatioBounds {
        self.bounds
    }

    pub fn start_anchor_id(&self) -> u64 {
        self.start_anchor_id
    }

    pub fn end_anchor_id(&self) -> u64 {
        self.end_anchor_id
    }

    pub fn anchor(&self, anchor_id: u64) -> Option<&WarpAnchor> {
        self.anchors_by_id.get(&anchor_id)
    }

    pub fn transients(&self) -> Vec<&TransientMarker> {
        self.transient_by_source
            .values()
            .filter_map(|id| self.transients.get(id))
            .collect()
    }

    pub fn anchors_ordered(&self) -> Vec<&WarpAnchor> {
        self.anchor_by_source
            .values()
            .filter_map(|id| self.anchors_by_id.get(id))
            .collect()
    }

    pub fn register_transient(&mut self, marker: TransientMarker) -> Result<(), WarpAnchorError> {
        if self.transients.contains_key(&marker.id) {
            return Err(WarpAnchorError::DuplicateTransientId(marker.id));
        }
        if self.transient_by_source.contains_key(&marker.source_sample) {
            return Err(WarpAnchorError::DuplicateTransientPosition(
                marker.source_sample,
            ));
        }
        if marker.strength_per_mille > MAX_TRANSIENT_STRENGTH_PER_MILLE {
            return Err(WarpAnchorError::InvalidTransientStrength {
                transient_id: marker.id,
                strength_per_mille: marker.strength_per_mille,
            });
        }
        let (source_start, source_end) = self.source_range()?;
        if marker.source_sample <= source_start || marker.source_sample >= source_end {
            return Err(WarpAnchorError::TransientOutOfSourceRange {
                transient_id: marker.id,
                source_sample: marker.source_sample,
                source_start,
                source_end,
            });
        }
        self.transient_by_source
            .insert(marker.source_sample, marker.id);
        self.transients.insert(marker.id, marker);
        Ok(())
    }

    pub fn add_anchor(
        &mut self,
        anchor_id: u64,
        source_sample: u64,
        timeline_sample: u64,
        transient_id: Option<u64>,
        pinned: bool,
    ) -> Result<Vec<WarpSegment>, WarpAnchorError> {
        if self.anchors_by_id.contains_key(&anchor_id) {
            return Err(WarpAnchorError::DuplicateAnchorId(anchor_id));
        }
        if let Some(tid) = transient_id {
            if !self.transients.contains_key(&tid) {
                return Err(WarpAnchorError::TransientNotFound(tid));
            }
        }
        if self.anchor_by_source.contains_key(&source_sample)
            || self.anchor_by_timeline.contains_key(&timeline_sample)
        {
            return Err(WarpAnchorError::NonMonotonicAnchorPosition {
                anchor_id,
                source_sample,
                timeline_sample,
            });
        }

        let left_id = match self.anchor_by_source.range(..source_sample).next_back() {
            Some((_, id)) => *id,
            None => {
                return Err(WarpAnchorError::NonMonotonicAnchorPosition {
                    anchor_id,
                    source_sample,
                    timeline_sample,
                });
            }
        };
        let right_id = match self.anchor_by_source.range(source_sample..).next() {
            Some((_, id)) => *id,
            None => {
                return Err(WarpAnchorError::NonMonotonicAnchorPosition {
                    anchor_id,
                    source_sample,
                    timeline_sample,
                });
            }
        };

        let left = match self.anchors_by_id.get(&left_id) {
            Some(a) => a.clone(),
            None => return Err(WarpAnchorError::AnchorNotFound(left_id)),
        };
        let right = match self.anchors_by_id.get(&right_id) {
            Some(a) => a.clone(),
            None => return Err(WarpAnchorError::AnchorNotFound(right_id)),
        };

        if timeline_sample <= left.timeline_sample || timeline_sample >= right.timeline_sample {
            return Err(WarpAnchorError::NonMonotonicAnchorPosition {
                anchor_id,
                source_sample,
                timeline_sample,
            });
        }

        let left_ratio = self.bounds.verify_segment_span(
            left.id,
            anchor_id,
            source_sample - left.source_sample,
            timeline_sample - left.timeline_sample,
        )?;
        let right_ratio = self.bounds.verify_segment_span(
            anchor_id,
            right.id,
            right.source_sample - source_sample,
            right.timeline_sample - timeline_sample,
        )?;

        let new_anchor = WarpAnchor {
            id: anchor_id,
            transient_id,
            source_sample,
            timeline_sample,
            pinned,
        };
        self.anchors_by_id.insert(anchor_id, new_anchor);
        self.anchor_by_source.insert(source_sample, anchor_id);
        self.anchor_by_timeline.insert(timeline_sample, anchor_id);
        if pinned {
            self.pinned_anchor_ids.insert(anchor_id);
        }

        let left_seg_idx = self.segment_index_of_left_anchor(left.id)?;
        let left_seg = WarpSegment {
            segment_index: left_seg_idx,
            left_anchor_id: left.id,
            right_anchor_id: anchor_id,
            source_start_sample: left.source_sample,
            source_end_sample: source_sample,
            timeline_start_sample: left.timeline_sample,
            timeline_end_sample: timeline_sample,
            stretch_ratio_ppm: left_ratio,
        };
        let right_seg = WarpSegment {
            segment_index: left_seg_idx + 1,
            left_anchor_id: anchor_id,
            right_anchor_id: right.id,
            source_start_sample: source_sample,
            source_end_sample: right.source_sample,
            timeline_start_sample: timeline_sample,
            timeline_end_sample: right.timeline_sample,
            stretch_ratio_ppm: right_ratio,
        };
        Ok(vec![left_seg, right_seg])
    }

    pub fn add_anchor_from_transient(
        &mut self,
        anchor_id: u64,
        transient_id: u64,
        timeline_sample: Option<u64>,
        pinned: bool,
    ) -> Result<WarpAnchor, WarpAnchorError> {
        let marker = match self.transients.get(&transient_id) {
            Some(m) => m.clone(),
            None => return Err(WarpAnchorError::TransientNotFound(transient_id)),
        };
        let target_timeline = match timeline_sample {
            Some(ts) => ts,
            None => {
                self.map_source_to_timeline(marker.source_sample)?
                    .mapped_sample
            }
        };
        self.add_anchor(
            anchor_id,
            marker.source_sample,
            target_timeline,
            Some(transient_id),
            pinned,
        )?;
        match self.anchors_by_id.get(&anchor_id) {
            Some(anchor) => Ok(anchor.clone()),
            None => Err(WarpAnchorError::AnchorNotFound(anchor_id)),
        }
    }

    pub fn snap_anchor_to_nearest_transient(
        &mut self,
        anchor_id: u64,
        tolerance_samples: u64,
    ) -> Result<u64, WarpAnchorError> {
        if anchor_id == self.start_anchor_id || anchor_id == self.end_anchor_id {
            return Err(WarpAnchorError::BoundaryAnchorImmutable(anchor_id));
        }
        let anchor = match self.anchors_by_id.get(&anchor_id) {
            Some(a) => a.clone(),
            None => return Err(WarpAnchorError::AnchorNotFound(anchor_id)),
        };
        let low = anchor.source_sample.saturating_sub(tolerance_samples);
        let high = anchor.source_sample.saturating_add(tolerance_samples);
        let mut best: Option<(u64, u64)> = None;
        for (src, tid) in self.transient_by_source.range(low..=high) {
            let dist = src.abs_diff(anchor.source_sample);
            match best {
                None => best = Some((dist, *tid)),
                Some((best_dist, best_tid)) => {
                    if dist < best_dist || (dist == best_dist && *tid < best_tid) {
                        best = Some((dist, *tid));
                    }
                }
            }
        }
        let matched_tid = match best {
            Some((_, tid)) => tid,
            None => {
                return Err(WarpAnchorError::NoTransientWithinTolerance {
                    source_sample: anchor.source_sample,
                    tolerance_samples,
                });
            }
        };
        if let Some(slot) = self.anchors_by_id.get_mut(&anchor_id) {
            slot.transient_id = Some(matched_tid);
        }
        Ok(matched_tid)
    }

    pub fn set_anchor_pinned(
        &mut self,
        anchor_id: u64,
        pinned: bool,
    ) -> Result<(), WarpAnchorError> {
        if anchor_id == self.start_anchor_id && !pinned {
            return Err(WarpAnchorError::BoundaryAnchorImmutable(anchor_id));
        }
        let anchor = match self.anchors_by_id.get_mut(&anchor_id) {
            Some(a) => a,
            None => return Err(WarpAnchorError::AnchorNotFound(anchor_id)),
        };
        anchor.pinned = pinned;
        if pinned {
            self.pinned_anchor_ids.insert(anchor_id);
        } else {
            self.pinned_anchor_ids.remove(&anchor_id);
        }
        Ok(())
    }

    pub fn remove_anchor(&mut self, anchor_id: u64) -> Result<WarpSegment, WarpAnchorError> {
        if anchor_id == self.start_anchor_id || anchor_id == self.end_anchor_id {
            return Err(WarpAnchorError::BoundaryAnchorImmutable(anchor_id));
        }
        let anchor = match self.anchors_by_id.get(&anchor_id) {
            Some(a) => a.clone(),
            None => return Err(WarpAnchorError::AnchorNotFound(anchor_id)),
        };
        if anchor.pinned {
            return Err(WarpAnchorError::AnchorPinned(anchor_id));
        }
        let (left_opt, right_opt) = self.neighbor_anchors(anchor_id)?;
        let left = match left_opt {
            Some(a) => a,
            None => return Err(WarpAnchorError::BoundaryAnchorImmutable(anchor_id)),
        };
        let right = match right_opt {
            Some(a) => a,
            None => return Err(WarpAnchorError::BoundaryAnchorImmutable(anchor_id)),
        };
        let merged_ratio = self.bounds.verify_segment_span(
            left.id,
            right.id,
            right.source_sample - left.source_sample,
            right.timeline_sample - left.timeline_sample,
        )?;
        self.anchors_by_id.remove(&anchor_id);
        self.anchor_by_source.remove(&anchor.source_sample);
        self.anchor_by_timeline.remove(&anchor.timeline_sample);
        self.pinned_anchor_ids.remove(&anchor_id);
        let seg_idx = self.segment_index_of_left_anchor(left.id)?;
        Ok(WarpSegment {
            segment_index: seg_idx,
            left_anchor_id: left.id,
            right_anchor_id: right.id,
            source_start_sample: left.source_sample,
            source_end_sample: right.source_sample,
            timeline_start_sample: left.timeline_sample,
            timeline_end_sample: right.timeline_sample,
            stretch_ratio_ppm: merged_ratio,
        })
    }

    pub fn compute_drag_window(
        &self,
        anchor_id: u64,
        mode: AnchorDragMode,
    ) -> Result<AnchorDragWindow, WarpAnchorError> {
        if anchor_id == self.start_anchor_id {
            return Err(WarpAnchorError::BoundaryAnchorImmutable(anchor_id));
        }
        let anchor = match self.anchors_by_id.get(&anchor_id) {
            Some(a) => a.clone(),
            None => return Err(WarpAnchorError::AnchorNotFound(anchor_id)),
        };
        if anchor.pinned {
            return Err(WarpAnchorError::AnchorPinned(anchor_id));
        }
        let (left_opt, right_opt) = self.neighbor_anchors(anchor_id)?;
        let left = match left_opt {
            Some(a) => a,
            None => return Err(WarpAnchorError::BoundaryAnchorImmutable(anchor_id)),
        };

        let left_source_span = anchor.source_sample - left.source_sample;
        let (left_min_span, left_max_span) = self.bounds.allowed_timeline_span(left_source_span)?;
        let left_min_t = match left.timeline_sample.checked_add(left_min_span) {
            Some(v) => v,
            None => return Err(WarpAnchorError::TimelineOverflow { anchor_id }),
        };
        let left_max_t = left.timeline_sample.saturating_add(left_max_span);

        match mode {
            AnchorDragMode::LocalAdjacent => {
                if let Some(right) = right_opt {
                    let right_source_span = right.source_sample - anchor.source_sample;
                    let (right_min_span, right_max_span) =
                        self.bounds.allowed_timeline_span(right_source_span)?;
                    let right_min_t = right.timeline_sample.saturating_sub(right_max_span);
                    let right_max_t = match right.timeline_sample.checked_sub(right_min_span) {
                        Some(v) => v,
                        None => {
                            return Err(WarpAnchorError::SegmentSpanTooShortForBounds {
                                source_span: right_source_span,
                                min_ratio_ppm: self.bounds.min_ratio_ppm,
                                max_ratio_ppm: self.bounds.max_ratio_ppm,
                            });
                        }
                    };
                    let min_t = left_min_t.max(right_min_t);
                    let max_t = left_max_t.min(right_max_t);
                    if min_t > max_t {
                        return Err(WarpAnchorError::SegmentSpanTooShortForBounds {
                            source_span: left_source_span.min(right_source_span),
                            min_ratio_ppm: self.bounds.min_ratio_ppm,
                            max_ratio_ppm: self.bounds.max_ratio_ppm,
                        });
                    }
                    Ok(AnchorDragWindow {
                        anchor_id,
                        mode,
                        min_timeline_sample: min_t,
                        max_timeline_sample: max_t,
                    })
                } else {
                    Ok(AnchorDragWindow {
                        anchor_id,
                        mode,
                        min_timeline_sample: left_min_t,
                        max_timeline_sample: left_max_t,
                    })
                }
            }
            AnchorDragMode::RippleShift => {
                let end_anchor = match self.anchors_by_id.get(&self.end_anchor_id) {
                    Some(a) => a,
                    None => return Err(WarpAnchorError::AnchorNotFound(self.end_anchor_id)),
                };
                for candidate in self.anchors_after_source(anchor.source_sample) {
                    if candidate.pinned {
                        return Err(WarpAnchorError::AnchorPinned(candidate.id));
                    }
                }
                let tail_offset = end_anchor.timeline_sample - anchor.timeline_sample;
                let max_without_overflow = u64::MAX - tail_offset;
                let max_t = left_max_t.min(max_without_overflow);
                if left_min_t > max_t {
                    return Err(WarpAnchorError::TimelineOverflow { anchor_id });
                }
                Ok(AnchorDragWindow {
                    anchor_id,
                    mode,
                    min_timeline_sample: left_min_t,
                    max_timeline_sample: max_t,
                })
            }
        }
    }

    pub fn drag_anchor(
        &mut self,
        anchor_id: u64,
        target_timeline_sample: u64,
        mode: AnchorDragMode,
        clamp_to_bounds: bool,
    ) -> Result<AnchorDragReport, WarpAnchorError> {
        let window = self.compute_drag_window(anchor_id, mode)?;
        let anchor = match self.anchors_by_id.get(&anchor_id) {
            Some(a) => a.clone(),
            None => return Err(WarpAnchorError::AnchorNotFound(anchor_id)),
        };
        let (left_opt, right_opt) = self.neighbor_anchors(anchor_id)?;
        let left = match left_opt {
            Some(a) => a,
            None => return Err(WarpAnchorError::BoundaryAnchorImmutable(anchor_id)),
        };

        let (applied_t, clamped) = if target_timeline_sample < window.min_timeline_sample
            || target_timeline_sample > window.max_timeline_sample
        {
            if clamp_to_bounds {
                (
                    target_timeline_sample
                        .clamp(window.min_timeline_sample, window.max_timeline_sample),
                    true,
                )
            } else {
                if target_timeline_sample <= left.timeline_sample {
                    return Err(WarpAnchorError::NonMonotonicAnchorPosition {
                        anchor_id,
                        source_sample: anchor.source_sample,
                        timeline_sample: target_timeline_sample,
                    });
                }
                if mode == AnchorDragMode::LocalAdjacent {
                    if let Some(right) = right_opt.as_ref() {
                        if target_timeline_sample >= right.timeline_sample {
                            return Err(WarpAnchorError::NonMonotonicAnchorPosition {
                                anchor_id,
                                source_sample: anchor.source_sample,
                                timeline_sample: target_timeline_sample,
                            });
                        }
                    }
                }
                let left_check = self.bounds.verify_segment_span(
                    left.id,
                    anchor.id,
                    anchor.source_sample - left.source_sample,
                    target_timeline_sample - left.timeline_sample,
                );
                left_check?;
                if mode == AnchorDragMode::LocalAdjacent {
                    if let Some(right) = right_opt.as_ref() {
                        self.bounds.verify_segment_span(
                            anchor.id,
                            right.id,
                            right.source_sample - anchor.source_sample,
                            right.timeline_sample - target_timeline_sample,
                        )?;
                    }
                }
                return Err(WarpAnchorError::TimelineOverflow { anchor_id });
            }
        } else {
            (target_timeline_sample, false)
        };

        let delta_i128 = i128::from(applied_t) - i128::from(anchor.timeline_sample);
        let delta_samples = match i64::try_from(delta_i128) {
            Ok(d) => d,
            Err(_) => return Err(WarpAnchorError::TimelineOverflow { anchor_id }),
        };

        let mut shifted_anchor_ids = Vec::new();
        match mode {
            AnchorDragMode::LocalAdjacent => {
                self.anchor_by_timeline.remove(&anchor.timeline_sample);
                if let Some(slot) = self.anchors_by_id.get_mut(&anchor_id) {
                    slot.timeline_sample = applied_t;
                }
                self.anchor_by_timeline.insert(applied_t, anchor_id);
            }
            AnchorDragMode::RippleShift => {
                let tail_ids: Vec<u64> = self
                    .anchor_by_source
                    .range(anchor.source_sample..)
                    .map(|(_, id)| *id)
                    .collect();
                let mut updated_pairs = Vec::with_capacity(tail_ids.len());
                for tid in &tail_ids {
                    let existing = match self.anchors_by_id.get(tid) {
                        Some(a) => a.timeline_sample,
                        None => return Err(WarpAnchorError::AnchorNotFound(*tid)),
                    };
                    let new_pos_i128 = i128::from(existing) + delta_i128;
                    let new_pos = match u64::try_from(new_pos_i128) {
                        Ok(v) => v,
                        Err(_) => {
                            return Err(WarpAnchorError::TimelineOverflow { anchor_id: *tid });
                        }
                    };
                    updated_pairs.push((*tid, existing, new_pos));
                }
                for (_, old_pos, _) in &updated_pairs {
                    self.anchor_by_timeline.remove(old_pos);
                }
                for (tid, _, new_pos) in &updated_pairs {
                    if let Some(slot) = self.anchors_by_id.get_mut(tid) {
                        slot.timeline_sample = *new_pos;
                    }
                    self.anchor_by_timeline.insert(*new_pos, *tid);
                    if *tid != anchor_id {
                        shifted_anchor_ids.push(*tid);
                    }
                }
            }
        }

        let left_seg_idx = self.segment_index_of_left_anchor(left.id)?;
        let updated_anchor = match self.anchors_by_id.get(&anchor_id) {
            Some(a) => a.clone(),
            None => return Err(WarpAnchorError::AnchorNotFound(anchor_id)),
        };
        let left_ratio = self.bounds.verify_segment_span(
            left.id,
            updated_anchor.id,
            updated_anchor.source_sample - left.source_sample,
            updated_anchor.timeline_sample - left.timeline_sample,
        )?;
        let mut recalculated_segments = vec![WarpSegment {
            segment_index: left_seg_idx,
            left_anchor_id: left.id,
            right_anchor_id: updated_anchor.id,
            source_start_sample: left.source_sample,
            source_end_sample: updated_anchor.source_sample,
            timeline_start_sample: left.timeline_sample,
            timeline_end_sample: updated_anchor.timeline_sample,
            stretch_ratio_ppm: left_ratio,
        }];

        if mode == AnchorDragMode::LocalAdjacent {
            if let Some(right) = right_opt {
                let right_ratio = self.bounds.verify_segment_span(
                    updated_anchor.id,
                    right.id,
                    right.source_sample - updated_anchor.source_sample,
                    right.timeline_sample - updated_anchor.timeline_sample,
                )?;
                recalculated_segments.push(WarpSegment {
                    segment_index: left_seg_idx + 1,
                    left_anchor_id: updated_anchor.id,
                    right_anchor_id: right.id,
                    source_start_sample: updated_anchor.source_sample,
                    source_end_sample: right.source_sample,
                    timeline_start_sample: updated_anchor.timeline_sample,
                    timeline_end_sample: right.timeline_sample,
                    stretch_ratio_ppm: right_ratio,
                });
            }
        }

        let mode_label = match mode {
            AnchorDragMode::LocalAdjacent => "仅相邻段弹性重算",
            AnchorDragMode::RippleShift => "连锁平移重算",
        };
        let clamp_note = if clamped {
            "（已钳位至合法拉伸倍率边界）"
        } else {
            ""
        };
        let diagnostic_message = format!(
            "锚点 {} 执行{}：时间轴由 {} 移动至 {}（偏移 {} 采样），重算 {} 段，连带平移 {} 个后续锚点{}",
            anchor_id,
            mode_label,
            anchor.timeline_sample,
            applied_t,
            delta_samples,
            recalculated_segments.len(),
            shifted_anchor_ids.len(),
            clamp_note
        );

        Ok(AnchorDragReport {
            anchor_id,
            mode,
            previous_timeline_sample: anchor.timeline_sample,
            applied_timeline_sample: applied_t,
            clamped,
            delta_samples,
            shifted_anchor_ids,
            recalculated_segments,
            diagnostic_message,
        })
    }

    pub fn segments(&self) -> Result<Vec<WarpSegment>, WarpAnchorError> {
        let ordered = self.anchors_ordered();
        let mut result = Vec::with_capacity(ordered.len().saturating_sub(1));
        for idx in 0..ordered.len().saturating_sub(1) {
            let left = ordered[idx];
            let right = ordered[idx + 1];
            if right.source_sample <= left.source_sample
                || right.timeline_sample <= left.timeline_sample
            {
                return Err(WarpAnchorError::NonMonotonicAnchorPosition {
                    anchor_id: right.id,
                    source_sample: right.source_sample,
                    timeline_sample: right.timeline_sample,
                });
            }
            let ratio = self.bounds.verify_segment_span(
                left.id,
                right.id,
                right.source_sample - left.source_sample,
                right.timeline_sample - left.timeline_sample,
            )?;
            result.push(WarpSegment {
                segment_index: idx,
                left_anchor_id: left.id,
                right_anchor_id: right.id,
                source_start_sample: left.source_sample,
                source_end_sample: right.source_sample,
                timeline_start_sample: left.timeline_sample,
                timeline_end_sample: right.timeline_sample,
                stretch_ratio_ppm: ratio,
            });
        }
        Ok(result)
    }

    pub fn map_source_to_timeline(
        &self,
        source_sample: u64,
    ) -> Result<SampleMappingResult, WarpAnchorError> {
        let (start, end) = self.source_range()?;
        if source_sample < start || source_sample > end {
            return Err(WarpAnchorError::SourceSampleOutOfRange {
                sample: source_sample,
                start,
                end,
            });
        }
        let (left_id, right_id, seg_idx) = self.locate_segment_by_source(source_sample)?;
        let left = match self.anchors_by_id.get(&left_id) {
            Some(a) => a,
            None => return Err(WarpAnchorError::AnchorNotFound(left_id)),
        };
        let right = match self.anchors_by_id.get(&right_id) {
            Some(a) => a,
            None => return Err(WarpAnchorError::AnchorNotFound(right_id)),
        };
        let src_span = right.source_sample - left.source_sample;
        let tl_span = right.timeline_sample - left.timeline_sample;
        let offset = source_sample - left.source_sample;
        let ratio_ppm = StretchRatioBounds::compute_ratio_ppm(src_span, tl_span)?;
        let scaled = u128::from(offset) * u128::from(tl_span);
        let denom = u128::from(src_span);
        let rounded_offset = (scaled + denom / 2) / denom;
        let mapped_sample = match u64::try_from(rounded_offset) {
            Ok(delta) => left.timeline_sample + delta,
            Err(_) => {
                return Err(WarpAnchorError::TimelineOverflow { anchor_id: left_id });
            }
        };
        let fractional_position =
            left.timeline_sample as f64 + (offset as f64 * tl_span as f64) / (src_span as f64);
        Ok(SampleMappingResult {
            query_sample: source_sample,
            mapped_sample,
            fractional_position,
            segment_index: seg_idx,
            left_anchor_id: left_id,
            right_anchor_id: right_id,
            local_stretch_ratio_ppm: ratio_ppm,
        })
    }

    pub fn map_timeline_to_source(
        &self,
        timeline_sample: u64,
    ) -> Result<SampleMappingResult, WarpAnchorError> {
        let (start, end) = self.timeline_range()?;
        if timeline_sample < start || timeline_sample > end {
            return Err(WarpAnchorError::TimelineSampleOutOfRange {
                sample: timeline_sample,
                start,
                end,
            });
        }
        let (left_id, right_id, seg_idx) = self.locate_segment_by_timeline(timeline_sample)?;
        let left = match self.anchors_by_id.get(&left_id) {
            Some(a) => a,
            None => return Err(WarpAnchorError::AnchorNotFound(left_id)),
        };
        let right = match self.anchors_by_id.get(&right_id) {
            Some(a) => a,
            None => return Err(WarpAnchorError::AnchorNotFound(right_id)),
        };
        let src_span = right.source_sample - left.source_sample;
        let tl_span = right.timeline_sample - left.timeline_sample;
        let offset = timeline_sample - left.timeline_sample;
        let ratio_ppm = StretchRatioBounds::compute_ratio_ppm(src_span, tl_span)?;
        let scaled = u128::from(offset) * u128::from(src_span);
        let denom = u128::from(tl_span);
        let rounded_offset = (scaled + denom / 2) / denom;
        let mapped_sample = match u64::try_from(rounded_offset) {
            Ok(delta) => left.source_sample + delta,
            Err(_) => {
                return Err(WarpAnchorError::TimelineOverflow { anchor_id: left_id });
            }
        };
        let fractional_position =
            left.source_sample as f64 + (offset as f64 * src_span as f64) / (tl_span as f64);
        Ok(SampleMappingResult {
            query_sample: timeline_sample,
            mapped_sample,
            fractional_position,
            segment_index: seg_idx,
            left_anchor_id: left_id,
            right_anchor_id: right_id,
            local_stretch_ratio_ppm: ratio_ppm,
        })
    }

    pub fn verify_bijection_invariants(&self) -> Result<(), WarpAnchorError> {
        let _ = self.segments()?;
        let source_ids: Vec<u64> = self.anchor_by_source.values().copied().collect();
        let timeline_ids: Vec<u64> = self.anchor_by_timeline.values().copied().collect();
        if source_ids != timeline_ids {
            return Err(WarpAnchorError::NonMonotonicAnchorPosition {
                anchor_id: self.start_anchor_id,
                source_sample: 0,
                timeline_sample: 0,
            });
        }
        Ok(())
    }

    pub fn diagnostic_snapshot(&self) -> Result<WarpMapDiagnostic, WarpAnchorError> {
        let segs = self.segments()?;
        let (src_start, src_end) = self.source_range()?;
        let (tl_start, tl_end) = self.timeline_range()?;
        let source_total_samples = src_end - src_start;
        let timeline_total_samples = tl_end - tl_start;
        let global_stretch_ratio_ppm =
            StretchRatioBounds::compute_ratio_ppm(source_total_samples, timeline_total_samples)?;
        let mut min_local = u64::MAX;
        let mut max_local = 0;
        for seg in &segs {
            min_local = min_local.min(seg.stretch_ratio_ppm);
            max_local = max_local.max(seg.stretch_ratio_ppm);
        }
        let pinned_anchor_ids: Vec<u64> = self.pinned_anchor_ids.iter().copied().collect();
        let summary = format!(
            "锚点 {} 个、分段 {} 个、瞬态标记 {} 个；全局拉伸倍率 {} ppm（局部范围 {}..={} ppm）",
            self.anchors_by_id.len(),
            segs.len(),
            self.transients.len(),
            global_stretch_ratio_ppm,
            min_local,
            max_local
        );
        Ok(WarpMapDiagnostic {
            anchor_count: self.anchors_by_id.len(),
            segment_count: segs.len(),
            transient_count: self.transients.len(),
            source_total_samples,
            timeline_total_samples,
            global_stretch_ratio_ppm,
            min_local_stretch_ratio_ppm: min_local,
            max_local_stretch_ratio_ppm: max_local,
            pinned_anchor_ids,
            summary,
        })
    }

    fn source_range(&self) -> Result<(u64, u64), WarpAnchorError> {
        let start = match self.anchors_by_id.get(&self.start_anchor_id) {
            Some(a) => a.source_sample,
            None => return Err(WarpAnchorError::AnchorNotFound(self.start_anchor_id)),
        };
        let end = match self.anchors_by_id.get(&self.end_anchor_id) {
            Some(a) => a.source_sample,
            None => return Err(WarpAnchorError::AnchorNotFound(self.end_anchor_id)),
        };
        Ok((start, end))
    }

    fn timeline_range(&self) -> Result<(u64, u64), WarpAnchorError> {
        let start = match self.anchors_by_id.get(&self.start_anchor_id) {
            Some(a) => a.timeline_sample,
            None => return Err(WarpAnchorError::AnchorNotFound(self.start_anchor_id)),
        };
        let end = match self.anchors_by_id.get(&self.end_anchor_id) {
            Some(a) => a.timeline_sample,
            None => return Err(WarpAnchorError::AnchorNotFound(self.end_anchor_id)),
        };
        Ok((start, end))
    }

    fn neighbor_anchors(
        &self,
        anchor_id: u64,
    ) -> Result<(Option<WarpAnchor>, Option<WarpAnchor>), WarpAnchorError> {
        let anchor = match self.anchors_by_id.get(&anchor_id) {
            Some(a) => a,
            None => return Err(WarpAnchorError::AnchorNotFound(anchor_id)),
        };
        let left = self
            .anchor_by_source
            .range(..anchor.source_sample)
            .next_back()
            .and_then(|(_, id)| self.anchors_by_id.get(id).cloned());
        let right = self
            .anchor_by_source
            .range((
                std::ops::Bound::Excluded(anchor.source_sample),
                std::ops::Bound::Unbounded,
            ))
            .next()
            .and_then(|(_, id)| self.anchors_by_id.get(id).cloned());
        Ok((left, right))
    }

    fn anchors_after_source(&self, source_sample: u64) -> Vec<&WarpAnchor> {
        self.anchor_by_source
            .range((
                std::ops::Bound::Excluded(source_sample),
                std::ops::Bound::Unbounded,
            ))
            .filter_map(|(_, id)| self.anchors_by_id.get(id))
            .collect()
    }

    fn segment_index_of_left_anchor(&self, left_anchor_id: u64) -> Result<usize, WarpAnchorError> {
        for (idx, (_, id)) in self.anchor_by_source.iter().enumerate() {
            if *id == left_anchor_id {
                return Ok(idx);
            }
        }
        Err(WarpAnchorError::AnchorNotFound(left_anchor_id))
    }

    fn locate_segment_by_source(
        &self,
        source_sample: u64,
    ) -> Result<(u64, u64, usize), WarpAnchorError> {
        let left_pair = self.anchor_by_source.range(..=source_sample).next_back();
        let (left_src, left_id) = match left_pair {
            Some((s, id)) => (*s, *id),
            None => {
                let (start, end) = self.source_range()?;
                return Err(WarpAnchorError::SourceSampleOutOfRange {
                    sample: source_sample,
                    start,
                    end,
                });
            }
        };
        if left_id == self.end_anchor_id {
            let prev_pair = self.anchor_by_source.range(..left_src).next_back();
            match prev_pair {
                Some((_, prev_id)) => {
                    let idx = self.segment_index_of_left_anchor(*prev_id)?;
                    return Ok((*prev_id, left_id, idx));
                }
                None => return Err(WarpAnchorError::AnchorNotFound(self.start_anchor_id)),
            }
        }
        let right_pair = self
            .anchor_by_source
            .range((
                std::ops::Bound::Excluded(left_src),
                std::ops::Bound::Unbounded,
            ))
            .next();
        match right_pair {
            Some((_, right_id)) => {
                let idx = self.segment_index_of_left_anchor(left_id)?;
                Ok((left_id, *right_id, idx))
            }
            None => Err(WarpAnchorError::AnchorNotFound(self.end_anchor_id)),
        }
    }

    fn locate_segment_by_timeline(
        &self,
        timeline_sample: u64,
    ) -> Result<(u64, u64, usize), WarpAnchorError> {
        let left_pair = self
            .anchor_by_timeline
            .range(..=timeline_sample)
            .next_back();
        let (left_tl, left_id) = match left_pair {
            Some((t, id)) => (*t, *id),
            None => {
                let (start, end) = self.timeline_range()?;
                return Err(WarpAnchorError::TimelineSampleOutOfRange {
                    sample: timeline_sample,
                    start,
                    end,
                });
            }
        };
        if left_id == self.end_anchor_id {
            let prev_pair = self.anchor_by_timeline.range(..left_tl).next_back();
            match prev_pair {
                Some((_, prev_id)) => {
                    let idx = self.segment_index_of_left_anchor(*prev_id)?;
                    return Ok((*prev_id, left_id, idx));
                }
                None => return Err(WarpAnchorError::AnchorNotFound(self.start_anchor_id)),
            }
        }
        let right_pair = self
            .anchor_by_timeline
            .range((
                std::ops::Bound::Excluded(left_tl),
                std::ops::Bound::Unbounded,
            ))
            .next();
        match right_pair {
            Some((_, right_id)) => {
                let idx = self.segment_index_of_left_anchor(left_id)?;
                Ok((left_id, *right_id, idx))
            }
            None => Err(WarpAnchorError::AnchorNotFound(self.end_anchor_id)),
        }
    }
}

#[cfg(test)]
mod tests;
