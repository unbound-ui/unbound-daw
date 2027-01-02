use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const SCHEMA_VERSION_VAL: u32 = 1;
const MODULE_EXT_KEY_VAL: &str = "live_int_redundant_dual_rig_heartbeat_failover_spec_v1";
const DEFAULT_HEARTBEAT_INTERVAL_MS_VAL: u64 = 20;
const DEFAULT_HEARTBEAT_TIMEOUT_MS_VAL: u64 = 80;
const DEFAULT_CROSSFADE_DURATION_MS_VAL: u64 = 8;
const DEFAULT_EMERGENCY_CUT_MS_VAL: u64 = 2;
const DEFAULT_FAILBACK_COOLDOWN_MS_VAL: u64 = 30_000;
const DEFAULT_MANUAL_CONFIRM_TTL_MS_VAL: u64 = 5_000;
const DEFAULT_SPLIT_BRAIN_LEASE_MS_VAL: u64 = 250;
const DEFAULT_PILOT_FREQ_HZ_VAL: f64 = 18_500.0;
const DEFAULT_PILOT_MIN_RMS_DBFS_VAL: f64 = -42.0;
const DEFAULT_PILOT_MIN_SNR_DB_VAL: f64 = 36.0;
const DEFAULT_MAX_CLOCK_DRIFT_PPM_VAL: f64 = 25.0;
const DEFAULT_MAX_TIMECODE_SKEW_MS_VAL: f64 = 2.0;
const DEFAULT_MAX_JITTER_MS_VAL: f64 = 4.5;
const DEFAULT_MAX_DROPOUT_FRAMES_VAL: u32 = 3;
const DEFAULT_MIN_STANDBY_SCORE_VAL: u32 = 720;
const MAX_AUDIT_EVENTS_VAL: usize = 512;
const MAX_PROBE_HISTORY_VAL: usize = 256;
const MAX_TIMELINE_CHECKPOINTS_VAL: usize = 256;
const MAX_SPLIT_BRAIN_RECORDS_VAL: usize = 128;
const HEALTHY_PROMOTE_STREAK_VAL: u32 = 3;
const EWMA_ALPHA_VAL: f64 = 0.25;
const PILOT_FREQ_TOLERANCE_HZ_VAL: f64 = 12.0;

pub fn schema_version() -> u32 {
    SCHEMA_VERSION_VAL
}

pub fn module_ext_key() -> &'static str {
    MODULE_EXT_KEY_VAL
}

pub fn default_heartbeat_interval_ms() -> u64 {
    DEFAULT_HEARTBEAT_INTERVAL_MS_VAL
}

pub fn default_heartbeat_timeout_ms() -> u64 {
    DEFAULT_HEARTBEAT_TIMEOUT_MS_VAL
}

pub fn default_crossfade_duration_ms() -> u64 {
    DEFAULT_CROSSFADE_DURATION_MS_VAL
}

pub fn default_failback_cooldown_ms() -> u64 {
    DEFAULT_FAILBACK_COOLDOWN_MS_VAL
}

pub fn max_audit_events() -> usize {
    MAX_AUDIT_EVENTS_VAL
}

pub fn max_probe_history_per_rig() -> usize {
    MAX_PROBE_HISTORY_VAL
}

pub fn max_timeline_checkpoints() -> usize {
    MAX_TIMELINE_CHECKPOINTS_VAL
}

pub fn min_pilot_snr_db() -> f64 {
    DEFAULT_PILOT_MIN_SNR_DB_VAL
}

pub fn max_clock_drift_ppm() -> f64 {
    DEFAULT_MAX_CLOCK_DRIFT_PPM_VAL
}

pub fn max_jitter_ms() -> f64 {
    DEFAULT_MAX_JITTER_MS_VAL
}

