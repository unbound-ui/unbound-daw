use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_TEMPO_MILLI_BPM: u32 = 20_000;
const MAX_TEMPO_MILLI_BPM: u32 = 999_000;
const MAX_TRACKS_PER_GROUP: usize = 64;
const MAX_TRIGGER_PAD_SAMPLES: u64 = 48_000;
const MAX_CROSSFADE_SAMPLES: u64 = 48_000;
const MIN_SLICE_DURATION_SAMPLES: u64 = 16;
const BPS_SCALE: u16 = 10_000;
const MAX_EXCLUDE_WITHIN_BPS: u16 = 5_000;
const MAX_SWING_BPS: i16 = 5_000;
const PPQ_TICKS_PER_QUARTER: u64 = 960;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeatDetectiveLimits;

impl BeatDetectiveLimits {
    pub fn min_sample_rate_hz() -> u32 {
        MIN_SAMPLE_RATE_HZ
    }

    pub fn max_sample_rate_hz() -> u32 {
        MAX_SAMPLE_RATE_HZ
    }

    pub fn min_tempo_milli_bpm() -> u32 {
        MIN_TEMPO_MILLI_BPM
    }

    pub fn max_tempo_milli_bpm() -> u32 {
        MAX_TEMPO_MILLI_BPM
    }

    pub fn max_tracks_per_group() -> usize {
        MAX_TRACKS_PER_GROUP
    }

    pub fn max_trigger_pad_samples() -> u64 {
        MAX_TRIGGER_PAD_SAMPLES
    }

    pub fn max_crossfade_samples() -> u64 {
        MAX_CROSSFADE_SAMPLES
    }

    pub fn min_slice_duration_samples() -> u64 {
        MIN_SLICE_DURATION_SAMPLES
    }

    pub fn bps_scale() -> u16 {
        BPS_SCALE
    }

    pub fn max_exclude_within_bps() -> u16 {
        MAX_EXCLUDE_WITHIN_BPS
    }

    pub fn max_swing_bps() -> i16 {
        MAX_SWING_BPS
    }

    pub fn ppq_ticks_per_quarter() -> u64 {
        PPQ_TICKS_PER_QUARTER
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeatDetectiveError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTempoMilliBpm {
        tempo_milli_bpm: u32,
    },
    InvalidSampleRange {
        start: u64,
        end: u64,
    },
    InvalidSensitivity {
        sensitivity_bps: u16,
    },
    InvalidMinInterval {
        min_interval_samples: u64,
    },
    InvalidTriggerPad {
        trigger_pad_samples: u64,
        max_allowed: u64,
    },
    EmptyTrackGroup,
    TooManyTracks {
        count: usize,
        max_allowed: usize,
    },
    DuplicateTrackId {
        track_id: u32,
    },
    UnknownTrackId {
        track_id: u32,
    },
    NoGuideTracksConfigured,
    TrackRangeMismatch {
        track_id: u32,
        expected_start: u64,
        expected_end: u64,
        actual_start: u64,
        actual_end: u64,
    },
    SelectionOutsideGroupRegion {
        selection_start: u64,
        selection_end: u64,
        region_start: u64,
        region_end: u64,
    },
    SourceBoundsExceeded {
        track_id: u32,
        required_end: u64,
        source_total_samples: u64,
    },
    InvalidGuideWeight {
        track_id: u32,
        guide_weight_bps: u16,
    },
    PhaseLockRequired {
        track_id: u32,
    },
    InvalidTransientCandidate {
        track_id: u32,
        sample_pos: u64,
        reason: String,
    },
    InvalidStrength {
        strength_bps: u16,
    },
    InvalidSwing {
        swing_bps: i16,
    },
    InvalidExcludeWithin {
        exclude_within_bps: u16,
    },
    InvalidIncludeWithin {
        include_within_bps: u16,
    },
    ExcludeExceedsInclude {
        exclude_within_bps: u16,
        include_within_bps: u16,
    },
    InvalidQuantizeGrid {
        reason: String,
    },
    InvalidCrossfadeConfig {
        reason: String,
    },
    InvalidGapFillConfig {
        reason: String,
    },
    NoSlicesGenerated,
    QuantizeInversionRejected {
        slice_index: usize,
        prev_start: u64,
        proposed_start: u64,
    },
    MonotonicityViolation {
        detail: String,
    },
}

impl fmt::Display for BeatDetectiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率非法：{} Hz，允许范围为 {}..={} Hz",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidTempoMilliBpm { tempo_milli_bpm } => write!(
                f,
                "速度非法：{} 毫拍/分，允许范围为 {}..={} 毫拍/分",
                tempo_milli_bpm, MIN_TEMPO_MILLI_BPM, MAX_TEMPO_MILLI_BPM
            ),
            Self::InvalidSampleRange { start, end } => {
                write!(f, "采样区间非法：起点 {} 必须严格小于终点 {}", start, end)
            }
            Self::InvalidSensitivity { sensitivity_bps } => write!(
                f,
                "瞬态灵敏度非法：{} 万分比，允许范围为 0..={}",
                sensitivity_bps, BPS_SCALE
            ),
            Self::InvalidMinInterval {
                min_interval_samples,
            } => write!(
                f,
                "最小瞬态间隔非法：{} 采样点，必须不少于 {} 采样点",
                min_interval_samples, MIN_SLICE_DURATION_SAMPLES
            ),
            Self::InvalidTriggerPad {
                trigger_pad_samples,
                max_allowed,
            } => write!(
                f,
                "预触发缓冲非法：{} 采样点，允许上限为 {} 采样点",
                trigger_pad_samples, max_allowed
            ),
            Self::EmptyTrackGroup => write!(f, "鼓组轨道列表不能为空"),
            Self::TooManyTracks { count, max_allowed } => write!(
                f,
                "鼓组轨道数量超限：当前 {} 条，上限为 {} 条",
                count, max_allowed
            ),
            Self::DuplicateTrackId { track_id } => {
                write!(f, "鼓组中存在重复轨道编号：{}", track_id)
            }
            Self::UnknownTrackId { track_id } => {
                write!(f, "未在鼓组中找到指定轨道编号：{}", track_id)
            }
            Self::NoGuideTracksConfigured => {
                write!(f, "引导轨模式下至少需要指定一条引导轨")
            }
            Self::TrackRangeMismatch {
                track_id,
                expected_start,
                expected_end,
                actual_start,
                actual_end,
            } => write!(
                f,
                "轨道 {} 的片段区间 [{}..{}) 与鼓组相位锁定基准区间 [{}..{}) 不一致",
                track_id, actual_start, actual_end, expected_start, expected_end
            ),
            Self::SelectionOutsideGroupRegion {
                selection_start,
                selection_end,
                region_start,
                region_end,
            } => write!(
                f,
                "处理选区 [{}..{}) 超出鼓组片段区间 [{}..{})",
                selection_start, selection_end, region_start, region_end
            ),
            Self::SourceBoundsExceeded {
                track_id,
                required_end,
                source_total_samples,
            } => write!(
                f,
                "轨道 {} 所需源素材结束位置 {} 超出源音频总长度 {}",
                track_id, required_end, source_total_samples
            ),
            Self::InvalidGuideWeight {
                track_id,
                guide_weight_bps,
            } => write!(
                f,
                "轨道 {} 的引导权重非法：{} 万分比，允许范围为 1..={}",
                track_id, guide_weight_bps, BPS_SCALE
            ),
            Self::PhaseLockRequired { track_id } => {
                write!(f, "多轨鼓组同步切片要求轨道 {} 开启相位锁定", track_id)
            }
            Self::InvalidTransientCandidate {
                track_id,
                sample_pos,
                reason,
            } => write!(
                f,
                "轨道 {} 在位置 {} 处的瞬态候选点非法：{}",
                track_id, sample_pos, reason
            ),
            Self::InvalidStrength { strength_bps } => write!(
                f,
                "量化强度非法：{} 万分比，允许范围为 0..={}",
                strength_bps, BPS_SCALE
            ),
            Self::InvalidSwing { swing_bps } => write!(
                f,
                "摇摆偏移非法：{} 万分比，允许范围为 -{}..={}",
                swing_bps, MAX_SWING_BPS, MAX_SWING_BPS
            ),
            Self::InvalidExcludeWithin { exclude_within_bps } => write!(
                f,
                "排除窗口非法：{} 万分比，允许范围为 0..={}",
                exclude_within_bps, MAX_EXCLUDE_WITHIN_BPS
            ),
            Self::InvalidIncludeWithin { include_within_bps } => write!(
                f,
                "捕获窗口非法：{} 万分比，允许范围为 1..={}",
                include_within_bps, BPS_SCALE
            ),
            Self::ExcludeExceedsInclude {
                exclude_within_bps,
                include_within_bps,
            } => write!(
                f,
                "排除窗口 {} 万分比不能大于捕获窗口 {} 万分比",
                exclude_within_bps, include_within_bps
            ),
            Self::InvalidQuantizeGrid { reason } => write!(f, "量化网格配置非法：{}", reason),
            Self::InvalidCrossfadeConfig { reason } => {
                write!(f, "接缝交叉淡化配置非法：{}", reason)
            }
            Self::InvalidGapFillConfig { reason } => write!(f, "空白间隙填充配置非法：{}", reason),
            Self::NoSlicesGenerated => write!(f, "未能生成任何有效瞬态切片"),
            Self::QuantizeInversionRejected {
                slice_index,
                prev_start,
                proposed_start,
            } => write!(
                f,
                "第 {} 号切片量化后起点 {} 与前一片起点 {} 发生时序倒挂，已按策略拒绝",
                slice_index, proposed_start, prev_start
            ),
            Self::MonotonicityViolation { detail } => {
                write!(f, "时序单调性审计失败：{}", detail)
            }
        }
    }
}

impl Error for BeatDetectiveError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleRange {
    pub start: u64,
    pub end: u64,
}

impl SampleRange {
    pub fn new(start: u64, end: u64) -> Result<Self, BeatDetectiveError> {
        if start >= end {
            return Err(BeatDetectiveError::InvalidSampleRange { start, end });
        }
        Ok(Self { start, end })
    }

