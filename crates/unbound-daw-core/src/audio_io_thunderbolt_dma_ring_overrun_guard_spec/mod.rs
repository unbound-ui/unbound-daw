use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThunderboltLinkTier {
    Tbt3,
    Tbt4,
    Tbt5,
}

impl ThunderboltLinkTier {
    pub fn raw_pcie_mb_per_s(self) -> f64 {
        match self {
            Self::Tbt3 => 2750.0,
            Self::Tbt4 => 3940.0,
            Self::Tbt5 => 7880.0,
        }
    }

    pub fn base_hop_latency_us(self) -> f64 {
        match self {
            Self::Tbt3 => 1.8,
            Self::Tbt4 => 1.2,
            Self::Tbt5 => 0.75,
        }
    }

    pub fn base_hop_jitter_us(self) -> f64 {
        match self {
            Self::Tbt3 => 3.5,
            Self::Tbt4 => 2.2,
            Self::Tbt5 => 1.1,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Tbt3 => "雷电三代",
            Self::Tbt4 => "雷电四代",
            Self::Tbt5 => "雷电五代",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PciePayloadLimit {
    Mps128,
    Mps256,
    Mps512,
}

impl PciePayloadLimit {
    pub fn bytes(self) -> usize {
        match self {
            Self::Mps128 => 128,
            Self::Mps256 => 256,
            Self::Mps512 => 512,
        }
    }

    pub fn framing_efficiency(self) -> f64 {
        let payload = self.bytes() as f64;
        let overhead = 24.0;
        payload / (payload + overhead)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DmaRingGuardState {
    Nominal,
    ElevatedJitter,
    HighWatermark,
    OverrunRecovery,
    Halted,
}

impl DmaRingGuardState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nominal => "正常",
            Self::ElevatedJitter => "抖动升高",
            Self::HighWatermark => "高水位预警",
            Self::OverrunRecovery => "溢出恢复中",
            Self::Halted => "已停机保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverrunMitigationAction {
    Continue,
    BoostDmaWatermark,
    ExpandSafetyMargin,
    ResyncRingPointers,
    FallbackSafeBuffer,
}

impl OverrunMitigationAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Continue => "维持当前策略",
            Self::BoostDmaWatermark => "提升DMA水位阈值",
            Self::ExpandSafetyMargin => "扩大抖动安全裕量",
            Self::ResyncRingPointers => "重同步环形读写指针",
            Self::FallbackSafeBuffer => "切换至安全回退缓冲",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OverrunGuardError {
    InvalidSampleRate {
        value_hz: u32,
    },
    InvalidChannelCount {
        value: u16,
    },
    InvalidBytesPerSample {
        value: u16,
    },
    InvalidRingCapacity {
        frames: usize,
    },
    RingCapacityNotPowerOfTwo {
        frames: usize,
    },
    InvalidPeriodFrames {
        period: usize,
        capacity: usize,
    },
    InvalidWatermarkRange {
        low: usize,
        high: usize,
        critical: usize,
        capacity: usize,
    },
    InvalidLatencyBudget {
        value_us: f64,
    },
    InvalidJitterSample {
        value_us: f64,
    },
    InvalidPcieOverhead {
        ratio: f64,
    },
    InvalidClockDriftPpm {
        value_ppm: f64,
    },
    InvalidTunnelDepth {
        hops: u8,
    },
    InvalidTargetDeadlineRatio {
        ratio: f64,
    },
    EmptyTelemetryWindow,
    FrameCountOverflow {
        produced: u64,
        consumed: u64,
    },
    MissingEndpointId,
    EndpointNotRegistered {
        endpoint_id: String,
    },
}

impl fmt::Display for OverrunGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value_hz } => {
                write!(f, "采样率无效：{value_hz} Hz")
            }
            Self::InvalidChannelCount { value } => {
                write!(f, "声道数无效：{value}")
            }
            Self::InvalidBytesPerSample { value } => {
                write!(f, "采样字节宽无效：{value}")
            }
            Self::InvalidRingCapacity { frames } => {
                write!(f, "环形缓冲容量无效：{frames} 帧")
            }
            Self::RingCapacityNotPowerOfTwo { frames } => {
                write!(f, "环形缓冲容量必须为二的幂：{frames} 帧")
            }
            Self::InvalidPeriodFrames { period, capacity } => {
                write!(f, "周期帧数无效：{period}（容量 {capacity}）")
            }
            Self::InvalidWatermarkRange {
                low,
                high,
                critical,
                capacity,
            } => {
                write!(
                    f,
                    "水位阈值顺序或范围无效：低={low}，高={high}，临界={critical}，容量={capacity}"
                )
            }
            Self::InvalidLatencyBudget { value_us } => {
                write!(f, "延迟预算无效：{value_us} 微秒")
            }
            Self::InvalidJitterSample { value_us } => {
                write!(f, "抖动采样值无效：{value_us} 微秒")
            }
            Self::InvalidPcieOverhead { ratio } => {
                write!(f, "PCIe 协议开销比例无效：{ratio}")
            }
            Self::InvalidClockDriftPpm { value_ppm } => {
                write!(f, "时钟漂移无效：{value_ppm} ppm")
            }
            Self::InvalidTunnelDepth { hops } => {
                write!(f, "雷电隧道级联跳数无效：{hops}")
            }
            Self::InvalidTargetDeadlineRatio { ratio } => {
                write!(f, "目标截止时间占比无效：{ratio}")
            }
            Self::EmptyTelemetryWindow => write!(f, "遥测采样窗口为空"),
            Self::FrameCountOverflow { produced, consumed } => {
                write!(f, "帧计数发生异常回绕：生产={produced}，消费={consumed}")
            }
            Self::MissingEndpointId => write!(f, "端点标识不能为空"),
            Self::EndpointNotRegistered { endpoint_id } => {
                write!(f, "端点未注册：{endpoint_id}")
            }
        }
    }
}

