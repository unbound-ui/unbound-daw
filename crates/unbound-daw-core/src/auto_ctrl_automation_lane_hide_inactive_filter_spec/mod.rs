use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_LANES_PER_TRACK: usize = 512;
const MAX_PREVIEW_BUCKETS: usize = 1024;
const DEFAULT_EXPANDED_HEIGHT_PX: u32 = 88;
const DEFAULT_COLLAPSED_HEIGHT_PX: u32 = 24;
const DEFAULT_PREVIEW_BUCKETS: usize = 32;
const DEFAULT_MIN_DELTA_FOR_WRITTEN: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum LaneHideInactiveFilterError {
    EmptyTrackId,
    EmptyLaneId,
    DuplicateLaneId(String),
    InvalidValueRange { lane_id: String, min: f64, max: f64 },
    InvalidSampleValue { lane_id: String, value: f64 },
    InvalidBucketCount(usize),
    InvalidTimeSpan { start_tick: u64, end_tick: u64 },
    InvalidLaneHeight { expanded: u32, collapsed: u32 },
    InvalidMinDelta(f64),
    TooManyLanes { count: usize, max: usize },
    EmptySearchKeyword,
}

impl fmt::Display for LaneHideInactiveFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackId => write!(f, "轨道编号不能为空"),
            Self::EmptyLaneId => write!(f, "包络轨编号不能为空"),
            Self::DuplicateLaneId(id) => write!(f, "存在重复的包络轨编号：{}", id),
            Self::InvalidValueRange { lane_id, min, max } => {
                write!(
                    f,
                    "包络轨 {} 的数值范围非法：最小值 {} 必须小于最大值 {}",
                    lane_id, min, max
                )
            }
            Self::InvalidSampleValue { lane_id, value } => {
                write!(f, "包络轨 {} 包含非有限采样值：{}", lane_id, value)
            }
            Self::InvalidBucketCount(count) => {
                write!(
                    f,
                    "折叠预览分桶数量非法：{}，必须在 1 至 {} 之间",
                    count, MAX_PREVIEW_BUCKETS
                )
            }
            Self::InvalidTimeSpan {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "时间范围非法：起始刻度 {} 必须小于结束刻度 {}",
                    start_tick, end_tick
                )
            }
            Self::InvalidLaneHeight {
                expanded,
                collapsed,
            } => {
                write!(
                    f,
                    "包络轨高度配置非法：展开高度 {}，折叠高度 {}",
                    expanded, collapsed
                )
            }
            Self::InvalidMinDelta(delta) => {
                write!(f, "判定已写参数的最小偏差阈值非法：{}", delta)
            }
            Self::TooManyLanes { count, max } => {
                write!(f, "单轨包络数量超出上限：{} / {}", count, max)
            }
            Self::EmptySearchKeyword => write!(f, "筛选关键字不能为空白字符串"),
        }
    }
}

impl Error for LaneHideInactiveFilterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationParamCategory {
    Volume,
    Pan,
    Mute,
    Send,
    PluginParam,
    MidiCc,
    PitchBend,
    Tempo,
}

