use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct WaveformTileKey {
    pub clip_id: u64,
    pub channel_group: u16,
    pub mip_level: u8,
    pub tile_index: u64,
    pub source_epoch: u64,
}

impl WaveformTileKey {
    pub fn new(
        clip_id: u64,
        channel_group: u16,
        mip_level: u8,
        tile_index: u64,
        source_epoch: u64,
    ) -> Self {
        Self {
            clip_id,
            channel_group,
            mip_level,
            tile_index,
            source_epoch,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaveformMipCacheError {
    InvalidPyramidConfig {
        detail: String,
    },
    InvalidBudgetConfig {
        detail: String,
    },
    InvalidViewport {
        detail: String,
    },
    InvalidSampleRange {
        start_sample: u64,
        end_sample: u64,
    },
    InvalidMipLevel {
        level: u8,
        max_level: u8,
    },
    InvalidTilePayload {
        detail: String,
    },
    ArithmeticOverflow {
        detail: String,
    },
    TileExceedsBudget {
        required_bytes: u64,
        hard_budget_bytes: u64,
    },
    BudgetExhaustedByPinned {
        required_bytes: u64,
        pinned_bytes: u64,
        hard_budget_bytes: u64,
    },
    TileSlotLimitExhaustedByPinned {
        pinned_tiles: usize,
        max_resident_tiles: usize,
    },
    TileNotFound {
        key: WaveformTileKey,
    },
    PinCountUnderflow {
        key: WaveformTileKey,
    },
    PinCountOverflow {
        key: WaveformTileKey,
    },
    InvariantViolation {
        detail: String,
    },
}

impl fmt::Display for WaveformMipCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPyramidConfig { detail } => {
                write!(f, "波形金字塔配置无效：{}", detail)
            }
            Self::InvalidBudgetConfig { detail } => {
                write!(f, "显存预算配置无效：{}", detail)
            }
            Self::InvalidViewport { detail } => {
                write!(f, "视口参数无效：{}", detail)
            }
            Self::InvalidSampleRange {
                start_sample,
                end_sample,
            } => {
                write!(
                    f,
                    "采样区间无效：起始采样 {} 不小于结束采样 {}",
                    start_sample, end_sample
                )
            }
            Self::InvalidMipLevel { level, max_level } => {
                write!(
                    f,
                    "波形金字塔层级越界：请求层级 {} 超出最大层级 {}",
                    level, max_level
                )
            }
            Self::InvalidTilePayload { detail } => {
                write!(f, "瓦片负载数据无效：{}", detail)
            }
            Self::ArithmeticOverflow { detail } => {
                write!(f, "数值计算发生溢出：{}", detail)
            }
            Self::TileExceedsBudget {
                required_bytes,
                hard_budget_bytes,
            } => {
                write!(
                    f,
                    "单块瓦片所需字节数 {} 超出显存硬上限 {}",
                    required_bytes, hard_budget_bytes
                )
            }
            Self::BudgetExhaustedByPinned {
                required_bytes,
                pinned_bytes,
                hard_budget_bytes,
            } => {
                write!(
                    f,
                    "锁定瓦片已占用显存 {} 字节，无法为 {} 字节新瓦片腾出空间（硬上限 {} 字节）",
                    pinned_bytes, required_bytes, hard_budget_bytes
                )
            }
            Self::TileSlotLimitExhaustedByPinned {
                pinned_tiles,
                max_resident_tiles,
            } => {
                write!(
                    f,
                    "锁定瓦片数量 {} 已达槽位上限 {}，无法继续插入未锁定瓦片",
                    pinned_tiles, max_resident_tiles
                )
            }
            Self::TileNotFound { key } => {
                write!(
                    f,
                    "未找到指定波形瓦片（片段 {}，通道组 {}，层级 {}，索引 {}，版本 {}）",
                    key.clip_id, key.channel_group, key.mip_level, key.tile_index, key.source_epoch
                )
            }
            Self::PinCountUnderflow { key } => {
                write!(
                    f,
                    "瓦片锁定计数已为零，无法继续解锁（片段 {}，层级 {}，索引 {}）",
                    key.clip_id, key.mip_level, key.tile_index
                )
            }
            Self::PinCountOverflow { key } => {
                write!(
                    f,
                    "瓦片锁定计数溢出，无法继续锁定（片段 {}，层级 {}，索引 {}）",
                    key.clip_id, key.mip_level, key.tile_index
                )
            }
            Self::InvariantViolation { detail } => {
                write!(f, "缓存内部不变量校验失败：{}", detail)
            }
        }
    }
}

impl Error for WaveformMipCacheError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveformPeakBucket {
    pub min_sample: f32,
    pub max_sample: f32,
    pub rms: f32,
}

impl WaveformPeakBucket {
    pub fn new(min_sample: f32, max_sample: f32, rms: f32) -> Result<Self, WaveformMipCacheError> {
        if !min_sample.is_finite() || !max_sample.is_finite() || !rms.is_finite() {
            return Err(WaveformMipCacheError::InvalidTilePayload {
                detail: String::from("峰谷与均方根数值必须为有限浮点数"),
            });
        }
        if min_sample > max_sample {
            return Err(WaveformMipCacheError::InvalidTilePayload {
                detail: String::from("峰值下界不能大于峰值上界"),
            });
        }
        if rms < 0.0 {
            return Err(WaveformMipCacheError::InvalidTilePayload {
                detail: String::from("均方根数值不能为负数"),
            });
        }
        Ok(Self {
            min_sample,
            max_sample,
            rms,
        })
    }

