use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const CODEC_HEADER: &str = "LEASE_SPEC_V1";
const SECONDS_PER_HOUR: u64 = 3_600;
const SECONDS_PER_DAY: u64 = 86_400;
const MAX_AUDIT_HISTORY: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraceLeaseError {
    InvalidPolicy(String),
    InvalidEnvelope(String),
    InvalidTimestamp(String),
    DeviceMismatch {
        expected_id: String,
        actual_id: String,
    },
    HardwareFingerprintMismatch {
        expected_hash: u64,
        actual_hash: u64,
    },
    SignatureMismatch {
        expected_hash: u64,
        actual_hash: u64,
    },
    SequenceRegression {
        current_seq: u64,
        incoming_seq: u64,
    },
    ClockRollbackRejected {
        previous_sec: u64,
        incoming_sec: u64,
    },
    SeatQuotaExceeded {
        seat_index: u32,
        max_seats: u32,
    },
    UnknownEdition(String),
    UnknownFeature(String),
    CodecFormat(String),
    ChecksumMismatch {
        expected_hash: u64,
        actual_hash: u64,
    },
    SafetyInvariantViolated(String),
    LeaseRevoked(String),
}

impl fmt::Display for GraceLeaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "宽限策略无效：{}", msg),
            Self::InvalidEnvelope(msg) => write!(f, "离线租约信封无效：{}", msg),
            Self::InvalidTimestamp(msg) => write!(f, "时间戳参数无效：{}", msg),
            Self::DeviceMismatch {
                expected_id,
                actual_id,
            } => write!(
                f,
                "设备标识不匹配，期望为 {}，实际为 {}",
                expected_id, actual_id
            ),
            Self::HardwareFingerprintMismatch {
                expected_hash,
                actual_hash,
            } => write!(
                f,
                "硬件指纹哈希不匹配，期望为 {:016x}，实际为 {:016x}",
                expected_hash, actual_hash
            ),
            Self::SignatureMismatch {
                expected_hash,
                actual_hash,
            } => write!(
                f,
                "租约签名摘要校验失败，期望为 {:016x}，实际为 {:016x}",
                expected_hash, actual_hash
            ),
            Self::SequenceRegression {
                current_seq,
                incoming_seq,
            } => write!(
                f,
                "租约序列号发生回退，当前序列为 {}，收到序列为 {}",
                current_seq, incoming_seq
            ),
            Self::ClockRollbackRejected {
                previous_sec,
                incoming_sec,
            } => write!(
                f,
                "检测到时钟回拨，已记录水位为 {}，收到时间为 {}",
                previous_sec, incoming_sec
            ),
            Self::SeatQuotaExceeded {
                seat_index,
                max_seats,
            } => write!(
                f,
                "席位索引超出授权上限，索引为 {}，最大席位数为 {}",
                seat_index, max_seats
            ),
            Self::UnknownEdition(code) => write!(f, "未知授权版本代码：{}", code),
            Self::UnknownFeature(code) => write!(f, "未知功能门控代码：{}", code),
            Self::CodecFormat(msg) => write!(f, "租约文本编解码失败：{}", msg),
            Self::ChecksumMismatch {
                expected_hash,
                actual_hash,
            } => write!(
                f,
                "租约文本校验和不一致，期望为 {:016x}，实际为 {:016x}",
                expected_hash, actual_hash
            ),
            Self::SafetyInvariantViolated(msg) => {
                write!(f, "工程非破坏安全不变量被违反：{}", msg)
            }
            Self::LeaseRevoked(lease_id) => write!(f, "租约 {} 已被吊销", lease_id),
        }
    }
}

impl std::error::Error for GraceLeaseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LicenseEdition {
    Free,
    Lite,
    Standard,
    Pro,
    Studio,
    Enterprise,
    Trial,
}

