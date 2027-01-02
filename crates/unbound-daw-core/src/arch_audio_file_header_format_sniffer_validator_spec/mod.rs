use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_CHUNKS_DEFAULT: usize = 2048;
const MAX_EXTENSION_LEN: usize = 16;
const RIFF_MAX_U32: u64 = u32::MAX as u64;
const W64_HEADER_BYTES: u64 = 24;
const W64_CONTAINER_HEADER_BYTES: u64 = 40;
const CAF_CHUNK_HEADER_BYTES: u64 = 12;
const CAF_FILE_HEADER_BYTES: u64 = 8;
const OGG_BASE_HEADER_BYTES: usize = 27;
const FLAC_STREAMINFO_BYTES: usize = 34;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

const W64_GUID_RIFF: [u8; 16] = [
    0x72, 0x69, 0x66, 0x66, 0x2e, 0x91, 0xcf, 0x11, 0xa5, 0xd6, 0x28, 0xdb, 0x04, 0xc1, 0x00, 0x00,
];
const W64_GUID_WAVE: [u8; 16] = [
    0x77, 0x61, 0x76, 0x65, 0xf3, 0xac, 0xd3, 0x11, 0x8c, 0xd1, 0x00, 0xc0, 0x4f, 0x8e, 0xdb, 0x8a,
];
const W64_GUID_FMT: [u8; 16] = [
    0x66, 0x6d, 0x74, 0x20, 0xf3, 0xac, 0xd3, 0x11, 0x8c, 0xd1, 0x00, 0xc0, 0x4f, 0x8e, 0xdb, 0x8a,
];
const W64_GUID_DATA: [u8; 16] = [
    0x64, 0x61, 0x74, 0x61, 0xf3, 0xac, 0xd3, 0x11, 0x8c, 0xd1, 0x00, 0xc0, 0x4f, 0x8e, 0xdb, 0x8a,
];
const W64_GUID_FACT: [u8; 16] = [
    0x66, 0x61, 0x63, 0x74, 0xf3, 0xac, 0xd3, 0x11, 0x8c, 0xd1, 0x00, 0xc0, 0x4f, 0x8e, 0xdb, 0x8a,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioContainerFormat {
    Wav,
    Rf64,
    W64,
    Aiff,
    Aifc,
    Flac,
    Ogg,
    Caf,
}

impl AudioContainerFormat {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Wav => "WAV（RIFF 波形容器）",
            Self::Rf64 => "RF64（64 位扩展广播波形容器）",
            Self::W64 => "Wave64（Sony 64 位波形容器）",
            Self::Aiff => "AIFF（音频交换文件格式）",
            Self::Aifc => "AIFC（压缩音频交换文件格式）",
            Self::Flac => "FLAC（无损音频编码容器）",
            Self::Ogg => "OGG（分页多媒体流容器）",
            Self::Caf => "CAF（Core Audio 64 位容器）",
        }
    }

    pub fn canonical_extension(self) -> &'static str {
        match self {
            Self::Wav | Self::Rf64 => "wav",
            Self::W64 => "w64",
            Self::Aiff => "aiff",
            Self::Aifc => "aifc",
            Self::Flac => "flac",
            Self::Ogg => "ogg",
            Self::Caf => "caf",
        }
    }

    pub fn supports_64bit_sizes(self) -> bool {
        matches!(self, Self::Rf64 | Self::W64 | Self::Caf)
    }

    pub fn matches_extension(self, ext: &str) -> bool {
        let lower = ext.trim().trim_start_matches('.').to_ascii_lowercase();
        match self {
            Self::Wav | Self::Rf64 => matches!(lower.as_str(), "wav" | "wave" | "rf64" | "bwf"),
            Self::W64 => lower == "w64",
            Self::Aiff => matches!(lower.as_str(), "aiff" | "aif"),
            Self::Aifc => matches!(lower.as_str(), "aifc" | "aiff" | "aif"),
            Self::Flac => lower == "flac",
            Self::Ogg => matches!(lower.as_str(), "ogg" | "oga" | "opus" | "spx"),
            Self::Caf => lower == "caf",
        }
    }

    pub fn recommended_64bit_upgrade(self) -> Self {
        match self {
            Self::Wav => Self::Rf64,
            Self::Aiff | Self::Aifc => Self::Caf,
            other => other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OggCodecKind {
    Vorbis,
    Opus,
    Flac,
    Speex,
    Unknown,
}

impl OggCodecKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Vorbis => "Vorbis",
            Self::Opus => "Opus",
            Self::Flac => "FLAC",
            Self::Speex => "Speex",
            Self::Unknown => "未知编码",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleEncoding {
    PcmInt,
    IeeeFloat,
    ALaw,
    MuLaw,
    Extensible,
    Compressed,
    Unknown,
}

impl SampleEncoding {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PcmInt => "整数 PCM",
            Self::IeeeFloat => "IEEE 浮点",
            Self::ALaw => "A-Law 压扩",
            Self::MuLaw => "Mu-Law 压扩",
            Self::Extensible => "WAVE_FORMAT_EXTENSIBLE",
            Self::Compressed => "压缩编码",
            Self::Unknown => "未知编码",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IssueSeverity {
    Info,
    Warning,
    Error,
    Fatal,
}

impl IssueSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
            Self::Fatal => "致命",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IssueCode {
    EmptyInput,
    HeaderTooShort,
    UnknownMagic,
    ExtensionMismatch,
    ContainerSizeMismatch,
    ContainerSizeOverflowU32,
    ChunkHeaderTruncated,
    ChunkPayloadTruncated,
    ChunkSizeInvalid,
    ChunkLimitExceeded,
    DuplicateCriticalChunk,
    MissingCriticalChunk,
    InvalidAudioParameter,
    OddChunkPaddingMissing,
    TrailingBytesDetected,
    Ds64Mismatch,
    Ds64MissingForRf64,
    CaffNegativeSizeStreaming,
    OggVersionUnsupported,
    OggSegmentTruncated,
    FlacMetadataTruncated,
    FlacStreamInfoMissing,
    TruncatedRecoverable,
    TruncatedPartialFrame,
    TruncatedNoReadableFrame,
}

impl IssueCode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EmptyInput => "空输入数据",
            Self::HeaderTooShort => "文件头字节不足",
            Self::UnknownMagic => "未知魔数签名",
            Self::ExtensionMismatch => "扩展名与魔数不匹配",
            Self::ContainerSizeMismatch => "容器声明长度与实际长度不一致",
            Self::ContainerSizeOverflowU32 => "32 位长度字段溢出风险",
            Self::ChunkHeaderTruncated => "块头部被截断",
            Self::ChunkPayloadTruncated => "块载荷越界或被截断",
            Self::ChunkSizeInvalid => "块长度非法",
            Self::ChunkLimitExceeded => "块数量超过上限",
            Self::DuplicateCriticalChunk => "关键块重复出现",
            Self::MissingCriticalChunk => "缺少关键块",
            Self::InvalidAudioParameter => "音频流参数非法",
            Self::OddChunkPaddingMissing => "奇数长度块缺少对齐填充字节",
            Self::TrailingBytesDetected => "容器末尾存在额外字节",
            Self::Ds64Mismatch => "ds64 块尺寸与容器不一致",
            Self::Ds64MissingForRf64 => "RF64 容器缺少 ds64 块",
            Self::CaffNegativeSizeStreaming => "CAF 数据块声明为流式未知长度",
            Self::OggVersionUnsupported => "OGG 分页版本不受支持",
            Self::OggSegmentTruncated => "OGG 分段数据被截断",
            Self::FlacMetadataTruncated => "FLAC 元数据块被截断",
            Self::FlacStreamInfoMissing => "FLAC 缺少 STREAMINFO 元数据块",
            Self::TruncatedRecoverable => "文件截断但可恢复部分完整帧",
            Self::TruncatedPartialFrame => "截断后仅剩不完整帧碎片",
            Self::TruncatedNoReadableFrame => "截断后无任何可读音频帧",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub code: IssueCode,
    pub severity: IssueSeverity,
    pub offset: u64,
    pub chunk_id: String,
    pub message_zh: String,
    pub suggestion_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderValidationError {
    EmptyInput,
    HeaderTooShort {
        required: usize,
        actual: usize,
    },
    UnknownFormat {
        prefix_hex: String,
    },
    InvalidPolicy {
        reason_zh: String,
    },
    MalformedContainer {
        format: AudioContainerFormat,
        offset: u64,
        reason_zh: String,
    },
    SizeOverflow {
        format: AudioContainerFormat,
        declared_size: u64,
        actual_size: u64,
    },
    ChunkLimitExceeded {
        limit: usize,
    },
}

impl fmt::Display for HeaderValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "输入音频数据为空，无法执行魔数嗅探与块校验。"),
            Self::HeaderTooShort { required, actual } => write!(
                f,
                "文件头字节不足：至少需要 {required} 字节，实际仅 {actual} 字节。"
            ),
            Self::UnknownFormat { prefix_hex } => {
                write!(
                    f,
                    "无法识别的音频文件头魔数（前导十六进制：{prefix_hex}）。"
                )
            }
            Self::InvalidPolicy { reason_zh } => {
                write!(f, "校验策略参数非法：{reason_zh}")
            }
            Self::MalformedContainer {
                format,
                offset,
                reason_zh,
            } => write!(
                f,
                "{}在偏移 {offset} 字节处解析失败：{reason_zh}",
                format.display_name_zh()
            ),
            Self::SizeOverflow {
                format,
                declared_size,
                actual_size,
            } => write!(
                f,
                "{}发生 32 位长度溢出：声明长度 {declared_size} 字节，实际长度 {actual_size} 字节。",
                format.display_name_zh()
            ),
            Self::ChunkLimitExceeded { limit } => {
                write!(f, "音频容器块数量超过安全上限（最多允许 {limit} 个块）。")
            }
        }
    }
}

impl Error for HeaderValidationError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationPolicy {
    pub max_chunks: usize,
    pub allow_truncated_recovery: bool,
    pub allow_trailing_bytes: bool,
    pub verify_extension_hint: bool,
    pub strict_odd_padding: bool,
    pub max_reasonable_sample_rate: u32,
    pub max_reasonable_channels: u16,
    pub allow_unknown_u32_overflow_placeholder: bool,
}

impl Default for ValidationPolicy {
    fn default() -> Self {
        Self {
            max_chunks: MAX_CHUNKS_DEFAULT,
            allow_truncated_recovery: true,
            allow_trailing_bytes: true,
            verify_extension_hint: true,
            strict_odd_padding: false,
            max_reasonable_sample_rate: 768_000,
            max_reasonable_channels: 256,
            allow_unknown_u32_overflow_placeholder: false,
        }
    }
}

impl ValidationPolicy {
    pub fn strict() -> Self {
        Self {
            max_chunks: 1024,
            allow_truncated_recovery: false,
            allow_trailing_bytes: false,
            verify_extension_hint: true,
            strict_odd_padding: true,
            max_reasonable_sample_rate: 384_000,
            max_reasonable_channels: 128,
            allow_unknown_u32_overflow_placeholder: false,
        }
    }

