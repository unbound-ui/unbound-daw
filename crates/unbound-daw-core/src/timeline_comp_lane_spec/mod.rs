use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const TIMELINE_COMP_LANE_SPEC_SCHEMA: &str = "timeline_comp_lane_spec_v1";
pub const DEFAULT_COMP_CROSSFADE_MS: f64 = 10.0;
pub const MIN_COMP_CROSSFADE_MS: f64 = 2.0;
pub const MAX_COMP_CROSSFADE_MS: f64 = 50.0;
pub const MAX_TAKES_PER_LANE: usize = 64;
pub const MAX_REGIONS_PER_LANE: usize = 4096;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompTakeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompRegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompSeamKey {
    pub left_region_id: CompRegionId,
    pub right_region_id: CompRegionId,
    pub boundary_frame: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfadeCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

impl CrossfadeCurveKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率",
            Self::Linear => "线性",
            Self::SCurve => "S形曲线",
            Self::Logarithmic => "对数",
        }
    }

    const fn discriminant_byte(self) -> u8 {
        match self {
            Self::EqualPower => 1,
            Self::Linear => 2,
            Self::SCurve => 3,
            Self::Logarithmic => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeSpec {
    pub duration_ms: f64,
    pub curve: CrossfadeCurveKind,
    pub zero_cross_snap: bool,
}

impl Default for CrossfadeSpec {
    fn default() -> Self {
        Self {
            duration_ms: DEFAULT_COMP_CROSSFADE_MS,
            curve: CrossfadeCurveKind::EqualPower,
            zero_cross_snap: true,
        }
    }
}

impl CrossfadeSpec {
    pub fn validate(self) -> Result<Self, CompLaneError> {
        if !self.duration_ms.is_finite() {
            return Err(CompLaneError::NonFiniteCrossfadeParameter);
        }
        if self.duration_ms < MIN_COMP_CROSSFADE_MS || self.duration_ms > MAX_COMP_CROSSFADE_MS {
            return Err(CompLaneError::InvalidCrossfadeDuration {
                duration_ms: self.duration_ms,
            });
        }
        Ok(self)
    }

    pub fn duration_frames(self, sample_rate_hz: u32) -> Result<u64, CompLaneError> {
        let valid = self.validate()?;
        if sample_rate_hz == 0 {
            return Err(CompLaneError::InvalidSampleRate(sample_rate_hz));
        }
        let raw = (valid.duration_ms * f64::from(sample_rate_hz)) / 1000.0;
        let rounded = raw.round();
        if !rounded.is_finite() || rounded < 1.0 {
            return Ok(1);
        }
        Ok(rounded as u64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompTakeInfo {
    pub take_id: CompTakeId,
    pub label: String,
    pub start_frame: u64,
    pub end_frame: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub muted: bool,
}

impl CompTakeInfo {
    pub const fn length_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompRegion {
    pub region_id: CompRegionId,
    pub take_id: CompTakeId,
    pub start_frame: u64,
    pub end_frame: u64,
    pub source_offset_frames: u64,
    pub muted: bool,
}

impl CompRegion {
    pub const fn length_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn is_continuous_with(&self, next: &Self) -> bool {
        if self.take_id != next.take_id
            || self.muted != next.muted
            || self.end_frame != next.start_frame
        {
            return false;
        }
        self.source_offset_frames
            .checked_add(self.length_frames())
            .is_some_and(|expected_offset| expected_offset == next.source_offset_frames)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwipeResolution {
    pub inserted_region_id: CompRegionId,
    pub removed_region_ids: Vec<CompRegionId>,
    pub trimmed_region_ids: Vec<CompRegionId>,
    pub split_region_ids: Vec<CompRegionId>,
    pub merged_adjacent: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompCrossfadeSeam {
    pub key: CompSeamKey,
    pub left_take_id: CompTakeId,
    pub right_take_id: CompTakeId,
    pub overlap_start_frame: u64,
    pub overlap_end_frame: u64,
    pub requested_frames: u64,
    pub applied_frames: u64,
    pub clamped: bool,
    pub curve: CrossfadeCurveKind,
    pub zero_cross_snap: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedCompClip {
    pub clip_index: usize,
    pub region_id: CompRegionId,
    pub take_id: CompTakeId,
    pub start_frame: u64,
    pub end_frame: u64,
    pub source_offset_frames: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub fade_in_curve: CrossfadeCurveKind,
    pub fade_out_curve: CrossfadeCurveKind,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompLaneAuditReport {
    pub schema_version: &'static str,
    pub lane_id: CompLaneId,
    pub sample_rate_hz: u32,
    pub revision: u64,
    pub take_count: usize,
    pub active_region_count: usize,
    pub flattened_clip_count: usize,
    pub seam_count: usize,
    pub clamped_seam_count: usize,
    pub gap_count: usize,
    pub total_covered_frames: u64,
    pub take_usage_frames: BTreeMap<CompTakeId, u64>,
    pub take_usage_regions: BTreeMap<CompTakeId, usize>,
    pub fnv1a_64: u64,
    pub fnv1a_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedCompPlan {
    pub clips: Vec<FlattenedCompClip>,
    pub seams: BTreeMap<CompSeamKey, CompCrossfadeSeam>,
    pub audit: CompLaneAuditReport,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompLaneError {
    InvalidSampleRate(u32),
    InvalidTakeLabel,
    InvalidTakeRange {
        take_id: CompTakeId,
        start_frame: u64,
        end_frame: u64,
    },
    DuplicateTakeId(CompTakeId),
    TakeLimitExceeded {
        max_takes: usize,
    },
    TakeNotFound(CompTakeId),
    InvalidSelectionRange {
        start_frame: u64,
        end_frame: u64,
    },
    SelectionOutOfTakeBounds {
        take_id: CompTakeId,
        start_frame: u64,
        end_frame: u64,
        take_start_frame: u64,
        take_end_frame: u64,
    },
    RegionLimitExceeded {
        max_regions: usize,
    },
    SeamNotFound(CompSeamKey),
    NonFiniteCrossfadeParameter,
    InvalidCrossfadeDuration {
        duration_ms: f64,
    },
    AuditDigestMismatch {
        expected: u64,
        actual: u64,
    },
    FrameOverflow,
}

impl fmt::Display for CompLaneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率必须大于零，当前值为 {rate}")
            }
            Self::InvalidTakeLabel => write!(f, "录音遍次名称不能为空"),
            Self::InvalidTakeRange {
                take_id,
                start_frame,
                end_frame,
            } => write!(
                f,
                "录音遍次 {} 的时间范围无效：起始帧 {start_frame} 必须小于结束帧 {end_frame}",
                take_id.0
            ),
            Self::DuplicateTakeId(take_id) => {
                write!(f, "录音遍次编号 {} 已存在", take_id.0)
            }
            Self::TakeLimitExceeded { max_takes } => {
                write!(f, "精选通道录音遍次数量超出上限（最多 {max_takes} 遍）")
            }
            Self::TakeNotFound(take_id) => {
                write!(f, "找不到指定的录音遍次编号：{}", take_id.0)
            }
            Self::InvalidSelectionRange {
                start_frame,
                end_frame,
            } => write!(
                f,
                "划选区间无效：起始帧 {start_frame} 必须小于结束帧 {end_frame}"
            ),
            Self::SelectionOutOfTakeBounds {
                take_id,
                start_frame,
                end_frame,
                take_start_frame,
                take_end_frame,
            } => write!(
                f,
                "划选区间 [{start_frame}, {end_frame}) 超出录音遍次 {} 的有效范围 [{take_start_frame}, {take_end_frame})",
                take_id.0
            ),
            Self::RegionLimitExceeded { max_regions } => {
                write!(f, "精选通道切片数量超出上限（最多 {max_regions} 段）")
            }
            Self::SeamNotFound(key) => write!(
                f,
                "找不到指定的交叉淡化边界（帧位置 {}，左切片 {}，右切片 {}）",
                key.boundary_frame, key.left_region_id.0, key.right_region_id.0
            ),
            Self::NonFiniteCrossfadeParameter => {
                write!(f, "交叉淡化参数包含非有限数值")
            }
            Self::InvalidCrossfadeDuration { duration_ms } => write!(
                f,
                "交叉淡化时长 {duration_ms} 毫秒超出允许范围（{MIN_COMP_CROSSFADE_MS} 至 {MAX_COMP_CROSSFADE_MS} 毫秒）"
            ),
            Self::AuditDigestMismatch { expected, actual } => write!(
                f,
                "展平审计摘要不匹配：期望 {expected:#018x}，实际 {actual:#018x}"
            ),
            Self::FrameOverflow => write!(f, "采样帧位置计算发生溢出"),
        }
    }
}

impl Error for CompLaneError {}

#[derive(Debug, Clone)]
pub struct CompLaneState {
    lane_id: CompLaneId,
    sample_rate_hz: u32,
    revision: u64,
    next_region_id: u64,
    default_crossfade: CrossfadeSpec,
    takes: BTreeMap<CompTakeId, CompTakeInfo>,
    regions_by_start: BTreeMap<u64, CompRegion>,
    seam_overrides: BTreeMap<CompSeamKey, CrossfadeSpec>,
    seams: BTreeMap<CompSeamKey, CompCrossfadeSeam>,
}

impl CompLaneState {
    pub fn new(
        lane_id: CompLaneId,
        sample_rate_hz: u32,
        default_crossfade: CrossfadeSpec,
    ) -> Result<Self, CompLaneError> {
        if sample_rate_hz == 0 {
            return Err(CompLaneError::InvalidSampleRate(sample_rate_hz));
        }
        let validated = default_crossfade.validate()?;
        Ok(Self {
            lane_id,
            sample_rate_hz,
            revision: 0,
            next_region_id: 1,
            default_crossfade: validated,
            takes: BTreeMap::new(),
            regions_by_start: BTreeMap::new(),
            seam_overrides: BTreeMap::new(),
            seams: BTreeMap::new(),
        })
    }

    pub const fn lane_id(&self) -> CompLaneId {
        self.lane_id
    }

    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub const fn default_crossfade(&self) -> CrossfadeSpec {
        self.default_crossfade
    }

    pub fn takes(&self) -> &BTreeMap<CompTakeId, CompTakeInfo> {
        &self.takes
    }

    pub fn regions(&self) -> &BTreeMap<u64, CompRegion> {
        &self.regions_by_start
    }

    pub fn seams(&self) -> &BTreeMap<CompSeamKey, CompCrossfadeSeam> {
        &self.seams
    }

    pub fn register_take(&mut self, take: CompTakeInfo) -> Result<(), CompLaneError> {
        if take.label.trim().is_empty() {
            return Err(CompLaneError::InvalidTakeLabel);
        }
        if take.start_frame >= take.end_frame {
            return Err(CompLaneError::InvalidTakeRange {
                take_id: take.take_id,
                start_frame: take.start_frame,
                end_frame: take.end_frame,
            });
        }
        if self.takes.contains_key(&take.take_id) {
            return Err(CompLaneError::DuplicateTakeId(take.take_id));
        }
        if self.takes.len() >= MAX_TAKES_PER_LANE {
            return Err(CompLaneError::TakeLimitExceeded {
                max_takes: MAX_TAKES_PER_LANE,
            });
        }
        self.takes.insert(take.take_id, take);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_default_crossfade(&mut self, spec: CrossfadeSpec) -> Result<(), CompLaneError> {
        self.default_crossfade = spec.validate()?;
        self.recompute_seams()?;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn swipe_select(
        &mut self,
        take_id: CompTakeId,
        start_frame: u64,
        end_frame: u64,
        merge_adjacent: bool,
    ) -> Result<SwipeResolution, CompLaneError> {
        if start_frame >= end_frame {
            return Err(CompLaneError::InvalidSelectionRange {
                start_frame,
                end_frame,
            });
        }
        let take = self
            .takes
            .get(&take_id)
            .ok_or(CompLaneError::TakeNotFound(take_id))?;
        if start_frame < take.start_frame || end_frame > take.end_frame {
            return Err(CompLaneError::SelectionOutOfTakeBounds {
                take_id,
                start_frame,
                end_frame,
                take_start_frame: take.start_frame,
                take_end_frame: take.end_frame,
            });
        }

        let source_offset_frames = start_frame
            .checked_sub(take.start_frame)
            .ok_or(CompLaneError::FrameOverflow)?;
        let take_muted = take.muted;

        let mut next_regions = BTreeMap::new();
        let mut removed_region_ids = Vec::new();
        let mut trimmed_region_ids = Vec::new();
        let mut split_region_ids = Vec::new();
        let mut next_id = self.next_region_id;

        for existing in self.regions_by_start.values() {
            if existing.end_frame <= start_frame || existing.start_frame >= end_frame {
                next_regions.insert(existing.start_frame, existing.clone());
                continue;
            }
            if existing.start_frame >= start_frame && existing.end_frame <= end_frame {
                removed_region_ids.push(existing.region_id);
                continue;
            }
            if existing.start_frame < start_frame && existing.end_frame > end_frame {
                let left = CompRegion {
                    region_id: existing.region_id,
                    take_id: existing.take_id,
                    start_frame: existing.start_frame,
                    end_frame: start_frame,
                    source_offset_frames: existing.source_offset_frames,
                    muted: existing.muted,
                };
                let right_advance = end_frame
                    .checked_sub(existing.start_frame)
                    .ok_or(CompLaneError::FrameOverflow)?;
                let right_offset = existing
                    .source_offset_frames
                    .checked_add(right_advance)
                    .ok_or(CompLaneError::FrameOverflow)?;
                let right_id = CompRegionId(next_id);
                next_id = next_id.checked_add(1).ok_or(CompLaneError::FrameOverflow)?;
                let right = CompRegion {
                    region_id: right_id,
                    take_id: existing.take_id,
                    start_frame: end_frame,
                    end_frame: existing.end_frame,
                    source_offset_frames: right_offset,
                    muted: existing.muted,
                };
                split_region_ids.push(existing.region_id);
                next_regions.insert(left.start_frame, left);
                next_regions.insert(right.start_frame, right);
                continue;
            }
            if existing.start_frame < start_frame {
                let trimmed = CompRegion {
                    region_id: existing.region_id,
                    take_id: existing.take_id,
                    start_frame: existing.start_frame,
                    end_frame: start_frame,
                    source_offset_frames: existing.source_offset_frames,
                    muted: existing.muted,
                };
                trimmed_region_ids.push(existing.region_id);
                next_regions.insert(trimmed.start_frame, trimmed);
                continue;
            }
            let advance = end_frame
                .checked_sub(existing.start_frame)
                .ok_or(CompLaneError::FrameOverflow)?;
            let new_offset = existing
                .source_offset_frames
                .checked_add(advance)
                .ok_or(CompLaneError::FrameOverflow)?;
            let trimmed = CompRegion {
                region_id: existing.region_id,
                take_id: existing.take_id,
                start_frame: end_frame,
                end_frame: existing.end_frame,
                source_offset_frames: new_offset,
                muted: existing.muted,
            };
            trimmed_region_ids.push(existing.region_id);
            next_regions.insert(trimmed.start_frame, trimmed);
        }

        let inserted_region_id = CompRegionId(next_id);
        next_id = next_id.checked_add(1).ok_or(CompLaneError::FrameOverflow)?;
        let inserted = CompRegion {
            region_id: inserted_region_id,
            take_id,
            start_frame,
            end_frame,
            source_offset_frames,
            muted: take_muted,
        };
        next_regions.insert(inserted.start_frame, inserted);

        let mut merged_adjacent = false;
        let final_regions = if merge_adjacent {
            let (merged_map, did_merge) = merge_contiguous_regions(next_regions);
            merged_adjacent = did_merge;
            merged_map
        } else {
            next_regions
        };

        if final_regions.len() > MAX_REGIONS_PER_LANE {
            return Err(CompLaneError::RegionLimitExceeded {
                max_regions: MAX_REGIONS_PER_LANE,
            });
        }

        self.regions_by_start = final_regions;
        self.next_region_id = next_id;
        self.recompute_seams()?;
        self.revision = self.revision.saturating_add(1);

        Ok(SwipeResolution {
            inserted_region_id,
            removed_region_ids,
            trimmed_region_ids,
            split_region_ids,
            merged_adjacent,
        })
    }

    pub fn clear_range(
        &mut self,
        start_frame: u64,
        end_frame: u64,
    ) -> Result<usize, CompLaneError> {
        if start_frame >= end_frame {
            return Err(CompLaneError::InvalidSelectionRange {
                start_frame,
                end_frame,
            });
        }

        let mut next_regions = BTreeMap::new();
        let mut affected = 0usize;
        let mut next_id = self.next_region_id;

        for existing in self.regions_by_start.values() {
            if existing.end_frame <= start_frame || existing.start_frame >= end_frame {
                next_regions.insert(existing.start_frame, existing.clone());
                continue;
            }
            affected = affected.saturating_add(1);
            if existing.start_frame >= start_frame && existing.end_frame <= end_frame {
                continue;
            }
            if existing.start_frame < start_frame && existing.end_frame > end_frame {
                let left = CompRegion {
                    region_id: existing.region_id,
                    take_id: existing.take_id,
                    start_frame: existing.start_frame,
                    end_frame: start_frame,
                    source_offset_frames: existing.source_offset_frames,
                    muted: existing.muted,
                };
                let right_advance = end_frame
                    .checked_sub(existing.start_frame)
                    .ok_or(CompLaneError::FrameOverflow)?;
                let right_offset = existing
                    .source_offset_frames
                    .checked_add(right_advance)
                    .ok_or(CompLaneError::FrameOverflow)?;
                let right_id = CompRegionId(next_id);
                next_id = next_id.checked_add(1).ok_or(CompLaneError::FrameOverflow)?;
                let right = CompRegion {
                    region_id: right_id,
                    take_id: existing.take_id,
                    start_frame: end_frame,
                    end_frame: existing.end_frame,
                    source_offset_frames: right_offset,
                    muted: existing.muted,
                };
                next_regions.insert(left.start_frame, left);
                next_regions.insert(right.start_frame, right);
                continue;
            }
            if existing.start_frame < start_frame {
                let trimmed = CompRegion {
                    region_id: existing.region_id,
                    take_id: existing.take_id,
                    start_frame: existing.start_frame,
                    end_frame: start_frame,
                    source_offset_frames: existing.source_offset_frames,
                    muted: existing.muted,
                };
                next_regions.insert(trimmed.start_frame, trimmed);
                continue;
            }
            let advance = end_frame
                .checked_sub(existing.start_frame)
                .ok_or(CompLaneError::FrameOverflow)?;
            let new_offset = existing
                .source_offset_frames
                .checked_add(advance)
                .ok_or(CompLaneError::FrameOverflow)?;
            let trimmed = CompRegion {
                region_id: existing.region_id,
                take_id: existing.take_id,
                start_frame: end_frame,
                end_frame: existing.end_frame,
                source_offset_frames: new_offset,
                muted: existing.muted,
            };
            next_regions.insert(trimmed.start_frame, trimmed);
        }

        if next_regions.len() > MAX_REGIONS_PER_LANE {
            return Err(CompLaneError::RegionLimitExceeded {
                max_regions: MAX_REGIONS_PER_LANE,
            });
        }

        self.regions_by_start = next_regions;
        self.next_region_id = next_id;
        if affected > 0 {
            self.recompute_seams()?;
            self.revision = self.revision.saturating_add(1);
        }
        Ok(affected)
    }

    pub fn set_seam_crossfade(
        &mut self,
        key: CompSeamKey,
        spec: CrossfadeSpec,
    ) -> Result<CompCrossfadeSeam, CompLaneError> {
        let validated = spec.validate()?;
        if !self.seams.contains_key(&key) {
            return Err(CompLaneError::SeamNotFound(key));
        }
        self.seam_overrides.insert(key, validated);
        self.recompute_seams()?;
        self.revision = self.revision.saturating_add(1);
        self.seams
            .get(&key)
            .cloned()
            .ok_or(CompLaneError::SeamNotFound(key))
    }

    pub fn flatten_and_audit(&self) -> FlattenedCompPlan {
        let mut clips = Vec::with_capacity(self.regions_by_start.len());
        let mut take_usage_frames: BTreeMap<CompTakeId, u64> = BTreeMap::new();
        let mut take_usage_regions: BTreeMap<CompTakeId, usize> = BTreeMap::new();
        let mut total_covered_frames = 0u64;
        let mut gap_count = 0usize;
        let mut prev_end: Option<u64> = None;

        for (idx, region) in self.regions_by_start.values().enumerate() {
            if let Some(last_end) = prev_end
                && region.start_frame > last_end
            {
                gap_count = gap_count.saturating_add(1);
            }
            let len = region.length_frames();
            total_covered_frames = total_covered_frames.saturating_add(len);
            let entry_frames = take_usage_frames.entry(region.take_id).or_insert(0);
            *entry_frames = entry_frames.saturating_add(len);
            let entry_regions = take_usage_regions.entry(region.take_id).or_insert(0);
            *entry_regions = entry_regions.saturating_add(1);
            prev_end = Some(region.end_frame);

            clips.push(FlattenedCompClip {
                clip_index: idx,
                region_id: region.region_id,
                take_id: region.take_id,
                start_frame: region.start_frame,
                end_frame: region.end_frame,
                source_offset_frames: region.source_offset_frames,
                fade_in_frames: 0,
                fade_out_frames: 0,
                fade_in_curve: self.default_crossfade.curve,
                fade_out_curve: self.default_crossfade.curve,
                muted: region.muted,
            });
        }

        let mut clip_index_by_region = BTreeMap::new();
        for clip in &clips {
            clip_index_by_region.insert(clip.region_id, clip.clip_index);
        }

        let mut clamped_seam_count = 0usize;
        for seam in self.seams.values() {
            if seam.clamped {
                clamped_seam_count = clamped_seam_count.saturating_add(1);
            }
            if let Some(&left_idx) = clip_index_by_region.get(&seam.key.left_region_id)
                && let Some(left_clip) = clips.get_mut(left_idx)
            {
                left_clip.fade_out_frames = seam.applied_frames;
                left_clip.fade_out_curve = seam.curve;
            }
            if let Some(&right_idx) = clip_index_by_region.get(&seam.key.right_region_id)
                && let Some(right_clip) = clips.get_mut(right_idx)
            {
                right_clip.fade_in_frames = seam.applied_frames;
                right_clip.fade_in_curve = seam.curve;
            }
        }

        let fnv1a_64 = self.compute_fnv1a_digest(&clips);
        let fnv1a_hex = format!("{fnv1a_64:016x}");

        let audit = CompLaneAuditReport {
            schema_version: TIMELINE_COMP_LANE_SPEC_SCHEMA,
            lane_id: self.lane_id,
            sample_rate_hz: self.sample_rate_hz,
            revision: self.revision,
            take_count: self.takes.len(),
            active_region_count: self.regions_by_start.len(),
            flattened_clip_count: clips.len(),
            seam_count: self.seams.len(),
            clamped_seam_count,
            gap_count,
            total_covered_frames,
            take_usage_frames,
            take_usage_regions,
            fnv1a_64,
            fnv1a_hex,
        };

        FlattenedCompPlan {
            clips,
            seams: self.seams.clone(),
            audit,
        }
    }

    pub fn verify_audit_digest(&self, expected_fnv1a_64: u64) -> Result<(), CompLaneError> {
        let actual = self.flatten_and_audit().audit.fnv1a_64;
        if actual != expected_fnv1a_64 {
            return Err(CompLaneError::AuditDigestMismatch {
                expected: expected_fnv1a_64,
                actual,
            });
        }
        Ok(())
    }

    fn recompute_seams(&mut self) -> Result<(), CompLaneError> {
        let mut next_seams = BTreeMap::new();
        let ordered: Vec<&CompRegion> = self.regions_by_start.values().collect();
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if left.end_frame != right.start_frame || left.take_id == right.take_id {
                continue;
            }
            let key = CompSeamKey {
                left_region_id: left.region_id,
                right_region_id: right.region_id,
                boundary_frame: left.end_frame,
            };
            let spec = self
                .seam_overrides
                .get(&key)
                .copied()
                .unwrap_or(self.default_crossfade);
            let requested_frames = spec.duration_frames(self.sample_rate_hz)?;
            let left_half = left.length_frames() / 2;
            let right_half = right.length_frames() / 2;
            let max_allowed = left_half.min(right_half);
            let applied_frames = requested_frames.min(max_allowed);
            let clamped = applied_frames < requested_frames;
            let pre_half = applied_frames / 2;
            let post_half = applied_frames.saturating_sub(pre_half);

            let seam = CompCrossfadeSeam {
                key,
                left_take_id: left.take_id,
                right_take_id: right.take_id,
                overlap_start_frame: key.boundary_frame.saturating_sub(pre_half),
                overlap_end_frame: key.boundary_frame.saturating_add(post_half),
                requested_frames,
                applied_frames,
                clamped,
                curve: spec.curve,
                zero_cross_snap: spec.zero_cross_snap,
            };
            next_seams.insert(key, seam);
        }
        self.seam_overrides
            .retain(|k, _| next_seams.contains_key(k));
        self.seams = next_seams;
        Ok(())
    }

    fn compute_fnv1a_digest(&self, clips: &[FlattenedCompClip]) -> u64 {
        let mut h = Fnv1a64::new();
        h.update_bytes(TIMELINE_COMP_LANE_SPEC_SCHEMA.as_bytes());
        h.update_u64(self.lane_id.0);
        h.update_u32(self.sample_rate_hz);
        h.update_u64(self.revision);
        h.update_u64(self.takes.len() as u64);
        for take in self.takes.values() {
            h.update_u64(take.take_id.0);
            h.update_u64(take.label.len() as u64);
            h.update_bytes(take.label.as_bytes());
            h.update_u64(take.start_frame);
            h.update_u64(take.end_frame);
            h.update_u64(take.pre_handle_frames);
            h.update_u64(take.post_handle_frames);
            h.update_bool(take.muted);
        }
        h.update_u64(clips.len() as u64);
        for clip in clips {
            h.update_u64(clip.clip_index as u64);
            h.update_u64(clip.region_id.0);
            h.update_u64(clip.take_id.0);
            h.update_u64(clip.start_frame);
            h.update_u64(clip.end_frame);
            h.update_u64(clip.source_offset_frames);
            h.update_u64(clip.fade_in_frames);
            h.update_u64(clip.fade_out_frames);
            h.update_u8(clip.fade_in_curve.discriminant_byte());
            h.update_u8(clip.fade_out_curve.discriminant_byte());
            h.update_bool(clip.muted);
        }
        h.update_u64(self.seams.len() as u64);
        for seam in self.seams.values() {
            h.update_u64(seam.key.left_region_id.0);
            h.update_u64(seam.key.right_region_id.0);
            h.update_u64(seam.key.boundary_frame);
            h.update_u64(seam.overlap_start_frame);
            h.update_u64(seam.overlap_end_frame);
            h.update_u64(seam.requested_frames);
            h.update_u64(seam.applied_frames);
            h.update_bool(seam.clamped);
            h.update_u8(seam.curve.discriminant_byte());
            h.update_bool(seam.zero_cross_snap);
        }
        h.finish()
    }
}

fn merge_contiguous_regions(
    regions: BTreeMap<u64, CompRegion>,
) -> (BTreeMap<u64, CompRegion>, bool) {
    let mut merged: BTreeMap<u64, CompRegion> = BTreeMap::new();
    let mut did_merge = false;
    for region in regions.into_values() {
        let should_merge = merged
            .values()
            .next_back()
            .is_some_and(|prev| prev.is_continuous_with(&region));
        if should_merge && let Some((_, last)) = merged.iter_mut().next_back() {
            last.end_frame = region.end_frame;
            did_merge = true;
            continue;
        }
        merged.insert(region.start_frame, region);
    }
    (merged, did_merge)
}

#[derive(Debug, Clone, Copy)]
struct Fnv1a64(u64);

impl Fnv1a64 {
    const fn new() -> Self {
        Self(FNV1A_OFFSET_BASIS)
    }

    fn update_u8(&mut self, byte: u8) {
        self.0 ^= u64::from(byte);
        self.0 = self.0.wrapping_mul(FNV1A_PRIME);
    }

    fn update_bool(&mut self, value: bool) {
        self.update_u8(u8::from(value));
    }

    fn update_u32(&mut self, value: u32) {
        self.update_bytes(&value.to_le_bytes());
    }

    fn update_u64(&mut self, value: u64) {
        self.update_bytes(&value.to_le_bytes());
    }

    fn update_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.update_u8(byte);
        }
    }

    const fn finish(self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests;
