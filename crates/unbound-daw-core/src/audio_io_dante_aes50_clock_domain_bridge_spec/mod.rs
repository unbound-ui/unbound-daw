use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClockBridgeError {
    InvalidIdentifier(String),
    DuplicateIdentifier(String),
    DomainNotFound(String),
    BridgeNotFound(String),
    InvalidSampleRate {
        domain_id: String,
        kind_label: &'static str,
        rate_hz: u32,
    },
    InvalidPtpProfile(String),
    SameDomainBridge(String),
    ClockLoopDetected(Vec<String>),
    NoEligibleMaster,
    FailoverInHoldoff {
        remaining_ms: u64,
    },
    InvalidConfig(String),
    BridgeDisabled(String),
    DomainInUseByBridge {
        domain_id: String,
        bridge_id: String,
    },
}

impl fmt::Display for ClockBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier(id) => write!(f, "标识无效：'{}'", id),
            Self::DuplicateIdentifier(id) => write!(f, "标识重复：'{}'", id),
            Self::DomainNotFound(id) => write!(f, "未找到时钟域：'{}'", id),
            Self::BridgeNotFound(id) => write!(f, "未找到桥接器：'{}'", id),
            Self::InvalidSampleRate {
                domain_id,
                kind_label,
                rate_hz,
            } => write!(
                f,
                "时钟域 '{}'（{}）不支持标称采样率 {} Hz",
                domain_id, kind_label, rate_hz
            ),
            Self::InvalidPtpProfile(d) => write!(f, "PTP 参数无效：{}", d),
            Self::SameDomainBridge(id) => write!(f, "禁止在时钟域 '{}' 内创建自环桥接器", id),
            Self::ClockLoopDetected(p) => write!(f, "检测到时钟参考环路：{}", p.join(" -> ")),
            Self::NoEligibleMaster => write!(f, "无可用主时钟候选节点"),
            Self::FailoverInHoldoff { remaining_ms } => {
                write!(f, "切换处于防抖驻留期，剩余 {} 毫秒", remaining_ms)
            }
            Self::InvalidConfig(d) => write!(f, "配置无效：{}", d),
            Self::BridgeDisabled(id) => write!(f, "桥接器 '{}' 已禁用", id),
            Self::DomainInUseByBridge {
                domain_id,
                bridge_id,
            } => {
                write!(f, "时钟域 '{}' 正被桥接器 '{}' 引用", domain_id, bridge_id)
            }
        }
    }
}

impl std::error::Error for ClockBridgeError {}
pub type ClockBridgeResult<T> = Result<T, ClockBridgeError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockDomainKind {
    DantePtpV2Aes67,
    WordClockBnc,
    Aes50Supermac96k,
    Aes50Supermac48k,
    InternalOscillator,
}

impl ClockDomainKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DantePtpV2Aes67 => "Dante/AES67 PTPv2 网络时钟域",
            Self::WordClockBnc => "BNC 字时钟域",
            Self::Aes50Supermac96k => "AES50 SuperMAC 96k 时钟域",
            Self::Aes50Supermac48k => "AES50 SuperMAC 48k 时钟域",
            Self::InternalOscillator => "本机内部晶振时钟域",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NominalSampleRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
}