impl std::error::Error for OverrunGuardError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ThunderboltLinkProfile {
    pub tier: ThunderboltLinkTier,
    pub payload_limit: PciePayloadLimit,
    pub tunnel_hops: u8,
    pub link_overhead_ratio: f64,
    pub aspm_wakeup_penalty_us: f64,
    pub max_allowed_jitter_us: f64,
}

impl ThunderboltLinkProfile {
    pub fn validate(&self) -> Result<(), OverrunGuardError> {
        if self.tunnel_hops == 0 || self.tunnel_hops > 6 {
            return Err(OverrunGuardError::InvalidTunnelDepth {
                hops: self.tunnel_hops,
            });
        }
        if !self.link_overhead_ratio.is_finite()
            || self.link_overhead_ratio < 0.0
            || self.link_overhead_ratio >= 0.9
        {
            return Err(OverrunGuardError::InvalidPcieOverhead {
                ratio: self.link_overhead_ratio,
            });
        }
        if !self.aspm_wakeup_penalty_us.is_finite() || self.aspm_wakeup_penalty_us < 0.0 {
            return Err(OverrunGuardError::InvalidLatencyBudget {
                value_us: self.aspm_wakeup_penalty_us,
            });
        }
        if !self.max_allowed_jitter_us.is_finite() || self.max_allowed_jitter_us <= 0.0 {
            return Err(OverrunGuardError::InvalidJitterSample {
                value_us: self.max_allowed_jitter_us,
            });
        }
        Ok(())
    }

    pub fn effective_bandwidth_mb_per_s(&self) -> f64 {
        let hop_decay = 1.0 - (f64::from(self.tunnel_hops.saturating_sub(1)) * 0.04);
        let usable = (1.0 - self.link_overhead_ratio) * hop_decay.max(0.5);
        self.tier.raw_pcie_mb_per_s() * self.payload_limit.framing_efficiency() * usable
    }

    pub fn tunnel_round_trip_us(&self) -> f64 {
        2.0 * f64::from(self.tunnel_hops) * self.tier.base_hop_latency_us()
    }

