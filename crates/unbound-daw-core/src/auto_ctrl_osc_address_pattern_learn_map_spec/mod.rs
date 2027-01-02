use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscLearnSpecError {
    EmptyIdentifier(String),
    InvalidAddress(String),
    InvalidPattern(String),
    InvalidRange(String),
    NonFiniteValue(String),
    ValueOutOfRange(String),
    InvalidCurve(String),
    InvalidThrottle(String),
    InvalidTimeout(String),
    DuplicateBinding(String),
    BindingNotFound(String),
}

impl fmt::Display for OscLearnSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(name) => write!(f, "标识符不能为空：{name}"),
            Self::InvalidAddress(detail) => write!(f, "无效的 OSC 地址：{detail}"),
            Self::InvalidPattern(detail) => write!(f, "无效的 OSC 地址模式：{detail}"),
            Self::InvalidRange(detail) => write!(f, "无效的数值区间：{detail}"),
            Self::NonFiniteValue(name) => write!(f, "数值必须为有限浮点数：{name}"),
            Self::ValueOutOfRange(detail) => write!(f, "输入数值超出允许区间：{detail}"),
            Self::InvalidCurve(detail) => write!(f, "无效的映射曲线配置：{detail}"),
            Self::InvalidThrottle(detail) => write!(f, "无效的反馈节流配置：{detail}"),
            Self::InvalidTimeout(detail) => write!(f, "无效的学习超时配置：{detail}"),
            Self::DuplicateBinding(id) => write!(f, "绑定标识已存在：{id}"),
            Self::BindingNotFound(id) => write!(f, "未找到对应绑定标识：{id}"),
        }
    }
}

