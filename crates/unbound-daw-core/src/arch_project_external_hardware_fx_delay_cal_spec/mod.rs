use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_BUFFER_FRAMES: u32 = 16_384;
const MAX_GAIN_DB_MDBI: i32 = 48_000;
const MAX_HEADROOM_CEILING_MDBFS: i32 = 0;
const MIN_HEADROOM_CEILING_MDBFS: i32 = -60_000;
const BASIS_POINTS_FULL: u16 = 10_000;
const MIN_PHASE_CORRELATION_BP: i16 = -10_000;
const MAX_PHASE_CORRELATION_BP: i16 = 10_000;
const MAX_ABSOLUTE_LATENCY_SAMPLES: u32 = 1_048_576;
const MAX_ALLOWED_DRIFT_PPM: u32 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CalibrationState {
    Unverified,
    Probing,
    Locked,
    Drifted,
    Rejected,
}

impl fmt::Display for CalibrationState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Unverified => "未校验",
            Self::Probing => "探测中",
            Self::Locked => "已锁定",
            Self::Drifted => "已漂移",
            Self::Rejected => "已拒绝",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NominalLineLevel {
    ConsumerMinus10Dbv,
    ProPlus4Dbu,
    InstrumentHiZ,
    CustomReference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProbeSignalKind {
    SingleImpulse,
    MaximumLengthSequence,
    LogarithmicSweep,
    ToneBurst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoutingTopology {
    MonoInsert,
    StereoInsert,
    DualMonoLinked,
    MidSideInsert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DelayCompensationMode {
    AutomaticPdc,
    ManualOverride,
    ZeroLatencyDirect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LevelMatchVerdict {
    Matched,
    BoostRequired,
    AttenuateRequired,
    ClipRisk,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HardwareFxCalError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferSize {
        buffer_frames: u32,
    },
    DuplicateProfileId {
        profile_id: String,
    },
    ProfileNotFound {
        profile_id: String,
    },
    InvalidGainDb {
        field: &'static str,
        value_mdbi: i32,
    },
    InvalidLatencySamples {
        value: u32,
        max_allowed: u32,
    },
    InsufficientConfidence {
        score_bp: u16,
        min_bp: u16,
    },
    ExcessiveJitter {
        jitter_samples: u32,
        max_jitter_samples: u32,
    },
    PeakOverHeadroom {
        peak_mdbfs: i32,
        ceiling_mdbfs: i32,
    },
    SignalToNoiseTooLow {
        snr_mdb: i32,
        min_snr_mdb: i32,
    },
    PhaseCorrelationMismatch {
        correlation_bp: i16,
        min_bp: i16,
    },
    InvalidDriftTolerance {
        ppm: u32,
        max_ppm: u32,
    },
    CalibrationNotReady {
        profile_id: String,
        state: CalibrationState,
    },
    EmptyProbeHistory {
        profile_id: String,
    },
    InvalidLoopbackRoute {
        send_channel: u16,
        return_channel: u16,
    },
    ChannelCountMismatch {
        send_count: u16,
        return_count: u16,
    },
    InvalidMixRatio {
        wet_bp: u16,
    },
}

impl fmt::Display for HardwareFxCalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段 {field} 不能为空"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率 {sample_rate_hz} Hz 超出有效范围")
            }
            Self::InvalidBufferSize { buffer_frames } => {
                write!(f, "缓冲区帧数 {buffer_frames} 非法，必须为有效 2 的幂次")
            }
            Self::DuplicateProfileId { profile_id } => {
                write!(f, "硬件效果器校准档案 {profile_id} 已存在")
            }
            Self::ProfileNotFound { profile_id } => {
                write!(f, "未找到硬件效果器校准档案 {profile_id}")
            }
            Self::InvalidGainDb { field, value_mdbi } => {
                write!(f, "增益字段 {field} 数值 {value_mdbi} mdB 超出允许范围")
            }
            Self::InvalidLatencySamples { value, max_allowed } => {
                write!(f, "延迟采样数 {value} 超出上限 {max_allowed}")
            }
            Self::InsufficientConfidence { score_bp, min_bp } => {
                write!(f, "探测置信度 {score_bp} bp 低于最小阈值 {min_bp} bp")
            }
            Self::ExcessiveJitter {
                jitter_samples,
                max_jitter_samples,
            } => {
                write!(
                    f,
                    "往返抖动 {jitter_samples} 采样超过上限 {max_jitter_samples} 采样"
                )
            }
            Self::PeakOverHeadroom {
                peak_mdbfs,
                ceiling_mdbfs,
            } => {
                write!(
                    f,
                    "峰值电平 {peak_mdbfs} mdBFS 超过余量上限 {ceiling_mdbfs} mdBFS"
                )
            }
            Self::SignalToNoiseTooLow {
                snr_mdb,
                min_snr_mdb,
            } => {
                write!(f, "信噪比 {snr_mdb} mdB 低于要求 {min_snr_mdb} mdB")
            }
            Self::PhaseCorrelationMismatch {
                correlation_bp,
                min_bp,
            } => {
                write!(f, "相位相关性 {correlation_bp} bp 低于下限 {min_bp} bp")
            }
            Self::InvalidDriftTolerance { ppm, max_ppm } => {
                write!(f, "漂移容差 {ppm} ppm 超出上限 {max_ppm} ppm")
            }
            Self::CalibrationNotReady { profile_id, state } => {
                write!(f, "档案 {profile_id} 当前状态为 {state}，无法执行该操作")
            }
            Self::EmptyProbeHistory { profile_id } => {
                write!(f, "档案 {profile_id} 缺少探测历史记录")
            }
            Self::InvalidLoopbackRoute {
                send_channel,
                return_channel,
            } => {
                write!(
                    f,
                    "回环路由通道非法：发送 {send_channel}，返回 {return_channel}"
                )
            }
            Self::ChannelCountMismatch {
                send_count,
                return_count,
            } => {
                write!(
                    f,
                    "发送通道数 {send_count} 与返回通道数 {return_count} 不一致"
                )
            }
            Self::InvalidMixRatio { wet_bp } => {
                write!(f, "湿声比例 {wet_bp} bp 超出 0..=10000 范围")
            }
        }
    }
}

