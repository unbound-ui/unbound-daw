use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAGIC_BYTES: [u8; 8] = *b"UBDWPKC1";
const FORMAT_VERSION: u16 = 1;
const HEADER_SIZE: usize = 46;
const BUCKET_WIRE_SIZE: usize = 20;
const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeakCacheError {
    InvalidBaseBlockSize {
        size: usize,
    },
    InvalidChannelCount {
        count: usize,
    },
    InvalidMaxLevels {
        levels: usize,
    },
    InvalidSampleRate {
        sample_rate: u32,
    },
    InvalidMipmapFactor {
        raw: u8,
    },
    EmptyClipId,
    ChannelOutOfRange {
        channel: usize,
        channel_count: usize,
    },
    ChannelLengthMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteSample {
        channel: usize,
        frame: usize,
    },
    InvalidViewportWidth {
        width: usize,
    },
    InvalidSamplesPerPixel {
        value_bits: u64,
    },
    EditOutOfRange {
        start: usize,
        end: usize,
        total: usize,
    },
    HeaderTooShort {
        actual: usize,
        required: usize,
    },
    InvalidMagic,
    UnsupportedVersion {
        found: u16,
        expected: u16,
    },
    PayloadLengthMismatch {
        declared: usize,
        actual: usize,
    },
    ChecksumMismatch {
        declared: u64,
        computed: u64,
    },
    CorruptedBucket {
        level: usize,
        bucket: usize,
    },
    CorruptedLevelCount {
        level_count: usize,
    },
    CorruptedFrameCount {
        total_frames: usize,
    },
    BudgetZero,
    EntryTooLargeForBudget {
        entry_bytes: usize,
        budget_bytes: usize,
    },
}

impl fmt::Display for PeakCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBaseBlockSize { size } => {
                write!(f, "基础峰值块大小非法: {size}，必须大于 0 且为 2 的幂")
            }
            Self::InvalidChannelCount { count } => {
                write!(f, "声道数非法: {count}，必须大于 0 且不超过 64")
            }
            Self::InvalidMaxLevels { levels } => {
                write!(
                    f,
                    "金字塔最大层级数非法: {levels}，必须至少为 1 且不超过 24"
                )
            }
            Self::InvalidSampleRate { sample_rate } => {
                write!(f, "采样率非法: {sample_rate}，必须大于 0")
            }
            Self::InvalidMipmapFactor { raw } => {
                write!(f, "多级缩略因子非法: {raw}，仅支持 2 或 4")
            }
            Self::EmptyClipId => write!(f, "音频片段标识不能为空"),
            Self::ChannelOutOfRange {
                channel,
                channel_count,
            } => {
                write!(
                    f,
                    "声道索引越界: 请求声道 {channel}，总声道数 {channel_count}"
                )
            }
            Self::ChannelLengthMismatch { expected, actual } => {
                write!(f, "各声道采样帧数不一致: 预期 {expected}，实际 {actual}")
            }
            Self::NonFiniteSample { channel, frame } => {
                write!(f, "检测到非有限采样值: 声道 {channel}，帧位置 {frame}")
            }
            Self::InvalidViewportWidth { width } => {
                write!(f, "视口像素宽度非法: {width}，必须大于 0")
            }
            Self::InvalidSamplesPerPixel { value_bits } => {
                let value = f64::from_bits(*value_bits);
                write!(f, "每像素采样数非法: {value}，必须为有限正数")
            }
            Self::EditOutOfRange { start, end, total } => {
                write!(
                    f,
                    "编辑或脏标记区间越界: [{start}, {end}) 超出总帧数 {total}"
                )
            }
            Self::HeaderTooShort { actual, required } => {
                write!(
                    f,
                    "序列化头长度不足: 实际 {actual} 字节，至少需要 {required} 字节"
                )
            }
            Self::InvalidMagic => write!(f, "序列化头魔数校验失败"),
            Self::UnsupportedVersion { found, expected } => {
                write!(f, "不支持的序列化格式版本: 当前 {found}，期望 {expected}")
            }
            Self::PayloadLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "载荷长度不匹配: 头声明 {declared} 字节，实际剩余 {actual} 字节"
                )
            }
            Self::ChecksumMismatch { declared, computed } => {
                write!(
                    f,
                    "载荷校验和不匹配: 头声明 {declared:#x}，实际计算 {computed:#x}"
                )
            }
            Self::CorruptedBucket { level, bucket } => {
                write!(f, "峰值桶数据损坏: 层级 {level}，桶索引 {bucket}")
            }
            Self::CorruptedLevelCount { level_count } => {
                write!(f, "序列化层级数量异常: {level_count}")
            }
            Self::CorruptedFrameCount { total_frames } => {
                write!(f, "序列化总帧数异常: {total_frames}")
            }
            Self::BudgetZero => write!(f, "内存预算必须大于 0 字节"),
            Self::EntryTooLargeForBudget {
                entry_bytes,
                budget_bytes,
            } => {
                write!(
                    f,
                    "峰值金字塔体积 {entry_bytes} 字节超过缓存总预算 {budget_bytes} 字节"
                )
            }
        }
    }
}

