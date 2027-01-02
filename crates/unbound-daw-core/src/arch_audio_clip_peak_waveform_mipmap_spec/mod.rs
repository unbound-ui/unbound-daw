#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const FNV1A64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A64_PRIME: u64 = 0x00000100000001b3;
const CACHE_MAGIC: [u8; 4] = *b"UPKM";
const CACHE_FORMAT_MAJOR: u16 = 1;
const CACHE_FORMAT_MINOR: u16 = 0;
const MAX_SUPPORTED_CHANNELS: u16 = 64;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const BUCKET_SERIALIZED_BYTES: u64 = 16;
const HEADER_SERIALIZED_BYTES: u64 = 128;
const MAX_AUDIT_RECORDS: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeakMipmapError {
    EmptyClipId,
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    EmptyAudioSource,
    ChannelLengthMismatch(u16, usize, usize),
    InterleavedLengthNotDivisible(usize, u16),
    NonFiniteSample { channel: u16, sample_index: usize },
    InvalidBucketValues(String),
    EmptyBucketList,
    InvalidViewport(String),
    InvalidPolicyConfig(String),
    InvalidFingerprint(String),
    InvalidCacheHeader(String),
    ClipNotFound(String),
    ChannelOutOfRange(u16, u16),
    NoAvailableLodLevels,
    TaskNotFound(u64),
    InvalidTaskStateTransition(u64, String, String),
    CacheCapacityExceeded(u64, u64),
    InvariantViolation(String),
}

impl fmt::Display for PeakMipmapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipId => write!(f, "音频片段标识不能为空"),
            Self::InvalidSampleRate(hz) => write!(f, "采样率 {} Hz 超出允许范围", hz),
            Self::InvalidChannelCount(ch) => write!(f, "声道数 {} 无效", ch),
            Self::EmptyAudioSource => write!(f, "音频采样数据为空"),
            Self::ChannelLengthMismatch(c, a, e) => {
                write!(f, "声道 {} 帧数 {} 与 {} 不一致", c, a, e)
            }
            Self::InterleavedLengthNotDivisible(n, c) => {
                write!(f, "交错采样数 {} 无法被声道数 {} 整除", n, c)
            }
            Self::NonFiniteSample {
                channel,
                sample_index,
            } => {
                write!(
                    f,
                    "声道 {} 第 {} 个采样包含非有限采样值",
                    channel, sample_index
                )
            }
            Self::InvalidBucketValues(r) => write!(f, "峰值桶无效：{}", r),
            Self::EmptyBucketList => write!(f, "峰值桶集合为空"),
            Self::InvalidViewport(r) => write!(f, "视口参数无效：{}", r),
            Self::InvalidPolicyConfig(r) => write!(f, "策略配置无效：{}", r),
            Self::InvalidFingerprint(r) => write!(f, "源文件指纹无效：{}", r),
            Self::InvalidCacheHeader(r) => write!(f, "磁盘缓存头无效：{}", r),
            Self::ClipNotFound(id) => write!(f, "未找到音频片段：{}", id),
            Self::ChannelOutOfRange(c, n) => write!(f, "声道 {} 越界（共 {} 声道）", c, n),
            Self::NoAvailableLodLevels => write!(f, "无可用 LOD 层级"),
            Self::TaskNotFound(id) => write!(f, "未找到切片任务 {}", id),
            Self::InvalidTaskStateTransition(id, a, b) => {
                write!(f, "任务 {} 状态迁移非法：{} -> {}", id, a, b)
            }
            Self::CacheCapacityExceeded(r, m) => write!(f, "缓存 {} 字节超过预算 {} 字节", r, m),
            Self::InvariantViolation(d) => write!(f, "不变量校验失败：{}", d),
        }
    }
}

impl std::error::Error for PeakMipmapError {}

fn err_bkt(m: &str) -> PeakMipmapError {
    PeakMipmapError::InvalidBucketValues(m.to_string())
}

fn err_vp(m: &str) -> PeakMipmapError {
    PeakMipmapError::InvalidViewport(m.to_string())
}

fn err_cfg(m: &str) -> PeakMipmapError {
    PeakMipmapError::InvalidPolicyConfig(m.to_string())
}

fn err_inv(m: &str) -> PeakMipmapError {
    PeakMipmapError::InvariantViolation(m.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MipmapLodLevel {
    L0Samples64 = 0,
    L1Samples256 = 1,
    L2Samples1024 = 2,
    L3Samples4096 = 3,
    L4Samples16384 = 4,
}

impl MipmapLodLevel {
    pub fn all_levels() -> [Self; 5] {
        [
            Self::L0Samples64,
            Self::L1Samples256,
            Self::L2Samples1024,
            Self::L3Samples4096,
            Self::L4Samples16384,
        ]
    }

    pub fn samples_per_bucket(self) -> u32 {
        64u32 << ((self as u32) * 2)
    }

    pub fn level_index(self) -> usize {
        self as usize
    }

    pub fn shift_bits(self) -> u32 {
        6 + (self as u32) * 2
    }

    pub fn bit_mask(self) -> u8 {
        1u8 << (self as u8)
    }

    pub fn full_level_mask() -> u8 {
        0b0001_1111
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::all_levels().get(index).copied()
    }

    pub fn coarser(self) -> Option<Self> {
        Self::from_index(self.level_index() + 1)
    }

    pub fn finer(self) -> Option<Self> {
        self.level_index().checked_sub(1).and_then(Self::from_index)
    }

    pub fn downsample_factor_from(self, finer: Self) -> Option<u32> {
        let diff = self.level_index().checked_sub(finer.level_index())?;
        Some(1u32 << ((diff as u32) * 2))
    }

    pub fn bucket_count_for_frames(self, total_frames: u64) -> u64 {
        if total_frames == 0 {
            0
        } else {
            total_frames.div_ceil(u64::from(self.samples_per_bucket()))
        }
    }
}

pub fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    fnv1a64_bytes(FNV1A64_OFFSET_BASIS, bytes)
}

fn fnv1a64_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash = (hash ^ u64::from(b)).wrapping_mul(FNV1A64_PRIME);
    }
    hash
}

fn fnv1a64_u64(hash: u64, v: u64) -> u64 {
    fnv1a64_bytes(hash, &v.to_le_bytes())
}

fn fnv1a64_u32(hash: u64, v: u32) -> u64 {
    fnv1a64_bytes(hash, &v.to_le_bytes())
}

