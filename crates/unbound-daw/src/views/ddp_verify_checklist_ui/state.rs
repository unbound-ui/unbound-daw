use std::collections::BTreeMap;

use super::copy::{
    COPY_FILE_ROLE_CDTEXT, COPY_FILE_ROLE_DDPID, COPY_FILE_ROLE_DDPMS, COPY_FILE_ROLE_IMAGE,
    COPY_FILE_ROLE_PQDESCR, COPY_FILTER_ALL, COPY_FILTER_BLOCKER_ONLY,
    COPY_FILTER_WARN_AND_BLOCKER, COPY_GATE_PASS, COPY_GATE_REJECT, COPY_GATE_WARNING,
    COPY_PLATFORM_AMAZON_MUSIC, COPY_PLATFORM_APPLE_MUSIC, COPY_PLATFORM_ATSC_A85,
    COPY_PLATFORM_EBU_R128, COPY_PLATFORM_SPOTIFY_LOUD, COPY_PLATFORM_SPOTIFY_STANDARD,
    COPY_PLATFORM_TIDAL_HIFI, COPY_PLATFORM_YOUTUBE, COPY_SEVERITY_BLOCKER, COPY_SEVERITY_INFO,
    COPY_SEVERITY_WARNING, COPY_STATUS_MISMATCH, COPY_STATUS_MISSING, COPY_STATUS_PENDING,
    COPY_STATUS_VERIFIED, COPY_VERDICT_FAIL, COPY_VERDICT_PASS, COPY_VERDICT_WARN,
};

pub const DDP_VERIFY_CHECKLIST_MAX_PRIMITIVES: usize = 950;
pub const MASTER_DELIVERY_CONSOLE_BUDGET_REF: usize = 1150;
pub const DDP_VERIFY_COMBINED_BUDGET_LIMIT: usize = 2100;
pub const DDP_VERIFY_MAX_VISIBLE_FINDINGS: usize = 6;
pub const DDP_EXPECTED_FILE_COUNT: usize = 5;
pub const DDP_PLATFORM_TARGET_COUNT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DdpFileKind {
    DdpId,
    DdpMs,
    PqDescr,
    CdTextBin,
    ImageDat,
}

impl DdpFileKind {
    pub const ALL: [Self; DDP_EXPECTED_FILE_COUNT] = [
        Self::DdpId,
        Self::DdpMs,
        Self::PqDescr,
        Self::CdTextBin,
        Self::ImageDat,
    ];

