use std::error::Error;
use std::f64::consts::FRAC_1_SQRT_2;
use std::fmt;

pub const DEFAULT_ANTI_PHASE_WARNING_THRESHOLD: f64 = -0.2;
pub const DEFAULT_ANTI_PHASE_CRITICAL_THRESHOLD: f64 = -0.6;
pub const DEFAULT_SILENCE_ENERGY_THRESHOLD: f64 = 1.0e-12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const VARIANCE_EPSILON: f64 = 1.0e-24;
const ENERGY_EPSILON: f64 = 1.0e-24;
const MIN_DB_FLOOR: f64 = -120.0;
const MAX_DB_CEIL: f64 = 120.0;

#[derive(Debug, Clone, PartialEq)]
pub enum StereoFieldError {
    EmptyInput,
    ChannelLengthMismatch {
        left_len: usize,
        right_len: usize,
    },
    OddInterleavedLength {
        len: usize,
    },
    NonFiniteSample {
        channel: &'static str,
        index: usize,
        value: f64,
    },
    InvalidWarningThreshold {
        value: f64,
    },
    InvalidCriticalThreshold {
        value: f64,
    },
    ThresholdOrderInvalid {
        warning: f64,
        critical: f64,
    },
    InvalidSilenceThreshold {
        value: f64,
    },
    DeterminismMismatch {
        first_checksum: u64,
        second_checksum: u64,
    },
}

impl fmt::Display for StereoFieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "声场分析输入样本为空，无法计算立体声统计指标"),
            Self::ChannelLengthMismatch {
                left_len,
                right_len,
            } => write!(
                f,
                "左右声道样本长度不一致：左声道 {}，右声道 {}",
                left_len, right_len
            ),
            Self::OddInterleavedLength { len } => {
                write!(f, "交错立体声采样数组长度必须为偶数，当前长度为 {}", len)
            }
            Self::NonFiniteSample {
                channel,
                index,
                value,
            } => write!(
                f,
                "检测到非有限采样值：声道 {}，索引 {}，数值 {}",
                channel, index, value
            ),
            Self::InvalidWarningThreshold { value } => write!(
                f,
                "反相预警阈值非法：{}，必须为 [-1.0, 1.0] 内的有限数值",
                value
            ),
            Self::InvalidCriticalThreshold { value } => write!(
                f,
                "严重反相告警阈值非法：{}，必须为 [-1.0, 1.0] 内的有限数值",
                value
            ),
            Self::ThresholdOrderInvalid { warning, critical } => write!(
                f,
                "反相阈值顺序非法：预警阈值 {} 必须大于严重告警阈值 {}",
                warning, critical
            ),
            Self::InvalidSilenceThreshold { value } => {
                write!(f, "静音能量阈值非法：{}，必须为非负有限数值", value)
            }
            Self::DeterminismMismatch {
                first_checksum,
                second_checksum,
            } => write!(
                f,
                "声场统计确定性校验失败：首次校验和 0x{:016x}，二次校验和 0x{:016x}",
                first_checksum, second_checksum
            ),
        }
    }
}

impl Error for StereoFieldError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseAlertLevel {
    Silent,
    Healthy,
    AntiPhaseWarning,
    AntiPhaseCritical,
}