    pub fn validate(&self) -> Result<(), HeaderValidationError> {
        if self.max_chunks == 0 || self.max_chunks > 100_000 {
            return Err(HeaderValidationError::InvalidPolicy {
                reason_zh: "最大块数量必须在 1 到 100000 之间。".to_string(),
            });
        }
        if self.max_reasonable_sample_rate < 1_000 {
            return Err(HeaderValidationError::InvalidPolicy {
                reason_zh: "最大合理采样率不得低于 1000 Hz。".to_string(),
            });
        }
        if self.max_reasonable_channels == 0 {
            return Err(HeaderValidationError::InvalidPolicy {
                reason_zh: "最大合理声道数必须大于 0。".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SniffResult {
    pub format: AudioContainerFormat,
    pub confidence_bps: u16,
    pub magic_hex: String,
    pub sub_format_label: String,
    pub extension_hint: Option<String>,
    pub extension_matched: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkRecord {
    pub index: usize,
    pub id: String,
    pub header_offset: u64,
    pub payload_offset: u64,
    pub declared_size: u64,
    pub available_size: u64,
    pub padded_advance: u64,
    pub is_truncated: bool,
    pub is_streaming_unknown_size: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ds64Metadata {
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub table_length: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioStreamInfo {
    pub encoding: SampleEncoding,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub block_align: u32,
    pub byte_rate: u64,
    pub ogg_codec: Option<OggCodecKind>,
    pub total_declared_frames: Option<u64>,
}

impl AudioStreamInfo {
    pub fn bytes_per_frame(&self) -> Option<u64> {
        if self.block_align > 0 {
            return Some(u64::from(self.block_align));
        }
        if self.channels == 0 || self.bits_per_sample == 0 {
            return None;
        }
        let bytes_per_sample = u64::from(self.bits_per_sample).div_ceil(8);
        u64::from(self.channels).checked_mul(bytes_per_sample)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverflowRiskKind {
    None,
    U32PlaceholderWithoutRf64,
    ActualFileExceedsU32,
    ChunkRangeExceedsU32,
    SuspectedU32Wraparound,
    Ds64HeaderInconsistent,
}

impl OverflowRiskKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无 4GB 溢出风险",
            Self::U32PlaceholderWithoutRf64 => "非 RF64 容器使用了 0xFFFFFFFF 占位长度",
            Self::ActualFileExceedsU32 => "实际文件体积超过 4GB（32 位上限）",
            Self::ChunkRangeExceedsU32 => "块结束偏移超过 32 位地址上限",
            Self::SuspectedU32Wraparound => "疑似发生 32 位长度回绕",
            Self::Ds64HeaderInconsistent => "ds64 64 位尺寸与容器记录不一致",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverflowRiskAssessment {
    pub kind: OverflowRiskKind,
    pub has_overflow_risk: bool,
    pub declared_container_size: Option<u64>,
    pub actual_file_size: u64,
    pub max_chunk_end_offset: u64,
    pub recommended_format: AudioContainerFormat,
    pub detail_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TruncationRecoveryVerdict {
    FullyIntact,
    RecoverableTruncated,
    PartialFrameOnly,
    NoReadableFrames,
    UnknownFrameLayout,
    StreamingLengthUnknown,
}

impl TruncationRecoveryVerdict {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FullyIntact => "完整无截断",
            Self::RecoverableTruncated => "已截断，可恢复完整音频帧",
            Self::PartialFrameOnly => "已截断，仅剩余不足一帧的残片",
            Self::NoReadableFrames => "已截断，无任何可读音频帧",
            Self::UnknownFrameLayout => "帧布局未知，无法精确估算",
            Self::StreamingLengthUnknown => "流式未知长度，按实际可用字节估算",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruncationEstimate {
    pub verdict: TruncationRecoveryVerdict,
    pub is_truncated: bool,
    pub data_payload_offset: Option<u64>,
    pub declared_audio_bytes: Option<u64>,
    pub available_audio_bytes: u64,
    pub bytes_per_frame: Option<u64>,
    pub declared_frames: Option<u64>,
    pub readable_frames: Option<u64>,
    pub missing_frames: Option<u64>,
    pub trailing_partial_frame_bytes: u64,
    pub completion_bps: Option<u16>,
    pub readable_duration_ms: Option<u64>,
    pub declared_duration_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SniffAndValidateReport {
    pub sniff: SniffResult,
    pub actual_file_size: u64,
    pub declared_container_size: Option<u64>,
    pub chunk_count: usize,
    pub chunks: Vec<ChunkRecord>,
    pub chunk_counts_by_id: BTreeMap<String, usize>,
    pub ds64: Option<Ds64Metadata>,
    pub stream_info: Option<AudioStreamInfo>,
    pub overflow: OverflowRiskAssessment,
    pub truncation: TruncationEstimate,
    pub issues: Vec<ValidationIssue>,
    pub header_fingerprint_fnv1a64: u64,
}

impl SniffAndValidateReport {
    pub fn has_errors(&self) -> bool {
        self.issues
            .iter()
            .any(|item| matches!(item.severity, IssueSeverity::Error | IssueSeverity::Fatal))
    }

    pub fn has_warnings(&self) -> bool {
        self.issues
            .iter()
            .any(|item| item.severity == IssueSeverity::Warning)
    }

    pub fn is_recoverable(&self) -> bool {
        matches!(
            self.truncation.verdict,
            TruncationRecoveryVerdict::FullyIntact
                | TruncationRecoveryVerdict::RecoverableTruncated
                | TruncationRecoveryVerdict::StreamingLengthUnknown
        )
    }

    pub fn unique_chunk_ids(&self) -> BTreeSet<String> {
        self.chunk_counts_by_id.keys().cloned().collect()
    }

    pub fn issue_counts_by_severity(&self) -> BTreeMap<IssueSeverity, usize> {
        let mut counts = BTreeMap::new();
        for item in &self.issues {
            *counts.entry(item.severity).or_insert(0) += 1;
        }
        counts
    }

    pub fn summary_zh(&self) -> String {
        let error_count = self
            .issues
            .iter()
            .filter(|i| matches!(i.severity, IssueSeverity::Error | IssueSeverity::Fatal))
            .count();
        let warn_count = self
            .issues
            .iter()
            .filter(|i| i.severity == IssueSeverity::Warning)
            .count();
        let frames_desc = match self.truncation.readable_frames {
            Some(frames) => format!("{frames} 帧"),
            None => "未知".to_string(),
        };
        format!(
            "格式={}，实际长度={} 字节，块数={}，溢出风险={}，恢复状态={}，可读帧={}，错误={}，警告={}",
            self.sniff.format.display_name_zh(),
            self.actual_file_size,
            self.chunk_count,
            self.overflow.kind.label_zh(),
            self.truncation.verdict.label_zh(),
            frames_desc,
            error_count,
            warn_count
        )
    }
}

pub fn sniff_format(
    header: &[u8],
    extension_hint: Option<&str>,
) -> Result<SniffResult, HeaderValidationError> {
    if header.is_empty() {
        return Err(HeaderValidationError::EmptyInput);
    }
    if header.len() < 4 {
        return Err(HeaderValidationError::HeaderTooShort {
            required: 4,
            actual: header.len(),
        });
    }

    let normalized_ext = extension_hint
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s.len() <= MAX_EXTENSION_LEN);

    let detected = if header.len() >= 12 && &header[0..4] == b"RIFF" && &header[8..12] == b"WAVE" {
        Some((
            AudioContainerFormat::Wav,
            10_000,
            "RIFF/WAVE".to_string(),
            12,
        ))
    } else if header.len() >= 12 && &header[0..4] == b"RF64" && &header[8..12] == b"WAVE" {
        Some((
            AudioContainerFormat::Rf64,
            10_000,
            "RF64/WAVE".to_string(),
            12,
        ))
    } else if header.len() >= 40
        && header[0..16] == W64_GUID_RIFF
        && header[24..40] == W64_GUID_WAVE
    {
        Some((
            AudioContainerFormat::W64,
            10_000,
            "Wave64/GUID".to_string(),
            40,
        ))
    } else if header.len() >= 16 && header[0..16] == W64_GUID_RIFF {
        return Err(HeaderValidationError::HeaderTooShort {
            required: 40,
            actual: header.len(),
        });
    } else if header.len() >= 12 && &header[0..4] == b"FORM" && &header[8..12] == b"AIFF" {
        Some((
            AudioContainerFormat::Aiff,
            10_000,
            "FORM/AIFF".to_string(),
            12,
        ))
    } else if header.len() >= 12 && &header[0..4] == b"FORM" && &header[8..12] == b"AIFC" {
        Some((
            AudioContainerFormat::Aifc,
            10_000,
            "FORM/AIFC".to_string(),
            12,
        ))
    } else if &header[0..4] == b"fLaC" {
        Some((AudioContainerFormat::Flac, 10_000, "fLaC".to_string(), 4))
    } else if &header[0..4] == b"OggS" {
        Some((AudioContainerFormat::Ogg, 10_000, "OggS".to_string(), 4))
    } else if &header[0..4] == b"caff" {
        if header.len() < 8 {
            return Err(HeaderValidationError::HeaderTooShort {
                required: 8,
                actual: header.len(),
            });
        }
        Some((
            AudioContainerFormat::Caf,
            10_000,
            "caff/CoreAudio".to_string(),
            8,
        ))
    } else if (&header[0..4] == b"RIFF" || &header[0..4] == b"RF64" || &header[0..4] == b"FORM")
        && header.len() < 12
    {
        return Err(HeaderValidationError::HeaderTooShort {
            required: 12,
            actual: header.len(),
        });
    } else {
        None
    };

    let (format, confidence_bps, sub_format_label, magic_len) = match detected {
        Some(value) => value,
        None => {
            let preview_len = header.len().min(16);
            return Err(HeaderValidationError::UnknownFormat {
                prefix_hex: bytes_to_hex(&header[0..preview_len]),
            });
        }
    };

    let extension_matched = normalized_ext
        .as_deref()
        .map(|ext| format.matches_extension(ext));

    Ok(SniffResult {
        format,
        confidence_bps,
        magic_hex: bytes_to_hex(&header[0..magic_len.min(header.len())]),
        sub_format_label,
        extension_hint: normalized_ext,
        extension_matched,
    })
}

pub fn sniff_and_validate(
    bytes: &[u8],
    actual_file_size_override: Option<u64>,
    extension_hint: Option<&str>,
    policy: &ValidationPolicy,
) -> Result<SniffAndValidateReport, HeaderValidationError> {
    policy.validate()?;
    let sniff = sniff_format(bytes, extension_hint)?;
    let actual_file_size = actual_file_size_override.unwrap_or(bytes.len() as u64);
    let fingerprint = fnv1a_64(&bytes[0..bytes.len().min(512)]);

    let mut issues = Vec::new();
    if policy.verify_extension_hint
        && let Some(false) = sniff.extension_matched
    {
        let ext = sniff.extension_hint.as_deref().unwrap_or("无");
        issues.push(ValidationIssue {
            code: IssueCode::ExtensionMismatch,
            severity: IssueSeverity::Warning,
            offset: 0,
            chunk_id: "MAGIC".to_string(),
            message_zh: format!(
                "文件扩展名 .{ext} 与实际魔数识别格式 {} 不匹配。",
                sniff.format.display_name_zh()
            ),
            suggestion_zh: format!(
                "建议按魔数格式 {} 解析，或重命名扩展名为 .{}。",
                sniff.format.display_name_zh(),
                sniff.format.canonical_extension()
            ),
        });
    }

    let mut ctx = ParseContext {
        format: sniff.format,
        bytes,
        actual_file_size,
        policy,
        chunks: Vec::new(),
        chunk_counts_by_id: BTreeMap::new(),
        ds64: None,
        stream_info: None,
        declared_container_size: None,
        data_payload_offset: None,
        data_declared_size: None,
        data_streaming_unknown: false,
        max_chunk_end_offset: 0,
        issues,
    };

    match sniff.format {
        AudioContainerFormat::Wav | AudioContainerFormat::Rf64 => parse_riff_or_rf64(&mut ctx)?,
        AudioContainerFormat::W64 => parse_w64(&mut ctx)?,
        AudioContainerFormat::Aiff | AudioContainerFormat::Aifc => parse_aiff(&mut ctx)?,
        AudioContainerFormat::Flac => parse_flac(&mut ctx)?,
        AudioContainerFormat::Ogg => parse_ogg(&mut ctx)?,
        AudioContainerFormat::Caf => parse_caf(&mut ctx)?,
    }

    if let Some(ref info) = ctx.stream_info {
        validate_stream_info(info, policy, &mut ctx.issues);
    }

    let overflow = assess_overflow_risk(&ctx);
    push_overflow_issue_if_needed(&overflow, &mut ctx.issues);

    let truncation = estimate_truncation(&ctx);
    push_truncation_issue_if_needed(&truncation, &mut ctx.issues);

    Ok(SniffAndValidateReport {
        sniff,
        actual_file_size,
        declared_container_size: ctx.declared_container_size,
        chunk_count: ctx.chunks.len(),
        chunks: ctx.chunks,
        chunk_counts_by_id: ctx.chunk_counts_by_id,
        ds64: ctx.ds64,
        stream_info: ctx.stream_info,
        overflow,
        truncation,
        issues: ctx.issues,
        header_fingerprint_fnv1a64: fingerprint,
    })
}

pub fn estimate_readable_frames(
    declared_audio_bytes: Option<u64>,
    available_audio_bytes: u64,
    sample_rate_hz: u32,
    channels: u16,
    bits_per_sample: u16,
    block_align_override: Option<u32>,
) -> TruncationEstimate {
    let bytes_per_frame = if let Some(align) = block_align_override
        && align > 0
    {
        Some(u64::from(align))
    } else if channels > 0 && bits_per_sample > 0 {
        let bps = u64::from(bits_per_sample).div_ceil(8);
        u64::from(channels).checked_mul(bps)
    } else {
        None
    };

    let is_truncated = match declared_audio_bytes {
        Some(declared) => available_audio_bytes < declared,
        None => false,
    };

    let Some(bpf) = bytes_per_frame else {
        return TruncationEstimate {
            verdict: if declared_audio_bytes.is_none() {
                TruncationRecoveryVerdict::StreamingLengthUnknown
            } else {
                TruncationRecoveryVerdict::UnknownFrameLayout
            },
            is_truncated,
            data_payload_offset: None,
            declared_audio_bytes,
            available_audio_bytes,
            bytes_per_frame: None,
            declared_frames: None,
            readable_frames: None,
            missing_frames: None,
            trailing_partial_frame_bytes: 0,
            completion_bps: None,
            readable_duration_ms: None,
            declared_duration_ms: None,
        };
    };

    let readable_frames = available_audio_bytes / bpf;
    let trailing_partial_frame_bytes = available_audio_bytes % bpf;
    let declared_frames = declared_audio_bytes.map(|d| d / bpf);
    let missing_frames = declared_frames.map(|d| d.saturating_sub(readable_frames));

    let completion_bps = match declared_audio_bytes {
        Some(0) => Some(10_000),
        Some(declared) => {
            let capped = available_audio_bytes.min(declared);
            let ratio = u128::from(capped).saturating_mul(10_000) / u128::from(declared);
            Some(ratio.min(10_000) as u16)
        }
        None => None,
    };

    let readable_duration_ms = frames_to_duration_ms(readable_frames, sample_rate_hz);
    let declared_duration_ms =
        declared_frames.and_then(|f| frames_to_duration_ms(f, sample_rate_hz));

    let verdict = match declared_audio_bytes {
        None => TruncationRecoveryVerdict::StreamingLengthUnknown,
        Some(declared) if available_audio_bytes >= declared => {
            TruncationRecoveryVerdict::FullyIntact
        }
        Some(_) if readable_frames > 0 => TruncationRecoveryVerdict::RecoverableTruncated,
        Some(_) if trailing_partial_frame_bytes > 0 => TruncationRecoveryVerdict::PartialFrameOnly,
        Some(_) => TruncationRecoveryVerdict::NoReadableFrames,
    };

    TruncationEstimate {
        verdict,
        is_truncated,
        data_payload_offset: None,
        declared_audio_bytes,
        available_audio_bytes,
        bytes_per_frame: Some(bpf),
        declared_frames,
        readable_frames: Some(readable_frames),
        missing_frames,
        trailing_partial_frame_bytes,
        completion_bps,
        readable_duration_ms,
        declared_duration_ms,
    }
}

pub fn assess_4gb_overflow_risk(
    format: AudioContainerFormat,
    declared_container_size: Option<u64>,
    actual_file_size: u64,
    max_chunk_end_offset: u64,
    ds64: Option<&Ds64Metadata>,
) -> OverflowRiskAssessment {
    let recommended_format = format.recommended_64bit_upgrade();

    if format == AudioContainerFormat::Rf64 {
        if let Some(meta) = ds64 {
            let expected_file_size = meta.riff_size.checked_add(8);
            if expected_file_size != Some(actual_file_size)
                && actual_file_size > expected_file_size.unwrap_or(0)
            {
                return OverflowRiskAssessment {
                    kind: OverflowRiskKind::Ds64HeaderInconsistent,
                    has_overflow_risk: true,
                    declared_container_size: expected_file_size,
                    actual_file_size,
                    max_chunk_end_offset,
                    recommended_format: AudioContainerFormat::Rf64,
                    detail_zh: format!(
                        "RF64 ds64 声明总长 {} 字节小于实际文件长度 {} 字节，需复核 64 位头同步。",
                        expected_file_size.unwrap_or(0),
                        actual_file_size
                    ),
                };
            }
        }
        return OverflowRiskAssessment {
            kind: OverflowRiskKind::None,
            has_overflow_risk: false,
            declared_container_size,
            actual_file_size,
            max_chunk_end_offset,
            recommended_format: AudioContainerFormat::Rf64,
            detail_zh: "RF64 容器原生支持 64 位长度寻址，无 4GB 溢出风险。".to_string(),
        };
    }

    if format.supports_64bit_sizes() {
        return OverflowRiskAssessment {
            kind: OverflowRiskKind::None,
            has_overflow_risk: false,
            declared_container_size,
            actual_file_size,
            max_chunk_end_offset,
            recommended_format: format,
            detail_zh: format!(
                "{}原生支持 64 位长度字段，无 4GB 溢出风险。",
                format.display_name_zh()
            ),
        };
    }

    if actual_file_size > RIFF_MAX_U32 {
        return OverflowRiskAssessment {
            kind: OverflowRiskKind::ActualFileExceedsU32,
            has_overflow_risk: true,
            declared_container_size,
            actual_file_size,
            max_chunk_end_offset,
            recommended_format,
            detail_zh: format!(
                "实际文件长度 {} 字节已超过 32 位容器上限（{} 字节），建议迁移至 {}。",
                actual_file_size,
                RIFF_MAX_U32,
                recommended_format.display_name_zh()
            ),
        };
    }

    if max_chunk_end_offset > RIFF_MAX_U32 {
        return OverflowRiskAssessment {
            kind: OverflowRiskKind::ChunkRangeExceedsU32,
            has_overflow_risk: true,
            declared_container_size,
            actual_file_size,
            max_chunk_end_offset,
            recommended_format,
            detail_zh: format!(
                "块结束偏移 {} 字节超过 32 位寻址上限，建议升级为 {}。",
                max_chunk_end_offset,
                recommended_format.display_name_zh()
            ),
        };
    }

    if let Some(declared) = declared_container_size {
        if matches!(
            format,
            AudioContainerFormat::Wav | AudioContainerFormat::Aiff | AudioContainerFormat::Aifc
        ) && declared.saturating_sub(8) == RIFF_MAX_U32
        {
            return OverflowRiskAssessment {
                kind: OverflowRiskKind::U32PlaceholderWithoutRf64,
                has_overflow_risk: true,
                declared_container_size,
                actual_file_size,
                max_chunk_end_offset,
                recommended_format,
                detail_zh: format!(
                    "非 64 位容器使用了 0xFFFFFFFF 占位长度，建议转换为 {}。",
                    recommended_format.display_name_zh()
                ),
            };
        }

        if declared < actual_file_size && actual_file_size.saturating_sub(declared) >= (1u64 << 31)
        {
            return OverflowRiskAssessment {
                kind: OverflowRiskKind::SuspectedU32Wraparound,
                has_overflow_risk: true,
                declared_container_size,
                actual_file_size,
                max_chunk_end_offset,
                recommended_format,
                detail_zh: format!(
                    "容器声明长度 {} 字节远小于实际文件长度 {} 字节，疑似 32 位整数回绕。",
                    declared, actual_file_size
                ),
            };
        }
    }

    OverflowRiskAssessment {
        kind: OverflowRiskKind::None,
        has_overflow_risk: false,
        declared_container_size,
        actual_file_size,
        max_chunk_end_offset,
        recommended_format: format,
        detail_zh: "当前容器尺寸处于 32 位安全区间内。".to_string(),
    }
}

pub fn decode_ieee80_sample_rate(bytes: &[u8; 10]) -> Option<u32> {
    let exponent_raw = u16::from_be_bytes([bytes[0], bytes[1]]);
    let sign = exponent_raw & 0x8000;
    let exponent = (exponent_raw & 0x7fff) as i32;
    let mantissa = u64::from_be_bytes([
        bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9],
    ]);

    if sign != 0 || (exponent == 0 && mantissa == 0) {
        return None;
    }
    if exponent == 0x7fff {
        return None;
    }

    let unbiased = exponent - 16_383;
    if !(0..=31).contains(&unbiased) {
        return None;
    }
    let shift = 63 - unbiased;
    let value = mantissa >> shift;
    if value == 0 || value > u64::from(u32::MAX) {
        return None;
    }
    Some(value as u32)
}

pub fn encode_ieee80_sample_rate(sample_rate_hz: u32) -> [u8; 10] {
    if sample_rate_hz == 0 {
        return [0u8; 10];
    }
    let leading_zeros = sample_rate_hz.leading_zeros();
    let bit_pos = 31 - leading_zeros;
    let exponent = 16_383u16 + bit_pos as u16;
    let mantissa = u64::from(sample_rate_hz) << (63 - bit_pos);
    let mut out = [0u8; 10];
    let exp_bytes = exponent.to_be_bytes();
    out[0] = exp_bytes[0];
    out[1] = exp_bytes[1];
    let man_bytes = mantissa.to_be_bytes();
    out[2..10].copy_from_slice(&man_bytes);
    out
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

struct ParseContext<'a> {
    format: AudioContainerFormat,
    bytes: &'a [u8],
    actual_file_size: u64,
    policy: &'a ValidationPolicy,
    chunks: Vec<ChunkRecord>,
    chunk_counts_by_id: BTreeMap<String, usize>,
    ds64: Option<Ds64Metadata>,
    stream_info: Option<AudioStreamInfo>,
    declared_container_size: Option<u64>,
    data_payload_offset: Option<u64>,
    data_declared_size: Option<u64>,
    data_streaming_unknown: bool,
    max_chunk_end_offset: u64,
    issues: Vec<ValidationIssue>,
}

impl<'a> ParseContext<'a> {
    fn record_chunk(&mut self, record: ChunkRecord) -> Result<(), HeaderValidationError> {
        if self.chunks.len() >= self.policy.max_chunks {
            self.issues.push(ValidationIssue {
                code: IssueCode::ChunkLimitExceeded,
                severity: IssueSeverity::Fatal,
                offset: record.header_offset,
                chunk_id: record.id.clone(),
                message_zh: format!(
                    "容器块数量超过策略上限（{} 个），已终止后续扫描。",
                    self.policy.max_chunks
                ),
                suggestion_zh: "检查文件是否包含畸形循环块或调高策略上限。".to_string(),
            });
            return Err(HeaderValidationError::ChunkLimitExceeded {
                limit: self.policy.max_chunks,
            });
        }
        let end = record.payload_offset.saturating_add(record.declared_size);
        if !record.is_streaming_unknown_size && end > self.max_chunk_end_offset {
            self.max_chunk_end_offset = end;
        }
        *self
            .chunk_counts_by_id
            .entry(record.id.clone())
            .or_insert(0) += 1;
        self.chunks.push(record);
        Ok(())
    }

    fn count_chunk(&self, id: &str) -> usize {
        self.chunk_counts_by_id.get(id).copied().unwrap_or(0)
    }

    fn warn_duplicate(&mut self, id: &str, offset: u64) {
        self.issues.push(ValidationIssue {
            code: IssueCode::DuplicateCriticalChunk,
            severity: IssueSeverity::Warning,
            offset,
            chunk_id: id.to_string(),
            message_zh: format!("关键块 {id} 重复出现，后续元数据可能覆盖先前定义。"),
            suggestion_zh: "仅保留首个合法关键块并记录审计警告。".to_string(),
        });
    }
}

fn parse_riff_or_rf64(ctx: &mut ParseContext<'_>) -> Result<(), HeaderValidationError> {
    let raw_size = match read_u32_le(ctx.bytes, 4) {
        Some(v) => u64::from(v),
        None => {
            return Err(HeaderValidationError::HeaderTooShort {
                required: 12,
                actual: ctx.bytes.len(),
            });
        }
    };

    let mut declared_total = raw_size.checked_add(8).unwrap_or(u64::MAX);
    ctx.declared_container_size = Some(declared_total);
    let mut offset: u64 = 12;

    while offset < ctx.actual_file_size {
        let off_usize = match usize::try_from(offset) {
            Ok(v) => v,
            Err(_) => break,
        };
        if off_usize >= ctx.bytes.len() {
            break;
        }
        let remaining_in_buf = ctx.bytes.len() - off_usize;
        if remaining_in_buf < 8 {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::ChunkHeaderTruncated,
                severity: IssueSeverity::Error,
                offset,
                chunk_id: "????".to_string(),
                message_zh: format!(
                    "偏移 {offset} 处仅剩 {remaining_in_buf} 字节，不足以构成 8 字节 RIFF 块头。"
                ),
                suggestion_zh: "停止继续遍历子块并尝试基于已解析的 data 偏移恢复可读帧。"
                    .to_string(),
            });
            break;
        }

        let id = format_fourcc(&ctx.bytes[off_usize..off_usize + 4]);
        let raw_chunk_size = u64::from(read_u32_le(ctx.bytes, off_usize + 4).unwrap_or(0));
        let payload_offset = match offset.checked_add(8) {
            Some(v) => v,
            None => {
                ctx.issues.push(ValidationIssue {
                    code: IssueCode::ChunkSizeInvalid,
                    severity: IssueSeverity::Fatal,
                    offset,
                    chunk_id: id,
                    message_zh: "子块载荷起始偏移发生 64 位整数溢出。".to_string(),
                    suggestion_zh: "立即拒绝该畸形文件。".to_string(),
                });
                break;
            }
        };

        let declared_size = if ctx.format == AudioContainerFormat::Rf64
            && id == "data"
            && raw_chunk_size == RIFF_MAX_U32
        {
            if let Some(ref meta) = ctx.ds64 {
                meta.data_size
            } else {
                ctx.issues.push(ValidationIssue {
                    code: IssueCode::Ds64MissingForRf64,
                    severity: IssueSeverity::Error,
                    offset,
                    chunk_id: id.clone(),
                    message_zh: "RF64 data 块使用 0xFFFFFFFF 占位但此前未发现 ds64 块。"
                        .to_string(),
                    suggestion_zh: "检查文件头顺序，确保 ds64 块位于 fmt/data 块之前。".to_string(),
                });
                raw_chunk_size
            }
        } else {
            raw_chunk_size
        };

        let available_size = ctx
            .actual_file_size
            .saturating_sub(payload_offset)
            .min(declared_size);
        let is_truncated = available_size < declared_size;
        let pad = if declared_size % 2 == 1 { 1u64 } else { 0u64 };
        let padded_advance = match declared_size.checked_add(pad) {
            Some(v) => v,
            None => {
                ctx.issues.push(ValidationIssue {
                    code: IssueCode::ChunkSizeInvalid,
                    severity: IssueSeverity::Error,
                    offset,
                    chunk_id: id,
                    message_zh: "奇数长度块对齐计算发生整数溢出。".to_string(),
                    suggestion_zh: "拒绝该畸形块长度并终止后续扫描。".to_string(),
                });
                break;
            }
        };

        let record = ChunkRecord {
            index: ctx.chunks.len(),
            id: id.clone(),
            header_offset: offset,
            payload_offset,
            declared_size,
            available_size,
            padded_advance,
            is_truncated,
            is_streaming_unknown_size: false,
        };
        ctx.record_chunk(record)?;

        if is_truncated {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::ChunkPayloadTruncated,
                severity: if ctx.policy.allow_truncated_recovery && id == "data" {
                    IssueSeverity::Warning
                } else {
                    IssueSeverity::Error
                },
                offset: payload_offset,
                chunk_id: id.clone(),
                message_zh: format!(
                    "块 {id} 声明长度 {declared_size} 字节，实际仅剩 {available_size} 字节。"
                ),
                suggestion_zh: "按实际可用字节数裁剪并执行帧边界对齐恢复。".to_string(),
            });
        } else if pad == 1 && payload_offset.saturating_add(declared_size) >= ctx.actual_file_size {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::OddChunkPaddingMissing,
                severity: if ctx.policy.strict_odd_padding {
                    IssueSeverity::Error
                } else {
                    IssueSeverity::Warning
                },
                offset: payload_offset.saturating_add(declared_size),
                chunk_id: id.clone(),
                message_zh: format!("奇数长度块 {id} 末尾缺少 1 字节偶对齐填充。"),
                suggestion_zh: "在容错模式下允许缺少末尾填充字节。".to_string(),
            });
        }

        let buf_payload_start = off_usize.saturating_add(8);
        let buf_payload_avail = ctx.bytes.len().saturating_sub(buf_payload_start);
        let buf_slice_len =
            buf_payload_avail.min(usize::try_from(available_size).unwrap_or(usize::MAX));
        let payload_slice = &ctx.bytes[buf_payload_start..buf_payload_start + buf_slice_len];

        match id.as_str() {
            "ds64" => {
                if ctx.count_chunk("ds64") > 1 {
                    ctx.warn_duplicate("ds64", offset);
                }
                if payload_slice.len() >= 28 {
                    let meta = Ds64Metadata {
                        riff_size: read_u64_le(payload_slice, 0).unwrap_or(0),
                        data_size: read_u64_le(payload_slice, 8).unwrap_or(0),
                        sample_count: read_u64_le(payload_slice, 16).unwrap_or(0),
                        table_length: read_u32_le(payload_slice, 24).unwrap_or(0),
                    };
                    if raw_size == RIFF_MAX_U32 {
                        declared_total = meta.riff_size.saturating_add(8);
                        ctx.declared_container_size = Some(declared_total);
                    }
                    ctx.ds64 = Some(meta);
                } else {
                    ctx.issues.push(ValidationIssue {
                        code: IssueCode::ChunkPayloadTruncated,
                        severity: IssueSeverity::Error,
                        offset: payload_offset,
                        chunk_id: "ds64".to_string(),
                        message_zh: "ds64 块长度不足 28 字节，无法读取完整 64 位尺寸信息。"
                            .to_string(),
                        suggestion_zh: "重新生成合规的 RF64 ds64 头部。".to_string(),
                    });
                }
            }
            "fmt " => {
                if ctx.count_chunk("fmt ") > 1 {
                    ctx.warn_duplicate("fmt ", offset);
                }
                parse_wav_fmt_chunk(payload_slice, payload_offset, ctx);
            }
            "data" => {
                if ctx.count_chunk("data") > 1 {
                    ctx.warn_duplicate("data", offset);
                }
                ctx.data_payload_offset = Some(payload_offset);
                ctx.data_declared_size = Some(declared_size);
            }
            _ => {}
        }

        let next = match payload_offset.checked_add(padded_advance) {
            Some(v) => v,
            None => break,
        };
        if next <= offset {
            break;
        }
        offset = next;
    }

    if ctx.format == AudioContainerFormat::Rf64 && ctx.ds64.is_none() {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::Ds64MissingForRf64,
            severity: IssueSeverity::Error,
            offset: 12,
            chunk_id: "ds64".to_string(),
            message_zh: "RF64 容器缺少必需的 ds64 元数据块。".to_string(),
            suggestion_zh: "确保 RF64 文件在 WAVE 标识后首先写入 ds64 块。".to_string(),
        });
    }
    if ctx.count_chunk("fmt ") == 0 {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::MissingCriticalChunk,
            severity: IssueSeverity::Error,
            offset: 0,
            chunk_id: "fmt ".to_string(),
            message_zh: "RIFF/WAVE 容器缺少必需的 fmt 格式块。".to_string(),
            suggestion_zh: "检查文件是否从中间截断或被错误封装。".to_string(),
        });
    }
    if ctx.data_payload_offset.is_none() {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::MissingCriticalChunk,
            severity: IssueSeverity::Error,
            offset: 0,
            chunk_id: "data".to_string(),
            message_zh: "RIFF/WAVE 容器缺少必需的 data 音频数据块。".to_string(),
            suggestion_zh: "文件可能仅包含元信息头部而没有音频载荷。".to_string(),
        });
    }

    check_container_size_consistency(declared_total, ctx);
    Ok(())
}

