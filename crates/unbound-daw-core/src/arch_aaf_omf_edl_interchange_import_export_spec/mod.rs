use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub type Result<T> = core::result::Result<T, InterchangeError>;

const DEFAULT_HANDLE_SAMPLES: u64 = 48_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_EDL_AUDIO_TRACKS: usize = 4;
const MAX_OMF_AUDIO_TRACKS: usize = 24;
const MAX_AAF_AUDIO_TRACKS: usize = 256;
const MAX_EDL_REEL_LEN: usize = 8;
const MAX_OMF_REEL_LEN: usize = 32;
const MAX_AAF_REEL_LEN: usize = 128;
const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterchangeError {
    EmptyProjectName,
    InvalidSampleRate(u32),
    InvalidFrameRate {
        numerator: u32,
        denominator: u32,
    },
    InvalidBitDepth(u16),
    InvalidTimecode(String),
    InvalidTrackReference(String),
    InvalidClipBounds {
        clip_id: String,
        start: u64,
        end: u64,
    },
    InvalidSourceOffset {
        clip_id: String,
        offset: u64,
        source_length: u64,
    },
    InvalidFadeDuration {
        clip_id: String,
        fade_frames: u64,
        clip_frames: u64,
    },
    InvalidAutomationPoint {
        track_id: String,
        position: u64,
        value: String,
    },
    DuplicateIdentifier {
        kind: String,
        id: String,
    },
    MissingAssetReference {
        clip_id: String,
        asset_id: String,
    },
    UnsupportedFormatFeature {
        format: InterchangeFormat,
        feature: String,
    },
    ParseError {
        format: InterchangeFormat,
        line: usize,
        detail: String,
    },
    SerializationError {
        format: InterchangeFormat,
        detail: String,
    },
    IncompatibleFrameRate {
        source: String,
        target: String,
    },
    TrackLimitExceeded {
        format: InterchangeFormat,
        count: usize,
        limit: usize,
    },
    ChannelCountMismatch {
        track_id: String,
        expected: u16,
        actual: u16,
    },
}

impl fmt::Display for InterchangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProjectName => write!(f, "工程名称不能为空"),
            Self::InvalidSampleRate(rate) => write!(f, "无效的采样率：{rate} Hz"),
            Self::InvalidFrameRate {
                numerator,
                denominator,
            } => write!(f, "无效的帧率：{numerator}/{denominator}"),
            Self::InvalidBitDepth(bits) => write!(f, "不支持的位深：{bits} bit"),
            Self::InvalidTimecode(tc) => write!(f, "无效的时间码格式：{tc}"),
            Self::InvalidTrackReference(id) => write!(f, "无效的轨道引用：{id}"),
            Self::InvalidClipBounds {
                clip_id,
                start,
                end,
            } => write!(f, "片段 {clip_id} 的时间范围无效：起始 {start}，结束 {end}"),
            Self::InvalidSourceOffset {
                clip_id,
                offset,
                source_length,
            } => write!(
                f,
                "片段 {clip_id} 的源素材偏移越界：偏移 {offset}，源长度 {source_length}"
            ),
            Self::InvalidFadeDuration {
                clip_id,
                fade_frames,
                clip_frames,
            } => write!(
                f,
                "片段 {clip_id} 的淡入淡出长度越界：淡变 {fade_frames}，片段长度 {clip_frames}"
            ),
            Self::InvalidAutomationPoint {
                track_id,
                position,
                value,
            } => write!(
                f,
                "轨道 {track_id} 在位置 {position} 的自动化控制点无效：值 {value}"
            ),
            Self::DuplicateIdentifier { kind, id } => {
                write!(f, "存在重复的{kind}标识符：{id}")
            }
            Self::MissingAssetReference { clip_id, asset_id } => {
                write!(f, "片段 {clip_id} 引用的素材不存在：{asset_id}")
            }
            Self::UnsupportedFormatFeature { format, feature } => {
                write!(f, "格式 {} 不支持特性：{feature}", format.label())
            }
            Self::ParseError {
                format,
                line,
                detail,
            } => write!(f, "解析 {} 第 {line} 行失败：{detail}", format.label()),
            Self::SerializationError { format, detail } => {
                write!(f, "序列化 {} 失败：{detail}", format.label())
            }
            Self::IncompatibleFrameRate { source, target } => {
                write!(f, "帧率不兼容：源帧率 {source}，目标帧率 {target}")
            }
            Self::TrackLimitExceeded {
                format,
                count,
                limit,
            } => write!(f, "轨道数量 {count} 超过 {} 的上限 {limit}", format.label()),
            Self::ChannelCountMismatch {
                track_id,
                expected,
                actual,
            } => write!(
                f,
                "轨道 {track_id} 声道数不匹配：期望 {expected}，实际 {actual}"
            ),
        }
    }
}

impl Error for InterchangeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InterchangeFormat {
    Aaf,
    Omf2,
    Cmx3600Edl,
}

