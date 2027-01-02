use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MANIFEST_HEADER: &str = "TIMELINE_FILMSTRIP_CACHE_V1";
const BPS_SCALE: u32 = 10_000;
const US_PER_SEC: u64 = 1_000_000;

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn fnv1a_str(hash: u64, value: &str) -> u64 {
    let with_len = fnv1a_u64(hash, value.len() as u64);
    fnv1a_update(with_len, value.as_bytes())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilmstripError {
    InvalidDimension {
        width: u32,
        height: u32,
    },
    InvalidFrameRate {
        num: u32,
        den: u32,
    },
    InvalidTimeRange {
        start_us: u64,
        end_us: u64,
    },
    InvalidSpeed {
        num: i64,
        den: u32,
    },
    InvalidZoomConfig {
        reason: &'static str,
    },
    InvalidBudgetConfig {
        reason: &'static str,
    },
    InvalidSchedulerConfig {
        reason: &'static str,
    },
    InvalidKeyframeIndex {
        frame: u64,
        total_frames: u64,
    },
    DuplicateMedia {
        media_id: u64,
    },
    DuplicateClip {
        clip_id: u64,
    },
    MediaNotFound {
        media_id: u64,
    },
    ClipNotFound {
        clip_id: u64,
    },
    CacheBudgetExceeded {
        requested_bytes: u64,
        max_bytes: u64,
    },
    EntryTooLarge {
        entry_bytes: u64,
        max_bytes: u64,
    },
    ChecksumMismatch {
        recorded: u64,
        computed: u64,
    },
    InvalidManifestFormat {
        reason: &'static str,
    },
}

impl fmt::Display for FilmstripError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDimension { width, height } => {
                write!(
                    f,
                    "缩略图尺寸非法：{}x{}（宽高均须大于零且不超过 4096）",
                    width, height
                )
            }
            Self::InvalidFrameRate { num, den } => {
                write!(f, "视频帧率非法：{}/{}（分子与分母均须大于零）", num, den)
            }
            Self::InvalidTimeRange { start_us, end_us } => {
                write!(
                    f,
                    "时间范围非法：起点 {} 微秒须严格小于终点 {} 微秒",
                    start_us, end_us
                )
            }
            Self::InvalidSpeed { num, den } => {
                write!(
                    f,
                    "播放速率非法：{}/{}（分子不能为零且分母须大于零）",
                    num, den
                )
            }
            Self::InvalidZoomConfig { reason } => {
                write!(f, "缩放采样配置非法：{}", reason)
            }
            Self::InvalidBudgetConfig { reason } => {
                write!(f, "缓存预算配置非法：{}", reason)
            }
            Self::InvalidSchedulerConfig { reason } => {
                write!(f, "解码调度配置非法：{}", reason)
            }
            Self::InvalidKeyframeIndex {
                frame,
                total_frames,
            } => {
                write!(
                    f,
                    "关键帧索引越界：帧 {} 超出总帧数 {}",
                    frame, total_frames
                )
            }
            Self::DuplicateMedia { media_id } => {
                write!(f, "视频素材标识重复：{}", media_id)
            }
            Self::DuplicateClip { clip_id } => {
                write!(f, "视频片段标识重复：{}", clip_id)
            }
            Self::MediaNotFound { media_id } => {
                write!(f, "未找到视频素材：{}", media_id)
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "未找到视频片段：{}", clip_id)
            }
            Self::CacheBudgetExceeded {
                requested_bytes,
                max_bytes,
            } => {
                write!(
                    f,
                    "缓存预算不足：需要 {} 字节，上限 {} 字节",
                    requested_bytes, max_bytes
                )
            }
            Self::EntryTooLarge {
                entry_bytes,
                max_bytes,
            } => {
                write!(
                    f,
                    "单帧缩略图体积超限：{} 字节超出上限 {} 字节",
                    entry_bytes, max_bytes
                )
            }
            Self::ChecksumMismatch { recorded, computed } => {
                write!(
                    f,
                    "校验和不匹配：记录值 {:#018x}，实际值 {:#018x}",
                    recorded, computed
                )
            }
            Self::InvalidManifestFormat { reason } => {
                write!(f, "缓存清单格式非法：{}", reason)
            }
        }
    }
}

