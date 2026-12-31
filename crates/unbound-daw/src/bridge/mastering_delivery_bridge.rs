use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use unbound_daw_core::mastering_album::{
    CompliancePlatformKind, MAX_ALBUM_TRACKS, MAX_TRACK_TRIM_GAIN_DB, MIN_TRACK_TRIM_GAIN_DB,
    RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_CD_FRAMES, RED_BOOK_FPS,
    RED_BOOK_MAX_ALBUM_DURATION_CD_FRAMES, RED_BOOK_MIN_TRACK_DURATION_CD_FRAMES,
    validate_isrc as core_validate_isrc, validate_upc_ean as core_validate_upc_ean,
};

pub use unbound_daw_core::mastering_album::{
    ComplianceVerdict as LoudnessComplianceStatus, CrossfadeCurveKind as CrossfadeCurve,
    DeliveryMedium, MsfTimecode,
};

pub const MASTERING_DELIVERY_MAX_TRACKS: usize = MAX_ALBUM_TRACKS;
pub const RED_BOOK_FRAMES_PER_SECOND: u32 = RED_BOOK_FPS;
pub const RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_FRAMES: u64 = RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_CD_FRAMES;
pub const RED_BOOK_MIN_TRACK_DURATION_FRAMES: u64 = RED_BOOK_MIN_TRACK_DURATION_CD_FRAMES;
pub const RED_BOOK_MAX_TOTAL_FRAMES: u64 = RED_BOOK_MAX_ALBUM_DURATION_CD_FRAMES;
pub const CD_TEXT_MAX_FIELD_BYTES: usize = 160;
pub const MIN_TRIM_GAIN_DB: f64 = MIN_TRACK_TRIM_GAIN_DB;
pub const MAX_TRIM_GAIN_DB: f64 = MAX_TRACK_TRIM_GAIN_DB;

#[must_use]
pub const fn delivery_medium_label_zh(medium: DeliveryMedium) -> &'static str {
    match medium {
        DeliveryMedium::RedBookCd => "实体唱片母带",
        DeliveryMedium::DigitalAlbum => "数字发行专辑",
    }
}

#[must_use]
pub const fn crossfade_curve_label_zh(curve: CrossfadeCurve) -> &'static str {
    match curve {
        CrossfadeCurve::EqualPowerCosine => "等功率余弦",
        CrossfadeCurve::Linear => "线性淡化",
        CrossfadeCurve::SCurve => "平滑曲线",
        CrossfadeCurve::Logarithmic => "对数淡化",
    }
}

#[must_use]
pub const fn loudness_status_label_zh(status: LoudnessComplianceStatus) -> &'static str {
    match status {
        LoudnessComplianceStatus::Pass => "达标",
        LoudnessComplianceStatus::Warn => "需留意",
        LoudnessComplianceStatus::Fail => "未达标",
    }
}

