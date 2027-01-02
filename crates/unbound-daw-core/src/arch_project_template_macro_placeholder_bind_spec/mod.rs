use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlaceholderScope {
    Global,
    Project,
    Track,
    Clip,
    Export,
}

impl PlaceholderScope {
    pub fn priority(self) -> u8 {
        match self {
            Self::Global => 1,
            Self::Project => 2,
            Self::Track => 3,
            Self::Clip => 4,
            Self::Export => 5,
        }
    }

    pub fn as_label(self) -> &'static str {
        match self {
            Self::Global => "全局",
            Self::Project => "工程",
            Self::Track => "轨道",
            Self::Clip => "片段",
            Self::Export => "导出",
        }
    }

    pub fn descending_order() -> [Self; 5] {
        [
            Self::Export,
            Self::Clip,
            Self::Track,
            Self::Project,
            Self::Global,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValueKind {
    Text,
    Integer,
    Decimal,
    Boolean,
    Identifier,
}

impl ValueKind {
    pub fn as_label(self) -> &'static str {
        match self {
            Self::Text => "文本",
            Self::Integer => "整数",
            Self::Decimal => "小数",
            Self::Boolean => "布尔值",
            Self::Identifier => "标识符",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlaceholderValue {
    Text(String),
    Integer(i64),
    Decimal(f64),
    Boolean(bool),
    Identifier(String),
}

impl PlaceholderValue {
    pub fn kind(&self) -> ValueKind {
        match self {
            Self::Text(_) => ValueKind::Text,
            Self::Integer(_) => ValueKind::Integer,
            Self::Decimal(_) => ValueKind::Decimal,
            Self::Boolean(_) => ValueKind::Boolean,
            Self::Identifier(_) => ValueKind::Identifier,
        }
    }

    pub fn format_value(&self) -> String {
        match self {
            Self::Text(v) => v.clone(),
            Self::Integer(v) => v.to_string(),
            Self::Decimal(v) => {
                if v.fract() == 0.0 {
                    format!("{v:.1}")
                } else {
                    format!("{v}")
                }
            }
            Self::Boolean(v) => {
                if *v {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            }
            Self::Identifier(v) => v.clone(),
        }
    }

    pub fn parse_for_kind(raw: &str, kind: ValueKind) -> Result<Self, BindSpecError> {
        match kind {
            ValueKind::Text => Ok(Self::Text(raw.to_string())),
            ValueKind::Integer => raw.trim().parse::<i64>().map(Self::Integer).map_err(|_| {
                BindSpecError::InvalidValueParse {
                    raw: raw.to_string(),
                    required_kind: kind,
                }
            }),
            ValueKind::Decimal => {
                let parsed =
                    raw.trim()
                        .parse::<f64>()
                        .map_err(|_| BindSpecError::InvalidValueParse {
                            raw: raw.to_string(),
                            required_kind: kind,
                        })?;
                if !parsed.is_finite() {
                    return Err(BindSpecError::NonFiniteDecimal {
                        raw: raw.to_string(),
                    });
                }
                Ok(Self::Decimal(parsed))
            }
            ValueKind::Boolean => match raw.trim() {
                "true" | "1" | "yes" => Ok(Self::Boolean(true)),
                "false" | "0" | "no" => Ok(Self::Boolean(false)),
                _ => Err(BindSpecError::InvalidValueParse {
                    raw: raw.to_string(),
                    required_kind: kind,
                }),
            },
            ValueKind::Identifier => {
                validate_identifier(raw)?;
                Ok(Self::Identifier(raw.to_string()))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EscapePolicy {
    Strict,
    Literal,
    PathSafe,
    FileStem,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaceholderSpec {
    pub name: String,
    pub scope: PlaceholderScope,
    pub kind: ValueKind,
    pub required: bool,
    pub default_value: Option<PlaceholderValue>,
    pub fallback_chain: Vec<String>,
    pub escape: EscapePolicy,
    pub description: String,
}

impl PlaceholderSpec {
    pub fn new(name: impl Into<String>, scope: PlaceholderScope, kind: ValueKind) -> Self {
        Self {
            name: name.into(),
            scope,
            kind,
            required: false,
            default_value: None,
            fallback_chain: Vec::new(),
            escape: EscapePolicy::Strict,
            description: String::new(),
        }
    }

    pub fn with_required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn with_default(mut self, value: PlaceholderValue) -> Self {
        self.default_value = Some(value);
        self
    }

    pub fn with_fallbacks(mut self, chain: Vec<String>) -> Self {
        self.fallback_chain = chain;
        self
    }

    pub fn with_escape(mut self, escape: EscapePolicy) -> Self {
        self.escape = escape;
        self
    }

    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = desc.into();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindOrigin {
    Default,
    InlineDefault,
    Fallback(String),
    Scope(PlaceholderScope),
    Override,
}

impl BindOrigin {
    pub fn as_label(&self) -> String {
        match self {
            Self::Default => "规范默认值".to_string(),
            Self::InlineDefault => "模板内联默认值".to_string(),
            Self::Fallback(src) => format!("回退来源:{src}"),
            Self::Scope(scope) => format!("作用域:{}", scope.as_label()),
            Self::Override => "显式覆盖".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedBinding {
    pub name: String,
    pub raw_value: PlaceholderValue,
    pub rendered: String,
    pub origin: BindOrigin,
    pub scope: PlaceholderScope,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateToken {
    Literal(String),
    Placeholder {
        raw: String,
        name: String,
        filter: Option<String>,
        inline_default: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindSpecLimits {
    pub max_template_bytes: usize,
    pub max_placeholder_count: usize,
    pub max_expansion_depth: usize,
    pub max_output_bytes: usize,
    pub max_spec_count: usize,
    pub max_fallback_hops: usize,
    pub max_identifier_len: usize,
}

impl Default for BindSpecLimits {
    fn default() -> Self {
        Self {
            max_template_bytes: 65_536,
            max_placeholder_count: 256,
            max_expansion_depth: 8,
            max_output_bytes: 131_072,
            max_spec_count: 512,
            max_fallback_hops: 16,
            max_identifier_len: 64,
        }
    }
}

impl BindSpecLimits {
    pub fn validate(&self) -> Result<(), BindSpecError> {
        if self.max_template_bytes == 0 {
            return Err(BindSpecError::InvalidLimit {
                field: "max_template_bytes".to_string(),
                reason: "模板最大字节数必须大于零".to_string(),
            });
        }
        if self.max_placeholder_count == 0 {
            return Err(BindSpecError::InvalidLimit {
                field: "max_placeholder_count".to_string(),
                reason: "占位符最大数量必须大于零".to_string(),
            });
        }
        if self.max_expansion_depth == 0 {
            return Err(BindSpecError::InvalidLimit {
                field: "max_expansion_depth".to_string(),
                reason: "最大展开深度必须大于零".to_string(),
            });
        }
        if self.max_output_bytes == 0 {
            return Err(BindSpecError::InvalidLimit {
                field: "max_output_bytes".to_string(),
                reason: "输出最大字节数必须大于零".to_string(),
            });
        }
        if self.max_spec_count == 0 {
            return Err(BindSpecError::InvalidLimit {
                field: "max_spec_count".to_string(),
                reason: "规范最大数量必须大于零".to_string(),
            });
        }
        if self.max_fallback_hops == 0 {
            return Err(BindSpecError::InvalidLimit {
                field: "max_fallback_hops".to_string(),
                reason: "回退最大跳数必须大于零".to_string(),
            });
        }
        if self.max_identifier_len == 0 {
            return Err(BindSpecError::InvalidLimit {
                field: "max_identifier_len".to_string(),
                reason: "标识符最大长度必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindSpecError {
    InvalidLimit {
        field: String,
        reason: String,
    },
    InvalidIdentifier {
        name: String,
        reason: String,
    },
    DuplicateSpec {
        name: String,
    },
    SpecLimitExceeded {
        limit: usize,
    },
    TypeMismatch {
        name: String,
        required_kind: ValueKind,
        actual: ValueKind,
    },
    InvalidValueParse {
        raw: String,
        required_kind: ValueKind,
    },
    NonFiniteDecimal {
        raw: String,
    },
    FallbackCycle {
        name: String,
    },
    FallbackDepthExceeded {
        name: String,
        limit: usize,
    },
    MissingRequiredBinding {
        name: String,
    },
    TemplateTooLarge {
        actual: usize,
        limit: usize,
    },
    PlaceholderCountExceeded {
        actual: usize,
        limit: usize,
    },
    UnclosedPlaceholder {
        offset: usize,
    },
    NestedPlaceholder {
        offset: usize,
    },
    EmptyPlaceholder {
        offset: usize,
    },
    UnknownFilter {
        filter: String,
    },
    UnsafeValue {
        name: String,
        reason: String,
    },
    ExpansionDepthExceeded {
        limit: usize,
    },
    OutputTooLarge {
        actual: usize,
        limit: usize,
    },
}

impl fmt::Display for BindSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLimit { field, reason } => {
                write!(f, "限制参数无效（{field}）：{reason}")
            }
            Self::InvalidIdentifier { name, reason } => {
                write!(f, "占位符标识符无效（{name}）：{reason}")
            }
            Self::DuplicateSpec { name } => {
                write!(f, "占位符规范重复注册：{name}")
            }
            Self::SpecLimitExceeded { limit } => {
                write!(f, "占位符规范数量超过上限（{limit}）")
            }
            Self::TypeMismatch {
                name,
                required_kind,
                actual,
            } => write!(
                f,
                "占位符 {name} 类型不匹配：期望{}，实际{}",
                required_kind.as_label(),
                actual.as_label()
            ),
            Self::InvalidValueParse { raw, required_kind } => {
                write!(f, "无法将 \"{raw}\" 解析为{}", required_kind.as_label())
            }
            Self::NonFiniteDecimal { raw } => {
                write!(f, "小数值不是有限数值：{raw}")
            }
            Self::FallbackCycle { name } => {
                write!(f, "检测到循环回退依赖：{name}")
            }
            Self::FallbackDepthExceeded { name, limit } => {
                write!(f, "占位符 {name} 回退链超过最大跳数（{limit}）")
            }
            Self::MissingRequiredBinding { name } => {
                write!(f, "缺少必填占位符绑定：{name}")
            }
            Self::TemplateTooLarge { actual, limit } => {
                write!(f, "模板字节数超限：实际 {actual}，上限 {limit}")
            }
            Self::PlaceholderCountExceeded { actual, limit } => {
                write!(f, "模板占位符数量超限：实际 {actual}，上限 {limit}")
            }
            Self::UnclosedPlaceholder { offset } => {
                write!(f, "字节偏移 {offset} 处存在未闭合的占位符")
            }
            Self::NestedPlaceholder { offset } => {
                write!(f, "字节偏移 {offset} 处存在嵌套的占位符分隔符")
            }
            Self::EmptyPlaceholder { offset } => {
                write!(f, "字节偏移 {offset} 处存在空占位符")
            }
            Self::UnknownFilter { filter } => {
                write!(f, "不支持的模板过滤器：{filter}")
            }
            Self::UnsafeValue { name, reason } => {
                write!(f, "占位符 {name} 展开值不安全：{reason}")
            }
            Self::ExpansionDepthExceeded { limit } => {
                write!(f, "宏占位符递归展开超过最大深度（{limit}）")
            }
            Self::OutputTooLarge { actual, limit } => {
                write!(f, "展开输出字节数超限：实际 {actual}，上限 {limit}")
            }
        }
    }
}

impl std::error::Error for BindSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpansionReport {
    pub output: String,
    pub bindings: BTreeMap<String, ResolvedBinding>,
    pub unresolved_optional: BTreeSet<String>,
    pub applied_fallbacks: BTreeMap<String, String>,
    pub expansion_passes: usize,
    pub output_bytes: usize,
    pub diagnostics: Vec<String>,
}

pub fn validate_identifier(name: &str) -> Result<(), BindSpecError> {
    validate_identifier_with_limit(name, 64)
}

pub fn validate_identifier_with_limit(name: &str, max_len: usize) -> Result<(), BindSpecError> {
    if name.is_empty() {
        return Err(BindSpecError::InvalidIdentifier {
            name: name.to_string(),
            reason: "不能为空".to_string(),
        });
    }
    if name.len() > max_len {
        return Err(BindSpecError::InvalidIdentifier {
            name: name.to_string(),
            reason: format!("长度超过上限 {max_len}"),
        });
    }
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err(BindSpecError::InvalidIdentifier {
            name: name.to_string(),
            reason: "不能为空".to_string(),
        });
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err(BindSpecError::InvalidIdentifier {
            name: name.to_string(),
            reason: "首字符必须是 ASCII 字母或下划线".to_string(),
        });
    }
    for ch in chars {
        if !(ch.is_ascii_alphanumeric() || ch == '_') {
            return Err(BindSpecError::InvalidIdentifier {
                name: name.to_string(),
                reason: "仅允许 ASCII 字母、数字和下划线".to_string(),
            });
        }
    }
    Ok(())
}

pub fn apply_escape(
    name: &str,
    value: &str,
    policy: EscapePolicy,
) -> Result<String, BindSpecError> {
    match policy {
        EscapePolicy::Literal => Ok(value.to_string()),
        EscapePolicy::Strict => {
            if value.chars().any(|ch| ch.is_control()) {
                return Err(BindSpecError::UnsafeValue {
                    name: name.to_string(),
                    reason: "包含控制字符".to_string(),
                });
            }
            if value.contains("..") {
                return Err(BindSpecError::UnsafeValue {
                    name: name.to_string(),
                    reason: "包含路径穿越序列".to_string(),
                });
            }
            Ok(value.to_string())
        }
        EscapePolicy::PathSafe => {
            let mut out = String::with_capacity(value.len());
            for ch in value.chars() {
                if ch.is_control()
                    || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                {
                    out.push('_');
                } else {
                    out.push(ch);
                }
            }
            Ok(out.replace("..", "_"))
        }
        EscapePolicy::FileStem => {
            let mut out = String::with_capacity(value.len());
            let mut prev_sep = false;
            for ch in value.chars() {
                let keep = ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.');
                if keep {
                    out.push(ch);
                    prev_sep = false;
                } else if !prev_sep && !out.is_empty() {
                    out.push('_');
                    prev_sep = true;
                }
            }
            while out.ends_with('_') || out.ends_with('.') {
                out.pop();
            }
            Ok(out.replace("..", "_"))
        }
    }
}

pub fn apply_filter(value: &str, filter: &str) -> Result<String, BindSpecError> {
    match filter.trim() {
        "upper" => Ok(value.to_uppercase()),
        "lower" => Ok(value.to_lowercase()),
        "trim" => Ok(value.trim().to_string()),
        "compact" => {
            let out: String = value.chars().filter(|ch| !ch.is_whitespace()).collect();
            Ok(out)
        }
        "slug" => {
            let mut out = String::with_capacity(value.len());
            let mut last_dash = false;
            for ch in value.chars() {
                if ch.is_ascii_alphanumeric() {
                    out.push(ch.to_ascii_lowercase());
                    last_dash = false;
                } else if !last_dash && !out.is_empty() {
                    out.push('-');
                    last_dash = true;
                }
            }
            while out.ends_with('-') {
                out.pop();
            }
            Ok(out)
        }
        "snake" => Ok(to_snake_case(value, false)),
        "upper_snake" => Ok(to_snake_case(value, true)),
        other => Err(BindSpecError::UnknownFilter {
            filter: other.to_string(),
        }),
    }
}

fn to_snake_case(value: &str, upper: bool) -> String {
    let mut out = String::with_capacity(value.len() + 4);
    let mut prev_sep = false;
    let mut prev_lower_or_digit = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            if ch.is_ascii_uppercase() && prev_lower_or_digit && !prev_sep {
                out.push('_');
            }
            let mapped = if upper {
                ch.to_ascii_uppercase()
            } else {
                ch.to_ascii_lowercase()
            };
            out.push(mapped);
            prev_sep = false;
            prev_lower_or_digit = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        } else if !prev_sep && !out.is_empty() {
            out.push('_');
            prev_sep = true;
            prev_lower_or_digit = false;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    out
}

pub fn parse_template_tokens(
    template: &str,
    limits: &BindSpecLimits,
) -> Result<Vec<TemplateToken>, BindSpecError> {
    if template.len() > limits.max_template_bytes {
        return Err(BindSpecError::TemplateTooLarge {
            actual: template.len(),
            limit: limits.max_template_bytes,
        });
    }
    let bytes = template.as_bytes();
    let mut tokens = Vec::new();
    let mut literal = String::new();
    let mut placeholder_count = 0usize;
    let mut idx = 0usize;

    while idx < bytes.len() {
        if bytes[idx] == b'\\'
            && idx + 2 < bytes.len()
            && bytes[idx + 1] == b'{'
            && bytes[idx + 2] == b'{'
        {
            literal.push_str("{{");
            idx += 3;
            continue;
        }
        if bytes[idx] == b'\\'
            && idx + 2 < bytes.len()
            && bytes[idx + 1] == b'}'
            && bytes[idx + 2] == b'}'
        {
            literal.push_str("}}");
            idx += 3;
            continue;
        }
        if bytes[idx] == b'{' && idx + 1 < bytes.len() && bytes[idx + 1] == b'{' {
            if !literal.is_empty() {
                tokens.push(TemplateToken::Literal(std::mem::take(&mut literal)));
            }
            let start = idx;
            idx += 2;
            let content_start = idx;
            let mut closed = false;
            while idx + 1 < bytes.len() {
                if bytes[idx] == b'{' && bytes[idx + 1] == b'{' {
                    return Err(BindSpecError::NestedPlaceholder { offset: idx });
                }
                if bytes[idx] == b'}' && bytes[idx + 1] == b'}' {
                    closed = true;
                    break;
                }
                idx += 1;
            }
            if !closed {
                return Err(BindSpecError::UnclosedPlaceholder { offset: start });
            }
            let raw_inner = &template[content_start..idx];
            let trimmed = raw_inner.trim();
            if trimmed.is_empty() {
                return Err(BindSpecError::EmptyPlaceholder { offset: start });
            }
            let (left, inline_default) = match trimmed.split_once(':') {
                Some((head, tail)) => (head.trim(), Some(tail.to_string())),
                None => (trimmed, None),
            };
            let (name_part, filter) = match left.split_once('|') {
                Some((name, flt)) => (name.trim(), Some(flt.trim().to_string())),
                None => (left, None),
            };
            validate_identifier_with_limit(name_part, limits.max_identifier_len)?;
            if let Some(ref flt) = filter {
                if flt.is_empty() {
                    return Err(BindSpecError::UnknownFilter {
                        filter: flt.clone(),
                    });
                }
            }
            placeholder_count += 1;
            if placeholder_count > limits.max_placeholder_count {
                return Err(BindSpecError::PlaceholderCountExceeded {
                    actual: placeholder_count,
                    limit: limits.max_placeholder_count,
                });
            }
            tokens.push(TemplateToken::Placeholder {
                raw: template[start..idx + 2].to_string(),
                name: name_part.to_string(),
                filter,
                inline_default,
            });
            idx += 2;
            continue;
        }
        let ch_len = match template[idx..].chars().next() {
            Some(ch) => ch.len_utf8(),
            None => 1,
        };
        literal.push_str(&template[idx..idx + ch_len]);
        idx += ch_len;
    }

    if !literal.is_empty() {
        tokens.push(TemplateToken::Literal(literal));
    }
    Ok(tokens)
}

#[derive(Debug, Clone)]
pub struct MacroPlaceholderBinder {
    limits: BindSpecLimits,
    specs: BTreeMap<String, PlaceholderSpec>,
    scopes: BTreeMap<PlaceholderScope, BTreeMap<String, PlaceholderValue>>,
    overrides: BTreeMap<String, PlaceholderValue>,
}

impl MacroPlaceholderBinder {
    pub fn new(limits: BindSpecLimits) -> Result<Self, BindSpecError> {
        limits.validate()?;
        Ok(Self {
            limits,
            specs: BTreeMap::new(),
            scopes: BTreeMap::new(),
            overrides: BTreeMap::new(),
        })
    }

    pub fn with_default_limits() -> Self {
        Self {
            limits: BindSpecLimits::default(),
            specs: BTreeMap::new(),
            scopes: BTreeMap::new(),
            overrides: BTreeMap::new(),
        }
    }

    pub fn limits(&self) -> &BindSpecLimits {
        &self.limits
    }

    pub fn spec_count(&self) -> usize {
        self.specs.len()
    }

    pub fn get_spec(&self, name: &str) -> Option<&PlaceholderSpec> {
        self.specs.get(name)
    }

    pub fn register_spec(&mut self, spec: PlaceholderSpec) -> Result<(), BindSpecError> {
        validate_identifier_with_limit(&spec.name, self.limits.max_identifier_len)?;
        if self.specs.contains_key(&spec.name) {
            return Err(BindSpecError::DuplicateSpec { name: spec.name });
        }
        if self.specs.len() >= self.limits.max_spec_count {
            return Err(BindSpecError::SpecLimitExceeded {
                limit: self.limits.max_spec_count,
            });
        }
        if let Some(ref default_val) = spec.default_value {
            if default_val.kind() != spec.kind {
                return Err(BindSpecError::TypeMismatch {
                    name: spec.name,
                    required_kind: spec.kind,
                    actual: default_val.kind(),
                });
            }
            if let PlaceholderValue::Decimal(v) = default_val {
                if !v.is_finite() {
                    return Err(BindSpecError::NonFiniteDecimal { raw: v.to_string() });
                }
            }
        }
        for fb in &spec.fallback_chain {
            validate_identifier_with_limit(fb, self.limits.max_identifier_len)?;
            if fb == &spec.name {
                return Err(BindSpecError::FallbackCycle {
                    name: spec.name.clone(),
                });
            }
        }
        let name = spec.name.clone();
        self.specs.insert(name, spec);
        self.detect_fallback_cycles()
    }

    pub fn bind_in_scope(
        &mut self,
        scope: PlaceholderScope,
        name: &str,
        value: PlaceholderValue,
    ) -> Result<(), BindSpecError> {
        validate_identifier_with_limit(name, self.limits.max_identifier_len)?;
        self.validate_value_against_spec(name, &value)?;
        self.scopes
            .entry(scope)
            .or_default()
            .insert(name.to_string(), value);
        Ok(())
    }

    pub fn bind_override(
        &mut self,
        name: &str,
        value: PlaceholderValue,
    ) -> Result<(), BindSpecError> {
        validate_identifier_with_limit(name, self.limits.max_identifier_len)?;
        self.validate_value_against_spec(name, &value)?;
        self.overrides.insert(name.to_string(), value);
        Ok(())
    }

    pub fn clear_scope(&mut self, scope: PlaceholderScope) {
        self.scopes.remove(&scope);
    }

    pub fn clear_overrides(&mut self) {
        self.overrides.clear();
    }

    fn validate_value_against_spec(
        &self,
        name: &str,
        value: &PlaceholderValue,
    ) -> Result<(), BindSpecError> {
        if let PlaceholderValue::Decimal(v) = value {
            if !v.is_finite() {
                return Err(BindSpecError::NonFiniteDecimal { raw: v.to_string() });
            }
        }
        if let PlaceholderValue::Identifier(ident) = value {
            validate_identifier_with_limit(ident, self.limits.max_identifier_len)?;
        }
        if let Some(spec) = self.specs.get(name) {
            if value.kind() != spec.kind {
                return Err(BindSpecError::TypeMismatch {
                    name: name.to_string(),
                    required_kind: spec.kind,
                    actual: value.kind(),
                });
            }
        }
        Ok(())
    }

    pub fn detect_fallback_cycles(&self) -> Result<(), BindSpecError> {
        let mut visiting = BTreeSet::new();
        let mut visited = BTreeSet::new();
        for name in self.specs.keys() {
            self.visit_fallback(name, &mut visiting, &mut visited)?;
        }
        Ok(())
    }

    fn visit_fallback(
        &self,
        name: &str,
        visiting: &mut BTreeSet<String>,
        visited: &mut BTreeSet<String>,
    ) -> Result<(), BindSpecError> {
        if visited.contains(name) {
            return Ok(());
        }
        if !visiting.insert(name.to_string()) {
            return Err(BindSpecError::FallbackCycle {
                name: name.to_string(),
            });
        }
        if let Some(spec) = self.specs.get(name) {
            for fb in &spec.fallback_chain {
                self.visit_fallback(fb, visiting, visited)?;
            }
        }
        visiting.remove(name);
        visited.insert(name.to_string());
        Ok(())
    }

    fn lookup_direct(
        &self,
        name: &str,
    ) -> Option<(PlaceholderValue, BindOrigin, PlaceholderScope)> {
        if let Some(val) = self.overrides.get(name) {
            let scope = match self.specs.get(name) {
                Some(s) => s.scope,
                None => PlaceholderScope::Export,
            };
            return Some((val.clone(), BindOrigin::Override, scope));
        }
        for scope in PlaceholderScope::descending_order() {
            if let Some(table) = self.scopes.get(&scope) {
                if let Some(val) = table.get(name) {
                    return Some((val.clone(), BindOrigin::Scope(scope), scope));
                }
            }
        }
        None
    }

    fn spec_escape(&self, name: &str) -> EscapePolicy {
        match self.specs.get(name) {
            Some(s) => s.escape,
            None => EscapePolicy::Strict,
        }
    }

    fn spec_scope(&self, name: &str) -> PlaceholderScope {
        match self.specs.get(name) {
            Some(s) => s.scope,
            None => PlaceholderScope::Project,
        }
    }

    fn spec_kind(&self, name: &str) -> ValueKind {
        match self.specs.get(name) {
            Some(s) => s.kind,
            None => ValueKind::Text,
        }
    }

    fn spec_required(&self, name: &str) -> bool {
        match self.specs.get(name) {
            Some(s) => s.required,
            None => false,
        }
    }

    pub fn resolve_value(&self, name: &str) -> Result<Option<ResolvedBinding>, BindSpecError> {
        let mut seen = BTreeSet::new();
        self.resolve_recursive(name, 0, &mut seen)
    }

    fn resolve_recursive(
        &self,
        name: &str,
        hops: usize,
        seen: &mut BTreeSet<String>,
    ) -> Result<Option<ResolvedBinding>, BindSpecError> {
        if hops > self.limits.max_fallback_hops {
            return Err(BindSpecError::FallbackDepthExceeded {
                name: name.to_string(),
                limit: self.limits.max_fallback_hops,
            });
        }
        if !seen.insert(name.to_string()) {
            return Err(BindSpecError::FallbackCycle {
                name: name.to_string(),
            });
        }
        let spec = self.specs.get(name);
        let escape = self.spec_escape(name);
        let default_scope = self.spec_scope(name);

        if let Some((raw_value, origin, scope)) = self.lookup_direct(name) {
            let formatted = raw_value.format_value();
            let rendered = apply_escape(name, &formatted, escape)?;
            seen.remove(name);
            return Ok(Some(ResolvedBinding {
                name: name.to_string(),
                raw_value,
                rendered,
                origin,
                scope,
            }));
        }

        if let Some(spec) = spec {
            for fb in &spec.fallback_chain {
                if let Some(resolved) = self.resolve_recursive(fb, hops + 1, seen)? {
                    let formatted = resolved.raw_value.format_value();
                    let rendered = apply_escape(name, &formatted, escape)?;
                    seen.remove(name);
                    return Ok(Some(ResolvedBinding {
                        name: name.to_string(),
                        raw_value: resolved.raw_value,
                        rendered,
                        origin: BindOrigin::Fallback(fb.clone()),
                        scope: spec.scope,
                    }));
                }
            }
            if let Some(ref default_val) = spec.default_value {
                let formatted = default_val.format_value();
                let rendered = apply_escape(name, &formatted, escape)?;
                seen.remove(name);
                return Ok(Some(ResolvedBinding {
                    name: name.to_string(),
                    raw_value: default_val.clone(),
                    rendered,
                    origin: BindOrigin::Default,
                    scope: default_scope,
                }));
            }
        }

        seen.remove(name);
        Ok(None)
    }

    pub fn audit_required(&self) -> Result<Vec<String>, BindSpecError> {
        self.detect_fallback_cycles()?;
        let mut missing = Vec::new();
        for (name, spec) in &self.specs {
            if spec.required && self.resolve_value(name)?.is_none() {
                missing.push(name.clone());
            }
        }
        Ok(missing)
    }

    pub fn expand(&self, template: &str) -> Result<ExpansionReport, BindSpecError> {
        self.detect_fallback_cycles()?;
        let mut current = template.to_string();
        let mut bindings = BTreeMap::new();
        let unresolved_optional;
        let mut applied_fallbacks = BTreeMap::new();
        let mut diagnostics = Vec::new();
        let mut passes = 0usize;

        loop {
            passes += 1;
            if passes > self.limits.max_expansion_depth {
                return Err(BindSpecError::ExpansionDepthExceeded {
                    limit: self.limits.max_expansion_depth,
                });
            }
            let tokens = parse_template_tokens(&current, &self.limits)?;
            let mut next = String::with_capacity(current.len());
            let mut changed = false;
            let mut pass_unresolved = BTreeSet::new();

            for token in tokens {
                match token {
                    TemplateToken::Literal(text) => {
                        next.push_str(&text);
                    }
                    TemplateToken::Placeholder {
                        raw,
                        name,
                        filter,
                        inline_default,
                    } => {
                        let resolved = match self.resolve_value(&name)? {
                            Some(b) => Some(b),
                            None => match inline_default {
                                Some(def_raw) => {
                                    let kind = self.spec_kind(&name);
                                    let escape = self.spec_escape(&name);
                                    let scope = self.spec_scope(&name);
                                    let parsed = PlaceholderValue::parse_for_kind(&def_raw, kind)?;
                                    let rendered =
                                        apply_escape(&name, &parsed.format_value(), escape)?;
                                    Some(ResolvedBinding {
                                        name: name.clone(),
                                        raw_value: parsed,
                                        rendered,
                                        origin: BindOrigin::InlineDefault,
                                        scope,
                                    })
                                }
                                None => None,
                            },
                        };

                        match resolved {
                            Some(mut binding) => {
                                let value_text = match filter {
                                    Some(ref flt) => {
                                        let filtered = apply_filter(&binding.rendered, flt)?;
                                        let escape = self.spec_escape(&name);
                                        apply_escape(&name, &filtered, escape)?
                                    }
                                    None => binding.rendered.clone(),
                                };
                                if let BindOrigin::Fallback(ref src) = binding.origin {
                                    applied_fallbacks.insert(name.clone(), src.clone());
                                    diagnostics.push(format!("占位符 {name} 使用回退来源 {src}"));
                                }
                                binding.rendered = value_text.clone();
                                bindings.insert(name.clone(), binding);
                                next.push_str(&value_text);
                                changed = true;
                            }
                            None => {
                                if self.spec_required(&name) {
                                    return Err(BindSpecError::MissingRequiredBinding { name });
                                }
                                pass_unresolved.insert(name.clone());
                                diagnostics.push(format!("可选占位符 {name} 未绑定，保留原样"));
                                next.push_str(&raw);
                            }
                        }
                    }
                }
                if next.len() > self.limits.max_output_bytes {
                    return Err(BindSpecError::OutputTooLarge {
                        actual: next.len(),
                        limit: self.limits.max_output_bytes,
                    });
                }
            }

            if !changed {
                unresolved_optional = pass_unresolved;
                break;
            }
            if !next.contains("{{") {
                unresolved_optional = pass_unresolved;
                current = next;
                break;
            }
            current = next;
        }

        let output_bytes = current.len();
        Ok(ExpansionReport {
            output: current,
            bindings,
            unresolved_optional,
            applied_fallbacks,
            expansion_passes: passes,
            output_bytes,
            diagnostics,
        })
    }
}

#[cfg(test)]
mod tests;
