use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_TRACK_COUNT: usize = 512;
const MAX_CLIPS_PER_TRACK: usize = 4096;
const MAX_ASSETS: usize = 8192;
const MAX_NAME_BYTES: usize = 256;
const OMF_MAX_TRACK_NAME_CHARS: usize = 31;
const AAF_MAX_TRACK_NAME_CHARS: usize = 128;
const OMF_MAX_CLIP_NAME_CHARS: usize = 31;
const AAF_MAX_CLIP_NAME_CHARS: usize = 128;
const OMF_MAX_EMBEDDED_BYTES: u64 = 2_000_000_000;
const MIN_GAIN_DB_MILLI: i32 = -144_000;
const MAX_GAIN_DB_MILLI: i32 = 24_000;
const MIN_PAN_PERMILLE: i32 = -1000;
const MAX_PAN_PERMILLE: i32 = 1000;
const MAX_KEYFRAMES_PER_CLIP: usize = 1024;
const OMF_MAX_CLIP_ID_CHARS: usize = 32;
const AAF_MAX_CLIP_ID_CHARS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExchangeFormat {
    Aaf,
    Omf2,
}

impl ExchangeFormat {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Aaf => "AAF",
            Self::Omf2 => "OMF2",
        }
    }

    pub fn max_track_name_chars(self) -> usize {
        match self {
            Self::Aaf => AAF_MAX_TRACK_NAME_CHARS,
            Self::Omf2 => OMF_MAX_TRACK_NAME_CHARS,
        }
    }

    pub fn max_clip_name_chars(self) -> usize {
        match self {
            Self::Aaf => AAF_MAX_CLIP_NAME_CHARS,
            Self::Omf2 => OMF_MAX_CLIP_NAME_CHARS,
        }
    }

    pub fn max_clip_id_chars(self) -> usize {
        match self {
            Self::Aaf => AAF_MAX_CLIP_ID_CHARS,
            Self::Omf2 => OMF_MAX_CLIP_ID_CHARS,
        }
    }

    pub fn requires_ascii_names(self) -> bool {
        matches!(self, Self::Omf2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaEmbedMode {
    Embedded,
    LinkedExternal,
    FolderReference,
}

impl MediaEmbedMode {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Embedded => "embedded",
            Self::LinkedExternal => "linked_external",
            Self::FolderReference => "folder_reference",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleRateHz {
    Rate44100,
    Rate48000,
    Rate96000,
    Rate192000,
}

impl SampleRateHz {
    pub fn as_u32(self) -> u32 {
        match self {
            Self::Rate44100 => 44_100,
            Self::Rate48000 => 48_000,
            Self::Rate96000 => 96_000,
            Self::Rate192000 => 192_000,
        }
    }

    pub fn supports_omf2(self) -> bool {
        matches!(self, Self::Rate44100 | Self::Rate48000)
    }

    pub fn samples_for_millis(self, millis: u64) -> Result<u64, ExchangeMappingError> {
        u64::from(self.as_u32())
            .checked_mul(millis)
            .map(|v| v / 1000)
            .ok_or(ExchangeMappingError::ArithmeticOverflow {
                context: "采样点数换算溢出",
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BitDepth {
    Pcm16,
    Pcm24,
    Float32,
}

impl BitDepth {
    pub fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
            Self::Float32 => 4,
        }
    }

    pub fn bits_per_sample(self) -> u16 {
        match self {
            Self::Pcm16 => 16,
            Self::Pcm24 => 24,
            Self::Float32 => 32,
        }
    }

    pub fn supports_omf2(self) -> bool {
        matches!(self, Self::Pcm16 | Self::Pcm24)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrameRateCode {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
    Fps50,
    Fps5994,
    Fps60,
}

impl FrameRateCode {
    pub fn nominal_fps(self) -> u64 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994 | Self::Fps60 => 60,
        }
    }

    pub fn rational_num_den(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Drop | Self::Fps2997NonDrop => (30_000, 1001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994 => (60_000, 1001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackRole {
    Dialogue,
    Adr,
    Foley,
    Sfx,
    Ambience,
    Music,
    Guide,
    MixBus,
}

impl TrackRole {
    pub fn default_prefix(self) -> &'static str {
        match self {
            Self::Dialogue => "DX",
            Self::Adr => "ADR",
            Self::Foley => "FLY",
            Self::Sfx => "SFX",
            Self::Ambience => "AMB",
            Self::Music => "MX",
            Self::Guide => "GUIDE",
            Self::MixBus => "BUS",
        }
    }

    pub fn as_zh_label(self) -> &'static str {
        match self {
            Self::Dialogue => "对白",
            Self::Adr => "配音",
            Self::Foley => "拟音",
            Self::Sfx => "音效",
            Self::Ambience => "环境",
            Self::Music => "配乐",
            Self::Guide => "参考轨",
            Self::MixBus => "母线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
        }
    }

    pub fn channel_labels(self) -> &'static [&'static str] {
        match self {
            Self::Mono => &["M"],
            Self::Stereo => &["L", "R"],
            Self::Lcr => &["L", "C", "R"],
            Self::Quad => &["L", "R", "Ls", "Rs"],
            Self::Surround51 => &["L", "R", "C", "LFE", "Ls", "Rs"],
            Self::Surround71 => &["L", "R", "C", "LFE", "Ls", "Rs", "Lrs", "Rrs"],
        }
    }

    pub fn requires_mono_split(self, format: ExchangeFormat) -> bool {
        matches!(format, ExchangeFormat::Omf2) && self.channel_count() > 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeCurveKind {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
}

impl FadeCurveKind {
    pub fn map_for_format(self, format: ExchangeFormat) -> (Self, bool) {
        match (format, self) {
            (ExchangeFormat::Omf2, Self::SCurve | Self::Exponential) => (Self::Linear, true),
            (_, curve) => (curve, false),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipHandlePolicy {
    FixedSamples(u64),
    WholeFile,
    TruncatedToSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExchangeDiagnosticCode {
    MultichannelSplitToMono,
    Float32ConvertedToPcm24,
    FadeCurveApproximated,
    TrackNameTruncated,
    ClipNameTruncated,
    ClipIdNormalized,
    HandlesClampedToSource,
    PanAutomationDropped,
    DropFrameTimecodeAdjusted,
    SampleRateResampledForOmf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExchangeDiagnostic {
    pub code: ExchangeDiagnosticCode,
    pub subject_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceMediaAsset {
    pub id: String,
    pub name: String,
    pub locator: String,
    pub sample_rate: SampleRateHz,
    pub bit_depth: BitDepth,
    pub channel_count: u16,
    pub total_samples: u64,
    pub checksum_tag: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipFadeSpec {
    pub length_samples: u64,
    pub curve: FadeCurveKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MappedFadeSpec {
    pub length_samples: u64,
    pub curve: FadeCurveKind,
    pub approximated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipGainKeyframe {
    pub offset_samples: u64,
    pub gain_db_milli: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipPanKeyframe {
    pub offset_samples: u64,
    pub pan_permille: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceClipSpec {
    pub id: String,
    pub name: String,
    pub asset_id: String,
    pub timeline_start_samples: u64,
    pub source_offset_samples: u64,
    pub length_samples: u64,
    pub head_handle_samples: u64,
    pub tail_handle_samples: u64,
    pub clip_gain_db_milli: i32,
    pub fade_in: Option<ClipFadeSpec>,
    pub fade_out: Option<ClipFadeSpec>,
    pub muted: bool,
    pub locked: bool,
    pub gain_keyframes: Vec<ClipGainKeyframe>,
    pub pan_keyframes: Vec<ClipPanKeyframe>,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceTrackSpec {
    pub id: String,
    pub name: String,
    pub role: TrackRole,
    pub channel_layout: ChannelLayout,
    pub volume_db_milli: i32,
    pub pan_permille: i32,
    pub muted: bool,
    pub soloed: bool,
    pub clips: Vec<SourceClipSpec>,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExchangeProjectSpec {
    pub project_name: String,
    pub frame_rate: FrameRateCode,
    pub sample_rate: SampleRateHz,
    pub start_timecode_frames: u64,
    pub target_format: ExchangeFormat,
    pub media_embed_mode: MediaEmbedMode,
    pub target_bit_depth: BitDepth,
    pub handle_policy: ClipHandlePolicy,
    pub drop_muted_clips: bool,
    pub preserve_clip_gain: bool,
    pub preserve_fades: bool,
    pub tracks: Vec<SourceTrackSpec>,
    pub assets: BTreeMap<String, SourceMediaAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedMediaRef {
    pub asset_id: String,
    pub target_name: String,
    pub locator: String,
    pub embed_mode: MediaEmbedMode,
    pub target_sample_rate: SampleRateHz,
    pub target_bit_depth: BitDepth,
    pub estimated_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedClipSpec {
    pub source_clip_id: String,
    pub target_clip_id: String,
    pub target_name: String,
    pub asset_id: String,
    pub channel_index: u16,
    pub timeline_start_samples: u64,
    pub length_samples: u64,
    pub source_offset_samples: u64,
    pub applied_head_handle_samples: u64,
    pub applied_tail_handle_samples: u64,
    pub clip_gain_db_milli: i32,
    pub fade_in: Option<MappedFadeSpec>,
    pub fade_out: Option<MappedFadeSpec>,
    pub gain_keyframes: Vec<ClipGainKeyframe>,
    pub pan_keyframes: Vec<ClipPanKeyframe>,
    pub muted: bool,
    pub locked: bool,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedTrackSpec {
    pub source_track_id: String,
    pub target_track_index: usize,
    pub target_name: String,
    pub role: TrackRole,
    pub channel_layout: ChannelLayout,
    pub channel_index: u16,
    pub split_from_multichannel: bool,
    pub volume_db_milli: i32,
    pub pan_permille: i32,
    pub muted: bool,
    pub soloed: bool,
    pub clips: Vec<MappedClipSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExchangeMappingSummary {
    pub source_track_count: usize,
    pub mapped_track_count: usize,
    pub source_clip_count: usize,
    pub mapped_clip_count: usize,
    pub skipped_muted_clip_count: usize,
    pub split_channel_count: usize,
    pub total_referenced_media_bytes: u64,
    pub diagnostic_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExchangeMappingResult {
    pub project_name: String,
    pub target_format: ExchangeFormat,
    pub media_embed_mode: MediaEmbedMode,
    pub frame_rate: FrameRateCode,
    pub sample_rate: SampleRateHz,
    pub start_timecode_frames: u64,
    pub start_timecode_label: String,
    pub target_bit_depth: BitDepth,
    pub media_refs: BTreeMap<String, MappedMediaRef>,
    pub tracks: Vec<MappedTrackSpec>,
    pub diagnostics: Vec<ExchangeDiagnostic>,
    pub summary: ExchangeMappingSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExchangeMappingError {
    EmptyProjectName,
    NameTooLong {
        field: &'static str,
        actual_bytes: usize,
        limit_bytes: usize,
    },
    TooManyTracks {
        actual: usize,
        limit: usize,
    },
    TooManyAssets {
        actual: usize,
        limit: usize,
    },
    DuplicateTrackId {
        track_id: String,
    },
    DuplicateClipId {
        clip_id: String,
    },
    EmptyIdentifier {
        field: &'static str,
    },
    TooManyClipsInTrack {
        track_id: String,
        actual: usize,
        limit: usize,
    },
    AssetKeyMismatch {
        key: String,
        asset_id: String,
    },
    InvalidAssetChannelCount {
        asset_id: String,
        channel_count: u16,
    },
    MissingMediaAsset {
        clip_id: String,
        asset_id: String,
    },
    InvalidClipLength {
        clip_id: String,
    },
    ClipRangeExceedsAsset {
        clip_id: String,
        asset_id: String,
        required_end: u64,
        asset_total_samples: u64,
    },
    FadeExceedsClipLength {
        clip_id: String,
    },
    GainOutOfRange {
        subject_id: String,
        value_db_milli: i32,
    },
    PanOutOfRange {
        subject_id: String,
        value_permille: i32,
    },
    TooManyKeyframes {
        clip_id: String,
        actual: usize,
        limit: usize,
    },
    KeyframeOutOfRange {
        clip_id: String,
        offset_samples: u64,
        clip_length: u64,
    },
    KeyframesNotSorted {
        clip_id: String,
    },
    OverlappingClips {
        track_id: String,
        first_clip_id: String,
        second_clip_id: String,
    },
    AssetChannelCountInsufficient {
        clip_id: String,
        asset_id: String,
        asset_channels: u16,
        track_channels: u16,
    },
    EmbeddedSizeLimitExceeded {
        format: ExchangeFormat,
        actual_bytes: u64,
        limit_bytes: u64,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for ExchangeMappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProjectName => write!(f, "工程名称不能为空"),
            Self::NameTooLong {
                field,
                actual_bytes,
                limit_bytes,
            } => write!(
                f,
                "字段 {field} 字节长度 {actual_bytes} 超过上限 {limit_bytes}"
            ),
            Self::TooManyTracks { actual, limit } => {
                write!(f, "轨道数量 {actual} 超过上限 {limit}")
            }
            Self::TooManyAssets { actual, limit } => {
                write!(f, "媒体资产数量 {actual} 超过上限 {limit}")
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "存在重复的轨道标识：{track_id}")
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "存在重复的片段标识：{clip_id}")
            }
            Self::EmptyIdentifier { field } => write!(f, "标识符字段 {field} 不能为空"),
            Self::TooManyClipsInTrack {
                track_id,
                actual,
                limit,
            } => write!(f, "轨道 {track_id} 片段数量 {actual} 超过上限 {limit}"),
            Self::AssetKeyMismatch { key, asset_id } => {
                write!(f, "资产映射键 {key} 与资产标识 {asset_id} 不一致")
            }
            Self::InvalidAssetChannelCount {
                asset_id,
                channel_count,
            } => write!(f, "资产 {asset_id} 声道数非法：{channel_count}"),
            Self::MissingMediaAsset { clip_id, asset_id } => {
                write!(f, "片段 {clip_id} 引用的媒体资产不存在：{asset_id}")
            }
            Self::InvalidClipLength { clip_id } => {
                write!(f, "片段 {clip_id} 长度必须大于 0")
            }
            Self::ClipRangeExceedsAsset {
                clip_id,
                asset_id,
                required_end,
                asset_total_samples,
            } => write!(
                f,
                "片段 {clip_id} 读取终点 {required_end} 超出资产 {asset_id} 总采样数 {asset_total_samples}"
            ),
            Self::FadeExceedsClipLength { clip_id } => {
                write!(f, "片段 {clip_id} 淡入与淡出总长度超过片段长度")
            }
            Self::GainOutOfRange {
                subject_id,
                value_db_milli,
            } => write!(
                f,
                "对象 {subject_id} 增益值 {value_db_milli} 毫分贝超出允许范围"
            ),
            Self::PanOutOfRange {
                subject_id,
                value_permille,
            } => write!(f, "对象 {subject_id} 声像值 {value_permille} 超出允许范围"),
            Self::TooManyKeyframes {
                clip_id,
                actual,
                limit,
            } => write!(f, "片段 {clip_id} 关键帧数量 {actual} 超过上限 {limit}"),
            Self::KeyframeOutOfRange {
                clip_id,
                offset_samples,
                clip_length,
            } => write!(
                f,
                "片段 {clip_id} 关键帧偏移 {offset_samples} 超出片段长度 {clip_length}"
            ),
            Self::KeyframesNotSorted { clip_id } => {
                write!(f, "片段 {clip_id} 关键帧时间偏移必须单调递增")
            }
            Self::OverlappingClips {
                track_id,
                first_clip_id,
                second_clip_id,
            } => write!(
                f,
                "轨道 {track_id} 内片段 {first_clip_id} 与 {second_clip_id} 存在时间重叠"
            ),
            Self::AssetChannelCountInsufficient {
                clip_id,
                asset_id,
                asset_channels,
                track_channels,
            } => write!(
                f,
                "片段 {clip_id} 所需声道数 {track_channels} 大于资产 {asset_id} 声道数 {asset_channels}"
            ),
            Self::EmbeddedSizeLimitExceeded {
                format,
                actual_bytes,
                limit_bytes,
            } => write!(
                f,
                "{} 内嵌媒体体积 {actual_bytes} 字节超过上限 {limit_bytes} 字节",
                format.as_code()
            ),
            Self::ArithmeticOverflow { context } => write!(f, "数值计算溢出：{context}"),
        }
    }
}

impl std::error::Error for ExchangeMappingError {}

pub fn estimate_payload_bytes(
    total_samples: u64,
    channels: u16,
    bit_depth: BitDepth,
) -> Result<u64, ExchangeMappingError> {
    total_samples
        .checked_mul(u64::from(channels))
        .and_then(|v| v.checked_mul(bit_depth.bytes_per_sample()))
        .ok_or(ExchangeMappingError::ArithmeticOverflow {
            context: "媒体体积估算溢出",
        })
}

pub fn normalize_target_name(raw: &str, max_chars: usize, ascii_only: bool) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if out.chars().count() >= max_chars {
            break;
        }
        if ascii_only {
            if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.') {
                out.push(ch);
            } else if ch.is_whitespace() {
                out.push('_');
            } else {
                out.push('_');
            }
        } else if !ch.is_control() {
            out.push(ch);
        }
    }
    if out.is_empty() {
        out.push_str("UNNAMED");
    }
    out
}

pub fn format_timecode_label(total_frames: u64, frame_rate: FrameRateCode) -> String {
    let nominal = frame_rate.nominal_fps();
    let adjusted_frames = if frame_rate.is_drop_frame() {
        let frames_per_10min = 17_982u64;
        let frames_per_min = 1_798u64;
        let d = total_frames / frames_per_10min;
        let m = total_frames % frames_per_10min;
        let extra = if m >= 2 {
            2 * ((m - 2) / frames_per_min)
        } else {
            0
        };
        total_frames + 18 * d + extra
    } else {
        total_frames
    };
    let frames = adjusted_frames % nominal;
    let total_seconds = adjusted_frames / nominal;
    let seconds = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let minutes = total_minutes % 60;
    let hours = total_minutes / 60;
    let sep = if frame_rate.is_drop_frame() { ';' } else { ':' };
    format!("{hours:02}:{minutes:02}:{seconds:02}{sep}{frames:02}")
}

pub fn resolve_handles(
    clip: &SourceClipSpec,
    asset_total_samples: u64,
    policy: ClipHandlePolicy,
) -> (u64, u64, bool) {
    let available_head = clip.source_offset_samples;
    let clip_end = clip
        .source_offset_samples
        .saturating_add(clip.length_samples);
    let available_tail = asset_total_samples.saturating_sub(clip_end);
    match policy {
        ClipHandlePolicy::WholeFile => (available_head, available_tail, false),
        ClipHandlePolicy::FixedSamples(requested) => {
            let applied_head = requested.min(available_head);
            let applied_tail = requested.min(available_tail);
            let clamped = applied_head < requested || applied_tail < requested;
            (applied_head, applied_tail, clamped)
        }
        ClipHandlePolicy::TruncatedToSource => {
            let applied_head = clip.head_handle_samples.min(available_head);
            let applied_tail = clip.tail_handle_samples.min(available_tail);
            let clamped =
                applied_head < clip.head_handle_samples || applied_tail < clip.tail_handle_samples;
            (applied_head, applied_tail, clamped)
        }
    }
}

fn validate_non_empty_name(
    value: &str,
    field: &'static str,
    allow_empty_as_id: bool,
) -> Result<(), ExchangeMappingError> {
    if value.trim().is_empty() {
        return Err(if allow_empty_as_id {
            ExchangeMappingError::EmptyIdentifier { field }
        } else {
            ExchangeMappingError::EmptyProjectName
        });
    }
    if value.len() > MAX_NAME_BYTES {
        return Err(ExchangeMappingError::NameTooLong {
            field,
            actual_bytes: value.len(),
            limit_bytes: MAX_NAME_BYTES,
        });
    }
    Ok(())
}

fn validate_gain(subject_id: &str, gain_db_milli: i32) -> Result<(), ExchangeMappingError> {
    if !(MIN_GAIN_DB_MILLI..=MAX_GAIN_DB_MILLI).contains(&gain_db_milli) {
        return Err(ExchangeMappingError::GainOutOfRange {
            subject_id: subject_id.to_owned(),
            value_db_milli: gain_db_milli,
        });
    }
    Ok(())
}

fn validate_pan(subject_id: &str, pan_permille: i32) -> Result<(), ExchangeMappingError> {
    if !(MIN_PAN_PERMILLE..=MAX_PAN_PERMILLE).contains(&pan_permille) {
        return Err(ExchangeMappingError::PanOutOfRange {
            subject_id: subject_id.to_owned(),
            value_permille: pan_permille,
        });
    }
    Ok(())
}

pub fn validate_project_spec(spec: &ExchangeProjectSpec) -> Result<(), ExchangeMappingError> {
    validate_non_empty_name(&spec.project_name, "project_name", false)?;
    if spec.tracks.len() > MAX_TRACK_COUNT {
        return Err(ExchangeMappingError::TooManyTracks {
            actual: spec.tracks.len(),
            limit: MAX_TRACK_COUNT,
        });
    }
    if spec.assets.len() > MAX_ASSETS {
        return Err(ExchangeMappingError::TooManyAssets {
            actual: spec.assets.len(),
            limit: MAX_ASSETS,
        });
    }
    for (key, asset) in &spec.assets {
        validate_non_empty_name(&asset.id, "asset.id", true)?;
        validate_non_empty_name(&asset.name, "asset.name", true)?;
        if key != &asset.id {
            return Err(ExchangeMappingError::AssetKeyMismatch {
                key: key.clone(),
                asset_id: asset.id.clone(),
            });
        }
        if asset.channel_count == 0 {
            return Err(ExchangeMappingError::InvalidAssetChannelCount {
                asset_id: asset.id.clone(),
                channel_count: asset.channel_count,
            });
        }
    }

    let mut seen_track_ids = BTreeSet::new();
    let mut seen_clip_ids = BTreeSet::new();

    for track in &spec.tracks {
        validate_non_empty_name(&track.id, "track.id", true)?;
        validate_non_empty_name(&track.name, "track.name", true)?;
        if !seen_track_ids.insert(track.id.clone()) {
            return Err(ExchangeMappingError::DuplicateTrackId {
                track_id: track.id.clone(),
            });
        }
        validate_gain(&track.id, track.volume_db_milli)?;
        validate_pan(&track.id, track.pan_permille)?;
        if track.clips.len() > MAX_CLIPS_PER_TRACK {
            return Err(ExchangeMappingError::TooManyClipsInTrack {
                track_id: track.id.clone(),
                actual: track.clips.len(),
                limit: MAX_CLIPS_PER_TRACK,
            });
        }

        let mut timeline_spans: Vec<(u64, u64, &str)> = Vec::with_capacity(track.clips.len());
        for clip in &track.clips {
            validate_non_empty_name(&clip.id, "clip.id", true)?;
            validate_non_empty_name(&clip.name, "clip.name", true)?;
            if !seen_clip_ids.insert(clip.id.clone()) {
                return Err(ExchangeMappingError::DuplicateClipId {
                    clip_id: clip.id.clone(),
                });
            }
            if clip.length_samples == 0 {
                return Err(ExchangeMappingError::InvalidClipLength {
                    clip_id: clip.id.clone(),
                });
            }
            let asset = spec.assets.get(&clip.asset_id).ok_or_else(|| {
                ExchangeMappingError::MissingMediaAsset {
                    clip_id: clip.id.clone(),
                    asset_id: clip.asset_id.clone(),
                }
            })?;
            if asset.channel_count < track.channel_layout.channel_count() {
                return Err(ExchangeMappingError::AssetChannelCountInsufficient {
                    clip_id: clip.id.clone(),
                    asset_id: asset.id.clone(),
                    asset_channels: asset.channel_count,
                    track_channels: track.channel_layout.channel_count(),
                });
            }
            let required_end = clip
                .source_offset_samples
                .checked_add(clip.length_samples)
                .ok_or(ExchangeMappingError::ArithmeticOverflow {
                    context: "片段读取区间溢出",
                })?;
            if required_end > asset.total_samples {
                return Err(ExchangeMappingError::ClipRangeExceedsAsset {
                    clip_id: clip.id.clone(),
                    asset_id: asset.id.clone(),
                    required_end,
                    asset_total_samples: asset.total_samples,
                });
            }
            let fade_in_len = clip.fade_in.map_or(0, |v| v.length_samples);
            let fade_out_len = clip.fade_out.map_or(0, |v| v.length_samples);
            let total_fade = fade_in_len.checked_add(fade_out_len).ok_or(
                ExchangeMappingError::ArithmeticOverflow {
                    context: "淡入淡出长度相加溢出",
                },
            )?;
            if total_fade > clip.length_samples {
                return Err(ExchangeMappingError::FadeExceedsClipLength {
                    clip_id: clip.id.clone(),
                });
            }
            validate_gain(&clip.id, clip.clip_gain_db_milli)?;
            if clip.gain_keyframes.len() > MAX_KEYFRAMES_PER_CLIP {
                return Err(ExchangeMappingError::TooManyKeyframes {
                    clip_id: clip.id.clone(),
                    actual: clip.gain_keyframes.len(),
                    limit: MAX_KEYFRAMES_PER_CLIP,
                });
            }
            let mut prev_offset: Option<u64> = None;
            for kf in &clip.gain_keyframes {
                if kf.offset_samples > clip.length_samples {
                    return Err(ExchangeMappingError::KeyframeOutOfRange {
                        clip_id: clip.id.clone(),
                        offset_samples: kf.offset_samples,
                        clip_length: clip.length_samples,
                    });
                }
                if let Some(prev) = prev_offset
                    && kf.offset_samples <= prev
                {
                    return Err(ExchangeMappingError::KeyframesNotSorted {
                        clip_id: clip.id.clone(),
                    });
                }
                prev_offset = Some(kf.offset_samples);
                validate_gain(&clip.id, kf.gain_db_milli)?;
            }
            if clip.pan_keyframes.len() > MAX_KEYFRAMES_PER_CLIP {
                return Err(ExchangeMappingError::TooManyKeyframes {
                    clip_id: clip.id.clone(),
                    actual: clip.pan_keyframes.len(),
                    limit: MAX_KEYFRAMES_PER_CLIP,
                });
            }
            let mut prev_pan_offset: Option<u64> = None;
            for kf in &clip.pan_keyframes {
                if kf.offset_samples > clip.length_samples {
                    return Err(ExchangeMappingError::KeyframeOutOfRange {
                        clip_id: clip.id.clone(),
                        offset_samples: kf.offset_samples,
                        clip_length: clip.length_samples,
                    });
                }
                if let Some(prev) = prev_pan_offset
                    && kf.offset_samples <= prev
                {
                    return Err(ExchangeMappingError::KeyframesNotSorted {
                        clip_id: clip.id.clone(),
                    });
                }
                prev_pan_offset = Some(kf.offset_samples);
                validate_pan(&clip.id, kf.pan_permille)?;
            }
            let span_end = clip
                .timeline_start_samples
                .checked_add(clip.length_samples)
                .ok_or(ExchangeMappingError::ArithmeticOverflow {
                    context: "片段时间线终点溢出",
                })?;
            timeline_spans.push((clip.timeline_start_samples, span_end, clip.id.as_str()));
        }

        timeline_spans.sort_by_key(|item| (item.0, item.1, item.2));
        for pair in timeline_spans.windows(2) {
            if pair[1].0 < pair[0].1 {
                return Err(ExchangeMappingError::OverlappingClips {
                    track_id: track.id.clone(),
                    first_clip_id: pair[0].2.to_owned(),
                    second_clip_id: pair[1].2.to_owned(),
                });
            }
        }
    }
    Ok(())
}

pub fn map_project_for_exchange(
    spec: &ExchangeProjectSpec,
) -> Result<ExchangeMappingResult, ExchangeMappingError> {
    validate_project_spec(spec)?;

    let mut diagnostics = Vec::new();
    let effective_bit_depth = if matches!(spec.target_format, ExchangeFormat::Omf2)
        && !spec.target_bit_depth.supports_omf2()
    {
        diagnostics.push(ExchangeDiagnostic {
            code: ExchangeDiagnosticCode::Float32ConvertedToPcm24,
            subject_id: spec.project_name.clone(),
            message: "OMF2 不支持 32 位浮点，已降级为 24 位整型 PCM".to_owned(),
        });
        BitDepth::Pcm24
    } else {
        spec.target_bit_depth
    };

    let effective_sample_rate = if matches!(spec.target_format, ExchangeFormat::Omf2)
        && !spec.sample_rate.supports_omf2()
    {
        diagnostics.push(ExchangeDiagnostic {
            code: ExchangeDiagnosticCode::SampleRateResampledForOmf,
            subject_id: spec.project_name.clone(),
            message: "OMF2 目标采样率超出 48kHz 兼容范围，已映射为 48000Hz".to_owned(),
        });
        SampleRateHz::Rate48000
    } else {
        spec.sample_rate
    };

    if spec.frame_rate.is_drop_frame() {
        diagnostics.push(ExchangeDiagnostic {
            code: ExchangeDiagnosticCode::DropFrameTimecodeAdjusted,
            subject_id: spec.project_name.clone(),
            message: "已按 29.97 丢帧时间码规则格式化起始时间码".to_owned(),
        });
    }

    let mut referenced_assets = BTreeSet::new();
    let mut mapped_tracks = Vec::new();
    let mut source_clip_count = 0usize;
    let mut mapped_clip_count = 0usize;
    let mut skipped_muted_clip_count = 0usize;
    let mut split_channel_count = 0usize;

    let max_track_chars = spec.target_format.max_track_name_chars();
    let max_clip_chars = spec.target_format.max_clip_name_chars();
    let max_clip_id_chars = spec.target_format.max_clip_id_chars();
    let ascii_only = spec.target_format.requires_ascii_names();

    for track in &spec.tracks {
        source_clip_count += track.clips.len();
        let needs_split = track.channel_layout.requires_mono_split(spec.target_format);
        let labels = track.channel_layout.channel_labels();
        let channel_iter_count = if needs_split {
            split_channel_count += labels.len();
            diagnostics.push(ExchangeDiagnostic {
                code: ExchangeDiagnosticCode::MultichannelSplitToMono,
                subject_id: track.id.clone(),
                message: format!(
                    "多声道 {} 轨道 {} 已拆分为 {} 条单声道 OMF2 轨道",
                    track.role.as_zh_label(),
                    track.name,
                    labels.len()
                ),
            });
            labels.len()
        } else {
            1
        };

        let mut sorted_clips: Vec<&SourceClipSpec> = track.clips.iter().collect();
        sorted_clips.sort_by_key(|c| (c.timeline_start_samples, c.id.as_str()));

        for ch_idx in 0..channel_iter_count {
            let raw_track_name = if needs_split {
                format!(
                    "{}_{}_{}",
                    track.role.default_prefix(),
                    track.name,
                    labels[ch_idx]
                )
            } else {
                track.name.clone()
            };
            let target_track_name =
                normalize_target_name(&raw_track_name, max_track_chars, ascii_only);
            if target_track_name.chars().count() < raw_track_name.chars().count()
                || (ascii_only && target_track_name != raw_track_name)
            {
                diagnostics.push(ExchangeDiagnostic {
                    code: ExchangeDiagnosticCode::TrackNameTruncated,
                    subject_id: track.id.clone(),
                    message: format!("轨道名称 {raw_track_name} 已规范化为 {target_track_name}"),
                });
            }

            let mut mapped_clips = Vec::new();
            for clip in &sorted_clips {
                if spec.drop_muted_clips && clip.muted {
                    if ch_idx == 0 {
                        skipped_muted_clip_count += 1;
                    }
                    continue;
                }
                let asset = match spec.assets.get(&clip.asset_id) {
                    Some(a) => a,
                    None => {
                        return Err(ExchangeMappingError::MissingMediaAsset {
                            clip_id: clip.id.clone(),
                            asset_id: clip.asset_id.clone(),
                        });
                    }
                };
                referenced_assets.insert(asset.id.clone());

                let (applied_head, applied_tail, clamped) =
                    resolve_handles(clip, asset.total_samples, spec.handle_policy);
                if clamped && ch_idx == 0 {
                    diagnostics.push(ExchangeDiagnostic {
                        code: ExchangeDiagnosticCode::HandlesClampedToSource,
                        subject_id: clip.id.clone(),
                        message: format!(
                            "片段 {} 保护余量已按源素材边界裁切为头 {applied_head} 尾 {applied_tail}",
                            clip.name
                        ),
                    });
                }

                let raw_clip_name = if needs_split {
                    format!("{}_{}", clip.name, labels[ch_idx])
                } else {
                    clip.name.clone()
                };
                let target_clip_name =
                    normalize_target_name(&raw_clip_name, max_clip_chars, ascii_only);
                if ch_idx == 0
                    && (target_clip_name.chars().count() < raw_clip_name.chars().count()
                        || (ascii_only && target_clip_name != raw_clip_name))
                {
                    diagnostics.push(ExchangeDiagnostic {
                        code: ExchangeDiagnosticCode::ClipNameTruncated,
                        subject_id: clip.id.clone(),
                        message: format!("片段名称 {raw_clip_name} 已规范化为 {target_clip_name}"),
                    });
                }

                let raw_clip_id = if needs_split {
                    format!("{}_c{ch_idx}", clip.id)
                } else {
                    clip.id.clone()
                };
                let target_clip_id =
                    normalize_target_name(&raw_clip_id, max_clip_id_chars, ascii_only);
                if ch_idx == 0 && target_clip_id != raw_clip_id {
                    diagnostics.push(ExchangeDiagnostic {
                        code: ExchangeDiagnosticCode::ClipIdNormalized,
                        subject_id: clip.id.clone(),
                        message: format!("片段标识 {raw_clip_id} 已规范化为 {target_clip_id}"),
                    });
                }

                let map_fade = |fade: Option<ClipFadeSpec>,
                                diag: &mut Vec<ExchangeDiagnostic>|
                 -> Option<MappedFadeSpec> {
                    if !spec.preserve_fades {
                        return None;
                    }
                    fade.map(|f| {
                        let (curve, approximated) = f.curve.map_for_format(spec.target_format);
                        if approximated && ch_idx == 0 {
                            diag.push(ExchangeDiagnostic {
                                code: ExchangeDiagnosticCode::FadeCurveApproximated,
                                subject_id: clip.id.clone(),
                                message: format!("片段 {} 淡变曲线已近似为线性曲线", clip.name),
                            });
                        }
                        MappedFadeSpec {
                            length_samples: f.length_samples,
                            curve,
                            approximated,
                        }
                    })
                };

                let fade_in = map_fade(clip.fade_in, &mut diagnostics);
                let fade_out = map_fade(clip.fade_out, &mut diagnostics);

                let gain_keyframes = if spec.preserve_clip_gain {
                    clip.gain_keyframes.clone()
                } else {
                    Vec::new()
                };
                let clip_gain_db_milli = if spec.preserve_clip_gain {
                    clip.clip_gain_db_milli
                } else {
                    0
                };
                let pan_keyframes = if matches!(spec.target_format, ExchangeFormat::Omf2)
                    && !clip.pan_keyframes.is_empty()
                {
                    if ch_idx == 0 {
                        diagnostics.push(ExchangeDiagnostic {
                            code: ExchangeDiagnosticCode::PanAutomationDropped,
                            subject_id: clip.id.clone(),
                            message: format!(
                                "OMF2 交换格式不支持片段 {} 的声像自动化关键帧，已丢弃",
                                clip.name
                            ),
                        });
                    }
                    Vec::new()
                } else {
                    clip.pan_keyframes.clone()
                };

                mapped_clips.push(MappedClipSpec {
                    source_clip_id: clip.id.clone(),
                    target_clip_id,
                    target_name: target_clip_name,
                    asset_id: asset.id.clone(),
                    channel_index: ch_idx as u16,
                    timeline_start_samples: clip.timeline_start_samples,
                    length_samples: clip.length_samples,
                    source_offset_samples: clip.source_offset_samples,
                    applied_head_handle_samples: applied_head,
                    applied_tail_handle_samples: applied_tail,
                    clip_gain_db_milli,
                    fade_in,
                    fade_out,
                    gain_keyframes,
                    pan_keyframes,
                    muted: clip.muted,
                    locked: clip.locked,
                    metadata: clip.metadata.clone(),
                });
                mapped_clip_count += 1;
            }

            let target_track_index = mapped_tracks.len();
            mapped_tracks.push(MappedTrackSpec {
                source_track_id: track.id.clone(),
                target_track_index,
                target_name: target_track_name,
                role: track.role,
                channel_layout: if needs_split {
                    ChannelLayout::Mono
                } else {
                    track.channel_layout
                },
                channel_index: ch_idx as u16,
                split_from_multichannel: needs_split,
                volume_db_milli: track.volume_db_milli,
                pan_permille: if needs_split {
                    let spread = if ch_idx % 2 == 0 { -1000 } else { 1000 };
                    if channel_iter_count == 2 {
                        spread
                    } else {
                        track.pan_permille
                    }
                } else {
                    track.pan_permille
                },
                muted: track.muted,
                soloed: track.soloed,
                clips: mapped_clips,
            });
        }
    }

    let mut media_refs = BTreeMap::new();
    let mut total_referenced_media_bytes = 0u64;
    for asset_id in referenced_assets {
        let asset = match spec.assets.get(&asset_id) {
            Some(a) => a,
            None => continue,
        };
        let estimated_bytes = estimate_payload_bytes(
            asset.total_samples,
            asset.channel_count,
            effective_bit_depth,
        )?;
        total_referenced_media_bytes = total_referenced_media_bytes
            .checked_add(estimated_bytes)
            .ok_or(ExchangeMappingError::ArithmeticOverflow {
                context: "总引用媒体体积累加溢出",
            })?;
        media_refs.insert(
            asset.id.clone(),
            MappedMediaRef {
                asset_id: asset.id.clone(),
                target_name: normalize_target_name(&asset.name, max_clip_chars, ascii_only),
                locator: asset.locator.clone(),
                embed_mode: spec.media_embed_mode,
                target_sample_rate: effective_sample_rate,
                target_bit_depth: effective_bit_depth,
                estimated_bytes,
            },
        );
    }

    if matches!(spec.target_format, ExchangeFormat::Omf2)
        && matches!(spec.media_embed_mode, MediaEmbedMode::Embedded)
        && total_referenced_media_bytes > OMF_MAX_EMBEDDED_BYTES
    {
        return Err(ExchangeMappingError::EmbeddedSizeLimitExceeded {
            format: spec.target_format,
            actual_bytes: total_referenced_media_bytes,
            limit_bytes: OMF_MAX_EMBEDDED_BYTES,
        });
    }

    let summary = ExchangeMappingSummary {
        source_track_count: spec.tracks.len(),
        mapped_track_count: mapped_tracks.len(),
        source_clip_count,
        mapped_clip_count,
        skipped_muted_clip_count,
        split_channel_count,
        total_referenced_media_bytes,
        diagnostic_count: diagnostics.len(),
    };

    Ok(ExchangeMappingResult {
        project_name: spec.project_name.clone(),
        target_format: spec.target_format,
        media_embed_mode: spec.media_embed_mode,
        frame_rate: spec.frame_rate,
        sample_rate: effective_sample_rate,
        start_timecode_frames: spec.start_timecode_frames,
        start_timecode_label: format_timecode_label(spec.start_timecode_frames, spec.frame_rate),
        target_bit_depth: effective_bit_depth,
        media_refs,
        tracks: mapped_tracks,
        diagnostics,
        summary,
    })
}

pub fn compute_track_mapping_digest(
    result: &ExchangeMappingResult,
) -> BTreeMap<String, Vec<usize>> {
    let mut digest: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for track in &result.tracks {
        digest
            .entry(track.source_track_id.clone())
            .or_default()
            .push(track.target_track_index);
    }
    digest
}

#[cfg(test)]
mod tests;
