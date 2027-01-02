use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_PTP_DOMAIN: u8 = 127;
const MIN_ANNOUNCE_INTERVAL_MS: u32 = 125;
const MAX_ANNOUNCE_INTERVAL_MS: u32 = 16_000;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PtpDomainNumber(u8);

impl PtpDomainNumber {
    pub fn new(value: u8) -> Result<Self, PtpBmcaError> {
        if value > MAX_PTP_DOMAIN {
            return Err(PtpBmcaError::InvalidDomainNumber(value));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u8 {
        self.0
    }

    pub fn aes67_default() -> Self {
        Self(0)
    }

    pub fn smpte2059_default() -> Self {
        Self(127)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DomainProfile {
    Aes67Media,
    Smpte2059Broadcast,
    DanteCompat,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockIdentity([u8; 8]);

impl ClockIdentity {
    pub fn from_bytes(bytes: [u8; 8]) -> Result<Self, PtpBmcaError> {
        let all_zero = bytes.iter().all(|b| *b == 0);
        let all_ff = bytes.iter().all(|b| *b == 0xff);
        if all_zero || all_ff {
            return Err(PtpBmcaError::InvalidClockIdentity);
        }
        Ok(Self(bytes))
    }

    pub fn from_u64(value: u64) -> Result<Self, PtpBmcaError> {
        Self::from_bytes(value.to_be_bytes())
    }

    pub fn as_bytes(&self) -> &[u8; 8] {
        &self.0
    }

    pub fn to_u64(self) -> u64 {
        u64::from_be_bytes(self.0)
    }
}

impl fmt::Display for ClockIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02X}-{:02X}-{:02X}-{:02X}-{:02X}-{:02X}-{:02X}-{:02X}",
            self.0[0], self.0[1], self.0[2], self.0[3], self.0[4], self.0[5], self.0[6], self.0[7]
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PortIdentity {
    pub clock_identity: ClockIdentity,
    pub port_number: u16,
}

impl PortIdentity {
    pub fn new(clock_identity: ClockIdentity, port_number: u16) -> Result<Self, PtpBmcaError> {
        if port_number == 0 {
            return Err(PtpBmcaError::InvalidPortNumber(port_number));
        }
        Ok(Self {
            clock_identity,
            port_number,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockAccuracy {
    Within25Ns,
    Within100Ns,
    Within250Ns,
    Within1Us,
    Within2_5Us,
    Within10Us,
    Within25Us,
    Within100Us,
    Within250Us,
    Within1Ms,
    Unknown,
}

impl ClockAccuracy {
    pub fn code(self) -> u8 {
        match self {
            Self::Within25Ns => 0x20,
            Self::Within100Ns => 0x21,
            Self::Within250Ns => 0x22,
            Self::Within1Us => 0x23,
            Self::Within2_5Us => 0x24,
            Self::Within10Us => 0x25,
            Self::Within25Us => 0x26,
            Self::Within100Us => 0x27,
            Self::Within250Us => 0x28,
            Self::Within1Ms => 0x29,
            Self::Unknown => 0xfe,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, PtpBmcaError> {
        match code {
            0x20 => Ok(Self::Within25Ns),
            0x21 => Ok(Self::Within100Ns),
            0x22 => Ok(Self::Within250Ns),
            0x23 => Ok(Self::Within1Us),
            0x24 => Ok(Self::Within2_5Us),
            0x25 => Ok(Self::Within10Us),
            0x26 => Ok(Self::Within25Us),
            0x27 => Ok(Self::Within100Us),
            0x28 => Ok(Self::Within250Us),
            0x29 => Ok(Self::Within1Ms),
            0xfe => Ok(Self::Unknown),
            _ => Err(PtpBmcaError::InvalidClockAccuracyCode(code)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClockQuality {
    pub clock_class: u8,
    pub clock_accuracy: ClockAccuracy,
    pub offset_scaled_log_variance: u16,
}

impl ClockQuality {
    pub fn new(
        clock_class: u8,
        clock_accuracy: ClockAccuracy,
        offset_scaled_log_variance: u16,
    ) -> Result<Self, PtpBmcaError> {
        if clock_class == 0 || clock_class == 254 {
            return Err(PtpBmcaError::InvalidClockClass(clock_class));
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

    pub fn is_grandmaster_capable(&self) -> bool {
        self.clock_class <= 127
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnnounceDataset {
    pub domain_number: PtpDomainNumber,
    pub priority1: u8,
    pub clock_quality: ClockQuality,
    pub priority2: u8,
    pub grandmaster_identity: ClockIdentity,
    pub steps_removed: u16,
    pub sender: PortIdentity,
    pub receiver: PortIdentity,
    pub sequence_id: u16,
    pub announce_interval_ms: u32,
    pub last_received_ms: u64,
    pub is_local: bool,
}

impl AnnounceDataset {
    pub fn validate(&self) -> Result<(), PtpBmcaError> {
        if self.announce_interval_ms < MIN_ANNOUNCE_INTERVAL_MS
            || self.announce_interval_ms > MAX_ANNOUNCE_INTERVAL_MS
        {
            return Err(PtpBmcaError::InvalidAnnounceInterval(
                self.announce_interval_ms,
            ));
        }
        if self.is_local && self.steps_removed != 0 {
            return Err(PtpBmcaError::InvalidLocalStepsRemoved(self.steps_removed));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BmcaTieBreakReason {
    Priority1,
    ClockClass,
    ClockAccuracy,
    OffsetScaledLogVariance,
    Priority2,
    GrandmasterIdentity,
    StepsRemoved,
    SenderIdentity,
    ReceiverPort,
    Identical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BmcaDecision {
    ABetter(BmcaTieBreakReason),
    BBetter(BmcaTieBreakReason),
    ABetterByTopology(BmcaTieBreakReason),
    BBetterByTopology(BmcaTieBreakReason),
    Equal,
    ErrorSameSender,
    ErrorSameIdentity,
}

impl BmcaDecision {
    pub fn a_wins(self) -> bool {
        matches!(self, Self::ABetter(_) | Self::ABetterByTopology(_))
    }

    pub fn b_wins(self) -> bool {
        matches!(self, Self::BBetter(_) | Self::BBetterByTopology(_))
    }

    pub fn reason(self) -> Option<BmcaTieBreakReason> {
        match self {
            Self::ABetter(r)
            | Self::BBetter(r)
            | Self::ABetterByTopology(r)
            | Self::BBetterByTopology(r) => Some(r),
            Self::Equal => Some(BmcaTieBreakReason::Identical),
            Self::ErrorSameSender | Self::ErrorSameIdentity => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PtpPortState {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DomainIsolationPolicy {
    pub domain_number: PtpDomainNumber,
    pub profile: DomainProfile,
    pub strict_drop_foreign_domain: bool,
    pub cross_domain_quarantine_threshold: u32,
    pub slave_only: bool,
    pub receipt_timeout_multiplier: u32,
}

impl DomainIsolationPolicy {
    pub fn new(
        domain_number: PtpDomainNumber,
        profile: DomainProfile,
        strict_drop_foreign_domain: bool,
        cross_domain_quarantine_threshold: u32,
        slave_only: bool,
        receipt_timeout_multiplier: u32,
    ) -> Result<Self, PtpBmcaError> {
        if cross_domain_quarantine_threshold == 0 {
            return Err(PtpBmcaError::InvalidQuarantineThreshold(0));
        }
        if receipt_timeout_multiplier == 0 {
            return Err(PtpBmcaError::InvalidReceiptTimeoutMultiplier(0));
        }
        Ok(Self {
            domain_number,
            profile,
            strict_drop_foreign_domain,
            cross_domain_quarantine_threshold,
            slave_only,
            receipt_timeout_multiplier,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BmcaArbitrationResult {
    pub domain_number: PtpDomainNumber,
    pub winning_grandmaster: ClockIdentity,
    pub winning_priority1: u8,
    pub winning_priority2: u8,
    pub port_state: PtpPortState,
    pub tie_break_reason: BmcaTieBreakReason,
    pub grandmaster_changed: bool,
    pub election_epoch: u64,
    pub candidate_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomainAuditEntry {
    pub domain_number: u8,
    pub profile: DomainProfile,
    pub port_state: PtpPortState,
    pub active_grandmaster: Option<ClockIdentity>,
    pub foreign_candidate_count: usize,
    pub rejected_cross_domain_count: u64,
    pub quarantined_senders: BTreeSet<ClockIdentity>,
    pub election_epoch: u64,
    pub last_reason: Option<BmcaTieBreakReason>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IsolationAuditSnapshot {
    pub domains: BTreeMap<u8, DomainAuditEntry>,
    pub total_rejected_cross_domain: u64,
    pub fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PtpBmcaError {
    InvalidDomainNumber(u8),
    InvalidClockIdentity,
    InvalidPortNumber(u16),
    InvalidClockAccuracyCode(u8),
    InvalidClockClass(u8),
    InvalidAnnounceInterval(u32),
    InvalidLocalStepsRemoved(u16),
    InvalidQuarantineThreshold(u32),
    InvalidReceiptTimeoutMultiplier(u32),
    DomainAlreadyRegistered(u8),
    DomainNotFound(u8),
    CrossDomainViolation {
        target_domain: u8,
        incoming_domain: u8,
        sender: ClockIdentity,
    },
    LocalDatasetMismatchDomain {
        policy_domain: u8,
        dataset_domain: u8,
    },
    SenderQuarantined {
        domain_number: u8,
        sender: ClockIdentity,
    },
    AnnounceNotLocal,
}

impl fmt::Display for PtpBmcaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDomainNumber(d) => {
                write!(f, "非法的 PTP 域号 {d}，AES67/IEEE 1588 要求范围为 0..=127")
            }
            Self::InvalidClockIdentity => {
                write!(f, "非法的时钟标识，不允许全零或全 FF 保留值")
            }
            Self::InvalidPortNumber(p) => {
                write!(f, "非法的 PTP 端口号 {p}，有效端口必须大于 0")
            }
            Self::InvalidClockAccuracyCode(c) => {
                write!(f, "不支持的时钟精度编码 0x{c:02X}")
            }
            Self::InvalidClockClass(c) => {
                write!(f, "非法的时钟等级 {c}，保留值 0 与 254 不可用于仲裁")
            }
            Self::InvalidAnnounceInterval(ms) => {
                write!(
                    f,
                    "非法的 Announce 间隔 {ms} 毫秒，允许范围为 {MIN_ANNOUNCE_INTERVAL_MS}..={MAX_ANNOUNCE_INTERVAL_MS}"
                )
            }
            Self::InvalidLocalStepsRemoved(steps) => {
                write!(f, "本地时钟数据集的跳数必须为 0，当前值为 {steps}")
            }
            Self::InvalidQuarantineThreshold(t) => {
                write!(f, "非法的跨域隔离阈值 {t}，必须大于 0")
            }
            Self::InvalidReceiptTimeoutMultiplier(m) => {
                write!(f, "非法的接收超时倍率 {m}，必须大于 0")
            }
            Self::DomainAlreadyRegistered(d) => {
                write!(f, "PTP 域 {d} 已注册，不允许重复创建")
            }
            Self::DomainNotFound(d) => {
                write!(f, "未找到 PTP 域 {d} 的隔离上下文")
            }
            Self::CrossDomainViolation {
                target_domain,
                incoming_domain,
                sender,
            } => write!(
                f,
                "跨域隔离拦截：目标域 {target_domain} 拒绝来自时钟 {sender} 的异域报文（域 {incoming_domain}）"
            ),
            Self::LocalDatasetMismatchDomain {
                policy_domain,
                dataset_domain,
            } => write!(
                f,
                "本地数据集域号 {dataset_domain} 与隔离策略域号 {policy_domain} 不一致"
            ),
            Self::SenderQuarantined {
                domain_number,
                sender,
            } => write!(
                f,
                "时钟 {sender} 在 PTP 域 {domain_number} 中已被隔离，拒绝接入 Announce 报文"
            ),
            Self::AnnounceNotLocal => {
                write!(f, "注册域时必须提供标记为本地的时钟数据集")
            }
        }
    }
}

impl std::error::Error for PtpBmcaError {}

pub fn compare_datasets(a: &AnnounceDataset, b: &AnnounceDataset) -> BmcaDecision {
    if a.grandmaster_identity != b.grandmaster_identity {
        match a.priority1.cmp(&b.priority1) {
            Ordering::Less => return BmcaDecision::ABetter(BmcaTieBreakReason::Priority1),
            Ordering::Greater => return BmcaDecision::BBetter(BmcaTieBreakReason::Priority1),
            Ordering::Equal => {}
        }
        match a
            .clock_quality
            .clock_class
            .cmp(&b.clock_quality.clock_class)
        {
            Ordering::Less => return BmcaDecision::ABetter(BmcaTieBreakReason::ClockClass),
            Ordering::Greater => return BmcaDecision::BBetter(BmcaTieBreakReason::ClockClass),
            Ordering::Equal => {}
        }
        match a
            .clock_quality
            .clock_accuracy
            .code()
            .cmp(&b.clock_quality.clock_accuracy.code())
        {
            Ordering::Less => return BmcaDecision::ABetter(BmcaTieBreakReason::ClockAccuracy),
            Ordering::Greater => return BmcaDecision::BBetter(BmcaTieBreakReason::ClockAccuracy),
            Ordering::Equal => {}
        }
        match a
            .clock_quality
            .offset_scaled_log_variance
            .cmp(&b.clock_quality.offset_scaled_log_variance)
        {
            Ordering::Less => {
                return BmcaDecision::ABetter(BmcaTieBreakReason::OffsetScaledLogVariance);
            }
            Ordering::Greater => {
                return BmcaDecision::BBetter(BmcaTieBreakReason::OffsetScaledLogVariance);
            }
            Ordering::Equal => {}
        }
        match a.priority2.cmp(&b.priority2) {
            Ordering::Less => return BmcaDecision::ABetter(BmcaTieBreakReason::Priority2),
            Ordering::Greater => return BmcaDecision::BBetter(BmcaTieBreakReason::Priority2),
            Ordering::Equal => {}
        }
        return match a.grandmaster_identity.cmp(&b.grandmaster_identity) {
            Ordering::Less => BmcaDecision::ABetter(BmcaTieBreakReason::GrandmasterIdentity),
            Ordering::Greater => BmcaDecision::BBetter(BmcaTieBreakReason::GrandmasterIdentity),
            Ordering::Equal => BmcaDecision::Equal,
        };
    }

    let steps_a = a.steps_removed;
    let steps_b = b.steps_removed;
    if steps_a.saturating_add(1) < steps_b {
        return BmcaDecision::ABetterByTopology(BmcaTieBreakReason::StepsRemoved);
    }
    if steps_b.saturating_add(1) < steps_a {
        return BmcaDecision::BBetterByTopology(BmcaTieBreakReason::StepsRemoved);
    }

    if steps_a < steps_b {
        return match a.receiver.cmp(&b.sender) {
            Ordering::Less => BmcaDecision::ABetterByTopology(BmcaTieBreakReason::SenderIdentity),
            Ordering::Greater => BmcaDecision::ABetterByTopology(BmcaTieBreakReason::StepsRemoved),
            Ordering::Equal => BmcaDecision::ErrorSameIdentity,
        };
    }
    if steps_b < steps_a {
        return match b.receiver.cmp(&a.sender) {
            Ordering::Less => BmcaDecision::BBetterByTopology(BmcaTieBreakReason::SenderIdentity),
            Ordering::Greater => BmcaDecision::BBetterByTopology(BmcaTieBreakReason::StepsRemoved),
            Ordering::Equal => BmcaDecision::ErrorSameIdentity,
        };
    }

    match a.sender.cmp(&b.sender) {
        Ordering::Less => BmcaDecision::ABetterByTopology(BmcaTieBreakReason::SenderIdentity),
        Ordering::Greater => BmcaDecision::BBetterByTopology(BmcaTieBreakReason::SenderIdentity),
        Ordering::Equal => match a.receiver.port_number.cmp(&b.receiver.port_number) {
            Ordering::Less => BmcaDecision::ABetterByTopology(BmcaTieBreakReason::ReceiverPort),
            Ordering::Greater => BmcaDecision::BBetterByTopology(BmcaTieBreakReason::ReceiverPort),
            Ordering::Equal => BmcaDecision::ErrorSameSender,
        },
    }
}

pub fn decide_port_state(
    local: &AnnounceDataset,
    best_foreign: Option<&AnnounceDataset>,
    slave_only: bool,
) -> (PtpPortState, BmcaTieBreakReason) {
    let Some(foreign) = best_foreign else {
        if slave_only || local.clock_quality.is_slave_only() {
            return (PtpPortState::Listening, BmcaTieBreakReason::ClockClass);
        }
        return (PtpPortState::Master, BmcaTieBreakReason::Identical);
    };

    if slave_only || local.clock_quality.is_slave_only() {
        let decision = compare_datasets(local, foreign);
        let reason = decision.reason().unwrap_or(BmcaTieBreakReason::ClockClass);
        return (PtpPortState::Slave, reason);
    }

    let decision = compare_datasets(local, foreign);
    if decision.a_wins() {
        let reason = decision.reason().unwrap_or(BmcaTieBreakReason::Priority1);
        (PtpPortState::Master, reason)
    } else if decision.b_wins() {
        let reason = decision.reason().unwrap_or(BmcaTieBreakReason::Priority1);
        if foreign.grandmaster_identity == local.grandmaster_identity {
            (PtpPortState::Passive, reason)
        } else {
            (PtpPortState::Slave, reason)
        }
    } else {
        (PtpPortState::Passive, BmcaTieBreakReason::Identical)
    }
}

#[derive(Clone, Debug)]
struct DomainState {
    policy: DomainIsolationPolicy,
    local_dataset: AnnounceDataset,
    foreign_datasets: BTreeMap<ClockIdentity, AnnounceDataset>,
    cross_domain_offenses: BTreeMap<ClockIdentity, u32>,
    quarantined_senders: BTreeSet<ClockIdentity>,
    rejected_cross_domain_count: u64,
    current_port_state: PtpPortState,
    active_grandmaster: Option<ClockIdentity>,
    last_arbitration_reason: Option<BmcaTieBreakReason>,
    election_epoch: u64,
}

#[derive(Clone, Debug, Default)]
pub struct PtpDomainBmcaRegistry {
    domains: BTreeMap<u8, DomainState>,
}

impl PtpDomainBmcaRegistry {
    pub fn new() -> Self {
        Self {
            domains: BTreeMap::new(),
        }
    }

    pub fn create_domain(
        &mut self,
        policy: DomainIsolationPolicy,
        local_dataset: AnnounceDataset,
    ) -> Result<(), PtpBmcaError> {
        let domain_key = policy.domain_number.get();
        if self.domains.contains_key(&domain_key) {
            return Err(PtpBmcaError::DomainAlreadyRegistered(domain_key));
        }
        if !local_dataset.is_local {
            return Err(PtpBmcaError::AnnounceNotLocal);
        }
        if local_dataset.domain_number != policy.domain_number {
            return Err(PtpBmcaError::LocalDatasetMismatchDomain {
                policy_domain: domain_key,
                dataset_domain: local_dataset.domain_number.get(),
            });
        }
        local_dataset.validate()?;

        let initial_state = if policy.slave_only || local_dataset.clock_quality.is_slave_only() {
            PtpPortState::Listening
        } else {
            PtpPortState::Master
        };
        let initial_gm = if initial_state == PtpPortState::Master {
            Some(local_dataset.grandmaster_identity)
        } else {
            None
        };

        self.domains.insert(
            domain_key,
            DomainState {
                policy,
                local_dataset,
                foreign_datasets: BTreeMap::new(),
                cross_domain_offenses: BTreeMap::new(),
                quarantined_senders: BTreeSet::new(),
                rejected_cross_domain_count: 0,
                current_port_state: initial_state,
                active_grandmaster: initial_gm,
                last_arbitration_reason: None,
                election_epoch: 0,
            },
        );
        Ok(())
    }

    pub fn update_local_priorities(
        &mut self,
        domain: PtpDomainNumber,
        priority1: u8,
        priority2: u8,
    ) -> Result<(), PtpBmcaError> {
        let state = self
            .domains
            .get_mut(&domain.get())
            .ok_or(PtpBmcaError::DomainNotFound(domain.get()))?;
        state.local_dataset.priority1 = priority1;
        state.local_dataset.priority2 = priority2;
        Ok(())
    }

    pub fn ingest_announce(
        &mut self,
        target_domain: PtpDomainNumber,
        mut dataset: AnnounceDataset,
        now_ms: u64,
    ) -> Result<(), PtpBmcaError> {
        let target_key = target_domain.get();
        let state = self
            .domains
            .get_mut(&target_key)
            .ok_or(PtpBmcaError::DomainNotFound(target_key))?;

        let sender_id = dataset.sender.clock_identity;
        if state.quarantined_senders.contains(&sender_id) {
            state.rejected_cross_domain_count = state.rejected_cross_domain_count.saturating_add(1);
            return Err(PtpBmcaError::SenderQuarantined {
                domain_number: target_key,
                sender: sender_id,
            });
        }

        if dataset.domain_number != target_domain {
            state.rejected_cross_domain_count = state.rejected_cross_domain_count.saturating_add(1);
            let offenses = state.cross_domain_offenses.entry(sender_id).or_insert(0);
            *offenses = offenses.saturating_add(1);
            if *offenses >= state.policy.cross_domain_quarantine_threshold {
                state.quarantined_senders.insert(sender_id);
            }
            return Err(PtpBmcaError::CrossDomainViolation {
                target_domain: target_key,
                incoming_domain: dataset.domain_number.get(),
                sender: sender_id,
            });
        }

        dataset.is_local = false;
        dataset.validate()?;
        dataset.last_received_ms = now_ms;
        state.foreign_datasets.insert(sender_id, dataset);
        Ok(())
    }

    pub fn evict_expired(
        &mut self,
        domain: PtpDomainNumber,
        now_ms: u64,
    ) -> Result<usize, PtpBmcaError> {
        let state = self
            .domains
            .get_mut(&domain.get())
            .ok_or(PtpBmcaError::DomainNotFound(domain.get()))?;
        let multiplier = u64::from(state.policy.receipt_timeout_multiplier);
        let mut expired = Vec::new();
        for (clock_id, ds) in &state.foreign_datasets {
            let timeout_ms = u64::from(ds.announce_interval_ms).saturating_mul(multiplier);
            if now_ms.saturating_sub(ds.last_received_ms) > timeout_ms {
                expired.push(*clock_id);
            }
        }
        let count = expired.len();
        for clock_id in expired {
            state.foreign_datasets.remove(&clock_id);
        }
        Ok(count)
    }

    pub fn arbitrate_domain(
        &mut self,
        domain: PtpDomainNumber,
    ) -> Result<BmcaArbitrationResult, PtpBmcaError> {
        let state = self
            .domains
            .get_mut(&domain.get())
            .ok_or(PtpBmcaError::DomainNotFound(domain.get()))?;

        let mut best_foreign: Option<&AnnounceDataset> = None;
        for candidate in state.foreign_datasets.values() {
            match best_foreign {
                None => best_foreign = Some(candidate),
                Some(current_best) => {
                    if compare_datasets(candidate, current_best).a_wins() {
                        best_foreign = Some(candidate);
                    }
                }
            }
        }

        let (port_state, reason) =
            decide_port_state(&state.local_dataset, best_foreign, state.policy.slave_only);

        let winner = match port_state {
            PtpPortState::Slave => best_foreign.unwrap_or(&state.local_dataset),
            PtpPortState::Master | PtpPortState::Passive | PtpPortState::Listening => {
                if let Some(foreign) = best_foreign
                    && matches!(port_state, PtpPortState::Passive | PtpPortState::Listening)
                {
                    foreign
                } else {
                    &state.local_dataset
                }
            }
            _ => &state.local_dataset,
        };

        let gm_changed = state.active_grandmaster != Some(winner.grandmaster_identity);
        if gm_changed {
            state.election_epoch = state.election_epoch.saturating_add(1);
            state.active_grandmaster = Some(winner.grandmaster_identity);
        }
        state.current_port_state = port_state;
        state.last_arbitration_reason = Some(reason);

        Ok(BmcaArbitrationResult {
            domain_number: domain,
            winning_grandmaster: winner.grandmaster_identity,
            winning_priority1: winner.priority1,
            winning_priority2: winner.priority2,
            port_state,
            tie_break_reason: reason,
            grandmaster_changed: gm_changed,
            election_epoch: state.election_epoch,
            candidate_count: state.foreign_datasets.len().saturating_add(1),
        })
    }

    pub fn audit_isolation_snapshot(&self) -> IsolationAuditSnapshot {
        let mut domains = BTreeMap::new();
        let mut total_rejected = 0u64;
        let mut hash = FNV_OFFSET_BASIS;

        for (domain_id, state) in &self.domains {
            total_rejected = total_rejected.saturating_add(state.rejected_cross_domain_count);
            hash = fnv1a_byte(hash, *domain_id);
            hash = fnv1a_u64(hash, state.election_epoch);
            hash = fnv1a_u64(hash, state.rejected_cross_domain_count);
            if let Some(gm) = state.active_grandmaster {
                for b in gm.as_bytes() {
                    hash = fnv1a_byte(hash, *b);
                }
            }
            domains.insert(
                *domain_id,
                DomainAuditEntry {
                    domain_number: *domain_id,
                    profile: state.policy.profile,
                    port_state: state.current_port_state,
                    active_grandmaster: state.active_grandmaster,
                    foreign_candidate_count: state.foreign_datasets.len(),
                    rejected_cross_domain_count: state.rejected_cross_domain_count,
                    quarantined_senders: state.quarantined_senders.clone(),
                    election_epoch: state.election_epoch,
                    last_reason: state.last_arbitration_reason,
                },
            );
        }

        IsolationAuditSnapshot {
            domains,
            total_rejected_cross_domain: total_rejected,
            fingerprint: hash,
        }
    }
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_be_bytes() {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

#[cfg(test)]
mod tests;