fn parse_wav_fmt_chunk(payload: &[u8], offset: u64, ctx: &mut ParseContext<'_>) {
    if payload.len() < 16 {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::ChunkPayloadTruncated,
            severity: IssueSeverity::Error,
            offset,
            chunk_id: "fmt ".to_string(),
            message_zh: format!(
                "fmt 块长度仅 {} 字节，小于最小规范 16 字节。",
                payload.len()
            ),
            suggestion_zh: "无法可靠确定声道数、采样率与位深。".to_string(),
        });
        return;
    }

    let format_tag = read_u16_le(payload, 0).unwrap_or(0);
    let channels = read_u16_le(payload, 2).unwrap_or(0);
    let sample_rate_hz = read_u32_le(payload, 4).unwrap_or(0);
    let byte_rate = u64::from(read_u32_le(payload, 8).unwrap_or(0));
    let block_align = u32::from(read_u16_le(payload, 12).unwrap_or(0));
    let bits_per_sample = read_u16_le(payload, 14).unwrap_or(0);

    let encoding = match format_tag {
        0x0001 => SampleEncoding::PcmInt,
        0x0003 => SampleEncoding::IeeeFloat,
        0x0006 => SampleEncoding::ALaw,
        0x0007 => SampleEncoding::MuLaw,
        0xfffe => SampleEncoding::Extensible,
        _ => SampleEncoding::Unknown,
    };

    let total_declared_frames = ctx.ds64.as_ref().map(|d| d.sample_count);
    ctx.stream_info = Some(AudioStreamInfo {
        encoding,
        sample_rate_hz,
        channels,
        bits_per_sample,
        block_align,
        byte_rate,
        ogg_codec: None,
        total_declared_frames,
    });
}