    pub fn silence() -> Self {
        Self {
            min_sample: 0.0,
            max_sample: 0.0,
            rms: 0.0,
        }
    }

    pub fn merge_slice(buckets: &[Self]) -> Result<Self, WaveformMipCacheError> {
        if buckets.is_empty() {
            return Err(WaveformMipCacheError::InvalidTilePayload {
                detail: String::from("待归并的峰谷桶切片不能为空"),
            });
        }
        let mut min_val = f32::INFINITY;
        let mut max_val = f32::NEG_INFINITY;
        let mut sum_sq: f64 = 0.0;
        for bucket in buckets {
            if !bucket.min_sample.is_finite()
                || !bucket.max_sample.is_finite()
                || !bucket.rms.is_finite()
                || bucket.min_sample > bucket.max_sample
                || bucket.rms < 0.0
            {
                return Err(WaveformMipCacheError::InvalidTilePayload {
                    detail: String::from("待归并的峰谷桶包含非法数值"),
                });
            }
            if bucket.min_sample < min_val {
                min_val = bucket.min_sample;
            }
            if bucket.max_sample > max_val {
                max_val = bucket.max_sample;
            }
            let r = f64::from(bucket.rms);
            sum_sq += r * r;
        }
        let mean_sq = sum_sq / (buckets.len() as f64);
        let merged_rms = mean_sq.sqrt() as f32;
        Self::new(min_val, max_val, merged_rms)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveformPyramidConfig {
    pub base_samples_per_bucket: u32,
    pub downsample_factor: u32,
    pub max_mip_level: u8,
    pub buckets_per_tile: u32,
    pub bytes_per_bucket: u32,
}

impl Default for WaveformPyramidConfig {
    fn default() -> Self {
        Self {
            base_samples_per_bucket: 64,
            downsample_factor: 2,
            max_mip_level: 12,
            buckets_per_tile: 256,
            bytes_per_bucket: 16,
        }
    }
}

impl WaveformPyramidConfig {
    pub fn validate(&self) -> Result<(), WaveformMipCacheError> {
        if self.base_samples_per_bucket == 0 {
            return Err(WaveformMipCacheError::InvalidPyramidConfig {
                detail: String::from("基础每桶采样数必须大于零"),
            });
        }
        if self.downsample_factor < 2 {
            return Err(WaveformMipCacheError::InvalidPyramidConfig {
                detail: String::from("金字塔降采样倍率必须至少为 2"),
            });
        }
        if self.buckets_per_tile == 0 {
            return Err(WaveformMipCacheError::InvalidPyramidConfig {
                detail: String::from("单块瓦片桶数量必须大于零"),
            });
        }
        if self.bytes_per_bucket == 0 {
            return Err(WaveformMipCacheError::InvalidPyramidConfig {
                detail: String::from("单桶显存字节数必须大于零"),
            });
        }
        let _ = self.samples_per_tile(self.max_mip_level)?;
        Ok(())
    }

    pub fn samples_per_bucket(&self, mip_level: u8) -> Result<u64, WaveformMipCacheError> {
        if mip_level > self.max_mip_level {
            return Err(WaveformMipCacheError::InvalidMipLevel {
                level: mip_level,
                max_level: self.max_mip_level,
            });
        }
        let mut spb = u64::from(self.base_samples_per_bucket);
        let factor = u64::from(self.downsample_factor);
        for _ in 0..mip_level {
            spb = match spb.checked_mul(factor) {
                Some(v) => v,
                None => {
                    return Err(WaveformMipCacheError::ArithmeticOverflow {
                        detail: String::from("计算金字塔每桶采样数时发生整数溢出"),
                    });
                }
            };
        }
        Ok(spb)
    }

    pub fn samples_per_tile(&self, mip_level: u8) -> Result<u64, WaveformMipCacheError> {
        let spb = self.samples_per_bucket(mip_level)?;
        match spb.checked_mul(u64::from(self.buckets_per_tile)) {
            Some(v) => Ok(v),
            None => Err(WaveformMipCacheError::ArithmeticOverflow {
                detail: String::from("计算单块瓦片采样跨度时发生整数溢出"),
            }),
        }
    }

    pub fn tile_byte_size(&self, channel_count: u16) -> Result<u64, WaveformMipCacheError> {
        if channel_count == 0 {
            return Err(WaveformMipCacheError::InvalidViewport {
                detail: String::from("通道数量必须大于零"),
            });
        }
        let per_channel =
            match u64::from(self.buckets_per_tile).checked_mul(u64::from(self.bytes_per_bucket)) {
                Some(v) => v,
                None => {
                    return Err(WaveformMipCacheError::ArithmeticOverflow {
                        detail: String::from("计算单通道瓦片字节数时发生整数溢出"),
                    });
                }
            };
        match per_channel.checked_mul(u64::from(channel_count)) {
            Some(v) => Ok(v),
            None => Err(WaveformMipCacheError::ArithmeticOverflow {
                detail: String::from("计算多通道瓦片字节数时发生整数溢出"),
            }),
        }
    }

    pub fn select_mip_level(
        &self,
        samples_per_pixel: f64,
        lod_bias: f64,
    ) -> Result<u8, WaveformMipCacheError> {
        self.validate()?;
        if !samples_per_pixel.is_finite() || samples_per_pixel <= 0.0 {
            return Err(WaveformMipCacheError::InvalidViewport {
                detail: String::from("每像素采样数必须为正有限浮点数"),
            });
        }
        if !lod_bias.is_finite() {
            return Err(WaveformMipCacheError::InvalidViewport {
                detail: String::from("细节层级偏移量必须为有限浮点数"),
            });
        }
        let scale = (self.downsample_factor as f64).powf(lod_bias);
        if !scale.is_finite() || scale <= 0.0 {
            return Err(WaveformMipCacheError::InvalidViewport {
                detail: String::from("细节层级偏移缩放计算超出有效范围"),
            });
        }
        let effective_spp = samples_per_pixel * scale;
        let mut chosen: u8 = 0;
        for level in 0..=self.max_mip_level {
            let spb = self.samples_per_bucket(level)? as f64;
            if spb <= effective_spp {
                chosen = level;
            } else {
                break;
            }
        }
        Ok(chosen)
    }

    pub fn select_mip_level_with_hysteresis(
        &self,
        samples_per_pixel: f64,
        lod_bias: f64,
        previous_level: Option<u8>,
        hysteresis_ratio: f64,
    ) -> Result<u8, WaveformMipCacheError> {
        if !hysteresis_ratio.is_finite() || hysteresis_ratio < 1.0 {
            return Err(WaveformMipCacheError::InvalidViewport {
                detail: String::from("防抖迟滞比例必须为不小于 1.0 的有限浮点数"),
            });
        }
        let fresh = self.select_mip_level(samples_per_pixel, lod_bias)?;
        let prev = match previous_level {
            Some(level) => {
                if level > self.max_mip_level {
                    return Err(WaveformMipCacheError::InvalidMipLevel {
                        level,
                        max_level: self.max_mip_level,
                    });
                }
                level
            }
            None => return Ok(fresh),
        };
        if fresh == prev {
            return Ok(prev);
        }
        let scale = (self.downsample_factor as f64).powf(lod_bias);
        let effective_spp = samples_per_pixel * scale;
        let prev_spb = self.samples_per_bucket(prev)? as f64;
        let factor = self.downsample_factor as f64;
        let lower_bound = prev_spb / hysteresis_ratio;
        let upper_bound = prev_spb * factor * hysteresis_ratio;
        if effective_spp >= lower_bound && effective_spp < upper_bound {
            Ok(prev)
        } else {
            Ok(fresh)
        }
    }

    pub fn downsample_buckets(
        &self,
        finer_buckets: &[WaveformPeakBucket],
    ) -> Result<Vec<WaveformPeakBucket>, WaveformMipCacheError> {
        self.validate()?;
        if finer_buckets.is_empty() {
            return Ok(Vec::new());
        }
        let step = self.downsample_factor as usize;
        let mut out = Vec::with_capacity(finer_buckets.len().div_ceil(step));
        for chunk in finer_buckets.chunks(step) {
            out.push(WaveformPeakBucket::merge_slice(chunk)?);
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportClipWindow {
    pub clip_id: u64,
    pub channel_group: u16,
    pub channel_count: u16,
    pub source_epoch: u64,
    pub clip_total_samples: u64,
    pub visible_start_sample: u64,
    pub visible_end_sample: u64,
    pub samples_per_pixel: f64,
    pub lod_bias: f64,
    pub prefetch_tiles_before: u64,
    pub prefetch_tiles_after: u64,
    pub scroll_velocity_samples_per_sec: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TileFetchPriority {
    Visible = 0,
    PrefetchLeading = 1,
    CoarseFallback = 2,
    PrefetchTrailing = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledTileRequest {
    pub key: WaveformTileKey,
    pub priority: TileFetchPriority,
    pub distance_from_viewport: u64,
    pub estimated_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewportTilePlan {
    pub selected_mip_level: u8,
    pub visible_tile_range: Option<(u64, u64)>,
    pub prefetch_tile_range: Option<(u64, u64)>,
    pub requests: Vec<ScheduledTileRequest>,
}

pub fn plan_viewport_tiles(
    config: &WaveformPyramidConfig,
    viewport: &ViewportClipWindow,
    previous_mip_level: Option<u8>,
    hysteresis_ratio: f64,
    include_coarse_fallback: bool,
) -> Result<ViewportTilePlan, WaveformMipCacheError> {
    config.validate()?;
    if viewport.channel_count == 0 {
        return Err(WaveformMipCacheError::InvalidViewport {
            detail: String::from("视口通道数必须大于零"),
        });
    }
    if viewport.visible_start_sample > viewport.visible_end_sample {
        return Err(WaveformMipCacheError::InvalidSampleRange {
            start_sample: viewport.visible_start_sample,
            end_sample: viewport.visible_end_sample,
        });
    }
    if !viewport.scroll_velocity_samples_per_sec.is_finite() {
        return Err(WaveformMipCacheError::InvalidViewport {
            detail: String::from("滚动速度必须为有限浮点数"),
        });
    }

    let selected_mip_level = config.select_mip_level_with_hysteresis(
        viewport.samples_per_pixel,
        viewport.lod_bias,
        previous_mip_level,
        hysteresis_ratio,
    )?;

    if viewport.clip_total_samples == 0
        || viewport.visible_start_sample == viewport.visible_end_sample
        || viewport.visible_start_sample >= viewport.clip_total_samples
    {
        return Ok(ViewportTilePlan {
            selected_mip_level,
            visible_tile_range: None,
            prefetch_tile_range: None,
            requests: Vec::new(),
        });
    }

    let clamped_start = viewport.visible_start_sample;
    let clamped_end = viewport.visible_end_sample.min(viewport.clip_total_samples);
    if clamped_start >= clamped_end {
        return Ok(ViewportTilePlan {
            selected_mip_level,
            visible_tile_range: None,
            prefetch_tile_range: None,
            requests: Vec::new(),
        });
    }

    let tile_span = config.samples_per_tile(selected_mip_level)?;
    let max_tile_index = (viewport.clip_total_samples - 1) / tile_span;
    let first_vis = clamped_start / tile_span;
    let last_vis = ((clamped_end - 1) / tile_span).min(max_tile_index);

    let first_pre = first_vis.saturating_sub(viewport.prefetch_tiles_before);
    let last_pre = last_vis
        .saturating_add(viewport.prefetch_tiles_after)
        .min(max_tile_index);

    let estimated_bytes = config.tile_byte_size(viewport.channel_count)?;
    let mut requests = Vec::new();

    for tile_idx in first_vis..=last_vis {
        requests.push(ScheduledTileRequest {
            key: WaveformTileKey::new(
                viewport.clip_id,
                viewport.channel_group,
                selected_mip_level,
                tile_idx,
                viewport.source_epoch,
            ),
            priority: TileFetchPriority::Visible,
            distance_from_viewport: 0,
            estimated_bytes,
        });
    }

    let moving_forward = viewport.scroll_velocity_samples_per_sec >= 0.0;
    for tile_idx in first_pre..first_vis {
        let priority = if moving_forward {
            TileFetchPriority::PrefetchTrailing
        } else {
            TileFetchPriority::PrefetchLeading
        };
        requests.push(ScheduledTileRequest {
            key: WaveformTileKey::new(
                viewport.clip_id,
                viewport.channel_group,
                selected_mip_level,
                tile_idx,
                viewport.source_epoch,
            ),
            priority,
            distance_from_viewport: first_vis - tile_idx,
            estimated_bytes,
        });
    }

    for tile_idx in (last_vis + 1)..=last_pre {
        let priority = if moving_forward {
            TileFetchPriority::PrefetchLeading
        } else {
            TileFetchPriority::PrefetchTrailing
        };
        requests.push(ScheduledTileRequest {
            key: WaveformTileKey::new(
                viewport.clip_id,
                viewport.channel_group,
                selected_mip_level,
                tile_idx,
                viewport.source_epoch,
            ),
            priority,
            distance_from_viewport: tile_idx - last_vis,
            estimated_bytes,
        });
    }

    if include_coarse_fallback && selected_mip_level < config.max_mip_level {
        let coarse_level = selected_mip_level + 1;
        let coarse_span = config.samples_per_tile(coarse_level)?;
        let coarse_max = (viewport.clip_total_samples - 1) / coarse_span;
        let coarse_first = clamped_start / coarse_span;
        let coarse_last = ((clamped_end - 1) / coarse_span).min(coarse_max);
        for tile_idx in coarse_first..=coarse_last {
            requests.push(ScheduledTileRequest {
                key: WaveformTileKey::new(
                    viewport.clip_id,
                    viewport.channel_group,
                    coarse_level,
                    tile_idx,
                    viewport.source_epoch,
                ),
                priority: TileFetchPriority::CoarseFallback,
                distance_from_viewport: 0,
                estimated_bytes,
            });
        }
    }

    requests.sort_by_key(|req| (req.priority, req.distance_from_viewport, req.key));

    Ok(ViewportTilePlan {
        selected_mip_level,
        visible_tile_range: Some((first_vis, last_vis)),
        prefetch_tile_range: Some((first_pre, last_pre)),
        requests,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VramBudgetConfig {
    pub hard_budget_bytes: u64,
    pub soft_target_bytes: u64,
    pub max_resident_tiles: usize,
}

impl VramBudgetConfig {
    pub fn validate(&self) -> Result<(), WaveformMipCacheError> {
        if self.hard_budget_bytes == 0 {
            return Err(WaveformMipCacheError::InvalidBudgetConfig {
                detail: String::from("显存预算硬上限必须大于零"),
            });
        }
        if self.soft_target_bytes == 0 {
            return Err(WaveformMipCacheError::InvalidBudgetConfig {
                detail: String::from("显存软目标水位必须大于零"),
            });
        }
        if self.soft_target_bytes > self.hard_budget_bytes {
            return Err(WaveformMipCacheError::InvalidBudgetConfig {
                detail: String::from("显存软目标水位不能高于硬上限"),
            });
        }
        if self.max_resident_tiles == 0 {
            return Err(WaveformMipCacheError::InvalidBudgetConfig {
                detail: String::from("最大常驻瓦片槽位数必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileResidencyState {
    Clean,
    Dirty,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CachedTileEntry {
    pub key: WaveformTileKey,
    pub byte_size: u64,
    pub pin_count: u32,
    pub last_access_tick: u64,
    pub state: TileResidencyState,
    pub buckets: Vec<WaveformPeakBucket>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvictionRecord {
    pub key: WaveformTileKey,
    pub freed_bytes: u64,
    pub last_access_tick: u64,
    pub was_dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertOutcome {
    pub replaced_existing: bool,
    pub evicted: Vec<EvictionRecord>,
    pub resident_bytes_after: u64,
    pub resident_tiles_after: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidationReport {
    pub marked_dirty: Vec<WaveformTileKey>,
    pub evicted_unpinned_dirty: Vec<EvictionRecord>,
    pub pinned_dirty_retained: Vec<WaveformTileKey>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheTelemetry {
    pub resident_bytes: u64,
    pub pinned_bytes: u64,
    pub dirty_bytes: u64,
    pub hard_budget_bytes: u64,
    pub soft_target_bytes: u64,
    pub resident_tiles: usize,
    pub pinned_tiles: usize,
    pub dirty_tiles: usize,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub total_evictions: u64,
    pub total_invalidations: u64,
}

#[derive(Debug, Clone)]
pub struct GpuWaveformMipCache {
    pyramid: WaveformPyramidConfig,
    budget: VramBudgetConfig,
    entries: BTreeMap<WaveformTileKey, CachedTileEntry>,
    unpinned_lru: BTreeSet<(u64, WaveformTileKey)>,
    access_tick: u64,
    resident_bytes: u64,
    pinned_bytes: u64,
    dirty_bytes: u64,
    pinned_tiles: usize,
    dirty_tiles: usize,
    cache_hits: u64,
    cache_misses: u64,
    total_evictions: u64,
    total_invalidations: u64,
}

impl GpuWaveformMipCache {
    pub fn new(
        pyramid: WaveformPyramidConfig,
        budget: VramBudgetConfig,
    ) -> Result<Self, WaveformMipCacheError> {
        pyramid.validate()?;
        budget.validate()?;
        Ok(Self {
            pyramid,
            budget,
            entries: BTreeMap::new(),
            unpinned_lru: BTreeSet::new(),
            access_tick: 0,
            resident_bytes: 0,
            pinned_bytes: 0,
            dirty_bytes: 0,
            pinned_tiles: 0,
            dirty_tiles: 0,
            cache_hits: 0,
            cache_misses: 0,
            total_evictions: 0,
            total_invalidations: 0,
        })
    }

    pub fn pyramid_config(&self) -> WaveformPyramidConfig {
        self.pyramid
    }

    pub fn budget_config(&self) -> VramBudgetConfig {
        self.budget
    }

    pub fn telemetry(&self) -> CacheTelemetry {
        CacheTelemetry {
            resident_bytes: self.resident_bytes,
            pinned_bytes: self.pinned_bytes,
            dirty_bytes: self.dirty_bytes,
            hard_budget_bytes: self.budget.hard_budget_bytes,
            soft_target_bytes: self.budget.soft_target_bytes,
            resident_tiles: self.entries.len(),
            pinned_tiles: self.pinned_tiles,
            dirty_tiles: self.dirty_tiles,
            cache_hits: self.cache_hits,
            cache_misses: self.cache_misses,
            total_evictions: self.total_evictions,
            total_invalidations: self.total_invalidations,
        }
    }

    pub fn peek(&self, key: &WaveformTileKey) -> Option<&CachedTileEntry> {
        self.entries.get(key)
    }

    pub fn get(&mut self, key: &WaveformTileKey) -> Option<&CachedTileEntry> {
        if !self.entries.contains_key(key) {
            self.cache_misses = self.cache_misses.saturating_add(1);
            return None;
        }
        self.cache_hits = self.cache_hits.saturating_add(1);
        let new_tick = self.next_tick();
        if let Some(entry) = self.entries.get_mut(key) {
            let old_tick = entry.last_access_tick;
            entry.last_access_tick = new_tick;
            if entry.pin_count == 0 {
                self.unpinned_lru.remove(&(old_tick, *key));
                self.unpinned_lru.insert((new_tick, *key));
            }
        }
        self.entries.get(key)
    }

    pub fn pin(&mut self, key: &WaveformTileKey) -> Result<u32, WaveformMipCacheError> {
        let new_tick = self.next_tick();
        let entry = match self.entries.get_mut(key) {
            Some(e) => e,
            None => return Err(WaveformMipCacheError::TileNotFound { key: *key }),
        };
        let next_pin = match entry.pin_count.checked_add(1) {
            Some(v) => v,
            None => return Err(WaveformMipCacheError::PinCountOverflow { key: *key }),
        };
        let old_tick = entry.last_access_tick;
        let was_unpinned = entry.pin_count == 0;
        entry.pin_count = next_pin;
        entry.last_access_tick = new_tick;
        if was_unpinned {
            self.unpinned_lru.remove(&(old_tick, *key));
            self.pinned_bytes = self.pinned_bytes.saturating_add(entry.byte_size);
            self.pinned_tiles = self.pinned_tiles.saturating_add(1);
        }
        Ok(next_pin)
    }

    pub fn unpin(&mut self, key: &WaveformTileKey) -> Result<u32, WaveformMipCacheError> {
        let new_tick = self.next_tick();
        let entry = match self.entries.get_mut(key) {
            Some(e) => e,
            None => return Err(WaveformMipCacheError::TileNotFound { key: *key }),
        };
        if entry.pin_count == 0 {
            return Err(WaveformMipCacheError::PinCountUnderflow { key: *key });
        }
        entry.pin_count -= 1;
        entry.last_access_tick = new_tick;
        let remaining = entry.pin_count;
        if remaining == 0 {
            self.pinned_bytes = self.pinned_bytes.saturating_sub(entry.byte_size);
            self.pinned_tiles = self.pinned_tiles.saturating_sub(1);
            self.unpinned_lru.insert((new_tick, *key));
        }
        Ok(remaining)
    }

    pub fn pin_resident_keys(
        &mut self,
        keys: &[WaveformTileKey],
    ) -> Result<usize, WaveformMipCacheError> {
        let mut pinned_count: usize = 0;
        for key in keys {
            if self.entries.contains_key(key) {
                let _ = self.pin(key)?;
                pinned_count = pinned_count.saturating_add(1);
            }
        }
        Ok(pinned_count)
    }

    pub fn insert_or_update(
        &mut self,
        key: WaveformTileKey,
        byte_size: u64,
        buckets: Vec<WaveformPeakBucket>,
    ) -> Result<InsertOutcome, WaveformMipCacheError> {
        if key.mip_level > self.pyramid.max_mip_level {
            return Err(WaveformMipCacheError::InvalidMipLevel {
                level: key.mip_level,
                max_level: self.pyramid.max_mip_level,
            });
        }
        if byte_size == 0 {
            return Err(WaveformMipCacheError::InvalidTilePayload {
                detail: String::from("瓦片显存占用字节数必须大于零"),
            });
        }
        if buckets.is_empty() {
            return Err(WaveformMipCacheError::InvalidTilePayload {
                detail: String::from("瓦片峰谷桶数组不能为空"),
            });
        }
        for bucket in &buckets {
            if !bucket.min_sample.is_finite()
                || !bucket.max_sample.is_finite()
                || !bucket.rms.is_finite()
                || bucket.min_sample > bucket.max_sample
                || bucket.rms < 0.0
            {
                return Err(WaveformMipCacheError::InvalidTilePayload {
                    detail: String::from("瓦片包含非法峰谷或均方根数据"),
                });
            }
        }
        if byte_size > self.budget.hard_budget_bytes {
            return Err(WaveformMipCacheError::TileExceedsBudget {
                required_bytes: byte_size,
                hard_budget_bytes: self.budget.hard_budget_bytes,
            });
        }

        let existing_meta = self.entries.get(&key).map(|e| {
            (
                e.byte_size,
                e.pin_count,
                e.last_access_tick,
                e.state == TileResidencyState::Dirty,
            )
        });

        let (replaced_existing, target_pinned_bytes, need_new_slot) = match existing_meta {
            Some((old_bytes, old_pin, _, _)) => {
                let adj_pinned = if old_pin > 0 {
                    self.pinned_bytes
                        .saturating_sub(old_bytes)
                        .saturating_add(byte_size)
                } else {
                    self.pinned_bytes
                };
                (true, adj_pinned, false)
            }
            None => (false, self.pinned_bytes, true),
        };

        let min_bytes_after = if replaced_existing {
            if existing_meta.map_or(false, |(_, p, _, _)| p > 0) {
                target_pinned_bytes
            } else {
                self.pinned_bytes.saturating_add(byte_size)
            }
        } else {
            self.pinned_bytes.saturating_add(byte_size)
        };

        if min_bytes_after > self.budget.hard_budget_bytes {
            return Err(WaveformMipCacheError::BudgetExhaustedByPinned {
                required_bytes: byte_size,
                pinned_bytes: self.pinned_bytes,
                hard_budget_bytes: self.budget.hard_budget_bytes,
            });
        }

        if need_new_slot && self.pinned_tiles >= self.budget.max_resident_tiles {
            return Err(WaveformMipCacheError::TileSlotLimitExhaustedByPinned {
                pinned_tiles: self.pinned_tiles,
                max_resident_tiles: self.budget.max_resident_tiles,
            });
        }

        let mut evicted = Vec::new();
        let bytes_without_self = match existing_meta {
            Some((old_bytes, _, _, _)) => self.resident_bytes.saturating_sub(old_bytes),
            None => self.resident_bytes,
        };
        let mut projected_bytes = bytes_without_self.saturating_add(byte_size);
        let mut projected_tiles = if need_new_slot {
            self.entries.len().saturating_add(1)
        } else {
            self.entries.len()
        };

        while projected_bytes > self.budget.hard_budget_bytes
            || projected_tiles > self.budget.max_resident_tiles
        {
            let candidate = self
                .unpinned_lru
                .iter()
                .find(|(_, cand_key)| *cand_key != key)
                .copied();
            let (cand_tick, cand_key) = match candidate {
                Some(pair) => pair,
                None => {
                    return Err(WaveformMipCacheError::BudgetExhaustedByPinned {
                        required_bytes: byte_size,
                        pinned_bytes: self.pinned_bytes,
                        hard_budget_bytes: self.budget.hard_budget_bytes,
                    });
                }
            };
            if let Some(rec) = self.evict_exact_unpinned(cand_tick, cand_key) {
                projected_bytes = projected_bytes.saturating_sub(rec.freed_bytes);
                projected_tiles = projected_tiles.saturating_sub(1);
                evicted.push(rec);
            }
        }

        let new_tick = self.next_tick();
        if let Some((old_bytes, old_pin, old_tick, old_dirty)) = existing_meta {
            if old_pin == 0 {
                self.unpinned_lru.remove(&(old_tick, key));
                self.unpinned_lru.insert((new_tick, key));
            } else {
                self.pinned_bytes = self
                    .pinned_bytes
                    .saturating_sub(old_bytes)
                    .saturating_add(byte_size);
            }
            if old_dirty {
                self.dirty_bytes = self.dirty_bytes.saturating_sub(old_bytes);
                self.dirty_tiles = self.dirty_tiles.saturating_sub(1);
            }
            self.resident_bytes = self
                .resident_bytes
                .saturating_sub(old_bytes)
                .saturating_add(byte_size);
            self.entries.insert(
                key,
                CachedTileEntry {
                    key,
                    byte_size,
                    pin_count: old_pin,
                    last_access_tick: new_tick,
                    state: TileResidencyState::Clean,
                    buckets,
                },
            );
        } else {
            self.resident_bytes = self.resident_bytes.saturating_add(byte_size);
            self.unpinned_lru.insert((new_tick, key));
            self.entries.insert(
                key,
                CachedTileEntry {
                    key,
                    byte_size,
                    pin_count: 0,
                    last_access_tick: new_tick,
                    state: TileResidencyState::Clean,
                    buckets,
                },
            );
        }

        Ok(InsertOutcome {
            replaced_existing,
            evicted,
            resident_bytes_after: self.resident_bytes,
            resident_tiles_after: self.entries.len(),
        })
    }

    pub fn trim_to_soft_budget(&mut self) -> Vec<EvictionRecord> {
        let mut evicted = Vec::new();
        while self.resident_bytes > self.budget.soft_target_bytes {
            let next_victim = match self.unpinned_lru.iter().next().copied() {
                Some(pair) => pair,
                None => break,
            };
            if let Some(rec) = self.evict_exact_unpinned(next_victim.0, next_victim.1) {
                evicted.push(rec);
            } else {
                break;
            }
        }
        evicted
    }

    pub fn update_budget(
        &mut self,
        new_budget: VramBudgetConfig,
    ) -> Result<Vec<EvictionRecord>, WaveformMipCacheError> {
        new_budget.validate()?;
        if self.pinned_bytes > new_budget.hard_budget_bytes {
            return Err(WaveformMipCacheError::BudgetExhaustedByPinned {
                required_bytes: 0,
                pinned_bytes: self.pinned_bytes,
                hard_budget_bytes: new_budget.hard_budget_bytes,
            });
        }
        if self.pinned_tiles > new_budget.max_resident_tiles {
            return Err(WaveformMipCacheError::TileSlotLimitExhaustedByPinned {
                pinned_tiles: self.pinned_tiles,
                max_resident_tiles: new_budget.max_resident_tiles,
            });
        }
        self.budget = new_budget;
        let mut evicted = Vec::new();
        while self.resident_bytes > self.budget.hard_budget_bytes
            || self.entries.len() > self.budget.max_resident_tiles
        {
            let next_victim = match self.unpinned_lru.iter().next().copied() {
                Some(pair) => pair,
                None => break,
            };
            if let Some(rec) = self.evict_exact_unpinned(next_victim.0, next_victim.1) {
                evicted.push(rec);
            } else {
                break;
            }
        }
        Ok(evicted)
    }

    pub fn invalidate_sample_range(
        &mut self,
        clip_id: u64,
        channel_group: Option<u16>,
        start_sample: u64,
        end_sample: u64,
        evict_unpinned: bool,
    ) -> Result<InvalidationReport, WaveformMipCacheError> {
        if start_sample >= end_sample {
            return Err(WaveformMipCacheError::InvalidSampleRange {
                start_sample,
                end_sample,
            });
        }

        let mut matching_keys = Vec::new();
        for key in self.entries.keys() {
            if key.clip_id != clip_id {
                continue;
            }
            if let Some(cg) = channel_group
                && key.channel_group != cg
            {
                continue;
            }
            let tile_span = self.pyramid.samples_per_tile(key.mip_level)?;
            let tile_start = key.tile_index.saturating_mul(tile_span);
            let tile_end = tile_start.saturating_add(tile_span);
            if tile_start < end_sample && tile_end > start_sample {
                matching_keys.push(*key);
            }
        }

        let mut marked_dirty = Vec::new();
        let mut evicted_unpinned_dirty = Vec::new();
        let mut pinned_dirty_retained = Vec::new();

        for key in matching_keys {
            let (is_pinned, tick) = match self.entries.get(&key) {
                Some(entry) => (entry.pin_count > 0, entry.last_access_tick),
                None => continue,
            };
            self.total_invalidations = self.total_invalidations.saturating_add(1);
            if !is_pinned && evict_unpinned {
                if let Some(rec) = self.evict_exact_unpinned(tick, key) {
                    evicted_unpinned_dirty.push(rec);
                }
            } else if let Some(entry) = self.entries.get_mut(&key) {
                if entry.state != TileResidencyState::Dirty {
                    entry.state = TileResidencyState::Dirty;
                    self.dirty_bytes = self.dirty_bytes.saturating_add(entry.byte_size);
                    self.dirty_tiles = self.dirty_tiles.saturating_add(1);
                }
                marked_dirty.push(key);
                if is_pinned {
                    pinned_dirty_retained.push(key);
                }
            }
        }

        Ok(InvalidationReport {
            marked_dirty,
            evicted_unpinned_dirty,
            pinned_dirty_retained,
        })
    }

    pub fn invalidate_stale_epochs(
        &mut self,
        clip_id: u64,
        min_valid_epoch: u64,
    ) -> InvalidationReport {
        let stale_keys: Vec<WaveformTileKey> = self
            .entries
            .keys()
            .copied()
            .filter(|k| k.clip_id == clip_id && k.source_epoch < min_valid_epoch)
            .collect();

        let mut marked_dirty = Vec::new();
        let mut evicted_unpinned_dirty = Vec::new();
        let mut pinned_dirty_retained = Vec::new();

        for key in stale_keys {
            let (is_pinned, tick) = match self.entries.get(&key) {
                Some(entry) => (entry.pin_count > 0, entry.last_access_tick),
                None => continue,
            };
            self.total_invalidations = self.total_invalidations.saturating_add(1);
            if !is_pinned {
                if let Some(rec) = self.evict_exact_unpinned(tick, key) {
                    evicted_unpinned_dirty.push(rec);
                }
            } else if let Some(entry) = self.entries.get_mut(&key) {
                if entry.state != TileResidencyState::Dirty {
                    entry.state = TileResidencyState::Dirty;
                    self.dirty_bytes = self.dirty_bytes.saturating_add(entry.byte_size);
                    self.dirty_tiles = self.dirty_tiles.saturating_add(1);
                }
                marked_dirty.push(key);
                pinned_dirty_retained.push(key);
            }
        }

        InvalidationReport {
            marked_dirty,
            evicted_unpinned_dirty,
            pinned_dirty_retained,
        }
    }

    pub fn collect_dirty_tiles(&self, clip_id: Option<u64>) -> Vec<WaveformTileKey> {
        self.entries
            .iter()
            .filter(|(k, v)| {
                v.state == TileResidencyState::Dirty
                    && match clip_id {
                        Some(target) => k.clip_id == target,
                        None => true,
                    }
            })
            .map(|(k, _)| *k)
            .collect()
    }

    pub fn verify_invariants(&self) -> Result<(), WaveformMipCacheError> {
        let mut sum_bytes: u64 = 0;
        let mut sum_pinned_bytes: u64 = 0;
        let mut sum_dirty_bytes: u64 = 0;
        let mut count_pinned: usize = 0;
        let mut count_dirty: usize = 0;
        let mut count_unpinned: usize = 0;

        for (key, entry) in &self.entries {
            if entry.key != *key {
                return Err(WaveformMipCacheError::InvariantViolation {
                    detail: String::from("缓存键与条目内部键不一致"),
                });
            }
            sum_bytes = sum_bytes.saturating_add(entry.byte_size);
            if entry.pin_count > 0 {
                sum_pinned_bytes = sum_pinned_bytes.saturating_add(entry.byte_size);
                count_pinned = count_pinned.saturating_add(1);
                if self.unpinned_lru.contains(&(entry.last_access_tick, *key)) {
                    return Err(WaveformMipCacheError::InvariantViolation {
                        detail: String::from("已锁定瓦片错误地滞留在未锁定淘汰队列中"),
                    });
                }
            } else {
                count_unpinned = count_unpinned.saturating_add(1);
                if !self.unpinned_lru.contains(&(entry.last_access_tick, *key)) {
                    return Err(WaveformMipCacheError::InvariantViolation {
                        detail: String::from("未锁定瓦片缺失对应的淘汰队列索引"),
                    });
                }
            }
            if entry.state == TileResidencyState::Dirty {
                sum_dirty_bytes = sum_dirty_bytes.saturating_add(entry.byte_size);
                count_dirty = count_dirty.saturating_add(1);
            }
        }

        if sum_bytes != self.resident_bytes {
            return Err(WaveformMipCacheError::InvariantViolation {
                detail: String::from("常驻总字节数统计与实际条目总和不符"),
            });
        }
        if sum_pinned_bytes != self.pinned_bytes || count_pinned != self.pinned_tiles {
            return Err(WaveformMipCacheError::InvariantViolation {
                detail: String::from("锁定瓦片字节数或计数统计不符"),
            });
        }
        if sum_dirty_bytes != self.dirty_bytes || count_dirty != self.dirty_tiles {
            return Err(WaveformMipCacheError::InvariantViolation {
                detail: String::from("脏瓦片字节数或计数统计不符"),
            });
        }
        if self.unpinned_lru.len() != count_unpinned {
            return Err(WaveformMipCacheError::InvariantViolation {
                detail: String::from("未锁定淘汰队列长度与未锁定瓦片数不符"),
            });
        }
        if self.resident_bytes > self.budget.hard_budget_bytes {
            return Err(WaveformMipCacheError::InvariantViolation {
                detail: String::from("常驻显存总量突破硬预算上限"),
            });
        }
        if self.entries.len() > self.budget.max_resident_tiles {
            return Err(WaveformMipCacheError::InvariantViolation {
                detail: String::from("常驻瓦片数突破最大槽位上限"),
            });
        }
        Ok(())
    }

    fn next_tick(&mut self) -> u64 {
        self.access_tick = self.access_tick.saturating_add(1);
        self.access_tick
    }

    fn evict_exact_unpinned(&mut self, tick: u64, key: WaveformTileKey) -> Option<EvictionRecord> {
        self.unpinned_lru.remove(&(tick, key));
        let entry = self.entries.remove(&key)?;
        self.resident_bytes = self.resident_bytes.saturating_sub(entry.byte_size);
        let was_dirty = entry.state == TileResidencyState::Dirty;
        if was_dirty {
            self.dirty_bytes = self.dirty_bytes.saturating_sub(entry.byte_size);
            self.dirty_tiles = self.dirty_tiles.saturating_sub(1);
        }
        self.total_evictions = self.total_evictions.saturating_add(1);
        Some(EvictionRecord {
            key,
            freed_bytes: entry.byte_size,
            last_access_tick: entry.last_access_tick,
            was_dirty,
        })
    }
}

#[cfg(test)]
mod tests;
