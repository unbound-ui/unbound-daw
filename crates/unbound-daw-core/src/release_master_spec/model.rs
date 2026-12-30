use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const RELEASE_MASTER_MANIFEST_EXT_KEY: &str = "release_master_manifest_v1";
pub const RELEASE_MASTER_SCHEMA_V1: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MasterDeliveryFormat {
    WavPcm24,
    WavFloat32,
    BwfBroadcast,
    FlacLossless,
    AdmBwfAtmos,
    Mp3Cbr320,
    AacLc256,
}

impl MasterDeliveryFormat {
    pub const ALL: [Self; 7] = [
        Self::WavPcm24,
        Self::WavFloat32,
        Self::BwfBroadcast,
        Self::FlacLossless,
        Self::AdmBwfAtmos,
        Self::Mp3Cbr320,
        Self::AacLc256,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::WavPcm24 => "wav_pcm24",
            Self::WavFloat32 => "wav_float32",
            Self::BwfBroadcast => "bwf_broadcast",
            Self::FlacLossless => "flac_lossless",
            Self::AdmBwfAtmos => "adm_bwf_atmos",
            Self::Mp3Cbr320 => "mp3_cbr320",
            Self::AacLc256 => "aac_lc256",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "wav_pcm24" => Some(Self::WavPcm24),
            "wav_float32" => Some(Self::WavFloat32),
            "bwf_broadcast" => Some(Self::BwfBroadcast),
            "flac_lossless" => Some(Self::FlacLossless),
            "adm_bwf_atmos" => Some(Self::AdmBwfAtmos),
            "mp3_cbr320" => Some(Self::Mp3Cbr320),
            "aac_lc256" => Some(Self::AacLc256),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WavPcm24 => "无损线性 PCM WAV（24 位）",
            Self::WavFloat32 => "无损浮点 WAV（32 位）",
            Self::BwfBroadcast => "广播级 BWF 母带",
            Self::FlacLossless => "无损压缩 FLAC",
            Self::AdmBwfAtmos => "全景声 ADM-BWF 母带",
            Self::Mp3Cbr320 => "恒定码率 MP3（320 kbps）",
            Self::AacLc256 => "流媒体 AAC-LC（256 kbps）",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum QcIssueSeverity {
    Info,
    Warning,
    Blocker,
}

impl QcIssueSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Blocker => "阻断",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MasterSignOffState {
    Draft,
    PendingQc,
    ChangesRequired,
    ApprovedForRelease,
    Superseded,
}

impl MasterSignOffState {
    pub fn code(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::PendingQc => "pending_qc",
            Self::ChangesRequired => "changes_required",
            Self::ApprovedForRelease => "approved_for_release",
            Self::Superseded => "superseded",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "draft" => Some(Self::Draft),
            "pending_qc" => Some(Self::PendingQc),
            "changes_required" => Some(Self::ChangesRequired),
            "approved_for_release" => Some(Self::ApprovedForRelease),
            "superseded" => Some(Self::Superseded),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Draft => "草稿",
            Self::PendingQc => "待质检",
            Self::ChangesRequired => "需整改",
            Self::ApprovedForRelease => "已批准发行",
            Self::Superseded => "已替代",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MasterTrackSpec {
    pub track_id: String,
    pub track_number: u16,
    pub title: String,
    pub isrc: Option<String>,
    pub format: MasterDeliveryFormat,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channel_count: u8,
    pub duration_frames: u64,
    pub head_silence_ms: u32,
    pub tail_silence_ms: u32,
    pub integrated_lufs: f32,
    pub true_peak_dbtp: f32,
    pub lra_lu: f32,
    pub dc_offset_abs: f32,
    pub clipped_samples: u64,
    pub sha256_hex: String,
    pub relative_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MasterQcFinding {
    pub code: String,
    pub track_id: Option<String>,
    pub severity: QcIssueSeverity,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReleaseMasterManifest {
    pub schema_version: u32,
    pub release_id: String,
    pub album_title: String,
    pub artist_name: String,
    pub upc_ean: Option<String>,
    pub sign_off_state: MasterSignOffState,
    pub target_formats: BTreeSet<MasterDeliveryFormat>,
    pub tracks: Vec<MasterTrackSpec>,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MasterManifestValidationReport {
    pub passed: bool,
    pub blocker_count: usize,
    pub warning_count: usize,
    pub findings: Vec<MasterQcFinding>,
    pub manifest_digest_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MasterManifestError {
    EmptyReleaseId,
    DuplicateTrackId(String),
    InvalidIsrcFormat(String),
    InvalidUpcEanFormat(String),
    InvalidSha256Hex(String),
    InvalidPathTraversal(String),
    InvalidTransition {
        from: MasterSignOffState,
        to: MasterSignOffState,
    },
    SignOffBlockedByErrors(usize),
    DecodeFailed(String),
}

impl fmt::Display for MasterManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyReleaseId => write!(f, "发行编号不能为空"),
            Self::DuplicateTrackId(id) => write!(f, "检测到重复曲目标识：{id}"),
            Self::InvalidIsrcFormat(code) => write!(f, "国际标准录音代码格式无效：{code}"),
            Self::InvalidUpcEanFormat(code) => write!(f, "条形码 UPC/EAN 格式或校验位无效：{code}"),
            Self::InvalidSha256Hex(hex) => write!(f, "SHA-256 摘要格式无效：{hex}"),
            Self::InvalidPathTraversal(path) => write!(f, "相对路径存在越界或非法字符：{path}"),
            Self::InvalidTransition { from, to } => write!(
                f,
                "不允许从「{}」直接流转至「{}」",
                from.label_zh(),
                to.label_zh()
            ),
            Self::SignOffBlockedByErrors(count) => {
                write!(f, "存在 {count} 项阻断级质检问题，禁止批准发行")
            }
            Self::DecodeFailed(reason) => write!(f, "母带清单解码失败：{reason}"),
        }
    }
}

impl std::error::Error for MasterManifestError {}
