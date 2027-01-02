use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[cfg(test)]
mod tests;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const BINARY_CHUNK_MAGIC: [u8; 4] = [b'U', b'D', b'C', b'H'];
const BINARY_ENVELOPE_FORMAT_V1: u16 = 1;
const MAX_XML_DEPTH: usize = 64;
const MAX_XML_NODES: usize = 4096;
const MAX_BINARY_FIELDS: usize = 2048;
const MAX_BINARY_PAYLOAD_BYTES: usize = 4 * 1024 * 1024;
const MAX_MIGRATION_HOPS: usize = 32;
const MANIFEST_HEADER_V1: &str = "PRESET_MIGRATION_MANIFEST_V1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaMigratorError {
    InvalidIdentifier {
        field: String,
        reason: String,
    },
    InvalidVersion {
        raw: String,
    },
    XmlSyntaxError {
        offset: usize,
        detail: String,
    },
    XmlLimitExceeded {
        limit_name: String,
        limit: usize,
    },
    BinaryFormatError {
        detail: String,
    },
    ChecksumMismatch {
        actual: u64,
        recorded: u64,
    },
    Base64DecodeError {
        detail: String,
    },
    DuplicateSchema {
        plugin: String,
        version: String,
    },
    DuplicateMigrationStep {
        step_id: String,
    },
    SchemaNotFound {
        plugin: String,
        version: String,
    },
    MigrationPathNotFound {
        plugin: String,
        from: String,
        to: String,
    },
    MigrationCycleOrDepthLimit {
        plugin: String,
        max_hops: usize,
    },
    ForwardCompatRejected {
        plugin: String,
        preset_version: String,
        host_version: String,
        reason: String,
    },
    FieldValidationFailed {
        field: String,
        reason: String,
    },
    TypeConversionFailed {
        field: String,
        target_type: String,
        raw_value: String,
    },
    RollbackVerificationFailed {
        reason: String,
    },
    ManifestCodecError {
        detail: String,
    },
}

impl fmt::Display for SchemaMigratorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { field, reason } => {
                write!(f, "标识符校验失败（字段 {}）：{}", field, reason)
            }
            Self::InvalidVersion { raw } => {
                write!(f, "版本号格式无效：{}", raw)
            }
            Self::XmlSyntaxError { offset, detail } => {
                write!(f, "XML 解析语法错误（偏移 {}）：{}", offset, detail)
            }
            Self::XmlLimitExceeded { limit_name, limit } => {
                write!(f, "XML 超过安全上限（{} 最多允许 {}）", limit_name, limit)
            }
            Self::BinaryFormatError { detail } => {
                write!(f, "二进制状态块格式错误：{}", detail)
            }
            Self::ChecksumMismatch { actual, recorded } => {
                write!(
                    f,
                    "完整性校验和不匹配：计算值 {:016x}，记录值 {:016x}",
                    actual, recorded
                )
            }
            Self::Base64DecodeError { detail } => {
                write!(f, "Base64 解码失败：{}", detail)
            }
            Self::DuplicateSchema { plugin, version } => {
                write!(f, "插件 {} 已注册相同 Schema 版本 {}", plugin, version)
            }
            Self::DuplicateMigrationStep { step_id } => {
                write!(f, "迁移步骤标识重复：{}", step_id)
            }
            Self::SchemaNotFound { plugin, version } => {
                write!(f, "未找到插件 {} 对应的 Schema 版本 {}", plugin, version)
            }
            Self::MigrationPathNotFound { plugin, from, to } => {
                write!(
                    f,
                    "插件 {} 缺少从版本 {} 到 {} 的迁移路径",
                    plugin, from, to
                )
            }
            Self::MigrationCycleOrDepthLimit { plugin, max_hops } => {
                write!(
                    f,
                    "插件 {} 的迁移图搜索超过最大跳数上限 {} 或存在环路",
                    plugin, max_hops
                )
            }
            Self::ForwardCompatRejected {
                plugin,
                preset_version,
                host_version,
                reason,
            } => {
                write!(
                    f,
                    "插件 {} 的前向兼容策略拒绝加载预设（预设版本 {}，宿主版本 {}）：{}",
                    plugin, preset_version, host_version, reason
                )
            }
            Self::FieldValidationFailed { field, reason } => {
                write!(f, "字段 {} 校验失败：{}", field, reason)
            }
            Self::TypeConversionFailed {
                field,
                target_type,
                raw_value,
            } => {
                write!(
                    f,
                    "字段 {} 无法将值「{}」转换为目标类型 {}",
                    field, raw_value, target_type
                )
            }
            Self::RollbackVerificationFailed { reason } => {
                write!(f, "回滚快照校验失败：{}", reason)
            }
            Self::ManifestCodecError { detail } => {
                write!(f, "迁移清单编解码失败：{}", detail)
            }
        }
    }
}

impl std::error::Error for SchemaMigratorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SchemaVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl SchemaVersion {
    pub fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, SchemaMigratorError> {
        let trimmed = raw.trim();
        let parts: Vec<&str> = trimmed.split('.').collect();
        if parts.len() != 3 {
            return Err(SchemaMigratorError::InvalidVersion {
                raw: raw.to_string(),
            });
        }
        let major = parts[0]
            .parse::<u16>()
            .map_err(|_| SchemaMigratorError::InvalidVersion {
                raw: raw.to_string(),
            })?;
        let minor = parts[1]
            .parse::<u16>()
            .map_err(|_| SchemaMigratorError::InvalidVersion {
                raw: raw.to_string(),
            })?;
        let patch = parts[2]
            .parse::<u16>()
            .map_err(|_| SchemaMigratorError::InvalidVersion {
                raw: raw.to_string(),
            })?;
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    pub fn is_same_major(&self, other: &Self) -> bool {
        self.major == other.major
    }
}

impl fmt::Display for SchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginFormatKind {
    Vst3,
    AudioUnit,
    Clap,
    Lv2,
    NativeDsp,
}

impl PluginFormatKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Vst3 => "vst3",
            Self::AudioUnit => "au",
            Self::Clap => "clap",
            Self::Lv2 => "lv2",
            Self::NativeDsp => "native",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, SchemaMigratorError> {
        match code.trim() {
            "vst3" => Ok(Self::Vst3),
            "au" => Ok(Self::AudioUnit),
            "clap" => Ok(Self::Clap),
            "lv2" => Ok(Self::Lv2),
            "native" => Ok(Self::NativeDsp),
            other => Err(SchemaMigratorError::InvalidIdentifier {
                field: "plugin_format".to_string(),
                reason: format!("不支持的插件格式标识：{}", other),
            }),
        }
    }

    pub fn to_wire_u8(self) -> u8 {
        match self {
            Self::Vst3 => 1,
            Self::AudioUnit => 2,
            Self::Clap => 3,
            Self::Lv2 => 4,
            Self::NativeDsp => 5,
        }
    }

