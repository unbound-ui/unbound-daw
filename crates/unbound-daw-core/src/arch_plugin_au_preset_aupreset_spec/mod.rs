use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_XML_BYTES: usize = 2 * 1024 * 1024;
const MAX_NESTING_DEPTH: usize = 32;
const MAX_PLIST_NODES: usize = 16_384;
const MAX_PRESET_NAME_CHARS: usize = 256;
const MAX_DATA_BYTES: usize = 1024 * 1024;
const MAX_RENDER_QUALITY: i64 = 127;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum AuPresetError {
    XmlTooLarge {
        actual: usize,
        limit: usize,
    },
    XmlMalformed {
        offset: usize,
        detail: String,
    },
    XmlNestingTooDeep {
        limit: usize,
    },
    PlistTooManyNodes {
        limit: usize,
    },
    UnexpectedRootType {
        found: String,
    },
    MissingRequiredKey {
        key: String,
    },
    InvalidFieldType {
        key: String,
        expected: String,
        found: String,
    },
    InvalidFieldValue {
        key: String,
        detail: String,
    },
    UnknownKey {
        key: String,
    },
    InvalidFourCc {
        key: String,
        value: i64,
    },
    InvalidBase64 {
        detail: String,
    },
    DataTooLarge {
        actual: usize,
        limit: usize,
    },
    ComponentMismatch {
        field: String,
        expected: u32,
        actual: u32,
    },
    IncompatibleVersion {
        preset_version: u32,
        max_version: u32,
    },
    ParameterOutOfRange {
        address: AuParameterAddress,
        value: f32,
        min: f32,
        max: f32,
    },
    ParameterNonFinite {
        address: AuParameterAddress,
    },
    ParameterInvalidBoolean {
        address: AuParameterAddress,
        value: f32,
    },
    ParameterInvalidIndexed {
        address: AuParameterAddress,
        value: f32,
        min: f32,
        max: f32,
    },
    UnknownParameter {
        address: AuParameterAddress,
    },
    MissingRequiredParameter {
        address: AuParameterAddress,
    },
    InvalidParameterSpec {
        address: AuParameterAddress,
        detail: String,
    },
}

impl fmt::Display for AuPresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::XmlTooLarge { actual, limit } => {
                write!(
                    f,
                    "属性列表文档超出大小上限：实际 {actual} 字节，上限 {limit} 字节"
                )
            }
            Self::XmlMalformed { offset, detail } => {
                write!(f, "属性列表语法错误（偏移 {offset}）：{detail}")
            }
            Self::XmlNestingTooDeep { limit } => {
                write!(f, "属性列表嵌套层级超出上限：{limit}")
            }
            Self::PlistTooManyNodes { limit } => {
                write!(f, "属性列表节点数量超出上限：{limit}")
            }
            Self::UnexpectedRootType { found } => {
                write!(f, "属性列表根节点必须为字典类型，实际为 {found}")
            }
            Self::MissingRequiredKey { key } => {
                write!(f, "预设字典缺少必需字段：{key}")
            }
            Self::InvalidFieldType {
                key,
                expected,
                found,
            } => {
                write!(f, "字段 {key} 类型错误：期望 {expected}，实际为 {found}")
            }
            Self::InvalidFieldValue { key, detail } => {
                write!(f, "字段 {key} 取值非法：{detail}")
            }
            Self::UnknownKey { key } => {
                write!(f, "严格模式下不允许存在未知字段：{key}")
            }
            Self::InvalidFourCc { key, value } => {
                write!(f, "字段 {key} 的四字符标识非法：{value}")
            }
            Self::InvalidBase64 { detail } => {
                write!(f, "二进制状态编码解析失败：{detail}")
            }
            Self::DataTooLarge { actual, limit } => {
                write!(
                    f,
                    "二进制状态超出大小上限：实际 {actual} 字节，上限 {limit} 字节"
                )
            }
            Self::ComponentMismatch {
                field,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "插件标识字段 {field} 不匹配：期望 0x{expected:08x}，实际 0x{actual:08x}"
                )
            }
            Self::IncompatibleVersion {
                preset_version,
                max_version,
            } => {
                write!(
                    f,
                    "预设版本过新：{preset_version} 高于当前支持上限 {max_version}"
                )
            }
            Self::ParameterOutOfRange {
                address,
                value,
                min,
                max,
            } => {
                write!(f, "参数 {:?} 数值 {value} 超出范围 [{min}, {max}]", address)
            }
            Self::ParameterNonFinite { address } => {
                write!(f, "参数 {:?} 包含非有限浮点值", address)
            }
            Self::ParameterInvalidBoolean { address, value } => {
                write!(
                    f,
                    "布尔参数 {:?} 仅接受 0.0 或 1.0，实际为 {value}",
                    address
                )
            }
            Self::ParameterInvalidIndexed {
                address,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "索引参数 {:?} 必须为 [{min}, {max}] 内的整数，实际为 {value}",
                    address
                )
            }
            Self::UnknownParameter { address } => {
                write!(f, "发现未在规范中声明的参数地址：{:?}", address)
            }
            Self::MissingRequiredParameter { address } => {
                write!(f, "缺少规范要求的必需参数：{:?}", address)
            }
            Self::InvalidParameterSpec { address, detail } => {
                write!(f, "参数规范 {:?} 定义非法：{detail}", address)
            }
        }
    }
}

