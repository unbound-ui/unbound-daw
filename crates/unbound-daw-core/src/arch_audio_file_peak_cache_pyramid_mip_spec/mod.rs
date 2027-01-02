use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_BASE_BLOCK_FRAMES: usize = 64;
const DEFAULT_DECIMATION_FACTOR: usize = 4;
const DEFAULT_MAX_MIP_LEVELS: usize = 10;
const DEFAULT_MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;
const ESTIMATED_BUCKET_BYTES: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeakCacheError {
    InvalidConfig(String),
    InvalidChannelCount(usize),
    InvalidSampleRate(u32),
    InvalidBlockSize(usize),
    InvalidSampleValue,
    ChannelIndexOutOfRange {
        channel: usize,
        channel_count: usize,
    },
    MipLevelOutOfRange {
        level: usize,
        level_count: usize,
    },
    BlockIndexOutOfRange {
        level: usize,
        block: usize,
        block_count: usize,
    },
    InvalidFrameRange {
        start_frame: u64,
        end_frame: u64,
    },
    SourceLengthMismatch {
        expected: usize,
        actual: usize,
    },
    FrameOutOfBounds {
        frame: u64,
        total_frames: u64,
    },
    EmptyBucketSlice,
}

impl fmt::Display for PeakCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(detail) => write!(f, "峰值缓存配置无效：{detail}"),
            Self::InvalidChannelCount(count) => write!(f, "声道数无效：{count}"),
            Self::InvalidSampleRate(rate) => write!(f, "采样率无效：{rate}"),
            Self::InvalidBlockSize(size) => write!(f, "块大小无效：{size}"),
            Self::InvalidSampleValue => write!(f, "检测到非有限采样值"),
            Self::ChannelIndexOutOfRange {
                channel,
                channel_count,
            } => write!(f, "声道索引越界：{channel}（总声道数 {channel_count}）"),
            Self::MipLevelOutOfRange { level, level_count } => {
                write!(f, "MIP 层级越界：{level}（总层数 {level_count}）")
            }
            Self::BlockIndexOutOfRange {
                level,
                block,
                block_count,
            } => write!(
                f,
                "块索引越界：层级 {level}，块 {block}（总块数 {block_count}）"
            ),
            Self::InvalidFrameRange {
                start_frame,
                end_frame,
            } => write!(f, "帧范围无效：起始帧 {start_frame}，结束帧 {end_frame}"),
            Self::SourceLengthMismatch { expected, actual } => {
                write!(f, "声道采样长度不一致：期望 {expected}，实际 {actual}")
            }
            Self::FrameOutOfBounds {
                frame,
                total_frames,
            } => write!(f, "帧位置越界：{frame}（总帧数 {total_frames}）"),
            Self::EmptyBucketSlice => write!(f, "无法合并空的峰值桶集合"),
        }
    }
}

impl std::error::Error for PeakCacheError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeakCacheConfig {
    pub base_block_frames: usize,
    pub decimation_factor: usize,
    pub max_mip_levels: usize,
    pub max_cache_bytes: usize,
}

impl Default for PeakCacheConfig {
    fn default() -> Self {
        Self {
            base_block_frames: DEFAULT_BASE_BLOCK_FRAMES,
            decimation_factor: DEFAULT_DECIMATION_FACTOR,
            max_mip_levels: DEFAULT_MAX_MIP_LEVELS,
            max_cache_bytes: DEFAULT_MAX_CACHE_BYTES,
        }
    }
}

impl PeakCacheConfig {
    pub fn validate(&self) -> Result<(), PeakCacheError> {
        if self.base_block_frames == 0 || !self.base_block_frames.is_power_of_two() {
            return Err(PeakCacheError::InvalidBlockSize(self.base_block_frames));
        }
        if self.decimation_factor < 2 || !self.decimation_factor.is_power_of_two() {
            return Err(PeakCacheError::InvalidConfig(
                "降采样倍率必须为不小于 2 的 2 的幂".to_string(),
            ));
        }
        if self.max_mip_levels == 0 {
            return Err(PeakCacheError::InvalidConfig(
                "最大 MIP 层数必须大于 0".to_string(),
            ));
        }
        if self.max_cache_bytes == 0 {
            return Err(PeakCacheError::InvalidConfig(
                "缓存字节预算必须大于 0".to_string(),
            ));
        }
        Ok(())
    }

