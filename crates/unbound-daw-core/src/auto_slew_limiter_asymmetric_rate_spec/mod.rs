use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlewCurveShape {
    Linear,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLinkMode {
    Independent,
    FollowLeader { leader_index: usize },
    LinkedMaxRatio,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicalParamRange {
    min_value: f64,
    max_value: f64,
}

impl PhysicalParamRange {
    pub fn new(min_value: f64, max_value: f64) -> Result<Self, SlewLimiterError> {
        if !min_value.is_finite() || !max_value.is_finite() {
            return Err(SlewLimiterError::NonFiniteValue {
                field: "物理参数范围边界",
            });
        }
        if max_value <= min_value {
            return Err(SlewLimiterError::InvalidRange {
                min_value,
                max_value,
            });
        }
        Ok(Self {
            min_value,
            max_value,
        })
    }

    pub fn min_value(&self) -> f64 {
        self.min_value
    }

    pub fn max_value(&self) -> f64 {
        self.max_value
    }

    pub fn span(&self) -> f64 {
        self.max_value - self.min_value
    }

    pub fn normalize(&self, physical: f64) -> Result<f64, SlewLimiterError> {
        if !physical.is_finite() {
            return Err(SlewLimiterError::NonFiniteValue {
                field: "物理参数值",
            });
        }
        let clamped = physical.clamp(self.min_value, self.max_value);
        Ok((clamped - self.min_value) / self.span())
    }

    pub fn denormalize(&self, normalized: f64) -> Result<f64, SlewLimiterError> {
        if !normalized.is_finite() {
            return Err(SlewLimiterError::NonFiniteValue {
                field: "归一化参数值",
            });
        }
        let clamped = normalized.clamp(0.0, 1.0);
        Ok(self.min_value + clamped * self.span())
    }

    pub fn physical_rate_to_normalized(
        &self,
        physical_rate_per_sec: f64,
    ) -> Result<f64, SlewLimiterError> {
        if !physical_rate_per_sec.is_finite() || physical_rate_per_sec < 0.0 {
            return Err(SlewLimiterError::InvalidRate {
                field: "物理变化速率",
                value: physical_rate_per_sec,
            });
        }
        Ok(physical_rate_per_sec / self.span())
    }

    pub fn normalized_rate_to_physical(
        &self,
        normalized_rate_per_sec: f64,
    ) -> Result<f64, SlewLimiterError> {
        if !normalized_rate_per_sec.is_finite() || normalized_rate_per_sec < 0.0 {
            return Err(SlewLimiterError::InvalidRate {
                field: "归一化变化速率",
                value: normalized_rate_per_sec,
            });
        }
        Ok(normalized_rate_per_sec * self.span())
    }
}

pub fn time_ms_to_normalized_rate(
    traversal_time_ms: f64,
    delta_norm: f64,
) -> Result<f64, SlewLimiterError> {
    if !traversal_time_ms.is_finite() || traversal_time_ms <= 0.0 {
        return Err(SlewLimiterError::InvalidTimeMs {
            value: traversal_time_ms,
        });
    }
    if !delta_norm.is_finite() || delta_norm <= 0.0 || delta_norm > 1.0 {
        return Err(SlewLimiterError::InvalidDeltaNorm { value: delta_norm });
    }
    let seconds = traversal_time_ms / 1000.0;
    Ok(delta_norm / seconds)
}

pub fn normalized_rate_to_time_ms(
    normalized_rate_per_sec: f64,
    delta_norm: f64,
) -> Result<f64, SlewLimiterError> {
    if !normalized_rate_per_sec.is_finite() || normalized_rate_per_sec <= 0.0 {
        return Err(SlewLimiterError::InvalidRate {
            field: "归一化变化速率",
            value: normalized_rate_per_sec,
        });
    }
    if !delta_norm.is_finite() || delta_norm <= 0.0 || delta_norm > 1.0 {
        return Err(SlewLimiterError::InvalidDeltaNorm { value: delta_norm });
    }
    Ok((delta_norm / normalized_rate_per_sec) * 1000.0)
}

pub fn exponential_alpha_for_rate(
    rate_per_sec: f64,
    sample_rate_hz: f64,
) -> Result<f64, SlewLimiterError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(SlewLimiterError::InvalidSampleRate {
            value: sample_rate_hz,
        });
    }
    if !rate_per_sec.is_finite() || rate_per_sec < 0.0 {
        return Err(SlewLimiterError::InvalidRate {
            field: "指数斜率速率",
            value: rate_per_sec,
        });
    }
    if rate_per_sec == 0.0 {
        return Ok(0.0);
    }
    let dt = 1.0 / sample_rate_hz;
    let alpha = 1.0 - (-rate_per_sec * dt).exp();
    Ok(alpha.clamp(0.0, 1.0))
}

