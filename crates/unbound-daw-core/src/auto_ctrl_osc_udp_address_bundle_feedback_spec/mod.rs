use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum OscProtocolError {
    EmptyAddress,
    InvalidAddressStart(String),
    InvalidAddressCharacter {
        address: String,
        ch: char,
    },
    DoubleSlashInAddress(String),
    TrailingSlashInAddress(String),
    AddressTooLong {
        len: usize,
        max: usize,
    },
    InvalidPatternSyntax(String),
    MissingTypeTagPrefix,
    UnknownTypeTag(char),
    ArgumentTypeMismatch {
        index: usize,
        expected: char,
        actual: char,
    },
    PacketNotAligned {
        len: usize,
    },
    PacketTooShort {
        expected: usize,
        actual: usize,
    },
    UnterminatedCString,
    NonUtf8String,
    InvalidBundleHeader,
    NegativeElementSize(i32),
    ElementOutOfBounds {
        size: usize,
        remaining: usize,
    },
    BundleNestingTooDeep {
        depth: usize,
        max: usize,
    },
    PacketTooLarge {
        size: usize,
        max: usize,
    },
    BlobTooLarge {
        size: usize,
        max: usize,
    },
    DuplicateMappingAddress(String),
    DuplicateMappingTarget(String),
    MappingNotFound(String),
    InvalidRange {
        min: f64,
        max: f64,
    },
    InvalidCurveExponent(f64),
    NonFiniteValue(f64),
    ValueOutOfRange {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidStepCount(u32),
    InvalidThrottleConfig(String),
    OutboundDisabled(String),
    InboundDisabled(String),
}

impl OscProtocolError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyAddress => String::from("OSC 地址不能为空"),
            Self::InvalidAddressStart(addr) => {
                format!("OSC 地址必须以斜杠开头：{addr}")
            }
            Self::InvalidAddressCharacter { address, ch } => {
                format!("OSC 地址包含非法字符 '{ch}'：{address}")
            }
            Self::DoubleSlashInAddress(addr) => {
                format!("OSC 地址不能包含空路径段（连续斜杠）：{addr}")
            }
            Self::TrailingSlashInAddress(addr) => {
                format!("OSC 地址不能以斜杠结尾：{addr}")
            }
            Self::AddressTooLong { len, max } => {
                format!("OSC 地址长度 {len} 超过上限 {max}")
            }
            Self::InvalidPatternSyntax(detail) => {
                format!("OSC 地址通配符语法错误：{detail}")
            }
            Self::MissingTypeTagPrefix => String::from("OSC 类型标签必须以逗号开头"),
            Self::UnknownTypeTag(tag) => format!("不支持的 OSC 类型标签：'{tag}'"),
            Self::ArgumentTypeMismatch {
                index,
                expected,
                actual,
            } => {
                format!("第 {index} 个参数类型不匹配：期望 '{expected}'，实际 '{actual}'")
            }
            Self::PacketNotAligned { len } => {
                format!("OSC 数据包长度 {len} 未按 4 字节对齐")
            }
            Self::PacketTooShort { expected, actual } => {
                format!("OSC 数据包过短：至少需要 {expected} 字节，实际 {actual} 字节")
            }
            Self::UnterminatedCString => String::from("OSC 字符串缺少空字节终止符"),
            Self::NonUtf8String => String::from("OSC 字符串不是有效的 UTF-8 编码"),
            Self::InvalidBundleHeader => String::from("OSC 打包头部必须是 '#bundle'"),
            Self::NegativeElementSize(size) => {
                format!("OSC 打包元素长度为负数：{size}")
            }
            Self::ElementOutOfBounds { size, remaining } => {
                format!("OSC 打包元素长度 {size} 超出剩余字节数 {remaining}")
            }
            Self::BundleNestingTooDeep { depth, max } => {
                format!("OSC 打包嵌套深度 {depth} 超过上限 {max}")
            }
            Self::PacketTooLarge { size, max } => {
                format!("OSC 数据包大小 {size} 字节超过上限 {max} 字节")
            }
            Self::BlobTooLarge { size, max } => {
                format!("OSC 二进制块大小 {size} 字节超过上限 {max} 字节")
            }
            Self::DuplicateMappingAddress(addr) => {
                format!("重复的 OSC 映射地址：{addr}")
            }
            Self::DuplicateMappingTarget(target) => {
                format!("重复的参数映射目标：{target}")
            }
            Self::MappingNotFound(key) => {
                format!("未找到对应的 OSC 参数映射：{key}")
            }
            Self::InvalidRange { min, max } => {
                format!("无效的参数范围：最小值 {min} 必须小于最大值 {max}")
            }
            Self::InvalidCurveExponent(exp) => {
                format!("无效的缩放曲线指数 {exp}：必须为有限正数")
            }
            Self::NonFiniteValue(val) => {
                format!("参数值必须为有限数值，实际为 {val}")
            }
            Self::ValueOutOfRange { value, min, max } => {
                format!("参数值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidStepCount(steps) => {
                format!("离散步进数 {steps} 无效：至少需要 2 级")
            }
            Self::InvalidThrottleConfig(detail) => {
                format!("反馈节流配置无效：{detail}")
            }
            Self::OutboundDisabled(target) => {
                format!("目标参数已禁用出站反馈：{target}")
            }
            Self::InboundDisabled(addr) => {
                format!("地址已禁用入站控制：{addr}")
            }
        }
    }
}

impl fmt::Display for OscProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for OscProtocolError {}

fn max_address_length() -> usize {
    256
}

fn max_bundle_nesting_depth() -> usize {
    16
}

fn max_blob_length() -> usize {
    65_536
}

fn default_max_udp_payload() -> usize {
    1400
}

fn padded_len_4(len: usize) -> usize {
    let rem = len % 4;
    if rem == 0 { len } else { len + (4 - rem) }
}

fn check_packet_alignment(bytes: &[u8]) -> Result<(), OscProtocolError> {
    if bytes.is_empty() {
        return Err(OscProtocolError::PacketTooShort {
            expected: 4,
            actual: 0,
        });
    }
    if bytes.len() % 4 != 0 {
        return Err(OscProtocolError::PacketNotAligned { len: bytes.len() });
    }
    Ok(())
}

fn write_osc_string(out: &mut Vec<u8>, value: &str) -> Result<(), OscProtocolError> {
    if value.as_bytes().contains(&0) {
        return Err(OscProtocolError::InvalidAddressCharacter {
            address: value.to_owned(),
            ch: '\0',
        });
    }
    out.extend_from_slice(value.as_bytes());
    out.push(0);
    while out.len() % 4 != 0 {
        out.push(0);
    }
    Ok(())
}