impl AutomationParamCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Volume => "音量",
            Self::Pan => "声像",
            Self::Mute => "静音",
            Self::Send => "发送",
            Self::PluginParam => "插件参数",
            Self::MidiCc => "控制变化",
            Self::PitchBend => "弯音",
            Self::Tempo => "速度",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaneActivityState {
    ActiveWithPoints,
    LatchedModified,
    ActiveArmedOnly,
    MutedBypassed,
    HiddenDefault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InactiveFilterMode {
    ShowAll,
    HideInactive,
    WrittenOnly,
    PinnedAndWritten,
    ActiveInRange { start_tick: u64, end_tick: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneSortPolicy {
    WrittenFirstThenCategory,
    WrittenFirstThenName,
    WrittenFirstThenOrder,
    LastModifiedDesc,
    OriginalOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneFoldMode {
    Expanded,
    CollapsedOverlay,
    CollapsedMinMaxBand,
    CollapsedHidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneAggregationStrategy {
    MinMaxEnvelope,
    MeanWeighted,
    PeakAbsolute,
    DominantValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneVisibilityReason {
    VisibleHasPoints,
    VisiblePinned,
    VisibleArmed,
    VisibleInRange,
    VisibleAlwaysShow,
    HiddenInactive,
    HiddenMutedOrBypassed,
    HiddenCategoryFiltered,
    HiddenKeywordMismatch,
    HiddenTrackFolded,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLanePoint {
    pub tick: u64,
    pub value: f64,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLaneEntry {
    pub lane_id: String,
    pub track_id: String,
    pub param_name: String,
    pub category: AutomationParamCategory,
    pub display_order: usize,
    pub pinned: bool,
    pub armed_or_touched: bool,
    pub muted: bool,
    pub bypassed: bool,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub last_modified_tick: Option<u64>,
    pub points: Vec<AutomationLanePoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneFilterPolicyConfig {
    pub filter_mode: InactiveFilterMode,
    pub sort_policy: LaneSortPolicy,
    pub fold_mode: LaneFoldMode,
    pub aggregation_strategy: LaneAggregationStrategy,
    pub hide_muted_lanes: bool,
    pub hide_bypassed_lanes: bool,
    pub always_pin_volume_and_pan: bool,
    pub pinned_lane_ids: BTreeSet<String>,
    pub category_whitelist: BTreeSet<AutomationParamCategory>,
    pub search_keyword: Option<String>,
    pub collapsed_preview_buckets: usize,
    pub expanded_height_px: u32,
    pub collapsed_height_px: u32,
    pub min_delta_for_written: f64,
}

impl Default for LaneFilterPolicyConfig {
    fn default() -> Self {
        Self {
            filter_mode: InactiveFilterMode::HideInactive,
            sort_policy: LaneSortPolicy::WrittenFirstThenCategory,
            fold_mode: LaneFoldMode::Expanded,
            aggregation_strategy: LaneAggregationStrategy::MinMaxEnvelope,
            hide_muted_lanes: false,
            hide_bypassed_lanes: false,
            always_pin_volume_and_pan: true,
            pinned_lane_ids: BTreeSet::new(),
            category_whitelist: BTreeSet::new(),
            search_keyword: None,
            collapsed_preview_buckets: DEFAULT_PREVIEW_BUCKETS,
            expanded_height_px: DEFAULT_EXPANDED_HEIGHT_PX,
            collapsed_height_px: DEFAULT_COLLAPSED_HEIGHT_PX,
            min_delta_for_written: DEFAULT_MIN_DELTA_FOR_WRITTEN,
        }
    }
}

impl LaneFilterPolicyConfig {
    pub fn validate(&self) -> Result<(), LaneHideInactiveFilterError> {
        if self.collapsed_preview_buckets == 0
            || self.collapsed_preview_buckets > MAX_PREVIEW_BUCKETS
        {
            return Err(LaneHideInactiveFilterError::InvalidBucketCount(
                self.collapsed_preview_buckets,
            ));
        }
        if self.expanded_height_px == 0
            || self.collapsed_height_px == 0
            || self.collapsed_height_px > self.expanded_height_px
        {
            return Err(LaneHideInactiveFilterError::InvalidLaneHeight {
                expanded: self.expanded_height_px,
                collapsed: self.collapsed_height_px,
            });
        }
        if !self.min_delta_for_written.is_finite() || self.min_delta_for_written < 0.0 {
            return Err(LaneHideInactiveFilterError::InvalidMinDelta(
                self.min_delta_for_written,
            ));
        }
        if let InactiveFilterMode::ActiveInRange {
            start_tick,
            end_tick,
        } = self.filter_mode
            && start_tick >= end_tick
        {
            return Err(LaneHideInactiveFilterError::InvalidTimeSpan {
                start_tick,
                end_tick,
            });
        }
        if let Some(keyword) = &self.search_keyword
            && keyword.trim().is_empty()
        {
            return Err(LaneHideInactiveFilterError::EmptySearchKeyword);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilteredLaneDescriptor {
    pub lane_id: String,
    pub param_name: String,
    pub category: AutomationParamCategory,
    pub original_order: usize,
    pub sorted_rank: usize,
    pub visible: bool,
    pub is_written: bool,
    pub is_pinned_effective: bool,
    pub activity_state: LaneActivityState,
    pub point_count: usize,
    pub effective_height_px: u32,
    pub visibility_reason: LaneVisibilityReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollapsedPreviewBucket {
    pub bucket_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub min_normalized: f64,
    pub max_normalized: f64,
    pub mean_normalized: f64,
    pub peak_abs_deviation: f64,
    pub active_lane_count: usize,
    pub total_point_count: usize,
    pub dominant_lane_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CollapsedTrackPreview {
    pub track_id: String,
    pub fold_mode: LaneFoldMode,
    pub aggregation_strategy: LaneAggregationStrategy,
    pub start_tick: u64,
    pub end_tick: u64,
    pub bucket_count: usize,
    pub contributing_lane_ids: Vec<String>,
    pub global_min_normalized: f64,
    pub global_max_normalized: f64,
    pub buckets: Vec<CollapsedPreviewBucket>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneFilterSummaryStats {
    pub total_lanes: usize,
    pub visible_lanes: usize,
    pub hidden_lanes: usize,
    pub written_lanes: usize,
    pub inactive_lanes: usize,
    pub pinned_effective_lanes: usize,
    pub muted_or_bypassed_lanes: usize,
    pub total_points_visible: usize,
    pub total_height_px: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneFilterPlan {
    pub track_id: String,
    pub ordered_lanes: Vec<FilteredLaneDescriptor>,
    pub visible_lane_ids: Vec<String>,
    pub hidden_lane_ids: Vec<String>,
    pub stats: LaneFilterSummaryStats,
    pub collapsed_preview: Option<CollapsedTrackPreview>,
    pub category_counts: BTreeMap<AutomationParamCategory, usize>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct AutomationLaneFilterEngine;

impl AutomationLaneFilterEngine {
    pub fn new() -> Self {
        Self
    }

    pub fn validate_lanes(
        track_id: &str,
        lanes: &[AutomationLaneEntry],
    ) -> Result<(), LaneHideInactiveFilterError> {
        if track_id.trim().is_empty() {
            return Err(LaneHideInactiveFilterError::EmptyTrackId);
        }
        if lanes.len() > MAX_LANES_PER_TRACK {
            return Err(LaneHideInactiveFilterError::TooManyLanes {
                count: lanes.len(),
                max: MAX_LANES_PER_TRACK,
            });
        }
        let mut seen_ids = BTreeSet::new();
        for lane in lanes {
            if lane.lane_id.trim().is_empty() {
                return Err(LaneHideInactiveFilterError::EmptyLaneId);
            }
            if !seen_ids.insert(lane.lane_id.as_str()) {
                return Err(LaneHideInactiveFilterError::DuplicateLaneId(
                    lane.lane_id.clone(),
                ));
            }
            if !lane.min_value.is_finite()
                || !lane.max_value.is_finite()
                || lane.min_value >= lane.max_value
            {
                return Err(LaneHideInactiveFilterError::InvalidValueRange {
                    lane_id: lane.lane_id.clone(),
                    min: lane.min_value,
                    max: lane.max_value,
                });
            }
            if !lane.default_value.is_finite() {
                return Err(LaneHideInactiveFilterError::InvalidSampleValue {
                    lane_id: lane.lane_id.clone(),
                    value: lane.default_value,
                });
            }
            for point in &lane.points {
                if !point.value.is_finite() {
                    return Err(LaneHideInactiveFilterError::InvalidSampleValue {
                        lane_id: lane.lane_id.clone(),
                        value: point.value,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn is_lane_written(entry: &AutomationLaneEntry, min_delta: f64) -> bool {
        if entry.points.is_empty() {
            return false;
        }
        if entry.points.len() >= 2 {
            let first = entry.points[0].value;
            if entry
                .points
                .iter()
                .any(|p| (p.value - first).abs() > min_delta)
            {
                return true;
            }
        }
        entry
            .points
            .iter()
            .any(|p| (p.value - entry.default_value).abs() > min_delta)
    }

    pub fn classify_activity(entry: &AutomationLaneEntry, min_delta: f64) -> LaneActivityState {
        if entry.muted || entry.bypassed {
            return LaneActivityState::MutedBypassed;
        }
        if Self::is_lane_written(entry, min_delta) {
            return LaneActivityState::ActiveWithPoints;
        }
        if !entry.points.is_empty() {
            return LaneActivityState::LatchedModified;
        }
        if entry.armed_or_touched {
            return LaneActivityState::ActiveArmedOnly;
        }
        LaneActivityState::HiddenDefault
    }

    pub fn has_points_in_range(
        entry: &AutomationLaneEntry,
        start_tick: u64,
        end_tick: u64,
    ) -> bool {
        entry
            .points
            .iter()
            .any(|p| p.tick >= start_tick && p.tick < end_tick)
    }

    pub fn normalize_value(entry: &AutomationLaneEntry, value: f64) -> f64 {
        let span = entry.max_value - entry.min_value;
        if span <= 0.0 || !span.is_finite() {
            return 0.0;
        }
        ((value - entry.min_value) / span).clamp(0.0, 1.0)
    }

    fn is_effective_pinned(entry: &AutomationLaneEntry, config: &LaneFilterPolicyConfig) -> bool {
        if entry.pinned || config.pinned_lane_ids.contains(&entry.lane_id) {
            return true;
        }
        if config.always_pin_volume_and_pan
            && matches!(
                entry.category,
                AutomationParamCategory::Volume | AutomationParamCategory::Pan
            )
        {
            return true;
        }
        false
    }

    fn evaluate_visibility(
        entry: &AutomationLaneEntry,
        is_written: bool,
        is_pinned: bool,
        config: &LaneFilterPolicyConfig,
    ) -> (bool, LaneVisibilityReason) {
        if !config.category_whitelist.is_empty()
            && !config.category_whitelist.contains(&entry.category)
        {
            return (false, LaneVisibilityReason::HiddenCategoryFiltered);
        }
        if let Some(keyword) = &config.search_keyword {
            let needle = keyword.trim().to_lowercase();
            let hit_name = entry.param_name.to_lowercase().contains(&needle);
            let hit_id = entry.lane_id.to_lowercase().contains(&needle);
            let hit_cat = entry.category.label_zh().to_lowercase().contains(&needle);
            if !hit_name && !hit_id && !hit_cat {
                return (false, LaneVisibilityReason::HiddenKeywordMismatch);
            }
        }
        if (config.hide_muted_lanes && entry.muted)
            || (config.hide_bypassed_lanes && entry.bypassed)
        {
            return (false, LaneVisibilityReason::HiddenMutedOrBypassed);
        }
        if matches!(config.fold_mode, LaneFoldMode::CollapsedHidden) {
            return (false, LaneVisibilityReason::HiddenTrackFolded);
        }

        match config.filter_mode {
            InactiveFilterMode::ShowAll => (true, LaneVisibilityReason::VisibleAlwaysShow),
            InactiveFilterMode::HideInactive => {
                if is_pinned {
                    (true, LaneVisibilityReason::VisiblePinned)
                } else if is_written {
                    (true, LaneVisibilityReason::VisibleHasPoints)
                } else if entry.armed_or_touched {
                    (true, LaneVisibilityReason::VisibleArmed)
                } else {
                    (false, LaneVisibilityReason::HiddenInactive)
                }
            }
            InactiveFilterMode::WrittenOnly => {
                if is_written {
                    (true, LaneVisibilityReason::VisibleHasPoints)
                } else {
                    (false, LaneVisibilityReason::HiddenInactive)
                }
            }
            InactiveFilterMode::PinnedAndWritten => {
                if is_pinned {
                    (true, LaneVisibilityReason::VisiblePinned)
                } else if is_written {
                    (true, LaneVisibilityReason::VisibleHasPoints)
                } else {
                    (false, LaneVisibilityReason::HiddenInactive)
                }
            }
            InactiveFilterMode::ActiveInRange {
                start_tick,
                end_tick,
            } => {
                if is_pinned {
                    (true, LaneVisibilityReason::VisiblePinned)
                } else if Self::has_points_in_range(entry, start_tick, end_tick) {
                    (true, LaneVisibilityReason::VisibleInRange)
                } else {
                    (false, LaneVisibilityReason::HiddenInactive)
                }
            }
        }
    }

    pub fn build_filter_plan(
        &self,
        track_id: &str,
        lanes: &[AutomationLaneEntry],
        config: &LaneFilterPolicyConfig,
        preview_span: Option<(u64, u64)>,
    ) -> Result<LaneFilterPlan, LaneHideInactiveFilterError> {
        Self::validate_lanes(track_id, lanes)?;
        config.validate()?;

        let mut indexed: Vec<(
            &AutomationLaneEntry,
            bool,
            bool,
            LaneActivityState,
            bool,
            LaneVisibilityReason,
        )> = Vec::with_capacity(lanes.len());
        for lane in lanes {
            let is_written = Self::is_lane_written(lane, config.min_delta_for_written);
            let is_pinned = Self::is_effective_pinned(lane, config);
            let activity = Self::classify_activity(lane, config.min_delta_for_written);
            let (visible, reason) = Self::evaluate_visibility(lane, is_written, is_pinned, config);
            indexed.push((lane, is_written, is_pinned, activity, visible, reason));
        }

        indexed.sort_by(|a, b| match config.sort_policy {
            LaneSortPolicy::WrittenFirstThenCategory => {
                b.2.cmp(&a.2)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| a.0.category.cmp(&b.0.category))
                    .then_with(|| a.0.display_order.cmp(&b.0.display_order))
                    .then_with(|| a.0.lane_id.cmp(&b.0.lane_id))
            }
            LaneSortPolicy::WrittenFirstThenName => {
                b.2.cmp(&a.2)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| a.0.param_name.cmp(&b.0.param_name))
                    .then_with(|| a.0.lane_id.cmp(&b.0.lane_id))
            }
            LaneSortPolicy::WrittenFirstThenOrder => {
                b.2.cmp(&a.2)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| a.0.display_order.cmp(&b.0.display_order))
                    .then_with(|| a.0.lane_id.cmp(&b.0.lane_id))
            }
            LaneSortPolicy::LastModifiedDesc => {
                b.0.last_modified_tick
                    .unwrap_or(0)
                    .cmp(&a.0.last_modified_tick.unwrap_or(0))
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| a.0.display_order.cmp(&b.0.display_order))
                    .then_with(|| a.0.lane_id.cmp(&b.0.lane_id))
            }
            LaneSortPolicy::OriginalOrder => {
                a.0.display_order
                    .cmp(&b.0.display_order)
                    .then_with(|| a.0.lane_id.cmp(&b.0.lane_id))
            }
        });

        let mut ordered_lanes = Vec::with_capacity(indexed.len());
        let mut visible_lane_ids = Vec::new();
        let mut hidden_lane_ids = Vec::new();
        let mut category_counts: BTreeMap<AutomationParamCategory, usize> = BTreeMap::new();

        let mut written_lanes = 0usize;
        let mut inactive_lanes = 0usize;
        let mut pinned_effective_lanes = 0usize;
        let mut muted_or_bypassed_lanes = 0usize;
        let mut total_points_visible = 0usize;
        let mut total_height_px = 0u64;

        for (rank, (lane, is_written, is_pinned, activity, visible, reason)) in
            indexed.into_iter().enumerate()
        {
            if is_written {
                written_lanes += 1;
            } else {
                inactive_lanes += 1;
            }
            if is_pinned {
                pinned_effective_lanes += 1;
            }
            if lane.muted || lane.bypassed {
                muted_or_bypassed_lanes += 1;
            }

            let effective_height_px = if !visible {
                0
            } else if matches!(config.fold_mode, LaneFoldMode::Expanded) {
                config.expanded_height_px
            } else {
                config.collapsed_height_px
            };

            if visible {
                visible_lane_ids.push(lane.lane_id.clone());
                total_points_visible += lane.points.len();
                total_height_px += u64::from(effective_height_px);
                *category_counts.entry(lane.category).or_insert(0) += 1;
            } else {
                hidden_lane_ids.push(lane.lane_id.clone());
            }

            ordered_lanes.push(FilteredLaneDescriptor {
                lane_id: lane.lane_id.clone(),
                param_name: lane.param_name.clone(),
                category: lane.category,
                original_order: lane.display_order,
                sorted_rank: rank,
                visible,
                is_written,
                is_pinned_effective: is_pinned,
                activity_state: activity,
                point_count: lane.points.len(),
                effective_height_px,
                visibility_reason: reason,
            });
        }

        let collapsed_preview = match (config.fold_mode, preview_span) {
            (
                LaneFoldMode::CollapsedOverlay | LaneFoldMode::CollapsedMinMaxBand,
                Some((start_tick, end_tick)),
            ) => Some(self.build_collapsed_preview(track_id, lanes, config, start_tick, end_tick)?),
            _ => None,
        };

        let stats = LaneFilterSummaryStats {
            total_lanes: ordered_lanes.len(),
            visible_lanes: visible_lane_ids.len(),
            hidden_lanes: hidden_lane_ids.len(),
            written_lanes,
            inactive_lanes,
            pinned_effective_lanes,
            muted_or_bypassed_lanes,
            total_points_visible,
            total_height_px,
        };

        Ok(LaneFilterPlan {
            track_id: track_id.to_string(),
            ordered_lanes,
            visible_lane_ids,
            hidden_lane_ids,
            stats,
            collapsed_preview,
            category_counts,
        })
    }

    pub fn build_collapsed_preview(
        &self,
        track_id: &str,
        lanes: &[AutomationLaneEntry],
        config: &LaneFilterPolicyConfig,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<CollapsedTrackPreview, LaneHideInactiveFilterError> {
        Self::validate_lanes(track_id, lanes)?;
        config.validate()?;
        if start_tick >= end_tick {
            return Err(LaneHideInactiveFilterError::InvalidTimeSpan {
                start_tick,
                end_tick,
            });
        }

        let bucket_count = config.collapsed_preview_buckets;
        let span = end_tick - start_tick;
        let mut contributing_lane_ids = Vec::new();
        let mut active_lanes: Vec<&AutomationLaneEntry> = Vec::new();
        for lane in lanes {
            if config.hide_muted_lanes && lane.muted {
                continue;
            }
            if config.hide_bypassed_lanes && lane.bypassed {
                continue;
            }
            if Self::is_lane_written(lane, config.min_delta_for_written)
                || Self::has_points_in_range(lane, start_tick, end_tick)
            {
                contributing_lane_ids.push(lane.lane_id.clone());
                active_lanes.push(lane);
            }
        }
        contributing_lane_ids.sort();

        let mut buckets = Vec::with_capacity(bucket_count);
        let mut global_min = 1.0_f64;
        let mut global_max = 0.0_f64;
        let mut any_sample = false;

        for idx in 0..bucket_count {
            let b_start = start_tick + (span.saturating_mul(idx as u64)) / (bucket_count as u64);
            let b_end = if idx + 1 == bucket_count {
                end_tick
            } else {
                start_tick + (span.saturating_mul((idx + 1) as u64)) / (bucket_count as u64)
            };

            let mut min_val = 1.0_f64;
            let mut max_val = 0.0_f64;
            let mut sum_val = 0.0_f64;
            let mut sample_count = 0usize;
            let mut active_lane_set = BTreeSet::new();
            let mut peak_abs_deviation = 0.0_f64;
            let mut dominant_lane_id: Option<String> = None;
            let mut dominant_dev = -1.0_f64;

            for lane in &active_lanes {
                let default_norm = Self::normalize_value(lane, lane.default_value);
                let mut lane_hit = false;
                let mut lane_max_dev = 0.0_f64;

                for point in &lane.points {
                    let in_bucket = if idx + 1 == bucket_count {
                        point.tick >= b_start && point.tick <= b_end
                    } else {
                        point.tick >= b_start && point.tick < b_end
                    };
                    if !in_bucket {
                        continue;
                    }
                    let norm = Self::normalize_value(lane, point.value);
                    let dev = (norm - default_norm).abs();
                    if norm < min_val {
                        min_val = norm;
                    }
                    if norm > max_val {
                        max_val = norm;
                    }
                    if dev > peak_abs_deviation {
                        peak_abs_deviation = dev;
                    }
                    if dev > lane_max_dev {
                        lane_max_dev = dev;
                    }
                    sum_val += norm;
                    sample_count += 1;
                    lane_hit = true;
                }

                if lane_hit {
                    active_lane_set.insert(lane.lane_id.as_str());
                    if lane_max_dev > dominant_dev {
                        dominant_dev = lane_max_dev;
                        dominant_lane_id = Some(lane.lane_id.clone());
                    }
                }
            }

            let (final_min, final_max, final_mean) = if sample_count > 0 {
                any_sample = true;
                if min_val < global_min {
                    global_min = min_val;
                }
                if max_val > global_max {
                    global_max = max_val;
                }
                let mean = sum_val / (sample_count as f64);
                match config.aggregation_strategy {
                    LaneAggregationStrategy::MinMaxEnvelope => (min_val, max_val, mean),
                    LaneAggregationStrategy::MeanWeighted => (mean, mean, mean),
                    LaneAggregationStrategy::PeakAbsolute => {
                        let peak = peak_abs_deviation.clamp(0.0, 1.0);
                        (min_val, max_val, peak)
                    }
                    LaneAggregationStrategy::DominantValue => (min_val, max_val, mean),
                }
            } else {
                (0.0, 0.0, 0.0)
            };

            buckets.push(CollapsedPreviewBucket {
                bucket_index: idx,
                start_tick: b_start,
                end_tick: b_end,
                min_normalized: final_min,
                max_normalized: final_max,
                mean_normalized: final_mean,
                peak_abs_deviation,
                active_lane_count: active_lane_set.len(),
                total_point_count: sample_count,
                dominant_lane_id,
            });
        }

        if !any_sample {
            global_min = 0.0;
            global_max = 0.0;
        }

        Ok(CollapsedTrackPreview {
            track_id: track_id.to_string(),
            fold_mode: config.fold_mode,
            aggregation_strategy: config.aggregation_strategy,
            start_tick,
            end_tick,
            bucket_count,
            contributing_lane_ids,
            global_min_normalized: global_min,
            global_max_normalized: global_max,
            buckets,
        })
    }

    pub fn toggle_pin_lane(
        config: &mut LaneFilterPolicyConfig,
        lane_id: &str,
    ) -> Result<bool, LaneHideInactiveFilterError> {
        if lane_id.trim().is_empty() {
            return Err(LaneHideInactiveFilterError::EmptyLaneId);
        }
        if config.pinned_lane_ids.contains(lane_id) {
            config.pinned_lane_ids.remove(lane_id);
            Ok(false)
        } else {
            config.pinned_lane_ids.insert(lane_id.to_string());
            Ok(true)
        }
    }

    pub fn export_visibility_map(plan: &LaneFilterPlan) -> BTreeMap<String, bool> {
        let mut map = BTreeMap::new();
        for item in &plan.ordered_lanes {
            map.insert(item.lane_id.clone(), item.visible);
        }
        map
    }

    pub fn describe_summary_zh(plan: &LaneFilterPlan) -> String {
        format!(
            "轨道 {}：共 {} 条包络轨，显示 {} 条，隐藏 {} 条，已写 {} 条，置顶 {} 条，总高度 {} 像素",
            plan.track_id,
            plan.stats.total_lanes,
            plan.stats.visible_lanes,
            plan.stats.hidden_lanes,
            plan.stats.written_lanes,
            plan.stats.pinned_effective_lanes,
            plan.stats.total_height_px
        )
    }
}

#[cfg(test)]
mod tests;
