use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscQueryError {
    EmptyPath,
    InvalidPathPrefix(String),
    InvalidPathSegment(String),
    DuplicateNodePath(String),
    NodeNotFound(String),
    InvalidAccessCode(u8),
    InvalidTypeTag(char),
    EmptyTypeTags,
    TypeValueCountMismatch {
        expected: usize,
        actual: usize,
    },
    ValueTypeMismatch {
        path: String,
        expected: OscTypeTag,
        actual: OscTypeTag,
    },
    NonFiniteFloat(String),
    InvalidClipMode(String),
    InvalidRangeOrder {
        index: usize,
    },
    RangeCountMismatch {
        expected: usize,
        actual: usize,
    },
    ClipModeCountMismatch {
        expected: usize,
        actual: usize,
    },
    PermissionDenied {
        path: String,
        required: &'static str,
        access: OscAccess,
    },
    InvalidRecordField(String),
    MissingRequiredField(String),
    InvalidColorFormat(String),
    InvalidBoolLiteral(String),
    InvalidNumberLiteral(String),
    EmptyPayload,
}

impl fmt::Display for OscQueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPath => write!(f, "节点路径不能为空"),
            Self::InvalidPathPrefix(p) => write!(f, "节点路径必须以斜杠开头：{p}"),
            Self::InvalidPathSegment(p) => write!(f, "节点路径包含非法段：{p}"),
            Self::DuplicateNodePath(p) => write!(f, "节点路径重复：{p}"),
            Self::NodeNotFound(p) => write!(f, "未找到节点：{p}"),
            Self::InvalidAccessCode(code) => write!(f, "非法读写权限编码：{code}，仅允许 0 至 3"),
            Self::InvalidTypeTag(ch) => write!(f, "不支持的类型标签：{ch}"),
            Self::EmptyTypeTags => write!(f, "节点类型标签不能为空"),
            Self::TypeValueCountMismatch { expected, actual } => {
                write!(f, "参数值数量不匹配：期望 {expected}，实际 {actual}")
            }
            Self::ValueTypeMismatch {
                path,
                expected,
                actual,
            } => write!(
                f,
                "节点 {path} 的参数类型不匹配：期望 {}，实际 {}",
                expected.as_char(),
                actual.as_char()
            ),
            Self::NonFiniteFloat(path) => write!(f, "节点 {path} 包含非有限浮点数"),
            Self::InvalidClipMode(mode) => write!(f, "不支持的钳位模式：{mode}"),
            Self::InvalidRangeOrder { index } => {
                write!(f, "第 {index} 个参数值域下界大于上界")
            }
            Self::RangeCountMismatch { expected, actual } => {
                write!(f, "值域定义数量不匹配：期望 {expected}，实际 {actual}")
            }
            Self::ClipModeCountMismatch { expected, actual } => {
                write!(f, "钳位模式数量不匹配：期望 {expected}，实际 {actual}")
            }
            Self::PermissionDenied {
                path,
                required,
                access,
            } => write!(
                f,
                "节点 {path} 权限不足：需要{required}，当前权限码为 {}",
                access.code()
            ),
            Self::InvalidRecordField(field) => write!(f, "无法识别的记录字段：{field}"),
            Self::MissingRequiredField(field) => write!(f, "缺少必填字段：{field}"),
            Self::InvalidColorFormat(val) => write!(f, "非法颜色格式：{val}，期望 #RRGGBBAA"),
            Self::InvalidBoolLiteral(val) => write!(f, "非法布尔字面量：{val}"),
            Self::InvalidNumberLiteral(val) => write!(f, "非法数值字面量：{val}"),
            Self::EmptyPayload => write!(f, "输入记录内容为空"),
        }
    }
}

impl std::error::Error for OscQueryError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscAccess {
    None = 0,
    ReadOnly = 1,
    WriteOnly = 2,
    ReadWrite = 3,
}

impl OscAccess {
    pub fn from_code(code: u8) -> Result<Self, OscQueryError> {
        match code {
            0 => Ok(Self::None),
            1 => Ok(Self::ReadOnly),
            2 => Ok(Self::WriteOnly),
            3 => Ok(Self::ReadWrite),
            other => Err(OscQueryError::InvalidAccessCode(other)),
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::ReadOnly => 1,
            Self::WriteOnly => 2,
            Self::ReadWrite => 3,
        }
    }

