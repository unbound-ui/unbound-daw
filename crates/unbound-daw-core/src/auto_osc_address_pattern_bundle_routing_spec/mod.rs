use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

pub fn osc_bundle_header_bytes() -> &'static [u8] {
    b"#bundle\0"
}

pub fn ntp_immediate_timetag_raw() -> u64 {
    1
}

pub fn default_max_packet_bytes() -> usize {
    1_048_576
}

pub fn default_max_bundle_depth() -> usize {
    16
}

pub fn default_max_bundle_elements() -> usize {
    4_096
}

pub fn default_pattern_limits() -> PatternMatcherLimits {
    PatternMatcherLimits {
        max_recursion_depth: 32,
        max_steps: 4_096,
        max_pattern_len: 512,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OscSpecError {
    EmptyPacket,
    PacketTooLarge { actual: usize, max: usize },
    UnalignedPacketLength { length: usize },
    NonZeroPaddingByte { offset: usize, value: u8 },
    UnterminatedString { offset: usize },
    InvalidUtf8 { offset: usize },
    InvalidAddress { address: String },
    MissingTypeTagPrefix,
    UnsupportedTypeTag { tag: char },
    PrematureEof { needed: usize, remaining: usize },
    TrailingBytes { remaining: usize },
    InvalidBundleHeader,
    InvalidBundleElementSize { size: usize, remaining: usize },
    BundleNestingTooDeep { depth: usize, max: usize },
    BundleElementCountExceeded { count: usize, max: usize },
    BundleChildTimetagEarlierThanParent { parent: u64, child: u64 },
    NonFiniteFloatValue,
    PatternTooLong { length: usize, max: usize },
    InvalidPatternSyntax { detail: String },
    PatternRecursionLimitExceeded { max_depth: usize },
    PatternStepBudgetExceeded { max_steps: usize },
    DuplicateRouteId { route_id: String },
    RouteNotFound { route_id: String },
    InvalidScalingConfig { detail: String },
    IncompatibleOscValue { route_id: String, detail: String },
    IncompatibleDawValue { route_id: String, detail: String },
    InvalidGuardConfig { detail: String },
}

impl fmt::Display for OscSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPacket => write!(f, "数据包不能为空"),
            Self::PacketTooLarge { actual, max } => {
                write!(f, "数据包长度 {actual} 字节超出上限 {max} 字节")
            }
            Self::UnalignedPacketLength { length } => {
                write!(f, "数据包长度 {length} 字节未按 4 字节对齐")
            }
            Self::NonZeroPaddingByte { offset, value } => {
                write!(f, "偏移量 {offset} 处的填充字节必须为零，实际为 {value}")
            }
            Self::UnterminatedString { offset } => {
                write!(f, "偏移量 {offset} 处的字符串缺少零终止符")
            }
            Self::InvalidUtf8 { offset } => {
                write!(f, "偏移量 {offset} 处的字符串包含非法编码字节")
            }
            Self::InvalidAddress { address } => {
                write!(f, "无效的地址路径：{address}")
            }
            Self::MissingTypeTagPrefix => write!(f, "类型标签串必须以逗号开头"),
            Self::UnsupportedTypeTag { tag } => write!(f, "不支持的参数类型标签：{tag}"),
            Self::PrematureEof { needed, remaining } => {
                write!(
                    f,
                    "字节流意外结束：需要 {needed} 字节，仅剩 {remaining} 字节"
                )
            }
            Self::TrailingBytes { remaining } => {
                write!(f, "数据包末尾存在 {remaining} 字节未解析的多余数据")
            }
            Self::InvalidBundleHeader => write!(f, "嵌套包头部标识无效"),
            Self::InvalidBundleElementSize { size, remaining } => {
                write!(
                    f,
                    "嵌套包子元素长度 {size} 无效，剩余可用字节为 {remaining}"
                )
            }
            Self::BundleNestingTooDeep { depth, max } => {
                write!(f, "嵌套包深度 {depth} 超出允许上限 {max}")
            }
            Self::BundleElementCountExceeded { count, max } => {
                write!(f, "嵌套包元素数量 {count} 超出允许上限 {max}")
            }
            Self::BundleChildTimetagEarlierThanParent { parent, child } => {
                write!(f, "子包时间标签 {child} 早于父包时间标签 {parent}")
            }
            Self::NonFiniteFloatValue => write!(f, "浮点数值必须为有限实数"),
            Self::PatternTooLong { length, max } => {
                write!(f, "地址通配模式长度 {length} 超出上限 {max}")
            }
            Self::InvalidPatternSyntax { detail } => {
                write!(f, "地址通配模式语法错误：{detail}")
            }
            Self::PatternRecursionLimitExceeded { max_depth } => {
                write!(f, "地址通配匹配递归深度超出上限 {max_depth}")
            }
            Self::PatternStepBudgetExceeded { max_steps } => {
                write!(f, "地址通配匹配步数超出防回溯预算上限 {max_steps}")
            }
            Self::DuplicateRouteId { route_id } => {
                write!(f, "路由规则标识重复：{route_id}")
            }
            Self::RouteNotFound { route_id } => {
                write!(f, "未找到指定的路由规则：{route_id}")
            }
            Self::InvalidScalingConfig { detail } => {
                write!(f, "参数缩放映射配置无效：{detail}")
            }
            Self::IncompatibleOscValue { route_id, detail } => {
                write!(f, "路由 {route_id} 的输入参数不兼容：{detail}")
            }
            Self::IncompatibleDawValue { route_id, detail } => {
                write!(f, "路由 {route_id} 的宿主参数值不兼容：{detail}")
            }
            Self::InvalidGuardConfig { detail } => {
                write!(f, "防回环与节流配置无效：{detail}")
            }
        }
    }
}

impl std::error::Error for OscSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NtpTimetag(u64);

impl NtpTimetag {
    pub fn immediate() -> Self {
        Self(ntp_immediate_timetag_raw())
    }

    pub fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    pub fn raw(self) -> u64 {
        self.0
    }

    pub fn from_seconds_and_fraction(seconds: u32, fraction: u32) -> Self {
        Self(((seconds as u64) << 32) | (fraction as u64))
    }

    pub fn seconds(self) -> u32 {
        (self.0 >> 32) as u32
    }

    pub fn fraction(self) -> u32 {
        self.0 as u32
    }

    pub fn is_immediate(self) -> bool {
        self.0 == ntp_immediate_timetag_raw()
    }

    pub fn from_millis(millis: u64) -> Self {
        let secs = millis / 1_000;
        let rem_ms = millis % 1_000;
        let clamped_secs = if secs > u32::MAX as u64 {
            u32::MAX
        } else {
            secs as u32
        };
        let frac = ((rem_ms as u128) << 32) / 1_000;
        Self::from_seconds_and_fraction(clamped_secs, frac as u32)
    }

    pub fn to_millis(self) -> u64 {
        let secs_ms = (self.seconds() as u64).saturating_mul(1_000);
        let frac_ms = (((self.fraction() as u128) * 1_000) >> 32) as u64;
        secs_ms.saturating_add(frac_ms)
    }

