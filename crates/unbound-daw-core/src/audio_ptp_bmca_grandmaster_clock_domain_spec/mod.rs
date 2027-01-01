use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_PTP_DOMAIN_NUMBER: u8 = 127;
const SLAVE_ONLY_CLOCK_CLASS: u8 = 255;
const RESERVED_CLOCK_ACCURACY: u8 = 0xFF;
const MIN_ANNOUNCE_INTERVAL_MS: u32 = 62;
const MAX_ANNOUNCE_INTERVAL_MS: u32 = 16_000;
const MIN_ANNOUNCE_RECEIPT_TIMEOUT: u8 = 2;
const MAX_ANNOUNCE_RECEIPT_TIMEOUT: u8 = 10;
const SUPPORTED_SAMPLE_RATES_HZ: [u32; 7] =
    [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 384_000];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtpDomainError {
    InvalidDomainNumber {
        domain: u8,
    },
    DomainMismatch {
        domain_target: u8,
        actual: u8,
        node_id: String,
    },
    EmptyNodeId,
    DuplicateNodeId {
        node_id: String,
    },
    DuplicateClockIdentity {
        identity_hex: String,
    },
    ReservedClockIdentity {
        identity_hex: String,
    },
    InvalidClockAccuracy {
        accuracy: u8,
    },
    InvalidSlaveOnlyClockClass {
        clock_class: u8,
    },
    InvalidAnnounceInterval {
        interval_ms: u32,
    },
    InvalidAnnounceReceiptTimeout {
        timeout: u8,
    },
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    ZeroPortCount {
        node_id: String,
    },
    NodeNotFound {
        node_id: String,
    },
    InvalidHysteresisPolicy {
        reason: String,
    },
    InvalidDriftConfig {
        reason: String,
    },
    InvalidTelemetry {
        reason: String,
    },
    InvalidPortTransition {
        node_id: String,
        from: PtpPortState,
        event: String,
    },
    TimestampRegression {
        previous_ms: u64,
        provided_ms: u64,
    },
}

impl fmt::Display for PtpDomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDomainNumber { domain } => {
                write!(
                    f,
                    "PTP 时钟域编号 {} 超出合法范围（必须位于 0..=127）",
                    domain
                )
            }
            Self::DomainMismatch {
                domain_target,
                actual,
                node_id,
            } => write!(
                f,
                "节点 {} 的时钟域编号 {} 与当前域 {} 不一致",
                node_id, actual, domain_target
            ),
            Self::EmptyNodeId => write!(f, "节点标识不能为空或仅包含空白字符"),
            Self::DuplicateNodeId { node_id } => {
                write!(f, "节点标识 {} 已注册，禁止重复注册", node_id)
            }
            Self::DuplicateClockIdentity { identity_hex } => {
                write!(f, "时钟标识 {} 在当前 PTP 域内冲突", identity_hex)
            }
            Self::ReservedClockIdentity { identity_hex } => {
                write!(
                    f,
                    "时钟标识 {} 为 IEEE 1588 保留值（全零或全 F）",
                    identity_hex
                )
            }
            Self::InvalidClockAccuracy { accuracy } => {
                write!(f, "时钟精度编码 0x{:02X} 为保留无效值", accuracy)
            }
            Self::InvalidSlaveOnlyClockClass { clock_class } => {
                write!(
                    f,
                    "仅从模式节点的时钟类别必须为 255，当前值为 {}",
                    clock_class
                )
            }
            Self::InvalidAnnounceInterval { interval_ms } => {
                write!(
                    f,
                    "Announce 周期 {} 毫秒超出音频 PTP 合法范围（62..=16000 毫秒）",
                    interval_ms
                )
            }
            Self::InvalidAnnounceReceiptTimeout { timeout } => {
                write!(
                    f,
                    "Announce 接收超时倍数 {} 超出合法范围（2..=10）",
                    timeout
                )
            }
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(f, "不支持的音频标称采样率 {} Hz", sample_rate_hz)
            }
            Self::ZeroPortCount { node_id } => {
                write!(f, "节点 {} 的 PTP 端口数量必须至少为 1", node_id)
            }
            Self::NodeNotFound { node_id } => {
                write!(f, "未在当前 PTP 时钟域中找到节点 {}", node_id)
            }
            Self::InvalidHysteresisPolicy { reason } => {
                write!(f, "BMCA 切换滞回策略配置无效：{}", reason)
            }
            Self::InvalidDriftConfig { reason } => {
                write!(f, "采样率漂移阈值配置无效：{}", reason)
            }
            Self::InvalidTelemetry { reason } => {
                write!(f, "采样率漂移遥测数据无效：{}", reason)
            }
            Self::InvalidPortTransition {
                node_id,
                from,
                event,
            } => write!(
                f,
                "节点 {} 无法从端口状态 {} 在事件 {} 下完成转移",
                node_id,
                from.zh_name(),
                event
            ),
            Self::TimestampRegression {
                previous_ms,
                provided_ms,
            } => write!(
                f,
                "时钟时间戳倒退：上次记录为 {} 毫秒，本次传入为 {} 毫秒",
                previous_ms, provided_ms
            ),
        }
    }
}

impl std::error::Error for PtpDomainError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockIdentity {
    bytes: [u8; 8],
}

impl ClockIdentity {
    pub fn new(bytes: [u8; 8]) -> Result<Self, PtpDomainError> {
        let candidate = Self { bytes };
        if bytes == [0u8; 8] || bytes == [0xFFu8; 8] {
            return Err(PtpDomainError::ReservedClockIdentity {
                identity_hex: candidate.to_hex_string(),
            });
        }
        Ok(candidate)
    }