    pub fn expected_jitter_floor_us(&self) -> f64 {
        f64::from(self.tunnel_hops) * self.tier.base_hop_jitter_us()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DmaRingConfig {
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub bytes_per_sample: u16,
    pub capacity_frames: usize,
    pub period_frames: usize,
    pub low_watermark_frames: usize,
    pub high_watermark_frames: usize,
    pub critical_watermark_frames: usize,
    pub target_deadline_ratio: f64,
}

impl DmaRingConfig {
    pub fn validate(&self) -> Result<(), OverrunGuardError> {
        if self.sample_rate_hz < 8000 || self.sample_rate_hz > 768_000 {
            return Err(OverrunGuardError::InvalidSampleRate {
                value_hz: self.sample_rate_hz,
            });
        }
        if self.channel_count == 0 || self.channel_count > 512 {
            return Err(OverrunGuardError::InvalidChannelCount {
                value: self.channel_count,
            });
        }
        if !matches!(self.bytes_per_sample, 2 | 3 | 4 | 8) {
            return Err(OverrunGuardError::InvalidBytesPerSample {
                value: self.bytes_per_sample,
            });
        }
        if self.capacity_frames < 16 {
            return Err(OverrunGuardError::InvalidRingCapacity {
                frames: self.capacity_frames,
            });
        }
        if !self.capacity_frames.is_power_of_two() {
            return Err(OverrunGuardError::RingCapacityNotPowerOfTwo {
                frames: self.capacity_frames,
            });
        }
        if self.period_frames == 0 || self.period_frames >= self.capacity_frames {
            return Err(OverrunGuardError::InvalidPeriodFrames {
                period: self.period_frames,
                capacity: self.capacity_frames,
            });
        }
        if self.low_watermark_frames >= self.high_watermark_frames
            || self.high_watermark_frames >= self.critical_watermark_frames
            || self.critical_watermark_frames > self.capacity_frames
        {
            return Err(OverrunGuardError::InvalidWatermarkRange {
                low: self.low_watermark_frames,
                high: self.high_watermark_frames,
                critical: self.critical_watermark_frames,
                capacity: self.capacity_frames,
            });
        }
        if !self.target_deadline_ratio.is_finite()
            || self.target_deadline_ratio <= 0.0
            || self.target_deadline_ratio > 0.95
        {
            return Err(OverrunGuardError::InvalidTargetDeadlineRatio {
                ratio: self.target_deadline_ratio,
            });
        }
        Ok(())
    }

    pub fn period_duration_us(&self) -> f64 {
        (self.period_frames as f64) * 1_000_000.0 / f64::from(self.sample_rate_hz)
    }

    pub fn capacity_duration_us(&self) -> f64 {
        (self.capacity_frames as f64) * 1_000_000.0 / f64::from(self.sample_rate_hz)
    }

    pub fn required_bandwidth_mb_per_s(&self, payload_limit: PciePayloadLimit) -> f64 {
        let frame_bytes = f64::from(self.channel_count) * f64::from(self.bytes_per_sample);
        let raw_mb_per_s = (f64::from(self.sample_rate_hz) * frame_bytes) / 1_000_000.0;
        raw_mb_per_s / payload_limit.framing_efficiency()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RingTelemetrySample {
    pub sequence_id: u64,
    pub timestamp_us: f64,
    pub produced_frames: u64,
    pub consumed_frames: u64,
    pub pcie_latency_us: f64,
    pub pcie_jitter_us: f64,
    pub dma_burst_bytes: usize,
    pub clock_drift_ppm: f64,
    pub aspm_wakeup_event: bool,
}

impl RingTelemetrySample {
    pub fn validate(&self) -> Result<(), OverrunGuardError> {
        if !self.timestamp_us.is_finite() || self.timestamp_us < 0.0 {
            return Err(OverrunGuardError::InvalidLatencyBudget {
                value_us: self.timestamp_us,
            });
        }
        if self.produced_frames < self.consumed_frames {
            return Err(OverrunGuardError::FrameCountOverflow {
                produced: self.produced_frames,
                consumed: self.consumed_frames,
            });
        }
        if !self.pcie_latency_us.is_finite() || self.pcie_latency_us < 0.0 {
            return Err(OverrunGuardError::InvalidLatencyBudget {
                value_us: self.pcie_latency_us,
            });
        }
        if !self.pcie_jitter_us.is_finite() || self.pcie_jitter_us < 0.0 {
            return Err(OverrunGuardError::InvalidJitterSample {
                value_us: self.pcie_jitter_us,
            });
        }
        if !self.clock_drift_ppm.is_finite() || self.clock_drift_ppm.abs() > 5000.0 {
            return Err(OverrunGuardError::InvalidClockDriftPpm {
                value_ppm: self.clock_drift_ppm,
            });
        }
        Ok(())
    }

    pub fn occupancy_frames(&self) -> Result<u64, OverrunGuardError> {
        self.produced_frames
            .checked_sub(self.consumed_frames)
            .ok_or(OverrunGuardError::FrameCountOverflow {
                produced: self.produced_frames,
                consumed: self.consumed_frames,
            })
    }

    pub fn ring_index(&self, cursor: u64, capacity_frames: usize) -> usize {
        let mask = (capacity_frames - 1) as u64;
        (cursor & mask) as usize
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PcieJitterBudget {
    pub period_duration_us: f64,
    pub target_deadline_us: f64,
    pub tunnel_round_trip_us: f64,
    pub aspm_penalty_us: f64,
    pub mean_latency_us: f64,
    pub p99_jitter_us: f64,
    pub max_jitter_us: f64,
    pub clock_drift_margin_us: f64,
    pub total_allocated_us: f64,
    pub headroom_us: f64,
    pub utilization_ratio: f64,
    pub within_budget: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverrunAssessment {
    pub state: DmaRingGuardState,
    pub occupancy_frames: usize,
    pub occupancy_ratio: f64,
    pub headroom_frames: usize,
    pub overflow_frames: u64,
    pub estimated_time_to_overrun_us: f64,
    pub effective_bandwidth_mb_per_s: f64,
    pub required_bandwidth_mb_per_s: f64,
    pub bandwidth_margin_ratio: f64,
    pub mitigation: OverrunMitigationAction,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EndpointAuditSummary {
    pub endpoint_id: String,
    pub total_samples: usize,
    pub overrun_events: usize,
    pub high_watermark_events: usize,
    pub aspm_wakeup_events: usize,
    pub peak_occupancy_frames: u64,
    pub max_pcie_jitter_us: f64,
    pub p99_pcie_jitter_us: f64,
    pub mean_pcie_latency_us: f64,
    pub budget_utilization_ratio: f64,
    pub final_state: DmaRingGuardState,
    pub compliant: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FleetComplianceReport {
    pub summaries: BTreeMap<String, EndpointAuditSummary>,
    pub non_compliant_endpoints: BTreeSet<String>,
    pub total_overrun_events: usize,
    pub worst_utilization_ratio: f64,
}

#[derive(Debug, Clone, Default)]
pub struct ThunderboltDmaRingSpec {
    links: BTreeMap<String, ThunderboltLinkProfile>,
    rings: BTreeMap<String, DmaRingConfig>,
    telemetry: BTreeMap<String, Vec<RingTelemetrySample>>,
}

impl ThunderboltDmaRingSpec {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_endpoint(
        &mut self,
        endpoint_id: &str,
        link: ThunderboltLinkProfile,
        ring: DmaRingConfig,
    ) -> Result<(), OverrunGuardError> {
        let trimmed = endpoint_id.trim();
        if trimmed.is_empty() {
            return Err(OverrunGuardError::MissingEndpointId);
        }
        link.validate()?;
        ring.validate()?;
        self.links.insert(trimmed.to_string(), link);
        self.rings.insert(trimmed.to_string(), ring);
        self.telemetry.entry(trimmed.to_string()).or_default();
        Ok(())
    }

    pub fn record_sample(
        &mut self,
        endpoint_id: &str,
        sample: RingTelemetrySample,
    ) -> Result<(), OverrunGuardError> {
        let trimmed = endpoint_id.trim();
        if !self.rings.contains_key(trimmed) {
            return Err(OverrunGuardError::EndpointNotRegistered {
                endpoint_id: trimmed.to_string(),
            });
        }
        sample.validate()?;
        self.telemetry
            .entry(trimmed.to_string())
            .or_default()
            .push(sample);
        Ok(())
    }

    pub fn endpoint_ids(&self) -> BTreeSet<String> {
        self.rings.keys().cloned().collect()
    }

    pub fn compute_jitter_budget(
        &self,
        endpoint_id: &str,
    ) -> Result<PcieJitterBudget, OverrunGuardError> {
        let trimmed = endpoint_id.trim();
        let link =
            self.links
                .get(trimmed)
                .ok_or_else(|| OverrunGuardError::EndpointNotRegistered {
                    endpoint_id: trimmed.to_string(),
                })?;
        let ring =
            self.rings
                .get(trimmed)
                .ok_or_else(|| OverrunGuardError::EndpointNotRegistered {
                    endpoint_id: trimmed.to_string(),
                })?;
        let samples = self.telemetry.get(trimmed).ok_or_else(|| {
            OverrunGuardError::EndpointNotRegistered {
                endpoint_id: trimmed.to_string(),
            }
        })?;
        if samples.is_empty() {
            return Err(OverrunGuardError::EmptyTelemetryWindow);
        }
        compute_jitter_budget_for_samples(link, ring, samples)
    }

    pub fn assess_latest(&self, endpoint_id: &str) -> Result<OverrunAssessment, OverrunGuardError> {
        let trimmed = endpoint_id.trim();
        let link =
            self.links
                .get(trimmed)
                .ok_or_else(|| OverrunGuardError::EndpointNotRegistered {
                    endpoint_id: trimmed.to_string(),
                })?;
        let ring =
            self.rings
                .get(trimmed)
                .ok_or_else(|| OverrunGuardError::EndpointNotRegistered {
                    endpoint_id: trimmed.to_string(),
                })?;
        let samples = self.telemetry.get(trimmed).ok_or_else(|| {
            OverrunGuardError::EndpointNotRegistered {
                endpoint_id: trimmed.to_string(),
            }
        })?;
        let latest = samples
            .last()
            .ok_or(OverrunGuardError::EmptyTelemetryWindow)?;
        let budget = compute_jitter_budget_for_samples(link, ring, samples)?;
        evaluate_overrun_state(link, ring, latest, &budget)
    }

    pub fn evaluate_fleet_compliance(&self) -> Result<FleetComplianceReport, OverrunGuardError> {
        let mut summaries = BTreeMap::new();
        let mut non_compliant_endpoints = BTreeSet::new();
        let mut total_overrun_events = 0usize;
        let mut worst_utilization_ratio = 0.0f64;

        for (endpoint_id, ring) in &self.rings {
            let link = match self.links.get(endpoint_id) {
                Some(v) => v,
                None => {
                    return Err(OverrunGuardError::EndpointNotRegistered {
                        endpoint_id: endpoint_id.clone(),
                    });
                }
            };
            let samples = match self.telemetry.get(endpoint_id) {
                Some(v) if !v.is_empty() => v,
                _ => return Err(OverrunGuardError::EmptyTelemetryWindow),
            };
            let budget = compute_jitter_budget_for_samples(link, ring, samples)?;
            let mut overrun_events = 0usize;
            let mut high_watermark_events = 0usize;
            let mut aspm_wakeup_events = 0usize;
            let mut peak_occupancy_frames = 0u64;
            let mut final_state = DmaRingGuardState::Nominal;

            for sample in samples {
                let occupancy = sample.occupancy_frames()?;
                if occupancy > peak_occupancy_frames {
                    peak_occupancy_frames = occupancy;
                }
                if occupancy > ring.capacity_frames as u64 {
                    overrun_events = overrun_events.saturating_add(1);
                } else if occupancy >= ring.high_watermark_frames as u64 {
                    high_watermark_events = high_watermark_events.saturating_add(1);
                }
                if sample.aspm_wakeup_event {
                    aspm_wakeup_events = aspm_wakeup_events.saturating_add(1);
                }
                let assessment = evaluate_overrun_state(link, ring, sample, &budget)?;
                final_state = assessment.state;
            }

            let compliant = overrun_events == 0
                && budget.within_budget
                && final_state != DmaRingGuardState::Halted
                && final_state != DmaRingGuardState::OverrunRecovery;

            if !compliant {
                non_compliant_endpoints.insert(endpoint_id.clone());
            }
            total_overrun_events = total_overrun_events.saturating_add(overrun_events);
            if budget.utilization_ratio > worst_utilization_ratio {
                worst_utilization_ratio = budget.utilization_ratio;
            }

            summaries.insert(
                endpoint_id.clone(),
                EndpointAuditSummary {
                    endpoint_id: endpoint_id.clone(),
                    total_samples: samples.len(),
                    overrun_events,
                    high_watermark_events,
                    aspm_wakeup_events,
                    peak_occupancy_frames,
                    max_pcie_jitter_us: budget.max_jitter_us,
                    p99_pcie_jitter_us: budget.p99_jitter_us,
                    mean_pcie_latency_us: budget.mean_latency_us,
                    budget_utilization_ratio: budget.utilization_ratio,
                    final_state,
                    compliant,
                },
            );
        }

        Ok(FleetComplianceReport {
            summaries,
            non_compliant_endpoints,
            total_overrun_events,
            worst_utilization_ratio,
        })
    }
}

pub fn percentile_nearest_rank(values: &[f64], percentile: f64) -> Result<f64, OverrunGuardError> {
    if values.is_empty() {
        return Err(OverrunGuardError::EmptyTelemetryWindow);
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let clamped = percentile.clamp(0.0, 100.0);
    let rank = ((clamped / 100.0) * (sorted.len() as f64)).ceil() as usize;
    let idx = rank.saturating_sub(1).min(sorted.len() - 1);
    Ok(sorted[idx])
}

pub fn compute_jitter_budget_for_samples(
    link: &ThunderboltLinkProfile,
    ring: &DmaRingConfig,
    samples: &[RingTelemetrySample],
) -> Result<PcieJitterBudget, OverrunGuardError> {
    link.validate()?;
    ring.validate()?;
    if samples.is_empty() {
        return Err(OverrunGuardError::EmptyTelemetryWindow);
    }

    let mut latency_sum = 0.0f64;
    let mut jitters = Vec::with_capacity(samples.len());
    let mut max_jitter = 0.0f64;
    let mut max_abs_drift = 0.0f64;
    let mut any_aspm_wakeup = false;

    for sample in samples {
        sample.validate()?;
        latency_sum += sample.pcie_latency_us;
        jitters.push(sample.pcie_jitter_us);
        if sample.pcie_jitter_us > max_jitter {
            max_jitter = sample.pcie_jitter_us;
        }
        let abs_drift = sample.clock_drift_ppm.abs();
        if abs_drift > max_abs_drift {
            max_abs_drift = abs_drift;
        }
        if sample.aspm_wakeup_event {
            any_aspm_wakeup = true;
        }
    }

    let period_duration_us = ring.period_duration_us();
    let target_deadline_us = period_duration_us * ring.target_deadline_ratio;
    let tunnel_round_trip_us = link.tunnel_round_trip_us();
    let mean_latency_us = latency_sum / (samples.len() as f64);
    let p99_jitter_us = percentile_nearest_rank(&jitters, 99.0)?;
    let jitter_floor_us = link.expected_jitter_floor_us();
    let effective_jitter_us = p99_jitter_us.max(jitter_floor_us);
    let aspm_penalty_us = if any_aspm_wakeup {
        link.aspm_wakeup_penalty_us
    } else {
        0.0
    };
    let clock_drift_margin_us = period_duration_us * (max_abs_drift / 1_000_000.0);
    let total_allocated_us = tunnel_round_trip_us
        + mean_latency_us
        + effective_jitter_us
        + aspm_penalty_us
        + clock_drift_margin_us;
    let headroom_us = target_deadline_us - total_allocated_us;
    let utilization_ratio = if target_deadline_us > 0.0 {
        total_allocated_us / target_deadline_us
    } else {
        f64::INFINITY
    };
    let within_budget =
        total_allocated_us <= target_deadline_us && max_jitter <= link.max_allowed_jitter_us;

    Ok(PcieJitterBudget {
        period_duration_us,
        target_deadline_us,
        tunnel_round_trip_us,
        aspm_penalty_us,
        mean_latency_us,
        p99_jitter_us,
        max_jitter_us: max_jitter,
        clock_drift_margin_us,
        total_allocated_us,
        headroom_us,
        utilization_ratio,
        within_budget,
    })
}

pub fn evaluate_overrun_state(
    link: &ThunderboltLinkProfile,
    ring: &DmaRingConfig,
    sample: &RingTelemetrySample,
    budget: &PcieJitterBudget,
) -> Result<OverrunAssessment, OverrunGuardError> {
    link.validate()?;
    ring.validate()?;
    sample.validate()?;

    let raw_occupancy = sample.occupancy_frames()?;
    let capacity = ring.capacity_frames as u64;
    let overflow_frames = raw_occupancy.saturating_sub(capacity);
    let clamped_occupancy = raw_occupancy.min(capacity) as usize;
    let headroom_frames = ring.capacity_frames.saturating_sub(clamped_occupancy);
    let occupancy_ratio = (raw_occupancy as f64) / (capacity as f64);

    let effective_bw = link.effective_bandwidth_mb_per_s();
    let required_bw = ring.required_bandwidth_mb_per_s(link.payload_limit);
    let bandwidth_margin_ratio = if required_bw > 0.0 {
        effective_bw / required_bw
    } else {
        f64::INFINITY
    };

    let sample_period_us = 1_000_000.0 / f64::from(ring.sample_rate_hz);
    let estimated_time_to_overrun_us = if overflow_frames > 0 {
        0.0
    } else if sample.clock_drift_ppm > 0.0 {
        let excess_frames_per_us = (sample.clock_drift_ppm / 1_000_000.0) / sample_period_us;
        if excess_frames_per_us > 0.0 {
            (headroom_frames as f64) / excess_frames_per_us
        } else {
            f64::INFINITY
        }
    } else {
        (headroom_frames as f64) * sample_period_us
    };

    let mut reasons = Vec::new();
    let jitter_exceeded = sample.pcie_jitter_us > link.max_allowed_jitter_us;
    let bandwidth_deficit = bandwidth_margin_ratio < 1.25;

    if overflow_frames > 0 {
        reasons.push(format!("环形缓冲发生溢出：超出 {overflow_frames} 帧"));
    } else if clamped_occupancy >= ring.critical_watermark_frames {
        reasons.push(format!(
            "占用帧数达到临界水位：{clamped_occupancy}/{} 帧",
            ring.capacity_frames
        ));
    } else if clamped_occupancy >= ring.high_watermark_frames {
        reasons.push(format!(
            "占用帧数进入高水位区：{clamped_occupancy}/{} 帧",
            ring.capacity_frames
        ));
    }

    if jitter_exceeded {
        reasons.push(format!(
            "PCIe 抖动超限：{:.2} 微秒 > {:.2} 微秒",
            sample.pcie_jitter_us, link.max_allowed_jitter_us
        ));
    }
    if !budget.within_budget {
        reasons.push(format!(
            "延迟预算超支：占用率 {:.1}%",
            budget.utilization_ratio * 100.0
        ));
    }
    if sample.aspm_wakeup_event {
        reasons.push("检测到 ASPM 链路唤醒抖动事件".to_string());
    }
    if bandwidth_deficit {
        reasons.push(format!(
            "有效带宽裕量不足：可用/需求 = {:.2}x",
            bandwidth_margin_ratio
        ));
    }

    let (state, mitigation) =
        if overflow_frames >= ring.period_frames as u64 || bandwidth_margin_ratio < 1.0 {
            (
                DmaRingGuardState::Halted,
                OverrunMitigationAction::FallbackSafeBuffer,
            )
        } else if overflow_frames > 0 {
            (
                DmaRingGuardState::OverrunRecovery,
                OverrunMitigationAction::ResyncRingPointers,
            )
        } else if clamped_occupancy >= ring.critical_watermark_frames {
            (
                DmaRingGuardState::HighWatermark,
                OverrunMitigationAction::BoostDmaWatermark,
            )
        } else if clamped_occupancy >= ring.high_watermark_frames {
            (
                DmaRingGuardState::HighWatermark,
                OverrunMitigationAction::BoostDmaWatermark,
            )
        } else if jitter_exceeded
            || !budget.within_budget
            || sample.aspm_wakeup_event
            || bandwidth_deficit
        {
            (
                DmaRingGuardState::ElevatedJitter,
                OverrunMitigationAction::ExpandSafetyMargin,
            )
        } else {
            (
                DmaRingGuardState::Nominal,
                OverrunMitigationAction::Continue,
            )
        };

    Ok(OverrunAssessment {
        state,
        occupancy_frames: clamped_occupancy,
        occupancy_ratio,
        headroom_frames,
        overflow_frames,
        estimated_time_to_overrun_us,
        effective_bandwidth_mb_per_s: effective_bw,
        required_bandwidth_mb_per_s: required_bw,
        bandwidth_margin_ratio,
        mitigation,
        reasons,
    })
}

#[cfg(test)]
mod tests;
