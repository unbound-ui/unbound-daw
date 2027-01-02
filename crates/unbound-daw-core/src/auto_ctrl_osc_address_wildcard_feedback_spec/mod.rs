use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscSpecError {
    EmptyAddress,
    MissingLeadingSlash,
    EmptySegment,
    InvalidCharacter(char),
    UnclosedBracket,
    EmptyBracketSet,
    InvalidCharRange(char, char),
    UnclosedBrace,
    EmptyBraceGroup,
    InvalidNormalizationRange,
    NonFiniteValue,
    InvalidThrottleConfig,
    DuplicateBinding(String),
    BindingNotFound(String),
    UnsupportedCurve,
    EmptyBindingId,
    EmptyTargetParam,
}

impl fmt::Display for OscSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAddress => write!(f, "OSC 地址不能为空"),
            Self::MissingLeadingSlash => write!(f, "OSC 地址必须以斜杠开头"),
            Self::EmptySegment => write!(f, "OSC 地址包含空分段"),
            Self::InvalidCharacter(ch) => write!(f, "OSC 地址包含非法字符: {ch}"),
            Self::UnclosedBracket => write!(f, "OSC 通配符字符集缺少右方括号"),
            Self::EmptyBracketSet => write!(f, "OSC 通配符字符集不能为空"),
            Self::InvalidCharRange(a, b) => write!(f, "OSC 通配符字符范围无效: {a}-{b}"),
            Self::UnclosedBrace => write!(f, "OSC 通配符枚举组缺少右花括号"),
            Self::EmptyBraceGroup => write!(f, "OSC 通配符枚举组不能为空"),
            Self::InvalidNormalizationRange => write!(f, "浮点归一化参数范围无效"),
            Self::NonFiniteValue => write!(f, "输入浮点值必须为有限数值"),
            Self::InvalidThrottleConfig => write!(f, "状态回传节流配置无效"),
            Self::DuplicateBinding(id) => write!(f, "存在重复的 OSC 绑定标识: {id}"),
            Self::BindingNotFound(id) => write!(f, "未找到指定的 OSC 绑定标识: {id}"),
            Self::UnsupportedCurve => write!(f, "不支持的映射曲线参数"),
            Self::EmptyBindingId => write!(f, "OSC 绑定标识不能为空"),
            Self::EmptyTargetParam => write!(f, "目标参数名称不能为空"),
        }
    }
}

impl std::error::Error for OscSpecError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OscAddress {
    raw: String,
    segments: Vec<String>,
}

