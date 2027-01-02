use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum EncoderMapError {
    InvalidChannel { channel: u8 },
    InvalidCcNumber { cc: u8 },
    InvalidRawValue { value: u8 },
    InvalidParameterRange { reason: &'static str },
    InvalidCurveConfig { reason: &'static str },
    InvalidLearnSamples { reason: &'static str },
    TimestampRegression { previous_ms: u64, current_ms: u64 },
    DuplicateBindingId { binding_id: String },
    DuplicateCcBinding { channel: u8, cc: u8 },
    BindingNotFound { binding_id: String },
    ChecksumMismatch { expected: u64, actual: u64 },
}

impl EncoderMapError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidChannel { channel } => {
                format!("无效的 MIDI 通道号：{channel}，允许范围为 0..=15")
            }
            Self::InvalidCcNumber { cc } => {
                format!("无效的 MIDI CC 编号：{cc}，允许范围为 0..=127")
            }
            Self::InvalidRawValue { value } => {
                format!("无效的 MIDI CC 原始值：{value}，允许范围为 0..=127")
            }
            Self::InvalidParameterRange { reason } => {
                format!("目标参数范围配置非法：{reason}")
            }
            Self::InvalidCurveConfig { reason } => {
                format!("加速曲线配置非法：{reason}")
            }
            Self::InvalidLearnSamples { reason } => {
                format!("MIDI Learn 采样数据非法：{reason}")
            }
            Self::TimestampRegression {
                previous_ms,
                current_ms,
            } => {
                format!("事件时间戳倒退：上一时刻 {previous_ms} ms，当前时刻 {current_ms} ms")
            }
            Self::DuplicateBindingId { binding_id } => {
                format!("重复的绑定标识：{binding_id}")
            }
            Self::DuplicateCcBinding { channel, cc } => {
                format!("MIDI 通道 {channel} 的 CC {cc} 已被绑定")
            }
            Self::BindingNotFound { binding_id } => {
                format!("未找到绑定标识：{binding_id}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                format!("映射状态校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")
            }
        }
    }
}

impl fmt::Display for EncoderMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for EncoderMapError {}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RelativeEncodingMode {
    TwosComplement,
    SignMagnitude,
    BinaryOffset64,
    RelativeSignedBit2,
}

impl RelativeEncodingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TwosComplement => "二进制补码",
            Self::SignMagnitude => "符号幅值",
            Self::BinaryOffset64 => "偏移量 64",
            Self::RelativeSignedBit2 => "反向符号位",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::TwosComplement => 1,
            Self::SignMagnitude => 2,
            Self::BinaryOffset64 => 3,
            Self::RelativeSignedBit2 => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DecoderPolicy {
    pub mode: RelativeEncodingMode,
    pub invert_direction: bool,
    pub deadzone_steps: u8,
    pub max_abs_delta: u8,
    pub ignore_zero_delta: bool,
}

impl Default for DecoderPolicy {
    fn default() -> Self {
        Self {
            mode: RelativeEncodingMode::TwosComplement,
            invert_direction: false,
            deadzone_steps: 0,
            max_abs_delta: 63,
            ignore_zero_delta: true,
        }
    }
}

impl DecoderPolicy {
    pub fn validate(&self) -> Result<(), EncoderMapError> {
        if self.deadzone_steps >= 63 {
            return Err(EncoderMapError::InvalidCurveConfig {
                reason: "死区步数必须小于 63",
            });
        }
        if self.max_abs_delta == 0 || self.max_abs_delta > 64 {
            return Err(EncoderMapError::InvalidCurveConfig {
                reason: "最大单次步长限制必须在 1..=64 之间",
            });
        }
        Ok(())
    }
}

pub fn decode_raw_delta(mode: RelativeEncodingMode, raw_value: u8) -> Result<i16, EncoderMapError> {
    if raw_value > 127 {
        return Err(EncoderMapError::InvalidRawValue { value: raw_value });
    }
    let delta = match mode {
        RelativeEncodingMode::TwosComplement => {
            if raw_value == 0 {
                0
            } else if raw_value <= 63 {
                i16::from(raw_value)
            } else if raw_value == 64 {
                -64
            } else {
                i16::from(raw_value) - 128
            }
        }
        RelativeEncodingMode::SignMagnitude => {
            let magnitude = i16::from(raw_value & 0x3F);
            if (raw_value & 0x40) != 0 {
                -magnitude
            } else {
                magnitude
            }
        }
        RelativeEncodingMode::BinaryOffset64 => i16::from(raw_value) - 64,
        RelativeEncodingMode::RelativeSignedBit2 => {
            let magnitude = i16::from(raw_value & 0x3F);
            if (raw_value & 0x40) != 0 {
                magnitude
            } else {
                -magnitude
            }
        }
    };
    Ok(delta)
}

pub fn decode_with_policy(policy: &DecoderPolicy, raw_value: u8) -> Result<i16, EncoderMapError> {
    policy.validate()?;
    let mut delta = decode_raw_delta(policy.mode, raw_value)?;
    if delta == 0 && policy.ignore_zero_delta {
        return Ok(0);
    }
    let abs_delta = delta.unsigned_abs();
    if abs_delta <= u16::from(policy.deadzone_steps) {
        return Ok(0);
    }
    let max_limit = i16::from(policy.max_abs_delta);
    delta = delta.clamp(-max_limit, max_limit);
    if policy.invert_direction {
        delta = -delta;
    }
    Ok(delta)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurvePoint {
    pub velocity_ticks_per_sec: f64,
    pub multiplier: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AccelerationCurveKind {
    Linear,
    Exponential {
        exponent: f64,
        threshold_velocity: f64,
    },
    Logarithmic {
        steepness: f64,
    },
    SCurve {
        midpoint_velocity: f64,
        steepness: f64,
    },
    PiecewiseLinear {
        points: Vec<CurvePoint>,
    },
    AdaptiveStep {
        slow_multiplier: f64,
        fast_multiplier: f64,
        fast_threshold_ticks_per_sec: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct AccelerationCurveConfig {
    pub kind: AccelerationCurveKind,
    pub base_step_normalized: f64,
    pub min_multiplier: f64,
    pub max_multiplier: f64,
    pub velocity_smoothing_alpha: f64,
    pub idle_reset_ms: u64,
    pub fine_modifier_scale: f64,
    pub coarse_modifier_scale: f64,
}

impl Default for AccelerationCurveConfig {
    fn default() -> Self {
        Self {
            kind: AccelerationCurveKind::Exponential {
                exponent: 1.45,
                threshold_velocity: 18.0,
            },
            base_step_normalized: 0.005,
            min_multiplier: 0.25,
            max_multiplier: 8.0,
            velocity_smoothing_alpha: 0.35,
            idle_reset_ms: 250,
            fine_modifier_scale: 0.15,
            coarse_modifier_scale: 3.0,
        }
    }
}

impl AccelerationCurveConfig {
    pub fn validate(&self) -> Result<(), EncoderMapError> {
        if !self.base_step_normalized.is_finite()
            || self.base_step_normalized <= 0.0
            || self.base_step_normalized > 1.0
        {
            return Err(EncoderMapError::InvalidCurveConfig {
                reason: "基础归一化步长必须在 (0.0, 1.0] 范围内",
            });
        }
        if !self.min_multiplier.is_finite()
            || !self.max_multiplier.is_finite()
            || self.min_multiplier <= 0.0
            || self.max_multiplier < self.min_multiplier
        {
            return Err(EncoderMapError::InvalidCurveConfig {
                reason: "最小/最大倍率必须为正数且最大值不小于最小值",
            });
        }
        if !self.velocity_smoothing_alpha.is_finite()
            || self.velocity_smoothing_alpha <= 0.0
            || self.velocity_smoothing_alpha > 1.0
        {
            return Err(EncoderMapError::InvalidCurveConfig {
                reason: "速度平滑系数必须在 (0.0, 1.0] 范围内",
            });
        }
        if self.idle_reset_ms == 0 {
            return Err(EncoderMapError::InvalidCurveConfig {
                reason: "空闲重置时间窗口必须大于 0 ms",
            });
        }
        if !self.fine_modifier_scale.is_finite()
            || self.fine_modifier_scale <= 0.0
            || self.fine_modifier_scale > 1.0
        {
            return Err(EncoderMapError::InvalidCurveConfig {
                reason: "微调修饰键缩放系数必须在 (0.0, 1.0] 范围内",
            });
        }
        if !self.coarse_modifier_scale.is_finite() || self.coarse_modifier_scale < 1.0 {
            return Err(EncoderMapError::InvalidCurveConfig {
                reason: "粗调修饰键缩放系数必须不小于 1.0",
            });
        }
        match &self.kind {
            AccelerationCurveKind::Linear => Ok(()),
            AccelerationCurveKind::Exponential {
                exponent,
                threshold_velocity,
            } => {
                if !exponent.is_finite() || *exponent <= 0.0 || *exponent > 6.0 {
                    return Err(EncoderMapError::InvalidCurveConfig {
                        reason: "指数曲线幂次必须在 (0.0, 6.0] 范围内",
                    });
                }
                if !threshold_velocity.is_finite() || *threshold_velocity <= 0.0 {
                    return Err(EncoderMapError::InvalidCurveConfig {
                        reason: "指数曲线阈值速度必须为正数",
                    });
                }
                Ok(())
            }
            AccelerationCurveKind::Logarithmic { steepness } => {
                if !steepness.is_finite() || *steepness <= 0.0 {
                    return Err(EncoderMapError::InvalidCurveConfig {
                        reason: "对数曲线陡度必须为正数",
                    });
                }
                Ok(())
            }
            AccelerationCurveKind::SCurve {
                midpoint_velocity,
                steepness,
            } => {
                if !midpoint_velocity.is_finite() || *midpoint_velocity <= 0.0 {
                    return Err(EncoderMapError::InvalidCurveConfig {
                        reason: "S 型曲线中点速度必须为正数",
                    });
                }
                if !steepness.is_finite() || *steepness <= 0.0 {
                    return Err(EncoderMapError::InvalidCurveConfig {
                        reason: "S 型曲线陡度必须为正数",
                    });
                }
                Ok(())
            }
            AccelerationCurveKind::PiecewiseLinear { points } => {
                if points.len() < 2 {
                    return Err(EncoderMapError::InvalidCurveConfig {
                        reason: "分段线性曲线至少需要 2 个控制点",
                    });
                }
                let mut prev_v: Option<f64> = None;
                for point in points {
                    if !point.velocity_ticks_per_sec.is_finite()
                        || point.velocity_ticks_per_sec < 0.0
                    {
                        return Err(EncoderMapError::InvalidCurveConfig {
                            reason: "分段控制点速度必须为非负有限数",
                        });
                    }
                    if !point.multiplier.is_finite() || point.multiplier <= 0.0 {
                        return Err(EncoderMapError::InvalidCurveConfig {
                            reason: "分段控制点倍率必须为正有限数",
                        });
                    }
                    if let Some(prev) = prev_v
                        && point.velocity_ticks_per_sec <= prev
                    {
                        return Err(EncoderMapError::InvalidCurveConfig {
                            reason: "分段控制点速度必须严格递增",
                        });
                    }
                    prev_v = Some(point.velocity_ticks_per_sec);
                }
                Ok(())
            }
            AccelerationCurveKind::AdaptiveStep {
                slow_multiplier,
                fast_multiplier,
                fast_threshold_ticks_per_sec,
            } => {
                if !slow_multiplier.is_finite()
                    || !fast_multiplier.is_finite()
                    || *slow_multiplier <= 0.0
                    || *fast_multiplier < *slow_multiplier
                {
                    return Err(EncoderMapError::InvalidCurveConfig {
                        reason: "自适应阶跃高低倍率必须为正数且快速倍率不小于慢速倍率",
                    });
                }
                if !fast_threshold_ticks_per_sec.is_finite() || *fast_threshold_ticks_per_sec <= 0.0
                {
                    return Err(EncoderMapError::InvalidCurveConfig {
                        reason: "自适应阶跃速度阈值必须为正数",
                    });
                }
                Ok(())
            }
        }
    }

    pub fn evaluate_multiplier(&self, velocity_ticks_per_sec: f64) -> f64 {
        let v = velocity_ticks_per_sec.max(0.0);
        let raw = match &self.kind {
            AccelerationCurveKind::Linear => 1.0,
            AccelerationCurveKind::Exponential {
                exponent,
                threshold_velocity,
            } => {
                let ratio = v / threshold_velocity;
                1.0 + ratio.powf(*exponent)
            }
            AccelerationCurveKind::Logarithmic { steepness } => 1.0 + (1.0 + v * steepness).ln(),
            AccelerationCurveKind::SCurve {
                midpoint_velocity,
                steepness,
            } => {
                let z = (-(steepness * (v - midpoint_velocity))).clamp(-40.0, 40.0);
                let logistic = 1.0 / (1.0 + z.exp());
                self.min_multiplier + (self.max_multiplier - self.min_multiplier) * logistic
            }
            AccelerationCurveKind::PiecewiseLinear { points } => {
                if v <= points[0].velocity_ticks_per_sec {
                    points[0].multiplier
                } else if let Some(last) = points.last()
                    && v >= last.velocity_ticks_per_sec
                {
                    last.multiplier
                } else {
                    let mut interpolated = points[0].multiplier;
                    for pair in points.windows(2) {
                        let a = pair[0];
                        let b = pair[1];
                        if v >= a.velocity_ticks_per_sec && v <= b.velocity_ticks_per_sec {
                            let span = b.velocity_ticks_per_sec - a.velocity_ticks_per_sec;
                            let t = if span > 0.0 {
                                (v - a.velocity_ticks_per_sec) / span
                            } else {
                                0.0
                            };
                            interpolated = a.multiplier + (b.multiplier - a.multiplier) * t;
                            break;
                        }
                    }
                    interpolated
                }
            }
            AccelerationCurveKind::AdaptiveStep {
                slow_multiplier,
                fast_multiplier,
                fast_threshold_ticks_per_sec,
            } => {
                if v >= *fast_threshold_ticks_per_sec {
                    *fast_multiplier
                } else {
                    *slow_multiplier
                }
            }
        };
        raw.clamp(self.min_multiplier, self.max_multiplier)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModifierKeyState {
    None,
    Fine,
    Coarse,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParameterScaleMode {
    NormalizedLinear,
    LinearRange {
        min: f64,
        max: f64,
    },
    LogarithmicRange {
        min: f64,
        max: f64,
    },
    DecibelRange {
        min_db: f64,
        max_db: f64,
    },
    SteppedDiscrete {
        min_index: i32,
        max_index: i32,
        wrap: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct TargetParameterSpec {
    pub parameter_id: String,
    pub display_name_zh: String,
    pub scale: ParameterScaleMode,
    pub default_normalized: f64,
    pub wrap_normalized: bool,
    pub quantization_steps: Option<u32>,
}

impl TargetParameterSpec {
    pub fn validate(&self) -> Result<(), EncoderMapError> {
        if self.parameter_id.trim().is_empty() {
            return Err(EncoderMapError::InvalidParameterRange {
                reason: "目标参数标识不能为空",
            });
        }
        if !self.default_normalized.is_finite()
            || self.default_normalized < 0.0
            || self.default_normalized > 1.0
        {
            return Err(EncoderMapError::InvalidParameterRange {
                reason: "默认归一化值必须在 0.0..=1.0 范围内",
            });
        }
        if let Some(steps) = self.quantization_steps
            && steps < 2
        {
            return Err(EncoderMapError::InvalidParameterRange {
                reason: "量化步数至少为 2",
            });
        }
        match self.scale {
            ParameterScaleMode::NormalizedLinear => Ok(()),
            ParameterScaleMode::LinearRange { min, max } => {
                if !min.is_finite() || !max.is_finite() || max <= min {
                    return Err(EncoderMapError::InvalidParameterRange {
                        reason: "线性范围最大值必须大于最小值且为有限数",
                    });
                }
                Ok(())
            }
            ParameterScaleMode::LogarithmicRange { min, max } => {
                if !min.is_finite() || !max.is_finite() || min <= 0.0 || max <= min {
                    return Err(EncoderMapError::InvalidParameterRange {
                        reason: "对数范围必须为正数且最大值大于最小值",
                    });
                }
                Ok(())
            }
            ParameterScaleMode::DecibelRange { min_db, max_db } => {
                if !min_db.is_finite() || !max_db.is_finite() || max_db <= min_db {
                    return Err(EncoderMapError::InvalidParameterRange {
                        reason: "分贝范围最大值必须大于最小值且为有限数",
                    });
                }
                Ok(())
            }
            ParameterScaleMode::SteppedDiscrete {
                min_index,
                max_index,
                ..
            } => {
                if max_index <= min_index {
                    return Err(EncoderMapError::InvalidParameterRange {
                        reason: "离散步进最大索引必须大于最小索引",
                    });
                }
                Ok(())
            }
        }
    }

    pub fn denormalize(&self, normalized: f64) -> f64 {
        let n = normalized.clamp(0.0, 1.0);
        match self.scale {
            ParameterScaleMode::NormalizedLinear => n,
            ParameterScaleMode::LinearRange { min, max } => min + (max - min) * n,
            ParameterScaleMode::LogarithmicRange { min, max } => min * (max / min).powf(n),
            ParameterScaleMode::DecibelRange { min_db, max_db } => min_db + (max_db - min_db) * n,
            ParameterScaleMode::SteppedDiscrete {
                min_index,
                max_index,
                ..
            } => {
                let span = f64::from(max_index - min_index);
                f64::from(min_index) + (span * n).round()
            }
        }
    }

    pub fn quantize_normalized(&self, normalized: f64) -> f64 {
        let n = normalized.clamp(0.0, 1.0);
        if let Some(steps) = self.quantization_steps {
            let denom = f64::from(steps - 1);
            (n * denom).round() / denom
        } else {
            n
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VelocityTracker {
    last_timestamp_ms: Option<u64>,
    smoothed_velocity: f64,
    last_direction: i8,
    event_count: u64,
}

impl Default for VelocityTracker {
    fn default() -> Self {
        Self {
            last_timestamp_ms: None,
            smoothed_velocity: 0.0,
            last_direction: 0,
            event_count: 0,
        }
    }
}

impl VelocityTracker {
    pub fn reset(&mut self) {
        self.last_timestamp_ms = None;
        self.smoothed_velocity = 0.0;
        self.last_direction = 0;
        self.event_count = 0;
    }

    pub fn update(
        &mut self,
        timestamp_ms: u64,
        signed_delta: i16,
        alpha: f64,
        idle_reset_ms: u64,
    ) -> Result<f64, EncoderMapError> {
        if let Some(prev) = self.last_timestamp_ms
            && timestamp_ms < prev
        {
            return Err(EncoderMapError::TimestampRegression {
                previous_ms: prev,
                current_ms: timestamp_ms,
            });
        }
        let abs_ticks = f64::from(signed_delta.unsigned_abs());
        let dir = signed_delta.signum() as i8;
        let instant_velocity = match self.last_timestamp_ms {
            None => abs_ticks * 10.0,
            Some(prev) => {
                let dt_ms = timestamp_ms.saturating_sub(prev);
                if dt_ms > idle_reset_ms
                    || (dir != 0 && self.last_direction != 0 && dir != self.last_direction)
                {
                    self.smoothed_velocity = 0.0;
                    abs_ticks * 10.0
                } else {
                    let effective_dt = (dt_ms.max(1)) as f64;
                    abs_ticks * 1000.0 / effective_dt
                }
            }
        };
        if self.event_count == 0 || self.smoothed_velocity == 0.0 {
            self.smoothed_velocity = instant_velocity;
        } else {
            self.smoothed_velocity =
                alpha * instant_velocity + (1.0 - alpha) * self.smoothed_velocity;
        }
        self.last_timestamp_ms = Some(timestamp_ms);
        if dir != 0 {
            self.last_direction = dir;
        }
        self.event_count = self.event_count.saturating_add(1);
        Ok(self.smoothed_velocity)
    }

    pub fn smoothed_velocity(&self) -> f64 {
        self.smoothed_velocity
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EncoderBindingUpdate {
    pub binding_id: String,
    pub parameter_id: String,
    pub raw_value: u8,
    pub decoded_delta: i16,
    pub velocity_ticks_per_sec: f64,
    pub curve_multiplier: f64,
    pub normalized_value: f64,
    pub scaled_value: f64,
    pub changed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EncoderBinding {
    pub binding_id: String,
    pub channel: u8,
    pub cc: u8,
    pub enabled: bool,
    pub decoder: DecoderPolicy,
    pub curve: AccelerationCurveConfig,
    pub target: TargetParameterSpec,
    current_normalized: f64,
    discrete_accumulator: f64,
    tracker: VelocityTracker,
}

impl EncoderBinding {
    pub fn new(
        binding_id: impl Into<String>,
        channel: u8,
        cc: u8,
        decoder: DecoderPolicy,
        curve: AccelerationCurveConfig,
        target: TargetParameterSpec,
    ) -> Result<Self, EncoderMapError> {
        let id = binding_id.into();
        if id.trim().is_empty() {
            return Err(EncoderMapError::InvalidParameterRange {
                reason: "绑定标识不能为空",
            });
        }
        if channel > 15 {
            return Err(EncoderMapError::InvalidChannel { channel });
        }
        if cc > 127 {
            return Err(EncoderMapError::InvalidCcNumber { cc });
        }
        decoder.validate()?;
        curve.validate()?;
        target.validate()?;
        let initial = target.default_normalized;
        Ok(Self {
            binding_id: id,
            channel,
            cc,
            enabled: true,
            decoder,
            curve,
            target,
            current_normalized: initial,
            discrete_accumulator: 0.0,
            tracker: VelocityTracker::default(),
        })
    }

    pub fn current_normalized(&self) -> f64 {
        self.current_normalized
    }

    pub fn current_scaled(&self) -> f64 {
        self.target.denormalize(self.current_normalized)
    }

    pub fn reset_to_default(&mut self) {
        self.current_normalized = self.target.default_normalized;
        self.discrete_accumulator = 0.0;
        self.tracker.reset();
    }

    pub fn set_normalized(&mut self, value: f64) {
        self.current_normalized = self.target.quantize_normalized(value);
        self.discrete_accumulator = 0.0;
    }

    pub fn apply_cc_event(
        &mut self,
        raw_value: u8,
        timestamp_ms: u64,
        modifier: ModifierKeyState,
    ) -> Result<EncoderBindingUpdate, EncoderMapError> {
        if raw_value > 127 {
            return Err(EncoderMapError::InvalidRawValue { value: raw_value });
        }
        if !self.enabled {
            return Ok(EncoderBindingUpdate {
                binding_id: self.binding_id.clone(),
                parameter_id: self.target.parameter_id.clone(),
                raw_value,
                decoded_delta: 0,
                velocity_ticks_per_sec: self.tracker.smoothed_velocity(),
                curve_multiplier: 1.0,
                normalized_value: self.current_normalized,
                scaled_value: self.current_scaled(),
                changed: false,
            });
        }
        let decoded_delta = decode_with_policy(&self.decoder, raw_value)?;
        if decoded_delta == 0 {
            return Ok(EncoderBindingUpdate {
                binding_id: self.binding_id.clone(),
                parameter_id: self.target.parameter_id.clone(),
                raw_value,
                decoded_delta: 0,
                velocity_ticks_per_sec: self.tracker.smoothed_velocity(),
                curve_multiplier: 1.0,
                normalized_value: self.current_normalized,
                scaled_value: self.current_scaled(),
                changed: false,
            });
        }
        let velocity = self.tracker.update(
            timestamp_ms,
            decoded_delta,
            self.curve.velocity_smoothing_alpha,
            self.curve.idle_reset_ms,
        )?;
        let base_multiplier = self.curve.evaluate_multiplier(velocity);
        let mod_scale = match modifier {
            ModifierKeyState::None => 1.0,
            ModifierKeyState::Fine => self.curve.fine_modifier_scale,
            ModifierKeyState::Coarse => self.curve.coarse_modifier_scale,
        };
        let effective_multiplier = base_multiplier * mod_scale;
        let prev_norm = self.current_normalized;
        let new_norm = match self.target.scale {
            ParameterScaleMode::SteppedDiscrete {
                min_index,
                max_index,
                wrap,
            } => {
                let total_steps = max_index - min_index;
                let step_contribution = f64::from(decoded_delta)
                    * effective_multiplier
                    * (self.curve.base_step_normalized * 100.0);
                self.discrete_accumulator += step_contribution;
                let whole_steps = self.discrete_accumulator.trunc() as i32;
                if whole_steps != 0 {
                    self.discrete_accumulator -= f64::from(whole_steps);
                    let current_index =
                        min_index + (prev_norm * f64::from(total_steps)).round() as i32;
                    let target_index = if wrap {
                        let span = total_steps + 1;
                        min_index + (current_index - min_index + whole_steps).rem_euclid(span)
                    } else {
                        (current_index + whole_steps).clamp(min_index, max_index)
                    };
                    f64::from(target_index - min_index) / f64::from(total_steps)
                } else {
                    prev_norm
                }
            }
            _ => {
                let delta_norm = f64::from(decoded_delta)
                    * self.curve.base_step_normalized
                    * effective_multiplier;
                let raw_target = prev_norm + delta_norm;
                let bounded = if self.target.wrap_normalized {
                    raw_target.rem_euclid(1.0)
                } else {
                    raw_target.clamp(0.0, 1.0)
                };
                self.target.quantize_normalized(bounded)
            }
        };
        self.current_normalized = new_norm;
        let changed = (new_norm - prev_norm).abs() > 1e-12;
        Ok(EncoderBindingUpdate {
            binding_id: self.binding_id.clone(),
            parameter_id: self.target.parameter_id.clone(),
            raw_value,
            decoded_delta,
            velocity_ticks_per_sec: velocity,
            curve_multiplier: effective_multiplier,
            normalized_value: new_norm,
            scaled_value: self.current_scaled(),
            changed,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LearnDetectionResult {
    pub detected_mode: RelativeEncodingMode,
    pub confidence_bps: u16,
    pub sample_count: usize,
    pub positive_count: usize,
    pub negative_count: usize,
}

pub fn detect_relative_encoding_mode(
    samples: &[u8],
) -> Result<LearnDetectionResult, EncoderMapError> {
    if samples.len() < 3 {
        return Err(EncoderMapError::InvalidLearnSamples {
            reason: "自动检测至少需要 3 个采样值",
        });
    }
    for &value in samples {
        if value > 127 {
            return Err(EncoderMapError::InvalidRawValue { value });
        }
    }
    let candidates = [
        RelativeEncodingMode::TwosComplement,
        RelativeEncodingMode::SignMagnitude,
        RelativeEncodingMode::BinaryOffset64,
        RelativeEncodingMode::RelativeSignedBit2,
    ];
    let mut best_mode = RelativeEncodingMode::TwosComplement;
    let mut best_score = i64::MIN;
    let mut best_pos = 0usize;
    let mut best_neg = 0usize;
    for mode in candidates {
        let mut score = 0i64;
        let mut pos = 0usize;
        let mut neg = 0usize;
        for &raw in samples {
            let d = decode_raw_delta(mode, raw)?;
            let abs_d = i64::from(d.unsigned_abs());
            if d > 0 {
                pos += 1;
            } else if d < 0 {
                neg += 1;
            }
            if abs_d >= 1 && abs_d <= 8 {
                score += 120;
            } else if abs_d <= 16 {
                score += 40;
            } else if abs_d == 0 {
                score -= 20;
            } else {
                score -= abs_d * 5;
            }
        }
        if pos > 0 && neg > 0 {
            score += 40;
        }
        if score > best_score {
            best_score = score;
            best_mode = mode;
            best_pos = pos;
            best_neg = neg;
        }
    }
    let max_possible = (samples.len() as i64) * 120 + 40;
    let confidence_bps = if max_possible > 0 && best_score > 0 {
        ((best_score.saturating_mul(10_000)) / max_possible).clamp(0, 10_000) as u16
    } else {
        0
    };
    Ok(LearnDetectionResult {
        detected_mode: best_mode,
        confidence_bps,
        sample_count: samples.len(),
        positive_count: best_pos,
        negative_count: best_neg,
    })
}

#[derive(Clone, Debug, Default)]
pub struct EncoderMapRegistry {
    bindings_by_id: BTreeMap<String, EncoderBinding>,
    id_by_cc: BTreeMap<(u8, u8), String>,
    revision: u64,
}

impl EncoderMapRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.bindings_by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings_by_id.is_empty()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn register(&mut self, binding: EncoderBinding) -> Result<(), EncoderMapError> {
        if self.bindings_by_id.contains_key(&binding.binding_id) {
            return Err(EncoderMapError::DuplicateBindingId {
                binding_id: binding.binding_id,
            });
        }
        let cc_key = (binding.channel, binding.cc);
        if self.id_by_cc.contains_key(&cc_key) {
            return Err(EncoderMapError::DuplicateCcBinding {
                channel: binding.channel,
                cc: binding.cc,
            });
        }
        let id = binding.binding_id.clone();
        self.bindings_by_id.insert(id.clone(), binding);
        self.id_by_cc.insert(cc_key, id);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove(&mut self, binding_id: &str) -> Result<EncoderBinding, EncoderMapError> {
        let Some(removed) = self.bindings_by_id.remove(binding_id) else {
            return Err(EncoderMapError::BindingNotFound {
                binding_id: binding_id.to_string(),
            });
        };
        self.id_by_cc.remove(&(removed.channel, removed.cc));
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn get(&self, binding_id: &str) -> Option<&EncoderBinding> {
        self.bindings_by_id.get(binding_id)
    }

    pub fn get_by_cc(&self, channel: u8, cc: u8) -> Option<&EncoderBinding> {
        let id = self.id_by_cc.get(&(channel, cc))?;
        self.bindings_by_id.get(id)
    }

    pub fn set_enabled(&mut self, binding_id: &str, enabled: bool) -> Result<(), EncoderMapError> {
        let Some(binding) = self.bindings_by_id.get_mut(binding_id) else {
            return Err(EncoderMapError::BindingNotFound {
                binding_id: binding_id.to_string(),
            });
        };
        binding.enabled = enabled;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn handle_cc_event(
        &mut self,
        channel: u8,
        cc: u8,
        raw_value: u8,
        timestamp_ms: u64,
        modifier: ModifierKeyState,
    ) -> Result<Option<EncoderBindingUpdate>, EncoderMapError> {
        if channel > 15 {
            return Err(EncoderMapError::InvalidChannel { channel });
        }
        if cc > 127 {
            return Err(EncoderMapError::InvalidCcNumber { cc });
        }
        if raw_value > 127 {
            return Err(EncoderMapError::InvalidRawValue { value: raw_value });
        }
        let Some(id) = self.id_by_cc.get(&(channel, cc)).cloned() else {
            return Ok(None);
        };
        let Some(binding) = self.bindings_by_id.get_mut(&id) else {
            return Ok(None);
        };
        let update = binding.apply_cc_event(raw_value, timestamp_ms, modifier)?;
        if update.changed {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(Some(update))
    }

    pub fn active_channels(&self) -> BTreeSet<u8> {
        let mut channels = BTreeSet::new();
        for binding in self.bindings_by_id.values() {
            if binding.enabled {
                channels.insert(binding.channel);
            }
        }
        channels
    }

    pub fn state_checksum(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        fn feed(h: &mut u64, bytes: &[u8]) {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
        feed(&mut hash, &self.revision.to_le_bytes());
        feed(&mut hash, &(self.bindings_by_id.len() as u64).to_le_bytes());
        for (id, binding) in &self.bindings_by_id {
            feed(&mut hash, id.as_bytes());
            feed(
                &mut hash,
                &[binding.channel, binding.cc, u8::from(binding.enabled)],
            );
            feed(&mut hash, &[binding.decoder.mode.code()]);
            feed(
                &mut hash,
                &binding.current_normalized.to_bits().to_le_bytes(),
            );
        }
        hash
    }

    pub fn verify_checksum(&self, expected: u64) -> Result<(), EncoderMapError> {
        let actual = self.state_checksum();
        if actual != expected {
            return Err(EncoderMapError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn render_summary_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "MIDI 相对编码器映射表（修订号 {}，共 {} 条绑定，活跃通道 {} 个）",
            self.revision,
            self.bindings_by_id.len(),
            self.active_channels().len()
        ));
        for binding in self.bindings_by_id.values() {
            let state = if binding.enabled { "启用" } else { "停用" };
            lines.push(format!(
                "- [{}] {} -> 通道 {} CC {} | 模式：{} | 归一化：{:.4} | 目标值：{:.4}",
                state,
                binding.binding_id,
                binding.channel,
                binding.cc,
                binding.decoder.mode.label_zh(),
                binding.current_normalized(),
                binding.current_scaled()
            ));
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests;