impl Error for OscLearnSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscMappingCurve {
    Linear,
    Logarithmic,
    Stepped { steps: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OscValueMapping {
    pub input_min: f64,
    pub input_max: f64,
    pub target_min: f64,
    pub target_max: f64,
    pub curve: OscMappingCurve,
    pub clamp: bool,
    pub invert: bool,
}

impl OscValueMapping {
    pub fn validate(&self) -> Result<(), OscLearnSpecError> {
        if !self.input_min.is_finite() {
            return Err(OscLearnSpecError::NonFiniteValue("input_min".to_string()));
        }
        if !self.input_max.is_finite() {
            return Err(OscLearnSpecError::NonFiniteValue("input_max".to_string()));
        }
        if !self.target_min.is_finite() {
            return Err(OscLearnSpecError::NonFiniteValue("target_min".to_string()));
        }
        if !self.target_max.is_finite() {
            return Err(OscLearnSpecError::NonFiniteValue("target_max".to_string()));
        }
        if self.input_max <= self.input_min {
            return Err(OscLearnSpecError::InvalidRange(
                "输入区间上限必须大于下限".to_string(),
            ));
        }
        if self.target_max <= self.target_min {
            return Err(OscLearnSpecError::InvalidRange(
                "目标区间上限必须大于下限".to_string(),
            ));
        }
        match self.curve {
            OscMappingCurve::Linear => Ok(()),
            OscMappingCurve::Logarithmic => {
                if self.target_min <= 0.0 || self.target_max <= 0.0 {
                    return Err(OscLearnSpecError::InvalidCurve(
                        "对数映射的目标区间下限与上限必须均大于 0".to_string(),
                    ));
                }
                Ok(())
            }
            OscMappingCurve::Stepped { steps } => {
                if steps < 2 {
                    return Err(OscLearnSpecError::InvalidCurve(
                        "步进映射的步数必须至少为 2".to_string(),
                    ));
                }
                Ok(())
            }
        }
    }

    pub fn map_input_to_target(&self, raw: f64) -> Result<f64, OscLearnSpecError> {
        self.validate()?;
        if !raw.is_finite() {
            return Err(OscLearnSpecError::NonFiniteValue("raw".to_string()));
        }
        let value = if self.clamp {
            raw.clamp(self.input_min, self.input_max)
        } else if raw < self.input_min || raw > self.input_max {
            return Err(OscLearnSpecError::ValueOutOfRange(format!(
                "{raw} 不在 [{}, {}] 内",
                self.input_min, self.input_max
            )));
        } else {
            raw
        };
        let mut norm = (value - self.input_min) / (self.input_max - self.input_min);
        if self.invert {
            norm = 1.0 - norm;
        }
        let mapped = match self.curve {
            OscMappingCurve::Linear => self.target_min + (self.target_max - self.target_min) * norm,
            OscMappingCurve::Logarithmic => {
                let ratio = self.target_max / self.target_min;
                self.target_min * ratio.powf(norm)
            }
            OscMappingCurve::Stepped { steps } => {
                let max_index = f64::from(steps - 1);
                let quantized = (norm * max_index).round() / max_index;
                self.target_min + (self.target_max - self.target_min) * quantized
            }
        };
        if !mapped.is_finite() {
            return Err(OscLearnSpecError::NonFiniteValue("mapped".to_string()));
        }
        Ok(mapped)
    }

    pub fn map_target_to_input(&self, target: f64) -> Result<f64, OscLearnSpecError> {
        self.validate()?;
        if !target.is_finite() {
            return Err(OscLearnSpecError::NonFiniteValue("target".to_string()));
        }
        let value = if self.clamp {
            target.clamp(self.target_min, self.target_max)
        } else if target < self.target_min || target > self.target_max {
            return Err(OscLearnSpecError::ValueOutOfRange(format!(
                "{target} 不在 [{}, {}] 内",
                self.target_min, self.target_max
            )));
        } else {
            target
        };
        let mut norm = match self.curve {
            OscMappingCurve::Linear => {
                (value - self.target_min) / (self.target_max - self.target_min)
            }
            OscMappingCurve::Logarithmic => {
                let span = (self.target_max / self.target_min).ln();
                (value / self.target_min).ln() / span
            }
            OscMappingCurve::Stepped { steps } => {
                let max_index = f64::from(steps - 1);
                let raw_norm = (value - self.target_min) / (self.target_max - self.target_min);
                (raw_norm * max_index).round() / max_index
            }
        };
        if self.invert {
            norm = 1.0 - norm;
        }
        let input = self.input_min + (self.input_max - self.input_min) * norm;
        if !input.is_finite() {
            return Err(OscLearnSpecError::NonFiniteValue("input".to_string()));
        }
        Ok(input)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OscFeedbackThrottleConfig {
    pub min_interval_ms: u64,
    pub min_delta: f64,
    pub echo_suppression_ms: u64,
}

impl OscFeedbackThrottleConfig {
    pub fn validate(&self) -> Result<(), OscLearnSpecError> {
        if !self.min_delta.is_finite() {
            return Err(OscLearnSpecError::NonFiniteValue("min_delta".to_string()));
        }
        if self.min_delta < 0.0 {
            return Err(OscLearnSpecError::InvalidThrottle(
                "最小变化阈值不能为负数".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscThrottleDecision {
    Send,
    DropEchoSuppression,
    DropInterval,
    DropDelta,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OscFeedbackState {
    pub last_sent_at_ms: Option<u64>,
    pub last_sent_value: Option<f64>,
    pub last_inbound_at_ms: Option<u64>,
    pub suppressed_count: u64,
}

impl OscFeedbackState {
    pub fn decide_send(
        &self,
        config: &OscFeedbackThrottleConfig,
        value: f64,
        now_ms: u64,
    ) -> Result<OscThrottleDecision, OscLearnSpecError> {
        config.validate()?;
        if !value.is_finite() {
            return Err(OscLearnSpecError::NonFiniteValue("value".to_string()));
        }
        if let Some(last_inbound) = self.last_inbound_at_ms
            && now_ms.saturating_sub(last_inbound) < config.echo_suppression_ms
        {
            return Ok(OscThrottleDecision::DropEchoSuppression);
        }
        if let Some(last_sent_at) = self.last_sent_at_ms
            && now_ms.saturating_sub(last_sent_at) < config.min_interval_ms
        {
            return Ok(OscThrottleDecision::DropInterval);
        }
        if let Some(last_value) = self.last_sent_value
            && (value - last_value).abs() < config.min_delta
        {
            return Ok(OscThrottleDecision::DropDelta);
        }
        Ok(OscThrottleDecision::Send)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscParameterBinding {
    pub binding_id: String,
    pub address_pattern: String,
    pub parameter_id: String,
    pub mapping: OscValueMapping,
    pub throttle: OscFeedbackThrottleConfig,
    pub enabled: bool,
    pub feedback_enabled: bool,
}

impl OscParameterBinding {
    pub fn validate(&self) -> Result<(), OscLearnSpecError> {
        if self.binding_id.trim().is_empty() {
            return Err(OscLearnSpecError::EmptyIdentifier("binding_id".to_string()));
        }
        if self.parameter_id.trim().is_empty() {
            return Err(OscLearnSpecError::EmptyIdentifier(
                "parameter_id".to_string(),
            ));
        }
        validate_osc_pattern(&self.address_pattern)?;
        self.mapping.validate()?;
        self.throttle.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscLearnSession {
    Idle,
    Armed {
        parameter_id: String,
        started_at_ms: u64,
        timeout_ms: u64,
    },
    Captured {
        parameter_id: String,
        address: String,
        captured_at_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscMappedUpdate {
    pub binding_id: String,
    pub parameter_id: String,
    pub address: String,
    pub raw_value: f64,
    pub target_value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscFeedbackPacket {
    pub binding_id: String,
    pub parameter_id: String,
    pub address_pattern: String,
    pub target_value: f64,
    pub osc_value: f64,
    pub sent_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct OscLearnMapRegistry {
    bindings: BTreeMap<String, OscParameterBinding>,
    feedback_states: BTreeMap<String, OscFeedbackState>,
    learn_session: Option<OscLearnSession>,
}

impl OscLearnMapRegistry {
    pub fn new() -> Self {
        Self {
            bindings: BTreeMap::new(),
            feedback_states: BTreeMap::new(),
            learn_session: Some(OscLearnSession::Idle),
        }
    }

    pub fn register_binding(
        &mut self,
        binding: OscParameterBinding,
    ) -> Result<(), OscLearnSpecError> {
        binding.validate()?;
        if self.bindings.contains_key(&binding.binding_id) {
            return Err(OscLearnSpecError::DuplicateBinding(binding.binding_id));
        }
        let id = binding.binding_id.clone();
        self.bindings.insert(id.clone(), binding);
        self.feedback_states.insert(id, OscFeedbackState::default());
        Ok(())
    }

    pub fn remove_binding(
        &mut self,
        binding_id: &str,
    ) -> Result<OscParameterBinding, OscLearnSpecError> {
        let removed = self
            .bindings
            .remove(binding_id)
            .ok_or_else(|| OscLearnSpecError::BindingNotFound(binding_id.to_string()))?;
        self.feedback_states.remove(binding_id);
        Ok(removed)
    }

    pub fn set_binding_enabled(
        &mut self,
        binding_id: &str,
        enabled: bool,
    ) -> Result<(), OscLearnSpecError> {
        let binding = self
            .bindings
            .get_mut(binding_id)
            .ok_or_else(|| OscLearnSpecError::BindingNotFound(binding_id.to_string()))?;
        binding.enabled = enabled;
        Ok(())
    }

    pub fn get_binding(&self, binding_id: &str) -> Option<&OscParameterBinding> {
        self.bindings.get(binding_id)
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn mapped_parameter_ids(&self) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        for binding in self.bindings.values() {
            ids.insert(binding.parameter_id.clone());
        }
        ids
    }

    pub fn learn_session(&self) -> &OscLearnSession {
        match self.learn_session.as_ref() {
            Some(session) => session,
            None => &OscLearnSession::Idle,
        }
    }

    pub fn arm_learn(
        &mut self,
        parameter_id: &str,
        now_ms: u64,
        timeout_ms: u64,
    ) -> Result<(), OscLearnSpecError> {
        if parameter_id.trim().is_empty() {
            return Err(OscLearnSpecError::EmptyIdentifier(
                "parameter_id".to_string(),
            ));
        }
        if timeout_ms == 0 {
            return Err(OscLearnSpecError::InvalidTimeout(
                "学习超时时长必须大于 0 毫秒".to_string(),
            ));
        }
        self.learn_session = Some(OscLearnSession::Armed {
            parameter_id: parameter_id.to_string(),
            started_at_ms: now_ms,
            timeout_ms,
        });
        Ok(())
    }

    pub fn cancel_learn(&mut self) {
        self.learn_session = Some(OscLearnSession::Idle);
    }

    pub fn find_matching_bindings(&self, address: &str) -> Result<Vec<String>, OscLearnSpecError> {
        validate_osc_address(address)?;
        let mut matched = Vec::new();
        for binding in self.bindings.values() {
            if binding.enabled && osc_pattern_matches(&binding.address_pattern, address)? {
                matched.push(binding.binding_id.clone());
            }
        }
        Ok(matched)
    }

    pub fn ingest_incoming(
        &mut self,
        address: &str,
        raw_value: f64,
        now_ms: u64,
    ) -> Result<Vec<OscMappedUpdate>, OscLearnSpecError> {
        validate_osc_address(address)?;
        if !raw_value.is_finite() {
            return Err(OscLearnSpecError::NonFiniteValue("raw_value".to_string()));
        }

        if let Some(OscLearnSession::Armed {
            parameter_id,
            started_at_ms,
            timeout_ms,
        }) = self.learn_session.clone()
        {
            if now_ms.saturating_sub(started_at_ms) >= timeout_ms {
                self.learn_session = Some(OscLearnSession::Idle);
            } else {
                self.learn_session = Some(OscLearnSession::Captured {
                    parameter_id,
                    address: address.to_string(),
                    captured_at_ms: now_ms,
                });
            }
        }

        let mut updates = Vec::new();
        for (binding_id, binding) in &self.bindings {
            if !binding.enabled {
                continue;
            }
            if !osc_pattern_matches(&binding.address_pattern, address)? {
                continue;
            }
            let target_value = binding.mapping.map_input_to_target(raw_value)?;
            let state = self.feedback_states.entry(binding_id.clone()).or_default();
            state.last_inbound_at_ms = Some(now_ms);
            updates.push(OscMappedUpdate {
                binding_id: binding_id.clone(),
                parameter_id: binding.parameter_id.clone(),
                address: address.to_string(),
                raw_value,
                target_value,
            });
        }
        Ok(updates)
    }

    pub fn evaluate_feedback(
        &mut self,
        binding_id: &str,
        target_value: f64,
        now_ms: u64,
    ) -> Result<Option<OscFeedbackPacket>, OscLearnSpecError> {
        let binding = self
            .bindings
            .get(binding_id)
            .ok_or_else(|| OscLearnSpecError::BindingNotFound(binding_id.to_string()))?;
        if !binding.enabled || !binding.feedback_enabled {
            return Ok(None);
        }
        let osc_value = binding.mapping.map_target_to_input(target_value)?;
        let throttle = binding.throttle;
        let parameter_id = binding.parameter_id.clone();
        let address_pattern = binding.address_pattern.clone();
        let state = self
            .feedback_states
            .entry(binding_id.to_string())
            .or_default();
        let decision = state.decide_send(&throttle, target_value, now_ms)?;
        match decision {
            OscThrottleDecision::Send => {
                state.last_sent_at_ms = Some(now_ms);
                state.last_sent_value = Some(target_value);
                Ok(Some(OscFeedbackPacket {
                    binding_id: binding_id.to_string(),
                    parameter_id,
                    address_pattern,
                    target_value,
                    osc_value,
                    sent_at_ms: now_ms,
                }))
            }
            OscThrottleDecision::DropEchoSuppression
            | OscThrottleDecision::DropInterval
            | OscThrottleDecision::DropDelta => {
                state.suppressed_count = state.suppressed_count.saturating_add(1);
                Ok(None)
            }
        }
    }

    pub fn feedback_state(&self, binding_id: &str) -> Option<&OscFeedbackState> {
        self.feedback_states.get(binding_id)
    }

    pub fn suppressed_count(&self, binding_id: &str) -> Option<u64> {
        self.feedback_states
            .get(binding_id)
            .map(|s| s.suppressed_count)
    }
}

pub fn validate_osc_address(address: &str) -> Result<(), OscLearnSpecError> {
    if address.is_empty() {
        return Err(OscLearnSpecError::InvalidAddress(
            "地址不能为空".to_string(),
        ));
    }
    if !address.starts_with('/') {
        return Err(OscLearnSpecError::InvalidAddress(
            "地址必须以 '/' 开头".to_string(),
        ));
    }
    if address.len() > 1 && address.ends_with('/') {
        return Err(OscLearnSpecError::InvalidAddress(
            "地址不能以多余的 '/' 结尾".to_string(),
        ));
    }
    if address.len() > 1 && address.split('/').skip(1).any(str::is_empty) {
        return Err(OscLearnSpecError::InvalidAddress(
            "地址不能包含空路径段".to_string(),
        ));
    }
    for ch in address.chars() {
        if ch.is_control() || ch.is_whitespace() {
            return Err(OscLearnSpecError::InvalidAddress(
                "地址不能包含空白或控制字符".to_string(),
            ));
        }
        if matches!(ch, '#' | '*' | ',' | '?' | '[' | ']' | '{' | '}') {
            return Err(OscLearnSpecError::InvalidAddress(format!(
                "具体地址不能包含通配符字符 '{ch}'"
            )));
        }
    }
    Ok(())
}

pub fn validate_osc_pattern(pattern: &str) -> Result<(), OscLearnSpecError> {
    if pattern.is_empty() {
        return Err(OscLearnSpecError::InvalidPattern(
            "模式不能为空".to_string(),
        ));
    }
    if !pattern.starts_with('/') {
        return Err(OscLearnSpecError::InvalidPattern(
            "模式必须以 '/' 开头".to_string(),
        ));
    }
    if pattern.len() > 1 && pattern.ends_with('/') {
        return Err(OscLearnSpecError::InvalidPattern(
            "模式不能以多余的 '/' 结尾".to_string(),
        ));
    }
    if pattern.len() > 1 && pattern.split('/').skip(1).any(str::is_empty) {
        return Err(OscLearnSpecError::InvalidPattern(
            "模式不能包含空路径段".to_string(),
        ));
    }
    let mut in_bracket = false;
    let mut in_brace = false;
    for ch in pattern.chars() {
        if ch.is_control() || ch.is_whitespace() || ch == '#' {
            return Err(OscLearnSpecError::InvalidPattern(
                "模式包含非法字符".to_string(),
            ));
        }
        match ch {
            '[' => {
                if in_bracket || in_brace {
                    return Err(OscLearnSpecError::InvalidPattern(
                        "字符类 '[' 不能嵌套".to_string(),
                    ));
                }
                in_bracket = true;
            }
            ']' => {
                if !in_bracket {
                    return Err(OscLearnSpecError::InvalidPattern(
                        "存在未匹配的 ']'".to_string(),
                    ));
                }
                in_bracket = false;
            }
            '{' => {
                if in_brace || in_bracket {
                    return Err(OscLearnSpecError::InvalidPattern(
                        "分支集 '{' 不能嵌套".to_string(),
                    ));
                }
                in_brace = true;
            }
            '}' => {
                if !in_brace {
                    return Err(OscLearnSpecError::InvalidPattern(
                        "存在未匹配的 '}'".to_string(),
                    ));
                }
                in_brace = false;
            }
            '/' => {
                if in_bracket || in_brace {
                    return Err(OscLearnSpecError::InvalidPattern(
                        "路径分隔符 '/' 不能出现在字符类或分支集内".to_string(),
                    ));
                }
            }
            _ => {}
        }
    }
    if in_bracket {
        return Err(OscLearnSpecError::InvalidPattern(
            "字符类 '[' 未闭合".to_string(),
        ));
    }
    if in_brace {
        return Err(OscLearnSpecError::InvalidPattern(
            "分支集 '{' 未闭合".to_string(),
        ));
    }
    Ok(())
}

pub fn osc_pattern_matches(pattern: &str, address: &str) -> Result<bool, OscLearnSpecError> {
    validate_osc_pattern(pattern)?;
    validate_osc_address(address)?;
    if pattern == "/" && address == "/" {
        return Ok(true);
    }
    let pat_segments: Vec<&str> = pattern.trim_start_matches('/').split('/').collect();
    let addr_segments: Vec<&str> = address.trim_start_matches('/').split('/').collect();
    if pat_segments.len() != addr_segments.len() {
        return Ok(false);
    }
    for (pat_seg, addr_seg) in pat_segments.iter().zip(addr_segments.iter()) {
        let p_chars: Vec<char> = pat_seg.chars().collect();
        let a_chars: Vec<char> = addr_seg.chars().collect();
        if !match_segment(&p_chars, &a_chars)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn match_segment(pat: &[char], text: &[char]) -> Result<bool, OscLearnSpecError> {
    match pat.first() {
        None => Ok(text.is_empty()),
        Some('*') => {
            if match_segment(&pat[1..], text)? {
                return Ok(true);
            }
            if !text.is_empty() {
                return match_segment(pat, &text[1..]);
            }
            Ok(false)
        }
        Some('?') => {
            if text.is_empty() {
                Ok(false)
            } else {
                match_segment(&pat[1..], &text[1..])
            }
        }
        Some('[') => {
            let mut idx = 1;
            let negated = if pat.get(idx) == Some(&'!') {
                idx += 1;
                true
            } else {
                false
            };
            let close_rel = pat[idx..].iter().position(|&c| c == ']');
            let close_idx = match close_rel {
                Some(offset) => idx + offset,
                None => {
                    return Err(OscLearnSpecError::InvalidPattern(
                        "字符类 '[' 未闭合".to_string(),
                    ));
                }
            };
            if text.is_empty() {
                return Ok(false);
            }
            let target = text[0];
            let class_slice = &pat[idx..close_idx];
            if class_slice.is_empty() {
                return Err(OscLearnSpecError::InvalidPattern(
                    "字符类 '[]' 不能为空".to_string(),
                ));
            }
            let mut found = false;
            let mut ci = 0;
            while ci < class_slice.len() {
                if ci + 2 < class_slice.len() && class_slice[ci + 1] == '-' {
                    let start = class_slice[ci];
                    let end = class_slice[ci + 2];
                    if start > end {
                        return Err(OscLearnSpecError::InvalidPattern(
                            "字符类范围起止顺序无效".to_string(),
                        ));
                    }
                    if target >= start && target <= end {
                        found = true;
                    }
                    ci += 3;
                } else {
                    if target == class_slice[ci] {
                        found = true;
                    }
                    ci += 1;
                }
            }
            let matched = if negated { !found } else { found };
            if matched {
                match_segment(&pat[close_idx + 1..], &text[1..])
            } else {
                Ok(false)
            }
        }
        Some('{') => {
            let close_rel = pat[1..].iter().position(|&c| c == '}');
            let close_idx = match close_rel {
                Some(offset) => 1 + offset,
                None => {
                    return Err(OscLearnSpecError::InvalidPattern(
                        "分支集 '{' 未闭合".to_string(),
                    ));
                }
            };
            let inner = &pat[1..close_idx];
            let mut alternatives: Vec<&[char]> = Vec::new();
            let mut start = 0;
            for (offset, &ch) in inner.iter().enumerate() {
                if ch == ',' {
                    alternatives.push(&inner[start..offset]);
                    start = offset + 1;
                }
            }
            alternatives.push(&inner[start..]);
            for alt in alternatives {
                if text.len() >= alt.len()
                    && &text[..alt.len()] == alt
                    && match_segment(&pat[close_idx + 1..], &text[alt.len()..])?
                {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        Some(&literal_ch) => {
            if text.first() == Some(&literal_ch) {
                match_segment(&pat[1..], &text[1..])
            } else {
                Ok(false)
            }
        }
    }
}

#[cfg(test)]
mod tests;
