use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Write as _};

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const SHA256_INIT: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

const ALLOWED_EXTENSIONS: [&str; 3] = ["wav", "flac", "aiff"];
const MAX_STEM_FILENAME_LEN: usize = 160;
const DURATION_TOLERANCE_MS: u64 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QcError {
    EmptyField(&'static str),
    InvalidProjectSlug(String),
    InvalidVersionTag(String),
    InvalidMetric {
        stem_id: String,
        field: &'static str,
    },
    InvalidWaiverTransition {
        from: WaiverStatus,
        to: WaiverStatus,
    },
    WaiverNotFound(String),
    DuplicateWaiverId(String),
    NonWaivableRule(QcRuleId),
    WaiverScopeMismatch {
        waiver_id: String,
    },
    PackageBlockedByFindings {
        blocker_count: usize,
    },
    PackageAlreadySealed,
    ChecksumFormatInvalid {
        stem_id: String,
    },
    InvalidStemIndex {
        stem_id: String,
    },
}

impl fmt::Display for QcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField(field) => write!(f, "字段不能为空: {field}"),
            Self::InvalidProjectSlug(slug) => {
                write!(f, "项目标识格式无效，仅允许小写字母、数字与连字符: {slug}")
            }
            Self::InvalidVersionTag(tag) => {
                write!(
                    f,
                    "版本标签格式无效，仅允许字母、数字、点、连字符与下划线: {tag}"
                )
            }
            Self::InvalidMetric { stem_id, field } => {
                write!(f, "分轨 {stem_id} 的指标 {field} 不是有效有限数值")
            }
            Self::InvalidWaiverTransition { from, to } => {
                write!(f, "豁免单状态流转非法: {} -> {}", from.as_zh(), to.as_zh())
            }
            Self::WaiverNotFound(id) => write!(f, "未找到豁免单: {id}"),
            Self::DuplicateWaiverId(id) => write!(f, "豁免单标识重复: {id}"),
            Self::NonWaivableRule(rule) => {
                write!(f, "规则 {} 属于硬性结构阻断项，禁止豁免", rule.as_zh())
            }
            Self::WaiverScopeMismatch { waiver_id } => {
                write!(f, "豁免单 {waiver_id} 的适用规则或分轨与失败项不匹配")
            }
            Self::PackageBlockedByFindings { blocker_count } => {
                write!(
                    f,
                    "交付包仍存在 {blocker_count} 项未豁免的阻断级 QC 失败，禁止封包"
                )
            }
            Self::PackageAlreadySealed => write!(f, "交付包已完成封包锁定，禁止继续修改"),
            Self::ChecksumFormatInvalid { stem_id } => {
                write!(
                    f,
                    "分轨 {stem_id} 的校验和必须为 64 位十六进制 SHA-256 字符串"
                )
            }
            Self::InvalidStemIndex { stem_id } => {
                write!(f, "分轨 {stem_id} 的序号必须大于 0")
            }
        }
    }
}

impl Error for QcError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeliveryTarget {
    Streaming,
    Broadcast,
    Cinema,
    MasterArchive,
}

