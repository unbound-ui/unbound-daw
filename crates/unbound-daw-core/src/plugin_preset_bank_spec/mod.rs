use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const PRESET_BANK_SCHEMA_VERSION: u32 = 1;
pub const MAX_BANK_PRESETS: usize = 4096;
pub const MAX_PRESET_TAGS: usize = 32;
pub const MAX_PRESET_PARAMS: usize = 256;
pub const MAX_JSON_INPUT_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_JSON_DEPTH: usize = 32;

const INTEGRITY_DOMAIN: &[u8] = b"UBDAW-PRESET-BANK-V1\0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetBankError {
    EmptyBankId,
    EmptyBankName,
    EmptyPluginId,
    EmptyPresetId,
    EmptyPresetName,
    EmptyCategory,
    EmptyTag,
    EmptyParamKey,
    InvalidIdentifierChar,
    InvalidSchemaVersion { expected: u32, actual: u32 },
    DuplicatePresetId { index: usize, preset_id: String },
    TooManyPresets { max: usize, actual: usize },
    TooManyTags { max: usize, actual: usize },
    TooManyParams { max: usize, actual: usize },
    InvalidParamValue { key: String },
    PresetNotFound { preset_id: String },
    PluginIdMismatch,
    HashMismatch { expected: String, actual: String },
    JsonTooLarge { max: usize, actual: usize },
    JsonTooDeep { max: usize },
    JsonSyntax { offset: usize },
    JsonMissingField { field: String },
    JsonUnknownField { field: String },
    JsonDuplicateField { field: String },
    JsonTypeMismatch { field: String },
}

impl fmt::Display for PresetBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBankId => write!(f, "预设库编号不能为空"),
            Self::EmptyBankName => write!(f, "预设库名称不能为空"),
            Self::EmptyPluginId => write!(f, "插件编号不能为空"),
            Self::EmptyPresetId => write!(f, "预设编号不能为空"),
            Self::EmptyPresetName => write!(f, "预设名称不能为空"),
            Self::EmptyCategory => write!(f, "预设分类不能为空"),
            Self::EmptyTag => write!(f, "预设标签不能为空"),
            Self::EmptyParamKey => write!(f, "参数键名不能为空"),
            Self::InvalidIdentifierChar => {
                write!(f, "编号只能包含字母、数字、点、下划线或连字符")
            }
            Self::InvalidSchemaVersion { expected, actual } => {
                write!(
                    f,
                    "架构版本不兼容，期望第 {expected} 版，实际为第 {actual} 版"
                )
            }
            Self::DuplicatePresetId { index, preset_id } => {
                write!(f, "检测到重复的预设编号（第 {index} 项）：{preset_id}")
            }
            Self::TooManyPresets { max, actual } => {
                write!(f, "预设数量超过上限，最多允许 {max} 个，当前为 {actual} 个")
            }
            Self::TooManyTags { max, actual } => {
                write!(f, "标签数量超过上限，最多允许 {max} 个，当前为 {actual} 个")
            }
            Self::TooManyParams { max, actual } => {
                write!(f, "参数数量超过上限，最多允许 {max} 个，当前为 {actual} 个")
            }
            Self::InvalidParamValue { key } => {
                write!(f, "参数值必须为有限数值：{key}")
            }
            Self::PresetNotFound { preset_id } => {
                write!(f, "未找到指定编号的预设：{preset_id}")
            }
            Self::PluginIdMismatch => {
                write!(f, "预设所属插件编号与当前预设库不一致")
            }
            Self::HashMismatch { expected, actual } => {
                write!(f, "完整性摘要校验失败，期望 {expected}，实际 {actual}")
            }
            Self::JsonTooLarge { max, actual } => {
                write!(
                    f,
                    "输入数据体积超过上限，最大 {max} 字节，实际 {actual} 字节"
                )
            }
            Self::JsonTooDeep { max } => {
                write!(f, "输入数据嵌套层级超过上限，最大深度 {max}")
            }
            Self::JsonSyntax { offset } => {
                write!(f, "输入数据格式错误，位于字节偏移 {offset}")
            }
            Self::JsonMissingField { field } => {
                write!(f, "缺少必需字段：{field}")
            }
            Self::JsonUnknownField { field } => {
                write!(f, "包含未知字段：{field}")
            }
            Self::JsonDuplicateField { field } => {
                write!(f, "检测到重复字段：{field}")
            }
            Self::JsonTypeMismatch { field } => {
                write!(f, "字段类型不匹配：{field}")
            }
        }
    }
}

