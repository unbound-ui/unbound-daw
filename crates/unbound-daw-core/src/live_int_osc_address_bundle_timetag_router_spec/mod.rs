use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_ADDRESS_LEN: usize = 512;
const MAX_PATTERN_SEGMENTS: usize = 32;
const MAX_MATCH_STEPS: usize = 8192;
const MAX_BUNDLE_DEPTH: usize = 8;
const MAX_BUNDLE_ELEMENTS: usize = 512;
const MAX_TYPE_TAG_LEN: usize = 128;
const MAX_ARRAY_DEPTH: usize = 8;
const MAX_STRING_LEN: usize = 4096;
const MAX_BLOB_LEN: usize = 65536;
const MAX_PACKET_BYTES: usize = 131072;
const OSC_BUNDLE_HEADER: &[u8; 8] = b"#bundle\0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscRouterError {
    InvalidAddress(String),
    InvalidPattern(String),
    PatternComplexityExceeded {
        max_steps: usize,
    },
    InvalidTypeTag(String),
    TypeMismatch {
        index: usize,
        expected: OscTypeTag,
        actual: OscTypeTag,
    },
    ArgumentCountMismatch {
        expected: usize,
        actual: usize,
    },
    ArgumentOutOfRange {
        index: usize,
        reason: String,
    },
    NonFiniteFloat {
        index: usize,
    },
    BundleDepthExceeded {
        depth: usize,
        max_depth: usize,
    },
    BundleElementLimitExceeded {
        count: usize,
        max_count: usize,
    },
    InvalidBundleTimeTagOrder {
        parent: NtpTimeTag,
        child: NtpTimeTag,
    },
    PacketDecodeError(String),
    PacketEncodeError(String),
    DuplicateRouteId(String),
    RouteNotFound(String),
    FeedbackCapacityExceeded {
        max_targets: usize,
    },
}

impl fmt::Display for OscRouterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAddress(msg) => write!(f, "无效的 OSC 地址: {msg}"),
            Self::InvalidPattern(msg) => write!(f, "无效的 OSC 地址匹配模式: {msg}"),
            Self::PatternComplexityExceeded { max_steps } => {
                write!(f, "OSC 模式匹配步数超出上限: {max_steps}")
            }
            Self::InvalidTypeTag(msg) => write!(f, "无效的 OSC 类型标签: {msg}"),
            Self::TypeMismatch {
                index,
                expected,
                actual,
            } => write!(
                f,
                "第 {index} 个参数类型不匹配，期望 {}，实际 {}",
                expected.as_char(),
                actual.as_char()
            ),
            Self::ArgumentCountMismatch { expected, actual } => {
                write!(f, "参数数量不匹配，期望 {expected}，实际 {actual}")
            }
            Self::ArgumentOutOfRange { index, reason } => {
                write!(f, "第 {index} 个参数越界: {reason}")
            }
            Self::NonFiniteFloat { index } => {
                write!(f, "第 {index} 个浮点参数为非有限值")
            }
            Self::BundleDepthExceeded { depth, max_depth } => {
                write!(f, "Bundle 嵌套深度 {depth} 超出上限 {max_depth}")
            }
            Self::BundleElementLimitExceeded { count, max_count } => {
                write!(f, "Bundle 元素数量 {count} 超出上限 {max_count}")
            }
            Self::InvalidBundleTimeTagOrder { parent, child } => write!(
                f,
                "子 Bundle 时间戳 {} 早于父 Bundle 时间戳 {}",
                child.to_u64(),
                parent.to_u64()
            ),
            Self::PacketDecodeError(msg) => write!(f, "OSC 数据包解码失败: {msg}"),
            Self::PacketEncodeError(msg) => write!(f, "OSC 数据包编码失败: {msg}"),
            Self::DuplicateRouteId(id) => write!(f, "路由标识符重复: {id}"),
            Self::RouteNotFound(id) => write!(f, "未找到指定路由: {id}"),
            Self::FeedbackCapacityExceeded { max_targets } => {
                write!(f, "状态反馈节流目标数量超出上限: {max_targets}")
            }
        }
    }
}

impl std::error::Error for OscRouterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NtpTimeTag {
    pub seconds: u32,
    pub fraction: u32,
}

impl NtpTimeTag {
    pub fn new(seconds: u32, fraction: u32) -> Self {
        Self { seconds, fraction }
    }

    pub fn immediate() -> Self {
        Self {
            seconds: 0,
            fraction: 1,
        }
    }

    pub fn is_immediate(self) -> bool {
        self.seconds == 0 && self.fraction == 1
    }

    pub fn to_u64(self) -> u64 {
        ((self.seconds as u64) << 32) | (self.fraction as u64)
    }

    pub fn from_u64(raw: u64) -> Self {
        Self {
            seconds: (raw >> 32) as u32,
            fraction: raw as u32,
        }
    }

    pub fn from_millis(ms: u64) -> Self {
        let seconds = (ms / 1000) as u32;
        let rem_ms = ms % 1000;
        let fraction = (((rem_ms as u128) << 32) / 1000) as u32;
        Self { seconds, fraction }
    }

    pub fn to_millis_approx(self) -> u64 {
        let frac_ms = (((self.fraction as u128) * 1000) >> 32) as u64;
        (self.seconds as u64)
            .saturating_mul(1000)
            .saturating_add(frac_ms)
    }

