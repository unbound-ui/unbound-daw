use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditModeError {
    EmptyTrackId,
    EmptyClipId,
    DuplicateClipId(String),
    ClipNotFound(String),
    InvalidDuration,
    InvalidSampleRate,
    InvalidGridInterval,
    ShuffleLocked,
    ClipLocked(String),
    MissingOriginalTimestamp(String),
    InvalidSmpteFormat(String),
    InvalidSmpteField {
        field: &'static str,
        value: u32,
        limit: u32,
    },
    InvalidSmpteFrame {
        frames: u32,
        max_frames: u32,
    },
    InvalidSmpteDropFrame {
        minutes: u32,
        seconds: u32,
        frames: u32,
    },
    InvalidReorderIndex {
        index: usize,
        len: usize,
    },
    ClipOverlap {
        first_id: String,
        second_id: String,
        overlap_start: u64,
        overlap_end: u64,
    },
    InvalidTrimRange {
        start: u64,
        length: u64,
    },
    SourceOffsetOutOfBounds {
        offset: u64,
        length: u64,
        source_duration: u64,
    },
    SyncPointOutOfBounds {
        sync_point: u64,
        length: u64,
    },
    PositionOverflow,
    NegativePosition,
}

impl fmt::Display for EditModeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackId => write!(f, "轨道标识不能为空"),
            Self::EmptyClipId => write!(f, "片段标识不能为空"),
            Self::DuplicateClipId(id) => write!(f, "片段标识重复: {id}"),
            Self::ClipNotFound(id) => write!(f, "未找到目标片段: {id}"),
            Self::InvalidDuration => write!(f, "片段长度必须大于零"),
            Self::InvalidSampleRate => write!(f, "采样率必须大于零"),
            Self::InvalidGridInterval => write!(f, "网格间隔必须大于零"),
            Self::ShuffleLocked => write!(f, "已启用 Shuffle Lock，禁止自动紧缩或重排"),
            Self::ClipLocked(id) => write!(f, "片段已锁定，禁止修改位置: {id}"),
            Self::MissingOriginalTimestamp(id) => {
                write!(f, "片段缺少原始时间戳，无法执行 Spot 定位: {id}")
            }
            Self::InvalidSmpteFormat(text) => {
                write!(
                    f,
                    "SMPTE 时间码格式无效，应为 HH:MM:SS:FF 或 HH:MM:SS;FF: {text}"
                )
            }
            Self::InvalidSmpteField {
                field,
                value,
                limit,
            } => write!(f, "SMPTE 字段 {field} 超出范围: {value}，上限为 {limit}"),
            Self::InvalidSmpteFrame { frames, max_frames } => {
                write!(f, "SMPTE 帧号超出范围: {frames}，最大允许为 {max_frames}")
            }
            Self::InvalidSmpteDropFrame {
                minutes,
                seconds,
                frames,
            } => write!(
                f,
                "丢帧时间码非法，非整十分钟的 00 秒禁止使用帧号 00 或 01: {minutes:02}:{seconds:02};{frames:02}"
            ),
            Self::InvalidReorderIndex { index, len } => {
                write!(f, "重排目标索引越界: {index}，当前片段数量为 {len}")
            }
            Self::ClipOverlap {
                first_id,
                second_id,
                overlap_start,
                overlap_end,
            } => write!(
                f,
                "片段存在重叠冲突: {first_id} 与 {second_id} 在采样区间 [{overlap_start}, {overlap_end}) 重叠"
            ),
            Self::InvalidTrimRange { start, length } => {
                write!(f, "裁剪区间无效: 起点 {start}，长度 {length}")
            }
            Self::SourceOffsetOutOfBounds {
                offset,
                length,
                source_duration,
            } => write!(
                f,
                "源素材偏移越界: 偏移 {offset} 与长度 {length} 之和超过源时长 {source_duration}"
            ),
            Self::SyncPointOutOfBounds { sync_point, length } => {
                write!(f, "同步点偏移越界: {sync_point} 超过片段长度 {length}")
            }
            Self::PositionOverflow => write!(f, "时间轴采样位置计算溢出"),
            Self::NegativePosition => write!(f, "时间轴采样位置不能小于零"),
        }
    }
}