impl std::error::Error for PeakCacheError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MipmapFactor {
    Two,
    Four,
}

impl MipmapFactor {
    pub fn value(self) -> usize {
        match self {
            Self::Two => 2,
            Self::Four => 4,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::Two => 2,
            Self::Four => 4,
        }
    }

    pub fn from_u8(raw: u8) -> Result<Self, PeakCacheError> {
        match raw {
            2 => Ok(Self::Two),
            4 => Ok(Self::Four),
            other => Err(PeakCacheError::InvalidMipmapFactor { raw: other }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakBucket {
    pub min: f32,
    pub max: f32,
    pub rms_sq: f64,
    pub sample_count: u32,
}

impl PeakBucket {
    pub fn silence() -> Self {
        Self {
            min: 0.0,
            max: 0.0,
            rms_sq: 0.0,
            sample_count: 0,
        }
    }

    pub fn from_samples(
        samples: &[f32],
        channel: usize,
        frame_offset: usize,
    ) -> Result<Self, PeakCacheError> {
        if samples.is_empty() {
            return Ok(Self::silence());
        }
        let mut min_val = f32::INFINITY;
        let mut max_val = f32::NEG_INFINITY;
        let mut sum_sq = 0.0_f64;
        for (idx, &sample) in samples.iter().enumerate() {
            if !sample.is_finite() {
                return Err(PeakCacheError::NonFiniteSample {
                    channel,
                    frame: frame_offset.saturating_add(idx),
                });
            }
            if sample < min_val {
                min_val = sample;
            }
            if sample > max_val {
                max_val = sample;
            }
            let s = f64::from(sample);
            sum_sq += s * s;
        }
        let count = samples.len();
        let count_u32 = match u32::try_from(count) {
            Ok(v) => v,
            Err(_) => u32::MAX,
        };
        Ok(Self {
            min: min_val,
            max: max_val,
            rms_sq: sum_sq / (count as f64),
            sample_count: count_u32,
        })
    }

    pub fn merge(self, other: Self) -> Self {
        if self.sample_count == 0 {
            return other;
        }
        if other.sample_count == 0 {
            return self;
        }
        let total = u64::from(self.sample_count) + u64::from(other.sample_count);
        let weighted_rms_sq = (self.rms_sq * f64::from(self.sample_count)
            + other.rms_sq * f64::from(other.sample_count))
            / (total as f64);
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
            rms_sq: weighted_rms_sq,
            sample_count: match u32::try_from(total) {
                Ok(v) => v,
                Err(_) => u32::MAX,
            },
        }
    }

    pub fn rms(self) -> f64 {
        if self.rms_sq <= 0.0 {
            0.0
        } else {
            self.rms_sq.sqrt()
        }
    }

    fn is_valid(self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && self.rms_sq.is_finite()
            && self.rms_sq >= 0.0
            && (self.sample_count == 0 || self.min <= self.max)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PyramidConfig {
    pub base_block_samples: usize,
    pub factor: MipmapFactor,
    pub max_levels: usize,
    pub channel_count: usize,
}

impl PyramidConfig {
    pub fn validate(&self) -> Result<(), PeakCacheError> {
        if self.base_block_samples == 0 || !self.base_block_samples.is_power_of_two() {
            return Err(PeakCacheError::InvalidBaseBlockSize {
                size: self.base_block_samples,
            });
        }
        if self.channel_count == 0 || self.channel_count > 64 {
            return Err(PeakCacheError::InvalidChannelCount {
                count: self.channel_count,
            });
        }
        if self.max_levels == 0 || self.max_levels > 24 {
            return Err(PeakCacheError::InvalidMaxLevels {
                levels: self.max_levels,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MipmapLevel {
    pub level_index: usize,
    pub samples_per_bucket: usize,
    pub buckets: Vec<PeakBucket>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewportQuery {
    pub channel: usize,
    pub start_frame: usize,
    pub samples_per_pixel: f64,
    pub pixel_width: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PixelColumnPeak {
    pub pixel_index: usize,
    pub start_frame: usize,
    pub end_frame: usize,
    pub bucket: PeakBucket,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewportResult {
    pub selected_level: usize,
    pub samples_per_bucket: usize,
    pub columns: Vec<PixelColumnPeak>,
    pub coverage_frames: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingAppendStats {
    pub appended_frames: usize,
    pub updated_base_blocks: usize,
    pub updated_upper_buckets: usize,
    pub new_total_frames: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildStats {
    pub rebuilt_base_blocks: usize,
    pub rebuilt_upper_buckets: usize,
    pub dirty_channels: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeakPyramid {
    clip_id: String,
    sample_rate: u32,
    config: PyramidConfig,
    total_frames: usize,
    channel_levels: Vec<Vec<MipmapLevel>>,
    dirty_base_blocks: Vec<BTreeSet<usize>>,
    channel_samples: Vec<Vec<f32>>,
}

impl PeakPyramid {
    pub fn build(
        clip_id: String,
        sample_rate: u32,
        config: PyramidConfig,
        planar_samples: Vec<Vec<f32>>,
    ) -> Result<Self, PeakCacheError> {
        if clip_id.trim().is_empty() {
            return Err(PeakCacheError::EmptyClipId);
        }
        if sample_rate == 0 {
            return Err(PeakCacheError::InvalidSampleRate { sample_rate });
        }
        config.validate()?;
        if planar_samples.len() != config.channel_count {
            return Err(PeakCacheError::InvalidChannelCount {
                count: planar_samples.len(),
            });
        }
        let total_frames = planar_samples.first().map_or(0, Vec::len);
        for samples in &planar_samples {
            if samples.len() != total_frames {
                return Err(PeakCacheError::ChannelLengthMismatch {
                    expected: total_frames,
                    actual: samples.len(),
                });
            }
        }
        let mut channel_levels = Vec::with_capacity(config.channel_count);
        for (ch, samples) in planar_samples.iter().enumerate() {
            let levels = build_levels_for_channel(ch, samples, &config)?;
            channel_levels.push(levels);
        }
        let dirty_base_blocks = (0..config.channel_count).map(|_| BTreeSet::new()).collect();
        Ok(Self {
            clip_id,
            sample_rate,
            config,
            total_frames,
            channel_levels,
            dirty_base_blocks,
            channel_samples: planar_samples,
        })
    }

    pub fn clip_id(&self) -> &str {
        &self.clip_id
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn config(&self) -> &PyramidConfig {
        &self.config
    }

    pub fn total_frames(&self) -> usize {
        self.total_frames
    }

    pub fn level_count(&self) -> usize {
        self.channel_levels.first().map_or(0, Vec::len)
    }

    pub fn levels_for_channel(&self, channel: usize) -> Result<&[MipmapLevel], PeakCacheError> {
        self.channel_levels.get(channel).map(Vec::as_slice).ok_or(
            PeakCacheError::ChannelOutOfRange {
                channel,
                channel_count: self.config.channel_count,
            },
        )
    }

    pub fn dirty_block_count(&self, channel: usize) -> Result<usize, PeakCacheError> {
        self.dirty_base_blocks
            .get(channel)
            .map(BTreeSet::len)
            .ok_or(PeakCacheError::ChannelOutOfRange {
                channel,
                channel_count: self.config.channel_count,
            })
    }

    pub fn estimated_bytes(&self) -> usize {
        let mut total = self.clip_id.len() + 64;
        for levels in &self.channel_levels {
            for level in levels {
                total += level.buckets.len() * std::mem::size_of::<PeakBucket>() + 24;
            }
        }
        for dirty in &self.dirty_base_blocks {
            total += dirty.len() * std::mem::size_of::<usize>();
        }
        for samples in &self.channel_samples {
            total += samples.len() * std::mem::size_of::<f32>();
        }
        total
    }

    pub fn select_level_for_spp(&self, samples_per_pixel: f64) -> Result<usize, PeakCacheError> {
        if !samples_per_pixel.is_finite() || samples_per_pixel <= 0.0 {
            return Err(PeakCacheError::InvalidSamplesPerPixel {
                value_bits: samples_per_pixel.to_bits(),
            });
        }
        let Some(levels) = self.channel_levels.first() else {
            return Ok(0);
        };
        let mut chosen = 0_usize;
        for level in levels {
            if (level.samples_per_bucket as f64) <= samples_per_pixel {
                chosen = level.level_index;
            } else {
                break;
            }
        }
        Ok(chosen)
    }

    pub fn query_viewport(&self, query: &ViewportQuery) -> Result<ViewportResult, PeakCacheError> {
        if query.pixel_width == 0 {
            return Err(PeakCacheError::InvalidViewportWidth {
                width: query.pixel_width,
            });
        }
        let selected_level = self.select_level_for_spp(query.samples_per_pixel)?;
        let levels = self.levels_for_channel(query.channel)?;
        let level = levels
            .get(selected_level)
            .ok_or(PeakCacheError::CorruptedLevelCount {
                level_count: levels.len(),
            })?;
        let spb = level.samples_per_bucket;
        let mut columns = Vec::with_capacity(query.pixel_width);
        let mut covered_end = query.start_frame;
        for pixel_index in 0..query.pixel_width {
            let rel_start = ((pixel_index as f64) * query.samples_per_pixel).floor() as usize;
            let rel_end = (((pixel_index + 1) as f64) * query.samples_per_pixel).ceil() as usize;
            let start_frame = query.start_frame.saturating_add(rel_start);
            let raw_end = query.start_frame.saturating_add(rel_end.max(rel_start + 1));
            let end_frame = raw_end.min(self.total_frames);
            if start_frame >= self.total_frames || start_frame >= end_frame {
                columns.push(PixelColumnPeak {
                    pixel_index,
                    start_frame,
                    end_frame: start_frame,
                    bucket: PeakBucket::silence(),
                });
                continue;
            }
            if end_frame > covered_end {
                covered_end = end_frame;
            }
            let first_bucket = start_frame / spb;
            let last_bucket = (end_frame - 1) / spb;
            let mut acc = PeakBucket::silence();
            let capped_last = last_bucket.min(level.buckets.len().saturating_sub(1));
            if !level.buckets.is_empty() && first_bucket <= capped_last {
                for b_idx in first_bucket..=capped_last {
                    if let Some(&b) = level.buckets.get(b_idx) {
                        acc = acc.merge(b);
                    }
                }
            }
            columns.push(PixelColumnPeak {
                pixel_index,
                start_frame,
                end_frame,
                bucket: acc,
            });
        }
        let coverage_frames = covered_end.saturating_sub(query.start_frame);
        Ok(ViewportResult {
            selected_level,
            samples_per_bucket: spb,
            columns,
            coverage_frames,
        })
    }

    pub fn append_samples(
        &mut self,
        channel: usize,
        new_samples: &[f32],
    ) -> Result<StreamingAppendStats, PeakCacheError> {
        if channel >= self.config.channel_count {
            return Err(PeakCacheError::ChannelOutOfRange {
                channel,
                channel_count: self.config.channel_count,
            });
        }
        if new_samples.is_empty() {
            return Ok(StreamingAppendStats {
                appended_frames: 0,
                updated_base_blocks: 0,
                updated_upper_buckets: 0,
                new_total_frames: self.total_frames,
            });
        }
        let prev_len = self.channel_samples[channel].len();
        for (idx, &sample) in new_samples.iter().enumerate() {
            if !sample.is_finite() {
                return Err(PeakCacheError::NonFiniteSample {
                    channel,
                    frame: prev_len.saturating_add(idx),
                });
            }
        }
        self.channel_samples[channel].extend_from_slice(new_samples);
        let new_len = self.channel_samples[channel].len();
        let max_len = match self.channel_samples.iter().map(Vec::len).max() {
            Some(v) => v,
            None => 0,
        };
        self.total_frames = max_len;

        let base_block = self.config.base_block_samples;
        let first_dirty_block = prev_len / base_block;
        let last_dirty_block = (new_len - 1) / base_block;
        let (updated_base, updated_upper) =
            self.recompute_block_range(channel, first_dirty_block, last_dirty_block);

        Ok(StreamingAppendStats {
            appended_frames: new_samples.len(),
            updated_base_blocks: updated_base,
            updated_upper_buckets: updated_upper,
            new_total_frames: self.total_frames,
        })
    }

    pub fn mark_dirty_range(
        &mut self,
        channel: usize,
        start_frame: usize,
        end_frame: usize,
    ) -> Result<usize, PeakCacheError> {
        if channel >= self.config.channel_count {
            return Err(PeakCacheError::ChannelOutOfRange {
                channel,
                channel_count: self.config.channel_count,
            });
        }
        let ch_len = self.channel_samples[channel].len();
        if start_frame > end_frame || end_frame > ch_len {
            return Err(PeakCacheError::EditOutOfRange {
                start: start_frame,
                end: end_frame,
                total: ch_len,
            });
        }
        if start_frame == end_frame {
            return Ok(0);
        }
        let base_block = self.config.base_block_samples;
        let first_block = start_frame / base_block;
        let last_block = (end_frame - 1) / base_block;
        for blk in first_block..=last_block {
            self.dirty_base_blocks[channel].insert(blk);
        }
        Ok(last_block - first_block + 1)
    }

    pub fn edit_sample_range(
        &mut self,
        channel: usize,
        start_frame: usize,
        replacement: &[f32],
    ) -> Result<usize, PeakCacheError> {
        if channel >= self.config.channel_count {
            return Err(PeakCacheError::ChannelOutOfRange {
                channel,
                channel_count: self.config.channel_count,
            });
        }
        let ch_len = self.channel_samples[channel].len();
        let end_frame = start_frame.saturating_add(replacement.len());
        if end_frame > ch_len {
            return Err(PeakCacheError::EditOutOfRange {
                start: start_frame,
                end: end_frame,
                total: ch_len,
            });
        }
        for (idx, &sample) in replacement.iter().enumerate() {
            if !sample.is_finite() {
                return Err(PeakCacheError::NonFiniteSample {
                    channel,
                    frame: start_frame.saturating_add(idx),
                });
            }
        }
        if replacement.is_empty() {
            return Ok(0);
        }
        self.channel_samples[channel][start_frame..end_frame].copy_from_slice(replacement);
        self.mark_dirty_range(channel, start_frame, end_frame)
    }

    pub fn rebuild_dirty_buckets(&mut self) -> RebuildStats {
        let mut rebuilt_base = 0_usize;
        let mut rebuilt_upper = 0_usize;
        let mut dirty_channels = 0_usize;
        let ch_count = self.config.channel_count;
        for ch in 0..ch_count {
            let dirty_indices: Vec<usize> = self.dirty_base_blocks[ch].iter().copied().collect();
            if dirty_indices.is_empty() {
                continue;
            }
            dirty_channels += 1;
            self.dirty_base_blocks[ch].clear();
            let base_block = self.config.base_block_samples;
            let ch_len = self.channel_samples[ch].len();
            let mut parent_dirty = BTreeSet::new();
            for blk in dirty_indices {
                let s = blk * base_block;
                if s >= ch_len {
                    continue;
                }
                let e = (s + base_block).min(ch_len);
                if let Ok(bucket) = PeakBucket::from_samples(&self.channel_samples[ch][s..e], ch, s)
                {
                    if blk < self.channel_levels[ch][0].buckets.len() {
                        self.channel_levels[ch][0].buckets[blk] = bucket;
                    } else if blk == self.channel_levels[ch][0].buckets.len() {
                        self.channel_levels[ch][0].buckets.push(bucket);
                    }
                    rebuilt_base += 1;
                    parent_dirty.insert(blk / self.config.factor.value());
                }
            }
            let level_count = self.channel_levels[ch].len();
            let factor = self.config.factor.value();
            for lvl in 1..level_count {
                if parent_dirty.is_empty() {
                    break;
                }
                let current_indices: Vec<usize> = parent_dirty.iter().copied().collect();
                parent_dirty.clear();
                for parent_idx in current_indices {
                    let merged = merge_children(
                        &self.channel_levels[ch][lvl - 1].buckets,
                        parent_idx,
                        factor,
                    );
                    if let Some(bucket) = merged {
                        let target = &mut self.channel_levels[ch][lvl].buckets;
                        if parent_idx < target.len() {
                            target[parent_idx] = bucket;
                        } else if parent_idx == target.len() {
                            target.push(bucket);
                        }
                        rebuilt_upper += 1;
                        parent_dirty.insert(parent_idx / factor);
                    }
                }
            }
        }
        RebuildStats {
            rebuilt_base_blocks: rebuilt_base,
            rebuilt_upper_buckets: rebuilt_upper,
            dirty_channels,
        }
    }

    fn recompute_block_range(
        &mut self,
        channel: usize,
        first_block: usize,
        last_block: usize,
    ) -> (usize, usize) {
        let base_block = self.config.base_block_samples;
        let factor = self.config.factor.value();
        let ch_len = self.channel_samples[channel].len();
        let needed_base = ch_len.div_ceil(base_block);
        let levels = &mut self.channel_levels[channel];
        if levels[0].buckets.len() < needed_base {
            levels[0].buckets.resize(needed_base, PeakBucket::silence());
        }
        let mut updated_base = 0_usize;
        for blk in first_block..=last_block {
            let s = blk * base_block;
            let e = (s + base_block).min(ch_len);
            if s < e
                && let Ok(bucket) =
                    PeakBucket::from_samples(&self.channel_samples[channel][s..e], channel, s)
            {
                levels[0].buckets[blk] = bucket;
                updated_base += 1;
            }
        }
        let mut updated_upper = 0_usize;
        let mut lo = first_block / factor;
        let mut hi = last_block / factor;
        for lvl in 1..levels.len() {
            let needed = levels[lvl - 1].buckets.len().div_ceil(factor);
            if levels[lvl].buckets.len() < needed {
                levels[lvl].buckets.resize(needed, PeakBucket::silence());
            }
            for p_idx in lo..=hi {
                if let Some(bucket) = merge_children(&levels[lvl - 1].buckets, p_idx, factor) {
                    levels[lvl].buckets[p_idx] = bucket;
                    updated_upper += 1;
                }
            }
            lo /= factor;
            hi /= factor;
        }
        (updated_base, updated_upper)
    }
}

fn merge_children(
    lower_buckets: &[PeakBucket],
    parent_idx: usize,
    factor: usize,
) -> Option<PeakBucket> {
    let start = parent_idx * factor;
    if start >= lower_buckets.len() {
        return None;
    }
    let end = (start + factor).min(lower_buckets.len());
    let mut acc = PeakBucket::silence();
    for &child in &lower_buckets[start..end] {
        acc = acc.merge(child);
    }
    Some(acc)
}

fn build_levels_for_channel(
    channel: usize,
    samples: &[f32],
    config: &PyramidConfig,
) -> Result<Vec<MipmapLevel>, PeakCacheError> {
    let mut levels = Vec::with_capacity(config.max_levels);
    let base_count = if samples.is_empty() {
        0
    } else {
        samples.len().div_ceil(config.base_block_samples)
    };
    let mut base_buckets = Vec::with_capacity(base_count);
    for blk in 0..base_count {
        let start = blk * config.base_block_samples;
        let end = (start + config.base_block_samples).min(samples.len());
        base_buckets.push(PeakBucket::from_samples(
            &samples[start..end],
            channel,
            start,
        )?);
    }
    levels.push(MipmapLevel {
        level_index: 0,
        samples_per_bucket: config.base_block_samples,
        buckets: base_buckets,
    });
    let factor = config.factor.value();
    let mut spb = config.base_block_samples;
    for level_index in 1..config.max_levels {
        spb = match spb.checked_mul(factor) {
            Some(v) => v,
            None => break,
        };
        let prev = &levels[level_index - 1].buckets;
        let count = if prev.is_empty() {
            0
        } else {
            prev.len().div_ceil(factor)
        };
        let mut buckets = Vec::with_capacity(count);
        for parent_idx in 0..count {
            if let Some(merged) = merge_children(prev, parent_idx, factor) {
                buckets.push(merged);
            }
        }
        levels.push(MipmapLevel {
            level_index,
            samples_per_bucket: spb,
            buckets,
        });
    }
    Ok(levels)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeakCacheHeader {
    pub magic: [u8; 8],
    pub version: u16,
    pub sample_rate: u32,
    pub channel_count: u16,
    pub base_block_samples: u32,
    pub factor: u8,
    pub level_count: u8,
    pub total_frames: u64,
    pub payload_len: u64,
    pub checksum_fnv64: u64,
}

pub fn encode_pyramid(pyramid: &PeakPyramid) -> Result<Vec<u8>, PeakCacheError> {
    let mut payload = Vec::new();
    let id_bytes = pyramid.clip_id.as_bytes();
    let id_len = u32::try_from(id_bytes.len()).map_err(|_| PeakCacheError::EmptyClipId)?;
    payload.extend_from_slice(&id_len.to_le_bytes());
    payload.extend_from_slice(id_bytes);

    let level_count = pyramid.level_count();
    for ch in 0..pyramid.config.channel_count {
        for lvl in 0..level_count {
            let level = &pyramid.channel_levels[ch][lvl];
            let spb = u64::try_from(level.samples_per_bucket).map_err(|_| {
                PeakCacheError::CorruptedFrameCount {
                    total_frames: level.samples_per_bucket,
                }
            })?;
            let b_count = u32::try_from(level.buckets.len()).map_err(|_| {
                PeakCacheError::CorruptedFrameCount {
                    total_frames: level.buckets.len(),
                }
            })?;
            payload.extend_from_slice(&spb.to_le_bytes());
            payload.extend_from_slice(&b_count.to_le_bytes());
            for bucket in &level.buckets {
                payload.extend_from_slice(&bucket.min.to_le_bytes());
                payload.extend_from_slice(&bucket.max.to_le_bytes());
                payload.extend_from_slice(&bucket.rms_sq.to_le_bytes());
                payload.extend_from_slice(&bucket.sample_count.to_le_bytes());
            }
        }
    }

    let checksum = fnv1a_64(&payload);
    let mut out = Vec::with_capacity(HEADER_SIZE + payload.len());
    out.extend_from_slice(&MAGIC_BYTES);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    out.extend_from_slice(&pyramid.sample_rate.to_le_bytes());
    out.extend_from_slice(&(pyramid.config.channel_count as u16).to_le_bytes());
    out.extend_from_slice(&(pyramid.config.base_block_samples as u32).to_le_bytes());
    out.push(pyramid.config.factor.as_u8());
    out.push(level_count as u8);
    out.extend_from_slice(&(pyramid.total_frames as u64).to_le_bytes());
    out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    out.extend_from_slice(&checksum.to_le_bytes());
    out.extend_from_slice(&payload);
    Ok(out)
}

pub fn decode_header(bytes: &[u8]) -> Result<PeakCacheHeader, PeakCacheError> {
    if bytes.len() < HEADER_SIZE {
        return Err(PeakCacheError::HeaderTooShort {
            actual: bytes.len(),
            required: HEADER_SIZE,
        });
    }
    let mut magic = [0_u8; 8];
    magic.copy_from_slice(&bytes[0..8]);
    if magic != MAGIC_BYTES {
        return Err(PeakCacheError::InvalidMagic);
    }
    let version = read_u16_le(bytes, 8)?;
    if version != FORMAT_VERSION {
        return Err(PeakCacheError::UnsupportedVersion {
            found: version,
            expected: FORMAT_VERSION,
        });
    }
    let sample_rate = read_u32_le(bytes, 10)?;
    let channel_count = read_u16_le(bytes, 14)?;
    let base_block_samples = read_u32_le(bytes, 16)?;
    let factor = bytes[20];
    let _ = MipmapFactor::from_u8(factor)?;
    let level_count = bytes[21];
    if level_count == 0 || level_count > 24 {
        return Err(PeakCacheError::CorruptedLevelCount {
            level_count: usize::from(level_count),
        });
    }
    let total_frames = read_u64_le(bytes, 22)?;
    let payload_len = read_u64_le(bytes, 30)?;
    let checksum_fnv64 = read_u64_le(bytes, 38)?;
    Ok(PeakCacheHeader {
        magic,
        version,
        sample_rate,
        channel_count,
        base_block_samples,
        factor,
        level_count,
        total_frames,
        payload_len,
        checksum_fnv64,
    })
}

pub fn decode_pyramid(bytes: &[u8]) -> Result<PeakPyramid, PeakCacheError> {
    let header = decode_header(bytes)?;
    let payload = &bytes[HEADER_SIZE..];
    let declared_len =
        usize::try_from(header.payload_len).map_err(|_| PeakCacheError::PayloadLengthMismatch {
            declared: usize::MAX,
            actual: payload.len(),
        })?;
    if payload.len() != declared_len {
        return Err(PeakCacheError::PayloadLengthMismatch {
            declared: declared_len,
            actual: payload.len(),
        });
    }
    let computed_checksum = fnv1a_64(payload);
    if computed_checksum != header.checksum_fnv64 {
        return Err(PeakCacheError::ChecksumMismatch {
            declared: header.checksum_fnv64,
            computed: computed_checksum,
        });
    }
    let factor = MipmapFactor::from_u8(header.factor)?;
    let config = PyramidConfig {
        base_block_samples: header.base_block_samples as usize,
        factor,
        max_levels: usize::from(header.level_count),
        channel_count: usize::from(header.channel_count),
    };
    config.validate()?;
    if header.sample_rate == 0 {
        return Err(PeakCacheError::InvalidSampleRate {
            sample_rate: header.sample_rate,
        });
    }

    let mut cursor = 0_usize;
    let id_len = read_u32_le(payload, cursor)? as usize;
    cursor += 4;
    if cursor.saturating_add(id_len) > payload.len() {
        return Err(PeakCacheError::PayloadLengthMismatch {
            declared: declared_len,
            actual: payload.len(),
        });
    }
    let clip_id = String::from_utf8(payload[cursor..cursor + id_len].to_vec())
        .map_err(|_| PeakCacheError::EmptyClipId)?;
    cursor += id_len;
    if clip_id.trim().is_empty() {
        return Err(PeakCacheError::EmptyClipId);
    }

    let mut channel_levels = Vec::with_capacity(config.channel_count);
    for _ch in 0..config.channel_count {
        let mut levels = Vec::with_capacity(config.max_levels);
        for lvl in 0..config.max_levels {
            let spb = read_u64_le(payload, cursor)? as usize;
            cursor += 8;
            let b_count = read_u32_le(payload, cursor)? as usize;
            cursor += 4;
            let wire_bytes = b_count.saturating_mul(BUCKET_WIRE_SIZE);
            if cursor.saturating_add(wire_bytes) > payload.len() {
                return Err(PeakCacheError::PayloadLengthMismatch {
                    declared: declared_len,
                    actual: payload.len(),
                });
            }
            let mut buckets = Vec::with_capacity(b_count);
            for b_idx in 0..b_count {
                let min = read_f32_le(payload, cursor)?;
                let max = read_f32_le(payload, cursor + 4)?;
                let rms_sq = read_f64_le(payload, cursor + 8)?;
                let sample_count = read_u32_le(payload, cursor + 16)?;
                cursor += BUCKET_WIRE_SIZE;
                let bucket = PeakBucket {
                    min,
                    max,
                    rms_sq,
                    sample_count,
                };
                if !bucket.is_valid() {
                    return Err(PeakCacheError::CorruptedBucket {
                        level: lvl,
                        bucket: b_idx,
                    });
                }
                buckets.push(bucket);
            }
            levels.push(MipmapLevel {
                level_index: lvl,
                samples_per_bucket: spb,
                buckets,
            });
        }
        channel_levels.push(levels);
    }
    if cursor != payload.len() {
        return Err(PeakCacheError::PayloadLengthMismatch {
            declared: cursor,
            actual: payload.len(),
        });
    }
    let total_frames =
        usize::try_from(header.total_frames).map_err(|_| PeakCacheError::CorruptedFrameCount {
            total_frames: usize::MAX,
        })?;
    let dirty_base_blocks = (0..config.channel_count).map(|_| BTreeSet::new()).collect();
    let channel_samples = (0..config.channel_count).map(|_| Vec::new()).collect();
    Ok(PeakPyramid {
        clip_id,
        sample_rate: header.sample_rate,
        config,
        total_frames,
        channel_levels,
        dirty_base_blocks,
        channel_samples,
    })
}

fn fnv1a_64(data: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, PeakCacheError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or(PeakCacheError::HeaderTooShort {
            actual: bytes.len(),
            required: offset + 2,
        })?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, PeakCacheError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(PeakCacheError::HeaderTooShort {
            actual: bytes.len(),
            required: offset + 4,
        })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, PeakCacheError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(PeakCacheError::HeaderTooShort {
            actual: bytes.len(),
            required: offset + 8,
        })?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_f32_le(bytes: &[u8], offset: usize) -> Result<f32, PeakCacheError> {
    Ok(f32::from_bits(read_u32_le(bytes, offset)?))
}

fn read_f64_le(bytes: &[u8], offset: usize) -> Result<f64, PeakCacheError> {
    Ok(f64::from_bits(read_u64_le(bytes, offset)?))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheStats {
    pub entry_count: usize,
    pub used_bytes: usize,
    pub budget_bytes: usize,
    pub evicted_count: u64,
    pub hit_count: u64,
    pub miss_count: u64,
}

#[derive(Debug, Clone)]
struct CacheSlot {
    pyramid: PeakPyramid,
    bytes: usize,
    last_access_tick: u64,
    pin_count: u32,
}

#[derive(Debug, Clone)]
pub struct PeakCacheManager {
    budget_bytes: usize,
    used_bytes: usize,
    clock_tick: u64,
    evicted_count: u64,
    hit_count: u64,
    miss_count: u64,
    entries: BTreeMap<String, CacheSlot>,
    lru_order: BTreeMap<u64, String>,
}

impl PeakCacheManager {
    pub fn new(budget_bytes: usize) -> Result<Self, PeakCacheError> {
        if budget_bytes == 0 {
            return Err(PeakCacheError::BudgetZero);
        }
        Ok(Self {
            budget_bytes,
            used_bytes: 0,
            clock_tick: 0,
            evicted_count: 0,
            hit_count: 0,
            miss_count: 0,
            entries: BTreeMap::new(),
            lru_order: BTreeMap::new(),
        })
    }

    pub fn insert(&mut self, pyramid: PeakPyramid) -> Result<Vec<String>, PeakCacheError> {
        let entry_bytes = pyramid.estimated_bytes();
        if entry_bytes > self.budget_bytes {
            return Err(PeakCacheError::EntryTooLargeForBudget {
                entry_bytes,
                budget_bytes: self.budget_bytes,
            });
        }
        let key = pyramid.clip_id().to_string();
        if let Some(old) = self.entries.remove(&key) {
            self.lru_order.remove(&old.last_access_tick);
            self.used_bytes = self.used_bytes.saturating_sub(old.bytes);
        }
        let mut evicted = self.evict_for_additional(entry_bytes);
        self.clock_tick = self.clock_tick.saturating_add(1);
        let tick = self.clock_tick;
        self.lru_order.insert(tick, key.clone());
        self.entries.insert(
            key,
            CacheSlot {
                pyramid,
                bytes: entry_bytes,
                last_access_tick: tick,
                pin_count: 0,
            },
        );
        self.used_bytes = self.used_bytes.saturating_add(entry_bytes);
        evicted.extend(self.evict_to_budget());
        Ok(evicted)
    }

    pub fn get(&mut self, clip_id: &str) -> Option<&PeakPyramid> {
        if !self.entries.contains_key(clip_id) {
            self.miss_count = self.miss_count.saturating_add(1);
            return None;
        }
        self.hit_count = self.hit_count.saturating_add(1);
        self.touch(clip_id);
        self.entries.get(clip_id).map(|slot| &slot.pyramid)
    }

    pub fn pin(&mut self, clip_id: &str) -> bool {
        let Some(slot) = self.entries.get_mut(clip_id) else {
            return false;
        };
        slot.pin_count = slot.pin_count.saturating_add(1);
        true
    }

    pub fn unpin(&mut self, clip_id: &str) -> bool {
        let Some(slot) = self.entries.get_mut(clip_id) else {
            return false;
        };
        slot.pin_count = slot.pin_count.saturating_sub(1);
        true
    }

    pub fn remove(&mut self, clip_id: &str) -> Option<PeakPyramid> {
        let slot = self.entries.remove(clip_id)?;
        self.lru_order.remove(&slot.last_access_tick);
        self.used_bytes = self.used_bytes.saturating_sub(slot.bytes);
        Some(slot.pyramid)
    }

    pub fn evict_to_budget(&mut self) -> Vec<String> {
        self.evict_for_additional(0)
    }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            entry_count: self.entries.len(),
            used_bytes: self.used_bytes,
            budget_bytes: self.budget_bytes,
            evicted_count: self.evicted_count,
            hit_count: self.hit_count,
            miss_count: self.miss_count,
        }
    }

    fn touch(&mut self, clip_id: &str) {
        self.clock_tick = self.clock_tick.saturating_add(1);
        let new_tick = self.clock_tick;
        if let Some(slot) = self.entries.get_mut(clip_id) {
            self.lru_order.remove(&slot.last_access_tick);
            slot.last_access_tick = new_tick;
            self.lru_order.insert(new_tick, clip_id.to_string());
        }
    }

    fn evict_for_additional(&mut self, additional_bytes: usize) -> Vec<String> {
        let mut evicted = Vec::new();
        while self.used_bytes.saturating_add(additional_bytes) > self.budget_bytes {
            let candidate = self.lru_order.iter().find_map(|(&tick, id)| {
                self.entries
                    .get(id)
                    .filter(|slot| slot.pin_count == 0)
                    .map(|_| (tick, id.clone()))
            });
            let Some((tick, id)) = candidate else {
                break;
            };
            self.lru_order.remove(&tick);
            if let Some(slot) = self.entries.remove(&id) {
                self.used_bytes = self.used_bytes.saturating_sub(slot.bytes);
                self.evicted_count = self.evicted_count.saturating_add(1);
                evicted.push(id);
            }
        }
        evicted
    }
}

#[cfg(test)]
mod tests;
