use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_THRESHOLD_DB: f64 = -96.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MAX_PAD_MS: f64 = 5000.0;
const MAX_DURATION_MS: f64 = 60000.0;
const MAX_BATCH_CLIPS: usize = 512;
const MAX_OUTPUT_REGIONS: usize = 4096;
const MAX_UNDO_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StripClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StripRegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StripSilenceAction {
    Keep,
    Mute,
    Remove,
}

impl StripSilenceAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Keep => "保留",
            Self::Mute => "静音",
            Self::Remove => "移除",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadClampPolicy {
    ClampToClipBounds,
    ClampToSourceHandles,
}

impl PadClampPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClampToClipBounds => "钳位至片段边界",
            Self::ClampToSourceHandles => "钳位至源素材句柄",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripPresetKind {
    VocalPhrase,
    Dialogue,
    DrumTransient,
    RoomAmbience,
    Custom,
}

impl StripPresetKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::VocalPhrase => "人声乐句",
            Self::Dialogue => "对白念白",
            Self::DrumTransient => "鼓组瞬态",
            Self::RoomAmbience => "房间环境音",
            Self::Custom => "自定义",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMetric {
    Peak,
    Rms,
    HybridMax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripDetectorState {
    Closed,
    OpeningCandidate,
    Open,
    ClosingCandidate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StripSilenceError {
    InvalidSampleRate,
    NonFiniteThreshold,
    ThresholdOutOfRange,
    InvalidHysteresisOrder,
    InvalidMinOpenDuration,
    InvalidMinCloseDuration,
    InvalidMinKeepDuration,
    InvalidPadDuration,
    InvalidMergeGapDuration,
    InvalidClipRange,
    SourceHandleOutOfBounds,
    EmptyEnvelope,
    NonFiniteEnvelopeLevel,
    InvalidWindowSize,
    ClipAlreadyRegistered(StripClipId),
    ClipNotFound(StripClipId),
    RegionNotFound(StripRegionId),
    NothingToUndo,
    NothingToRedo,
    BatchLimitExceeded,
    TooManyOutputRegions,
}

impl fmt::Display for StripSilenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须大于零"),
            Self::NonFiniteThreshold => write!(f, "阈值参数必须为有限数值"),
            Self::ThresholdOutOfRange => {
                write!(f, "阈值超出允许分贝范围（-96.0 至 0.0 dBFS）")
            }
            Self::InvalidHysteresisOrder => {
                write!(f, "开启阈值必须大于或等于闭合阈值")
            }
            Self::InvalidMinOpenDuration => write!(f, "最短开启保持时长无效"),
            Self::InvalidMinCloseDuration => write!(f, "最短闭合静音时长无效"),
            Self::InvalidMinKeepDuration => write!(f, "最短保留片段时长无效"),
            Self::InvalidPadDuration => write!(f, "前后留白时长不能为负数或超出上限"),
            Self::InvalidMergeGapDuration => write!(f, "区间合并间距不能为负数或超出上限"),
            Self::InvalidClipRange => write!(f, "音频片段起止采样范围无效"),
            Self::SourceHandleOutOfBounds => write!(f, "源素材句柄边界小于片段有效区间"),
            Self::EmptyEnvelope => write!(f, "包络检测窗口序列不能为空"),
            Self::NonFiniteEnvelopeLevel => write!(f, "包络电平包含非有限数值"),
            Self::InvalidWindowSize => write!(f, "包络分析窗口长度必须大于零"),
            Self::ClipAlreadyRegistered(id) => write!(f, "目标片段编号已存在：{}", id.0),
            Self::ClipNotFound(id) => write!(f, "找不到指定音频片段：{}", id.0),
            Self::RegionNotFound(id) => write!(f, "找不到指定剥离区间：{}", id.0),
            Self::NothingToUndo => write!(f, "剥离历史栈已空，无可撤销操作"),
            Self::NothingToRedo => write!(f, "剥离重做栈已空，无可重做操作"),
            Self::BatchLimitExceeded => write!(f, "单次批处理片段数量超过安全上限"),
            Self::TooManyOutputRegions => write!(f, "生成区间数量超过单片段安全上限"),
        }
    }
}