impl PhaseAlertLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Silent => "静音",
            Self::Healthy => "相位健康",
            Self::AntiPhaseWarning => "反相预警",
            Self::AntiPhaseCritical => "严重反相告警",
        }
    }

    pub fn is_anti_phase_alert(self) -> bool {
        matches!(self, Self::AntiPhaseWarning | Self::AntiPhaseCritical)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFieldConfig {
    pub anti_phase_warning_threshold: f64,
    pub anti_phase_critical_threshold: f64,
    pub silence_energy_threshold: f64,
}

impl Default for StereoFieldConfig {
    fn default() -> Self {
        Self {
            anti_phase_warning_threshold: DEFAULT_ANTI_PHASE_WARNING_THRESHOLD,
            anti_phase_critical_threshold: DEFAULT_ANTI_PHASE_CRITICAL_THRESHOLD,
            silence_energy_threshold: DEFAULT_SILENCE_ENERGY_THRESHOLD,
        }
    }
}

impl StereoFieldConfig {
    pub fn validate(&self) -> Result<(), StereoFieldError> {
        if !self.anti_phase_warning_threshold.is_finite()
            || !(-1.0..=1.0).contains(&self.anti_phase_warning_threshold)
        {
            return Err(StereoFieldError::InvalidWarningThreshold {
                value: self.anti_phase_warning_threshold,
            });
        }
        if !self.anti_phase_critical_threshold.is_finite()
            || !(-1.0..=1.0).contains(&self.anti_phase_critical_threshold)
        {
            return Err(StereoFieldError::InvalidCriticalThreshold {
                value: self.anti_phase_critical_threshold,
            });
        }
        if self.anti_phase_warning_threshold <= self.anti_phase_critical_threshold {
            return Err(StereoFieldError::ThresholdOrderInvalid {
                warning: self.anti_phase_warning_threshold,
                critical: self.anti_phase_critical_threshold,
            });
        }
        if !self.silence_energy_threshold.is_finite() || self.silence_energy_threshold < 0.0 {
            return Err(StereoFieldError::InvalidSilenceThreshold {
                value: self.silence_energy_threshold,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoVectorStats {
    pub left_energy: f64,
    pub right_energy: f64,
    pub left_rms: f64,
    pub right_rms: f64,
    pub left_peak: f64,
    pub right_peak: f64,
    pub dc_offset_left: f64,
    pub dc_offset_right: f64,
    pub pan_balance: f64,
    pub vector_magnitude_mean: f64,
    pub vector_magnitude_max: f64,
    pub spread_angle_rad: f64,
    pub quadrant_counts: [u64; 4],
    pub quadrant_ratios: [f64; 4],
    pub anti_phase_sample_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidSideEnergyMetrics {
    pub mid_energy: f64,
    pub side_energy: f64,
    pub total_energy: f64,
    pub mid_rms: f64,
    pub side_rms: f64,
    pub mid_energy_ratio: f64,
    pub side_energy_ratio: f64,
    pub mid_side_ratio: Option<f64>,
    pub mid_side_ratio_db: Option<f64>,
    pub mid_side_balance: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFieldMetrics {
    pub sample_count: usize,
    pub pearson_correlation: f64,
    pub uncentered_correlation: f64,
    pub stereo_width_index: f64,
    pub mid_side: MidSideEnergyMetrics,
    pub vector_stats: StereoVectorStats,
    pub alert_level: PhaseAlertLevel,
    pub is_silent: bool,
    pub deterministic_checksum: u64,
}

impl StereoFieldMetrics {
    pub fn recompute_checksum(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        hash_u64(&mut h, self.sample_count as u64);
        hash_f64(&mut h, self.pearson_correlation);
        hash_f64(&mut h, self.uncentered_correlation);
        hash_f64(&mut h, self.stereo_width_index);
        hash_f64(&mut h, self.mid_side.mid_energy);
        hash_f64(&mut h, self.mid_side.side_energy);
        hash_f64(&mut h, self.mid_side.total_energy);
        hash_f64(&mut h, self.mid_side.mid_rms);
        hash_f64(&mut h, self.mid_side.side_rms);
        hash_f64(&mut h, self.mid_side.mid_energy_ratio);
        hash_f64(&mut h, self.mid_side.side_energy_ratio);
        hash_opt_f64(&mut h, self.mid_side.mid_side_ratio);
        hash_opt_f64(&mut h, self.mid_side.mid_side_ratio_db);
        hash_f64(&mut h, self.mid_side.mid_side_balance);
        hash_f64(&mut h, self.vector_stats.left_energy);
        hash_f64(&mut h, self.vector_stats.right_energy);
        hash_f64(&mut h, self.vector_stats.left_rms);
        hash_f64(&mut h, self.vector_stats.right_rms);
        hash_f64(&mut h, self.vector_stats.left_peak);
        hash_f64(&mut h, self.vector_stats.right_peak);
        hash_f64(&mut h, self.vector_stats.dc_offset_left);
        hash_f64(&mut h, self.vector_stats.dc_offset_right);
        hash_f64(&mut h, self.vector_stats.pan_balance);
        hash_f64(&mut h, self.vector_stats.vector_magnitude_mean);
        hash_f64(&mut h, self.vector_stats.vector_magnitude_max);
        hash_f64(&mut h, self.vector_stats.spread_angle_rad);
        for count in self.vector_stats.quadrant_counts {
            hash_u64(&mut h, count);
        }
        for ratio in self.vector_stats.quadrant_ratios {
            hash_f64(&mut h, ratio);
        }
        hash_f64(&mut h, self.vector_stats.anti_phase_sample_ratio);
        let alert_code = match self.alert_level {
            PhaseAlertLevel::Silent => 0_u8,
            PhaseAlertLevel::Healthy => 1_u8,
            PhaseAlertLevel::AntiPhaseWarning => 2_u8,
            PhaseAlertLevel::AntiPhaseCritical => 3_u8,
        };
        hash_byte(&mut h, alert_code);
        hash_byte(&mut h, u8::from(self.is_silent));
        h
    }

    pub fn summary_zh(&self) -> String {
        format!(
            "状态：{}，相位相关：{:.4}，立体声宽度：{:.4}，Mid/Side 能量占比：{:.2}%/{:.2}%",
            self.alert_level.label_zh(),
            self.pearson_correlation,
            self.stereo_width_index,
            self.mid_side.mid_energy_ratio * 100.0,
            self.mid_side.side_energy_ratio * 100.0
        )
    }
}

pub fn analyze_stereo_f32(
    left: &[f32],
    right: &[f32],
    config: &StereoFieldConfig,
) -> Result<StereoFieldMetrics, StereoFieldError> {
    config.validate()?;
    validate_lengths(left.len(), right.len())?;

    let mut left_f64 = Vec::with_capacity(left.len());
    let mut right_f64 = Vec::with_capacity(right.len());

    for (index, &sample) in left.iter().enumerate() {
        let value = f64::from(sample);
        if !value.is_finite() {
            return Err(StereoFieldError::NonFiniteSample {
                channel: "左声道",
                index,
                value,
            });
        }
        left_f64.push(value);
    }

    for (index, &sample) in right.iter().enumerate() {
        let value = f64::from(sample);
        if !value.is_finite() {
            return Err(StereoFieldError::NonFiniteSample {
                channel: "右声道",
                index,
                value,
            });
        }
        right_f64.push(value);
    }

    compute_metrics_unchecked(&left_f64, &right_f64, config)
}

pub fn analyze_stereo_interleaved_f32(
    interleaved: &[f32],
    config: &StereoFieldConfig,
) -> Result<StereoFieldMetrics, StereoFieldError> {
    config.validate()?;
    if interleaved.is_empty() {
        return Err(StereoFieldError::EmptyInput);
    }
    if interleaved.len() % 2 != 0 {
        return Err(StereoFieldError::OddInterleavedLength {
            len: interleaved.len(),
        });
    }

    let frame_count = interleaved.len() / 2;
    let mut left = Vec::with_capacity(frame_count);
    let mut right = Vec::with_capacity(frame_count);

    for (frame_idx, pair) in interleaved.chunks_exact(2).enumerate() {
        let l = f64::from(pair[0]);
        if !l.is_finite() {
            return Err(StereoFieldError::NonFiniteSample {
                channel: "左声道",
                index: frame_idx,
                value: l,
            });
        }
        let r = f64::from(pair[1]);
        if !r.is_finite() {
            return Err(StereoFieldError::NonFiniteSample {
                channel: "右声道",
                index: frame_idx,
                value: r,
            });
        }
        left.push(l);
        right.push(r);
    }

    compute_metrics_unchecked(&left, &right, config)
}

pub fn analyze_stereo_f64(
    left: &[f64],
    right: &[f64],
    config: &StereoFieldConfig,
) -> Result<StereoFieldMetrics, StereoFieldError> {
    config.validate()?;
    validate_lengths(left.len(), right.len())?;

    for (index, &value) in left.iter().enumerate() {
        if !value.is_finite() {
            return Err(StereoFieldError::NonFiniteSample {
                channel: "左声道",
                index,
                value,
            });
        }
    }

    for (index, &value) in right.iter().enumerate() {
        if !value.is_finite() {
            return Err(StereoFieldError::NonFiniteSample {
                channel: "右声道",
                index,
                value,
            });
        }
    }

    compute_metrics_unchecked(left, right, config)
}

pub fn verify_stereo_determinism_f64(
    left: &[f64],
    right: &[f64],
    config: &StereoFieldConfig,
) -> Result<StereoFieldMetrics, StereoFieldError> {
    let first = analyze_stereo_f64(left, right, config)?;
    let second = analyze_stereo_f64(left, right, config)?;
    if first.deterministic_checksum != second.deterministic_checksum || first != second {
        return Err(StereoFieldError::DeterminismMismatch {
            first_checksum: first.deterministic_checksum,
            second_checksum: second.deterministic_checksum,
        });
    }
    Ok(first)
}

pub fn classify_phase_alert(
    correlation: f64,
    total_energy: f64,
    config: &StereoFieldConfig,
) -> PhaseAlertLevel {
    if total_energy <= config.silence_energy_threshold {
        return PhaseAlertLevel::Silent;
    }
    if correlation <= config.anti_phase_critical_threshold {
        PhaseAlertLevel::AntiPhaseCritical
    } else if correlation <= config.anti_phase_warning_threshold {
        PhaseAlertLevel::AntiPhaseWarning
    } else {
        PhaseAlertLevel::Healthy
    }
}

fn validate_lengths(left_len: usize, right_len: usize) -> Result<(), StereoFieldError> {
    if left_len == 0 && right_len == 0 {
        return Err(StereoFieldError::EmptyInput);
    }
    if left_len != right_len {
        return Err(StereoFieldError::ChannelLengthMismatch {
            left_len,
            right_len,
        });
    }
    Ok(())
}

fn compute_metrics_unchecked(
    left: &[f64],
    right: &[f64],
    config: &StereoFieldConfig,
) -> Result<StereoFieldMetrics, StereoFieldError> {
    let sample_count = left.len();
    if sample_count == 0 {
        return Err(StereoFieldError::EmptyInput);
    }
    let inv_n = 1.0 / (sample_count as f64);

    let mut sum_l = 0.0_f64;
    let mut sum_r = 0.0_f64;
    let mut sum_ll = 0.0_f64;
    let mut sum_rr = 0.0_f64;
    let mut sum_lr = 0.0_f64;
    let mut sum_mm = 0.0_f64;
    let mut sum_ss = 0.0_f64;
    let mut peak_l = 0.0_f64;
    let mut peak_r = 0.0_f64;
    let mut sum_mag = 0.0_f64;
    let mut max_mag = 0.0_f64;
    let mut quadrant_counts = [0_u64; 4];
    let mut anti_phase_samples = 0_u64;

    for (&l, &r) in left.iter().zip(right.iter()) {
        sum_l += l;
        sum_r += r;
        sum_ll += l * l;
        sum_rr += r * r;
        sum_lr += l * r;

        let mid = (l + r) * FRAC_1_SQRT_2;
        let side = (l - r) * FRAC_1_SQRT_2;
        sum_mm += mid * mid;
        sum_ss += side * side;

        let abs_l = l.abs();
        let abs_r = r.abs();
        if abs_l > peak_l {
            peak_l = abs_l;
        }
        if abs_r > peak_r {
            peak_r = abs_r;
        }

        let mag = (l * l + r * r).sqrt();
        sum_mag += mag;
        if mag > max_mag {
            max_mag = mag;
        }

        let quad_idx = match (l >= 0.0, r >= 0.0) {
            (true, true) => 0,
            (false, true) => 1,
            (false, false) => 2,
            (true, false) => 3,
        };
        quadrant_counts[quad_idx] += 1;

        if l * r < 0.0 {
            anti_phase_samples += 1;
        }
    }

    let mean_l = normalize_zero(sum_l * inv_n);
    let mean_r = normalize_zero(sum_r * inv_n);

    let mut cov_lr = 0.0_f64;
    let mut var_l = 0.0_f64;
    let mut var_r = 0.0_f64;
    for (&l, &r) in left.iter().zip(right.iter()) {
        let dl = l - mean_l;
        let dr = r - mean_r;
        cov_lr += dl * dr;
        var_l += dl * dl;
        var_r += dr * dr;
    }

    let pearson_denom = (var_l * var_r).sqrt();
    let pearson_correlation = if pearson_denom > VARIANCE_EPSILON {
        normalize_zero((cov_lr / pearson_denom).clamp(-1.0, 1.0))
    } else {
        0.0
    };

    let uncentered_denom = (sum_ll * sum_rr).sqrt();
    let uncentered_correlation = if uncentered_denom > ENERGY_EPSILON {
        normalize_zero((sum_lr / uncentered_denom).clamp(-1.0, 1.0))
    } else {
        0.0
    };

    let left_energy = normalize_zero(sum_ll * inv_n);
    let right_energy = normalize_zero(sum_rr * inv_n);
    let left_rms = normalize_zero(left_energy.sqrt());
    let right_rms = normalize_zero(right_energy.sqrt());

    let mid_energy = normalize_zero(sum_mm * inv_n);
    let side_energy = normalize_zero(sum_ss * inv_n);
    let total_energy = normalize_zero(mid_energy + side_energy);
    let mid_rms = normalize_zero(mid_energy.sqrt());
    let side_rms = normalize_zero(side_energy.sqrt());

    let (mid_energy_ratio, side_energy_ratio) = if total_energy > ENERGY_EPSILON {
        (
            normalize_zero((mid_energy / total_energy).clamp(0.0, 1.0)),
            normalize_zero((side_energy / total_energy).clamp(0.0, 1.0)),
        )
    } else {
        (0.0, 0.0)
    };

    let mid_side_ratio = if side_energy > ENERGY_EPSILON {
        Some(normalize_zero(mid_energy / side_energy))
    } else {
        None
    };

    let mid_side_ratio_db = match mid_side_ratio {
        Some(ratio) if ratio > ENERGY_EPSILON => Some(normalize_zero(
            (10.0 * ratio.log10()).clamp(MIN_DB_FLOOR, MAX_DB_CEIL),
        )),
        _ => None,
    };

    let rms_sum = mid_rms + side_rms;
    let stereo_width_index = if rms_sum > ENERGY_EPSILON {
        normalize_zero((side_rms / rms_sum).clamp(0.0, 1.0))
    } else {
        0.0
    };

    let mid_side_balance = if rms_sum > ENERGY_EPSILON {
        normalize_zero(((side_rms - mid_rms) / rms_sum).clamp(-1.0, 1.0))
    } else {
        0.0
    };

    let lr_energy_sum = left_energy + right_energy;
    let pan_balance = if lr_energy_sum > ENERGY_EPSILON {
        normalize_zero(((right_energy - left_energy) / lr_energy_sum).clamp(-1.0, 1.0))
    } else {
        0.0
    };

    let spread_angle_rad = if rms_sum > ENERGY_EPSILON {
        normalize_zero(side_rms.atan2(mid_rms))
    } else {
        0.0
    };

    let quadrant_ratios = [
        normalize_zero(quadrant_counts[0] as f64 * inv_n),
        normalize_zero(quadrant_counts[1] as f64 * inv_n),
        normalize_zero(quadrant_counts[2] as f64 * inv_n),
        normalize_zero(quadrant_counts[3] as f64 * inv_n),
    ];

    let anti_phase_sample_ratio = normalize_zero(anti_phase_samples as f64 * inv_n);
    let alert_level = classify_phase_alert(pearson_correlation, total_energy, config);
    let is_silent = alert_level == PhaseAlertLevel::Silent;

    let mut metrics = StereoFieldMetrics {
        sample_count,
        pearson_correlation,
        uncentered_correlation,
        stereo_width_index,
        mid_side: MidSideEnergyMetrics {
            mid_energy,
            side_energy,
            total_energy,
            mid_rms,
            side_rms,
            mid_energy_ratio,
            side_energy_ratio,
            mid_side_ratio,
            mid_side_ratio_db,
            mid_side_balance,
        },
        vector_stats: StereoVectorStats {
            left_energy,
            right_energy,
            left_rms,
            right_rms,
            left_peak: normalize_zero(peak_l),
            right_peak: normalize_zero(peak_r),
            dc_offset_left: mean_l,
            dc_offset_right: mean_r,
            pan_balance,
            vector_magnitude_mean: normalize_zero(sum_mag * inv_n),
            vector_magnitude_max: normalize_zero(max_mag),
            spread_angle_rad,
            quadrant_counts,
            quadrant_ratios,
            anti_phase_sample_ratio,
        },
        alert_level,
        is_silent,
        deterministic_checksum: 0,
    };

    metrics.deterministic_checksum = metrics.recompute_checksum();
    Ok(metrics)
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn hash_byte(state: &mut u64, byte: u8) {
    *state ^= u64::from(byte);
    *state = state.wrapping_mul(FNV1A_PRIME);
}

fn hash_u64(state: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        hash_byte(state, byte);
    }
}

fn hash_f64(state: &mut u64, value: f64) {
    let canonical = if value == 0.0 { 0.0 } else { value };
    hash_u64(state, canonical.to_bits());
}

fn hash_opt_f64(state: &mut u64, value: Option<f64>) {
    match value {
        Some(v) => {
            hash_byte(state, 1);
            hash_f64(state, v);
        }
        None => {
            hash_byte(state, 0);
        }
    }
}

#[cfg(test)]
mod tests;