impl NominalSampleRate {
    pub fn as_hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Hz44100 => "44.1 kHz",
            Self::Hz48000 => "48 kHz",
            Self::Hz88200 => "88.2 kHz",
            Self::Hz96000 => "96 kHz",
        }
    }

    pub fn is_compatible_with(self, kind: ClockDomainKind) -> bool {
        match kind {
            ClockDomainKind::Aes50Supermac48k => matches!(self, Self::Hz44100 | Self::Hz48000),
            ClockDomainKind::Aes50Supermac96k => matches!(self, Self::Hz88200 | Self::Hz96000),
            _ => true,
        }
    }

    pub fn ratio_to(self, target: Self) -> f64 {
        f64::from(target.as_hz()) / f64::from(self.as_hz())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PtpGrandmasterProfile {
    pub priority1: u8,
    pub priority2: u8,
    pub clock_class: u8,
    pub clock_accuracy: u8,
    pub domain_number: u8,
}

impl PtpGrandmasterProfile {
    pub fn bmca_rank_key(&self) -> (u8, u8, u8, u8) {
        (
            self.priority1,
            self.clock_class,
            self.clock_accuracy,
            self.priority2,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockLockState {
    Locked,
    Acquiring,
    Holdover,
    Unlocked,
    Faulted,
}

impl ClockLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Locked => "已锁定",
            Self::Acquiring => "捕获同步中",
            Self::Holdover => "保持振荡中",
            Self::Unlocked => "已失锁",
            Self::Faulted => "故障隔离",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockRole {
    Grandmaster,
    StandbyMaster,
    BoundaryBridge,
    Slave,
    Isolated,
}

impl ClockRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Grandmaster => "全局主时钟",
            Self::StandbyMaster => "热备主时钟",
            Self::BoundaryBridge => "边界桥接时钟",
            Self::Slave => "从时钟",
            Self::Isolated => "独立隔离时钟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockDomainSignalTelemetry {
    pub jitter_ns: f64,
    pub offset_ns: f64,
    pub missed_announce_count: u32,
    pub signal_present: bool,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockDomainConfig {
    pub domain_id: String,
    pub kind: ClockDomainKind,
    pub sample_rate: NominalSampleRate,
    pub election_priority: u16,
    pub ptp_profile: Option<PtpGrandmasterProfile>,
    pub allow_as_master: bool,
    pub max_jitter_ns: f64,
    pub max_offset_ns: f64,
    pub max_missed_announces: u32,
}

impl ClockDomainConfig {
    pub fn validate(&self) -> ClockBridgeResult<()> {
        if self.domain_id.trim().is_empty() {
            return Err(ClockBridgeError::InvalidIdentifier(self.domain_id.clone()));
        }
        if !self.sample_rate.is_compatible_with(self.kind) {
            return Err(ClockBridgeError::InvalidSampleRate {
                domain_id: self.domain_id.clone(),
                kind_label: self.kind.label_zh(),
                rate_hz: self.sample_rate.as_hz(),
            });
        }
        if self.election_priority == 0
            || !self.max_jitter_ns.is_finite()
            || self.max_jitter_ns <= 0.0
            || !self.max_offset_ns.is_finite()
            || self.max_offset_ns <= 0.0
            || self.max_missed_announces == 0
        {
            return Err(ClockBridgeError::InvalidConfig(
                "时钟域优先级或门限无效".to_string(),
            ));
        }
        match (
            &self.ptp_profile,
            self.kind == ClockDomainKind::DantePtpV2Aes67,
        ) {
            (Some(p), _) if p.domain_number > 127 => Err(ClockBridgeError::InvalidPtpProfile(
                "PTP 域编号越界".to_string(),
            )),
            (Some(_), _) => Ok(()),
            (None, true) => Err(ClockBridgeError::InvalidPtpProfile(format!(
                "时钟域 '{}' 必须提供 PTP 主时钟配置",
                self.domain_id
            ))),
            (None, false) => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockDomainNode {
    pub config: ClockDomainConfig,
    pub role: ClockRole,
    pub lock_state: ClockLockState,
    pub reference_parent_id: Option<String>,
    pub consecutive_healthy_ticks: u32,
    pub consecutive_unhealthy_ticks: u32,
    pub lock_loss_count: u64,
    pub holdover_since_ms: Option<u64>,
}

impl ClockDomainNode {
    fn election_rank_key(&self) -> (u16, ClockDomainKind, (u8, u8, u8, u8), String) {
        let ptp = self
            .config
            .ptp_profile
            .map_or((u8::MAX, u8::MAX, u8::MAX, u8::MAX), |p| p.bmca_rank_key());
        (
            self.config.election_priority,
            self.config.kind,
            ptp,
            self.config.domain_id.clone(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchoverMode {
    ImmediateFailover,
    GracefulHoldoverThenFailover,
    ManualApprovalOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailbackPolicy {
    AutoSmoothFailback,
    HoldCurrentMaster,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchoverPolicyConfig {
    pub mode: SwitchoverMode,
    pub failback: FailbackPolicy,
    pub unlock_confirm_ticks: u32,
    pub holdover_grace_ms: u64,
    pub failback_stability_ticks: u32,
    pub failback_min_dwell_ms: u64,
    pub slew_rate_ppm_per_sec: f64,
}

impl SwitchoverPolicyConfig {
    pub fn validate(&self) -> ClockBridgeResult<()> {
        if self.unlock_confirm_ticks == 0 || self.failback_stability_ticks == 0 {
            return Err(ClockBridgeError::InvalidConfig(
                "失锁确认周期数与切回确认周期数必须大于 0".to_string(),
            ));
        }
        if !self.slew_rate_ppm_per_sec.is_finite()
            || self.slew_rate_ppm_per_sec <= 0.0
            || self.slew_rate_ppm_per_sec > 200.0
        {
            return Err(ClockBridgeError::InvalidConfig(
                "拉偏速率必须处于 (0, 200]".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchoverEventKind {
    InitialElection,
    HoldoverEntered,
    FailoverOnUnlock,
    SmoothFailback,
    ManualOverride,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchoverEvent {
    pub timestamp_ms: u64,
    pub kind: SwitchoverEventKind,
    pub from_master_id: Option<String>,
    pub to_master_id: Option<String>,
    pub reason_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsrcQualityMode {
    LowLatencyLive,
    BalancedStudio,
    UltraLinearMastering,
}

impl AsrcQualityMode {
    pub fn filter_taps(self) -> u32 {
        match self {
            Self::LowLatencyLive => 32,
            Self::BalancedStudio => 96,
            Self::UltraLinearMastering => 256,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowLatencyLive => "低延迟现场模式",
            Self::BalancedStudio => "均衡录音室模式",
            Self::UltraLinearMastering => "超线性母带模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElasticBufferConfig {
    pub capacity_frames: u32,
    pub target_fill_frames: u32,
    pub low_watermark_frames: u32,
    pub high_watermark_frames: u32,
    pub underrun_alert_threshold: u64,
    pub overrun_alert_threshold: u64,
}

impl ElasticBufferConfig {
    pub fn validate(&self) -> ClockBridgeResult<()> {
        if self.capacity_frames < 16
            || self.low_watermark_frames == 0
            || self.low_watermark_frames >= self.target_fill_frames
            || self.target_fill_frames >= self.high_watermark_frames
            || self.high_watermark_frames >= self.capacity_frames
            || self.underrun_alert_threshold == 0
            || self.overrun_alert_threshold == 0
        {
            return Err(ClockBridgeError::InvalidConfig(
                "弹性缓冲水位或滑移阈值无效".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PpmTrackerConfig {
    pub max_abs_ppm: f64,
    pub warning_abs_ppm: f64,
    pub smoothing_alpha: f64,
    pub max_slew_ppm_per_tick: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsrcBridgeConfig {
    pub bridge_id: String,
    pub source_domain_id: String,
    pub target_domain_id: String,
    pub channel_count: u16,
    pub quality: AsrcQualityMode,
    pub buffer: ElasticBufferConfig,
    pub ppm_tracker: PpmTrackerConfig,
    pub enabled: bool,
}

impl AsrcBridgeConfig {
    pub fn validate(&self) -> ClockBridgeResult<()> {
        if self.bridge_id.trim().is_empty()
            || self.source_domain_id.trim().is_empty()
            || self.target_domain_id.trim().is_empty()
        {
            return Err(ClockBridgeError::InvalidIdentifier(self.bridge_id.clone()));
        }
        if self.source_domain_id == self.target_domain_id {
            return Err(ClockBridgeError::SameDomainBridge(
                self.source_domain_id.clone(),
            ));
        }
        if self.channel_count == 0 || self.channel_count > 512 {
            return Err(ClockBridgeError::InvalidConfig(
                "ASRC 通道数越界".to_string(),
            ));
        }
        self.buffer.validate()?;
        let t = self.ppm_tracker;
        if !(0.0..=1_000.0).contains(&t.max_abs_ppm)
            || t.max_abs_ppm == 0.0
            || !(0.0..t.max_abs_ppm).contains(&t.warning_abs_ppm)
            || t.warning_abs_ppm == 0.0
            || !(0.0..=1.0).contains(&t.smoothing_alpha)
            || t.smoothing_alpha == 0.0
            || !t.max_slew_ppm_per_tick.is_finite()
            || t.max_slew_ppm_per_tick <= 0.0
        {
            return Err(ClockBridgeError::InvalidConfig(
                "PPM 频偏追踪参数无效".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AsrcAlertLevel {
    Normal,
    Warning,
    Critical,
}

impl AsrcAlertLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Warning => "警告",
            Self::Critical => "严重告警",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AsrcFrameUpdate {
    pub observed_ppm: f64,
    pub produced_frames: u32,
    pub consumed_frames: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsrcBridgeRuntime {
    pub config: AsrcBridgeConfig,
    pub nominal_ratio: f64,
    pub current_fill_frames: u32,
    pub tracked_ppm: f64,
    pub effective_ratio: f64,
    pub underrun_slips: u64,
    pub overrun_slips: u64,
    pub alert_level: AsrcAlertLevel,
    pub last_alert_zh: Option<String>,
}

impl AsrcBridgeRuntime {
    pub fn buffer_fill_ratio(&self) -> f64 {
        f64::from(self.current_fill_frames) / f64::from(self.config.buffer.capacity_frames)
    }

    pub fn reset_slip_counters(&mut self) {
        self.underrun_slips = 0;
        self.overrun_slips = 0;
        self.alert_level = AsrcAlertLevel::Normal;
        self.last_alert_zh = None;
    }

    fn apply_update(&mut self, u: AsrcFrameUpdate) -> ClockBridgeResult<AsrcAlertLevel> {
        if !self.config.enabled {
            return Err(ClockBridgeError::BridgeDisabled(
                self.config.bridge_id.clone(),
            ));
        }
        if !u.observed_ppm.is_finite() {
            return Err(ClockBridgeError::InvalidConfig(
                "观测频偏必须为有限值".to_string(),
            ));
        }
        let tr = self.config.ppm_tracker;
        let clamped = u.observed_ppm.clamp(-tr.max_abs_ppm, tr.max_abs_ppm);
        let filtered = self.tracked_ppm + tr.smoothing_alpha * (clamped - self.tracked_ppm);
        self.tracked_ppm += (filtered - self.tracked_ppm)
            .clamp(-tr.max_slew_ppm_per_tick, tr.max_slew_ppm_per_tick);
        self.effective_ratio = self.nominal_ratio * (1.0 + self.tracked_ppm * 1.0e-6);

        let avail = i64::from(self.current_fill_frames) + i64::from(u.produced_frames);
        let req = i64::from(u.consumed_frames);
        let cap = i64::from(self.config.buffer.capacity_frames);
        let mut slip_msg: Option<String> = None;

        if avail < req {
            self.underrun_slips += 1;
            self.current_fill_frames = self.config.buffer.target_fill_frames;
            slip_msg = Some(format!(
                "桥接器 '{}' 欠载滑移 {} 次",
                self.config.bridge_id, self.underrun_slips
            ));
        } else if avail - req > cap {
            self.overrun_slips += 1;
            self.current_fill_frames = self.config.buffer.target_fill_frames;
            slip_msg = Some(format!(
                "桥接器 '{}' 过载滑移 {} 次",
                self.config.bridge_id, self.overrun_slips
            ));
        } else {
            self.current_fill_frames = (avail - req) as u32;
        }

        let raw = u.observed_ppm.abs();
        let buf = self.config.buffer;
        let id = &self.config.bridge_id;
        let (level, reason) = if raw > tr.max_abs_ppm {
            (
                AsrcAlertLevel::Critical,
                Some(format!("桥接器 '{}' 频偏超限", id)),
            )
        } else if self.underrun_slips >= buf.underrun_alert_threshold {
            (
                AsrcAlertLevel::Critical,
                Some(format!("桥接器 '{}' 欠载滑移超限", id)),
            )
        } else if self.overrun_slips >= buf.overrun_alert_threshold {
            (
                AsrcAlertLevel::Critical,
                Some(format!("桥接器 '{}' 过载滑移超限", id)),
            )
        } else if raw >= tr.warning_abs_ppm {
            (
                AsrcAlertLevel::Warning,
                Some(format!("桥接器 '{}' 频偏警告", id)),
            )
        } else if self.current_fill_frames <= buf.low_watermark_frames
            || self.current_fill_frames >= buf.high_watermark_frames
        {
            (
                AsrcAlertLevel::Warning,
                Some(format!("桥接器 '{}' 水位越界", id)),
            )
        } else if slip_msg.is_some() {
            (AsrcAlertLevel::Warning, slip_msg)
        } else {
            (AsrcAlertLevel::Normal, None)
        };
        self.alert_level = level;
        self.last_alert_zh = reason;
        Ok(level)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockLoopReport {
    pub has_loop: bool,
    pub cycle_path: Vec<String>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HealthSeverity {
    Healthy,
    Degraded,
    Critical,
}

impl HealthSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Degraded => "降级运行",
            Self::Critical => "严重异常",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticFinding {
    pub severity: HealthSeverity,
    pub code: String,
    pub subject_id: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DomainHealthEntry {
    pub domain_id: String,
    pub role: ClockRole,
    pub lock_state: ClockLockState,
    pub lock_loss_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeHealthEntry {
    pub bridge_id: String,
    pub tracked_ppm: f64,
    pub total_slips: u64,
    pub alert_level: AsrcAlertLevel,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncHealthReport {
    pub timestamp_ms: u64,
    pub overall_severity: HealthSeverity,
    pub active_master_id: Option<String>,
    pub standby_master_id: Option<String>,
    pub loop_report: ClockLoopReport,
    pub domains: Vec<DomainHealthEntry>,
    pub bridges: Vec<BridgeHealthEntry>,
    pub findings: Vec<DiagnosticFinding>,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct ClockDomainBridgeCoordinator {
    policy: SwitchoverPolicyConfig,
    domains: BTreeMap<String, ClockDomainNode>,
    bridges: BTreeMap<String, AsrcBridgeRuntime>,
    active_master_id: Option<String>,
    last_switchover_ms: u64,
    event_log: Vec<SwitchoverEvent>,
}

impl ClockDomainBridgeCoordinator {
    pub fn new(policy: SwitchoverPolicyConfig) -> ClockBridgeResult<Self> {
        policy.validate()?;
        Ok(Self {
            policy,
            domains: BTreeMap::new(),
            bridges: BTreeMap::new(),
            active_master_id: None,
            last_switchover_ms: 0,
            event_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> SwitchoverPolicyConfig {
        self.policy
    }

    pub fn active_master_id(&self) -> Option<&str> {
        self.active_master_id.as_deref()
    }

    pub fn standby_master_id(&self) -> Option<String> {
        self.ranked_eligible_masters()
            .into_iter()
            .find(|id| self.active_master_id.as_deref() != Some(id.as_str()))
    }

    pub fn domain(&self, id: &str) -> Option<&ClockDomainNode> {
        self.domains.get(id)
    }

    pub fn bridge(&self, id: &str) -> Option<&AsrcBridgeRuntime> {
        self.bridges.get(id)
    }

    pub fn event_log(&self) -> &[SwitchoverEvent] {
        &self.event_log
    }

    pub fn register_domain(&mut self, config: ClockDomainConfig) -> ClockBridgeResult<()> {
        config.validate()?;
        if self.domains.contains_key(&config.domain_id) {
            return Err(ClockBridgeError::DuplicateIdentifier(config.domain_id));
        }
        let id = config.domain_id.clone();
        self.domains.insert(
            id,
            ClockDomainNode {
                config,
                role: ClockRole::Isolated,
                lock_state: ClockLockState::Locked,
                reference_parent_id: None,
                consecutive_healthy_ticks: 0,
                consecutive_unhealthy_ticks: 0,
                lock_loss_count: 0,
                holdover_since_ms: None,
            },
        );
        self.refresh_roles();
        Ok(())
    }

    pub fn remove_domain(&mut self, domain_id: &str) -> ClockBridgeResult<()> {
        if !self.domains.contains_key(domain_id) {
            return Err(ClockBridgeError::DomainNotFound(domain_id.to_string()));
        }
        if let Some((bid, _)) = self.bridges.iter().find(|(_, r)| {
            r.config.source_domain_id == domain_id || r.config.target_domain_id == domain_id
        }) {
            return Err(ClockBridgeError::DomainInUseByBridge {
                domain_id: domain_id.to_string(),
                bridge_id: bid.clone(),
            });
        }
        self.domains.remove(domain_id);
        for n in self.domains.values_mut() {
            if n.reference_parent_id.as_deref() == Some(domain_id) {
                n.reference_parent_id = None;
            }
        }
        if self.active_master_id.as_deref() == Some(domain_id) {
            self.active_master_id = None;
        }
        self.refresh_roles();
        Ok(())
    }

    pub fn set_clock_reference(
        &mut self,
        child_id: &str,
        parent_id: Option<&str>,
    ) -> ClockBridgeResult<()> {
        if !self.domains.contains_key(child_id) {
            return Err(ClockBridgeError::DomainNotFound(child_id.to_string()));
        }
        if let Some(pid) = parent_id {
            if !self.domains.contains_key(pid) {
                return Err(ClockBridgeError::DomainNotFound(pid.to_string()));
            }
            if child_id == pid {
                return Err(ClockBridgeError::ClockLoopDetected(vec![
                    child_id.to_string(),
                    pid.to_string(),
                ]));
            }
            let mut links = self.reference_links_map();
            links.insert(child_id.to_string(), Some(pid.to_string()));
            if let Some(cycle) = find_cycle_in_links(&links) {
                return Err(ClockBridgeError::ClockLoopDetected(cycle));
            }
        }
        if let Some(node) = self.domains.get_mut(child_id) {
            node.reference_parent_id = parent_id.map(str::to_string);
        }
        self.refresh_roles();
        Ok(())
    }

    pub fn detect_clock_loops(&self) -> ClockLoopReport {
        match find_cycle_in_links(&self.reference_links_map()) {
            Some(cycle) => ClockLoopReport {
                summary_zh: format!("检测到时钟参考环路：{}", cycle.join(" -> ")),
                has_loop: true,
                cycle_path: cycle,
            },
            None => ClockLoopReport {
                has_loop: false,
                cycle_path: Vec::new(),
                summary_zh: "时钟参考拓扑无环路，满足无环树状同步要求".to_string(),
            },
        }
    }

    pub fn elect_master(&mut self, timestamp_ms: u64) -> ClockBridgeResult<String> {
        let ranked = self.ranked_eligible_masters();
        let Some(best_id) = ranked.first().cloned() else {
            return Err(ClockBridgeError::NoEligibleMaster);
        };
        let previous = self.active_master_id.clone();
        self.active_master_id = Some(best_id.clone());
        self.last_switchover_ms = timestamp_ms;
        self.refresh_roles();
        if previous.as_deref() != Some(best_id.as_str()) {
            let msg = format!("依据优先级与 BMCA 规则选定 '{}' 为全局主时钟", best_id);
            self.push_event(
                timestamp_ms,
                SwitchoverEventKind::InitialElection,
                previous,
                Some(best_id.clone()),
                msg,
            );
        }
        Ok(best_id)
    }

    pub fn force_manual_master(
        &mut self,
        domain_id: &str,
        timestamp_ms: u64,
    ) -> ClockBridgeResult<SwitchoverEvent> {
        let Some(node) = self.domains.get(domain_id) else {
            return Err(ClockBridgeError::DomainNotFound(domain_id.to_string()));
        };
        if !node.config.allow_as_master || node.lock_state != ClockLockState::Locked {
            return Err(ClockBridgeError::NoEligibleMaster);
        }
        let elapsed = timestamp_ms.saturating_sub(self.last_switchover_ms);
        if self.active_master_id.is_some()
            && self.active_master_id.as_deref() != Some(domain_id)
            && elapsed < self.policy.failback_min_dwell_ms
        {
            return Err(ClockBridgeError::FailoverInHoldoff {
                remaining_ms: self.policy.failback_min_dwell_ms - elapsed,
            });
        }
        let previous = self.active_master_id.clone();
        self.active_master_id = Some(domain_id.to_string());
        self.last_switchover_ms = timestamp_ms;
        self.refresh_roles();
        Ok(self.push_event(
            timestamp_ms,
            SwitchoverEventKind::ManualOverride,
            previous,
            Some(domain_id.to_string()),
            format!("手动强制指定 '{}' 为全局主时钟", domain_id),
        ))
    }

    pub fn ingest_domain_telemetry(
        &mut self,
        domain_id: &str,
        telemetry: ClockDomainSignalTelemetry,
    ) -> ClockBridgeResult<Option<SwitchoverEvent>> {
        if !telemetry.jitter_ns.is_finite()
            || telemetry.jitter_ns < 0.0
            || !telemetry.offset_ns.is_finite()
        {
            return Err(ClockBridgeError::InvalidConfig(
                "时钟遥测指标越界".to_string(),
            ));
        }
        let is_healthy = match self.domains.get(domain_id) {
            Some(n) => {
                telemetry.signal_present
                    && telemetry.jitter_ns <= n.config.max_jitter_ns
                    && telemetry.offset_ns.abs() <= n.config.max_offset_ns
                    && telemetry.missed_announce_count < n.config.max_missed_announces
            }
            None => return Err(ClockBridgeError::DomainNotFound(domain_id.to_string())),
        };
        let (entered_holdover, became_unlocked) =
            self.update_node_lock_state(domain_id, telemetry, is_healthy);
        let is_master = self.active_master_id.as_deref() == Some(domain_id);

        if is_master && entered_holdover && !became_unlocked {
            let msg = format!("主时钟 '{}' 进入保持振荡宽限期", domain_id);
            let ev = self.push_event(
                telemetry.timestamp_ms,
                SwitchoverEventKind::HoldoverEntered,
                Some(domain_id.to_string()),
                Some(domain_id.to_string()),
                msg,
            );
            self.refresh_roles();
            return Ok(Some(ev));
        }
        if is_master && became_unlocked {
            if self.policy.mode == SwitchoverMode::ManualApprovalOnly {
                self.refresh_roles();
                return Ok(None);
            }
            let next_master = self.ranked_eligible_masters().into_iter().next();
            let prev = self.active_master_id.clone();
            self.active_master_id = next_master.clone();
            self.last_switchover_ms = telemetry.timestamp_ms;
            self.refresh_roles();
            let reason_zh = match &next_master {
                Some(t) => format!("主时钟 '{}' 失锁，自动切换至 '{}'", domain_id, t),
                None => format!("主时钟 '{}' 失锁且无可用热备", domain_id),
            };
            let ev = self.push_event(
                telemetry.timestamp_ms,
                SwitchoverEventKind::FailoverOnUnlock,
                prev,
                next_master,
                reason_zh,
            );
            return Ok(Some(ev));
        }
        if is_healthy && self.policy.failback == FailbackPolicy::AutoSmoothFailback {
            if let Some(event) = self.try_smooth_failback(telemetry.timestamp_ms) {
                return Ok(Some(event));
            }
        }
        self.refresh_roles();
        Ok(None)
    }

    pub fn register_bridge(&mut self, config: AsrcBridgeConfig) -> ClockBridgeResult<()> {
        config.validate()?;
        if self.bridges.contains_key(&config.bridge_id) {
            return Err(ClockBridgeError::DuplicateIdentifier(config.bridge_id));
        }
        let Some(src) = self.domains.get(&config.source_domain_id) else {
            return Err(ClockBridgeError::DomainNotFound(config.source_domain_id));
        };
        let Some(dst) = self.domains.get(&config.target_domain_id) else {
            return Err(ClockBridgeError::DomainNotFound(config.target_domain_id));
        };
        let ratio = src.config.sample_rate.ratio_to(dst.config.sample_rate);
        let id = config.bridge_id.clone();
        let fill = config.buffer.target_fill_frames;
        self.bridges.insert(
            id,
            AsrcBridgeRuntime {
                config,
                nominal_ratio: ratio,
                current_fill_frames: fill,
                tracked_ppm: 0.0,
                effective_ratio: ratio,
                underrun_slips: 0,
                overrun_slips: 0,
                alert_level: AsrcAlertLevel::Normal,
                last_alert_zh: None,
            },
        );
        self.refresh_roles();
        Ok(())
    }

    pub fn set_bridge_enabled(&mut self, bridge_id: &str, enabled: bool) -> ClockBridgeResult<()> {
        let Some(rt) = self.bridges.get_mut(bridge_id) else {
            return Err(ClockBridgeError::BridgeNotFound(bridge_id.to_string()));
        };
        rt.config.enabled = enabled;
        self.refresh_roles();
        Ok(())
    }

    pub fn reset_bridge_slips(&mut self, bridge_id: &str) -> ClockBridgeResult<()> {
        let Some(rt) = self.bridges.get_mut(bridge_id) else {
            return Err(ClockBridgeError::BridgeNotFound(bridge_id.to_string()));
        };
        rt.reset_slip_counters();
        Ok(())
    }

    pub fn step_bridge(
        &mut self,
        bridge_id: &str,
        update: AsrcFrameUpdate,
    ) -> ClockBridgeResult<AsrcAlertLevel> {
        let Some(rt) = self.bridges.get_mut(bridge_id) else {
            return Err(ClockBridgeError::BridgeNotFound(bridge_id.to_string()));
        };
        rt.apply_update(update)
    }

    pub fn build_health_report(&self, timestamp_ms: u64) -> SyncHealthReport {
        let loop_report = self.detect_clock_loops();
        let mut severity = HealthSeverity::Healthy;
        let mut findings = Vec::new();
        if loop_report.has_loop {
            let subj = loop_report.cycle_path.join("->");
            add_finding(
                &mut severity,
                &mut findings,
                HealthSeverity::Critical,
                "CLOCK_LOOP_DETECTED",
                &subj,
                loop_report.summary_zh.clone(),
            );
        }
        if self.active_master_id.is_none() {
            add_finding(
                &mut severity,
                &mut findings,
                HealthSeverity::Critical,
                "NO_ACTIVE_MASTER",
                "topology",
                "当前拓扑缺少有效主时钟".to_string(),
            );
        }
        let mut domains = Vec::with_capacity(self.domains.len());
        for node in self.domains.values() {
            domains.push(DomainHealthEntry {
                domain_id: node.config.domain_id.clone(),
                role: node.role,
                lock_state: node.lock_state,
                lock_loss_count: node.lock_loss_count,
            });
            if node.lock_state != ClockLockState::Locked {
                let d_sev = match node.lock_state {
                    ClockLockState::Acquiring | ClockLockState::Holdover => {
                        HealthSeverity::Degraded
                    }
                    _ => HealthSeverity::Critical,
                };
                let code = if d_sev == HealthSeverity::Critical {
                    "DOMAIN_UNLOCKED"
                } else {
                    "DOMAIN_SYNC_DEGRADED"
                };
                add_finding(
                    &mut severity,
                    &mut findings,
                    d_sev,
                    code,
                    &node.config.domain_id,
                    format!(
                        "时钟域 '{}' 处于{}状态",
                        node.config.domain_id,
                        node.lock_state.label_zh()
                    ),
                );
            }
        }
        let mut bridges = Vec::with_capacity(self.bridges.len());
        for rt in self.bridges.values() {
            bridges.push(BridgeHealthEntry {
                bridge_id: rt.config.bridge_id.clone(),
                tracked_ppm: rt.tracked_ppm,
                total_slips: rt.underrun_slips + rt.overrun_slips,
                alert_level: rt.alert_level,
            });
            if rt.alert_level != AsrcAlertLevel::Normal {
                let b_sev = if rt.alert_level == AsrcAlertLevel::Critical {
                    HealthSeverity::Critical
                } else {
                    HealthSeverity::Degraded
                };
                let code = if b_sev == HealthSeverity::Critical {
                    "ASRC_BRIDGE_CRITICAL"
                } else {
                    "ASRC_BRIDGE_WARNING"
                };
                let msg = match &rt.last_alert_zh {
                    Some(t) => t.clone(),
                    None => format!("桥接器 '{}' 告警", rt.config.bridge_id),
                };
                add_finding(
                    &mut severity,
                    &mut findings,
                    b_sev,
                    code,
                    &rt.config.bridge_id,
                    msg,
                );
            }
        }
        let master_desc = match &self.active_master_id {
            Some(id) => id.as_str(),
            None => "无",
        };
        let summary_zh = format!(
            "同步健康状态：{}；当前主时钟：{}；时钟域 {} 个，桥接器 {} 条，告警 {} 项",
            severity.label_zh(),
            master_desc,
            domains.len(),
            bridges.len(),
            findings.len()
        );
        SyncHealthReport {
            timestamp_ms,
            overall_severity: severity,
            active_master_id: self.active_master_id.clone(),
            standby_master_id: self.standby_master_id(),
            loop_report,
            domains,
            bridges,
            findings,
            summary_zh,
        }
    }

    fn update_node_lock_state(
        &mut self,
        domain_id: &str,
        t: ClockDomainSignalTelemetry,
        is_healthy: bool,
    ) -> (bool, bool) {
        let (mut entered_holdover, mut became_unlocked) = (false, false);
        let Some(node) = self.domains.get_mut(domain_id) else {
            return (false, false);
        };
        if is_healthy {
            node.consecutive_unhealthy_ticks = 0;
            node.consecutive_healthy_ticks = node.consecutive_healthy_ticks.saturating_add(1);
            node.holdover_since_ms = None;
            if node.lock_state != ClockLockState::Locked {
                node.lock_state =
                    if node.consecutive_healthy_ticks >= self.policy.failback_stability_ticks {
                        ClockLockState::Locked
                    } else {
                        ClockLockState::Acquiring
                    };
            }
            return (false, false);
        }
        node.consecutive_healthy_ticks = 0;
        node.consecutive_unhealthy_ticks = node.consecutive_unhealthy_ticks.saturating_add(1);
        if node.consecutive_unhealthy_ticks < self.policy.unlock_confirm_ticks {
            return (false, false);
        }
        if self.policy.mode == SwitchoverMode::GracefulHoldoverThenFailover {
            let since = match node.holdover_since_ms {
                Some(ts) => ts,
                None => {
                    node.holdover_since_ms = Some(t.timestamp_ms);
                    entered_holdover = true;
                    t.timestamp_ms
                }
            };
            if t.timestamp_ms.saturating_sub(since) < self.policy.holdover_grace_ms {
                if node.lock_state != ClockLockState::Holdover {
                    node.lock_state = ClockLockState::Holdover;
                    entered_holdover = true;
                }
                return (entered_holdover, false);
            }
        }
        if node.lock_state != ClockLockState::Unlocked {
            node.lock_state = ClockLockState::Unlocked;
            node.lock_loss_count = node.lock_loss_count.saturating_add(1);
            became_unlocked = true;
        }
        (entered_holdover, became_unlocked)
    }

    fn try_smooth_failback(&mut self, timestamp_ms: u64) -> Option<SwitchoverEvent> {
        if timestamp_ms.saturating_sub(self.last_switchover_ms) < self.policy.failback_min_dwell_ms
        {
            return None;
        }
        let ranked = self.ranked_eligible_masters();
        let best_id = ranked.first()?;
        if self.active_master_id.as_deref() == Some(best_id.as_str()) {
            return None;
        }
        if !self
            .domains
            .get(best_id)
            .is_some_and(|n| n.consecutive_healthy_ticks >= self.policy.failback_stability_ticks)
        {
            return None;
        }
        let prev = self.active_master_id.clone();
        self.active_master_id = Some(best_id.clone());
        self.last_switchover_ms = timestamp_ms;
        self.refresh_roles();
        let msg = format!(
            "时钟域 '{}' 恢复稳定，按 {:.2} ppm/s 平滑切回",
            best_id, self.policy.slew_rate_ppm_per_sec
        );
        Some(self.push_event(
            timestamp_ms,
            SwitchoverEventKind::SmoothFailback,
            prev,
            Some(best_id.clone()),
            msg,
        ))
    }

    fn push_event(
        &mut self,
        timestamp_ms: u64,
        kind: SwitchoverEventKind,
        from_master_id: Option<String>,
        to_master_id: Option<String>,
        reason_zh: String,
    ) -> SwitchoverEvent {
        let ev = SwitchoverEvent {
            timestamp_ms,
            kind,
            from_master_id,
            to_master_id,
            reason_zh,
        };
        self.event_log.push(ev.clone());
        ev
    }

    fn reference_links_map(&self) -> BTreeMap<String, Option<String>> {
        self.domains
            .iter()
            .map(|(k, v)| (k.clone(), v.reference_parent_id.clone()))
            .collect()
    }

    fn ranked_eligible_masters(&self) -> Vec<String> {
        let mut list: Vec<_> = self
            .domains
            .values()
            .filter(|n| n.config.allow_as_master && n.lock_state == ClockLockState::Locked)
            .map(|n| (n.election_rank_key(), n.config.domain_id.clone()))
            .collect();
        list.sort_by(|a, b| a.0.cmp(&b.0));
        list.into_iter().map(|(_, id)| id).collect()
    }

    fn refresh_roles(&mut self) {
        let mut bridged = BTreeSet::new();
        for rt in self.bridges.values() {
            if rt.config.enabled {
                bridged.insert(rt.config.source_domain_id.clone());
                bridged.insert(rt.config.target_domain_id.clone());
            }
        }
        let active = self.active_master_id.clone();
        let standby = self.standby_master_id();
        for (id, node) in &mut self.domains {
            node.role = if active.as_deref() == Some(id.as_str()) {
                ClockRole::Grandmaster
            } else if standby.as_deref() == Some(id.as_str()) {
                ClockRole::StandbyMaster
            } else if bridged.contains(id) {
                ClockRole::BoundaryBridge
            } else if node.reference_parent_id.is_some() {
                ClockRole::Slave
            } else {
                ClockRole::Isolated
            };
        }
    }
}

fn add_finding(
    overall: &mut HealthSeverity,
    findings: &mut Vec<DiagnosticFinding>,
    sev: HealthSeverity,
    code: &str,
    subj: &str,
    msg: String,
) {
    *overall = (*overall).max(sev);
    findings.push(DiagnosticFinding {
        severity: sev,
        code: code.to_string(),
        subject_id: subj.to_string(),
        message_zh: msg,
    });
}

fn find_cycle_in_links(links: &BTreeMap<String, Option<String>>) -> Option<Vec<String>> {
    let mut visited_all = BTreeSet::new();
    for start_id in links.keys() {
        if visited_all.contains(start_id) {
            continue;
        }
        let mut trail: Vec<String> = Vec::new();
        let mut idx: BTreeMap<String, usize> = BTreeMap::new();
        let mut cursor = Some(start_id.clone());
        while let Some(cur) = cursor {
            if let Some(&pos) = idx.get(&cur) {
                let mut cycle = trail[pos..].to_vec();
                cycle.push(cur);
                return Some(cycle);
            }
            if visited_all.contains(&cur) {
                break;
            }
            idx.insert(cur.clone(), trail.len());
            trail.push(cur.clone());
            cursor = links.get(&cur).and_then(|p| p.clone());
        }
        for node_id in trail {
            visited_all.insert(node_id);
        }
    }
    None
}

#[cfg(test)]
mod tests;