impl Error for HardwareFxCalError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopbackRoute {
    pub send_bus: String,
    pub return_bus: String,
    pub send_channel: u16,
    pub return_channel: u16,
    pub send_count: u16,
    pub return_count: u16,
    pub topology: RoutingTopology,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
}

impl LoopbackRoute {
    pub fn validate(&self) -> Result<(), HardwareFxCalError> {
        if self.send_bus.trim().is_empty() {
            return Err(HardwareFxCalError::EmptyIdentifier { field: "send_bus" });
        }
        if self.return_bus.trim().is_empty() {
            return Err(HardwareFxCalError::EmptyIdentifier {
                field: "return_bus",
            });
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(HardwareFxCalError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.buffer_frames == 0
            || self.buffer_frames > MAX_BUFFER_FRAMES
            || !self.buffer_frames.is_power_of_two()
        {
            return Err(HardwareFxCalError::InvalidBufferSize {
                buffer_frames: self.buffer_frames,
            });
        }
        if self.send_count == 0 || self.return_count == 0 {
            return Err(HardwareFxCalError::InvalidLoopbackRoute {
                send_channel: self.send_channel,
                return_channel: self.return_channel,
            });
        }
        if self.send_count != self.return_count {
            return Err(HardwareFxCalError::ChannelCountMismatch {
                send_count: self.send_count,
                return_count: self.return_count,
            });
        }
        if self.send_channel == 0 || self.return_channel == 0 {
            return Err(HardwareFxCalError::InvalidLoopbackRoute {
                send_channel: self.send_channel,
                return_channel: self.return_channel,
            });
        }
        let expected_count = match self.topology {
            RoutingTopology::MonoInsert => 1,
            RoutingTopology::StereoInsert
            | RoutingTopology::DualMonoLinked
            | RoutingTopology::MidSideInsert => 2,
        };
        if self.send_count != expected_count {
            return Err(HardwareFxCalError::ChannelCountMismatch {
                send_count: self.send_count,
                return_count: expected_count,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelSpec {
    pub nominal_level: NominalLineLevel,
    pub send_trim_mdbi: i32,
    pub return_trim_mdbi: i32,
    pub headroom_ceiling_mdbfs: i32,
    pub wet_mix_bp: u16,
    pub unity_tolerance_mdb: i32,
    pub polarity_inverted: bool,
}

impl LevelSpec {
    pub fn validate(&self) -> Result<(), HardwareFxCalError> {
        if !(-MAX_GAIN_DB_MDBI..=MAX_GAIN_DB_MDBI).contains(&self.send_trim_mdbi) {
            return Err(HardwareFxCalError::InvalidGainDb {
                field: "send_trim_mdbi",
                value_mdbi: self.send_trim_mdbi,
            });
        }
        if !(-MAX_GAIN_DB_MDBI..=MAX_GAIN_DB_MDBI).contains(&self.return_trim_mdbi) {
            return Err(HardwareFxCalError::InvalidGainDb {
                field: "return_trim_mdbi",
                value_mdbi: self.return_trim_mdbi,
            });
        }
        if !(MIN_HEADROOM_CEILING_MDBFS..=MAX_HEADROOM_CEILING_MDBFS)
            .contains(&self.headroom_ceiling_mdbfs)
        {
            return Err(HardwareFxCalError::InvalidGainDb {
                field: "headroom_ceiling_mdbfs",
                value_mdbi: self.headroom_ceiling_mdbfs,
            });
        }
        if self.wet_mix_bp > BASIS_POINTS_FULL {
            return Err(HardwareFxCalError::InvalidMixRatio {
                wet_bp: self.wet_mix_bp,
            });
        }
        if self.unity_tolerance_mdb < 0 || self.unity_tolerance_mdb > MAX_GAIN_DB_MDBI {
            return Err(HardwareFxCalError::InvalidGainDb {
                field: "unity_tolerance_mdb",
                value_mdbi: self.unity_tolerance_mdb,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelayMeasurement {
    pub probe_id: String,
    pub signal_kind: ProbeSignalKind,
    pub measured_round_trip_samples: u32,
    pub interface_baseline_samples: u32,
    pub jitter_samples: u32,
    pub peak_mdbfs: i32,
    pub noise_floor_mdbfs: i32,
    pub phase_correlation_bp: i16,
    pub confidence_bp: u16,
    pub timestamp_ms: u64,
}

impl DelayMeasurement {
    pub fn hardware_latency_samples(&self) -> u32 {
        self.measured_round_trip_samples
            .saturating_sub(self.interface_baseline_samples)
    }

    pub fn signal_to_noise_mdb(&self) -> i32 {
        self.peak_mdbfs.saturating_sub(self.noise_floor_mdbfs)
    }

    pub fn round_trip_micros(&self, sample_rate_hz: u32) -> Result<u64, HardwareFxCalError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(HardwareFxCalError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(u64::from(self.measured_round_trip_samples) * 1_000_000 / u64::from(sample_rate_hz))
    }

    pub fn hardware_latency_micros(&self, sample_rate_hz: u32) -> Result<u64, HardwareFxCalError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(HardwareFxCalError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(u64::from(self.hardware_latency_samples()) * 1_000_000 / u64::from(sample_rate_hz))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriftReport {
    pub baseline_samples: u32,
    pub current_samples: u32,
    pub delta_samples: i64,
    pub drift_ppm: u32,
    pub exceeds_tolerance: bool,
    pub observation_window_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelMatchReport {
    pub measured_peak_mdbfs: i32,
    pub reference_peak_mdbfs: i32,
    pub gain_error_mdbi: i32,
    pub recommended_return_trim_mdbi: i32,
    pub clip_margin_mdbi: i32,
    pub verdict: LevelMatchVerdict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalibrationSnapshot {
    pub profile_id: String,
    pub state: CalibrationState,
    pub effective_compensation_samples: u32,
    pub compensation_mode: DelayCompensationMode,
    pub recommended_send_trim_mdbi: i32,
    pub recommended_return_trim_mdbi: i32,
    pub confidence_bp: u16,
    pub jitter_samples: u32,
    pub snr_mdb: i32,
    pub last_calibrated_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareFxProfile {
    pub profile_id: String,
    pub display_name: String,
    pub route: LoopbackRoute,
    pub level_spec: LevelSpec,
    pub compensation_mode: DelayCompensationMode,
    pub manual_override_samples: u32,
    pub max_latency_samples: u32,
    pub min_confidence_bp: u16,
    pub max_jitter_samples: u32,
    pub min_snr_mdb: i32,
    pub min_phase_correlation_bp: i16,
    pub max_drift_ppm: u32,
    pub state: CalibrationState,
    pub measurements: Vec<DelayMeasurement>,
    pub active_snapshot: Option<CalibrationSnapshot>,
    pub tags: BTreeSet<String>,
}

impl HardwareFxProfile {
    pub fn validate(&self) -> Result<(), HardwareFxCalError> {
        if self.profile_id.trim().is_empty() {
            return Err(HardwareFxCalError::EmptyIdentifier {
                field: "profile_id",
            });
        }
        if self.display_name.trim().is_empty() {
            return Err(HardwareFxCalError::EmptyIdentifier {
                field: "display_name",
            });
        }
        self.route.validate()?;
        self.level_spec.validate()?;
        if self.max_latency_samples == 0 || self.max_latency_samples > MAX_ABSOLUTE_LATENCY_SAMPLES
        {
            return Err(HardwareFxCalError::InvalidLatencySamples {
                value: self.max_latency_samples,
                max_allowed: MAX_ABSOLUTE_LATENCY_SAMPLES,
            });
        }
        if self.manual_override_samples > self.max_latency_samples {
            return Err(HardwareFxCalError::InvalidLatencySamples {
                value: self.manual_override_samples,
                max_allowed: self.max_latency_samples,
            });
        }
        if self.min_confidence_bp > BASIS_POINTS_FULL {
            return Err(HardwareFxCalError::InsufficientConfidence {
                score_bp: self.min_confidence_bp,
                min_bp: BASIS_POINTS_FULL,
            });
        }
        if !(MIN_PHASE_CORRELATION_BP..=MAX_PHASE_CORRELATION_BP)
            .contains(&self.min_phase_correlation_bp)
        {
            return Err(HardwareFxCalError::PhaseCorrelationMismatch {
                correlation_bp: self.min_phase_correlation_bp,
                min_bp: MIN_PHASE_CORRELATION_BP,
            });
        }
        if self.max_drift_ppm > MAX_ALLOWED_DRIFT_PPM {
            return Err(HardwareFxCalError::InvalidDriftTolerance {
                ppm: self.max_drift_ppm,
                max_ppm: MAX_ALLOWED_DRIFT_PPM,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ExternalHardwareFxCalibrationRegistry {
    profiles: BTreeMap<String, HardwareFxProfile>,
}

impl ExternalHardwareFxCalibrationRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn profile_count(&self) -> usize {
        self.profiles.len()
    }

    pub fn register_profile(
        &mut self,
        profile: HardwareFxProfile,
    ) -> Result<(), HardwareFxCalError> {
        profile.validate()?;
        if self.profiles.contains_key(&profile.profile_id) {
            return Err(HardwareFxCalError::DuplicateProfileId {
                profile_id: profile.profile_id,
            });
        }
        self.profiles.insert(profile.profile_id.clone(), profile);
        Ok(())
    }

    pub fn remove_profile(
        &mut self,
        profile_id: &str,
    ) -> Result<HardwareFxProfile, HardwareFxCalError> {
        self.profiles
            .remove(profile_id)
            .ok_or_else(|| HardwareFxCalError::ProfileNotFound {
                profile_id: profile_id.to_owned(),
            })
    }

    pub fn get_profile(&self, profile_id: &str) -> Result<&HardwareFxProfile, HardwareFxCalError> {
        self.profiles
            .get(profile_id)
            .ok_or_else(|| HardwareFxCalError::ProfileNotFound {
                profile_id: profile_id.to_owned(),
            })
    }

    pub fn record_measurement(
        &mut self,
        profile_id: &str,
        measurement: DelayMeasurement,
    ) -> Result<(), HardwareFxCalError> {
        let profile = self.profiles.get_mut(profile_id).ok_or_else(|| {
            HardwareFxCalError::ProfileNotFound {
                profile_id: profile_id.to_owned(),
            }
        })?;
        if measurement.probe_id.trim().is_empty() {
            return Err(HardwareFxCalError::EmptyIdentifier { field: "probe_id" });
        }
        if measurement.measured_round_trip_samples > profile.max_latency_samples {
            profile.state = CalibrationState::Rejected;
            return Err(HardwareFxCalError::InvalidLatencySamples {
                value: measurement.measured_round_trip_samples,
                max_allowed: profile.max_latency_samples,
            });
        }
        if measurement.confidence_bp < profile.min_confidence_bp {
            profile.state = CalibrationState::Rejected;
            return Err(HardwareFxCalError::InsufficientConfidence {
                score_bp: measurement.confidence_bp,
                min_bp: profile.min_confidence_bp,
            });
        }
        if measurement.jitter_samples > profile.max_jitter_samples {
            profile.state = CalibrationState::Rejected;
            return Err(HardwareFxCalError::ExcessiveJitter {
                jitter_samples: measurement.jitter_samples,
                max_jitter_samples: profile.max_jitter_samples,
            });
        }
        if measurement.peak_mdbfs > profile.level_spec.headroom_ceiling_mdbfs {
            profile.state = CalibrationState::Rejected;
            return Err(HardwareFxCalError::PeakOverHeadroom {
                peak_mdbfs: measurement.peak_mdbfs,
                ceiling_mdbfs: profile.level_spec.headroom_ceiling_mdbfs,
            });
        }
        let snr_mdb = measurement.signal_to_noise_mdb();
        if snr_mdb < profile.min_snr_mdb {
            profile.state = CalibrationState::Rejected;
            return Err(HardwareFxCalError::SignalToNoiseTooLow {
                snr_mdb,
                min_snr_mdb: profile.min_snr_mdb,
            });
        }
        if measurement.phase_correlation_bp < profile.min_phase_correlation_bp {
            profile.state = CalibrationState::Rejected;
            return Err(HardwareFxCalError::PhaseCorrelationMismatch {
                correlation_bp: measurement.phase_correlation_bp,
                min_bp: profile.min_phase_correlation_bp,
            });
        }
        profile.measurements.push(measurement);
        profile.state = CalibrationState::Probing;
        Ok(())
    }

    pub fn evaluate_level_match(
        &self,
        profile_id: &str,
        measured_peak_mdbfs: i32,
        reference_peak_mdbfs: i32,
    ) -> Result<LevelMatchReport, HardwareFxCalError> {
        let profile = self.get_profile(profile_id)?;
        let ceiling = profile.level_spec.headroom_ceiling_mdbfs;
        let clip_margin_mdbi = ceiling.saturating_sub(measured_peak_mdbfs);
        let gain_error_mdbi = measured_peak_mdbfs.saturating_sub(reference_peak_mdbfs);
        let recommended_return_trim_mdbi = profile
            .level_spec
            .return_trim_mdbi
            .saturating_sub(gain_error_mdbi)
            .clamp(-MAX_GAIN_DB_MDBI, MAX_GAIN_DB_MDBI);
        let verdict = if measured_peak_mdbfs > ceiling {
            LevelMatchVerdict::ClipRisk
        } else if gain_error_mdbi.abs() <= profile.level_spec.unity_tolerance_mdb {
            LevelMatchVerdict::Matched
        } else if gain_error_mdbi < 0 {
            LevelMatchVerdict::BoostRequired
        } else {
            LevelMatchVerdict::AttenuateRequired
        };
        Ok(LevelMatchReport {
            measured_peak_mdbfs,
            reference_peak_mdbfs,
            gain_error_mdbi,
            recommended_return_trim_mdbi,
            clip_margin_mdbi,
            verdict,
        })
    }

    pub fn lock_calibration(
        &mut self,
        profile_id: &str,
        now_ms: u64,
    ) -> Result<CalibrationSnapshot, HardwareFxCalError> {
        let profile = self.profiles.get_mut(profile_id).ok_or_else(|| {
            HardwareFxCalError::ProfileNotFound {
                profile_id: profile_id.to_owned(),
            }
        })?;
        if profile.measurements.is_empty() {
            return Err(HardwareFxCalError::EmptyProbeHistory {
                profile_id: profile.profile_id.clone(),
            });
        }
        let mut sorted_latencies: Vec<u32> = profile
            .measurements
            .iter()
            .map(DelayMeasurement::hardware_latency_samples)
            .collect();
        sorted_latencies.sort_unstable();
        let median_latency = sorted_latencies[sorted_latencies.len() / 2];

        let max_jitter = profile
            .measurements
            .iter()
            .map(|m| m.jitter_samples)
            .max()
            .unwrap_or(0);
        let avg_confidence = (profile
            .measurements
            .iter()
            .map(|m| u64::from(m.confidence_bp))
            .sum::<u64>()
            / profile.measurements.len() as u64) as u16;
        let avg_snr = (profile
            .measurements
            .iter()
            .map(|m| i64::from(m.signal_to_noise_mdb()))
            .sum::<i64>()
            / profile.measurements.len() as i64) as i32;

        let effective_compensation_samples = match profile.compensation_mode {
            DelayCompensationMode::AutomaticPdc => median_latency,
            DelayCompensationMode::ManualOverride => profile.manual_override_samples,
            DelayCompensationMode::ZeroLatencyDirect => 0,
        };

        let snapshot = CalibrationSnapshot {
            profile_id: profile.profile_id.clone(),
            state: CalibrationState::Locked,
            effective_compensation_samples,
            compensation_mode: profile.compensation_mode,
            recommended_send_trim_mdbi: profile.level_spec.send_trim_mdbi,
            recommended_return_trim_mdbi: profile.level_spec.return_trim_mdbi,
            confidence_bp: avg_confidence,
            jitter_samples: max_jitter,
            snr_mdb: avg_snr,
            last_calibrated_ms: now_ms,
        };
        profile.state = CalibrationState::Locked;
        profile.active_snapshot = Some(snapshot.clone());
        Ok(snapshot)
    }

    pub fn detect_drift(
        &mut self,
        profile_id: &str,
        current_samples: u32,
        observation_window_ms: u64,
    ) -> Result<DriftReport, HardwareFxCalError> {
        let profile = self.profiles.get_mut(profile_id).ok_or_else(|| {
            HardwareFxCalError::ProfileNotFound {
                profile_id: profile_id.to_owned(),
            }
        })?;
        let Some(snapshot) = &profile.active_snapshot else {
            return Err(HardwareFxCalError::CalibrationNotReady {
                profile_id: profile.profile_id.clone(),
                state: profile.state,
            });
        };
        if current_samples > profile.max_latency_samples {
            return Err(HardwareFxCalError::InvalidLatencySamples {
                value: current_samples,
                max_allowed: profile.max_latency_samples,
            });
        }
        let baseline_samples = snapshot.effective_compensation_samples;
        let delta_samples = i64::from(current_samples) - i64::from(baseline_samples);
        let denom = u64::from(baseline_samples.max(1));
        let drift_ppm = ((delta_samples.unsigned_abs() * 1_000_000) / denom) as u32;
        let exceeds_tolerance = drift_ppm > profile.max_drift_ppm;
        if exceeds_tolerance {
            profile.state = CalibrationState::Drifted;
            if let Some(active) = profile.active_snapshot.as_mut() {
                active.state = CalibrationState::Drifted;
            }
        }
        Ok(DriftReport {
            baseline_samples,
            current_samples,
            delta_samples,
            drift_ppm,
            exceeds_tolerance,
            observation_window_ms,
        })
    }

    pub fn apply_manual_override(
        &mut self,
        profile_id: &str,
        override_samples: u32,
        now_ms: u64,
    ) -> Result<CalibrationSnapshot, HardwareFxCalError> {
        let profile = self.profiles.get_mut(profile_id).ok_or_else(|| {
            HardwareFxCalError::ProfileNotFound {
                profile_id: profile_id.to_owned(),
            }
        })?;
        if override_samples > profile.max_latency_samples {
            return Err(HardwareFxCalError::InvalidLatencySamples {
                value: override_samples,
                max_allowed: profile.max_latency_samples,
            });
        }
        profile.compensation_mode = DelayCompensationMode::ManualOverride;
        profile.manual_override_samples = override_samples;
        let snapshot = CalibrationSnapshot {
            profile_id: profile.profile_id.clone(),
            state: CalibrationState::Locked,
            effective_compensation_samples: override_samples,
            compensation_mode: DelayCompensationMode::ManualOverride,
            recommended_send_trim_mdbi: profile.level_spec.send_trim_mdbi,
            recommended_return_trim_mdbi: profile.level_spec.return_trim_mdbi,
            confidence_bp: BASIS_POINTS_FULL,
            jitter_samples: 0,
            snr_mdb: profile.min_snr_mdb,
            last_calibrated_ms: now_ms,
        };
        profile.state = CalibrationState::Locked;
        profile.active_snapshot = Some(snapshot.clone());
        Ok(snapshot)
    }

    pub fn reset_profile(&mut self, profile_id: &str) -> Result<(), HardwareFxCalError> {
        let profile = self.profiles.get_mut(profile_id).ok_or_else(|| {
            HardwareFxCalError::ProfileNotFound {
                profile_id: profile_id.to_owned(),
            }
        })?;
        profile.measurements.clear();
        profile.active_snapshot = None;
        profile.state = CalibrationState::Unverified;
        Ok(())
    }

    pub fn list_profiles_by_state(&self, state: CalibrationState) -> Vec<&HardwareFxProfile> {
        self.profiles
            .values()
            .filter(|profile| profile.state == state)
            .collect()
    }

    pub fn list_profile_ids_by_tag(&self, tag: &str) -> Vec<String> {
        self.profiles
            .values()
            .filter(|profile| profile.tags.contains(tag))
            .map(|profile| profile.profile_id.clone())
            .collect()
    }

    pub fn total_compensated_samples(
        &self,
        profile_ids: &[&str],
    ) -> Result<u64, HardwareFxCalError> {
        let mut total: u64 = 0;
        for profile_id in profile_ids {
            let profile = self.get_profile(profile_id)?;
            let Some(snapshot) = &profile.active_snapshot else {
                return Err(HardwareFxCalError::CalibrationNotReady {
                    profile_id: profile.profile_id.clone(),
                    state: profile.state,
                });
            };
            total = total.saturating_add(u64::from(snapshot.effective_compensation_samples));
        }
        Ok(total)
    }

    pub fn export_snapshot_map(&self) -> BTreeMap<String, CalibrationSnapshot> {
        let mut out = BTreeMap::new();
        for (id, profile) in &self.profiles {
            if let Some(snapshot) = &profile.active_snapshot {
                out.insert(id.clone(), snapshot.clone());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests;
