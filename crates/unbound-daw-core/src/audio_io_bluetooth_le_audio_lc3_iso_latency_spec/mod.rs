use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lc3FrameDuration {
    Ms7_5,
    Ms10,
}

impl Lc3FrameDuration {
    pub fn duration_us(self) -> u32 {
        match self {
            Self::Ms7_5 => 7_500,
            Self::Ms10 => 10_000,
        }
    }

    pub fn algorithmic_delay_us(self) -> u32 {
        match self {
            Self::Ms7_5 => 4_000,
            Self::Ms10 => 2_500,
        }
    }

    pub fn samples_per_frame(self, sample_rate_hz: u32) -> Result<u32, LeAudioIsoError> {
        if !is_supported_sample_rate(sample_rate_hz) {
            return Err(LeAudioIsoError::UnsupportedSampleRate(sample_rate_hz));
        }
        let duration_us = self.duration_us();
        let numerator = u64::from(sample_rate_hz) * u64::from(duration_us);
        if numerator % 1_000_000 != 0 {
            return Err(LeAudioIsoError::InvalidFrameSampleCount {
                sample_rate_hz,
                frame_duration_us: duration_us,
            });
        }
        Ok((numerator / 1_000_000) as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IsoTransportMode {
    CisUnicast,
    BisBroadcast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IsoFramingMode {
    Unframed,
    Framed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhyMode {
    Le1M,
    Le2M,
    LeCodedS2,
    LeCodedS8,
}

impl PhyMode {
    pub fn overhead_us_per_subevent(self) -> u32 {
        match self {
            Self::Le2M => 150,
            Self::Le1M => 250,
            Self::LeCodedS2 => 600,
            Self::LeCodedS8 => 1_800,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SyncRiskLevel {
    Nominal,
    Elevated,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeAudioIsoError {
    UnsupportedSampleRate(u32),
    InvalidFrameSampleCount {
        sample_rate_hz: u32,
        frame_duration_us: u32,
    },
    InvalidOctetsPerFrame {
        octets: u16,
        min: u16,
        max: u16,
    },
    InvalidChannelCount(u8),
    InvalidCodecFramesPerSdu(u8),
    InvalidIsoInterval {
        iso_interval_us: u32,
        frame_duration_us: u32,
    },
    InvalidPresentationDelay {
        delay_us: u32,
        transport_latency_us: u32,
    },
    InvalidRetransmissionNumber {
        rtn: u8,
        max_rtn: u8,
    },
    InvalidFlushTimeout {
        ft: u8,
        max_ft: u8,
    },
    InvalidBurstNumber(u8),
    InvalidDawBufferFrames(u32),
    InvalidDriftPpm,
    InvalidDriftThreshold(u32),
    DuplicateEndpointId(String),
    EndpointNotFound(String),
    EmptyGroup(u8),
    ExcessiveInterEndpointSkew {
        skew_us: u32,
        limit_us: u32,
    },
    BroadcastRetransmissionUnsupported(u8),
}

impl fmt::Display for LeAudioIsoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSampleRate(rate) => {
                write!(f, "不支持的采样率：{rate} Hz")
            }
            Self::InvalidFrameSampleCount {
                sample_rate_hz,
                frame_duration_us,
            } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 与帧间隔 {frame_duration_us} us 无法得到整数采样点"
                )
            }
            Self::InvalidOctetsPerFrame { octets, min, max } => {
                write!(f, "LC3 每帧字节数 {octets} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidChannelCount(ch) => {
                write!(f, "无效的声道数量：{ch}，允许范围为 1 至 8")
            }
            Self::InvalidCodecFramesPerSdu(count) => {
                write!(f, "每个 SDU 的 LC3 帧数无效：{count}，允许范围为 1 至 4")
            }
            Self::InvalidIsoInterval {
                iso_interval_us,
                frame_duration_us,
            } => {
                write!(
                    f,
                    "等时连接间隔 {iso_interval_us} us 不合法（需为 1250 us 倍数且不小于帧间隔 {frame_duration_us} us）"
                )
            }
            Self::InvalidPresentationDelay {
                delay_us,
                transport_latency_us,
            } => {
                write!(
                    f,
                    "呈现时延 {delay_us} us 无效，需不小于链路传输时延 {transport_latency_us} us 且不超过 40000 us"
                )
            }
            Self::InvalidRetransmissionNumber { rtn, max_rtn } => {
                write!(f, "重传次数 {rtn} 超出上限 {max_rtn}")
            }
            Self::InvalidFlushTimeout { ft, max_ft } => {
                write!(f, "刷新超时周期 {ft} 超出允许范围 [1, {max_ft}]")
            }
            Self::InvalidBurstNumber(bn) => {
                write!(f, "突发帧数量 {bn} 无效，允许范围为 1 至 15")
            }
            Self::InvalidDawBufferFrames(frames) => {
                write!(f, "宿主音频缓冲帧数 {frames} 无效，需大于 0")
            }
            Self::InvalidDriftPpm => {
                write!(f, "时钟漂移参数无效，需为有限数值且绝对值不超过 500 ppm")
            }
            Self::InvalidDriftThreshold(us) => {
                write!(f, "最大允许漂移阈值 {us} us 无效，需大于 0")
            }
            Self::DuplicateEndpointId(id) => {
                write!(f, "端点标识重复：{id}")
            }
            Self::EndpointNotFound(id) => {
                write!(f, "未找到端点：{id}")
            }
            Self::EmptyGroup(group_id) => {
                write!(f, "等时同步组 {group_id} 下没有已注册端点")
            }
            Self::ExcessiveInterEndpointSkew { skew_us, limit_us } => {
                write!(f, "组内端点时延偏差 {skew_us} us 超过上限 {limit_us} us")
            }
            Self::BroadcastRetransmissionUnsupported(rtn) => {
                write!(f, "BIS 广播模式不使用 CIS 重传参数 RTN={rtn}，应设为 0")
            }
        }
    }
}

impl std::error::Error for LeAudioIsoError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lc3CodecConfig {
    pub sample_rate_hz: u32,
    pub frame_duration: Lc3FrameDuration,
    pub octets_per_codec_frame: u16,
    pub codec_frames_per_sdu: u8,
    pub channel_count: u8,
}

impl Lc3CodecConfig {
    pub fn validate(&self) -> Result<(), LeAudioIsoError> {
        let _ = self.frame_duration.samples_per_frame(self.sample_rate_hz)?;
        if self.octets_per_codec_frame < 20 || self.octets_per_codec_frame > 400 {
            return Err(LeAudioIsoError::InvalidOctetsPerFrame {
                octets: self.octets_per_codec_frame,
                min: 20,
                max: 400,
            });
        }
        if self.codec_frames_per_sdu == 0 || self.codec_frames_per_sdu > 4 {
            return Err(LeAudioIsoError::InvalidCodecFramesPerSdu(
                self.codec_frames_per_sdu,
            ));
        }
        if self.channel_count == 0 || self.channel_count > 8 {
            return Err(LeAudioIsoError::InvalidChannelCount(self.channel_count));
        }
        Ok(())
    }

    pub fn samples_per_frame(&self) -> Result<u32, LeAudioIsoError> {
        self.frame_duration.samples_per_frame(self.sample_rate_hz)
    }

    pub fn sdu_interval_us(&self) -> u32 {
        self.frame_duration
            .duration_us()
            .saturating_mul(u32::from(self.codec_frames_per_sdu))
    }

    pub fn bitrate_bps(&self) -> Result<u32, LeAudioIsoError> {
        self.validate()?;
        let bits_per_frame = u64::from(self.octets_per_codec_frame) * 8;
        let frames_per_sec = 1_000_000_u64 / u64::from(self.frame_duration.duration_us());
        let total_bps = bits_per_frame
            .saturating_mul(frames_per_sec)
            .saturating_mul(u64::from(self.channel_count));
        Ok(total_bps.min(u64::from(u32::MAX)) as u32)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsoLinkConfig {
    pub transport_mode: IsoTransportMode,
    pub framing_mode: IsoFramingMode,
    pub phy_mode: PhyMode,
    pub iso_interval_us: u32,
    pub burst_number: u8,
    pub flush_timeout: u8,
    pub retransmission_number: u8,
    pub max_transport_latency_us: u32,
    pub presentation_delay_us: u32,
    pub controller_processing_us: u32,
    pub host_ipc_us: u32,
}

impl IsoLinkConfig {
    pub fn validate(&self, codec: &Lc3CodecConfig) -> Result<(), LeAudioIsoError> {
        codec.validate()?;
        let frame_us = codec.frame_duration.duration_us();
        if self.iso_interval_us < frame_us
            || self.iso_interval_us > 4_000_000
            || self.iso_interval_us % 1_250 != 0
        {
            return Err(LeAudioIsoError::InvalidIsoInterval {
                iso_interval_us: self.iso_interval_us,
                frame_duration_us: frame_us,
            });
        }
        if self.burst_number == 0 || self.burst_number > 15 {
            return Err(LeAudioIsoError::InvalidBurstNumber(self.burst_number));
        }
        if self.flush_timeout == 0 {
            return Err(LeAudioIsoError::InvalidFlushTimeout {
                ft: self.flush_timeout,
                max_ft: 255,
            });
        }
        match self.transport_mode {
            IsoTransportMode::CisUnicast => {
                if self.retransmission_number > 30 {
                    return Err(LeAudioIsoError::InvalidRetransmissionNumber {
                        rtn: self.retransmission_number,
                        max_rtn: 30,
                    });
                }
            }
            IsoTransportMode::BisBroadcast => {
                if self.retransmission_number != 0 {
                    return Err(LeAudioIsoError::BroadcastRetransmissionUnsupported(
                        self.retransmission_number,
                    ));
                }
            }
        }
        let transport_us = self.estimated_transport_latency_us(codec);
        if self.presentation_delay_us < transport_us || self.presentation_delay_us > 40_000 {
            return Err(LeAudioIsoError::InvalidPresentationDelay {
                delay_us: self.presentation_delay_us,
                transport_latency_us: transport_us,
            });
        }
        Ok(())
    }

    pub fn estimated_transport_latency_us(&self, codec: &Lc3CodecConfig) -> u32 {
        let base_interval = match self.framing_mode {
            IsoFramingMode::Unframed => self.iso_interval_us,
            IsoFramingMode::Framed => self
                .iso_interval_us
                .saturating_add(codec.frame_duration.duration_us() / 2),
        };
        let phy_overhead = self
            .phy_mode
            .overhead_us_per_subevent()
            .saturating_mul(u32::from(self.burst_number));
        let retry_term = match self.transport_mode {
            IsoTransportMode::CisUnicast => {
                let extra_events = u32::from(self.retransmission_number).min(4);
                extra_events.saturating_mul(self.iso_interval_us / 4)
            }
            IsoTransportMode::BisBroadcast => {
                let extra_ft = u32::from(self.flush_timeout.saturating_sub(1)).min(4);
                extra_ft.saturating_mul(self.iso_interval_us / 2)
            }
        };
        let computed = base_interval
            .saturating_add(phy_overhead)
            .saturating_add(retry_term);
        computed.max(self.max_transport_latency_us)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsoLatencyBudget {
    pub codec_frame_us: u32,
    pub codec_algorithmic_delay_us: u32,
    pub sdu_packing_us: u32,
    pub transport_latency_us: u32,
    pub presentation_delay_us: u32,
    pub controller_processing_us: u32,
    pub host_ipc_us: u32,
    pub total_one_way_us: u32,
    pub total_one_way_samples: u64,
    pub round_trip_us: u32,
    pub risk_level: SyncRiskLevel,
    pub jitter_buffer_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DawCompensationPlan {
    pub endpoint_id: String,
    pub transport_mode: IsoTransportMode,
    pub one_way_latency_us: u32,
    pub compensation_delay_us: u32,
    pub compensation_samples: u64,
    pub daw_buffer_quantum_count: u32,
    pub residual_phase_us: i64,
    pub aligned_to_reference_us: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IsoEndpointSpec {
    pub endpoint_id: String,
    pub group_id: u8,
    pub codec: Lc3CodecConfig,
    pub link: IsoLinkConfig,
    pub clock_drift_ppm: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsoGroupSyncReport {
    pub group_id: u8,
    pub transport_mode: IsoTransportMode,
    pub reference_latency_us: u32,
    pub max_endpoint_latency_us: u32,
    pub min_endpoint_latency_us: u32,
    pub inter_endpoint_skew_us: u32,
    pub endpoint_budgets: BTreeMap<String, IsoLatencyBudget>,
    pub compensation_plans: BTreeMap<String, DawCompensationPlan>,
    pub participating_endpoints: BTreeSet<String>,
    pub risk_summary: BTreeMap<String, SyncRiskLevel>,
}

#[derive(Debug, Clone)]
pub struct LeAudioIsoLatencyPlanner {
    daw_sample_rate_hz: u32,
    daw_buffer_frames: u32,
    max_allowed_skew_us: u32,
    endpoints: BTreeMap<String, IsoEndpointSpec>,
}

impl LeAudioIsoLatencyPlanner {
    pub fn new(
        daw_sample_rate_hz: u32,
        daw_buffer_frames: u32,
        max_allowed_skew_us: u32,
    ) -> Result<Self, LeAudioIsoError> {
        if !is_supported_sample_rate(daw_sample_rate_hz) {
            return Err(LeAudioIsoError::UnsupportedSampleRate(daw_sample_rate_hz));
        }
        if daw_buffer_frames == 0 {
            return Err(LeAudioIsoError::InvalidDawBufferFrames(daw_buffer_frames));
        }
        Ok(Self {
            daw_sample_rate_hz,
            daw_buffer_frames,
            max_allowed_skew_us,
            endpoints: BTreeMap::new(),
        })
    }

    pub fn register_endpoint(&mut self, spec: IsoEndpointSpec) -> Result<(), LeAudioIsoError> {
        if self.endpoints.contains_key(&spec.endpoint_id) {
            return Err(LeAudioIsoError::DuplicateEndpointId(spec.endpoint_id));
        }
        if !spec.clock_drift_ppm.is_finite() || spec.clock_drift_ppm.abs() > 500.0 {
            return Err(LeAudioIsoError::InvalidDriftPpm);
        }
        spec.link.validate(&spec.codec)?;
        self.endpoints.insert(spec.endpoint_id.clone(), spec);
        Ok(())
    }

    pub fn remove_endpoint(
        &mut self,
        endpoint_id: &str,
    ) -> Result<IsoEndpointSpec, LeAudioIsoError> {
        self.endpoints
            .remove(endpoint_id)
            .ok_or_else(|| LeAudioIsoError::EndpointNotFound(endpoint_id.to_owned()))
    }

    pub fn endpoint_count(&self) -> usize {
        self.endpoints.len()
    }

    pub fn compute_endpoint_budget(
        &self,
        endpoint_id: &str,
    ) -> Result<IsoLatencyBudget, LeAudioIsoError> {
        let spec = self
            .endpoints
            .get(endpoint_id)
            .ok_or_else(|| LeAudioIsoError::EndpointNotFound(endpoint_id.to_owned()))?;
        let codec_frame_us = spec.codec.frame_duration.duration_us();
        let codec_algorithmic_delay_us = spec.codec.frame_duration.algorithmic_delay_us();
        let sdu_packing_us = spec.codec.sdu_interval_us().saturating_sub(codec_frame_us);
        let transport_latency_us = spec.link.estimated_transport_latency_us(&spec.codec);
        let presentation_delay_us = spec.link.presentation_delay_us;
        let controller_processing_us = spec.link.controller_processing_us;
        let host_ipc_us = spec.link.host_ipc_us;
        let total_one_way_us = codec_frame_us
            .saturating_add(codec_algorithmic_delay_us)
            .saturating_add(sdu_packing_us)
            .saturating_add(presentation_delay_us)
            .saturating_add(controller_processing_us)
            .saturating_add(host_ipc_us);
        let total_one_way_samples = us_to_samples_ceil(total_one_way_us, self.daw_sample_rate_hz);
        let round_trip_us = match spec.link.transport_mode {
            IsoTransportMode::CisUnicast => total_one_way_us.saturating_mul(2),
            IsoTransportMode::BisBroadcast => 0,
        };
        let risk_level = classify_risk(total_one_way_us, spec.link.transport_mode);
        let jitter_buffer_frames = compute_jitter_buffer_frames(
            codec_frame_us,
            transport_latency_us,
            spec.clock_drift_ppm,
        );
        Ok(IsoLatencyBudget {
            codec_frame_us,
            codec_algorithmic_delay_us,
            sdu_packing_us,
            transport_latency_us,
            presentation_delay_us,
            controller_processing_us,
            host_ipc_us,
            total_one_way_us,
            total_one_way_samples,
            round_trip_us,
            risk_level,
            jitter_buffer_frames,
        })
    }

    pub fn build_group_sync_report(
        &self,
        group_id: u8,
    ) -> Result<IsoGroupSyncReport, LeAudioIsoError> {
        let mut group_specs: Vec<&IsoEndpointSpec> = self
            .endpoints
            .values()
            .filter(|spec| spec.group_id == group_id)
            .collect();
        if group_specs.is_empty() {
            return Err(LeAudioIsoError::EmptyGroup(group_id));
        }
        group_specs.sort_by(|a, b| a.endpoint_id.cmp(&b.endpoint_id));

        let mut endpoint_budgets = BTreeMap::new();
        let mut participating_endpoints = BTreeSet::new();
        let mut risk_summary = BTreeMap::new();
        let mut min_latency_us = u32::MAX;
        let mut max_latency_us = 0_u32;

        for spec in &group_specs {
            let budget = self.compute_endpoint_budget(&spec.endpoint_id)?;
            min_latency_us = min_latency_us.min(budget.total_one_way_us);
            max_latency_us = max_latency_us.max(budget.total_one_way_us);
            risk_summary.insert(spec.endpoint_id.clone(), budget.risk_level);
            participating_endpoints.insert(spec.endpoint_id.clone());
            endpoint_budgets.insert(spec.endpoint_id.clone(), budget);
        }

        let inter_endpoint_skew_us = max_latency_us.saturating_sub(min_latency_us);
        if inter_endpoint_skew_us > self.max_allowed_skew_us {
            return Err(LeAudioIsoError::ExcessiveInterEndpointSkew {
                skew_us: inter_endpoint_skew_us,
                limit_us: self.max_allowed_skew_us,
            });
        }

        let daw_quantum_us =
            samples_to_us_round(self.daw_buffer_frames, self.daw_sample_rate_hz).max(1);
        let mut compensation_plans = BTreeMap::new();
        for spec in &group_specs {
            if let Some(budget) = endpoint_budgets.get(&spec.endpoint_id) {
                let comp_us = max_latency_us.saturating_sub(budget.total_one_way_us);
                let comp_samples = us_to_samples_ceil(comp_us, self.daw_sample_rate_hz);
                let quantum_count = comp_us / daw_quantum_us;
                let residual_phase_us =
                    i64::from(comp_us) - i64::from(quantum_count.saturating_mul(daw_quantum_us));
                let plan = DawCompensationPlan {
                    endpoint_id: spec.endpoint_id.clone(),
                    transport_mode: spec.link.transport_mode,
                    one_way_latency_us: budget.total_one_way_us,
                    compensation_delay_us: comp_us,
                    compensation_samples: comp_samples,
                    daw_buffer_quantum_count: quantum_count,
                    residual_phase_us,
                    aligned_to_reference_us: max_latency_us,
                };
                compensation_plans.insert(spec.endpoint_id.clone(), plan);
            }
        }

        Ok(IsoGroupSyncReport {
            group_id,
            transport_mode: group_specs[0].link.transport_mode,
            reference_latency_us: max_latency_us,
            max_endpoint_latency_us: max_latency_us,
            min_endpoint_latency_us: min_latency_us,
            inter_endpoint_skew_us,
            endpoint_budgets,
            compensation_plans,
            participating_endpoints,
            risk_summary,
        })
    }

    pub fn estimate_drift_samples_over_sec(
        &self,
        endpoint_id: &str,
        duration_sec: u64,
    ) -> Result<f64, LeAudioIsoError> {
        let spec = self
            .endpoints
            .get(endpoint_id)
            .ok_or_else(|| LeAudioIsoError::EndpointNotFound(endpoint_id.to_owned()))?;
        let drift_ratio = spec.clock_drift_ppm.abs() / 1_000_000.0;
        let drift_samples = drift_ratio * (self.daw_sample_rate_hz as f64) * (duration_sec as f64);
        Ok(drift_samples)
    }

    pub fn recommended_resync_interval_sec(
        &self,
        endpoint_id: &str,
        max_drift_us: u32,
    ) -> Result<u64, LeAudioIsoError> {
        if max_drift_us == 0 {
            return Err(LeAudioIsoError::InvalidDriftThreshold(max_drift_us));
        }
        let spec = self
            .endpoints
            .get(endpoint_id)
            .ok_or_else(|| LeAudioIsoError::EndpointNotFound(endpoint_id.to_owned()))?;
        let abs_ppm = spec.clock_drift_ppm.abs();
        if abs_ppm < 1e-6 {
            return Ok(86_400);
        }
        let seconds = (f64::from(max_drift_us) / abs_ppm).floor();
        if seconds < 1.0 {
            Ok(1)
        } else {
            Ok(seconds.min(86_400.0) as u64)
        }
    }
}

fn is_supported_sample_rate(sample_rate_hz: u32) -> bool {
    matches!(
        sample_rate_hz,
        8_000 | 16_000 | 24_000 | 32_000 | 44_100 | 48_000 | 96_000
    )
}

fn us_to_samples_ceil(duration_us: u32, sample_rate_hz: u32) -> u64 {
    let numerator = u64::from(duration_us) * u64::from(sample_rate_hz);
    numerator.div_ceil(1_000_000)
}

fn samples_to_us_round(samples: u32, sample_rate_hz: u32) -> u32 {
    if sample_rate_hz == 0 {
        return 0;
    }
    let numerator = u64::from(samples) * 1_000_000 + u64::from(sample_rate_hz) / 2;
    (numerator / u64::from(sample_rate_hz)).min(u64::from(u32::MAX)) as u32
}

fn classify_risk(total_one_way_us: u32, mode: IsoTransportMode) -> SyncRiskLevel {
    let (elevated, critical) = match mode {
        IsoTransportMode::CisUnicast => (30_000, 45_000),
        IsoTransportMode::BisBroadcast => (45_000, 65_000),
    };
    if total_one_way_us >= critical {
        SyncRiskLevel::Critical
    } else if total_one_way_us >= elevated {
        SyncRiskLevel::Elevated
    } else {
        SyncRiskLevel::Nominal
    }
}

fn compute_jitter_buffer_frames(
    codec_frame_us: u32,
    transport_latency_us: u32,
    clock_drift_ppm: f64,
) -> u32 {
    let ratio = transport_latency_us.div_ceil(codec_frame_us.max(1));
    let drift_margin = if clock_drift_ppm.abs() > 40.0 { 2 } else { 1 };
    ratio.max(1).saturating_add(drift_margin)
}

#[cfg(test)]
mod tests;