fn fnv1a64_f32(hash: u64, v: f32) -> u64 {
    fnv1a64_u32(hash, (if v == 0.0 { 0.0f32 } else { v }).to_bits())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakRmsBucket {
    pub min_peak: f32,
    pub max_peak: f32,
    pub rms: f32,
    pub sample_count: u32,
}

impl PeakRmsBucket {
    pub fn new(
        min_peak: f32,
        max_peak: f32,
        rms: f32,
        sample_count: u32,
    ) -> Result<Self, PeakMipmapError> {
        let b = Self {
            min_peak,
            max_peak,
            rms,
            sample_count,
        };
        b.validate()?;
        Ok(b)
    }

    pub fn validate(&self) -> Result<(), PeakMipmapError> {
        if self.sample_count == 0 {
            return Err(err_bkt("桶内采样计数不能为 0"));
        }
        if !self.min_peak.is_finite() || !self.max_peak.is_finite() || !self.rms.is_finite() {
            return Err(err_bkt("峰值或均方根包含非有限浮点数"));
        }
        if self.min_peak > self.max_peak {
            return Err(err_bkt("最小峰值不得大于最大峰值"));
        }
        if self.rms < 0.0 || self.rms > self.peak_abs() + 1.0e-5 {
            return Err(err_bkt("均方根值超出合法物理范围"));
        }
        Ok(())
    }

    pub fn from_pcm_slice(channel: u16, samples: &[f32]) -> Result<Self, PeakMipmapError> {
        if samples.is_empty() {
            return Err(PeakMipmapError::EmptyAudioSource);
        }
        let (mut min_p, mut max_p, mut sum_sq) = (f32::INFINITY, f32::NEG_INFINITY, 0.0f64);
        for (idx, &s) in samples.iter().enumerate() {
            if !s.is_finite() {
                return Err(PeakMipmapError::NonFiniteSample {
                    channel,
                    sample_index: idx,
                });
            }
            min_p = min_p.min(s);
            max_p = max_p.max(s);
            sum_sq += f64::from(s) * f64::from(s);
        }
        Self::new(
            min_p,
            max_p,
            (sum_sq / (samples.len() as f64)).sqrt() as f32,
            samples.len() as u32,
        )
    }

    pub fn merge_buckets(buckets: &[Self]) -> Result<Self, PeakMipmapError> {
        if buckets.is_empty() {
            return Err(PeakMipmapError::EmptyBucketList);
        }
        let (mut min_p, mut max_p, mut wsq, mut total) =
            (f32::INFINITY, f32::NEG_INFINITY, 0.0f64, 0u64);
        for b in buckets {
            b.validate()?;
            min_p = min_p.min(b.min_peak);
            max_p = max_p.max(b.max_peak);
            wsq += f64::from(b.rms) * f64::from(b.rms) * f64::from(b.sample_count);
            total = total.saturating_add(u64::from(b.sample_count));
        }
        let rms = if total == 0 {
            0.0
        } else {
            (wsq / (total as f64)).sqrt() as f32
        };
        Self::new(min_p, max_p, rms, total.min(u64::from(u32::MAX)) as u32)
    }

    pub fn peak_abs(&self) -> f32 {
        self.min_peak.abs().max(self.max_peak.abs())
    }

    pub fn peak_to_peak(&self) -> f32 {
        self.max_peak - self.min_peak
    }

    pub fn crest_factor_db(&self) -> f32 {
        let p = self.peak_abs();
        if p <= 1.0e-7 || self.rms <= 1.0e-7 {
            0.0
        } else {
            (20.0 * (p / self.rms).log10()).max(0.0)
        }
    }

    pub fn is_clipped(&self, threshold: f32) -> bool {
        self.peak_abs() >= threshold
    }

    pub fn fold_fnv1a64(&self, hash: u64) -> u64 {
        let h = fnv1a64_f32(
            fnv1a64_f32(fnv1a64_f32(hash, self.min_peak), self.max_peak),
            self.rms,
        );
        fnv1a64_u32(h, self.sample_count)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMipmapLayer {
    level: MipmapLodLevel,
    channel_index: u16,
    buckets: Vec<PeakRmsBucket>,
}

impl ChannelMipmapLayer {
    pub fn new(
        level: MipmapLodLevel,
        channel_index: u16,
        buckets: Vec<PeakRmsBucket>,
    ) -> Result<Self, PeakMipmapError> {
        if buckets.is_empty() {
            return Err(PeakMipmapError::EmptyBucketList);
        }
        for b in &buckets {
            b.validate()?;
        }
        Ok(Self {
            level,
            channel_index,
            buckets,
        })
    }

    pub fn build_l0_from_pcm(channel_index: u16, samples: &[f32]) -> Result<Self, PeakMipmapError> {
        if samples.is_empty() {
            return Err(PeakMipmapError::EmptyAudioSource);
        }
        let spb = MipmapLodLevel::L0Samples64.samples_per_bucket() as usize;
        let mut buckets = Vec::with_capacity(samples.len().div_ceil(spb));
        for chunk in samples.chunks(spb) {
            buckets.push(PeakRmsBucket::from_pcm_slice(channel_index, chunk)?);
        }
        Self::new(MipmapLodLevel::L0Samples64, channel_index, buckets)
    }

    pub fn downsample_to_coarser(&self) -> Result<Option<Self>, PeakMipmapError> {
        let Some(next) = self.level.coarser() else {
            return Ok(None);
        };
        let mut out = Vec::with_capacity(self.buckets.len().div_ceil(4));
        for group in self.buckets.chunks(4) {
            out.push(PeakRmsBucket::merge_buckets(group)?);
        }
        Ok(Some(Self::new(next, self.channel_index, out)?))
    }

    pub fn bucket_count(&self) -> usize {
        self.buckets.len()
    }

    pub fn covered_frames(&self) -> u64 {
        self.buckets
            .iter()
            .fold(0u64, |a, b| a.saturating_add(u64::from(b.sample_count)))
    }

    pub fn aggregate_summary(&self) -> Result<PeakRmsBucket, PeakMipmapError> {
        PeakRmsBucket::merge_buckets(&self.buckets)
    }

    pub fn slice_buckets(&self, start: usize, end: usize) -> &[PeakRmsBucket] {
        let s = start.min(self.buckets.len());
        &self.buckets[s..end.min(self.buckets.len()).max(s)]
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut h = fnv1a64_u64(
            fnv1a64_u32(
                fnv1a64_u32(FNV1A64_OFFSET_BASIS, self.level.samples_per_bucket()),
                u32::from(self.channel_index),
            ),
            self.buckets.len() as u64,
        );
        for b in &self.buckets {
            h = b.fold_fnv1a64(h);
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportWaveformColumn {
    pub pixel_index: u32,
    pub min_peak: f32,
    pub max_peak: f32,
    pub rms: f32,
    pub clipped: bool,
    pub source_bucket_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipPeakMipmapPyramid {
    clip_id: String,
    sample_rate_hz: u32,
    channel_count: u16,
    total_frames: u64,
    layers: BTreeMap<MipmapLodLevel, Vec<ChannelMipmapLayer>>,
}

impl ClipPeakMipmapPyramid {
    pub fn build_from_planar_f32(
        clip_id: &str,
        sample_rate_hz: u32,
        channels: &[&[f32]],
    ) -> Result<Self, PeakMipmapError> {
        if clip_id.trim().is_empty() {
            return Err(PeakMipmapError::EmptyClipId);
        }
        validate_audio_spec(
            sample_rate_hz,
            u16::try_from(channels.len()).unwrap_or(u16::MAX),
        )?;
        let frames = channels[0].len();
        if frames == 0 {
            return Err(PeakMipmapError::EmptyAudioSource);
        }
        for (i, ch) in channels.iter().enumerate() {
            if ch.len() != frames {
                return Err(PeakMipmapError::ChannelLengthMismatch(
                    i as u16,
                    ch.len(),
                    frames,
                ));
            }
        }
        let mut layers = BTreeMap::new();
        let mut l0 = Vec::with_capacity(channels.len());
        for (i, ch) in channels.iter().enumerate() {
            l0.push(ChannelMipmapLayer::build_l0_from_pcm(i as u16, ch)?);
        }
        layers.insert(MipmapLodLevel::L0Samples64, l0);
        let mut cur = MipmapLodLevel::L0Samples64;
        while let Some(next) = cur.coarser() {
            let prev = layers
                .get(&cur)
                .ok_or(PeakMipmapError::NoAvailableLodLevels)?;
            let mut next_vec = Vec::with_capacity(prev.len());
            for layer in prev {
                if let Some(d) = layer.downsample_to_coarser()? {
                    next_vec.push(d);
                }
            }
            layers.insert(next, next_vec);
            cur = next;
        }
        let p = Self {
            clip_id: clip_id.to_string(),
            sample_rate_hz,
            channel_count: channels.len() as u16,
            total_frames: frames as u64,
            layers,
        };
        p.validate_hierarchy()?;
        Ok(p)
    }

    pub fn build_from_interleaved_f32(
        clip_id: &str,
        sample_rate_hz: u32,
        channel_count: u16,
        interleaved: &[f32],
    ) -> Result<Self, PeakMipmapError> {
        validate_audio_spec(sample_rate_hz, channel_count)?;
        if interleaved.is_empty() {
            return Err(PeakMipmapError::EmptyAudioSource);
        }
        let n = usize::from(channel_count);
        if !interleaved.len().is_multiple_of(n) {
            return Err(PeakMipmapError::InterleavedLengthNotDivisible(
                interleaved.len(),
                channel_count,
            ));
        }
        let mut planar = vec![Vec::with_capacity(interleaved.len() / n); n];
        for frame in interleaved.chunks_exact(n) {
            for (c, &s) in frame.iter().enumerate() {
                planar[c].push(s);
            }
        }
        let refs: Vec<&[f32]> = planar.iter().map(Vec::as_slice).collect();
        Self::build_from_planar_f32(clip_id, sample_rate_hz, &refs)
    }

    pub fn clip_id(&self) -> &str {
        &self.clip_id
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn channel_count(&self) -> u16 {
        self.channel_count
    }

    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    pub fn available_levels(&self) -> BTreeSet<MipmapLodLevel> {
        self.layers.keys().copied().collect()
    }

    pub fn level_mask(&self) -> u8 {
        self.layers.keys().fold(0u8, |m, l| m | l.bit_mask())
    }

    pub fn layer(&self, level: MipmapLodLevel, channel: u16) -> Option<&ChannelMipmapLayer> {
        self.layers.get(&level)?.get(usize::from(channel))
    }

    pub fn bucket_count_by_level(&self) -> BTreeMap<MipmapLodLevel, u64> {
        self.layers
            .iter()
            .map(|(&l, v)| (l, v.first().map_or(0, |c| c.bucket_count() as u64)))
            .collect()
    }

    pub fn estimated_serialized_bytes(&self) -> u64 {
        let b: u64 = self
            .layers
            .values()
            .flat_map(|v| v.iter())
            .map(|l| l.bucket_count() as u64)
            .sum();
        HEADER_SERIALIZED_BYTES.saturating_add(b.saturating_mul(BUCKET_SERIALIZED_BYTES))
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut h = fnv1a64_bytes(FNV1A64_OFFSET_BASIS, self.clip_id.as_bytes());
        h = fnv1a64_u64(
            fnv1a64_u32(
                fnv1a64_u32(h, self.sample_rate_hz),
                u32::from(self.channel_count),
            ),
            self.total_frames,
        );
        for (&level, ch_layers) in &self.layers {
            h = fnv1a64_u32(h, level.samples_per_bucket());
            for layer in ch_layers {
                h = fnv1a64_u64(h, layer.digest_fnv1a64());
            }
        }
        h
    }

    pub fn validate_hierarchy(&self) -> Result<(), PeakMipmapError> {
        validate_audio_spec(self.sample_rate_hz, self.channel_count)?;
        if self.layers.is_empty() {
            return Err(PeakMipmapError::NoAvailableLodLevels);
        }
        for (&level, ch_layers) in &self.layers {
            if ch_layers.len() != usize::from(self.channel_count) {
                return Err(err_inv("声道层数量与声道数不一致"));
            }
            let exp = level.bucket_count_for_frames(self.total_frames);
            for layer in ch_layers {
                if layer.bucket_count() as u64 != exp || layer.covered_frames() != self.total_frames
                {
                    return Err(err_inv("层级桶数量或覆盖帧数与预期不一致"));
                }
            }
        }
        Ok(())
    }

    pub fn query_viewport_columns(
        &self,
        channel: u16,
        level: MipmapLodLevel,
        start_frame: u64,
        end_frame: u64,
        column_count: u32,
        clip_threshold: f32,
    ) -> Result<Vec<ViewportWaveformColumn>, PeakMipmapError> {
        if channel >= self.channel_count {
            return Err(PeakMipmapError::ChannelOutOfRange(
                channel,
                self.channel_count,
            ));
        }
        if column_count == 0 || end_frame <= start_frame {
            return Err(err_vp("视口像素列数必须大于 0 且终止帧大于起始帧"));
        }
        let layer = self
            .layer(level, channel)
            .ok_or(PeakMipmapError::NoAvailableLodLevels)?;
        let spb = u64::from(level.samples_per_bucket());
        let span = (end_frame - start_frame) as f64;
        let cols_f = f64::from(column_count);
        let mut out = Vec::with_capacity(column_count as usize);
        for px in 0..column_count {
            let f0 = (start_frame + ((f64::from(px) / cols_f) * span).floor() as u64)
                .min(self.total_frames);
            let f1 = (start_frame + ((f64::from(px + 1) / cols_f) * span).ceil() as u64)
                .min(self.total_frames);
            let mut col = ViewportWaveformColumn {
                pixel_index: px,
                min_peak: 0.0,
                max_peak: 0.0,
                rms: 0.0,
                clipped: false,
                source_bucket_count: 0,
            };
            if f0 < f1 {
                let b0 = (f0 / spb) as usize;
                let slice = layer.slice_buckets(b0, (f1.div_ceil(spb) as usize).max(b0 + 1));
                if !slice.is_empty() {
                    let m = PeakRmsBucket::merge_buckets(slice)?;
                    col.min_peak = m.min_peak;
                    col.max_peak = m.max_peak;
                    col.rms = m.rms;
                    col.clipped = m.is_clipped(clip_threshold);
                    col.source_bucket_count = slice.len() as u32;
                }
            }
            out.push(col);
        }
        Ok(out)
    }
}

fn validate_audio_spec(sample_rate_hz: u32, channel_count: u16) -> Result<(), PeakMipmapError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(PeakMipmapError::InvalidSampleRate(sample_rate_hz));
    }
    if channel_count == 0 || channel_count > MAX_SUPPORTED_CHANNELS {
        return Err(PeakMipmapError::InvalidChannelCount(channel_count));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFileFingerprint {
    pub clip_id: String,
    pub canonical_path: String,
    pub file_size_bytes: u64,
    pub modified_epoch_secs: u64,
    pub modified_subsec_nanos: u32,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub total_frames: u64,
    pub content_fnv1a64: u64,
    pub header_fnv1a64: u64,
}

impl SourceFileFingerprint {
    pub fn validate(&self) -> Result<(), PeakMipmapError> {
        if self.clip_id.trim().is_empty() {
            return Err(PeakMipmapError::EmptyClipId);
        }
        if self.canonical_path.trim().is_empty() {
            return Err(PeakMipmapError::InvalidFingerprint(
                "源文件路径不能为空".to_string(),
            ));
        }
        if self.modified_subsec_nanos >= 1_000_000_000 {
            return Err(PeakMipmapError::InvalidFingerprint(
                "修改时间纳秒部分非法".to_string(),
            ));
        }
        validate_audio_spec(self.sample_rate_hz, self.channel_count)?;
        if self.total_frames == 0 {
            return Err(PeakMipmapError::EmptyAudioSource);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheFormatVersion {
    pub major: u16,
    pub minor: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskCacheHeader {
    pub magic: [u8; 4],
    pub format_version: CacheFormatVersion,
    pub source_fingerprint: SourceFileFingerprint,
    pub level_mask: u8,
    pub serialized_bytes: u64,
    pub payload_fnv1a64: u64,
    pub built_at_epoch_secs: u64,
}

impl DiskCacheHeader {
    pub fn from_pyramid(
        source_fingerprint: SourceFileFingerprint,
        pyramid: &ClipPeakMipmapPyramid,
        built_at_epoch_secs: u64,
    ) -> Result<Self, PeakMipmapError> {
        source_fingerprint.validate()?;
        if source_fingerprint.clip_id != pyramid.clip_id()
            || source_fingerprint.sample_rate_hz != pyramid.sample_rate_hz()
            || source_fingerprint.channel_count != pyramid.channel_count()
            || source_fingerprint.total_frames != pyramid.total_frames()
        {
            return Err(PeakMipmapError::InvalidCacheHeader(
                "源文件指纹与金字塔元数据不一致".to_string(),
            ));
        }
        Ok(Self {
            magic: CACHE_MAGIC,
            format_version: CacheFormatVersion {
                major: CACHE_FORMAT_MAJOR,
                minor: CACHE_FORMAT_MINOR,
            },
            source_fingerprint,
            level_mask: pyramid.level_mask(),
            serialized_bytes: pyramid.estimated_serialized_bytes(),
            payload_fnv1a64: pyramid.digest_fnv1a64(),
            built_at_epoch_secs,
        })
    }

    pub fn available_levels(&self) -> BTreeSet<MipmapLodLevel> {
        MipmapLodLevel::all_levels()
            .into_iter()
            .filter(|l| (self.level_mask & l.bit_mask()) != 0)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheValidationPolicy {
    pub max_mtime_skew_secs: u64,
    pub max_cache_age_secs: Option<u64>,
    pub require_content_hash_match: bool,
    pub require_full_level_mask: bool,
}

impl Default for CacheValidationPolicy {
    fn default() -> Self {
        Self {
            max_mtime_skew_secs: 2,
            max_cache_age_secs: None,
            require_content_hash_match: true,
            require_full_level_mask: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CacheInvalidationReason {
    MagicMismatch,
    FormatVersionIncompatible(u16, u16),
    FileSizeChanged(u64, u64),
    ModifiedTimestampChanged(u64, u64),
    AudioSpecChanged,
    HeaderHashChanged,
    ContentHashChanged,
    PayloadChecksumCorrupted { expected: u64, actual: u64 },
    MissingRequiredLevels(u8, u8),
    CacheExpired(u64, u64),
    CacheEntryMissing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheStatus {
    Valid,
    Stale,
    Corrupted,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheValidationReport {
    pub clip_id: String,
    pub status: CacheStatus,
    pub reasons: Vec<CacheInvalidationReason>,
    pub reusable_levels: BTreeSet<MipmapLodLevel>,
    pub estimated_rebuild_frames: u64,
}

pub fn validate_disk_cache_header(
    header: &DiskCacheHeader,
    src: &SourceFileFingerprint,
    actual_payload_hash: u64,
    now_secs: u64,
    policy: &CacheValidationPolicy,
) -> Result<CacheValidationReport, PeakMipmapError> {
    src.validate()?;
    let mut reasons = Vec::new();
    let mut corrupted = false;
    if header.magic != CACHE_MAGIC {
        corrupted = true;
        reasons.push(CacheInvalidationReason::MagicMismatch);
    }
    if header.format_version.major != CACHE_FORMAT_MAJOR {
        corrupted = true;
        reasons.push(CacheInvalidationReason::FormatVersionIncompatible(
            header.format_version.major,
            CACHE_FORMAT_MAJOR,
        ));
    }
    if actual_payload_hash != header.payload_fnv1a64 {
        corrupted = true;
        reasons.push(CacheInvalidationReason::PayloadChecksumCorrupted {
            expected: header.payload_fnv1a64,
            actual: actual_payload_hash,
        });
    }
    let c = &header.source_fingerprint;
    if c.file_size_bytes != src.file_size_bytes {
        reasons.push(CacheInvalidationReason::FileSizeChanged(
            c.file_size_bytes,
            src.file_size_bytes,
        ));
    }
    if c.modified_epoch_secs.abs_diff(src.modified_epoch_secs) > policy.max_mtime_skew_secs {
        reasons.push(CacheInvalidationReason::ModifiedTimestampChanged(
            c.modified_epoch_secs,
            src.modified_epoch_secs,
        ));
    }
    if c.sample_rate_hz != src.sample_rate_hz
        || c.channel_count != src.channel_count
        || c.total_frames != src.total_frames
    {
        reasons.push(CacheInvalidationReason::AudioSpecChanged);
    }
    if c.header_fnv1a64 != src.header_fnv1a64 {
        reasons.push(CacheInvalidationReason::HeaderHashChanged);
    }
    if policy.require_content_hash_match && c.content_fnv1a64 != src.content_fnv1a64 {
        reasons.push(CacheInvalidationReason::ContentHashChanged);
    }
    let full = MipmapLodLevel::full_level_mask();
    if policy.require_full_level_mask && (header.level_mask & full) != full {
        reasons.push(CacheInvalidationReason::MissingRequiredLevels(
            header.level_mask,
            full,
        ));
    }
    if let Some(max_age) = policy.max_cache_age_secs {
        let age = now_secs.saturating_sub(header.built_at_epoch_secs);
        if age > max_age {
            reasons.push(CacheInvalidationReason::CacheExpired(age, max_age));
        }
    }
    let status = if corrupted {
        CacheStatus::Corrupted
    } else if reasons.is_empty() {
        CacheStatus::Valid
    } else {
        CacheStatus::Stale
    };
    Ok(CacheValidationReport {
        clip_id: src.clip_id.clone(),
        status,
        reasons,
        reusable_levels: if status == CacheStatus::Valid {
            header.available_levels()
        } else {
            BTreeSet::new()
        },
        estimated_rebuild_frames: if status == CacheStatus::Valid {
            0
        } else {
            src.total_frames
        },
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskCacheEntry {
    pub header: DiskCacheHeader,
    pub actual_payload_fnv1a64: u64,
    pub last_access_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DiskCacheTelemetry {
    pub entry_count: usize,
    pub used_bytes: u64,
    pub max_bytes: u64,
    pub hit_count: u64,
    pub miss_count: u64,
    pub stale_count: u64,
    pub corrupted_count: u64,
    pub evicted_count: u64,
}

#[derive(Debug, Clone)]
pub struct DiskCacheStoreSpec {
    max_disk_bytes: u64,
    used_bytes: u64,
    policy: CacheValidationPolicy,
    entries: BTreeMap<String, DiskCacheEntry>,
    telemetry: DiskCacheTelemetry,
}

impl DiskCacheStoreSpec {
    pub fn new(
        max_disk_bytes: u64,
        policy: CacheValidationPolicy,
    ) -> Result<Self, PeakMipmapError> {
        if max_disk_bytes < HEADER_SERIALIZED_BYTES {
            return Err(err_cfg("磁盘缓存总预算不足以容纳单个缓存头"));
        }
        Ok(Self {
            max_disk_bytes,
            used_bytes: 0,
            policy,
            entries: BTreeMap::new(),
            telemetry: DiskCacheTelemetry {
                max_bytes: max_disk_bytes,
                ..DiskCacheTelemetry::default()
            },
        })
    }

    pub fn put_entry(
        &mut self,
        header: DiskCacheHeader,
        payload_hash: u64,
        tick: u64,
    ) -> Result<Vec<String>, PeakMipmapError> {
        header.source_fingerprint.validate()?;
        let req = header.serialized_bytes;
        if req > self.max_disk_bytes {
            return Err(PeakMipmapError::CacheCapacityExceeded(
                req,
                self.max_disk_bytes,
            ));
        }
        let clip_id = header.source_fingerprint.clip_id.clone();
        if let Some(old) = self.entries.remove(&clip_id) {
            self.used_bytes = self.used_bytes.saturating_sub(old.header.serialized_bytes);
        }
        let mut evicted = Vec::new();
        while self.used_bytes.saturating_add(req) > self.max_disk_bytes {
            let Some(victim) = self
                .entries
                .iter()
                .min_by_key(|(k, e)| (e.last_access_tick, (*k).as_str()))
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some(rm) = self.entries.remove(&victim) {
                self.used_bytes = self.used_bytes.saturating_sub(rm.header.serialized_bytes);
                self.telemetry.evicted_count = self.telemetry.evicted_count.saturating_add(1);
                evicted.push(victim);
            }
        }
        self.used_bytes = self.used_bytes.saturating_add(req);
        self.entries.insert(
            clip_id,
            DiskCacheEntry {
                header,
                actual_payload_fnv1a64: payload_hash,
                last_access_tick: tick,
            },
        );
        self.sync_telemetry();
        Ok(evicted)
    }

    pub fn validate_clip(
        &mut self,
        src: &SourceFileFingerprint,
        now_secs: u64,
        tick: u64,
    ) -> Result<CacheValidationReport, PeakMipmapError> {
        src.validate()?;
        let Some(entry) = self.entries.get_mut(&src.clip_id) else {
            self.telemetry.miss_count = self.telemetry.miss_count.saturating_add(1);
            return Ok(CacheValidationReport {
                clip_id: src.clip_id.clone(),
                status: CacheStatus::Missing,
                reasons: vec![CacheInvalidationReason::CacheEntryMissing],
                reusable_levels: BTreeSet::new(),
                estimated_rebuild_frames: src.total_frames,
            });
        };
        let rep = validate_disk_cache_header(
            &entry.header,
            src,
            entry.actual_payload_fnv1a64,
            now_secs,
            &self.policy,
        )?;
        match rep.status {
            CacheStatus::Valid => {
                entry.last_access_tick = tick;
                self.telemetry.hit_count = self.telemetry.hit_count.saturating_add(1);
            }
            CacheStatus::Stale => {
                self.telemetry.stale_count = self.telemetry.stale_count.saturating_add(1)
            }
            CacheStatus::Corrupted => {
                self.telemetry.corrupted_count = self.telemetry.corrupted_count.saturating_add(1)
            }
            CacheStatus::Missing => {
                self.telemetry.miss_count = self.telemetry.miss_count.saturating_add(1)
            }
        }
        Ok(rep)
    }

    pub fn invalidate_clip(&mut self, clip_id: &str) -> bool {
        if let Some(rm) = self.entries.remove(clip_id) {
            self.used_bytes = self.used_bytes.saturating_sub(rm.header.serialized_bytes);
            self.sync_telemetry();
            true
        } else {
            false
        }
    }

    pub fn entry(&self, clip_id: &str) -> Option<&DiskCacheEntry> {
        self.entries.get(clip_id)
    }

    pub fn telemetry(&self) -> DiskCacheTelemetry {
        self.telemetry
    }

    fn sync_telemetry(&mut self) {
        self.telemetry.entry_count = self.entries.len();
        self.telemetry.used_bytes = self.used_bytes;
        self.telemetry.max_bytes = self.max_disk_bytes;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LodFallbackStrategy {
    PreferFiner,
    PreferCoarser,
    NearestByRatio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveformRenderMode {
    RawPcmDirect,
    MipmapLod(MipmapLodLevel),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewportQuery {
    pub viewport_start_frame: u64,
    pub viewport_end_frame: u64,
    pub viewport_width_px: u32,
    pub device_pixel_ratio: f32,
    pub previous_level: Option<MipmapLodLevel>,
}

impl ViewportQuery {
    pub fn validate(&self) -> Result<(), PeakMipmapError> {
        if self.viewport_end_frame <= self.viewport_start_frame || self.viewport_width_px == 0 {
            return Err(err_vp("视口帧区间或像素宽度非法"));
        }
        if !self.device_pixel_ratio.is_finite()
            || self.device_pixel_ratio < 0.5
            || self.device_pixel_ratio > 8.0
        {
            return Err(err_vp("设备像素比必须位于 0.5..=8.0"));
        }
        Ok(())
    }

    pub fn effective_samples_per_pixel(&self, use_physical_pixels: bool) -> f64 {
        let base = f64::from(self.viewport_width_px);
        let w = if use_physical_pixels {
            (base * f64::from(self.device_pixel_ratio)).max(1.0)
        } else {
            base
        };
        ((self.viewport_end_frame - self.viewport_start_frame) as f64) / w
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewportLodPolicy {
    pub raw_pcm_spp_threshold: f64,
    pub min_buckets_per_pixel: f64,
    pub hysteresis_ratio: f64,
    pub use_physical_pixels: bool,
    pub fallback_strategy: LodFallbackStrategy,
}

impl Default for ViewportLodPolicy {
    fn default() -> Self {
        Self {
            raw_pcm_spp_threshold: 64.0,
            min_buckets_per_pixel: 1.0,
            hysteresis_ratio: 0.15,
            use_physical_pixels: true,
            fallback_strategy: LodFallbackStrategy::PreferFiner,
        }
    }
}

impl ViewportLodPolicy {
    pub fn validate(&self) -> Result<(), PeakMipmapError> {
        if !self.raw_pcm_spp_threshold.is_finite() || self.raw_pcm_spp_threshold <= 0.0 {
            return Err(err_cfg("直绘原始采样阈值必须为正有限数"));
        }
        if !self.min_buckets_per_pixel.is_finite() || self.min_buckets_per_pixel <= 0.0 {
            return Err(err_cfg("每像素最小桶数必须为正有限数"));
        }
        if !self.hysteresis_ratio.is_finite()
            || self.hysteresis_ratio < 0.0
            || self.hysteresis_ratio >= 0.5
        {
            return Err(err_cfg("缩放滞回比例必须位于 [0.0, 0.5)"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewportLodSelection {
    pub effective_spp: f64,
    pub ideal_mode: WaveformRenderMode,
    pub selected_mode: WaveformRenderMode,
    pub buckets_per_pixel: f64,
    pub used_hysteresis: bool,
    pub used_fallback: bool,
}

pub fn select_viewport_lod(
    query: &ViewportQuery,
    policy: &ViewportLodPolicy,
    available_levels: &BTreeSet<MipmapLodLevel>,
) -> Result<ViewportLodSelection, PeakMipmapError> {
    query.validate()?;
    policy.validate()?;
    let spp = query.effective_samples_per_pixel(policy.use_physical_pixels);
    if spp < policy.raw_pcm_spp_threshold {
        return Ok(ViewportLodSelection {
            effective_spp: spp,
            ideal_mode: WaveformRenderMode::RawPcmDirect,
            selected_mode: WaveformRenderMode::RawPcmDirect,
            buckets_per_pixel: spp,
            used_hysteresis: false,
            used_fallback: false,
        });
    }
    let target_spb = spp / policy.min_buckets_per_pixel;
    let mut ideal = MipmapLodLevel::L0Samples64;
    for level in MipmapLodLevel::all_levels() {
        if f64::from(level.samples_per_bucket()) <= target_spb {
            ideal = level;
        }
    }
    let mut chosen = ideal;
    let mut used_hysteresis = false;
    if let Some(prev) = query.previous_level
        && prev != ideal
        && available_levels.contains(&prev)
    {
        let p = f64::from(prev.samples_per_bucket());
        if target_spb >= p * (1.0 - policy.hysteresis_ratio)
            && target_spb <= p * 4.0 * (1.0 + policy.hysteresis_ratio)
        {
            chosen = prev;
            used_hysteresis = true;
        }
    }
    let (final_level, used_fallback) = if available_levels.contains(&chosen) {
        (chosen, false)
    } else {
        (
            resolve_fallback_level(chosen, available_levels, policy.fallback_strategy)?,
            true,
        )
    };
    Ok(ViewportLodSelection {
        effective_spp: spp,
        ideal_mode: WaveformRenderMode::MipmapLod(ideal),
        selected_mode: WaveformRenderMode::MipmapLod(final_level),
        buckets_per_pixel: spp / f64::from(final_level.samples_per_bucket()),
        used_hysteresis,
        used_fallback,
    })
}

fn resolve_fallback_level(
    target: MipmapLodLevel,
    available: &BTreeSet<MipmapLodLevel>,
    strategy: LodFallbackStrategy,
) -> Result<MipmapLodLevel, PeakMipmapError> {
    let finer = available.iter().copied().rev().find(|&l| l < target);
    let coarser = available.iter().copied().find(|&l| l > target);
    match strategy {
        LodFallbackStrategy::PreferFiner => finer.or(coarser),
        LodFallbackStrategy::PreferCoarser => coarser.or(finer),
        LodFallbackStrategy::NearestByRatio => available.iter().copied().min_by_key(|l| {
            (
                l.level_index().abs_diff(target.level_index()),
                l.level_index(),
            )
        }),
    }
    .ok_or(PeakMipmapError::NoAvailableLodLevels)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BuildPriority {
    VisibleViewportUrgent = 0,
    SelectedTrack = 1,
    NearPlayheadPrefetch = 2,
    BackgroundProject = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliceJobState {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl SliceJobState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Queued => "排队等待",
            Self::Running => "正在生成",
            Self::Completed => "已完成",
            Self::Failed => "失败终止",
            Self::Cancelled => "已取消",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildSliceTask {
    pub task_id: u64,
    pub clip_id: String,
    pub slice_index: u32,
    pub start_frame: u64,
    pub end_frame: u64,
    pub priority: BuildPriority,
    pub state: SliceJobState,
    pub retry_count: u8,
    pub enqueued_tick: u64,
    pub last_updated_tick: u64,
    pub last_error_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThrottleBudgetConfig {
    pub slice_frames: u64,
    pub max_concurrent_jobs: usize,
    pub max_frames_per_tick: u64,
    pub max_io_bytes_per_tick: u64,
    pub io_bytes_per_frame_estimate: u64,
    pub playback_active_budget_scale: f32,
    pub max_retries: u8,
}

impl Default for ThrottleBudgetConfig {
    fn default() -> Self {
        Self {
            slice_frames: 65_536,
            max_concurrent_jobs: 4,
            max_frames_per_tick: 262_144,
            max_io_bytes_per_tick: 4 * 1024 * 1024,
            io_bytes_per_frame_estimate: 8,
            playback_active_budget_scale: 0.25,
            max_retries: 2,
        }
    }
}

impl ThrottleBudgetConfig {
    pub fn validate(&self) -> Result<(), PeakMipmapError> {
        if self.slice_frames < 16_384 || !self.slice_frames.is_multiple_of(16_384) {
            return Err(err_cfg("后台切片帧数必须为 16384 的正整数倍"));
        }
        if self.max_concurrent_jobs == 0 || self.max_frames_per_tick < self.slice_frames {
            return Err(err_cfg("并发上限或单周期帧预算非法"));
        }
        if self.io_bytes_per_frame_estimate == 0
            || self.max_io_bytes_per_tick < self.slice_frames * self.io_bytes_per_frame_estimate
        {
            return Err(err_cfg("单周期磁盘 I/O 预算不足以容纳单个切片"));
        }
        if !self.playback_active_budget_scale.is_finite()
            || self.playback_active_budget_scale <= 0.0
            || self.playback_active_budget_scale > 1.0
        {
            return Err(err_cfg("播放态限流缩放系数必须位于 (0.0, 1.0]"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchBatchReport {
    pub tick: u64,
    pub playback_active: bool,
    pub dispatched_task_ids: Vec<u64>,
    pub dispatched_frames: u64,
    pub estimated_io_bytes: u64,
    pub throttled_by_concurrency: bool,
    pub throttled_by_frame_budget: bool,
    pub throttled_by_io_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SchedulerTelemetry {
    pub total_enqueued: u64,
    pub total_dispatched: u64,
    pub total_completed: u64,
    pub total_failed: u64,
    pub total_cancelled: u64,
    pub total_retries: u64,
    pub active_running: usize,
    pub active_queued: usize,
}

#[derive(Debug, Clone)]
pub struct AsyncSliceBuildScheduler {
    config: ThrottleBudgetConfig,
    next_task_id: u64,
    tasks: BTreeMap<u64, BuildSliceTask>,
    telemetry: SchedulerTelemetry,
}

impl AsyncSliceBuildScheduler {
    pub fn new(config: ThrottleBudgetConfig) -> Result<Self, PeakMipmapError> {
        config.validate()?;
        Ok(Self {
            config,
            next_task_id: 1,
            tasks: BTreeMap::new(),
            telemetry: SchedulerTelemetry::default(),
        })
    }

    pub fn config(&self) -> &ThrottleBudgetConfig {
        &self.config
    }

    pub fn enqueue_clip_build(
        &mut self,
        clip_id: &str,
        total_frames: u64,
        priority: BuildPriority,
        now_tick: u64,
    ) -> Result<Vec<u64>, PeakMipmapError> {
        if clip_id.trim().is_empty() {
            return Err(PeakMipmapError::EmptyClipId);
        }
        if total_frames == 0 {
            return Err(PeakMipmapError::EmptyAudioSource);
        }
        let slice_len = self.config.slice_frames;
        let count = total_frames.div_ceil(slice_len);
        let mut ids = Vec::with_capacity(count as usize);
        for idx in 0..count {
            let start = idx * slice_len;
            let id = self.next_task_id;
            self.next_task_id = self.next_task_id.saturating_add(1);
            self.tasks.insert(
                id,
                BuildSliceTask {
                    task_id: id,
                    clip_id: clip_id.to_string(),
                    slice_index: idx as u32,
                    start_frame: start,
                    end_frame: (start + slice_len).min(total_frames),
                    priority,
                    state: SliceJobState::Queued,
                    retry_count: 0,
                    enqueued_tick: now_tick,
                    last_updated_tick: now_tick,
                    last_error_zh: None,
                },
            );
            ids.push(id);
        }
        self.telemetry.total_enqueued = self.telemetry.total_enqueued.saturating_add(count);
        self.sync_active_counts();
        Ok(ids)
    }

    pub fn promote_clip_priority(&mut self, clip_id: &str, new_priority: BuildPriority) -> usize {
        let mut n = 0;
        for t in self.tasks.values_mut() {
            if t.clip_id == clip_id && t.state == SliceJobState::Queued && new_priority < t.priority
            {
                t.priority = new_priority;
                n += 1;
            }
        }
        n
    }

    pub fn cancel_clip_jobs(&mut self, clip_id: &str) -> usize {
        let mut n = 0;
        for t in self.tasks.values_mut() {
            if t.clip_id == clip_id
                && matches!(t.state, SliceJobState::Queued | SliceJobState::Running)
            {
                t.state = SliceJobState::Cancelled;
                n += 1;
            }
        }
        self.telemetry.total_cancelled = self.telemetry.total_cancelled.saturating_add(n as u64);
        self.sync_active_counts();
        n
    }

    pub fn dispatch_next_batch(
        &mut self,
        now_tick: u64,
        playback_active: bool,
    ) -> DispatchBatchReport {
        let scale = if playback_active {
            f64::from(self.config.playback_active_budget_scale)
        } else {
            1.0
        };
        let max_conc = ((self.config.max_concurrent_jobs as f64) * scale)
            .floor()
            .max(1.0) as usize;
        let max_frames = ((self.config.max_frames_per_tick as f64) * scale)
            .floor()
            .max(self.config.slice_frames as f64) as u64;
        let min_io = self
            .config
            .slice_frames
            .saturating_mul(self.config.io_bytes_per_frame_estimate);
        let max_io = ((self.config.max_io_bytes_per_tick as f64) * scale)
            .floor()
            .max(min_io as f64) as u64;
        let mut running = self
            .tasks
            .values()
            .filter(|t| t.state == SliceJobState::Running)
            .count();
        let mut cands: Vec<_> = self
            .tasks
            .values()
            .filter(|t| t.state == SliceJobState::Queued)
            .map(|t| (t.priority, t.enqueued_tick, t.slice_index, t.task_id))
            .collect();
        cands.sort();
        let (mut ids, mut used_f, mut used_io) = (Vec::new(), 0u64, 0u64);
        let (mut tc, mut tf, mut ti) = (false, false, false);
        for (_, _, _, tid) in cands {
            if running >= max_conc {
                tc = true;
                break;
            }
            let Some(task) = self.tasks.get(&tid) else {
                continue;
            };
            let f = task.end_frame.saturating_sub(task.start_frame);
            let io = f.saturating_mul(self.config.io_bytes_per_frame_estimate);
            if used_f.saturating_add(f) > max_frames {
                tf = true;
                continue;
            }
            if used_io.saturating_add(io) > max_io {
                ti = true;
                continue;
            }
            if let Some(tm) = self.tasks.get_mut(&tid) {
                tm.state = SliceJobState::Running;
                tm.last_updated_tick = now_tick;
                ids.push(tid);
                running += 1;
                used_f = used_f.saturating_add(f);
                used_io = used_io.saturating_add(io);
            }
        }
        self.telemetry.total_dispatched = self
            .telemetry
            .total_dispatched
            .saturating_add(ids.len() as u64);
        self.sync_active_counts();
        DispatchBatchReport {
            tick: now_tick,
            playback_active,
            dispatched_task_ids: ids,
            dispatched_frames: used_f,
            estimated_io_bytes: used_io,
            throttled_by_concurrency: tc,
            throttled_by_frame_budget: tf,
            throttled_by_io_budget: ti,
        }
    }

    pub fn complete_slice(&mut self, task_id: u64, now_tick: u64) -> Result<(), PeakMipmapError> {
        let task = self
            .tasks
            .get_mut(&task_id)
            .ok_or(PeakMipmapError::TaskNotFound(task_id))?;
        if task.state != SliceJobState::Running {
            return Err(PeakMipmapError::InvalidTaskStateTransition(
                task_id,
                task.state.label_zh().to_string(),
                SliceJobState::Completed.label_zh().to_string(),
            ));
        }
        task.state = SliceJobState::Completed;
        task.last_updated_tick = now_tick;
        self.telemetry.total_completed = self.telemetry.total_completed.saturating_add(1);
        self.sync_active_counts();
        Ok(())
    }

    pub fn fail_slice(
        &mut self,
        task_id: u64,
        reason_zh: &str,
        now_tick: u64,
    ) -> Result<SliceJobState, PeakMipmapError> {
        let max_retries = self.config.max_retries;
        let task = self
            .tasks
            .get_mut(&task_id)
            .ok_or(PeakMipmapError::TaskNotFound(task_id))?;
        if task.state != SliceJobState::Running {
            return Err(PeakMipmapError::InvalidTaskStateTransition(
                task_id,
                task.state.label_zh().to_string(),
                SliceJobState::Failed.label_zh().to_string(),
            ));
        }
        task.last_error_zh = Some(reason_zh.to_string());
        task.last_updated_tick = now_tick;
        let next = if task.retry_count < max_retries {
            task.retry_count = task.retry_count.saturating_add(1);
            task.state = SliceJobState::Queued;
            self.telemetry.total_retries = self.telemetry.total_retries.saturating_add(1);
            SliceJobState::Queued
        } else {
            task.state = SliceJobState::Failed;
            self.telemetry.total_failed = self.telemetry.total_failed.saturating_add(1);
            SliceJobState::Failed
        };
        self.sync_active_counts();
        Ok(next)
    }

    pub fn task(&self, task_id: u64) -> Option<&BuildSliceTask> {
        self.tasks.get(&task_id)
    }

    pub fn telemetry(&self) -> SchedulerTelemetry {
        self.telemetry
    }

    fn sync_active_counts(&mut self) {
        self.telemetry.active_running = self
            .tasks
            .values()
            .filter(|t| t.state == SliceJobState::Running)
            .count();
        self.telemetry.active_queued = self
            .tasks
            .values()
            .filter(|t| t.state == SliceJobState::Queued)
            .count();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditEventKind {
    PyramidRegistered,
    CacheValidated,
    CacheEvicted,
    SlicesEnqueued,
    BatchDispatched,
    SliceCompleted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub tick: u64,
    pub kind: AuditEventKind,
    pub clip_id: String,
    pub detail_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeakMipmapTelemetry {
    pub loaded_pyramid_count: usize,
    pub cache: DiskCacheTelemetry,
    pub scheduler: SchedulerTelemetry,
    pub audit_record_count: usize,
}

#[derive(Debug, Clone)]
pub struct PeakMipmapSpecEngine {
    pyramids: BTreeMap<String, ClipPeakMipmapPyramid>,
    cache_store: DiskCacheStoreSpec,
    lod_policy: ViewportLodPolicy,
    scheduler: AsyncSliceBuildScheduler,
    audit_log: VecDeque<AuditRecord>,
}

impl PeakMipmapSpecEngine {
    pub fn new(
        max_disk_bytes: u64,
        cache_policy: CacheValidationPolicy,
        lod_policy: ViewportLodPolicy,
        throttle_config: ThrottleBudgetConfig,
    ) -> Result<Self, PeakMipmapError> {
        lod_policy.validate()?;
        Ok(Self {
            pyramids: BTreeMap::new(),
            cache_store: DiskCacheStoreSpec::new(max_disk_bytes, cache_policy)?,
            lod_policy,
            scheduler: AsyncSliceBuildScheduler::new(throttle_config)?,
            audit_log: VecDeque::new(),
        })
    }

    pub fn register_clip_pyramid(
        &mut self,
        source_fingerprint: SourceFileFingerprint,
        pyramid: ClipPeakMipmapPyramid,
        now_epoch_secs: u64,
        now_tick: u64,
    ) -> Result<Vec<String>, PeakMipmapError> {
        pyramid.validate_hierarchy()?;
        let header = DiskCacheHeader::from_pyramid(source_fingerprint, &pyramid, now_epoch_secs)?;
        let clip_id = pyramid.clip_id().to_string();
        let digest = header.payload_fnv1a64;
        let evicted = self.cache_store.put_entry(header, digest, now_tick)?;
        for victim in &evicted {
            self.push_audit(
                now_tick,
                AuditEventKind::CacheEvicted,
                victim,
                "LRU 淘汰".to_string(),
            );
        }
        self.pyramids.insert(clip_id.clone(), pyramid);
        self.push_audit(
            now_tick,
            AuditEventKind::PyramidRegistered,
            &clip_id,
            "已注册金字塔并写入缓存".to_string(),
        );
        Ok(evicted)
    }

    pub fn validate_or_schedule_rebuild(
        &mut self,
        src: &SourceFileFingerprint,
        now_secs: u64,
        tick: u64,
        priority: BuildPriority,
    ) -> Result<(CacheValidationReport, Vec<u64>), PeakMipmapError> {
        let rep = self.cache_store.validate_clip(src, now_secs, tick)?;
        self.push_audit(
            tick,
            AuditEventKind::CacheValidated,
            &src.clip_id,
            format!("校验：{:?}", rep.status),
        );
        if rep.status == CacheStatus::Valid {
            return Ok((rep, Vec::new()));
        }
        self.cache_store.invalidate_clip(&src.clip_id);
        let ids =
            self.scheduler
                .enqueue_clip_build(&src.clip_id, src.total_frames, priority, tick)?;
        self.push_audit(
            tick,
            AuditEventKind::SlicesEnqueued,
            &src.clip_id,
            format!("调度 {} 切片", ids.len()),
        );
        Ok((rep, ids))
    }

    pub fn query_clip_viewport_columns(
        &self,
        clip_id: &str,
        channel: u16,
        query: &ViewportQuery,
        clip_threshold: f32,
    ) -> Result<(ViewportLodSelection, Vec<ViewportWaveformColumn>), PeakMipmapError> {
        let p = self
            .pyramids
            .get(clip_id)
            .ok_or_else(|| PeakMipmapError::ClipNotFound(clip_id.to_string()))?;
        let sel = select_viewport_lod(query, &self.lod_policy, &p.available_levels())?;
        let lvl = match sel.selected_mode {
            WaveformRenderMode::RawPcmDirect => MipmapLodLevel::L0Samples64,
            WaveformRenderMode::MipmapLod(l) => l,
        };
        let cols = p.query_viewport_columns(
            channel,
            lvl,
            query.viewport_start_frame,
            query.viewport_end_frame,
            query.viewport_width_px,
            clip_threshold,
        )?;
        Ok((sel, cols))
    }

    pub fn dispatch_background_slices(
        &mut self,
        tick: u64,
        playback_active: bool,
    ) -> DispatchBatchReport {
        let rep = self.scheduler.dispatch_next_batch(tick, playback_active);
        if !rep.dispatched_task_ids.is_empty() {
            self.push_audit(
                tick,
                AuditEventKind::BatchDispatched,
                "*",
                format!("派发 {} 切片", rep.dispatched_task_ids.len()),
            );
        }
        rep
    }

    pub fn complete_background_slice(
        &mut self,
        task_id: u64,
        tick: u64,
    ) -> Result<(), PeakMipmapError> {
        let cid = self
            .scheduler
            .task(task_id)
            .map(|t| t.clip_id.clone())
            .ok_or(PeakMipmapError::TaskNotFound(task_id))?;
        self.scheduler.complete_slice(task_id, tick)?;
        self.push_audit(
            tick,
            AuditEventKind::SliceCompleted,
            &cid,
            format!("完成切片 {}", task_id),
        );
        Ok(())
    }

    pub fn telemetry_snapshot(&self) -> PeakMipmapTelemetry {
        PeakMipmapTelemetry {
            loaded_pyramid_count: self.pyramids.len(),
            cache: self.cache_store.telemetry(),
            scheduler: self.scheduler.telemetry(),
            audit_record_count: self.audit_log.len(),
        }
    }

    pub fn validate_invariants(&self) -> Result<(), PeakMipmapError> {
        self.lod_policy.validate()?;
        self.scheduler.config().validate()?;
        let tel = self.cache_store.telemetry();
        if tel.used_bytes > tel.max_bytes {
            return Err(err_inv("磁盘缓存已用空间超过上限"));
        }
        for (cid, p) in &self.pyramids {
            if p.clip_id() != cid {
                return Err(err_inv("索引键与金字塔标识不一致"));
            }
            p.validate_hierarchy()?;
            if let Some(e) = self.cache_store.entry(cid)
                && e.header.payload_fnv1a64 != p.digest_fnv1a64()
            {
                return Err(err_inv("磁盘缓存摘要与内存金字塔不一致"));
            }
        }
        Ok(())
    }

    fn push_audit(&mut self, tick: u64, kind: AuditEventKind, clip_id: &str, detail_zh: String) {
        if self.audit_log.len() >= MAX_AUDIT_RECORDS {
            self.audit_log.pop_front();
        }
        self.audit_log.push_back(AuditRecord {
            tick,
            kind,
            clip_id: clip_id.to_string(),
            detail_zh,
        });
    }
}

#[cfg(test)]
mod tests;
