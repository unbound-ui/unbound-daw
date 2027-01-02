use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const SPEC_SCHEMA_VERSION: u32 = 1;
const MAX_OSC_ADDRESS_LEN: usize = 256;
const MAX_OSC_STRING_LEN: usize = 512;
const MAX_OSC_BLOB_BYTES: usize = 1024;
const MAX_OSC_ARGS_COUNT: usize = 16;
const MAX_BUNDLE_DEPTH: usize = 8;
const MAX_BUNDLE_ELEMENTS: usize = 64;
const DEFAULT_UDP_MTU_PAYLOAD_BYTES: usize = 1472;
const MIN_UDP_PAYLOAD_BYTES: usize = 256;
const MAX_FEEDBACK_ENDPOINTS: usize = 16;
const MAX_SUBSCRIPTIONS_PER_ENDPOINT: usize = 512;
const MAX_BINDINGS_COUNT: usize = 1024;
const MAX_PENDING_QUEUE_DEPTH: usize = 256;
const MAX_AUDIT_LOG_EVENTS: usize = 256;
const MAX_ECHO_ENTRIES_PER_ENDPOINT: usize = 256;
const DEFAULT_MIN_INTERVAL_US: u64 = 16_667;
const DEFAULT_METER_MIN_INTERVAL_US: u64 = 33_333;
const DEFAULT_CRITICAL_MIN_INTERVAL_US: u64 = 0;
const DEFAULT_ECHO_SUPPRESS_MS: u64 = 120;
const DEFAULT_FLOAT_DEADBAND: f32 = 0.001;
const DEFAULT_BURST_CAPACITY: u32 = 24;
const DEFAULT_REFILL_RATE_PER_SEC: u32 = 120;
const DEFAULT_MAX_BYTES_PER_SEC: usize = 65_536;
const DEFAULT_MAX_MESSAGES_PER_SEC: u32 = 240;
const DEFAULT_HEARTBEAT_INTERVAL_US: u64 = 1_000_000;
const DEFAULT_HEARTBEAT_TIMEOUT_US: u64 = 3_500_000;
const DEFAULT_DIVERGENCE_MARGIN: f32 = 0.05;
const MILLI_SCALE: u64 = 1000;
const MAX_TOKEN_CAP_MILLI: u64 = 10_000_000;
const MAX_SEQUENCE_WINDOW: u64 = 1024;

pub fn spec_schema_version() -> u32 {
    SPEC_SCHEMA_VERSION
}

pub fn max_osc_address_len() -> usize {
    MAX_OSC_ADDRESS_LEN
}

pub fn max_bundle_depth() -> usize {
    MAX_BUNDLE_DEPTH
}

pub fn default_udp_mtu_payload_bytes() -> usize {
    DEFAULT_UDP_MTU_PAYLOAD_BYTES
}

pub fn max_feedback_endpoints() -> usize {
    MAX_FEEDBACK_ENDPOINTS
}

pub fn max_subscriptions_per_endpoint() -> usize {
    MAX_SUBSCRIPTIONS_PER_ENDPOINT
}

pub fn max_audit_log_events() -> usize {
    MAX_AUDIT_LOG_EVENTS
}

pub fn default_echo_suppress_ms() -> u64 {
    DEFAULT_ECHO_SUPPRESS_MS
}

pub fn default_float_deadband() -> f32 {
    DEFAULT_FLOAT_DEADBAND
}

pub fn default_max_bytes_per_sec() -> usize {
    DEFAULT_MAX_BYTES_PER_SEC
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscFeedbackError {
    InvalidAddress(String),
    InvalidValue(String),
    TypeMismatch {
        address: String,
        required: String,
        actual: String,
    },
    PayloadTooLarge {
        actual_bytes: usize,
        limit_bytes: usize,
    },
    BundleDepthExceeded {
        depth: usize,
        limit: usize,
    },
    BundleElementLimitExceeded {
        count: usize,
        limit: usize,
    },
    EndpointNotFound(String),
    DuplicateEndpoint(String),
    EndpointCapacityExceeded {
        limit: usize,
    },
    BindingNotFound(String),
    DuplicateBinding(String),
    BindingCapacityExceeded {
        limit: usize,
    },
    SubscriptionLimitExceeded {
        endpoint_id: String,
        limit: usize,
    },
    SubscriptionNotFound {
        endpoint_id: String,
        filter_id: String,
    },
    ThrottlePolicyNotFound(String),
    InvalidParameter(String),
    RateLimitExhausted {
        endpoint_id: String,
        address: String,
    },
    BackpressureQueueFull {
        endpoint_id: String,
        depth: usize,
    },
    SequenceRegression {
        endpoint_id: String,
        address: String,
        incoming: u64,
        last_seen: u64,
    },
    InvalidStateTransition {
        endpoint_id: String,
        from: String,
        to: String,
    },
    CodecError(String),
}

impl fmt::Display for OscFeedbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAddress(addr) => {
                write!(f, "无效的 OSC 地址格式: {}", addr)
            }
            Self::InvalidValue(detail) => {
                write!(f, "无效的 OSC 参数值: {}", detail)
            }
            Self::TypeMismatch {
                address,
                required,
                actual,
            } => {
                write!(
                    f,
                    "地址 {} 的参数类型不匹配，要求 {}，实际为 {}",
                    address, required, actual
                )
            }
            Self::PayloadTooLarge {
                actual_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "OSC 数据包超出长度上限，实际 {} 字节，上限 {} 字节",
                    actual_bytes, limit_bytes
                )
            }
            Self::BundleDepthExceeded { depth, limit } => {
                write!(
                    f,
                    "OSC 消息束嵌套深度超出限制，当前 {} 层，上限 {} 层",
                    depth, limit
                )
            }
            Self::BundleElementLimitExceeded { count, limit } => {
                write!(
                    f,
                    "OSC 消息束元素数量超出限制，当前 {} 个，上限 {} 个",
                    count, limit
                )
            }
            Self::EndpointNotFound(id) => {
                write!(f, "未找到指定的反馈终端: {}", id)
            }
            Self::DuplicateEndpoint(id) => {
                write!(f, "反馈终端标识已存在: {}", id)
            }
            Self::EndpointCapacityExceeded { limit } => {
                write!(f, "反馈终端数量已达到上限 {} 个", limit)
            }
            Self::BindingNotFound(id) => {
                write!(f, "未找到指定的 TouchOSC 控件绑定: {}", id)
            }
            Self::DuplicateBinding(id) => {
                write!(f, "TouchOSC 控件绑定标识或地址已存在: {}", id)
            }
            Self::BindingCapacityExceeded { limit } => {
                write!(f, "TouchOSC 控件绑定数量已达到上限 {} 个", limit)
            }
            Self::SubscriptionLimitExceeded { endpoint_id, limit } => {
                write!(
                    f,
                    "终端 {} 的订阅规则数量已达到上限 {} 条",
                    endpoint_id, limit
                )
            }
            Self::SubscriptionNotFound {
                endpoint_id,
                filter_id,
            } => {
                write!(f, "终端 {} 未找到订阅规则: {}", endpoint_id, filter_id)
            }
            Self::ThrottlePolicyNotFound(id) => {
                write!(f, "未找到指定的节流策略: {}", id)
            }
            Self::InvalidParameter(detail) => {
                write!(f, "参数校验失败: {}", detail)
            }
            Self::RateLimitExhausted {
                endpoint_id,
                address,
            } => {
                write!(f, "终端 {} 在地址 {} 触发限频丢弃", endpoint_id, address)
            }
            Self::BackpressureQueueFull { endpoint_id, depth } => {
                write!(f, "终端 {} 的背压队列已满，当前深度 {}", endpoint_id, depth)
            }
            Self::SequenceRegression {
                endpoint_id,
                address,
                incoming,
                last_seen,
            } => {
                write!(
                    f,
                    "终端 {} 在地址 {} 发生序号回退，收到 {}，已记录 {}",
                    endpoint_id, address, incoming, last_seen
                )
            }
            Self::InvalidStateTransition {
                endpoint_id,
                from,
                to,
            } => {
                write!(
                    f,
                    "终端 {} 不允许从状态 {} 迁移到 {}",
                    endpoint_id, from, to
                )
            }
            Self::CodecError(detail) => {
                write!(f, "规范快照编解码失败: {}", detail)
            }
        }
    }
}

impl std::error::Error for OscFeedbackError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscTypeTag {
    Float,
    Int,
    Bool,
    String,
    Blob,
    Color,
    Impulse,
}

