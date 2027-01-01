use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_BUNDLE_DEPTH: usize = 8;
const MAX_MATCH_STEPS: usize = 4096;
const BUNDLE_HEADER: [u8; 8] = *b"#bundle\0";
const NTP_IMMEDIATE_RAW: u64 = 1;
const NTP_FRACTION_SCALE: u64 = 1u64 << 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscRouterError {
    EmptyAddress,
    AddressMustStartWithSlash,
    InvalidAddressCharacter { ch: char },
    EmptyAddressSegment,
    UnmatchedPatternBracket,
    EmptyPatternGroup,
    PatternComplexityExceeded,
    InvalidAlignment { len: usize },
    NonZeroPaddingByte { offset: usize },
    UnexpectedEndOfBuffer,
    TrailingBytes { remaining: usize },
    MissingTypeTagComma,
    UnsupportedTypeTag { tag: char },
    InvalidUtf8String,
    EmbeddedNullInString,
    NonFiniteFloat,
    InvalidBundleHeader,
    BundleDepthExceeded { max_depth: usize },
    InvalidTimetagZero,
    NestedTimetagBeforeParent,
    InvalidElementSize { size: usize },
    SchedulerCapacityExceeded { max_capacity: usize },
    ClockRegression,
    DuplicateRouteId { route_id: String },
    RouteNotFound { route_id: String },
    InvalidRouteConfig { detail: String },
    ClientNotRegistered { client_id: String },
    DuplicateClientId { client_id: String },
}

impl fmt::Display for OscRouterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAddress => write!(f, "OSC 地址不能为空"),
            Self::AddressMustStartWithSlash => write!(f, "OSC 地址必须以斜杠开头"),
            Self::InvalidAddressCharacter { ch } => write!(f, "OSC 地址包含非法字符：{ch}"),
            Self::EmptyAddressSegment => write!(f, "OSC 地址不能包含空路径段"),
            Self::UnmatchedPatternBracket => {
                write!(f, "OSC 地址模式中的方括号或花括号未正确闭合")
            }
            Self::EmptyPatternGroup => write!(f, "OSC 地址模式中的字符类或选项组不能为空"),
            Self::PatternComplexityExceeded => write!(f, "OSC 地址模式匹配步数超出安全上限"),
            Self::InvalidAlignment { len } => {
                write!(f, "OSC 报文长度未按四字节对齐：{len}")
            }
            Self::NonZeroPaddingByte { offset } => {
                write!(f, "OSC 报文填充区在偏移 {offset} 处存在非零字节")
            }
            Self::UnexpectedEndOfBuffer => write!(f, "OSC 报文数据提前结束，无法完成解码"),
            Self::TrailingBytes { remaining } => {
                write!(f, "OSC 报文末尾存在未消费的多余字节：{remaining}")
            }
            Self::MissingTypeTagComma => write!(f, "OSC 类型标签字符串必须以逗号开头"),
            Self::UnsupportedTypeTag { tag } => write!(f, "不支持的 OSC 参数类型标签：{tag}"),
            Self::InvalidUtf8String => write!(f, "OSC 字符串包含无效的 UTF-8 编码"),
            Self::EmbeddedNullInString => write!(f, "OSC 字符串内部不允许包含空字节"),
            Self::NonFiniteFloat => write!(f, "OSC 浮点参数不能为非有限数值"),
            Self::InvalidBundleHeader => write!(f, "OSC 捆绑包头标识无效"),
            Self::BundleDepthExceeded { max_depth } => {
                write!(f, "OSC 捆绑包嵌套深度超过上限：{max_depth}")
            }
            Self::InvalidTimetagZero => write!(f, "NTP 时间戳不能为零"),
            Self::NestedTimetagBeforeParent => {
                write!(f, "嵌套子捆绑包的时间戳不能早于父捆绑包")
            }
            Self::InvalidElementSize { size } => write!(f, "OSC 捆绑包元素长度非法：{size}"),
            Self::SchedulerCapacityExceeded { max_capacity } => {
                write!(f, "调度队列已达容量上限：{max_capacity}")
            }
            Self::ClockRegression => write!(f, "调度器时钟不允许回退"),
            Self::DuplicateRouteId { route_id } => write!(f, "路由标识重复：{route_id}"),
            Self::RouteNotFound { route_id } => write!(f, "未找到指定路由：{route_id}"),
            Self::InvalidRouteConfig { detail } => write!(f, "路由配置无效：{detail}"),
            Self::ClientNotRegistered { client_id } => {
                write!(f, "未注册的目标客户端：{client_id}")
            }
            Self::DuplicateClientId { client_id } => write!(f, "客户端标识重复：{client_id}"),
        }
    }
}

impl std::error::Error for OscRouterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OscTypeTag {
    Int32,
    Float32,
    OscString,
    Blob,
    True,
    False,
    Nil,
    Impulse,
}

impl OscTypeTag {
    pub fn to_char(self) -> char {
        match self {
            Self::Int32 => 'i',
            Self::Float32 => 'f',
            Self::OscString => 's',
            Self::Blob => 'b',
            Self::True => 'T',
            Self::False => 'F',
            Self::Nil => 'N',
            Self::Impulse => 'I',
        }
    }

