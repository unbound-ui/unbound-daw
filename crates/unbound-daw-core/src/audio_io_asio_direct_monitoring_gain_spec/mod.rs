use core::f64::consts::FRAC_PI_4;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MAX_CHANNELS: u16 = 256;
const DEFAULT_MIN_GAIN_DB: f64 = -96.0;
const DEFAULT_MAX_GAIN_DB: f64 = 12.0;
const DEFAULT_MAX_OUTPUT_SUM_LINEAR: f64 = 1.995_262_314_968_879_5;
const DEFAULT_MAX_ROUTES_PER_OUTPUT: usize = 32;
const DEFAULT_MAX_TOTAL_ROUTES: usize = 512;
const PAN_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AsioInputChannel(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AsioOutputChannel(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectMonitorPanLaw {
    EqualPower3Db,
    Linear0Db,
    Compromise45Db,
    ConstantGain6Db,
}

impl DirectMonitorPanLaw {
    pub fn coefficients(self, pan: f64) -> (f64, f64) {
        match self {
            Self::EqualPower3Db => {
                let angle = (pan + 1.0) * FRAC_PI_4;
                (angle.cos(), angle.sin())
            }
            Self::Linear0Db => ((1.0 - pan).min(1.0), (1.0 + pan).min(1.0)),
            Self::Compromise45Db => {
                let left = ((1.0 - pan) * 0.5).max(0.0).powf(0.75);
                let right = ((1.0 + pan) * 0.5).max(0.0).powf(0.75);
                (left, right)
            }
            Self::ConstantGain6Db => ((1.0 - pan) * 0.5, (1.0 + pan) * 0.5),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectMonitorRoute {
    pub input: AsioInputChannel,
    pub output_left: AsioOutputChannel,
    pub output_right: Option<AsioOutputChannel>,
    pub gain_db: f64,
    pub pan: f64,
    pub muted: bool,
    pub phase_inverted: bool,
    pub pan_law: DirectMonitorPanLaw,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectMonitorMatrixLimits {
    pub max_input_channels: u16,
    pub max_output_channels: u16,
    pub min_gain_db: f64,
    pub max_gain_db: f64,
    pub max_output_sum_linear: f64,
    pub max_routes_per_output: usize,
    pub max_total_routes: usize,
}

impl Default for DirectMonitorMatrixLimits {
    fn default() -> Self {
        Self {
            max_input_channels: DEFAULT_MAX_CHANNELS,
            max_output_channels: DEFAULT_MAX_CHANNELS,
            min_gain_db: DEFAULT_MIN_GAIN_DB,
            max_gain_db: DEFAULT_MAX_GAIN_DB,
            max_output_sum_linear: DEFAULT_MAX_OUTPUT_SUM_LINEAR,
            max_routes_per_output: DEFAULT_MAX_ROUTES_PER_OUTPUT,
            max_total_routes: DEFAULT_MAX_TOTAL_ROUTES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectMonitorEffectiveGain {
    pub left_linear: f64,
    pub right_linear: f64,
    pub signed_left: f64,
    pub signed_right: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectMonitorMatrixReport {
    pub active_route_count: usize,
    pub muted_route_count: usize,
    pub output_linear_sums: BTreeMap<AsioOutputChannel, f64>,
    pub output_peak_db: BTreeMap<AsioOutputChannel, f64>,
    pub output_fan_in: BTreeMap<AsioOutputChannel, usize>,
    pub max_output_sum_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DirectMonitorValidationError {
    HardwareUnsupported,
    InvalidChannelCount {
        kind: &'static str,
        count: u16,
        max: u16,
    },
    InvalidGainRange {
        min_db: f64,
        max_db: f64,
    },
    InvalidSumLimit {
        limit: f64,
    },
    InvalidRouteLimit {
        kind: &'static str,
        limit: usize,
    },
    InputOutOfRange {
        input: u16,
        max_inputs: u16,
    },
    OutputOutOfRange {
        output: u16,
        max_outputs: u16,
    },
    DuplicateStereoOutputChannel {
        output: u16,
    },
    OverlappingStereoPair {
        output: u16,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    GainOutOfRange {
        gain_db: f64,
        min_db: f64,
        max_db: f64,
    },
    PanOutOfRange {
        pan: f64,
    },
    MonoRouteWithNonZeroPan {
        input: u16,
        pan: f64,
    },
    UnregisteredStereoPair {
        left: u16,
        right: u16,
    },
    TooManyRoutes {
        count: usize,
        max: usize,
    },
    OutputFanInExceeded {
        output: u16,
        count: usize,
        max: usize,
    },
    OutputHeadroomExceeded {
        output: u16,
        sum_linear: f64,
        max_linear: f64,
    },
}

impl fmt::Display for DirectMonitorValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HardwareUnsupported => {
                write!(f, "当前音频驱动不支持硬件零延迟直通监听功能")
            }
            Self::InvalidChannelCount { kind, count, max } => {
                write!(f, "{kind}通道数无效：当前值 {count}，允许范围为 1..={max}")
            }
            Self::InvalidGainRange { min_db, max_db } => {
                write!(
                    f,
                    "增益范围配置无效：最小值 {min_db} dB 须严格小于最大值 {max_db} dB"
                )
            }
            Self::InvalidSumLimit { limit } => {
                write!(f, "输出总线叠加线性增益上限无效：{limit} 必须为有限正数")
            }
            Self::InvalidRouteLimit { kind, limit } => {
                write!(f, "{kind}路由数量上限无效：{limit} 必须大于 0")
            }
            Self::InputOutOfRange { input, max_inputs } => {
                write!(f, "输入通道索引 {input} 超出可用范围 0..{max_inputs}")
            }
            Self::OutputOutOfRange {
                output,
                max_outputs,
            } => {
                write!(f, "输出通道索引 {output} 超出可用范围 0..{max_outputs}")
            }
            Self::DuplicateStereoOutputChannel { output } => {
                write!(f, "立体声输出对左右声道不可重复使用同一通道 {output}")
            }
            Self::OverlappingStereoPair { output } => {
                write!(f, "输出通道 {output} 已被其他立体声输出对占用")
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "参数 {field} 必须为有限数值")
            }
            Self::GainOutOfRange {
                gain_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "直通监听增益 {gain_db} dB 超出允许范围 {min_db}..={max_db} dB"
                )
            }
            Self::PanOutOfRange { pan } => {
                write!(f, "声像参数 {pan} 超出允许范围 -1.0..=1.0")
            }
            Self::MonoRouteWithNonZeroPan { input, pan } => {
                write!(
                    f,
                    "输入通道 {input} 的单声道直通监听路由不支持非零声像 {pan}"
                )
            }
            Self::UnregisteredStereoPair { left, right } => {
                write!(f, "立体声输出对 ({left}, {right}) 尚未在矩阵中注册")
            }
            Self::TooManyRoutes { count, max } => {
                write!(f, "直通监听路由总数 {count} 超过上限 {max}")
            }
            Self::OutputFanInExceeded { output, count, max } => {
                write!(f, "输出通道 {output} 的汇入路由数 {count} 超过上限 {max}")
            }
            Self::OutputHeadroomExceeded {
                output,
                sum_linear,
                max_linear,
            } => {
                write!(
                    f,
                    "输出通道 {output} 叠加线性增益 {sum_linear:.6} 超过余量上限 {max_linear:.6}"
                )
            }
        }
    }
}

impl std::error::Error for DirectMonitorValidationError {}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectMonitorMatrixSpec {
    pub input_count: u16,
    pub output_count: u16,
    pub hardware_supported: bool,
    pub limits: DirectMonitorMatrixLimits,
    pub stereo_pairs: BTreeSet<(AsioOutputChannel, AsioOutputChannel)>,
    pub routes: BTreeMap<(AsioInputChannel, AsioOutputChannel), DirectMonitorRoute>,
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if linear <= 0.0 {
        f64::NEG_INFINITY
    } else {
        20.0 * linear.log10()
    }
}

pub fn validate_limits(
    limits: &DirectMonitorMatrixLimits,
) -> Result<(), DirectMonitorValidationError> {
    if limits.max_input_channels == 0 || limits.max_input_channels > DEFAULT_MAX_CHANNELS {
        return Err(DirectMonitorValidationError::InvalidChannelCount {
            kind: "最大输入",
            count: limits.max_input_channels,
            max: DEFAULT_MAX_CHANNELS,
        });
    }
    if limits.max_output_channels == 0 || limits.max_output_channels > DEFAULT_MAX_CHANNELS {
        return Err(DirectMonitorValidationError::InvalidChannelCount {
            kind: "最大输出",
            count: limits.max_output_channels,
            max: DEFAULT_MAX_CHANNELS,
        });
    }
    if !limits.min_gain_db.is_finite() {
        return Err(DirectMonitorValidationError::NonFiniteParameter {
            field: "min_gain_db",
        });
    }
    if !limits.max_gain_db.is_finite() {
        return Err(DirectMonitorValidationError::NonFiniteParameter {
            field: "max_gain_db",
        });
    }
    if limits.min_gain_db >= limits.max_gain_db {
        return Err(DirectMonitorValidationError::InvalidGainRange {
            min_db: limits.min_gain_db,
            max_db: limits.max_gain_db,
        });
    }
    if !limits.max_output_sum_linear.is_finite() || limits.max_output_sum_linear <= 0.0 {
        return Err(DirectMonitorValidationError::InvalidSumLimit {
            limit: limits.max_output_sum_linear,
        });
    }
    if limits.max_routes_per_output == 0 {
        return Err(DirectMonitorValidationError::InvalidRouteLimit {
            kind: "单输出",
            limit: limits.max_routes_per_output,
        });
    }
    if limits.max_total_routes == 0 {
        return Err(DirectMonitorValidationError::InvalidRouteLimit {
            kind: "总计",
            limit: limits.max_total_routes,
        });
    }
    Ok(())
}

pub fn compute_effective_gain(
    route: &DirectMonitorRoute,
    limits: &DirectMonitorMatrixLimits,
) -> Result<DirectMonitorEffectiveGain, DirectMonitorValidationError> {
    if !route.gain_db.is_finite() {
        return Err(DirectMonitorValidationError::NonFiniteParameter { field: "gain_db" });
    }
    if route.gain_db < limits.min_gain_db || route.gain_db > limits.max_gain_db {
        return Err(DirectMonitorValidationError::GainOutOfRange {
            gain_db: route.gain_db,
            min_db: limits.min_gain_db,
            max_db: limits.max_gain_db,
        });
    }
    if !route.pan.is_finite() {
        return Err(DirectMonitorValidationError::NonFiniteParameter { field: "pan" });
    }
    if !(-1.0..=1.0).contains(&route.pan) {
        return Err(DirectMonitorValidationError::PanOutOfRange { pan: route.pan });
    }
    if route.output_right.is_none() && route.pan.abs() > PAN_EPSILON {
        return Err(DirectMonitorValidationError::MonoRouteWithNonZeroPan {
            input: route.input.0,
            pan: route.pan,
        });
    }
    if route.muted {
        return Ok(DirectMonitorEffectiveGain {
            left_linear: 0.0,
            right_linear: 0.0,
            signed_left: 0.0,
            signed_right: 0.0,
        });
    }
    let linear_gain = db_to_linear(route.gain_db);
    let (left_linear, right_linear) = match route.output_right {
        Some(_) => {
            let (pan_left, pan_right) = route.pan_law.coefficients(route.pan);
            (linear_gain * pan_left, linear_gain * pan_right)
        }
        None => (linear_gain, 0.0),
    };
    let sign = if route.phase_inverted { -1.0 } else { 1.0 };
    Ok(DirectMonitorEffectiveGain {
        left_linear,
        right_linear,
        signed_left: left_linear * sign,
        signed_right: right_linear * sign,
    })
}

impl DirectMonitorMatrixSpec {
    pub fn new(
        input_count: u16,
        output_count: u16,
        hardware_supported: bool,
        limits: DirectMonitorMatrixLimits,
    ) -> Result<Self, DirectMonitorValidationError> {
        validate_limits(&limits)?;
        if input_count == 0 || input_count > limits.max_input_channels {
            return Err(DirectMonitorValidationError::InvalidChannelCount {
                kind: "输入",
                count: input_count,
                max: limits.max_input_channels,
            });
        }
        if output_count == 0 || output_count > limits.max_output_channels {
            return Err(DirectMonitorValidationError::InvalidChannelCount {
                kind: "输出",
                count: output_count,
                max: limits.max_output_channels,
            });
        }
        Ok(Self {
            input_count,
            output_count,
            hardware_supported,
            limits,
            stereo_pairs: BTreeSet::new(),
            routes: BTreeMap::new(),
        })
    }

    pub fn register_stereo_pair(
        &mut self,
        left: AsioOutputChannel,
        right: AsioOutputChannel,
    ) -> Result<(), DirectMonitorValidationError> {
        if left.0 >= self.output_count {
            return Err(DirectMonitorValidationError::OutputOutOfRange {
                output: left.0,
                max_outputs: self.output_count,
            });
        }
        if right.0 >= self.output_count {
            return Err(DirectMonitorValidationError::OutputOutOfRange {
                output: right.0,
                max_outputs: self.output_count,
            });
        }
        if left == right {
            return Err(DirectMonitorValidationError::DuplicateStereoOutputChannel {
                output: left.0,
            });
        }
        for &(existing_left, existing_right) in &self.stereo_pairs {
            if existing_left == left || existing_right == left {
                return Err(DirectMonitorValidationError::OverlappingStereoPair { output: left.0 });
            }
            if existing_left == right || existing_right == right {
                return Err(DirectMonitorValidationError::OverlappingStereoPair {
                    output: right.0,
                });
            }
        }
        self.stereo_pairs.insert((left, right));
        Ok(())
    }

    pub fn upsert_route(
        &mut self,
        route: DirectMonitorRoute,
    ) -> Result<(), DirectMonitorValidationError> {
        if !self.hardware_supported {
            return Err(DirectMonitorValidationError::HardwareUnsupported);
        }
        if route.input.0 >= self.input_count {
            return Err(DirectMonitorValidationError::InputOutOfRange {
                input: route.input.0,
                max_inputs: self.input_count,
            });
        }
        if route.output_left.0 >= self.output_count {
            return Err(DirectMonitorValidationError::OutputOutOfRange {
                output: route.output_left.0,
                max_outputs: self.output_count,
            });
        }
        if let Some(output_right) = route.output_right {
            if output_right.0 >= self.output_count {
                return Err(DirectMonitorValidationError::OutputOutOfRange {
                    output: output_right.0,
                    max_outputs: self.output_count,
                });
            }
            if output_right == route.output_left {
                return Err(DirectMonitorValidationError::DuplicateStereoOutputChannel {
                    output: output_right.0,
                });
            }
            if !self
                .stereo_pairs
                .contains(&(route.output_left, output_right))
            {
                return Err(DirectMonitorValidationError::UnregisteredStereoPair {
                    left: route.output_left.0,
                    right: output_right.0,
                });
            }
        }
        let _ = compute_effective_gain(&route, &self.limits)?;
        let key = (route.input, route.output_left);
        if !self.routes.contains_key(&key) && self.routes.len() >= self.limits.max_total_routes {
            return Err(DirectMonitorValidationError::TooManyRoutes {
                count: self.routes.len() + 1,
                max: self.limits.max_total_routes,
            });
        }
        self.routes.insert(key, route);
        Ok(())
    }

    pub fn remove_route(
        &mut self,
        input: AsioInputChannel,
        output_left: AsioOutputChannel,
    ) -> Option<DirectMonitorRoute> {
        self.routes.remove(&(input, output_left))
    }

    pub fn output_routing_matrix_summary(
        &self,
    ) -> BTreeMap<AsioOutputChannel, Vec<AsioInputChannel>> {
        let mut summary: BTreeMap<AsioOutputChannel, Vec<AsioInputChannel>> = BTreeMap::new();
        for route in self.routes.values() {
            summary
                .entry(route.output_left)
                .or_default()
                .push(route.input);
            if let Some(right) = route.output_right {
                summary.entry(right).or_default().push(route.input);
            }
        }
        summary
    }

    pub fn validate(&self) -> Result<DirectMonitorMatrixReport, DirectMonitorValidationError> {
        validate_direct_monitor_matrix(self)
    }
}

pub fn validate_direct_monitor_matrix(
    spec: &DirectMonitorMatrixSpec,
) -> Result<DirectMonitorMatrixReport, DirectMonitorValidationError> {
    validate_limits(&spec.limits)?;
    if !spec.hardware_supported {
        return Err(DirectMonitorValidationError::HardwareUnsupported);
    }
    if spec.input_count == 0 || spec.input_count > spec.limits.max_input_channels {
        return Err(DirectMonitorValidationError::InvalidChannelCount {
            kind: "输入",
            count: spec.input_count,
            max: spec.limits.max_input_channels,
        });
    }
    if spec.output_count == 0 || spec.output_count > spec.limits.max_output_channels {
        return Err(DirectMonitorValidationError::InvalidChannelCount {
            kind: "输出",
            count: spec.output_count,
            max: spec.limits.max_output_channels,
        });
    }
    let mut occupied_outputs = BTreeSet::new();
    for &(left, right) in &spec.stereo_pairs {
        if left.0 >= spec.output_count {
            return Err(DirectMonitorValidationError::OutputOutOfRange {
                output: left.0,
                max_outputs: spec.output_count,
            });
        }
        if right.0 >= spec.output_count {
            return Err(DirectMonitorValidationError::OutputOutOfRange {
                output: right.0,
                max_outputs: spec.output_count,
            });
        }
        if left == right {
            return Err(DirectMonitorValidationError::DuplicateStereoOutputChannel {
                output: left.0,
            });
        }
        if !occupied_outputs.insert(left) {
            return Err(DirectMonitorValidationError::OverlappingStereoPair { output: left.0 });
        }
        if !occupied_outputs.insert(right) {
            return Err(DirectMonitorValidationError::OverlappingStereoPair { output: right.0 });
        }
    }
    if spec.routes.len() > spec.limits.max_total_routes {
        return Err(DirectMonitorValidationError::TooManyRoutes {
            count: spec.routes.len(),
            max: spec.limits.max_total_routes,
        });
    }

    let mut active_route_count = 0usize;
    let mut muted_route_count = 0usize;
    let mut output_linear_sums: BTreeMap<AsioOutputChannel, f64> = BTreeMap::new();
    let mut output_fan_in: BTreeMap<AsioOutputChannel, usize> = BTreeMap::new();

    for route in spec.routes.values() {
        if route.input.0 >= spec.input_count {
            return Err(DirectMonitorValidationError::InputOutOfRange {
                input: route.input.0,
                max_inputs: spec.input_count,
            });
        }
        if route.output_left.0 >= spec.output_count {
            return Err(DirectMonitorValidationError::OutputOutOfRange {
                output: route.output_left.0,
                max_outputs: spec.output_count,
            });
        }
        if let Some(output_right) = route.output_right {
            if output_right.0 >= spec.output_count {
                return Err(DirectMonitorValidationError::OutputOutOfRange {
                    output: output_right.0,
                    max_outputs: spec.output_count,
                });
            }
            if output_right == route.output_left {
                return Err(DirectMonitorValidationError::DuplicateStereoOutputChannel {
                    output: output_right.0,
                });
            }
            if !spec
                .stereo_pairs
                .contains(&(route.output_left, output_right))
            {
                return Err(DirectMonitorValidationError::UnregisteredStereoPair {
                    left: route.output_left.0,
                    right: output_right.0,
                });
            }
        }

        let effective = compute_effective_gain(route, &spec.limits)?;
        if route.muted {
            muted_route_count += 1;
            continue;
        }
        active_route_count += 1;

        let left_count = output_fan_in.entry(route.output_left).or_insert(0);
        *left_count += 1;
        if *left_count > spec.limits.max_routes_per_output {
            return Err(DirectMonitorValidationError::OutputFanInExceeded {
                output: route.output_left.0,
                count: *left_count,
                max: spec.limits.max_routes_per_output,
            });
        }
        let left_sum = output_linear_sums.entry(route.output_left).or_insert(0.0);
        *left_sum += effective.left_linear;

        if let Some(output_right) = route.output_right {
            let right_count = output_fan_in.entry(output_right).or_insert(0);
            *right_count += 1;
            if *right_count > spec.limits.max_routes_per_output {
                return Err(DirectMonitorValidationError::OutputFanInExceeded {
                    output: output_right.0,
                    count: *right_count,
                    max: spec.limits.max_routes_per_output,
                });
            }
            let right_sum = output_linear_sums.entry(output_right).or_insert(0.0);
            *right_sum += effective.right_linear;
        }
    }

    let mut max_output_sum_linear = 0.0_f64;
    let mut output_peak_db = BTreeMap::new();
    for (&channel, &sum) in &output_linear_sums {
        if sum > spec.limits.max_output_sum_linear {
            return Err(DirectMonitorValidationError::OutputHeadroomExceeded {
                output: channel.0,
                sum_linear: sum,
                max_linear: spec.limits.max_output_sum_linear,
            });
        }
        if sum > max_output_sum_linear {
            max_output_sum_linear = sum;
        }
        output_peak_db.insert(channel, linear_to_db(sum));
    }

    Ok(DirectMonitorMatrixReport {
        active_route_count,
        muted_route_count,
        output_linear_sums,
        output_peak_db,
        output_fan_in,
        max_output_sum_linear,
    })
}

#[cfg(test)]
mod tests;
