use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BUFFER_SIZE_FRAMES: u32 = 16;
const MAX_BUFFER_SIZE_FRAMES: u32 = 8_192;
const MIN_STIMULUS_DBFS: f64 = -36.0;
const MAX_STIMULUS_DBFS: f64 = -0.5;
const MAX_PING_REPEATS: u8 = 16;
const CLIP_THRESHOLD_LINEAR: f64 = 0.999;
const MIN_CORRELATION_CONFIDENCE: f64 = 0.35;
const MIN_POLARITY_CONFIDENCE: f64 = 0.55;
const DEFAULT_MIN_SNR_DB: f64 = 18.0;
const DEFAULT_MAX_JITTER_SAMPLES: f64 = 1.5;
const DEFAULT_MAX_SKEW_SAMPLES: f64 = 4.0;
const EPSILON_ENERGY: f64 = 1e-18;

#[derive(Debug, Clone, PartialEq)]
pub enum HardwareInsertCalError {
    EmptyIdentifier {
        field_name: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferSize {
        buffer_size_frames: u32,
    },
    TopologyPortCountMismatch {
        topology: InsertChannelTopology,
        send_count: usize,
        return_count: usize,
    },
    DuplicatePortAssignment {
        direction: String,
        device_id: String,
        channel_index: u16,
    },
    InvalidNominalLevel {
        level_dbu: f64,
    },
    InvalidStimulusAmplitude {
        amplitude_dbfs: f64,
    },
    InvalidStimulusWindow {
        detail: String,
    },
    InvalidRepeatCount {
        repeat_count: u8,
    },
    InvalidSearchBounds {
        min_latency_samples: usize,
        max_latency_samples: usize,
        capture_len: usize,
    },
    NonFiniteSignalDetected {
        channel_index: usize,
        sample_index: usize,
    },
    BufferLengthMismatch {
        left_len: usize,
        right_len: usize,
    },
    OpenLoopOrSilentReturn {
        channel_index: usize,
        peak_dbfs: f64,
        snr_db: f64,
    },
    LowCorrelationConfidence {
        channel_index: usize,
        correlation: f64,
    },
    EmptyTrialList,
    InvalidStateTransition {
        from: CalibrationSessionState,
        to: CalibrationSessionState,
    },
    ProfileNotFound {
        insert_id: String,
    },
    ProfileLocked {
        insert_id: String,
    },
    InvalidMixRatio {
        wet_mix: f64,
    },
}

impl fmt::Display for HardwareInsertCalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field_name } => {
                write!(f, "标定参数字段“{field_name}”不能为空字符串")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出有效范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}] Hz"
                )
            }
            Self::InvalidBufferSize { buffer_size_frames } => {
                write!(
                    f,
                    "缓冲帧数 {buffer_size_frames} 超出有效范围 [{MIN_BUFFER_SIZE_FRAMES}, {MAX_BUFFER_SIZE_FRAMES}]"
                )
            }
            Self::TopologyPortCountMismatch {
                topology,
                send_count,
                return_count,
            } => {
                write!(
                    f,
                    "声道拓扑“{}”与端口数量不匹配：发送端口 {send_count} 个，返回端口 {return_count} 个",
                    topology.label_zh()
                )
            }
            Self::DuplicatePortAssignment {
                direction,
                device_id,
                channel_index,
            } => {
                write!(
                    f,
                    "{direction}端口存在重复绑定：设备“{device_id}”声道 {channel_index}"
                )
            }
            Self::InvalidNominalLevel { level_dbu } => {
                write!(
                    f,
                    "标称电平 {level_dbu} dBu 非法或超出合理范围 [-30, +30] dBu"
                )
            }
            Self::InvalidStimulusAmplitude { amplitude_dbfs } => {
                write!(
                    f,
                    "脉冲激励电平 {amplitude_dbfs} dBFS 超出安全标定范围 [{MIN_STIMULUS_DBFS}, {MAX_STIMULUS_DBFS}] dBFS"
                )
            }
            Self::InvalidStimulusWindow { detail } => {
                write!(f, "脉冲激励时间窗配置非法：{detail}")
            }
            Self::InvalidRepeatCount { repeat_count } => {
                write!(
                    f,
                    "多脉冲重复次数 {repeat_count} 超出允许范围 [1, {MAX_PING_REPEATS}]"
                )
            }
            Self::InvalidSearchBounds {
                min_latency_samples,
                max_latency_samples,
                capture_len,
            } => {
                write!(
                    f,
                    "延迟搜索区间 [{min_latency_samples}, {max_latency_samples}] 与采集长度 {capture_len} 采样不合法"
                )
            }
            Self::NonFiniteSignalDetected {
                channel_index,
                sample_index,
            } => {
                write!(
                    f,
                    "通道 {channel_index} 第 {sample_index} 个采样点包含非有限浮点值"
                )
            }
            Self::BufferLengthMismatch {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "干湿信号或左右声道缓冲区长度不一致：{left_len} 与 {right_len}"
                )
            }
            Self::OpenLoopOrSilentReturn {
                channel_index,
                peak_dbfs,
                snr_db,
            } => {
                write!(
                    f,
                    "通道 {channel_index} 未检测到有效硬件回环信号（峰值 {peak_dbfs:.2} dBFS，信噪比 {snr_db:.2} dB）"
                )
            }
            Self::LowCorrelationConfidence {
                channel_index,
                correlation,
            } => {
                write!(
                    f,
                    "通道 {channel_index} 互相关置信度过低（{correlation:.4} < {MIN_CORRELATION_CONFIDENCE:.2}），可能存在失真、混响拖尾或串扰"
                )
            }
            Self::EmptyTrialList => {
                write!(f, "多次脉冲测量聚合列表不能为空")
            }
            Self::InvalidStateTransition { from, to } => {
                write!(
                    f,
                    "标定会话状态迁移非法：无法从“{}”迁移至“{}”",
                    from.label_zh(),
                    to.label_zh()
                )
            }
            Self::ProfileNotFound { insert_id } => {
                write!(f, "未找到硬件插入槽位“{insert_id}”的标定档案")
            }
            Self::ProfileLocked { insert_id } => {
                write!(f, "硬件插入槽位“{insert_id}”的标定档案已锁定，无法覆盖")
            }
            Self::InvalidMixRatio { wet_mix } => {
                write!(f, "干湿混合比例 {wet_mix} 必须为 [0.0, 1.0] 范围内的有限值")
            }
        }
    }
}

