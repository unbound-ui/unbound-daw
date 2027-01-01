use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const NANOS_PER_SEC: u64 = 1_000_000_000;
const NANOS_PER_SEC_I128: i128 = 1_000_000_000;
const MIN_LOG_ANNOUNCE_INTERVAL: i8 = -7;
const MAX_LOG_ANNOUNCE_INTERVAL: i8 = 4;
const MIN_ANNOUNCE_RECEIPT_TIMEOUT: u8 = 2;
const MAX_ANNOUNCE_RECEIPT_TIMEOUT: u8 = 10;
const MAX_VALID_DOMAIN: u8 = 127;
const MAX_VALID_PORT_NUMBER: u16 = 0xFFFE;
const DEFAULT_MAX_STEPS_REMOVED: u16 = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PtpErrorKind {
    InvalidDomainNumber,
    InvalidPortNumber,
    InvalidClockIdentity,
    InvalidClockQuality,
    InvalidStepsRemoved,
    InvalidLogAnnounceInterval,
    InvalidAnnounceReceiptTimeout,
    InvalidTimestampSequence,
    InvalidDelaySample,
    TopologyLoopDetected,
    InvalidStateTransition,
    EmptyDataset,
    DuplicatePortIdentity,
    InvalidFilterConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtpError {
    pub kind: PtpErrorKind,
    pub message: String,
}

impl PtpError {
    pub fn new(kind: PtpErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for PtpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for PtpError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaPtpProfile {
    Aes67,
    Dante,
    Ravenna,
    SmpteSt2059,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileSpec {
    pub profile: MediaPtpProfile,
    pub default_domain: u8,
    pub log_announce_interval: i8,
    pub announce_receipt_timeout: u8,
    pub log_sync_interval: i8,
    pub max_steps_removed: u16,
}

pub fn profile_spec(profile: MediaPtpProfile) -> ProfileSpec {
    match profile {
        MediaPtpProfile::Aes67 => ProfileSpec {
            profile,
            default_domain: 0,
            log_announce_interval: 1,
            announce_receipt_timeout: 3,
            log_sync_interval: -3,
            max_steps_removed: DEFAULT_MAX_STEPS_REMOVED,
        },
        MediaPtpProfile::Dante => ProfileSpec {
            profile,
            default_domain: 0,
            log_announce_interval: 0,
            announce_receipt_timeout: 3,
            log_sync_interval: -2,
            max_steps_removed: DEFAULT_MAX_STEPS_REMOVED,
        },
        MediaPtpProfile::Ravenna => ProfileSpec {
            profile,
            default_domain: 0,
            log_announce_interval: 1,
            announce_receipt_timeout: 3,
            log_sync_interval: -3,
            max_steps_removed: DEFAULT_MAX_STEPS_REMOVED,
        },
        MediaPtpProfile::SmpteSt2059 => ProfileSpec {
            profile,
            default_domain: 127,
            log_announce_interval: -2,
            announce_receipt_timeout: 3,
            log_sync_interval: -3,
            max_steps_removed: DEFAULT_MAX_STEPS_REMOVED,
        },
        MediaPtpProfile::Custom => ProfileSpec {
            profile,
            default_domain: 0,
            log_announce_interval: 0,
            announce_receipt_timeout: 3,
            log_sync_interval: -3,
            max_steps_removed: DEFAULT_MAX_STEPS_REMOVED,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClockIdentity([u8; 8]);

impl ClockIdentity {
    pub fn new(bytes: [u8; 8]) -> Result<Self, PtpError> {
        if bytes == [0u8; 8] || bytes == [0xFFu8; 8] {
            return Err(PtpError::new(
                PtpErrorKind::InvalidClockIdentity,
                "时钟标识不能为全零或全 FF 保留值",
            ));
        }
        Ok(Self(bytes))
    }

    pub fn from_eui48(mac: [u8; 6]) -> Result<Self, PtpError> {
        if mac == [0u8; 6] || mac == [0xFFu8; 6] {
            return Err(PtpError::new(
                PtpErrorKind::InvalidClockIdentity,
                "用于派生时钟标识的以太网地址不能为全零或广播地址",
            ));
        }
        let bytes = [mac[0], mac[1], mac[2], 0xFF, 0xFE, mac[3], mac[4], mac[5]];
        Self::new(bytes)
    }

    pub fn as_bytes(&self) -> [u8; 8] {
        self.0
    }

    pub fn is_valid(&self) -> bool {
        self.0 != [0u8; 8] && self.0 != [0xFFu8; 8]
    }
}

impl fmt::Display for ClockIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            self.0[0], self.0[1], self.0[2], self.0[3], self.0[4], self.0[5], self.0[6], self.0[7]
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PortIdentity {
    pub clock_identity: ClockIdentity,
    pub port_number: u16,
}

impl PortIdentity {
    pub fn new(clock_identity: ClockIdentity, port_number: u16) -> Result<Self, PtpError> {
        if !clock_identity.is_valid() {
            return Err(PtpError::new(
                PtpErrorKind::InvalidClockIdentity,
                "端口身份中的时钟标识无效",
            ));
        }
        if port_number == 0 || port_number > MAX_VALID_PORT_NUMBER {
            return Err(PtpError::new(
                PtpErrorKind::InvalidPortNumber,
                format!("端口号 {} 超出有效范围 1..=65534", port_number),
            ));
        }
        Ok(Self {
            clock_identity,
            port_number,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClockQuality {
    pub clock_class: u8,
    pub clock_accuracy: u8,
    pub offset_scaled_log_variance: u16,
}

impl ClockQuality {
    pub fn new(
        clock_class: u8,
        clock_accuracy: u8,
        offset_scaled_log_variance: u16,
    ) -> Result<Self, PtpError> {
        if clock_class == 0 {
            return Err(PtpError::new(
                PtpErrorKind::InvalidClockQuality,
                "时钟等级 0 为保留值，不可用于有效声明",
            ));
        }
        if clock_accuracy < 0x20 || (clock_accuracy > 0x31 && clock_accuracy != 0xFE) {
            return Err(PtpError::new(
                PtpErrorKind::InvalidClockQuality,
                format!("时钟精度编码 0x{:02X} 不在标准有效范围内", clock_accuracy),
            ));
        }
        Ok(Self {
            clock_class,
            clock_accuracy,
            offset_scaled_log_variance,
        })
    }

    pub fn is_slave_only(&self) -> bool {
        self.clock_class == 255
    }

    pub fn is_primary_reference(&self) -> bool {
        self.clock_class == 6 || self.clock_class == 7
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnounceDataset {
    pub domain_number: u8,
    pub grandmaster_priority1: u8,
    pub grandmaster_clock_quality: ClockQuality,
    pub grandmaster_priority2: u8,
    pub grandmaster_identity: ClockIdentity,
    pub steps_removed: u16,
    pub sender_port_identity: PortIdentity,
    pub receiver_port_identity: PortIdentity,
    pub local_clock_identity: ClockIdentity,
    pub log_announce_interval: i8,
    pub announce_receipt_timeout: u8,
}

impl AnnounceDataset {
    pub fn validate(&self) -> Result<(), PtpError> {
        if self.domain_number > MAX_VALID_DOMAIN {
            return Err(PtpError::new(
                PtpErrorKind::InvalidDomainNumber,
                format!("域编号 {} 超出有效范围 0..=127", self.domain_number),
            ));
        }
        if !self.grandmaster_identity.is_valid() || !self.local_clock_identity.is_valid() {
            return Err(PtpError::new(
                PtpErrorKind::InvalidClockIdentity,
                "声明数据集包含无效的时钟标识",
            ));
        }
        let _ = ClockQuality::new(
            self.grandmaster_clock_quality.clock_class,
            self.grandmaster_clock_quality.clock_accuracy,
            self.grandmaster_clock_quality.offset_scaled_log_variance,
        )?;
        let _ = PortIdentity::new(
            self.sender_port_identity.clock_identity,
            self.sender_port_identity.port_number,
        )?;
        let _ = PortIdentity::new(
            self.receiver_port_identity.clock_identity,
            self.receiver_port_identity.port_number,
        )?;
        let _ = compute_announce_receipt_timeout_ns(
            self.log_announce_interval,
            self.announce_receipt_timeout,
        )?;
        if self.steps_removed > DEFAULT_MAX_STEPS_REMOVED {
            return Err(PtpError::new(
                PtpErrorKind::InvalidStepsRemoved,
                format!(
                    "跳数 {} 超过上限 {}",
                    self.steps_removed, DEFAULT_MAX_STEPS_REMOVED
                ),
            ));
        }
        Ok(())
    }

    pub fn has_topology_loop(&self) -> bool {
        if self.steps_removed > 0 && self.grandmaster_identity == self.local_clock_identity {
            return true;
        }
        if self.steps_removed > 0
            && self.sender_port_identity.clock_identity
                == self.receiver_port_identity.clock_identity
            && self.sender_port_identity.port_number == self.receiver_port_identity.port_number
        {
            return true;
        }
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonDecision {
    ABetterThanB,
    BBetterThanA,
    ABetterByTopology,
    BBetterByTopology,
    Equal,
    Error1,
    Error2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BmcaReason {
    Priority1,
    ClockClass,
    ClockAccuracy,
    OffsetScaledLogVariance,
    Priority2,
    GrandmasterIdentity,
    StepsRemoved,
    SenderPortIdentity,
    ReceiverPortIdentity,
    TopologyError1,
    TopologyError2,
    Identical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BmcaComparisonResult {
    pub decision: ComparisonDecision,
    pub reason: BmcaReason,
}

pub fn compare_datasets(
    a: &AnnounceDataset,
    b: &AnnounceDataset,
) -> Result<BmcaComparisonResult, PtpError> {
    a.validate()?;
    b.validate()?;
    if a.domain_number != b.domain_number {
        return Err(PtpError::new(
            PtpErrorKind::InvalidDomainNumber,
            format!(
                "无法比较不同域的数据集：域 {} 与域 {}",
                a.domain_number, b.domain_number
            ),
        ));
    }

    if a.grandmaster_identity != b.grandmaster_identity {
        if a.grandmaster_priority1 != b.grandmaster_priority1 {
            return Ok(BmcaComparisonResult {
                decision: if a.grandmaster_priority1 < b.grandmaster_priority1 {
                    ComparisonDecision::ABetterThanB
                } else {
                    ComparisonDecision::BBetterThanA
                },
                reason: BmcaReason::Priority1,
            });
        }
        if a.grandmaster_clock_quality.clock_class != b.grandmaster_clock_quality.clock_class {
            return Ok(BmcaComparisonResult {
                decision: if a.grandmaster_clock_quality.clock_class
                    < b.grandmaster_clock_quality.clock_class
                {
                    ComparisonDecision::ABetterThanB
                } else {
                    ComparisonDecision::BBetterThanA
                },
                reason: BmcaReason::ClockClass,
            });
        }
        if a.grandmaster_clock_quality.clock_accuracy != b.grandmaster_clock_quality.clock_accuracy
        {
            return Ok(BmcaComparisonResult {
                decision: if a.grandmaster_clock_quality.clock_accuracy
                    < b.grandmaster_clock_quality.clock_accuracy
                {
                    ComparisonDecision::ABetterThanB
                } else {
                    ComparisonDecision::BBetterThanA
                },
                reason: BmcaReason::ClockAccuracy,
            });
        }
        if a.grandmaster_clock_quality.offset_scaled_log_variance
            != b.grandmaster_clock_quality.offset_scaled_log_variance
        {
            return Ok(BmcaComparisonResult {
                decision: if a.grandmaster_clock_quality.offset_scaled_log_variance
                    < b.grandmaster_clock_quality.offset_scaled_log_variance
                {
                    ComparisonDecision::ABetterThanB
                } else {
                    ComparisonDecision::BBetterThanA
                },
                reason: BmcaReason::OffsetScaledLogVariance,
            });
        }
        if a.grandmaster_priority2 != b.grandmaster_priority2 {
            return Ok(BmcaComparisonResult {
                decision: if a.grandmaster_priority2 < b.grandmaster_priority2 {
                    ComparisonDecision::ABetterThanB
                } else {
                    ComparisonDecision::BBetterThanA
                },
                reason: BmcaReason::Priority2,
            });
        }
        return Ok(BmcaComparisonResult {
            decision: if a.grandmaster_identity < b.grandmaster_identity {
                ComparisonDecision::ABetterThanB
            } else {
                ComparisonDecision::BBetterThanA
            },
            reason: BmcaReason::GrandmasterIdentity,
        });
    }

    let a_plus_one = u32::from(a.steps_removed) + 1;
    let b_plus_one = u32::from(b.steps_removed) + 1;
    let a_steps = u32::from(a.steps_removed);
    let b_steps = u32::from(b.steps_removed);

    if a_plus_one < b_steps {
        return Ok(BmcaComparisonResult {
            decision: ComparisonDecision::ABetterByTopology,
            reason: BmcaReason::StepsRemoved,
        });
    }
    if b_plus_one < a_steps {
        return Ok(BmcaComparisonResult {
            decision: ComparisonDecision::BBetterByTopology,
            reason: BmcaReason::StepsRemoved,
        });
    }
    if a_plus_one == b_steps {
        return Ok(compare_single_step_topology(
            a.sender_port_identity,
            a.receiver_port_identity,
            true,
        ));
    }
    if b_plus_one == a_steps {
        return Ok(compare_single_step_topology(
            b.sender_port_identity,
            b.receiver_port_identity,
            false,
        ));
    }

    if a.sender_port_identity < b.sender_port_identity {
        return Ok(BmcaComparisonResult {
            decision: ComparisonDecision::ABetterByTopology,
            reason: BmcaReason::SenderPortIdentity,
        });
    }
    if a.sender_port_identity > b.sender_port_identity {
        return Ok(BmcaComparisonResult {
            decision: ComparisonDecision::BBetterByTopology,
            reason: BmcaReason::SenderPortIdentity,
        });
    }
    if a.receiver_port_identity < b.receiver_port_identity {
        return Ok(BmcaComparisonResult {
            decision: ComparisonDecision::ABetterByTopology,
            reason: BmcaReason::ReceiverPortIdentity,
        });
    }
    if a.receiver_port_identity > b.receiver_port_identity {
        return Ok(BmcaComparisonResult {
            decision: ComparisonDecision::BBetterByTopology,
            reason: BmcaReason::ReceiverPortIdentity,
        });
    }

    Ok(BmcaComparisonResult {
        decision: ComparisonDecision::Error2,
        reason: BmcaReason::TopologyError2,
    })
}

fn compare_single_step_topology(
    sender: PortIdentity,
    receiver: PortIdentity,
    a_is_closer: bool,
) -> BmcaComparisonResult {
    if receiver < sender {
        return BmcaComparisonResult {
            decision: if a_is_closer {
                ComparisonDecision::ABetterByTopology
            } else {
                ComparisonDecision::BBetterByTopology
            },
            reason: BmcaReason::ReceiverPortIdentity,
        };
    }
    if receiver > sender {
        return BmcaComparisonResult {
            decision: ComparisonDecision::Error1,
            reason: BmcaReason::TopologyError1,
        };
    }
    BmcaComparisonResult {
        decision: ComparisonDecision::Error2,
        reason: BmcaReason::TopologyError2,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BmcaElectionTrace {
    pub winner_index: Option<usize>,
    pub winner_port: Option<PortIdentity>,
    pub excluded_ports: BTreeMap<PortIdentity, String>,
    pub comparisons: usize,
}

pub fn select_best_dataset(
    candidates: &[AnnounceDataset],
    max_steps_removed: u16,
) -> Result<BmcaElectionTrace, PtpError> {
    if candidates.is_empty() {
        return Err(PtpError::new(
            PtpErrorKind::EmptyDataset,
            "选举候选数据集列表为空",
        ));
    }

    let mut seen_ports = BTreeSet::new();
    let mut excluded_ports = BTreeMap::new();
    let mut best_index: Option<usize> = None;
    let mut comparisons = 0usize;

    for (idx, item) in candidates.iter().enumerate() {
        item.validate()?;
        if !seen_ports.insert(item.receiver_port_identity) {
            return Err(PtpError::new(
                PtpErrorKind::DuplicatePortIdentity,
                format!(
                    "候选数据集存在重复接收端口身份 {}:{}",
                    item.receiver_port_identity.clock_identity,
                    item.receiver_port_identity.port_number
                ),
            ));
        }
        if item.has_topology_loop() {
            excluded_ports.insert(
                item.receiver_port_identity,
                "检测到拓扑环路，已排除出候选集合".to_string(),
            );
            continue;
        }
        if item.steps_removed >= max_steps_removed {
            excluded_ports.insert(
                item.receiver_port_identity,
                format!(
                    "跳数 {} 达到或超过上限 {}，已排除",
                    item.steps_removed, max_steps_removed
                ),
            );
            continue;
        }

        match best_index {
            None => best_index = Some(idx),
            Some(current_best) => {
                comparisons += 1;
                let res = compare_datasets(item, &candidates[current_best])?;
                match res.decision {
                    ComparisonDecision::ABetterThanB | ComparisonDecision::ABetterByTopology => {
                        best_index = Some(idx);
                    }
                    ComparisonDecision::Error1 | ComparisonDecision::Error2 => {
                        excluded_ports.insert(
                            item.receiver_port_identity,
                            "拓扑比较返回异常裁决，已隔离该候选端口".to_string(),
                        );
                    }
                    ComparisonDecision::BBetterThanA
                    | ComparisonDecision::BBetterByTopology
                    | ComparisonDecision::Equal => {}
                }
            }
        }
    }

    let winner_port = best_index.map(|i| candidates[i].receiver_port_identity);
    Ok(BmcaElectionTrace {
        winner_index: best_index,
        winner_port,
        excluded_ports,
        comparisons,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortState {
    Initializing,
    Faulty,
    Disabled,
    Listening,
    PreMaster,
    Master,
    Passive,
    Uncalibrated,
    Slave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateDecision {
    M1,
    M2,
    M3,
    P1,
    P2,
    S1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortEvent {
    Powerup,
    InitializeComplete,
    FaultDetected,
    FaultCleared,
    Disable,
    Enable,
    AnnounceReceiptTimeout,
    QualificationTimeout,
    MasterClockSelected,
    SynchronizationFault,
    Decision(StateDecision),
}

pub fn transition_port_state(current: PortState, event: PortEvent) -> Result<PortState, PtpError> {
    if matches!(event, PortEvent::Disable) {
        return Ok(PortState::Disabled);
    }
    if matches!(event, PortEvent::FaultDetected) && current != PortState::Disabled {
        return Ok(PortState::Faulty);
    }

    match (current, event) {
        (PortState::Initializing, PortEvent::InitializeComplete) => Ok(PortState::Listening),
        (PortState::Faulty, PortEvent::FaultCleared) => Ok(PortState::Initializing),
        (PortState::Disabled, PortEvent::Enable) => Ok(PortState::Initializing),
        (PortState::Listening, PortEvent::AnnounceReceiptTimeout) => Ok(PortState::Master),
        (PortState::Listening, PortEvent::Decision(decision)) => Ok(match decision {
            StateDecision::M1 | StateDecision::M2 | StateDecision::M3 => PortState::PreMaster,
            StateDecision::P1 | StateDecision::P2 => PortState::Passive,
            StateDecision::S1 => PortState::Uncalibrated,
        }),
        (PortState::PreMaster, PortEvent::QualificationTimeout) => Ok(PortState::Master),
        (PortState::PreMaster, PortEvent::Decision(decision)) => Ok(match decision {
            StateDecision::M1 | StateDecision::M2 | StateDecision::M3 => PortState::PreMaster,
            StateDecision::P1 | StateDecision::P2 => PortState::Passive,
            StateDecision::S1 => PortState::Uncalibrated,
        }),
        (PortState::Master, PortEvent::Decision(decision)) => Ok(match decision {
            StateDecision::M1 | StateDecision::M2 | StateDecision::M3 => PortState::Master,
            StateDecision::P1 | StateDecision::P2 => PortState::Passive,
            StateDecision::S1 => PortState::Uncalibrated,
        }),
        (PortState::Passive, PortEvent::AnnounceReceiptTimeout) => Ok(PortState::Master),
        (PortState::Passive, PortEvent::Decision(decision)) => Ok(match decision {
            StateDecision::M1 | StateDecision::M2 | StateDecision::M3 => PortState::PreMaster,
            StateDecision::P1 | StateDecision::P2 => PortState::Passive,
            StateDecision::S1 => PortState::Uncalibrated,
        }),
        (PortState::Uncalibrated, PortEvent::MasterClockSelected) => Ok(PortState::Slave),
        (PortState::Uncalibrated, PortEvent::AnnounceReceiptTimeout) => Ok(PortState::Master),
        (PortState::Uncalibrated, PortEvent::Decision(decision)) => Ok(match decision {
            StateDecision::M1 | StateDecision::M2 | StateDecision::M3 => PortState::PreMaster,
            StateDecision::P1 | StateDecision::P2 => PortState::Passive,
            StateDecision::S1 => PortState::Uncalibrated,
        }),
        (PortState::Slave, PortEvent::SynchronizationFault) => Ok(PortState::Uncalibrated),
        (PortState::Slave, PortEvent::AnnounceReceiptTimeout) => Ok(PortState::Master),
        (PortState::Slave, PortEvent::Decision(decision)) => Ok(match decision {
            StateDecision::M1 | StateDecision::M2 | StateDecision::M3 => PortState::PreMaster,
            StateDecision::P1 | StateDecision::P2 => PortState::Passive,
            StateDecision::S1 => PortState::Slave,
        }),
        (state, PortEvent::Powerup) => {
            if state == PortState::Initializing {
                Ok(PortState::Initializing)
            } else {
                Err(PtpError::new(
                    PtpErrorKind::InvalidStateTransition,
                    "仅初始化状态允许响应上电复位事件",
                ))
            }
        }
        _ => Err(PtpError::new(
            PtpErrorKind::InvalidStateTransition,
            "当前端口状态不支持该转换事件",
        )),
    }
}

pub fn compute_announce_interval_ns(log_announce_interval: i8) -> Result<u64, PtpError> {
    if !(MIN_LOG_ANNOUNCE_INTERVAL..=MAX_LOG_ANNOUNCE_INTERVAL).contains(&log_announce_interval) {
        return Err(PtpError::new(
            PtpErrorKind::InvalidLogAnnounceInterval,
            format!(
                "对数声明间隔 {} 超出有效范围 {}..={}",
                log_announce_interval, MIN_LOG_ANNOUNCE_INTERVAL, MAX_LOG_ANNOUNCE_INTERVAL
            ),
        ));
    }
    if log_announce_interval >= 0 {
        let factor = 1u64
            .checked_shl(log_announce_interval as u32)
            .ok_or_else(|| {
                PtpError::new(
                    PtpErrorKind::InvalidLogAnnounceInterval,
                    "对数声明间隔计算发生溢出",
                )
            })?;
        NANOS_PER_SEC.checked_mul(factor).ok_or_else(|| {
            PtpError::new(
                PtpErrorKind::InvalidLogAnnounceInterval,
                "声明间隔纳秒值发生溢出",
            )
        })
    } else {
        let divisor = 1u64 << ((-log_announce_interval) as u32);
        Ok(NANOS_PER_SEC / divisor)
    }
}

pub fn compute_announce_receipt_timeout_ns(
    log_announce_interval: i8,
    announce_receipt_timeout: u8,
) -> Result<u64, PtpError> {
    if !(MIN_ANNOUNCE_RECEIPT_TIMEOUT..=MAX_ANNOUNCE_RECEIPT_TIMEOUT)
        .contains(&announce_receipt_timeout)
    {
        return Err(PtpError::new(
            PtpErrorKind::InvalidAnnounceReceiptTimeout,
            format!(
                "声明接收超时倍数 {} 超出有效范围 {}..={}",
                announce_receipt_timeout,
                MIN_ANNOUNCE_RECEIPT_TIMEOUT,
                MAX_ANNOUNCE_RECEIPT_TIMEOUT
            ),
        ));
    }
    let interval = compute_announce_interval_ns(log_announce_interval)?;
    interval
        .checked_mul(u64::from(announce_receipt_timeout))
        .ok_or_else(|| {
            PtpError::new(
                PtpErrorKind::InvalidAnnounceReceiptTimeout,
                "声明接收超时时间计算溢出",
            )
        })
}

pub fn compute_qualification_timeout_ns(
    log_announce_interval: i8,
    steps_removed: u16,
) -> Result<u64, PtpError> {
    if steps_removed > DEFAULT_MAX_STEPS_REMOVED {
        return Err(PtpError::new(
            PtpErrorKind::InvalidStepsRemoved,
            format!(
                "跳数 {} 超过上限 {}",
                steps_removed, DEFAULT_MAX_STEPS_REMOVED
            ),
        ));
    }
    let interval = compute_announce_interval_ns(log_announce_interval)?;
    let multiplier = u64::from(steps_removed) + 1;
    interval.checked_mul(multiplier).ok_or_else(|| {
        PtpError::new(
            PtpErrorKind::InvalidAnnounceReceiptTimeout,
            "预主时钟资格超时时间计算溢出",
        )
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnounceWatchdog {
    timeout_ns: u64,
    last_seen_ns: BTreeMap<PortIdentity, u64>,
}

impl AnnounceWatchdog {
    pub fn new(timeout_ns: u64) -> Result<Self, PtpError> {
        if timeout_ns == 0 {
            return Err(PtpError::new(
                PtpErrorKind::InvalidAnnounceReceiptTimeout,
                "超时看门狗阈值必须大于零",
            ));
        }
        Ok(Self {
            timeout_ns,
            last_seen_ns: BTreeMap::new(),
        })
    }

    pub fn record_announce(&mut self, port: PortIdentity, timestamp_ns: u64) {
        self.last_seen_ns.insert(port, timestamp_ns);
    }

    pub fn tracked_count(&self) -> usize {
        self.last_seen_ns.len()
    }

    pub fn expired_ports(&self, now_ns: u64) -> BTreeSet<PortIdentity> {
        let mut expired = BTreeSet::new();
        for (&port, &last_ns) in &self.last_seen_ns {
            if now_ns.saturating_sub(last_ns) >= self.timeout_ns {
                expired.insert(port);
            }
        }
        expired
    }

    pub fn evict_expired(&mut self, now_ns: u64) -> BTreeSet<PortIdentity> {
        let expired = self.expired_ports(now_ns);
        for port in &expired {
            self.last_seen_ns.remove(port);
        }
        expired
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PtpTimestamp {
    pub seconds: u64,
    pub nanoseconds: u32,
}

impl PtpTimestamp {
    pub fn new(seconds: u64, nanoseconds: u32) -> Result<Self, PtpError> {
        if nanoseconds >= NANOS_PER_SEC as u32 {
            return Err(PtpError::new(
                PtpErrorKind::InvalidTimestampSequence,
                format!("时间戳纳秒字段 {} 必须小于十亿", nanoseconds),
            ));
        }
        Ok(Self {
            seconds,
            nanoseconds,
        })
    }

    pub fn to_total_ns(&self) -> Result<i128, PtpError> {
        if self.nanoseconds >= NANOS_PER_SEC as u32 {
            return Err(PtpError::new(
                PtpErrorKind::InvalidTimestampSequence,
                format!("时间戳纳秒字段 {} 非法", self.nanoseconds),
            ));
        }
        Ok(i128::from(self.seconds) * NANOS_PER_SEC_I128 + i128::from(self.nanoseconds))
    }

    pub fn from_total_ns(total_ns: i128) -> Result<Self, PtpError> {
        if total_ns < 0 {
            return Err(PtpError::new(
                PtpErrorKind::InvalidTimestampSequence,
                "时间戳总纳秒值不能为负数",
            ));
        }
        let secs = total_ns / NANOS_PER_SEC_I128;
        let nanos = total_ns % NANOS_PER_SEC_I128;
        if secs > i128::from(u64::MAX) {
            return Err(PtpError::new(
                PtpErrorKind::InvalidTimestampSequence,
                "时间戳秒字段超出范围",
            ));
        }
        Ok(Self {
            seconds: secs as u64,
            nanoseconds: nanos as u32,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FourTimestampSample {
    pub sequence_id: u16,
    pub t1: PtpTimestamp,
    pub t2: PtpTimestamp,
    pub t3: PtpTimestamp,
    pub t4: PtpTimestamp,
    pub correction_sync_ns: i64,
    pub correction_delay_ns: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelayOffsetEstimate {
    pub sequence_id: u16,
    pub mean_path_delay_ns: i128,
    pub offset_from_master_ns: i128,
}

pub fn estimate_delay_and_offset(
    sample: &FourTimestampSample,
) -> Result<DelayOffsetEstimate, PtpError> {
    let t1 = sample.t1.to_total_ns()?;
    let t2 = sample.t2.to_total_ns()?;
    let t3 = sample.t3.to_total_ns()?;
    let t4 = sample.t4.to_total_ns()?;

    let forward = (t2 - t1) - i128::from(sample.correction_sync_ns);
    let reverse = (t4 - t3) - i128::from(sample.correction_delay_ns);
    let mean_path_delay_ns = (forward + reverse) / 2;
    let offset_from_master_ns = (forward - reverse) / 2;

    if mean_path_delay_ns < 0 {
        return Err(PtpError::new(
            PtpErrorKind::InvalidDelaySample,
            format!(
                "序列 {} 估算路径延迟为负值 {} 纳秒",
                sample.sequence_id, mean_path_delay_ns
            ),
        ));
    }

    Ok(DelayOffsetEstimate {
        sequence_id: sample.sequence_id,
        mean_path_delay_ns,
        offset_from_master_ns,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpikeFilterConfig {
    pub max_abs_offset_ns: i128,
    pub max_delay_ns: i128,
    pub mad_multiplier: f64,
    pub min_samples_for_mad: usize,
}

impl SpikeFilterConfig {
    pub fn validate(&self) -> Result<(), PtpError> {
        if self.max_abs_offset_ns <= 0 || self.max_delay_ns <= 0 {
            return Err(PtpError::new(
                PtpErrorKind::InvalidFilterConfig,
                "尖峰过滤的最大偏移与最大延迟阈值必须为正数",
            ));
        }
        if !self.mad_multiplier.is_finite() || self.mad_multiplier <= 0.0 {
            return Err(PtpError::new(
                PtpErrorKind::InvalidFilterConfig,
                "绝对中位差倍率必须为有限正数",
            ));
        }
        if self.min_samples_for_mad < 3 {
            return Err(PtpError::new(
                PtpErrorKind::InvalidFilterConfig,
                "启用绝对中位差过滤的最少样本数不能小于 3",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilteredEstimateReport {
    pub accepted: Vec<DelayOffsetEstimate>,
    pub rejected_sequences: BTreeMap<u16, String>,
    pub median_path_delay_ns: Option<i128>,
    pub median_offset_ns: Option<i128>,
    pub mad_offset_ns: Option<i128>,
}

fn median_i128(values: &mut [i128]) -> Option<i128> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        Some(values[mid])
    } else {
        Some((values[mid - 1] + values[mid]) / 2)
    }
}

pub fn filter_delay_offset_spikes(
    samples: &[FourTimestampSample],
    config: &SpikeFilterConfig,
) -> Result<FilteredEstimateReport, PtpError> {
    config.validate()?;
    let mut pre_accepted = Vec::new();
    let mut rejected_sequences = BTreeMap::new();

    for sample in samples {
        match estimate_delay_and_offset(sample) {
            Ok(est) => {
                if est.mean_path_delay_ns > config.max_delay_ns {
                    rejected_sequences.insert(
                        sample.sequence_id,
                        format!(
                            "路径延迟 {} 纳秒超过上限 {} 纳秒",
                            est.mean_path_delay_ns, config.max_delay_ns
                        ),
                    );
                } else if est.offset_from_master_ns.abs() > config.max_abs_offset_ns {
                    rejected_sequences.insert(
                        sample.sequence_id,
                        format!(
                            "主从偏移 {} 纳秒超过上限 {} 纳秒",
                            est.offset_from_master_ns, config.max_abs_offset_ns
                        ),
                    );
                } else {
                    pre_accepted.push(est);
                }
            }
            Err(err) => {
                rejected_sequences.insert(sample.sequence_id, err.message);
            }
        }
    }

    if pre_accepted.is_empty() {
        return Ok(FilteredEstimateReport {
            accepted: Vec::new(),
            rejected_sequences,
            median_path_delay_ns: None,
            median_offset_ns: None,
            mad_offset_ns: None,
        });
    }

    let mut offsets: Vec<i128> = pre_accepted
        .iter()
        .map(|e| e.offset_from_master_ns)
        .collect();
    let med_offset = median_i128(&mut offsets);

    let mut mad_offset_ns = None;
    let mut final_accepted = Vec::new();

    if pre_accepted.len() >= config.min_samples_for_mad {
        if let Some(med) = med_offset {
            let mut devs: Vec<i128> = pre_accepted
                .iter()
                .map(|e| (e.offset_from_master_ns - med).abs())
                .collect();
            let mad = median_i128(&mut devs).unwrap_or(0);
            mad_offset_ns = Some(mad);
            let threshold = (mad as f64 * config.mad_multiplier).ceil() as i128;
            for est in pre_accepted {
                let dev = (est.offset_from_master_ns - med).abs();
                if mad > 0 && dev > threshold {
                    rejected_sequences.insert(
                        est.sequence_id,
                        format!("偏移偏差 {} 纳秒超过异常尖峰阈值 {} 纳秒", dev, threshold),
                    );
                } else {
                    final_accepted.push(est);
                }
            }
        }
    } else {
        final_accepted = pre_accepted;
    }

    let mut accepted_delays: Vec<i128> = final_accepted
        .iter()
        .map(|e| e.mean_path_delay_ns)
        .collect();
    let mut accepted_offsets: Vec<i128> = final_accepted
        .iter()
        .map(|e| e.offset_from_master_ns)
        .collect();

    Ok(FilteredEstimateReport {
        accepted: final_accepted,
        rejected_sequences,
        median_path_delay_ns: median_i128(&mut accepted_delays),
        median_offset_ns: median_i128(&mut accepted_offsets),
        mad_offset_ns,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtpValidationIssue {
    pub kind: PtpErrorKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtpValidationReport {
    pub profile: MediaPtpProfile,
    pub domain_number: u8,
    pub checked_announces: usize,
    pub checked_delay_samples: usize,
    pub winner_port: Option<PortIdentity>,
    pub issues: Vec<PtpValidationIssue>,
}

impl PtpValidationReport {
    pub fn is_valid(&self) -> bool {
        self.issues.is_empty()
    }
}

pub fn validate_bmca_topology(
    profile: MediaPtpProfile,
    domain_number: u8,
    datasets: &[AnnounceDataset],
    samples: &[FourTimestampSample],
    filter_config: &SpikeFilterConfig,
) -> PtpValidationReport {
    let spec = profile_spec(profile);
    let mut issues = Vec::new();
    let mut winner_port = None;

    if domain_number > MAX_VALID_DOMAIN {
        issues.push(PtpValidationIssue {
            kind: PtpErrorKind::InvalidDomainNumber,
            message: format!("域编号 {} 超出有效范围 0..=127", domain_number),
        });
    }

    match select_best_dataset(datasets, spec.max_steps_removed) {
        Ok(trace) => {
            winner_port = trace.winner_port;
            for (port, reason) in trace.excluded_ports {
                issues.push(PtpValidationIssue {
                    kind: PtpErrorKind::TopologyLoopDetected,
                    message: format!(
                        "端口 {}:{} 被隔离：{}",
                        port.clock_identity, port.port_number, reason
                    ),
                });
            }
        }
        Err(err) => {
            issues.push(PtpValidationIssue {
                kind: err.kind,
                message: err.message,
            });
        }
    }

    if !samples.is_empty() {
        match filter_delay_offset_spikes(samples, filter_config) {
            Ok(report) => {
                for (seq, reason) in report.rejected_sequences {
                    issues.push(PtpValidationIssue {
                        kind: PtpErrorKind::InvalidDelaySample,
                        message: format!("延迟样本序列 {} 被拒收：{}", seq, reason),
                    });
                }
            }
            Err(err) => {
                issues.push(PtpValidationIssue {
                    kind: err.kind,
                    message: err.message,
                });
            }
        }
    }

    PtpValidationReport {
        profile,
        domain_number,
        checked_announces: datasets.len(),
        checked_delay_samples: samples.len(),
        winner_port,
        issues,
    }
}
