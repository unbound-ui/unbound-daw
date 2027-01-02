use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 16_384;
const EPSILON: f64 = 1.0e-12;
const DEFAULT_NOISE_FLOOR_WINDOW: usize = 32;
const DEFAULT_MAD_SCALE: f64 = 1.4826;
const DEFAULT_MIN_AMPLITUDE_DBFS: f64 = -60.0;
const DEFAULT_MAX_AMPLITUDE_DBFS: f64 = -0.1;

#[derive(Debug, Clone, PartialEq)]
pub enum CalError {
    InvalidSampleRate(u32),
    InvalidBufferSize(u32),
    InvalidChannelPair {
        send: u16,
        ret: u16,
    },
    InvalidPulseConfig(String),
    EmptySignal,
    SignalLengthMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteSample(usize),
    InsufficientSamples {
        minimum: usize,
        actual: usize,
    },
    SignalTooWeak {
        peak_dbfs: f64,
        minimum_dbfs: f64,
    },
    SignalClipped {
        peak_dbfs: f64,
        limit_dbfs: f64,
    },
    NoPeakFound,
    LowConfidence {
        confidence: f64,
        minimum: f64,
    },
    ExcessiveLatency {
        measured_ms: f64,
        limit_ms: f64,
    },
    ExcessiveJitter {
        jitter_samples: f64,
        limit_samples: f64,
    },
    LoopbackPolarityMismatch,
    OutOfRangeOffset(i64),
    DuplicateProfileId(String),
    ProfileNotFound(String),
    InvalidTimestamp(u64),
    InvalidCalibrationState {
        from: CalibrationStatus,
        to: CalibrationStatus,
    },
    SampleRateMismatch {
        expected: u32,
        actual: u32,
    },
    CompensationBudgetExceeded {
        required: usize,
        budget: usize,
    },
    InvalidThreshold(String),
}

impl fmt::Display for CalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率无效：{sr} Hz（允许范围 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidBufferSize(sz) => {
                write!(
                    f,
                    "缓冲区帧数无效：{sz}（允许范围 {MIN_BUFFER_FRAMES}..={MAX_BUFFER_FRAMES}）"
                )
            }
            Self::InvalidChannelPair { send, ret } => {
                write!(
                    f,
                    "硬件通道对无效：发送通道 {send}，返回通道 {ret}（通道号必须从 1 开始）"
                )
            }
            Self::InvalidPulseConfig(msg) => write!(f, "探测脉冲配置无效：{msg}"),
            Self::EmptySignal => write!(f, "音频信号为空"),
            Self::SignalLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "信号长度不匹配：期望 {expected} 采样，实际 {actual} 采样"
                )
            }
            Self::NonFiniteSample(idx) => write!(f, "索引 {idx} 处存在非有限浮点采样值"),
            Self::InsufficientSamples { minimum, actual } => {
                write!(f, "采样数量不足：至少需要 {minimum}，实际仅 {actual}")
            }
            Self::SignalTooWeak {
                peak_dbfs,
                minimum_dbfs,
            } => {
                write!(
                    f,
                    "回环信号过弱：峰值 {peak_dbfs:.2} dBFS 低于下限 {minimum_dbfs:.2} dBFS"
                )
            }
            Self::SignalClipped {
                peak_dbfs,
                limit_dbfs,
            } => {
                write!(
                    f,
                    "回环信号削波：峰值 {peak_dbfs:.2} dBFS 超过上限 {limit_dbfs:.2} dBFS"
                )
            }
            Self::NoPeakFound => write!(f, "互相关结果中未检测到有效主峰"),
            Self::LowConfidence {
                confidence,
                minimum,
            } => {
                write!(f, "峰值置信度过低：{confidence:.4} 低于要求 {minimum:.4}")
            }
            Self::ExcessiveLatency {
                measured_ms,
                limit_ms,
            } => {
                write!(
                    f,
                    "往返延迟超限：实测 {measured_ms:.3} ms 超过上限 {limit_ms:.3} ms"
                )
            }
            Self::ExcessiveJitter {
                jitter_samples,
                limit_samples,
            } => {
                write!(
                    f,
                    "延迟抖动超限：峰峰值 {jitter_samples:.3} 采样超过上限 {limit_samples:.3} 采样"
                )
            }
            Self::LoopbackPolarityMismatch => write!(f, "回环极性与配置策略不匹配"),
            Self::OutOfRangeOffset(offset) => write!(f, "延迟补偿偏移超出允许范围：{offset}"),
            Self::DuplicateProfileId(id) => write!(f, "校准档案标识重复：{id}"),
            Self::ProfileNotFound(id) => write!(f, "未找到校准档案：{id}"),
            Self::InvalidTimestamp(ts) => write!(f, "校准时间戳无效：{ts}"),
            Self::InvalidCalibrationState { from, to } => {
                write!(f, "校准状态迁移非法：{from:?} -> {to:?}")
            }
            Self::SampleRateMismatch { expected, actual } => {
                write!(f, "采样率不匹配：期望 {expected} Hz，实际 {actual} Hz")
            }
            Self::CompensationBudgetExceeded { required, budget } => {
                write!(
                    f,
                    "延迟补偿超出预算：需要 {required} 采样，预算上限 {budget} 采样"
                )
            }
            Self::InvalidThreshold(msg) => write!(f, "校准阈值配置无效：{msg}"),
        }
    }
}