fn parse_w64(ctx: &mut ParseContext<'_>) -> Result<(), HeaderValidationError> {
    if ctx.bytes.len() < W64_CONTAINER_HEADER_BYTES as usize {
        return Err(HeaderValidationError::HeaderTooShort {
            required: W64_CONTAINER_HEADER_BYTES as usize,
            actual: ctx.bytes.len(),
        });
    }

    let declared_total = read_u64_le(ctx.bytes, 16).unwrap_or(0);
    ctx.declared_container_size = Some(declared_total);
    let mut offset = W64_CONTAINER_HEADER_BYTES;
    let mut fact_frames: Option<u64> = None;

    while offset < ctx.actual_file_size {
        let off_usize = match usize::try_from(offset) {
            Ok(v) => v,
            Err(_) => break,
        };
        if off_usize >= ctx.bytes.len() {
            break;
        }
        let remaining = ctx.bytes.len() - off_usize;
        if remaining < W64_HEADER_BYTES as usize {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::ChunkHeaderTruncated,
                severity: IssueSeverity::Error,
                offset,
                chunk_id: "W64?".to_string(),
                message_zh: format!(
                    "Wave64 块头不足 24 字节（偏移 {offset} 处仅剩 {remaining} 字节）。"
                ),
                suggestion_zh: "停止继续扫描后续 Wave64 块。".to_string(),
            });
            break;
        }

        let guid = &ctx.bytes[off_usize..off_usize + 16];
        let total_chunk_size = read_u64_le(ctx.bytes, off_usize + 16).unwrap_or(0);
        let id = w64_guid_label(guid);

        if total_chunk_size < W64_HEADER_BYTES {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::ChunkSizeInvalid,
                severity: IssueSeverity::Error,
                offset,
                chunk_id: id,
                message_zh: format!(
                    "Wave64 块总长 {total_chunk_size} 字节小于最小块头长度 24 字节。"
                ),
                suggestion_zh: "拒绝畸形长度以防止死循环解析。".to_string(),
            });
            break;
        }

        let declared_payload = total_chunk_size - W64_HEADER_BYTES;
        let payload_offset = offset.saturating_add(W64_HEADER_BYTES);
        let available_size = ctx
            .actual_file_size
            .saturating_sub(payload_offset)
            .min(declared_payload);
        let is_truncated = available_size < declared_payload;

        let rem8 = total_chunk_size % 8;
        let pad = if rem8 == 0 { 0 } else { 8 - rem8 };
        let padded_advance = total_chunk_size.saturating_add(pad);

        let record = ChunkRecord {
            index: ctx.chunks.len(),
            id: id.clone(),
            header_offset: offset,
            payload_offset,
            declared_size: declared_payload,
            available_size,
            padded_advance,
            is_truncated,
            is_streaming_unknown_size: false,
        };
        ctx.record_chunk(record)?;

        if is_truncated {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::ChunkPayloadTruncated,
                severity: if ctx.policy.allow_truncated_recovery && guid == W64_GUID_DATA {
                    IssueSeverity::Warning
                } else {
                    IssueSeverity::Error
                },
                offset: payload_offset,
                chunk_id: id.clone(),
                message_zh: format!(
                    "Wave64 块 {id} 声明载荷 {declared_payload} 字节，实际仅剩 {available_size} 字节。"
                ),
                suggestion_zh: "按实际可用字节数估算可读帧数。".to_string(),
            });
        }

        let buf_payload_start = off_usize.saturating_add(W64_HEADER_BYTES as usize);
        let buf_avail = ctx.bytes.len().saturating_sub(buf_payload_start);
        let slice_len = buf_avail.min(usize::try_from(available_size).unwrap_or(usize::MAX));
        let payload_slice = &ctx.bytes[buf_payload_start..buf_payload_start + slice_len];

        if guid == W64_GUID_FMT {
            if ctx.count_chunk("fmt ") > 1 {
                ctx.warn_duplicate("fmt ", offset);
            }
            parse_wav_fmt_chunk(payload_slice, payload_offset, ctx);
        } else if guid == W64_GUID_DATA {
            if ctx.count_chunk("data") > 1 {
                ctx.warn_duplicate("data", offset);
            }
            ctx.data_payload_offset = Some(payload_offset);
            ctx.data_declared_size = Some(declared_payload);
        } else if guid == W64_GUID_FACT && payload_slice.len() >= 8 {
            fact_frames = read_u64_le(payload_slice, 0);
        }

        let next = match offset.checked_add(padded_advance) {
            Some(v) => v,
            None => break,
        };
        if next <= offset {
            break;
        }
        offset = next;
    }

    if let Some(ref mut info) = ctx.stream_info
        && info.total_declared_frames.is_none()
    {
        info.total_declared_frames = fact_frames;
    }

    if ctx.count_chunk("fmt ") == 0 {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::MissingCriticalChunk,
            severity: IssueSeverity::Error,
            offset: 0,
            chunk_id: "fmt ".to_string(),
            message_zh: "Wave64 容器缺少必需的 fmt 块。".to_string(),
            suggestion_zh: "检查文件是否包含合法的 Wave64 格式 GUID。".to_string(),
        });
    }
    if ctx.data_payload_offset.is_none() {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::MissingCriticalChunk,
            severity: IssueSeverity::Error,
            offset: 0,
            chunk_id: "data".to_string(),
            message_zh: "Wave64 容器缺少必需的 data 块。".to_string(),
            suggestion_zh: "文件可能仅含头信息而无音频载荷。".to_string(),
        });
    }

    check_container_size_consistency(declared_total, ctx);
    Ok(())
}

