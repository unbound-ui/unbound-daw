use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_OSC_ADDRESS_LEN: usize = 256;
const MAX_ROUTES_LIMIT: usize = 2048;
const MAX_PARAMS_LIMIT: usize = 4096;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OscParamType {
    Float32,
    Float64,
    Int32,
    Bool,
    StringValue,
    Trigger,
}

impl OscParamType {
    pub fn type_tag(self) -> &'static str {
        match self {
            Self::Float32 => "f",
            Self::Float64 => "d",
            Self::Int32 => "i",
            Self::Bool => "T",
            Self::StringValue => "s",
            Self::Trigger => "I",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Float32 => "单精度浮点",
            Self::Float64 => "双精度浮点",
            Self::Int32 => "32位整数",
            Self::Bool => "布尔开关",
            Self::StringValue => "文本字符串",
            Self::Trigger => "脉冲触发",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Float32 => 1,
            Self::Float64 => 2,
            Self::Int32 => 3,
            Self::Bool => 4,
            Self::StringValue => 5,
            Self::Trigger => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OscAccessMode {
    None,
    ReadOnly,
    WriteOnly,
    ReadWrite,
}

impl OscAccessMode {
    pub fn access_code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::ReadOnly => 1,
            Self::WriteOnly => 2,
            Self::ReadWrite => 3,
        }
    }

    pub fn allows_read(self) -> bool {
        matches!(self, Self::ReadOnly | Self::ReadWrite)
    }