#[derive(Debug, Clone, PartialEq)]
pub enum SlewLimiterError {
    InvalidSampleRate { value: f64 },
    InvalidChannelCount { count: usize },
    InvalidChannelIndex { index: usize, count: usize },
    InvalidLeaderIndex { leader_index: usize, count: usize },
    InvalidRange { min_value: f64, max_value: f64 },
    InvalidRate { field: &'static str, value: f64 },
    InvalidTimeMs { value: f64 },
    InvalidDeltaNorm { value: f64 },
    InvalidDeclickLimit { value: f64 },
    InvalidJumpThreshold { value: f64 },
    InvalidEpsilon { value: f64 },
    NonFiniteValue { field: &'static str },
    BlockChannelMismatch { expected: usize, actual: usize },
    BlockLengthMismatch { expected: usize, actual: usize },
    EmptyBlock,
}

impl fmt::Display for SlewLimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率必须为有限正数，当前值为 {value}")
            }
            Self::InvalidChannelCount { count } => {
                write!(f, "通道数量必须大于 0，当前值为 {count}")
            }
            Self::InvalidChannelIndex { index, count } => {
                write!(f, "通道索引越界：索引 {index} 超出总通道数 {count}")
            }
            Self::InvalidLeaderIndex {
                leader_index,
                count,
            } => {
                write!(
                    f,
                    "跟随模式主通道索引越界：索引 {leader_index} 超出总通道数 {count}"
                )
            }
            Self::InvalidRange {
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "物理参数范围无效：最小值 {min_value} 必须小于最大值 {max_value}"
                )
            }
            Self::InvalidRate { field, value } => {
                write!(f, "{field}必须为有限非负数，当前值为 {value}")
            }
            Self::InvalidTimeMs { value } => {
                write!(f, "过渡时间（毫秒）必须为有限正数，当前值为 {value}")
            }
            Self::InvalidDeltaNorm { value } => {
                write!(f, "归一化跨度必须位于 (0, 1] 区间内，当前值为 {value}")
            }
            Self::InvalidDeclickLimit { value } => {
                write!(f, "去爆音单采样最大步进必须为有限正数，当前值为 {value}")
            }
            Self::InvalidJumpThreshold { value } => {
                write!(f, "跃变检测阈值必须为有限非负数，当前值为 {value}")
            }
            Self::InvalidEpsilon { value } => {
                write!(f, "收敛容差必须位于 (0, 0.1] 区间内，当前值为 {value}")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "{field}包含非有限数值（NaN 或 Inf）")
            }
            Self::BlockChannelMismatch { expected, actual } => {
                write!(f, "采样块通道数不匹配：期望 {expected}，实际 {actual}")
            }
            Self::BlockLengthMismatch { expected, actual } => {
                write!(f, "采样块各通道长度不一致：期望 {expected}，实际 {actual}")
            }
            Self::EmptyBlock => write!(f, "采样块不能为空"),
        }
    }
}

impl Error for SlewLimiterError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeclickGuardConfig {
    pub jump_threshold_norm: f64,
    pub max_step_delta_norm: f64,
    pub enabled: bool,
}

