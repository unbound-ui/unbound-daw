use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;
const REDUCTION_FACTOR: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MipmapLevel {
    Level0,
    Level1,
    Level2,
    Level3,
    Level4,
}

impl MipmapLevel {
    pub fn all() -> [MipmapLevel; 5] {
        [
            MipmapLevel::Level0,
            MipmapLevel::Level1,
            MipmapLevel::Level2,
            MipmapLevel::Level3,
            MipmapLevel::Level4,
        ]
    }

    pub fn samples_per_bin(self) -> usize {
        match self {
            MipmapLevel::Level0 => 64,
            MipmapLevel::Level1 => 256,
            MipmapLevel::Level2 => 1024,
            MipmapLevel::Level3 => 4096,
            MipmapLevel::Level4 => 16384,
        }
    }

    pub fn index(self) -> usize {
        match self {
            MipmapLevel::Level0 => 0,
            MipmapLevel::Level1 => 1,
            MipmapLevel::Level2 => 2,
            MipmapLevel::Level3 => 3,
            MipmapLevel::Level4 => 4,
        }
    }

    pub fn next_coarser(self) -> Option<MipmapLevel> {
        match self {
            MipmapLevel::Level0 => Some(MipmapLevel::Level1),
            MipmapLevel::Level1 => Some(MipmapLevel::Level2),
            MipmapLevel::Level2 => Some(MipmapLevel::Level3),
            MipmapLevel::Level3 => Some(MipmapLevel::Level4),
            MipmapLevel::Level4 => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakBin {
    pub min_sample: f32,
    pub max_sample: f32,
    pub rms: f32,
    pub sample_count: u32,
}

impl PeakBin {
    pub fn from_samples(
        samples: &[f32],
        channel_index: usize,
        base_frame: usize,
    ) -> Result<Self, WaveformCacheError> {
        if samples.is_empty() {
            return Err(WaveformCacheError::EmptyBinSlice);
        }
        let mut min_val = f32::INFINITY;
        let mut max_val = f32::NEG_INFINITY;
        let mut sum_sq = 0.0_f64;
        for (offset, &sample) in samples.iter().enumerate() {
            if !sample.is_finite() {
                return Err(WaveformCacheError::NonFiniteSample {
                    channel_index,
                    frame_index: base_frame + offset,
                });
            }
            if sample < min_val {
                min_val = sample;
            }
            if sample > max_val {
                max_val = sample;
            }
            let s64 = f64::from(sample);
            sum_sq += s64 * s64;
        }
        let count = samples.len();
        let rms = (sum_sq / count as f64).sqrt() as f32;
        Ok(Self {
            min_sample: min_val,
            max_sample: max_val,
            rms,
            sample_count: count as u32,
        })
    }

    pub fn merge_bins(bins: &[PeakBin]) -> Result<Self, WaveformCacheError> {
        if bins.is_empty() {
            return Err(WaveformCacheError::EmptyBinSlice);
        }
        let mut min_val = f32::INFINITY;
        let mut max_val = f32::NEG_INFINITY;
        let mut weighted_energy = 0.0_f64;
        let mut total_samples: u64 = 0;
        for bin in bins {
            if bin.sample_count == 0 {
                return Err(WaveformCacheError::EmptyBinSlice);
            }
            if bin.min_sample < min_val {
                min_val = bin.min_sample;
            }
            if bin.max_sample > max_val {
                max_val = bin.max_sample;
            }
            let rms64 = f64::from(bin.rms);
            let count64 = f64::from(bin.sample_count);
            weighted_energy += rms64 * rms64 * count64;
            total_samples += u64::from(bin.sample_count);
        }
        let merged_rms = (weighted_energy / total_samples as f64).sqrt() as f32;
        Ok(Self {
            min_sample: min_val,
            max_sample: max_val,
            rms: merged_rms,
            sample_count: total_samples as u32,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaveformCacheError {
    EmptyChannels,
    EmptyAudioFrames,
    MismatchedChannelLength {
        channel_index: usize,
        expected: usize,
        actual: usize,
    },
    NonFiniteSample {
        channel_index: usize,
        frame_index: usize,
    },
    InvalidRange {
        start_frame: u64,
        end_frame: u64,
    },
    RangeOutOfBounds {
        end_frame: u64,
        total_frames: u64,
    },
    InvalidViewport {
        reason: &'static str,
    },
    EmptyBinSlice,
    ZeroBudget,
    PageExceedsBudget {
        page_bytes: usize,
        max_bytes: usize,
    },
    PinnedBudgetExhausted {
        required_bytes: usize,
        available_bytes: usize,
    },
    IntegrityMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for WaveformCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WaveformCacheError::EmptyChannels => write!(f, "音频声道列表为空，无法构建波形金字塔"),
            WaveformCacheError::EmptyAudioFrames => {
                write!(f, "音频采样帧数为零，无法构建波形金字塔")
            }
            WaveformCacheError::MismatchedChannelLength {
                channel_index,
                expected,
                actual,
            } => write!(
                f,
                "第 {} 声道采样长度不一致：预期 {} 帧，实际 {} 帧",
                channel_index, expected, actual
            ),
            WaveformCacheError::NonFiniteSample {
                channel_index,
                frame_index,
            } => write!(
                f,
                "检测到非法非有限采样值：声道 {} 第 {} 帧",
                channel_index, frame_index
            ),
            WaveformCacheError::InvalidRange {
                start_frame,
                end_frame,
            } => write!(
                f,
                "采样区间非法：起始帧 {} 必须严格小于结束帧 {}",
                start_frame, end_frame
            ),
            WaveformCacheError::RangeOutOfBounds {
                end_frame,
                total_frames,
            } => write!(
                f,
                "脏区结束帧 {} 超出音频总帧数 {}",
                end_frame, total_frames
            ),
            WaveformCacheError::InvalidViewport { reason } => {
                write!(f, "视口参数非法：{}", reason)
            }
            WaveformCacheError::EmptyBinSlice => write!(f, "峰值统计切片为空或包含零采样分箱"),
            WaveformCacheError::ZeroBudget => write!(f, "缓存内存上限或批处理预算必须大于零"),
            WaveformCacheError::PageExceedsBudget {
                page_bytes,
                max_bytes,
            } => write!(
                f,
                "单页体积 {} 字节超出缓存总上限 {} 字节",
                page_bytes, max_bytes
            ),
            WaveformCacheError::PinnedBudgetExhausted {
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "常驻锁定页占满预算，需要 {} 字节但仅剩 {} 字节可淘汰空间",
                required_bytes, available_bytes
            ),
            WaveformCacheError::IntegrityMismatch { expected, actual } => write!(
                f,
                "波形缓存完整性摘要校验失败：预期 {:#018x}，实际 {:#018x}",
                expected, actual
            ),
        }
    }
}

impl std::error::Error for WaveformCacheError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleRange {
    pub start_frame: u64,
    pub end_frame: u64,
}

impl SampleRange {
    pub fn new(start_frame: u64, end_frame: u64) -> Result<Self, WaveformCacheError> {
        if start_frame >= end_frame {
            return Err(WaveformCacheError::InvalidRange {
                start_frame,
                end_frame,
            });
        }
        Ok(Self {
            start_frame,
            end_frame,
        })
    }

    pub fn len_frames(self) -> u64 {
        self.end_frame - self.start_frame
    }

    pub fn intersects(self, other: SampleRange) -> bool {
        self.start_frame < other.end_frame && other.start_frame < self.end_frame
    }

    pub fn can_coalesce(self, other: SampleRange, coalesce_gap_frames: u64) -> bool {
        let left_end = self.end_frame.saturating_add(coalesce_gap_frames);
        let right_end = other.end_frame.saturating_add(coalesce_gap_frames);
        self.start_frame <= right_end && other.start_frame <= left_end
    }

    pub fn merge(self, other: SampleRange) -> SampleRange {
        SampleRange {
            start_frame: self.start_frame.min(other.start_frame),
            end_frame: self.end_frame.max(other.end_frame),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildStats {
    pub updated_bins_by_level: BTreeMap<MipmapLevel, usize>,
    pub total_updated_bins: usize,
    pub new_revision: u64,
}

#[derive(Debug, Clone)]
pub struct PeakMipmapPyramid {
    clip_id: u64,
    channel_count: u16,
    total_frames: u64,
    revision: u64,
    levels: BTreeMap<MipmapLevel, Vec<Vec<PeakBin>>>,
}

impl PeakMipmapPyramid {
    pub fn build_from_planar_pcm(
        clip_id: u64,
        channels: &[&[f32]],
    ) -> Result<Self, WaveformCacheError> {
        let total_frames = validate_planar_channels(channels)?;
        let mut levels: BTreeMap<MipmapLevel, Vec<Vec<PeakBin>>> = BTreeMap::new();
        let base_step = MipmapLevel::Level0.samples_per_bin();
        let mut level0_channels = Vec::with_capacity(channels.len());
        for (ch_idx, channel) in channels.iter().enumerate() {
            let mut bins = Vec::with_capacity(total_frames.div_ceil(base_step));
            let mut frame = 0;
            while frame < total_frames {
                let end = (frame + base_step).min(total_frames);
                let bin = PeakBin::from_samples(&channel[frame..end], ch_idx, frame)?;
                bins.push(bin);
                frame = end;
            }
            level0_channels.push(bins);
        }
        levels.insert(MipmapLevel::Level0, level0_channels);

        let mut prev_level = MipmapLevel::Level0;
        while let Some(next_level) = prev_level.next_coarser() {
            let mut next_channels = Vec::with_capacity(channels.len());
            if let Some(prev_channels) = levels.get(&prev_level) {
                for prev_bins in prev_channels {
                    let mut coarser_bins =
                        Vec::with_capacity(prev_bins.len().div_ceil(REDUCTION_FACTOR));
                    for chunk in prev_bins.chunks(REDUCTION_FACTOR) {
                        coarser_bins.push(PeakBin::merge_bins(chunk)?);
                    }
                    next_channels.push(coarser_bins);
                }
            }
            levels.insert(next_level, next_channels);
            prev_level = next_level;
        }

        Ok(Self {
            clip_id,
            channel_count: channels.len() as u16,
            total_frames: total_frames as u64,
            revision: 1,
            levels,
        })
    }

    pub fn clip_id(&self) -> u64 {
        self.clip_id
    }

    pub fn channel_count(&self) -> u16 {
        self.channel_count
    }

    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn level_bins(&self, level: MipmapLevel, channel_index: usize) -> Option<&[PeakBin]> {
        self.levels
            .get(&level)
            .and_then(|channels| channels.get(channel_index))
            .map(Vec::as_slice)
    }

    pub fn rebuild_dirty_range(
        &mut self,
        channels: &[&[f32]],
        dirty: SampleRange,
    ) -> Result<RebuildStats, WaveformCacheError> {
        let total_frames = validate_planar_channels(channels)?;
        if channels.len() != usize::from(self.channel_count)
            || total_frames as u64 != self.total_frames
        {
            return Err(WaveformCacheError::MismatchedChannelLength {
                channel_index: 0,
                expected: self.total_frames as usize,
                actual: total_frames,
            });
        }
        if dirty.end_frame > self.total_frames {
            return Err(WaveformCacheError::RangeOutOfBounds {
                end_frame: dirty.end_frame,
                total_frames: self.total_frames,
            });
        }

        let mut updated_bins_by_level = BTreeMap::new();
        let base_step = MipmapLevel::Level0.samples_per_bin();
        let mut bin_start = (dirty.start_frame as usize) / base_step;
        let mut bin_end = ((dirty.end_frame as usize) - 1) / base_step + 1;

        let mut level0_updated = 0_usize;
        if let Some(level0_channels) = self.levels.get_mut(&MipmapLevel::Level0) {
            for (ch_idx, channel_bins) in level0_channels.iter_mut().enumerate() {
                let pcm = channels[ch_idx];
                let clamped_end = bin_end.min(channel_bins.len());
                for (bin_idx, slot) in channel_bins
                    .iter_mut()
                    .enumerate()
                    .take(clamped_end)
                    .skip(bin_start)
                {
                    let f_start = bin_idx * base_step;
                    let f_end = (f_start + base_step).min(total_frames);
                    *slot = PeakBin::from_samples(&pcm[f_start..f_end], ch_idx, f_start)?;
                    level0_updated += 1;
                }
            }
        }
        updated_bins_by_level.insert(MipmapLevel::Level0, level0_updated);

        let mut prev_level = MipmapLevel::Level0;
        while let Some(next_level) = prev_level.next_coarser() {
            let parent_start = bin_start / REDUCTION_FACTOR;
            let parent_end = (bin_end - 1) / REDUCTION_FACTOR + 1;
            let mut updated_parents: Vec<Vec<(usize, PeakBin)>> =
                Vec::with_capacity(channels.len());
            if let Some(prev_channels) = self.levels.get(&prev_level) {
                for prev_bins in prev_channels {
                    let max_parents = prev_bins.len().div_ceil(REDUCTION_FACTOR);
                    let clamped_end = parent_end.min(max_parents);
                    let mut ch_updates =
                        Vec::with_capacity(clamped_end.saturating_sub(parent_start));
                    for parent_idx in parent_start..clamped_end {
                        let c_start = parent_idx * REDUCTION_FACTOR;
                        let c_end = (c_start + REDUCTION_FACTOR).min(prev_bins.len());
                        let merged = PeakBin::merge_bins(&prev_bins[c_start..c_end])?;
                        ch_updates.push((parent_idx, merged));
                    }
                    updated_parents.push(ch_updates);
                }
            }
            let mut level_updated = 0_usize;
            if let Some(next_channels) = self.levels.get_mut(&next_level) {
                for (ch_idx, ch_updates) in updated_parents.into_iter().enumerate() {
                    if let Some(target_bins) = next_channels.get_mut(ch_idx) {
                        for (parent_idx, merged) in ch_updates {
                            if let Some(slot) = target_bins.get_mut(parent_idx) {
                                *slot = merged;
                                level_updated += 1;
                            }
                        }
                    }
                }
            }
            updated_bins_by_level.insert(next_level, level_updated);
            bin_start = parent_start;
            bin_end = parent_end;
            prev_level = next_level;
        }

        self.revision = self.revision.saturating_add(1);
        let total_updated_bins = updated_bins_by_level.values().copied().sum();
        Ok(RebuildStats {
            updated_bins_by_level,
            total_updated_bins,
            new_revision: self.revision,
        })
    }

    pub fn integrity_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.clip_id);
        hash = fnv1a_u64(hash, u64::from(self.channel_count));
        hash = fnv1a_u64(hash, self.total_frames);
        for level in MipmapLevel::all() {
            hash = fnv1a_u64(hash, level.index() as u64);
            if let Some(channels) = self.levels.get(&level) {
                for bins in channels {
                    hash = fnv1a_u64(hash, bins.len() as u64);
                    for bin in bins {
                        hash = fnv1a_bin(hash, *bin);
                    }
                }
            }
        }
        hash
    }

    pub fn verify_integrity(&self, expected_digest: u64) -> Result<(), WaveformCacheError> {
        let actual = self.integrity_digest();
        if actual != expected_digest {
            return Err(WaveformCacheError::IntegrityMismatch {
                expected: expected_digest,
                actual,
            });
        }
        Ok(())
    }

    pub fn estimated_memory_bytes(&self) -> usize {
        let mut total = core::mem::size_of::<Self>();
        for channels in self.levels.values() {
            for bins in channels {
                total += bins.len() * core::mem::size_of::<PeakBin>();
            }
        }
        total
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportSpec {
    pub start_frame: u64,
    pub end_frame: u64,
    pub viewport_width_px: u32,
    pub device_pixel_ratio: f32,
    pub oversample_factor: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMode {
    DirectPcm,
    MipmapPyramid,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelSelection {
    pub render_mode: RenderMode,
    pub level: MipmapLevel,
    pub samples_per_pixel: f64,
    pub effective_target_spp: f64,
    pub visible_bin_start: usize,
    pub visible_bin_end: usize,
}

pub fn select_optimal_level(spec: &ViewportSpec) -> Result<LevelSelection, WaveformCacheError> {
    if spec.start_frame >= spec.end_frame {
        return Err(WaveformCacheError::InvalidRange {
            start_frame: spec.start_frame,
            end_frame: spec.end_frame,
        });
    }
    if spec.viewport_width_px == 0 {
        return Err(WaveformCacheError::InvalidViewport {
            reason: "视口像素宽度必须大于零",
        });
    }
    if !spec.device_pixel_ratio.is_finite() || spec.device_pixel_ratio <= 0.0 {
        return Err(WaveformCacheError::InvalidViewport {
            reason: "设备像素比必须为大于零的有限浮点数",
        });
    }
    if !spec.oversample_factor.is_finite() || spec.oversample_factor <= 0.0 {
        return Err(WaveformCacheError::InvalidViewport {
            reason: "过采样系数必须为大于零的有限浮点数",
        });
    }

    let visible_frames = (spec.end_frame - spec.start_frame) as f64;
    let physical_px = f64::from(spec.viewport_width_px) * f64::from(spec.device_pixel_ratio);
    let samples_per_pixel = visible_frames / physical_px;
    let effective_target_spp = samples_per_pixel / f64::from(spec.oversample_factor);

    let (render_mode, level) =
        if effective_target_spp < MipmapLevel::Level0.samples_per_bin() as f64 {
            (RenderMode::DirectPcm, MipmapLevel::Level0)
        } else {
            let mut chosen = MipmapLevel::Level0;
            for candidate in MipmapLevel::all() {
                if (candidate.samples_per_bin() as f64) <= effective_target_spp {
                    chosen = candidate;
                } else {
                    break;
                }
            }
            (RenderMode::MipmapPyramid, chosen)
        };

    let step = level.samples_per_bin() as u64;
    let visible_bin_start = (spec.start_frame / step) as usize;
    let visible_bin_end = spec.end_frame.div_ceil(step) as usize;

    Ok(LevelSelection {
        render_mode,
        level,
        samples_per_pixel,
        effective_target_spp,
        visible_bin_start,
        visible_bin_end,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DirtyReason {
    LiveRecording,
    ClipEdit,
    GainOrNormalize,
    BackgroundPrefetch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RebuildPriority {
    CriticalVisible,
    HighRecordingTail,
    NormalEdit,
    LowPrefetch,
}

impl RebuildPriority {
    fn rank(self) -> u8 {
        match self {
            RebuildPriority::CriticalVisible => 0,
            RebuildPriority::HighRecordingTail => 1,
            RebuildPriority::NormalEdit => 2,
            RebuildPriority::LowPrefetch => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RebuildTask {
    pub clip_id: u64,
    pub range: SampleRange,
    pub priority: RebuildPriority,
    pub reason: DirtyReason,
    pub sequence_id: u64,
}

#[derive(Debug, Clone)]
pub struct DirtyRebuildScheduler {
    coalesce_gap_frames: u64,
    next_sequence: u64,
    pending_by_clip: BTreeMap<u64, Vec<RebuildTask>>,
}

impl DirtyRebuildScheduler {
    pub fn new(coalesce_gap_frames: u64) -> Self {
        Self {
            coalesce_gap_frames,
            next_sequence: 1,
            pending_by_clip: BTreeMap::new(),
        }
    }

    pub fn mark_dirty(
        &mut self,
        clip_id: u64,
        range: SampleRange,
        reason: DirtyReason,
        viewport_range: Option<SampleRange>,
    ) -> Result<usize, WaveformCacheError> {
        let priority = classify_priority(range, reason, viewport_range);
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);

        let entry = self.pending_by_clip.entry(clip_id).or_default();
        let mut merged_range = range;
        let mut merged_priority = priority;
        let mut merged_reason = reason;
        let mut merged_seq = seq;
        let mut remaining = Vec::with_capacity(entry.len() + 1);

        for existing in entry.drain(..) {
            if merged_range.can_coalesce(existing.range, self.coalesce_gap_frames) {
                merged_range = merged_range.merge(existing.range);
                if existing.priority.rank() < merged_priority.rank() {
                    merged_priority = existing.priority;
                }
                if existing.reason < merged_reason {
                    merged_reason = existing.reason;
                }
                if existing.sequence_id < merged_seq {
                    merged_seq = existing.sequence_id;
                }
            } else {
                remaining.push(existing);
            }
        }

        remaining.push(RebuildTask {
            clip_id,
            range: merged_range,
            priority: merged_priority,
            reason: merged_reason,
            sequence_id: merged_seq,
        });
        remaining.sort_by_key(|task| task.range.start_frame);
        let count = remaining.len();
        *entry = remaining;
        Ok(count)
    }

    pub fn pop_next_batch(
        &mut self,
        max_tasks: usize,
        max_frames_budget: u64,
    ) -> Result<Vec<RebuildTask>, WaveformCacheError> {
        if max_tasks == 0 || max_frames_budget == 0 {
            return Err(WaveformCacheError::ZeroBudget);
        }

        let mut ordered: BTreeMap<(u8, u64, u64, u64), RebuildTask> = BTreeMap::new();
        for (&clip_id, tasks) in &self.pending_by_clip {
            for task in tasks {
                let key = (
                    task.priority.rank(),
                    task.sequence_id,
                    clip_id,
                    task.range.start_frame,
                );
                ordered.insert(key, *task);
            }
        }

        let mut dispatched = Vec::new();
        let mut used_frames: u64 = 0;
        let mut consumed_keys: BTreeSet<(u64, u64, u64)> = BTreeSet::new();
        let mut split_remainders: Vec<RebuildTask> = Vec::new();

        for task in ordered.values() {
            if dispatched.len() >= max_tasks || used_frames >= max_frames_budget {
                break;
            }
            let remaining_budget = max_frames_budget - used_frames;
            let task_frames = task.range.len_frames();
            consumed_keys.insert((task.clip_id, task.range.start_frame, task.range.end_frame));

            if task_frames <= remaining_budget {
                dispatched.push(*task);
                used_frames += task_frames;
            } else {
                let split_point = task.range.start_frame + remaining_budget;
                let head = RebuildTask {
                    clip_id: task.clip_id,
                    range: SampleRange {
                        start_frame: task.range.start_frame,
                        end_frame: split_point,
                    },
                    priority: task.priority,
                    reason: task.reason,
                    sequence_id: task.sequence_id,
                };
                let tail = RebuildTask {
                    clip_id: task.clip_id,
                    range: SampleRange {
                        start_frame: split_point,
                        end_frame: task.range.end_frame,
                    },
                    priority: task.priority,
                    reason: task.reason,
                    sequence_id: task.sequence_id,
                };
                dispatched.push(head);
                split_remainders.push(tail);
                used_frames = max_frames_budget;
            }
        }

        for tasks in self.pending_by_clip.values_mut() {
            tasks.retain(|t| {
                !consumed_keys.contains(&(t.clip_id, t.range.start_frame, t.range.end_frame))
            });
        }
        for remainder in split_remainders {
            let list = self.pending_by_clip.entry(remainder.clip_id).or_default();
            list.push(remainder);
            list.sort_by_key(|t| t.range.start_frame);
        }
        self.pending_by_clip.retain(|_, tasks| !tasks.is_empty());

        Ok(dispatched)
    }

    pub fn pending_task_count(&self) -> usize {
        self.pending_by_clip.values().map(Vec::len).sum()
    }

    pub fn pending_dirty_frames(&self, clip_id: u64) -> u64 {
        self.pending_by_clip
            .get(&clip_id)
            .map(|tasks| tasks.iter().map(|t| t.range.len_frames()).sum())
            .unwrap_or(0)
    }
}

fn classify_priority(
    range: SampleRange,
    reason: DirtyReason,
    viewport_range: Option<SampleRange>,
) -> RebuildPriority {
    if let Some(vp) = viewport_range
        && range.intersects(vp)
    {
        return RebuildPriority::CriticalVisible;
    }
    match reason {
        DirtyReason::LiveRecording => RebuildPriority::HighRecordingTail,
        DirtyReason::ClipEdit | DirtyReason::GainOrNormalize => RebuildPriority::NormalEdit,
        DirtyReason::BackgroundPrefetch => RebuildPriority::LowPrefetch,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CachePageKey {
    pub clip_id: u64,
    pub level: MipmapLevel,
    pub page_index: u32,
}

#[derive(Debug, Clone)]
pub struct WaveformCachePage {
    pub key: CachePageKey,
    pub bins: Vec<PeakBin>,
    pub revision: u64,
    pub digest: u64,
    pub byte_size: usize,
    pub pinned: bool,
}

impl WaveformCachePage {
    pub fn new(key: CachePageKey, bins: Vec<PeakBin>, revision: u64, pinned: bool) -> Self {
        let digest = compute_page_digest(key, revision, &bins);
        let byte_size = core::mem::size_of::<Self>() + bins.len() * core::mem::size_of::<PeakBin>();
        Self {
            key,
            bins,
            revision,
            digest,
            byte_size,
            pinned,
        }
    }

    pub fn verify(&self) -> Result<(), WaveformCacheError> {
        let actual = compute_page_digest(self.key, self.revision, &self.bins);
        if actual != self.digest {
            return Err(WaveformCacheError::IntegrityMismatch {
                expected: self.digest,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    pub page_count: usize,
    pub current_bytes: usize,
    pub max_bytes: usize,
    pub hit_count: u64,
    pub miss_count: u64,
    pub eviction_count: u64,
}

#[derive(Debug, Clone)]
struct CacheEntry {
    page: WaveformCachePage,
    last_access_tick: u64,
}

#[derive(Debug, Clone)]
pub struct PyramidLruCache {
    max_bytes: usize,
    current_bytes: usize,
    access_clock: u64,
    pages: BTreeMap<CachePageKey, CacheEntry>,
    lru_index: BTreeMap<(u64, CachePageKey), ()>,
    hit_count: u64,
    miss_count: u64,
    eviction_count: u64,
}

impl PyramidLruCache {
    pub fn new(max_bytes: usize) -> Result<Self, WaveformCacheError> {
        if max_bytes == 0 {
            return Err(WaveformCacheError::ZeroBudget);
        }
        Ok(Self {
            max_bytes,
            current_bytes: 0,
            access_clock: 0,
            pages: BTreeMap::new(),
            lru_index: BTreeMap::new(),
            hit_count: 0,
            miss_count: 0,
            eviction_count: 0,
        })
    }

    pub fn put_page(
        &mut self,
        page: WaveformCachePage,
    ) -> Result<Vec<CachePageKey>, WaveformCacheError> {
        page.verify()?;
        if page.byte_size > self.max_bytes {
            return Err(WaveformCacheError::PageExceedsBudget {
                page_bytes: page.byte_size,
                max_bytes: self.max_bytes,
            });
        }

        let existing_bytes = self
            .pages
            .get(&page.key)
            .map(|entry| entry.page.byte_size)
            .unwrap_or(0);
        let projected_without_existing = self.current_bytes - existing_bytes;
        let needed_after_insert = projected_without_existing + page.byte_size;

        let mut victims = Vec::new();
        if needed_after_insert > self.max_bytes {
            let mut reclaimable = 0_usize;
            let deficit = needed_after_insert - self.max_bytes;
            for &(_, candidate_key) in self.lru_index.keys() {
                if candidate_key == page.key {
                    continue;
                }
                if let Some(entry) = self.pages.get(&candidate_key)
                    && !entry.page.pinned
                {
                    victims.push(candidate_key);
                    reclaimable += entry.page.byte_size;
                    if reclaimable >= deficit {
                        break;
                    }
                }
            }
            if reclaimable < deficit {
                return Err(WaveformCacheError::PinnedBudgetExhausted {
                    required_bytes: page.byte_size,
                    available_bytes: self.max_bytes.saturating_sub(projected_without_existing)
                        + reclaimable,
                });
            }
        }

        for victim_key in &victims {
            if let Some(removed) = self.pages.remove(victim_key) {
                self.lru_index
                    .remove(&(removed.last_access_tick, *victim_key));
                self.current_bytes -= removed.page.byte_size;
                self.eviction_count += 1;
            }
        }

        if let Some(old_entry) = self.pages.remove(&page.key) {
            self.lru_index
                .remove(&(old_entry.last_access_tick, page.key));
            self.current_bytes -= old_entry.page.byte_size;
        }

        self.access_clock += 1;
        let tick = self.access_clock;
        self.current_bytes += page.byte_size;
        let key = page.key;
        self.pages.insert(
            key,
            CacheEntry {
                page,
                last_access_tick: tick,
            },
        );
        self.lru_index.insert((tick, key), ());
        Ok(victims)
    }

    pub fn get_page(
        &mut self,
        key: CachePageKey,
    ) -> Result<Option<&WaveformCachePage>, WaveformCacheError> {
        let old_tick = match self.pages.get(&key) {
            Some(entry) => entry.last_access_tick,
            None => {
                self.miss_count += 1;
                return Ok(None);
            }
        };

        self.access_clock += 1;
        let new_tick = self.access_clock;
        self.lru_index.remove(&(old_tick, key));
        self.lru_index.insert((new_tick, key), ());

        if let Some(entry) = self.pages.get_mut(&key) {
            entry.last_access_tick = new_tick;
            entry.page.verify()?;
            self.hit_count += 1;
            return Ok(Some(&entry.page));
        }
        Ok(None)
    }

    pub fn get_page_mut(&mut self, key: CachePageKey) -> Option<&mut WaveformCachePage> {
        self.pages.get_mut(&key).map(|entry| &mut entry.page)
    }

    pub fn invalidate_clip_range(
        &mut self,
        clip_id: u64,
        level: MipmapLevel,
        page_start: u32,
        page_end_exclusive: u32,
    ) -> usize {
        let mut to_remove = Vec::new();
        for &key in self.pages.keys() {
            if key.clip_id == clip_id
                && key.level == level
                && key.page_index >= page_start
                && key.page_index < page_end_exclusive
            {
                to_remove.push(key);
            }
        }
        for key in &to_remove {
            if let Some(removed) = self.pages.remove(key) {
                self.lru_index.remove(&(removed.last_access_tick, *key));
                self.current_bytes -= removed.page.byte_size;
            }
        }
        to_remove.len()
    }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            page_count: self.pages.len(),
            current_bytes: self.current_bytes,
            max_bytes: self.max_bytes,
            hit_count: self.hit_count,
            miss_count: self.miss_count,
            eviction_count: self.eviction_count,
        }
    }
}

fn validate_planar_channels(channels: &[&[f32]]) -> Result<usize, WaveformCacheError> {
    if channels.is_empty() {
        return Err(WaveformCacheError::EmptyChannels);
    }
    let expected = channels[0].len();
    if expected == 0 {
        return Err(WaveformCacheError::EmptyAudioFrames);
    }
    for (idx, channel) in channels.iter().enumerate().skip(1) {
        if channel.len() != expected {
            return Err(WaveformCacheError::MismatchedChannelLength {
                channel_index: idx,
                expected,
                actual: channel.len(),
            });
        }
    }
    Ok(expected)
}

fn compute_page_digest(key: CachePageKey, revision: u64, bins: &[PeakBin]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_u64(hash, key.clip_id);
    hash = fnv1a_u64(hash, key.level.index() as u64);
    hash = fnv1a_u64(hash, u64::from(key.page_index));
    hash = fnv1a_u64(hash, revision);
    hash = fnv1a_u64(hash, bins.len() as u64);
    for bin in bins {
        hash = fnv1a_bin(hash, *bin);
    }
    hash
}

fn fnv1a_bin(mut hash: u64, bin: PeakBin) -> u64 {
    hash = fnv1a_u64(hash, u64::from(bin.min_sample.to_bits()));
    hash = fnv1a_u64(hash, u64::from(bin.max_sample.to_bits()));
    hash = fnv1a_u64(hash, u64::from(bin.rms.to_bits()));
    fnv1a_u64(hash, u64::from(bin.sample_count))
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