    pub fn allows_write(self) -> bool {
        matches!(self, Self::WriteOnly | Self::ReadWrite)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "不可访问",
            Self::ReadOnly => "只读反馈",
            Self::WriteOnly => "只写控制",
            Self::ReadWrite => "双向读写",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OscClipMode {
    None,
    Low,
    High,
    Both,
}

impl OscClipMode {
    pub fn wire_name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Low => "low",
            Self::High => "high",
            Self::Both => "both",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "不钳位",
            Self::Low => "仅钳位下界",
            Self::High => "仅钳位上界",
            Self::Both => "双边钳位",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Low => 1,
            Self::High => 2,
            Self::Both => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FeedbackCurve {
    Linear,
    Logarithmic,
    Exponential,
    Decibel,
}

impl FeedbackCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性映射",
            Self::Logarithmic => "对数映射",
            Self::Exponential => "指数映射",
            Self::Decibel => "分贝映射",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Linear => 1,
            Self::Logarithmic => 2,
            Self::Exponential => 3,
            Self::Decibel => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FeedbackRouteDirection {
    InboundOnly,
    OutboundOnly,
    Bidirectional,
}

impl FeedbackRouteDirection {
    pub fn allows_inbound(self) -> bool {
        matches!(self, Self::InboundOnly | Self::Bidirectional)
    }

    pub fn allows_outbound(self) -> bool {
        matches!(self, Self::OutboundOnly | Self::Bidirectional)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InboundOnly => "仅入站控制",
            Self::OutboundOnly => "仅出站反馈",
            Self::Bidirectional => "双向同步",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::InboundOnly => 1,
            Self::OutboundOnly => 2,
            Self::Bidirectional => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RouteOutcomeKind {
    Applied,
    SuppressedEcho,
    SuppressedDeadband,
    SuppressedRateLimit,
    PickupPending,
    BlockedAccess,
    InvalidValue,
    RouteNotFound,
}

impl RouteOutcomeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Applied => "已应用并路由",
            Self::SuppressedEcho => "已抑制回声环路",
            Self::SuppressedDeadband => "已按死区节流",
            Self::SuppressedRateLimit => "已按最小间隔限流",
            Self::PickupPending => "等待软接管对齐",
            Self::BlockedAccess => "访问权限拦截",
            Self::InvalidValue => "参数值无效",
            Self::RouteNotFound => "未匹配到路由规则",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscValue {
    Float(f64),
    Int(i32),
    Bool(bool),
    Text(String),
    Trigger,
}

impl OscValue {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Float(v) if v.is_finite() => Some(*v),
            Self::Int(v) => Some(f64::from(*v)),
            Self::Bool(v) => Some(if *v { 1.0 } else { 0.0 }),
            Self::Trigger => Some(1.0),
            _ => None,
        }
    }

    pub fn value_type(&self) -> OscParamType {
        match self {
            Self::Float(_) => OscParamType::Float64,
            Self::Int(_) => OscParamType::Int32,
            Self::Bool(_) => OscParamType::Bool,
            Self::Text(_) => OscParamType::StringValue,
            Self::Trigger => OscParamType::Trigger,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscHostInfo {
    pub host_name: String,
    pub osc_port: u16,
    pub osc_transport: String,
    pub max_routes: usize,
    pub supports_extended_type: bool,
    pub supports_listen: bool,
    pub supports_ignore: bool,
}

impl OscHostInfo {
    pub fn validate(&self) -> Result<(), OscQueryFeedbackError> {
        if self.host_name.trim().is_empty() {
            return Err(OscQueryFeedbackError::EmptyHostName);
        }
        if self.osc_port == 0 {
            return Err(OscQueryFeedbackError::InvalidPort {
                port: self.osc_port,
            });
        }
        if self.osc_transport.trim().is_empty() {
            return Err(OscQueryFeedbackError::EmptyTransport);
        }
        if self.max_routes == 0 || self.max_routes > MAX_ROUTES_LIMIT {
            return Err(OscQueryFeedbackError::InvalidMaxRoutes {
                max_routes: self.max_routes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscParamDescriptor {
    pub address: String,
    pub param_id: String,
    pub description_zh: String,
    pub param_type: OscParamType,
    pub access: OscAccessMode,
    pub clip_mode: OscClipMode,
    pub unit_zh: String,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub tags: BTreeSet<String>,
}

impl OscParamDescriptor {
    pub fn validate(&self) -> Result<(), OscQueryFeedbackError> {
        validate_osc_address(&self.address)?;
        if self.param_id.trim().is_empty() {
            return Err(OscQueryFeedbackError::EmptyParamId);
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || !self.default_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(OscQueryFeedbackError::InvalidNumericRange {
                target: self.param_id.clone(),
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        if self.default_value < self.min_value || self.default_value > self.max_value {
            return Err(OscQueryFeedbackError::DefaultOutOfRange {
                param_id: self.param_id.clone(),
                default_value: self.default_value,
                min_value: self.min_value,
                max_value: self.max_value,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscQueryNodeSnapshot {
    pub address: String,
    pub param_id: String,
    pub description_zh: String,
    pub param_type: OscParamType,
    pub access: OscAccessMode,
    pub clip_mode: OscClipMode,
    pub unit_zh: String,
    pub min_value: f64,
    pub max_value: f64,
    pub current_value: f64,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedbackPolicy {
    pub curve: FeedbackCurve,
    pub invert: bool,
    pub deadband: f64,
    pub echo_suppress_ms: u64,
    pub min_interval_ms: u64,
    pub pickup_enabled: bool,
    pub pickup_tolerance: f64,
}

impl FeedbackPolicy {
    pub fn validate(&self) -> Result<(), OscQueryFeedbackError> {
        if !self.deadband.is_finite() || self.deadband < 0.0 || self.deadband > 1.0 {
            return Err(OscQueryFeedbackError::InvalidDeadband {
                deadband: self.deadband,
            });
        }
        if !self.pickup_tolerance.is_finite()
            || self.pickup_tolerance < 0.0
            || self.pickup_tolerance > 1.0
        {
            return Err(OscQueryFeedbackError::InvalidPickupTolerance {
                tolerance: self.pickup_tolerance,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackRouteRule {
    pub route_id: String,
    pub endpoint_id: String,
    pub osc_pattern: String,
    pub param_id: String,
    pub direction: FeedbackRouteDirection,
    pub endpoint_min: f64,
    pub endpoint_max: f64,
    pub policy: FeedbackPolicy,
}

impl FeedbackRouteRule {
    pub fn validate(&self) -> Result<(), OscQueryFeedbackError> {
        if self.route_id.trim().is_empty() {
            return Err(OscQueryFeedbackError::EmptyRouteId);
        }
        if self.endpoint_id.trim().is_empty() {
            return Err(OscQueryFeedbackError::EmptyEndpointId);
        }
        validate_osc_pattern(&self.osc_pattern)?;
        if self.param_id.trim().is_empty() {
            return Err(OscQueryFeedbackError::EmptyParamId);
        }
        if !self.endpoint_min.is_finite()
            || !self.endpoint_max.is_finite()
            || self.endpoint_min >= self.endpoint_max
        {
            return Err(OscQueryFeedbackError::InvalidNumericRange {
                target: self.route_id.clone(),
                min_value: self.endpoint_min,
                max_value: self.endpoint_max,
            });
        }
        self.policy.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutedFeedbackPacket {
    pub route_id: String,
    pub endpoint_id: String,
    pub address: String,
    pub param_id: String,
    pub value: f64,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InboundDispatchResult {
    pub outcome: RouteOutcomeKind,
    pub param_id: Option<String>,
    pub normalized_value: Option<f64>,
    pub emitted_feedback: Vec<RoutedFeedbackPacket>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutboundDispatchResult {
    pub emitted_packets: Vec<RoutedFeedbackPacket>,
    pub suppressed_echo_count: u64,
    pub suppressed_deadband_count: u64,
    pub suppressed_rate_limit_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscRouterAuditSnapshot {
    pub param_count: usize,
    pub route_count: usize,
    pub subscription_count: usize,
    pub inbound_applied_count: u64,
    pub outbound_sent_count: u64,
    pub echo_suppressed_count: u64,
    pub deadband_suppressed_count: u64,
    pub rate_limited_count: u64,
    pub pickup_pending_count: u64,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscQueryFeedbackError {
    EmptyHostName,
    EmptyTransport,
    InvalidPort {
        port: u16,
    },
    InvalidMaxRoutes {
        max_routes: usize,
    },
    EmptyParamId,
    EmptyRouteId,
    EmptyEndpointId,
    InvalidOscAddress {
        address: String,
        reason_zh: &'static str,
    },
    InvalidOscPattern {
        pattern: String,
        reason_zh: &'static str,
    },
    InvalidNumericRange {
        target: String,
        min_value: f64,
        max_value: f64,
    },
    DefaultOutOfRange {
        param_id: String,
        default_value: f64,
        min_value: f64,
        max_value: f64,
    },
    InvalidDeadband {
        deadband: f64,
    },
    InvalidPickupTolerance {
        tolerance: f64,
    },
    ParamLimitExceeded {
        max_params: usize,
    },
    RouteLimitExceeded {
        max_routes: usize,
    },
    DuplicateParamId {
        param_id: String,
    },
    DuplicateAddress {
        address: String,
    },
    DuplicateRouteId {
        route_id: String,
    },
    ParamNotFound {
        param_id: String,
    },
    RouteNotFound {
        route_id: String,
    },
    AddressNotFound {
        address: String,
    },
}

impl OscQueryFeedbackError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyHostName => "主机名称不能为空".to_string(),
            Self::EmptyTransport => "传输协议名称不能为空".to_string(),
            Self::InvalidPort { port } => format!("OSC 端口号 {port} 无效，必须大于 0"),
            Self::InvalidMaxRoutes { max_routes } => {
                format!("最大路由容量 {max_routes} 超出允许范围 1..={MAX_ROUTES_LIMIT}")
            }
            Self::EmptyParamId => "参数标识不能为空".to_string(),
            Self::EmptyRouteId => "路由规则标识不能为空".to_string(),
            Self::EmptyEndpointId => "控制端标识不能为空".to_string(),
            Self::InvalidOscAddress { address, reason_zh } => {
                format!("OSC 地址 {address} 非法：{reason_zh}")
            }
            Self::InvalidOscPattern { pattern, reason_zh } => {
                format!("OSC 模式 {pattern} 非法：{reason_zh}")
            }
            Self::InvalidNumericRange {
                target,
                min_value,
                max_value,
            } => format!(
                "对象 {target} 的数值范围 {min_value}..{max_value} 无效，须满足下界小于上界"
            ),
            Self::DefaultOutOfRange {
                param_id,
                default_value,
                min_value,
                max_value,
            } => format!(
                "参数 {param_id} 的默认值 {default_value} 超出范围 {min_value}..={max_value}"
            ),
            Self::InvalidDeadband { deadband } => {
                format!("死区阈值 {deadband} 无效，须位于 0.0..=1.0 范围内")
            }
            Self::InvalidPickupTolerance { tolerance } => {
                format!("软接管容差 {tolerance} 无效，须位于 0.0..=1.0 范围内")
            }
            Self::ParamLimitExceeded { max_params } => {
                format!("已注册参数数量达到上限 {max_params}")
            }
            Self::RouteLimitExceeded { max_routes } => {
                format!("已注册路由规则数量达到上限 {max_routes}")
            }
            Self::DuplicateParamId { param_id } => format!("参数标识 {param_id} 已存在"),
            Self::DuplicateAddress { address } => format!("OSC 地址 {address} 已被占用"),
            Self::DuplicateRouteId { route_id } => format!("路由规则标识 {route_id} 已存在"),
            Self::ParamNotFound { param_id } => format!("未找到参数 {param_id}"),
            Self::RouteNotFound { route_id } => format!("未找到路由规则 {route_id}"),
            Self::AddressNotFound { address } => format!("未找到 OSC 地址 {address}"),
        }
    }
}

impl fmt::Display for OscQueryFeedbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for OscQueryFeedbackError {}

#[derive(Debug, Clone)]
struct FeedbackRuntimeState {
    last_sent_normalized: Option<f64>,
    last_sent_ms: Option<u64>,
    pickup_locked: bool,
}

#[derive(Debug, Clone)]
struct EchoOriginRecord {
    endpoint_id: String,
    timestamp_ms: u64,
}

pub struct OscQueryFeedbackRouter {
    host_info: OscHostInfo,
    params: BTreeMap<String, OscParamDescriptor>,
    address_to_param: BTreeMap<String, String>,
    param_values: BTreeMap<String, f64>,
    routes: BTreeMap<String, FeedbackRouteRule>,
    subscriptions: BTreeMap<String, BTreeSet<String>>,
    route_runtime: BTreeMap<String, FeedbackRuntimeState>,
    last_echo_origin: BTreeMap<String, EchoOriginRecord>,
    inbound_applied_count: u64,
    outbound_sent_count: u64,
    echo_suppressed_count: u64,
    deadband_suppressed_count: u64,
    rate_limited_count: u64,
    pickup_pending_count: u64,
}

impl OscQueryFeedbackRouter {
    pub fn new(host_info: OscHostInfo) -> Result<Self, OscQueryFeedbackError> {
        host_info.validate()?;
        Ok(Self {
            host_info,
            params: BTreeMap::new(),
            address_to_param: BTreeMap::new(),
            param_values: BTreeMap::new(),
            routes: BTreeMap::new(),
            subscriptions: BTreeMap::new(),
            route_runtime: BTreeMap::new(),
            last_echo_origin: BTreeMap::new(),
            inbound_applied_count: 0,
            outbound_sent_count: 0,
            echo_suppressed_count: 0,
            deadband_suppressed_count: 0,
            rate_limited_count: 0,
            pickup_pending_count: 0,
        })
    }

    pub fn host_info(&self) -> &OscHostInfo {
        &self.host_info
    }

    pub fn register_param(
        &mut self,
        descriptor: OscParamDescriptor,
    ) -> Result<(), OscQueryFeedbackError> {
        descriptor.validate()?;
        if self.params.len() >= MAX_PARAMS_LIMIT {
            return Err(OscQueryFeedbackError::ParamLimitExceeded {
                max_params: MAX_PARAMS_LIMIT,
            });
        }
        if self.params.contains_key(&descriptor.param_id) {
            return Err(OscQueryFeedbackError::DuplicateParamId {
                param_id: descriptor.param_id,
            });
        }
        if self.address_to_param.contains_key(&descriptor.address) {
            return Err(OscQueryFeedbackError::DuplicateAddress {
                address: descriptor.address,
            });
        }
        let param_id = descriptor.param_id.clone();
        let address = descriptor.address.clone();
        let default_value = descriptor.default_value;
        self.params.insert(param_id.clone(), descriptor);
        self.address_to_param.insert(address, param_id.clone());
        self.param_values.insert(param_id, default_value);
        Ok(())
    }

    pub fn unregister_param(
        &mut self,
        param_id: &str,
    ) -> Result<OscParamDescriptor, OscQueryFeedbackError> {
        let descriptor =
            self.params
                .remove(param_id)
                .ok_or_else(|| OscQueryFeedbackError::ParamNotFound {
                    param_id: param_id.to_string(),
                })?;
        self.address_to_param.remove(&descriptor.address);
        self.param_values.remove(param_id);
        self.last_echo_origin.remove(param_id);
        let removed_routes: Vec<String> = self
            .routes
            .iter()
            .filter(|(_, rule)| rule.param_id == param_id)
            .map(|(id, _)| id.clone())
            .collect();
        for route_id in removed_routes {
            self.routes.remove(&route_id);
            self.route_runtime.remove(&route_id);
        }
        Ok(descriptor)
    }

    pub fn register_route(&mut self, rule: FeedbackRouteRule) -> Result<(), OscQueryFeedbackError> {
        rule.validate()?;
        if self.routes.len() >= self.host_info.max_routes {
            return Err(OscQueryFeedbackError::RouteLimitExceeded {
                max_routes: self.host_info.max_routes,
            });
        }
        if self.routes.contains_key(&rule.route_id) {
            return Err(OscQueryFeedbackError::DuplicateRouteId {
                route_id: rule.route_id,
            });
        }
        if !self.params.contains_key(&rule.param_id) {
            return Err(OscQueryFeedbackError::ParamNotFound {
                param_id: rule.param_id,
            });
        }
        let route_id = rule.route_id.clone();
        let pickup_locked = rule.policy.pickup_enabled;
        self.routes.insert(route_id.clone(), rule);
        self.route_runtime.insert(
            route_id,
            FeedbackRuntimeState {
                last_sent_normalized: None,
                last_sent_ms: None,
                pickup_locked,
            },
        );
        Ok(())
    }

    pub fn remove_route(
        &mut self,
        route_id: &str,
    ) -> Result<FeedbackRouteRule, OscQueryFeedbackError> {
        let removed =
            self.routes
                .remove(route_id)
                .ok_or_else(|| OscQueryFeedbackError::RouteNotFound {
                    route_id: route_id.to_string(),
                })?;
        self.route_runtime.remove(route_id);
        Ok(removed)
    }

    pub fn subscribe_endpoint(
        &mut self,
        endpoint_id: &str,
        pattern: &str,
    ) -> Result<(), OscQueryFeedbackError> {
        if endpoint_id.trim().is_empty() {
            return Err(OscQueryFeedbackError::EmptyEndpointId);
        }
        validate_osc_pattern(pattern)?;
        self.subscriptions
            .entry(endpoint_id.to_string())
            .or_default()
            .insert(pattern.to_string());
        Ok(())
    }

    pub fn unsubscribe_endpoint(&mut self, endpoint_id: &str, pattern: &str) -> bool {
        let mut removed = false;
        let mut should_clean = false;
        if let Some(patterns) = self.subscriptions.get_mut(endpoint_id) {
            removed = patterns.remove(pattern);
            should_clean = patterns.is_empty();
        }
        if should_clean {
            self.subscriptions.remove(endpoint_id);
        }
        removed
    }

    pub fn param_value(&self, param_id: &str) -> Option<f64> {
        self.param_values.get(param_id).copied()
    }

    pub fn query_node(&self, address: &str) -> Result<OscQueryNodeSnapshot, OscQueryFeedbackError> {
        validate_osc_address(address)?;
        let param_id = self.address_to_param.get(address).ok_or_else(|| {
            OscQueryFeedbackError::AddressNotFound {
                address: address.to_string(),
            }
        })?;
        let descriptor =
            self.params
                .get(param_id)
                .ok_or_else(|| OscQueryFeedbackError::ParamNotFound {
                    param_id: param_id.clone(),
                })?;
        let current_value = self
            .param_values
            .get(param_id)
            .copied()
            .unwrap_or(descriptor.default_value);
        Ok(snapshot_from_descriptor(descriptor, current_value))
    }

    pub fn query_subtree(
        &self,
        pattern_or_prefix: &str,
    ) -> Result<Vec<OscQueryNodeSnapshot>, OscQueryFeedbackError> {
        let is_wildcard = pattern_or_prefix.contains('*')
            || pattern_or_prefix.contains('?')
            || pattern_or_prefix.contains('[')
            || pattern_or_prefix.contains('{');
        if is_wildcard {
            validate_osc_pattern(pattern_or_prefix)?;
        } else {
            validate_osc_address(pattern_or_prefix)?;
        }
        let mut snapshots = Vec::new();
        for (address, param_id) in &self.address_to_param {
            let matched = if is_wildcard {
                osc_pattern_matches(pattern_or_prefix, address)?
            } else {
                address == pattern_or_prefix
                    || (pattern_or_prefix == "/")
                    || address.starts_with(&format!("{pattern_or_prefix}/"))
            };
            if matched && let Some(descriptor) = self.params.get(param_id) {
                let current_value = self
                    .param_values
                    .get(param_id)
                    .copied()
                    .unwrap_or(descriptor.default_value);
                snapshots.push(snapshot_from_descriptor(descriptor, current_value));
            }
        }
        Ok(snapshots)
    }

    pub fn route_inbound(
        &mut self,
        endpoint_id: &str,
        address: &str,
        raw_value: OscValue,
        timestamp_ms: u64,
    ) -> Result<InboundDispatchResult, OscQueryFeedbackError> {
        validate_osc_address(address)?;
        let Some(scalar) = raw_value.as_f64() else {
            return Ok(InboundDispatchResult {
                outcome: RouteOutcomeKind::InvalidValue,
                param_id: None,
                normalized_value: None,
                emitted_feedback: Vec::new(),
            });
        };
        let mut matched_route_id: Option<String> = None;
        for (route_id, rule) in &self.routes {
            if rule.endpoint_id == endpoint_id
                && rule.direction.allows_inbound()
                && osc_pattern_matches(&rule.osc_pattern, address)?
            {
                matched_route_id = Some(route_id.clone());
                break;
            }
        }
        let Some(route_id) = matched_route_id else {
            return Ok(InboundDispatchResult {
                outcome: RouteOutcomeKind::RouteNotFound,
                param_id: None,
                normalized_value: None,
                emitted_feedback: Vec::new(),
            });
        };
        let rule = match self.routes.get(&route_id) {
            Some(r) => r.clone(),
            None => {
                return Ok(InboundDispatchResult {
                    outcome: RouteOutcomeKind::RouteNotFound,
                    param_id: None,
                    normalized_value: None,
                    emitted_feedback: Vec::new(),
                });
            }
        };
        let descriptor = match self.params.get(&rule.param_id) {
            Some(d) => d.clone(),
            None => {
                return Ok(InboundDispatchResult {
                    outcome: RouteOutcomeKind::RouteNotFound,
                    param_id: None,
                    normalized_value: None,
                    emitted_feedback: Vec::new(),
                });
            }
        };
        if !descriptor.access.allows_write() {
            return Ok(InboundDispatchResult {
                outcome: RouteOutcomeKind::BlockedAccess,
                param_id: Some(descriptor.param_id),
                normalized_value: None,
                emitted_feedback: Vec::new(),
            });
        }
        let raw_norm = normalize_value(
            scalar,
            rule.endpoint_min,
            rule.endpoint_max,
            descriptor.clip_mode,
        );
        let curved_norm = apply_curve(raw_norm, rule.policy.curve, rule.policy.invert);
        let current_param_val = self
            .param_values
            .get(&descriptor.param_id)
            .copied()
            .unwrap_or(descriptor.default_value);
        let current_norm = normalize_value(
            current_param_val,
            descriptor.min_value,
            descriptor.max_value,
            OscClipMode::Both,
        );
        if let Some(runtime) = self.route_runtime.get_mut(&route_id)
            && rule.policy.pickup_enabled
            && runtime.pickup_locked
        {
            if (curved_norm - current_norm).abs() <= rule.policy.pickup_tolerance + EPSILON {
                runtime.pickup_locked = false;
            } else {
                self.pickup_pending_count = self.pickup_pending_count.saturating_add(1);
                return Ok(InboundDispatchResult {
                    outcome: RouteOutcomeKind::PickupPending,
                    param_id: Some(descriptor.param_id),
                    normalized_value: Some(curved_norm),
                    emitted_feedback: Vec::new(),
                });
            }
        }
        let next_param_val =
            denormalize_value(curved_norm, descriptor.min_value, descriptor.max_value);
        self.param_values
            .insert(descriptor.param_id.clone(), next_param_val);
        self.last_echo_origin.insert(
            descriptor.param_id.clone(),
            EchoOriginRecord {
                endpoint_id: endpoint_id.to_string(),
                timestamp_ms,
            },
        );
        self.inbound_applied_count = self.inbound_applied_count.saturating_add(1);
        let outbound = self.route_outbound(&descriptor.param_id, next_param_val, timestamp_ms)?;
        Ok(InboundDispatchResult {
            outcome: RouteOutcomeKind::Applied,
            param_id: Some(descriptor.param_id),
            normalized_value: Some(curved_norm),
            emitted_feedback: outbound.emitted_packets,
        })
    }

    pub fn route_outbound(
        &mut self,
        param_id: &str,
        value: f64,
        timestamp_ms: u64,
    ) -> Result<OutboundDispatchResult, OscQueryFeedbackError> {
        let descriptor = self.params.get(param_id).cloned().ok_or_else(|| {
            OscQueryFeedbackError::ParamNotFound {
                param_id: param_id.to_string(),
            }
        })?;
        let clamped_value = apply_clip(
            value,
            descriptor.min_value,
            descriptor.max_value,
            descriptor.clip_mode,
        );
        self.param_values
            .insert(param_id.to_string(), clamped_value);
        if !descriptor.access.allows_read() {
            return Ok(OutboundDispatchResult {
                emitted_packets: Vec::new(),
                suppressed_echo_count: 0,
                suppressed_deadband_count: 0,
                suppressed_rate_limit_count: 0,
            });
        }
        let norm_param = normalize_value(
            clamped_value,
            descriptor.min_value,
            descriptor.max_value,
            OscClipMode::Both,
        );
        let route_ids: Vec<String> = self
            .routes
            .iter()
            .filter(|(_, rule)| rule.param_id == param_id && rule.direction.allows_outbound())
            .map(|(id, _)| id.clone())
            .collect();
        let mut emitted_packets = Vec::new();
        let mut suppressed_echo_count = 0_u64;
        let mut suppressed_deadband_count = 0_u64;
        let mut suppressed_rate_limit_count = 0_u64;
        for route_id in route_ids {
            let Some(rule) = self.routes.get(&route_id).cloned() else {
                continue;
            };
            if !self.endpoint_subscribed(&rule.endpoint_id, &descriptor.address)? {
                continue;
            }
            if let Some(origin) = self.last_echo_origin.get(param_id)
                && origin.endpoint_id == rule.endpoint_id
                && timestamp_ms.saturating_sub(origin.timestamp_ms) <= rule.policy.echo_suppress_ms
            {
                suppressed_echo_count = suppressed_echo_count.saturating_add(1);
                self.echo_suppressed_count = self.echo_suppressed_count.saturating_add(1);
                continue;
            }
            let mapped_norm = inverse_curve(norm_param, rule.policy.curve, rule.policy.invert);
            let runtime =
                self.route_runtime
                    .entry(route_id.clone())
                    .or_insert(FeedbackRuntimeState {
                        last_sent_normalized: None,
                        last_sent_ms: None,
                        pickup_locked: rule.policy.pickup_enabled,
                    });
            if let Some(prev_norm) = runtime.last_sent_normalized
                && (mapped_norm - prev_norm).abs() < rule.policy.deadband - EPSILON
                && rule.policy.deadband > 0.0
            {
                suppressed_deadband_count = suppressed_deadband_count.saturating_add(1);
                self.deadband_suppressed_count = self.deadband_suppressed_count.saturating_add(1);
                continue;
            }
            if let Some(prev_ms) = runtime.last_sent_ms
                && timestamp_ms.saturating_sub(prev_ms) < rule.policy.min_interval_ms
            {
                suppressed_rate_limit_count = suppressed_rate_limit_count.saturating_add(1);
                self.rate_limited_count = self.rate_limited_count.saturating_add(1);
                continue;
            }
            let endpoint_value =
                denormalize_value(mapped_norm, rule.endpoint_min, rule.endpoint_max);
            runtime.last_sent_normalized = Some(mapped_norm);
            runtime.last_sent_ms = Some(timestamp_ms);
            self.outbound_sent_count = self.outbound_sent_count.saturating_add(1);
            emitted_packets.push(RoutedFeedbackPacket {
                route_id,
                endpoint_id: rule.endpoint_id,
                address: descriptor.address.clone(),
                param_id: descriptor.param_id.clone(),
                value: endpoint_value,
                timestamp_ms,
            });
        }
        Ok(OutboundDispatchResult {
            emitted_packets,
            suppressed_echo_count,
            suppressed_deadband_count,
            suppressed_rate_limit_count,
        })
    }

    pub fn audit_snapshot(&self) -> OscRouterAuditSnapshot {
        let mut subscription_count = 0_usize;
        for patterns in self.subscriptions.values() {
            subscription_count = subscription_count.saturating_add(patterns.len());
        }
        let mut hash = FNV_OFFSET_BASIS;
        hash_str(&mut hash, &self.host_info.host_name);
        hash_bytes(&mut hash, &self.host_info.osc_port.to_le_bytes());
        hash_usize(&mut hash, self.params.len());
        hash_usize(&mut hash, self.routes.len());
        hash_usize(&mut hash, subscription_count);
        for (param_id, desc) in &self.params {
            hash_str(&mut hash, param_id);
            hash_str(&mut hash, &desc.address);
            hash_bytes(
                &mut hash,
                &[
                    desc.param_type.code(),
                    desc.access.access_code(),
                    desc.clip_mode.code(),
                ],
            );
            if let Some(val) = self.param_values.get(param_id) {
                hash_bytes(&mut hash, &val.to_bits().to_le_bytes());
            }
        }
        for (route_id, rule) in &self.routes {
            hash_str(&mut hash, route_id);
            hash_str(&mut hash, &rule.endpoint_id);
            hash_str(&mut hash, &rule.osc_pattern);
            hash_str(&mut hash, &rule.param_id);
            hash_bytes(
                &mut hash,
                &[rule.direction.code(), rule.policy.curve.code()],
            );
        }
        OscRouterAuditSnapshot {
            param_count: self.params.len(),
            route_count: self.routes.len(),
            subscription_count,
            inbound_applied_count: self.inbound_applied_count,
            outbound_sent_count: self.outbound_sent_count,
            echo_suppressed_count: self.echo_suppressed_count,
            deadband_suppressed_count: self.deadband_suppressed_count,
            rate_limited_count: self.rate_limited_count,
            pickup_pending_count: self.pickup_pending_count,
            digest_hex: format!("{hash:016x}"),
        }
    }

    fn endpoint_subscribed(
        &self,
        endpoint_id: &str,
        address: &str,
    ) -> Result<bool, OscQueryFeedbackError> {
        let Some(patterns) = self.subscriptions.get(endpoint_id) else {
            return Ok(false);
        };
        for pattern in patterns {
            if osc_pattern_matches(pattern, address)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

fn has_empty_segment(path: &str) -> bool {
    path.len() > 1 && path.split('/').skip(1).any(str::is_empty)
}

pub fn validate_osc_address(address: &str) -> Result<(), OscQueryFeedbackError> {
    if address.is_empty() || !address.starts_with('/') {
        return Err(OscQueryFeedbackError::InvalidOscAddress {
            address: address.to_string(),
            reason_zh: "必须以斜杠 / 开头",
        });
    }
    if address.len() > MAX_OSC_ADDRESS_LEN {
        return Err(OscQueryFeedbackError::InvalidOscAddress {
            address: address.to_string(),
            reason_zh: "长度超出 256 字节上限",
        });
    }
    if address.len() > 1 && address.ends_with('/') {
        return Err(OscQueryFeedbackError::InvalidOscAddress {
            address: address.to_string(),
            reason_zh: "不能以多余斜杠结尾",
        });
    }
    if has_empty_segment(address) {
        return Err(OscQueryFeedbackError::InvalidOscAddress {
            address: address.to_string(),
            reason_zh: "不能包含空路径段",
        });
    }
    for ch in address.chars() {
        let forbidden = ch.is_control()
            || ch == ' '
            || ch == '#'
            || ch == '*'
            || ch == ','
            || ch == '?'
            || ch == '['
            || ch == ']'
            || ch == '{'
            || ch == '}';
        if forbidden {
            return Err(OscQueryFeedbackError::InvalidOscAddress {
                address: address.to_string(),
                reason_zh: "包含保留通配符或空白控制字符",
            });
        }
    }
    Ok(())
}

pub fn validate_osc_pattern(pattern: &str) -> Result<(), OscQueryFeedbackError> {
    if pattern.is_empty() || !pattern.starts_with('/') {
        return Err(OscQueryFeedbackError::InvalidOscPattern {
            pattern: pattern.to_string(),
            reason_zh: "必须以斜杠 / 开头",
        });
    }
    if pattern.len() > MAX_OSC_ADDRESS_LEN {
        return Err(OscQueryFeedbackError::InvalidOscPattern {
            pattern: pattern.to_string(),
            reason_zh: "长度超出 256 字节上限",
        });
    }
    if has_empty_segment(pattern) {
        return Err(OscQueryFeedbackError::InvalidOscPattern {
            pattern: pattern.to_string(),
            reason_zh: "不能包含空路径段",
        });
    }
    let mut in_bracket = false;
    let mut in_brace = false;
    for ch in pattern.chars() {
        if ch.is_control() || ch == ' ' || ch == '#' || ch == ',' && !in_brace {
            return Err(OscQueryFeedbackError::InvalidOscPattern {
                pattern: pattern.to_string(),
                reason_zh: "包含非法空白、控制字符或未包裹逗号",
            });
        }
        match ch {
            '[' => {
                if in_bracket {
                    return Err(OscQueryFeedbackError::InvalidOscPattern {
                        pattern: pattern.to_string(),
                        reason_zh: "字符类方括号不允许嵌套",
                    });
                }
                in_bracket = true;
            }
            ']' => {
                if !in_bracket {
                    return Err(OscQueryFeedbackError::InvalidOscPattern {
                        pattern: pattern.to_string(),
                        reason_zh: "存在未匹配的右方括号",
                    });
                }
                in_bracket = false;
            }
            '{' => {
                if in_brace {
                    return Err(OscQueryFeedbackError::InvalidOscPattern {
                        pattern: pattern.to_string(),
                        reason_zh: "分支花括号不允许嵌套",
                    });
                }
                in_brace = true;
            }
            '}' => {
                if !in_brace {
                    return Err(OscQueryFeedbackError::InvalidOscPattern {
                        pattern: pattern.to_string(),
                        reason_zh: "存在未匹配的右花括号",
                    });
                }
                in_brace = false;
            }
            _ => {}
        }
    }
    if in_bracket || in_brace {
        return Err(OscQueryFeedbackError::InvalidOscPattern {
            pattern: pattern.to_string(),
            reason_zh: "存在未闭合的括号表达式",
        });
    }
    Ok(())
}

pub fn osc_pattern_matches(pattern: &str, address: &str) -> Result<bool, OscQueryFeedbackError> {
    validate_osc_pattern(pattern)?;
    validate_osc_address(address)?;
    let p_segs: Vec<&str> = pattern.split('/').skip(1).collect();
    let a_segs: Vec<&str> = address.split('/').skip(1).collect();
    if p_segs.len() != a_segs.len() {
        return Ok(false);
    }
    for (p_seg, a_seg) in p_segs.iter().zip(a_segs.iter()) {
        if !match_segment(p_seg, a_seg) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn match_segment(pattern: &str, text: &str) -> bool {
    let p_chars: Vec<char> = pattern.chars().collect();
    let t_chars: Vec<char> = text.chars().collect();
    match_chars(&p_chars, &t_chars)
}

fn match_chars(pattern: &[char], text: &[char]) -> bool {
    if pattern.is_empty() {
        return text.is_empty();
    }
    match pattern[0] {
        '*' => {
            if match_chars(&pattern[1..], text) {
                return true;
            }
            if !text.is_empty() {
                return match_chars(pattern, &text[1..]);
            }
            false
        }
        '?' => !text.is_empty() && match_chars(&pattern[1..], &text[1..]),
        '[' => {
            let Some(close_idx) = pattern.iter().position(|&c| c == ']') else {
                return false;
            };
            if text.is_empty() {
                return false;
            }
            let inner = &pattern[1..close_idx];
            if char_class_matches(inner, text[0]) {
                match_chars(&pattern[close_idx + 1..], &text[1..])
            } else {
                false
            }
        }
        '{' => {
            let Some(close_idx) = pattern.iter().position(|&c| c == '}') else {
                return false;
            };
            let rest = &pattern[close_idx + 1..];
            let options = &pattern[1..close_idx];
            let mut start = 0_usize;
            while start <= options.len() {
                let end = options[start..]
                    .iter()
                    .position(|&c| c == ',')
                    .map(|rel| start + rel)
                    .unwrap_or(options.len());
                let candidate = &options[start..end];
                if text.len() >= candidate.len()
                    && &text[..candidate.len()] == candidate
                    && match_chars(rest, &text[candidate.len()..])
                {
                    return true;
                }
                if end == options.len() {
                    break;
                }
                start = end + 1;
            }
            false
        }
        literal => !text.is_empty() && text[0] == literal && match_chars(&pattern[1..], &text[1..]),
    }
}

fn char_class_matches(inner: &[char], target: char) -> bool {
    if inner.is_empty() {
        return false;
    }
    let (negated, body) = if inner[0] == '!' {
        (true, &inner[1..])
    } else {
        (false, inner)
    };
    let mut matched = false;
    let mut idx = 0_usize;
    while idx < body.len() {
        if idx + 2 < body.len() && body[idx + 1] == '-' {
            if target >= body[idx] && target <= body[idx + 2] {
                matched = true;
                break;
            }
            idx += 3;
        } else {
            if target == body[idx] {
                matched = true;
                break;
            }
            idx += 1;
        }
    }
    if negated { !matched } else { matched }
}

fn snapshot_from_descriptor(
    descriptor: &OscParamDescriptor,
    current_value: f64,
) -> OscQueryNodeSnapshot {
    OscQueryNodeSnapshot {
        address: descriptor.address.clone(),
        param_id: descriptor.param_id.clone(),
        description_zh: descriptor.description_zh.clone(),
        param_type: descriptor.param_type,
        access: descriptor.access,
        clip_mode: descriptor.clip_mode,
        unit_zh: descriptor.unit_zh.clone(),
        min_value: descriptor.min_value,
        max_value: descriptor.max_value,
        current_value,
        tags: descriptor.tags.clone(),
    }
}

fn apply_clip(value: f64, min_val: f64, max_val: f64, mode: OscClipMode) -> f64 {
    match mode {
        OscClipMode::None => value,
        OscClipMode::Low => value.max(min_val),
        OscClipMode::High => value.min(max_val),
        OscClipMode::Both => value.clamp(min_val, max_val),
    }
}

fn normalize_value(value: f64, min_val: f64, max_val: f64, mode: OscClipMode) -> f64 {
    let clipped = apply_clip(value, min_val, max_val, mode);
    let span = max_val - min_val;
    if span <= EPSILON {
        0.0
    } else {
        ((clipped - min_val) / span).clamp(0.0, 1.0)
    }
}

fn denormalize_value(norm: f64, min_val: f64, max_val: f64) -> f64 {
    min_val + norm.clamp(0.0, 1.0) * (max_val - min_val)
}

fn apply_curve(norm: f64, curve: FeedbackCurve, invert: bool) -> f64 {
    let x = norm.clamp(0.0, 1.0);
    let shaped = match curve {
        FeedbackCurve::Linear => x,
        FeedbackCurve::Exponential => x * x,
        FeedbackCurve::Logarithmic => x.sqrt(),
        FeedbackCurve::Decibel => {
            let db_range = 60.0_f64;
            if x <= EPSILON {
                0.0
            } else {
                let db = (x - 1.0) * db_range;
                10.0_f64.powf(db / 20.0).clamp(0.0, 1.0)
            }
        }
    };
    if invert { 1.0 - shaped } else { shaped }
}

fn inverse_curve(norm: f64, curve: FeedbackCurve, invert: bool) -> f64 {
    let y = if invert {
        1.0 - norm.clamp(0.0, 1.0)
    } else {
        norm.clamp(0.0, 1.0)
    };
    match curve {
        FeedbackCurve::Linear => y,
        FeedbackCurve::Exponential => y.sqrt(),
        FeedbackCurve::Logarithmic => y * y,
        FeedbackCurve::Decibel => {
            let db_range = 60.0_f64;
            if y <= 0.001 {
                0.0
            } else {
                let db = 20.0 * y.log10();
                (1.0 + db / db_range).clamp(0.0, 1.0)
            }
        }
    }
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn hash_str(hash: &mut u64, value: &str) {
    hash_usize(hash, value.len());
    hash_bytes(hash, value.as_bytes());
}

fn hash_usize(hash: &mut u64, value: usize) {
    hash_bytes(hash, &(value as u64).to_le_bytes());
}

#[cfg(test)]
mod tests;