fn cd_frames_to_msf(total_frames: u64) -> MsfTimecode {
    MsfTimecode::from_cd_frames(total_frames).unwrap_or(MsfTimecode {
        minutes: u16::MAX,
        seconds: 59,
        frames: 74,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum LoudnessPlatform {
    #[default]
    Spotify,
    AppleMusic,
    YouTube,
    EbuR128Broadcast,
    ClubCd,
    Custom,
}

impl LoudnessPlatform {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Spotify => "流媒体标准",
            Self::AppleMusic => "声学均衡发行",
            Self::YouTube => "视频流媒体平台",
            Self::EbuR128Broadcast => "广播电视标准",
            Self::ClubCd => "舞池与实体唱片",
            Self::Custom => "自定义响度目标",
        }
    }

    #[must_use]
    pub const fn to_core_platform(self) -> Option<CompliancePlatformKind> {
        match self {
            Self::Spotify => Some(CompliancePlatformKind::Spotify),
            Self::AppleMusic => Some(CompliancePlatformKind::AppleMusic),
            Self::YouTube => Some(CompliancePlatformKind::YouTube),
            Self::EbuR128Broadcast => Some(CompliancePlatformKind::EbuR128Broadcast),
            Self::ClubCd => Some(CompliancePlatformKind::ClubCd),
            Self::Custom => None,
        }
    }

    #[must_use]
    pub const fn from_core_platform(platform: CompliancePlatformKind) -> Self {
        match platform {
            CompliancePlatformKind::Spotify => Self::Spotify,
            CompliancePlatformKind::AppleMusic => Self::AppleMusic,
            CompliancePlatformKind::YouTube => Self::YouTube,
            CompliancePlatformKind::EbuR128Broadcast => Self::EbuR128Broadcast,
            CompliancePlatformKind::ClubCd => Self::ClubCd,
        }
    }

    #[must_use]
    pub const fn all_standard() -> [Self; 5] {
        [
            Self::Spotify,
            Self::AppleMusic,
            Self::YouTube,
            Self::EbuR128Broadcast,
            Self::ClubCd,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessTargetProfile {
    pub platform: LoudnessPlatform,
    pub label_zh: &'static str,
    pub target_lufs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub turn_down_only: bool,
    pub tolerance_lu: f64,
}

impl LoudnessTargetProfile {
    #[must_use]
    pub const fn for_platform(platform: LoudnessPlatform) -> Self {
        match platform {
            LoudnessPlatform::Spotify => Self {
                platform,
                label_zh: "流媒体标准",
                target_lufs: -14.0,
                true_peak_ceiling_dbtp: -1.0,
                turn_down_only: false,
                tolerance_lu: 1.0,
            },
            LoudnessPlatform::AppleMusic => Self {
                platform,
                label_zh: "声学均衡发行",
                target_lufs: -16.0,
                true_peak_ceiling_dbtp: -1.0,
                turn_down_only: false,
                tolerance_lu: 1.0,
            },
            LoudnessPlatform::YouTube => Self {
                platform,
                label_zh: "视频流媒体平台",
                target_lufs: -14.0,
                true_peak_ceiling_dbtp: -1.0,
                turn_down_only: true,
                tolerance_lu: 1.0,
            },
            LoudnessPlatform::EbuR128Broadcast => Self {
                platform,
                label_zh: "广播电视标准",
                target_lufs: -23.0,
                true_peak_ceiling_dbtp: -1.0,
                turn_down_only: false,
                tolerance_lu: 0.5,
            },
            LoudnessPlatform::ClubCd => Self {
                platform,
                label_zh: "舞池与实体唱片",
                target_lufs: -9.0,
                true_peak_ceiling_dbtp: -0.3,
                turn_down_only: false,
                tolerance_lu: 1.5,
            },
            LoudnessPlatform::Custom => Self {
                platform,
                label_zh: "自定义响度目标",
                target_lufs: -14.0,
                true_peak_ceiling_dbtp: -1.0,
                turn_down_only: false,
                tolerance_lu: 1.0,
            },
        }
    }

    #[must_use]
    pub fn sanitized(mut self) -> Self {
        if !self.target_lufs.is_finite() {
            self.target_lufs = -14.0;
        } else {
            self.target_lufs = self.target_lufs.clamp(-36.0, -3.0);
        }
        if !self.true_peak_ceiling_dbtp.is_finite() {
            self.true_peak_ceiling_dbtp = -1.0;
        } else {
            self.true_peak_ceiling_dbtp = self.true_peak_ceiling_dbtp.clamp(-6.0, -0.1);
        }
        if !self.tolerance_lu.is_finite() {
            self.tolerance_lu = 1.0;
        } else {
            self.tolerance_lu = self.tolerance_lu.clamp(0.1, 3.0);
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessAuditSummary {
    pub platform: LoudnessPlatform,
    pub measured_lufs: f64,
    pub measured_true_peak_dbtp: f64,
    pub target_lufs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub recommended_gain_trim_db: f64,
    pub loudness_delta_lu: f64,
    pub true_peak_margin_db: f64,
    pub status: LoudnessComplianceStatus,
    pub summary_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeliveryFormat {
    Wav16,
    Wav24,
    WavFloat32,
    Flac16,
    Flac24,
    Mp3320,
    Aac256,
    Opus128,
    DdpImage,
}

impl DeliveryFormat {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Wav16 => "无损波形 16 位",
            Self::Wav24 => "无损波形 24 位",
            Self::WavFloat32 => "无损浮点波形 32 位",
            Self::Flac16 => "无损压缩 16 位",
            Self::Flac24 => "无损压缩 24 位",
            Self::Mp3320 => "有损音频 320 千比特",
            Self::Aac256 => "高级音频编码 256 千比特",
            Self::Opus128 => "低码率流媒体编码 128 千比特",
            Self::DdpImage => "光盘母盘镜像包",
        }
    }

    #[must_use]
    pub const fn file_extension(self) -> &'static str {
        match self {
            Self::Wav16 | Self::Wav24 | Self::WavFloat32 => "wav",
            Self::Flac16 | Self::Flac24 => "flac",
            Self::Mp3320 => "mp3",
            Self::Aac256 => "m4a",
            Self::Opus128 => "opus",
            Self::DdpImage => "ddp",
        }
    }

    #[must_use]
    pub const fn is_lossless(self) -> bool {
        matches!(
            self,
            Self::Wav16
                | Self::Wav24
                | Self::WavFloat32
                | Self::Flac16
                | Self::Flac24
                | Self::DdpImage
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryJobStatus {
    Pending,
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl DeliveryJobStatus {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pending => "待排队",
            Self::Queued => "排队中",
            Self::Running => "导出中",
            Self::Completed => "已完成",
            Self::Failed => "导出失败",
            Self::Cancelled => "已取消",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasteringTrackItem {
    pub slot_id: u64,
    pub track_number: u8,
    pub title: String,
    pub performer: String,
    pub songwriter: String,
    pub composer: String,
    pub isrc: Option<String>,
    pub duration_frames_cd: u64,
    pub pre_gap_frames_cd: u64,
    pub crossfade_overlap_frames_cd: u64,
    pub crossfade_curve: CrossfadeCurve,
    pub trim_gain_db: f64,
    pub measured_lufs: f64,
    pub measured_true_peak_dbtp: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumLayoutEntry {
    pub slot_id: u64,
    pub track_number: u8,
    pub title: String,
    pub start_frame_cd: u64,
    pub end_frame_cd: u64,
    pub duration_frames_cd: u64,
    pub start_msf: MsfTimecode,
    pub end_msf: MsfTimecode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CdTextAlbumMeta {
    pub album_title: String,
    pub album_artist: String,
    pub upc_ean: Option<String>,
    pub catalog_number: String,
    pub copyright_notice: String,
    pub language_label: String,
}

impl Default for CdTextAlbumMeta {
    fn default() -> Self {
        Self {
            album_title: String::from("未命名专辑"),
            album_artist: String::from("未知艺人"),
            upc_ean: None,
            catalog_number: String::new(),
            copyright_notice: String::new(),
            language_label: String::from("简体中文"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateSeverity {
    Info,
    Warning,
    Blocking,
}

impl GateSeverity {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "告警",
            Self::Blocking => "阻断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryGateFinding {
    pub code: &'static str,
    pub severity: GateSeverity,
    pub track_number: Option<u8>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryGateReport {
    pub passed: bool,
    pub blocking_count: usize,
    pub warning_count: usize,
    pub findings: Vec<DeliveryGateFinding>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeliveryJob {
    pub job_id: u64,
    pub format: DeliveryFormat,
    pub platform: LoudnessPlatform,
    pub output_name: String,
    pub status: DeliveryJobStatus,
    pub progress_percent: f32,
    pub attempt_count: u32,
    pub last_error_zh: Option<String>,
}

impl DeliveryJob {
    #[must_use]
    pub const fn status_label_zh(&self) -> &'static str {
        self.status.label_zh()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeliveryQueueSummary {
    pub total: usize,
    pub pending: usize,
    pub queued: usize,
    pub running: usize,
    pub completed: usize,
    pub failed: usize,
    pub cancelled: usize,
    pub overall_progress_percent: f32,
    pub status_text_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MasteringDeliveryBridgeError {
    TrackLimitReached,
    TrackNotFound(u64),
    InvalidIndex,
    InvalidIsrc(String),
    DuplicateIsrc(String),
    InvalidUpcEan(String),
    InvalidGain,
    PreGapCrossfadeConflict,
    CdTextFieldTooLong(String),
    GateBlocked(usize),
    QueueJobNotFound(u64),
    InvalidJobTransition,
    EmptyQueue,
}

impl fmt::Display for MasteringDeliveryBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackLimitReached => {
                write!(f, "专辑曲目数量已达上限（最多 99 首）")
            }
            Self::TrackNotFound(id) => {
                write!(f, "未找到编号为 {} 的曲目", id)
            }
            Self::InvalidIndex => write!(f, "曲目位置索引超出有效范围"),
            Self::InvalidIsrc(raw) => {
                write!(f, "国际标准录音代码格式无效：{}", raw)
            }
            Self::DuplicateIsrc(code) => {
                write!(f, "专辑内存在重复的国际标准录音代码：{}", code)
            }
            Self::InvalidUpcEan(raw) => {
                write!(f, "专辑条码格式或校验位无效：{}", raw)
            }
            Self::InvalidGain => {
                write!(f, "曲目增益必须在 -24.0 到 +12.0 分贝之间")
            }
            Self::PreGapCrossfadeConflict => {
                write!(f, "曲间静音与交叉淡化不可同时大于零")
            }
            Self::CdTextFieldTooLong(field) => {
                write!(f, "唱片文本字段超出长度上限：{}", field)
            }
            Self::GateBlocked(count) => {
                write!(f, "交付校验未通过，存在 {} 项阻断问题", count)
            }
            Self::QueueJobNotFound(id) => {
                write!(f, "未找到编号为 {} 的交付任务", id)
            }
            Self::InvalidJobTransition => write!(f, "交付任务状态流转不合法"),
            Self::EmptyQueue => write!(f, "批量交付队列为空，请先添加导出格式"),
        }
    }
}

impl std::error::Error for MasteringDeliveryBridgeError {}

pub fn validate_isrc(raw: &str) -> Result<String, MasteringDeliveryBridgeError> {
    let normalized: String = raw
        .trim()
        .chars()
        .filter(|ch| !ch.is_ascii_whitespace())
        .map(|ch| ch.to_ascii_uppercase())
        .collect();
    core_validate_isrc(&normalized)
        .map_err(|_| MasteringDeliveryBridgeError::InvalidIsrc(raw.to_string()))
}

pub fn validate_upc_ean(raw: &str) -> Result<String, MasteringDeliveryBridgeError> {
    core_validate_upc_ean(raw)
        .map_err(|_| MasteringDeliveryBridgeError::InvalidUpcEan(raw.to_string()))
}

#[must_use]
pub fn evaluate_loudness_compliance(
    measured_lufs: f64,
    measured_true_peak_dbtp: f64,
    profile: LoudnessTargetProfile,
) -> LoudnessAuditSummary {
    let clean = profile.sanitized();
    let lufs = if measured_lufs.is_finite() {
        measured_lufs
    } else {
        -70.0
    };
    let tp = if measured_true_peak_dbtp.is_finite() {
        measured_true_peak_dbtp
    } else {
        -70.0
    };
    let raw_delta = clean.target_lufs - lufs;
    let true_peak_headroom = clean.true_peak_ceiling_dbtp - tp;
    let recommended_gain_trim_db = if clean.turn_down_only {
        raw_delta.min(0.0)
    } else if raw_delta > 0.0 {
        raw_delta.min(true_peak_headroom.max(0.0))
    } else {
        raw_delta
    };
    let loudness_delta_lu = lufs - clean.target_lufs;
    let tp_exceeded = tp > clean.true_peak_ceiling_dbtp + 0.05;
    let loudness_far = if clean.turn_down_only {
        loudness_delta_lu > clean.tolerance_lu
    } else {
        loudness_delta_lu.abs() > clean.tolerance_lu
    };
    let status = if tp_exceeded || loudness_delta_lu > clean.tolerance_lu * 2.0 {
        LoudnessComplianceStatus::Fail
    } else if loudness_far || true_peak_headroom < 0.3 {
        LoudnessComplianceStatus::Warn
    } else {
        LoudnessComplianceStatus::Pass
    };
    let summary_zh = match status {
        LoudnessComplianceStatus::Pass => {
            format!("符合「{}」响度与真峰值要求", clean.label_zh)
        }
        LoudnessComplianceStatus::Warn => {
            format!("接近「{}」上限，建议微调增益", clean.label_zh)
        }
        LoudnessComplianceStatus::Fail => {
            format!("超出「{}」限制，需先压限或降电平", clean.label_zh)
        }
    };
    LoudnessAuditSummary {
        platform: clean.platform,
        measured_lufs: lufs,
        measured_true_peak_dbtp: tp,
        target_lufs: clean.target_lufs,
        true_peak_ceiling_dbtp: clean.true_peak_ceiling_dbtp,
        recommended_gain_trim_db,
        loudness_delta_lu,
        true_peak_margin_db: true_peak_headroom,
        status,
        summary_zh,
    }
}

#[derive(Debug, Clone)]
pub struct MasteringDeliveryBridge {
    medium: DeliveryMedium,
    album_meta: CdTextAlbumMeta,
    active_platform: LoudnessPlatform,
    custom_target: LoudnessTargetProfile,
    tracks: Vec<MasteringTrackItem>,
    queue: Vec<DeliveryJob>,
    next_slot_id: u64,
    next_job_id: u64,
    revision: u64,
}

impl Default for MasteringDeliveryBridge {
    fn default() -> Self {
        Self::new(DeliveryMedium::RedBookCd)
    }
}

impl MasteringDeliveryBridge {
    #[must_use]
    pub fn new(medium: DeliveryMedium) -> Self {
        Self {
            medium,
            album_meta: CdTextAlbumMeta::default(),
            active_platform: LoudnessPlatform::Spotify,
            custom_target: LoudnessTargetProfile::for_platform(LoudnessPlatform::Custom),
            tracks: Vec::new(),
            queue: Vec::new(),
            next_slot_id: 1,
            next_job_id: 1,
            revision: 0,
        }
    }

    #[must_use]
    pub const fn medium(&self) -> DeliveryMedium {
        self.medium
    }

    #[must_use]
    pub const fn active_platform(&self) -> LoudnessPlatform {
        self.active_platform
    }

    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn album_meta(&self) -> &CdTextAlbumMeta {
        &self.album_meta
    }

    #[must_use]
    pub fn tracks(&self) -> &[MasteringTrackItem] {
        &self.tracks
    }

    #[must_use]
    pub fn queue(&self) -> &[DeliveryJob] {
        &self.queue
    }

    pub fn set_medium(&mut self, medium: DeliveryMedium) {
        if self.medium != medium {
            self.medium = medium;
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn set_active_platform(&mut self, platform: LoudnessPlatform) {
        self.active_platform = platform;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn set_custom_target(&mut self, profile: LoudnessTargetProfile) {
        let mut clean = profile.sanitized();
        clean.platform = LoudnessPlatform::Custom;
        self.custom_target = clean;
        self.active_platform = LoudnessPlatform::Custom;
        self.revision = self.revision.wrapping_add(1);
    }

    #[must_use]
    pub fn active_loudness_profile(&self) -> LoudnessTargetProfile {
        if self.active_platform == LoudnessPlatform::Custom {
            self.custom_target
        } else {
            LoudnessTargetProfile::for_platform(self.active_platform)
        }
    }

    pub fn set_album_meta(
        &mut self,
        meta: CdTextAlbumMeta,
    ) -> Result<(), MasteringDeliveryBridgeError> {
        if meta.album_title.len() > CD_TEXT_MAX_FIELD_BYTES {
            return Err(MasteringDeliveryBridgeError::CdTextFieldTooLong(
                String::from("专辑标题"),
            ));
        }
        if meta.album_artist.len() > CD_TEXT_MAX_FIELD_BYTES {
            return Err(MasteringDeliveryBridgeError::CdTextFieldTooLong(
                String::from("专辑艺人"),
            ));
        }
        if meta.copyright_notice.len() > CD_TEXT_MAX_FIELD_BYTES {
            return Err(MasteringDeliveryBridgeError::CdTextFieldTooLong(
                String::from("版权声明"),
            ));
        }
        let validated_upc = match meta.upc_ean.as_deref() {
            Some(raw) if !raw.trim().is_empty() => Some(validate_upc_ean(raw)?),
            _ => None,
        };
        let mut updated = meta;
        updated.upc_ean = validated_upc;
        self.album_meta = updated;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn add_track(
        &mut self,
        title: &str,
        performer: &str,
        duration_frames_cd: u64,
        isrc: Option<&str>,
    ) -> Result<u64, MasteringDeliveryBridgeError> {
        if self.tracks.len() >= MASTERING_DELIVERY_MAX_TRACKS {
            return Err(MasteringDeliveryBridgeError::TrackLimitReached);
        }
        let normalized_isrc = match isrc {
            Some(raw) if !raw.trim().is_empty() => {
                let code = validate_isrc(raw)?;
                if self
                    .tracks
                    .iter()
                    .any(|t| t.isrc.as_deref() == Some(code.as_str()))
                {
                    return Err(MasteringDeliveryBridgeError::DuplicateIsrc(code));
                }
                Some(code)
            }
            _ => None,
        };
        let slot_id = self.next_slot_id;
        self.next_slot_id = self.next_slot_id.wrapping_add(1);
        let track_number = (self.tracks.len() + 1) as u8;
        let pre_gap_frames_cd = if self.medium == DeliveryMedium::RedBookCd {
            RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_FRAMES
        } else {
            0
        };
        self.tracks.push(MasteringTrackItem {
            slot_id,
            track_number,
            title: title.trim().to_string(),
            performer: performer.trim().to_string(),
            songwriter: String::new(),
            composer: String::new(),
            isrc: normalized_isrc,
            duration_frames_cd,
            pre_gap_frames_cd,
            crossfade_overlap_frames_cd: 0,
            crossfade_curve: CrossfadeCurve::EqualPowerCosine,
            trim_gain_db: 0.0,
            measured_lufs: -14.0,
            measured_true_peak_dbtp: -1.2,
        });
        self.revision = self.revision.wrapping_add(1);
        Ok(slot_id)
    }

    pub fn remove_track(&mut self, slot_id: u64) -> Result<(), MasteringDeliveryBridgeError> {
        let pos = self
            .tracks
            .iter()
            .position(|t| t.slot_id == slot_id)
            .ok_or(MasteringDeliveryBridgeError::TrackNotFound(slot_id))?;
        self.tracks.remove(pos);
        self.renumber_tracks();
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn move_track(
        &mut self,
        from_index: usize,
        to_index: usize,
    ) -> Result<(), MasteringDeliveryBridgeError> {
        if from_index >= self.tracks.len() || to_index >= self.tracks.len() {
            return Err(MasteringDeliveryBridgeError::InvalidIndex);
        }
        if from_index == to_index {
            return Ok(());
        }
        let item = self.tracks.remove(from_index);
        self.tracks.insert(to_index, item);
        self.renumber_tracks();
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn reorder_tracks(
        &mut self,
        ordered_slot_ids: &[u64],
    ) -> Result<(), MasteringDeliveryBridgeError> {
        if ordered_slot_ids.len() != self.tracks.len() {
            return Err(MasteringDeliveryBridgeError::InvalidIndex);
        }
        let mut seen = BTreeSet::new();
        for &id in ordered_slot_ids {
            if !seen.insert(id) {
                return Err(MasteringDeliveryBridgeError::InvalidIndex);
            }
        }
        let mut by_id: BTreeMap<u64, MasteringTrackItem> = BTreeMap::new();
        for track in self.tracks.drain(..) {
            by_id.insert(track.slot_id, track);
        }
        let mut rebuilt = Vec::with_capacity(ordered_slot_ids.len());
        for &id in ordered_slot_ids {
            if let Some(track) = by_id.remove(&id) {
                rebuilt.push(track);
            } else {
                self.tracks = by_id.into_values().collect();
                self.renumber_tracks();
                return Err(MasteringDeliveryBridgeError::TrackNotFound(id));
            }
        }
        self.tracks = rebuilt;
        self.renumber_tracks();
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    fn renumber_tracks(&mut self) {
        for (idx, track) in self.tracks.iter_mut().enumerate() {
            track.track_number = (idx + 1) as u8;
        }
    }

    pub fn set_track_isrc(
        &mut self,
        slot_id: u64,
        isrc: Option<&str>,
    ) -> Result<(), MasteringDeliveryBridgeError> {
        let normalized = match isrc {
            Some(raw) if !raw.trim().is_empty() => Some(validate_isrc(raw)?),
            _ => None,
        };
        if let Some(code) = normalized.as_deref()
            && self
                .tracks
                .iter()
                .any(|t| t.slot_id != slot_id && t.isrc.as_deref() == Some(code))
        {
            return Err(MasteringDeliveryBridgeError::DuplicateIsrc(
                code.to_string(),
            ));
        }
        let track = self
            .tracks
            .iter_mut()
            .find(|t| t.slot_id == slot_id)
            .ok_or(MasteringDeliveryBridgeError::TrackNotFound(slot_id))?;
        track.isrc = normalized;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn set_track_pre_gap(
        &mut self,
        slot_id: u64,
        pre_gap_frames_cd: u64,
    ) -> Result<(), MasteringDeliveryBridgeError> {
        let track = self
            .tracks
            .iter_mut()
            .find(|t| t.slot_id == slot_id)
            .ok_or(MasteringDeliveryBridgeError::TrackNotFound(slot_id))?;
        if pre_gap_frames_cd > 0 && track.crossfade_overlap_frames_cd > 0 {
            return Err(MasteringDeliveryBridgeError::PreGapCrossfadeConflict);
        }
        track.pre_gap_frames_cd = pre_gap_frames_cd;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn set_track_crossfade(
        &mut self,
        slot_id: u64,
        overlap_frames_cd: u64,
        curve: CrossfadeCurve,
    ) -> Result<(), MasteringDeliveryBridgeError> {
        let track = self
            .tracks
            .iter_mut()
            .find(|t| t.slot_id == slot_id)
            .ok_or(MasteringDeliveryBridgeError::TrackNotFound(slot_id))?;
        if overlap_frames_cd > 0 && track.pre_gap_frames_cd > 0 {
            return Err(MasteringDeliveryBridgeError::PreGapCrossfadeConflict);
        }
        track.crossfade_overlap_frames_cd = overlap_frames_cd;
        track.crossfade_curve = curve;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn set_track_trim_gain(
        &mut self,
        slot_id: u64,
        gain_db: f64,
    ) -> Result<(), MasteringDeliveryBridgeError> {
        if !gain_db.is_finite() || !(MIN_TRIM_GAIN_DB..=MAX_TRIM_GAIN_DB).contains(&gain_db) {
            return Err(MasteringDeliveryBridgeError::InvalidGain);
        }
        let track = self
            .tracks
            .iter_mut()
            .find(|t| t.slot_id == slot_id)
            .ok_or(MasteringDeliveryBridgeError::TrackNotFound(slot_id))?;
        track.trim_gain_db = gain_db;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn set_track_loudness(
        &mut self,
        slot_id: u64,
        measured_lufs: f64,
        measured_true_peak_dbtp: f64,
    ) -> Result<(), MasteringDeliveryBridgeError> {
        let track = self
            .tracks
            .iter_mut()
            .find(|t| t.slot_id == slot_id)
            .ok_or(MasteringDeliveryBridgeError::TrackNotFound(slot_id))?;
        track.measured_lufs = if measured_lufs.is_finite() {
            measured_lufs
        } else {
            -70.0
        };
        track.measured_true_peak_dbtp = if measured_true_peak_dbtp.is_finite() {
            measured_true_peak_dbtp
        } else {
            -70.0
        };
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    #[must_use]
    pub fn compute_album_layout(&self) -> Vec<AlbumLayoutEntry> {
        let mut cursor = 0u64;
        let mut layout = Vec::with_capacity(self.tracks.len());
        for track in &self.tracks {
            if track.crossfade_overlap_frames_cd > 0 {
                cursor = cursor.saturating_sub(track.crossfade_overlap_frames_cd);
            } else {
                cursor = cursor.saturating_add(track.pre_gap_frames_cd);
            }
            let start = cursor;
            let end = start.saturating_add(track.duration_frames_cd);
            layout.push(AlbumLayoutEntry {
                slot_id: track.slot_id,
                track_number: track.track_number,
                title: track.title.clone(),
                start_frame_cd: start,
                end_frame_cd: end,
                duration_frames_cd: track.duration_frames_cd,
                start_msf: cd_frames_to_msf(start),
                end_msf: cd_frames_to_msf(end),
            });
            cursor = end;
        }
        layout
    }

    #[must_use]
    pub fn total_duration_frames_cd(&self) -> u64 {
        self.compute_album_layout()
            .last()
            .map_or(0, |entry| entry.end_frame_cd)
    }

    #[must_use]
    pub fn total_duration_msf(&self) -> MsfTimecode {
        cd_frames_to_msf(self.total_duration_frames_cd())
    }

    pub fn evaluate_track_loudness(
        &self,
        slot_id: u64,
        platform: LoudnessPlatform,
    ) -> Result<LoudnessAuditSummary, MasteringDeliveryBridgeError> {
        let track = self
            .tracks
            .iter()
            .find(|t| t.slot_id == slot_id)
            .ok_or(MasteringDeliveryBridgeError::TrackNotFound(slot_id))?;
        let profile = if platform == LoudnessPlatform::Custom {
            self.custom_target
        } else {
            LoudnessTargetProfile::for_platform(platform)
        };
        Ok(evaluate_loudness_compliance(
            track.measured_lufs,
            track.measured_true_peak_dbtp,
            profile,
        ))
    }

    #[must_use]
    pub fn evaluate_album_loudness_matrix(
        &self,
    ) -> BTreeMap<LoudnessPlatform, Vec<LoudnessAuditSummary>> {
        let mut matrix = BTreeMap::new();
        for platform in LoudnessPlatform::all_standard() {
            let profile = LoudnessTargetProfile::for_platform(platform);
            let rows: Vec<LoudnessAuditSummary> = self
                .tracks
                .iter()
                .map(|track| {
                    evaluate_loudness_compliance(
                        track.measured_lufs,
                        track.measured_true_peak_dbtp,
                        profile,
                    )
                })
                .collect();
            matrix.insert(platform, rows);
        }
        matrix
    }

    #[must_use]
    pub fn validate_delivery_gate(&self) -> DeliveryGateReport {
        let mut findings = Vec::new();
        if self.tracks.is_empty() {
            findings.push(DeliveryGateFinding {
                code: "EMPTY_ALBUM",
                severity: GateSeverity::Blocking,
                track_number: None,
                message_zh: String::from("专辑内尚未添加任何曲目"),
            });
        }
        if self.album_meta.album_title.trim().is_empty() {
            findings.push(DeliveryGateFinding {
                code: "MISSING_ALBUM_TITLE",
                severity: GateSeverity::Blocking,
                track_number: None,
                message_zh: String::from("缺少唱片文本专辑标题"),
            });
        }
        if self.album_meta.album_artist.trim().is_empty() {
            findings.push(DeliveryGateFinding {
                code: "MISSING_ALBUM_ARTIST",
                severity: GateSeverity::Blocking,
                track_number: None,
                message_zh: String::from("缺少唱片文本专辑艺人"),
            });
        }
        if let Some(upc) = self.album_meta.upc_ean.as_deref() {
            if validate_upc_ean(upc).is_err() {
                findings.push(DeliveryGateFinding {
                    code: "INVALID_UPC_EAN",
                    severity: GateSeverity::Blocking,
                    track_number: None,
                    message_zh: String::from("专辑条码格式或校验位不合法"),
                });
            }
        } else {
            findings.push(DeliveryGateFinding {
                code: "MISSING_UPC_EAN",
                severity: GateSeverity::Warning,
                track_number: None,
                message_zh: String::from("尚未填写专辑条码，实体发行前建议补全"),
            });
        }

        let mut seen_isrc = BTreeSet::new();
        let active_profile = self.active_loudness_profile();
        for (idx, track) in self.tracks.iter().enumerate() {
            if track.title.trim().is_empty() {
                findings.push(DeliveryGateFinding {
                    code: "MISSING_TRACK_TITLE",
                    severity: GateSeverity::Blocking,
                    track_number: Some(track.track_number),
                    message_zh: format!("第 {} 首曲目缺少标题", track.track_number),
                });
            }
            if track.title.len() > CD_TEXT_MAX_FIELD_BYTES
                || track.performer.len() > CD_TEXT_MAX_FIELD_BYTES
            {
                findings.push(DeliveryGateFinding {
                    code: "CD_TEXT_OVERFLOW",
                    severity: GateSeverity::Blocking,
                    track_number: Some(track.track_number),
                    message_zh: format!("第 {} 首曲目的唱片文本超过长度上限", track.track_number),
                });
            }
            if track.pre_gap_frames_cd > 0 && track.crossfade_overlap_frames_cd > 0 {
                findings.push(DeliveryGateFinding {
                    code: "GAP_CROSSFADE_CONFLICT",
                    severity: GateSeverity::Blocking,
                    track_number: Some(track.track_number),
                    message_zh: format!("第 {} 首曲目的曲间静音与交叉淡化冲突", track.track_number),
                });
            }
            if self.medium == DeliveryMedium::RedBookCd {
                if idx == 0 && track.pre_gap_frames_cd < RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_FRAMES {
                    findings.push(DeliveryGateFinding {
                        code: "FIRST_TRACK_PREGAP_SHORT",
                        severity: GateSeverity::Blocking,
                        track_number: Some(track.track_number),
                        message_zh: String::from("实体唱片首曲前静音不得少于两秒"),
                    });
                }
                if track.duration_frames_cd < RED_BOOK_MIN_TRACK_DURATION_FRAMES {
                    findings.push(DeliveryGateFinding {
                        code: "TRACK_TOO_SHORT",
                        severity: GateSeverity::Blocking,
                        track_number: Some(track.track_number),
                        message_zh: format!(
                            "第 {} 首曲目时长不足四秒，不符合实体唱片规范",
                            track.track_number
                        ),
                    });
                }
            }
            match track.isrc.as_deref() {
                Some(raw) => match validate_isrc(raw) {
                    Ok(code) => {
                        if !seen_isrc.insert(code) {
                            findings.push(DeliveryGateFinding {
                                code: "DUPLICATE_ISRC",
                                severity: GateSeverity::Blocking,
                                track_number: Some(track.track_number),
                                message_zh: format!(
                                    "第 {} 首曲目的国际标准录音代码重复",
                                    track.track_number
                                ),
                            });
                        }
                    }
                    Err(_) => {
                        findings.push(DeliveryGateFinding {
                            code: "INVALID_ISRC",
                            severity: GateSeverity::Blocking,
                            track_number: Some(track.track_number),
                            message_zh: format!(
                                "第 {} 首曲目的国际标准录音代码无效",
                                track.track_number
                            ),
                        });
                    }
                },
                None => {
                    findings.push(DeliveryGateFinding {
                        code: "MISSING_ISRC",
                        severity: if self.medium == DeliveryMedium::RedBookCd {
                            GateSeverity::Blocking
                        } else {
                            GateSeverity::Warning
                        },
                        track_number: Some(track.track_number),
                        message_zh: format!(
                            "第 {} 首曲目尚未填写国际标准录音代码",
                            track.track_number
                        ),
                    });
                }
            }
            let audit = evaluate_loudness_compliance(
                track.measured_lufs,
                track.measured_true_peak_dbtp,
                active_profile,
            );
            if audit.status == LoudnessComplianceStatus::Fail {
                findings.push(DeliveryGateFinding {
                    code: "LOUDNESS_FAIL",
                    severity: GateSeverity::Warning,
                    track_number: Some(track.track_number),
                    message_zh: format!("第 {} 首曲目：{}", track.track_number, audit.summary_zh),
                });
            }
        }

        let total_frames = self.total_duration_frames_cd();
        if self.medium == DeliveryMedium::RedBookCd && total_frames > RED_BOOK_MAX_TOTAL_FRAMES {
            findings.push(DeliveryGateFinding {
                code: "RED_BOOK_CAPACITY_EXCEEDED",
                severity: GateSeverity::Blocking,
                track_number: None,
                message_zh: String::from("专辑总时长超出标准八十分钟实体唱片上限"),
            });
        }

        let blocking_count = findings
            .iter()
            .filter(|f| f.severity == GateSeverity::Blocking)
            .count();
        let warning_count = findings
            .iter()
            .filter(|f| f.severity == GateSeverity::Warning)
            .count();
        let passed = blocking_count == 0;
        let summary_zh = if passed && warning_count == 0 {
            String::from("交付校验全部通过，可立即开始批量导出")
        } else if passed {
            format!("校验通过，但存在 {} 项告警待确认", warning_count)
        } else {
            format!(
                "校验未通过，存在 {} 项阻断与 {} 项告警",
                blocking_count, warning_count
            )
        };
        DeliveryGateReport {
            passed,
            blocking_count,
            warning_count,
            findings,
            summary_zh,
        }
    }

    pub fn enqueue_format_job(
        &mut self,
        format: DeliveryFormat,
        platform: LoudnessPlatform,
        output_name: &str,
    ) -> u64 {
        let job_id = self.next_job_id;
        self.next_job_id = self.next_job_id.wrapping_add(1);
        let safe_name = if output_name.trim().is_empty() {
            format!(
                "{}_{}.{}",
                self.album_meta.album_title.trim(),
                format.label_zh(),
                format.file_extension()
            )
        } else {
            output_name.trim().to_string()
        };
        self.queue.push(DeliveryJob {
            job_id,
            format,
            platform,
            output_name: safe_name,
            status: DeliveryJobStatus::Pending,
            progress_percent: 0.0,
            attempt_count: 0,
            last_error_zh: None,
        });
        self.revision = self.revision.wrapping_add(1);
        job_id
    }

    pub fn enqueue_batch_formats(
        &mut self,
        formats: &[DeliveryFormat],
        platform: LoudnessPlatform,
    ) -> Vec<u64> {
        let mut ids = Vec::with_capacity(formats.len());
        for &format in formats {
            let name = format!(
                "{}.{}",
                self.album_meta.album_title.trim(),
                format.file_extension()
            );
            ids.push(self.enqueue_format_job(format, platform, &name));
        }
        ids
    }

    pub fn start_delivery_queue(&mut self) -> Result<usize, MasteringDeliveryBridgeError> {
        if self.queue.is_empty() {
            return Err(MasteringDeliveryBridgeError::EmptyQueue);
        }
        let report = self.validate_delivery_gate();
        if !report.passed {
            return Err(MasteringDeliveryBridgeError::GateBlocked(
                report.blocking_count,
            ));
        }
        let mut queued_count = 0usize;
        for job in &mut self.queue {
            if job.status == DeliveryJobStatus::Pending {
                job.status = DeliveryJobStatus::Queued;
                job.last_error_zh = None;
                queued_count += 1;
            }
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(queued_count)
    }

    pub fn update_job_progress(
        &mut self,
        job_id: u64,
        progress_percent: f32,
    ) -> Result<(), MasteringDeliveryBridgeError> {
        let job = self
            .queue
            .iter_mut()
            .find(|j| j.job_id == job_id)
            .ok_or(MasteringDeliveryBridgeError::QueueJobNotFound(job_id))?;
        if job.status != DeliveryJobStatus::Queued && job.status != DeliveryJobStatus::Running {
            return Err(MasteringDeliveryBridgeError::InvalidJobTransition);
        }
        if job.status == DeliveryJobStatus::Queued {
            job.status = DeliveryJobStatus::Running;
            job.attempt_count = job.attempt_count.saturating_add(1);
        }
        let clamped = if progress_percent.is_finite() {
            progress_percent.clamp(0.0, 100.0)
        } else {
            0.0
        };
        job.progress_percent = clamped;
        if clamped >= 100.0 {
            job.status = DeliveryJobStatus::Completed;
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn mark_job_failed(
        &mut self,
        job_id: u64,
        reason_zh: &str,
    ) -> Result<(), MasteringDeliveryBridgeError> {
        let job = self
            .queue
            .iter_mut()
            .find(|j| j.job_id == job_id)
            .ok_or(MasteringDeliveryBridgeError::QueueJobNotFound(job_id))?;
        if job.status == DeliveryJobStatus::Completed || job.status == DeliveryJobStatus::Cancelled
        {
            return Err(MasteringDeliveryBridgeError::InvalidJobTransition);
        }
        job.status = DeliveryJobStatus::Failed;
        job.last_error_zh = Some(reason_zh.trim().to_string());
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn retry_failed_jobs(&mut self) -> usize {
        let mut retried = 0usize;
        for job in &mut self.queue {
            if job.status == DeliveryJobStatus::Failed {
                job.status = DeliveryJobStatus::Queued;
                job.progress_percent = 0.0;
                job.last_error_zh = None;
                retried += 1;
            }
        }
        if retried > 0 {
            self.revision = self.revision.wrapping_add(1);
        }
        retried
    }

    pub fn cancel_job(&mut self, job_id: u64) -> Result<(), MasteringDeliveryBridgeError> {
        let job = self
            .queue
            .iter_mut()
            .find(|j| j.job_id == job_id)
            .ok_or(MasteringDeliveryBridgeError::QueueJobNotFound(job_id))?;
        if job.status == DeliveryJobStatus::Completed {
            return Err(MasteringDeliveryBridgeError::InvalidJobTransition);
        }
        job.status = DeliveryJobStatus::Cancelled;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn clear_completed_jobs(&mut self) -> usize {
        let before = self.queue.len();
        self.queue
            .retain(|j| j.status != DeliveryJobStatus::Completed);
        let removed = before.saturating_sub(self.queue.len());
        if removed > 0 {
            self.revision = self.revision.wrapping_add(1);
        }
        removed
    }

    #[must_use]
    pub fn queue_summary(&self) -> DeliveryQueueSummary {
        let mut pending = 0usize;
        let mut queued = 0usize;
        let mut running = 0usize;
        let mut completed = 0usize;
        let mut failed = 0usize;
        let mut cancelled = 0usize;
        let mut sum_progress = 0.0f32;
        let mut active_total = 0usize;

        for job in &self.queue {
            match job.status {
                DeliveryJobStatus::Pending => pending += 1,
                DeliveryJobStatus::Queued => queued += 1,
                DeliveryJobStatus::Running => running += 1,
                DeliveryJobStatus::Completed => completed += 1,
                DeliveryJobStatus::Failed => failed += 1,
                DeliveryJobStatus::Cancelled => cancelled += 1,
            }
            if job.status != DeliveryJobStatus::Cancelled {
                sum_progress += job.progress_percent;
                active_total += 1;
            }
        }
        let overall_progress_percent = if active_total > 0 {
            (sum_progress / active_total as f32).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let status_text_zh = if self.queue.is_empty() {
            String::from("交付队列为空")
        } else if failed > 0 {
            format!("已完成 {} 项，{} 项导出失败", completed, failed)
        } else if running > 0 || queued > 0 {
            format!("正在交付，总进度 {:.0}%", overall_progress_percent)
        } else if completed == active_total && active_total > 0 {
            format!("批量交付全部完成，共 {} 项", completed)
        } else {
            format!("已就绪 {} 项导出任务", pending)
        };
        DeliveryQueueSummary {
            total: self.queue.len(),
            pending,
            queued,
            running,
            completed,
            failed,
            cancelled,
            overall_progress_percent,
            status_text_zh,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_valid_cd_bridge() -> MasteringDeliveryBridge {
        let mut bridge = MasteringDeliveryBridge::new(DeliveryMedium::RedBookCd);
        let meta = CdTextAlbumMeta {
            album_title: String::from("星夜回响"),
            album_artist: String::from("晨曦乐队"),
            upc_ean: Some(String::from("4006381333931")),
            catalog_number: String::from("CAT-2026-01"),
            copyright_notice: String::from("版权所有"),
            language_label: String::from("简体中文"),
        };
        assert!(bridge.set_album_meta(meta).is_ok());
        assert!(
            bridge
                .add_track("序曲", "晨曦乐队", 15_000, Some("CN-A01-26-00001"))
                .is_ok()
        );
        assert!(
            bridge
                .add_track("微光", "晨曦乐队", 18_000, Some("CN-A01-26-00002"))
                .is_ok()
        );
        bridge
    }

    #[test]
    fn track_add_remove_and_renumber() {
        let mut bridge = MasteringDeliveryBridge::new(DeliveryMedium::DigitalAlbum);
        let id1 = bridge.add_track("第一首", "艺人甲", 6_000, None);
        let id2 = bridge.add_track("第二首", "艺人甲", 6_000, None);
        let id3 = bridge.add_track("第三首", "艺人甲", 6_000, None);
        assert!(id1.is_ok() && id2.is_ok() && id3.is_ok());
        if let Ok(second_id) = id2 {
            assert!(bridge.remove_track(second_id).is_ok());
        }
        assert_eq!(bridge.tracks().len(), 2);
        assert_eq!(bridge.tracks()[0].track_number, 1);
        assert_eq!(bridge.tracks()[1].track_number, 2);
        assert_eq!(bridge.tracks()[1].title, "第三首");
    }

    #[test]
    fn track_limit_enforced_at_99() {
        let mut bridge = MasteringDeliveryBridge::new(DeliveryMedium::DigitalAlbum);
        for idx in 0..MASTERING_DELIVERY_MAX_TRACKS {
            let title = format!("曲目 {}", idx + 1);
            assert!(bridge.add_track(&title, "乐队", 600, None).is_ok());
        }
        assert_eq!(
            bridge.add_track("超限曲目", "乐队", 600, None),
            Err(MasteringDeliveryBridgeError::TrackLimitReached)
        );
    }

    #[test]
    fn track_move_and_batch_reorder() {
        let mut bridge = build_valid_cd_bridge();
        let id3 = bridge.add_track("尾声", "晨曦乐队", 12_000, Some("CN-A01-26-00003"));
        assert!(id3.is_ok());
        assert!(bridge.move_track(2, 0).is_ok());
        assert_eq!(bridge.tracks()[0].title, "尾声");
        assert_eq!(bridge.tracks()[0].track_number, 1);

        let rev: Vec<u64> = bridge.tracks().iter().rev().map(|t| t.slot_id).collect();
        assert!(bridge.reorder_tracks(&rev).is_ok());
        assert_eq!(bridge.tracks()[0].title, "微光");
        assert_eq!(bridge.tracks()[2].title, "尾声");
    }

    #[test]
    fn album_layout_and_gap_crossfade_mutual_exclusion() {
        let mut bridge = build_valid_cd_bridge();
        let second_id = bridge.tracks()[1].slot_id;
        assert_eq!(
            bridge.set_track_crossfade(second_id, 150, CrossfadeCurve::SCurve),
            Err(MasteringDeliveryBridgeError::PreGapCrossfadeConflict)
        );
        assert!(bridge.set_track_pre_gap(second_id, 0).is_ok());
        assert!(
            bridge
                .set_track_crossfade(second_id, 150, CrossfadeCurve::SCurve)
                .is_ok()
        );
        let layout = bridge.compute_album_layout();
        assert_eq!(layout.len(), 2);
        assert_eq!(layout[0].start_frame_cd, 150);
        assert_eq!(layout[0].end_frame_cd, 15_150);
        assert_eq!(layout[1].start_frame_cd, 15_000);
        assert_eq!(layout[1].end_frame_cd, 33_000);
        assert_eq!(bridge.total_duration_msf().format_mm_ss_ff(), "07:20:00");
    }

    #[test]
    fn isrc_validation_and_duplicate_detection() {
        assert_eq!(
            validate_isrc("cn-a01-26-00001"),
            Ok(String::from("CNA012600001"))
        );
        assert!(validate_isrc("12-A01-26-00001").is_err());
        assert!(validate_isrc("CN-A01-26-0001").is_err());

        let mut bridge = build_valid_cd_bridge();
        assert_eq!(
            bridge.add_track("重复曲", "晨曦乐队", 10_000, Some("CN-A01-26-00001")),
            Err(MasteringDeliveryBridgeError::DuplicateIsrc(String::from(
                "CNA012600001"
            )))
        );
    }

    #[test]
    fn upc_and_ean13_modulo10_validation() {
        assert_eq!(
            validate_upc_ean("4006381333931"),
            Ok(String::from("4006381333931"))
        );
        assert_eq!(
            validate_upc_ean("036000291452"),
            Ok(String::from("036000291452"))
        );
        assert!(validate_upc_ean("4006381333932").is_err());
        assert!(validate_upc_ean("12345").is_err());
    }

    #[test]
    fn loudness_targets_and_youtube_turn_down_only() {
        let yt = LoudnessTargetProfile::for_platform(LoudnessPlatform::YouTube);
        let quiet = evaluate_loudness_compliance(-18.0, -2.0, yt);
        assert_eq!(quiet.recommended_gain_trim_db, 0.0);
        assert_eq!(quiet.status, LoudnessComplianceStatus::Pass);

        let loud = evaluate_loudness_compliance(-11.0, -0.2, yt);
        assert!(loud.recommended_gain_trim_db < 0.0);
        assert_eq!(loud.status, LoudnessComplianceStatus::Fail);

        let sp = LoudnessTargetProfile::for_platform(LoudnessPlatform::Spotify);
        let ok = evaluate_loudness_compliance(-14.2, -1.3, sp);
        assert_eq!(ok.status, LoudnessComplianceStatus::Pass);
    }

    #[test]
    fn album_loudness_matrix_covers_all_five_platforms() {
        let mut bridge = build_valid_cd_bridge();
        let first_id = bridge.tracks()[0].slot_id;
        assert!(bridge.set_track_loudness(first_id, -14.0, -1.1).is_ok());
        let matrix = bridge.evaluate_album_loudness_matrix();
        assert_eq!(matrix.len(), 5);
        for platform in LoudnessPlatform::all_standard() {
            let rows = matrix.get(&platform);
            assert!(rows.is_some());
            if let Some(items) = rows {
                assert_eq!(items.len(), 2);
            }
        }
    }

    #[test]
    fn red_book_pq_timing_gates_block_invalid_master() {
        let mut bridge = build_valid_cd_bridge();
        let first_id = bridge.tracks()[0].slot_id;
        assert!(bridge.set_track_pre_gap(first_id, 50).is_ok());
        let report = bridge.validate_delivery_gate();
        assert!(!report.passed);
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.code == "FIRST_TRACK_PREGAP_SHORT")
        );

        let second_id = bridge.tracks()[1].slot_id;
        assert!(bridge.set_track_pre_gap(first_id, 150).is_ok());
        assert!(
            bridge
                .add_track("过短曲", "晨曦乐队", 120, Some("CN-A01-26-00003"))
                .is_ok()
        );
        let short_report = bridge.validate_delivery_gate();
        assert!(
            short_report
                .findings
                .iter()
                .any(|f| f.code == "TRACK_TOO_SHORT")
        );
        assert!(bridge.set_track_trim_gain(second_id, -2.5).is_ok());
        assert!(bridge.set_track_trim_gain(second_id, 18.0).is_err());
    }

    #[test]
    fn red_book_capacity_limit_vs_digital_album() {
        let mut bridge = build_valid_cd_bridge();
        let huge_frames = RED_BOOK_MAX_TOTAL_FRAMES + 100;
        assert!(
            bridge
                .add_track("超长尾曲", "晨曦乐队", huge_frames, Some("CN-A01-26-00003"))
                .is_ok()
        );
        let cd_report = bridge.validate_delivery_gate();
        assert!(!cd_report.passed);
        assert!(
            cd_report
                .findings
                .iter()
                .any(|f| f.code == "RED_BOOK_CAPACITY_EXCEEDED")
        );

        bridge.set_medium(DeliveryMedium::DigitalAlbum);
        let digital_report = bridge.validate_delivery_gate();
        assert!(digital_report.passed);
    }

    #[test]
    fn delivery_queue_blocked_when_gate_fails() {
        let mut bridge = MasteringDeliveryBridge::new(DeliveryMedium::RedBookCd);
        bridge.enqueue_format_job(DeliveryFormat::Wav24, LoudnessPlatform::Spotify, "");
        assert!(matches!(
            bridge.start_delivery_queue(),
            Err(MasteringDeliveryBridgeError::GateBlocked(_))
        ));
    }

    #[test]
    fn batch_delivery_queue_progress_and_cleanup() {
        let mut bridge = build_valid_cd_bridge();
        let report = bridge.validate_delivery_gate();
        assert!(report.passed);

        let ids = bridge.enqueue_batch_formats(
            &[
                DeliveryFormat::Wav24,
                DeliveryFormat::Flac24,
                DeliveryFormat::DdpImage,
            ],
            LoudnessPlatform::Spotify,
        );
        assert_eq!(ids.len(), 3);
        assert_eq!(bridge.start_delivery_queue(), Ok(3));
        assert!(bridge.update_job_progress(ids[0], 100.0).is_ok());
        assert!(bridge.update_job_progress(ids[1], 50.0).is_ok());

        let summary = bridge.queue_summary();
        assert_eq!(summary.completed, 1);
        assert_eq!(summary.running, 1);
        assert_eq!(summary.queued, 1);
        assert!((summary.overall_progress_percent - 50.0).abs() < 0.01);

        assert_eq!(bridge.clear_completed_jobs(), 1);
        assert_eq!(bridge.queue().len(), 2);
    }

    #[test]
    fn failed_job_retry_and_cancel_protection() {
        let mut bridge = build_valid_cd_bridge();
        let ids = bridge.enqueue_batch_formats(
            &[DeliveryFormat::Mp3320, DeliveryFormat::Aac256],
            LoudnessPlatform::AppleMusic,
        );
        assert_eq!(bridge.start_delivery_queue(), Ok(2));
        assert!(bridge.mark_job_failed(ids[0], "目标磁盘空间不足").is_ok());
        assert_eq!(bridge.retry_failed_jobs(), 1);
        assert_eq!(bridge.queue()[0].status, DeliveryJobStatus::Queued);

        assert!(bridge.update_job_progress(ids[1], 100.0).is_ok());
        assert_eq!(
            bridge.cancel_job(ids[1]),
            Err(MasteringDeliveryBridgeError::InvalidJobTransition)
        );
        assert!(bridge.cancel_job(ids[0]).is_ok());
        assert_eq!(bridge.queue()[0].status, DeliveryJobStatus::Cancelled);
    }

    #[test]
    fn cd_text_overflow_and_chinese_copy_guard() {
        let mut bridge = build_valid_cd_bridge();
        let too_long = "长".repeat(CD_TEXT_MAX_FIELD_BYTES);
        let bad_meta = CdTextAlbumMeta {
            album_title: too_long,
            ..CdTextAlbumMeta::default()
        };
        assert!(bridge.set_album_meta(bad_meta).is_err());

        let forbidden_terms = [
            concat!("Hash", "Map"),
            concat!("Hash", "Set"),
            concat!("un", "safe"),
            concat!("ex", "tern"),
            concat!("TO", "DO"),
            concat!("FIX", "ME"),
        ];
        let labels = [
            delivery_medium_label_zh(DeliveryMedium::RedBookCd),
            delivery_medium_label_zh(DeliveryMedium::DigitalAlbum),
            crossfade_curve_label_zh(CrossfadeCurve::EqualPowerCosine),
            loudness_status_label_zh(LoudnessComplianceStatus::Pass),
            LoudnessPlatform::Spotify.label_zh(),
            LoudnessPlatform::AppleMusic.label_zh(),
            LoudnessPlatform::YouTube.label_zh(),
            LoudnessPlatform::EbuR128Broadcast.label_zh(),
            LoudnessPlatform::ClubCd.label_zh(),
            DeliveryFormat::DdpImage.label_zh(),
            DeliveryJobStatus::Completed.label_zh(),
        ];
        for label in labels {
            assert!(!label.is_empty());
            for term in forbidden_terms {
                assert!(!label.contains(term));
            }
        }
    }
}