    pub fn is_due_at(self, now: Self) -> bool {
        if self.is_immediate() {
            return true;
        }
        self.to_u64() <= now.to_u64()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscTypeTag {
    Int32,
    Float32,
    String,
    Blob,
    Int64,
    TimeTag,
    Float64,
    Char,
    RgbaColor,
    True,
    False,
    Nil,
    Impulse,
    ArrayStart,
    ArrayEnd,
}

impl OscTypeTag {
    pub fn as_char(self) -> char {
        match self {
            Self::Int32 => 'i',
            Self::Float32 => 'f',
            Self::String => 's',
            Self::Blob => 'b',
            Self::Int64 => 'h',
            Self::TimeTag => 't',
            Self::Float64 => 'd',
            Self::Char => 'c',
            Self::RgbaColor => 'r',
            Self::True => 'T',
            Self::False => 'F',
            Self::Nil => 'N',
            Self::Impulse => 'I',
            Self::ArrayStart => '[',
            Self::ArrayEnd => ']',
        }
    }

    pub fn from_char(ch: char) -> Result<Self, OscRouterError> {
        match ch {
            'i' => Ok(Self::Int32),
            'f' => Ok(Self::Float32),
            's' => Ok(Self::String),
            'b' => Ok(Self::Blob),
            'h' => Ok(Self::Int64),
            't' => Ok(Self::TimeTag),
            'd' => Ok(Self::Float64),
            'c' => Ok(Self::Char),
            'r' => Ok(Self::RgbaColor),
            'T' => Ok(Self::True),
            'F' => Ok(Self::False),
            'N' => Ok(Self::Nil),
            'I' => Ok(Self::Impulse),
            '[' => Ok(Self::ArrayStart),
            ']' => Ok(Self::ArrayEnd),
            other => Err(OscRouterError::InvalidTypeTag(format!(
                "不支持的类型标签字符: '{other}'"
            ))),
        }
    }
}

pub fn parse_type_tag_string(raw: &str) -> Result<Vec<OscTypeTag>, OscRouterError> {
    if !raw.starts_with(',') {
        return Err(OscRouterError::InvalidTypeTag(
            "类型标签字符串必须以逗号开头".to_string(),
        ));
    }
    let body = &raw[1..];
    if body.len() > MAX_TYPE_TAG_LEN {
        return Err(OscRouterError::InvalidTypeTag(format!(
            "类型标签长度超出上限 {MAX_TYPE_TAG_LEN}"
        )));
    }
    let mut tags = Vec::with_capacity(body.len());
    let mut depth: usize = 0;
    for ch in body.chars() {
        let tag = OscTypeTag::from_char(ch)?;
        match tag {
            OscTypeTag::ArrayStart => {
                depth += 1;
                if depth > MAX_ARRAY_DEPTH {
                    return Err(OscRouterError::InvalidTypeTag(format!(
                        "数组类型嵌套深度超出上限 {MAX_ARRAY_DEPTH}"
                    )));
                }
            }
            OscTypeTag::ArrayEnd => {
                if depth == 0 {
                    return Err(OscRouterError::InvalidTypeTag(
                        "存在未配对的数组结束标签 ']'".to_string(),
                    ));
                }
                depth -= 1;
            }
            _ => {}
        }
        tags.push(tag);
    }
    if depth != 0 {
        return Err(OscRouterError::InvalidTypeTag(
            "存在未闭合的数组开始标签 '['".to_string(),
        ));
    }
    Ok(tags)
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscValue {
    Int32(i32),
    Float32(f32),
    String(String),
    Blob(Vec<u8>),
    Int64(i64),
    TimeTag(NtpTimeTag),
    Float64(f64),
    Char(char),
    RgbaColor([u8; 4]),
    Bool(bool),
    Nil,
    Impulse,
    Array(Vec<OscValue>),
}

impl OscValue {
    pub fn primary_tag(&self) -> OscTypeTag {
        match self {
            Self::Int32(_) => OscTypeTag::Int32,
            Self::Float32(_) => OscTypeTag::Float32,
            Self::String(_) => OscTypeTag::String,
            Self::Blob(_) => OscTypeTag::Blob,
            Self::Int64(_) => OscTypeTag::Int64,
            Self::TimeTag(_) => OscTypeTag::TimeTag,
            Self::Float64(_) => OscTypeTag::Float64,
            Self::Char(_) => OscTypeTag::Char,
            Self::RgbaColor(_) => OscTypeTag::RgbaColor,
            Self::Bool(true) => OscTypeTag::True,
            Self::Bool(false) => OscTypeTag::False,
            Self::Nil => OscTypeTag::Nil,
            Self::Impulse => OscTypeTag::Impulse,
            Self::Array(_) => OscTypeTag::ArrayStart,
        }
    }

    pub fn append_type_tags(&self, out: &mut String) {
        match self {
            Self::Array(items) => {
                out.push('[');
                for item in items {
                    item.append_type_tags(out);
                }
                out.push(']');
            }
            other => out.push(other.primary_tag().as_char()),
        }
    }

    pub fn as_numeric_f64(&self) -> Option<f64> {
        match self {
            Self::Int32(v) => Some(*v as f64),
            Self::Int64(v) => Some(*v as f64),
            Self::Float32(v) => {
                if v.is_finite() {
                    Some(*v as f64)
                } else {
                    None
                }
            }
            Self::Float64(v) => {
                if v.is_finite() {
                    Some(*v)
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscArgumentSpec {
    pub expected_tag: OscTypeTag,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
    pub max_len: Option<usize>,
    pub require_finite: bool,
}

impl OscArgumentSpec {
    pub fn of_tag(expected_tag: OscTypeTag) -> Self {
        Self {
            expected_tag,
            min_value: None,
            max_value: None,
            max_len: None,
            require_finite: true,
        }
    }

    pub fn float_range(min_value: f64, max_value: f64) -> Self {
        Self {
            expected_tag: OscTypeTag::Float32,
            min_value: Some(min_value),
            max_value: Some(max_value),
            max_len: None,
            require_finite: true,
        }
    }

    pub fn int_range(min_value: i32, max_value: i32) -> Self {
        Self {
            expected_tag: OscTypeTag::Int32,
            min_value: Some(min_value as f64),
            max_value: Some(max_value as f64),
            max_len: None,
            require_finite: true,
        }
    }

    pub fn string_bounded(max_len: usize) -> Self {
        Self {
            expected_tag: OscTypeTag::String,
            min_value: None,
            max_value: None,
            max_len: Some(max_len),
            require_finite: true,
        }
    }

    pub fn blob_bounded(max_len: usize) -> Self {
        Self {
            expected_tag: OscTypeTag::Blob,
            min_value: None,
            max_value: None,
            max_len: Some(max_len),
            require_finite: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscMessage {
    pub address: String,
    pub arguments: Vec<OscValue>,
}

impl OscMessage {
    pub fn new(
        address: impl Into<String>,
        arguments: Vec<OscValue>,
    ) -> Result<Self, OscRouterError> {
        let addr = address.into();
        validate_concrete_address(&addr)?;
        for (idx, arg) in arguments.iter().enumerate() {
            match arg {
                OscValue::Float32(v) if !v.is_finite() => {
                    return Err(OscRouterError::NonFiniteFloat { index: idx });
                }
                OscValue::Float64(v) if !v.is_finite() => {
                    return Err(OscRouterError::NonFiniteFloat { index: idx });
                }
                _ => {}
            }
        }
        Ok(Self {
            address: addr,
            arguments,
        })
    }

    pub fn type_tag_string(&self) -> String {
        let mut s = String::with_capacity(self.arguments.len() + 1);
        s.push(',');
        for arg in &self.arguments {
            arg.append_type_tags(&mut s);
        }
        s
    }

    pub fn validate_against(&self, specs: &[OscArgumentSpec]) -> Result<(), OscRouterError> {
        if self.arguments.len() != specs.len() {
            return Err(OscRouterError::ArgumentCountMismatch {
                expected: specs.len(),
                actual: self.arguments.len(),
            });
        }
        for (index, (arg, spec)) in self.arguments.iter().zip(specs.iter()).enumerate() {
            let actual_tag = arg.primary_tag();
            if actual_tag != spec.expected_tag {
                return Err(OscRouterError::TypeMismatch {
                    index,
                    expected: spec.expected_tag,
                    actual: actual_tag,
                });
            }
            match arg {
                OscValue::Float32(v) => {
                    if spec.require_finite && !v.is_finite() {
                        return Err(OscRouterError::NonFiniteFloat { index });
                    }
                    check_numeric_bounds(index, *v as f64, spec.min_value, spec.max_value)?;
                }
                OscValue::Float64(v) => {
                    if spec.require_finite && !v.is_finite() {
                        return Err(OscRouterError::NonFiniteFloat { index });
                    }
                    check_numeric_bounds(index, *v, spec.min_value, spec.max_value)?;
                }
                OscValue::Int32(v) => {
                    check_numeric_bounds(index, *v as f64, spec.min_value, spec.max_value)?;
                }
                OscValue::Int64(v) => {
                    check_numeric_bounds(index, *v as f64, spec.min_value, spec.max_value)?;
                }
                OscValue::String(s) => {
                    if let Some(limit) = spec.max_len
                        && s.len() > limit
                    {
                        return Err(OscRouterError::ArgumentOutOfRange {
                            index,
                            reason: format!("字符串长度 {} 超过上限 {}", s.len(), limit),
                        });
                    }
                }
                OscValue::Blob(b) => {
                    if let Some(limit) = spec.max_len
                        && b.len() > limit
                    {
                        return Err(OscRouterError::ArgumentOutOfRange {
                            index,
                            reason: format!("二进制块长度 {} 超过上限 {}", b.len(), limit),
                        });
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

fn check_numeric_bounds(
    index: usize,
    value: f64,
    min_value: Option<f64>,
    max_value: Option<f64>,
) -> Result<(), OscRouterError> {
    if let Some(min) = min_value
        && value < min
    {
        return Err(OscRouterError::ArgumentOutOfRange {
            index,
            reason: format!("数值 {value} 小于最小值 {min}"),
        });
    }
    if let Some(max) = max_value
        && value > max
    {
        return Err(OscRouterError::ArgumentOutOfRange {
            index,
            reason: format!("数值 {value} 大于最大值 {max}"),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscBundle {
    pub timetag: NtpTimeTag,
    pub elements: Vec<OscPacket>,
}

impl OscBundle {
    pub fn new(timetag: NtpTimeTag, elements: Vec<OscPacket>) -> Self {
        Self { timetag, elements }
    }

    pub fn flatten(&self) -> Result<Vec<(NtpTimeTag, OscMessage)>, OscRouterError> {
        let mut out = Vec::new();
        self.flatten_inner(self.timetag, 1, &mut out)?;
        Ok(out)
    }

    fn flatten_inner(
        &self,
        parent_tag: NtpTimeTag,
        depth: usize,
        out: &mut Vec<(NtpTimeTag, OscMessage)>,
    ) -> Result<(), OscRouterError> {
        if depth > MAX_BUNDLE_DEPTH {
            return Err(OscRouterError::BundleDepthExceeded {
                depth,
                max_depth: MAX_BUNDLE_DEPTH,
            });
        }
        if !parent_tag.is_immediate()
            && !self.timetag.is_immediate()
            && self.timetag.to_u64() < parent_tag.to_u64()
        {
            return Err(OscRouterError::InvalidBundleTimeTagOrder {
                parent: parent_tag,
                child: self.timetag,
            });
        }
        let effective_tag = if self.timetag.is_immediate() {
            parent_tag
        } else {
            self.timetag
        };
        for elem in &self.elements {
            match elem {
                OscPacket::Message(msg) => {
                    if out.len() >= MAX_BUNDLE_ELEMENTS {
                        return Err(OscRouterError::BundleElementLimitExceeded {
                            count: out.len() + 1,
                            max_count: MAX_BUNDLE_ELEMENTS,
                        });
                    }
                    out.push((effective_tag, msg.clone()));
                }
                OscPacket::Bundle(child) => {
                    child.flatten_inner(effective_tag, depth + 1, out)?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscPacket {
    Message(OscMessage),
    Bundle(OscBundle),
}

pub fn validate_concrete_address(address: &str) -> Result<(), OscRouterError> {
    if address.is_empty() || !address.starts_with('/') {
        return Err(OscRouterError::InvalidAddress(
            "地址必须以 '/' 开头且不能为空".to_string(),
        ));
    }
    if address.len() > MAX_ADDRESS_LEN {
        return Err(OscRouterError::InvalidAddress(format!(
            "地址长度超出上限 {MAX_ADDRESS_LEN}"
        )));
    }
    if address.ends_with('/') {
        return Err(OscRouterError::InvalidAddress(
            "地址不能以 '/' 结尾".to_string(),
        ));
    }
    let segments: Vec<&str> = address[1..].split('/').collect();
    if segments.len() > MAX_PATTERN_SEGMENTS {
        return Err(OscRouterError::InvalidAddress(format!(
            "地址层级数超出上限 {MAX_PATTERN_SEGMENTS}"
        )));
    }
    for seg in segments {
        if seg.is_empty() {
            return Err(OscRouterError::InvalidAddress("地址包含空分段".to_string()));
        }
        for ch in seg.chars() {
            if is_forbidden_address_char(ch) {
                return Err(OscRouterError::InvalidAddress(format!(
                    "地址包含非法字符: '{ch}'"
                )));
            }
        }
    }
    Ok(())
}

pub fn validate_address_pattern(pattern: &str) -> Result<(), OscRouterError> {
    if pattern.is_empty() || !pattern.starts_with('/') {
        return Err(OscRouterError::InvalidPattern(
            "模式必须以 '/' 开头且不能为空".to_string(),
        ));
    }
    if pattern.len() > MAX_ADDRESS_LEN {
        return Err(OscRouterError::InvalidPattern(format!(
            "模式长度超出上限 {MAX_ADDRESS_LEN}"
        )));
    }
    if pattern.ends_with('/') {
        return Err(OscRouterError::InvalidPattern(
            "模式不能以 '/' 结尾".to_string(),
        ));
    }
    let segments: Vec<&str> = pattern[1..].split('/').collect();
    if segments.len() > MAX_PATTERN_SEGMENTS {
        return Err(OscRouterError::InvalidPattern(format!(
            "模式层级数超出上限 {MAX_PATTERN_SEGMENTS}"
        )));
    }
    for seg in segments {
        if seg.is_empty() {
            return Err(OscRouterError::InvalidPattern("模式包含空分段".to_string()));
        }
        validate_pattern_segment(seg)?;
    }
    Ok(())
}

fn is_forbidden_address_char(ch: char) -> bool {
    matches!(
        ch,
        ' ' | '\t' | '\n' | '\r' | '#' | '*' | ',' | '?' | '[' | ']' | '{' | '}'
    ) || ch.is_ascii_control()
}

fn validate_pattern_segment(seg: &str) -> Result<(), OscRouterError> {
    let chars: Vec<char> = seg.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if matches!(ch, ' ' | '\t' | '\n' | '\r' | '#' | ',') || ch.is_ascii_control() {
            return Err(OscRouterError::InvalidPattern(format!(
                "模式分段包含非法字符: '{ch}'"
            )));
        }
        match ch {
            '[' => {
                let mut closed = false;
                i += 1;
                if i < chars.len() && chars[i] == '!' {
                    i += 1;
                }
                let start = i;
                while i < chars.len() {
                    if chars[i] == ']' {
                        closed = i > start;
                        i += 1;
                        break;
                    }
                    if chars[i] == '/' {
                        return Err(OscRouterError::InvalidPattern(
                            "字符类不能跨分段".to_string(),
                        ));
                    }
                    i += 1;
                }
                if !closed {
                    return Err(OscRouterError::InvalidPattern(
                        "字符类 '[' 未正确闭合或为空".to_string(),
                    ));
                }
            }
            ']' => {
                return Err(OscRouterError::InvalidPattern(
                    "存在未配对的 ']'".to_string(),
                ));
            }
            '{' => {
                let mut closed = false;
                let mut has_item = false;
                let mut current_len = 0usize;
                i += 1;
                while i < chars.len() {
                    let c = chars[i];
                    if c == '}' {
                        if current_len == 0 {
                            return Err(OscRouterError::InvalidPattern(
                                "花括号备选项不能为空".to_string(),
                            ));
                        }
                        closed = true;
                        i += 1;
                        break;
                    }
                    if c == ',' {
                        if current_len == 0 {
                            return Err(OscRouterError::InvalidPattern(
                                "花括号备选项不能为空".to_string(),
                            ));
                        }
                        current_len = 0;
                        has_item = true;
                    } else if c == '{' || c == '[' || c == ']' || c == '*' || c == '?' {
                        return Err(OscRouterError::InvalidPattern(format!(
                            "花括号内不支持嵌套通配符 '{c}'"
                        )));
                    } else if c.is_ascii_control() || c == ' ' || c == '#' {
                        return Err(OscRouterError::InvalidPattern(format!(
                            "花括号内包含非法字符 '{c}'"
                        )));
                    } else {
                        current_len += 1;
                        has_item = true;
                    }
                    i += 1;
                }
                if !closed || !has_item {
                    return Err(OscRouterError::InvalidPattern(
                        "花括号 '{...}' 未正确闭合".to_string(),
                    ));
                }
            }
            '}' => {
                return Err(OscRouterError::InvalidPattern(
                    "存在未配对的 '}'".to_string(),
                ));
            }
            _ => {
                i += 1;
            }
        }
    }
    Ok(())
}

pub fn match_osc_pattern(pattern: &str, address: &str) -> Result<bool, OscRouterError> {
    validate_address_pattern(pattern)?;
    validate_concrete_address(address)?;
    let p_segs: Vec<&str> = pattern[1..].split('/').collect();
    let a_segs: Vec<&str> = address[1..].split('/').collect();
    if p_segs.len() != a_segs.len() {
        return Ok(false);
    }
    let mut steps = 0usize;
    for (p_seg, a_seg) in p_segs.iter().zip(a_segs.iter()) {
        let p_chars: Vec<char> = p_seg.chars().collect();
        let a_chars: Vec<char> = a_seg.chars().collect();
        if !match_segment_chars(&p_chars, &a_chars, 0, 0, &mut steps)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn match_segment_chars(
    pat: &[char],
    txt: &[char],
    pi: usize,
    ti: usize,
    steps: &mut usize,
) -> Result<bool, OscRouterError> {
    *steps += 1;
    if *steps > MAX_MATCH_STEPS {
        return Err(OscRouterError::PatternComplexityExceeded {
            max_steps: MAX_MATCH_STEPS,
        });
    }
    if pi == pat.len() {
        return Ok(ti == txt.len());
    }
    match pat[pi] {
        '*' => {
            let mut next_pi = pi + 1;
            while next_pi < pat.len() && pat[next_pi] == '*' {
                next_pi += 1;
            }
            if next_pi == pat.len() {
                return Ok(true);
            }
            for k in ti..=txt.len() {
                if match_segment_chars(pat, txt, next_pi, k, steps)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        '?' => {
            if ti < txt.len() {
                match_segment_chars(pat, txt, pi + 1, ti + 1, steps)
            } else {
                Ok(false)
            }
        }
        '[' => {
            if ti >= txt.len() {
                return Ok(false);
            }
            let (matched, next_pi) = match_char_class(pat, pi, txt[ti])?;
            if matched {
                match_segment_chars(pat, txt, next_pi, ti + 1, steps)
            } else {
                Ok(false)
            }
        }
        '{' => {
            let (alts, next_pi) = parse_brace_alternatives(pat, pi)?;
            for alt in alts {
                if ti + alt.len() <= txt.len()
                    && txt[ti..ti + alt.len()] == alt[..]
                    && match_segment_chars(pat, txt, next_pi, ti + alt.len(), steps)?
                {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        literal => {
            if ti < txt.len() && txt[ti] == literal {
                match_segment_chars(pat, txt, pi + 1, ti + 1, steps)
            } else {
                Ok(false)
            }
        }
    }
}

fn match_char_class(pat: &[char], start: usize, ch: char) -> Result<(bool, usize), OscRouterError> {
    let mut i = start + 1;
    let mut negated = false;
    if i < pat.len() && pat[i] == '!' {
        negated = true;
        i += 1;
    }
    let mut matched = false;
    while i < pat.len() && pat[i] != ']' {
        if i + 2 < pat.len() && pat[i + 1] == '-' && pat[i + 2] != ']' {
            let lo = pat[i];
            let hi = pat[i + 2];
            if ch >= lo && ch <= hi {
                matched = true;
            }
            i += 3;
        } else {
            if pat[i] == ch {
                matched = true;
            }
            i += 1;
        }
    }
    if i >= pat.len() || pat[i] != ']' {
        return Err(OscRouterError::InvalidPattern(
            "字符类未正确闭合".to_string(),
        ));
    }
    let result = if negated { !matched } else { matched };
    Ok((result, i + 1))
}

fn parse_brace_alternatives(
    pat: &[char],
    start: usize,
) -> Result<(Vec<Vec<char>>, usize), OscRouterError> {
    let mut alts = Vec::new();
    let mut current = Vec::new();
    let mut i = start + 1;
    while i < pat.len() {
        let ch = pat[i];
        if ch == ',' {
            alts.push(std::mem::take(&mut current));
        } else if ch == '}' {
            alts.push(current);
            return Ok((alts, i + 1));
        } else {
            current.push(ch);
        }
        i += 1;
    }
    Err(OscRouterError::InvalidPattern(
        "花括号备选项未正确闭合".to_string(),
    ))
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledOscMessage {
    pub effective_timetag: NtpTimeTag,
    pub sequence: u64,
    pub message: OscMessage,
}

#[derive(Debug, Default)]
pub struct OscBundleScheduler {
    next_sequence: u64,
    queue: BTreeMap<(u64, u64), ScheduledOscMessage>,
}

impl OscBundleScheduler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue_packet(
        &mut self,
        packet: OscPacket,
        now: NtpTimeTag,
    ) -> Result<usize, OscRouterError> {
        match packet {
            OscPacket::Message(msg) => {
                let seq = self.alloc_seq();
                let key = (0u64, seq);
                self.queue.insert(
                    key,
                    ScheduledOscMessage {
                        effective_timetag: now,
                        sequence: seq,
                        message: msg,
                    },
                );
                Ok(1)
            }
            OscPacket::Bundle(bundle) => {
                let flattened = bundle.flatten()?;
                let count = flattened.len();
                for (tag, msg) in flattened {
                    let seq = self.alloc_seq();
                    let sort_tag = if tag.is_immediate() {
                        0u64
                    } else {
                        tag.to_u64()
                    };
                    let effective_timetag = if tag.is_immediate() { now } else { tag };
                    self.queue.insert(
                        (sort_tag, seq),
                        ScheduledOscMessage {
                            effective_timetag,
                            sequence: seq,
                            message: msg,
                        },
                    );
                }
                Ok(count)
            }
        }
    }

    pub fn drain_due(&mut self, now: NtpTimeTag, max_items: usize) -> Vec<ScheduledOscMessage> {
        if max_items == 0 {
            return Vec::new();
        }
        let now_key = now.to_u64();
        let due_keys: Vec<(u64, u64)> = self
            .queue
            .keys()
            .filter(|(tag, _)| *tag == 0 || *tag <= now_key)
            .take(max_items)
            .copied()
            .collect();
        let mut drained = Vec::with_capacity(due_keys.len());
        for key in due_keys {
            if let Some(item) = self.queue.remove(&key) {
                drained.push(item);
            }
        }
        drained
    }

    pub fn pending_count(&self) -> usize {
        self.queue.len()
    }

    pub fn next_due_timetag(&self) -> Option<NtpTimeTag> {
        self.queue
            .keys()
            .next()
            .map(|(tag, _)| NtpTimeTag::from_u64(*tag))
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }

    fn alloc_seq(&mut self) -> u64 {
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        seq
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackThrottlePolicy {
    pub min_interval_ms: u64,
    pub debounce_ms: u64,
    pub epsilon: f64,
    pub max_pending_targets: usize,
    pub burst_window_ms: u64,
    pub burst_limit: u32,
}

impl Default for FeedbackThrottlePolicy {
    fn default() -> Self {
        Self {
            min_interval_ms: 16,
            debounce_ms: 25,
            epsilon: 0.001,
            max_pending_targets: 1024,
            burst_window_ms: 100,
            burst_limit: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FeedbackDecision {
    Emit(OscMessage),
    SuppressedDeadband,
    SuppressedDebounce,
    SuppressedRateLimit,
    SuppressedBurst,
}

#[derive(Debug, Clone)]
struct TargetFeedbackState {
    last_emitted_ms: Option<u64>,
    last_emitted_value: Option<OscValue>,
    pending_message: Option<OscMessage>,
    pending_since_ms: Option<u64>,
    window_start_ms: u64,
    window_emits: u32,
}

#[derive(Debug, Clone)]
pub struct FeedbackThrottler {
    policy: FeedbackThrottlePolicy,
    states: BTreeMap<String, TargetFeedbackState>,
}

impl FeedbackThrottler {
    pub fn new(policy: FeedbackThrottlePolicy) -> Self {
        Self {
            policy,
            states: BTreeMap::new(),
        }
    }

    pub fn offer(
        &mut self,
        msg: OscMessage,
        now_ms: u64,
    ) -> Result<FeedbackDecision, OscRouterError> {
        if !self.states.contains_key(&msg.address)
            && self.states.len() >= self.policy.max_pending_targets
        {
            return Err(OscRouterError::FeedbackCapacityExceeded {
                max_targets: self.policy.max_pending_targets,
            });
        }
        let state = self
            .states
            .entry(msg.address.clone())
            .or_insert(TargetFeedbackState {
                last_emitted_ms: None,
                last_emitted_value: None,
                pending_message: None,
                pending_since_ms: None,
                window_start_ms: now_ms,
                window_emits: 0,
            });

        let candidate_value = msg.arguments.first().cloned();
        if let (Some(prev), Some(curr)) = (&state.last_emitted_value, &candidate_value)
            && is_within_deadband(prev, curr, self.policy.epsilon)
        {
            return Ok(FeedbackDecision::SuppressedDeadband);
        }

        if now_ms.saturating_sub(state.window_start_ms) >= self.policy.burst_window_ms {
            state.window_start_ms = now_ms;
            state.window_emits = 0;
        }

        if let Some(last_ms) = state.last_emitted_ms
            && now_ms.saturating_sub(last_ms) < self.policy.min_interval_ms
        {
            state.pending_message = Some(msg);
            if state.pending_since_ms.is_none() {
                state.pending_since_ms = Some(now_ms);
            }
            return Ok(FeedbackDecision::SuppressedRateLimit);
        }

        if self.policy.debounce_ms > 0 {
            let since = state.pending_since_ms.unwrap_or(now_ms);
            state.pending_since_ms = Some(since);
            if now_ms.saturating_sub(since) < self.policy.debounce_ms {
                state.pending_message = Some(msg);
                return Ok(FeedbackDecision::SuppressedDebounce);
            }
        }

        if state.window_emits >= self.policy.burst_limit {
            state.pending_message = Some(msg);
            return Ok(FeedbackDecision::SuppressedBurst);
        }

        state.last_emitted_ms = Some(now_ms);
        state.last_emitted_value = candidate_value;
        state.pending_message = None;
        state.pending_since_ms = None;
        state.window_emits = state.window_emits.saturating_add(1);
        Ok(FeedbackDecision::Emit(msg))
    }

    pub fn flush_ready(&mut self, now_ms: u64) -> Vec<OscMessage> {
        let mut emitted = Vec::new();
        for state in self.states.values_mut() {
            let Some(pending) = state.pending_message.clone() else {
                continue;
            };
            if now_ms.saturating_sub(state.window_start_ms) >= self.policy.burst_window_ms {
                state.window_start_ms = now_ms;
                state.window_emits = 0;
            }
            let interval_ok = state
                .last_emitted_ms
                .is_none_or(|last| now_ms.saturating_sub(last) >= self.policy.min_interval_ms);
            let debounce_ok = self.policy.debounce_ms == 0
                || state
                    .pending_since_ms
                    .is_some_and(|since| now_ms.saturating_sub(since) >= self.policy.debounce_ms);
            let burst_ok = state.window_emits < self.policy.burst_limit;
            if interval_ok && debounce_ok && burst_ok {
                state.last_emitted_ms = Some(now_ms);
                state.last_emitted_value = pending.arguments.first().cloned();
                state.pending_message = None;
                state.pending_since_ms = None;
                state.window_emits = state.window_emits.saturating_add(1);
                emitted.push(pending);
            }
        }
        emitted
    }

    pub fn tracked_targets(&self) -> usize {
        self.states.len()
    }
}

fn is_within_deadband(prev: &OscValue, curr: &OscValue, epsilon: f64) -> bool {
    if let (Some(a), Some(b)) = (prev.as_numeric_f64(), curr.as_numeric_f64()) {
        return (a - b).abs() <= epsilon;
    }
    prev == curr
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscRouteEntry {
    pub route_id: String,
    pub pattern: String,
    pub priority: i32,
    pub signature: Vec<OscArgumentSpec>,
    pub enabled: bool,
    pub hit_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteDispatchHit {
    pub route_id: String,
    pub pattern: String,
    pub address: String,
    pub priority: i32,
}

#[derive(Debug, Clone, Default)]
pub struct OscRouter {
    routes: BTreeMap<String, OscRouteEntry>,
    matched_addresses: BTreeSet<String>,
}

impl OscRouter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_route(
        &mut self,
        route_id: impl Into<String>,
        pattern: impl Into<String>,
        priority: i32,
        signature: Vec<OscArgumentSpec>,
    ) -> Result<(), OscRouterError> {
        let id = route_id.into();
        let pat = pattern.into();
        if id.trim().is_empty() {
            return Err(OscRouterError::InvalidPattern(
                "路由标识符不能为空".to_string(),
            ));
        }
        if self.routes.contains_key(&id) {
            return Err(OscRouterError::DuplicateRouteId(id));
        }
        validate_address_pattern(&pat)?;
        self.routes.insert(
            id.clone(),
            OscRouteEntry {
                route_id: id,
                pattern: pat,
                priority,
                signature,
                enabled: true,
                hit_count: 0,
            },
        );
        Ok(())
    }

    pub fn set_route_enabled(
        &mut self,
        route_id: &str,
        enabled: bool,
    ) -> Result<(), OscRouterError> {
        let entry = self
            .routes
            .get_mut(route_id)
            .ok_or_else(|| OscRouterError::RouteNotFound(route_id.to_string()))?;
        entry.enabled = enabled;
        Ok(())
    }

    pub fn dispatch_message(
        &mut self,
        msg: &OscMessage,
    ) -> Result<Vec<RouteDispatchHit>, OscRouterError> {
        validate_concrete_address(&msg.address)?;
        let mut candidate_ids: Vec<(i32, String)> = self
            .routes
            .values()
            .filter(|r| r.enabled)
            .map(|r| (r.priority, r.route_id.clone()))
            .collect();
        candidate_ids.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        let mut hits = Vec::new();
        for (_, id) in candidate_ids {
            let Some(entry) = self.routes.get_mut(&id) else {
                continue;
            };
            if match_osc_pattern(&entry.pattern, &msg.address)? {
                msg.validate_against(&entry.signature)?;
                entry.hit_count = entry.hit_count.saturating_add(1);
                hits.push(RouteDispatchHit {
                    route_id: entry.route_id.clone(),
                    pattern: entry.pattern.clone(),
                    address: msg.address.clone(),
                    priority: entry.priority,
                });
            }
        }
        if !hits.is_empty() {
            self.matched_addresses.insert(msg.address.clone());
        }
        Ok(hits)
    }

    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn matched_addresses(&self) -> &BTreeSet<String> {
        &self.matched_addresses
    }

    pub fn get_route(&self, route_id: &str) -> Option<&OscRouteEntry> {
        self.routes.get(route_id)
    }
}

pub fn encode_packet(packet: &OscPacket) -> Result<Vec<u8>, OscRouterError> {
    let mut buf = Vec::new();
    encode_packet_into(packet, 1, &mut buf)?;
    if buf.len() > MAX_PACKET_BYTES {
        return Err(OscRouterError::PacketEncodeError(format!(
            "编码后数据包大小 {} 超出上限 {}",
            buf.len(),
            MAX_PACKET_BYTES
        )));
    }
    Ok(buf)
}

fn encode_packet_into(
    packet: &OscPacket,
    depth: usize,
    out: &mut Vec<u8>,
) -> Result<(), OscRouterError> {
    match packet {
        OscPacket::Message(msg) => {
            validate_concrete_address(&msg.address)?;
            write_osc_string(&msg.address, out)?;
            let tags = msg.type_tag_string();
            write_osc_string(&tags, out)?;
            for arg in &msg.arguments {
                encode_value(arg, out)?;
            }
            Ok(())
        }
        OscPacket::Bundle(bundle) => {
            if depth > MAX_BUNDLE_DEPTH {
                return Err(OscRouterError::BundleDepthExceeded {
                    depth,
                    max_depth: MAX_BUNDLE_DEPTH,
                });
            }
            out.extend_from_slice(OSC_BUNDLE_HEADER);
            out.extend_from_slice(&bundle.timetag.to_u64().to_be_bytes());
            for elem in &bundle.elements {
                let mut elem_bytes = Vec::new();
                encode_packet_into(elem, depth + 1, &mut elem_bytes)?;
                let len_u32 = u32::try_from(elem_bytes.len()).map_err(|_| {
                    OscRouterError::PacketEncodeError("Bundle 子元素长度溢出".to_string())
                })?;
                out.extend_from_slice(&len_u32.to_be_bytes());
                out.extend_from_slice(&elem_bytes);
            }
            Ok(())
        }
    }
}

fn encode_value(val: &OscValue, out: &mut Vec<u8>) -> Result<(), OscRouterError> {
    match val {
        OscValue::Int32(v) => out.extend_from_slice(&v.to_be_bytes()),
        OscValue::Float32(v) => {
            if !v.is_finite() {
                return Err(OscRouterError::PacketEncodeError(
                    "无法编码非有限 f32 参数".to_string(),
                ));
            }
            out.extend_from_slice(&v.to_be_bytes());
        }
        OscValue::String(s) => write_osc_string(s, out)?,
        OscValue::Blob(bytes) => {
            if bytes.len() > MAX_BLOB_LEN {
                return Err(OscRouterError::PacketEncodeError(format!(
                    "二进制块长度 {} 超出上限 {}",
                    bytes.len(),
                    MAX_BLOB_LEN
                )));
            }
            let len_u32 = u32::try_from(bytes.len())
                .map_err(|_| OscRouterError::PacketEncodeError("二进制块长度溢出".to_string()))?;
            out.extend_from_slice(&len_u32.to_be_bytes());
            out.extend_from_slice(bytes);
            let pad = (4 - (bytes.len() % 4)) % 4;
            out.extend(std::iter::repeat_n(0u8, pad));
        }
        OscValue::Int64(v) => out.extend_from_slice(&v.to_be_bytes()),
        OscValue::TimeTag(t) => out.extend_from_slice(&t.to_u64().to_be_bytes()),
        OscValue::Float64(v) => {
            if !v.is_finite() {
                return Err(OscRouterError::PacketEncodeError(
                    "无法编码非有限 f64 参数".to_string(),
                ));
            }
            out.extend_from_slice(&v.to_be_bytes());
        }
        OscValue::Char(ch) => out.extend_from_slice(&(*ch as u32).to_be_bytes()),
        OscValue::RgbaColor(rgba) => out.extend_from_slice(rgba),
        OscValue::Bool(_) | OscValue::Nil | OscValue::Impulse => {}
        OscValue::Array(items) => {
            for item in items {
                encode_value(item, out)?;
            }
        }
    }
    Ok(())
}

fn write_osc_string(s: &str, out: &mut Vec<u8>) -> Result<(), OscRouterError> {
    if s.len() > MAX_STRING_LEN {
        return Err(OscRouterError::PacketEncodeError(format!(
            "字符串长度 {} 超出上限 {}",
            s.len(),
            MAX_STRING_LEN
        )));
    }
    if s.bytes().any(|b| b == 0) {
        return Err(OscRouterError::PacketEncodeError(
            "字符串不能包含空字节".to_string(),
        ));
    }
    let bytes = s.as_bytes();
    out.extend_from_slice(bytes);
    out.push(0);
    let pad = (4 - ((bytes.len() + 1) % 4)) % 4;
    out.extend(std::iter::repeat_n(0u8, pad));
    Ok(())
}

pub fn decode_packet(data: &[u8]) -> Result<OscPacket, OscRouterError> {
    if data.is_empty() {
        return Err(OscRouterError::PacketDecodeError("数据包为空".to_string()));
    }
    if data.len() > MAX_PACKET_BYTES {
        return Err(OscRouterError::PacketDecodeError(format!(
            "数据包大小 {} 超出上限 {}",
            data.len(),
            MAX_PACKET_BYTES
        )));
    }
    if data.len() % 4 != 0 {
        return Err(OscRouterError::PacketDecodeError(
            "OSC 数据包长度必须按 4 字节对齐".to_string(),
        ));
    }
    decode_packet_inner(data, 1)
}

fn decode_packet_inner(data: &[u8], depth: usize) -> Result<OscPacket, OscRouterError> {
    if data.starts_with(OSC_BUNDLE_HEADER) {
        if depth > MAX_BUNDLE_DEPTH {
            return Err(OscRouterError::BundleDepthExceeded {
                depth,
                max_depth: MAX_BUNDLE_DEPTH,
            });
        }
        if data.len() < 16 {
            return Err(OscRouterError::PacketDecodeError(
                "Bundle 头部长度不足 16 字节".to_string(),
            ));
        }
        let mut cursor = 8usize;
        let timetag = NtpTimeTag::from_u64(read_u64(data, &mut cursor)?);
        let mut elements = Vec::new();
        while cursor < data.len() {
            let elem_len = read_u32(data, &mut cursor)? as usize;
            if elem_len == 0 || elem_len % 4 != 0 {
                return Err(OscRouterError::PacketDecodeError(
                    "Bundle 元素长度必须为非零的 4 字节倍数".to_string(),
                ));
            }
            let end = cursor.checked_add(elem_len).ok_or_else(|| {
                OscRouterError::PacketDecodeError("Bundle 元素长度溢出".to_string())
            })?;
            let slice = data.get(cursor..end).ok_or_else(|| {
                OscRouterError::PacketDecodeError("Bundle 元素数据被截断".to_string())
            })?;
            let elem = decode_packet_inner(slice, depth + 1)?;
            elements.push(elem);
            cursor = end;
        }
        return Ok(OscPacket::Bundle(OscBundle::new(timetag, elements)));
    }

    let mut cursor = 0usize;
    let address = read_osc_string(data, &mut cursor)?;
    validate_concrete_address(&address)?;
    let tag_str = read_osc_string(data, &mut cursor)?;
    let tags = parse_type_tag_string(&tag_str)?;
    let mut tag_idx = 0usize;
    let arguments = decode_values(&tags, &mut tag_idx, data, &mut cursor, false)?;
    Ok(OscPacket::Message(OscMessage::new(address, arguments)?))
}

fn decode_values(
    tags: &[OscTypeTag],
    tag_idx: &mut usize,
    data: &[u8],
    cursor: &mut usize,
    in_array: bool,
) -> Result<Vec<OscValue>, OscRouterError> {
    let mut values = Vec::new();
    while *tag_idx < tags.len() {
        let tag = tags[*tag_idx];
        *tag_idx += 1;
        match tag {
            OscTypeTag::ArrayEnd => {
                if in_array {
                    return Ok(values);
                }
                return Err(OscRouterError::InvalidTypeTag(
                    "存在未配对的数组结束标签 ']'".to_string(),
                ));
            }
            OscTypeTag::ArrayStart => {
                let nested = decode_values(tags, tag_idx, data, cursor, true)?;
                values.push(OscValue::Array(nested));
            }
            OscTypeTag::Int32 => {
                values.push(OscValue::Int32(read_u32(data, cursor)? as i32));
            }
            OscTypeTag::Float32 => {
                let bits = read_u32(data, cursor)?;
                let v = f32::from_bits(bits);
                if !v.is_finite() {
                    return Err(OscRouterError::NonFiniteFloat {
                        index: values.len(),
                    });
                }
                values.push(OscValue::Float32(v));
            }
            OscTypeTag::String => {
                values.push(OscValue::String(read_osc_string(data, cursor)?));
            }
            OscTypeTag::Blob => {
                let len = read_u32(data, cursor)? as usize;
                if len > MAX_BLOB_LEN {
                    return Err(OscRouterError::PacketDecodeError(format!(
                        "二进制块长度 {len} 超出上限 {MAX_BLOB_LEN}"
                    )));
                }
                let end = cursor.checked_add(len).ok_or_else(|| {
                    OscRouterError::PacketDecodeError("二进制块长度溢出".to_string())
                })?;
                let bytes = data
                    .get(*cursor..end)
                    .ok_or_else(|| OscRouterError::PacketDecodeError("二进制块被截断".to_string()))?
                    .to_vec();
                let pad = (4 - (len % 4)) % 4;
                *cursor = end.checked_add(pad).ok_or_else(|| {
                    OscRouterError::PacketDecodeError("二进制块对齐偏移溢出".to_string())
                })?;
                if *cursor > data.len() {
                    return Err(OscRouterError::PacketDecodeError(
                        "二进制块对齐填充越界".to_string(),
                    ));
                }
                values.push(OscValue::Blob(bytes));
            }
            OscTypeTag::Int64 => {
                values.push(OscValue::Int64(read_u64(data, cursor)? as i64));
            }
            OscTypeTag::TimeTag => {
                values.push(OscValue::TimeTag(NtpTimeTag::from_u64(read_u64(
                    data, cursor,
                )?)));
            }
            OscTypeTag::Float64 => {
                let bits = read_u64(data, cursor)?;
                let v = f64::from_bits(bits);
                if !v.is_finite() {
                    return Err(OscRouterError::NonFiniteFloat {
                        index: values.len(),
                    });
                }
                values.push(OscValue::Float64(v));
            }
            OscTypeTag::Char => {
                let code = read_u32(data, cursor)?;
                let ch = char::from_u32(code).ok_or_else(|| {
                    OscRouterError::PacketDecodeError("字符参数不是合法 Unicode 标量值".to_string())
                })?;
                values.push(OscValue::Char(ch));
            }
            OscTypeTag::RgbaColor => {
                let slice = data.get(*cursor..*cursor + 4).ok_or_else(|| {
                    OscRouterError::PacketDecodeError("颜色参数被截断".to_string())
                })?;
                let rgba = [slice[0], slice[1], slice[2], slice[3]];
                *cursor += 4;
                values.push(OscValue::RgbaColor(rgba));
            }
            OscTypeTag::True => values.push(OscValue::Bool(true)),
            OscTypeTag::False => values.push(OscValue::Bool(false)),
            OscTypeTag::Nil => values.push(OscValue::Nil),
            OscTypeTag::Impulse => values.push(OscValue::Impulse),
        }
    }
    if in_array {
        return Err(OscRouterError::InvalidTypeTag(
            "数组类型标签未正确闭合".to_string(),
        ));
    }
    Ok(values)
}

fn read_u32(data: &[u8], cursor: &mut usize) -> Result<u32, OscRouterError> {
    let end = cursor
        .checked_add(4)
        .ok_or_else(|| OscRouterError::PacketDecodeError("偏移量溢出".to_string()))?;
    let slice = data
        .get(*cursor..end)
        .ok_or_else(|| OscRouterError::PacketDecodeError("读取 32 位整数越界".to_string()))?;
    *cursor = end;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64(data: &[u8], cursor: &mut usize) -> Result<u64, OscRouterError> {
    let end = cursor
        .checked_add(8)
        .ok_or_else(|| OscRouterError::PacketDecodeError("偏移量溢出".to_string()))?;
    let slice = data
        .get(*cursor..end)
        .ok_or_else(|| OscRouterError::PacketDecodeError("读取 64 位整数越界".to_string()))?;
    *cursor = end;
    Ok(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_osc_string(data: &[u8], cursor: &mut usize) -> Result<String, OscRouterError> {
    let start = *cursor;
    let rest = data
        .get(start..)
        .ok_or_else(|| OscRouterError::PacketDecodeError("读取字符串越界".to_string()))?;
    let nul_pos = rest
        .iter()
        .position(|b| *b == 0)
        .ok_or_else(|| OscRouterError::PacketDecodeError("字符串缺少空终止符".to_string()))?;
    if nul_pos > MAX_STRING_LEN {
        return Err(OscRouterError::PacketDecodeError(format!(
            "字符串长度 {nul_pos} 超出上限 {MAX_STRING_LEN}"
        )));
    }
    let s = std::str::from_utf8(&rest[..nul_pos])
        .map_err(|_| OscRouterError::PacketDecodeError("字符串不是合法 UTF-8".to_string()))?
        .to_string();
    let total = nul_pos + 1;
    let pad = (4 - (total % 4)) % 4;
    let next = start
        .checked_add(total)
        .and_then(|v| v.checked_add(pad))
        .ok_or_else(|| OscRouterError::PacketDecodeError("字符串对齐偏移溢出".to_string()))?;
    if next > data.len() {
        return Err(OscRouterError::PacketDecodeError(
            "字符串对齐填充越界".to_string(),
        ));
    }
    *cursor = next;
    Ok(s)
}

#[cfg(test)]
mod tests;
