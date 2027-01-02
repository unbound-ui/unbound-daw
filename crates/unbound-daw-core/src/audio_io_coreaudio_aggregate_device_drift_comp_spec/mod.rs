use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum AsrcQualityTier {
    LowLatencyDraft,
    Balanced,
    HighQualityMastering,
    UltraTransparent,
}

impl AsrcQualityTier {
    pub fn latency_frames(self, sample_rate_hz: u32) -> u32 {
        let base_48k: u32 = match self {
            Self::LowLatencyDraft => 16,
            Self::Balanced => 48,
            Self::HighQualityMastering => 128,
            Self::UltraTransparent => 256,
        };
        let scaled = (u64::from(base_48k) * u64::from(sample_rate_hz) + 47_999) / 48_000;
        if scaled == 0 { 1 } else { scaled as u32 }
    }

    pub fn cpu_cost_factor_x100(self) -> u32 {
        match self {
            Self::LowLatencyDraft => 100,
            Self::Balanced => 165,
            Self::HighQualityMastering => 290,
            Self::UltraTransparent => 460,
        }
    }

    pub fn passband_ripple_mdbg(self) -> u32 {
        match self {
            Self::LowLatencyDraft => 120,
            Self::Balanced => 35,
            Self::HighQualityMastering => 8,
            Self::UltraTransparent => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClockSelectionPolicy {
    PreferExplicitThenStability,
    LowestSafetyOffset,
    HighestChannelCount,
    LexicographicalFirst,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AggregateSubDeviceConfig {
    pub device_id: String,
    pub display_name: String,
    pub clock_domain_id: String,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub safety_offset_frames: u32,
    pub input_channels: u32,
    pub output_channels: u32,
    pub clock_stability_ppm: u32,
    pub supports_drift_correction: bool,
    pub requested_drift_correction: bool,
    pub requested_asrc_tier: Option<AsrcQualityTier>,
    pub channel_order_index: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AggregateDevicePlanRequest {
    pub aggregate_uid: String,
    pub aggregate_name: String,
    pub preferred_master_device_id: Option<String>,
    pub policy: ClockSelectionPolicy,
    pub default_asrc_tier: AsrcQualityTier,
    pub master_first_in_channel_map: bool,
    pub sub_devices: Vec<AggregateSubDeviceConfig>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClockDomainTopology {
    pub domains: BTreeMap<String, BTreeSet<String>>,
    pub domain_count: usize,
    pub is_single_clock_domain: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubDeviceDriftDecision {
    pub device_id: String,
    pub clock_domain_id: String,
    pub is_master_clock: bool,
    pub same_domain_as_master: bool,
    pub drift_correction_enabled: bool,
    pub forced_drift_correction: bool,
    pub redundant_drift_cleared: bool,
    pub asrc_tier: Option<AsrcQualityTier>,
    pub asrc_latency_frames: u32,
    pub estimated_cpu_cost_x100: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChannelRange {
    pub start: u32,
    pub count: u32,
    pub end_exclusive: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubDeviceChannelMap {
    pub device_id: String,
    pub input_range: ChannelRange,
    pub output_range: ChannelRange,
    pub order_rank: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubDeviceSafetyAlignment {
    pub device_id: String,
    pub base_safety_offset_frames: u32,
    pub asrc_latency_frames: u32,
    pub effective_safety_offset_frames: u32,
    pub alignment_padding_frames: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AggregateDevicePlan {
    pub aggregate_uid: String,
    pub aggregate_name: String,
    pub master_device_id: String,
    pub master_clock_domain_id: String,
    pub nominal_sample_rate_hz: u32,
    pub common_buffer_frames: u32,
    pub topology: ClockDomainTopology,
    pub drift_decisions: Vec<SubDeviceDriftDecision>,
    pub channel_maps: Vec<SubDeviceChannelMap>,
    pub total_input_channels: u32,
    pub total_output_channels: u32,
    pub safety_alignments: Vec<SubDeviceSafetyAlignment>,
    pub max_base_safety_offset_frames: u32,
    pub aggregate_safety_offset_frames: u32,
    pub aggregate_safety_offset_ms: f64,
    pub drift_compensated_device_count: usize,
    pub total_asrc_cpu_cost_x100: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AggregateSpecError {
    EmptyAggregateUid,
    EmptyAggregateName,
    NoSubDevices,
    EmptyDeviceId,
    EmptyClockDomainId(String),
    DuplicateDeviceId(String),
    InvalidSampleRate {
        device_id: String,
        sample_rate_hz: u32,
    },
    SampleRateMismatch {
        target_hz: u32,
        device_id: String,
        actual_hz: u32,
    },
    InvalidBufferFrames {
        device_id: String,
        buffer_frames: u32,
    },
    NoAudioChannels,
    PreferredMasterNotFound(String),
    DriftCorrectionUnsupported {
        device_id: String,
        clock_domain_id: String,
        master_domain_id: String,
    },
    NumericOverflow(String),
}

impl fmt::Display for AggregateSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAggregateUid => write!(f, "聚合设备标识为空"),
            Self::EmptyAggregateName => write!(f, "聚合设备名称为空"),
            Self::NoSubDevices => write!(f, "聚合设备至少需要包含一个子设备"),
            Self::EmptyDeviceId => write!(f, "存在子设备标识为空"),
            Self::EmptyClockDomainId(id) => {
                write!(f, "子设备 {id} 的时钟域标识为空")
            }
            Self::DuplicateDeviceId(id) => {
                write!(f, "检测到重复的子设备标识：{id}")
            }
            Self::InvalidSampleRate {
                device_id,
                sample_rate_hz,
            } => write!(
                f,
                "子设备 {device_id} 采样率无效：{sample_rate_hz} Hz，必须大于 0"
            ),
            Self::SampleRateMismatch {
                target_hz,
                device_id,
                actual_hz,
            } => write!(
                f,
                "子设备 {device_id} 采样率不一致：基准 {target_hz} Hz，实际 {actual_hz} Hz"
            ),
            Self::InvalidBufferFrames {
                device_id,
                buffer_frames,
            } => write!(
                f,
                "子设备 {device_id} 缓冲帧数无效：{buffer_frames}，必须大于 0"
            ),
            Self::NoAudioChannels => {
                write!(f, "聚合设备输入与输出总通道数均为 0")
            }
            Self::PreferredMasterNotFound(id) => {
                write!(f, "指定的主时钟子设备不存在：{id}")
            }
            Self::DriftCorrectionUnsupported {
                device_id,
                clock_domain_id,
                master_domain_id,
            } => write!(
                f,
                "非同源子设备 {device_id}（时钟域 {clock_domain_id}，主时钟域 {master_domain_id}）不支持漂移补偿"
            ),
            Self::NumericOverflow(context) => {
                write!(f, "数值计算溢出：{context}")
            }
        }
    }
}

impl std::error::Error for AggregateSpecError {}

pub fn validate_clock_domain_topology(
    sub_devices: &[AggregateSubDeviceConfig],
) -> Result<ClockDomainTopology, AggregateSpecError> {
    if sub_devices.is_empty() {
        return Err(AggregateSpecError::NoSubDevices);
    }

    let mut seen_ids = BTreeSet::new();
    let mut domains: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut total_io_channels: u32 = 0;
    let first_sample_rate = sub_devices[0].sample_rate_hz;

    for dev in sub_devices {
        if dev.device_id.trim().is_empty() {
            return Err(AggregateSpecError::EmptyDeviceId);
        }
        if !seen_ids.insert(dev.device_id.clone()) {
            return Err(AggregateSpecError::DuplicateDeviceId(dev.device_id.clone()));
        }
        if dev.clock_domain_id.trim().is_empty() {
            return Err(AggregateSpecError::EmptyClockDomainId(
                dev.device_id.clone(),
            ));
        }
        if dev.sample_rate_hz == 0 {
            return Err(AggregateSpecError::InvalidSampleRate {
                device_id: dev.device_id.clone(),
                sample_rate_hz: dev.sample_rate_hz,
            });
        }
        if dev.sample_rate_hz != first_sample_rate {
            return Err(AggregateSpecError::SampleRateMismatch {
                target_hz: first_sample_rate,
                device_id: dev.device_id.clone(),
                actual_hz: dev.sample_rate_hz,
            });
        }
        if dev.buffer_frames == 0 {
            return Err(AggregateSpecError::InvalidBufferFrames {
                device_id: dev.device_id.clone(),
                buffer_frames: dev.buffer_frames,
            });
        }

        let dev_io = dev
            .input_channels
            .checked_add(dev.output_channels)
            .ok_or_else(|| AggregateSpecError::NumericOverflow(dev.device_id.clone()))?;
        total_io_channels = total_io_channels
            .checked_add(dev_io)
            .ok_or_else(|| AggregateSpecError::NumericOverflow("聚合总通道数".to_string()))?;

        domains
            .entry(dev.clock_domain_id.clone())
            .or_default()
            .insert(dev.device_id.clone());
    }

    if total_io_channels == 0 {
        return Err(AggregateSpecError::NoAudioChannels);
    }

    let domain_count = domains.len();
    Ok(ClockDomainTopology {
        domains,
        domain_count,
        is_single_clock_domain: domain_count == 1,
    })
}

fn select_master_index(request: &AggregateDevicePlanRequest) -> Result<usize, AggregateSpecError> {
    if let Some(preferred_id) = &request.preferred_master_device_id {
        if let Some((idx, _)) = request
            .sub_devices
            .iter()
            .enumerate()
            .find(|(_, d)| &d.device_id == preferred_id)
        {
            return Ok(idx);
        }
        return Err(AggregateSpecError::PreferredMasterNotFound(
            preferred_id.clone(),
        ));
    }

    let mut best_idx = 0usize;
    for (idx, candidate) in request.sub_devices.iter().enumerate().skip(1) {
        let current = &request.sub_devices[best_idx];
        let take_candidate = match request.policy {
            ClockSelectionPolicy::PreferExplicitThenStability => {
                (
                    candidate.clock_stability_ppm,
                    candidate.safety_offset_frames,
                    candidate.device_id.as_str(),
                ) < (
                    current.clock_stability_ppm,
                    current.safety_offset_frames,
                    current.device_id.as_str(),
                )
            }
            ClockSelectionPolicy::LowestSafetyOffset => {
                (
                    candidate.safety_offset_frames,
                    candidate.clock_stability_ppm,
                    candidate.device_id.as_str(),
                ) < (
                    current.safety_offset_frames,
                    current.clock_stability_ppm,
                    current.device_id.as_str(),
                )
            }
            ClockSelectionPolicy::HighestChannelCount => {
                let cand_total =
                    u64::from(candidate.input_channels) + u64::from(candidate.output_channels);
                let curr_total =
                    u64::from(current.input_channels) + u64::from(current.output_channels);
                (
                    std::cmp::Reverse(cand_total),
                    candidate.clock_stability_ppm,
                    candidate.device_id.as_str(),
                ) < (
                    std::cmp::Reverse(curr_total),
                    current.clock_stability_ppm,
                    current.device_id.as_str(),
                )
            }
            ClockSelectionPolicy::LexicographicalFirst => {
                candidate.device_id.as_str() < current.device_id.as_str()
            }
        };
        if take_candidate {
            best_idx = idx;
        }
    }

    Ok(best_idx)
}

pub fn build_aggregate_device_plan(
    request: &AggregateDevicePlanRequest,
) -> Result<AggregateDevicePlan, AggregateSpecError> {
    if request.aggregate_uid.trim().is_empty() {
        return Err(AggregateSpecError::EmptyAggregateUid);
    }
    if request.aggregate_name.trim().is_empty() {
        return Err(AggregateSpecError::EmptyAggregateName);
    }

    let topology = validate_clock_domain_topology(&request.sub_devices)?;
    let master_idx = select_master_index(request)?;
    let master = &request.sub_devices[master_idx];
    let nominal_sample_rate_hz = master.sample_rate_hz;
    let common_buffer_frames = request
        .sub_devices
        .iter()
        .map(|d| d.buffer_frames)
        .max()
        .ok_or(AggregateSpecError::NoSubDevices)?;

    let mut drift_decisions = Vec::with_capacity(request.sub_devices.len());
    let mut asrc_latency_by_id: BTreeMap<String, u32> = BTreeMap::new();
    let mut drift_compensated_device_count = 0usize;
    let mut total_asrc_cpu_cost_x100: u32 = 0;

    for (idx, dev) in request.sub_devices.iter().enumerate() {
        let is_master_clock = idx == master_idx;
        let same_domain_as_master = dev.clock_domain_id == master.clock_domain_id;

        if is_master_clock || same_domain_as_master {
            let redundant_drift_cleared = dev.requested_drift_correction;
            asrc_latency_by_id.insert(dev.device_id.clone(), 0);
            drift_decisions.push(SubDeviceDriftDecision {
                device_id: dev.device_id.clone(),
                clock_domain_id: dev.clock_domain_id.clone(),
                is_master_clock,
                same_domain_as_master,
                drift_correction_enabled: false,
                forced_drift_correction: false,
                redundant_drift_cleared,
                asrc_tier: None,
                asrc_latency_frames: 0,
                estimated_cpu_cost_x100: 0,
            });
        } else {
            if !dev.supports_drift_correction {
                return Err(AggregateSpecError::DriftCorrectionUnsupported {
                    device_id: dev.device_id.clone(),
                    clock_domain_id: dev.clock_domain_id.clone(),
                    master_domain_id: master.clock_domain_id.clone(),
                });
            }
            let tier = match dev.requested_asrc_tier {
                Some(selected) => selected,
                None => request.default_asrc_tier,
            };
            let latency = tier.latency_frames(nominal_sample_rate_hz);
            let cpu_cost = tier.cpu_cost_factor_x100();
            total_asrc_cpu_cost_x100 =
                total_asrc_cpu_cost_x100
                    .checked_add(cpu_cost)
                    .ok_or_else(|| {
                        AggregateSpecError::NumericOverflow("ASRC CPU 开销总计".to_string())
                    })?;
            drift_compensated_device_count += 1;
            asrc_latency_by_id.insert(dev.device_id.clone(), latency);
            drift_decisions.push(SubDeviceDriftDecision {
                device_id: dev.device_id.clone(),
                clock_domain_id: dev.clock_domain_id.clone(),
                is_master_clock: false,
                same_domain_as_master: false,
                drift_correction_enabled: true,
                forced_drift_correction: !dev.requested_drift_correction,
                redundant_drift_cleared: false,
                asrc_tier: Some(tier),
                asrc_latency_frames: latency,
                estimated_cpu_cost_x100: cpu_cost,
            });
        }
    }

    let mut ordered_indices: Vec<usize> = (0..request.sub_devices.len()).collect();
    ordered_indices.sort_by(|&a, &b| {
        let dev_a = &request.sub_devices[a];
        let dev_b = &request.sub_devices[b];
        let master_key_a = if request.master_first_in_channel_map && a == master_idx {
            0u8
        } else {
            1u8
        };
        let master_key_b = if request.master_first_in_channel_map && b == master_idx {
            0u8
        } else {
            1u8
        };
        (
            master_key_a,
            dev_a.channel_order_index,
            dev_a.device_id.as_str(),
        )
            .cmp(&(
                master_key_b,
                dev_b.channel_order_index,
                dev_b.device_id.as_str(),
            ))
    });

    let mut channel_maps = Vec::with_capacity(ordered_indices.len());
    let mut next_in: u32 = 0;
    let mut next_out: u32 = 0;

    for (order_rank, idx) in ordered_indices.iter().enumerate() {
        let dev = &request.sub_devices[*idx];
        let in_end = next_in
            .checked_add(dev.input_channels)
            .ok_or_else(|| AggregateSpecError::NumericOverflow("聚合输入通道偏移".to_string()))?;
        let out_end = next_out
            .checked_add(dev.output_channels)
            .ok_or_else(|| AggregateSpecError::NumericOverflow("聚合输出通道偏移".to_string()))?;
        channel_maps.push(SubDeviceChannelMap {
            device_id: dev.device_id.clone(),
            input_range: ChannelRange {
                start: next_in,
                count: dev.input_channels,
                end_exclusive: in_end,
            },
            output_range: ChannelRange {
                start: next_out,
                count: dev.output_channels,
                end_exclusive: out_end,
            },
            order_rank,
        });
        next_in = in_end;
        next_out = out_end;
    }

    let mut max_base_safety_offset_frames: u32 = 0;
    let mut aggregate_safety_offset_frames: u32 = 0;
    let mut effective_by_device: Vec<(String, u32, u32, u32)> =
        Vec::with_capacity(request.sub_devices.len());

    for dev in &request.sub_devices {
        let asrc_latency = match asrc_latency_by_id.get(&dev.device_id).copied() {
            Some(v) => v,
            None => 0,
        };
        let effective = dev
            .safety_offset_frames
            .checked_add(asrc_latency)
            .ok_or_else(|| AggregateSpecError::NumericOverflow("合并安全偏移帧数".to_string()))?;
        if dev.safety_offset_frames > max_base_safety_offset_frames {
            max_base_safety_offset_frames = dev.safety_offset_frames;
        }
        if effective > aggregate_safety_offset_frames {
            aggregate_safety_offset_frames = effective;
        }
        effective_by_device.push((
            dev.device_id.clone(),
            dev.safety_offset_frames,
            asrc_latency,
            effective,
        ));
    }

    let safety_alignments = effective_by_device
        .into_iter()
        .map(
            |(device_id, base_safety_offset_frames, asrc_latency_frames, effective)| {
                SubDeviceSafetyAlignment {
                    device_id,
                    base_safety_offset_frames,
                    asrc_latency_frames,
                    effective_safety_offset_frames: effective,
                    alignment_padding_frames: aggregate_safety_offset_frames - effective,
                }
            },
        )
        .collect();

    let aggregate_safety_offset_ms =
        (f64::from(aggregate_safety_offset_frames) * 1_000.0) / f64::from(nominal_sample_rate_hz);

    Ok(AggregateDevicePlan {
        aggregate_uid: request.aggregate_uid.clone(),
        aggregate_name: request.aggregate_name.clone(),
        master_device_id: master.device_id.clone(),
        master_clock_domain_id: master.clock_domain_id.clone(),
        nominal_sample_rate_hz,
        common_buffer_frames,
        topology,
        drift_decisions,
        channel_maps,
        total_input_channels: next_in,
        total_output_channels: next_out,
        safety_alignments,
        max_base_safety_offset_frames,
        aggregate_safety_offset_frames,
        aggregate_safety_offset_ms,
        drift_compensated_device_count,
        total_asrc_cpu_cost_x100,
    })
}

#[cfg(test)]
mod tests;
