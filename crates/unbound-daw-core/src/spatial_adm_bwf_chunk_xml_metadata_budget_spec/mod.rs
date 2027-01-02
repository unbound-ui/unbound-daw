use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdmBwfSpecError {
    InvalidTrackIndex {
        index: u16,
    },
    InvalidTrackIdFormat {
        value: String,
    },
    InvalidPackFormatId {
        value: String,
    },
    InvalidTrackFormatId {
        value: String,
    },
    DuplicateTrackIndex {
        index: u16,
    },
    DuplicateTrackUid {
        uid: String,
    },
    TrackGapDetected {
        expected: u16,
        actual: u16,
    },
    ChannelCountMismatch {
        expected: u32,
        actual: u32,
    },
    TrackCountExceeded {
        actual: u32,
        limit: u32,
    },
    ObjectCountExceeded {
        actual: u32,
        limit: u32,
    },
    BedCountExceeded {
        actual: u32,
        limit: u32,
    },
    BedChannelCountExceeded {
        actual: u32,
        limit: u32,
    },
    InvalidFrameRate {
        numerator: u32,
        denominator: u32,
    },
    InvalidAudioSpec {
        detail: String,
    },
    EmptyChunkSpec {
        detail: String,
    },
    BlockZeroDuration {
        channel_id: String,
        block_index: usize,
    },
    BlockOverlap {
        channel_id: String,
        prev_end_ns: u64,
        next_start_ns: u64,
    },
    BlockGap {
        channel_id: String,
        prev_end_ns: u64,
        next_start_ns: u64,
    },
    BlockOutOfBounds {
        channel_id: String,
        block_end_ns: u64,
        program_end_ns: u64,
    },
    BlockFrameMisaligned {
        channel_id: String,
        block_index: usize,
        time_ns: u64,
    },
    BlockCountPerChannelExceeded {
        channel_id: String,
        actual: usize,
        limit: usize,
    },
    TotalBlockCountExceeded {
        actual: usize,
        limit: usize,
    },
    BlockRateExceeded {
        channel_id: String,
        actual_mhz: u64,
        limit_mhz: u64,
    },
    ProgramDurationMismatch {
        expected_ns: u64,
        actual_ns: u64,
        tolerance_ns: u64,
    },
    ChnaBudgetExceeded {
        actual_bytes: u64,
        limit_bytes: u64,
    },
    AxmlBudgetExceeded {
        actual_bytes: u64,
        limit_bytes: u64,
    },
    TotalMetadataBudgetExceeded {
        actual_bytes: u64,
        limit_bytes: u64,
    },
    SizeOverflow {
        context: String,
    },
    InvalidBudgetConfig {
        detail: String,
    },
    InvalidRf64Policy {
        detail: String,
    },
    DanglingObjectTrackRef {
        object_id: String,
        track_uid: String,
    },
    InvalidObjectSpec {
        detail: String,
    },
    DuplicateObjectId {
        object_id: String,
    },
    DuplicateChannelId {
        channel_id: String,
    },
    InvalidLabel {
        detail: String,
    },
}

impl fmt::Display for AdmBwfSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTrackIndex { index } => {
                write!(f, "chna 轨号非法：{}（有效范围 1..=65535）", index)
            }
            Self::InvalidTrackIdFormat { value } => {
                write!(f, "trackUID 格式非法：{}", value)
            }
            Self::InvalidPackFormatId { value } => {
                write!(f, "audioPackFormatID 格式非法：{}", value)
            }
            Self::InvalidTrackFormatId { value } => {
                write!(f, "audioTrackFormatID 格式非法：{}", value)
            }
            Self::DuplicateTrackIndex { index } => {
                write!(f, "chna 轨号重复：{}", index)
            }
            Self::DuplicateTrackUid { uid } => {
                write!(f, "chna trackUID 重复：{}", uid)
            }
            Self::TrackGapDetected { expected, actual } => {
                write!(f, "chna 轨号不连续：期望 {}，实际 {}", expected, actual)
            }
            Self::ChannelCountMismatch { expected, actual } => {
                write!(
                    f,
                    "PCM 声道数与 chna 映射不一致：期望 {}，实际 {}",
                    expected, actual
                )
            }
            Self::TrackCountExceeded { actual, limit } => {
                write!(f, "音轨总数超出预算上限：实际 {}，上限 {}", actual, limit)
            }
            Self::ObjectCountExceeded { actual, limit } => {
                write!(f, "空间对象数量超出上限：实际 {}，上限 {}", actual, limit)
            }
            Self::BedCountExceeded { actual, limit } => {
                write!(f, "声床对象数量超出上限：实际 {}，上限 {}", actual, limit)
            }
            Self::BedChannelCountExceeded { actual, limit } => {
                write!(f, "声床声道总数超出上限：实际 {}，上限 {}", actual, limit)
            }
            Self::InvalidFrameRate {
                numerator,
                denominator,
            } => {
                write!(f, "axml 帧率非法：{}/{}", numerator, denominator)
            }
            Self::InvalidAudioSpec { detail } => {
                write!(f, "音频格式参数非法：{}", detail)
            }
            Self::EmptyChunkSpec { detail } => {
                write!(f, "块规范数据为空：{}", detail)
            }
            Self::BlockZeroDuration {
                channel_id,
                block_index,
            } => {
                write!(
                    f,
                    "声道 {} 第 {} 个音频块持续时间为零",
                    channel_id, block_index
                )
            }
            Self::BlockOverlap {
                channel_id,
                prev_end_ns,
                next_start_ns,
            } => {
                write!(
                    f,
                    "声道 {} 音频块时间重叠：前块结束 {} ns，后块开始 {} ns",
                    channel_id, prev_end_ns, next_start_ns
                )
            }
            Self::BlockGap {
                channel_id,
                prev_end_ns,
                next_start_ns,
            } => {
                write!(
                    f,
                    "声道 {} 音频块存在时间空洞：前块结束 {} ns，后块开始 {} ns",
                    channel_id, prev_end_ns, next_start_ns
                )
            }
            Self::BlockOutOfBounds {
                channel_id,
                block_end_ns,
                program_end_ns,
            } => {
                write!(
                    f,
                    "声道 {} 音频块超出节目时长：块结束 {} ns，节目结束 {} ns",
                    channel_id, block_end_ns, program_end_ns
                )
            }
            Self::BlockFrameMisaligned {
                channel_id,
                block_index,
                time_ns,
            } => {
                write!(
                    f,
                    "声道 {} 第 {} 个音频块时间 {} ns 未对齐帧网格",
                    channel_id, block_index, time_ns
                )
            }
            Self::BlockCountPerChannelExceeded {
                channel_id,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "声道 {} 音频块数超限：实际 {}，上限 {}",
                    channel_id, actual, limit
                )
            }
            Self::TotalBlockCountExceeded { actual, limit } => {
                write!(f, "axml 音频块总数超限：实际 {}，上限 {}", actual, limit)
            }
            Self::BlockRateExceeded {
                channel_id,
                actual_mhz,
                limit_mhz,
            } => {
                write!(
                    f,
                    "声道 {} 音频块更新频率超限：实际 {} mHz，上限 {} mHz",
                    channel_id, actual_mhz, limit_mhz
                )
            }
            Self::ProgramDurationMismatch {
                expected_ns,
                actual_ns,
                tolerance_ns,
            } => {
                write!(
                    f,
                    "节目音频时长与 axml 不一致：音频 {} ns，axml {} ns，容差 {} ns",
                    expected_ns, actual_ns, tolerance_ns
                )
            }
            Self::ChnaBudgetExceeded {
                actual_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "chna 块字节数超出预算：实际 {} B，上限 {} B",
                    actual_bytes, limit_bytes
                )
            }
            Self::AxmlBudgetExceeded {
                actual_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "axml 块字节数超出预算：实际 {} B，上限 {} B",
                    actual_bytes, limit_bytes
                )
            }
            Self::TotalMetadataBudgetExceeded {
                actual_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "空间音频元数据总字节数超出预算：实际 {} B，上限 {} B",
                    actual_bytes, limit_bytes
                )
            }
            Self::SizeOverflow { context } => {
                write!(f, "字节尺寸或时间计算溢出：{}", context)
            }
            Self::InvalidBudgetConfig { detail } => {
                write!(f, "元数据预算配置非法：{}", detail)
            }
            Self::InvalidRf64Policy { detail } => {
                write!(f, "RF64 切换策略非法：{}", detail)
            }
            Self::DanglingObjectTrackRef {
                object_id,
                track_uid,
            } => {
                write!(
                    f,
                    "对象 {} 引用了不存在的 trackUID：{}",
                    object_id, track_uid
                )
            }
            Self::InvalidObjectSpec { detail } => {
                write!(f, "空间对象规范非法：{}", detail)
            }
            Self::DuplicateObjectId { object_id } => {
                write!(f, "空间对象 ID 重复：{}", object_id)
            }
            Self::DuplicateChannelId { channel_id } => {
                write!(f, "音频声道格式 ID 重复：{}", channel_id)
            }
            Self::InvalidLabel { detail } => {
                write!(f, "名称标签非法：{}", detail)
            }
        }
    }
}

