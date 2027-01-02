use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscFeedbackSpecError {
    EmptyAddress,
    InvalidAddressPrefix { address: String },
    AddressContainsWhitespace { address: String },
    AddressTooLong { length: usize, max_length: usize },
    InvalidRange { field: String },
    EmptyBindingId,
    EmptyTargetId,
    DuplicateBindingId { binding_id: String },
    DuplicateOscAddress { address: String },
    DuplicateTargetId { target_id: String },
    BindingNotFound { key: String },
    InvalidValue { detail: String },
    InvalidInterval { field: String },
    CapacityExceeded { current: usize, limit: usize },
    InvalidTouchOscLayout { detail: String },
    InvalidTypeTag { expected: String, actual: String },
    RateLimitExceeded { limit_per_sec: u32 },
}

impl fmt::Display for OscFeedbackSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAddress => write!(f, "OSC 地址不能为空"),
            Self::InvalidAddressPrefix { address } => {
                write!(f, "OSC 地址必须以斜杠开头：{address}")
            }
            Self::AddressContainsWhitespace { address } => {
                write!(f, "OSC 地址不能包含空白字符：{address}")
            }
            Self::AddressTooLong { length, max_length } => {
                write!(f, "OSC 地址长度 {length} 超出上限 {max_length}")
            }
            Self::InvalidRange { field } => {
                write!(f, "映射范围无效，最小值必须小于最大值且为有限数：{field}")
            }
            Self::EmptyBindingId => write!(f, "绑定标识不能为空"),
            Self::EmptyTargetId => write!(f, "参数目标标识不能为空"),
            Self::DuplicateBindingId { binding_id } => {
                write!(f, "绑定标识重复：{binding_id}")
            }
            Self::DuplicateOscAddress { address } => {
                write!(f, "OSC 地址已被绑定：{address}")
            }
            Self::DuplicateTargetId { target_id } => {
                write!(f, "参数目标标识已被绑定：{target_id}")
            }
            Self::BindingNotFound { key } => write!(f, "未找到对应的映射绑定：{key}"),
            Self::InvalidValue { detail } => write!(f, "数值无效：{detail}"),
            Self::InvalidInterval { field } => {
                write!(f, "时间窗口或节流间隔配置无效：{field}")
            }
            Self::CapacityExceeded { current, limit } => {
                write!(f, "映射数量 {current} 超出容量上限 {limit}")
            }
            Self::InvalidTouchOscLayout { detail } => {
                write!(f, "TouchOSC 布局配置无效：{detail}")
            }
            Self::InvalidTypeTag { expected, actual } => {
                write!(f, "OSC 参数类型不匹配，期望 {expected}，实际 {actual}")
            }
            Self::RateLimitExceeded { limit_per_sec } => {
                write!(f, "发送速率超出每秒上限 {limit_per_sec} 条")
            }
        }
    }
}

impl std::error::Error for OscFeedbackSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OscDirection {
    InboundOnly,
    OutboundOnly,
    Bidirectional,
}

impl OscDirection {
    pub fn allows_inbound(self) -> bool {
        matches!(self, Self::InboundOnly | Self::Bidirectional)
    }