impl std::error::Error for StripSilenceError {}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilenceConfig {
    pub open_threshold_db: f64,
    pub close_threshold_db: f64,
    pub min_open_ms: f64,
    pub min_close_ms: f64,
    pub min_keep_ms: f64,
    pub pre_pad_ms: f64,
    pub post_pad_ms: f64,
    pub merge_gap_ms: f64,
    pub pad_clamp_policy: PadClampPolicy,
    pub action: StripSilenceAction,
    pub preset: StripPresetKind,
}

impl Default for StripSilenceConfig {
    fn default() -> Self {
        Self::for_preset(StripPresetKind::VocalPhrase)
    }
}

impl StripSilenceConfig {
    pub fn for_preset(preset: StripPresetKind) -> Self {
        match preset {
            StripPresetKind::VocalPhrase => Self {
                open_threshold_db: -36.0,
                close_threshold_db: -44.0,
                min_open_ms: 20.0,
                min_close_ms: 140.0,
                min_keep_ms: 100.0,
                pre_pad_ms: 20.0,
                post_pad_ms: 60.0,
                merge_gap_ms: 40.0,
                pad_clamp_policy: PadClampPolicy::ClampToClipBounds,
                action: StripSilenceAction::Remove,
                preset,
            },
            StripPresetKind::Dialogue => Self {
                open_threshold_db: -40.0,
                close_threshold_db: -48.0,
                min_open_ms: 15.0,
                min_close_ms: 180.0,
                min_keep_ms: 120.0,
                pre_pad_ms: 25.0,
                post_pad_ms: 80.0,
                merge_gap_ms: 50.0,
                pad_clamp_policy: PadClampPolicy::ClampToClipBounds,
                action: StripSilenceAction::Remove,
                preset,
            },
            StripPresetKind::DrumTransient => Self {
                open_threshold_db: -24.0,
                close_threshold_db: -36.0,
                min_open_ms: 2.0,
                min_close_ms: 60.0,
                min_keep_ms: 35.0,
                pre_pad_ms: 5.0,
                post_pad_ms: 30.0,
                merge_gap_ms: 10.0,
                pad_clamp_policy: PadClampPolicy::ClampToClipBounds,
                action: StripSilenceAction::Remove,
                preset,
            },
            StripPresetKind::RoomAmbience => Self {
                open_threshold_db: -50.0,
                close_threshold_db: -58.0,
                min_open_ms: 40.0,
                min_close_ms: 250.0,
                min_keep_ms: 200.0,
                pre_pad_ms: 50.0,
                post_pad_ms: 120.0,
                merge_gap_ms: 80.0,
                pad_clamp_policy: PadClampPolicy::ClampToSourceHandles,
                action: StripSilenceAction::Mute,
                preset,
            },
            StripPresetKind::Custom => Self {
                open_threshold_db: -36.0,
                close_threshold_db: -44.0,
                min_open_ms: 20.0,
                min_close_ms: 120.0,
                min_keep_ms: 80.0,
                pre_pad_ms: 15.0,
                post_pad_ms: 45.0,
                merge_gap_ms: 30.0,
                pad_clamp_policy: PadClampPolicy::ClampToClipBounds,
                action: StripSilenceAction::Remove,
                preset,
            },
        }
    }

