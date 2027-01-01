use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const NTP_UNIX_EPOCH_OFFSET_SECS: u64 = 2_208_988_800;
const NANOS_PER_SEC: u128 = 1_000_000_000;
const TWO_POW_32: u128 = 1_u128 << 32;
const BUNDLE_HEADER: &[u8; 8] = b"#bundle\0";
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscVersion {
    V1_0,
    V1_1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OscTimeTag {
    pub seconds: u32,
    pub fraction: u32,
}

impl OscTimeTag {
    pub fn immediate() -> Self {
        Self {
            seconds: 0,
            fraction: 1,
        }
    }

    pub fn is_immediate(&self) -> bool {
        self.seconds == 0 && self.fraction == 1
    }

    pub fn from_unix_nanos(unix_nanos: u128) -> Result<Self, OscError> {
        let secs = unix_nanos / NANOS_PER_SEC;
        let rem_nanos = unix_nanos % NANOS_PER_SEC;
        let ntp_secs = secs
            .checked_add(u128::from(NTP_UNIX_EPOCH_OFFSET_SECS))
            .ok_or_else(|| {
                OscError::new(
                    OscErrorCode::InvalidTimeTag,
                    "时间戳超出 64 位 NTP 表示范围",
                    "timetag",
                )
            })?;
        let seconds = u32::try_from(ntp_secs).map_err(|_| {
            OscError::new(
                OscErrorCode::InvalidTimeTag,
                "时间戳秒字段超出 u32 上限",
                "timetag.seconds",
            )
        })?;
        let fraction_wide = (rem_nanos * TWO_POW_32) / NANOS_PER_SEC;
        let fraction = u32::try_from(fraction_wide).map_err(|_| {
            OscError::new(
                OscErrorCode::InvalidTimeTag,
                "时间戳小数部分换算溢出",
                "timetag.fraction",
            )
        })?;
        Ok(Self { seconds, fraction })
    }

    pub fn to_unix_nanos(&self) -> Option<u128> {
        if self.is_immediate() {
            return None;
        }
        let secs = u64::from(self.seconds).checked_sub(NTP_UNIX_EPOCH_OFFSET_SECS)?;
        let frac_nanos = (u128::from(self.fraction) * NANOS_PER_SEC) / TWO_POW_32;
        u128::from(secs)
            .checked_mul(NANOS_PER_SEC)?
            .checked_add(frac_nanos)
    }

    pub fn to_ntp_u64(&self) -> u64 {
        (u64::from(self.seconds) << 32) | u64::from(self.fraction)
    }

    pub fn from_ntp_u64(raw: u64) -> Self {
        Self {
            seconds: (raw >> 32) as u32,
            fraction: (raw & 0xffff_ffff) as u32,
        }
    }

    pub fn cmp_schedule(&self, other: &Self) -> Ordering {
        match (self.is_immediate(), other.is_immediate()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => self.to_ntp_u64().cmp(&other.to_ntp_u64()),
        }
    }

    pub fn is_expired_at(&self, now_unix_nanos: u128, max_lateness_nanos: u128) -> bool {
        let Some(target) = self.to_unix_nanos() else {
            return false;
        };
        if target >= now_unix_nanos {
            return false;
        }
        now_unix_nanos.saturating_sub(target) > max_lateness_nanos
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscArg {
    Int32(i32),
    Float32(f32),
    String(String),
    Blob(Vec<u8>),
    Int64(i64),
    Float64(f64),
    True,
    False,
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
            Self::Float64(_) => 'd',
            Self::True => 'T',
            Self::False => 'F',
            Self::Nil => 'N',
            Self::Impulse => 'I',
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Int32(v) => Some(f64::from(*v)),
            Self::Float32(v) => Some(f64::from(*v)),
            Self::Int64(v) => Some(*v as f64),
            Self::Float64(v) => Some(*v),
            Self::True => Some(1.0),
            Self::False => Some(0.0),
            Self::String(_) | Self::Blob(_) | Self::Nil | Self::Impulse => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscMessage {
    pub address: String,
    pub args: Vec<OscArg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscBundle {
    pub timetag: OscTimeTag,
    pub elements: Vec<OscPacket>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscPacket {
    Message(OscMessage),
    Bundle(OscBundle),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscErrorCode {
    InvalidAlignment,
    PacketTooLarge,
    BundleDepthExceeded,
    BundleElementsExceeded,
    TooManyArguments,
    StringTooLarge,
    BlobTooLarge,
    InvalidUtf8,
    MissingNullTerminator,
    NonZeroPadding,
    TruncatedPacket,
    UnsupportedTypeTag,
    InvalidBundleHeader,
    InvalidTimeTag,
    InvalidAddress,
    InvalidPattern,
    PatternTooComplex,
    DuplicateRouteId,
    InvalidRangeMap,
    InvalidRateLimit,
    InvalidConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscError {
    pub code: OscErrorCode,
    pub message: String,
    pub path: String,
}

impl OscError {
    pub fn new(code: OscErrorCode, message: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            path: path.into(),
        }
    }
}

impl fmt::Display for OscError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{:?}] {}（位置：{}）",
            self.code, self.message, self.path
        )
    }
}

impl std::error::Error for OscError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscCodecLimits {
    pub max_packet_bytes: usize,
    pub max_bundle_depth: usize,
    pub max_bundle_elements: usize,
    pub max_args: usize,
    pub max_string_bytes: usize,
    pub max_blob_bytes: usize,
}

impl Default for OscCodecLimits {
    fn default() -> Self {
        Self {
            max_packet_bytes: 65_536,
            max_bundle_depth: 8,
            max_bundle_elements: 128,
            max_args: 64,
            max_string_bytes: 4_096,
            max_blob_bytes: 16_384,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternLimits {
    pub max_pattern_bytes: usize,
    pub max_segments: usize,
    pub max_brace_options: usize,
    pub max_match_steps: usize,
    pub allow_double_slash: bool,
}

impl Default for PatternLimits {
    fn default() -> Self {
        Self {
            max_pattern_bytes: 256,
            max_segments: 32,
            max_brace_options: 16,
            max_match_steps: 4_096,
            allow_double_slash: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatternStats {
    pub segment_count: usize,
    pub wildcard_count: usize,
    pub specificity: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchOutcome {
    pub matched: bool,
    pub steps_used: usize,
    pub specificity: u32,
}

fn align4(len: usize) -> usize {
    let rem = len % 4;
    if rem == 0 { len } else { len + (4 - rem) }
}

fn has_double_slash(bytes: &[u8]) -> bool {
    bytes.windows(2).any(|w| w[0] == b'/' && w[1] == b'/')
}

fn write_osc_string(
    out: &mut Vec<u8>,
    text: &str,
    limits: &OscCodecLimits,
    path: &str,
) -> Result<(), OscError> {
    let raw = text.as_bytes();
    if raw.len() > limits.max_string_bytes {
        return Err(OscError::new(
            OscErrorCode::StringTooLarge,
            "字符串长度超出上限",
            path,
        ));
    }
    if raw.contains(&0) {
        return Err(OscError::new(
            OscErrorCode::MissingNullTerminator,
            "字符串内部不允许包含空字节",
            path,
        ));
    }
    out.extend_from_slice(raw);
    out.push(0);
    let pad = align4(raw.len() + 1) - (raw.len() + 1);
    for _ in 0..pad {
        out.push(0);
    }
    Ok(())
}

fn read_osc_string<'a>(
    bytes: &'a [u8],
    offset: &mut usize,
    limits: &OscCodecLimits,
    path: &str,
) -> Result<&'a str, OscError> {
    if *offset >= bytes.len() {
        return Err(OscError::new(
            OscErrorCode::TruncatedPacket,
            "报文提前结束，无法读取字符串",
            path,
        ));
    }
    let slice = &bytes[*offset..];
    let Some(nul_pos) = slice.iter().position(|b| *b == 0) else {
        return Err(OscError::new(
            OscErrorCode::MissingNullTerminator,
            "字符串缺少结尾空字节",
            path,
        ));
    };
    if nul_pos > limits.max_string_bytes {
        return Err(OscError::new(
            OscErrorCode::StringTooLarge,
            "字符串长度超出上限",
            path,
        ));
    }
    let total = align4(nul_pos + 1);
    if total > slice.len() {
        return Err(OscError::new(
            OscErrorCode::InvalidAlignment,
            "字符串缺少 4 字节对齐填充",
            path,
        ));
    }
    if slice[nul_pos + 1..total].iter().any(|b| *b != 0) {
        return Err(OscError::new(
            OscErrorCode::NonZeroPadding,
            "字符串对齐填充字节必须为零",
            path,
        ));
    }
    let text = std::str::from_utf8(&slice[..nul_pos]).map_err(|_| {
        OscError::new(
            OscErrorCode::InvalidUtf8,
            "字符串不是有效的 UTF-8 编码",
            path,
        )
    })?;
    *offset += total;
    Ok(text)
}

fn write_osc_blob(
    out: &mut Vec<u8>,
    data: &[u8],
    limits: &OscCodecLimits,
    path: &str,
) -> Result<(), OscError> {
    if data.len() > limits.max_blob_bytes {
        return Err(OscError::new(
            OscErrorCode::BlobTooLarge,
            "二进制数据块超出长度上限",
            path,
        ));
    }
    let len_u32 = u32::try_from(data.len()).map_err(|_| {
        OscError::new(
            OscErrorCode::BlobTooLarge,
            "二进制数据块长度超出 u32 范围",
            path,
        )
    })?;
    out.extend_from_slice(&len_u32.to_be_bytes());
    out.extend_from_slice(data);
    let pad = align4(data.len()) - data.len();
    for _ in 0..pad {
        out.push(0);
    }
    Ok(())
}

fn read_osc_blob(
    bytes: &[u8],
    offset: &mut usize,
    limits: &OscCodecLimits,
    path: &str,
) -> Result<Vec<u8>, OscError> {
    let len_end = offset.checked_add(4).ok_or_else(|| {
        OscError::new(
            OscErrorCode::TruncatedPacket,
            "读取二进制块长度时偏移量溢出",
            path,
        )
    })?;
    if len_end > bytes.len() {
        return Err(OscError::new(
            OscErrorCode::TruncatedPacket,
            "报文提前结束，无法读取二进制块长度",
            path,
        ));
    }
    let raw_len = u32::from_be_bytes([
        bytes[*offset],
        bytes[*offset + 1],
        bytes[*offset + 2],
        bytes[*offset + 3],
    ]) as usize;
    *offset = len_end;
    if raw_len > limits.max_blob_bytes {
        return Err(OscError::new(
            OscErrorCode::BlobTooLarge,
            "二进制数据块超出长度上限",
            path,
        ));
    }
    let padded = align4(raw_len);
    let end = offset.checked_add(padded).ok_or_else(|| {
        OscError::new(
            OscErrorCode::TruncatedPacket,
            "读取二进制块内容时偏移量溢出",
            path,
        )
    })?;
    if end > bytes.len() {
        return Err(OscError::new(
            OscErrorCode::TruncatedPacket,
            "报文提前结束，二进制数据块不完整",
            path,
        ));
    }
    if bytes[*offset + raw_len..end].iter().any(|b| *b != 0) {
        return Err(OscError::new(
            OscErrorCode::NonZeroPadding,
            "二进制数据块对齐填充字节必须为零",
            path,
        ));
    }
    let out = bytes[*offset..*offset + raw_len].to_vec();
    *offset = end;
    Ok(out)
}

fn check_tag_supported(tag: char, version: OscVersion, path: &str) -> Result<(), OscError> {
    match tag {
        'i' | 'f' | 's' | 'b' | 'h' | 'd' => Ok(()),
        'T' | 'F' | 'N' | 'I' => match version {
            OscVersion::V1_0 => Err(OscError::new(
                OscErrorCode::UnsupportedTypeTag,
                "OSC 1.0 严格模式不支持扩展类型标签 T/F/N/I",
                path,
            )),
            OscVersion::V1_1 => Ok(()),
        },
        _ => Err(OscError::new(
            OscErrorCode::UnsupportedTypeTag,
            "检测到不支持的参数类型标签",
            path,
        )),
    }
}

pub fn encode_packet(
    packet: &OscPacket,
    version: OscVersion,
    limits: &OscCodecLimits,
) -> Result<Vec<u8>, OscError> {
    let mut out = Vec::new();
    encode_packet_inner(packet, version, limits, 0, &mut out, "packet")?;
    if out.len() > limits.max_packet_bytes {
        return Err(OscError::new(
            OscErrorCode::PacketTooLarge,
            "编码后的报文超过最大字节限制",
            "packet",
        ));
    }
    Ok(out)
}

fn encode_packet_inner(
    packet: &OscPacket,
    version: OscVersion,
    limits: &OscCodecLimits,
    depth: usize,
    out: &mut Vec<u8>,
    path: &str,
) -> Result<(), OscError> {
    match packet {
        OscPacket::Message(msg) => {
            validate_osc_address(&msg.address)?;
            if msg.args.len() > limits.max_args {
                return Err(OscError::new(
                    OscErrorCode::TooManyArguments,
                    "消息参数数量超出上限",
                    path,
                ));
            }
            write_osc_string(out, &msg.address, limits, path)?;
            let mut tags = String::with_capacity(msg.args.len() + 1);
            tags.push(',');
            for arg in &msg.args {
                let tag = arg.type_tag();
                check_tag_supported(tag, version, path)?;
                tags.push(tag);
            }
            write_osc_string(out, &tags, limits, path)?;
            for (idx, arg) in msg.args.iter().enumerate() {
                let arg_path = format!("{path}.args[{idx}]");
                match arg {
                    OscArg::Int32(v) => out.extend_from_slice(&v.to_be_bytes()),
                    OscArg::Float32(v) => out.extend_from_slice(&v.to_be_bytes()),
                    OscArg::String(s) => write_osc_string(out, s, limits, &arg_path)?,
                    OscArg::Blob(b) => write_osc_blob(out, b, limits, &arg_path)?,
                    OscArg::Int64(v) => out.extend_from_slice(&v.to_be_bytes()),
                    OscArg::Float64(v) => out.extend_from_slice(&v.to_be_bytes()),
                    OscArg::True | OscArg::False | OscArg::Nil | OscArg::Impulse => {}
                }
            }
            if out.len() > limits.max_packet_bytes {
                return Err(OscError::new(
                    OscErrorCode::PacketTooLarge,
                    "报文编码体积超出上限",
                    path,
                ));
            }
            Ok(())
        }
        OscPacket::Bundle(bundle) => {
            if depth >= limits.max_bundle_depth {
                return Err(OscError::new(
                    OscErrorCode::BundleDepthExceeded,
                    "嵌套 Bundle 深度超出上限",
                    path,
                ));
            }
            if bundle.elements.len() > limits.max_bundle_elements {
                return Err(OscError::new(
                    OscErrorCode::BundleElementsExceeded,
                    "Bundle 元素数量超出上限",
                    path,
                ));
            }
            out.extend_from_slice(BUNDLE_HEADER);
            out.extend_from_slice(&bundle.timetag.to_ntp_u64().to_be_bytes());
            for (idx, elem) in bundle.elements.iter().enumerate() {
                let elem_path = format!("{path}.elements[{idx}]");
                let mut elem_buf = Vec::new();
                encode_packet_inner(elem, version, limits, depth + 1, &mut elem_buf, &elem_path)?;
                let len_u32 = u32::try_from(elem_buf.len()).map_err(|_| {
                    OscError::new(
                        OscErrorCode::PacketTooLarge,
                        "Bundle 元素长度超出 u32 范围",
                        &elem_path,
                    )
                })?;
                out.extend_from_slice(&len_u32.to_be_bytes());
                out.extend_from_slice(&elem_buf);
                if out.len() > limits.max_packet_bytes {
                    return Err(OscError::new(
                        OscErrorCode::PacketTooLarge,
                        "报文编码体积超出上限",
                        &elem_path,
                    ));
                }
            }
            Ok(())
        }
    }
}

pub fn decode_packet(
    bytes: &[u8],
    version: OscVersion,
    limits: &OscCodecLimits,
) -> Result<OscPacket, OscError> {
    if bytes.is_empty() {
        return Err(OscError::new(
            OscErrorCode::TruncatedPacket,
            "空报文无法解码",
            "packet",
        ));
    }
    if bytes.len() > limits.max_packet_bytes {
        return Err(OscError::new(
            OscErrorCode::PacketTooLarge,
            "输入报文超过最大字节限制",
            "packet",
        ));
    }
    if bytes.len() % 4 != 0 {
        return Err(OscError::new(
            OscErrorCode::InvalidAlignment,
            "报文总长度必须按 4 字节对齐",
            "packet",
        ));
    }
    decode_packet_inner(bytes, version, limits, 0, "packet")
}

fn decode_packet_inner(
    bytes: &[u8],
    version: OscVersion,
    limits: &OscCodecLimits,
    depth: usize,
    path: &str,
) -> Result<OscPacket, OscError> {
    if bytes.starts_with(BUNDLE_HEADER) {
        if depth >= limits.max_bundle_depth {
            return Err(OscError::new(
                OscErrorCode::BundleDepthExceeded,
                "嵌套 Bundle 深度超出上限",
                path,
            ));
        }
        if bytes.len() < 16 {
            return Err(OscError::new(
                OscErrorCode::TruncatedPacket,
                "Bundle 头部缺少时间戳字段",
                path,
            ));
        }
        let raw_tt = u64::from_be_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]);
        let timetag = OscTimeTag::from_ntp_u64(raw_tt);
        let mut offset = 16;
        let mut elements = Vec::new();
        while offset < bytes.len() {
            if elements.len() >= limits.max_bundle_elements {
                return Err(OscError::new(
                    OscErrorCode::BundleElementsExceeded,
                    "Bundle 元素数量超出上限",
                    path,
                ));
            }
            let len_end = offset.checked_add(4).ok_or_else(|| {
                OscError::new(
                    OscErrorCode::TruncatedPacket,
                    "读取 Bundle 元素长度时偏移量溢出",
                    path,
                )
            })?;
            if len_end > bytes.len() {
                return Err(OscError::new(
                    OscErrorCode::TruncatedPacket,
                    "Bundle 元素长度字段被截断",
                    path,
                ));
            }
            let elem_len = u32::from_be_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ]) as usize;
            offset = len_end;
            if elem_len == 0 || elem_len % 4 != 0 {
                return Err(OscError::new(
                    OscErrorCode::InvalidAlignment,
                    "Bundle 元素长度必须为非零且 4 字节对齐",
                    path,
                ));
            }
            let elem_end = offset.checked_add(elem_len).ok_or_else(|| {
                OscError::new(OscErrorCode::TruncatedPacket, "Bundle 元素边界溢出", path)
            })?;
            if elem_end > bytes.len() {
                return Err(OscError::new(
                    OscErrorCode::TruncatedPacket,
                    "Bundle 元素数据被截断",
                    path,
                ));
            }
            let elem_path = format!("{path}.elements[{}]", elements.len());
            let elem = decode_packet_inner(
                &bytes[offset..elem_end],
                version,
                limits,
                depth + 1,
                &elem_path,
            )?;
            elements.push(elem);
            offset = elem_end;
        }
        return Ok(OscPacket::Bundle(OscBundle { timetag, elements }));
    }

    if bytes.starts_with(b"#bundle") {
        return Err(OscError::new(
            OscErrorCode::InvalidBundleHeader,
            "Bundle 头部标识符无效",
            path,
        ));
    }

    let mut offset = 0;
    let address = read_osc_string(bytes, &mut offset, limits, path)?.to_string();
    validate_osc_address(&address)?;
    let tags = read_osc_string(bytes, &mut offset, limits, path)?;
    if !tags.starts_with(',') {
        return Err(OscError::new(
            OscErrorCode::UnsupportedTypeTag,
            "类型标签字符串必须以逗号开头",
            path,
        ));
    }
    let tag_chars: Vec<char> = tags[1..].chars().collect();
    if tag_chars.len() > limits.max_args {
        return Err(OscError::new(
            OscErrorCode::TooManyArguments,
            "消息参数数量超出上限",
            path,
        ));
    }
    let mut args = Vec::with_capacity(tag_chars.len());
    for (idx, tag) in tag_chars.into_iter().enumerate() {
        let arg_path = format!("{path}.args[{idx}]");
        check_tag_supported(tag, version, &arg_path)?;
        let arg = match tag {
            'i' => {
                if offset + 4 > bytes.len() {
                    return Err(OscError::new(
                        OscErrorCode::TruncatedPacket,
                        "Int32 参数被截断",
                        arg_path,
                    ));
                }
                let v = i32::from_be_bytes([
                    bytes[offset],
                    bytes[offset + 1],
                    bytes[offset + 2],
                    bytes[offset + 3],
                ]);
                offset += 4;
                OscArg::Int32(v)
            }
            'f' => {
                if offset + 4 > bytes.len() {
                    return Err(OscError::new(
                        OscErrorCode::TruncatedPacket,
                        "Float32 参数被截断",
                        arg_path,
                    ));
                }
                let v = f32::from_be_bytes([
                    bytes[offset],
                    bytes[offset + 1],
                    bytes[offset + 2],
                    bytes[offset + 3],
                ]);
                offset += 4;
                OscArg::Float32(v)
            }
            's' => {
                let s = read_osc_string(bytes, &mut offset, limits, &arg_path)?.to_string();
                OscArg::String(s)
            }
            'b' => {
                let b = read_osc_blob(bytes, &mut offset, limits, &arg_path)?;
                OscArg::Blob(b)
            }
            'h' => {
                if offset + 8 > bytes.len() {
                    return Err(OscError::new(
                        OscErrorCode::TruncatedPacket,
                        "Int64 参数被截断",
                        arg_path,
                    ));
                }
                let v = i64::from_be_bytes([
                    bytes[offset],
                    bytes[offset + 1],
                    bytes[offset + 2],
                    bytes[offset + 3],
                    bytes[offset + 4],
                    bytes[offset + 5],
                    bytes[offset + 6],
                    bytes[offset + 7],
                ]);
                offset += 8;
                OscArg::Int64(v)
            }
            'd' => {
                if offset + 8 > bytes.len() {
                    return Err(OscError::new(
                        OscErrorCode::TruncatedPacket,
                        "Float64 参数被截断",
                        arg_path,
                    ));
                }
                let v = f64::from_be_bytes([
                    bytes[offset],
                    bytes[offset + 1],
                    bytes[offset + 2],
                    bytes[offset + 3],
                    bytes[offset + 4],
                    bytes[offset + 5],
                    bytes[offset + 6],
                    bytes[offset + 7],
                ]);
                offset += 8;
                OscArg::Float64(v)
            }
            'T' => OscArg::True,
            'F' => OscArg::False,
            'N' => OscArg::Nil,
            'I' => OscArg::Impulse,
            _ => {
                return Err(OscError::new(
                    OscErrorCode::UnsupportedTypeTag,
                    "检测到不支持的参数类型标签",
                    arg_path,
                ));
            }
        };
        args.push(arg);
    }
    if offset != bytes.len() {
        return Err(OscError::new(
            OscErrorCode::InvalidAlignment,
            "消息末尾存在未消费的多余字节",
            path,
        ));
    }
    Ok(OscPacket::Message(OscMessage { address, args }))
}

pub fn validate_osc_address(address: &str) -> Result<(), OscError> {
    if address.is_empty() || !address.starts_with('/') {
        return Err(OscError::new(
            OscErrorCode::InvalidAddress,
            "OSC 地址必须以斜杠开头且不能为空",
            address,
        ));
    }
    if address.len() > 1 && address.ends_with('/') {
        return Err(OscError::new(
            OscErrorCode::InvalidAddress,
            "OSC 地址不允许以尾随斜杠结束",
            address,
        ));
    }
    if has_double_slash(address.as_bytes()) {
        return Err(OscError::new(
            OscErrorCode::InvalidAddress,
            "OSC 地址不允许包含连续空路径段",
            address,
        ));
    }
    for ch in address.chars() {
        if !ch.is_ascii() || ch <= ' ' || ch == '\x7f' {
            return Err(OscError::new(
                OscErrorCode::InvalidAddress,
                "OSC 地址包含非法控制字符或空白字符",
                address,
            ));
        }
        if matches!(ch, '#' | '*' | ',' | '?' | '[' | ']' | '{' | '}') {
            return Err(OscError::new(
                OscErrorCode::InvalidAddress,
                "OSC 具体地址不允许包含通配符或保留字符",
                address,
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PatternSegment {
    DoubleSlashWildcard,
    LiteralOrGlob(String),
}

fn parse_pattern_segments(
    pattern: &str,
    limits: &PatternLimits,
) -> Result<(Vec<PatternSegment>, PatternStats), OscError> {
    if pattern.is_empty() {
        return Err(OscError::new(
            OscErrorCode::InvalidPattern,
            "OSC 地址模式不能为空",
            pattern,
        ));
    }
    if pattern.len() > limits.max_pattern_bytes {
        return Err(OscError::new(
            OscErrorCode::PatternTooComplex,
            "OSC 地址模式长度超出上限",
            pattern,
        ));
    }
    if !pattern.starts_with('/') {
        return Err(OscError::new(
            OscErrorCode::InvalidPattern,
            "OSC 地址模式必须以斜杠开头",
            pattern,
        ));
    }
    for ch in pattern.chars() {
        if !ch.is_ascii() || ch <= ' ' || ch == '\x7f' || ch == '#' {
            return Err(OscError::new(
                OscErrorCode::InvalidPattern,
                "OSC 地址模式包含非法字符",
                pattern,
            ));
        }
    }

    let bytes = pattern.as_bytes();
    let mut segments = Vec::new();
    let mut wildcard_count = 0usize;
    let mut specificity = 0u32;
    let mut idx = 0usize;

    while idx < bytes.len() {
        if bytes[idx] != b'/' {
            return Err(OscError::new(
                OscErrorCode::InvalidPattern,
                "OSC 地址模式分段语法错误",
                pattern,
            ));
        }
        let mut slash_run = 0usize;
        while idx < bytes.len() && bytes[idx] == b'/' {
            slash_run += 1;
            idx += 1;
        }
        if slash_run >= 3 {
            return Err(OscError::new(
                OscErrorCode::InvalidPattern,
                "OSC 地址模式不允许包含三个及以上连续斜杠",
                pattern,
            ));
        }
        if slash_run == 2 {
            if !limits.allow_double_slash {
                return Err(OscError::new(
                    OscErrorCode::InvalidPattern,
                    "当前配置禁用双斜杠通配路径语义",
                    pattern,
                ));
            }
            segments.push(PatternSegment::DoubleSlashWildcard);
            wildcard_count += 1;
        }
        if idx >= bytes.len() {
            if slash_run == 1 && pattern.len() > 1 {
                return Err(OscError::new(
                    OscErrorCode::InvalidPattern,
                    "OSC 地址模式不允许以单个尾随斜杠结束",
                    pattern,
                ));
            }
            break;
        }
        let start = idx;
        while idx < bytes.len() && bytes[idx] != b'/' {
            idx += 1;
        }
        let seg_str = &pattern[start..idx];
        let seg_stats = validate_glob_segment(seg_str, limits, pattern)?;
        wildcard_count += seg_stats.0;
        specificity = specificity.saturating_add(seg_stats.1);
        segments.push(PatternSegment::LiteralOrGlob(seg_str.to_string()));
        if segments.len() > limits.max_segments {
            return Err(OscError::new(
                OscErrorCode::PatternTooComplex,
                "OSC 地址模式路径段数量超出上限",
                pattern,
            ));
        }
    }

    let segment_count = segments.len();
    Ok((
        segments,
        PatternStats {
            segment_count,
            wildcard_count,
            specificity,
        },
    ))
}

fn validate_glob_segment(
    seg: &str,
    limits: &PatternLimits,
    full_pattern: &str,
) -> Result<(usize, u32), OscError> {
    let chars: Vec<char> = seg.chars().collect();
    let mut i = 0usize;
    let mut wildcards = 0usize;
    let mut specificity = 0u32;

    while i < chars.len() {
        match chars[i] {
            '*' => {
                wildcards += 1;
                i += 1;
            }
            '?' => {
                wildcards += 1;
                specificity = specificity.saturating_add(1);
                i += 1;
            }
            '[' => {
                wildcards += 1;
                specificity = specificity.saturating_add(2);
                i += 1;
                if i < chars.len() && chars[i] == '!' {
                    i += 1;
                }
                let content_start = i;
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == ']' {
                        closed = true;
                        break;
                    }
                    if chars[i] == '[' || chars[i] == '{' || chars[i] == '}' {
                        return Err(OscError::new(
                            OscErrorCode::InvalidPattern,
                            "字符集括号内部包含非法嵌套符号",
                            full_pattern,
                        ));
                    }
                    i += 1;
                }
                if !closed || i == content_start {
                    return Err(OscError::new(
                        OscErrorCode::InvalidPattern,
                        "字符集括号未闭合或内容为空",
                        full_pattern,
                    ));
                }
                let inner = &chars[content_start..i];
                let mut k = 0usize;
                while k < inner.len() {
                    if k + 2 < inner.len() && inner[k + 1] == '-' {
                        if inner[k] > inner[k + 2] {
                            return Err(OscError::new(
                                OscErrorCode::InvalidPattern,
                                "字符集范围起点大于终点",
                                full_pattern,
                            ));
                        }
                        k += 3;
                    } else {
                        k += 1;
                    }
                }
                i += 1;
            }
            ']' => {
                return Err(OscError::new(
                    OscErrorCode::InvalidPattern,
                    "存在未匹配的右方括号",
                    full_pattern,
                ));
            }
            '{' => {
                wildcards += 1;
                specificity = specificity.saturating_add(4);
                i += 1;
                let start = i;
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == '}' {
                        closed = true;
                        break;
                    }
                    if chars[i] == '{' || chars[i] == '[' || chars[i] == ']' {
                        return Err(OscError::new(
                            OscErrorCode::InvalidPattern,
                            "花括号选项组内部包含非法嵌套符号",
                            full_pattern,
                        ));
                    }
                    i += 1;
                }
                if !closed {
                    return Err(OscError::new(
                        OscErrorCode::InvalidPattern,
                        "花括号选项组未闭合",
                        full_pattern,
                    ));
                }
                let inner: String = chars[start..i].iter().collect();
                let options: Vec<&str> = inner.split(',').collect();
                if options.len() > limits.max_brace_options {
                    return Err(OscError::new(
                        OscErrorCode::PatternTooComplex,
                        "花括号选项数量超出上限",
                        full_pattern,
                    ));
                }
                if options.iter().any(|opt| opt.is_empty()) {
                    return Err(OscError::new(
                        OscErrorCode::InvalidPattern,
                        "花括号选项组不允许包含空选项",
                        full_pattern,
                    ));
                }
                i += 1;
            }
            '}' => {
                return Err(OscError::new(
                    OscErrorCode::InvalidPattern,
                    "存在未匹配的右花括号",
                    full_pattern,
                ));
            }
            ',' => {
                return Err(OscError::new(
                    OscErrorCode::InvalidPattern,
                    "逗号只能出现在花括号选项组内",
                    full_pattern,
                ));
            }
            _ => {
                specificity = specificity.saturating_add(10);
                i += 1;
            }
        }
    }

    Ok((wildcards, specificity))
}

pub fn validate_osc_pattern(
    pattern: &str,
    limits: &PatternLimits,
) -> Result<PatternStats, OscError> {
    let (_, stats) = parse_pattern_segments(pattern, limits)?;
    Ok(stats)
}

fn match_char_class(class: &[char], target: char) -> bool {
    let (negated, items) = if !class.is_empty() && class[0] == '!' {
        (true, &class[1..])
    } else {
        (false, class)
    };
    let mut matched = false;
    let mut k = 0usize;
    while k < items.len() {
        if k + 2 < items.len() && items[k + 1] == '-' {
            if target >= items[k] && target <= items[k + 2] {
                matched = true;
                break;
            }
            k += 3;
        } else {
            if target == items[k] {
                matched = true;
                break;
            }
            k += 1;
        }
    }
    if negated { !matched } else { matched }
}

fn match_glob_segment(
    pat: &[char],
    pi: usize,
    text: &[char],
    ti: usize,
    steps: &mut usize,
    max_steps: usize,
) -> Result<bool, OscError> {
    *steps = steps.saturating_add(1);
    if *steps > max_steps {
        return Err(OscError::new(
            OscErrorCode::PatternTooComplex,
            "通配符匹配步骤超出复杂度上限",
            "pattern",
        ));
    }
    if pi == pat.len() {
        return Ok(ti == text.len());
    }
    match pat[pi] {
        '*' => {
            if match_glob_segment(pat, pi + 1, text, ti, steps, max_steps)? {
                return Ok(true);
            }
            if ti < text.len() {
                return match_glob_segment(pat, pi, text, ti + 1, steps, max_steps);
            }
            Ok(false)
        }
        '?' => {
            if ti < text.len() {
                match_glob_segment(pat, pi + 1, text, ti + 1, steps, max_steps)
            } else {
                Ok(false)
            }
        }
        '[' => {
            if ti >= text.len() {
                return Ok(false);
            }
            let Some(rel_end) = pat[pi + 1..].iter().position(|c| *c == ']') else {
                return Ok(false);
            };
            let class_slice = &pat[pi + 1..pi + 1 + rel_end];
            if match_char_class(class_slice, text[ti]) {
                match_glob_segment(pat, pi + 2 + rel_end, text, ti + 1, steps, max_steps)
            } else {
                Ok(false)
            }
        }
        '{' => {
            let Some(rel_end) = pat[pi + 1..].iter().position(|c| *c == '}') else {
                return Ok(false);
            };
            let inner: String = pat[pi + 1..pi + 1 + rel_end].iter().collect();
            let next_pi = pi + 2 + rel_end;
            for opt in inner.split(',') {
                let opt_chars: Vec<char> = opt.chars().collect();
                if ti + opt_chars.len() <= text.len()
                    && text[ti..ti + opt_chars.len()] == opt_chars[..]
                    && match_glob_segment(
                        pat,
                        next_pi,
                        text,
                        ti + opt_chars.len(),
                        steps,
                        max_steps,
                    )?
                {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        literal => {
            if ti < text.len() && text[ti] == literal {
                match_glob_segment(pat, pi + 1, text, ti + 1, steps, max_steps)
            } else {
                Ok(false)
            }
        }
    }
}

fn match_segments(
    pat_segs: &[PatternSegment],
    pi: usize,
    addr_segs: &[&str],
    ai: usize,
    steps: &mut usize,
    max_steps: usize,
) -> Result<bool, OscError> {
    *steps = steps.saturating_add(1);
    if *steps > max_steps {
        return Err(OscError::new(
            OscErrorCode::PatternTooComplex,
            "路径分段匹配步骤超出复杂度上限",
            "pattern",
        ));
    }
    if pi == pat_segs.len() {
        return Ok(ai == addr_segs.len());
    }
    match &pat_segs[pi] {
        PatternSegment::DoubleSlashWildcard => {
            if match_segments(pat_segs, pi + 1, addr_segs, ai, steps, max_steps)? {
                return Ok(true);
            }
            if ai < addr_segs.len() {
                return match_segments(pat_segs, pi, addr_segs, ai + 1, steps, max_steps);
            }
            Ok(false)
        }
        PatternSegment::LiteralOrGlob(glob) => {
            if ai >= addr_segs.len() {
                return Ok(false);
            }
            let pat_chars: Vec<char> = glob.chars().collect();
            let addr_chars: Vec<char> = addr_segs[ai].chars().collect();
            if match_glob_segment(&pat_chars, 0, &addr_chars, 0, steps, max_steps)? {
                match_segments(pat_segs, pi + 1, addr_segs, ai + 1, steps, max_steps)
            } else {
                Ok(false)
            }
        }
    }
}

pub fn match_osc_pattern(
    pattern: &str,
    address: &str,
    limits: &PatternLimits,
) -> Result<MatchOutcome, OscError> {
    validate_osc_address(address)?;
    let (pat_segs, stats) = parse_pattern_segments(pattern, limits)?;
    let addr_segs: Vec<&str> = if address == "/" {
        Vec::new()
    } else {
        address[1..].split('/').collect()
    };
    let mut steps = 0usize;
    let matched = match_segments(
        &pat_segs,
        0,
        &addr_segs,
        0,
        &mut steps,
        limits.max_match_steps,
    )?;
    Ok(MatchOutcome {
        matched,
        steps_used: steps,
        specificity: stats.specificity,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MappingCurve {
    Linear,
    Exponential { exponent: f64 },
    Stepped { steps: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RangeMapSpec {
    pub input_min: f64,
    pub input_max: f64,
    pub output_min: f64,
    pub output_max: f64,
    pub clamp: bool,
    pub curve: MappingCurve,
}

impl RangeMapSpec {
    pub fn validate(&self, path: &str) -> Result<(), OscError> {
        if !self.input_min.is_finite()
            || !self.input_max.is_finite()
            || !self.output_min.is_finite()
            || !self.output_max.is_finite()
        {
            return Err(OscError::new(
                OscErrorCode::InvalidRangeMap,
                "范围映射边界必须为有限浮点数",
                path,
            ));
        }
        if (self.input_max - self.input_min).abs() <= f64::EPSILON {
            return Err(OscError::new(
                OscErrorCode::InvalidRangeMap,
                "范围映射输入区间宽度不能为零",
                path,
            ));
        }
        match self.curve {
            MappingCurve::Linear => Ok(()),
            MappingCurve::Exponential { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 {
                    Err(OscError::new(
                        OscErrorCode::InvalidRangeMap,
                        "指数映射曲线的指数必须为正有限数",
                        path,
                    ))
                } else {
                    Ok(())
                }
            }
            MappingCurve::Stepped { steps } => {
                if steps == 0 {
                    Err(OscError::new(
                        OscErrorCode::InvalidRangeMap,
                        "阶梯映射步数必须大于零",
                        path,
                    ))
                } else {
                    Ok(())
                }
            }
        }
    }

    pub fn apply(&self, value: f64) -> Result<f64, OscError> {
        self.validate("range_map")?;
        if !value.is_finite() {
            return Err(OscError::new(
                OscErrorCode::InvalidRangeMap,
                "待映射输入值必须为有限浮点数",
                "range_map.value",
            ));
        }
        let mut norm = (value - self.input_min) / (self.input_max - self.input_min);
        if self.clamp {
            norm = norm.clamp(0.0, 1.0);
        }
        let curved = match self.curve {
            MappingCurve::Linear => norm,
            MappingCurve::Exponential { exponent } => {
                if norm >= 0.0 {
                    norm.powf(exponent)
                } else {
                    -(-norm).powf(exponent)
                }
            }
            MappingCurve::Stepped { steps } => {
                let s = f64::from(steps);
                (norm * s).round() / s
            }
        };
        Ok(self.output_min + curved * (self.output_max - self.output_min))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitSpec {
    pub max_events: u32,
    pub window_nanos: u64,
}

impl RateLimitSpec {
    pub fn validate(&self, path: &str) -> Result<(), OscError> {
        if self.max_events == 0 || self.window_nanos == 0 {
            return Err(OscError::new(
                OscErrorCode::InvalidRateLimit,
                "速率限制事件上限和时间窗口必须大于零",
                path,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct RateLimiter {
    buckets: BTreeMap<String, Vec<u64>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn check_and_record(&mut self, key: &str, spec: RateLimitSpec, now_nanos: u64) -> bool {
        let entry = self.buckets.entry(key.to_string()).or_default();
        let cutoff = now_nanos.saturating_sub(spec.window_nanos);
        entry.retain(|ts| *ts >= cutoff);
        if entry.len() >= spec.max_events as usize {
            return false;
        }
        entry.push(now_nanos);
        true
    }

    pub fn tracked_keys(&self) -> usize {
        self.buckets.len()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteRule {
    pub route_id: String,
    pub pattern: String,
    pub priority: i32,
    pub target_param: String,
    pub range_map: Option<RangeMapSpec>,
    pub rate_limit: Option<RateLimitSpec>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RouteTable {
    pub rules: Vec<RouteRule>,
}

impl RouteTable {
    pub fn new(rules: Vec<RouteRule>) -> Self {
        Self { rules }
    }

    pub fn resolve_best(
        &self,
        address: &str,
        limits: &PatternLimits,
    ) -> Result<Option<(&RouteRule, u32)>, OscError> {
        let mut best: Option<(&RouteRule, u32)> = None;
        for rule in &self.rules {
            if !rule.enabled {
                continue;
            }
            let outcome = match_osc_pattern(&rule.pattern, address, limits)?;
            if !outcome.matched {
                continue;
            }
            let replace = match best {
                None => true,
                Some((cur, cur_spec)) => {
                    (rule.priority, outcome.specificity) > (cur.priority, cur_spec)
                        || ((rule.priority, outcome.specificity) == (cur.priority, cur_spec)
                            && rule.route_id < cur.route_id)
                }
            };
            if replace {
                best = Some((rule, outcome.specificity));
            }
        }
        Ok(best)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BundleDropPolicy {
    pub max_lateness_nanos: u64,
    pub allow_future_nanos: u64,
    pub drop_empty_bundles: bool,
}

impl Default for BundleDropPolicy {
    fn default() -> Self {
        Self {
            max_lateness_nanos: 50_000_000,
            allow_future_nanos: 5_000_000_000,
            drop_empty_bundles: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EndpointId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuppressionReason {
    BlockedOrigin,
    OutboundEchoMatch { token_id: u64 },
    DuplicateInboundBurst { token_id: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EchoToken {
    pub token_id: u64,
    pub origin: EndpointId,
    pub address: String,
    pub value_fingerprint: u64,
    pub created_at_nanos: u64,
}

pub fn fingerprint_osc_args(args: &[OscArg]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    let mut push_byte = |b: u8| {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    };
    for arg in args {
        push_byte(arg.type_tag() as u8);
        match arg {
            OscArg::Int32(v) => {
                for b in v.to_be_bytes() {
                    push_byte(b);
                }
            }
            OscArg::Float32(v) => {
                for b in v.to_bits().to_be_bytes() {
                    push_byte(b);
                }
            }
            OscArg::String(s) => {
                for b in s.as_bytes() {
                    push_byte(*b);
                }
            }
            OscArg::Blob(data) => {
                for b in (data.len() as u64).to_be_bytes() {
                    push_byte(b);
                }
                for b in data {
                    push_byte(*b);
                }
            }
            OscArg::Int64(v) => {
                for b in v.to_be_bytes() {
                    push_byte(b);
                }
            }
            OscArg::Float64(v) => {
                for b in v.to_bits().to_be_bytes() {
                    push_byte(b);
                }
            }
            OscArg::True | OscArg::False | OscArg::Nil | OscArg::Impulse => {}
        }
    }
    hash
}

#[derive(Debug, Clone)]
pub struct EchoSuppressionState {
    next_token_id: u64,
    window_nanos: u64,
    max_entries: usize,
    blocked_origins: BTreeSet<String>,
    outbound_tokens: BTreeMap<u64, EchoToken>,
    inbound_tokens: BTreeMap<u64, EchoToken>,
}

impl EchoSuppressionState {
    pub fn new(window_nanos: u64, max_entries: usize) -> Self {
        Self {
            next_token_id: 1,
            window_nanos,
            max_entries,
            blocked_origins: BTreeSet::new(),
            outbound_tokens: BTreeMap::new(),
            inbound_tokens: BTreeMap::new(),
        }
    }

    pub fn set_origin_blocked(&mut self, origin: &EndpointId, blocked: bool) {
        if blocked {
            self.blocked_origins.insert(origin.0.clone());
        } else {
            self.blocked_origins.remove(&origin.0);
        }
    }

    pub fn is_origin_blocked(&self, origin: &EndpointId) -> bool {
        self.blocked_origins.contains(&origin.0)
    }

    pub fn evict_expired(&mut self, now_nanos: u64) -> usize {
        let cutoff = now_nanos.saturating_sub(self.window_nanos);
        let before = self.outbound_tokens.len() + self.inbound_tokens.len();
        self.outbound_tokens
            .retain(|_, tok| tok.created_at_nanos >= cutoff);
        self.inbound_tokens
            .retain(|_, tok| tok.created_at_nanos >= cutoff);
        let after = self.outbound_tokens.len() + self.inbound_tokens.len();
        before.saturating_sub(after)
    }

    fn enforce_cap(map: &mut BTreeMap<u64, EchoToken>, max_entries: usize) {
        while map.len() > max_entries {
            if let Some(first_key) = map.keys().next().copied() {
                map.remove(&first_key);
            } else {
                break;
            }
        }
    }

    pub fn register_outbound(
        &mut self,
        origin: EndpointId,
        address: &str,
        args: &[OscArg],
        now_nanos: u64,
    ) -> EchoToken {
        self.evict_expired(now_nanos);
        let token = EchoToken {
            token_id: self.next_token_id,
            origin,
            address: address.to_string(),
            value_fingerprint: fingerprint_osc_args(args),
            created_at_nanos: now_nanos,
        };
        self.next_token_id = self.next_token_id.saturating_add(1);
        self.outbound_tokens.insert(token.token_id, token.clone());
        Self::enforce_cap(&mut self.outbound_tokens, self.max_entries);
        token
    }

    pub fn should_suppress_inbound(
        &mut self,
        origin: &EndpointId,
        address: &str,
        args: &[OscArg],
        now_nanos: u64,
    ) -> Option<SuppressionReason> {
        self.evict_expired(now_nanos);
        if self.is_origin_blocked(origin) {
            return Some(SuppressionReason::BlockedOrigin);
        }
        let fp = fingerprint_osc_args(args);
        if let Some((token_id, _)) = self.outbound_tokens.iter().find(|(_, tok)| {
            tok.address == address && tok.value_fingerprint == fp && tok.origin != *origin
        }) {
            return Some(SuppressionReason::OutboundEchoMatch {
                token_id: *token_id,
            });
        }
        if let Some((token_id, _)) = self.inbound_tokens.iter().find(|(_, tok)| {
            tok.address == address && tok.value_fingerprint == fp && tok.origin == *origin
        }) {
            return Some(SuppressionReason::DuplicateInboundBurst {
                token_id: *token_id,
            });
        }
        let token = EchoToken {
            token_id: self.next_token_id,
            origin: origin.clone(),
            address: address.to_string(),
            value_fingerprint: fp,
            created_at_nanos: now_nanos,
        };
        self.next_token_id = self.next_token_id.saturating_add(1);
        self.inbound_tokens.insert(token.token_id, token);
        Self::enforce_cap(&mut self.inbound_tokens, self.max_entries);
        None
    }

    pub fn active_token_count(&self) -> usize {
        self.outbound_tokens.len() + self.inbound_tokens.len()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouterConfig {
    pub version: OscVersion,
    pub codec_limits: OscCodecLimits,
    pub pattern_limits: PatternLimits,
    pub bundle_policy: BundleDropPolicy,
    pub suppression_window_nanos: u64,
    pub max_suppression_entries: usize,
}

impl Default for RouterConfig {
    fn default() -> Self {
        Self {
            version: OscVersion::V1_1,
            codec_limits: OscCodecLimits::default(),
            pattern_limits: PatternLimits::default(),
            bundle_policy: BundleDropPolicy::default(),
            suppression_window_nanos: 100_000_000,
            max_suppression_entries: 256,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RouteDecision {
    Routed {
        route_id: String,
        target_param: String,
        mapped_value: Option<f64>,
        specificity: u32,
    },
    RateLimited {
        route_id: String,
        target_param: String,
    },
    Suppressed {
        reason: SuppressionReason,
    },
    DroppedExpiredBundle {
        age_nanos: u128,
    },
    DroppedFutureBundle {
        ahead_nanos: u128,
    },
    DroppedEmptyBundle,
    Unmatched,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RouterReport {
    pub total_messages: usize,
    pub routed_count: usize,
    pub rate_limited_count: usize,
    pub suppressed_count: usize,
    pub dropped_bundles: usize,
    pub unmatched_count: usize,
    pub decisions: Vec<RouteDecision>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationSummary {
    pub total_rules: usize,
    pub enabled_rules: usize,
    pub max_specificity: u32,
}

#[derive(Debug, Clone)]
pub struct OscBundleRouter {
    pub config: RouterConfig,
    pub routes: RouteTable,
    pub rate_limiter: RateLimiter,
    pub echo_state: EchoSuppressionState,
}

impl OscBundleRouter {
    pub fn new(config: RouterConfig, routes: RouteTable) -> Self {
        let echo_state = EchoSuppressionState::new(
            config.suppression_window_nanos,
            config.max_suppression_entries,
        );
        Self {
            config,
            routes,
            rate_limiter: RateLimiter::new(),
            echo_state,
        }
    }

    pub fn validate_configuration(&self) -> Result<ValidationSummary, Vec<OscError>> {
        let mut errors = Vec::new();
        if self.config.codec_limits.max_packet_bytes == 0
            || self.config.codec_limits.max_bundle_depth == 0
        {
            errors.push(OscError::new(
                OscErrorCode::InvalidConfig,
                "编解码限制参数必须大于零",
                "config.codec_limits",
            ));
        }
        if self.config.max_suppression_entries == 0 {
            errors.push(OscError::new(
                OscErrorCode::InvalidConfig,
                "回环抑制表容量上限必须大于零",
                "config.max_suppression_entries",
            ));
        }
        let mut seen_ids = BTreeSet::new();
        let mut enabled_rules = 0usize;
        let mut max_specificity = 0u32;

        for (idx, rule) in self.routes.rules.iter().enumerate() {
            let path = format!("routes[{idx}]");
            if !seen_ids.insert(rule.route_id.clone()) {
                errors.push(OscError::new(
                    OscErrorCode::DuplicateRouteId,
                    "存在重复的路由规则标识",
                    &path,
                ));
            }
            match validate_osc_pattern(&rule.pattern, &self.config.pattern_limits) {
                Ok(stats) => {
                    if rule.enabled {
                        enabled_rules += 1;
                        if stats.specificity > max_specificity {
                            max_specificity = stats.specificity;
                        }
                    }
                }
                Err(err) => errors.push(err),
            }
            if let Some(rm) = &rule.range_map {
                if let Err(err) = rm.validate(&format!("{path}.range_map")) {
                    errors.push(err);
                }
            }
            if let Some(rl) = &rule.rate_limit {
                if let Err(err) = rl.validate(&format!("{path}.rate_limit")) {
                    errors.push(err);
                }
            }
        }

        if errors.is_empty() {
            Ok(ValidationSummary {
                total_rules: self.routes.rules.len(),
                enabled_rules,
                max_specificity,
            })
        } else {
            Err(errors)
        }
    }

    pub fn process_packet_bytes(
        &mut self,
        origin: EndpointId,
        bytes: &[u8],
        now_unix_nanos: u128,
    ) -> Result<RouterReport, OscError> {
        let packet = decode_packet(bytes, self.config.version, &self.config.codec_limits)?;
        self.process_packet(origin, &packet, now_unix_nanos)
    }

    pub fn process_packet(
        &mut self,
        origin: EndpointId,
        packet: &OscPacket,
        now_unix_nanos: u128,
    ) -> Result<RouterReport, OscError> {
        let mut report = RouterReport::default();
        self.process_packet_inner(&origin, packet, now_unix_nanos, &mut report)?;
        Ok(report)
    }

    fn process_packet_inner(
        &mut self,
        origin: &EndpointId,
        packet: &OscPacket,
        now_unix_nanos: u128,
        report: &mut RouterReport,
    ) -> Result<(), OscError> {
        match packet {
            OscPacket::Bundle(bundle) => {
                if bundle.elements.is_empty() && self.config.bundle_policy.drop_empty_bundles {
                    report.dropped_bundles += 1;
                    report.decisions.push(RouteDecision::DroppedEmptyBundle);
                    report.warnings.push("已丢弃空 Bundle 报文".to_string());
                    return Ok(());
                }
                if let Some(target_nanos) = bundle.timetag.to_unix_nanos() {
                    if target_nanos < now_unix_nanos {
                        let age = now_unix_nanos - target_nanos;
                        if age > u128::from(self.config.bundle_policy.max_lateness_nanos) {
                            report.dropped_bundles += 1;
                            report
                                .decisions
                                .push(RouteDecision::DroppedExpiredBundle { age_nanos: age });
                            report
                                .warnings
                                .push("已丢弃超出允许延迟阈值的过期 Bundle".to_string());
                            return Ok(());
                        }
                    } else {
                        let ahead = target_nanos - now_unix_nanos;
                        if ahead > u128::from(self.config.bundle_policy.allow_future_nanos) {
                            report.dropped_bundles += 1;
                            report
                                .decisions
                                .push(RouteDecision::DroppedFutureBundle { ahead_nanos: ahead });
                            report
                                .warnings
                                .push("已丢弃超出未来时间窗口的 Bundle".to_string());
                            return Ok(());
                        }
                    }
                }
                for elem in &bundle.elements {
                    self.process_packet_inner(origin, elem, now_unix_nanos, report)?;
                }
                Ok(())
            }
            OscPacket::Message(msg) => {
                report.total_messages += 1;
                let now_u64 = u64::try_from(now_unix_nanos).unwrap_or(u64::MAX);
                if let Some(reason) = self.echo_state.should_suppress_inbound(
                    origin,
                    &msg.address,
                    &msg.args,
                    now_u64,
                ) {
                    report.suppressed_count += 1;
                    report.decisions.push(RouteDecision::Suppressed { reason });
                    return Ok(());
                }
                let Some((rule, specificity)) = self
                    .routes
                    .resolve_best(&msg.address, &self.config.pattern_limits)?
                else {
                    report.unmatched_count += 1;
                    report.decisions.push(RouteDecision::Unmatched);
                    return Ok(());
                };
                if let Some(rl) = rule.rate_limit {
                    if !self
                        .rate_limiter
                        .check_and_record(&rule.route_id, rl, now_u64)
                    {
                        report.rate_limited_count += 1;
                        report.decisions.push(RouteDecision::RateLimited {
                            route_id: rule.route_id.clone(),
                            target_param: rule.target_param.clone(),
                        });
                        return Ok(());
                    }
                }
                let mapped_value =
                    match (&rule.range_map, msg.args.first().and_then(OscArg::as_f64)) {
                        (Some(rm), Some(raw)) => Some(rm.apply(raw)?),
                        (None, Some(raw)) => Some(raw),
                        _ => None,
                    };
                report.routed_count += 1;
                report.decisions.push(RouteDecision::Routed {
                    route_id: rule.route_id.clone(),
                    target_param: rule.target_param.clone(),
                    mapped_value,
                    specificity,
                });
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests;