impl LicenseEdition {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Lite => "lite",
            Self::Standard => "standard",
            Self::Pro => "pro",
            Self::Studio => "studio",
            Self::Enterprise => "enterprise",
            Self::Trial => "trial",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, GraceLeaseError> {
        match code.trim() {
            "free" => Ok(Self::Free),
            "lite" => Ok(Self::Lite),
            "standard" => Ok(Self::Standard),
            "pro" => Ok(Self::Pro),
            "studio" => Ok(Self::Studio),
            "enterprise" => Ok(Self::Enterprise),
            "trial" => Ok(Self::Trial),
            other => Err(GraceLeaseError::UnknownEdition(other.to_string())),
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Free => "免费版",
            Self::Lite => "轻量版",
            Self::Standard => "标准版",
            Self::Pro => "专业版",
            Self::Studio => "工作室版",
            Self::Enterprise => "企业版",
            Self::Trial => "试用版",
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Free => 0,
            Self::Trial => 1,
            Self::Lite => 2,
            Self::Standard => 3,
            Self::Pro => 4,
            Self::Studio => 5,
            Self::Enterprise => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeatureCategory {
    SafetyCore,
    TracksRouting,
    RecordingExport,
    PluginsDsp,
    CollaborationCloud,
    AutomationScoring,
}

impl FeatureCategory {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::SafetyCore => "工程安全保底",
            Self::TracksRouting => "轨道与路由",
            Self::RecordingExport => "录音与导出",
            Self::PluginsDsp => "插件与音频处理",
            Self::CollaborationCloud => "协作与云端",
            Self::AutomationScoring => "自动化与乐谱",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeatureKey {
    ProjectOpenReadOnly,
    ProjectSaveSafe,
    AudioPlaybackBasic,
    StemEmergencyExport,
    UnlimitedTracks,
    MultiBusRouting,
    SidechainMatrix,
    MultiTrackRecord,
    HighResExport,
    BatchStemExport,
    DdpImageExport,
    ThirdPartyVst3Host,
    NativeLinearPhaseEq,
    SpectralRepair,
    ConvolutionReverb,
    CloudProjectSync,
    TeamSeatPool,
    RealtimeStemShare,
    AdvancedAutomation,
    ScoreEngravingPrint,
    MacroScriptEngine,
}

impl FeatureKey {
    pub fn all() -> &'static [Self] {
        &[
            Self::ProjectOpenReadOnly,
            Self::ProjectSaveSafe,
            Self::AudioPlaybackBasic,
            Self::StemEmergencyExport,
            Self::UnlimitedTracks,
            Self::MultiBusRouting,
            Self::SidechainMatrix,
            Self::MultiTrackRecord,
            Self::HighResExport,
            Self::BatchStemExport,
            Self::DdpImageExport,
            Self::ThirdPartyVst3Host,
            Self::NativeLinearPhaseEq,
            Self::SpectralRepair,
            Self::ConvolutionReverb,
            Self::CloudProjectSync,
            Self::TeamSeatPool,
            Self::RealtimeStemShare,
            Self::AdvancedAutomation,
            Self::ScoreEngravingPrint,
            Self::MacroScriptEngine,
        ]
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::ProjectOpenReadOnly => "project_open_readonly",
            Self::ProjectSaveSafe => "project_save_safe",
            Self::AudioPlaybackBasic => "audio_playback_basic",
            Self::StemEmergencyExport => "stem_emergency_export",
            Self::UnlimitedTracks => "unlimited_tracks",
            Self::MultiBusRouting => "multi_bus_routing",
            Self::SidechainMatrix => "sidechain_matrix",
            Self::MultiTrackRecord => "multi_track_record",
            Self::HighResExport => "high_res_export",
            Self::BatchStemExport => "batch_stem_export",
            Self::DdpImageExport => "ddp_image_export",
            Self::ThirdPartyVst3Host => "third_party_vst3_host",
            Self::NativeLinearPhaseEq => "native_linear_phase_eq",
            Self::SpectralRepair => "spectral_repair",
            Self::ConvolutionReverb => "convolution_reverb",
            Self::CloudProjectSync => "cloud_project_sync",
            Self::TeamSeatPool => "team_seat_pool",
            Self::RealtimeStemShare => "realtime_stem_share",
            Self::AdvancedAutomation => "advanced_automation",
            Self::ScoreEngravingPrint => "score_engraving_print",
            Self::MacroScriptEngine => "macro_script_engine",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, GraceLeaseError> {
        for &item in Self::all() {
            if item.as_code() == code.trim() {
                return Ok(item);
            }
        }
        Err(GraceLeaseError::UnknownFeature(code.trim().to_string()))
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::ProjectOpenReadOnly => "工程只读打开",
            Self::ProjectSaveSafe => "工程安全保存",
            Self::AudioPlaybackBasic => "基础音频回放",
            Self::StemEmergencyExport => "应急分轨导出",
            Self::UnlimitedTracks => "无限音轨数量",
            Self::MultiBusRouting => "多总线路由矩阵",
            Self::SidechainMatrix => "侧链路由矩阵",
            Self::MultiTrackRecord => "多轨同步录制",
            Self::HighResExport => "高解析度母带导出",
            Self::BatchStemExport => "批量分轨导出",
            Self::DdpImageExport => "DDP 母盘镜像导出",
            Self::ThirdPartyVst3Host => "第三方 VST3 插件宿主",
            Self::NativeLinearPhaseEq => "原生线性相位均衡器",
            Self::SpectralRepair => "频谱修复工具",
            Self::ConvolutionReverb => "卷积混响引擎",
            Self::CloudProjectSync => "云端工程同步",
            Self::TeamSeatPool => "团队席位池管理",
            Self::RealtimeStemShare => "实时分轨共享",
            Self::AdvancedAutomation => "高级自动化曲线",
            Self::ScoreEngravingPrint => "总谱排版与打印",
            Self::MacroScriptEngine => "宏脚本自动化引擎",
        }
    }

    pub fn category(self) -> FeatureCategory {
        match self {
            Self::ProjectOpenReadOnly
            | Self::ProjectSaveSafe
            | Self::AudioPlaybackBasic
            | Self::StemEmergencyExport => FeatureCategory::SafetyCore,
            Self::UnlimitedTracks | Self::MultiBusRouting | Self::SidechainMatrix => {
                FeatureCategory::TracksRouting
            }
            Self::MultiTrackRecord
            | Self::HighResExport
            | Self::BatchStemExport
            | Self::DdpImageExport => FeatureCategory::RecordingExport,
            Self::ThirdPartyVst3Host
            | Self::NativeLinearPhaseEq
            | Self::SpectralRepair
            | Self::ConvolutionReverb => FeatureCategory::PluginsDsp,
            Self::CloudProjectSync | Self::TeamSeatPool | Self::RealtimeStemShare => {
                FeatureCategory::CollaborationCloud
            }
            Self::AdvancedAutomation | Self::ScoreEngravingPrint | Self::MacroScriptEngine => {
                FeatureCategory::AutomationScoring
            }
        }
    }

    pub fn is_safety_core(self) -> bool {
        self.category() == FeatureCategory::SafetyCore
    }

    pub fn is_online_required(self) -> bool {
        matches!(
            self,
            Self::CloudProjectSync | Self::TeamSeatPool | Self::RealtimeStemShare
        )
    }

    pub fn default_entitlements(edition: LicenseEdition) -> BTreeSet<Self> {
        let mut set = BTreeSet::new();
        set.insert(Self::ProjectOpenReadOnly);
        set.insert(Self::ProjectSaveSafe);
        set.insert(Self::AudioPlaybackBasic);
        set.insert(Self::StemEmergencyExport);
        match edition {
            LicenseEdition::Free => {}
            LicenseEdition::Lite => {
                set.insert(Self::MultiTrackRecord);
                set.insert(Self::ThirdPartyVst3Host);
            }
            LicenseEdition::Standard => {
                set.insert(Self::MultiTrackRecord);
                set.insert(Self::ThirdPartyVst3Host);
                set.insert(Self::MultiBusRouting);
                set.insert(Self::HighResExport);
                set.insert(Self::AdvancedAutomation);
                set.insert(Self::ConvolutionReverb);
            }
            LicenseEdition::Pro | LicenseEdition::Trial => {
                set.insert(Self::UnlimitedTracks);
                set.insert(Self::MultiBusRouting);
                set.insert(Self::SidechainMatrix);
                set.insert(Self::MultiTrackRecord);
                set.insert(Self::HighResExport);
                set.insert(Self::BatchStemExport);
                set.insert(Self::ThirdPartyVst3Host);
                set.insert(Self::NativeLinearPhaseEq);
                set.insert(Self::ConvolutionReverb);
                set.insert(Self::AdvancedAutomation);
                set.insert(Self::ScoreEngravingPrint);
            }
            LicenseEdition::Studio => {
                for &f in Self::all() {
                    if f != Self::TeamSeatPool {
                        set.insert(f);
                    }
                }
            }
            LicenseEdition::Enterprise => {
                for &f in Self::all() {
                    set.insert(f);
                }
            }
        }
        set
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureGateLevel {
    Allowed,
    ReadOnly,
    Watermarked,
    QuantityCapped(u32),
    Blocked,
}

impl FeatureGateLevel {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Allowed => "完全开放",
            Self::ReadOnly => "只读保底",
            Self::Watermarked => "带水印受限",
            Self::QuantityCapped(_) => "数量受限",
            Self::Blocked => "禁止使用",
        }
    }

    pub fn permits_execution(self) -> bool {
        !matches!(self, Self::Blocked)
    }

    pub fn severity_rank(self) -> u8 {
        match self {
            Self::Allowed => 0,
            Self::QuantityCapped(_) => 1,
            Self::Watermarked => 2,
            Self::ReadOnly => 3,
            Self::Blocked => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DegradeMode {
    FullActive,
    SoftGrace,
    HardGrace,
    OfflineReadOnly,
    ClockTampered,
    Revoked,
}

impl DegradeMode {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::FullActive => "正常全功能",
            Self::SoftGrace => "软宽限期",
            Self::HardGrace => "硬宽限降级",
            Self::OfflineReadOnly => "离线只读保底",
            Self::ClockTampered => "时钟异常锁定",
            Self::Revoked => "授权已吊销",
        }
    }

    pub fn is_degraded(self) -> bool {
        !matches!(self, Self::FullActive | Self::SoftGrace)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeaseState {
    Active,
    ExpiringSoon,
    InSoftGrace,
    InHardGrace,
    GraceExhausted,
    ClockRollbackSuspended,
    Revoked,
}

impl LeaseState {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Active => "有效授权中",
            Self::ExpiringSoon => "即将到期提醒",
            Self::InSoftGrace => "软宽限期运行",
            Self::InHardGrace => "硬宽限期降级",
            Self::GraceExhausted => "宽限期已耗尽",
            Self::ClockRollbackSuspended => "时钟回拨挂起",
            Self::Revoked => "租约已吊销",
        }
    }

    pub fn urgency_level(self) -> u8 {
        match self {
            Self::Active => 0,
            Self::ExpiringSoon => 1,
            Self::InSoftGrace => 2,
            Self::InHardGrace => 3,
            Self::GraceExhausted => 4,
            Self::ClockRollbackSuspended => 5,
            Self::Revoked => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceBinding {
    pub device_id: String,
    pub hardware_fingerprint_hash: u64,
    pub platform_tag: String,
    pub seat_index: u32,
    pub max_seats: u32,
}

impl DeviceBinding {
    pub fn validate(&self) -> Result<(), GraceLeaseError> {
        if self.device_id.trim().is_empty() {
            return Err(GraceLeaseError::InvalidEnvelope(
                "设备标识不能为空".to_string(),
            ));
        }
        if self.platform_tag.trim().is_empty() {
            return Err(GraceLeaseError::InvalidEnvelope(
                "平台标签不能为空".to_string(),
            ));
        }
        if self.hardware_fingerprint_hash == 0 {
            return Err(GraceLeaseError::InvalidEnvelope(
                "硬件指纹哈希不能为零".to_string(),
            ));
        }
        if self.max_seats == 0 {
            return Err(GraceLeaseError::InvalidEnvelope(
                "最大席位数必须大于零".to_string(),
            ));
        }
        if self.seat_index >= self.max_seats {
            return Err(GraceLeaseError::SeatQuotaExceeded {
                seat_index: self.seat_index,
                max_seats: self.max_seats,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineLeaseEnvelope {
    pub lease_id: String,
    pub account_id: String,
    pub edition: LicenseEdition,
    pub issued_at_unix_sec: u64,
    pub expires_at_unix_sec: u64,
    pub soft_grace_secs: u64,
    pub hard_grace_secs: u64,
    pub max_clock_skew_secs: u64,
    pub max_offline_restarts: u32,
    pub sequence_no: u64,
    pub device_binding: DeviceBinding,
    pub entitled_features: BTreeSet<FeatureKey>,
    pub signature_hash: u64,
}

impl OfflineLeaseEnvelope {
    pub fn compute_canonical_signature(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        fnv_feed_str(&mut h, CODEC_HEADER);
        fnv_feed_str(&mut h, &self.lease_id);
        fnv_feed_str(&mut h, &self.account_id);
        fnv_feed_str(&mut h, self.edition.as_code());
        fnv_feed_u64(&mut h, self.issued_at_unix_sec);
        fnv_feed_u64(&mut h, self.expires_at_unix_sec);
        fnv_feed_u64(&mut h, self.soft_grace_secs);
        fnv_feed_u64(&mut h, self.hard_grace_secs);
        fnv_feed_u64(&mut h, self.max_clock_skew_secs);
        fnv_feed_u64(&mut h, u64::from(self.max_offline_restarts));
        fnv_feed_u64(&mut h, self.sequence_no);
        fnv_feed_str(&mut h, &self.device_binding.device_id);
        fnv_feed_u64(&mut h, self.device_binding.hardware_fingerprint_hash);
        fnv_feed_str(&mut h, &self.device_binding.platform_tag);
        fnv_feed_u64(&mut h, u64::from(self.device_binding.seat_index));
        fnv_feed_u64(&mut h, u64::from(self.device_binding.max_seats));
        for &feat in &self.entitled_features {
            fnv_feed_str(&mut h, feat.as_code());
        }
        h
    }

    pub fn sign(&mut self) {
        self.signature_hash = self.compute_canonical_signature();
    }

    pub fn validate(&self) -> Result<(), GraceLeaseError> {
        if self.lease_id.trim().is_empty() {
            return Err(GraceLeaseError::InvalidEnvelope(
                "租约编号不能为空".to_string(),
            ));
        }
        if self.account_id.trim().is_empty() {
            return Err(GraceLeaseError::InvalidEnvelope(
                "账号标识不能为空".to_string(),
            ));
        }
        if self.issued_at_unix_sec == 0 || self.expires_at_unix_sec == 0 {
            return Err(GraceLeaseError::InvalidTimestamp(
                "签发时间与到期时间必须大于零".to_string(),
            ));
        }
        if self.expires_at_unix_sec <= self.issued_at_unix_sec {
            return Err(GraceLeaseError::InvalidTimestamp(
                "到期时间必须晚于签发时间".to_string(),
            ));
        }
        if self.sequence_no == 0 {
            return Err(GraceLeaseError::InvalidEnvelope(
                "租约序列号必须从 1 开始".to_string(),
            ));
        }
        if self.soft_grace_secs > 90 * SECONDS_PER_DAY {
            return Err(GraceLeaseError::InvalidEnvelope(
                "软宽限期超过 90 天安全上限".to_string(),
            ));
        }
        if self.hard_grace_secs > 180 * SECONDS_PER_DAY {
            return Err(GraceLeaseError::InvalidEnvelope(
                "硬宽限期超过 180 天安全上限".to_string(),
            ));
        }
        self.device_binding.validate()?;
        for &core_feat in FeatureKey::all() {
            if core_feat.is_safety_core() && !self.entitled_features.contains(&core_feat) {
                return Err(GraceLeaseError::SafetyInvariantViolated(format!(
                    "租约缺少安全保底功能 {}",
                    core_feat.display_name_zh()
                )));
            }
        }
        let expected = self.compute_canonical_signature();
        if self.signature_hash != expected {
            return Err(GraceLeaseError::SignatureMismatch {
                expected_hash: expected,
                actual_hash: self.signature_hash,
            });
        }
        Ok(())
    }

    pub fn soft_grace_deadline_sec(&self) -> u64 {
        self.expires_at_unix_sec
            .saturating_add(self.soft_grace_secs)
    }

    pub fn hard_grace_deadline_sec(&self) -> u64 {
        self.soft_grace_deadline_sec()
            .saturating_add(self.hard_grace_secs)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GracePolicy {
    pub expiring_soon_threshold_secs: u64,
    pub clock_skew_tolerance_secs: u64,
    pub max_consecutive_skew_violations: u32,
    pub enforce_device_binding: bool,
    pub allow_emergency_export_when_revoked: bool,
    pub watermark_exports_in_hard_grace: bool,
    pub hard_grace_caps: BTreeMap<FeatureKey, u32>,
    pub online_required_offline_read_only: bool,
}

impl GracePolicy {
    pub fn studio_default() -> Self {
        let mut caps = BTreeMap::new();
        caps.insert(FeatureKey::UnlimitedTracks, 64);
        caps.insert(FeatureKey::MultiBusRouting, 8);
        caps.insert(FeatureKey::MultiTrackRecord, 8);
        Self {
            expiring_soon_threshold_secs: 7 * SECONDS_PER_DAY,
            clock_skew_tolerance_secs: 300,
            max_consecutive_skew_violations: 3,
            enforce_device_binding: true,
            allow_emergency_export_when_revoked: true,
            watermark_exports_in_hard_grace: true,
            hard_grace_caps: caps,
            online_required_offline_read_only: true,
        }
    }

    pub fn field_recording() -> Self {
        let mut caps = BTreeMap::new();
        caps.insert(FeatureKey::UnlimitedTracks, 128);
        caps.insert(FeatureKey::MultiBusRouting, 16);
        caps.insert(FeatureKey::MultiTrackRecord, 32);
        Self {
            expiring_soon_threshold_secs: 14 * SECONDS_PER_DAY,
            clock_skew_tolerance_secs: 1_800,
            max_consecutive_skew_violations: 5,
            enforce_device_binding: true,
            allow_emergency_export_when_revoked: true,
            watermark_exports_in_hard_grace: false,
            hard_grace_caps: caps,
            online_required_offline_read_only: true,
        }
    }

    pub fn enterprise_airgapped() -> Self {
        let mut caps = BTreeMap::new();
        caps.insert(FeatureKey::UnlimitedTracks, 256);
        caps.insert(FeatureKey::MultiBusRouting, 32);
        caps.insert(FeatureKey::MultiTrackRecord, 64);
        Self {
            expiring_soon_threshold_secs: 30 * SECONDS_PER_DAY,
            clock_skew_tolerance_secs: 600,
            max_consecutive_skew_violations: 4,
            enforce_device_binding: true,
            allow_emergency_export_when_revoked: true,
            watermark_exports_in_hard_grace: false,
            hard_grace_caps: caps,
            online_required_offline_read_only: true,
        }
    }

    pub fn trial_strict() -> Self {
        let mut caps = BTreeMap::new();
        caps.insert(FeatureKey::UnlimitedTracks, 16);
        caps.insert(FeatureKey::MultiBusRouting, 2);
        caps.insert(FeatureKey::MultiTrackRecord, 2);
        Self {
            expiring_soon_threshold_secs: 2 * SECONDS_PER_DAY,
            clock_skew_tolerance_secs: 120,
            max_consecutive_skew_violations: 2,
            enforce_device_binding: true,
            allow_emergency_export_when_revoked: true,
            watermark_exports_in_hard_grace: true,
            hard_grace_caps: caps,
            online_required_offline_read_only: true,
        }
    }

    pub fn validate(&self) -> Result<(), GraceLeaseError> {
        if self.expiring_soon_threshold_secs == 0 {
            return Err(GraceLeaseError::InvalidPolicy(
                "临期提醒阈值必须大于零".to_string(),
            ));
        }
        if self.clock_skew_tolerance_secs > SECONDS_PER_HOUR {
            return Err(GraceLeaseError::InvalidPolicy(
                "时钟容差不能超过 3600 秒".to_string(),
            ));
        }
        if self.max_consecutive_skew_violations == 0 {
            return Err(GraceLeaseError::InvalidPolicy(
                "连续时钟异常阈值必须大于零".to_string(),
            ));
        }
        for (&feat, &cap) in &self.hard_grace_caps {
            if feat.is_safety_core() {
                return Err(GraceLeaseError::SafetyInvariantViolated(format!(
                    "不能对安全保底功能 {} 设置数量限制",
                    feat.display_name_zh()
                )));
            }
            if cap == 0 {
                return Err(GraceLeaseError::InvalidPolicy(format!(
                    "功能 {} 的硬宽限数量上限不能为零",
                    feat.display_name_zh()
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockWatermark {
    pub last_verified_online_sec: u64,
    pub max_observed_wall_sec: u64,
    pub monotonic_boot_epoch: u64,
    pub accumulated_offline_sec: u64,
    pub offline_restart_count: u32,
    pub rollback_events: u32,
    pub consecutive_skew_violations: u32,
}

impl ClockWatermark {
    pub fn from_online_time(now_sec: u64) -> Result<Self, GraceLeaseError> {
        if now_sec == 0 {
            return Err(GraceLeaseError::InvalidTimestamp(
                "初始在线校验时间必须大于零".to_string(),
            ));
        }
        Ok(Self {
            last_verified_online_sec: now_sec,
            max_observed_wall_sec: now_sec,
            monotonic_boot_epoch: 1,
            accumulated_offline_sec: 0,
            offline_restart_count: 0,
            rollback_events: 0,
            consecutive_skew_violations: 0,
        })
    }

    pub fn advance_online(&mut self, server_now_sec: u64) -> Result<(), GraceLeaseError> {
        if server_now_sec == 0 {
            return Err(GraceLeaseError::InvalidTimestamp(
                "在线服务器时间必须大于零".to_string(),
            ));
        }
        if server_now_sec < self.last_verified_online_sec {
            return Err(GraceLeaseError::ClockRollbackRejected {
                previous_sec: self.last_verified_online_sec,
                incoming_sec: server_now_sec,
            });
        }
        self.last_verified_online_sec = server_now_sec;
        if server_now_sec > self.max_observed_wall_sec {
            self.max_observed_wall_sec = server_now_sec;
        }
        self.accumulated_offline_sec = 0;
        self.offline_restart_count = 0;
        self.consecutive_skew_violations = 0;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockEvaluation {
    pub effective_now_sec: u64,
    pub skew_detected: bool,
    pub rollback_delta_sec: u64,
    pub is_tampered: bool,
    pub reason_zh: String,
}

pub fn evaluate_clock_watermark(
    watermark: &mut ClockWatermark,
    now_wall_sec: u64,
    monotonic_delta_sec: u64,
    is_restart_event: bool,
    tolerance_secs: u64,
    max_skew_violations: u32,
) -> Result<ClockEvaluation, GraceLeaseError> {
    if now_wall_sec == 0 {
        return Err(GraceLeaseError::InvalidTimestamp(
            "当前系统墙钟时间必须大于零".to_string(),
        ));
    }
    if is_restart_event {
        watermark.monotonic_boot_epoch = watermark.monotonic_boot_epoch.saturating_add(1);
        watermark.offline_restart_count = watermark.offline_restart_count.saturating_add(1);
    }
    watermark.accumulated_offline_sec = watermark
        .accumulated_offline_sec
        .saturating_add(monotonic_delta_sec);

    let monotonic_floor = watermark
        .last_verified_online_sec
        .saturating_add(watermark.accumulated_offline_sec);
    let baseline = watermark.max_observed_wall_sec.max(monotonic_floor);

    if now_wall_sec < baseline {
        let delta = baseline - now_wall_sec;
        if delta > tolerance_secs {
            watermark.rollback_events = watermark.rollback_events.saturating_add(1);
            watermark.consecutive_skew_violations =
                watermark.consecutive_skew_violations.saturating_add(1);
            let tampered = watermark.consecutive_skew_violations >= max_skew_violations
                || delta > SECONDS_PER_HOUR;
            return Ok(ClockEvaluation {
                effective_now_sec: baseline,
                skew_detected: true,
                rollback_delta_sec: delta,
                is_tampered: tampered,
                reason_zh: format!(
                    "检测到系统时钟回拨 {} 秒（容差 {} 秒），已启用单调水位线保护",
                    delta, tolerance_secs
                ),
            });
        }
        return Ok(ClockEvaluation {
            effective_now_sec: baseline,
            skew_detected: true,
            rollback_delta_sec: delta,
            is_tampered: false,
            reason_zh: format!("检测到轻微时钟抖动 {} 秒，位于允许容差内", delta),
        });
    }

    watermark.max_observed_wall_sec = now_wall_sec;
    watermark.consecutive_skew_violations = 0;
    Ok(ClockEvaluation {
        effective_now_sec: now_wall_sec,
        skew_detected: false,
        rollback_delta_sec: 0,
        is_tampered: false,
        reason_zh: "时钟单调性校验正常".to_string(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaseEvaluationContext {
    pub now_wall_sec: u64,
    pub monotonic_delta_sec: u64,
    pub is_restart_event: bool,
    pub online_reachable: bool,
    pub revoked_flag: bool,
    pub current_device_id: String,
    pub current_hw_hash: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaseDecision {
    pub lease_id: String,
    pub state: LeaseState,
    pub degrade_mode: DegradeMode,
    pub effective_now_sec: u64,
    pub remaining_lease_secs: u64,
    pub remaining_soft_grace_secs: u64,
    pub remaining_hard_grace_secs: u64,
    pub remaining_restarts: u32,
    pub should_prompt_online_refresh: bool,
    pub urgency_level: u8,
    pub effective_gates: BTreeMap<FeatureKey, FeatureGateLevel>,
    pub reasons_zh: Vec<String>,
    pub audit_fingerprint: u64,
}

pub fn build_effective_gates(
    envelope: &OfflineLeaseEnvelope,
    policy: &GracePolicy,
    mode: DegradeMode,
) -> Result<BTreeMap<FeatureKey, FeatureGateLevel>, GraceLeaseError> {
    let mut gates = BTreeMap::new();
    for &feat in FeatureKey::all() {
        let entitled = envelope.entitled_features.contains(&feat);
        let level = match mode {
            DegradeMode::FullActive | DegradeMode::SoftGrace => {
                if entitled {
                    FeatureGateLevel::Allowed
                } else if feat.is_safety_core() {
                    FeatureGateLevel::Allowed
                } else {
                    FeatureGateLevel::Blocked
                }
            }
            DegradeMode::HardGrace => {
                if feat.is_safety_core() {
                    FeatureGateLevel::Allowed
                } else if !entitled {
                    FeatureGateLevel::Blocked
                } else if feat.is_online_required() && policy.online_required_offline_read_only {
                    FeatureGateLevel::ReadOnly
                } else if matches!(
                    feat,
                    FeatureKey::HighResExport
                        | FeatureKey::BatchStemExport
                        | FeatureKey::DdpImageExport
                ) {
                    if policy.watermark_exports_in_hard_grace {
                        FeatureGateLevel::Watermarked
                    } else {
                        FeatureGateLevel::Allowed
                    }
                } else if let Some(&cap) = policy.hard_grace_caps.get(&feat) {
                    FeatureGateLevel::QuantityCapped(cap)
                } else {
                    FeatureGateLevel::Allowed
                }
            }
            DegradeMode::OfflineReadOnly => match feat {
                FeatureKey::ProjectOpenReadOnly
                | FeatureKey::ProjectSaveSafe
                | FeatureKey::AudioPlaybackBasic
                | FeatureKey::StemEmergencyExport => FeatureGateLevel::Allowed,
                FeatureKey::CloudProjectSync
                | FeatureKey::TeamSeatPool
                | FeatureKey::RealtimeStemShare
                | FeatureKey::ScoreEngravingPrint => FeatureGateLevel::ReadOnly,
                FeatureKey::HighResExport
                | FeatureKey::BatchStemExport
                | FeatureKey::DdpImageExport => {
                    if entitled && policy.watermark_exports_in_hard_grace {
                        FeatureGateLevel::Watermarked
                    } else {
                        FeatureGateLevel::Blocked
                    }
                }
                _ => FeatureGateLevel::Blocked,
            },
            DegradeMode::ClockTampered => match feat {
                FeatureKey::ProjectOpenReadOnly
                | FeatureKey::ProjectSaveSafe
                | FeatureKey::AudioPlaybackBasic
                | FeatureKey::StemEmergencyExport => FeatureGateLevel::Allowed,
                _ => FeatureGateLevel::Blocked,
            },
            DegradeMode::Revoked => match feat {
                FeatureKey::ProjectOpenReadOnly
                | FeatureKey::ProjectSaveSafe
                | FeatureKey::AudioPlaybackBasic => FeatureGateLevel::Allowed,
                FeatureKey::StemEmergencyExport => {
                    if policy.allow_emergency_export_when_revoked {
                        FeatureGateLevel::Watermarked
                    } else {
                        FeatureGateLevel::Blocked
                    }
                }
                _ => FeatureGateLevel::Blocked,
            },
        };
        gates.insert(feat, level);
    }
    validate_non_destructive_safety(&gates, mode)?;
    Ok(gates)
}

pub fn validate_non_destructive_safety(
    gates: &BTreeMap<FeatureKey, FeatureGateLevel>,
    mode: DegradeMode,
) -> Result<(), GraceLeaseError> {
    let required = [
        FeatureKey::ProjectOpenReadOnly,
        FeatureKey::ProjectSaveSafe,
        FeatureKey::AudioPlaybackBasic,
    ];
    for feat in required {
        match gates.get(&feat) {
            Some(level) if level.permits_execution() => {}
            _ => {
                return Err(GraceLeaseError::SafetyInvariantViolated(format!(
                    "模式 {} 下安全核心功能 {} 不得被完全阻断",
                    mode.display_name_zh(),
                    feat.display_name_zh()
                )));
            }
        }
    }
    Ok(())
}

pub fn evaluate_offline_lease(
    envelope: &OfflineLeaseEnvelope,
    policy: &GracePolicy,
    watermark: &mut ClockWatermark,
    ctx: &LeaseEvaluationContext,
) -> Result<LeaseDecision, GraceLeaseError> {
    envelope.validate()?;
    policy.validate()?;

    if policy.enforce_device_binding {
        if ctx.current_device_id != envelope.device_binding.device_id {
            return Err(GraceLeaseError::DeviceMismatch {
                expected_id: envelope.device_binding.device_id.clone(),
                actual_id: ctx.current_device_id.clone(),
            });
        }
        if ctx.current_hw_hash != envelope.device_binding.hardware_fingerprint_hash {
            return Err(GraceLeaseError::HardwareFingerprintMismatch {
                expected_hash: envelope.device_binding.hardware_fingerprint_hash,
                actual_hash: ctx.current_hw_hash,
            });
        }
    }

    let mut reasons = Vec::new();
    if ctx.revoked_flag {
        reasons.push("租约已被远端或管理员吊销，切换至工程安全保底模式".to_string());
        let gates = build_effective_gates(envelope, policy, DegradeMode::Revoked)?;
        let fp = compute_decision_fingerprint(
            &envelope.lease_id,
            LeaseState::Revoked,
            DegradeMode::Revoked,
            ctx.now_wall_sec,
            &gates,
        );
        return Ok(LeaseDecision {
            lease_id: envelope.lease_id.clone(),
            state: LeaseState::Revoked,
            degrade_mode: DegradeMode::Revoked,
            effective_now_sec: ctx.now_wall_sec,
            remaining_lease_secs: 0,
            remaining_soft_grace_secs: 0,
            remaining_hard_grace_secs: 0,
            remaining_restarts: 0,
            should_prompt_online_refresh: true,
            urgency_level: LeaseState::Revoked.urgency_level(),
            effective_gates: gates,
            reasons_zh: reasons,
            audit_fingerprint: fp,
        });
    }

    let tolerance = policy
        .clock_skew_tolerance_secs
        .min(envelope.max_clock_skew_secs);
    let clock_eval = evaluate_clock_watermark(
        watermark,
        ctx.now_wall_sec,
        ctx.monotonic_delta_sec,
        ctx.is_restart_event,
        tolerance,
        policy.max_consecutive_skew_violations,
    )?;
    if clock_eval.skew_detected {
        reasons.push(clock_eval.reason_zh.clone());
    }

    let effective_now = clock_eval.effective_now_sec;
    let remaining_lease = envelope.expires_at_unix_sec.saturating_sub(effective_now);
    let soft_deadline = envelope.soft_grace_deadline_sec();
    let hard_deadline = envelope.hard_grace_deadline_sec();
    let remaining_soft = soft_deadline.saturating_sub(effective_now);
    let remaining_hard = hard_deadline.saturating_sub(effective_now);
    let remaining_restarts = envelope
        .max_offline_restarts
        .saturating_sub(watermark.offline_restart_count);

    let (state, mode, prompt_refresh) = if clock_eval.is_tampered {
        reasons.push("时钟回拨次数或跨度超过安全阈值，需立即联网对时".to_string());
        (
            LeaseState::ClockRollbackSuspended,
            DegradeMode::ClockTampered,
            true,
        )
    } else if watermark.offline_restart_count > envelope.max_offline_restarts {
        reasons.push(format!(
            "离线重启次数（{}）已超过租约上限（{}），降级至离线只读保底",
            watermark.offline_restart_count, envelope.max_offline_restarts
        ));
        (
            LeaseState::GraceExhausted,
            DegradeMode::OfflineReadOnly,
            true,
        )
    } else if effective_now < envelope.expires_at_unix_sec {
        if remaining_lease <= policy.expiring_soon_threshold_secs {
            reasons.push(format!(
                "租约将在 {} 小时内到期，建议提前联网续期",
                remaining_lease.div_ceil(SECONDS_PER_HOUR)
            ));
            (LeaseState::ExpiringSoon, DegradeMode::FullActive, true)
        } else {
            reasons.push("离线租约在有效期内，全功能正常运行".to_string());
            (LeaseState::Active, DegradeMode::FullActive, false)
        }
    } else if effective_now < soft_deadline {
        reasons.push(format!(
            "租约已过标准期，当前处于软宽限期，剩余 {} 小时",
            remaining_soft.div_ceil(SECONDS_PER_HOUR)
        ));
        (LeaseState::InSoftGrace, DegradeMode::SoftGrace, true)
    } else if effective_now < hard_deadline {
        reasons.push(format!(
            "软宽限期已结束，当前处于硬宽限降级期，剩余 {} 小时",
            remaining_hard.div_ceil(SECONDS_PER_HOUR)
        ));
        (LeaseState::InHardGrace, DegradeMode::HardGrace, true)
    } else {
        reasons.push("软硬离线宽限期均已耗尽，已切换至离线只读保底模式".to_string());
        (
            LeaseState::GraceExhausted,
            DegradeMode::OfflineReadOnly,
            true,
        )
    };

    if ctx.online_reachable && prompt_refresh {
        reasons.push("当前网络可达，可立即发起租约续期恢复完整功能".to_string());
    }

    let gates = build_effective_gates(envelope, policy, mode)?;
    let fp = compute_decision_fingerprint(&envelope.lease_id, state, mode, effective_now, &gates);

    Ok(LeaseDecision {
        lease_id: envelope.lease_id.clone(),
        state,
        degrade_mode: mode,
        effective_now_sec: effective_now,
        remaining_lease_secs: remaining_lease,
        remaining_soft_grace_secs: remaining_soft,
        remaining_hard_grace_secs: remaining_hard,
        remaining_restarts,
        should_prompt_online_refresh: prompt_refresh,
        urgency_level: state.urgency_level(),
        effective_gates: gates,
        reasons_zh: reasons,
        audit_fingerprint: fp,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureAccessRequest {
    pub feature: FeatureKey,
    pub requested_count: Option<u32>,
    pub is_existing_project_recovery: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureAccessDecision {
    pub feature: FeatureKey,
    pub allowed: bool,
    pub gate_level: FeatureGateLevel,
    pub effective_limit: Option<u32>,
    pub user_message_zh: String,
    pub fallback_action_zh: String,
}

pub fn check_feature_access(
    decision: &LeaseDecision,
    request: &FeatureAccessRequest,
) -> FeatureAccessDecision {
    let gate = decision
        .effective_gates
        .get(&request.feature)
        .copied()
        .unwrap_or(FeatureGateLevel::Blocked);

    if request.is_existing_project_recovery
        && matches!(
            request.feature,
            FeatureKey::ProjectOpenReadOnly
                | FeatureKey::ProjectSaveSafe
                | FeatureKey::AudioPlaybackBasic
        )
    {
        return FeatureAccessDecision {
            feature: request.feature,
            allowed: true,
            gate_level: FeatureGateLevel::Allowed,
            effective_limit: None,
            user_message_zh: format!(
                "已为既有工程恢复放行安全核心功能：{}",
                request.feature.display_name_zh()
            ),
            fallback_action_zh: "无需降级".to_string(),
        };
    }

    match gate {
        FeatureGateLevel::Allowed => FeatureAccessDecision {
            feature: request.feature,
            allowed: true,
            gate_level: gate,
            effective_limit: None,
            user_message_zh: format!("允许使用功能：{}", request.feature.display_name_zh()),
            fallback_action_zh: "无需降级".to_string(),
        },
        FeatureGateLevel::ReadOnly => FeatureAccessDecision {
            feature: request.feature,
            allowed: false,
            gate_level: gate,
            effective_limit: None,
            user_message_zh: format!(
                "当前处于 {}，功能 {} 仅支持只读查看",
                decision.degrade_mode.display_name_zh(),
                request.feature.display_name_zh()
            ),
            fallback_action_zh: "联网续期租约后恢复写入权限".to_string(),
        },
        FeatureGateLevel::Watermarked => FeatureAccessDecision {
            feature: request.feature,
            allowed: true,
            gate_level: gate,
            effective_limit: None,
            user_message_zh: format!(
                "当前处于 {}，功能 {} 将以带水印或限时长方式运行",
                decision.degrade_mode.display_name_zh(),
                request.feature.display_name_zh()
            ),
            fallback_action_zh: "联网续期租约后可移除水印限制".to_string(),
        },
        FeatureGateLevel::QuantityCapped(limit) => {
            let count = request.requested_count.unwrap_or(1);
            if count <= limit {
                FeatureAccessDecision {
                    feature: request.feature,
                    allowed: true,
                    gate_level: gate,
                    effective_limit: Some(limit),
                    user_message_zh: format!(
                        "功能 {} 在降级上限 {} 内允许执行（请求 {}）",
                        request.feature.display_name_zh(),
                        limit,
                        count
                    ),
                    fallback_action_zh: "超过上限时需联网续期".to_string(),
                }
            } else {
                FeatureAccessDecision {
                    feature: request.feature,
                    allowed: false,
                    gate_level: gate,
                    effective_limit: Some(limit),
                    user_message_zh: format!(
                        "功能 {} 请求数量 {} 超过当前降级上限 {}",
                        request.feature.display_name_zh(),
                        count,
                        limit
                    ),
                    fallback_action_zh: format!("请将数量收敛至 {} 以内或联网续期", limit),
                }
            }
        }
        FeatureGateLevel::Blocked => FeatureAccessDecision {
            feature: request.feature,
            allowed: false,
            gate_level: gate,
            effective_limit: None,
            user_message_zh: format!(
                "当前处于 {}，功能 {} 暂不可用",
                decision.degrade_mode.display_name_zh(),
                request.feature.display_name_zh()
            ),
            fallback_action_zh: "请保存工程并联网续期授权租约".to_string(),
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureGateDiffEntry {
    pub feature: FeatureKey,
    pub previous: FeatureGateLevel,
    pub current: FeatureGateLevel,
    pub is_tightened: bool,
}

pub fn compute_gate_diff(
    previous: &LeaseDecision,
    current: &LeaseDecision,
) -> Vec<FeatureGateDiffEntry> {
    let mut diffs = Vec::new();
    for &feat in FeatureKey::all() {
        let prev = previous
            .effective_gates
            .get(&feat)
            .copied()
            .unwrap_or(FeatureGateLevel::Blocked);
        let curr = current
            .effective_gates
            .get(&feat)
            .copied()
            .unwrap_or(FeatureGateLevel::Blocked);
        if prev != curr {
            let tightened = match (prev, curr) {
                (FeatureGateLevel::QuantityCapped(a), FeatureGateLevel::QuantityCapped(b)) => b < a,
                _ => curr.severity_rank() > prev.severity_rank(),
            };
            diffs.push(FeatureGateDiffEntry {
                feature: feat,
                previous: prev,
                current: curr,
                is_tightened: tightened,
            });
        }
    }
    diffs
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditEventKind {
    Initialized,
    OfflineTick,
    DegradeChanged,
    ClockWarning,
    OnlineRenewed,
    Revoked,
}

impl AuditEventKind {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Initialized => "初始化控制器",
            Self::OfflineTick => "离线心跳评估",
            Self::DegradeChanged => "降级模式切换",
            Self::ClockWarning => "时钟异常告警",
            Self::OnlineRenewed => "在线租约续期",
            Self::Revoked => "租约吊销锁定",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub seq: u64,
    pub timestamp_sec: u64,
    pub kind: AuditEventKind,
    pub state: LeaseState,
    pub degrade_mode: DegradeMode,
    pub summary_zh: String,
    pub fingerprint: u64,
}

#[derive(Debug, Clone)]
pub struct OfflineLeaseController {
    envelope: OfflineLeaseEnvelope,
    policy: GracePolicy,
    watermark: ClockWatermark,
    last_decision: LeaseDecision,
    revoked: bool,
    audit_log: Vec<AuditRecord>,
    next_audit_seq: u64,
}

impl OfflineLeaseController {
    pub fn new(
        envelope: OfflineLeaseEnvelope,
        policy: GracePolicy,
        initial_online_sec: u64,
    ) -> Result<Self, GraceLeaseError> {
        envelope.validate()?;
        policy.validate()?;
        let mut watermark = ClockWatermark::from_online_time(initial_online_sec)?;
        let ctx = LeaseEvaluationContext {
            now_wall_sec: initial_online_sec,
            monotonic_delta_sec: 0,
            is_restart_event: false,
            online_reachable: true,
            revoked_flag: false,
            current_device_id: envelope.device_binding.device_id.clone(),
            current_hw_hash: envelope.device_binding.hardware_fingerprint_hash,
        };
        let decision = evaluate_offline_lease(&envelope, &policy, &mut watermark, &ctx)?;
        let mut controller = Self {
            envelope,
            policy,
            watermark,
            last_decision: decision.clone(),
            revoked: false,
            audit_log: Vec::new(),
            next_audit_seq: 1,
        };
        controller.push_audit(
            initial_online_sec,
            AuditEventKind::Initialized,
            decision.state,
            decision.degrade_mode,
            format!(
                "已加载租约 {}，当前状态：{}",
                decision.lease_id,
                decision.state.display_name_zh()
            ),
            decision.audit_fingerprint,
        );
        Ok(controller)
    }

    pub fn tick_offline(
        &mut self,
        now_wall_sec: u64,
        monotonic_delta_sec: u64,
        is_restart_event: bool,
        online_reachable: bool,
    ) -> Result<LeaseDecision, GraceLeaseError> {
        let prev_mode = self.last_decision.degrade_mode;
        let prev_rollbacks = self.watermark.rollback_events;
        let ctx = LeaseEvaluationContext {
            now_wall_sec,
            monotonic_delta_sec,
            is_restart_event,
            online_reachable,
            revoked_flag: self.revoked,
            current_device_id: self.envelope.device_binding.device_id.clone(),
            current_hw_hash: self.envelope.device_binding.hardware_fingerprint_hash,
        };
        let decision =
            evaluate_offline_lease(&self.envelope, &self.policy, &mut self.watermark, &ctx)?;
        if self.watermark.rollback_events > prev_rollbacks {
            self.push_audit(
                decision.effective_now_sec,
                AuditEventKind::ClockWarning,
                decision.state,
                decision.degrade_mode,
                "检测到时钟回拨并已记录安全告警".to_string(),
                decision.audit_fingerprint,
            );
        }
        let kind = if decision.degrade_mode != prev_mode {
            AuditEventKind::DegradeChanged
        } else {
            AuditEventKind::OfflineTick
        };
        self.push_audit(
            decision.effective_now_sec,
            kind,
            decision.state,
            decision.degrade_mode,
            format!(
                "模式：{} -> {}，剩余硬宽限 {} 秒",
                prev_mode.display_name_zh(),
                decision.degrade_mode.display_name_zh(),
                decision.remaining_hard_grace_secs
            ),
            decision.audit_fingerprint,
        );
        self.last_decision = decision.clone();
        Ok(decision)
    }

    pub fn renew_from_online(
        &mut self,
        incoming: OfflineLeaseEnvelope,
        server_now_sec: u64,
    ) -> Result<LeaseDecision, GraceLeaseError> {
        incoming.validate()?;
        if incoming.sequence_no <= self.envelope.sequence_no {
            return Err(GraceLeaseError::SequenceRegression {
                current_seq: self.envelope.sequence_no,
                incoming_seq: incoming.sequence_no,
            });
        }
        if incoming.device_binding.device_id != self.envelope.device_binding.device_id {
            return Err(GraceLeaseError::DeviceMismatch {
                expected_id: self.envelope.device_binding.device_id.clone(),
                actual_id: incoming.device_binding.device_id.clone(),
            });
        }
        if incoming.device_binding.hardware_fingerprint_hash
            != self.envelope.device_binding.hardware_fingerprint_hash
        {
            return Err(GraceLeaseError::HardwareFingerprintMismatch {
                expected_hash: self.envelope.device_binding.hardware_fingerprint_hash,
                actual_hash: incoming.device_binding.hardware_fingerprint_hash,
            });
        }
        self.watermark.advance_online(server_now_sec)?;
        self.revoked = false;
        self.envelope = incoming;
        let ctx = LeaseEvaluationContext {
            now_wall_sec: server_now_sec,
            monotonic_delta_sec: 0,
            is_restart_event: false,
            online_reachable: true,
            revoked_flag: false,
            current_device_id: self.envelope.device_binding.device_id.clone(),
            current_hw_hash: self.envelope.device_binding.hardware_fingerprint_hash,
        };
        let decision =
            evaluate_offline_lease(&self.envelope, &self.policy, &mut self.watermark, &ctx)?;
        self.push_audit(
            server_now_sec,
            AuditEventKind::OnlineRenewed,
            decision.state,
            decision.degrade_mode,
            format!(
                "在线续期成功，新序列号 {}，状态 {}",
                self.envelope.sequence_no,
                decision.state.display_name_zh()
            ),
            decision.audit_fingerprint,
        );
        self.last_decision = decision.clone();
        Ok(decision)
    }

    pub fn revoke(
        &mut self,
        now_sec: u64,
        reason_zh: &str,
    ) -> Result<LeaseDecision, GraceLeaseError> {
        self.revoked = true;
        let ctx = LeaseEvaluationContext {
            now_wall_sec: now_sec,
            monotonic_delta_sec: 0,
            is_restart_event: false,
            online_reachable: true,
            revoked_flag: true,
            current_device_id: self.envelope.device_binding.device_id.clone(),
            current_hw_hash: self.envelope.device_binding.hardware_fingerprint_hash,
        };
        let decision =
            evaluate_offline_lease(&self.envelope, &self.policy, &mut self.watermark, &ctx)?;
        self.push_audit(
            now_sec,
            AuditEventKind::Revoked,
            decision.state,
            decision.degrade_mode,
            format!("租约吊销：{}", reason_zh),
            decision.audit_fingerprint,
        );
        self.last_decision = decision.clone();
        Ok(decision)
    }

    pub fn query_feature(&self, request: &FeatureAccessRequest) -> FeatureAccessDecision {
        check_feature_access(&self.last_decision, request)
    }

    pub fn current_decision(&self) -> &LeaseDecision {
        &self.last_decision
    }

    pub fn current_envelope(&self) -> &OfflineLeaseEnvelope {
        &self.envelope
    }

    pub fn watermark(&self) -> &ClockWatermark {
        &self.watermark
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit_log
    }

    pub fn render_status_report_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("租约编号：{}", self.envelope.lease_id));
        lines.push(format!("授权账号：{}", self.envelope.account_id));
        lines.push(format!(
            "授权版本：{}",
            self.envelope.edition.display_name_zh()
        ));
        lines.push(format!(
            "租约状态：{}",
            self.last_decision.state.display_name_zh()
        ));
        lines.push(format!(
            "降级模式：{}",
            self.last_decision.degrade_mode.display_name_zh()
        ));
        lines.push(format!(
            "剩余标准期：{} 秒",
            self.last_decision.remaining_lease_secs
        ));
        lines.push(format!(
            "剩余软宽限：{} 秒",
            self.last_decision.remaining_soft_grace_secs
        ));
        lines.push(format!(
            "剩余硬宽限：{} 秒",
            self.last_decision.remaining_hard_grace_secs
        ));
        lines.push(format!(
            "剩余离线重启：{} 次",
            self.last_decision.remaining_restarts
        ));
        lines.push(format!(
            "状态指纹：{:016x}",
            self.last_decision.audit_fingerprint
        ));
        lines.join("\n")
    }

    fn push_audit(
        &mut self,
        timestamp_sec: u64,
        kind: AuditEventKind,
        state: LeaseState,
        degrade_mode: DegradeMode,
        summary_zh: String,
        fingerprint: u64,
    ) {
        if self.audit_log.len() >= MAX_AUDIT_HISTORY {
            self.audit_log.remove(0);
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(AuditRecord {
            seq,
            timestamp_sec,
            kind,
            state,
            degrade_mode,
            summary_zh,
            fingerprint,
        });
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FleetLeaseSummary {
    pub total_seats: usize,
    pub active_count: usize,
    pub grace_count: usize,
    pub degraded_readonly_count: usize,
    pub tampered_or_revoked_count: usize,
    pub error_count: usize,
    pub max_urgency_level: u8,
    pub fleet_fingerprint: u64,
}

pub fn evaluate_fleet_leases(decisions: &[LeaseDecision]) -> FleetLeaseSummary {
    let mut active_count = 0usize;
    let mut grace_count = 0usize;
    let mut degraded_readonly_count = 0usize;
    let mut tampered_or_revoked_count = 0usize;
    let mut max_urgency_level = 0u8;
    let mut fp = FNV_OFFSET_BASIS;

    for d in decisions {
        match d.state {
            LeaseState::Active | LeaseState::ExpiringSoon => active_count += 1,
            LeaseState::InSoftGrace | LeaseState::InHardGrace => grace_count += 1,
            LeaseState::GraceExhausted => degraded_readonly_count += 1,
            LeaseState::ClockRollbackSuspended | LeaseState::Revoked => {
                tampered_or_revoked_count += 1
            }
        }
        if d.urgency_level > max_urgency_level {
            max_urgency_level = d.urgency_level;
        }
        fnv_feed_u64(&mut fp, d.audit_fingerprint);
    }

    FleetLeaseSummary {
        total_seats: decisions.len(),
        active_count,
        grace_count,
        degraded_readonly_count,
        tampered_or_revoked_count,
        error_count: 0,
        max_urgency_level,
        fleet_fingerprint: fp,
    }
}

pub fn encode_lease_text(envelope: &OfflineLeaseEnvelope) -> Result<String, GraceLeaseError> {
    envelope.validate()?;
    let features = envelope
        .entitled_features
        .iter()
        .map(|f| f.as_code())
        .collect::<Vec<_>>()
        .join(",");
    let body_lines = vec![
        format!("header={}", CODEC_HEADER),
        format!("lease_id={}", envelope.lease_id),
        format!("account_id={}", envelope.account_id),
        format!("edition={}", envelope.edition.as_code()),
        format!("issued_at={}", envelope.issued_at_unix_sec),
        format!("expires_at={}", envelope.expires_at_unix_sec),
        format!("soft_grace={}", envelope.soft_grace_secs),
        format!("hard_grace={}", envelope.hard_grace_secs),
        format!("max_clock_skew={}", envelope.max_clock_skew_secs),
        format!("max_offline_restarts={}", envelope.max_offline_restarts),
        format!("sequence_no={}", envelope.sequence_no),
        format!("device_id={}", envelope.device_binding.device_id),
        format!(
            "hw_hash={:016x}",
            envelope.device_binding.hardware_fingerprint_hash
        ),
        format!("platform_tag={}", envelope.device_binding.platform_tag),
        format!("seat_index={}", envelope.device_binding.seat_index),
        format!("max_seats={}", envelope.device_binding.max_seats),
        format!("features={}", features),
        format!("signature={:016x}", envelope.signature_hash),
    ];
    let payload = body_lines.join("\n");
    let checksum = fnv1a_str(&payload);
    Ok(format!("{}\nchecksum={:016x}", payload, checksum))
}

pub fn decode_lease_text(text: &str) -> Result<OfflineLeaseEnvelope, GraceLeaseError> {
    let mut payload_lines = Vec::new();
    let mut checksum_opt = None;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(hex) = line.strip_prefix("checksum=") {
            let parsed = u64::from_str_radix(hex, 16)
                .map_err(|_| GraceLeaseError::CodecFormat("校验和十六进制格式错误".to_string()))?;
            checksum_opt = Some(parsed);
        } else {
            payload_lines.push(line);
        }
    }
    let expected_checksum = checksum_opt
        .ok_or_else(|| GraceLeaseError::CodecFormat("缺少 checksum 完整性校验行".to_string()))?;
    let payload = payload_lines.join("\n");
    let actual_checksum = fnv1a_str(&payload);
    if actual_checksum != expected_checksum {
        return Err(GraceLeaseError::ChecksumMismatch {
            expected_hash: expected_checksum,
            actual_hash: actual_checksum,
        });
    }

    let mut kv = BTreeMap::new();
    for line in payload_lines {
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| GraceLeaseError::CodecFormat(format!("无效键值行：{}", line)))?;
        kv.insert(k.to_string(), v.to_string());
    }

    let header = take_field(&kv, "header")?;
    if header != CODEC_HEADER {
        return Err(GraceLeaseError::CodecFormat(format!(
            "不支持的规范头：{}",
            header
        )));
    }
    let edition = LicenseEdition::from_code(&take_field(&kv, "edition")?)?;
    let issued_at = parse_u64(&kv, "issued_at")?;
    let expires_at = parse_u64(&kv, "expires_at")?;
    let soft_grace = parse_u64(&kv, "soft_grace")?;
    let hard_grace = parse_u64(&kv, "hard_grace")?;
    let max_clock_skew = parse_u64(&kv, "max_clock_skew")?;
    let max_offline_restarts = parse_u32(&kv, "max_offline_restarts")?;
    let sequence_no = parse_u64(&kv, "sequence_no")?;
    let hw_hash = parse_hex_u64(&kv, "hw_hash")?;
    let seat_index = parse_u32(&kv, "seat_index")?;
    let max_seats = parse_u32(&kv, "max_seats")?;
    let signature_hash = parse_hex_u64(&kv, "signature")?;
    let features_raw = take_field(&kv, "features")?;
    let mut entitled_features = BTreeSet::new();
    for token in features_raw.split(',') {
        let trimmed = token.trim();
        if !trimmed.is_empty() {
            entitled_features.insert(FeatureKey::from_code(trimmed)?);
        }
    }

    let envelope = OfflineLeaseEnvelope {
        lease_id: take_field(&kv, "lease_id")?,
        account_id: take_field(&kv, "account_id")?,
        edition,
        issued_at_unix_sec: issued_at,
        expires_at_unix_sec: expires_at,
        soft_grace_secs: soft_grace,
        hard_grace_secs: hard_grace,
        max_clock_skew_secs: max_clock_skew,
        max_offline_restarts,
        sequence_no,
        device_binding: DeviceBinding {
            device_id: take_field(&kv, "device_id")?,
            hardware_fingerprint_hash: hw_hash,
            platform_tag: take_field(&kv, "platform_tag")?,
            seat_index,
            max_seats,
        },
        entitled_features,
        signature_hash,
    };
    envelope.validate()?;
    Ok(envelope)
}

pub fn render_audit_report_zh(records: &[AuditRecord]) -> String {
    let mut lines = Vec::new();
    for rec in records {
        lines.push(format!(
            "#{} [{}] {} | 状态={} | 模式={} | {} | 指纹={:016x}",
            rec.seq,
            rec.timestamp_sec,
            rec.kind.display_name_zh(),
            rec.state.display_name_zh(),
            rec.degrade_mode.display_name_zh(),
            rec.summary_zh,
            rec.fingerprint
        ));
    }
    lines.join("\n")
}

fn take_field(map: &BTreeMap<String, String>, key: &str) -> Result<String, GraceLeaseError> {
    map.get(key)
        .cloned()
        .ok_or_else(|| GraceLeaseError::CodecFormat(format!("缺少必填字段：{}", key)))
}

fn parse_u64(map: &BTreeMap<String, String>, key: &str) -> Result<u64, GraceLeaseError> {
    let raw = take_field(map, key)?;
    raw.parse::<u64>()
        .map_err(|_| GraceLeaseError::CodecFormat(format!("字段 {} 不是有效整数", key)))
}

fn parse_u32(map: &BTreeMap<String, String>, key: &str) -> Result<u32, GraceLeaseError> {
    let raw = take_field(map, key)?;
    raw.parse::<u32>()
        .map_err(|_| GraceLeaseError::CodecFormat(format!("字段 {} 不是有效整数", key)))
}

fn parse_hex_u64(map: &BTreeMap<String, String>, key: &str) -> Result<u64, GraceLeaseError> {
    let raw = take_field(map, key)?;
    u64::from_str_radix(&raw, 16)
        .map_err(|_| GraceLeaseError::CodecFormat(format!("字段 {} 不是有效十六进制数", key)))
}

fn compute_decision_fingerprint(
    lease_id: &str,
    state: LeaseState,
    mode: DegradeMode,
    effective_now_sec: u64,
    gates: &BTreeMap<FeatureKey, FeatureGateLevel>,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv_feed_str(&mut h, lease_id);
    fnv_feed_u64(&mut h, u64::from(state.urgency_level()));
    fnv_feed_str(&mut h, state.display_name_zh());
    fnv_feed_str(&mut h, mode.display_name_zh());
    fnv_feed_u64(&mut h, effective_now_sec);
    for (feat, gate) in gates {
        fnv_feed_str(&mut h, feat.as_code());
        fnv_feed_u64(&mut h, u64::from(gate.severity_rank()));
        if let FeatureGateLevel::QuantityCapped(n) = gate {
            fnv_feed_u64(&mut h, u64::from(*n));
        }
    }
    h
}

fn fnv1a_str(s: &str) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv_feed_bytes(&mut h, s.as_bytes());
    h
}

fn fnv_feed_str(h: &mut u64, s: &str) {
    fnv_feed_bytes(h, s.as_bytes());
    fnv_feed_bytes(h, &[0xff]);
}

fn fnv_feed_u64(h: &mut u64, v: u64) {
    fnv_feed_bytes(h, &v.to_le_bytes());
}

fn fnv_feed_bytes(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h ^= u64::from(b);
        *h = h.wrapping_mul(FNV_PRIME);
    }
}

#[cfg(test)]
mod tests;