    pub fn validate(&self) -> Result<(), StripSilenceError> {
        if !self.open_threshold_db.is_finite() || !self.close_threshold_db.is_finite() {
            return Err(StripSilenceError::NonFiniteThreshold);
        }
        if self.open_threshold_db < MIN_THRESHOLD_DB
            || self.open_threshold_db > MAX_THRESHOLD_DB
            || self.close_threshold_db < MIN_THRESHOLD_DB
            || self.close_threshold_db > MAX_THRESHOLD_DB
        {
            return Err(StripSilenceError::ThresholdOutOfRange);
        }
        if self.open_threshold_db < self.close_threshold_db {
            return Err(StripSilenceError::InvalidHysteresisOrder);
        }
        if !self.min_open_ms.is_finite()
            || self.min_open_ms < 0.0
            || self.min_open_ms > MAX_DURATION_MS
        {
            return Err(StripSilenceError::InvalidMinOpenDuration);
        }
        if !self.min_close_ms.is_finite()
            || self.min_close_ms < 0.0
            || self.min_close_ms > MAX_DURATION_MS
        {
            return Err(StripSilenceError::InvalidMinCloseDuration);
        }
        if !self.min_keep_ms.is_finite()
            || self.min_keep_ms < 0.0
            || self.min_keep_ms > MAX_DURATION_MS
        {
            return Err(StripSilenceError::InvalidMinKeepDuration);
        }
        if !self.pre_pad_ms.is_finite()
            || !self.post_pad_ms.is_finite()
            || self.pre_pad_ms < 0.0
            || self.post_pad_ms < 0.0
            || self.pre_pad_ms > MAX_PAD_MS
            || self.post_pad_ms > MAX_PAD_MS
        {
            return Err(StripSilenceError::InvalidPadDuration);
        }
        if !self.merge_gap_ms.is_finite()
            || self.merge_gap_ms < 0.0
            || self.merge_gap_ms > MAX_PAD_MS
        {
            return Err(StripSilenceError::InvalidMergeGapDuration);
        }
        Ok(())
    }