fn parse_aiff(ctx: &mut ParseContext<'_>) -> Result<(), HeaderValidationError> {
    let raw_size = match read_u32_be(ctx.bytes, 4) {
        Some(v) => u64::from(v),
        None => {
            return Err(HeaderValidationError::HeaderTooShort {
                required: 12,
                actual: ctx.bytes.len(),
            });
        }
    };

    let declared_total = raw_size.checked_add(8).unwrap_or(u64::MAX);
    ctx.declared_container_size = Some(declared_total);
    let mut offset: u64 = 12;

    while offset < ctx.actual_file_size {
        let off_usize = match usize::try_from(offset) {
            Ok(v) => v,
            Err(_) => break,
        };
        if off_usize >= ctx.bytes.len() {
            break;
        }
        let remaining = ctx.bytes.len() - off_usize;
        if remaining < 8 {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::ChunkHeaderTruncated,
                severity: IssueSeverity::Error,
                offset,
                chunk_id: "AIFF".to_string(),
                message_zh: format!(
                    "AIFF 块头不足 8 字节（偏移 {offset} 处仅剩 {remaining} 字节）。"
                ),
                suggestion_zh: "停止继续解析后续子块。".to_string(),
            });
            break;
        }

        let id = format_fourcc(&ctx.bytes[off_usize..off_usize + 4]);
        let declared_size = u64::from(read_u32_be(ctx.bytes, off_usize + 4).unwrap_or(0));
        let payload_offset = offset.saturating_add(8);
        let available_size = ctx
            .actual_file_size
            .saturating_sub(payload_offset)
            .min(declared_size);
        let is_truncated = available_size < declared_size;
        let pad = if declared_size % 2 == 1 { 1u64 } else { 0u64 };
        let padded_advance = declared_size.saturating_add(pad);

        let record = ChunkRecord {
            index: ctx.chunks.len(),
            id: id.clone(),
            header_offset: offset,
            payload_offset,
            declared_size,
            available_size,
            padded_advance,
            is_truncated,
            is_streaming_unknown_size: false,
        };
        ctx.record_chunk(record)?;

        if is_truncated {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::ChunkPayloadTruncated,
                severity: if ctx.policy.allow_truncated_recovery && id == "SSND" {
                    IssueSeverity::Warning
                } else {
                    IssueSeverity::Error
                },
                offset: payload_offset,
                chunk_id: id.clone(),
                message_zh: format!(
                    "AIFF 块 {id} 声明长度 {declared_size} 字节，实际仅剩 {available_size} 字节。"
                ),
                suggestion_zh: "基于实际可用 SSND 载荷字节估算可读帧。".to_string(),
            });
        }

        let buf_payload_start = off_usize.saturating_add(8);
        let buf_avail = ctx.bytes.len().saturating_sub(buf_payload_start);
        let slice_len = buf_avail.min(usize::try_from(available_size).unwrap_or(usize::MAX));
        let payload_slice = &ctx.bytes[buf_payload_start..buf_payload_start + slice_len];

        match id.as_str() {
            "COMM" => {
                if ctx.count_chunk("COMM") > 1 {
                    ctx.warn_duplicate("COMM", offset);
                }
                parse_aiff_comm_chunk(payload_slice, payload_offset, ctx);
            }
            "SSND" => {
                if ctx.count_chunk("SSND") > 1 {
                    ctx.warn_duplicate("SSND", offset);
                }
                let ssnd_offset_field = read_u32_be(payload_slice, 0).unwrap_or(0);
                let header_skip = 8u64.saturating_add(u64::from(ssnd_offset_field));
                ctx.data_payload_offset = Some(payload_offset.saturating_add(header_skip));
                ctx.data_declared_size = Some(declared_size.saturating_sub(header_skip));
            }
            _ => {}
        }

        let next = match payload_offset.checked_add(padded_advance) {
            Some(v) => v,
            None => break,
        };
        if next <= offset {
            break;
        }
        offset = next;
    }

    if ctx.count_chunk("COMM") == 0 {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::MissingCriticalChunk,
            severity: IssueSeverity::Error,
            offset: 0,
            chunk_id: "COMM".to_string(),
            message_zh: "AIFF 容器缺少必需的 COMM 参数块。".to_string(),
            suggestion_zh: "检查文件头是否损坏。".to_string(),
        });
    }
    if ctx.data_payload_offset.is_none() {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::MissingCriticalChunk,
            severity: IssueSeverity::Error,
            offset: 0,
            chunk_id: "SSND".to_string(),
            message_zh: "AIFF 容器缺少必需的 SSND 采样数据块。".to_string(),
            suggestion_zh: "文件可能缺少音频载荷。".to_string(),
        });
    }

    check_container_size_consistency(declared_total, ctx);
    Ok(())
}

