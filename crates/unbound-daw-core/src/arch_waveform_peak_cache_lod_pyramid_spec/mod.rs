use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_SCHEMA_VERSION: u32 = 4;
const DEFAULT_BASE_SAMPLES_PER_BUCKET: u32 = 64;
const DEFAULT_MAX_LOD_LEVELS: u8 = 12;
const DEFAULT_CHUNK_BUCKETS_L0: u32 = 1024;
const DEFAULT_CLIP_THRESHOLD: f32 = 0.999;
const DEFAULT_BYTES_PER_BUCKET_DISK: u32 = 12;
const DEFAULT_HEADER_OVERHEAD_BYTES: u64 = 256;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

pub fn default_schema_version() -> u32 {
    DEFAULT_SCHEMA_VERSION
}

#[derive(Debug, Clone, PartialEq)]
pub enum PeakCacheError {
    InvalidConfig(&'static str, String),
    InvalidBudgetBounds(u64, u64, u64),
    InvalidViewport(String),
    InvalidAudioGeometry(u32, u16),
    ChannelOutOfRange(u16, u16),
    LodLevelOutOfRange(u8, u8),
    EmptyBucketReduction,
    AssetNotFound(String),
    ChunkNotFound(String, u32),
    InvalidChunkTransition(String, u32, ChunkBuildState, ChunkBuildState),
    WorkerMismatch(String, u32, Option<u32>, u32),
    UnpinUnderflow(String),
    BudgetExhaustedAllPinned(u64, u64, usize),
}

impl fmt::Display for PeakCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(k, d) => write!(f, "配置 {k} 非法：{d}"),
            Self::InvalidBudgetBounds(t, s, h) => write!(f, "磁盘预算水位非法：{t}/{s}/{h}"),
            Self::InvalidViewport(r) => write!(f, "视口查询非法：{r}"),
            Self::InvalidAudioGeometry(sr, ch) => write!(f, "音频几何无效：{sr} Hz / {ch} 声道"),
            Self::ChannelOutOfRange(i, c) => write!(f, "声道越界：{i}/{c}"),
            Self::LodLevelOutOfRange(l, m) => write!(f, "层级越界：{l}/{m}"),
            Self::EmptyBucketReduction => write!(f, "无法对空峰值桶切片执行归约"),
            Self::AssetNotFound(k) => write!(f, "未找到资源缓存索引：{k}"),
            Self::ChunkNotFound(k, i) => write!(f, "未找到 {k} 分块 {i}"),
            Self::InvalidChunkTransition(k, i, a, b) => {
                write!(f, "资源 {k} 分块 {i} 状态非法：{a:?}->{b:?}")
            }
            Self::WorkerMismatch(k, i, a, r) => {
                write!(f, "资源 {k} 分块 {i} 线程不匹配：{a:?}!={r}")
            }
            Self::UnpinUnderflow(k) => write!(f, "资源 {k} 固定计数已为 0"),
            Self::BudgetExhaustedAllPinned(u, h, p) => {
                write!(f, "缓存超硬上限且均受保护：{u}/{h}，固定 {p}")
            }
        }
    }
}

impl std::error::Error for PeakCacheError {}

fn err_cfg(k: &'static str, d: &str) -> PeakCacheError {
    PeakCacheError::InvalidConfig(k, d.to_string())
}