    pub fn hysteresis_db(&self) -> f64 {
        self.open_threshold_db - self.close_threshold_db
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipBounds {
    pub clip_id: StripClipId,
    pub clip_start_frame: u64,
    pub clip_end_frame: u64,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub sample_rate_hz: u32,
}

impl ClipBounds {
    pub fn validate(&self) -> Result<(), StripSilenceError> {
        if self.sample_rate_hz == 0 {
            return Err(StripSilenceError::InvalidSampleRate);
        }
        if self.clip_end_frame <= self.clip_start_frame {
            return Err(StripSilenceError::InvalidClipRange);
        }
        if self.source_start_frame > self.clip_start_frame
            || self.source_end_frame < self.clip_end_frame
        {
            return Err(StripSilenceError::SourceHandleOutOfBounds);
        }
        Ok(())
    }

    pub fn len_frames(&self) -> u64 {
        self.clip_end_frame.saturating_sub(self.clip_start_frame)
    }

    pub fn pad_bounds(&self, policy: PadClampPolicy) -> (u64, u64) {
        match policy {
            PadClampPolicy::ClampToClipBounds => (self.clip_start_frame, self.clip_end_frame),
            PadClampPolicy::ClampToSourceHandles => {
                (self.source_start_frame, self.source_end_frame)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeWindow {
    pub start_frame: u64,
    pub end_frame: u64,
    pub peak_db: f64,
    pub rms_db: f64,
}

impl EnvelopeWindow {
    pub fn level_for(&self, metric: DetectionMetric) -> f64 {
        match metric {
            DetectionMetric::Peak => self.peak_db,
            DetectionMetric::Rms => self.rms_db,
            DetectionMetric::HybridMax => self.peak_db.max(self.rms_db),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawActiveSpan {
    pub start_frame: u64,
    pub end_frame: u64,
    pub max_peak_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrippedRegion {
    pub region_id: StripRegionId,
    pub source_clip_id: StripClipId,
    pub core_start_frame: u64,
    pub core_end_frame: u64,
    pub padded_start_frame: u64,
    pub padded_end_frame: u64,
    pub pre_pad_applied_frames: u64,
    pub post_pad_applied_frames: u64,
    pub max_peak_db: f64,
    pub action: StripSilenceAction,
    pub merged_span_count: usize,
}

impl StrippedRegion {
    pub fn duration_frames(&self) -> u64 {
        self.padded_end_frame
            .saturating_sub(self.padded_start_frame)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilencePlan {
    pub clip_id: StripClipId,
    pub sample_rate_hz: u32,
    pub original_frames: u64,
    pub kept_frames: u64,
    pub stripped_frames: u64,
    pub discarded_short_count: usize,
    pub merged_pair_count: usize,
    pub regions: Vec<StrippedRegion>,
    pub silence_gaps: Vec<(u64, u64)>,
}

impl StripSilencePlan {
    pub fn compression_ratio(&self) -> f64 {
        if self.original_frames == 0 {
            return 0.0;
        }
        (self.kept_frames as f64) / (self.original_frames as f64)
    }

    pub fn summary_label_zh(&self) -> String {
        format!(
            "片段 {}：保留 {} 个区间，移除 {} 帧，丢弃过短 {} 段，合并 {} 处",
            self.clip_id.0,
            self.regions.len(),
            self.stripped_frames,
            self.discarded_short_count,
            self.merged_pair_count
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripBatchStats {
    pub analyzed_clips: usize,
    pub total_regions: usize,
    pub total_kept_frames: u64,
    pub total_stripped_frames: u64,
    pub total_discarded_short: usize,
    pub total_merged_pairs: usize,
    pub overridden_regions: BTreeSet<StripRegionId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilenceSnapshot {
    pub revision: u64,
    pub config: StripSilenceConfig,
    pub metric: DetectionMetric,
    pub clips: BTreeMap<StripClipId, ClipBounds>,
    pub plans: BTreeMap<StripClipId, StripSilencePlan>,
    pub region_overrides: BTreeMap<StripRegionId, StripSilenceAction>,
    pub next_region_id: u64,
}

#[derive(Debug, Clone)]
pub struct StripSilenceEngine {
    config: StripSilenceConfig,
    metric: DetectionMetric,
    revision: u64,
    clips: BTreeMap<StripClipId, ClipBounds>,
    plans: BTreeMap<StripClipId, StripSilencePlan>,
    region_overrides: BTreeMap<StripRegionId, StripSilenceAction>,
    next_region_id: u64,
    undo_stack: Vec<StripSilenceSnapshot>,
    redo_stack: Vec<StripSilenceSnapshot>,
}

pub fn ms_to_frames(ms: f64, sample_rate_hz: u32) -> u64 {
    if !ms.is_finite() || ms <= 0.0 || sample_rate_hz == 0 {
        return 0;
    }
    let frames = (ms * f64::from(sample_rate_hz)) / 1000.0;
    let rounded = frames.round();
    if rounded <= 0.0 {
        0
    } else if rounded >= (u64::MAX as f64) {
        u64::MAX
    } else {
        rounded as u64
    }
}

pub fn detect_raw_spans(
    windows: &[EnvelopeWindow],
    config: &StripSilenceConfig,
    sample_rate_hz: u32,
    metric: DetectionMetric,
) -> Result<Vec<RawActiveSpan>, StripSilenceError> {
    config.validate()?;
    if sample_rate_hz == 0 {
        return Err(StripSilenceError::InvalidSampleRate);
    }
    if windows.is_empty() {
        return Err(StripSilenceError::EmptyEnvelope);
    }

    let min_open_frames = ms_to_frames(config.min_open_ms, sample_rate_hz);
    let min_close_frames = ms_to_frames(config.min_close_ms, sample_rate_hz);

    let mut state = StripDetectorState::Closed;
    let mut candidate_start: u64 = 0;
    let mut candidate_peak: f64 = MIN_THRESHOLD_DB;
    let mut open_start: u64 = 0;
    let mut open_peak: f64 = MIN_THRESHOLD_DB;
    let mut last_open_end: u64 = 0;
    let mut close_start: u64 = 0;
    let mut spans: Vec<RawActiveSpan> = Vec::new();

    for window in windows {
        if window.end_frame <= window.start_frame {
            return Err(StripSilenceError::InvalidWindowSize);
        }
        if !window.peak_db.is_finite() || !window.rms_db.is_finite() {
            return Err(StripSilenceError::NonFiniteEnvelopeLevel);
        }
        let level = window.level_for(metric);
        match state {
            StripDetectorState::Closed => {
                if level >= config.open_threshold_db {
                    candidate_start = window.start_frame;
                    candidate_peak = window.peak_db;
                    if window.end_frame.saturating_sub(candidate_start) >= min_open_frames {
                        state = StripDetectorState::Open;
                        open_start = candidate_start;
                        open_peak = candidate_peak;
                        last_open_end = window.end_frame;
                    } else {
                        state = StripDetectorState::OpeningCandidate;
                    }
                }
            }
            StripDetectorState::OpeningCandidate => {
                if level >= config.open_threshold_db {
                    candidate_peak = candidate_peak.max(window.peak_db);
                    if window.end_frame.saturating_sub(candidate_start) >= min_open_frames {
                        state = StripDetectorState::Open;
                        open_start = candidate_start;
                        open_peak = candidate_peak;
                        last_open_end = window.end_frame;
                    }
                } else {
                    state = StripDetectorState::Closed;
                }
            }
            StripDetectorState::Open => {
                if level >= config.close_threshold_db {
                    open_peak = open_peak.max(window.peak_db);
                    last_open_end = window.end_frame;
                } else {
                    close_start = window.start_frame;
                    let silence_len = window.end_frame.saturating_sub(close_start);
                    if silence_len >= min_close_frames {
                        spans.push(RawActiveSpan {
                            start_frame: open_start,
                            end_frame: last_open_end,
                            max_peak_db: open_peak,
                        });
                        state = StripDetectorState::Closed;
                    } else {
                        state = StripDetectorState::ClosingCandidate;
                    }
                }
            }
            StripDetectorState::ClosingCandidate => {
                if level >= config.close_threshold_db {
                    open_peak = open_peak.max(window.peak_db);
                    last_open_end = window.end_frame;
                    state = StripDetectorState::Open;
                } else {
                    let silence_len = window.end_frame.saturating_sub(close_start);
                    if silence_len >= min_close_frames {
                        spans.push(RawActiveSpan {
                            start_frame: open_start,
                            end_frame: last_open_end,
                            max_peak_db: open_peak,
                        });
                        state = StripDetectorState::Closed;
                    }
                }
            }
        }
    }

    match state {
        StripDetectorState::Open | StripDetectorState::ClosingCandidate => {
            if last_open_end > open_start {
                spans.push(RawActiveSpan {
                    start_frame: open_start,
                    end_frame: last_open_end,
                    max_peak_db: open_peak,
                });
            }
        }
        StripDetectorState::Closed | StripDetectorState::OpeningCandidate => {}
    }

    Ok(spans)
}

impl StripSilenceEngine {
    pub fn new(
        config: StripSilenceConfig,
        metric: DetectionMetric,
    ) -> Result<Self, StripSilenceError> {
        config.validate()?;
        Ok(Self {
            config,
            metric,
            revision: 0,
            clips: BTreeMap::new(),
            plans: BTreeMap::new(),
            region_overrides: BTreeMap::new(),
            next_region_id: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn config(&self) -> &StripSilenceConfig {
        &self.config
    }

    pub fn metric(&self) -> DetectionMetric {
        self.metric
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn set_config(&mut self, config: StripSilenceConfig) -> Result<(), StripSilenceError> {
        config.validate()?;
        self.push_undo();
        self.config = config;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn register_clip(&mut self, bounds: ClipBounds) -> Result<(), StripSilenceError> {
        bounds.validate()?;
        if self.clips.contains_key(&bounds.clip_id) {
            return Err(StripSilenceError::ClipAlreadyRegistered(bounds.clip_id));
        }
        self.push_undo();
        self.clips.insert(bounds.clip_id, bounds);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: StripClipId) -> Result<ClipBounds, StripSilenceError> {
        if !self.clips.contains_key(&clip_id) {
            return Err(StripSilenceError::ClipNotFound(clip_id));
        }
        self.push_undo();
        let removed_plan = self.plans.remove(&clip_id);
        if let Some(plan) = removed_plan {
            for region in plan.regions {
                self.region_overrides.remove(&region.region_id);
            }
        }
        let Some(bounds) = self.clips.remove(&clip_id) else {
            return Err(StripSilenceError::ClipNotFound(clip_id));
        };
        self.revision = self.revision.saturating_add(1);
        Ok(bounds)
    }

    pub fn analyze_clip(
        &mut self,
        clip_id: StripClipId,
        windows: &[EnvelopeWindow],
    ) -> Result<StripSilencePlan, StripSilenceError> {
        let Some(bounds) = self.clips.get(&clip_id).copied() else {
            return Err(StripSilenceError::ClipNotFound(clip_id));
        };
        let mut next_id = self.next_region_id;
        let plan = build_plan(&bounds, windows, &self.config, self.metric, &mut next_id)?;
        self.push_undo();
        self.next_region_id = next_id;
        if let Some(prev) = self.plans.insert(clip_id, plan.clone()) {
            for region in prev.regions {
                self.region_overrides.remove(&region.region_id);
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(plan)
    }

    pub fn commit_batch(
        &mut self,
        items: &[(StripClipId, &[EnvelopeWindow])],
    ) -> Result<Vec<StripSilencePlan>, StripSilenceError> {
        if items.len() > MAX_BATCH_CLIPS {
            return Err(StripSilenceError::BatchLimitExceeded);
        }
        let mut staged: Vec<(StripClipId, StripSilencePlan)> = Vec::with_capacity(items.len());
        let mut next_id = self.next_region_id;
        for (clip_id, windows) in items {
            let Some(bounds) = self.clips.get(clip_id).copied() else {
                return Err(StripSilenceError::ClipNotFound(*clip_id));
            };
            let plan = build_plan(&bounds, windows, &self.config, self.metric, &mut next_id)?;
            staged.push((*clip_id, plan));
        }
        self.push_undo();
        self.next_region_id = next_id;
        let mut outputs: Vec<StripSilencePlan> = Vec::with_capacity(staged.len());
        for (clip_id, plan) in staged {
            if let Some(prev) = self.plans.insert(clip_id, plan.clone()) {
                for region in prev.regions {
                    self.region_overrides.remove(&region.region_id);
                }
            }
            outputs.push(plan);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(outputs)
    }

    pub fn override_region_action(
        &mut self,
        region_id: StripRegionId,
        action: StripSilenceAction,
    ) -> Result<(), StripSilenceError> {
        let exists = self
            .plans
            .values()
            .any(|plan| plan.regions.iter().any(|r| r.region_id == region_id));
        if !exists {
            return Err(StripSilenceError::RegionNotFound(region_id));
        }
        self.push_undo();
        self.region_overrides.insert(region_id, action);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn effective_action(&self, region_id: StripRegionId) -> Option<StripSilenceAction> {
        if let Some(override_action) = self.region_overrides.get(&region_id).copied() {
            return Some(override_action);
        }
        for plan in self.plans.values() {
            if let Some(region) = plan.regions.iter().find(|r| r.region_id == region_id) {
                return Some(region.action);
            }
        }
        None
    }

    pub fn plan_for(&self, clip_id: StripClipId) -> Option<&StripSilencePlan> {
        self.plans.get(&clip_id)
    }

    pub fn total_stats(&self) -> StripBatchStats {
        let mut total_regions = 0usize;
        let mut total_kept_frames = 0u64;
        let mut total_stripped_frames = 0u64;
        let mut total_discarded_short = 0usize;
        let mut total_merged_pairs = 0usize;
        for plan in self.plans.values() {
            total_regions = total_regions.saturating_add(plan.regions.len());
            total_kept_frames = total_kept_frames.saturating_add(plan.kept_frames);
            total_stripped_frames = total_stripped_frames.saturating_add(plan.stripped_frames);
            total_discarded_short =
                total_discarded_short.saturating_add(plan.discarded_short_count);
            total_merged_pairs = total_merged_pairs.saturating_add(plan.merged_pair_count);
        }
        let overridden_regions: BTreeSet<StripRegionId> =
            self.region_overrides.keys().copied().collect();
        StripBatchStats {
            analyzed_clips: self.plans.len(),
            total_regions,
            total_kept_frames,
            total_stripped_frames,
            total_discarded_short,
            total_merged_pairs,
            overridden_regions,
        }
    }

    pub fn snapshot(&self) -> StripSilenceSnapshot {
        StripSilenceSnapshot {
            revision: self.revision,
            config: self.config.clone(),
            metric: self.metric,
            clips: self.clips.clone(),
            plans: self.plans.clone(),
            region_overrides: self.region_overrides.clone(),
            next_region_id: self.next_region_id,
        }
    }

    pub fn undo(&mut self) -> Result<u64, StripSilenceError> {
        let Some(prev) = self.undo_stack.pop() else {
            return Err(StripSilenceError::NothingToUndo);
        };
        let current = self.snapshot();
        self.redo_stack.push(current);
        self.restore_snapshot(prev);
        Ok(self.revision)
    }

    pub fn redo(&mut self) -> Result<u64, StripSilenceError> {
        let Some(next) = self.redo_stack.pop() else {
            return Err(StripSilenceError::NothingToRedo);
        };
        let current = self.snapshot();
        self.undo_stack.push(current);
        self.restore_snapshot(next);
        Ok(self.revision)
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.snapshot());
        self.redo_stack.clear();
    }

    fn restore_snapshot(&mut self, snap: StripSilenceSnapshot) {
        self.revision = snap.revision;
        self.config = snap.config;
        self.metric = snap.metric;
        self.clips = snap.clips;
        self.plans = snap.plans;
        self.region_overrides = snap.region_overrides;
        self.next_region_id = snap.next_region_id;
    }
}

fn build_plan(
    bounds: &ClipBounds,
    windows: &[EnvelopeWindow],
    config: &StripSilenceConfig,
    metric: DetectionMetric,
    next_region_id: &mut u64,
) -> Result<StripSilencePlan, StripSilenceError> {
    bounds.validate()?;
    let raw_spans = detect_raw_spans(windows, config, bounds.sample_rate_hz, metric)?;
    let min_keep_frames = ms_to_frames(config.min_keep_ms, bounds.sample_rate_hz);
    let pre_pad_frames = ms_to_frames(config.pre_pad_ms, bounds.sample_rate_hz);
    let post_pad_frames = ms_to_frames(config.post_pad_ms, bounds.sample_rate_hz);
    let merge_gap_frames = ms_to_frames(config.merge_gap_ms, bounds.sample_rate_hz);
    let (pad_min, pad_max) = bounds.pad_bounds(config.pad_clamp_policy);

    let mut discarded_short_count = 0usize;
    let mut padded_candidates: Vec<StrippedRegion> = Vec::new();

    for span in raw_spans {
        let clamped_core_start = span
            .start_frame
            .max(bounds.clip_start_frame)
            .min(bounds.clip_end_frame);
        let clamped_core_end = span
            .end_frame
            .max(bounds.clip_start_frame)
            .min(bounds.clip_end_frame);
        if clamped_core_end <= clamped_core_start {
            discarded_short_count = discarded_short_count.saturating_add(1);
            continue;
        }
        let core_len = clamped_core_end.saturating_sub(clamped_core_start);
        if core_len < min_keep_frames {
            discarded_short_count = discarded_short_count.saturating_add(1);
            continue;
        }
        let padded_start = clamped_core_start
            .saturating_sub(pre_pad_frames)
            .max(pad_min);
        let padded_end = clamped_core_end
            .saturating_add(post_pad_frames)
            .min(pad_max);
        let pre_applied = clamped_core_start.saturating_sub(padded_start);
        let post_applied = padded_end.saturating_sub(clamped_core_end);
        let region_id = StripRegionId(*next_region_id);
        *next_region_id = next_region_id.saturating_add(1);
        padded_candidates.push(StrippedRegion {
            region_id,
            source_clip_id: bounds.clip_id,
            core_start_frame: clamped_core_start,
            core_end_frame: clamped_core_end,
            padded_start_frame: padded_start,
            padded_end_frame: padded_end,
            pre_pad_applied_frames: pre_applied,
            post_pad_applied_frames: post_applied,
            max_peak_db: span.max_peak_db,
            action: config.action,
            merged_span_count: 1,
        });
    }

    let mut merged: Vec<StrippedRegion> = Vec::with_capacity(padded_candidates.len());
    let mut merged_pair_count = 0usize;
    for candidate in padded_candidates {
        if let Some(last) = merged.last_mut() {
            let join_limit = last.padded_end_frame.saturating_add(merge_gap_frames);
            if candidate.padded_start_frame <= join_limit {
                last.core_end_frame = last.core_end_frame.max(candidate.core_end_frame);
                last.padded_end_frame = last.padded_end_frame.max(candidate.padded_end_frame);
                last.post_pad_applied_frames =
                    last.padded_end_frame.saturating_sub(last.core_end_frame);
                last.max_peak_db = last.max_peak_db.max(candidate.max_peak_db);
                last.merged_span_count = last.merged_span_count.saturating_add(1);
                merged_pair_count = merged_pair_count.saturating_add(1);
                continue;
            }
        }
        merged.push(candidate);
    }

    if merged.len() > MAX_OUTPUT_REGIONS {
        return Err(StripSilenceError::TooManyOutputRegions);
    }

    let mut silence_gaps: Vec<(u64, u64)> = Vec::new();
    let mut cursor = bounds.clip_start_frame;
    let mut kept_frames = 0u64;
    for region in &merged {
        let clip_r_start = region
            .padded_start_frame
            .max(bounds.clip_start_frame)
            .min(bounds.clip_end_frame);
        let clip_r_end = region
            .padded_end_frame
            .max(bounds.clip_start_frame)
            .min(bounds.clip_end_frame);
        if clip_r_end <= clip_r_start {
            continue;
        }
        if clip_r_start > cursor {
            silence_gaps.push((cursor, clip_r_start));
        }
        let overlap_start = clip_r_start.max(cursor);
        if clip_r_end > overlap_start {
            kept_frames = kept_frames.saturating_add(clip_r_end.saturating_sub(overlap_start));
            cursor = clip_r_end;
        }
    }
    if cursor < bounds.clip_end_frame {
        silence_gaps.push((cursor, bounds.clip_end_frame));
    }

    let original_frames = bounds.len_frames();
    let stripped_frames = original_frames.saturating_sub(kept_frames);

    Ok(StripSilencePlan {
        clip_id: bounds.clip_id,
        sample_rate_hz: bounds.sample_rate_hz,
        original_frames,
        kept_frames,
        stripped_frames,
        discarded_short_count,
        merged_pair_count,
        regions: merged,
        silence_gaps,
    })
}

#[cfg(test)]
mod tests;