impl std::error::Error for AuPresetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuFourCc(u32);

impl AuFourCc {
    pub fn from_u32(raw: u32) -> Result<Self, AuPresetError> {
        let bytes = raw.to_be_bytes();
        if bytes.iter().all(|b| (0x20..=0x7E).contains(b)) {
            Ok(Self(raw))
        } else {
            Err(AuPresetError::InvalidFourCc {
                key: "fourcc".to_owned(),
                value: i64::from(raw),
            })
        }
    }

    pub fn from_ascii(text: &str) -> Result<Self, AuPresetError> {
        let bytes = text.as_bytes();
        if bytes.len() != 4 || !bytes.iter().all(|b| (0x20..=0x7E).contains(b)) {
            return Err(AuPresetError::InvalidFieldValue {
                key: "fourcc".to_owned(),
                detail: "四字符标识必须恰好由 4 个可打印字符组成".to_owned(),
            });
        }
        Ok(Self(u32::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3],
        ])))
    }

    pub fn as_u32(self) -> u32 {
        self.0
    }

    pub fn to_ascii(self) -> String {
        let bytes = self.0.to_be_bytes();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuComponentDescriptor {
    pub component_type: AuFourCc,
    pub subtype: AuFourCc,
    pub manufacturer: AuFourCc,
}

impl AuComponentDescriptor {
    pub fn new(component_type: AuFourCc, subtype: AuFourCc, manufacturer: AuFourCc) -> Self {
        Self {
            component_type,
            subtype,
            manufacturer,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuParameterScope {
    Global,
    Input,
    Output,
    Group,
    Part,
    Note,
}

impl AuParameterScope {
    pub fn as_u32(self) -> u32 {
        match self {
            Self::Global => 0,
            Self::Input => 1,
            Self::Output => 2,
            Self::Group => 3,
            Self::Part => 4,
            Self::Note => 5,
        }
    }

    pub fn from_u32(raw: u32) -> Result<Self, AuPresetError> {
        match raw {
            0 => Ok(Self::Global),
            1 => Ok(Self::Input),
            2 => Ok(Self::Output),
            3 => Ok(Self::Group),
            4 => Ok(Self::Part),
            5 => Ok(Self::Note),
            other => Err(AuPresetError::InvalidFieldValue {
                key: "scope".to_owned(),
                detail: format!("不支持的参数作用域编号：{other}"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuParameterAddress {
    pub scope: AuParameterScope,
    pub element: u32,
    pub parameter_id: u32,
}

impl AuParameterAddress {
    pub fn new(scope: AuParameterScope, element: u32, parameter_id: u32) -> Self {
        Self {
            scope,
            element,
            parameter_id,
        }
    }

    pub fn global(parameter_id: u32) -> Self {
        Self::new(AuParameterScope::Global, 0, parameter_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuParameterUnit {
    Plain,
    Indexed,
    Boolean,
    Percent,
    Seconds,
    SampleFrames,
    Hertz,
    Decibels,
    LinearGain,
    Pan,
    BeatsPerMinute,
    Milliseconds,
    Ratio,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuParameterSpec {
    pub address: AuParameterAddress,
    pub label: String,
    pub unit: AuParameterUnit,
    pub min_value: f32,
    pub max_value: f32,
    pub default_value: f32,
    pub required: bool,
}

impl AuParameterSpec {
    pub fn validate_definition(&self) -> Result<(), AuPresetError> {
        if self.label.trim().is_empty() {
            return Err(AuPresetError::InvalidParameterSpec {
                address: self.address,
                detail: "参数显示名称不能为空".to_owned(),
            });
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || !self.default_value.is_finite()
        {
            return Err(AuPresetError::InvalidParameterSpec {
                address: self.address,
                detail: "最小值、最大值和默认值必须均为有限浮点数".to_owned(),
            });
        }
        if self.min_value > self.max_value {
            return Err(AuPresetError::InvalidParameterSpec {
                address: self.address,
                detail: "最小值不能大于最大值".to_owned(),
            });
        }
        if self.default_value < self.min_value || self.default_value > self.max_value {
            return Err(AuPresetError::InvalidParameterSpec {
                address: self.address,
                detail: "默认值必须位于最小值与最大值之间".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AuParameterSchema {
    specs: BTreeMap<AuParameterAddress, AuParameterSpec>,
}

impl AuParameterSchema {
    pub fn new() -> Self {
        Self {
            specs: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, spec: AuParameterSpec) -> Result<(), AuPresetError> {
        spec.validate_definition()?;
        self.specs.insert(spec.address, spec);
        Ok(())
    }

    pub fn get(&self, address: &AuParameterAddress) -> Option<&AuParameterSpec> {
        self.specs.get(address)
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn validate_snapshot(
        &self,
        snapshot: &AuParameterStateSnapshot,
        strict_unknown: bool,
    ) -> Result<AuValidationReport, AuPresetError> {
        let mut warnings = Vec::new();
        let mut validated_count = 0usize;

        for (address, spec) in &self.specs {
            if spec.required && !snapshot.values.contains_key(address) {
                return Err(AuPresetError::MissingRequiredParameter { address: *address });
            }
        }

        for (address, value) in &snapshot.values {
            if !value.is_finite() {
                return Err(AuPresetError::ParameterNonFinite { address: *address });
            }
            let Some(spec) = self.specs.get(address) else {
                if strict_unknown {
                    return Err(AuPresetError::UnknownParameter { address: *address });
                }
                warnings.push(format!("忽略未声明参数：{address:?}"));
                continue;
            };
            if *value < spec.min_value || *value > spec.max_value {
                return Err(AuPresetError::ParameterOutOfRange {
                    address: *address,
                    value: *value,
                    min: spec.min_value,
                    max: spec.max_value,
                });
            }
            match spec.unit {
                AuParameterUnit::Boolean => {
                    if *value != 0.0 && *value != 1.0 {
                        return Err(AuPresetError::ParameterInvalidBoolean {
                            address: *address,
                            value: *value,
                        });
                    }
                }
                AuParameterUnit::Indexed => {
                    if value.fract() != 0.0 {
                        return Err(AuPresetError::ParameterInvalidIndexed {
                            address: *address,
                            value: *value,
                            min: spec.min_value,
                            max: spec.max_value,
                        });
                    }
                }
                _ => {}
            }
            validated_count += 1;
        }

        Ok(AuValidationReport {
            validated_count,
            warnings,
            state_digest: snapshot.digest_fnv1a64(),
        })
    }

    pub fn normalize_snapshot(
        &self,
        snapshot: &AuParameterStateSnapshot,
    ) -> AuParameterStateSnapshot {
        let mut normalized = BTreeMap::new();
        for (address, spec) in &self.specs {
            let candidate = snapshot
                .values
                .get(address)
                .copied()
                .filter(|v| v.is_finite())
                .unwrap_or(spec.default_value);
            let clamped = candidate.clamp(spec.min_value, spec.max_value);
            let final_val = match spec.unit {
                AuParameterUnit::Boolean => {
                    if clamped >= 0.5 {
                        1.0
                    } else {
                        0.0
                    }
                }
                AuParameterUnit::Indexed => clamped.round().clamp(spec.min_value, spec.max_value),
                _ => clamped,
            };
            normalized.insert(*address, final_val);
        }
        AuParameterStateSnapshot { values: normalized }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AuParameterStateSnapshot {
    pub values: BTreeMap<AuParameterAddress, f32>,
}

impl AuParameterStateSnapshot {
    pub fn new() -> Self {
        Self {
            values: BTreeMap::new(),
        }
    }

    pub fn set(&mut self, address: AuParameterAddress, value: f32) {
        self.values.insert(address, value);
    }

    pub fn get(&self, address: &AuParameterAddress) -> Option<f32> {
        self.values.get(address).copied()
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for (addr, value) in &self.values {
            for byte in addr.scope.as_u32().to_le_bytes() {
                hash = fnv_step(hash, byte);
            }
            for byte in addr.element.to_le_bytes() {
                hash = fnv_step(hash, byte);
            }
            for byte in addr.parameter_id.to_le_bytes() {
                hash = fnv_step(hash, byte);
            }
            let normalized_bits = if *value == 0.0 {
                0.0f32.to_bits()
            } else {
                value.to_bits()
            };
            for byte in normalized_bits.to_le_bytes() {
                hash = fnv_step(hash, byte);
            }
        }
        hash
    }

    pub fn diff(&self, target: &Self, epsilon: f32) -> AuStateDiff {
        let mut added = BTreeSet::new();
        let mut removed = BTreeSet::new();
        let mut changed = BTreeMap::new();
        let safe_eps = if epsilon.is_finite() && epsilon >= 0.0 {
            epsilon
        } else {
            0.0
        };

        for (addr, base_val) in &self.values {
            match target.values.get(addr) {
                None => {
                    removed.insert(*addr);
                }
                Some(target_val) => {
                    if (base_val - target_val).abs() > safe_eps
                        || base_val.is_nan() != target_val.is_nan()
                    {
                        changed.insert(*addr, (*base_val, *target_val));
                    }
                }
            }
        }
        for addr in target.values.keys() {
            if !self.values.contains_key(addr) {
                added.insert(*addr);
            }
        }
        AuStateDiff {
            added,
            removed,
            changed,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuStateDiff {
    pub added: BTreeSet<AuParameterAddress>,
    pub removed: BTreeSet<AuParameterAddress>,
    pub changed: BTreeMap<AuParameterAddress, (f32, f32)>,
}

impl AuStateDiff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuValidationReport {
    pub validated_count: usize,
    pub warnings: Vec<String>,
    pub state_digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AuPlistValue {
    String(String),
    Integer(i64),
    Real(f64),
    Boolean(bool),
    Data(Vec<u8>),
    Array(Vec<AuPlistValue>),
    Dict(BTreeMap<String, AuPlistValue>),
}

impl AuPlistValue {
    fn type_name(&self) -> &'static str {
        match self {
            Self::String(_) => "string",
            Self::Integer(_) => "integer",
            Self::Real(_) => "real",
            Self::Boolean(_) => "boolean",
            Self::Data(_) => "data",
            Self::Array(_) => "array",
            Self::Dict(_) => "dict",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuPresetDictionary {
    pub component: AuComponentDescriptor,
    pub version: u32,
    pub name: String,
    pub data: Option<Vec<u8>>,
    pub bypass: Option<bool>,
    pub render_quality: Option<u8>,
    pub element_names: BTreeMap<String, BTreeMap<String, String>>,
    pub extensions: BTreeMap<String, AuPlistValue>,
}

impl AuPresetDictionary {
    pub fn from_xml_plist(xml: &str, strict_keys: bool) -> Result<Self, AuPresetError> {
        let root = parse_xml_plist(xml)?;
        Self::from_plist(&root, strict_keys)
    }

    pub fn from_plist(root: &AuPlistValue, strict_keys: bool) -> Result<Self, AuPresetError> {
        let AuPlistValue::Dict(map) = root else {
            return Err(AuPresetError::UnexpectedRootType {
                found: root.type_name().to_owned(),
            });
        };

        let component_type = read_fourcc(map, "type")?;
        let subtype = read_fourcc(map, "subtype")?;
        let manufacturer = read_fourcc(map, "manufacturer")?;
        let version_raw = read_integer(map, "version")?;
        let version = u32::try_from(version_raw).map_err(|_| AuPresetError::InvalidFieldValue {
            key: "version".to_owned(),
            detail: format!("版本号超出 u32 范围：{version_raw}"),
        })?;

        let name = read_string(map, "name")?;
        validate_preset_name(&name)?;

        let data = match map.get("data") {
            None => None,
            Some(AuPlistValue::Data(bytes)) => {
                if bytes.len() > MAX_DATA_BYTES {
                    return Err(AuPresetError::DataTooLarge {
                        actual: bytes.len(),
                        limit: MAX_DATA_BYTES,
                    });
                }
                Some(bytes.clone())
            }
            Some(other) => {
                return Err(AuPresetError::InvalidFieldType {
                    key: "data".to_owned(),
                    expected: "data".to_owned(),
                    found: other.type_name().to_owned(),
                });
            }
        };

        let bypass = match map.get("bypass") {
            None => None,
            Some(AuPlistValue::Boolean(flag)) => Some(*flag),
            Some(AuPlistValue::Integer(0)) => Some(false),
            Some(AuPlistValue::Integer(1)) => Some(true),
            Some(other) => {
                return Err(AuPresetError::InvalidFieldType {
                    key: "bypass".to_owned(),
                    expected: "boolean 或 0/1 整数".to_owned(),
                    found: other.type_name().to_owned(),
                });
            }
        };

        let render_quality = match map.get("render-quality") {
            None => None,
            Some(AuPlistValue::Integer(q)) if (0..=MAX_RENDER_QUALITY).contains(q) => {
                u8::try_from(*q).ok()
            }
            Some(AuPlistValue::Integer(q)) => {
                return Err(AuPresetError::InvalidFieldValue {
                    key: "render-quality".to_owned(),
                    detail: format!("渲染质量必须位于 0 到 {MAX_RENDER_QUALITY} 之间，实际为 {q}"),
                });
            }
            Some(other) => {
                return Err(AuPresetError::InvalidFieldType {
                    key: "render-quality".to_owned(),
                    expected: "integer".to_owned(),
                    found: other.type_name().to_owned(),
                });
            }
        };

        let element_names = match map.get("element-name") {
            None => BTreeMap::new(),
            Some(value) => parse_element_names(value)?,
        };

        let mut extensions = BTreeMap::new();
        for (key, value) in map {
            if is_known_key(key) {
                continue;
            }
            if strict_keys {
                return Err(AuPresetError::UnknownKey { key: key.clone() });
            }
            extensions.insert(key.clone(), value.clone());
        }

        Ok(Self {
            component: AuComponentDescriptor::new(component_type, subtype, manufacturer),
            version,
            name,
            data,
            bypass,
            render_quality,
            element_names,
            extensions,
        })
    }

    pub fn validate_against_component(
        &self,
        expected: &AuComponentDescriptor,
        max_version: u32,
    ) -> Result<(), AuPresetError> {
        if self.component.component_type != expected.component_type {
            return Err(AuPresetError::ComponentMismatch {
                field: "type".to_owned(),
                expected: expected.component_type.as_u32(),
                actual: self.component.component_type.as_u32(),
            });
        }
        if self.component.subtype != expected.subtype {
            return Err(AuPresetError::ComponentMismatch {
                field: "subtype".to_owned(),
                expected: expected.subtype.as_u32(),
                actual: self.component.subtype.as_u32(),
            });
        }
        if self.component.manufacturer != expected.manufacturer {
            return Err(AuPresetError::ComponentMismatch {
                field: "manufacturer".to_owned(),
                expected: expected.manufacturer.as_u32(),
                actual: self.component.manufacturer.as_u32(),
            });
        }
        if self.version > max_version {
            return Err(AuPresetError::IncompatibleVersion {
                preset_version: self.version,
                max_version,
            });
        }
        Ok(())
    }

    pub fn to_xml_plist(&self) -> String {
        let mut dict = BTreeMap::new();
        dict.insert(
            "type".to_owned(),
            AuPlistValue::Integer(i64::from(self.component.component_type.as_u32())),
        );
        dict.insert(
            "subtype".to_owned(),
            AuPlistValue::Integer(i64::from(self.component.subtype.as_u32())),
        );
        dict.insert(
            "manufacturer".to_owned(),
            AuPlistValue::Integer(i64::from(self.component.manufacturer.as_u32())),
        );
        dict.insert(
            "version".to_owned(),
            AuPlistValue::Integer(i64::from(self.version)),
        );
        dict.insert("name".to_owned(), AuPlistValue::String(self.name.clone()));

        if let Some(bytes) = &self.data {
            dict.insert("data".to_owned(), AuPlistValue::Data(bytes.clone()));
        }
        if let Some(bypass) = self.bypass {
            dict.insert("bypass".to_owned(), AuPlistValue::Boolean(bypass));
        }
        if let Some(quality) = self.render_quality {
            dict.insert(
                "render-quality".to_owned(),
                AuPlistValue::Integer(i64::from(quality)),
            );
        }
        if !self.element_names.is_empty() {
            let mut scopes = BTreeMap::new();
            for (scope, elements) in &self.element_names {
                let mut inner = BTreeMap::new();
                for (elem_id, label) in elements {
                    inner.insert(elem_id.clone(), AuPlistValue::String(label.clone()));
                }
                scopes.insert(scope.clone(), AuPlistValue::Dict(inner));
            }
            dict.insert("element-name".to_owned(), AuPlistValue::Dict(scopes));
        }
        for (key, value) in &self.extensions {
            dict.insert(key.clone(), value.clone());
        }

        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        out.push_str("<plist version=\"1.0\">\n");
        write_plist_value(&mut out, &AuPlistValue::Dict(dict), 0);
        out.push_str("</plist>\n");
        out
    }
}

fn is_known_key(key: &str) -> bool {
    matches!(
        key,
        "type"
            | "subtype"
            | "manufacturer"
            | "version"
            | "name"
            | "data"
            | "bypass"
            | "render-quality"
            | "element-name"
    )
}

fn validate_preset_name(name: &str) -> Result<(), AuPresetError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AuPresetError::InvalidFieldValue {
            key: "name".to_owned(),
            detail: "预设名称不能为空".to_owned(),
        });
    }
    if name.chars().count() > MAX_PRESET_NAME_CHARS {
        return Err(AuPresetError::InvalidFieldValue {
            key: "name".to_owned(),
            detail: format!("预设名称超出长度上限：{MAX_PRESET_NAME_CHARS}"),
        });
    }
    if name.chars().any(char::is_control) {
        return Err(AuPresetError::InvalidFieldValue {
            key: "name".to_owned(),
            detail: "预设名称不能包含控制字符".to_owned(),
        });
    }
    Ok(())
}

fn read_integer(map: &BTreeMap<String, AuPlistValue>, key: &str) -> Result<i64, AuPresetError> {
    match map.get(key) {
        Some(AuPlistValue::Integer(value)) => Ok(*value),
        Some(other) => Err(AuPresetError::InvalidFieldType {
            key: key.to_owned(),
            expected: "integer".to_owned(),
            found: other.type_name().to_owned(),
        }),
        None => Err(AuPresetError::MissingRequiredKey {
            key: key.to_owned(),
        }),
    }
}

fn read_string(map: &BTreeMap<String, AuPlistValue>, key: &str) -> Result<String, AuPresetError> {
    match map.get(key) {
        Some(AuPlistValue::String(value)) => Ok(value.clone()),
        Some(other) => Err(AuPresetError::InvalidFieldType {
            key: key.to_owned(),
            expected: "string".to_owned(),
            found: other.type_name().to_owned(),
        }),
        None => Err(AuPresetError::MissingRequiredKey {
            key: key.to_owned(),
        }),
    }
}

fn read_fourcc(map: &BTreeMap<String, AuPlistValue>, key: &str) -> Result<AuFourCc, AuPresetError> {
    match map.get(key) {
        Some(AuPlistValue::Integer(raw)) => {
            let value_u32 = u32::try_from(*raw).map_err(|_| AuPresetError::InvalidFourCc {
                key: key.to_owned(),
                value: *raw,
            })?;
            AuFourCc::from_u32(value_u32).map_err(|_| AuPresetError::InvalidFourCc {
                key: key.to_owned(),
                value: *raw,
            })
        }
        Some(AuPlistValue::String(text)) => {
            AuFourCc::from_ascii(text).map_err(|_| AuPresetError::InvalidFieldValue {
                key: key.to_owned(),
                detail: "四字符标识必须恰好由 4 个可打印字符组成".to_owned(),
            })
        }
        Some(other) => Err(AuPresetError::InvalidFieldType {
            key: key.to_owned(),
            expected: "integer 或 string".to_owned(),
            found: other.type_name().to_owned(),
        }),
        None => Err(AuPresetError::MissingRequiredKey {
            key: key.to_owned(),
        }),
    }
}

fn parse_element_names(
    value: &AuPlistValue,
) -> Result<BTreeMap<String, BTreeMap<String, String>>, AuPresetError> {
    let AuPlistValue::Dict(scopes) = value else {
        return Err(AuPresetError::InvalidFieldType {
            key: "element-name".to_owned(),
            expected: "dict".to_owned(),
            found: value.type_name().to_owned(),
        });
    };
    let mut parsed = BTreeMap::new();
    for (scope_key, scope_val) in scopes {
        let AuPlistValue::Dict(elements) = scope_val else {
            return Err(AuPresetError::InvalidFieldType {
                key: format!("element-name.{scope_key}"),
                expected: "dict".to_owned(),
                found: scope_val.type_name().to_owned(),
            });
        };
        let mut inner = BTreeMap::new();
        for (elem_id, elem_val) in elements {
            let AuPlistValue::String(label) = elem_val else {
                return Err(AuPresetError::InvalidFieldType {
                    key: format!("element-name.{scope_key}.{elem_id}"),
                    expected: "string".to_owned(),
                    found: elem_val.type_name().to_owned(),
                });
            };
            inner.insert(elem_id.clone(), label.clone());
        }
        parsed.insert(scope_key.clone(), inner);
    }
    Ok(parsed)
}

fn fnv_step(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

pub fn parse_xml_plist(xml: &str) -> Result<AuPlistValue, AuPresetError> {
    if xml.len() > MAX_XML_BYTES {
        return Err(AuPresetError::XmlTooLarge {
            actual: xml.len(),
            limit: MAX_XML_BYTES,
        });
    }
    let mut parser = XmlPlistParser {
        input: xml,
        pos: 0,
        nodes: 0,
    };
    parser.skip_prolog()?;
    parser.expect_open_tag("plist")?;
    let root = parser.parse_value(1)?;
    parser.skip_ws();
    parser.expect_close_tag("plist")?;
    parser.skip_ws();
    if parser.pos != parser.input.len() {
        return Err(AuPresetError::XmlMalformed {
            offset: parser.pos,
            detail: "根节点闭合后存在多余内容".to_owned(),
        });
    }
    Ok(root)
}

struct XmlPlistParser<'a> {
    input: &'a str,
    pos: usize,
    nodes: usize,
}

impl<'a> XmlPlistParser<'a> {
    fn bump_nodes(&mut self) -> Result<(), AuPresetError> {
        self.nodes += 1;
        if self.nodes > MAX_PLIST_NODES {
            return Err(AuPresetError::PlistTooManyNodes {
                limit: MAX_PLIST_NODES,
            });
        }
        Ok(())
    }

    fn remaining(&self) -> &'a str {
        &self.input[self.pos..]
    }

    fn skip_ws(&mut self) {
        let trimmed = self.remaining().trim_start();
        self.pos = self.input.len() - trimmed.len();
    }

    fn skip_prolog(&mut self) -> Result<(), AuPresetError> {
        loop {
            self.skip_ws();
            if self.remaining().starts_with("<?") {
                let Some(end) = self.remaining().find("?>") else {
                    return Err(AuPresetError::XmlMalformed {
                        offset: self.pos,
                        detail: "处理指令未正常闭合".to_owned(),
                    });
                };
                self.pos += end + 2;
            } else if self.remaining().starts_with("<!DOCTYPE") {
                let Some(end) = self.remaining().find('>') else {
                    return Err(AuPresetError::XmlMalformed {
                        offset: self.pos,
                        detail: "文档类型声明未正常闭合".to_owned(),
                    });
                };
                self.pos += end + 1;
            } else {
                break;
            }
        }
        Ok(())
    }

    fn expect_open_tag(&mut self, expected: &str) -> Result<(), AuPresetError> {
        self.skip_ws();
        let name = self.read_open_tag_name()?;
        if name != expected {
            return Err(AuPresetError::XmlMalformed {
                offset: self.pos,
                detail: format!("期望标签 <{expected}>，实际为 <{name}>"),
            });
        }
        Ok(())
    }

    fn read_open_tag_name(&mut self) -> Result<&'a str, AuPresetError> {
        self.skip_ws();
        let rest = self.remaining();
        if !rest.starts_with('<') || rest.starts_with("</") {
            return Err(AuPresetError::XmlMalformed {
                offset: self.pos,
                detail: "期望起始标签".to_owned(),
            });
        }
        let Some(end) = rest.find('>') else {
            return Err(AuPresetError::XmlMalformed {
                offset: self.pos,
                detail: "标签缺少右尖括号".to_owned(),
            });
        };
        let inside = rest[1..end].trim();
        let name_end = inside
            .find(|ch: char| ch.is_whitespace() || ch == '/')
            .unwrap_or(inside.len());
        let name = &inside[..name_end];
        self.pos += end + 1;
        Ok(name)
    }

    fn expect_close_tag(&mut self, expected: &str) -> Result<(), AuPresetError> {
        self.skip_ws();
        let expected_tag = format!("</{expected}>");
        if self.remaining().starts_with(&expected_tag) {
            self.pos += expected_tag.len();
            Ok(())
        } else {
            Err(AuPresetError::XmlMalformed {
                offset: self.pos,
                detail: format!("缺少闭合标签 {expected_tag}"),
            })
        }
    }

    fn read_text_until_close(&mut self, tag: &str) -> Result<String, AuPresetError> {
        let close = format!("</{tag}>");
        let Some(end) = self.remaining().find(&close) else {
            return Err(AuPresetError::XmlMalformed {
                offset: self.pos,
                detail: format!("标签 <{tag}> 缺少闭合标签"),
            });
        };
        let raw = &self.remaining()[..end];
        self.pos += end + close.len();
        unescape_xml(raw, self.pos)
    }

    fn parse_value(&mut self, depth: usize) -> Result<AuPlistValue, AuPresetError> {
        if depth > MAX_NESTING_DEPTH {
            return Err(AuPresetError::XmlNestingTooDeep {
                limit: MAX_NESTING_DEPTH,
            });
        }
        self.bump_nodes()?;
        self.skip_ws();
        let rest = self.remaining();
        if rest.starts_with("<true/>") {
            self.pos += "<true/>".len();
            return Ok(AuPlistValue::Boolean(true));
        }
        if rest.starts_with("<false/>") {
            self.pos += "<false/>".len();
            return Ok(AuPlistValue::Boolean(false));
        }
        if rest.starts_with("<dict/>") {
            self.pos += "<dict/>".len();
            return Ok(AuPlistValue::Dict(BTreeMap::new()));
        }
        if rest.starts_with("<array/>") {
            self.pos += "<array/>".len();
            return Ok(AuPlistValue::Array(Vec::new()));
        }
        if rest.starts_with("<string/>") {
            self.pos += "<string/>".len();
            return Ok(AuPlistValue::String(String::new()));
        }
        if rest.starts_with("<data/>") {
            self.pos += "<data/>".len();
            return Ok(AuPlistValue::Data(Vec::new()));
        }

        let tag = self.read_open_tag_name()?;
        match tag {
            "string" => Ok(AuPlistValue::String(self.read_text_until_close("string")?)),
            "integer" => {
                let text = self.read_text_until_close("integer")?;
                let parsed =
                    text.trim()
                        .parse::<i64>()
                        .map_err(|_| AuPresetError::XmlMalformed {
                            offset: self.pos,
                            detail: format!("无法解析整数值：{text}"),
                        })?;
                Ok(AuPlistValue::Integer(parsed))
            }
            "real" => {
                let text = self.read_text_until_close("real")?;
                let parsed =
                    text.trim()
                        .parse::<f64>()
                        .map_err(|_| AuPresetError::XmlMalformed {
                            offset: self.pos,
                            detail: format!("无法解析浮点值：{text}"),
                        })?;
                if !parsed.is_finite() {
                    return Err(AuPresetError::XmlMalformed {
                        offset: self.pos,
                        detail: "浮点值必须为有限数".to_owned(),
                    });
                }
                Ok(AuPlistValue::Real(parsed))
            }
            "data" => {
                let text = self.read_text_until_close("data")?;
                let bytes = decode_base64(&text)?;
                if bytes.len() > MAX_DATA_BYTES {
                    return Err(AuPresetError::DataTooLarge {
                        actual: bytes.len(),
                        limit: MAX_DATA_BYTES,
                    });
                }
                Ok(AuPlistValue::Data(bytes))
            }
            "array" => {
                let mut items = Vec::new();
                loop {
                    self.skip_ws();
                    if self.remaining().starts_with("</array>") {
                        self.pos += "</array>".len();
                        break;
                    }
                    items.push(self.parse_value(depth + 1)?);
                }
                Ok(AuPlistValue::Array(items))
            }
            "dict" => {
                let mut map = BTreeMap::new();
                loop {
                    self.skip_ws();
                    if self.remaining().starts_with("</dict>") {
                        self.pos += "</dict>".len();
                        break;
                    }
                    self.expect_open_tag("key")?;
                    let key = self.read_text_until_close("key")?;
                    if key.is_empty() {
                        return Err(AuPresetError::XmlMalformed {
                            offset: self.pos,
                            detail: "字典键名不能为空".to_owned(),
                        });
                    }
                    if map.contains_key(&key) {
                        return Err(AuPresetError::XmlMalformed {
                            offset: self.pos,
                            detail: format!("字典包含重复键名：{key}"),
                        });
                    }
                    let val = self.parse_value(depth + 1)?;
                    map.insert(key, val);
                }
                Ok(AuPlistValue::Dict(map))
            }
            other => Err(AuPresetError::XmlMalformed {
                offset: self.pos,
                detail: format!("不支持的属性列表标签：<{other}>"),
            }),
        }
    }
}

fn unescape_xml(raw: &str, offset: usize) -> Result<String, AuPresetError> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        let Some(semi) = after.find(';') else {
            return Err(AuPresetError::XmlMalformed {
                offset,
                detail: "实体转义缺少分号".to_owned(),
            });
        };
        let entity = &after[1..semi];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            other => {
                return Err(AuPresetError::XmlMalformed {
                    offset,
                    detail: format!("不支持的实体转义：&{other};"),
                });
            }
        }
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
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
    out
}

fn write_plist_value(out: &mut String, value: &AuPlistValue, indent: usize) {
    let pad = "  ".repeat(indent);
    match value {
        AuPlistValue::String(text) => {
            out.push_str(&pad);
            out.push_str("<string>");
            out.push_str(&escape_xml(text));
            out.push_str("</string>\n");
        }
        AuPlistValue::Integer(num) => {
            out.push_str(&pad);
            out.push_str(&format!("<integer>{num}</integer>\n"));
        }
        AuPlistValue::Real(num) => {
            out.push_str(&pad);
            out.push_str(&format!("<real>{num}</real>\n"));
        }
        AuPlistValue::Boolean(true) => {
            out.push_str(&pad);
            out.push_str("<true/>\n");
        }
        AuPlistValue::Boolean(false) => {
            out.push_str(&pad);
            out.push_str("<false/>\n");
        }
        AuPlistValue::Data(bytes) => {
            out.push_str(&pad);
            out.push_str("<data>");
            out.push_str(&encode_base64(bytes));
            out.push_str("</data>\n");
        }
        AuPlistValue::Array(items) => {
            if items.is_empty() {
                out.push_str(&pad);
                out.push_str("<array/>\n");
                return;
            }
            out.push_str(&pad);
            out.push_str("<array>\n");
            for item in items {
                write_plist_value(out, item, indent + 1);
            }
            out.push_str(&pad);
            out.push_str("</array>\n");
        }
        AuPlistValue::Dict(map) => {
            if map.is_empty() {
                out.push_str(&pad);
                out.push_str("<dict/>\n");
                return;
            }
            out.push_str(&pad);
            out.push_str("<dict>\n");
            for (key, item) in map {
                out.push_str(&pad);
                out.push_str("  <key>");
                out.push_str(&escape_xml(key));
                out.push_str("</key>\n");
                write_plist_value(out, item, indent + 1);
            }
            out.push_str(&pad);
            out.push_str("</dict>\n");
        }
    }
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(char::from(TABLE[((triple >> 18) & 0x3F) as usize]));
        out.push(char::from(TABLE[((triple >> 12) & 0x3F) as usize]));
        if chunk.len() > 1 {
            out.push(char::from(TABLE[((triple >> 6) & 0x3F) as usize]));
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(char::from(TABLE[(triple & 0x3F) as usize]));
        } else {
            out.push('=');
        }
    }
    out
}

fn decode_base64(input: &str) -> Result<Vec<u8>, AuPresetError> {
    let compact: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if compact.is_empty() {
        return Ok(Vec::new());
    }
    if compact.len() % 4 != 0 {
        return Err(AuPresetError::InvalidBase64 {
            detail: "长度必须为 4 的整数倍".to_owned(),
        });
    }
    let mut out = Vec::with_capacity((compact.len() / 4) * 3);
    for (chunk_idx, chunk) in compact.chunks(4).enumerate() {
        let is_last = chunk_idx + 1 == compact.len() / 4;
        let pad_count = chunk.iter().rev().take_while(|&&b| b == b'=').count();
        if pad_count > 2 || (pad_count > 0 && !is_last) {
            return Err(AuPresetError::InvalidBase64 {
                detail: "填充等号位置非法".to_owned(),
            });
        }
        let v0 = decode_b64_digit(chunk[0])?;
        let v1 = decode_b64_digit(chunk[1])?;
        let v2 = if chunk[2] == b'=' {
            0
        } else {
            decode_b64_digit(chunk[2])?
        };
        let v3 = if chunk[3] == b'=' {
            0
        } else {
            decode_b64_digit(chunk[3])?
        };
        let triple =
            (u32::from(v0) << 18) | (u32::from(v1) << 12) | (u32::from(v2) << 6) | u32::from(v3);
        out.push(((triple >> 16) & 0xFF) as u8);
        if chunk[2] != b'=' {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if chunk[3] != b'=' {
            out.push((triple & 0xFF) as u8);
        }
    }
    Ok(out)
}

fn decode_b64_digit(byte: u8) -> Result<u8, AuPresetError> {
    match byte {
        b'A'..=b'Z' => Ok(byte - b'A'),
        b'a'..=b'z' => Ok(byte - b'a' + 26),
        b'0'..=b'9' => Ok(byte - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        other => Err(AuPresetError::InvalidBase64 {
            detail: format!("包含非法字符字节：0x{other:02x}"),
        }),
    }
}

#[cfg(test)]
mod tests;
