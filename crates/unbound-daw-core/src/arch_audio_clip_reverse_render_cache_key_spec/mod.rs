use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_PRIMARY: u64 = 0xcbf29ce484222325;
const FNV_PRIME_PRIMARY: u64 = 0x100000001b3;
const FNV_OFFSET_SECONDARY: u64 = 0x84222325cbf29ce4;
const FNV_PRIME_SECONDARY: u64 = 0x00000100000001b3;
const SPLITMIX_INC: u64 = 0x9e3779b97f4a7c15;
const SPLITMIX_MUL1: u64 = 0xbf58476d1ce4e5b9;
const SPLITMIX_MUL2: u64 = 0x94d049bb133111eb;
const DEFAULT_TIME_RATIO_PPM: u32 = 1_000_000;
const MIN_TIME_RATIO_PPM: u32 = 125_000;
const MAX_TIME_RATIO_PPM: u32 = 8_000_000;
const MIN_PITCH_CENTS: i32 = -2400;
const MAX_PITCH_CENTS: i32 = 2400;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MAX_CHANNEL_COUNT: u16 = 64;
const MAX_TRANSIENT_BPS: u16 = 10_000;
const MAX_WINDOW_FRAMES: u32 = 65_536;
const MIN_WINDOW_FRAMES: u32 = 64;
const MAX_SCHEMA_VERSION: u16 = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReverseCacheError {
    EmptySourceAssetId,
    InvalidSchemaVersion(u16),
    InvalidSampleRate(u32),
    InvalidSourceRange {
        start: u64,
        end: u64,
    },
    SourceRangeOutOfBounds {
        end: u64,
        total: u64,
    },
    InvalidChannelCount {
        source: u16,
        target: u16,
    },
    EmptyChannelRoutes,
    ChannelIndexOutOfBounds {
        route_index: usize,
        channel: u16,
        limit: u16,
    },
    DuplicateTargetChannel {
        target_channel: u16,
    },
    InvalidStretchRatio(String),
    InvalidStretchPitchCents(i32),
    InvalidStretchWindow {
        window_frames: u32,
        hop_frames: u32,
    },
    InvalidTransientSensitivity(u16),
    InvalidFadeLength {
        fade_in: u64,
        fade_out: u64,
        output_frames: u64,
    },
    InvalidFingerprintFormat(String),
    FrameIndexOutOfBounds {
        offset: u64,
        length: u64,
    },
    SourceFrameNotInRange {
        frame: u64,
        start: u64,
        end: u64,
    },
    InvalidChunkSize(u64),
    ChunkBufferSizeMismatch {
        required: usize,
        actual: usize,
    },
    NonFiniteSample {
        sample_index: usize,
    },
    ChunkChecksumMismatch {
        chunk_index: u32,
        required: u64,
        actual: u64,
    },
    MissingChunk {
        chunk_index: u32,
    },
    DuplicateOrOverlappingChunk {
        chunk_index: u32,
    },
    ChunkCoverageMismatch {
        target_frames: u64,
        covered_frames: u64,
    },
    ChunkChannelMismatch {
        chunk_index: u32,
        required: u16,
        actual: u16,
    },
    InvalidCacheBudget {
        max_entries: usize,
        max_bytes: u64,
    },
    EntryTooLargeForBudget {
        entry_bytes: u64,
        max_bytes: u64,
    },
    CacheEntryNotFound(String),
    InsufficientEvictableSpace {
        needed_bytes: u64,
        remaining_bytes: u64,
    },
    ArithmeticOverflow(String),
    InvariantViolation(String),
}

impl fmt::Display for ReverseCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySourceAssetId => write!(f, "源音频资产标识不能为空"),
            Self::InvalidSchemaVersion(v) => write!(f, "缓存键规范版本号无效：{}", v),
            Self::InvalidSampleRate(sr) => write!(f, "源音频采样率超出允许范围：{} Hz", sr),
            Self::InvalidSourceRange { start, end } => {
                write!(f, "源帧区间非法：起始帧 {} 必须小于结束帧 {}", start, end)
            }
            Self::SourceRangeOutOfBounds { end, total } => {
                write!(f, "源帧区间越界：结束帧 {} 超过总帧数 {}", end, total)
            }
            Self::InvalidChannelCount { source, target } => {
                write!(f, "声道数量非法：源声道 {}，目标声道 {}", source, target)
            }
            Self::EmptyChannelRoutes => write!(f, "声道映射路由表不能为空"),
            Self::ChannelIndexOutOfBounds {
                route_index,
                channel,
                limit,
            } => write!(
                f,
                "第 {} 条声道路由越界：声道索引 {} 超过上限 {}",
                route_index, channel, limit
            ),
            Self::DuplicateTargetChannel { target_channel } => {
                write!(f, "目标声道索引 {} 存在重复映射路由", target_channel)
            }
            Self::InvalidStretchRatio(detail) => {
                write!(f, "时间拉伸倍率参数非法：{}", detail)
            }
            Self::InvalidStretchPitchCents(cents) => {
                write!(f, "音高偏移音分值超出范围：{}", cents)
            }
            Self::InvalidStretchWindow {
                window_frames,
                hop_frames,
            } => write!(
                f,
                "时间拉伸窗口参数非法：窗口帧数 {}，步进帧数 {}",
                window_frames, hop_frames
            ),
            Self::InvalidTransientSensitivity(bps) => {
                write!(f, "瞬态灵敏度基点超出范围：{}", bps)
            }
            Self::InvalidFadeLength {
                fade_in,
                fade_out,
                output_frames,
            } => write!(
                f,
                "淡入淡出总长度越界：淡入 {} + 淡出 {} 超过输出总帧数 {}",
                fade_in, fade_out, output_frames
            ),
            Self::InvalidFingerprintFormat(text) => {
                write!(f, "缓存键指纹十六进制格式无效：{}", text)
            }
            Self::FrameIndexOutOfBounds { offset, length } => {
                write!(f, "输出帧偏移 {} 越界，区间总长度 {}", offset, length)
            }
            Self::SourceFrameNotInRange { frame, start, end } => {
                write!(f, "源帧索引 {} 不在区间 [{}, {}) 内", frame, start, end)
            }
            Self::InvalidChunkSize(size) => write!(f, "分块读取帧数必须大于零：{}", size),
            Self::ChunkBufferSizeMismatch { required, actual } => {
                write!(
                    f,
                    "分块采样缓冲区长度不匹配：期望 {} 个采样，实际 {} 个采样",
                    required, actual
                )
            }
            Self::NonFiniteSample { sample_index } => {
                write!(f, "分块采样数据包含非有限数值，索引：{}", sample_index)
            }
            Self::ChunkChecksumMismatch {
                chunk_index,
                required,
                actual,
            } => write!(
                f,
                "第 {} 块采样校验和不匹配：期望 {:016x}，实际 {:016x}",
                chunk_index, required, actual
            ),
            Self::MissingChunk { chunk_index } => {
                write!(f, "分块读取完整性校验失败，缺失分块索引：{}", chunk_index)
            }
            Self::DuplicateOrOverlappingChunk { chunk_index } => {
                write!(f, "分块索引 {} 存在重复或区间重叠", chunk_index)
            }
            Self::ChunkCoverageMismatch {
                target_frames,
                covered_frames,
            } => write!(
                f,
                "分块覆盖帧数不匹配：期望 {} 帧，实际覆盖 {} 帧",
                target_frames, covered_frames
            ),
            Self::ChunkChannelMismatch {
                chunk_index,
                required,
                actual,
            } => write!(
                f,
                "第 {} 块声道数不匹配：期望 {}，实际 {}",
                chunk_index, required, actual
            ),
            Self::InvalidCacheBudget {
                max_entries,
                max_bytes,
            } => write!(
                f,
                "缓存预算配置非法：最大条目数 {}，最大字节数 {}",
                max_entries, max_bytes
            ),
            Self::EntryTooLargeForBudget {
                entry_bytes,
                max_bytes,
            } => write!(
                f,
                "单个缓存条目字节数 {} 超过缓存总上限 {}",
                entry_bytes, max_bytes
            ),
            Self::CacheEntryNotFound(key) => {
                write!(f, "未找到对应的缓存条目指纹：{}", key)
            }
            Self::InsufficientEvictableSpace {
                needed_bytes,
                remaining_bytes,
            } => write!(
                f,
                "可淘汰空间不足：目标预算 {} 字节，锁定后仍占用 {} 字节",
                needed_bytes, remaining_bytes
            ),
            Self::ArithmeticOverflow(detail) => {
                write!(f, "计算发生整数溢出：{}", detail)
            }
            Self::InvariantViolation(detail) => {
                write!(f, "缓存内部不变量被破坏：{}", detail)
            }
        }
    }
}

