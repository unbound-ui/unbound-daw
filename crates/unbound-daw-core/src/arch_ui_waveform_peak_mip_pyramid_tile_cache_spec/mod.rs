use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MAX_BPS: u32 = 10_000;
const DEFAULT_BASE_SAMPLES_PER_BIN: u64 = 64;
const DEFAULT_DOWNSAMPLE_FACTOR: u64 = 2;
const DEFAULT_BINS_PER_TILE: usize = 256;
const DEFAULT_MAX_LEVEL: u8 = 12;
const DEFAULT_MAX_CHANNELS: u16 = 32;
const DEFAULT_MAX_BYTES: usize = 64 * 1024 * 1024;
const DEFAULT_MAX_TILES: usize = 4096;
const DEFAULT_HIGH_WATERMARK_BPS: u32 = 9_000;
const DEFAULT_LOW_WATERMARK_BPS: u32 = 7_500;
const DEFAULT_MAX_EVICTIONS_PER_CYCLE: usize = 128;
const DEFAULT_COARSE_BONUS_LEVELS: u8 = 4;
const DEFAULT_COARSE_SCORE_BONUS: u64 = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PeakCacheError {
    InvalidConfig(String),
    InvalidMipLevel {
        level: u8,
        max_level: u8,
    },
    InvalidChannel {
        channel: u16,
        max_channels: u16,
    },
    InvalidSampleRange {
        start: u64,
        end: u64,
    },
    InvalidSampleValue {
        index: usize,
    },
    BinCountMismatch {
        expected: usize,
        actual: usize,
    },
    ChannelMismatch {
        expected: u16,
        actual: u16,
    },
    SourceMismatch {
        expected: u64,
        actual: u64,
    },
    RevisionMismatch {
        expected: u64,
        actual: u64,
    },
    LevelMismatch {
        expected: u8,
        actual: u8,
    },
    ChecksumMismatch {
        key: TileKey,
        expected: u64,
        actual: u64,
    },
    TileTooLarge {
        tile_bytes: usize,
        max_bytes: usize,
    },
    CacheSaturatedByPinned {
        required_bytes: usize,
        max_bytes: usize,
    },
    ArithmeticOverflow(String),
    TileNotFound(TileKey),
    EmptyChildTiles,
    NonContiguousChildren,
    UnpinnedTile(TileKey),
    InvalidWatermark {
        low_bps: u32,
        high_bps: u32,
    },
}

impl fmt::Display for PeakCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "金字塔或缓存配置非法：{msg}"),
            Self::InvalidMipLevel { level, max_level } => {
                write!(f, "金字塔层级越界：当前 {level}，最大允许 {max_level}")
            }
            Self::InvalidChannel {
                channel,
                max_channels,
            } => write!(
                f,
                "声道索引越界：当前 {channel}，最大允许声道数 {max_channels}"
            ),
            Self::InvalidSampleRange { start, end } => {
                write!(f, "采样区间非法：起始 {start} 大于或等于结束 {end}")
            }
            Self::InvalidSampleValue { index } => {
                write!(f, "采样数据包含非有限值（NaN 或 Inf），索引位置：{index}")
            }
            Self::BinCountMismatch { expected, actual } => {
                write!(f, "峰值桶数量不匹配：期望 {expected}，实际 {actual}")
            }
            Self::ChannelMismatch { expected, actual } => {
                write!(f, "瓦片声道不匹配：期望 {expected}，实际 {actual}")
            }
            Self::SourceMismatch { expected, actual } => {
                write!(f, "音频源标识不匹配：期望 {expected}，实际 {actual}")
            }
            Self::RevisionMismatch { expected, actual } => {
                write!(f, "音频源修订号不匹配：期望 {expected}，实际 {actual}")
            }
            Self::LevelMismatch { expected, actual } => {
                write!(f, "金字塔层级不匹配：期望 {expected}，实际 {actual}")
            }
            Self::ChecksumMismatch {
                key,
                expected,
                actual,
            } => write!(
                f,
                "瓦片校验和不一致：源 {} 声道 {} 层级 {} 索引 {}，期望 {expected:#018x}，实际 {actual:#018x}",
                key.source_id.0, key.channel.0, key.level.0, key.tile_index.0
            ),
            Self::TileTooLarge {
                tile_bytes,
                max_bytes,
            } => write!(
                f,
                "单个瓦片体积超出缓存总上限：瓦片 {tile_bytes} 字节，上限 {max_bytes} 字节"
            ),
            Self::CacheSaturatedByPinned {
                required_bytes,
                max_bytes,
            } => write!(
                f,
                "固定瓦片占满缓存导致无法腾出空间：需要 {required_bytes} 字节，上限 {max_bytes} 字节"
            ),
            Self::ArithmeticOverflow(msg) => write!(f, "数值计算溢出：{msg}"),
            Self::TileNotFound(key) => write!(
                f,
                "未找到目标瓦片：源 {} 声道 {} 层级 {} 索引 {}",
                key.source_id.0, key.channel.0, key.level.0, key.tile_index.0
            ),
            Self::EmptyChildTiles => write!(f, "下采样失败：子层级瓦片列表不能为空"),
            Self::NonContiguousChildren => write!(f, "下采样失败：子层级瓦片索引必须严格连续递增"),
            Self::UnpinnedTile(key) => write!(
                f,
                "无法解除未固定的瓦片：源 {} 声道 {} 层级 {} 索引 {}",
                key.source_id.0, key.channel.0, key.level.0, key.tile_index.0
            ),
            Self::InvalidWatermark { low_bps, high_bps } => write!(
                f,
                "水位线参数非法：低水位 {low_bps} bps，高水位 {high_bps} bps（需满足 0 <= 低水位 <= 高水位 <= {MAX_BPS}）"
            ),
        }
    }
}