pub fn max_dropout_frames() -> u32 {
    DEFAULT_MAX_DROPOUT_FRAMES_VAL
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RigId {
    RigA,
    RigB,
}

impl RigId {
    pub fn other(self) -> Self {
        match self {
            Self::RigA => Self::RigB,
            Self::RigB => Self::RigA,
        }
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::RigA => "RIG_A",
            Self::RigB => "RIG_B",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RigA => "主机位 A",
            Self::RigB => "备机位 B",
        }
    }

    pub fn parse_code(code: &str) -> Option<Self> {
        match code.trim() {
            "RIG_A" | "A" | "rig_a" => Some(Self::RigA),
            "RIG_B" | "B" | "rig_b" => Some(Self::RigB),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RigRole {
    PrimaryActive,
    HotStandby,
    StandbyWarming,
    IsolatedFenced,
    MaintenanceOffline,
}

impl RigRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PrimaryActive => "当前主播",
            Self::HotStandby => "热备就绪",
            Self::StandbyWarming => "热备预热中",
            Self::IsolatedFenced => "隔离围栏",
            Self::MaintenanceOffline => "维护离线",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StandbyReadiness {
    NotSynced,
    Syncing,
    ArmedHot,
    DegradedArm,
    Fenced,
}

impl StandbyReadiness {
    pub fn can_accept_cut(self) -> bool {
        matches!(self, Self::ArmedHot | Self::DegradedArm)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NotSynced => "未同步",
            Self::Syncing => "同步中",
            Self::ArmedHot => "热备待命",
            Self::DegradedArm => "降级可切",
            Self::Fenced => "已隔离禁止切换",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProbeChannelKind {
    NetworkHeartbeat,
    AudioPilotTone,
    TimecodeLock,
    WordClockSync,
    DanteStreamHealth,
    MidiBridgeAlive,
}

impl ProbeChannelKind {
    pub fn all() -> [Self; 6] {
        [
            Self::NetworkHeartbeat,
            Self::AudioPilotTone,
            Self::TimecodeLock,
            Self::WordClockSync,
            Self::DanteStreamHealth,
            Self::MidiBridgeAlive,
        ]
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::NetworkHeartbeat => "net_hb",
            Self::AudioPilotTone => "pilot_tone",
            Self::TimecodeLock => "timecode",
            Self::WordClockSync => "word_clock",
            Self::DanteStreamHealth => "dante_stream",
            Self::MidiBridgeAlive => "midi_bridge",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NetworkHeartbeat => "网络心跳通道",
            Self::AudioPilotTone => "音频导频导通",
            Self::TimecodeLock => "时间码锁定",
            Self::WordClockSync => "字时钟同步",
            Self::DanteStreamHealth => "Dante 音频流健康",
            Self::MidiBridgeAlive => "MIDI 桥接存活",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProbeVerdict {
    Healthy,
    Warning,
    Critical,
    Missing,
    Corrupted,
}

impl ProbeVerdict {
    pub fn score_factor_permille(self) -> u32 {
        match self {
            Self::Healthy => 1000,
            Self::Warning => 700,
            Self::Critical => 200,
            Self::Missing => 0,
            Self::Corrupted => 0,
        }
    }

    pub fn severity_rank(self) -> u8 {
        match self {
            Self::Healthy => 0,
            Self::Warning => 1,
            Self::Missing => 2,
            Self::Critical => 3,
            Self::Corrupted => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Warning => "预警",
            Self::Critical => "严重异常",
            Self::Missing => "探测缺失",
            Self::Corrupted => "帧校验损坏",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FailoverMode {
    AutomaticSeamless,
    AutomaticGuarded,
    ManualConfirm,
    LockedPrimary,
    LockedStandby,
}

impl FailoverMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutomaticSeamless => "全自动无感切换",
            Self::AutomaticGuarded => "自动保护切换",
            Self::ManualConfirm => "人工确认切换",
            Self::LockedPrimary => "锁定主机位",
            Self::LockedStandby => "锁定备机位",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FailoverTrigger {
    HeartbeatTimeout,
    PilotToneLoss,
    AudioDropoutBurst,
    ClockDriftExceeded,
    TimecodeDesync,
    PacketJitterExceeded,
    ManualOperatorCut,
    PrimaryFenced,
    AutoFailbackCooldown,
    SplitBrainArbitration,
}

impl FailoverTrigger {
    pub fn is_emergency(self) -> bool {
        matches!(
            self,
            Self::PilotToneLoss
                | Self::AudioDropoutBurst
                | Self::PrimaryFenced
                | Self::SplitBrainArbitration
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HeartbeatTimeout => "心跳超时",
            Self::PilotToneLoss => "导频导通丢失",
            Self::AudioDropoutBurst => "音频丢帧突发",
            Self::ClockDriftExceeded => "字时钟漂移超限",
            Self::TimecodeDesync => "时间码失锁",
            Self::PacketJitterExceeded => "网络抖动超限",
            Self::ManualOperatorCut => "导播人工切机",
            Self::PrimaryFenced => "主机被隔离围栏",
            Self::AutoFailbackCooldown => "回切冷却完成恢复",
            Self::SplitBrainArbitration => "双主裂脑仲裁",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FailoverDecisionKind {
    HoldCurrent,
    PreArmStandby,
    RequestOperatorConfirm,
    ExecuteSeamlessCut,
    ExecuteEmergencyCut,
    RejectStandbyUnready,
    FenceStalePrimary,
    ScheduleFailback,
    LockSplitBrain,
}

impl FailoverDecisionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HoldCurrent => "保持当前主播",
            Self::PreArmStandby => "预武装热备",
            Self::RequestOperatorConfirm => "等待导播确认",
            Self::ExecuteSeamlessCut => "执行无感交叉切换",
            Self::ExecuteEmergencyCut => "执行紧急硬切",
            Self::RejectStandbyUnready => "备机未就绪拒绝切换",
            Self::FenceStalePrimary => "隔离陈旧主机",
            Self::ScheduleFailback => "进入回切冷却评估",
            Self::LockSplitBrain => "裂脑冻结保护",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    EqualPowerSineCosine,
    LinearRamp,
    SCurveSmooth,
    HardCutZeroCross,
}

impl CrossfadeCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPowerSineCosine => "等功率正余弦",
            Self::LinearRamp => "线性斜坡",
            Self::SCurveSmooth => "平滑 S 曲线",
            Self::HardCutZeroCross => "过零硬切",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DirectorPhase {
    SteadyDualLock,
    DegradedMonitoring,
    ConfirmPending,
    Crossfading,
    PostCutVerify,
    FailbackCooldown,
    SplitBrainHold,
    SingleRigEmergency,
}

impl DirectorPhase {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::SteadyDualLock => "STEADY_DUAL_LOCK",
            Self::DegradedMonitoring => "DEGRADED_MONITORING",
            Self::ConfirmPending => "CONFIRM_PENDING",
            Self::Crossfading => "CROSSFADING",
            Self::PostCutVerify => "POST_CUT_VERIFY",
            Self::FailbackCooldown => "FAILBACK_COOLDOWN",
            Self::SplitBrainHold => "SPLIT_BRAIN_HOLD",
            Self::SingleRigEmergency => "SINGLE_RIG_EMERGENCY",
        }
    }

    pub fn parse_code(code: &str) -> Option<Self> {
        match code.trim() {
            "STEADY_DUAL_LOCK" => Some(Self::SteadyDualLock),
            "DEGRADED_MONITORING" => Some(Self::DegradedMonitoring),
            "CONFIRM_PENDING" => Some(Self::ConfirmPending),
            "CROSSFADING" => Some(Self::Crossfading),
            "POST_CUT_VERIFY" => Some(Self::PostCutVerify),
            "FAILBACK_COOLDOWN" => Some(Self::FailbackCooldown),
            "SPLIT_BRAIN_HOLD" => Some(Self::SplitBrainHold),
            "SINGLE_RIG_EMERGENCY" => Some(Self::SingleRigEmergency),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SteadyDualLock => "双机稳态锁定",
            Self::DegradedMonitoring => "降级监测中",
            Self::ConfirmPending => "待导播确认",
            Self::Crossfading => "交叉淡化切换中",
            Self::PostCutVerify => "切换后校验",
            Self::FailbackCooldown => "回切冷却中",
            Self::SplitBrainHold => "裂脑保持保护",
            Self::SingleRigEmergency => "单机应急运行",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
    Emergency,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "警告",
            Self::Critical => "严重",
            Self::Emergency => "紧急",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditCategory {
    ProbeIngest,
    HealthEvaluation,
    StateTransition,
    FailoverCut,
    SplitBrainFence,
    FailbackControl,
    ConfigChange,
    CrossfadeProgress,
    OperatorAction,
    ReplayCheckpoint,
}

impl AuditCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ProbeIngest => "探测采集",
            Self::HealthEvaluation => "健康评估",
            Self::StateTransition => "状态迁移",
            Self::FailoverCut => "切机指令",
            Self::SplitBrainFence => "裂脑围栏",
            Self::FailbackControl => "回切控制",
            Self::ConfigChange => "策略变更",
            Self::CrossfadeProgress => "淡化进度",
            Self::OperatorAction => "导播操作",
            Self::ReplayCheckpoint => "快照检查点",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertCode {
    HeartbeatMissing,
    PilotToneDrop,
    PilotFreqDrift,
    AudioDropoutSpike,
    ClockDriftWarning,
    ClockUnlocked,
    TimecodeSkewHigh,
    JitterHigh,
    PacketLossHigh,
    CrcCorrupted,
    StandbyNotReady,
    SplitBrainDetected,
    RigFenced,
    ManualConfirmPending,
    FailbackCooldownActive,
    SingleRigOnly,
}

impl AlertCode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HeartbeatMissing => "心跳中断或超时",
            Self::PilotToneDrop => "导频音频电平/信噪比跌落",
            Self::PilotFreqDrift => "导频频率偏移超限",
            Self::AudioDropoutSpike => "音频丢帧突发告警",
            Self::ClockDriftWarning => "字时钟漂移偏高",
            Self::ClockUnlocked => "字时钟失锁",
            Self::TimecodeSkewHigh => "时间码偏差超限",
            Self::JitterHigh => "网络抖动偏高",
            Self::PacketLossHigh => "丢包率超限",
            Self::CrcCorrupted => "探测帧 CRC 校验损坏",
            Self::StandbyNotReady => "热备机未达到可切标准",
            Self::SplitBrainDetected => "检测到双主裂脑冲突",
            Self::RigFenced => "机位处于隔离围栏状态",
            Self::ManualConfirmPending => "人工切机确认等待中",
            Self::FailbackCooldownActive => "回切冷却窗口生效中",
            Self::SingleRigOnly => "当前仅单机应急导通",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpecError {
    InvalidPolicy(String),
    InvalidRigIdentity(String),
    RigConfigMismatch(String),
    InvalidProbeSample(String),
    InvalidTimestamp(String),
    ConfirmationNotFound(u64),
    ConfirmationExpired(u64),
    StandbyUnavailable(String),
    MaintenanceRejected(String),
    SplitBrainState(String),
    CodecFormatError(String),
    InvariantViolation(String),
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "策略配置非法：{}", msg),
            Self::InvalidRigIdentity(msg) => write!(f, "机位身份参数非法：{}", msg),
            Self::RigConfigMismatch(msg) => write!(f, "双机音频参数不一致：{}", msg),
            Self::InvalidProbeSample(msg) => write!(f, "探测样本非法：{}", msg),
            Self::InvalidTimestamp(msg) => write!(f, "时间戳异常：{}", msg),
            Self::ConfirmationNotFound(id) => write!(f, "未找到编号为 {} 的人工切机确认单", id),
            Self::ConfirmationExpired(id) => write!(f, "人工切机确认单 {} 已过期", id),
            Self::StandbyUnavailable(msg) => write!(f, "备机不可用：{}", msg),
            Self::MaintenanceRejected(msg) => write!(f, "维护模式切换被拒绝：{}", msg),
            Self::SplitBrainState(msg) => write!(f, "裂脑状态异常：{}", msg),
            Self::CodecFormatError(msg) => write!(f, "快照编解码失败：{}", msg),
            Self::InvariantViolation(msg) => write!(f, "导播状态机不变量违规：{}", msg),
        }
    }
}

impl Error for SpecError {}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelProbeThreshold {
    pub channel: ProbeChannelKind,
    pub max_latency_ms: f64,
    pub max_jitter_ms: f64,
    pub min_pilot_snr_db: f64,
    pub max_clock_drift_ppm: f64,
    pub max_timecode_skew_ms: f64,
    pub consecutive_miss_warn: u32,
    pub consecutive_miss_fail: u32,
    pub weight_permille: u32,
    pub required_for_arm: bool,
}

impl ChannelProbeThreshold {
    pub fn default_for(channel: ProbeChannelKind) -> Self {
        match channel {
            ProbeChannelKind::NetworkHeartbeat => Self {
                channel,
                max_latency_ms: 15.0,
                max_jitter_ms: DEFAULT_MAX_JITTER_MS_VAL,
                min_pilot_snr_db: 0.0,
                max_clock_drift_ppm: 100.0,
                max_timecode_skew_ms: 10.0,
                consecutive_miss_warn: 2,
                consecutive_miss_fail: 4,
                weight_permille: 240,
                required_for_arm: true,
            },
            ProbeChannelKind::AudioPilotTone => Self {
                channel,
                max_latency_ms: 12.0,
                max_jitter_ms: 3.0,
                min_pilot_snr_db: DEFAULT_PILOT_MIN_SNR_DB_VAL,
                max_clock_drift_ppm: 50.0,
                max_timecode_skew_ms: 5.0,
                consecutive_miss_warn: 1,
                consecutive_miss_fail: 2,
                weight_permille: 280,
                required_for_arm: true,
            },
            ProbeChannelKind::TimecodeLock => Self {
                channel,
                max_latency_ms: 10.0,
                max_jitter_ms: 2.5,
                min_pilot_snr_db: 0.0,
                max_clock_drift_ppm: 40.0,
                max_timecode_skew_ms: DEFAULT_MAX_TIMECODE_SKEW_MS_VAL,
                consecutive_miss_warn: 2,
                consecutive_miss_fail: 4,
                weight_permille: 140,
                required_for_arm: false,
            },
            ProbeChannelKind::WordClockSync => Self {
                channel,
                max_latency_ms: 8.0,
                max_jitter_ms: 2.0,
                min_pilot_snr_db: 0.0,
                max_clock_drift_ppm: DEFAULT_MAX_CLOCK_DRIFT_PPM_VAL,
                max_timecode_skew_ms: 2.0,
                consecutive_miss_warn: 2,
                consecutive_miss_fail: 3,
                weight_permille: 140,
                required_for_arm: true,
            },
            ProbeChannelKind::DanteStreamHealth => Self {
                channel,
                max_latency_ms: 10.0,
                max_jitter_ms: 3.5,
                min_pilot_snr_db: 0.0,
                max_clock_drift_ppm: 35.0,
                max_timecode_skew_ms: 4.0,
                consecutive_miss_warn: 2,
                consecutive_miss_fail: 3,
                weight_permille: 140,
                required_for_arm: true,
            },
            ProbeChannelKind::MidiBridgeAlive => Self {
                channel,
                max_latency_ms: 25.0,
                max_jitter_ms: 8.0,
                min_pilot_snr_db: 0.0,
                max_clock_drift_ppm: 200.0,
                max_timecode_skew_ms: 20.0,
                consecutive_miss_warn: 3,
                consecutive_miss_fail: 6,
                weight_permille: 60,
                required_for_arm: false,
            },
        }
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if !self.max_latency_ms.is_finite() || self.max_latency_ms <= 0.0 {
            return Err(SpecError::InvalidPolicy(
                "通道最大延迟阈值必须为正有限数".to_string(),
            ));
        }
        if !self.max_jitter_ms.is_finite() || self.max_jitter_ms <= 0.0 {
            return Err(SpecError::InvalidPolicy(
                "通道最大抖动阈值必须为正有限数".to_string(),
            ));
        }
        if !self.min_pilot_snr_db.is_finite() || self.min_pilot_snr_db < 0.0 {
            return Err(SpecError::InvalidPolicy(
                "导频最低信噪比阈值不能为负数".to_string(),
            ));
        }
        if !self.max_clock_drift_ppm.is_finite() || self.max_clock_drift_ppm <= 0.0 {
            return Err(SpecError::InvalidPolicy(
                "最大字时钟漂移阈值必须大于零".to_string(),
            ));
        }
        if !self.max_timecode_skew_ms.is_finite() || self.max_timecode_skew_ms <= 0.0 {
            return Err(SpecError::InvalidPolicy(
                "最大时间码偏差阈值必须大于零".to_string(),
            ));
        }
        if self.consecutive_miss_warn == 0
            || self.consecutive_miss_fail < self.consecutive_miss_warn
        {
            return Err(SpecError::InvalidPolicy(
                "连续丢失故障阈值必须不小于预警阈值且大于零".to_string(),
            ));
        }
        if self.weight_permille == 0 || self.weight_permille > 1000 {
            return Err(SpecError::InvalidPolicy(
                "通道权重千分比必须在 1 到 1000 之间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FailoverPolicy {
    pub mode: FailoverMode,
    pub heartbeat_interval_ms: u64,
    pub heartbeat_timeout_ms: u64,
    pub pilot_tone_freq_hz: f64,
    pub pilot_tone_min_rms_dbfs: f64,
    pub pilot_tone_min_snr_db: f64,
    pub max_dropout_frames_before_cut: u32,
    pub max_clock_drift_ppm: f64,
    pub max_timecode_skew_ms: f64,
    pub crossfade_curve: CrossfadeCurve,
    pub crossfade_duration_ms: u64,
    pub emergency_cut_ms: u64,
    pub failback_cooldown_ms: u64,
    pub manual_confirm_ttl_ms: u64,
    pub split_brain_lease_ms: u64,
    pub min_standby_health_score: u32,
    pub allow_auto_failback: bool,
    pub require_pilot_tone_for_arm: bool,
    pub require_word_clock_lock: bool,
    pub max_audit_retention: usize,
    pub channel_thresholds: BTreeMap<ProbeChannelKind, ChannelProbeThreshold>,
}

impl FailoverPolicy {
    pub fn default_seamless() -> Self {
        let mut channel_thresholds = BTreeMap::new();
        for ch in ProbeChannelKind::all() {
            channel_thresholds.insert(ch, ChannelProbeThreshold::default_for(ch));
        }
        Self {
            mode: FailoverMode::AutomaticSeamless,
            heartbeat_interval_ms: DEFAULT_HEARTBEAT_INTERVAL_MS_VAL,
            heartbeat_timeout_ms: DEFAULT_HEARTBEAT_TIMEOUT_MS_VAL,
            pilot_tone_freq_hz: DEFAULT_PILOT_FREQ_HZ_VAL,
            pilot_tone_min_rms_dbfs: DEFAULT_PILOT_MIN_RMS_DBFS_VAL,
            pilot_tone_min_snr_db: DEFAULT_PILOT_MIN_SNR_DB_VAL,
            max_dropout_frames_before_cut: DEFAULT_MAX_DROPOUT_FRAMES_VAL,
            max_clock_drift_ppm: DEFAULT_MAX_CLOCK_DRIFT_PPM_VAL,
            max_timecode_skew_ms: DEFAULT_MAX_TIMECODE_SKEW_MS_VAL,
            crossfade_curve: CrossfadeCurve::EqualPowerSineCosine,
            crossfade_duration_ms: DEFAULT_CROSSFADE_DURATION_MS_VAL,
            emergency_cut_ms: DEFAULT_EMERGENCY_CUT_MS_VAL,
            failback_cooldown_ms: DEFAULT_FAILBACK_COOLDOWN_MS_VAL,
            manual_confirm_ttl_ms: DEFAULT_MANUAL_CONFIRM_TTL_MS_VAL,
            split_brain_lease_ms: DEFAULT_SPLIT_BRAIN_LEASE_MS_VAL,
            min_standby_health_score: DEFAULT_MIN_STANDBY_SCORE_VAL,
            allow_auto_failback: false,
            require_pilot_tone_for_arm: true,
            require_word_clock_lock: true,
            max_audit_retention: MAX_AUDIT_EVENTS_VAL,
            channel_thresholds,
        }
    }

    pub fn conservative_guarded() -> Self {
        let mut policy = Self::default_seamless();
        policy.mode = FailoverMode::AutomaticGuarded;
        policy.heartbeat_timeout_ms = 120;
        policy.crossfade_duration_ms = 12;
        policy.failback_cooldown_ms = 60_000;
        policy.min_standby_health_score = 800;
        policy
    }

    pub fn manual_broadcast() -> Self {
        let mut policy = Self::default_seamless();
        policy.mode = FailoverMode::ManualConfirm;
        policy.manual_confirm_ttl_ms = 10_000;
        policy.allow_auto_failback = false;
        policy
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if self.heartbeat_interval_ms == 0 || self.heartbeat_interval_ms > 5_000 {
            return Err(SpecError::InvalidPolicy(
                "心跳探测周期必须在 1 到 5000 毫秒之间".to_string(),
            ));
        }
        if self.heartbeat_timeout_ms < self.heartbeat_interval_ms.saturating_mul(2) {
            return Err(SpecError::InvalidPolicy(
                "心跳超时阈值必须至少为探测周期的 2 倍".to_string(),
            ));
        }
        if !self.pilot_tone_freq_hz.is_finite()
            || self.pilot_tone_freq_hz < 20.0
            || self.pilot_tone_freq_hz > 22_000.0
        {
            return Err(SpecError::InvalidPolicy(
                "导频频率必须在 20 Hz 到 22000 Hz 之间".to_string(),
            ));
        }
        if !self.pilot_tone_min_rms_dbfs.is_finite()
            || self.pilot_tone_min_rms_dbfs > -3.0
            || self.pilot_tone_min_rms_dbfs < -120.0
        {
            return Err(SpecError::InvalidPolicy(
                "导频最低电平阈值必须在 -120 dBFS 到 -3 dBFS 之间".to_string(),
            ));
        }
        if !self.pilot_tone_min_snr_db.is_finite() || self.pilot_tone_min_snr_db < 6.0 {
            return Err(SpecError::InvalidPolicy(
                "导频最低信噪比必须不低于 6 dB".to_string(),
            ));
        }
        if self.max_dropout_frames_before_cut == 0 {
            return Err(SpecError::InvalidPolicy(
                "切机允许的连续音频丢帧阈值必须大于零".to_string(),
            ));
        }
        if !self.max_clock_drift_ppm.is_finite() || self.max_clock_drift_ppm <= 0.0 {
            return Err(SpecError::InvalidPolicy(
                "字时钟漂移上限必须为正有限数".to_string(),
            ));
        }
        if !self.max_timecode_skew_ms.is_finite() || self.max_timecode_skew_ms <= 0.0 {
            return Err(SpecError::InvalidPolicy(
                "时间码偏差上限必须为正有限数".to_string(),
            ));
        }
        if self.crossfade_duration_ms == 0 || self.crossfade_duration_ms > 2_000 {
            return Err(SpecError::InvalidPolicy(
                "无感交叉淡化时长必须在 1 到 2000 毫秒之间".to_string(),
            ));
        }
        if self.emergency_cut_ms == 0 || self.emergency_cut_ms > self.crossfade_duration_ms {
            return Err(SpecError::InvalidPolicy(
                "紧急切换时长必须大于零且不超过常规交叉淡化时长".to_string(),
            ));
        }
        if self.manual_confirm_ttl_ms < 500 {
            return Err(SpecError::InvalidPolicy(
                "人工确认单有效期不得短于 500 毫秒".to_string(),
            ));
        }
        if self.split_brain_lease_ms < self.heartbeat_timeout_ms {
            return Err(SpecError::InvalidPolicy(
                "裂脑租约时长不得短于心跳超时阈值".to_string(),
            ));
        }
        if self.min_standby_health_score == 0 || self.min_standby_health_score > 1000 {
            return Err(SpecError::InvalidPolicy(
                "备机最低可切健康分必须在 1 到 1000 之间".to_string(),
            ));
        }
        if self.max_audit_retention < 16 || self.max_audit_retention > 4096 {
            return Err(SpecError::InvalidPolicy(
                "审计日志保留容量必须在 16 到 4096 条之间".to_string(),
            ));
        }
        if self.channel_thresholds.is_empty() {
            return Err(SpecError::InvalidPolicy(
                "必须至少配置一个探测通道阈值".to_string(),
            ));
        }
        let mut weight_sum: u32 = 0;
        for threshold in self.channel_thresholds.values() {
            threshold.validate()?;
            weight_sum = weight_sum.saturating_add(threshold.weight_permille);
        }
        if weight_sum == 0 {
            return Err(SpecError::InvalidPolicy(
                "探测通道总权重必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn threshold_for(&self, channel: ProbeChannelKind) -> ChannelProbeThreshold {
        match self.channel_thresholds.get(&channel) {
            Some(t) => t.clone(),
            None => ChannelProbeThreshold::default_for(channel),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RigIdentity {
    pub rig_id: RigId,
    pub label: String,
    pub audio_interface_name: String,
    pub sample_rate_hz: u32,
    pub buffer_size_samples: u32,
    pub channel_count: u16,
    pub network_zone: String,
    pub firmware_version: String,
}

impl RigIdentity {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.label.trim().is_empty() {
            return Err(SpecError::InvalidRigIdentity(
                "机位显示名称不能为空".to_string(),
            ));
        }
        if self.audio_interface_name.trim().is_empty() {
            return Err(SpecError::InvalidRigIdentity(
                "声卡接口名称不能为空".to_string(),
            ));
        }
        if !matches!(
            self.sample_rate_hz,
            44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
        ) {
            return Err(SpecError::InvalidRigIdentity(
                "采样率仅支持标准现场音频规格 44.1kHz 至 192kHz".to_string(),
            ));
        }
        if self.buffer_size_samples < 32
            || self.buffer_size_samples > 4096
            || !self.buffer_size_samples.is_power_of_two()
        {
            return Err(SpecError::InvalidRigIdentity(
                "缓冲区大小必须为 32 到 4096 之间的 2 的幂".to_string(),
            ));
        }
        if self.channel_count == 0 || self.channel_count > 256 {
            return Err(SpecError::InvalidRigIdentity(
                "音频通道数必须在 1 到 256 之间".to_string(),
            ));
        }
        if self.network_zone.trim().is_empty() {
            return Err(SpecError::InvalidRigIdentity(
                "网络隔离区标识不能为空".to_string(),
            ));
        }
        Ok(())
    }

    pub fn verify_pair_compatible(rig_a: &Self, rig_b: &Self) -> Result<(), SpecError> {
        if rig_a.rig_id != RigId::RigA || rig_b.rig_id != RigId::RigB {
            return Err(SpecError::RigConfigMismatch(
                "主备机位标识必须分别为 RIG_A 与 RIG_B".to_string(),
            ));
        }
        if rig_a.sample_rate_hz != rig_b.sample_rate_hz {
            return Err(SpecError::RigConfigMismatch(
                "双机采样率不一致，无法保证无感切换导通".to_string(),
            ));
        }
        if rig_a.buffer_size_samples != rig_b.buffer_size_samples {
            return Err(SpecError::RigConfigMismatch(
                "双机音频缓冲区大小不一致，可能导致切换相位突变".to_string(),
            ));
        }
        if rig_a.channel_count != rig_b.channel_count {
            return Err(SpecError::RigConfigMismatch(
                "双机输出通道数不一致".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProbeSample {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub rig_id: RigId,
    pub channel: ProbeChannelKind,
    pub latency_ms: f64,
    pub jitter_ms: f64,
    pub pilot_rms_dbfs: f64,
    pub pilot_snr_db: f64,
    pub pilot_freq_hz: f64,
    pub clock_drift_ppm: f64,
    pub timecode_skew_ms: f64,
    pub dropout_frames: u32,
    pub packet_loss_permille: u32,
    pub crc_ok: bool,
    pub clock_locked: bool,
}

impl ProbeSample {
    pub fn nominal(
        rig_id: RigId,
        channel: ProbeChannelKind,
        sequence: u64,
        timestamp_ms: u64,
    ) -> Self {
        Self {
            sequence,
            timestamp_ms,
            rig_id,
            channel,
            latency_ms: 1.8,
            jitter_ms: 0.4,
            pilot_rms_dbfs: -24.0,
            pilot_snr_db: 58.0,
            pilot_freq_hz: DEFAULT_PILOT_FREQ_HZ_VAL,
            clock_drift_ppm: 1.5,
            timecode_skew_ms: 0.12,
            dropout_frames: 0,
            packet_loss_permille: 0,
            crc_ok: true,
            clock_locked: true,
        }
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if !self.latency_ms.is_finite() || self.latency_ms < 0.0 || self.latency_ms > 60_000.0 {
            return Err(SpecError::InvalidProbeSample(
                "探测延迟必须为 0 到 60000 毫秒之间的有限值".to_string(),
            ));
        }
        if !self.jitter_ms.is_finite() || self.jitter_ms < 0.0 || self.jitter_ms > 60_000.0 {
            return Err(SpecError::InvalidProbeSample(
                "探测抖动必须为 0 到 60000 毫秒之间的有限值".to_string(),
            ));
        }
        if !self.pilot_rms_dbfs.is_finite() || self.pilot_rms_dbfs > 12.0 {
            return Err(SpecError::InvalidProbeSample(
                "导频 RMS 电平必须为有限数值且不超过 +12 dBFS".to_string(),
            ));
        }
        if !self.pilot_snr_db.is_finite() || self.pilot_snr_db < -60.0 || self.pilot_snr_db > 160.0
        {
            return Err(SpecError::InvalidProbeSample(
                "导频信噪比超出合法物理范围".to_string(),
            ));
        }
        if !self.pilot_freq_hz.is_finite()
            || self.pilot_freq_hz < 0.0
            || self.pilot_freq_hz > 24_000.0
        {
            return Err(SpecError::InvalidProbeSample(
                "导频频率超出合法范围 0 至 24000 Hz".to_string(),
            ));
        }
        if !self.clock_drift_ppm.is_finite() || self.clock_drift_ppm.abs() > 50_000.0 {
            return Err(SpecError::InvalidProbeSample(
                "字时钟漂移超出合法范围".to_string(),
            ));
        }
        if !self.timecode_skew_ms.is_finite() || self.timecode_skew_ms.abs() > 60_000.0 {
            return Err(SpecError::InvalidProbeSample(
                "时间码偏差超出合法范围".to_string(),
            ));
        }
        if self.packet_loss_permille > 1000 {
            return Err(SpecError::InvalidProbeSample(
                "丢包率千分比不能超过 1000".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelHealthState {
    pub channel: ProbeChannelKind,
    pub last_sequence: u64,
    pub last_timestamp_ms: Option<u64>,
    pub consecutive_misses: u32,
    pub consecutive_warnings: u32,
    pub last_verdict: ProbeVerdict,
    pub ewma_latency_ms: f64,
    pub ewma_jitter_ms: f64,
    pub peak_dropout_frames: u32,
    pub last_pilot_rms_dbfs: f64,
    pub last_pilot_snr_db: f64,
    pub last_clock_drift_ppm: f64,
    pub last_timecode_skew_ms: f64,
    pub last_packet_loss_permille: u32,
    pub clock_locked: bool,
    pub total_samples: u64,
    pub total_misses: u64,
    pub total_corrupted: u64,
}

impl ChannelHealthState {
    pub fn initial(channel: ProbeChannelKind) -> Self {
        Self {
            channel,
            last_sequence: 0,
            last_timestamp_ms: None,
            consecutive_misses: 0,
            consecutive_warnings: 0,
            last_verdict: ProbeVerdict::Missing,
            ewma_latency_ms: 0.0,
            ewma_jitter_ms: 0.0,
            peak_dropout_frames: 0,
            last_pilot_rms_dbfs: -120.0,
            last_pilot_snr_db: 0.0,
            last_clock_drift_ppm: 0.0,
            last_timecode_skew_ms: 0.0,
            last_packet_loss_permille: 0,
            clock_locked: false,
            total_samples: 0,
            total_misses: 0,
            total_corrupted: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RigHealthSnapshot {
    pub rig_id: RigId,
    pub role: RigRole,
    pub readiness: StandbyReadiness,
    pub health_score_permille: u32,
    pub overall_verdict: ProbeVerdict,
    pub last_seen_ms: Option<u64>,
    pub lease_expires_ms: u64,
    pub active_epoch: u64,
    pub pilot_continuity_ok: bool,
    pub clock_sync_ok: bool,
    pub timecode_sync_ok: bool,
    pub channels: BTreeMap<ProbeChannelKind, ChannelHealthState>,
    pub active_alerts: BTreeSet<AlertCode>,
    pub consecutive_healthy_ticks: u32,
    pub total_cuts_from: u64,
    pub total_cuts_to: u64,
}

impl RigHealthSnapshot {
    pub fn initial(rig_id: RigId, role: RigRole, epoch: u64, lease_expires_ms: u64) -> Self {
        let mut channels = BTreeMap::new();
        for ch in ProbeChannelKind::all() {
            channels.insert(ch, ChannelHealthState::initial(ch));
        }
        Self {
            rig_id,
            role,
            readiness: if role == RigRole::PrimaryActive {
                StandbyReadiness::ArmedHot
            } else {
                StandbyReadiness::NotSynced
            },
            health_score_permille: 0,
            overall_verdict: ProbeVerdict::Missing,
            last_seen_ms: None,
            lease_expires_ms,
            active_epoch: epoch,
            pilot_continuity_ok: false,
            clock_sync_ok: false,
            timecode_sync_ok: false,
            channels,
            active_alerts: BTreeSet::new(),
            consecutive_healthy_ticks: 0,
            total_cuts_from: 0,
            total_cuts_to: 0,
        }
    }

    pub fn channel_state(&self, channel: ProbeChannelKind) -> Option<&ChannelHealthState> {
        self.channels.get(&channel)
    }

    pub fn has_alert(&self, alert: AlertCode) -> bool {
        self.active_alerts.contains(&alert)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CrossfadeGains {
    pub outgoing_gain: f64,
    pub incoming_gain: f64,
    pub progress_permille: u32,
    pub power_sum: f64,
}

pub fn compute_curve_gains(curve: CrossfadeCurve, raw_t: f64) -> CrossfadeGains {
    let t = if raw_t.is_finite() {
        raw_t.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let (outgoing, incoming) = match curve {
        CrossfadeCurve::EqualPowerSineCosine => {
            let angle = t * std::f64::consts::FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        CrossfadeCurve::LinearRamp => (1.0 - t, t),
        CrossfadeCurve::SCurveSmooth => {
            let s = t * t * (3.0 - 2.0 * t);
            (1.0 - s, s)
        }
        CrossfadeCurve::HardCutZeroCross => {
            if t < 0.5 {
                (1.0, 0.0)
            } else {
                (0.0, 1.0)
            }
        }
    };
    let power_sum = outgoing * outgoing + incoming * incoming;
    let progress_permille = (t * 1000.0).round() as u32;
    CrossfadeGains {
        outgoing_gain: outgoing,
        incoming_gain: incoming,
        progress_permille: progress_permille.min(1000),
        power_sum,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrossfadeEnvelope {
    pub from_rig: RigId,
    pub to_rig: RigId,
    pub curve: CrossfadeCurve,
    pub started_ms: u64,
    pub duration_ms: u64,
    pub start_epoch: u64,
    pub completed: bool,
}

impl CrossfadeEnvelope {
    pub fn evaluate_at(&self, now_ms: u64) -> CrossfadeGains {
        if self.duration_ms == 0 || now_ms >= self.started_ms.saturating_add(self.duration_ms) {
            return compute_curve_gains(self.curve, 1.0);
        }
        if now_ms <= self.started_ms {
            return compute_curve_gains(self.curve, 0.0);
        }
        let elapsed = now_ms.saturating_sub(self.started_ms) as f64;
        let t = elapsed / (self.duration_ms as f64);
        compute_curve_gains(self.curve, t)
    }

    pub fn is_finished_at(&self, now_ms: u64) -> bool {
        self.completed || now_ms >= self.started_ms.saturating_add(self.duration_ms)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchoverCommand {
    pub command_id: u64,
    pub epoch: u64,
    pub from_rig: RigId,
    pub to_rig: RigId,
    pub curve: CrossfadeCurve,
    pub duration_ms: u64,
    pub trigger: FailoverTrigger,
    pub issued_ms: u64,
    pub fencing_token: u64,
    pub requires_operator_ack: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FencingLease {
    pub holder: RigId,
    pub epoch: u64,
    pub fencing_token: u64,
    pub acquired_ms: u64,
    pub expires_ms: u64,
}

impl FencingLease {
    pub fn is_active_at(&self, now_ms: u64) -> bool {
        now_ms < self.expires_ms
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitBrainRecord {
    pub detected_ms: u64,
    pub rig_a_epoch: u64,
    pub rig_b_epoch: u64,
    pub winner: RigId,
    pub fenced_rig: RigId,
    pub resolution_reason_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperatorConfirmation {
    pub confirmation_id: u64,
    pub target_rig: RigId,
    pub trigger: FailoverTrigger,
    pub created_ms: u64,
    pub expires_ms: u64,
    pub acknowledged: bool,
    pub rejected: bool,
    pub reason_zh: String,
}

impl OperatorConfirmation {
    pub fn is_expired_at(&self, now_ms: u64) -> bool {
        now_ms >= self.expires_ms
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditEvent {
    pub event_id: u64,
    pub timestamp_ms: u64,
    pub epoch: u64,
    pub severity: AuditSeverity,
    pub category: AuditCategory,
    pub rig_id: Option<RigId>,
    pub trigger: Option<FailoverTrigger>,
    pub summary_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectorCheckpoint {
    pub checkpoint_id: u64,
    pub timestamp_ms: u64,
    pub epoch: u64,
    pub active_rig: RigId,
    pub phase: DirectorPhase,
    pub fencing_token: u64,
    pub rig_a_score: u32,
    pub rig_b_score: u32,
    pub total_cuts: u64,
}

impl DirectorCheckpoint {
    pub fn encode_kv(&self) -> String {
        let mut map = BTreeMap::new();
        map.insert("active_rig", self.active_rig.as_code().to_string());
        map.insert("checkpoint_id", self.checkpoint_id.to_string());
        map.insert("epoch", self.epoch.to_string());
        map.insert("fencing_token", self.fencing_token.to_string());
        map.insert("phase", self.phase.as_code().to_string());
        map.insert("rig_a_score", self.rig_a_score.to_string());
        map.insert("rig_b_score", self.rig_b_score.to_string());
        map.insert("schema", SCHEMA_VERSION_VAL.to_string());
        map.insert("timestamp_ms", self.timestamp_ms.to_string());
        map.insert("total_cuts", self.total_cuts.to_string());
        let mut out = String::new();
        for (idx, (k, v)) in map.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(k);
            out.push('=');
            out.push_str(v);
        }
        out
    }

    pub fn decode_kv(input: &str) -> Result<Self, SpecError> {
        let mut map = BTreeMap::new();
        for line in input.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some((k, v)) = trimmed.split_once('=') else {
                return Err(SpecError::CodecFormatError(
                    "快照行缺少 '=' 分隔符".to_string(),
                ));
            };
            map.insert(k.trim(), v.trim());
        }
        let schema_str = match map.get("schema") {
            Some(v) => *v,
            None => {
                return Err(SpecError::CodecFormatError(
                    "快照缺少 schema 版本字段".to_string(),
                ));
            }
        };
        let schema_val = schema_str
            .parse::<u32>()
            .map_err(|_| SpecError::CodecFormatError("schema 版本号不是合法整数".to_string()))?;
        if schema_val != SCHEMA_VERSION_VAL {
            return Err(SpecError::CodecFormatError(format!(
                "不支持的快照 schema 版本：{}",
                schema_val
            )));
        }
        let active_rig = match map.get("active_rig").and_then(|s| RigId::parse_code(s)) {
            Some(r) => r,
            None => {
                return Err(SpecError::CodecFormatError(
                    "active_rig 字段缺失或无效".to_string(),
                ));
            }
        };
        let phase = match map.get("phase").and_then(|s| DirectorPhase::parse_code(s)) {
            Some(p) => p,
            None => {
                return Err(SpecError::CodecFormatError(
                    "phase 字段缺失或无效".to_string(),
                ));
            }
        };
        Ok(Self {
            checkpoint_id: parse_u64_field(&map, "checkpoint_id")?,
            timestamp_ms: parse_u64_field(&map, "timestamp_ms")?,
            epoch: parse_u64_field(&map, "epoch")?,
            active_rig,
            phase,
            fencing_token: parse_u64_field(&map, "fencing_token")?,
            rig_a_score: parse_u32_field(&map, "rig_a_score")?,
            rig_b_score: parse_u32_field(&map, "rig_b_score")?,
            total_cuts: parse_u64_field(&map, "total_cuts")?,
        })
    }
}

fn parse_u64_field(map: &BTreeMap<&str, &str>, key: &str) -> Result<u64, SpecError> {
    let raw = match map.get(key) {
        Some(v) => *v,
        None => {
            return Err(SpecError::CodecFormatError(format!(
                "快照缺少必填字段 {}",
                key
            )));
        }
    };
    raw.parse::<u64>()
        .map_err(|_| SpecError::CodecFormatError(format!("字段 {} 不是合法无符号整数", key)))
}

fn parse_u32_field(map: &BTreeMap<&str, &str>, key: &str) -> Result<u32, SpecError> {
    let raw = match map.get(key) {
        Some(v) => *v,
        None => {
            return Err(SpecError::CodecFormatError(format!(
                "快照缺少必填字段 {}",
                key
            )));
        }
    };
    raw.parse::<u32>()
        .map_err(|_| SpecError::CodecFormatError(format!("字段 {} 不是合法 32 位整数", key)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailoverDecision {
    pub timestamp_ms: u64,
    pub kind: FailoverDecisionKind,
    pub active_rig: RigId,
    pub target_rig: Option<RigId>,
    pub trigger: Option<FailoverTrigger>,
    pub command: Option<SwitchoverCommand>,
    pub confirmation: Option<OperatorConfirmation>,
    pub reason_zh: String,
    pub alerts: BTreeSet<AlertCode>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RigPairDiagnostics {
    pub active_rig: RigId,
    pub standby_rig: RigId,
    pub phase: DirectorPhase,
    pub epoch: u64,
    pub fencing_token: u64,
    pub rig_a_score: u32,
    pub rig_b_score: u32,
    pub rig_a_role: RigRole,
    pub rig_b_role: RigRole,
    pub standby_readiness: StandbyReadiness,
    pub failback_remaining_ms: u64,
    pub in_crossfade: bool,
    pub active_alerts: BTreeSet<AlertCode>,
    pub total_probes: u64,
    pub total_cuts: u64,
    pub total_split_brains: u64,
    pub total_rejected_cuts: u64,
    pub uptime_dual_lock_ms: u64,
    pub last_cut_duration_ms: u64,
    pub health_delta_permille: i32,
}

pub struct DualRigFailoverDirector {
    policy: FailoverPolicy,
    rig_a_identity: RigIdentity,
    rig_b_identity: RigIdentity,
    rig_a: RigHealthSnapshot,
    rig_b: RigHealthSnapshot,
    active_rig: RigId,
    preferred_primary: RigId,
    phase: DirectorPhase,
    epoch: u64,
    fencing_token: u64,
    lease: FencingLease,
    active_crossfade: Option<CrossfadeEnvelope>,
    pending_confirmation: Option<OperatorConfirmation>,
    failback_unlock_ms: u64,
    last_tick_ms: u64,
    last_cut_ms: Option<u64>,
    last_cut_duration_ms: u64,
    next_event_id: u64,
    next_command_id: u64,
    next_confirmation_id: u64,
    next_checkpoint_id: u64,
    total_probes: u64,
    total_cuts: u64,
    total_split_brains: u64,
    total_rejected_cuts: u64,
    uptime_dual_lock_ms: u64,
    audit_log: VecDeque<AuditEvent>,
    probe_history_a: VecDeque<ProbeSample>,
    probe_history_b: VecDeque<ProbeSample>,
    split_brain_history: Vec<SplitBrainRecord>,
    checkpoints: Vec<DirectorCheckpoint>,
    command_outbox: Vec<SwitchoverCommand>,
}

impl DualRigFailoverDirector {
    pub fn new(
        policy: FailoverPolicy,
        rig_a_identity: RigIdentity,
        rig_b_identity: RigIdentity,
        start_ms: u64,
    ) -> Result<Self, SpecError> {
        policy.validate()?;
        rig_a_identity.validate()?;
        rig_b_identity.validate()?;
        RigIdentity::verify_pair_compatible(&rig_a_identity, &rig_b_identity)?;

        let lease_expires = start_ms.saturating_add(policy.split_brain_lease_ms);
        let mut director = Self {
            policy,
            rig_a_identity,
            rig_b_identity,
            rig_a: RigHealthSnapshot::initial(
                RigId::RigA,
                RigRole::PrimaryActive,
                1,
                lease_expires,
            ),
            rig_b: RigHealthSnapshot::initial(RigId::RigB, RigRole::StandbyWarming, 1, 0),
            active_rig: RigId::RigA,
            preferred_primary: RigId::RigA,
            phase: DirectorPhase::DegradedMonitoring,
            epoch: 1,
            fencing_token: 1,
            lease: FencingLease {
                holder: RigId::RigA,
                epoch: 1,
                fencing_token: 1,
                acquired_ms: start_ms,
                expires_ms: lease_expires,
            },
            active_crossfade: None,
            pending_confirmation: None,
            failback_unlock_ms: 0,
            last_tick_ms: start_ms,
            last_cut_ms: None,
            last_cut_duration_ms: 0,
            next_event_id: 1,
            next_command_id: 1,
            next_confirmation_id: 1,
            next_checkpoint_id: 1,
            total_probes: 0,
            total_cuts: 0,
            total_split_brains: 0,
            total_rejected_cuts: 0,
            uptime_dual_lock_ms: 0,
            audit_log: VecDeque::new(),
            probe_history_a: VecDeque::new(),
            probe_history_b: VecDeque::new(),
            split_brain_history: Vec::new(),
            checkpoints: Vec::new(),
            command_outbox: Vec::new(),
        };
        director.record_audit(
            start_ms,
            AuditSeverity::Info,
            AuditCategory::StateTransition,
            Some(RigId::RigA),
            None,
            "双机热备导播状态机初始化完成，主机位 A 默认执掌输出".to_string(),
        );
        Ok(director)
    }

    pub fn policy(&self) -> &FailoverPolicy {
        &self.policy
    }

    pub fn rig_identities(&self) -> (&RigIdentity, &RigIdentity) {
        (&self.rig_a_identity, &self.rig_b_identity)
    }

    pub fn active_rig(&self) -> RigId {
        self.active_rig
    }

    pub fn phase(&self) -> DirectorPhase {
        self.phase
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn fencing_token(&self) -> u64 {
        self.fencing_token
    }

    pub fn lease(&self) -> &FencingLease {
        &self.lease
    }

    pub fn rig_state(&self, rig: RigId) -> &RigHealthSnapshot {
        match rig {
            RigId::RigA => &self.rig_a,
            RigId::RigB => &self.rig_b,
        }
    }

    fn rig_state_mut(&mut self, rig: RigId) -> &mut RigHealthSnapshot {
        match rig {
            RigId::RigA => &mut self.rig_a,
            RigId::RigB => &mut self.rig_b,
        }
    }

    pub fn drain_commands(&mut self) -> Vec<SwitchoverCommand> {
        let mut drained = Vec::new();
        std::mem::swap(&mut drained, &mut self.command_outbox);
        drained
    }

    pub fn current_crossfade_gains(&self, now_ms: u64) -> Option<CrossfadeGains> {
        self.active_crossfade
            .as_ref()
            .map(|env| env.evaluate_at(now_ms))
    }

    pub fn audit_events(&self) -> Vec<&AuditEvent> {
        self.audit_log.iter().collect()
    }

    pub fn split_brain_records(&self) -> &[SplitBrainRecord] {
        &self.split_brain_history
    }

    pub fn checkpoints(&self) -> &[DirectorCheckpoint] {
        &self.checkpoints
    }

    pub fn probe_history(&self, rig: RigId) -> Vec<&ProbeSample> {
        match rig {
            RigId::RigA => self.probe_history_a.iter().collect(),
            RigId::RigB => self.probe_history_b.iter().collect(),
        }
    }

    pub fn update_policy(&mut self, policy: FailoverPolicy, now_ms: u64) -> Result<(), SpecError> {
        policy.validate()?;
        self.policy = policy;
        while self.audit_log.len() > self.policy.max_audit_retention {
            self.audit_log.pop_front();
        }
        self.record_audit(
            now_ms,
            AuditSeverity::Info,
            AuditCategory::ConfigChange,
            None,
            None,
            format!("已更新导播切换策略为：{}", self.policy.mode.label_zh()),
        );
        Ok(())
    }

    pub fn ingest_probe(&mut self, sample: ProbeSample) -> Result<FailoverDecision, SpecError> {
        sample.validate()?;
        if sample.timestamp_ms < self.last_tick_ms.saturating_sub(5_000) {
            return Err(SpecError::InvalidTimestamp(
                "探测样本时间戳显著回退，拒绝入队".to_string(),
            ));
        }

        let rig_id = sample.rig_id;
        let now_ms = sample.timestamp_ms.max(self.last_tick_ms);
        let threshold = self.policy.threshold_for(sample.channel);
        let (verdict, alert_set, immediate_trigger) =
            self.evaluate_probe_sample(&sample, &threshold);

        self.total_probes = self.total_probes.saturating_add(1);
        match rig_id {
            RigId::RigA => {
                self.probe_history_a.push_back(sample.clone());
                while self.probe_history_a.len() > MAX_PROBE_HISTORY_VAL {
                    self.probe_history_a.pop_front();
                }
            }
            RigId::RigB => {
                self.probe_history_b.push_back(sample.clone());
                while self.probe_history_b.len() > MAX_PROBE_HISTORY_VAL {
                    self.probe_history_b.pop_front();
                }
            }
        }

        let policy_lease_ms = self.policy.split_brain_lease_ms;
        let is_active = rig_id == self.active_rig;
        let rig = self.rig_state_mut(rig_id);
        rig.last_seen_ms = Some(now_ms);
        if is_active && rig.role != RigRole::IsolatedFenced {
            rig.lease_expires_ms = now_ms.saturating_add(policy_lease_ms);
        }

        if let Some(ch_state) = rig.channels.get_mut(&sample.channel) {
            ch_state.last_sequence = sample.sequence;
            ch_state.last_timestamp_ms = Some(sample.timestamp_ms);
            ch_state.total_samples = ch_state.total_samples.saturating_add(1);
            ch_state.last_verdict = verdict;
            ch_state.last_pilot_rms_dbfs = sample.pilot_rms_dbfs;
            ch_state.last_pilot_snr_db = sample.pilot_snr_db;
            ch_state.last_clock_drift_ppm = sample.clock_drift_ppm;
            ch_state.last_timecode_skew_ms = sample.timecode_skew_ms;
            ch_state.last_packet_loss_permille = sample.packet_loss_permille;
            ch_state.clock_locked = sample.clock_locked;
            if sample.dropout_frames > ch_state.peak_dropout_frames {
                ch_state.peak_dropout_frames = sample.dropout_frames;
            }
            if ch_state.total_samples == 1 {
                ch_state.ewma_latency_ms = sample.latency_ms;
                ch_state.ewma_jitter_ms = sample.jitter_ms;
            } else {
                ch_state.ewma_latency_ms = EWMA_ALPHA_VAL * sample.latency_ms
                    + (1.0 - EWMA_ALPHA_VAL) * ch_state.ewma_latency_ms;
                ch_state.ewma_jitter_ms = EWMA_ALPHA_VAL * sample.jitter_ms
                    + (1.0 - EWMA_ALPHA_VAL) * ch_state.ewma_jitter_ms;
            }
            match verdict {
                ProbeVerdict::Healthy => {
                    ch_state.consecutive_misses = 0;
                    ch_state.consecutive_warnings = 0;
                }
                ProbeVerdict::Warning => {
                    ch_state.consecutive_misses = 0;
                    ch_state.consecutive_warnings = ch_state.consecutive_warnings.saturating_add(1);
                }
                ProbeVerdict::Corrupted => {
                    ch_state.total_corrupted = ch_state.total_corrupted.saturating_add(1);
                    ch_state.consecutive_misses = ch_state.consecutive_misses.saturating_add(1);
                }
                ProbeVerdict::Critical | ProbeVerdict::Missing => {
                    ch_state.consecutive_misses = ch_state.consecutive_misses.saturating_add(1);
                }
            }
        }

        if verdict == ProbeVerdict::Corrupted {
            self.record_audit(
                now_ms,
                AuditSeverity::Warning,
                AuditCategory::ProbeIngest,
                Some(rig_id),
                None,
                format!("{} 收到 CRC 校验损坏帧", sample.channel.label_zh()),
            );
        }

        if is_active && rig_id == self.lease.holder {
            self.lease.expires_ms = now_ms.saturating_add(self.policy.split_brain_lease_ms);
        }

        self.recompute_rig_health(rig_id, &alert_set);
        self.last_tick_ms = now_ms;

        if is_active {
            if let Some(trigger) = immediate_trigger {
                return self.handle_primary_fault(trigger, now_ms);
            }
        }

        self.refresh_phase(now_ms);
        Ok(self.build_hold_decision(
            now_ms,
            if verdict == ProbeVerdict::Healthy {
                format!(
                    "{} {} 探测健康，保持当前输出",
                    rig_id.label_zh(),
                    sample.channel.label_zh()
                )
            } else {
                format!(
                    "{} {} 探测状态：{}",
                    rig_id.label_zh(),
                    sample.channel.label_zh(),
                    verdict.label_zh()
                )
            },
        ))
    }

    pub fn tick(&mut self, now_ms: u64) -> Result<FailoverDecision, SpecError> {
        if now_ms < self.last_tick_ms {
            return Err(SpecError::InvalidTimestamp(
                "导播时钟 tick 不能回退到上一时刻之前".to_string(),
            ));
        }
        let delta_ms = now_ms.saturating_sub(self.last_tick_ms);
        if self.phase == DirectorPhase::SteadyDualLock {
            self.uptime_dual_lock_ms = self.uptime_dual_lock_ms.saturating_add(delta_ms);
        }
        self.last_tick_ms = now_ms;

        if let Some(env) = &mut self.active_crossfade {
            if env.is_finished_at(now_ms) {
                let to_rig = env.to_rig;
                let duration_ms = env.duration_ms;
                env.completed = true;
                self.active_crossfade = None;
                self.last_cut_duration_ms = duration_ms;
                self.record_audit(
                    now_ms,
                    AuditSeverity::Info,
                    AuditCategory::CrossfadeProgress,
                    Some(to_rig),
                    None,
                    format!("无感交叉淡化完成，{} 已稳定接管主输出", to_rig.label_zh()),
                );
                if self.phase == DirectorPhase::Crossfading {
                    self.phase = DirectorPhase::PostCutVerify;
                }
            }
        }

        if let Some(conf) = &self.pending_confirmation {
            if !conf.acknowledged && !conf.rejected && conf.is_expired_at(now_ms) {
                let expired_id = conf.confirmation_id;
                self.pending_confirmation = None;
                self.record_audit(
                    now_ms,
                    AuditSeverity::Warning,
                    AuditCategory::OperatorAction,
                    Some(self.active_rig),
                    None,
                    format!("人工切机确认单 {} 已超时自动撤销", expired_id),
                );
            }
        }

        self.check_channel_timeouts(RigId::RigA, now_ms);
        self.check_channel_timeouts(RigId::RigB, now_ms);

        let active_missing = self.detect_rig_timeout(self.active_rig, now_ms);
        if let Some(trigger) = active_missing {
            return self.handle_primary_fault(trigger, now_ms);
        }

        if self.policy.allow_auto_failback
            && self.active_rig != self.preferred_primary
            && now_ms >= self.failback_unlock_ms
            && self.active_crossfade.is_none()
            && self.phase != DirectorPhase::SplitBrainHold
            && self.phase != DirectorPhase::ConfirmPending
        {
            let preferred = self.preferred_primary;
            let pref_state = self.rig_state(preferred);
            if pref_state.role != RigRole::IsolatedFenced
                && pref_state.role != RigRole::MaintenanceOffline
                && pref_state.health_score_permille >= self.policy.min_standby_health_score
                && pref_state.readiness.can_accept_cut()
            {
                return Ok(self.execute_cutover(
                    preferred,
                    FailoverTrigger::AutoFailbackCooldown,
                    false,
                    now_ms,
                    "回切冷却期满且首选主机健康达标，执行平滑回切".to_string(),
                ));
            }
        }

        self.refresh_phase(now_ms);
        Ok(self.build_hold_decision(now_ms, "周期巡检完成，维持当前导播状态".to_string()))
    }

    pub fn request_manual_cut(
        &mut self,
        target: RigId,
        now_ms: u64,
        reason: &str,
    ) -> Result<FailoverDecision, SpecError> {
        if now_ms < self.last_tick_ms {
            return Err(SpecError::InvalidTimestamp(
                "人工切机时间戳不能早于当前导播时钟".to_string(),
            ));
        }
        self.last_tick_ms = now_ms;
        if target == self.active_rig {
            return Ok(self.build_hold_decision(
                now_ms,
                format!("目标 {} 已是当前主输出，无需切机", target.label_zh()),
            ));
        }
        let (target_role, target_readiness) = {
            let s = self.rig_state(target);
            (s.role, s.readiness)
        };
        if target_role == RigRole::IsolatedFenced || target_role == RigRole::MaintenanceOffline {
            self.total_rejected_cuts = self.total_rejected_cuts.saturating_add(1);
            return Err(SpecError::StandbyUnavailable(format!(
                "{} 当前处于{}状态，禁止切入",
                target.label_zh(),
                target_role.label_zh()
            )));
        }
        if !target_readiness.can_accept_cut() {
            self.total_rejected_cuts = self.total_rejected_cuts.saturating_add(1);
            return Err(SpecError::StandbyUnavailable(format!(
                "{} 当前就绪状态为{}，尚未达到切换条件",
                target.label_zh(),
                target_readiness.label_zh()
            )));
        }
        let text = if reason.trim().is_empty() {
            format!("导播人工指令切换至 {}", target.label_zh())
        } else {
            format!("导播人工切换至 {}：{}", target.label_zh(), reason.trim())
        };
        Ok(self.execute_cutover(
            target,
            FailoverTrigger::ManualOperatorCut,
            false,
            now_ms,
            text,
        ))
    }

    pub fn confirm_pending_cut(
        &mut self,
        confirmation_id: u64,
        now_ms: u64,
    ) -> Result<FailoverDecision, SpecError> {
        let Some(conf) = self.pending_confirmation.clone() else {
            return Err(SpecError::ConfirmationNotFound(confirmation_id));
        };
        if conf.confirmation_id != confirmation_id {
            return Err(SpecError::ConfirmationNotFound(confirmation_id));
        }
        if conf.is_expired_at(now_ms) {
            self.pending_confirmation = None;
            return Err(SpecError::ConfirmationExpired(confirmation_id));
        }
        let mut updated = conf.clone();
        updated.acknowledged = true;
        self.pending_confirmation = None;
        self.last_tick_ms = now_ms.max(self.last_tick_ms);
        let decision = self.execute_cutover(
            updated.target_rig,
            updated.trigger,
            updated.trigger.is_emergency(),
            self.last_tick_ms,
            format!(
                "导播已确认编号 {} 切换单，正在切至 {}",
                confirmation_id,
                updated.target_rig.label_zh()
            ),
        );
        Ok(decision)
    }

    pub fn reject_pending_cut(
        &mut self,
        confirmation_id: u64,
        now_ms: u64,
        reason: &str,
    ) -> Result<FailoverDecision, SpecError> {
        let Some(conf) = self.pending_confirmation.clone() else {
            return Err(SpecError::ConfirmationNotFound(confirmation_id));
        };
        if conf.confirmation_id != confirmation_id {
            return Err(SpecError::ConfirmationNotFound(confirmation_id));
        }
        self.pending_confirmation = None;
        self.last_tick_ms = now_ms.max(self.last_tick_ms);
        self.total_rejected_cuts = self.total_rejected_cuts.saturating_add(1);
        let note = if reason.trim().is_empty() {
            format!("导播驳回确认单 {}，保持当前主输出", confirmation_id)
        } else {
            format!("导播驳回确认单 {}：{}", confirmation_id, reason.trim())
        };
        self.record_audit(
            self.last_tick_ms,
            AuditSeverity::Warning,
            AuditCategory::OperatorAction,
            Some(self.active_rig),
            Some(conf.trigger),
            note.clone(),
        );
        self.refresh_phase(self.last_tick_ms);
        Ok(self.build_hold_decision(self.last_tick_ms, note))
    }

    pub fn renew_lease_claim(
        &mut self,
        claimant: RigId,
        claimed_epoch: u64,
        now_ms: u64,
    ) -> Result<FailoverDecision, SpecError> {
        self.last_tick_ms = now_ms.max(self.last_tick_ms);
        if claimant == self.active_rig && claimed_epoch == self.epoch {
            self.lease.expires_ms = self
                .last_tick_ms
                .saturating_add(self.policy.split_brain_lease_ms);
            return Ok(self.build_hold_decision(
                self.last_tick_ms,
                format!("{} 租约续期成功", claimant.label_zh()),
            ));
        }

        if claimant != self.active_rig && self.lease.is_active_at(self.last_tick_ms) {
            self.total_split_brains = self.total_split_brains.saturating_add(1);
            let winner = if claimed_epoch > self.epoch {
                claimant
            } else {
                self.active_rig
            };
            let fenced_rig = winner.other();
            let reason_zh = format!(
                "检测到双主裂脑（{} 声称 epoch={}，当前主 {} epoch={}），裁定 {} 胜出并隔离 {}",
                claimant.label_zh(),
                claimed_epoch,
                self.active_rig.label_zh(),
                self.epoch,
                winner.label_zh(),
                fenced_rig.label_zh()
            );
            let record = SplitBrainRecord {
                detected_ms: self.last_tick_ms,
                rig_a_epoch: if claimant == RigId::RigA {
                    claimed_epoch
                } else {
                    self.epoch
                },
                rig_b_epoch: if claimant == RigId::RigB {
                    claimed_epoch
                } else {
                    self.epoch
                },
                winner,
                fenced_rig,
                resolution_reason_zh: reason_zh.clone(),
            };
            self.split_brain_history.push(record);
            if self.split_brain_history.len() > MAX_SPLIT_BRAIN_RECORDS_VAL {
                self.split_brain_history.remove(0);
            }
            self.apply_fence(fenced_rig, self.last_tick_ms, reason_zh.clone());
            if winner != self.active_rig {
                let mut decision = self.execute_cutover(
                    winner,
                    FailoverTrigger::SplitBrainArbitration,
                    true,
                    self.last_tick_ms,
                    reason_zh,
                );
                decision.kind = FailoverDecisionKind::FenceStalePrimary;
                self.phase = DirectorPhase::SplitBrainHold;
                return Ok(decision);
            }
            self.phase = DirectorPhase::SplitBrainHold;
            let mut alerts = self.collect_all_alerts();
            alerts.insert(AlertCode::SplitBrainDetected);
            return Ok(FailoverDecision {
                timestamp_ms: self.last_tick_ms,
                kind: FailoverDecisionKind::FenceStalePrimary,
                active_rig: self.active_rig,
                target_rig: Some(fenced_rig),
                trigger: Some(FailoverTrigger::SplitBrainArbitration),
                command: None,
                confirmation: None,
                reason_zh,
                alerts,
            });
        }

        Err(SpecError::SplitBrainState(
            "过期租约声明无法直接夺权".to_string(),
        ))
    }

    pub fn force_fence_rig(
        &mut self,
        rig: RigId,
        now_ms: u64,
        reason: &str,
    ) -> Result<FailoverDecision, SpecError> {
        self.last_tick_ms = now_ms.max(self.last_tick_ms);
        let note = if reason.trim().is_empty() {
            format!("人工强制隔离 {}", rig.label_zh())
        } else {
            format!("人工强制隔离 {}：{}", rig.label_zh(), reason.trim())
        };
        self.apply_fence(rig, self.last_tick_ms, note.clone());
        if rig == self.active_rig {
            let standby = rig.other();
            let standby_state = self.rig_state(standby);
            if standby_state.role != RigRole::IsolatedFenced
                && standby_state.role != RigRole::MaintenanceOffline
            {
                return Ok(self.execute_cutover(
                    standby,
                    FailoverTrigger::PrimaryFenced,
                    true,
                    self.last_tick_ms,
                    note,
                ));
            }
            self.phase = DirectorPhase::SingleRigEmergency;
            let mut alerts = self.collect_all_alerts();
            alerts.insert(AlertCode::SingleRigOnly);
            return Ok(FailoverDecision {
                timestamp_ms: self.last_tick_ms,
                kind: FailoverDecisionKind::RejectStandbyUnready,
                active_rig: self.active_rig,
                target_rig: Some(standby),
                trigger: Some(FailoverTrigger::PrimaryFenced),
                command: None,
                confirmation: None,
                reason_zh: "主机被隔离且备机不可用，进入单机应急保护".to_string(),
                alerts,
            });
        }
        self.refresh_phase(self.last_tick_ms);
        Ok(self.build_hold_decision(self.last_tick_ms, note))
    }

    pub fn release_fenced_rig(&mut self, rig: RigId, now_ms: u64) -> Result<(), SpecError> {
        self.last_tick_ms = now_ms.max(self.last_tick_ms);
        let state = self.rig_state_mut(rig);
        if state.role != RigRole::IsolatedFenced {
            return Ok(());
        }
        state.role = RigRole::StandbyWarming;
        state.readiness = StandbyReadiness::Syncing;
        state.consecutive_healthy_ticks = 0;
        state.active_alerts.remove(&AlertCode::RigFenced);
        self.record_audit(
            self.last_tick_ms,
            AuditSeverity::Info,
            AuditCategory::SplitBrainFence,
            Some(rig),
            None,
            format!("已解除 {} 隔离围栏，转入热备预热同步", rig.label_zh()),
        );
        self.refresh_phase(self.last_tick_ms);
        Ok(())
    }

    pub fn set_maintenance_mode(
        &mut self,
        rig: RigId,
        enabled: bool,
        now_ms: u64,
    ) -> Result<FailoverDecision, SpecError> {
        self.last_tick_ms = now_ms.max(self.last_tick_ms);
        if enabled && rig == self.active_rig {
            let standby = rig.other();
            let standby_state = self.rig_state(standby);
            if !standby_state.readiness.can_accept_cut()
                || standby_state.role == RigRole::MaintenanceOffline
                || standby_state.role == RigRole::IsolatedFenced
            {
                return Err(SpecError::MaintenanceRejected(
                    "热备机未就绪，禁止将当前主输出机位置为维护离线".to_string(),
                ));
            }
            let decision = self.execute_cutover(
                standby,
                FailoverTrigger::ManualOperatorCut,
                false,
                self.last_tick_ms,
                format!(
                    "因 {} 进入维护模式，已平滑切至 {}",
                    rig.label_zh(),
                    standby.label_zh()
                ),
            );
            let old = self.rig_state_mut(rig);
            old.role = RigRole::MaintenanceOffline;
            old.readiness = StandbyReadiness::NotSynced;
            return Ok(decision);
        }

        let state = self.rig_state_mut(rig);
        if enabled {
            state.role = RigRole::MaintenanceOffline;
            state.readiness = StandbyReadiness::NotSynced;
            self.record_audit(
                self.last_tick_ms,
                AuditSeverity::Info,
                AuditCategory::OperatorAction,
                Some(rig),
                None,
                format!("{} 已进入维护离线模式", rig.label_zh()),
            );
        } else {
            state.role = RigRole::StandbyWarming;
            state.readiness = StandbyReadiness::Syncing;
            state.consecutive_healthy_ticks = 0;
            self.record_audit(
                self.last_tick_ms,
                AuditSeverity::Info,
                AuditCategory::OperatorAction,
                Some(rig),
                None,
                format!("{} 已退出维护模式，开始预热同步", rig.label_zh()),
            );
        }
        self.refresh_phase(self.last_tick_ms);
        Ok(self.build_hold_decision(
            self.last_tick_ms,
            format!("{} 维护状态已更新", rig.label_zh()),
        ))
    }

    pub fn diagnostics(&self, now_ms: u64) -> RigPairDiagnostics {
        let standby = self.active_rig.other();
        let failback_remaining_ms = if now_ms >= self.failback_unlock_ms {
            0
        } else {
            self.failback_unlock_ms.saturating_sub(now_ms)
        };
        let health_delta_permille =
            (self.rig_a.health_score_permille as i32) - (self.rig_b.health_score_permille as i32);
        RigPairDiagnostics {
            active_rig: self.active_rig,
            standby_rig: standby,
            phase: self.phase,
            epoch: self.epoch,
            fencing_token: self.fencing_token,
            rig_a_score: self.rig_a.health_score_permille,
            rig_b_score: self.rig_b.health_score_permille,
            rig_a_role: self.rig_a.role,
            rig_b_role: self.rig_b.role,
            standby_readiness: self.rig_state(standby).readiness,
            failback_remaining_ms,
            in_crossfade: self.active_crossfade.is_some(),
            active_alerts: self.collect_all_alerts(),
            total_probes: self.total_probes,
            total_cuts: self.total_cuts,
            total_split_brains: self.total_split_brains,
            total_rejected_cuts: self.total_rejected_cuts,
            uptime_dual_lock_ms: self.uptime_dual_lock_ms,
            last_cut_duration_ms: self.last_cut_duration_ms,
            health_delta_permille,
        }
    }

    pub fn capture_checkpoint(&mut self, now_ms: u64) -> DirectorCheckpoint {
        let cp = DirectorCheckpoint {
            checkpoint_id: self.next_checkpoint_id,
            timestamp_ms: now_ms.max(self.last_tick_ms),
            epoch: self.epoch,
            active_rig: self.active_rig,
            phase: self.phase,
            fencing_token: self.fencing_token,
            rig_a_score: self.rig_a.health_score_permille,
            rig_b_score: self.rig_b.health_score_permille,
            total_cuts: self.total_cuts,
        };
        self.next_checkpoint_id = self.next_checkpoint_id.saturating_add(1);
        self.checkpoints.push(cp.clone());
        if self.checkpoints.len() > MAX_TIMELINE_CHECKPOINTS_VAL {
            self.checkpoints.remove(0);
        }
        self.record_audit(
            cp.timestamp_ms,
            AuditSeverity::Info,
            AuditCategory::ReplayCheckpoint,
            Some(cp.active_rig),
            None,
            format!(
                "已保存导播检查点 #{}（epoch={}）",
                cp.checkpoint_id, cp.epoch
            ),
        );
        cp
    }

    pub fn format_status_zh(&self, now_ms: u64) -> String {
        let diag = self.diagnostics(now_ms);
        format!(
            "主控={} | 阶段={} | epoch={} | 围栏令牌={} | A分={}({}) | B分={}({}) | 备机={} | 切机={}次",
            diag.active_rig.label_zh(),
            diag.phase.label_zh(),
            diag.epoch,
            diag.fencing_token,
            diag.rig_a_score,
            diag.rig_a_role.label_zh(),
            diag.rig_b_score,
            diag.rig_b_role.label_zh(),
            diag.standby_readiness.label_zh(),
            diag.total_cuts
        )
    }

    pub fn format_audit_report_zh(&self, max_items: usize) -> String {
        let cap = if max_items == 0 {
            self.audit_log.len()
        } else {
            max_items.min(self.audit_log.len())
        };
        let skip = self.audit_log.len().saturating_sub(cap);
        let mut out = String::new();
        for ev in self.audit_log.iter().skip(skip) {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&format!(
                "[#{} @{}ms][{}][{}] {}",
                ev.event_id,
                ev.timestamp_ms,
                ev.severity.label_zh(),
                ev.category.label_zh(),
                ev.summary_zh
            ));
        }
        out
    }

    pub fn verify_invariants(&self) -> Result<(), SpecError> {
        let active_role = self.rig_state(self.active_rig).role;
        if active_role == RigRole::MaintenanceOffline {
            return Err(SpecError::InvariantViolation(
                "当前主输出机位不能处于维护离线状态".to_string(),
            ));
        }
        if self.epoch == 0 || self.fencing_token == 0 {
            return Err(SpecError::InvariantViolation(
                "epoch 与 fencing_token 必须始终大于零".to_string(),
            ));
        }
        if self.rig_a.health_score_permille > 1000 || self.rig_b.health_score_permille > 1000 {
            return Err(SpecError::InvariantViolation(
                "机位健康分不能超过 1000 千分比".to_string(),
            ));
        }
        if let Some(env) = &self.active_crossfade {
            if env.from_rig == env.to_rig {
                return Err(SpecError::InvariantViolation(
                    "交叉淡化源机位与目标机位不能相同".to_string(),
                ));
            }
        }
        if self.audit_log.len() > self.policy.max_audit_retention {
            return Err(SpecError::InvariantViolation(
                "审计日志数量超出策略保留上限".to_string(),
            ));
        }
        Ok(())
    }

    fn evaluate_probe_sample(
        &self,
        sample: &ProbeSample,
        threshold: &ChannelProbeThreshold,
    ) -> (ProbeVerdict, BTreeSet<AlertCode>, Option<FailoverTrigger>) {
        let mut alerts = BTreeSet::new();
        if !sample.crc_ok {
            alerts.insert(AlertCode::CrcCorrupted);
            return (
                ProbeVerdict::Corrupted,
                alerts,
                if sample.channel == ProbeChannelKind::AudioPilotTone {
                    Some(FailoverTrigger::PilotToneLoss)
                } else {
                    None
                },
            );
        }

        let mut worst = ProbeVerdict::Healthy;
        let mut trigger = None;

        if sample.dropout_frames >= self.policy.max_dropout_frames_before_cut {
            alerts.insert(AlertCode::AudioDropoutSpike);
            worst = max_verdict(worst, ProbeVerdict::Critical);
            trigger = Some(FailoverTrigger::AudioDropoutBurst);
        } else if sample.dropout_frames > 0 {
            alerts.insert(AlertCode::AudioDropoutSpike);
            worst = max_verdict(worst, ProbeVerdict::Warning);
        }

        if sample.packet_loss_permille >= 150 {
            alerts.insert(AlertCode::PacketLossHigh);
            worst = max_verdict(worst, ProbeVerdict::Critical);
            if trigger.is_none() {
                trigger = Some(FailoverTrigger::HeartbeatTimeout);
            }
        } else if sample.packet_loss_permille >= 30 {
            alerts.insert(AlertCode::PacketLossHigh);
            worst = max_verdict(worst, ProbeVerdict::Warning);
        }

        if sample.jitter_ms > threshold.max_jitter_ms * 1.5 {
            alerts.insert(AlertCode::JitterHigh);
            worst = max_verdict(worst, ProbeVerdict::Critical);
            if trigger.is_none() {
                trigger = Some(FailoverTrigger::PacketJitterExceeded);
            }
        } else if sample.jitter_ms > threshold.max_jitter_ms {
            alerts.insert(AlertCode::JitterHigh);
            worst = max_verdict(worst, ProbeVerdict::Warning);
        }

        match sample.channel {
            ProbeChannelKind::AudioPilotTone => {
                let freq_delta = (sample.pilot_freq_hz - self.policy.pilot_tone_freq_hz).abs();
                if freq_delta > PILOT_FREQ_TOLERANCE_HZ_VAL {
                    alerts.insert(AlertCode::PilotFreqDrift);
                    worst = max_verdict(worst, ProbeVerdict::Critical);
                    trigger = Some(FailoverTrigger::PilotToneLoss);
                }
                if sample.pilot_rms_dbfs < self.policy.pilot_tone_min_rms_dbfs
                    || sample.pilot_snr_db < self.policy.pilot_tone_min_snr_db
                {
                    alerts.insert(AlertCode::PilotToneDrop);
                    worst = max_verdict(worst, ProbeVerdict::Critical);
                    trigger = Some(FailoverTrigger::PilotToneLoss);
                }
            }
            ProbeChannelKind::WordClockSync => {
                if !sample.clock_locked {
                    alerts.insert(AlertCode::ClockUnlocked);
                    worst = max_verdict(worst, ProbeVerdict::Critical);
                    if trigger.is_none() {
                        trigger = Some(FailoverTrigger::ClockDriftExceeded);
                    }
                } else if sample.clock_drift_ppm.abs() > self.policy.max_clock_drift_ppm {
                    alerts.insert(AlertCode::ClockDriftWarning);
                    worst = max_verdict(worst, ProbeVerdict::Critical);
                    if trigger.is_none() {
                        trigger = Some(FailoverTrigger::ClockDriftExceeded);
                    }
                } else if sample.clock_drift_ppm.abs() > self.policy.max_clock_drift_ppm * 0.75 {
                    alerts.insert(AlertCode::ClockDriftWarning);
                    worst = max_verdict(worst, ProbeVerdict::Warning);
                }
            }
            ProbeChannelKind::TimecodeLock => {
                if sample.timecode_skew_ms.abs() > self.policy.max_timecode_skew_ms {
                    alerts.insert(AlertCode::TimecodeSkewHigh);
                    worst = max_verdict(worst, ProbeVerdict::Critical);
                    if trigger.is_none() {
                        trigger = Some(FailoverTrigger::TimecodeDesync);
                    }
                } else if sample.timecode_skew_ms.abs() > self.policy.max_timecode_skew_ms * 0.75 {
                    alerts.insert(AlertCode::TimecodeSkewHigh);
                    worst = max_verdict(worst, ProbeVerdict::Warning);
                }
            }
            ProbeChannelKind::NetworkHeartbeat
            | ProbeChannelKind::DanteStreamHealth
            | ProbeChannelKind::MidiBridgeAlive => {
                if sample.latency_ms > threshold.max_latency_ms * 2.0 {
                    alerts.insert(AlertCode::HeartbeatMissing);
                    worst = max_verdict(worst, ProbeVerdict::Critical);
                } else if sample.latency_ms > threshold.max_latency_ms {
                    alerts.insert(AlertCode::HeartbeatMissing);
                    worst = max_verdict(worst, ProbeVerdict::Warning);
                }
            }
        }

        (worst, alerts, trigger)
    }

    fn check_channel_timeouts(&mut self, rig_id: RigId, now_ms: u64) {
        let timeout_ms = self.policy.heartbeat_timeout_ms;
        let rig = self.rig_state_mut(rig_id);
        let mut timed_out = false;
        for ch_state in rig.channels.values_mut() {
            if let Some(last_ts) = ch_state.last_timestamp_ms {
                if now_ms.saturating_sub(last_ts) >= timeout_ms {
                    ch_state.last_verdict = ProbeVerdict::Missing;
                    ch_state.consecutive_misses = ch_state.consecutive_misses.saturating_add(1);
                    ch_state.total_misses = ch_state.total_misses.saturating_add(1);
                    timed_out = true;
                }
            }
        }
        if timed_out {
            let mut alerts = BTreeSet::new();
            alerts.insert(AlertCode::HeartbeatMissing);
            self.recompute_rig_health(rig_id, &alerts);
        }
    }

    fn detect_rig_timeout(&self, rig_id: RigId, now_ms: u64) -> Option<FailoverTrigger> {
        let rig = self.rig_state(rig_id);
        if let Some(last_seen) = rig.last_seen_ms {
            if now_ms.saturating_sub(last_seen) >= self.policy.heartbeat_timeout_ms {
                return Some(FailoverTrigger::HeartbeatTimeout);
            }
        }
        if let Some(pilot) = rig.channels.get(&ProbeChannelKind::AudioPilotTone) {
            if let Some(last_ts) = pilot.last_timestamp_ms {
                if now_ms.saturating_sub(last_ts) >= self.policy.heartbeat_timeout_ms
                    && pilot.last_verdict == ProbeVerdict::Missing
                {
                    return Some(FailoverTrigger::PilotToneLoss);
                }
            }
        }
        None
    }

    fn recompute_rig_health(&mut self, rig_id: RigId, extra_alerts: &BTreeSet<AlertCode>) {
        let policy = &self.policy;
        let min_score = policy.min_standby_health_score;
        let require_pilot = policy.require_pilot_tone_for_arm;
        let require_clock = policy.require_word_clock_lock;

        let mut total_weight: u64 = 0;
        let mut weighted_score: u64 = 0;
        let mut worst = ProbeVerdict::Healthy;
        let mut pilot_ok = true;
        let mut clock_ok = true;
        let mut timecode_ok = true;
        let mut alerts = extra_alerts.clone();

        {
            let rig = self.rig_state(rig_id);
            for (ch, ch_state) in &rig.channels {
                let threshold = policy.threshold_for(*ch);
                let w = threshold.weight_permille as u64;
                total_weight = total_weight.saturating_add(w);
                weighted_score = weighted_score.saturating_add(
                    w.saturating_mul(ch_state.last_verdict.score_factor_permille() as u64),
                );
                worst = max_verdict(worst, ch_state.last_verdict);
                match ch {
                    ProbeChannelKind::AudioPilotTone => {
                        pilot_ok = ch_state.last_verdict == ProbeVerdict::Healthy
                            || ch_state.last_verdict == ProbeVerdict::Warning;
                    }
                    ProbeChannelKind::WordClockSync => {
                        clock_ok = ch_state.clock_locked
                            && ch_state.last_verdict != ProbeVerdict::Critical
                            && ch_state.last_verdict != ProbeVerdict::Missing;
                    }
                    ProbeChannelKind::TimecodeLock => {
                        timecode_ok = ch_state.last_verdict != ProbeVerdict::Critical
                            && ch_state.last_verdict != ProbeVerdict::Missing;
                    }
                    _ => {}
                }
            }
        }

        let score = if total_weight == 0 {
            0
        } else {
            (weighted_score / total_weight).min(1000) as u32
        };

        let is_active = rig_id == self.active_rig;
        let rig = self.rig_state_mut(rig_id);
        rig.health_score_permille = score;
        rig.overall_verdict = worst;
        rig.pilot_continuity_ok = pilot_ok;
        rig.clock_sync_ok = clock_ok;
        rig.timecode_sync_ok = timecode_ok;

        if rig.role == RigRole::IsolatedFenced {
            alerts.insert(AlertCode::RigFenced);
            rig.readiness = StandbyReadiness::Fenced;
            rig.active_alerts = alerts;
            return;
        }
        if rig.role == RigRole::MaintenanceOffline {
            rig.readiness = StandbyReadiness::NotSynced;
            rig.active_alerts = alerts;
            return;
        }

        if worst == ProbeVerdict::Healthy {
            rig.consecutive_healthy_ticks = rig.consecutive_healthy_ticks.saturating_add(1);
        } else {
            rig.consecutive_healthy_ticks = 0;
        }

        let arm_ok =
            score >= min_score && (!require_pilot || pilot_ok) && (!require_clock || clock_ok);

        if arm_ok {
            rig.readiness = if rig.consecutive_healthy_ticks >= HEALTHY_PROMOTE_STREAK_VAL
                || worst == ProbeVerdict::Healthy
            {
                StandbyReadiness::ArmedHot
            } else {
                StandbyReadiness::DegradedArm
            };
            if !is_active {
                rig.role = RigRole::HotStandby;
            }
        } else if score >= min_score.saturating_sub(200) && pilot_ok {
            rig.readiness = StandbyReadiness::DegradedArm;
            if !is_active {
                rig.role = RigRole::StandbyWarming;
            }
        } else {
            rig.readiness = if rig.last_seen_ms.is_some() {
                StandbyReadiness::Syncing
            } else {
                StandbyReadiness::NotSynced
            };
            if !is_active {
                rig.role = RigRole::StandbyWarming;
                alerts.insert(AlertCode::StandbyNotReady);
            }
        }

        rig.active_alerts = alerts;
    }

    fn handle_primary_fault(
        &mut self,
        trigger: FailoverTrigger,
        now_ms: u64,
    ) -> Result<FailoverDecision, SpecError> {
        let standby = self.active_rig.other();
        let standby_ready = {
            let s = self.rig_state(standby);
            s.role != RigRole::IsolatedFenced
                && s.role != RigRole::MaintenanceOffline
                && s.readiness.can_accept_cut()
        };

        match self.policy.mode {
            FailoverMode::LockedPrimary if self.active_rig == RigId::RigA => {
                return Ok(self.build_hold_decision(
                    now_ms,
                    format!(
                        "主机位故障（{}），但策略锁定主机位 A，保持输出",
                        trigger.label_zh()
                    ),
                ));
            }
            FailoverMode::LockedStandby if self.active_rig == RigId::RigB => {
                return Ok(self.build_hold_decision(
                    now_ms,
                    format!(
                        "备机位故障（{}），但策略锁定备机位 B，保持输出",
                        trigger.label_zh()
                    ),
                ));
            }
            _ => {}
        }

        if !standby_ready {
            self.total_rejected_cuts = self.total_rejected_cuts.saturating_add(1);
            self.phase = DirectorPhase::SingleRigEmergency;
            self.record_audit(
                now_ms,
                AuditSeverity::Emergency,
                AuditCategory::FailoverCut,
                Some(standby),
                Some(trigger),
                format!(
                    "主机触发{}，但备机 {} 未就绪，拒绝盲切进入单机应急",
                    trigger.label_zh(),
                    standby.label_zh()
                ),
            );
            let mut alerts = self.collect_all_alerts();
            alerts.insert(AlertCode::StandbyNotReady);
            alerts.insert(AlertCode::SingleRigOnly);
            return Ok(FailoverDecision {
                timestamp_ms: now_ms,
                kind: FailoverDecisionKind::RejectStandbyUnready,
                active_rig: self.active_rig,
                target_rig: Some(standby),
                trigger: Some(trigger),
                command: None,
                confirmation: None,
                reason_zh: "备机未达到可切标准，维持单机应急输出".to_string(),
                alerts,
            });
        }

        if self.policy.mode == FailoverMode::ManualConfirm {
            if let Some(existing) = &self.pending_confirmation {
                if !existing.is_expired_at(now_ms) && existing.target_rig == standby {
                    let mut alerts = self.collect_all_alerts();
                    alerts.insert(AlertCode::ManualConfirmPending);
                    return Ok(FailoverDecision {
                        timestamp_ms: now_ms,
                        kind: FailoverDecisionKind::RequestOperatorConfirm,
                        active_rig: self.active_rig,
                        target_rig: Some(standby),
                        trigger: Some(trigger),
                        command: None,
                        confirmation: Some(existing.clone()),
                        reason_zh: "已存在待确认的人工切机请求".to_string(),
                        alerts,
                    });
                }
            }
            let conf = OperatorConfirmation {
                confirmation_id: self.next_confirmation_id,
                target_rig: standby,
                trigger,
                created_ms: now_ms,
                expires_ms: now_ms.saturating_add(self.policy.manual_confirm_ttl_ms),
                acknowledged: false,
                rejected: false,
                reason_zh: format!(
                    "检测到 {} 触发{}，等待导播确认切至 {}",
                    self.active_rig.label_zh(),
                    trigger.label_zh(),
                    standby.label_zh()
                ),
            };
            self.next_confirmation_id = self.next_confirmation_id.saturating_add(1);
            self.pending_confirmation = Some(conf.clone());
            self.phase = DirectorPhase::ConfirmPending;
            self.record_audit(
                now_ms,
                AuditSeverity::Critical,
                AuditCategory::OperatorAction,
                Some(standby),
                Some(trigger),
                conf.reason_zh.clone(),
            );
            let mut alerts = self.collect_all_alerts();
            alerts.insert(AlertCode::ManualConfirmPending);
            return Ok(FailoverDecision {
                timestamp_ms: now_ms,
                kind: FailoverDecisionKind::RequestOperatorConfirm,
                active_rig: self.active_rig,
                target_rig: Some(standby),
                trigger: Some(trigger),
                command: None,
                confirmation: Some(conf),
                reason_zh: "人工确认模式下已生成切机确认单".to_string(),
                alerts,
            });
        }

        if self.policy.mode == FailoverMode::AutomaticGuarded {
            if let Some(last_cut) = self.last_cut_ms {
                if now_ms.saturating_sub(last_cut) < self.policy.failback_cooldown_ms
                    && !trigger.is_emergency()
                {
                    self.phase = DirectorPhase::FailbackCooldown;
                    let mut alerts = self.collect_all_alerts();
                    alerts.insert(AlertCode::FailbackCooldownActive);
                    return Ok(FailoverDecision {
                        timestamp_ms: now_ms,
                        kind: FailoverDecisionKind::ScheduleFailback,
                        active_rig: self.active_rig,
                        target_rig: Some(standby),
                        trigger: Some(trigger),
                        command: None,
                        confirmation: None,
                        reason_zh: "保护切换模式处于防抖动冷却窗口，暂缓非紧急切机".to_string(),
                        alerts,
                    });
                }
            }
        }

        let emergency = trigger.is_emergency();
        let reason_zh = format!(
            "主机 {} 触发{}，执行{}至 {}",
            self.active_rig.label_zh(),
            trigger.label_zh(),
            if emergency {
                "紧急快速切换"
            } else {
                "无感交叉切换"
            },
            standby.label_zh()
        );
        Ok(self.execute_cutover(standby, trigger, emergency, now_ms, reason_zh))
    }

    fn execute_cutover(
        &mut self,
        target: RigId,
        trigger: FailoverTrigger,
        emergency: bool,
        now_ms: u64,
        reason_zh: String,
    ) -> FailoverDecision {
        let from_rig = self.active_rig;
        self.epoch = self.epoch.saturating_add(1);
        self.fencing_token = self.fencing_token.saturating_add(1);
        self.total_cuts = self.total_cuts.saturating_add(1);
        self.last_cut_ms = Some(now_ms);
        self.failback_unlock_ms = now_ms.saturating_add(self.policy.failback_cooldown_ms);

        let duration_ms = if emergency {
            self.policy.emergency_cut_ms
        } else {
            self.policy.crossfade_duration_ms
        };
        let curve = if emergency {
            CrossfadeCurve::EqualPowerSineCosine
        } else {
            self.policy.crossfade_curve
        };

        let command = SwitchoverCommand {
            command_id: self.next_command_id,
            epoch: self.epoch,
            from_rig,
            to_rig: target,
            curve,
            duration_ms,
            trigger,
            issued_ms: now_ms,
            fencing_token: self.fencing_token,
            requires_operator_ack: false,
        };
        self.next_command_id = self.next_command_id.saturating_add(1);
        self.command_outbox.push(command.clone());

        self.active_crossfade = Some(CrossfadeEnvelope {
            from_rig,
            to_rig: target,
            curve,
            started_ms: now_ms,
            duration_ms,
            start_epoch: self.epoch,
            completed: false,
        });

        let new_epoch = self.epoch;
        let lease_expires = now_ms.saturating_add(self.policy.split_brain_lease_ms);

        {
            let old_state = self.rig_state_mut(from_rig);
            if old_state.role != RigRole::IsolatedFenced
                && old_state.role != RigRole::MaintenanceOffline
            {
                old_state.role = RigRole::StandbyWarming;
            }
            old_state.total_cuts_from = old_state.total_cuts_from.saturating_add(1);
            old_state.active_epoch = new_epoch;
        }
        {
            let new_state = self.rig_state_mut(target);
            new_state.role = RigRole::PrimaryActive;
            new_state.total_cuts_to = new_state.total_cuts_to.saturating_add(1);
            new_state.active_epoch = new_epoch;
            new_state.lease_expires_ms = lease_expires;
        }

        self.active_rig = target;
        self.lease = FencingLease {
            holder: target,
            epoch: new_epoch,
            fencing_token: self.fencing_token,
            acquired_ms: now_ms,
            expires_ms: lease_expires,
        };
        self.phase = DirectorPhase::Crossfading;
        self.pending_confirmation = None;

        self.record_audit(
            now_ms,
            if emergency {
                AuditSeverity::Emergency
            } else {
                AuditSeverity::Critical
            },
            AuditCategory::FailoverCut,
            Some(target),
            Some(trigger),
            reason_zh.clone(),
        );

        let kind = if emergency {
            FailoverDecisionKind::ExecuteEmergencyCut
        } else {
            FailoverDecisionKind::ExecuteSeamlessCut
        };
        FailoverDecision {
            timestamp_ms: now_ms,
            kind,
            active_rig: self.active_rig,
            target_rig: Some(target),
            trigger: Some(trigger),
            command: Some(command),
            confirmation: None,
            reason_zh,
            alerts: self.collect_all_alerts(),
        }
    }

    fn apply_fence(&mut self, rig: RigId, now_ms: u64, reason_zh: String) {
        let state = self.rig_state_mut(rig);
        state.role = RigRole::IsolatedFenced;
        state.readiness = StandbyReadiness::Fenced;
        state.lease_expires_ms = 0;
        state.active_alerts.insert(AlertCode::RigFenced);
        self.record_audit(
            now_ms,
            AuditSeverity::Emergency,
            AuditCategory::SplitBrainFence,
            Some(rig),
            Some(FailoverTrigger::SplitBrainArbitration),
            reason_zh,
        );
    }

    fn refresh_phase(&mut self, now_ms: u64) {
        if self.active_crossfade.is_some() {
            self.phase = DirectorPhase::Crossfading;
            return;
        }
        if self.pending_confirmation.is_some() {
            self.phase = DirectorPhase::ConfirmPending;
            return;
        }
        if self.phase == DirectorPhase::SplitBrainHold {
            return;
        }
        if now_ms < self.failback_unlock_ms && self.active_rig != self.preferred_primary {
            self.phase = DirectorPhase::FailbackCooldown;
            return;
        }
        let standby = self.rig_state(self.active_rig.other());
        let active = self.rig_state(self.active_rig);
        if active.overall_verdict == ProbeVerdict::Healthy
            && standby.readiness == StandbyReadiness::ArmedHot
            && standby.overall_verdict == ProbeVerdict::Healthy
        {
            self.phase = DirectorPhase::SteadyDualLock;
        } else if !standby.readiness.can_accept_cut() {
            self.phase = DirectorPhase::SingleRigEmergency;
        } else {
            self.phase = DirectorPhase::DegradedMonitoring;
        }
    }

    fn build_hold_decision(&self, now_ms: u64, reason_zh: String) -> FailoverDecision {
        FailoverDecision {
            timestamp_ms: now_ms,
            kind: FailoverDecisionKind::HoldCurrent,
            active_rig: self.active_rig,
            target_rig: None,
            trigger: None,
            command: None,
            confirmation: None,
            reason_zh,
            alerts: self.collect_all_alerts(),
        }
    }

    fn collect_all_alerts(&self) -> BTreeSet<AlertCode> {
        let mut out = BTreeSet::new();
        for a in &self.rig_a.active_alerts {
            out.insert(*a);
        }
        for a in &self.rig_b.active_alerts {
            out.insert(*a);
        }
        if self.pending_confirmation.is_some() {
            out.insert(AlertCode::ManualConfirmPending);
        }
        if self.phase == DirectorPhase::FailbackCooldown {
            out.insert(AlertCode::FailbackCooldownActive);
        }
        if self.phase == DirectorPhase::SingleRigEmergency {
            out.insert(AlertCode::SingleRigOnly);
        }
        out
    }

    fn record_audit(
        &mut self,
        timestamp_ms: u64,
        severity: AuditSeverity,
        category: AuditCategory,
        rig_id: Option<RigId>,
        trigger: Option<FailoverTrigger>,
        summary_zh: String,
    ) {
        let ev = AuditEvent {
            event_id: self.next_event_id,
            timestamp_ms,
            epoch: self.epoch,
            severity,
            category,
            rig_id,
            trigger,
            summary_zh,
        };
        self.next_event_id = self.next_event_id.saturating_add(1);
        self.audit_log.push_back(ev);
        while self.audit_log.len() > self.policy.max_audit_retention {
            self.audit_log.pop_front();
        }
    }
}

fn max_verdict(a: ProbeVerdict, b: ProbeVerdict) -> ProbeVerdict {
    if b.severity_rank() > a.severity_rank() {
        b
    } else {
        a
    }
}

#[cfg(test)]
mod tests;