impl OscAddress {
    pub fn parse(raw: &str) -> Result<Self, OscSpecError> {
        if raw.is_empty() {
            return Err(OscSpecError::EmptyAddress);
        }
        if !raw.starts_with('/') {
            return Err(OscSpecError::MissingLeadingSlash);
        }
        if raw == "/" {
            return Ok(Self {
                raw: "/".to_string(),
                segments: Vec::new(),
            });
        }
        let mut segments = Vec::new();
        for seg in raw[1..].split('/') {
            if seg.is_empty() {
                return Err(OscSpecError::EmptySegment);
            }
            for ch in seg.chars() {
                if is_forbidden_address_char(ch) {
                    return Err(OscSpecError::InvalidCharacter(ch));
                }
            }
            segments.push(seg.to_string());
        }
        Ok(Self {
            raw: raw.to_string(),
            segments,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    pub fn segments(&self) -> &[String] {
        &self.segments
    }
}

fn is_forbidden_address_char(ch: char) -> bool {
    ch.is_ascii_whitespace()
        || matches!(
            ch,
            ' ' | '#' | '*' | ',' | '?' | '[' | ']' | '{' | '}' | '\0'
        )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscPattern {
    raw: String,
    segments: Vec<String>,
    specificity: u32,
}

impl OscPattern {
    pub fn parse(raw: &str) -> Result<Self, OscSpecError> {
        if raw.is_empty() {
            return Err(OscSpecError::EmptyAddress);
        }
        if !raw.starts_with('/') {
            return Err(OscSpecError::MissingLeadingSlash);
        }
        if raw == "/" {
            return Ok(Self {
                raw: "/".to_string(),
                segments: Vec::new(),
                specificity: 1,
            });
        }
        let mut segments = Vec::new();
        let mut specificity = 0u32;
        for seg in raw[1..].split('/') {
            if seg.is_empty() {
                return Err(OscSpecError::EmptySegment);
            }
            specificity = specificity.saturating_add(validate_pattern_segment(seg)?);
            segments.push(seg.to_string());
        }
        Ok(Self {
            raw: raw.to_string(),
            segments,
            specificity,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    pub fn specificity(&self) -> u32 {
        self.specificity
    }

    pub fn matches(&self, address: &OscAddress) -> bool {
        if self.segments.len() != address.segments.len() {
            return false;
        }
        for (pat, txt) in self.segments.iter().zip(address.segments.iter()) {
            if !match_segment(pat, txt) {
                return false;
            }
        }
        true
    }
}

fn validate_pattern_segment(seg: &str) -> Result<u32, OscSpecError> {
    let chars: Vec<char> = seg.chars().collect();
    let mut i = 0;
    let mut score = 0u32;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_ascii_whitespace() || ch == '#' || ch == '\0' {
            return Err(OscSpecError::InvalidCharacter(ch));
        }
        match ch {
            '*' => {
                i += 1;
            }
            '?' => {
                score = score.saturating_add(1);
                i += 1;
            }
            '[' => {
                i = validate_bracket_set(&chars, i + 1)?;
                score = score.saturating_add(2);
            }
            '{' => {
                i = validate_brace_group(&chars, i + 1)?;
                score = score.saturating_add(3);
            }
            ']' | '}' | ',' => {
                return Err(OscSpecError::InvalidCharacter(ch));
            }
            _ => {
                score = score.saturating_add(4);
                i += 1;
            }
        }
    }
    Ok(score)
}

fn validate_bracket_set(chars: &[char], mut i: usize) -> Result<usize, OscSpecError> {
    if i < chars.len() && chars[i] == '!' {
        i += 1;
    }
    let start = i;
    while i < chars.len() && chars[i] != ']' {
        let ch = chars[i];
        if ch.is_ascii_whitespace() || ch == '/' || ch == '\0' {
            return Err(OscSpecError::InvalidCharacter(ch));
        }
        if i + 2 < chars.len() && chars[i + 1] == '-' && chars[i + 2] != ']' {
            let end_ch = chars[i + 2];
            if end_ch.is_ascii_whitespace() || end_ch == '/' || end_ch == '\0' {
                return Err(OscSpecError::InvalidCharacter(end_ch));
            }
            if ch > end_ch {
                return Err(OscSpecError::InvalidCharRange(ch, end_ch));
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    if i >= chars.len() {
        return Err(OscSpecError::UnclosedBracket);
    }
    if i == start {
        return Err(OscSpecError::EmptyBracketSet);
    }
    Ok(i + 1)
}

fn validate_brace_group(chars: &[char], mut i: usize) -> Result<usize, OscSpecError> {
    let mut item_len = 0usize;
    let mut items = BTreeSet::new();
    let mut current = String::new();
    while i < chars.len() && chars[i] != '}' {
        let ch = chars[i];
        if ch == ',' {
            if item_len == 0 {
                return Err(OscSpecError::EmptyBraceGroup);
            }
            items.insert(current.clone());
            current.clear();
            item_len = 0;
            i += 1;
            continue;
        }
        if is_forbidden_address_char(ch) {
            return Err(OscSpecError::InvalidCharacter(ch));
        }
        current.push(ch);
        item_len += 1;
        i += 1;
    }
    if i >= chars.len() {
        return Err(OscSpecError::UnclosedBrace);
    }
    if item_len == 0 {
        return Err(OscSpecError::EmptyBraceGroup);
    }
    items.insert(current);
    if items.is_empty() {
        return Err(OscSpecError::EmptyBraceGroup);
    }
    Ok(i + 1)
}

fn match_segment(pattern: &str, text: &str) -> bool {
    let pat: Vec<char> = pattern.chars().collect();
    let txt: Vec<char> = text.chars().collect();
    match_chars(&pat, &txt)
}

fn match_chars(pat: &[char], txt: &[char]) -> bool {
    if pat.is_empty() {
        return txt.is_empty();
    }
    match pat[0] {
        '*' => {
            let mut next_pat = 1;
            while next_pat < pat.len() && pat[next_pat] == '*' {
                next_pat += 1;
            }
            let rest = &pat[next_pat..];
            for split in 0..=txt.len() {
                if match_chars(rest, &txt[split..]) {
                    return true;
                }
            }
            false
        }
        '?' => !txt.is_empty() && match_chars(&pat[1..], &txt[1..]),
        '[' => {
            if txt.is_empty() {
                return false;
            }
            match match_bracket(&pat[1..], txt[0]) {
                Some((matched, consumed)) => {
                    matched && match_chars(&pat[1 + consumed..], &txt[1..])
                }
                None => false,
            }
        }
        '{' => {
            let Some(close_rel) = pat[1..].iter().position(|c| *c == '}') else {
                return false;
            };
            let rest = &pat[1 + close_rel + 1..];
            let group_slice = &pat[1..1 + close_rel];
            for option in group_slice.split(|c| *c == ',') {
                if txt.len() >= option.len()
                    && txt[..option.len()] == *option
                    && match_chars(rest, &txt[option.len()..])
                {
                    return true;
                }
            }
            false
        }
        ch => !txt.is_empty() && txt[0] == ch && match_chars(&pat[1..], &txt[1..]),
    }
}

fn match_bracket(inner: &[char], target: char) -> Option<(bool, usize)> {
    let mut i = 0;
    let negated = if i < inner.len() && inner[i] == '!' {
        i += 1;
        true
    } else {
        false
    };
    let mut hit = false;
    while i < inner.len() && inner[i] != ']' {
        if i + 2 < inner.len() && inner[i + 1] == '-' && inner[i + 2] != ']' {
            let lo = inner[i];
            let hi = inner[i + 2];
            if target >= lo && target <= hi {
                hit = true;
            }
            i += 3;
        } else {
            if inner[i] == target {
                hit = true;
            }
            i += 1;
        }
    }
    if i >= inner.len() {
        return None;
    }
    let result = if negated { !hit } else { hit };
    Some((result, i + 1))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveKind {
    Linear,
    Logarithmic,
    Exponential(f64),
    SymmetricPower(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormSpec {
    pub min: f64,
    pub max: f64,
    pub curve: CurveKind,
    pub clamp_input: bool,
    pub invert: bool,
    pub deadband: f64,
    pub quantize_steps: Option<u32>,
}

impl NormSpec {
    pub fn linear(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            curve: CurveKind::Linear,
            clamp_input: true,
            invert: false,
            deadband: 0.0,
            quantize_steps: None,
        }
    }

    pub fn validate(&self) -> Result<(), OscSpecError> {
        if !self.min.is_finite() || !self.max.is_finite() || self.min >= self.max {
            return Err(OscSpecError::InvalidNormalizationRange);
        }
        if !self.deadband.is_finite() || self.deadband < 0.0 || self.deadband >= 0.5 {
            return Err(OscSpecError::InvalidNormalizationRange);
        }
        if let Some(steps) = self.quantize_steps
            && steps < 2
        {
            return Err(OscSpecError::InvalidNormalizationRange);
        }
        match self.curve {
            CurveKind::Linear => Ok(()),
            CurveKind::Logarithmic => {
                if self.min <= 0.0 {
                    Err(OscSpecError::UnsupportedCurve)
                } else {
                    Ok(())
                }
            }
            CurveKind::Exponential(exp) | CurveKind::SymmetricPower(exp) => {
                if !exp.is_finite() || exp <= 0.0 {
                    Err(OscSpecError::UnsupportedCurve)
                } else {
                    Ok(())
                }
            }
        }
    }

    pub fn normalize(&self, raw_value: f64) -> Result<f64, OscSpecError> {
        self.validate()?;
        if !raw_value.is_finite() {
            return Err(OscSpecError::NonFiniteValue);
        }
        let val = if self.clamp_input {
            raw_value.clamp(self.min, self.max)
        } else {
            raw_value
        };
        if !self.clamp_input && (val < self.min || val > self.max) {
            return Err(OscSpecError::InvalidNormalizationRange);
        }
        let mut t = match self.curve {
            CurveKind::Linear => (val - self.min) / (self.max - self.min),
            CurveKind::Logarithmic => {
                let ratio = self.max / self.min;
                (val / self.min).ln() / ratio.ln()
            }
            CurveKind::Exponential(exp) => {
                let u = (val - self.min) / (self.max - self.min);
                u.powf(1.0 / exp)
            }
            CurveKind::SymmetricPower(exp) => {
                let u = (val - self.min) / (self.max - self.min);
                let centered = u * 2.0 - 1.0;
                let mapped = centered.signum() * centered.abs().powf(1.0 / exp);
                (mapped + 1.0) * 0.5
            }
        };
        if self.invert {
            t = 1.0 - t;
        }
        t = apply_deadband(t.clamp(0.0, 1.0), self.deadband);
        if let Some(steps) = self.quantize_steps {
            let max_idx = (steps - 1) as f64;
            t = (t * max_idx).round() / max_idx;
        }
        Ok(t.clamp(0.0, 1.0))
    }

    pub fn denormalize(&self, norm_value: f64) -> Result<f64, OscSpecError> {
        self.validate()?;
        if !norm_value.is_finite() {
            return Err(OscSpecError::NonFiniteValue);
        }
        let mut t = if self.clamp_input {
            norm_value.clamp(0.0, 1.0)
        } else if (0.0..=1.0).contains(&norm_value) {
            norm_value
        } else {
            return Err(OscSpecError::InvalidNormalizationRange);
        };
        if self.invert {
            t = 1.0 - t;
        }
        let raw = match self.curve {
            CurveKind::Linear => self.min + t * (self.max - self.min),
            CurveKind::Logarithmic => self.min * (self.max / self.min).powf(t),
            CurveKind::Exponential(exp) => self.min + t.powf(exp) * (self.max - self.min),
            CurveKind::SymmetricPower(exp) => {
                let centered = t * 2.0 - 1.0;
                let mapped = centered.signum() * centered.abs().powf(exp);
                self.min + ((mapped + 1.0) * 0.5) * (self.max - self.min)
            }
        };
        Ok(raw.clamp(self.min, self.max))
    }
}

fn apply_deadband(t: f64, deadband: f64) -> f64 {
    if deadband <= 0.0 {
        return t;
    }
    if t <= deadband {
        0.0
    } else if t >= 1.0 - deadband {
        1.0
    } else {
        (t - deadband) / (1.0 - 2.0 * deadband)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscBinding {
    pub binding_id: String,
    pub pattern: OscPattern,
    pub target_param: String,
    pub norm: NormSpec,
    pub priority: i32,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchedBinding {
    pub binding_id: String,
    pub target_param: String,
    pub normalized_value: f64,
    pub specificity: u32,
    pub priority: i32,
}

#[derive(Debug, Clone, Default)]
pub struct OscBindingRegistry {
    bindings: BTreeMap<String, OscBinding>,
}

impl OscBindingRegistry {
    pub fn new() -> Self {
        Self {
            bindings: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, binding: OscBinding) -> Result<(), OscSpecError> {
        if binding.binding_id.trim().is_empty() {
            return Err(OscSpecError::EmptyBindingId);
        }
        if binding.target_param.trim().is_empty() {
            return Err(OscSpecError::EmptyTargetParam);
        }
        binding.norm.validate()?;
        if self.bindings.contains_key(&binding.binding_id) {
            return Err(OscSpecError::DuplicateBinding(binding.binding_id));
        }
        self.bindings.insert(binding.binding_id.clone(), binding);
        Ok(())
    }

    pub fn remove(&mut self, binding_id: &str) -> Result<OscBinding, OscSpecError> {
        self.bindings
            .remove(binding_id)
            .ok_or_else(|| OscSpecError::BindingNotFound(binding_id.to_string()))
    }

    pub fn get(&self, binding_id: &str) -> Option<&OscBinding> {
        self.bindings.get(binding_id)
    }

    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub fn dispatch(
        &self,
        address: &OscAddress,
        raw_value: f64,
    ) -> Result<Vec<MatchedBinding>, OscSpecError> {
        let mut hits = Vec::new();
        for binding in self.bindings.values() {
            if !binding.enabled || !binding.pattern.matches(address) {
                continue;
            }
            let normalized_value = binding.norm.normalize(raw_value)?;
            hits.push(MatchedBinding {
                binding_id: binding.binding_id.clone(),
                target_param: binding.target_param.clone(),
                normalized_value,
                specificity: binding.pattern.specificity(),
                priority: binding.priority,
            });
        }
        hits.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| b.specificity.cmp(&a.specificity))
                .then_with(|| a.binding_id.cmp(&b.binding_id))
        });
        Ok(hits)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThrottlePolicy {
    pub min_interval_ms: u64,
    pub epsilon: f64,
    pub max_silence_ms: u64,
    pub burst_limit: u32,
}

impl ThrottlePolicy {
    pub fn validate(&self) -> Result<(), OscSpecError> {
        if self.min_interval_ms == 0 || self.burst_limit == 0 {
            return Err(OscSpecError::InvalidThrottleConfig);
        }
        if !self.epsilon.is_finite() || self.epsilon < 0.0 {
            return Err(OscSpecError::InvalidThrottleConfig);
        }
        if self.max_silence_ms != 0 && self.max_silence_ms < self.min_interval_ms {
            return Err(OscSpecError::InvalidThrottleConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmitReason {
    Initial,
    DeltaExceeded,
    Heartbeat,
    Flushed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuppressReason {
    WithinInterval,
    WithinEpsilon,
    BurstLimited,
    NoPending,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FeedbackDecision {
    Emit {
        binding_id: String,
        address: String,
        value: f64,
        reason: EmitReason,
    },
    Suppress {
        binding_id: String,
        reason: SuppressReason,
    },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FeedbackChannelState {
    pub last_sent_ms: Option<u64>,
    pub last_sent_value: Option<f64>,
    pub pending_value: Option<f64>,
    pub window_start_ms: u64,
    pub window_sent_count: u32,
    pub suppressed_count: u64,
    pub emitted_count: u64,
}

#[derive(Debug, Clone)]
pub struct OscFeedbackThrottler {
    policy: ThrottlePolicy,
    channels: BTreeMap<String, FeedbackChannelState>,
}

impl OscFeedbackThrottler {
    pub fn new(policy: ThrottlePolicy) -> Result<Self, OscSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            channels: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> &ThrottlePolicy {
        &self.policy
    }

    pub fn channel_state(&self, binding_id: &str) -> Option<&FeedbackChannelState> {
        self.channels.get(binding_id)
    }

    pub fn reset_channel(&mut self, binding_id: &str) {
        self.channels.remove(binding_id);
    }

    pub fn submit(
        &mut self,
        binding_id: &str,
        address: &str,
        value: f64,
        now_ms: u64,
    ) -> Result<FeedbackDecision, OscSpecError> {
        if binding_id.trim().is_empty() {
            return Err(OscSpecError::EmptyBindingId);
        }
        OscAddress::parse(address)?;
        if !value.is_finite() {
            return Err(OscSpecError::NonFiniteValue);
        }
        let state = self.channels.entry(binding_id.to_string()).or_default();
        let (last_ms, last_val) = match (state.last_sent_ms, state.last_sent_value) {
            (Some(ms), Some(val)) => (ms, val),
            _ => {
                state.last_sent_ms = Some(now_ms);
                state.last_sent_value = Some(value);
                state.pending_value = None;
                state.window_start_ms = now_ms;
                state.window_sent_count = 1;
                state.emitted_count += 1;
                return Ok(FeedbackDecision::Emit {
                    binding_id: binding_id.to_string(),
                    address: address.to_string(),
                    value,
                    reason: EmitReason::Initial,
                });
            }
        };
        if now_ms.saturating_sub(state.window_start_ms) >= 1000 {
            state.window_start_ms = now_ms;
            state.window_sent_count = 0;
        }
        let elapsed = now_ms.saturating_sub(last_ms);
        let delta = (value - last_val).abs();
        let heartbeat_due = self.policy.max_silence_ms > 0 && elapsed >= self.policy.max_silence_ms;

        if state.window_sent_count >= self.policy.burst_limit && !heartbeat_due {
            state.pending_value = Some(value);
            state.suppressed_count += 1;
            return Ok(FeedbackDecision::Suppress {
                binding_id: binding_id.to_string(),
                reason: SuppressReason::BurstLimited,
            });
        }
        if elapsed < self.policy.min_interval_ms {
            state.pending_value = Some(value);
            state.suppressed_count += 1;
            return Ok(FeedbackDecision::Suppress {
                binding_id: binding_id.to_string(),
                reason: SuppressReason::WithinInterval,
            });
        }
        if delta <= self.policy.epsilon && !heartbeat_due {
            state.pending_value = Some(value);
            state.suppressed_count += 1;
            return Ok(FeedbackDecision::Suppress {
                binding_id: binding_id.to_string(),
                reason: SuppressReason::WithinEpsilon,
            });
        }
        let reason = if heartbeat_due && delta <= self.policy.epsilon {
            EmitReason::Heartbeat
        } else {
            EmitReason::DeltaExceeded
        };
        state.last_sent_ms = Some(now_ms);
        state.last_sent_value = Some(value);
        state.pending_value = None;
        state.window_sent_count += 1;
        state.emitted_count += 1;
        Ok(FeedbackDecision::Emit {
            binding_id: binding_id.to_string(),
            address: address.to_string(),
            value,
            reason,
        })
    }

    pub fn flush_due(
        &mut self,
        binding_addresses: &BTreeMap<String, String>,
        now_ms: u64,
    ) -> Vec<FeedbackDecision> {
        let mut decisions = Vec::new();
        for (binding_id, state) in &mut self.channels {
            let Some(address) = binding_addresses.get(binding_id) else {
                continue;
            };
            let Some(pending) = state.pending_value else {
                continue;
            };
            let last_ms = match state.last_sent_ms {
                Some(ms) => ms,
                None => 0,
            };
            let elapsed = now_ms.saturating_sub(last_ms);
            if elapsed < self.policy.min_interval_ms {
                continue;
            }
            if now_ms.saturating_sub(state.window_start_ms) >= 1000 {
                state.window_start_ms = now_ms;
                state.window_sent_count = 0;
            }
            let last_val = match state.last_sent_value {
                Some(val) => val,
                None => pending,
            };
            let delta = (pending - last_val).abs();
            let heartbeat_due =
                self.policy.max_silence_ms > 0 && elapsed >= self.policy.max_silence_ms;
            if delta <= self.policy.epsilon && !heartbeat_due {
                continue;
            }
            if state.window_sent_count >= self.policy.burst_limit && !heartbeat_due {
                continue;
            }
            state.last_sent_ms = Some(now_ms);
            state.last_sent_value = Some(pending);
            state.pending_value = None;
            state.window_sent_count += 1;
            state.emitted_count += 1;
            decisions.push(FeedbackDecision::Emit {
                binding_id: binding_id.clone(),
                address: address.clone(),
                value: pending,
                reason: EmitReason::Flushed,
            });
        }
        decisions
    }
}

#[cfg(test)]
mod tests;
