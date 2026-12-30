use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bundle::sha256_hex;

use super::types::{MasteringAlbumError, MsfTimecode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CompliancePlatformKind {
    Spotify,
    AppleMusic,
    YouTube,
    EbuR128Broadcast,
    ClubCd,
}

impl CompliancePlatformKind {
    pub const ALL: [Self; 5] = [
        Self::Spotify,
        Self::AppleMusic,
        Self::YouTube,
        Self::EbuR128Broadcast,
        Self::ClubCd,
    ];

    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify 流媒体",
            Self::AppleMusic => "Apple Music 声学均衡",
            Self::YouTube => "YouTube 响度归一化",
            Self::EbuR128Broadcast => "EBU R128 广播电视",
            Self::ClubCd => "舞池与实体光盘母带",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ComplianceVerdict {
    Pass,
    Warn,
    Fail,
}

impl ComplianceVerdict {
    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::Warn => "预警",
            Self::Fail => "不通过",
        }
    }

    #[must_use]
    pub const fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Fail, _) | (_, Self::Fail) => Self::Fail,
            (Self::Warn, _) | (_, Self::Warn) => Self::Warn,
            (Self::Pass, Self::Pass) => Self::Pass,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ViolationChannel {
    Left,
    Right,
    Both,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TruePeakViolationRecord {
    pub sample_frame: u64,
    pub timecode: MsfTimecode,
    pub channel: ViolationChannel,
    pub peak_dbtp: f64,
    pub duration_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DcOffsetReport {
    pub left_linear: f64,
    pub right_linear: f64,
    pub left_dbfs: f64,
    pub right_dbfs: f64,
    pub verdict: ComplianceVerdict,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhaseInversionRecord {
    pub start_frame: u64,
    pub end_frame: u64,
    pub min_correlation: f64,
    pub mono_cancellation_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackPlatformAudit {
    pub platform: CompliancePlatformKind,
    pub verdict: ComplianceVerdict,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub predicted_codec_tp_dbtp: f64,
    pub recommended_extra_headroom_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackComplianceAudit {
    pub slot_id: u64,
    pub track_number: u8,
    pub title: String,
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub lra_lu: f64,
    pub plr_db: f64,
    pub platform_audits: BTreeMap<CompliancePlatformKind, TrackPlatformAudit>,
    pub true_peak_violations: Vec<TruePeakViolationRecord>,
    pub dc_offset: DcOffsetReport,
    pub phase_inversions: Vec<PhaseInversionRecord>,
    pub edge_click_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlatformPassSummary {
    pub platform: CompliancePlatformKind,
    pub passed_tracks: usize,
    pub warned_tracks: usize,
    pub failed_tracks: usize,
    pub total_tracks: usize,
    pub pass_rate_percent: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlbumComplianceReport {
    pub album_title: String,
    pub total_tracks: usize,
    pub platform_summaries: BTreeMap<CompliancePlatformKind, PlatformPassSummary>,
    pub track_audits: Vec<TrackComplianceAudit>,
    pub overall_verdict: ComplianceVerdict,
    pub summary_zh: String,
    pub report_sha256: String,
}

#[must_use]
pub fn build_album_compliance_report(
    album_title: &str,
    mut track_audits: Vec<TrackComplianceAudit>,
) -> AlbumComplianceReport {
    track_audits.sort_by_key(|a| (a.track_number, a.slot_id));

    let total_tracks = track_audits.len();
    let mut platform_summaries = BTreeMap::new();
    let mut overall_verdict = ComplianceVerdict::Pass;

    for platform in CompliancePlatformKind::ALL {
        let mut passed_tracks = 0_usize;
        let mut warned_tracks = 0_usize;
        let mut failed_tracks = 0_usize;

        for audit in &track_audits {
            let verdict = audit
                .platform_audits
                .get(&platform)
                .map_or(ComplianceVerdict::Fail, |p| p.verdict);
            match verdict {
                ComplianceVerdict::Pass => passed_tracks += 1,
                ComplianceVerdict::Warn => warned_tracks += 1,
                ComplianceVerdict::Fail => failed_tracks += 1,
            }
            overall_verdict = overall_verdict.merge(verdict);
        }

        let pass_rate_percent = if total_tracks == 0 {
            100.0
        } else {
            (passed_tracks as f64 / total_tracks as f64) * 100.0
        };

        platform_summaries.insert(
            platform,
            PlatformPassSummary {
                platform,
                passed_tracks,
                warned_tracks,
                failed_tracks,
                total_tracks,
                pass_rate_percent,
            },
        );
    }

    for audit in &track_audits {
        overall_verdict = overall_verdict.merge(audit.dc_offset.verdict);
        if !audit.true_peak_violations.is_empty() {
            overall_verdict = overall_verdict.merge(ComplianceVerdict::Fail);
        }
        if !audit.phase_inversions.is_empty() || audit.edge_click_count > 0 {
            overall_verdict = overall_verdict.merge(ComplianceVerdict::Warn);
        }
    }

    let summary_zh = build_summary_zh(
        album_title,
        total_tracks,
        overall_verdict,
        &platform_summaries,
    );

    let mut report = AlbumComplianceReport {
        album_title: album_title.to_string(),
        total_tracks,
        platform_summaries,
        track_audits,
        overall_verdict,
        summary_zh,
        report_sha256: String::new(),
    };
    report.report_sha256 = compute_report_fingerprint(&report);
    report
}

#[must_use]
pub fn verify_compliance_report_fingerprint(report: &AlbumComplianceReport) -> bool {
    let expected = compute_report_fingerprint(report);
    report.report_sha256 == expected
}

pub fn export_compliance_report_json(
    report: &AlbumComplianceReport,
) -> Result<String, MasteringAlbumError> {
    serde_json::to_string_pretty(report).map_err(|err| MasteringAlbumError::SerializationError {
        reason: err.to_string(),
    })
}

fn compute_report_fingerprint(report: &AlbumComplianceReport) -> String {
    let mut canonical = report.clone();
    canonical.report_sha256.clear();
    let encoded = serde_json::to_vec(&canonical).unwrap_or_default();
    sha256_hex(&encoded)
}

fn build_summary_zh(
    album_title: &str,
    total_tracks: usize,
    overall_verdict: ComplianceVerdict,
    platform_summaries: &BTreeMap<CompliancePlatformKind, PlatformPassSummary>,
) -> String {
    let title_display = if album_title.trim().is_empty() {
        "未命名专辑"
    } else {
        album_title.trim()
    };

    let mut lines = Vec::with_capacity(platform_summaries.len() + 1);
    lines.push(format!(
        "专辑《{title_display}》共检测 {total_tracks} 首曲目，综合质检结论：{}。",
        overall_verdict.display_name_zh()
    ));

    for summary in platform_summaries.values() {
        lines.push(format!(
            "{}：通过 {} 首，预警 {} 首，不通过 {} 首（通过率 {:.1}%）。",
            summary.platform.display_name_zh(),
            summary.passed_tracks,
            summary.warned_tracks,
            summary.failed_tracks,
            summary.pass_rate_percent
        ));
    }

    lines.join("\n")
}