    pub fn can_read(self) -> bool {
        matches!(self, Self::ReadOnly | Self::ReadWrite)
    }

    pub fn can_write(self) -> bool {
        matches!(self, Self::WriteOnly | Self::ReadWrite)
    }

    pub fn is_bidirectional(self) -> bool {
        matches!(self, Self::ReadWrite)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscTypeTag {
    Int,
    Float,
    String,
    True,
    False,
    ColorRgba,
}

impl OscTypeTag {
    pub fn from_char(ch: char) -> Result<Self, OscQueryError> {
        match ch {
            'i' => Ok(Self::Int),
            'f' => Ok(Self::Float),
            's' => Ok(Self::String),
            'T' => Ok(Self::True),
            'F' => Ok(Self::False),
            'r' => Ok(Self::ColorRgba),
            other => Err(OscQueryError::InvalidTypeTag(other)),
        }
    }

    pub fn as_char(self) -> char {
        match self {
            Self::Int => 'i',
            Self::Float => 'f',
            Self::String => 's',
            Self::True => 'T',
            Self::False => 'F',
            Self::ColorRgba => 'r',
        }
    }

    pub fn parse_signature(sig: &str) -> Result<Vec<Self>, OscQueryError> {
        if sig.is_empty() {
            return Err(OscQueryError::EmptyTypeTags);
        }
        let mut out = Vec::with_capacity(sig.len());
        for ch in sig.chars() {
            out.push(Self::from_char(ch)?);
        }
        Ok(out)
    }

    pub fn format_signature(tags: &[Self]) -> String {
        let mut out = String::with_capacity(tags.len());
        for tag in tags {
            out.push(tag.as_char());
        }
        out
    }

    pub fn is_boolean(self) -> bool {
        matches!(self, Self::True | Self::False)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OscColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl OscColor {
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_hex(input: &str) -> Result<Self, OscQueryError> {
        let trimmed = input.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if hex.len() != 8 || !hex.is_ascii() {
            return Err(OscQueryError::InvalidColorFormat(trimmed.to_string()));
        }
        let parse_byte = |slice: &str| {
            u8::from_str_radix(slice, 16)
                .map_err(|_| OscQueryError::InvalidColorFormat(trimmed.to_string()))
        };
        Ok(Self {
            r: parse_byte(&hex[0..2])?,
            g: parse_byte(&hex[2..4])?,
            b: parse_byte(&hex[4..6])?,
            a: parse_byte(&hex[6..8])?,
        })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscValue {
    Int(i32),
    Float(f64),
    String(String),
    True,
    False,
    ColorRgba(OscColor),
}

impl OscValue {
    pub fn type_tag(&self) -> OscTypeTag {
        match self {
            Self::Int(_) => OscTypeTag::Int,
            Self::Float(_) => OscTypeTag::Float,
            Self::String(_) => OscTypeTag::String,
            Self::True => OscTypeTag::True,
            Self::False => OscTypeTag::False,
            Self::ColorRgba(_) => OscTypeTag::ColorRgba,
        }
    }

    pub fn is_compatible_with(&self, tag: OscTypeTag) -> bool {
        let actual = self.type_tag();
        if actual == tag {
            return true;
        }
        actual.is_boolean() && tag.is_boolean()
    }

    pub fn validate_finite(&self, path: &str) -> Result<(), OscQueryError> {
        if let Self::Float(v) = self
            && !v.is_finite()
        {
            return Err(OscQueryError::NonFiniteFloat(path.to_string()));
        }
        Ok(())
    }

    pub fn to_compact_string(&self) -> String {
        match self {
            Self::Int(v) => v.to_string(),
            Self::Float(v) => format!("{v}"),
            Self::String(s) => s.clone(),
            Self::True => "true".to_string(),
            Self::False => "false".to_string(),
            Self::ColorRgba(c) => c.to_hex(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OscClipMode {
    None,
    Low,
    High,
    Both,
}

impl OscClipMode {
    pub fn parse(raw: &str) -> Result<Self, OscQueryError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "none" => Ok(Self::None),
            "low" => Ok(Self::Low),
            "high" => Ok(Self::High),
            "both" => Ok(Self::Both),
            other => Err(OscQueryError::InvalidClipMode(other.to_string())),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Low => "low",
            Self::High => "high",
            Self::Both => "both",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscRange {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub vals: Vec<OscValue>,
}

impl OscRange {
    pub fn unbounded() -> Self {
        Self {
            min: None,
            max: None,
            vals: Vec::new(),
        }
    }

    pub fn numeric(
        min: Option<f64>,
        max: Option<f64>,
        index: usize,
    ) -> Result<Self, OscQueryError> {
        if let Some(lo) = min
            && !lo.is_finite()
        {
            return Err(OscQueryError::NonFiniteFloat(format!("range[{index}].min")));
        }
        if let Some(hi) = max
            && !hi.is_finite()
        {
            return Err(OscQueryError::NonFiniteFloat(format!("range[{index}].max")));
        }
        if let (Some(lo), Some(hi)) = (min, max)
            && lo > hi
        {
            return Err(OscQueryError::InvalidRangeOrder { index });
        }
        Ok(Self {
            min,
            max,
            vals: Vec::new(),
        })
    }

    pub fn enumerated(vals: Vec<OscValue>) -> Self {
        Self {
            min: None,
            max: None,
            vals,
        }
    }

    pub fn apply_clip(
        &self,
        value: &OscValue,
        mode: OscClipMode,
        path: &str,
    ) -> Result<OscValue, OscQueryError> {
        value.validate_finite(path)?;
        match value {
            OscValue::Int(v) => {
                let mut cur = f64::from(*v);
                cur = clamp_scalar(cur, self.min, self.max, mode);
                let clamped = cur.round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
                Ok(OscValue::Int(clamped))
            }
            OscValue::Float(v) => {
                let clamped = clamp_scalar(*v, self.min, self.max, mode);
                if !clamped.is_finite() {
                    return Err(OscQueryError::NonFiniteFloat(path.to_string()));
                }
                Ok(OscValue::Float(clamped))
            }
            other => Ok(other.clone()),
        }
    }

    pub fn is_within(&self, value: &OscValue) -> bool {
        if !self.vals.is_empty() {
            return self.vals.iter().any(|candidate| candidate == value);
        }
        let scalar = match value {
            OscValue::Int(v) => Some(f64::from(*v)),
            OscValue::Float(v) if v.is_finite() => Some(*v),
            _ => None,
        };
        match scalar {
            Some(v) => {
                let above_min = self.min.is_none_or(|lo| v >= lo);
                let below_max = self.max.is_none_or(|hi| v <= hi);
                above_min && below_max
            }
            None => true,
        }
    }

    pub fn to_compact_string(&self) -> String {
        if !self.vals.is_empty() {
            let mut items = Vec::with_capacity(self.vals.len());
            for val in &self.vals {
                items.push(val.to_compact_string());
            }
            return format!("[{}]", items.join("|"));
        }
        let lo = self.min.map_or_else(String::new, |v| format!("{v}"));
        let hi = self.max.map_or_else(String::new, |v| format!("{v}"));
        format!("{lo}..{hi}")
    }
}

fn clamp_scalar(value: f64, min: Option<f64>, max: Option<f64>, mode: OscClipMode) -> f64 {
    let mut out = value;
    if matches!(mode, OscClipMode::Low | OscClipMode::Both)
        && let Some(lo) = min
        && out < lo
    {
        out = lo;
    }
    if matches!(mode, OscClipMode::High | OscClipMode::Both)
        && let Some(hi) = max
        && out > hi
    {
        out = hi;
    }
    out
}

pub fn validate_osc_path(path: &str) -> Result<(), OscQueryError> {
    if path.is_empty() {
        return Err(OscQueryError::EmptyPath);
    }
    if !path.starts_with('/') {
        return Err(OscQueryError::InvalidPathPrefix(path.to_string()));
    }
    if path == "/" {
        return Ok(());
    }
    for segment in path[1..].split('/') {
        if segment.is_empty()
            || segment
                .chars()
                .any(|c| c.is_whitespace() || matches!(c, '*' | '?' | '[' | ']' | '{' | '}'))
        {
            return Err(OscQueryError::InvalidPathSegment(path.to_string()));
        }
    }
    Ok(())
}

fn parse_optional_float(raw: &str) -> Result<Option<f64>, OscQueryError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let val = trimmed
        .parse::<f64>()
        .map_err(|_| OscQueryError::InvalidNumberLiteral(trimmed.to_string()))?;
    if !val.is_finite() {
        return Err(OscQueryError::NonFiniteFloat(trimmed.to_string()));
    }
    Ok(Some(val))
}

fn parse_value_for_tag(raw: &str, tag: OscTypeTag) -> Result<OscValue, OscQueryError> {
    let trimmed = raw.trim();
    match tag {
        OscTypeTag::Int => {
            let v = trimmed
                .parse::<i32>()
                .map_err(|_| OscQueryError::InvalidNumberLiteral(trimmed.to_string()))?;
            Ok(OscValue::Int(v))
        }
        OscTypeTag::Float => {
            let v = trimmed
                .parse::<f64>()
                .map_err(|_| OscQueryError::InvalidNumberLiteral(trimmed.to_string()))?;
            if !v.is_finite() {
                return Err(OscQueryError::NonFiniteFloat(trimmed.to_string()));
            }
            Ok(OscValue::Float(v))
        }
        OscTypeTag::String => Ok(OscValue::String(trimmed.to_string())),
        OscTypeTag::True | OscTypeTag::False => match trimmed.to_ascii_lowercase().as_str() {
            "true" | "t" | "1" => Ok(OscValue::True),
            "false" | "f" | "0" => Ok(OscValue::False),
            other => Err(OscQueryError::InvalidBoolLiteral(other.to_string())),
        },
        OscTypeTag::ColorRgba => Ok(OscValue::ColorRgba(OscColor::from_hex(trimmed)?)),
    }
}

fn parse_range_spec(raw: &str, tag: OscTypeTag, index: usize) -> Result<OscRange, OscQueryError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(OscRange::unbounded());
    }
    if let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if inner.trim().is_empty() {
            return Ok(OscRange::unbounded());
        }
        let mut vals = Vec::new();
        for item in inner.split('|') {
            vals.push(parse_value_for_tag(item, tag)?);
        }
        return Ok(OscRange::enumerated(vals));
    }
    if let Some((lo_raw, hi_raw)) = trimmed.split_once("..") {
        let min = parse_optional_float(lo_raw)?;
        let max = parse_optional_float(hi_raw)?;
        return OscRange::numeric(min, max, index);
    }
    Err(OscQueryError::InvalidRecordField(format!(
        "RANGE={trimmed}"
    )))
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscQueryNode {
    pub full_path: String,
    pub description: Option<String>,
    pub type_tags: Vec<OscTypeTag>,
    pub access: OscAccess,
    pub ranges: Vec<OscRange>,
    pub clip_modes: Vec<OscClipMode>,
    pub values: Vec<OscValue>,
}

impl OscQueryNode {
    pub fn new(
        full_path: String,
        type_tags: Vec<OscTypeTag>,
        access: OscAccess,
        ranges: Vec<OscRange>,
        clip_modes: Vec<OscClipMode>,
        values: Vec<OscValue>,
    ) -> Result<Self, OscQueryError> {
        let node = Self {
            full_path,
            description: None,
            type_tags,
            access,
            ranges,
            clip_modes,
            values,
        };
        node.validate()?;
        Ok(node)
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn validate(&self) -> Result<(), OscQueryError> {
        validate_osc_path(&self.full_path)?;
        if self.type_tags.is_empty() {
            return Err(OscQueryError::EmptyTypeTags);
        }
        let expected = self.type_tags.len();
        if !self.ranges.is_empty() && self.ranges.len() != expected {
            return Err(OscQueryError::RangeCountMismatch {
                expected,
                actual: self.ranges.len(),
            });
        }
        for (idx, range) in self.ranges.iter().enumerate() {
            if let (Some(lo), Some(hi)) = (range.min, range.max)
                && lo > hi
            {
                return Err(OscQueryError::InvalidRangeOrder { index: idx });
            }
        }
        if !self.clip_modes.is_empty() && self.clip_modes.len() != expected {
            return Err(OscQueryError::ClipModeCountMismatch {
                expected,
                actual: self.clip_modes.len(),
            });
        }
        if !self.values.is_empty() {
            self.validate_values(&self.values)?;
        }
        Ok(())
    }

    pub fn validate_values(&self, values: &[OscValue]) -> Result<(), OscQueryError> {
        if values.len() != self.type_tags.len() {
            return Err(OscQueryError::TypeValueCountMismatch {
                expected: self.type_tags.len(),
                actual: values.len(),
            });
        }
        for (val, expected) in values.iter().zip(self.type_tags.iter().copied()) {
            if !val.is_compatible_with(expected) {
                return Err(OscQueryError::ValueTypeMismatch {
                    path: self.full_path.clone(),
                    expected,
                    actual: val.type_tag(),
                });
            }
            val.validate_finite(&self.full_path)?;
        }
        Ok(())
    }

    pub fn validate_read(&self) -> Result<(), OscQueryError> {
        if !self.access.can_read() {
            return Err(OscQueryError::PermissionDenied {
                path: self.full_path.clone(),
                required: "读取权限",
                access: self.access,
            });
        }
        Ok(())
    }

    pub fn validate_write(&self) -> Result<(), OscQueryError> {
        if !self.access.can_write() {
            return Err(OscQueryError::PermissionDenied {
                path: self.full_path.clone(),
                required: "写入权限",
                access: self.access,
            });
        }
        Ok(())
    }

    pub fn clip_values(&self, incoming: &[OscValue]) -> Result<Vec<OscValue>, OscQueryError> {
        self.validate_values(incoming)?;
        let mut clamped = Vec::with_capacity(incoming.len());
        for (idx, val) in incoming.iter().enumerate() {
            let mode = self
                .clip_modes
                .get(idx)
                .copied()
                .unwrap_or(OscClipMode::None);
            let next = match self.ranges.get(idx) {
                Some(range) => range.apply_clip(val, mode, &self.full_path)?,
                None => val.clone(),
            };
            clamped.push(next);
        }
        Ok(clamped)
    }

    pub fn apply_write(&mut self, incoming: Vec<OscValue>) -> Result<Vec<OscValue>, OscQueryError> {
        self.validate_write()?;
        let clamped = self.clip_values(&incoming)?;
        self.values = clamped.clone();
        Ok(clamped)
    }

    pub fn parse_kv_record(raw: &str) -> Result<Self, OscQueryError> {
        let line = raw.trim();
        if line.is_empty() {
            return Err(OscQueryError::EmptyPayload);
        }
        let mut fields = BTreeMap::new();
        for segment in line.split(';') {
            let seg = segment.trim();
            if seg.is_empty() {
                continue;
            }
            let Some((key, val)) = seg.split_once('=') else {
                return Err(OscQueryError::InvalidRecordField(seg.to_string()));
            };
            fields.insert(key.trim().to_ascii_uppercase(), val.trim().to_string());
        }
        let full_path = fields
            .remove("FULL_PATH")
            .ok_or_else(|| OscQueryError::MissingRequiredField("FULL_PATH".to_string()))?;
        let type_raw = fields
            .remove("TYPE")
            .ok_or_else(|| OscQueryError::MissingRequiredField("TYPE".to_string()))?;
        let access_raw = fields
            .remove("ACCESS")
            .ok_or_else(|| OscQueryError::MissingRequiredField("ACCESS".to_string()))?;

        let type_tags = OscTypeTag::parse_signature(&type_raw)?;
        let access_code = access_raw
            .parse::<u8>()
            .map_err(|_| OscQueryError::InvalidNumberLiteral(access_raw.clone()))?;
        let access = OscAccess::from_code(access_code)?;

        let ranges = if let Some(range_raw) = fields.remove("RANGE") {
            let parts: Vec<&str> = range_raw.split(',').collect();
            if parts.len() != type_tags.len() {
                return Err(OscQueryError::RangeCountMismatch {
                    expected: type_tags.len(),
                    actual: parts.len(),
                });
            }
            let mut parsed = Vec::with_capacity(parts.len());
            for (idx, part) in parts.iter().enumerate() {
                parsed.push(parse_range_spec(part, type_tags[idx], idx)?);
            }
            parsed
        } else {
            Vec::new()
        };

        let clip_modes = if let Some(clip_raw) = fields.remove("CLIPMODE") {
            let parts: Vec<&str> = clip_raw.split(',').collect();
            let mut parsed = Vec::with_capacity(parts.len());
            for part in parts {
                parsed.push(OscClipMode::parse(part)?);
            }
            parsed
        } else {
            Vec::new()
        };

        let values = if let Some(val_raw) = fields.remove("VALUE") {
            let parts: Vec<&str> = val_raw.split(',').collect();
            if parts.len() != type_tags.len() {
                return Err(OscQueryError::TypeValueCountMismatch {
                    expected: type_tags.len(),
                    actual: parts.len(),
                });
            }
            let mut parsed = Vec::with_capacity(parts.len());
            for (idx, part) in parts.iter().enumerate() {
                parsed.push(parse_value_for_tag(part, type_tags[idx])?);
            }
            parsed
        } else {
            Vec::new()
        };

        let description = fields.remove("DESCRIPTION");
        if let Some((unknown_key, _)) = fields.into_iter().next() {
            return Err(OscQueryError::InvalidRecordField(unknown_key));
        }

        let mut node = Self::new(full_path, type_tags, access, ranges, clip_modes, values)?;
        node.description = description;
        Ok(node)
    }

    pub fn to_kv_record(&self) -> String {
        let mut parts = vec![
            format!("FULL_PATH={}", self.full_path),
            format!("TYPE={}", OscTypeTag::format_signature(&self.type_tags)),
            format!("ACCESS={}", self.access.code()),
        ];
        if !self.ranges.is_empty() {
            let mut range_items = Vec::with_capacity(self.ranges.len());
            for range in &self.ranges {
                range_items.push(range.to_compact_string());
            }
            parts.push(format!("RANGE={}", range_items.join(",")));
        }
        if !self.clip_modes.is_empty() {
            let mut clip_items = Vec::with_capacity(self.clip_modes.len());
            for mode in &self.clip_modes {
                clip_items.push(mode.as_str());
            }
            parts.push(format!("CLIPMODE={}", clip_items.join(",")));
        }
        if !self.values.is_empty() {
            let mut val_items = Vec::with_capacity(self.values.len());
            for val in &self.values {
                val_items.push(val.to_compact_string());
            }
            parts.push(format!("VALUE={}", val_items.join(",")));
        }
        if let Some(desc) = &self.description {
            parts.push(format!("DESCRIPTION={desc}"));
        }
        parts.join(";")
    }
}

#[derive(Debug, Clone, Default)]
pub struct OscQueryTree {
    nodes: BTreeMap<String, OscQueryNode>,
}

impl OscQueryTree {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, node: OscQueryNode) -> Result<(), OscQueryError> {
        node.validate()?;
        if self.nodes.contains_key(&node.full_path) {
            return Err(OscQueryError::DuplicateNodePath(node.full_path));
        }
        self.nodes.insert(node.full_path.clone(), node);
        Ok(())
    }

    pub fn get(&self, path: &str) -> Option<&OscQueryNode> {
        self.nodes.get(path)
    }

    pub fn get_mut(&mut self, path: &str) -> Option<&mut OscQueryNode> {
        self.nodes.get_mut(path)
    }

    pub fn remove(&mut self, path: &str) -> Option<OscQueryNode> {
        self.nodes.remove(path)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn paths(&self) -> Vec<String> {
        self.nodes.keys().cloned().collect()
    }

    pub fn discover_by_prefix(&self, prefix: &str) -> Vec<&OscQueryNode> {
        self.nodes
            .iter()
            .filter(|(path, _)| path.starts_with(prefix))
            .map(|(_, node)| node)
            .collect()
    }

    pub fn discover_readable(&self) -> Vec<&OscQueryNode> {
        self.nodes
            .values()
            .filter(|node| node.access.can_read())
            .collect()
    }

    pub fn discover_writable(&self) -> Vec<&OscQueryNode> {
        self.nodes
            .values()
            .filter(|node| node.access.can_write())
            .collect()
    }

    pub fn read_values(&self, path: &str) -> Result<&[OscValue], OscQueryError> {
        let node = self
            .nodes
            .get(path)
            .ok_or_else(|| OscQueryError::NodeNotFound(path.to_string()))?;
        node.validate_read()?;
        Ok(&node.values)
    }

    pub fn write_values(
        &mut self,
        path: &str,
        values: Vec<OscValue>,
    ) -> Result<Vec<OscValue>, OscQueryError> {
        let node = self
            .nodes
            .get_mut(path)
            .ok_or_else(|| OscQueryError::NodeNotFound(path.to_string()))?;
        node.apply_write(values)
    }

    pub fn parse_records(raw: &str) -> Result<Self, OscQueryError> {
        let mut tree = Self::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let node = OscQueryNode::parse_kv_record(trimmed)?;
            tree.insert(node)?;
        }
        if tree.is_empty() {
            return Err(OscQueryError::EmptyPayload);
        }
        Ok(tree)
    }

    pub fn export_records(&self) -> String {
        let mut lines = Vec::with_capacity(self.nodes.len());
        for node in self.nodes.values() {
            lines.push(node.to_kv_record());
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubscriptionCommand {
    Listen,
    Ignore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrottleConfig {
    pub min_interval_ms: u64,
    pub debounce_ms: u64,
}

impl ThrottleConfig {
    pub fn new(min_interval_ms: u64, debounce_ms: u64) -> Self {
        Self {
            min_interval_ms,
            debounce_ms,
        }
    }

    pub fn immediate() -> Self {
        Self {
            min_interval_ms: 0,
            debounce_ms: 0,
        }
    }
}

impl Default for ThrottleConfig {
    fn default() -> Self {
        Self::immediate()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubscriptionEvent {
    pub path: String,
    pub previous: Vec<OscValue>,
    pub current: Vec<OscValue>,
    pub timestamp_ms: u64,
    pub revision: u64,
}

#[derive(Debug, Clone)]
struct SubscriptionEntry {
    last_emitted_ms: Option<u64>,
    last_emitted_values: Vec<OscValue>,
    pending_previous: Option<Vec<OscValue>>,
    pending_values: Option<Vec<OscValue>>,
    pending_latest_ms: Option<u64>,
    config: ThrottleConfig,
    revision: u64,
}

impl SubscriptionEntry {
    fn new(initial_values: Vec<OscValue>, config: ThrottleConfig) -> Self {
        Self {
            last_emitted_ms: None,
            last_emitted_values: initial_values,
            pending_previous: None,
            pending_values: None,
            pending_latest_ms: None,
            config,
            revision: 0,
        }
    }

    fn can_emit_at(&self, now_ms: u64, latest_update_ms: u64) -> bool {
        let debounce_ready = now_ms.saturating_sub(latest_update_ms) >= self.config.debounce_ms;
        let interval_ready = match self.last_emitted_ms {
            None => true,
            Some(prev_ms) => now_ms.saturating_sub(prev_ms) >= self.config.min_interval_ms,
        };
        debounce_ready && interval_ready
    }

    fn emit_now(
        &mut self,
        path: &str,
        previous: Vec<OscValue>,
        current: Vec<OscValue>,
        timestamp_ms: u64,
    ) -> SubscriptionEvent {
        self.revision = self.revision.saturating_add(1);
        self.last_emitted_ms = Some(timestamp_ms);
        self.last_emitted_values = current.clone();
        self.pending_previous = None;
        self.pending_values = None;
        self.pending_latest_ms = None;
        SubscriptionEvent {
            path: path.to_string(),
            previous,
            current,
            timestamp_ms,
            revision: self.revision,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SubscriptionTable {
    entries: BTreeMap<String, SubscriptionEntry>,
    ignored_paths: BTreeSet<String>,
    default_config: ThrottleConfig,
}

impl SubscriptionTable {
    pub fn new(default_config: ThrottleConfig) -> Self {
        Self {
            entries: BTreeMap::new(),
            ignored_paths: BTreeSet::new(),
            default_config,
        }
    }

    pub fn apply_command(
        &mut self,
        command: SubscriptionCommand,
        path: &str,
        tree: &OscQueryTree,
    ) -> Result<bool, OscQueryError> {
        validate_osc_path(path)?;
        match command {
            SubscriptionCommand::Listen => {
                let node = tree
                    .get(path)
                    .ok_or_else(|| OscQueryError::NodeNotFound(path.to_string()))?;
                node.validate_read()?;
                self.ignored_paths.remove(path);
                if self.entries.contains_key(path) {
                    return Ok(false);
                }
                let entry = SubscriptionEntry::new(node.values.clone(), self.default_config);
                self.entries.insert(path.to_string(), entry);
                Ok(true)
            }
            SubscriptionCommand::Ignore => {
                let removed = self.entries.remove(path).is_some();
                self.ignored_paths.insert(path.to_string());
                Ok(removed)
            }
        }
    }

    pub fn set_path_throttle(
        &mut self,
        path: &str,
        config: ThrottleConfig,
    ) -> Result<(), OscQueryError> {
        let entry = self
            .entries
            .get_mut(path)
            .ok_or_else(|| OscQueryError::NodeNotFound(path.to_string()))?;
        entry.config = config;
        Ok(())
    }

    pub fn is_listening(&self, path: &str) -> bool {
        self.entries.contains_key(path)
    }

    pub fn is_ignored(&self, path: &str) -> bool {
        self.ignored_paths.contains(path)
    }

    pub fn listening_paths(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn ignored_paths(&self) -> Vec<String> {
        self.ignored_paths.iter().cloned().collect()
    }

    pub fn pending_count(&self) -> usize {
        self.entries
            .values()
            .filter(|entry| entry.pending_values.is_some())
            .count()
    }

    pub fn record_update(
        &mut self,
        tree: &mut OscQueryTree,
        path: &str,
        values: Vec<OscValue>,
        now_ms: u64,
    ) -> Result<Option<SubscriptionEvent>, OscQueryError> {
        let clamped = tree.write_values(path, values)?;
        let Some(entry) = self.entries.get_mut(path) else {
            return Ok(None);
        };
        if clamped == entry.last_emitted_values {
            entry.pending_previous = None;
            entry.pending_values = None;
            entry.pending_latest_ms = None;
            return Ok(None);
        }
        if entry.can_emit_at(now_ms, now_ms) {
            let previous = entry.last_emitted_values.clone();
            let event = entry.emit_now(path, previous, clamped, now_ms);
            return Ok(Some(event));
        }
        if entry.pending_previous.is_none() {
            entry.pending_previous = Some(entry.last_emitted_values.clone());
        }
        entry.pending_values = Some(clamped);
        entry.pending_latest_ms = Some(now_ms);
        Ok(None)
    }

    pub fn flush_due(&mut self, now_ms: u64) -> Vec<SubscriptionEvent> {
        let mut events = Vec::new();
        for (path, entry) in &mut self.entries {
            let Some(latest_ms) = entry.pending_latest_ms else {
                continue;
            };
            if !entry.can_emit_at(now_ms, latest_ms) {
                continue;
            }
            if let (Some(previous), Some(current)) =
                (entry.pending_previous.clone(), entry.pending_values.clone())
            {
                events.push(entry.emit_now(path, previous, current, now_ms));
            }
        }
        events
    }

    pub fn flush_all(&mut self, now_ms: u64) -> Vec<SubscriptionEvent> {
        let mut events = Vec::new();
        for (path, entry) in &mut self.entries {
            if let (Some(previous), Some(current)) =
                (entry.pending_previous.clone(), entry.pending_values.clone())
            {
                events.push(entry.emit_now(path, previous, current, now_ms));
            }
        }
        events
    }
}

#[cfg(test)]
mod tests;