fn err_vp(msg: &str) -> PeakCacheError {
    PeakCacheError::InvalidViewport(msg.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakBucket {
    pub min_sample: f32,
    pub max_sample: f32,
    pub rms: f32,
    pub sum_squares: f64,
    pub sample_count: u64,
    pub clipped_samples: u32,
    pub nan_sanitized_count: u32,
}

impl PeakBucket {
    pub fn from_samples(samples: &[f32], clip: f32) -> Result<Self, PeakCacheError> {
        if samples.is_empty() {
            return Err(PeakCacheError::EmptyBucketReduction);
        }
        let (mut lo, mut hi, mut sq) = (f32::INFINITY, f32::NEG_INFINITY, 0.0_f64);
        let (mut clipped, mut sanitized) = (0_u32, 0_u32);
        for &raw in samples {
            let s = if raw.is_finite() {
                raw
            } else {
                sanitized = sanitized.saturating_add(1);
                0.0
            };
            lo = lo.min(s);
            hi = hi.max(s);
            clipped = clipped.saturating_add(u32::from(s.abs() >= clip));
            sq += f64::from(s) * f64::from(s);
        }
        let n = samples.len() as u64;
        Ok(Self {
            min_sample: lo,
            max_sample: hi,
            rms: (sq / (n as f64)).sqrt() as f32,
            sum_squares: sq,
            sample_count: n,
            clipped_samples: clipped,
            nan_sanitized_count: sanitized,
        })
    }

    pub fn merge_pair(a: &Self, b: &Self) -> Self {
        let n = a.sample_count.saturating_add(b.sample_count);
        let sq = a.sum_squares + b.sum_squares;
        Self {
            min_sample: a.min_sample.min(b.min_sample),
            max_sample: a.max_sample.max(b.max_sample),
            rms: if n == 0 {
                0.0
            } else {
                (sq / (n as f64)).sqrt() as f32
            },
            sum_squares: sq,
            sample_count: n,
            clipped_samples: a.clipped_samples.saturating_add(b.clipped_samples),
            nan_sanitized_count: a.nan_sanitized_count.saturating_add(b.nan_sanitized_count),
        }
    }

    pub fn merge_slice(buckets: &[Self]) -> Result<Self, PeakCacheError> {
        let (first, rest) = buckets
            .split_first()
            .ok_or(PeakCacheError::EmptyBucketReduction)?;
        Ok(rest.iter().fold(*first, |acc, b| Self::merge_pair(&acc, b)))
    }

    pub fn abs_peak(&self) -> f32 {
        self.min_sample.abs().max(self.max_sample.abs())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PyramidSpecConfig {
    pub schema_version: u32,
    pub base_samples_per_bucket: u32,
    pub max_lod_levels: u8,
    pub chunk_buckets_l0: u32,
    pub clip_threshold: f32,
    pub bytes_per_bucket_disk: u32,
    pub header_overhead_bytes: u64,
}

impl Default for PyramidSpecConfig {
    fn default() -> Self {
        Self {
            schema_version: DEFAULT_SCHEMA_VERSION,
            base_samples_per_bucket: DEFAULT_BASE_SAMPLES_PER_BUCKET,
            max_lod_levels: DEFAULT_MAX_LOD_LEVELS,
            chunk_buckets_l0: DEFAULT_CHUNK_BUCKETS_L0,
            clip_threshold: DEFAULT_CLIP_THRESHOLD,
            bytes_per_bucket_disk: DEFAULT_BYTES_PER_BUCKET_DISK,
            header_overhead_bytes: DEFAULT_HEADER_OVERHEAD_BYTES,
        }
    }
}

impl PyramidSpecConfig {
    pub fn validate(&self) -> Result<(), PeakCacheError> {
        let b = self.base_samples_per_bucket;
        if !(16..=65536).contains(&b) || !b.is_power_of_two() {
            return Err(err_cfg(
                "base_samples_per_bucket",
                "须为 [16,65536] 的 2 的幂",
            ));
        }
        if !(1..=16).contains(&self.max_lod_levels) {
            return Err(err_cfg("max_lod_levels", "层级上限须在 [1,16]"));
        }
        if self.chunk_buckets_l0 < 16 || !self.chunk_buckets_l0.is_power_of_two() {
            return Err(err_cfg("chunk_buckets_l0", "须为 >=16 的 2 的幂"));
        }
        if !self.clip_threshold.is_finite()
            || self.clip_threshold <= 0.0
            || self.clip_threshold > 1.0
        {
            return Err(err_cfg("clip_threshold", "削波阈值须位于 (0,1]"));
        }
        if !(1..=64).contains(&self.bytes_per_bucket_disk) {
            return Err(err_cfg("bytes_per_bucket_disk", "单桶磁盘字节须在 [1,64]"));
        }
        Ok(())
    }

    pub fn samples_per_bucket_at_level(&self, lv: u8) -> Result<u64, PeakCacheError> {
        if lv >= self.max_lod_levels {
            return Err(PeakCacheError::LodLevelOutOfRange(lv, self.max_lod_levels));
        }
        Ok(u64::from(self.base_samples_per_bucket).saturating_mul(1_u64 << u32::from(lv)))
    }

    pub fn samples_per_l0_chunk(&self) -> u64 {
        u64::from(self.base_samples_per_bucket).saturating_mul(u64::from(self.chunk_buckets_l0))
    }

    pub fn estimate_disk_bytes(&self, frames: u64, ch: u16) -> u64 {
        if frames == 0 || ch == 0 {
            return self.header_overhead_bytes;
        }
        let (mut sum, base) = (0_u64, u64::from(self.base_samples_per_bucket));
        for lv in 0..self.max_lod_levels {
            let cnt = frames.div_ceil(base.saturating_mul(1_u64 << u32::from(lv)));
            sum = sum.saturating_add(cnt);
            if cnt <= 1 {
                break;
            }
        }
        let payload = sum
            .saturating_mul(u64::from(ch))
            .saturating_mul(u64::from(self.bytes_per_bucket_disk));
        self.header_overhead_bytes.saturating_add(payload)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LodLevelSummary {
    pub level: u8,
    pub samples_per_bucket: u64,
    pub buckets: Vec<PeakBucket>,
    pub disk_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPeakPyramid {
    pub channel_index: u16,
    pub total_samples: u64,
    pub levels: BTreeMap<u8, LodLevelSummary>,
}

impl ChannelPeakPyramid {
    pub fn build_from_pcm(
        ch: u16,
        samples: &[f32],
        cfg: &PyramidSpecConfig,
    ) -> Result<Self, PeakCacheError> {
        cfg.validate()?;
        let mut l0 = Vec::new();
        for s in samples.chunks(cfg.base_samples_per_bucket as usize) {
            l0.push(PeakBucket::from_samples(s, cfg.clip_threshold)?);
        }
        let bpb = u64::from(cfg.bytes_per_bucket_disk);
        let mut levels = BTreeMap::new();
        let disk_bytes = (l0.len() as u64).saturating_mul(bpb);
        let spb0 = cfg.samples_per_bucket_at_level(0)?;
        levels.insert(
            0,
            LodLevelSummary {
                level: 0,
                samples_per_bucket: spb0,
                buckets: l0,
                disk_bytes,
            },
        );
        for lv in 1..cfg.max_lod_levels {
            let Some(prev) = levels.get(&(lv - 1)).filter(|s| s.buckets.len() > 1) else {
                break;
            };
            let buckets: Vec<_> = prev
                .buckets
                .chunks(2)
                .map(|p| {
                    if p.len() == 2 {
                        PeakBucket::merge_pair(&p[0], &p[1])
                    } else {
                        p[0]
                    }
                })
                .collect();
            let bytes = (buckets.len() as u64).saturating_mul(bpb);
            let spb = cfg.samples_per_bucket_at_level(lv)?;
            levels.insert(
                lv,
                LodLevelSummary {
                    level: lv,
                    samples_per_bucket: spb,
                    buckets,
                    disk_bytes: bytes,
                },
            );
        }
        Ok(Self {
            channel_index: ch,
            total_samples: samples.len() as u64,
            levels,
        })
    }

    pub fn highest_level(&self) -> u8 {
        self.levels.keys().next_back().copied().map_or(0, |v| v)
    }

    pub fn disk_bytes(&self) -> u64 {
        self.levels
            .values()
            .fold(0_u64, |acc, s| acc.saturating_add(s.disk_bytes))
    }

    pub fn query_bucket_range(
        &self,
        lv: u8,
        start: u64,
        end: u64,
    ) -> Result<&[PeakBucket], PeakCacheError> {
        let hi_lv = self.highest_level();
        let sum = self
            .levels
            .get(&lv.min(hi_lv))
            .ok_or(PeakCacheError::LodLevelOutOfRange(
                lv,
                hi_lv.saturating_add(1),
            ))?;
        if sum.buckets.is_empty() || start >= end {
            return Ok(&[]);
        }
        let spb = sum.samples_per_bucket.max(1);
        let lo = (start / spb) as usize;
        let hi = (end.div_ceil(spb) as usize).min(sum.buckets.len());
        Ok(if lo >= hi || lo >= sum.buckets.len() {
            &[]
        } else {
            &sum.buckets[lo..hi]
        })
    }

    pub fn verify_enclosure_invariants(&self) -> Vec<String> {
        let mut issues = Vec::new();
        for (&lv, parent) in self.levels.iter().filter(|(l, _)| **l > 0) {
            let Some(child) = self.levels.get(&(lv - 1)) else {
                issues.push(format!("层级 {lv} 缺失下级摘要"));
                continue;
            };
            if parent.samples_per_bucket != child.samples_per_bucket * 2
                || parent.buckets.len() != child.buckets.len().div_ceil(2)
            {
                issues.push(format!("层级 {lv} 步长或桶数折叠不符"));
                continue;
            }
            for (i, p) in parent.buckets.iter().enumerate() {
                let c0 = &child.buckets[i * 2];
                let m = child
                    .buckets
                    .get(i * 2 + 1)
                    .map_or(*c0, |c1| PeakBucket::merge_pair(c0, c1));
                if p.min_sample > m.min_sample
                    || p.max_sample < m.max_sample
                    || p.sample_count != m.sample_count
                    || (p.sum_squares - m.sum_squares).abs() > 1.0e-5
                {
                    issues.push(format!("层级 {lv} 桶 {i} 包络或能量校验失败"));
                }
            }
        }
        issues
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultiChannelPeakPyramid {
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub total_frames: u64,
    pub header_overhead_bytes: u64,
    pub channels: BTreeMap<u16, ChannelPeakPyramid>,
}

impl MultiChannelPeakPyramid {
    pub fn build_from_planar(
        sr: u32,
        planar: &[&[f32]],
        cfg: &PyramidSpecConfig,
    ) -> Result<Self, PeakCacheError> {
        cfg.validate()?;
        if sr == 0 || planar.is_empty() {
            return Err(PeakCacheError::InvalidAudioGeometry(
                sr,
                planar.len() as u16,
            ));
        }
        let total_frames = planar.iter().map(|c| c.len() as u64).max().map_or(0, |v| v);
        let mut channels = BTreeMap::new();
        for (i, pcm) in planar.iter().enumerate() {
            channels.insert(
                i as u16,
                ChannelPeakPyramid::build_from_pcm(i as u16, pcm, cfg)?,
            );
        }
        Ok(Self {
            sample_rate_hz: sr,
            channel_count: planar.len() as u16,
            total_frames,
            header_overhead_bytes: cfg.header_overhead_bytes,
            channels,
        })
    }

    pub fn total_disk_bytes(&self) -> u64 {
        self.header_overhead_bytes.saturating_add(
            self.channels
                .values()
                .fold(0_u64, |a, ch| a.saturating_add(ch.disk_bytes())),
        )
    }

    pub fn channel(&self, idx: u16) -> Result<&ChannelPeakPyramid, PeakCacheError> {
        self.channels
            .get(&idx)
            .ok_or(PeakCacheError::ChannelOutOfRange(idx, self.channel_count))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewportZoomQuery {
    pub viewport_width_px: u32,
    pub device_pixel_ratio: f64,
    pub visible_start_frame: u64,
    pub visible_end_frame: u64,
    pub oversample_factor: f64,
    pub hysteresis_margin: f64,
    pub previous_lod: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LodRenderMode {
    RawSamples,
    PeakMipLevel {
        level: u8,
        samples_per_bucket: u64,
        buckets_per_pixel: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct LodSelectionDecision {
    pub mode: LodRenderMode,
    pub samples_per_physical_px: f64,
    pub selected_level: u8,
    pub bucket_start_index: u64,
    pub bucket_end_index: u64,
    pub estimated_draw_columns: u32,
    pub hysteresis_retained: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderedColumnPeak {
    pub pixel_column: u32,
    pub min_sample: f32,
    pub max_sample: f32,
    pub rms: f32,
    pub clipped: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LodZoomMapper;

impl LodZoomMapper {
    pub fn select_lod(
        &self,
        cfg: &PyramidSpecConfig,
        total: u64,
        q: &ViewportZoomQuery,
    ) -> Result<LodSelectionDecision, PeakCacheError> {
        cfg.validate()?;
        let ok_f = |v: f64| v.is_finite() && v > 0.0;
        if q.viewport_width_px == 0 || q.visible_end_frame <= q.visible_start_frame {
            return Err(err_vp("视口宽度须大于 0 且结束帧大于起始帧"));
        }
        if !ok_f(q.device_pixel_ratio) || !ok_f(q.oversample_factor) {
            return Err(err_vp("缩放比与过采样系数须为正有限实数"));
        }
        if !q.hysteresis_margin.is_finite() || !(0.0..0.5).contains(&q.hysteresis_margin) {
            return Err(err_vp("迟滞比例须位于 [0.0, 0.5)"));
        }
        let pw = (f64::from(q.viewport_width_px) * q.device_pixel_ratio).max(1.0);
        let spp = (q.visible_end_frame - q.visible_start_frame) as f64 / pw;
        let eff = spp / q.oversample_factor;
        let base_f = f64::from(cfg.base_samples_per_bucket);
        let (mode, lv, spb, held) = if eff < base_f {
            (
                LodRenderMode::RawSamples,
                0,
                u64::from(cfg.base_samples_per_bucket),
                false,
            )
        } else {
            let max_i = cfg.max_lod_levels.saturating_sub(1);
            let mut lv = (((eff / base_f).log2().floor().max(0.0)) as u8).min(max_i);
            let mut held = false;
            let hm = q.hysteresis_margin;
            if let Some(prev) = q.previous_lod.map(|p| p.min(max_i))
                && prev != lv
                && hm > 0.0
            {
                let pspb = cfg.samples_per_bucket_at_level(prev)? as f64;
                if eff >= pspb * (1.0 - hm) && eff <= pspb * 2.0 * (1.0 + hm) {
                    (lv, held) = (prev, true);
                }
            }
            let spb = cfg.samples_per_bucket_at_level(lv)?;
            let bpp = spp / (spb as f64);
            (
                LodRenderMode::PeakMipLevel {
                    level: lv,
                    samples_per_bucket: spb,
                    buckets_per_pixel: bpp,
                },
                lv,
                spb,
                held,
            )
        };
        Ok(LodSelectionDecision {
            mode,
            samples_per_physical_px: spp,
            selected_level: lv,
            bucket_start_index: q.visible_start_frame.min(total) / spb,
            bucket_end_index: q.visible_end_frame.min(total).div_ceil(spb),
            estimated_draw_columns: pw.ceil().min(f64::from(u32::MAX)) as u32,
            hysteresis_retained: held,
        })
    }

    pub fn render_viewport_columns(
        &self,
        pyr: &ChannelPeakPyramid,
        dec: &LodSelectionDecision,
        start: u64,
        end: u64,
        col_cnt: u32,
    ) -> Result<Vec<RenderedColumnPeak>, PeakCacheError> {
        if col_cnt == 0 || end <= start {
            return Err(err_vp("列数须大于 0 且帧区间非空"));
        }
        let (span, den) = (end - start, u64::from(col_cnt));
        let mut cols = Vec::with_capacity(col_cnt as usize);
        for c in 0..col_cnt {
            let s = start + (span.saturating_mul(u64::from(c)) / den);
            let e = start
                + (span.saturating_mul(u64::from(c + 1)) / den)
                    .max(s.saturating_sub(start).saturating_add(1));
            let slice = pyr.query_bucket_range(dec.selected_level, s, e)?;
            let (min_sample, max_sample, rms, clipped) = if slice.is_empty() {
                (0.0, 0.0, 0.0, false)
            } else {
                let m = PeakBucket::merge_slice(slice)?;
                (m.min_sample, m.max_sample, m.rms, m.clipped_samples > 0)
            };
            cols.push(RenderedColumnPeak {
                pixel_column: c,
                min_sample,
                max_sample,
                rms,
                clipped,
            });
        }
        Ok(cols)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChunkPriority {
    ViewportVisible = 0,
    PlayheadLookahead = 1,
    BackgroundOverview = 2,
    LowPriorityPrefetch = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkBuildState {
    Pending,
    Scheduled,
    Building,
    Ready,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ChunkEntry {
    start_frame: u64,
    end_frame: u64,
    state: ChunkBuildState,
    priority: ChunkPriority,
    attempt_count: u8,
    assigned_worker: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchedChunkTask {
    pub asset_key: String,
    pub chunk_index: u32,
    pub priority: ChunkPriority,
    pub worker_id: u32,
    pub attempt_count: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChunkIndexProgress {
    pub total_chunks: u32,
    pub in_flight_chunks: u32,
    pub ready_chunks: u32,
    pub failed_chunks: u32,
    pub viewport_ready: bool,
}

#[derive(Debug, Clone)]
pub struct AsyncChunkIndexScheduler {
    max_workers: u32,
    max_retries: u8,
    next_wid: u32,
    active: BTreeMap<u32, (String, u32)>,
    jobs: BTreeMap<String, BTreeMap<u32, ChunkEntry>>,
}

impl AsyncChunkIndexScheduler {
    pub fn new(max_workers: u32, max_retries: u8) -> Self {
        Self {
            max_workers: max_workers.max(1),
            max_retries: max_retries.max(1),
            next_wid: 1,
            active: BTreeMap::new(),
            jobs: BTreeMap::new(),
        }
    }

    pub fn register_asset_chunks(
        &mut self,
        k: &str,
        frames: u64,
        cfg: &PyramidSpecConfig,
    ) -> Result<u32, PeakCacheError> {
        cfg.validate()?;
        let cf = cfg.samples_per_l0_chunk().max(1);
        let cnt = frames.div_ceil(cf).min(u64::from(u32::MAX)) as u32;
        let map = (0..cnt)
            .map(|i| {
                let s = u64::from(i).saturating_mul(cf);
                let e = ChunkEntry {
                    start_frame: s,
                    end_frame: s.saturating_add(cf).min(frames),
                    state: ChunkBuildState::Pending,
                    priority: ChunkPriority::BackgroundOverview,
                    attempt_count: 0,
                    assigned_worker: None,
                };
                (i, e)
            })
            .collect();
        self.jobs.insert(k.to_string(), map);
        Ok(cnt)
    }

    pub fn reprioritize_for_viewport(
        &mut self,
        k: &str,
        vs: u64,
        ve: u64,
        la: u64,
    ) -> Result<usize, PeakCacheError> {
        let entries = self
            .jobs
            .get_mut(k)
            .ok_or_else(|| PeakCacheError::AssetNotFound(k.to_string()))?;
        let la_end = ve.saturating_add(la);
        let mut promoted = 0_usize;
        for e in entries.values_mut() {
            if matches!(e.state, ChunkBuildState::Ready | ChunkBuildState::Cancelled) {
                continue;
            }
            let p = if e.end_frame > vs && e.start_frame < ve {
                ChunkPriority::ViewportVisible
            } else if e.end_frame > ve && e.start_frame < la_end {
                ChunkPriority::PlayheadLookahead
            } else {
                ChunkPriority::LowPriorityPrefetch
            };
            promoted += usize::from(p < e.priority);
            e.priority = p;
        }
        Ok(promoted)
    }

    pub fn dispatch_next_batch(&mut self, _now_ms: u64) -> Vec<DispatchedChunkTask> {
        let avail = (self.max_workers as usize).saturating_sub(self.active.len());
        if avail == 0 {
            return Vec::new();
        }
        let mut cands: Vec<_> = self
            .jobs
            .iter()
            .flat_map(|(k, m)| {
                m.iter()
                    .filter(|(_, e)| e.state == ChunkBuildState::Pending)
                    .map(|(&i, e)| (e.priority, k.clone(), i))
            })
            .collect();
        cands.sort();
        let mut out = Vec::new();
        for (priority, asset_key, chunk_index) in cands.into_iter().take(avail) {
            if let Some(e) = self
                .jobs
                .get_mut(&asset_key)
                .and_then(|m| m.get_mut(&chunk_index))
            {
                let wid = self.next_wid;
                self.next_wid = self.next_wid.saturating_add(1);
                e.state = ChunkBuildState::Scheduled;
                e.assigned_worker = Some(wid);
                e.attempt_count = e.attempt_count.saturating_add(1);
                self.active.insert(wid, (asset_key.clone(), chunk_index));
                out.push(DispatchedChunkTask {
                    asset_key,
                    chunk_index,
                    priority,
                    worker_id: wid,
                    attempt_count: e.attempt_count,
                });
            }
        }
        out
    }

    pub fn mark_building(&mut self, k: &str, idx: u32, wid: u32) -> Result<(), PeakCacheError> {
        let e = self.checked_mut(k, idx, wid, ChunkBuildState::Building)?;
        if e.state != ChunkBuildState::Scheduled {
            return Err(PeakCacheError::InvalidChunkTransition(
                k.to_string(),
                idx,
                e.state,
                ChunkBuildState::Building,
            ));
        }
        e.state = ChunkBuildState::Building;
        Ok(())
    }

    pub fn complete_chunk(
        &mut self,
        k: &str,
        idx: u32,
        wid: u32,
        _now_ms: u64,
    ) -> Result<(), PeakCacheError> {
        let e = self.checked_mut(k, idx, wid, ChunkBuildState::Ready)?;
        e.state = ChunkBuildState::Ready;
        e.assigned_worker = None;
        self.active.remove(&wid);
        Ok(())
    }

    pub fn fail_chunk(
        &mut self,
        k: &str,
        idx: u32,
        wid: u32,
        _err: String,
    ) -> Result<ChunkBuildState, PeakCacheError> {
        let max_r = self.max_retries;
        let e = self.checked_mut(k, idx, wid, ChunkBuildState::Failed)?;
        e.assigned_worker = None;
        e.state = if e.attempt_count < max_r {
            ChunkBuildState::Pending
        } else {
            ChunkBuildState::Failed
        };
        let st = e.state;
        self.active.remove(&wid);
        Ok(st)
    }

    pub fn cancel_asset(&mut self, k: &str) -> usize {
        let mut n = 0_usize;
        if let Some(entries) = self.jobs.get_mut(k) {
            for e in entries.values_mut() {
                if !matches!(e.state, ChunkBuildState::Ready | ChunkBuildState::Cancelled) {
                    if let Some(wid) = e.assigned_worker.take() {
                        self.active.remove(&wid);
                    }
                    e.state = ChunkBuildState::Cancelled;
                    n += 1;
                }
            }
        }
        n
    }

    pub fn active_worker_count(&self) -> usize {
        self.active.len()
    }

    pub fn progress_snapshot(&self, k: &str) -> Result<ChunkIndexProgress, PeakCacheError> {
        let entries = self
            .jobs
            .get(k)
            .ok_or_else(|| PeakCacheError::AssetNotFound(k.to_string()))?;
        let (mut fl, mut r, mut fa, mut vp_ok) = (0, 0, 0, true);
        for e in entries.values() {
            match e.state {
                ChunkBuildState::Scheduled | ChunkBuildState::Building => fl += 1,
                ChunkBuildState::Ready => r += 1,
                ChunkBuildState::Failed => fa += 1,
                ChunkBuildState::Pending | ChunkBuildState::Cancelled => {}
            }
            if e.priority == ChunkPriority::ViewportVisible && e.state != ChunkBuildState::Ready {
                vp_ok = false;
            }
        }
        Ok(ChunkIndexProgress {
            total_chunks: entries.len() as u32,
            in_flight_chunks: fl,
            ready_chunks: r,
            failed_chunks: fa,
            viewport_ready: vp_ok,
        })
    }

    fn checked_mut(
        &mut self,
        k: &str,
        i: u32,
        wid: u32,
        to: ChunkBuildState,
    ) -> Result<&mut ChunkEntry, PeakCacheError> {
        let entries = self
            .jobs
            .get_mut(k)
            .ok_or_else(|| PeakCacheError::AssetNotFound(k.to_string()))?;
        let e = entries
            .get_mut(&i)
            .ok_or_else(|| PeakCacheError::ChunkNotFound(k.to_string(), i))?;
        if e.assigned_worker != Some(wid) {
            return Err(PeakCacheError::WorkerMismatch(
                k.to_string(),
                i,
                e.assigned_worker,
                wid,
            ));
        }
        if !matches!(
            e.state,
            ChunkBuildState::Scheduled | ChunkBuildState::Building
        ) {
            return Err(PeakCacheError::InvalidChunkTransition(
                k.to_string(),
                i,
                e.state,
                to,
            ));
        }
        Ok(e)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFileFingerprint {
    pub canonical_path: String,
    pub file_size_bytes: u64,
    pub modified_unix_ms: u64,
    pub header_hash_fnv64: u64,
    pub full_content_hash_fnv64: Option<u64>,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub total_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidationPolicy {
    FastMetadataOnly,
    MetadataPlusHeaderProbe,
    StrictFullContentHash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidationVerdict {
    ValidHit,
    ValidHitMetadataRefreshed,
    StaleSizeMismatch,
    StaleMtimeChanged,
    StaleHeaderHashMismatch,
    StaleFullHashMismatch,
    StaleAudioFormatChanged,
    StaleSchemaVersionMismatch,
    MissingCacheEntry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidationReport {
    pub verdict: InvalidationVerdict,
    pub requires_rebuild: bool,
    pub should_refresh_mtime: bool,
    pub diagnostic: String,
}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(FNV1A_OFFSET_BASIS, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(FNV1A_PRIME)
    })
}

pub fn compute_probe_hash(head: &[u8], mid: &[u8], tail: &[u8], size: u64) -> u64 {
    let mut h = compute_fnv1a_64(&size.to_le_bytes());
    for seg in [head, mid, tail] {
        for &b in seg {
            h = (h ^ u64::from(b)).wrapping_mul(FNV1A_PRIME);
        }
        h = (h ^ 0xff).wrapping_mul(FNV1A_PRIME);
    }
    h
}

#[derive(Debug, Clone, Default)]
pub struct InvalidationEvaluator;

impl InvalidationEvaluator {
    pub fn evaluate(
        &self,
        cached: Option<&CacheEntryRecord>,
        live: &SourceFileFingerprint,
        ver: u32,
        pol: InvalidationPolicy,
    ) -> InvalidationReport {
        use InvalidationPolicy as P;
        use InvalidationVerdict as V;
        let mk = |verdict, requires_rebuild, should_refresh_mtime, d: &str| InvalidationReport {
            verdict,
            requires_rebuild,
            should_refresh_mtime,
            diagnostic: d.to_string(),
        };
        let Some(rec) = cached else {
            return mk(V::MissingCacheEntry, true, false, "缓存缺失");
        };
        if rec.schema_version != ver {
            return mk(V::StaleSchemaVersionMismatch, true, false, "缓存版本不匹配");
        }
        let old = &rec.fingerprint;
        if old.sample_rate_hz != live.sample_rate_hz
            || old.channel_count != live.channel_count
            || old.total_frames != live.total_frames
        {
            return mk(V::StaleAudioFormatChanged, true, false, "音频格式变更");
        }
        if old.file_size_bytes != live.file_size_bytes {
            return mk(V::StaleSizeMismatch, true, false, "文件大小变更");
        }
        let mt = old.modified_unix_ms != live.modified_unix_ms;
        let hdr_diff = old.header_hash_fnv64 != live.header_hash_fnv64;
        match pol {
            P::FastMetadataOnly if mt => mk(V::StaleMtimeChanged, true, false, "时间戳变更"),
            P::FastMetadataOnly => mk(V::ValidHit, false, false, "元数据命中"),
            P::MetadataPlusHeaderProbe if hdr_diff => {
                mk(V::StaleHeaderHashMismatch, true, false, "探针不匹配")
            }
            P::MetadataPlusHeaderProbe if mt => {
                mk(V::ValidHitMetadataRefreshed, false, true, "刷新时间戳")
            }
            P::MetadataPlusHeaderProbe => mk(V::ValidHit, false, false, "探针命中"),
            P::StrictFullContentHash if hdr_diff => {
                mk(V::StaleHeaderHashMismatch, true, false, "探针不匹配")
            }
            P::StrictFullContentHash => {
                match (old.full_content_hash_fnv64, live.full_content_hash_fnv64) {
                    (Some(a), Some(b)) if a == b && mt => {
                        mk(V::ValidHitMetadataRefreshed, false, true, "刷新时间戳")
                    }
                    (Some(a), Some(b)) if a == b => mk(V::ValidHit, false, false, "全量命中"),
                    _ => mk(V::StaleFullHashMismatch, true, false, "全量哈希不匹配"),
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvictionPhase {
    Healthy,
    SoftWatermarkReclaim,
    HardLimitEmergency,
    Cooldown,
    BlockedAllPinned,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskBudgetConfig {
    pub hard_limit_bytes: u64,
    pub soft_watermark_bytes: u64,
    pub target_reclaim_bytes: u64,
    pub max_entries: usize,
    pub min_entry_age_ms: u64,
    pub cooldown_window_ms: u64,
}

impl DiskBudgetConfig {
    pub fn validate(&self) -> Result<(), PeakCacheError> {
        if self.target_reclaim_bytes == 0
            || self.target_reclaim_bytes >= self.soft_watermark_bytes
            || self.soft_watermark_bytes > self.hard_limit_bytes
        {
            return Err(PeakCacheError::InvalidBudgetBounds(
                self.target_reclaim_bytes,
                self.soft_watermark_bytes,
                self.hard_limit_bytes,
            ));
        }
        if self.max_entries == 0 {
            return Err(err_cfg("max_entries", "最大条目数须大于 0"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheEntryRecord {
    pub asset_key: String,
    pub fingerprint: SourceFileFingerprint,
    pub schema_version: u32,
    pub disk_bytes: u64,
    pub created_at_ms: u64,
    pub last_accessed_ms: u64,
    pub access_sequence: u64,
    pub hit_count: u64,
    pub pin_count: u32,
    pub is_dirty_rebuilding: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionRunReport {
    pub phase_after: EvictionPhase,
    pub evicted_keys: Vec<String>,
    pub reclaimed_bytes: u64,
    pub remaining_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheInvariantReport {
    pub is_valid: bool,
    pub tracked_used_bytes: u64,
    pub recomputed_used_bytes: u64,
    pub violations: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DiskBudgetEvictionMachine {
    config: DiskBudgetConfig,
    phase: EvictionPhase,
    used_bytes: u64,
    next_seq: u64,
    last_reclaim_ms: Option<u64>,
    entries: BTreeMap<String, CacheEntryRecord>,
}

impl DiskBudgetEvictionMachine {
    pub fn new(config: DiskBudgetConfig) -> Result<Self, PeakCacheError> {
        config.validate()?;
        Ok(Self {
            config,
            phase: EvictionPhase::Healthy,
            used_bytes: 0,
            next_seq: 1,
            last_reclaim_ms: None,
            entries: BTreeMap::new(),
        })
    }

    pub fn phase(&self) -> EvictionPhase {
        self.phase
    }

    pub fn used_bytes(&self) -> u64 {
        self.used_bytes
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn get(&self, k: &str) -> Option<&CacheEntryRecord> {
        self.entries.get(k)
    }

    pub fn upsert_entry(
        &mut self,
        k: &str,
        fp: SourceFileFingerprint,
        ver: u32,
        bytes: u64,
        now_ms: u64,
        rebuilding: bool,
    ) {
        let seq = self.alloc_seq();
        if let Some(e) = self.entries.get_mut(k) {
            self.used_bytes = self
                .used_bytes
                .saturating_sub(e.disk_bytes)
                .saturating_add(bytes);
            e.fingerprint = fp;
            e.schema_version = ver;
            e.disk_bytes = bytes;
            e.last_accessed_ms = now_ms;
            e.access_sequence = seq;
            e.is_dirty_rebuilding = rebuilding;
        } else {
            self.used_bytes = self.used_bytes.saturating_add(bytes);
            self.entries.insert(
                k.to_string(),
                CacheEntryRecord {
                    asset_key: k.to_string(),
                    fingerprint: fp,
                    schema_version: ver,
                    disk_bytes: bytes,
                    created_at_ms: now_ms,
                    last_accessed_ms: now_ms,
                    access_sequence: seq,
                    hit_count: 0,
                    pin_count: 0,
                    is_dirty_rebuilding: rebuilding,
                },
            );
        }
    }

    pub fn touch_access(&mut self, k: &str, now_ms: u64) -> Result<(), PeakCacheError> {
        let seq = self.alloc_seq();
        let e = self.entry_mut(k)?;
        e.last_accessed_ms = now_ms;
        e.access_sequence = seq;
        e.hit_count = e.hit_count.saturating_add(1);
        Ok(())
    }

    pub fn refresh_mtime(&mut self, k: &str, mtime: u64) -> Result<(), PeakCacheError> {
        self.entry_mut(k)?.fingerprint.modified_unix_ms = mtime;
        Ok(())
    }

    pub fn pin(&mut self, k: &str) -> Result<u32, PeakCacheError> {
        let e = self.entry_mut(k)?;
        e.pin_count = e.pin_count.saturating_add(1);
        Ok(e.pin_count)
    }

    pub fn unpin(&mut self, k: &str) -> Result<u32, PeakCacheError> {
        let e = self.entry_mut(k)?;
        if e.pin_count == 0 {
            return Err(PeakCacheError::UnpinUnderflow(k.to_string()));
        }
        e.pin_count -= 1;
        Ok(e.pin_count)
    }

    pub fn remove_entry(&mut self, k: &str) -> Option<CacheEntryRecord> {
        let r = self.entries.remove(k)?;
        self.used_bytes = self.used_bytes.saturating_sub(r.disk_bytes);
        Some(r)
    }

    pub fn evaluate_and_reclaim(
        &mut self,
        now_ms: u64,
    ) -> Result<EvictionRunReport, PeakCacheError> {
        let c = self.config.clone();
        let over_hard = self.used_bytes > c.hard_limit_bytes;
        let over_soft =
            self.used_bytes > c.soft_watermark_bytes || self.entries.len() > c.max_entries;
        let in_cd = self
            .last_reclaim_ms
            .is_some_and(|t| now_ms.saturating_sub(t) < c.cooldown_window_ms);
        if !over_hard && (!over_soft || in_cd) {
            self.phase = if in_cd {
                EvictionPhase::Cooldown
            } else {
                EvictionPhase::Healthy
            };
            return Ok(EvictionRunReport {
                phase_after: self.phase,
                evicted_keys: Vec::new(),
                reclaimed_bytes: 0,
                remaining_bytes: self.used_bytes,
            });
        }
        self.phase = if over_hard {
            EvictionPhase::HardLimitEmergency
        } else {
            EvictionPhase::SoftWatermarkReclaim
        };
        let mut ord: Vec<_> = self
            .entries
            .values()
            .map(|e| (e.last_accessed_ms, e.access_sequence, e.asset_key.clone()))
            .collect();
        ord.sort();
        let (mut evicted, mut reclaimed) = (Vec::new(), 0_u64);
        for (_, _, key) in ord {
            if self.used_bytes <= c.target_reclaim_bytes && self.entries.len() <= c.max_entries {
                break;
            }
            let prot = self.entries.get(&key).is_some_and(|e| {
                e.pin_count > 0
                    || e.is_dirty_rebuilding
                    || (!over_hard && now_ms.saturating_sub(e.created_at_ms) < c.min_entry_age_ms)
            });
            if !prot && let Some(r) = self.entries.remove(&key) {
                self.used_bytes = self.used_bytes.saturating_sub(r.disk_bytes);
                reclaimed = reclaimed.saturating_add(r.disk_bytes);
                evicted.push(key);
            }
        }
        if !evicted.is_empty() {
            self.last_reclaim_ms = Some(now_ms);
        }
        if self.used_bytes > c.hard_limit_bytes {
            self.phase = EvictionPhase::BlockedAllPinned;
            let pinned = self.entries.values().filter(|e| e.pin_count > 0).count();
            return Err(PeakCacheError::BudgetExhaustedAllPinned(
                self.used_bytes,
                c.hard_limit_bytes,
                pinned,
            ));
        }
        self.phase = if !evicted.is_empty() && c.cooldown_window_ms > 0 {
            EvictionPhase::Cooldown
        } else if self.used_bytes <= c.soft_watermark_bytes && self.entries.len() <= c.max_entries {
            EvictionPhase::Healthy
        } else {
            EvictionPhase::SoftWatermarkReclaim
        };
        Ok(EvictionRunReport {
            phase_after: self.phase,
            evicted_keys: evicted,
            reclaimed_bytes: reclaimed,
            remaining_bytes: self.used_bytes,
        })
    }

    pub fn audit_invariants(&self) -> CacheInvariantReport {
        let mut violations = Vec::new();
        let mut recomputed = 0_u64;
        for (k, e) in &self.entries {
            if k != &e.asset_key {
                violations.push(format!("索引键 {k} 与记录键 {} 不一致", e.asset_key));
            }
            recomputed = recomputed.saturating_add(e.disk_bytes);
        }
        if recomputed != self.used_bytes {
            violations.push(format!(
                "跟踪字节 {} 与实算 {recomputed} 不一致",
                self.used_bytes
            ));
        }
        if self.phase == EvictionPhase::Healthy && self.used_bytes > self.config.hard_limit_bytes {
            violations.push("健康态下磁盘占用超硬上限".to_string());
        }
        CacheInvariantReport {
            is_valid: violations.is_empty(),
            tracked_used_bytes: self.used_bytes,
            recomputed_used_bytes: recomputed,
            violations,
        }
    }

    fn entry_mut(&mut self, k: &str) -> Result<&mut CacheEntryRecord, PeakCacheError> {
        self.entries
            .get_mut(k)
            .ok_or_else(|| PeakCacheError::AssetNotFound(k.to_string()))
    }

    fn alloc_seq(&mut self) -> u64 {
        let cur = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        cur
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceProbeOutcome {
    pub asset_key: String,
    pub invalidation: InvalidationReport,
    pub scheduled_chunks: u32,
    pub cancelled_stale_chunks: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewportQueryResult {
    pub decision: LodSelectionDecision,
    pub promoted_chunks: usize,
    pub rendered_columns: Vec<RenderedColumnPeak>,
}

#[derive(Debug, Clone)]
pub struct WaveformPeakCacheSpecEngine {
    pub pyramid_config: PyramidSpecConfig,
    invalidation_policy: InvalidationPolicy,
    pub scheduler: AsyncChunkIndexScheduler,
    pub eviction: DiskBudgetEvictionMachine,
    pyramids: BTreeMap<String, MultiChannelPeakPyramid>,
    pub evicted_asset_archive: BTreeSet<String>,
}

impl WaveformPeakCacheSpecEngine {
    pub fn new(
        pyramid_config: PyramidSpecConfig,
        budget_config: DiskBudgetConfig,
        invalidation_policy: InvalidationPolicy,
        max_workers: u32,
        max_retries: u8,
    ) -> Result<Self, PeakCacheError> {
        pyramid_config.validate()?;
        Ok(Self {
            pyramid_config,
            invalidation_policy,
            scheduler: AsyncChunkIndexScheduler::new(max_workers, max_retries),
            eviction: DiskBudgetEvictionMachine::new(budget_config)?,
            pyramids: BTreeMap::new(),
            evicted_asset_archive: BTreeSet::new(),
        })
    }

    pub fn on_source_probe(
        &mut self,
        k: &str,
        live: SourceFileFingerprint,
        now_ms: u64,
    ) -> Result<SourceProbeOutcome, PeakCacheError> {
        let cfg = &self.pyramid_config;
        let rep = InvalidationEvaluator.evaluate(
            self.eviction.get(k),
            &live,
            cfg.schema_version,
            self.invalidation_policy,
        );
        let (scheduled_chunks, cancelled_stale_chunks) = if !rep.requires_rebuild {
            if rep.should_refresh_mtime {
                self.eviction.refresh_mtime(k, live.modified_unix_ms)?;
            }
            self.eviction.touch_access(k, now_ms)?;
            (0, 0)
        } else {
            let cancelled = self.scheduler.cancel_asset(k);
            let est = cfg.estimate_disk_bytes(live.total_frames, live.channel_count);
            let scheduled = self
                .scheduler
                .register_asset_chunks(k, live.total_frames, cfg)?;
            self.eviction
                .upsert_entry(k, live, cfg.schema_version, est, now_ms, true);
            self.pyramids.remove(k);
            self.evicted_asset_archive.remove(k);
            (scheduled, cancelled)
        };
        Ok(SourceProbeOutcome {
            asset_key: k.to_string(),
            invalidation: rep,
            scheduled_chunks,
            cancelled_stale_chunks,
        })
    }

    pub fn commit_built_pyramid(
        &mut self,
        k: &str,
        fp: SourceFileFingerprint,
        planar: &[&[f32]],
        now_ms: u64,
    ) -> Result<EvictionRunReport, PeakCacheError> {
        let cfg = &self.pyramid_config;
        let pyr = MultiChannelPeakPyramid::build_from_planar(fp.sample_rate_hz, planar, cfg)?;
        let bytes = pyr.total_disk_bytes();
        self.pyramids.insert(k.to_string(), pyr);
        self.eviction
            .upsert_entry(k, fp, cfg.schema_version, bytes, now_ms, false);
        let rep = self.eviction.evaluate_and_reclaim(now_ms)?;
        for ek in &rep.evicted_keys {
            self.pyramids.remove(ek);
            self.scheduler.cancel_asset(ek);
            self.evicted_asset_archive.insert(ek.clone());
        }
        Ok(rep)
    }

    pub fn query_viewport(
        &mut self,
        k: &str,
        ch: u16,
        q: &ViewportZoomQuery,
        lookahead: u64,
        cols: u32,
        now_ms: u64,
    ) -> Result<ViewportQueryResult, PeakCacheError> {
        let cfg = &self.pyramid_config;
        let rec = self
            .eviction
            .get(k)
            .ok_or_else(|| PeakCacheError::AssetNotFound(k.to_string()))?;
        let decision = LodZoomMapper.select_lod(cfg, rec.fingerprint.total_frames, q)?;
        let (s, e) = (q.visible_start_frame, q.visible_end_frame);
        let promoted_chunks = self
            .scheduler
            .reprioritize_for_viewport(k, s, e, lookahead)
            .map_or(0, |v| v);
        self.eviction.touch_access(k, now_ms)?;
        let rendered_columns = match self.pyramids.get(k) {
            Some(p) => {
                LodZoomMapper.render_viewport_columns(p.channel(ch)?, &decision, s, e, cols)?
            }
            None => Vec::new(),
        };
        Ok(ViewportQueryResult {
            decision,
            promoted_chunks,
            rendered_columns,
        })
    }
}

#[cfg(test)]
mod tests;