impl std::error::Error for EditModeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EditMode {
    Shuffle,
    Spot,
    Slip,
    GridAbsolute,
    GridRelative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridSnapStrategy {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameRate {
    Fps24,
    Fps25,
    Fps30,
    Fps2997Drop,
    Fps2997NonDrop,
}

impl FrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps30 | Self::Fps2997Drop | Self::Fps2997NonDrop => 30,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn rational_num_den(self) -> (u64, u64) {
        match self {
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps30 => (30, 1),
            Self::Fps2997Drop | Self::Fps2997NonDrop => (30_000, 1001),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub frame_rate: FrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u32,
        minutes: u32,
        seconds: u32,
        frames: u32,
        frame_rate: FrameRate,
    ) -> Result<Self, EditModeError> {
        if hours > 23 {
            return Err(EditModeError::InvalidSmpteField {
                field: "小时",
                value: hours,
                limit: 23,
            });
        }
        if minutes > 59 {
            return Err(EditModeError::InvalidSmpteField {
                field: "分钟",
                value: minutes,
                limit: 59,
            });
        }
        if seconds > 59 {
            return Err(EditModeError::InvalidSmpteField {
                field: "秒",
                value: seconds,
                limit: 59,
            });
        }
        let max_frames = frame_rate.nominal_fps().saturating_sub(1);
        if frames > max_frames {
            return Err(EditModeError::InvalidSmpteFrame { frames, max_frames });
        }
        if frame_rate.is_drop_frame() && seconds == 0 && frames < 2 && !minutes.is_multiple_of(10) {
            return Err(EditModeError::InvalidSmpteDropFrame {
                minutes,
                seconds,
                frames,
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            frame_rate,
        })
    }

    pub fn parse(text: &str, frame_rate: FrameRate) -> Result<Self, EditModeError> {
        let trimmed = text.trim();
        let parts: Vec<&str> = trimmed.split([':', ';']).collect();
        if parts.len() != 4 {
            return Err(EditModeError::InvalidSmpteFormat(trimmed.to_string()));
        }
        let parse_part = |part: &str| -> Result<u32, EditModeError> {
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(EditModeError::InvalidSmpteFormat(trimmed.to_string()));
            }
            part.parse::<u32>()
                .map_err(|_| EditModeError::InvalidSmpteFormat(trimmed.to_string()))
        };
        let hours = parse_part(parts[0])?;
        let minutes = parse_part(parts[1])?;
        let seconds = parse_part(parts[2])?;
        let frames = parse_part(parts[3])?;
        Self::new(hours, minutes, seconds, frames, frame_rate)
    }

    pub fn to_total_frames(self) -> Result<u64, EditModeError> {
        let nominal = u64::from(self.frame_rate.nominal_fps());
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let f = u64::from(self.frames);
        let total_minutes = h
            .checked_mul(60)
            .and_then(|v| v.checked_add(m))
            .ok_or(EditModeError::PositionOverflow)?;
        let raw_frames = total_minutes
            .checked_mul(60)
            .and_then(|v| v.checked_add(s))
            .and_then(|v| v.checked_mul(nominal))
            .and_then(|v| v.checked_add(f))
            .ok_or(EditModeError::PositionOverflow)?;
        if self.frame_rate.is_drop_frame() {
            let dropped = (total_minutes.saturating_sub(total_minutes / 10))
                .checked_mul(2)
                .ok_or(EditModeError::PositionOverflow)?;
            raw_frames
                .checked_sub(dropped)
                .ok_or(EditModeError::NegativePosition)
        } else {
            Ok(raw_frames)
        }
    }

    pub fn to_samples(self, sample_rate: u32) -> Result<u64, EditModeError> {
        if sample_rate == 0 {
            return Err(EditModeError::InvalidSampleRate);
        }
        let total_frames = self.to_total_frames()?;
        let (num, den) = self.frame_rate.rational_num_den();
        let numerator = u128::from(total_frames)
            .checked_mul(u128::from(sample_rate))
            .and_then(|v| v.checked_mul(u128::from(den)))
            .ok_or(EditModeError::PositionOverflow)?;
        let denom = u128::from(num);
        let rounded = numerator
            .checked_add(denom / 2)
            .ok_or(EditModeError::PositionOverflow)?
            / denom;
        u64::try_from(rounded).map_err(|_| EditModeError::PositionOverflow)
    }

    pub fn from_samples(
        samples: u64,
        sample_rate: u32,
        frame_rate: FrameRate,
    ) -> Result<Self, EditModeError> {
        if sample_rate == 0 {
            return Err(EditModeError::InvalidSampleRate);
        }
        let (num, den) = frame_rate.rational_num_den();
        let sr_den = u128::from(sample_rate)
            .checked_mul(u128::from(den))
            .ok_or(EditModeError::PositionOverflow)?;
        let total_frames_u128 = u128::from(samples)
            .checked_mul(u128::from(num))
            .and_then(|v| v.checked_add(sr_den / 2))
            .ok_or(EditModeError::PositionOverflow)?
            / sr_den;
        let mut frame_index =
            u64::try_from(total_frames_u128).map_err(|_| EditModeError::PositionOverflow)?;
        let nominal = u64::from(frame_rate.nominal_fps());
        if frame_rate.is_drop_frame() {
            let frames_per_10_min = nominal * 600 - 18;
            let frames_per_min = nominal * 60 - 2;
            let d = frame_index / frames_per_10_min;
            let r = frame_index % frames_per_10_min;
            if r >= 2 {
                frame_index = frame_index
                    .checked_add(18 * d + 2 * ((r - 2) / frames_per_min))
                    .ok_or(EditModeError::PositionOverflow)?;
            } else {
                frame_index = frame_index
                    .checked_add(18 * d)
                    .ok_or(EditModeError::PositionOverflow)?;
            }
        }
        let frames = (frame_index % nominal) as u32;
        let total_seconds = frame_index / nominal;
        let seconds = (total_seconds % 60) as u32;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u32;
        let hours = (total_minutes / 60) as u32;
        Self::new(hours, minutes, seconds, frames, frame_rate)
    }

    pub fn format_display(self) -> String {
        let sep = if self.frame_rate.is_drop_frame() {
            ';'
        } else {
            ':'
        };
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpotAnchor {
    OriginalTimeStamp,
    UserSmpte(SmpteTimecode),
    ExplicitSample(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpotConflictPolicy {
    Reject,
    AllowOverlap,
    PushRight,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: String,
    pub start_sample: u64,
    pub length_samples: u64,
    pub source_offset_samples: u64,
    pub source_duration_samples: u64,
    pub sync_point_offset: u64,
    pub original_timestamp_samples: Option<u64>,
    pub locked: bool,
}

impl TimelineClip {
    pub fn new(
        id: impl Into<String>,
        start_sample: u64,
        length_samples: u64,
        source_duration_samples: u64,
    ) -> Result<Self, EditModeError> {
        let clip = Self {
            id: id.into(),
            start_sample,
            length_samples,
            source_offset_samples: 0,
            source_duration_samples,
            sync_point_offset: 0,
            original_timestamp_samples: None,
            locked: false,
        };
        clip.validate()?;
        Ok(clip)
    }

    pub fn validate(&self) -> Result<(), EditModeError> {
        if self.id.trim().is_empty() {
            return Err(EditModeError::EmptyClipId);
        }
        if self.length_samples == 0 {
            return Err(EditModeError::InvalidDuration);
        }
        let source_end = self
            .source_offset_samples
            .checked_add(self.length_samples)
            .ok_or(EditModeError::PositionOverflow)?;
        if source_end > self.source_duration_samples {
            return Err(EditModeError::SourceOffsetOutOfBounds {
                offset: self.source_offset_samples,
                length: self.length_samples,
                source_duration: self.source_duration_samples,
            });
        }
        if self.sync_point_offset > self.length_samples {
            return Err(EditModeError::SyncPointOutOfBounds {
                sync_point: self.sync_point_offset,
                length: self.length_samples,
            });
        }
        let _ = self.end_sample()?;
        Ok(())
    }

    pub fn end_sample(&self) -> Result<u64, EditModeError> {
        self.start_sample
            .checked_add(self.length_samples)
            .ok_or(EditModeError::PositionOverflow)
    }

    pub fn overlaps(&self, other: &Self) -> Result<Option<(u64, u64)>, EditModeError> {
        let end_a = self.end_sample()?;
        let end_b = other.end_sample()?;
        let start = self.start_sample.max(other.start_sample);
        let end = end_a.min(end_b);
        if start < end {
            Ok(Some((start, end)))
        } else {
            Ok(None)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapRecord {
    pub first_id: String,
    pub second_id: String,
    pub overlap_start: u64,
    pub overlap_end: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridConfig {
    pub interval_samples: u64,
    pub origin_samples: u64,
    pub strategy: GridSnapStrategy,
}

impl GridConfig {
    pub fn new(
        interval_samples: u64,
        origin_samples: u64,
        strategy: GridSnapStrategy,
    ) -> Result<Self, EditModeError> {
        if interval_samples == 0 {
            return Err(EditModeError::InvalidGridInterval);
        }
        Ok(Self {
            interval_samples,
            origin_samples,
            strategy,
        })
    }

    pub fn snap_absolute(self, position: u64) -> Result<u64, EditModeError> {
        if self.interval_samples == 0 {
            return Err(EditModeError::InvalidGridInterval);
        }
        let shifted = i128::from(position) - i128::from(self.origin_samples);
        let step = i128::from(self.interval_samples);
        let q = shifted.div_euclid(step);
        let r = shifted.rem_euclid(step);
        let snapped_q = match self.strategy {
            GridSnapStrategy::Floor => q,
            GridSnapStrategy::Ceil => {
                if r == 0 {
                    q
                } else {
                    q + 1
                }
            }
            GridSnapStrategy::Nearest => {
                if r * 2 >= step {
                    q + 1
                } else {
                    q
                }
            }
        };
        let raw = snapped_q
            .checked_mul(step)
            .and_then(|v| v.checked_add(i128::from(self.origin_samples)))
            .ok_or(EditModeError::PositionOverflow)?;
        if raw < 0 {
            Ok(0)
        } else {
            u64::try_from(raw).map_err(|_| EditModeError::PositionOverflow)
        }
    }

    pub fn relative_offset(self, position: u64) -> u64 {
        let shifted = i128::from(position) - i128::from(self.origin_samples);
        let step = i128::from(self.interval_samples);
        shifted.rem_euclid(step) as u64
    }

    pub fn snap_relative(
        self,
        current_position: u64,
        target_position: u64,
    ) -> Result<u64, EditModeError> {
        let offset = self.relative_offset(current_position);
        let base_grid = self.snap_absolute(target_position)?;
        let candidate = base_grid
            .checked_add(offset)
            .ok_or(EditModeError::PositionOverflow)?;
        Ok(candidate)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditOperationResult {
    pub mode: EditMode,
    pub affected_ids: BTreeSet<String>,
    pub overlaps: Vec<OverlapRecord>,
    pub total_gap_samples: u64,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct TimelineTrack {
    pub track_id: String,
    pub sample_rate: u32,
    pub shuffle_locked: bool,
    pub shuffle_anchor_samples: u64,
    pub grid: GridConfig,
    clips: BTreeMap<String, TimelineClip>,
    clip_order: Vec<String>,
}

impl TimelineTrack {
    pub fn new(
        track_id: impl Into<String>,
        sample_rate: u32,
        grid: GridConfig,
    ) -> Result<Self, EditModeError> {
        let id = track_id.into();
        if id.trim().is_empty() {
            return Err(EditModeError::EmptyTrackId);
        }
        if sample_rate == 0 {
            return Err(EditModeError::InvalidSampleRate);
        }
        if grid.interval_samples == 0 {
            return Err(EditModeError::InvalidGridInterval);
        }
        Ok(Self {
            track_id: id,
            sample_rate,
            shuffle_locked: false,
            shuffle_anchor_samples: 0,
            grid,
            clips: BTreeMap::new(),
            clip_order: Vec::new(),
        })
    }

    pub fn set_shuffle_lock(&mut self, locked: bool) {
        self.shuffle_locked = locked;
    }

    pub fn is_shuffle_locked(&self) -> bool {
        self.shuffle_locked
    }

    pub fn set_shuffle_anchor(&mut self, anchor_samples: u64) {
        self.shuffle_anchor_samples = anchor_samples;
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn get_clip(&self, clip_id: &str) -> Option<&TimelineClip> {
        self.clips.get(clip_id)
    }

    pub fn ordered_clips(&self) -> Vec<&TimelineClip> {
        self.clip_order
            .iter()
            .filter_map(|id| self.clips.get(id))
            .collect()
    }

    pub fn insert_clip_raw(&mut self, clip: TimelineClip) -> Result<(), EditModeError> {
        clip.validate()?;
        if self.clips.contains_key(&clip.id) {
            return Err(EditModeError::DuplicateClipId(clip.id));
        }
        let id = clip.id.clone();
        let start = clip.start_sample;
        self.clips.insert(id.clone(), clip);
        let pos = self
            .clip_order
            .iter()
            .position(|existing_id| {
                self.clips
                    .get(existing_id)
                    .is_some_and(|c| c.start_sample > start)
            })
            .unwrap_or(self.clip_order.len());
        self.clip_order.insert(pos, id);
        Ok(())
    }

    pub fn total_gap_samples(&self) -> Result<u64, EditModeError> {
        let mut cursor = self.shuffle_anchor_samples;
        let mut total_gap = 0_u64;
        for id in &self.clip_order {
            let Some(clip) = self.clips.get(id) else {
                continue;
            };
            if clip.start_sample > cursor {
                total_gap = total_gap
                    .checked_add(clip.start_sample - cursor)
                    .ok_or(EditModeError::PositionOverflow)?;
            }
            let end = clip.end_sample()?;
            if end > cursor {
                cursor = end;
            }
        }
        Ok(total_gap)
    }

    pub fn detect_overlaps(&self) -> Result<Vec<OverlapRecord>, EditModeError> {
        let mut sorted: Vec<&TimelineClip> = self.clips.values().collect();
        sorted.sort_by_key(|c| (c.start_sample, c.id.as_str()));
        let mut overlaps = Vec::new();
        for i in 0..sorted.len() {
            for j in (i + 1)..sorted.len() {
                if let Some((start, end)) = sorted[i].overlaps(sorted[j])? {
                    overlaps.push(OverlapRecord {
                        first_id: sorted[i].id.clone(),
                        second_id: sorted[j].id.clone(),
                        overlap_start: start,
                        overlap_end: end,
                    });
                }
            }
        }
        Ok(overlaps)
    }

    fn compact_inner(&mut self) -> Result<BTreeSet<String>, EditModeError> {
        let mut cursor = self.shuffle_anchor_samples;
        let mut affected = BTreeSet::new();
        let order = self.clip_order.clone();
        for id in order {
            let Some(clip) = self.clips.get_mut(&id) else {
                continue;
            };
            if clip.start_sample != cursor {
                clip.start_sample = cursor;
                affected.insert(id.clone());
            }
            cursor = clip.end_sample()?;
        }
        Ok(affected)
    }

    pub fn compact_shuffle(&mut self) -> Result<EditOperationResult, EditModeError> {
        if self.shuffle_locked {
            return Err(EditModeError::ShuffleLocked);
        }
        let affected_ids = self.compact_inner()?;
        let overlaps = self.detect_overlaps()?;
        let total_gap_samples = self.total_gap_samples()?;
        Ok(EditOperationResult {
            mode: EditMode::Shuffle,
            affected_ids,
            overlaps,
            total_gap_samples,
            message: "已完成 Shuffle 自动紧缩，片段间保持零间隙".to_string(),
        })
    }

    pub fn shuffle_insert(
        &mut self,
        clip: TimelineClip,
        index: usize,
    ) -> Result<EditOperationResult, EditModeError> {
        if self.shuffle_locked {
            return Err(EditModeError::ShuffleLocked);
        }
        clip.validate()?;
        if self.clips.contains_key(&clip.id) {
            return Err(EditModeError::DuplicateClipId(clip.id));
        }
        if index > self.clip_order.len() {
            return Err(EditModeError::InvalidReorderIndex {
                index,
                len: self.clip_order.len(),
            });
        }
        let id = clip.id.clone();
        self.clips.insert(id.clone(), clip);
        self.clip_order.insert(index, id.clone());
        let mut affected_ids = self.compact_inner()?;
        affected_ids.insert(id);
        let overlaps = self.detect_overlaps()?;
        let total_gap_samples = self.total_gap_samples()?;
        Ok(EditOperationResult {
            mode: EditMode::Shuffle,
            affected_ids,
            overlaps,
            total_gap_samples,
            message: "已完成 Shuffle 插入并自动推挤紧缩".to_string(),
        })
    }

    pub fn shuffle_delete(&mut self, clip_id: &str) -> Result<EditOperationResult, EditModeError> {
        if self.shuffle_locked {
            return Err(EditModeError::ShuffleLocked);
        }
        let Some(clip) = self.clips.get(clip_id) else {
            return Err(EditModeError::ClipNotFound(clip_id.to_string()));
        };
        if clip.locked {
            return Err(EditModeError::ClipLocked(clip_id.to_string()));
        }
        self.clips.remove(clip_id);
        self.clip_order.retain(|id| id != clip_id);
        let mut affected_ids = self.compact_inner()?;
        affected_ids.insert(clip_id.to_string());
        let overlaps = self.detect_overlaps()?;
        let total_gap_samples = self.total_gap_samples()?;
        Ok(EditOperationResult {
            mode: EditMode::Shuffle,
            affected_ids,
            overlaps,
            total_gap_samples,
            message: "已完成 Shuffle 删除并自动消除间隙".to_string(),
        })
    }

    pub fn shuffle_reorder(
        &mut self,
        clip_id: &str,
        new_index: usize,
    ) -> Result<EditOperationResult, EditModeError> {
        if self.shuffle_locked {
            return Err(EditModeError::ShuffleLocked);
        }
        if !self.clips.contains_key(clip_id) {
            return Err(EditModeError::ClipNotFound(clip_id.to_string()));
        }
        if new_index >= self.clip_order.len() {
            return Err(EditModeError::InvalidReorderIndex {
                index: new_index,
                len: self.clip_order.len(),
            });
        }
        let Some(old_index) = self.clip_order.iter().position(|id| id == clip_id) else {
            return Err(EditModeError::ClipNotFound(clip_id.to_string()));
        };
        let moved = self.clip_order.remove(old_index);
        self.clip_order.insert(new_index, moved);
        let mut affected_ids = self.compact_inner()?;
        affected_ids.insert(clip_id.to_string());
        let overlaps = self.detect_overlaps()?;
        let total_gap_samples = self.total_gap_samples()?;
        Ok(EditOperationResult {
            mode: EditMode::Shuffle,
            affected_ids,
            overlaps,
            total_gap_samples,
            message: "已完成 Shuffle 重排并重新紧缩".to_string(),
        })
    }

    fn sort_order_by_start(&mut self) {
        let clips = &self.clips;
        self.clip_order.sort_by(|a, b| {
            let ca = clips.get(a).map(|c| c.start_sample).unwrap_or(u64::MAX);
            let cb = clips.get(b).map(|c| c.start_sample).unwrap_or(u64::MAX);
            ca.cmp(&cb).then_with(|| a.cmp(b))
        });
    }

    pub fn spot_place(
        &mut self,
        clip_id: &str,
        anchor: SpotAnchor,
        use_sync_point: bool,
        conflict_policy: SpotConflictPolicy,
    ) -> Result<EditOperationResult, EditModeError> {
        let Some(existing) = self.clips.get(clip_id) else {
            return Err(EditModeError::ClipNotFound(clip_id.to_string()));
        };
        if existing.locked {
            return Err(EditModeError::ClipLocked(clip_id.to_string()));
        }
        let target_anchor_samples = match anchor {
            SpotAnchor::OriginalTimeStamp => existing
                .original_timestamp_samples
                .ok_or_else(|| EditModeError::MissingOriginalTimestamp(clip_id.to_string()))?,
            SpotAnchor::UserSmpte(tc) => tc.to_samples(self.sample_rate)?,
            SpotAnchor::ExplicitSample(pos) => pos,
        };
        let sync_offset = if use_sync_point {
            existing.sync_point_offset
        } else {
            0
        };
        let new_start = target_anchor_samples
            .checked_sub(sync_offset)
            .ok_or(EditModeError::NegativePosition)?;
        let mut candidate = existing.clone();
        candidate.start_sample = new_start;
        candidate.validate()?;
        let candidate_end = candidate.end_sample()?;

        let mut affected_ids = BTreeSet::new();
        affected_ids.insert(clip_id.to_string());

        match conflict_policy {
            SpotConflictPolicy::Reject => {
                for (other_id, other_clip) in &self.clips {
                    if other_id == clip_id {
                        continue;
                    }
                    if let Some((start, end)) = candidate.overlaps(other_clip)? {
                        return Err(EditModeError::ClipOverlap {
                            first_id: clip_id.to_string(),
                            second_id: other_id.clone(),
                            overlap_start: start,
                            overlap_end: end,
                        });
                    }
                }
                if let Some(clip) = self.clips.get_mut(clip_id) {
                    clip.start_sample = new_start;
                }
            }
            SpotConflictPolicy::AllowOverlap => {
                if let Some(clip) = self.clips.get_mut(clip_id) {
                    clip.start_sample = new_start;
                }
            }
            SpotConflictPolicy::PushRight => {
                if let Some(clip) = self.clips.get_mut(clip_id) {
                    clip.start_sample = new_start;
                }
                let mut others: Vec<(u64, String)> = self
                    .clips
                    .iter()
                    .filter(|(id, _)| id.as_str() != clip_id)
                    .map(|(id, c)| (c.start_sample, id.clone()))
                    .collect();
                others.sort();
                let mut push_cursor = candidate_end;
                for (_, other_id) in others {
                    let Some(other_clip) = self.clips.get_mut(&other_id) else {
                        continue;
                    };
                    let other_end = other_clip.end_sample()?;
                    if other_clip.start_sample < push_cursor && other_end > new_start {
                        other_clip.start_sample = push_cursor;
                        push_cursor = other_clip.end_sample()?;
                        affected_ids.insert(other_id);
                    }
                }
            }
        }

        self.sort_order_by_start();
        let overlaps = self.detect_overlaps()?;
        let total_gap_samples = self.total_gap_samples()?;
        Ok(EditOperationResult {
            mode: EditMode::Spot,
            affected_ids,
            overlaps,
            total_gap_samples,
            message: "已完成 Spot 精确定位放置".to_string(),
        })
    }

    pub fn slip_move(
        &mut self,
        clip_id: &str,
        delta_samples: i64,
    ) -> Result<EditOperationResult, EditModeError> {
        let Some(clip) = self.clips.get_mut(clip_id) else {
            return Err(EditModeError::ClipNotFound(clip_id.to_string()));
        };
        if clip.locked {
            return Err(EditModeError::ClipLocked(clip_id.to_string()));
        }
        let target = i128::from(clip.start_sample) + i128::from(delta_samples);
        if target < 0 {
            return Err(EditModeError::NegativePosition);
        }
        let new_start = u64::try_from(target).map_err(|_| EditModeError::PositionOverflow)?;
        let _ = new_start
            .checked_add(clip.length_samples)
            .ok_or(EditModeError::PositionOverflow)?;
        clip.start_sample = new_start;
        self.sort_order_by_start();
        let mut affected_ids = BTreeSet::new();
        affected_ids.insert(clip_id.to_string());
        let overlaps = self.detect_overlaps()?;
        let total_gap_samples = self.total_gap_samples()?;
        Ok(EditOperationResult {
            mode: EditMode::Slip,
            affected_ids,
            overlaps,
            total_gap_samples,
            message: "已完成 Slip 自由微调移动".to_string(),
        })
    }

    pub fn slip_content(
        &mut self,
        clip_id: &str,
        delta_samples: i64,
    ) -> Result<EditOperationResult, EditModeError> {
        let Some(clip) = self.clips.get_mut(clip_id) else {
            return Err(EditModeError::ClipNotFound(clip_id.to_string()));
        };
        if clip.locked {
            return Err(EditModeError::ClipLocked(clip_id.to_string()));
        }
        let target = i128::from(clip.source_offset_samples) + i128::from(delta_samples);
        if target < 0 {
            return Err(EditModeError::NegativePosition);
        }
        let new_offset = u64::try_from(target).map_err(|_| EditModeError::PositionOverflow)?;
        let source_end = new_offset
            .checked_add(clip.length_samples)
            .ok_or(EditModeError::PositionOverflow)?;
        if source_end > clip.source_duration_samples {
            return Err(EditModeError::SourceOffsetOutOfBounds {
                offset: new_offset,
                length: clip.length_samples,
                source_duration: clip.source_duration_samples,
            });
        }
        clip.source_offset_samples = new_offset;
        let mut affected_ids = BTreeSet::new();
        affected_ids.insert(clip_id.to_string());
        let overlaps = self.detect_overlaps()?;
        let total_gap_samples = self.total_gap_samples()?;
        Ok(EditOperationResult {
            mode: EditMode::Slip,
            affected_ids,
            overlaps,
            total_gap_samples,
            message: "已完成 Slip 内部素材内容滑动".to_string(),
        })
    }

    pub fn slip_trim(
        &mut self,
        clip_id: &str,
        new_start: u64,
        new_length: u64,
    ) -> Result<EditOperationResult, EditModeError> {
        let Some(clip) = self.clips.get_mut(clip_id) else {
            return Err(EditModeError::ClipNotFound(clip_id.to_string()));
        };
        if clip.locked {
            return Err(EditModeError::ClipLocked(clip_id.to_string()));
        }
        if new_length == 0 {
            return Err(EditModeError::InvalidTrimRange {
                start: new_start,
                length: new_length,
            });
        }
        let end_delta = i128::from(new_start) - i128::from(clip.start_sample);
        let new_source_offset_i128 = i128::from(clip.source_offset_samples) + end_delta;
        if new_source_offset_i128 < 0 {
            return Err(EditModeError::SourceOffsetOutOfBounds {
                offset: 0,
                length: new_length,
                source_duration: clip.source_duration_samples,
            });
        }
        let new_source_offset =
            u64::try_from(new_source_offset_i128).map_err(|_| EditModeError::PositionOverflow)?;
        let source_end = new_source_offset
            .checked_add(new_length)
            .ok_or(EditModeError::PositionOverflow)?;
        if source_end > clip.source_duration_samples {
            return Err(EditModeError::SourceOffsetOutOfBounds {
                offset: new_source_offset,
                length: new_length,
                source_duration: clip.source_duration_samples,
            });
        }
        let _ = new_start
            .checked_add(new_length)
            .ok_or(EditModeError::PositionOverflow)?;
        clip.start_sample = new_start;
        clip.length_samples = new_length;
        clip.source_offset_samples = new_source_offset;
        if clip.sync_point_offset > clip.length_samples {
            clip.sync_point_offset = clip.length_samples;
        }
        self.sort_order_by_start();
        let mut affected_ids = BTreeSet::new();
        affected_ids.insert(clip_id.to_string());
        let overlaps = self.detect_overlaps()?;
        let total_gap_samples = self.total_gap_samples()?;
        Ok(EditOperationResult {
            mode: EditMode::Slip,
            affected_ids,
            overlaps,
            total_gap_samples,
            message: "已完成 Slip 自由裁剪".to_string(),
        })
    }

    pub fn grid_move(
        &mut self,
        clip_id: &str,
        target_samples: u64,
        relative: bool,
    ) -> Result<EditOperationResult, EditModeError> {
        let Some(clip) = self.clips.get_mut(clip_id) else {
            return Err(EditModeError::ClipNotFound(clip_id.to_string()));
        };
        if clip.locked {
            return Err(EditModeError::ClipLocked(clip_id.to_string()));
        }
        let new_start = if relative {
            self.grid.snap_relative(clip.start_sample, target_samples)?
        } else {
            self.grid.snap_absolute(target_samples)?
        };
        let _ = new_start
            .checked_add(clip.length_samples)
            .ok_or(EditModeError::PositionOverflow)?;
        clip.start_sample = new_start;
        self.sort_order_by_start();
        let mut affected_ids = BTreeSet::new();
        affected_ids.insert(clip_id.to_string());
        let overlaps = self.detect_overlaps()?;
        let total_gap_samples = self.total_gap_samples()?;
        let (mode, message) = if relative {
            (
                EditMode::GridRelative,
                "已完成相对网格吸附移动并保留原始网格偏移",
            )
        } else {
            (EditMode::GridAbsolute, "已完成绝对网格吸附移动")
        };
        Ok(EditOperationResult {
            mode,
            affected_ids,
            overlaps,
            total_gap_samples,
            message: message.to_string(),
        })
    }

    pub fn compare_grid_modes(
        &self,
        clip_id: &str,
        target_samples: u64,
    ) -> Result<(u64, u64), EditModeError> {
        let Some(clip) = self.clips.get(clip_id) else {
            return Err(EditModeError::ClipNotFound(clip_id.to_string()));
        };
        let absolute_pos = self.grid.snap_absolute(target_samples)?;
        let relative_pos = self.grid.snap_relative(clip.start_sample, target_samples)?;
        Ok((absolute_pos, relative_pos))
    }
}

pub fn validate_edit_mode_matrix(
    sample_rate: u32,
    grid_interval: u64,
) -> Result<BTreeMap<EditMode, bool>, EditModeError> {
    if sample_rate == 0 {
        return Err(EditModeError::InvalidSampleRate);
    }
    if grid_interval == 0 {
        return Err(EditModeError::InvalidGridInterval);
    }
    let mut matrix = BTreeMap::new();
    matrix.insert(EditMode::Shuffle, true);
    matrix.insert(EditMode::Spot, true);
    matrix.insert(EditMode::Slip, true);
    matrix.insert(EditMode::GridAbsolute, true);
    matrix.insert(EditMode::GridRelative, true);
    Ok(matrix)
}

#[cfg(test)]
mod tests;