impl std::error::Error for AdmBwfSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdmTypeDefinition {
    DirectSpeakers,
    Matrix,
    Objects,
    Hoa,
    Binaural,
    Unknown,
}

impl AdmTypeDefinition {
    pub fn from_code(code: u16) -> Self {
        match code {
            1 => Self::DirectSpeakers,
            2 => Self::Matrix,
            3 => Self::Objects,
            4 => Self::Hoa,
            5 => Self::Binaural,
            _ => Self::Unknown,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DirectSpeakers => "直通扬声器声床",
            Self::Matrix => "矩阵声道",
            Self::Objects => "动态空间对象",
            Self::Hoa => "高阶环绕声",
            Self::Binaural => "双耳渲染",
            Self::Unknown => "未知类型",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdmProfileKind {
    Common,
    DolbyAtmosHome,
    DolbyAtmosTheatrical,
    EbuAdmBroadcast,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AdmFrameRate {
    pub numerator: u32,
    pub denominator: u32,
}

impl AdmFrameRate {
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, AdmBwfSpecError> {
        if numerator == 0 || denominator == 0 {
            return Err(AdmBwfSpecError::InvalidFrameRate {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn fps_23_976() -> Self {
        Self {
            numerator: 24_000,
            denominator: 1_001,
        }
    }

    pub fn fps_24() -> Self {
        Self {
            numerator: 24,
            denominator: 1,
        }
    }

    pub fn fps_25() -> Self {
        Self {
            numerator: 25,
            denominator: 1,
        }
    }

    pub fn fps_29_97() -> Self {
        Self {
            numerator: 30_000,
            denominator: 1_001,
        }
    }

    pub fn fps_30() -> Self {
        Self {
            numerator: 30,
            denominator: 1,
        }
    }

    pub fn fps_48() -> Self {
        Self {
            numerator: 48,
            denominator: 1,
        }
    }

    pub fn fps_50() -> Self {
        Self {
            numerator: 50,
            denominator: 1,
        }
    }

    pub fn fps_59_94() -> Self {
        Self {
            numerator: 60_000,
            denominator: 1_001,
        }
    }

    pub fn fps_60() -> Self {
        Self {
            numerator: 60,
            denominator: 1,
        }
    }

    pub fn validate(self) -> Result<(), AdmBwfSpecError> {
        if self.numerator == 0 || self.denominator == 0 {
            return Err(AdmBwfSpecError::InvalidFrameRate {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn frame_duration_ns(self) -> Result<u64, AdmBwfSpecError> {
        self.validate()?;
        let num = u128::from(self.denominator).saturating_mul(1_000_000_000u128);
        let den = u128::from(self.numerator);
        let rounded = num.saturating_add(den / 2) / den;
        u64::try_from(rounded).map_err(|_| AdmBwfSpecError::SizeOverflow {
            context: String::from("单帧时长纳秒转换"),
        })
    }

    pub fn is_aligned_ns(self, time_ns: u64, tolerance_ns: u64) -> Result<bool, AdmBwfSpecError> {
        let frame_ns = self.frame_duration_ns()?;
        if frame_ns == 0 {
            return Ok(true);
        }
        let remainder = time_ns % frame_ns;
        let dist_to_next = frame_ns.saturating_sub(remainder);
        Ok(remainder <= tolerance_ns || dist_to_next <= tolerance_ns)
    }

    pub fn label_text(self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChnaAudioIdEntry {
    pub track_index: u16,
    pub track_uid: String,
    pub track_format_id: String,
    pub pack_format_id: String,
}

impl ChnaAudioIdEntry {
    pub fn inferred_type(&self) -> AdmTypeDefinition {
        if let Some(code) = parse_prefix_type_code(&self.track_format_id, "AT_") {
            return AdmTypeDefinition::from_code(code);
        }
        if let Some(code) = parse_prefix_type_code(&self.pack_format_id, "AP_") {
            return AdmTypeDefinition::from_code(code);
        }
        AdmTypeDefinition::Unknown
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChnaValidationPolicy {
    pub require_contiguous_tracks: bool,
    pub enforce_type_consistency: bool,
    pub expected_pcm_channels: Option<u32>,
}

impl Default for ChnaValidationPolicy {
    fn default() -> Self {
        Self {
            require_contiguous_tracks: true,
            enforce_type_consistency: true,
            expected_pcm_channels: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChnaValidationSummary {
    pub track_count: u32,
    pub uid_count: u32,
    pub chunk_payload_bytes: u64,
    pub chunk_total_bytes: u64,
    pub track_to_uid: BTreeMap<u16, String>,
    pub uid_to_track: BTreeMap<String, u16>,
    pub type_counts: BTreeMap<AdmTypeDefinition, u32>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioBlockFormatSpec {
    pub start_ns: u64,
    pub duration_ns: u64,
    pub label: String,
    pub is_jump_position: bool,
}

impl AudioBlockFormatSpec {
    pub fn end_ns(&self) -> Result<u64, AdmBwfSpecError> {
        self.start_ns
            .checked_add(self.duration_ns)
            .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                context: String::from("音频块结束时间"),
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioChannelFormatSpec {
    pub channel_id: String,
    pub channel_name: String,
    pub type_def: AdmTypeDefinition,
    pub blocks: Vec<AudioBlockFormatSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioObjectSpec {
    pub object_id: String,
    pub object_name: String,
    pub type_def: AdmTypeDefinition,
    pub start_ns: u64,
    pub duration_ns: u64,
    pub track_uids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxmlDocumentSpec {
    pub programme_id: String,
    pub programme_name: String,
    pub frame_rate: AdmFrameRate,
    pub programme_start_ns: u64,
    pub programme_duration_ns: u64,
    pub objects: Vec<AudioObjectSpec>,
    pub channels: Vec<AudioChannelFormatSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxmlContinuityPolicy {
    pub allow_zero_duration_initial_block: bool,
    pub allow_gaps: bool,
    pub enforce_frame_alignment: bool,
    pub alignment_tolerance_ns: u64,
    pub program_duration_tolerance_ns: u64,
}

impl Default for AxmlContinuityPolicy {
    fn default() -> Self {
        Self {
            allow_zero_duration_initial_block: false,
            allow_gaps: false,
            enforce_frame_alignment: false,
            alignment_tolerance_ns: 1_000,
            program_duration_tolerance_ns: 1_000_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxmlValidationSummary {
    pub object_count: u32,
    pub bed_count: u32,
    pub bed_channel_count: u32,
    pub dynamic_object_count: u32,
    pub channel_count: u32,
    pub total_blocks: usize,
    pub max_blocks_in_channel: usize,
    pub estimated_payload_bytes: u64,
    pub estimated_total_bytes: u64,
    pub channel_block_counts: BTreeMap<String, usize>,
    pub channel_span_ns: BTreeMap<String, u64>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmMetadataBudget {
    pub profile: AdmProfileKind,
    pub max_tracks: u32,
    pub max_objects: u32,
    pub max_beds: u32,
    pub max_bed_channels: u32,
    pub max_blocks_per_channel: usize,
    pub max_total_blocks: usize,
    pub max_block_rate_mhz: u64,
    pub max_chna_bytes: u64,
    pub max_axml_bytes: u64,
    pub max_total_metadata_bytes: u64,
    pub warn_ratio_percent: u8,
}

impl AdmMetadataBudget {
    pub fn for_profile(profile: AdmProfileKind) -> Self {
        match profile {
            AdmProfileKind::DolbyAtmosHome => Self {
                profile,
                max_tracks: 128,
                max_objects: 118,
                max_beds: 10,
                max_bed_channels: 10,
                max_blocks_per_channel: 100_000,
                max_total_blocks: 2_000_000,
                max_block_rate_mhz: 200_000,
                max_chna_bytes: 64 * 1024,
                max_axml_bytes: 128 * 1024 * 1024,
                max_total_metadata_bytes: 132 * 1024 * 1024,
                warn_ratio_percent: 80,
            },
            AdmProfileKind::DolbyAtmosTheatrical => Self {
                profile,
                max_tracks: 128,
                max_objects: 118,
                max_beds: 10,
                max_bed_channels: 10,
                max_blocks_per_channel: 200_000,
                max_total_blocks: 4_000_000,
                max_block_rate_mhz: 250_000,
                max_chna_bytes: 64 * 1024,
                max_axml_bytes: 256 * 1024 * 1024,
                max_total_metadata_bytes: 260 * 1024 * 1024,
                warn_ratio_percent: 80,
            },
            AdmProfileKind::EbuAdmBroadcast => Self {
                profile,
                max_tracks: 64,
                max_objects: 48,
                max_beds: 16,
                max_bed_channels: 16,
                max_blocks_per_channel: 50_000,
                max_total_blocks: 500_000,
                max_block_rate_mhz: 100_000,
                max_chna_bytes: 32 * 1024,
                max_axml_bytes: 64 * 1024 * 1024,
                max_total_metadata_bytes: 66 * 1024 * 1024,
                warn_ratio_percent: 80,
            },
            AdmProfileKind::Common | AdmProfileKind::Custom => Self {
                profile,
                max_tracks: 256,
                max_objects: 256,
                max_beds: 32,
                max_bed_channels: 64,
                max_blocks_per_channel: 200_000,
                max_total_blocks: 4_000_000,
                max_block_rate_mhz: 500_000,
                max_chna_bytes: 256 * 1024,
                max_axml_bytes: 512 * 1024 * 1024,
                max_total_metadata_bytes: 520 * 1024 * 1024,
                warn_ratio_percent: 85,
            },
        }
    }

    pub fn validate(&self) -> Result<(), AdmBwfSpecError> {
        if self.max_tracks == 0 || self.max_tracks > 65_535 {
            return Err(AdmBwfSpecError::InvalidBudgetConfig {
                detail: format!("最大音轨数 {} 超出 1..=65535", self.max_tracks),
            });
        }
        if self.max_objects == 0 && self.max_beds == 0 {
            return Err(AdmBwfSpecError::InvalidBudgetConfig {
                detail: String::from("对象上限与声床上限不能同时为零"),
            });
        }
        if self.max_blocks_per_channel == 0 || self.max_total_blocks == 0 {
            return Err(AdmBwfSpecError::InvalidBudgetConfig {
                detail: String::from("音频块数上限必须大于零"),
            });
        }
        if self.max_chna_bytes == 0
            || self.max_axml_bytes == 0
            || self.max_total_metadata_bytes == 0
        {
            return Err(AdmBwfSpecError::InvalidBudgetConfig {
                detail: String::from("元数据字节预算上限必须大于零"),
            });
        }
        if self.warn_ratio_percent == 0 || self.warn_ratio_percent > 100 {
            return Err(AdmBwfSpecError::InvalidBudgetConfig {
                detail: format!("告警比例 {} 必须在 1..=100 范围内", self.warn_ratio_percent),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraChunkSpec {
    pub fourcc: [u8; 4],
    pub payload_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPayloadSpec {
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channel_count: u32,
    pub sample_frames: u64,
    pub fmt_payload_bytes: u64,
    pub bext_payload_bytes: u64,
    pub extra_chunks: Vec<ExtraChunkSpec>,
}

impl AudioPayloadSpec {
    pub fn validate(&self) -> Result<(), AdmBwfSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(AdmBwfSpecError::InvalidAudioSpec {
                detail: String::from("采样率必须大于零"),
            });
        }
        if !matches!(self.bit_depth, 16 | 24 | 32 | 64) {
            return Err(AdmBwfSpecError::InvalidAudioSpec {
                detail: format!("不支持的位深：{}", self.bit_depth),
            });
        }
        if self.channel_count == 0 {
            return Err(AdmBwfSpecError::InvalidAudioSpec {
                detail: String::from("声道数必须大于零"),
            });
        }
        if self.fmt_payload_bytes < 16 {
            return Err(AdmBwfSpecError::InvalidAudioSpec {
                detail: format!("fmt 块负载长度 {} 小于最小值 16", self.fmt_payload_bytes),
            });
        }
        Ok(())
    }

    pub fn pcm_data_bytes(&self) -> Result<u64, AdmBwfSpecError> {
        self.validate()?;
        let bytes_per_sample = u64::from(self.bit_depth / 8);
        let frame_bytes = u64::from(self.channel_count)
            .checked_mul(bytes_per_sample)
            .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                context: String::from("单帧 PCM 字节数"),
            })?;
        self.sample_frames
            .checked_mul(frame_bytes)
            .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                context: String::from("总 PCM 数据字节数"),
            })
    }

    pub fn duration_ns(&self) -> Result<u64, AdmBwfSpecError> {
        self.validate()?;
        let num = u128::from(self.sample_frames).saturating_mul(1_000_000_000u128);
        let den = u128::from(self.sample_rate_hz);
        let ns = num.saturating_add(den / 2) / den;
        u64::try_from(ns).map_err(|_| AdmBwfSpecError::SizeOverflow {
            context: String::from("音频总时长纳秒"),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContainerFormat {
    StandardRiffWave,
    StandardRiffWithJunkReserve,
    Rf64Extended,
}

impl ContainerFormat {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StandardRiffWave => "标准 RIFF WAVE（32 位）",
            Self::StandardRiffWithJunkReserve => "标准 RIFF WAVE（含 JUNK 预留升级位）",
            Self::Rf64Extended => "RF64 64 位扩展容器",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rf64DecisionPolicy {
    pub force_rf64: bool,
    pub reserve_junk_when_riff: bool,
    pub safety_margin_bytes: u64,
}

impl Default for Rf64DecisionPolicy {
    fn default() -> Self {
        Self {
            force_rf64: false,
            reserve_junk_when_riff: true,
            safety_margin_bytes: 0,
        }
    }
}

impl Rf64DecisionPolicy {
    pub fn validate(&self) -> Result<(), AdmBwfSpecError> {
        if self.safety_margin_bytes >= u64::from(u32::MAX) {
            return Err(AdmBwfSpecError::InvalidRf64Policy {
                detail: format!(
                    "安全余量 {} B 不能大于等于 32 位上限",
                    self.safety_margin_bytes
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ds64ChunkSizeEntry {
    pub chunk_id: [u8; 4],
    pub chunk_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ds64TableSpec {
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub overflow_table: Vec<Ds64ChunkSizeEntry>,
}

impl Ds64TableSpec {
    pub fn chunk_payload_bytes(&self) -> Result<u64, AdmBwfSpecError> {
        let table_bytes = (self.overflow_table.len() as u64)
            .checked_mul(12)
            .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                context: String::from("ds64 扩展长度表"),
            })?;
        28u64
            .checked_add(table_bytes)
            .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                context: String::from("ds64 块负载长度"),
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rf64SwitchDecision {
    pub format: ContainerFormat,
    pub reason_zh: String,
    pub riff_payload_bytes: u64,
    pub total_file_bytes: u64,
    pub data_payload_bytes: u64,
    pub chna_payload_bytes: u64,
    pub axml_payload_bytes: u64,
    pub threshold_bytes: u64,
    pub ds64: Option<Ds64TableSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmBudgetUsage {
    pub tracks_used: u32,
    pub tracks_limit: u32,
    pub objects_used: u32,
    pub objects_limit: u32,
    pub beds_used: u32,
    pub beds_limit: u32,
    pub bed_channels_used: u32,
    pub bed_channels_limit: u32,
    pub total_blocks_used: usize,
    pub total_blocks_limit: usize,
    pub chna_bytes_used: u64,
    pub chna_bytes_limit: u64,
    pub axml_bytes_used: u64,
    pub axml_bytes_limit: u64,
    pub metadata_bytes_used: u64,
    pub metadata_bytes_limit: u64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmBwfValidationReport {
    pub chna: ChnaValidationSummary,
    pub axml: AxmlValidationSummary,
    pub budget: AdmBudgetUsage,
    pub rf64: Rf64SwitchDecision,
    pub fingerprint: String,
    pub warnings: Vec<String>,
}

fn padded_chunk_size(payload_bytes: u64) -> Result<u64, AdmBwfSpecError> {
    let pad = payload_bytes & 1;
    payload_bytes
        .checked_add(8)
        .and_then(|v| v.checked_add(pad))
        .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
            context: String::from("RIFF 子块对齐长度"),
        })
}

fn is_ascii_hex_bytes(slice: &[u8]) -> bool {
    !slice.is_empty() && slice.iter().all(|b| b.is_ascii_hexdigit())
}

fn parse_prefix_type_code(id: &str, prefix: &str) -> Option<u16> {
    let rest = id.strip_prefix(prefix)?;
    if rest.len() < 4 {
        return None;
    }
    let hex4 = &rest[..4];
    u16::from_str_radix(hex4, 16).ok()
}

pub fn validate_track_uid(uid: &str) -> Result<(), AdmBwfSpecError> {
    let bytes = uid.as_bytes();
    if bytes.len() != 12 || !bytes.starts_with(b"ATU_") || !is_ascii_hex_bytes(&bytes[4..12]) {
        return Err(AdmBwfSpecError::InvalidTrackIdFormat {
            value: uid.to_string(),
        });
    }
    Ok(())
}

pub fn validate_pack_format_id(id: &str) -> Result<(), AdmBwfSpecError> {
    let bytes = id.as_bytes();
    if bytes.len() != 11 || !bytes.starts_with(b"AP_") || !is_ascii_hex_bytes(&bytes[3..11]) {
        return Err(AdmBwfSpecError::InvalidPackFormatId {
            value: id.to_string(),
        });
    }
    Ok(())
}

pub fn validate_track_format_id(id: &str) -> Result<(), AdmBwfSpecError> {
    let bytes = id.as_bytes();
    if bytes.len() != 14
        || !bytes.starts_with(b"AT_")
        || !is_ascii_hex_bytes(&bytes[3..11])
        || bytes[11] != b'_'
        || !is_ascii_hex_bytes(&bytes[12..14])
    {
        return Err(AdmBwfSpecError::InvalidTrackFormatId {
            value: id.to_string(),
        });
    }
    Ok(())
}

fn validate_label_non_empty(value: &str, field: &str) -> Result<(), AdmBwfSpecError> {
    if value.trim().is_empty() {
        return Err(AdmBwfSpecError::InvalidLabel {
            detail: format!("{}不能为空", field),
        });
    }
    Ok(())
}

fn xml_escaped_len(s: &str) -> u64 {
    let mut total = 0u64;
    for ch in s.chars() {
        total = total.saturating_add(match ch {
            '&' => 5,
            '<' | '>' => 4,
            '"' | '\'' => 6,
            _ => ch.len_utf8() as u64,
        });
    }
    total
}

fn push_warn_if_ratio_reached(
    warnings: &mut Vec<String>,
    label: &str,
    used: u64,
    limit: u64,
    ratio_percent: u8,
) {
    if limit == 0 {
        return;
    }
    let lhs = u128::from(used).saturating_mul(100);
    let rhs = u128::from(limit).saturating_mul(u128::from(ratio_percent));
    if lhs >= rhs {
        let pct = lhs / u128::from(limit);
        warnings.push(format!(
            "{}占用率已达 {}%（{}/{}）",
            label, pct, used, limit
        ));
    }
}

pub fn validate_chna_chunk(
    entries: &[ChnaAudioIdEntry],
    policy: &ChnaValidationPolicy,
) -> Result<ChnaValidationSummary, AdmBwfSpecError> {
    if entries.is_empty() {
        return Err(AdmBwfSpecError::EmptyChunkSpec {
            detail: String::from("chna 音轨映射为空"),
        });
    }
    if let Some(expected) = policy.expected_pcm_channels
        && entries.len() as u32 != expected
    {
        return Err(AdmBwfSpecError::ChannelCountMismatch {
            expected,
            actual: entries.len() as u32,
        });
    }

    let mut track_to_uid: BTreeMap<u16, String> = BTreeMap::new();
    let mut uid_to_track: BTreeMap<String, u16> = BTreeMap::new();
    let mut type_counts: BTreeMap<AdmTypeDefinition, u32> = BTreeMap::new();
    let mut warnings: Vec<String> = Vec::new();

    for entry in entries {
        if entry.track_index == 0 {
            return Err(AdmBwfSpecError::InvalidTrackIndex { index: 0 });
        }
        validate_track_uid(&entry.track_uid)?;
        validate_track_format_id(&entry.track_format_id)?;
        validate_pack_format_id(&entry.pack_format_id)?;

        if track_to_uid.contains_key(&entry.track_index) {
            return Err(AdmBwfSpecError::DuplicateTrackIndex {
                index: entry.track_index,
            });
        }
        if uid_to_track.contains_key(&entry.track_uid) {
            return Err(AdmBwfSpecError::DuplicateTrackUid {
                uid: entry.track_uid.clone(),
            });
        }

        let track_type = parse_prefix_type_code(&entry.track_format_id, "AT_")
            .map(AdmTypeDefinition::from_code)
            .unwrap_or(AdmTypeDefinition::Unknown);
        let pack_type = parse_prefix_type_code(&entry.pack_format_id, "AP_")
            .map(AdmTypeDefinition::from_code)
            .unwrap_or(AdmTypeDefinition::Unknown);

        if policy.enforce_type_consistency && track_type != pack_type {
            warnings.push(format!(
                "轨号 {} 的 trackFormat 类型（{}）与 packFormat 类型（{}）不一致",
                entry.track_index,
                track_type.label_zh(),
                pack_type.label_zh()
            ));
        }

        track_to_uid.insert(entry.track_index, entry.track_uid.clone());
        uid_to_track.insert(entry.track_uid.clone(), entry.track_index);
        let count = type_counts.entry(entry.inferred_type()).or_insert(0);
        *count = count.saturating_add(1);
    }

    let mut expected_track = 1u16;
    for (&track_idx, _) in &track_to_uid {
        if track_idx != expected_track {
            if policy.require_contiguous_tracks {
                return Err(AdmBwfSpecError::TrackGapDetected {
                    expected: expected_track,
                    actual: track_idx,
                });
            }
            warnings.push(format!(
                "chna 轨号跳跃：期望 {}，实际 {}",
                expected_track, track_idx
            ));
            expected_track = track_idx;
        }
        expected_track = expected_track.saturating_add(1);
    }

    let record_bytes =
        (entries.len() as u64)
            .checked_mul(40)
            .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                context: String::from("chna audioID 记录字节数"),
            })?;
    let chunk_payload_bytes =
        4u64.checked_add(record_bytes)
            .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                context: String::from("chna 负载字节数"),
            })?;
    let chunk_total_bytes = padded_chunk_size(chunk_payload_bytes)?;

    Ok(ChnaValidationSummary {
        track_count: track_to_uid.len() as u32,
        uid_count: uid_to_track.len() as u32,
        chunk_payload_bytes,
        chunk_total_bytes,
        track_to_uid,
        uid_to_track,
        type_counts,
        warnings,
    })
}

pub fn estimate_axml_payload_bytes(doc: &AxmlDocumentSpec) -> u64 {
    let mut bytes = 320u64;
    bytes = bytes.saturating_add(xml_escaped_len(&doc.programme_id));
    bytes = bytes.saturating_add(xml_escaped_len(&doc.programme_name));
    bytes = bytes.saturating_add(64);

    for obj in &doc.objects {
        bytes = bytes.saturating_add(180);
        bytes = bytes.saturating_add(xml_escaped_len(&obj.object_id));
        bytes = bytes.saturating_add(xml_escaped_len(&obj.object_name));
        bytes = bytes.saturating_add((obj.track_uids.len() as u64).saturating_mul(48));
    }

    for ch in &doc.channels {
        bytes = bytes.saturating_add(160);
        bytes = bytes.saturating_add(xml_escaped_len(&ch.channel_id));
        bytes = bytes.saturating_add(xml_escaped_len(&ch.channel_name));
        for block in &ch.blocks {
            bytes = bytes.saturating_add(140);
            bytes = bytes.saturating_add(xml_escaped_len(&block.label));
            if block.is_jump_position {
                bytes = bytes.saturating_add(36);
            }
        }
    }

    bytes
}

pub fn validate_axml_continuity(
    doc: &AxmlDocumentSpec,
    chna_uids: &BTreeSet<String>,
    policy: &AxmlContinuityPolicy,
    budget: &AdmMetadataBudget,
    expected_audio_duration_ns: Option<u64>,
) -> Result<AxmlValidationSummary, AdmBwfSpecError> {
    doc.frame_rate.validate()?;
    validate_label_non_empty(&doc.programme_id, "节目 ID")?;
    validate_label_non_empty(&doc.programme_name, "节目名称")?;
    if doc.objects.is_empty() {
        return Err(AdmBwfSpecError::EmptyChunkSpec {
            detail: String::from("axml 对象列表为空"),
        });
    }
    if doc.channels.is_empty() {
        return Err(AdmBwfSpecError::EmptyChunkSpec {
            detail: String::from("axml 声道列表为空"),
        });
    }

    let program_end_ns = doc
        .programme_start_ns
        .checked_add(doc.programme_duration_ns)
        .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
            context: String::from("节目结束时间"),
        })?;

    if let Some(audio_ns) = expected_audio_duration_ns {
        let diff = doc.programme_duration_ns.abs_diff(audio_ns);
        if diff > policy.program_duration_tolerance_ns {
            return Err(AdmBwfSpecError::ProgramDurationMismatch {
                expected_ns: audio_ns,
                actual_ns: doc.programme_duration_ns,
                tolerance_ns: policy.program_duration_tolerance_ns,
            });
        }
    }

    let mut seen_objects: BTreeSet<String> = BTreeSet::new();
    let mut bed_count = 0u32;
    let mut bed_channel_count = 0u32;
    let mut dynamic_object_count = 0u32;
    let mut warnings: Vec<String> = Vec::new();

    for obj in &doc.objects {
        validate_label_non_empty(&obj.object_id, "对象 ID")?;
        validate_label_non_empty(&obj.object_name, "对象名称")?;
        if !seen_objects.insert(obj.object_id.clone()) {
            return Err(AdmBwfSpecError::DuplicateObjectId {
                object_id: obj.object_id.clone(),
            });
        }
        if obj.track_uids.is_empty() {
            return Err(AdmBwfSpecError::InvalidObjectSpec {
                detail: format!("对象 {} 未引用任何 trackUID", obj.object_id),
            });
        }
        let obj_end = obj.start_ns.checked_add(obj.duration_ns).ok_or_else(|| {
            AdmBwfSpecError::SizeOverflow {
                context: String::from("对象结束时间"),
            }
        })?;
        if obj.start_ns < doc.programme_start_ns || obj_end > program_end_ns {
            return Err(AdmBwfSpecError::InvalidObjectSpec {
                detail: format!("对象 {} 时间区间超出节目范围", obj.object_id),
            });
        }
        for uid in &obj.track_uids {
            if !chna_uids.contains(uid) {
                return Err(AdmBwfSpecError::DanglingObjectTrackRef {
                    object_id: obj.object_id.clone(),
                    track_uid: uid.clone(),
                });
            }
        }
        match obj.type_def {
            AdmTypeDefinition::DirectSpeakers => {
                bed_count = bed_count.saturating_add(1);
                bed_channel_count = bed_channel_count.saturating_add(obj.track_uids.len() as u32);
            }
            AdmTypeDefinition::Objects => {
                dynamic_object_count = dynamic_object_count.saturating_add(1);
            }
            _ => {}
        }
    }

    let mut seen_channels: BTreeSet<String> = BTreeSet::new();
    let mut channel_block_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut channel_span_ns: BTreeMap<String, u64> = BTreeMap::new();
    let mut total_blocks = 0usize;
    let mut max_blocks_in_channel = 0usize;

    for ch in &doc.channels {
        validate_label_non_empty(&ch.channel_id, "声道 ID")?;
        validate_label_non_empty(&ch.channel_name, "声道名称")?;
        if !seen_channels.insert(ch.channel_id.clone()) {
            return Err(AdmBwfSpecError::DuplicateChannelId {
                channel_id: ch.channel_id.clone(),
            });
        }
        if ch.blocks.len() > budget.max_blocks_per_channel {
            return Err(AdmBwfSpecError::BlockCountPerChannelExceeded {
                channel_id: ch.channel_id.clone(),
                actual: ch.blocks.len(),
                limit: budget.max_blocks_per_channel,
            });
        }

        let mut prev_end: Option<u64> = None;
        let mut first_start: Option<u64> = None;
        let mut last_end = 0u64;

        for (idx, block) in ch.blocks.iter().enumerate() {
            if block.duration_ns == 0 && !(idx == 0 && policy.allow_zero_duration_initial_block) {
                return Err(AdmBwfSpecError::BlockZeroDuration {
                    channel_id: ch.channel_id.clone(),
                    block_index: idx,
                });
            }
            let block_end = block.end_ns()?;
            if block_end > program_end_ns {
                return Err(AdmBwfSpecError::BlockOutOfBounds {
                    channel_id: ch.channel_id.clone(),
                    block_end_ns: block_end,
                    program_end_ns,
                });
            }
            if policy.enforce_frame_alignment
                && !doc
                    .frame_rate
                    .is_aligned_ns(block.start_ns, policy.alignment_tolerance_ns)?
            {
                return Err(AdmBwfSpecError::BlockFrameMisaligned {
                    channel_id: ch.channel_id.clone(),
                    block_index: idx,
                    time_ns: block.start_ns,
                });
            }

            if let Some(prev) = prev_end {
                if block.start_ns < prev {
                    return Err(AdmBwfSpecError::BlockOverlap {
                        channel_id: ch.channel_id.clone(),
                        prev_end_ns: prev,
                        next_start_ns: block.start_ns,
                    });
                }
                if block.start_ns > prev {
                    if !policy.allow_gaps {
                        return Err(AdmBwfSpecError::BlockGap {
                            channel_id: ch.channel_id.clone(),
                            prev_end_ns: prev,
                            next_start_ns: block.start_ns,
                        });
                    }
                    warnings.push(format!(
                        "声道 {} 存在音频块空洞：{} ns -> {} ns",
                        ch.channel_id, prev, block.start_ns
                    ));
                }
            } else {
                first_start = Some(block.start_ns);
            }

            prev_end = Some(block_end);
            last_end = block_end;
        }

        let span = first_start.map_or(0, |s| last_end.saturating_sub(s));
        if span > 0 && budget.max_block_rate_mhz > 0 {
            let rate_mhz = u128::from(ch.blocks.len() as u64).saturating_mul(1_000_000_000_000u128)
                / u128::from(span);
            let actual_mhz = u64::try_from(rate_mhz).unwrap_or(u64::MAX);
            if actual_mhz > budget.max_block_rate_mhz {
                return Err(AdmBwfSpecError::BlockRateExceeded {
                    channel_id: ch.channel_id.clone(),
                    actual_mhz,
                    limit_mhz: budget.max_block_rate_mhz,
                });
            }
        }

        if ch.blocks.len() > max_blocks_in_channel {
            max_blocks_in_channel = ch.blocks.len();
        }
        total_blocks = total_blocks.saturating_add(ch.blocks.len());
        channel_block_counts.insert(ch.channel_id.clone(), ch.blocks.len());
        channel_span_ns.insert(ch.channel_id.clone(), span);
    }

    if total_blocks > budget.max_total_blocks {
        return Err(AdmBwfSpecError::TotalBlockCountExceeded {
            actual: total_blocks,
            limit: budget.max_total_blocks,
        });
    }

    let estimated_payload_bytes = estimate_axml_payload_bytes(doc);
    let estimated_total_bytes = padded_chunk_size(estimated_payload_bytes)?;

    Ok(AxmlValidationSummary {
        object_count: doc.objects.len() as u32,
        bed_count,
        bed_channel_count,
        dynamic_object_count,
        channel_count: doc.channels.len() as u32,
        total_blocks,
        max_blocks_in_channel,
        estimated_payload_bytes,
        estimated_total_bytes,
        channel_block_counts,
        channel_span_ns,
        warnings,
    })
}

pub fn evaluate_metadata_budget(
    chna: &ChnaValidationSummary,
    axml: &AxmlValidationSummary,
    budget: &AdmMetadataBudget,
) -> Result<AdmBudgetUsage, AdmBwfSpecError> {
    budget.validate()?;

    if chna.track_count > budget.max_tracks {
        return Err(AdmBwfSpecError::TrackCountExceeded {
            actual: chna.track_count,
            limit: budget.max_tracks,
        });
    }
    if axml.dynamic_object_count > budget.max_objects {
        return Err(AdmBwfSpecError::ObjectCountExceeded {
            actual: axml.dynamic_object_count,
            limit: budget.max_objects,
        });
    }
    if axml.bed_count > budget.max_beds {
        return Err(AdmBwfSpecError::BedCountExceeded {
            actual: axml.bed_count,
            limit: budget.max_beds,
        });
    }
    if axml.bed_channel_count > budget.max_bed_channels {
        return Err(AdmBwfSpecError::BedChannelCountExceeded {
            actual: axml.bed_channel_count,
            limit: budget.max_bed_channels,
        });
    }
    if chna.chunk_total_bytes > budget.max_chna_bytes {
        return Err(AdmBwfSpecError::ChnaBudgetExceeded {
            actual_bytes: chna.chunk_total_bytes,
            limit_bytes: budget.max_chna_bytes,
        });
    }
    if axml.estimated_total_bytes > budget.max_axml_bytes {
        return Err(AdmBwfSpecError::AxmlBudgetExceeded {
            actual_bytes: axml.estimated_total_bytes,
            limit_bytes: budget.max_axml_bytes,
        });
    }
    let metadata_bytes_used = chna
        .chunk_total_bytes
        .checked_add(axml.estimated_total_bytes)
        .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
            context: String::from("空间音频元数据总字节数"),
        })?;
    if metadata_bytes_used > budget.max_total_metadata_bytes {
        return Err(AdmBwfSpecError::TotalMetadataBudgetExceeded {
            actual_bytes: metadata_bytes_used,
            limit_bytes: budget.max_total_metadata_bytes,
        });
    }

    let mut warnings: Vec<String> = Vec::new();
    push_warn_if_ratio_reached(
        &mut warnings,
        "音轨数",
        u64::from(chna.track_count),
        u64::from(budget.max_tracks),
        budget.warn_ratio_percent,
    );
    push_warn_if_ratio_reached(
        &mut warnings,
        "动态对象数",
        u64::from(axml.dynamic_object_count),
        u64::from(budget.max_objects),
        budget.warn_ratio_percent,
    );
    push_warn_if_ratio_reached(
        &mut warnings,
        "axml 元数据字节数",
        axml.estimated_total_bytes,
        budget.max_axml_bytes,
        budget.warn_ratio_percent,
    );
    push_warn_if_ratio_reached(
        &mut warnings,
        "元数据总字节数",
        metadata_bytes_used,
        budget.max_total_metadata_bytes,
        budget.warn_ratio_percent,
    );

    Ok(AdmBudgetUsage {
        tracks_used: chna.track_count,
        tracks_limit: budget.max_tracks,
        objects_used: axml.dynamic_object_count,
        objects_limit: budget.max_objects,
        beds_used: axml.bed_count,
        beds_limit: budget.max_beds,
        bed_channels_used: axml.bed_channel_count,
        bed_channels_limit: budget.max_bed_channels,
        total_blocks_used: axml.total_blocks,
        total_blocks_limit: budget.max_total_blocks,
        chna_bytes_used: chna.chunk_total_bytes,
        chna_bytes_limit: budget.max_chna_bytes,
        axml_bytes_used: axml.estimated_total_bytes,
        axml_bytes_limit: budget.max_axml_bytes,
        metadata_bytes_used,
        metadata_bytes_limit: budget.max_total_metadata_bytes,
        warnings,
    })
}

pub fn decide_rf64_switch(
    audio: &AudioPayloadSpec,
    chna_payload_bytes: u64,
    axml_payload_bytes: u64,
    policy: &Rf64DecisionPolicy,
) -> Result<Rf64SwitchDecision, AdmBwfSpecError> {
    policy.validate()?;
    let data_payload_bytes = audio.pcm_data_bytes()?;
    let u32_max = u64::from(u32::MAX);
    let threshold_bytes = u32_max.saturating_sub(policy.safety_margin_bytes);

    let mut base_payload = 4u64;
    base_payload = base_payload
        .checked_add(padded_chunk_size(audio.fmt_payload_bytes)?)
        .and_then(|v| {
            padded_chunk_size(audio.bext_payload_bytes)
                .ok()
                .and_then(|c| v.checked_add(c))
        })
        .and_then(|v| {
            padded_chunk_size(data_payload_bytes)
                .ok()
                .and_then(|c| v.checked_add(c))
        })
        .and_then(|v| {
            padded_chunk_size(chna_payload_bytes)
                .ok()
                .and_then(|c| v.checked_add(c))
        })
        .and_then(|v| {
            padded_chunk_size(axml_payload_bytes)
                .ok()
                .and_then(|c| v.checked_add(c))
        })
        .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
            context: String::from("RIFF 容器负载汇总"),
        })?;

    for extra in &audio.extra_chunks {
        let extra_total = padded_chunk_size(extra.payload_bytes)?;
        base_payload =
            base_payload
                .checked_add(extra_total)
                .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                    context: String::from("附加子块字节汇总"),
                })?;
    }

    let mut overflow_table: Vec<Ds64ChunkSizeEntry> = Vec::new();
    if chna_payload_bytes > u32_max {
        overflow_table.push(Ds64ChunkSizeEntry {
            chunk_id: *b"chna",
            chunk_size: chna_payload_bytes,
        });
    }
    if axml_payload_bytes > u32_max {
        overflow_table.push(Ds64ChunkSizeEntry {
            chunk_id: *b"axml",
            chunk_size: axml_payload_bytes,
        });
    }
    for extra in &audio.extra_chunks {
        if extra.payload_bytes > u32_max {
            overflow_table.push(Ds64ChunkSizeEntry {
                chunk_id: extra.fourcc,
                chunk_size: extra.payload_bytes,
            });
        }
    }

    let data_exceeds = data_payload_bytes > u32_max;
    let riff_exceeds = base_payload > threshold_bytes;
    let any_chunk_overflow = !overflow_table.is_empty();

    if policy.force_rf64 || data_exceeds || riff_exceeds || any_chunk_overflow {
        let ds64_preview = Ds64TableSpec {
            riff_size: 0,
            data_size: data_payload_bytes,
            sample_count: audio.sample_frames,
            overflow_table,
        };
        let ds64_total = padded_chunk_size(ds64_preview.chunk_payload_bytes()?)?;
        let riff_payload_bytes =
            base_payload
                .checked_add(ds64_total)
                .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                    context: String::from("RF64 负载字节数"),
                })?;
        let total_file_bytes =
            8u64.checked_add(riff_payload_bytes)
                .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                    context: String::from("RF64 文件总字节数"),
                })?;
        let reason_zh = if policy.force_rf64 {
            String::from("策略强制启用 RF64 64 位扩展容器")
        } else if data_exceeds {
            String::from("PCM data 块超出 32 位上限，切换为 RF64")
        } else if any_chunk_overflow {
            String::from("元数据或附加子块超出 32 位上限，切换为 RF64 并写入 ds64 长度表")
        } else {
            String::from("RIFF 总负载达到 32 位安全阈值，切换为 RF64")
        };

        let ds64 = Ds64TableSpec {
            riff_size: riff_payload_bytes,
            data_size: data_payload_bytes,
            sample_count: audio.sample_frames,
            overflow_table: ds64_preview.overflow_table,
        };

        return Ok(Rf64SwitchDecision {
            format: ContainerFormat::Rf64Extended,
            reason_zh,
            riff_payload_bytes,
            total_file_bytes,
            data_payload_bytes,
            chna_payload_bytes,
            axml_payload_bytes,
            threshold_bytes,
            ds64: Some(ds64),
        });
    }

    if policy.reserve_junk_when_riff {
        let junk_total = padded_chunk_size(28)?;
        let with_junk =
            base_payload
                .checked_add(junk_total)
                .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                    context: String::from("JUNK 预留字节数"),
                })?;
        if with_junk <= threshold_bytes {
            let total_file_bytes =
                8u64.checked_add(with_junk)
                    .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                        context: String::from("带 JUNK 预留文件总字节数"),
                    })?;
            return Ok(Rf64SwitchDecision {
                format: ContainerFormat::StandardRiffWithJunkReserve,
                reason_zh: String::from("未超出 32 位阈值，保留 JUNK 占位以支持原位升级 RF64"),
                riff_payload_bytes: with_junk,
                total_file_bytes,
                data_payload_bytes,
                chna_payload_bytes,
                axml_payload_bytes,
                threshold_bytes,
                ds64: None,
            });
        }
    }

    let total_file_bytes =
        8u64.checked_add(base_payload)
            .ok_or_else(|| AdmBwfSpecError::SizeOverflow {
                context: String::from("标准 RIFF 文件总字节数"),
            })?;
    Ok(Rf64SwitchDecision {
        format: ContainerFormat::StandardRiffWave,
        reason_zh: String::from("未超出 32 位阈值，采用标准 RIFF WAVE 容器"),
        riff_payload_bytes: base_payload,
        total_file_bytes,
        data_payload_bytes,
        chna_payload_bytes,
        axml_payload_bytes,
        threshold_bytes,
        ds64: None,
    })
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(prime);
    }
}

fn compute_report_fingerprint(
    chna: &ChnaValidationSummary,
    axml: &AxmlValidationSummary,
    budget: &AdmBudgetUsage,
    rf64: &Rf64SwitchDecision,
) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_update(&mut hash, &chna.track_count.to_le_bytes());
    for (track, uid) in &chna.track_to_uid {
        fnv1a_update(&mut hash, &track.to_le_bytes());
        fnv1a_update(&mut hash, uid.as_bytes());
    }
    fnv1a_update(&mut hash, &axml.object_count.to_le_bytes());
    fnv1a_update(&mut hash, &(axml.total_blocks as u64).to_le_bytes());
    fnv1a_update(&mut hash, &budget.metadata_bytes_used.to_le_bytes());
    fnv1a_update(&mut hash, &(rf64.format as u8).to_le_bytes());
    fnv1a_update(&mut hash, &rf64.total_file_bytes.to_le_bytes());
    format!("adm-w161:{:016x}", hash)
}

pub fn validate_adm_bwf_export(
    chna_entries: &[ChnaAudioIdEntry],
    chna_policy: &ChnaValidationPolicy,
    axml_doc: &AxmlDocumentSpec,
    axml_policy: &AxmlContinuityPolicy,
    budget: &AdmMetadataBudget,
    audio: &AudioPayloadSpec,
    rf64_policy: &Rf64DecisionPolicy,
) -> Result<AdmBwfValidationReport, AdmBwfSpecError> {
    budget.validate()?;
    let audio_duration_ns = audio.duration_ns()?;

    let mut effective_chna_policy = chna_policy.clone();
    if effective_chna_policy.expected_pcm_channels.is_none() {
        effective_chna_policy.expected_pcm_channels = Some(audio.channel_count);
    }

    let chna = validate_chna_chunk(chna_entries, &effective_chna_policy)?;
    let uid_set: BTreeSet<String> = chna.uid_to_track.keys().cloned().collect();
    let axml = validate_axml_continuity(
        axml_doc,
        &uid_set,
        axml_policy,
        budget,
        Some(audio_duration_ns),
    )?;
    let budget_usage = evaluate_metadata_budget(&chna, &axml, budget)?;
    let rf64 = decide_rf64_switch(
        audio,
        chna.chunk_payload_bytes,
        axml.estimated_payload_bytes,
        rf64_policy,
    )?;

    let mut warnings: Vec<String> = Vec::new();
    warnings.extend(chna.warnings.iter().cloned());
    warnings.extend(axml.warnings.iter().cloned());
    warnings.extend(budget_usage.warnings.iter().cloned());

    let fingerprint = compute_report_fingerprint(&chna, &axml, &budget_usage, &rf64);

    Ok(AdmBwfValidationReport {
        chna,
        axml,
        budget: budget_usage,
        rf64,
        fingerprint,
        warnings,
    })
}

#[cfg(test)]
mod tests;