impl std::error::Error for PresetBankError {}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetEntry {
    pub preset_id: String,
    pub name: String,
    pub plugin_id: String,
    pub category: String,
    pub author: String,
    pub tags: BTreeSet<String>,
    pub favorite: bool,
    pub params: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetBankManifest {
    pub schema_version: u32,
    pub bank_id: String,
    pub name: String,
    pub plugin_id: String,
    pub presets: Vec<PresetEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetFilterQuery {
    pub category: Option<String>,
    pub required_tags: BTreeSet<String>,
    pub any_tags: BTreeSet<String>,
    pub keyword: Option<String>,
    pub favorites_only: bool,
}

impl PresetFilterQuery {
    pub fn all() -> Self {
        Self {
            category: None,
            required_tags: BTreeSet::new(),
            any_tags: BTreeSet::new(),
            keyword: None,
            favorites_only: false,
        }
    }

    pub fn matches(&self, entry: &PresetEntry) -> bool {
        if self.favorites_only && !entry.favorite {
            return false;
        }
        if let Some(ref cat) = self.category
            && entry.category != *cat
        {
            return false;
        }
        for req in &self.required_tags {
            if !entry.tags.contains(req) {
                return false;
            }
        }
        if !self.any_tags.is_empty() && self.any_tags.iter().all(|tag| !entry.tags.contains(tag)) {
            return false;
        }
        if let Some(ref kw) = self.keyword {
            let needle = kw.trim().to_lowercase();
            if !needle.is_empty() {
                let hit_name = entry.name.to_lowercase().contains(&needle);
                let hit_id = entry.preset_id.to_lowercase().contains(&needle);
                let hit_cat = entry.category.to_lowercase().contains(&needle);
                let hit_author = entry.author.to_lowercase().contains(&needle);
                let hit_tag = entry
                    .tags
                    .iter()
                    .any(|t| t.to_lowercase().contains(&needle));
                if !(hit_name || hit_id || hit_cat || hit_author || hit_tag) {
                    return false;
                }
            }
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateIdReport {
    pub duplicate_ids: BTreeMap<String, Vec<usize>>,
}

impl DuplicateIdReport {
    pub fn has_duplicates(&self) -> bool {
        !self.duplicate_ids.is_empty()
    }
}

pub fn detect_duplicate_ids(entries: &[PresetEntry]) -> DuplicateIdReport {
    let mut positions: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, entry) in entries.iter().enumerate() {
        positions
            .entry(entry.preset_id.clone())
            .or_default()
            .push(idx);
    }
    let duplicate_ids = positions
        .into_iter()
        .filter(|(_, indices)| indices.len() > 1)
        .collect();
    DuplicateIdReport { duplicate_ids }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetBankIndex {
    schema_version: u32,
    bank_id: String,
    name: String,
    plugin_id: String,
    entries: BTreeMap<String, PresetEntry>,
    by_category: BTreeMap<String, BTreeSet<String>>,
    by_tag: BTreeMap<String, BTreeSet<String>>,
    content_sha256: String,
}

impl PresetBankIndex {
    pub fn from_manifest(manifest: PresetBankManifest) -> Result<Self, PresetBankError> {
        if manifest.schema_version != PRESET_BANK_SCHEMA_VERSION {
            return Err(PresetBankError::InvalidSchemaVersion {
                expected: PRESET_BANK_SCHEMA_VERSION,
                actual: manifest.schema_version,
            });
        }
        validate_identifier(&manifest.bank_id, PresetBankError::EmptyBankId)?;
        if manifest.name.trim().is_empty() {
            return Err(PresetBankError::EmptyBankName);
        }
        validate_identifier(&manifest.plugin_id, PresetBankError::EmptyPluginId)?;
        if manifest.presets.len() > MAX_BANK_PRESETS {
            return Err(PresetBankError::TooManyPresets {
                max: MAX_BANK_PRESETS,
                actual: manifest.presets.len(),
            });
        }

        let mut entries: BTreeMap<String, PresetEntry> = BTreeMap::new();
        let mut by_category: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut by_tag: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        for (index, raw_entry) in manifest.presets.into_iter().enumerate() {
            let entry = normalize_and_validate_entry(raw_entry, &manifest.plugin_id)?;
            if entries.contains_key(&entry.preset_id) {
                return Err(PresetBankError::DuplicatePresetId {
                    index,
                    preset_id: entry.preset_id,
                });
            }
            by_category
                .entry(entry.category.clone())
                .or_default()
                .insert(entry.preset_id.clone());
            for tag in &entry.tags {
                by_tag
                    .entry(tag.clone())
                    .or_default()
                    .insert(entry.preset_id.clone());
            }
            entries.insert(entry.preset_id.clone(), entry);
        }

        let mut index = Self {
            schema_version: manifest.schema_version,
            bank_id: manifest.bank_id,
            name: manifest.name,
            plugin_id: manifest.plugin_id,
            entries,
            by_category,
            by_tag,
            content_sha256: String::new(),
        };
        index.content_sha256 = index.compute_payload_sha256();
        Ok(index)
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn bank_id(&self) -> &str {
        &self.bank_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn content_sha256(&self) -> &str {
        &self.content_sha256
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, preset_id: &str) -> Option<&PresetEntry> {
        self.entries.get(preset_id)
    }

    pub fn categories(&self) -> Vec<&str> {
        self.by_category.keys().map(String::as_str).collect()
    }

    pub fn tags(&self) -> Vec<&str> {
        self.by_tag.keys().map(String::as_str).collect()
    }

    pub fn insert(&mut self, raw_entry: PresetEntry) -> Result<(), PresetBankError> {
        if self.entries.len() >= MAX_BANK_PRESETS {
            return Err(PresetBankError::TooManyPresets {
                max: MAX_BANK_PRESETS,
                actual: self.entries.len() + 1,
            });
        }
        let entry = normalize_and_validate_entry(raw_entry, &self.plugin_id)?;
        if self.entries.contains_key(&entry.preset_id) {
            return Err(PresetBankError::DuplicatePresetId {
                index: self.entries.len(),
                preset_id: entry.preset_id,
            });
        }
        self.by_category
            .entry(entry.category.clone())
            .or_default()
            .insert(entry.preset_id.clone());
        for tag in &entry.tags {
            self.by_tag
                .entry(tag.clone())
                .or_default()
                .insert(entry.preset_id.clone());
        }
        self.entries.insert(entry.preset_id.clone(), entry);
        self.content_sha256 = self.compute_payload_sha256();
        Ok(())
    }

    pub fn remove(&mut self, preset_id: &str) -> Result<PresetEntry, PresetBankError> {
        let Some(removed) = self.entries.remove(preset_id) else {
            return Err(PresetBankError::PresetNotFound {
                preset_id: preset_id.to_owned(),
            });
        };
        if let Some(cat_set) = self.by_category.get_mut(&removed.category) {
            cat_set.remove(&removed.preset_id);
            if cat_set.is_empty() {
                self.by_category.remove(&removed.category);
            }
        }
        for tag in &removed.tags {
            if let Some(tag_set) = self.by_tag.get_mut(tag) {
                tag_set.remove(&removed.preset_id);
                if tag_set.is_empty() {
                    self.by_tag.remove(tag);
                }
            }
        }
        self.content_sha256 = self.compute_payload_sha256();
        Ok(removed)
    }

    pub fn filter(&self, query: &PresetFilterQuery) -> Vec<&PresetEntry> {
        let candidate_ids: Option<BTreeSet<&String>> = if let Some(ref cat) = query.category {
            let Some(cat_ids) = self.by_category.get(cat) else {
                return Vec::new();
            };
            let mut set: BTreeSet<&String> = cat_ids.iter().collect();
            for req in &query.required_tags {
                let Some(tag_ids) = self.by_tag.get(req) else {
                    return Vec::new();
                };
                set.retain(|id| tag_ids.contains(*id));
            }
            Some(set)
        } else if !query.required_tags.is_empty() {
            let mut iter = query.required_tags.iter();
            let Some(first) = iter.next() else {
                return Vec::new();
            };
            let Some(first_ids) = self.by_tag.get(first) else {
                return Vec::new();
            };
            let mut set: BTreeSet<&String> = first_ids.iter().collect();
            for req in iter {
                let Some(tag_ids) = self.by_tag.get(req) else {
                    return Vec::new();
                };
                set.retain(|id| tag_ids.contains(*id));
            }
            Some(set)
        } else {
            None
        };

        let mut results = Vec::new();
        match candidate_ids {
            Some(ids) => {
                for id in ids {
                    if let Some(entry) = self.entries.get(id)
                        && query.matches(entry)
                    {
                        results.push(entry);
                    }
                }
            }
            None => {
                for entry in self.entries.values() {
                    if query.matches(entry) {
                        results.push(entry);
                    }
                }
            }
        }
        results
    }

    pub fn to_manifest(&self) -> PresetBankManifest {
        PresetBankManifest {
            schema_version: self.schema_version,
            bank_id: self.bank_id.clone(),
            name: self.name.clone(),
            plugin_id: self.plugin_id.clone(),
            presets: self.entries.values().cloned().collect(),
        }
    }

    pub fn verify_integrity(&self) -> Result<(), PresetBankError> {
        let computed = self.compute_payload_sha256();
        if !constant_time_eq(self.content_sha256.as_bytes(), computed.as_bytes()) {
            return Err(PresetBankError::HashMismatch {
                expected: self.content_sha256.clone(),
                actual: computed,
            });
        }
        Ok(())
    }

    pub fn compute_payload_sha256(&self) -> String {
        let payload = self.encode_payload_json();
        let mut hasher = Sha256::new();
        hasher.update(INTEGRITY_DOMAIN);
        hasher.update(payload.as_bytes());
        hex_encode(&hasher.finalize())
    }

    fn encode_payload_json(&self) -> String {
        let mut out = String::new();
        out.push('{');
        out.push_str("\"bank_id\":");
        write_json_string(&mut out, &self.bank_id);
        out.push_str(",\"name\":");
        write_json_string(&mut out, &self.name);
        out.push_str(",\"plugin_id\":");
        write_json_string(&mut out, &self.plugin_id);
        out.push_str(",\"presets\":[");
        for (idx, entry) in self.entries.values().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            write_preset_entry_json(&mut out, entry);
        }
        out.push_str("],\"schema_version\":");
        out.push_str(&self.schema_version.to_string());
        out.push('}');
        out
    }

    pub fn to_canonical_json(&self) -> String {
        let mut out = String::new();
        out.push('{');
        out.push_str("\"bank_id\":");
        write_json_string(&mut out, &self.bank_id);
        out.push_str(",\"content_sha256\":");
        write_json_string(&mut out, &self.content_sha256);
        out.push_str(",\"name\":");
        write_json_string(&mut out, &self.name);
        out.push_str(",\"plugin_id\":");
        write_json_string(&mut out, &self.plugin_id);
        out.push_str(",\"presets\":[");
        for (idx, entry) in self.entries.values().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            write_preset_entry_json(&mut out, entry);
        }
        out.push_str("],\"schema_version\":");
        out.push_str(&self.schema_version.to_string());
        out.push('}');
        out
    }

    pub fn from_canonical_json(input: &str) -> Result<Self, PresetBankError> {
        if input.len() > MAX_JSON_INPUT_BYTES {
            return Err(PresetBankError::JsonTooLarge {
                max: MAX_JSON_INPUT_BYTES,
                actual: input.len(),
            });
        }
        let mut parser = JsonParser::new(input);
        let root = parser.parse_value(0)?;
        parser.skip_ws();
        if !parser.is_eof() {
            return Err(PresetBankError::JsonSyntax { offset: parser.pos });
        }

        let obj = match root {
            JsonValue::Object(map) => map,
            _ => {
                return Err(PresetBankError::JsonTypeMismatch {
                    field: "root".to_owned(),
                });
            }
        };

        for key in obj.keys() {
            if !matches!(
                key.as_str(),
                "bank_id" | "content_sha256" | "name" | "plugin_id" | "presets" | "schema_version"
            ) {
                return Err(PresetBankError::JsonUnknownField { field: key.clone() });
            }
        }

        let schema_version = take_u32(&obj, "schema_version")?;
        let bank_id = take_string(&obj, "bank_id")?;
        let name = take_string(&obj, "name")?;
        let plugin_id = take_string(&obj, "plugin_id")?;
        let expected_hash = take_string(&obj, "content_sha256")?;
        let presets_val = obj
            .get("presets")
            .ok_or_else(|| PresetBankError::JsonMissingField {
                field: "presets".to_owned(),
            })?;
        let presets_arr = match presets_val {
            JsonValue::Array(items) => items,
            _ => {
                return Err(PresetBankError::JsonTypeMismatch {
                    field: "presets".to_owned(),
                });
            }
        };

        let mut presets = Vec::with_capacity(presets_arr.len());
        for item in presets_arr {
            presets.push(parse_preset_entry(item)?);
        }

        let index = Self::from_manifest(PresetBankManifest {
            schema_version,
            bank_id,
            name,
            plugin_id,
            presets,
        })?;

        if !constant_time_eq(expected_hash.as_bytes(), index.content_sha256.as_bytes()) {
            return Err(PresetBankError::HashMismatch {
                expected: expected_hash,
                actual: index.content_sha256,
            });
        }

        Ok(index)
    }
}

fn validate_identifier(value: &str, empty_err: PresetBankError) -> Result<(), PresetBankError> {
    if value.trim().is_empty() {
        return Err(empty_err);
    }
    for ch in value.chars() {
        let valid = ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-';
        if !valid {
            return Err(PresetBankError::InvalidIdentifierChar);
        }
    }
    Ok(())
}

fn normalize_and_validate_entry(
    mut entry: PresetEntry,
    bank_plugin_id: &str,
) -> Result<PresetEntry, PresetBankError> {
    validate_identifier(&entry.preset_id, PresetBankError::EmptyPresetId)?;
    if entry.name.trim().is_empty() {
        return Err(PresetBankError::EmptyPresetName);
    }
    validate_identifier(&entry.plugin_id, PresetBankError::EmptyPluginId)?;
    if entry.plugin_id != bank_plugin_id {
        return Err(PresetBankError::PluginIdMismatch);
    }
    if entry.category.trim().is_empty() {
        return Err(PresetBankError::EmptyCategory);
    }
    if entry.tags.len() > MAX_PRESET_TAGS {
        return Err(PresetBankError::TooManyTags {
            max: MAX_PRESET_TAGS,
            actual: entry.tags.len(),
        });
    }
    let mut normalized_tags = BTreeSet::new();
    for tag in entry.tags {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            return Err(PresetBankError::EmptyTag);
        }
        normalized_tags.insert(trimmed.to_owned());
    }
    entry.tags = normalized_tags;

    if entry.params.len() > MAX_PRESET_PARAMS {
        return Err(PresetBankError::TooManyParams {
            max: MAX_PRESET_PARAMS,
            actual: entry.params.len(),
        });
    }
    let mut normalized_params = BTreeMap::new();
    for (key, value) in entry.params {
        if key.trim().is_empty() {
            return Err(PresetBankError::EmptyParamKey);
        }
        if !value.is_finite() {
            return Err(PresetBankError::InvalidParamValue { key });
        }
        let canonical = if value == 0.0 { 0.0 } else { value };
        normalized_params.insert(key, canonical);
    }
    entry.params = normalized_params;
    entry.category = entry.category.trim().to_owned();
    entry.name = entry.name.trim().to_owned();
    entry.author = entry.author.trim().to_owned();
    Ok(entry)
}

fn write_preset_entry_json(out: &mut String, entry: &PresetEntry) {
    out.push('{');
    out.push_str("\"author\":");
    write_json_string(out, &entry.author);
    out.push_str(",\"category\":");
    write_json_string(out, &entry.category);
    out.push_str(",\"favorite\":");
    out.push_str(if entry.favorite { "true" } else { "false" });
    out.push_str(",\"name\":");
    write_json_string(out, &entry.name);
    out.push_str(",\"params\":{");
    for (idx, (key, value)) in entry.params.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_json_string(out, key);
        out.push(':');
        write_canonical_f64(out, *value);
    }
    out.push_str("},\"plugin_id\":");
    write_json_string(out, &entry.plugin_id);
    out.push_str(",\"preset_id\":");
    write_json_string(out, &entry.preset_id);
    out.push_str(",\"tags\":[");
    for (idx, tag) in entry.tags.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_json_string(out, tag);
    }
    out.push_str("]}");
}

fn write_canonical_f64(out: &mut String, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    out.push_str(&normalized.to_string());
}

fn write_json_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn parse_preset_entry(val: &JsonValue) -> Result<PresetEntry, PresetBankError> {
    let obj = match val {
        JsonValue::Object(map) => map,
        _ => {
            return Err(PresetBankError::JsonTypeMismatch {
                field: "presets[]".to_owned(),
            });
        }
    };
    for key in obj.keys() {
        if !matches!(
            key.as_str(),
            "author"
                | "category"
                | "favorite"
                | "name"
                | "params"
                | "plugin_id"
                | "preset_id"
                | "tags"
        ) {
            return Err(PresetBankError::JsonUnknownField { field: key.clone() });
        }
    }
    let preset_id = take_string(obj, "preset_id")?;
    let name = take_string(obj, "name")?;
    let plugin_id = take_string(obj, "plugin_id")?;
    let category = take_string(obj, "category")?;
    let author = take_string(obj, "author")?;
    let favorite = take_bool(obj, "favorite")?;

    let tags_val = obj
        .get("tags")
        .ok_or_else(|| PresetBankError::JsonMissingField {
            field: "tags".to_owned(),
        })?;
    let tags_arr = match tags_val {
        JsonValue::Array(items) => items,
        _ => {
            return Err(PresetBankError::JsonTypeMismatch {
                field: "tags".to_owned(),
            });
        }
    };
    let mut tags = BTreeSet::new();
    for item in tags_arr {
        match item {
            JsonValue::String(s) => {
                tags.insert(s.clone());
            }
            _ => {
                return Err(PresetBankError::JsonTypeMismatch {
                    field: "tags[]".to_owned(),
                });
            }
        }
    }

    let params_val = obj
        .get("params")
        .ok_or_else(|| PresetBankError::JsonMissingField {
            field: "params".to_owned(),
        })?;
    let params_obj = match params_val {
        JsonValue::Object(map) => map,
        _ => {
            return Err(PresetBankError::JsonTypeMismatch {
                field: "params".to_owned(),
            });
        }
    };
    let mut params = BTreeMap::new();
    for (k, v) in params_obj {
        match v {
            JsonValue::Number(raw) => {
                let parsed = raw
                    .parse::<f64>()
                    .map_err(|_| PresetBankError::InvalidParamValue { key: k.clone() })?;
                if !parsed.is_finite() {
                    return Err(PresetBankError::InvalidParamValue { key: k.clone() });
                }
                params.insert(k.clone(), if parsed == 0.0 { 0.0 } else { parsed });
            }
            _ => {
                return Err(PresetBankError::JsonTypeMismatch {
                    field: format!("params.{k}"),
                });
            }
        }
    }

    Ok(PresetEntry {
        preset_id,
        name,
        plugin_id,
        category,
        author,
        tags,
        favorite,
        params,
    })
}

fn take_string(obj: &BTreeMap<String, JsonValue>, field: &str) -> Result<String, PresetBankError> {
    let val = obj
        .get(field)
        .ok_or_else(|| PresetBankError::JsonMissingField {
            field: field.to_owned(),
        })?;
    match val {
        JsonValue::String(s) => Ok(s.clone()),
        _ => Err(PresetBankError::JsonTypeMismatch {
            field: field.to_owned(),
        }),
    }
}

fn take_bool(obj: &BTreeMap<String, JsonValue>, field: &str) -> Result<bool, PresetBankError> {
    let val = obj
        .get(field)
        .ok_or_else(|| PresetBankError::JsonMissingField {
            field: field.to_owned(),
        })?;
    match val {
        JsonValue::Bool(b) => Ok(*b),
        _ => Err(PresetBankError::JsonTypeMismatch {
            field: field.to_owned(),
        }),
    }
}

fn take_u32(obj: &BTreeMap<String, JsonValue>, field: &str) -> Result<u32, PresetBankError> {
    let val = obj
        .get(field)
        .ok_or_else(|| PresetBankError::JsonMissingField {
            field: field.to_owned(),
        })?;
    match val {
        JsonValue::Number(raw) => {
            raw.parse::<u32>()
                .map_err(|_| PresetBankError::JsonTypeMismatch {
                    field: field.to_owned(),
                })
        }
        _ => Err(PresetBankError::JsonTypeMismatch {
            field: field.to_owned(),
        }),
    }
}

enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let byte = self.bytes.get(self.pos).copied()?;
        self.pos += 1;
        Some(byte)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, PresetBankError> {
        if depth > MAX_JSON_DEPTH {
            return Err(PresetBankError::JsonTooDeep {
                max: MAX_JSON_DEPTH,
            });
        }
        self.skip_ws();
        let Some(b) = self.peek() else {
            return Err(PresetBankError::JsonSyntax { offset: self.pos });
        };
        match b {
            b'"' => self.parse_string().map(JsonValue::String),
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b't' => self.parse_literal(b"true", JsonValue::Bool(true)),
            b'f' => self.parse_literal(b"false", JsonValue::Bool(false)),
            b'n' => self.parse_literal(b"null", JsonValue::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(PresetBankError::JsonSyntax { offset: self.pos }),
        }
    }

    fn parse_literal(
        &mut self,
        expected: &[u8],
        value: JsonValue,
    ) -> Result<JsonValue, PresetBankError> {
        let start = self.pos;
        if self.bytes.get(start..start + expected.len()) == Some(expected) {
            self.pos += expected.len();
            Ok(value)
        } else {
            Err(PresetBankError::JsonSyntax { offset: start })
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, PresetBankError> {
        self.bump();
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.bump();
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(PresetBankError::JsonSyntax { offset: self.pos });
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.bump() != Some(b':') {
                return Err(PresetBankError::JsonSyntax { offset: self.pos });
            }
            let value = self.parse_value(depth)?;
            if map.contains_key(&key) {
                return Err(PresetBankError::JsonDuplicateField { field: key });
            }
            map.insert(key, value);
            self.skip_ws();
            match self.bump() {
                Some(b',') => continue,
                Some(b'}') => return Ok(JsonValue::Object(map)),
                _ => return Err(PresetBankError::JsonSyntax { offset: self.pos }),
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, PresetBankError> {
        self.bump();
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.bump();
            return Ok(JsonValue::Array(items));
        }
        loop {
            let value = self.parse_value(depth)?;
            items.push(value);
            self.skip_ws();
            match self.bump() {
                Some(b',') => continue,
                Some(b']') => return Ok(JsonValue::Array(items)),
                _ => return Err(PresetBankError::JsonSyntax { offset: self.pos }),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, PresetBankError> {
        let start_quote = self.pos;
        if self.bump() != Some(b'"') {
            return Err(PresetBankError::JsonSyntax {
                offset: start_quote,
            });
        }
        let mut out = String::new();
        while let Some(b) = self.peek() {
            match b {
                b'"' => {
                    self.bump();
                    return Ok(out);
                }
                b'\\' => {
                    self.bump();
                    let Some(esc) = self.bump() else {
                        return Err(PresetBankError::JsonSyntax { offset: self.pos });
                    };
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.bump() != Some(b'\\') || self.bump() != Some(b'u') {
                                    return Err(PresetBankError::JsonSyntax { offset: self.pos });
                                }
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(PresetBankError::JsonSyntax { offset: self.pos });
                                }
                                let combined = 0x10000
                                    + (((u32::from(code) - 0xD800) << 10)
                                        | (u32::from(low) - 0xDC00));
                                let ch = char::from_u32(combined)
                                    .ok_or(PresetBankError::JsonSyntax { offset: self.pos })?;
                                out.push(ch);
                            } else if (0xDC00..=0xDFFF).contains(&code) {
                                return Err(PresetBankError::JsonSyntax { offset: self.pos });
                            } else {
                                let ch = char::from_u32(u32::from(code))
                                    .ok_or(PresetBankError::JsonSyntax { offset: self.pos })?;
                                out.push(ch);
                            }
                        }
                        _ => return Err(PresetBankError::JsonSyntax { offset: self.pos }),
                    }
                }
                0x00..=0x1f => return Err(PresetBankError::JsonSyntax { offset: self.pos }),
                _ => {
                    let rest = std::str::from_utf8(&self.bytes[self.pos..])
                        .map_err(|_| PresetBankError::JsonSyntax { offset: self.pos })?;
                    let Some(ch) = rest.chars().next() else {
                        return Err(PresetBankError::JsonSyntax { offset: self.pos });
                    };
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        Err(PresetBankError::JsonSyntax { offset: self.pos })
    }

    fn parse_hex4(&mut self) -> Result<u16, PresetBankError> {
        let start = self.pos;
        let slice = self
            .bytes
            .get(start..start + 4)
            .ok_or(PresetBankError::JsonSyntax { offset: start })?;
        let text = std::str::from_utf8(slice)
            .map_err(|_| PresetBankError::JsonSyntax { offset: start })?;
        let value = u16::from_str_radix(text, 16)
            .map_err(|_| PresetBankError::JsonSyntax { offset: start })?;
        self.pos += 4;
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<JsonValue, PresetBankError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.bump();
        }
        match self.peek() {
            Some(b'0') => {
                self.bump();
            }
            Some(b'1'..=b'9') => {
                self.bump();
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.bump();
                }
            }
            _ => return Err(PresetBankError::JsonSyntax { offset: self.pos }),
        }
        if self.peek() == Some(b'.') {
            self.bump();
            let mut has_digit = false;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                has_digit = true;
                self.bump();
            }
            if !has_digit {
                return Err(PresetBankError::JsonSyntax { offset: self.pos });
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.bump();
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.bump();
            }
            let mut has_digit = false;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                has_digit = true;
                self.bump();
            }
            if !has_digit {
                return Err(PresetBankError::JsonSyntax { offset: self.pos });
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| PresetBankError::JsonSyntax { offset: start })?;
        Ok(JsonValue::Number(text.to_owned()))
    }
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

struct Sha256 {
    state: [u32; 8],
    buffer: [u8; 64],
    buffer_len: usize,
    total_len: u64,
}

impl Sha256 {
    fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buffer: [0u8; 64],
            buffer_len: 0,
            total_len: 0,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len += data.len() as u64;
        while !data.is_empty() {
            let take = (64 - self.buffer_len).min(data.len());
            self.buffer[self.buffer_len..self.buffer_len + take].copy_from_slice(&data[..take]);
            self.buffer_len += take;
            data = &data[take..];
            if self.buffer_len == 64 {
                let block = self.buffer;
                self.compress(&block);
                self.buffer_len = 0;
            }
        }
    }

    fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buffer[self.buffer_len] = 0x80;
        self.buffer_len += 1;
        if self.buffer_len > 56 {
            for b in &mut self.buffer[self.buffer_len..64] {
                *b = 0;
            }
            let block = self.buffer;
            self.compress(&block);
            self.buffer_len = 0;
        }
        for b in &mut self.buffer[self.buffer_len..56] {
            *b = 0;
        }
        self.buffer[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buffer;
        self.compress(&block);

        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let start = i * 4;
            *word = u32::from_be_bytes([
                block[start],
                block[start + 1],
                block[start + 2],
                block[start + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
}

#[cfg(test)]
mod tests;
