use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_PLIST_INPUT_BYTES: usize = 4 * 1024 * 1024;
const MAX_NESTING_DEPTH: usize = 32;
const MAX_PRESET_NAME_BYTES: usize = 256;
const MAX_CHUNK_KEY_BYTES: usize = 128;
const MAX_RENDER_QUALITY: i64 = 127;
const MIN_RENDER_QUALITY: i64 = 0;
const CANONICAL_AUPRESET_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AupresetError {
    InputTooLarge {
        actual: usize,
        max: usize,
    },
    NestingTooDeep {
        depth: usize,
        max: usize,
    },
    XmlSyntax(String),
    TruncatedInput(String),
    MismatchedTag {
        wanted: String,
        actual: String,
    },
    DuplicateKey(String),
    InvalidBase64(String),
    InvalidNumber(String),
    InvalidEntity(String),
    MissingRequiredKey(String),
    InvalidFieldType {
        key: String,
        wanted: String,
    },
    InvalidFourCc {
        key: String,
        value: i64,
    },
    InvalidPresetName(String),
    InvalidRenderQuality(i64),
    NonFiniteParameter {
        key: String,
        value: String,
    },
    InvalidChunkKey(String),
    ChunkTooLarge {
        key: String,
        actual: usize,
        max: usize,
    },
    TotalChunksTooLarge {
        actual: usize,
        max: usize,
    },
    TooManyChunks {
        actual: usize,
        max: usize,
    },
    DisallowedChunkKey(String),
    InvalidChunkMagic {
        key: String,
    },
    ChunkChecksumMismatch {
        key: String,
        wanted: u32,
        actual: u32,
    },
    UnsupportedFutureVersion {
        actual: u32,
        max: u32,
    },
    MigrationFailed {
        from: u32,
        to: u32,
        reason: String,
    },
}

impl fmt::Display for AupresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooLarge { actual, max } => {
                write!(
                    f,
                    "属性列表输入超出大小上限：实际 {actual} 字节，上限 {max} 字节"
                )
            }
            Self::NestingTooDeep { depth, max } => {
                write!(f, "属性列表嵌套层级过深：实际 {depth} 层，上限 {max} 层")
            }
            Self::XmlSyntax(detail) => {
                write!(f, "属性列表语法错误：{detail}")
            }
            Self::TruncatedInput(detail) => {
                write!(f, "属性列表意外结束：{detail}")
            }
            Self::MismatchedTag { wanted, actual } => {
                write!(f, "标签不匹配：期望 {wanted}，实际 {actual}")
            }
            Self::DuplicateKey(key) => {
                write!(f, "字典中存在重复键：{key}")
            }
            Self::InvalidBase64(detail) => {
                write!(f, "无效的 Base64 数据块：{detail}")
            }
            Self::InvalidNumber(raw) => {
                write!(f, "无效的数值字段：{raw}")
            }
            Self::InvalidEntity(entity) => {
                write!(f, "不支持的转义实体：{entity}")
            }
            Self::MissingRequiredKey(key) => {
                write!(f, "缺少必需键：{key}")
            }
            Self::InvalidFieldType { key, wanted } => {
                write!(f, "键 {key} 的值类型无效，期望 {wanted}")
            }
            Self::InvalidFourCc { key, value } => {
                write!(f, "键 {key} 的四字符标识无效：{value}")
            }
            Self::InvalidPresetName(detail) => {
                write!(f, "预设名称无效：{detail}")
            }
            Self::InvalidRenderQuality(value) => {
                write!(f, "渲染质量参数超出有效范围（0 到 127）：{value}")
            }
            Self::NonFiniteParameter { key, value } => {
                write!(f, "参数 {key} 包含非有限数值：{value}")
            }
            Self::InvalidChunkKey(key) => {
                write!(f, "自定义数据块键名无效：{key}")
            }
            Self::ChunkTooLarge { key, actual, max } => {
                write!(
                    f,
                    "自定义数据块 {key} 超出大小上限：实际 {actual} 字节，上限 {max} 字节"
                )
            }
            Self::TotalChunksTooLarge { actual, max } => {
                write!(
                    f,
                    "自定义数据块总大小超出上限：实际 {actual} 字节，上限 {max} 字节"
                )
            }
            Self::TooManyChunks { actual, max } => {
                write!(
                    f,
                    "自定义数据块数量超出上限：实际 {actual} 个，上限 {max} 个"
                )
            }
            Self::DisallowedChunkKey(key) => {
                write!(f, "自定义数据块键名不在允许列表中：{key}")
            }
            Self::InvalidChunkMagic { key } => {
                write!(f, "自定义数据块 {key} 的魔数头校验失败")
            }
            Self::ChunkChecksumMismatch {
                key,
                wanted,
                actual,
            } => {
                write!(
                    f,
                    "自定义数据块 {key} 的校验和不匹配：期望 0x{wanted:08x}，实际 0x{actual:08x}"
                )
            }
            Self::UnsupportedFutureVersion { actual, max } => {
                write!(f, "不支持的未来预设版本：实际 {actual}，当前最高支持 {max}")
            }
            Self::MigrationFailed { from, to, reason } => {
                write!(f, "预设版本迁移失败（v{from} -> v{to}）：{reason}")
            }
        }
    }
}