fn parse_aiff_comm_chunk(payload: &[u8], offset: u64, ctx: &mut ParseContext<'_>) {
    if payload.len() < 18 {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::ChunkPayloadTruncated,
            severity: IssueSeverity::Error,
            offset,
            chunk_id: "COMM".to_string(),
            message_zh: format!(
                "COMM 块长度仅 {} 字节，小于最小规范 18 字节。",
                payload.len()
            ),
            suggestion_zh: "无法读取完整 AIFF 采样率与声道信息。".to_string(),
        });
        return;
    }

    let channels = read_u16_be(payload, 0).unwrap_or(0);
    let total_frames = u64::from(read_u32_be(payload, 2).unwrap_or(0));
    let bits_per_sample = read_u16_be(payload, 6).unwrap_or(0);
    let mut sr_bytes = [0u8; 10];
    sr_bytes.copy_from_slice(&payload[8..18]);
    let sample_rate_hz = decode_ieee80_sample_rate(&sr_bytes).unwrap_or(0);

    let encoding = if ctx.format == AudioContainerFormat::Aifc {
        if payload.len() >= 22 {
            match &payload[18..22] {
                b"NONE" => SampleEncoding::PcmInt,
                b"fl32" | b"fl64" | b"FL32" | b"FL64" => SampleEncoding::IeeeFloat,
                b"alaw" | b"ALAW" => SampleEncoding::ALaw,
                b"ulaw" | b"ULAW" => SampleEncoding::MuLaw,
                _ => SampleEncoding::Compressed,
            }
        } else {
            SampleEncoding::Compressed
        }
    } else {
        SampleEncoding::PcmInt
    };

    let bytes_per_sample = u32::from(bits_per_sample).div_ceil(8);
    let block_align = u32::from(channels).saturating_mul(bytes_per_sample);
    let byte_rate = u64::from(sample_rate_hz).saturating_mul(u64::from(block_align));

    ctx.stream_info = Some(AudioStreamInfo {
        encoding,
        sample_rate_hz,
        channels,
        bits_per_sample,
        block_align,
        byte_rate,
        ogg_codec: None,
        total_declared_frames: Some(total_frames),
    });
}

fn parse_flac(ctx: &mut ParseContext<'_>) -> Result<(), HeaderValidationError> {
    let mut offset: u64 = 4;
    let mut seen_streaminfo = false;
    let mut reached_last = false;

    while offset < ctx.actual_file_size && !reached_last {
        let off_usize = match usize::try_from(offset) {
            Ok(v) => v,
            Err(_) => break,
        };
        if off_usize >= ctx.bytes.len() {
            break;
        }
        let remaining = ctx.bytes.len() - off_usize;
        if remaining < 4 {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::FlacMetadataTruncated,
                severity: IssueSeverity::Error,
                offset,
                chunk_id: "META".to_string(),
                message_zh: "FLAC 元数据块头部不足 4 字节。".to_string(),
                suggestion_zh: "检查文件是否在元数据段中途截断。".to_string(),
            });
            break;
        }

        let header_byte = ctx.bytes[off_usize];
        let is_last = (header_byte & 0x80) != 0;
        let block_type = header_byte & 0x7f;
        let declared_size = (u64::from(ctx.bytes[off_usize + 1]) << 16)
            | (u64::from(ctx.bytes[off_usize + 2]) << 8)
            | u64::from(ctx.bytes[off_usize + 3]);

        let payload_offset = offset.saturating_add(4);
        let available_size = ctx
            .actual_file_size
            .saturating_sub(payload_offset)
            .min(declared_size);
        let is_truncated = available_size < declared_size;
        let id = format!("META_{block_type}");

        ctx.record_chunk(ChunkRecord {
            index: ctx.chunks.len(),
            id: id.clone(),
            header_offset: offset,
            payload_offset,
            declared_size,
            available_size,
            padded_advance: declared_size,
            is_truncated,
            is_streaming_unknown_size: false,
        })?;

        if is_truncated {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::FlacMetadataTruncated,
                severity: IssueSeverity::Error,
                offset: payload_offset,
                chunk_id: id,
                message_zh: format!(
                    "FLAC 元数据块类型 {block_type} 声明长度 {declared_size} 字节，实际仅剩 {available_size} 字节。"
                ),
                suggestion_zh: "若 STREAMINFO 已完整读取，可尝试扫描后续音频帧同步字。".to_string(),
            });
            break;
        }

        if block_type == 0 {
            if seen_streaminfo {
                ctx.warn_duplicate("META_0", offset);
            }
            seen_streaminfo = true;
            let buf_start = off_usize + 4;
            let buf_avail = ctx.bytes.len().saturating_sub(buf_start);
            if buf_avail >= FLAC_STREAMINFO_BYTES && declared_size >= FLAC_STREAMINFO_BYTES as u64 {
                let si = &ctx.bytes[buf_start..buf_start + FLAC_STREAMINFO_BYTES];
                let packed = u64::from_be_bytes([
                    si[10], si[11], si[12], si[13], si[14], si[15], si[16], si[17],
                ]);
                let sample_rate_hz = ((packed >> 44) & 0x0f_ffff) as u32;
                let channels = (((packed >> 41) & 0x07) + 1) as u16;
                let bits_per_sample = (((packed >> 36) & 0x1f) + 1) as u16;
                let total_samples = packed & 0x0f_ffff_ffff;
                let bytes_per_sample = u32::from(bits_per_sample).div_ceil(8);
                let block_align = u32::from(channels).saturating_mul(bytes_per_sample);
                let byte_rate = u64::from(sample_rate_hz).saturating_mul(u64::from(block_align));
                ctx.stream_info = Some(AudioStreamInfo {
                    encoding: SampleEncoding::Compressed,
                    sample_rate_hz,
                    channels,
                    bits_per_sample,
                    block_align,
                    byte_rate,
                    ogg_codec: None,
                    total_declared_frames: if total_samples > 0 {
                        Some(total_samples)
                    } else {
                        None
                    },
                });
            }
        }

        reached_last = is_last;
        offset = payload_offset.saturating_add(declared_size);
    }

    if !seen_streaminfo {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::FlacStreamInfoMissing,
            severity: IssueSeverity::Error,
            offset: 4,
            chunk_id: "META_0".to_string(),
            message_zh: "FLAC 文件缺少必需的 STREAMINFO 元数据块。".to_string(),
            suggestion_zh: "无法获知采样率、声道数与总采样帧数。".to_string(),
        });
    }

    if reached_last {
        ctx.data_payload_offset = Some(offset);
        ctx.data_declared_size = None;
        ctx.data_streaming_unknown = true;
    }

    Ok(())
}

fn parse_ogg(ctx: &mut ParseContext<'_>) -> Result<(), HeaderValidationError> {
    let mut offset: u64 = 0;
    let mut last_granule: Option<u64> = None;
    let mut page_count = 0usize;

    while offset < ctx.actual_file_size {
        let off_usize = match usize::try_from(offset) {
            Ok(v) => v,
            Err(_) => break,
        };
        if off_usize >= ctx.bytes.len() {
            break;
        }
        let remaining = ctx.bytes.len() - off_usize;
        if remaining < OGG_BASE_HEADER_BYTES {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::ChunkHeaderTruncated,
                severity: IssueSeverity::Warning,
                offset,
                chunk_id: "OggS".to_string(),
                message_zh: format!(
                    "OGG 分页头不足 27 字节（偏移 {offset} 处仅剩 {remaining} 字节）。"
                ),
                suggestion_zh: "仅保留此前完整校验通过的 OGG 分页。".to_string(),
            });
            break;
        }
        if &ctx.bytes[off_usize..off_usize + 4] != b"OggS" {
            break;
        }

        let version = ctx.bytes[off_usize + 4];
        if version != 0 {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::OggVersionUnsupported,
                severity: IssueSeverity::Error,
                offset: offset + 4,
                chunk_id: "OggS".to_string(),
                message_zh: format!("不支持的 OGG 分页版本号：{version}（仅支持版本 0）。"),
                suggestion_zh: "确认文件是否损坏或属于非标准封装。".to_string(),
            });
            break;
        }

        let granule = read_u64_le(ctx.bytes, off_usize + 6).unwrap_or(0);
        if granule != u64::MAX {
            last_granule = Some(granule);
        }
        let seg_count = usize::from(ctx.bytes[off_usize + 26]);
        let seg_table_start = off_usize + OGG_BASE_HEADER_BYTES;
        if ctx.bytes.len().saturating_sub(seg_table_start) < seg_count {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::OggSegmentTruncated,
                severity: IssueSeverity::Error,
                offset: offset + OGG_BASE_HEADER_BYTES as u64,
                chunk_id: "OggS".to_string(),
                message_zh: "OGG 分段长度表被截断，无法计算页载荷长度。".to_string(),
                suggestion_zh: "截断当前页并按上一完整页估算有效时长。".to_string(),
            });
            break;
        }

        let mut payload_len: u64 = 0;
        for b in &ctx.bytes[seg_table_start..seg_table_start + seg_count] {
            payload_len = payload_len.saturating_add(u64::from(*b));
        }

        let payload_offset = offset
            .saturating_add(OGG_BASE_HEADER_BYTES as u64)
            .saturating_add(seg_count as u64);
        let available_size = ctx
            .actual_file_size
            .saturating_sub(payload_offset)
            .min(payload_len);
        let is_truncated = available_size < payload_len;

        ctx.record_chunk(ChunkRecord {
            index: ctx.chunks.len(),
            id: "OggS".to_string(),
            header_offset: offset,
            payload_offset,
            declared_size: payload_len,
            available_size,
            padded_advance: payload_len,
            is_truncated,
            is_streaming_unknown_size: false,
        })?;

        if page_count == 0 {
            let buf_start = seg_table_start + seg_count;
            let buf_avail = ctx.bytes.len().saturating_sub(buf_start);
            let slice_len = buf_avail.min(usize::try_from(available_size).unwrap_or(usize::MAX));
            let first_payload = &ctx.bytes[buf_start..buf_start + slice_len];
            let detected_codec = detect_ogg_codec(first_payload);
            ctx.data_payload_offset = Some(0);
            ctx.data_streaming_unknown = true;
            if let Some(info) = parse_ogg_bos_stream_info(first_payload, detected_codec) {
                ctx.stream_info = Some(info);
            }
        }

        if is_truncated {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::OggSegmentTruncated,
                severity: IssueSeverity::Warning,
                offset: payload_offset,
                chunk_id: "OggS".to_string(),
                message_zh: format!(
                    "OGG 第 {page_count} 页声明载荷 {payload_len} 字节，实际仅剩 {available_size} 字节。"
                ),
                suggestion_zh: "仅解码此前完整分页以保证无爆音回放。".to_string(),
            });
            break;
        }

        page_count += 1;
        offset = payload_offset.saturating_add(payload_len);
    }

    if let Some(ref mut info) = ctx.stream_info
        && info.total_declared_frames.is_none()
    {
        info.total_declared_frames = last_granule;
    }

    Ok(())
}

