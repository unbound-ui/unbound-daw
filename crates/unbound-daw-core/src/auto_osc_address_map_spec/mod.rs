use std::fmt;

const MAX_ADDRESS_LEN: usize = 128;
const MIN_ADDRESS_SEGMENTS: usize = 1;
const MAX_ADDRESS_SEGMENTS: usize = 8;
const MAX_SEGMENT_LEN: usize = 32;
const MAX_TYPE_TAG_COUNT: usize = 8;
const MIN_RATE_LIMIT_HZ: u32 = 1;
const MAX_RATE_LIMIT_HZ: u32 = 1000;
const MIN_BURST_CAPACITY: u32 = 1;
const MAX_BURST_CAPACITY: u32 = 256;
const MAX_MAPPINGS: usize = 256;
const MAX_EXPONENT: f64 = 10.0;
const MIN_EXPONENT: f64 = 0.1;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum OscAddressMapError {
    EmptyAddress,
    AddressTooLong {
        len: usize,
        max: usize,
    },
    MissingLeadingSlash {
        address: String,
    },
    TrailingSlash {
        address: String,
    },
    EmptySegment {
        address: String,
    },
    TooManySegments {
        count: usize,
        max: usize,
    },
    SegmentTooLong {
        segment: String,
        max: usize,
    },
    InvalidAddressChar {
        address: String,
        ch: char,
    },
    WildcardDisallowed {
        address: String,
        ch: char,
    },
    InvalidWildcardPattern {
        pattern: String,
        reason: &'static str,
    },
    AmbiguousPattern {
        pattern: String,
        reason: &'static str,
    },
    EmptyTypeTags,
    TooManyTypeTags {
        count: usize,
        max: usize,
    },
    UnsupportedTypeTag {
        ch: char,
    },
    TypeTagCountMismatch {
        expected: usize,
        actual: usize,
    },
    TypeTagMismatch {
        index: usize,
        expected: char,
        actual: char,
    },
    NonFiniteFloat {
        context: &'static str,
    },
    InvalidParameterRange {
        min: f64,
        max: f64,
    },
    InvalidLogRangeMin {
        min: f64,
    },
    InvalidExponent {
        exponent: f64,
    },
    ValueOutOfRange {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidRateLimitHz {
        hz: u32,
        min: u32,
        max: u32,
    },
    InvalidBurstCapacity {
        capacity: u32,
        min: u32,
        max: u32,
    },
    InvalidAcquireCost,
    TimestampRegression {
        last_ms: u64,
        now_ms: u64,
    },
    EmptyParamId,
    DuplicateAddress {
        address: String,
    },
    DuplicateParamId {
        param_id: String,
    },
    RegistryFull {
        max: usize,
    },
    MappingNotFound {
        key: String,
    },
    RateLimitExceeded {
        address: String,
    },
    UnsupportedConversionTag {
        tag: char,
    },
}

impl fmt::Display for OscAddressMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAddress => write!(f, "地址路径不能为空"),
            Self::AddressTooLong { len, max } => {
                write!(f, "地址路径长度 {len} 超过上限 {max}")
            }
            Self::MissingLeadingSlash { address } => {
                write!(f, "地址路径必须以斜杠开头：{address}")
            }
            Self::TrailingSlash { address } => {
                write!(f, "地址路径不能以斜杠结尾：{address}")
            }
            Self::EmptySegment { address } => {
                write!(f, "地址路径包含空分段：{address}")
            }
            Self::TooManySegments { count, max } => {
                write!(f, "地址分段数量 {count} 超过上限 {max}")
            }
            Self::SegmentTooLong { segment, max } => {
                write!(f, "地址分段长度超过上限 {max}：{segment}")
            }
            Self::InvalidAddressChar { address, ch } => {
                write!(f, "地址路径 {address} 含有非法字符 '{ch}'")
            }
            Self::WildcardDisallowed { address, ch } => {
                write!(f, "具体绑定地址 {address} 禁止包含通配符 '{ch}'")
            }
            Self::InvalidWildcardPattern { pattern, reason } => {
                write!(f, "通配模式 {pattern} 无效：{reason}")
            }
            Self::AmbiguousPattern { pattern, reason } => {
                write!(f, "通配模式 {pattern} 存在歧义：{reason}")
            }
            Self::EmptyTypeTags => write!(f, "类型标签序列不能为空"),
            Self::TooManyTypeTags { count, max } => {
                write!(f, "类型标签数量 {count} 超过上限 {max}")
            }
            Self::UnsupportedTypeTag { ch } => {
                write!(f, "不支持的 OSC 类型标签 '{ch}'，仅允许 f/i/s/T/F")
            }
            Self::TypeTagCountMismatch { expected, actual } => {
                write!(f, "类型标签数量不匹配：期望 {expected}，实际 {actual}")
            }
            Self::TypeTagMismatch {
                index,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "第 {index} 个参数类型不匹配：期望 '{expected}'，实际 '{actual}'"
                )
            }
            Self::NonFiniteFloat { context } => {
                write!(f, "{context}包含非有限浮点数")
            }
            Self::InvalidParameterRange { min, max } => {
                write!(f, "参数范围无效：最小值 {min} 必须小于最大值 {max}")
            }
            Self::InvalidLogRangeMin { min } => {
                write!(f, "对数映射最小值必须大于零，当前为 {min}")
            }
            Self::InvalidExponent { exponent } => {
                write!(
                    f,
                    "指数映射幂次 {exponent} 无效，必须在 [{MIN_EXPONENT}, {MAX_EXPONENT}] 内"
                )
            }
            Self::ValueOutOfRange { value, min, max } => {
                write!(f, "数值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidRateLimitHz { hz, min, max } => {
                write!(f, "限流频率 {hz} 无效，必须在 [{min}, {max}] 赫兹内")
            }
            Self::InvalidBurstCapacity { capacity, min, max } => {
                write!(f, "突发令牌容量 {capacity} 无效，必须在 [{min}, {max}] 内")
            }
            Self::InvalidAcquireCost => write!(f, "令牌申请数量必须大于零"),
            Self::TimestampRegression { last_ms, now_ms } => {
                write!(f, "时间戳发生倒退：上次 {last_ms} 毫秒，当前 {now_ms} 毫秒")
            }
            Self::EmptyParamId => write!(f, "参数标识不能为空"),
            Self::DuplicateAddress { address } => {
                write!(f, "地址路径已存在重复绑定：{address}")
            }
            Self::DuplicateParamId { param_id } => {
                write!(f, "参数标识已存在重复绑定：{param_id}")
            }
            Self::RegistryFull { max } => {
                write!(f, "映射注册表已达到上限 {max}")
            }
            Self::MappingNotFound { key } => {
                write!(f, "未找到对应的参数映射：{key}")
            }
            Self::RateLimitExceeded { address } => {
                write!(f, "地址 {address} 触发速率限流")
            }
            Self::UnsupportedConversionTag { tag } => {
                write!(f, "类型标签 '{tag}' 不支持归一化数值双向转换")
            }
        }
    }
}