impl OscTypeTag {
    pub fn as_tag_char(self) -> char {
        match self {
            Self::Float => 'f',
            Self::Int => 'i',
            Self::Bool => 'T',
            Self::String => 's',
            Self::Blob => 'b',
            Self::Color => 'r',
            Self::Impulse => 'I',
        }
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Float => "浮点",
            Self::Int => "整数",
            Self::Bool => "布尔",
            Self::String => "文本",
            Self::Blob => "二进制",
            Self::Color => "颜色",
            Self::Impulse => "脉冲",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscValue {
    Float(f32),
    Int(i32),
    Bool(bool),
    String(String),
    Blob(Vec<u8>),
    ColorRgba { r: u8, g: u8, b: u8, a: u8 },
    Impulse,
}

impl OscValue {
    pub fn type_tag(&self) -> OscTypeTag {
        match self {
            Self::Float(_) => OscTypeTag::Float,
            Self::Int(_) => OscTypeTag::Int,
            Self::Bool(_) => OscTypeTag::Bool,
            Self::String(_) => OscTypeTag::String,
            Self::Blob(_) => OscTypeTag::Blob,
            Self::ColorRgba { .. } => OscTypeTag::Color,
            Self::Impulse => OscTypeTag::Impulse,
        }
    }

    pub fn is_valid(&self) -> bool {
        match self {
            Self::Float(v) => v.is_finite(),
            Self::Int(_) => true,
            Self::Bool(_) => true,
            Self::String(s) => s.len() <= MAX_OSC_STRING_LEN && !s.contains('\0'),
            Self::Blob(b) => b.len() <= MAX_OSC_BLOB_BYTES,
            Self::ColorRgba { .. } => true,
            Self::Impulse => true,
        }
    }

    pub fn estimated_bytes(&self) -> usize {
        match self {
            Self::Float(_) => 4,
            Self::Int(_) => 4,
            Self::Bool(_) => 0,
            Self::String(s) => align_to_four(s.len() + 1),
            Self::Blob(b) => 4 + align_to_four(b.len()),
            Self::ColorRgba { .. } => 4,
            Self::Impulse => 0,
        }
    }

    pub fn within_deadband(&self, other: &Self, epsilon: f32) -> bool {
        let eps = if epsilon.is_finite() && epsilon >= 0.0 {
            epsilon
        } else {
            0.0
        };
        match (self, other) {
            (Self::Float(a), Self::Float(b)) => (a - b).abs() <= eps,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::String(a), Self::String(b)) => a == b,
            (Self::Blob(a), Self::Blob(b)) => a == b,
            (
                Self::ColorRgba {
                    r: r1,
                    g: g1,
                    b: b1,
                    a: a1,
                },
                Self::ColorRgba {
                    r: r2,
                    g: g2,
                    b: b2,
                    a: a2,
                },
            ) => r1 == r2 && g1 == g2 && b1 == b2 && a1 == a2,
            (Self::Impulse, Self::Impulse) => false,
            _ => false,
        }
    }

    pub fn as_numeric_f32(&self) -> Option<f32> {
        match self {
            Self::Float(v) if v.is_finite() => Some(*v),
            Self::Int(v) => Some(*v as f32),
            Self::Bool(true) => Some(1.0),
            Self::Bool(false) => Some(0.0),
            _ => None,
        }
    }

    pub fn sanitize_non_finite(self) -> Self {
        match self {
            Self::Float(v) if !v.is_finite() => Self::Float(0.0),
            other => other,
        }
    }
}

fn align_to_four(len: usize) -> usize {
    let rem = len % 4;
    if rem == 0 { len } else { len + (4 - rem) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscNamespace {
    Transport,
    Setlist,
    Mixer,
    Channel,
    Meter,
    PluginParam,
    Redundancy,
    System,
    Custom,
}

impl OscNamespace {
    pub fn from_address(address: &str) -> Self {
        if address.starts_with("/transport/") || address == "/transport" {
            Self::Transport
        } else if address.starts_with("/setlist/") || address == "/setlist" {
            Self::Setlist
        } else if address.starts_with("/mixer/") || address == "/mixer" {
            Self::Mixer
        } else if address.starts_with("/ch/") || address.starts_with("/channel/") {
            Self::Channel
        } else if address.starts_with("/meter/") || address.starts_with("/vu/") {
            Self::Meter
        } else if address.starts_with("/fx/") || address.starts_with("/plugin/") {
            Self::PluginParam
        } else if address.starts_with("/redundancy/") || address.starts_with("/watchdog/") {
            Self::Redundancy
        } else if address.starts_with("/sys/") || address.starts_with("/system/") {
            Self::System
        } else {
            Self::Custom
        }
    }

    pub fn default_priority(self) -> FeedbackPriority {
        match self {
            Self::Transport | Self::Redundancy => FeedbackPriority::Critical,
            Self::Setlist | Self::Mixer | Self::Channel => FeedbackPriority::High,
            Self::PluginParam | Self::System | Self::Custom => FeedbackPriority::Normal,
            Self::Meter => FeedbackPriority::Low,
        }
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Transport => "走带控制",
            Self::Setlist => "演出曲目表",
            Self::Mixer => "调音台",
            Self::Channel => "通道条",
            Self::Meter => "电平表",
            Self::PluginParam => "插件参数",
            Self::Redundancy => "冗余热备",
            Self::System => "系统状态",
            Self::Custom => "自定义",
        }
    }
}

pub fn validate_osc_address(address: &str) -> Result<(), OscFeedbackError> {
    if address.is_empty() {
        return Err(OscFeedbackError::InvalidAddress("地址不能为空".to_string()));
    }
    if address.len() > MAX_OSC_ADDRESS_LEN {
        return Err(OscFeedbackError::InvalidAddress(format!(
            "地址长度超过上限 {} 字节",
            MAX_OSC_ADDRESS_LEN
        )));
    }
    if !address.starts_with('/') {
        return Err(OscFeedbackError::InvalidAddress(format!(
            "地址必须以斜杠开头: {}",
            address
        )));
    }
    if address.len() > 1 && address.ends_with('/') {
        return Err(OscFeedbackError::InvalidAddress(format!(
            "地址不能以多余斜杠结尾: {}",
            address
        )));
    }
    let mut prev_slash = false;
    for ch in address.chars() {
        if ch.is_control() || ch == ' ' || ch == '#' || ch == ',' || ch == '{' || ch == '}' {
            return Err(OscFeedbackError::InvalidAddress(format!(
                "地址包含非法字符 '{}': {}",
                ch, address
            )));
        }
        if ch == '/' {
            if prev_slash {
                return Err(OscFeedbackError::InvalidAddress(format!(
                    "地址包含连续斜杠: {}",
                    address
                )));
            }
            prev_slash = true;
        } else {
            prev_slash = false;
        }
    }
    Ok(())
}

pub fn validate_osc_value(address: &str, value: &OscValue) -> Result<(), OscFeedbackError> {
    match value {
        OscValue::Float(v) if !v.is_finite() => Err(OscFeedbackError::InvalidValue(format!(
            "地址 {} 收到非有限浮点数",
            address
        ))),
        OscValue::String(s) if s.len() > MAX_OSC_STRING_LEN => Err(OscFeedbackError::InvalidValue(
            format!("地址 {} 文本长度超过 {} 字节", address, MAX_OSC_STRING_LEN),
        )),
        OscValue::String(s) if s.contains('\0') => Err(OscFeedbackError::InvalidValue(format!(
            "地址 {} 文本包含空字符",
            address
        ))),
        OscValue::Blob(b) if b.len() > MAX_OSC_BLOB_BYTES => {
            Err(OscFeedbackError::InvalidValue(format!(
                "地址 {} 二进制载荷超过 {} 字节",
                address, MAX_OSC_BLOB_BYTES
            )))
        }
        _ => Ok(()),
    }
}

pub fn match_osc_pattern(pattern: &str, address: &str) -> bool {
    let p_bytes = pattern.as_bytes();
    let a_bytes = address.as_bytes();
    let mut p_idx = 0usize;
    let mut a_idx = 0usize;
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while a_idx < a_bytes.len() {
        if p_idx < p_bytes.len() && (p_bytes[p_idx] == b'?' || p_bytes[p_idx] == a_bytes[a_idx]) {
            p_idx += 1;
            a_idx += 1;
        } else if p_idx < p_bytes.len() && p_bytes[p_idx] == b'*' {
            star_idx = Some(p_idx);
            match_idx = a_idx;
            p_idx += 1;
        } else if let Some(s_idx) = star_idx {
            p_idx = s_idx + 1;
            match_idx += 1;
            a_idx = match_idx;
        } else {
            return false;
        }
    }

    while p_idx < p_bytes.len() && p_bytes[p_idx] == b'*' {
        p_idx += 1;
    }

    p_idx == p_bytes.len()
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscMessage {
    pub address: String,
    pub args: Vec<OscValue>,
    pub timestamp_us: u64,
    pub sequence: u64,
    pub source_endpoint: Option<String>,
}

impl OscMessage {
    pub fn new(address: impl Into<String>, args: Vec<OscValue>, timestamp_us: u64) -> Self {
        Self {
            address: address.into(),
            args,
            timestamp_us,
            sequence: 0,
            source_endpoint: None,
        }
    }

    pub fn with_sequence(mut self, sequence: u64) -> Self {
        self.sequence = sequence;
        self
    }

    pub fn with_source(mut self, endpoint_id: impl Into<String>) -> Self {
        self.source_endpoint = Some(endpoint_id.into());
        self
    }

    pub fn namespace(&self) -> OscNamespace {
        OscNamespace::from_address(&self.address)
    }

    pub fn estimated_bytes(&self) -> usize {
        let addr_bytes = align_to_four(self.address.len() + 1);
        let tags_bytes = align_to_four(1 + self.args.len() + 1);
        let arg_bytes: usize = self.args.iter().map(OscValue::estimated_bytes).sum();
        addr_bytes + tags_bytes + arg_bytes
    }

    pub fn validate(&self, max_bytes: usize) -> Result<(), OscFeedbackError> {
        validate_osc_address(&self.address)?;
        if self.args.len() > MAX_OSC_ARGS_COUNT {
            return Err(OscFeedbackError::InvalidValue(format!(
                "地址 {} 参数数量 {} 超过上限 {}",
                self.address,
                self.args.len(),
                MAX_OSC_ARGS_COUNT
            )));
        }
        for arg in &self.args {
            validate_osc_value(&self.address, arg)?;
        }
        let size = self.estimated_bytes();
        if size > max_bytes {
            return Err(OscFeedbackError::PayloadTooLarge {
                actual_bytes: size,
                limit_bytes: max_bytes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscBundleElement {
    Message(OscMessage),
    Bundle(OscBundle),
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscBundle {
    pub timetag_us: u64,
    pub elements: Vec<OscBundleElement>,
}

impl OscBundle {
    pub fn new(timetag_us: u64, elements: Vec<OscBundleElement>) -> Self {
        Self {
            timetag_us,
            elements,
        }
    }

    pub fn estimated_bytes(&self) -> usize {
        let header = 16usize;
        let body: usize = self
            .elements
            .iter()
            .map(|el| match el {
                OscBundleElement::Message(m) => 4 + m.estimated_bytes(),
                OscBundleElement::Bundle(b) => 4 + b.estimated_bytes(),
            })
            .sum();
        header + body
    }

    pub fn validate(&self, max_bytes: usize) -> Result<(), OscFeedbackError> {
        self.validate_depth(1, max_bytes)?;
        let total = self.estimated_bytes();
        if total > max_bytes {
            return Err(OscFeedbackError::PayloadTooLarge {
                actual_bytes: total,
                limit_bytes: max_bytes,
            });
        }
        Ok(())
    }

    fn validate_depth(&self, depth: usize, max_bytes: usize) -> Result<(), OscFeedbackError> {
        if depth > MAX_BUNDLE_DEPTH {
            return Err(OscFeedbackError::BundleDepthExceeded {
                depth,
                limit: MAX_BUNDLE_DEPTH,
            });
        }
        if self.elements.len() > MAX_BUNDLE_ELEMENTS {
            return Err(OscFeedbackError::BundleElementLimitExceeded {
                count: self.elements.len(),
                limit: MAX_BUNDLE_ELEMENTS,
            });
        }
        for el in &self.elements {
            match el {
                OscBundleElement::Message(msg) => msg.validate(max_bytes)?,
                OscBundleElement::Bundle(nested) => nested.validate_depth(depth + 1, max_bytes)?,
            }
        }
        Ok(())
    }

    pub fn flatten_messages(&self) -> Vec<&OscMessage> {
        let mut out = Vec::new();
        self.collect_messages(&mut out);
        out
    }

    fn collect_messages<'a>(&'a self, out: &mut Vec<&'a OscMessage>) {
        for el in &self.elements {
            match el {
                OscBundleElement::Message(m) => out.push(m),
                OscBundleElement::Bundle(b) => b.collect_messages(out),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeedbackPriority {
    Low = 0,
    Normal = 1,
    High = 2,
    Critical = 3,
}

impl FeedbackPriority {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Low => "低优先级",
            Self::Normal => "普通",
            Self::High => "高优先级",
            Self::Critical => "紧急",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalesceMode {
    DropNewest,
    KeepLatest,
    AccumulateMax,
    KeepAllCritical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThrottlePolicy {
    pub policy_id: String,
    pub min_interval_us: u64,
    pub max_rate_hz: u32,
    pub burst_capacity: u32,
    pub refill_rate_per_sec: u32,
    pub deadband_float: f32,
    pub coalesce_mode: CoalesceMode,
    pub max_pending_per_address: usize,
    pub allow_burst_for_critical: bool,
}

impl ThrottlePolicy {
    pub fn default_control() -> Self {
        Self {
            policy_id: "control_default".to_string(),
            min_interval_us: DEFAULT_MIN_INTERVAL_US,
            max_rate_hz: 60,
            burst_capacity: DEFAULT_BURST_CAPACITY,
            refill_rate_per_sec: DEFAULT_REFILL_RATE_PER_SEC,
            deadband_float: DEFAULT_FLOAT_DEADBAND,
            coalesce_mode: CoalesceMode::KeepLatest,
            max_pending_per_address: 4,
            allow_burst_for_critical: true,
        }
    }

    pub fn default_meter() -> Self {
        Self {
            policy_id: "meter_default".to_string(),
            min_interval_us: DEFAULT_METER_MIN_INTERVAL_US,
            max_rate_hz: 30,
            burst_capacity: 12,
            refill_rate_per_sec: 45,
            deadband_float: 0.005,
            coalesce_mode: CoalesceMode::AccumulateMax,
            max_pending_per_address: 2,
            allow_burst_for_critical: false,
        }
    }

    pub fn default_critical() -> Self {
        Self {
            policy_id: "critical_default".to_string(),
            min_interval_us: DEFAULT_CRITICAL_MIN_INTERVAL_US,
            max_rate_hz: 240,
            burst_capacity: 48,
            refill_rate_per_sec: 240,
            deadband_float: 0.0,
            coalesce_mode: CoalesceMode::KeepAllCritical,
            max_pending_per_address: 8,
            allow_burst_for_critical: true,
        }
    }

    pub fn validate(&self) -> Result<(), OscFeedbackError> {
        if self.policy_id.trim().is_empty() {
            return Err(OscFeedbackError::InvalidParameter(
                "节流策略标识不能为空".to_string(),
            ));
        }
        if self.max_rate_hz == 0 {
            return Err(OscFeedbackError::InvalidParameter(
                "最大反馈频率必须大于 0".to_string(),
            ));
        }
        if self.burst_capacity == 0 {
            return Err(OscFeedbackError::InvalidParameter(
                "令牌桶突发容量必须大于 0".to_string(),
            ));
        }
        if !self.deadband_float.is_finite() || self.deadband_float < 0.0 {
            return Err(OscFeedbackError::InvalidParameter(
                "浮点死区阈值必须为非负有限数".to_string(),
            ));
        }
        if self.max_pending_per_address == 0 {
            return Err(OscFeedbackError::InvalidParameter(
                "单地址挂起上限必须大于 0".to_string(),
            ));
        }
        Ok(())
    }

    pub fn effective_min_interval_us(&self) -> u64 {
        let rate_interval = 1_000_000u64 / u64::from(self.max_rate_hz.max(1));
        self.min_interval_us.max(rate_interval)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchOscControlKind {
    Fader,
    Rotary,
    Button,
    Toggle,
    MultiToggle,
    XyPad,
    Label,
    Led,
    MeterBar,
    Encoder,
    TabSelector,
}

impl TouchOscControlKind {
    pub fn default_tag(self) -> OscTypeTag {
        match self {
            Self::Fader | Self::Rotary | Self::XyPad | Self::MeterBar | Self::Encoder => {
                OscTypeTag::Float
            }
            Self::Button | Self::Toggle | Self::MultiToggle | Self::Led => OscTypeTag::Bool,
            Self::Label => OscTypeTag::String,
            Self::TabSelector => OscTypeTag::Int,
        }
    }

    pub fn is_read_only_display(self) -> bool {
        matches!(self, Self::Label | Self::Led | Self::MeterBar)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchOscColorToken {
    Accent,
    Danger,
    Warning,
    Success,
    Neutral,
    MeterNormal,
    MeterPeak,
    MeterClip,
    Muted,
    Solo,
    Armed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TouchOscBindingSpec {
    pub binding_id: String,
    pub control_kind: TouchOscControlKind,
    pub osc_address: String,
    pub value_tag: OscTypeTag,
    pub value_min: f32,
    pub value_max: f32,
    pub deadband: f32,
    pub invert: bool,
    pub feedback_enabled: bool,
    pub echo_suppress_ms: u64,
    pub priority: FeedbackPriority,
    pub label_zh: String,
    pub color_token: TouchOscColorToken,
    pub throttle_policy_id: String,
    pub bidirectional: bool,
}

impl TouchOscBindingSpec {
    pub fn validate(&self) -> Result<(), OscFeedbackError> {
        if self.binding_id.trim().is_empty() {
            return Err(OscFeedbackError::InvalidParameter(
                "控件绑定标识不能为空".to_string(),
            ));
        }
        validate_osc_address(&self.osc_address)?;
        if !self.value_min.is_finite() || !self.value_max.is_finite() {
            return Err(OscFeedbackError::InvalidParameter(format!(
                "绑定 {} 的取值范围必须为有限数",
                self.binding_id
            )));
        }
        if self.value_min >= self.value_max {
            return Err(OscFeedbackError::InvalidParameter(format!(
                "绑定 {} 的最小值必须小于最大值",
                self.binding_id
            )));
        }
        if !self.deadband.is_finite() || self.deadband < 0.0 {
            return Err(OscFeedbackError::InvalidParameter(format!(
                "绑定 {} 的死区阈值必须为非负有限数",
                self.binding_id
            )));
        }
        if self.bidirectional && self.control_kind.is_read_only_display() {
            return Err(OscFeedbackError::InvalidParameter(format!(
                "只读显示控件绑定 {} 不能开启双向写入",
                self.binding_id
            )));
        }
        if self.throttle_policy_id.trim().is_empty() {
            return Err(OscFeedbackError::InvalidParameter(format!(
                "绑定 {} 必须指定有效的节流策略标识",
                self.binding_id
            )));
        }
        Ok(())
    }

    pub fn normalize_to_unit(&self, raw: f32) -> Result<f32, OscFeedbackError> {
        if !raw.is_finite() {
            return Err(OscFeedbackError::InvalidValue(format!(
                "绑定 {} 归一化输入非有限浮点数",
                self.binding_id
            )));
        }
        let span = self.value_max - self.value_min;
        let clamped = raw.clamp(self.value_min, self.value_max);
        let ratio = (clamped - self.value_min) / span;
        if self.invert {
            Ok(1.0 - ratio)
        } else {
            Ok(ratio)
        }
    }

    pub fn denormalize_from_unit(&self, unit: f32) -> Result<f32, OscFeedbackError> {
        if !unit.is_finite() {
            return Err(OscFeedbackError::InvalidValue(format!(
                "绑定 {} 反归一化输入非有限浮点数",
                self.binding_id
            )));
        }
        let clamped = unit.clamp(0.0, 1.0);
        let adjusted = if self.invert { 1.0 - clamped } else { clamped };
        Ok(self.value_min + adjusted * (self.value_max - self.value_min))
    }
}

#[derive(Debug, Clone, Default)]
pub struct TouchOscBindingRegistry {
    by_id: BTreeMap<String, TouchOscBindingSpec>,
    by_address: BTreeMap<String, String>,
}

impl TouchOscBindingRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, spec: TouchOscBindingSpec) -> Result<(), OscFeedbackError> {
        spec.validate()?;
        if self.by_id.len() >= MAX_BINDINGS_COUNT {
            return Err(OscFeedbackError::BindingCapacityExceeded {
                limit: MAX_BINDINGS_COUNT,
            });
        }
        if self.by_id.contains_key(&spec.binding_id) {
            return Err(OscFeedbackError::DuplicateBinding(spec.binding_id));
        }
        if self.by_address.contains_key(&spec.osc_address) {
            return Err(OscFeedbackError::DuplicateBinding(spec.osc_address));
        }
        self.by_address
            .insert(spec.osc_address.clone(), spec.binding_id.clone());
        self.by_id.insert(spec.binding_id.clone(), spec);
        Ok(())
    }

    pub fn unregister(
        &mut self,
        binding_id: &str,
    ) -> Result<TouchOscBindingSpec, OscFeedbackError> {
        let removed = self
            .by_id
            .remove(binding_id)
            .ok_or_else(|| OscFeedbackError::BindingNotFound(binding_id.to_string()))?;
        self.by_address.remove(&removed.osc_address);
        Ok(removed)
    }

    pub fn get_by_id(&self, binding_id: &str) -> Option<&TouchOscBindingSpec> {
        self.by_id.get(binding_id)
    }

    pub fn get_by_address(&self, address: &str) -> Option<&TouchOscBindingSpec> {
        let id = self.by_address.get(address)?;
        self.by_id.get(id)
    }

    pub fn list_by_namespace(&self, ns: OscNamespace) -> Vec<&TouchOscBindingSpec> {
        self.by_id
            .values()
            .filter(|b| OscNamespace::from_address(&b.osc_address) == ns)
            .collect()
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenBucketState {
    capacity_milli: u64,
    tokens_milli: u64,
    refill_per_sec_milli: u64,
    last_refill_us: u64,
}

impl TokenBucketState {
    pub fn new(capacity: u32, refill_per_sec: u32, now_us: u64) -> Self {
        let cap = (u64::from(capacity.max(1)) * MILLI_SCALE).min(MAX_TOKEN_CAP_MILLI);
        let rate = (u64::from(refill_per_sec.max(1)) * MILLI_SCALE).min(MAX_TOKEN_CAP_MILLI);
        Self {
            capacity_milli: cap,
            tokens_milli: cap,
            refill_per_sec_milli: rate,
            last_refill_us: now_us,
        }
    }

    pub fn refill(&mut self, now_us: u64) {
        if now_us <= self.last_refill_us {
            return;
        }
        let elapsed_us = now_us - self.last_refill_us;
        let added = elapsed_us
            .saturating_mul(self.refill_per_sec_milli)
            .saturating_div(1_000_000);
        if added > 0 {
            self.tokens_milli = self
                .tokens_milli
                .saturating_add(added)
                .min(self.capacity_milli);
            self.last_refill_us = now_us;
        }
    }

    pub fn try_consume(&mut self, cost_milli: u64, now_us: u64) -> bool {
        self.refill(now_us);
        if self.tokens_milli >= cost_milli {
            self.tokens_milli -= cost_milli;
            true
        } else {
            false
        }
    }

    pub fn available_tokens(&self) -> u32 {
        (self.tokens_milli / MILLI_SCALE) as u32
    }

    pub fn available_milli(&self) -> u64 {
        self.tokens_milli
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EchoGuardEntry {
    pub address: String,
    pub source_endpoint: String,
    pub value: OscValue,
    pub received_us: u64,
    pub suppress_until_us: u64,
    pub origin_revision: u64,
}

#[derive(Debug, Clone, Default)]
pub struct EchoSuppressionGuard {
    entries: BTreeMap<String, EchoGuardEntry>,
}

impl EchoSuppressionGuard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_inbound(
        &mut self,
        address: &str,
        source_endpoint: &str,
        value: &OscValue,
        now_us: u64,
        suppress_ms: u64,
        origin_revision: u64,
    ) {
        if self.entries.len() >= MAX_ECHO_ENTRIES_PER_ENDPOINT
            && !self.entries.contains_key(address)
        {
            self.evict_expired(now_us);
            if self.entries.len() >= MAX_ECHO_ENTRIES_PER_ENDPOINT
                && let Some(oldest_key) = self
                    .entries
                    .iter()
                    .min_by_key(|(_, v)| v.received_us)
                    .map(|(k, _)| k.clone())
            {
                self.entries.remove(&oldest_key);
            }
        }
        let suppress_until_us = now_us.saturating_add(suppress_ms.saturating_mul(1000));
        self.entries.insert(
            address.to_string(),
            EchoGuardEntry {
                address: address.to_string(),
                source_endpoint: source_endpoint.to_string(),
                value: value.clone(),
                received_us: now_us,
                suppress_until_us,
                origin_revision,
            },
        );
    }

    pub fn should_suppress_echo(
        &self,
        address: &str,
        target_endpoint: &str,
        candidate_value: &OscValue,
        now_us: u64,
        deadband: f32,
    ) -> bool {
        let Some(entry) = self.entries.get(address) else {
            return false;
        };
        if now_us >= entry.suppress_until_us {
            return false;
        }
        if entry.source_endpoint != target_endpoint {
            return false;
        }
        let divergence_eps = deadband.max(0.0) + DEFAULT_DIVERGENCE_MARGIN;
        entry.value.within_deadband(candidate_value, divergence_eps)
    }

    pub fn evict_expired(&mut self, now_us: u64) -> usize {
        let before = self.entries.len();
        self.entries.retain(|_, v| now_us < v.suppress_until_us);
        before.saturating_sub(self.entries.len())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalescedEntry {
    pub address: String,
    pub value: OscValue,
    pub priority: FeedbackPriority,
    pub first_queued_us: u64,
    pub last_updated_us: u64,
    pub coalesced_count: u32,
    pub sequence: u64,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateLimitDecision {
    EmitNow,
    Coalesced,
    DeferredByInterval,
    DroppedByBudget,
    SuppressedByDeadband,
    SuppressedByEcho,
    RejectedInvalid,
}

#[derive(Debug, Clone)]
struct AddressSendHistory {
    last_sent_us: u64,
    last_sent_value: OscValue,
}

#[derive(Debug, Clone)]
pub struct FeedbackThrottleEngine {
    policies: BTreeMap<String, ThrottlePolicy>,
    default_policy_id: String,
    last_sent: BTreeMap<String, AddressSendHistory>,
    pending: BTreeMap<String, CoalescedEntry>,
    token_bucket: TokenBucketState,
    max_queue_depth: usize,
}

impl FeedbackThrottleEngine {
    pub fn new(max_messages_per_sec: u32, burst_capacity: u32, now_us: u64) -> Self {
        let mut policies = BTreeMap::new();
        let control = ThrottlePolicy::default_control();
        let meter = ThrottlePolicy::default_meter();
        let critical = ThrottlePolicy::default_critical();
        policies.insert(control.policy_id.clone(), control);
        policies.insert(meter.policy_id.clone(), meter);
        policies.insert(critical.policy_id.clone(), critical);
        Self {
            policies,
            default_policy_id: "control_default".to_string(),
            last_sent: BTreeMap::new(),
            pending: BTreeMap::new(),
            token_bucket: TokenBucketState::new(burst_capacity, max_messages_per_sec, now_us),
            max_queue_depth: MAX_PENDING_QUEUE_DEPTH,
        }
    }

    pub fn register_policy(&mut self, policy: ThrottlePolicy) -> Result<(), OscFeedbackError> {
        policy.validate()?;
        self.policies.insert(policy.policy_id.clone(), policy);
        Ok(())
    }

    pub fn policy_for(
        &self,
        policy_id: Option<&str>,
        priority: FeedbackPriority,
    ) -> &ThrottlePolicy {
        if let Some(id) = policy_id
            && let Some(policy) = self.policies.get(id)
        {
            return policy;
        }
        let fallback_id = match priority {
            FeedbackPriority::Critical => "critical_default",
            FeedbackPriority::Low => "meter_default",
            FeedbackPriority::High | FeedbackPriority::Normal => self.default_policy_id.as_str(),
        };
        if let Some(policy) = self.policies.get(fallback_id) {
            policy
        } else {
            match self.policies.values().next() {
                Some(p) => p,
                None => unreachable_fallback_policy_static(),
            }
        }
    }

    pub fn evaluate_outbound(
        &mut self,
        address: &str,
        value: &OscValue,
        priority: FeedbackPriority,
        policy_id: Option<&str>,
        deadband_override: Option<f32>,
        sequence: u64,
        revision: u64,
        now_us: u64,
    ) -> RateLimitDecision {
        let policy = self.policy_for(policy_id, priority).clone();
        let deadband = deadband_override.unwrap_or(policy.deadband_float);

        if priority != FeedbackPriority::Critical
            && let Some(hist) = self.last_sent.get(address)
            && hist.last_sent_value.within_deadband(value, deadband)
        {
            return RateLimitDecision::SuppressedByDeadband;
        }

        let min_interval = policy.effective_min_interval_us();
        let interval_ok = match self.last_sent.get(address) {
            Some(hist) => now_us.saturating_sub(hist.last_sent_us) >= min_interval,
            None => true,
        };

        if !interval_ok && priority != FeedbackPriority::Critical {
            return self.enqueue_coalesced(
                address,
                value,
                priority,
                policy.coalesce_mode,
                sequence,
                revision,
                now_us,
            );
        }

        let cost_milli =
            if priority == FeedbackPriority::Critical && policy.allow_burst_for_critical {
                MILLI_SCALE / 2
            } else {
                MILLI_SCALE
            };

        if self.token_bucket.try_consume(cost_milli, now_us) {
            self.record_sent(address, value, sequence, now_us);
            self.pending.remove(address);
            RateLimitDecision::EmitNow
        } else if priority == FeedbackPriority::Critical {
            self.enqueue_coalesced(
                address,
                value,
                priority,
                CoalesceMode::KeepAllCritical,
                sequence,
                revision,
                now_us,
            )
        } else {
            let queued = self.enqueue_coalesced(
                address,
                value,
                priority,
                policy.coalesce_mode,
                sequence,
                revision,
                now_us,
            );
            if matches!(queued, RateLimitDecision::DroppedByBudget) {
                RateLimitDecision::DroppedByBudget
            } else {
                RateLimitDecision::DeferredByInterval
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn enqueue_coalesced(
        &mut self,
        address: &str,
        value: &OscValue,
        priority: FeedbackPriority,
        mode: CoalesceMode,
        sequence: u64,
        revision: u64,
        now_us: u64,
    ) -> RateLimitDecision {
        if let Some(existing) = self.pending.get_mut(address) {
            match mode {
                CoalesceMode::DropNewest => return RateLimitDecision::DroppedByBudget,
                CoalesceMode::KeepLatest | CoalesceMode::KeepAllCritical => {
                    existing.value = value.clone();
                    existing.priority = existing.priority.max(priority);
                    existing.last_updated_us = now_us;
                    existing.coalesced_count = existing.coalesced_count.saturating_add(1);
                    existing.sequence = sequence;
                    existing.revision = revision;
                }
                CoalesceMode::AccumulateMax => {
                    let keep_new = match (value.as_numeric_f32(), existing.value.as_numeric_f32()) {
                        (Some(nv), Some(ov)) => nv.abs() >= ov.abs(),
                        _ => true,
                    };
                    if keep_new {
                        existing.value = value.clone();
                    }
                    existing.last_updated_us = now_us;
                    existing.coalesced_count = existing.coalesced_count.saturating_add(1);
                    existing.sequence = sequence;
                    existing.revision = revision;
                }
            }
            return RateLimitDecision::Coalesced;
        }

        if self.pending.len() >= self.max_queue_depth {
            if priority == FeedbackPriority::Low {
                return RateLimitDecision::DroppedByBudget;
            }
            let evict_key = self
                .pending
                .iter()
                .filter(|(_, e)| e.priority < priority)
                .min_by_key(|(_, e)| (e.priority, e.first_queued_us))
                .map(|(k, _)| k.clone());
            match evict_key {
                Some(k) => {
                    self.pending.remove(&k);
                }
                None => return RateLimitDecision::DroppedByBudget,
            }
        }

        self.pending.insert(
            address.to_string(),
            CoalescedEntry {
                address: address.to_string(),
                value: value.clone(),
                priority,
                first_queued_us: now_us,
                last_updated_us: now_us,
                coalesced_count: 1,
                sequence,
                revision,
            },
        );
        RateLimitDecision::Coalesced
    }

    pub fn drain_ready(&mut self, now_us: u64, max_bytes: usize) -> Vec<OscMessage> {
        let mut keys: Vec<(FeedbackPriority, u64, String)> = self
            .pending
            .values()
            .map(|e| (e.priority, e.first_queued_us, e.address.clone()))
            .collect();
        keys.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });

        let mut emitted = Vec::new();
        let mut used_bytes = 0usize;

        for (_, _, addr) in keys {
            let Some(entry) = self.pending.get(&addr) else {
                continue;
            };
            let policy = self.policy_for(None, entry.priority);
            let min_interval = policy.effective_min_interval_us();
            let interval_ok = match self.last_sent.get(&addr) {
                Some(hist) => now_us.saturating_sub(hist.last_sent_us) >= min_interval,
                None => true,
            };
            if !interval_ok && entry.priority != FeedbackPriority::Critical {
                continue;
            }
            let msg = OscMessage::new(entry.address.clone(), vec![entry.value.clone()], now_us)
                .with_sequence(entry.sequence);
            let msg_bytes = msg.estimated_bytes();
            if used_bytes.saturating_add(msg_bytes) > max_bytes {
                continue;
            }
            if !self.token_bucket.try_consume(MILLI_SCALE, now_us) {
                break;
            }
            used_bytes = used_bytes.saturating_add(msg_bytes);
            let val = entry.value.clone();
            let seq = entry.sequence;
            self.pending.remove(&addr);
            self.record_sent(&addr, &val, seq, now_us);
            emitted.push(msg);
        }

        emitted
    }

    fn record_sent(&mut self, address: &str, value: &OscValue, _sequence: u64, now_us: u64) {
        self.last_sent.insert(
            address.to_string(),
            AddressSendHistory {
                last_sent_us: now_us,
                last_sent_value: value.clone(),
            },
        );
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn available_tokens(&self) -> u32 {
        self.token_bucket.available_tokens()
    }
}

fn unreachable_fallback_policy_static() -> &'static ThrottlePolicy {
    static FALLBACK: ThrottlePolicy = ThrottlePolicy {
        policy_id: String::new(),
        min_interval_us: DEFAULT_MIN_INTERVAL_US,
        max_rate_hz: 60,
        burst_capacity: DEFAULT_BURST_CAPACITY,
        refill_rate_per_sec: DEFAULT_REFILL_RATE_PER_SEC,
        deadband_float: DEFAULT_FLOAT_DEADBAND,
        coalesce_mode: CoalesceMode::KeepLatest,
        max_pending_per_address: 4,
        allow_burst_for_critical: true,
    };
    &FALLBACK
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointClientProfile {
    TouchOscMk2,
    TouchOscMk1,
    StandardOsc,
    StageMonitor,
}

impl EndpointClientProfile {
    pub fn display_zh(self) -> &'static str {
        match self {
            Self::TouchOscMk2 => "TouchOSC Mk2",
            Self::TouchOscMk1 => "TouchOSC Mk1",
            Self::StandardOsc => "标准 OSC 终端",
            Self::StageMonitor => "舞台监听副屏",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointStatus {
    Connecting,
    Active,
    Throttled,
    Degraded,
    HeartbeatMissed,
    Disconnected,
    Suspended,
}

impl EndpointStatus {
    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        match (self, next) {
            (Self::Connecting, Self::Active | Self::Disconnected | Self::Suspended) => true,
            (
                Self::Active,
                Self::Throttled
                | Self::Degraded
                | Self::HeartbeatMissed
                | Self::Disconnected
                | Self::Suspended,
            ) => true,
            (
                Self::Throttled,
                Self::Active | Self::Degraded | Self::HeartbeatMissed | Self::Disconnected,
            ) => true,
            (
                Self::Degraded,
                Self::Active | Self::HeartbeatMissed | Self::Disconnected | Self::Suspended,
            ) => true,
            (Self::HeartbeatMissed, Self::Active | Self::Disconnected | Self::Suspended) => true,
            (Self::Disconnected, Self::Connecting | Self::Active | Self::Suspended) => true,
            (Self::Suspended, Self::Connecting | Self::Active | Self::Disconnected) => true,
            _ => false,
        }
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Connecting => "连接中",
            Self::Active => "活跃",
            Self::Throttled => "节流中",
            Self::Degraded => "降级",
            Self::HeartbeatMissed => "心跳超时",
            Self::Disconnected => "已断开",
            Self::Suspended => "已挂起",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackEndpointSpec {
    pub endpoint_id: String,
    pub display_name: String,
    pub host_hint: String,
    pub send_port: u16,
    pub receive_port: u16,
    pub client_profile: EndpointClientProfile,
    pub max_bytes_per_sec: usize,
    pub max_messages_per_sec: u32,
    pub burst_capacity: u32,
    pub heartbeat_interval_us: u64,
    pub heartbeat_timeout_us: u64,
    pub bundle_enabled: bool,
    pub max_bundle_elements: usize,
    pub max_udp_payload_bytes: usize,
}

impl FeedbackEndpointSpec {
    pub fn touchosc_default(
        endpoint_id: impl Into<String>,
        display_name: impl Into<String>,
    ) -> Self {
        Self {
            endpoint_id: endpoint_id.into(),
            display_name: display_name.into(),
            host_hint: "192.168.1.50".to_string(),
            send_port: 9000,
            receive_port: 8000,
            client_profile: EndpointClientProfile::TouchOscMk2,
            max_bytes_per_sec: DEFAULT_MAX_BYTES_PER_SEC,
            max_messages_per_sec: DEFAULT_MAX_MESSAGES_PER_SEC,
            burst_capacity: DEFAULT_BURST_CAPACITY,
            heartbeat_interval_us: DEFAULT_HEARTBEAT_INTERVAL_US,
            heartbeat_timeout_us: DEFAULT_HEARTBEAT_TIMEOUT_US,
            bundle_enabled: true,
            max_bundle_elements: 16,
            max_udp_payload_bytes: DEFAULT_UDP_MTU_PAYLOAD_BYTES,
        }
    }

    pub fn validate(&self) -> Result<(), OscFeedbackError> {
        if self.endpoint_id.trim().is_empty() {
            return Err(OscFeedbackError::InvalidParameter(
                "终端标识不能为空".to_string(),
            ));
        }
        if self.send_port == 0 || self.receive_port == 0 {
            return Err(OscFeedbackError::InvalidParameter(format!(
                "终端 {} 的收发端口必须大于 0",
                self.endpoint_id
            )));
        }
        if self.max_bytes_per_sec < MIN_UDP_PAYLOAD_BYTES {
            return Err(OscFeedbackError::InvalidParameter(format!(
                "终端 {} 的字节带宽上限不能低于 {} 字节/秒",
                self.endpoint_id, MIN_UDP_PAYLOAD_BYTES
            )));
        }
        if self.max_messages_per_sec == 0 {
            return Err(OscFeedbackError::InvalidParameter(format!(
                "终端 {} 的消息速率上限必须大于 0",
                self.endpoint_id
            )));
        }
        if self.heartbeat_timeout_us <= self.heartbeat_interval_us {
            return Err(OscFeedbackError::InvalidParameter(format!(
                "终端 {} 的心跳超时必须大于心跳间隔",
                self.endpoint_id
            )));
        }
        if self.max_udp_payload_bytes < MIN_UDP_PAYLOAD_BYTES
            || self.max_udp_payload_bytes > DEFAULT_UDP_MTU_PAYLOAD_BYTES
        {
            return Err(OscFeedbackError::InvalidParameter(format!(
                "终端 {} 的 UDP 载荷上限必须在 {}..={} 字节之间",
                self.endpoint_id, MIN_UDP_PAYLOAD_BYTES, DEFAULT_UDP_MTU_PAYLOAD_BYTES
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionFilter {
    pub filter_id: String,
    pub address_pattern: String,
    pub namespace_filter: Option<OscNamespace>,
    pub min_priority: FeedbackPriority,
    pub enabled: bool,
}

impl SubscriptionFilter {
    pub fn matches(&self, address: &str, priority: FeedbackPriority) -> bool {
        if !self.enabled {
            return false;
        }
        if priority < self.min_priority {
            return false;
        }
        if let Some(ns) = self.namespace_filter
            && OscNamespace::from_address(address) != ns
        {
            return false;
        }
        match_osc_pattern(&self.address_pattern, address)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EndpointMetrics {
    pub inbound_received: u64,
    pub inbound_rejected: u64,
    pub outbound_emitted: u64,
    pub outbound_coalesced: u64,
    pub outbound_deferred: u64,
    pub outbound_dropped: u64,
    pub outbound_bytes_sent: u64,
    pub echo_suppressed: u64,
    pub deadband_suppressed: u64,
    pub stale_sequence_dropped: u64,
    pub bundles_emitted: u64,
    pub heartbeat_missed_count: u64,
    pub reconnect_count: u64,
    pub peak_queue_depth: usize,
}

#[derive(Debug, Clone)]
pub struct EndpointSession {
    pub spec: FeedbackEndpointSpec,
    pub status: EndpointStatus,
    pub subscriptions: BTreeMap<String, SubscriptionFilter>,
    pub throttle: FeedbackThrottleEngine,
    pub echo_guard: EchoSuppressionGuard,
    pub metrics: EndpointMetrics,
    pub last_heartbeat_us: u64,
    pub last_inbound_seq: BTreeMap<String, u64>,
    pub outbound_sequence: u64,
    pub synced_revision: u64,
}

impl EndpointSession {
    pub fn new(spec: FeedbackEndpointSpec, now_us: u64) -> Self {
        let throttle =
            FeedbackThrottleEngine::new(spec.max_messages_per_sec, spec.burst_capacity, now_us);
        Self {
            spec,
            status: EndpointStatus::Active,
            subscriptions: BTreeMap::new(),
            throttle,
            echo_guard: EchoSuppressionGuard::new(),
            metrics: EndpointMetrics::default(),
            last_heartbeat_us: now_us,
            last_inbound_seq: BTreeMap::new(),
            outbound_sequence: 0,
            synced_revision: 0,
        }
    }

    pub fn transition_status(&mut self, next: EndpointStatus) -> Result<(), OscFeedbackError> {
        if !self.status.can_transition_to(next) {
            return Err(OscFeedbackError::InvalidStateTransition {
                endpoint_id: self.spec.endpoint_id.clone(),
                from: self.status.display_zh().to_string(),
                to: next.display_zh().to_string(),
            });
        }
        if matches!(
            self.status,
            EndpointStatus::Disconnected | EndpointStatus::HeartbeatMissed
        ) && next == EndpointStatus::Active
        {
            self.metrics.reconnect_count = self.metrics.reconnect_count.saturating_add(1);
        }
        self.status = next;
        Ok(())
    }

    pub fn matches_subscription(&self, address: &str, priority: FeedbackPriority) -> bool {
        if self.subscriptions.is_empty() {
            return true;
        }
        self.subscriptions
            .values()
            .any(|sub| sub.matches(address, priority))
    }

    pub fn next_outbound_sequence(&mut self) -> u64 {
        self.outbound_sequence = self.outbound_sequence.saturating_add(1);
        self.outbound_sequence
    }

    pub fn is_active_for_delivery(&self) -> bool {
        matches!(
            self.status,
            EndpointStatus::Active | EndpointStatus::Throttled | EndpointStatus::Degraded
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuthoritativeParamState {
    pub address: String,
    pub value: OscValue,
    pub priority: FeedbackPriority,
    pub revision: u64,
    pub updated_us: u64,
    pub origin_endpoint: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncSnapshotMode {
    Full,
    CriticalOnly,
    DirtyDeltaOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncBatchPlan {
    pub endpoint_id: String,
    pub mode: SyncSnapshotMode,
    pub messages: Vec<OscMessage>,
    pub estimated_bytes: usize,
    pub remaining_count: usize,
    pub has_more: bool,
    pub snapshot_revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DispatchOutcome {
    pub endpoint_id: String,
    pub address: String,
    pub decision: RateLimitDecision,
    pub message: Option<OscMessage>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InboundOutcome {
    Accepted {
        address: String,
        value: OscValue,
        revision: u64,
        forwarded: Vec<DispatchOutcome>,
    },
    DroppedStaleSequence {
        address: String,
        incoming: u64,
        last_seen: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutboundPacketPlan {
    pub endpoint_id: String,
    pub messages: Vec<OscMessage>,
    pub bundle: Option<OscBundle>,
    pub estimated_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackAuditEvent {
    pub timestamp_us: u64,
    pub severity: AuditSeverity,
    pub endpoint_id: Option<String>,
    pub address: Option<String>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoordinatorTelemetrySnapshot {
    pub schema_version: u32,
    pub captured_at_us: u64,
    pub global_revision: u64,
    pub endpoint_count: usize,
    pub active_endpoint_count: usize,
    pub binding_count: usize,
    pub tracked_state_count: usize,
    pub total_inbound_received: u64,
    pub total_inbound_rejected: u64,
    pub total_outbound_emitted: u64,
    pub total_outbound_coalesced: u64,
    pub total_outbound_dropped: u64,
    pub total_outbound_bytes: u64,
    pub total_echo_suppressed: u64,
    pub total_deadband_suppressed: u64,
    pub total_stale_sequence_dropped: u64,
    pub total_pending_queue_depth: usize,
    pub max_endpoint_queue_depth: usize,
    pub audit_event_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackBudgetLimits {
    pub max_endpoints: usize,
    pub max_pending_queue_depth: usize,
    pub max_drop_ratio_permille: u32,
    pub max_outbound_bytes_total: u64,
}

impl Default for FeedbackBudgetLimits {
    fn default() -> Self {
        Self {
            max_endpoints: MAX_FEEDBACK_ENDPOINTS,
            max_pending_queue_depth: MAX_PENDING_QUEUE_DEPTH,
            max_drop_ratio_permille: 200,
            max_outbound_bytes_total: 10_485_760,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackBudgetReport {
    pub compliant: bool,
    pub drop_ratio_permille: u32,
    pub violations_zh: Vec<String>,
}

pub fn evaluate_budget_compliance(
    snapshot: &CoordinatorTelemetrySnapshot,
    limits: &FeedbackBudgetLimits,
) -> FeedbackBudgetReport {
    let mut violations = Vec::new();
    if snapshot.endpoint_count > limits.max_endpoints {
        violations.push(format!(
            "反馈终端数 {} 超过预算上限 {}",
            snapshot.endpoint_count, limits.max_endpoints
        ));
    }
    if snapshot.max_endpoint_queue_depth > limits.max_pending_queue_depth {
        violations.push(format!(
            "单终端峰值队列深度 {} 超过预算上限 {}",
            snapshot.max_endpoint_queue_depth, limits.max_pending_queue_depth
        ));
    }
    let denom = snapshot
        .total_outbound_emitted
        .saturating_add(snapshot.total_outbound_dropped);
    let drop_ratio_permille = if denom == 0 {
        0
    } else {
        ((snapshot.total_outbound_dropped.saturating_mul(1000)) / denom) as u32
    };
    if drop_ratio_permille > limits.max_drop_ratio_permille {
        violations.push(format!(
            "丢包率千分比 {}‰ 超过预算上限 {}‰",
            drop_ratio_permille, limits.max_drop_ratio_permille
        ));
    }
    if snapshot.total_outbound_bytes > limits.max_outbound_bytes_total {
        violations.push(format!(
            "累计发送字节数 {} 超过预算上限 {}",
            snapshot.total_outbound_bytes, limits.max_outbound_bytes_total
        ));
    }
    FeedbackBudgetReport {
        compliant: violations.is_empty(),
        drop_ratio_permille,
        violations_zh: violations,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalSummary {
    pub schema_version: u32,
    pub global_revision: u64,
    pub endpoint_count: usize,
    pub binding_count: usize,
    pub tracked_state_count: usize,
    pub endpoint_ids: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct BidirectionalFeedbackCoordinator {
    pub bindings: TouchOscBindingRegistry,
    endpoints: BTreeMap<String, EndpointSession>,
    authoritative_state: BTreeMap<String, AuthoritativeParamState>,
    global_revision: u64,
    audit_log: VecDeque<FeedbackAuditEvent>,
}

impl Default for BidirectionalFeedbackCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

impl BidirectionalFeedbackCoordinator {
    pub fn new() -> Self {
        Self {
            bindings: TouchOscBindingRegistry::new(),
            endpoints: BTreeMap::new(),
            authoritative_state: BTreeMap::new(),
            global_revision: 0,
            audit_log: VecDeque::new(),
        }
    }

    pub fn global_revision(&self) -> u64 {
        self.global_revision
    }

    pub fn endpoint_count(&self) -> usize {
        self.endpoints.len()
    }

    pub fn endpoint(&self, endpoint_id: &str) -> Option<&EndpointSession> {
        self.endpoints.get(endpoint_id)
    }

    pub fn authoritative_value(&self, address: &str) -> Option<&AuthoritativeParamState> {
        self.authoritative_state.get(address)
    }

    pub fn audit_log(&self) -> &VecDeque<FeedbackAuditEvent> {
        &self.audit_log
    }

    fn push_audit(
        &mut self,
        timestamp_us: u64,
        severity: AuditSeverity,
        endpoint_id: Option<&str>,
        address: Option<&str>,
        summary_zh: impl Into<String>,
    ) {
        if self.audit_log.len() >= MAX_AUDIT_LOG_EVENTS {
            self.audit_log.pop_front();
        }
        self.audit_log.push_back(FeedbackAuditEvent {
            timestamp_us,
            severity,
            endpoint_id: endpoint_id.map(str::to_string),
            address: address.map(str::to_string),
            summary_zh: summary_zh.into(),
        });
    }

    pub fn register_endpoint(
        &mut self,
        spec: FeedbackEndpointSpec,
        now_us: u64,
    ) -> Result<(), OscFeedbackError> {
        spec.validate()?;
        if self.endpoints.len() >= MAX_FEEDBACK_ENDPOINTS {
            return Err(OscFeedbackError::EndpointCapacityExceeded {
                limit: MAX_FEEDBACK_ENDPOINTS,
            });
        }
        if self.endpoints.contains_key(&spec.endpoint_id) {
            return Err(OscFeedbackError::DuplicateEndpoint(spec.endpoint_id));
        }
        let id = spec.endpoint_id.clone();
        self.endpoints
            .insert(id.clone(), EndpointSession::new(spec, now_us));
        self.push_audit(
            now_us,
            AuditSeverity::Info,
            Some(&id),
            None,
            format!("已注册反馈终端 {}", id),
        );
        Ok(())
    }

    pub fn unregister_endpoint(
        &mut self,
        endpoint_id: &str,
        now_us: u64,
    ) -> Result<EndpointSession, OscFeedbackError> {
        let session = self
            .endpoints
            .remove(endpoint_id)
            .ok_or_else(|| OscFeedbackError::EndpointNotFound(endpoint_id.to_string()))?;
        self.push_audit(
            now_us,
            AuditSeverity::Info,
            Some(endpoint_id),
            None,
            format!("已注销反馈终端 {}", endpoint_id),
        );
        Ok(session)
    }

    pub fn set_endpoint_status(
        &mut self,
        endpoint_id: &str,
        next: EndpointStatus,
        now_us: u64,
    ) -> Result<(), OscFeedbackError> {
        let session = self
            .endpoints
            .get_mut(endpoint_id)
            .ok_or_else(|| OscFeedbackError::EndpointNotFound(endpoint_id.to_string()))?;
        session.transition_status(next)?;
        self.push_audit(
            now_us,
            AuditSeverity::Info,
            Some(endpoint_id),
            None,
            format!("终端 {} 状态变更为 {}", endpoint_id, next.display_zh()),
        );
        Ok(())
    }

    pub fn subscribe(
        &mut self,
        endpoint_id: &str,
        filter: SubscriptionFilter,
    ) -> Result<(), OscFeedbackError> {
        if filter.filter_id.trim().is_empty() {
            return Err(OscFeedbackError::InvalidParameter(
                "订阅规则标识不能为空".to_string(),
            ));
        }
        if filter.address_pattern.trim().is_empty() || !filter.address_pattern.starts_with('/') {
            return Err(OscFeedbackError::InvalidAddress(filter.address_pattern));
        }
        let session = self
            .endpoints
            .get_mut(endpoint_id)
            .ok_or_else(|| OscFeedbackError::EndpointNotFound(endpoint_id.to_string()))?;
        if session.subscriptions.len() >= MAX_SUBSCRIPTIONS_PER_ENDPOINT
            && !session.subscriptions.contains_key(&filter.filter_id)
        {
            return Err(OscFeedbackError::SubscriptionLimitExceeded {
                endpoint_id: endpoint_id.to_string(),
                limit: MAX_SUBSCRIPTIONS_PER_ENDPOINT,
            });
        }
        session
            .subscriptions
            .insert(filter.filter_id.clone(), filter);
        Ok(())
    }

    pub fn unsubscribe(
        &mut self,
        endpoint_id: &str,
        filter_id: &str,
    ) -> Result<(), OscFeedbackError> {
        let session = self
            .endpoints
            .get_mut(endpoint_id)
            .ok_or_else(|| OscFeedbackError::EndpointNotFound(endpoint_id.to_string()))?;
        if session.subscriptions.remove(filter_id).is_none() {
            return Err(OscFeedbackError::SubscriptionNotFound {
                endpoint_id: endpoint_id.to_string(),
                filter_id: filter_id.to_string(),
            });
        }
        Ok(())
    }

    pub fn register_binding(&mut self, spec: TouchOscBindingSpec) -> Result<(), OscFeedbackError> {
        self.bindings.register(spec)
    }

    pub fn ingest_inbound(
        &mut self,
        endpoint_id: &str,
        msg: &OscMessage,
        now_us: u64,
    ) -> Result<InboundOutcome, OscFeedbackError> {
        let max_bytes = self
            .endpoints
            .get(endpoint_id)
            .ok_or_else(|| OscFeedbackError::EndpointNotFound(endpoint_id.to_string()))?
            .spec
            .max_udp_payload_bytes;

        if let Err(err) = msg.validate(max_bytes) {
            if let Some(session) = self.endpoints.get_mut(endpoint_id) {
                session.metrics.inbound_rejected =
                    session.metrics.inbound_rejected.saturating_add(1);
            }
            self.push_audit(
                now_us,
                AuditSeverity::Warning,
                Some(endpoint_id),
                Some(&msg.address),
                format!("入站消息校验失败: {}", err),
            );
            return Err(err);
        }

        let primary_val = msg
            .args
            .first()
            .cloned()
            .unwrap_or(OscValue::Impulse)
            .sanitize_non_finite();

        if let Some(binding) = self.bindings.get_by_address(&msg.address)
            && primary_val.type_tag() != binding.value_tag
        {
            if let Some(session) = self.endpoints.get_mut(endpoint_id) {
                session.metrics.inbound_rejected =
                    session.metrics.inbound_rejected.saturating_add(1);
            }
            return Err(OscFeedbackError::TypeMismatch {
                address: msg.address.clone(),
                required: binding.value_tag.display_zh().to_string(),
                actual: primary_val.type_tag().display_zh().to_string(),
            });
        }

        {
            let session = self
                .endpoints
                .get_mut(endpoint_id)
                .ok_or_else(|| OscFeedbackError::EndpointNotFound(endpoint_id.to_string()))?;
            session.metrics.inbound_received = session.metrics.inbound_received.saturating_add(1);
            session.last_heartbeat_us = now_us;

            if msg.sequence > 0
                && let Some(&last_seen) = session.last_inbound_seq.get(&msg.address)
                && msg.sequence <= last_seen
                && last_seen.saturating_sub(msg.sequence) < MAX_SEQUENCE_WINDOW
            {
                session.metrics.stale_sequence_dropped =
                    session.metrics.stale_sequence_dropped.saturating_add(1);
                return Ok(InboundOutcome::DroppedStaleSequence {
                    address: msg.address.clone(),
                    incoming: msg.sequence,
                    last_seen,
                });
            }
            if msg.sequence > 0 {
                session
                    .last_inbound_seq
                    .insert(msg.address.clone(), msg.sequence);
            }
        }

        let (priority, suppress_ms) = match self.bindings.get_by_address(&msg.address) {
            Some(b) => (b.priority, b.echo_suppress_ms),
            None => (
                OscNamespace::from_address(&msg.address).default_priority(),
                DEFAULT_ECHO_SUPPRESS_MS,
            ),
        };

        self.global_revision = self.global_revision.saturating_add(1);
        let revision = self.global_revision;

        self.authoritative_state.insert(
            msg.address.clone(),
            AuthoritativeParamState {
                address: msg.address.clone(),
                value: primary_val.clone(),
                priority,
                revision,
                updated_us: now_us,
                origin_endpoint: Some(endpoint_id.to_string()),
            },
        );

        if let Some(session) = self.endpoints.get_mut(endpoint_id) {
            session.echo_guard.record_inbound(
                &msg.address,
                endpoint_id,
                &primary_val,
                now_us,
                suppress_ms,
                revision,
            );
        }

        let forwarded =
            self.dispatch_state_change(&msg.address, &primary_val, priority, revision, now_us);

        Ok(InboundOutcome::Accepted {
            address: msg.address.clone(),
            value: primary_val,
            revision,
            forwarded,
        })
    }

    pub fn publish_daw_state(
        &mut self,
        address: &str,
        value: OscValue,
        priority_override: Option<FeedbackPriority>,
        now_us: u64,
    ) -> Result<Vec<DispatchOutcome>, OscFeedbackError> {
        validate_osc_address(address)?;
        let sanitized = value.sanitize_non_finite();
        validate_osc_value(address, &sanitized)?;

        let priority = priority_override.unwrap_or_else(|| {
            self.bindings
                .get_by_address(address)
                .map(|b| b.priority)
                .unwrap_or_else(|| OscNamespace::from_address(address).default_priority())
        });

        self.global_revision = self.global_revision.saturating_add(1);
        let revision = self.global_revision;

        self.authoritative_state.insert(
            address.to_string(),
            AuthoritativeParamState {
                address: address.to_string(),
                value: sanitized.clone(),
                priority,
                revision,
                updated_us: now_us,
                origin_endpoint: None,
            },
        );

        Ok(self.dispatch_state_change(address, &sanitized, priority, revision, now_us))
    }

    fn dispatch_state_change(
        &mut self,
        address: &str,
        value: &OscValue,
        priority: FeedbackPriority,
        revision: u64,
        now_us: u64,
    ) -> Vec<DispatchOutcome> {
        let binding_info = self
            .bindings
            .get_by_address(address)
            .map(|b| (b.feedback_enabled, b.deadband, b.throttle_policy_id.clone()));

        if let Some((false, _, _)) = binding_info {
            return Vec::new();
        }

        let deadband_override = binding_info.as_ref().map(|(_, d, _)| *d);
        let policy_id = binding_info.as_ref().map(|(_, _, p)| p.clone());

        let endpoint_ids: Vec<String> = self.endpoints.keys().cloned().collect();
        let mut outcomes = Vec::new();

        for ep_id in endpoint_ids {
            let Some(session) = self.endpoints.get_mut(&ep_id) else {
                continue;
            };
            if !session.is_active_for_delivery() {
                continue;
            }
            if !session.matches_subscription(address, priority) {
                continue;
            }

            let echo_db = deadband_override.unwrap_or(DEFAULT_FLOAT_DEADBAND);
            if session
                .echo_guard
                .should_suppress_echo(address, &ep_id, value, now_us, echo_db)
            {
                session.metrics.echo_suppressed = session.metrics.echo_suppressed.saturating_add(1);
                outcomes.push(DispatchOutcome {
                    endpoint_id: ep_id,
                    address: address.to_string(),
                    decision: RateLimitDecision::SuppressedByEcho,
                    message: None,
                });
                continue;
            }

            let seq = session.next_outbound_sequence();
            let decision = session.throttle.evaluate_outbound(
                address,
                value,
                priority,
                policy_id.as_deref(),
                deadband_override,
                seq,
                revision,
                now_us,
            );

            let q_depth = session.throttle.pending_count();
            if q_depth > session.metrics.peak_queue_depth {
                session.metrics.peak_queue_depth = q_depth;
            }

            let emitted_msg = match decision {
                RateLimitDecision::EmitNow => {
                    let msg = OscMessage::new(address.to_string(), vec![value.clone()], now_us)
                        .with_sequence(seq);
                    session.metrics.outbound_emitted =
                        session.metrics.outbound_emitted.saturating_add(1);
                    session.metrics.outbound_bytes_sent = session
                        .metrics
                        .outbound_bytes_sent
                        .saturating_add(msg.estimated_bytes() as u64);
                    session.synced_revision = revision;
                    Some(msg)
                }
                RateLimitDecision::Coalesced => {
                    session.metrics.outbound_coalesced =
                        session.metrics.outbound_coalesced.saturating_add(1);
                    None
                }
                RateLimitDecision::DeferredByInterval => {
                    session.metrics.outbound_deferred =
                        session.metrics.outbound_deferred.saturating_add(1);
                    None
                }
                RateLimitDecision::DroppedByBudget => {
                    session.metrics.outbound_dropped =
                        session.metrics.outbound_dropped.saturating_add(1);
                    None
                }
                RateLimitDecision::SuppressedByDeadband => {
                    session.metrics.deadband_suppressed =
                        session.metrics.deadband_suppressed.saturating_add(1);
                    None
                }
                RateLimitDecision::SuppressedByEcho => {
                    session.metrics.echo_suppressed =
                        session.metrics.echo_suppressed.saturating_add(1);
                    None
                }
                RateLimitDecision::RejectedInvalid => None,
            };

            outcomes.push(DispatchOutcome {
                endpoint_id: ep_id,
                address: address.to_string(),
                decision,
                message: emitted_msg,
            });
        }

        outcomes
    }

    pub fn flush_tick(&mut self, now_us: u64, max_total_bytes: usize) -> Vec<OutboundPacketPlan> {
        let endpoint_ids: Vec<String> = self.endpoints.keys().cloned().collect();
        let mut remaining_global = max_total_bytes;
        let mut plans = Vec::new();

        for ep_id in endpoint_ids {
            if remaining_global < MIN_UDP_PAYLOAD_BYTES {
                break;
            }
            let Some(session) = self.endpoints.get_mut(&ep_id) else {
                continue;
            };
            session.echo_guard.evict_expired(now_us);
            if !session.is_active_for_delivery() {
                continue;
            }
            let budget = remaining_global.min(session.spec.max_udp_payload_bytes);
            let msgs = session.throttle.drain_ready(now_us, budget);
            if msgs.is_empty() {
                continue;
            }

            let bundle = if session.spec.bundle_enabled && msgs.len() > 1 {
                let elements: Vec<OscBundleElement> = msgs
                    .iter()
                    .take(session.spec.max_bundle_elements)
                    .cloned()
                    .map(OscBundleElement::Message)
                    .collect();
                Some(OscBundle::new(now_us, elements))
            } else {
                None
            };

            let estimated_bytes = match &bundle {
                Some(b) => b.estimated_bytes(),
                None => msgs.iter().map(OscMessage::estimated_bytes).sum(),
            };

            session.metrics.outbound_emitted = session
                .metrics
                .outbound_emitted
                .saturating_add(msgs.len() as u64);
            session.metrics.outbound_bytes_sent = session
                .metrics
                .outbound_bytes_sent
                .saturating_add(estimated_bytes as u64);
            if bundle.is_some() {
                session.metrics.bundles_emitted = session.metrics.bundles_emitted.saturating_add(1);
            }

            remaining_global = remaining_global.saturating_sub(estimated_bytes);
            plans.push(OutboundPacketPlan {
                endpoint_id: ep_id,
                messages: msgs,
                bundle,
                estimated_bytes,
            });
        }

        plans
    }

    pub fn plan_state_sync(
        &mut self,
        endpoint_id: &str,
        mode: SyncSnapshotMode,
        max_bytes: usize,
        now_us: u64,
    ) -> Result<SyncBatchPlan, OscFeedbackError> {
        let session = self
            .endpoints
            .get_mut(endpoint_id)
            .ok_or_else(|| OscFeedbackError::EndpointNotFound(endpoint_id.to_string()))?;

        let cap_bytes = max_bytes.min(session.spec.max_udp_payload_bytes);
        let synced_rev = session.synced_revision;

        let mut candidates: Vec<&AuthoritativeParamState> = self
            .authoritative_state
            .values()
            .filter(|st| {
                if !session.matches_subscription(&st.address, st.priority) {
                    return false;
                }
                match mode {
                    SyncSnapshotMode::Full => true,
                    SyncSnapshotMode::CriticalOnly => st.priority == FeedbackPriority::Critical,
                    SyncSnapshotMode::DirtyDeltaOnly => st.revision > synced_rev,
                }
            })
            .collect();

        candidates.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| a.address.cmp(&b.address))
        });

        let mut messages = Vec::new();
        let mut used_bytes = 0usize;
        let mut max_included_rev = synced_rev;

        for st in &candidates {
            let msg = OscMessage::new(st.address.clone(), vec![st.value.clone()], now_us);
            let msg_bytes = msg.estimated_bytes();
            if used_bytes.saturating_add(msg_bytes) > cap_bytes {
                continue;
            }
            used_bytes = used_bytes.saturating_add(msg_bytes);
            let seq = session.next_outbound_sequence();
            messages.push(msg.with_sequence(seq));
            if st.revision > max_included_rev {
                max_included_rev = st.revision;
            }
        }

        let remaining_count = candidates.len().saturating_sub(messages.len());
        if remaining_count == 0 {
            session.synced_revision = self.global_revision;
        } else {
            session.synced_revision = max_included_rev;
        }

        Ok(SyncBatchPlan {
            endpoint_id: endpoint_id.to_string(),
            mode,
            messages,
            estimated_bytes: used_bytes,
            remaining_count,
            has_more: remaining_count > 0,
            snapshot_revision: self.global_revision,
        })
    }

    pub fn record_heartbeat(
        &mut self,
        endpoint_id: &str,
        now_us: u64,
    ) -> Result<(), OscFeedbackError> {
        let session = self
            .endpoints
            .get_mut(endpoint_id)
            .ok_or_else(|| OscFeedbackError::EndpointNotFound(endpoint_id.to_string()))?;
        session.last_heartbeat_us = now_us;
        if session.status == EndpointStatus::HeartbeatMissed {
            let _ = session.transition_status(EndpointStatus::Active);
            self.push_audit(
                now_us,
                AuditSeverity::Info,
                Some(endpoint_id),
                None,
                format!("终端 {} 心跳已恢复", endpoint_id),
            );
        }
        Ok(())
    }

    pub fn evaluate_heartbeats(&mut self, now_us: u64) -> Vec<String> {
        let mut timed_out = Vec::new();
        let ids: Vec<String> = self.endpoints.keys().cloned().collect();
        for id in ids {
            let Some(session) = self.endpoints.get_mut(&id) else {
                continue;
            };
            if matches!(
                session.status,
                EndpointStatus::Disconnected | EndpointStatus::Suspended
            ) {
                continue;
            }
            if now_us.saturating_sub(session.last_heartbeat_us) >= session.spec.heartbeat_timeout_us
            {
                if session.status != EndpointStatus::HeartbeatMissed {
                    let _ = session.transition_status(EndpointStatus::HeartbeatMissed);
                    session.metrics.heartbeat_missed_count =
                        session.metrics.heartbeat_missed_count.saturating_add(1);
                    timed_out.push(id.clone());
                    self.push_audit(
                        now_us,
                        AuditSeverity::Warning,
                        Some(&id),
                        None,
                        format!("终端 {} 心跳超时", id),
                    );
                }
            }
        }
        timed_out
    }

    pub fn build_telemetry_snapshot(&self, now_us: u64) -> CoordinatorTelemetrySnapshot {
        let mut snap = CoordinatorTelemetrySnapshot {
            schema_version: SPEC_SCHEMA_VERSION,
            captured_at_us: now_us,
            global_revision: self.global_revision,
            endpoint_count: self.endpoints.len(),
            active_endpoint_count: 0,
            binding_count: self.bindings.len(),
            tracked_state_count: self.authoritative_state.len(),
            total_inbound_received: 0,
            total_inbound_rejected: 0,
            total_outbound_emitted: 0,
            total_outbound_coalesced: 0,
            total_outbound_dropped: 0,
            total_outbound_bytes: 0,
            total_echo_suppressed: 0,
            total_deadband_suppressed: 0,
            total_stale_sequence_dropped: 0,
            total_pending_queue_depth: 0,
            max_endpoint_queue_depth: 0,
            audit_event_count: self.audit_log.len(),
        };

        for session in self.endpoints.values() {
            if session.is_active_for_delivery() {
                snap.active_endpoint_count += 1;
            }
            snap.total_inbound_received = snap
                .total_inbound_received
                .saturating_add(session.metrics.inbound_received);
            snap.total_inbound_rejected = snap
                .total_inbound_rejected
                .saturating_add(session.metrics.inbound_rejected);
            snap.total_outbound_emitted = snap
                .total_outbound_emitted
                .saturating_add(session.metrics.outbound_emitted);
            snap.total_outbound_coalesced = snap
                .total_outbound_coalesced
                .saturating_add(session.metrics.outbound_coalesced);
            snap.total_outbound_dropped = snap
                .total_outbound_dropped
                .saturating_add(session.metrics.outbound_dropped);
            snap.total_outbound_bytes = snap
                .total_outbound_bytes
                .saturating_add(session.metrics.outbound_bytes_sent);
            snap.total_echo_suppressed = snap
                .total_echo_suppressed
                .saturating_add(session.metrics.echo_suppressed);
            snap.total_deadband_suppressed = snap
                .total_deadband_suppressed
                .saturating_add(session.metrics.deadband_suppressed);
            snap.total_stale_sequence_dropped = snap
                .total_stale_sequence_dropped
                .saturating_add(session.metrics.stale_sequence_dropped);
            let q = session.throttle.pending_count();
            snap.total_pending_queue_depth = snap.total_pending_queue_depth.saturating_add(q);
            if session.metrics.peak_queue_depth > snap.max_endpoint_queue_depth {
                snap.max_endpoint_queue_depth = session.metrics.peak_queue_depth;
            }
        }

        snap
    }

    pub fn encode_canonical_report(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("schema_version={}", SPEC_SCHEMA_VERSION));
        lines.push(format!("global_revision={}", self.global_revision));
        lines.push(format!("endpoint_count={}", self.endpoints.len()));
        lines.push(format!("binding_count={}", self.bindings.len()));
        lines.push(format!(
            "tracked_state_count={}",
            self.authoritative_state.len()
        ));
        for ep_id in self.endpoints.keys() {
            lines.push(format!("endpoint={}", ep_id));
        }
        lines.join("\n")
    }
}

pub fn decode_canonical_summary(input: &str) -> Result<CanonicalSummary, OscFeedbackError> {
    let mut schema_version: Option<u32> = None;
    let mut global_revision: Option<u64> = None;
    let mut endpoint_count: Option<usize> = None;
    let mut binding_count: Option<usize> = None;
    let mut tracked_state_count: Option<usize> = None;
    let mut endpoint_ids = BTreeSet::new();

    for raw_line in input.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            return Err(OscFeedbackError::CodecError(format!(
                "缺少键值分隔符: {}",
                line
            )));
        };
        match key {
            "schema_version" => {
                schema_version = Some(val.parse::<u32>().map_err(|_| {
                    OscFeedbackError::CodecError(format!("无效的 schema_version: {}", val))
                })?);
            }
            "global_revision" => {
                global_revision = Some(val.parse::<u64>().map_err(|_| {
                    OscFeedbackError::CodecError(format!("无效的 global_revision: {}", val))
                })?);
            }
            "endpoint_count" => {
                endpoint_count = Some(val.parse::<usize>().map_err(|_| {
                    OscFeedbackError::CodecError(format!("无效的 endpoint_count: {}", val))
                })?);
            }
            "binding_count" => {
                binding_count = Some(val.parse::<usize>().map_err(|_| {
                    OscFeedbackError::CodecError(format!("无效的 binding_count: {}", val))
                })?);
            }
            "tracked_state_count" => {
                tracked_state_count = Some(val.parse::<usize>().map_err(|_| {
                    OscFeedbackError::CodecError(format!("无效的 tracked_state_count: {}", val))
                })?);
            }
            "endpoint" => {
                if val.is_empty() {
                    return Err(OscFeedbackError::CodecError(
                        "终端标识字段不能为空".to_string(),
                    ));
                }
                endpoint_ids.insert(val.to_string());
            }
            other => {
                return Err(OscFeedbackError::CodecError(format!(
                    "未知的快照字段: {}",
                    other
                )));
            }
        }
    }

    let sv = schema_version
        .ok_or_else(|| OscFeedbackError::CodecError("缺少 schema_version 字段".to_string()))?;
    if sv != SPEC_SCHEMA_VERSION {
        return Err(OscFeedbackError::CodecError(format!(
            "不支持的规范版本 {}，当前支持 {}",
            sv, SPEC_SCHEMA_VERSION
        )));
    }
    let gr = global_revision
        .ok_or_else(|| OscFeedbackError::CodecError("缺少 global_revision 字段".to_string()))?;
    let ec = endpoint_count
        .ok_or_else(|| OscFeedbackError::CodecError("缺少 endpoint_count 字段".to_string()))?;
    let bc = binding_count
        .ok_or_else(|| OscFeedbackError::CodecError("缺少 binding_count 字段".to_string()))?;
    let tc = tracked_state_count
        .ok_or_else(|| OscFeedbackError::CodecError("缺少 tracked_state_count 字段".to_string()))?;

    if endpoint_ids.len() != ec {
        return Err(OscFeedbackError::CodecError(format!(
            "终端数量不一致，声明 {} 个，实际 {} 个",
            ec,
            endpoint_ids.len()
        )));
    }

    Ok(CanonicalSummary {
        schema_version: sv,
        global_revision: gr,
        endpoint_count: ec,
        binding_count: bc,
        tracked_state_count: tc,
        endpoint_ids,
    })
}

#[cfg(test)]
mod tests;
