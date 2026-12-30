use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::TrackId;

pub const VOCAL_ALIGN_COMPING_EXT_KEY: &str = "vocal_align_comping_v1";
pub const VOCAL_ALIGN_COMPING_SCHEMA_VERSION: u32 = 1;

pub const MIN_TIGHTNESS: f32 = 0.0;
pub const MAX_TIGHTNESS: f32 = 1.0;
pub const MIN_FORMANT_PRESERVE: f32 = 0.0;
pub const MAX_FORMANT_PRESERVE: f32 = 1.0;
pub const MIN_MAX_WARP_MS: f32 = 50.0;
pub const MAX_MAX_WARP_MS: f32 = 500.0;
pub const DEFAULT_MAX_WARP_MS: f32 = 250.0;
pub const MIN_CLEAN_GAIN_DB: f32 = -48.0;
pub const MAX_CLEAN_GAIN_DB: f32 = 6.0;
pub const DEFAULT_BREATH_GAIN_DB: f32 = -12.0;
pub const DEFAULT_SIBILANCE_GAIN_DB: f32 = -6.0;
pub const MIN_CROSSFADE_MS: f32 = 2.0;
pub const MAX_CROSSFADE_MS: f32 = 100.0;
pub const DEFAULT_CROSSFADE_MS: f32 = 10.0;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const DEFAULT_HISTORY_CAPACITY: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct VocalGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct VocalSegmentId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum VocalSegmentKind {
    Vowel,
    Breath,
    Sibilance,
    UnvoicedOther,
}