impl std::error::Error for OscAddressMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscTypeTag {
    Float32,
    Int32,
    String,
    True,
    False,
}

impl OscTypeTag {
    pub fn from_char(ch: char) -> Result<Self, OscAddressMapError> {
        match ch {
            'f' => Ok(Self::Float32),
            'i' => Ok(Self::Int32),
            's' => Ok(Self::String),
            'T' => Ok(Self::True),
            'F' => Ok(Self::False),
            _ => Err(OscAddressMapError::UnsupportedTypeTag { ch }),
        }
    }

    pub fn as_char(self) -> char {
        match self {
            Self::Float32 => 'f',
            Self::Int32 => 'i',
            Self::String => 's',
            Self::True => 'T',
            Self::False => 'F',
        }
    }

    pub fn is_bool_tag(self) -> bool {
        matches!(self, Self::True | Self::False)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscValue {
    Float32(f32),
    Int32(i32),
    String(String),
    True,
    False,
}

impl OscValue {
    pub fn type_tag(&self) -> OscTypeTag {
        match self {
            Self::Float32(_) => OscTypeTag::Float32,
            Self::Int32(_) => OscTypeTag::Int32,
            Self::String(_) => OscTypeTag::String,
            Self::True => OscTypeTag::True,
            Self::False => OscTypeTag::False,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MappingCurve {
    Linear,
    Logarithmic,
    Exponential { exponent: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterRange {
    min: f64,
    max: f64,
    curve: MappingCurve,
    clamp: bool,
}

impl ParameterRange {
    pub fn new(
        min: f64,
        max: f64,
        curve: MappingCurve,
        clamp: bool,
    ) -> Result<Self, OscAddressMapError> {
        if !min.is_finite() || !max.is_finite() {
            return Err(OscAddressMapError::NonFiniteFloat {
                context: "参数范围边界",
            });
        }
        if max <= min || (max - min) <= EPSILON {
            return Err(OscAddressMapError::InvalidParameterRange { min, max });
        }
        match curve {
            MappingCurve::Linear => {}
            MappingCurve::Logarithmic => {
                if min <= 0.0 {
                    return Err(OscAddressMapError::InvalidLogRangeMin { min });
                }
            }
            MappingCurve::Exponential { exponent } => {
                if !exponent.is_finite() || exponent < MIN_EXPONENT || exponent > MAX_EXPONENT {
                    return Err(OscAddressMapError::InvalidExponent { exponent });
                }
            }
        }
        Ok(Self {
            min,
            max,
            curve,
            clamp,
        })
    }

    pub fn min(&self) -> f64 {
        self.min
    }

    pub fn max(&self) -> f64 {
        self.max
    }

    pub fn curve(&self) -> MappingCurve {
        self.curve
    }

    pub fn clamp(&self) -> bool {
        self.clamp
    }

    pub fn normalize(&self, raw: f64) -> Result<f64, OscAddressMapError> {
        if !raw.is_finite() {
            return Err(OscAddressMapError::NonFiniteFloat {
                context: "待归一化参数值",
            });
        }
        let value = if self.clamp {
            raw.clamp(self.min, self.max)
        } else if raw < self.min || raw > self.max {
            return Err(OscAddressMapError::ValueOutOfRange {
                value: raw,
                min: self.min,
                max: self.max,
            });
        } else {
            raw
        };
        let norm = match self.curve {
            MappingCurve::Linear => (value - self.min) / (self.max - self.min),
            MappingCurve::Logarithmic => (value / self.min).ln() / (self.max / self.min).ln(),
            MappingCurve::Exponential { exponent } => {
                let linear = (value - self.min) / (self.max - self.min);
                linear.powf(1.0 / exponent)
            }
        };
        Ok(norm.clamp(0.0, 1.0))
    }

    pub fn denormalize(&self, normalized: f64) -> Result<f64, OscAddressMapError> {
        if !normalized.is_finite() {
            return Err(OscAddressMapError::NonFiniteFloat {
                context: "归一化输入值",
            });
        }
        let norm = if self.clamp {
            normalized.clamp(0.0, 1.0)
        } else if !(0.0..=1.0).contains(&normalized) {
            return Err(OscAddressMapError::ValueOutOfRange {
                value: normalized,
                min: 0.0,
                max: 1.0,
            });
        } else {
            normalized
        };
        let raw = match self.curve {
            MappingCurve::Linear => self.min + norm * (self.max - self.min),
            MappingCurve::Logarithmic => self.min * (self.max / self.min).powf(norm),
            MappingCurve::Exponential { exponent } => {
                self.min + (self.max - self.min) * norm.powf(exponent)
            }
        };
        Ok(raw.clamp(self.min, self.max))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RateLimitBudget {
    max_hz: u32,
    burst_capacity: u32,
    tokens: f64,
    last_timestamp_ms: Option<u64>,
}

impl RateLimitBudget {
    pub fn new(max_hz: u32, burst_capacity: u32) -> Result<Self, OscAddressMapError> {
        if max_hz < MIN_RATE_LIMIT_HZ || max_hz > MAX_RATE_LIMIT_HZ {
            return Err(OscAddressMapError::InvalidRateLimitHz {
                hz: max_hz,
                min: MIN_RATE_LIMIT_HZ,
                max: MAX_RATE_LIMIT_HZ,
            });
        }
        if burst_capacity < MIN_BURST_CAPACITY || burst_capacity > MAX_BURST_CAPACITY {
            return Err(OscAddressMapError::InvalidBurstCapacity {
                capacity: burst_capacity,
                min: MIN_BURST_CAPACITY,
                max: MAX_BURST_CAPACITY,
            });
        }
        Ok(Self {
            max_hz,
            burst_capacity,
            tokens: f64::from(burst_capacity),
            last_timestamp_ms: None,
        })
    }

    pub fn max_hz(&self) -> u32 {
        self.max_hz
    }

    pub fn burst_capacity(&self) -> u32 {
        self.burst_capacity
    }

    pub fn remaining_tokens(&self) -> f64 {
        self.tokens
    }

    pub fn try_acquire(&mut self, now_ms: u64, cost: u32) -> Result<bool, OscAddressMapError> {
        if cost == 0 {
            return Err(OscAddressMapError::InvalidAcquireCost);
        }
        if let Some(last_ms) = self.last_timestamp_ms {
            if now_ms < last_ms {
                return Err(OscAddressMapError::TimestampRegression { last_ms, now_ms });
            }
            let elapsed_ms = (now_ms - last_ms) as f64;
            let refill = elapsed_ms * f64::from(self.max_hz) / 1000.0;
            self.tokens = (self.tokens + refill).min(f64::from(self.burst_capacity));
        }
        self.last_timestamp_ms = Some(now_ms);
        let needed = f64::from(cost);
        if self.tokens + EPSILON >= needed {
            self.tokens = (self.tokens - needed).max(0.0);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn reset(&mut self, now_ms: u64) {
        self.tokens = f64::from(self.burst_capacity);
        self.last_timestamp_ms = Some(now_ms);
    }
}

fn is_wildcard_char(ch: char) -> bool {
    matches!(ch, '*' | '?' | '[' | ']' | '{' | '}')
}

fn is_allowed_literal_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.')
}

pub fn validate_osc_address(address: &str) -> Result<Vec<String>, OscAddressMapError> {
    if address.is_empty() {
        return Err(OscAddressMapError::EmptyAddress);
    }
    if address.len() > MAX_ADDRESS_LEN {
        return Err(OscAddressMapError::AddressTooLong {
            len: address.len(),
            max: MAX_ADDRESS_LEN,
        });
    }
    if !address.starts_with('/') {
        return Err(OscAddressMapError::MissingLeadingSlash {
            address: address.to_owned(),
        });
    }
    if address.ends_with('/') {
        return Err(OscAddressMapError::TrailingSlash {
            address: address.to_owned(),
        });
    }
    let mut segments = Vec::new();
    for raw_seg in address[1..].split('/') {
        if raw_seg.is_empty() {
            return Err(OscAddressMapError::EmptySegment {
                address: address.to_owned(),
            });
        }
        if raw_seg.len() > MAX_SEGMENT_LEN {
            return Err(OscAddressMapError::SegmentTooLong {
                segment: raw_seg.to_owned(),
                max: MAX_SEGMENT_LEN,
            });
        }
        for ch in raw_seg.chars() {
            if is_wildcard_char(ch) {
                return Err(OscAddressMapError::WildcardDisallowed {
                    address: address.to_owned(),
                    ch,
                });
            }
            if !is_allowed_literal_char(ch) {
                return Err(OscAddressMapError::InvalidAddressChar {
                    address: address.to_owned(),
                    ch,
                });
            }
        }
        segments.push(raw_seg.to_owned());
    }
    if segments.len() < MIN_ADDRESS_SEGMENTS || segments.len() > MAX_ADDRESS_SEGMENTS {
        return Err(OscAddressMapError::TooManySegments {
            count: segments.len(),
            max: MAX_ADDRESS_SEGMENTS,
        });
    }
    Ok(segments)
}

pub fn validate_osc_pattern(pattern: &str) -> Result<Vec<String>, OscAddressMapError> {
    if pattern.is_empty() {
        return Err(OscAddressMapError::EmptyAddress);
    }
    if pattern.len() > MAX_ADDRESS_LEN {
        return Err(OscAddressMapError::AddressTooLong {
            len: pattern.len(),
            max: MAX_ADDRESS_LEN,
        });
    }
    if !pattern.starts_with('/') {
        return Err(OscAddressMapError::MissingLeadingSlash {
            address: pattern.to_owned(),
        });
    }
    if pattern.ends_with('/') {
        return Err(OscAddressMapError::TrailingSlash {
            address: pattern.to_owned(),
        });
    }
    let raw_segments: Vec<&str> = pattern[1..].split('/').collect();
    if raw_segments.len() > MAX_ADDRESS_SEGMENTS {
        return Err(OscAddressMapError::TooManySegments {
            count: raw_segments.len(),
            max: MAX_ADDRESS_SEGMENTS,
        });
    }
    if let Some(first) = raw_segments.first()
        && first.chars().any(is_wildcard_char)
    {
        return Err(OscAddressMapError::AmbiguousPattern {
            pattern: pattern.to_owned(),
            reason: "首段命名空间禁止使用通配符",
        });
    }
    let mut segments = Vec::with_capacity(raw_segments.len());
    for seg in raw_segments {
        if seg.is_empty() {
            return Err(OscAddressMapError::EmptySegment {
                address: pattern.to_owned(),
            });
        }
        if seg.len() > MAX_SEGMENT_LEN {
            return Err(OscAddressMapError::SegmentTooLong {
                segment: seg.to_owned(),
                max: MAX_SEGMENT_LEN,
            });
        }
        validate_pattern_segment(pattern, seg)?;
        segments.push(seg.to_owned());
    }
    Ok(segments)
}

fn validate_pattern_segment(pattern: &str, seg: &str) -> Result<(), OscAddressMapError> {
    let mut prev_wildcard: Option<char> = None;
    let mut in_bracket = false;
    let mut in_brace = false;
    let mut brace_has_content = false;
    let mut alt_has_content = false;
    let mut bracket_has_content = false;
    for ch in seg.chars() {
        if ch == '[' {
            if in_bracket || in_brace {
                return Err(OscAddressMapError::AmbiguousPattern {
                    pattern: pattern.to_owned(),
                    reason: "禁止嵌套字符集通配符",
                });
            }
            in_bracket = true;
            bracket_has_content = false;
            prev_wildcard = None;
            continue;
        }
        if ch == ']' {
            if !in_bracket || !bracket_has_content {
                return Err(OscAddressMapError::InvalidWildcardPattern {
                    pattern: pattern.to_owned(),
                    reason: "字符集括号未闭合或内容为空",
                });
            }
            in_bracket = false;
            continue;
        }
        if ch == '{' {
            if in_brace || in_bracket {
                return Err(OscAddressMapError::AmbiguousPattern {
                    pattern: pattern.to_owned(),
                    reason: "禁止嵌套花括号通配符",
                });
            }
            in_brace = true;
            brace_has_content = false;
            alt_has_content = false;
            prev_wildcard = None;
            continue;
        }
        if ch == '}' {
            if !in_brace || !brace_has_content || !alt_has_content {
                return Err(OscAddressMapError::InvalidWildcardPattern {
                    pattern: pattern.to_owned(),
                    reason: "花括号未闭合或存在空候选项",
                });
            }
            in_brace = false;
            continue;
        }
        if in_brace {
            if ch == ',' {
                if !alt_has_content {
                    return Err(OscAddressMapError::InvalidWildcardPattern {
                        pattern: pattern.to_owned(),
                        reason: "花括号候选项不能为空",
                    });
                }
                alt_has_content = false;
                continue;
            }
            if !is_allowed_literal_char(ch) {
                return Err(OscAddressMapError::InvalidAddressChar {
                    address: pattern.to_owned(),
                    ch,
                });
            }
            brace_has_content = true;
            alt_has_content = true;
            continue;
        }
        if in_bracket {
            if !is_allowed_literal_char(ch) && ch != '!' {
                return Err(OscAddressMapError::InvalidAddressChar {
                    address: pattern.to_owned(),
                    ch,
                });
            }
            bracket_has_content = true;
            continue;
        }
        if ch == '*' || ch == '?' {
            if prev_wildcard == Some('*') && (ch == '*' || ch == '?') {
                return Err(OscAddressMapError::AmbiguousPattern {
                    pattern: pattern.to_owned(),
                    reason: "禁止连续叠加星号或问号通配符",
                });
            }
            if prev_wildcard == Some('?') && ch == '*' {
                return Err(OscAddressMapError::AmbiguousPattern {
                    pattern: pattern.to_owned(),
                    reason: "禁止连续叠加问号与星号通配符",
                });
            }
            prev_wildcard = Some(ch);
            continue;
        }
        if !is_allowed_literal_char(ch) {
            return Err(OscAddressMapError::InvalidAddressChar {
                address: pattern.to_owned(),
                ch,
            });
        }
        prev_wildcard = None;
    }
    if in_bracket || in_brace {
        return Err(OscAddressMapError::InvalidWildcardPattern {
            pattern: pattern.to_owned(),
            reason: "通配符括号未闭合",
        });
    }
    Ok(())
}

pub fn validate_type_tags(tags: &str) -> Result<Vec<OscTypeTag>, OscAddressMapError> {
    if tags.is_empty() {
        return Err(OscAddressMapError::EmptyTypeTags);
    }
    let count = tags.chars().count();
    if count > MAX_TYPE_TAG_COUNT {
        return Err(OscAddressMapError::TooManyTypeTags {
            count,
            max: MAX_TYPE_TAG_COUNT,
        });
    }
    let mut parsed = Vec::with_capacity(count);
    for ch in tags.chars() {
        parsed.push(OscTypeTag::from_char(ch)?);
    }
    Ok(parsed)
}

pub fn validate_values_against_tags(
    tags: &[OscTypeTag],
    values: &[OscValue],
) -> Result<(), OscAddressMapError> {
    if tags.len() != values.len() {
        return Err(OscAddressMapError::TypeTagCountMismatch {
            expected: tags.len(),
            actual: values.len(),
        });
    }
    for (index, (expected, value)) in tags.iter().zip(values.iter()).enumerate() {
        let actual = value.type_tag();
        if *expected != actual {
            return Err(OscAddressMapError::TypeTagMismatch {
                index,
                expected: expected.as_char(),
                actual: actual.as_char(),
            });
        }
        if let OscValue::Float32(v) = value
            && !v.is_finite()
        {
            return Err(OscAddressMapError::NonFiniteFloat {
                context: "输入消息浮点参数",
            });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscParameterMapping {
    pub address: String,
    pub param_id: String,
    pub type_tags: Vec<OscTypeTag>,
    pub range: ParameterRange,
    pub budget: RateLimitBudget,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutedParameter {
    pub param_id: String,
    pub address: String,
    pub normalized: Option<f64>,
    pub values: Vec<OscValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EncodedOscMessage {
    pub address: String,
    pub type_tags: String,
    pub value: OscValue,
}

#[derive(Debug, Clone, Default)]
pub struct OscAddressMapRegistry {
    entries: Vec<OscParameterMapping>,
}

impl OscAddressMapRegistry {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn register(&mut self, mapping: OscParameterMapping) -> Result<(), OscAddressMapError> {
        if self.entries.len() >= MAX_MAPPINGS {
            return Err(OscAddressMapError::RegistryFull { max: MAX_MAPPINGS });
        }
        validate_osc_address(&mapping.address)?;
        if mapping.param_id.trim().is_empty() {
            return Err(OscAddressMapError::EmptyParamId);
        }
        if mapping.type_tags.is_empty() {
            return Err(OscAddressMapError::EmptyTypeTags);
        }
        if mapping.type_tags.len() > MAX_TYPE_TAG_COUNT {
            return Err(OscAddressMapError::TooManyTypeTags {
                count: mapping.type_tags.len(),
                max: MAX_TYPE_TAG_COUNT,
            });
        }
        if self.entries.iter().any(|e| e.address == mapping.address) {
            return Err(OscAddressMapError::DuplicateAddress {
                address: mapping.address,
            });
        }
        if self.entries.iter().any(|e| e.param_id == mapping.param_id) {
            return Err(OscAddressMapError::DuplicateParamId {
                param_id: mapping.param_id,
            });
        }
        self.entries.push(mapping);
        Ok(())
    }

    pub fn lookup_by_address(&self, address: &str) -> Option<&OscParameterMapping> {
        self.entries.iter().find(|e| e.address == address)
    }

    pub fn lookup_by_param_id(&self, param_id: &str) -> Option<&OscParameterMapping> {
        self.entries.iter().find(|e| e.param_id == param_id)
    }

    pub fn route_message(
        &mut self,
        address: &str,
        tags: &str,
        values: &[OscValue],
        now_ms: u64,
    ) -> Result<RoutedParameter, OscAddressMapError> {
        validate_osc_address(address)?;
        let parsed_tags = validate_type_tags(tags)?;
        validate_values_against_tags(&parsed_tags, values)?;
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.address == address)
            .ok_or_else(|| OscAddressMapError::MappingNotFound {
                key: address.to_owned(),
            })?;
        if entry.type_tags != parsed_tags {
            if entry.type_tags.len() != parsed_tags.len() {
                return Err(OscAddressMapError::TypeTagCountMismatch {
                    expected: entry.type_tags.len(),
                    actual: parsed_tags.len(),
                });
            }
            for (index, (expected, actual)) in
                entry.type_tags.iter().zip(parsed_tags.iter()).enumerate()
            {
                if expected != actual {
                    return Err(OscAddressMapError::TypeTagMismatch {
                        index,
                        expected: expected.as_char(),
                        actual: actual.as_char(),
                    });
                }
            }
        }
        if !entry.budget.try_acquire(now_ms, 1)? {
            return Err(OscAddressMapError::RateLimitExceeded {
                address: address.to_owned(),
            });
        }
        let normalized = if values.len() == 1 {
            match &values[0] {
                OscValue::Float32(v) => Some(entry.range.normalize(f64::from(*v))?),
                OscValue::Int32(v) => Some(entry.range.normalize(f64::from(*v))?),
                OscValue::True => Some(1.0),
                OscValue::False => Some(0.0),
                OscValue::String(_) => None,
            }
        } else {
            None
        };
        Ok(RoutedParameter {
            param_id: entry.param_id.clone(),
            address: entry.address.clone(),
            normalized,
            values: values.to_vec(),
        })
    }

    pub fn encode_normalized(
        &self,
        param_id: &str,
        normalized: f64,
    ) -> Result<EncodedOscMessage, OscAddressMapError> {
        let entry = self.lookup_by_param_id(param_id).ok_or_else(|| {
            OscAddressMapError::MappingNotFound {
                key: param_id.to_owned(),
            }
        })?;
        if entry.type_tags.len() != 1 {
            return Err(OscAddressMapError::TypeTagCountMismatch {
                expected: 1,
                actual: entry.type_tags.len(),
            });
        }
        let tag = entry.type_tags[0];
        let value = match tag {
            OscTypeTag::Float32 => OscValue::Float32(entry.range.denormalize(normalized)? as f32),
            OscTypeTag::Int32 => {
                OscValue::Int32(entry.range.denormalize(normalized)?.round() as i32)
            }
            OscTypeTag::True => {
                if !normalized.is_finite() {
                    return Err(OscAddressMapError::NonFiniteFloat {
                        context: "布尔归一化输入",
                    });
                }
                if normalized >= 0.5 {
                    OscValue::True
                } else {
                    OscValue::False
                }
            }
            OscTypeTag::False => {
                if !normalized.is_finite() {
                    return Err(OscAddressMapError::NonFiniteFloat {
                        context: "布尔归一化输入",
                    });
                }
                if normalized >= 0.5 {
                    OscValue::True
                } else {
                    OscValue::False
                }
            }
            OscTypeTag::String => {
                return Err(OscAddressMapError::UnsupportedConversionTag { tag: tag.as_char() });
            }
        };
        Ok(EncodedOscMessage {
            address: entry.address.clone(),
            type_tags: value.type_tag().as_char().to_string(),
            value,
        })
    }
}

#[cfg(test)]
mod tests;
