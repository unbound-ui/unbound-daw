use super::DeliveryContractError;

pub const ALL_ALBUM_COMPLIANCE_PLATFORMS: [AlbumCompliancePlatform; 5] = [
    AlbumCompliancePlatform::Spotify,
    AlbumCompliancePlatform::AppleMusic,
    AlbumCompliancePlatform::YouTube,
    AlbumCompliancePlatform::EbuR128Broadcast,
    AlbumCompliancePlatform::ClubCd,
];

pub const ALL_STREAMING_PLATFORM_TARGETS: [StreamingPlatformTargetKind; 8] = [
    StreamingPlatformTargetKind::SpotifyStandard,
    StreamingPlatformTargetKind::SpotifyLoud,
    StreamingPlatformTargetKind::AppleMusicSoundCheck,
    StreamingPlatformTargetKind::YouTubeMusic,
    StreamingPlatformTargetKind::TidalHifi,
    StreamingPlatformTargetKind::AmazonMusic,
    StreamingPlatformTargetKind::EbuR128Broadcast,
    StreamingPlatformTargetKind::AtscA85Broadcast,
];

pub const ALL_SIGN_OFF_STATES: [SignOffStateKind; 5] = [
    SignOffStateKind::Draft,
    SignOffStateKind::PendingQc,
    SignOffStateKind::ChangesRequired,
    SignOffStateKind::ApprovedForRelease,
    SignOffStateKind::Superseded,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlbumCompliancePlatform {
    Spotify,
    AppleMusic,
    YouTube,
    EbuR128Broadcast,
    ClubCd,
}

impl AlbumCompliancePlatform {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Spotify => "spotify",
            Self::AppleMusic => "apple_music",
            Self::YouTube => "youtube",
            Self::EbuR128Broadcast => "ebu_r128_broadcast",
            Self::ClubCd => "club_cd",
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify 流媒体",
            Self::AppleMusic => "Apple Music 声学均衡",
            Self::YouTube => "YouTube 响度归一化",
            Self::EbuR128Broadcast => "EBU R128 广播电视",
            Self::ClubCd => "舞池与实体光盘母带",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, DeliveryContractError> {
        match code {
            "spotify" => Ok(Self::Spotify),
            "apple_music" => Ok(Self::AppleMusic),
            "youtube" => Ok(Self::YouTube),
            "ebu_r128_broadcast" => Ok(Self::EbuR128Broadcast),
            "club_cd" => Ok(Self::ClubCd),
            other => Err(DeliveryContractError::UnknownPlatformCode {
                code: other.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StreamingPlatformTargetKind {
    SpotifyStandard,
    SpotifyLoud,
    AppleMusicSoundCheck,
    YouTubeMusic,
    TidalHifi,
    AmazonMusic,
    EbuR128Broadcast,
    AtscA85Broadcast,
}

impl StreamingPlatformTargetKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::SpotifyStandard => "spotify_standard",
            Self::SpotifyLoud => "spotify_loud",
            Self::AppleMusicSoundCheck => "apple_music_sound_check",
            Self::YouTubeMusic => "youtube_music",
            Self::TidalHifi => "tidal_hifi",
            Self::AmazonMusic => "amazon_music",
            Self::EbuR128Broadcast => "ebu_r128_broadcast",
            Self::AtscA85Broadcast => "atsc_a85_broadcast",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SpotifyStandard => "Spotify 标准模式",
            Self::SpotifyLoud => "Spotify 高响度模式",
            Self::AppleMusicSoundCheck => "Apple Music 音量平衡",
            Self::YouTubeMusic => "YouTube Music",
            Self::TidalHifi => "Tidal HiFi",
            Self::AmazonMusic => "Amazon Music",
            Self::EbuR128Broadcast => "EBU R128 广播标准",
            Self::AtscA85Broadcast => "ATSC A/85 广播标准",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, DeliveryContractError> {
        match code {
            "spotify_standard" => Ok(Self::SpotifyStandard),
            "spotify_loud" => Ok(Self::SpotifyLoud),
            "apple_music_sound_check" => Ok(Self::AppleMusicSoundCheck),
            "youtube_music" => Ok(Self::YouTubeMusic),
            "tidal_hifi" => Ok(Self::TidalHifi),
            "amazon_music" => Ok(Self::AmazonMusic),
            "ebu_r128_broadcast" => Ok(Self::EbuR128Broadcast),
            "atsc_a85_broadcast" => Ok(Self::AtscA85Broadcast),
            other => Err(DeliveryContractError::UnknownPlatformCode {
                code: other.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliveryTargetProfile {
    pub target: StreamingPlatformTargetKind,
    pub album_platform: AlbumCompliancePlatform,
    pub target_lufs_tenth: i32,
    pub max_true_peak_tenth_dbtp: i32,
    pub max_lra_tenth_lu: i32,
    pub penalize_over_loudness: bool,
    pub boost_under_loudness: bool,
    pub is_primary_for_album_platform: bool,
}

impl DeliveryTargetProfile {
    pub const fn target_lufs_f32(self) -> f32 {
        self.target_lufs_tenth as f32 * 0.1
    }

    pub const fn max_true_peak_dbtp_f32(self) -> f32 {
        self.max_true_peak_tenth_dbtp as f32 * 0.1
    }

    pub const fn max_lra_lu_f32(self) -> f32 {
        self.max_lra_tenth_lu as f32 * 0.1
    }
}

pub const ALL_DELIVERY_TARGET_PROFILES: [DeliveryTargetProfile; 8] = [
    DeliveryTargetProfile {
        target: StreamingPlatformTargetKind::SpotifyStandard,
        album_platform: AlbumCompliancePlatform::Spotify,
        target_lufs_tenth: -140,
        max_true_peak_tenth_dbtp: -10,
        max_lra_tenth_lu: 140,
        penalize_over_loudness: true,
        boost_under_loudness: true,
        is_primary_for_album_platform: true,
    },
    DeliveryTargetProfile {
        target: StreamingPlatformTargetKind::SpotifyLoud,
        album_platform: AlbumCompliancePlatform::ClubCd,
        target_lufs_tenth: -110,
        max_true_peak_tenth_dbtp: -20,
        max_lra_tenth_lu: 120,
        penalize_over_loudness: true,
        boost_under_loudness: true,
        is_primary_for_album_platform: true,
    },
    DeliveryTargetProfile {
        target: StreamingPlatformTargetKind::AppleMusicSoundCheck,
        album_platform: AlbumCompliancePlatform::AppleMusic,
        target_lufs_tenth: -160,
        max_true_peak_tenth_dbtp: -10,
        max_lra_tenth_lu: 160,
        penalize_over_loudness: true,
        boost_under_loudness: false,
        is_primary_for_album_platform: true,
    },
    DeliveryTargetProfile {
        target: StreamingPlatformTargetKind::YouTubeMusic,
        album_platform: AlbumCompliancePlatform::YouTube,
        target_lufs_tenth: -140,
        max_true_peak_tenth_dbtp: -10,
        max_lra_tenth_lu: 150,
        penalize_over_loudness: true,
        boost_under_loudness: false,
        is_primary_for_album_platform: true,
    },
    DeliveryTargetProfile {
        target: StreamingPlatformTargetKind::TidalHifi,
        album_platform: AlbumCompliancePlatform::Spotify,
        target_lufs_tenth: -140,
        max_true_peak_tenth_dbtp: -10,
        max_lra_tenth_lu: 160,
        penalize_over_loudness: true,
        boost_under_loudness: false,
        is_primary_for_album_platform: false,
    },
    DeliveryTargetProfile {
        target: StreamingPlatformTargetKind::AmazonMusic,
        album_platform: AlbumCompliancePlatform::Spotify,
        target_lufs_tenth: -140,
        max_true_peak_tenth_dbtp: -20,
        max_lra_tenth_lu: 150,
        penalize_over_loudness: true,
        boost_under_loudness: false,
        is_primary_for_album_platform: false,
    },
    DeliveryTargetProfile {
        target: StreamingPlatformTargetKind::EbuR128Broadcast,
        album_platform: AlbumCompliancePlatform::EbuR128Broadcast,
        target_lufs_tenth: -230,
        max_true_peak_tenth_dbtp: -10,
        max_lra_tenth_lu: 200,
        penalize_over_loudness: true,
        boost_under_loudness: true,
        is_primary_for_album_platform: true,
    },
    DeliveryTargetProfile {
        target: StreamingPlatformTargetKind::AtscA85Broadcast,
        album_platform: AlbumCompliancePlatform::EbuR128Broadcast,
        target_lufs_tenth: -240,
        max_true_peak_tenth_dbtp: -20,
        max_lra_tenth_lu: 180,
        penalize_over_loudness: true,
        boost_under_loudness: true,
        is_primary_for_album_platform: false,
    },
];

pub const fn delivery_profile_for_target(
    target: StreamingPlatformTargetKind,
) -> DeliveryTargetProfile {
    match target {
        StreamingPlatformTargetKind::SpotifyStandard => ALL_DELIVERY_TARGET_PROFILES[0],
        StreamingPlatformTargetKind::SpotifyLoud => ALL_DELIVERY_TARGET_PROFILES[1],
        StreamingPlatformTargetKind::AppleMusicSoundCheck => ALL_DELIVERY_TARGET_PROFILES[2],
        StreamingPlatformTargetKind::YouTubeMusic => ALL_DELIVERY_TARGET_PROFILES[3],
        StreamingPlatformTargetKind::TidalHifi => ALL_DELIVERY_TARGET_PROFILES[4],
        StreamingPlatformTargetKind::AmazonMusic => ALL_DELIVERY_TARGET_PROFILES[5],
        StreamingPlatformTargetKind::EbuR128Broadcast => ALL_DELIVERY_TARGET_PROFILES[6],
        StreamingPlatformTargetKind::AtscA85Broadcast => ALL_DELIVERY_TARGET_PROFILES[7],
    }
}

pub const fn album_platform_for_target(
    target: StreamingPlatformTargetKind,
) -> AlbumCompliancePlatform {
    delivery_profile_for_target(target).album_platform
}

pub const fn primary_target_for_album_platform(
    platform: AlbumCompliancePlatform,
) -> StreamingPlatformTargetKind {
    match platform {
        AlbumCompliancePlatform::Spotify => StreamingPlatformTargetKind::SpotifyStandard,
        AlbumCompliancePlatform::AppleMusic => StreamingPlatformTargetKind::AppleMusicSoundCheck,
        AlbumCompliancePlatform::YouTube => StreamingPlatformTargetKind::YouTubeMusic,
        AlbumCompliancePlatform::EbuR128Broadcast => StreamingPlatformTargetKind::EbuR128Broadcast,
        AlbumCompliancePlatform::ClubCd => StreamingPlatformTargetKind::SpotifyLoud,
    }
}

pub const fn targets_for_album_platform(
    platform: AlbumCompliancePlatform,
) -> &'static [StreamingPlatformTargetKind] {
    match platform {
        AlbumCompliancePlatform::Spotify => &[
            StreamingPlatformTargetKind::SpotifyStandard,
            StreamingPlatformTargetKind::TidalHifi,
            StreamingPlatformTargetKind::AmazonMusic,
        ],
        AlbumCompliancePlatform::AppleMusic => &[StreamingPlatformTargetKind::AppleMusicSoundCheck],
        AlbumCompliancePlatform::YouTube => &[StreamingPlatformTargetKind::YouTubeMusic],
        AlbumCompliancePlatform::EbuR128Broadcast => &[
            StreamingPlatformTargetKind::EbuR128Broadcast,
            StreamingPlatformTargetKind::AtscA85Broadcast,
        ],
        AlbumCompliancePlatform::ClubCd => &[StreamingPlatformTargetKind::SpotifyLoud],
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComplianceVerdictKind {
    Pass,
    Warn,
    Fail,
}

impl ComplianceVerdictKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Warn => "warn",
            Self::Fail => "fail",
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::Warn => "预警",
            Self::Fail => "不通过",
        }
    }

    pub const fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Fail, _) | (_, Self::Fail) => Self::Fail,
            (Self::Warn, _) | (_, Self::Warn) => Self::Warn,
            (Self::Pass, Self::Pass) => Self::Pass,
        }
    }

    pub fn from_code(code: &str) -> Result<Self, DeliveryContractError> {
        match code {
            "pass" => Ok(Self::Pass),
            "warn" => Ok(Self::Warn),
            "fail" => Ok(Self::Fail),
            other => Err(DeliveryContractError::UnknownVerdictCode {
                code: other.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GateVerdictKind {
    Pass,
    Warning,
    Reject,
}

impl GateVerdictKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Warning => "warning",
            Self::Reject => "reject",
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Pass => "放行",
            Self::Warning => "预警放行",
            Self::Reject => "阻断驳回",
        }
    }

    pub const fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Reject, _) | (_, Self::Reject) => Self::Reject,
            (Self::Warning, _) | (_, Self::Warning) => Self::Warning,
            (Self::Pass, Self::Pass) => Self::Pass,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QcIssueSeverityKind {
    Info,
    Warning,
    Blocker,
}

impl QcIssueSeverityKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Blocker => "blocker",
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Blocker => "阻断",
        }
    }

    pub const fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Blocker, _) | (_, Self::Blocker) => Self::Blocker,
            (Self::Warning, _) | (_, Self::Warning) => Self::Warning,
            (Self::Info, Self::Info) => Self::Info,
        }
    }

    pub fn from_code(code: &str) -> Result<Self, DeliveryContractError> {
        match code {
            "info" => Ok(Self::Info),
            "warning" => Ok(Self::Warning),
            "blocker" => Ok(Self::Blocker),
            other => Err(DeliveryContractError::UnknownSeverityCode {
                code: other.to_owned(),
            }),
        }
    }
}

pub const fn compliance_to_gate(verdict: ComplianceVerdictKind) -> GateVerdictKind {
    match verdict {
        ComplianceVerdictKind::Pass => GateVerdictKind::Pass,
        ComplianceVerdictKind::Warn => GateVerdictKind::Warning,
        ComplianceVerdictKind::Fail => GateVerdictKind::Reject,
    }
}

pub const fn gate_to_compliance(verdict: GateVerdictKind) -> ComplianceVerdictKind {
    match verdict {
        GateVerdictKind::Pass => ComplianceVerdictKind::Pass,
        GateVerdictKind::Warning => ComplianceVerdictKind::Warn,
        GateVerdictKind::Reject => ComplianceVerdictKind::Fail,
    }
}

pub const fn compliance_to_severity(verdict: ComplianceVerdictKind) -> QcIssueSeverityKind {
    match verdict {
        ComplianceVerdictKind::Pass => QcIssueSeverityKind::Info,
        ComplianceVerdictKind::Warn => QcIssueSeverityKind::Warning,
        ComplianceVerdictKind::Fail => QcIssueSeverityKind::Blocker,
    }
}

pub const fn severity_to_compliance(severity: QcIssueSeverityKind) -> ComplianceVerdictKind {
    match severity {
        QcIssueSeverityKind::Info => ComplianceVerdictKind::Pass,
        QcIssueSeverityKind::Warning => ComplianceVerdictKind::Warn,
        QcIssueSeverityKind::Blocker => ComplianceVerdictKind::Fail,
    }
}

pub const fn gate_to_severity(verdict: GateVerdictKind) -> QcIssueSeverityKind {
    compliance_to_severity(gate_to_compliance(verdict))
}

pub const fn severity_to_gate(severity: QcIssueSeverityKind) -> GateVerdictKind {
    compliance_to_gate(severity_to_compliance(severity))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SignOffStateKind {
    Draft,
    PendingQc,
    ChangesRequired,
    ApprovedForRelease,
    Superseded,
}

impl SignOffStateKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::PendingQc => "pending_qc",
            Self::ChangesRequired => "changes_required",
            Self::ApprovedForRelease => "approved_for_release",
            Self::Superseded => "superseded",
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Draft => "草稿",
            Self::PendingQc => "待质检",
            Self::ChangesRequired => "需整改",
            Self::ApprovedForRelease => "已批准发行",
            Self::Superseded => "已替代",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, DeliveryContractError> {
        match code {
            "draft" => Ok(Self::Draft),
            "pending_qc" => Ok(Self::PendingQc),
            "changes_required" => Ok(Self::ChangesRequired),
            "approved_for_release" => Ok(Self::ApprovedForRelease),
            "superseded" => Ok(Self::Superseded),
            other => Err(DeliveryContractError::UnknownSignOffStateCode {
                code: other.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignOffTransitionDecision {
    Allowed,
    RejectedByBlockers {
        blocker_count: usize,
    },
    InvalidTransition {
        from: SignOffStateKind,
        to: SignOffStateKind,
    },
}

pub const fn evaluate_sign_off_transition(
    from: SignOffStateKind,
    to: SignOffStateKind,
    blocker_count: usize,
) -> SignOffTransitionDecision {
    let allowed = matches!(
        (from, to),
        (SignOffStateKind::Draft, SignOffStateKind::PendingQc)
            | (
                SignOffStateKind::PendingQc,
                SignOffStateKind::ChangesRequired
            )
            | (
                SignOffStateKind::PendingQc,
                SignOffStateKind::ApprovedForRelease
            )
            | (
                SignOffStateKind::ChangesRequired,
                SignOffStateKind::PendingQc
            )
            | (
                SignOffStateKind::ApprovedForRelease,
                SignOffStateKind::Superseded
            )
    );
    if !allowed {
        return SignOffTransitionDecision::InvalidTransition { from, to };
    }
    if matches!(to, SignOffStateKind::ApprovedForRelease) && blocker_count > 0 {
        return SignOffTransitionDecision::RejectedByBlockers { blocker_count };
    }
    SignOffTransitionDecision::Allowed
}

pub fn count_severities(severities: &[QcIssueSeverityKind]) -> (usize, usize, usize) {
    let mut info = 0_usize;
    let mut warning = 0_usize;
    let mut blocker = 0_usize;
    for &severity in severities {
        match severity {
            QcIssueSeverityKind::Info => info += 1,
            QcIssueSeverityKind::Warning => warning += 1,
            QcIssueSeverityKind::Blocker => blocker += 1,
        }
    }
    (info, warning, blocker)
}

pub fn aggregate_verdict_from_severities(
    severities: &[QcIssueSeverityKind],
) -> ComplianceVerdictKind {
    let mut verdict = ComplianceVerdictKind::Pass;
    for &severity in severities {
        verdict = verdict.merge(severity_to_compliance(severity));
    }
    verdict
}

pub fn can_seal_delivery_package(
    state: SignOffStateKind,
    severities: &[QcIssueSeverityKind],
) -> Result<(), DeliveryContractError> {
    let (_, _, blocker_count) = count_severities(severities);
    if blocker_count > 0 {
        return Err(DeliveryContractError::BlockedByQcIssues { blocker_count });
    }
    if state != SignOffStateKind::ApprovedForRelease {
        return Err(DeliveryContractError::SignOffRequired {
            current_state: state,
        });
    }
    Ok(())
}
