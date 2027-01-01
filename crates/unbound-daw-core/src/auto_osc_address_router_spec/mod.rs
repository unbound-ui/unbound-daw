use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MAX_ADDRESS_LEN: usize = 512;
const MAX_SEGMENTS: usize = 32;
const MAX_EXPANDED_DEFAULT: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscRouterError {
    EmptyAddress,
    MissingLeadingSlash(String),
    TrailingSlash(String),
    EmptySegment(String),
    AddressTooLong {
        len: usize,
        max: usize,
    },
    TooManySegments {
        count: usize,
        max: usize,
    },
    InvalidAddressChar {
        input: String,
        ch: char,
    },
    InvalidPatternSyntax {
        pattern: String,
        detail: String,
    },
    WildcardNotAllowedInAddress(String),
    ExpansionLimitExceeded {
        limit: usize,
    },
    EmptyRouteId,
    DuplicateRouteId(String),
    InvalidRange {
        min: String,
        max: String,
    },
    NonFiniteFloat(String),
    OutOfRange {
        value: String,
        min: String,
        max: String,
    },
    IncompatibleType {
        expected: String,
        actual: String,
    },
    InvalidTextValue(String),
    InvalidChoiceIndex {
        index: usize,
        count: usize,
    },
    EmptyArguments,
}

impl fmt::Display for OscRouterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAddress => write!(f, "地址不能为空"),
            Self::MissingLeadingSlash(addr) => {
                write!(f, "地址必须以斜杠开头：{addr}")
            }
            Self::TrailingSlash(addr) => {
                write!(f, "非根地址不能以斜杠结尾：{addr}")
            }
            Self::EmptySegment(addr) => {
                write!(f, "地址包含空路径段：{addr}")
            }
            Self::AddressTooLong { len, max } => {
                write!(f, "地址长度超出上限：{len}（上限 {max}）")
            }
            Self::TooManySegments { count, max } => {
                write!(f, "地址路径段数量超出上限：{count}（上限 {max}）")
            }
            Self::InvalidAddressChar { input, ch } => {
                write!(f, "地址包含非法字符 '{ch}'：{input}")
            }
            Self::InvalidPatternSyntax { pattern, detail } => {
                write!(f, "模式语法无效（{detail}）：{pattern}")
            }
            Self::WildcardNotAllowedInAddress(addr) => {
                write!(f, "具体地址不允许包含通配符：{addr}")
            }
            Self::ExpansionLimitExceeded { limit } => {
                write!(f, "通配符展开结果超出上限：{limit}")
            }
            Self::EmptyRouteId => write!(f, "路由规则标识不能为空"),
            Self::DuplicateRouteId(id) => {
                write!(f, "路由规则标识重复：{id}")
            }
            Self::InvalidRange { min, max } => {
                write!(f, "数值范围无效：最小值 {min} 不能大于或等于最大值 {max}")
            }
            Self::NonFiniteFloat(ctx) => {
                write!(f, "浮点参数必须为有限数值：{ctx}")
            }
            Self::OutOfRange { value, min, max } => {
                write!(f, "参数值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::IncompatibleType { expected, actual } => {
                write!(f, "参数类型不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidTextValue(val) => {
                write!(f, "无法将文本参数解析为目标类型：{val}")
            }
            Self::InvalidChoiceIndex { index, count } => {
                write!(f, "选项索引 {index} 超出范围（共 {count} 项）")
            }
            Self::EmptyArguments => write!(f, "参数列表不能为空"),
        }
    }
}

impl Error for OscRouterError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OscAddress {
    raw: String,
    segments: Vec<String>,
}

