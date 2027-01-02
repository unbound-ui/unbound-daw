use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MANIFEST_HEADER: &str = "WAVEFORM_MIPMAP_LOD_MANIFEST_V1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaveformLodError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidChannelCount {
        value: u16,
    },
    InvalidFrameCount {
        value: u64,
    },
    InvalidBaseSamplesPerBin {
        value: u64,
    },
    InvalidDownsampleFactor {
        value: u64,
    },
    InvalidBinsPerTile {
        value: usize,
    },
    InvalidMaxLevel {
        value: u8,
    },
    InvalidLodLevel {
        level: u8,
        max_level: u8,
    },
    InvalidSampleRange {
        start: u64,
        end: u64,
    },
    InvalidSamplesPerPixel {
        detail: String,
    },
    InvalidHysteresisRatio {
        detail: String,
    },
    InvalidBiasFactor {
        detail: String,
    },
    InvalidMemoryBudget {
        detail: String,
    },
    InvalidWatermarkOrder {
        soft: usize,
        hard: usize,
    },
    DuplicateAsset {
        asset_id: u64,
    },
    UnknownAsset {
        asset_id: u64,
    },
    ChannelOutOfRange {
        asset_id: u64,
        channel: u16,
        count: u16,
    },
    NonFiniteSample {
        frame_index: usize,
    },
    EmptyTileBins,
    TileBinCountMismatch {
        expected: usize,
        actual: usize,
    },
    TileExceedsHardBudget {
        tile_bytes: usize,
        hard_bytes: usize,
    },
    PinnedQuotaExceeded {
        requested: usize,
        quota: usize,
    },
    TileNotFound {
        asset_id: u64,
        channel: u16,
        level: u8,
        tile_index: u64,
    },
    TileNotPinned {
        asset_id: u64,
        channel: u16,
        level: u8,
        tile_index: u64,
    },
    ManifestFormatInvalid {
        line: usize,
        detail: String,
    },
    ManifestChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    NumericOverflow {
        context: String,
    },
}

impl fmt::Display for WaveformLodError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => write!(f, "采样率非法：{value}"),
            Self::InvalidChannelCount { value } => write!(f, "声道数非法：{value}"),
            Self::InvalidFrameCount { value } => write!(f, "采样帧总数非法：{value}"),
            Self::InvalidBaseSamplesPerBin { value } => {
                write!(f, "基础采样桶步长非法：{value}")
            }
            Self::InvalidDownsampleFactor { value } => {
                write!(f, "金字塔降采样倍率非法（必须大于等于 2）：{value}")
            }
            Self::InvalidBinsPerTile { value } => write!(f, "单瓦片桶数量非法：{value}"),
            Self::InvalidMaxLevel { value } => write!(f, "金字塔最大层级非法：{value}"),
            Self::InvalidLodLevel { level, max_level } => {
                write!(f, "LOD 层级越界：当前 {level}，最大允许 {max_level}")
            }
            Self::InvalidSampleRange { start, end } => {
                write!(f, "采样区间非法：起始 {start} 大于或等于结束 {end}")
            }
            Self::InvalidSamplesPerPixel { detail } => {
                write!(f, "每像素采样数非法：{detail}")
            }
            Self::InvalidHysteresisRatio { detail } => {
                write!(f, "LOD 迟滞比例非法：{detail}")
            }
            Self::InvalidBiasFactor { detail } => {
                write!(f, "LOD 偏置系数非法：{detail}")
            }
            Self::InvalidMemoryBudget { detail } => write!(f, "内存预算配置非法：{detail}"),
            Self::InvalidWatermarkOrder { soft, hard } => {
                write!(
                    f,
                    "水位线顺序非法：软水位 {soft} 字节高于硬水位 {hard} 字节"
                )
            }
            Self::DuplicateAsset { asset_id } => {
                write!(f, "波形资产标识重复：{asset_id}")
            }
            Self::UnknownAsset { asset_id } => {
                write!(f, "未找到波形资产标识：{asset_id}")
            }
            Self::ChannelOutOfRange {
                asset_id,
                channel,
                count,
            } => write!(
                f,
                "资产 {asset_id} 的声道索引 {channel} 越界，总声道数为 {count}"
            ),
            Self::NonFiniteSample { frame_index } => {
                write!(f, "采样数据包含非有限值，位置索引：{frame_index}")
            }
            Self::EmptyTileBins => write!(f, "瓦片峰值桶数组不能为空"),
            Self::TileBinCountMismatch { expected, actual } => {
                write!(f, "瓦片峰值桶数量不匹配：预期 {expected}，实际 {actual}")
            }
            Self::TileExceedsHardBudget {
                tile_bytes,
                hard_bytes,
            } => write!(
                f,
                "单个瓦片体积 {tile_bytes} 字节超过缓存硬水位 {hard_bytes} 字节"
            ),
            Self::PinnedQuotaExceeded { requested, quota } => {
                write!(
                    f,
                    "固定瓦片请求体积 {requested} 字节超出固定配额 {quota} 字节"
                )
            }
            Self::TileNotFound {
                asset_id,
                channel,
                level,
                tile_index,
            } => write!(
                f,
                "缓存中不存在瓦片：资产 {asset_id} 声道 {channel} 层级 {level} 序号 {tile_index}"
            ),
            Self::TileNotPinned {
                asset_id,
                channel,
                level,
                tile_index,
            } => write!(
                f,
                "瓦片当前未被固定，无法解除固定：资产 {asset_id} 声道 {channel} 层级 {level} 序号 {tile_index}"
            ),
            Self::ManifestFormatInvalid { line, detail } => {
                write!(f, "缓存清单第 {line} 行格式错误：{detail}")
            }
            Self::ManifestChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "缓存清单校验和不匹配：预期 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::NumericOverflow { context } => write!(f, "数值计算溢出：{context}"),
        }
    }
}

