use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MAX_LOD_LEVEL: u8 = 12;
const DEFAULT_BASE_SAMPLES_PER_PIXEL: f64 = 1.0;
const DEFAULT_HYSTERESIS_RATIO: f64 = 0.15;
const DEFAULT_TILE_WIDTH_PX: u32 = 256;
const DEFAULT_BYTES_PER_PEAK_SAMPLE: u64 = 8;
const DEFAULT_MAX_PREFETCH_QUEUE: usize = 64;
const DEFAULT_PREFETCH_AHEAD_TILES: u32 = 4;
const DEFAULT_PREFETCH_BEHIND_TILES: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaveformLodSpecError {
    InvalidZoomRatio(String),
    InvalidViewportRange {
        start_px: i64,
        end_px: i64,
    },
    InvalidTileWidth {
        tile_width_px: u32,
    },
    InvalidSampleCount {
        sample_count: i64,
    },
    InvalidLodConfig(String),
    InvalidBudget {
        memory_budget_bytes: u64,
        vram_budget_bytes: u64,
    },
    TileTooLarge {
        tile_bytes: u64,
        budget_bytes: u64,
        tier: CacheTier,
    },
    TileNotFound {
        clip_id: u64,
        lod_level: u8,
        tile_index: i64,
    },
    ArithmeticOverflow(String),
}

impl fmt::Display for WaveformLodSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidZoomRatio(detail) => {
                write!(f, "缩放比参数非法：{}", detail)
            }
            Self::InvalidViewportRange { start_px, end_px } => {
                write!(f, "视口像素范围非法：起始={}，结束={}", start_px, end_px)
            }
            Self::InvalidTileWidth { tile_width_px } => {
                write!(f, "瓦片像素宽度非法：{}（必须大于零）", tile_width_px)
            }
            Self::InvalidSampleCount { sample_count } => {
                write!(f, "音频采样点数量非法：{}", sample_count)
            }
            Self::InvalidLodConfig(detail) => {
                write!(f, "多级 LOD 配置非法：{}", detail)
            }
            Self::InvalidBudget {
                memory_budget_bytes,
                vram_budget_bytes,
            } => {
                write!(
                    f,
                    "缓存预算非法：内存预算={}字节，显存预算={}字节",
                    memory_budget_bytes, vram_budget_bytes
                )
            }
            Self::TileTooLarge {
                tile_bytes,
                budget_bytes,
                tier,
            } => {
                write!(
                    f,
                    "单个瓦片体积超出{}预算：瓦片={}字节，预算={}字节",
                    tier.label_zh(),
                    tile_bytes,
                    budget_bytes
                )
            }
            Self::TileNotFound {
                clip_id,
                lod_level,
                tile_index,
            } => {
                write!(
                    f,
                    "未找到目标波形瓦片：片段={}，层级={}，索引={}",
                    clip_id, lod_level, tile_index
                )
            }
            Self::ArithmeticOverflow(detail) => {
                write!(f, "瓦片坐标或体积计算溢出：{}", detail)
            }
        }
    }
}

impl std::error::Error for WaveformLodSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CacheTier {
    Memory,
    Vram,
}