    pub fn from_char(tag: char) -> Result<Self, OscRouterError> {
        match tag {
            'i' => Ok(Self::Int32),
            'f' => Ok(Self::Float32),
            's' => Ok(Self::OscString),
            'b' => Ok(Self::Blob),
            'T' => Ok(Self::True),
            'F' => Ok(Self::False),
            'N' => Ok(Self::Nil),
            'I' => Ok(Self::Impulse),
            other => Err(OscRouterError::UnsupportedTypeTag { tag: other }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscArg {
    Int32(i32),
    Float32(f32),
    OscString(String),
    Blob(Vec<u8>),
    True,
    False,
    Nil,
    Impulse,
}

impl OscArg {
    pub fn type_tag(&self) -> OscTypeTag {
        match self {
            Self::Int32(_) => OscTypeTag::Int32,
            Self::Float32(_) => OscTypeTag::Float32,
            Self::OscString(_) => OscTypeTag::OscString,
            Self::Blob(_) => OscTypeTag::Blob,
            Self::True => OscTypeTag::True,
            Self::False => OscTypeTag::False,
            Self::Nil => OscTypeTag::Nil,
            Self::Impulse => OscTypeTag::Impulse,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscMessage {
    pub address: String,
    pub args: Vec<OscArg>,
}

impl OscMessage {
    pub fn new(address: impl Into<String>, args: Vec<OscArg>) -> Result<Self, OscRouterError> {
        let address = address.into();
        validate_osc_address(&address)?;
        for arg in &args {
            validate_osc_arg(arg)?;
        }
        Ok(Self { address, args })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NtpTimetag(u64);

impl NtpTimetag {
    pub fn immediate() -> Self {
        Self(NTP_IMMEDIATE_RAW)
    }

    pub fn from_raw(raw: u64) -> Result<Self, OscRouterError> {
        if raw == 0 {
            return Err(OscRouterError::InvalidTimetagZero);
        }
        Ok(Self(raw))
    }

    pub fn from_seconds_and_fraction(seconds: u32, fraction: u32) -> Result<Self, OscRouterError> {
        let raw = ((seconds as u64) << 32) | (fraction as u64);
        Self::from_raw(raw)
    }

    pub fn from_millis(millis: u64) -> Result<Self, OscRouterError> {
        if millis == 0 {
            return Err(OscRouterError::InvalidTimetagZero);
        }
        let secs = millis / 1000;
        if secs > u32::MAX as u64 {
            return Err(OscRouterError::InvalidRouteConfig {
                detail: String::from("毫秒时间戳超出 NTP 32 位整秒范围"),
            });
        }
        let rem_ms = millis % 1000;
        let frac = (rem_ms * NTP_FRACTION_SCALE) / 1000;
        Self::from_seconds_and_fraction(secs as u32, frac as u32)
    }

    pub fn raw(self) -> u64 {
        self.0
    }

    pub fn seconds(self) -> u32 {
        (self.0 >> 32) as u32
    }

    pub fn fraction(self) -> u32 {
        (self.0 & 0xFFFF_FFFF) as u32
    }

    pub fn is_immediate(self) -> bool {
        self.0 == NTP_IMMEDIATE_RAW
    }

    pub fn to_millis(self) -> u64 {
        if self.is_immediate() {
            return 0;
        }
        let secs_ms = (self.seconds() as u64) * 1000;
        let frac_ms = ((self.fraction() as u64) * 1000) / NTP_FRACTION_SCALE;
        secs_ms + frac_ms
    }

    pub fn saturating_diff(self, earlier: Self) -> u64 {
        self.0.saturating_sub(earlier.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscBundle {
    pub timetag: NtpTimetag,
    pub elements: Vec<OscPacket>,
}

impl OscBundle {
    pub fn new(timetag: NtpTimetag, elements: Vec<OscPacket>) -> Result<Self, OscRouterError> {
        let bundle = Self { timetag, elements };
        validate_bundle_tree(&bundle, 1)?;
        Ok(bundle)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscPacket {
    Message(OscMessage),
    Bundle(OscBundle),
}

pub fn pad4_len(len: usize) -> usize {
    (len + 3) & !3
}

pub fn validate_osc_address(address: &str) -> Result<(), OscRouterError> {
    if address.is_empty() {
        return Err(OscRouterError::EmptyAddress);
    }
    if !address.starts_with('/') {
        return Err(OscRouterError::AddressMustStartWithSlash);
    }
    let mut prev_slash = false;
    for ch in address.chars() {
        if ch == '/' {
            if prev_slash {
                return Err(OscRouterError::EmptyAddressSegment);
            }
            prev_slash = true;
            continue;
        }
        prev_slash = false;
        if ch.is_ascii_control()
            || ch == ' '
            || matches!(ch, '#' | '*' | ',' | '?' | '[' | ']' | '{' | '}')
        {
            return Err(OscRouterError::InvalidAddressCharacter { ch });
        }
    }
    if address.len() > 1 && address.ends_with('/') {
        return Err(OscRouterError::EmptyAddressSegment);
    }
    Ok(())
}

pub fn validate_osc_pattern(pattern: &str) -> Result<(), OscRouterError> {
    if pattern.is_empty() {
        return Err(OscRouterError::EmptyAddress);
    }
    if !pattern.starts_with('/') {
        return Err(OscRouterError::AddressMustStartWithSlash);
    }
    if pattern.len() > 1 && pattern.ends_with('/') {
        return Err(OscRouterError::EmptyAddressSegment);
    }
    let mut prev_slash = false;
    let mut in_bracket = false;
    let mut bracket_len = 0usize;
    let mut in_brace = false;
    let mut brace_item_len = 0usize;

    for ch in pattern.chars() {
        if ch.is_ascii_control() || ch == ' ' || ch == '#' {
            return Err(OscRouterError::InvalidAddressCharacter { ch });
        }
        if ch == '/' {
            if in_bracket || in_brace {
                return Err(OscRouterError::UnmatchedPatternBracket);
            }
            if prev_slash {
                return Err(OscRouterError::EmptyAddressSegment);
            }
            prev_slash = true;
            continue;
        }
        prev_slash = false;

        match ch {
            '[' => {
                if in_bracket || in_brace {
                    return Err(OscRouterError::UnmatchedPatternBracket);
                }
                in_bracket = true;
                bracket_len = 0;
            }
            ']' => {
                if !in_bracket {
                    return Err(OscRouterError::UnmatchedPatternBracket);
                }
                if bracket_len == 0 {
                    return Err(OscRouterError::EmptyPatternGroup);
                }
                in_bracket = false;
            }
            '{' => {
                if in_brace || in_bracket {
                    return Err(OscRouterError::UnmatchedPatternBracket);
                }
                in_brace = true;
                brace_item_len = 0;
            }
            '}' => {
                if !in_brace {
                    return Err(OscRouterError::UnmatchedPatternBracket);
                }
                if brace_item_len == 0 {
                    return Err(OscRouterError::EmptyPatternGroup);
                }
                in_brace = false;
            }
            ',' => {
                if in_brace {
                    if brace_item_len == 0 {
                        return Err(OscRouterError::EmptyPatternGroup);
                    }
                    brace_item_len = 0;
                } else if !in_bracket {
                    return Err(OscRouterError::InvalidAddressCharacter { ch });
                } else {
                    bracket_len += 1;
                }
            }
            _ => {
                if in_bracket {
                    if !(bracket_len == 0 && ch == '!') {
                        bracket_len += 1;
                    }
                } else if in_brace {
                    brace_item_len += 1;
                }
            }
        }
    }

    if in_bracket || in_brace {
        return Err(OscRouterError::UnmatchedPatternBracket);
    }
    Ok(())
}

pub fn osc_address_matches(pattern: &str, address: &str) -> Result<bool, OscRouterError> {
    validate_osc_pattern(pattern)?;
    validate_osc_address(address)?;
    let pat_segs: Vec<&str> = pattern[1..].split('/').collect();
    let addr_segs: Vec<&str> = address[1..].split('/').collect();
    if pat_segs.len() != addr_segs.len() {
        return Ok(false);
    }
    let mut steps = 0usize;
    for (p_seg, a_seg) in pat_segs.iter().zip(addr_segs.iter()) {
        let p_chars: Vec<char> = p_seg.chars().collect();
        let a_chars: Vec<char> = a_seg.chars().collect();
        if !match_segment(&p_chars, &a_chars, &mut steps)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn match_segment(pat: &[char], txt: &[char], steps: &mut usize) -> Result<bool, OscRouterError> {
    *steps += 1;
    if *steps > MAX_MATCH_STEPS {
        return Err(OscRouterError::PatternComplexityExceeded);
    }
    if pat.is_empty() {
        return Ok(txt.is_empty());
    }
    match pat[0] {
        '*' => {
            let mut next_pat = 1;
            while next_pat < pat.len() && pat[next_pat] == '*' {
                next_pat += 1;
            }
            if match_segment(&pat[next_pat..], txt, steps)? {
                return Ok(true);
            }
            if !txt.is_empty() {
                return match_segment(&pat[next_pat - 1..], &txt[1..], steps);
            }
            Ok(false)
        }
        '?' => {
            if txt.is_empty() {
                Ok(false)
            } else {
                match_segment(&pat[1..], &txt[1..], steps)
            }
        }
        '[' => {
            if txt.is_empty() {
                return Ok(false);
            }
            let close_idx = match pat.iter().position(|c| *c == ']') {
                Some(idx) => idx,
                None => return Err(OscRouterError::UnmatchedPatternBracket),
            };
            let class_slice = &pat[1..close_idx];
            if match_char_class(class_slice, txt[0])? {
                match_segment(&pat[close_idx + 1..], &txt[1..], steps)
            } else {
                Ok(false)
            }
        }
        '{' => {
            let close_idx = match pat.iter().position(|c| *c == '}') {
                Some(idx) => idx,
                None => return Err(OscRouterError::UnmatchedPatternBracket),
            };
            let group_slice = &pat[1..close_idx];
            let rest_pat = &pat[close_idx + 1..];
            let mut start = 0usize;
            for idx in 0..=group_slice.len() {
                if idx == group_slice.len() || group_slice[idx] == ',' {
                    let alt = &group_slice[start..idx];
                    if txt.len() >= alt.len()
                        && &txt[..alt.len()] == alt
                        && match_segment(rest_pat, &txt[alt.len()..], steps)?
                    {
                        return Ok(true);
                    }
                    start = idx + 1;
                }
            }
            Ok(false)
        }
        literal => {
            if txt.is_empty() || txt[0] != literal {
                Ok(false)
            } else {
                match_segment(&pat[1..], &txt[1..], steps)
            }
        }
    }
}

fn match_char_class(class_chars: &[char], target: char) -> Result<bool, OscRouterError> {
    if class_chars.is_empty() {
        return Err(OscRouterError::EmptyPatternGroup);
    }
    let (negated, items) = if class_chars[0] == '!' {
        (true, &class_chars[1..])
    } else {
        (false, class_chars)
    };
    if items.is_empty() {
        return Err(OscRouterError::EmptyPatternGroup);
    }
    let mut matched = false;
    let mut idx = 0usize;
    while idx < items.len() {
        if idx + 2 < items.len() && items[idx + 1] == '-' {
            let lo = items[idx];
            let hi = items[idx + 2];
            if lo <= target && target <= hi {
                matched = true;
                break;
            }
            idx += 3;
        } else {
            if items[idx] == target {
                matched = true;
                break;
            }
            idx += 1;
        }
    }
    Ok(if negated { !matched } else { matched })
}

fn validate_osc_arg(arg: &OscArg) -> Result<(), OscRouterError> {
    match arg {
        OscArg::Float32(v) => {
            if !v.is_finite() {
                return Err(OscRouterError::NonFiniteFloat);
            }
            Ok(())
        }
        OscArg::OscString(s) => {
            if s.as_bytes().contains(&0) {
                return Err(OscRouterError::EmbeddedNullInString);
            }
            Ok(())
        }
        OscArg::Int32(_)
        | OscArg::Blob(_)
        | OscArg::True
        | OscArg::False
        | OscArg::Nil
        | OscArg::Impulse => Ok(()),
    }
}

fn validate_bundle_tree(bundle: &OscBundle, depth: usize) -> Result<(), OscRouterError> {
    if depth > MAX_BUNDLE_DEPTH {
        return Err(OscRouterError::BundleDepthExceeded {
            max_depth: MAX_BUNDLE_DEPTH,
        });
    }
    for elem in &bundle.elements {
        match elem {
            OscPacket::Message(msg) => {
                validate_osc_address(&msg.address)?;
                for arg in &msg.args {
                    validate_osc_arg(arg)?;
                }
            }
            OscPacket::Bundle(child) => {
                if !bundle.timetag.is_immediate()
                    && !child.timetag.is_immediate()
                    && child.timetag.raw() < bundle.timetag.raw()
                {
                    return Err(OscRouterError::NestedTimetagBeforeParent);
                }
                validate_bundle_tree(child, depth + 1)?;
            }
        }
    }
    Ok(())
}

fn write_osc_string(buf: &mut Vec<u8>, text: &str) -> Result<(), OscRouterError> {
    let bytes = text.as_bytes();
    if bytes.contains(&0) {
        return Err(OscRouterError::EmbeddedNullInString);
    }
    buf.extend_from_slice(bytes);
    buf.push(0);
    let pad = pad4_len(buf.len()) - buf.len();
    buf.resize(buf.len() + pad, 0);
    Ok(())
}

fn read_osc_string(data: &[u8], cursor: &mut usize) -> Result<String, OscRouterError> {
    if *cursor >= data.len() {
        return Err(OscRouterError::UnexpectedEndOfBuffer);
    }
    let slice = &data[*cursor..];
    let nul_pos = match slice.iter().position(|b| *b == 0) {
        Some(pos) => pos,
        None => return Err(OscRouterError::UnexpectedEndOfBuffer),
    };
    let text = match std::str::from_utf8(&slice[..nul_pos]) {
        Ok(s) => s.to_owned(),
        Err(_) => return Err(OscRouterError::InvalidUtf8String),
    };
    let consumed = pad4_len(nul_pos + 1);
    if *cursor + consumed > data.len() {
        return Err(OscRouterError::UnexpectedEndOfBuffer);
    }
    for pad_idx in (nul_pos + 1)..consumed {
        if slice[pad_idx] != 0 {
            return Err(OscRouterError::NonZeroPaddingByte {
                offset: *cursor + pad_idx,
            });
        }
    }
    *cursor += consumed;
    Ok(text)
}

pub fn encode_osc_message(msg: &OscMessage) -> Result<Vec<u8>, OscRouterError> {
    validate_osc_address(&msg.address)?;
    for arg in &msg.args {
        validate_osc_arg(arg)?;
    }
    let mut out = Vec::new();
    write_osc_string(&mut out, &msg.address)?;
    let mut tags = String::with_capacity(1 + msg.args.len());
    tags.push(',');
    for arg in &msg.args {
        tags.push(arg.type_tag().to_char());
    }
    write_osc_string(&mut out, &tags)?;
    for arg in &msg.args {
        match arg {
            OscArg::Int32(v) => out.extend_from_slice(&v.to_be_bytes()),
            OscArg::Float32(v) => out.extend_from_slice(&v.to_be_bytes()),
            OscArg::OscString(s) => write_osc_string(&mut out, s)?,
            OscArg::Blob(bytes) => {
                let len_i32 = match i32::try_from(bytes.len()) {
                    Ok(n) => n,
                    Err(_) => {
                        return Err(OscRouterError::InvalidElementSize { size: bytes.len() });
                    }
                };
                out.extend_from_slice(&len_i32.to_be_bytes());
                out.extend_from_slice(bytes);
                let pad = pad4_len(bytes.len()) - bytes.len();
                out.resize(out.len() + pad, 0);
            }
            OscArg::True | OscArg::False | OscArg::Nil | OscArg::Impulse => {}
        }
    }
    Ok(out)
}

pub fn decode_osc_message(data: &[u8]) -> Result<OscMessage, OscRouterError> {
    if data.is_empty() || data.len() % 4 != 0 {
        return Err(OscRouterError::InvalidAlignment { len: data.len() });
    }
    let mut cursor = 0usize;
    let address = read_osc_string(data, &mut cursor)?;
    validate_osc_address(&address)?;
    let tag_str = read_osc_string(data, &mut cursor)?;
    let mut tag_chars = tag_str.chars();
    if tag_chars.next() != Some(',') {
        return Err(OscRouterError::MissingTypeTagComma);
    }
    let mut args = Vec::new();
    for ch in tag_chars {
        let tag = OscTypeTag::from_char(ch)?;
        match tag {
            OscTypeTag::Int32 => {
                if cursor + 4 > data.len() {
                    return Err(OscRouterError::UnexpectedEndOfBuffer);
                }
                let bytes = [
                    data[cursor],
                    data[cursor + 1],
                    data[cursor + 2],
                    data[cursor + 3],
                ];
                cursor += 4;
                args.push(OscArg::Int32(i32::from_be_bytes(bytes)));
            }
            OscTypeTag::Float32 => {
                if cursor + 4 > data.len() {
                    return Err(OscRouterError::UnexpectedEndOfBuffer);
                }
                let bytes = [
                    data[cursor],
                    data[cursor + 1],
                    data[cursor + 2],
                    data[cursor + 3],
                ];
                cursor += 4;
                let value = f32::from_be_bytes(bytes);
                if !value.is_finite() {
                    return Err(OscRouterError::NonFiniteFloat);
                }
                args.push(OscArg::Float32(value));
            }
            OscTypeTag::OscString => {
                let text = read_osc_string(data, &mut cursor)?;
                args.push(OscArg::OscString(text));
            }
            OscTypeTag::Blob => {
                if cursor + 4 > data.len() {
                    return Err(OscRouterError::UnexpectedEndOfBuffer);
                }
                let len_bytes = [
                    data[cursor],
                    data[cursor + 1],
                    data[cursor + 2],
                    data[cursor + 3],
                ];
                cursor += 4;
                let blob_len_i32 = i32::from_be_bytes(len_bytes);
                if blob_len_i32 < 0 {
                    return Err(OscRouterError::InvalidElementSize { size: 0 });
                }
                let blob_len = blob_len_i32 as usize;
                let padded_len = pad4_len(blob_len);
                if cursor + padded_len > data.len() {
                    return Err(OscRouterError::UnexpectedEndOfBuffer);
                }
                let blob = data[cursor..cursor + blob_len].to_vec();
                for pad_idx in blob_len..padded_len {
                    if data[cursor + pad_idx] != 0 {
                        return Err(OscRouterError::NonZeroPaddingByte {
                            offset: cursor + pad_idx,
                        });
                    }
                }
                cursor += padded_len;
                args.push(OscArg::Blob(blob));
            }
            OscTypeTag::True => args.push(OscArg::True),
            OscTypeTag::False => args.push(OscArg::False),
            OscTypeTag::Nil => args.push(OscArg::Nil),
            OscTypeTag::Impulse => args.push(OscArg::Impulse),
        }
    }
    if cursor != data.len() {
        return Err(OscRouterError::TrailingBytes {
            remaining: data.len() - cursor,
        });
    }
    Ok(OscMessage { address, args })
}

pub fn encode_osc_packet(packet: &OscPacket) -> Result<Vec<u8>, OscRouterError> {
    encode_packet_with_depth(packet, 1)
}

fn encode_packet_with_depth(packet: &OscPacket, depth: usize) -> Result<Vec<u8>, OscRouterError> {
    match packet {
        OscPacket::Message(msg) => encode_osc_message(msg),
        OscPacket::Bundle(bundle) => {
            validate_bundle_tree(bundle, depth)?;
            let mut out = Vec::new();
            out.extend_from_slice(&BUNDLE_HEADER);
            out.extend_from_slice(&bundle.timetag.raw().to_be_bytes());
            for elem in &bundle.elements {
                let encoded = encode_packet_with_depth(elem, depth + 1)?;
                let elem_len = match i32::try_from(encoded.len()) {
                    Ok(n) => n,
                    Err(_) => {
                        return Err(OscRouterError::InvalidElementSize {
                            size: encoded.len(),
                        });
                    }
                };
                out.extend_from_slice(&elem_len.to_be_bytes());
                out.extend_from_slice(&encoded);
            }
            Ok(out)
        }
    }
}

pub fn decode_osc_packet(data: &[u8]) -> Result<OscPacket, OscRouterError> {
    decode_packet_with_depth(data, 1)
}

fn decode_packet_with_depth(data: &[u8], depth: usize) -> Result<OscPacket, OscRouterError> {
    if data.is_empty() || data.len() % 4 != 0 {
        return Err(OscRouterError::InvalidAlignment { len: data.len() });
    }
    if data.starts_with(b"#bundle") {
        if depth > MAX_BUNDLE_DEPTH {
            return Err(OscRouterError::BundleDepthExceeded {
                max_depth: MAX_BUNDLE_DEPTH,
            });
        }
        if data.len() < 16 || data[..8] != BUNDLE_HEADER {
            return Err(OscRouterError::InvalidBundleHeader);
        }
        let tt_bytes = [
            data[8], data[9], data[10], data[11], data[12], data[13], data[14], data[15],
        ];
        let timetag = NtpTimetag::from_raw(u64::from_be_bytes(tt_bytes))?;
        let mut cursor = 16usize;
        let mut elements = Vec::new();
        while cursor < data.len() {
            if cursor + 4 > data.len() {
                return Err(OscRouterError::UnexpectedEndOfBuffer);
            }
            let size_bytes = [
                data[cursor],
                data[cursor + 1],
                data[cursor + 2],
                data[cursor + 3],
            ];
            cursor += 4;
            let elem_size_i32 = i32::from_be_bytes(size_bytes);
            if elem_size_i32 <= 0 || elem_size_i32 % 4 != 0 {
                return Err(OscRouterError::InvalidElementSize {
                    size: elem_size_i32.max(0) as usize,
                });
            }
            let elem_size = elem_size_i32 as usize;
            if cursor + elem_size > data.len() {
                return Err(OscRouterError::UnexpectedEndOfBuffer);
            }
            let elem_slice = &data[cursor..cursor + elem_size];
            cursor += elem_size;
            let packet = decode_packet_with_depth(elem_slice, depth + 1)?;
            if let OscPacket::Bundle(ref child) = packet
                && !timetag.is_immediate()
                && !child.timetag.is_immediate()
                && child.timetag.raw() < timetag.raw()
            {
                return Err(OscRouterError::NestedTimetagBeforeParent);
            }
            elements.push(packet);
        }
        Ok(OscPacket::Bundle(OscBundle { timetag, elements }))
    } else {
        Ok(OscPacket::Message(decode_osc_message(data)?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchedulerPolicy {
    pub max_pending_messages: usize,
    pub max_late_tolerance_ticks: u64,
}

impl SchedulerPolicy {
    pub fn standard() -> Self {
        Self {
            max_pending_messages: 512,
            max_late_tolerance_ticks: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledMessage {
    pub sequence_id: u64,
    pub source_client: String,
    pub scheduled_timetag: NtpTimetag,
    pub message: OscMessage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IngestReport {
    pub executed_immediately: usize,
    pub queued_for_future: usize,
    pub dropped_expired: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SchedulerStats {
    pub total_ingested: usize,
    pub total_dispatched: usize,
    pub total_dropped_expired: usize,
    pub current_pending: usize,
}

#[derive(Debug, Clone)]
pub struct OscBundleScheduler {
    policy: SchedulerPolicy,
    current_time: NtpTimetag,
    next_sequence_id: u64,
    pending: BTreeMap<(u64, u64), ScheduledMessage>,
    immediate_ready: Vec<ScheduledMessage>,
    stats: SchedulerStats,
}

impl OscBundleScheduler {
    pub fn new(initial_time: NtpTimetag, policy: SchedulerPolicy) -> Result<Self, OscRouterError> {
        if policy.max_pending_messages == 0 {
            return Err(OscRouterError::InvalidRouteConfig {
                detail: String::from("调度队列容量上限必须大于零"),
            });
        }
        Ok(Self {
            policy,
            current_time: initial_time,
            next_sequence_id: 1,
            pending: BTreeMap::new(),
            immediate_ready: Vec::new(),
            stats: SchedulerStats::default(),
        })
    }

    pub fn current_time(&self) -> NtpTimetag {
        self.current_time
    }

    pub fn stats(&self) -> SchedulerStats {
        let mut s = self.stats;
        s.current_pending = self.pending.len() + self.immediate_ready.len();
        s
    }

    pub fn ingest_packet(
        &mut self,
        source_client: &str,
        packet: OscPacket,
        now: NtpTimetag,
    ) -> Result<IngestReport, OscRouterError> {
        if !now.is_immediate()
            && !self.current_time.is_immediate()
            && now.raw() < self.current_time.raw()
        {
            return Err(OscRouterError::ClockRegression);
        }
        self.current_time = now;
        let mut report = IngestReport::default();
        self.ingest_recursive(
            source_client,
            packet,
            NtpTimetag::immediate(),
            now,
            &mut report,
        )?;
        Ok(report)
    }

    fn ingest_recursive(
        &mut self,
        source_client: &str,
        packet: OscPacket,
        inherited_timetag: NtpTimetag,
        now: NtpTimetag,
        report: &mut IngestReport,
    ) -> Result<(), OscRouterError> {
        match packet {
            OscPacket::Message(message) => {
                self.stats.total_ingested += 1;
                if inherited_timetag.is_immediate() {
                    let item = self.make_scheduled(source_client, inherited_timetag, message);
                    self.immediate_ready.push(item);
                    report.executed_immediately += 1;
                    return Ok(());
                }
                if !now.is_immediate() && inherited_timetag.raw() < now.raw() {
                    let lateness = now.saturating_diff(inherited_timetag);
                    if lateness > self.policy.max_late_tolerance_ticks {
                        self.stats.total_dropped_expired += 1;
                        report.dropped_expired += 1;
                        return Ok(());
                    }
                    let item = self.make_scheduled(source_client, inherited_timetag, message);
                    self.immediate_ready.push(item);
                    report.executed_immediately += 1;
                    return Ok(());
                }
                if !now.is_immediate() && inherited_timetag.raw() == now.raw() {
                    let item = self.make_scheduled(source_client, inherited_timetag, message);
                    self.immediate_ready.push(item);
                    report.executed_immediately += 1;
                    return Ok(());
                }
                if self.pending.len() >= self.policy.max_pending_messages {
                    return Err(OscRouterError::SchedulerCapacityExceeded {
                        max_capacity: self.policy.max_pending_messages,
                    });
                }
                let item = self.make_scheduled(source_client, inherited_timetag, message);
                let key = (inherited_timetag.raw(), item.sequence_id);
                self.pending.insert(key, item);
                report.queued_for_future += 1;
                Ok(())
            }
            OscPacket::Bundle(bundle) => {
                validate_bundle_tree(&bundle, 1)?;
                let effective = if bundle.timetag.is_immediate() {
                    inherited_timetag
                } else {
                    bundle.timetag
                };
                for elem in bundle.elements {
                    self.ingest_recursive(source_client, elem, effective, now, report)?;
                }
                Ok(())
            }
        }
    }

    fn make_scheduled(
        &mut self,
        source_client: &str,
        timetag: NtpTimetag,
        message: OscMessage,
    ) -> ScheduledMessage {
        let seq = self.next_sequence_id;
        self.next_sequence_id += 1;
        ScheduledMessage {
            sequence_id: seq,
            source_client: source_client.to_owned(),
            scheduled_timetag: timetag,
            message,
        }
    }

    pub fn advance_and_drain(
        &mut self,
        now: NtpTimetag,
    ) -> Result<Vec<ScheduledMessage>, OscRouterError> {
        if !now.is_immediate()
            && !self.current_time.is_immediate()
            && now.raw() < self.current_time.raw()
        {
            return Err(OscRouterError::ClockRegression);
        }
        self.current_time = now;
        let mut out = Vec::new();
        out.append(&mut self.immediate_ready);

        if !now.is_immediate() {
            let due_keys: Vec<(u64, u64)> = self
                .pending
                .keys()
                .copied()
                .take_while(|(tt, _)| *tt <= now.raw())
                .collect();
            for key in due_keys {
                if let Some(item) = self.pending.remove(&key) {
                    out.push(item);
                }
            }
        }
        self.stats.total_dispatched += out.len();
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteDirection {
    InboundOnly,
    OutboundOnly,
    Bidirectional,
}

impl RouteDirection {
    pub fn allows_inbound(self) -> bool {
        matches!(self, Self::InboundOnly | Self::Bidirectional)
    }

    pub fn allows_outbound(self) -> bool {
        matches!(self, Self::OutboundOnly | Self::Bidirectional)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackRouteRule {
    pub route_id: String,
    pub address_pattern: String,
    pub parameter_id: String,
    pub direction: RouteDirection,
    pub deadband: f64,
    pub min_interval_ticks: u64,
    pub suppress_source_echo: bool,
    pub clamp_range: Option<(f64, f64)>,
}

impl FeedbackRouteRule {
    pub fn validate(&self) -> Result<(), OscRouterError> {
        if self.route_id.trim().is_empty() {
            return Err(OscRouterError::InvalidRouteConfig {
                detail: String::from("路由标识不能为空"),
            });
        }
        if self.parameter_id.trim().is_empty() {
            return Err(OscRouterError::InvalidRouteConfig {
                detail: String::from("参数标识不能为空"),
            });
        }
        validate_osc_pattern(&self.address_pattern)?;
        if !self.deadband.is_finite() || self.deadband < 0.0 {
            return Err(OscRouterError::InvalidRouteConfig {
                detail: String::from("死区阈值必须为非负有限数值"),
            });
        }
        if let Some((min_v, max_v)) = self.clamp_range {
            if !min_v.is_finite() || !max_v.is_finite() || min_v > max_v {
                return Err(OscRouterError::InvalidRouteConfig {
                    detail: String::from("钳位区间上下界必须有限且下界不大于上界"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedbackRouterConfig {
    pub echo_suppression_ticks: u64,
    pub max_messages_per_bundle: usize,
}

impl FeedbackRouterConfig {
    pub fn standard() -> Self {
        Self {
            echo_suppression_ticks: 50,
            max_messages_per_bundle: 64,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterUpdateEvent {
    pub route_id: String,
    pub parameter_id: String,
    pub source_client: String,
    pub address: String,
    pub value: OscArg,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClientFeedbackBatch {
    pub client_id: String,
    pub bundles: Vec<OscBundle>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RouterStats {
    pub inbound_routed: usize,
    pub inbound_unmatched: usize,
    pub suppressed_source_echoes: usize,
    pub suppressed_deadband: usize,
    pub throttled_deferred: usize,
    pub coalesced_overwrites: usize,
    pub outbound_messages_flushed: usize,
    pub outbound_bundles_flushed: usize,
}

#[derive(Debug, Clone)]
struct ClientEndpoint {
    subscribed_routes: BTreeSet<String>,
    last_sent: BTreeMap<String, SentRecord>,
    pending_diff: BTreeMap<String, PendingEntry>,
}

#[derive(Debug, Clone)]
struct SentRecord {
    value: OscArg,
    sent_tick: u64,
}

#[derive(Debug, Clone)]
struct PendingEntry {
    address: String,
    value: OscArg,
    min_interval_ticks: u64,
}

#[derive(Debug, Clone)]
struct InboundOrigin {
    client_id: String,
    value: OscArg,
    tick: u64,
}

#[derive(Debug, Clone)]
pub struct OscFeedbackRouter {
    config: FeedbackRouterConfig,
    routes: BTreeMap<String, FeedbackRouteRule>,
    clients: BTreeMap<String, ClientEndpoint>,
    last_inbound_origin: BTreeMap<String, InboundOrigin>,
    stats: RouterStats,
}

impl OscFeedbackRouter {
    pub fn new(config: FeedbackRouterConfig) -> Result<Self, OscRouterError> {
        if config.max_messages_per_bundle == 0 {
            return Err(OscRouterError::InvalidRouteConfig {
                detail: String::from("单个反馈捆绑包的消息上限必须大于零"),
            });
        }
        Ok(Self {
            config,
            routes: BTreeMap::new(),
            clients: BTreeMap::new(),
            last_inbound_origin: BTreeMap::new(),
            stats: RouterStats::default(),
        })
    }

    pub fn stats(&self) -> RouterStats {
        self.stats
    }

    pub fn register_route(&mut self, rule: FeedbackRouteRule) -> Result<(), OscRouterError> {
        rule.validate()?;
        if self.routes.contains_key(&rule.route_id) {
            return Err(OscRouterError::DuplicateRouteId {
                route_id: rule.route_id,
            });
        }
        self.routes.insert(rule.route_id.clone(), rule);
        Ok(())
    }

    pub fn register_client(
        &mut self,
        client_id: impl Into<String>,
        subscribed_routes: BTreeSet<String>,
    ) -> Result<(), OscRouterError> {
        let client_id = client_id.into();
        if client_id.trim().is_empty() {
            return Err(OscRouterError::InvalidRouteConfig {
                detail: String::from("客户端标识不能为空"),
            });
        }
        if self.clients.contains_key(&client_id) {
            return Err(OscRouterError::DuplicateClientId { client_id });
        }
        for route_id in &subscribed_routes {
            if !self.routes.contains_key(route_id) {
                return Err(OscRouterError::RouteNotFound {
                    route_id: route_id.clone(),
                });
            }
        }
        self.clients.insert(
            client_id,
            ClientEndpoint {
                subscribed_routes,
                last_sent: BTreeMap::new(),
                pending_diff: BTreeMap::new(),
            },
        );
        Ok(())
    }

    pub fn route_inbound(
        &mut self,
        source_client: &str,
        message: &OscMessage,
        now_tick: u64,
    ) -> Result<Vec<ParameterUpdateEvent>, OscRouterError> {
        if !self.clients.contains_key(source_client) {
            return Err(OscRouterError::ClientNotRegistered {
                client_id: source_client.to_owned(),
            });
        }
        validate_osc_address(&message.address)?;
        let raw_arg = match message.args.first() {
            Some(arg) => {
                validate_osc_arg(arg)?;
                arg.clone()
            }
            None => OscArg::Impulse,
        };

        let mut events = Vec::new();
        let mut matched_any = false;
        let matching_routes: Vec<FeedbackRouteRule> = self
            .routes
            .values()
            .filter(|r| r.direction.allows_inbound())
            .cloned()
            .collect();

        for rule in matching_routes {
            if !osc_address_matches(&rule.address_pattern, &message.address)? {
                continue;
            }
            matched_any = true;
            let value = apply_clamp(&raw_arg, rule.clamp_range);

            if rule.suppress_source_echo
                && let Some(endpoint) = self.clients.get(source_client)
                && let Some(sent) = endpoint.last_sent.get(&message.address)
                && now_tick.saturating_sub(sent.sent_tick) <= self.config.echo_suppression_ticks
                && values_within_deadband(&sent.value, &value, rule.deadband)
            {
                self.stats.suppressed_source_echoes += 1;
                continue;
            }

            let origin_key = format!("{}::{}", rule.route_id, message.address);
            self.last_inbound_origin.insert(
                origin_key,
                InboundOrigin {
                    client_id: source_client.to_owned(),
                    value: value.clone(),
                    tick: now_tick,
                },
            );
            self.stats.inbound_routed += 1;
            events.push(ParameterUpdateEvent {
                route_id: rule.route_id.clone(),
                parameter_id: rule.parameter_id.clone(),
                source_client: source_client.to_owned(),
                address: message.address.clone(),
                value: value.clone(),
            });

            if rule.direction.allows_outbound() {
                self.enqueue_feedback_internal(
                    &rule,
                    &message.address,
                    value,
                    Some(source_client),
                    now_tick,
                )?;
            }
        }

        if !matched_any {
            self.stats.inbound_unmatched += 1;
        }
        Ok(events)
    }

    pub fn publish_parameter_feedback(
        &mut self,
        route_id: &str,
        concrete_address: &str,
        value: OscArg,
        origin_client: Option<&str>,
        now_tick: u64,
    ) -> Result<(), OscRouterError> {
        validate_osc_address(concrete_address)?;
        validate_osc_arg(&value)?;
        let rule = match self.routes.get(route_id) {
            Some(r) => r.clone(),
            None => {
                return Err(OscRouterError::RouteNotFound {
                    route_id: route_id.to_owned(),
                });
            }
        };
        if !rule.direction.allows_outbound() {
            return Err(OscRouterError::InvalidRouteConfig {
                detail: String::from("该路由仅允许入站，禁止推送出站反馈"),
            });
        }
        if !osc_address_matches(&rule.address_pattern, concrete_address)? {
            return Err(OscRouterError::InvalidRouteConfig {
                detail: String::from("具体反馈地址与路由模式不匹配"),
            });
        }
        let clamped = apply_clamp(&value, rule.clamp_range);
        self.enqueue_feedback_internal(&rule, concrete_address, clamped, origin_client, now_tick)
    }

    fn enqueue_feedback_internal(
        &mut self,
        rule: &FeedbackRouteRule,
        address: &str,
        value: OscArg,
        explicit_origin: Option<&str>,
        now_tick: u64,
    ) -> Result<(), OscRouterError> {
        let origin_key = format!("{}::{}", rule.route_id, address);
        let recent_origin = self.last_inbound_origin.get(&origin_key).cloned();
        let client_ids: Vec<String> = self.clients.keys().cloned().collect();

        for client_id in client_ids {
            let subscribed = match self.clients.get(&client_id) {
                Some(ep) => ep.subscribed_routes.contains(&rule.route_id),
                None => false,
            };
            if !subscribed {
                continue;
            }
            if rule.suppress_source_echo {
                let is_explicit_echo = explicit_origin == Some(client_id.as_str());
                let is_recent_origin_echo = match &recent_origin {
                    Some(origin) => {
                        origin.client_id == client_id
                            && now_tick.saturating_sub(origin.tick)
                                <= self.config.echo_suppression_ticks
                            && values_within_deadband(&origin.value, &value, rule.deadband)
                    }
                    None => false,
                };
                if is_explicit_echo || is_recent_origin_echo {
                    self.stats.suppressed_source_echoes += 1;
                    continue;
                }
            }

            if let Some(endpoint) = self.clients.get_mut(&client_id) {
                if let Some(prev) = endpoint.last_sent.get(address)
                    && values_within_deadband(&prev.value, &value, rule.deadband)
                {
                    self.stats.suppressed_deadband += 1;
                    continue;
                }
                let entry = PendingEntry {
                    address: address.to_owned(),
                    value: value.clone(),
                    min_interval_ticks: rule.min_interval_ticks,
                };
                if endpoint
                    .pending_diff
                    .insert(address.to_owned(), entry)
                    .is_some()
                {
                    self.stats.coalesced_overwrites += 1;
                }
            }
        }
        Ok(())
    }

    pub fn flush_feedback_bundles(
        &mut self,
        timetag: NtpTimetag,
        now_tick: u64,
    ) -> Result<Vec<ClientFeedbackBatch>, OscRouterError> {
        let client_ids: Vec<String> = self.clients.keys().cloned().collect();
        let mut batches = Vec::new();

        for client_id in client_ids {
            let mut ready_messages = Vec::new();
            let mut ready_keys = Vec::new();
            if let Some(endpoint) = self.clients.get(&client_id) {
                for (addr_key, entry) in &endpoint.pending_diff {
                    let throttled = match endpoint.last_sent.get(addr_key) {
                        Some(sent) => {
                            now_tick.saturating_sub(sent.sent_tick) < entry.min_interval_ticks
                        }
                        None => false,
                    };
                    if throttled {
                        self.stats.throttled_deferred += 1;
                        continue;
                    }
                    ready_keys.push(addr_key.clone());
                    ready_messages.push(OscMessage {
                        address: entry.address.clone(),
                        args: vec![entry.value.clone()],
                    });
                }
            }
            if ready_messages.is_empty() {
                continue;
            }
            if let Some(endpoint) = self.clients.get_mut(&client_id) {
                for key in &ready_keys {
                    if let Some(entry) = endpoint.pending_diff.remove(key) {
                        endpoint.last_sent.insert(
                            key.clone(),
                            SentRecord {
                                value: entry.value,
                                sent_tick: now_tick,
                            },
                        );
                    }
                }
            }
            let mut bundles = Vec::new();
            for chunk in ready_messages.chunks(self.config.max_messages_per_bundle) {
                let packets: Vec<OscPacket> =
                    chunk.iter().cloned().map(OscPacket::Message).collect();
                let bundle = OscBundle::new(timetag, packets)?;
                self.stats.outbound_messages_flushed += chunk.len();
                self.stats.outbound_bundles_flushed += 1;
                bundles.push(bundle);
            }
            batches.push(ClientFeedbackBatch { client_id, bundles });
        }
        Ok(batches)
    }
}

fn apply_clamp(arg: &OscArg, clamp_range: Option<(f64, f64)>) -> OscArg {
    let Some((min_v, max_v)) = clamp_range else {
        return arg.clone();
    };
    match arg {
        OscArg::Float32(v) => {
            let clamped = (*v as f64).clamp(min_v, max_v) as f32;
            OscArg::Float32(clamped)
        }
        OscArg::Int32(v) => {
            let clamped = (*v as f64).clamp(min_v, max_v).round() as i32;
            OscArg::Int32(clamped)
        }
        other => other.clone(),
    }
}

fn values_within_deadband(prev: &OscArg, next: &OscArg, deadband: f64) -> bool {
    match (prev, next) {
        (OscArg::Float32(a), OscArg::Float32(b)) => ((*a as f64) - (*b as f64)).abs() <= deadband,
        (OscArg::Int32(a), OscArg::Int32(b)) => ((*a as f64) - (*b as f64)).abs() <= deadband,
        (OscArg::Impulse, OscArg::Impulse) => false,
        (a, b) => a == b,
    }
}

#[cfg(test)]
mod tests;
