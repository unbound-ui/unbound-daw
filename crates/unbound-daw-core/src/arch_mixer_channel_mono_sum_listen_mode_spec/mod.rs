use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn min_gain_db() -> f64 {
    -24.0
}

fn max_gain_db() -> f64 {
    6.0
}

fn default_max_channels() -> usize {
    128
}

fn silence_floor() -> f64 {
    1.0e-12
}

fn equal_power_gain_linear() -> f64 {
    std::f64::consts::FRAC_1_SQRT_2
}

fn voltage_sum_gain_db() -> f64 {
    20.0 * 0.5_f64.log10()
}

fn equal_power_gain_db() -> f64 {
    20.0 * equal_power_gain_linear().log10()
}

fn linear_to_db(linear: f64) -> f64 {
    let clamped = linear.abs().max(silence_floor());
    20.0 * clamped.log10()
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonoSumListenMode {
    StereoPassThrough,
    MonoSumLeftPlusRight,
    MonoDiffLeftMinusRight,
    LeftOnly,
    RightOnly,
}

impl MonoSumListenMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StereoPassThrough => "立体声直通",
            Self::MonoSumLeftPlusRight => "单声道求和(L+R)",
            Self::MonoDiffLeftMinusRight => "差值监听(L-R)",
            Self::LeftOnly => "仅左声道(L)",
            Self::RightOnly => "仅右声道(R)",
        }
    }

    pub fn requires_sum_compensation(self) -> bool {
        matches!(
            self,
            Self::MonoSumLeftPlusRight | Self::MonoDiffLeftMinusRight
        )
    }

    pub fn all_modes() -> [Self; 5] {
        [
            Self::StereoPassThrough,
            Self::MonoSumLeftPlusRight,
            Self::MonoDiffLeftMinusRight,
            Self::LeftOnly,
            Self::RightOnly,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LevelCompensationLaw {
    UnityZeroDb,
    EqualPowerMinus3Db,
    VoltageSumMinus6Db,
    CustomDb { gain_db: f64 },
}

impl LevelCompensationLaw {
    pub fn gain_db(self) -> f64 {
        match self {
            Self::UnityZeroDb => 0.0,
            Self::EqualPowerMinus3Db => equal_power_gain_db(),
            Self::VoltageSumMinus6Db => voltage_sum_gain_db(),
            Self::CustomDb { gain_db } => gain_db,
        }
    }

    pub fn gain_linear(self) -> f64 {
        match self {
            Self::UnityZeroDb => 1.0,
            Self::EqualPowerMinus3Db => equal_power_gain_linear(),
            Self::VoltageSumMinus6Db => 0.5,
            Self::CustomDb { gain_db } => db_to_linear(gain_db),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UnityZeroDb => "单位增益(0dB)",
            Self::EqualPowerMinus3Db => "等功率补偿(-3dB)",
            Self::VoltageSumMinus6Db => "电压求和补偿(-6dB)",
            Self::CustomDb { .. } => "自定义补偿",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhaseCorrelationHealth {
    InPhase,
    BalancedStereo,
    WeakCorrelation,
    SevereCancellationRisk,
}

impl PhaseCorrelationHealth {
    pub fn classify(correlation: f64, warn_threshold: f64, critical_threshold: f64) -> Self {
        if correlation < critical_threshold {
            Self::SevereCancellationRisk
        } else if correlation < warn_threshold {
            Self::WeakCorrelation
        } else if correlation < 0.5 {
            Self::BalancedStereo
        } else {
            Self::InPhase
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InPhase => "同相稳定",
            Self::BalancedStereo => "立体声平衡",
            Self::WeakCorrelation => "弱相关预警",
            Self::SevereCancellationRisk => "严重反相抵消风险",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MonoSumValidationError {
    InvalidChannelId(String),
    DuplicateChannelId(String),
    ChannelNotFound(String),
    NonFiniteSample {
        channel_id: String,
        frame_index: usize,
    },
    NonFiniteParameter {
        field: &'static str,
        value: f64,
    },
    GainOutOfRange {
        gain_db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidThresholdOrder {
        warn_threshold: f64,
        critical_threshold: f64,
    },
    InvalidPeakCeilingDb {
        ceiling_db: f64,
    },
    EmptyFrameBuffer {
        channel_id: String,
    },
    MismatchedChannelLength {
        left_len: usize,
        right_len: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidSmoothingMs {
        smoothing_ms: f64,
    },
    ExcessiveChannelCount {
        count: usize,
        limit: usize,
    },
}

impl fmt::Display for MonoSumValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelId(id) => {
                write!(f, "通道标识非法，不能为空或包含空白字符: {id}")
            }
            Self::DuplicateChannelId(id) => {
                write!(f, "通道标识重复，无法重复注册: {id}")
            }
            Self::ChannelNotFound(id) => {
                write!(f, "未找到指定的监听通道: {id}")
            }
            Self::NonFiniteSample {
                channel_id,
                frame_index,
            } => {
                write!(f, "通道 {channel_id} 第 {frame_index} 帧包含非有限采样值")
            }
            Self::NonFiniteParameter { field, value } => {
                write!(f, "参数 {field} 必须为有限数值，当前为 {value}")
            }
            Self::GainOutOfRange {
                gain_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "电平补偿增益 {gain_db:.2} dB 超出允许范围 [{min_db:.2}, {max_db:.2}] dB"
                )
            }
            Self::InvalidThresholdOrder {
                warn_threshold,
                critical_threshold,
            } => {
                write!(
                    f,
                    "相位阈值非法: 预警阈值({warn_threshold:.3})必须高于严重阈值({critical_threshold:.3})且均位于 [-1.0, 1.0]"
                )
            }
            Self::InvalidPeakCeilingDb { ceiling_db } => {
                write!(
                    f,
                    "峰值上限 {ceiling_db:.2} dBFS 非法，必须位于 [-36.0, 3.0] dBFS"
                )
            }
            Self::EmptyFrameBuffer { channel_id } => {
                write!(f, "通道 {channel_id} 采样缓冲区为空，无法执行单声道互检")
            }
            Self::MismatchedChannelLength {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "左右声道采样长度不一致: 左声道 {left_len} 帧，右声道 {right_len} 帧"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 非法，必须位于 [8000, 384000] Hz"
                )
            }
            Self::InvalidSmoothingMs { smoothing_ms } => {
                write!(
                    f,
                    "平滑过渡时长 {smoothing_ms:.2} ms 非法，必须位于 [0.0, 500.0] ms"
                )
            }
            Self::ExcessiveChannelCount { count, limit } => {
                write!(f, "通道数量 {count} 超过监听矩阵上限 {limit}")
            }
        }
    }
}

impl Error for MonoSumValidationError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrame {
    pub left: f64,
    pub right: f64,
}

impl StereoFrame {
    pub fn new(left: f64, right: f64) -> Self {
        Self { left, right }
    }

    pub fn from_slices(left: &[f64], right: &[f64]) -> Result<Vec<Self>, MonoSumValidationError> {
        if left.len() != right.len() {
            return Err(MonoSumValidationError::MismatchedChannelLength {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        Ok(left
            .iter()
            .zip(right.iter())
            .map(|(&l, &r)| Self { left: l, right: r })
            .collect())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonoSumChannelConfig {
    pub channel_id: String,
    pub listen_mode: MonoSumListenMode,
    pub compensation_law: LevelCompensationLaw,
    pub auto_polarity_invert_right: bool,
    pub peak_ceiling_dbfs: f64,
    pub phase_warn_threshold: f64,
    pub phase_critical_threshold: f64,
    pub smoothing_ms: f64,
    pub sample_rate_hz: u32,
    pub enabled: bool,
}

impl MonoSumChannelConfig {
    pub fn default_for_channel(channel_id: impl Into<String>) -> Self {
        Self {
            channel_id: channel_id.into(),
            listen_mode: MonoSumListenMode::MonoSumLeftPlusRight,
            compensation_law: LevelCompensationLaw::EqualPowerMinus3Db,
            auto_polarity_invert_right: false,
            peak_ceiling_dbfs: -0.3,
            phase_warn_threshold: 0.0,
            phase_critical_threshold: -0.3,
            smoothing_ms: 10.0,
            sample_rate_hz: 48_000,
            enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), MonoSumValidationError> {
        validate_channel_id(&self.channel_id)?;
        validate_compensation_law(self.compensation_law)?;
        if !self.peak_ceiling_dbfs.is_finite() {
            return Err(MonoSumValidationError::NonFiniteParameter {
                field: "peak_ceiling_dbfs",
                value: self.peak_ceiling_dbfs,
            });
        }
        if !(-36.0..=3.0).contains(&self.peak_ceiling_dbfs) {
            return Err(MonoSumValidationError::InvalidPeakCeilingDb {
                ceiling_db: self.peak_ceiling_dbfs,
            });
        }
        if !self.phase_warn_threshold.is_finite() {
            return Err(MonoSumValidationError::NonFiniteParameter {
                field: "phase_warn_threshold",
                value: self.phase_warn_threshold,
            });
        }
        if !self.phase_critical_threshold.is_finite() {
            return Err(MonoSumValidationError::NonFiniteParameter {
                field: "phase_critical_threshold",
                value: self.phase_critical_threshold,
            });
        }
        let warn_ok = (-1.0..=1.0).contains(&self.phase_warn_threshold);
        let critical_ok = (-1.0..=1.0).contains(&self.phase_critical_threshold);
        if !warn_ok || !critical_ok || self.phase_critical_threshold >= self.phase_warn_threshold {
            return Err(MonoSumValidationError::InvalidThresholdOrder {
                warn_threshold: self.phase_warn_threshold,
                critical_threshold: self.phase_critical_threshold,
            });
        }
        if !self.smoothing_ms.is_finite() {
            return Err(MonoSumValidationError::NonFiniteParameter {
                field: "smoothing_ms",
                value: self.smoothing_ms,
            });
        }
        if !(0.0..=500.0).contains(&self.smoothing_ms) {
            return Err(MonoSumValidationError::InvalidSmoothingMs {
                smoothing_ms: self.smoothing_ms,
            });
        }
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(MonoSumValidationError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        Ok(())
    }

    pub fn transition_gain_step_count(&self) -> usize {
        if self.smoothing_ms <= 0.0 {
            return 0;
        }
        ((self.smoothing_ms * self.sample_rate_hz as f64) / 1000.0).ceil() as usize
    }
}

fn validate_channel_id(id: &str) -> Result<(), MonoSumValidationError> {
    if id.is_empty() || id.trim() != id || id.chars().any(char::is_whitespace) {
        return Err(MonoSumValidationError::InvalidChannelId(id.to_owned()));
    }
    Ok(())
}

fn validate_compensation_law(law: LevelCompensationLaw) -> Result<(), MonoSumValidationError> {
    if let LevelCompensationLaw::CustomDb { gain_db } = law {
        if !gain_db.is_finite() {
            return Err(MonoSumValidationError::NonFiniteParameter {
                field: "gain_db",
                value: gain_db,
            });
        }
        let min_db = min_gain_db();
        let max_db = max_gain_db();
        if !(min_db..=max_db).contains(&gain_db) {
            return Err(MonoSumValidationError::GainOutOfRange {
                gain_db,
                min_db,
                max_db,
            });
        }
    }
    Ok(())
}

pub fn process_stereo_frame(
    frame: StereoFrame,
    listen_mode: MonoSumListenMode,
    compensation_law: LevelCompensationLaw,
    auto_polarity_invert_right: bool,
) -> StereoFrame {
    let gain = compensation_law.gain_linear();
    let right_eff = if auto_polarity_invert_right {
        -frame.right
    } else {
        frame.right
    };
    match listen_mode {
        MonoSumListenMode::StereoPassThrough => StereoFrame {
            left: frame.left * gain,
            right: right_eff * gain,
        },
        MonoSumListenMode::MonoSumLeftPlusRight => {
            let mono = (frame.left + right_eff) * gain;
            StereoFrame {
                left: mono,
                right: mono,
            }
        }
        MonoSumListenMode::MonoDiffLeftMinusRight => {
            let diff = (frame.left - right_eff) * gain;
            StereoFrame {
                left: diff,
                right: diff,
            }
        }
        MonoSumListenMode::LeftOnly => {
            let left_out = frame.left * gain;
            StereoFrame {
                left: left_out,
                right: left_out,
            }
        }
        MonoSumListenMode::RightOnly => {
            let right_out = right_eff * gain;
            StereoFrame {
                left: right_out,
                right: right_out,
            }
        }
    }
}

pub fn recommended_compensation_law(
    listen_mode: MonoSumListenMode,
    phase_correlation: f64,
) -> LevelCompensationLaw {
    if !listen_mode.requires_sum_compensation() {
        return LevelCompensationLaw::UnityZeroDb;
    }
    if phase_correlation >= 0.7 {
        LevelCompensationLaw::VoltageSumMinus6Db
    } else {
        LevelCompensationLaw::EqualPowerMinus3Db
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonoSumEvaluationMetrics {
    pub frame_count: usize,
    pub input_peak_left: f64,
    pub input_peak_right: f64,
    pub input_rms_left: f64,
    pub input_rms_right: f64,
    pub output_peak_left: f64,
    pub output_peak_right: f64,
    pub output_rms_left: f64,
    pub output_rms_right: f64,
    pub applied_gain_linear: f64,
    pub applied_gain_db: f64,
    pub energy_ratio_db: f64,
    pub phase_correlation: f64,
    pub phase_health: PhaseCorrelationHealth,
    pub cancellation_ratio_db: f64,
    pub mid_to_side_ratio_db: f64,
    pub clip_sample_count: usize,
    pub peak_ceiling_exceeded: bool,
    pub recommended_compensation: LevelCompensationLaw,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonoSumChannelReport {
    pub channel_id: String,
    pub listen_mode: MonoSumListenMode,
    pub metrics: MonoSumEvaluationMetrics,
    pub warnings: Vec<String>,
}

pub fn mono_sum_left_right_diff_listen(
    config: &MonoSumChannelConfig,
    frames: &[StereoFrame],
) -> Result<MonoSumChannelReport, MonoSumValidationError> {
    config.validate()?;
    if frames.is_empty() {
        return Err(MonoSumValidationError::EmptyFrameBuffer {
            channel_id: config.channel_id.clone(),
        });
    }

    let ceiling_linear = db_to_linear(config.peak_ceiling_dbfs);
    let active_mode = if config.enabled {
        config.listen_mode
    } else {
        MonoSumListenMode::StereoPassThrough
    };
    let active_law = if config.enabled {
        config.compensation_law
    } else {
        LevelCompensationLaw::UnityZeroDb
    };

    let mut in_peak_l = 0.0_f64;
    let mut in_peak_r = 0.0_f64;
    let mut out_peak_l = 0.0_f64;
    let mut out_peak_r = 0.0_f64;
    let mut in_sum_sq_l = 0.0_f64;
    let mut in_sum_sq_r = 0.0_f64;
    let mut out_sum_sq_l = 0.0_f64;
    let mut out_sum_sq_r = 0.0_f64;
    let mut cross_sum = 0.0_f64;
    let mut mid_sum_sq = 0.0_f64;
    let mut side_sum_sq = 0.0_f64;
    let mut clip_sample_count = 0_usize;

    for (idx, frame) in frames.iter().enumerate() {
        if !frame.left.is_finite() || !frame.right.is_finite() {
            return Err(MonoSumValidationError::NonFiniteSample {
                channel_id: config.channel_id.clone(),
                frame_index: idx,
            });
        }
        let right_eff = if config.auto_polarity_invert_right {
            -frame.right
        } else {
            frame.right
        };
        let out = process_stereo_frame(
            *frame,
            active_mode,
            active_law,
            config.auto_polarity_invert_right,
        );

        in_peak_l = in_peak_l.max(frame.left.abs());
        in_peak_r = in_peak_r.max(right_eff.abs());
        out_peak_l = out_peak_l.max(out.left.abs());
        out_peak_r = out_peak_r.max(out.right.abs());

        in_sum_sq_l += frame.left * frame.left;
        in_sum_sq_r += right_eff * right_eff;
        out_sum_sq_l += out.left * out.left;
        out_sum_sq_r += out.right * out.right;
        cross_sum += frame.left * right_eff;

        let mid = (frame.left + right_eff) * 0.5;
        let side = (frame.left - right_eff) * 0.5;
        mid_sum_sq += mid * mid;
        side_sum_sq += side * side;

        if out.left.abs() > ceiling_linear {
            clip_sample_count += 1;
        }
        if out.right.abs() > ceiling_linear {
            clip_sample_count += 1;
        }
    }

    let n = frames.len() as f64;
    let input_rms_left = (in_sum_sq_l / n).sqrt();
    let input_rms_right = (in_sum_sq_r / n).sqrt();
    let output_rms_left = (out_sum_sq_l / n).sqrt();
    let output_rms_right = (out_sum_sq_r / n).sqrt();

    let denom = (in_sum_sq_l * in_sum_sq_r).sqrt();
    let raw_corr = if denom <= silence_floor() {
        0.0
    } else {
        (cross_sum / denom).clamp(-1.0, 1.0)
    };
    let phase_correlation = if raw_corr.abs() < silence_floor() {
        0.0
    } else {
        raw_corr
    };
    let phase_health = PhaseCorrelationHealth::classify(
        phase_correlation,
        config.phase_warn_threshold,
        config.phase_critical_threshold,
    );

    let input_energy_rms = ((in_sum_sq_l + in_sum_sq_r) / (2.0 * n)).sqrt();
    let output_energy_rms = ((out_sum_sq_l + out_sum_sq_r) / (2.0 * n)).sqrt();
    let energy_ratio_db = linear_to_db(output_energy_rms) - linear_to_db(input_energy_rms);

    let mid_rms = (mid_sum_sq / n).sqrt();
    let side_rms = (side_sum_sq / n).sqrt();
    let cancellation_ratio_db = linear_to_db(mid_rms) - linear_to_db(input_energy_rms);
    let mid_to_side_ratio_db = linear_to_db(mid_rms) - linear_to_db(side_rms);

    let peak_ceiling_exceeded = clip_sample_count > 0;
    let recommended_compensation = recommended_compensation_law(active_mode, phase_correlation);

    let mut warnings = Vec::new();
    match phase_health {
        PhaseCorrelationHealth::SevereCancellationRisk => {
            warnings.push(format!(
                "检测到严重反相抵消风险，相关性系数为 {phase_correlation:.3}"
            ));
        }
        PhaseCorrelationHealth::WeakCorrelation => {
            warnings.push(format!(
                "检测到弱相关立体声信号，相关性系数为 {phase_correlation:.3}"
            ));
        }
        PhaseCorrelationHealth::BalancedStereo | PhaseCorrelationHealth::InPhase => {}
    }
    if peak_ceiling_exceeded {
        warnings.push(format!(
            "输出峰值超过上限 {:.2} dBFS，共触发 {clip_sample_count} 次越界采样",
            config.peak_ceiling_dbfs
        ));
    }
    if active_mode == MonoSumListenMode::MonoSumLeftPlusRight && cancellation_ratio_db < -6.0 {
        warnings.push(format!(
            "单声道求和后能量衰减达 {cancellation_ratio_db:.2} dB，建议复查左右相位"
        ));
    }

    Ok(MonoSumChannelReport {
        channel_id: config.channel_id.clone(),
        listen_mode: active_mode,
        metrics: MonoSumEvaluationMetrics {
            frame_count: frames.len(),
            input_peak_left: in_peak_l,
            input_peak_right: in_peak_r,
            input_rms_left,
            input_rms_right,
            output_peak_left: out_peak_l,
            output_peak_right: out_peak_r,
            output_rms_left,
            output_rms_right,
            applied_gain_linear: active_law.gain_linear(),
            applied_gain_db: active_law.gain_db(),
            energy_ratio_db,
            phase_correlation,
            phase_health,
            cancellation_ratio_db,
            mid_to_side_ratio_db,
            clip_sample_count,
            peak_ceiling_exceeded,
            recommended_compensation,
        },
        warnings,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonoSumListenMatrixSpec {
    channels: BTreeMap<String, MonoSumChannelConfig>,
    active_solo_channel: Option<String>,
    max_channels: usize,
}

impl MonoSumListenMatrixSpec {
    pub fn new(max_channels: usize) -> Self {
        Self {
            channels: BTreeMap::new(),
            active_solo_channel: None,
            max_channels: max_channels.max(1),
        }
    }

    pub fn with_default_limit() -> Self {
        Self::new(default_max_channels())
    }

    pub fn register_channel(
        &mut self,
        config: MonoSumChannelConfig,
    ) -> Result<(), MonoSumValidationError> {
        config.validate()?;
        if self.channels.contains_key(&config.channel_id) {
            return Err(MonoSumValidationError::DuplicateChannelId(
                config.channel_id,
            ));
        }
        let next_count = self.channels.len() + 1;
        if next_count > self.max_channels {
            return Err(MonoSumValidationError::ExcessiveChannelCount {
                count: next_count,
                limit: self.max_channels,
            });
        }
        self.channels.insert(config.channel_id.clone(), config);
        Ok(())
    }

    pub fn remove_channel(
        &mut self,
        channel_id: &str,
    ) -> Result<MonoSumChannelConfig, MonoSumValidationError> {
        let removed = self
            .channels
            .remove(channel_id)
            .ok_or_else(|| MonoSumValidationError::ChannelNotFound(channel_id.to_owned()))?;
        if self.active_solo_channel.as_deref() == Some(channel_id) {
            self.active_solo_channel = None;
        }
        Ok(removed)
    }

    pub fn get_channel(&self, channel_id: &str) -> Option<&MonoSumChannelConfig> {
        self.channels.get(channel_id)
    }

    pub fn channel_ids(&self) -> Vec<String> {
        self.channels.keys().cloned().collect()
    }

    pub fn set_listen_mode(
        &mut self,
        channel_id: &str,
        listen_mode: MonoSumListenMode,
    ) -> Result<(), MonoSumValidationError> {
        let entry = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| MonoSumValidationError::ChannelNotFound(channel_id.to_owned()))?;
        entry.listen_mode = listen_mode;
        Ok(())
    }

    pub fn set_compensation_law(
        &mut self,
        channel_id: &str,
        compensation_law: LevelCompensationLaw,
    ) -> Result<(), MonoSumValidationError> {
        validate_compensation_law(compensation_law)?;
        let entry = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| MonoSumValidationError::ChannelNotFound(channel_id.to_owned()))?;
        entry.compensation_law = compensation_law;
        Ok(())
    }

    pub fn set_polarity_invert_right(
        &mut self,
        channel_id: &str,
        invert: bool,
    ) -> Result<(), MonoSumValidationError> {
        let entry = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| MonoSumValidationError::ChannelNotFound(channel_id.to_owned()))?;
        entry.auto_polarity_invert_right = invert;
        Ok(())
    }

    pub fn set_solo_channel(
        &mut self,
        channel_id: Option<&str>,
    ) -> Result<(), MonoSumValidationError> {
        if let Some(id) = channel_id {
            if !self.channels.contains_key(id) {
                return Err(MonoSumValidationError::ChannelNotFound(id.to_owned()));
            }
            self.active_solo_channel = Some(id.to_owned());
        } else {
            self.active_solo_channel = None;
        }
        Ok(())
    }

    pub fn active_solo_channel(&self) -> Option<&str> {
        self.active_solo_channel.as_deref()
    }

    pub fn evaluate_channel(
        &self,
        channel_id: &str,
        frames: &[StereoFrame],
    ) -> Result<MonoSumChannelReport, MonoSumValidationError> {
        let config = self
            .channels
            .get(channel_id)
            .ok_or_else(|| MonoSumValidationError::ChannelNotFound(channel_id.to_owned()))?;
        mono_sum_left_right_diff_listen(config, frames)
    }

    pub fn evaluate_all(
        &self,
        buffers: &BTreeMap<String, Vec<StereoFrame>>,
    ) -> Result<BTreeMap<String, MonoSumChannelReport>, MonoSumValidationError> {
        let mut reports = BTreeMap::new();
        for (channel_id, config) in &self.channels {
            if let Some(solo) = self.active_solo_channel.as_deref()
                && solo != channel_id
            {
                continue;
            }
            let frames = buffers.get(channel_id).ok_or_else(|| {
                MonoSumValidationError::EmptyFrameBuffer {
                    channel_id: channel_id.clone(),
                }
            })?;
            let report = mono_sum_left_right_diff_listen(config, frames)?;
            reports.insert(channel_id.clone(), report);
        }
        Ok(reports)
    }

    pub fn audit_phase_risks(
        &self,
        reports: &BTreeMap<String, MonoSumChannelReport>,
    ) -> BTreeSet<String> {
        let mut risky = BTreeSet::new();
        for (channel_id, report) in reports {
            if matches!(
                report.metrics.phase_health,
                PhaseCorrelationHealth::WeakCorrelation
                    | PhaseCorrelationHealth::SevereCancellationRisk
            ) {
                risky.insert(channel_id.clone());
            }
        }
        risky
    }

    pub fn summary_tags(&self) -> BTreeSet<String> {
        let mut tags = BTreeSet::new();
        for config in self.channels.values() {
            if config.enabled {
                tags.insert(config.listen_mode.label_zh().to_owned());
                tags.insert(config.compensation_law.label_zh().to_owned());
            }
        }
        tags
    }
}

#[cfg(test)]
mod tests;