impl std::error::Error for PeakCacheError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WaveformSourceId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelIndex(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MipLevel(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileIndex(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileKey {
    pub source_id: WaveformSourceId,
    pub channel: ChannelIndex,
    pub level: MipLevel,
    pub tile_index: TileIndex,
}

impl TileKey {
    pub fn new(
        source_id: WaveformSourceId,
        channel: ChannelIndex,
        level: MipLevel,
        tile_index: TileIndex,
    ) -> Self {
        Self {
            source_id,
            channel,
            level,
            tile_index,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeakBin {
    pub min: f32,
    pub max: f32,
    pub sum_sq: f64,
    pub sample_count: u64,
}

impl PeakBin {
    pub fn silence() -> Self {
        Self {
            min: 0.0,
            max: 0.0,
            sum_sq: 0.0,
            sample_count: 0,
        }
    }

    pub fn from_sample(sample: f32) -> Self {
        let s = if sample.is_finite() { sample } else { 0.0 };
        let sf = s as f64;
        Self {
            min: s,
            max: s,
            sum_sq: sf * sf,
            sample_count: 1,
        }
    }

    pub fn is_valid(&self) -> bool {
        if !self.min.is_finite() || !self.max.is_finite() || !self.sum_sq.is_finite() {
            return false;
        }
        if self.sample_count == 0 {
            return self.min == 0.0 && self.max == 0.0 && self.sum_sq == 0.0;
        }
        self.min <= self.max && self.sum_sq >= 0.0
    }

    pub fn merge(&self, other: &Self) -> Self {
        if self.sample_count == 0 {
            return *other;
        }
        if other.sample_count == 0 {
            return *self;
        }
        Self {
            min: if self.min < other.min {
                self.min
            } else {
                other.min
            },
            max: if self.max > other.max {
                self.max
            } else {
                other.max
            },
            sum_sq: self.sum_sq + other.sum_sq,
            sample_count: self.sample_count.saturating_add(other.sample_count),
        }
    }

    pub fn peak_abs(&self) -> f32 {
        let a = self.min.abs();
        let b = self.max.abs();
        if a > b { a } else { b }
    }

    pub fn rms(&self) -> f32 {
        if self.sample_count == 0 || self.sum_sq <= 0.0 {
            return 0.0;
        }
        (self.sum_sq / self.sample_count as f64).sqrt() as f32
    }

    pub fn is_silent(&self, threshold: f32) -> bool {
        self.peak_abs() <= threshold.abs()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeakTile {
    pub key: TileKey,
    pub samples_per_bin: u64,
    pub start_sample: u64,
    pub sample_count: u64,
    pub source_revision: u64,
    pub bins: Vec<PeakBin>,
    pub checksum: u64,
}

impl PeakTile {
    pub fn new(
        key: TileKey,
        samples_per_bin: u64,
        start_sample: u64,
        sample_count: u64,
        source_revision: u64,
        bins: Vec<PeakBin>,
    ) -> Result<Self, PeakCacheError> {
        if samples_per_bin == 0 {
            return Err(PeakCacheError::InvalidConfig(
                "每桶采样数必须大于 0".to_string(),
            ));
        }
        if bins.is_empty() {
            return Err(PeakCacheError::InvalidConfig(
                "瓦片峰值桶列表不能为空".to_string(),
            ));
        }
        for (idx, bin) in bins.iter().enumerate() {
            if !bin.is_valid() {
                return Err(PeakCacheError::InvalidSampleValue { index: idx });
            }
        }
        let checksum = compute_tile_checksum(
            key,
            samples_per_bin,
            start_sample,
            sample_count,
            source_revision,
            &bins,
        );
        Ok(Self {
            key,
            samples_per_bin,
            start_sample,
            sample_count,
            source_revision,
            bins,
            checksum,
        })
    }

    pub fn verify_checksum(&self) -> bool {
        let actual = compute_tile_checksum(
            self.key,
            self.samples_per_bin,
            self.start_sample,
            self.sample_count,
            self.source_revision,
            &self.bins,
        );
        actual == self.checksum
    }

    pub fn end_sample(&self) -> u64 {
        self.start_sample.saturating_add(self.sample_count)
    }

    pub fn estimated_bytes(&self) -> usize {
        std::mem::size_of::<Self>().saturating_add(
            self.bins
                .len()
                .saturating_mul(std::mem::size_of::<PeakBin>()),
        )
    }

    pub fn overlaps_sample_range(&self, start: u64, end: u64) -> bool {
        if start >= end {
            return false;
        }
        let tile_end = self.end_sample();
        self.start_sample < end && start < tile_end
    }

    pub fn bin_range_for_samples(&self, start: u64, end: u64) -> Option<(usize, usize)> {
        if start >= end || self.samples_per_bin == 0 || !self.overlaps_sample_range(start, end) {
            return None;
        }
        let clamped_start = if start > self.start_sample {
            start - self.start_sample
        } else {
            0
        };
        let tile_end = self.end_sample();
        let clamped_end = if end < tile_end {
            end - self.start_sample
        } else {
            self.sample_count
        };
        let first_bin = (clamped_start / self.samples_per_bin) as usize;
        let last_bin_exclusive = clamped_end.div_ceil(self.samples_per_bin) as usize;
        let bounded_first = first_bin.min(self.bins.len());
        let bounded_last = last_bin_exclusive.min(self.bins.len());
        if bounded_first >= bounded_last {
            return None;
        }
        Some((bounded_first, bounded_last))
    }

    pub fn slice_bins_for_samples(&self, start: u64, end: u64) -> &[PeakBin] {
        match self.bin_range_for_samples(start, end) {
            Some((first, last)) => &self.bins[first..last],
            None => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MipPyramidConfig {
    pub base_samples_per_bin: u64,
    pub downsample_factor: u64,
    pub bins_per_tile: usize,
    pub max_level: u8,
    pub max_channels: u16,
}

impl Default for MipPyramidConfig {
    fn default() -> Self {
        Self {
            base_samples_per_bin: DEFAULT_BASE_SAMPLES_PER_BIN,
            downsample_factor: DEFAULT_DOWNSAMPLE_FACTOR,
            bins_per_tile: DEFAULT_BINS_PER_TILE,
            max_level: DEFAULT_MAX_LEVEL,
            max_channels: DEFAULT_MAX_CHANNELS,
        }
    }
}

impl MipPyramidConfig {
    pub fn validate(&self) -> Result<(), PeakCacheError> {
        if self.base_samples_per_bin == 0 {
            return Err(PeakCacheError::InvalidConfig(
                "基础层级每桶采样数必须大于 0".to_string(),
            ));
        }
        if self.downsample_factor < 2 {
            return Err(PeakCacheError::InvalidConfig(
                "下采样倍率必须至少为 2".to_string(),
            ));
        }
        if self.bins_per_tile == 0 {
            return Err(PeakCacheError::InvalidConfig(
                "单瓦片峰值桶数必须大于 0".to_string(),
            ));
        }
        if !self
            .bins_per_tile
            .is_multiple_of(self.downsample_factor as usize)
        {
            return Err(PeakCacheError::InvalidConfig(
                "单瓦片峰值桶数必须能被下采样倍率整除".to_string(),
            ));
        }
        if self.max_channels == 0 {
            return Err(PeakCacheError::InvalidConfig(
                "最大声道数必须大于 0".to_string(),
            ));
        }
        self.samples_per_tile_at(MipLevel(self.max_level))?;
        Ok(())
    }

    pub fn validate_level(&self, level: MipLevel) -> Result<(), PeakCacheError> {
        if level.0 > self.max_level {
            return Err(PeakCacheError::InvalidMipLevel {
                level: level.0,
                max_level: self.max_level,
            });
        }
        Ok(())
    }

    pub fn validate_channel(&self, channel: ChannelIndex) -> Result<(), PeakCacheError> {
        if channel.0 >= self.max_channels {
            return Err(PeakCacheError::InvalidChannel {
                channel: channel.0,
                max_channels: self.max_channels,
            });
        }
        Ok(())
    }

    pub fn samples_per_bin_at(&self, level: MipLevel) -> Result<u64, PeakCacheError> {
        self.validate_level(level)?;
        let mut spb = self.base_samples_per_bin;
        for _ in 0..level.0 {
            spb = spb.checked_mul(self.downsample_factor).ok_or_else(|| {
                PeakCacheError::ArithmeticOverflow("每桶采样数乘法溢出".to_string())
            })?;
        }
        Ok(spb)
    }

    pub fn samples_per_tile_at(&self, level: MipLevel) -> Result<u64, PeakCacheError> {
        let spb = self.samples_per_bin_at(level)?;
        spb.checked_mul(self.bins_per_tile as u64).ok_or_else(|| {
            PeakCacheError::ArithmeticOverflow("单瓦片覆盖采样数乘法溢出".to_string())
        })
    }

    pub fn select_mip_level(&self, samples_per_pixel: f64, oversample_ratio: f64) -> MipLevel {
        if !samples_per_pixel.is_finite() || samples_per_pixel <= 0.0 {
            return MipLevel(0);
        }
        let ratio = if oversample_ratio.is_finite() && oversample_ratio >= 1.0 {
            oversample_ratio
        } else {
            1.0
        };
        let target_spb = samples_per_pixel / ratio;
        let mut chosen = MipLevel(0);
        for raw_level in 0..=self.max_level {
            let level = MipLevel(raw_level);
            if let Ok(spb) = self.samples_per_bin_at(level) {
                if (spb as f64) <= target_spb {
                    chosen = level;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        chosen
    }

    pub fn tile_index_for_sample(
        &self,
        level: MipLevel,
        sample: u64,
    ) -> Result<TileIndex, PeakCacheError> {
        let spt = self.samples_per_tile_at(level)?;
        Ok(TileIndex(sample / spt))
    }

    pub fn tile_indices_for_range(
        &self,
        level: MipLevel,
        start_sample: u64,
        end_sample: u64,
    ) -> Result<Vec<TileIndex>, PeakCacheError> {
        if start_sample >= end_sample {
            return Err(PeakCacheError::InvalidSampleRange {
                start: start_sample,
                end: end_sample,
            });
        }
        let spt = self.samples_per_tile_at(level)?;
        let first_idx = start_sample / spt;
        let last_idx = (end_sample - 1) / spt;
        let mut out = Vec::new();
        let mut current = first_idx;
        loop {
            out.push(TileIndex(current));
            if current == last_idx {
                break;
            }
            current = current.saturating_add(1);
        }
        Ok(out)
    }

    pub fn parent_key(&self, key: TileKey) -> Result<Option<TileKey>, PeakCacheError> {
        self.validate_level(key.level)?;
        if key.level.0 >= self.max_level {
            return Ok(None);
        }
        let parent_idx = key.tile_index.0 / self.downsample_factor;
        Ok(Some(TileKey::new(
            key.source_id,
            key.channel,
            MipLevel(key.level.0 + 1),
            TileIndex(parent_idx),
        )))
    }
}

pub fn build_base_tile_from_samples(
    config: &MipPyramidConfig,
    source_id: WaveformSourceId,
    channel: ChannelIndex,
    tile_index: TileIndex,
    source_revision: u64,
    samples: &[f32],
) -> Result<PeakTile, PeakCacheError> {
    config.validate()?;
    config.validate_channel(channel)?;
    let spb = config.base_samples_per_bin as usize;
    let spt = config.samples_per_tile_at(MipLevel(0))?;
    let start_sample = tile_index
        .0
        .checked_mul(spt)
        .ok_or_else(|| PeakCacheError::ArithmeticOverflow("瓦片起始采样偏移溢出".to_string()))?;
    if samples.len() as u64 > spt {
        return Err(PeakCacheError::InvalidConfig(format!(
            "输入采样长度 {} 超出单瓦片容量 {}",
            samples.len(),
            spt
        )));
    }
    for (idx, value) in samples.iter().enumerate() {
        if !value.is_finite() {
            return Err(PeakCacheError::InvalidSampleValue { index: idx });
        }
    }
    let mut bins = Vec::with_capacity(config.bins_per_tile);
    let mut offset = 0usize;
    while bins.len() < config.bins_per_tile {
        if offset >= samples.len() {
            bins.push(PeakBin::silence());
        } else {
            let end = (offset + spb).min(samples.len());
            let mut acc = PeakBin::silence();
            for s in &samples[offset..end] {
                acc = acc.merge(&PeakBin::from_sample(*s));
            }
            bins.push(acc);
            offset = end;
        }
    }
    let key = TileKey::new(source_id, channel, MipLevel(0), tile_index);
    PeakTile::new(
        key,
        config.base_samples_per_bin,
        start_sample,
        samples.len() as u64,
        source_revision,
        bins,
    )
}

pub fn downsample_parent_tile(
    config: &MipPyramidConfig,
    children: &[&PeakTile],
) -> Result<PeakTile, PeakCacheError> {
    config.validate()?;
    if children.is_empty() {
        return Err(PeakCacheError::EmptyChildTiles);
    }
    let factor = config.downsample_factor as usize;
    if children.len() > factor {
        return Err(PeakCacheError::InvalidConfig(format!(
            "子瓦片数量 {} 超过下采样倍率 {}",
            children.len(),
            factor
        )));
    }
    let first = children[0];
    if first.key.level.0 >= config.max_level {
        return Err(PeakCacheError::InvalidMipLevel {
            level: first.key.level.0.saturating_add(1),
            max_level: config.max_level,
        });
    }
    let parent_level = MipLevel(first.key.level.0 + 1);
    let parent_index = TileIndex(first.key.tile_index.0 / config.downsample_factor);
    let base_child_index = parent_index.0.saturating_mul(config.downsample_factor);
    let mut prev_index: Option<u64> = None;
    for child in children {
        if child.key.source_id != first.key.source_id {
            return Err(PeakCacheError::SourceMismatch {
                expected: first.key.source_id.0,
                actual: child.key.source_id.0,
            });
        }
        if child.key.channel != first.key.channel {
            return Err(PeakCacheError::ChannelMismatch {
                expected: first.key.channel.0,
                actual: child.key.channel.0,
            });
        }
        if child.key.level != first.key.level {
            return Err(PeakCacheError::LevelMismatch {
                expected: first.key.level.0,
                actual: child.key.level.0,
            });
        }
        if child.source_revision != first.source_revision {
            return Err(PeakCacheError::RevisionMismatch {
                expected: first.source_revision,
                actual: child.source_revision,
            });
        }
        if child.bins.len() != config.bins_per_tile {
            return Err(PeakCacheError::BinCountMismatch {
                expected: config.bins_per_tile,
                actual: child.bins.len(),
            });
        }
        if child.key.tile_index.0 / config.downsample_factor != parent_index.0 {
            return Err(PeakCacheError::NonContiguousChildren);
        }
        if let Some(prev) = prev_index
            && child.key.tile_index.0 != prev.saturating_add(1)
        {
            return Err(PeakCacheError::NonContiguousChildren);
        }
        if !child.verify_checksum() {
            let actual = compute_tile_checksum(
                child.key,
                child.samples_per_bin,
                child.start_sample,
                child.sample_count,
                child.source_revision,
                &child.bins,
            );
            return Err(PeakCacheError::ChecksumMismatch {
                key: child.key,
                expected: child.checksum,
                actual,
            });
        }
        prev_index = Some(child.key.tile_index.0);
    }

    let child_bins_per_parent_slot = factor;
    let bins_per_child_out = config.bins_per_tile / factor;
    let mut parent_bins = Vec::with_capacity(config.bins_per_tile);
    let mut slot_map: BTreeMap<u64, &PeakTile> = BTreeMap::new();
    for child in children {
        let rel = child.key.tile_index.0.saturating_sub(base_child_index);
        slot_map.insert(rel, *child);
    }
    let mut total_sample_count: u64 = 0;
    for rel in 0..config.downsample_factor {
        if let Some(child) = slot_map.get(&rel) {
            total_sample_count = total_sample_count.saturating_add(child.sample_count);
            for out_idx in 0..bins_per_child_out {
                let start = out_idx * child_bins_per_parent_slot;
                let end = start + child_bins_per_parent_slot;
                let mut merged = PeakBin::silence();
                for bin in &child.bins[start..end] {
                    merged = merged.merge(bin);
                }
                parent_bins.push(merged);
            }
        } else {
            for _ in 0..bins_per_child_out {
                parent_bins.push(PeakBin::silence());
            }
        }
    }

    let parent_spb = config.samples_per_bin_at(parent_level)?;
    let parent_spt = config.samples_per_tile_at(parent_level)?;
    let parent_start = parent_index
        .0
        .checked_mul(parent_spt)
        .ok_or_else(|| PeakCacheError::ArithmeticOverflow("父瓦片起始采样偏移溢出".to_string()))?;
    let parent_key = TileKey::new(
        first.key.source_id,
        first.key.channel,
        parent_level,
        parent_index,
    );
    PeakTile::new(
        parent_key,
        parent_spb,
        parent_start,
        total_sample_count,
        first.source_revision,
        parent_bins,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvictionPolicy {
    Lru,
    LruWithMipPriority,
    WeightedScore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheConfig {
    pub max_bytes: usize,
    pub max_tiles: usize,
    pub high_watermark_bps: u32,
    pub low_watermark_bps: u32,
    pub max_evictions_per_cycle: usize,
    pub coarse_level_bonus_levels: u8,
    pub coarse_level_score_bonus: u64,
    pub eviction_policy: EvictionPolicy,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            max_bytes: DEFAULT_MAX_BYTES,
            max_tiles: DEFAULT_MAX_TILES,
            high_watermark_bps: DEFAULT_HIGH_WATERMARK_BPS,
            low_watermark_bps: DEFAULT_LOW_WATERMARK_BPS,
            max_evictions_per_cycle: DEFAULT_MAX_EVICTIONS_PER_CYCLE,
            coarse_level_bonus_levels: DEFAULT_COARSE_BONUS_LEVELS,
            coarse_level_score_bonus: DEFAULT_COARSE_SCORE_BONUS,
            eviction_policy: EvictionPolicy::LruWithMipPriority,
        }
    }
}

impl CacheConfig {
    pub fn validate(&self) -> Result<(), PeakCacheError> {
        if self.max_bytes == 0 {
            return Err(PeakCacheError::InvalidConfig(
                "缓存字节上限必须大于 0".to_string(),
            ));
        }
        if self.max_tiles == 0 {
            return Err(PeakCacheError::InvalidConfig(
                "缓存瓦片数量上限必须大于 0".to_string(),
            ));
        }
        if self.low_watermark_bps > self.high_watermark_bps || self.high_watermark_bps > MAX_BPS {
            return Err(PeakCacheError::InvalidWatermark {
                low_bps: self.low_watermark_bps,
                high_bps: self.high_watermark_bps,
            });
        }
        if self.max_evictions_per_cycle == 0 {
            return Err(PeakCacheError::InvalidConfig(
                "单轮最大淘汰瓦片数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }

    pub fn high_watermark_bytes(&self) -> usize {
        ((self.max_bytes as u128) * (self.high_watermark_bps as u128) / (MAX_BPS as u128)) as usize
    }

    pub fn low_watermark_bytes(&self) -> usize {
        ((self.max_bytes as u128) * (self.low_watermark_bps as u128) / (MAX_BPS as u128)) as usize
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsertOutcome {
    pub replaced: bool,
    pub evicted_keys: Vec<TileKey>,
    pub evicted_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvictionReport {
    pub evicted_keys: Vec<TileKey>,
    pub evicted_bytes: usize,
    pub remaining_bytes: usize,
    pub remaining_tiles: usize,
    pub pinned_skipped: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ViewportRequest {
    pub source_id: WaveformSourceId,
    pub channels: Vec<ChannelIndex>,
    pub visible_start: u64,
    pub visible_end: u64,
    pub viewport_width_px: f64,
    pub oversample_ratio: f64,
    pub prefetch_margin_tiles: u64,
    pub max_fallback_levels: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewportResolution {
    pub selected_level: MipLevel,
    pub hit_keys: Vec<TileKey>,
    pub missing_keys: Vec<TileKey>,
    pub fallback_map: BTreeMap<TileKey, TileKey>,
    pub prefetch_keys: Vec<TileKey>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheStats {
    pub current_bytes: usize,
    pub current_tiles: usize,
    pub pinned_tiles: usize,
    pub hits: u64,
    pub misses: u64,
    pub fallback_hits: u64,
    pub evictions: u64,
    pub invalidations: u64,
    pub hit_rate_bps: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheAuditReport {
    pub accounting_ok: bool,
    pub checksum_failures: Vec<TileKey>,
    pub current_bytes: usize,
    pub current_tiles: usize,
    pub pinned_tiles: usize,
    pub state_digest: u64,
}

impl CacheAuditReport {
    pub fn is_healthy(&self) -> bool {
        self.accounting_ok && self.checksum_failures.is_empty()
    }

    pub fn render_summary_zh(&self) -> String {
        let status = if self.is_healthy() {
            "正常"
        } else {
            "异常"
        };
        format!(
            "瓦片缓存审计状态：{status}，记账一致：{}，校验失败数：{}，当前瓦片：{}，当前字节：{}，固定瓦片：{}，状态指纹：{:#018x}",
            if self.accounting_ok { "是" } else { "否" },
            self.checksum_failures.len(),
            self.current_tiles,
            self.current_bytes,
            self.pinned_tiles,
            self.state_digest
        )
    }
}

#[derive(Clone, Debug)]
struct CacheEntry {
    tile: PeakTile,
    bytes: usize,
    last_access_tick: u64,
    access_count: u64,
    pin_count: u32,
}

pub struct WaveformPeakTileCache {
    pyramid: MipPyramidConfig,
    config: CacheConfig,
    entries: BTreeMap<TileKey, CacheEntry>,
    current_bytes: usize,
    tick: u64,
    hits: u64,
    misses: u64,
    fallback_hits: u64,
    evictions: u64,
    invalidations: u64,
}

impl WaveformPeakTileCache {
    pub fn new(pyramid: MipPyramidConfig, config: CacheConfig) -> Result<Self, PeakCacheError> {
        pyramid.validate()?;
        config.validate()?;
        Ok(Self {
            pyramid,
            config,
            entries: BTreeMap::new(),
            current_bytes: 0,
            tick: 0,
            hits: 0,
            misses: 0,
            fallback_hits: 0,
            evictions: 0,
            invalidations: 0,
        })
    }

    pub fn pyramid_config(&self) -> &MipPyramidConfig {
        &self.pyramid
    }

    pub fn cache_config(&self) -> &CacheConfig {
        &self.config
    }

    pub fn insert_tile(&mut self, tile: PeakTile) -> Result<InsertOutcome, PeakCacheError> {
        self.pyramid.validate_level(tile.key.level)?;
        self.pyramid.validate_channel(tile.key.channel)?;
        if tile.bins.len() != self.pyramid.bins_per_tile {
            return Err(PeakCacheError::BinCountMismatch {
                expected: self.pyramid.bins_per_tile,
                actual: tile.bins.len(),
            });
        }
        if !tile.verify_checksum() {
            let actual = compute_tile_checksum(
                tile.key,
                tile.samples_per_bin,
                tile.start_sample,
                tile.sample_count,
                tile.source_revision,
                &tile.bins,
            );
            return Err(PeakCacheError::ChecksumMismatch {
                key: tile.key,
                expected: tile.checksum,
                actual,
            });
        }

        let tile_bytes = tile.estimated_bytes();
        if tile_bytes > self.config.max_bytes {
            return Err(PeakCacheError::TileTooLarge {
                tile_bytes,
                max_bytes: self.config.max_bytes,
            });
        }

        let mut evicted_keys = Vec::new();
        let mut evicted_bytes = 0usize;
        let replaced = self.entries.contains_key(&tile.key);
        let existing_bytes = self.entries.get(&tile.key).map_or(0, |e| e.bytes);
        let existing_pin = self.entries.get(&tile.key).map_or(0, |e| e.pin_count);

        let projected_bytes = self
            .current_bytes
            .saturating_sub(existing_bytes)
            .saturating_add(tile_bytes);
        let projected_tiles = if replaced {
            self.entries.len()
        } else {
            self.entries.len().saturating_add(1)
        };

        if projected_bytes > self.config.max_bytes || projected_tiles > self.config.max_tiles {
            let byte_need = projected_bytes.saturating_sub(self.config.max_bytes);
            let tile_need = projected_tiles.saturating_sub(self.config.max_tiles);
            let (ek, eb) = self.evict_for_space(byte_need, tile_need, Some(tile.key))?;
            evicted_keys = ek;
            evicted_bytes = eb;
        }

        self.tick = self.tick.saturating_add(1);
        let entry = CacheEntry {
            tile,
            bytes: tile_bytes,
            last_access_tick: self.tick,
            access_count: 1,
            pin_count: existing_pin,
        };
        if let Some(old) = self.entries.insert(entry.tile.key, entry) {
            self.current_bytes = self.current_bytes.saturating_sub(old.bytes);
        }
        self.current_bytes = self.current_bytes.saturating_add(tile_bytes);

        Ok(InsertOutcome {
            replaced,
            evicted_keys,
            evicted_bytes,
        })
    }

    pub fn get_tile(&mut self, key: &TileKey) -> Option<&PeakTile> {
        if self.entries.contains_key(key) {
            self.tick = self.tick.saturating_add(1);
            self.hits = self.hits.saturating_add(1);
            if let Some(entry) = self.entries.get_mut(key) {
                entry.last_access_tick = self.tick;
                entry.access_count = entry.access_count.saturating_add(1);
                return Some(&entry.tile);
            }
        }
        self.misses = self.misses.saturating_add(1);
        None
    }

    pub fn peek_tile(&self, key: &TileKey) -> Option<&PeakTile> {
        self.entries.get(key).map(|e| &e.tile)
    }

    pub fn pin(&mut self, key: &TileKey) -> Result<u32, PeakCacheError> {
        let entry = self
            .entries
            .get_mut(key)
            .ok_or(PeakCacheError::TileNotFound(*key))?;
        entry.pin_count = entry.pin_count.saturating_add(1);
        Ok(entry.pin_count)
    }

    pub fn unpin(&mut self, key: &TileKey) -> Result<u32, PeakCacheError> {
        let entry = self
            .entries
            .get_mut(key)
            .ok_or(PeakCacheError::TileNotFound(*key))?;
        if entry.pin_count == 0 {
            return Err(PeakCacheError::UnpinnedTile(*key));
        }
        entry.pin_count -= 1;
        Ok(entry.pin_count)
    }

    pub fn pin_count(&self, key: &TileKey) -> Option<u32> {
        self.entries.get(key).map(|e| e.pin_count)
    }

    pub fn resolve_viewport(
        &mut self,
        request: &ViewportRequest,
    ) -> Result<ViewportResolution, PeakCacheError> {
        if request.visible_start >= request.visible_end {
            return Err(PeakCacheError::InvalidSampleRange {
                start: request.visible_start,
                end: request.visible_end,
            });
        }
        if !request.viewport_width_px.is_finite() || request.viewport_width_px <= 0.0 {
            return Err(PeakCacheError::InvalidConfig(
                "视口像素宽度必须为正有限数".to_string(),
            ));
        }
        let samples_per_pixel =
            (request.visible_end - request.visible_start) as f64 / request.viewport_width_px;
        let selected_level = self
            .pyramid
            .select_mip_level(samples_per_pixel, request.oversample_ratio);
        let visible_indices = self.pyramid.tile_indices_for_range(
            selected_level,
            request.visible_start,
            request.visible_end,
        )?;

        let mut hit_keys = Vec::new();
        let mut missing_keys = Vec::new();
        let mut fallback_map = BTreeMap::new();
        let mut prefetch_set = BTreeSet::new();

        let first_vis = visible_indices.first().copied().map_or(0, |t| t.0);
        let last_vis = visible_indices.last().copied().map_or(0, |t| t.0);

        for channel in &request.channels {
            self.pyramid.validate_channel(*channel)?;
            for idx in &visible_indices {
                let key = TileKey::new(request.source_id, *channel, selected_level, *idx);
                if self.get_tile(&key).is_some() {
                    hit_keys.push(key);
                } else {
                    missing_keys.push(key);
                    if let Some(fb) = self.find_coarse_fallback(key, request.max_fallback_levels) {
                        self.fallback_hits = self.fallback_hits.saturating_add(1);
                        fallback_map.insert(key, fb);
                    }
                }
            }

            for step in 1..=request.prefetch_margin_tiles {
                if first_vis >= step {
                    let left_key = TileKey::new(
                        request.source_id,
                        *channel,
                        selected_level,
                        TileIndex(first_vis - step),
                    );
                    if !self.entries.contains_key(&left_key) {
                        prefetch_set.insert(left_key);
                    }
                }
                let right_idx = last_vis.saturating_add(step);
                let right_key = TileKey::new(
                    request.source_id,
                    *channel,
                    selected_level,
                    TileIndex(right_idx),
                );
                if !self.entries.contains_key(&right_key) {
                    prefetch_set.insert(right_key);
                }
            }
        }

        Ok(ViewportResolution {
            selected_level,
            hit_keys,
            missing_keys,
            fallback_map,
            prefetch_keys: prefetch_set.into_iter().collect(),
        })
    }

    pub fn invalidate_source(
        &mut self,
        source_id: WaveformSourceId,
        before_revision: Option<u64>,
    ) -> usize {
        let to_remove: Vec<TileKey> = self
            .entries
            .iter()
            .filter(|(k, entry)| {
                if k.source_id != source_id {
                    return false;
                }
                match before_revision {
                    Some(rev) => entry.tile.source_revision < rev,
                    None => true,
                }
            })
            .map(|(k, _)| *k)
            .collect();
        self.remove_keys(&to_remove)
    }

    pub fn invalidate_range(
        &mut self,
        source_id: WaveformSourceId,
        channel: Option<ChannelIndex>,
        start_sample: u64,
        end_sample: u64,
    ) -> usize {
        if start_sample >= end_sample {
            return 0;
        }
        let to_remove: Vec<TileKey> = self
            .entries
            .iter()
            .filter(|(k, entry)| {
                if k.source_id != source_id {
                    return false;
                }
                if let Some(ch) = channel
                    && k.channel != ch
                {
                    return false;
                }
                entry.tile.overlaps_sample_range(start_sample, end_sample)
            })
            .map(|(k, _)| *k)
            .collect();
        self.remove_keys(&to_remove)
    }

    pub fn evict_to_low_watermark(&mut self) -> EvictionReport {
        let low_bytes = self.config.low_watermark_bytes();
        let high_bytes = self.config.high_watermark_bytes();
        if self.current_bytes <= high_bytes {
            return EvictionReport {
                evicted_keys: Vec::new(),
                evicted_bytes: 0,
                remaining_bytes: self.current_bytes,
                remaining_tiles: self.entries.len(),
                pinned_skipped: 0,
            };
        }
        let mut candidates = self.ranked_eviction_candidates(None);
        let pinned_skipped = self.entries.values().filter(|e| e.pin_count > 0).count();
        candidates.truncate(self.config.max_evictions_per_cycle);

        let mut evicted_keys = Vec::new();
        let mut evicted_bytes = 0usize;
        for key in candidates {
            if self.current_bytes <= low_bytes {
                break;
            }
            if let Some(entry) = self.entries.remove(&key) {
                self.current_bytes = self.current_bytes.saturating_sub(entry.bytes);
                evicted_bytes = evicted_bytes.saturating_add(entry.bytes);
                self.evictions = self.evictions.saturating_add(1);
                evicted_keys.push(key);
            }
        }
        EvictionReport {
            evicted_keys,
            evicted_bytes,
            remaining_bytes: self.current_bytes,
            remaining_tiles: self.entries.len(),
            pinned_skipped,
        }
    }

    pub fn evict_expired(&mut self, max_idle_ticks: u64) -> EvictionReport {
        let pinned_skipped = self.entries.values().filter(|e| e.pin_count > 0).count();
        let expired: Vec<TileKey> = self
            .entries
            .iter()
            .filter(|(_, e)| {
                e.pin_count == 0 && self.tick.saturating_sub(e.last_access_tick) > max_idle_ticks
            })
            .map(|(k, _)| *k)
            .take(self.config.max_evictions_per_cycle)
            .collect();

        let mut evicted_keys = Vec::new();
        let mut evicted_bytes = 0usize;
        for key in expired {
            if let Some(entry) = self.entries.remove(&key) {
                self.current_bytes = self.current_bytes.saturating_sub(entry.bytes);
                evicted_bytes = evicted_bytes.saturating_add(entry.bytes);
                self.evictions = self.evictions.saturating_add(1);
                evicted_keys.push(key);
            }
        }
        EvictionReport {
            evicted_keys,
            evicted_bytes,
            remaining_bytes: self.current_bytes,
            remaining_tiles: self.entries.len(),
            pinned_skipped,
        }
    }

    pub fn stats(&self) -> CacheStats {
        let pinned_tiles = self.entries.values().filter(|e| e.pin_count > 0).count();
        let total_lookups = self.hits.saturating_add(self.misses);
        let hit_rate_bps = if total_lookups == 0 {
            0
        } else {
            ((self.hits as u128) * (MAX_BPS as u128) / (total_lookups as u128)) as u32
        };
        CacheStats {
            current_bytes: self.current_bytes,
            current_tiles: self.entries.len(),
            pinned_tiles,
            hits: self.hits,
            misses: self.misses,
            fallback_hits: self.fallback_hits,
            evictions: self.evictions,
            invalidations: self.invalidations,
            hit_rate_bps,
        }
    }

    pub fn audit(&self) -> CacheAuditReport {
        let mut sum_bytes = 0usize;
        let mut pinned_tiles = 0usize;
        let mut checksum_failures = Vec::new();
        let mut hasher = Fnv1a64::new();

        for (key, entry) in &self.entries {
            sum_bytes = sum_bytes.saturating_add(entry.bytes);
            if entry.pin_count > 0 {
                pinned_tiles = pinned_tiles.saturating_add(1);
            }
            if !entry.tile.verify_checksum() {
                checksum_failures.push(*key);
            }
            hasher.write_u64(key.source_id.0);
            hasher.write_u16(key.channel.0);
            hasher.write_u8(key.level.0);
            hasher.write_u64(key.tile_index.0);
            hasher.write_u64(entry.tile.checksum);
            hasher.write_u32(entry.pin_count);
        }

        let accounting_ok = sum_bytes == self.current_bytes
            && self.current_bytes <= self.config.max_bytes
            && self.entries.len() <= self.config.max_tiles;

        CacheAuditReport {
            accounting_ok,
            checksum_failures,
            current_bytes: self.current_bytes,
            current_tiles: self.entries.len(),
            pinned_tiles,
            state_digest: hasher.finish(),
        }
    }

    fn find_coarse_fallback(&self, key: TileKey, max_fallback_levels: u8) -> Option<TileKey> {
        let mut current = key;
        for _ in 0..max_fallback_levels {
            let parent = self.pyramid.parent_key(current).ok()??;
            if self.entries.contains_key(&parent) {
                return Some(parent);
            }
            current = parent;
        }
        None
    }

    fn remove_keys(&mut self, keys: &[TileKey]) -> usize {
        let mut removed = 0usize;
        for key in keys {
            if let Some(entry) = self.entries.remove(key) {
                self.current_bytes = self.current_bytes.saturating_sub(entry.bytes);
                self.invalidations = self.invalidations.saturating_add(1);
                removed = removed.saturating_add(1);
            }
        }
        removed
    }

    fn evict_for_space(
        &mut self,
        byte_need: usize,
        tile_need: usize,
        exclude: Option<TileKey>,
    ) -> Result<(Vec<TileKey>, usize), PeakCacheError> {
        let candidates = self.ranked_eviction_candidates(exclude);
        let mut evicted_keys = Vec::new();
        let mut freed_bytes = 0usize;
        let mut freed_tiles = 0usize;

        for key in candidates {
            if freed_bytes >= byte_need && freed_tiles >= tile_need {
                break;
            }
            if let Some(entry) = self.entries.remove(&key) {
                self.current_bytes = self.current_bytes.saturating_sub(entry.bytes);
                freed_bytes = freed_bytes.saturating_add(entry.bytes);
                freed_tiles = freed_tiles.saturating_add(1);
                self.evictions = self.evictions.saturating_add(1);
                evicted_keys.push(key);
            }
        }

        if freed_bytes < byte_need || freed_tiles < tile_need {
            return Err(PeakCacheError::CacheSaturatedByPinned {
                required_bytes: byte_need.saturating_sub(freed_bytes),
                max_bytes: self.config.max_bytes,
            });
        }
        Ok((evicted_keys, freed_bytes))
    }

    fn ranked_eviction_candidates(&self, exclude: Option<TileKey>) -> Vec<TileKey> {
        let mut scored: Vec<(u64, u64, TileKey)> = self
            .entries
            .iter()
            .filter(|(k, e)| e.pin_count == 0 && Some(**k) != exclude)
            .map(|(k, e)| {
                let score = match self.config.eviction_policy {
                    EvictionPolicy::Lru => e.last_access_tick,
                    EvictionPolicy::LruWithMipPriority => {
                        let threshold = self
                            .pyramid
                            .max_level
                            .saturating_sub(self.config.coarse_level_bonus_levels);
                        let bonus = if k.level.0 >= threshold {
                            self.config.coarse_level_score_bonus
                        } else {
                            0
                        };
                        e.last_access_tick.saturating_add(bonus)
                    }
                    EvictionPolicy::WeightedScore => {
                        let level_weight = (k.level.0 as u64).saturating_mul(4);
                        let freq_weight = e.access_count.min(32).saturating_mul(2);
                        e.last_access_tick
                            .saturating_add(level_weight)
                            .saturating_add(freq_weight)
                    }
                };
                (score, e.last_access_tick, *k)
            })
            .collect();
        scored.sort();
        scored.into_iter().map(|(_, _, k)| k).collect()
    }
}

struct Fnv1a64(u64);

impl Fnv1a64 {
    fn new() -> Self {
        Self(FNV_OFFSET_BASIS)
    }

    fn write_u8(&mut self, value: u8) {
        self.0 ^= value as u64;
        self.0 = self.0.wrapping_mul(FNV_PRIME);
    }

    fn write_u16(&mut self, value: u16) {
        for b in value.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_u32(&mut self, value: u32) {
        for b in value.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_u64(&mut self, value: u64) {
        for b in value.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn finish(self) -> u64 {
        self.0
    }
}

fn compute_tile_checksum(
    key: TileKey,
    samples_per_bin: u64,
    start_sample: u64,
    sample_count: u64,
    source_revision: u64,
    bins: &[PeakBin],
) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_u64(key.source_id.0);
    hasher.write_u16(key.channel.0);
    hasher.write_u8(key.level.0);
    hasher.write_u64(key.tile_index.0);
    hasher.write_u64(samples_per_bin);
    hasher.write_u64(start_sample);
    hasher.write_u64(sample_count);
    hasher.write_u64(source_revision);
    hasher.write_u64(bins.len() as u64);
    for bin in bins {
        hasher.write_u32(bin.min.to_bits());
        hasher.write_u32(bin.max.to_bits());
        hasher.write_u64(bin.sum_sq.to_bits());
        hasher.write_u64(bin.sample_count);
    }
    hasher.finish()
}

#[cfg(test)]
mod tests;