fn parse_caf(ctx: &mut ParseContext<'_>) -> Result<(), HeaderValidationError> {
    if ctx.bytes.len() < CAF_FILE_HEADER_BYTES as usize {
        return Err(HeaderValidationError::HeaderTooShort {
            required: CAF_FILE_HEADER_BYTES as usize,
            actual: ctx.bytes.len(),
        });
    }

    let version = read_u16_be(ctx.bytes, 4).unwrap_or(0);
    if version != 1 {
        return Err(HeaderValidationError::MalformedContainer {
            format: AudioContainerFormat::Caf,
            offset: 4,
            reason_zh: format!("不支持的 CAF 文件版本号：{version}（规范要求为 1）。"),
        });
    }

    let mut offset = CAF_FILE_HEADER_BYTES;
    while offset < ctx.actual_file_size {
        let off_usize = match usize::try_from(offset) {
            Ok(v) => v,
            Err(_) => break,
        };
        if off_usize >= ctx.bytes.len() {
            break;
        }
        let remaining = ctx.bytes.len() - off_usize;
        if remaining < CAF_CHUNK_HEADER_BYTES as usize {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::ChunkHeaderTruncated,
                severity: IssueSeverity::Error,
                offset,
                chunk_id: "CAF?".to_string(),
                message_zh: format!(
                    "CAF 块头不足 12 字节（偏移 {offset} 处仅剩 {remaining} 字节）。"
                ),
                suggestion_zh: "停止继续扫描后续 CAF 块。".to_string(),
            });
            break;
        }

        let id = format_fourcc(&ctx.bytes[off_usize..off_usize + 4]);
        let signed_size = read_i64_be(ctx.bytes, off_usize + 4).unwrap_or(0);
        let payload_offset = offset.saturating_add(CAF_CHUNK_HEADER_BYTES);

        let is_streaming_unknown = signed_size == -1 && id == "data";
        if signed_size < 0 && !is_streaming_unknown {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::ChunkSizeInvalid,
                severity: IssueSeverity::Error,
                offset: offset + 4,
                chunk_id: id,
                message_zh: format!("CAF 块长度字段为非法负数：{signed_size}。"),
                suggestion_zh: "仅 data 块允许使用 -1 表示流式未知长度。".to_string(),
            });
            break;
        }

        let declared_size = if is_streaming_unknown {
            ctx.actual_file_size.saturating_sub(payload_offset)
        } else {
            signed_size as u64
        };
        let available_size = ctx
            .actual_file_size
            .saturating_sub(payload_offset)
            .min(declared_size);
        let is_truncated = !is_streaming_unknown && available_size < declared_size;

        ctx.record_chunk(ChunkRecord {
            index: ctx.chunks.len(),
            id: id.clone(),
            header_offset: offset,
            payload_offset,
            declared_size,
            available_size,
            padded_advance: declared_size,
            is_truncated,
            is_streaming_unknown_size: is_streaming_unknown,
        })?;

        if is_streaming_unknown {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::CaffNegativeSizeStreaming,
                severity: IssueSeverity::Info,
                offset,
                chunk_id: "data".to_string(),
                message_zh: "CAF data 块长度声明为 -1（流式录制/未知长度模式）。".to_string(),
                suggestion_zh: "按实际文件剩余字节估算可用音频帧。".to_string(),
            });
        } else if is_truncated {
            ctx.issues.push(ValidationIssue {
                code: IssueCode::ChunkPayloadTruncated,
                severity: if ctx.policy.allow_truncated_recovery && id == "data" {
                    IssueSeverity::Warning
                } else {
                    IssueSeverity::Error
                },
                offset: payload_offset,
                chunk_id: id.clone(),
                message_zh: format!(
                    "CAF 块 {id} 声明长度 {declared_size} 字节，实际仅剩 {available_size} 字节。"
                ),
                suggestion_zh: "按实际可用载荷长度恢复可读音频帧。".to_string(),
            });
        }

        let buf_start = off_usize.saturating_add(CAF_CHUNK_HEADER_BYTES as usize);
        let buf_avail = ctx.bytes.len().saturating_sub(buf_start);
        let slice_len = buf_avail.min(usize::try_from(available_size).unwrap_or(usize::MAX));
        let payload_slice = &ctx.bytes[buf_start..buf_start + slice_len];

        match id.as_str() {
            "desc" => {
                if ctx.count_chunk("desc") > 1 {
                    ctx.warn_duplicate("desc", offset);
                }
                parse_caf_desc_chunk(payload_slice, payload_offset, ctx);
            }
            "data" => {
                if ctx.count_chunk("data") > 1 {
                    ctx.warn_duplicate("data", offset);
                }
                ctx.data_payload_offset = Some(payload_offset.saturating_add(4));
                if is_streaming_unknown {
                    ctx.data_declared_size = None;
                    ctx.data_streaming_unknown = true;
                } else {
                    ctx.data_declared_size = Some(declared_size.saturating_sub(4));
                }
            }
            _ => {}
        }

        if is_streaming_unknown {
            break;
        }
        let next = match payload_offset.checked_add(declared_size) {
            Some(v) => v,
            None => break,
        };
        if next <= offset {
            break;
        }
        offset = next;
    }

    if ctx.count_chunk("desc") == 0 {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::MissingCriticalChunk,
            severity: IssueSeverity::Error,
            offset: 0,
            chunk_id: "desc".to_string(),
            message_zh: "CAF 容器缺少必需的 desc 音频描述块。".to_string(),
            suggestion_zh: "无法获知 CAF 流的采样率与帧步长。".to_string(),
        });
    }
    if ctx.data_payload_offset.is_none() {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::MissingCriticalChunk,
            severity: IssueSeverity::Error,
            offset: 0,
            chunk_id: "data".to_string(),
            message_zh: "CAF 容器缺少必需的 data 音频数据块。".to_string(),
            suggestion_zh: "文件可能仅含头描述而无音频数据。".to_string(),
        });
    }

    Ok(())
}

fn parse_caf_desc_chunk(payload: &[u8], offset: u64, ctx: &mut ParseContext<'_>) {
    if payload.len() < 32 {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::ChunkPayloadTruncated,
            severity: IssueSeverity::Error,
            offset,
            chunk_id: "desc".to_string(),
            message_zh: format!(
                "CAF desc 块长度仅 {} 字节，小于规范 32 字节。",
                payload.len()
            ),
            suggestion_zh: "重新写入完整的 Core Audio 描述结构。".to_string(),
        });
        return;
    }

    let sample_rate_bits = read_u64_be(payload, 0).unwrap_or(0);
    let sample_rate_f64 = f64::from_bits(sample_rate_bits);
    let sample_rate_hz = if sample_rate_f64.is_finite()
        && sample_rate_f64 > 0.0
        && sample_rate_f64 <= f64::from(u32::MAX)
    {
        sample_rate_f64.round() as u32
    } else {
        0
    };

    let format_id = &payload[8..12];
    let format_flags = read_u32_be(payload, 12).unwrap_or(0);
    let bytes_per_packet = read_u32_be(payload, 16).unwrap_or(0);
    let frames_per_packet = read_u32_be(payload, 20).unwrap_or(0);
    let channels_per_frame = read_u32_be(payload, 24).unwrap_or(0);
    let bits_per_channel = read_u32_be(payload, 28).unwrap_or(0);

    let encoding = match format_id {
        b"lpcm" if (format_flags & 0x01) != 0 => SampleEncoding::IeeeFloat,
        b"lpcm" => SampleEncoding::PcmInt,
        b"alaw" => SampleEncoding::ALaw,
        b"ulaw" => SampleEncoding::MuLaw,
        _ => SampleEncoding::Compressed,
    };

    let channels = channels_per_frame.min(u32::from(u16::MAX)) as u16;
    let bits_per_sample = bits_per_channel.min(u32::from(u16::MAX)) as u16;
    let block_align = if frames_per_packet == 1 {
        bytes_per_packet
    } else {
        0
    };
    let byte_rate = u64::from(sample_rate_hz).saturating_mul(u64::from(block_align));

    ctx.stream_info = Some(AudioStreamInfo {
        encoding,
        sample_rate_hz,
        channels,
        bits_per_sample,
        block_align,
        byte_rate,
        ogg_codec: None,
        total_declared_frames: None,
    });
}

fn check_container_size_consistency(declared_total: u64, ctx: &mut ParseContext<'_>) {
    if declared_total > ctx.actual_file_size {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::ContainerSizeMismatch,
            severity: if ctx.policy.allow_truncated_recovery {
                IssueSeverity::Warning
            } else {
                IssueSeverity::Error
            },
            offset: 4,
            chunk_id: "ROOT".to_string(),
            message_zh: format!(
                "容器声明总长 {declared_total} 字节大于实际文件长度 {} 字节，文件疑似被截断。",
                ctx.actual_file_size
            ),
            suggestion_zh: "按实际可读字节数执行音频帧截断恢复估算。".to_string(),
        });
    } else if declared_total < ctx.actual_file_size {
        ctx.issues.push(ValidationIssue {
            code: IssueCode::TrailingBytesDetected,
            severity: if ctx.policy.allow_trailing_bytes {
                IssueSeverity::Info
            } else {
                IssueSeverity::Warning
            },
            offset: declared_total,
            chunk_id: "TAIL".to_string(),
            message_zh: format!(
                "容器声明总长 {declared_total} 字节小于实际文件长度 {} 字节，末尾存在 {} 字节附加数据。",
                ctx.actual_file_size,
                ctx.actual_file_size - declared_total
            ),
            suggestion_zh: "核查末尾是否包含厂商私有元数据或未裁剪垃圾字节。".to_string(),
        });
    }
}

