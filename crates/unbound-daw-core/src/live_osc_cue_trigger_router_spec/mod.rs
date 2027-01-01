use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_PATTERN_DEPTH: usize = 64;
const NTP_FRAC_SCALE: u128 = 1u128 << 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscRouterError {
    EmptyAddress,
    MissingLeadingSlash(String),
    TrailingSlash(String),
    EmptyAddressSegment(String),
    InvalidAddressCharacter {
        address: String,
        ch: char,
    },
    InvalidPatternSyntax {
        pattern: String,
        detail: String,
    },
    InvalidTypeTag(String),
    ArgumentCountMismatch {
        required: usize,
        actual: usize,
    },
    ArgumentTypeMismatch {
        index: usize,
        required: OscTypeTag,
        actual: OscTypeTag,
    },
    ArgumentOutOfBounds {
        index: usize,
        len: usize,
    },
    InvalidFloatValue {
        index: usize,
    },
    InvalidTimetagWindow(String),
    DuplicateRouteId(String),
    RouteNotFound(String),
    EmptyCueId,
    EmptyRouteId,
    QueueCapacityExceeded {
        limit: usize,
    },
    InvalidQueueCapacity,
    InvalidFeedbackAddress(String),
    DuplicateFeedbackRule(String),
    InvalidProgressRatio,
}

impl fmt::Display for OscRouterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAddress => write!(f, "地址不能为空"),
            Self::MissingLeadingSlash(addr) => write!(f, "地址必须以斜杠开头：{}", addr),
            Self::TrailingSlash(addr) => write!(f, "地址不能以斜杠结尾：{}", addr),
            Self::EmptyAddressSegment(addr) => write!(f, "地址包含空路径段：{}", addr),
            Self::InvalidAddressCharacter { address, ch } => {
                write!(f, "地址包含非法字符 '{}'：{}", ch, address)
            }
            Self::InvalidPatternSyntax { pattern, detail } => {
                write!(f, "通配模式语法无效（{}）：{}", detail, pattern)
            }
            Self::InvalidTypeTag(tags) => write!(f, "类型标签格式无效：{}", tags),
            Self::ArgumentCountMismatch { required, actual } => {
                write!(
                    f,
                    "参数数量不匹配：需要 {} 个，实际 {} 个",
                    required, actual
                )
            }
            Self::ArgumentTypeMismatch {
                index,
                required,
                actual,
            } => write!(
                f,
                "第 {} 个参数类型不匹配：需要 {}，实际 {}",
                index,
                required.label_zh(),
                actual.label_zh()
            ),
            Self::ArgumentOutOfBounds { index, len } => {
                write!(f, "参数索引越界：索引 {}，参数总数 {}", index, len)
            }
            Self::InvalidFloatValue { index } => {
                write!(f, "第 {} 个浮点参数必须为有限数值", index)
            }
            Self::InvalidTimetagWindow(detail) => write!(f, "时间标签窗口配置无效：{}", detail),
            Self::DuplicateRouteId(id) => write!(f, "路由标识已存在：{}", id),
            Self::RouteNotFound(id) => write!(f, "未找到指定路由：{}", id),
            Self::EmptyCueId => write!(f, "提示项标识不能为空"),
            Self::EmptyRouteId => write!(f, "路由标识不能为空"),
            Self::QueueCapacityExceeded { limit } => {
                write!(f, "定时调度队列已达容量上限：{}", limit)
            }
            Self::InvalidQueueCapacity => write!(f, "调度队列容量上限必须大于零"),
            Self::InvalidFeedbackAddress(addr) => write!(f, "反馈地址无效：{}", addr),
            Self::DuplicateFeedbackRule(cue_id) => {
                write!(f, "提示项反馈映射已存在：{}", cue_id)
            }
            Self::InvalidProgressRatio => write!(f, "进度比例必须为 0.0 至 1.0 的有限数值"),
        }
    }
}

impl Error for OscRouterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscTypeTag {
    Int32,
    Float32,
    String,
    Bool,
    Blob,
}