fn read_osc_string(bytes: &[u8], offset: &mut usize) -> Result<String, OscProtocolError> {
    let slice = bytes
        .get(*offset..)
        .ok_or(OscProtocolError::PacketTooShort {
            expected: *offset + 4,
            actual: bytes.len(),
        })?;
    let nul_pos = slice
        .iter()
        .position(|b| *b == 0)
        .ok_or(OscProtocolError::UnterminatedCString)?;
    let text = std::str::from_utf8(&slice[..nul_pos])
        .map_err(|_| OscProtocolError::NonUtf8String)?
        .to_owned();
    let consumed = padded_len_4(nul_pos + 1);
    if *offset + consumed > bytes.len() {
        return Err(OscProtocolError::PacketTooShort {
            expected: *offset + consumed,
            actual: bytes.len(),
        });
    }
    *offset += consumed;
    Ok(text)
}

fn read_i32_be(bytes: &[u8], offset: &mut usize) -> Result<i32, OscProtocolError> {
    let end = offset.saturating_add(4);
    let slice = bytes
        .get(*offset..end)
        .ok_or(OscProtocolError::PacketTooShort {
            expected: end,
            actual: bytes.len(),
        })?;
    *offset = end;
    Ok(i32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i64_be(bytes: &[u8], offset: &mut usize) -> Result<i64, OscProtocolError> {
    let end = offset.saturating_add(8);
    let slice = bytes
        .get(*offset..end)
        .ok_or(OscProtocolError::PacketTooShort {
            expected: end,
            actual: bytes.len(),
        })?;
    *offset = end;
    Ok(i64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_u32_be(bytes: &[u8], offset: &mut usize) -> Result<u32, OscProtocolError> {
    let end = offset.saturating_add(4);
    let slice = bytes
        .get(*offset..end)
        .ok_or(OscProtocolError::PacketTooShort {
            expected: end,
            actual: bytes.len(),
        })?;
    *offset = end;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_f32_be(bytes: &[u8], offset: &mut usize) -> Result<f32, OscProtocolError> {
    let end = offset.saturating_add(4);
    let slice = bytes
        .get(*offset..end)
        .ok_or(OscProtocolError::PacketTooShort {
            expected: end,
            actual: bytes.len(),
        })?;
    *offset = end;
    Ok(f32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_f64_be(bytes: &[u8], offset: &mut usize) -> Result<f64, OscProtocolError> {
    let end = offset.saturating_add(8);
    let slice = bytes
        .get(*offset..end)
        .ok_or(OscProtocolError::PacketTooShort {
            expected: end,
            actual: bytes.len(),
        })?;
    *offset = end;
    Ok(f64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

pub fn validate_concrete_address(address: &str) -> Result<(), OscProtocolError> {
    if address.is_empty() {
        return Err(OscProtocolError::EmptyAddress);
    }
    if address.len() > max_address_length() {
        return Err(OscProtocolError::AddressTooLong {
            len: address.len(),
            max: max_address_length(),
        });
    }
    if !address.starts_with('/') {
        return Err(OscProtocolError::InvalidAddressStart(address.to_owned()));
    }
    if address.len() > 1 && address.ends_with('/') {
        return Err(OscProtocolError::TrailingSlashInAddress(address.to_owned()));
    }
    let mut prev_slash = false;
    for ch in address.chars() {
        let forbidden =
            ch.is_control() || matches!(ch, ' ' | '#' | '*' | ',' | '?' | '[' | ']' | '{' | '}');
        if forbidden {
            return Err(OscProtocolError::InvalidAddressCharacter {
                address: address.to_owned(),
                ch,
            });
        }
        if ch == '/' {
            if prev_slash {
                return Err(OscProtocolError::DoubleSlashInAddress(address.to_owned()));
            }
            prev_slash = true;
        } else {
            prev_slash = false;
        }
    }
    Ok(())
}

pub fn validate_address_pattern(pattern: &str) -> Result<(), OscProtocolError> {
    if pattern.is_empty() {
        return Err(OscProtocolError::EmptyAddress);
    }
    if pattern.len() > max_address_length() {
        return Err(OscProtocolError::AddressTooLong {
            len: pattern.len(),
            max: max_address_length(),
        });
    }
    if !pattern.starts_with('/') {
        return Err(OscProtocolError::InvalidAddressStart(pattern.to_owned()));
    }
    if pattern.len() > 1 && pattern.ends_with('/') {
        return Err(OscProtocolError::TrailingSlashInAddress(pattern.to_owned()));
    }
    let mut in_bracket = false;
    let mut in_brace = false;
    let mut bracket_has_char = false;
    let mut prev_slash = false;
    for ch in pattern.chars() {
        if ch.is_control() || matches!(ch, ' ' | '#' | ',') && !in_brace {
            return Err(OscProtocolError::InvalidPatternSyntax(format!(
                "模式包含非法字符 '{ch}'：{pattern}"
            )));
        }
        if ch == '/' {
            if in_bracket || in_brace {
                return Err(OscProtocolError::InvalidPatternSyntax(format!(
                    "斜杠不能出现在通配符分组内：{pattern}"
                )));
            }
            if prev_slash {
                return Err(OscProtocolError::DoubleSlashInAddress(pattern.to_owned()));
            }
            prev_slash = true;
            continue;
        }
        prev_slash = false;
        match ch {
            '[' => {
                if in_bracket || in_brace {
                    return Err(OscProtocolError::InvalidPatternSyntax(format!(
                        "不允许嵌套方括号：{pattern}"
                    )));
                }
                in_bracket = true;
                bracket_has_char = false;
            }
            ']' => {
                if !in_bracket {
                    return Err(OscProtocolError::InvalidPatternSyntax(format!(
                        "存在未匹配的右方括号：{pattern}"
                    )));
                }
                if !bracket_has_char {
                    return Err(OscProtocolError::InvalidPatternSyntax(format!(
                        "字符集方括号不能为空：{pattern}"
                    )));
                }
                in_bracket = false;
            }
            '{' => {
                if in_bracket || in_brace {
                    return Err(OscProtocolError::InvalidPatternSyntax(format!(
                        "不允许嵌套花括号：{pattern}"
                    )));
                }
                in_brace = true;
            }
            '}' => {
                if !in_brace {
                    return Err(OscProtocolError::InvalidPatternSyntax(format!(
                        "存在未匹配的右花括号：{pattern}"
                    )));
                }
                in_brace = false;
            }
            _ => {
                if in_bracket {
                    bracket_has_char = true;
                }
            }
        }
    }
    if in_bracket {
        return Err(OscProtocolError::InvalidPatternSyntax(format!(
            "存在未闭合的左方括号：{pattern}"
        )));
    }
    if in_brace {
        return Err(OscProtocolError::InvalidPatternSyntax(format!(
            "存在未闭合的左花括号：{pattern}"
        )));
    }
    Ok(())
}

pub fn match_address_pattern(pattern: &str, address: &str) -> Result<bool, OscProtocolError> {
    validate_address_pattern(pattern)?;
    validate_concrete_address(address)?;
    let pat_chars: Vec<char> = pattern.chars().collect();
    let addr_chars: Vec<char> = address.chars().collect();
    Ok(match_chars(&pat_chars, &addr_chars))
}

fn match_chars(pat: &[char], addr: &[char]) -> bool {
    if pat.is_empty() {
        return addr.is_empty();
    }
    match pat[0] {
        '*' => {
            if match_chars(&pat[1..], addr) {
                return true;
            }
            if !addr.is_empty() && addr[0] != '/' {
                return match_chars(pat, &addr[1..]);
            }
            false
        }
        '?' => !addr.is_empty() && addr[0] != '/' && match_chars(&pat[1..], &addr[1..]),
        '[' => {
            if addr.is_empty() || addr[0] == '/' {
                return false;
            }
            if let Some(close_idx) = pat.iter().position(|c| *c == ']') {
                let class = &pat[1..close_idx];
                if match_char_class(class, addr[0]) {
                    return match_chars(&pat[close_idx + 1..], &addr[1..]);
                }
            }
            false
        }
        '{' => {
            if let Some(close_idx) = pat.iter().position(|c| *c == '}') {
                let group = &pat[1..close_idx];
                let rest = &pat[close_idx + 1..];
                for alt in group.split(|c| *c == ',') {
                    if addr.len() >= alt.len() && &addr[..alt.len()] == alt {
                        if match_chars(rest, &addr[alt.len()..]) {
                            return true;
                        }
                    }
                }
            }
            false
        }
        literal => !addr.is_empty() && addr[0] == literal && match_chars(&pat[1..], &addr[1..]),
    }
}

fn match_char_class(class: &[char], ch: char) -> bool {
    let (negated, items) = if class.first() == Some(&'!') {
        (true, &class[1..])
    } else {
        (false, class)
    };
    let mut matched = false;
    let mut idx = 0usize;
    while idx < items.len() {
        if idx + 2 < items.len() && items[idx + 1] == '-' {
            if ch >= items[idx] && ch <= items[idx + 2] {
                matched = true;
                break;
            }
            idx += 3;
        } else {
            if ch == items[idx] {
                matched = true;
                break;
            }
            idx += 1;
        }
    }
    if negated { !matched } else { matched }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OscTimeTag {
    pub seconds: u32,
    pub fractional: u32,
}

impl OscTimeTag {
    pub fn immediate() -> Self {
        Self {
            seconds: 0,
            fractional: 1,
        }
    }

    pub fn is_immediate(self) -> bool {
        self.seconds == 0 && self.fractional == 1
    }

    pub fn from_millis(ms: u64) -> Self {
        let secs = ms / 1000;
        let rem_ms = ms % 1000;
        let frac = ((rem_ms as u128) * (1u128 << 32)) / 1000u128;
        Self {
            seconds: secs as u32,
            fractional: frac as u32,
        }
    }

    pub fn to_millis(self) -> u64 {
        let rem_ms = ((self.fractional as u128) * 1000u128) / (1u128 << 32);
        (self.seconds as u64)
            .saturating_mul(1000)
            .saturating_add(rem_ms as u64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscArg {
    Int(i32),
    Float(f32),
    Str(String),
    Blob(Vec<u8>),
    Long(i64),
    Double(f64),
    Bool(bool),
    Nil,
    Impulse,
    TimeTag(OscTimeTag),
}

impl OscArg {
    pub fn type_tag(&self) -> char {
        match self {
            Self::Int(_) => 'i',
            Self::Float(_) => 'f',
            Self::Str(_) => 's',
            Self::Blob(_) => 'b',
            Self::Long(_) => 'h',
            Self::Double(_) => 'd',
            Self::Bool(true) => 'T',
            Self::Bool(false) => 'F',
            Self::Nil => 'N',
            Self::Impulse => 'I',
            Self::TimeTag(_) => 't',
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Float(v) => Some(f64::from(*v)),
            Self::Double(v) => Some(*v),
            Self::Int(v) => Some(f64::from(*v)),
            Self::Long(v) => Some(*v as f64),
            Self::Bool(v) => Some(if *v { 1.0 } else { 0.0 }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscMessage {
    pub address: String,
    pub args: Vec<OscArg>,
}

impl OscMessage {
    pub fn new(address: impl Into<String>, args: Vec<OscArg>) -> Result<Self, OscProtocolError> {
        let addr = address.into();
        validate_address_pattern(&addr)?;
        Ok(Self {
            address: addr,
            args,
        })
    }

    pub fn type_tag_string(&self) -> String {
        let mut tags = String::with_capacity(self.args.len() + 1);
        tags.push(',');
        for arg in &self.args {
            tags.push(arg.type_tag());
        }
        tags
    }

    pub fn encode(&self) -> Result<Vec<u8>, OscProtocolError> {
        validate_address_pattern(&self.address)?;
        let mut out = Vec::with_capacity(64);
        write_osc_string(&mut out, &self.address)?;
        let tags = self.type_tag_string();
        write_osc_string(&mut out, &tags)?;
        for arg in &self.args {
            match arg {
                OscArg::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
                OscArg::Float(v) => out.extend_from_slice(&v.to_be_bytes()),
                OscArg::Str(s) => write_osc_string(&mut out, s)?,
                OscArg::Blob(data) => {
                    if data.len() > max_blob_length() {
                        return Err(OscProtocolError::BlobTooLarge {
                            size: data.len(),
                            max: max_blob_length(),
                        });
                    }
                    let len_i32 =
                        i32::try_from(data.len()).map_err(|_| OscProtocolError::BlobTooLarge {
                            size: data.len(),
                            max: max_blob_length(),
                        })?;
                    out.extend_from_slice(&len_i32.to_be_bytes());
                    out.extend_from_slice(data);
                    while out.len() % 4 != 0 {
                        out.push(0);
                    }
                }
                OscArg::Long(v) => out.extend_from_slice(&v.to_be_bytes()),
                OscArg::Double(v) => out.extend_from_slice(&v.to_be_bytes()),
                OscArg::TimeTag(tt) => {
                    out.extend_from_slice(&tt.seconds.to_be_bytes());
                    out.extend_from_slice(&tt.fractional.to_be_bytes());
                }
                OscArg::Bool(_) | OscArg::Nil | OscArg::Impulse => {}
            }
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, OscProtocolError> {
        check_packet_alignment(bytes)?;
        let mut offset = 0usize;
        let address = read_osc_string(bytes, &mut offset)?;
        validate_address_pattern(&address)?;
        if offset >= bytes.len() {
            return Ok(Self {
                address,
                args: Vec::new(),
            });
        }
        let tags = read_osc_string(bytes, &mut offset)?;
        let mut tag_chars = tags.chars();
        if tag_chars.next() != Some(',') {
            return Err(OscProtocolError::MissingTypeTagPrefix);
        }
        let mut args = Vec::new();
        for tag in tag_chars {
            let arg = match tag {
                'i' => OscArg::Int(read_i32_be(bytes, &mut offset)?),
                'f' => OscArg::Float(read_f32_be(bytes, &mut offset)?),
                's' => OscArg::Str(read_osc_string(bytes, &mut offset)?),
                'b' => {
                    let size_i32 = read_i32_be(bytes, &mut offset)?;
                    if size_i32 < 0 {
                        return Err(OscProtocolError::NegativeElementSize(size_i32));
                    }
                    let size = size_i32 as usize;
                    if size > max_blob_length() {
                        return Err(OscProtocolError::BlobTooLarge {
                            size,
                            max: max_blob_length(),
                        });
                    }
                    let padded = padded_len_4(size);
                    let remaining = bytes.len().saturating_sub(offset);
                    if padded > remaining {
                        return Err(OscProtocolError::ElementOutOfBounds { size, remaining });
                    }
                    let data = bytes[offset..offset + size].to_vec();
                    offset += padded;
                    OscArg::Blob(data)
                }
                'h' => OscArg::Long(read_i64_be(bytes, &mut offset)?),
                'd' => OscArg::Double(read_f64_be(bytes, &mut offset)?),
                't' => {
                    let seconds = read_u32_be(bytes, &mut offset)?;
                    let fractional = read_u32_be(bytes, &mut offset)?;
                    OscArg::TimeTag(OscTimeTag {
                        seconds,
                        fractional,
                    })
                }
                'T' => OscArg::Bool(true),
                'F' => OscArg::Bool(false),
                'N' => OscArg::Nil,
                'I' => OscArg::Impulse,
                other => return Err(OscProtocolError::UnknownTypeTag(other)),
            };
            args.push(arg);
        }
        Ok(Self { address, args })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscBundle {
    pub timetag: OscTimeTag,
    pub elements: Vec<OscPacket>,
}

impl OscBundle {
    pub fn new(timetag: OscTimeTag, elements: Vec<OscPacket>) -> Self {
        Self { timetag, elements }
    }

    pub fn encode(&self) -> Result<Vec<u8>, OscProtocolError> {
        self.encode_with_depth(0)
    }

    fn encode_with_depth(&self, depth: usize) -> Result<Vec<u8>, OscProtocolError> {
        if depth > max_bundle_nesting_depth() {
            return Err(OscProtocolError::BundleNestingTooDeep {
                depth,
                max: max_bundle_nesting_depth(),
            });
        }
        let mut out = Vec::with_capacity(64);
        out.extend_from_slice(b"#bundle\0");
        out.extend_from_slice(&self.timetag.seconds.to_be_bytes());
        out.extend_from_slice(&self.timetag.fractional.to_be_bytes());
        for element in &self.elements {
            let encoded = match element {
                OscPacket::Message(msg) => msg.encode()?,
                OscPacket::Bundle(bundle) => bundle.encode_with_depth(depth + 1)?,
            };
            let len_i32 =
                i32::try_from(encoded.len()).map_err(|_| OscProtocolError::PacketTooLarge {
                    size: encoded.len(),
                    max: i32::MAX as usize,
                })?;
            out.extend_from_slice(&len_i32.to_be_bytes());
            out.extend_from_slice(&encoded);
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, OscProtocolError> {
        Self::decode_with_depth(bytes, 0)
    }

    fn decode_with_depth(bytes: &[u8], depth: usize) -> Result<Self, OscProtocolError> {
        if depth > max_bundle_nesting_depth() {
            return Err(OscProtocolError::BundleNestingTooDeep {
                depth,
                max: max_bundle_nesting_depth(),
            });
        }
        check_packet_alignment(bytes)?;
        if bytes.len() < 16 {
            return Err(OscProtocolError::PacketTooShort {
                expected: 16,
                actual: bytes.len(),
            });
        }
        if &bytes[0..8] != b"#bundle\0" {
            return Err(OscProtocolError::InvalidBundleHeader);
        }
        let mut offset = 8usize;
        let seconds = read_u32_be(bytes, &mut offset)?;
        let fractional = read_u32_be(bytes, &mut offset)?;
        let timetag = OscTimeTag {
            seconds,
            fractional,
        };
        let mut elements = Vec::new();
        while offset < bytes.len() {
            let size_i32 = read_i32_be(bytes, &mut offset)?;
            if size_i32 <= 0 {
                return Err(OscProtocolError::NegativeElementSize(size_i32));
            }
            let size = size_i32 as usize;
            let remaining = bytes.len().saturating_sub(offset);
            if size > remaining {
                return Err(OscProtocolError::ElementOutOfBounds { size, remaining });
            }
            let elem_bytes = &bytes[offset..offset + size];
            offset += size;
            let packet = if elem_bytes.starts_with(b"#bundle\0") {
                OscPacket::Bundle(Self::decode_with_depth(elem_bytes, depth + 1)?)
            } else {
                OscPacket::Message(OscMessage::decode(elem_bytes)?)
            };
            elements.push(packet);
        }
        Ok(Self { timetag, elements })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscPacket {
    Message(OscMessage),
    Bundle(OscBundle),
}

impl OscPacket {
    pub fn is_bundle(&self) -> bool {
        matches!(self, Self::Bundle(_))
    }

    pub fn encode(&self) -> Result<Vec<u8>, OscProtocolError> {
        match self {
            Self::Message(msg) => msg.encode(),
            Self::Bundle(bundle) => bundle.encode(),
        }
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, OscProtocolError> {
        check_packet_alignment(bytes)?;
        if bytes.starts_with(b"#bundle\0") {
            Ok(Self::Bundle(OscBundle::decode(bytes)?))
        } else {
            Ok(Self::Message(OscMessage::decode(bytes)?))
        }
    }

    pub fn flatten_messages(&self) -> Vec<&OscMessage> {
        let mut out = Vec::new();
        self.collect_messages(&mut out);
        out
    }

    fn collect_messages<'a>(&'a self, out: &mut Vec<&'a OscMessage>) {
        match self {
            Self::Message(msg) => out.push(msg),
            Self::Bundle(bundle) => {
                for elem in &bundle.elements {
                    elem.collect_messages(out);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScalingCurve {
    Linear,
    Power { exponent: f64 },
    Logarithmic,
    Decibel { floor_db: f64 },
    Bipolar { center: f64 },
    Stepped { steps: u32 },
    Boolean { threshold: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterRange {
    pub min: f64,
    pub max: f64,
    pub curve: ScalingCurve,
    pub clamp: bool,
}

impl ParameterRange {
    pub fn new(
        min: f64,
        max: f64,
        curve: ScalingCurve,
        clamp: bool,
    ) -> Result<Self, OscProtocolError> {
        let range = Self {
            min,
            max,
            curve,
            clamp,
        };
        range.validate()?;
        Ok(range)
    }

    pub fn unit_linear() -> Self {
        Self {
            min: 0.0,
            max: 1.0,
            curve: ScalingCurve::Linear,
            clamp: true,
        }
    }

    pub fn validate(&self) -> Result<(), OscProtocolError> {
        if !self.min.is_finite() {
            return Err(OscProtocolError::NonFiniteValue(self.min));
        }
        if !self.max.is_finite() {
            return Err(OscProtocolError::NonFiniteValue(self.max));
        }
        if self.min >= self.max {
            return Err(OscProtocolError::InvalidRange {
                min: self.min,
                max: self.max,
            });
        }
        match self.curve {
            ScalingCurve::Linear => {}
            ScalingCurve::Power { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 {
                    return Err(OscProtocolError::InvalidCurveExponent(exponent));
                }
            }
            ScalingCurve::Logarithmic => {
                if self.min <= 0.0 {
                    return Err(OscProtocolError::InvalidRange {
                        min: self.min,
                        max: self.max,
                    });
                }
            }
            ScalingCurve::Decibel { floor_db } => {
                if !floor_db.is_finite() || floor_db >= self.max {
                    return Err(OscProtocolError::InvalidRange {
                        min: floor_db,
                        max: self.max,
                    });
                }
            }
            ScalingCurve::Bipolar { center } => {
                if !center.is_finite() || center <= self.min || center >= self.max {
                    return Err(OscProtocolError::InvalidRange {
                        min: self.min,
                        max: self.max,
                    });
                }
            }
            ScalingCurve::Stepped { steps } => {
                if steps < 2 {
                    return Err(OscProtocolError::InvalidStepCount(steps));
                }
            }
            ScalingCurve::Boolean { threshold } => {
                if !threshold.is_finite() || threshold < 0.0 || threshold > 1.0 {
                    return Err(OscProtocolError::ValueOutOfRange {
                        value: threshold,
                        min: 0.0,
                        max: 1.0,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn normalize(&self, domain_value: f64) -> Result<f64, OscProtocolError> {
        self.validate()?;
        if !domain_value.is_finite() {
            return Err(OscProtocolError::NonFiniteValue(domain_value));
        }
        let val = if self.clamp {
            domain_value.clamp(self.min, self.max)
        } else if domain_value < self.min || domain_value > self.max {
            return Err(OscProtocolError::ValueOutOfRange {
                value: domain_value,
                min: self.min,
                max: self.max,
            });
        } else {
            domain_value
        };
        let norm = match self.curve {
            ScalingCurve::Linear => (val - self.min) / (self.max - self.min),
            ScalingCurve::Power { exponent } => {
                let linear = (val - self.min) / (self.max - self.min);
                linear.powf(1.0 / exponent)
            }
            ScalingCurve::Logarithmic => (val / self.min).ln() / (self.max / self.min).ln(),
            ScalingCurve::Decibel { floor_db } => {
                let clamped_db = val.clamp(floor_db, self.max);
                (clamped_db - floor_db) / (self.max - floor_db)
            }
            ScalingCurve::Bipolar { center } => {
                if val <= center {
                    0.5 * ((val - self.min) / (center - self.min))
                } else {
                    0.5 + 0.5 * ((val - center) / (self.max - center))
                }
            }
            ScalingCurve::Stepped { steps } => {
                let linear = (val - self.min) / (self.max - self.min);
                let max_idx = f64::from(steps - 1);
                (linear * max_idx).round() / max_idx
            }
            ScalingCurve::Boolean { threshold } => {
                let linear = (val - self.min) / (self.max - self.min);
                if linear >= threshold { 1.0 } else { 0.0 }
            }
        };
        Ok(norm.clamp(0.0, 1.0))
    }

    pub fn denormalize(&self, normalized: f64) -> Result<f64, OscProtocolError> {
        self.validate()?;
        if !normalized.is_finite() {
            return Err(OscProtocolError::NonFiniteValue(normalized));
        }
        let n = if self.clamp {
            normalized.clamp(0.0, 1.0)
        } else if !(0.0..=1.0).contains(&normalized) {
            return Err(OscProtocolError::ValueOutOfRange {
                value: normalized,
                min: 0.0,
                max: 1.0,
            });
        } else {
            normalized
        };
        let domain = match self.curve {
            ScalingCurve::Linear => self.min + n * (self.max - self.min),
            ScalingCurve::Power { exponent } => self.min + n.powf(exponent) * (self.max - self.min),
            ScalingCurve::Logarithmic => self.min * (self.max / self.min).powf(n),
            ScalingCurve::Decibel { floor_db } => floor_db + n * (self.max - floor_db),
            ScalingCurve::Bipolar { center } => {
                if n <= 0.5 {
                    self.min + (n * 2.0) * (center - self.min)
                } else {
                    center + ((n - 0.5) * 2.0) * (self.max - center)
                }
            }
            ScalingCurve::Stepped { steps } => {
                let max_idx = f64::from(steps - 1);
                let step = (n * max_idx).round() / max_idx;
                self.min + step * (self.max - self.min)
            }
            ScalingCurve::Boolean { threshold } => {
                if n >= threshold {
                    self.max
                } else {
                    self.min
                }
            }
        };
        Ok(domain.clamp(self.min, self.max))
    }

    pub fn roundtrip_error(&self, domain_value: f64) -> Result<f64, OscProtocolError> {
        let norm = self.normalize(domain_value)?;
        let restored = self.denormalize(norm)?;
        Ok((restored - domain_value).abs())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscValueCodec {
    Float32,
    Float64,
    Int32 { min: i32, max: i32 },
    Bool,
}

impl OscValueCodec {
    pub fn decode_to_normalized(&self, arg: &OscArg) -> Result<f64, OscProtocolError> {
        match (self, arg) {
            (Self::Float32, OscArg::Float(v)) => {
                let val = f64::from(*v);
                if !val.is_finite() {
                    return Err(OscProtocolError::NonFiniteValue(val));
                }
                Ok(val.clamp(0.0, 1.0))
            }
            (Self::Float64, OscArg::Double(v)) => {
                if !v.is_finite() {
                    return Err(OscProtocolError::NonFiniteValue(*v));
                }
                Ok(v.clamp(0.0, 1.0))
            }
            (Self::Float32 | Self::Float64, OscArg::Int(v)) => Ok(f64::from(*v).clamp(0.0, 1.0)),
            (Self::Float32 | Self::Float64, OscArg::Bool(b)) => Ok(if *b { 1.0 } else { 0.0 }),
            (Self::Int32 { min, max }, OscArg::Int(v)) => {
                if min >= max {
                    return Err(OscProtocolError::InvalidRange {
                        min: f64::from(*min),
                        max: f64::from(*max),
                    });
                }
                let ratio = (f64::from(*v) - f64::from(*min)) / (f64::from(*max) - f64::from(*min));
                Ok(ratio.clamp(0.0, 1.0))
            }
            (Self::Bool, OscArg::Bool(b)) => Ok(if *b { 1.0 } else { 0.0 }),
            (Self::Bool, OscArg::Int(v)) => Ok(if *v != 0 { 1.0 } else { 0.0 }),
            (Self::Bool, OscArg::Float(v)) => Ok(if *v >= 0.5 { 1.0 } else { 0.0 }),
            _ => {
                let expected = match self {
                    Self::Float32 => 'f',
                    Self::Float64 => 'd',
                    Self::Int32 { .. } => 'i',
                    Self::Bool => 'T',
                };
                Err(OscProtocolError::ArgumentTypeMismatch {
                    index: 0,
                    expected,
                    actual: arg.type_tag(),
                })
            }
        }
    }

    pub fn encode_from_normalized(&self, normalized: f64) -> Result<OscArg, OscProtocolError> {
        if !normalized.is_finite() {
            return Err(OscProtocolError::NonFiniteValue(normalized));
        }
        let n = normalized.clamp(0.0, 1.0);
        match self {
            Self::Float32 => Ok(OscArg::Float(n as f32)),
            Self::Float64 => Ok(OscArg::Double(n)),
            Self::Int32 { min, max } => {
                if min >= max {
                    return Err(OscProtocolError::InvalidRange {
                        min: f64::from(*min),
                        max: f64::from(*max),
                    });
                }
                let scaled = f64::from(*min) + n * (f64::from(*max) - f64::from(*min));
                Ok(OscArg::Int(scaled.round() as i32))
            }
            Self::Bool => Ok(OscArg::Bool(n >= 0.5)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterMapping {
    pub address: String,
    pub target_id: String,
    pub range: ParameterRange,
    pub codec: OscValueCodec,
    pub invert: bool,
    pub allow_inbound: bool,
    pub allow_outbound: bool,
    pub priority: u8,
}

impl ParameterMapping {
    pub fn new(
        address: impl Into<String>,
        target_id: impl Into<String>,
        range: ParameterRange,
        codec: OscValueCodec,
    ) -> Result<Self, OscProtocolError> {
        let addr = address.into();
        validate_concrete_address(&addr)?;
        range.validate()?;
        Ok(Self {
            address: addr,
            target_id: target_id.into(),
            range,
            codec,
            invert: false,
            allow_inbound: true,
            allow_outbound: true,
            priority: 100,
        })
    }

    pub fn decode_inbound_value(&self, arg: &OscArg) -> Result<(f64, f64), OscProtocolError> {
        if !self.allow_inbound {
            return Err(OscProtocolError::InboundDisabled(self.address.clone()));
        }
        let raw_norm = self.codec.decode_to_normalized(arg)?;
        let norm = if self.invert {
            1.0 - raw_norm
        } else {
            raw_norm
        };
        let domain = self.range.denormalize(norm)?;
        Ok((norm, domain))
    }

    pub fn encode_outbound_message(
        &self,
        domain_value: f64,
    ) -> Result<(f64, OscMessage), OscProtocolError> {
        if !self.allow_outbound {
            return Err(OscProtocolError::OutboundDisabled(self.target_id.clone()));
        }
        let norm = self.range.normalize(domain_value)?;
        let wire_norm = if self.invert { 1.0 - norm } else { norm };
        let arg = self.codec.encode_from_normalized(wire_norm)?;
        let msg = OscMessage::new(self.address.clone(), vec![arg])?;
        Ok((norm, msg))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MappedInboundUpdate {
    pub address: String,
    pub target_id: String,
    pub normalized_value: f64,
    pub domain_value: f64,
}

#[derive(Debug, Clone, Default)]
pub struct MappingTable {
    by_address: BTreeMap<String, ParameterMapping>,
    address_by_target: BTreeMap<String, String>,
}

impl MappingTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, mapping: ParameterMapping) -> Result<(), OscProtocolError> {
        validate_concrete_address(&mapping.address)?;
        mapping.range.validate()?;
        if self.by_address.contains_key(&mapping.address) {
            return Err(OscProtocolError::DuplicateMappingAddress(mapping.address));
        }
        if self.address_by_target.contains_key(&mapping.target_id) {
            return Err(OscProtocolError::DuplicateMappingTarget(mapping.target_id));
        }
        self.address_by_target
            .insert(mapping.target_id.clone(), mapping.address.clone());
        self.by_address.insert(mapping.address.clone(), mapping);
        Ok(())
    }

    pub fn get_by_address(&self, address: &str) -> Option<&ParameterMapping> {
        self.by_address.get(address)
    }

    pub fn get_by_target(&self, target_id: &str) -> Option<&ParameterMapping> {
        let addr = self.address_by_target.get(target_id)?;
        self.by_address.get(addr)
    }

    pub fn len(&self) -> usize {
        self.by_address.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_address.is_empty()
    }

    pub fn resolve_pattern_addresses(
        &self,
        pattern: &str,
    ) -> Result<Vec<String>, OscProtocolError> {
        validate_address_pattern(pattern)?;
        let mut matched = Vec::new();
        for addr in self.by_address.keys() {
            if match_address_pattern(pattern, addr)? {
                matched.push(addr.clone());
            }
        }
        Ok(matched)
    }

    pub fn map_inbound_message(
        &self,
        message: &OscMessage,
    ) -> Result<Vec<MappedInboundUpdate>, OscProtocolError> {
        let arg = message
            .args
            .first()
            .ok_or(OscProtocolError::ArgumentTypeMismatch {
                index: 0,
                expected: 'f',
                actual: 'N',
            })?;
        let addresses = self.resolve_pattern_addresses(&message.address)?;
        if addresses.is_empty() {
            return Err(OscProtocolError::MappingNotFound(message.address.clone()));
        }
        let mut updates = Vec::with_capacity(addresses.len());
        for addr in addresses {
            if let Some(mapping) = self.by_address.get(&addr) {
                let (norm, domain) = mapping.decode_inbound_value(arg)?;
                updates.push(MappedInboundUpdate {
                    address: mapping.address.clone(),
                    target_id: mapping.target_id.clone(),
                    normalized_value: norm,
                    domain_value: domain,
                });
            }
        }
        Ok(updates)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlSource {
    RemoteOsc,
    LocalUi,
    Automation,
    EngineSync,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EchoDecision {
    Emit,
    SuppressedCooldown,
    SuppressedEchoValue,
    SuppressedTouchLock,
    SuppressedRemoteOrigin,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EchoPolicy {
    pub cooldown_ms: u64,
    pub value_tolerance: f64,
    pub suppress_while_touching: bool,
}

impl Default for EchoPolicy {
    fn default() -> Self {
        Self {
            cooldown_ms: 80,
            value_tolerance: 0.002,
            suppress_while_touching: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct EchoStamp {
    normalized_value: f64,
    timestamp_ms: u64,
}

#[derive(Debug, Clone)]
pub struct EchoSuppressor {
    policy: EchoPolicy,
    recent_inbound: BTreeMap<String, EchoStamp>,
    touch_locks: BTreeSet<String>,
    suppressed_count: u64,
    forwarded_count: u64,
}

impl EchoSuppressor {
    pub fn new(policy: EchoPolicy) -> Result<Self, OscProtocolError> {
        if !policy.value_tolerance.is_finite() || policy.value_tolerance < 0.0 {
            return Err(OscProtocolError::InvalidThrottleConfig(String::from(
                "回声容差必须为非负有限数值",
            )));
        }
        Ok(Self {
            policy,
            recent_inbound: BTreeMap::new(),
            touch_locks: BTreeSet::new(),
            suppressed_count: 0,
            forwarded_count: 0,
        })
    }

    pub fn record_inbound(&mut self, target_id: &str, normalized_value: f64, now_ms: u64) {
        self.recent_inbound.insert(
            target_id.to_owned(),
            EchoStamp {
                normalized_value,
                timestamp_ms: now_ms,
            },
        );
    }

    pub fn set_touch_state(&mut self, target_id: &str, active: bool) {
        if active {
            self.touch_locks.insert(target_id.to_owned());
        } else {
            self.touch_locks.remove(target_id);
        }
    }

    pub fn should_emit_outbound(
        &mut self,
        target_id: &str,
        normalized_value: f64,
        source: ControlSource,
        now_ms: u64,
    ) -> EchoDecision {
        if source == ControlSource::RemoteOsc {
            self.suppressed_count = self.suppressed_count.saturating_add(1);
            return EchoDecision::SuppressedRemoteOrigin;
        }
        if self.policy.suppress_while_touching && self.touch_locks.contains(target_id) {
            self.suppressed_count = self.suppressed_count.saturating_add(1);
            return EchoDecision::SuppressedTouchLock;
        }
        if let Some(stamp) = self.recent_inbound.get(target_id) {
            let elapsed = now_ms.saturating_sub(stamp.timestamp_ms);
            if elapsed < self.policy.cooldown_ms {
                let delta = (normalized_value - stamp.normalized_value).abs();
                if delta <= self.policy.value_tolerance {
                    self.suppressed_count = self.suppressed_count.saturating_add(1);
                    return EchoDecision::SuppressedEchoValue;
                }
                if source == ControlSource::EngineSync {
                    self.suppressed_count = self.suppressed_count.saturating_add(1);
                    return EchoDecision::SuppressedCooldown;
                }
            }
        }
        self.forwarded_count = self.forwarded_count.saturating_add(1);
        EchoDecision::Emit
    }

    pub fn prune_expired(&mut self, now_ms: u64) {
        let window = self.policy.cooldown_ms;
        self.recent_inbound
            .retain(|_, stamp| now_ms.saturating_sub(stamp.timestamp_ms) < window);
    }

    pub fn suppressed_count(&self) -> u64 {
        self.suppressed_count
    }

    pub fn forwarded_count(&self) -> u64 {
        self.forwarded_count
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrottlePolicy {
    pub min_interval_ms: u64,
    pub max_udp_payload_bytes: usize,
    pub max_messages_per_bundle: usize,
    pub coalesce_same_address: bool,
    pub include_immediate_timetag: bool,
}

impl Default for ThrottlePolicy {
    fn default() -> Self {
        Self {
            min_interval_ms: 16,
            max_udp_payload_bytes: default_max_udp_payload(),
            max_messages_per_bundle: 64,
            coalesce_same_address: true,
            include_immediate_timetag: true,
        }
    }
}

impl ThrottlePolicy {
    pub fn validate(&self) -> Result<(), OscProtocolError> {
        if self.max_udp_payload_bytes < 64 {
            return Err(OscProtocolError::InvalidThrottleConfig(String::from(
                "UDP 单包上限不能小于 64 字节",
            )));
        }
        if self.max_messages_per_bundle == 0 {
            return Err(OscProtocolError::InvalidThrottleConfig(String::from(
                "单个打包内最大消息数不能为 0",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PendingFeedback {
    pub address: String,
    pub target_id: String,
    pub message: OscMessage,
    pub priority: u8,
    pub enqueued_ms: u64,
    pub sequence: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FeedbackBatchStats {
    pub enqueued: u64,
    pub coalesced: u64,
    pub flushed_messages: u64,
    pub emitted_bundles: u64,
    pub dropped_oversize: u64,
}

#[derive(Debug, Clone)]
pub struct FeedbackScheduler {
    policy: ThrottlePolicy,
    pending_by_address: BTreeMap<String, PendingFeedback>,
    pending_queue: Vec<PendingFeedback>,
    last_flush_ms: Option<u64>,
    next_sequence: u64,
    stats: FeedbackBatchStats,
}

impl FeedbackScheduler {
    pub fn new(policy: ThrottlePolicy) -> Result<Self, OscProtocolError> {
        policy.validate()?;
        Ok(Self {
            policy,
            pending_by_address: BTreeMap::new(),
            pending_queue: Vec::new(),
            last_flush_ms: None,
            next_sequence: 1,
            stats: FeedbackBatchStats::default(),
        })
    }

    pub fn enqueue(
        &mut self,
        address: impl Into<String>,
        target_id: impl Into<String>,
        message: OscMessage,
        priority: u8,
        now_ms: u64,
    ) -> Result<bool, OscProtocolError> {
        let addr = address.into();
        let encoded_len = message.encode()?.len();
        let framed_len = 16usize.saturating_add(4).saturating_add(encoded_len);
        if framed_len > self.policy.max_udp_payload_bytes {
            self.stats.dropped_oversize = self.stats.dropped_oversize.saturating_add(1);
            return Err(OscProtocolError::PacketTooLarge {
                size: framed_len,
                max: self.policy.max_udp_payload_bytes,
            });
        }
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        let item = PendingFeedback {
            address: addr.clone(),
            target_id: target_id.into(),
            message,
            priority,
            enqueued_ms: now_ms,
            sequence: seq,
        };
        self.stats.enqueued = self.stats.enqueued.saturating_add(1);
        if self.policy.coalesce_same_address {
            let replaced = self.pending_by_address.insert(addr, item).is_some();
            if replaced {
                self.stats.coalesced = self.stats.coalesced.saturating_add(1);
            }
            Ok(replaced)
        } else {
            self.pending_queue.push(item);
            Ok(false)
        }
    }

    pub fn pending_count(&self) -> usize {
        if self.policy.coalesce_same_address {
            self.pending_by_address.len()
        } else {
            self.pending_queue.len()
        }
    }

    pub fn stats(&self) -> FeedbackBatchStats {
        self.stats
    }

    pub fn can_flush_at(&self, now_ms: u64) -> bool {
        if self.pending_count() == 0 {
            return false;
        }
        match self.last_flush_ms {
            None => true,
            Some(prev) => now_ms.saturating_sub(prev) >= self.policy.min_interval_ms,
        }
    }

    pub fn flush_due(&mut self, now_ms: u64) -> Result<Vec<OscBundle>, OscProtocolError> {
        if !self.can_flush_at(now_ms) {
            return Ok(Vec::new());
        }
        self.flush_all(now_ms)
    }

    pub fn flush_all(&mut self, now_ms: u64) -> Result<Vec<OscBundle>, OscProtocolError> {
        let mut items: Vec<PendingFeedback> = if self.policy.coalesce_same_address {
            let drained: Vec<PendingFeedback> = self.pending_by_address.values().cloned().collect();
            self.pending_by_address.clear();
            drained
        } else {
            core::mem::take(&mut self.pending_queue)
        };
        if items.is_empty() {
            return Ok(Vec::new());
        }
        items.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| a.sequence.cmp(&b.sequence))
        });

        let timetag = if self.policy.include_immediate_timetag {
            OscTimeTag::immediate()
        } else {
            OscTimeTag::from_millis(now_ms)
        };

        let mut bundles = Vec::new();
        let mut current_elements = Vec::new();
        let mut current_size = 16usize;

        for item in items {
            let msg_bytes = item.message.encode()?;
            let entry_size = 4usize.saturating_add(msg_bytes.len());
            let would_exceed_bytes = !current_elements.is_empty()
                && current_size + entry_size > self.policy.max_udp_payload_bytes;
            let would_exceed_count = current_elements.len() >= self.policy.max_messages_per_bundle;
            if would_exceed_bytes || would_exceed_count {
                bundles.push(OscBundle::new(timetag, current_elements));
                current_elements = Vec::new();
                current_size = 16usize;
            }
            current_elements.push(OscPacket::Message(item.message));
            current_size = current_size.saturating_add(entry_size);
            self.stats.flushed_messages = self.stats.flushed_messages.saturating_add(1);
        }

        if !current_elements.is_empty() {
            bundles.push(OscBundle::new(timetag, current_elements));
        }

        self.last_flush_ms = Some(now_ms);
        self.stats.emitted_bundles = self
            .stats
            .emitted_bundles
            .saturating_add(bundles.len() as u64);
        Ok(bundles)
    }
}

#[derive(Debug, Clone)]
pub struct OscUdpFeedbackSession {
    mappings: MappingTable,
    echo: EchoSuppressor,
    scheduler: FeedbackScheduler,
}

impl OscUdpFeedbackSession {
    pub fn new(
        mappings: MappingTable,
        echo_policy: EchoPolicy,
        throttle_policy: ThrottlePolicy,
    ) -> Result<Self, OscProtocolError> {
        let echo = EchoSuppressor::new(echo_policy)?;
        let scheduler = FeedbackScheduler::new(throttle_policy)?;
        Ok(Self {
            mappings,
            echo,
            scheduler,
        })
    }

    pub fn set_touch_state(&mut self, target_id: &str, active: bool) {
        self.echo.set_touch_state(target_id, active);
    }

    pub fn ingest_packet(
        &mut self,
        bytes: &[u8],
        now_ms: u64,
    ) -> Result<Vec<MappedInboundUpdate>, OscProtocolError> {
        let packet = OscPacket::decode(bytes)?;
        let messages = packet.flatten_messages();
        let mut applied = Vec::new();
        for msg in messages {
            let updates = self.mappings.map_inbound_message(msg)?;
            for update in updates {
                self.echo
                    .record_inbound(&update.target_id, update.normalized_value, now_ms);
                applied.push(update);
            }
        }
        Ok(applied)
    }

    pub fn submit_engine_state(
        &mut self,
        target_id: &str,
        domain_value: f64,
        source: ControlSource,
        now_ms: u64,
    ) -> Result<EchoDecision, OscProtocolError> {
        let mapping = self
            .mappings
            .get_by_target(target_id)
            .ok_or_else(|| OscProtocolError::MappingNotFound(target_id.to_owned()))?;
        let (norm, msg) = mapping.encode_outbound_message(domain_value)?;
        let decision = self
            .echo
            .should_emit_outbound(target_id, norm, source, now_ms);
        if decision == EchoDecision::Emit {
            self.scheduler.enqueue(
                mapping.address.clone(),
                mapping.target_id.clone(),
                msg,
                mapping.priority,
                now_ms,
            )?;
        }
        Ok(decision)
    }

    pub fn poll_outbound_datagrams(
        &mut self,
        now_ms: u64,
    ) -> Result<Vec<Vec<u8>>, OscProtocolError> {
        self.echo.prune_expired(now_ms);
        let bundles = self.scheduler.flush_due(now_ms)?;
        let mut datagrams = Vec::with_capacity(bundles.len());
        for bundle in bundles {
            datagrams.push(bundle.encode()?);
        }
        Ok(datagrams)
    }

    pub fn stats(&self) -> FeedbackBatchStats {
        self.scheduler.stats()
    }

    pub fn echo_suppressed_count(&self) -> u64 {
        self.echo.suppressed_count()
    }

    pub fn mapping_count(&self) -> usize {
        self.mappings.len()
    }
}

#[cfg(test)]
mod tests;