impl OscAddress {
    pub fn parse(input: &str) -> Result<Self, OscRouterError> {
        let segments = validate_and_split_base(input, false)?;
        Ok(Self {
            raw: input.to_owned(),
            segments,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    pub fn is_root(&self) -> bool {
        self.segments.is_empty()
    }
}

impl fmt::Display for OscAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PatternToken {
    Literal(char),
    AnyOne,
    AnyMany,
    CharClass {
        negated: bool,
        items: Vec<ClassItem>,
    },
    Alternatives(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ClassItem {
    Single(char),
    Range(char, char),
}

impl ClassItem {
    fn matches(&self, ch: char) -> bool {
        match *self {
            Self::Single(c) => ch == c,
            Self::Range(start, end) => ch >= start && ch <= end,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscPattern {
    raw: String,
    segments: Vec<Vec<PatternToken>>,
    has_wildcard: bool,
    specificity: u32,
}

impl OscPattern {
    pub fn parse(input: &str) -> Result<Self, OscRouterError> {
        let raw_segments = validate_and_split_base(input, true)?;
        let mut parsed_segments = Vec::with_capacity(raw_segments.len());
        let mut has_wildcard = false;
        let mut specificity: u32 = 0;

        for seg in &raw_segments {
            let tokens = parse_segment_tokens(input, seg)?;
            for tok in &tokens {
                match tok {
                    PatternToken::Literal(_) => specificity = specificity.saturating_add(4),
                    PatternToken::CharClass { .. } => {
                        has_wildcard = true;
                        specificity = specificity.saturating_add(2);
                    }
                    PatternToken::Alternatives(_) => {
                        has_wildcard = true;
                        specificity = specificity.saturating_add(3);
                    }
                    PatternToken::AnyOne => {
                        has_wildcard = true;
                        specificity = specificity.saturating_add(1);
                    }
                    PatternToken::AnyMany => {
                        has_wildcard = true;
                    }
                }
            }
            parsed_segments.push(tokens);
        }

        Ok(Self {
            raw: input.to_owned(),
            segments: parsed_segments,
            has_wildcard,
            specificity,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    pub fn has_wildcard(&self) -> bool {
        self.has_wildcard
    }

    pub fn specificity(&self) -> u32 {
        self.specificity
    }

    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    pub fn matches(&self, address: &OscAddress) -> bool {
        if self.segments.len() != address.segments.len() {
            return false;
        }
        for (tokens, seg) in self.segments.iter().zip(address.segments.iter()) {
            let chars: Vec<char> = seg.chars().collect();
            if !match_tokens(tokens, &chars) {
                return false;
            }
        }
        true
    }

    pub fn matches_str(&self, address: &str) -> Result<bool, OscRouterError> {
        let parsed = OscAddress::parse(address)?;
        Ok(self.matches(&parsed))
    }

    pub fn expand_against(
        &self,
        candidates: &[OscAddress],
        max_matches: usize,
    ) -> Result<Vec<OscAddress>, OscRouterError> {
        let limit = if max_matches == 0 {
            MAX_EXPANDED_DEFAULT
        } else {
            max_matches
        };
        let mut matched = Vec::new();
        for addr in candidates {
            if self.matches(addr) {
                if matched.len() >= limit {
                    return Err(OscRouterError::ExpansionLimitExceeded { limit });
                }
                matched.push(addr.clone());
            }
        }
        matched.sort();
        matched.dedup();
        Ok(matched)
    }

    pub fn expand_brace_alternatives(
        &self,
        max_expanded: usize,
    ) -> Result<Vec<String>, OscRouterError> {
        let limit = if max_expanded == 0 {
            MAX_EXPANDED_DEFAULT
        } else {
            max_expanded
        };
        if self.segments.is_empty() {
            return Ok(vec!["/".to_owned()]);
        }

        let mut acc = vec![String::new()];
        for seg_tokens in &self.segments {
            let mut seg_variants = vec![String::new()];
            for tok in seg_tokens {
                match tok {
                    PatternToken::Literal(c) => {
                        for item in &mut seg_variants {
                            item.push(*c);
                        }
                    }
                    PatternToken::AnyOne => {
                        for item in &mut seg_variants {
                            item.push('?');
                        }
                    }
                    PatternToken::AnyMany => {
                        for item in &mut seg_variants {
                            item.push('*');
                        }
                    }
                    PatternToken::CharClass { negated, items } => {
                        let rendered = render_char_class(*negated, items);
                        for item in &mut seg_variants {
                            item.push_str(&rendered);
                        }
                    }
                    PatternToken::Alternatives(alts) => {
                        let next_count = seg_variants.len().saturating_mul(alts.len());
                        if next_count > limit {
                            return Err(OscRouterError::ExpansionLimitExceeded { limit });
                        }
                        let mut next = Vec::with_capacity(next_count);
                        for prefix in &seg_variants {
                            for alt in alts {
                                let mut combined = prefix.clone();
                                combined.push_str(alt);
                                next.push(combined);
                            }
                        }
                        seg_variants = next;
                    }
                }
            }

            let total = acc.len().saturating_mul(seg_variants.len());
            if total > limit {
                return Err(OscRouterError::ExpansionLimitExceeded { limit });
            }
            let mut next_acc = Vec::with_capacity(total);
            for base in &acc {
                for seg in &seg_variants {
                    let mut full = base.clone();
                    full.push('/');
                    full.push_str(seg);
                    next_acc.push(full);
                }
            }
            acc = next_acc;
        }

        acc.sort();
        acc.dedup();
        Ok(acc)
    }
}

impl fmt::Display for OscPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

fn render_char_class(negated: bool, items: &[ClassItem]) -> String {
    let mut out = String::from("[");
    if negated {
        out.push('!');
    }
    for item in items {
        match *item {
            ClassItem::Single(c) => out.push(c),
            ClassItem::Range(a, b) => {
                out.push(a);
                out.push('-');
                out.push(b);
            }
        }
    }
    out.push(']');
    out
}

fn is_forbidden_address_char(ch: char) -> bool {
    matches!(ch, ' ' | '#' | '*' | ',' | '?' | '[' | ']' | '{' | '}')
}

fn validate_and_split_base(
    input: &str,
    allow_pattern_chars: bool,
) -> Result<Vec<String>, OscRouterError> {
    if input.is_empty() {
        return Err(OscRouterError::EmptyAddress);
    }
    if input.len() > MAX_ADDRESS_LEN {
        return Err(OscRouterError::AddressTooLong {
            len: input.len(),
            max: MAX_ADDRESS_LEN,
        });
    }
    if !input.starts_with('/') {
        return Err(OscRouterError::MissingLeadingSlash(input.to_owned()));
    }
    if input == "/" {
        return Ok(Vec::new());
    }
    if input.ends_with('/') {
        return Err(OscRouterError::TrailingSlash(input.to_owned()));
    }

    let mut segments = Vec::new();
    for seg in input[1..].split('/') {
        if seg.is_empty() {
            return Err(OscRouterError::EmptySegment(input.to_owned()));
        }
        for ch in seg.chars() {
            if !ch.is_ascii() || ch.is_ascii_control() || ch == ' ' || ch == '#' {
                return Err(OscRouterError::InvalidAddressChar {
                    input: input.to_owned(),
                    ch,
                });
            }
            if !allow_pattern_chars && is_forbidden_address_char(ch) {
                return Err(OscRouterError::WildcardNotAllowedInAddress(
                    input.to_owned(),
                ));
            }
        }
        segments.push(seg.to_owned());
    }

    if segments.len() > MAX_SEGMENTS {
        return Err(OscRouterError::TooManySegments {
            count: segments.len(),
            max: MAX_SEGMENTS,
        });
    }

    Ok(segments)
}

fn parse_segment_tokens(pattern: &str, seg: &str) -> Result<Vec<PatternToken>, OscRouterError> {
    let chars: Vec<char> = seg.chars().collect();
    let mut idx = 0;
    let mut tokens = Vec::new();

    while idx < chars.len() {
        let ch = chars[idx];
        match ch {
            '?' => {
                tokens.push(PatternToken::AnyOne);
                idx += 1;
            }
            '*' => {
                if !matches!(tokens.last(), Some(PatternToken::AnyMany)) {
                    tokens.push(PatternToken::AnyMany);
                }
                idx += 1;
            }
            ',' => {
                return Err(OscRouterError::InvalidPatternSyntax {
                    pattern: pattern.to_owned(),
                    detail: "逗号仅允许出现在花括号候选列表内".to_owned(),
                });
            }
            '[' => {
                let (tok, next_idx) = parse_char_class(pattern, &chars, idx)?;
                tokens.push(tok);
                idx = next_idx;
            }
            ']' => {
                return Err(OscRouterError::InvalidPatternSyntax {
                    pattern: pattern.to_owned(),
                    detail: "存在未配对的右方括号".to_owned(),
                });
            }
            '{' => {
                let (tok, next_idx) = parse_alternatives(pattern, &chars, idx)?;
                tokens.push(tok);
                idx = next_idx;
            }
            '}' => {
                return Err(OscRouterError::InvalidPatternSyntax {
                    pattern: pattern.to_owned(),
                    detail: "存在未配对的右花括号".to_owned(),
                });
            }
            other => {
                tokens.push(PatternToken::Literal(other));
                idx += 1;
            }
        }
    }

    Ok(tokens)
}

fn parse_char_class(
    pattern: &str,
    chars: &[char],
    start: usize,
) -> Result<(PatternToken, usize), OscRouterError> {
    let mut idx = start + 1;
    let mut negated = false;
    if idx < chars.len() && chars[idx] == '!' {
        negated = true;
        idx += 1;
    }

    let mut items = Vec::new();
    while idx < chars.len() && chars[idx] != ']' {
        let ch = chars[idx];
        if idx + 2 < chars.len() && chars[idx + 1] == '-' && chars[idx + 2] != ']' {
            let end_ch = chars[idx + 2];
            if ch > end_ch {
                return Err(OscRouterError::InvalidPatternSyntax {
                    pattern: pattern.to_owned(),
                    detail: format!("字符区间顺序无效：{ch}-{end_ch}"),
                });
            }
            items.push(ClassItem::Range(ch, end_ch));
            idx += 3;
        } else {
            items.push(ClassItem::Single(ch));
            idx += 1;
        }
    }

    if idx >= chars.len() || chars[idx] != ']' {
        return Err(OscRouterError::InvalidPatternSyntax {
            pattern: pattern.to_owned(),
            detail: "方括号字符类未闭合".to_owned(),
        });
    }
    if items.is_empty() {
        return Err(OscRouterError::InvalidPatternSyntax {
            pattern: pattern.to_owned(),
            detail: "方括号字符类不能为空".to_owned(),
        });
    }

    Ok((PatternToken::CharClass { negated, items }, idx + 1))
}

fn parse_alternatives(
    pattern: &str,
    chars: &[char],
    start: usize,
) -> Result<(PatternToken, usize), OscRouterError> {
    let mut idx = start + 1;
    let mut alts = Vec::new();
    let mut current = String::new();
    let mut closed = false;

    while idx < chars.len() {
        let ch = chars[idx];
        match ch {
            '{' => {
                return Err(OscRouterError::InvalidPatternSyntax {
                    pattern: pattern.to_owned(),
                    detail: "不支持嵌套花括号".to_owned(),
                });
            }
            ',' => {
                if current.is_empty() {
                    return Err(OscRouterError::InvalidPatternSyntax {
                        pattern: pattern.to_owned(),
                        detail: "花括号候选分支不能为空".to_owned(),
                    });
                }
                alts.push(current);
                current = String::new();
                idx += 1;
            }
            '}' => {
                if current.is_empty() {
                    return Err(OscRouterError::InvalidPatternSyntax {
                        pattern: pattern.to_owned(),
                        detail: "花括号候选分支不能为空".to_owned(),
                    });
                }
                alts.push(current);
                closed = true;
                idx += 1;
                break;
            }
            other => {
                if is_forbidden_address_char(other) {
                    return Err(OscRouterError::InvalidPatternSyntax {
                        pattern: pattern.to_owned(),
                        detail: format!("花括号内包含非法字符 '{other}'"),
                    });
                }
                current.push(other);
                idx += 1;
            }
        }
    }

    if !closed {
        return Err(OscRouterError::InvalidPatternSyntax {
            pattern: pattern.to_owned(),
            detail: "花括号候选列表未闭合".to_owned(),
        });
    }

    Ok((PatternToken::Alternatives(alts), idx))
}

fn match_tokens(tokens: &[PatternToken], chars: &[char]) -> bool {
    let mut states = vec![0usize];
    for tok in tokens {
        let mut next_states = Vec::new();
        for &pos in &states {
            match tok {
                PatternToken::Literal(expected) => {
                    if pos < chars.len() && chars[pos] == *expected {
                        push_unique(&mut next_states, pos + 1);
                    }
                }
                PatternToken::AnyOne => {
                    if pos < chars.len() {
                        push_unique(&mut next_states, pos + 1);
                    }
                }
                PatternToken::AnyMany => {
                    for end in pos..=chars.len() {
                        push_unique(&mut next_states, end);
                    }
                }
                PatternToken::CharClass { negated, items } => {
                    if pos < chars.len() {
                        let hit = items.iter().any(|item| item.matches(chars[pos]));
                        if (*negated && !hit) || (!*negated && hit) {
                            push_unique(&mut next_states, pos + 1);
                        }
                    }
                }
                PatternToken::Alternatives(alts) => {
                    for alt in alts {
                        let alt_chars: Vec<char> = alt.chars().collect();
                        let end = pos + alt_chars.len();
                        if end <= chars.len() && chars[pos..end] == alt_chars[..] {
                            push_unique(&mut next_states, end);
                        }
                    }
                }
            }
        }
        if next_states.is_empty() {
            return false;
        }
        states = next_states;
    }
    states.contains(&chars.len())
}

fn push_unique(list: &mut Vec<usize>, value: usize) {
    if !list.contains(&value) {
        list.push(value);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscTypeTag {
    Int,
    Long,
    Float,
    Double,
    Bool,
    Text,
    Impulse,
    Nil,
    Midi,
    Blob,
}

impl OscTypeTag {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Int => "32位整数",
            Self::Long => "64位整数",
            Self::Float => "32位浮点",
            Self::Double => "64位浮点",
            Self::Bool => "布尔值",
            Self::Text => "文本",
            Self::Impulse => "脉冲触发",
            Self::Nil => "空值",
            Self::Midi => "MIDI四字节",
            Self::Blob => "二进制数据",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscArg {
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Bool(bool),
    Text(String),
    Impulse,
    Nil,
    Midi {
        port: u8,
        status: u8,
        data1: u8,
        data2: u8,
    },
    Blob(Vec<u8>),
}

impl OscArg {
    pub fn type_tag(&self) -> OscTypeTag {
        match self {
            Self::Int(_) => OscTypeTag::Int,
            Self::Long(_) => OscTypeTag::Long,
            Self::Float(_) => OscTypeTag::Float,
            Self::Double(_) => OscTypeTag::Double,
            Self::Bool(_) => OscTypeTag::Bool,
            Self::Text(_) => OscTypeTag::Text,
            Self::Impulse => OscTypeTag::Impulse,
            Self::Nil => OscTypeTag::Nil,
            Self::Midi { .. } => OscTypeTag::Midi,
            Self::Blob(_) => OscTypeTag::Blob,
        }
    }

    pub fn type_tag_char(&self) -> char {
        match self {
            Self::Int(_) => 'i',
            Self::Long(_) => 'h',
            Self::Float(_) => 'f',
            Self::Double(_) => 'd',
            Self::Bool(true) => 'T',
            Self::Bool(false) => 'F',
            Self::Text(_) => 's',
            Self::Impulse => 'I',
            Self::Nil => 'N',
            Self::Midi { .. } => 'm',
            Self::Blob(_) => 'b',
        }
    }
}

pub fn build_type_tag_string(args: &[OscArg]) -> String {
    let mut tags = String::with_capacity(args.len() + 1);
    tags.push(',');
    for arg in args {
        tags.push(arg.type_tag_char());
    }
    tags
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumericRange {
    pub min: f64,
    pub max: f64,
    pub clamp: bool,
}

impl NumericRange {
    pub fn validate(&self) -> Result<(), OscRouterError> {
        if !self.min.is_finite() || !self.max.is_finite() {
            return Err(OscRouterError::NonFiniteFloat("数值范围边界".to_owned()));
        }
        if self.min >= self.max {
            return Err(OscRouterError::InvalidRange {
                min: self.min.to_string(),
                max: self.max.to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParamSpec {
    NormalizedUnit {
        clamp: bool,
    },
    LinearRange(NumericRange),
    Decibel {
        min_db: f64,
        max_db: f64,
        clamp: bool,
    },
    IntegerRange {
        min: i64,
        max: i64,
        clamp: bool,
    },
    Toggle,
    Choice {
        count: usize,
    },
    Trigger,
    RawText,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NormalizedValue {
    Unit(f64),
    Linear(f64),
    Decibel(f64),
    Integer(i64),
    Bool(bool),
    Choice(usize),
    Trigger,
    Text(String),
}

fn extract_f64(arg: &OscArg) -> Result<f64, OscRouterError> {
    let value = match arg {
        OscArg::Int(v) => f64::from(*v),
        OscArg::Long(v) => *v as f64,
        OscArg::Float(v) => f64::from(*v),
        OscArg::Double(v) => *v,
        OscArg::Bool(v) => {
            if *v {
                1.0
            } else {
                0.0
            }
        }
        OscArg::Text(s) => s
            .trim()
            .parse::<f64>()
            .map_err(|_| OscRouterError::InvalidTextValue(s.clone()))?,
        other => {
            return Err(OscRouterError::IncompatibleType {
                expected: "数值类型".to_owned(),
                actual: other.type_tag().label_zh().to_owned(),
            });
        }
    };
    if !value.is_finite() {
        return Err(OscRouterError::NonFiniteFloat("参数数值".to_owned()));
    }
    Ok(value)
}

fn apply_range_f64(value: f64, min: f64, max: f64, clamp: bool) -> Result<f64, OscRouterError> {
    if value < min || value > max {
        if clamp {
            Ok(value.clamp(min, max))
        } else {
            Err(OscRouterError::OutOfRange {
                value: value.to_string(),
                min: min.to_string(),
                max: max.to_string(),
            })
        }
    } else {
        Ok(value)
    }
}

pub fn normalize_arg(arg: &OscArg, spec: &ParamSpec) -> Result<NormalizedValue, OscRouterError> {
    match *spec {
        ParamSpec::NormalizedUnit { clamp } => {
            let v = extract_f64(arg)?;
            let bounded = apply_range_f64(v, 0.0, 1.0, clamp)?;
            Ok(NormalizedValue::Unit(bounded))
        }
        ParamSpec::LinearRange(range) => {
            range.validate()?;
            let v = extract_f64(arg)?;
            let bounded = apply_range_f64(v, range.min, range.max, range.clamp)?;
            Ok(NormalizedValue::Linear(bounded))
        }
        ParamSpec::Decibel {
            min_db,
            max_db,
            clamp,
        } => {
            let range = NumericRange {
                min: min_db,
                max: max_db,
                clamp,
            };
            range.validate()?;
            let v = extract_f64(arg)?;
            let bounded = apply_range_f64(v, min_db, max_db, clamp)?;
            Ok(NormalizedValue::Decibel(bounded))
        }
        ParamSpec::IntegerRange { min, max, clamp } => {
            if min >= max {
                return Err(OscRouterError::InvalidRange {
                    min: min.to_string(),
                    max: max.to_string(),
                });
            }
            let raw = match arg {
                OscArg::Int(v) => i64::from(*v),
                OscArg::Long(v) => *v,
                OscArg::Float(v) => {
                    let f = f64::from(*v);
                    if !f.is_finite() {
                        return Err(OscRouterError::NonFiniteFloat("整数参数".to_owned()));
                    }
                    f.round() as i64
                }
                OscArg::Double(v) => {
                    if !v.is_finite() {
                        return Err(OscRouterError::NonFiniteFloat("整数参数".to_owned()));
                    }
                    v.round() as i64
                }
                OscArg::Bool(v) => i64::from(*v),
                OscArg::Text(s) => s
                    .trim()
                    .parse::<i64>()
                    .map_err(|_| OscRouterError::InvalidTextValue(s.clone()))?,
                other => {
                    return Err(OscRouterError::IncompatibleType {
                        expected: "整数兼容类型".to_owned(),
                        actual: other.type_tag().label_zh().to_owned(),
                    });
                }
            };
            if raw < min || raw > max {
                if clamp {
                    Ok(NormalizedValue::Integer(raw.clamp(min, max)))
                } else {
                    Err(OscRouterError::OutOfRange {
                        value: raw.to_string(),
                        min: min.to_string(),
                        max: max.to_string(),
                    })
                }
            } else {
                Ok(NormalizedValue::Integer(raw))
            }
        }
        ParamSpec::Toggle => {
            let state = match arg {
                OscArg::Bool(v) => *v,
                OscArg::Int(v) => *v != 0,
                OscArg::Long(v) => *v != 0,
                OscArg::Float(v) => {
                    let f = f64::from(*v);
                    if !f.is_finite() {
                        return Err(OscRouterError::NonFiniteFloat("开关参数".to_owned()));
                    }
                    f >= 0.5
                }
                OscArg::Double(v) => {
                    if !v.is_finite() {
                        return Err(OscRouterError::NonFiniteFloat("开关参数".to_owned()));
                    }
                    *v >= 0.5
                }
                OscArg::Impulse => true,
                OscArg::Text(s) => match s.trim().to_ascii_lowercase().as_str() {
                    "1" | "true" | "on" | "yes" => true,
                    "0" | "false" | "off" | "no" => false,
                    _ => return Err(OscRouterError::InvalidTextValue(s.clone())),
                },
                other => {
                    return Err(OscRouterError::IncompatibleType {
                        expected: "布尔兼容类型".to_owned(),
                        actual: other.type_tag().label_zh().to_owned(),
                    });
                }
            };
            Ok(NormalizedValue::Bool(state))
        }
        ParamSpec::Choice { count } => {
            if count == 0 {
                return Err(OscRouterError::InvalidRange {
                    min: "0".to_owned(),
                    max: "0".to_owned(),
                });
            }
            let raw = match arg {
                OscArg::Int(v) if *v >= 0 => *v as usize,
                OscArg::Long(v) if *v >= 0 => *v as usize,
                OscArg::Text(s) => s
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| OscRouterError::InvalidTextValue(s.clone()))?,
                OscArg::Int(v) => {
                    return Err(OscRouterError::OutOfRange {
                        value: v.to_string(),
                        min: "0".to_owned(),
                        max: (count - 1).to_string(),
                    });
                }
                OscArg::Long(v) => {
                    return Err(OscRouterError::OutOfRange {
                        value: v.to_string(),
                        min: "0".to_owned(),
                        max: (count - 1).to_string(),
                    });
                }
                other => {
                    return Err(OscRouterError::IncompatibleType {
                        expected: "非负整数索引".to_owned(),
                        actual: other.type_tag().label_zh().to_owned(),
                    });
                }
            };
            if raw >= count {
                Err(OscRouterError::InvalidChoiceIndex { index: raw, count })
            } else {
                Ok(NormalizedValue::Choice(raw))
            }
        }
        ParamSpec::Trigger => match arg {
            OscArg::Impulse => Ok(NormalizedValue::Trigger),
            OscArg::Bool(true) => Ok(NormalizedValue::Trigger),
            OscArg::Int(v) if *v > 0 => Ok(NormalizedValue::Trigger),
            OscArg::Long(v) if *v > 0 => Ok(NormalizedValue::Trigger),
            OscArg::Float(v) if v.is_finite() && *v > 0.0 => Ok(NormalizedValue::Trigger),
            OscArg::Double(v) if v.is_finite() && *v > 0.0 => Ok(NormalizedValue::Trigger),
            OscArg::Float(v) if !v.is_finite() => {
                Err(OscRouterError::NonFiniteFloat("触发参数".to_owned()))
            }
            OscArg::Double(v) if !v.is_finite() => {
                Err(OscRouterError::NonFiniteFloat("触发参数".to_owned()))
            }
            other => Err(OscRouterError::IncompatibleType {
                expected: "正向触发值或脉冲".to_owned(),
                actual: other.type_tag().label_zh().to_owned(),
            }),
        },
        ParamSpec::RawText => match arg {
            OscArg::Text(s) => Ok(NormalizedValue::Text(s.clone())),
            OscArg::Int(v) => Ok(NormalizedValue::Text(v.to_string())),
            OscArg::Long(v) => Ok(NormalizedValue::Text(v.to_string())),
            OscArg::Float(v) => {
                if !v.is_finite() {
                    return Err(OscRouterError::NonFiniteFloat("文本化浮点参数".to_owned()));
                }
                Ok(NormalizedValue::Text(v.to_string()))
            }
            OscArg::Double(v) => {
                if !v.is_finite() {
                    return Err(OscRouterError::NonFiniteFloat("文本化浮点参数".to_owned()));
                }
                Ok(NormalizedValue::Text(v.to_string()))
            }
            OscArg::Bool(v) => Ok(NormalizedValue::Text(v.to_string())),
            other => Err(OscRouterError::IncompatibleType {
                expected: "文本兼容类型".to_owned(),
                actual: other.type_tag().label_zh().to_owned(),
            }),
        },
    }
}

pub fn normalize_to_unit(arg: &OscArg, source_range: NumericRange) -> Result<f64, OscRouterError> {
    source_range.validate()?;
    let value = extract_f64(arg)?;
    let bounded = apply_range_f64(
        value,
        source_range.min,
        source_range.max,
        source_range.clamp,
    )?;
    Ok((bounded - source_range.min) / (source_range.max - source_range.min))
}

pub fn denormalize_from_unit(unit: f64, target_range: NumericRange) -> Result<f64, OscRouterError> {
    target_range.validate()?;
    if !unit.is_finite() {
        return Err(OscRouterError::NonFiniteFloat("归一化单位值".to_owned()));
    }
    let bounded = apply_range_f64(unit, 0.0, 1.0, target_range.clamp)?;
    Ok(target_range.min + bounded * (target_range.max - target_range.min))
}

pub fn db_to_linear(db: f64, min_db: f64) -> Result<f64, OscRouterError> {
    if !db.is_finite() || !min_db.is_finite() {
        return Err(OscRouterError::NonFiniteFloat("分贝值".to_owned()));
    }
    if db <= min_db {
        return Ok(0.0);
    }
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64, min_db: f64) -> Result<f64, OscRouterError> {
    if !linear.is_finite() || !min_db.is_finite() {
        return Err(OscRouterError::NonFiniteFloat("线性增益".to_owned()));
    }
    if linear <= 0.0 {
        return Ok(min_db);
    }
    let db = 20.0 * linear.log10();
    Ok(db.max(min_db))
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscRouteRule {
    id: String,
    pattern: OscPattern,
    priority: i32,
    param_spec: ParamSpec,
    allow_broadcast: bool,
}

impl OscRouteRule {
    pub fn new(
        id: &str,
        pattern: &str,
        priority: i32,
        param_spec: ParamSpec,
        allow_broadcast: bool,
    ) -> Result<Self, OscRouterError> {
        if id.trim().is_empty() {
            return Err(OscRouterError::EmptyRouteId);
        }
        let parsed = OscPattern::parse(pattern)?;
        Ok(Self {
            id: id.to_owned(),
            pattern: parsed,
            priority,
            param_spec,
            allow_broadcast,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn pattern(&self) -> &OscPattern {
        &self.pattern
    }

    pub fn priority(&self) -> i32 {
        self.priority
    }

    pub fn param_spec(&self) -> ParamSpec {
        self.param_spec
    }

    pub fn allow_broadcast(&self) -> bool {
        self.allow_broadcast
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscRouteMatch {
    pub rule_id: String,
    pub matched_address: String,
    pub specificity: u32,
    pub priority: i32,
    pub normalized_args: Vec<NormalizedValue>,
}

#[derive(Debug, Clone, Default)]
pub struct OscRouter {
    rules: BTreeMap<String, OscRouteRule>,
}

impl OscRouter {
    pub fn new() -> Self {
        Self {
            rules: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, rule: OscRouteRule) -> Result<(), OscRouterError> {
        if self.rules.contains_key(&rule.id) {
            return Err(OscRouterError::DuplicateRouteId(rule.id));
        }
        self.rules.insert(rule.id.clone(), rule);
        Ok(())
    }

    pub fn unregister(&mut self, rule_id: &str) -> Option<OscRouteRule> {
        self.rules.remove(rule_id)
    }

    pub fn len(&self) -> usize {
        self.rules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn registered_ids(&self) -> Vec<String> {
        self.rules.keys().cloned().collect()
    }

    pub fn route_message(
        &self,
        incoming: &str,
        args: &[OscArg],
    ) -> Result<Vec<OscRouteMatch>, OscRouterError> {
        if args.is_empty() {
            return Err(OscRouterError::EmptyArguments);
        }
        let incoming_pattern = OscPattern::parse(incoming)?;
        let mut matches = Vec::new();

        for rule in self.rules.values() {
            let hit = if incoming_pattern.has_wildcard() {
                if !rule.allow_broadcast || rule.pattern.has_wildcard() {
                    false
                } else {
                    match OscAddress::parse(rule.pattern.as_str()) {
                        Ok(target_addr) => incoming_pattern.matches(&target_addr),
                        Err(_) => false,
                    }
                }
            } else {
                match OscAddress::parse(incoming) {
                    Ok(addr) => rule.pattern.matches(&addr),
                    Err(_) => false,
                }
            };

            if hit {
                let mut normalized_args = Vec::with_capacity(args.len());
                for arg in args {
                    normalized_args.push(normalize_arg(arg, &rule.param_spec)?);
                }
                matches.push(OscRouteMatch {
                    rule_id: rule.id.clone(),
                    matched_address: rule.pattern.as_str().to_owned(),
                    specificity: rule.pattern.specificity(),
                    priority: rule.priority,
                    normalized_args,
                });
            }
        }

        matches.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| b.specificity.cmp(&a.specificity))
                .then_with(|| a.rule_id.cmp(&b.rule_id))
        });

        Ok(matches)
    }

    pub fn route_first(
        &self,
        incoming: &str,
        args: &[OscArg],
    ) -> Result<Option<OscRouteMatch>, OscRouterError> {
        let mut all = self.route_message(incoming, args)?;
        if all.is_empty() {
            Ok(None)
        } else {
            Ok(Some(all.remove(0)))
        }
    }
}

#[cfg(test)]
mod tests;