impl OscTypeTag {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Int32 => "32位整数",
            Self::Float32 => "32位浮点数",
            Self::String => "字符串",
            Self::Bool => "布尔值",
            Self::Blob => "二进制块",
        }
    }

    pub fn from_tag_char(ch: char) -> Result<Self, OscRouterError> {
        match ch {
            'i' => Ok(Self::Int32),
            'f' => Ok(Self::Float32),
            's' => Ok(Self::String),
            'T' | 'F' => Ok(Self::Bool),
            'b' => Ok(Self::Blob),
            _ => Err(OscRouterError::InvalidTypeTag(ch.to_string())),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscArg {
    Int32(i32),
    Float32(f32),
    String(String),
    Bool(bool),
    Blob(Vec<u8>),
}

impl OscArg {
    pub fn type_tag(&self) -> OscTypeTag {
        match self {
            Self::Int32(_) => OscTypeTag::Int32,
            Self::Float32(_) => OscTypeTag::Float32,
            Self::String(_) => OscTypeTag::String,
            Self::Bool(_) => OscTypeTag::Bool,
            Self::Blob(_) => OscTypeTag::Blob,
        }
    }

    pub fn tag_char(&self) -> char {
        match self {
            Self::Int32(_) => 'i',
            Self::Float32(_) => 'f',
            Self::String(_) => 's',
            Self::Bool(true) => 'T',
            Self::Bool(false) => 'F',
            Self::Blob(_) => 'b',
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscMessage {
    pub address: String,
    pub type_tags: String,
    pub args: Vec<OscArg>,
}

impl OscMessage {
    pub fn new(address: impl Into<String>, args: Vec<OscArg>) -> Result<Self, OscRouterError> {
        let addr = address.into();
        validate_osc_address(&addr)?;
        for (idx, arg) in args.iter().enumerate() {
            if let OscArg::Float32(v) = arg
                && !v.is_finite()
            {
                return Err(OscRouterError::InvalidFloatValue { index: idx });
            }
        }
        let mut type_tags = String::with_capacity(args.len() + 1);
        type_tags.push(',');
        for arg in &args {
            type_tags.push(arg.tag_char());
        }
        Ok(Self {
            address: addr,
            type_tags,
            args,
        })
    }

    pub fn from_tagged(
        address: impl Into<String>,
        type_tags: impl Into<String>,
        args: Vec<OscArg>,
    ) -> Result<Self, OscRouterError> {
        let addr = address.into();
        let tags = type_tags.into();
        validate_osc_address(&addr)?;
        let Some(tag_body) = tags.strip_prefix(',') else {
            return Err(OscRouterError::InvalidTypeTag(tags));
        };
        let tag_chars: Vec<char> = tag_body.chars().collect();
        if tag_chars.len() != args.len() {
            return Err(OscRouterError::ArgumentCountMismatch {
                required: tag_chars.len(),
                actual: args.len(),
            });
        }
        for (index, (&ch, arg)) in tag_chars.iter().zip(args.iter()).enumerate() {
            let required = OscTypeTag::from_tag_char(ch)?;
            let actual = arg.type_tag();
            if required != actual {
                return Err(OscRouterError::ArgumentTypeMismatch {
                    index,
                    required,
                    actual,
                });
            }
            match (ch, arg) {
                ('T', OscArg::Bool(false)) | ('F', OscArg::Bool(true)) => {
                    return Err(OscRouterError::InvalidTypeTag(tags));
                }
                (_, OscArg::Float32(v)) if !v.is_finite() => {
                    return Err(OscRouterError::InvalidFloatValue { index });
                }
                _ => {}
            }
        }
        Ok(Self {
            address: addr,
            type_tags: tags,
            args,
        })
    }

    pub fn extract_i32(&self, index: usize) -> Result<i32, OscRouterError> {
        match self.args.get(index) {
            Some(OscArg::Int32(v)) => Ok(*v),
            Some(other) => Err(OscRouterError::ArgumentTypeMismatch {
                index,
                required: OscTypeTag::Int32,
                actual: other.type_tag(),
            }),
            None => Err(OscRouterError::ArgumentOutOfBounds {
                index,
                len: self.args.len(),
            }),
        }
    }

    pub fn extract_f32(&self, index: usize) -> Result<f32, OscRouterError> {
        match self.args.get(index) {
            Some(OscArg::Float32(v)) => {
                if v.is_finite() {
                    Ok(*v)
                } else {
                    Err(OscRouterError::InvalidFloatValue { index })
                }
            }
            Some(other) => Err(OscRouterError::ArgumentTypeMismatch {
                index,
                required: OscTypeTag::Float32,
                actual: other.type_tag(),
            }),
            None => Err(OscRouterError::ArgumentOutOfBounds {
                index,
                len: self.args.len(),
            }),
        }
    }

    pub fn extract_str(&self, index: usize) -> Result<&str, OscRouterError> {
        match self.args.get(index) {
            Some(OscArg::String(v)) => Ok(v.as_str()),
            Some(other) => Err(OscRouterError::ArgumentTypeMismatch {
                index,
                required: OscTypeTag::String,
                actual: other.type_tag(),
            }),
            None => Err(OscRouterError::ArgumentOutOfBounds {
                index,
                len: self.args.len(),
            }),
        }
    }

    pub fn extract_bool(&self, index: usize) -> Result<bool, OscRouterError> {
        match self.args.get(index) {
            Some(OscArg::Bool(v)) => Ok(*v),
            Some(other) => Err(OscRouterError::ArgumentTypeMismatch {
                index,
                required: OscTypeTag::Bool,
                actual: other.type_tag(),
            }),
            None => Err(OscRouterError::ArgumentOutOfBounds {
                index,
                len: self.args.len(),
            }),
        }
    }

    pub fn extract_blob(&self, index: usize) -> Result<&[u8], OscRouterError> {
        match self.args.get(index) {
            Some(OscArg::Blob(v)) => Ok(v.as_slice()),
            Some(other) => Err(OscRouterError::ArgumentTypeMismatch {
                index,
                required: OscTypeTag::Blob,
                actual: other.type_tag(),
            }),
            None => Err(OscRouterError::ArgumentOutOfBounds {
                index,
                len: self.args.len(),
            }),
        }
    }
}

fn is_forbidden_address_char(ch: char) -> bool {
    ch.is_control()
        || ch == ' '
        || ch == '#'
        || ch == '*'
        || ch == ','
        || ch == '?'
        || ch == '['
        || ch == ']'
        || ch == '{'
        || ch == '}'
}

pub fn validate_osc_address(address: &str) -> Result<Vec<&str>, OscRouterError> {
    if address.is_empty() {
        return Err(OscRouterError::EmptyAddress);
    }
    let Some(rest) = address.strip_prefix('/') else {
        return Err(OscRouterError::MissingLeadingSlash(address.to_string()));
    };
    if rest.is_empty() || address.ends_with('/') {
        return Err(OscRouterError::TrailingSlash(address.to_string()));
    }
    let mut segments = Vec::new();
    for segment in rest.split('/') {
        if segment.is_empty() {
            return Err(OscRouterError::EmptyAddressSegment(address.to_string()));
        }
        for ch in segment.chars() {
            if is_forbidden_address_char(ch) {
                return Err(OscRouterError::InvalidAddressCharacter {
                    address: address.to_string(),
                    ch,
                });
            }
        }
        segments.push(segment);
    }
    Ok(segments)
}

pub fn validate_osc_pattern(pattern: &str) -> Result<Vec<&str>, OscRouterError> {
    if pattern.is_empty() {
        return Err(OscRouterError::EmptyAddress);
    }
    let Some(rest) = pattern.strip_prefix('/') else {
        return Err(OscRouterError::MissingLeadingSlash(pattern.to_string()));
    };
    if rest.is_empty() || pattern.ends_with('/') {
        return Err(OscRouterError::TrailingSlash(pattern.to_string()));
    }
    let mut segments = Vec::new();
    for segment in rest.split('/') {
        if segment.is_empty() {
            return Err(OscRouterError::EmptyAddressSegment(pattern.to_string()));
        }
        validate_pattern_segment(pattern, segment)?;
        segments.push(segment);
    }
    Ok(segments)
}

fn validate_pattern_segment(full_pattern: &str, segment: &str) -> Result<(), OscRouterError> {
    let chars: Vec<char> = segment.chars().collect();
    let mut idx = 0usize;
    while idx < chars.len() {
        let ch = chars[idx];
        if ch.is_control() || ch == ' ' || ch == '#' {
            return Err(OscRouterError::InvalidAddressCharacter {
                address: full_pattern.to_string(),
                ch,
            });
        }
        match ch {
            '[' => {
                idx += 1;
                if idx < chars.len() && chars[idx] == '!' {
                    idx += 1;
                }
                let start = idx;
                let mut closed = false;
                while idx < chars.len() {
                    if chars[idx] == ']' {
                        closed = true;
                        break;
                    }
                    if chars[idx] == '[' || chars[idx] == '{' || chars[idx] == '}' {
                        return Err(OscRouterError::InvalidPatternSyntax {
                            pattern: full_pattern.to_string(),
                            detail: "字符类内不允许嵌套括号".to_string(),
                        });
                    }
                    idx += 1;
                }
                if !closed || idx == start {
                    return Err(OscRouterError::InvalidPatternSyntax {
                        pattern: full_pattern.to_string(),
                        detail: "字符类方括号未闭合或为空".to_string(),
                    });
                }
                let class_slice = &chars[start..idx];
                let mut c_idx = 0usize;
                while c_idx < class_slice.len() {
                    if c_idx + 2 < class_slice.len() && class_slice[c_idx + 1] == '-' {
                        if class_slice[c_idx] > class_slice[c_idx + 2] {
                            return Err(OscRouterError::InvalidPatternSyntax {
                                pattern: full_pattern.to_string(),
                                detail: "字符范围起始值大于结束值".to_string(),
                            });
                        }
                        c_idx += 3;
                    } else {
                        c_idx += 1;
                    }
                }
                idx += 1;
            }
            ']' => {
                return Err(OscRouterError::InvalidPatternSyntax {
                    pattern: full_pattern.to_string(),
                    detail: "存在未配对的右方括号".to_string(),
                });
            }
            '{' => {
                idx += 1;
                let start = idx;
                let mut closed = false;
                while idx < chars.len() {
                    if chars[idx] == '}' {
                        closed = true;
                        break;
                    }
                    if chars[idx] == '{' || chars[idx] == '[' || chars[idx] == ']' {
                        return Err(OscRouterError::InvalidPatternSyntax {
                            pattern: full_pattern.to_string(),
                            detail: "花括号枚举内不允许嵌套括号".to_string(),
                        });
                    }
                    idx += 1;
                }
                if !closed || idx == start {
                    return Err(OscRouterError::InvalidPatternSyntax {
                        pattern: full_pattern.to_string(),
                        detail: "花括号枚举未闭合或为空".to_string(),
                    });
                }
                let inner: String = chars[start..idx].iter().collect();
                for alt in inner.split(',') {
                    if alt.is_empty() {
                        return Err(OscRouterError::InvalidPatternSyntax {
                            pattern: full_pattern.to_string(),
                            detail: "花括号枚举包含空候选项".to_string(),
                        });
                    }
                }
                idx += 1;
            }
            '}' => {
                return Err(OscRouterError::InvalidPatternSyntax {
                    pattern: full_pattern.to_string(),
                    detail: "存在未配对的右花括号".to_string(),
                });
            }
            ',' => {
                return Err(OscRouterError::InvalidPatternSyntax {
                    pattern: full_pattern.to_string(),
                    detail: "逗号只能出现在花括号枚举内部".to_string(),
                });
            }
            _ => {
                idx += 1;
            }
        }
    }
    Ok(())
}

pub fn match_osc_pattern(pattern: &str, address: &str) -> Result<bool, OscRouterError> {
    let pat_segments = validate_osc_pattern(pattern)?;
    let addr_segments = validate_osc_address(address)?;
    if pat_segments.len() != addr_segments.len() {
        return Ok(false);
    }
    for (pat_seg, addr_seg) in pat_segments.iter().zip(addr_segments.iter()) {
        let pat_chars: Vec<char> = pat_seg.chars().collect();
        let addr_chars: Vec<char> = addr_seg.chars().collect();
        let mut memo = BTreeMap::new();
        if !match_segment_chars(&pat_chars, 0, &addr_chars, 0, 0, &mut memo) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn match_segment_chars(
    pat: &[char],
    pi: usize,
    addr: &[char],
    ai: usize,
    depth: usize,
    memo: &mut BTreeMap<(usize, usize), bool>,
) -> bool {
    if depth > MAX_PATTERN_DEPTH {
        return false;
    }
    if let Some(&cached) = memo.get(&(pi, ai)) {
        return cached;
    }
    let matched = if pi == pat.len() {
        ai == addr.len()
    } else {
        match pat[pi] {
            '*' => {
                let skip_star = match_segment_chars(pat, pi + 1, addr, ai, depth + 1, memo);
                let consume_char =
                    ai < addr.len() && match_segment_chars(pat, pi, addr, ai + 1, depth + 1, memo);
                skip_star || consume_char
            }
            '?' => {
                ai < addr.len() && match_segment_chars(pat, pi + 1, addr, ai + 1, depth + 1, memo)
            }
            '[' => {
                if ai >= addr.len() {
                    false
                } else if let Some(close_rel) = pat[pi + 1..].iter().position(|&c| c == ']') {
                    let close_idx = pi + 1 + close_rel;
                    let class_body = &pat[pi + 1..close_idx];
                    let (negated, items) = if class_body.first() == Some(&'!') {
                        (true, &class_body[1..])
                    } else {
                        (false, class_body)
                    };
                    let mut in_class = false;
                    let mut idx = 0usize;
                    let target = addr[ai];
                    while idx < items.len() {
                        if idx + 2 < items.len() && items[idx + 1] == '-' {
                            if target >= items[idx] && target <= items[idx + 2] {
                                in_class = true;
                                break;
                            }
                            idx += 3;
                        } else {
                            if target == items[idx] {
                                in_class = true;
                                break;
                            }
                            idx += 1;
                        }
                    }
                    let char_ok = if negated { !in_class } else { in_class };
                    char_ok
                        && match_segment_chars(pat, close_idx + 1, addr, ai + 1, depth + 1, memo)
                } else {
                    false
                }
            }
            '{' => {
                if let Some(close_rel) = pat[pi + 1..].iter().position(|&c| c == '}') {
                    let close_idx = pi + 1 + close_rel;
                    let inner = &pat[pi + 1..close_idx];
                    let mut any_alt = false;
                    for alt in inner.split(|&c| c == ',') {
                        if ai + alt.len() <= addr.len()
                            && &addr[ai..ai + alt.len()] == alt
                            && match_segment_chars(
                                pat,
                                close_idx + 1,
                                addr,
                                ai + alt.len(),
                                depth + 1,
                                memo,
                            )
                        {
                            any_alt = true;
                            break;
                        }
                    }
                    any_alt
                } else {
                    false
                }
            }
            lit => {
                ai < addr.len()
                    && addr[ai] == lit
                    && match_segment_chars(pat, pi + 1, addr, ai + 1, depth + 1, memo)
            }
        }
    };
    memo.insert((pi, ai), matched);
    matched
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NtpTimetag {
    pub seconds: u32,
    pub fraction: u32,
}

impl NtpTimetag {
    pub fn immediate() -> Self {
        Self {
            seconds: 0,
            fraction: 1,
        }
    }

    pub fn new(seconds: u32, fraction: u32) -> Self {
        Self { seconds, fraction }
    }

    pub fn is_immediate(self) -> bool {
        self.seconds == 0 && self.fraction <= 1
    }

    pub fn from_u64(raw: u64) -> Self {
        Self {
            seconds: (raw >> 32) as u32,
            fraction: (raw & 0xFFFF_FFFF) as u32,
        }
    }

    pub fn to_u64(self) -> u64 {
        ((self.seconds as u64) << 32) | (self.fraction as u64)
    }

    pub fn from_millis(ms: u64) -> Result<Self, OscRouterError> {
        let secs = ms / 1000;
        let Ok(seconds) = u32::try_from(secs) else {
            return Err(OscRouterError::InvalidTimetagWindow(
                "毫秒时间戳超出 32 位秒数范围".to_string(),
            ));
        };
        let rem_ms = (ms % 1000) as u128;
        let frac = ((rem_ms * NTP_FRAC_SCALE) + 500) / 1000;
        let fraction = if frac >= NTP_FRAC_SCALE {
            u32::MAX
        } else {
            frac as u32
        };
        Ok(Self { seconds, fraction })
    }

    pub fn to_millis(self) -> u64 {
        let sec_ms = (self.seconds as u64).saturating_mul(1000);
        let frac_ms = (((self.fraction as u128) * 1000) + (NTP_FRAC_SCALE / 2)) / NTP_FRAC_SCALE;
        sec_ms.saturating_add(frac_ms as u64)
    }

    pub fn checked_add_millis(self, delta_ms: u64) -> Option<Self> {
        let base_ms = self.to_millis();
        let sum_ms = base_ms.checked_add(delta_ms)?;
        Self::from_millis(sum_ms).ok()
    }

    pub fn elapsed_millis_since(self, earlier: Self) -> Option<u64> {
        if self < earlier {
            return None;
        }
        Some(self.to_millis().saturating_sub(earlier.to_millis()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimetagWindowPolicy {
    pub max_late_ms: u64,
    pub max_early_ms: u64,
}

impl TimetagWindowPolicy {
    pub fn new(max_late_ms: u64, max_early_ms: u64) -> Result<Self, OscRouterError> {
        if max_early_ms == 0 {
            return Err(OscRouterError::InvalidTimetagWindow(
                "允许提前调度窗口必须大于零".to_string(),
            ));
        }
        Ok(Self {
            max_late_ms,
            max_early_ms,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimetagDisposition {
    ExecuteImmediately,
    DueNow,
    ScheduleFuture { delay_ms: u64 },
    DroppedLate { late_ms: u64 },
    RejectedTooFarFuture { ahead_ms: u64 },
}

pub fn classify_timetag(
    timetag: NtpTimetag,
    now: NtpTimetag,
    policy: &TimetagWindowPolicy,
) -> TimetagDisposition {
    if timetag.is_immediate() {
        return TimetagDisposition::ExecuteImmediately;
    }
    let tag_ms = timetag.to_millis();
    let now_ms = now.to_millis();
    if tag_ms <= now_ms {
        let late_ms = now_ms - tag_ms;
        if late_ms <= policy.max_late_ms {
            TimetagDisposition::DueNow
        } else {
            TimetagDisposition::DroppedLate { late_ms }
        }
    } else {
        let ahead_ms = tag_ms - now_ms;
        if ahead_ms <= policy.max_early_ms {
            TimetagDisposition::ScheduleFuture { delay_ms: ahead_ms }
        } else {
            TimetagDisposition::RejectedTooFarFuture { ahead_ms }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CuePriority {
    Background,
    Normal,
    ShowCritical,
    Emergency,
}

impl CuePriority {
    pub fn weight(self) -> u8 {
        match self {
            Self::Background => 1,
            Self::Normal => 2,
            Self::ShowCritical => 3,
            Self::Emergency => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueAction {
    Go,
    Stop,
    Pause,
    Resume,
    Load,
    FadeOut { duration_ms: u32 },
    JumpTo { cue_number: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueRouteRule {
    pub route_id: String,
    pub pattern: String,
    pub cue_id: String,
    pub action: CueAction,
    pub priority: CuePriority,
    pub debounce_ms: u64,
    pub required_tags: Vec<OscTypeTag>,
    pub enabled: bool,
}

impl CueRouteRule {
    pub fn new(
        route_id: impl Into<String>,
        pattern: impl Into<String>,
        cue_id: impl Into<String>,
        action: CueAction,
        priority: CuePriority,
        debounce_ms: u64,
        required_tags: Vec<OscTypeTag>,
    ) -> Result<Self, OscRouterError> {
        let route_id = route_id.into();
        let pattern = pattern.into();
        let cue_id = cue_id.into();
        if route_id.trim().is_empty() {
            return Err(OscRouterError::EmptyRouteId);
        }
        if cue_id.trim().is_empty() {
            return Err(OscRouterError::EmptyCueId);
        }
        validate_osc_pattern(&pattern)?;
        Ok(Self {
            route_id,
            pattern,
            cue_id,
            action,
            priority,
            debounce_ms,
            required_tags,
            enabled: true,
        })
    }

    fn matches_tags(&self, args: &[OscArg]) -> Result<(), OscRouterError> {
        if self.required_tags.is_empty() {
            return Ok(());
        }
        if self.required_tags.len() != args.len() {
            return Err(OscRouterError::ArgumentCountMismatch {
                required: self.required_tags.len(),
                actual: args.len(),
            });
        }
        for (index, (&required, arg)) in self.required_tags.iter().zip(args.iter()).enumerate() {
            let actual = arg.type_tag();
            if required != actual {
                return Err(OscRouterError::ArgumentTypeMismatch {
                    index,
                    required,
                    actual,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledCueEntry {
    pub sequence_id: u64,
    pub route_id: String,
    pub cue_id: String,
    pub action: CueAction,
    pub priority: CuePriority,
    pub scheduled_at: NtpTimetag,
    pub source_address: String,
    pub args: Vec<OscArg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TriggeredCue {
    pub sequence_id: u64,
    pub route_id: String,
    pub cue_id: String,
    pub action: CueAction,
    pub priority: CuePriority,
    pub executed_at: NtpTimetag,
    pub source_address: String,
    pub args: Vec<OscArg>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebouncedEvent {
    pub route_id: String,
    pub cue_id: String,
    pub remaining_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupersededEvent {
    pub winning_route_id: String,
    pub dropped_route_id: String,
    pub cue_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IngestReport {
    pub disposition: TimetagDisposition,
    pub executed: Vec<TriggeredCue>,
    pub scheduled: Vec<ScheduledCueEntry>,
    pub debounced: Vec<DebouncedEvent>,
    pub superseded: Vec<SupersededEvent>,
    pub matched_routes: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PollReport {
    pub executed: Vec<TriggeredCue>,
    pub debounced: Vec<DebouncedEvent>,
    pub superseded: Vec<SupersededEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CuePlaybackState {
    Idle,
    Armed,
    Running,
    Paused,
    Completed,
    Faulted,
}

impl CuePlaybackState {
    pub fn state_code(self) -> i32 {
        match self {
            Self::Idle => 0,
            Self::Armed => 1,
            Self::Running => 2,
            Self::Paused => 3,
            Self::Completed => 4,
            Self::Faulted => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Armed => "就绪",
            Self::Running => "运行中",
            Self::Paused => "已暂停",
            Self::Completed => "已完成",
            Self::Faulted => "故障",
        }
    }

    pub fn is_active(self) -> bool {
        matches!(self, Self::Running | Self::Paused)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackMappingRule {
    pub cue_id: String,
    pub feedback_address: String,
    pub include_state_code: bool,
    pub include_progress: bool,
}

impl FeedbackMappingRule {
    pub fn new(
        cue_id: impl Into<String>,
        feedback_address: impl Into<String>,
        include_state_code: bool,
        include_progress: bool,
    ) -> Result<Self, OscRouterError> {
        let cue_id = cue_id.into();
        let feedback_address = feedback_address.into();
        if cue_id.trim().is_empty() {
            return Err(OscRouterError::EmptyCueId);
        }
        if validate_osc_address(&feedback_address).is_err() {
            return Err(OscRouterError::InvalidFeedbackAddress(feedback_address));
        }
        Ok(Self {
            cue_id,
            feedback_address,
            include_state_code,
            include_progress,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueStatusSnapshot {
    pub cue_id: String,
    pub state: CuePlaybackState,
    pub progress_ratio: f32,
    pub active_scene: String,
}

impl CueStatusSnapshot {
    pub fn new(
        cue_id: impl Into<String>,
        state: CuePlaybackState,
        progress_ratio: f32,
        active_scene: impl Into<String>,
    ) -> Result<Self, OscRouterError> {
        let cue_id = cue_id.into();
        if cue_id.trim().is_empty() {
            return Err(OscRouterError::EmptyCueId);
        }
        if !progress_ratio.is_finite() || !(0.0..=1.0).contains(&progress_ratio) {
            return Err(OscRouterError::InvalidProgressRatio);
        }
        Ok(Self {
            cue_id,
            state,
            progress_ratio,
            active_scene: active_scene.into(),
        })
    }
}

pub struct OscCueTriggerRouter {
    routes: BTreeMap<String, CueRouteRule>,
    scheduled_queue: BTreeMap<(NtpTimetag, u8, u64), ScheduledCueEntry>,
    last_triggered: BTreeMap<(String, String), NtpTimetag>,
    feedback_rules: BTreeMap<String, FeedbackMappingRule>,
    window_policy: TimetagWindowPolicy,
    max_queue_len: usize,
    next_sequence: u64,
}

impl OscCueTriggerRouter {
    pub fn new(
        window_policy: TimetagWindowPolicy,
        max_queue_len: usize,
    ) -> Result<Self, OscRouterError> {
        if max_queue_len == 0 {
            return Err(OscRouterError::InvalidQueueCapacity);
        }
        Ok(Self {
            routes: BTreeMap::new(),
            scheduled_queue: BTreeMap::new(),
            last_triggered: BTreeMap::new(),
            feedback_rules: BTreeMap::new(),
            window_policy,
            max_queue_len,
            next_sequence: 1,
        })
    }

    pub fn register_route(&mut self, rule: CueRouteRule) -> Result<(), OscRouterError> {
        if self.routes.contains_key(&rule.route_id) {
            return Err(OscRouterError::DuplicateRouteId(rule.route_id));
        }
        self.routes.insert(rule.route_id.clone(), rule);
        Ok(())
    }

    pub fn remove_route(&mut self, route_id: &str) -> Result<CueRouteRule, OscRouterError> {
        self.routes
            .remove(route_id)
            .ok_or_else(|| OscRouterError::RouteNotFound(route_id.to_string()))
    }

    pub fn set_route_enabled(
        &mut self,
        route_id: &str,
        enabled: bool,
    ) -> Result<(), OscRouterError> {
        let Some(rule) = self.routes.get_mut(route_id) else {
            return Err(OscRouterError::RouteNotFound(route_id.to_string()));
        };
        rule.enabled = enabled;
        Ok(())
    }

    pub fn register_feedback_rule(
        &mut self,
        rule: FeedbackMappingRule,
    ) -> Result<(), OscRouterError> {
        if self.feedback_rules.contains_key(&rule.cue_id) {
            return Err(OscRouterError::DuplicateFeedbackRule(rule.cue_id));
        }
        self.feedback_rules.insert(rule.cue_id.clone(), rule);
        Ok(())
    }

    pub fn build_feedback(
        &self,
        snapshot: &CueStatusSnapshot,
    ) -> Result<Option<OscMessage>, OscRouterError> {
        let Some(rule) = self.feedback_rules.get(&snapshot.cue_id) else {
            return Ok(None);
        };
        let mut args = vec![
            OscArg::String(snapshot.state.label_zh().to_string()),
            OscArg::Bool(snapshot.state.is_active()),
            OscArg::String(snapshot.active_scene.clone()),
        ];
        if rule.include_state_code {
            args.push(OscArg::Int32(snapshot.state.state_code()));
        }
        if rule.include_progress {
            args.push(OscArg::Float32(snapshot.progress_ratio));
        }
        let msg = OscMessage::new(rule.feedback_address.clone(), args)?;
        Ok(Some(msg))
    }

    pub fn build_batch_feedback(
        &self,
        snapshots: &[CueStatusSnapshot],
    ) -> Result<Vec<OscMessage>, OscRouterError> {
        let mut out = Vec::new();
        for snap in snapshots {
            if let Some(msg) = self.build_feedback(snap)? {
                out.push(msg);
            }
        }
        Ok(out)
    }

    pub fn pending_count(&self) -> usize {
        self.scheduled_queue.len()
    }

    pub fn active_cue_ids(&self) -> BTreeSet<String> {
        self.routes
            .values()
            .filter(|r| r.enabled)
            .map(|r| r.cue_id.clone())
            .collect()
    }

    pub fn cancel_cue(&mut self, cue_id: &str) -> usize {
        let before = self.scheduled_queue.len();
        self.scheduled_queue
            .retain(|_, entry| entry.cue_id != cue_id);
        before - self.scheduled_queue.len()
    }

    pub fn clear_expired(&mut self, now: NtpTimetag) -> usize {
        let max_late = self.window_policy.max_late_ms;
        let now_ms = now.to_millis();
        let before = self.scheduled_queue.len();
        self.scheduled_queue.retain(|_, entry| {
            let entry_ms = entry.scheduled_at.to_millis();
            entry_ms + max_late >= now_ms
        });
        before - self.scheduled_queue.len()
    }

    pub fn ingest_message(
        &mut self,
        msg: &OscMessage,
        timetag: NtpTimetag,
        now: NtpTimetag,
    ) -> Result<IngestReport, OscRouterError> {
        validate_osc_address(&msg.address)?;
        let disposition = classify_timetag(timetag, now, &self.window_policy);
        if matches!(
            disposition,
            TimetagDisposition::DroppedLate { .. }
                | TimetagDisposition::RejectedTooFarFuture { .. }
        ) {
            return Ok(IngestReport {
                disposition,
                executed: Vec::new(),
                scheduled: Vec::new(),
                debounced: Vec::new(),
                superseded: Vec::new(),
                matched_routes: 0,
            });
        }

        let mut matched: Vec<CueRouteRule> = Vec::new();
        for rule in self.routes.values() {
            if !rule.enabled {
                continue;
            }
            if match_osc_pattern(&rule.pattern, &msg.address)? {
                rule.matches_tags(&msg.args)?;
                matched.push(rule.clone());
            }
        }
        let matched_routes = matched.len();
        if matched.is_empty() {
            return Ok(IngestReport {
                disposition,
                executed: Vec::new(),
                scheduled: Vec::new(),
                debounced: Vec::new(),
                superseded: Vec::new(),
                matched_routes: 0,
            });
        }

        match disposition {
            TimetagDisposition::ExecuteImmediately | TimetagDisposition::DueNow => {
                let mut candidates = Vec::with_capacity(matched.len());
                for rule in matched {
                    let seq = self.alloc_sequence();
                    candidates.push(ScheduledCueEntry {
                        sequence_id: seq,
                        route_id: rule.route_id,
                        cue_id: rule.cue_id,
                        action: rule.action,
                        priority: rule.priority,
                        scheduled_at: now,
                        source_address: msg.address.clone(),
                        args: msg.args.clone(),
                    });
                }
                let report = self.arbitrate_and_execute(candidates, now);
                Ok(IngestReport {
                    disposition,
                    executed: report.executed,
                    scheduled: Vec::new(),
                    debounced: report.debounced,
                    superseded: report.superseded,
                    matched_routes,
                })
            }
            TimetagDisposition::ScheduleFuture { .. } => {
                if self.scheduled_queue.len() + matched.len() > self.max_queue_len {
                    return Err(OscRouterError::QueueCapacityExceeded {
                        limit: self.max_queue_len,
                    });
                }
                let mut scheduled = Vec::with_capacity(matched.len());
                for rule in matched {
                    let seq = self.alloc_sequence();
                    let entry = ScheduledCueEntry {
                        sequence_id: seq,
                        route_id: rule.route_id,
                        cue_id: rule.cue_id,
                        action: rule.action,
                        priority: rule.priority,
                        scheduled_at: timetag,
                        source_address: msg.address.clone(),
                        args: msg.args.clone(),
                    };
                    let inv_priority = u8::MAX - entry.priority.weight();
                    self.scheduled_queue
                        .insert((timetag, inv_priority, seq), entry.clone());
                    scheduled.push(entry);
                }
                Ok(IngestReport {
                    disposition,
                    executed: Vec::new(),
                    scheduled,
                    debounced: Vec::new(),
                    superseded: Vec::new(),
                    matched_routes,
                })
            }
            TimetagDisposition::DroppedLate { .. }
            | TimetagDisposition::RejectedTooFarFuture { .. } => Ok(IngestReport {
                disposition,
                executed: Vec::new(),
                scheduled: Vec::new(),
                debounced: Vec::new(),
                superseded: Vec::new(),
                matched_routes: 0,
            }),
        }
    }

    pub fn poll_due(&mut self, now: NtpTimetag) -> PollReport {
        let mut due_keys = Vec::new();
        for &key in self.scheduled_queue.keys() {
            if key.0 <= now {
                due_keys.push(key);
            } else {
                break;
            }
        }
        let mut due_entries = Vec::with_capacity(due_keys.len());
        for key in due_keys {
            if let Some(entry) = self.scheduled_queue.remove(&key) {
                due_entries.push(entry);
            }
        }
        self.arbitrate_and_execute(due_entries, now)
    }

    fn alloc_sequence(&mut self) -> u64 {
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        seq
    }

    fn arbitrate_and_execute(
        &mut self,
        mut candidates: Vec<ScheduledCueEntry>,
        now: NtpTimetag,
    ) -> PollReport {
        candidates.sort_by(|a, b| {
            b.priority
                .weight()
                .cmp(&a.priority.weight())
                .then_with(|| a.scheduled_at.cmp(&b.scheduled_at))
                .then_with(|| a.sequence_id.cmp(&b.sequence_id))
        });

        let mut executed = Vec::new();
        let mut debounced = Vec::new();
        let mut superseded = Vec::new();
        let mut winners_by_cue: BTreeMap<String, String> = BTreeMap::new();

        for entry in candidates {
            if let Some(winning_route_id) = winners_by_cue.get(&entry.cue_id) {
                superseded.push(SupersededEvent {
                    winning_route_id: winning_route_id.clone(),
                    dropped_route_id: entry.route_id,
                    cue_id: entry.cue_id,
                });
                continue;
            }

            let debounce_ms = self
                .routes
                .get(&entry.route_id)
                .map_or(0, |r| r.debounce_ms);
            let key = (entry.route_id.clone(), entry.cue_id.clone());
            if debounce_ms > 0
                && let Some(&prev_time) = self.last_triggered.get(&key)
                && let Some(elapsed_ms) = now.elapsed_millis_since(prev_time)
                && elapsed_ms < debounce_ms
            {
                debounced.push(DebouncedEvent {
                    route_id: entry.route_id,
                    cue_id: entry.cue_id,
                    remaining_ms: debounce_ms - elapsed_ms,
                });
                continue;
            }

            self.last_triggered.insert(key, now);
            winners_by_cue.insert(entry.cue_id.clone(), entry.route_id.clone());
            executed.push(TriggeredCue {
                sequence_id: entry.sequence_id,
                route_id: entry.route_id,
                cue_id: entry.cue_id,
                action: entry.action,
                priority: entry.priority,
                executed_at: now,
                source_address: entry.source_address,
                args: entry.args,
            });
        }

        PollReport {
            executed,
            debounced,
            superseded,
        }
    }
}

#[cfg(test)]
mod tests;