impl VocalSegmentKind {
    pub const fn display_label_zh(self) -> &'static str {
        match self {
            Self::Vowel => "元音",
            Self::Breath => "呼吸音",
            Self::Sibilance => "齿音",
            Self::UnvoicedOther => "其他清音",
        }
    }

    pub const fn default_gain_db(self) -> f32 {
        match self {
            Self::Vowel | Self::UnvoicedOther => 0.0,
            Self::Breath => DEFAULT_BREATH_GAIN_DB,
            Self::Sibilance => DEFAULT_SIBILANCE_GAIN_DB,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum VocalAuditionMode {
    #[default]
    CompResult,
    RawUnaligned,
    GuideSolo,
    SelectedTakeSolo,
    BypassClean,
}

impl VocalAuditionMode {
    pub const fn display_label_zh(self) -> &'static str {
        match self {
            Self::CompResult => "拼接结果",
            Self::RawUnaligned => "原始未对齐",
            Self::GuideSolo => "领唱独奏",
            Self::SelectedTakeSolo => "当前片段独奏",
            Self::BypassClean => "旁路呼吸齿音",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarpAnchorPoint {
    pub guide_frame: u64,
    pub dub_frame: u64,
    pub is_transient_locked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VocalAlignTrackConfig {
    pub track_id: TrackId,
    pub enabled: bool,
    pub time_tightness: f32,
    pub pitch_tightness: f32,
    pub formant_preserve: f32,
    pub max_warp_ms: f32,
    pub anchors: Vec<WarpAnchorPoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VocalCleanSegmentOverride {
    pub segment_id: VocalSegmentId,
    pub kind: VocalSegmentKind,
    pub start_frame: u64,
    pub end_frame: u64,
    pub gain_db: f32,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuickSwipeRegion {
    pub region_id: u64,
    pub take_lane_index: usize,
    pub start_frame: u64,
    pub end_frame: u64,
    pub left_fade_frames: u32,
    pub right_fade_frames: u32,
}

impl QuickSwipeRegion {
    pub const fn frame_len(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VocalTakeLane {
    pub lane_index: usize,
    pub label: String,
    pub track_take_ids: BTreeMap<TrackId, u64>,
    pub start_frame: u64,
    pub end_frame: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VocalAlignCompGroup {
    pub group_id: VocalGroupId,
    pub name: String,
    pub sample_rate: u32,
    pub guide_track_id: TrackId,
    pub linked_comping: bool,
    pub default_crossfade_frames: u32,
    pub align_tracks: BTreeMap<TrackId, VocalAlignTrackConfig>,
    pub take_lanes: Vec<VocalTakeLane>,
    pub swipe_regions: Vec<QuickSwipeRegion>,
    pub track_swipe_overrides: BTreeMap<TrackId, Vec<QuickSwipeRegion>>,
    pub clean_segments: BTreeMap<TrackId, Vec<VocalCleanSegmentOverride>>,
    pub next_region_id: u64,
    pub active_selected_take_lane: Option<usize>,
}

impl VocalAlignCompGroup {
    pub fn new(
        group_id: VocalGroupId,
        name: String,
        sample_rate: u32,
        guide_track_id: TrackId,
    ) -> Result<Self, VocalWorkbenchError> {
        if name.trim().is_empty() {
            return Err(VocalWorkbenchError::EmptyGroupName);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate) {
            return Err(VocalWorkbenchError::InvalidSampleRate(sample_rate));
        }
        let default_crossfade_frames = crossfade_ms_to_frames(sample_rate, DEFAULT_CROSSFADE_MS);
        Ok(Self {
            group_id,
            name,
            sample_rate,
            guide_track_id,
            linked_comping: true,
            default_crossfade_frames,
            align_tracks: BTreeMap::new(),
            take_lanes: Vec::new(),
            swipe_regions: Vec::new(),
            track_swipe_overrides: BTreeMap::new(),
            clean_segments: BTreeMap::new(),
            next_region_id: 1,
            active_selected_take_lane: None,
        })
    }

    pub fn add_align_track(
        &mut self,
        config: VocalAlignTrackConfig,
    ) -> Result<(), VocalWorkbenchError> {
        config.validate()?;
        self.align_tracks.insert(config.track_id, config);
        Ok(())
    }

    pub fn add_take_lane(
        &mut self,
        label: String,
        start_frame: u64,
        end_frame: u64,
        track_take_ids: BTreeMap<TrackId, u64>,
    ) -> Result<usize, VocalWorkbenchError> {
        if start_frame >= end_frame {
            return Err(VocalWorkbenchError::InvalidFrameRange {
                start_frame,
                end_frame,
            });
        }
        let lane_index = self.take_lanes.len();
        self.take_lanes.push(VocalTakeLane {
            lane_index,
            label,
            track_take_ids,
            start_frame,
            end_frame,
        });
        Ok(lane_index)
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct VocalWorkbenchState {
    pub groups: BTreeMap<VocalGroupId, VocalAlignCompGroup>,
    pub audition_mode: VocalAuditionMode,
    pub revision: u64,
}

impl VocalWorkbenchState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_group(&mut self, group: VocalAlignCompGroup) -> Result<(), VocalWorkbenchError> {
        if self.groups.contains_key(&group.group_id) {
            return Err(VocalWorkbenchError::DuplicateGroupId(group.group_id));
        }
        self.groups.insert(group.group_id, group);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum VocalWorkbenchCommand {
    QuickSwipeSelect {
        group_id: VocalGroupId,
        take_lane_index: usize,
        start_frame: u64,
        end_frame: u64,
        linked_all_tracks: bool,
    },
    MoveSwipeBoundary {
        group_id: VocalGroupId,
        region_id: u64,
        new_boundary_frame: u64,
        is_right_edge: bool,
    },
    SetAlignParams {
        group_id: VocalGroupId,
        track_id: TrackId,
        time_tightness: f32,
        pitch_tightness: f32,
        formant_preserve: f32,
    },
    SetSegmentGain {
        group_id: VocalGroupId,
        track_id: TrackId,
        segment_id: VocalSegmentId,
        gain_db: f32,
        bypassed: bool,
    },
    SetAuditionMode {
        mode: VocalAuditionMode,
    },
    BatchTransaction {
        label: String,
        commands: Vec<VocalWorkbenchCommand>,
    },
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum VocalWorkbenchError {
    #[error("未找到指定的人声编组")]
    GroupNotFound(VocalGroupId),
    #[error("人声编组标识重复")]
    DuplicateGroupId(VocalGroupId),
    #[error("编组标识与索引键不一致")]
    GroupIdMismatch {
        key: VocalGroupId,
        inner: VocalGroupId,
    },
    #[error("未找到指定轨道")]
    TrackNotFound {
        group_id: VocalGroupId,
        track_id: TrackId,
    },
    #[error("未找到指定拼接区间")]
    RegionNotFound {
        group_id: VocalGroupId,
        region_id: u64,
    },
    #[error("未找到指定呼吸或齿音分段")]
    SegmentNotFound {
        group_id: VocalGroupId,
        track_id: TrackId,
        segment_id: VocalSegmentId,
    },
    #[error("泳道索引超出范围")]
    TakeLaneOutOfRange {
        group_id: VocalGroupId,
        take_lane_index: usize,
        take_lane_count: usize,
    },
    #[error("无效的采样帧区间")]
    InvalidFrameRange { start_frame: u64, end_frame: u64 },
    #[error("边界移动超出允许范围")]
    BoundaryOutOfBounds {
        region_id: u64,
        new_boundary_frame: u64,
    },
    #[error("参数数值超出有效范围")]
    InvalidParameter {
        field: &'static str,
        value: f32,
        min: f32,
        max: f32,
    },
    #[error("对齐锚点未保持严格单调递增")]
    NonMonotonicAnchors { index: usize },
    #[error("拼接区间存在重叠或空洞")]
    InvalidSwipeSequence { index: usize },
    #[error("交叉淡化长度超过区间长度的一半")]
    CrossfadeExceedsHalfRegion {
        region_id: u64,
        fade_frames: u32,
        region_len: u64,
    },
    #[error("呼吸或齿音分段存在时间重叠")]
    OverlappingCleanSegments {
        first: VocalSegmentId,
        second: VocalSegmentId,
    },
    #[error("编组名称不能为空")]
    EmptyGroupName,
    #[error("采样率超出有效范围")]
    InvalidSampleRate(u32),
    #[error("批量事务不能为空")]
    EmptyBatchTransaction,
    #[error("修订版本号溢出")]
    RevisionOverflow,
    #[error("不支持的持久化结构版本")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("序列化失败：{0}")]
    Serialization(String),
    #[error("反序列化失败：{0}")]
    Deserialization(String),
}

pub fn crossfade_ms_to_frames(sample_rate: u32, crossfade_ms: f32) -> u32 {
    let clamped_ms = crossfade_ms.clamp(MIN_CROSSFADE_MS, MAX_CROSSFADE_MS);
    let frames = (f64::from(sample_rate) * f64::from(clamped_ms) / 1000.0).round();
    if !frames.is_finite() || frames <= 0.0 {
        return 0;
    }
    if frames >= f64::from(u32::MAX) {
        return u32::MAX;
    }
    frames as u32
}

pub fn validate_finite_in_range(
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<f32, VocalWorkbenchError> {
    if !value.is_finite() || value < min || value > max {
        return Err(VocalWorkbenchError::InvalidParameter {
            field,
            value,
            min,
            max,
        });
    }
    Ok(value)
}