impl std::error::Error for FilmstripError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MediaId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FrameIndex(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRate {
    pub num: u32,
    pub den: u32,
    pub drop_frame: bool,
}

impl FrameRate {
    pub fn new(num: u32, den: u32, drop_frame: bool) -> Result<Self, FilmstripError> {
        if num == 0 || den == 0 {
            return Err(FilmstripError::InvalidFrameRate { num, den });
        }
        Ok(Self {
            num,
            den,
            drop_frame,
        })
    }

    pub fn fps_24() -> Self {
        Self {
            num: 24,
            den: 1,
            drop_frame: false,
        }
    }

    pub fn fps_23_976() -> Self {
        Self {
            num: 24_000,
            den: 1_001,
            drop_frame: false,
        }
    }

    pub fn fps_25() -> Self {
        Self {
            num: 25,
            den: 1,
            drop_frame: false,
        }
    }

    pub fn fps_29_97_df() -> Self {
        Self {
            num: 30_000,
            den: 1_001,
            drop_frame: true,
        }
    }

    pub fn fps_30() -> Self {
        Self {
            num: 30,
            den: 1,
            drop_frame: false,
        }
    }

    pub fn fps_60() -> Self {
        Self {
            num: 60,
            den: 1,
            drop_frame: false,
        }
    }

    pub fn validate(&self) -> Result<(), FilmstripError> {
        if self.num == 0 || self.den == 0 {
            return Err(FilmstripError::InvalidFrameRate {
                num: self.num,
                den: self.den,
            });
        }
        Ok(())
    }

    pub fn frame_duration_us(&self) -> u64 {
        let num = u128::from(self.den) * u128::from(US_PER_SEC);
        let den = u128::from(self.num);
        (num / den).max(1) as u64
    }

    pub fn frame_to_us(&self, frame: FrameIndex) -> u64 {
        let scaled = u128::from(frame.0) * u128::from(self.den) * u128::from(US_PER_SEC);
        let den = u128::from(self.num);
        (scaled / den) as u64
    }

    pub fn us_to_frame_floor(&self, timestamp_us: u64) -> FrameIndex {
        let scaled = u128::from(timestamp_us) * u128::from(self.num);
        let den = u128::from(self.den) * u128::from(US_PER_SEC);
        FrameIndex((scaled / den) as u64)
    }

    pub fn us_to_frame_round(&self, timestamp_us: u64) -> FrameIndex {
        let scaled = u128::from(timestamp_us) * u128::from(self.num);
        let den = u128::from(self.den) * u128::from(US_PER_SEC);
        FrameIndex(((scaled + den / 2) / den) as u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRangeUs {
    pub start_us: u64,
    pub end_us: u64,
}

impl TimeRangeUs {
    pub fn new(start_us: u64, end_us: u64) -> Result<Self, FilmstripError> {
        if start_us >= end_us {
            return Err(FilmstripError::InvalidTimeRange { start_us, end_us });
        }
        Ok(Self { start_us, end_us })
    }

    pub fn duration_us(&self) -> u64 {
        self.end_us.saturating_sub(self.start_us)
    }

    pub fn contains(&self, timestamp_us: u64) -> bool {
        timestamp_us >= self.start_us && timestamp_us < self.end_us
    }

    pub fn intersects(&self, other: Self) -> bool {
        self.start_us < other.end_us && other.start_us < self.end_us
    }

    pub fn intersection(&self, other: Self) -> Option<Self> {
        let start = self.start_us.max(other.start_us);
        let end = self.end_us.min(other.end_us);
        if start < end {
            Some(Self {
                start_us: start,
                end_us: end,
            })
        } else {
            None
        }
    }

    pub fn expand(&self, margin_us: u64) -> Self {
        Self {
            start_us: self.start_us.saturating_sub(margin_us),
            end_us: self.end_us.saturating_add(margin_us),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VideoPixelFormat {
    Rgba8,
    Bgra8,
    Yuv420p,
    Nv12,
    Rgb565,
}

impl VideoPixelFormat {
    pub fn bits_per_pixel(&self) -> u32 {
        match self {
            Self::Rgba8 | Self::Bgra8 => 32,
            Self::Yuv420p | Self::Nv12 => 12,
            Self::Rgb565 => 16,
        }
    }

    pub fn code(&self) -> u8 {
        match self {
            Self::Rgba8 => 1,
            Self::Bgra8 => 2,
            Self::Yuv420p => 3,
            Self::Nv12 => 4,
            Self::Rgb565 => 5,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Rgba8),
            2 => Some(Self::Bgra8),
            3 => Some(Self::Yuv420p),
            4 => Some(Self::Nv12),
            5 => Some(Self::Rgb565),
            _ => None,
        }
    }

    pub fn estimate_bytes(&self, width: u32, height: u32) -> u64 {
        let pixels = u64::from(width) * u64::from(height);
        let bits = pixels * u64::from(self.bits_per_pixel());
        bits.div_ceil(8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AspectPolicy {
    FitContain,
    FillCover,
    Stretch,
    PadLetterbox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ThumbnailSize {
    pub width: u32,
    pub height: u32,
}

impl ThumbnailSize {
    pub fn new(width: u32, height: u32) -> Result<Self, FilmstripError> {
        if width == 0 || height == 0 || width > 4096 || height > 4096 {
            return Err(FilmstripError::InvalidDimension { width, height });
        }
        Ok(Self { width, height })
    }

    pub fn byte_size(&self, format: VideoPixelFormat) -> u64 {
        format.estimate_bytes(self.width, self.height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecDecodeTier {
    IntraOnlyFast,
    StandardGop,
    LongGopHeavy,
    RawUncompressed,
}

impl CodecDecodeTier {
    pub fn cost_multiplier_bps(&self) -> u32 {
        match self {
            Self::RawUncompressed => 6_000,
            Self::IntraOnlyFast => 8_000,
            Self::StandardGop => 10_000,
            Self::LongGopHeavy => 22_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoStreamDescriptor {
    pub media_id: MediaId,
    pub frame_rate: FrameRate,
    pub total_frames: u64,
    pub native_width: u32,
    pub native_height: u32,
    pub codec_tier: CodecDecodeTier,
    pub keyframes: BTreeSet<u64>,
    pub poster_frame: FrameIndex,
    pub label: String,
}

impl VideoStreamDescriptor {
    pub fn new(
        media_id: MediaId,
        frame_rate: FrameRate,
        total_frames: u64,
        native_width: u32,
        native_height: u32,
        codec_tier: CodecDecodeTier,
        keyframes: BTreeSet<u64>,
        poster_frame: FrameIndex,
        label: String,
    ) -> Result<Self, FilmstripError> {
        frame_rate.validate()?;
        if native_width == 0 || native_height == 0 || native_width > 16384 || native_height > 16384
        {
            return Err(FilmstripError::InvalidDimension {
                width: native_width,
                height: native_height,
            });
        }
        if total_frames == 0 {
            return Err(FilmstripError::InvalidTimeRange {
                start_us: 0,
                end_us: 0,
            });
        }
        if poster_frame.0 >= total_frames {
            return Err(FilmstripError::InvalidKeyframeIndex {
                frame: poster_frame.0,
                total_frames,
            });
        }
        for kf in &keyframes {
            if *kf >= total_frames {
                return Err(FilmstripError::InvalidKeyframeIndex {
                    frame: *kf,
                    total_frames,
                });
            }
        }
        Ok(Self {
            media_id,
            frame_rate,
            total_frames,
            native_width,
            native_height,
            codec_tier,
            keyframes,
            poster_frame,
            label,
        })
    }

    pub fn duration_us(&self) -> u64 {
        self.frame_rate.frame_to_us(FrameIndex(self.total_frames))
    }

    pub fn is_keyframe(&self, frame: FrameIndex) -> bool {
        frame.0 == 0 || self.keyframes.contains(&frame.0)
    }

    pub fn preceding_keyframe(&self, frame: FrameIndex) -> FrameIndex {
        if frame.0 == 0 {
            return FrameIndex(0);
        }
        match self.keyframes.range(..=frame.0).next_back() {
            Some(kf) => FrameIndex(*kf),
            None => FrameIndex(0),
        }
    }

    pub fn nearest_keyframe(&self, frame: FrameIndex) -> FrameIndex {
        let prev = self.preceding_keyframe(frame);
        match self.keyframes.range(frame.0..).next() {
            Some(next) => {
                let d_prev = frame.0.saturating_sub(prev.0);
                let d_next = next.saturating_sub(frame.0);
                if d_next < d_prev {
                    FrameIndex(*next)
                } else {
                    prev
                }
            }
            None => prev,
        }
    }

    pub fn compute_tile_size(
        &self,
        track_height_px: u32,
        min_tile_width_px: u32,
        max_tile_width_px: u32,
        aspect_policy: AspectPolicy,
    ) -> Result<ThumbnailSize, FilmstripError> {
        let h = track_height_px.clamp(16, 512);
        let raw_w = match aspect_policy {
            AspectPolicy::Stretch => min_tile_width_px.max(h),
            AspectPolicy::FitContain | AspectPolicy::FillCover | AspectPolicy::PadLetterbox => {
                let num = u64::from(h) * u64::from(self.native_width);
                let den = u64::from(self.native_height).max(1);
                (num / den) as u32
            }
        };
        let w = raw_w.clamp(min_tile_width_px, max_tile_width_px);
        let aligned_w = (w.max(2) / 2) * 2;
        let aligned_h = (h.max(2) / 2) * 2;
        ThumbnailSize::new(aligned_w, aligned_h)
    }

    pub fn average_gop_length(&self) -> u64 {
        let count = self.keyframes.len().max(1) as u64;
        (self.total_frames / count).max(1)
    }

    pub fn estimate_decode_cost_us(&self, frame: FrameIndex) -> u64 {
        let base_us: u64 = 1_500;
        let dist = if self.is_keyframe(frame) {
            0
        } else {
            let prev = self.preceding_keyframe(frame);
            frame.0.saturating_sub(prev.0)
        };
        let pixel_factor =
            ((u64::from(self.native_width) * u64::from(self.native_height)) / (640 * 360)).max(1);
        let raw_cost = base_us.saturating_add(dist.saturating_mul(320));
        let scaled = raw_cost
            .saturating_mul(pixel_factor)
            .saturating_mul(u64::from(self.codec_tier.cost_multiplier_bps()));
        (scaled / u64::from(BPS_SCALE)).max(300)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaybackSpeed {
    pub num: i64,
    pub den: u32,
}

impl PlaybackSpeed {
    pub fn new(num: i64, den: u32) -> Result<Self, FilmstripError> {
        if num == 0 || den == 0 {
            return Err(FilmstripError::InvalidSpeed { num, den });
        }
        Ok(Self { num, den })
    }

    pub fn normal() -> Self {
        Self { num: 1, den: 1 }
    }

    pub fn is_reverse(&self) -> bool {
        self.num < 0
    }

    pub fn abs_num(&self) -> u64 {
        self.num.unsigned_abs()
    }

    pub fn map_clip_offset_to_media_delta_us(&self, offset_us: u64) -> u64 {
        let scaled = u128::from(offset_us) * u128::from(self.abs_num());
        (scaled / u128::from(self.den)) as u64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipPlacement {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub media_id: MediaId,
    pub timeline_range: TimeRangeUs,
    pub media_in_us: u64,
    pub speed: PlaybackSpeed,
    pub hidden: bool,
    pub selected: bool,
}

impl ClipPlacement {
    pub fn timeline_to_media_us(&self, timeline_us: u64, media_duration_us: u64) -> u64 {
        let clamped_tl =
            timeline_us.clamp(self.timeline_range.start_us, self.timeline_range.end_us);
        let offset = clamped_tl.saturating_sub(self.timeline_range.start_us);
        let delta = self.speed.map_clip_offset_to_media_delta_us(offset);
        let raw = if self.speed.is_reverse() {
            self.media_in_us.saturating_sub(delta)
        } else {
            self.media_in_us.saturating_add(delta)
        };
        if media_duration_us == 0 {
            0
        } else {
            raw.min(media_duration_us.saturating_sub(1))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SamplingMode {
    SinglePosterFrame,
    KeyframeOnly,
    HybridGopSnapped,
    UniformStride,
    DenseFrameAccurate,
}

impl SamplingMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::SinglePosterFrame => "单帧海报预览",
            Self::KeyframeOnly => "仅关键帧采样",
            Self::HybridGopSnapped => "关键帧吸附混合采样",
            Self::UniformStride => "等步长自适应采样",
            Self::DenseFrameAccurate => "逐帧精确采样",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoomLevelConfig {
    pub pixels_per_second_milli: u64,
    pub track_height_px: u32,
    pub min_tile_width_px: u32,
    pub max_tile_width_px: u32,
    pub aspect_policy: AspectPolicy,
    pub pixel_format: VideoPixelFormat,
    pub overscan_px: u32,
    pub gop_snap_window_frames: u64,
    pub max_slots_per_clip: u32,
    pub hysteresis_bps: u32,
}

impl ZoomLevelConfig {
    pub fn validate(&self) -> Result<(), FilmstripError> {
        if self.pixels_per_second_milli == 0 {
            return Err(FilmstripError::InvalidZoomConfig {
                reason: "每秒像素缩放比例必须大于零",
            });
        }
        if self.track_height_px < 16 || self.track_height_px > 512 {
            return Err(FilmstripError::InvalidZoomConfig {
                reason: "轨道高度必须在 16 到 512 像素之间",
            });
        }
        if self.min_tile_width_px == 0 || self.min_tile_width_px > self.max_tile_width_px {
            return Err(FilmstripError::InvalidZoomConfig {
                reason: "缩略图宽度区间非法",
            });
        }
        if self.max_tile_width_px > 1024 {
            return Err(FilmstripError::InvalidZoomConfig {
                reason: "单格缩略图最大宽度不能超过 1024 像素",
            });
        }
        if self.max_slots_per_clip == 0 {
            return Err(FilmstripError::InvalidZoomConfig {
                reason: "单片段最大采样格数必须大于零",
            });
        }
        if self.hysteresis_bps > 5_000 {
            return Err(FilmstripError::InvalidZoomConfig {
                reason: "缩放迟滞阈值不能超过 5000 基点",
            });
        }
        Ok(())
    }

    pub fn px_to_us(&self, px: u32) -> u64 {
        let num = u128::from(px) * u128::from(US_PER_SEC) * 1000u128;
        let den = u128::from(self.pixels_per_second_milli).max(1);
        (num / den) as u64
    }

    pub fn us_to_px(&self, duration_us: u64) -> u64 {
        let num = u128::from(duration_us) * u128::from(self.pixels_per_second_milli);
        let den = u128::from(US_PER_SEC) * 1000u128;
        (num / den) as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CacheTier {
    HotViewport,
    WarmOverscan,
    ColdKeyframeIndex,
    DiskBacking,
}

impl CacheTier {
    pub fn rank(&self) -> u8 {
        match self {
            Self::HotViewport => 3,
            Self::WarmOverscan => 2,
            Self::ColdKeyframeIndex => 1,
            Self::DiskBacking => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DecodePriority {
    CriticalPlayhead,
    VisibleViewport,
    VisibleFallback,
    OverscanPrefetch,
    BackgroundKeyframe,
}

impl DecodePriority {
    pub fn score(&self) -> u32 {
        match self {
            Self::CriticalPlayhead => 1000,
            Self::VisibleViewport => 700,
            Self::VisibleFallback => 500,
            Self::OverscanPrefetch => 250,
            Self::BackgroundKeyframe => 100,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilmstripSlot {
    pub slot_index: u32,
    pub timeline_us: u64,
    pub slot_width_px: u32,
    pub media_timestamp_us: u64,
    pub target_frame: FrameIndex,
    pub snapped_frame: FrameIndex,
    pub is_keyframe: bool,
    pub in_visible_viewport: bool,
    pub priority: DecodePriority,
    pub tile_size: ThumbnailSize,
    pub pixel_format: VideoPixelFormat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SamplingPlan {
    pub clip_id: ClipId,
    pub media_id: MediaId,
    pub mode: SamplingMode,
    pub tile_size: ThumbnailSize,
    pub effective_stride_frames: u64,
    pub estimated_decode_cost_us: u64,
    pub estimated_memory_bytes: u64,
    pub slots: Vec<FilmstripSlot>,
    pub fingerprint: u64,
}

pub struct SamplingPlanner;

impl SamplingPlanner {
    pub fn choose_mode(
        clip_width_px: u64,
        tile_width_px: u32,
        slot_duration_us: u64,
        frame_duration_us: u64,
        avg_gop_len: u64,
        gop_snap_window_frames: u64,
    ) -> SamplingMode {
        if clip_width_px <= u64::from(tile_width_px) {
            return SamplingMode::SinglePosterFrame;
        }
        let frames_per_slot = (slot_duration_us / frame_duration_us.max(1)).max(1);
        if frames_per_slot <= 1 {
            SamplingMode::DenseFrameAccurate
        } else if frames_per_slot >= avg_gop_len.saturating_mul(2) {
            SamplingMode::KeyframeOnly
        } else if gop_snap_window_frames > 0 && frames_per_slot >= 4 {
            SamplingMode::HybridGopSnapped
        } else {
            SamplingMode::UniformStride
        }
    }

    pub fn plan_clip(
        clip: &ClipPlacement,
        stream: &VideoStreamDescriptor,
        zoom: &ZoomLevelConfig,
        visible_viewport: TimeRangeUs,
        playhead_us: Option<u64>,
    ) -> Result<SamplingPlan, FilmstripError> {
        zoom.validate()?;
        if clip.hidden {
            return Ok(SamplingPlan {
                clip_id: clip.clip_id,
                media_id: clip.media_id,
                mode: SamplingMode::SinglePosterFrame,
                tile_size: stream.compute_tile_size(
                    zoom.track_height_px,
                    zoom.min_tile_width_px,
                    zoom.max_tile_width_px,
                    zoom.aspect_policy,
                )?,
                effective_stride_frames: 0,
                estimated_decode_cost_us: 0,
                estimated_memory_bytes: 0,
                slots: Vec::new(),
                fingerprint: FNV_OFFSET_BASIS,
            });
        }

        let overscan_us = zoom.px_to_us(zoom.overscan_px);
        let expanded_viewport = visible_viewport.expand(overscan_us);
        let tile_size = stream.compute_tile_size(
            zoom.track_height_px,
            zoom.min_tile_width_px,
            zoom.max_tile_width_px,
            zoom.aspect_policy,
        )?;
        let clip_width_px = zoom.us_to_px(clip.timeline_range.duration_us());
        let slot_duration_us = zoom.px_to_us(tile_size.width).max(1);
        let frame_duration_us = stream.frame_rate.frame_duration_us();
        let avg_gop = stream.average_gop_length();
        let mode = Self::choose_mode(
            clip_width_px,
            tile_size.width,
            slot_duration_us,
            frame_duration_us,
            avg_gop,
            zoom.gop_snap_window_frames,
        );

        let Some(active_range) = clip.timeline_range.intersection(expanded_viewport) else {
            return Ok(SamplingPlan {
                clip_id: clip.clip_id,
                media_id: clip.media_id,
                mode,
                tile_size,
                effective_stride_frames: (slot_duration_us / frame_duration_us.max(1)).max(1),
                estimated_decode_cost_us: 0,
                estimated_memory_bytes: 0,
                slots: Vec::new(),
                fingerprint: Self::compute_plan_fingerprint(
                    clip.clip_id,
                    clip.media_id,
                    mode,
                    tile_size,
                    &[],
                ),
            });
        };

        let media_duration_us = stream.duration_us();
        let mut slots = Vec::new();
        let mut unique_frames = BTreeSet::new();
        let mut total_decode_cost_us = 0u64;

        let effective_stride_frames = match mode {
            SamplingMode::SinglePosterFrame => stream.total_frames,
            SamplingMode::DenseFrameAccurate => 1,
            SamplingMode::KeyframeOnly
            | SamplingMode::HybridGopSnapped
            | SamplingMode::UniformStride => (slot_duration_us / frame_duration_us.max(1)).max(1),
        };

        let active_start_offset = active_range
            .start_us
            .saturating_sub(clip.timeline_range.start_us);
        let first_slot_idx = (active_start_offset / slot_duration_us) as u32;
        let max_slots = zoom.max_slots_per_clip;

        if mode == SamplingMode::SinglePosterFrame {
            let snapped = stream.poster_frame;
            let in_visible = visible_viewport.intersects(clip.timeline_range);
            let priority = if in_visible {
                DecodePriority::VisibleViewport
            } else {
                DecodePriority::OverscanPrefetch
            };
            unique_frames.insert(snapped.0);
            total_decode_cost_us =
                total_decode_cost_us.saturating_add(stream.estimate_decode_cost_us(snapped));
            slots.push(FilmstripSlot {
                slot_index: 0,
                timeline_us: clip.timeline_range.start_us,
                slot_width_px: clip_width_px.max(1).min(u64::from(tile_size.width)) as u32,
                media_timestamp_us: stream.frame_rate.frame_to_us(snapped),
                target_frame: snapped,
                snapped_frame: snapped,
                is_keyframe: stream.is_keyframe(snapped),
                in_visible_viewport: in_visible,
                priority,
                tile_size,
                pixel_format: zoom.pixel_format,
            });
        } else {
            let mut slot_index = first_slot_idx;
            loop {
                let slot_tl_start = clip
                    .timeline_range
                    .start_us
                    .saturating_add(u64::from(slot_index).saturating_mul(slot_duration_us));
                if slot_tl_start >= active_range.end_us || slots.len() >= max_slots as usize {
                    break;
                }
                let slot_tl_end = slot_tl_start
                    .saturating_add(slot_duration_us)
                    .min(clip.timeline_range.end_us);
                let width_px = zoom
                    .us_to_px(slot_tl_end.saturating_sub(slot_tl_start))
                    .max(1) as u32;
                let media_ts = clip.timeline_to_media_us(slot_tl_start, media_duration_us);
                let target_frame = FrameIndex(
                    stream
                        .frame_rate
                        .us_to_frame_floor(media_ts)
                        .0
                        .min(stream.total_frames.saturating_sub(1)),
                );
                let snapped_frame = match mode {
                    SamplingMode::KeyframeOnly => stream.nearest_keyframe(target_frame),
                    SamplingMode::HybridGopSnapped => {
                        let nearest_kf = stream.nearest_keyframe(target_frame);
                        let delta = if nearest_kf.0 >= target_frame.0 {
                            nearest_kf.0 - target_frame.0
                        } else {
                            target_frame.0 - nearest_kf.0
                        };
                        if delta <= zoom.gop_snap_window_frames {
                            nearest_kf
                        } else {
                            target_frame
                        }
                    }
                    SamplingMode::UniformStride | SamplingMode::DenseFrameAccurate => target_frame,
                    SamplingMode::SinglePosterFrame => stream.poster_frame,
                };
                let is_keyframe = stream.is_keyframe(snapped_frame);
                let slot_range = TimeRangeUs {
                    start_us: slot_tl_start,
                    end_us: slot_tl_end.max(slot_tl_start.saturating_add(1)),
                };
                let in_visible = visible_viewport.intersects(slot_range);
                let near_playhead = match playhead_us {
                    Some(ph) => {
                        let diff = if ph >= slot_tl_start {
                            ph - slot_tl_start
                        } else {
                            slot_tl_start - ph
                        };
                        diff <= slot_duration_us
                    }
                    None => false,
                };
                let priority = if near_playhead && in_visible {
                    DecodePriority::CriticalPlayhead
                } else if in_visible {
                    DecodePriority::VisibleViewport
                } else if is_keyframe {
                    DecodePriority::OverscanPrefetch
                } else {
                    DecodePriority::BackgroundKeyframe
                };

                if unique_frames.insert(snapped_frame.0) {
                    total_decode_cost_us = total_decode_cost_us
                        .saturating_add(stream.estimate_decode_cost_us(snapped_frame));
                }

                slots.push(FilmstripSlot {
                    slot_index,
                    timeline_us: slot_tl_start,
                    slot_width_px: width_px,
                    media_timestamp_us: stream.frame_rate.frame_to_us(snapped_frame),
                    target_frame,
                    snapped_frame,
                    is_keyframe,
                    in_visible_viewport: in_visible,
                    priority,
                    tile_size,
                    pixel_format: zoom.pixel_format,
                });
                slot_index = slot_index.saturating_add(1);
            }
        }

        let estimated_memory_bytes =
            (unique_frames.len() as u64).saturating_mul(tile_size.byte_size(zoom.pixel_format));
        let fingerprint =
            Self::compute_plan_fingerprint(clip.clip_id, clip.media_id, mode, tile_size, &slots);

        Ok(SamplingPlan {
            clip_id: clip.clip_id,
            media_id: clip.media_id,
            mode,
            tile_size,
            effective_stride_frames,
            estimated_decode_cost_us: total_decode_cost_us,
            estimated_memory_bytes,
            slots,
            fingerprint,
        })
    }

    pub fn should_resample_zoom(
        prev_pps_milli: u64,
        next_pps_milli: u64,
        hysteresis_bps: u32,
    ) -> bool {
        if prev_pps_milli == 0 || next_pps_milli == 0 {
            return prev_pps_milli != next_pps_milli;
        }
        let hi = prev_pps_milli.max(next_pps_milli);
        let lo = prev_pps_milli.min(next_pps_milli);
        let diff_bps = ((u128::from(hi - lo) * u128::from(BPS_SCALE)) / u128::from(lo)) as u32;
        diff_bps > hysteresis_bps
    }

    fn compute_plan_fingerprint(
        clip_id: ClipId,
        media_id: MediaId,
        mode: SamplingMode,
        tile_size: ThumbnailSize,
        slots: &[FilmstripSlot],
    ) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv1a_u64(h, clip_id.0);
        h = fnv1a_u64(h, media_id.0);
        h = fnv1a_u32(h, mode as u32);
        h = fnv1a_u32(h, tile_size.width);
        h = fnv1a_u32(h, tile_size.height);
        h = fnv1a_u64(h, slots.len() as u64);
        for slot in slots {
            h = fnv1a_u32(h, slot.slot_index);
            h = fnv1a_u64(h, slot.snapped_frame.0);
            h = fnv1a_u32(h, slot.priority as u32);
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CacheKey {
    pub media_id: MediaId,
    pub frame_index: FrameIndex,
    pub width: u32,
    pub height: u32,
    pub pixel_format: VideoPixelFormat,
}

impl CacheKey {
    pub fn new(
        media_id: MediaId,
        frame_index: FrameIndex,
        size: ThumbnailSize,
        pixel_format: VideoPixelFormat,
    ) -> Self {
        Self {
            media_id,
            frame_index,
            width: size.width,
            height: size.height,
            pixel_format,
        }
    }

    pub fn byte_size(&self) -> u64 {
        self.pixel_format.estimate_bytes(self.width, self.height)
    }

    pub fn hash_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv1a_u64(h, self.media_id.0);
        h = fnv1a_u64(h, self.frame_index.0);
        h = fnv1a_u32(h, self.width);
        h = fnv1a_u32(h, self.height);
        h = fnv1a_u32(h, u32::from(self.pixel_format.code()));
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheEntryState {
    Placeholder,
    Queued,
    Ready,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheEntry {
    pub key: CacheKey,
    pub tier: CacheTier,
    pub byte_size: u64,
    pub decode_cost_us: u64,
    pub last_access_seq: u64,
    pub access_count: u64,
    pub is_keyframe: bool,
    pub pin_count: u32,
    pub content_checksum: u64,
    pub state: CacheEntryState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvictionPolicy {
    LruStandard,
    CostWeightedLru,
    KeyframeRetainFirst,
    TieredBudget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheBudgetConfig {
    pub max_memory_bytes: u64,
    pub soft_watermark_bps: u32,
    pub max_entries: usize,
    pub pinned_cap_bps: u32,
}

impl CacheBudgetConfig {
    pub fn validate(&self) -> Result<(), FilmstripError> {
        if self.max_memory_bytes == 0 {
            return Err(FilmstripError::InvalidBudgetConfig {
                reason: "缓存最大内存字节数必须大于零",
            });
        }
        if self.soft_watermark_bps == 0 || self.soft_watermark_bps > BPS_SCALE {
            return Err(FilmstripError::InvalidBudgetConfig {
                reason: "软水位阈值必须在 1 到 10000 基点之间",
            });
        }
        if self.max_entries == 0 {
            return Err(FilmstripError::InvalidBudgetConfig {
                reason: "缓存最大条目数必须大于零",
            });
        }
        if self.pinned_cap_bps > BPS_SCALE {
            return Err(FilmstripError::InvalidBudgetConfig {
                reason: "固定缓存占比上限不能超过 10000 基点",
            });
        }
        Ok(())
    }

    pub fn soft_limit_bytes(&self) -> u64 {
        ((u128::from(self.max_memory_bytes) * u128::from(self.soft_watermark_bps))
            / u128::from(BPS_SCALE)) as u64
    }

    pub fn pinned_limit_bytes(&self) -> u64 {
        ((u128::from(self.max_memory_bytes) * u128::from(self.pinned_cap_bps))
            / u128::from(BPS_SCALE)) as u64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionReport {
    pub evicted_count: usize,
    pub freed_bytes: u64,
    pub remaining_bytes: u64,
    pub skipped_pinned: usize,
    pub evicted_keys: Vec<CacheKey>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FallbackResolution {
    ExactHit { key: CacheKey },
    SameGopKeyframe { key: CacheKey, distance_frames: u64 },
    NearestCachedFrame { key: CacheKey, distance_frames: u64 },
    PosterFrame { key: CacheKey },
    PlaceholderPending,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheStats {
    pub entry_count: usize,
    pub total_bytes: u64,
    pub pinned_bytes: u64,
    pub hot_count: usize,
    pub warm_count: usize,
    pub cold_count: usize,
    pub disk_count: usize,
    pub exact_hits: u64,
    pub fallback_hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub hit_rate_bps: u32,
}

pub struct ThumbnailFrameCache {
    budget: CacheBudgetConfig,
    policy: EvictionPolicy,
    entries: BTreeMap<CacheKey, CacheEntry>,
    media_frames: BTreeMap<MediaId, BTreeSet<FrameIndex>>,
    current_bytes: u64,
    pinned_bytes: u64,
    seq: u64,
    exact_hits: u64,
    fallback_hits: u64,
    misses: u64,
    evictions: u64,
}

impl ThumbnailFrameCache {
    pub fn new(budget: CacheBudgetConfig, policy: EvictionPolicy) -> Result<Self, FilmstripError> {
        budget.validate()?;
        Ok(Self {
            budget,
            policy,
            entries: BTreeMap::new(),
            media_frames: BTreeMap::new(),
            current_bytes: 0,
            pinned_bytes: 0,
            seq: 0,
            exact_hits: 0,
            fallback_hits: 0,
            misses: 0,
            evictions: 0,
        })
    }

    pub fn budget(&self) -> CacheBudgetConfig {
        self.budget
    }

    pub fn policy(&self) -> EvictionPolicy {
        self.policy
    }

    pub fn current_bytes(&self) -> u64 {
        self.current_bytes
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    fn next_seq(&mut self) -> u64 {
        self.seq = self.seq.saturating_add(1);
        self.seq
    }

    pub fn insert_ready(
        &mut self,
        key: CacheKey,
        tier: CacheTier,
        decode_cost_us: u64,
        is_keyframe: bool,
        content_checksum: u64,
    ) -> Result<EvictionReport, FilmstripError> {
        let byte_size = key.byte_size();
        if byte_size > self.budget.max_memory_bytes {
            return Err(FilmstripError::EntryTooLarge {
                entry_bytes: byte_size,
                max_bytes: self.budget.max_memory_bytes,
            });
        }

        let seq = self.next_seq();
        if let Some(existing) = self.entries.get_mut(&key) {
            existing.tier = if tier.rank() > existing.tier.rank() {
                tier
            } else {
                existing.tier
            };
            existing.decode_cost_us = decode_cost_us;
            existing.is_keyframe = is_keyframe;
            existing.content_checksum = content_checksum;
            existing.state = CacheEntryState::Ready;
            existing.last_access_seq = seq;
            existing.access_count = existing.access_count.saturating_add(1);
            return Ok(EvictionReport {
                evicted_count: 0,
                freed_bytes: 0,
                remaining_bytes: self.current_bytes,
                skipped_pinned: 0,
                evicted_keys: Vec::new(),
            });
        }

        let entry = CacheEntry {
            key,
            tier,
            byte_size,
            decode_cost_us,
            last_access_seq: seq,
            access_count: 1,
            is_keyframe,
            pin_count: 0,
            content_checksum,
            state: CacheEntryState::Ready,
        };
        self.entries.insert(key, entry);
        self.media_frames
            .entry(key.media_id)
            .or_default()
            .insert(key.frame_index);
        self.current_bytes = self.current_bytes.saturating_add(byte_size);
        self.enforce_budget()
    }

    pub fn get_mut_touch(&mut self, key: &CacheKey) -> Option<&CacheEntry> {
        let seq = self.next_seq();
        if let Some(entry) = self.entries.get_mut(key) {
            if entry.state == CacheEntryState::Ready {
                entry.last_access_seq = seq;
                entry.access_count = entry.access_count.saturating_add(1);
                self.exact_hits = self.exact_hits.saturating_add(1);
                return self.entries.get(key);
            }
        }
        self.misses = self.misses.saturating_add(1);
        None
    }

    pub fn lookup_with_fallback(
        &mut self,
        target: CacheKey,
        stream: &VideoStreamDescriptor,
        max_fallback_distance_frames: u64,
    ) -> FallbackResolution {
        if let Some(entry) = self.entries.get(&target) {
            if entry.state == CacheEntryState::Ready {
                let seq = self.next_seq();
                if let Some(e) = self.entries.get_mut(&target) {
                    e.last_access_seq = seq;
                    e.access_count = e.access_count.saturating_add(1);
                }
                self.exact_hits = self.exact_hits.saturating_add(1);
                return FallbackResolution::ExactHit { key: target };
            }
        }

        let gop_kf = stream.preceding_keyframe(target.frame_index);
        let kf_key = CacheKey {
            media_id: target.media_id,
            frame_index: gop_kf,
            width: target.width,
            height: target.height,
            pixel_format: target.pixel_format,
        };
        if let Some(entry) = self.entries.get(&kf_key) {
            if entry.state == CacheEntryState::Ready {
                let seq = self.next_seq();
                if let Some(e) = self.entries.get_mut(&kf_key) {
                    e.last_access_seq = seq;
                    e.access_count = e.access_count.saturating_add(1);
                }
                self.fallback_hits = self.fallback_hits.saturating_add(1);
                return FallbackResolution::SameGopKeyframe {
                    key: kf_key,
                    distance_frames: target.frame_index.0.saturating_sub(gop_kf.0),
                };
            }
        }

        if let Some(frames) = self.media_frames.get(&target.media_id) {
            let mut best: Option<(u64, CacheKey)> = None;
            let low = FrameIndex(
                target
                    .frame_index
                    .0
                    .saturating_sub(max_fallback_distance_frames),
            );
            let high = FrameIndex(
                target
                    .frame_index
                    .0
                    .saturating_add(max_fallback_distance_frames),
            );
            for frame in frames.range(low..=high) {
                let dist = if frame.0 >= target.frame_index.0 {
                    frame.0 - target.frame_index.0
                } else {
                    target.frame_index.0 - frame.0
                };
                let candidate = CacheKey {
                    media_id: target.media_id,
                    frame_index: *frame,
                    width: target.width,
                    height: target.height,
                    pixel_format: target.pixel_format,
                };
                if let Some(entry) = self.entries.get(&candidate) {
                    if entry.state == CacheEntryState::Ready {
                        let replace = match best {
                            None => true,
                            Some((best_dist, _)) => dist < best_dist,
                        };
                        if replace {
                            best = Some((dist, candidate));
                        }
                    }
                }
            }
            if let Some((distance_frames, key)) = best {
                let seq = self.next_seq();
                if let Some(e) = self.entries.get_mut(&key) {
                    e.last_access_seq = seq;
                    e.access_count = e.access_count.saturating_add(1);
                }
                self.fallback_hits = self.fallback_hits.saturating_add(1);
                return FallbackResolution::NearestCachedFrame {
                    key,
                    distance_frames,
                };
            }
        }

        let poster_key = CacheKey {
            media_id: target.media_id,
            frame_index: stream.poster_frame,
            width: target.width,
            height: target.height,
            pixel_format: target.pixel_format,
        };
        if let Some(entry) = self.entries.get(&poster_key) {
            if entry.state == CacheEntryState::Ready {
                let seq = self.next_seq();
                if let Some(e) = self.entries.get_mut(&poster_key) {
                    e.last_access_seq = seq;
                    e.access_count = e.access_count.saturating_add(1);
                }
                self.fallback_hits = self.fallback_hits.saturating_add(1);
                return FallbackResolution::PosterFrame { key: poster_key };
            }
        }

        self.misses = self.misses.saturating_add(1);
        FallbackResolution::PlaceholderPending
    }

    pub fn pin(&mut self, key: &CacheKey) -> Result<(), FilmstripError> {
        let pinned_limit = self.budget.pinned_limit_bytes();
        let entry = self
            .entries
            .get_mut(key)
            .ok_or(FilmstripError::MediaNotFound {
                media_id: key.media_id.0,
            })?;
        if entry.pin_count == 0 {
            let next_pinned = self.pinned_bytes.saturating_add(entry.byte_size);
            if next_pinned > pinned_limit {
                return Err(FilmstripError::CacheBudgetExceeded {
                    requested_bytes: next_pinned,
                    max_bytes: pinned_limit,
                });
            }
            self.pinned_bytes = next_pinned;
        }
        entry.pin_count = entry.pin_count.saturating_add(1);
        Ok(())
    }

    pub fn unpin(&mut self, key: &CacheKey) {
        if let Some(entry) = self.entries.get_mut(key) {
            if entry.pin_count > 0 {
                entry.pin_count -= 1;
                if entry.pin_count == 0 {
                    self.pinned_bytes = self.pinned_bytes.saturating_sub(entry.byte_size);
                }
            }
        }
    }

    pub fn promote_to_tier(&mut self, key: &CacheKey, tier: CacheTier) {
        if let Some(entry) = self.entries.get_mut(key) {
            entry.tier = tier;
        }
    }

    pub fn demote_outside_set(
        &mut self,
        hot_keys: &BTreeSet<CacheKey>,
        warm_keys: &BTreeSet<CacheKey>,
    ) {
        for (key, entry) in &mut self.entries {
            if hot_keys.contains(key) {
                entry.tier = CacheTier::HotViewport;
            } else if warm_keys.contains(key) {
                entry.tier = CacheTier::WarmOverscan;
            } else if entry.is_keyframe {
                entry.tier = CacheTier::ColdKeyframeIndex;
            } else {
                entry.tier = CacheTier::DiskBacking;
            }
        }
    }

    pub fn invalidate_media(&mut self, media_id: MediaId) -> usize {
        let to_remove: Vec<CacheKey> = self
            .entries
            .keys()
            .filter(|k| k.media_id == media_id)
            .copied()
            .collect();
        let count = to_remove.len();
        for key in to_remove {
            self.remove_entry(&key);
        }
        self.media_frames.remove(&media_id);
        count
    }

    fn remove_entry(&mut self, key: &CacheKey) {
        if let Some(removed) = self.entries.remove(key) {
            self.current_bytes = self.current_bytes.saturating_sub(removed.byte_size);
            if removed.pin_count > 0 {
                self.pinned_bytes = self.pinned_bytes.saturating_sub(removed.byte_size);
            }
            if let Some(set) = self.media_frames.get_mut(&key.media_id) {
                let still_used = self
                    .entries
                    .keys()
                    .any(|k| k.media_id == key.media_id && k.frame_index == key.frame_index);
                if !still_used {
                    set.remove(&key.frame_index);
                }
            }
        }
    }

    pub fn enforce_budget(&mut self) -> Result<EvictionReport, FilmstripError> {
        let soft_limit = self.budget.soft_limit_bytes();
        let need_evict = self.current_bytes > self.budget.max_memory_bytes
            || self.entries.len() > self.budget.max_entries;
        if !need_evict {
            return Ok(EvictionReport {
                evicted_count: 0,
                freed_bytes: 0,
                remaining_bytes: self.current_bytes,
                skipped_pinned: 0,
                evicted_keys: Vec::new(),
            });
        }

        let mut candidates: Vec<(u64, CacheKey)> = Vec::new();
        let mut skipped_pinned = 0usize;
        for (key, entry) in &self.entries {
            if entry.pin_count > 0 {
                skipped_pinned += 1;
                continue;
            }
            let score = self.eviction_priority_key(entry);
            candidates.push((score, *key));
        }
        candidates.sort();

        let mut evicted_keys = Vec::new();
        let mut freed_bytes = 0u64;
        for (_, key) in candidates {
            let over_bytes = self.current_bytes > soft_limit
                || self.current_bytes > self.budget.max_memory_bytes;
            let over_count = self.entries.len() > self.budget.max_entries;
            if !over_bytes && !over_count {
                break;
            }
            if let Some(entry) = self.entries.get(&key) {
                freed_bytes = freed_bytes.saturating_add(entry.byte_size);
            }
            self.remove_entry(&key);
            evicted_keys.push(key);
            self.evictions = self.evictions.saturating_add(1);
        }

        Ok(EvictionReport {
            evicted_count: evicted_keys.len(),
            freed_bytes,
            remaining_bytes: self.current_bytes,
            skipped_pinned,
            evicted_keys,
        })
    }

    fn eviction_priority_key(&self, entry: &CacheEntry) -> u64 {
        match self.policy {
            EvictionPolicy::LruStandard => entry.last_access_seq,
            EvictionPolicy::CostWeightedLru => {
                let cost_bonus = (entry.decode_cost_us / 500).min(1_000);
                entry.last_access_seq.saturating_add(cost_bonus)
            }
            EvictionPolicy::KeyframeRetainFirst => {
                let kf_bias = if entry.is_keyframe { 1u64 << 40 } else { 0 };
                kf_bias.saturating_add(entry.last_access_seq)
            }
            EvictionPolicy::TieredBudget => {
                let tier_bias = u64::from(entry.tier.rank()) << 48;
                let kf_bias = if entry.is_keyframe { 1u64 << 40 } else { 0 };
                tier_bias
                    .saturating_add(kf_bias)
                    .saturating_add(entry.last_access_seq)
            }
        }
    }

    pub fn stats(&self) -> CacheStats {
        let mut hot_count = 0usize;
        let mut warm_count = 0usize;
        let mut cold_count = 0usize;
        let mut disk_count = 0usize;
        for entry in self.entries.values() {
            match entry.tier {
                CacheTier::HotViewport => hot_count += 1,
                CacheTier::WarmOverscan => warm_count += 1,
                CacheTier::ColdKeyframeIndex => cold_count += 1,
                CacheTier::DiskBacking => disk_count += 1,
            }
        }
        let total_lookups = self
            .exact_hits
            .saturating_add(self.fallback_hits)
            .saturating_add(self.misses);
        let hit_rate_bps = if total_lookups == 0 {
            0
        } else {
            ((u128::from(self.exact_hits.saturating_add(self.fallback_hits))
                * u128::from(BPS_SCALE))
                / u128::from(total_lookups)) as u32
        };
        CacheStats {
            entry_count: self.entries.len(),
            total_bytes: self.current_bytes,
            pinned_bytes: self.pinned_bytes,
            hot_count,
            warm_count,
            cold_count,
            disk_count,
            exact_hits: self.exact_hits,
            fallback_hits: self.fallback_hits,
            misses: self.misses,
            evictions: self.evictions,
            hit_rate_bps,
        }
    }

    pub fn all_entries(&self) -> &BTreeMap<CacheKey, CacheEntry> {
        &self.entries
    }

    pub fn compute_state_checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv1a_u64(h, self.current_bytes);
        h = fnv1a_u64(h, self.pinned_bytes);
        h = fnv1a_u64(h, self.entries.len() as u64);
        for (key, entry) in &self.entries {
            h = fnv1a_u64(h, key.hash_fingerprint());
            h = fnv1a_u64(h, entry.content_checksum);
            h = fnv1a_u32(h, entry.pin_count);
            h = fnv1a_u32(h, u32::from(entry.tier.rank()));
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchedulerConfig {
    pub max_concurrent_decodes: usize,
    pub max_cost_budget_per_tick_us: u64,
    pub starvation_age_ticks: u64,
    pub max_queue_depth: usize,
}

impl SchedulerConfig {
    pub fn validate(&self) -> Result<(), FilmstripError> {
        if self.max_concurrent_decodes == 0 {
            return Err(FilmstripError::InvalidSchedulerConfig {
                reason: "单周期最大并发解码数必须大于零",
            });
        }
        if self.max_cost_budget_per_tick_us == 0 {
            return Err(FilmstripError::InvalidSchedulerConfig {
                reason: "单周期最大解码预算微秒数必须大于零",
            });
        }
        if self.max_queue_depth == 0 {
            return Err(FilmstripError::InvalidSchedulerConfig {
                reason: "解码队列深度上限必须大于零",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeRequest {
    pub request_id: RequestId,
    pub key: CacheKey,
    pub clip_id: ClipId,
    pub priority: DecodePriority,
    pub timeline_us: u64,
    pub is_keyframe: bool,
    pub estimated_cost_us: u64,
    pub enqueued_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeBatch {
    pub tick: u64,
    pub dispatched: Vec<DecodeRequest>,
    pub total_cost_us: u64,
    pub remaining_queued: usize,
}

pub struct DecodeScheduler {
    config: SchedulerConfig,
    pending: BTreeMap<CacheKey, DecodeRequest>,
    next_request_id: u64,
    current_tick: u64,
    coalesced_count: u64,
    cancelled_count: u64,
    dispatched_count: u64,
}

impl DecodeScheduler {
    pub fn new(config: SchedulerConfig) -> Result<Self, FilmstripError> {
        config.validate()?;
        Ok(Self {
            config,
            pending: BTreeMap::new(),
            next_request_id: 1,
            current_tick: 0,
            coalesced_count: 0,
            cancelled_count: 0,
            dispatched_count: 0,
        })
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn coalesced_count(&self) -> u64 {
        self.coalesced_count
    }

    pub fn cancelled_count(&self) -> u64 {
        self.cancelled_count
    }

    pub fn dispatched_count(&self) -> u64 {
        self.dispatched_count
    }

    pub fn enqueue(
        &mut self,
        key: CacheKey,
        clip_id: ClipId,
        priority: DecodePriority,
        timeline_us: u64,
        is_keyframe: bool,
        estimated_cost_us: u64,
    ) -> RequestId {
        if let Some(existing) = self.pending.get_mut(&key) {
            if priority.score() > existing.priority.score() {
                existing.priority = priority;
                existing.timeline_us = timeline_us;
                existing.clip_id = clip_id;
            }
            self.coalesced_count = self.coalesced_count.saturating_add(1);
            return existing.request_id;
        }

        if self.pending.len() >= self.config.max_queue_depth {
            let lowest = self
                .pending
                .iter()
                .min_by_key(|(_, req)| (req.priority.score(), req.enqueued_tick))
                .map(|(k, _)| *k);
            if let Some(evict_key) = lowest {
                if let Some(evict_req) = self.pending.get(&evict_key) {
                    if evict_req.priority.score() <= priority.score() {
                        self.pending.remove(&evict_key);
                        self.cancelled_count = self.cancelled_count.saturating_add(1);
                    } else {
                        self.cancelled_count = self.cancelled_count.saturating_add(1);
                        return RequestId(0);
                    }
                }
            }
        }

        let request_id = RequestId(self.next_request_id);
        self.next_request_id = self.next_request_id.saturating_add(1);
        let req = DecodeRequest {
            request_id,
            key,
            clip_id,
            priority,
            timeline_us,
            is_keyframe,
            estimated_cost_us,
            enqueued_tick: self.current_tick,
        };
        self.pending.insert(key, req);
        request_id
    }

    pub fn cancel_by_clip(&mut self, clip_id: ClipId) -> usize {
        let to_remove: Vec<CacheKey> = self
            .pending
            .iter()
            .filter(|(_, r)| r.clip_id == clip_id)
            .map(|(k, _)| *k)
            .collect();
        let count = to_remove.len();
        for key in to_remove {
            self.pending.remove(&key);
        }
        self.cancelled_count = self.cancelled_count.saturating_add(count as u64);
        count
    }

    pub fn cancel_not_in_set(&mut self, keep_keys: &BTreeSet<CacheKey>) -> usize {
        let to_remove: Vec<CacheKey> = self
            .pending
            .keys()
            .filter(|k| !keep_keys.contains(*k))
            .copied()
            .collect();
        let count = to_remove.len();
        for key in to_remove {
            self.pending.remove(&key);
        }
        self.cancelled_count = self.cancelled_count.saturating_add(count as u64);
        count
    }

    pub fn pop_next_batch(&mut self) -> DecodeBatch {
        self.current_tick = self.current_tick.saturating_add(1);
        let tick = self.current_tick;
        let starvation = self.config.starvation_age_ticks;

        let mut ranked: Vec<(u64, CacheKey)> = self
            .pending
            .iter()
            .map(|(key, req)| {
                let age = tick.saturating_sub(req.enqueued_tick);
                let aging_boost = if starvation > 0 && age >= starvation {
                    600
                } else {
                    (age.min(50) * 4) as u32
                };
                let kf_bonus = if req.is_keyframe { 80 } else { 0 };
                let score = u64::from(req.priority.score() + aging_boost + kf_bonus);
                (u64::MAX - score, *key)
            })
            .collect();
        ranked.sort();

        let mut dispatched = Vec::new();
        let mut total_cost_us = 0u64;
        for (_, key) in ranked {
            if dispatched.len() >= self.config.max_concurrent_decodes {
                break;
            }
            if let Some(req) = self.pending.get(&key) {
                if !dispatched.is_empty()
                    && total_cost_us.saturating_add(req.estimated_cost_us)
                        > self.config.max_cost_budget_per_tick_us
                {
                    continue;
                }
            }
            if let Some(req) = self.pending.remove(&key) {
                total_cost_us = total_cost_us.saturating_add(req.estimated_cost_us);
                dispatched.push(req);
            }
        }

        self.dispatched_count = self
            .dispatched_count
            .saturating_add(dispatched.len() as u64);
        DecodeBatch {
            tick,
            dispatched,
            total_cost_us,
            remaining_queued: self.pending.len(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub ok: bool,
    pub findings: Vec<AuditFinding>,
    pub total_bytes: u64,
    pub hit_rate_bps: u32,
    pub keyframe_ratio_bps: u32,
    pub state_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotRenderState {
    pub slot_index: u32,
    pub timeline_us: u64,
    pub target_key: CacheKey,
    pub resolution: FallbackResolution,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewportSyncResult {
    pub plans: Vec<SamplingPlan>,
    pub render_states: Vec<SlotRenderState>,
    pub enqueued_decodes: usize,
    pub cancelled_decodes: usize,
    pub exact_hits: usize,
    pub fallback_hits: usize,
    pub placeholders: usize,
}

pub struct FilmstripController {
    streams: BTreeMap<MediaId, VideoStreamDescriptor>,
    clips: BTreeMap<ClipId, ClipPlacement>,
    cache: ThumbnailFrameCache,
    scheduler: DecodeScheduler,
    last_zoom_pps_milli: Option<u64>,
}

impl FilmstripController {
    pub fn new(
        budget: CacheBudgetConfig,
        policy: EvictionPolicy,
        scheduler_config: SchedulerConfig,
    ) -> Result<Self, FilmstripError> {
        Ok(Self {
            streams: BTreeMap::new(),
            clips: BTreeMap::new(),
            cache: ThumbnailFrameCache::new(budget, policy)?,
            scheduler: DecodeScheduler::new(scheduler_config)?,
            last_zoom_pps_milli: None,
        })
    }

    pub fn cache(&self) -> &ThumbnailFrameCache {
        &self.cache
    }

    pub fn cache_mut(&mut self) -> &mut ThumbnailFrameCache {
        &mut self.cache
    }

    pub fn scheduler(&self) -> &DecodeScheduler {
        &self.scheduler
    }

    pub fn scheduler_mut(&mut self) -> &mut DecodeScheduler {
        &mut self.scheduler
    }

    pub fn register_media(&mut self, stream: VideoStreamDescriptor) -> Result<(), FilmstripError> {
        if self.streams.contains_key(&stream.media_id) {
            return Err(FilmstripError::DuplicateMedia {
                media_id: stream.media_id.0,
            });
        }
        self.streams.insert(stream.media_id, stream);
        Ok(())
    }

    pub fn place_clip(&mut self, clip: ClipPlacement) -> Result<(), FilmstripError> {
        if !self.streams.contains_key(&clip.media_id) {
            return Err(FilmstripError::MediaNotFound {
                media_id: clip.media_id.0,
            });
        }
        if self.clips.contains_key(&clip.clip_id) {
            return Err(FilmstripError::DuplicateClip {
                clip_id: clip.clip_id.0,
            });
        }
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: ClipId) -> Result<ClipPlacement, FilmstripError> {
        let removed = self
            .clips
            .remove(&clip_id)
            .ok_or(FilmstripError::ClipNotFound { clip_id: clip_id.0 })?;
        self.scheduler.cancel_by_clip(clip_id);
        Ok(removed)
    }

    pub fn sync_viewport(
        &mut self,
        zoom: &ZoomLevelConfig,
        visible_viewport: TimeRangeUs,
        playhead_us: Option<u64>,
        max_fallback_distance_frames: u64,
    ) -> Result<ViewportSyncResult, FilmstripError> {
        zoom.validate()?;
        let mut plans = Vec::new();
        let mut render_states = Vec::new();
        let mut hot_keys = BTreeSet::new();
        let mut warm_keys = BTreeSet::new();
        let mut wanted_keys = BTreeSet::new();
        let mut enqueued_decodes = 0usize;
        let mut exact_hits = 0usize;
        let mut fallback_hits = 0usize;
        let mut placeholders = 0usize;

        for clip in self.clips.values() {
            let stream = self
                .streams
                .get(&clip.media_id)
                .ok_or(FilmstripError::MediaNotFound {
                    media_id: clip.media_id.0,
                })?;
            let plan =
                SamplingPlanner::plan_clip(clip, stream, zoom, visible_viewport, playhead_us)?;
            for slot in &plan.slots {
                let target_key = CacheKey::new(
                    clip.media_id,
                    slot.snapped_frame,
                    slot.tile_size,
                    slot.pixel_format,
                );
                wanted_keys.insert(target_key);
                if slot.in_visible_viewport {
                    hot_keys.insert(target_key);
                } else {
                    warm_keys.insert(target_key);
                }
                let resolution = self.cache.lookup_with_fallback(
                    target_key,
                    stream,
                    max_fallback_distance_frames,
                );
                match resolution {
                    FallbackResolution::ExactHit { .. } => exact_hits += 1,
                    FallbackResolution::SameGopKeyframe { .. }
                    | FallbackResolution::NearestCachedFrame { .. }
                    | FallbackResolution::PosterFrame { .. } => {
                        fallback_hits += 1;
                        let cost = stream.estimate_decode_cost_us(slot.snapped_frame);
                        self.scheduler.enqueue(
                            target_key,
                            clip.clip_id,
                            slot.priority,
                            slot.timeline_us,
                            slot.is_keyframe,
                            cost,
                        );
                        enqueued_decodes += 1;
                    }
                    FallbackResolution::PlaceholderPending => {
                        placeholders += 1;
                        let cost = stream.estimate_decode_cost_us(slot.snapped_frame);
                        self.scheduler.enqueue(
                            target_key,
                            clip.clip_id,
                            slot.priority,
                            slot.timeline_us,
                            slot.is_keyframe,
                            cost,
                        );
                        enqueued_decodes += 1;
                    }
                }
                render_states.push(SlotRenderState {
                    slot_index: slot.slot_index,
                    timeline_us: slot.timeline_us,
                    target_key,
                    resolution,
                });
            }
            plans.push(plan);
        }

        let cancelled_decodes = self.scheduler.cancel_not_in_set(&wanted_keys);
        self.cache.demote_outside_set(&hot_keys, &warm_keys);
        self.last_zoom_pps_milli = Some(zoom.pixels_per_second_milli);

        Ok(ViewportSyncResult {
            plans,
            render_states,
            enqueued_decodes,
            cancelled_decodes,
            exact_hits,
            fallback_hits,
            placeholders,
        })
    }

    pub fn complete_decode(
        &mut self,
        request: &DecodeRequest,
        content_checksum: u64,
    ) -> Result<EvictionReport, FilmstripError> {
        let tier = match request.priority {
            DecodePriority::CriticalPlayhead
            | DecodePriority::VisibleViewport
            | DecodePriority::VisibleFallback => CacheTier::HotViewport,
            DecodePriority::OverscanPrefetch => CacheTier::WarmOverscan,
            DecodePriority::BackgroundKeyframe => CacheTier::ColdKeyframeIndex,
        };
        self.cache.insert_ready(
            request.key,
            tier,
            request.estimated_cost_us,
            request.is_keyframe,
            content_checksum,
        )
    }

    pub fn audit(&self) -> AuditReport {
        let mut findings = Vec::new();
        let stats = self.cache.stats();
        let budget = self.cache.budget();

        if stats.total_bytes > budget.max_memory_bytes {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "CACHE_OVER_BUDGET",
                message: format!(
                    "缓存占用 {} 字节超出硬上限 {} 字节",
                    stats.total_bytes, budget.max_memory_bytes
                ),
            });
        } else if stats.total_bytes > budget.soft_limit_bytes() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Warning,
                code: "CACHE_ABOVE_SOFT_WATERMARK",
                message: format!(
                    "缓存占用 {} 字节高于软水位 {} 字节",
                    stats.total_bytes,
                    budget.soft_limit_bytes()
                ),
            });
        }

        let mut accounted_bytes = 0u64;
        let mut keyframe_entries = 0usize;
        for (key, entry) in self.cache.all_entries() {
            accounted_bytes = accounted_bytes.saturating_add(entry.byte_size);
            if entry.is_keyframe {
                keyframe_entries += 1;
            }
            if !self.streams.contains_key(&key.media_id) {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Warning,
                    code: "ORPHAN_CACHE_ENTRY",
                    message: format!("缓存条目引用了未注册的视频素材 {}", key.media_id.0),
                });
            }
        }
        if accounted_bytes != stats.total_bytes {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "BYTE_ACCOUNTING_DRIFT",
                message: format!(
                    "缓存字节记账不一致：累计 {}，记录 {}",
                    accounted_bytes, stats.total_bytes
                ),
            });
        }

        let keyframe_ratio_bps = if stats.entry_count == 0 {
            0
        } else {
            ((keyframe_entries as u128 * u128::from(BPS_SCALE)) / stats.entry_count as u128) as u32
        };

        let ok = !findings.iter().any(|f| f.severity == AuditSeverity::Error);
        AuditReport {
            ok,
            findings,
            total_bytes: stats.total_bytes,
            hit_rate_bps: stats.hit_rate_bps,
            keyframe_ratio_bps,
            state_checksum: self.cache.compute_state_checksum(),
        }
    }

    pub fn last_zoom_pps_milli(&self) -> Option<u64> {
        self.last_zoom_pps_milli
    }

    pub fn encode_manifest(&self) -> String {
        let mut lines = Vec::new();
        let mut body_hash = FNV_OFFSET_BASIS;
        for (key, entry) in self.cache.all_entries() {
            let line = format!(
                "ENTRY|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                key.media_id.0,
                key.frame_index.0,
                key.width,
                key.height,
                key.pixel_format.code(),
                entry.tier.rank(),
                entry.decode_cost_us,
                u8::from(entry.is_keyframe),
                entry.pin_count,
                entry.content_checksum
            );
            body_hash = fnv1a_str(body_hash, &line);
            lines.push(line);
        }
        let mut out = String::new();
        out.push_str(MANIFEST_HEADER);
        out.push('\n');
        out.push_str(&format!(
            "META|{}|{}|{}\n",
            lines.len(),
            self.cache.current_bytes(),
            format_args!("{:016x}", body_hash)
        ));
        for line in lines {
            out.push_str(&line);
            out.push('\n');
        }
        out
    }

    pub fn decode_manifest_entries(
        text: &str,
    ) -> Result<Vec<(CacheKey, CacheTier, u64, bool, u32, u64)>, FilmstripError> {
        let mut lines = text.lines();
        let header = lines.next().ok_or(FilmstripError::InvalidManifestFormat {
            reason: "清单内容为空",
        })?;
        if header != MANIFEST_HEADER {
            return Err(FilmstripError::InvalidManifestFormat {
                reason: "清单头标识不匹配",
            });
        }
        let meta = lines.next().ok_or(FilmstripError::InvalidManifestFormat {
            reason: "缺少清单元数据行",
        })?;
        let meta_parts: Vec<&str> = meta.split('|').collect();
        if meta_parts.len() != 4 || meta_parts[0] != "META" {
            return Err(FilmstripError::InvalidManifestFormat {
                reason: "清单元数据字段数量非法",
            });
        }
        let declared_count: usize =
            meta_parts[1]
                .parse()
                .map_err(|_| FilmstripError::InvalidManifestFormat {
                    reason: "清单条目数量解析失败",
                })?;
        let recorded_hash = u64::from_str_radix(meta_parts[3], 16).map_err(|_| {
            FilmstripError::InvalidManifestFormat {
                reason: "清单校验和十六进制格式非法",
            }
        })?;

        let mut computed_hash = FNV_OFFSET_BASIS;
        let mut decoded = Vec::with_capacity(declared_count);
        for line in lines {
            if line.is_empty() {
                continue;
            }
            computed_hash = fnv1a_str(computed_hash, line);
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() != 11 || parts[0] != "ENTRY" {
                return Err(FilmstripError::InvalidManifestFormat {
                    reason: "清单条目字段数量非法",
                });
            }
            let media_id =
                parts[1]
                    .parse::<u64>()
                    .map_err(|_| FilmstripError::InvalidManifestFormat {
                        reason: "素材标识解析失败",
                    })?;
            let frame_index =
                parts[2]
                    .parse::<u64>()
                    .map_err(|_| FilmstripError::InvalidManifestFormat {
                        reason: "帧索引解析失败",
                    })?;
            let width =
                parts[3]
                    .parse::<u32>()
                    .map_err(|_| FilmstripError::InvalidManifestFormat {
                        reason: "缩略图宽度解析失败",
                    })?;
            let height =
                parts[4]
                    .parse::<u32>()
                    .map_err(|_| FilmstripError::InvalidManifestFormat {
                        reason: "缩略图高度解析失败",
                    })?;
            let fmt_code =
                parts[5]
                    .parse::<u8>()
                    .map_err(|_| FilmstripError::InvalidManifestFormat {
                        reason: "像素格式编码解析失败",
                    })?;
            let pixel_format = VideoPixelFormat::from_code(fmt_code).ok_or(
                FilmstripError::InvalidManifestFormat {
                    reason: "未知像素格式编码",
                },
            )?;
            let tier_rank =
                parts[6]
                    .parse::<u8>()
                    .map_err(|_| FilmstripError::InvalidManifestFormat {
                        reason: "缓存层级编码解析失败",
                    })?;
            let tier = match tier_rank {
                3 => CacheTier::HotViewport,
                2 => CacheTier::WarmOverscan,
                1 => CacheTier::ColdKeyframeIndex,
                0 => CacheTier::DiskBacking,
                _ => {
                    return Err(FilmstripError::InvalidManifestFormat {
                        reason: "未知缓存层级编码",
                    });
                }
            };
            let decode_cost_us =
                parts[7]
                    .parse::<u64>()
                    .map_err(|_| FilmstripError::InvalidManifestFormat {
                        reason: "解码耗时解析失败",
                    })?;
            let is_keyframe = match parts[8] {
                "1" => true,
                "0" => false,
                _ => {
                    return Err(FilmstripError::InvalidManifestFormat {
                        reason: "关键帧标志非法",
                    });
                }
            };
            let pin_count =
                parts[9]
                    .parse::<u32>()
                    .map_err(|_| FilmstripError::InvalidManifestFormat {
                        reason: "固定计数解析失败",
                    })?;
            let content_checksum =
                parts[10]
                    .parse::<u64>()
                    .map_err(|_| FilmstripError::InvalidManifestFormat {
                        reason: "帧内容校验和解析失败",
                    })?;
            let size = ThumbnailSize::new(width, height)?;
            decoded.push((
                CacheKey::new(
                    MediaId(media_id),
                    FrameIndex(frame_index),
                    size,
                    pixel_format,
                ),
                tier,
                decode_cost_us,
                is_keyframe,
                pin_count,
                content_checksum,
            ));
        }

        if decoded.len() != declared_count {
            return Err(FilmstripError::InvalidManifestFormat {
                reason: "清单实际条目数与元数据声明不一致",
            });
        }
        if recorded_hash != computed_hash {
            return Err(FilmstripError::ChecksumMismatch {
                recorded: recorded_hash,
                computed: computed_hash,
            });
        }
        Ok(decoded)
    }
}

#[cfg(test)]
mod tests;