    pub fn len(self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(self) -> bool {
        self.start >= self.end
    }

    pub fn contains(self, sample: u64) -> bool {
        sample >= self.start && sample < self.end
    }

    pub fn contains_range(self, other: Self) -> bool {
        other.start >= self.start && other.end <= self.end
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn intersect(self, other: Self) -> Option<Self> {
        let s = self.start.max(other.start);
        let e = self.end.min(other.end);
        if s < e {
            Some(Self { start: s, end: e })
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DrumTrackRole {
    Kick,
    Snare,
    HiHat,
    Tom,
    Overhead,
    Room,
    Percussion,
    Other,
}

impl DrumTrackRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::Snare => "军鼓",
            Self::HiHat => "踩镲",
            Self::Tom => "通鼓",
            Self::Overhead => "顶部吊麦",
            Self::Room => "房间麦",
            Self::Percussion => "打击乐",
            Self::Other => "其他轨道",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumGroupTrack {
    pub track_id: u32,
    pub name: String,
    pub role: DrumTrackRole,
    pub is_guide_track: bool,
    pub guide_weight_bps: u16,
    pub region_range: SampleRange,
    pub source_offset_samples: u64,
    pub source_total_samples: u64,
    pub phase_locked: bool,
}

impl DrumGroupTrack {
    pub fn validate(&self) -> Result<(), BeatDetectiveError> {
        if self.region_range.is_empty() {
            return Err(BeatDetectiveError::InvalidSampleRange {
                start: self.region_range.start,
                end: self.region_range.end,
            });
        }
        if self.guide_weight_bps == 0 || self.guide_weight_bps > BPS_SCALE {
            return Err(BeatDetectiveError::InvalidGuideWeight {
                track_id: self.track_id,
                guide_weight_bps: self.guide_weight_bps,
            });
        }
        if !self.phase_locked {
            return Err(BeatDetectiveError::PhaseLockRequired {
                track_id: self.track_id,
            });
        }
        let required_end = self
            .source_offset_samples
            .saturating_add(self.region_range.len());
        if required_end > self.source_total_samples {
            return Err(BeatDetectiveError::SourceBoundsExceeded {
                track_id: self.track_id,
                required_end,
                source_total_samples: self.source_total_samples,
            });
        }
        Ok(())
    }

    pub fn head_handle_samples(&self) -> u64 {
        self.source_offset_samples
    }

    pub fn tail_handle_samples(&self) -> u64 {
        let used_end = self
            .source_offset_samples
            .saturating_add(self.region_range.len());
        self.source_total_samples.saturating_sub(used_end)
    }

    pub fn source_position_for_timeline(&self, timeline_sample: u64) -> Option<u64> {
        let offset = timeline_sample.checked_sub(self.region_range.start)?;
        let source_pos = self.source_offset_samples.checked_add(offset)?;
        if source_pos <= self.source_total_samples {
            Some(source_pos)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumGroupSpec {
    pub group_name: String,
    pub sample_rate_hz: u32,
    pub tracks: Vec<DrumGroupTrack>,
}

impl DrumGroupSpec {
    pub fn validate(&self) -> Result<SampleRange, BeatDetectiveError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(BeatDetectiveError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.tracks.is_empty() {
            return Err(BeatDetectiveError::EmptyTrackGroup);
        }
        if self.tracks.len() > MAX_TRACKS_PER_GROUP {
            return Err(BeatDetectiveError::TooManyTracks {
                count: self.tracks.len(),
                max_allowed: MAX_TRACKS_PER_GROUP,
            });
        }
        let mut seen = BTreeSet::new();
        let mut ref_range: Option<SampleRange> = None;
        for track in &self.tracks {
            if !seen.insert(track.track_id) {
                return Err(BeatDetectiveError::DuplicateTrackId {
                    track_id: track.track_id,
                });
            }
            track.validate()?;
            if let Some(expected) = ref_range {
                if track.region_range != expected {
                    return Err(BeatDetectiveError::TrackRangeMismatch {
                        track_id: track.track_id,
                        expected_start: expected.start,
                        expected_end: expected.end,
                        actual_start: track.region_range.start,
                        actual_end: track.region_range.end,
                    });
                }
            } else {
                ref_range = Some(track.region_range);
            }
        }
        match ref_range {
            Some(range) => Ok(range),
            None => Err(BeatDetectiveError::EmptyTrackGroup),
        }
    }

    pub fn track_map(&self) -> BTreeMap<u32, &DrumGroupTrack> {
        let mut map = BTreeMap::new();
        for track in &self.tracks {
            map.insert(track.track_id, track);
        }
        map
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransientPriorityMode {
    GuideTracksOnly,
    WeightedSumAllTracks,
    MasterGuideTrack(u32),
}

impl TransientPriorityMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::GuideTracksOnly => "仅引导轨相位触发",
            Self::WeightedSumAllTracks => "全轨加权融合触发",
            Self::MasterGuideTrack(_) => "指定主引导轨触发",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoincidenceAnchorPolicy {
    EarliestOnset,
    StrongestCandidate,
    WeightedCentroid,
}

impl CoincidenceAnchorPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EarliestOnset => "最早起振锚点",
            Self::StrongestCandidate => "最强瞬态锚点",
            Self::WeightedCentroid => "加权质心锚点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientCandidate {
    pub track_id: u32,
    pub sample_pos: u64,
    pub strength_bps: u16,
    pub peak_db_hundredths: i32,
    pub zero_crossing_offset: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientDetectionConfig {
    pub sensitivity_bps: u16,
    pub min_interval_samples: u64,
    pub trigger_pad_samples: u64,
    pub snap_cut_to_zero_crossing: bool,
    pub merge_window_samples: u64,
    pub coincidence_anchor: CoincidenceAnchorPolicy,
    pub priority_mode: TransientPriorityMode,
}

impl TransientDetectionConfig {
    pub fn validate(&self, group: &DrumGroupSpec) -> Result<(), BeatDetectiveError> {
        if self.sensitivity_bps > BPS_SCALE {
            return Err(BeatDetectiveError::InvalidSensitivity {
                sensitivity_bps: self.sensitivity_bps,
            });
        }
        if self.min_interval_samples < MIN_SLICE_DURATION_SAMPLES {
            return Err(BeatDetectiveError::InvalidMinInterval {
                min_interval_samples: self.min_interval_samples,
            });
        }
        if self.trigger_pad_samples > MAX_TRIGGER_PAD_SAMPLES {
            return Err(BeatDetectiveError::InvalidTriggerPad {
                trigger_pad_samples: self.trigger_pad_samples,
                max_allowed: MAX_TRIGGER_PAD_SAMPLES,
            });
        }
        match self.priority_mode {
            TransientPriorityMode::GuideTracksOnly => {
                if !group.tracks.iter().any(|t| t.is_guide_track) {
                    return Err(BeatDetectiveError::NoGuideTracksConfigured);
                }
            }
            TransientPriorityMode::MasterGuideTrack(master_id) => {
                if !group.tracks.iter().any(|t| t.track_id == master_id) {
                    return Err(BeatDetectiveError::UnknownTrackId {
                        track_id: master_id,
                    });
                }
            }
            TransientPriorityMode::WeightedSumAllTracks => {}
        }
        Ok(())
    }

    pub fn strength_threshold_bps(&self) -> u16 {
        BPS_SCALE.saturating_sub(self.sensitivity_bps)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedTransient {
    pub index: usize,
    pub anchor_sample: u64,
    pub cut_sample: u64,
    pub trigger_pad_applied: u64,
    pub fused_strength_bps: u16,
    pub contributing_tracks: BTreeSet<u32>,
    pub merged_candidate_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransientDetectionReport {
    pub selection: SampleRange,
    pub threshold_bps: u16,
    pub detected: Vec<DetectedTransient>,
    pub total_candidates: usize,
    pub ignored_by_priority_mode: usize,
    pub suppressed_by_sensitivity: usize,
    pub suppressed_by_min_interval: usize,
    pub merged_cross_track_count: usize,
}

impl TransientDetectionReport {
    pub fn summary_zh(&self) -> String {
        format!(
            "瞬态侦测完成：选区 [{}..{})，阈值 {} 万分比，共输入 {} 个候选点，保留 {} 个相位锁定瞬态，灵敏度过滤 {} 个，最小间隔抑制 {} 个，跨轨合并 {} 次。",
            self.selection.start,
            self.selection.end,
            self.threshold_bps,
            self.total_candidates,
            self.detected.len(),
            self.suppressed_by_sensitivity,
            self.suppressed_by_min_interval,
            self.merged_cross_track_count
        )
    }
}

struct WeightedCandidate {
    track_id: u32,
    sample_pos: u64,
    weighted_strength_bps: u16,
    zero_crossing_offset: i32,
}

struct ClusterAccumulator {
    members: Vec<WeightedCandidate>,
    min_pos: u64,
    max_pos: u64,
}

impl ClusterAccumulator {
    fn new(first: WeightedCandidate) -> Self {
        let pos = first.sample_pos;
        Self {
            members: vec![first],
            min_pos: pos,
            max_pos: pos,
        }
    }

    fn can_merge(&self, pos: u64, merge_window_samples: u64) -> bool {
        pos.saturating_sub(self.min_pos) <= merge_window_samples
    }

    fn push(&mut self, item: WeightedCandidate) {
        if item.sample_pos < self.min_pos {
            self.min_pos = item.sample_pos;
        }
        if item.sample_pos > self.max_pos {
            self.max_pos = item.sample_pos;
        }
        self.members.push(item);
    }

    fn finalize(
        &self,
        policy: CoincidenceAnchorPolicy,
        selection: SampleRange,
        trigger_pad_samples: u64,
        snap_cut_to_zero_crossing: bool,
    ) -> DetectedTransient {
        let mut contributing_tracks = BTreeSet::new();
        let mut max_strength: u16 = 0;
        let mut strongest_pos = self.min_pos;
        let mut earliest_zc: i32 = 0;
        let mut strongest_zc: i32 = 0;
        let mut weighted_pos_sum: u128 = 0;
        let mut weight_sum: u128 = 0;

        for (idx, item) in self.members.iter().enumerate() {
            contributing_tracks.insert(item.track_id);
            if idx == 0 || item.sample_pos < self.min_pos {
                earliest_zc = item.zero_crossing_offset;
            }
            if item.weighted_strength_bps > max_strength
                || (item.weighted_strength_bps == max_strength && item.sample_pos < strongest_pos)
            {
                max_strength = item.weighted_strength_bps;
                strongest_pos = item.sample_pos;
                strongest_zc = item.zero_crossing_offset;
            }
            let w = u128::from(item.weighted_strength_bps.max(1));
            weighted_pos_sum = weighted_pos_sum.saturating_add(u128::from(item.sample_pos) * w);
            weight_sum = weight_sum.saturating_add(w);
        }

        let (anchor_sample, zc_offset) = match policy {
            CoincidenceAnchorPolicy::EarliestOnset => (self.min_pos, earliest_zc),
            CoincidenceAnchorPolicy::StrongestCandidate => (strongest_pos, strongest_zc),
            CoincidenceAnchorPolicy::WeightedCentroid => {
                let centroid = if weight_sum > 0 {
                    ((weighted_pos_sum + weight_sum / 2) / weight_sum) as u64
                } else {
                    self.min_pos
                };
                (centroid, strongest_zc)
            }
        };

        let raw_cut = anchor_sample
            .saturating_sub(trigger_pad_samples)
            .max(selection.start);
        let adjusted_cut = if snap_cut_to_zero_crossing {
            apply_signed_offset_clamped(
                raw_cut,
                i64::from(zc_offset),
                selection.start,
                anchor_sample,
            )
        } else {
            raw_cut
        };
        let trigger_pad_applied = anchor_sample.saturating_sub(adjusted_cut);

        DetectedTransient {
            index: 0,
            anchor_sample,
            cut_sample: adjusted_cut,
            trigger_pad_applied,
            fused_strength_bps: max_strength,
            contributing_tracks,
            merged_candidate_count: self.members.len(),
        }
    }
}

fn apply_signed_offset_clamped(base: u64, delta: i64, min_bound: u64, max_bound: u64) -> u64 {
    let shifted = if delta >= 0 {
        base.saturating_add(delta as u64)
    } else {
        base.saturating_sub(delta.unsigned_abs())
    };
    shifted.clamp(min_bound, max_bound)
}

pub fn detect_group_transients(
    group: &DrumGroupSpec,
    candidates: &[TransientCandidate],
    selection: SampleRange,
    config: &TransientDetectionConfig,
) -> Result<TransientDetectionReport, BeatDetectiveError> {
    let group_region = group.validate()?;
    if selection.is_empty() {
        return Err(BeatDetectiveError::InvalidSampleRange {
            start: selection.start,
            end: selection.end,
        });
    }
    if !group_region.contains_range(selection) {
        return Err(BeatDetectiveError::SelectionOutsideGroupRegion {
            selection_start: selection.start,
            selection_end: selection.end,
            region_start: group_region.start,
            region_end: group_region.end,
        });
    }
    config.validate(group)?;

    let track_map = group.track_map();
    let threshold_bps = config.strength_threshold_bps();
    let mut ignored_by_priority_mode = 0usize;
    let mut suppressed_by_sensitivity = 0usize;
    let mut filtered = Vec::new();

    for cand in candidates {
        let track = match track_map.get(&cand.track_id) {
            Some(t) => *t,
            None => {
                return Err(BeatDetectiveError::UnknownTrackId {
                    track_id: cand.track_id,
                });
            }
        };
        if cand.strength_bps > BPS_SCALE {
            return Err(BeatDetectiveError::InvalidTransientCandidate {
                track_id: cand.track_id,
                sample_pos: cand.sample_pos,
                reason: format!("瞬态强度 {} 超过上限 {}", cand.strength_bps, BPS_SCALE),
            });
        }
        if !selection.contains(cand.sample_pos) {
            continue;
        }
        let allowed = match config.priority_mode {
            TransientPriorityMode::GuideTracksOnly => track.is_guide_track,
            TransientPriorityMode::WeightedSumAllTracks => true,
            TransientPriorityMode::MasterGuideTrack(master_id) => track.track_id == master_id,
        };
        if !allowed {
            ignored_by_priority_mode += 1;
            continue;
        }

        let weighted_strength_bps = match config.priority_mode {
            TransientPriorityMode::WeightedSumAllTracks => {
                let prod = u32::from(cand.strength_bps) * u32::from(track.guide_weight_bps);
                ((prod + u32::from(BPS_SCALE) / 2) / u32::from(BPS_SCALE)).min(u32::from(BPS_SCALE))
                    as u16
            }
            TransientPriorityMode::GuideTracksOnly | TransientPriorityMode::MasterGuideTrack(_) => {
                cand.strength_bps
            }
        };

        if weighted_strength_bps < threshold_bps {
            suppressed_by_sensitivity += 1;
            continue;
        }

        filtered.push(WeightedCandidate {
            track_id: cand.track_id,
            sample_pos: cand.sample_pos,
            weighted_strength_bps,
            zero_crossing_offset: cand.zero_crossing_offset,
        });
    }

    filtered.sort_by(|a, b| {
        a.sample_pos
            .cmp(&b.sample_pos)
            .then_with(|| b.weighted_strength_bps.cmp(&a.weighted_strength_bps))
            .then_with(|| a.track_id.cmp(&b.track_id))
    });

    let mut clusters: Vec<ClusterAccumulator> = Vec::new();
    let mut merged_cross_track_count = 0usize;
    for item in filtered {
        if let Some(last) = clusters.last_mut() {
            if last.can_merge(item.sample_pos, config.merge_window_samples) {
                last.push(item);
                merged_cross_track_count += 1;
                continue;
            }
        }
        clusters.push(ClusterAccumulator::new(item));
    }

    let mut accepted: Vec<DetectedTransient> = Vec::new();
    let mut suppressed_by_min_interval = 0usize;

    for cluster in &clusters {
        let mut event = cluster.finalize(
            config.coincidence_anchor,
            selection,
            config.trigger_pad_samples,
            config.snap_cut_to_zero_crossing,
        );
        if let Some(prev) = accepted.last_mut() {
            let delta = event.anchor_sample.saturating_sub(prev.anchor_sample);
            if delta < config.min_interval_samples {
                suppressed_by_min_interval += 1;
                if event.fused_strength_bps > prev.fused_strength_bps {
                    *prev = event;
                }
                continue;
            }
            if event.cut_sample <= prev.cut_sample {
                event.cut_sample = prev
                    .cut_sample
                    .saturating_add(MIN_SLICE_DURATION_SAMPLES)
                    .min(event.anchor_sample);
                event.trigger_pad_applied = event.anchor_sample.saturating_sub(event.cut_sample);
            }
            if event.cut_sample <= prev.cut_sample {
                suppressed_by_min_interval += 1;
                continue;
            }
        }
        accepted.push(event);
    }

    for (idx, item) in accepted.iter_mut().enumerate() {
        item.index = idx;
    }

    Ok(TransientDetectionReport {
        selection,
        threshold_bps,
        detected: accepted,
        total_candidates: candidates.len(),
        ignored_by_priority_mode,
        suppressed_by_sensitivity,
        suppressed_by_min_interval,
        merged_cross_track_count,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackClipSlice {
    pub track_id: u32,
    pub timeline_range: SampleRange,
    pub source_range: SampleRange,
    pub head_handle_available: u64,
    pub tail_handle_available: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseLockedSlice {
    pub slice_index: usize,
    pub transient_anchor: u64,
    pub trigger_pad_applied: u64,
    pub original_range: SampleRange,
    pub track_slices: BTreeMap<u32, TrackClipSlice>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumGroupSlicePlan {
    pub group_name: String,
    pub sample_rate_hz: u32,
    pub selection: SampleRange,
    pub track_order: Vec<u32>,
    pub slices: Vec<PhaseLockedSlice>,
}

impl DrumGroupSlicePlan {
    pub fn max_phase_drift_samples(&self) -> u64 {
        let mut max_drift = 0u64;
        for slice in &self.slices {
            for track_slice in slice.track_slices.values() {
                let start_diff = track_slice
                    .timeline_range
                    .start
                    .abs_diff(slice.original_range.start);
                let end_diff = track_slice
                    .timeline_range
                    .end
                    .abs_diff(slice.original_range.end);
                max_drift = max_drift.max(start_diff).max(end_diff);
            }
        }
        max_drift
    }
}

pub fn slice_drum_group_phase_locked(
    group: &DrumGroupSpec,
    selection: SampleRange,
    transients: &[DetectedTransient],
) -> Result<DrumGroupSlicePlan, BeatDetectiveError> {
    let group_region = group.validate()?;
    if selection.is_empty() {
        return Err(BeatDetectiveError::InvalidSampleRange {
            start: selection.start,
            end: selection.end,
        });
    }
    if !group_region.contains_range(selection) {
        return Err(BeatDetectiveError::SelectionOutsideGroupRegion {
            selection_start: selection.start,
            selection_end: selection.end,
            region_start: group_region.start,
            region_end: group_region.end,
        });
    }
    if transients.is_empty() {
        return Err(BeatDetectiveError::NoSlicesGenerated);
    }

    let mut cut_points: Vec<(u64, u64, u64)> = Vec::new();
    for (idx, tr) in transients.iter().enumerate() {
        if !selection.contains(tr.anchor_sample) {
            return Err(BeatDetectiveError::MonotonicityViolation {
                detail: format!("第 {} 号瞬态锚点 {} 超出选区范围", idx, tr.anchor_sample),
            });
        }
        if tr.cut_sample < selection.start || tr.cut_sample > tr.anchor_sample {
            return Err(BeatDetectiveError::MonotonicityViolation {
                detail: format!(
                    "第 {} 号瞬态切点 {} 不合法（选区起点 {}，锚点 {}）",
                    idx, tr.cut_sample, selection.start, tr.anchor_sample
                ),
            });
        }
        if let Some((prev_cut, prev_anchor, _)) = cut_points.last() {
            if tr.cut_sample <= *prev_cut || tr.anchor_sample <= *prev_anchor {
                return Err(BeatDetectiveError::MonotonicityViolation {
                    detail: format!(
                        "瞬态切点未严格单调递增：第 {} 号切点 {} 不大于前一切点 {}",
                        idx, tr.cut_sample, prev_cut
                    ),
                });
            }
        }
        cut_points.push((tr.cut_sample, tr.anchor_sample, tr.trigger_pad_applied));
    }

    let mut slices = Vec::new();
    if let Some((first_cut, _, _)) = cut_points.first() {
        if *first_cut > selection.start {
            let lead_range = SampleRange::new(selection.start, *first_cut)?;
            let track_slices = build_track_slices_for_range(group, lead_range)?;
            slices.push(PhaseLockedSlice {
                slice_index: 0,
                transient_anchor: selection.start,
                trigger_pad_applied: 0,
                original_range: lead_range,
                track_slices,
            });
        }
    }

    for (idx, (cut_start, anchor, pad)) in cut_points.iter().enumerate() {
        let cut_end = if idx + 1 < cut_points.len() {
            cut_points[idx + 1].0
        } else {
            selection.end
        };
        let range = SampleRange::new(*cut_start, cut_end)?;
        let track_slices = build_track_slices_for_range(group, range)?;
        let slice_index = slices.len();
        slices.push(PhaseLockedSlice {
            slice_index,
            transient_anchor: *anchor,
            trigger_pad_applied: *pad,
            original_range: range,
            track_slices,
        });
    }

    let track_order = group.tracks.iter().map(|t| t.track_id).collect();
    Ok(DrumGroupSlicePlan {
        group_name: group.group_name.clone(),
        sample_rate_hz: group.sample_rate_hz,
        selection,
        track_order,
        slices,
    })
}

fn build_track_slices_for_range(
    group: &DrumGroupSpec,
    timeline_range: SampleRange,
) -> Result<BTreeMap<u32, TrackClipSlice>, BeatDetectiveError> {
    let mut map = BTreeMap::new();
    for track in &group.tracks {
        let source_start = match track.source_position_for_timeline(timeline_range.start) {
            Some(pos) => pos,
            None => {
                return Err(BeatDetectiveError::SourceBoundsExceeded {
                    track_id: track.track_id,
                    required_end: timeline_range.end,
                    source_total_samples: track.source_total_samples,
                });
            }
        };
        let source_end = match track.source_position_for_timeline(timeline_range.end) {
            Some(pos) => pos,
            None => {
                return Err(BeatDetectiveError::SourceBoundsExceeded {
                    track_id: track.track_id,
                    required_end: source_start.saturating_add(timeline_range.len()),
                    source_total_samples: track.source_total_samples,
                });
            }
        };
        let source_range = SampleRange::new(source_start, source_end)?;
        let tail_handle_available = track.source_total_samples.saturating_sub(source_end);
        map.insert(
            track.track_id,
            TrackClipSlice {
                track_id: track.track_id,
                timeline_range,
                source_range,
                head_handle_available: source_start,
                tail_handle_available,
            },
        );
    }
    Ok(map)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridDivision {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
    CustomSamples(u64),
}

impl GridDivision {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符网格",
            Self::Eighth => "八分音符网格",
            Self::Sixteenth => "十六分音符网格",
            Self::ThirtySecond => "三十二分音符网格",
            Self::EighthTriplet => "八分三连音网格",
            Self::SixteenthTriplet => "十六分三连音网格",
            Self::CustomSamples(_) => "自定义采样网格",
        }
    }

    pub fn ticks_per_step(self) -> Option<u64> {
        match self {
            Self::Quarter => Some(PPQ_TICKS_PER_QUARTER),
            Self::Eighth => Some(PPQ_TICKS_PER_QUARTER / 2),
            Self::Sixteenth => Some(PPQ_TICKS_PER_QUARTER / 4),
            Self::ThirtySecond => Some(PPQ_TICKS_PER_QUARTER / 8),
            Self::EighthTriplet => Some(PPQ_TICKS_PER_QUARTER / 3),
            Self::SixteenthTriplet => Some(PPQ_TICKS_PER_QUARTER / 6),
            Self::CustomSamples(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizeGridSpec {
    pub sample_rate_hz: u32,
    pub tempo_milli_bpm: u32,
    pub grid_origin_sample: u64,
    pub division: GridDivision,
    pub swing_bps: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSnapTarget {
    pub grid_index: u64,
    pub grid_sample: u64,
    pub raw_delta_samples: i64,
    pub nominal_step_samples: u64,
}

impl QuantizeGridSpec {
    pub fn validate(&self) -> Result<(), BeatDetectiveError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(BeatDetectiveError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.tempo_milli_bpm < MIN_TEMPO_MILLI_BPM || self.tempo_milli_bpm > MAX_TEMPO_MILLI_BPM
        {
            return Err(BeatDetectiveError::InvalidTempoMilliBpm {
                tempo_milli_bpm: self.tempo_milli_bpm,
            });
        }
        if self.swing_bps < -MAX_SWING_BPS || self.swing_bps > MAX_SWING_BPS {
            return Err(BeatDetectiveError::InvalidSwing {
                swing_bps: self.swing_bps,
            });
        }
        let step = self.nominal_step_samples();
        if step < MIN_SLICE_DURATION_SAMPLES {
            return Err(BeatDetectiveError::InvalidQuantizeGrid {
                reason: format!(
                    "网格步长 {} 采样点过小，不能低于 {} 采样点",
                    step, MIN_SLICE_DURATION_SAMPLES
                ),
            });
        }
        Ok(())
    }

    pub fn nominal_step_samples(&self) -> u64 {
        match self.division {
            GridDivision::CustomSamples(step) => step,
            other => {
                let ticks = other.ticks_per_step().unwrap_or(PPQ_TICKS_PER_QUARTER);
                let num = u128::from(self.sample_rate_hz) * 60_000u128 * u128::from(ticks);
                let den = u128::from(self.tempo_milli_bpm) * u128::from(PPQ_TICKS_PER_QUARTER);
                if den == 0 {
                    0
                } else {
                    ((num + den / 2) / den) as u64
                }
            }
        }
    }

    pub fn grid_sample_at(&self, index: u64) -> u64 {
        let base_step = self.nominal_step_samples();
        let base = self
            .grid_origin_sample
            .saturating_add(index.saturating_mul(base_step));
        if index % 2 == 1 && self.swing_bps != 0 {
            let swing_mag = (u128::from(base_step) * u128::from(self.swing_bps.unsigned_abs())
                + u128::from(BPS_SCALE) / 2)
                / u128::from(BPS_SCALE);
            if self.swing_bps > 0 {
                base.saturating_add(swing_mag as u64)
            } else {
                base.saturating_sub(swing_mag as u64)
            }
        } else {
            base
        }
    }

    pub fn nearest_grid_target(&self, sample_pos: u64) -> GridSnapTarget {
        let step = self.nominal_step_samples().max(1);
        let approx_idx = if sample_pos <= self.grid_origin_sample {
            0
        } else {
            sample_pos.saturating_sub(self.grid_origin_sample) / step
        };
        let start_idx = approx_idx.saturating_sub(1);
        let end_idx = approx_idx.saturating_add(2);

        let mut best_idx = start_idx;
        let mut best_sample = self.grid_sample_at(start_idx);
        let mut best_dist = sample_pos.abs_diff(best_sample);

        for idx in (start_idx + 1)..=end_idx {
            let candidate_sample = self.grid_sample_at(idx);
            let dist = sample_pos.abs_diff(candidate_sample);
            if dist < best_dist {
                best_idx = idx;
                best_sample = candidate_sample;
                best_dist = dist;
            }
        }

        let raw_delta = (best_sample as i128 - sample_pos as i128)
            .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;

        GridSnapTarget {
            grid_index: best_idx,
            grid_sample: best_sample,
            raw_delta_samples: raw_delta,
            nominal_step_samples: step,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeCollisionPolicy {
    ClampWithMinSpacing,
    RejectOnInversion,
    KeepOriginalOnCollision,
}

impl QuantizeCollisionPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClampWithMinSpacing => "最小间距钳位防倒挂",
            Self::RejectOnInversion => "发生倒挂时报错中止",
            Self::KeepOriginalOnCollision => "碰撞时保留原位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SliceConformConfig {
    pub strength_bps: u16,
    pub exclude_within_bps: u16,
    pub include_within_bps: u16,
    pub preserve_first_slice_start: bool,
    pub min_slice_spacing_samples: u64,
    pub collision_policy: QuantizeCollisionPolicy,
}

impl SliceConformConfig {
    pub fn validate(&self) -> Result<(), BeatDetectiveError> {
        if self.strength_bps > BPS_SCALE {
            return Err(BeatDetectiveError::InvalidStrength {
                strength_bps: self.strength_bps,
            });
        }
        if self.exclude_within_bps > MAX_EXCLUDE_WITHIN_BPS {
            return Err(BeatDetectiveError::InvalidExcludeWithin {
                exclude_within_bps: self.exclude_within_bps,
            });
        }
        if self.include_within_bps == 0 || self.include_within_bps > BPS_SCALE {
            return Err(BeatDetectiveError::InvalidIncludeWithin {
                include_within_bps: self.include_within_bps,
            });
        }
        if self.exclude_within_bps > self.include_within_bps {
            return Err(BeatDetectiveError::ExcludeExceedsInclude {
                exclude_within_bps: self.exclude_within_bps,
                include_within_bps: self.include_within_bps,
            });
        }
        if self.min_slice_spacing_samples < MIN_SLICE_DURATION_SAMPLES {
            return Err(BeatDetectiveError::InvalidMinInterval {
                min_interval_samples: self.min_slice_spacing_samples,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeDecision {
    MovedEarlier,
    MovedLater,
    AlreadyOnGrid,
    StrengthZero,
    PreservedFirstSlice,
    ExcludedWithinWindow,
    ExcludedOutsideCaptureWindow,
    ClampedForMonotonicity,
    KeptOriginalForCollision,
}

impl QuantizeDecision {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MovedEarlier => "前移对齐网格",
            Self::MovedLater => "后移对齐网格",
            Self::AlreadyOnGrid => "已在网格准点",
            Self::StrengthZero => "量化强度为零未移动",
            Self::PreservedFirstSlice => "保留首片起点锚定",
            Self::ExcludedWithinWindow => "落入排除窗口保留律动",
            Self::ExcludedOutsideCaptureWindow => "超出捕获窗口未吸附",
            Self::ClampedForMonotonicity => "防时序倒挂钳位",
            Self::KeptOriginalForCollision => "碰撞回退原位",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConformedSlice {
    pub slice_index: usize,
    pub original_range: SampleRange,
    pub conformed_range: SampleRange,
    pub original_transient_anchor: u64,
    pub conformed_transient_anchor: u64,
    pub trigger_pad_applied: u64,
    pub target_grid_index: u64,
    pub target_grid_sample: u64,
    pub raw_grid_delta_samples: i64,
    pub applied_shift_samples: i64,
    pub decision: QuantizeDecision,
    pub track_slices: BTreeMap<u32, TrackClipSlice>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliceConformReport {
    pub group_name: String,
    pub sample_rate_hz: u32,
    pub selection: SampleRange,
    pub track_order: Vec<u32>,
    pub slices: Vec<ConformedSlice>,
    pub moved_earlier_count: usize,
    pub moved_later_count: usize,
    pub excluded_within_count: usize,
    pub excluded_outside_count: usize,
    pub clamped_count: usize,
    pub max_abs_shift_samples: u64,
}

impl SliceConformReport {
    pub fn summary_zh(&self) -> String {
        format!(
            "切片编组量化完成：共 {} 片，前移 {} 片，后移 {} 片，排除窗口保留 {} 片，超捕获窗跳过 {} 片，防倒挂钳位 {} 片，最大位移 {} 采样点。",
            self.slices.len(),
            self.moved_earlier_count,
            self.moved_later_count,
            self.excluded_within_count,
            self.excluded_outside_count,
            self.clamped_count,
            self.max_abs_shift_samples
        )
    }
}

pub fn conform_slices_to_grid(
    slice_plan: &DrumGroupSlicePlan,
    grid: &QuantizeGridSpec,
    config: &SliceConformConfig,
) -> Result<SliceConformReport, BeatDetectiveError> {
    if slice_plan.slices.is_empty() {
        return Err(BeatDetectiveError::NoSlicesGenerated);
    }
    grid.validate()?;
    config.validate()?;

    let mut conformed = Vec::with_capacity(slice_plan.slices.len());
    let mut moved_earlier_count = 0usize;
    let mut moved_later_count = 0usize;
    let mut excluded_within_count = 0usize;
    let mut excluded_outside_count = 0usize;
    let mut clamped_count = 0usize;
    let mut max_abs_shift_samples = 0u64;

    let mut prev_conformed_start: Option<u64> = None;

    for slice in &slice_plan.slices {
        let target = grid.nearest_grid_target(slice.transient_anchor);
        let half_step = (target.nominal_step_samples / 2).max(1);
        let exclude_threshold = (u128::from(half_step) * u128::from(config.exclude_within_bps)
            + u128::from(BPS_SCALE) / 2)
            / u128::from(BPS_SCALE);
        let include_threshold = (u128::from(half_step) * u128::from(config.include_within_bps)
            + u128::from(BPS_SCALE) / 2)
            / u128::from(BPS_SCALE);
        let abs_raw_delta = target.raw_delta_samples.unsigned_abs();

        let (desired_shift, mut decision) =
            if config.preserve_first_slice_start && slice.slice_index == 0 {
                (0i64, QuantizeDecision::PreservedFirstSlice)
            } else if config.strength_bps == 0 {
                (0i64, QuantizeDecision::StrengthZero)
            } else if abs_raw_delta == 0 {
                (0i64, QuantizeDecision::AlreadyOnGrid)
            } else if u128::from(abs_raw_delta) <= exclude_threshold {
                excluded_within_count += 1;
                (0i64, QuantizeDecision::ExcludedWithinWindow)
            } else if u128::from(abs_raw_delta) > include_threshold {
                excluded_outside_count += 1;
                (0i64, QuantizeDecision::ExcludedOutsideCaptureWindow)
            } else {
                let scaled = scale_signed_bps(target.raw_delta_samples, config.strength_bps);
                let dec = if scaled < 0 {
                    QuantizeDecision::MovedEarlier
                } else if scaled > 0 {
                    QuantizeDecision::MovedLater
                } else {
                    QuantizeDecision::AlreadyOnGrid
                };
                (scaled, dec)
            };

        let mut proposed_start = shift_u64_clamped(slice.original_range.start, desired_shift);
        if let Some(prev_start) = prev_conformed_start {
            let min_allowed_start = prev_start.saturating_add(config.min_slice_spacing_samples);
            if proposed_start < min_allowed_start {
                match config.collision_policy {
                    QuantizeCollisionPolicy::RejectOnInversion => {
                        return Err(BeatDetectiveError::QuantizeInversionRejected {
                            slice_index: slice.slice_index,
                            prev_start,
                            proposed_start,
                        });
                    }
                    QuantizeCollisionPolicy::ClampWithMinSpacing => {
                        proposed_start = min_allowed_start;
                        decision = QuantizeDecision::ClampedForMonotonicity;
                        clamped_count += 1;
                    }
                    QuantizeCollisionPolicy::KeepOriginalOnCollision => {
                        if slice.original_range.start >= min_allowed_start {
                            proposed_start = slice.original_range.start;
                            decision = QuantizeDecision::KeptOriginalForCollision;
                        } else {
                            proposed_start = min_allowed_start;
                            decision = QuantizeDecision::ClampedForMonotonicity;
                            clamped_count += 1;
                        }
                    }
                }
            }
        }

        let applied_shift = (proposed_start as i128 - slice.original_range.start as i128)
            .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
        let orig_len = slice.original_range.len();
        let conformed_range =
            SampleRange::new(proposed_start, proposed_start.saturating_add(orig_len))?;
        let conformed_anchor = shift_u64_clamped(slice.transient_anchor, applied_shift);

        match decision {
            QuantizeDecision::MovedEarlier => moved_earlier_count += 1,
            QuantizeDecision::MovedLater => moved_later_count += 1,
            _ => {}
        }
        max_abs_shift_samples = max_abs_shift_samples.max(applied_shift.unsigned_abs());

        let mut shifted_tracks = BTreeMap::new();
        for (track_id, ts) in &slice.track_slices {
            shifted_tracks.insert(
                *track_id,
                TrackClipSlice {
                    track_id: *track_id,
                    timeline_range: conformed_range,
                    source_range: ts.source_range,
                    head_handle_available: ts.head_handle_available,
                    tail_handle_available: ts.tail_handle_available,
                },
            );
        }

        prev_conformed_start = Some(conformed_range.start);
        conformed.push(ConformedSlice {
            slice_index: slice.slice_index,
            original_range: slice.original_range,
            conformed_range,
            original_transient_anchor: slice.transient_anchor,
            conformed_transient_anchor: conformed_anchor,
            trigger_pad_applied: slice.trigger_pad_applied,
            target_grid_index: target.grid_index,
            target_grid_sample: target.grid_sample,
            raw_grid_delta_samples: target.raw_delta_samples,
            applied_shift_samples: applied_shift,
            decision,
            track_slices: shifted_tracks,
        });
    }

    Ok(SliceConformReport {
        group_name: slice_plan.group_name.clone(),
        sample_rate_hz: slice_plan.sample_rate_hz,
        selection: slice_plan.selection,
        track_order: slice_plan.track_order.clone(),
        slices: conformed,
        moved_earlier_count,
        moved_later_count,
        excluded_within_count,
        excluded_outside_count,
        clamped_count,
        max_abs_shift_samples,
    })
}

fn scale_signed_bps(delta: i64, strength_bps: u16) -> i64 {
    let mag = delta.unsigned_abs();
    let scaled_mag = (u128::from(mag) * u128::from(strength_bps) + u128::from(BPS_SCALE) / 2)
        / u128::from(BPS_SCALE);
    let clamped = scaled_mag.min(u128::from(i64::MAX as u64)) as i64;
    if delta < 0 { -clamped } else { clamped }
}

fn shift_u64_clamped(base: u64, delta: i64) -> u64 {
    if delta >= 0 {
        base.saturating_add(delta as u64)
    } else {
        base.saturating_sub(delta.unsigned_abs())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    EqualPower,
    SCurve,
    Linear,
}

impl CrossfadeCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率淡化曲线",
            Self::SCurve => "S 型平滑淡化曲线",
            Self::Linear => "线性淡化曲线",
        }
    }

    pub fn evaluate_gains(self, progress: f64) -> (f64, f64) {
        let t = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::EqualPower => {
                let angle = t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::SCurve => {
                let s = t * t * (3.0 - 2.0 * t);
                (1.0 - s, s)
            }
            Self::Linear => (1.0 - t, t),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeAlignment {
    PreSeam,
    CenteredOnSeam,
    PostSeam,
}

impl CrossfadeAlignment {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreSeam => "接缝前侧对齐",
            Self::CenteredOnSeam => "接缝居中对齐",
            Self::PostSeam => "接缝后侧对齐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GapFillCrossfadeConfig {
    pub fill_gaps_enabled: bool,
    pub max_fill_gap_samples: Option<u64>,
    pub crossfade_enabled: bool,
    pub crossfade_length_samples: u64,
    pub crossfade_curve: CrossfadeCurve,
    pub crossfade_alignment: CrossfadeAlignment,
    pub max_slice_crossfade_fraction_bps: u16,
    pub protect_next_transient: bool,
}

impl GapFillCrossfadeConfig {
    pub fn validate(&self) -> Result<(), BeatDetectiveError> {
        if let Some(max_fill) = self.max_fill_gap_samples {
            if max_fill == 0 {
                return Err(BeatDetectiveError::InvalidGapFillConfig {
                    reason: String::from("最大间隙填充上限不能为 0 采样点"),
                });
            }
        }
        if self.crossfade_length_samples > MAX_CROSSFADE_SAMPLES {
            return Err(BeatDetectiveError::InvalidCrossfadeConfig {
                reason: format!(
                    "交叉淡化长度 {} 超出上限 {} 采样点",
                    self.crossfade_length_samples, MAX_CROSSFADE_SAMPLES
                ),
            });
        }
        if self.crossfade_enabled && self.crossfade_length_samples < 2 {
            return Err(BeatDetectiveError::InvalidCrossfadeConfig {
                reason: format!(
                    "启用交叉淡化时长度至少需要 2 采样点，当前为 {}",
                    self.crossfade_length_samples
                ),
            });
        }
        if self.max_slice_crossfade_fraction_bps == 0
            || self.max_slice_crossfade_fraction_bps > 5_000
        {
            return Err(BeatDetectiveError::InvalidCrossfadeConfig {
                reason: format!(
                    "单侧切片交叉淡化占比上限非法：{} 万分比，允许范围为 1..=5000",
                    self.max_slice_crossfade_fraction_bps
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapFillStatus {
    NoGap,
    FilledFullyByTailExtension {
        extended_samples: u64,
    },
    FilledPartiallyLimitedByHandle {
        requested_samples: u64,
        extended_samples: u64,
        remaining_gap_samples: u64,
    },
    FilledCappedByMaxLimit {
        requested_samples: u64,
        extended_samples: u64,
        remaining_gap_samples: u64,
    },
    UnfilledDisabled {
        gap_samples: u64,
    },
}

impl GapFillStatus {
    pub fn remaining_gap_samples(self) -> u64 {
        match self {
            Self::NoGap | Self::FilledFullyByTailExtension { .. } => 0,
            Self::FilledPartiallyLimitedByHandle {
                remaining_gap_samples,
                ..
            }
            | Self::FilledCappedByMaxLimit {
                remaining_gap_samples,
                ..
            } => remaining_gap_samples,
            Self::UnfilledDisabled { gap_samples } => gap_samples,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NoGap => "无空白间隙",
            Self::FilledFullyByTailExtension { .. } => "尾部延伸完全填充间隙",
            Self::FilledPartiallyLimitedByHandle { .. } => "受源尾余量限制部分填充",
            Self::FilledCappedByMaxLimit { .. } => "受最大填充上限截断",
            Self::UnfilledDisabled { .. } => "未启用间隙填充保留静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeDegradeReason {
    None,
    DisabledByConfig,
    SkippedDueToUnfilledGap,
    ClampedByHandleShortfall,
    ClampedBySliceLengthCap,
    ClampedByTransientProtection,
    ClampedByNeighborCrossfadeCollision,
}

impl CrossfadeDegradeReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "完整交叉淡化",
            Self::DisabledByConfig => "已关闭交叉淡化",
            Self::SkippedDueToUnfilledGap => "存在未填满间隙跳过淡化",
            Self::ClampedByHandleShortfall => "受源素材余量限制裁剪淡化",
            Self::ClampedBySliceLengthCap => "受切片长度占比上限裁剪淡化",
            Self::ClampedByTransientProtection => "为保护下一瞬态起振裁剪淡化",
            Self::ClampedByNeighborCrossfadeCollision => "为防止相邻接缝淡化碰撞裁剪",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamTransitionPlan {
    pub left_slice_index: usize,
    pub right_slice_index: usize,
    pub seam_sample: u64,
    pub raw_gap_or_overlap_samples: i64,
    pub gap_fill_status: GapFillStatus,
    pub overlap_trimmed_samples: u64,
    pub crossfade_window: Option<SampleRange>,
    pub crossfade_curve: CrossfadeCurve,
    pub degrade_reason: CrossfadeDegradeReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinalizedSlice {
    pub slice_index: usize,
    pub final_range: SampleRange,
    pub transient_anchor: u64,
    pub trigger_pad_applied: u64,
    pub applied_shift_samples: i64,
    pub quantize_decision: QuantizeDecision,
    pub track_slices: BTreeMap<u32, TrackClipSlice>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaybackSampleInstruction {
    Silence,
    SingleSlice {
        slice_index: usize,
        source_sample: u64,
        gain: f64,
    },
    CrossfadeBlend {
        left_slice_index: usize,
        left_source_sample: u64,
        left_gain: f64,
        right_slice_index: usize,
        right_source_sample: u64,
        right_gain: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinalizedBeatDetectiveTimeline {
    pub group_name: String,
    pub sample_rate_hz: u32,
    pub selection: SampleRange,
    pub track_order: Vec<u32>,
    pub slices: Vec<FinalizedSlice>,
    pub seams: Vec<SeamTransitionPlan>,
    pub total_gap_samples_filled: u64,
    pub total_overlap_samples_trimmed: u64,
    pub anti_collision_clamped_seams: usize,
}

impl FinalizedBeatDetectiveTimeline {
    pub fn playback_instruction_at(
        &self,
        track_id: u32,
        timeline_sample: u64,
    ) -> Result<PlaybackSampleInstruction, BeatDetectiveError> {
        if !self.track_order.contains(&track_id) {
            return Err(BeatDetectiveError::UnknownTrackId { track_id });
        }
        for seam in &self.seams {
            if let Some(xf) = seam.crossfade_window {
                if xf.contains(timeline_sample) {
                    let left = &self.slices[seam.left_slice_index];
                    let right = &self.slices[seam.right_slice_index];
                    let left_ts = match left.track_slices.get(&track_id) {
                        Some(ts) => ts,
                        None => return Err(BeatDetectiveError::UnknownTrackId { track_id }),
                    };
                    let right_ts = match right.track_slices.get(&track_id) {
                        Some(ts) => ts,
                        None => return Err(BeatDetectiveError::UnknownTrackId { track_id }),
                    };
                    let denom = xf.len().saturating_sub(1).max(1) as f64;
                    let progress = (timeline_sample.saturating_sub(xf.start) as f64) / denom;
                    let (left_gain, right_gain) = seam.crossfade_curve.evaluate_gains(progress);
                    let left_source_sample =
                        resolve_source_sample_for_slice(left_ts, timeline_sample);
                    let right_source_sample =
                        resolve_source_sample_for_slice(right_ts, timeline_sample);
                    return Ok(PlaybackSampleInstruction::CrossfadeBlend {
                        left_slice_index: seam.left_slice_index,
                        left_source_sample,
                        left_gain,
                        right_slice_index: seam.right_slice_index,
                        right_source_sample,
                        right_gain,
                    });
                }
            }
        }
        for slice in &self.slices {
            if slice.final_range.contains(timeline_sample) {
                let ts = match slice.track_slices.get(&track_id) {
                    Some(ts) => ts,
                    None => return Err(BeatDetectiveError::UnknownTrackId { track_id }),
                };
                let offset = timeline_sample.saturating_sub(ts.timeline_range.start);
                return Ok(PlaybackSampleInstruction::SingleSlice {
                    slice_index: slice.slice_index,
                    source_sample: ts.source_range.start.saturating_add(offset),
                    gain: 1.0,
                });
            }
        }
        Ok(PlaybackSampleInstruction::Silence)
    }

    pub fn summary_zh(&self) -> String {
        let active_xf = self
            .seams
            .iter()
            .filter(|s| s.crossfade_window.is_some())
            .count();
        format!(
            "间隙填充与交叉淡化完成：共 {} 片、{} 处接缝，尾部延伸填充 {} 采样点，重叠裁剪 {} 采样点，生效交叉淡化 {} 处，防碰撞裁剪 {} 处。",
            self.slices.len(),
            self.seams.len(),
            self.total_gap_samples_filled,
            self.total_overlap_samples_trimmed,
            active_xf,
            self.anti_collision_clamped_seams
        )
    }
}

fn resolve_source_sample_for_slice(ts: &TrackClipSlice, timeline_sample: u64) -> u64 {
    if timeline_sample >= ts.timeline_range.start {
        let delta = timeline_sample.saturating_sub(ts.timeline_range.start);
        ts.source_range.start.saturating_add(delta)
    } else {
        let before = ts.timeline_range.start.saturating_sub(timeline_sample);
        ts.source_range.start.saturating_sub(before)
    }
}

pub fn fill_gaps_and_plan_crossfades(
    conform_report: &SliceConformReport,
    config: &GapFillCrossfadeConfig,
) -> Result<FinalizedBeatDetectiveTimeline, BeatDetectiveError> {
    if conform_report.slices.is_empty() {
        return Err(BeatDetectiveError::NoSlicesGenerated);
    }
    config.validate()?;

    let mut finalized_slices: Vec<FinalizedSlice> = conform_report
        .slices
        .iter()
        .map(|s| FinalizedSlice {
            slice_index: s.slice_index,
            final_range: s.conformed_range,
            transient_anchor: s.conformed_transient_anchor,
            trigger_pad_applied: s.trigger_pad_applied,
            applied_shift_samples: s.applied_shift_samples,
            quantize_decision: s.decision,
            track_slices: s.track_slices.clone(),
        })
        .collect();

    let mut seams = Vec::with_capacity(finalized_slices.len().saturating_sub(1));
    let mut total_gap_samples_filled = 0u64;
    let mut total_overlap_samples_trimmed = 0u64;

    for idx in 0..finalized_slices.len().saturating_sub(1) {
        let left_end = finalized_slices[idx].final_range.end;
        let right_start = finalized_slices[idx + 1].final_range.start;
        let raw_gap_or_overlap = (right_start as i128 - left_end as i128)
            .clamp(i128::from(i64::MIN), i128::from(i64::MAX))
            as i64;

        let mut gap_fill_status = GapFillStatus::NoGap;
        let mut overlap_trimmed_samples = 0u64;

        if right_start > left_end {
            let gap = right_start.saturating_sub(left_end);
            if !config.fill_gaps_enabled {
                gap_fill_status = GapFillStatus::UnfilledDisabled { gap_samples: gap };
            } else {
                let min_group_tail_handle = finalized_slices[idx]
                    .track_slices
                    .values()
                    .map(|ts| ts.tail_handle_available)
                    .min()
                    .unwrap_or(0);
                let max_by_limit = config.max_fill_gap_samples.unwrap_or(u64::MAX);
                let capped_request = gap.min(max_by_limit);
                let extend = capped_request.min(min_group_tail_handle);

                if extend > 0 {
                    let new_end = left_end.saturating_add(extend);
                    let updated_range =
                        SampleRange::new(finalized_slices[idx].final_range.start, new_end)?;
                    finalized_slices[idx].final_range = updated_range;
                    for ts in finalized_slices[idx].track_slices.values_mut() {
                        ts.timeline_range = updated_range;
                        ts.source_range = SampleRange::new(
                            ts.source_range.start,
                            ts.source_range.end.saturating_add(extend),
                        )?;
                        ts.tail_handle_available = ts.tail_handle_available.saturating_sub(extend);
                    }
                    total_gap_samples_filled = total_gap_samples_filled.saturating_add(extend);
                }

                if extend == gap {
                    gap_fill_status = GapFillStatus::FilledFullyByTailExtension {
                        extended_samples: extend,
                    };
                } else if max_by_limit < gap && extend == max_by_limit {
                    gap_fill_status = GapFillStatus::FilledCappedByMaxLimit {
                        requested_samples: gap,
                        extended_samples: extend,
                        remaining_gap_samples: gap.saturating_sub(extend),
                    };
                } else {
                    gap_fill_status = GapFillStatus::FilledPartiallyLimitedByHandle {
                        requested_samples: gap,
                        extended_samples: extend,
                        remaining_gap_samples: gap.saturating_sub(extend),
                    };
                }
            }
        } else if left_end > right_start {
            let overlap = left_end.saturating_sub(right_start);
            let left_start = finalized_slices[idx].final_range.start;
            if right_start <= left_start {
                return Err(BeatDetectiveError::MonotonicityViolation {
                    detail: format!(
                        "第 {} 号切片重叠裁剪后长度归零（左片起点 {}，右片起点 {}）",
                        idx, left_start, right_start
                    ),
                });
            }
            let trimmed_range = SampleRange::new(left_start, right_start)?;
            finalized_slices[idx].final_range = trimmed_range;
            for ts in finalized_slices[idx].track_slices.values_mut() {
                ts.timeline_range = trimmed_range;
                ts.source_range = SampleRange::new(
                    ts.source_range.start,
                    ts.source_range.end.saturating_sub(overlap),
                )?;
                ts.tail_handle_available = ts.tail_handle_available.saturating_add(overlap);
            }
            overlap_trimmed_samples = overlap;
            total_overlap_samples_trimmed = total_overlap_samples_trimmed.saturating_add(overlap);
        }

        seams.push(SeamTransitionPlan {
            left_slice_index: idx,
            right_slice_index: idx + 1,
            seam_sample: right_start,
            raw_gap_or_overlap_samples: raw_gap_or_overlap,
            gap_fill_status,
            overlap_trimmed_samples,
            crossfade_window: None,
            crossfade_curve: config.crossfade_curve,
            degrade_reason: CrossfadeDegradeReason::DisabledByConfig,
        });
    }

    for seam in &mut seams {
        if !config.crossfade_enabled {
            seam.degrade_reason = CrossfadeDegradeReason::DisabledByConfig;
            continue;
        }
        if seam.gap_fill_status.remaining_gap_samples() > 0 {
            seam.degrade_reason = CrossfadeDegradeReason::SkippedDueToUnfilledGap;
            continue;
        }

        let left = &finalized_slices[seam.left_slice_index];
        let right = &finalized_slices[seam.right_slice_index];
        let seam_pos = seam.seam_sample;

        let (desired_pre, desired_post) = match config.crossfade_alignment {
            CrossfadeAlignment::PreSeam => (config.crossfade_length_samples, 0u64),
            CrossfadeAlignment::CenteredOnSeam => {
                let pre = config.crossfade_length_samples / 2;
                let post = config.crossfade_length_samples.saturating_sub(pre);
                (pre, post)
            }
            CrossfadeAlignment::PostSeam => (0u64, config.crossfade_length_samples),
        };

        let left_len_cap = ((u128::from(left.final_range.len())
            * u128::from(config.max_slice_crossfade_fraction_bps))
            / u128::from(BPS_SCALE)) as u64;
        let right_len_cap = ((u128::from(right.final_range.len())
            * u128::from(config.max_slice_crossfade_fraction_bps))
            / u128::from(BPS_SCALE)) as u64;

        let min_right_head_handle = right
            .track_slices
            .values()
            .map(|ts| ts.head_handle_available)
            .min()
            .unwrap_or(0);
        let min_left_tail_handle = left
            .track_slices
            .values()
            .map(|ts| ts.tail_handle_available)
            .min()
            .unwrap_or(0);

        let mut pre = desired_pre;
        let mut post = desired_post;
        let mut degrade = CrossfadeDegradeReason::None;

        if pre > left_len_cap {
            pre = left_len_cap;
            degrade = CrossfadeDegradeReason::ClampedBySliceLengthCap;
        }
        if post > right_len_cap {
            post = right_len_cap;
            degrade = CrossfadeDegradeReason::ClampedBySliceLengthCap;
        }

        if config.protect_next_transient {
            let max_post_before_transient = right.transient_anchor.saturating_sub(seam_pos);
            if post > max_post_before_transient {
                post = max_post_before_transient;
                degrade = CrossfadeDegradeReason::ClampedByTransientProtection;
            }
        }

        if pre > min_right_head_handle {
            pre = min_right_head_handle;
            degrade = CrossfadeDegradeReason::ClampedByHandleShortfall;
        }
        if post > min_left_tail_handle {
            post = min_left_tail_handle;
            degrade = CrossfadeDegradeReason::ClampedByHandleShortfall;
        }

        let xf_start = seam_pos.saturating_sub(pre).max(left.final_range.start);
        let xf_end = seam_pos.saturating_add(post).min(right.final_range.end);
        if xf_end.saturating_sub(xf_start) >= 2 {
            seam.crossfade_window = Some(SampleRange::new(xf_start, xf_end)?);
            seam.degrade_reason = degrade;
        } else {
            seam.crossfade_window = None;
            seam.degrade_reason = degrade;
        }
    }

    let mut anti_collision_clamped_seams = 0usize;
    for idx in 0..seams.len().saturating_sub(1) {
        let left_xf = seams[idx].crossfade_window;
        let right_xf = seams[idx + 1].crossfade_window;
        if let (Some(a), Some(b)) = (left_xf, right_xf) {
            if a.end > b.start {
                let mid = a.start.saturating_add(b.end) / 2;
                let clamped_mid = mid.clamp(
                    seams[idx].seam_sample.min(b.start),
                    seams[idx + 1].seam_sample.max(a.end),
                );
                let new_a_end = a.end.min(clamped_mid);
                let new_b_start = b.start.max(clamped_mid);

                seams[idx].crossfade_window = if new_a_end.saturating_sub(a.start) >= 2 {
                    Some(SampleRange::new(a.start, new_a_end)?)
                } else {
                    None
                };
                seams[idx].degrade_reason =
                    CrossfadeDegradeReason::ClampedByNeighborCrossfadeCollision;

                seams[idx + 1].crossfade_window = if b.end.saturating_sub(new_b_start) >= 2 {
                    Some(SampleRange::new(new_b_start, b.end)?)
                } else {
                    None
                };
                seams[idx + 1].degrade_reason =
                    CrossfadeDegradeReason::ClampedByNeighborCrossfadeCollision;
                anti_collision_clamped_seams += 1;
            }
        }
    }

    Ok(FinalizedBeatDetectiveTimeline {
        group_name: conform_report.group_name.clone(),
        sample_rate_hz: conform_report.sample_rate_hz,
        selection: conform_report.selection,
        track_order: conform_report.track_order.clone(),
        slices: finalized_slices,
        seams,
        total_gap_samples_filled,
        total_overlap_samples_trimmed,
        anti_collision_clamped_seams,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditSeverity {
    Warning,
    Error,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Warning => "告警",
            Self::Error => "严重违规",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditIssue {
    pub severity: AuditSeverity,
    pub code: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMonotonicityAudit {
    pub passed: bool,
    pub total_slices: usize,
    pub total_tracks: usize,
    pub max_inter_track_phase_drift_samples: u64,
    pub unfilled_gap_count: usize,
    pub total_unfilled_gap_samples: u64,
    pub crossfade_collision_count: usize,
    pub issues: Vec<AuditIssue>,
}

impl TimelineMonotonicityAudit {
    pub fn summary_zh(&self) -> String {
        let status = if self.passed { "通过" } else { "未通过" };
        format!(
            "时序单调性审计{}：共检查 {} 片、{} 条相位锁定轨道，最大轨间相位漂移 {} 采样点，未填满间隙 {} 处（共 {} 采样点），淡化碰撞 {} 处，发现问题 {} 条。",
            status,
            self.total_slices,
            self.total_tracks,
            self.max_inter_track_phase_drift_samples,
            self.unfilled_gap_count,
            self.total_unfilled_gap_samples,
            self.crossfade_collision_count,
            self.issues.len()
        )
    }
}

pub fn audit_finalized_timeline(
    group: &DrumGroupSpec,
    timeline: &FinalizedBeatDetectiveTimeline,
    protect_next_transient: bool,
) -> TimelineMonotonicityAudit {
    let mut issues = Vec::new();
    let track_map = group.track_map();
    let mut max_drift = 0u64;
    let mut unfilled_gap_count = 0usize;
    let mut total_unfilled_gap_samples = 0u64;
    let mut crossfade_collision_count = 0usize;

    if timeline.slices.is_empty() {
        issues.push(AuditIssue {
            severity: AuditSeverity::Error,
            code: String::from("EMPTY_SLICES"),
            message_zh: String::from("最终时间轴不包含任何有效切片"),
        });
    }

    for (idx, slice) in timeline.slices.iter().enumerate() {
        if slice.final_range.is_empty() {
            issues.push(AuditIssue {
                severity: AuditSeverity::Error,
                code: String::from("EMPTY_SLICE_RANGE"),
                message_zh: format!("第 {} 号切片区间为空", idx),
            });
        }
        if slice.track_slices.len() != timeline.track_order.len() {
            issues.push(AuditIssue {
                severity: AuditSeverity::Error,
                code: String::from("TRACK_COUNT_MISMATCH"),
                message_zh: format!(
                    "第 {} 号切片轨道数 {} 与鼓组轨道数 {} 不一致",
                    idx,
                    slice.track_slices.len(),
                    timeline.track_order.len()
                ),
            });
        }
        for (track_id, ts) in &slice.track_slices {
            let start_diff = ts.timeline_range.start.abs_diff(slice.final_range.start);
            let end_diff = ts.timeline_range.end.abs_diff(slice.final_range.end);
            max_drift = max_drift.max(start_diff).max(end_diff);
            if start_diff > 0 || end_diff > 0 {
                issues.push(AuditIssue {
                    severity: AuditSeverity::Error,
                    code: String::from("PHASE_LOCK_DRIFT"),
                    message_zh: format!(
                        "第 {} 号切片中轨道 {} 发生相位锁定漂移（起点差 {}，终点差 {}）",
                        idx, track_id, start_diff, end_diff
                    ),
                });
            }
            if let Some(track) = track_map.get(track_id) {
                if ts.source_range.end > track.source_total_samples {
                    issues.push(AuditIssue {
                        severity: AuditSeverity::Error,
                        code: String::from("SOURCE_OVERFLOW"),
                        message_zh: format!(
                            "第 {} 号切片轨道 {} 源素材终点 {} 超出源长度 {}",
                            idx, track_id, ts.source_range.end, track.source_total_samples
                        ),
                    });
                }
            }
        }

        if idx > 0 {
            let prev = &timeline.slices[idx - 1];
            if slice.final_range.start <= prev.final_range.start {
                issues.push(AuditIssue {
                    severity: AuditSeverity::Error,
                    code: String::from("START_NOT_MONOTONIC"),
                    message_zh: format!(
                        "第 {} 号切片起点 {} 未严格大于前一片起点 {}",
                        idx, slice.final_range.start, prev.final_range.start
                    ),
                });
            }
            if slice.final_range.end <= prev.final_range.end {
                issues.push(AuditIssue {
                    severity: AuditSeverity::Error,
                    code: String::from("END_NOT_MONOTONIC"),
                    message_zh: format!(
                        "第 {} 号切片终点 {} 未严格大于前一片终点 {}",
                        idx, slice.final_range.end, prev.final_range.end
                    ),
                });
            }
            if prev.final_range.end > slice.final_range.start {
                issues.push(AuditIssue {
                    severity: AuditSeverity::Error,
                    code: String::from("SLICE_OVERLAP"),
                    message_zh: format!(
                        "第 {} 号与第 {} 号切片发生时间轴重叠（左终点 {} > 右起点 {}）",
                        idx - 1,
                        idx,
                        prev.final_range.end,
                        slice.final_range.start
                    ),
                });
            }
        }
    }

    let mut prev_xf: Option<(usize, SampleRange)> = None;
    for (seam_idx, seam) in timeline.seams.iter().enumerate() {
        let rem_gap = seam.gap_fill_status.remaining_gap_samples();
        if rem_gap > 0 {
            unfilled_gap_count += 1;
            total_unfilled_gap_samples = total_unfilled_gap_samples.saturating_add(rem_gap);
            issues.push(AuditIssue {
                severity: AuditSeverity::Warning,
                code: String::from("UNFILLED_GAP"),
                message_zh: format!("第 {} 处接缝仍残留 {} 采样点空白间隙", seam_idx, rem_gap),
            });
        }
        if let Some(xf) = seam.crossfade_window {
            if let Some((prev_idx, prev_win)) = prev_xf {
                if prev_win.end > xf.start {
                    crossfade_collision_count += 1;
                    issues.push(AuditIssue {
                        severity: AuditSeverity::Error,
                        code: String::from("CROSSFADE_COLLISION"),
                        message_zh: format!(
                            "第 {} 处与第 {} 处接缝交叉淡化窗口发生碰撞（[{}..{}) 与 [{}..{})）",
                            prev_idx, seam_idx, prev_win.start, prev_win.end, xf.start, xf.end
                        ),
                    });
                }
            }
            if protect_next_transient {
                let right = &timeline.slices[seam.right_slice_index];
                if xf.end > right.transient_anchor {
                    issues.push(AuditIssue {
                        severity: AuditSeverity::Error,
                        code: String::from("TRANSIENT_ENCROACHED"),
                        message_zh: format!(
                            "第 {} 处接缝交叉淡化终点 {} 侵入右侧瞬态起振点 {}",
                            seam_idx, xf.end, right.transient_anchor
                        ),
                    });
                }
            }
            prev_xf = Some((seam_idx, xf));
        }
    }

    let has_error = issues.iter().any(|i| i.severity == AuditSeverity::Error);
    TimelineMonotonicityAudit {
        passed: !has_error,
        total_slices: timeline.slices.len(),
        total_tracks: timeline.track_order.len(),
        max_inter_track_phase_drift_samples: max_drift,
        unfilled_gap_count,
        total_unfilled_gap_samples,
        crossfade_collision_count,
        issues,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatDetectivePreset {
    TightRockDrums,
    NaturalGroovePocket,
    SwingJazzBrushes,
    HighSpeedMetalDoubleKick,
}

impl BeatDetectivePreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TightRockDrums => "紧凑摇滚鼓组预设",
            Self::NaturalGroovePocket => "自然律动口袋预设",
            Self::SwingJazzBrushes => "摇摆爵士鼓刷预设",
            Self::HighSpeedMetalDoubleKick => "高速金属双踩预设",
        }
    }

    pub fn build_configs(
        self,
        sample_rate_hz: u32,
        tempo_milli_bpm: u32,
        grid_origin_sample: u64,
    ) -> (
        TransientDetectionConfig,
        QuantizeGridSpec,
        SliceConformConfig,
        GapFillCrossfadeConfig,
    ) {
        let ms_to_samples = |ms: u64| -> u64 {
            ((u128::from(sample_rate_hz) * u128::from(ms) + 500) / 1000).max(2) as u64
        };
        match self {
            Self::TightRockDrums => (
                TransientDetectionConfig {
                    sensitivity_bps: 7_200,
                    min_interval_samples: ms_to_samples(40).max(MIN_SLICE_DURATION_SAMPLES),
                    trigger_pad_samples: ms_to_samples(5),
                    snap_cut_to_zero_crossing: true,
                    merge_window_samples: ms_to_samples(2),
                    coincidence_anchor: CoincidenceAnchorPolicy::EarliestOnset,
                    priority_mode: TransientPriorityMode::GuideTracksOnly,
                },
                QuantizeGridSpec {
                    sample_rate_hz,
                    tempo_milli_bpm,
                    grid_origin_sample,
                    division: GridDivision::Sixteenth,
                    swing_bps: 0,
                },
                SliceConformConfig {
                    strength_bps: 10_000,
                    exclude_within_bps: 500,
                    include_within_bps: 9_000,
                    preserve_first_slice_start: false,
                    min_slice_spacing_samples: ms_to_samples(20).max(MIN_SLICE_DURATION_SAMPLES),
                    collision_policy: QuantizeCollisionPolicy::ClampWithMinSpacing,
                },
                GapFillCrossfadeConfig {
                    fill_gaps_enabled: true,
                    max_fill_gap_samples: Some(ms_to_samples(80)),
                    crossfade_enabled: true,
                    crossfade_length_samples: ms_to_samples(5),
                    crossfade_curve: CrossfadeCurve::EqualPower,
                    crossfade_alignment: CrossfadeAlignment::PreSeam,
                    max_slice_crossfade_fraction_bps: 2_500,
                    protect_next_transient: true,
                },
            ),
            Self::NaturalGroovePocket => (
                TransientDetectionConfig {
                    sensitivity_bps: 6_500,
                    min_interval_samples: ms_to_samples(50).max(MIN_SLICE_DURATION_SAMPLES),
                    trigger_pad_samples: ms_to_samples(6),
                    snap_cut_to_zero_crossing: true,
                    merge_window_samples: ms_to_samples(3),
                    coincidence_anchor: CoincidenceAnchorPolicy::EarliestOnset,
                    priority_mode: TransientPriorityMode::WeightedSumAllTracks,
                },
                QuantizeGridSpec {
                    sample_rate_hz,
                    tempo_milli_bpm,
                    grid_origin_sample,
                    division: GridDivision::Sixteenth,
                    swing_bps: 0,
                },
                SliceConformConfig {
                    strength_bps: 6_500,
                    exclude_within_bps: 1_800,
                    include_within_bps: 8_500,
                    preserve_first_slice_start: true,
                    min_slice_spacing_samples: ms_to_samples(25).max(MIN_SLICE_DURATION_SAMPLES),
                    collision_policy: QuantizeCollisionPolicy::KeepOriginalOnCollision,
                },
                GapFillCrossfadeConfig {
                    fill_gaps_enabled: true,
                    max_fill_gap_samples: Some(ms_to_samples(100)),
                    crossfade_enabled: true,
                    crossfade_length_samples: ms_to_samples(6),
                    crossfade_curve: CrossfadeCurve::EqualPower,
                    crossfade_alignment: CrossfadeAlignment::PreSeam,
                    max_slice_crossfade_fraction_bps: 2_500,
                    protect_next_transient: true,
                },
            ),
            Self::SwingJazzBrushes => (
                TransientDetectionConfig {
                    sensitivity_bps: 8_000,
                    min_interval_samples: ms_to_samples(60).max(MIN_SLICE_DURATION_SAMPLES),
                    trigger_pad_samples: ms_to_samples(8),
                    snap_cut_to_zero_crossing: true,
                    merge_window_samples: ms_to_samples(4),
                    coincidence_anchor: CoincidenceAnchorPolicy::WeightedCentroid,
                    priority_mode: TransientPriorityMode::WeightedSumAllTracks,
                },
                QuantizeGridSpec {
                    sample_rate_hz,
                    tempo_milli_bpm,
                    grid_origin_sample,
                    division: GridDivision::Eighth,
                    swing_bps: 1_667,
                },
                SliceConformConfig {
                    strength_bps: 5_000,
                    exclude_within_bps: 2_000,
                    include_within_bps: 8_000,
                    preserve_first_slice_start: true,
                    min_slice_spacing_samples: ms_to_samples(30).max(MIN_SLICE_DURATION_SAMPLES),
                    collision_policy: QuantizeCollisionPolicy::KeepOriginalOnCollision,
                },
                GapFillCrossfadeConfig {
                    fill_gaps_enabled: true,
                    max_fill_gap_samples: Some(ms_to_samples(120)),
                    crossfade_enabled: true,
                    crossfade_length_samples: ms_to_samples(8),
                    crossfade_curve: CrossfadeCurve::SCurve,
                    crossfade_alignment: CrossfadeAlignment::PreSeam,
                    max_slice_crossfade_fraction_bps: 3_000,
                    protect_next_transient: true,
                },
            ),
            Self::HighSpeedMetalDoubleKick => (
                TransientDetectionConfig {
                    sensitivity_bps: 8_200,
                    min_interval_samples: ms_to_samples(25).max(MIN_SLICE_DURATION_SAMPLES),
                    trigger_pad_samples: ms_to_samples(2),
                    snap_cut_to_zero_crossing: false,
                    merge_window_samples: ms_to_samples(1),
                    coincidence_anchor: CoincidenceAnchorPolicy::StrongestCandidate,
                    priority_mode: TransientPriorityMode::GuideTracksOnly,
                },
                QuantizeGridSpec {
                    sample_rate_hz,
                    tempo_milli_bpm,
                    grid_origin_sample,
                    division: GridDivision::ThirtySecond,
                    swing_bps: 0,
                },
                SliceConformConfig {
                    strength_bps: 9_500,
                    exclude_within_bps: 400,
                    include_within_bps: 9_500,
                    preserve_first_slice_start: false,
                    min_slice_spacing_samples: ms_to_samples(12).max(MIN_SLICE_DURATION_SAMPLES),
                    collision_policy: QuantizeCollisionPolicy::ClampWithMinSpacing,
                },
                GapFillCrossfadeConfig {
                    fill_gaps_enabled: true,
                    max_fill_gap_samples: Some(ms_to_samples(40)),
                    crossfade_enabled: true,
                    crossfade_length_samples: ms_to_samples(2),
                    crossfade_curve: CrossfadeCurve::Linear,
                    crossfade_alignment: CrossfadeAlignment::PreSeam,
                    max_slice_crossfade_fraction_bps: 2_000,
                    protect_next_transient: true,
                },
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeatDetectivePipelineResult {
    pub detection: TransientDetectionReport,
    pub slice_plan: DrumGroupSlicePlan,
    pub conform: SliceConformReport,
    pub timeline: FinalizedBeatDetectiveTimeline,
    pub audit: TimelineMonotonicityAudit,
}

impl BeatDetectivePipelineResult {
    pub fn summary_zh(&self) -> String {
        format!(
            "{} {} {} {}",
            self.detection.summary_zh(),
            self.conform.summary_zh(),
            self.timeline.summary_zh(),
            self.audit.summary_zh()
        )
    }
}

pub fn run_beat_detective_pipeline(
    group: &DrumGroupSpec,
    candidates: &[TransientCandidate],
    selection: SampleRange,
    detection_cfg: &TransientDetectionConfig,
    grid_spec: &QuantizeGridSpec,
    conform_cfg: &SliceConformConfig,
    gap_xf_cfg: &GapFillCrossfadeConfig,
) -> Result<BeatDetectivePipelineResult, BeatDetectiveError> {
    let detection = detect_group_transients(group, candidates, selection, detection_cfg)?;
    let slice_plan = slice_drum_group_phase_locked(group, selection, &detection.detected)?;
    let conform = conform_slices_to_grid(&slice_plan, grid_spec, conform_cfg)?;
    let timeline = fill_gaps_and_plan_crossfades(&conform, gap_xf_cfg)?;
    let audit = audit_finalized_timeline(group, &timeline, gap_xf_cfg.protect_next_transient);
    if !audit.passed {
        return Err(BeatDetectiveError::MonotonicityViolation {
            detail: audit.summary_zh(),
        });
    }
    Ok(BeatDetectivePipelineResult {
        detection,
        slice_plan,
        conform,
        timeline,
        audit,
    })
}

#[cfg(test)]
mod tests;