impl Error for ReverseCacheError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SourceRange {
    pub start_frame: u64,
    pub end_frame: u64,
}

impl SourceRange {
    pub fn new(start_frame: u64, end_frame: u64) -> Result<Self, ReverseCacheError> {
        if start_frame >= end_frame {
            return Err(ReverseCacheError::InvalidSourceRange {
                start: start_frame,
                end: end_frame,
            });
        }
        Ok(Self {
            start_frame,
            end_frame,
        })
    }

    pub fn len(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn overlaps(&self, other: Self) -> bool {
        self.start_frame < other.end_frame && other.start_frame < self.end_frame
    }

    pub fn contains_frame(&self, frame: u64) -> bool {
        frame >= self.start_frame && frame < self.end_frame
    }

    pub fn intersection(&self, other: Self) -> Option<Self> {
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

    pub fn validate_within(&self, total_source_frames: u64) -> Result<(), ReverseCacheError> {
        if self.start_frame >= self.end_frame {
            return Err(ReverseCacheError::InvalidSourceRange {
                start: self.start_frame,
                end: self.end_frame,
            });
        }
        if self.end_frame > total_source_frames {
            return Err(ReverseCacheError::SourceRangeOutOfBounds {
                end: self.end_frame,
                total: total_source_frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChannelRoute {
    pub source_channel: u16,
    pub target_channel: u16,
    pub gain_milli_db: i32,
    pub invert_phase: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMappingSpec {
    pub source_channels: u16,
    pub target_channels: u16,
    pub routes: Vec<ChannelRoute>,
}

impl ChannelMappingSpec {
    pub fn identity(channels: u16) -> Result<Self, ReverseCacheError> {
        if channels == 0 || channels > MAX_CHANNEL_COUNT {
            return Err(ReverseCacheError::InvalidChannelCount {
                source: channels,
                target: channels,
            });
        }
        let mut routes = Vec::with_capacity(usize::from(channels));
        let mut ch = 0u16;
        while ch < channels {
            routes.push(ChannelRoute {
                source_channel: ch,
                target_channel: ch,
                gain_milli_db: 0,
                invert_phase: false,
            });
            ch += 1;
        }
        Ok(Self {
            source_channels: channels,
            target_channels: channels,
            routes,
        })
    }

    pub fn validate_and_canonicalize(&self) -> Result<Self, ReverseCacheError> {
        if self.source_channels == 0
            || self.source_channels > MAX_CHANNEL_COUNT
            || self.target_channels == 0
            || self.target_channels > MAX_CHANNEL_COUNT
        {
            return Err(ReverseCacheError::InvalidChannelCount {
                source: self.source_channels,
                target: self.target_channels,
            });
        }
        if self.routes.is_empty() {
            return Err(ReverseCacheError::EmptyChannelRoutes);
        }
        let mut seen_targets = BTreeSet::new();
        let mut sorted = Vec::with_capacity(self.routes.len());
        for (idx, route) in self.routes.iter().enumerate() {
            if route.source_channel >= self.source_channels {
                return Err(ReverseCacheError::ChannelIndexOutOfBounds {
                    route_index: idx,
                    channel: route.source_channel,
                    limit: self.source_channels,
                });
            }
            if route.target_channel >= self.target_channels {
                return Err(ReverseCacheError::ChannelIndexOutOfBounds {
                    route_index: idx,
                    channel: route.target_channel,
                    limit: self.target_channels,
                });
            }
            if !seen_targets.insert(route.target_channel) {
                return Err(ReverseCacheError::DuplicateTargetChannel {
                    target_channel: route.target_channel,
                });
            }
            sorted.push(*route);
        }
        sorted.sort_by_key(|r| (r.target_channel, r.source_channel));
        Ok(Self {
            source_channels: self.source_channels,
            target_channels: self.target_channels,
            routes: sorted,
        })
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.source_channels.to_le_bytes());
        out.extend_from_slice(&self.target_channels.to_le_bytes());
        out.extend_from_slice(&(self.routes.len() as u32).to_le_bytes());
        for route in &self.routes {
            out.extend_from_slice(&route.source_channel.to_le_bytes());
            out.extend_from_slice(&route.target_channel.to_le_bytes());
            out.extend_from_slice(&route.gain_milli_db.to_le_bytes());
            out.push(u8::from(route.invert_phase));
        }
    }

    pub fn fingerprint_hash(&self) -> Result<u64, ReverseCacheError> {
        let canonical = self.validate_and_canonicalize()?;
        let mut bytes = Vec::new();
        canonical.encode_canonical(&mut bytes);
        Ok(hash_bytes_fnv1a(
            &bytes,
            FNV_OFFSET_PRIMARY,
            FNV_PRIME_PRIMARY,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StretchAlgorithm {
    Bypass,
    PhaseVocoder,
    Wsola,
    ResampleVarispeed,
    Granular,
}

impl StretchAlgorithm {
    fn tag(self) -> u8 {
        match self {
            Self::Bypass => 0,
            Self::PhaseVocoder => 1,
            Self::Wsola => 2,
            Self::ResampleVarispeed => 3,
            Self::Granular => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StretchParams {
    pub algorithm: StretchAlgorithm,
    pub time_ratio_ppm: u32,
    pub pitch_cents: i32,
    pub window_frames: u32,
    pub hop_frames: u32,
    pub preserve_formants: bool,
    pub transient_sensitivity_bps: u16,
}

impl StretchParams {
    pub fn bypass() -> Self {
        Self {
            algorithm: StretchAlgorithm::Bypass,
            time_ratio_ppm: DEFAULT_TIME_RATIO_PPM,
            pitch_cents: 0,
            window_frames: 0,
            hop_frames: 0,
            preserve_formants: false,
            transient_sensitivity_bps: 0,
        }
    }

    pub fn from_ratio_f64(
        algorithm: StretchAlgorithm,
        ratio: f64,
        pitch_cents: i32,
        window_frames: u32,
        hop_frames: u32,
        preserve_formants: bool,
        transient_sensitivity_bps: u16,
    ) -> Result<Self, ReverseCacheError> {
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(ReverseCacheError::InvalidStretchRatio(format!(
                "倍率必须为有限正数，实际值：{}",
                ratio
            )));
        }
        let scaled = (ratio * (DEFAULT_TIME_RATIO_PPM as f64)).round();
        if !scaled.is_finite()
            || scaled < (MIN_TIME_RATIO_PPM as f64)
            || scaled > (MAX_TIME_RATIO_PPM as f64)
        {
            return Err(ReverseCacheError::InvalidStretchRatio(format!(
                "倍率换算后超出允许范围 [{}, {}] ppm",
                MIN_TIME_RATIO_PPM, MAX_TIME_RATIO_PPM
            )));
        }
        let candidate = Self {
            algorithm,
            time_ratio_ppm: scaled as u32,
            pitch_cents,
            window_frames,
            hop_frames,
            preserve_formants,
            transient_sensitivity_bps,
        };
        candidate.validate_and_canonicalize()
    }

    pub fn validate_and_canonicalize(&self) -> Result<Self, ReverseCacheError> {
        if self.algorithm == StretchAlgorithm::Bypass {
            return Ok(Self::bypass());
        }
        if self.time_ratio_ppm < MIN_TIME_RATIO_PPM || self.time_ratio_ppm > MAX_TIME_RATIO_PPM {
            return Err(ReverseCacheError::InvalidStretchRatio(format!(
                "倍率 {} ppm 超出允许范围 [{}, {}]",
                self.time_ratio_ppm, MIN_TIME_RATIO_PPM, MAX_TIME_RATIO_PPM
            )));
        }
        if self.pitch_cents < MIN_PITCH_CENTS || self.pitch_cents > MAX_PITCH_CENTS {
            return Err(ReverseCacheError::InvalidStretchPitchCents(
                self.pitch_cents,
            ));
        }
        if self.transient_sensitivity_bps > MAX_TRANSIENT_BPS {
            return Err(ReverseCacheError::InvalidTransientSensitivity(
                self.transient_sensitivity_bps,
            ));
        }
        let is_windowed = matches!(
            self.algorithm,
            StretchAlgorithm::PhaseVocoder | StretchAlgorithm::Wsola | StretchAlgorithm::Granular
        );
        if is_windowed {
            if self.window_frames < MIN_WINDOW_FRAMES
                || self.window_frames > MAX_WINDOW_FRAMES
                || self.hop_frames == 0
                || self.hop_frames > self.window_frames
            {
                return Err(ReverseCacheError::InvalidStretchWindow {
                    window_frames: self.window_frames,
                    hop_frames: self.hop_frames,
                });
            }
            Ok(*self)
        } else {
            Ok(Self {
                algorithm: self.algorithm,
                time_ratio_ppm: self.time_ratio_ppm,
                pitch_cents: self.pitch_cents,
                window_frames: 0,
                hop_frames: 0,
                preserve_formants: false,
                transient_sensitivity_bps: 0,
            })
        }
    }

    pub fn output_frames_for(&self, input_frames: u64) -> Result<u64, ReverseCacheError> {
        let canonical = self.validate_and_canonicalize()?;
        if canonical.algorithm == StretchAlgorithm::Bypass {
            return Ok(input_frames);
        }
        let num = u128::from(input_frames)
            .checked_mul(u128::from(canonical.time_ratio_ppm))
            .ok_or_else(|| ReverseCacheError::ArithmeticOverflow("输出帧数乘法溢出".to_string()))?;
        let rounded = num
            .checked_add(u128::from(DEFAULT_TIME_RATIO_PPM / 2))
            .ok_or_else(|| ReverseCacheError::ArithmeticOverflow("输出帧数舍入溢出".to_string()))?
            / u128::from(DEFAULT_TIME_RATIO_PPM);
        let result = rounded.max(1);
        if result > u128::from(u64::MAX) {
            return Err(ReverseCacheError::ArithmeticOverflow(
                "输出帧数超出 64 位整数范围".to_string(),
            ));
        }
        Ok(result as u64)
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.push(self.algorithm.tag());
        out.extend_from_slice(&self.time_ratio_ppm.to_le_bytes());
        out.extend_from_slice(&self.pitch_cents.to_le_bytes());
        out.extend_from_slice(&self.window_frames.to_le_bytes());
        out.extend_from_slice(&self.hop_frames.to_le_bytes());
        out.push(u8::from(self.preserve_formants));
        out.extend_from_slice(&self.transient_sensitivity_bps.to_le_bytes());
    }

    pub fn fingerprint_hash(&self) -> Result<u64, ReverseCacheError> {
        let canonical = self.validate_and_canonicalize()?;
        let mut bytes = Vec::new();
        canonical.encode_canonical(&mut bytes);
        Ok(hash_bytes_fnv1a(
            &bytes,
            FNV_OFFSET_PRIMARY,
            FNV_PRIME_PRIMARY,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeEdgeMode {
    None,
    Linear,
    EqualPower,
}

impl FadeEdgeMode {
    fn tag(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Linear => 1,
            Self::EqualPower => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReverseRenderSpec {
    pub source_asset_id: String,
    pub source_content_hash: u64,
    pub source_sample_rate: u32,
    pub source_total_frames: u64,
    pub range: SourceRange,
    pub channel_mapping: ChannelMappingSpec,
    pub stretch: StretchParams,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub fade_mode: FadeEdgeMode,
    pub reverse_enabled: bool,
    pub schema_version: u16,
}

impl ReverseRenderSpec {
    pub fn canonicalize(&self) -> Result<Self, ReverseCacheError> {
        let trimmed_id = self.source_asset_id.trim().to_string();
        if trimmed_id.is_empty() {
            return Err(ReverseCacheError::EmptySourceAssetId);
        }
        if self.schema_version == 0 || self.schema_version > MAX_SCHEMA_VERSION {
            return Err(ReverseCacheError::InvalidSchemaVersion(self.schema_version));
        }
        if self.source_sample_rate < MIN_SAMPLE_RATE || self.source_sample_rate > MAX_SAMPLE_RATE {
            return Err(ReverseCacheError::InvalidSampleRate(
                self.source_sample_rate,
            ));
        }
        self.range.validate_within(self.source_total_frames)?;
        let channel_mapping = self.channel_mapping.validate_and_canonicalize()?;
        let stretch = self.stretch.validate_and_canonicalize()?;
        let output_frames = stretch.output_frames_for(self.range.len())?;
        let fade_total = self
            .fade_in_frames
            .checked_add(self.fade_out_frames)
            .ok_or_else(|| {
                ReverseCacheError::ArithmeticOverflow("淡入淡出帧数相加溢出".to_string())
            })?;
        if fade_total > output_frames {
            return Err(ReverseCacheError::InvalidFadeLength {
                fade_in: self.fade_in_frames,
                fade_out: self.fade_out_frames,
                output_frames,
            });
        }
        let fade_mode = if self.fade_in_frames == 0 && self.fade_out_frames == 0 {
            FadeEdgeMode::None
        } else {
            self.fade_mode
        };
        Ok(Self {
            source_asset_id: trimmed_id,
            source_content_hash: self.source_content_hash,
            source_sample_rate: self.source_sample_rate,
            source_total_frames: self.source_total_frames,
            range: self.range,
            channel_mapping,
            stretch,
            fade_in_frames: self.fade_in_frames,
            fade_out_frames: self.fade_out_frames,
            fade_mode,
            reverse_enabled: self.reverse_enabled,
            schema_version: self.schema_version,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CacheKeyFingerprint {
    pub primary_hash: u64,
    pub secondary_hash: u64,
    pub canonical_byte_len: u32,
}

impl CacheKeyFingerprint {
    pub fn to_hex_string(&self) -> String {
        format!("{:016x}{:016x}", self.primary_hash, self.secondary_hash)
    }

    pub fn from_hex_string(text: &str, canonical_byte_len: u32) -> Result<Self, ReverseCacheError> {
        let trimmed = text.trim();
        if trimmed.len() != 32 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ReverseCacheError::InvalidFingerprintFormat(
                text.to_string(),
            ));
        }
        let primary = match u64::from_str_radix(&trimmed[0..16], 16) {
            Ok(v) => v,
            Err(_) => {
                return Err(ReverseCacheError::InvalidFingerprintFormat(
                    text.to_string(),
                ));
            }
        };
        let secondary = match u64::from_str_radix(&trimmed[16..32], 16) {
            Ok(v) => v,
            Err(_) => {
                return Err(ReverseCacheError::InvalidFingerprintFormat(
                    text.to_string(),
                ));
            }
        };
        Ok(Self {
            primary_hash: primary,
            secondary_hash: secondary,
            canonical_byte_len,
        })
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(SPLITMIX_INC);
    x = (x ^ (x >> 30)).wrapping_mul(SPLITMIX_MUL1);
    x = (x ^ (x >> 27)).wrapping_mul(SPLITMIX_MUL2);
    x ^ (x >> 31)
}

fn hash_bytes_fnv1a(bytes: &[u8], offset: u64, prime: u64) -> u64 {
    let mut state = offset;
    for byte in bytes {
        state ^= u64::from(*byte);
        state = state.wrapping_mul(prime);
    }
    splitmix64(state)
}

pub fn compute_cache_key(
    spec: &ReverseRenderSpec,
) -> Result<(CacheKeyFingerprint, Vec<u8>), ReverseCacheError> {
    let canonical = spec.canonicalize()?;
    let mut bytes = Vec::with_capacity(128);
    bytes.extend_from_slice(b"URRC");
    bytes.extend_from_slice(&canonical.schema_version.to_le_bytes());
    let id_bytes = canonical.source_asset_id.as_bytes();
    bytes.extend_from_slice(&(id_bytes.len() as u32).to_le_bytes());
    bytes.extend_from_slice(id_bytes);
    bytes.extend_from_slice(&canonical.source_content_hash.to_le_bytes());
    bytes.extend_from_slice(&canonical.source_sample_rate.to_le_bytes());
    bytes.extend_from_slice(&canonical.source_total_frames.to_le_bytes());
    bytes.extend_from_slice(&canonical.range.start_frame.to_le_bytes());
    bytes.extend_from_slice(&canonical.range.end_frame.to_le_bytes());
    canonical.channel_mapping.encode_canonical(&mut bytes);
    canonical.stretch.encode_canonical(&mut bytes);
    bytes.extend_from_slice(&canonical.fade_in_frames.to_le_bytes());
    bytes.extend_from_slice(&canonical.fade_out_frames.to_le_bytes());
    bytes.push(canonical.fade_mode.tag());
    bytes.push(u8::from(canonical.reverse_enabled));
    let primary_hash = hash_bytes_fnv1a(&bytes, FNV_OFFSET_PRIMARY, FNV_PRIME_PRIMARY);
    let secondary_hash = hash_bytes_fnv1a(&bytes, FNV_OFFSET_SECONDARY, FNV_PRIME_SECONDARY);
    let fingerprint = CacheKeyFingerprint {
        primary_hash,
        secondary_hash,
        canonical_byte_len: bytes.len() as u32,
    };
    Ok((fingerprint, bytes))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReverseFrameMapper {
    pub range: SourceRange,
    pub reverse_enabled: bool,
}

impl ReverseFrameMapper {
    pub fn new(range: SourceRange, reverse_enabled: bool) -> Result<Self, ReverseCacheError> {
        if range.start_frame >= range.end_frame {
            return Err(ReverseCacheError::InvalidSourceRange {
                start: range.start_frame,
                end: range.end_frame,
            });
        }
        Ok(Self {
            range,
            reverse_enabled,
        })
    }

    pub fn output_to_source_frame(&self, output_offset: u64) -> Result<u64, ReverseCacheError> {
        let len = self.range.len();
        if output_offset >= len {
            return Err(ReverseCacheError::FrameIndexOutOfBounds {
                offset: output_offset,
                length: len,
            });
        }
        if self.reverse_enabled {
            Ok(self.range.end_frame - 1 - output_offset)
        } else {
            Ok(self.range.start_frame + output_offset)
        }
    }

    pub fn source_to_output_offset(&self, source_frame: u64) -> Result<u64, ReverseCacheError> {
        if !self.range.contains_frame(source_frame) {
            return Err(ReverseCacheError::SourceFrameNotInRange {
                frame: source_frame,
                start: self.range.start_frame,
                end: self.range.end_frame,
            });
        }
        if self.reverse_enabled {
            Ok(self.range.end_frame - 1 - source_frame)
        } else {
            Ok(source_frame - self.range.start_frame)
        }
    }

    pub fn map_output_chunk_to_source(
        &self,
        out_start: u64,
        out_frames: u64,
    ) -> Result<(SourceRange, bool), ReverseCacheError> {
        if out_frames == 0 {
            return Err(ReverseCacheError::InvalidChunkSize(0));
        }
        let len = self.range.len();
        let out_end = out_start.checked_add(out_frames).ok_or_else(|| {
            ReverseCacheError::ArithmeticOverflow("输出分块结束偏移溢出".to_string())
        })?;
        if out_end > len {
            return Err(ReverseCacheError::FrameIndexOutOfBounds {
                offset: out_end - 1,
                length: len,
            });
        }
        if self.reverse_enabled {
            let src_end = self.range.end_frame - out_start;
            let src_start = src_end - out_frames;
            Ok((SourceRange::new(src_start, src_end)?, true))
        } else {
            let src_start = self.range.start_frame + out_start;
            let src_end = src_start + out_frames;
            Ok((SourceRange::new(src_start, src_end)?, false))
        }
    }

    pub fn verify_involution(&self, output_offset: u64) -> Result<bool, ReverseCacheError> {
        let src = self.output_to_source_frame(output_offset)?;
        let round_trip = self.source_to_output_offset(src)?;
        Ok(round_trip == output_offset)
    }

    pub fn symmetry_pair(&self, output_offset: u64) -> Result<(u64, u64), ReverseCacheError> {
        let len = self.range.len();
        if output_offset >= len {
            return Err(ReverseCacheError::FrameIndexOutOfBounds {
                offset: output_offset,
                length: len,
            });
        }
        let mirror = len - 1 - output_offset;
        Ok((output_offset, mirror))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkSpec {
    pub chunk_index: u32,
    pub start_frame: u64,
    pub frame_count: u64,
    pub channels: u16,
    pub target_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkReadPlan {
    pub total_frames: u64,
    pub chunk_size_frames: u64,
    pub channels: u16,
    pub chunks: Vec<ChunkSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkReadReport {
    pub verified_chunks: u32,
    pub total_frames: u64,
    pub total_bytes: u64,
    pub tail_frames: u64,
    pub aggregate_checksum: u64,
}

pub fn build_chunk_read_plan(
    total_frames: u64,
    chunk_size_frames: u64,
    channels: u16,
) -> Result<ChunkReadPlan, ReverseCacheError> {
    if total_frames == 0 {
        return Err(ReverseCacheError::InvalidSourceRange { start: 0, end: 0 });
    }
    if chunk_size_frames == 0 {
        return Err(ReverseCacheError::InvalidChunkSize(0));
    }
    if channels == 0 || channels > MAX_CHANNEL_COUNT {
        return Err(ReverseCacheError::InvalidChannelCount {
            source: channels,
            target: channels,
        });
    }
    let mut chunks = Vec::new();
    let mut cursor = 0u64;
    let mut index = 0u32;
    while cursor < total_frames {
        let remaining = total_frames - cursor;
        let frame_count = remaining.min(chunk_size_frames);
        chunks.push(ChunkSpec {
            chunk_index: index,
            start_frame: cursor,
            frame_count,
            channels,
            target_checksum: 0,
        });
        cursor = cursor
            .checked_add(frame_count)
            .ok_or_else(|| ReverseCacheError::ArithmeticOverflow("分块游标累加溢出".to_string()))?;
        index = index
            .checked_add(1)
            .ok_or_else(|| ReverseCacheError::ArithmeticOverflow("分块索引累加溢出".to_string()))?;
    }
    Ok(ChunkReadPlan {
        total_frames,
        chunk_size_frames,
        channels,
        chunks,
    })
}

pub fn validate_chunk_samples(
    samples: &[f32],
    target_frames: u64,
    channels: u16,
    target_checksum: Option<u64>,
) -> Result<u64, ReverseCacheError> {
    if channels == 0 || channels > MAX_CHANNEL_COUNT {
        return Err(ReverseCacheError::InvalidChannelCount {
            source: channels,
            target: channels,
        });
    }
    let target_u64 = target_frames
        .checked_mul(u64::from(channels))
        .ok_or_else(|| ReverseCacheError::ArithmeticOverflow("采样数乘法溢出".to_string()))?;
    let target_len = usize::try_from(target_u64)
        .map_err(|_| ReverseCacheError::ArithmeticOverflow("采样数超出平台索引范围".to_string()))?;
    if samples.len() != target_len {
        return Err(ReverseCacheError::ChunkBufferSizeMismatch {
            required: target_len,
            actual: samples.len(),
        });
    }
    let mut hash = FNV_OFFSET_PRIMARY;
    for (idx, sample) in samples.iter().enumerate() {
        if !sample.is_finite() {
            return Err(ReverseCacheError::NonFiniteSample { sample_index: idx });
        }
        let normalized = if *sample == 0.0 { 0.0f32 } else { *sample };
        for byte in normalized.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME_PRIMARY);
        }
    }
    let actual_checksum = splitmix64(hash);
    if let Some(target_sum) = target_checksum {
        if actual_checksum != target_sum {
            return Err(ReverseCacheError::ChunkChecksumMismatch {
                chunk_index: 0,
                required: target_sum,
                actual: actual_checksum,
            });
        }
    }
    Ok(actual_checksum)
}

pub fn validate_chunk_coverage(
    plan: &ChunkReadPlan,
    observed: &[ChunkSpec],
) -> Result<ChunkReadReport, ReverseCacheError> {
    let mut by_index = BTreeMap::new();
    for spec in observed {
        if spec.channels != plan.channels {
            return Err(ReverseCacheError::ChunkChannelMismatch {
                chunk_index: spec.chunk_index,
                required: plan.channels,
                actual: spec.channels,
            });
        }
        if by_index.insert(spec.chunk_index, *spec).is_some() {
            return Err(ReverseCacheError::DuplicateOrOverlappingChunk {
                chunk_index: spec.chunk_index,
            });
        }
    }
    let mut covered_frames = 0u64;
    let mut aggregate = FNV_OFFSET_SECONDARY;
    let mut tail_frames = 0u64;
    for planned in &plan.chunks {
        let actual = match by_index.get(&planned.chunk_index) {
            Some(v) => v,
            None => {
                return Err(ReverseCacheError::MissingChunk {
                    chunk_index: planned.chunk_index,
                });
            }
        };
        if actual.start_frame != planned.start_frame || actual.frame_count != planned.frame_count {
            return Err(ReverseCacheError::DuplicateOrOverlappingChunk {
                chunk_index: planned.chunk_index,
            });
        }
        if planned.target_checksum != 0 && actual.target_checksum != planned.target_checksum {
            return Err(ReverseCacheError::ChunkChecksumMismatch {
                chunk_index: planned.chunk_index,
                required: planned.target_checksum,
                actual: actual.target_checksum,
            });
        }
        covered_frames = covered_frames
            .checked_add(actual.frame_count)
            .ok_or_else(|| ReverseCacheError::ArithmeticOverflow("覆盖帧数累加溢出".to_string()))?;
        tail_frames = actual.frame_count;
        for byte in actual.target_checksum.to_le_bytes() {
            aggregate ^= u64::from(byte);
            aggregate = aggregate.wrapping_mul(FNV_PRIME_SECONDARY);
        }
    }
    if by_index.len() != plan.chunks.len() {
        return Err(ReverseCacheError::ChunkCoverageMismatch {
            target_frames: plan.total_frames,
            covered_frames,
        });
    }
    if covered_frames != plan.total_frames {
        return Err(ReverseCacheError::ChunkCoverageMismatch {
            target_frames: plan.total_frames,
            covered_frames,
        });
    }
    let total_bytes = covered_frames
        .checked_mul(u64::from(plan.channels))
        .and_then(|v| v.checked_mul(4))
        .ok_or_else(|| ReverseCacheError::ArithmeticOverflow("总字节数计算溢出".to_string()))?;
    Ok(ChunkReadReport {
        verified_chunks: plan.chunks.len() as u32,
        total_frames: covered_frames,
        total_bytes,
        tail_frames,
        aggregate_checksum: splitmix64(aggregate),
    })
}

pub fn read_and_reverse_chunk(
    source_interleaved: &[f32],
    channels: u16,
    mapper: &ReverseFrameMapper,
    out_start: u64,
    out_frames: u64,
) -> Result<Vec<f32>, ReverseCacheError> {
    if channels == 0 || channels > MAX_CHANNEL_COUNT {
        return Err(ReverseCacheError::InvalidChannelCount {
            source: channels,
            target: channels,
        });
    }
    let ch = usize::from(channels);
    if !source_interleaved.len().is_multiple_of(ch) {
        return Err(ReverseCacheError::ChunkBufferSizeMismatch {
            required: (source_interleaved.len() / ch) * ch,
            actual: source_interleaved.len(),
        });
    }
    let total_source_frames = (source_interleaved.len() / ch) as u64;
    mapper.range.validate_within(total_source_frames)?;
    let (src_range, needs_reverse) = mapper.map_output_chunk_to_source(out_start, out_frames)?;
    let out_sample_count = usize::try_from(
        out_frames
            .checked_mul(u64::from(channels))
            .ok_or_else(|| ReverseCacheError::ArithmeticOverflow("输出采样数溢出".to_string()))?,
    )
    .map_err(|_| ReverseCacheError::ArithmeticOverflow("输出采样数超出平台范围".to_string()))?;
    let mut output = Vec::with_capacity(out_sample_count);
    let mut offset = 0u64;
    while offset < out_frames {
        let src_frame = if needs_reverse {
            src_range.end_frame - 1 - offset
        } else {
            src_range.start_frame + offset
        };
        let base = (src_frame as usize) * ch;
        let mut c = 0usize;
        while c < ch {
            let sample = source_interleaved[base + c];
            if !sample.is_finite() {
                return Err(ReverseCacheError::NonFiniteSample {
                    sample_index: base + c,
                });
            }
            output.push(sample);
            c += 1;
        }
        offset += 1;
    }
    Ok(output)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvictionPolicy {
    LeastRecentlyUsed,
    LargestByteCostFirst,
    OldestInsertedFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheBudget {
    pub max_entries: usize,
    pub max_bytes: u64,
    pub policy: EvictionPolicy,
}

impl CacheBudget {
    pub fn validate(&self) -> Result<(), ReverseCacheError> {
        if self.max_entries == 0 || self.max_bytes == 0 {
            return Err(ReverseCacheError::InvalidCacheBudget {
                max_entries: self.max_entries,
                max_bytes: self.max_bytes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheEntry {
    pub key: CacheKeyFingerprint,
    pub source_asset_id: String,
    pub source_content_hash: u64,
    pub source_range: SourceRange,
    pub channel_mapping_hash: u64,
    pub stretch_hash: u64,
    pub reverse_enabled: bool,
    pub size_bytes: u64,
    pub chunk_count: u32,
    pub checksum: u64,
    pub inserted_seq: u64,
    pub last_access_seq: u64,
    pub access_count: u64,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidationScope {
    BySourceAsset {
        source_asset_id: String,
    },
    BySourceRangeOverlap {
        source_asset_id: String,
        dirty_range: SourceRange,
    },
    ByContentHashMismatch {
        source_asset_id: String,
        target_hash: u64,
    },
    ByChannelMappingHash {
        channel_mapping_hash: u64,
    },
    ByStretchHash {
        stretch_hash: u64,
    },
    ByReverseMode {
        reverse_enabled: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidationReport {
    pub removed_keys: Vec<CacheKeyFingerprint>,
    pub skipped_pinned_keys: Vec<CacheKeyFingerprint>,
    pub freed_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionReport {
    pub evicted_keys: Vec<CacheKeyFingerprint>,
    pub freed_bytes: u64,
    pub remaining_entries: usize,
    pub remaining_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    pub entry_count: usize,
    pub pinned_count: usize,
    pub total_bytes: u64,
    pub hit_count: u64,
    pub miss_count: u64,
    pub eviction_count: u64,
    pub invalidation_count: u64,
}

pub struct ReverseRenderCache {
    budget: CacheBudget,
    entries: BTreeMap<CacheKeyFingerprint, CacheEntry>,
    asset_index: BTreeMap<String, BTreeSet<CacheKeyFingerprint>>,
    total_bytes: u64,
    next_seq: u64,
    hit_count: u64,
    miss_count: u64,
    eviction_count: u64,
    invalidation_count: u64,
}

impl ReverseRenderCache {
    pub fn new(budget: CacheBudget) -> Result<Self, ReverseCacheError> {
        budget.validate()?;
        Ok(Self {
            budget,
            entries: BTreeMap::new(),
            asset_index: BTreeMap::new(),
            total_bytes: 0,
            next_seq: 1,
            hit_count: 0,
            miss_count: 0,
            eviction_count: 0,
            invalidation_count: 0,
        })
    }

    fn bump_seq(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        seq
    }

    fn remove_key_internal(&mut self, key: &CacheKeyFingerprint) -> Option<CacheEntry> {
        let entry = self.entries.remove(key)?;
        self.total_bytes = self.total_bytes.saturating_sub(entry.size_bytes);
        let remove_bucket = if let Some(bucket) = self.asset_index.get_mut(&entry.source_asset_id) {
            bucket.remove(key);
            bucket.is_empty()
        } else {
            false
        };
        if remove_bucket {
            self.asset_index.remove(&entry.source_asset_id);
        }
        Some(entry)
    }

    fn select_eviction_victim(&self) -> Option<CacheKeyFingerprint> {
        let mut best: Option<(u64, u64, CacheKeyFingerprint)> = None;
        for (key, entry) in &self.entries {
            if entry.pinned {
                continue;
            }
            let rank = match self.budget.policy {
                EvictionPolicy::LeastRecentlyUsed => {
                    (entry.last_access_seq, entry.inserted_seq, *key)
                }
                EvictionPolicy::LargestByteCostFirst => {
                    (u64::MAX - entry.size_bytes, entry.last_access_seq, *key)
                }
                EvictionPolicy::OldestInsertedFirst => {
                    (entry.inserted_seq, entry.last_access_seq, *key)
                }
            };
            let should_replace = match best {
                None => true,
                Some(current) => rank < current,
            };
            if should_replace {
                best = Some(rank);
            }
        }
        best.map(|(_, _, key)| key)
    }

    pub fn evict_to_budget(
        &mut self,
        target_entries: usize,
        target_bytes: u64,
    ) -> Result<EvictionReport, ReverseCacheError> {
        let mut evicted_keys = Vec::new();
        let mut freed_bytes = 0u64;
        while self.entries.len() > target_entries || self.total_bytes > target_bytes {
            let victim = match self.select_eviction_victim() {
                Some(k) => k,
                None => {
                    return Err(ReverseCacheError::InsufficientEvictableSpace {
                        needed_bytes: target_bytes,
                        remaining_bytes: self.total_bytes,
                    });
                }
            };
            if let Some(removed) = self.remove_key_internal(&victim) {
                freed_bytes = freed_bytes.saturating_add(removed.size_bytes);
                evicted_keys.push(victim);
                self.eviction_count = self.eviction_count.saturating_add(1);
            }
        }
        Ok(EvictionReport {
            evicted_keys,
            freed_bytes,
            remaining_entries: self.entries.len(),
            remaining_bytes: self.total_bytes,
        })
    }

    pub fn insert(
        &mut self,
        spec: &ReverseRenderSpec,
        size_bytes: u64,
        chunk_count: u32,
        checksum: u64,
        pinned: bool,
    ) -> Result<(CacheKeyFingerprint, EvictionReport), ReverseCacheError> {
        if size_bytes > self.budget.max_bytes {
            return Err(ReverseCacheError::EntryTooLargeForBudget {
                entry_bytes: size_bytes,
                max_bytes: self.budget.max_bytes,
            });
        }
        let canonical = spec.canonicalize()?;
        let (key, _) = compute_cache_key(&canonical)?;
        let channel_mapping_hash = canonical.channel_mapping.fingerprint_hash()?;
        let stretch_hash = canonical.stretch.fingerprint_hash()?;

        if self.entries.contains_key(&key) {
            let _ = self.remove_key_internal(&key);
        }

        let target_entries = self.budget.max_entries - 1;
        let target_bytes = self.budget.max_bytes - size_bytes;
        let eviction = self.evict_to_budget(target_entries, target_bytes)?;
        let seq = self.bump_seq();
        let asset_id = canonical.source_asset_id.clone();
        let entry = CacheEntry {
            key,
            source_asset_id: asset_id.clone(),
            source_content_hash: canonical.source_content_hash,
            source_range: canonical.range,
            channel_mapping_hash,
            stretch_hash,
            reverse_enabled: canonical.reverse_enabled,
            size_bytes,
            chunk_count,
            checksum,
            inserted_seq: seq,
            last_access_seq: seq,
            access_count: 0,
            pinned,
        };
        self.total_bytes = self
            .total_bytes
            .checked_add(size_bytes)
            .ok_or_else(|| ReverseCacheError::ArithmeticOverflow("缓存总字节数溢出".to_string()))?;
        self.entries.insert(key, entry);
        self.asset_index.entry(asset_id).or_default().insert(key);
        Ok((key, eviction))
    }

    pub fn get(&mut self, key: &CacheKeyFingerprint) -> Option<&CacheEntry> {
        if !self.entries.contains_key(key) {
            self.miss_count = self.miss_count.saturating_add(1);
            return None;
        }
        let seq = self.bump_seq();
        self.hit_count = self.hit_count.saturating_add(1);
        if let Some(entry) = self.entries.get_mut(key) {
            entry.last_access_seq = seq;
            entry.access_count = entry.access_count.saturating_add(1);
        }
        self.entries.get(key)
    }

    pub fn set_pinned(
        &mut self,
        key: &CacheKeyFingerprint,
        pinned: bool,
    ) -> Result<(), ReverseCacheError> {
        match self.entries.get_mut(key) {
            Some(entry) => {
                entry.pinned = pinned;
                Ok(())
            }
            None => Err(ReverseCacheError::CacheEntryNotFound(key.to_hex_string())),
        }
    }

    pub fn invalidate(
        &mut self,
        scope: &InvalidationScope,
        force_pinned: bool,
    ) -> InvalidationReport {
        let mut candidates = Vec::new();
        match scope {
            InvalidationScope::BySourceAsset { source_asset_id } => {
                if let Some(keys) = self.asset_index.get(source_asset_id.trim()) {
                    for k in keys {
                        candidates.push(*k);
                    }
                }
            }
            InvalidationScope::BySourceRangeOverlap {
                source_asset_id,
                dirty_range,
            } => {
                if let Some(keys) = self.asset_index.get(source_asset_id.trim()) {
                    for k in keys {
                        if let Some(entry) = self.entries.get(k) {
                            if entry.source_range.overlaps(*dirty_range) {
                                candidates.push(*k);
                            }
                        }
                    }
                }
            }
            InvalidationScope::ByContentHashMismatch {
                source_asset_id,
                target_hash,
            } => {
                if let Some(keys) = self.asset_index.get(source_asset_id.trim()) {
                    for k in keys {
                        if let Some(entry) = self.entries.get(k) {
                            if entry.source_content_hash != *target_hash {
                                candidates.push(*k);
                            }
                        }
                    }
                }
            }
            InvalidationScope::ByChannelMappingHash {
                channel_mapping_hash,
            } => {
                for (k, entry) in &self.entries {
                    if entry.channel_mapping_hash == *channel_mapping_hash {
                        candidates.push(*k);
                    }
                }
            }
            InvalidationScope::ByStretchHash { stretch_hash } => {
                for (k, entry) in &self.entries {
                    if entry.stretch_hash == *stretch_hash {
                        candidates.push(*k);
                    }
                }
            }
            InvalidationScope::ByReverseMode { reverse_enabled } => {
                for (k, entry) in &self.entries {
                    if entry.reverse_enabled == *reverse_enabled {
                        candidates.push(*k);
                    }
                }
            }
        }

        let mut removed_keys = Vec::new();
        let mut skipped_pinned_keys = Vec::new();
        let mut freed_bytes = 0u64;
        for key in candidates {
            let is_pinned = match self.entries.get(&key) {
                Some(entry) => entry.pinned,
                None => continue,
            };
            if is_pinned && !force_pinned {
                skipped_pinned_keys.push(key);
                continue;
            }
            if let Some(removed) = self.remove_key_internal(&key) {
                freed_bytes = freed_bytes.saturating_add(removed.size_bytes);
                removed_keys.push(key);
                self.invalidation_count = self.invalidation_count.saturating_add(1);
            }
        }
        InvalidationReport {
            removed_keys,
            skipped_pinned_keys,
            freed_bytes,
        }
    }

    pub fn stats(&self) -> CacheStats {
        let mut pinned_count = 0usize;
        for entry in self.entries.values() {
            if entry.pinned {
                pinned_count += 1;
            }
        }
        CacheStats {
            entry_count: self.entries.len(),
            pinned_count,
            total_bytes: self.total_bytes,
            hit_count: self.hit_count,
            miss_count: self.miss_count,
            eviction_count: self.eviction_count,
            invalidation_count: self.invalidation_count,
        }
    }

    pub fn audit_invariants(&self) -> Result<(), ReverseCacheError> {
        let mut byte_sum = 0u64;
        let mut indexed_total = 0usize;
        for (key, entry) in &self.entries {
            if key != &entry.key {
                return Err(ReverseCacheError::InvariantViolation(
                    "主表键与条目指纹不一致".to_string(),
                ));
            }
            byte_sum = byte_sum.checked_add(entry.size_bytes).ok_or_else(|| {
                ReverseCacheError::ArithmeticOverflow("审计字节总数溢出".to_string())
            })?;
            let in_index = match self.asset_index.get(&entry.source_asset_id) {
                Some(set) => set.contains(key),
                None => false,
            };
            if !in_index {
                return Err(ReverseCacheError::InvariantViolation(
                    "资产二级索引缺失条目引用".to_string(),
                ));
            }
        }
        for set in self.asset_index.values() {
            if set.is_empty() {
                return Err(ReverseCacheError::InvariantViolation(
                    "资产二级索引存在空集合".to_string(),
                ));
            }
            indexed_total += set.len();
        }
        if indexed_total != self.entries.len() {
            return Err(ReverseCacheError::InvariantViolation(
                "资产二级索引计数与主表不一致".to_string(),
            ));
        }
        if byte_sum != self.total_bytes {
            return Err(ReverseCacheError::InvariantViolation(
                "累计字节数与条目字节求和不一致".to_string(),
            ));
        }
        if self.entries.len() > self.budget.max_entries || self.total_bytes > self.budget.max_bytes
        {
            return Err(ReverseCacheError::InvariantViolation(
                "缓存条目数或字节数超出预算上限".to_string(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