impl CacheTier {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Memory => "内存",
            Self::Vram => "显存",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LodLevel {
    pub level: u8,
    pub samples_per_pixel: u32,
    pub downsample_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LodLadderConfig {
    pub base_samples_per_pixel: f64,
    pub max_level: u8,
    pub hysteresis_ratio: f64,
}

impl Default for LodLadderConfig {
    fn default() -> Self {
        Self {
            base_samples_per_pixel: DEFAULT_BASE_SAMPLES_PER_PIXEL,
            max_level: DEFAULT_MAX_LOD_LEVEL,
            hysteresis_ratio: DEFAULT_HYSTERESIS_RATIO,
        }
    }
}

impl LodLadderConfig {
    pub fn new(
        base_samples_per_pixel: f64,
        max_level: u8,
        hysteresis_ratio: f64,
    ) -> Result<Self, WaveformLodSpecError> {
        if !base_samples_per_pixel.is_finite() || base_samples_per_pixel <= 0.0 {
            return Err(WaveformLodSpecError::InvalidLodConfig(
                "基础每像素采样数必须为有限正数".to_string(),
            ));
        }
        if max_level > 30 {
            return Err(WaveformLodSpecError::InvalidLodConfig(
                "最大 LOD 层级不得超过 30".to_string(),
            ));
        }
        if !hysteresis_ratio.is_finite() || hysteresis_ratio < 0.0 || hysteresis_ratio >= 0.5 {
            return Err(WaveformLodSpecError::InvalidLodConfig(
                "LOD 迟滞比例必须位于 [0.0, 0.5) 区间".to_string(),
            ));
        }
        Ok(Self {
            base_samples_per_pixel,
            max_level,
            hysteresis_ratio,
        })
    }

    pub fn samples_per_pixel_for_level(&self, level: u8) -> Result<u32, WaveformLodSpecError> {
        if level > self.max_level {
            return Err(WaveformLodSpecError::InvalidLodConfig(format!(
                "请求的 LOD 层级 {} 超出上限 {}",
                level, self.max_level
            )));
        }
        1u32.checked_shl(u32::from(level)).ok_or_else(|| {
            WaveformLodSpecError::ArithmeticOverflow("LOD 降采样倍率超出 u32 范围".to_string())
        })
    }

    pub fn select_lod(
        &self,
        requested_samples_per_pixel: f64,
        previous_level: Option<u8>,
    ) -> Result<LodLevel, WaveformLodSpecError> {
        if !requested_samples_per_pixel.is_finite() || requested_samples_per_pixel <= 0.0 {
            return Err(WaveformLodSpecError::InvalidZoomRatio(
                "每像素采样数必须为有限正数".to_string(),
            ));
        }

        let ratio = requested_samples_per_pixel / self.base_samples_per_pixel;
        let raw_level = if ratio <= 1.0 {
            0u8
        } else {
            let floored = ratio.log2().floor();
            if floored <= 0.0 {
                0u8
            } else if floored >= f64::from(self.max_level) {
                self.max_level
            } else {
                floored as u8
            }
        };

        let chosen_level = match previous_level {
            Some(prev) if prev <= self.max_level && prev != raw_level => {
                let prev_factor = f64::from(1u32 << u32::from(prev));
                let low_threshold = prev_factor * (1.0 - self.hysteresis_ratio);
                let high_threshold = prev_factor * 2.0 * (1.0 + self.hysteresis_ratio);
                if ratio >= low_threshold && ratio <= high_threshold {
                    prev
                } else {
                    raw_level
                }
            }
            _ => raw_level,
        };

        let samples_per_pixel = self.samples_per_pixel_for_level(chosen_level)?;
        let downsample_ratio = f64::from(samples_per_pixel) * self.base_samples_per_pixel;
        Ok(LodLevel {
            level: chosen_level,
            samples_per_pixel,
            downsample_ratio,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileKey {
    pub clip_id: u64,
    pub channel: u16,
    pub lod_level: u8,
    pub tile_index: i64,
}

impl TileKey {
    pub fn new(clip_id: u64, channel: u16, lod_level: u8, tile_index: i64) -> Self {
        Self {
            clip_id,
            channel,
            lod_level,
            tile_index,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileSpan {
    pub key: TileKey,
    pub start_sample: i64,
    pub end_sample: i64,
    pub pixel_width: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileGridConfig {
    pub tile_width_px: u32,
    pub sample_count: i64,
    pub bytes_per_peak_sample: u64,
}

impl TileGridConfig {
    pub fn new(
        tile_width_px: u32,
        sample_count: i64,
        bytes_per_peak_sample: u64,
    ) -> Result<Self, WaveformLodSpecError> {
        if tile_width_px == 0 {
            return Err(WaveformLodSpecError::InvalidTileWidth { tile_width_px });
        }
        if sample_count < 0 {
            return Err(WaveformLodSpecError::InvalidSampleCount { sample_count });
        }
        if bytes_per_peak_sample == 0 {
            return Err(WaveformLodSpecError::InvalidLodConfig(
                "单峰值采样字节数必须大于零".to_string(),
            ));
        }
        Ok(Self {
            tile_width_px,
            sample_count,
            bytes_per_peak_sample,
        })
    }

    pub fn default_for_peaks(sample_count: i64) -> Result<Self, WaveformLodSpecError> {
        Self::new(
            DEFAULT_TILE_WIDTH_PX,
            sample_count,
            DEFAULT_BYTES_PER_PEAK_SAMPLE,
        )
    }

    pub fn samples_per_tile(&self, lod_level: u8) -> Result<i64, WaveformLodSpecError> {
        let spp = 1i64.checked_shl(u32::from(lod_level)).ok_or_else(|| {
            WaveformLodSpecError::ArithmeticOverflow("LOD 层级位移超出 i64 范围".to_string())
        })?;
        i64::from(self.tile_width_px)
            .checked_mul(spp)
            .ok_or_else(|| {
                WaveformLodSpecError::ArithmeticOverflow("单瓦片采样跨度计算溢出".to_string())
            })
    }

    pub fn align_tile_index(
        &self,
        sample_pos: i64,
        lod_level: u8,
    ) -> Result<i64, WaveformLodSpecError> {
        let span = self.samples_per_tile(lod_level)?;
        Ok(sample_pos.div_euclid(span))
    }

    pub fn tile_span(
        &self,
        clip_id: u64,
        channel: u16,
        lod_level: u8,
        tile_index: i64,
    ) -> Result<TileSpan, WaveformLodSpecError> {
        let span_samples = self.samples_per_tile(lod_level)?;
        let start_sample = tile_index.checked_mul(span_samples).ok_or_else(|| {
            WaveformLodSpecError::ArithmeticOverflow("瓦片起始采样偏移溢出".to_string())
        })?;
        let raw_end = start_sample.checked_add(span_samples).ok_or_else(|| {
            WaveformLodSpecError::ArithmeticOverflow("瓦片结束采样偏移溢出".to_string())
        })?;
        let clamped_end = if self.sample_count > 0 {
            raw_end.min(self.sample_count)
        } else {
            raw_end
        };
        let spp = 1i64.checked_shl(u32::from(lod_level)).ok_or_else(|| {
            WaveformLodSpecError::ArithmeticOverflow("LOD 层级像素跨度溢出".to_string())
        })?;
        let pixel_width = if clamped_end <= start_sample {
            0
        } else {
            let delta = clamped_end.saturating_sub(start_sample);
            let px = (delta + spp - 1) / spp;
            px.clamp(0, i64::from(self.tile_width_px)) as u32
        };

        Ok(TileSpan {
            key: TileKey::new(clip_id, channel, lod_level, tile_index),
            start_sample,
            end_sample: clamped_end,
            pixel_width,
        })
    }

    pub fn estimate_tile_bytes(&self, pixel_width: u32) -> Result<u64, WaveformLodSpecError> {
        u64::from(pixel_width)
            .checked_mul(self.bytes_per_peak_sample)
            .ok_or_else(|| {
                WaveformLodSpecError::ArithmeticOverflow("瓦片字节体积估算溢出".to_string())
            })
    }

    pub fn visible_tiles_for_viewport(
        &self,
        clip_id: u64,
        channel: u16,
        lod_level: u8,
        viewport_start_sample: i64,
        viewport_end_sample: i64,
    ) -> Result<Vec<TileSpan>, WaveformLodSpecError> {
        if viewport_end_sample <= viewport_start_sample {
            return Err(WaveformLodSpecError::InvalidViewportRange {
                start_px: viewport_start_sample,
                end_px: viewport_end_sample,
            });
        }
        let clamped_start = viewport_start_sample.max(0);
        let clamped_end = if self.sample_count > 0 {
            viewport_end_sample.min(self.sample_count)
        } else {
            viewport_end_sample
        };
        if clamped_end <= clamped_start {
            return Ok(Vec::new());
        }
        let first_idx = self.align_tile_index(clamped_start, lod_level)?;
        let last_sample_inclusive = clamped_end.saturating_sub(1);
        let last_idx = self.align_tile_index(last_sample_inclusive, lod_level)?;
        let mut tiles = Vec::new();
        for idx in first_idx..=last_idx {
            tiles.push(self.tile_span(clip_id, channel, lod_level, idx)?);
        }
        Ok(tiles)
    }

    pub fn max_tile_index(&self, lod_level: u8) -> Result<i64, WaveformLodSpecError> {
        if self.sample_count <= 0 {
            return Ok(0);
        }
        self.align_tile_index(self.sample_count.saturating_sub(1), lod_level)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDirection {
    Forward,
    Backward,
    Stationary,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportWindow {
    pub clip_id: u64,
    pub channel: u16,
    pub lod_level: u8,
    pub start_tile: i64,
    pub end_tile: i64,
    pub scroll_velocity_px_per_sec: f64,
}

impl ViewportWindow {
    pub fn new(
        clip_id: u64,
        channel: u16,
        lod_level: u8,
        start_tile: i64,
        end_tile: i64,
        scroll_velocity_px_per_sec: f64,
    ) -> Result<Self, WaveformLodSpecError> {
        if end_tile < start_tile {
            return Err(WaveformLodSpecError::InvalidViewportRange {
                start_px: start_tile,
                end_px: end_tile,
            });
        }
        if !scroll_velocity_px_per_sec.is_finite() {
            return Err(WaveformLodSpecError::InvalidZoomRatio(
                "滚动速度必须为有限数值".to_string(),
            ));
        }
        Ok(Self {
            clip_id,
            channel,
            lod_level,
            start_tile,
            end_tile,
            scroll_velocity_px_per_sec,
        })
    }

    pub fn scroll_direction(&self) -> ScrollDirection {
        if self.scroll_velocity_px_per_sec > 1.0 {
            ScrollDirection::Forward
        } else if self.scroll_velocity_px_per_sec < -1.0 {
            ScrollDirection::Backward
        } else {
            ScrollDirection::Stationary
        }
    }

    pub fn tile_span_count(&self) -> i64 {
        self.end_tile
            .saturating_sub(self.start_tile)
            .saturating_add(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheBudget {
    pub memory_budget_bytes: u64,
    pub vram_budget_bytes: u64,
}

impl CacheBudget {
    pub fn new(
        memory_budget_bytes: u64,
        vram_budget_bytes: u64,
    ) -> Result<Self, WaveformLodSpecError> {
        if memory_budget_bytes == 0 || vram_budget_bytes == 0 {
            return Err(WaveformLodSpecError::InvalidBudget {
                memory_budget_bytes,
                vram_budget_bytes,
            });
        }
        Ok(Self {
            memory_budget_bytes,
            vram_budget_bytes,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TilePayloadMeta {
    pub key: TileKey,
    pub tier: CacheTier,
    pub memory_bytes: u64,
    pub vram_bytes: u64,
    pub last_access_seq: u64,
    pub pinned: bool,
    pub lod_distance: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EvictionDecision {
    pub demoted_from_vram: Vec<TileKey>,
    pub evicted_from_memory: Vec<TileKey>,
    pub freed_vram_bytes: u64,
    pub freed_memory_bytes: u64,
    pub blocked_by_pins: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    pub entry_count: usize,
    pub pinned_count: usize,
    pub memory_used_bytes: u64,
    pub vram_used_bytes: u64,
    pub memory_budget_bytes: u64,
    pub vram_budget_bytes: u64,
    pub hit_count: u64,
    pub miss_count: u64,
    pub eviction_count: u64,
}

impl CacheStats {
    pub fn hit_ratio(&self) -> f64 {
        let total = self.hit_count.saturating_add(self.miss_count);
        if total == 0 {
            0.0
        } else {
            self.hit_count as f64 / total as f64
        }
    }
}

pub struct TileEvictionCache {
    budget: CacheBudget,
    entries: BTreeMap<TileKey, TilePayloadMeta>,
    lru_order: BTreeMap<u64, TileKey>,
    pinned_keys: BTreeSet<TileKey>,
    next_seq: u64,
    memory_used_bytes: u64,
    vram_used_bytes: u64,
    hit_count: u64,
    miss_count: u64,
    eviction_count: u64,
}

impl TileEvictionCache {
    pub fn new(budget: CacheBudget) -> Self {
        Self {
            budget,
            entries: BTreeMap::new(),
            lru_order: BTreeMap::new(),
            pinned_keys: BTreeSet::new(),
            next_seq: 1,
            memory_used_bytes: 0,
            vram_used_bytes: 0,
            hit_count: 0,
            miss_count: 0,
            eviction_count: 0,
        }
    }

    fn alloc_seq(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        seq
    }

    pub fn budget(&self) -> CacheBudget {
        self.budget
    }

    pub fn contains(&self, key: &TileKey) -> bool {
        self.entries.contains_key(key)
    }

    pub fn is_pinned(&self, key: &TileKey) -> bool {
        self.pinned_keys.contains(key)
    }

    pub fn set_viewport_pins(&mut self, pinned: &BTreeSet<TileKey>) {
        self.pinned_keys = pinned.clone();
        for (key, meta) in &mut self.entries {
            meta.pinned = self.pinned_keys.contains(key);
        }
    }

    pub fn access_tile(&mut self, key: &TileKey) -> Option<&TilePayloadMeta> {
        if let Some(old_seq) = self.entries.get(key).map(|m| m.last_access_seq) {
            self.lru_order.remove(&old_seq);
            let new_seq = self.alloc_seq();
            self.lru_order.insert(new_seq, *key);
            if let Some(meta) = self.entries.get_mut(key) {
                meta.last_access_seq = new_seq;
            }
            self.hit_count = self.hit_count.saturating_add(1);
            self.entries.get(key)
        } else {
            self.miss_count = self.miss_count.saturating_add(1);
            None
        }
    }

    pub fn insert_or_promote(
        &mut self,
        key: TileKey,
        memory_bytes: u64,
        vram_bytes: u64,
        tier: CacheTier,
        active_lod: u8,
    ) -> Result<EvictionDecision, WaveformLodSpecError> {
        if memory_bytes > self.budget.memory_budget_bytes {
            return Err(WaveformLodSpecError::TileTooLarge {
                tile_bytes: memory_bytes,
                budget_bytes: self.budget.memory_budget_bytes,
                tier: CacheTier::Memory,
            });
        }
        let target_vram = match tier {
            CacheTier::Vram => vram_bytes,
            CacheTier::Memory => 0,
        };
        if target_vram > self.budget.vram_budget_bytes {
            return Err(WaveformLodSpecError::TileTooLarge {
                tile_bytes: target_vram,
                budget_bytes: self.budget.vram_budget_bytes,
                tier: CacheTier::Vram,
            });
        }

        if let Some(existing) = self.remove_tile(&key) {
            let _ = existing;
        }

        let decision = self.evict_to_fit(memory_bytes, target_vram);
        let seq = self.alloc_seq();
        let pinned = self.pinned_keys.contains(&key);
        let lod_distance = key.lod_level.abs_diff(active_lod);
        let meta = TilePayloadMeta {
            key,
            tier,
            memory_bytes,
            vram_bytes: target_vram,
            last_access_seq: seq,
            pinned,
            lod_distance,
        };
        self.memory_used_bytes = self.memory_used_bytes.saturating_add(memory_bytes);
        self.vram_used_bytes = self.vram_used_bytes.saturating_add(target_vram);
        self.lru_order.insert(seq, key);
        self.entries.insert(key, meta);
        Ok(decision)
    }

    pub fn evict_to_fit(&mut self, needed_memory: u64, needed_vram: u64) -> EvictionDecision {
        let mut decision = EvictionDecision::default();

        if self.vram_used_bytes.saturating_add(needed_vram) > self.budget.vram_budget_bytes {
            let vram_candidates: Vec<TileKey> = self
                .lru_order
                .values()
                .copied()
                .filter(|k| {
                    self.entries
                        .get(k)
                        .map(|m| !m.pinned && m.tier == CacheTier::Vram && m.vram_bytes > 0)
                        .unwrap_or(false)
                })
                .collect();

            for key in vram_candidates {
                if self.vram_used_bytes.saturating_add(needed_vram) <= self.budget.vram_budget_bytes
                {
                    break;
                }
                if let Some(meta) = self.entries.get_mut(&key) {
                    let freed = meta.vram_bytes;
                    meta.vram_bytes = 0;
                    meta.tier = CacheTier::Memory;
                    self.vram_used_bytes = self.vram_used_bytes.saturating_sub(freed);
                    decision.freed_vram_bytes = decision.freed_vram_bytes.saturating_add(freed);
                    decision.demoted_from_vram.push(key);
                    self.eviction_count = self.eviction_count.saturating_add(1);
                }
            }
            if self.vram_used_bytes.saturating_add(needed_vram) > self.budget.vram_budget_bytes {
                decision.blocked_by_pins = true;
            }
        }

        if self.memory_used_bytes.saturating_add(needed_memory) > self.budget.memory_budget_bytes {
            let mem_candidates: Vec<TileKey> = self
                .lru_order
                .values()
                .copied()
                .filter(|k| self.entries.get(k).map(|m| !m.pinned).unwrap_or(false))
                .collect();

            for key in mem_candidates {
                if self.memory_used_bytes.saturating_add(needed_memory)
                    <= self.budget.memory_budget_bytes
                {
                    break;
                }
                if let Some(removed) = self.remove_tile(&key) {
                    decision.freed_memory_bytes = decision
                        .freed_memory_bytes
                        .saturating_add(removed.memory_bytes);
                    decision.freed_vram_bytes =
                        decision.freed_vram_bytes.saturating_add(removed.vram_bytes);
                    decision.evicted_from_memory.push(key);
                    self.eviction_count = self.eviction_count.saturating_add(1);
                }
            }
            if self.memory_used_bytes.saturating_add(needed_memory)
                > self.budget.memory_budget_bytes
            {
                decision.blocked_by_pins = true;
            }
        }

        decision
    }

    pub fn evict_far_lod_tiles(&mut self, active_lod: u8, max_distance: u8) -> EvictionDecision {
        let mut decision = EvictionDecision::default();
        let candidates: Vec<TileKey> = self
            .entries
            .iter()
            .filter(|(_, m)| !m.pinned && m.key.lod_level.abs_diff(active_lod) > max_distance)
            .map(|(k, _)| *k)
            .collect();
        for key in candidates {
            if let Some(removed) = self.remove_tile(&key) {
                decision.freed_memory_bytes = decision
                    .freed_memory_bytes
                    .saturating_add(removed.memory_bytes);
                decision.freed_vram_bytes =
                    decision.freed_vram_bytes.saturating_add(removed.vram_bytes);
                decision.evicted_from_memory.push(key);
                self.eviction_count = self.eviction_count.saturating_add(1);
            }
        }
        decision
    }

    pub fn remove_tile(&mut self, key: &TileKey) -> Option<TilePayloadMeta> {
        let removed = self.entries.remove(key)?;
        self.lru_order.remove(&removed.last_access_seq);
        self.memory_used_bytes = self.memory_used_bytes.saturating_sub(removed.memory_bytes);
        self.vram_used_bytes = self.vram_used_bytes.saturating_sub(removed.vram_bytes);
        Some(removed)
    }

    pub fn require_tile(&self, key: &TileKey) -> Result<&TilePayloadMeta, WaveformLodSpecError> {
        self.entries
            .get(key)
            .ok_or(WaveformLodSpecError::TileNotFound {
                clip_id: key.clip_id,
                lod_level: key.lod_level,
                tile_index: key.tile_index,
            })
    }

    pub fn stats(&self) -> CacheStats {
        let pinned_count = self.entries.values().filter(|m| m.pinned).count();
        CacheStats {
            entry_count: self.entries.len(),
            pinned_count,
            memory_used_bytes: self.memory_used_bytes,
            vram_used_bytes: self.vram_used_bytes,
            memory_budget_bytes: self.budget.memory_budget_bytes,
            vram_budget_bytes: self.budget.vram_budget_bytes,
            hit_count: self.hit_count,
            miss_count: self.miss_count,
            eviction_count: self.eviction_count,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PrefetchPriority {
    Immediate,
    Directional,
    Adjacent,
    CoarseFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefetchRequest {
    pub key: TileKey,
    pub priority: PrefetchPriority,
    pub distance_from_viewport: u32,
    pub requested_tier: CacheTier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefetchPolicy {
    pub ahead_tiles: u32,
    pub behind_tiles: u32,
    pub max_queue_len: usize,
    pub include_coarse_fallback: bool,
}

impl Default for PrefetchPolicy {
    fn default() -> Self {
        Self {
            ahead_tiles: DEFAULT_PREFETCH_AHEAD_TILES,
            behind_tiles: DEFAULT_PREFETCH_BEHIND_TILES,
            max_queue_len: DEFAULT_MAX_PREFETCH_QUEUE,
            include_coarse_fallback: true,
        }
    }
}

impl PrefetchPolicy {
    pub fn new(
        ahead_tiles: u32,
        behind_tiles: u32,
        max_queue_len: usize,
        include_coarse_fallback: bool,
    ) -> Result<Self, WaveformLodSpecError> {
        if max_queue_len == 0 {
            return Err(WaveformLodSpecError::InvalidLodConfig(
                "预取队列容量上限必须大于零".to_string(),
            ));
        }
        Ok(Self {
            ahead_tiles,
            behind_tiles,
            max_queue_len,
            include_coarse_fallback,
        })
    }
}

pub struct PrefetchQueue {
    policy: PrefetchPolicy,
    queue: BTreeMap<(PrefetchPriority, u32, TileKey), PrefetchRequest>,
    enqueued_keys: BTreeSet<TileKey>,
}

impl PrefetchQueue {
    pub fn new(policy: PrefetchPolicy) -> Self {
        Self {
            policy,
            queue: BTreeMap::new(),
            enqueued_keys: BTreeSet::new(),
        }
    }

    pub fn policy(&self) -> PrefetchPolicy {
        self.policy
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    pub fn contains(&self, key: &TileKey) -> bool {
        self.enqueued_keys.contains(key)
    }

    pub fn clear(&mut self) {
        self.queue.clear();
        self.enqueued_keys.clear();
    }

    fn enqueue(&mut self, req: PrefetchRequest) -> bool {
        if self.enqueued_keys.contains(&req.key) || self.queue.len() >= self.policy.max_queue_len {
            return false;
        }
        let sort_key = (req.priority, req.distance_from_viewport, req.key);
        self.enqueued_keys.insert(req.key);
        self.queue.insert(sort_key, req);
        true
    }

    pub fn plan_for_viewport(
        &mut self,
        viewport: &ViewportWindow,
        cache: &TileEvictionCache,
        max_tile_index: i64,
        max_lod_level: u8,
    ) -> usize {
        let mut added = 0usize;
        let clamped_max = max_tile_index.max(0);

        for idx in viewport.start_tile.max(0)..=viewport.end_tile.min(clamped_max) {
            let key = TileKey::new(viewport.clip_id, viewport.channel, viewport.lod_level, idx);
            if !cache.contains(&key)
                && self.enqueue(PrefetchRequest {
                    key,
                    priority: PrefetchPriority::Immediate,
                    distance_from_viewport: 0,
                    requested_tier: CacheTier::Vram,
                })
            {
                added = added.saturating_add(1);
            }
        }

        let (forward_radius, backward_radius, forward_prio, backward_prio) =
            match viewport.scroll_direction() {
                ScrollDirection::Forward => (
                    self.policy.ahead_tiles,
                    self.policy.behind_tiles,
                    PrefetchPriority::Directional,
                    PrefetchPriority::Adjacent,
                ),
                ScrollDirection::Backward => (
                    self.policy.behind_tiles,
                    self.policy.ahead_tiles,
                    PrefetchPriority::Adjacent,
                    PrefetchPriority::Directional,
                ),
                ScrollDirection::Stationary => (
                    self.policy.behind_tiles.max(1),
                    self.policy.behind_tiles.max(1),
                    PrefetchPriority::Adjacent,
                    PrefetchPriority::Adjacent,
                ),
            };

        for step in 1..=forward_radius {
            let idx = viewport.end_tile.saturating_add(i64::from(step));
            if idx > clamped_max {
                break;
            }
            let key = TileKey::new(viewport.clip_id, viewport.channel, viewport.lod_level, idx);
            if !cache.contains(&key)
                && self.enqueue(PrefetchRequest {
                    key,
                    priority: forward_prio,
                    distance_from_viewport: step,
                    requested_tier: CacheTier::Memory,
                })
            {
                added = added.saturating_add(1);
            }
        }

        for step in 1..=backward_radius {
            let idx = viewport.start_tile.saturating_sub(i64::from(step));
            if idx < 0 {
                break;
            }
            let key = TileKey::new(viewport.clip_id, viewport.channel, viewport.lod_level, idx);
            if !cache.contains(&key)
                && self.enqueue(PrefetchRequest {
                    key,
                    priority: backward_prio,
                    distance_from_viewport: step,
                    requested_tier: CacheTier::Memory,
                })
            {
                added = added.saturating_add(1);
            }
        }

        if self.policy.include_coarse_fallback && viewport.lod_level < max_lod_level {
            let coarse_lod = viewport.lod_level.saturating_add(1);
            let coarse_start = viewport.start_tile.max(0) / 2;
            let coarse_end = viewport.end_tile.min(clamped_max) / 2;
            for idx in coarse_start..=coarse_end {
                let key = TileKey::new(viewport.clip_id, viewport.channel, coarse_lod, idx);
                if !cache.contains(&key)
                    && self.enqueue(PrefetchRequest {
                        key,
                        priority: PrefetchPriority::CoarseFallback,
                        distance_from_viewport: 0,
                        requested_tier: CacheTier::Memory,
                    })
                {
                    added = added.saturating_add(1);
                }
            }
        }

        added
    }

    pub fn cancel_stale(
        &mut self,
        active_viewport: &ViewportWindow,
        max_keep_distance: u32,
    ) -> usize {
        let keep_start = active_viewport
            .start_tile
            .saturating_sub(i64::from(max_keep_distance));
        let keep_end = active_viewport
            .end_tile
            .saturating_add(i64::from(max_keep_distance));
        let stale_sort_keys: Vec<(PrefetchPriority, u32, TileKey)> = self
            .queue
            .iter()
            .filter(|(_, req)| {
                let k = req.key;
                if k.clip_id != active_viewport.clip_id || k.channel != active_viewport.channel {
                    return true;
                }
                if k.lod_level == active_viewport.lod_level {
                    k.tile_index < keep_start || k.tile_index > keep_end
                } else {
                    k.lod_level != active_viewport.lod_level.saturating_add(1)
                }
            })
            .map(|(sk, _)| *sk)
            .collect();

        let removed_count = stale_sort_keys.len();
        for sk in stale_sort_keys {
            if let Some(req) = self.queue.remove(&sk) {
                self.enqueued_keys.remove(&req.key);
            }
        }
        removed_count
    }

    pub fn pop_next(&mut self) -> Option<PrefetchRequest> {
        let (_, req) = self.queue.pop_first()?;
        self.enqueued_keys.remove(&req.key);
        Some(req)
    }

    pub fn drain_ordered(&mut self) -> Vec<PrefetchRequest> {
        let mut out = Vec::with_capacity(self.queue.len());
        while let Some(req) = self.pop_next() {
            out.push(req);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewportUpdateReport {
    pub selected_lod_level: u8,
    pub samples_per_pixel: u32,
    pub visible_tiles: Vec<TileKey>,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub prefetched_queued: usize,
    pub canceled_stale: usize,
}

pub struct WaveformLodTileCoordinator {
    lod_config: LodLadderConfig,
    grid_config: TileGridConfig,
    cache: TileEvictionCache,
    prefetch: PrefetchQueue,
    last_lod_level: Option<u8>,
}

impl WaveformLodTileCoordinator {
    pub fn new(
        lod_config: LodLadderConfig,
        grid_config: TileGridConfig,
        budget: CacheBudget,
        prefetch_policy: PrefetchPolicy,
    ) -> Self {
        Self {
            lod_config,
            grid_config,
            cache: TileEvictionCache::new(budget),
            prefetch: PrefetchQueue::new(prefetch_policy),
            last_lod_level: None,
        }
    }

    pub fn cache(&self) -> &TileEvictionCache {
        &self.cache
    }

    pub fn cache_mut(&mut self) -> &mut TileEvictionCache {
        &mut self.cache
    }

    pub fn prefetch(&self) -> &PrefetchQueue {
        &self.prefetch
    }

    pub fn prefetch_mut(&mut self) -> &mut PrefetchQueue {
        &mut self.prefetch
    }

    pub fn update_viewport(
        &mut self,
        clip_id: u64,
        channel: u16,
        requested_samples_per_pixel: f64,
        viewport_start_sample: i64,
        viewport_end_sample: i64,
        scroll_velocity_px_per_sec: f64,
    ) -> Result<ViewportUpdateReport, WaveformLodSpecError> {
        let lod = self
            .lod_config
            .select_lod(requested_samples_per_pixel, self.last_lod_level)?;
        self.last_lod_level = Some(lod.level);

        let visible_spans = self.grid_config.visible_tiles_for_viewport(
            clip_id,
            channel,
            lod.level,
            viewport_start_sample,
            viewport_end_sample,
        )?;
        let visible_tiles: Vec<TileKey> = visible_spans.iter().map(|s| s.key).collect();
        let pinned_set: BTreeSet<TileKey> = visible_tiles.iter().copied().collect();
        self.cache.set_viewport_pins(&pinned_set);

        let mut cache_hits = 0usize;
        let mut cache_misses = 0usize;
        for key in &visible_tiles {
            if self.cache.access_tile(key).is_some() {
                cache_hits = cache_hits.saturating_add(1);
            } else {
                cache_misses = cache_misses.saturating_add(1);
            }
        }

        let (start_tile, end_tile) =
            if let (Some(first), Some(last)) = (visible_tiles.first(), visible_tiles.last()) {
                (first.tile_index, last.tile_index)
            } else {
                (0, 0)
            };
        let viewport = ViewportWindow::new(
            clip_id,
            channel,
            lod.level,
            start_tile,
            end_tile,
            scroll_velocity_px_per_sec,
        )?;

        let keep_dist = self
            .prefetch
            .policy()
            .ahead_tiles
            .max(self.prefetch.policy().behind_tiles);
        let canceled_stale = self.prefetch.cancel_stale(&viewport, keep_dist);
        let max_idx = self.grid_config.max_tile_index(lod.level)?;
        let prefetched_queued = self.prefetch.plan_for_viewport(
            &viewport,
            &self.cache,
            max_idx,
            self.lod_config.max_level,
        );

        Ok(ViewportUpdateReport {
            selected_lod_level: lod.level,
            samples_per_pixel: lod.samples_per_pixel,
            visible_tiles,
            cache_hits,
            cache_misses,
            prefetched_queued,
            canceled_stale,
        })
    }
}

#[cfg(test)]
mod tests;