impl DeclickGuardConfig {
    pub fn validate(&self) -> Result<(), SlewLimiterError> {
        if !self.jump_threshold_norm.is_finite() || self.jump_threshold_norm < 0.0 {
            return Err(SlewLimiterError::InvalidJumpThreshold {
                value: self.jump_threshold_norm,
            });
        }
        if !self.max_step_delta_norm.is_finite() || self.max_step_delta_norm <= 0.0 {
            return Err(SlewLimiterError::InvalidDeclickLimit {
                value: self.max_step_delta_norm,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsymmetricSlewConfig {
    pub sample_rate_hz: f64,
    pub rise_rate_norm_per_sec: f64,
    pub fall_rate_norm_per_sec: f64,
    pub shape: SlewCurveShape,
    pub channel_count: usize,
    pub link_mode: ChannelLinkMode,
    pub declick_guard: DeclickGuardConfig,
    pub convergence_epsilon: f64,
}

impl AsymmetricSlewConfig {
    pub fn validate(&self) -> Result<(), SlewLimiterError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(SlewLimiterError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.rise_rate_norm_per_sec.is_finite() || self.rise_rate_norm_per_sec < 0.0 {
            return Err(SlewLimiterError::InvalidRate {
                field: "上升斜率速率",
                value: self.rise_rate_norm_per_sec,
            });
        }
        if !self.fall_rate_norm_per_sec.is_finite() || self.fall_rate_norm_per_sec < 0.0 {
            return Err(SlewLimiterError::InvalidRate {
                field: "下降斜率速率",
                value: self.fall_rate_norm_per_sec,
            });
        }
        if self.channel_count == 0 {
            return Err(SlewLimiterError::InvalidChannelCount {
                count: self.channel_count,
            });
        }
        if let ChannelLinkMode::FollowLeader { leader_index } = self.link_mode
            && leader_index >= self.channel_count
        {
            return Err(SlewLimiterError::InvalidLeaderIndex {
                leader_index,
                count: self.channel_count,
            });
        }
        self.declick_guard.validate()?;
        if !self.convergence_epsilon.is_finite()
            || self.convergence_epsilon <= 0.0
            || self.convergence_epsilon > 0.1
        {
            return Err(SlewLimiterError::InvalidEpsilon {
                value: self.convergence_epsilon,
            });
        }
        Ok(())
    }

    pub fn rise_step_linear(&self) -> f64 {
        self.rise_rate_norm_per_sec / self.sample_rate_hz
    }

    pub fn fall_step_linear(&self) -> f64 {
        self.fall_rate_norm_per_sec / self.sample_rate_hz
    }

    pub fn rise_alpha_exponential(&self) -> Result<f64, SlewLimiterError> {
        exponential_alpha_for_rate(self.rise_rate_norm_per_sec, self.sample_rate_hz)
    }

    pub fn fall_alpha_exponential(&self) -> Result<f64, SlewLimiterError> {
        exponential_alpha_for_rate(self.fall_rate_norm_per_sec, self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StabilityReport {
    pub is_stable: bool,
    pub overshoot_free: bool,
    pub rise_step_or_alpha: f64,
    pub fall_step_or_alpha: f64,
    pub declick_active: bool,
    pub max_effective_rise_step: f64,
    pub max_effective_fall_step: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelBlockStats {
    pub start_value: f64,
    pub end_value: f64,
    pub max_rise_step: f64,
    pub max_fall_step: f64,
    pub max_jump_detected: f64,
    pub clamped_samples: usize,
    pub declick_triggers: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockProcessOutput {
    pub trajectories: Vec<Vec<f64>>,
    pub channel_stats: Vec<ChannelBlockStats>,
}

#[derive(Debug, Clone)]
pub struct AsymmetricSlewLimiter {
    config: AsymmetricSlewConfig,
    current_values: Vec<f64>,
    rise_alpha: f64,
    fall_alpha: f64,
}

impl AsymmetricSlewLimiter {
    pub fn new(config: AsymmetricSlewConfig, initial_value: f64) -> Result<Self, SlewLimiterError> {
        config.validate()?;
        if !initial_value.is_finite() {
            return Err(SlewLimiterError::NonFiniteValue { field: "初始值" });
        }
        let clamped_init = initial_value.clamp(0.0, 1.0);
        let rise_alpha = config.rise_alpha_exponential()?;
        let fall_alpha = config.fall_alpha_exponential()?;
        let channel_count = config.channel_count;
        Ok(Self {
            config,
            current_values: vec![clamped_init; channel_count],
            rise_alpha,
            fall_alpha,
        })
    }

    pub fn config(&self) -> &AsymmetricSlewConfig {
        &self.config
    }

    pub fn current_value(&self, channel: usize) -> Result<f64, SlewLimiterError> {
        self.current_values
            .get(channel)
            .copied()
            .ok_or(SlewLimiterError::InvalidChannelIndex {
                index: channel,
                count: self.config.channel_count,
            })
    }

    pub fn reset_all(&mut self, value: f64) -> Result<(), SlewLimiterError> {
        if !value.is_finite() {
            return Err(SlewLimiterError::NonFiniteValue { field: "重置值" });
        }
        let clamped = value.clamp(0.0, 1.0);
        for slot in &mut self.current_values {
            *slot = clamped;
        }
        Ok(())
    }

    pub fn reset_channel(&mut self, channel: usize, value: f64) -> Result<(), SlewLimiterError> {
        if !value.is_finite() {
            return Err(SlewLimiterError::NonFiniteValue { field: "重置值" });
        }
        let slot =
            self.current_values
                .get_mut(channel)
                .ok_or(SlewLimiterError::InvalidChannelIndex {
                    index: channel,
                    count: self.config.channel_count,
                })?;
        *slot = value.clamp(0.0, 1.0);
        Ok(())
    }

    pub fn set_shape(&mut self, shape: SlewCurveShape) {
        self.config.shape = shape;
    }

    pub fn set_link_mode(&mut self, link_mode: ChannelLinkMode) -> Result<(), SlewLimiterError> {
        if let ChannelLinkMode::FollowLeader { leader_index } = link_mode
            && leader_index >= self.config.channel_count
        {
            return Err(SlewLimiterError::InvalidLeaderIndex {
                leader_index,
                count: self.config.channel_count,
            });
        }
        self.config.link_mode = link_mode;
        Ok(())
    }

    pub fn update_rates(
        &mut self,
        rise_rate_norm_per_sec: f64,
        fall_rate_norm_per_sec: f64,
    ) -> Result<(), SlewLimiterError> {
        if !rise_rate_norm_per_sec.is_finite() || rise_rate_norm_per_sec < 0.0 {
            return Err(SlewLimiterError::InvalidRate {
                field: "上升斜率速率",
                value: rise_rate_norm_per_sec,
            });
        }
        if !fall_rate_norm_per_sec.is_finite() || fall_rate_norm_per_sec < 0.0 {
            return Err(SlewLimiterError::InvalidRate {
                field: "下降斜率速率",
                value: fall_rate_norm_per_sec,
            });
        }
        self.config.rise_rate_norm_per_sec = rise_rate_norm_per_sec;
        self.config.fall_rate_norm_per_sec = fall_rate_norm_per_sec;
        self.rise_alpha = self.config.rise_alpha_exponential()?;
        self.fall_alpha = self.config.fall_alpha_exponential()?;
        Ok(())
    }

    pub fn validate_stability(&self) -> Result<StabilityReport, SlewLimiterError> {
        self.config.validate()?;
        let (rise_metric, fall_metric) = match self.config.shape {
            SlewCurveShape::Linear => (
                self.config.rise_step_linear(),
                self.config.fall_step_linear(),
            ),
            SlewCurveShape::Exponential => (self.rise_alpha, self.fall_alpha),
        };
        let declick_cap = if self.config.declick_guard.enabled {
            self.config.declick_guard.max_step_delta_norm
        } else {
            1.0
        };
        let max_effective_rise_step = rise_metric.min(declick_cap).clamp(0.0, 1.0);
        let max_effective_fall_step = fall_metric.min(declick_cap).clamp(0.0, 1.0);
        let alpha_bounded = match self.config.shape {
            SlewCurveShape::Linear => rise_metric >= 0.0 && fall_metric >= 0.0,
            SlewCurveShape::Exponential => {
                (0.0..=1.0).contains(&self.rise_alpha) && (0.0..=1.0).contains(&self.fall_alpha)
            }
        };
        let all_states_finite_bounded = self
            .current_values
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v));
        let is_stable = alpha_bounded && all_states_finite_bounded;
        Ok(StabilityReport {
            is_stable,
            overshoot_free: is_stable,
            rise_step_or_alpha: rise_metric,
            fall_step_or_alpha: fall_metric,
            declick_active: self.config.declick_guard.enabled,
            max_effective_rise_step,
            max_effective_fall_step,
        })
    }

    fn compute_candidate_step(&self, current: f64, target: f64) -> (f64, bool, bool, f64) {
        let diff = target - current;
        let abs_diff = diff.abs();
        if abs_diff <= self.config.convergence_epsilon {
            return (diff, false, false, abs_diff);
        }
        let rising = diff > 0.0;
        let raw_step = match self.config.shape {
            SlewCurveShape::Linear => {
                let limit = if rising {
                    self.config.rise_step_linear()
                } else {
                    self.config.fall_step_linear()
                };
                if rising {
                    abs_diff.min(limit)
                } else {
                    -abs_diff.min(limit)
                }
            }
            SlewCurveShape::Exponential => {
                let alpha = if rising {
                    self.rise_alpha
                } else {
                    self.fall_alpha
                };
                diff * alpha
            }
        };

        let mut step = raw_step;
        let mut clamped = step.abs() + self.config.convergence_epsilon < abs_diff;
        let mut declick_triggered = false;

        if self.config.declick_guard.enabled
            && abs_diff >= self.config.declick_guard.jump_threshold_norm
            && step.abs() > self.config.declick_guard.max_step_delta_norm
        {
            let cap = self.config.declick_guard.max_step_delta_norm;
            step = if rising { cap } else { -cap };
            clamped = true;
            declick_triggered = true;
        }

        (step, clamped, declick_triggered, abs_diff)
    }

    pub fn process_frame(&mut self, targets: &[f64]) -> Result<Vec<f64>, SlewLimiterError> {
        if targets.len() != self.config.channel_count {
            return Err(SlewLimiterError::BlockChannelMismatch {
                expected: self.config.channel_count,
                actual: targets.len(),
            });
        }
        let mut sanitized = Vec::with_capacity(targets.len());
        for &target in targets {
            if !target.is_finite() {
                return Err(SlewLimiterError::NonFiniteValue { field: "目标值" });
            }
            sanitized.push(target.clamp(0.0, 1.0));
        }

        let count = self.config.channel_count;
        let mut outputs = vec![0.0; count];

        match self.config.link_mode {
            ChannelLinkMode::Independent => {
                for ch in 0..count {
                    let current = self.current_values[ch];
                    let (step, _, _, _) = self.compute_candidate_step(current, sanitized[ch]);
                    let next = (current + step).clamp(0.0, 1.0);
                    self.current_values[ch] = next;
                    outputs[ch] = next;
                }
            }
            ChannelLinkMode::FollowLeader { leader_index } => {
                let leader_current = self.current_values[leader_index];
                let (leader_step, _, _, _) =
                    self.compute_candidate_step(leader_current, sanitized[leader_index]);
                let leader_next = (leader_current + leader_step).clamp(0.0, 1.0);
                for ch in 0..count {
                    self.current_values[ch] = leader_next;
                    outputs[ch] = leader_next;
                }
            }
            ChannelLinkMode::LinkedMaxRatio => {
                let mut candidates = Vec::with_capacity(count);
                let mut min_ratio = 1.0_f64;
                for ch in 0..count {
                    let current = self.current_values[ch];
                    let diff = sanitized[ch] - current;
                    let (step, _, _, _) = self.compute_candidate_step(current, sanitized[ch]);
                    if diff.abs() > self.config.convergence_epsilon {
                        let ratio = (step.abs() / diff.abs()).clamp(0.0, 1.0);
                        if ratio < min_ratio {
                            min_ratio = ratio;
                        }
                    }
                    candidates.push((current, diff));
                }
                for (ch, (current, diff)) in candidates.into_iter().enumerate() {
                    let next = if diff.abs() <= self.config.convergence_epsilon {
                        sanitized[ch]
                    } else {
                        (current + diff * min_ratio).clamp(0.0, 1.0)
                    };
                    self.current_values[ch] = next;
                    outputs[ch] = next;
                }
            }
        }

        Ok(outputs)
    }

    pub fn process_block(
        &mut self,
        targets_per_channel: &[&[f64]],
    ) -> Result<BlockProcessOutput, SlewLimiterError> {
        let count = self.config.channel_count;
        if targets_per_channel.len() != count {
            return Err(SlewLimiterError::BlockChannelMismatch {
                expected: count,
                actual: targets_per_channel.len(),
            });
        }
        let block_len = targets_per_channel[0].len();
        if block_len == 0 {
            return Err(SlewLimiterError::EmptyBlock);
        }
        for channel_slice in targets_per_channel {
            if channel_slice.len() != block_len {
                return Err(SlewLimiterError::BlockLengthMismatch {
                    expected: block_len,
                    actual: channel_slice.len(),
                });
            }
        }

        let mut trajectories = vec![Vec::with_capacity(block_len); count];
        let mut channel_stats = Vec::with_capacity(count);
        for ch in 0..count {
            channel_stats.push(ChannelBlockStats {
                start_value: self.current_values[ch],
                end_value: self.current_values[ch],
                max_rise_step: 0.0,
                max_fall_step: 0.0,
                max_jump_detected: 0.0,
                clamped_samples: 0,
                declick_triggers: 0,
            });
        }

        for frame_idx in 0..block_len {
            let mut frame_targets = Vec::with_capacity(count);
            for ch in 0..count {
                let raw_target = targets_per_channel[ch][frame_idx];
                if !raw_target.is_finite() {
                    return Err(SlewLimiterError::NonFiniteValue { field: "目标值" });
                }
                frame_targets.push(raw_target.clamp(0.0, 1.0));
            }

            let mut frame_clamped = vec![false; count];
            let mut frame_declick = vec![false; count];
            let mut frame_jumps = vec![0.0; count];
            let prev_values = self.current_values.clone();

            match self.config.link_mode {
                ChannelLinkMode::Independent => {
                    for ch in 0..count {
                        let (step, clamped, declick, jump) =
                            self.compute_candidate_step(prev_values[ch], frame_targets[ch]);
                        let next = (prev_values[ch] + step).clamp(0.0, 1.0);
                        self.current_values[ch] = next;
                        frame_clamped[ch] = clamped;
                        frame_declick[ch] = declick;
                        frame_jumps[ch] = jump;
                    }
                }
                ChannelLinkMode::FollowLeader { leader_index } => {
                    let (leader_step, leader_clamped, leader_declick, leader_jump) = self
                        .compute_candidate_step(
                            prev_values[leader_index],
                            frame_targets[leader_index],
                        );
                    let leader_next = (prev_values[leader_index] + leader_step).clamp(0.0, 1.0);
                    for ch in 0..count {
                        self.current_values[ch] = leader_next;
                        frame_clamped[ch] = leader_clamped;
                        frame_declick[ch] = leader_declick;
                        frame_jumps[ch] = leader_jump;
                    }
                }
                ChannelLinkMode::LinkedMaxRatio => {
                    let mut min_ratio = 1.0_f64;
                    let mut any_declick = false;
                    let mut diffs = vec![0.0; count];
                    for ch in 0..count {
                        let diff = frame_targets[ch] - prev_values[ch];
                        diffs[ch] = diff;
                        let (step, _, declick, jump) =
                            self.compute_candidate_step(prev_values[ch], frame_targets[ch]);
                        frame_jumps[ch] = jump;
                        if declick {
                            any_declick = true;
                        }
                        if diff.abs() > self.config.convergence_epsilon {
                            let ratio = (step.abs() / diff.abs()).clamp(0.0, 1.0);
                            if ratio < min_ratio {
                                min_ratio = ratio;
                            }
                        }
                    }
                    for ch in 0..count {
                        let diff = diffs[ch];
                        let next = if diff.abs() <= self.config.convergence_epsilon {
                            frame_targets[ch]
                        } else {
                            frame_clamped[ch] = min_ratio < 1.0;
                            (prev_values[ch] + diff * min_ratio).clamp(0.0, 1.0)
                        };
                        frame_declick[ch] = any_declick && frame_clamped[ch];
                        self.current_values[ch] = next;
                    }
                }
            }

            for ch in 0..count {
                let next = self.current_values[ch];
                let actual_delta = next - prev_values[ch];
                trajectories[ch].push(next);
                let stats = &mut channel_stats[ch];
                stats.end_value = next;
                if actual_delta > stats.max_rise_step {
                    stats.max_rise_step = actual_delta;
                }
                if -actual_delta > stats.max_fall_step {
                    stats.max_fall_step = -actual_delta;
                }
                if frame_jumps[ch] > stats.max_jump_detected {
                    stats.max_jump_detected = frame_jumps[ch];
                }
                if frame_clamped[ch] {
                    stats.clamped_samples += 1;
                }
                if frame_declick[ch] {
                    stats.declick_triggers += 1;
                }
            }
        }

        Ok(BlockProcessOutput {
            trajectories,
            channel_stats,
        })
    }

    pub fn process_mono_block(
        &mut self,
        targets: &[f64],
    ) -> Result<BlockProcessOutput, SlewLimiterError> {
        let refs = vec![targets; self.config.channel_count];
        self.process_block(&refs)
    }
}

#[cfg(test)]
mod tests;