    #[must_use]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::DdpId => "DDPID",
            Self::DdpMs => "DDPMS",
            Self::PqDescr => "PQDESCR",
            Self::CdTextBin => "CDTEXT.BIN",
            Self::ImageDat => "IMAGE.DAT",
        }
    }

    #[must_use]
    pub const fn role_zh(self) -> &'static str {
        match self {
            Self::DdpId => COPY_FILE_ROLE_DDPID,
            Self::DdpMs => COPY_FILE_ROLE_DDPMS,
            Self::PqDescr => COPY_FILE_ROLE_PQDESCR,
            Self::CdTextBin => COPY_FILE_ROLE_CDTEXT,
            Self::ImageDat => COPY_FILE_ROLE_IMAGE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DdpIntegrityStatus {
    Verified,
    Mismatch,
    Missing,
    Pending,
}

impl DdpIntegrityStatus {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Verified => COPY_STATUS_VERIFIED,
            Self::Mismatch => COPY_STATUS_MISMATCH,
            Self::Missing => COPY_STATUS_MISSING,
            Self::Pending => COPY_STATUS_PENDING,
        }
    }

    #[must_use]
    pub const fn is_blocking(self) -> bool {
        matches!(self, Self::Mismatch | Self::Missing | Self::Pending)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdpFileCheckRow {
    pub kind: DdpFileKind,
    pub size_bytes: u64,
    pub expected_crc32: Option<u32>,
    pub actual_crc32: Option<u32>,
    pub expected_sha256: String,
    pub actual_sha256: String,
    pub status: DdpIntegrityStatus,
}

impl DdpFileCheckRow {
    #[must_use]
    pub fn crc32_matches(&self) -> bool {
        matches!(
            (self.expected_crc32, self.actual_crc32),
            (Some(expected), Some(actual)) if expected == actual
        )
    }

    #[must_use]
    pub fn sha256_matches(&self) -> bool {
        !self.expected_sha256.is_empty()
            && !self.actual_sha256.is_empty()
            && self
                .expected_sha256
                .eq_ignore_ascii_case(&self.actual_sha256)
    }

    #[must_use]
    pub fn is_verified(&self) -> bool {
        self.status == DdpIntegrityStatus::Verified && self.crc32_matches() && self.sha256_matches()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeliveryPlatformTarget {
    SpotifyStandard,
    SpotifyLoud,
    AppleMusic,
    YouTube,
    TidalHiFi,
    AmazonMusic,
    EbuR128Broadcast,
    AtscA85,
}

impl DeliveryPlatformTarget {
    pub const ALL: [Self; DDP_PLATFORM_TARGET_COUNT] = [
        Self::SpotifyStandard,
        Self::SpotifyLoud,
        Self::AppleMusic,
        Self::YouTube,
        Self::TidalHiFi,
        Self::AmazonMusic,
        Self::EbuR128Broadcast,
        Self::AtscA85,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SpotifyStandard => COPY_PLATFORM_SPOTIFY_STANDARD,
            Self::SpotifyLoud => COPY_PLATFORM_SPOTIFY_LOUD,
            Self::AppleMusic => COPY_PLATFORM_APPLE_MUSIC,
            Self::YouTube => COPY_PLATFORM_YOUTUBE,
            Self::TidalHiFi => COPY_PLATFORM_TIDAL_HIFI,
            Self::AmazonMusic => COPY_PLATFORM_AMAZON_MUSIC,
            Self::EbuR128Broadcast => COPY_PLATFORM_EBU_R128,
            Self::AtscA85 => COPY_PLATFORM_ATSC_A85,
        }
    }

    #[must_use]
    pub const fn target_lufs(self) -> f32 {
        match self {
            Self::SpotifyStandard | Self::YouTube | Self::TidalHiFi | Self::AmazonMusic => -14.0,
            Self::SpotifyLoud => -11.0,
            Self::AppleMusic => -16.0,
            Self::EbuR128Broadcast => -23.0,
            Self::AtscA85 => -24.0,
        }
    }

    #[must_use]
    pub const fn max_true_peak_dbtp(self) -> f32 {
        match self {
            Self::SpotifyLoud | Self::AmazonMusic | Self::AtscA85 => -2.0,
            Self::SpotifyStandard
            | Self::AppleMusic
            | Self::YouTube
            | Self::TidalHiFi
            | Self::EbuR128Broadcast => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChecklistVerdict {
    Pass,
    Warn,
    Fail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChecklistGateVerdict {
    Pass,
    Warning,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChecklistIssueSeverity {
    Info,
    Warning,
    Blocker,
}

impl ChecklistVerdict {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => COPY_VERDICT_PASS,
            Self::Warn => COPY_VERDICT_WARN,
            Self::Fail => COPY_VERDICT_FAIL,
        }
    }

    #[must_use]
    pub const fn to_gate(self) -> ChecklistGateVerdict {
        match self {
            Self::Pass => ChecklistGateVerdict::Pass,
            Self::Warn => ChecklistGateVerdict::Warning,
            Self::Fail => ChecklistGateVerdict::Reject,
        }
    }

    #[must_use]
    pub const fn to_severity(self) -> ChecklistIssueSeverity {
        match self {
            Self::Pass => ChecklistIssueSeverity::Info,
            Self::Warn => ChecklistIssueSeverity::Warning,
            Self::Fail => ChecklistIssueSeverity::Blocker,
        }
    }
}

impl ChecklistGateVerdict {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => COPY_GATE_PASS,
            Self::Warning => COPY_GATE_WARNING,
            Self::Reject => COPY_GATE_REJECT,
        }
    }

    #[must_use]
    pub const fn to_verdict(self) -> ChecklistVerdict {
        match self {
            Self::Pass => ChecklistVerdict::Pass,
            Self::Warning => ChecklistVerdict::Warn,
            Self::Reject => ChecklistVerdict::Fail,
        }
    }
}

impl ChecklistIssueSeverity {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Info => COPY_SEVERITY_INFO,
            Self::Warning => COPY_SEVERITY_WARNING,
            Self::Blocker => COPY_SEVERITY_BLOCKER,
        }
    }

    #[must_use]
    pub const fn to_verdict(self) -> ChecklistVerdict {
        match self {
            Self::Info => ChecklistVerdict::Pass,
            Self::Warning => ChecklistVerdict::Warn,
            Self::Blocker => ChecklistVerdict::Fail,
        }
    }

    #[must_use]
    pub const fn is_blocker(self) -> bool {
        matches!(self, Self::Blocker)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlatformLoudnessSummary {
    pub target: DeliveryPlatformTarget,
    pub measured_lufs: f32,
    pub measured_true_peak_dbtp: f32,
    pub verdict: ChecklistVerdict,
}

impl PlatformLoudnessSummary {
    #[must_use]
    pub fn evaluate(
        target: DeliveryPlatformTarget,
        measured_lufs: f32,
        measured_true_peak_dbtp: f32,
    ) -> Self {
        let verdict = if !measured_lufs.is_finite() || !measured_true_peak_dbtp.is_finite() {
            ChecklistVerdict::Fail
        } else {
            let lufs_delta = (measured_lufs - target.target_lufs()).abs();
            let tp_over = measured_true_peak_dbtp - target.max_true_peak_dbtp();
            if tp_over > 0.0 || lufs_delta > 2.0 {
                ChecklistVerdict::Fail
            } else if tp_over > -0.2 || lufs_delta > 1.0 {
                ChecklistVerdict::Warn
            } else {
                ChecklistVerdict::Pass
            }
        };
        Self {
            target,
            measured_lufs,
            measured_true_peak_dbtp,
            verdict,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdpChecklistFinding {
    pub id: u32,
    pub track_index: usize,
    pub position_msf: String,
    pub source_label: String,
    pub message: String,
    pub severity: ChecklistIssueSeverity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FindingFilterMode {
    #[default]
    All,
    WarningAndBlocker,
    BlockerOnly,
}

impl FindingFilterMode {
    pub const ALL: [Self; 3] = [Self::All, Self::WarningAndBlocker, Self::BlockerOnly];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::All => COPY_FILTER_ALL,
            Self::WarningAndBlocker => COPY_FILTER_WARN_AND_BLOCKER,
            Self::BlockerOnly => COPY_FILTER_BLOCKER_ONLY,
        }
    }

    #[must_use]
    pub const fn matches(self, severity: ChecklistIssueSeverity) -> bool {
        match self {
            Self::All => true,
            Self::WarningAndBlocker => !matches!(severity, ChecklistIssueSeverity::Info),
            Self::BlockerOnly => matches!(severity, ChecklistIssueSeverity::Blocker),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DdpChecklistSummaryCounts {
    pub files_verified: usize,
    pub files_total: usize,
    pub hash_pair_verified: usize,
    pub platforms_passed: usize,
    pub platforms_warned: usize,
    pub platforms_failed: usize,
    pub info_findings: usize,
    pub warning_findings: usize,
    pub blocker_findings: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DdpVerifyAction {
    SelectFile(usize),
    SelectPlatform(usize),
    SelectFinding(u32),
    SetFilter(FindingFilterMode),
    CycleFilter,
    ToggleMd5Sidecar,
    VerifyAll,
    ApproveRelease,
    SealPackage,
    SetScrollOffset(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DdpVerifyEvent {
    VerificationRequested,
    Md5SidecarToggled { enabled: bool },
    ReleaseApproved,
    ReleaseBlocked { blocker_count: usize },
    PackageSealed,
    PackageSealBlocked { blocker_count: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DdpVerifyChecklistState {
    pub album_title: String,
    pub files: Vec<DdpFileCheckRow>,
    pub platforms: Vec<PlatformLoudnessSummary>,
    pub findings: Vec<DdpChecklistFinding>,
    pub filter: FindingFilterMode,
    pub selected_file: Option<usize>,
    pub selected_platform: Option<usize>,
    pub selected_finding_id: Option<u32>,
    pub scroll_offset: usize,
    pub md5_sidecar_enabled: bool,
    pub approved_for_release: bool,
    pub package_sealed: bool,
    pub pending_events: Vec<DdpVerifyEvent>,
}

impl DdpVerifyChecklistState {
    #[must_use]
    pub fn sample_passing() -> Self {
        let mut files = Vec::with_capacity(DDP_EXPECTED_FILE_COUNT);
        let sample_sizes = [128_u64, 512, 768, 256, 384_120_000];
        let sample_crcs = [
            0xA1B2_C3D4_u32,
            0x2B3C_4D5E,
            0x3C4D_5E6F,
            0x4D5E_6F70,
            0x5E6F_7081,
        ];
        let sample_hashes = [
            "11aa22bb33cc44dd55ee66ff77889900aabbccddeeff00112233445566778899",
            "22bb33cc44dd55ee66ff7788990011aabbccddeeff00112233445566778899aa",
            "33cc44dd55ee66ff778899001122aabbccddeeff00112233445566778899aabb",
            "44dd55ee66ff77889900112233aabbccddeeff00112233445566778899aabbcc",
            "55ee66ff7788990011223344aabbccddeeff00112233445566778899aabbccdd",
        ];
        for (idx, kind) in DdpFileKind::ALL.into_iter().enumerate() {
            files.push(DdpFileCheckRow {
                kind,
                size_bytes: sample_sizes[idx],
                expected_crc32: Some(sample_crcs[idx]),
                actual_crc32: Some(sample_crcs[idx]),
                expected_sha256: sample_hashes[idx].to_string(),
                actual_sha256: sample_hashes[idx].to_string(),
                status: DdpIntegrityStatus::Verified,
            });
        }
        let platforms = DeliveryPlatformTarget::ALL
            .into_iter()
            .map(|target| {
                PlatformLoudnessSummary::evaluate(
                    target,
                    target.target_lufs(),
                    target.max_true_peak_dbtp() - 0.5,
                )
            })
            .collect();
        let findings = vec![DdpChecklistFinding {
            id: 1,
            track_index: 1,
            position_msf: "00:02:00".to_string(),
            source_label: "DDPID".to_string(),
            message: "首轨前导静音符合 Red Book 2 秒标准".to_string(),
            severity: ChecklistIssueSeverity::Info,
        }];
        Self {
            album_title: "晨曦母带交付批次".to_string(),
            files,
            platforms,
            findings,
            filter: FindingFilterMode::All,
            selected_file: Some(0),
            selected_platform: Some(0),
            selected_finding_id: Some(1),
            scroll_offset: 0,
            md5_sidecar_enabled: false,
            approved_for_release: false,
            package_sealed: false,
            pending_events: Vec::new(),
        }
    }

    #[must_use]
    pub fn sample_with_blockers() -> Self {
        let mut state = Self::sample_passing();
        if let Some(row) = state.files.get_mut(2) {
            row.actual_crc32 = Some(0xDEAD_BEEF);
            row.actual_sha256 =
                "0000000000000000000000000000000000000000000000000000000000000000".to_string();
            row.status = DdpIntegrityStatus::Mismatch;
        }
        if let Some(row) = state.files.get_mut(3) {
            row.actual_crc32 = None;
            row.actual_sha256 = String::new();
            row.status = DdpIntegrityStatus::Missing;
        }
        if let Some(p) = state.platforms.get_mut(1) {
            *p = PlatformLoudnessSummary::evaluate(p.target, -8.2, -0.4);
        }
        if let Some(p) = state.platforms.get_mut(6) {
            *p = PlatformLoudnessSummary::evaluate(p.target, -21.7, -1.1);
        }
        state.findings = vec![
            DdpChecklistFinding {
                id: 101,
                track_index: 3,
                position_msf: "09:14:32".to_string(),
                source_label: "PQDESCR".to_string(),
                message: "PQ 子码描述表 CRC-32 与 SHA-256 校验均不一致".to_string(),
                severity: ChecklistIssueSeverity::Blocker,
            },
            DdpChecklistFinding {
                id: 102,
                track_index: 0,
                position_msf: "00:00:00".to_string(),
                source_label: "CDTEXT.BIN".to_string(),
                message: "缺少 CDTEXT.BIN 二进制包，无法通过完整性核验".to_string(),
                severity: ChecklistIssueSeverity::Blocker,
            },
            DdpChecklistFinding {
                id: 103,
                track_index: 2,
                position_msf: "04:51:18".to_string(),
                source_label: "Spotify 响亮".to_string(),
                message: "真峰值 -0.4 dBTP 超出平台上限 -2.0 dBTP".to_string(),
                severity: ChecklistIssueSeverity::Blocker,
            },
            DdpChecklistFinding {
                id: 104,
                track_index: 5,
                position_msf: "16:08:44".to_string(),
                source_label: "EBU R128 广电".to_string(),
                message: "综合响度偏差 +1.3 LU，建议人工复核".to_string(),
                severity: ChecklistIssueSeverity::Warning,
            },
            DdpChecklistFinding {
                id: 105,
                track_index: 1,
                position_msf: "00:02:00".to_string(),
                source_label: "DDPID".to_string(),
                message: "光盘标识头长度校验通过".to_string(),
                severity: ChecklistIssueSeverity::Info,
            },
        ];
        state.selected_finding_id = Some(101);
        state
    }

    #[must_use]
    pub fn summary_counts(&self) -> DdpChecklistSummaryCounts {
        let mut counts = DdpChecklistSummaryCounts {
            files_total: self.files.len(),
            ..DdpChecklistSummaryCounts::default()
        };
        for file in &self.files {
            if file.status == DdpIntegrityStatus::Verified {
                counts.files_verified += 1;
            }
            if file.is_verified() {
                counts.hash_pair_verified += 1;
            }
        }
        for platform in &self.platforms {
            match platform.verdict {
                ChecklistVerdict::Pass => counts.platforms_passed += 1,
                ChecklistVerdict::Warn => counts.platforms_warned += 1,
                ChecklistVerdict::Fail => counts.platforms_failed += 1,
            }
        }
        for finding in &self.findings {
            match finding.severity {
                ChecklistIssueSeverity::Info => counts.info_findings += 1,
                ChecklistIssueSeverity::Warning => counts.warning_findings += 1,
                ChecklistIssueSeverity::Blocker => counts.blocker_findings += 1,
            }
        }
        counts
    }

    #[must_use]
    pub fn blocker_count(&self) -> usize {
        let file_blockers = self
            .files
            .iter()
            .filter(|f| f.status.is_blocking() || !f.is_verified())
            .count();
        let platform_blockers = self
            .platforms
            .iter()
            .filter(|p| p.verdict == ChecklistVerdict::Fail)
            .count();
        let finding_blockers = self
            .findings
            .iter()
            .filter(|item| item.severity.is_blocker())
            .count();
        file_blockers + platform_blockers + finding_blockers
    }

    #[must_use]
    pub fn can_approve_release(&self) -> bool {
        !self.files.is_empty() && self.blocker_count() == 0
    }

    #[must_use]
    pub fn can_seal_package(&self) -> bool {
        self.can_approve_release()
    }

    #[must_use]
    pub fn filtered_findings(&self) -> Vec<&DdpChecklistFinding> {
        self.findings
            .iter()
            .filter(|item| self.filter.matches(item.severity))
            .collect()
    }

    #[must_use]
    pub fn visible_findings(&self) -> Vec<&DdpChecklistFinding> {
        let filtered = self.filtered_findings();
        let max_offset = filtered
            .len()
            .saturating_sub(DDP_VERIFY_MAX_VISIBLE_FINDINGS);
        let start = self.scroll_offset.min(max_offset);
        filtered
            .into_iter()
            .skip(start)
            .take(DDP_VERIFY_MAX_VISIBLE_FINDINGS)
            .collect()
    }

    #[must_use]
    pub fn sha256_manifest_map(&self) -> BTreeMap<&'static str, &str> {
        let mut map = BTreeMap::new();
        for file in &self.files {
            map.insert(file.kind.file_name(), file.actual_sha256.as_str());
        }
        map
    }

    pub fn apply_action(&mut self, action: DdpVerifyAction) {
        match action {
            DdpVerifyAction::SelectFile(idx) => {
                if idx < self.files.len() {
                    self.selected_file = Some(idx);
                }
            }
            DdpVerifyAction::SelectPlatform(idx) => {
                if idx < self.platforms.len() {
                    self.selected_platform = Some(idx);
                }
            }
            DdpVerifyAction::SelectFinding(id) => {
                if self.findings.iter().any(|item| item.id == id) {
                    self.selected_finding_id = Some(id);
                }
            }
            DdpVerifyAction::SetFilter(filter) => {
                self.filter = filter;
                self.scroll_offset = 0;
            }
            DdpVerifyAction::CycleFilter => {
                self.filter = match self.filter {
                    FindingFilterMode::All => FindingFilterMode::WarningAndBlocker,
                    FindingFilterMode::WarningAndBlocker => FindingFilterMode::BlockerOnly,
                    FindingFilterMode::BlockerOnly => FindingFilterMode::All,
                };
                self.scroll_offset = 0;
            }
            DdpVerifyAction::ToggleMd5Sidecar => {
                self.md5_sidecar_enabled = !self.md5_sidecar_enabled;
                self.pending_events.push(DdpVerifyEvent::Md5SidecarToggled {
                    enabled: self.md5_sidecar_enabled,
                });
            }
            DdpVerifyAction::VerifyAll => {
                self.pending_events
                    .push(DdpVerifyEvent::VerificationRequested);
            }
            DdpVerifyAction::ApproveRelease => {
                let blockers = self.blocker_count();
                if blockers == 0 && !self.files.is_empty() {
                    self.approved_for_release = true;
                    self.pending_events.push(DdpVerifyEvent::ReleaseApproved);
                } else {
                    self.approved_for_release = false;
                    self.pending_events.push(DdpVerifyEvent::ReleaseBlocked {
                        blocker_count: blockers,
                    });
                }
            }
            DdpVerifyAction::SealPackage => {
                let blockers = self.blocker_count();
                if blockers == 0 && !self.files.is_empty() {
                    self.package_sealed = true;
                    self.pending_events.push(DdpVerifyEvent::PackageSealed);
                } else {
                    self.package_sealed = false;
                    self.pending_events
                        .push(DdpVerifyEvent::PackageSealBlocked {
                            blocker_count: blockers,
                        });
                }
            }
            DdpVerifyAction::SetScrollOffset(offset) => {
                let max_offset = self
                    .filtered_findings()
                    .len()
                    .saturating_sub(DDP_VERIFY_MAX_VISIBLE_FINDINGS);
                self.scroll_offset = offset.min(max_offset);
            }
        }
    }
}