    pub fn from_wire_u8(v: u8) -> Result<Self, SchemaMigratorError> {
        match v {
            1 => Ok(Self::Vst3),
            2 => Ok(Self::AudioUnit),
            3 => Ok(Self::Clap),
            4 => Ok(Self::Lv2),
            5 => Ok(Self::NativeDsp),
            _ => Err(SchemaMigratorError::BinaryFormatError {
                detail: format!("未知的插件格式编码值：{}", v),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PayloadEncoding {
    XmlDocument,
    BinaryChunk,
    HybridXmlWithBinaryBlob,
}

impl PayloadEncoding {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::XmlDocument => "xml",
            Self::BinaryChunk => "binary",
            Self::HybridXmlWithBinaryBlob => "hybrid",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, SchemaMigratorError> {
        match code.trim() {
            "xml" => Ok(Self::XmlDocument),
            "binary" => Ok(Self::BinaryChunk),
            "hybrid" => Ok(Self::HybridXmlWithBinaryBlob),
            other => Err(SchemaMigratorError::InvalidIdentifier {
                field: "payload_encoding".to_string(),
                reason: format!("不支持的载荷编码类型：{}", other),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Endianness {
    LittleEndian,
    BigEndian,
}

impl Endianness {
    pub fn to_wire_u8(self) -> u8 {
        match self {
            Self::LittleEndian => 0,
            Self::BigEndian => 1,
        }
    }

    pub fn from_wire_u8(v: u8) -> Result<Self, SchemaMigratorError> {
        match v {
            0 => Ok(Self::LittleEndian),
            1 => Ok(Self::BigEndian),
            _ => Err(SchemaMigratorError::BinaryFormatError {
                detail: format!("无效的字节序标志：{}", v),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginSchemaId {
    pub vendor: String,
    pub plugin_id: String,
    pub format: PluginFormatKind,
}

impl PluginSchemaId {
    pub fn new(
        vendor: &str,
        plugin_id: &str,
        format: PluginFormatKind,
    ) -> Result<Self, SchemaMigratorError> {
        validate_ascii_identifier("vendor", vendor)?;
        validate_ascii_identifier("plugin_id", plugin_id)?;
        Ok(Self {
            vendor: vendor.to_string(),
            plugin_id: plugin_id.to_string(),
            format,
        })
    }

    pub fn canonical_key(&self) -> String {
        format!(
            "{}:{}:{}",
            self.format.as_code(),
            self.vendor,
            self.plugin_id
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FieldType {
    Bool,
    Int64,
    Float64,
    Text,
    Bytes,
}

impl FieldType {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bool => "布尔值",
            Self::Int64 => "64位整数",
            Self::Float64 => "双精度浮点",
            Self::Text => "文本",
            Self::Bytes => "二进制字节",
        }
    }

    pub fn to_wire_u8(self) -> u8 {
        match self {
            Self::Bool => 1,
            Self::Int64 => 2,
            Self::Float64 => 3,
            Self::Text => 4,
            Self::Bytes => 5,
        }
    }

    pub fn from_wire_u8(v: u8) -> Result<Self, SchemaMigratorError> {
        match v {
            1 => Ok(Self::Bool),
            2 => Ok(Self::Int64),
            3 => Ok(Self::Float64),
            4 => Ok(Self::Text),
            5 => Ok(Self::Bytes),
            _ => Err(SchemaMigratorError::BinaryFormatError {
                detail: format!("未知的字段类型编码：{}", v),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    Bool(bool),
    Int64(i64),
    Float64(f64),
    Text(String),
    Bytes(Vec<u8>),
}

impl FieldValue {
    pub fn field_type(&self) -> FieldType {
        match self {
            Self::Bool(_) => FieldType::Bool,
            Self::Int64(_) => FieldType::Int64,
            Self::Float64(_) => FieldType::Float64,
            Self::Text(_) => FieldType::Text,
            Self::Bytes(_) => FieldType::Bytes,
        }
    }

    pub fn as_canonical_string(&self) -> String {
        match self {
            Self::Bool(v) => {
                if *v {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            }
            Self::Int64(v) => v.to_string(),
            Self::Float64(v) => format_canonical_f64(*v),
            Self::Text(s) => s.clone(),
            Self::Bytes(b) => encode_base64(b),
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Float64(v) => Some(*v),
            Self::Int64(v) => Some(*v as f64),
            Self::Text(s) => s.trim().parse::<f64>().ok(),
            Self::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            Self::Bytes(_) => None,
        }
    }

    pub fn cast_to(
        &self,
        field_name: &str,
        target: FieldType,
    ) -> Result<Self, SchemaMigratorError> {
        if self.field_type() == target {
            return Ok(self.clone());
        }
        let raw = self.as_canonical_string();
        match target {
            FieldType::Bool => match self {
                Self::Int64(v) => Ok(Self::Bool(*v != 0)),
                Self::Float64(v) => Ok(Self::Bool(*v != 0.0)),
                Self::Text(s) => match s.trim() {
                    "true" | "1" | "yes" | "on" => Ok(Self::Bool(true)),
                    "false" | "0" | "no" | "off" => Ok(Self::Bool(false)),
                    _ => Err(SchemaMigratorError::TypeConversionFailed {
                        field: field_name.to_string(),
                        target_type: target.label_zh().to_string(),
                        raw_value: raw,
                    }),
                },
                Self::Bool(b) => Ok(Self::Bool(*b)),
                Self::Bytes(_) => Err(SchemaMigratorError::TypeConversionFailed {
                    field: field_name.to_string(),
                    target_type: target.label_zh().to_string(),
                    raw_value: raw,
                }),
            },
            FieldType::Int64 => match self {
                Self::Bool(b) => Ok(Self::Int64(if *b { 1 } else { 0 })),
                Self::Float64(v) => {
                    if !v.is_finite() {
                        return Err(SchemaMigratorError::TypeConversionFailed {
                            field: field_name.to_string(),
                            target_type: target.label_zh().to_string(),
                            raw_value: raw,
                        });
                    }
                    Ok(Self::Int64(v.round() as i64))
                }
                Self::Text(s) => s.trim().parse::<i64>().map(Self::Int64).map_err(|_| {
                    SchemaMigratorError::TypeConversionFailed {
                        field: field_name.to_string(),
                        target_type: target.label_zh().to_string(),
                        raw_value: raw,
                    }
                }),
                Self::Int64(v) => Ok(Self::Int64(*v)),
                Self::Bytes(_) => Err(SchemaMigratorError::TypeConversionFailed {
                    field: field_name.to_string(),
                    target_type: target.label_zh().to_string(),
                    raw_value: raw,
                }),
            },
            FieldType::Float64 => match self {
                Self::Bool(b) => Ok(Self::Float64(if *b { 1.0 } else { 0.0 })),
                Self::Int64(v) => Ok(Self::Float64(*v as f64)),
                Self::Text(s) => {
                    let parsed = s.trim().parse::<f64>().map_err(|_| {
                        SchemaMigratorError::TypeConversionFailed {
                            field: field_name.to_string(),
                            target_type: target.label_zh().to_string(),
                            raw_value: raw.clone(),
                        }
                    })?;
                    if !parsed.is_finite() {
                        return Err(SchemaMigratorError::TypeConversionFailed {
                            field: field_name.to_string(),
                            target_type: target.label_zh().to_string(),
                            raw_value: raw,
                        });
                    }
                    Ok(Self::Float64(parsed))
                }
                Self::Float64(v) => Ok(Self::Float64(*v)),
                Self::Bytes(_) => Err(SchemaMigratorError::TypeConversionFailed {
                    field: field_name.to_string(),
                    target_type: target.label_zh().to_string(),
                    raw_value: raw,
                }),
            },
            FieldType::Text => Ok(Self::Text(raw)),
            FieldType::Bytes => match self {
                Self::Text(s) => decode_base64(s).map(Self::Bytes),
                Self::Bytes(b) => Ok(Self::Bytes(b.clone())),
                _ => Err(SchemaMigratorError::TypeConversionFailed {
                    field: field_name.to_string(),
                    target_type: target.label_zh().to_string(),
                    raw_value: raw,
                }),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldSpec {
    pub field_type: FieldType,
    pub default_value: FieldValue,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
    pub allowed_enum_values: BTreeSet<String>,
    pub binary_tag_id: Option<u32>,
}

impl FieldSpec {
    pub fn validate_spec(&self, field_name: &str) -> Result<(), SchemaMigratorError> {
        validate_ascii_identifier("field_name", field_name)?;
        if self.default_value.field_type() != self.field_type {
            return Err(SchemaMigratorError::FieldValidationFailed {
                field: field_name.to_string(),
                reason: "默认值类型与字段声明类型不一致".to_string(),
            });
        }
        if let (Some(lo), Some(hi)) = (self.min_value, self.max_value) {
            if !lo.is_finite() || !hi.is_finite() || lo > hi {
                return Err(SchemaMigratorError::FieldValidationFailed {
                    field: field_name.to_string(),
                    reason: "字段数值上下界无效".to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn validate_value(
        &self,
        field_name: &str,
        value: &FieldValue,
    ) -> Result<(), SchemaMigratorError> {
        if value.field_type() != self.field_type {
            return Err(SchemaMigratorError::FieldValidationFailed {
                field: field_name.to_string(),
                reason: format!(
                    "字段类型不匹配：需要 {}，实际为 {}",
                    self.field_type.label_zh(),
                    value.field_type().label_zh()
                ),
            });
        }
        if let FieldValue::Float64(v) = value {
            if !v.is_finite() {
                return Err(SchemaMigratorError::FieldValidationFailed {
                    field: field_name.to_string(),
                    reason: "浮点数值必须为有限数".to_string(),
                });
            }
        }
        if let Some(num) = value.as_f64() {
            if let Some(lo) = self.min_value {
                if num < lo {
                    return Err(SchemaMigratorError::FieldValidationFailed {
                        field: field_name.to_string(),
                        reason: format!("数值 {} 小于下界 {}", num, lo),
                    });
                }
            }
            if let Some(hi) = self.max_value {
                if num > hi {
                    return Err(SchemaMigratorError::FieldValidationFailed {
                        field: field_name.to_string(),
                        reason: format!("数值 {} 大于上界 {}", num, hi),
                    });
                }
            }
        }
        if !self.allowed_enum_values.is_empty() {
            let text = value.as_canonical_string();
            if !self.allowed_enum_values.contains(&text) {
                return Err(SchemaMigratorError::FieldValidationFailed {
                    field: field_name.to_string(),
                    reason: format!("枚举取值「{}」不在允许集合中", text),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SchemaDefinition {
    pub plugin: PluginSchemaId,
    pub version: SchemaVersion,
    pub min_readable_version: SchemaVersion,
    pub required_fields: BTreeMap<String, FieldSpec>,
    pub optional_fields: BTreeMap<String, FieldSpec>,
    pub deprecated_fields: BTreeSet<String>,
}

impl SchemaDefinition {
    pub fn validate(&self) -> Result<(), SchemaMigratorError> {
        if self.min_readable_version > self.version {
            return Err(SchemaMigratorError::InvalidVersion {
                raw: format!(
                    "最低可读版本 {} 大于当前版本 {}",
                    self.min_readable_version, self.version
                ),
            });
        }
        for (name, spec) in &self.required_fields {
            spec.validate_spec(name)?;
            if self.optional_fields.contains_key(name) {
                return Err(SchemaMigratorError::FieldValidationFailed {
                    field: name.clone(),
                    reason: "同一字段不能同时声明为必填和可选".to_string(),
                });
            }
        }
        for (name, spec) in &self.optional_fields {
            spec.validate_spec(name)?;
        }
        Ok(())
    }

    pub fn field_spec(&self, key: &str) -> Option<&FieldSpec> {
        self.required_fields
            .get(key)
            .or_else(|| self.optional_fields.get(key))
    }

    pub fn all_known_keys(&self) -> BTreeSet<String> {
        let mut keys = BTreeSet::new();
        for k in self.required_fields.keys() {
            keys.insert(k.clone());
        }
        for k in self.optional_fields.keys() {
            keys.insert(k.clone());
        }
        keys
    }

    pub fn binary_tag_to_key(&self) -> BTreeMap<u32, String> {
        let mut map = BTreeMap::new();
        for (k, spec) in &self.required_fields {
            if let Some(tag) = spec.binary_tag_id {
                map.insert(tag, k.clone());
            }
        }
        for (k, spec) in &self.optional_fields {
            if let Some(tag) = spec.binary_tag_id {
                map.insert(tag, k.clone());
            }
        }
        map
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlNode {
    pub tag: String,
    pub attributes: BTreeMap<String, String>,
    pub children: Vec<XmlNode>,
    pub text: String,
}

impl XmlNode {
    pub fn new(tag: &str) -> Result<Self, SchemaMigratorError> {
        validate_xml_name(tag, 0)?;
        Ok(Self {
            tag: tag.to_string(),
            attributes: BTreeMap::new(),
            children: Vec::new(),
            text: String::new(),
        })
    }

    pub fn with_attribute(mut self, key: &str, value: &str) -> Self {
        self.attributes.insert(key.to_string(), value.to_string());
        self
    }

    pub fn with_text(mut self, text: &str) -> Self {
        self.text = text.to_string();
        self
    }

    pub fn with_child(mut self, child: XmlNode) -> Self {
        self.children.push(child);
        self
    }
}

pub fn parse_xml_document(input: &str) -> Result<XmlNode, SchemaMigratorError> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let mut node_count = 0usize;
    skip_xml_ws(bytes, &mut pos);
    if bytes.get(pos..pos + 5) == Some(b"<?xml") {
        let mut closed = false;
        while pos + 1 < bytes.len() {
            if bytes[pos] == b'?' && bytes[pos + 1] == b'>' {
                pos += 2;
                closed = true;
                break;
            }
            pos += 1;
        }
        if !closed {
            return Err(SchemaMigratorError::XmlSyntaxError {
                offset: pos,
                detail: "XML 声明未正确闭合".to_string(),
            });
        }
        skip_xml_ws(bytes, &mut pos);
    }
    let root = parse_xml_element(input, &mut pos, 1, &mut node_count)?;
    skip_xml_ws(bytes, &mut pos);
    if pos < bytes.len() {
        return Err(SchemaMigratorError::XmlSyntaxError {
            offset: pos,
            detail: "根元素之后存在多余的非空白字符".to_string(),
        });
    }
    Ok(root)
}

fn parse_xml_element(
    input: &str,
    pos: &mut usize,
    depth: usize,
    node_count: &mut usize,
) -> Result<XmlNode, SchemaMigratorError> {
    if depth > MAX_XML_DEPTH {
        return Err(SchemaMigratorError::XmlLimitExceeded {
            limit_name: "XML嵌套深度".to_string(),
            limit: MAX_XML_DEPTH,
        });
    }
    *node_count += 1;
    if *node_count > MAX_XML_NODES {
        return Err(SchemaMigratorError::XmlLimitExceeded {
            limit_name: "XML节点总数".to_string(),
            limit: MAX_XML_NODES,
        });
    }
    let bytes = input.as_bytes();
    if bytes.get(*pos) != Some(&b'<') {
        return Err(SchemaMigratorError::XmlSyntaxError {
            offset: *pos,
            detail: "元素起始处缺少左尖括号".to_string(),
        });
    }
    *pos += 1;
    let tag_start = *pos;
    let tag = read_xml_name(input, pos)?;
    validate_xml_name(&tag, tag_start)?;

    let mut attributes = BTreeMap::new();
    let mut self_closing = false;

    loop {
        skip_xml_ws(bytes, pos);
        if *pos >= bytes.len() {
            return Err(SchemaMigratorError::XmlSyntaxError {
                offset: *pos,
                detail: format!("元素 <{}> 起始标签意外结束", tag),
            });
        }
        if bytes[*pos] == b'>' {
            *pos += 1;
            break;
        }
        if bytes[*pos] == b'/' {
            if bytes.get(*pos + 1) == Some(&b'>') {
                *pos += 2;
                self_closing = true;
                break;
            }
            return Err(SchemaMigratorError::XmlSyntaxError {
                offset: *pos,
                detail: "自闭合标签缺少右尖括号".to_string(),
            });
        }
        let attr_offset = *pos;
        let attr_name = read_xml_name(input, pos)?;
        validate_xml_name(&attr_name, attr_offset)?;
        skip_xml_ws(bytes, pos);
        if bytes.get(*pos) != Some(&b'=') {
            return Err(SchemaMigratorError::XmlSyntaxError {
                offset: *pos,
                detail: format!("属性 {} 后缺少等号", attr_name),
            });
        }
        *pos += 1;
        skip_xml_ws(bytes, pos);
        let quote = match bytes.get(*pos) {
            Some(&b'"') => b'"',
            Some(&b'\'') => b'\'',
            _ => {
                return Err(SchemaMigratorError::XmlSyntaxError {
                    offset: *pos,
                    detail: format!("属性 {} 缺少引号包裹的值", attr_name),
                });
            }
        };
        *pos += 1;
        let val_start = *pos;
        while *pos < bytes.len() && bytes[*pos] != quote {
            *pos += 1;
        }
        if *pos >= bytes.len() {
            return Err(SchemaMigratorError::XmlSyntaxError {
                offset: val_start,
                detail: format!("属性 {} 的引号未闭合", attr_name),
            });
        }
        let raw_val = &input[val_start..*pos];
        *pos += 1;
        let decoded_val = unescape_xml_text(raw_val, val_start)?;
        if attributes.insert(attr_name.clone(), decoded_val).is_some() {
            return Err(SchemaMigratorError::XmlSyntaxError {
                offset: attr_offset,
                detail: format!("元素 <{}> 中存在重复属性 {}", tag, attr_name),
            });
        }
    }

    if self_closing {
        return Ok(XmlNode {
            tag,
            attributes,
            children: Vec::new(),
            text: String::new(),
        });
    }

    let mut children = Vec::new();
    let mut text_buf = String::new();

    loop {
        if *pos >= bytes.len() {
            return Err(SchemaMigratorError::XmlSyntaxError {
                offset: *pos,
                detail: format!("元素 <{}> 未找到对应的结束标签", tag),
            });
        }
        if bytes[*pos] == b'<' {
            if bytes.get(*pos + 1) == Some(&b'/') {
                *pos += 2;
                let close_offset = *pos;
                let close_tag = read_xml_name(input, pos)?;
                skip_xml_ws(bytes, pos);
                if bytes.get(*pos) != Some(&b'>') {
                    return Err(SchemaMigratorError::XmlSyntaxError {
                        offset: *pos,
                        detail: format!("结束标签 </{}> 缺少右尖括号", close_tag),
                    });
                }
                *pos += 1;
                if close_tag != tag {
                    return Err(SchemaMigratorError::XmlSyntaxError {
                        offset: close_offset,
                        detail: format!("标签不匹配：起始为 <{}>，结束为 </{}>", tag, close_tag),
                    });
                }
                break;
            }
            let child = parse_xml_element(input, pos, depth + 1, node_count)?;
            children.push(child);
        } else {
            let text_start = *pos;
            while *pos < bytes.len() && bytes[*pos] != b'<' {
                *pos += 1;
            }
            let chunk = &input[text_start..*pos];
            let decoded = unescape_xml_text(chunk, text_start)?;
            text_buf.push_str(&decoded);
        }
    }

    let normalized_text = if children.is_empty() {
        text_buf
    } else {
        text_buf.trim().to_string()
    };

    Ok(XmlNode {
        tag,
        attributes,
        children,
        text: normalized_text,
    })
}

pub fn serialize_xml_document(root: &XmlNode) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    write_xml_node(root, 0, &mut out);
    out
}

fn write_xml_node(node: &XmlNode, indent: usize, out: &mut String) {
    for _ in 0..indent {
        out.push_str("  ");
    }
    out.push('<');
    out.push_str(&node.tag);
    for (k, v) in &node.attributes {
        out.push(' ');
        out.push_str(k);
        out.push_str("=\"");
        escape_xml_into(v, out);
        out.push('"');
    }
    if node.children.is_empty() && node.text.is_empty() {
        out.push_str("/>\n");
        return;
    }
    out.push('>');
    if node.children.is_empty() {
        escape_xml_into(&node.text, out);
        out.push_str("</");
        out.push_str(&node.tag);
        out.push_str(">\n");
        return;
    }
    out.push('\n');
    if !node.text.is_empty() {
        for _ in 0..(indent + 1) {
            out.push_str("  ");
        }
        escape_xml_into(&node.text, out);
        out.push('\n');
    }
    for child in &node.children {
        write_xml_node(child, indent + 1, out);
    }
    for _ in 0..indent {
        out.push_str("  ");
    }
    out.push_str("</");
    out.push_str(&node.tag);
    out.push_str(">\n");
}

fn skip_xml_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && matches!(bytes[*pos], b' ' | b'\t' | b'\r' | b'\n') {
        *pos += 1;
    }
}

fn read_xml_name(input: &str, pos: &mut usize) -> Result<String, SchemaMigratorError> {
    let bytes = input.as_bytes();
    let start = *pos;
    while *pos < bytes.len() {
        let b = bytes[*pos];
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':' | b'.') {
            *pos += 1;
        } else {
            break;
        }
    }
    if *pos == start {
        return Err(SchemaMigratorError::XmlSyntaxError {
            offset: start,
            detail: "缺少合法的 XML 名称".to_string(),
        });
    }
    Ok(input[start..*pos].to_string())
}

fn validate_xml_name(name: &str, offset: usize) -> Result<(), SchemaMigratorError> {
    let bytes = name.as_bytes();
    let first = match bytes.first() {
        Some(&b) => b,
        None => {
            return Err(SchemaMigratorError::XmlSyntaxError {
                offset,
                detail: "XML 名称不能为空".to_string(),
            });
        }
    };
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return Err(SchemaMigratorError::XmlSyntaxError {
            offset,
            detail: format!("XML 名称「{}」必须以字母或下划线开头", name),
        });
    }
    for &b in bytes {
        if !(b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':' | b'.')) {
            return Err(SchemaMigratorError::XmlSyntaxError {
                offset,
                detail: format!("XML 名称「{}」包含非法字符", name),
            });
        }
    }
    Ok(())
}

fn escape_xml_into(raw: &str, out: &mut String) {
    for ch in raw.chars() {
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

fn unescape_xml_text(raw: &str, offset: usize) -> Result<String, SchemaMigratorError> {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut idx = 0usize;
    while idx < bytes.len() {
        if bytes[idx] == b'&' {
            let semi_rel = raw[idx..].find(';');
            let semi = match semi_rel {
                Some(rel) => idx + rel,
                None => {
                    return Err(SchemaMigratorError::XmlSyntaxError {
                        offset: offset + idx,
                        detail: "XML 实体引用缺少分号".to_string(),
                    });
                }
            };
            let entity = &raw[idx + 1..semi];
            match entity {
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                _ => {
                    return Err(SchemaMigratorError::XmlSyntaxError {
                        offset: offset + idx,
                        detail: format!("不支持的 XML 实体引用：&{};", entity),
                    });
                }
            }
            idx = semi + 1;
        } else {
            let ch = match raw[idx..].chars().next() {
                Some(c) => c,
                None => break,
            };
            out.push(ch);
            idx += ch.len_utf8();
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinaryFieldRecord {
    pub tag_id: u32,
    pub value: FieldValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownBinarySegment {
    pub tag_id: u32,
    pub field_type_wire: u8,
    pub raw_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinaryChunkEnvelope {
    pub schema_version: SchemaVersion,
    pub plugin_format: PluginFormatKind,
    pub endianness: Endianness,
    pub flags: u16,
    pub fields: Vec<BinaryFieldRecord>,
    pub unknown_segments: Vec<UnknownBinarySegment>,
}

pub fn encode_binary_chunk(envelope: &BinaryChunkEnvelope) -> Result<Vec<u8>, SchemaMigratorError> {
    let total_entries = envelope.fields.len() + envelope.unknown_segments.len();
    if total_entries > MAX_BINARY_FIELDS {
        return Err(SchemaMigratorError::BinaryFormatError {
            detail: format!(
                "二进制状态块字段数量 {} 超出上限 {}",
                total_entries, MAX_BINARY_FIELDS
            ),
        });
    }
    let mut body = Vec::new();
    body.extend_from_slice(&BINARY_CHUNK_MAGIC);
    write_u16(
        &mut body,
        BINARY_ENVELOPE_FORMAT_V1,
        Endianness::LittleEndian,
    );
    body.push(envelope.plugin_format.to_wire_u8());
    body.push(envelope.endianness.to_wire_u8());
    write_u16(
        &mut body,
        envelope.schema_version.major,
        envelope.endianness,
    );
    write_u16(
        &mut body,
        envelope.schema_version.minor,
        envelope.endianness,
    );
    write_u16(
        &mut body,
        envelope.schema_version.patch,
        envelope.endianness,
    );
    write_u16(&mut body, envelope.flags, envelope.endianness);
    write_u32(&mut body, total_entries as u32, envelope.endianness);

    for rec in &envelope.fields {
        write_u32(&mut body, rec.tag_id, envelope.endianness);
        body.push(rec.value.field_type().to_wire_u8());
        let mut payload = Vec::new();
        match &rec.value {
            FieldValue::Bool(b) => payload.push(if *b { 1 } else { 0 }),
            FieldValue::Int64(v) => write_i64(&mut payload, *v, envelope.endianness),
            FieldValue::Float64(v) => {
                if !v.is_finite() {
                    return Err(SchemaMigratorError::BinaryFormatError {
                        detail: format!("标签 {} 的浮点字段非有限数", rec.tag_id),
                    });
                }
                write_u64(&mut payload, v.to_bits(), envelope.endianness);
            }
            FieldValue::Text(s) => payload.extend_from_slice(s.as_bytes()),
            FieldValue::Bytes(b) => payload.extend_from_slice(b),
        }
        write_u32(&mut body, payload.len() as u32, envelope.endianness);
        body.extend_from_slice(&payload);
    }

    for seg in &envelope.unknown_segments {
        write_u32(&mut body, seg.tag_id, envelope.endianness);
        body.push(seg.field_type_wire);
        write_u32(&mut body, seg.raw_bytes.len() as u32, envelope.endianness);
        body.extend_from_slice(&seg.raw_bytes);
    }

    if body.len() + 8 > MAX_BINARY_PAYLOAD_BYTES {
        return Err(SchemaMigratorError::BinaryFormatError {
            detail: format!("二进制状态块长度超出上限 {}", MAX_BINARY_PAYLOAD_BYTES),
        });
    }

    let checksum = fnv1a_64(&body);
    write_u64(&mut body, checksum, Endianness::LittleEndian);
    Ok(body)
}

pub fn decode_binary_chunk(
    raw: &[u8],
    known_tags: &BTreeSet<u32>,
) -> Result<BinaryChunkEnvelope, SchemaMigratorError> {
    if raw.len() < 28 {
        return Err(SchemaMigratorError::BinaryFormatError {
            detail: "二进制状态块长度不足，无法解析头部与校验和".to_string(),
        });
    }
    if raw.len() > MAX_BINARY_PAYLOAD_BYTES {
        return Err(SchemaMigratorError::BinaryFormatError {
            detail: format!("二进制状态块体积超过上限 {}", MAX_BINARY_PAYLOAD_BYTES),
        });
    }
    let body_len = raw.len() - 8;
    let body = &raw[..body_len];
    let recorded = read_u64(&raw[body_len..], Endianness::LittleEndian)?;
    let actual = fnv1a_64(body);
    if actual != recorded {
        return Err(SchemaMigratorError::ChecksumMismatch { actual, recorded });
    }
    if &body[0..4] != BINARY_CHUNK_MAGIC.as_slice() {
        return Err(SchemaMigratorError::BinaryFormatError {
            detail: "二进制状态块魔数头不匹配（期望 UDCH）".to_string(),
        });
    }
    let fmt_ver = read_u16(&body[4..6], Endianness::LittleEndian)?;
    if fmt_ver != BINARY_ENVELOPE_FORMAT_V1 {
        return Err(SchemaMigratorError::BinaryFormatError {
            detail: format!("不支持的二进制封装格式版本：{}", fmt_ver),
        });
    }
    let plugin_format = PluginFormatKind::from_wire_u8(body[6])?;
    let endianness = Endianness::from_wire_u8(body[7])?;
    let major = read_u16(&body[8..10], endianness)?;
    let minor = read_u16(&body[10..12], endianness)?;
    let patch = read_u16(&body[12..14], endianness)?;
    let flags = read_u16(&body[14..16], endianness)?;
    let entry_count = read_u32(&body[16..20], endianness)? as usize;
    if entry_count > MAX_BINARY_FIELDS {
        return Err(SchemaMigratorError::BinaryFormatError {
            detail: format!(
                "字段计数 {} 超出安全上限 {}",
                entry_count, MAX_BINARY_FIELDS
            ),
        });
    }

    let mut pos = 20usize;
    let mut fields = Vec::new();
    let mut unknown_segments = Vec::new();

    for _ in 0..entry_count {
        if pos + 9 > body.len() {
            return Err(SchemaMigratorError::BinaryFormatError {
                detail: "二进制 TLV 字段头截断".to_string(),
            });
        }
        let tag_id = read_u32(&body[pos..pos + 4], endianness)?;
        let type_wire = body[pos + 4];
        let payload_len = read_u32(&body[pos + 5..pos + 9], endianness)? as usize;
        pos += 9;
        if pos + payload_len > body.len() {
            return Err(SchemaMigratorError::BinaryFormatError {
                detail: format!("标签 {} 的载荷长度 {} 越界", tag_id, payload_len),
            });
        }
        let payload = &body[pos..pos + payload_len];
        pos += payload_len;

        if !known_tags.is_empty() && !known_tags.contains(&tag_id) {
            unknown_segments.push(UnknownBinarySegment {
                tag_id,
                field_type_wire: type_wire,
                raw_bytes: payload.to_vec(),
            });
            continue;
        }

        let field_type = match FieldType::from_wire_u8(type_wire) {
            Ok(ft) => ft,
            Err(_) => {
                unknown_segments.push(UnknownBinarySegment {
                    tag_id,
                    field_type_wire: type_wire,
                    raw_bytes: payload.to_vec(),
                });
                continue;
            }
        };

        let value = match field_type {
            FieldType::Bool => {
                if payload.len() != 1 {
                    return Err(SchemaMigratorError::BinaryFormatError {
                        detail: format!("布尔字段标签 {} 长度必须为 1 字节", tag_id),
                    });
                }
                FieldValue::Bool(payload[0] != 0)
            }
            FieldType::Int64 => {
                if payload.len() != 8 {
                    return Err(SchemaMigratorError::BinaryFormatError {
                        detail: format!("整数字段标签 {} 长度必须为 8 字节", tag_id),
                    });
                }
                FieldValue::Int64(read_i64(payload, endianness)?)
            }
            FieldType::Float64 => {
                if payload.len() != 8 {
                    return Err(SchemaMigratorError::BinaryFormatError {
                        detail: format!("浮点字段标签 {} 长度必须为 8 字节", tag_id),
                    });
                }
                let bits = read_u64(payload, endianness)?;
                let num = f64::from_bits(bits);
                if !num.is_finite() {
                    return Err(SchemaMigratorError::BinaryFormatError {
                        detail: format!("浮点字段标签 {} 包含非有限数值", tag_id),
                    });
                }
                FieldValue::Float64(num)
            }
            FieldType::Text => {
                let text = std::str::from_utf8(payload).map_err(|_| {
                    SchemaMigratorError::BinaryFormatError {
                        detail: format!("文本字段标签 {} 不是合法 UTF-8", tag_id),
                    }
                })?;
                FieldValue::Text(text.to_string())
            }
            FieldType::Bytes => FieldValue::Bytes(payload.to_vec()),
        };

        fields.push(BinaryFieldRecord { tag_id, value });
    }

    if pos != body.len() {
        return Err(SchemaMigratorError::BinaryFormatError {
            detail: "二进制状态块尾部存在未解析的冗余字节".to_string(),
        });
    }

    Ok(BinaryChunkEnvelope {
        schema_version: SchemaVersion::new(major, minor, patch),
        plugin_format,
        endianness,
        flags,
        fields,
        unknown_segments,
    })
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut idx = 0usize;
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
        let n = ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32);
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        if idx + 1 < input.len() {
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if idx + 2 < input.len() {
            out.push(TABLE[(n & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        idx += 3;
    }
    out
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>, SchemaMigratorError> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
        .collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    if !cleaned.len().is_multiple_of(4) {
        return Err(SchemaMigratorError::Base64DecodeError {
            detail: "输入长度不是 4 的整数倍".to_string(),
        });
    }
    let mut out = Vec::with_capacity(cleaned.len() / 4 * 3);
    let mut idx = 0usize;
    while idx < cleaned.len() {
        let c0 = base64_val(cleaned[idx])?;
        let c1 = base64_val(cleaned[idx + 1])?;
        let pad2 = cleaned[idx + 2] == b'=';
        let pad3 = cleaned[idx + 3] == b'=';
        if pad2 && !pad3 {
            return Err(SchemaMigratorError::Base64DecodeError {
                detail: "Base64 填充字符位置非法".to_string(),
            });
        }
        if (pad2 || pad3) && idx + 4 != cleaned.len() {
            return Err(SchemaMigratorError::Base64DecodeError {
                detail: "Base64 填充字符只能出现在末尾".to_string(),
            });
        }
        let c2 = if pad2 {
            0
        } else {
            base64_val(cleaned[idx + 2])?
        };
        let c3 = if pad3 {
            0
        } else {
            base64_val(cleaned[idx + 3])?
        };
        let n = ((c0 as u32) << 18) | ((c1 as u32) << 12) | ((c2 as u32) << 6) | (c3 as u32);
        out.push(((n >> 16) & 0xff) as u8);
        if !pad2 {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if !pad3 {
            out.push((n & 0xff) as u8);
        }
        idx += 4;
    }
    Ok(out)
}

fn base64_val(b: u8) -> Result<u8, SchemaMigratorError> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(SchemaMigratorError::Base64DecodeError {
            detail: format!("包含非法 Base64 字节值：{}", b),
        }),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardCompatBag {
    pub origin_schema_version: SchemaVersion,
    pub preserved_xml_attributes: BTreeMap<String, String>,
    pub preserved_xml_nodes: Vec<XmlNode>,
    pub preserved_binary_segments: Vec<UnknownBinarySegment>,
    pub bag_checksum: u64,
}

impl ForwardCompatBag {
    pub fn empty(origin_schema_version: SchemaVersion) -> Self {
        let mut bag = Self {
            origin_schema_version,
            preserved_xml_attributes: BTreeMap::new(),
            preserved_xml_nodes: Vec::new(),
            preserved_binary_segments: Vec::new(),
            bag_checksum: 0,
        };
        bag.recompute_checksum();
        bag
    }

    pub fn is_empty(&self) -> bool {
        self.preserved_xml_attributes.is_empty()
            && self.preserved_xml_nodes.is_empty()
            && self.preserved_binary_segments.is_empty()
    }

    pub fn recompute_checksum(&mut self) {
        let mut data = Vec::new();
        data.extend_from_slice(self.origin_schema_version.to_string().as_bytes());
        data.push(0);
        for (k, v) in &self.preserved_xml_attributes {
            data.extend_from_slice(k.as_bytes());
            data.push(b'=');
            data.extend_from_slice(v.as_bytes());
            data.push(0);
        }
        for node in &self.preserved_xml_nodes {
            data.extend_from_slice(serialize_xml_document(node).as_bytes());
            data.push(0);
        }
        for seg in &self.preserved_binary_segments {
            write_u32(&mut data, seg.tag_id, Endianness::LittleEndian);
            data.push(seg.field_type_wire);
            data.extend_from_slice(&seg.raw_bytes);
            data.push(0);
        }
        self.bag_checksum = fnv1a_64(&data);
    }

    pub fn verify_checksum(&self) -> Result<(), SchemaMigratorError> {
        let mut clone = self.clone();
        clone.recompute_checksum();
        if clone.bag_checksum != self.bag_checksum {
            return Err(SchemaMigratorError::ChecksumMismatch {
                actual: clone.bag_checksum,
                recorded: self.bag_checksum,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForwardCompatPolicy {
    StrictMatchOnly,
    RejectNewerMajor,
    PreserveUnknownAndWarn,
    DropUnknownFields,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginPresetDocument {
    pub preset_id: String,
    pub preset_name: String,
    pub plugin: PluginSchemaId,
    pub schema_version: SchemaVersion,
    pub encoding: PayloadEncoding,
    pub parameters: BTreeMap<String, FieldValue>,
    pub xml_extra_nodes: Vec<XmlNode>,
    pub binary_opaque_blob: Option<Vec<u8>>,
    pub forward_compat_bag: Option<ForwardCompatBag>,
}

impl PluginPresetDocument {
    pub fn compute_fingerprint(&self) -> u64 {
        let mut buf = Vec::new();
        buf.extend_from_slice(self.preset_id.as_bytes());
        buf.push(0);
        buf.extend_from_slice(self.preset_name.as_bytes());
        buf.push(0);
        buf.extend_from_slice(self.plugin.canonical_key().as_bytes());
        buf.push(0);
        buf.extend_from_slice(self.schema_version.to_string().as_bytes());
        buf.push(0);
        buf.extend_from_slice(self.encoding.as_code().as_bytes());
        buf.push(0);
        for (k, v) in &self.parameters {
            buf.extend_from_slice(k.as_bytes());
            buf.push(b':');
            buf.push(v.field_type().to_wire_u8());
            buf.push(b'=');
            buf.extend_from_slice(v.as_canonical_string().as_bytes());
            buf.push(0);
        }
        for node in &self.xml_extra_nodes {
            buf.extend_from_slice(serialize_xml_document(node).as_bytes());
            buf.push(0);
        }
        if let Some(blob) = &self.binary_opaque_blob {
            buf.extend_from_slice(blob);
            buf.push(0);
        }
        if let Some(bag) = &self.forward_compat_bag {
            write_u64(&mut buf, bag.bag_checksum, Endianness::LittleEndian);
        }
        fnv1a_64(&buf)
    }

    pub fn to_xml_document(&self) -> Result<String, SchemaMigratorError> {
        let mut root = XmlNode::new("UnboundPluginPreset")?
            .with_attribute("presetId", &self.preset_id)
            .with_attribute("presetName", &self.preset_name)
            .with_attribute("vendor", &self.plugin.vendor)
            .with_attribute("pluginId", &self.plugin.plugin_id)
            .with_attribute("format", self.plugin.format.as_code())
            .with_attribute("schemaVersion", &self.schema_version.to_string())
            .with_attribute("encoding", self.encoding.as_code());

        let mut params_node = XmlNode::new("Parameters")?;
        for (key, val) in &self.parameters {
            let p = XmlNode::new("Param")?
                .with_attribute("id", key)
                .with_attribute("type", field_type_xml_code(val.field_type()))
                .with_attribute("value", &val.as_canonical_string());
            params_node.children.push(p);
        }
        root.children.push(params_node);

        if !self.xml_extra_nodes.is_empty() {
            let mut ext = XmlNode::new("ExtraXmlNodes")?;
            ext.children = self.xml_extra_nodes.clone();
            root.children.push(ext);
        }

        if let Some(blob) = &self.binary_opaque_blob {
            let bin = XmlNode::new("BinaryChunkBlob")?
                .with_attribute("encoding", "base64")
                .with_text(&encode_base64(blob));
            root.children.push(bin);
        }

        if let Some(bag) = &self.forward_compat_bag {
            if !bag.is_empty() {
                let mut bag_node = XmlNode::new("ForwardCompatBag")?
                    .with_attribute(
                        "originSchemaVersion",
                        &bag.origin_schema_version.to_string(),
                    )
                    .with_attribute("checksum", &format!("{:016x}", bag.bag_checksum));
                for (k, v) in &bag.preserved_xml_attributes {
                    let attr_node = XmlNode::new("PreservedAttr")?
                        .with_attribute("key", k)
                        .with_attribute("value", v);
                    bag_node.children.push(attr_node);
                }
                for node in &bag.preserved_xml_nodes {
                    let mut wrapper = XmlNode::new("PreservedNode")?;
                    wrapper.children.push(node.clone());
                    bag_node.children.push(wrapper);
                }
                for seg in &bag.preserved_binary_segments {
                    let seg_node = XmlNode::new("PreservedBinarySegment")?
                        .with_attribute("tagId", &seg.tag_id.to_string())
                        .with_attribute("wireType", &seg.field_type_wire.to_string())
                        .with_text(&encode_base64(&seg.raw_bytes));
                    bag_node.children.push(seg_node);
                }
                root.children.push(bag_node);
            }
        }

        Ok(serialize_xml_document(&root))
    }

    pub fn from_xml_document(xml_text: &str) -> Result<Self, SchemaMigratorError> {
        let root = parse_xml_document(xml_text)?;
        if root.tag != "UnboundPluginPreset" {
            return Err(SchemaMigratorError::XmlSyntaxError {
                offset: 0,
                detail: format!(
                    "预设 XML 根节点必须为 UnboundPluginPreset，实际为 {}",
                    root.tag
                ),
            });
        }
        let preset_id = require_xml_attr(&root, "presetId")?.to_string();
        let preset_name = require_xml_attr(&root, "presetName")?.to_string();
        let vendor = require_xml_attr(&root, "vendor")?;
        let plugin_id = require_xml_attr(&root, "pluginId")?;
        let format = PluginFormatKind::from_code(require_xml_attr(&root, "format")?)?;
        let schema_version = SchemaVersion::parse(require_xml_attr(&root, "schemaVersion")?)?;
        let encoding = PayloadEncoding::from_code(require_xml_attr(&root, "encoding")?)?;
        let plugin = PluginSchemaId::new(vendor, plugin_id, format)?;

        let mut parameters = BTreeMap::new();
        let mut xml_extra_nodes = Vec::new();
        let mut binary_opaque_blob = None;
        let mut forward_compat_bag = None;

        for child in &root.children {
            match child.tag.as_str() {
                "Parameters" => {
                    for p in &child.children {
                        if p.tag != "Param" {
                            xml_extra_nodes.push(p.clone());
                            continue;
                        }
                        let key = require_xml_attr(p, "id")?.to_string();
                        let type_code = require_xml_attr(p, "type")?;
                        let raw_val = require_xml_attr(p, "value")?;
                        let ft = field_type_from_xml_code(type_code)?;
                        let val = parse_typed_field_value(&key, ft, raw_val)?;
                        parameters.insert(key, val);
                    }
                }
                "ExtraXmlNodes" => {
                    xml_extra_nodes.extend(child.children.clone());
                }
                "BinaryChunkBlob" => {
                    let decoded = decode_base64(&child.text)?;
                    binary_opaque_blob = Some(decoded);
                }
                "ForwardCompatBag" => {
                    let origin =
                        SchemaVersion::parse(require_xml_attr(child, "originSchemaVersion")?)?;
                    let recorded_hex = require_xml_attr(child, "checksum")?;
                    let recorded = u64::from_str_radix(recorded_hex, 16).map_err(|_| {
                        SchemaMigratorError::XmlSyntaxError {
                            offset: 0,
                            detail: format!("前向兼容袋校验和格式无效：{}", recorded_hex),
                        }
                    })?;
                    let mut bag = ForwardCompatBag::empty(origin);
                    for item in &child.children {
                        match item.tag.as_str() {
                            "PreservedAttr" => {
                                let k = require_xml_attr(item, "key")?.to_string();
                                let v = require_xml_attr(item, "value")?.to_string();
                                bag.preserved_xml_attributes.insert(k, v);
                            }
                            "PreservedNode" => {
                                for inner in &item.children {
                                    bag.preserved_xml_nodes.push(inner.clone());
                                }
                            }
                            "PreservedBinarySegment" => {
                                let tag_id = require_xml_attr(item, "tagId")?
                                    .parse::<u32>()
                                    .map_err(|_| SchemaMigratorError::XmlSyntaxError {
                                        offset: 0,
                                        detail: "保留二进制段 tagId 非法".to_string(),
                                    })?;
                                let wire_type =
                                    require_xml_attr(item, "wireType")?.parse::<u8>().map_err(
                                        |_| SchemaMigratorError::XmlSyntaxError {
                                            offset: 0,
                                            detail: "保留二进制段 wireType 非法".to_string(),
                                        },
                                    )?;
                                let raw_bytes = decode_base64(&item.text)?;
                                bag.preserved_binary_segments.push(UnknownBinarySegment {
                                    tag_id,
                                    field_type_wire: wire_type,
                                    raw_bytes,
                                });
                            }
                            _ => {}
                        }
                    }
                    bag.bag_checksum = recorded;
                    bag.verify_checksum()?;
                    forward_compat_bag = Some(bag);
                }
                _ => {
                    xml_extra_nodes.push(child.clone());
                }
            }
        }

        Ok(Self {
            preset_id,
            preset_name,
            plugin,
            schema_version,
            encoding,
            parameters,
            xml_extra_nodes,
            binary_opaque_blob,
            forward_compat_bag,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationDirection {
    Upgrade,
    Downgrade,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MigrationOp {
    RenameField {
        old_key: String,
        new_key: String,
    },
    AddDefaultField {
        key: String,
        value: FieldValue,
    },
    RemoveField {
        key: String,
        archive_to_bag: bool,
    },
    RescaleNumeric {
        key: String,
        old_min: f64,
        old_max: f64,
        new_min: f64,
        new_max: f64,
        clamp: bool,
    },
    TransformValueMap {
        key: String,
        mapping: BTreeMap<String, String>,
        fallback: Option<String>,
    },
    CastFieldType {
        key: String,
        target_type: FieldType,
    },
    SplitCompositeField {
        source_key: String,
        separator: String,
        target_keys: Vec<String>,
        remove_source: bool,
    },
    MergeFields {
        source_keys: Vec<String>,
        separator: String,
        target_key: String,
        remove_sources: bool,
    },
    RelocateXmlTag {
        old_tag: String,
        new_tag: String,
    },
    RemapBinaryTagId {
        old_tag_id: u32,
        new_tag_id: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationStep {
    pub step_id: String,
    pub plugin: PluginSchemaId,
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub direction: MigrationDirection,
    pub operations: Vec<MigrationOp>,
    pub is_lossy: bool,
    pub requires_backup: bool,
    pub summary_zh: String,
}

impl MigrationStep {
    pub fn validate(&self) -> Result<(), SchemaMigratorError> {
        validate_ascii_identifier("step_id", &self.step_id)?;
        if self.from_version == self.to_version {
            return Err(SchemaMigratorError::InvalidVersion {
                raw: format!("迁移起止版本相同：{}", self.from_version),
            });
        }
        match self.direction {
            MigrationDirection::Upgrade if self.to_version < self.from_version => {
                return Err(SchemaMigratorError::InvalidVersion {
                    raw: format!(
                        "升级步骤目标版本 {} 不能低于源版本 {}",
                        self.to_version, self.from_version
                    ),
                });
            }
            MigrationDirection::Downgrade if self.to_version > self.from_version => {
                return Err(SchemaMigratorError::InvalidVersion {
                    raw: format!(
                        "降级步骤目标版本 {} 不能高于源版本 {}",
                        self.to_version, self.from_version
                    ),
                });
            }
            _ => {}
        }
        for op in &self.operations {
            if let MigrationOp::RescaleNumeric {
                key,
                old_min,
                old_max,
                new_min,
                new_max,
                ..
            } = op
            {
                if !old_min.is_finite()
                    || !old_max.is_finite()
                    || !new_min.is_finite()
                    || !new_max.is_finite()
                    || (old_max - old_min).abs() < 1e-12
                {
                    return Err(SchemaMigratorError::FieldValidationFailed {
                        field: key.clone(),
                        reason: "数值重映射区间跨度无效或非有限数".to_string(),
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationPlan {
    pub plugin: PluginSchemaId,
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub step_ids: Vec<String>,
    pub contains_lossy_step: bool,
    pub requires_backup: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SchemaMigrationRegistry {
    schemas: BTreeMap<(PluginSchemaId, SchemaVersion), SchemaDefinition>,
    steps_by_id: BTreeMap<String, MigrationStep>,
    adjacency: BTreeMap<(PluginSchemaId, SchemaVersion), Vec<String>>,
}

impl SchemaMigrationRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_schema(&mut self, schema: SchemaDefinition) -> Result<(), SchemaMigratorError> {
        schema.validate()?;
        let key = (schema.plugin.clone(), schema.version);
        if self.schemas.contains_key(&key) {
            return Err(SchemaMigratorError::DuplicateSchema {
                plugin: schema.plugin.canonical_key(),
                version: schema.version.to_string(),
            });
        }
        self.schemas.insert(key, schema);
        Ok(())
    }

    pub fn register_step(&mut self, step: MigrationStep) -> Result<(), SchemaMigratorError> {
        step.validate()?;
        if self.steps_by_id.contains_key(&step.step_id) {
            return Err(SchemaMigratorError::DuplicateMigrationStep {
                step_id: step.step_id,
            });
        }
        let from_key = (step.plugin.clone(), step.from_version);
        let step_id = step.step_id.clone();
        self.steps_by_id.insert(step_id.clone(), step);
        let list = self.adjacency.entry(from_key).or_default();
        list.push(step_id);
        list.sort();
        Ok(())
    }

    pub fn get_schema(
        &self,
        plugin: &PluginSchemaId,
        version: SchemaVersion,
    ) -> Option<&SchemaDefinition> {
        self.schemas.get(&(plugin.clone(), version))
    }

    pub fn latest_schema_version(&self, plugin: &PluginSchemaId) -> Option<SchemaVersion> {
        let mut best: Option<SchemaVersion> = None;
        for (p, v) in self.schemas.keys() {
            if p == plugin {
                match best {
                    Some(cur) if cur >= *v => {}
                    _ => best = Some(*v),
                }
            }
        }
        best
    }

    pub fn plan_migration_path(
        &self,
        plugin: &PluginSchemaId,
        from: SchemaVersion,
        to: SchemaVersion,
    ) -> Result<MigrationPlan, SchemaMigratorError> {
        if from == to {
            return Ok(MigrationPlan {
                plugin: plugin.clone(),
                from_version: from,
                to_version: to,
                step_ids: Vec::new(),
                contains_lossy_step: false,
                requires_backup: false,
            });
        }

        let mut queue: VecDeque<(SchemaVersion, Vec<String>)> = VecDeque::new();
        let mut visited: BTreeSet<SchemaVersion> = BTreeSet::new();
        queue.push_back((from, Vec::new()));
        visited.insert(from);

        while let Some((current, path)) = queue.pop_front() {
            if path.len() >= MAX_MIGRATION_HOPS {
                return Err(SchemaMigratorError::MigrationCycleOrDepthLimit {
                    plugin: plugin.canonical_key(),
                    max_hops: MAX_MIGRATION_HOPS,
                });
            }
            let key = (plugin.clone(), current);
            if let Some(step_ids) = self.adjacency.get(&key) {
                for sid in step_ids {
                    let step = match self.steps_by_id.get(sid) {
                        Some(s) => s,
                        None => continue,
                    };
                    let next_ver = step.to_version;
                    let mut next_path = path.clone();
                    next_path.push(sid.clone());
                    if next_ver == to {
                        let mut lossy = false;
                        let mut backup = false;
                        for id in &next_path {
                            if let Some(s) = self.steps_by_id.get(id) {
                                lossy |= s.is_lossy;
                                backup |= s.requires_backup;
                            }
                        }
                        return Ok(MigrationPlan {
                            plugin: plugin.clone(),
                            from_version: from,
                            to_version: to,
                            step_ids: next_path,
                            contains_lossy_step: lossy,
                            requires_backup: backup,
                        });
                    }
                    if visited.insert(next_ver) {
                        queue.push_back((next_ver, next_path));
                    }
                }
            }
        }

        Err(SchemaMigratorError::MigrationPathNotFound {
            plugin: plugin.canonical_key(),
            from: from.to_string(),
            to: to.to_string(),
        })
    }

    pub fn get_step(&self, step_id: &str) -> Option<&MigrationStep> {
        self.steps_by_id.get(step_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatibilityStatus {
    ExactMatch,
    Upgraded,
    Downgraded,
    ForwardCompatPreserved,
}

impl CompatibilityStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactMatch => "版本精确匹配",
            Self::Upgraded => "已完成升级迁移",
            Self::Downgraded => "已完成降级迁移",
            Self::ForwardCompatPreserved => "前向兼容并保留未知扩展",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningSeverity {
    Info,
    Warning,
    LossyChange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationWarning {
    pub severity: WarningSeverity,
    pub code: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedStepAudit {
    pub step_id: String,
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub before_fingerprint: u64,
    pub after_fingerprint: u64,
    pub operations_executed: usize,
    pub is_lossy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackSnapshot {
    pub preset_id: String,
    pub original_version: SchemaVersion,
    pub original_xml: String,
    pub original_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDiffEntry {
    pub key: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetFieldDiff {
    pub preset_id: String,
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub changed_fields: Vec<FieldDiffEntry>,
    pub preserved_unknown_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationRequest {
    pub target_version: SchemaVersion,
    pub forward_compat_policy: ForwardCompatPolicy,
    pub create_rollback_snapshot: bool,
    pub validate_against_target_schema: bool,
    pub promote_preserved_fields_on_upgrade: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationOutcome {
    pub migrated_preset: PluginPresetDocument,
    pub plan: MigrationPlan,
    pub status: CompatibilityStatus,
    pub warnings: Vec<MigrationWarning>,
    pub applied_steps: Vec<AppliedStepAudit>,
    pub rollback_snapshot: Option<RollbackSnapshot>,
    pub field_diff: PresetFieldDiff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchFailurePolicy {
    FailFast,
    BestEffortContinue,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchMigrationItemResult {
    pub preset_id: String,
    pub outcome: Result<MigrationOutcome, SchemaMigratorError>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchMigrationSummary {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub forward_compat_preserved: usize,
    pub lossy_migrations: usize,
    pub results: Vec<BatchMigrationItemResult>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetAuditIssue {
    pub severity: WarningSeverity,
    pub field: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetCompatibilityAudit {
    pub preset_id: String,
    pub plugin_key: String,
    pub preset_version: SchemaVersion,
    pub host_version: SchemaVersion,
    pub is_valid: bool,
    pub fingerprint: u64,
    pub issues: Vec<PresetAuditIssue>,
}

pub struct PresetMigrationEngine;

impl PresetMigrationEngine {
    pub fn migrate_preset(
        registry: &SchemaMigrationRegistry,
        preset: &PluginPresetDocument,
        request: &MigrationRequest,
    ) -> Result<MigrationOutcome, SchemaMigratorError> {
        let target_schema = registry
            .get_schema(&preset.plugin, request.target_version)
            .ok_or_else(|| SchemaMigratorError::SchemaNotFound {
                plugin: preset.plugin.canonical_key(),
                version: request.target_version.to_string(),
            })?;

        let rollback_snapshot = if request.create_rollback_snapshot {
            let xml = preset.to_xml_document()?;
            let checksum = fnv1a_64(xml.as_bytes());
            Some(RollbackSnapshot {
                preset_id: preset.preset_id.clone(),
                original_version: preset.schema_version,
                original_xml: xml,
                original_checksum: checksum,
            })
        } else {
            None
        };

        let mut working = preset.clone();
        let mut warnings = Vec::new();
        let mut applied_steps = Vec::new();

        if working.schema_version == request.target_version {
            let status = CompatibilityStatus::ExactMatch;
            if request.validate_against_target_schema {
                validate_preset_against_schema(&working, target_schema, &mut warnings)?;
            }
            let diff = compute_field_diff(preset, &working);
            return Ok(MigrationOutcome {
                migrated_preset: working,
                plan: MigrationPlan {
                    plugin: preset.plugin.clone(),
                    from_version: preset.schema_version,
                    to_version: request.target_version,
                    step_ids: Vec::new(),
                    contains_lossy_step: false,
                    requires_backup: false,
                },
                status,
                warnings,
                applied_steps,
                rollback_snapshot,
                field_diff: diff,
            });
        }

        if working.schema_version > request.target_version {
            let downgrade_plan = registry.plan_migration_path(
                &working.plugin,
                working.schema_version,
                request.target_version,
            );
            if let Ok(plan) = downgrade_plan {
                apply_migration_plan(
                    registry,
                    &plan,
                    &mut working,
                    &mut warnings,
                    &mut applied_steps,
                )?;
                if request.validate_against_target_schema {
                    validate_preset_against_schema(&working, target_schema, &mut warnings)?;
                }
                let diff = compute_field_diff(preset, &working);
                return Ok(MigrationOutcome {
                    migrated_preset: working,
                    plan,
                    status: CompatibilityStatus::Downgraded,
                    warnings,
                    applied_steps,
                    rollback_snapshot,
                    field_diff: diff,
                });
            }

            return handle_forward_compatibility(
                preset,
                &mut working,
                target_schema,
                request,
                rollback_snapshot,
                warnings,
            );
        }

        let plan = registry.plan_migration_path(
            &working.plugin,
            working.schema_version,
            request.target_version,
        )?;

        apply_migration_plan(
            registry,
            &plan,
            &mut working,
            &mut warnings,
            &mut applied_steps,
        )?;

        if request.promote_preserved_fields_on_upgrade {
            promote_preserved_bag_fields(&mut working, target_schema, &mut warnings)?;
        }

        if request.validate_against_target_schema {
            validate_preset_against_schema(&working, target_schema, &mut warnings)?;
        }

        let diff = compute_field_diff(preset, &working);
        Ok(MigrationOutcome {
            migrated_preset: working,
            plan,
            status: CompatibilityStatus::Upgraded,
            warnings,
            applied_steps,
            rollback_snapshot,
            field_diff: diff,
        })
    }

    pub fn dry_run_migration(
        registry: &SchemaMigrationRegistry,
        preset: &PluginPresetDocument,
        request: &MigrationRequest,
    ) -> Result<PresetFieldDiff, SchemaMigratorError> {
        let outcome = Self::migrate_preset(registry, preset, request)?;
        Ok(outcome.field_diff)
    }

    pub fn batch_migrate_presets(
        registry: &SchemaMigrationRegistry,
        presets: &[PluginPresetDocument],
        request: &MigrationRequest,
        failure_policy: BatchFailurePolicy,
    ) -> BatchMigrationSummary {
        let mut results = Vec::with_capacity(presets.len());
        let mut succeeded = 0usize;
        let mut failed = 0usize;
        let mut forward_compat_preserved = 0usize;
        let mut lossy_migrations = 0usize;

        for preset in presets {
            let outcome = Self::migrate_preset(registry, preset, request);
            match &outcome {
                Ok(ok) => {
                    succeeded += 1;
                    if ok.status == CompatibilityStatus::ForwardCompatPreserved {
                        forward_compat_preserved += 1;
                    }
                    if ok.plan.contains_lossy_step {
                        lossy_migrations += 1;
                    }
                }
                Err(_) => {
                    failed += 1;
                }
            }
            let is_err = outcome.is_err();
            results.push(BatchMigrationItemResult {
                preset_id: preset.preset_id.clone(),
                outcome,
            });
            if is_err && failure_policy == BatchFailurePolicy::FailFast {
                break;
            }
        }

        BatchMigrationSummary {
            total: presets.len(),
            succeeded,
            failed,
            forward_compat_preserved,
            lossy_migrations,
            results,
        }
    }

    pub fn restore_from_rollback(
        snapshot: &RollbackSnapshot,
    ) -> Result<PluginPresetDocument, SchemaMigratorError> {
        let actual = fnv1a_64(snapshot.original_xml.as_bytes());
        if actual != snapshot.original_checksum {
            return Err(SchemaMigratorError::RollbackVerificationFailed {
                reason: format!(
                    "快照校验和不匹配（计算 {:016x}，记录 {:016x}）",
                    actual, snapshot.original_checksum
                ),
            });
        }
        let doc = PluginPresetDocument::from_xml_document(&snapshot.original_xml)?;
        if doc.preset_id != snapshot.preset_id || doc.schema_version != snapshot.original_version {
            return Err(SchemaMigratorError::RollbackVerificationFailed {
                reason: "快照反序列化后的预设标识或版本号与元数据不一致".to_string(),
            });
        }
        Ok(doc)
    }

    pub fn audit_preset_compatibility(
        registry: &SchemaMigrationRegistry,
        preset: &PluginPresetDocument,
        host_version: SchemaVersion,
    ) -> Result<PresetCompatibilityAudit, SchemaMigratorError> {
        let host_schema = registry
            .get_schema(&preset.plugin, host_version)
            .ok_or_else(|| SchemaMigratorError::SchemaNotFound {
                plugin: preset.plugin.canonical_key(),
                version: host_version.to_string(),
            })?;

        let mut issues = Vec::new();
        let mut is_valid = true;

        if preset.schema_version < host_schema.min_readable_version {
            is_valid = false;
            issues.push(PresetAuditIssue {
                severity: WarningSeverity::LossyChange,
                field: "schema_version".to_string(),
                message_zh: format!(
                    "预设版本 {} 低于宿主最低可读版本 {}",
                    preset.schema_version, host_schema.min_readable_version
                ),
            });
        } else if preset.schema_version > host_version {
            issues.push(PresetAuditIssue {
                severity: WarningSeverity::Warning,
                field: "schema_version".to_string(),
                message_zh: format!(
                    "预设版本 {} 高于宿主版本 {}，需启用前向兼容保留袋",
                    preset.schema_version, host_version
                ),
            });
        }

        for (req_key, spec) in &host_schema.required_fields {
            match preset.parameters.get(req_key) {
                None => {
                    is_valid = false;
                    issues.push(PresetAuditIssue {
                        severity: WarningSeverity::LossyChange,
                        field: req_key.clone(),
                        message_zh: format!("缺少必填参数字段 {}", req_key),
                    });
                }
                Some(val) => {
                    if let Err(err) = spec.validate_value(req_key, val) {
                        is_valid = false;
                        issues.push(PresetAuditIssue {
                            severity: WarningSeverity::LossyChange,
                            field: req_key.clone(),
                            message_zh: err.to_string(),
                        });
                    }
                }
            }
        }

        let known = host_schema.all_known_keys();
        for (k, val) in &preset.parameters {
            if host_schema.deprecated_fields.contains(k) {
                issues.push(PresetAuditIssue {
                    severity: WarningSeverity::Warning,
                    field: k.clone(),
                    message_zh: format!("参数 {} 已在目标 Schema 中弃用", k),
                });
            }
            if !known.contains(k) {
                issues.push(PresetAuditIssue {
                    severity: WarningSeverity::Info,
                    field: k.clone(),
                    message_zh: format!("检测到未知扩展参数 {}，可由前向兼容袋保留", k),
                });
            } else if let Some(spec) = host_schema.optional_fields.get(k) {
                if let Err(err) = spec.validate_value(k, val) {
                    is_valid = false;
                    issues.push(PresetAuditIssue {
                        severity: WarningSeverity::LossyChange,
                        field: k.clone(),
                        message_zh: err.to_string(),
                    });
                }
            }
        }

        if let Some(bag) = &preset.forward_compat_bag {
            if let Err(err) = bag.verify_checksum() {
                is_valid = false;
                issues.push(PresetAuditIssue {
                    severity: WarningSeverity::LossyChange,
                    field: "forward_compat_bag".to_string(),
                    message_zh: err.to_string(),
                });
            }
        }

        Ok(PresetCompatibilityAudit {
            preset_id: preset.preset_id.clone(),
            plugin_key: preset.plugin.canonical_key(),
            preset_version: preset.schema_version,
            host_version,
            is_valid,
            fingerprint: preset.compute_fingerprint(),
            issues,
        })
    }
}

fn handle_forward_compatibility(
    original: &PluginPresetDocument,
    working: &mut PluginPresetDocument,
    host_schema: &SchemaDefinition,
    request: &MigrationRequest,
    rollback_snapshot: Option<RollbackSnapshot>,
    mut warnings: Vec<MigrationWarning>,
) -> Result<MigrationOutcome, SchemaMigratorError> {
    let preset_ver = working.schema_version;
    let host_ver = host_schema.version;

    match request.forward_compat_policy {
        ForwardCompatPolicy::StrictMatchOnly => {
            return Err(SchemaMigratorError::ForwardCompatRejected {
                plugin: working.plugin.canonical_key(),
                preset_version: preset_ver.to_string(),
                host_version: host_ver.to_string(),
                reason: "严格匹配策略不允许加载高于宿主版本的预设".to_string(),
            });
        }
        ForwardCompatPolicy::RejectNewerMajor if !preset_ver.is_same_major(&host_ver) => {
            return Err(SchemaMigratorError::ForwardCompatRejected {
                plugin: working.plugin.canonical_key(),
                preset_version: preset_ver.to_string(),
                host_version: host_ver.to_string(),
                reason: "主版本号高于宿主且策略禁止跨主版本前向加载".to_string(),
            });
        }
        _ => {}
    }

    let known_keys = host_schema.all_known_keys();
    let unknown_keys: Vec<String> = working
        .parameters
        .keys()
        .filter(|k| !known_keys.contains(*k))
        .cloned()
        .collect();

    let preserve = !matches!(
        request.forward_compat_policy,
        ForwardCompatPolicy::DropUnknownFields
    );

    let mut bag = match working.forward_compat_bag.clone() {
        Some(existing) => existing,
        None => ForwardCompatBag::empty(preset_ver),
    };
    bag.origin_schema_version = preset_ver;

    for key in &unknown_keys {
        if let Some(val) = working.parameters.remove(key) {
            if preserve {
                bag.preserved_xml_attributes
                    .insert(key.clone(), val.as_canonical_string());
            }
        }
    }

    if !working.xml_extra_nodes.is_empty() {
        let extra = core::mem::take(&mut working.xml_extra_nodes);
        if preserve {
            bag.preserved_xml_nodes.extend(extra);
        }
    }

    if let Some(blob) = &working.binary_opaque_blob {
        let known_tags: BTreeSet<u32> = host_schema.binary_tag_to_key().keys().copied().collect();
        if let Ok(env) = decode_binary_chunk(blob, &known_tags) {
            if !env.unknown_segments.is_empty() {
                if preserve {
                    bag.preserved_binary_segments
                        .extend(env.unknown_segments.clone());
                }
                let cleaned_env = BinaryChunkEnvelope {
                    schema_version: host_ver,
                    plugin_format: env.plugin_format,
                    endianness: env.endianness,
                    flags: env.flags,
                    fields: env.fields,
                    unknown_segments: Vec::new(),
                };
                working.binary_opaque_blob = Some(encode_binary_chunk(&cleaned_env)?);
            }
        }
    }

    for (req_key, spec) in &host_schema.required_fields {
        if !working.parameters.contains_key(req_key) {
            working
                .parameters
                .insert(req_key.clone(), spec.default_value.clone());
            warnings.push(MigrationWarning {
                severity: WarningSeverity::Info,
                code: "FILL_REQUIRED_DEFAULT".to_string(),
                message_zh: format!("前向加载时为缺失必填字段 {} 补齐默认值", req_key),
            });
        }
    }

    if preserve && !bag.is_empty() {
        bag.recompute_checksum();
        warnings.push(MigrationWarning {
            severity: WarningSeverity::Warning,
            code: "FORWARD_COMPAT_PRESERVED".to_string(),
            message_zh: format!(
                "已将 {} 项未知参数、{} 个扩展 XML 节点与 {} 个未知二进制段存入前向兼容袋",
                bag.preserved_xml_attributes.len(),
                bag.preserved_xml_nodes.len(),
                bag.preserved_binary_segments.len()
            ),
        });
        working.forward_compat_bag = Some(bag);
    } else if !preserve {
        working.forward_compat_bag = None;
        warnings.push(MigrationWarning {
            severity: WarningSeverity::LossyChange,
            code: "FORWARD_COMPAT_DROPPED".to_string(),
            message_zh: format!(
                "按丢弃未知字段策略移除了 {} 项未知扩展字段",
                unknown_keys.len()
            ),
        });
    }

    working.schema_version = host_ver;
    if request.validate_against_target_schema {
        validate_preset_against_schema(working, host_schema, &mut warnings)?;
    }

    let diff = compute_field_diff(original, working);
    Ok(MigrationOutcome {
        migrated_preset: working.clone(),
        plan: MigrationPlan {
            plugin: working.plugin.clone(),
            from_version: preset_ver,
            to_version: host_ver,
            step_ids: Vec::new(),
            contains_lossy_step: !preserve,
            requires_backup: true,
        },
        status: CompatibilityStatus::ForwardCompatPreserved,
        warnings,
        applied_steps: Vec::new(),
        rollback_snapshot,
        field_diff: diff,
    })
}

fn promote_preserved_bag_fields(
    preset: &mut PluginPresetDocument,
    target_schema: &SchemaDefinition,
    warnings: &mut Vec<MigrationWarning>,
) -> Result<(), SchemaMigratorError> {
    let mut bag = match preset.forward_compat_bag.take() {
        Some(b) => b,
        None => return Ok(()),
    };
    bag.verify_checksum()?;

    let mut promoted_keys = Vec::new();
    for (k, raw_v) in &bag.preserved_xml_attributes {
        if let Some(spec) = target_schema.field_spec(k) {
            let parsed = parse_typed_field_value(k, spec.field_type, raw_v)?;
            spec.validate_value(k, &parsed)?;
            preset.parameters.insert(k.clone(), parsed);
            promoted_keys.push(k.clone());
        }
    }
    for k in &promoted_keys {
        bag.preserved_xml_attributes.remove(k);
    }

    let tag_map = target_schema.binary_tag_to_key();
    let mut remaining_segs = Vec::new();
    let mut promoted_bin = 0usize;
    for seg in bag.preserved_binary_segments {
        if let Some(field_key) = tag_map.get(&seg.tag_id) {
            if let Some(spec) = target_schema.field_spec(field_key) {
                if let Ok(decoded_val) = decode_single_binary_segment(&seg, spec.field_type) {
                    if spec.validate_value(field_key, &decoded_val).is_ok() {
                        preset.parameters.insert(field_key.clone(), decoded_val);
                        promoted_bin += 1;
                        continue;
                    }
                }
            }
        }
        remaining_segs.push(seg);
    }
    bag.preserved_binary_segments = remaining_segs;

    if !promoted_keys.is_empty() || promoted_bin > 0 {
        warnings.push(MigrationWarning {
            severity: WarningSeverity::Info,
            code: "PROMOTED_FROM_COMPAT_BAG".to_string(),
            message_zh: format!(
                "升级过程中从前向兼容袋恢复了 {} 项参数与 {} 个二进制字段",
                promoted_keys.len(),
                promoted_bin
            ),
        });
    }

    if !bag.is_empty() {
        bag.recompute_checksum();
        preset.forward_compat_bag = Some(bag);
    }
    Ok(())
}

fn decode_single_binary_segment(
    seg: &UnknownBinarySegment,
    target: FieldType,
) -> Result<FieldValue, SchemaMigratorError> {
    match target {
        FieldType::Bool if seg.raw_bytes.len() == 1 => Ok(FieldValue::Bool(seg.raw_bytes[0] != 0)),
        FieldType::Int64 if seg.raw_bytes.len() == 8 => Ok(FieldValue::Int64(read_i64(
            &seg.raw_bytes,
            Endianness::LittleEndian,
        )?)),
        FieldType::Float64 if seg.raw_bytes.len() == 8 => {
            let bits = read_u64(&seg.raw_bytes, Endianness::LittleEndian)?;
            let v = f64::from_bits(bits);
            if !v.is_finite() {
                return Err(SchemaMigratorError::BinaryFormatError {
                    detail: "保留二进制段浮点值非有限数".to_string(),
                });
            }
            Ok(FieldValue::Float64(v))
        }
        FieldType::Text => {
            let s = std::str::from_utf8(&seg.raw_bytes).map_err(|_| {
                SchemaMigratorError::BinaryFormatError {
                    detail: "保留二进制段文本非合法 UTF-8".to_string(),
                }
            })?;
            Ok(FieldValue::Text(s.to_string()))
        }
        FieldType::Bytes => Ok(FieldValue::Bytes(seg.raw_bytes.clone())),
        _ => Err(SchemaMigratorError::BinaryFormatError {
            detail: "保留二进制段长度与目标字段类型不匹配".to_string(),
        }),
    }
}

fn apply_migration_plan(
    registry: &SchemaMigrationRegistry,
    plan: &MigrationPlan,
    doc: &mut PluginPresetDocument,
    warnings: &mut Vec<MigrationWarning>,
    audits: &mut Vec<AppliedStepAudit>,
) -> Result<(), SchemaMigratorError> {
    for step_id in &plan.step_ids {
        let step = registry.get_step(step_id).ok_or_else(|| {
            SchemaMigratorError::MigrationPathNotFound {
                plugin: plan.plugin.canonical_key(),
                from: plan.from_version.to_string(),
                to: plan.to_version.to_string(),
            }
        })?;
        let before_fp = doc.compute_fingerprint();
        for op in &step.operations {
            apply_migration_op(op, doc, warnings)?;
        }
        doc.schema_version = step.to_version;
        let after_fp = doc.compute_fingerprint();
        if step.is_lossy {
            warnings.push(MigrationWarning {
                severity: WarningSeverity::LossyChange,
                code: "LOSSY_MIGRATION_STEP".to_string(),
                message_zh: format!(
                    "步骤 {}（{} -> {}）为有损迁移：{}",
                    step.step_id, step.from_version, step.to_version, step.summary_zh
                ),
            });
        }
        audits.push(AppliedStepAudit {
            step_id: step.step_id.clone(),
            from_version: step.from_version,
            to_version: step.to_version,
            before_fingerprint: before_fp,
            after_fingerprint: after_fp,
            operations_executed: step.operations.len(),
            is_lossy: step.is_lossy,
        });
    }
    Ok(())
}

fn apply_migration_op(
    op: &MigrationOp,
    doc: &mut PluginPresetDocument,
    warnings: &mut Vec<MigrationWarning>,
) -> Result<(), SchemaMigratorError> {
    match op {
        MigrationOp::RenameField { old_key, new_key } => {
            if let Some(val) = doc.parameters.remove(old_key) {
                doc.parameters.insert(new_key.clone(), val);
            }
        }
        MigrationOp::AddDefaultField { key, value } => {
            doc.parameters
                .entry(key.clone())
                .or_insert_with(|| value.clone());
        }
        MigrationOp::RemoveField {
            key,
            archive_to_bag,
        } => {
            if let Some(val) = doc.parameters.remove(key) {
                if *archive_to_bag {
                    let mut bag = match doc.forward_compat_bag.take() {
                        Some(existing) => existing,
                        None => ForwardCompatBag::empty(doc.schema_version),
                    };
                    bag.preserved_xml_attributes
                        .insert(key.clone(), val.as_canonical_string());
                    bag.recompute_checksum();
                    doc.forward_compat_bag = Some(bag);
                }
            }
        }
        MigrationOp::RescaleNumeric {
            key,
            old_min,
            old_max,
            new_min,
            new_max,
            clamp,
        } => {
            if let Some(val) = doc.parameters.get(key) {
                let raw =
                    val.as_f64()
                        .ok_or_else(|| SchemaMigratorError::TypeConversionFailed {
                            field: key.clone(),
                            target_type: FieldType::Float64.label_zh().to_string(),
                            raw_value: val.as_canonical_string(),
                        })?;
                let ratio = (raw - old_min) / (old_max - old_min);
                let mut mapped = new_min + ratio * (new_max - new_min);
                if *clamp {
                    let lo = new_min.min(*new_max);
                    let hi = new_min.max(*new_max);
                    mapped = mapped.clamp(lo, hi);
                }
                doc.parameters
                    .insert(key.clone(), FieldValue::Float64(mapped));
            }
        }
        MigrationOp::TransformValueMap {
            key,
            mapping,
            fallback,
        } => {
            if let Some(val) = doc.parameters.get(key) {
                let current = val.as_canonical_string();
                if let Some(mapped) = mapping.get(&current) {
                    doc.parameters
                        .insert(key.clone(), FieldValue::Text(mapped.clone()));
                } else if let Some(fb) = fallback {
                    doc.parameters
                        .insert(key.clone(), FieldValue::Text(fb.clone()));
                    warnings.push(MigrationWarning {
                        severity: WarningSeverity::Warning,
                        code: "VALUE_MAP_FALLBACK".to_string(),
                        message_zh: format!(
                            "字段 {} 的取值「{}」未命中映射表，已回退为「{}」",
                            key, current, fb
                        ),
                    });
                }
            }
        }
        MigrationOp::CastFieldType { key, target_type } => {
            if let Some(val) = doc.parameters.get(key).cloned() {
                let casted = val.cast_to(key, *target_type)?;
                doc.parameters.insert(key.clone(), casted);
            }
        }
        MigrationOp::SplitCompositeField {
            source_key,
            separator,
            target_keys,
            remove_source,
        } => {
            if let Some(val) = doc.parameters.get(source_key).cloned() {
                let text = val.as_canonical_string();
                let parts: Vec<&str> = text.split(separator.as_str()).collect();
                for (idx, tkey) in target_keys.iter().enumerate() {
                    if let Some(part) = parts.get(idx) {
                        doc.parameters
                            .insert(tkey.clone(), FieldValue::Text((*part).to_string()));
                    }
                }
                if *remove_source {
                    doc.parameters.remove(source_key);
                }
            }
        }
        MigrationOp::MergeFields {
            source_keys,
            separator,
            target_key,
            remove_sources,
        } => {
            let mut pieces = Vec::new();
            let mut found_any = false;
            for skey in source_keys {
                if let Some(v) = doc.parameters.get(skey) {
                    pieces.push(v.as_canonical_string());
                    found_any = true;
                }
            }
            if found_any {
                doc.parameters.insert(
                    target_key.clone(),
                    FieldValue::Text(pieces.join(separator.as_str())),
                );
                if *remove_sources {
                    for skey in source_keys {
                        doc.parameters.remove(skey);
                    }
                }
            }
        }
        MigrationOp::RelocateXmlTag { old_tag, new_tag } => {
            validate_xml_name(new_tag, 0)?;
            for node in &mut doc.xml_extra_nodes {
                relocate_xml_tag_recursive(node, old_tag, new_tag);
            }
        }
        MigrationOp::RemapBinaryTagId {
            old_tag_id,
            new_tag_id,
        } => {
            if let Some(blob) = &doc.binary_opaque_blob {
                let mut env = decode_binary_chunk(blob, &BTreeSet::new())?;
                for rec in &mut env.fields {
                    if rec.tag_id == *old_tag_id {
                        rec.tag_id = *new_tag_id;
                    }
                }
                for seg in &mut env.unknown_segments {
                    if seg.tag_id == *old_tag_id {
                        seg.tag_id = *new_tag_id;
                    }
                }
                doc.binary_opaque_blob = Some(encode_binary_chunk(&env)?);
            }
        }
    }
    Ok(())
}

fn relocate_xml_tag_recursive(node: &mut XmlNode, old_tag: &str, new_tag: &str) {
    if node.tag == old_tag {
        node.tag = new_tag.to_string();
    }
    for child in &mut node.children {
        relocate_xml_tag_recursive(child, old_tag, new_tag);
    }
}

fn validate_preset_against_schema(
    preset: &PluginPresetDocument,
    schema: &SchemaDefinition,
    warnings: &mut Vec<MigrationWarning>,
) -> Result<(), SchemaMigratorError> {
    for (req_key, spec) in &schema.required_fields {
        let val = preset.parameters.get(req_key).ok_or_else(|| {
            SchemaMigratorError::FieldValidationFailed {
                field: req_key.clone(),
                reason: "目标 Schema 要求该必填字段必须存在".to_string(),
            }
        })?;
        spec.validate_value(req_key, val)?;
    }
    for (opt_key, spec) in &schema.optional_fields {
        if let Some(val) = preset.parameters.get(opt_key) {
            spec.validate_value(opt_key, val)?;
        }
    }
    for dep_key in &schema.deprecated_fields {
        if preset.parameters.contains_key(dep_key) {
            warnings.push(MigrationWarning {
                severity: WarningSeverity::Warning,
                code: "DEPRECATED_FIELD_PRESENT".to_string(),
                message_zh: format!("字段 {} 已被标记为弃用，建议后续移除", dep_key),
            });
        }
    }
    Ok(())
}

fn compute_field_diff(
    before: &PluginPresetDocument,
    after: &PluginPresetDocument,
) -> PresetFieldDiff {
    let mut all_keys = BTreeSet::new();
    for k in before.parameters.keys() {
        all_keys.insert(k.clone());
    }
    for k in after.parameters.keys() {
        all_keys.insert(k.clone());
    }
    let mut changed_fields = Vec::new();
    for k in all_keys {
        let b = before
            .parameters
            .get(&k)
            .map(FieldValue::as_canonical_string);
        let a = after
            .parameters
            .get(&k)
            .map(FieldValue::as_canonical_string);
        if b != a {
            changed_fields.push(FieldDiffEntry {
                key: k,
                before: b,
                after: a,
            });
        }
    }
    let preserved_unknown_count = after.forward_compat_bag.as_ref().map_or(0, |bag| {
        bag.preserved_xml_attributes.len()
            + bag.preserved_xml_nodes.len()
            + bag.preserved_binary_segments.len()
    });
    PresetFieldDiff {
        preset_id: after.preset_id.clone(),
        from_version: before.schema_version,
        to_version: after.schema_version,
        changed_fields,
        preserved_unknown_count,
    }
}

pub fn format_audit_report(audit: &PresetCompatibilityAudit) -> String {
    let mut out = String::new();
    out.push_str(&format!("预设兼容审计报告：{}\n", audit.preset_id));
    out.push_str(&format!("插件标识：{}\n", audit.plugin_key));
    out.push_str(&format!(
        "版本对比：预设 {} / 宿主 {}\n",
        audit.preset_version, audit.host_version
    ));
    out.push_str(&format!(
        "合规状态：{}\n",
        if audit.is_valid {
            "通过"
        } else {
            "不通过"
        }
    ));
    out.push_str(&format!("状态指纹：{:016x}\n", audit.fingerprint));
    out.push_str(&format!("诊断条目数：{}\n", audit.issues.len()));
    for issue in &audit.issues {
        let sev = match issue.severity {
            WarningSeverity::Info => "提示",
            WarningSeverity::Warning => "警告",
            WarningSeverity::LossyChange => "风险",
        };
        out.push_str(&format!(
            "- [{}] {}：{}\n",
            sev, issue.field, issue.message_zh
        ));
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationManifestRecord {
    pub preset_id: String,
    pub plugin_key: String,
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub status: CompatibilityStatus,
    pub step_count: usize,
    pub fingerprint: u64,
}

pub fn encode_migration_manifest(records: &[MigrationManifestRecord]) -> String {
    let mut body = String::new();
    body.push_str(MANIFEST_HEADER_V1);
    body.push('\n');
    body.push_str(&format!("COUNT={}\n", records.len()));
    for rec in records {
        let status_code = match rec.status {
            CompatibilityStatus::ExactMatch => "exact",
            CompatibilityStatus::Upgraded => "upgraded",
            CompatibilityStatus::Downgraded => "downgraded",
            CompatibilityStatus::ForwardCompatPreserved => "forward_compat",
        };
        body.push_str(&format!(
            "REC|{}|{}|{}|{}|{}|{}|{:016x}\n",
            rec.preset_id,
            rec.plugin_key,
            rec.from_version,
            rec.to_version,
            status_code,
            rec.step_count,
            rec.fingerprint
        ));
    }
    let checksum = fnv1a_64(body.as_bytes());
    body.push_str(&format!("CHECKSUM={:016x}\n", checksum));
    body
}

pub fn decode_migration_manifest(
    text: &str,
) -> Result<Vec<MigrationManifestRecord>, SchemaMigratorError> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() < 3 {
        return Err(SchemaMigratorError::ManifestCodecError {
            detail: "清单内容行数不足".to_string(),
        });
    }
    if lines[0] != MANIFEST_HEADER_V1 {
        return Err(SchemaMigratorError::ManifestCodecError {
            detail: format!("清单头部版本不匹配：{}", lines[0]),
        });
    }
    let checksum_line = match lines.last() {
        Some(line) => *line,
        None => {
            return Err(SchemaMigratorError::ManifestCodecError {
                detail: "缺少清单尾部校验和行".to_string(),
            });
        }
    };
    let recorded_hex = checksum_line.strip_prefix("CHECKSUM=").ok_or_else(|| {
        SchemaMigratorError::ManifestCodecError {
            detail: "校验和行缺少 CHECKSUM= 前缀".to_string(),
        }
    })?;
    let recorded = u64::from_str_radix(recorded_hex, 16).map_err(|_| {
        SchemaMigratorError::ManifestCodecError {
            detail: format!("校验和十六进制格式错误：{}", recorded_hex),
        }
    })?;

    let mut body = String::new();
    for line in &lines[..lines.len() - 1] {
        body.push_str(line);
        body.push('\n');
    }
    let actual = fnv1a_64(body.as_bytes());
    if actual != recorded {
        return Err(SchemaMigratorError::ChecksumMismatch { actual, recorded });
    }

    let declared_count = lines[1]
        .strip_prefix("COUNT=")
        .ok_or_else(|| SchemaMigratorError::ManifestCodecError {
            detail: "缺少 COUNT= 声明行".to_string(),
        })?
        .parse::<usize>()
        .map_err(|_| SchemaMigratorError::ManifestCodecError {
            detail: "COUNT 数值解析失败".to_string(),
        })?;

    let mut records = Vec::with_capacity(declared_count);
    for line in &lines[2..lines.len() - 1] {
        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() != 8 || parts[0] != "REC" {
            return Err(SchemaMigratorError::ManifestCodecError {
                detail: format!("记录行格式错误：{}", line),
            });
        }
        let status = match parts[5] {
            "exact" => CompatibilityStatus::ExactMatch,
            "upgraded" => CompatibilityStatus::Upgraded,
            "downgraded" => CompatibilityStatus::Downgraded,
            "forward_compat" => CompatibilityStatus::ForwardCompatPreserved,
            other => {
                return Err(SchemaMigratorError::ManifestCodecError {
                    detail: format!("未知的兼容状态编码：{}", other),
                });
            }
        };
        let step_count =
            parts[6]
                .parse::<usize>()
                .map_err(|_| SchemaMigratorError::ManifestCodecError {
                    detail: format!("步骤数解析失败：{}", parts[6]),
                })?;
        let fingerprint = u64::from_str_radix(parts[7], 16).map_err(|_| {
            SchemaMigratorError::ManifestCodecError {
                detail: format!("指纹十六进制解析失败：{}", parts[7]),
            }
        })?;
        records.push(MigrationManifestRecord {
            preset_id: parts[1].to_string(),
            plugin_key: parts[2].to_string(),
            from_version: SchemaVersion::parse(parts[3])?,
            to_version: SchemaVersion::parse(parts[4])?,
            status,
            step_count,
            fingerprint,
        });
    }

    if records.len() != declared_count {
        return Err(SchemaMigratorError::ManifestCodecError {
            detail: format!(
                "声明记录数 {} 与实际解析数 {} 不一致",
                declared_count,
                records.len()
            ),
        });
    }

    Ok(records)
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn validate_ascii_identifier(field: &str, value: &str) -> Result<(), SchemaMigratorError> {
    if value.is_empty() || value.len() > 128 {
        return Err(SchemaMigratorError::InvalidIdentifier {
            field: field.to_string(),
            reason: "长度必须在 1 到 128 字符之间".to_string(),
        });
    }
    for b in value.bytes() {
        if !(b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')) {
            return Err(SchemaMigratorError::InvalidIdentifier {
                field: field.to_string(),
                reason: format!("包含非法字符：{}", value),
            });
        }
    }
    Ok(())
}

fn require_xml_attr<'a>(node: &'a XmlNode, name: &str) -> Result<&'a str, SchemaMigratorError> {
    node.attributes
        .get(name)
        .map(String::as_str)
        .ok_or_else(|| SchemaMigratorError::XmlSyntaxError {
            offset: 0,
            detail: format!("元素 <{}> 缺少必需属性 {}", node.tag, name),
        })
}

fn field_type_xml_code(ft: FieldType) -> &'static str {
    match ft {
        FieldType::Bool => "bool",
        FieldType::Int64 => "i64",
        FieldType::Float64 => "f64",
        FieldType::Text => "text",
        FieldType::Bytes => "bytes",
    }
}

fn field_type_from_xml_code(code: &str) -> Result<FieldType, SchemaMigratorError> {
    match code {
        "bool" => Ok(FieldType::Bool),
        "i64" => Ok(FieldType::Int64),
        "f64" => Ok(FieldType::Float64),
        "text" => Ok(FieldType::Text),
        "bytes" => Ok(FieldType::Bytes),
        other => Err(SchemaMigratorError::XmlSyntaxError {
            offset: 0,
            detail: format!("未知的参数类型声明：{}", other),
        }),
    }
}

fn parse_typed_field_value(
    field_name: &str,
    ft: FieldType,
    raw: &str,
) -> Result<FieldValue, SchemaMigratorError> {
    match ft {
        FieldType::Bool => match raw.trim() {
            "true" | "1" => Ok(FieldValue::Bool(true)),
            "false" | "0" => Ok(FieldValue::Bool(false)),
            _ => Err(SchemaMigratorError::TypeConversionFailed {
                field: field_name.to_string(),
                target_type: ft.label_zh().to_string(),
                raw_value: raw.to_string(),
            }),
        },
        FieldType::Int64 => raw
            .trim()
            .parse::<i64>()
            .map(FieldValue::Int64)
            .map_err(|_| SchemaMigratorError::TypeConversionFailed {
                field: field_name.to_string(),
                target_type: ft.label_zh().to_string(),
                raw_value: raw.to_string(),
            }),
        FieldType::Float64 => {
            let v = raw.trim().parse::<f64>().map_err(|_| {
                SchemaMigratorError::TypeConversionFailed {
                    field: field_name.to_string(),
                    target_type: ft.label_zh().to_string(),
                    raw_value: raw.to_string(),
                }
            })?;
            if !v.is_finite() {
                return Err(SchemaMigratorError::TypeConversionFailed {
                    field: field_name.to_string(),
                    target_type: ft.label_zh().to_string(),
                    raw_value: raw.to_string(),
                });
            }
            Ok(FieldValue::Float64(v))
        }
        FieldType::Text => Ok(FieldValue::Text(raw.to_string())),
        FieldType::Bytes => decode_base64(raw).map(FieldValue::Bytes),
    }
}

fn format_canonical_f64(v: f64) -> String {
    let normalized = if v == 0.0 { 0.0 } else { v };
    format!("{:.6}", normalized)
}

fn write_u16(out: &mut Vec<u8>, v: u16, endian: Endianness) {
    match endian {
        Endianness::LittleEndian => out.extend_from_slice(&v.to_le_bytes()),
        Endianness::BigEndian => out.extend_from_slice(&v.to_be_bytes()),
    }
}

fn write_u32(out: &mut Vec<u8>, v: u32, endian: Endianness) {
    match endian {
        Endianness::LittleEndian => out.extend_from_slice(&v.to_le_bytes()),
        Endianness::BigEndian => out.extend_from_slice(&v.to_be_bytes()),
    }
}

fn write_u64(out: &mut Vec<u8>, v: u64, endian: Endianness) {
    match endian {
        Endianness::LittleEndian => out.extend_from_slice(&v.to_le_bytes()),
        Endianness::BigEndian => out.extend_from_slice(&v.to_be_bytes()),
    }
}

fn write_i64(out: &mut Vec<u8>, v: i64, endian: Endianness) {
    match endian {
        Endianness::LittleEndian => out.extend_from_slice(&v.to_le_bytes()),
        Endianness::BigEndian => out.extend_from_slice(&v.to_be_bytes()),
    }
}

fn read_u16(slice: &[u8], endian: Endianness) -> Result<u16, SchemaMigratorError> {
    if slice.len() < 2 {
        return Err(SchemaMigratorError::BinaryFormatError {
            detail: "读取 u16 时字节不足".to_string(),
        });
    }
    let arr = [slice[0], slice[1]];
    Ok(match endian {
        Endianness::LittleEndian => u16::from_le_bytes(arr),
        Endianness::BigEndian => u16::from_be_bytes(arr),
    })
}

fn read_u32(slice: &[u8], endian: Endianness) -> Result<u32, SchemaMigratorError> {
    if slice.len() < 4 {
        return Err(SchemaMigratorError::BinaryFormatError {
            detail: "读取 u32 时字节不足".to_string(),
        });
    }
    let arr = [slice[0], slice[1], slice[2], slice[3]];
    Ok(match endian {
        Endianness::LittleEndian => u32::from_le_bytes(arr),
        Endianness::BigEndian => u32::from_be_bytes(arr),
    })
}

fn read_u64(slice: &[u8], endian: Endianness) -> Result<u64, SchemaMigratorError> {
    if slice.len() < 8 {
        return Err(SchemaMigratorError::BinaryFormatError {
            detail: "读取 u64 时字节不足".to_string(),
        });
    }
    let arr = [
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ];
    Ok(match endian {
        Endianness::LittleEndian => u64::from_le_bytes(arr),
        Endianness::BigEndian => u64::from_be_bytes(arr),
    })
}

fn read_i64(slice: &[u8], endian: Endianness) -> Result<i64, SchemaMigratorError> {
    if slice.len() < 8 {
        return Err(SchemaMigratorError::BinaryFormatError {
            detail: "读取 i64 时字节不足".to_string(),
        });
    }
    let arr = [
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ];
    Ok(match endian {
        Endianness::LittleEndian => i64::from_le_bytes(arr),
        Endianness::BigEndian => i64::from_be_bytes(arr),
    })
}