impl std::error::Error for CalError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PingWaveform {
    DiracImpulse,
    BandLimitedSinc,
    LogarithmicChirp,
    WindowedBurst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolarityMode {
    Positive,
    Inverted,
    AutoDetect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CalibrationStatus {
    Idle,
    Measuring,
    Converged,
    Warning,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareChannelPair {
    pub insert_id: String,
    pub send_channel: u16,
    pub return_channel: u16,
    pub label: String,
}

impl HardwareChannelPair {
    pub fn validate(&self) -> Result<(), CalError> {
        if self.insert_id.trim().is_empty() {
            return Err(CalError::InvalidPulseConfig(
                "插入槽位标识不能为空".to_string(),
            ));
        }
        if self.send_channel == 0 || self.return_channel == 0 {
            return Err(CalError::InvalidChannelPair {
                send: self.send_channel,
                ret: self.return_channel,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PingSignalConfig {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub waveform: PingWaveform,
    pub amplitude_dbfs: f64,
    pub pre_roll_samples: usize,
    pub max_wait_samples: usize,
    pub trial_count: usize,
    pub polarity_mode: PolarityMode,
    pub chirp_start_hz: f64,
    pub chirp_end_hz: f64,
    pub pulse_width_samples: usize,
}

impl PingSignalConfig {
    pub fn default_for(sample_rate_hz: u32, buffer_frames: u32) -> Self {
        Self {
            sample_rate_hz,
            buffer_frames,
            waveform: PingWaveform::DiracImpulse,
            amplitude_dbfs: -6.0,
            pre_roll_samples: 32,
            max_wait_samples: (sample_rate_hz as usize / 20).max(512),
            trial_count: 5,
            polarity_mode: PolarityMode::AutoDetect,
            chirp_start_hz: 120.0,
            chirp_end_hz: ((sample_rate_hz as f64) * 0.4).min(18_000.0),
            pulse_width_samples: 64,
        }
    }

    pub fn validate(&self) -> Result<(), CalError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(CalError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&self.buffer_frames) {
            return Err(CalError::InvalidBufferSize(self.buffer_frames));
        }
        if !self.amplitude_dbfs.is_finite()
            || self.amplitude_dbfs < DEFAULT_MIN_AMPLITUDE_DBFS
            || self.amplitude_dbfs > DEFAULT_MAX_AMPLITUDE_DBFS
        {
            return Err(CalError::InvalidPulseConfig(format!(
                "脉冲幅度 {:.2} dBFS 超出范围 {:.1}..={:.1}",
                self.amplitude_dbfs, DEFAULT_MIN_AMPLITUDE_DBFS, DEFAULT_MAX_AMPLITUDE_DBFS
            )));
        }
        if self.max_wait_samples < 16 {
            return Err(CalError::InvalidPulseConfig(
                "最大等待采样数必须至少为 16".to_string(),
            ));
        }
        if self.trial_count == 0 || self.trial_count > 64 {
            return Err(CalError::InvalidPulseConfig(
                "测量轮次必须在 1..=64 之间".to_string(),
            ));
        }
        if self.pulse_width_samples == 0 || self.pulse_width_samples > 16_384 {
            return Err(CalError::InvalidPulseConfig(
                "脉冲宽度必须在 1..=16384 采样之间".to_string(),
            ));
        }
        let nyquist = (self.sample_rate_hz as f64) * 0.5;
        if self.waveform == PingWaveform::LogarithmicChirp {
            if !self.chirp_start_hz.is_finite()
                || !self.chirp_end_hz.is_finite()
                || self.chirp_start_hz <= 0.0
                || self.chirp_end_hz <= self.chirp_start_hz
                || self.chirp_end_hz >= nyquist
            {
                return Err(CalError::InvalidPulseConfig(
                    "对数扫频起止频率非法".to_string(),
                ));
            }
            if self.pulse_width_samples < 16 {
                return Err(CalError::InvalidPulseConfig(
                    "对数扫频脉冲宽度至少为 16 采样".to_string(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationThresholds {
    pub min_snr_db: f64,
    pub min_confidence: f64,
    pub max_jitter_samples: f64,
    pub clip_threshold_dbfs: f64,
    pub max_roundtrip_ms: f64,
    pub max_compensation_samples: usize,
    pub min_peak_amplitude_dbfs: f64,
    pub max_dc_offset: f64,
    pub min_convergence_trials: usize,
}

impl Default for CalibrationThresholds {
    fn default() -> Self {
        Self {
            min_snr_db: 18.0,
            min_confidence: 0.55,
            max_jitter_samples: 2.0,
            clip_threshold_dbfs: -0.05,
            max_roundtrip_ms: 100.0,
            max_compensation_samples: 16_384,
            min_peak_amplitude_dbfs: -48.0,
            max_dc_offset: 0.05,
            min_convergence_trials: 3,
        }
    }
}

impl CalibrationThresholds {
    pub fn validate(&self) -> Result<(), CalError> {
        if !self.min_snr_db.is_finite() || self.min_snr_db <= 0.0 {
            return Err(CalError::InvalidThreshold(
                "最小信噪比必须为正有限值".to_string(),
            ));
        }
        if !self.min_confidence.is_finite()
            || self.min_confidence <= 0.0
            || self.min_confidence > 1.0
        {
            return Err(CalError::InvalidThreshold(
                "最小置信度必须在 (0, 1] 范围内".to_string(),
            ));
        }
        if !self.max_jitter_samples.is_finite() || self.max_jitter_samples < 0.0 {
            return Err(CalError::InvalidThreshold(
                "最大抖动容限必须为非负有限值".to_string(),
            ));
        }
        if !self.clip_threshold_dbfs.is_finite() || self.clip_threshold_dbfs > 0.0 {
            return Err(CalError::InvalidThreshold(
                "削波门限必须不超过 0.0 dBFS".to_string(),
            ));
        }
        if !self.max_roundtrip_ms.is_finite() || self.max_roundtrip_ms <= 0.0 {
            return Err(CalError::InvalidThreshold(
                "最大往返延迟必须为正有限值".to_string(),
            ));
        }
        if self.max_compensation_samples == 0 {
            return Err(CalError::InvalidThreshold(
                "最大补偿采样预算必须大于 0".to_string(),
            ));
        }
        if !self.min_peak_amplitude_dbfs.is_finite()
            || self.min_peak_amplitude_dbfs >= self.clip_threshold_dbfs
        {
            return Err(CalError::InvalidThreshold(
                "最小峰值门限必须低于削波门限".to_string(),
            ));
        }
        if !self.max_dc_offset.is_finite() || self.max_dc_offset <= 0.0 {
            return Err(CalError::InvalidThreshold(
                "最大直流偏移容限必须为正有限值".to_string(),
            ));
        }
        if self.min_convergence_trials == 0 {
            return Err(CalError::InvalidThreshold(
                "最小收敛轮次必须至少为 1".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InsertCalibrationRequest {
    pub insert_id: String,
    pub device_name: String,
    pub channel_pair: HardwareChannelPair,
    pub signal_config: PingSignalConfig,
    pub thresholds: CalibrationThresholds,
    pub driver_reported_roundtrip_samples: usize,
    pub manual_trim_samples: i64,
}

impl InsertCalibrationRequest {
    pub fn validate(&self) -> Result<(), CalError> {
        if self.insert_id.trim().is_empty() {
            return Err(CalError::InvalidPulseConfig("插入标识不能为空".to_string()));
        }
        if self.device_name.trim().is_empty() {
            return Err(CalError::InvalidPulseConfig(
                "音频设备名称不能为空".to_string(),
            ));
        }
        self.channel_pair.validate()?;
        self.signal_config.validate()?;
        self.thresholds.validate()?;
        if self.signal_config.trial_count < self.thresholds.min_convergence_trials {
            return Err(CalError::InvalidPulseConfig(
                "测量轮次不能少于最小收敛轮次".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SignalQualityReport {
    pub peak_index: usize,
    pub peak_abs: f64,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub dc_offset: f64,
    pub noise_floor_rms: f64,
    pub snr_db: f64,
    pub clipped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeakEstimate {
    pub coarse_index: usize,
    pub fractional_offset: f64,
    pub total_samples: f64,
    pub peak_value: f64,
    pub polarity_inverted: bool,
    pub second_peak_ratio: f64,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrialMeasurement {
    pub trial_index: usize,
    pub raw_lag_samples: f64,
    pub latency_samples: f64,
    pub snr_db: f64,
    pub confidence: f64,
    pub polarity_inverted: bool,
    pub peak_dbfs: f64,
    pub accepted: bool,
    pub reject_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoundtripStatistics {
    pub accepted_count: usize,
    pub rejected_count: usize,
    pub median_samples: f64,
    pub mean_samples: f64,
    pub trimmed_mean_samples: f64,
    pub std_dev_samples: f64,
    pub min_samples: f64,
    pub max_samples: f64,
    pub jitter_p2p_samples: f64,
    pub iqr_samples: f64,
    pub mad_samples: f64,
    pub drift_slope_samples_per_trial: f64,
    pub consensus_polarity_inverted: bool,
    pub mean_snr_db: f64,
    pub mean_confidence: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompensationBreakdown {
    pub measured_total_samples: f64,
    pub driver_reported_samples: usize,
    pub excess_hardware_samples: f64,
    pub manual_trim_samples: i64,
    pub final_integer_offset: i64,
    pub residual_fractional_samples: f64,
    pub effective_roundtrip_ms: f64,
    pub sample_rate_hz: u32,
    pub phase_error_deg_at_1khz: f64,
    pub within_budget: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InsertCalibrationResult {
    pub insert_id: String,
    pub channel_pair: HardwareChannelPair,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub status: CalibrationStatus,
    pub trials: Vec<TrialMeasurement>,
    pub statistics: RoundtripStatistics,
    pub compensation: CompensationBreakdown,
    pub calibrated_at_unix_ms: u64,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationProfile {
    pub profile_id: String,
    pub insert_id: String,
    pub device_name: String,
    pub channel_pair: HardwareChannelPair,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub integer_offset_samples: i64,
    pub fractional_offset_samples: f64,
    pub polarity_inverted: bool,
    pub snr_db: f64,
    pub confidence: f64,
    pub jitter_samples: f64,
    pub updated_at_unix_ms: u64,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct CalibrationSessionTracker {
    state: CalibrationStatus,
    history: Vec<(u64, CalibrationStatus)>,
}

impl CalibrationSessionTracker {
    pub fn new(created_at_unix_ms: u64) -> Self {
        Self {
            state: CalibrationStatus::Idle,
            history: vec![(created_at_unix_ms, CalibrationStatus::Idle)],
        }
    }

    pub fn state(&self) -> CalibrationStatus {
        self.state
    }

    pub fn history(&self) -> &[(u64, CalibrationStatus)] {
        &self.history
    }

    pub fn transition(
        &mut self,
        next: CalibrationStatus,
        timestamp_ms: u64,
    ) -> Result<(), CalError> {
        if timestamp_ms == 0 {
            return Err(CalError::InvalidTimestamp(timestamp_ms));
        }
        let allowed = matches!(
            (self.state, next),
            (CalibrationStatus::Idle, CalibrationStatus::Measuring)
                | (CalibrationStatus::Measuring, CalibrationStatus::Converged)
                | (CalibrationStatus::Measuring, CalibrationStatus::Warning)
                | (CalibrationStatus::Measuring, CalibrationStatus::Failed)
                | (CalibrationStatus::Converged, CalibrationStatus::Measuring)
                | (CalibrationStatus::Converged, CalibrationStatus::Idle)
                | (CalibrationStatus::Warning, CalibrationStatus::Measuring)
                | (CalibrationStatus::Warning, CalibrationStatus::Idle)
                | (CalibrationStatus::Failed, CalibrationStatus::Measuring)
                | (CalibrationStatus::Failed, CalibrationStatus::Idle)
        );
        if !allowed {
            return Err(CalError::InvalidCalibrationState {
                from: self.state,
                to: next,
            });
        }
        self.state = next;
        self.history.push((timestamp_ms, next));
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct CalibrationRegistry {
    profiles: BTreeMap<String, CalibrationProfile>,
}

impl CalibrationRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    pub fn register(&mut self, profile: CalibrationProfile) -> Result<(), CalError> {
        profile.channel_pair.validate()?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&profile.sample_rate_hz) {
            return Err(CalError::InvalidSampleRate(profile.sample_rate_hz));
        }
        if profile.updated_at_unix_ms == 0 {
            return Err(CalError::InvalidTimestamp(profile.updated_at_unix_ms));
        }
        if self.profiles.contains_key(&profile.profile_id) {
            return Err(CalError::DuplicateProfileId(profile.profile_id));
        }
        self.profiles.insert(profile.profile_id.clone(), profile);
        Ok(())
    }

    pub fn upsert(&mut self, profile: CalibrationProfile) -> Result<bool, CalError> {
        profile.channel_pair.validate()?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&profile.sample_rate_hz) {
            return Err(CalError::InvalidSampleRate(profile.sample_rate_hz));
        }
        if profile.updated_at_unix_ms == 0 {
            return Err(CalError::InvalidTimestamp(profile.updated_at_unix_ms));
        }
        let replaced = self
            .profiles
            .insert(profile.profile_id.clone(), profile)
            .is_some();
        Ok(replaced)
    }

    pub fn get(&self, profile_id: &str) -> Option<&CalibrationProfile> {
        self.profiles.get(profile_id)
    }

    pub fn remove(&mut self, profile_id: &str) -> Result<CalibrationProfile, CalError> {
        self.profiles
            .remove(profile_id)
            .ok_or_else(|| CalError::ProfileNotFound(profile_id.to_string()))
    }

    pub fn list_by_sample_rate(&self, sample_rate_hz: u32) -> Vec<&CalibrationProfile> {
        self.profiles
            .values()
            .filter(|p| p.sample_rate_hz == sample_rate_hz)
            .collect()
    }

    pub fn list_by_device(&self, device_name: &str) -> Vec<&CalibrationProfile> {
        self.profiles
            .values()
            .filter(|p| p.device_name == device_name)
            .collect()
    }

    pub fn total_compensation_samples(&self, profile_ids: &[&str]) -> Result<i64, CalError> {
        let mut total: i64 = 0;
        for id in profile_ids {
            let profile = self
                .profiles
                .get(*id)
                .ok_or_else(|| CalError::ProfileNotFound((*id).to_string()))?;
            total = total
                .checked_add(profile.integer_offset_samples)
                .ok_or(CalError::OutOfRangeOffset(total))?;
        }
        Ok(total)
    }

    pub fn validate_session_sample_rate(
        &self,
        expected_sample_rate_hz: u32,
    ) -> Result<(), CalError> {
        for profile in self.profiles.values() {
            if profile.sample_rate_hz != expected_sample_rate_hz {
                return Err(CalError::SampleRateMismatch {
                    expected: expected_sample_rate_hz,
                    actual: profile.sample_rate_hz,
                });
            }
        }
        Ok(())
    }

    pub fn export_summary_lines(&self) -> Vec<String> {
        self.profiles
            .values()
            .map(|p| {
                format!(
                    "{}|{}|{}Hz|offset={}|frac={:.3}|snr={:.1}dB|conf={:.3}|pol={}",
                    p.profile_id,
                    p.insert_id,
                    p.sample_rate_hz,
                    p.integer_offset_samples,
                    p.fractional_offset_samples,
                    p.snr_db,
                    p.confidence,
                    if p.polarity_inverted { "inv" } else { "pos" }
                )
            })
            .collect()
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn compute_dbfs(linear: f64) -> f64 {
    let mag = linear.abs();
    if mag <= EPSILON {
        -120.0
    } else {
        20.0 * mag.log10()
    }
}

pub fn samples_to_ms(samples: f64, sample_rate_hz: u32) -> Result<f64, CalError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(CalError::InvalidSampleRate(sample_rate_hz));
    }
    if !samples.is_finite() {
        return Err(CalError::NonFiniteSample(0));
    }
    Ok(samples * 1000.0 / (sample_rate_hz as f64))
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> Result<f64, CalError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(CalError::InvalidSampleRate(sample_rate_hz));
    }
    if !ms.is_finite() {
        return Err(CalError::NonFiniteSample(0));
    }
    Ok(ms * (sample_rate_hz as f64) / 1000.0)
}

pub fn compute_phase_error_deg(
    residual_samples: f64,
    frequency_hz: f64,
    sample_rate_hz: u32,
) -> Result<f64, CalError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(CalError::InvalidSampleRate(sample_rate_hz));
    }
    if !residual_samples.is_finite() || !frequency_hz.is_finite() {
        return Err(CalError::NonFiniteSample(0));
    }
    Ok(360.0 * frequency_hz * residual_samples / (sample_rate_hz as f64))
}

pub fn validate_finite(samples: &[f64]) -> Result<(), CalError> {
    if samples.is_empty() {
        return Err(CalError::EmptySignal);
    }
    for (idx, value) in samples.iter().enumerate() {
        if !value.is_finite() {
            return Err(CalError::NonFiniteSample(idx));
        }
    }
    Ok(())
}

pub fn compute_dc_offset(samples: &[f64]) -> Result<f64, CalError> {
    validate_finite(samples)?;
    let sum: f64 = samples.iter().sum();
    Ok(sum / (samples.len() as f64))
}

pub fn remove_dc_offset(samples: &[f64]) -> Result<Vec<f64>, CalError> {
    let dc = compute_dc_offset(samples)?;
    Ok(samples.iter().map(|s| s - dc).collect())
}

pub fn compute_rms(samples: &[f64]) -> Result<f64, CalError> {
    validate_finite(samples)?;
    let sq_sum: f64 = samples.iter().map(|s| s * s).sum();
    Ok((sq_sum / (samples.len() as f64)).sqrt())
}

pub fn compute_peak(samples: &[f64]) -> Result<(usize, f64), CalError> {
    validate_finite(samples)?;
    let mut best_idx = 0usize;
    let mut best_val = samples[0];
    let mut best_abs = best_val.abs();
    for (idx, value) in samples.iter().enumerate().skip(1) {
        let abs = value.abs();
        if abs > best_abs {
            best_abs = abs;
            best_val = *value;
            best_idx = idx;
        }
    }
    Ok((best_idx, best_val))
}

pub fn generate_ping_signal(config: &PingSignalConfig) -> Result<Vec<f64>, CalError> {
    config.validate()?;
    let amp = db_to_linear(config.amplitude_dbfs);
    let mut out = vec![0.0_f64; config.pre_roll_samples];
    match config.waveform {
        PingWaveform::DiracImpulse => {
            out.push(amp);
        }
        PingWaveform::BandLimitedSinc => {
            let width = config.pulse_width_samples.max(3);
            let half = (width as f64 - 1.0) * 0.5;
            let cutoff = 0.42;
            let mut body = Vec::with_capacity(width);
            for i in 0..width {
                let x = (i as f64) - half;
                let sinc = if x.abs() <= EPSILON {
                    1.0
                } else {
                    let arg = PI * 2.0 * cutoff * x;
                    arg.sin() / arg
                };
                let window = if width <= 1 {
                    1.0
                } else {
                    0.5 * (1.0 - (2.0 * PI * (i as f64) / ((width - 1) as f64)).cos())
                };
                body.push(sinc * window);
            }
            normalize_in_place(&mut body, amp);
            out.extend_from_slice(&body);
        }
        PingWaveform::LogarithmicChirp => {
            let width = config.pulse_width_samples;
            let sr = config.sample_rate_hz as f64;
            let duration = (width as f64) / sr;
            let ratio = config.chirp_end_hz / config.chirp_start_hz;
            let ln_ratio = ratio.ln();
            let k = duration / ln_ratio;
            let mut body = Vec::with_capacity(width);
            for i in 0..width {
                let t = (i as f64) / sr;
                let phase = 2.0 * PI * config.chirp_start_hz * k * ((t / k).exp() - 1.0);
                let window = if width <= 1 {
                    1.0
                } else {
                    0.5 * (1.0 - (2.0 * PI * (i as f64) / ((width - 1) as f64)).cos())
                };
                body.push(phase.sin() * window);
            }
            normalize_in_place(&mut body, amp);
            out.extend_from_slice(&body);
        }
        PingWaveform::WindowedBurst => {
            let width = config.pulse_width_samples.max(4);
            let sr = config.sample_rate_hz as f64;
            let freq = (sr * 0.05).clamp(250.0, 2_000.0);
            let mut body = Vec::with_capacity(width);
            for i in 0..width {
                let t = (i as f64) / sr;
                let window = 0.5 * (1.0 - (2.0 * PI * (i as f64) / ((width - 1) as f64)).cos());
                body.push((2.0 * PI * freq * t).sin() * window);
            }
            normalize_in_place(&mut body, amp);
            out.extend_from_slice(&body);
        }
    }
    Ok(out)
}

fn normalize_in_place(samples: &mut [f64], target_peak: f64) {
    let peak = samples.iter().fold(0.0_f64, |acc, v| acc.max(v.abs()));
    if peak > EPSILON {
        let scale = target_peak / peak;
        for sample in samples.iter_mut() {
            *sample *= scale;
        }
    }
}

pub fn check_signal_safety(
    samples: &[f64],
    thresholds: &CalibrationThresholds,
) -> Result<SignalQualityReport, CalError> {
    thresholds.validate()?;
    validate_finite(samples)?;
    let dc_offset = compute_dc_offset(samples)?;
    let (peak_index, peak_signed) = compute_peak(samples)?;
    let peak_abs = peak_signed.abs();
    let peak_dbfs = compute_dbfs(peak_abs);
    let rms = compute_rms(samples)?;
    let rms_dbfs = compute_dbfs(rms);
    let clipped = peak_dbfs > thresholds.clip_threshold_dbfs;

    let noise_len = DEFAULT_NOISE_FLOOR_WINDOW.min(samples.len());
    let mut noise_sq = 0.0_f64;
    let mut noise_count = 0usize;
    for (idx, val) in samples.iter().enumerate() {
        let dist = idx.abs_diff(peak_index);
        if dist > noise_len && noise_count < samples.len() / 2 + 1 {
            let centered = val - dc_offset;
            noise_sq += centered * centered;
            noise_count += 1;
        }
    }
    let noise_floor_rms = if noise_count > 0 {
        (noise_sq / (noise_count as f64)).sqrt()
    } else {
        EPSILON
    };
    let snr_db = if noise_floor_rms <= EPSILON {
        if peak_abs > EPSILON { 120.0 } else { 0.0 }
    } else {
        20.0 * (peak_abs / noise_floor_rms).log10()
    };

    Ok(SignalQualityReport {
        peak_index,
        peak_abs,
        peak_dbfs,
        rms_dbfs,
        dc_offset,
        noise_floor_rms,
        snr_db,
        clipped,
    })
}

pub fn parabolic_subsample_offset(prev: f64, center: f64, next: f64) -> f64 {
    let denom = prev - 2.0 * center + next;
    if !denom.is_finite() || denom.abs() <= EPSILON {
        return 0.0;
    }
    let delta = 0.5 * (prev - next) / denom;
    if !delta.is_finite() {
        0.0
    } else {
        delta.clamp(-0.5, 0.5)
    }
}

pub fn normalized_cross_correlate(
    reference: &[f64],
    captured: &[f64],
    max_lag: usize,
) -> Result<Vec<f64>, CalError> {
    validate_finite(reference)?;
    validate_finite(captured)?;
    if captured.len() < reference.len() {
        return Err(CalError::InsufficientSamples {
            minimum: reference.len(),
            actual: captured.len(),
        });
    }
    let ref_energy: f64 = reference.iter().map(|v| v * v).sum();
    if ref_energy <= EPSILON {
        return Err(CalError::NoPeakFound);
    }
    let available_lags = captured.len() - reference.len() + 1;
    let lag_count = available_lags.min(max_lag + 1);
    let mut corr = Vec::with_capacity(lag_count);
    for lag in 0..lag_count {
        let slice = &captured[lag..lag + reference.len()];
        let mut dot = 0.0_f64;
        let mut cap_energy = 0.0_f64;
        for (r, c) in reference.iter().zip(slice.iter()) {
            dot += r * c;
            cap_energy += c * c;
        }
        let denom = (ref_energy * cap_energy).sqrt();
        if denom <= EPSILON {
            corr.push(0.0);
        } else {
            corr.push((dot / denom).clamp(-1.0, 1.0));
        }
    }
    Ok(corr)
}

pub fn detect_polarity(peak_value: f64, mode: PolarityMode) -> Result<bool, CalError> {
    if !peak_value.is_finite() || peak_value.abs() <= EPSILON {
        return Err(CalError::NoPeakFound);
    }
    let inverted = peak_value < 0.0;
    match mode {
        PolarityMode::AutoDetect => Ok(inverted),
        PolarityMode::Positive => {
            if inverted {
                Err(CalError::LoopbackPolarityMismatch)
            } else {
                Ok(false)
            }
        }
        PolarityMode::Inverted => {
            if !inverted {
                Err(CalError::LoopbackPolarityMismatch)
            } else {
                Ok(true)
            }
        }
    }
}

pub fn estimate_roundtrip_peak(
    reference: &[f64],
    captured: &[f64],
    config: &PingSignalConfig,
    thresholds: &CalibrationThresholds,
) -> Result<PeakEstimate, CalError> {
    config.validate()?;
    thresholds.validate()?;
    let quality = check_signal_safety(captured, thresholds)?;
    if quality.clipped {
        return Err(CalError::SignalClipped {
            peak_dbfs: quality.peak_dbfs,
            limit_dbfs: thresholds.clip_threshold_dbfs,
        });
    }
    if quality.peak_dbfs < thresholds.min_peak_amplitude_dbfs {
        return Err(CalError::SignalTooWeak {
            peak_dbfs: quality.peak_dbfs,
            minimum_dbfs: thresholds.min_peak_amplitude_dbfs,
        });
    }
    let clean_ref = remove_dc_offset(reference)?;
    let clean_cap = remove_dc_offset(captured)?;
    let corr = normalized_cross_correlate(&clean_ref, &clean_cap, config.max_wait_samples)?;
    if corr.is_empty() {
        return Err(CalError::NoPeakFound);
    }

    let (coarse_index, peak_value) = compute_peak(&corr)?;
    let peak_abs = peak_value.abs();
    if peak_abs <= EPSILON {
        return Err(CalError::NoPeakFound);
    }

    let polarity_inverted = detect_polarity(peak_value, config.polarity_mode)?;

    let fractional_offset = if coarse_index > 0 && coarse_index + 1 < corr.len() {
        parabolic_subsample_offset(
            corr[coarse_index - 1].abs(),
            corr[coarse_index].abs(),
            corr[coarse_index + 1].abs(),
        )
    } else {
        0.0
    };

    let guard_radius = 4usize;
    let mut second_abs = 0.0_f64;
    for (idx, val) in corr.iter().enumerate() {
        if idx.abs_diff(coarse_index) > guard_radius {
            second_abs = second_abs.max(val.abs());
        }
    }
    let second_peak_ratio = (second_abs / peak_abs).clamp(0.0, 1.0);
    let distinctiveness = (1.0 - second_peak_ratio).clamp(0.0, 1.0);
    let confidence = (peak_abs * 0.65 + distinctiveness * 0.35).clamp(0.0, 1.0);

    let total_samples = ((coarse_index as f64) + fractional_offset).max(0.0);

    Ok(PeakEstimate {
        coarse_index,
        fractional_offset,
        total_samples,
        peak_value,
        polarity_inverted,
        second_peak_ratio,
        confidence,
    })
}

fn percentile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = p.clamp(0.0, 1.0) * ((sorted.len() - 1) as f64);
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    if lo == hi {
        sorted[lo]
    } else {
        let frac = pos - (lo as f64);
        sorted[lo] * (1.0 - frac) + sorted[hi] * frac
    }
}

pub fn detect_outlier_indices(values: &[f64], mad_multiplier: f64) -> BTreeSet<usize> {
    let mut outliers = BTreeSet::new();
    if values.len() < 4 || !mad_multiplier.is_finite() || mad_multiplier <= 0.0 {
        return outliers;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let median = percentile_sorted(&sorted, 0.5);
    let mut abs_devs: Vec<f64> = values.iter().map(|v| (v - median).abs()).collect();
    abs_devs.sort_by(|a, b| a.total_cmp(b));
    let mad = percentile_sorted(&abs_devs, 0.5);
    if mad <= EPSILON {
        return outliers;
    }
    let threshold = mad_multiplier * DEFAULT_MAD_SCALE * mad;
    for (idx, v) in values.iter().enumerate() {
        if (v - median).abs() > threshold {
            outliers.insert(idx);
        }
    }
    outliers
}

pub fn compute_roundtrip_statistics(
    trials: &[TrialMeasurement],
    min_convergence_trials: usize,
) -> Result<RoundtripStatistics, CalError> {
    if trials.is_empty() {
        return Err(CalError::EmptySignal);
    }
    let accepted: Vec<&TrialMeasurement> = trials.iter().filter(|t| t.accepted).collect();
    let accepted_count = accepted.len();
    let rejected_count = trials.len() - accepted_count;
    if accepted_count < min_convergence_trials {
        return Err(CalError::InsufficientSamples {
            minimum: min_convergence_trials,
            actual: accepted_count,
        });
    }

    let mut values: Vec<f64> = accepted.iter().map(|t| t.latency_samples).collect();
    values.sort_by(|a, b| a.total_cmp(b));

    let min_samples = values[0];
    let max_samples = values[values.len() - 1];
    let jitter_p2p_samples = max_samples - min_samples;
    let median_samples = percentile_sorted(&values, 0.5);
    let q1 = percentile_sorted(&values, 0.25);
    let q3 = percentile_sorted(&values, 0.75);
    let iqr_samples = q3 - q1;

    let mut abs_devs: Vec<f64> = values.iter().map(|v| (v - median_samples).abs()).collect();
    abs_devs.sort_by(|a, b| a.total_cmp(b));
    let mad_samples = percentile_sorted(&abs_devs, 0.5);

    let mean_samples = values.iter().sum::<f64>() / (values.len() as f64);
    let variance = values
        .iter()
        .map(|v| {
            let d = v - mean_samples;
            d * d
        })
        .sum::<f64>()
        / (values.len() as f64);
    let std_dev_samples = variance.sqrt();

    let trimmed_mean_samples = if values.len() >= 5 {
        let trim = 1usize;
        let slice = &values[trim..values.len() - trim];
        slice.iter().sum::<f64>() / (slice.len() as f64)
    } else {
        median_samples
    };

    let n = accepted.len() as f64;
    let mean_x = accepted.iter().map(|t| t.trial_index as f64).sum::<f64>() / n;
    let mean_y = accepted.iter().map(|t| t.latency_samples).sum::<f64>() / n;
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    for t in &accepted {
        let dx = (t.trial_index as f64) - mean_x;
        let dy = t.latency_samples - mean_y;
        num += dx * dy;
        den += dx * dx;
    }
    let drift_slope_samples_per_trial = if den > EPSILON { num / den } else { 0.0 };

    let inv_count = accepted.iter().filter(|t| t.polarity_inverted).count();
    let consensus_polarity_inverted = inv_count * 2 > accepted.len();

    let mean_snr_db = accepted.iter().map(|t| t.snr_db).sum::<f64>() / n;
    let mean_confidence = accepted.iter().map(|t| t.confidence).sum::<f64>() / n;

    Ok(RoundtripStatistics {
        accepted_count,
        rejected_count,
        median_samples,
        mean_samples,
        trimmed_mean_samples,
        std_dev_samples,
        min_samples,
        max_samples,
        jitter_p2p_samples,
        iqr_samples,
        mad_samples,
        drift_slope_samples_per_trial,
        consensus_polarity_inverted,
        mean_snr_db,
        mean_confidence,
    })
}

pub fn compute_compensation_breakdown(
    measured_samples: f64,
    driver_reported_samples: usize,
    manual_trim_samples: i64,
    sample_rate_hz: u32,
    max_compensation_samples: usize,
) -> Result<CompensationBreakdown, CalError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(CalError::InvalidSampleRate(sample_rate_hz));
    }
    if !measured_samples.is_finite() || measured_samples < 0.0 {
        return Err(CalError::NonFiniteSample(0));
    }
    let driver_f = driver_reported_samples as f64;
    let excess_hardware_samples = measured_samples - driver_f;
    let combined = excess_hardware_samples + (manual_trim_samples as f64);
    let final_integer_offset = combined.round() as i64;
    let residual_fractional_samples = combined - (final_integer_offset as f64);
    let effective_roundtrip_ms = samples_to_ms(measured_samples, sample_rate_hz)?;
    let phase_error_deg_at_1khz =
        compute_phase_error_deg(residual_fractional_samples, 1_000.0, sample_rate_hz)?;
    let required_abs = final_integer_offset.unsigned_abs() as usize;
    let within_budget = required_abs <= max_compensation_samples;

    Ok(CompensationBreakdown {
        measured_total_samples: measured_samples,
        driver_reported_samples,
        excess_hardware_samples,
        manual_trim_samples,
        final_integer_offset,
        residual_fractional_samples,
        effective_roundtrip_ms,
        sample_rate_hz,
        phase_error_deg_at_1khz,
        within_budget,
    })
}

pub fn run_insert_calibration(
    request: &InsertCalibrationRequest,
    captures: &[Vec<f64>],
    calibrated_at_unix_ms: u64,
) -> Result<InsertCalibrationResult, CalError> {
    request.validate()?;
    if calibrated_at_unix_ms == 0 {
        return Err(CalError::InvalidTimestamp(calibrated_at_unix_ms));
    }
    if captures.is_empty() {
        return Err(CalError::EmptySignal);
    }

    let reference = generate_ping_signal(&request.signal_config)?;
    let mut trials = Vec::with_capacity(captures.len());

    for (idx, captured) in captures.iter().enumerate() {
        let quality = match check_signal_safety(captured, &request.thresholds) {
            Ok(q) => q,
            Err(err) => {
                trials.push(TrialMeasurement {
                    trial_index: idx,
                    raw_lag_samples: 0.0,
                    latency_samples: 0.0,
                    snr_db: 0.0,
                    confidence: 0.0,
                    polarity_inverted: false,
                    peak_dbfs: -120.0,
                    accepted: false,
                    reject_reason: Some(err.to_string()),
                });
                continue;
            }
        };

        if quality.dc_offset.abs() > request.thresholds.max_dc_offset {
            trials.push(TrialMeasurement {
                trial_index: idx,
                raw_lag_samples: 0.0,
                latency_samples: 0.0,
                snr_db: quality.snr_db,
                confidence: 0.0,
                polarity_inverted: false,
                peak_dbfs: quality.peak_dbfs,
                accepted: false,
                reject_reason: Some(format!("直流偏移过大：{:.4}", quality.dc_offset)),
            });
            continue;
        }

        if quality.snr_db < request.thresholds.min_snr_db {
            trials.push(TrialMeasurement {
                trial_index: idx,
                raw_lag_samples: 0.0,
                latency_samples: 0.0,
                snr_db: quality.snr_db,
                confidence: 0.0,
                polarity_inverted: false,
                peak_dbfs: quality.peak_dbfs,
                accepted: false,
                reject_reason: Some(format!(
                    "信噪比不足：{:.2} dB < {:.2} dB",
                    quality.snr_db, request.thresholds.min_snr_db
                )),
            });
            continue;
        }

        let estimate = match estimate_roundtrip_peak(
            &reference,
            captured,
            &request.signal_config,
            &request.thresholds,
        ) {
            Ok(est) => est,
            Err(err) => {
                trials.push(TrialMeasurement {
                    trial_index: idx,
                    raw_lag_samples: 0.0,
                    latency_samples: 0.0,
                    snr_db: quality.snr_db,
                    confidence: 0.0,
                    polarity_inverted: false,
                    peak_dbfs: quality.peak_dbfs,
                    accepted: false,
                    reject_reason: Some(err.to_string()),
                });
                continue;
            }
        };

        if estimate.confidence < request.thresholds.min_confidence {
            trials.push(TrialMeasurement {
                trial_index: idx,
                raw_lag_samples: estimate.total_samples,
                latency_samples: estimate.total_samples,
                snr_db: quality.snr_db,
                confidence: estimate.confidence,
                polarity_inverted: estimate.polarity_inverted,
                peak_dbfs: quality.peak_dbfs,
                accepted: false,
                reject_reason: Some(format!(
                    "置信度不足：{:.3} < {:.3}",
                    estimate.confidence, request.thresholds.min_confidence
                )),
            });
            continue;
        }

        let latency_ms =
            samples_to_ms(estimate.total_samples, request.signal_config.sample_rate_hz)?;
        if latency_ms > request.thresholds.max_roundtrip_ms {
            trials.push(TrialMeasurement {
                trial_index: idx,
                raw_lag_samples: estimate.total_samples,
                latency_samples: estimate.total_samples,
                snr_db: quality.snr_db,
                confidence: estimate.confidence,
                polarity_inverted: estimate.polarity_inverted,
                peak_dbfs: quality.peak_dbfs,
                accepted: false,
                reject_reason: Some(format!(
                    "往返延迟超限：{latency_ms:.3} ms > {:.3} ms",
                    request.thresholds.max_roundtrip_ms
                )),
            });
            continue;
        }

        trials.push(TrialMeasurement {
            trial_index: idx,
            raw_lag_samples: estimate.total_samples,
            latency_samples: estimate.total_samples,
            snr_db: quality.snr_db,
            confidence: estimate.confidence,
            polarity_inverted: estimate.polarity_inverted,
            peak_dbfs: quality.peak_dbfs,
            accepted: true,
            reject_reason: None,
        });
    }

    let statistics =
        compute_roundtrip_statistics(&trials, request.thresholds.min_convergence_trials)?;
    let compensation = compute_compensation_breakdown(
        statistics.trimmed_mean_samples,
        request.driver_reported_roundtrip_samples,
        request.manual_trim_samples,
        request.signal_config.sample_rate_hz,
        request.thresholds.max_compensation_samples,
    )?;

    let mut notes = Vec::new();
    let mut status = CalibrationStatus::Converged;

    if !compensation.within_budget {
        return Err(CalError::CompensationBudgetExceeded {
            required: compensation.final_integer_offset.unsigned_abs() as usize,
            budget: request.thresholds.max_compensation_samples,
        });
    }

    if statistics.jitter_p2p_samples > request.thresholds.max_jitter_samples {
        status = CalibrationStatus::Warning;
        notes.push(format!(
            "峰峰值抖动 {:.3} 采样超过理想阈值 {:.3} 采样",
            statistics.jitter_p2p_samples, request.thresholds.max_jitter_samples
        ));
    }

    if statistics.rejected_count > 0 {
        notes.push(format!("已剔除 {} 轮异常测量", statistics.rejected_count));
    }

    if statistics.consensus_polarity_inverted {
        notes.push("检测到回环极性反转，建议在插入通道启用反相补偿".to_string());
    }

    if statistics.drift_slope_samples_per_trial.abs() > 0.25 {
        status = CalibrationStatus::Warning;
        notes.push(format!(
            "检测到时基漂移趋势：{:.3} 采样/轮",
            statistics.drift_slope_samples_per_trial
        ));
    }

    Ok(InsertCalibrationResult {
        insert_id: request.insert_id.clone(),
        channel_pair: request.channel_pair.clone(),
        sample_rate_hz: request.signal_config.sample_rate_hz,
        buffer_frames: request.signal_config.buffer_frames,
        status,
        trials,
        statistics,
        compensation,
        calibrated_at_unix_ms,
        notes,
    })
}

pub fn profile_from_result(
    profile_id: impl Into<String>,
    device_name: impl Into<String>,
    result: &InsertCalibrationResult,
    tags: BTreeSet<String>,
) -> CalibrationProfile {
    CalibrationProfile {
        profile_id: profile_id.into(),
        insert_id: result.insert_id.clone(),
        device_name: device_name.into(),
        channel_pair: result.channel_pair.clone(),
        sample_rate_hz: result.sample_rate_hz,
        buffer_frames: result.buffer_frames,
        integer_offset_samples: result.compensation.final_integer_offset,
        fractional_offset_samples: result.compensation.residual_fractional_samples,
        polarity_inverted: result.statistics.consensus_polarity_inverted,
        snr_db: result.statistics.mean_snr_db,
        confidence: result.statistics.mean_confidence,
        jitter_samples: result.statistics.jitter_p2p_samples,
        updated_at_unix_ms: result.calibrated_at_unix_ms,
        tags,
    }
}

#[cfg(test)]
mod tests;