impl std::error::Error for WaveformLodError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelIndex(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LodLevel(pub u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileIndex(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileKey {
    pub asset_id: AssetId,
    pub channel: ChannelIndex,
    pub level: LodLevel,
    pub tile_index: TileIndex,
}

impl TileKey {
    pub fn new(asset_id: u64, channel: u16, level: u8, tile_index: u64) -> Self {
        Self {
            asset_id: AssetId(asset_id),
            channel: ChannelIndex(channel),
            level: LodLevel(level),
            tile_index: TileIndex(tile_index),
        }
    }

    pub fn parent_key(self, downsample_factor: u64, max_level: u8) -> Option<Self> {
        if self.level.0 >= max_level || downsample_factor < 2 {
            return None;
        }
        Some(Self {
            asset_id: self.asset_id,
            channel: self.channel,
            level: LodLevel(self.level.0 + 1),
            tile_index: TileIndex(self.tile_index.0 / downsample_factor),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRange {
    pub start_frame: u64,
    pub end_frame: u64,
}

impl SampleRange {
    pub fn new(start_frame: u64, end_frame: u64) -> Result<Self, WaveformLodError> {
        if start_frame >= end_frame {
            return Err(WaveformLodError::InvalidSampleRange {
                start: start_frame,
                end: end_frame,
            });
        }
        Ok(Self {
            start_frame,
            end_frame,
        })
    }

    pub fn len(self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn is_empty(self) -> bool {
        self.start_frame >= self.end_frame
    }

    pub fn contains_frame(self, frame: u64) -> bool {
        frame >= self.start_frame && frame < self.end_frame
    }

    pub fn intersects(self, other: Self) -> bool {
        self.start_frame < other.end_frame && other.start_frame < self.end_frame
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let start = self.start_frame.max(other.start_frame);
        let end = self.end_frame.min(other.end_frame);
        if start < end {
            Some(Self {
                start_frame: start,
                end_frame: end,
            })
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakBin {
    pub min_peak: f32,
    pub max_peak: f32,
    pub rms_sq_sum: f64,
    pub sample_count: u32,
}

impl PeakBin {
    pub fn empty() -> Self {
        Self {
            min_peak: 0.0,
            max_peak: 0.0,
            rms_sq_sum: 0.0,
            sample_count: 0,
        }
    }

    pub fn from_samples(samples: &[f32], start_offset: usize) -> Result<Self, WaveformLodError> {
        if samples.is_empty() {
            return Ok(Self::empty());
        }
        let mut min_val = f32::INFINITY;
        let mut max_val = f32::NEG_INFINITY;
        let mut sq_sum = 0.0_f64;
        let mut count = 0_u32;
        for (idx, sample) in samples.iter().copied().enumerate() {
            if !sample.is_finite() {
                return Err(WaveformLodError::NonFiniteSample {
                    frame_index: start_offset.saturating_add(idx),
                });
            }
            if sample < min_val {
                min_val = sample;
            }
            if sample > max_val {
                max_val = sample;
            }
            let widened = f64::from(sample);
            sq_sum += widened * widened;
            count = count.saturating_add(1);
        }
        Ok(Self {
            min_peak: min_val,
            max_peak: max_val,
            rms_sq_sum: sq_sum,
            sample_count: count,
        })
    }

    pub fn is_valid(self) -> bool {
        self.min_peak.is_finite()
            && self.max_peak.is_finite()
            && self.rms_sq_sum.is_finite()
            && self.rms_sq_sum >= 0.0
            && (self.sample_count == 0 || self.min_peak <= self.max_peak)
    }

    pub fn merge_slice(bins: &[Self]) -> Self {
        let mut min_val = f32::INFINITY;
        let mut max_val = f32::NEG_INFINITY;
        let mut sq_sum = 0.0_f64;
        let mut count = 0_u32;
        for bin in bins {
            if bin.sample_count == 0 {
                continue;
            }
            if bin.min_peak < min_val {
                min_val = bin.min_peak;
            }
            if bin.max_peak > max_val {
                max_val = bin.max_peak;
            }
            sq_sum += bin.rms_sq_sum;
            count = count.saturating_add(bin.sample_count);
        }
        if count == 0 {
            Self::empty()
        } else {
            Self {
                min_peak: min_val,
                max_peak: max_val,
                rms_sq_sum: sq_sum,
                sample_count: count,
            }
        }
    }

    pub fn rms(self) -> f64 {
        if self.sample_count == 0 || !self.rms_sq_sum.is_finite() || self.rms_sq_sum <= 0.0 {
            0.0
        } else {
            (self.rms_sq_sum / f64::from(self.sample_count)).sqrt()
        }
    }

    pub fn abs_peak(self) -> f32 {
        if self.sample_count == 0 {
            0.0
        } else {
            self.min_peak.abs().max(self.max_peak.abs())
        }
    }

    pub fn has_clipping(self, threshold: f32) -> bool {
        self.abs_peak() >= threshold
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TilePayload {
    pub key: TileKey,
    pub start_frame: u64,
    pub samples_per_bin: u64,
    pub bins: Vec<PeakBin>,
    pub revision: u64,
    pub estimated_bytes: usize,
}

impl TilePayload {
    pub fn new(
        key: TileKey,
        start_frame: u64,
        samples_per_bin: u64,
        bins: Vec<PeakBin>,
        revision: u64,
        spec: &PyramidSpec,
    ) -> Result<Self, WaveformLodError> {
        if bins.is_empty() {
            return Err(WaveformLodError::EmptyTileBins);
        }
        if bins.len() > spec.bins_per_tile {
            return Err(WaveformLodError::TileBinCountMismatch {
                expected: spec.bins_per_tile,
                actual: bins.len(),
            });
        }
        let estimated_bytes = spec.estimate_tile_bytes(bins.len())?;
        Ok(Self {
            key,
            start_frame,
            samples_per_bin,
            bins,
            revision,
            estimated_bytes,
        })
    }

    pub fn end_frame(&self) -> u64 {
        let span = self.samples_per_bin.saturating_mul(self.bins.len() as u64);
        self.start_frame.saturating_add(span)
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_update_u64(hash, self.key.asset_id.0);
        hash = fnv_update_u16(hash, self.key.channel.0);
        hash = fnv_update_u8(hash, self.key.level.0);
        hash = fnv_update_u64(hash, self.key.tile_index.0);
        hash = fnv_update_u64(hash, self.start_frame);
        hash = fnv_update_u64(hash, self.samples_per_bin);
        hash = fnv_update_u64(hash, self.revision);
        for bin in &self.bins {
            hash = fnv_update_u32(hash, bin.min_peak.to_bits());
            hash = fnv_update_u32(hash, bin.max_peak.to_bits());
            hash = fnv_update_u64(hash, bin.rms_sq_sum.to_bits());
            hash = fnv_update_u32(hash, bin.sample_count);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PyramidSpec {
    pub base_samples_per_bin: u64,
    pub downsample_factor: u64,
    pub bins_per_tile: usize,
    pub max_level: u8,
    pub bytes_per_bin: usize,
    pub tile_header_bytes: usize,
}

impl PyramidSpec {
    pub fn default_daw_spec() -> Self {
        Self {
            base_samples_per_bin: 64,
            downsample_factor: 2,
            bins_per_tile: 256,
            max_level: 12,
            bytes_per_bin: 24,
            tile_header_bytes: 128,
        }
    }

    pub fn validate(&self) -> Result<(), WaveformLodError> {
        if self.base_samples_per_bin == 0 {
            return Err(WaveformLodError::InvalidBaseSamplesPerBin { value: 0 });
        }
        if self.downsample_factor < 2 {
            return Err(WaveformLodError::InvalidDownsampleFactor {
                value: self.downsample_factor,
            });
        }
        if self.bins_per_tile == 0 {
            return Err(WaveformLodError::InvalidBinsPerTile { value: 0 });
        }
        if self.max_level == 0 || self.max_level > 20 {
            return Err(WaveformLodError::InvalidMaxLevel {
                value: self.max_level,
            });
        }
        if self.bytes_per_bin == 0 {
            return Err(WaveformLodError::InvalidMemoryBudget {
                detail: String::from("单桶字节数必须大于 0"),
            });
        }
        Ok(())
    }

    pub fn samples_per_bin(&self, level: LodLevel) -> Result<u64, WaveformLodError> {
        if level.0 > self.max_level {
            return Err(WaveformLodError::InvalidLodLevel {
                level: level.0,
                max_level: self.max_level,
            });
        }
        let mut value = self.base_samples_per_bin;
        for _ in 0..level.0 {
            value = value.checked_mul(self.downsample_factor).ok_or_else(|| {
                WaveformLodError::NumericOverflow {
                    context: String::from("计算金字塔层级每桶采样数"),
                }
            })?;
        }
        Ok(value)
    }

    pub fn frames_per_tile(&self, level: LodLevel) -> Result<u64, WaveformLodError> {
        let spb = self.samples_per_bin(level)?;
        spb.checked_mul(self.bins_per_tile as u64).ok_or_else(|| {
            WaveformLodError::NumericOverflow {
                context: String::from("计算单瓦片覆盖采样帧数"),
            }
        })
    }

    pub fn tile_frame_range(
        &self,
        level: LodLevel,
        tile_index: TileIndex,
    ) -> Result<SampleRange, WaveformLodError> {
        let frames = self.frames_per_tile(level)?;
        let start =
            tile_index
                .0
                .checked_mul(frames)
                .ok_or_else(|| WaveformLodError::NumericOverflow {
                    context: String::from("计算瓦片起始采样帧"),
                })?;
        let end = start
            .checked_add(frames)
            .ok_or_else(|| WaveformLodError::NumericOverflow {
                context: String::from("计算瓦片结束采样帧"),
            })?;
        SampleRange::new(start, end)
    }

    pub fn tile_count_for_frames(
        &self,
        total_frames: u64,
        level: LodLevel,
    ) -> Result<u64, WaveformLodError> {
        if total_frames == 0 {
            return Ok(0);
        }
        let frames = self.frames_per_tile(level)?;
        Ok(total_frames.div_ceil(frames))
    }

    pub fn estimate_tile_bytes(&self, bin_count: usize) -> Result<usize, WaveformLodError> {
        let body = bin_count.checked_mul(self.bytes_per_bin).ok_or_else(|| {
            WaveformLodError::NumericOverflow {
                context: String::from("计算瓦片桶数据字节大小"),
            }
        })?;
        self.tile_header_bytes
            .checked_add(body)
            .ok_or_else(|| WaveformLodError::NumericOverflow {
                context: String::from("计算瓦片总字节大小"),
            })
    }

    pub fn total_pyramid_bytes(
        &self,
        total_frames: u64,
        channels: u16,
    ) -> Result<usize, WaveformLodError> {
        let mut total = 0_usize;
        for lv in 0..=self.max_level {
            let level = LodLevel(lv);
            let spb = self.samples_per_bin(level)?;
            let total_bins = total_frames.div_ceil(spb);
            let tile_count = self.tile_count_for_frames(total_frames, level)?;
            if tile_count == 0 {
                continue;
            }
            let full_tiles = tile_count.saturating_sub(1);
            let bins_in_full = full_tiles
                .checked_mul(self.bins_per_tile as u64)
                .ok_or_else(|| WaveformLodError::NumericOverflow {
                    context: String::from("累计完整瓦片桶数"),
                })?;
            let tail_bins = total_bins.saturating_sub(bins_in_full) as usize;
            let full_bytes = self.estimate_tile_bytes(self.bins_per_tile)?;
            let tail_bytes = self.estimate_tile_bytes(tail_bins)?;
            let level_bytes = (full_tiles as usize)
                .checked_mul(full_bytes)
                .and_then(|v| v.checked_add(tail_bytes))
                .and_then(|v| v.checked_mul(usize::from(channels)))
                .ok_or_else(|| WaveformLodError::NumericOverflow {
                    context: String::from("累计金字塔层级字节数"),
                })?;
            total = total.checked_add(level_bytes).ok_or_else(|| {
                WaveformLodError::NumericOverflow {
                    context: String::from("累计金字塔总字节数"),
                }
            })?;
        }
        Ok(total)
    }

    pub fn select_lod_level(
        &self,
        samples_per_pixel: f64,
        bias_factor: f64,
    ) -> Result<LodLevel, WaveformLodError> {
        if !samples_per_pixel.is_finite() || samples_per_pixel <= 0.0 {
            return Err(WaveformLodError::InvalidSamplesPerPixel {
                detail: format!("{samples_per_pixel}"),
            });
        }
        if !bias_factor.is_finite() || bias_factor <= 0.0 {
            return Err(WaveformLodError::InvalidBiasFactor {
                detail: format!("{bias_factor}"),
            });
        }
        let target = samples_per_pixel * bias_factor;
        let mut chosen = LodLevel(0);
        for lv in 0..=self.max_level {
            let level = LodLevel(lv);
            let spb = self.samples_per_bin(level)? as f64;
            if spb <= target {
                chosen = level;
            } else {
                break;
            }
        }
        Ok(chosen)
    }

    pub fn select_lod_with_hysteresis(
        &self,
        current_level: Option<LodLevel>,
        samples_per_pixel: f64,
        bias_factor: f64,
        hysteresis_ratio: f64,
    ) -> Result<LodLevel, WaveformLodError> {
        if !hysteresis_ratio.is_finite() || !(1.0..=2.0).contains(&hysteresis_ratio) {
            return Err(WaveformLodError::InvalidHysteresisRatio {
                detail: format!("{hysteresis_ratio}"),
            });
        }
        let ideal = self.select_lod_level(samples_per_pixel, bias_factor)?;
        let Some(cur) = current_level else {
            return Ok(ideal);
        };
        if cur.0 > self.max_level {
            return Ok(ideal);
        }
        if ideal == cur {
            return Ok(cur);
        }
        let target = samples_per_pixel * bias_factor;
        let cur_spb = self.samples_per_bin(cur)? as f64;
        if ideal.0 > cur.0 {
            let next_spb = self.samples_per_bin(LodLevel(cur.0 + 1))? as f64;
            if target >= next_spb * hysteresis_ratio {
                Ok(ideal)
            } else {
                Ok(cur)
            }
        } else if target <= cur_spb / hysteresis_ratio {
            Ok(ideal)
        } else {
            Ok(cur)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaveformAssetMeta {
    pub asset_id: AssetId,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub total_frames: u64,
    pub revision: u64,
}

impl WaveformAssetMeta {
    pub fn new(
        asset_id: u64,
        sample_rate_hz: u32,
        channels: u16,
        total_frames: u64,
        revision: u64,
    ) -> Result<Self, WaveformLodError> {
        if sample_rate_hz == 0 {
            return Err(WaveformLodError::InvalidSampleRate { value: 0 });
        }
        if channels == 0 {
            return Err(WaveformLodError::InvalidChannelCount { value: 0 });
        }
        if total_frames == 0 {
            return Err(WaveformLodError::InvalidFrameCount { value: 0 });
        }
        Ok(Self {
            asset_id: AssetId(asset_id),
            sample_rate_hz,
            channels,
            total_frames,
            revision,
        })
    }
}

pub struct PyramidBuilder;

impl PyramidBuilder {
    pub fn build_base_tile(
        spec: &PyramidSpec,
        asset: &WaveformAssetMeta,
        channel: ChannelIndex,
        tile_index: TileIndex,
        pcm_samples: &[f32],
    ) -> Result<TilePayload, WaveformLodError> {
        spec.validate()?;
        if channel.0 >= asset.channels {
            return Err(WaveformLodError::ChannelOutOfRange {
                asset_id: asset.asset_id.0,
                channel: channel.0,
                count: asset.channels,
            });
        }
        let spb = spec.samples_per_bin(LodLevel(0))? as usize;
        let range = spec.tile_frame_range(LodLevel(0), tile_index)?;
        let mut bins = Vec::new();
        let mut cursor = 0_usize;
        while cursor < pcm_samples.len() && bins.len() < spec.bins_per_tile {
            let end = cursor.saturating_add(spb).min(pcm_samples.len());
            let bin = PeakBin::from_samples(&pcm_samples[cursor..end], cursor)?;
            bins.push(bin);
            cursor = end;
        }
        let key = TileKey {
            asset_id: asset.asset_id,
            channel,
            level: LodLevel(0),
            tile_index,
        };
        TilePayload::new(
            key,
            range.start_frame,
            spb as u64,
            bins,
            asset.revision,
            spec,
        )
    }

    pub fn build_parent_tile(
        spec: &PyramidSpec,
        asset: &WaveformAssetMeta,
        channel: ChannelIndex,
        parent_level: LodLevel,
        parent_tile_index: TileIndex,
        children: &[&TilePayload],
    ) -> Result<TilePayload, WaveformLodError> {
        spec.validate()?;
        if parent_level.0 == 0 || parent_level.0 > spec.max_level {
            return Err(WaveformLodError::InvalidLodLevel {
                level: parent_level.0,
                max_level: spec.max_level,
            });
        }
        if children.is_empty() {
            return Err(WaveformLodError::EmptyTileBins);
        }
        let factor = spec.downsample_factor as usize;
        let spb = spec.samples_per_bin(parent_level)?;
        let range = spec.tile_frame_range(parent_level, parent_tile_index)?;
        let mut source_bins = Vec::new();
        for child in children {
            source_bins.extend_from_slice(&child.bins);
        }
        let mut merged = Vec::new();
        let mut idx = 0_usize;
        while idx < source_bins.len() && merged.len() < spec.bins_per_tile {
            let end = idx.saturating_add(factor).min(source_bins.len());
            merged.push(PeakBin::merge_slice(&source_bins[idx..end]));
            idx = end;
        }
        let key = TileKey {
            asset_id: asset.asset_id,
            channel,
            level: parent_level,
            tile_index: parent_tile_index,
        };
        TilePayload::new(key, range.start_frame, spb, merged, asset.revision, spec)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TilePriority {
    VisiblePlayhead,
    VisibleCore,
    VisibleEdge,
    PrefetchForward,
    PrefetchBackward,
    FallbackParent,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewportQuery {
    pub asset_id: AssetId,
    pub channel: ChannelIndex,
    pub visible_range: SampleRange,
    pub samples_per_pixel: f64,
    pub overscan_tiles: u64,
    pub playhead_frame: Option<u64>,
    pub current_lod: Option<LodLevel>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewportBudget {
    pub max_visible_tiles: usize,
    pub max_prefetch_tiles: usize,
    pub max_request_bytes: usize,
    pub soft_watermark_bytes: usize,
    pub hard_watermark_bytes: usize,
    pub pinned_quota_bytes: usize,
    pub bias_factor: f64,
    pub hysteresis_ratio: f64,
}

impl ViewportBudget {
    pub fn default_daw_budget() -> Self {
        Self {
            max_visible_tiles: 64,
            max_prefetch_tiles: 32,
            max_request_bytes: 512 * 1024,
            soft_watermark_bytes: 4 * 1024 * 1024,
            hard_watermark_bytes: 6 * 1024 * 1024,
            pinned_quota_bytes: 1024 * 1024,
            bias_factor: 1.0,
            hysteresis_ratio: 1.25,
        }
    }

    pub fn validate(&self) -> Result<(), WaveformLodError> {
        if self.max_visible_tiles == 0 {
            return Err(WaveformLodError::InvalidMemoryBudget {
                detail: String::from("最大可见瓦片数必须大于 0"),
            });
        }
        if self.hard_watermark_bytes == 0 {
            return Err(WaveformLodError::InvalidMemoryBudget {
                detail: String::from("硬水位预算必须大于 0"),
            });
        }
        if self.soft_watermark_bytes > self.hard_watermark_bytes {
            return Err(WaveformLodError::InvalidWatermarkOrder {
                soft: self.soft_watermark_bytes,
                hard: self.hard_watermark_bytes,
            });
        }
        if self.pinned_quota_bytes > self.hard_watermark_bytes {
            return Err(WaveformLodError::InvalidMemoryBudget {
                detail: String::from("固定瓦片配额不能超过硬水位预算"),
            });
        }
        if !self.bias_factor.is_finite() || self.bias_factor <= 0.0 {
            return Err(WaveformLodError::InvalidBiasFactor {
                detail: format!("{}", self.bias_factor),
            });
        }
        if !self.hysteresis_ratio.is_finite() || !(1.0..=2.0).contains(&self.hysteresis_ratio) {
            return Err(WaveformLodError::InvalidHysteresisRatio {
                detail: format!("{}", self.hysteresis_ratio),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TilePlanItem {
    pub key: TileKey,
    pub priority: TilePriority,
    pub estimated_bytes: usize,
    pub is_resident: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewportTilePlan {
    pub selected_lod: LodLevel,
    pub items: Vec<TilePlanItem>,
    pub visible_count: usize,
    pub prefetch_count: usize,
    pub fallback_keys: Vec<TileKey>,
    pub total_estimated_bytes: usize,
    pub truncated_visible: usize,
    pub truncated_prefetch: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvictionPolicy {
    StrictLru,
    LruProtectVisible,
    CostWeightedLru { level_weight_bps: u32 },
    AgeAndLevelBalanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvictionReason {
    HardWatermarkExceeded,
    SoftWatermarkTrim,
    AssetInvalidated,
    RangeInvalidated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionRecord {
    pub key: TileKey,
    pub freed_bytes: usize,
    pub last_access_seq: u64,
    pub reason: EvictionReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionReport {
    pub evicted: Vec<EvictionRecord>,
    pub freed_bytes: usize,
    pub remaining_bytes: usize,
    pub blocked_by_pin: usize,
    pub blocked_by_visible: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookupResultKind {
    ExactHit,
    FallbackParentHit,
    Miss,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LookupOutcome {
    pub kind: LookupResultKind,
    pub resolved_key: Option<TileKey>,
    pub levels_climbed: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheMetrics {
    pub hits: u64,
    pub misses: u64,
    pub fallback_hits: u64,
    pub evictions: u64,
    pub inserted_bytes: u64,
    pub evicted_bytes: u64,
    pub current_bytes: usize,
    pub peak_bytes: usize,
    pub pinned_bytes: usize,
}

impl CacheMetrics {
    fn new() -> Self {
        Self {
            hits: 0,
            misses: 0,
            fallback_hits: 0,
            evictions: 0,
            inserted_bytes: 0,
            evicted_bytes: 0,
            current_bytes: 0,
            peak_bytes: 0,
            pinned_bytes: 0,
        }
    }

    pub fn hit_ratio_bps(&self) -> u32 {
        let total = self.hits.saturating_add(self.misses);
        if total == 0 {
            0
        } else {
            ((self.hits.saturating_mul(10_000)) / total) as u32
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct TileCacheEntry {
    payload: TilePayload,
    last_access_seq: u64,
    hit_count: u64,
    pin_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheAuditReport {
    pub healthy: bool,
    pub entry_count: usize,
    pub lru_index_count: usize,
    pub tracked_bytes: usize,
    pub recomputed_bytes: usize,
    pub tracked_pinned_bytes: usize,
    pub recomputed_pinned_bytes: usize,
    pub findings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestSummary {
    pub entry_count: usize,
    pub total_bytes: usize,
    pub pinned_count: usize,
    pub max_access_seq: u64,
    pub checksum: u64,
}

pub struct WaveformTileCache {
    spec: PyramidSpec,
    budget: ViewportBudget,
    policy: EvictionPolicy,
    assets: BTreeMap<AssetId, WaveformAssetMeta>,
    entries: BTreeMap<TileKey, TileCacheEntry>,
    lru_order: BTreeSet<(u64, TileKey)>,
    visible_set: BTreeSet<TileKey>,
    access_clock: u64,
    metrics: CacheMetrics,
}

impl WaveformTileCache {
    pub fn new(
        spec: PyramidSpec,
        budget: ViewportBudget,
        policy: EvictionPolicy,
    ) -> Result<Self, WaveformLodError> {
        spec.validate()?;
        budget.validate()?;
        Ok(Self {
            spec,
            budget,
            policy,
            assets: BTreeMap::new(),
            entries: BTreeMap::new(),
            lru_order: BTreeSet::new(),
            visible_set: BTreeSet::new(),
            access_clock: 0,
            metrics: CacheMetrics::new(),
        })
    }

    pub fn spec(&self) -> &PyramidSpec {
        &self.spec
    }

    pub fn budget(&self) -> &ViewportBudget {
        &self.budget
    }

    pub fn policy(&self) -> EvictionPolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: EvictionPolicy) {
        self.policy = policy;
    }

    pub fn metrics(&self) -> &CacheMetrics {
        &self.metrics
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains_key(&self, key: &TileKey) -> bool {
        self.entries.contains_key(key)
    }

    pub fn register_asset(&mut self, meta: WaveformAssetMeta) -> Result<(), WaveformLodError> {
        if self.assets.contains_key(&meta.asset_id) {
            return Err(WaveformLodError::DuplicateAsset {
                asset_id: meta.asset_id.0,
            });
        }
        self.assets.insert(meta.asset_id, meta);
        Ok(())
    }

    pub fn get_asset(&self, asset_id: AssetId) -> Option<&WaveformAssetMeta> {
        self.assets.get(&asset_id)
    }

    pub fn mark_visible_set(&mut self, keys: BTreeSet<TileKey>) {
        self.visible_set = keys;
    }

    pub fn plan_viewport(
        &self,
        query: &ViewportQuery,
    ) -> Result<ViewportTilePlan, WaveformLodError> {
        let asset = self
            .assets
            .get(&query.asset_id)
            .ok_or(WaveformLodError::UnknownAsset {
                asset_id: query.asset_id.0,
            })?;
        if query.channel.0 >= asset.channels {
            return Err(WaveformLodError::ChannelOutOfRange {
                asset_id: query.asset_id.0,
                channel: query.channel.0,
                count: asset.channels,
            });
        }
        let lod = self.spec.select_lod_with_hysteresis(
            query.current_lod,
            query.samples_per_pixel,
            self.budget.bias_factor,
            self.budget.hysteresis_ratio,
        )?;
        let frames_per_tile = self.spec.frames_per_tile(lod)?;
        let max_tiles = self.spec.tile_count_for_frames(asset.total_frames, lod)?;
        if max_tiles == 0 {
            return Ok(ViewportTilePlan {
                selected_lod: lod,
                items: Vec::new(),
                visible_count: 0,
                prefetch_count: 0,
                fallback_keys: Vec::new(),
                total_estimated_bytes: 0,
                truncated_visible: 0,
                truncated_prefetch: 0,
            });
        }

        let clamped_end = query.visible_range.end_frame.min(asset.total_frames);
        let first_vis = query.visible_range.start_frame / frames_per_tile;
        let last_vis = clamped_end
            .saturating_sub(1)
            .checked_div(frames_per_tile)
            .unwrap_or(0)
            .min(max_tiles.saturating_sub(1));

        let playhead_tile = query.playhead_frame.map(|frame| frame / frames_per_tile);
        let center_tile = first_vis.saturating_add(last_vis) / 2;
        let est_full_tile_bytes = self.spec.estimate_tile_bytes(self.spec.bins_per_tile)?;

        let mut visible_candidates = Vec::new();
        for tid in first_vis..=last_vis {
            let priority = if playhead_tile == Some(tid) {
                TilePriority::VisiblePlayhead
            } else if tid == first_vis || tid == last_vis {
                TilePriority::VisibleEdge
            } else {
                TilePriority::VisibleCore
            };
            let dist = tid.abs_diff(center_tile);
            let key = TileKey {
                asset_id: query.asset_id,
                channel: query.channel,
                level: lod,
                tile_index: TileIndex(tid),
            };
            visible_candidates.push((priority, dist, key));
        }
        visible_candidates.sort_by_key(|item| (item.0, item.1, item.2));

        let mut items = Vec::new();
        let mut fallback_keys = Vec::new();
        let mut fallback_seen = BTreeSet::new();
        let mut total_bytes = 0_usize;
        let mut visible_count = 0_usize;
        let mut truncated_visible = 0_usize;

        for (priority, _, key) in visible_candidates {
            if visible_count >= self.budget.max_visible_tiles
                || total_bytes.saturating_add(est_full_tile_bytes) > self.budget.max_request_bytes
            {
                truncated_visible = truncated_visible.saturating_add(1);
                continue;
            }
            let is_resident = self.entries.contains_key(&key);
            if !is_resident {
                let mut cur = key;
                while let Some(parent) =
                    cur.parent_key(self.spec.downsample_factor, self.spec.max_level)
                {
                    if self.entries.contains_key(&parent) {
                        if fallback_seen.insert(parent) {
                            fallback_keys.push(parent);
                        }
                        break;
                    }
                    cur = parent;
                }
            }
            items.push(TilePlanItem {
                key,
                priority,
                estimated_bytes: est_full_tile_bytes,
                is_resident,
            });
            total_bytes = total_bytes.saturating_add(est_full_tile_bytes);
            visible_count = visible_count.saturating_add(1);
        }

        let mut prefetch_candidates = Vec::new();
        for step in 1..=query.overscan_tiles {
            let fwd = last_vis.saturating_add(step);
            if fwd < max_tiles {
                let key = TileKey {
                    asset_id: query.asset_id,
                    channel: query.channel,
                    level: lod,
                    tile_index: TileIndex(fwd),
                };
                prefetch_candidates.push((TilePriority::PrefetchForward, step, key));
            }
            if first_vis >= step {
                let bwd = first_vis - step;
                let key = TileKey {
                    asset_id: query.asset_id,
                    channel: query.channel,
                    level: lod,
                    tile_index: TileIndex(bwd),
                };
                prefetch_candidates.push((TilePriority::PrefetchBackward, step, key));
            }
        }
        prefetch_candidates.sort_by_key(|item| (item.0, item.1, item.2));

        let mut prefetch_count = 0_usize;
        let mut truncated_prefetch = 0_usize;
        for (priority, _, key) in prefetch_candidates {
            if prefetch_count >= self.budget.max_prefetch_tiles
                || total_bytes.saturating_add(est_full_tile_bytes) > self.budget.max_request_bytes
            {
                truncated_prefetch = truncated_prefetch.saturating_add(1);
                continue;
            }
            let is_resident = self.entries.contains_key(&key);
            items.push(TilePlanItem {
                key,
                priority,
                estimated_bytes: est_full_tile_bytes,
                is_resident,
            });
            total_bytes = total_bytes.saturating_add(est_full_tile_bytes);
            prefetch_count = prefetch_count.saturating_add(1);
        }

        Ok(ViewportTilePlan {
            selected_lod: lod,
            items,
            visible_count,
            prefetch_count,
            fallback_keys,
            total_estimated_bytes: total_bytes,
            truncated_visible,
            truncated_prefetch,
        })
    }

    pub fn insert_tile(
        &mut self,
        payload: TilePayload,
    ) -> Result<EvictionReport, WaveformLodError> {
        if !self.assets.contains_key(&payload.key.asset_id) {
            return Err(WaveformLodError::UnknownAsset {
                asset_id: payload.key.asset_id.0,
            });
        }
        if payload.estimated_bytes > self.budget.hard_watermark_bytes {
            return Err(WaveformLodError::TileExceedsHardBudget {
                tile_bytes: payload.estimated_bytes,
                hard_bytes: self.budget.hard_watermark_bytes,
            });
        }
        let key = payload.key;
        let new_bytes = payload.estimated_bytes;
        let old_pin_count = if let Some(existing) = self.entries.remove(&key) {
            self.lru_order.remove(&(existing.last_access_seq, key));
            self.metrics.current_bytes = self
                .metrics
                .current_bytes
                .saturating_sub(existing.payload.estimated_bytes);
            if existing.pin_count > 0 {
                self.metrics.pinned_bytes = self
                    .metrics
                    .pinned_bytes
                    .saturating_sub(existing.payload.estimated_bytes);
            }
            existing.pin_count
        } else {
            0
        };

        let seq = self.next_seq();
        let entry = TileCacheEntry {
            payload,
            last_access_seq: seq,
            hit_count: 1,
            pin_count: old_pin_count,
        };
        self.entries.insert(key, entry);
        self.lru_order.insert((seq, key));
        self.metrics.current_bytes = self.metrics.current_bytes.saturating_add(new_bytes);
        self.metrics.inserted_bytes = self.metrics.inserted_bytes.saturating_add(new_bytes as u64);
        if old_pin_count > 0 {
            self.metrics.pinned_bytes = self.metrics.pinned_bytes.saturating_add(new_bytes);
        }
        if self.metrics.current_bytes > self.metrics.peak_bytes {
            self.metrics.peak_bytes = self.metrics.current_bytes;
        }

        if self.metrics.current_bytes > self.budget.hard_watermark_bytes {
            Ok(self.evict_to_watermark(
                self.budget.soft_watermark_bytes,
                EvictionReason::HardWatermarkExceeded,
            ))
        } else {
            Ok(EvictionReport {
                evicted: Vec::new(),
                freed_bytes: 0,
                remaining_bytes: self.metrics.current_bytes,
                blocked_by_pin: 0,
                blocked_by_visible: 0,
            })
        }
    }

    pub fn get_tile(&mut self, key: &TileKey) -> Option<&TilePayload> {
        let new_seq = if self.entries.contains_key(key) {
            self.next_seq()
        } else {
            self.metrics.misses = self.metrics.misses.saturating_add(1);
            return None;
        };
        let entry = self.entries.get_mut(key)?;
        let old_seq = entry.last_access_seq;
        entry.last_access_seq = new_seq;
        entry.hit_count = entry.hit_count.saturating_add(1);
        self.lru_order.remove(&(old_seq, *key));
        self.lru_order.insert((new_seq, *key));
        self.metrics.hits = self.metrics.hits.saturating_add(1);
        Some(&entry.payload)
    }

    pub fn lookup_with_fallback(&mut self, key: TileKey) -> LookupOutcome {
        if self.entries.contains_key(&key) {
            let _ = self.get_tile(&key);
            return LookupOutcome {
                kind: LookupResultKind::ExactHit,
                resolved_key: Some(key),
                levels_climbed: 0,
            };
        }
        self.metrics.misses = self.metrics.misses.saturating_add(1);
        let mut cur = key;
        let mut climbed = 0_u8;
        while let Some(parent) = cur.parent_key(self.spec.downsample_factor, self.spec.max_level) {
            climbed = climbed.saturating_add(1);
            if self.entries.contains_key(&parent) {
                let seq = self.next_seq();
                if let Some(entry) = self.entries.get_mut(&parent) {
                    let old_seq = entry.last_access_seq;
                    entry.last_access_seq = seq;
                    entry.hit_count = entry.hit_count.saturating_add(1);
                    self.lru_order.remove(&(old_seq, parent));
                    self.lru_order.insert((seq, parent));
                }
                self.metrics.fallback_hits = self.metrics.fallback_hits.saturating_add(1);
                return LookupOutcome {
                    kind: LookupResultKind::FallbackParentHit,
                    resolved_key: Some(parent),
                    levels_climbed: climbed,
                };
            }
            cur = parent;
        }
        LookupOutcome {
            kind: LookupResultKind::Miss,
            resolved_key: None,
            levels_climbed: climbed,
        }
    }

    pub fn pin_tile(&mut self, key: TileKey) -> Result<u32, WaveformLodError> {
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or(WaveformLodError::TileNotFound {
                asset_id: key.asset_id.0,
                channel: key.channel.0,
                level: key.level.0,
                tile_index: key.tile_index.0,
            })?;
        if entry.pin_count == 0 {
            let requested = self
                .metrics
                .pinned_bytes
                .saturating_add(entry.payload.estimated_bytes);
            if requested > self.budget.pinned_quota_bytes {
                return Err(WaveformLodError::PinnedQuotaExceeded {
                    requested,
                    quota: self.budget.pinned_quota_bytes,
                });
            }
            self.metrics.pinned_bytes = requested;
        }
        entry.pin_count = entry.pin_count.saturating_add(1);
        Ok(entry.pin_count)
    }

    pub fn unpin_tile(&mut self, key: TileKey) -> Result<u32, WaveformLodError> {
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or(WaveformLodError::TileNotFound {
                asset_id: key.asset_id.0,
                channel: key.channel.0,
                level: key.level.0,
                tile_index: key.tile_index.0,
            })?;
        if entry.pin_count == 0 {
            return Err(WaveformLodError::TileNotPinned {
                asset_id: key.asset_id.0,
                channel: key.channel.0,
                level: key.level.0,
                tile_index: key.tile_index.0,
            });
        }
        entry.pin_count -= 1;
        if entry.pin_count == 0 {
            self.metrics.pinned_bytes = self
                .metrics
                .pinned_bytes
                .saturating_sub(entry.payload.estimated_bytes);
        }
        Ok(entry.pin_count)
    }

    pub fn trim_to_soft_watermark(&mut self) -> EvictionReport {
        if self.metrics.current_bytes <= self.budget.soft_watermark_bytes {
            return EvictionReport {
                evicted: Vec::new(),
                freed_bytes: 0,
                remaining_bytes: self.metrics.current_bytes,
                blocked_by_pin: 0,
                blocked_by_visible: 0,
            };
        }
        self.evict_to_watermark(
            self.budget.soft_watermark_bytes,
            EvictionReason::SoftWatermarkTrim,
        )
    }

    pub fn invalidate_asset(&mut self, asset_id: AssetId) -> EvictionReport {
        let targets: Vec<TileKey> = self
            .entries
            .keys()
            .copied()
            .filter(|k| k.asset_id == asset_id)
            .collect();
        let mut evicted = Vec::new();
        let mut freed_bytes = 0_usize;
        for key in targets {
            if let Some(entry) = self.remove_entry(key) {
                let sz = entry.payload.estimated_bytes;
                freed_bytes = freed_bytes.saturating_add(sz);
                evicted.push(EvictionRecord {
                    key,
                    freed_bytes: sz,
                    last_access_seq: entry.last_access_seq,
                    reason: EvictionReason::AssetInvalidated,
                });
            }
        }
        self.visible_set.retain(|k| k.asset_id != asset_id);
        EvictionReport {
            evicted,
            freed_bytes,
            remaining_bytes: self.metrics.current_bytes,
            blocked_by_pin: 0,
            blocked_by_visible: 0,
        }
    }

    pub fn invalidate_range(
        &mut self,
        asset_id: AssetId,
        channel: ChannelIndex,
        range: SampleRange,
    ) -> Result<EvictionReport, WaveformLodError> {
        let targets: Vec<TileKey> = self
            .entries
            .iter()
            .filter_map(|(key, entry)| {
                if key.asset_id != asset_id || key.channel != channel {
                    return None;
                }
                let tile_end = entry.payload.end_frame();
                let tile_range = SampleRange {
                    start_frame: entry.payload.start_frame,
                    end_frame: tile_end,
                };
                if tile_range.intersects(range) {
                    Some(*key)
                } else {
                    None
                }
            })
            .collect();
        let mut evicted = Vec::new();
        let mut freed_bytes = 0_usize;
        for key in targets {
            if let Some(entry) = self.remove_entry(key) {
                let sz = entry.payload.estimated_bytes;
                freed_bytes = freed_bytes.saturating_add(sz);
                evicted.push(EvictionRecord {
                    key,
                    freed_bytes: sz,
                    last_access_seq: entry.last_access_seq,
                    reason: EvictionReason::RangeInvalidated,
                });
            }
        }
        Ok(EvictionReport {
            evicted,
            freed_bytes,
            remaining_bytes: self.metrics.current_bytes,
            blocked_by_pin: 0,
            blocked_by_visible: 0,
        })
    }

    pub fn audit_invariants(&self) -> CacheAuditReport {
        let mut recomputed_bytes = 0_usize;
        let mut recomputed_pinned_bytes = 0_usize;
        let mut findings = Vec::new();

        for (key, entry) in &self.entries {
            recomputed_bytes = recomputed_bytes.saturating_add(entry.payload.estimated_bytes);
            if entry.pin_count > 0 {
                recomputed_pinned_bytes =
                    recomputed_pinned_bytes.saturating_add(entry.payload.estimated_bytes);
            }
            if !self.lru_order.contains(&(entry.last_access_seq, *key)) {
                findings.push(format!(
                    "LRU 索引缺失条目：资产 {} 声道 {} 层级 {} 序号 {}",
                    key.asset_id.0, key.channel.0, key.level.0, key.tile_index.0
                ));
            }
        }
        if self.lru_order.len() != self.entries.len() {
            findings.push(format!(
                "LRU 索引数量不一致：索引 {}，主表 {}",
                self.lru_order.len(),
                self.entries.len()
            ));
        }
        if recomputed_bytes != self.metrics.current_bytes {
            findings.push(format!(
                "缓存字节记账不一致：重算 {recomputed_bytes}，记录 {}",
                self.metrics.current_bytes
            ));
        }
        if recomputed_pinned_bytes != self.metrics.pinned_bytes {
            findings.push(format!(
                "固定字节记账不一致：重算 {recomputed_pinned_bytes}，记录 {}",
                self.metrics.pinned_bytes
            ));
        }
        if self.metrics.current_bytes > self.budget.hard_watermark_bytes {
            findings.push(format!(
                "当前缓存占用 {} 字节超过硬水位 {} 字节",
                self.metrics.current_bytes, self.budget.hard_watermark_bytes
            ));
        }

        CacheAuditReport {
            healthy: findings.is_empty(),
            entry_count: self.entries.len(),
            lru_index_count: self.lru_order.len(),
            tracked_bytes: self.metrics.current_bytes,
            recomputed_bytes,
            tracked_pinned_bytes: self.metrics.pinned_bytes,
            recomputed_pinned_bytes,
            findings,
        }
    }

    pub fn encode_manifest(&self) -> String {
        let mut body = String::new();
        body.push_str(MANIFEST_HEADER);
        body.push('\n');
        for (key, entry) in &self.entries {
            body.push_str(&format!(
                "TILE|{}|{}|{}|{}|{}|{}|{}\n",
                key.asset_id.0,
                key.channel.0,
                key.level.0,
                key.tile_index.0,
                entry.payload.estimated_bytes,
                entry.last_access_seq,
                entry.pin_count
            ));
        }
        let checksum = fnv_hash_bytes(body.as_bytes());
        body.push_str(&format!("CHECKSUM|{checksum:016x}\n"));
        body
    }

    pub fn decode_manifest_summary(text: &str) -> Result<ManifestSummary, WaveformLodError> {
        let lines: Vec<&str> = text.lines().collect();
        if lines.is_empty() || lines[0] != MANIFEST_HEADER {
            return Err(WaveformLodError::ManifestFormatInvalid {
                line: 1,
                detail: String::from("缺少有效清单头标识"),
            });
        }
        let mut body = String::new();
        body.push_str(lines[0]);
        body.push('\n');
        let mut entry_count = 0_usize;
        let mut total_bytes = 0_usize;
        let mut pinned_count = 0_usize;
        let mut max_access_seq = 0_u64;
        let mut expected_checksum = None;

        for (idx, raw) in lines.iter().enumerate().skip(1) {
            let line_no = idx + 1;
            if let Some(hex) = raw.strip_prefix("CHECKSUM|") {
                let parsed = u64::from_str_radix(hex, 16).map_err(|_| {
                    WaveformLodError::ManifestFormatInvalid {
                        line: line_no,
                        detail: String::from("校验和十六进制格式错误"),
                    }
                })?;
                expected_checksum = Some(parsed);
                continue;
            }
            if !raw.starts_with("TILE|") {
                return Err(WaveformLodError::ManifestFormatInvalid {
                    line: line_no,
                    detail: String::from("未知清单记录类型"),
                });
            }
            let parts: Vec<&str> = raw.split('|').collect();
            if parts.len() != 8 {
                return Err(WaveformLodError::ManifestFormatInvalid {
                    line: line_no,
                    detail: String::from("TILE 记录字段数量必须为 8"),
                });
            }
            let bytes =
                parts[5]
                    .parse::<usize>()
                    .map_err(|_| WaveformLodError::ManifestFormatInvalid {
                        line: line_no,
                        detail: String::from("瓦片字节数无法解析"),
                    })?;
            let seq =
                parts[6]
                    .parse::<u64>()
                    .map_err(|_| WaveformLodError::ManifestFormatInvalid {
                        line: line_no,
                        detail: String::from("访问序号无法解析"),
                    })?;
            let pins =
                parts[7]
                    .parse::<u32>()
                    .map_err(|_| WaveformLodError::ManifestFormatInvalid {
                        line: line_no,
                        detail: String::from("固定计数无法解析"),
                    })?;
            entry_count = entry_count.saturating_add(1);
            total_bytes = total_bytes.saturating_add(bytes);
            if pins > 0 {
                pinned_count = pinned_count.saturating_add(1);
            }
            if seq > max_access_seq {
                max_access_seq = seq;
            }
            body.push_str(raw);
            body.push('\n');
        }

        let expected =
            expected_checksum.ok_or_else(|| WaveformLodError::ManifestFormatInvalid {
                line: lines.len(),
                detail: String::from("缺少 CHECKSUM 记录"),
            })?;
        let actual = fnv_hash_bytes(body.as_bytes());
        if expected != actual {
            return Err(WaveformLodError::ManifestChecksumMismatch { expected, actual });
        }

        Ok(ManifestSummary {
            entry_count,
            total_bytes,
            pinned_count,
            max_access_seq,
            checksum: actual,
        })
    }

    pub fn format_chinese_summary(&self) -> String {
        format!(
            "波形 LOD 瓦片缓存：资产 {} 个，常驻瓦片 {} 个，占用 {}/{} 字节（软水位 {} 字节），固定 {} 字节，命中率 {:.2}%，累计淘汰 {} 次",
            self.assets.len(),
            self.entries.len(),
            self.metrics.current_bytes,
            self.budget.hard_watermark_bytes,
            self.budget.soft_watermark_bytes,
            self.metrics.pinned_bytes,
            f64::from(self.metrics.hit_ratio_bps()) / 100.0,
            self.metrics.evictions
        )
    }

    fn next_seq(&mut self) -> u64 {
        self.access_clock = self.access_clock.saturating_add(1);
        self.access_clock
    }

    fn remove_entry(&mut self, key: TileKey) -> Option<TileCacheEntry> {
        let entry = self.entries.remove(&key)?;
        self.lru_order.remove(&(entry.last_access_seq, key));
        let sz = entry.payload.estimated_bytes;
        self.metrics.current_bytes = self.metrics.current_bytes.saturating_sub(sz);
        if entry.pin_count > 0 {
            self.metrics.pinned_bytes = self.metrics.pinned_bytes.saturating_sub(sz);
        }
        self.metrics.evictions = self.metrics.evictions.saturating_add(1);
        self.metrics.evicted_bytes = self.metrics.evicted_bytes.saturating_add(sz as u64);
        Some(entry)
    }

    fn eviction_score(&self, key: &TileKey, entry: &TileCacheEntry) -> u64 {
        match self.policy {
            EvictionPolicy::StrictLru | EvictionPolicy::LruProtectVisible => entry.last_access_seq,
            EvictionPolicy::CostWeightedLru { level_weight_bps } => {
                let level_bonus =
                    u64::from(key.level.0).saturating_mul(u64::from(level_weight_bps));
                entry.last_access_seq.saturating_add(level_bonus)
            }
            EvictionPolicy::AgeAndLevelBalanced => {
                let level_bonus = u64::from(key.level.0).saturating_mul(2);
                let hit_bonus = entry.hit_count.min(16);
                entry
                    .last_access_seq
                    .saturating_add(level_bonus)
                    .saturating_add(hit_bonus)
            }
        }
    }

    fn evict_to_watermark(
        &mut self,
        target_bytes: usize,
        reason: EvictionReason,
    ) -> EvictionReport {
        let mut evicted = Vec::new();
        let mut freed_bytes = 0_usize;
        let mut blocked_by_pin = 0_usize;
        let mut blocked_by_visible = 0_usize;

        let protect_visible = matches!(self.policy, EvictionPolicy::LruProtectVisible);
        let mut candidates: Vec<(u64, TileKey)> = self
            .entries
            .iter()
            .filter_map(|(key, entry)| {
                if entry.pin_count > 0 {
                    blocked_by_pin = blocked_by_pin.saturating_add(1);
                    return None;
                }
                if protect_visible && self.visible_set.contains(key) {
                    blocked_by_visible = blocked_by_visible.saturating_add(1);
                    return None;
                }
                Some((self.eviction_score(key, entry), *key))
            })
            .collect();
        candidates.sort_by_key(|item| (item.0, item.1));

        for (_, key) in candidates {
            if self.metrics.current_bytes <= target_bytes {
                break;
            }
            if let Some(entry) = self.remove_entry(key) {
                let sz = entry.payload.estimated_bytes;
                freed_bytes = freed_bytes.saturating_add(sz);
                evicted.push(EvictionRecord {
                    key,
                    freed_bytes: sz,
                    last_access_seq: entry.last_access_seq,
                    reason,
                });
            }
        }

        EvictionReport {
            evicted,
            freed_bytes,
            remaining_bytes: self.metrics.current_bytes,
            blocked_by_pin,
            blocked_by_visible,
        }
    }
}

fn fnv_update_u8(mut hash: u64, value: u8) -> u64 {
    hash ^= u64::from(value);
    hash.wrapping_mul(FNV_PRIME)
}

fn fnv_update_u16(hash: u64, value: u16) -> u64 {
    value.to_le_bytes().into_iter().fold(hash, fnv_update_u8)
}

fn fnv_update_u32(hash: u64, value: u32) -> u64 {
    value.to_le_bytes().into_iter().fold(hash, fnv_update_u8)
}

fn fnv_update_u64(hash: u64, value: u64) -> u64 {
    value.to_le_bytes().into_iter().fold(hash, fnv_update_u8)
}

fn fnv_hash_bytes(bytes: &[u8]) -> u64 {
    bytes.iter().copied().fold(FNV_OFFSET_BASIS, fnv_update_u8)
}

#[cfg(test)]
mod tests;