impl InterchangeFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Aaf => "AAF",
            Self::Omf2 => "OMF 2.0",
            Self::Cmx3600Edl => "CMX3600 EDL",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Aaf => "aaf",
            Self::Omf2 => "omf",
            Self::Cmx3600Edl => "edl",
        }
    }

    pub fn from_extension(ext: &str) -> Option<Self> {
        let lower = ext.trim().trim_start_matches('.').to_ascii_lowercase();
        match lower.as_str() {
            "aaf" => Some(Self::Aaf),
            "omf" | "omf2" => Some(Self::Omf2),
            "edl" | "cmx3600" => Some(Self::Cmx3600Edl),
            _ => None,
        }
    }

    pub fn capabilities(self) -> FormatCapabilities {
        match self {
            Self::Aaf => FormatCapabilities {
                supports_embedded_media: true,
                supports_clip_gain: true,
                supports_pan_automation: true,
                supports_volume_automation: true,
                supports_fade_curves: true,
                supports_markers: true,
                supports_stereo_interleaved: true,
                supports_metadata_tags: true,
                supports_multichannel: true,
                supports_speed_changes: true,
                max_audio_tracks: MAX_AAF_AUDIO_TRACKS,
                max_reel_name_len: MAX_AAF_REEL_LEN,
            },
            Self::Omf2 => FormatCapabilities {
                supports_embedded_media: true,
                supports_clip_gain: true,
                supports_pan_automation: true,
                supports_volume_automation: true,
                supports_fade_curves: true,
                supports_markers: true,
                supports_stereo_interleaved: false,
                supports_metadata_tags: true,
                supports_multichannel: false,
                supports_speed_changes: false,
                max_audio_tracks: MAX_OMF_AUDIO_TRACKS,
                max_reel_name_len: MAX_OMF_REEL_LEN,
            },
            Self::Cmx3600Edl => FormatCapabilities {
                supports_embedded_media: false,
                supports_clip_gain: false,
                supports_pan_automation: false,
                supports_volume_automation: true,
                supports_fade_curves: false,
                supports_markers: true,
                supports_stereo_interleaved: false,
                supports_metadata_tags: false,
                supports_multichannel: false,
                supports_speed_changes: true,
                max_audio_tracks: MAX_EDL_AUDIO_TRACKS,
                max_reel_name_len: MAX_EDL_REEL_LEN,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatCapabilities {
    pub supports_embedded_media: bool,
    pub supports_clip_gain: bool,
    pub supports_pan_automation: bool,
    pub supports_volume_automation: bool,
    pub supports_fade_curves: bool,
    pub supports_markers: bool,
    pub supports_stereo_interleaved: bool,
    pub supports_metadata_tags: bool,
    pub supports_multichannel: bool,
    pub supports_speed_changes: bool,
    pub max_audio_tracks: usize,
    pub max_reel_name_len: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaEmbeddingMode {
    Referenced,
    Embedded,
    Consolidated,
}

impl MediaEmbeddingMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Referenced => "外部引用",
            Self::Embedded => "内嵌媒体",
            Self::Consolidated => "整理裁剪后引用",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterchangeDirection {
    Import,
    Export,
    RoundTrip,
}

impl InterchangeDirection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Import => "导入",
            Self::Export => "导出",
            Self::RoundTrip => "往返交换",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetDawProfile {
    GenericStandard,
    ProTools,
    LogicPro,
    CubaseNuendo,
    DaVinciResolveFairlight,
    Reaper,
    UnboundDaw,
}

impl TargetDawProfile {
    pub fn label(self) -> &'static str {
        match self {
            Self::GenericStandard => "通用标准",
            Self::ProTools => "Pro Tools",
            Self::LogicPro => "Logic Pro",
            Self::CubaseNuendo => "Cubase / Nuendo",
            Self::DaVinciResolveFairlight => "DaVinci Resolve Fairlight",
            Self::Reaper => "REAPER",
            Self::UnboundDaw => "Unbound DAW",
        }
    }

    pub fn preferred_format(self) -> InterchangeFormat {
        match self {
            Self::LogicPro => InterchangeFormat::Omf2,
            Self::GenericStandard
            | Self::ProTools
            | Self::CubaseNuendo
            | Self::DaVinciResolveFairlight
            | Self::Reaper
            | Self::UnboundDaw => InterchangeFormat::Aaf,
        }
    }

    pub fn prefers_split_mono(self) -> bool {
        matches!(self, Self::ProTools | Self::LogicPro)
    }

    pub fn max_track_name_len(self) -> usize {
        match self {
            Self::ProTools => 31,
            Self::LogicPro => 32,
            Self::CubaseNuendo => 64,
            Self::DaVinciResolveFairlight => 64,
            Self::Reaper => 128,
            Self::UnboundDaw => 128,
            Self::GenericStandard => 64,
        }
    }

    pub fn preferred_embedding(self) -> MediaEmbeddingMode {
        match self {
            Self::ProTools | Self::DaVinciResolveFairlight => MediaEmbeddingMode::Consolidated,
            Self::LogicPro => MediaEmbeddingMode::Embedded,
            Self::GenericStandard | Self::CubaseNuendo | Self::Reaper | Self::UnboundDaw => {
                MediaEmbeddingMode::Referenced
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
    Fps50,
    Fps5994Drop,
    Fps5994NonDrop,
    Fps60,
    Custom {
        numerator: u32,
        denominator: u32,
        drop_frame: bool,
    },
}

impl FrameRate {
    pub fn numerator(self) -> u32 {
        match self {
            Self::Fps23976 => 24_000,
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop => 30_000,
            Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994Drop | Self::Fps5994NonDrop => 60_000,
            Self::Fps60 => 60,
            Self::Custom { numerator, .. } => numerator,
        }
    }

    pub fn denominator(self) -> u32 {
        match self {
            Self::Fps23976 => 1_001,
            Self::Fps24 | Self::Fps25 | Self::Fps30 | Self::Fps50 | Self::Fps60 => 1,
            Self::Fps2997Drop | Self::Fps2997NonDrop => 1_001,
            Self::Fps5994Drop | Self::Fps5994NonDrop => 1_001,
            Self::Custom { denominator, .. } => denominator,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        match self {
            Self::Fps2997Drop | Self::Fps5994Drop => true,
            Self::Custom { drop_frame, .. } => drop_frame,
            _ => false,
        }
    }

    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994Drop | Self::Fps5994NonDrop | Self::Fps60 => 60,
            Self::Custom {
                numerator,
                denominator,
                ..
            } => {
                if denominator == 0 {
                    0
                } else {
                    ((numerator as f64) / (denominator as f64)).round() as u32
                }
            }
        }
    }

    pub fn as_f64(self) -> f64 {
        let den = self.denominator();
        if den == 0 {
            0.0
        } else {
            (self.numerator() as f64) / (den as f64)
        }
    }

    pub fn validate(self) -> Result<()> {
        let num = self.numerator();
        let den = self.denominator();
        if num == 0 || den == 0 {
            return Err(InterchangeError::InvalidFrameRate {
                numerator: num,
                denominator: den,
            });
        }
        let fps = self.as_f64();
        if !(1.0..=240.0).contains(&fps) {
            return Err(InterchangeError::InvalidFrameRate {
                numerator: num,
                denominator: den,
            });
        }
        if self.is_drop_frame() && !matches!(self.nominal_fps(), 30 | 60) {
            return Err(InterchangeError::InvalidFrameRate {
                numerator: num,
                denominator: den,
            });
        }
        Ok(())
    }

    pub fn label(self) -> String {
        match self {
            Self::Fps23976 => "23.976".to_string(),
            Self::Fps24 => "24".to_string(),
            Self::Fps25 => "25".to_string(),
            Self::Fps2997Drop => "29.97DF".to_string(),
            Self::Fps2997NonDrop => "29.97NDF".to_string(),
            Self::Fps30 => "30".to_string(),
            Self::Fps50 => "50".to_string(),
            Self::Fps5994Drop => "59.94DF".to_string(),
            Self::Fps5994NonDrop => "59.94NDF".to_string(),
            Self::Fps60 => "60".to_string(),
            Self::Custom {
                numerator,
                denominator,
                drop_frame,
            } => {
                if drop_frame {
                    format!("{numerator}/{denominator}DF")
                } else {
                    format!("{numerator}/{denominator}NDF")
                }
            }
        }
    }

    pub fn parse_label(text: &str) -> Result<Self> {
        let clean = text.trim().to_ascii_uppercase();
        match clean.as_str() {
            "23.976" | "23.98" | "24000/1001" => Ok(Self::Fps23976),
            "24" | "24/1" => Ok(Self::Fps24),
            "25" | "25/1" => Ok(Self::Fps25),
            "29.97DF" | "29.97D" => Ok(Self::Fps2997Drop),
            "29.97NDF" | "29.97" | "30000/1001" => Ok(Self::Fps2997NonDrop),
            "30" | "30/1" => Ok(Self::Fps30),
            "50" | "50/1" => Ok(Self::Fps50),
            "59.94DF" | "59.94D" => Ok(Self::Fps5994Drop),
            "59.94NDF" | "59.94" | "60000/1001" => Ok(Self::Fps5994NonDrop),
            "60" | "60/1" => Ok(Self::Fps60),
            other => {
                let (core_text, drop_frame) = if let Some(stripped) = other.strip_suffix("DF") {
                    (stripped, true)
                } else if let Some(stripped) = other.strip_suffix("NDF") {
                    (stripped, false)
                } else {
                    (other, false)
                };
                if let Some((num_str, den_str)) = core_text.split_once('/') {
                    let numerator =
                        num_str
                            .parse::<u32>()
                            .map_err(|_| InterchangeError::InvalidFrameRate {
                                numerator: 0,
                                denominator: 0,
                            })?;
                    let denominator =
                        den_str
                            .parse::<u32>()
                            .map_err(|_| InterchangeError::InvalidFrameRate {
                                numerator,
                                denominator: 0,
                            })?;
                    let fr = Self::Custom {
                        numerator,
                        denominator,
                        drop_frame,
                    };
                    fr.validate()?;
                    Ok(fr)
                } else {
                    Err(InterchangeError::InvalidFrameRate {
                        numerator: 0,
                        denominator: 0,
                    })
                }
            }
        }
    }

    pub fn samples_per_frame(self, sample_rate: u32) -> f64 {
        let num = self.numerator() as f64;
        if num == 0.0 {
            0.0
        } else {
            (sample_rate as f64) * (self.denominator() as f64) / num
        }
    }

    pub fn frames_to_samples(self, frames: u64, sample_rate: u32) -> u64 {
        let num = self.numerator() as u128;
        if num == 0 {
            return 0;
        }
        let den = self.denominator() as u128;
        let prod = (frames as u128) * (sample_rate as u128) * den;
        ((prod + num / 2) / num) as u64
    }

    pub fn samples_to_frames(self, samples: u64, sample_rate: u32) -> u64 {
        if sample_rate == 0 {
            return 0;
        }
        let num = self.numerator() as u128;
        let den = self.denominator() as u128;
        let denom = (sample_rate as u128) * den;
        (((samples as u128) * num) / denom) as u64
    }

    pub fn samples_to_frames_rounded(self, samples: u64, sample_rate: u32) -> u64 {
        if sample_rate == 0 {
            return 0;
        }
        let num = self.numerator() as u128;
        let den = self.denominator() as u128;
        let denom = (sample_rate as u128) * den;
        (((samples as u128) * num + denom / 2) / denom) as u64
    }

    pub fn same_exact_rate(self, other: Self) -> bool {
        (self.numerator() as u128) * (other.denominator() as u128)
            == (other.numerator() as u128) * (self.denominator() as u128)
    }

    pub fn is_ntsc_fractional(self) -> bool {
        self.denominator() == 1_001
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PullMode {
    None,
    PullUp01,
    PullDown01,
    PullUp4,
    PullDown4,
}

impl PullMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "无拉升/下拉",
            Self::PullUp01 => "+0.1% 拉升",
            Self::PullDown01 => "-0.1% 下拉",
            Self::PullUp4 => "+4.1667% 拉升 (24→25)",
            Self::PullDown4 => "-4% 下拉 (25→24)",
        }
    }

    pub fn factor_ratio(self) -> (u128, u128) {
        match self {
            Self::None => (1, 1),
            Self::PullUp01 => (1_001, 1_000),
            Self::PullDown01 => (1_000, 1_001),
            Self::PullUp4 => (25, 24),
            Self::PullDown4 => (24, 25),
        }
    }

    pub fn apply_to_sample_rate(self, sample_rate: u32) -> f64 {
        let (num, den) = self.factor_ratio();
        (sample_rate as f64) * (num as f64) / (den as f64)
    }

    pub fn apply_to_samples(self, samples: u64) -> u64 {
        let (num, den) = self.factor_ratio();
        (((samples as u128) * num + den / 2) / den) as u64
    }

    pub fn parse_label(text: &str) -> Self {
        match text.trim().to_ascii_lowercase().as_str() {
            "pull_up_01" | "+0.1%" => Self::PullUp01,
            "pull_down_01" | "-0.1%" => Self::PullDown01,
            "pull_up_4" | "+4%" => Self::PullUp4,
            "pull_down_4" | "-4%" => Self::PullDown4,
            _ => Self::None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::PullUp01 => "pull_up_01",
            Self::PullDown01 => "pull_down_01",
            Self::PullUp4 => "pull_up_4",
            Self::PullDown4 => "pull_down_4",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl Timecode {
    pub fn new(hours: u8, minutes: u8, seconds: u8, frames: u8, drop_frame: bool) -> Self {
        Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame,
        }
    }

    pub fn zero(drop_frame: bool) -> Self {
        Self {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 0,
            drop_frame,
        }
    }

    pub fn one_hour(drop_frame: bool) -> Self {
        Self {
            hours: 1,
            minutes: 0,
            seconds: 0,
            frames: 0,
            drop_frame,
        }
    }

    pub fn validate(self, frame_rate: FrameRate) -> Result<()> {
        frame_rate.validate()?;
        let nominal = frame_rate.nominal_fps();
        if self.hours >= 24 || self.minutes >= 60 || self.seconds >= 60 {
            return Err(InterchangeError::InvalidTimecode(self.format_string()));
        }
        if (self.frames as u32) >= nominal {
            return Err(InterchangeError::InvalidTimecode(self.format_string()));
        }
        if self.drop_frame
            && frame_rate.is_drop_frame()
            && self.seconds == 0
            && self.minutes % 10 != 0
        {
            let dropped = if nominal == 60 { 4 } else { 2 };
            if self.frames < dropped {
                return Err(InterchangeError::InvalidTimecode(self.format_string()));
            }
        }
        Ok(())
    }

    pub fn parse(input: &str, frame_rate: FrameRate) -> Result<Self> {
        let trimmed = input.trim();
        let drop_frame = trimmed.contains(';');
        let normalized = trimmed.replace(';', ":");
        let parts: Vec<&str> = normalized.split(':').collect();
        if parts.len() != 4 {
            return Err(InterchangeError::InvalidTimecode(trimmed.to_string()));
        }
        let hours = parts[0]
            .parse::<u8>()
            .map_err(|_| InterchangeError::InvalidTimecode(trimmed.to_string()))?;
        let minutes = parts[1]
            .parse::<u8>()
            .map_err(|_| InterchangeError::InvalidTimecode(trimmed.to_string()))?;
        let seconds = parts[2]
            .parse::<u8>()
            .map_err(|_| InterchangeError::InvalidTimecode(trimmed.to_string()))?;
        let frames = parts[3]
            .parse::<u8>()
            .map_err(|_| InterchangeError::InvalidTimecode(trimmed.to_string()))?;
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: drop_frame || frame_rate.is_drop_frame(),
        };
        tc.validate(frame_rate)?;
        Ok(tc)
    }

    pub fn format_string(self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }

    pub fn to_frame_count(self, frame_rate: FrameRate) -> u64 {
        let nominal = frame_rate.nominal_fps() as u64;
        let total_minutes = (self.hours as u64) * 60 + (self.minutes as u64);
        let raw_frames =
            total_minutes * 60 * nominal + (self.seconds as u64) * nominal + (self.frames as u64);
        if self.drop_frame && frame_rate.is_drop_frame() {
            let drop_frames = if nominal == 60 { 4u64 } else { 2u64 };
            let dropped = drop_frames * (total_minutes - total_minutes / 10);
            raw_frames.saturating_sub(dropped)
        } else {
            raw_frames
        }
    }

    pub fn from_frame_count(frame_count: u64, frame_rate: FrameRate) -> Self {
        let nominal = frame_rate.nominal_fps() as u64;
        if nominal == 0 {
            return Self::zero(false);
        }
        let drop = frame_rate.is_drop_frame();
        let adjusted = if drop {
            let drop_frames = if nominal == 60 { 4u64 } else { 2u64 };
            let frames_per_10_min = nominal * 600 - drop_frames * 9;
            let frames_per_min = nominal * 60 - drop_frames;
            let d = frame_count / frames_per_10_min;
            let m = frame_count % frames_per_10_min;
            if m < drop_frames {
                frame_count + drop_frames * 9 * d
            } else {
                frame_count
                    + drop_frames * 9 * d
                    + drop_frames * ((m - drop_frames) / frames_per_min)
            }
        } else {
            frame_count
        };
        let frames = (adjusted % nominal) as u8;
        let total_seconds = adjusted / nominal;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = ((total_minutes / 60) % 24) as u8;
        Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: drop,
        }
    }

    pub fn to_samples(self, frame_rate: FrameRate, sample_rate: u32) -> u64 {
        let frames = self.to_frame_count(frame_rate);
        frame_rate.frames_to_samples(frames, sample_rate)
    }

    pub fn from_samples(samples: u64, frame_rate: FrameRate, sample_rate: u32) -> Self {
        let frames = frame_rate.samples_to_frames_rounded(samples, sample_rate);
        Self::from_frame_count(frames, frame_rate)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeAlignmentMode {
    ExactSample,
    NearestFrame,
    FloorFrame,
    CeilFrame,
    PullCompensated(PullMode),
}

impl TimecodeAlignmentMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::ExactSample => "精确采样对齐",
            Self::NearestFrame => "最近帧边界对齐",
            Self::FloorFrame => "向下帧边界对齐",
            Self::CeilFrame => "向上帧边界对齐",
            Self::PullCompensated(pull) => pull.label(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlignmentDelta {
    pub original_samples: u64,
    pub aligned_samples: u64,
    pub signed_offset_samples: i64,
    pub frame_index: u64,
    pub residual_samples: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRateConverter {
    pub source_frame_rate: FrameRate,
    pub target_frame_rate: FrameRate,
    pub source_sample_rate: u32,
    pub target_sample_rate: u32,
    pub alignment_mode: TimecodeAlignmentMode,
}

impl FrameRateConverter {
    pub fn new(
        source_frame_rate: FrameRate,
        target_frame_rate: FrameRate,
        source_sample_rate: u32,
        target_sample_rate: u32,
        alignment_mode: TimecodeAlignmentMode,
    ) -> Result<Self> {
        source_frame_rate.validate()?;
        target_frame_rate.validate()?;
        validate_sample_rate(source_sample_rate)?;
        validate_sample_rate(target_sample_rate)?;
        Ok(Self {
            source_frame_rate,
            target_frame_rate,
            source_sample_rate,
            target_sample_rate,
            alignment_mode,
        })
    }

    pub fn resample_position(&self, source_samples: u64) -> u64 {
        if self.source_sample_rate == self.target_sample_rate {
            return source_samples;
        }
        let num = self.target_sample_rate as u128;
        let den = self.source_sample_rate as u128;
        (((source_samples as u128) * num + den / 2) / den) as u64
    }

    pub fn align_sample(&self, source_samples: u64) -> AlignmentDelta {
        let base_samples = self.resample_position(source_samples);
        let (aligned_samples, frame_index) = match self.alignment_mode {
            TimecodeAlignmentMode::ExactSample => {
                let frame = self
                    .target_frame_rate
                    .samples_to_frames(base_samples, self.target_sample_rate);
                (base_samples, frame)
            }
            TimecodeAlignmentMode::NearestFrame => {
                let frame = self
                    .target_frame_rate
                    .samples_to_frames_rounded(base_samples, self.target_sample_rate);
                let aligned = self
                    .target_frame_rate
                    .frames_to_samples(frame, self.target_sample_rate);
                (aligned, frame)
            }
            TimecodeAlignmentMode::FloorFrame => {
                let frame = self
                    .target_frame_rate
                    .samples_to_frames(base_samples, self.target_sample_rate);
                let aligned = self
                    .target_frame_rate
                    .frames_to_samples(frame, self.target_sample_rate);
                (aligned, frame)
            }
            TimecodeAlignmentMode::CeilFrame => {
                let floor_frame = self
                    .target_frame_rate
                    .samples_to_frames(base_samples, self.target_sample_rate);
                let floor_samples = self
                    .target_frame_rate
                    .frames_to_samples(floor_frame, self.target_sample_rate);
                let frame = if floor_samples < base_samples {
                    floor_frame + 1
                } else {
                    floor_frame
                };
                let aligned = self
                    .target_frame_rate
                    .frames_to_samples(frame, self.target_sample_rate);
                (aligned, frame)
            }
            TimecodeAlignmentMode::PullCompensated(pull) => {
                let pulled = pull.apply_to_samples(base_samples);
                let frame = self
                    .target_frame_rate
                    .samples_to_frames_rounded(pulled, self.target_sample_rate);
                (pulled, frame)
            }
        };
        let signed_offset_samples = (aligned_samples as i128 - base_samples as i128) as i64;
        let residual_samples = aligned_samples.abs_diff(base_samples);
        AlignmentDelta {
            original_samples: source_samples,
            aligned_samples,
            signed_offset_samples,
            frame_index,
            residual_samples,
        }
    }

    pub fn convert_duration(&self, source_duration_samples: u64) -> u64 {
        let resampled = self.resample_position(source_duration_samples);
        if let TimecodeAlignmentMode::PullCompensated(pull) = self.alignment_mode {
            pull.apply_to_samples(resampled)
        } else {
            resampled
        }
    }

    pub fn drift_samples_over_span(&self, span_samples: u64) -> i64 {
        let src_fps = self.source_frame_rate.as_f64();
        let tgt_fps = self.target_frame_rate.as_f64();
        if src_fps <= 0.0 || tgt_fps <= 0.0 {
            return 0;
        }
        let target_span = self.resample_position(span_samples) as f64;
        let ratio = tgt_fps / src_fps;
        ((target_span * ratio) - target_span).round() as i64
    }

    pub fn has_rate_mismatch(&self) -> bool {
        !self
            .source_frame_rate
            .same_exact_rate(self.target_frame_rate)
            || self.source_sample_rate != self.target_sample_rate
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
    Custom(u16),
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
            Self::Custom(n) => n,
        }
    }

    pub fn from_channel_count(count: u16) -> Self {
        match count {
            1 => Self::Mono,
            2 => Self::Stereo,
            3 => Self::Lcr,
            4 => Self::Quad,
            6 => Self::Surround51,
            8 => Self::Surround71,
            other => Self::Custom(other),
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Mono => "Mono".to_string(),
            Self::Stereo => "Stereo".to_string(),
            Self::Lcr => "LCR".to_string(),
            Self::Quad => "Quad".to_string(),
            Self::Surround51 => "5.1".to_string(),
            Self::Surround71 => "7.1".to_string(),
            Self::Custom(n) => format!("Custom({n})"),
        }
    }

    pub fn split_mono_labels(self) -> Vec<String> {
        match self {
            Self::Mono => vec!["M".to_string()],
            Self::Stereo => vec!["L".to_string(), "R".to_string()],
            Self::Lcr => vec!["L".to_string(), "C".to_string(), "R".to_string()],
            Self::Quad => vec![
                "L".to_string(),
                "R".to_string(),
                "Ls".to_string(),
                "Rs".to_string(),
            ],
            Self::Surround51 => vec![
                "L".to_string(),
                "R".to_string(),
                "C".to_string(),
                "LFE".to_string(),
                "Ls".to_string(),
                "Rs".to_string(),
            ],
            Self::Surround71 => vec![
                "L".to_string(),
                "R".to_string(),
                "C".to_string(),
                "LFE".to_string(),
                "Ls".to_string(),
                "Rs".to_string(),
                "Lrs".to_string(),
                "Rrs".to_string(),
            ],
            Self::Custom(n) => (1..=n).map(|i| format!("Ch{i}")).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaAsset {
    pub id: String,
    pub file_name: String,
    pub reel_name: String,
    pub uri: String,
    pub sample_rate: u32,
    pub bit_depth: u16,
    pub channel_layout: ChannelLayout,
    pub duration_samples: u64,
    pub start_timecode: Timecode,
    pub checksum_tag: String,
    pub metadata: BTreeMap<String, String>,
}

impl MediaAsset {
    pub fn validate(&self, frame_rate: FrameRate) -> Result<()> {
        validate_sample_rate(self.sample_rate)?;
        validate_bit_depth(self.bit_depth)?;
        self.start_timecode.validate(frame_rate)?;
        if self.id.trim().is_empty() {
            return Err(InterchangeError::DuplicateIdentifier {
                kind: "素材".to_string(),
                id: String::new(),
            });
        }
        if self.channel_layout.channel_count() == 0 {
            return Err(InterchangeError::ChannelCountMismatch {
                track_id: self.id.clone(),
                expected: 1,
                actual: 0,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeShape {
    Linear,
    EqualPower,
    EqualGain,
    SCurve,
    Exponential,
    Logarithmic,
    FastStart,
    SlowStart,
}

impl FadeShape {
    pub fn code(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::EqualPower => "equal_power",
            Self::EqualGain => "equal_gain",
            Self::SCurve => "s_curve",
            Self::Exponential => "exponential",
            Self::Logarithmic => "logarithmic",
            Self::FastStart => "fast_start",
            Self::SlowStart => "slow_start",
        }
    }

    pub fn parse_code(text: &str) -> Self {
        match text.trim().to_ascii_lowercase().as_str() {
            "equal_power" | "eqpower" => Self::EqualPower,
            "equal_gain" | "eqgain" => Self::EqualGain,
            "s_curve" | "scurve" => Self::SCurve,
            "exponential" | "exp" => Self::Exponential,
            "logarithmic" | "log" => Self::Logarithmic,
            "fast_start" => Self::FastStart,
            "slow_start" => Self::SlowStart,
            _ => Self::Linear,
        }
    }

    pub fn edl_code(self) -> &'static str {
        match self {
            Self::Linear | Self::EqualPower | Self::EqualGain | Self::SCurve => "D",
            Self::Exponential | Self::Logarithmic | Self::FastStart | Self::SlowStart => "D",
        }
    }

    pub fn aaf_effect_name(self) -> &'static str {
        match self {
            Self::Linear => "AudioDissolve:Linear",
            Self::EqualPower => "AudioDissolve:EqualPower",
            Self::EqualGain => "AudioDissolve:EqualGain",
            Self::SCurve => "AudioDissolve:SCurve",
            Self::Exponential => "AudioDissolve:Exponential",
            Self::Logarithmic => "AudioDissolve:Logarithmic",
            Self::FastStart => "AudioDissolve:FastStart",
            Self::SlowStart => "AudioDissolve:SlowStart",
        }
    }

    pub fn omf_curve_id(self) -> &'static str {
        match self {
            Self::Linear => "OMF_FADE_LINEAR",
            Self::EqualPower => "OMF_FADE_EQUAL_POWER",
            Self::EqualGain => "OMF_FADE_EQUAL_GAIN",
            Self::SCurve
            | Self::Exponential
            | Self::Logarithmic
            | Self::FastStart
            | Self::SlowStart => "OMF_FADE_EQUAL_POWER",
        }
    }

    pub fn is_lossy_in(self, format: InterchangeFormat) -> bool {
        match format {
            InterchangeFormat::Aaf => false,
            InterchangeFormat::Omf2 => {
                !matches!(self, Self::Linear | Self::EqualPower | Self::EqualGain)
            }
            InterchangeFormat::Cmx3600Edl => !matches!(self, Self::Linear),
        }
    }

    pub fn fallback_for(self, format: InterchangeFormat) -> Self {
        match format {
            InterchangeFormat::Aaf => self,
            InterchangeFormat::Omf2 => {
                if self.is_lossy_in(format) {
                    Self::EqualPower
                } else {
                    self
                }
            }
            InterchangeFormat::Cmx3600Edl => Self::Linear,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipFade {
    pub duration_samples: u64,
    pub shape: FadeShape,
    pub curvature: f64,
}

impl ClipFade {
    pub fn linear(duration_samples: u64) -> Self {
        Self {
            duration_samples,
            shape: FadeShape::Linear,
            curvature: 0.0,
        }
    }

    pub fn equal_power(duration_samples: u64) -> Self {
        Self {
            duration_samples,
            shape: FadeShape::EqualPower,
            curvature: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipGainEnvelope {
    pub static_gain_db: f64,
    pub inverted_polarity: bool,
    pub muted: bool,
}

impl Default for ClipGainEnvelope {
    fn default() -> Self {
        Self {
            static_gain_db: 0.0,
            inverted_polarity: false,
            muted: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineClip {
    pub id: String,
    pub name: String,
    pub asset_id: String,
    pub track_id: String,
    pub record_in_samples: u64,
    pub record_out_samples: u64,
    pub source_in_samples: u64,
    pub source_out_samples: u64,
    pub channel_index: u16,
    pub fade_in: Option<ClipFade>,
    pub fade_out: Option<ClipFade>,
    pub gain: ClipGainEnvelope,
    pub speed_ratio: f64,
    pub locked: bool,
    pub tags: BTreeSet<String>,
    pub notes: BTreeMap<String, String>,
}

impl TimelineClip {
    pub fn record_duration_samples(&self) -> u64 {
        self.record_out_samples
            .saturating_sub(self.record_in_samples)
    }

    pub fn source_duration_samples(&self) -> u64 {
        self.source_out_samples
            .saturating_sub(self.source_in_samples)
    }

    pub fn has_speed_change(&self) -> bool {
        (self.speed_ratio - 1.0).abs() > 1e-6
    }

    pub fn validate(&self, assets: &BTreeMap<String, MediaAsset>) -> Result<()> {
        if self.record_out_samples <= self.record_in_samples {
            return Err(InterchangeError::InvalidClipBounds {
                clip_id: self.id.clone(),
                start: self.record_in_samples,
                end: self.record_out_samples,
            });
        }
        if self.source_out_samples <= self.source_in_samples {
            return Err(InterchangeError::InvalidClipBounds {
                clip_id: self.id.clone(),
                start: self.source_in_samples,
                end: self.source_out_samples,
            });
        }
        let asset =
            assets
                .get(&self.asset_id)
                .ok_or_else(|| InterchangeError::MissingAssetReference {
                    clip_id: self.id.clone(),
                    asset_id: self.asset_id.clone(),
                })?;
        if self.source_out_samples > asset.duration_samples {
            return Err(InterchangeError::InvalidSourceOffset {
                clip_id: self.id.clone(),
                offset: self.source_out_samples,
                source_length: asset.duration_samples,
            });
        }
        let clip_len = self.record_duration_samples();
        if let Some(fade_in) = self.fade_in
            && fade_in.duration_samples > clip_len
        {
            return Err(InterchangeError::InvalidFadeDuration {
                clip_id: self.id.clone(),
                fade_frames: fade_in.duration_samples,
                clip_frames: clip_len,
            });
        }
        if let Some(fade_out) = self.fade_out
            && fade_out.duration_samples > clip_len
        {
            return Err(InterchangeError::InvalidFadeDuration {
                clip_id: self.id.clone(),
                fade_frames: fade_out.duration_samples,
                clip_frames: clip_len,
            });
        }
        if !self.speed_ratio.is_finite() || self.speed_ratio <= 0.0 {
            return Err(InterchangeError::InvalidClipBounds {
                clip_id: self.id.clone(),
                start: self.record_in_samples,
                end: self.record_out_samples,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationParameter {
    VolumeDb,
    Pan,
    Mute,
    SendLevel(u8),
    EqBandGain(u8),
    PluginParam { slot: u8, param_name: String },
}

impl AutomationParameter {
    pub fn code(&self) -> String {
        match self {
            Self::VolumeDb => "volume_db".to_string(),
            Self::Pan => "pan".to_string(),
            Self::Mute => "mute".to_string(),
            Self::SendLevel(idx) => format!("send_{idx}"),
            Self::EqBandGain(idx) => format!("eq_band_{idx}"),
            Self::PluginParam { slot, param_name } => {
                format!("plugin_{slot}_{}", escape_token(param_name))
            }
        }
    }

    pub fn parse_code(text: &str) -> Self {
        let trimmed = text.trim();
        match trimmed {
            "volume_db" => Self::VolumeDb,
            "pan" => Self::Pan,
            "mute" => Self::Mute,
            other => {
                if let Some(rest) = other.strip_prefix("send_")
                    && let Ok(idx) = rest.parse::<u8>()
                {
                    return Self::SendLevel(idx);
                }
                if let Some(rest) = other.strip_prefix("eq_band_")
                    && let Ok(idx) = rest.parse::<u8>()
                {
                    return Self::EqBandGain(idx);
                }
                if let Some(rest) = other.strip_prefix("plugin_")
                    && let Some((slot_str, name)) = rest.split_once('_')
                    && let Ok(slot) = slot_str.parse::<u8>()
                {
                    return Self::PluginParam {
                        slot,
                        param_name: unescape_token(name),
                    };
                }
                Self::VolumeDb
            }
        }
    }

    pub fn is_supported_in(&self, format: InterchangeFormat) -> bool {
        match format {
            InterchangeFormat::Aaf => true,
            InterchangeFormat::Omf2 => matches!(self, Self::VolumeDb | Self::Pan | Self::Mute),
            InterchangeFormat::Cmx3600Edl => matches!(self, Self::VolumeDb),
        }
    }

    pub fn value_range(&self) -> (f64, f64) {
        match self {
            Self::VolumeDb | Self::SendLevel(_) => (MIN_GAIN_DB, MAX_GAIN_DB),
            Self::Pan => (-1.0, 1.0),
            Self::Mute => (0.0, 1.0),
            Self::EqBandGain(_) => (-24.0, 24.0),
            Self::PluginParam { .. } => (0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationCurveType {
    Linear,
    Step,
    Bezier,
    Exponential,
    Logarithmic,
}

impl AutomationCurveType {
    pub fn code(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Step => "step",
            Self::Bezier => "bezier",
            Self::Exponential => "exponential",
            Self::Logarithmic => "logarithmic",
        }
    }

    pub fn parse_code(text: &str) -> Self {
        match text.trim().to_ascii_lowercase().as_str() {
            "step" => Self::Step,
            "bezier" => Self::Bezier,
            "exponential" => Self::Exponential,
            "logarithmic" => Self::Logarithmic,
            _ => Self::Linear,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub position_samples: u64,
    pub value: f64,
    pub curve_to_next: AutomationCurveType,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLane {
    pub id: String,
    pub parameter: AutomationParameter,
    pub enabled: bool,
    pub points: Vec<AutomationPoint>,
}

impl AutomationLane {
    pub fn validate(&self, track_id: &str) -> Result<()> {
        let (min_v, max_v) = self.parameter.value_range();
        let mut prev_pos: Option<u64> = None;
        for pt in &self.points {
            if !pt.value.is_finite() || pt.value < min_v || pt.value > max_v {
                return Err(InterchangeError::InvalidAutomationPoint {
                    track_id: track_id.to_string(),
                    position: pt.position_samples,
                    value: format!("{:.3}", pt.value),
                });
            }
            if let Some(prev) = prev_pos
                && pt.position_samples < prev
            {
                return Err(InterchangeError::InvalidAutomationPoint {
                    track_id: track_id.to_string(),
                    position: pt.position_samples,
                    value: "控制点未按时间顺序排列".to_string(),
                });
            }
            prev_pos = Some(pt.position_samples);
        }
        Ok(())
    }

    pub fn sample_at(&self, position_samples: u64) -> Option<f64> {
        if self.points.is_empty() {
            return None;
        }
        if position_samples <= self.points[0].position_samples {
            return Some(self.points[0].value);
        }
        let last = self.points.last()?;
        if position_samples >= last.position_samples {
            return Some(last.value);
        }
        for pair in self.points.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if position_samples >= a.position_samples && position_samples <= b.position_samples {
                if b.position_samples == a.position_samples {
                    return Some(b.value);
                }
                if a.curve_to_next == AutomationCurveType::Step {
                    return Some(a.value);
                }
                let t = (position_samples - a.position_samples) as f64
                    / (b.position_samples - a.position_samples) as f64;
                let shaped = match a.curve_to_next {
                    AutomationCurveType::Linear => t,
                    AutomationCurveType::Step => 0.0,
                    AutomationCurveType::Bezier => t * t * (3.0 - 2.0 * t),
                    AutomationCurveType::Exponential => t * t,
                    AutomationCurveType::Logarithmic => t.sqrt(),
                };
                return Some(a.value + (b.value - a.value) * shaped);
            }
        }
        Some(last.value)
    }

    pub fn decimate_max_points(&self, max_points: usize) -> Vec<AutomationPoint> {
        if max_points == 0 || self.points.len() <= max_points {
            return self.points.clone();
        }
        if max_points == 1 {
            return vec![self.points[0]];
        }
        let mut out = Vec::with_capacity(max_points);
        let last_idx = self.points.len() - 1;
        for i in 0..max_points {
            let idx = (i * last_idx) / (max_points - 1);
            out.push(self.points[idx]);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineTrack {
    pub id: String,
    pub name: String,
    pub index: usize,
    pub channel_layout: ChannelLayout,
    pub muted: bool,
    pub soloed: bool,
    pub locked: bool,
    pub volume_db: f64,
    pub pan: f64,
    pub clips: Vec<TimelineClip>,
    pub automation: Vec<AutomationLane>,
    pub routing_bus: Option<String>,
    pub metadata: BTreeMap<String, String>,
}

impl TimelineTrack {
    pub fn duration_samples(&self) -> u64 {
        self.clips
            .iter()
            .map(|c| c.record_out_samples)
            .max()
            .unwrap_or(0)
    }

    pub fn detect_overlaps(&self) -> Vec<(String, String, u64)> {
        let mut sorted: Vec<&TimelineClip> = self.clips.iter().collect();
        sorted.sort_by_key(|c| (c.record_in_samples, c.record_out_samples));
        let mut overlaps = Vec::new();
        for pair in sorted.windows(2) {
            let first = pair[0];
            let second = pair[1];
            if second.record_in_samples < first.record_out_samples {
                let overlap = first.record_out_samples - second.record_in_samples;
                overlaps.push((first.id.clone(), second.id.clone(), overlap));
            }
        }
        overlaps
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: String,
    pub name: String,
    pub position_samples: u64,
    pub duration_samples: u64,
    pub color_tag: String,
    pub comment: String,
    pub is_chapter: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterchangeProject {
    pub id: String,
    pub name: String,
    pub sample_rate: u32,
    pub bit_depth: u16,
    pub frame_rate: FrameRate,
    pub start_timecode: Timecode,
    pub pull_mode: PullMode,
    pub assets: BTreeMap<String, MediaAsset>,
    pub tracks: Vec<TimelineTrack>,
    pub markers: Vec<TimelineMarker>,
    pub metadata: BTreeMap<String, String>,
}

impl InterchangeProject {
    pub fn new(
        id: &str,
        name: &str,
        sample_rate: u32,
        bit_depth: u16,
        frame_rate: FrameRate,
    ) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            sample_rate,
            bit_depth,
            frame_rate,
            start_timecode: Timecode::one_hour(frame_rate.is_drop_frame()),
            pull_mode: PullMode::None,
            assets: BTreeMap::new(),
            tracks: Vec::new(),
            markers: Vec::new(),
            metadata: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(InterchangeError::EmptyProjectName);
        }
        validate_sample_rate(self.sample_rate)?;
        validate_bit_depth(self.bit_depth)?;
        self.frame_rate.validate()?;
        self.start_timecode.validate(self.frame_rate)?;

        for asset in self.assets.values() {
            asset.validate(self.frame_rate)?;
        }

        let mut track_ids = BTreeSet::new();
        let mut clip_ids = BTreeSet::new();
        for track in &self.tracks {
            if !track_ids.insert(track.id.clone()) {
                return Err(InterchangeError::DuplicateIdentifier {
                    kind: "轨道".to_string(),
                    id: track.id.clone(),
                });
            }
            if track.channel_layout.channel_count() == 0 {
                return Err(InterchangeError::ChannelCountMismatch {
                    track_id: track.id.clone(),
                    expected: 1,
                    actual: 0,
                });
            }
            for clip in &track.clips {
                if !clip_ids.insert(clip.id.clone()) {
                    return Err(InterchangeError::DuplicateIdentifier {
                        kind: "片段".to_string(),
                        id: clip.id.clone(),
                    });
                }
                if clip.track_id != track.id {
                    return Err(InterchangeError::InvalidTrackReference(
                        clip.track_id.clone(),
                    ));
                }
                clip.validate(&self.assets)?;
            }
            let mut lane_ids = BTreeSet::new();
            for lane in &track.automation {
                if !lane_ids.insert(lane.id.clone()) {
                    return Err(InterchangeError::DuplicateIdentifier {
                        kind: "自动化通道".to_string(),
                        id: lane.id.clone(),
                    });
                }
                lane.validate(&track.id)?;
            }
        }

        let mut marker_ids = BTreeSet::new();
        for marker in &self.markers {
            if !marker_ids.insert(marker.id.clone()) {
                return Err(InterchangeError::DuplicateIdentifier {
                    kind: "标记".to_string(),
                    id: marker.id.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn duration_samples(&self) -> u64 {
        let track_max = self
            .tracks
            .iter()
            .map(|t| t.duration_samples())
            .max()
            .unwrap_or(0);
        let marker_max = self
            .markers
            .iter()
            .map(|m| m.position_samples.saturating_add(m.duration_samples))
            .max()
            .unwrap_or(0);
        track_max.max(marker_max)
    }

    pub fn total_clip_count(&self) -> usize {
        self.tracks.iter().map(|t| t.clips.len()).sum()
    }

    pub fn total_automation_points(&self) -> usize {
        self.tracks
            .iter()
            .flat_map(|t| t.automation.iter())
            .map(|l| l.points.len())
            .sum()
    }

    pub fn referenced_asset_ids(&self) -> BTreeSet<String> {
        self.tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .map(|c| c.asset_id.clone())
            .collect()
    }

    pub fn orphan_asset_ids(&self) -> BTreeSet<String> {
        let referenced = self.referenced_asset_ids();
        self.assets
            .keys()
            .filter(|id| !referenced.contains(*id))
            .cloned()
            .collect()
    }

    pub fn relink_asset_prefix(&mut self, old_prefix: &str, new_prefix: &str) -> usize {
        let mut updated = 0usize;
        for asset in self.assets.values_mut() {
            if let Some(rest) = asset.uri.strip_prefix(old_prefix) {
                asset.uri = format!("{new_prefix}{rest}");
                updated += 1;
            }
        }
        updated
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Degraded,
    Error,
}

impl DiagnosticSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Degraded => "降级",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticCategory {
    FrameRate,
    SampleRate,
    BitDepth,
    FadeCurve,
    Automation,
    ChannelLayout,
    TrackLimit,
    Metadata,
    MediaEmbedding,
    ClipOverlap,
    Timecode,
    ReelName,
    SpeedChange,
    Marker,
    Routing,
}

impl DiagnosticCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::FrameRate => "帧率对齐",
            Self::SampleRate => "采样率",
            Self::BitDepth => "位深",
            Self::FadeCurve => "淡入淡出曲线",
            Self::Automation => "自动化",
            Self::ChannelLayout => "声道布局",
            Self::TrackLimit => "轨道上限",
            Self::Metadata => "元数据",
            Self::MediaEmbedding => "媒体嵌入",
            Self::ClipOverlap => "片段重叠",
            Self::Timecode => "时间码",
            Self::ReelName => "卷标名称",
            Self::SpeedChange => "变速映射",
            Self::Marker => "标记",
            Self::Routing => "总线路由",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatibilityFinding {
    pub severity: DiagnosticSeverity,
    pub category: DiagnosticCategory,
    pub code: String,
    pub target_id: String,
    pub message: String,
    pub fallback_applied: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DegradationSummary {
    pub total_findings: usize,
    pub info_count: usize,
    pub warning_count: usize,
    pub degraded_count: usize,
    pub error_count: usize,
    pub dropped_automation_lanes: usize,
    pub downgraded_fades: usize,
    pub split_tracks: usize,
    pub truncated_names: usize,
    pub frame_aligned_clips: usize,
    pub compatibility_score: f64,
    pub lossless: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompatibilityReport {
    pub project_name: String,
    pub format: InterchangeFormat,
    pub direction: InterchangeDirection,
    pub target_profile: TargetDawProfile,
    pub source_frame_rate: FrameRate,
    pub target_frame_rate: FrameRate,
    pub findings: Vec<CompatibilityFinding>,
    pub summary: DegradationSummary,
}

impl CompatibilityReport {
    pub fn new(
        project_name: &str,
        format: InterchangeFormat,
        direction: InterchangeDirection,
        target_profile: TargetDawProfile,
        source_frame_rate: FrameRate,
        target_frame_rate: FrameRate,
    ) -> Self {
        Self {
            project_name: project_name.to_string(),
            format,
            direction,
            target_profile,
            source_frame_rate,
            target_frame_rate,
            findings: Vec::new(),
            summary: DegradationSummary {
                total_findings: 0,
                info_count: 0,
                warning_count: 0,
                degraded_count: 0,
                error_count: 0,
                dropped_automation_lanes: 0,
                downgraded_fades: 0,
                split_tracks: 0,
                truncated_names: 0,
                frame_aligned_clips: 0,
                compatibility_score: 100.0,
                lossless: true,
            },
        }
    }

    pub fn push_finding(
        &mut self,
        severity: DiagnosticSeverity,
        category: DiagnosticCategory,
        code: &str,
        target_id: &str,
        message: String,
        fallback_applied: Option<String>,
    ) {
        self.findings.push(CompatibilityFinding {
            severity,
            category,
            code: code.to_string(),
            target_id: target_id.to_string(),
            message,
            fallback_applied,
        });
    }

    pub fn finalize(&mut self) {
        let mut info_count = 0usize;
        let mut warning_count = 0usize;
        let mut degraded_count = 0usize;
        let mut error_count = 0usize;
        for f in &self.findings {
            match f.severity {
                DiagnosticSeverity::Info => info_count += 1,
                DiagnosticSeverity::Warning => warning_count += 1,
                DiagnosticSeverity::Degraded => degraded_count += 1,
                DiagnosticSeverity::Error => error_count += 1,
            }
        }
        let penalty = (warning_count as f64) * 2.5
            + (degraded_count as f64) * 6.0
            + (error_count as f64) * 20.0;
        let score = (100.0 - penalty).clamp(0.0, 100.0);
        let lossless = warning_count == 0 && degraded_count == 0 && error_count == 0;
        self.summary.total_findings = self.findings.len();
        self.summary.info_count = info_count;
        self.summary.warning_count = warning_count;
        self.summary.degraded_count = degraded_count;
        self.summary.error_count = error_count;
        self.summary.compatibility_score = score;
        self.summary.lossless = lossless;
    }

    pub fn is_exportable(&self) -> bool {
        self.summary.error_count == 0
    }

    pub fn is_lossless(&self) -> bool {
        self.summary.lossless
    }

    pub fn findings_by_severity(&self, severity: DiagnosticSeverity) -> Vec<&CompatibilityFinding> {
        self.findings
            .iter()
            .filter(|f| f.severity == severity)
            .collect()
    }

    pub fn findings_by_category(&self, category: DiagnosticCategory) -> Vec<&CompatibilityFinding> {
        self.findings
            .iter()
            .filter(|f| f.category == category)
            .collect()
    }

    pub fn format_chinese_summary(&self) -> String {
        format!(
            "工程 {} [{} / {} / 目标 {}]：评分 {:.1}/100，{}（提示 {}、警告 {}、降级 {}、错误 {}），帧对齐片段 {}，降级淡变 {}，丢弃自动化 {}，拆分轨道 {}。",
            self.project_name,
            self.format.label(),
            self.direction.label(),
            self.target_profile.label(),
            self.summary.compatibility_score,
            if self.summary.lossless {
                "无损兼容"
            } else {
                "存在兼容降级"
            },
            self.summary.info_count,
            self.summary.warning_count,
            self.summary.degraded_count,
            self.summary.error_count,
            self.summary.frame_aligned_clips,
            self.summary.downgraded_fades,
            self.summary.dropped_automation_lanes,
            self.summary.split_tracks,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportOptions {
    pub format: InterchangeFormat,
    pub embedding_mode: MediaEmbeddingMode,
    pub target_profile: TargetDawProfile,
    pub target_frame_rate: FrameRate,
    pub target_sample_rate: u32,
    pub target_bit_depth: u16,
    pub alignment_mode: TimecodeAlignmentMode,
    pub split_multichannel_to_mono: bool,
    pub include_automation: bool,
    pub include_fades: bool,
    pub include_markers: bool,
    pub handle_length_samples: u64,
    pub max_automation_points_per_lane: usize,
    pub fallback_reel_prefix: String,
}

impl ExportOptions {
    pub fn default_for(format: InterchangeFormat, frame_rate: FrameRate, sample_rate: u32) -> Self {
        let caps = format.capabilities();
        let embedding_mode = if caps.supports_embedded_media {
            MediaEmbeddingMode::Consolidated
        } else {
            MediaEmbeddingMode::Referenced
        };
        let alignment_mode = match format {
            InterchangeFormat::Cmx3600Edl => TimecodeAlignmentMode::NearestFrame,
            InterchangeFormat::Omf2 | InterchangeFormat::Aaf => TimecodeAlignmentMode::ExactSample,
        };
        Self {
            format,
            embedding_mode,
            target_profile: TargetDawProfile::GenericStandard,
            target_frame_rate: frame_rate,
            target_sample_rate: sample_rate,
            target_bit_depth: 24,
            alignment_mode,
            split_multichannel_to_mono: !caps.supports_stereo_interleaved,
            include_automation: true,
            include_fades: true,
            include_markers: true,
            handle_length_samples: DEFAULT_HANDLE_SAMPLES,
            max_automation_points_per_lane: 256,
            fallback_reel_prefix: "REEL".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOptions {
    pub expected_frame_rate: Option<FrameRate>,
    pub target_sample_rate: Option<u32>,
    pub alignment_mode: TimecodeAlignmentMode,
    pub relink_search_prefixes: Vec<String>,
    pub auto_create_missing_tracks: bool,
    pub preserve_unmapped_metadata: bool,
    pub strict_mode: bool,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            expected_frame_rate: None,
            target_sample_rate: None,
            alignment_mode: TimecodeAlignmentMode::ExactSample,
            relink_search_prefixes: Vec::new(),
            auto_create_missing_tracks: true,
            preserve_unmapped_metadata: true,
            strict_mode: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MappedTrackPlan {
    pub project_name: String,
    pub format: InterchangeFormat,
    pub sample_rate: u32,
    pub bit_depth: u16,
    pub frame_rate: FrameRate,
    pub start_timecode: Timecode,
    pub pull_mode: PullMode,
    pub assets: BTreeMap<String, MediaAsset>,
    pub tracks: Vec<TimelineTrack>,
    pub markers: Vec<TimelineMarker>,
    pub report: CompatibilityReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportBundle {
    pub format: InterchangeFormat,
    pub filename_suggestion: String,
    pub payload: String,
    pub manifest_entries: BTreeMap<String, String>,
    pub report: CompatibilityReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportResult {
    pub project: InterchangeProject,
    pub report: CompatibilityReport,
    pub unmapped_lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoundTripReport {
    pub format: InterchangeFormat,
    pub export_report: CompatibilityReport,
    pub import_report: CompatibilityReport,
    pub track_count_delta: i64,
    pub clip_count_delta: i64,
    pub marker_count_delta: i64,
    pub max_clip_position_drift_samples: u64,
    pub exact_timeline_match: bool,
}

pub struct InterchangeSpecEngine;

impl InterchangeSpecEngine {
    pub fn plan_export(
        project: &InterchangeProject,
        options: &ExportOptions,
    ) -> Result<MappedTrackPlan> {
        project.validate()?;
        options.target_frame_rate.validate()?;
        validate_sample_rate(options.target_sample_rate)?;
        validate_bit_depth(options.target_bit_depth)?;

        let caps = options.format.capabilities();
        let converter = FrameRateConverter::new(
            project.frame_rate,
            options.target_frame_rate,
            project.sample_rate,
            options.target_sample_rate,
            options.alignment_mode,
        )?;

        let mut report = CompatibilityReport::new(
            &project.name,
            options.format,
            InterchangeDirection::Export,
            options.target_profile,
            project.frame_rate,
            options.target_frame_rate,
        );

        if options.embedding_mode != MediaEmbeddingMode::Referenced && !caps.supports_embedded_media
        {
            report.push_finding(
                DiagnosticSeverity::Degraded,
                DiagnosticCategory::MediaEmbedding,
                "EMBED_UNSUPPORTED",
                &project.id,
                format!(
                    "{} 不支持 {}，已降级为外部引用",
                    options.format.label(),
                    options.embedding_mode.label()
                ),
                Some(MediaEmbeddingMode::Referenced.label().to_string()),
            );
        }

        if !project
            .frame_rate
            .same_exact_rate(options.target_frame_rate)
        {
            let drift = converter.drift_samples_over_span(project.duration_samples());
            report.push_finding(
                DiagnosticSeverity::Warning,
                DiagnosticCategory::FrameRate,
                "FPS_CONVERTED",
                &project.id,
                format!(
                    "工程帧率已从 {} 转换至 {}，总时长理论漂移 {} 采样点",
                    project.frame_rate.label(),
                    options.target_frame_rate.label(),
                    drift
                ),
                Some(options.alignment_mode.label().to_string()),
            );
        }

        if project.sample_rate != options.target_sample_rate {
            report.push_finding(
                DiagnosticSeverity::Warning,
                DiagnosticCategory::SampleRate,
                "SR_CONVERTED",
                &project.id,
                format!(
                    "工程采样率将从 {} Hz 转换至 {} Hz",
                    project.sample_rate, options.target_sample_rate
                ),
                Some(format!("{} Hz", options.target_sample_rate)),
            );
        }

        if project.bit_depth != options.target_bit_depth {
            report.push_finding(
                DiagnosticSeverity::Info,
                DiagnosticCategory::BitDepth,
                "BIT_DEPTH_CHANGED",
                &project.id,
                format!(
                    "导出位深从 {} bit 调整为 {} bit",
                    project.bit_depth, options.target_bit_depth
                ),
                Some(format!("{} bit", options.target_bit_depth)),
            );
        }

        let orphans = project.orphan_asset_ids();
        if !orphans.is_empty() {
            report.push_finding(
                DiagnosticSeverity::Info,
                DiagnosticCategory::Metadata,
                "ORPHAN_ASSETS",
                &project.id,
                format!(
                    "检测到 {} 个未被引用的孤立素材，导出清单将保留记录",
                    orphans.len()
                ),
                None,
            );
        }

        let mut mapped_assets = BTreeMap::new();
        for (id, asset) in &project.assets {
            let mut next_asset = asset.clone();
            let max_reel = caps.max_reel_name_len;
            let sanitized = sanitize_reel_name(
                if next_asset.reel_name.trim().is_empty() {
                    &options.fallback_reel_prefix
                } else {
                    &next_asset.reel_name
                },
                max_reel,
            );
            if sanitized != next_asset.reel_name {
                report.summary.truncated_names += 1;
                report.push_finding(
                    DiagnosticSeverity::Warning,
                    DiagnosticCategory::ReelName,
                    "REEL_SANITIZED",
                    id,
                    format!("素材卷标 {} 已规范化为 {}", next_asset.reel_name, sanitized),
                    Some(sanitized.clone()),
                );
                next_asset.reel_name = sanitized;
            }
            next_asset.sample_rate = options.target_sample_rate;
            next_asset.bit_depth = options.target_bit_depth;
            next_asset.duration_samples = converter.convert_duration(asset.duration_samples);
            mapped_assets.insert(id.clone(), next_asset);
        }

        let should_split_mono = options.split_multichannel_to_mono
            || options.target_profile.prefers_split_mono()
            || !caps.supports_stereo_interleaved;

        let mut mapped_tracks = Vec::new();
        let max_name_len = options.target_profile.max_track_name_len();

        for track in &project.tracks {
            if track.routing_bus.is_some() && options.format != InterchangeFormat::Aaf {
                report.push_finding(
                    DiagnosticSeverity::Degraded,
                    DiagnosticCategory::Routing,
                    "ROUTING_DROPPED",
                    &track.id,
                    format!(
                        "{} 不支持总线路由，轨道 {} 的总线配置将丢失",
                        options.format.label(),
                        track.name
                    ),
                    None,
                );
            }

            let overlaps = track.detect_overlaps();
            for (c1, c2, overlap_len) in overlaps {
                report.push_finding(
                    DiagnosticSeverity::Warning,
                    DiagnosticCategory::ClipOverlap,
                    "CLIP_OVERLAP",
                    &track.id,
                    format!(
                        "轨道 {} 上片段 {} 与 {} 重叠 {} 采样点",
                        track.name, c1, c2, overlap_len
                    ),
                    None,
                );
            }

            let channels = track.channel_layout.channel_count();
            let split_this = channels > 1
                && (should_split_mono || (channels > 2 && !caps.supports_multichannel));

            if split_this {
                let labels = track.channel_layout.split_mono_labels();
                report.summary.split_tracks += 1;
                report.push_finding(
                    DiagnosticSeverity::Warning,
                    DiagnosticCategory::ChannelLayout,
                    "MULTICHANNEL_SPLIT",
                    &track.id,
                    format!(
                        "轨道 {} ({}) 已拆分为 {} 条单声道轨道以适配 {} / {}",
                        track.name,
                        track.channel_layout.label(),
                        labels.len(),
                        options.format.label(),
                        options.target_profile.label()
                    ),
                    Some(format!("{} 条 Mono", labels.len())),
                );
                for (ch_idx, ch_label) in labels.iter().enumerate() {
                    let sub_id = format!("{}_{}", track.id, ch_label);
                    let raw_name = format!("{}_{}", track.name, ch_label);
                    let truncated = truncate_name(&raw_name, max_name_len);
                    if truncated != raw_name {
                        report.summary.truncated_names += 1;
                    }
                    let mut sub_track = transform_track(
                        track,
                        &sub_id,
                        &truncated,
                        ChannelLayout::Mono,
                        ch_idx as u16,
                        &converter,
                        options,
                        caps,
                        &mut report,
                    );
                    sub_track.index = mapped_tracks.len();
                    mapped_tracks.push(sub_track);
                }
            } else {
                let truncated = truncate_name(&track.name, max_name_len);
                if truncated != track.name {
                    report.summary.truncated_names += 1;
                    report.push_finding(
                        DiagnosticSeverity::Info,
                        DiagnosticCategory::Metadata,
                        "TRACK_NAME_TRUNCATED",
                        &track.id,
                        format!(
                            "轨道名 {} 已截断为 {} 以符合 {} 限制",
                            track.name,
                            truncated,
                            options.target_profile.label()
                        ),
                        Some(truncated.clone()),
                    );
                }
                let mut next_track = transform_track(
                    track,
                    &track.id,
                    &truncated,
                    track.channel_layout,
                    0,
                    &converter,
                    options,
                    caps,
                    &mut report,
                );
                next_track.index = mapped_tracks.len();
                mapped_tracks.push(next_track);
            }
        }

        if mapped_tracks.len() > caps.max_audio_tracks {
            report.push_finding(
                DiagnosticSeverity::Error,
                DiagnosticCategory::TrackLimit,
                "TRACK_LIMIT_EXCEEDED",
                &project.id,
                format!(
                    "映射后轨道数 {} 超过 {} 的上限 {}",
                    mapped_tracks.len(),
                    options.format.label(),
                    caps.max_audio_tracks
                ),
                None,
            );
        }

        let mut mapped_markers = Vec::new();
        if options.include_markers {
            if !caps.supports_markers && !project.markers.is_empty() {
                report.push_finding(
                    DiagnosticSeverity::Degraded,
                    DiagnosticCategory::Marker,
                    "MARKERS_DROPPED",
                    &project.id,
                    format!(
                        "{} 不支持时间线标记，已忽略 {} 个标记",
                        options.format.label(),
                        project.markers.len()
                    ),
                    None,
                );
            } else {
                for marker in &project.markers {
                    let mut m = marker.clone();
                    m.position_samples = converter
                        .align_sample(marker.position_samples)
                        .aligned_samples;
                    m.duration_samples = converter.convert_duration(marker.duration_samples);
                    mapped_markers.push(m);
                }
            }
        }

        let start_samples = project
            .start_timecode
            .to_samples(project.frame_rate, project.sample_rate);
        let mapped_start_tc = Timecode::from_samples(
            converter.resample_position(start_samples),
            options.target_frame_rate,
            options.target_sample_rate,
        );

        report.finalize();

        Ok(MappedTrackPlan {
            project_name: project.name.clone(),
            format: options.format,
            sample_rate: options.target_sample_rate,
            bit_depth: options.target_bit_depth,
            frame_rate: options.target_frame_rate,
            start_timecode: mapped_start_tc,
            pull_mode: project.pull_mode,
            assets: mapped_assets,
            tracks: mapped_tracks,
            markers: mapped_markers,
            report,
        })
    }

    pub fn analyze_compatibility(
        project: &InterchangeProject,
        options: &ExportOptions,
    ) -> Result<CompatibilityReport> {
        let plan = Self::plan_export(project, options)?;
        Ok(plan.report)
    }

    pub fn export_project(
        project: &InterchangeProject,
        options: &ExportOptions,
    ) -> Result<ExportBundle> {
        let plan = Self::plan_export(project, options)?;
        if !plan.report.is_exportable() {
            return Err(InterchangeError::TrackLimitExceeded {
                format: options.format,
                count: plan.tracks.len(),
                limit: options.format.capabilities().max_audio_tracks,
            });
        }
        let payload = match options.format {
            InterchangeFormat::Cmx3600Edl => serialize_cmx3600_edl(&plan),
            InterchangeFormat::Omf2 => serialize_omf_spec(&plan),
            InterchangeFormat::Aaf => serialize_aaf_spec(&plan, &project.metadata),
        };
        let digest = fnv1a_checksum_hex(payload.as_bytes());
        let mut manifest_entries = BTreeMap::new();
        manifest_entries.insert("format".to_string(), options.format.label().to_string());
        manifest_entries.insert("frame_rate".to_string(), plan.frame_rate.label());
        manifest_entries.insert("sample_rate".to_string(), plan.sample_rate.to_string());
        manifest_entries.insert("bit_depth".to_string(), plan.bit_depth.to_string());
        manifest_entries.insert("track_count".to_string(), plan.tracks.len().to_string());
        manifest_entries.insert(
            "clip_count".to_string(),
            plan.tracks
                .iter()
                .map(|t| t.clips.len())
                .sum::<usize>()
                .to_string(),
        );
        manifest_entries.insert("checksum_fnv1a64".to_string(), digest);

        let filename_suggestion = format!(
            "{}.{}",
            sanitize_filename(&project.name),
            options.format.extension()
        );

        Ok(ExportBundle {
            format: options.format,
            filename_suggestion,
            payload,
            manifest_entries,
            report: plan.report,
        })
    }

    pub fn import_project(
        format: InterchangeFormat,
        payload: &str,
        options: &ImportOptions,
    ) -> Result<ImportResult> {
        if payload.trim().is_empty() {
            return Err(InterchangeError::ParseError {
                format,
                line: 0,
                detail: "输入内容为空".to_string(),
            });
        }
        let (mut project, mut report, unmapped_lines) = match format {
            InterchangeFormat::Cmx3600Edl => parse_cmx3600_edl(payload, options)?,
            InterchangeFormat::Omf2 => parse_omf_spec(payload, options)?,
            InterchangeFormat::Aaf => parse_aaf_spec(payload, options)?,
        };

        if let Some(target_rate) = options.target_sample_rate
            && target_rate != project.sample_rate
        {
            validate_sample_rate(target_rate)?;
            let src_fr = project.frame_rate;
            let dst_fr = options.expected_frame_rate.unwrap_or(src_fr);
            let conv = FrameRateConverter::new(
                src_fr,
                dst_fr,
                project.sample_rate,
                target_rate,
                options.alignment_mode,
            )?;
            for asset in project.assets.values_mut() {
                asset.sample_rate = target_rate;
                asset.duration_samples = conv.convert_duration(asset.duration_samples);
            }
            for track in &mut project.tracks {
                for clip in &mut track.clips {
                    clip.record_in_samples =
                        conv.align_sample(clip.record_in_samples).aligned_samples;
                    clip.record_out_samples =
                        conv.align_sample(clip.record_out_samples).aligned_samples;
                    clip.source_in_samples = conv.resample_position(clip.source_in_samples);
                    clip.source_out_samples = conv.resample_position(clip.source_out_samples);
                }
                for lane in &mut track.automation {
                    for pt in &mut lane.points {
                        pt.position_samples = conv.resample_position(pt.position_samples);
                    }
                }
            }
            for marker in &mut project.markers {
                marker.position_samples =
                    conv.align_sample(marker.position_samples).aligned_samples;
                marker.duration_samples = conv.convert_duration(marker.duration_samples);
            }
            report.push_finding(
                DiagnosticSeverity::Warning,
                DiagnosticCategory::SampleRate,
                "IMPORT_SR_CONVERTED",
                &project.id,
                format!(
                    "导入时采样率已从 {} Hz 转换至 {} Hz",
                    project.sample_rate, target_rate
                ),
                Some(format!("{target_rate} Hz")),
            );
            project.sample_rate = target_rate;
            project.frame_rate = dst_fr;
        }

        if !options.relink_search_prefixes.is_empty() {
            let prefix = &options.relink_search_prefixes[0];
            for asset in project.assets.values_mut() {
                if asset.uri.is_empty() || asset.uri.starts_with("missing:") {
                    asset.uri = format!("{prefix}/{}", asset.file_name);
                    report.push_finding(
                        DiagnosticSeverity::Info,
                        DiagnosticCategory::MediaEmbedding,
                        "ASSET_RELINKED",
                        &asset.id,
                        format!("素材 {} 已重链接至 {}", asset.file_name, asset.uri),
                        Some(asset.uri.clone()),
                    );
                }
            }
        }

        if options.strict_mode && !unmapped_lines.is_empty() {
            return Err(InterchangeError::ParseError {
                format,
                line: 0,
                detail: format!("严格模式下存在 {} 行未映射内容", unmapped_lines.len()),
            });
        }

        report.finalize();
        Ok(ImportResult {
            project,
            report,
            unmapped_lines,
        })
    }

    pub fn round_trip_check(
        project: &InterchangeProject,
        export_options: &ExportOptions,
        import_options: &ImportOptions,
    ) -> Result<RoundTripReport> {
        let bundle = Self::export_project(project, export_options)?;
        let imported =
            Self::import_project(export_options.format, &bundle.payload, import_options)?;

        let orig_clips: BTreeMap<String, &TimelineClip> = project
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .map(|c| (c.id.clone(), c))
            .collect();
        let mut max_drift = 0u64;
        for track in &imported.project.tracks {
            for clip in &track.clips {
                if let Some(orig) = orig_clips.get(&clip.id) {
                    let drift = clip.record_in_samples.abs_diff(orig.record_in_samples);
                    if drift > max_drift {
                        max_drift = drift;
                    }
                }
            }
        }

        let track_count_delta = imported.project.tracks.len() as i64 - project.tracks.len() as i64;
        let clip_count_delta =
            imported.project.total_clip_count() as i64 - project.total_clip_count() as i64;
        let marker_count_delta =
            imported.project.markers.len() as i64 - project.markers.len() as i64;
        let exact_timeline_match =
            track_count_delta == 0 && clip_count_delta == 0 && max_drift == 0;

        Ok(RoundTripReport {
            format: export_options.format,
            export_report: bundle.report,
            import_report: imported.report,
            track_count_delta,
            clip_count_delta,
            marker_count_delta,
            max_clip_position_drift_samples: max_drift,
            exact_timeline_match,
        })
    }

    pub fn detect_format_from_payload(payload: &str) -> Option<InterchangeFormat> {
        for line in payload.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.starts_with("AAF_HEADER") {
                return Some(InterchangeFormat::Aaf);
            }
            if trimmed.starts_with("OMF2_HEADER") {
                return Some(InterchangeFormat::Omf2);
            }
            if trimmed.starts_with("TITLE:") || trimmed.starts_with("FCM:") {
                return Some(InterchangeFormat::Cmx3600Edl);
            }
        }
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn transform_track(
    source: &TimelineTrack,
    new_id: &str,
    new_name: &str,
    layout: ChannelLayout,
    channel_index: u16,
    converter: &FrameRateConverter,
    options: &ExportOptions,
    caps: FormatCapabilities,
    report: &mut CompatibilityReport,
) -> TimelineTrack {
    let mut next_clips = Vec::with_capacity(source.clips.len());
    for clip in &source.clips {
        let mut c = clip.clone();
        c.track_id = new_id.to_string();
        c.channel_index = channel_index;

        let in_delta = converter.align_sample(clip.record_in_samples);
        let out_delta = converter.align_sample(clip.record_out_samples);
        if in_delta.residual_samples > 0 || out_delta.residual_samples > 0 {
            report.summary.frame_aligned_clips += 1;
        }
        c.record_in_samples = in_delta.aligned_samples;
        c.record_out_samples = out_delta
            .aligned_samples
            .max(c.record_in_samples.saturating_add(1));
        c.source_in_samples = converter.resample_position(clip.source_in_samples);
        c.source_out_samples = converter
            .resample_position(clip.source_out_samples)
            .max(c.source_in_samples.saturating_add(1));

        if c.has_speed_change() && !caps.supports_speed_changes {
            report.push_finding(
                DiagnosticSeverity::Degraded,
                DiagnosticCategory::SpeedChange,
                "SPEED_UNSUPPORTED",
                &c.id,
                format!(
                    "{} 不支持片段变速 ({:.3}x)，已重置为 1.0x",
                    options.format.label(),
                    c.speed_ratio
                ),
                Some("1.0x".to_string()),
            );
            c.speed_ratio = 1.0;
        }

        if !caps.supports_clip_gain
            && (c.gain.static_gain_db.abs() > 1e-4 || c.gain.inverted_polarity)
        {
            report.push_finding(
                DiagnosticSeverity::Degraded,
                DiagnosticCategory::Automation,
                "CLIP_GAIN_DROPPED",
                &c.id,
                format!(
                    "{} 不支持片段增益/反相，片段 {} 的增益将被忽略",
                    options.format.label(),
                    c.name
                ),
                None,
            );
            c.gain = ClipGainEnvelope::default();
        }

        if options.include_fades {
            if let Some(fade_in) = c.fade_in {
                let dur = converter.convert_duration(fade_in.duration_samples);
                let shape = if fade_in.shape.is_lossy_in(options.format) {
                    let fb = fade_in.shape.fallback_for(options.format);
                    report.summary.downgraded_fades += 1;
                    report.push_finding(
                        DiagnosticSeverity::Degraded,
                        DiagnosticCategory::FadeCurve,
                        "FADE_IN_DOWNGRADED",
                        &c.id,
                        format!(
                            "片段 {} 淡入曲线 {} 在 {} 中已降级为 {}",
                            c.name,
                            fade_in.shape.code(),
                            options.format.label(),
                            fb.code()
                        ),
                        Some(fb.code().to_string()),
                    );
                    fb
                } else {
                    fade_in.shape
                };
                c.fade_in = Some(ClipFade {
                    duration_samples: dur.min(c.record_duration_samples()),
                    shape,
                    curvature: fade_in.curvature,
                });
            }
            if let Some(fade_out) = c.fade_out {
                let dur = converter.convert_duration(fade_out.duration_samples);
                let shape = if fade_out.shape.is_lossy_in(options.format) {
                    let fb = fade_out.shape.fallback_for(options.format);
                    report.summary.downgraded_fades += 1;
                    report.push_finding(
                        DiagnosticSeverity::Degraded,
                        DiagnosticCategory::FadeCurve,
                        "FADE_OUT_DOWNGRADED",
                        &c.id,
                        format!(
                            "片段 {} 淡出曲线 {} 在 {} 中已降级为 {}",
                            c.name,
                            fade_out.shape.code(),
                            options.format.label(),
                            fb.code()
                        ),
                        Some(fb.code().to_string()),
                    );
                    fb
                } else {
                    fade_out.shape
                };
                c.fade_out = Some(ClipFade {
                    duration_samples: dur.min(c.record_duration_samples()),
                    shape,
                    curvature: fade_out.curvature,
                });
            }
        } else {
            c.fade_in = None;
            c.fade_out = None;
        }

        next_clips.push(c);
    }

    let mut next_automation = Vec::new();
    if options.include_automation {
        for lane in &source.automation {
            if !lane.parameter.is_supported_in(options.format) {
                report.summary.dropped_automation_lanes += 1;
                report.push_finding(
                    DiagnosticSeverity::Degraded,
                    DiagnosticCategory::Automation,
                    "AUTO_PARAM_DROPPED",
                    &lane.id,
                    format!(
                        "{} 不支持自动化参数 {}，通道 {} 已丢弃",
                        options.format.label(),
                        lane.parameter.code(),
                        lane.id
                    ),
                    None,
                );
                continue;
            }
            let decimated = lane.decimate_max_points(options.max_automation_points_per_lane);
            if decimated.len() < lane.points.len() {
                report.push_finding(
                    DiagnosticSeverity::Info,
                    DiagnosticCategory::Automation,
                    "AUTO_DECIMATED",
                    &lane.id,
                    format!(
                        "自动化通道 {} 控制点从 {} 精简至 {}",
                        lane.id,
                        lane.points.len(),
                        decimated.len()
                    ),
                    Some(format!("{} 点", decimated.len())),
                );
            }
            let mapped_pts = decimated
                .into_iter()
                .map(|pt| AutomationPoint {
                    position_samples: converter.align_sample(pt.position_samples).aligned_samples,
                    value: pt.value,
                    curve_to_next: pt.curve_to_next,
                })
                .collect();
            next_automation.push(AutomationLane {
                id: lane.id.clone(),
                parameter: lane.parameter.clone(),
                enabled: lane.enabled,
                points: mapped_pts,
            });
        }
    }

    TimelineTrack {
        id: new_id.to_string(),
        name: new_name.to_string(),
        index: source.index,
        channel_layout: layout,
        muted: source.muted,
        soloed: source.soloed,
        locked: source.locked,
        volume_db: source.volume_db,
        pan: source.pan,
        clips: next_clips,
        automation: next_automation,
        routing_bus: if options.format == InterchangeFormat::Aaf {
            source.routing_bus.clone()
        } else {
            None
        },
        metadata: source.metadata.clone(),
    }
}

fn serialize_cmx3600_edl(plan: &MappedTrackPlan) -> String {
    let mut out = String::new();
    out.push_str(&format!("TITLE: {}\n", plan.project_name));
    out.push_str(&format!(
        "FCM: {}\n",
        if plan.frame_rate.is_drop_frame() {
            "DROP FRAME"
        } else {
            "NON-DROP FRAME"
        }
    ));
    out.push_str(&format!(
        "* UNBOUND_FPS: {} SR: {}\n",
        plan.frame_rate.label(),
        plan.sample_rate
    ));

    let mut event_num = 1usize;
    for track in &plan.tracks {
        let ch_tag = format!("A{}", (track.index + 1).min(4));
        for clip in &track.clips {
            let reel = plan
                .assets
                .get(&clip.asset_id)
                .map(|a| sanitize_reel_name(&a.reel_name, MAX_EDL_REEL_LEN))
                .unwrap_or_else(|| "REEL0001".to_string());
            let src_in_tc =
                Timecode::from_samples(clip.source_in_samples, plan.frame_rate, plan.sample_rate);
            let src_out_tc =
                Timecode::from_samples(clip.source_out_samples, plan.frame_rate, plan.sample_rate);
            let rec_in_tc =
                Timecode::from_samples(clip.record_in_samples, plan.frame_rate, plan.sample_rate);
            let rec_out_tc =
                Timecode::from_samples(clip.record_out_samples, plan.frame_rate, plan.sample_rate);
            let transition = if let Some(fade_in) = clip.fade_in {
                let fade_frames = plan
                    .frame_rate
                    .samples_to_frames_rounded(fade_in.duration_samples, plan.sample_rate);
                format!("D    {fade_frames:03}")
            } else {
                "C       ".to_string()
            };
            out.push_str(&format!(
                "{event_num:03}  {reel:<8} {ch_tag:<5} {transition} {} {} {} {}\n",
                src_in_tc.format_string(),
                src_out_tc.format_string(),
                rec_in_tc.format_string(),
                rec_out_tc.format_string(),
            ));
            out.push_str(&format!("* FROM CLIP NAME: {}\n", clip.name));
            out.push_str(&format!("* UNBOUND_CLIP_ID: {}\n", clip.id));
            out.push_str(&format!("* UNBOUND_ASSET_ID: {}\n", clip.asset_id));
            if let Some(asset) = plan.assets.get(&clip.asset_id) {
                out.push_str(&format!("* SOURCE FILE: {}\n", asset.file_name));
            }
            event_num += 1;
        }
    }

    for marker in &plan.markers {
        let tc = Timecode::from_samples(marker.position_samples, plan.frame_rate, plan.sample_rate);
        out.push_str(&format!(
            "* UNBOUND_MARKER: {} | {} | {}\n",
            tc.format_string(),
            escape_token(&marker.name),
            escape_token(&marker.comment)
        ));
    }

    out
}

fn parse_cmx3600_edl(
    payload: &str,
    options: &ImportOptions,
) -> Result<(InterchangeProject, CompatibilityReport, Vec<String>)> {
    let mut title = "EDL_Import".to_string();
    let mut frame_rate = options.expected_frame_rate.unwrap_or(FrameRate::Fps25);
    let mut sample_rate = options.target_sample_rate.unwrap_or(48_000);
    let mut assets: BTreeMap<String, MediaAsset> = BTreeMap::new();
    let mut tracks_map: BTreeMap<String, TimelineTrack> = BTreeMap::new();
    let mut markers = Vec::new();
    let mut unmapped = Vec::new();
    let mut last_clip_ref: Option<(String, usize)> = None;

    for (line_idx, raw_line) in payload.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("TITLE:") {
            title = rest.trim().to_string();
            continue;
        }
        if let Some(rest) = line.strip_prefix("FCM:") {
            let fcm = rest.trim().to_ascii_uppercase();
            if fcm.contains("DROP") && !fcm.contains("NON-DROP") {
                frame_rate = FrameRate::Fps2997Drop;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("* UNBOUND_FPS:") {
            let tokens: Vec<&str> = rest.split_whitespace().collect();
            if let Some(fps_tok) = tokens.first()
                && let Ok(parsed_fr) = FrameRate::parse_label(fps_tok)
            {
                frame_rate = parsed_fr;
            }
            if let Some(sr_pos) = tokens.iter().position(|t| *t == "SR:")
                && let Some(sr_tok) = tokens.get(sr_pos + 1)
                && let Ok(parsed_sr) = sr_tok.parse::<u32>()
            {
                sample_rate = parsed_sr;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("* FROM CLIP NAME:") {
            if let Some((track_id, idx)) = &last_clip_ref
                && let Some(track) = tracks_map.get_mut(track_id)
                && let Some(clip) = track.clips.get_mut(*idx)
            {
                clip.name = rest.trim().to_string();
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("* UNBOUND_CLIP_ID:") {
            if let Some((track_id, idx)) = &last_clip_ref
                && let Some(track) = tracks_map.get_mut(track_id)
                && let Some(clip) = track.clips.get_mut(*idx)
            {
                clip.id = rest.trim().to_string();
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("* UNBOUND_ASSET_ID:") {
            if let Some((track_id, idx)) = &last_clip_ref
                && let Some(track) = tracks_map.get_mut(track_id)
                && let Some(clip) = track.clips.get_mut(*idx)
            {
                let new_asset_id = rest.trim().to_string();
                if let Some(old_asset) = assets.remove(&clip.asset_id) {
                    let mut migrated = old_asset;
                    migrated.id = new_asset_id.clone();
                    assets.insert(new_asset_id.clone(), migrated);
                }
                clip.asset_id = new_asset_id;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("* SOURCE FILE:") {
            if let Some((track_id, idx)) = &last_clip_ref
                && let Some(track) = tracks_map.get_mut(track_id)
                && let Some(clip) = track.clips.get_mut(*idx)
                && let Some(asset) = assets.get_mut(&clip.asset_id)
            {
                asset.file_name = rest.trim().to_string();
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("* UNBOUND_MARKER:") {
            let parts: Vec<&str> = rest.split('|').map(|s| s.trim()).collect();
            if parts.len() >= 2
                && let Ok(tc) = Timecode::parse(parts[0], frame_rate)
            {
                markers.push(TimelineMarker {
                    id: format!("edl_marker_{}", markers.len() + 1),
                    name: unescape_token(parts[1]),
                    position_samples: tc.to_samples(frame_rate, sample_rate),
                    duration_samples: 0,
                    color_tag: "blue".to_string(),
                    comment: parts.get(2).map(|s| unescape_token(s)).unwrap_or_default(),
                    is_chapter: false,
                });
            }
            continue;
        }
        if line.starts_with('*') {
            continue;
        }

        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() >= 8 && tokens[0].chars().all(|c| c.is_ascii_digit()) {
            let event_id = tokens[0];
            let reel = tokens[1];
            let track_tag = tokens[2];
            let trans = tokens[3];
            let (fade_frames, tc_offset) = if trans == "D" && tokens.len() >= 9 {
                (tokens[4].parse::<u64>().ok(), 5usize)
            } else {
                (None, 4usize)
            };
            if tokens.len() < tc_offset + 4 {
                return Err(InterchangeError::ParseError {
                    format: InterchangeFormat::Cmx3600Edl,
                    line: line_idx + 1,
                    detail: "EDL 事件行缺少时间码字段".to_string(),
                });
            }
            let src_in = Timecode::parse(tokens[tc_offset], frame_rate)?;
            let src_out = Timecode::parse(tokens[tc_offset + 1], frame_rate)?;
            let rec_in = Timecode::parse(tokens[tc_offset + 2], frame_rate)?;
            let rec_out = Timecode::parse(tokens[tc_offset + 3], frame_rate)?;
            let src_in_s = src_in.to_samples(frame_rate, sample_rate);
            let src_out_s = src_out.to_samples(frame_rate, sample_rate);
            let rec_in_s = rec_in.to_samples(frame_rate, sample_rate);
            let rec_out_s = rec_out.to_samples(frame_rate, sample_rate);

            let asset_id = format!("asset_{reel}_{event_id}");
            assets
                .entry(asset_id.clone())
                .or_insert_with(|| MediaAsset {
                    id: asset_id.clone(),
                    file_name: format!("{reel}.wav"),
                    reel_name: reel.to_string(),
                    uri: format!("missing:{reel}.wav"),
                    sample_rate,
                    bit_depth: 24,
                    channel_layout: ChannelLayout::Mono,
                    duration_samples: src_out_s.max(sample_rate as u64),
                    start_timecode: Timecode::zero(frame_rate.is_drop_frame()),
                    checksum_tag: String::new(),
                    metadata: BTreeMap::new(),
                });

            let track_id = format!("track_{track_tag}");
            let next_index = tracks_map.len();
            let track = tracks_map
                .entry(track_id.clone())
                .or_insert_with(|| TimelineTrack {
                    id: track_id.clone(),
                    name: track_tag.to_string(),
                    index: next_index,
                    channel_layout: ChannelLayout::Mono,
                    muted: false,
                    soloed: false,
                    locked: false,
                    volume_db: 0.0,
                    pan: 0.0,
                    clips: Vec::new(),
                    automation: Vec::new(),
                    routing_bus: None,
                    metadata: BTreeMap::new(),
                });

            let clip = TimelineClip {
                id: format!("edl_clip_{event_id}"),
                name: format!("{reel}_{event_id}"),
                asset_id,
                track_id: track_id.clone(),
                record_in_samples: rec_in_s,
                record_out_samples: rec_out_s.max(rec_in_s + 1),
                source_in_samples: src_in_s,
                source_out_samples: src_out_s.max(src_in_s + 1),
                channel_index: 0,
                fade_in: fade_frames
                    .map(|f| ClipFade::linear(frame_rate.frames_to_samples(f, sample_rate))),
                fade_out: None,
                gain: ClipGainEnvelope::default(),
                speed_ratio: 1.0,
                locked: false,
                tags: BTreeSet::new(),
                notes: BTreeMap::new(),
            };
            let idx = track.clips.len();
            track.clips.push(clip);
            last_clip_ref = Some((track_id, idx));
        } else {
            unmapped.push(line.to_string());
        }
    }

    let mut project = InterchangeProject::new("edl_project", &title, sample_rate, 24, frame_rate);
    project.assets = assets;
    project.tracks = tracks_map.into_values().collect();
    project.markers = markers;

    let mut report = CompatibilityReport::new(
        &project.name,
        InterchangeFormat::Cmx3600Edl,
        InterchangeDirection::Import,
        TargetDawProfile::UnboundDaw,
        frame_rate,
        frame_rate,
    );
    if !unmapped.is_empty() {
        report.push_finding(
            DiagnosticSeverity::Warning,
            DiagnosticCategory::Metadata,
            "EDL_UNMAPPED_LINES",
            &project.id,
            format!("EDL 导入有 {} 行未映射内容", unmapped.len()),
            None,
        );
    }

    Ok((project, report, unmapped))
}

fn serialize_omf_spec(plan: &MappedTrackPlan) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "OMF2_HEADER name={} sr={} bd={} fps={} start={} pull={}\n",
        escape_token(&plan.project_name),
        plan.sample_rate,
        plan.bit_depth,
        plan.frame_rate.label(),
        plan.start_timecode.format_string(),
        plan.pull_mode.code()
    ));
    for asset in plan.assets.values() {
        out.push_str(&format!(
            "ASSET id={} file={} reel={} uri={} sr={} bd={} ch={} dur={} start={}\n",
            escape_token(&asset.id),
            escape_token(&asset.file_name),
            escape_token(&asset.reel_name),
            escape_token(&asset.uri),
            asset.sample_rate,
            asset.bit_depth,
            asset.channel_layout.channel_count(),
            asset.duration_samples,
            asset.start_timecode.format_string()
        ));
    }
    for track in &plan.tracks {
        out.push_str(&format!(
            "TRACK id={} name={} idx={} ch={} mute={} solo={} vol={:.3} pan={:.3}\n",
            escape_token(&track.id),
            escape_token(&track.name),
            track.index,
            track.channel_layout.channel_count(),
            track.muted,
            track.soloed,
            track.volume_db,
            track.pan
        ));
        for clip in &track.clips {
            out.push_str(&format!(
                "CLIP id={} name={} asset={} track={} rin={} rout={} sin={} sout={} ch={} gain={:.3} inv={}\n",
                escape_token(&clip.id),
                escape_token(&clip.name),
                escape_token(&clip.asset_id),
                escape_token(&clip.track_id),
                clip.record_in_samples,
                clip.record_out_samples,
                clip.source_in_samples,
                clip.source_out_samples,
                clip.channel_index,
                clip.gain.static_gain_db,
                clip.gain.inverted_polarity
            ));
            if let Some(fi) = clip.fade_in {
                out.push_str(&format!(
                    "FADE kind=in clip={} dur={} shape={} omf={}\n",
                    escape_token(&clip.id),
                    fi.duration_samples,
                    fi.shape.code(),
                    fi.shape.omf_curve_id()
                ));
            }
            if let Some(fo) = clip.fade_out {
                out.push_str(&format!(
                    "FADE kind=out clip={} dur={} shape={} omf={}\n",
                    escape_token(&clip.id),
                    fo.duration_samples,
                    fo.shape.code(),
                    fo.shape.omf_curve_id()
                ));
            }
        }
        for lane in &track.automation {
            for pt in &lane.points {
                out.push_str(&format!(
                    "AUTO lane={} track={} param={} pos={} val={:.4} curve={}\n",
                    escape_token(&lane.id),
                    escape_token(&track.id),
                    lane.parameter.code(),
                    pt.position_samples,
                    pt.value,
                    pt.curve_to_next.code()
                ));
            }
        }
    }
    for marker in &plan.markers {
        out.push_str(&format!(
            "MARKER id={} name={} pos={} dur={} color={} chapter={} comment={}\n",
            escape_token(&marker.id),
            escape_token(&marker.name),
            marker.position_samples,
            marker.duration_samples,
            escape_token(&marker.color_tag),
            marker.is_chapter,
            escape_token(&marker.comment)
        ));
    }
    out.push_str("OMF2_END\n");
    out
}

fn parse_omf_spec(
    payload: &str,
    options: &ImportOptions,
) -> Result<(InterchangeProject, CompatibilityReport, Vec<String>)> {
    parse_kv_spec(
        InterchangeFormat::Omf2,
        "OMF2_HEADER",
        "OMF2_END",
        payload,
        options,
    )
}

fn serialize_aaf_spec(plan: &MappedTrackPlan, metadata: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "AAF_HEADER name={} sr={} bd={} fps={} start={} pull={}\n",
        escape_token(&plan.project_name),
        plan.sample_rate,
        plan.bit_depth,
        plan.frame_rate.label(),
        plan.start_timecode.format_string(),
        plan.pull_mode.code()
    ));
    for (k, v) in metadata {
        out.push_str(&format!(
            "META k={} v={}\n",
            escape_token(k),
            escape_token(v)
        ));
    }
    for asset in plan.assets.values() {
        out.push_str(&format!(
            "MOB_SOURCE id={} file={} reel={} uri={} sr={} bd={} ch={} dur={} start={} sum={}\n",
            escape_token(&asset.id),
            escape_token(&asset.file_name),
            escape_token(&asset.reel_name),
            escape_token(&asset.uri),
            asset.sample_rate,
            asset.bit_depth,
            asset.channel_layout.channel_count(),
            asset.duration_samples,
            asset.start_timecode.format_string(),
            escape_token(&asset.checksum_tag)
        ));
    }
    for track in &plan.tracks {
        let bus = track.routing_bus.as_deref().unwrap_or("");
        out.push_str(&format!(
            "TRACK id={} name={} idx={} ch={} mute={} solo={} lock={} vol={:.3} pan={:.3} bus={}\n",
            escape_token(&track.id),
            escape_token(&track.name),
            track.index,
            track.channel_layout.channel_count(),
            track.muted,
            track.soloed,
            track.locked,
            track.volume_db,
            track.pan,
            escape_token(bus)
        ));
        for clip in &track.clips {
            out.push_str(&format!(
                "CLIP id={} name={} asset={} track={} rin={} rout={} sin={} sout={} ch={} gain={:.3} inv={} speed={:.6}\n",
                escape_token(&clip.id),
                escape_token(&clip.name),
                escape_token(&clip.asset_id),
                escape_token(&clip.track_id),
                clip.record_in_samples,
                clip.record_out_samples,
                clip.source_in_samples,
                clip.source_out_samples,
                clip.channel_index,
                clip.gain.static_gain_db,
                clip.gain.inverted_polarity,
                clip.speed_ratio
            ));
            if let Some(fi) = clip.fade_in {
                out.push_str(&format!(
                    "EFFECT_FADE kind=in clip={} dur={} shape={} curv={:.4} effect={}\n",
                    escape_token(&clip.id),
                    fi.duration_samples,
                    fi.shape.code(),
                    fi.curvature,
                    fi.shape.aaf_effect_name()
                ));
            }
            if let Some(fo) = clip.fade_out {
                out.push_str(&format!(
                    "EFFECT_FADE kind=out clip={} dur={} shape={} curv={:.4} effect={}\n",
                    escape_token(&clip.id),
                    fo.duration_samples,
                    fo.shape.code(),
                    fo.curvature,
                    fo.shape.aaf_effect_name()
                ));
            }
        }
        for lane in &track.automation {
            for pt in &lane.points {
                out.push_str(&format!(
                    "KEYFRAME lane={} track={} param={} enabled={} pos={} val={:.4} curve={}\n",
                    escape_token(&lane.id),
                    escape_token(&track.id),
                    lane.parameter.code(),
                    lane.enabled,
                    pt.position_samples,
                    pt.value,
                    pt.curve_to_next.code()
                ));
            }
        }
    }
    for marker in &plan.markers {
        out.push_str(&format!(
            "MARKER id={} name={} pos={} dur={} color={} chapter={} comment={}\n",
            escape_token(&marker.id),
            escape_token(&marker.name),
            marker.position_samples,
            marker.duration_samples,
            escape_token(&marker.color_tag),
            marker.is_chapter,
            escape_token(&marker.comment)
        ));
    }
    out.push_str("AAF_END\n");
    out
}

fn parse_aaf_spec(
    payload: &str,
    options: &ImportOptions,
) -> Result<(InterchangeProject, CompatibilityReport, Vec<String>)> {
    parse_kv_spec(
        InterchangeFormat::Aaf,
        "AAF_HEADER",
        "AAF_END",
        payload,
        options,
    )
}

fn parse_kv_spec(
    format: InterchangeFormat,
    header_tag: &str,
    end_tag: &str,
    payload: &str,
    options: &ImportOptions,
) -> Result<(InterchangeProject, CompatibilityReport, Vec<String>)> {
    let mut name = "Imported_Project".to_string();
    let mut sample_rate = 48_000u32;
    let mut bit_depth = 24u16;
    let mut frame_rate = options.expected_frame_rate.unwrap_or(FrameRate::Fps25);
    let mut start_tc = Timecode::one_hour(frame_rate.is_drop_frame());
    let mut pull_mode = PullMode::None;
    let mut assets = BTreeMap::new();
    let mut tracks: Vec<TimelineTrack> = Vec::new();
    let mut track_lookup: BTreeMap<String, usize> = BTreeMap::new();
    let mut clip_lookup: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut markers = Vec::new();
    let mut metadata = BTreeMap::new();
    let mut unmapped = Vec::new();
    let mut saw_header = false;

    for (line_idx, raw_line) in payload.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let tag = match parts.next() {
            Some(t) => t,
            None => continue,
        };
        if tag == end_tag {
            break;
        }
        let kv = parse_kv_pairs(parts);

        if tag == header_tag {
            saw_header = true;
            if let Some(v) = kv.get("name") {
                name = unescape_token(v);
            }
            if let Some(v) = kv.get("sr") {
                sample_rate = v.parse::<u32>().map_err(|_| InterchangeError::ParseError {
                    format,
                    line: line_idx + 1,
                    detail: format!("无法解析采样率：{v}"),
                })?;
            }
            if let Some(v) = kv.get("bd") {
                bit_depth = v.parse::<u16>().map_err(|_| InterchangeError::ParseError {
                    format,
                    line: line_idx + 1,
                    detail: format!("无法解析位深：{v}"),
                })?;
            }
            if let Some(v) = kv.get("fps") {
                frame_rate = FrameRate::parse_label(v)?;
            }
            if let Some(v) = kv.get("start") {
                start_tc = Timecode::parse(v, frame_rate)?;
            }
            if let Some(v) = kv.get("pull") {
                pull_mode = PullMode::parse_label(v);
            }
            continue;
        }

        match tag {
            "META" => {
                if options.preserve_unmapped_metadata
                    && let (Some(k), Some(v)) = (kv.get("k"), kv.get("v"))
                {
                    metadata.insert(unescape_token(k), unescape_token(v));
                }
            }
            "ASSET" | "MOB_SOURCE" => {
                let id = kv.get("id").map(|s| unescape_token(s)).ok_or_else(|| {
                    InterchangeError::ParseError {
                        format,
                        line: line_idx + 1,
                        detail: "素材记录缺少 id".to_string(),
                    }
                })?;
                let sr = kv
                    .get("sr")
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(sample_rate);
                let bd = kv
                    .get("bd")
                    .and_then(|s| s.parse::<u16>().ok())
                    .unwrap_or(bit_depth);
                let ch = kv
                    .get("ch")
                    .and_then(|s| s.parse::<u16>().ok())
                    .unwrap_or(1);
                let dur = kv
                    .get("dur")
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                let asset_start = kv
                    .get("start")
                    .and_then(|s| Timecode::parse(s, frame_rate).ok())
                    .unwrap_or_else(|| Timecode::zero(frame_rate.is_drop_frame()));
                assets.insert(
                    id.clone(),
                    MediaAsset {
                        id,
                        file_name: kv
                            .get("file")
                            .map(|s| unescape_token(s))
                            .unwrap_or_default(),
                        reel_name: kv
                            .get("reel")
                            .map(|s| unescape_token(s))
                            .unwrap_or_default(),
                        uri: kv.get("uri").map(|s| unescape_token(s)).unwrap_or_default(),
                        sample_rate: sr,
                        bit_depth: bd,
                        channel_layout: ChannelLayout::from_channel_count(ch),
                        duration_samples: dur,
                        start_timecode: asset_start,
                        checksum_tag: kv.get("sum").map(|s| unescape_token(s)).unwrap_or_default(),
                        metadata: BTreeMap::new(),
                    },
                );
            }
            "TRACK" => {
                let id = kv.get("id").map(|s| unescape_token(s)).ok_or_else(|| {
                    InterchangeError::ParseError {
                        format,
                        line: line_idx + 1,
                        detail: "轨道记录缺少 id".to_string(),
                    }
                })?;
                let idx = tracks.len();
                let ch = kv
                    .get("ch")
                    .and_then(|s| s.parse::<u16>().ok())
                    .unwrap_or(1);
                let bus = kv
                    .get("bus")
                    .map(|s| unescape_token(s))
                    .filter(|s| !s.is_empty());
                track_lookup.insert(id.clone(), idx);
                tracks.push(TimelineTrack {
                    id,
                    name: kv
                        .get("name")
                        .map(|s| unescape_token(s))
                        .unwrap_or_default(),
                    index: kv
                        .get("idx")
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(idx),
                    channel_layout: ChannelLayout::from_channel_count(ch),
                    muted: kv
                        .get("mute")
                        .and_then(|s| s.parse::<bool>().ok())
                        .unwrap_or(false),
                    soloed: kv
                        .get("solo")
                        .and_then(|s| s.parse::<bool>().ok())
                        .unwrap_or(false),
                    locked: kv
                        .get("lock")
                        .and_then(|s| s.parse::<bool>().ok())
                        .unwrap_or(false),
                    volume_db: kv
                        .get("vol")
                        .and_then(|s| s.parse::<f64>().ok())
                        .unwrap_or(0.0),
                    pan: kv
                        .get("pan")
                        .and_then(|s| s.parse::<f64>().ok())
                        .unwrap_or(0.0),
                    clips: Vec::new(),
                    automation: Vec::new(),
                    routing_bus: bus,
                    metadata: BTreeMap::new(),
                });
            }
            "CLIP" => {
                let clip_id = kv.get("id").map(|s| unescape_token(s)).ok_or_else(|| {
                    InterchangeError::ParseError {
                        format,
                        line: line_idx + 1,
                        detail: "片段记录缺少 id".to_string(),
                    }
                })?;
                let track_id = kv.get("track").map(|s| unescape_token(s)).ok_or_else(|| {
                    InterchangeError::ParseError {
                        format,
                        line: line_idx + 1,
                        detail: "片段记录缺少 track".to_string(),
                    }
                })?;
                let t_idx = if let Some(i) = track_lookup.get(&track_id).copied() {
                    i
                } else if options.auto_create_missing_tracks {
                    let i = tracks.len();
                    track_lookup.insert(track_id.clone(), i);
                    tracks.push(TimelineTrack {
                        id: track_id.clone(),
                        name: track_id.clone(),
                        index: i,
                        channel_layout: ChannelLayout::Mono,
                        muted: false,
                        soloed: false,
                        locked: false,
                        volume_db: 0.0,
                        pan: 0.0,
                        clips: Vec::new(),
                        automation: Vec::new(),
                        routing_bus: None,
                        metadata: BTreeMap::new(),
                    });
                    i
                } else {
                    return Err(InterchangeError::InvalidTrackReference(track_id));
                };
                let clip = TimelineClip {
                    id: clip_id.clone(),
                    name: kv
                        .get("name")
                        .map(|s| unescape_token(s))
                        .unwrap_or_default(),
                    asset_id: kv
                        .get("asset")
                        .map(|s| unescape_token(s))
                        .unwrap_or_default(),
                    track_id,
                    record_in_samples: kv
                        .get("rin")
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(0),
                    record_out_samples: kv
                        .get("rout")
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(1),
                    source_in_samples: kv
                        .get("sin")
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(0),
                    source_out_samples: kv
                        .get("sout")
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(1),
                    channel_index: kv
                        .get("ch")
                        .and_then(|s| s.parse::<u16>().ok())
                        .unwrap_or(0),
                    fade_in: None,
                    fade_out: None,
                    gain: ClipGainEnvelope {
                        static_gain_db: kv
                            .get("gain")
                            .and_then(|s| s.parse::<f64>().ok())
                            .unwrap_or(0.0),
                        inverted_polarity: kv
                            .get("inv")
                            .and_then(|s| s.parse::<bool>().ok())
                            .unwrap_or(false),
                        muted: false,
                    },
                    speed_ratio: kv
                        .get("speed")
                        .and_then(|s| s.parse::<f64>().ok())
                        .unwrap_or(1.0),
                    locked: false,
                    tags: BTreeSet::new(),
                    notes: BTreeMap::new(),
                };
                let c_idx = tracks[t_idx].clips.len();
                tracks[t_idx].clips.push(clip);
                clip_lookup.insert(clip_id, (t_idx, c_idx));
            }
            "FADE" | "EFFECT_FADE" => {
                if let (Some(clip_raw), Some(kind)) = (kv.get("clip"), kv.get("kind")) {
                    let clip_id = unescape_token(clip_raw);
                    if let Some((t_idx, c_idx)) = clip_lookup.get(&clip_id).copied() {
                        let fade = ClipFade {
                            duration_samples: kv
                                .get("dur")
                                .and_then(|s| s.parse::<u64>().ok())
                                .unwrap_or(0),
                            shape: kv
                                .get("shape")
                                .map(|s| FadeShape::parse_code(s))
                                .unwrap_or(FadeShape::Linear),
                            curvature: kv
                                .get("curv")
                                .and_then(|s| s.parse::<f64>().ok())
                                .unwrap_or(0.0),
                        };
                        if *kind == "in" {
                            tracks[t_idx].clips[c_idx].fade_in = Some(fade);
                        } else if *kind == "out" {
                            tracks[t_idx].clips[c_idx].fade_out = Some(fade);
                        }
                    }
                }
            }
            "AUTO" | "KEYFRAME" => {
                if let (Some(lane_raw), Some(track_raw)) = (kv.get("lane"), kv.get("track")) {
                    let lane_id = unescape_token(lane_raw);
                    let track_id = unescape_token(track_raw);
                    if let Some(t_idx) = track_lookup.get(&track_id).copied() {
                        let param = kv
                            .get("param")
                            .map(|s| AutomationParameter::parse_code(s))
                            .unwrap_or(AutomationParameter::VolumeDb);
                        let enabled = kv
                            .get("enabled")
                            .and_then(|s| s.parse::<bool>().ok())
                            .unwrap_or(true);
                        let pt = AutomationPoint {
                            position_samples: kv
                                .get("pos")
                                .and_then(|s| s.parse::<u64>().ok())
                                .unwrap_or(0),
                            value: kv
                                .get("val")
                                .and_then(|s| s.parse::<f64>().ok())
                                .unwrap_or(0.0),
                            curve_to_next: kv
                                .get("curve")
                                .map(|s| AutomationCurveType::parse_code(s))
                                .unwrap_or(AutomationCurveType::Linear),
                        };
                        if let Some(lane) = tracks[t_idx]
                            .automation
                            .iter_mut()
                            .find(|l| l.id == lane_id)
                        {
                            lane.points.push(pt);
                        } else {
                            tracks[t_idx].automation.push(AutomationLane {
                                id: lane_id,
                                parameter: param,
                                enabled,
                                points: vec![pt],
                            });
                        }
                    }
                }
            }
            "MARKER" => {
                let id = kv
                    .get("id")
                    .map(|s| unescape_token(s))
                    .unwrap_or_else(|| format!("marker_{}", markers.len() + 1));
                markers.push(TimelineMarker {
                    id,
                    name: kv
                        .get("name")
                        .map(|s| unescape_token(s))
                        .unwrap_or_default(),
                    position_samples: kv
                        .get("pos")
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(0),
                    duration_samples: kv
                        .get("dur")
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(0),
                    color_tag: kv
                        .get("color")
                        .map(|s| unescape_token(s))
                        .unwrap_or_default(),
                    comment: kv
                        .get("comment")
                        .map(|s| unescape_token(s))
                        .unwrap_or_default(),
                    is_chapter: kv
                        .get("chapter")
                        .and_then(|s| s.parse::<bool>().ok())
                        .unwrap_or(false),
                });
            }
            _ => unmapped.push(line.to_string()),
        }
    }

    if !saw_header {
        return Err(InterchangeError::ParseError {
            format,
            line: 1,
            detail: format!("缺少文件头标记 {header_tag}"),
        });
    }

    let mut project = InterchangeProject::new(
        "imported_project",
        &name,
        sample_rate,
        bit_depth,
        frame_rate,
    );
    project.start_timecode = start_tc;
    project.pull_mode = pull_mode;
    project.assets = assets;
    project.tracks = tracks;
    project.markers = markers;
    project.metadata = metadata;

    let mut report = CompatibilityReport::new(
        &project.name,
        format,
        InterchangeDirection::Import,
        TargetDawProfile::UnboundDaw,
        frame_rate,
        frame_rate,
    );
    if !unmapped.is_empty() {
        report.push_finding(
            DiagnosticSeverity::Warning,
            DiagnosticCategory::Metadata,
            "UNMAPPED_RECORDS",
            &project.id,
            format!("导入时跳过 {} 行未识别记录", unmapped.len()),
            None,
        );
    }

    Ok((project, report, unmapped))
}

fn validate_sample_rate(sample_rate: u32) -> Result<()> {
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(InterchangeError::InvalidSampleRate(sample_rate));
    }
    Ok(())
}

fn validate_bit_depth(bit_depth: u16) -> Result<()> {
    if !matches!(bit_depth, 16 | 24 | 32) {
        return Err(InterchangeError::InvalidBitDepth(bit_depth));
    }
    Ok(())
}

fn sanitize_reel_name(raw: &str, max_len: usize) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if out.len() >= max_len {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_uppercase());
        } else if ch == ' ' || ch == '-' {
            out.push('_');
        }
    }
    if out.is_empty() {
        "REEL".to_string()
    } else {
        out
    }
}

fn truncate_name(raw: &str, max_len: usize) -> String {
    raw.chars().take(max_len).collect()
}

fn sanitize_filename(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch.to_ascii_lowercase());
        } else if ch.is_whitespace() {
            out.push('_');
        }
    }
    if out.is_empty() {
        "interchange_export".to_string()
    } else {
        out
    }
}

fn escape_token(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '%' => out.push_str("%25"),
            ' ' => out.push_str("%20"),
            '\n' => out.push_str("%0A"),
            '\r' => out.push_str("%0D"),
            '=' => out.push_str("%3D"),
            '|' => out.push_str("%7C"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_token(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let code = &raw[i + 1..i + 3];
            match code {
                "25" => out.push('%'),
                "20" => out.push(' '),
                "0A" | "0a" => out.push('\n'),
                "0D" | "0d" => out.push('\r'),
                "3D" | "3d" => out.push('='),
                "7C" | "7c" => out.push('|'),
                _ => out.push_str(&raw[i..i + 3]),
            }
            i += 3;
        } else {
            let ch = raw[i..].chars().next().unwrap_or('\0');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn parse_kv_pairs<'a>(parts: impl Iterator<Item = &'a str>) -> BTreeMap<&'a str, &'a str> {
    let mut map = BTreeMap::new();
    for item in parts {
        if let Some((k, v)) = item.split_once('=') {
            map.insert(k, v);
        }
    }
    map
}

fn fnv1a_checksum_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests;
