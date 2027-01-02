use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const BUNDLE_HEADER: &[u8; 8] = b"#bundle\0";
const NANOS_PER_SEC: u64 = 1_000_000_000;
const DEFAULT_MAX_BUNDLE_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscUdpSpecError {
    EmptyAddress,
    MissingLeadingSlash,
    InvalidAddressChar { byte: u8, index: usize },
    EmptySegment,
    UnclosedBracket { index: usize },
    UnclosedBrace { index: usize },
    EmptyPatternGroup { index: usize },
    InvalidCharRange { index: usize },
    UnsupportedTypeTag { tag: char },
    InvalidUtf8,
    TruncatedPacket { expected: usize, actual: usize },
    InvalidAlignment { len: usize },
    InvalidBundleHeader,
    InvalidBundleElementSize { size: usize },
    BundleDepthExceeded { depth: usize, limit: usize },
    PayloadTooLarge { size: usize, limit: usize },
    QueueCapacityZero,
    InvalidInterval { value: u64 },
    InvalidWatermark,
    FloatNaNNotAllowed,
}

impl fmt::Display for OscUdpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAddress => write!(f, "地址模式或目标路径为空"),
            Self::MissingLeadingSlash => write!(f, "OSC 地址必须以斜杠开头"),
            Self::InvalidAddressChar { byte, index } => {
                write!(f, "地址在第 {index} 字节处包含非法字符 0x{byte:02X}")
            }
            Self::EmptySegment => write!(f, "地址包含空路径段"),
            Self::UnclosedBracket { index } => {
                write!(f, "模式在第 {index} 字节处的字符类方括号未闭合")
            }
            Self::UnclosedBrace { index } => {
                write!(f, "模式在第 {index} 字节处的枚举花括号未闭合")
            }
            Self::EmptyPatternGroup { index } => {
                write!(f, "模式在第 {index} 字节处的分组为空")
            }
            Self::InvalidCharRange { index } => {
                write!(f, "模式在第 {index} 字节处的字符类区间非法")
            }
            Self::UnsupportedTypeTag { tag } => {
                write!(f, "不支持的 OSC 参数类型标签 '{tag}'")
            }
            Self::InvalidUtf8 => write!(f, "字符串字节序列不是有效的 UTF-8"),
            Self::TruncatedPacket { expected, actual } => {
                write!(
                    f,
                    "数据包长度不足，期望至少 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidAlignment { len } => {
                write!(f, "数据长度 {len} 未按 4 字节边界对齐")
            }
            Self::InvalidBundleHeader => write!(f, "无效的 OSC Bundle 帧头"),
            Self::InvalidBundleElementSize { size } => {
                write!(f, "Bundle 元素长度 {size} 非法")
            }
            Self::BundleDepthExceeded { depth, limit } => {
                write!(f, "Bundle 嵌套深度 {depth} 超过上限 {limit}")
            }
            Self::PayloadTooLarge { size, limit } => {
                write!(f, "报文长度 {size} 字节超过 UDP 上限 {limit} 字节")
            }
            Self::QueueCapacityZero => write!(f, "反压限流队列容量必须大于零"),
            Self::InvalidInterval { value } => {
                write!(f, "限流窗口间隔 {value} 微秒非法，必须大于零")
            }
            Self::InvalidWatermark => write!(f, "反压高低水位阈值配置非法"),
            Self::FloatNaNNotAllowed => write!(f, "浮点参数不允许为 NaN"),
        }
    }
}

impl std::error::Error for OscUdpSpecError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OscAddress {
    raw: String,
    segments: Vec<String>,
}