impl std::error::Error for AupresetError {}

#[derive(Debug, Clone, PartialEq)]
pub enum AupresetValue {
    String(String),
    Integer(i64),
    Real(f64),
    Boolean(bool),
    Data(Vec<u8>),
    Array(Vec<AupresetValue>),
    Dict(BTreeMap<String, AupresetValue>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AupresetComponentId {
    pub au_type: u32,
    pub subtype: u32,
    pub manufacturer: u32,
}

impl AupresetComponentId {
    pub fn from_fourcc_bytes(au_type: [u8; 4], subtype: [u8; 4], manufacturer: [u8; 4]) -> Self {
        Self {
            au_type: u32::from_be_bytes(au_type),
            subtype: u32::from_be_bytes(subtype),
            manufacturer: u32::from_be_bytes(manufacturer),
        }
    }

    pub fn validate(&self) -> Result<(), AupresetError> {
        validate_fourcc("type", self.au_type)?;
        validate_fourcc("subtype", self.subtype)?;
        validate_fourcc("manufacturer", self.manufacturer)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AupresetCustomChunk {
    pub key: String,
    pub payload: Vec<u8>,
    pub crc32: u32,
    pub schema_tag: Option<String>,
}

impl AupresetCustomChunk {
    pub fn new(key: String, payload: Vec<u8>, schema_tag: Option<String>) -> Self {
        let crc32 = compute_crc32(&payload);
        Self {
            key,
            payload,
            crc32,
            schema_tag,
        }
    }

    pub fn verify_checksum(&self) -> Result<(), AupresetError> {
        let actual = compute_crc32(&self.payload);
        if actual != self.crc32 {
            return Err(AupresetError::ChunkChecksumMismatch {
                key: self.key.clone(),
                wanted: self.crc32,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AupresetDocument {
    pub version: u32,
    pub component: AupresetComponentId,
    pub name: String,
    pub data: Vec<u8>,
    pub render_quality: Option<i64>,
    pub element_name: Option<String>,
    pub parameters: BTreeMap<String, f64>,
    pub custom_chunks: BTreeMap<String, AupresetCustomChunk>,
    pub extra_keys: BTreeMap<String, AupresetValue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomChunkPolicy {
    pub max_chunk_bytes: usize,
    pub max_total_bytes: usize,
    pub max_chunk_count: usize,
    pub allowed_keys: Option<BTreeSet<String>>,
    pub required_magic: BTreeMap<String, Vec<u8>>,
    pub verify_checksums: bool,
}

impl Default for CustomChunkPolicy {
    fn default() -> Self {
        Self {
            max_chunk_bytes: 512 * 1024,
            max_total_bytes: 2 * 1024 * 1024,
            max_chunk_count: 64,
            allowed_keys: None,
            required_magic: BTreeMap::new(),
            verify_checksums: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FutureVersionPolicy {
    Reject,
    AllowWithWarning,
    ClampToTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AupresetMigrationPolicy {
    pub target_version: u32,
    pub future_policy: FutureVersionPolicy,
    pub default_preset_name: String,
}

impl Default for AupresetMigrationPolicy {
    fn default() -> Self {
        Self {
            target_version: CANONICAL_AUPRESET_VERSION,
            future_policy: FutureVersionPolicy::Reject,
            default_preset_name: String::from("未命名预设"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationStepRecord {
    pub from_version: u32,
    pub to_version: u32,
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationReport {
    pub document: AupresetDocument,
    pub steps: Vec<MigrationStepRecord>,
    pub warnings: Vec<String>,
}

pub fn compute_crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &byte in bytes {
        crc ^= u32::from(byte);
        let mut bit = 0;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xedb8_8320;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
    }
    !crc
}

pub fn validate_fourcc(key: &str, value: u32) -> Result<(), AupresetError> {
    let bytes = value.to_be_bytes();
    let valid = value != 0 && bytes.iter().all(|&b| (0x20..=0x7e).contains(&b));
    if !valid {
        return Err(AupresetError::InvalidFourCc {
            key: key.to_string(),
            value: i64::from(value),
        });
    }
    Ok(())
}

pub fn validate_preset_name(name: &str) -> Result<(), AupresetError> {
    if name.trim().is_empty() {
        return Err(AupresetError::InvalidPresetName(String::from(
            "名称不能为空",
        )));
    }
    if name.len() > MAX_PRESET_NAME_BYTES {
        return Err(AupresetError::InvalidPresetName(format!(
            "名称超出长度上限（{} 字节）",
            MAX_PRESET_NAME_BYTES
        )));
    }
    if name.chars().any(|ch| ch.is_control()) {
        return Err(AupresetError::InvalidPresetName(String::from(
            "名称包含非法控制字符",
        )));
    }
    Ok(())
}

pub fn validate_chunk_key(key: &str) -> Result<(), AupresetError> {
    if key.is_empty() || key.len() > MAX_CHUNK_KEY_BYTES {
        return Err(AupresetError::InvalidChunkKey(key.to_string()));
    }
    if key
        .chars()
        .any(|ch| ch.is_control() || ch == '/' || ch == '\\' || ch.is_whitespace())
    {
        return Err(AupresetError::InvalidChunkKey(key.to_string()));
    }
    Ok(())
}

pub fn validate_custom_chunk(
    chunk: &AupresetCustomChunk,
    policy: &CustomChunkPolicy,
) -> Result<(), AupresetError> {
    validate_chunk_key(&chunk.key)?;
    if let Some(allowed) = &policy.allowed_keys
        && !allowed.contains(&chunk.key)
    {
        return Err(AupresetError::DisallowedChunkKey(chunk.key.clone()));
    }
    if chunk.payload.len() > policy.max_chunk_bytes {
        return Err(AupresetError::ChunkTooLarge {
            key: chunk.key.clone(),
            actual: chunk.payload.len(),
            max: policy.max_chunk_bytes,
        });
    }
    if let Some(magic) = policy.required_magic.get(&chunk.key)
        && !chunk.payload.starts_with(magic)
    {
        return Err(AupresetError::InvalidChunkMagic {
            key: chunk.key.clone(),
        });
    }
    if policy.verify_checksums {
        chunk.verify_checksum()?;
    }
    Ok(())
}

pub fn validate_aupreset_document(
    doc: &AupresetDocument,
    chunk_policy: &CustomChunkPolicy,
) -> Result<(), AupresetError> {
    doc.component.validate()?;
    validate_preset_name(&doc.name)?;
    if let Some(quality) = doc.render_quality
        && !(MIN_RENDER_QUALITY..=MAX_RENDER_QUALITY).contains(&quality)
    {
        return Err(AupresetError::InvalidRenderQuality(quality));
    }
    for (param_key, &param_val) in &doc.parameters {
        if param_key.trim().is_empty() {
            return Err(AupresetError::InvalidFieldType {
                key: String::from("parameters"),
                wanted: String::from("非空参数键"),
            });
        }
        if !param_val.is_finite() {
            return Err(AupresetError::NonFiniteParameter {
                key: param_key.clone(),
                value: param_val.to_string(),
            });
        }
    }
    if doc.custom_chunks.len() > chunk_policy.max_chunk_count {
        return Err(AupresetError::TooManyChunks {
            actual: doc.custom_chunks.len(),
            max: chunk_policy.max_chunk_count,
        });
    }
    let mut total_bytes: usize = 0;
    for (map_key, chunk) in &doc.custom_chunks {
        if map_key != &chunk.key {
            return Err(AupresetError::InvalidChunkKey(map_key.clone()));
        }
        validate_custom_chunk(chunk, chunk_policy)?;
        total_bytes = total_bytes.checked_add(chunk.payload.len()).ok_or(
            AupresetError::TotalChunksTooLarge {
                actual: usize::MAX,
                max: chunk_policy.max_total_bytes,
            },
        )?;
        if total_bytes > chunk_policy.max_total_bytes {
            return Err(AupresetError::TotalChunksTooLarge {
                actual: total_bytes,
                max: chunk_policy.max_total_bytes,
            });
        }
    }
    Ok(())
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut idx = 0;
    while idx < input.len() {
        let b0 = input[idx];
        let b1 = if idx + 1 < input.len() {
            input[idx + 1]
        } else {
            0
        };
        let b2 = if idx + 2 < input.len() {
            input[idx + 2]
        } else {
            0
        };
        let c0 = (b0 >> 2) as usize;
        let c1 = (((b0 & 0x03) << 4) | (b1 >> 4)) as usize;
        let c2 = (((b1 & 0x0f) << 2) | (b2 >> 6)) as usize;
        let c3 = (b2 & 0x3f) as usize;
        out.push(TABLE[c0] as char);
        out.push(TABLE[c1] as char);
        if idx + 1 < input.len() {
            out.push(TABLE[c2] as char);
        } else {
            out.push('=');
        }
        if idx + 2 < input.len() {
            out.push(TABLE[c3] as char);
        } else {
            out.push('=');
        }
        idx += 3;
    }
    out
}

fn decode_base64_char(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>, AupresetError> {
    let cleaned: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    if cleaned.len() % 4 != 0 {
        return Err(AupresetError::InvalidBase64(String::from(
            "长度不是 4 的倍数",
        )));
    }
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    let mut idx = 0;
    while idx < cleaned.len() {
        let q0 = cleaned[idx];
        let q1 = cleaned[idx + 1];
        let q2 = cleaned[idx + 2];
        let q3 = cleaned[idx + 3];
        let is_last = idx + 4 == cleaned.len();
        let v0 = decode_base64_char(q0)
            .ok_or_else(|| AupresetError::InvalidBase64(String::from("包含非法字符")))?;
        let v1 = decode_base64_char(q1)
            .ok_or_else(|| AupresetError::InvalidBase64(String::from("包含非法字符")))?;
        out.push((v0 << 2) | (v1 >> 4));
        if q2 == b'=' {
            if !is_last || q3 != b'=' {
                return Err(AupresetError::InvalidBase64(String::from("填充位置非法")));
            }
            if (v1 & 0x0f) != 0 {
                return Err(AupresetError::InvalidBase64(String::from("非零填充位")));
            }
            break;
        }
        let v2 = decode_base64_char(q2)
            .ok_or_else(|| AupresetError::InvalidBase64(String::from("包含非法字符")))?;
        out.push((v1 << 4) | (v2 >> 2));
        if q3 == b'=' {
            if !is_last {
                return Err(AupresetError::InvalidBase64(String::from("填充位置非法")));
            }
            if (v2 & 0x03) != 0 {
                return Err(AupresetError::InvalidBase64(String::from("非零填充位")));
            }
            break;
        }
        let v3 = decode_base64_char(q3)
            .ok_or_else(|| AupresetError::InvalidBase64(String::from("包含非法字符")))?;
        out.push((v2 << 6) | v3);
        idx += 4;
    }
    Ok(out)
}

fn escape_xml(input: &str, out: &mut String) {
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
}

fn unescape_xml(input: &str) -> Result<String, AupresetError> {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp_pos) = rest.find('&') {
        out.push_str(&rest[..amp_pos]);
        let after_amp = &rest[amp_pos + 1..];
        let semi_pos = after_amp
            .find(';')
            .ok_or_else(|| AupresetError::InvalidEntity(String::from("缺少分号")))?;
        let entity = &after_amp[..semi_pos];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            other if other.starts_with("#x") => {
                let code = u32::from_str_radix(&other[2..], 16)
                    .map_err(|_| AupresetError::InvalidEntity(other.to_string()))?;
                let ch = char::from_u32(code)
                    .ok_or_else(|| AupresetError::InvalidEntity(other.to_string()))?;
                out.push(ch);
            }
            other if other.starts_with('#') => {
                let code = other[1..]
                    .parse::<u32>()
                    .map_err(|_| AupresetError::InvalidEntity(other.to_string()))?;
                let ch = char::from_u32(code)
                    .ok_or_else(|| AupresetError::InvalidEntity(other.to_string()))?;
                out.push(ch);
            }
            other => return Err(AupresetError::InvalidEntity(other.to_string())),
        }
        rest = &after_amp[semi_pos + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn push_indent(out: &mut String, depth: usize) {
    let mut i = 0;
    while i < depth {
        out.push_str("  ");
        i += 1;
    }
}

fn encode_value_xml(
    value: &AupresetValue,
    depth: usize,
    out: &mut String,
) -> Result<(), AupresetError> {
    if depth > MAX_NESTING_DEPTH {
        return Err(AupresetError::NestingTooDeep {
            depth,
            max: MAX_NESTING_DEPTH,
        });
    }
    match value {
        AupresetValue::String(s) => {
            push_indent(out, depth);
            out.push_str("<string>");
            escape_xml(s, out);
            out.push_str("</string>\n");
        }
        AupresetValue::Integer(n) => {
            push_indent(out, depth);
            out.push_str("<integer>");
            out.push_str(&n.to_string());
            out.push_str("</integer>\n");
        }
        AupresetValue::Real(v) => {
            if !v.is_finite() {
                return Err(AupresetError::InvalidNumber(v.to_string()));
            }
            push_indent(out, depth);
            out.push_str("<real>");
            out.push_str(&v.to_string());
            out.push_str("</real>\n");
        }
        AupresetValue::Boolean(true) => {
            push_indent(out, depth);
            out.push_str("<true/>\n");
        }
        AupresetValue::Boolean(false) => {
            push_indent(out, depth);
            out.push_str("<false/>\n");
        }
        AupresetValue::Data(bytes) => {
            push_indent(out, depth);
            out.push_str("<data>");
            out.push_str(&encode_base64(bytes));
            out.push_str("</data>\n");
        }
        AupresetValue::Array(items) => {
            push_indent(out, depth);
            out.push_str("<array>\n");
            for item in items {
                encode_value_xml(item, depth + 1, out)?;
            }
            push_indent(out, depth);
            out.push_str("</array>\n");
        }
        AupresetValue::Dict(map) => {
            push_indent(out, depth);
            out.push_str("<dict>\n");
            for (k, v) in map {
                push_indent(out, depth + 1);
                out.push_str("<key>");
                escape_xml(k, out);
                out.push_str("</key>\n");
                encode_value_xml(v, depth + 1, out)?;
            }
            push_indent(out, depth);
            out.push_str("</dict>\n");
        }
    }
    Ok(())
}

pub fn encode_plist_xml(root: &AupresetValue) -> Result<String, AupresetError> {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<plist version=\"1.0\">\n");
    encode_value_xml(root, 0, &mut out)?;
    out.push_str("</plist>\n");
    Ok(out)
}

struct XmlCursor<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> XmlCursor<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
    }

    fn remaining(&self) -> &'a str {
        &self.input[self.pos..]
    }

    fn skip_ws(&mut self) {
        let bytes = self.input.as_bytes();
        while self.pos < bytes.len() && bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn skip_header(&mut self) -> Result<(), AupresetError> {
        loop {
            self.skip_ws();
            let rem = self.remaining();
            if rem.starts_with("<?") {
                let end = rem
                    .find("?>")
                    .ok_or_else(|| AupresetError::TruncatedInput(String::from("XML 声明未闭合")))?;
                self.pos += end + 2;
            } else if rem.starts_with("<!") {
                let end = rem
                    .find('>')
                    .ok_or_else(|| AupresetError::TruncatedInput(String::from("DOCTYPE 未闭合")))?;
                self.pos += end + 1;
            } else {
                break;
            }
        }
        Ok(())
    }

    fn consume_char(&mut self, wanted: char) -> Result<(), AupresetError> {
        let mut chars = self.remaining().chars();
        match chars.next() {
            Some(ch) if ch == wanted => {
                self.pos += ch.len_utf8();
                Ok(())
            }
            Some(ch) => Err(AupresetError::XmlSyntax(format!(
                "期望字符 '{wanted}'，实际 '{ch}'"
            ))),
            None => Err(AupresetError::TruncatedInput(format!(
                "期望字符 '{wanted}'"
            ))),
        }
    }

    fn read_tag(&mut self) -> Result<(String, bool, bool), AupresetError> {
        self.skip_ws();
        self.consume_char('<')?;
        let rem = self.remaining();
        let close_pos = rem
            .find('>')
            .ok_or_else(|| AupresetError::TruncatedInput(String::from("标签未闭合")))?;
        let raw_inside = &rem[..close_pos];
        self.pos += close_pos + 1;
        let trimmed = raw_inside.trim();
        if trimmed.is_empty() {
            return Err(AupresetError::XmlSyntax(String::from("空标签")));
        }
        let (after_prefix, is_closing) = match trimmed.strip_prefix('/') {
            Some(rest) => (rest, true),
            None => (trimmed, false),
        };
        let (without_slashes, is_self_closing) = if !is_closing {
            match after_prefix.strip_suffix('/') {
                Some(rest) => (rest.trim(), true),
                None => (after_prefix.trim(), false),
            }
        } else {
            (after_prefix.trim(), false)
        };
        let name = without_slashes
            .split_whitespace()
            .next()
            .ok_or_else(|| AupresetError::XmlSyntax(String::from("标签名为空")))?;
        Ok((name.to_string(), is_closing, is_self_closing))
    }

    fn read_text_until_close(&mut self, tag_name: &str) -> Result<String, AupresetError> {
        let closing = format!("</{tag_name}>");
        let rem = self.remaining();
        let end = rem
            .find(&closing)
            .ok_or_else(|| AupresetError::TruncatedInput(format!("缺少闭合标签 {closing}")))?;
        let raw_text = &rem[..end];
        self.pos += end + closing.len();
        unescape_xml(raw_text)
    }

    fn parse_value(&mut self, depth: usize) -> Result<AupresetValue, AupresetError> {
        if depth > MAX_NESTING_DEPTH {
            return Err(AupresetError::NestingTooDeep {
                depth,
                max: MAX_NESTING_DEPTH,
            });
        }
        let (tag, is_closing, is_self_closing) = self.read_tag()?;
        if is_closing {
            return Err(AupresetError::XmlSyntax(format!("意外的闭合标签 </{tag}>")));
        }
        match tag.as_str() {
            "string" => {
                if is_self_closing {
                    Ok(AupresetValue::String(String::new()))
                } else {
                    Ok(AupresetValue::String(self.read_text_until_close("string")?))
                }
            }
            "integer" => {
                if is_self_closing {
                    return Err(AupresetError::InvalidNumber(String::new()));
                }
                let text = self.read_text_until_close("integer")?;
                let num = text
                    .trim()
                    .parse::<i64>()
                    .map_err(|_| AupresetError::InvalidNumber(text))?;
                Ok(AupresetValue::Integer(num))
            }
            "real" => {
                if is_self_closing {
                    return Err(AupresetError::InvalidNumber(String::new()));
                }
                let text = self.read_text_until_close("real")?;
                let num = text
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| AupresetError::InvalidNumber(text.clone()))?;
                if !num.is_finite() {
                    return Err(AupresetError::InvalidNumber(text));
                }
                Ok(AupresetValue::Real(num))
            }
            "true" => {
                if !is_self_closing {
                    let text = self.read_text_until_close("true")?;
                    if !text.trim().is_empty() {
                        return Err(AupresetError::XmlSyntax(String::from("true 标签必须为空")));
                    }
                }
                Ok(AupresetValue::Boolean(true))
            }
            "false" => {
                if !is_self_closing {
                    let text = self.read_text_until_close("false")?;
                    if !text.trim().is_empty() {
                        return Err(AupresetError::XmlSyntax(String::from("false 标签必须为空")));
                    }
                }
                Ok(AupresetValue::Boolean(false))
            }
            "data" => {
                if is_self_closing {
                    Ok(AupresetValue::Data(Vec::new()))
                } else {
                    let text = self.read_text_until_close("data")?;
                    let bytes = decode_base64(&text)?;
                    Ok(AupresetValue::Data(bytes))
                }
            }
            "array" => {
                if is_self_closing {
                    return Ok(AupresetValue::Array(Vec::new()));
                }
                let mut items = Vec::new();
                loop {
                    self.skip_ws();
                    if self.remaining().starts_with("</") {
                        let (close_tag, close_flag, _) = self.read_tag()?;
                        if !close_flag || close_tag != "array" {
                            return Err(AupresetError::MismatchedTag {
                                wanted: String::from("/array"),
                                actual: close_tag,
                            });
                        }
                        break;
                    }
                    items.push(self.parse_value(depth + 1)?);
                }
                Ok(AupresetValue::Array(items))
            }
            "dict" => {
                if is_self_closing {
                    return Ok(AupresetValue::Dict(BTreeMap::new()));
                }
                let mut map = BTreeMap::new();
                loop {
                    self.skip_ws();
                    if self.remaining().starts_with("</") {
                        let (close_tag, close_flag, _) = self.read_tag()?;
                        if !close_flag || close_tag != "dict" {
                            return Err(AupresetError::MismatchedTag {
                                wanted: String::from("/dict"),
                                actual: close_tag,
                            });
                        }
                        break;
                    }
                    let (key_tag, key_closing, key_self) = self.read_tag()?;
                    if key_closing || key_tag != "key" {
                        return Err(AupresetError::MismatchedTag {
                            wanted: String::from("key"),
                            actual: key_tag,
                        });
                    }
                    let key_name = if key_self {
                        String::new()
                    } else {
                        self.read_text_until_close("key")?
                    };
                    if map.contains_key(&key_name) {
                        return Err(AupresetError::DuplicateKey(key_name));
                    }
                    let val = self.parse_value(depth + 1)?;
                    map.insert(key_name, val);
                }
                Ok(AupresetValue::Dict(map))
            }
            other => Err(AupresetError::XmlSyntax(format!("不支持的标签：<{other}>"))),
        }
    }
}

pub fn decode_plist_xml(xml: &str) -> Result<AupresetValue, AupresetError> {
    if xml.len() > MAX_PLIST_INPUT_BYTES {
        return Err(AupresetError::InputTooLarge {
            actual: xml.len(),
            max: MAX_PLIST_INPUT_BYTES,
        });
    }
    let mut cursor = XmlCursor::new(xml);
    cursor.skip_header()?;
    let (open_tag, is_closing, is_self) = cursor.read_tag()?;
    if is_closing || is_self || open_tag != "plist" {
        return Err(AupresetError::MismatchedTag {
            wanted: String::from("plist"),
            actual: open_tag,
        });
    }
    let value = cursor.parse_value(0)?;
    let (close_tag, close_flag, _) = cursor.read_tag()?;
    if !close_flag || close_tag != "plist" {
        return Err(AupresetError::MismatchedTag {
            wanted: String::from("/plist"),
            actual: close_tag,
        });
    }
    cursor.skip_ws();
    if !cursor.remaining().is_empty() {
        return Err(AupresetError::XmlSyntax(String::from(
            "闭合标签后存在多余内容",
        )));
    }
    Ok(value)
}

fn take_required_u32(
    map: &mut BTreeMap<String, AupresetValue>,
    key: &str,
) -> Result<u32, AupresetError> {
    match map.remove(key) {
        Some(AupresetValue::Integer(n)) if n >= 0 && n <= i64::from(u32::MAX) => Ok(n as u32),
        Some(_) => Err(AupresetError::InvalidFieldType {
            key: key.to_string(),
            wanted: String::from("32 位无符号整数"),
        }),
        None => Err(AupresetError::MissingRequiredKey(key.to_string())),
    }
}

pub fn document_to_plist(doc: &AupresetDocument) -> AupresetValue {
    let mut root = BTreeMap::new();
    for (k, v) in &doc.extra_keys {
        root.insert(k.clone(), v.clone());
    }
    root.insert(
        String::from("version"),
        AupresetValue::Integer(i64::from(doc.version)),
    );
    root.insert(
        String::from("type"),
        AupresetValue::Integer(i64::from(doc.component.au_type)),
    );
    root.insert(
        String::from("subtype"),
        AupresetValue::Integer(i64::from(doc.component.subtype)),
    );
    root.insert(
        String::from("manufacturer"),
        AupresetValue::Integer(i64::from(doc.component.manufacturer)),
    );
    root.insert(
        String::from("name"),
        AupresetValue::String(doc.name.clone()),
    );
    if !doc.data.is_empty() {
        root.insert(String::from("data"), AupresetValue::Data(doc.data.clone()));
    }
    if let Some(quality) = doc.render_quality {
        root.insert(
            String::from("render-quality"),
            AupresetValue::Integer(quality),
        );
    }
    if let Some(element_name) = &doc.element_name {
        root.insert(
            String::from("element-name"),
            AupresetValue::String(element_name.clone()),
        );
    }
    if !doc.parameters.is_empty() {
        let mut params = BTreeMap::new();
        for (k, &v) in &doc.parameters {
            params.insert(k.clone(), AupresetValue::Real(v));
        }
        root.insert(String::from("parameters"), AupresetValue::Dict(params));
    }
    if !doc.custom_chunks.is_empty() {
        let mut chunks_map = BTreeMap::new();
        for (k, chunk) in &doc.custom_chunks {
            let mut entry = BTreeMap::new();
            entry.insert(
                String::from("payload"),
                AupresetValue::Data(chunk.payload.clone()),
            );
            entry.insert(
                String::from("crc32"),
                AupresetValue::Integer(i64::from(chunk.crc32)),
            );
            if let Some(tag) = &chunk.schema_tag {
                entry.insert(String::from("schema"), AupresetValue::String(tag.clone()));
            }
            chunks_map.insert(k.clone(), AupresetValue::Dict(entry));
        }
        root.insert(
            String::from("custom-chunks"),
            AupresetValue::Dict(chunks_map),
        );
    }
    AupresetValue::Dict(root)
}

pub fn plist_to_document(root: AupresetValue) -> Result<AupresetDocument, AupresetError> {
    let mut map = match root {
        AupresetValue::Dict(m) => m,
        _ => {
            return Err(AupresetError::InvalidFieldType {
                key: String::from("root"),
                wanted: String::from("dict"),
            });
        }
    };
    let version = match map.remove("version") {
        Some(AupresetValue::Integer(n)) if n >= 0 && n <= i64::from(u32::MAX) => n as u32,
        Some(_) => {
            return Err(AupresetError::InvalidFieldType {
                key: String::from("version"),
                wanted: String::from("非负整数"),
            });
        }
        None => 0,
    };
    let au_type = take_required_u32(&mut map, "type")?;
    let subtype = take_required_u32(&mut map, "subtype")?;
    let manufacturer = take_required_u32(&mut map, "manufacturer")?;
    let name = match map.remove("name") {
        Some(AupresetValue::String(s)) => s,
        Some(_) => {
            return Err(AupresetError::InvalidFieldType {
                key: String::from("name"),
                wanted: String::from("string"),
            });
        }
        None => String::new(),
    };
    let data = match map.remove("data") {
        Some(AupresetValue::Data(bytes)) => bytes,
        Some(_) => {
            return Err(AupresetError::InvalidFieldType {
                key: String::from("data"),
                wanted: String::from("data"),
            });
        }
        None => Vec::new(),
    };
    let render_quality = match map.remove("render-quality") {
        Some(AupresetValue::Integer(n)) => Some(n),
        Some(_) => {
            return Err(AupresetError::InvalidFieldType {
                key: String::from("render-quality"),
                wanted: String::from("integer"),
            });
        }
        None => None,
    };
    let element_name = match map.remove("element-name") {
        Some(AupresetValue::String(s)) => Some(s),
        Some(_) => {
            return Err(AupresetError::InvalidFieldType {
                key: String::from("element-name"),
                wanted: String::from("string"),
            });
        }
        None => None,
    };
    let mut parameters = BTreeMap::new();
    if let Some(val) = map.remove("parameters") {
        let param_map = match val {
            AupresetValue::Dict(m) => m,
            _ => {
                return Err(AupresetError::InvalidFieldType {
                    key: String::from("parameters"),
                    wanted: String::from("dict"),
                });
            }
        };
        for (k, v) in param_map {
            let numeric = match v {
                AupresetValue::Real(r) => r,
                AupresetValue::Integer(i) => i as f64,
                _ => {
                    return Err(AupresetError::InvalidFieldType {
                        key: format!("parameters.{k}"),
                        wanted: String::from("real 或 integer"),
                    });
                }
            };
            if !numeric.is_finite() {
                return Err(AupresetError::NonFiniteParameter {
                    key: k,
                    value: numeric.to_string(),
                });
            }
            parameters.insert(k, numeric);
        }
    }
    let mut custom_chunks = BTreeMap::new();
    if let Some(val) = map.remove("custom-chunks") {
        let chunks_map = match val {
            AupresetValue::Dict(m) => m,
            _ => {
                return Err(AupresetError::InvalidFieldType {
                    key: String::from("custom-chunks"),
                    wanted: String::from("dict"),
                });
            }
        };
        for (k, v) in chunks_map {
            let mut entry = match v {
                AupresetValue::Dict(m) => m,
                _ => {
                    return Err(AupresetError::InvalidFieldType {
                        key: format!("custom-chunks.{k}"),
                        wanted: String::from("dict"),
                    });
                }
            };
            let payload = match entry.remove("payload") {
                Some(AupresetValue::Data(bytes)) => bytes,
                Some(_) => {
                    return Err(AupresetError::InvalidFieldType {
                        key: format!("custom-chunks.{k}.payload"),
                        wanted: String::from("data"),
                    });
                }
                None => {
                    return Err(AupresetError::MissingRequiredKey(format!(
                        "custom-chunks.{k}.payload"
                    )));
                }
            };
            let crc32 = match entry.remove("crc32") {
                Some(AupresetValue::Integer(n)) if n >= 0 && n <= i64::from(u32::MAX) => n as u32,
                Some(_) => {
                    return Err(AupresetError::InvalidFieldType {
                        key: format!("custom-chunks.{k}.crc32"),
                        wanted: String::from("32 位无符号整数"),
                    });
                }
                None => compute_crc32(&payload),
            };
            let schema_tag = match entry.remove("schema") {
                Some(AupresetValue::String(s)) => Some(s),
                Some(_) => {
                    return Err(AupresetError::InvalidFieldType {
                        key: format!("custom-chunks.{k}.schema"),
                        wanted: String::from("string"),
                    });
                }
                None => None,
            };
            custom_chunks.insert(
                k.clone(),
                AupresetCustomChunk {
                    key: k,
                    payload,
                    crc32,
                    schema_tag,
                },
            );
        }
    }
    Ok(AupresetDocument {
        version,
        component: AupresetComponentId {
            au_type,
            subtype,
            manufacturer,
        },
        name,
        data,
        render_quality,
        element_name,
        parameters,
        custom_chunks,
        extra_keys: map,
    })
}

pub fn migrate_aupreset(
    mut doc: AupresetDocument,
    policy: &AupresetMigrationPolicy,
) -> Result<MigrationReport, AupresetError> {
    let mut steps = Vec::new();
    let mut warnings = Vec::new();

    if doc.version > policy.target_version {
        match policy.future_policy {
            FutureVersionPolicy::Reject => {
                return Err(AupresetError::UnsupportedFutureVersion {
                    actual: doc.version,
                    max: policy.target_version,
                });
            }
            FutureVersionPolicy::AllowWithWarning => {
                warnings.push(format!(
                    "保留高于目标版本的预设版本 v{}（目标 v{}）",
                    doc.version, policy.target_version
                ));
                return Ok(MigrationReport {
                    document: doc,
                    steps,
                    warnings,
                });
            }
            FutureVersionPolicy::ClampToTarget => {
                let prev = doc.version;
                doc.version = policy.target_version;
                warnings.push(format!(
                    "已将未来版本 v{prev} 降级标记为目标版本 v{}",
                    policy.target_version
                ));
                steps.push(MigrationStepRecord {
                    from_version: prev,
                    to_version: policy.target_version,
                    actions: vec![String::from("将未来版本号截断为目标版本")],
                });
                return Ok(MigrationReport {
                    document: doc,
                    steps,
                    warnings,
                });
            }
        }
    }

    while doc.version < policy.target_version {
        match doc.version {
            0 => {
                let mut actions = Vec::new();
                if doc.name.trim().is_empty()
                    && let Some(AupresetValue::String(legacy)) =
                        doc.extra_keys.remove("preset-name")
                    && !legacy.trim().is_empty()
                {
                    doc.name = legacy;
                    actions.push(String::from("将 legacy 键 preset-name 迁移至 name"));
                }
                if doc.name.trim().is_empty() {
                    doc.name = policy.default_preset_name.clone();
                    actions.push(String::from("补全缺失的默认预设名称"));
                }
                doc.version = 1;
                actions.push(String::from("版本号从 v0 升级至 v1"));
                steps.push(MigrationStepRecord {
                    from_version: 0,
                    to_version: 1,
                    actions,
                });
            }
            1 => {
                let mut actions = Vec::new();
                if doc.name.trim().is_empty() {
                    doc.name = policy.default_preset_name.clone();
                    actions.push(String::from("补全空预设名称"));
                }
                if let Some(q) = doc.render_quality {
                    let clamped = q.clamp(MIN_RENDER_QUALITY, MAX_RENDER_QUALITY);
                    if clamped != q {
                        doc.render_quality = Some(clamped);
                        actions.push(format!("将 render-quality 从 {q} 规范化为 {clamped}"));
                    }
                }
                if let Some(AupresetValue::Dict(legacy_params)) =
                    doc.extra_keys.remove("legacy-params")
                {
                    let mut migrated_count = 0usize;
                    for (k, v) in legacy_params {
                        let parsed = match v {
                            AupresetValue::Real(r) if r.is_finite() => Some(r),
                            AupresetValue::Integer(i) => Some(i as f64),
                            AupresetValue::String(s) => {
                                s.trim().parse::<f64>().ok().filter(|n| n.is_finite())
                            }
                            _ => None,
                        };
                        if let Some(val) = parsed {
                            doc.parameters.entry(k).or_insert(val);
                            migrated_count += 1;
                        }
                    }
                    if migrated_count > 0 {
                        actions.push(format!("迁移 legacy-params 参数 {migrated_count} 项"));
                    }
                }
                doc.version = 2;
                actions.push(String::from("版本号从 v1 升级至 v2"));
                steps.push(MigrationStepRecord {
                    from_version: 1,
                    to_version: 2,
                    actions,
                });
            }
            current => {
                return Err(AupresetError::MigrationFailed {
                    from: current,
                    to: policy.target_version,
                    reason: String::from("缺少对应的版本迁移规则"),
                });
            }
        }
    }

    Ok(MigrationReport {
        document: doc,
        steps,
        warnings,
    })
}

pub fn encode_aupreset_xml(
    doc: &AupresetDocument,
    chunk_policy: &CustomChunkPolicy,
) -> Result<String, AupresetError> {
    validate_aupreset_document(doc, chunk_policy)?;
    let plist = document_to_plist(doc);
    encode_plist_xml(&plist)
}

pub fn decode_migrate_and_validate_aupreset(
    xml: &str,
    migration_policy: &AupresetMigrationPolicy,
    chunk_policy: &CustomChunkPolicy,
) -> Result<MigrationReport, AupresetError> {
    let plist = decode_plist_xml(xml)?;
    let doc = plist_to_document(plist)?;
    let report = migrate_aupreset(doc, migration_policy)?;
    validate_aupreset_document(&report.document, chunk_policy)?;
    Ok(report)
}

#[cfg(test)]
mod tests;