    pub fn allows_outbound(self) -> bool {
        matches!(self, Self::OutboundOnly | Self::Bidirectional)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OscValueKind {
    FloatNormalized,
    Integer,
    BoolToggle,
    BoolMomentary,
    Trigger,
    StringLabel,
}

impl OscValueKind {
    pub fn type_label(self) -> &'static str {
        match self {
            Self::FloatNormalized => "float",
            Self::Integer => "int",
            Self::BoolToggle => "bool_toggle",
            Self::BoolMomentary => "bool_momentary",
            Self::Trigger => "trigger",
            Self::StringLabel => "string",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OscCurveKind {
    Linear,
    Logarithmic,
    Exponential,
    Stepped { steps: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TouchOscWidgetKind {
    FaderV,
    FaderH,
    RotaryV,
    RotaryH,
    Toggle,
    Push,
    XyPad,
    LabelV,
    LabelH,
    Encoder,
}

impl TouchOscWidgetKind {
    pub fn key_name(self) -> &'static str {
        match self {
            Self::FaderV => "faderv",
            Self::FaderH => "faderh",
            Self::RotaryV => "rotaryv",
            Self::RotaryH => "rotaryh",
            Self::Toggle => "toggle",
            Self::Push => "push",
            Self::XyPad => "xy",
            Self::LabelV => "labelv",
            Self::LabelH => "labelh",
            Self::Encoder => "encoder",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscValue {
    Float(f64),
    Int(i64),
    Bool(bool),
    Text(String),
}

impl OscValue {
    pub fn type_label(&self) -> &'static str {
        match self {
            Self::Float(_) => "float",
            Self::Int(_) => "int",
            Self::Bool(_) => "bool",
            Self::Text(_) => "string",
        }
    }

    pub fn as_numeric(&self) -> Result<f64, OscFeedbackSpecError> {
        match self {
            Self::Float(v) => {
                if v.is_finite() {
                    Ok(*v)
                } else {
                    Err(OscFeedbackSpecError::InvalidValue {
                        detail: "浮点数值必须为有限数".to_string(),
                    })
                }
            }
            Self::Int(v) => Ok(*v as f64),
            Self::Bool(v) => Ok(if *v { 1.0 } else { 0.0 }),
            Self::Text(_) => Err(OscFeedbackSpecError::InvalidTypeTag {
                expected: "numeric".to_string(),
                actual: "string".to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscMessage {
    pub address: String,
    pub value: OscValue,
    pub source_id: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackDecision {
    Dispatch,
    SuppressedEcho,
    SuppressedDeadband,
    SuppressedThrottled,
    SuppressedDirection,
    SuppressedRateLimit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscBindingSpec {
    pub binding_id: String,
    pub target_id: String,
    pub osc_address: String,
    pub direction: OscDirection,
    pub value_kind: OscValueKind,
    pub curve: OscCurveKind,
    pub widget_kind: TouchOscWidgetKind,
    pub host_min: f64,
    pub host_max: f64,
    pub osc_min: f64,
    pub osc_max: f64,
    pub feedback_epsilon: f64,
    pub throttle_interval_ms: u64,
    pub echo_suppression_ms: u64,
    pub color_tag: String,
    pub page_name: String,
}

impl OscBindingSpec {
    pub fn validate(&self) -> Result<(), OscFeedbackSpecError> {
        if self.binding_id.trim().is_empty() {
            return Err(OscFeedbackSpecError::EmptyBindingId);
        }
        if self.target_id.trim().is_empty() {
            return Err(OscFeedbackSpecError::EmptyTargetId);
        }
        validate_osc_address(&self.osc_address)?;
        if !self.host_min.is_finite()
            || !self.host_max.is_finite()
            || self.host_min >= self.host_max
        {
            return Err(OscFeedbackSpecError::InvalidRange {
                field: "host_range".to_string(),
            });
        }
        if !self.osc_min.is_finite() || !self.osc_max.is_finite() || self.osc_min >= self.osc_max {
            return Err(OscFeedbackSpecError::InvalidRange {
                field: "osc_range".to_string(),
            });
        }
        if !self.feedback_epsilon.is_finite() || self.feedback_epsilon < 0.0 {
            return Err(OscFeedbackSpecError::InvalidValue {
                detail: "反馈死区阈值必须为非负有限数".to_string(),
            });
        }
        if let OscCurveKind::Stepped { steps } = self.curve {
            if steps < 2 {
                return Err(OscFeedbackSpecError::InvalidRange {
                    field: "curve_steps".to_string(),
                });
            }
        }
        if self.throttle_interval_ms > 60_000 {
            return Err(OscFeedbackSpecError::InvalidInterval {
                field: "throttle_interval_ms".to_string(),
            });
        }
        if self.echo_suppression_ms > 60_000 {
            return Err(OscFeedbackSpecError::InvalidInterval {
                field: "echo_suppression_ms".to_string(),
            });
        }
        if self.page_name.trim().is_empty() {
            return Err(OscFeedbackSpecError::InvalidTouchOscLayout {
                detail: "页面名称不能为空".to_string(),
            });
        }
        Ok(())
    }

    pub fn osc_to_host(&self, osc_value: f64) -> Result<f64, OscFeedbackSpecError> {
        if !osc_value.is_finite() {
            return Err(OscFeedbackSpecError::InvalidValue {
                detail: "输入的 OSC 数值必须为有限数".to_string(),
            });
        }
        let span = self.osc_max - self.osc_min;
        let norm = ((osc_value - self.osc_min) / span).clamp(0.0, 1.0);
        let curved = apply_forward_curve(norm, self.curve);
        Ok(self.host_min + curved * (self.host_max - self.host_min))
    }

    pub fn host_to_osc(&self, host_value: f64) -> Result<f64, OscFeedbackSpecError> {
        if !host_value.is_finite() {
            return Err(OscFeedbackSpecError::InvalidValue {
                detail: "宿主参数值必须为有限数".to_string(),
            });
        }
        let span = self.host_max - self.host_min;
        let norm = ((host_value - self.host_min) / span).clamp(0.0, 1.0);
        let curved = apply_inverse_curve(norm, self.curve);
        Ok(self.osc_min + curved * (self.osc_max - self.osc_min))
    }

    pub fn format_osc_value(&self, numeric: f64) -> OscValue {
        match self.value_kind {
            OscValueKind::BoolToggle | OscValueKind::BoolMomentary | OscValueKind::Trigger => {
                let midpoint = self.osc_min + (self.osc_max - self.osc_min) * 0.5;
                OscValue::Bool(numeric >= midpoint)
            }
            OscValueKind::Integer => OscValue::Int(numeric.round() as i64),
            OscValueKind::FloatNormalized => OscValue::Float(numeric),
            OscValueKind::StringLabel => OscValue::Text(format!("{numeric:.3}")),
        }
    }
}

pub fn validate_osc_address(address: &str) -> Result<(), OscFeedbackSpecError> {
    if address.is_empty() {
        return Err(OscFeedbackSpecError::EmptyAddress);
    }
    if !address.starts_with('/') {
        return Err(OscFeedbackSpecError::InvalidAddressPrefix {
            address: address.to_string(),
        });
    }
    if address.chars().any(char::is_whitespace) {
        return Err(OscFeedbackSpecError::AddressContainsWhitespace {
            address: address.to_string(),
        });
    }
    if address.len() > 128 {
        return Err(OscFeedbackSpecError::AddressTooLong {
            length: address.len(),
            max_length: 128,
        });
    }
    Ok(())
}

fn apply_forward_curve(norm: f64, curve: OscCurveKind) -> f64 {
    let clamped = norm.clamp(0.0, 1.0);
    match curve {
        OscCurveKind::Linear => clamped,
        OscCurveKind::Exponential => clamped * clamped,
        OscCurveKind::Logarithmic => {
            let scaled = (clamped * 9.0 + 1.0).log10();
            scaled.clamp(0.0, 1.0)
        }
        OscCurveKind::Stepped { steps } => {
            let max_step = f64::from(steps.saturating_sub(1).max(1));
            (clamped * max_step).round() / max_step
        }
    }
}

fn apply_inverse_curve(norm: f64, curve: OscCurveKind) -> f64 {
    let clamped = norm.clamp(0.0, 1.0);
    match curve {
        OscCurveKind::Linear => clamped,
        OscCurveKind::Exponential => clamped.sqrt(),
        OscCurveKind::Logarithmic => ((10.0_f64.powf(clamped) - 1.0) / 9.0).clamp(0.0, 1.0),
        OscCurveKind::Stepped { steps } => {
            let max_step = f64::from(steps.saturating_sub(1).max(1));
            (clamped * max_step).round() / max_step
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscFeedbackMap {
    bindings_by_id: BTreeMap<String, OscBindingSpec>,
    id_by_address: BTreeMap<String, String>,
    id_by_target: BTreeMap<String, String>,
    max_bindings: usize,
}

impl OscFeedbackMap {
    pub fn new(max_bindings: usize) -> Result<Self, OscFeedbackSpecError> {
        if max_bindings == 0 {
            return Err(OscFeedbackSpecError::CapacityExceeded {
                current: 0,
                limit: 0,
            });
        }
        Ok(Self {
            bindings_by_id: BTreeMap::new(),
            id_by_address: BTreeMap::new(),
            id_by_target: BTreeMap::new(),
            max_bindings,
        })
    }

    pub fn insert(&mut self, spec: OscBindingSpec) -> Result<(), OscFeedbackSpecError> {
        spec.validate()?;
        if self.bindings_by_id.len() >= self.max_bindings {
            return Err(OscFeedbackSpecError::CapacityExceeded {
                current: self.bindings_by_id.len() + 1,
                limit: self.max_bindings,
            });
        }
        if self.bindings_by_id.contains_key(&spec.binding_id) {
            return Err(OscFeedbackSpecError::DuplicateBindingId {
                binding_id: spec.binding_id,
            });
        }
        if self.id_by_address.contains_key(&spec.osc_address) {
            return Err(OscFeedbackSpecError::DuplicateOscAddress {
                address: spec.osc_address,
            });
        }
        if self.id_by_target.contains_key(&spec.target_id) {
            return Err(OscFeedbackSpecError::DuplicateTargetId {
                target_id: spec.target_id,
            });
        }
        self.id_by_address
            .insert(spec.osc_address.clone(), spec.binding_id.clone());
        self.id_by_target
            .insert(spec.target_id.clone(), spec.binding_id.clone());
        self.bindings_by_id.insert(spec.binding_id.clone(), spec);
        Ok(())
    }

    pub fn remove_by_id(
        &mut self,
        binding_id: &str,
    ) -> Result<OscBindingSpec, OscFeedbackSpecError> {
        let removed = self.bindings_by_id.remove(binding_id).ok_or_else(|| {
            OscFeedbackSpecError::BindingNotFound {
                key: binding_id.to_string(),
            }
        })?;
        self.id_by_address.remove(&removed.osc_address);
        self.id_by_target.remove(&removed.target_id);
        Ok(removed)
    }

    pub fn len(&self) -> usize {
        self.bindings_by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings_by_id.is_empty()
    }

    pub fn get_by_id(&self, binding_id: &str) -> Option<&OscBindingSpec> {
        self.bindings_by_id.get(binding_id)
    }

    pub fn get_by_address(&self, address: &str) -> Option<&OscBindingSpec> {
        self.id_by_address
            .get(address)
            .and_then(|id| self.bindings_by_id.get(id))
    }

    pub fn get_by_target(&self, target_id: &str) -> Option<&OscBindingSpec> {
        self.id_by_target
            .get(target_id)
            .and_then(|id| self.bindings_by_id.get(id))
    }

    pub fn bindings(&self) -> &BTreeMap<String, OscBindingSpec> {
        &self.bindings_by_id
    }

    pub fn page_bindings(&self, page_name: &str) -> Vec<&OscBindingSpec> {
        self.bindings_by_id
            .values()
            .filter(|spec| spec.page_name == page_name)
            .collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct BindingRuntimeState {
    last_inbound_ms: Option<u64>,
    last_inbound_osc: Option<f64>,
    last_inbound_source: String,
    last_outbound_ms: Option<u64>,
    last_outbound_osc: Option<f64>,
    last_host_value: Option<f64>,
    pending_outbound: Option<(f64, u64)>,
    dispatched_inbound_count: u64,
    dispatched_outbound_count: u64,
    suppressed_echo_count: u64,
    suppressed_deadband_count: u64,
    suppressed_throttle_count: u64,
    suppressed_rate_limit_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackDiagnostics {
    pub binding_count: usize,
    pub dispatched_inbound_total: u64,
    pub dispatched_outbound_total: u64,
    pub suppressed_echo_total: u64,
    pub suppressed_deadband_total: u64,
    pub suppressed_throttle_total: u64,
    pub suppressed_rate_limit_total: u64,
    pub pending_outbound_count: usize,
}

#[derive(Debug, Clone)]
pub struct OscFeedbackRouter {
    map: OscFeedbackMap,
    states: BTreeMap<String, BindingRuntimeState>,
    default_echo_window_ms: u64,
    global_max_msgs_per_sec: u32,
    recent_outbound_timestamps: Vec<u64>,
}

impl OscFeedbackRouter {
    pub fn new(
        map: OscFeedbackMap,
        default_echo_window_ms: u64,
        global_max_msgs_per_sec: u32,
    ) -> Result<Self, OscFeedbackSpecError> {
        if default_echo_window_ms > 60_000 {
            return Err(OscFeedbackSpecError::InvalidInterval {
                field: "default_echo_window_ms".to_string(),
            });
        }
        if global_max_msgs_per_sec == 0 {
            return Err(OscFeedbackSpecError::RateLimitExceeded { limit_per_sec: 0 });
        }
        Ok(Self {
            map,
            states: BTreeMap::new(),
            default_echo_window_ms,
            global_max_msgs_per_sec,
            recent_outbound_timestamps: Vec::new(),
        })
    }

    pub fn map(&self) -> &OscFeedbackMap {
        &self.map
    }

    pub fn reset_runtime(&mut self) {
        self.states.clear();
        self.recent_outbound_timestamps.clear();
    }

    pub fn process_inbound(
        &mut self,
        msg: &OscMessage,
    ) -> Result<(FeedbackDecision, Option<f64>), OscFeedbackSpecError> {
        validate_osc_address(&msg.address)?;
        let spec = self
            .map
            .get_by_address(&msg.address)
            .cloned()
            .ok_or_else(|| OscFeedbackSpecError::BindingNotFound {
                key: msg.address.clone(),
            })?;
        let state = self.states.entry(spec.binding_id.clone()).or_default();
        if !spec.direction.allows_inbound() {
            return Ok((FeedbackDecision::SuppressedDirection, None));
        }
        let osc_numeric = msg.value.as_numeric()?;
        let host_value = spec.osc_to_host(osc_numeric)?;
        if let Some(prev_osc) = state.last_inbound_osc {
            if (osc_numeric - prev_osc).abs() <= spec.feedback_epsilon
                && state.last_inbound_source == msg.source_id
            {
                state.last_inbound_ms = Some(msg.timestamp_ms);
                state.suppressed_deadband_count += 1;
                return Ok((FeedbackDecision::SuppressedDeadband, None));
            }
        }
        state.last_inbound_ms = Some(msg.timestamp_ms);
        state.last_inbound_osc = Some(osc_numeric);
        state.last_inbound_source = msg.source_id.clone();
        state.last_host_value = Some(host_value);
        state.pending_outbound = None;
        state.dispatched_inbound_count += 1;
        Ok((FeedbackDecision::Dispatch, Some(host_value)))
    }

    pub fn process_host_change(
        &mut self,
        target_id: &str,
        host_value: f64,
        timestamp_ms: u64,
    ) -> Result<(FeedbackDecision, Option<OscMessage>), OscFeedbackSpecError> {
        let spec = self.map.get_by_target(target_id).cloned().ok_or_else(|| {
            OscFeedbackSpecError::BindingNotFound {
                key: target_id.to_string(),
            }
        })?;
        if !spec.direction.allows_outbound() {
            return Ok((FeedbackDecision::SuppressedDirection, None));
        }
        let osc_numeric = spec.host_to_osc(host_value)?;
        self.prune_rate_window(timestamp_ms);
        let rate_full =
            self.recent_outbound_timestamps.len() >= self.global_max_msgs_per_sec as usize;
        let state = self.states.entry(spec.binding_id.clone()).or_default();
        let echo_window = if spec.echo_suppression_ms > 0 {
            spec.echo_suppression_ms
        } else {
            self.default_echo_window_ms
        };
        if let (Some(in_ms), Some(in_osc)) = (state.last_inbound_ms, state.last_inbound_osc) {
            if timestamp_ms.saturating_sub(in_ms) <= echo_window
                && (osc_numeric - in_osc).abs() <= spec.feedback_epsilon
            {
                state.suppressed_echo_count += 1;
                state.pending_outbound = None;
                return Ok((FeedbackDecision::SuppressedEcho, None));
            }
        }
        if let Some(prev_out_osc) = state.last_outbound_osc {
            if (osc_numeric - prev_out_osc).abs() <= spec.feedback_epsilon {
                state.suppressed_deadband_count += 1;
                return Ok((FeedbackDecision::SuppressedDeadband, None));
            }
        }
        if let Some(prev_out_ms) = state.last_outbound_ms {
            if timestamp_ms.saturating_sub(prev_out_ms) < spec.throttle_interval_ms {
                state.pending_outbound = Some((osc_numeric, timestamp_ms));
                state.suppressed_throttle_count += 1;
                return Ok((FeedbackDecision::SuppressedThrottled, None));
            }
        }
        if rate_full {
            state.pending_outbound = Some((osc_numeric, timestamp_ms));
            state.suppressed_rate_limit_count += 1;
            return Ok((FeedbackDecision::SuppressedRateLimit, None));
        }
        state.last_outbound_ms = Some(timestamp_ms);
        state.last_outbound_osc = Some(osc_numeric);
        state.last_host_value = Some(host_value);
        state.pending_outbound = None;
        state.dispatched_outbound_count += 1;
        self.recent_outbound_timestamps.push(timestamp_ms);
        let value = spec.format_osc_value(osc_numeric);
        let msg = OscMessage {
            address: spec.osc_address,
            value,
            source_id: "daw_host".to_string(),
            timestamp_ms,
        };
        Ok((FeedbackDecision::Dispatch, Some(msg)))
    }

    pub fn flush_pending(&mut self, now_ms: u64) -> Vec<OscMessage> {
        self.prune_rate_window(now_ms);
        let mut out = Vec::new();
        let ids: Vec<String> = self.states.keys().cloned().collect();
        for binding_id in ids {
            if self.recent_outbound_timestamps.len() >= self.global_max_msgs_per_sec as usize {
                break;
            }
            let Some(spec) = self.map.get_by_id(&binding_id).cloned() else {
                continue;
            };
            let Some(state) = self.states.get_mut(&binding_id) else {
                continue;
            };
            let Some((pending_osc, _queued_ms)) = state.pending_outbound else {
                continue;
            };
            if let Some(prev_out_ms) = state.last_outbound_ms {
                if now_ms.saturating_sub(prev_out_ms) < spec.throttle_interval_ms {
                    continue;
                }
            }
            let echo_window = if spec.echo_suppression_ms > 0 {
                spec.echo_suppression_ms
            } else {
                self.default_echo_window_ms
            };
            if let (Some(in_ms), Some(in_osc)) = (state.last_inbound_ms, state.last_inbound_osc) {
                if now_ms.saturating_sub(in_ms) <= echo_window
                    && (pending_osc - in_osc).abs() <= spec.feedback_epsilon
                {
                    state.suppressed_echo_count += 1;
                    state.pending_outbound = None;
                    continue;
                }
            }
            state.last_outbound_ms = Some(now_ms);
            state.last_outbound_osc = Some(pending_osc);
            state.pending_outbound = None;
            state.dispatched_outbound_count += 1;
            self.recent_outbound_timestamps.push(now_ms);
            let value = spec.format_osc_value(pending_osc);
            out.push(OscMessage {
                address: spec.osc_address,
                value,
                source_id: "daw_host".to_string(),
                timestamp_ms: now_ms,
            });
        }
        out
    }

    pub fn sync_all_snapshot(
        &mut self,
        host_values: &BTreeMap<String, f64>,
        now_ms: u64,
    ) -> Result<Vec<OscMessage>, OscFeedbackSpecError> {
        let mut out = Vec::new();
        for (target_id, host_value) in host_values {
            if !self.map.get_by_target(target_id).is_some() {
                continue;
            }
            let (decision, msg) = self.process_host_change(target_id, *host_value, now_ms)?;
            if decision == FeedbackDecision::Dispatch {
                if let Some(m) = msg {
                    out.push(m);
                }
            }
        }
        Ok(out)
    }

    pub fn diagnostics(&self) -> FeedbackDiagnostics {
        let mut dispatched_inbound_total = 0_u64;
        let mut dispatched_outbound_total = 0_u64;
        let mut suppressed_echo_total = 0_u64;
        let mut suppressed_deadband_total = 0_u64;
        let mut suppressed_throttle_total = 0_u64;
        let mut suppressed_rate_limit_total = 0_u64;
        let mut pending_outbound_count = 0_usize;
        for state in self.states.values() {
            dispatched_inbound_total += state.dispatched_inbound_count;
            dispatched_outbound_total += state.dispatched_outbound_count;
            suppressed_echo_total += state.suppressed_echo_count;
            suppressed_deadband_total += state.suppressed_deadband_count;
            suppressed_throttle_total += state.suppressed_throttle_count;
            suppressed_rate_limit_total += state.suppressed_rate_limit_count;
            if state.pending_outbound.is_some() {
                pending_outbound_count += 1;
            }
        }
        FeedbackDiagnostics {
            binding_count: self.map.len(),
            dispatched_inbound_total,
            dispatched_outbound_total,
            suppressed_echo_total,
            suppressed_deadband_total,
            suppressed_throttle_total,
            suppressed_rate_limit_total,
            pending_outbound_count,
        }
    }

    fn prune_rate_window(&mut self, now_ms: u64) {
        self.recent_outbound_timestamps
            .retain(|ts| now_ms.saturating_sub(*ts) < 1_000);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchOscPageSummary {
    pub page_name: String,
    pub binding_count: usize,
    pub bidirectional_count: usize,
    pub inbound_only_count: usize,
    pub outbound_only_count: usize,
    pub widget_counts: BTreeMap<String, usize>,
}

pub fn build_page_summaries(map: &OscFeedbackMap) -> BTreeMap<String, TouchOscPageSummary> {
    let mut summaries: BTreeMap<String, TouchOscPageSummary> = BTreeMap::new();
    for spec in map.bindings().values() {
        let entry =
            summaries
                .entry(spec.page_name.clone())
                .or_insert_with(|| TouchOscPageSummary {
                    page_name: spec.page_name.clone(),
                    binding_count: 0,
                    bidirectional_count: 0,
                    inbound_only_count: 0,
                    outbound_only_count: 0,
                    widget_counts: BTreeMap::new(),
                });
        entry.binding_count += 1;
        match spec.direction {
            OscDirection::Bidirectional => entry.bidirectional_count += 1,
            OscDirection::InboundOnly => entry.inbound_only_count += 1,
            OscDirection::OutboundOnly => entry.outbound_only_count += 1,
        }
        let widget_key = spec.widget_kind.key_name().to_string();
        *entry.widget_counts.entry(widget_key).or_insert(0) += 1;
    }
    summaries
}

pub fn build_default_mixer_map(track_count: usize) -> Result<OscFeedbackMap, OscFeedbackSpecError> {
    if track_count == 0 || track_count > 64 {
        return Err(OscFeedbackSpecError::InvalidTouchOscLayout {
            detail: "混音台轨道数必须在 1 到 64 之间".to_string(),
        });
    }
    let mut map = OscFeedbackMap::new(track_count * 4)?;
    for idx in 1..=track_count {
        map.insert(OscBindingSpec {
            binding_id: format!("trk_{idx}_fader"),
            target_id: format!("track.{idx}.volume_db"),
            osc_address: format!("/mixer/track/{idx}/fader"),
            direction: OscDirection::Bidirectional,
            value_kind: OscValueKind::FloatNormalized,
            curve: OscCurveKind::Logarithmic,
            widget_kind: TouchOscWidgetKind::FaderV,
            host_min: -60.0,
            host_max: 6.0,
            osc_min: 0.0,
            osc_max: 1.0,
            feedback_epsilon: 0.002,
            throttle_interval_ms: 16,
            echo_suppression_ms: 120,
            color_tag: "blue".to_string(),
            page_name: "mixer".to_string(),
        })?;
        map.insert(OscBindingSpec {
            binding_id: format!("trk_{idx}_pan"),
            target_id: format!("track.{idx}.pan"),
            osc_address: format!("/mixer/track/{idx}/pan"),
            direction: OscDirection::Bidirectional,
            value_kind: OscValueKind::FloatNormalized,
            curve: OscCurveKind::Linear,
            widget_kind: TouchOscWidgetKind::RotaryH,
            host_min: -1.0,
            host_max: 1.0,
            osc_min: 0.0,
            osc_max: 1.0,
            feedback_epsilon: 0.005,
            throttle_interval_ms: 20,
            echo_suppression_ms: 120,
            color_tag: "yellow".to_string(),
            page_name: "mixer".to_string(),
        })?;
        map.insert(OscBindingSpec {
            binding_id: format!("trk_{idx}_mute"),
            target_id: format!("track.{idx}.mute"),
            osc_address: format!("/mixer/track/{idx}/mute"),
            direction: OscDirection::Bidirectional,
            value_kind: OscValueKind::BoolToggle,
            curve: OscCurveKind::Linear,
            widget_kind: TouchOscWidgetKind::Toggle,
            host_min: 0.0,
            host_max: 1.0,
            osc_min: 0.0,
            osc_max: 1.0,
            feedback_epsilon: 0.0,
            throttle_interval_ms: 10,
            echo_suppression_ms: 100,
            color_tag: "red".to_string(),
            page_name: "mixer".to_string(),
        })?;
        map.insert(OscBindingSpec {
            binding_id: format!("trk_{idx}_meter"),
            target_id: format!("track.{idx}.meter_peak"),
            osc_address: format!("/mixer/track/{idx}/meter"),
            direction: OscDirection::OutboundOnly,
            value_kind: OscValueKind::FloatNormalized,
            curve: OscCurveKind::Linear,
            widget_kind: TouchOscWidgetKind::LabelV,
            host_min: -60.0,
            host_max: 0.0,
            osc_min: 0.0,
            osc_max: 1.0,
            feedback_epsilon: 0.01,
            throttle_interval_ms: 33,
            echo_suppression_ms: 0,
            color_tag: "green".to_string(),
            page_name: "meters".to_string(),
        })?;
    }
    Ok(map)
}

#[cfg(test)]
mod tests;