impl OscAddress {
    pub fn parse(raw: &str) -> Result<Self, OscUdpSpecError> {
        if raw.is_empty() {
            return Err(OscUdpSpecError::EmptyAddress);
        }
        if !raw.starts_with('/') {
            return Err(OscUdpSpecError::MissingLeadingSlash);
        }
        for (index, byte) in raw.bytes().enumerate() {
            if byte <= 0x20 || byte >= 0x7F {
                return Err(OscUdpSpecError::InvalidAddressChar { byte, index });
            }
            if matches!(byte, b'#' | b'*' | b',' | b'?' | b'[' | b']' | b'{' | b'}') {
                return Err(OscUdpSpecError::InvalidAddressChar { byte, index });
            }
        }
        if raw == "/" {
            return Ok(Self {
                raw: raw.to_string(),
                segments: Vec::new(),
            });
        }
        let mut segments = Vec::new();
        for seg in raw[1..].split('/') {
            if seg.is_empty() {
                return Err(OscUdpSpecError::EmptySegment);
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

#[derive(Debug, Clone, PartialEq, Eq)]
enum SegmentToken {
    Literal(char),
    AnySingle,
    AnyRun,
    CharClass {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
    AltGroup(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CompiledSegment {
    tokens: Vec<SegmentToken>,
    literal_count: usize,
    any_run_count: usize,
    has_wildcard: bool,
}

impl CompiledSegment {
    fn compile(seg: &str, base_offset: usize) -> Result<Self, OscUdpSpecError> {
        let bytes = seg.as_bytes();
        let mut i = 0;
        let mut tokens = Vec::new();
        let mut literal_count = 0;
        let mut any_run_count = 0;
        let mut has_wildcard = false;

        while i < bytes.len() {
            match bytes[i] {
                b'?' => {
                    tokens.push(SegmentToken::AnySingle);
                    has_wildcard = true;
                    i += 1;
                }
                b'*' => {
                    if !matches!(tokens.last(), Some(SegmentToken::AnyRun)) {
                        tokens.push(SegmentToken::AnyRun);
                        any_run_count += 1;
                    }
                    has_wildcard = true;
                    i += 1;
                }
                b'[' => {
                    let start = i;
                    i += 1;
                    if i >= bytes.len() {
                        return Err(OscUdpSpecError::UnclosedBracket {
                            index: base_offset + start,
                        });
                    }
                    let negated = if bytes[i] == b'!' {
                        i += 1;
                        true
                    } else {
                        false
                    };
                    let mut ranges = Vec::new();
                    let mut closed = false;
                    while i < bytes.len() {
                        if bytes[i] == b']' {
                            closed = true;
                            i += 1;
                            break;
                        }
                        let ch_start = bytes[i] as char;
                        i += 1;
                        if i + 1 < bytes.len() && bytes[i] == b'-' && bytes[i + 1] != b']' {
                            let ch_end = bytes[i + 1] as char;
                            if ch_start > ch_end {
                                return Err(OscUdpSpecError::InvalidCharRange {
                                    index: base_offset + i,
                                });
                            }
                            ranges.push((ch_start, ch_end));
                            i += 2;
                        } else {
                            ranges.push((ch_start, ch_start));
                        }
                    }
                    if !closed {
                        return Err(OscUdpSpecError::UnclosedBracket {
                            index: base_offset + start,
                        });
                    }
                    if ranges.is_empty() {
                        return Err(OscUdpSpecError::EmptyPatternGroup {
                            index: base_offset + start,
                        });
                    }
                    tokens.push(SegmentToken::CharClass { negated, ranges });
                    has_wildcard = true;
                }
                b'{' => {
                    let start = i;
                    i += 1;
                    let mut options = Vec::new();
                    let mut current = String::new();
                    let mut closed = false;
                    while i < bytes.len() {
                        match bytes[i] {
                            b',' => {
                                if current.is_empty() {
                                    return Err(OscUdpSpecError::EmptyPatternGroup {
                                        index: base_offset + i,
                                    });
                                }
                                options.push(std::mem::take(&mut current));
                                i += 1;
                            }
                            b'}' => {
                                if current.is_empty() {
                                    return Err(OscUdpSpecError::EmptyPatternGroup {
                                        index: base_offset + start,
                                    });
                                }
                                options.push(current);
                                closed = true;
                                i += 1;
                                break;
                            }
                            b => {
                                current.push(b as char);
                                i += 1;
                            }
                        }
                    }
                    if !closed {
                        return Err(OscUdpSpecError::UnclosedBrace {
                            index: base_offset + start,
                        });
                    }
                    tokens.push(SegmentToken::AltGroup(options));
                    has_wildcard = true;
                }
                b => {
                    tokens.push(SegmentToken::Literal(b as char));
                    literal_count += 1;
                    i += 1;
                }
            }
        }

        Ok(Self {
            tokens,
            literal_count,
            any_run_count,
            has_wildcard,
        })
    }

    fn matches(&self, target: &str) -> bool {
        let chars: Vec<char> = target.chars().collect();
        let t_len = self.tokens.len();
        let c_len = chars.len();
        let mut dp = vec![false; c_len + 1];
        dp[0] = true;

        for token in &self.tokens {
            let mut next = vec![false; c_len + 1];
            match token {
                SegmentToken::AnyRun => {
                    let mut seen = false;
                    for ci in 0..=c_len {
                        if dp[ci] {
                            seen = true;
                        }
                        next[ci] = seen;
                    }
                }
                SegmentToken::AnySingle => {
                    for ci in 0..c_len {
                        if dp[ci] {
                            next[ci + 1] = true;
                        }
                    }
                }
                SegmentToken::Literal(expected) => {
                    for ci in 0..c_len {
                        if dp[ci] && chars[ci] == *expected {
                            next[ci + 1] = true;
                        }
                    }
                }
                SegmentToken::CharClass { negated, ranges } => {
                    for ci in 0..c_len {
                        if dp[ci] {
                            let ch = chars[ci];
                            let in_set = ranges.iter().any(|(lo, hi)| ch >= *lo && ch <= *hi);
                            let matched = if *negated { !in_set } else { in_set };
                            if matched {
                                next[ci + 1] = true;
                            }
                        }
                    }
                }
                SegmentToken::AltGroup(options) => {
                    for ci in 0..=c_len {
                        if dp[ci] {
                            for opt in options {
                                let opt_chars: Vec<char> = opt.chars().collect();
                                let end = ci + opt_chars.len();
                                if end <= c_len && chars[ci..end] == opt_chars[..] {
                                    next[end] = true;
                                }
                            }
                        }
                    }
                }
            }
            if t_len > 0 {
                dp = next;
            }
        }

        dp[c_len]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscAddressPattern {
    raw: String,
    segments: Vec<CompiledSegment>,
    literal_score: usize,
    any_run_count: usize,
    has_wildcard: bool,
}

impl OscAddressPattern {
    pub fn compile(raw: &str) -> Result<Self, OscUdpSpecError> {
        if raw.is_empty() {
            return Err(OscUdpSpecError::EmptyAddress);
        }
        if !raw.starts_with('/') {
            return Err(OscUdpSpecError::MissingLeadingSlash);
        }
        for (index, byte) in raw.bytes().enumerate() {
            if byte <= 0x20 || byte >= 0x7F || byte == b'#' {
                return Err(OscUdpSpecError::InvalidAddressChar { byte, index });
            }
        }
        if raw == "/" {
            return Ok(Self {
                raw: raw.to_string(),
                segments: Vec::new(),
                literal_score: 0,
                any_run_count: 0,
                has_wildcard: false,
            });
        }

        let mut segments = Vec::new();
        let mut literal_score = 0;
        let mut any_run_count = 0;
        let mut has_wildcard = false;
        let mut offset = 1;
        for seg in raw[1..].split('/') {
            if seg.is_empty() {
                return Err(OscUdpSpecError::EmptySegment);
            }
            let compiled = CompiledSegment::compile(seg, offset)?;
            literal_score += compiled.literal_count;
            any_run_count += compiled.any_run_count;
            has_wildcard |= compiled.has_wildcard;
            segments.push(compiled);
            offset += seg.len() + 1;
        }

        Ok(Self {
            raw: raw.to_string(),
            segments,
            literal_score,
            any_run_count,
            has_wildcard,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    pub fn is_exact(&self) -> bool {
        !self.has_wildcard
    }

    pub fn literal_score(&self) -> usize {
        self.literal_score
    }

    pub fn any_run_count(&self) -> usize {
        self.any_run_count
    }

    pub fn matches(&self, address: &OscAddress) -> bool {
        let target_segs = address.segments();
        if self.segments.len() != target_segs.len() {
            return false;
        }
        self.segments
            .iter()
            .zip(target_segs.iter())
            .all(|(pat, seg)| pat.matches(seg))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscRouteMatch {
    pub pattern: String,
    pub target_id: String,
    pub is_exact: bool,
    pub literal_score: usize,
    pub any_run_count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct OscRouteTable {
    entries: BTreeMap<String, (OscAddressPattern, BTreeSet<String>)>,
}

impl OscRouteTable {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, pattern_str: &str, target_id: &str) -> Result<(), OscUdpSpecError> {
        let compiled = OscAddressPattern::compile(pattern_str)?;
        let entry = self
            .entries
            .entry(compiled.as_str().to_string())
            .or_insert_with(|| (compiled, BTreeSet::new()));
        entry.1.insert(target_id.to_string());
        Ok(())
    }

    pub fn unregister(&mut self, pattern_str: &str, target_id: &str) -> bool {
        let mut remove_key = false;
        let removed = if let Some((_, targets)) = self.entries.get_mut(pattern_str) {
            let hit = targets.remove(target_id);
            remove_key = targets.is_empty();
            hit
        } else {
            false
        };
        if remove_key {
            self.entries.remove(pattern_str);
        }
        removed
    }

    pub fn resolve(&self, address: &OscAddress) -> Vec<OscRouteMatch> {
        let mut matches = Vec::new();
        for (pattern_key, (compiled, targets)) in &self.entries {
            if compiled.matches(address) {
                for target_id in targets {
                    matches.push(OscRouteMatch {
                        pattern: pattern_key.clone(),
                        target_id: target_id.clone(),
                        is_exact: compiled.is_exact(),
                        literal_score: compiled.literal_score(),
                        any_run_count: compiled.any_run_count(),
                    });
                }
            }
        }
        matches.sort_by(|a, b| {
            b.is_exact
                .cmp(&a.is_exact)
                .then_with(|| b.literal_score.cmp(&a.literal_score))
                .then_with(|| a.any_run_count.cmp(&b.any_run_count))
                .then_with(|| a.pattern.cmp(&b.pattern))
                .then_with(|| a.target_id.cmp(&b.target_id))
        });
        matches
    }

    pub fn route_count(&self) -> usize {
        self.entries.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OscTimetag {
    pub seconds: u32,
    pub fraction: u32,
}

impl OscTimetag {
    pub fn immediate() -> Self {
        Self {
            seconds: 0,
            fraction: 1,
        }
    }

    pub fn is_immediate(&self) -> bool {
        self.seconds == 0 && self.fraction == 1
    }

    pub fn from_u64(raw: u64) -> Self {
        Self {
            seconds: (raw >> 32) as u32,
            fraction: raw as u32,
        }
    }

    pub fn to_u64(&self) -> u64 {
        (u64::from(self.seconds) << 32) | u64::from(self.fraction)
    }

    pub fn from_nanos(total_nanos: u64) -> Self {
        let seconds = (total_nanos / NANOS_PER_SEC) as u32;
        let rem_nanos = total_nanos % NANOS_PER_SEC;
        let fraction = ((u128::from(rem_nanos) << 32) / u128::from(NANOS_PER_SEC)) as u32;
        Self { seconds, fraction }
    }

    pub fn to_nanos(&self) -> u64 {
        let sec_nanos = u64::from(self.seconds).saturating_mul(NANOS_PER_SEC);
        let frac_nanos = ((u128::from(self.fraction) * u128::from(NANOS_PER_SEC)) >> 32) as u64;
        sec_nanos.saturating_add(frac_nanos)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscArg {
    Int32(i32),
    Float32(f32),
    String(String),
    Blob(Vec<u8>),
    Int64(i64),
    Timetag(OscTimetag),
    Bool(bool),
    Nil,
    Impulse,
}

impl OscArg {
    pub fn type_tag(&self) -> char {
        match self {
            Self::Int32(_) => 'i',
            Self::Float32(_) => 'f',
            Self::String(_) => 's',
            Self::Blob(_) => 'b',
            Self::Int64(_) => 'h',
            Self::Timetag(_) => 't',
            Self::Bool(true) => 'T',
            Self::Bool(false) => 'F',
            Self::Nil => 'N',
            Self::Impulse => 'I',
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscMessage {
    pub address: OscAddress,
    pub args: Vec<OscArg>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscPacket {
    Message(OscMessage),
    Bundle(OscBundle),
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscBundle {
    pub timetag: OscTimetag,
    pub elements: Vec<OscPacket>,
}

pub fn pad4(len: usize) -> usize {
    let rem = len % 4;
    if rem == 0 { len } else { len + (4 - rem) }
}

fn write_osc_string(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(s.as_bytes());
    out.push(0);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn read_osc_string(input: &[u8], offset: usize) -> Result<(String, usize), OscUdpSpecError> {
    if offset >= input.len() {
        return Err(OscUdpSpecError::TruncatedPacket {
            expected: offset + 4,
            actual: input.len(),
        });
    }
    let slice = &input[offset..];
    let Some(nul_pos) = slice.iter().position(|b| *b == 0) else {
        return Err(OscUdpSpecError::TruncatedPacket {
            expected: input.len() + 1,
            actual: input.len(),
        });
    };
    let text = std::str::from_utf8(&slice[..nul_pos])
        .map_err(|_| OscUdpSpecError::InvalidUtf8)?
        .to_string();
    let padded_len = pad4(nul_pos + 1);
    let next = offset + padded_len;
    if next > input.len() {
        return Err(OscUdpSpecError::TruncatedPacket {
            expected: next,
            actual: input.len(),
        });
    }
    Ok((text, next))
}

fn read_exact_slice(
    input: &[u8],
    offset: usize,
    len: usize,
) -> Result<(&[u8], usize), OscUdpSpecError> {
    let end = offset
        .checked_add(len)
        .ok_or(OscUdpSpecError::TruncatedPacket {
            expected: usize::MAX,
            actual: input.len(),
        })?;
    if end > input.len() {
        return Err(OscUdpSpecError::TruncatedPacket {
            expected: end,
            actual: input.len(),
        });
    }
    Ok((&input[offset..end], end))
}

pub fn encode_message(message: &OscMessage) -> Result<Vec<u8>, OscUdpSpecError> {
    let mut out = Vec::new();
    write_osc_string(&mut out, message.address.as_str());

    let mut tags = String::with_capacity(message.args.len() + 1);
    tags.push(',');
    for arg in &message.args {
        if let OscArg::Float32(v) = arg
            && v.is_nan()
        {
            return Err(OscUdpSpecError::FloatNaNNotAllowed);
        }
        tags.push(arg.type_tag());
    }
    write_osc_string(&mut out, &tags);

    for arg in &message.args {
        match arg {
            OscArg::Int32(v) => out.extend_from_slice(&v.to_be_bytes()),
            OscArg::Float32(v) => out.extend_from_slice(&v.to_be_bytes()),
            OscArg::String(s) => write_osc_string(&mut out, s),
            OscArg::Blob(data) => {
                let len =
                    u32::try_from(data.len()).map_err(|_| OscUdpSpecError::PayloadTooLarge {
                        size: data.len(),
                        limit: u32::MAX as usize,
                    })?;
                out.extend_from_slice(&len.to_be_bytes());
                out.extend_from_slice(data);
                while out.len() % 4 != 0 {
                    out.push(0);
                }
            }
            OscArg::Int64(v) => out.extend_from_slice(&v.to_be_bytes()),
            OscArg::Timetag(t) => out.extend_from_slice(&t.to_u64().to_be_bytes()),
            OscArg::Bool(_) | OscArg::Nil | OscArg::Impulse => {}
        }
    }

    Ok(out)
}

pub fn decode_message(input: &[u8]) -> Result<OscMessage, OscUdpSpecError> {
    if input.len() % 4 != 0 {
        return Err(OscUdpSpecError::InvalidAlignment { len: input.len() });
    }
    let (addr_str, mut cursor) = read_osc_string(input, 0)?;
    let address = OscAddress::parse(&addr_str)?;
    if cursor == input.len() {
        return Ok(OscMessage {
            address,
            args: Vec::new(),
        });
    }

    let (tags, next_cursor) = read_osc_string(input, cursor)?;
    cursor = next_cursor;
    let tag_chars = tags.strip_prefix(',').unwrap_or(&tags);
    let mut args = Vec::with_capacity(tag_chars.len());

    for tag in tag_chars.chars() {
        match tag {
            'i' => {
                let (bytes, end) = read_exact_slice(input, cursor, 4)?;
                let arr = [bytes[0], bytes[1], bytes[2], bytes[3]];
                args.push(OscArg::Int32(i32::from_be_bytes(arr)));
                cursor = end;
            }
            'f' => {
                let (bytes, end) = read_exact_slice(input, cursor, 4)?;
                let arr = [bytes[0], bytes[1], bytes[2], bytes[3]];
                let val = f32::from_be_bytes(arr);
                if val.is_nan() {
                    return Err(OscUdpSpecError::FloatNaNNotAllowed);
                }
                args.push(OscArg::Float32(val));
                cursor = end;
            }
            's' => {
                let (text, end) = read_osc_string(input, cursor)?;
                args.push(OscArg::String(text));
                cursor = end;
            }
            'b' => {
                let (len_bytes, after_len) = read_exact_slice(input, cursor, 4)?;
                let len =
                    u32::from_be_bytes([len_bytes[0], len_bytes[1], len_bytes[2], len_bytes[3]])
                        as usize;
                let (blob, _) = read_exact_slice(input, after_len, len)?;
                let padded_end = after_len + pad4(len);
                if padded_end > input.len() {
                    return Err(OscUdpSpecError::TruncatedPacket {
                        expected: padded_end,
                        actual: input.len(),
                    });
                }
                args.push(OscArg::Blob(blob.to_vec()));
                cursor = padded_end;
            }
            'h' => {
                let (bytes, end) = read_exact_slice(input, cursor, 8)?;
                let arr = [
                    bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
                ];
                args.push(OscArg::Int64(i64::from_be_bytes(arr)));
                cursor = end;
            }
            't' => {
                let (bytes, end) = read_exact_slice(input, cursor, 8)?;
                let arr = [
                    bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
                ];
                args.push(OscArg::Timetag(OscTimetag::from_u64(u64::from_be_bytes(
                    arr,
                ))));
                cursor = end;
            }
            'T' => args.push(OscArg::Bool(true)),
            'F' => args.push(OscArg::Bool(false)),
            'N' => args.push(OscArg::Nil),
            'I' => args.push(OscArg::Impulse),
            other => return Err(OscUdpSpecError::UnsupportedTypeTag { tag: other }),
        }
    }

    Ok(OscMessage { address, args })
}

pub fn encode_bundle(bundle: &OscBundle, mtu_limit: usize) -> Result<Vec<u8>, OscUdpSpecError> {
    let mut out = Vec::new();
    out.extend_from_slice(BUNDLE_HEADER);
    out.extend_from_slice(&bundle.timetag.to_u64().to_be_bytes());

    for element in &bundle.elements {
        let encoded = match element {
            OscPacket::Message(msg) => encode_message(msg)?,
            OscPacket::Bundle(nested) => encode_bundle(nested, mtu_limit)?,
        };
        let size = u32::try_from(encoded.len()).map_err(|_| OscUdpSpecError::PayloadTooLarge {
            size: encoded.len(),
            limit: mtu_limit,
        })?;
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(&encoded);
        if out.len() > mtu_limit {
            return Err(OscUdpSpecError::PayloadTooLarge {
                size: out.len(),
                limit: mtu_limit,
            });
        }
    }

    if out.len() > mtu_limit {
        return Err(OscUdpSpecError::PayloadTooLarge {
            size: out.len(),
            limit: mtu_limit,
        });
    }

    Ok(out)
}

pub fn decode_bundle(input: &[u8]) -> Result<OscBundle, OscUdpSpecError> {
    decode_bundle_with_depth(input, DEFAULT_MAX_BUNDLE_DEPTH, 0)
}

fn decode_bundle_with_depth(
    input: &[u8],
    max_depth: usize,
    depth: usize,
) -> Result<OscBundle, OscUdpSpecError> {
    if depth > max_depth {
        return Err(OscUdpSpecError::BundleDepthExceeded {
            depth,
            limit: max_depth,
        });
    }
    if input.len() < 16 {
        return Err(OscUdpSpecError::TruncatedPacket {
            expected: 16,
            actual: input.len(),
        });
    }
    if input.len() % 4 != 0 {
        return Err(OscUdpSpecError::InvalidAlignment { len: input.len() });
    }
    if &input[0..8] != BUNDLE_HEADER {
        return Err(OscUdpSpecError::InvalidBundleHeader);
    }

    let tt_bytes = [
        input[8], input[9], input[10], input[11], input[12], input[13], input[14], input[15],
    ];
    let timetag = OscTimetag::from_u64(u64::from_be_bytes(tt_bytes));
    let mut elements = Vec::new();
    let mut cursor = 16;

    while cursor < input.len() {
        let (size_bytes, after_size) = read_exact_slice(input, cursor, 4)?;
        let size = u32::from_be_bytes([size_bytes[0], size_bytes[1], size_bytes[2], size_bytes[3]])
            as usize;
        if size == 0 || size % 4 != 0 {
            return Err(OscUdpSpecError::InvalidBundleElementSize { size });
        }
        let (payload, next_cursor) = read_exact_slice(input, after_size, size)?;
        if payload.starts_with(BUNDLE_HEADER) {
            let nested = decode_bundle_with_depth(payload, max_depth, depth + 1)?;
            elements.push(OscPacket::Bundle(nested));
        } else {
            let msg = decode_message(payload)?;
            elements.push(OscPacket::Message(msg));
        }
        cursor = next_cursor;
    }

    Ok(OscBundle { timetag, elements })
}

pub fn pack_messages_into_bundles(
    timetag: OscTimetag,
    messages: &[OscMessage],
    mtu_limit: usize,
) -> Result<Vec<OscBundle>, OscUdpSpecError> {
    if mtu_limit < 16 {
        return Err(OscUdpSpecError::PayloadTooLarge {
            size: 16,
            limit: mtu_limit,
        });
    }
    let mut bundles = Vec::new();
    let mut current_elements = Vec::new();
    let mut current_bytes = 16usize;

    for msg in messages {
        let encoded_len = encode_message(msg)?.len();
        let entry_bytes = 4usize.saturating_add(encoded_len);
        if 16usize.saturating_add(entry_bytes) > mtu_limit {
            return Err(OscUdpSpecError::PayloadTooLarge {
                size: 16usize.saturating_add(entry_bytes),
                limit: mtu_limit,
            });
        }
        if !current_elements.is_empty() && current_bytes.saturating_add(entry_bytes) > mtu_limit {
            bundles.push(OscBundle {
                timetag,
                elements: std::mem::take(&mut current_elements),
            });
            current_bytes = 16;
        }
        current_elements.push(OscPacket::Message(msg.clone()));
        current_bytes = current_bytes.saturating_add(entry_bytes);
    }

    if !current_elements.is_empty() {
        bundles.push(OscBundle {
            timetag,
            elements: current_elements,
        });
    }

    Ok(bundles)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalescePolicy {
    KeepLatest,
    KeepFirst,
    AccumulateFloat,
    DropWhenFull,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackpressureState {
    Normal,
    Elevated,
    Saturated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmitOutcome {
    Enqueued,
    Coalesced,
    Dropped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrottleConfig {
    pub window_us: u64,
    pub max_pending: usize,
    pub high_watermark: usize,
    pub low_watermark: usize,
    pub max_bundle_bytes: usize,
    pub max_batch_messages: usize,
}

impl ThrottleConfig {
    pub fn default_daw() -> Self {
        Self {
            window_us: 4_000,
            max_pending: 256,
            high_watermark: 192,
            low_watermark: 64,
            max_bundle_bytes: 1_200,
            max_batch_messages: 64,
        }
    }

    pub fn validate(&self) -> Result<(), OscUdpSpecError> {
        if self.window_us == 0 {
            return Err(OscUdpSpecError::InvalidInterval {
                value: self.window_us,
            });
        }
        if self.max_pending == 0 || self.max_batch_messages == 0 {
            return Err(OscUdpSpecError::QueueCapacityZero);
        }
        if self.high_watermark > self.max_pending || self.low_watermark > self.high_watermark {
            return Err(OscUdpSpecError::InvalidWatermark);
        }
        if self.max_bundle_bytes < 16 {
            return Err(OscUdpSpecError::PayloadTooLarge {
                size: 16,
                limit: self.max_bundle_bytes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThrottleMetrics {
    pub enqueued: u64,
    pub coalesced: u64,
    pub dropped: u64,
    pub flushed_messages: u64,
    pub flushed_bundles: u64,
    pub max_observed_depth: usize,
}

#[derive(Debug, Clone)]
struct PendingEntry {
    message: OscMessage,
    first_seen_us: u64,
}

#[derive(Debug, Clone)]
pub struct OscBundleThrottler {
    config: ThrottleConfig,
    pending: BTreeMap<String, PendingEntry>,
    dirty_order: BTreeSet<(u64, String)>,
    last_flush_us: Option<u64>,
    state: BackpressureState,
    metrics: ThrottleMetrics,
}

impl OscBundleThrottler {
    pub fn new(config: ThrottleConfig) -> Result<Self, OscUdpSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            pending: BTreeMap::new(),
            dirty_order: BTreeSet::new(),
            last_flush_us: None,
            state: BackpressureState::Normal,
            metrics: ThrottleMetrics::default(),
        })
    }

    pub fn submit(
        &mut self,
        message: OscMessage,
        now_us: u64,
        policy: CoalescePolicy,
    ) -> SubmitOutcome {
        let key = message.address.as_str().to_string();

        if let Some(existing) = self.pending.get_mut(&key) {
            match policy {
                CoalescePolicy::KeepLatest | CoalescePolicy::DropWhenFull => {
                    existing.message = message;
                }
                CoalescePolicy::KeepFirst => {}
                CoalescePolicy::AccumulateFloat => {
                    if let (Some(OscArg::Float32(prev)), Some(OscArg::Float32(delta))) =
                        (existing.message.args.first_mut(), message.args.first())
                        && !delta.is_nan()
                    {
                        *prev += *delta;
                    } else {
                        existing.message = message;
                    }
                }
            }
            self.metrics.coalesced += 1;
            return SubmitOutcome::Coalesced;
        }

        if self.pending.len() >= self.config.max_pending {
            self.metrics.dropped += 1;
            self.update_state();
            return SubmitOutcome::Dropped;
        }

        self.pending.insert(
            key.clone(),
            PendingEntry {
                message,
                first_seen_us: now_us,
            },
        );
        self.dirty_order.insert((now_us, key));
        self.metrics.enqueued += 1;
        if self.pending.len() > self.metrics.max_observed_depth {
            self.metrics.max_observed_depth = self.pending.len();
        }
        self.update_state();
        SubmitOutcome::Enqueued
    }

    pub fn flush_due(
        &mut self,
        now_us: u64,
        timetag: OscTimetag,
    ) -> Result<Vec<OscBundle>, OscUdpSpecError> {
        if self.pending.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(last) = self.last_flush_us
            && now_us.saturating_sub(last) < self.config.window_us
        {
            return Ok(Vec::new());
        }

        let mut batch = Vec::new();
        while batch.len() < self.config.max_batch_messages {
            let Some(item) = self.dirty_order.pop_first() else {
                break;
            };
            if let Some(entry) = self.pending.remove(&item.1) {
                batch.push(entry.message);
            }
        }

        let bundles = pack_messages_into_bundles(timetag, &batch, self.config.max_bundle_bytes)?;
        self.last_flush_us = Some(now_us);
        self.metrics.flushed_messages += batch.len() as u64;
        self.metrics.flushed_bundles += bundles.len() as u64;
        self.update_state();
        Ok(bundles)
    }

    pub fn oldest_pending_age_us(&self, now_us: u64) -> Option<u64> {
        let first = self.dirty_order.first()?;
        self.pending
            .get(&first.1)
            .map(|entry| now_us.saturating_sub(entry.first_seen_us))
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    pub fn backpressure_state(&self) -> BackpressureState {
        self.state
    }

    pub fn metrics(&self) -> &ThrottleMetrics {
        &self.metrics
    }

    fn update_state(&mut self) {
        let len = self.pending.len();
        if len >= self.config.max_pending {
            self.state = BackpressureState::Saturated;
        } else if len >= self.config.high_watermark {
            self.state = BackpressureState::Elevated;
        } else if len <= self.config.low_watermark {
            self.state = BackpressureState::Normal;
        }
    }
}