impl DeliveryTarget {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Streaming => "streaming",
            Self::Broadcast => "broadcast",
            Self::Cinema => "cinema",
            Self::MasterArchive => "master_archive",
        }
    }

    pub fn as_zh(self) -> &'static str {
        match self {
            Self::Streaming => "流媒体",
            Self::Broadcast => "广播",
            Self::Cinema => "电影",
            Self::MasterArchive => "母带归档",
        }
    }

    pub fn default_profile(self) -> LoudnessProfile {
        match self {
            Self::Streaming => LoudnessProfile {
                target: self,
                target_lufs: -14.0,
                loudness_tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                allowed_sample_rates_hz: BTreeSet::from([44_100, 48_000]),
                allowed_bit_depths: BTreeSet::from([16, 24]),
                max_head_silence_ms: 500,
                max_tail_silence_ms: 1_500,
                max_dc_offset: 0.002,
                allow_clipped_samples: false,
            },
            Self::Broadcast => LoudnessProfile {
                target: self,
                target_lufs: -23.0,
                loudness_tolerance_lu: 0.5,
                max_true_peak_dbtp: -2.0,
                allowed_sample_rates_hz: BTreeSet::from([48_000]),
                allowed_bit_depths: BTreeSet::from([24]),
                max_head_silence_ms: 250,
                max_tail_silence_ms: 1_000,
                max_dc_offset: 0.001,
                allow_clipped_samples: false,
            },
            Self::Cinema => LoudnessProfile {
                target: self,
                target_lufs: -24.0,
                loudness_tolerance_lu: 1.5,
                max_true_peak_dbtp: -1.0,
                allowed_sample_rates_hz: BTreeSet::from([48_000, 96_000]),
                allowed_bit_depths: BTreeSet::from([24]),
                max_head_silence_ms: 1_000,
                max_tail_silence_ms: 2_000,
                max_dc_offset: 0.001,
                allow_clipped_samples: false,
            },
            Self::MasterArchive => LoudnessProfile {
                target: self,
                target_lufs: -16.0,
                loudness_tolerance_lu: 2.0,
                max_true_peak_dbtp: -1.0,
                allowed_sample_rates_hz: BTreeSet::from([48_000, 88_200, 96_000, 192_000]),
                allowed_bit_depths: BTreeSet::from([24, 32]),
                max_head_silence_ms: 2_000,
                max_tail_silence_ms: 3_000,
                max_dc_offset: 0.0005,
                allow_clipped_samples: false,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessProfile {
    pub target: DeliveryTarget,
    pub target_lufs: f64,
    pub loudness_tolerance_lu: f64,
    pub max_true_peak_dbtp: f64,
    pub allowed_sample_rates_hz: BTreeSet<u32>,
    pub allowed_bit_depths: BTreeSet<u16>,
    pub max_head_silence_ms: u64,
    pub max_tail_silence_ms: u64,
    pub max_dc_offset: f64,
    pub allow_clipped_samples: bool,
}

impl LoudnessProfile {
    pub fn check_loudness(&self, integrated_lufs: f64) -> Result<LoudnessEvaluation, QcError> {
        if !integrated_lufs.is_finite() {
            return Err(QcError::InvalidMetric {
                stem_id: "global".to_string(),
                field: "integrated_lufs",
            });
        }
        let delta_lu = integrated_lufs - self.target_lufs;
        let passed = delta_lu.abs() <= self.loudness_tolerance_lu + 1e-9;
        Ok(LoudnessEvaluation {
            measured_lufs: integrated_lufs,
            target_lufs: self.target_lufs,
            delta_lu,
            tolerance_lu: self.loudness_tolerance_lu,
            passed,
        })
    }

    pub fn check_true_peak(&self, true_peak_dbtp: f64) -> Result<TruePeakEvaluation, QcError> {
        if !true_peak_dbtp.is_finite() {
            return Err(QcError::InvalidMetric {
                stem_id: "global".to_string(),
                field: "true_peak_dbtp",
            });
        }
        let margin_db = self.max_true_peak_dbtp - true_peak_dbtp;
        let passed = true_peak_dbtp <= self.max_true_peak_dbtp + 1e-9;
        Ok(TruePeakEvaluation {
            measured_dbtp: true_peak_dbtp,
            max_dbtp: self.max_true_peak_dbtp,
            margin_db,
            passed,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessEvaluation {
    pub measured_lufs: f64,
    pub target_lufs: f64,
    pub delta_lu: f64,
    pub tolerance_lu: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TruePeakEvaluation {
    pub measured_dbtp: f64,
    pub max_dbtp: f64,
    pub margin_db: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemRole {
    MasterMix,
    Instrumental,
    Acapella,
    Drums,
    Bass,
    Vocals,
    Harmony,
    Synth,
    Guitar,
    Fx,
}

impl StemRole {
    pub fn as_slug(self) -> &'static str {
        match self {
            Self::MasterMix => "master",
            Self::Instrumental => "instrumental",
            Self::Acapella => "acapella",
            Self::Drums => "drums",
            Self::Bass => "bass",
            Self::Vocals => "vocals",
            Self::Harmony => "harmony",
            Self::Synth => "synth",
            Self::Guitar => "guitar",
            Self::Fx => "fx",
        }
    }

    pub fn as_zh(self) -> &'static str {
        match self {
            Self::MasterMix => "母带混音",
            Self::Instrumental => "伴奏",
            Self::Acapella => "清唱",
            Self::Drums => "鼓组",
            Self::Bass => "贝斯",
            Self::Vocals => "主唱",
            Self::Harmony => "和声",
            Self::Synth => "合成器",
            Self::Guitar => "吉他",
            Self::Fx => "音效",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemAsset {
    pub stem_id: String,
    pub stem_index: u16,
    pub role: StemRole,
    pub file_name: String,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channels: u16,
    pub duration_ms: u64,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub head_silence_ms: u64,
    pub tail_silence_ms: u64,
    pub clipped_samples: u64,
    pub dc_offset: f64,
    pub byte_size: u64,
    pub expected_checksum: Option<String>,
    pub actual_checksum: String,
}

impl StemAsset {
    pub fn canonical_file_name(
        &self,
        project_slug: &str,
        version_tag: &str,
        extension: &str,
    ) -> String {
        format!(
            "{}_{}_{:02}_{}_{}hz_{}bit.{}",
            project_slug,
            version_tag,
            self.stem_index,
            self.role.as_slug(),
            self.sample_rate_hz,
            self.bit_depth,
            extension
        )
    }

    fn validate_metrics(&self) -> Result<(), QcError> {
        if self.stem_id.trim().is_empty() {
            return Err(QcError::EmptyField("stem_id"));
        }
        if self.stem_index == 0 {
            return Err(QcError::InvalidStemIndex {
                stem_id: self.stem_id.clone(),
            });
        }
        if !self.integrated_lufs.is_finite() {
            return Err(QcError::InvalidMetric {
                stem_id: self.stem_id.clone(),
                field: "integrated_lufs",
            });
        }
        if !self.true_peak_dbtp.is_finite() {
            return Err(QcError::InvalidMetric {
                stem_id: self.stem_id.clone(),
                field: "true_peak_dbtp",
            });
        }
        if !self.dc_offset.is_finite() {
            return Err(QcError::InvalidMetric {
                stem_id: self.stem_id.clone(),
                field: "dc_offset",
            });
        }
        if !is_valid_sha256_hex(&self.actual_checksum) {
            return Err(QcError::ChecksumFormatInvalid {
                stem_id: self.stem_id.clone(),
            });
        }
        if let Some(expected) = &self.expected_checksum
            && !is_valid_sha256_hex(expected)
        {
            return Err(QcError::ChecksumFormatInvalid {
                stem_id: self.stem_id.clone(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QcSeverity {
    Info,
    Warning,
    Blocker,
}

impl QcSeverity {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warning => "WARN",
            Self::Blocker => "BLOCKER",
        }
    }

    pub fn as_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Blocker => "阻断",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QcRuleId {
    EmptyPackage,
    MissingMasterMix,
    DuplicateStemId,
    LoudnessOutOfRange,
    TruePeakExceeded,
    HeadSilenceExceeded,
    TailSilenceExceeded,
    ClippingDetected,
    DcOffsetExceeded,
    UnsupportedSampleRate,
    UnsupportedBitDepth,
    SampleRateMismatch,
    BitDepthMismatch,
    DurationMismatch,
    InvalidStemNaming,
    ChecksumMismatch,
}

impl QcRuleId {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::EmptyPackage => "QC-001",
            Self::MissingMasterMix => "QC-002",
            Self::DuplicateStemId => "QC-003",
            Self::LoudnessOutOfRange => "QC-101",
            Self::TruePeakExceeded => "QC-102",
            Self::HeadSilenceExceeded => "QC-201",
            Self::TailSilenceExceeded => "QC-202",
            Self::ClippingDetected => "QC-203",
            Self::DcOffsetExceeded => "QC-204",
            Self::UnsupportedSampleRate => "QC-301",
            Self::UnsupportedBitDepth => "QC-302",
            Self::SampleRateMismatch => "QC-303",
            Self::BitDepthMismatch => "QC-304",
            Self::DurationMismatch => "QC-305",
            Self::InvalidStemNaming => "QC-401",
            Self::ChecksumMismatch => "QC-402",
        }
    }

    pub fn as_zh(self) -> &'static str {
        match self {
            Self::EmptyPackage => "交付包为空",
            Self::MissingMasterMix => "缺少母带主混分轨",
            Self::DuplicateStemId => "分轨标识重复",
            Self::LoudnessOutOfRange => "综合响度超出容差",
            Self::TruePeakExceeded => "真峰值超限",
            Self::HeadSilenceExceeded => "开头静音超长",
            Self::TailSilenceExceeded => "结尾静音超长",
            Self::ClippingDetected => "检测到削波采样",
            Self::DcOffsetExceeded => "直流偏置超限",
            Self::UnsupportedSampleRate => "采样率不符合平台标准",
            Self::UnsupportedBitDepth => "位深不符合平台标准",
            Self::SampleRateMismatch => "分轨采样率不一致",
            Self::BitDepthMismatch => "分轨位深不一致",
            Self::DurationMismatch => "分轨时长不一致",
            Self::InvalidStemNaming => "分轨命名不规范",
            Self::ChecksumMismatch => "分轨校验和不匹配",
        }
    }

    pub fn is_waivable(self) -> bool {
        !matches!(
            self,
            Self::EmptyPackage
                | Self::MissingMasterMix
                | Self::DuplicateStemId
                | Self::ChecksumMismatch
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct QcFinding {
    pub rule_id: QcRuleId,
    pub severity: QcSeverity,
    pub stem_id: String,
    pub message: String,
    pub waived_by: Option<String>,
}

impl QcFinding {
    pub fn is_active_blocker(&self) -> bool {
        self.severity == QcSeverity::Blocker && self.waived_by.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WaiverStatus {
    Pending,
    Approved,
    Rejected,
    Revoked,
    Expired,
}

impl WaiverStatus {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Approved => "APPROVED",
            Self::Rejected => "REJECTED",
            Self::Revoked => "REVOKED",
            Self::Expired => "EXPIRED",
        }
    }

    pub fn as_zh(self) -> &'static str {
        match self {
            Self::Pending => "待审批",
            Self::Approved => "已批准",
            Self::Rejected => "已驳回",
            Self::Revoked => "已撤销",
            Self::Expired => "已过期",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Pending, Self::Approved)
                | (Self::Pending, Self::Rejected)
                | (Self::Pending, Self::Expired)
                | (Self::Approved, Self::Revoked)
                | (Self::Approved, Self::Expired)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QcWaiver {
    pub waiver_id: String,
    pub rule_id: QcRuleId,
    pub stem_id: String,
    pub requested_by: String,
    pub approver: Option<String>,
    pub reason: String,
    pub decision_note: Option<String>,
    pub status: WaiverStatus,
    pub expires_at_epoch_sec: u64,
}

impl QcWaiver {
    pub fn new(
        waiver_id: String,
        rule_id: QcRuleId,
        stem_id: String,
        requested_by: String,
        reason: String,
        expires_at_epoch_sec: u64,
    ) -> Result<Self, QcError> {
        if waiver_id.trim().is_empty() {
            return Err(QcError::EmptyField("waiver_id"));
        }
        if stem_id.trim().is_empty() {
            return Err(QcError::EmptyField("stem_id"));
        }
        if requested_by.trim().is_empty() {
            return Err(QcError::EmptyField("requested_by"));
        }
        if reason.trim().is_empty() {
            return Err(QcError::EmptyField("reason"));
        }
        if !rule_id.is_waivable() {
            return Err(QcError::NonWaivableRule(rule_id));
        }
        Ok(Self {
            waiver_id,
            rule_id,
            stem_id,
            requested_by,
            approver: None,
            reason,
            decision_note: None,
            status: WaiverStatus::Pending,
            expires_at_epoch_sec,
        })
    }

    pub fn approve(&mut self, approver: String, note: String) -> Result<(), QcError> {
        if approver.trim().is_empty() {
            return Err(QcError::EmptyField("approver"));
        }
        if note.trim().is_empty() {
            return Err(QcError::EmptyField("decision_note"));
        }
        self.transition_to(WaiverStatus::Approved)?;
        self.approver = Some(approver);
        self.decision_note = Some(note);
        Ok(())
    }

    pub fn reject(&mut self, approver: String, note: String) -> Result<(), QcError> {
        if approver.trim().is_empty() {
            return Err(QcError::EmptyField("approver"));
        }
        if note.trim().is_empty() {
            return Err(QcError::EmptyField("decision_note"));
        }
        self.transition_to(WaiverStatus::Rejected)?;
        self.approver = Some(approver);
        self.decision_note = Some(note);
        Ok(())
    }

    pub fn revoke(&mut self, approver: String, note: String) -> Result<(), QcError> {
        if approver.trim().is_empty() {
            return Err(QcError::EmptyField("approver"));
        }
        if note.trim().is_empty() {
            return Err(QcError::EmptyField("decision_note"));
        }
        self.transition_to(WaiverStatus::Revoked)?;
        self.approver = Some(approver);
        self.decision_note = Some(note);
        Ok(())
    }

    pub fn refresh_expiry(&mut self, now_epoch_sec: u64) {
        if now_epoch_sec >= self.expires_at_epoch_sec
            && self.status.can_transition_to(WaiverStatus::Expired)
        {
            self.status = WaiverStatus::Expired;
        }
    }

    pub fn is_effective(&self, now_epoch_sec: u64) -> bool {
        self.status == WaiverStatus::Approved && now_epoch_sec < self.expires_at_epoch_sec
    }

    fn transition_to(&mut self, next: WaiverStatus) -> Result<(), QcError> {
        if !self.status.can_transition_to(next) {
            return Err(QcError::InvalidWaiverTransition {
                from: self.status,
                to: next,
            });
        }
        self.status = next;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageReleaseStatus {
    Draft,
    QcBlocked,
    QcPassed,
    PassedWithWaivers,
    Sealed,
}

impl PackageReleaseStatus {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::QcBlocked => "QC_BLOCKED",
            Self::QcPassed => "QC_PASSED",
            Self::PassedWithWaivers => "PASSED_WITH_WAIVERS",
            Self::Sealed => "SEALED",
        }
    }

    pub fn as_zh(self) -> &'static str {
        match self {
            Self::Draft => "草稿",
            Self::QcBlocked => "QC 阻断",
            Self::QcPassed => "QC 通过",
            Self::PassedWithWaivers => "豁免通过",
            Self::Sealed => "已封包",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestEntry {
    pub stem_id: String,
    pub role: StemRole,
    pub file_name: String,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub byte_size: u64,
    pub sha256_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryManifest {
    pub project_slug: String,
    pub version_tag: String,
    pub target: DeliveryTarget,
    pub entries: BTreeMap<String, ManifestEntry>,
    pub total_bytes: u64,
    pub package_sha256_hex: String,
}

impl DeliveryManifest {
    pub fn to_checksum_lines(&self) -> String {
        let mut out = String::new();
        for entry in self.entries.values() {
            let _ = writeln!(out, "{}  {}", entry.sha256_hex, entry.file_name);
        }
        out
    }
}

#[derive(Debug, Clone)]
pub struct DeliveryQcReport {
    pub project_slug: String,
    pub version_tag: String,
    pub target: DeliveryTarget,
    pub release_status: PackageReleaseStatus,
    pub findings: Vec<QcFinding>,
    pub manifest: DeliveryManifest,
    pub applied_waivers: Vec<String>,
    pub evaluated_at_epoch_sec: u64,
}

impl DeliveryQcReport {
    pub fn active_blocker_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|finding| finding.is_active_blocker())
            .count()
    }

    pub fn waived_blocker_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|finding| {
                finding.severity == QcSeverity::Blocker && finding.waived_by.is_some()
            })
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|finding| finding.severity == QcSeverity::Warning)
            .count()
    }

    pub fn export_deterministic_report(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "报告版本=1");
        let _ = writeln!(out, "项目标识={}", self.project_slug);
        let _ = writeln!(out, "版本标签={}", self.version_tag);
        let _ = writeln!(
            out,
            "目标平台={} ({})",
            self.target.as_zh(),
            self.target.as_code()
        );
        let _ = writeln!(
            out,
            "发布状态={} ({})",
            self.release_status.as_zh(),
            self.release_status.as_code()
        );
        let _ = writeln!(out, "评估时间戳={}", self.evaluated_at_epoch_sec);
        let _ = writeln!(out, "分轨数量={}", self.manifest.entries.len());
        let _ = writeln!(out, "总字节数={}", self.manifest.total_bytes);
        let _ = writeln!(out, "清单摘要={}", self.manifest.package_sha256_hex);
        let _ = writeln!(out, "未豁免阻断数={}", self.active_blocker_count());
        let _ = writeln!(out, "已豁免阻断数={}", self.waived_blocker_count());
        let _ = writeln!(out, "警告数={}", self.warning_count());
        let _ = writeln!(out, "[发现项]");
        for finding in &self.findings {
            let waiver_text = finding.waived_by.as_deref().unwrap_or("无");
            let _ = writeln!(
                out,
                "{}|{}|{}|{}|豁免={}",
                finding.rule_id.as_code(),
                finding.severity.as_code(),
                finding.stem_id,
                finding.message,
                waiver_text
            );
        }
        let _ = writeln!(out, "[校验和清单]");
        out.push_str(&self.manifest.to_checksum_lines());
        out
    }
}

#[derive(Debug, Clone)]
pub struct DeliveryPackage {
    project_slug: String,
    version_tag: String,
    profile: LoudnessProfile,
    stems: Vec<StemAsset>,
    waivers: BTreeMap<String, QcWaiver>,
    release_status: PackageReleaseStatus,
}

impl DeliveryPackage {
    pub fn new(
        project_slug: String,
        version_tag: String,
        profile: LoudnessProfile,
    ) -> Result<Self, QcError> {
        if !is_valid_project_slug(&project_slug) {
            return Err(QcError::InvalidProjectSlug(project_slug));
        }
        if !is_valid_version_tag(&version_tag) {
            return Err(QcError::InvalidVersionTag(version_tag));
        }
        Ok(Self {
            project_slug,
            version_tag,
            profile,
            stems: Vec::new(),
            waivers: BTreeMap::new(),
            release_status: PackageReleaseStatus::Draft,
        })
    }

    pub fn release_status(&self) -> PackageReleaseStatus {
        self.release_status
    }

    pub fn add_stem(&mut self, stem: StemAsset) -> Result<(), QcError> {
        if self.release_status == PackageReleaseStatus::Sealed {
            return Err(QcError::PackageAlreadySealed);
        }
        stem.validate_metrics()?;
        self.stems.push(stem);
        self.release_status = PackageReleaseStatus::Draft;
        Ok(())
    }

    pub fn submit_waiver(&mut self, waiver: QcWaiver) -> Result<(), QcError> {
        if self.release_status == PackageReleaseStatus::Sealed {
            return Err(QcError::PackageAlreadySealed);
        }
        if self.waivers.contains_key(&waiver.waiver_id) {
            return Err(QcError::DuplicateWaiverId(waiver.waiver_id));
        }
        self.waivers.insert(waiver.waiver_id.clone(), waiver);
        Ok(())
    }

    pub fn approve_waiver(
        &mut self,
        waiver_id: &str,
        approver: String,
        note: String,
    ) -> Result<(), QcError> {
        if self.release_status == PackageReleaseStatus::Sealed {
            return Err(QcError::PackageAlreadySealed);
        }
        let waiver = self
            .waivers
            .get_mut(waiver_id)
            .ok_or_else(|| QcError::WaiverNotFound(waiver_id.to_string()))?;
        waiver.approve(approver, note)
    }

    pub fn reject_waiver(
        &mut self,
        waiver_id: &str,
        approver: String,
        note: String,
    ) -> Result<(), QcError> {
        if self.release_status == PackageReleaseStatus::Sealed {
            return Err(QcError::PackageAlreadySealed);
        }
        let waiver = self
            .waivers
            .get_mut(waiver_id)
            .ok_or_else(|| QcError::WaiverNotFound(waiver_id.to_string()))?;
        waiver.reject(approver, note)
    }

    pub fn revoke_waiver(
        &mut self,
        waiver_id: &str,
        approver: String,
        note: String,
    ) -> Result<(), QcError> {
        if self.release_status == PackageReleaseStatus::Sealed {
            return Err(QcError::PackageAlreadySealed);
        }
        let waiver = self
            .waivers
            .get_mut(waiver_id)
            .ok_or_else(|| QcError::WaiverNotFound(waiver_id.to_string()))?;
        waiver.revoke(approver, note)
    }

    pub fn evaluate(&mut self, now_epoch_sec: u64) -> Result<DeliveryQcReport, QcError> {
        for waiver in self.waivers.values_mut() {
            waiver.refresh_expiry(now_epoch_sec);
        }

        let mut findings = Vec::new();
        let mut seen_ids = BTreeSet::new();
        let mut has_master = false;

        if self.stems.is_empty() {
            findings.push(QcFinding {
                rule_id: QcRuleId::EmptyPackage,
                severity: QcSeverity::Blocker,
                stem_id: "package".to_string(),
                message: "交付包内没有任何分轨或母带文件".to_string(),
                waived_by: None,
            });
        }

        let mut sorted_stems: Vec<&StemAsset> = self.stems.iter().collect();
        sorted_stems.sort_by(|a, b| a.stem_id.cmp(&b.stem_id));

        let reference_rate = sorted_stems.first().map(|stem| stem.sample_rate_hz);
        let reference_depth = sorted_stems.first().map(|stem| stem.bit_depth);
        let reference_duration = sorted_stems.first().map(|stem| stem.duration_ms);

        for stem in &sorted_stems {
            if !seen_ids.insert(stem.stem_id.clone()) {
                findings.push(QcFinding {
                    rule_id: QcRuleId::DuplicateStemId,
                    severity: QcSeverity::Blocker,
                    stem_id: stem.stem_id.clone(),
                    message: format!("检测到重复的分轨标识: {}", stem.stem_id),
                    waived_by: None,
                });
            }

            if stem.role == StemRole::MasterMix {
                has_master = true;
            }

            let loudness = self.profile.check_loudness(stem.integrated_lufs)?;
            if !loudness.passed {
                findings.push(QcFinding {
                    rule_id: QcRuleId::LoudnessOutOfRange,
                    severity: QcSeverity::Blocker,
                    stem_id: stem.stem_id.clone(),
                    message: format!(
                        "综合响度 {:.2} LUFS 偏离目标 {:.2} LUFS (差值 {:+.2} LU，允许 +/-{:.2} LU)",
                        loudness.measured_lufs,
                        loudness.target_lufs,
                        loudness.delta_lu,
                        loudness.tolerance_lu
                    ),
                    waived_by: None,
                });
            }

            let peak = self.profile.check_true_peak(stem.true_peak_dbtp)?;
            if !peak.passed {
                findings.push(QcFinding {
                    rule_id: QcRuleId::TruePeakExceeded,
                    severity: QcSeverity::Blocker,
                    stem_id: stem.stem_id.clone(),
                    message: format!(
                        "真峰值 {:.2} dBTP 超过上限 {:.2} dBTP",
                        peak.measured_dbtp, peak.max_dbtp
                    ),
                    waived_by: None,
                });
            }

            if stem.head_silence_ms > self.profile.max_head_silence_ms {
                findings.push(QcFinding {
                    rule_id: QcRuleId::HeadSilenceExceeded,
                    severity: QcSeverity::Warning,
                    stem_id: stem.stem_id.clone(),
                    message: format!(
                        "开头静音 {} ms 超过上限 {} ms",
                        stem.head_silence_ms, self.profile.max_head_silence_ms
                    ),
                    waived_by: None,
                });
            }

            if stem.tail_silence_ms > self.profile.max_tail_silence_ms {
                findings.push(QcFinding {
                    rule_id: QcRuleId::TailSilenceExceeded,
                    severity: QcSeverity::Warning,
                    stem_id: stem.stem_id.clone(),
                    message: format!(
                        "结尾静音 {} ms 超过上限 {} ms",
                        stem.tail_silence_ms, self.profile.max_tail_silence_ms
                    ),
                    waived_by: None,
                });
            }

            if !self.profile.allow_clipped_samples && stem.clipped_samples > 0 {
                findings.push(QcFinding {
                    rule_id: QcRuleId::ClippingDetected,
                    severity: QcSeverity::Blocker,
                    stem_id: stem.stem_id.clone(),
                    message: format!("检测到 {} 个削波采样点", stem.clipped_samples),
                    waived_by: None,
                });
            }

            if stem.dc_offset.abs() > self.profile.max_dc_offset {
                findings.push(QcFinding {
                    rule_id: QcRuleId::DcOffsetExceeded,
                    severity: QcSeverity::Warning,
                    stem_id: stem.stem_id.clone(),
                    message: format!(
                        "直流偏置 {:.6} 超过阈值 {:.6}",
                        stem.dc_offset.abs(),
                        self.profile.max_dc_offset
                    ),
                    waived_by: None,
                });
            }

            if !self
                .profile
                .allowed_sample_rates_hz
                .contains(&stem.sample_rate_hz)
            {
                findings.push(QcFinding {
                    rule_id: QcRuleId::UnsupportedSampleRate,
                    severity: QcSeverity::Blocker,
                    stem_id: stem.stem_id.clone(),
                    message: format!("采样率 {} Hz 不在目标平台允许列表中", stem.sample_rate_hz),
                    waived_by: None,
                });
            }

            if !self.profile.allowed_bit_depths.contains(&stem.bit_depth) {
                findings.push(QcFinding {
                    rule_id: QcRuleId::UnsupportedBitDepth,
                    severity: QcSeverity::Blocker,
                    stem_id: stem.stem_id.clone(),
                    message: format!("位深 {} bit 不在目标平台允许列表中", stem.bit_depth),
                    waived_by: None,
                });
            }

            if let Some(rate) = reference_rate
                && stem.sample_rate_hz != rate
            {
                findings.push(QcFinding {
                    rule_id: QcRuleId::SampleRateMismatch,
                    severity: QcSeverity::Blocker,
                    stem_id: stem.stem_id.clone(),
                    message: format!(
                        "分轨采样率 {} Hz 与基准 {} Hz 不一致",
                        stem.sample_rate_hz, rate
                    ),
                    waived_by: None,
                });
            }

            if let Some(depth) = reference_depth
                && stem.bit_depth != depth
            {
                findings.push(QcFinding {
                    rule_id: QcRuleId::BitDepthMismatch,
                    severity: QcSeverity::Blocker,
                    stem_id: stem.stem_id.clone(),
                    message: format!(
                        "分轨位深 {} bit 与基准 {} bit 不一致",
                        stem.bit_depth, depth
                    ),
                    waived_by: None,
                });
            }

            if let Some(duration) = reference_duration
                && stem.duration_ms.abs_diff(duration) > DURATION_TOLERANCE_MS
            {
                findings.push(QcFinding {
                    rule_id: QcRuleId::DurationMismatch,
                    severity: QcSeverity::Blocker,
                    stem_id: stem.stem_id.clone(),
                    message: format!(
                        "分轨时长 {} ms 与基准 {} ms 偏差超过 {} ms",
                        stem.duration_ms, duration, DURATION_TOLERANCE_MS
                    ),
                    waived_by: None,
                });
            }

            if !validate_stem_file_name(
                &self.project_slug,
                &self.version_tag,
                stem.stem_index,
                stem.role,
                stem.sample_rate_hz,
                stem.bit_depth,
                &stem.file_name,
            ) {
                findings.push(QcFinding {
                    rule_id: QcRuleId::InvalidStemNaming,
                    severity: QcSeverity::Blocker,
                    stem_id: stem.stem_id.clone(),
                    message: format!("分轨文件名不符合规范: {}", stem.file_name),
                    waived_by: None,
                });
            }

            if let Some(expected) = &stem.expected_checksum
                && !expected.eq_ignore_ascii_case(&stem.actual_checksum)
            {
                findings.push(QcFinding {
                    rule_id: QcRuleId::ChecksumMismatch,
                    severity: QcSeverity::Blocker,
                    stem_id: stem.stem_id.clone(),
                    message: "实际校验和与预期校验和不一致".to_string(),
                    waived_by: None,
                });
            }
        }

        if !self.stems.is_empty() && !has_master {
            findings.push(QcFinding {
                rule_id: QcRuleId::MissingMasterMix,
                severity: QcSeverity::Blocker,
                stem_id: "package".to_string(),
                message: "交付包缺少母带主混分轨 (master)".to_string(),
                waived_by: None,
            });
        }

        let mut applied_waivers = Vec::new();
        for finding in &mut findings {
            if finding.severity != QcSeverity::Blocker || !finding.rule_id.is_waivable() {
                continue;
            }
            if let Some(waiver) = self.waivers.values().find(|waiver| {
                waiver.is_effective(now_epoch_sec)
                    && waiver.rule_id == finding.rule_id
                    && waiver.stem_id == finding.stem_id
            }) {
                finding.waived_by = Some(waiver.waiver_id.clone());
                if !applied_waivers.contains(&waiver.waiver_id) {
                    applied_waivers.push(waiver.waiver_id.clone());
                }
            }
        }

        findings.sort();
        applied_waivers.sort();

        let active_blockers = findings
            .iter()
            .filter(|finding| finding.is_active_blocker())
            .count();
        let waived_blockers = findings
            .iter()
            .filter(|finding| {
                finding.severity == QcSeverity::Blocker && finding.waived_by.is_some()
            })
            .count();

        let next_status = if active_blockers > 0 {
            PackageReleaseStatus::QcBlocked
        } else if waived_blockers > 0 {
            PackageReleaseStatus::PassedWithWaivers
        } else {
            PackageReleaseStatus::QcPassed
        };

        if self.release_status != PackageReleaseStatus::Sealed {
            self.release_status = next_status;
        }

        let manifest = self.build_manifest();
        Ok(DeliveryQcReport {
            project_slug: self.project_slug.clone(),
            version_tag: self.version_tag.clone(),
            target: self.profile.target,
            release_status: self.release_status,
            findings,
            manifest,
            applied_waivers,
            evaluated_at_epoch_sec: now_epoch_sec,
        })
    }

    pub fn seal(&mut self, now_epoch_sec: u64) -> Result<DeliveryQcReport, QcError> {
        if self.release_status == PackageReleaseStatus::Sealed {
            return Err(QcError::PackageAlreadySealed);
        }
        let mut report = self.evaluate(now_epoch_sec)?;
        let blocker_count = report.active_blocker_count();
        if blocker_count > 0 {
            return Err(QcError::PackageBlockedByFindings { blocker_count });
        }
        self.release_status = PackageReleaseStatus::Sealed;
        report.release_status = PackageReleaseStatus::Sealed;
        Ok(report)
    }

    pub fn build_manifest(&self) -> DeliveryManifest {
        let mut entries = BTreeMap::new();
        let mut total_bytes = 0u64;

        for stem in &self.stems {
            total_bytes = total_bytes.saturating_add(stem.byte_size);
            entries.insert(
                stem.stem_id.clone(),
                ManifestEntry {
                    stem_id: stem.stem_id.clone(),
                    role: stem.role,
                    file_name: stem.file_name.clone(),
                    sample_rate_hz: stem.sample_rate_hz,
                    bit_depth: stem.bit_depth,
                    byte_size: stem.byte_size,
                    sha256_hex: stem.actual_checksum.to_ascii_lowercase(),
                },
            );
        }

        let mut canonical = String::new();
        let _ = writeln!(canonical, "project={}", self.project_slug);
        let _ = writeln!(canonical, "version={}", self.version_tag);
        let _ = writeln!(canonical, "target={}", self.profile.target.as_code());
        for entry in entries.values() {
            let _ = writeln!(
                canonical,
                "{}|{}|{}|{}|{}|{}|{}",
                entry.stem_id,
                entry.role.as_slug(),
                entry.file_name,
                entry.sample_rate_hz,
                entry.bit_depth,
                entry.byte_size,
                entry.sha256_hex
            );
        }

        DeliveryManifest {
            project_slug: self.project_slug.clone(),
            version_tag: self.version_tag.clone(),
            target: self.profile.target,
            entries,
            total_bytes,
            package_sha256_hex: sha256_hex(canonical.as_bytes()),
        }
    }
}

pub fn validate_stem_file_name(
    project_slug: &str,
    version_tag: &str,
    stem_index: u16,
    role: StemRole,
    sample_rate_hz: u32,
    bit_depth: u16,
    file_name: &str,
) -> bool {
    if file_name.is_empty() || file_name.len() > MAX_STEM_FILENAME_LEN {
        return false;
    }
    if file_name.contains('/') || file_name.contains('\\') || file_name.contains("..") {
        return false;
    }
    let Some((stem_part, ext)) = file_name.rsplit_once('.') else {
        return false;
    };
    if !ALLOWED_EXTENSIONS.contains(&ext) {
        return false;
    }
    let expected = format!(
        "{}_{}_{:02}_{}_{}hz_{}bit",
        project_slug,
        version_tag,
        stem_index,
        role.as_slug(),
        sample_rate_hz,
        bit_depth
    );
    stem_part == expected
}

pub fn is_valid_project_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 64
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub fn is_valid_version_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 32
        && tag.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-' || byte == b'_'
        })
}

pub fn is_valid_sha256_hex(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn sha256_hex(input: &[u8]) -> String {
    let mut state = SHA256_INIT;
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = input.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut offset = 0usize;
    while offset < padded.len() {
        let mut schedule = [0u32; 64];
        for (i, slot) in schedule.iter_mut().take(16).enumerate() {
            let start = offset + i * 4;
            *slot = u32::from_be_bytes([
                padded[start],
                padded[start + 1],
                padded[start + 2],
                padded[start + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = schedule[i - 15].rotate_right(7)
                ^ schedule[i - 15].rotate_right(18)
                ^ (schedule[i - 15] >> 3);
            let s1 = schedule[i - 2].rotate_right(17)
                ^ schedule[i - 2].rotate_right(19)
                ^ (schedule[i - 2] >> 10);
            schedule[i] = schedule[i - 16]
                .wrapping_add(s0)
                .wrapping_add(schedule[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(schedule[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
        offset += 64;
    }

    let mut hex = String::with_capacity(64);
    for word in state {
        let _ = write!(hex, "{word:08x}");
    }
    hex
}

#[cfg(test)]
mod tests;