    pub fn saturating_diff_ms(self, earlier: Self) -> u64 {
        self.to_millis().saturating_sub(earlier.to_millis())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodecLimits {
    pub max_packet_bytes: usize,
    pub max_bundle_depth: usize,
    pub max_bundle_elements: usize,
}

impl Default for CodecLimits {
    fn default() -> Self {
        Self {
            max_packet_bytes: default_max_packet_bytes(),
            max_bundle_depth: default_max_bundle_depth(),
            max_bundle_elements: default_max_bundle_elements(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum OscArg {
    Int(i32),
    Float(f32),
    String(String),
    Blob(Vec<u8>),
    True,
    False,
    Nil,
    Impulse,
}

impl OscArg {
    pub fn type_tag(&self) -> char {
        match self {
            Self::Int(_) => 'i',
            Self::Float(_) => 'f',
            Self::String(_) => 's',
            Self::Blob(_) => 'b',
            Self::True => 'T',
            Self::False => 'F',
            Self::Nil => 'N',
            Self::Impulse => 'I',
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OscMessage {
    pub address: String,
    pub args: Vec<OscArg>,
}

impl OscMessage {
    pub fn new(address: impl Into<String>, args: Vec<OscArg>) -> Result<Self, OscSpecError> {
        let address = address.into();
        validate_message_address(&address)?;
        Ok(Self { address, args })
    }

    pub fn type_tag_string(&self) -> String {
        let mut s = String::with_capacity(self.args.len() + 1);
        s.push(',');
        for arg in &self.args {
            s.push(arg.type_tag());
        }
        s
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OscBundle {
    pub timetag: NtpTimetag,
    pub elements: Vec<OscPacket>,
}

impl OscBundle {
    pub fn new(timetag: NtpTimetag, elements: Vec<OscPacket>) -> Self {
        Self { timetag, elements }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum OscPacket {
    Message(OscMessage),
    Bundle(OscBundle),
}

fn validate_message_address(address: &str) -> Result<(), OscSpecError> {
    if !address.starts_with('/') {
        return Err(OscSpecError::InvalidAddress {
            address: address.to_string(),
        });
    }
    for ch in address.chars() {
        if ch == '\0' || ch == ' ' || ch == '#' || ch.is_control() {
            return Err(OscSpecError::InvalidAddress {
                address: address.to_string(),
            });
        }
    }
    Ok(())
}

fn validate_concrete_address(address: &str) -> Result<(), OscSpecError> {
    validate_message_address(address)?;
    if address.len() > 1 && address.ends_with('/') {
        return Err(OscSpecError::InvalidAddress {
            address: address.to_string(),
        });
    }
    let mut prev_slash = false;
    for ch in address.chars() {
        if matches!(ch, '?' | '*' | '[' | ']' | '{' | '}' | ',') {
            return Err(OscSpecError::InvalidAddress {
                address: address.to_string(),
            });
        }
        if ch == '/' {
            if prev_slash {
                return Err(OscSpecError::InvalidAddress {
                    address: address.to_string(),
                });
            }
            prev_slash = true;
        } else {
            prev_slash = false;
        }
    }
    Ok(())
}

fn pad4_len(len: usize) -> usize {
    (4 - (len % 4)) % 4
}

fn write_osc_string(buf: &mut Vec<u8>, s: &str) -> Result<(), OscSpecError> {
    if s.as_bytes().contains(&0) {
        return Err(OscSpecError::InvalidUtf8 { offset: buf.len() });
    }
    buf.extend_from_slice(s.as_bytes());
    buf.push(0);
    let pad = pad4_len(buf.len());
    for _ in 0..pad {
        buf.push(0);
    }
    Ok(())
}

fn read_osc_string(bytes: &[u8], cursor: &mut usize) -> Result<String, OscSpecError> {
    let start = *cursor;
    let slice = &bytes[start..];
    let nul_rel = match slice.iter().position(|b| *b == 0) {
        Some(pos) => pos,
        None => return Err(OscSpecError::UnterminatedString { offset: start }),
    };
    let text = match std::str::from_utf8(&slice[..nul_rel]) {
        Ok(valid) => valid.to_string(),
        Err(_) => return Err(OscSpecError::InvalidUtf8 { offset: start }),
    };
    let consumed_with_nul = nul_rel + 1;
    let pad = pad4_len(consumed_with_nul);
    let total = consumed_with_nul + pad;
    if total > slice.len() {
        return Err(OscSpecError::PrematureEof {
            needed: total,
            remaining: slice.len(),
        });
    }
    for i in consumed_with_nul..total {
        if slice[i] != 0 {
            return Err(OscSpecError::NonZeroPaddingByte {
                offset: start + i,
                value: slice[i],
            });
        }
    }
    *cursor = start + total;
    Ok(text)
}

fn read_exact_4(bytes: &[u8], cursor: &mut usize) -> Result<[u8; 4], OscSpecError> {
    let remaining = bytes.len().saturating_sub(*cursor);
    if remaining < 4 {
        return Err(OscSpecError::PrematureEof {
            needed: 4,
            remaining,
        });
    }
    let out = [
        bytes[*cursor],
        bytes[*cursor + 1],
        bytes[*cursor + 2],
        bytes[*cursor + 3],
    ];
    *cursor += 4;
    Ok(out)
}

fn read_exact_8(bytes: &[u8], cursor: &mut usize) -> Result<[u8; 8], OscSpecError> {
    let remaining = bytes.len().saturating_sub(*cursor);
    if remaining < 8 {
        return Err(OscSpecError::PrematureEof {
            needed: 8,
            remaining,
        });
    }
    let out = [
        bytes[*cursor],
        bytes[*cursor + 1],
        bytes[*cursor + 2],
        bytes[*cursor + 3],
        bytes[*cursor + 4],
        bytes[*cursor + 5],
        bytes[*cursor + 6],
        bytes[*cursor + 7],
    ];
    *cursor += 8;
    Ok(out)
}

pub fn encode_packet(packet: &OscPacket) -> Result<Vec<u8>, OscSpecError> {
    encode_packet_with_limits(packet, CodecLimits::default())
}

pub fn encode_packet_with_limits(
    packet: &OscPacket,
    limits: CodecLimits,
) -> Result<Vec<u8>, OscSpecError> {
    let mut out = Vec::new();
    encode_packet_inner(packet, limits, 0, &mut out)?;
    if out.len() > limits.max_packet_bytes {
        return Err(OscSpecError::PacketTooLarge {
            actual: out.len(),
            max: limits.max_packet_bytes,
        });
    }
    Ok(out)
}

fn encode_packet_inner(
    packet: &OscPacket,
    limits: CodecLimits,
    depth: usize,
    out: &mut Vec<u8>,
) -> Result<(), OscSpecError> {
    match packet {
        OscPacket::Message(msg) => encode_message_into(msg, out),
        OscPacket::Bundle(bundle) => encode_bundle_into(bundle, limits, depth, out),
    }
}

pub fn encode_message(message: &OscMessage) -> Result<Vec<u8>, OscSpecError> {
    let mut out = Vec::new();
    encode_message_into(message, &mut out)?;
    Ok(out)
}

fn encode_message_into(message: &OscMessage, out: &mut Vec<u8>) -> Result<(), OscSpecError> {
    validate_message_address(&message.address)?;
    write_osc_string(out, &message.address)?;
    let tags = message.type_tag_string();
    write_osc_string(out, &tags)?;
    for arg in &message.args {
        match arg {
            OscArg::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
            OscArg::Float(v) => {
                if !v.is_finite() {
                    return Err(OscSpecError::NonFiniteFloatValue);
                }
                out.extend_from_slice(&v.to_be_bytes());
            }
            OscArg::String(s) => write_osc_string(out, s)?,
            OscArg::Blob(data) => {
                let len = match u32::try_from(data.len()) {
                    Ok(v) => v,
                    Err(_) => {
                        return Err(OscSpecError::PacketTooLarge {
                            actual: data.len(),
                            max: u32::MAX as usize,
                        });
                    }
                };
                out.extend_from_slice(&len.to_be_bytes());
                out.extend_from_slice(data);
                let pad = pad4_len(data.len());
                for _ in 0..pad {
                    out.push(0);
                }
            }
            OscArg::True | OscArg::False | OscArg::Nil | OscArg::Impulse => {}
        }
    }
    Ok(())
}

pub fn encode_bundle(bundle: &OscBundle) -> Result<Vec<u8>, OscSpecError> {
    let mut out = Vec::new();
    encode_bundle_into(bundle, CodecLimits::default(), 0, &mut out)?;
    Ok(out)
}

fn encode_bundle_into(
    bundle: &OscBundle,
    limits: CodecLimits,
    depth: usize,
    out: &mut Vec<u8>,
) -> Result<(), OscSpecError> {
    if depth >= limits.max_bundle_depth {
        return Err(OscSpecError::BundleNestingTooDeep {
            depth: depth + 1,
            max: limits.max_bundle_depth,
        });
    }
    if bundle.elements.len() > limits.max_bundle_elements {
        return Err(OscSpecError::BundleElementCountExceeded {
            count: bundle.elements.len(),
            max: limits.max_bundle_elements,
        });
    }
    out.extend_from_slice(osc_bundle_header_bytes());
    out.extend_from_slice(&bundle.timetag.raw().to_be_bytes());
    for elem in &bundle.elements {
        let mut child_buf = Vec::new();
        encode_packet_inner(elem, limits, depth + 1, &mut child_buf)?;
        let elem_len = match u32::try_from(child_buf.len()) {
            Ok(v) => v,
            Err(_) => {
                return Err(OscSpecError::PacketTooLarge {
                    actual: child_buf.len(),
                    max: limits.max_packet_bytes,
                });
            }
        };
        out.extend_from_slice(&elem_len.to_be_bytes());
        out.extend_from_slice(&child_buf);
        if out.len() > limits.max_packet_bytes {
            return Err(OscSpecError::PacketTooLarge {
                actual: out.len(),
                max: limits.max_packet_bytes,
            });
        }
    }
    Ok(())
}

pub fn decode_packet(bytes: &[u8]) -> Result<OscPacket, OscSpecError> {
    decode_packet_with_limits(bytes, CodecLimits::default())
}

pub fn decode_packet_with_limits(
    bytes: &[u8],
    limits: CodecLimits,
) -> Result<OscPacket, OscSpecError> {
    if bytes.is_empty() {
        return Err(OscSpecError::EmptyPacket);
    }
    if bytes.len() > limits.max_packet_bytes {
        return Err(OscSpecError::PacketTooLarge {
            actual: bytes.len(),
            max: limits.max_packet_bytes,
        });
    }
    if bytes.len() % 4 != 0 {
        return Err(OscSpecError::UnalignedPacketLength {
            length: bytes.len(),
        });
    }
    decode_packet_inner(bytes, limits, 0)
}

fn decode_packet_inner(
    bytes: &[u8],
    limits: CodecLimits,
    depth: usize,
) -> Result<OscPacket, OscSpecError> {
    if bytes.starts_with(osc_bundle_header_bytes()) {
        let bundle = decode_bundle_inner(bytes, limits, depth)?;
        Ok(OscPacket::Bundle(bundle))
    } else if bytes.starts_with(b"#") {
        Err(OscSpecError::InvalidBundleHeader)
    } else {
        let msg = decode_message(bytes)?;
        Ok(OscPacket::Message(msg))
    }
}

pub fn decode_message(bytes: &[u8]) -> Result<OscMessage, OscSpecError> {
    if bytes.is_empty() {
        return Err(OscSpecError::EmptyPacket);
    }
    if bytes.len() % 4 != 0 {
        return Err(OscSpecError::UnalignedPacketLength {
            length: bytes.len(),
        });
    }
    let mut cursor = 0usize;
    let address = read_osc_string(bytes, &mut cursor)?;
    validate_message_address(&address)?;
    let type_tags = read_osc_string(bytes, &mut cursor)?;
    let mut tag_chars = type_tags.chars();
    match tag_chars.next() {
        Some(',') => {}
        _ => return Err(OscSpecError::MissingTypeTagPrefix),
    }
    let mut args = Vec::new();
    for tag in tag_chars {
        match tag {
            'i' => {
                let raw = read_exact_4(bytes, &mut cursor)?;
                args.push(OscArg::Int(i32::from_be_bytes(raw)));
            }
            'f' => {
                let raw = read_exact_4(bytes, &mut cursor)?;
                let val = f32::from_be_bytes(raw);
                if !val.is_finite() {
                    return Err(OscSpecError::NonFiniteFloatValue);
                }
                args.push(OscArg::Float(val));
            }
            's' => {
                let text = read_osc_string(bytes, &mut cursor)?;
                args.push(OscArg::String(text));
            }
            'b' => {
                let len_raw = read_exact_4(bytes, &mut cursor)?;
                let blob_len = u32::from_be_bytes(len_raw) as usize;
                let pad = pad4_len(blob_len);
                let total = match blob_len.checked_add(pad) {
                    Some(v) => v,
                    None => {
                        return Err(OscSpecError::PrematureEof {
                            needed: blob_len,
                            remaining: bytes.len().saturating_sub(cursor),
                        });
                    }
                };
                let remaining = bytes.len().saturating_sub(cursor);
                if total > remaining {
                    return Err(OscSpecError::PrematureEof {
                        needed: total,
                        remaining,
                    });
                }
                let data = bytes[cursor..cursor + blob_len].to_vec();
                for i in 0..pad {
                    let b = bytes[cursor + blob_len + i];
                    if b != 0 {
                        return Err(OscSpecError::NonZeroPaddingByte {
                            offset: cursor + blob_len + i,
                            value: b,
                        });
                    }
                }
                cursor += total;
                args.push(OscArg::Blob(data));
            }
            'T' => args.push(OscArg::True),
            'F' => args.push(OscArg::False),
            'N' => args.push(OscArg::Nil),
            'I' => args.push(OscArg::Impulse),
            other => return Err(OscSpecError::UnsupportedTypeTag { tag: other }),
        }
    }
    if cursor != bytes.len() {
        return Err(OscSpecError::TrailingBytes {
            remaining: bytes.len() - cursor,
        });
    }
    Ok(OscMessage { address, args })
}

pub fn decode_bundle(bytes: &[u8]) -> Result<OscBundle, OscSpecError> {
    decode_bundle_inner(bytes, CodecLimits::default(), 0)
}

fn decode_bundle_inner(
    bytes: &[u8],
    limits: CodecLimits,
    depth: usize,
) -> Result<OscBundle, OscSpecError> {
    if depth >= limits.max_bundle_depth {
        return Err(OscSpecError::BundleNestingTooDeep {
            depth: depth + 1,
            max: limits.max_bundle_depth,
        });
    }
    if bytes.len() < 16 {
        return Err(OscSpecError::PrematureEof {
            needed: 16,
            remaining: bytes.len(),
        });
    }
    if &bytes[..8] != osc_bundle_header_bytes() {
        return Err(OscSpecError::InvalidBundleHeader);
    }
    let mut cursor = 8usize;
    let tt_raw = read_exact_8(bytes, &mut cursor)?;
    let timetag = NtpTimetag::from_raw(u64::from_be_bytes(tt_raw));
    let mut elements = Vec::new();
    while cursor < bytes.len() {
        if elements.len() >= limits.max_bundle_elements {
            return Err(OscSpecError::BundleElementCountExceeded {
                count: elements.len() + 1,
                max: limits.max_bundle_elements,
            });
        }
        let size_raw = read_exact_4(bytes, &mut cursor)?;
        let elem_size = u32::from_be_bytes(size_raw) as usize;
        let remaining = bytes.len().saturating_sub(cursor);
        if elem_size == 0 || elem_size % 4 != 0 || elem_size > remaining {
            return Err(OscSpecError::InvalidBundleElementSize {
                size: elem_size,
                remaining,
            });
        }
        let elem_slice = &bytes[cursor..cursor + elem_size];
        cursor += elem_size;
        let elem = decode_packet_inner(elem_slice, limits, depth + 1)?;
        elements.push(elem);
    }
    Ok(OscBundle { timetag, elements })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternMatcherLimits {
    pub max_recursion_depth: usize,
    pub max_steps: usize,
    pub max_pattern_len: usize,
}

impl Default for PatternMatcherLimits {
    fn default() -> Self {
        default_pattern_limits()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CharClassItem {
    Single(char),
    Range(char, char),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum SegmentAtom {
    Literal(char),
    AnySingle,
    AnySeq,
    CharClass {
        negated: bool,
        items: Vec<CharClassItem>,
    },
    Alternatives(Vec<Vec<SegmentAtom>>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum PathToken {
    DoubleSlash,
    Segment(Vec<SegmentAtom>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OscAddressPattern {
    raw: String,
    tokens: Vec<PathToken>,
    limits: PatternMatcherLimits,
}

struct MatchBudget {
    max_depth: usize,
    max_steps: usize,
    steps: usize,
}

impl MatchBudget {
    fn new(limits: PatternMatcherLimits) -> Self {
        Self {
            max_depth: limits.max_recursion_depth,
            max_steps: limits.max_steps,
            steps: 0,
        }
    }

    fn tick(&mut self, depth: usize) -> Result<(), OscSpecError> {
        if depth > self.max_depth {
            return Err(OscSpecError::PatternRecursionLimitExceeded {
                max_depth: self.max_depth,
            });
        }
        self.steps += 1;
        if self.steps > self.max_steps {
            return Err(OscSpecError::PatternStepBudgetExceeded {
                max_steps: self.max_steps,
            });
        }
        Ok(())
    }
}

impl OscAddressPattern {
    pub fn parse(pattern: &str, limits: PatternMatcherLimits) -> Result<Self, OscSpecError> {
        if pattern.is_empty() {
            return Err(OscSpecError::InvalidPatternSyntax {
                detail: "通配模式不能为空".to_string(),
            });
        }
        if pattern.len() > limits.max_pattern_len {
            return Err(OscSpecError::PatternTooLong {
                length: pattern.len(),
                max: limits.max_pattern_len,
            });
        }
        if !pattern.starts_with('/') {
            return Err(OscSpecError::InvalidPatternSyntax {
                detail: "通配模式必须以斜杠开头".to_string(),
            });
        }
        for ch in pattern.chars() {
            if ch == '\0' || ch == ' ' || ch == '#' || ch.is_control() {
                return Err(OscSpecError::InvalidPatternSyntax {
                    detail: "通配模式包含非法空白或控制字符".to_string(),
                });
            }
        }
        let chars: Vec<char> = pattern.chars().collect();
        let mut idx = 0usize;
        let mut tokens = Vec::new();
        while idx < chars.len() {
            if chars[idx] != '/' {
                return Err(OscSpecError::InvalidPatternSyntax {
                    detail: "路径段之间缺少斜杠分隔符".to_string(),
                });
            }
            if idx + 1 < chars.len() && chars[idx + 1] == '/' {
                if idx + 2 < chars.len() && chars[idx + 2] == '/' {
                    return Err(OscSpecError::InvalidPatternSyntax {
                        detail: "不允许连续出现三个及以上斜杠".to_string(),
                    });
                }
                tokens.push(PathToken::DoubleSlash);
                idx += 2;
                if idx < chars.len() {
                    let seg = parse_segment_atoms(&chars, &mut idx, 0, limits.max_recursion_depth)?;
                    if seg.is_empty() {
                        return Err(OscSpecError::InvalidPatternSyntax {
                            detail: "跨层通配后存在空路径段".to_string(),
                        });
                    }
                    tokens.push(PathToken::Segment(seg));
                }
            } else {
                idx += 1;
                if idx == chars.len() {
                    return Err(OscSpecError::InvalidPatternSyntax {
                        detail: "通配模式不能以单独斜杠结尾".to_string(),
                    });
                }
                let seg = parse_segment_atoms(&chars, &mut idx, 0, limits.max_recursion_depth)?;
                if seg.is_empty() {
                    return Err(OscSpecError::InvalidPatternSyntax {
                        detail: "路径段不能为空".to_string(),
                    });
                }
                tokens.push(PathToken::Segment(seg));
            }
        }
        Ok(Self {
            raw: pattern.to_string(),
            tokens,
            limits,
        })
    }

    pub fn raw(&self) -> &str {
        &self.raw
    }

    pub fn matches(&self, address: &str) -> Result<bool, OscSpecError> {
        validate_concrete_address(address)?;
        let segments: Vec<Vec<char>> = if address == "/" {
            Vec::new()
        } else {
            address[1..]
                .split('/')
                .map(|s| s.chars().collect())
                .collect()
        };
        let mut budget = MatchBudget::new(self.limits);
        match_path_tokens(&self.tokens, &segments, 0, &mut budget)
    }
}

pub fn match_osc_address_pattern(
    pattern: &str,
    address: &str,
    limits: PatternMatcherLimits,
) -> Result<bool, OscSpecError> {
    let compiled = OscAddressPattern::parse(pattern, limits)?;
    compiled.matches(address)
}

fn parse_segment_atoms(
    chars: &[char],
    idx: &mut usize,
    depth: usize,
    max_depth: usize,
) -> Result<Vec<SegmentAtom>, OscSpecError> {
    if depth > max_depth {
        return Err(OscSpecError::PatternRecursionLimitExceeded { max_depth });
    }
    let mut atoms = Vec::new();
    while *idx < chars.len() {
        let ch = chars[*idx];
        if ch == '/' {
            break;
        }
        if depth > 0 && (ch == ',' || ch == '}') {
            break;
        }
        match ch {
            '?' => {
                atoms.push(SegmentAtom::AnySingle);
                *idx += 1;
            }
            '*' => {
                if !matches!(atoms.last(), Some(SegmentAtom::AnySeq)) {
                    atoms.push(SegmentAtom::AnySeq);
                }
                *idx += 1;
            }
            '[' => {
                *idx += 1;
                let atom = parse_char_class(chars, idx)?;
                atoms.push(atom);
            }
            ']' => {
                return Err(OscSpecError::InvalidPatternSyntax {
                    detail: "存在未匹配的右方括号".to_string(),
                });
            }
            '{' => {
                *idx += 1;
                let atom = parse_brace_alternatives(chars, idx, depth + 1, max_depth)?;
                atoms.push(atom);
            }
            '}' => {
                return Err(OscSpecError::InvalidPatternSyntax {
                    detail: "存在未匹配的右花括号".to_string(),
                });
            }
            ',' => {
                return Err(OscSpecError::InvalidPatternSyntax {
                    detail: "逗号仅允许出现在花括号集合内".to_string(),
                });
            }
            other => {
                atoms.push(SegmentAtom::Literal(other));
                *idx += 1;
            }
        }
    }
    Ok(atoms)
}

fn parse_char_class(chars: &[char], idx: &mut usize) -> Result<SegmentAtom, OscSpecError> {
    let mut negated = false;
    if *idx < chars.len() && chars[*idx] == '!' {
        negated = true;
        *idx += 1;
    }
    let mut items = Vec::new();
    let mut closed = false;
    while *idx < chars.len() {
        let ch = chars[*idx];
        if ch == ']' {
            *idx += 1;
            closed = true;
            break;
        }
        if ch == '/' {
            return Err(OscSpecError::InvalidPatternSyntax {
                detail: "字符类内不允许包含斜杠".to_string(),
            });
        }
        if *idx + 2 < chars.len() && chars[*idx + 1] == '-' && chars[*idx + 2] != ']' {
            let start = ch;
            let end = chars[*idx + 2];
            if end == '/' {
                return Err(OscSpecError::InvalidPatternSyntax {
                    detail: "字符类范围终点不允许为斜杠".to_string(),
                });
            }
            if start > end {
                return Err(OscSpecError::InvalidPatternSyntax {
                    detail: "字符类范围起点大于终点".to_string(),
                });
            }
            items.push(CharClassItem::Range(start, end));
            *idx += 3;
        } else {
            items.push(CharClassItem::Single(ch));
            *idx += 1;
        }
    }
    if !closed {
        return Err(OscSpecError::InvalidPatternSyntax {
            detail: "字符类缺少闭合右方括号".to_string(),
        });
    }
    if items.is_empty() {
        return Err(OscSpecError::InvalidPatternSyntax {
            detail: "字符类不能为空".to_string(),
        });
    }
    Ok(SegmentAtom::CharClass { negated, items })
}

fn parse_brace_alternatives(
    chars: &[char],
    idx: &mut usize,
    depth: usize,
    max_depth: usize,
) -> Result<SegmentAtom, OscSpecError> {
    if depth > max_depth {
        return Err(OscSpecError::PatternRecursionLimitExceeded { max_depth });
    }
    let mut branches = Vec::new();
    loop {
        let branch = parse_segment_atoms(chars, idx, depth, max_depth)?;
        if branch.is_empty() {
            return Err(OscSpecError::InvalidPatternSyntax {
                detail: "花括号集合中不允许出现空分支".to_string(),
            });
        }
        branches.push(branch);
        if *idx >= chars.len() {
            return Err(OscSpecError::InvalidPatternSyntax {
                detail: "花括号集合缺少闭合右花括号".to_string(),
            });
        }
        match chars[*idx] {
            ',' => {
                *idx += 1;
            }
            '}' => {
                *idx += 1;
                break;
            }
            '/' => {
                return Err(OscSpecError::InvalidPatternSyntax {
                    detail: "花括号集合内不允许跨越斜杠".to_string(),
                });
            }
            _ => {
                return Err(OscSpecError::InvalidPatternSyntax {
                    detail: "花括号集合存在意外字符".to_string(),
                });
            }
        }
    }
    Ok(SegmentAtom::Alternatives(branches))
}

fn match_path_tokens(
    tokens: &[PathToken],
    segments: &[Vec<char>],
    depth: usize,
    budget: &mut MatchBudget,
) -> Result<bool, OscSpecError> {
    budget.tick(depth)?;
    if tokens.is_empty() {
        return Ok(segments.is_empty());
    }
    match &tokens[0] {
        PathToken::DoubleSlash => {
            if match_path_tokens(&tokens[1..], segments, depth + 1, budget)? {
                return Ok(true);
            }
            if !segments.is_empty() {
                return match_path_tokens(tokens, &segments[1..], depth + 1, budget);
            }
            Ok(false)
        }
        PathToken::Segment(atoms) => {
            if segments.is_empty() {
                return Ok(false);
            }
            let seg_matched =
                match_atom_slices(&[atoms.as_slice()], &segments[0], depth + 1, budget)?;
            if seg_matched {
                match_path_tokens(&tokens[1..], &segments[1..], depth + 1, budget)
            } else {
                Ok(false)
            }
        }
    }
}

fn match_atom_slices(
    slices: &[&[SegmentAtom]],
    chars: &[char],
    depth: usize,
    budget: &mut MatchBudget,
) -> Result<bool, OscSpecError> {
    budget.tick(depth)?;
    if slices.is_empty() {
        return Ok(chars.is_empty());
    }
    if slices[0].is_empty() {
        return match_atom_slices(&slices[1..], chars, depth + 1, budget);
    }
    let head = &slices[0][0];
    let tail = &slices[0][1..];
    let rest = &slices[1..];
    match head {
        SegmentAtom::Literal(ch) => {
            if chars.first() == Some(ch) {
                let next = build_next_slices(tail, rest);
                match_atom_slices(&next, &chars[1..], depth + 1, budget)
            } else {
                Ok(false)
            }
        }
        SegmentAtom::AnySingle => {
            if chars.is_empty() {
                Ok(false)
            } else {
                let next = build_next_slices(tail, rest);
                match_atom_slices(&next, &chars[1..], depth + 1, budget)
            }
        }
        SegmentAtom::AnySeq => {
            let next = build_next_slices(tail, rest);
            if match_atom_slices(&next, chars, depth + 1, budget)? {
                return Ok(true);
            }
            if !chars.is_empty() {
                return match_atom_slices(slices, &chars[1..], depth + 1, budget);
            }
            Ok(false)
        }
        SegmentAtom::CharClass { negated, items } => match chars.first() {
            Some(c) => {
                let mut hit = false;
                for item in items {
                    match item {
                        CharClassItem::Single(s) if s == c => {
                            hit = true;
                            break;
                        }
                        CharClassItem::Range(a, b) if c >= a && c <= b => {
                            hit = true;
                            break;
                        }
                        _ => {}
                    }
                }
                let matched = if *negated { !hit } else { hit };
                if matched {
                    let next = build_next_slices(tail, rest);
                    match_atom_slices(&next, &chars[1..], depth + 1, budget)
                } else {
                    Ok(false)
                }
            }
            None => Ok(false),
        },
        SegmentAtom::Alternatives(branches) => {
            for branch in branches {
                let mut next = Vec::with_capacity(rest.len() + 2);
                next.push(branch.as_slice());
                if !tail.is_empty() {
                    next.push(tail);
                }
                next.extend_from_slice(rest);
                if match_atom_slices(&next, chars, depth + 1, budget)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    }
}

fn build_next_slices<'a>(
    tail: &'a [SegmentAtom],
    rest: &[&'a [SegmentAtom]],
) -> Vec<&'a [SegmentAtom]> {
    let mut out = Vec::with_capacity(rest.len() + 1);
    if !tail.is_empty() {
        out.push(tail);
    }
    out.extend_from_slice(rest);
    out
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DawParamTarget {
    pub track_id: String,
    pub plugin_id: Option<String>,
    pub param_id: String,
}

impl DawParamTarget {
    pub fn new(
        track_id: impl Into<String>,
        plugin_id: Option<String>,
        param_id: impl Into<String>,
    ) -> Self {
        Self {
            track_id: track_id.into(),
            plugin_id,
            param_id: param_id.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DawParamValue {
    Float(f64),
    Int(i32),
    Bool(bool),
    EnumVariant(String),
    Trigger,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OscEnumKey {
    Int(i32),
    String(String),
    Bool(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub enum OscValueScaling {
    Linear {
        osc_min: f64,
        osc_max: f64,
        param_min: f64,
        param_max: f64,
        invert: bool,
        clamp: bool,
    },
    Logarithmic {
        osc_min: f64,
        osc_max: f64,
        param_min: f64,
        param_max: f64,
        curve: f64,
        invert: bool,
        clamp: bool,
    },
    DiscreteEnum {
        mappings: BTreeMap<OscEnumKey, String>,
    },
    BooleanToggle {
        invert: bool,
    },
    ImpulseTrigger,
}

impl OscValueScaling {
    fn validate(&self) -> Result<(), OscSpecError> {
        match self {
            Self::Linear {
                osc_min,
                osc_max,
                param_min,
                param_max,
                ..
            } => {
                if !osc_min.is_finite()
                    || !osc_max.is_finite()
                    || !param_min.is_finite()
                    || !param_max.is_finite()
                {
                    return Err(OscSpecError::InvalidScalingConfig {
                        detail: "线性映射边界必须为有限实数".to_string(),
                    });
                }
                if osc_max <= osc_min {
                    return Err(OscSpecError::InvalidScalingConfig {
                        detail: "输入范围最大值必须大于最小值".to_string(),
                    });
                }
                if param_max <= param_min {
                    return Err(OscSpecError::InvalidScalingConfig {
                        detail: "目标参数最大值必须大于最小值".to_string(),
                    });
                }
                Ok(())
            }
            Self::Logarithmic {
                osc_min,
                osc_max,
                param_min,
                param_max,
                curve,
                ..
            } => {
                if !osc_min.is_finite()
                    || !osc_max.is_finite()
                    || !param_min.is_finite()
                    || !param_max.is_finite()
                    || !curve.is_finite()
                {
                    return Err(OscSpecError::InvalidScalingConfig {
                        detail: "对数映射参数必须为有限实数".to_string(),
                    });
                }
                if osc_max <= osc_min {
                    return Err(OscSpecError::InvalidScalingConfig {
                        detail: "输入范围最大值必须大于最小值".to_string(),
                    });
                }
                if *param_min <= 0.0 || param_max <= param_min {
                    return Err(OscSpecError::InvalidScalingConfig {
                        detail: "对数映射目标参数下限必须大于零且上限大于下限".to_string(),
                    });
                }
                if *curve <= 0.0 {
                    return Err(OscSpecError::InvalidScalingConfig {
                        detail: "对数曲线指数必须大于零".to_string(),
                    });
                }
                Ok(())
            }
            Self::DiscreteEnum { mappings } => {
                if mappings.is_empty() {
                    return Err(OscSpecError::InvalidScalingConfig {
                        detail: "离散枚举映射表不能为空".to_string(),
                    });
                }
                let mut seen = BTreeSet::new();
                for variant in mappings.values() {
                    if variant.is_empty() {
                        return Err(OscSpecError::InvalidScalingConfig {
                            detail: "离散枚举目标值不能为空字符串".to_string(),
                        });
                    }
                    if !seen.insert(variant.clone()) {
                        return Err(OscSpecError::InvalidScalingConfig {
                            detail: format!("离散枚举目标值存在重复映射：{variant}"),
                        });
                    }
                }
                Ok(())
            }
            Self::BooleanToggle { .. } | Self::ImpulseTrigger => Ok(()),
        }
    }

    pub fn map_inbound(
        &self,
        route_id: &str,
        args: &[OscArg],
    ) -> Result<DawParamValue, OscSpecError> {
        match self {
            Self::Linear {
                osc_min,
                osc_max,
                param_min,
                param_max,
                invert,
                clamp,
            } => {
                let raw = extract_numeric_arg(route_id, args)?;
                let norm = normalize_range(route_id, raw, *osc_min, *osc_max, *clamp)?;
                let t = if *invert { 1.0 - norm } else { norm };
                Ok(DawParamValue::Float(
                    param_min + t * (param_max - param_min),
                ))
            }
            Self::Logarithmic {
                osc_min,
                osc_max,
                param_min,
                param_max,
                curve,
                invert,
                clamp,
            } => {
                let raw = extract_numeric_arg(route_id, args)?;
                let norm = normalize_range(route_id, raw, *osc_min, *osc_max, *clamp)?;
                let t = if *invert { 1.0 - norm } else { norm };
                let shaped = t.powf(*curve);
                let val = param_min * (param_max / param_min).powf(shaped);
                Ok(DawParamValue::Float(val))
            }
            Self::DiscreteEnum { mappings } => {
                let key = extract_enum_key(route_id, args)?;
                match mappings.get(&key) {
                    Some(variant) => Ok(DawParamValue::EnumVariant(variant.clone())),
                    None => Err(OscSpecError::IncompatibleOscValue {
                        route_id: route_id.to_string(),
                        detail: "输入枚举值未在映射表中定义".to_string(),
                    }),
                }
            }
            Self::BooleanToggle { invert } => {
                let b = extract_bool_arg(route_id, args)?;
                Ok(DawParamValue::Bool(if *invert { !b } else { b }))
            }
            Self::ImpulseTrigger => match args.first() {
                Some(OscArg::Impulse) | None => Ok(DawParamValue::Trigger),
                Some(OscArg::True) => Ok(DawParamValue::Trigger),
                Some(OscArg::Int(v)) if *v != 0 => Ok(DawParamValue::Trigger),
                Some(OscArg::Float(v)) if *v > 0.0 => Ok(DawParamValue::Trigger),
                _ => Err(OscSpecError::IncompatibleOscValue {
                    route_id: route_id.to_string(),
                    detail: "触发器路由仅接受脉冲、真值或正数参数".to_string(),
                }),
            },
        }
    }

    pub fn map_outbound(
        &self,
        route_id: &str,
        value: &DawParamValue,
    ) -> Result<Vec<OscArg>, OscSpecError> {
        match self {
            Self::Linear {
                osc_min,
                osc_max,
                param_min,
                param_max,
                invert,
                clamp,
            } => {
                let num = extract_daw_numeric(route_id, value)?;
                let norm = normalize_range(route_id, num, *param_min, *param_max, *clamp)?;
                let t = if *invert { 1.0 - norm } else { norm };
                let out = osc_min + t * (osc_max - osc_min);
                Ok(vec![OscArg::Float(out as f32)])
            }
            Self::Logarithmic {
                osc_min,
                osc_max,
                param_min,
                param_max,
                curve,
                invert,
                clamp,
            } => {
                let num = extract_daw_numeric(route_id, value)?;
                let bounded = if *clamp {
                    num.clamp(*param_min, *param_max)
                } else if num < *param_min || num > *param_max {
                    return Err(OscSpecError::IncompatibleDawValue {
                        route_id: route_id.to_string(),
                        detail: "宿主参数值超出对数映射区间".to_string(),
                    });
                } else {
                    num
                };
                let ratio =
                    ((bounded / param_min).ln() / (param_max / param_min).ln()).clamp(0.0, 1.0);
                let uncurved = ratio.powf(1.0 / curve);
                let t = if *invert { 1.0 - uncurved } else { uncurved };
                let out = osc_min + t * (osc_max - osc_min);
                Ok(vec![OscArg::Float(out as f32)])
            }
            Self::DiscreteEnum { mappings } => {
                let variant = match value {
                    DawParamValue::EnumVariant(v) => v,
                    _ => {
                        return Err(OscSpecError::IncompatibleDawValue {
                            route_id: route_id.to_string(),
                            detail: "离散枚举路由需要枚举变体值".to_string(),
                        });
                    }
                };
                for (k, v) in mappings {
                    if v == variant {
                        let arg = match k {
                            OscEnumKey::Int(i) => OscArg::Int(*i),
                            OscEnumKey::String(s) => OscArg::String(s.clone()),
                            OscEnumKey::Bool(true) => OscArg::True,
                            OscEnumKey::Bool(false) => OscArg::False,
                        };
                        return Ok(vec![arg]);
                    }
                }
                Err(OscSpecError::IncompatibleDawValue {
                    route_id: route_id.to_string(),
                    detail: format!("枚举变体未在映射表中定义：{variant}"),
                })
            }
            Self::BooleanToggle { invert } => match value {
                DawParamValue::Bool(b) => {
                    let final_b = if *invert { !*b } else { *b };
                    Ok(vec![if final_b { OscArg::True } else { OscArg::False }])
                }
                _ => Err(OscSpecError::IncompatibleDawValue {
                    route_id: route_id.to_string(),
                    detail: "开关路由需要布尔类型参数值".to_string(),
                }),
            },
            Self::ImpulseTrigger => match value {
                DawParamValue::Trigger => Ok(vec![OscArg::Impulse]),
                _ => Err(OscSpecError::IncompatibleDawValue {
                    route_id: route_id.to_string(),
                    detail: "触发器路由需要触发类型参数值".to_string(),
                }),
            },
        }
    }
}

fn extract_numeric_arg(route_id: &str, args: &[OscArg]) -> Result<f64, OscSpecError> {
    match args.first() {
        Some(OscArg::Float(v)) if v.is_finite() => Ok(*v as f64),
        Some(OscArg::Int(v)) => Ok(*v as f64),
        _ => Err(OscSpecError::IncompatibleOscValue {
            route_id: route_id.to_string(),
            detail: "数值缩放路由需要浮点或整型参数".to_string(),
        }),
    }
}

fn extract_daw_numeric(route_id: &str, value: &DawParamValue) -> Result<f64, OscSpecError> {
    match value {
        DawParamValue::Float(v) if v.is_finite() => Ok(*v),
        DawParamValue::Int(v) => Ok(*v as f64),
        _ => Err(OscSpecError::IncompatibleDawValue {
            route_id: route_id.to_string(),
            detail: "数值缩放路由需要有限浮点或整型宿主参数".to_string(),
        }),
    }
}

fn normalize_range(
    route_id: &str,
    val: f64,
    min: f64,
    max: f64,
    clamp: bool,
) -> Result<f64, OscSpecError> {
    if !val.is_finite() {
        return Err(OscSpecError::NonFiniteFloatValue);
    }
    let bounded = if clamp {
        val.clamp(min, max)
    } else if val < min || val > max {
        return Err(OscSpecError::IncompatibleOscValue {
            route_id: route_id.to_string(),
            detail: "参数值超出允许范围且未开启限幅".to_string(),
        });
    } else {
        val
    };
    Ok((bounded - min) / (max - min))
}

fn extract_enum_key(route_id: &str, args: &[OscArg]) -> Result<OscEnumKey, OscSpecError> {
    match args.first() {
        Some(OscArg::Int(i)) => Ok(OscEnumKey::Int(*i)),
        Some(OscArg::String(s)) => Ok(OscEnumKey::String(s.clone())),
        Some(OscArg::True) => Ok(OscEnumKey::Bool(true)),
        Some(OscArg::False) => Ok(OscEnumKey::Bool(false)),
        _ => Err(OscSpecError::IncompatibleOscValue {
            route_id: route_id.to_string(),
            detail: "离散枚举路由仅支持整型、字符串或布尔参数".to_string(),
        }),
    }
}

fn extract_bool_arg(route_id: &str, args: &[OscArg]) -> Result<bool, OscSpecError> {
    match args.first() {
        Some(OscArg::True) => Ok(true),
        Some(OscArg::False) => Ok(false),
        Some(OscArg::Int(v)) => Ok(*v != 0),
        Some(OscArg::Float(v)) if v.is_finite() => Ok(*v >= 0.5),
        _ => Err(OscSpecError::IncompatibleOscValue {
            route_id: route_id.to_string(),
            detail: "开关路由仅支持布尔、整型或有限浮点参数".to_string(),
        }),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteDirection {
    InboundOnly,
    OutboundOnly,
    Bidirectional,
}

impl RouteDirection {
    fn allows_inbound(self) -> bool {
        matches!(self, Self::InboundOnly | Self::Bidirectional)
    }

    fn allows_outbound(self) -> bool {
        matches!(self, Self::OutboundOnly | Self::Bidirectional)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeedbackLoopGuardConfig {
    pub suppression_window_ms: u64,
    pub min_emit_interval_ms: u64,
    pub value_epsilon: f64,
}

impl Default for FeedbackLoopGuardConfig {
    fn default() -> Self {
        Self {
            suppression_window_ms: 40,
            min_emit_interval_ms: 10,
            value_epsilon: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OscRouteRule {
    pub route_id: String,
    pub address_pattern: String,
    pub canonical_address: String,
    pub target: DawParamTarget,
    pub direction: RouteDirection,
    pub scaling: OscValueScaling,
    pub guard: FeedbackLoopGuardConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteOutcomeStatus {
    Delivered,
    SuppressedByFeedbackGuard,
    ThrottledByRateLimit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InboundRouteOutcome {
    pub route_id: String,
    pub target: DawParamTarget,
    pub status: RouteOutcomeStatus,
    pub mapped_value: Option<DawParamValue>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutboundRouteOutcome {
    pub route_id: String,
    pub status: RouteOutcomeStatus,
    pub message: Option<OscMessage>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditDirection {
    Inbound,
    Outbound,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutingAuditRecord {
    pub timestamp_ms: u64,
    pub direction: AuditDirection,
    pub route_id: Option<String>,
    pub address: String,
    pub status: RouteOutcomeStatus,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RouteHitStats {
    pub inbound_delivered: u64,
    pub outbound_delivered: u64,
    pub suppressed_feedback: u64,
    pub throttled: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoutingAuditSummary {
    pub total_inbound_attempts: u64,
    pub total_inbound_delivered: u64,
    pub total_outbound_attempts: u64,
    pub total_outbound_delivered: u64,
    pub suppressed_feedback_count: u64,
    pub throttled_count: u64,
    pub unmatched_inbound_count: u64,
    pub expired_dropped_count: u64,
    pub per_route: BTreeMap<String, RouteHitStats>,
    pub records: Vec<RoutingAuditRecord>,
}

impl RoutingAuditSummary {
    pub fn render_deterministic_digest(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "入站尝试={} 入站送达={} 出站尝试={} 出站送达={} 防回环抑制={} 节流丢弃={} 未命中入站={} 过期丢弃={}",
            self.total_inbound_attempts,
            self.total_inbound_delivered,
            self.total_outbound_attempts,
            self.total_outbound_delivered,
            self.suppressed_feedback_count,
            self.throttled_count,
            self.unmatched_inbound_count,
            self.expired_dropped_count,
        ));
        for (route_id, stats) in &self.per_route {
            lines.push(format!(
                "路由[{route_id}]:入站={} 出站={} 防回环={} 节流={}",
                stats.inbound_delivered,
                stats.outbound_delivered,
                stats.suppressed_feedback,
                stats.throttled,
            ));
        }
        lines.join("\n")
    }
}

struct CompiledRouteEntry {
    rule: OscRouteRule,
    pattern: OscAddressPattern,
    last_inbound_accepted_ms: Option<u64>,
    last_outbound_accepted_ms: Option<u64>,
    last_outbound_numeric: Option<f64>,
}

pub struct OscRoutingTable {
    pattern_limits: PatternMatcherLimits,
    routes: BTreeMap<String, CompiledRouteEntry>,
    target_index: BTreeMap<DawParamTarget, BTreeSet<String>>,
    audit: RoutingAuditSummary,
}

impl OscRoutingTable {
    pub fn new(pattern_limits: PatternMatcherLimits) -> Self {
        Self {
            pattern_limits,
            routes: BTreeMap::new(),
            target_index: BTreeMap::new(),
            audit: RoutingAuditSummary::default(),
        }
    }

    pub fn register_rule(&mut self, rule: OscRouteRule) -> Result<(), OscSpecError> {
        if rule.route_id.is_empty() {
            return Err(OscSpecError::InvalidPatternSyntax {
                detail: "路由规则标识不能为空".to_string(),
            });
        }
        if self.routes.contains_key(&rule.route_id) {
            return Err(OscSpecError::DuplicateRouteId {
                route_id: rule.route_id,
            });
        }
        if !rule.guard.value_epsilon.is_finite() || rule.guard.value_epsilon < 0.0 {
            return Err(OscSpecError::InvalidGuardConfig {
                detail: "变化死区阈值必须为非负有限实数".to_string(),
            });
        }
        validate_concrete_address(&rule.canonical_address)?;
        let pattern = OscAddressPattern::parse(&rule.address_pattern, self.pattern_limits)?;
        rule.scaling.validate()?;
        let route_id = rule.route_id.clone();
        let target = rule.target.clone();
        self.routes.insert(
            route_id.clone(),
            CompiledRouteEntry {
                rule,
                pattern,
                last_inbound_accepted_ms: None,
                last_outbound_accepted_ms: None,
                last_outbound_numeric: None,
            },
        );
        self.target_index
            .entry(target)
            .or_default()
            .insert(route_id);
        Ok(())
    }

    pub fn remove_rule(&mut self, route_id: &str) -> Result<OscRouteRule, OscSpecError> {
        let entry = match self.routes.remove(route_id) {
            Some(e) => e,
            None => {
                return Err(OscSpecError::RouteNotFound {
                    route_id: route_id.to_string(),
                });
            }
        };
        if let Some(ids) = self.target_index.get_mut(&entry.rule.target) {
            ids.remove(route_id);
            if ids.is_empty() {
                self.target_index.remove(&entry.rule.target);
            }
        }
        Ok(entry.rule)
    }

    pub fn rule_count(&self) -> usize {
        self.routes.len()
    }

    pub fn route_inbound(
        &mut self,
        message: &OscMessage,
        now_ms: u64,
    ) -> Result<Vec<InboundRouteOutcome>, OscSpecError> {
        validate_concrete_address(&message.address)?;
        self.audit.total_inbound_attempts += 1;
        let mut matched_ids = Vec::new();
        for (route_id, entry) in &self.routes {
            if !entry.rule.direction.allows_inbound() {
                continue;
            }
            if entry.pattern.matches(&message.address)? {
                matched_ids.push(route_id.clone());
            }
        }
        if matched_ids.is_empty() {
            self.audit.unmatched_inbound_count += 1;
            self.audit.records.push(RoutingAuditRecord {
                timestamp_ms: now_ms,
                direction: AuditDirection::Inbound,
                route_id: None,
                address: message.address.clone(),
                status: RouteOutcomeStatus::ThrottledByRateLimit,
                detail: "未命中任何入站路由规则".to_string(),
            });
            return Ok(Vec::new());
        }
        let mut outcomes = Vec::with_capacity(matched_ids.len());
        for route_id in matched_ids {
            let entry = match self.routes.get_mut(&route_id) {
                Some(e) => e,
                None => continue,
            };
            let stats = self.audit.per_route.entry(route_id.clone()).or_default();
            if let Some(last_out) = entry.last_outbound_accepted_ms {
                if now_ms.saturating_sub(last_out) < entry.rule.guard.suppression_window_ms {
                    self.audit.suppressed_feedback_count += 1;
                    stats.suppressed_feedback += 1;
                    self.audit.records.push(RoutingAuditRecord {
                        timestamp_ms: now_ms,
                        direction: AuditDirection::Inbound,
                        route_id: Some(route_id.clone()),
                        address: message.address.clone(),
                        status: RouteOutcomeStatus::SuppressedByFeedbackGuard,
                        detail: "入站回声落在防回环抑制窗口内".to_string(),
                    });
                    outcomes.push(InboundRouteOutcome {
                        route_id,
                        target: entry.rule.target.clone(),
                        status: RouteOutcomeStatus::SuppressedByFeedbackGuard,
                        mapped_value: None,
                    });
                    continue;
                }
            }
            if let Some(last_in) = entry.last_inbound_accepted_ms {
                if now_ms.saturating_sub(last_in) < entry.rule.guard.min_emit_interval_ms {
                    self.audit.throttled_count += 1;
                    stats.throttled += 1;
                    self.audit.records.push(RoutingAuditRecord {
                        timestamp_ms: now_ms,
                        direction: AuditDirection::Inbound,
                        route_id: Some(route_id.clone()),
                        address: message.address.clone(),
                        status: RouteOutcomeStatus::ThrottledByRateLimit,
                        detail: "入站频率超过最小间隔节流限制".to_string(),
                    });
                    outcomes.push(InboundRouteOutcome {
                        route_id,
                        target: entry.rule.target.clone(),
                        status: RouteOutcomeStatus::ThrottledByRateLimit,
                        mapped_value: None,
                    });
                    continue;
                }
            }
            let mapped = entry.rule.scaling.map_inbound(&route_id, &message.args)?;
            entry.last_inbound_accepted_ms = Some(now_ms);
            self.audit.total_inbound_delivered += 1;
            stats.inbound_delivered += 1;
            self.audit.records.push(RoutingAuditRecord {
                timestamp_ms: now_ms,
                direction: AuditDirection::Inbound,
                route_id: Some(route_id.clone()),
                address: message.address.clone(),
                status: RouteOutcomeStatus::Delivered,
                detail: "入站参数映射并投递成功".to_string(),
            });
            outcomes.push(InboundRouteOutcome {
                route_id,
                target: entry.rule.target.clone(),
                status: RouteOutcomeStatus::Delivered,
                mapped_value: Some(mapped),
            });
        }
        Ok(outcomes)
    }

    pub fn route_outbound(
        &mut self,
        target: &DawParamTarget,
        value: &DawParamValue,
        now_ms: u64,
    ) -> Result<Vec<OutboundRouteOutcome>, OscSpecError> {
        self.audit.total_outbound_attempts += 1;
        let route_ids: Vec<String> = match self.target_index.get(target) {
            Some(ids) => ids.iter().cloned().collect(),
            None => return Ok(Vec::new()),
        };
        let mut outcomes = Vec::new();
        for route_id in route_ids {
            let entry = match self.routes.get_mut(&route_id) {
                Some(e) => e,
                None => continue,
            };
            if !entry.rule.direction.allows_outbound() {
                continue;
            }
            let stats = self.audit.per_route.entry(route_id.clone()).or_default();
            if let Some(last_in) = entry.last_inbound_accepted_ms {
                if now_ms.saturating_sub(last_in) < entry.rule.guard.suppression_window_ms {
                    self.audit.suppressed_feedback_count += 1;
                    stats.suppressed_feedback += 1;
                    self.audit.records.push(RoutingAuditRecord {
                        timestamp_ms: now_ms,
                        direction: AuditDirection::Outbound,
                        route_id: Some(route_id.clone()),
                        address: entry.rule.canonical_address.clone(),
                        status: RouteOutcomeStatus::SuppressedByFeedbackGuard,
                        detail: "出站反馈落在防回环抑制窗口内".to_string(),
                    });
                    outcomes.push(OutboundRouteOutcome {
                        route_id,
                        status: RouteOutcomeStatus::SuppressedByFeedbackGuard,
                        message: None,
                    });
                    continue;
                }
            }
            if let Some(last_out) = entry.last_outbound_accepted_ms {
                if now_ms.saturating_sub(last_out) < entry.rule.guard.min_emit_interval_ms {
                    self.audit.throttled_count += 1;
                    stats.throttled += 1;
                    self.audit.records.push(RoutingAuditRecord {
                        timestamp_ms: now_ms,
                        direction: AuditDirection::Outbound,
                        route_id: Some(route_id.clone()),
                        address: entry.rule.canonical_address.clone(),
                        status: RouteOutcomeStatus::ThrottledByRateLimit,
                        detail: "出站频率超过最小间隔节流限制".to_string(),
                    });
                    outcomes.push(OutboundRouteOutcome {
                        route_id,
                        status: RouteOutcomeStatus::ThrottledByRateLimit,
                        message: None,
                    });
                    continue;
                }
            }
            let current_numeric = match value {
                DawParamValue::Float(v) => Some(*v),
                DawParamValue::Int(v) => Some(*v as f64),
                _ => None,
            };
            if entry.rule.guard.value_epsilon > 0.0 {
                if let (Some(prev), Some(curr)) = (entry.last_outbound_numeric, current_numeric) {
                    if (curr - prev).abs() <= entry.rule.guard.value_epsilon {
                        self.audit.throttled_count += 1;
                        stats.throttled += 1;
                        self.audit.records.push(RoutingAuditRecord {
                            timestamp_ms: now_ms,
                            direction: AuditDirection::Outbound,
                            route_id: Some(route_id.clone()),
                            address: entry.rule.canonical_address.clone(),
                            status: RouteOutcomeStatus::ThrottledByRateLimit,
                            detail: "出站数值变化小于死区阈值已抑制".to_string(),
                        });
                        outcomes.push(OutboundRouteOutcome {
                            route_id,
                            status: RouteOutcomeStatus::ThrottledByRateLimit,
                            message: None,
                        });
                        continue;
                    }
                }
            }
            let osc_args = entry.rule.scaling.map_outbound(&route_id, value)?;
            let msg = OscMessage::new(entry.rule.canonical_address.clone(), osc_args)?;
            entry.last_outbound_accepted_ms = Some(now_ms);
            entry.last_outbound_numeric = current_numeric;
            self.audit.total_outbound_delivered += 1;
            stats.outbound_delivered += 1;
            self.audit.records.push(RoutingAuditRecord {
                timestamp_ms: now_ms,
                direction: AuditDirection::Outbound,
                route_id: Some(route_id.clone()),
                address: entry.rule.canonical_address.clone(),
                status: RouteOutcomeStatus::Delivered,
                detail: "出站反向映射并生成消息成功".to_string(),
            });
            outcomes.push(OutboundRouteOutcome {
                route_id,
                status: RouteOutcomeStatus::Delivered,
                message: Some(msg),
            });
        }
        Ok(outcomes)
    }

    pub fn record_expired_drops(&mut self, count: u64) {
        self.audit.expired_dropped_count = self.audit.expired_dropped_count.saturating_add(count);
    }

    pub fn audit_summary(&self) -> &RoutingAuditSummary {
        &self.audit
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpiredBundlePolicy {
    DispatchImmediately,
    DropExpired,
    DropIfOlderThanMs(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScheduledOscEvent {
    pub timetag: NtpTimetag,
    pub sequence: u64,
    pub message: OscMessage,
    pub bundle_depth: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnqueueReport {
    pub enqueued_count: usize,
    pub immediate_count: usize,
    pub expired_dropped_count: usize,
}

pub struct BundleScheduler {
    policy: ExpiredBundlePolicy,
    limits: CodecLimits,
    next_sequence: u64,
    queue: BTreeMap<(u64, u64), ScheduledOscEvent>,
}

impl BundleScheduler {
    pub fn new(policy: ExpiredBundlePolicy, limits: CodecLimits) -> Self {
        Self {
            policy,
            limits,
            next_sequence: 0,
            queue: BTreeMap::new(),
        }
    }

    pub fn pending_count(&self) -> usize {
        self.queue.len()
    }

    pub fn enqueue_packet(
        &mut self,
        packet: OscPacket,
        now: NtpTimetag,
    ) -> Result<EnqueueReport, OscSpecError> {
        let mut report = EnqueueReport::default();
        self.enqueue_inner(packet, None, 0, now, &mut report)?;
        Ok(report)
    }

    fn enqueue_inner(
        &mut self,
        packet: OscPacket,
        parent_timetag: Option<NtpTimetag>,
        depth: usize,
        now: NtpTimetag,
        report: &mut EnqueueReport,
    ) -> Result<(), OscSpecError> {
        match packet {
            OscPacket::Message(msg) => {
                let effective = match parent_timetag {
                    Some(tt) => tt,
                    None => NtpTimetag::immediate(),
                };
                self.insert_event(effective, msg, depth, now, report);
                Ok(())
            }
            OscPacket::Bundle(bundle) => {
                if depth >= self.limits.max_bundle_depth {
                    return Err(OscSpecError::BundleNestingTooDeep {
                        depth: depth + 1,
                        max: self.limits.max_bundle_depth,
                    });
                }
                if let Some(parent_tt) = parent_timetag {
                    if !parent_tt.is_immediate()
                        && !bundle.timetag.is_immediate()
                        && bundle.timetag < parent_tt
                    {
                        return Err(OscSpecError::BundleChildTimetagEarlierThanParent {
                            parent: parent_tt.raw(),
                            child: bundle.timetag.raw(),
                        });
                    }
                }
                let effective_tt = if bundle.timetag.is_immediate() {
                    match parent_timetag {
                        Some(p) if !p.is_immediate() => p,
                        _ => NtpTimetag::immediate(),
                    }
                } else {
                    bundle.timetag
                };
                for elem in bundle.elements {
                    self.enqueue_inner(elem, Some(effective_tt), depth + 1, now, report)?;
                }
                Ok(())
            }
        }
    }

    fn insert_event(
        &mut self,
        timetag: NtpTimetag,
        message: OscMessage,
        bundle_depth: usize,
        now: NtpTimetag,
        report: &mut EnqueueReport,
    ) {
        if timetag.is_immediate() {
            let seq = self.next_sequence;
            self.next_sequence += 1;
            self.queue.insert(
                (timetag.raw(), seq),
                ScheduledOscEvent {
                    timetag,
                    sequence: seq,
                    message,
                    bundle_depth,
                },
            );
            report.enqueued_count += 1;
            report.immediate_count += 1;
            return;
        }
        if !now.is_immediate() && timetag < now {
            match self.policy {
                ExpiredBundlePolicy::DropExpired => {
                    report.expired_dropped_count += 1;
                    return;
                }
                ExpiredBundlePolicy::DropIfOlderThanMs(max_age_ms) => {
                    let age = now.saturating_diff_ms(timetag);
                    if age > max_age_ms {
                        report.expired_dropped_count += 1;
                        return;
                    }
                }
                ExpiredBundlePolicy::DispatchImmediately => {}
            }
        }
        let seq = self.next_sequence;
        self.next_sequence += 1;
        self.queue.insert(
            (timetag.raw(), seq),
            ScheduledOscEvent {
                timetag,
                sequence: seq,
                message,
                bundle_depth,
            },
        );
        report.enqueued_count += 1;
    }

    pub fn drain_due(&mut self, now: NtpTimetag) -> Vec<ScheduledOscEvent> {
        let mut due_keys = Vec::new();
        for &(tt_raw, seq) in self.queue.keys() {
            let tt = NtpTimetag::from_raw(tt_raw);
            if tt.is_immediate() || now.is_immediate() || tt <= now {
                due_keys.push((tt_raw, seq));
            } else {
                break;
            }
        }
        let mut out = Vec::with_capacity(due_keys.len());
        for key in due_keys {
            if let Some(ev) = self.queue.remove(&key) {
                out.push(ev);
            }
        }
        out
    }

    pub fn dispatch_due_into_router(
        &mut self,
        now: NtpTimetag,
        now_ms: u64,
        router: &mut OscRoutingTable,
    ) -> Result<Vec<InboundRouteOutcome>, OscSpecError> {
        let due = self.drain_due(now);
        let mut all_outcomes = Vec::new();
        for ev in due {
            let outcomes = router.route_inbound(&ev.message, now_ms)?;
            all_outcomes.extend(outcomes);
        }
        Ok(all_outcomes)
    }
}
