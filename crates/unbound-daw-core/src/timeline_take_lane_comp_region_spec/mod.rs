use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
}

impl CrossfadeCurve {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "线性淡化",
            Self::EqualPower => "等功率淡化",
            Self::SCurve => "S 曲线淡化",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeLane {
    pub lane_id: String,
    pub label: String,
    pub total_frames: u64,
    pub priority: u32,
    pub muted: bool,
}

impl TakeLane {
    pub fn new(
        lane_id: impl Into<String>,
        label: impl Into<String>,
        total_frames: u64,
        priority: u32,
        muted: bool,
    ) -> Self {
        Self {
            lane_id: lane_id.into(),
            label: label.into(),
            total_frames,
            priority,
            muted,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompRegion {
    pub region_id: String,
    pub lane_id: String,
    pub start_frame: u64,
    pub end_frame: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub gain_db: f64,
    pub crossfade_curve: CrossfadeCurve,
}

impl CompRegion {
    pub fn new(
        region_id: impl Into<String>,
        lane_id: impl Into<String>,
        start_frame: u64,
        end_frame: u64,
        fade_in_frames: u64,
        fade_out_frames: u64,
        gain_db: f64,
        crossfade_curve: CrossfadeCurve,
    ) -> Self {
        Self {
            region_id: region_id.into(),
            lane_id: lane_id.into(),
            start_frame,
            end_frame,
            fade_in_frames,
            fade_out_frames,
            gain_db,
            crossfade_curve,
        }
    }

    pub fn duration_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompGap {
    pub start_frame: u64,
    pub end_frame: u64,
    pub duration_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadeBoundary {
    pub left_region_id: String,
    pub right_region_id: String,
    pub boundary_frame: u64,
    pub left_fade_out_frames: u64,
    pub right_fade_in_frames: u64,
    pub effective_crossfade_frames: u64,
    pub curve_match: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompViolationKind {
    InvalidTimelineRange,
    InvalidSampleRate,
    InvalidCrossfadeBounds,
    DuplicateLaneId,
    DuplicateRegionId,
    UnknownLane,
    MutedLaneReferenced,
    InvalidRegionRange,
    RegionOutOfTimelineBounds,
    RegionExceedsLaneLength,
    OverlappingRegions,
    UncoveredGap,
    InvalidFadeLength,
    CrossfadeTooShort,
    CrossfadeTooLong,
    CrossfadeCurveMismatch,
    InvalidGainDb,
}

impl CompViolationKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::InvalidTimelineRange => "无效时间轴区间",
            Self::InvalidSampleRate => "无效采样率",
            Self::InvalidCrossfadeBounds => "无效交叉淡化边界",
            Self::DuplicateLaneId => "录制轨标识重复",
            Self::DuplicateRegionId => "拼轨区间标识重复",
            Self::UnknownLane => "引用未知录制轨",
            Self::MutedLaneReferenced => "引用已静音录制轨",
            Self::InvalidRegionRange => "无效区间范围",
            Self::RegionOutOfTimelineBounds => "区间超出时间轴范围",
            Self::RegionExceedsLaneLength => "区间超出录制轨长度",
            Self::OverlappingRegions => "拼轨区间发生重叠",
            Self::UncoveredGap => "时间轴存在未覆盖空洞",
            Self::InvalidFadeLength => "淡入淡出长度越界",
            Self::CrossfadeTooShort => "交叉淡化过短",
            Self::CrossfadeTooLong => "交叉淡化过长",
            Self::CrossfadeCurveMismatch => "交叉淡化曲线不一致",
            Self::InvalidGainDb => "增益分贝值无效",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompViolation {
    pub kind: CompViolationKind,
    pub subject_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompValidationReport {
    pub spec_id: String,
    pub valid: bool,
    pub total_timeline_frames: u64,
    pub covered_frames: u64,
    pub gap_frames: u64,
    pub coverage_ratio: f64,
    pub gaps: Vec<CompGap>,
    pub boundaries: Vec<CrossfadeBoundary>,
    pub used_lane_ids: BTreeSet<String>,
    pub violations: Vec<CompViolation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompSpecError {
    EmptyIdentifier { field: String },
    InvalidTimelineRange { start_frame: u64, end_frame: u64 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidCrossfadeBounds { min_frames: u64, max_frames: u64 },
    DuplicateLaneId { lane_id: String },
    DuplicateRegionId { region_id: String },
    ValidationFailed { count: usize },
}

impl fmt::Display for CompSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段 {field} 不能为空"),
            Self::InvalidTimelineRange {
                start_frame,
                end_frame,
            } => write!(
                f,
                "时间轴范围无效：起始帧 {start_frame} 必须小于结束帧 {end_frame}"
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz 必须大于 0")
            }
            Self::InvalidCrossfadeBounds {
                min_frames,
                max_frames,
            } => write!(
                f,
                "交叉淡化边界无效：最小帧数 {min_frames} 不能大于最大帧数 {max_frames}"
            ),
            Self::DuplicateLaneId { lane_id } => write!(f, "录制轨标识重复：{lane_id}"),
            Self::DuplicateRegionId { region_id } => write!(f, "拼轨区间标识重复：{region_id}"),
            Self::ValidationFailed { count } => {
                write!(f, "拼轨规范校验失败，共发现 {count} 项违规")
            }
        }
    }
}

impl Error for CompSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct CompSpec {
    pub spec_id: String,
    pub timeline_start_frame: u64,
    pub timeline_end_frame: u64,
    pub sample_rate_hz: u32,
    pub min_crossfade_frames: u64,
    pub max_crossfade_frames: u64,
    pub allow_gaps: bool,
    pub lanes: BTreeMap<String, TakeLane>,
    pub regions: Vec<CompRegion>,
}

impl CompSpec {
    pub fn new(
        spec_id: impl Into<String>,
        timeline_start_frame: u64,
        timeline_end_frame: u64,
        sample_rate_hz: u32,
        min_crossfade_frames: u64,
        max_crossfade_frames: u64,
        allow_gaps: bool,
    ) -> Result<Self, CompSpecError> {
        let id = spec_id.into();
        if id.trim().is_empty() {
            return Err(CompSpecError::EmptyIdentifier {
                field: "spec_id".to_string(),
            });
        }
        if timeline_start_frame >= timeline_end_frame {
            return Err(CompSpecError::InvalidTimelineRange {
                start_frame: timeline_start_frame,
                end_frame: timeline_end_frame,
            });
        }
        if sample_rate_hz == 0 {
            return Err(CompSpecError::InvalidSampleRate { sample_rate_hz });
        }
        if min_crossfade_frames > max_crossfade_frames {
            return Err(CompSpecError::InvalidCrossfadeBounds {
                min_frames: min_crossfade_frames,
                max_frames: max_crossfade_frames,
            });
        }
        Ok(Self {
            spec_id: id,
            timeline_start_frame,
            timeline_end_frame,
            sample_rate_hz,
            min_crossfade_frames,
            max_crossfade_frames,
            allow_gaps,
            lanes: BTreeMap::new(),
            regions: Vec::new(),
        })
    }

    pub fn add_lane(&mut self, lane: TakeLane) -> Result<(), CompSpecError> {
        if lane.lane_id.trim().is_empty() {
            return Err(CompSpecError::EmptyIdentifier {
                field: "lane_id".to_string(),
            });
        }
        if self.lanes.contains_key(&lane.lane_id) {
            return Err(CompSpecError::DuplicateLaneId {
                lane_id: lane.lane_id,
            });
        }
        self.lanes.insert(lane.lane_id.clone(), lane);
        Ok(())
    }

    pub fn add_region(&mut self, region: CompRegion) -> Result<(), CompSpecError> {
        if region.region_id.trim().is_empty() {
            return Err(CompSpecError::EmptyIdentifier {
                field: "region_id".to_string(),
            });
        }
        if region.lane_id.trim().is_empty() {
            return Err(CompSpecError::EmptyIdentifier {
                field: "lane_id".to_string(),
            });
        }
        if self.regions.iter().any(|r| r.region_id == region.region_id) {
            return Err(CompSpecError::DuplicateRegionId {
                region_id: region.region_id,
            });
        }
        self.regions.push(region);
        Ok(())
    }

    pub fn validate(&self) -> CompValidationReport {
        let mut violations = Vec::new();
        let mut used_lane_ids = BTreeSet::new();

        if self.timeline_start_frame >= self.timeline_end_frame {
            violations.push(CompViolation {
                kind: CompViolationKind::InvalidTimelineRange,
                subject_id: self.spec_id.clone(),
                message: format!(
                    "时间轴范围无效：{} 至 {}",
                    self.timeline_start_frame, self.timeline_end_frame
                ),
            });
        }
        if self.sample_rate_hz == 0 {
            violations.push(CompViolation {
                kind: CompViolationKind::InvalidSampleRate,
                subject_id: self.spec_id.clone(),
                message: "采样率必须大于 0 Hz".to_string(),
            });
        }
        if self.min_crossfade_frames > self.max_crossfade_frames {
            violations.push(CompViolation {
                kind: CompViolationKind::InvalidCrossfadeBounds,
                subject_id: self.spec_id.clone(),
                message: format!(
                    "最小交叉淡化帧数 {} 不能大于最大帧数 {}",
                    self.min_crossfade_frames, self.max_crossfade_frames
                ),
            });
        }

        let mut seen_region_ids = BTreeSet::new();
        for (map_key, lane) in &self.lanes {
            if map_key != &lane.lane_id {
                violations.push(CompViolation {
                    kind: CompViolationKind::DuplicateLaneId,
                    subject_id: map_key.clone(),
                    message: format!("录制轨键名 {map_key} 与内部标识 {} 不一致", lane.lane_id),
                });
            }
        }

        let mut valid_range_regions = Vec::new();
        for region in &self.regions {
            if !seen_region_ids.insert(region.region_id.clone()) {
                violations.push(CompViolation {
                    kind: CompViolationKind::DuplicateRegionId,
                    subject_id: region.region_id.clone(),
                    message: format!("检测到重复的拼轨区间标识：{}", region.region_id),
                });
            }

            if !region.gain_db.is_finite() || region.gain_db < -96.0 || region.gain_db > 12.0 {
                violations.push(CompViolation {
                    kind: CompViolationKind::InvalidGainDb,
                    subject_id: region.region_id.clone(),
                    message: format!(
                        "区间 {} 的增益 {:.2} dB 超出允许范围 [-96.0, 12.0]",
                        region.region_id, region.gain_db
                    ),
                });
            }

            match self.lanes.get(&region.lane_id) {
                None => {
                    violations.push(CompViolation {
                        kind: CompViolationKind::UnknownLane,
                        subject_id: region.region_id.clone(),
                        message: format!(
                            "区间 {} 引用了不存在的录制轨 {}",
                            region.region_id, region.lane_id
                        ),
                    });
                }
                Some(lane) => {
                    used_lane_ids.insert(lane.lane_id.clone());
                    if lane.muted {
                        violations.push(CompViolation {
                            kind: CompViolationKind::MutedLaneReferenced,
                            subject_id: region.region_id.clone(),
                            message: format!(
                                "区间 {} 引用了已静音的录制轨 {}",
                                region.region_id, lane.lane_id
                            ),
                        });
                    }
                    if region.end_frame > lane.total_frames {
                        violations.push(CompViolation {
                            kind: CompViolationKind::RegionExceedsLaneLength,
                            subject_id: region.region_id.clone(),
                            message: format!(
                                "区间 {} 结束帧 {} 超出录制轨 {} 总长度 {}",
                                region.region_id, region.end_frame, lane.lane_id, lane.total_frames
                            ),
                        });
                    }
                }
            }

            if region.start_frame >= region.end_frame {
                violations.push(CompViolation {
                    kind: CompViolationKind::InvalidRegionRange,
                    subject_id: region.region_id.clone(),
                    message: format!(
                        "区间 {} 范围无效：起始帧 {} 必须小于结束帧 {}",
                        region.region_id, region.start_frame, region.end_frame
                    ),
                });
                continue;
            }

            if region.start_frame < self.timeline_start_frame
                || region.end_frame > self.timeline_end_frame
            {
                violations.push(CompViolation {
                    kind: CompViolationKind::RegionOutOfTimelineBounds,
                    subject_id: region.region_id.clone(),
                    message: format!(
                        "区间 {} [{}..{}) 超出时间轴范围 [{}..{})",
                        region.region_id,
                        region.start_frame,
                        region.end_frame,
                        self.timeline_start_frame,
                        self.timeline_end_frame
                    ),
                });
            }

            let duration = region.duration_frames();
            let fade_sum = region.fade_in_frames.saturating_add(region.fade_out_frames);
            if fade_sum > duration {
                violations.push(CompViolation {
                    kind: CompViolationKind::InvalidFadeLength,
                    subject_id: region.region_id.clone(),
                    message: format!(
                        "区间 {} 的淡入淡出总长度 {} 超出区间长度 {}",
                        region.region_id, fade_sum, duration
                    ),
                });
            }

            valid_range_regions.push(region);
        }

        valid_range_regions.sort_by(|a, b| {
            a.start_frame
                .cmp(&b.start_frame)
                .then_with(|| a.end_frame.cmp(&b.end_frame))
                .then_with(|| a.region_id.cmp(&b.region_id))
        });

        for pair in valid_range_regions.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if right.start_frame < left.end_frame {
                violations.push(CompViolation {
                    kind: CompViolationKind::OverlappingRegions,
                    subject_id: format!("{}->{}", left.region_id, right.region_id),
                    message: format!(
                        "区间 {} [{}..{}) 与区间 {} [{}..{}) 发生重叠",
                        left.region_id,
                        left.start_frame,
                        left.end_frame,
                        right.region_id,
                        right.start_frame,
                        right.end_frame
                    ),
                });
            }
        }

        let gaps = detect_gaps(
            self.timeline_start_frame,
            self.timeline_end_frame,
            &valid_range_regions,
        );
        if !self.allow_gaps {
            for gap in &gaps {
                violations.push(CompViolation {
                    kind: CompViolationKind::UncoveredGap,
                    subject_id: format!("{}..{}", gap.start_frame, gap.end_frame),
                    message: format!(
                        "时间轴存在未覆盖空洞 [{}..{})，长度 {} 帧",
                        gap.start_frame, gap.end_frame, gap.duration_frames
                    ),
                });
            }
        }

        let boundaries = analyze_boundaries(&valid_range_regions);
        for boundary in &boundaries {
            if !boundary.curve_match {
                violations.push(CompViolation {
                    kind: CompViolationKind::CrossfadeCurveMismatch,
                    subject_id: format!(
                        "{}->{}",
                        boundary.left_region_id, boundary.right_region_id
                    ),
                    message: format!(
                        "边界 {} 处的区间 {} 与 {} 交叉淡化曲线不一致",
                        boundary.boundary_frame, boundary.left_region_id, boundary.right_region_id
                    ),
                });
            }
            if boundary.effective_crossfade_frames < self.min_crossfade_frames {
                violations.push(CompViolation {
                    kind: CompViolationKind::CrossfadeTooShort,
                    subject_id: format!(
                        "{}->{}",
                        boundary.left_region_id, boundary.right_region_id
                    ),
                    message: format!(
                        "边界 {} 的有效交叉淡化长度 {} 帧小于最小要求 {} 帧",
                        boundary.boundary_frame,
                        boundary.effective_crossfade_frames,
                        self.min_crossfade_frames
                    ),
                });
            }
            if boundary.effective_crossfade_frames > self.max_crossfade_frames {
                violations.push(CompViolation {
                    kind: CompViolationKind::CrossfadeTooLong,
                    subject_id: format!(
                        "{}->{}",
                        boundary.left_region_id, boundary.right_region_id
                    ),
                    message: format!(
                        "边界 {} 的有效交叉淡化长度 {} 帧超过最大限制 {} 帧",
                        boundary.boundary_frame,
                        boundary.effective_crossfade_frames,
                        self.max_crossfade_frames
                    ),
                });
            }
        }

        let total_timeline_frames = self
            .timeline_end_frame
            .saturating_sub(self.timeline_start_frame);
        let gap_frames: u64 = gaps
            .iter()
            .fold(0u64, |acc, g| acc.saturating_add(g.duration_frames));
        let covered_frames = total_timeline_frames.saturating_sub(gap_frames);
        let coverage_ratio = if total_timeline_frames == 0 {
            0.0
        } else {
            covered_frames as f64 / total_timeline_frames as f64
        };

        CompValidationReport {
            spec_id: self.spec_id.clone(),
            valid: violations.is_empty(),
            total_timeline_frames,
            covered_frames,
            gap_frames,
            coverage_ratio,
            gaps,
            boundaries,
            used_lane_ids,
            violations,
        }
    }

    pub fn ensure_valid(&self) -> Result<CompValidationReport, CompSpecError> {
        let report = self.validate();
        if report.valid {
            Ok(report)
        } else {
            Err(CompSpecError::ValidationFailed {
                count: report.violations.len(),
            })
        }
    }
}

pub fn detect_gaps(
    timeline_start: u64,
    timeline_end: u64,
    sorted_regions: &[&CompRegion],
) -> Vec<CompGap> {
    if timeline_start >= timeline_end {
        return Vec::new();
    }
    let mut gaps = Vec::new();
    let mut cursor = timeline_start;

    for region in sorted_regions {
        if region.end_frame <= timeline_start {
            continue;
        }
        if region.start_frame >= timeline_end {
            break;
        }
        let clamped_start = region.start_frame.max(timeline_start);
        let clamped_end = region.end_frame.min(timeline_end);
        if clamped_start > cursor {
            gaps.push(CompGap {
                start_frame: cursor,
                end_frame: clamped_start,
                duration_frames: clamped_start - cursor,
            });
        }
        if clamped_end > cursor {
            cursor = clamped_end;
        }
    }

    if cursor < timeline_end {
        gaps.push(CompGap {
            start_frame: cursor,
            end_frame: timeline_end,
            duration_frames: timeline_end - cursor,
        });
    }

    gaps
}

pub fn analyze_boundaries(sorted_regions: &[&CompRegion]) -> Vec<CrossfadeBoundary> {
    let mut boundaries = Vec::new();
    for pair in sorted_regions.windows(2) {
        let left = pair[0];
        let right = pair[1];
        if left.end_frame == right.start_frame {
            let effective = left.fade_out_frames.min(right.fade_in_frames);
            boundaries.push(CrossfadeBoundary {
                left_region_id: left.region_id.clone(),
                right_region_id: right.region_id.clone(),
                boundary_frame: left.end_frame,
                left_fade_out_frames: left.fade_out_frames,
                right_fade_in_frames: right.fade_in_frames,
                effective_crossfade_frames: effective,
                curve_match: left.crossfade_curve == right.crossfade_curve,
            });
        }
    }
    boundaries
}

pub fn build_comp_summary(report: &CompValidationReport) -> String {
    let status = if report.valid { "通过" } else { "失败" };
    format!(
        "拼轨规范 {} 校验{}：覆盖 {}/{} 帧（{:.1}%），空洞 {} 处，边界 {} 处，违规 {} 项",
        report.spec_id,
        status,
        report.covered_frames,
        report.total_timeline_frames,
        report.coverage_ratio * 100.0,
        report.gaps.len(),
        report.boundaries.len(),
        report.violations.len()
    )
}

#[cfg(test)]
mod tests;
