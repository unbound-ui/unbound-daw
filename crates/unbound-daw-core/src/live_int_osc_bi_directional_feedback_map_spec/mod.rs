use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscFeedbackError {
    InvalidAddress {
        address: String,
        detail: String,
    },
    EmptyIdentifier {
        field: String,
    },
    DuplicateMappingId {
        mapping_id: String,
    },
    DuplicateOscAddress {
        address: String,
    },
    DuplicateTargetParameter {
        parameter_id: String,
    },
    MappingNotFound {
        key: String,
    },
    DirectionNotAllowed {
        mapping_id: String,
        direction: String,
        operation: String,
    },
    InvalidRange {
        detail: String,
    },
    InvalidPolicy {
        detail: String,
    },
    ArgTypeMismatch {
        mapping_id: String,
        expected: String,
        actual: String,
    },
    NonFiniteValue {
        field: String,
    },
    NonMonotonicTimestamp {
        previous_us: u64,
        current_us: u64,
    },
    QueueCapacityExceeded {
        capacity: usize,
    },
    FingerprintMismatch {
        expected: u64,
        actual: u64,
    },
}

impl OscFeedbackError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidAddress { address, detail } => {
                format!("无效的 OSC 地址 \"{address}\"：{detail}")
            }
            Self::EmptyIdentifier { field } => {
                format!("字段 \"{field}\" 不能为空")
            }
            Self::DuplicateMappingId { mapping_id } => {
                format!("映射标识重复：\"{mapping_id}\"")
            }
            Self::DuplicateOscAddress { address } => {
                format!("OSC 地址已被其他映射占用：\"{address}\"")
            }
            Self::DuplicateTargetParameter { parameter_id } => {
                format!("目标参数已被其他映射绑定：\"{parameter_id}\"")
            }
            Self::MappingNotFound { key } => {
                format!("未找到对应的 OSC 反馈映射：\"{key}\"")
            }
            Self::DirectionNotAllowed {
                mapping_id,
                direction,
                operation,
            } => {
                format!("映射 \"{mapping_id}\" 的方向为 {direction}，不允许执行 {operation} 操作")
            }
            Self::InvalidRange { detail } => {
                format!("无效的参数取值范围：{detail}")
            }
            Self::InvalidPolicy { detail } => {
                format!("无效的同步策略配置：{detail}")
            }
            Self::ArgTypeMismatch {
                mapping_id,
                expected,
                actual,
            } => {
                format!("映射 \"{mapping_id}\" 参数类型不匹配：期望 {expected}，实际收到 {actual}")
            }
            Self::NonFiniteValue { field } => {
                format!("字段 \"{field}\" 包含非有限数值（NaN 或无穷大）")
            }
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => {
                format!("时间戳非单调递增：上一次为 {previous_us} 微秒，当前为 {current_us} 微秒")
            }
            Self::QueueCapacityExceeded { capacity } => {
                format!("待发送反馈队列已超出容量上限：{capacity}")
            }
            Self::FingerprintMismatch { expected, actual } => {
                format!("规范指纹校验失败：期望 {expected:#018x}，实际计算 {actual:#018x}")
            }
        }
    }
}

impl fmt::Display for OscFeedbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for OscFeedbackError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OscAddress(String);