    pub fn samples_per_block(&self, level: usize) -> Result<u64, PeakCacheError> {
        self.validate()?;
        if level >= self.max_mip_levels {
            return Err(PeakCacheError::MipLevelOutOfRange {
                level,
                level_count: self.max_mip_levels,
            });
        }
        let mut span = self.base_block_frames as u64;
        let factor = self.decimation_factor as u64;
        for _ in 0..level {
            span = span.checked_mul(factor).ok_or_else(|| {
                PeakCacheError::InvalidConfig("MIP 层级块跨度发生整数溢出".to_string())
            })?;
        }
        Ok(span)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakBucket {
    pub min: f32,
    pub max: f32,
    pub sum_squares: f64,
    pub sample_count: u32,
}

impl PeakBucket {
    pub fn silence() -> Self {
        Self {
            min: 0.0,
            max: 0.0,
            sum_squares: 0.0,
            sample_count: 0,
        }
    }

    pub fn from_samples(samples: &[f32]) -> Result<Self, PeakCacheError> {
        if samples.is_empty() {
            return Ok(Self::silence());
        }
        let mut min_val = f32::INFINITY;
        let mut max_val = f32::NEG_INFINITY;
        let mut sum_sq = 0.0_f64;
        for &sample in samples {
            if !sample.is_finite() {
                return Err(PeakCacheError::InvalidSampleValue);
            }
            if sample < min_val {
                min_val = sample;
            }
            if sample > max_val {
                max_val = sample;
            }
            let wide = f64::from(sample);
            sum_sq += wide * wide;
        }
        let count = u32::try_from(samples.len()).map_err(|_| {
            PeakCacheError::InvalidConfig("单个峰值桶采样数超出 u32 范围".to_string())
        })?;
        Ok(Self {
            min: min_val,
            max: max_val,
            sum_squares: sum_sq,
            sample_count: count,
        })
    }

    pub fn merge(buckets: &[Self]) -> Result<Self, PeakCacheError> {
        if buckets.is_empty() {
            return Err(PeakCacheError::EmptyBucketSlice);
        }
        let mut min_val = f32::INFINITY;
        let mut max_val = f32::NEG_INFINITY;
        let mut sum_sq = 0.0_f64;
        let mut total_count = 0_u32;
        for bucket in buckets {
            if !bucket.min.is_finite() || !bucket.max.is_finite() || !bucket.sum_squares.is_finite()
            {
                return Err(PeakCacheError::InvalidSampleValue);
            }
            if bucket.sample_count == 0 {
                continue;
            }
            if bucket.min < min_val {
                min_val = bucket.min;
            }
            if bucket.max > max_val {
                max_val = bucket.max;
            }
            sum_sq += bucket.sum_squares;
            total_count = total_count.saturating_add(bucket.sample_count);
        }
        if total_count == 0 {
            return Ok(Self::silence());
        }
        Ok(Self {
            min: min_val,
            max: max_val,
            sum_squares: sum_sq,
            sample_count: total_count,
        })
    }

    pub fn rms(&self) -> f32 {
        if self.sample_count == 0 {
            return 0.0;
        }
        let mean = self.sum_squares / f64::from(self.sample_count);
        if mean <= 0.0 {
            return 0.0;
        }
        mean.sqrt() as f32
    }

    pub fn peak_abs(&self) -> f32 {
        if self.sample_count == 0 {
            return 0.0;
        }
        let low = self.min.abs();
        let high = self.max.abs();
        if low >= high { low } else { high }
    }

    pub fn crest_factor(&self) -> f32 {
        let rms_val = self.rms();
        if rms_val <= 0.0 {
            return 0.0;
        }
        self.peak_abs() / rms_val
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BlockIndexKey {
    pub channel: usize,
    pub level: usize,
    pub block: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InvalidationReason {
    SourceEdited,
    SampleRateChanged,
    ChannelLayoutChanged,
    ConfigChanged,
    CacheEvicted,
    ManualRebuild,
}

impl InvalidationReason {
    pub fn label(&self) -> &'static str {
        match self {
            Self::SourceEdited => "源音频被编辑",
            Self::SampleRateChanged => "采样率变更",
            Self::ChannelLayoutChanged => "声道布局变更",
            Self::ConfigChanged => "缓存配置变更",
            Self::CacheEvicted => "超出预算淘汰",
            Self::ManualRebuild => "手动重建",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidationRecord {
    pub revision: u64,
    pub reason: InvalidationReason,
    pub start_frame: u64,
    pub end_frame: u64,
    pub affected_blocks: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MipLevel {
    pub level: usize,
    pub frames_per_block: u64,
    channels: BTreeMap<usize, Vec<PeakBucket>>,
}

impl MipLevel {
    pub fn block_count(&self) -> usize {
        match self.channels.values().next() {
            Some(buckets) => buckets.len(),
            None => 0,
        }
    }

    pub fn bucket(&self, channel: usize, block: usize) -> Result<PeakBucket, PeakCacheError> {
        let channel_count = self.channels.len();
        let buckets =
            self.channels
                .get(&channel)
                .ok_or(PeakCacheError::ChannelIndexOutOfRange {
                    channel,
                    channel_count,
                })?;
        match buckets.get(block) {
            Some(bucket) => Ok(*bucket),
            None => Err(PeakCacheError::BlockIndexOutOfRange {
                level: self.level,
                block,
                block_count: buckets.len(),
            }),
        }
    }

    pub fn estimated_bytes(&self) -> usize {
        let total_buckets: usize = self.channels.values().map(Vec::len).sum();
        total_buckets.saturating_mul(ESTIMATED_BUCKET_BYTES)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeakQueryResult {
    pub level: usize,
    pub frames_per_block: u64,
    pub channel: usize,
    pub start_frame: u64,
    pub end_frame: u64,
    pub columns: Vec<PeakBucket>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeakCacheTelemetry {
    pub level_count: usize,
    pub total_blocks: usize,
    pub dirty_blocks: usize,
    pub estimated_bytes: usize,
    pub budget_bytes: usize,
    pub revision: u64,
    pub invalidation_events: usize,
}

pub fn compute_planar_signature(channels: &[Vec<f32>]) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    let prime = 0x100000001b3_u64;
    for byte in (channels.len() as u64).to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(prime);
    }
    for channel in channels {
        for byte in (channel.len() as u64).to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for &sample in channel {
            for byte in sample.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
        }
    }
    hash
}

#[derive(Debug, Clone)]
pub struct PeakPyramidCache {
    config: PeakCacheConfig,
    sample_rate: u32,
    channel_count: usize,
    total_frames: u64,
    source_signature: u64,
    revision: u64,
    levels: Vec<MipLevel>,
    dirty_blocks: BTreeSet<BlockIndexKey>,
    invalidation_log: Vec<InvalidationRecord>,
}

impl PeakPyramidCache {
    pub fn new(
        config: PeakCacheConfig,
        sample_rate: u32,
        channel_count: usize,
    ) -> Result<Self, PeakCacheError> {
        config.validate()?;
        if sample_rate == 0 {
            return Err(PeakCacheError::InvalidSampleRate(sample_rate));
        }
        if channel_count == 0 {
            return Err(PeakCacheError::InvalidChannelCount(channel_count));
        }
        Ok(Self {
            config,
            sample_rate,
            channel_count,
            total_frames: 0,
            source_signature: 0,
            revision: 0,
            levels: Vec::new(),
            dirty_blocks: BTreeSet::new(),
            invalidation_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &PeakCacheConfig {
        &self.config
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channel_count(&self) -> usize {
        self.channel_count
    }

    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    pub fn source_signature(&self) -> u64 {
        self.source_signature
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn level_count(&self) -> usize {
        self.levels.len()
    }

    pub fn dirty_block_count(&self) -> usize {
        self.dirty_blocks.len()
    }

    pub fn is_block_dirty(&self, key: BlockIndexKey) -> bool {
        self.dirty_blocks.contains(&key)
    }

    pub fn invalidation_log(&self) -> &[InvalidationRecord] {
        &self.invalidation_log
    }

    pub fn level_info(&self, level: usize) -> Result<&MipLevel, PeakCacheError> {
        match self.levels.get(level) {
            Some(mip) => Ok(mip),
            None => Err(PeakCacheError::MipLevelOutOfRange {
                level,
                level_count: self.levels.len(),
            }),
        }
    }

    pub fn estimated_bytes(&self) -> usize {
        self.levels.iter().map(MipLevel::estimated_bytes).sum()
    }

    pub fn is_within_budget(&self) -> bool {
        self.estimated_bytes() <= self.config.max_cache_bytes
    }

    pub fn telemetry(&self) -> PeakCacheTelemetry {
        let total_blocks = self
            .levels
            .iter()
            .map(|mip| mip.block_count().saturating_mul(self.channel_count))
            .sum();
        PeakCacheTelemetry {
            level_count: self.levels.len(),
            total_blocks,
            dirty_blocks: self.dirty_blocks.len(),
            estimated_bytes: self.estimated_bytes(),
            budget_bytes: self.config.max_cache_bytes,
            revision: self.revision,
            invalidation_events: self.invalidation_log.len(),
        }
    }

    fn validate_planar(&self, channels: &[Vec<f32>]) -> Result<usize, PeakCacheError> {
        if channels.len() != self.channel_count {
            return Err(PeakCacheError::ChannelIndexOutOfRange {
                channel: channels.len(),
                channel_count: self.channel_count,
            });
        }
        let expected = match channels.first() {
            Some(first) => first.len(),
            None => 0,
        };
        for channel in channels {
            if channel.len() != expected {
                return Err(PeakCacheError::SourceLengthMismatch {
                    expected,
                    actual: channel.len(),
                });
            }
        }
        Ok(expected)
    }

    pub fn build_from_planar(
        &mut self,
        channels: &[Vec<f32>],
        source_signature: u64,
    ) -> Result<(), PeakCacheError> {
        let frame_count = self.validate_planar(channels)?;
        let mut built_levels = Vec::new();
        let base_block = self.config.base_block_frames;

        let mut base_channels = BTreeMap::new();
        for (ch_idx, samples) in channels.iter().enumerate() {
            let mut buckets = Vec::new();
            if !samples.is_empty() {
                for chunk in samples.chunks(base_block) {
                    buckets.push(PeakBucket::from_samples(chunk)?);
                }
            }
            base_channels.insert(ch_idx, buckets);
        }

        built_levels.push(MipLevel {
            level: 0,
            frames_per_block: base_block as u64,
            channels: base_channels,
        });

        let factor = self.config.decimation_factor;
        let mut level_idx = 1_usize;
        while level_idx < self.config.max_mip_levels {
            let prev_block_count = match built_levels.last() {
                Some(prev) => prev.block_count(),
                None => break,
            };
            if prev_block_count <= 1 {
                break;
            }
            let frames_per_block = self.config.samples_per_block(level_idx)?;
            let mut next_channels = BTreeMap::new();
            if let Some(prev_level) = built_levels.last() {
                for ch_idx in 0..self.channel_count {
                    let prev_buckets = match prev_level.channels.get(&ch_idx) {
                        Some(b) => b,
                        None => {
                            return Err(PeakCacheError::ChannelIndexOutOfRange {
                                channel: ch_idx,
                                channel_count: self.channel_count,
                            });
                        }
                    };
                    let mut merged_buckets = Vec::new();
                    for chunk in prev_buckets.chunks(factor) {
                        merged_buckets.push(PeakBucket::merge(chunk)?);
                    }
                    next_channels.insert(ch_idx, merged_buckets);
                }
            }
            built_levels.push(MipLevel {
                level: level_idx,
                frames_per_block,
                channels: next_channels,
            });
            level_idx += 1;
        }

        self.levels = built_levels;
        self.total_frames = frame_count as u64;
        self.source_signature = source_signature;
        self.dirty_blocks.clear();
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn invalidate_range(
        &mut self,
        start_frame: u64,
        end_frame: u64,
        reason: InvalidationReason,
    ) -> Result<usize, PeakCacheError> {
        if start_frame >= end_frame {
            return Err(PeakCacheError::InvalidFrameRange {
                start_frame,
                end_frame,
            });
        }
        if self.total_frames > 0 && end_frame > self.total_frames {
            return Err(PeakCacheError::FrameOutOfBounds {
                frame: end_frame,
                total_frames: self.total_frames,
            });
        }

        let mut affected = 0_usize;
        for mip in &self.levels {
            let block_count = mip.block_count();
            if block_count == 0 {
                continue;
            }
            let start_block = (start_frame / mip.frames_per_block) as usize;
            let end_block_inclusive = ((end_frame - 1) / mip.frames_per_block) as usize;
            let capped_end = if end_block_inclusive >= block_count {
                block_count - 1
            } else {
                end_block_inclusive
            };
            if start_block > capped_end {
                continue;
            }
            for ch_idx in 0..self.channel_count {
                for block_idx in start_block..=capped_end {
                    let key = BlockIndexKey {
                        channel: ch_idx,
                        level: mip.level,
                        block: block_idx,
                    };
                    if self.dirty_blocks.insert(key) {
                        affected += 1;
                    }
                }
            }
        }

        self.revision = self.revision.saturating_add(1);
        self.invalidation_log.push(InvalidationRecord {
            revision: self.revision,
            reason,
            start_frame,
            end_frame,
            affected_blocks: affected,
        });
        Ok(affected)
    }

    pub fn invalidate_all(&mut self, reason: InvalidationReason) -> usize {
        let mut affected = 0_usize;
        for mip in &self.levels {
            let block_count = mip.block_count();
            for ch_idx in 0..self.channel_count {
                for block_idx in 0..block_count {
                    let key = BlockIndexKey {
                        channel: ch_idx,
                        level: mip.level,
                        block: block_idx,
                    };
                    if self.dirty_blocks.insert(key) {
                        affected += 1;
                    }
                }
            }
        }
        self.revision = self.revision.saturating_add(1);
        self.invalidation_log.push(InvalidationRecord {
            revision: self.revision,
            reason,
            start_frame: 0,
            end_frame: self.total_frames,
            affected_blocks: affected,
        });
        affected
    }

    pub fn rebuild_dirty_from_planar(
        &mut self,
        channels: &[Vec<f32>],
        new_signature: u64,
    ) -> Result<usize, PeakCacheError> {
        let frame_count = self.validate_planar(channels)?;
        if frame_count as u64 != self.total_frames || self.levels.is_empty() {
            self.build_from_planar(channels, new_signature)?;
            return Ok(self
                .levels
                .iter()
                .map(|mip| mip.block_count().saturating_mul(self.channel_count))
                .sum());
        }

        let keys: Vec<BlockIndexKey> = self.dirty_blocks.iter().copied().collect();
        if keys.is_empty() {
            self.source_signature = new_signature;
            return Ok(0);
        }

        let base_block = self.config.base_block_frames;
        let factor = self.config.decimation_factor;
        let mut rebuilt = 0_usize;

        for key in &keys {
            if key.level != 0 {
                continue;
            }
            let samples = match channels.get(key.channel) {
                Some(s) => s,
                None => {
                    return Err(PeakCacheError::ChannelIndexOutOfRange {
                        channel: key.channel,
                        channel_count: self.channel_count,
                    });
                }
            };
            let start = key.block.saturating_mul(base_block);
            let end = start.saturating_add(base_block).min(samples.len());
            let bucket = if start < end {
                PeakBucket::from_samples(&samples[start..end])?
            } else {
                PeakBucket::silence()
            };
            if let Some(level0) = self.levels.get_mut(0)
                && let Some(ch_vec) = level0.channels.get_mut(&key.channel)
                && let Some(slot) = ch_vec.get_mut(key.block)
            {
                *slot = bucket;
                rebuilt += 1;
            }
        }

        let total_levels = self.levels.len();
        for level_idx in 1..total_levels {
            let level_keys: Vec<BlockIndexKey> = keys
                .iter()
                .copied()
                .filter(|k| k.level == level_idx)
                .collect();
            for key in level_keys {
                let start = key.block.saturating_mul(factor);
                let merged = if let Some(prev_level) = self.levels.get(level_idx - 1)
                    && let Some(prev_vec) = prev_level.channels.get(&key.channel)
                {
                    let end = start.saturating_add(factor).min(prev_vec.len());
                    if start < end {
                        PeakBucket::merge(&prev_vec[start..end])?
                    } else {
                        PeakBucket::silence()
                    }
                } else {
                    PeakBucket::silence()
                };
                if let Some(curr_level) = self.levels.get_mut(level_idx)
                    && let Some(ch_vec) = curr_level.channels.get_mut(&key.channel)
                    && let Some(slot) = ch_vec.get_mut(key.block)
                {
                    *slot = merged;
                    rebuilt += 1;
                }
            }
        }

        self.dirty_blocks.clear();
        self.source_signature = new_signature;
        self.revision = self.revision.saturating_add(1);
        Ok(rebuilt)
    }

    pub fn select_mip_level(
        &self,
        start_frame: u64,
        end_frame: u64,
        target_columns: usize,
    ) -> Result<usize, PeakCacheError> {
        if start_frame >= end_frame {
            return Err(PeakCacheError::InvalidFrameRange {
                start_frame,
                end_frame,
            });
        }
        if target_columns == 0 {
            return Err(PeakCacheError::InvalidConfig(
                "目标查询列数必须大于 0".to_string(),
            ));
        }
        if self.levels.is_empty() {
            return Err(PeakCacheError::MipLevelOutOfRange {
                level: 0,
                level_count: 0,
            });
        }
        let span = end_frame - start_frame;
        let frames_per_col = (span / target_columns as u64).max(1);
        let mut selected = 0_usize;
        for mip in &self.levels {
            if mip.frames_per_block <= frames_per_col {
                selected = mip.level;
            } else {
                break;
            }
        }
        Ok(selected)
    }

    pub fn query_range(
        &self,
        channel: usize,
        start_frame: u64,
        end_frame: u64,
        target_columns: usize,
    ) -> Result<PeakQueryResult, PeakCacheError> {
        if channel >= self.channel_count {
            return Err(PeakCacheError::ChannelIndexOutOfRange {
                channel,
                channel_count: self.channel_count,
            });
        }
        if start_frame >= end_frame {
            return Err(PeakCacheError::InvalidFrameRange {
                start_frame,
                end_frame,
            });
        }
        if end_frame > self.total_frames {
            return Err(PeakCacheError::FrameOutOfBounds {
                frame: end_frame,
                total_frames: self.total_frames,
            });
        }
        let level = self.select_mip_level(start_frame, end_frame, target_columns)?;
        let mip = self.level_info(level)?;
        let buckets = mip
            .channels
            .get(&channel)
            .ok_or(PeakCacheError::ChannelIndexOutOfRange {
                channel,
                channel_count: self.channel_count,
            })?;

        let span = end_frame - start_frame;
        let mut columns = Vec::with_capacity(target_columns);
        for col in 0..target_columns {
            let col_start = start_frame + (span.saturating_mul(col as u64)) / target_columns as u64;
            let col_end =
                start_frame + (span.saturating_mul((col + 1) as u64)) / target_columns as u64;
            let effective_end = if col_end <= col_start {
                col_start.saturating_add(1).min(end_frame)
            } else {
                col_end
            };
            let first_block = (col_start / mip.frames_per_block) as usize;
            let last_block_inclusive = ((effective_end - 1) / mip.frames_per_block) as usize;
            let capped_last = last_block_inclusive.min(buckets.len().saturating_sub(1));
            if buckets.is_empty() || first_block > capped_last {
                columns.push(PeakBucket::silence());
            } else {
                columns.push(PeakBucket::merge(&buckets[first_block..=capped_last])?);
            }
        }

        Ok(PeakQueryResult {
            level,
            frames_per_block: mip.frames_per_block,
            channel,
            start_frame,
            end_frame,
            columns,
        })
    }
}

#[cfg(test)]
mod tests;
