use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const DEFAULT_MAX_ABS_PPM: f64 = 500.0;
const DEFAULT_CONVERGED_RESIDUAL_FRAMES: f64 = 0.75;
const DEFAULT_CONVERGED_PPM_SPREAD: f64 = 5.0;
const DEFAULT_JUMP_THRESHOLD_FRAMES: f64 = 64.0;
const MIN_REGRESSION_SAMPLES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioTransportKind {
    Pci,
    Thunderbolt,
    Avb,
    BuiltIn,
    UsbIsochronous,
    Virtual,
    Bluetooth,
}

impl AudioTransportKind {
    pub fn clock_priority_rank(self) -> u8 {
        match self {
            Self::Pci => 0,
            Self::Thunderbolt => 1,
            Self::Avb => 2,
            Self::BuiltIn => 3,
            Self::UsbIsochronous => 4,
            Self::Virtual => 5,
            Self::Bluetooth => 6,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pci => "PCIe声卡总线",
            Self::Thunderbolt => "雷雳音频接口",
            Self::Avb => "AVB网络音频",
            Self::BuiltIn => "内置音频控制器",
            Self::UsbIsochronous => "USB等时传输声卡",
            Self::Virtual => "虚拟音频驱动",
            Self::Bluetooth => "蓝牙音频链路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AsrcQualityTier {
    LowLatencyLinear,
    BalancedPolyphase,
    MasteringSinc,
}

impl AsrcQualityTier {
    pub fn extra_latency_frames(self) -> u32 {
        match self {
            Self::LowLatencyLinear => 4,
            Self::BalancedPolyphase => 32,
            Self::MasteringSinc => 128,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowLatencyLinear => "低延迟线性插值",
            Self::BalancedPolyphase => "均衡多相重采样",
            Self::MasteringSinc => "母带级Sinc重采样",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelDirection {
    Input,
    Output,
}

impl ChannelDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HotUnplugChannelPolicy {
    PreserveSlotsWithSilence,
    CompactAndReorder,
}

impl HotUnplugChannelPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreserveSlotsWithSilence => "保留槽位并静音占位",
            Self::CompactAndReorder => "紧缩重排在线通道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockDriftHealth {
    InsufficientSamples,
    Converging,
    Locked,
    ExcessiveDrift,
    ClockJumpDetected,
}

impl ClockDriftHealth {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InsufficientSamples => "采样窗口不足",
            Self::Converging => "漂移估算收敛中",
            Self::Locked => "时钟漂移已锁定",
            Self::ExcessiveDrift => "时钟漂移超限",
            Self::ClockJumpDetected => "检测到时钟跳变",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RingBufferWatermarkState {
    Underrun,
    LowWatermark,
    Nominal,
    HighWatermark,
    Overrun,
}

impl RingBufferWatermarkState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Underrun => "欠载下溢",
            Self::LowWatermark => "低水位预警",
            Self::Nominal => "稳态正常水位",
            Self::HighWatermark => "高水位预警",
            Self::Overrun => "过载上溢",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AggregateHealthState {
    Healthy,
    DegradedSlaveOffline,
    DegradedMasterFailover,
    HaltedNoOnlineDevice,
}

impl AggregateHealthState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "聚合设备运行正常",
            Self::DegradedSlaveOffline => "从设备离线降级运行",
            Self::DegradedMasterFailover => "主时钟切换后降级运行",
            Self::HaltedNoOnlineDevice => "无在线设备已停机",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AggregateClockError {
    EmptySubDeviceList,
    DuplicateDeviceUid {
        device_uid: String,
    },
    DeviceNotFound {
        device_uid: String,
    },
    NoOnlineDeviceForMaster,
    InvalidSampleRate {
        device_uid: String,
        sample_rate_hz: u32,
    },
    SampleRateMismatch {
        device_uid: String,
        required_hz: u32,
        actual_hz: u32,
    },
    InvalidStabilityPpm {
        device_uid: String,
        ppm: f64,
    },
    InvalidWindowCapacity {
        capacity: usize,
    },
    NonMonotonicTimestamp {
        previous_master_frames: f64,
        current_master_frames: f64,
    },
    InvalidTimestampValue {
        field_name: &'static str,
    },
    InvalidRingBufferSpec {
        reason: String,
    },
    InvalidPiControllerConfig {
        reason: String,
    },
    InvalidStepParameter {
        reason: String,
    },
}

impl fmt::Display for AggregateClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySubDeviceList => {
                write!(f, "聚合设备子声卡列表为空，无法完成主时钟选举与通道映射")
            }
            Self::DuplicateDeviceUid { device_uid } => {
                write!(f, "存在重复的子声卡唯一标识：{}", device_uid)
            }
            Self::DeviceNotFound { device_uid } => {
                write!(f, "未找到指定的子声卡唯一标识：{}", device_uid)
            }
            Self::NoOnlineDeviceForMaster => {
                write!(f, "当前没有任何在线子声卡可供选举为主时钟源")
            }
            Self::InvalidSampleRate {
                device_uid,
                sample_rate_hz,
            } => {
                write!(
                    f,
                    "子声卡 {} 的标称采样率无效：{} 赫兹",
                    device_uid, sample_rate_hz
                )
            }
            Self::SampleRateMismatch {
                device_uid,
                required_hz,
                actual_hz,
            } => {
                write!(
                    f,
                    "子声卡 {} 标称采样率不匹配：要求 {} 赫兹，实际 {} 赫兹",
                    device_uid, required_hz, actual_hz
                )
            }
            Self::InvalidStabilityPpm { device_uid, ppm } => {
                write!(
                    f,
                    "子声卡 {} 的时钟稳定度指标无效：{} 百万分比",
                    device_uid, ppm
                )
            }
            Self::InvalidWindowCapacity { capacity } => {
                write!(
                    f,
                    "滑动回归窗口容量无效：{}，至少需要 {} 个采样点",
                    capacity, MIN_REGRESSION_SAMPLES
                )
            }
            Self::NonMonotonicTimestamp {
                previous_master_frames,
                current_master_frames,
            } => {
                write!(
                    f,
                    "主设备时间戳未严格递增：前次 {:.3} 帧，当前 {:.3} 帧",
                    previous_master_frames, current_master_frames
                )
            }
            Self::InvalidTimestampValue { field_name } => {
                write!(f, "双设备时间戳字段 {} 包含非有限数值或非法值", field_name)
            }
            Self::InvalidRingBufferSpec { reason } => {
                write!(f, "弹性环形缓冲配置非法：{}", reason)
            }
            Self::InvalidPiControllerConfig { reason } => {
                write!(f, "异步重采样控制器参数非法：{}", reason)
            }
            Self::InvalidStepParameter { reason } => {
                write!(f, "闭环步进参数非法：{}", reason)
            }
        }
    }
}

impl std::error::Error for AggregateClockError {}

#[derive(Debug, Clone, PartialEq)]
pub struct CoreAudioSubDeviceSpec {
    pub device_uid: String,
    pub device_name: String,
    pub transport_type: AudioTransportKind,
    pub clock_domain_id: u32,
    pub has_external_word_clock: bool,
    pub nominal_sample_rate_hz: u32,
    pub input_channels: u16,
    pub output_channels: u16,
    pub safety_offset_frames: u32,
    pub hardware_latency_frames: u32,
    pub clock_stability_ppm: f64,
    pub online: bool,
}

impl CoreAudioSubDeviceSpec {
    pub fn validate(&self) -> Result<(), AggregateClockError> {
        if self.device_uid.trim().is_empty() {
            return Err(AggregateClockError::DeviceNotFound {
                device_uid: String::from("空标识"),
            });
        }
        if self.nominal_sample_rate_hz < 8_000 || self.nominal_sample_rate_hz > 768_000 {
            return Err(AggregateClockError::InvalidSampleRate {
                device_uid: self.device_uid.clone(),
                sample_rate_hz: self.nominal_sample_rate_hz,
            });
        }
        if !self.clock_stability_ppm.is_finite() || self.clock_stability_ppm < 0.0 {
            return Err(AggregateClockError::InvalidStabilityPpm {
                device_uid: self.device_uid.clone(),
                ppm: self.clock_stability_ppm,
            });
        }
        Ok(())
    }

    pub fn total_channels(&self) -> u32 {
        u32::from(self.input_channels) + u32::from(self.output_channels)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockMasterElectionPolicy {
    pub preferred_master_uid: Option<String>,
    pub prefer_external_word_clock: bool,
    pub same_clock_domain_exempt_drift: bool,
    pub default_asrc_quality: AsrcQualityTier,
    pub drift_override_by_uid: BTreeMap<String, bool>,
}

impl Default for ClockMasterElectionPolicy {
    fn default() -> Self {
        Self {
            preferred_master_uid: None,
            prefer_external_word_clock: true,
            same_clock_domain_exempt_drift: true,
            default_asrc_quality: AsrcQualityTier::BalancedPolyphase,
            drift_override_by_uid: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubDeviceDriftDecision {
    pub device_uid: String,
    pub is_clock_master: bool,
    pub shares_master_clock_domain: bool,
    pub drift_correction_enabled: bool,
    pub asrc_quality: Option<AsrcQualityTier>,
    pub override_applied: bool,
    pub warning_diagnostic: Option<String>,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockElectionPlan {
    pub master_device_uid: String,
    pub master_clock_domain_id: u32,
    pub master_election_reason: String,
    pub decisions: BTreeMap<String, SubDeviceDriftDecision>,
}

fn master_candidate_key(
    dev: &CoreAudioSubDeviceSpec,
    prefer_external_word_clock: bool,
) -> (u8, u8, u64, u32, String) {
    let ext_rank = if prefer_external_word_clock && dev.has_external_word_clock {
        0
    } else {
        1
    };
    let transport_rank = dev.transport_type.clock_priority_rank();
    let stability_scaled = (dev.clock_stability_ppm * 1_000.0).round() as u64;
    let inv_channels = u32::MAX.saturating_sub(dev.total_channels());
    (
        ext_rank,
        transport_rank,
        stability_scaled,
        inv_channels,
        dev.device_uid.clone(),
    )
}

pub fn elect_clock_master_and_drift_policy(
    devices: &[CoreAudioSubDeviceSpec],
    policy: &ClockMasterElectionPolicy,
) -> Result<ClockElectionPlan, AggregateClockError> {
    if devices.is_empty() {
        return Err(AggregateClockError::EmptySubDeviceList);
    }

    let mut seen_uids = BTreeSet::new();
    let mut reference_rate_hz: Option<u32> = None;
    for dev in devices {
        dev.validate()?;
        if !seen_uids.insert(dev.device_uid.clone()) {
            return Err(AggregateClockError::DuplicateDeviceUid {
                device_uid: dev.device_uid.clone(),
            });
        }
        match reference_rate_hz {
            None => reference_rate_hz = Some(dev.nominal_sample_rate_hz),
            Some(req) if req != dev.nominal_sample_rate_hz => {
                return Err(AggregateClockError::SampleRateMismatch {
                    device_uid: dev.device_uid.clone(),
                    required_hz: req,
                    actual_hz: dev.nominal_sample_rate_hz,
                });
            }
            Some(_) => {}
        }
    }

    let online_devices: Vec<&CoreAudioSubDeviceSpec> =
        devices.iter().filter(|d| d.online).collect();
    if online_devices.is_empty() {
        return Err(AggregateClockError::NoOnlineDeviceForMaster);
    }

    let (master_dev, election_reason) = if let Some(pref_uid) = &policy.preferred_master_uid {
        if let Some(found) = online_devices.iter().find(|d| &d.device_uid == pref_uid) {
            (
                *found,
                format!(
                    "按显式指定策略选定在线设备 {}（{}）为主时钟源",
                    found.device_name,
                    found.transport_type.label_zh()
                ),
            )
        } else {
            let mut ranked = online_devices.clone();
            ranked.sort_by_key(|d| master_candidate_key(d, policy.prefer_external_word_clock));
            let elected = ranked[0];
            (
                elected,
                format!(
                    "指定主时钟 {} 当前不可用，自动降级选举 {}（{}，稳定度 {:.2} 百万分比）为主时钟源",
                    pref_uid,
                    elected.device_name,
                    elected.transport_type.label_zh(),
                    elected.clock_stability_ppm
                ),
            )
        }
    } else {
        let mut ranked = online_devices.clone();
        ranked.sort_by_key(|d| master_candidate_key(d, policy.prefer_external_word_clock));
        let elected = ranked[0];
        let ext_note = if policy.prefer_external_word_clock && elected.has_external_word_clock {
            "具备外部字时钟同步"
        } else {
            "采用本机晶振时钟"
        };
        (
            elected,
            format!(
                "按总线优先级与晶振稳定度选举 {}（{}，{}，稳定度 {:.2} 百万分比）为主时钟源",
                elected.device_name,
                elected.transport_type.label_zh(),
                ext_note,
                elected.clock_stability_ppm
            ),
        )
    };

    let master_uid = master_dev.device_uid.clone();
    let master_domain = master_dev.clock_domain_id;

    let mut decisions = BTreeMap::new();
    for dev in devices {
        let is_master = dev.device_uid == master_uid;
        let shares_domain = dev.clock_domain_id == master_domain;
        let default_enabled = if !dev.online || is_master {
            false
        } else {
            !(policy.same_clock_domain_exempt_drift && shares_domain)
        };

        let (enabled, override_applied, warning) = match policy
            .drift_override_by_uid
            .get(&dev.device_uid)
        {
            Some(&forced) if dev.online => {
                let warn = if is_master && forced {
                    Some(format!(
                        "告警：主时钟源 {} 被强制开启漂移补偿，已按安全红线忽略并保持关闭",
                        dev.device_uid
                    ))
                } else if !is_master && !shares_domain && !forced {
                    Some(format!(
                        "告警：独立时钟域从设备 {} 被人工关闭漂移补偿，长期运行可能产生爆音或滑帧",
                        dev.device_uid
                    ))
                } else if !is_master && shares_domain && forced {
                    Some(format!(
                        "提示：同硬件时钟域从设备 {} 被人工强制开启漂移补偿，将引入额外重采样延迟",
                        dev.device_uid
                    ))
                } else {
                    None
                };
                let effective = if is_master { false } else { forced };
                (effective, true, warn)
            }
            _ => (default_enabled, false, None),
        };

        let asrc_quality = if enabled {
            Some(policy.default_asrc_quality)
        } else {
            None
        };

        let rationale = if !dev.online {
            format!(
                "子声卡 {} 当前离线，跳过漂移补偿并暂停重采样",
                dev.device_name
            )
        } else if is_master {
            format!(
                "子声卡 {} 为聚合设备主时钟源，关闭漂移补偿以保持原生采样流",
                dev.device_name
            )
        } else if enabled {
            format!(
                "从设备 {} 处于独立时钟域（域编号 {}），启用漂移补偿与{}",
                dev.device_name,
                dev.clock_domain_id,
                policy.default_asrc_quality.label_zh()
            )
        } else if shares_domain && policy.same_clock_domain_exempt_drift {
            format!(
                "从设备 {} 与主时钟共享硬件时钟域（域编号 {}），免开漂移补偿",
                dev.device_name, dev.clock_domain_id
            )
        } else {
            format!("从设备 {} 按覆盖策略保持漂移补偿关闭", dev.device_name)
        };

        decisions.insert(
            dev.device_uid.clone(),
            SubDeviceDriftDecision {
                device_uid: dev.device_uid.clone(),
                is_clock_master: is_master,
                shares_master_clock_domain: shares_domain,
                drift_correction_enabled: enabled,
                asrc_quality,
                override_applied,
                warning_diagnostic: warning,
                rationale,
            },
        );
    }

    Ok(ClockElectionPlan {
        master_device_uid: master_uid,
        master_clock_domain_id: master_domain,
        master_election_reason: election_reason,
        decisions,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DualClockTimestampSample {
    pub sequence_id: u64,
    pub master_frames: f64,
    pub slave_frames: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PpmRegressionEstimate {
    pub sample_count: usize,
    pub raw_ppm: f64,
    pub clamped_ppm: f64,
    pub residual_rms_frames: f64,
    pub master_span_frames: f64,
    pub health: ClockDriftHealth,
    pub diagnostic: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlidingPpmRegressionEstimator {
    window_capacity: usize,
    max_abs_ppm: f64,
    jump_threshold_frames: f64,
    samples: VecDeque<DualClockTimestampSample>,
    last_estimate_ppm: f64,
    clock_jump_count: u64,
}

impl SlidingPpmRegressionEstimator {
    pub fn new(
        window_capacity: usize,
        max_abs_ppm: f64,
        jump_threshold_frames: f64,
    ) -> Result<Self, AggregateClockError> {
        if window_capacity < MIN_REGRESSION_SAMPLES {
            return Err(AggregateClockError::InvalidWindowCapacity {
                capacity: window_capacity,
            });
        }
        let safe_max_ppm = if max_abs_ppm.is_finite() && max_abs_ppm > 0.0 {
            max_abs_ppm
        } else {
            DEFAULT_MAX_ABS_PPM
        };
        let safe_jump = if jump_threshold_frames.is_finite() && jump_threshold_frames > 0.0 {
            jump_threshold_frames
        } else {
            DEFAULT_JUMP_THRESHOLD_FRAMES
        };
        Ok(Self {
            window_capacity,
            max_abs_ppm: safe_max_ppm,
            jump_threshold_frames: safe_jump,
            samples: VecDeque::with_capacity(window_capacity),
            last_estimate_ppm: 0.0,
            clock_jump_count: 0,
        })
    }

    pub fn with_defaults(window_capacity: usize) -> Result<Self, AggregateClockError> {
        Self::new(
            window_capacity,
            DEFAULT_MAX_ABS_PPM,
            DEFAULT_JUMP_THRESHOLD_FRAMES,
        )
    }

    pub fn reset(&mut self) {
        self.samples.clear();
        self.last_estimate_ppm = 0.0;
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    pub fn clock_jump_count(&self) -> u64 {
        self.clock_jump_count
    }

    pub fn push_sample(
        &mut self,
        sample: DualClockTimestampSample,
    ) -> Result<PpmRegressionEstimate, AggregateClockError> {
        if !sample.master_frames.is_finite() || sample.master_frames < 0.0 {
            return Err(AggregateClockError::InvalidTimestampValue {
                field_name: "主设备采样帧时间戳",
            });
        }
        if !sample.slave_frames.is_finite() || sample.slave_frames < 0.0 {
            return Err(AggregateClockError::InvalidTimestampValue {
                field_name: "从设备采样帧时间戳",
            });
        }

        if let Some(prev) = self.samples.back() {
            if sample.master_frames <= prev.master_frames {
                return Err(AggregateClockError::NonMonotonicTimestamp {
                    previous_master_frames: prev.master_frames,
                    current_master_frames: sample.master_frames,
                });
            }
            let dm = sample.master_frames - prev.master_frames;
            let ds = sample.slave_frames - prev.slave_frames;
            let predicted_ds = dm * (1.0 + self.last_estimate_ppm * 1.0e-6);
            if (ds - predicted_ds).abs() > self.jump_threshold_frames {
                self.clock_jump_count = self.clock_jump_count.saturating_add(1);
                self.samples.clear();
                self.samples.push_back(sample);
                return Ok(PpmRegressionEstimate {
                    sample_count: 1,
                    raw_ppm: 0.0,
                    clamped_ppm: self.last_estimate_ppm,
                    residual_rms_frames: (ds - predicted_ds).abs(),
                    master_span_frames: dm,
                    health: ClockDriftHealth::ClockJumpDetected,
                    diagnostic: format!(
                        "检测到从设备时钟跳变（偏差 {:.2} 帧超过阈值 {:.2} 帧），已重置回归窗口并沿用上次漂移估计 {:.2} 百万分比",
                        (ds - predicted_ds).abs(),
                        self.jump_threshold_frames,
                        self.last_estimate_ppm
                    ),
                });
            }
        }

        if self.samples.len() == self.window_capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
        Ok(self.estimate())
    }

    pub fn estimate(&mut self) -> PpmRegressionEstimate {
        let count = self.samples.len();
        if count < MIN_REGRESSION_SAMPLES {
            return PpmRegressionEstimate {
                sample_count: count,
                raw_ppm: 0.0,
                clamped_ppm: 0.0,
                residual_rms_frames: 0.0,
                master_span_frames: 0.0,
                health: ClockDriftHealth::InsufficientSamples,
                diagnostic: format!(
                    "回归窗口当前仅有 {} 个时间戳样本，至少需要 {} 个样本方可估算漂移率",
                    count, MIN_REGRESSION_SAMPLES
                ),
            };
        }

        let origin = self.samples[0];
        let last = self.samples[count - 1];
        let span = last.master_frames - origin.master_frames;

        let n = count as f64;
        let mut sum_x = 0.0;
        let mut sum_y = 0.0;
        for s in &self.samples {
            let x = s.master_frames - origin.master_frames;
            let y = (s.slave_frames - origin.slave_frames) - x;
            sum_x += x;
            sum_y += y;
        }
        let mean_x = sum_x / n;
        let mean_y = sum_y / n;

        let mut sxx = 0.0;
        let mut sxy = 0.0;
        for s in &self.samples {
            let x = (s.master_frames - origin.master_frames) - mean_x;
            let y = ((s.slave_frames - origin.slave_frames)
                - (s.master_frames - origin.master_frames))
                - mean_y;
            sxx += x * x;
            sxy += x * y;
        }

        let slope = if sxx > 1.0e-12 { sxy / sxx } else { 0.0 };
        let intercept = mean_y - slope * mean_x;
        let mut sq_err_sum = 0.0;
        for s in &self.samples {
            let x = s.master_frames - origin.master_frames;
            let y = (s.slave_frames - origin.slave_frames) - x;
            let err = y - (intercept + slope * x);
            sq_err_sum += err * err;
        }
        let residual_rms = (sq_err_sum / n).sqrt();
        let raw_ppm = slope * 1.0e6;
        let clamped_ppm = raw_ppm.clamp(-self.max_abs_ppm, self.max_abs_ppm);
        let delta_from_prev = (clamped_ppm - self.last_estimate_ppm).abs();
        self.last_estimate_ppm = clamped_ppm;

        let health = if raw_ppm.abs() > self.max_abs_ppm {
            ClockDriftHealth::ExcessiveDrift
        } else if count >= self.window_capacity
            && residual_rms <= DEFAULT_CONVERGED_RESIDUAL_FRAMES
            && delta_from_prev <= DEFAULT_CONVERGED_PPM_SPREAD
        {
            ClockDriftHealth::Locked
        } else {
            ClockDriftHealth::Converging
        };

        let diagnostic = format!(
            "窗口样本 {} 点，主时钟跨度 {:.1} 帧，原始漂移 {:.3} 百万分比，限幅后 {:.3} 百万分比，残差均方根 {:.4} 帧，状态：{}",
            count,
            span,
            raw_ppm,
            clamped_ppm,
            residual_rms,
            health.label_zh()
        );

        PpmRegressionEstimate {
            sample_count: count,
            raw_ppm,
            clamped_ppm,
            residual_rms_frames: residual_rms,
            master_span_frames: span,
            health,
            diagnostic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElasticRingBufferSpec {
    pub capacity_frames: u32,
    pub target_fill_frames: f64,
    pub low_watermark_frames: f64,
    pub high_watermark_frames: f64,
}

impl ElasticRingBufferSpec {
    pub fn validate(&self) -> Result<(), AggregateClockError> {
        if self.capacity_frames < 64 {
            return Err(AggregateClockError::InvalidRingBufferSpec {
                reason: format!("容量 {} 帧过小，至少需要 64 帧", self.capacity_frames),
            });
        }
        let cap = f64::from(self.capacity_frames);
        if !self.target_fill_frames.is_finite()
            || !self.low_watermark_frames.is_finite()
            || !self.high_watermark_frames.is_finite()
        {
            return Err(AggregateClockError::InvalidRingBufferSpec {
                reason: String::from("水位参数包含非有限数值"),
            });
        }
        if !(0.0 < self.low_watermark_frames
            && self.low_watermark_frames < self.target_fill_frames
            && self.target_fill_frames < self.high_watermark_frames
            && self.high_watermark_frames < cap)
        {
            return Err(AggregateClockError::InvalidRingBufferSpec {
                reason: String::from("必须满足 0 < 低水位 < 目标水位 < 高水位 < 缓冲容量"),
            });
        }
        Ok(())
    }

    pub fn classify_fill(&self, fill_frames: f64) -> RingBufferWatermarkState {
        let cap = f64::from(self.capacity_frames);
        if fill_frames <= 0.0 {
            RingBufferWatermarkState::Underrun
        } else if fill_frames >= cap {
            RingBufferWatermarkState::Overrun
        } else if fill_frames < self.low_watermark_frames {
            RingBufferWatermarkState::LowWatermark
        } else if fill_frames > self.high_watermark_frames {
            RingBufferWatermarkState::HighWatermark
        } else {
            RingBufferWatermarkState::Nominal
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AsrcPiControllerConfig {
    pub kp_ppm_per_frame: f64,
    pub ki_ppm_per_frame_sec: f64,
    pub max_integral_ppm: f64,
    pub max_total_correction_ppm: f64,
    pub max_slew_rate_ppm_per_sec: f64,
}

impl Default for AsrcPiControllerConfig {
    fn default() -> Self {
        Self {
            kp_ppm_per_frame: 25.0,
            ki_ppm_per_frame_sec: 10.0,
            max_integral_ppm: 300.0,
            max_total_correction_ppm: 600.0,
            max_slew_rate_ppm_per_sec: 1_500.0,
        }
    }
}

impl AsrcPiControllerConfig {
    pub fn validate(&self) -> Result<(), AggregateClockError> {
        let values = [
            self.kp_ppm_per_frame,
            self.ki_ppm_per_frame_sec,
            self.max_integral_ppm,
            self.max_total_correction_ppm,
            self.max_slew_rate_ppm_per_sec,
        ];
        if values.iter().any(|v| !v.is_finite()) {
            return Err(AggregateClockError::InvalidPiControllerConfig {
                reason: String::from("增益与限幅参数必须为有限实数"),
            });
        }
        if self.kp_ppm_per_frame < 0.0
            || self.ki_ppm_per_frame_sec < 0.0
            || self.max_integral_ppm <= 0.0
            || self.max_total_correction_ppm <= 0.0
            || self.max_slew_rate_ppm_per_sec <= 0.0
        {
            return Err(AggregateClockError::InvalidPiControllerConfig {
                reason: String::from("比例与积分增益不可为负，限幅与斜率上限必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsrcControlStepReport {
    pub fill_error_frames: f64,
    pub proportional_ppm: f64,
    pub integral_ppm: f64,
    pub feedforward_ppm: f64,
    pub applied_ppm: f64,
    pub resample_ratio: f64,
    pub ring_fill_frames: f64,
    pub watermark_state: RingBufferWatermarkState,
    pub underrun_count: u64,
    pub overrun_count: u64,
    pub diagnostic: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsrcDriftCompLoop {
    buffer_spec: ElasticRingBufferSpec,
    pi_config: AsrcPiControllerConfig,
    current_fill_frames: f64,
    integral_ppm: f64,
    applied_ppm: f64,
    underrun_count: u64,
    overrun_count: u64,
}

impl AsrcDriftCompLoop {
    pub fn new(
        buffer_spec: ElasticRingBufferSpec,
        pi_config: AsrcPiControllerConfig,
    ) -> Result<Self, AggregateClockError> {
        buffer_spec.validate()?;
        pi_config.validate()?;
        Ok(Self {
            current_fill_frames: buffer_spec.target_fill_frames,
            buffer_spec,
            pi_config,
            integral_ppm: 0.0,
            applied_ppm: 0.0,
            underrun_count: 0,
            overrun_count: 0,
        })
    }

    pub fn current_fill_frames(&self) -> f64 {
        self.current_fill_frames
    }

    pub fn applied_ppm(&self) -> f64 {
        self.applied_ppm
    }

    pub fn resample_ratio(&self) -> f64 {
        1.0 + self.applied_ppm * 1.0e-6
    }

    pub fn reset_to_target(&mut self) {
        self.current_fill_frames = self.buffer_spec.target_fill_frames;
        self.integral_ppm = 0.0;
        self.applied_ppm = 0.0;
    }

    pub fn step_with_measured_fill(
        &mut self,
        measured_fill_frames: f64,
        feedforward_ppm: f64,
        dt_seconds: f64,
    ) -> Result<AsrcControlStepReport, AggregateClockError> {
        if !measured_fill_frames.is_finite()
            || !feedforward_ppm.is_finite()
            || !dt_seconds.is_finite()
            || dt_seconds <= 0.0
        {
            return Err(AggregateClockError::InvalidStepParameter {
                reason: String::from("水位测量值、前馈漂移与步进时长必须为有限值且步进时长大于零"),
            });
        }

        let cap = f64::from(self.buffer_spec.capacity_frames);
        if measured_fill_frames <= 0.0 {
            self.underrun_count = self.underrun_count.saturating_add(1);
            self.current_fill_frames = 0.0;
        } else if measured_fill_frames >= cap {
            self.overrun_count = self.overrun_count.saturating_add(1);
            self.current_fill_frames = cap;
        } else {
            self.current_fill_frames = measured_fill_frames;
        }

        let fill_error = self.current_fill_frames - self.buffer_spec.target_fill_frames;
        let proportional_ppm = fill_error * self.pi_config.kp_ppm_per_frame;
        let candidate_integral = (self.integral_ppm
            + fill_error * self.pi_config.ki_ppm_per_frame_sec * dt_seconds)
            .clamp(
                -self.pi_config.max_integral_ppm,
                self.pi_config.max_integral_ppm,
            );

        let raw_target_ppm = feedforward_ppm + proportional_ppm + candidate_integral;
        let clamped_target_ppm = raw_target_ppm.clamp(
            -self.pi_config.max_total_correction_ppm,
            self.pi_config.max_total_correction_ppm,
        );

        let saturated_same_sign = (raw_target_ppm - clamped_target_ppm).abs() > 1.0e-9
            && fill_error.signum() == raw_target_ppm.signum();
        if !saturated_same_sign {
            self.integral_ppm = candidate_integral;
        }

        let max_delta = self.pi_config.max_slew_rate_ppm_per_sec * dt_seconds;
        let delta = (clamped_target_ppm - self.applied_ppm).clamp(-max_delta, max_delta);
        self.applied_ppm += delta;

        let watermark_state = self.buffer_spec.classify_fill(self.current_fill_frames);
        let resample_ratio = self.resample_ratio();
        let diagnostic = format!(
            "弹性缓冲水位 {:.2}/{:.0} 帧（误差 {:+.2} 帧，{}），重采样微调 {:+.3} 百万分比（比率 {:.8}）",
            self.current_fill_frames,
            cap,
            fill_error,
            watermark_state.label_zh(),
            self.applied_ppm,
            resample_ratio
        );

        Ok(AsrcControlStepReport {
            fill_error_frames: fill_error,
            proportional_ppm,
            integral_ppm: self.integral_ppm,
            feedforward_ppm,
            applied_ppm: self.applied_ppm,
            resample_ratio,
            ring_fill_frames: self.current_fill_frames,
            watermark_state,
            underrun_count: self.underrun_count,
            overrun_count: self.overrun_count,
            diagnostic,
        })
    }

    pub fn simulate_block(
        &mut self,
        master_block_frames: f64,
        nominal_sample_rate_hz: f64,
        true_slave_drift_ppm: f64,
        feedforward_ppm: f64,
    ) -> Result<AsrcControlStepReport, AggregateClockError> {
        if !master_block_frames.is_finite()
            || master_block_frames <= 0.0
            || !nominal_sample_rate_hz.is_finite()
            || nominal_sample_rate_hz <= 0.0
            || !true_slave_drift_ppm.is_finite()
        {
            return Err(AggregateClockError::InvalidStepParameter {
                reason: String::from("主时钟块帧数、标称采样率与真实漂移率参数无效"),
            });
        }

        let produced_slave_frames = master_block_frames * (1.0 + true_slave_drift_ppm * 1.0e-6);
        let consumed_slave_frames = master_block_frames * self.resample_ratio();
        let next_fill = self.current_fill_frames + produced_slave_frames - consumed_slave_frames;
        let dt_seconds = master_block_frames / nominal_sample_rate_hz;
        self.step_with_measured_fill(next_fill, feedforward_ppm, dt_seconds)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRouteEntry {
    pub aggregate_channel_index: u16,
    pub direction: ChannelDirection,
    pub device_uid: String,
    pub local_channel_index: u16,
    pub active: bool,
    pub muted_on_failover: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregateChannelMap {
    pub input_routes: Vec<ChannelRouteEntry>,
    pub output_routes: Vec<ChannelRouteEntry>,
}

impl AggregateChannelMap {
    pub fn active_input_count(&self) -> usize {
        self.input_routes.iter().filter(|r| r.active).count()
    }

    pub fn active_output_count(&self) -> usize {
        self.output_routes.iter().filter(|r| r.active).count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelSlotMigration {
    pub direction: ChannelDirection,
    pub device_uid: String,
    pub local_channel_index: u16,
    pub old_aggregate_index: u16,
    pub new_aggregate_index: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRemapAuditRecord {
    pub event_seq: u64,
    pub event_kind_zh: String,
    pub target_device_uid: String,
    pub target_was_master: bool,
    pub previous_master_uid: Option<String>,
    pub new_master_uid: Option<String>,
    pub policy_applied: HotUnplugChannelPolicy,
    pub muted_input_slots: Vec<u16>,
    pub muted_output_slots: Vec<u16>,
    pub remapped_slots: Vec<ChannelSlotMigration>,
    pub drift_policy_changes: Vec<String>,
    pub health_after: AggregateHealthState,
    pub diagnostic_summary: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AggregateDeviceCoordinator {
    sub_devices: Vec<CoreAudioSubDeviceSpec>,
    election_policy: ClockMasterElectionPolicy,
    channel_policy: HotUnplugChannelPolicy,
    election_plan: Option<ClockElectionPlan>,
    channel_map: AggregateChannelMap,
    health_state: AggregateHealthState,
    event_seq: u64,
    audit_log: Vec<ChannelRemapAuditRecord>,
}

fn build_channel_routes(
    devices: &[CoreAudioSubDeviceSpec],
    direction: ChannelDirection,
    policy: HotUnplugChannelPolicy,
) -> Vec<ChannelRouteEntry> {
    let mut routes = Vec::new();
    let mut agg_idx: u16 = 0;
    for dev in devices {
        let count = match direction {
            ChannelDirection::Input => dev.input_channels,
            ChannelDirection::Output => dev.output_channels,
        };
        if !dev.online && policy == HotUnplugChannelPolicy::CompactAndReorder {
            continue;
        }
        for local_ch in 0..count {
            routes.push(ChannelRouteEntry {
                aggregate_channel_index: agg_idx,
                direction,
                device_uid: dev.device_uid.clone(),
                local_channel_index: local_ch,
                active: dev.online,
                muted_on_failover: !dev.online,
            });
            agg_idx = agg_idx.saturating_add(1);
        }
    }
    routes
}

fn diff_channel_migrations(
    old_routes: &[ChannelRouteEntry],
    new_routes: &[ChannelRouteEntry],
) -> Vec<ChannelSlotMigration> {
    let mut old_lookup: BTreeMap<(ChannelDirection, String, u16), u16> = BTreeMap::new();
    for entry in old_routes {
        if entry.active {
            old_lookup.insert(
                (
                    entry.direction,
                    entry.device_uid.clone(),
                    entry.local_channel_index,
                ),
                entry.aggregate_channel_index,
            );
        }
    }

    let mut migrations = Vec::new();
    for entry in new_routes {
        if !entry.active {
            continue;
        }
        let key = (
            entry.direction,
            entry.device_uid.clone(),
            entry.local_channel_index,
        );
        if let Some(&old_idx) = old_lookup.get(&key)
            && old_idx != entry.aggregate_channel_index
        {
            migrations.push(ChannelSlotMigration {
                direction: entry.direction,
                device_uid: entry.device_uid.clone(),
                local_channel_index: entry.local_channel_index,
                old_aggregate_index: old_idx,
                new_aggregate_index: entry.aggregate_channel_index,
            });
        }
    }
    migrations
}

fn diff_drift_policy_changes(
    old_plan: Option<&ClockElectionPlan>,
    new_plan: Option<&ClockElectionPlan>,
) -> Vec<String> {
    let mut changes = Vec::new();
    let mut all_uids = BTreeSet::new();
    if let Some(p) = old_plan {
        for uid in p.decisions.keys() {
            all_uids.insert(uid.clone());
        }
    }
    if let Some(p) = new_plan {
        for uid in p.decisions.keys() {
            all_uids.insert(uid.clone());
        }
    }
    for uid in all_uids {
        let old_flag = old_plan
            .and_then(|p| p.decisions.get(&uid))
            .map(|d| (d.is_clock_master, d.drift_correction_enabled));
        let new_flag = new_plan
            .and_then(|p| p.decisions.get(&uid))
            .map(|d| (d.is_clock_master, d.drift_correction_enabled));
        if old_flag != new_flag {
            let desc = match new_flag {
                Some((true, _)) => format!("设备 {} 晋升为主时钟源，漂移补偿切换为关闭", uid),
                Some((false, true)) => format!("设备 {} 漂移补偿切换为开启", uid),
                Some((false, false)) => format!("设备 {} 漂移补偿切换为关闭", uid),
                None => format!("设备 {} 已脱离调度表", uid),
            };
            changes.push(desc);
        }
    }
    changes
}

impl AggregateDeviceCoordinator {
    pub fn new(
        sub_devices: Vec<CoreAudioSubDeviceSpec>,
        election_policy: ClockMasterElectionPolicy,
        channel_policy: HotUnplugChannelPolicy,
    ) -> Result<Self, AggregateClockError> {
        let plan = elect_clock_master_and_drift_policy(&sub_devices, &election_policy)?;
        let channel_map = AggregateChannelMap {
            input_routes: build_channel_routes(
                &sub_devices,
                ChannelDirection::Input,
                channel_policy,
            ),
            output_routes: build_channel_routes(
                &sub_devices,
                ChannelDirection::Output,
                channel_policy,
            ),
        };
        let all_online = sub_devices.iter().all(|d| d.online);
        let health_state = if all_online {
            AggregateHealthState::Healthy
        } else {
            AggregateHealthState::DegradedSlaveOffline
        };
        Ok(Self {
            sub_devices,
            election_policy,
            channel_policy,
            election_plan: Some(plan),
            channel_map,
            health_state,
            event_seq: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn election_plan(&self) -> Option<&ClockElectionPlan> {
        self.election_plan.as_ref()
    }

    pub fn channel_map(&self) -> &AggregateChannelMap {
        &self.channel_map
    }

    pub fn health_state(&self) -> AggregateHealthState {
        self.health_state
    }

    pub fn audit_log(&self) -> &[ChannelRemapAuditRecord] {
        &self.audit_log
    }

    pub fn handle_hot_unplug(
        &mut self,
        device_uid: &str,
    ) -> Result<ChannelRemapAuditRecord, AggregateClockError> {
        let Some(pos) = self
            .sub_devices
            .iter()
            .position(|d| d.device_uid == device_uid)
        else {
            return Err(AggregateClockError::DeviceNotFound {
                device_uid: device_uid.to_string(),
            });
        };

        let previous_master_uid = self
            .election_plan
            .as_ref()
            .map(|p| p.master_device_uid.clone());
        let was_master = previous_master_uid.as_deref() == Some(device_uid);
        let old_plan = self.election_plan.clone();
        let old_map = self.channel_map.clone();

        self.sub_devices[pos].online = false;

        let new_plan =
            match elect_clock_master_and_drift_policy(&self.sub_devices, &self.election_policy) {
                Ok(plan) => Some(plan),
                Err(AggregateClockError::NoOnlineDeviceForMaster) => None,
                Err(err) => return Err(err),
            };

        let new_map = AggregateChannelMap {
            input_routes: build_channel_routes(
                &self.sub_devices,
                ChannelDirection::Input,
                self.channel_policy,
            ),
            output_routes: build_channel_routes(
                &self.sub_devices,
                ChannelDirection::Output,
                self.channel_policy,
            ),
        };

        let muted_input_slots: Vec<u16> = new_map
            .input_routes
            .iter()
            .filter(|r| r.device_uid == device_uid && r.muted_on_failover)
            .map(|r| r.aggregate_channel_index)
            .collect();
        let muted_output_slots: Vec<u16> = new_map
            .output_routes
            .iter()
            .filter(|r| r.device_uid == device_uid && r.muted_on_failover)
            .map(|r| r.aggregate_channel_index)
            .collect();

        let mut remapped_slots =
            diff_channel_migrations(&old_map.input_routes, &new_map.input_routes);
        remapped_slots.extend(diff_channel_migrations(
            &old_map.output_routes,
            &new_map.output_routes,
        ));

        let drift_policy_changes = diff_drift_policy_changes(old_plan.as_ref(), new_plan.as_ref());

        let new_master_uid = new_plan.as_ref().map(|p| p.master_device_uid.clone());
        let health_after = if new_plan.is_none() {
            AggregateHealthState::HaltedNoOnlineDevice
        } else if was_master {
            AggregateHealthState::DegradedMasterFailover
        } else {
            AggregateHealthState::DegradedSlaveOffline
        };

        self.election_plan = new_plan;
        self.channel_map = new_map;
        self.health_state = health_after;
        self.event_seq = self.event_seq.saturating_add(1);

        let master_note = match (&previous_master_uid, &new_master_uid) {
            (Some(old_m), Some(new_m)) if old_m != new_m => {
                format!("主时钟已由 {} 切换至 {}", old_m, new_m)
            }
            (_, None) => String::from("已无在线设备可接任主时钟，聚合引擎停机"),
            (Some(same_m), Some(_)) => format!("主时钟保持 {} 不变", same_m),
            (None, Some(new_m)) => format!("新选举主时钟 {}", new_m),
        };

        let diagnostic_summary = format!(
            "设备 {} 热拔出（{}），{}，策略：{}，静音输入/输出槽位数：{}/{}，重排迁移数：{}，当前状态：{}",
            device_uid,
            if was_master {
                "原主时钟源"
            } else {
                "从设备"
            },
            master_note,
            self.channel_policy.label_zh(),
            muted_input_slots.len(),
            muted_output_slots.len(),
            remapped_slots.len(),
            health_after.label_zh()
        );

        let record = ChannelRemapAuditRecord {
            event_seq: self.event_seq,
            event_kind_zh: String::from("热拔出降级"),
            target_device_uid: device_uid.to_string(),
            target_was_master: was_master,
            previous_master_uid,
            new_master_uid,
            policy_applied: self.channel_policy,
            muted_input_slots,
            muted_output_slots,
            remapped_slots,
            drift_policy_changes,
            health_after,
            diagnostic_summary,
        };
        self.audit_log.push(record.clone());
        Ok(record)
    }

    pub fn handle_hot_replug(
        &mut self,
        device_uid: &str,
    ) -> Result<ChannelRemapAuditRecord, AggregateClockError> {
        let Some(pos) = self
            .sub_devices
            .iter()
            .position(|d| d.device_uid == device_uid)
        else {
            return Err(AggregateClockError::DeviceNotFound {
                device_uid: device_uid.to_string(),
            });
        };

        let previous_master_uid = self
            .election_plan
            .as_ref()
            .map(|p| p.master_device_uid.clone());
        let old_plan = self.election_plan.clone();
        let old_map = self.channel_map.clone();

        self.sub_devices[pos].online = true;
        let new_plan =
            elect_clock_master_and_drift_policy(&self.sub_devices, &self.election_policy)?;
        let new_map = AggregateChannelMap {
            input_routes: build_channel_routes(
                &self.sub_devices,
                ChannelDirection::Input,
                self.channel_policy,
            ),
            output_routes: build_channel_routes(
                &self.sub_devices,
                ChannelDirection::Output,
                self.channel_policy,
            ),
        };

        let mut remapped_slots =
            diff_channel_migrations(&old_map.input_routes, &new_map.input_routes);
        remapped_slots.extend(diff_channel_migrations(
            &old_map.output_routes,
            &new_map.output_routes,
        ));
        let drift_policy_changes = diff_drift_policy_changes(old_plan.as_ref(), Some(&new_plan));

        let new_master_uid = Some(new_plan.master_device_uid.clone());
        let all_online = self.sub_devices.iter().all(|d| d.online);
        let health_after = if all_online {
            AggregateHealthState::Healthy
        } else {
            AggregateHealthState::DegradedSlaveOffline
        };

        self.election_plan = Some(new_plan);
        self.channel_map = new_map;
        self.health_state = health_after;
        self.event_seq = self.event_seq.saturating_add(1);

        let master_label = match new_master_uid.as_deref() {
            Some(uid) => uid,
            None => "无",
        };
        let diagnostic_summary = format!(
            "设备 {} 热插回恢复在线，主时钟：{}，通道重排迁移数：{}，当前状态：{}",
            device_uid,
            master_label,
            remapped_slots.len(),
            health_after.label_zh()
        );

        let record = ChannelRemapAuditRecord {
            event_seq: self.event_seq,
            event_kind_zh: String::from("热插回恢复"),
            target_device_uid: device_uid.to_string(),
            target_was_master: false,
            previous_master_uid,
            new_master_uid,
            policy_applied: self.channel_policy,
            muted_input_slots: Vec::new(),
            muted_output_slots: Vec::new(),
            remapped_slots,
            drift_policy_changes,
            health_after,
            diagnostic_summary,
        };
        self.audit_log.push(record.clone());
        Ok(record)
    }
}

#[cfg(test)]
mod tests;