impl OscAddress {
    pub fn parse(raw: &str) -> Result<Self, OscFeedbackError> {
        if raw.is_empty() {
            return Err(OscFeedbackError::InvalidAddress {
                address: raw.to_string(),
                detail: String::from("地址不能为空字符串"),
            });
        }
        if !raw.starts_with('/') {
            return Err(OscFeedbackError::InvalidAddress {
                address: raw.to_string(),
                detail: String::from("地址必须以斜杠 '/' 开头"),
            });
        }
        if raw.len() > 256 {
            return Err(OscFeedbackError::InvalidAddress {
                address: raw.to_string(),
                detail: String::from("地址长度超过 256 字节上限"),
            });
        }
        if raw.ends_with('/') {
            return Err(OscFeedbackError::InvalidAddress {
                address: raw.to_string(),
                detail: String::from("具体地址不能以斜杠 '/' 结尾"),
            });
        }
        let mut prev_slash = false;
        for ch in raw.chars() {
            if !ch.is_ascii() || ch.is_ascii_control() || ch.is_ascii_whitespace() {
                return Err(OscFeedbackError::InvalidAddress {
                    address: raw.to_string(),
                    detail: String::from("地址只能包含可打印 ASCII 非空白字符"),
                });
            }
            if matches!(ch, '#' | '*' | ',' | '?' | '[' | ']' | '{' | '}') {
                return Err(OscFeedbackError::InvalidAddress {
                    address: raw.to_string(),
                    detail: String::from("具体地址不能包含 OSC 通配符或保留分隔符"),
                });
            }
            if ch == '/' {
                if prev_slash {
                    return Err(OscFeedbackError::InvalidAddress {
                        address: raw.to_string(),
                        detail: String::from("地址不能包含连续斜杠或空路径段"),
                    });
                }
                prev_slash = true;
            } else {
                prev_slash = false;
            }
        }
        Ok(Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn segments(&self) -> Vec<&str> {
        self.0.trim_start_matches('/').split('/').collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscDirection {
    InboundOnly,
    OutboundFeedbackOnly,
    BiDirectional,
}

impl OscDirection {
    pub fn allows_inbound(self) -> bool {
        matches!(self, Self::InboundOnly | Self::BiDirectional)
    }

    pub fn allows_outbound(self) -> bool {
        matches!(self, Self::OutboundFeedbackOnly | Self::BiDirectional)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InboundOnly => "仅入站控制",
            Self::OutboundFeedbackOnly => "仅出站反馈",
            Self::BiDirectional => "双向同步",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscArgType {
    Float32,
    Int32,
    Bool,
    Text,
    Impulse,
}

impl OscArgType {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Float32 => "浮点型(Float32)",
            Self::Int32 => "整型(Int32)",
            Self::Bool => "布尔型(Bool)",
            Self::Text => "文本型(Text)",
            Self::Impulse => "脉冲触发(Impulse)",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscValue {
    Float(f64),
    Int(i32),
    Bool(bool),
    Text(String),
    Impulse,
}

impl OscValue {
    pub fn arg_type(&self) -> OscArgType {
        match self {
            Self::Float(_) => OscArgType::Float32,
            Self::Int(_) => OscArgType::Int32,
            Self::Bool(_) => OscArgType::Bool,
            Self::Text(_) => OscArgType::Text,
            Self::Impulse => OscArgType::Impulse,
        }
    }

    pub fn as_numeric(&self) -> Option<f64> {
        match self {
            Self::Float(v) => Some(*v),
            Self::Int(v) => Some(f64::from(*v)),
            Self::Bool(v) => Some(if *v { 1.0 } else { 0.0 }),
            Self::Impulse => Some(1.0),
            Self::Text(_) => None,
        }
    }

    pub fn is_finite(&self) -> bool {
        match self {
            Self::Float(v) => v.is_finite(),
            Self::Int(_) | Self::Bool(_) | Self::Text(_) | Self::Impulse => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ValueScaleCurve {
    Linear,
    Logarithmic { min_positive: f64 },
    Exponential { exponent: f64 },
    Decibel { min_db: f64, max_db: f64 },
    DiscreteStep { steps: u32 },
}

impl ValueScaleCurve {
    pub fn validate(self) -> Result<(), OscFeedbackError> {
        match self {
            Self::Linear => Ok(()),
            Self::Logarithmic { min_positive } => {
                if !min_positive.is_finite() || min_positive <= 0.0 {
                    return Err(OscFeedbackError::InvalidRange {
                        detail: String::from("对数曲线最小正值必须为大于 0 的有限数"),
                    });
                }
                Ok(())
            }
            Self::Exponential { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 || exponent > 16.0 {
                    return Err(OscFeedbackError::InvalidRange {
                        detail: String::from("指数曲线幂次必须位于 (0, 16] 区间"),
                    });
                }
                Ok(())
            }
            Self::Decibel { min_db, max_db } => {
                if !min_db.is_finite() || !max_db.is_finite() || min_db >= max_db {
                    return Err(OscFeedbackError::InvalidRange {
                        detail: String::from("分贝曲线下限必须小于上限且均为有限数"),
                    });
                }
                Ok(())
            }
            Self::DiscreteStep { steps } => {
                if steps < 2 {
                    return Err(OscFeedbackError::InvalidRange {
                        detail: String::from("离散阶梯曲线至少需要 2 个档位"),
                    });
                }
                Ok(())
            }
        }
    }

    pub fn normalize_to_unit(self, raw: f64, min: f64, max: f64) -> Result<f64, OscFeedbackError> {
        if !raw.is_finite() {
            return Err(OscFeedbackError::NonFiniteValue {
                field: String::from("raw_value"),
            });
        }
        let span = max - min;
        if span <= 0.0 || !span.is_finite() {
            return Err(OscFeedbackError::InvalidRange {
                detail: String::from("参数最小值必须小于最大值"),
            });
        }
        let t = ((raw - min) / span).clamp(0.0, 1.0);
        let unit = match self {
            Self::Linear => t,
            Self::Logarithmic { min_positive } => {
                let lo = min_positive.max(1.0e-9);
                let hi = (lo + span).max(lo * 1.0001);
                let shifted = (raw - min + lo).clamp(lo, hi);
                (shifted / lo).ln() / (hi / lo).ln()
            }
            Self::Exponential { exponent } => t.powf(1.0 / exponent),
            Self::Decibel { min_db, max_db } => {
                let db_span = max_db - min_db;
                ((raw - min_db) / db_span).clamp(0.0, 1.0)
            }
            Self::DiscreteStep { steps } => {
                let denom = f64::from(steps - 1);
                (t * denom).round() / denom
            }
        };
        Ok(unit.clamp(0.0, 1.0))
    }

    pub fn denormalize_from_unit(
        self,
        unit: f64,
        min: f64,
        max: f64,
    ) -> Result<f64, OscFeedbackError> {
        if !unit.is_finite() {
            return Err(OscFeedbackError::NonFiniteValue {
                field: String::from("unit_value"),
            });
        }
        let span = max - min;
        if span <= 0.0 || !span.is_finite() {
            return Err(OscFeedbackError::InvalidRange {
                detail: String::from("参数最小值必须小于最大值"),
            });
        }
        let u = unit.clamp(0.0, 1.0);
        let raw = match self {
            Self::Linear => min + u * span,
            Self::Logarithmic { min_positive } => {
                let lo = min_positive.max(1.0e-9);
                let hi = (lo + span).max(lo * 1.0001);
                let shifted = lo * (hi / lo).powf(u);
                (shifted - lo + min).clamp(min, max)
            }
            Self::Exponential { exponent } => min + u.powf(exponent) * span,
            Self::Decibel { min_db, max_db } => min_db + u * (max_db - min_db),
            Self::DiscreteStep { steps } => {
                let denom = f64::from(steps - 1);
                let snapped = (u * denom).round() / denom;
                min + snapped * span
            }
        };
        Ok(raw.clamp(min, max))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackPolarity {
    Normal,
    Inverted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterRange {
    pub min: f64,
    pub max: f64,
    pub default_value: f64,
    pub curve: ValueScaleCurve,
    pub polarity: FeedbackPolarity,
    pub clamp_out_of_range: bool,
}

impl ParameterRange {
    pub fn validate(&self) -> Result<(), OscFeedbackError> {
        if !self.min.is_finite() || !self.max.is_finite() || !self.default_value.is_finite() {
            return Err(OscFeedbackError::NonFiniteValue {
                field: String::from("parameter_range"),
            });
        }
        if self.min >= self.max {
            return Err(OscFeedbackError::InvalidRange {
                detail: String::from("参数范围最小值必须严格小于最大值"),
            });
        }
        if self.default_value < self.min || self.default_value > self.max {
            return Err(OscFeedbackError::InvalidRange {
                detail: String::from("参数默认值必须落在 [min, max] 区间内"),
            });
        }
        self.curve.validate()
    }

    pub fn raw_to_unit(&self, raw: f64) -> Result<f64, OscFeedbackError> {
        let bounded = if self.clamp_out_of_range {
            raw.clamp(self.min, self.max)
        } else if raw < self.min || raw > self.max {
            return Err(OscFeedbackError::InvalidRange {
                detail: format!("参数值 {raw} 超出允许范围 [{}, {}]", self.min, self.max),
            });
        } else {
            raw
        };
        let unit = self.curve.normalize_to_unit(bounded, self.min, self.max)?;
        Ok(match self.polarity {
            FeedbackPolarity::Normal => unit,
            FeedbackPolarity::Inverted => 1.0 - unit,
        })
    }

    pub fn unit_to_raw(&self, unit: f64) -> Result<f64, OscFeedbackError> {
        if !unit.is_finite() {
            return Err(OscFeedbackError::NonFiniteValue {
                field: String::from("osc_unit_value"),
            });
        }
        let bounded_unit = if self.clamp_out_of_range {
            unit.clamp(0.0, 1.0)
        } else if !(0.0..=1.0).contains(&unit) {
            return Err(OscFeedbackError::InvalidRange {
                detail: format!("归一化输入 {unit} 超出允许范围 [0.0, 1.0]"),
            });
        } else {
            unit
        };
        let oriented = match self.polarity {
            FeedbackPolarity::Normal => bounded_unit,
            FeedbackPolarity::Inverted => 1.0 - bounded_unit,
        };
        self.curve
            .denormalize_from_unit(oriented, self.min, self.max)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrottlePolicy {
    pub min_interval_us: u64,
    pub trailing_edge_flush: bool,
    pub max_coalesce_depth: u32,
}

impl ThrottlePolicy {
    pub fn validate(&self) -> Result<(), OscFeedbackError> {
        if self.min_interval_us > 10_000_000 {
            return Err(OscFeedbackError::InvalidPolicy {
                detail: String::from("节流最小间隔不能超过 10 秒"),
            });
        }
        if self.max_coalesce_depth == 0 {
            return Err(OscFeedbackError::InvalidPolicy {
                detail: String::from("最大合并深度至少为 1"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebouncePolicy {
    pub settle_window_us: u64,
    pub max_hold_us: u64,
}

impl DebouncePolicy {
    pub fn validate(&self) -> Result<(), OscFeedbackError> {
        if self.settle_window_us > 10_000_000 {
            return Err(OscFeedbackError::InvalidPolicy {
                detail: String::from("防抖稳定窗口不能超过 10 秒"),
            });
        }
        if self.max_hold_us > 0 && self.max_hold_us < self.settle_window_us {
            return Err(OscFeedbackError::InvalidPolicy {
                detail: String::from("防抖最大保持时间不能小于稳定窗口"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeadbandSpec {
    pub abs_threshold: f64,
    pub rel_threshold: f64,
    pub snap_endpoints: bool,
}

impl DeadbandSpec {
    pub fn validate(&self) -> Result<(), OscFeedbackError> {
        if !self.abs_threshold.is_finite() || !self.rel_threshold.is_finite() {
            return Err(OscFeedbackError::NonFiniteValue {
                field: String::from("deadband"),
            });
        }
        if self.abs_threshold < 0.0 || self.abs_threshold > 0.5 {
            return Err(OscFeedbackError::InvalidPolicy {
                detail: String::from("死区绝对阈值必须位于 [0.0, 0.5] 区间"),
            });
        }
        if self.rel_threshold < 0.0 || self.rel_threshold > 1.0 {
            return Err(OscFeedbackError::InvalidPolicy {
                detail: String::from("死区相对阈值必须位于 [0.0, 1.0] 区间"),
            });
        }
        Ok(())
    }

    pub fn should_suppress(&self, previous: f64, candidate: f64) -> bool {
        if self.snap_endpoints {
            let at_endpoint =
                (candidate - 0.0).abs() <= 1.0e-9 || (candidate - 1.0).abs() <= 1.0e-9;
            let moved = (candidate - previous).abs() > 1.0e-9;
            if at_endpoint && moved {
                return false;
            }
        }
        let delta = (candidate - previous).abs();
        if delta < self.abs_threshold {
            return true;
        }
        let denom = previous.abs().max(1.0e-6);
        if self.rel_threshold > 0.0 && (delta / denom) < self.rel_threshold {
            return true;
        }
        false
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EchoGuardPolicy {
    pub suppress_window_us: u64,
    pub touch_release_hold_us: u64,
    pub allow_forced_resync: bool,
}

impl EchoGuardPolicy {
    pub fn validate(&self) -> Result<(), OscFeedbackError> {
        if self.suppress_window_us > 5_000_000 {
            return Err(OscFeedbackError::InvalidPolicy {
                detail: String::from("回声抑制窗口不能超过 5 秒"),
            });
        }
        if self.touch_release_hold_us > 5_000_000 {
            return Err(OscFeedbackError::InvalidPolicy {
                detail: String::from("触控释放保持时间不能超过 5 秒"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackSyncPolicy {
    pub throttle: ThrottlePolicy,
    pub debounce: DebouncePolicy,
    pub deadband: DeadbandSpec,
    pub echo_guard: EchoGuardPolicy,
    pub priority: u8,
    pub keepalive_interval_us: u64,
}

impl FeedbackSyncPolicy {
    pub fn validate(&self) -> Result<(), OscFeedbackError> {
        self.throttle.validate()?;
        self.debounce.validate()?;
        self.deadband.validate()?;
        self.echo_guard.validate()?;
        Ok(())
    }
}

pub fn fader_touch_realtime_policy() -> FeedbackSyncPolicy {
    FeedbackSyncPolicy {
        throttle: ThrottlePolicy {
            min_interval_us: 16_000,
            trailing_edge_flush: true,
            max_coalesce_depth: 64,
        },
        debounce: DebouncePolicy {
            settle_window_us: 0,
            max_hold_us: 0,
        },
        deadband: DeadbandSpec {
            abs_threshold: 0.001,
            rel_threshold: 0.0,
            snap_endpoints: true,
        },
        echo_guard: EchoGuardPolicy {
            suppress_window_us: 80_000,
            touch_release_hold_us: 120_000,
            allow_forced_resync: true,
        },
        priority: 200,
        keepalive_interval_us: 2_000_000,
    }
}

pub fn meter_level_throttled_policy() -> FeedbackSyncPolicy {
    FeedbackSyncPolicy {
        throttle: ThrottlePolicy {
            min_interval_us: 33_000,
            trailing_edge_flush: true,
            max_coalesce_depth: 128,
        },
        debounce: DebouncePolicy {
            settle_window_us: 0,
            max_hold_us: 0,
        },
        deadband: DeadbandSpec {
            abs_threshold: 0.005,
            rel_threshold: 0.0,
            snap_endpoints: true,
        },
        echo_guard: EchoGuardPolicy {
            suppress_window_us: 0,
            touch_release_hold_us: 0,
            allow_forced_resync: true,
        },
        priority: 80,
        keepalive_interval_us: 0,
    }
}

pub fn label_text_debounced_policy() -> FeedbackSyncPolicy {
    FeedbackSyncPolicy {
        throttle: ThrottlePolicy {
            min_interval_us: 50_000,
            trailing_edge_flush: true,
            max_coalesce_depth: 16,
        },
        debounce: DebouncePolicy {
            settle_window_us: 100_000,
            max_hold_us: 300_000,
        },
        deadband: DeadbandSpec {
            abs_threshold: 0.0,
            rel_threshold: 0.0,
            snap_endpoints: false,
        },
        echo_guard: EchoGuardPolicy {
            suppress_window_us: 0,
            touch_release_hold_us: 0,
            allow_forced_resync: true,
        },
        priority: 40,
        keepalive_interval_us: 5_000_000,
    }
}

pub fn toggle_button_strict_policy() -> FeedbackSyncPolicy {
    FeedbackSyncPolicy {
        throttle: ThrottlePolicy {
            min_interval_us: 10_000,
            trailing_edge_flush: true,
            max_coalesce_depth: 8,
        },
        debounce: DebouncePolicy {
            settle_window_us: 0,
            max_hold_us: 0,
        },
        deadband: DeadbandSpec {
            abs_threshold: 0.0,
            rel_threshold: 0.0,
            snap_endpoints: true,
        },
        echo_guard: EchoGuardPolicy {
            suppress_window_us: 60_000,
            touch_release_hold_us: 0,
            allow_forced_resync: true,
        },
        priority: 240,
        keepalive_interval_us: 0,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscFeedbackMapping {
    pub mapping_id: String,
    pub osc_address: OscAddress,
    pub parameter_id: String,
    pub direction: OscDirection,
    pub arg_type: OscArgType,
    pub range: ParameterRange,
    pub sync_policy: FeedbackSyncPolicy,
    pub group_name: String,
    pub enabled: bool,
}

impl OscFeedbackMapping {
    pub fn validate(&self) -> Result<(), OscFeedbackError> {
        if self.mapping_id.trim().is_empty() {
            return Err(OscFeedbackError::EmptyIdentifier {
                field: String::from("mapping_id"),
            });
        }
        if self.parameter_id.trim().is_empty() {
            return Err(OscFeedbackError::EmptyIdentifier {
                field: String::from("parameter_id"),
            });
        }
        self.range.validate()?;
        self.sync_policy.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscFeedbackMapSpec {
    spec_name: String,
    global_max_outbound_per_sec: u32,
    max_pending_queue: usize,
    mappings: BTreeMap<String, OscFeedbackMapping>,
    address_index: BTreeMap<String, String>,
    parameter_index: BTreeMap<String, String>,
}

impl OscFeedbackMapSpec {
    pub fn new(
        spec_name: impl Into<String>,
        global_max_outbound_per_sec: u32,
        max_pending_queue: usize,
    ) -> Result<Self, OscFeedbackError> {
        let name = spec_name.into();
        if name.trim().is_empty() {
            return Err(OscFeedbackError::EmptyIdentifier {
                field: String::from("spec_name"),
            });
        }
        if global_max_outbound_per_sec == 0 {
            return Err(OscFeedbackError::InvalidPolicy {
                detail: String::from("全局每秒最大出站消息数必须大于 0"),
            });
        }
        if max_pending_queue == 0 {
            return Err(OscFeedbackError::InvalidPolicy {
                detail: String::from("待发送队列最大容量必须大于 0"),
            });
        }
        Ok(Self {
            spec_name: name,
            global_max_outbound_per_sec,
            max_pending_queue,
            mappings: BTreeMap::new(),
            address_index: BTreeMap::new(),
            parameter_index: BTreeMap::new(),
        })
    }

    pub fn spec_name(&self) -> &str {
        &self.spec_name
    }

    pub fn global_max_outbound_per_sec(&self) -> u32 {
        self.global_max_outbound_per_sec
    }

    pub fn max_pending_queue(&self) -> usize {
        self.max_pending_queue
    }

    pub fn mapping_count(&self) -> usize {
        self.mappings.len()
    }

    pub fn add_mapping(&mut self, mapping: OscFeedbackMapping) -> Result<(), OscFeedbackError> {
        mapping.validate()?;
        if self.mappings.contains_key(&mapping.mapping_id) {
            return Err(OscFeedbackError::DuplicateMappingId {
                mapping_id: mapping.mapping_id,
            });
        }
        let addr_key = mapping.osc_address.as_str().to_string();
        if self.address_index.contains_key(&addr_key) {
            return Err(OscFeedbackError::DuplicateOscAddress { address: addr_key });
        }
        if self.parameter_index.contains_key(&mapping.parameter_id) {
            return Err(OscFeedbackError::DuplicateTargetParameter {
                parameter_id: mapping.parameter_id,
            });
        }
        self.address_index
            .insert(addr_key, mapping.mapping_id.clone());
        self.parameter_index
            .insert(mapping.parameter_id.clone(), mapping.mapping_id.clone());
        self.mappings.insert(mapping.mapping_id.clone(), mapping);
        Ok(())
    }

    pub fn remove_mapping(
        &mut self,
        mapping_id: &str,
    ) -> Result<OscFeedbackMapping, OscFeedbackError> {
        let removed =
            self.mappings
                .remove(mapping_id)
                .ok_or_else(|| OscFeedbackError::MappingNotFound {
                    key: mapping_id.to_string(),
                })?;
        self.address_index.remove(removed.osc_address.as_str());
        self.parameter_index.remove(&removed.parameter_id);
        Ok(removed)
    }

    pub fn get_by_id(&self, mapping_id: &str) -> Option<&OscFeedbackMapping> {
        self.mappings.get(mapping_id)
    }

    pub fn get_by_address(&self, address: &str) -> Option<&OscFeedbackMapping> {
        let id = self.address_index.get(address)?;
        self.mappings.get(id)
    }

    pub fn get_by_parameter(&self, parameter_id: &str) -> Option<&OscFeedbackMapping> {
        let id = self.parameter_index.get(parameter_id)?;
        self.mappings.get(id)
    }

    pub fn mappings(&self) -> &BTreeMap<String, OscFeedbackMapping> {
        &self.mappings
    }

    pub fn validate(&self) -> Result<(), OscFeedbackError> {
        let mut seen_addrs = BTreeSet::new();
        let mut seen_params = BTreeSet::new();
        for mapping in self.mappings.values() {
            mapping.validate()?;
            if !seen_addrs.insert(mapping.osc_address.as_str().to_string()) {
                return Err(OscFeedbackError::DuplicateOscAddress {
                    address: mapping.osc_address.as_str().to_string(),
                });
            }
            if !seen_params.insert(mapping.parameter_id.clone()) {
                return Err(OscFeedbackError::DuplicateTargetParameter {
                    parameter_id: mapping.parameter_id.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        fnv1a_bytes(&mut hash, self.spec_name.as_bytes());
        fnv1a_u32(&mut hash, self.global_max_outbound_per_sec);
        fnv1a_u64(&mut hash, self.max_pending_queue as u64);
        for (id, m) in &self.mappings {
            fnv1a_bytes(&mut hash, id.as_bytes());
            fnv1a_bytes(&mut hash, m.osc_address.as_str().as_bytes());
            fnv1a_bytes(&mut hash, m.parameter_id.as_bytes());
            fnv1a_u8(&mut hash, direction_code(m.direction));
            fnv1a_u8(&mut hash, arg_type_code(m.arg_type));
            fnv1a_u64(&mut hash, m.range.min.to_bits());
            fnv1a_u64(&mut hash, m.range.max.to_bits());
            fnv1a_u64(&mut hash, m.range.default_value.to_bits());
            fnv1a_u8(&mut hash, if m.enabled { 1 } else { 0 });
            fnv1a_u64(&mut hash, m.sync_policy.throttle.min_interval_us);
            fnv1a_u64(&mut hash, m.sync_policy.debounce.settle_window_us);
            fnv1a_u64(&mut hash, m.sync_policy.debounce.max_hold_us);
            fnv1a_u64(&mut hash, m.sync_policy.deadband.abs_threshold.to_bits());
            fnv1a_u64(&mut hash, m.sync_policy.echo_guard.suppress_window_us);
            fnv1a_u8(&mut hash, m.sync_policy.priority);
        }
        hash
    }

    pub fn verify_fingerprint(&self, expected: u64) -> Result<(), OscFeedbackError> {
        let actual = self.compute_fingerprint();
        if actual != expected {
            return Err(OscFeedbackError::FingerprintMismatch { expected, actual });
        }
        Ok(())
    }
}

fn fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn fnv1a_u8(hash: &mut u64, value: u8) {
    fnv1a_bytes(hash, &[value]);
}

fn fnv1a_u32(hash: &mut u64, value: u32) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_u64(hash: &mut u64, value: u64) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn direction_code(direction: OscDirection) -> u8 {
    match direction {
        OscDirection::InboundOnly => 1,
        OscDirection::OutboundFeedbackOnly => 2,
        OscDirection::BiDirectional => 3,
    }
}

fn arg_type_code(arg_type: OscArgType) -> u8 {
    match arg_type {
        OscArgType::Float32 => 1,
        OscArgType::Int32 => 2,
        OscArgType::Bool => 3,
        OscArgType::Text => 4,
        OscArgType::Impulse => 5,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutboundOscMessage {
    pub mapping_id: String,
    pub address: OscAddress,
    pub value: OscValue,
    pub timestamp_us: u64,
    pub is_keepalive: bool,
    pub is_forced_resync: bool,
    pub priority: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InboundRouteResult {
    pub mapping_id: String,
    pub parameter_id: String,
    pub raw_parameter_value: f64,
    pub normalized_value: f64,
    pub text_value: Option<String>,
    pub echo_suppressed_until_us: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeferReason {
    ThrottleInterval,
    DebounceSettle,
    EchoGuardActive,
    GlobalRateLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuppressReason {
    MappingDisabled,
    DeadbandUnchanged,
    EchoGuardNoTrailing,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FeedbackDecision {
    EmitNow(OutboundOscMessage),
    Deferred {
        next_due_us: u64,
        reason: DeferReason,
    },
    Suppressed {
        reason: SuppressReason,
    },
}

#[derive(Debug, Clone, Default)]
struct MappingRuntimeState {
    last_inbound_us: Option<u64>,
    last_outbound_us: Option<u64>,
    last_emitted_value: Option<OscValue>,
    last_emitted_unit: Option<f64>,
    pending_value: Option<OscValue>,
    pending_unit: Option<f64>,
    pending_since_us: Option<u64>,
    last_change_us: Option<u64>,
    coalesced_count: u64,
    suppressed_echo_count: u64,
    suppressed_deadband_count: u64,
    touch_active: bool,
    touch_released_us: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackAuditReport {
    pub spec_name: String,
    pub fingerprint: u64,
    pub total_mappings: usize,
    pub enabled_mappings: usize,
    pub pending_queue_depth: usize,
    pub total_inbound_routed: u64,
    pub total_outbound_emitted: u64,
    pub total_keepalives_emitted: u64,
    pub total_coalesced: u64,
    pub total_echo_suppressed: u64,
    pub total_deadband_suppressed: u64,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct OscFeedbackRouter {
    spec: OscFeedbackMapSpec,
    states: BTreeMap<String, MappingRuntimeState>,
    last_clock_us: Option<u64>,
    outbound_window_start_us: u64,
    outbound_window_count: u32,
    total_inbound_routed: u64,
    total_outbound_emitted: u64,
    total_keepalives_emitted: u64,
}

impl OscFeedbackRouter {
    pub fn new(spec: OscFeedbackMapSpec) -> Result<Self, OscFeedbackError> {
        spec.validate()?;
        let mut states = BTreeMap::new();
        for id in spec.mappings.keys() {
            states.insert(id.clone(), MappingRuntimeState::default());
        }
        Ok(Self {
            spec,
            states,
            last_clock_us: None,
            outbound_window_start_us: 0,
            outbound_window_count: 0,
            total_inbound_routed: 0,
            total_outbound_emitted: 0,
            total_keepalives_emitted: 0,
        })
    }

    pub fn spec(&self) -> &OscFeedbackMapSpec {
        &self.spec
    }

    fn advance_clock(&mut self, now_us: u64) -> Result<(), OscFeedbackError> {
        if let Some(prev) = self.last_clock_us
            && now_us < prev
        {
            return Err(OscFeedbackError::NonMonotonicTimestamp {
                previous_us: prev,
                current_us: now_us,
            });
        }
        self.last_clock_us = Some(now_us);
        if now_us.saturating_sub(self.outbound_window_start_us) >= 1_000_000 {
            self.outbound_window_start_us = now_us;
            self.outbound_window_count = 0;
        }
        Ok(())
    }

    fn pending_count(&self) -> usize {
        self.states
            .values()
            .filter(|s| s.pending_value.is_some())
            .count()
    }

    fn echo_guard_until(mapping: &OscFeedbackMapping, state: &MappingRuntimeState) -> u64 {
        let mut until = 0_u64;
        if let Some(last_in) = state.last_inbound_us {
            until = until
                .max(last_in.saturating_add(mapping.sync_policy.echo_guard.suppress_window_us));
        }
        if state.touch_active {
            return u64::MAX;
        }
        if let Some(released_at) = state.touch_released_us {
            until = until.max(
                released_at.saturating_add(mapping.sync_policy.echo_guard.touch_release_hold_us),
            );
        }
        until
    }

    fn can_emit_global(&self) -> bool {
        self.outbound_window_count < self.spec.global_max_outbound_per_sec
    }

    fn record_global_emit(&mut self, now_us: u64, is_keepalive: bool) {
        if now_us.saturating_sub(self.outbound_window_start_us) >= 1_000_000 {
            self.outbound_window_start_us = now_us;
            self.outbound_window_count = 0;
        }
        self.outbound_window_count = self.outbound_window_count.saturating_add(1);
        self.total_outbound_emitted = self.total_outbound_emitted.saturating_add(1);
        if is_keepalive {
            self.total_keepalives_emitted = self.total_keepalives_emitted.saturating_add(1);
        }
    }

    pub fn set_touch_state(
        &mut self,
        mapping_id: &str,
        active: bool,
        now_us: u64,
    ) -> Result<(), OscFeedbackError> {
        self.advance_clock(now_us)?;
        let state =
            self.states
                .get_mut(mapping_id)
                .ok_or_else(|| OscFeedbackError::MappingNotFound {
                    key: mapping_id.to_string(),
                })?;
        if state.touch_active && !active {
            state.touch_released_us = Some(now_us);
        }
        state.touch_active = active;
        Ok(())
    }

    pub fn ingest_inbound(
        &mut self,
        address: &str,
        value: OscValue,
        now_us: u64,
    ) -> Result<InboundRouteResult, OscFeedbackError> {
        self.advance_clock(now_us)?;
        if !value.is_finite() {
            return Err(OscFeedbackError::NonFiniteValue {
                field: String::from("inbound_osc_value"),
            });
        }
        let mapping = self
            .spec
            .get_by_address(address)
            .ok_or_else(|| OscFeedbackError::MappingNotFound {
                key: address.to_string(),
            })?
            .clone();
        if !mapping.direction.allows_inbound() {
            return Err(OscFeedbackError::DirectionNotAllowed {
                mapping_id: mapping.mapping_id,
                direction: String::from(mapping.direction.label_zh()),
                operation: String::from("入站控制"),
            });
        }
        if value.arg_type() != mapping.arg_type {
            return Err(OscFeedbackError::ArgTypeMismatch {
                mapping_id: mapping.mapping_id,
                expected: String::from(mapping.arg_type.label_zh()),
                actual: String::from(value.arg_type().label_zh()),
            });
        }
        let (raw_parameter_value, normalized_value, text_value) = match &value {
            OscValue::Text(s) => (mapping.range.default_value, 0.0, Some(s.clone())),
            _ => {
                let unit = match value.as_numeric() {
                    Some(v) => v,
                    None => 0.0,
                };
                let raw = mapping.range.unit_to_raw(unit)?;
                (raw, unit.clamp(0.0, 1.0), None)
            }
        };
        let state = self.states.entry(mapping.mapping_id.clone()).or_default();
        state.last_inbound_us = Some(now_us);
        state.last_emitted_value = Some(value);
        state.last_emitted_unit = Some(normalized_value);
        let suppress_until =
            now_us.saturating_add(mapping.sync_policy.echo_guard.suppress_window_us);
        self.total_inbound_routed = self.total_inbound_routed.saturating_add(1);
        Ok(InboundRouteResult {
            mapping_id: mapping.mapping_id,
            parameter_id: mapping.parameter_id,
            raw_parameter_value,
            normalized_value,
            text_value,
            echo_suppressed_until_us: suppress_until,
        })
    }

    pub fn submit_parameter_feedback(
        &mut self,
        parameter_id: &str,
        raw_value: f64,
        now_us: u64,
    ) -> Result<FeedbackDecision, OscFeedbackError> {
        self.advance_clock(now_us)?;
        if !raw_value.is_finite() {
            return Err(OscFeedbackError::NonFiniteValue {
                field: String::from("raw_parameter_value"),
            });
        }
        let mapping = self
            .spec
            .get_by_parameter(parameter_id)
            .ok_or_else(|| OscFeedbackError::MappingNotFound {
                key: parameter_id.to_string(),
            })?
            .clone();
        if !mapping.enabled {
            return Ok(FeedbackDecision::Suppressed {
                reason: SuppressReason::MappingDisabled,
            });
        }
        if !mapping.direction.allows_outbound() {
            return Err(OscFeedbackError::DirectionNotAllowed {
                mapping_id: mapping.mapping_id,
                direction: String::from(mapping.direction.label_zh()),
                operation: String::from("出站反馈"),
            });
        }
        let unit = mapping.range.raw_to_unit(raw_value)?;
        let osc_value = match mapping.arg_type {
            OscArgType::Float32 => OscValue::Float(unit),
            OscArgType::Int32 => OscValue::Int(raw_value.round() as i32),
            OscArgType::Bool => OscValue::Bool(unit >= 0.5),
            OscArgType::Impulse => OscValue::Impulse,
            OscArgType::Text => OscValue::Text(format!("{raw_value:.3}")),
        };
        self.evaluate_outbound(mapping, osc_value, Some(unit), now_us)
    }

    pub fn submit_text_feedback(
        &mut self,
        parameter_id: &str,
        text: String,
        now_us: u64,
    ) -> Result<FeedbackDecision, OscFeedbackError> {
        self.advance_clock(now_us)?;
        let mapping = self
            .spec
            .get_by_parameter(parameter_id)
            .ok_or_else(|| OscFeedbackError::MappingNotFound {
                key: parameter_id.to_string(),
            })?
            .clone();
        if !mapping.enabled {
            return Ok(FeedbackDecision::Suppressed {
                reason: SuppressReason::MappingDisabled,
            });
        }
        if !mapping.direction.allows_outbound() {
            return Err(OscFeedbackError::DirectionNotAllowed {
                mapping_id: mapping.mapping_id,
                direction: String::from(mapping.direction.label_zh()),
                operation: String::from("出站反馈"),
            });
        }
        if mapping.arg_type != OscArgType::Text {
            return Err(OscFeedbackError::ArgTypeMismatch {
                mapping_id: mapping.mapping_id,
                expected: String::from(mapping.arg_type.label_zh()),
                actual: String::from(OscArgType::Text.label_zh()),
            });
        }
        self.evaluate_outbound(mapping, OscValue::Text(text), None, now_us)
    }

    fn evaluate_outbound(
        &mut self,
        mapping: OscFeedbackMapping,
        osc_value: OscValue,
        unit_opt: Option<f64>,
        now_us: u64,
    ) -> Result<FeedbackDecision, OscFeedbackError> {
        let already_pending = self
            .states
            .get(&mapping.mapping_id)
            .is_some_and(|s| s.pending_value.is_some());
        if !already_pending && self.pending_count() >= self.spec.max_pending_queue {
            return Err(OscFeedbackError::QueueCapacityExceeded {
                capacity: self.spec.max_pending_queue,
            });
        }
        let can_global = self.can_emit_global();
        let state = self.states.entry(mapping.mapping_id.clone()).or_default();
        if let (Some(prev_unit), Some(cand_unit)) = (state.last_emitted_unit, unit_opt)
            && mapping
                .sync_policy
                .deadband
                .should_suppress(prev_unit, cand_unit)
        {
            state.suppressed_deadband_count = state.suppressed_deadband_count.saturating_add(1);
            return Ok(FeedbackDecision::Suppressed {
                reason: SuppressReason::DeadbandUnchanged,
            });
        }
        if let (None, OscValue::Text(cand_text)) = (unit_opt, &osc_value)
            && let Some(OscValue::Text(prev_text)) = &state.last_emitted_value
            && prev_text == cand_text
        {
            state.suppressed_deadband_count = state.suppressed_deadband_count.saturating_add(1);
            return Ok(FeedbackDecision::Suppressed {
                reason: SuppressReason::DeadbandUnchanged,
            });
        }

        let guard_until = Self::echo_guard_until(&mapping, state);
        if now_us < guard_until {
            state.suppressed_echo_count = state.suppressed_echo_count.saturating_add(1);
            if mapping.sync_policy.throttle.trailing_edge_flush && !state.touch_active {
                state.pending_value = Some(osc_value);
                state.pending_unit = unit_opt;
                state.pending_since_us.get_or_insert(now_us);
                state.last_change_us = Some(now_us);
                return Ok(FeedbackDecision::Deferred {
                    next_due_us: guard_until,
                    reason: DeferReason::EchoGuardActive,
                });
            }
            return Ok(FeedbackDecision::Suppressed {
                reason: SuppressReason::EchoGuardNoTrailing,
            });
        }

        let settle_window = mapping.sync_policy.debounce.settle_window_us;
        if settle_window > 0 {
            let pending_since = *state.pending_since_us.get_or_insert(now_us);
            state.pending_value = Some(osc_value.clone());
            state.pending_unit = unit_opt;
            state.last_change_us = Some(now_us);
            state.coalesced_count = state.coalesced_count.saturating_add(1);
            let max_hold = mapping.sync_policy.debounce.max_hold_us;
            let hit_max_hold = max_hold > 0 && now_us.saturating_sub(pending_since) >= max_hold;
            if !hit_max_hold {
                return Ok(FeedbackDecision::Deferred {
                    next_due_us: now_us.saturating_add(settle_window),
                    reason: DeferReason::DebounceSettle,
                });
            }
        }

        let min_interval = mapping.sync_policy.throttle.min_interval_us;
        if min_interval > 0
            && let Some(last_out) = state.last_outbound_us
        {
            let elapsed = now_us.saturating_sub(last_out);
            if elapsed < min_interval {
                let next_due = last_out.saturating_add(min_interval);
                if mapping.sync_policy.throttle.trailing_edge_flush {
                    state.pending_value = Some(osc_value);
                    state.pending_unit = unit_opt;
                    state.pending_since_us.get_or_insert(now_us);
                    state.last_change_us = Some(now_us);
                    state.coalesced_count = state.coalesced_count.saturating_add(1);
                }
                return Ok(FeedbackDecision::Deferred {
                    next_due_us: next_due,
                    reason: DeferReason::ThrottleInterval,
                });
            }
        }

        if !can_global {
            state.pending_value = Some(osc_value);
            state.pending_unit = unit_opt;
            state.pending_since_us.get_or_insert(now_us);
            state.last_change_us = Some(now_us);
            return Ok(FeedbackDecision::Deferred {
                next_due_us: self.outbound_window_start_us.saturating_add(1_000_000),
                reason: DeferReason::GlobalRateLimit,
            });
        }

        state.last_outbound_us = Some(now_us);
        state.last_emitted_value = Some(osc_value.clone());
        state.last_emitted_unit = unit_opt;
        state.pending_value = None;
        state.pending_unit = None;
        state.pending_since_us = None;
        state.last_change_us = None;
        let msg = OutboundOscMessage {
            mapping_id: mapping.mapping_id,
            address: mapping.osc_address,
            value: osc_value,
            timestamp_us: now_us,
            is_keepalive: false,
            is_forced_resync: false,
            priority: mapping.sync_policy.priority,
        };
        self.record_global_emit(now_us, false);
        Ok(FeedbackDecision::EmitNow(msg))
    }

    pub fn tick(&mut self, now_us: u64) -> Result<Vec<OutboundOscMessage>, OscFeedbackError> {
        self.advance_clock(now_us)?;
        let mut candidates: Vec<(u8, String, bool)> = Vec::new();
        for (id, mapping) in &self.spec.mappings {
            if !mapping.enabled || !mapping.direction.allows_outbound() {
                continue;
            }
            let Some(state) = self.states.get(id) else {
                continue;
            };
            let guard_until = Self::echo_guard_until(mapping, state);
            if now_us < guard_until {
                continue;
            }
            if state.pending_value.is_some() {
                let debounce_ok = if mapping.sync_policy.debounce.settle_window_us > 0 {
                    let settled = state.last_change_us.is_some_and(|t| {
                        now_us.saturating_sub(t) >= mapping.sync_policy.debounce.settle_window_us
                    });
                    let max_held = mapping.sync_policy.debounce.max_hold_us > 0
                        && state.pending_since_us.is_some_and(|t| {
                            now_us.saturating_sub(t) >= mapping.sync_policy.debounce.max_hold_us
                        });
                    settled || max_held
                } else {
                    true
                };
                let throttle_ok = state.last_outbound_us.is_none_or(|t| {
                    now_us.saturating_sub(t) >= mapping.sync_policy.throttle.min_interval_us
                });
                if debounce_ok && throttle_ok {
                    candidates.push((mapping.sync_policy.priority, id.clone(), false));
                    continue;
                }
            }
            let keepalive = mapping.sync_policy.keepalive_interval_us;
            if keepalive > 0
                && state.last_emitted_value.is_some()
                && state
                    .last_outbound_us
                    .is_some_and(|t| now_us.saturating_sub(t) >= keepalive)
            {
                candidates.push((mapping.sync_policy.priority, id.clone(), true));
            }
        }
        candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        let mut emitted = Vec::new();
        for (_, id, is_keepalive) in candidates {
            if !self.can_emit_global() {
                break;
            }
            let Some(mapping) = self.spec.mappings.get(&id).cloned() else {
                continue;
            };
            let Some(state) = self.states.get_mut(&id) else {
                continue;
            };
            let value = if is_keepalive {
                match &state.last_emitted_value {
                    Some(v) => v.clone(),
                    None => continue,
                }
            } else {
                let Some(v) = state.pending_value.take() else {
                    continue;
                };
                let unit = state.pending_unit.take();
                state.pending_since_us = None;
                state.last_change_us = None;
                state.last_emitted_value = Some(v.clone());
                state.last_emitted_unit = unit;
                v
            };
            state.last_outbound_us = Some(now_us);
            emitted.push(OutboundOscMessage {
                mapping_id: mapping.mapping_id,
                address: mapping.osc_address,
                value,
                timestamp_us: now_us,
                is_keepalive,
                is_forced_resync: false,
                priority: mapping.sync_policy.priority,
            });
            self.record_global_emit(now_us, is_keepalive);
        }
        Ok(emitted)
    }

    pub fn force_resync_all(
        &mut self,
        now_us: u64,
    ) -> Result<Vec<OutboundOscMessage>, OscFeedbackError> {
        self.advance_clock(now_us)?;
        let mut ids: Vec<(u8, String)> = self
            .spec
            .mappings
            .values()
            .filter(|m| {
                m.enabled
                    && m.direction.allows_outbound()
                    && m.sync_policy.echo_guard.allow_forced_resync
            })
            .map(|m| (m.sync_policy.priority, m.mapping_id.clone()))
            .collect();
        ids.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        let mut emitted = Vec::new();
        for (_, id) in ids {
            let Some(mapping) = self.spec.mappings.get(&id).cloned() else {
                continue;
            };
            let Some(state) = self.states.get_mut(&id) else {
                continue;
            };
            let value = match state
                .pending_value
                .take()
                .or_else(|| state.last_emitted_value.clone())
            {
                Some(v) => v,
                None => continue,
            };
            state.pending_unit = None;
            state.pending_since_us = None;
            state.last_change_us = None;
            state.last_outbound_us = Some(now_us);
            state.last_emitted_value = Some(value.clone());
            emitted.push(OutboundOscMessage {
                mapping_id: mapping.mapping_id,
                address: mapping.osc_address,
                value,
                timestamp_us: now_us,
                is_keepalive: false,
                is_forced_resync: true,
                priority: mapping.sync_policy.priority,
            });
            self.record_global_emit(now_us, false);
        }
        Ok(emitted)
    }

    pub fn audit(&self) -> FeedbackAuditReport {
        let mut enabled_mappings = 0_usize;
        let mut total_coalesced = 0_u64;
        let mut total_echo_suppressed = 0_u64;
        let mut total_deadband_suppressed = 0_u64;
        let mut pending_queue_depth = 0_usize;
        let mut warnings_zh = Vec::new();

        for (id, mapping) in &self.spec.mappings {
            if mapping.enabled {
                enabled_mappings = enabled_mappings.saturating_add(1);
            }
            if let Some(state) = self.states.get(id) {
                total_coalesced = total_coalesced.saturating_add(state.coalesced_count);
                total_echo_suppressed =
                    total_echo_suppressed.saturating_add(state.suppressed_echo_count);
                total_deadband_suppressed =
                    total_deadband_suppressed.saturating_add(state.suppressed_deadband_count);
                if state.pending_value.is_some() {
                    pending_queue_depth = pending_queue_depth.saturating_add(1);
                }
            }
            if mapping.direction == OscDirection::BiDirectional
                && mapping.sync_policy.echo_guard.suppress_window_us == 0
            {
                warnings_zh.push(format!(
                    "双向映射 \"{id}\" 未配置回声抑制窗口，可能存在反馈震荡风险"
                ));
            }
        }
        if pending_queue_depth > self.spec.max_pending_queue / 2 {
            warnings_zh.push(format!(
                "待发送队列水位偏高：{pending_queue_depth}/{}",
                self.spec.max_pending_queue
            ));
        }

        FeedbackAuditReport {
            spec_name: self.spec.spec_name.clone(),
            fingerprint: self.spec.compute_fingerprint(),
            total_mappings: self.spec.mappings.len(),
            enabled_mappings,
            pending_queue_depth,
            total_inbound_routed: self.total_inbound_routed,
            total_outbound_emitted: self.total_outbound_emitted,
            total_keepalives_emitted: self.total_keepalives_emitted,
            total_coalesced,
            total_echo_suppressed,
            total_deadband_suppressed,
            warnings_zh,
        }
    }
}

#[cfg(test)]
mod tests;