    pub fn bytes(&self) -> [u8; 8] {
        self.bytes
    }

    pub fn to_hex_string(&self) -> String {
        format!(
            "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
            self.bytes[0],
            self.bytes[1],
            self.bytes[2],
            self.bytes[3],
            self.bytes[4],
            self.bytes[5],
            self.bytes[6],
            self.bytes[7]
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClockQuality {
    pub clock_class: u8,
    pub clock_accuracy: u8,
    pub offset_scaled_log_variance: u16,
}

impl ClockQuality {
    pub fn validate(&self) -> Result<(), PtpDomainError> {
        if self.clock_accuracy == RESERVED_CLOCK_ACCURACY {
            return Err(PtpDomainError::InvalidClockAccuracy {
                accuracy: self.clock_accuracy,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtpClockDataset {
    pub node_id: String,
    pub domain_number: u8,
    pub priority1: u8,
    pub clock_quality: ClockQuality,
    pub priority2: u8,
    pub clock_identity: ClockIdentity,
    pub steps_removed: u16,
    pub announce_interval_ms: u32,
    pub announce_receipt_timeout: u8,
    pub nominal_sample_rate_hz: u32,
    pub slave_only: bool,
    pub port_count: u16,
}

impl PtpClockDataset {
    pub fn validate(&self) -> Result<(), PtpDomainError> {
        if self.node_id.trim().is_empty() {
            return Err(PtpDomainError::EmptyNodeId);
        }
        if self.domain_number > MAX_PTP_DOMAIN_NUMBER {
            return Err(PtpDomainError::InvalidDomainNumber {
                domain: self.domain_number,
            });
        }
        let _ = ClockIdentity::new(self.clock_identity.bytes())?;
        self.clock_quality.validate()?;
        if self.slave_only && self.clock_quality.clock_class != SLAVE_ONLY_CLOCK_CLASS {
            return Err(PtpDomainError::InvalidSlaveOnlyClockClass {
                clock_class: self.clock_quality.clock_class,
            });
        }
        if self.announce_interval_ms < MIN_ANNOUNCE_INTERVAL_MS
            || self.announce_interval_ms > MAX_ANNOUNCE_INTERVAL_MS
        {
            return Err(PtpDomainError::InvalidAnnounceInterval {
                interval_ms: self.announce_interval_ms,
            });
        }
        if self.announce_receipt_timeout < MIN_ANNOUNCE_RECEIPT_TIMEOUT
            || self.announce_receipt_timeout > MAX_ANNOUNCE_RECEIPT_TIMEOUT
        {
            return Err(PtpDomainError::InvalidAnnounceReceiptTimeout {
                timeout: self.announce_receipt_timeout,
            });
        }
        if !SUPPORTED_SAMPLE_RATES_HZ.contains(&self.nominal_sample_rate_hz) {
            return Err(PtpDomainError::UnsupportedSampleRate {
                sample_rate_hz: self.nominal_sample_rate_hz,
            });
        }
        if self.port_count == 0 {
            return Err(PtpDomainError::ZeroPortCount {
                node_id: self.node_id.clone(),
            });
        }
        Ok(())
    }

    pub fn is_grandmaster_eligible(&self) -> bool {
        !self.slave_only && self.clock_quality.clock_class != SLAVE_ONLY_CLOCK_CLASS
    }

    pub fn announce_timeout_duration_ms(&self) -> u64 {
        u64::from(self.announce_interval_ms) * u64::from(self.announce_receipt_timeout)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BmcaComparisonField {
    Priority1,
    ClockClass,
    ClockAccuracy,
    OffsetScaledLogVariance,
    Priority2,
    ClockIdentity,
    StepsRemoved,
    Equal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BmcaDecision {
    pub ordering: Ordering,
    pub deciding_field: BmcaComparisonField,
}

pub fn compare_bmca_datasets(left: &PtpClockDataset, right: &PtpClockDataset) -> BmcaDecision {
    let checks: [(Ordering, BmcaComparisonField); 7] = [
        (
            left.priority1.cmp(&right.priority1),
            BmcaComparisonField::Priority1,
        ),
        (
            left.clock_quality
                .clock_class
                .cmp(&right.clock_quality.clock_class),
            BmcaComparisonField::ClockClass,
        ),
        (
            left.clock_quality
                .clock_accuracy
                .cmp(&right.clock_quality.clock_accuracy),
            BmcaComparisonField::ClockAccuracy,
        ),
        (
            left.clock_quality
                .offset_scaled_log_variance
                .cmp(&right.clock_quality.offset_scaled_log_variance),
            BmcaComparisonField::OffsetScaledLogVariance,
        ),
        (
            left.priority2.cmp(&right.priority2),
            BmcaComparisonField::Priority2,
        ),
        (
            left.clock_identity.cmp(&right.clock_identity),
            BmcaComparisonField::ClockIdentity,
        ),
        (
            left.steps_removed.cmp(&right.steps_removed),
            BmcaComparisonField::StepsRemoved,
        ),
    ];

    for (ord, field) in checks {
        if ord != Ordering::Equal {
            return BmcaDecision {
                ordering: ord,
                deciding_field: field,
            };
        }
    }

    BmcaDecision {
        ordering: Ordering::Equal,
        deciding_field: BmcaComparisonField::Equal,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PtpPortState {
    Master,
    Slave,
    Passive,
    Listening,
    Faulty,
}

impl PtpPortState {
    pub fn zh_name(self) -> &'static str {
        match self {
            Self::Master => "主时钟（Master）",
            Self::Slave => "从时钟（Slave）",
            Self::Passive => "被动冗余（Passive）",
            Self::Listening => "监听中（Listening）",
            Self::Faulty => "故障（Faulty）",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtpPortEvent {
    Initialize,
    QualifiedAsGrandmaster,
    QualifiedAsSlave,
    QualifiedAsPassive,
    AnnounceTimeout,
    FaultDetected { reason: String },
    FaultCleared,
    ForceListening,
}

impl PtpPortEvent {
    pub fn zh_label(&self) -> String {
        match self {
            Self::Initialize => "端口初始化".to_string(),
            Self::QualifiedAsGrandmaster => "当选最佳主时钟".to_string(),
            Self::QualifiedAsSlave => "同步为从时钟".to_string(),
            Self::QualifiedAsPassive => "切换为被动冗余".to_string(),
            Self::AnnounceTimeout => "Announce 接收超时".to_string(),
            Self::FaultDetected { reason } => format!("检测到故障（{}）", reason),
            Self::FaultCleared => "故障已恢复".to_string(),
            Self::ForceListening => "强制进入监听".to_string(),
        }
    }
}

pub fn validate_port_transition(
    node_id: &str,
    from: PtpPortState,
    event: &PtpPortEvent,
) -> Result<PtpPortState, PtpDomainError> {
    let next = match (from, event) {
        (_, PtpPortEvent::FaultDetected { .. }) => Some(PtpPortState::Faulty),
        (PtpPortState::Faulty, PtpPortEvent::FaultCleared) => Some(PtpPortState::Listening),
        (PtpPortState::Faulty, _) => None,
        (_, PtpPortEvent::Initialize) => Some(PtpPortState::Listening),
        (_, PtpPortEvent::ForceListening) => Some(PtpPortState::Listening),
        (PtpPortState::Listening, PtpPortEvent::QualifiedAsGrandmaster) => {
            Some(PtpPortState::Master)
        }
        (PtpPortState::Listening, PtpPortEvent::QualifiedAsSlave) => Some(PtpPortState::Slave),
        (PtpPortState::Listening, PtpPortEvent::QualifiedAsPassive) => Some(PtpPortState::Passive),
        (PtpPortState::Listening, PtpPortEvent::AnnounceTimeout) => Some(PtpPortState::Listening),
        (PtpPortState::Master, PtpPortEvent::QualifiedAsGrandmaster) => Some(PtpPortState::Master),
        (PtpPortState::Master, PtpPortEvent::QualifiedAsSlave) => Some(PtpPortState::Slave),
        (PtpPortState::Master, PtpPortEvent::QualifiedAsPassive) => Some(PtpPortState::Passive),
        (PtpPortState::Slave, PtpPortEvent::QualifiedAsGrandmaster) => Some(PtpPortState::Master),
        (PtpPortState::Slave, PtpPortEvent::QualifiedAsSlave) => Some(PtpPortState::Slave),
        (PtpPortState::Slave, PtpPortEvent::QualifiedAsPassive) => Some(PtpPortState::Passive),
        (PtpPortState::Slave, PtpPortEvent::AnnounceTimeout) => Some(PtpPortState::Listening),
        (PtpPortState::Passive, PtpPortEvent::QualifiedAsGrandmaster) => Some(PtpPortState::Master),
        (PtpPortState::Passive, PtpPortEvent::QualifiedAsSlave) => Some(PtpPortState::Slave),
        (PtpPortState::Passive, PtpPortEvent::QualifiedAsPassive) => Some(PtpPortState::Passive),
        (PtpPortState::Passive, PtpPortEvent::AnnounceTimeout) => Some(PtpPortState::Listening),
        (_, PtpPortEvent::FaultCleared) => None,
        (PtpPortState::Master, PtpPortEvent::AnnounceTimeout) => None,
    };

    match next {
        Some(target) => Ok(target),
        None => Err(PtpDomainError::InvalidPortTransition {
            node_id: node_id.to_string(),
            from,
            event: event.zh_label(),
        }),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtpPortTransitionRecord {
    pub node_id: String,
    pub from_state: PtpPortState,
    pub to_state: PtpPortState,
    pub event_label: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BmcaHysteresisPolicy {
    pub min_hold_duration_ms: u64,
    pub required_consecutive_wins: u32,
    pub flap_window_ms: u64,
    pub max_switches_in_window: u32,
    pub anti_flap_lock_duration_ms: u64,
    pub allow_fault_preemption_during_lock: bool,
}

impl Default for BmcaHysteresisPolicy {
    fn default() -> Self {
        Self {
            min_hold_duration_ms: 3_000,
            required_consecutive_wins: 2,
            flap_window_ms: 30_000,
            max_switches_in_window: 3,
            anti_flap_lock_duration_ms: 15_000,
            allow_fault_preemption_during_lock: true,
        }
    }
}

impl BmcaHysteresisPolicy {
    pub fn validate(&self) -> Result<(), PtpDomainError> {
        if self.required_consecutive_wins == 0 {
            return Err(PtpDomainError::InvalidHysteresisPolicy {
                reason: "连续胜出次数阈值必须大于 0".to_string(),
            });
        }
        if self.flap_window_ms == 0 {
            return Err(PtpDomainError::InvalidHysteresisPolicy {
                reason: "震荡统计时间窗口必须大于 0 毫秒".to_string(),
            });
        }
        if self.max_switches_in_window == 0 {
            return Err(PtpDomainError::InvalidHysteresisPolicy {
                reason: "窗口内允许的最大主时钟切换次数必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrandmasterSwitchOutcome {
    InitialElection {
        grandmaster_id: String,
    },
    Retained {
        grandmaster_id: String,
        reason: String,
    },
    PendingHysteresis {
        current_grandmaster_id: String,
        challenger_id: String,
        consecutive_wins: u32,
        required_wins: u32,
    },
    BlockedByHoldTimer {
        current_grandmaster_id: String,
        challenger_id: String,
        remaining_hold_ms: u64,
    },
    BlockedByAntiFlapLock {
        current_grandmaster_id: String,
        challenger_id: String,
        lock_until_ms: u64,
    },
    Switched {
        previous_grandmaster_id: String,
        new_grandmaster_id: String,
        deciding_field: BmcaComparisonField,
        forced_by_failover: bool,
    },
    NoEligibleGrandmaster,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftThresholdConfig {
    pub warn_drift_ppm: f64,
    pub critical_drift_ppm: f64,
    pub max_phase_offset_ns: i64,
    pub lock_settle_samples: u32,
}

impl Default for DriftThresholdConfig {
    fn default() -> Self {
        Self {
            warn_drift_ppm: 5.0,
            critical_drift_ppm: 20.0,
            max_phase_offset_ns: 1_000,
            lock_settle_samples: 3,
        }
    }
}

impl DriftThresholdConfig {
    pub fn validate(&self) -> Result<(), PtpDomainError> {
        if !self.warn_drift_ppm.is_finite() || self.warn_drift_ppm <= 0.0 {
            return Err(PtpDomainError::InvalidDriftConfig {
                reason: "漂移告警阈值（ppm）必须为大于 0 的有限实数".to_string(),
            });
        }
        if !self.critical_drift_ppm.is_finite() || self.critical_drift_ppm <= self.warn_drift_ppm {
            return Err(PtpDomainError::InvalidDriftConfig {
                reason: "漂移超限阈值（ppm）必须为有限实数且严格大于告警阈值".to_string(),
            });
        }
        if self.max_phase_offset_ns <= 0 {
            return Err(PtpDomainError::InvalidDriftConfig {
                reason: "最大相位偏差阈值（纳秒）必须大于 0".to_string(),
            });
        }
        if self.lock_settle_samples == 0 {
            return Err(PtpDomainError::InvalidDriftConfig {
                reason: "锁定稳定采样次数必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleRateLockState {
    Unlocked,
    Acquiring,
    Locked,
    DriftWarning,
    DriftExceeded,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftTelemetrySample {
    pub node_id: String,
    pub timestamp_ms: u64,
    pub measured_sample_rate_hz: f64,
    pub phase_offset_ns: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftObservationReport {
    pub node_id: String,
    pub nominal_sample_rate_hz: u32,
    pub measured_sample_rate_hz: f64,
    pub drift_ppm: f64,
    pub abs_drift_ppm: f64,
    pub phase_offset_ns: i64,
    pub lock_state: SampleRateLockState,
    pub consecutive_in_spec: u32,
}

#[derive(Debug, Clone, PartialEq)]
struct RegisteredClockNode {
    dataset: PtpClockDataset,
    port_state: PtpPortState,
    last_announce_seen_ms: u64,
    lock_state: SampleRateLockState,
    consecutive_in_spec: u32,
    last_drift_ppm: Option<f64>,
    last_phase_offset_ns: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockDomainAuditNode {
    pub node_id: String,
    pub clock_identity_hex: String,
    pub priority1: u8,
    pub clock_class: u8,
    pub priority2: u8,
    pub port_state: PtpPortState,
    pub nominal_sample_rate_hz: u32,
    pub lock_state: SampleRateLockState,
    pub last_drift_ppm: Option<f64>,
    pub last_phase_offset_ns: Option<i64>,
    pub last_announce_seen_ms: u64,
    pub grandmaster_eligible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockDomainTopologyAuditReport {
    pub domain_number: u8,
    pub audit_timestamp_ms: u64,
    pub grandmaster_id: Option<String>,
    pub grandmaster_identity_hex: Option<String>,
    pub total_nodes: usize,
    pub state_counts: BTreeMap<PtpPortState, usize>,
    pub locked_node_count: usize,
    pub drift_warning_nodes: Vec<String>,
    pub drift_exceeded_nodes: Vec<String>,
    pub faulty_nodes: Vec<String>,
    pub anti_flap_locked: bool,
    pub anti_flap_lock_until_ms: Option<u64>,
    pub switch_history_count: usize,
    pub bmca_ranking: Vec<String>,
    pub nodes: Vec<ClockDomainAuditNode>,
    pub audit_findings: Vec<String>,
    pub is_healthy: bool,
}

#[derive(Debug, Clone)]
pub struct PtpClockDomainCoordinator {
    domain_number: u8,
    hysteresis: BmcaHysteresisPolicy,
    drift_config: DriftThresholdConfig,
    nodes: BTreeMap<String, RegisteredClockNode>,
    identities: BTreeSet<ClockIdentity>,
    current_grandmaster: Option<String>,
    last_switch_ms: Option<u64>,
    pending_challenger: Option<(String, u32)>,
    switch_timestamps_ms: Vec<u64>,
    anti_flap_lock_until_ms: Option<u64>,
    last_clock_ms: u64,
    transition_log: Vec<PtpPortTransitionRecord>,
}

impl PtpClockDomainCoordinator {
    pub fn new(
        domain_number: u8,
        hysteresis: BmcaHysteresisPolicy,
        drift_config: DriftThresholdConfig,
    ) -> Result<Self, PtpDomainError> {
        if domain_number > MAX_PTP_DOMAIN_NUMBER {
            return Err(PtpDomainError::InvalidDomainNumber {
                domain: domain_number,
            });
        }
        hysteresis.validate()?;
        drift_config.validate()?;
        Ok(Self {
            domain_number,
            hysteresis,
            drift_config,
            nodes: BTreeMap::new(),
            identities: BTreeSet::new(),
            current_grandmaster: None,
            last_switch_ms: None,
            pending_challenger: None,
            switch_timestamps_ms: Vec::new(),
            anti_flap_lock_until_ms: None,
            last_clock_ms: 0,
            transition_log: Vec::new(),
        })
    }

    pub fn domain_number(&self) -> u8 {
        self.domain_number
    }

    pub fn current_grandmaster(&self) -> Option<&str> {
        self.current_grandmaster.as_deref()
    }

    pub fn transition_log(&self) -> &[PtpPortTransitionRecord] {
        &self.transition_log
    }

    pub fn register_node(
        &mut self,
        dataset: PtpClockDataset,
        now_ms: u64,
    ) -> Result<(), PtpDomainError> {
        self.check_monotonic_time(now_ms)?;
        dataset.validate()?;
        if dataset.domain_number != self.domain_number {
            return Err(PtpDomainError::DomainMismatch {
                domain_target: self.domain_number,
                actual: dataset.domain_number,
                node_id: dataset.node_id,
            });
        }
        if self.nodes.contains_key(&dataset.node_id) {
            return Err(PtpDomainError::DuplicateNodeId {
                node_id: dataset.node_id,
            });
        }
        if self.identities.contains(&dataset.clock_identity) {
            return Err(PtpDomainError::DuplicateClockIdentity {
                identity_hex: dataset.clock_identity.to_hex_string(),
            });
        }

        let node_id = dataset.node_id.clone();
        self.identities.insert(dataset.clock_identity);
        self.nodes.insert(
            node_id,
            RegisteredClockNode {
                dataset,
                port_state: PtpPortState::Listening,
                last_announce_seen_ms: now_ms,
                lock_state: SampleRateLockState::Unlocked,
                consecutive_in_spec: 0,
                last_drift_ppm: None,
                last_phase_offset_ns: None,
            },
        );
        Ok(())
    }

    pub fn record_announce(&mut self, node_id: &str, now_ms: u64) -> Result<(), PtpDomainError> {
        self.check_monotonic_time(now_ms)?;
        let node = match self.nodes.get_mut(node_id) {
            Some(entry) => entry,
            None => {
                return Err(PtpDomainError::NodeNotFound {
                    node_id: node_id.to_string(),
                });
            }
        };
        node.last_announce_seen_ms = now_ms;
        Ok(())
    }

    pub fn apply_port_event(
        &mut self,
        node_id: &str,
        event: PtpPortEvent,
        now_ms: u64,
    ) -> Result<PtpPortState, PtpDomainError> {
        self.check_monotonic_time(now_ms)?;
        let current_state = match self.nodes.get(node_id) {
            Some(entry) => entry.port_state,
            None => {
                return Err(PtpDomainError::NodeNotFound {
                    node_id: node_id.to_string(),
                });
            }
        };
        let next_state = validate_port_transition(node_id, current_state, &event)?;
        if let Some(entry) = self.nodes.get_mut(node_id) {
            entry.port_state = next_state;
            if matches!(event, PtpPortEvent::FaultCleared) {
                entry.last_announce_seen_ms = now_ms;
            }
            if next_state == PtpPortState::Faulty {
                entry.lock_state = SampleRateLockState::Unlocked;
                entry.consecutive_in_spec = 0;
            }
        }
        self.transition_log.push(PtpPortTransitionRecord {
            node_id: node_id.to_string(),
            from_state: current_state,
            to_state: next_state,
            event_label: event.zh_label(),
            timestamp_ms: now_ms,
        });
        Ok(next_state)
    }

    pub fn port_state(&self, node_id: &str) -> Result<PtpPortState, PtpDomainError> {
        match self.nodes.get(node_id) {
            Some(entry) => Ok(entry.port_state),
            None => Err(PtpDomainError::NodeNotFound {
                node_id: node_id.to_string(),
            }),
        }
    }

    pub fn run_bmca(&mut self, now_ms: u64) -> Result<GrandmasterSwitchOutcome, PtpDomainError> {
        self.check_monotonic_time(now_ms)?;
        let ranked = self.ranked_eligible_ids();
        let best_id = match ranked.first() {
            Some(id) => id.clone(),
            None => {
                self.current_grandmaster = None;
                self.pending_challenger = None;
                self.reconcile_port_roles(None, now_ms);
                return Ok(GrandmasterSwitchOutcome::NoEligibleGrandmaster);
            }
        };

        let current_gm_id = match &self.current_grandmaster {
            Some(id) => id.clone(),
            None => {
                self.current_grandmaster = Some(best_id.clone());
                self.last_switch_ms = Some(now_ms);
                self.pending_challenger = None;
                self.reconcile_port_roles(Some(&best_id), now_ms);
                return Ok(GrandmasterSwitchOutcome::InitialElection {
                    grandmaster_id: best_id,
                });
            }
        };

        let current_healthy_eligible = match self.nodes.get(&current_gm_id) {
            Some(node) => {
                node.port_state != PtpPortState::Faulty && node.dataset.is_grandmaster_eligible()
            }
            None => false,
        };

        if current_gm_id == best_id && current_healthy_eligible {
            self.pending_challenger = None;
            self.reconcile_port_roles(Some(&current_gm_id), now_ms);
            return Ok(GrandmasterSwitchOutcome::Retained {
                grandmaster_id: current_gm_id,
                reason: "当前最佳主时钟仍保持最优且健康".to_string(),
            });
        }

        if !current_healthy_eligible {
            if !self.hysteresis.allow_fault_preemption_during_lock
                && let Some(lock_until) = self.anti_flap_lock_until_ms
                && now_ms < lock_until
            {
                return Ok(GrandmasterSwitchOutcome::BlockedByAntiFlapLock {
                    current_grandmaster_id: current_gm_id,
                    challenger_id: best_id,
                    lock_until_ms: lock_until,
                });
            }
            let deciding_field = self.compare_ids(&best_id, &current_gm_id);
            self.commit_switch(best_id.clone(), now_ms);
            return Ok(GrandmasterSwitchOutcome::Switched {
                previous_grandmaster_id: current_gm_id,
                new_grandmaster_id: best_id,
                deciding_field,
                forced_by_failover: true,
            });
        }

        if let Some(lock_until) = self.anti_flap_lock_until_ms {
            if now_ms < lock_until {
                return Ok(GrandmasterSwitchOutcome::BlockedByAntiFlapLock {
                    current_grandmaster_id: current_gm_id,
                    challenger_id: best_id,
                    lock_until_ms: lock_until,
                });
            }
            self.anti_flap_lock_until_ms = None;
        }

        if let Some(last_switch) = self.last_switch_ms {
            let elapsed = now_ms.saturating_sub(last_switch);
            if elapsed < self.hysteresis.min_hold_duration_ms {
                return Ok(GrandmasterSwitchOutcome::BlockedByHoldTimer {
                    current_grandmaster_id: current_gm_id,
                    challenger_id: best_id,
                    remaining_hold_ms: self.hysteresis.min_hold_duration_ms - elapsed,
                });
            }
        }

        let wins = match &self.pending_challenger {
            Some((prev_id, count)) if prev_id == &best_id => count.saturating_add(1),
            _ => 1,
        };
        if wins < self.hysteresis.required_consecutive_wins {
            self.pending_challenger = Some((best_id.clone(), wins));
            return Ok(GrandmasterSwitchOutcome::PendingHysteresis {
                current_grandmaster_id: current_gm_id,
                challenger_id: best_id,
                consecutive_wins: wins,
                required_wins: self.hysteresis.required_consecutive_wins,
            });
        }

        let deciding_field = self.compare_ids(&best_id, &current_gm_id);
        self.commit_switch(best_id.clone(), now_ms);
        Ok(GrandmasterSwitchOutcome::Switched {
            previous_grandmaster_id: current_gm_id,
            new_grandmaster_id: best_id,
            deciding_field,
            forced_by_failover: false,
        })
    }

    pub fn evaluate_announce_timeouts(
        &mut self,
        now_ms: u64,
    ) -> Result<(Vec<String>, GrandmasterSwitchOutcome), PtpDomainError> {
        self.check_monotonic_time(now_ms)?;
        let mut timed_out_nodes = Vec::new();
        let current_gm = self.current_grandmaster.clone();

        let node_ids: Vec<String> = self.nodes.keys().cloned().collect();
        for node_id in node_ids {
            let is_expired = match self.nodes.get(&node_id) {
                Some(node) if node.port_state != PtpPortState::Faulty => {
                    let timeout_ms = node.dataset.announce_timeout_duration_ms();
                    now_ms.saturating_sub(node.last_announce_seen_ms) >= timeout_ms
                }
                _ => false,
            };
            if is_expired {
                timed_out_nodes.push(node_id.clone());
                let is_gm = current_gm.as_deref() == Some(node_id.as_str());
                if is_gm {
                    let _ = self.apply_port_event(
                        &node_id,
                        PtpPortEvent::FaultDetected {
                            reason: "主时钟 Announce 接收超时".to_string(),
                        },
                        now_ms,
                    )?;
                } else {
                    let state = self.port_state(&node_id)?;
                    if state == PtpPortState::Slave || state == PtpPortState::Passive {
                        let _ =
                            self.apply_port_event(&node_id, PtpPortEvent::AnnounceTimeout, now_ms)?;
                    }
                }
            }
        }

        if let Some(gm_id) = &current_gm
            && timed_out_nodes.contains(gm_id)
        {
            let slave_ids: Vec<String> = self
                .nodes
                .iter()
                .filter(|(id, node)| {
                    id.as_str() != gm_id.as_str() && node.port_state == PtpPortState::Slave
                })
                .map(|(id, _)| id.clone())
                .collect();
            for slave_id in slave_ids {
                let _ = self.apply_port_event(&slave_id, PtpPortEvent::AnnounceTimeout, now_ms)?;
            }
        }

        let outcome = self.run_bmca(now_ms)?;
        Ok((timed_out_nodes, outcome))
    }

    pub fn record_drift_telemetry(
        &mut self,
        sample: DriftTelemetrySample,
    ) -> Result<DriftObservationReport, PtpDomainError> {
        self.check_monotonic_time(sample.timestamp_ms)?;
        if !sample.measured_sample_rate_hz.is_finite() || sample.measured_sample_rate_hz <= 0.0 {
            return Err(PtpDomainError::InvalidTelemetry {
                reason: "实测采样率必须为大于 0 的有限实数".to_string(),
            });
        }
        let node = match self.nodes.get_mut(&sample.node_id) {
            Some(entry) => entry,
            None => {
                return Err(PtpDomainError::NodeNotFound {
                    node_id: sample.node_id,
                });
            }
        };

        let nominal = f64::from(node.dataset.nominal_sample_rate_hz);
        let drift_ppm = ((sample.measured_sample_rate_hz - nominal) / nominal) * 1_000_000.0;
        let abs_drift_ppm = drift_ppm.abs();
        let abs_phase_ns = sample.phase_offset_ns.saturating_abs();

        let next_state = if node.port_state == PtpPortState::Faulty {
            node.consecutive_in_spec = 0;
            SampleRateLockState::Unlocked
        } else if abs_drift_ppm >= self.drift_config.critical_drift_ppm
            || abs_phase_ns > self.drift_config.max_phase_offset_ns
        {
            node.consecutive_in_spec = 0;
            SampleRateLockState::DriftExceeded
        } else if abs_drift_ppm >= self.drift_config.warn_drift_ppm {
            node.consecutive_in_spec = 0;
            SampleRateLockState::DriftWarning
        } else {
            node.consecutive_in_spec = node.consecutive_in_spec.saturating_add(1);
            if node.consecutive_in_spec >= self.drift_config.lock_settle_samples {
                SampleRateLockState::Locked
            } else {
                SampleRateLockState::Acquiring
            }
        };

        node.lock_state = next_state;
        node.last_drift_ppm = Some(drift_ppm);
        node.last_phase_offset_ns = Some(sample.phase_offset_ns);

        Ok(DriftObservationReport {
            node_id: sample.node_id,
            nominal_sample_rate_hz: node.dataset.nominal_sample_rate_hz,
            measured_sample_rate_hz: sample.measured_sample_rate_hz,
            drift_ppm,
            abs_drift_ppm,
            phase_offset_ns: sample.phase_offset_ns,
            lock_state: next_state,
            consecutive_in_spec: node.consecutive_in_spec,
        })
    }

    pub fn build_topology_audit_report(
        &self,
        audit_timestamp_ms: u64,
    ) -> ClockDomainTopologyAuditReport {
        let mut state_counts: BTreeMap<PtpPortState, usize> = BTreeMap::new();
        let mut locked_node_count = 0usize;
        let mut drift_warning_nodes = Vec::new();
        let mut drift_exceeded_nodes = Vec::new();
        let mut faulty_nodes = Vec::new();
        let mut sample_rates: BTreeSet<u32> = BTreeSet::new();
        let mut audit_nodes = Vec::with_capacity(self.nodes.len());

        for (node_id, entry) in &self.nodes {
            *state_counts.entry(entry.port_state).or_insert(0) += 1;
            sample_rates.insert(entry.dataset.nominal_sample_rate_hz);
            match entry.lock_state {
                SampleRateLockState::Locked => locked_node_count += 1,
                SampleRateLockState::DriftWarning => drift_warning_nodes.push(node_id.clone()),
                SampleRateLockState::DriftExceeded => drift_exceeded_nodes.push(node_id.clone()),
                SampleRateLockState::Unlocked | SampleRateLockState::Acquiring => {}
            }
            if entry.port_state == PtpPortState::Faulty {
                faulty_nodes.push(node_id.clone());
            }
            audit_nodes.push(ClockDomainAuditNode {
                node_id: node_id.clone(),
                clock_identity_hex: entry.dataset.clock_identity.to_hex_string(),
                priority1: entry.dataset.priority1,
                clock_class: entry.dataset.clock_quality.clock_class,
                priority2: entry.dataset.priority2,
                port_state: entry.port_state,
                nominal_sample_rate_hz: entry.dataset.nominal_sample_rate_hz,
                lock_state: entry.lock_state,
                last_drift_ppm: entry.last_drift_ppm,
                last_phase_offset_ns: entry.last_phase_offset_ns,
                last_announce_seen_ms: entry.last_announce_seen_ms,
                grandmaster_eligible: entry.dataset.is_grandmaster_eligible(),
            });
        }

        let grandmaster_identity_hex = self
            .current_grandmaster
            .as_ref()
            .and_then(|gm_id| self.nodes.get(gm_id))
            .map(|entry| entry.dataset.clock_identity.to_hex_string());

        let anti_flap_locked = match self.anti_flap_lock_until_ms {
            Some(lock_until) => audit_timestamp_ms < lock_until,
            None => false,
        };

        let mut audit_findings = Vec::new();
        if self.current_grandmaster.is_none() {
            audit_findings.push("当前 PTP 时钟域不存在活跃的最佳主时钟（Grandmaster）".to_string());
        }
        if sample_rates.len() > 1 {
            audit_findings.push(format!(
                "检测到时钟域内存在 {} 种不同的标称采样率，音频同步存在跨采样率风险",
                sample_rates.len()
            ));
        }
        if !faulty_nodes.is_empty() {
            audit_findings.push(format!(
                "存在 {} 个处于故障状态的端口节点",
                faulty_nodes.len()
            ));
        }
        if !drift_exceeded_nodes.is_empty() {
            audit_findings.push(format!(
                "存在 {} 个节点采样率漂移或相位偏差超过临界阈值",
                drift_exceeded_nodes.len()
            ));
        }
        if !drift_warning_nodes.is_empty() {
            audit_findings.push(format!(
                "存在 {} 个节点处于采样率漂移告警状态",
                drift_warning_nodes.len()
            ));
        }
        if anti_flap_locked {
            audit_findings.push("BMCA 防震荡锁定处于生效状态，非故障主时钟抢占已暂缓".to_string());
        }

        let is_healthy = self.current_grandmaster.is_some()
            && faulty_nodes.is_empty()
            && drift_exceeded_nodes.is_empty()
            && sample_rates.len() <= 1;

        ClockDomainTopologyAuditReport {
            domain_number: self.domain_number,
            audit_timestamp_ms,
            grandmaster_id: self.current_grandmaster.clone(),
            grandmaster_identity_hex,
            total_nodes: self.nodes.len(),
            state_counts,
            locked_node_count,
            drift_warning_nodes,
            drift_exceeded_nodes,
            faulty_nodes,
            anti_flap_locked,
            anti_flap_lock_until_ms: self.anti_flap_lock_until_ms,
            switch_history_count: self.switch_timestamps_ms.len(),
            bmca_ranking: self.ranked_eligible_ids(),
            nodes: audit_nodes,
            audit_findings,
            is_healthy,
        }
    }

    fn check_monotonic_time(&mut self, now_ms: u64) -> Result<(), PtpDomainError> {
        if now_ms < self.last_clock_ms {
            return Err(PtpDomainError::TimestampRegression {
                previous_ms: self.last_clock_ms,
                provided_ms: now_ms,
            });
        }
        self.last_clock_ms = now_ms;
        Ok(())
    }

    fn ranked_eligible_ids(&self) -> Vec<String> {
        let mut eligible: Vec<(&String, &PtpClockDataset)> = self
            .nodes
            .iter()
            .filter(|(_, entry)| {
                entry.port_state != PtpPortState::Faulty && entry.dataset.is_grandmaster_eligible()
            })
            .map(|(id, entry)| (id, &entry.dataset))
            .collect();

        eligible.sort_by(|(id_a, ds_a), (id_b, ds_b)| {
            let decision = compare_bmca_datasets(ds_a, ds_b);
            if decision.ordering != Ordering::Equal {
                decision.ordering
            } else {
                id_a.cmp(id_b)
            }
        });

        eligible.into_iter().map(|(id, _)| id.clone()).collect()
    }

    fn compare_ids(&self, left_id: &str, right_id: &str) -> BmcaComparisonField {
        match (self.nodes.get(left_id), self.nodes.get(right_id)) {
            (Some(left), Some(right)) => {
                compare_bmca_datasets(&left.dataset, &right.dataset).deciding_field
            }
            _ => BmcaComparisonField::Equal,
        }
    }

    fn commit_switch(&mut self, new_gm_id: String, now_ms: u64) {
        self.current_grandmaster = Some(new_gm_id.clone());
        self.last_switch_ms = Some(now_ms);
        self.pending_challenger = None;
        self.switch_timestamps_ms.push(now_ms);
        let window_start = now_ms.saturating_sub(self.hysteresis.flap_window_ms);
        let recent_switches = self
            .switch_timestamps_ms
            .iter()
            .filter(|&&ts| ts >= window_start)
            .count();
        if recent_switches >= self.hysteresis.max_switches_in_window as usize {
            self.anti_flap_lock_until_ms =
                Some(now_ms.saturating_add(self.hysteresis.anti_flap_lock_duration_ms));
        }
        self.reconcile_port_roles(Some(&new_gm_id), now_ms);
    }

    fn reconcile_port_roles(&mut self, gm_id: Option<&str>, now_ms: u64) {
        let node_ids: Vec<String> = self.nodes.keys().cloned().collect();
        for node_id in node_ids {
            let (current_state, port_count, is_gm) = match self.nodes.get(&node_id) {
                Some(entry) => (
                    entry.port_state,
                    entry.dataset.port_count,
                    gm_id == Some(node_id.as_str()),
                ),
                None => continue,
            };
            if current_state == PtpPortState::Faulty {
                continue;
            }

            let target_event = match gm_id {
                None => {
                    if current_state != PtpPortState::Listening {
                        Some(PtpPortEvent::ForceListening)
                    } else {
                        None
                    }
                }
                Some(_) if is_gm => {
                    if current_state != PtpPortState::Master {
                        Some(PtpPortEvent::QualifiedAsGrandmaster)
                    } else {
                        None
                    }
                }
                Some(_) => {
                    if port_count > 1 && current_state == PtpPortState::Passive {
                        None
                    } else if current_state != PtpPortState::Slave {
                        Some(PtpPortEvent::QualifiedAsSlave)
                    } else {
                        None
                    }
                }
            };

            if let Some(event) = target_event
                && let Ok(next_state) = validate_port_transition(&node_id, current_state, &event)
                && let Some(entry) = self.nodes.get_mut(&node_id)
            {
                entry.port_state = next_state;
                self.transition_log.push(PtpPortTransitionRecord {
                    node_id,
                    from_state: current_state,
                    to_state: next_state,
                    event_label: event.zh_label(),
                    timestamp_ms: now_ms,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