impl std::error::Error for HardwareInsertCalError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InsertChannelTopology {
    Mono,
    StereoLinked,
    DualMonoIndependent,
}

impl InsertChannelTopology {
    pub fn channel_count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::StereoLinked | Self::DualMonoIndependent => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道硬件插入",
            Self::StereoLinked => "立体声联动硬件插入",
            Self::DualMonoIndependent => "双单声道独立硬件插入",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwarePortEndpoint {
    pub device_id: String,
    pub channel_index: u16,
    pub nominal_level_dbu: f64,
    pub label: String,
}

impl HardwarePortEndpoint {
    pub fn validate(&self) -> Result<(), HardwareInsertCalError> {
        if self.device_id.trim().is_empty() {
            return Err(HardwareInsertCalError::EmptyIdentifier {
                field_name: "device_id".to_string(),
            });
        }
        if self.label.trim().is_empty() {
            return Err(HardwareInsertCalError::EmptyIdentifier {
                field_name: "label".to_string(),
            });
        }
        if !self.nominal_level_dbu.is_finite()
            || self.nominal_level_dbu < -30.0
            || self.nominal_level_dbu > 30.0
        {
            return Err(HardwareInsertCalError::InvalidNominalLevel {
                level_dbu: self.nominal_level_dbu,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareInsertRoute {
    pub insert_id: String,
    pub name: String,
    pub topology: InsertChannelTopology,
    pub send_ports: Vec<HardwarePortEndpoint>,
    pub return_ports: Vec<HardwarePortEndpoint>,
    pub sample_rate_hz: u32,
    pub buffer_size_frames: u32,
    pub driver_reported_output_latency_samples: u32,
    pub driver_reported_input_latency_samples: u32,
    pub safety_offset_samples: i32,
}

impl HardwareInsertRoute {
    pub fn validate(&self) -> Result<(), HardwareInsertCalError> {
        if self.insert_id.trim().is_empty() {
            return Err(HardwareInsertCalError::EmptyIdentifier {
                field_name: "insert_id".to_string(),
            });
        }
        if self.name.trim().is_empty() {
            return Err(HardwareInsertCalError::EmptyIdentifier {
                field_name: "name".to_string(),
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(HardwareInsertCalError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.buffer_size_frames < MIN_BUFFER_SIZE_FRAMES
            || self.buffer_size_frames > MAX_BUFFER_SIZE_FRAMES
        {
            return Err(HardwareInsertCalError::InvalidBufferSize {
                buffer_size_frames: self.buffer_size_frames,
            });
        }
        let target_channels = self.topology.channel_count();
        if self.send_ports.len() != target_channels || self.return_ports.len() != target_channels {
            return Err(HardwareInsertCalError::TopologyPortCountMismatch {
                topology: self.topology,
                send_count: self.send_ports.len(),
                return_count: self.return_ports.len(),
            });
        }
        validate_port_list("发送", &self.send_ports)?;
        validate_port_list("返回", &self.return_ports)?;
        Ok(())
    }

    pub fn driver_reported_roundtrip_samples(&self) -> i64 {
        i64::from(self.driver_reported_output_latency_samples)
            + i64::from(self.driver_reported_input_latency_samples)
            + i64::from(self.safety_offset_samples)
    }
}

fn validate_port_list(
    direction: &str,
    ports: &[HardwarePortEndpoint],
) -> Result<(), HardwareInsertCalError> {
    let mut seen: BTreeSet<(String, u16)> = BTreeSet::new();
    for port in ports {
        port.validate()?;
        let key = (port.device_id.clone(), port.channel_index);
        if !seen.insert(key) {
            return Err(HardwareInsertCalError::DuplicatePortAssignment {
                direction: direction.to_string(),
                device_id: port.device_id.clone(),
                channel_index: port.channel_index,
            });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PingStimulusKind {
    DiracImpulse,
    BandLimitedSincPulse,
    LogSweptSineBurst,
    MaximumLengthBurst,
}

impl PingStimulusKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DiracImpulse => "单样本冲激脉冲",
            Self::BandLimitedSincPulse => "窗函数限带 Sinc 脉冲",
            Self::LogSweptSineBurst => "短时对数扫频脉冲",
            Self::MaximumLengthBurst => "伪随机最大长度序列脉冲",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PingStimulusConfig {
    pub kind: PingStimulusKind,
    pub amplitude_dbfs: f64,
    pub pre_silence_samples: usize,
    pub pulse_length_samples: usize,
    pub listen_window_samples: usize,
    pub repeat_count: u8,
    pub inter_ping_gap_samples: usize,
    pub min_snr_db: f64,
    pub max_jitter_samples: f64,
}

impl Default for PingStimulusConfig {
    fn default() -> Self {
        Self {
            kind: PingStimulusKind::BandLimitedSincPulse,
            amplitude_dbfs: -6.0,
            pre_silence_samples: 128,
            pulse_length_samples: 63,
            listen_window_samples: 4_096,
            repeat_count: 5,
            inter_ping_gap_samples: 512,
            min_snr_db: DEFAULT_MIN_SNR_DB,
            max_jitter_samples: DEFAULT_MAX_JITTER_SAMPLES,
        }
    }
}

impl PingStimulusConfig {
    pub fn validate(&self) -> Result<(), HardwareInsertCalError> {
        if !self.amplitude_dbfs.is_finite()
            || self.amplitude_dbfs < MIN_STIMULUS_DBFS
            || self.amplitude_dbfs > MAX_STIMULUS_DBFS
        {
            return Err(HardwareInsertCalError::InvalidStimulusAmplitude {
                amplitude_dbfs: self.amplitude_dbfs,
            });
        }
        if self.pulse_length_samples == 0 || self.pulse_length_samples > 4_096 {
            return Err(HardwareInsertCalError::InvalidStimulusWindow {
                detail: "脉冲长度必须在 [1, 4096] 采样范围内".to_string(),
            });
        }
        if self.listen_window_samples < self.pulse_length_samples + 32 {
            return Err(HardwareInsertCalError::InvalidStimulusWindow {
                detail: "监听窗口长度必须大于脉冲长度至少 32 个采样".to_string(),
            });
        }
        if self.pre_silence_samples < 16 {
            return Err(HardwareInsertCalError::InvalidStimulusWindow {
                detail: "前置静音底噪采样窗口至少需要 16 个采样".to_string(),
            });
        }
        if self.repeat_count == 0 || self.repeat_count > MAX_PING_REPEATS {
            return Err(HardwareInsertCalError::InvalidRepeatCount {
                repeat_count: self.repeat_count,
            });
        }
        if !self.min_snr_db.is_finite() || self.min_snr_db < 3.0 || self.min_snr_db > 96.0 {
            return Err(HardwareInsertCalError::InvalidStimulusWindow {
                detail: "最低信噪比门限必须位于 [3.0, 96.0] dB 范围内".to_string(),
            });
        }
        if !self.max_jitter_samples.is_finite() || self.max_jitter_samples <= 0.0 {
            return Err(HardwareInsertCalError::InvalidStimulusWindow {
                detail: "最大抖动容限必须为正有限值".to_string(),
            });
        }
        Ok(())
    }

    pub fn amplitude_linear(&self) -> f64 {
        db_to_linear(self.amplitude_dbfs)
    }
}

pub fn synthesize_ping_stimulus(
    config: &PingStimulusConfig,
    sample_rate_hz: u32,
) -> Result<Vec<f64>, HardwareInsertCalError> {
    config.validate()?;
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(HardwareInsertCalError::InvalidSampleRate { sample_rate_hz });
    }
    let gain = config.amplitude_linear();
    let len = config.pulse_length_samples;
    let mut raw = vec![0.0_f64; len];

    match config.kind {
        PingStimulusKind::DiracImpulse => {
            raw[0] = 1.0;
        }
        PingStimulusKind::BandLimitedSincPulse => {
            let center = (len.saturating_sub(1)) as f64 * 0.5;
            let cutoff = 0.28_f64;
            for (idx, slot) in raw.iter_mut().enumerate() {
                let x = idx as f64 - center;
                let sinc = if x.abs() < 1e-12 {
                    1.0
                } else {
                    let arg = 2.0 * PI * cutoff * x;
                    arg.sin() / arg
                };
                let win = if len <= 1 {
                    1.0
                } else {
                    0.5 - 0.5 * (2.0 * PI * idx as f64 / (len - 1) as f64).cos()
                };
                *slot = sinc * win;
            }
        }
        PingStimulusKind::LogSweptSineBurst => {
            let f_start = 120.0_f64;
            let f_end = (f64::from(sample_rate_hz) * 0.42).min(18_000.0);
            let duration = (len as f64) / f64::from(sample_rate_hz);
            let ratio = (f_end / f_start).max(1.001);
            let ln_ratio = ratio.ln();
            for (idx, slot) in raw.iter_mut().enumerate() {
                let t = (idx as f64) / f64::from(sample_rate_hz);
                let phase = 2.0 * PI * f_start * duration / ln_ratio
                    * ((t / duration * ln_ratio).exp() - 1.0);
                let env = if len <= 1 {
                    1.0
                } else {
                    (PI * idx as f64 / (len - 1) as f64).sin()
                };
                *slot = phase.sin() * env;
            }
        }
        PingStimulusKind::MaximumLengthBurst => {
            let mut lfsr: u16 = 0x7ACE;
            for slot in raw.iter_mut() {
                let bit = lfsr & 1;
                let feedback = ((lfsr >> 0) ^ (lfsr >> 2) ^ (lfsr >> 3) ^ (lfsr >> 5)) & 1;
                lfsr = (lfsr >> 1) | (feedback << 15);
                *slot = if bit == 1 { 1.0 } else { -1.0 };
            }
        }
    }

    let mut max_abs = 0.0_f64;
    for sample in &raw {
        let abs_v = sample.abs();
        if abs_v > max_abs {
            max_abs = abs_v;
        }
    }
    if max_abs > 1e-12 {
        for sample in &mut raw {
            *sample = (*sample / max_abs) * gain;
        }
    }
    Ok(raw)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolarityState {
    Normal,
    Inverted,
    Ambiguous,
}

impl PolarityState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正相（同相）",
            Self::Inverted => "反相（180° 倒相）",
            Self::Ambiguous => "极性不确定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoopbackHealthGrade {
    Optimal,
    AcceptableWithWarning,
    DegradedHighJitter,
    Failed,
}

impl LoopbackHealthGrade {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Optimal => "优秀（稳定锁定）",
            Self::AcceptableWithWarning => "可用（含轻微告警）",
            Self::DegradedHighJitter => "降级（往返抖动偏高）",
            Self::Failed => "失败（回环不可用）",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SinglePingTrialMeasurement {
    pub channel_index: usize,
    pub integer_lag_samples: usize,
    pub fractional_offset_samples: f64,
    pub total_roundtrip_samples: f64,
    pub signed_correlation: f64,
    pub normalized_confidence: f64,
    pub polarity: PolarityState,
    pub return_peak_dbfs: f64,
    pub noise_floor_dbfs: f64,
    pub snr_db: f64,
    pub clipped: bool,
    pub sustained_feedback_detected: bool,
}

pub fn measure_single_ping_roundtrip(
    channel_index: usize,
    stimulus: &[f64],
    captured: &[f64],
    config: &PingStimulusConfig,
    min_latency_samples: usize,
    max_latency_samples: usize,
) -> Result<SinglePingTrialMeasurement, HardwareInsertCalError> {
    config.validate()?;
    validate_finite_slice(channel_index, stimulus)?;
    validate_finite_slice(channel_index, captured)?;

    if stimulus.is_empty()
        || min_latency_samples > max_latency_samples
        || max_latency_samples + stimulus.len() > captured.len()
    {
        return Err(HardwareInsertCalError::InvalidSearchBounds {
            min_latency_samples,
            max_latency_samples,
            capture_len: captured.len(),
        });
    }

    let pre_len = config.pre_silence_samples.min(captured.len());
    let noise_rms = compute_rms(&captured[..pre_len]).max(1e-9);
    let noise_floor_dbfs = linear_to_db(noise_rms);

    let mut return_peak = 0.0_f64;
    let mut clipped = false;
    for &sample in captured {
        let abs_v = sample.abs();
        if abs_v > return_peak {
            return_peak = abs_v;
        }
        if abs_v >= CLIP_THRESHOLD_LINEAR {
            clipped = true;
        }
    }
    let return_peak_dbfs = linear_to_db(return_peak.max(1e-9));

    let stim_energy: f64 = stimulus.iter().map(|s| s * s).sum();
    if stim_energy <= EPSILON_ENERGY {
        return Err(HardwareInsertCalError::InvalidStimulusWindow {
            detail: "激励脉冲能量为零".to_string(),
        });
    }

    let num_lags = max_latency_samples - min_latency_samples + 1;
    let mut corr_values = vec![0.0_f64; num_lags];
    let mut best_idx = 0usize;
    let mut best_abs_corr = -1.0_f64;
    let mut best_signed_corr = 0.0_f64;

    for (offset, corr_slot) in corr_values.iter_mut().enumerate() {
        let lag = min_latency_samples + offset;
        let window = &captured[lag..lag + stimulus.len()];
        let mut dot = 0.0_f64;
        let mut win_energy = 0.0_f64;
        for (&s, &c) in stimulus.iter().zip(window.iter()) {
            dot += s * c;
            win_energy += c * c;
        }
        let denom = (stim_energy * win_energy).sqrt();
        let norm_corr = if denom > EPSILON_ENERGY {
            (dot / denom).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        *corr_slot = norm_corr;
        let abs_corr = norm_corr.abs();
        if abs_corr > best_abs_corr {
            best_abs_corr = abs_corr;
            best_signed_corr = norm_corr;
            best_idx = offset;
        }
    }

    let integer_lag = min_latency_samples + best_idx;
    let signal_window = &captured[integer_lag..integer_lag + stimulus.len()];
    let signal_rms = compute_rms(signal_window).max(1e-9);
    let snr_db = 20.0 * (signal_rms / noise_rms).log10();

    if return_peak < 1e-5 || snr_db < config.min_snr_db {
        return Err(HardwareInsertCalError::OpenLoopOrSilentReturn {
            channel_index,
            peak_dbfs: return_peak_dbfs,
            snr_db,
        });
    }

    if best_abs_corr < MIN_CORRELATION_CONFIDENCE {
        return Err(HardwareInsertCalError::LowCorrelationConfidence {
            channel_index,
            correlation: best_abs_corr,
        });
    }

    let fractional_offset = if best_idx > 0 && best_idx + 1 < num_lags {
        let peak_sign = if best_signed_corr >= 0.0 { 1.0 } else { -1.0 };
        let y_prev = corr_values[best_idx - 1] * peak_sign;
        let y_mid = corr_values[best_idx] * peak_sign;
        let y_next = corr_values[best_idx + 1] * peak_sign;
        let denom = y_prev - 2.0 * y_mid + y_next;
        if denom.abs() > 1e-12 {
            (0.5 * (y_prev - y_next) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        }
    } else {
        0.0
    };

    let polarity = if best_abs_corr < MIN_POLARITY_CONFIDENCE {
        PolarityState::Ambiguous
    } else if best_signed_corr >= 0.0 {
        PolarityState::Normal
    } else {
        PolarityState::Inverted
    };

    let tail_start = (integer_lag + stimulus.len() + 16).min(captured.len());
    let sustained_feedback_detected = if captured.len() > tail_start + 32 {
        let tail_rms = compute_rms(&captured[tail_start..]);
        tail_rms > signal_rms * 0.65 && tail_rms > noise_rms * 8.0
    } else {
        false
    };

    let total_roundtrip_samples = (integer_lag as f64 + fractional_offset).max(0.0);

    Ok(SinglePingTrialMeasurement {
        channel_index,
        integer_lag_samples: integer_lag,
        fractional_offset_samples: fractional_offset,
        total_roundtrip_samples,
        signed_correlation: best_signed_corr,
        normalized_confidence: best_abs_corr,
        polarity,
        return_peak_dbfs,
        noise_floor_dbfs,
        snr_db,
        clipped,
        sustained_feedback_detected,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelCalibrationSummary {
    pub channel_index: usize,
    pub total_trials: usize,
    pub retained_trials: usize,
    pub rejected_outliers: usize,
    pub median_roundtrip_samples: f64,
    pub trimmed_mean_roundtrip_samples: f64,
    pub jitter_stddev_samples: f64,
    pub max_spread_samples: f64,
    pub mean_confidence: f64,
    pub mean_snr_db: f64,
    pub polarity: PolarityState,
    pub any_clipped: bool,
    pub any_feedback: bool,
    pub health_grade: LoopbackHealthGrade,
    pub warnings: Vec<String>,
}

pub fn aggregate_channel_trials(
    channel_index: usize,
    trials: &[SinglePingTrialMeasurement],
    max_jitter_samples: f64,
) -> Result<ChannelCalibrationSummary, HardwareInsertCalError> {
    if trials.is_empty() {
        return Err(HardwareInsertCalError::EmptyTrialList);
    }
    if !max_jitter_samples.is_finite() || max_jitter_samples <= 0.0 {
        return Err(HardwareInsertCalError::InvalidStimulusWindow {
            detail: "最大抖动容限必须为正有限值".to_string(),
        });
    }

    let mut latencies: Vec<f64> = trials.iter().map(|t| t.total_roundtrip_samples).collect();
    latencies.sort_by(|a, b| a.total_cmp(b));
    let median = compute_median_sorted(&latencies);

    let mut retained: Vec<&SinglePingTrialMeasurement> = Vec::new();
    let mut rejected_outliers = 0usize;
    let outlier_gate = (max_jitter_samples * 2.0).max(1.0);
    for trial in trials {
        if (trial.total_roundtrip_samples - median).abs() <= outlier_gate {
            retained.push(trial);
        } else {
            rejected_outliers += 1;
        }
    }
    if retained.is_empty() {
        for trial in trials {
            retained.push(trial);
        }
        rejected_outliers = 0;
    }

    let retained_count = retained.len();
    let mean_latency: f64 = retained
        .iter()
        .map(|t| t.total_roundtrip_samples)
        .sum::<f64>()
        / retained_count as f64;
    let variance: f64 = retained
        .iter()
        .map(|t| {
            let d = t.total_roundtrip_samples - mean_latency;
            d * d
        })
        .sum::<f64>()
        / retained_count as f64;
    let jitter_stddev = variance.sqrt();

    let mut min_lat = f64::INFINITY;
    let mut max_lat = f64::NEG_INFINITY;
    let mut sum_conf = 0.0_f64;
    let mut sum_snr = 0.0_f64;
    let mut normal_votes = 0usize;
    let mut inverted_votes = 0usize;
    let mut any_clipped = false;
    let mut any_feedback = false;

    for trial in &retained {
        if trial.total_roundtrip_samples < min_lat {
            min_lat = trial.total_roundtrip_samples;
        }
        if trial.total_roundtrip_samples > max_lat {
            max_lat = trial.total_roundtrip_samples;
        }
        sum_conf += trial.normalized_confidence;
        sum_snr += trial.snr_db;
        match trial.polarity {
            PolarityState::Normal => normal_votes += 1,
            PolarityState::Inverted => inverted_votes += 1,
            PolarityState::Ambiguous => {}
        }
        if trial.clipped {
            any_clipped = true;
        }
        if trial.sustained_feedback_detected {
            any_feedback = true;
        }
    }

    let max_spread = (max_lat - min_lat).max(0.0);
    let mean_confidence = sum_conf / retained_count as f64;
    let mean_snr_db = sum_snr / retained_count as f64;

    let polarity = if normal_votes > inverted_votes && normal_votes * 2 > retained_count {
        PolarityState::Normal
    } else if inverted_votes > normal_votes && inverted_votes * 2 > retained_count {
        PolarityState::Inverted
    } else {
        PolarityState::Ambiguous
    };

    let mut warnings = Vec::new();
    if any_clipped {
        warnings.push("硬件返回通道出现削波，建议调低脉冲激励电平或硬件输出增益".to_string());
    }
    if any_feedback {
        warnings.push("检测到持续回环尾音或自激啸叫，请确认未开启硬件直通监听".to_string());
    }
    if rejected_outliers > 0 {
        warnings.push(format!(
            "已剔除 {rejected_outliers} 次离群脉冲测量样本以抑制系统调度抖动"
        ));
    }
    if polarity == PolarityState::Inverted {
        warnings
            .push("检测到外部硬件回路存在 180° 极性反转，将在返回端启用相位翻转补偿".to_string());
    } else if polarity == PolarityState::Ambiguous {
        warnings.push("多次测量极性判定不一致，请检查模拟接线平衡性与硬件旁通状态".to_string());
    }
    if jitter_stddev > max_jitter_samples {
        warnings.push(format!(
            "往返延迟标准差 {jitter_stddev:.3} 采样超过容限 {max_jitter_samples:.3} 采样"
        ));
    }

    let health_grade = if any_feedback || polarity == PolarityState::Ambiguous {
        LoopbackHealthGrade::Failed
    } else if jitter_stddev > max_jitter_samples {
        LoopbackHealthGrade::DegradedHighJitter
    } else if any_clipped || rejected_outliers > 0 || polarity == PolarityState::Inverted {
        LoopbackHealthGrade::AcceptableWithWarning
    } else {
        LoopbackHealthGrade::Optimal
    };

    Ok(ChannelCalibrationSummary {
        channel_index,
        total_trials: trials.len(),
        retained_trials: retained_count,
        rejected_outliers,
        median_roundtrip_samples: median,
        trimmed_mean_roundtrip_samples: mean_latency,
        jitter_stddev_samples: jitter_stddev,
        max_spread_samples: max_spread,
        mean_confidence,
        mean_snr_db,
        polarity,
        any_clipped,
        any_feedback,
        health_grade,
        warnings,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PdcCompensationMode {
    IntegerNearest,
    IntegerPlusFractionalAllpass,
    ManualOverride,
}

impl PdcCompensationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::IntegerNearest => "整采样就近补偿",
            Self::IntegerPlusFractionalAllpass => "整采样加一阶全通分数延迟精修",
            Self::ManualOverride => "手动偏移覆盖补偿",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StereoAlignmentPolicy {
    LockToMaxChannelWithDeltaTrim,
    AverageLinkedChannels,
    IndependentPerChannel,
}

impl StereoAlignmentPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LockToMaxChannelWithDeltaTrim => "以最大延迟声道为基准并微调另一声道",
            Self::AverageLinkedChannels => "立体声均值联动对齐",
            Self::IndependentPerChannel => "双单声道独立延迟补偿",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPhaseAlignmentSpec {
    pub channel_index: usize,
    pub measured_roundtrip_samples: f64,
    pub integer_dry_delay_samples: u32,
    pub fractional_allpass_delay_samples: f64,
    pub thiran_allpass_coeff: f64,
    pub invert_return_polarity: bool,
    pub residual_phase_error_samples: f64,
    pub phase_error_deg_1khz: f64,
    pub phase_error_deg_10khz: f64,
    pub comb_notch_first_hz: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DryWetPhaseAlignmentPlan {
    pub pdc_mode: PdcCompensationMode,
    pub stereo_policy: StereoAlignmentPolicy,
    pub sample_rate_hz: u32,
    pub pdc_report_samples: u32,
    pub driver_reported_roundtrip_samples: i64,
    pub residual_external_latency_samples: f64,
    pub inter_channel_skew_samples: f64,
    pub skew_warning: Option<String>,
    pub channel_specs: Vec<ChannelPhaseAlignmentSpec>,
    pub comb_filter_risk_level: CombFilterRiskLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CombFilterRiskLevel {
    Negligible,
    Low,
    Moderate,
    Severe,
}

impl CombFilterRiskLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Negligible => "可忽略（相位高度一致）",
            Self::Low => "低风险（高频轻微相移）",
            Self::Moderate => "中等风险（存在可闻梳状滤波倾向）",
            Self::Severe => "高风险（干湿混合将产生明显相位抵消）",
        }
    }
}

pub fn compute_thiran_first_order_coeff(fractional_delay_samples: f64) -> f64 {
    let clamped = fractional_delay_samples.clamp(0.0, 0.999);
    (1.0 - clamped) / (1.0 + clamped)
}

pub fn build_dry_wet_phase_alignment_plan(
    route: &HardwareInsertRoute,
    channel_summaries: &[ChannelCalibrationSummary],
    pdc_mode: PdcCompensationMode,
    stereo_policy: StereoAlignmentPolicy,
    manual_override_samples: Option<f64>,
) -> Result<DryWetPhaseAlignmentPlan, HardwareInsertCalError> {
    route.validate()?;
    let target_channels = route.topology.channel_count();
    if channel_summaries.len() != target_channels {
        return Err(HardwareInsertCalError::TopologyPortCountMismatch {
            topology: route.topology,
            send_count: target_channels,
            return_count: channel_summaries.len(),
        });
    }

    let raw_latencies: Vec<f64> = channel_summaries
        .iter()
        .map(|s| match pdc_mode {
            PdcCompensationMode::ManualOverride => match manual_override_samples {
                Some(v) if v.is_finite() && v >= 0.0 => v,
                _ => s.trimmed_mean_roundtrip_samples,
            },
            PdcCompensationMode::IntegerNearest
            | PdcCompensationMode::IntegerPlusFractionalAllpass => s.trimmed_mean_roundtrip_samples,
        })
        .collect();

    let inter_channel_skew_samples = if raw_latencies.len() == 2 {
        (raw_latencies[0] - raw_latencies[1]).abs()
    } else {
        0.0
    };

    let skew_warning = if inter_channel_skew_samples > DEFAULT_MAX_SKEW_SAMPLES {
        Some(format!(
            "左右声道往返延迟偏差达 {inter_channel_skew_samples:.3} 采样，超出容限 {DEFAULT_MAX_SKEW_SAMPLES:.1} 采样，请检查外置立体声硬件双通道路径一致性"
        ))
    } else {
        None
    };

    let effective_targets: Vec<f64> = if raw_latencies.len() == 2 {
        match stereo_policy {
            StereoAlignmentPolicy::LockToMaxChannelWithDeltaTrim => {
                let max_lat = raw_latencies[0].max(raw_latencies[1]);
                vec![max_lat, max_lat]
            }
            StereoAlignmentPolicy::AverageLinkedChannels => {
                let avg = 0.5 * (raw_latencies[0] + raw_latencies[1]);
                vec![avg, avg]
            }
            StereoAlignmentPolicy::IndependentPerChannel => raw_latencies.clone(),
        }
    } else {
        raw_latencies.clone()
    };

    let mut channel_specs = Vec::with_capacity(channel_summaries.len());
    let mut max_pdc_samples = 0u32;
    let mut worst_residual_samples = 0.0_f64;

    for (idx, summary) in channel_summaries.iter().enumerate() {
        let measured = raw_latencies[idx];
        let target_lat = effective_targets[idx];

        let (integer_dry_delay_samples, fractional_allpass_delay_samples, residual_error) =
            match pdc_mode {
                PdcCompensationMode::IntegerNearest | PdcCompensationMode::ManualOverride => {
                    let rounded = target_lat.round().max(0.0);
                    let int_delay = rounded as u32;
                    let residual = (measured - f64::from(int_delay)).abs();
                    (int_delay, 0.0, residual)
                }
                PdcCompensationMode::IntegerPlusFractionalAllpass => {
                    let floored = measured.floor().max(0.0);
                    let frac = (measured - floored).clamp(0.0, 0.999);
                    let base_int = floored as u32;
                    let residual = (target_lat - measured).abs() * 0.05;
                    (base_int, frac, residual)
                }
            };

        let thiran_coeff = compute_thiran_first_order_coeff(fractional_allpass_delay_samples);
        let sr = f64::from(route.sample_rate_hz);
        let phase_err_1k = 360.0 * 1_000.0 * residual_error / sr;
        let phase_err_10k = 360.0 * 10_000.0 * residual_error / sr;
        let comb_notch_first_hz = if residual_error > 1e-4 {
            Some(sr / (2.0 * residual_error))
        } else {
            None
        };

        if integer_dry_delay_samples > max_pdc_samples {
            max_pdc_samples = integer_dry_delay_samples;
        }
        if residual_error > worst_residual_samples {
            worst_residual_samples = residual_error;
        }

        channel_specs.push(ChannelPhaseAlignmentSpec {
            channel_index: summary.channel_index,
            measured_roundtrip_samples: measured,
            integer_dry_delay_samples,
            fractional_allpass_delay_samples,
            thiran_allpass_coeff: thiran_coeff,
            invert_return_polarity: summary.polarity == PolarityState::Inverted,
            residual_phase_error_samples: residual_error,
            phase_error_deg_1khz: phase_err_1k,
            phase_error_deg_10khz: phase_err_10k,
            comb_notch_first_hz,
        });
    }

    let driver_reported = route.driver_reported_roundtrip_samples();
    let mean_measured = raw_latencies.iter().sum::<f64>() / raw_latencies.len() as f64;
    let residual_external_latency_samples = mean_measured - driver_reported as f64;

    let worst_phase_10k =
        360.0 * 10_000.0 * worst_residual_samples / f64::from(route.sample_rate_hz);
    let comb_filter_risk_level = if worst_phase_10k <= 5.0 {
        CombFilterRiskLevel::Negligible
    } else if worst_phase_10k <= 20.0 {
        CombFilterRiskLevel::Low
    } else if worst_phase_10k <= 60.0 {
        CombFilterRiskLevel::Moderate
    } else {
        CombFilterRiskLevel::Severe
    };

    Ok(DryWetPhaseAlignmentPlan {
        pdc_mode,
        stereo_policy,
        sample_rate_hz: route.sample_rate_hz,
        pdc_report_samples: max_pdc_samples,
        driver_reported_roundtrip_samples: driver_reported,
        residual_external_latency_samples,
        inter_channel_skew_samples,
        skew_warning,
        channel_specs,
        comb_filter_risk_level,
    })
}

pub fn apply_dry_wet_alignment_preview(
    dry_buffer: &[f64],
    wet_return_buffer: &[f64],
    spec: &ChannelPhaseAlignmentSpec,
    wet_mix: f64,
) -> Result<Vec<f64>, HardwareInsertCalError> {
    if !wet_mix.is_finite() || !(0.0..=1.0).contains(&wet_mix) {
        return Err(HardwareInsertCalError::InvalidMixRatio { wet_mix });
    }
    if dry_buffer.len() != wet_return_buffer.len() {
        return Err(HardwareInsertCalError::BufferLengthMismatch {
            left_len: dry_buffer.len(),
            right_len: wet_return_buffer.len(),
        });
    }
    validate_finite_slice(spec.channel_index, dry_buffer)?;
    validate_finite_slice(spec.channel_index, wet_return_buffer)?;

    let len = dry_buffer.len();
    let int_delay = spec.integer_dry_delay_samples as usize;
    let mut delayed_dry = vec![0.0_f64; len];
    for idx in int_delay..len {
        delayed_dry[idx] = dry_buffer[idx - int_delay];
    }

    let aligned_dry = if spec.fractional_allpass_delay_samples > 1e-6 {
        let a = spec.thiran_allpass_coeff;
        let mut out = vec![0.0_f64; len];
        let mut prev_x = 0.0_f64;
        let mut prev_y = 0.0_f64;
        for idx in 0..len {
            let x = delayed_dry[idx];
            let y = a * x + prev_x - a * prev_y;
            prev_x = x;
            prev_y = y;
            out[idx] = y;
        }
        out
    } else {
        delayed_dry
    };

    let polarity_sign = if spec.invert_return_polarity {
        -1.0
    } else {
        1.0
    };
    let dry_gain = 1.0 - wet_mix;
    let mut mixed = vec![0.0_f64; len];
    for idx in 0..len {
        mixed[idx] = aligned_dry[idx] * dry_gain + wet_return_buffer[idx] * polarity_sign * wet_mix;
    }
    Ok(mixed)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CalibrationSessionState {
    Idle,
    Armed,
    EmittingPing,
    CapturingReturn,
    Analyzing,
    Calibrated,
    Faulted,
}

impl CalibrationSessionState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲待命",
            Self::Armed => "已就绪待发射",
            Self::EmittingPing => "正在发射标定脉冲",
            Self::CapturingReturn => "正在采集硬件回环",
            Self::Analyzing => "正在计算互相关与相位",
            Self::Calibrated => "标定完成并锁定",
            Self::Faulted => "标定异常故障",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationSessionMachine {
    insert_id: String,
    state: CalibrationSessionState,
    transition_log: Vec<String>,
    last_fault_reason: Option<String>,
}

impl CalibrationSessionMachine {
    pub fn new(insert_id: &str) -> Result<Self, HardwareInsertCalError> {
        if insert_id.trim().is_empty() {
            return Err(HardwareInsertCalError::EmptyIdentifier {
                field_name: "insert_id".to_string(),
            });
        }
        Ok(Self {
            insert_id: insert_id.to_string(),
            state: CalibrationSessionState::Idle,
            transition_log: vec!["初始化标定会话：空闲待命".to_string()],
            last_fault_reason: None,
        })
    }

    pub fn insert_id(&self) -> &str {
        &self.insert_id
    }

    pub fn state(&self) -> CalibrationSessionState {
        self.state
    }

    pub fn transition_log(&self) -> &[String] {
        &self.transition_log
    }

    pub fn last_fault_reason(&self) -> Option<&str> {
        self.last_fault_reason.as_deref()
    }

    pub fn transition_to(
        &mut self,
        next: CalibrationSessionState,
        note: &str,
    ) -> Result<(), HardwareInsertCalError> {
        let allowed = matches!(
            (self.state, next),
            (
                CalibrationSessionState::Idle,
                CalibrationSessionState::Armed
            ) | (
                CalibrationSessionState::Armed,
                CalibrationSessionState::EmittingPing
            ) | (
                CalibrationSessionState::EmittingPing,
                CalibrationSessionState::CapturingReturn
            ) | (
                CalibrationSessionState::CapturingReturn,
                CalibrationSessionState::Analyzing
            ) | (
                CalibrationSessionState::Analyzing,
                CalibrationSessionState::Calibrated
            ) | (
                CalibrationSessionState::Calibrated,
                CalibrationSessionState::Armed
            ) | (
                CalibrationSessionState::Faulted,
                CalibrationSessionState::Idle
            ) | (_, CalibrationSessionState::Faulted)
        );
        if !allowed {
            return Err(HardwareInsertCalError::InvalidStateTransition {
                from: self.state,
                to: next,
            });
        }
        let prev = self.state;
        self.state = next;
        if next == CalibrationSessionState::Faulted {
            self.last_fault_reason = Some(note.to_string());
        } else if next == CalibrationSessionState::Idle {
            self.last_fault_reason = None;
        }
        self.transition_log.push(format!(
            "{} -> {}：{}",
            prev.label_zh(),
            next.label_zh(),
            note
        ));
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareInsertCalibrationProfile {
    pub route: HardwareInsertRoute,
    pub stimulus_config: PingStimulusConfig,
    pub channel_summaries: Vec<ChannelCalibrationSummary>,
    pub alignment_plan: DryWetPhaseAlignmentPlan,
    pub calibrated_epoch_ms: u64,
    pub locked: bool,
}

impl HardwareInsertCalibrationProfile {
    pub fn overall_health_grade(&self) -> LoopbackHealthGrade {
        let mut worst = LoopbackHealthGrade::Optimal;
        for summary in &self.channel_summaries {
            if summary.health_grade > worst {
                worst = summary.health_grade;
            }
        }
        worst
    }

    pub fn format_diagnostic_report(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "硬件插入槽位：{}（{}）",
            self.route.name, self.route.insert_id
        ));
        lines.push(format!(
            "拓扑：{} | 采样率：{} Hz | 缓冲：{} 帧",
            self.route.topology.label_zh(),
            self.route.sample_rate_hz,
            self.route.buffer_size_frames
        ));
        lines.push(format!(
            "激励信号：{}（{:.1} dBFS）| 补偿模式：{}",
            self.stimulus_config.kind.label_zh(),
            self.stimulus_config.amplitude_dbfs,
            self.alignment_plan.pdc_mode.label_zh()
        ));
        lines.push(format!(
            "上报 PDC：{} 采样 | 外部残余延迟：{:.3} 采样 | 梳状滤波风险：{}",
            self.alignment_plan.pdc_report_samples,
            self.alignment_plan.residual_external_latency_samples,
            self.alignment_plan.comb_filter_risk_level.label_zh()
        ));
        lines.push(format!(
            "综合健康等级：{}",
            self.overall_health_grade().label_zh()
        ));
        for spec in &self.alignment_plan.channel_specs {
            lines.push(format!(
                "通道 {}：实测 {:.3} 采样，干声整数延迟 {} 采样，全通分数修调 {:.3} 采样，反相补偿：{}",
                spec.channel_index,
                spec.measured_roundtrip_samples,
                spec.integer_dry_delay_samples,
                spec.fractional_allpass_delay_samples,
                if spec.invert_return_polarity {
                    "开启"
                } else {
                    "关闭"
                }
            ));
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriftSeverity {
    Stable,
    MinorDrift,
    MajorShift,
    PolarityChanged,
}

impl DriftSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stable => "稳定无漂移",
            Self::MinorDrift => "轻微时钟漂移",
            Self::MajorShift => "显著延迟跳变（需重新标定）",
            Self::PolarityChanged => "极性发生翻转（请排查硬件接线）",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyDriftAuditReport {
    pub insert_id: String,
    pub max_abs_delta_samples: f64,
    pub polarity_changed: bool,
    pub severity: DriftSeverity,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionCompatibilityAudit {
    pub compatible_insert_ids: BTreeSet<String>,
    pub invalidated_insert_ids: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default)]
pub struct HardwareInsertCalibrationRegistry {
    profiles: BTreeMap<String, HardwareInsertCalibrationProfile>,
    locked_ids: BTreeSet<String>,
}

impl HardwareInsertCalibrationRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
            locked_ids: BTreeSet::new(),
        }
    }

    pub fn upsert_profile(
        &mut self,
        profile: HardwareInsertCalibrationProfile,
    ) -> Result<(), HardwareInsertCalError> {
        profile.route.validate()?;
        let id = profile.route.insert_id.clone();
        if self.locked_ids.contains(&id) {
            return Err(HardwareInsertCalError::ProfileLocked { insert_id: id });
        }
        if profile.locked {
            self.locked_ids.insert(id.clone());
        }
        self.profiles.insert(id, profile);
        Ok(())
    }

    pub fn get_profile(&self, insert_id: &str) -> Option<&HardwareInsertCalibrationProfile> {
        self.profiles.get(insert_id)
    }

    pub fn set_locked(
        &mut self,
        insert_id: &str,
        locked: bool,
    ) -> Result<(), HardwareInsertCalError> {
        match self.profiles.get_mut(insert_id) {
            Some(profile) => {
                profile.locked = locked;
                if locked {
                    self.locked_ids.insert(insert_id.to_string());
                } else {
                    self.locked_ids.remove(insert_id);
                }
                Ok(())
            }
            None => Err(HardwareInsertCalError::ProfileNotFound {
                insert_id: insert_id.to_string(),
            }),
        }
    }

    pub fn audit_session_compatibility(
        &self,
        active_sample_rate_hz: u32,
        active_buffer_size_frames: u32,
    ) -> SessionCompatibilityAudit {
        let mut compatible_insert_ids = BTreeSet::new();
        let mut invalidated_insert_ids = BTreeMap::new();
        for (id, profile) in &self.profiles {
            if profile.route.sample_rate_hz != active_sample_rate_hz {
                invalidated_insert_ids.insert(
                    id.clone(),
                    format!(
                        "工程采样率由 {} Hz 变更为 {} Hz，原有往返标定已失效",
                        profile.route.sample_rate_hz, active_sample_rate_hz
                    ),
                );
            } else if profile.route.buffer_size_frames != active_buffer_size_frames {
                invalidated_insert_ids.insert(
                    id.clone(),
                    format!(
                        "音频缓冲帧数由 {} 变更为 {}，驱动基础延迟已改变需重新标定",
                        profile.route.buffer_size_frames, active_buffer_size_frames
                    ),
                );
            } else {
                compatible_insert_ids.insert(id.clone());
            }
        }
        SessionCompatibilityAudit {
            compatible_insert_ids,
            invalidated_insert_ids,
        }
    }

    pub fn audit_latency_drift(
        &self,
        insert_id: &str,
        fresh_summaries: &[ChannelCalibrationSummary],
    ) -> Result<LatencyDriftAuditReport, HardwareInsertCalError> {
        let baseline = match self.profiles.get(insert_id) {
            Some(p) => p,
            None => {
                return Err(HardwareInsertCalError::ProfileNotFound {
                    insert_id: insert_id.to_string(),
                });
            }
        };
        if baseline.channel_summaries.len() != fresh_summaries.len() {
            return Err(HardwareInsertCalError::TopologyPortCountMismatch {
                topology: baseline.route.topology,
                send_count: baseline.channel_summaries.len(),
                return_count: fresh_summaries.len(),
            });
        }

        let mut max_delta = 0.0_f64;
        let mut polarity_changed = false;
        for (old_ch, new_ch) in baseline
            .channel_summaries
            .iter()
            .zip(fresh_summaries.iter())
        {
            let delta = (new_ch.trimmed_mean_roundtrip_samples
                - old_ch.trimmed_mean_roundtrip_samples)
                .abs();
            if delta > max_delta {
                max_delta = delta;
            }
            if old_ch.polarity != new_ch.polarity {
                polarity_changed = true;
            }
        }

        let severity = if polarity_changed {
            DriftSeverity::PolarityChanged
        } else if max_delta > 2.0 {
            DriftSeverity::MajorShift
        } else if max_delta > 0.25 {
            DriftSeverity::MinorDrift
        } else {
            DriftSeverity::Stable
        };

        let summary_zh = format!(
            "槽位“{}”漂移审计：最大延迟变化 {:.3} 采样，判定等级“{}”",
            insert_id,
            max_delta,
            severity.label_zh()
        );

        Ok(LatencyDriftAuditReport {
            insert_id: insert_id.to_string(),
            max_abs_delta_samples: max_delta,
            polarity_changed,
            severity,
            summary_zh,
        })
    }

    pub fn profile_count(&self) -> usize {
        self.profiles.len()
    }
}

fn validate_finite_slice(
    channel_index: usize,
    samples: &[f64],
) -> Result<(), HardwareInsertCalError> {
    for (idx, &v) in samples.iter().enumerate() {
        if !v.is_finite() {
            return Err(HardwareInsertCalError::NonFiniteSignalDetected {
                channel_index,
                sample_index: idx,
            });
        }
    }
    Ok(())
}

fn compute_rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|s| s * s).sum();
    (sum_sq / samples.len() as f64).sqrt()
}

fn compute_median_sorted(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        0.5 * (sorted[n / 2 - 1] + sorted[n / 2])
    }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.max(1e-12).log10()
}

#[cfg(test)]
mod tests;