fn validate_stream_info(
    info: &AudioStreamInfo,
    policy: &ValidationPolicy,
    issues: &mut Vec<ValidationIssue>,
) {
    if info.sample_rate_hz == 0 || info.sample_rate_hz > policy.max_reasonable_sample_rate {
        issues.push(ValidationIssue {
            code: IssueCode::InvalidAudioParameter,
            severity: IssueSeverity::Error,
            offset: 0,
            chunk_id: "FMT".to_string(),
            message_zh: format!(
                "采样率 {} Hz 超出合理范围（1..={} Hz）。",
                info.sample_rate_hz, policy.max_reasonable_sample_rate
            ),
            suggestion_zh: "检查文件头字节序或格式块偏移是否错位。".to_string(),
        });
    }
    if info.channels == 0 || info.channels > policy.max_reasonable_channels {
        issues.push(ValidationIssue {
            code: IssueCode::InvalidAudioParameter,
            severity: IssueSeverity::Error,
            offset: 0,
            chunk_id: "FMT".to_string(),
            message_zh: format!(
                "声道数 {} 超出合理范围（1..={}）。",
                info.channels, policy.max_reasonable_channels
            ),
            suggestion_zh: "核查格式块声道字段是否损坏。".to_string(),
        });
    }
    if matches!(
        info.encoding,
        SampleEncoding::PcmInt | SampleEncoding::IeeeFloat
    ) && info.bits_per_sample == 0
    {
        issues.push(ValidationIssue {
            code: IssueCode::InvalidAudioParameter,
            severity: IssueSeverity::Error,
            offset: 0,
            chunk_id: "FMT".to_string(),
            message_zh: "未压缩 PCM/浮点格式位深为 0，无法计算每帧字节数。".to_string(),
            suggestion_zh: "修复格式块中的位深字段。".to_string(),
        });
    }
}

fn assess_overflow_risk(ctx: &ParseContext<'_>) -> OverflowRiskAssessment {
    assess_4gb_overflow_risk(
        ctx.format,
        ctx.declared_container_size,
        ctx.actual_file_size,
        ctx.max_chunk_end_offset,
        ctx.ds64.as_ref(),
    )
}

fn push_overflow_issue_if_needed(
    overflow: &OverflowRiskAssessment,
    issues: &mut Vec<ValidationIssue>,
) {
    if !overflow.has_overflow_risk {
        return;
    }
    let code = if overflow.kind == OverflowRiskKind::Ds64HeaderInconsistent {
        IssueCode::Ds64Mismatch
    } else {
        IssueCode::ContainerSizeOverflowU32
    };
    issues.push(ValidationIssue {
        code,
        severity: IssueSeverity::Error,
        offset: 4,
        chunk_id: "SIZE".to_string(),
        message_zh: overflow.detail_zh.clone(),
        suggestion_zh: format!(
            "建议切换或无损重封装为 {}。",
            overflow.recommended_format.display_name_zh()
        ),
    });
}

fn estimate_truncation(ctx: &ParseContext<'_>) -> TruncationEstimate {
    let available_audio_bytes = match ctx.data_payload_offset {
        Some(offset) => ctx.actual_file_size.saturating_sub(offset),
        None => 0,
    };

    let (sample_rate_hz, channels, bits_per_sample, block_align) = match ctx.stream_info {
        Some(ref info) => (
            info.sample_rate_hz,
            info.channels,
            info.bits_per_sample,
            if info.block_align > 0 {
                Some(info.block_align)
            } else {
                None
            },
        ),
        None => (0, 0, 0, None),
    };

    let declared_audio_bytes = if ctx.data_streaming_unknown {
        None
    } else {
        ctx.data_declared_size
    };

    let mut estimate =
        if ctx.format == AudioContainerFormat::Flac || ctx.format == AudioContainerFormat::Ogg {
            let total_frames = ctx
                .stream_info
                .as_ref()
                .and_then(|i| i.total_declared_frames);
            let duration_ms = total_frames.and_then(|f| frames_to_duration_ms(f, sample_rate_hz));
            TruncationEstimate {
                verdict: if ctx.issues.iter().any(|i| {
                    matches!(
                        i.code,
                        IssueCode::FlacMetadataTruncated | IssueCode::OggSegmentTruncated
                    )
                }) {
                    TruncationRecoveryVerdict::RecoverableTruncated
                } else {
                    TruncationRecoveryVerdict::StreamingLengthUnknown
                },
                is_truncated: ctx.issues.iter().any(|i| {
                    matches!(
                        i.code,
                        IssueCode::FlacMetadataTruncated | IssueCode::OggSegmentTruncated
                    )
                }),
                data_payload_offset: ctx.data_payload_offset,
                declared_audio_bytes: None,
                available_audio_bytes,
                bytes_per_frame: None,
                declared_frames: total_frames,
                readable_frames: None,
                missing_frames: None,
                trailing_partial_frame_bytes: 0,
                completion_bps: None,
                readable_duration_ms: None,
                declared_duration_ms: duration_ms,
            }
        } else {
            estimate_readable_frames(
                declared_audio_bytes,
                available_audio_bytes,
                sample_rate_hz,
                channels,
                bits_per_sample,
                block_align,
            )
        };
    estimate.data_payload_offset = ctx.data_payload_offset;
    estimate
}

fn push_truncation_issue_if_needed(
    truncation: &TruncationEstimate,
    issues: &mut Vec<ValidationIssue>,
) {
    match truncation.verdict {
        TruncationRecoveryVerdict::RecoverableTruncated => {
            if let Some(frames) = truncation.readable_frames {
                issues.push(ValidationIssue {
                    code: IssueCode::TruncatedRecoverable,
                    severity: IssueSeverity::Warning,
                    offset: truncation.data_payload_offset.unwrap_or(0),
                    chunk_id: "DATA".to_string(),
                    message_zh: format!(
                        "音频载荷已截断，可按完整帧边界恢复 {frames} 帧（尾部残余 {} 字节已丢弃）。",
                        truncation.trailing_partial_frame_bytes
                    ),
                    suggestion_zh: "建议使用恢复模式导入并在保存时重写完整容器头部。".to_string(),
                });
            }
        }
        TruncationRecoveryVerdict::PartialFrameOnly => {
            issues.push(ValidationIssue {
                code: IssueCode::TruncatedPartialFrame,
                severity: IssueSeverity::Error,
                offset: truncation.data_payload_offset.unwrap_or(0),
                chunk_id: "DATA".to_string(),
                message_zh: format!(
                    "音频载荷仅剩 {} 字节残片，不足以构成 1 个完整音频帧。",
                    truncation.trailing_partial_frame_bytes
                ),
                suggestion_zh: "建议重新获取源文件，无法恢复有效波形。".to_string(),
            });
        }
        TruncationRecoveryVerdict::NoReadableFrames => {
            issues.push(ValidationIssue {
                code: IssueCode::TruncatedNoReadableFrame,
                severity: IssueSeverity::Error,
                offset: truncation.data_payload_offset.unwrap_or(0),
                chunk_id: "DATA".to_string(),
                message_zh: "音频载荷已被完全截断，无任何可读音频帧。".to_string(),
                suggestion_zh: "检查磁盘空间或传输链路后重新导出。".to_string(),
            });
        }
        _ => {}
    }
}

fn detect_ogg_codec(payload: &[u8]) -> OggCodecKind {
    if payload.len() >= 8 && &payload[0..8] == b"OpusHead" {
        OggCodecKind::Opus
    } else if payload.len() >= 7 && &payload[0..7] == b"\x01vorbis" {
        OggCodecKind::Vorbis
    } else if payload.len() >= 5 && &payload[0..5] == b"\x7fFLAC" {
        OggCodecKind::Flac
    } else if payload.len() >= 8 && &payload[0..8] == b"Speex   " {
        OggCodecKind::Speex
    } else {
        OggCodecKind::Unknown
    }
}

fn parse_ogg_bos_stream_info(payload: &[u8], codec: OggCodecKind) -> Option<AudioStreamInfo> {
    match codec {
        OggCodecKind::Opus if payload.len() >= 19 => Some(AudioStreamInfo {
            encoding: SampleEncoding::Compressed,
            sample_rate_hz: read_u32_le(payload, 12).unwrap_or(48_000).max(48_000),
            channels: u16::from(payload[9]),
            bits_per_sample: 0,
            block_align: 0,
            byte_rate: 0,
            ogg_codec: Some(OggCodecKind::Opus),
            total_declared_frames: None,
        }),
        OggCodecKind::Vorbis if payload.len() >= 16 => Some(AudioStreamInfo {
            encoding: SampleEncoding::Compressed,
            sample_rate_hz: read_u32_le(payload, 12).unwrap_or(0),
            channels: u16::from(payload[11]),
            bits_per_sample: 0,
            block_align: 0,
            byte_rate: 0,
            ogg_codec: Some(OggCodecKind::Vorbis),
            total_declared_frames: None,
        }),
        OggCodecKind::Speex if payload.len() >= 52 => Some(AudioStreamInfo {
            encoding: SampleEncoding::Compressed,
            sample_rate_hz: read_u32_le(payload, 36).unwrap_or(0),
            channels: read_u32_le(payload, 48)
                .unwrap_or(0)
                .min(u32::from(u16::MAX)) as u16,
            bits_per_sample: 0,
            block_align: 0,
            byte_rate: 0,
            ogg_codec: Some(OggCodecKind::Speex),
            total_declared_frames: None,
        }),
        _ => None,
    }
}

fn w64_guid_label(guid: &[u8]) -> String {
    if guid == W64_GUID_FMT {
        "fmt ".to_string()
    } else if guid == W64_GUID_DATA {
        "data".to_string()
    } else if guid == W64_GUID_FACT {
        "fact".to_string()
    } else {
        bytes_to_hex(&guid[0..guid.len().min(4)])
    }
}

fn frames_to_duration_ms(frames: u64, sample_rate_hz: u32) -> Option<u64> {
    if sample_rate_hz == 0 {
        return None;
    }
    let ms = u128::from(frames).saturating_mul(1_000) / u128::from(sample_rate_hz);
    u64::try_from(ms).ok()
}

fn format_fourcc(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(4);
    for b in bytes.iter().take(4) {
        if b.is_ascii_graphic() || *b == b' ' {
            out.push(*b as char);
        } else {
            out.push('?');
        }
    }
    out
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u16_be(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Option<u64> {
    let slice = bytes.get(offset..offset.checked_add(8)?)?;
    Some(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_u64_be(bytes: &[u8], offset: usize) -> Option<u64> {
    let slice = bytes.get(offset..offset.checked_add(8)?)?;
    Some(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_i64_be(bytes: &[u8], offset: usize) -> Option<i64> {
    let slice = bytes.get(offset..offset.checked_add(8)?)?;
    Some(i64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

#[cfg(test)]
mod tests;
