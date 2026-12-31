#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_PARAMS_PER_SNAPSHOT: usize = 256;
const MAX_SLOTS_PER_BANK: usize = 8;
const MAX_ROLLBACK_HISTORY: usize = 64;
const MAX_ID_LEN: usize = 128;
const MAX_NAME_LEN: usize = 128;
const SNAPSHOT_SCHEMA_VERSION: u32 = 1;
const DEFAULT_FLOAT_EPSILON: f64 = 1e-6;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const ENCODE_HEADER: &str = "UBDAW_PARAM_SNAP_V1";

pub fn max_params_per_snapshot() -> usize {
    MAX_PARAMS_PER_SNAPSHOT
}

pub fn max_slots_per_bank() -> usize {
    MAX_SLOTS_PER_BANK
}

pub fn max_rollback_history() -> usize {
    MAX_ROLLBACK_HISTORY
}

pub fn snapshot_schema_version() -> u32 {
    SNAPSHOT_SCHEMA_VERSION
}

pub fn default_float_epsilon() -> f64 {
    DEFAULT_FLOAT_EPSILON
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParamSnapshotError {
    InvalidSchemaVersion {
        version: u32,
    },
    EmptyField {
        field: &'static str,
    },
    FieldTooLong {
        field: &'static str,
        len: usize,
        max: usize,
    },
    TooManyParams {
        count: usize,
        max: usize,
    },
    DuplicateParamId {
        param_id: String,
    },
    NonFiniteValue {
        param_id: String,
    },
    OutOfRangeValue {
        param_id: String,
    },
    InvalidEpsilon,
    PluginMismatch {
        expected: String,
        actual: String,
    },
    SlotNotFound {
        slot: String,
    },
    BankFull {
        max: usize,
    },
    EmptyHistory,
    SnapshotMismatch,
    ParseError {
        detail: String,
    },
}

impl fmt::Display for ParamSnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSchemaVersion { version } => {
                write!(f, "不支持的快照架构版本：{}", version)
            }
            Self::EmptyField { field } => {
                write!(f, "必填字段不能为空：{}", field)
            }
            Self::FieldTooLong { field, len, max } => {
                write!(
                    f,
                    "字段长度超出上限：{}（当前 {}，上限 {}）",
                    field, len, max
                )
            }
            Self::TooManyParams { count, max } => {
                write!(f, "参数数量超出上限：当前 {}，上限 {}", count, max)
            }
            Self::DuplicateParamId { param_id } => {
                write!(f, "存在重复的参数标识：{}", param_id)
            }
            Self::NonFiniteValue { param_id } => {
                write!(f, "参数值为非有限浮点数：{}", param_id)
            }
            Self::OutOfRangeValue { param_id } => {
                write!(f, "归一化参数值超出有效范围：{}", param_id)
            }
            Self::InvalidEpsilon => {
                write!(f, "浮点比对容差必须为非负有限数值")
            }
            Self::PluginMismatch { expected, actual } => {
                write!(f, "插件标识不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::SlotNotFound { slot } => {
                write!(f, "未找到指定的快照槽位：{}", slot)
            }
            Self::BankFull { max } => {
                write!(f, "命名快照槽位已达上限：{}", max)
            }
            Self::EmptyHistory => {
                write!(f, "回退历史为空，无法执行一键回退")
            }
            Self::SnapshotMismatch => {
                write!(f, "当前快照与回退计划对应的插件不匹配")
            }
            Self::ParseError { detail } => {
                write!(f, "快照数据解析失败：{}", detail)
            }
        }
    }
}

impl Error for ParamSnapshotError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AbSlot {
    A,
    B,
}

impl AbSlot {
    pub fn opposite(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::A => "槽位甲",
            Self::B => "槽位乙",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ParamValue {
    Normalized(f64),
    Boolean(bool),
    Stepped(i64),
    Text(String),
}

impl ParamValue {
    pub fn kind_name_zh(&self) -> &'static str {
        match self {
            Self::Normalized(_) => "归一化浮点",
            Self::Boolean(_) => "布尔开关",
            Self::Stepped(_) => "离散步进",
            Self::Text(_) => "文本值",
        }
    }

    pub fn is_same_kind(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Self::Normalized(_), Self::Normalized(_))
                | (Self::Boolean(_), Self::Boolean(_))
                | (Self::Stepped(_), Self::Stepped(_))
                | (Self::Text(_), Self::Text(_))
        )
    }

    pub fn validate(&self, param_id: &str) -> Result<(), ParamSnapshotError> {
        match self {
            Self::Normalized(val) => {
                if !val.is_finite() {
                    return Err(ParamSnapshotError::NonFiniteValue {
                        param_id: param_id.to_owned(),
                    });
                }
                if !(*val >= 0.0 && *val <= 1.0) {
                    return Err(ParamSnapshotError::OutOfRangeValue {
                        param_id: param_id.to_owned(),
                    });
                }
                Ok(())
            }
            Self::Boolean(_) | Self::Stepped(_) => Ok(()),
            Self::Text(text) => {
                if text.len() > MAX_NAME_LEN {
                    return Err(ParamSnapshotError::FieldTooLong {
                        field: "参数文本值",
                        len: text.len(),
                        max: MAX_NAME_LEN,
                    });
                }
                Ok(())
            }
        }
    }

    pub fn approx_eq(&self, other: &Self, epsilon: f64) -> bool {
        match (self, other) {
            (Self::Normalized(a), Self::Normalized(b)) => (a - b).abs() <= epsilon,
            (Self::Boolean(a), Self::Boolean(b)) => a == b,
            (Self::Stepped(a), Self::Stepped(b)) => a == b,
            (Self::Text(a), Self::Text(b)) => a == b,
            _ => false,
        }
    }

    pub fn numeric_delta(&self, other: &Self) -> Option<f64> {
        match (self, other) {
            (Self::Normalized(a), Self::Normalized(b)) => Some(b - a),
            (Self::Stepped(a), Self::Stepped(b)) => Some((*b as f64) - (*a as f64)),
            _ => None,
        }
    }

    fn canonicalize(self) -> Self {
        match self {
            Self::Normalized(val) => {
                let normalized = if val == 0.0 { 0.0 } else { val };
                Self::Normalized(normalized)
            }
            other => other,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParamEntry {
    pub param_id: String,
    pub display_name: String,
    pub value: ParamValue,
    pub locked: bool,
}

impl ParamEntry {
    pub fn new(
        param_id: impl Into<String>,
        display_name: impl Into<String>,
        value: ParamValue,
        locked: bool,
    ) -> Result<Self, ParamSnapshotError> {
        let param_id = param_id.into();
        let display_name = display_name.into();
        validate_field_non_empty(&param_id, "参数标识", MAX_ID_LEN)?;
        validate_field_non_empty(&display_name, "参数名称", MAX_NAME_LEN)?;
        let value = value.canonicalize();
        value.validate(&param_id)?;
        Ok(Self {
            param_id,
            display_name,
            value,
            locked,
        })
    }

    pub fn validate(&self) -> Result<(), ParamSnapshotError> {
        validate_field_non_empty(&self.param_id, "参数标识", MAX_ID_LEN)?;
        validate_field_non_empty(&self.display_name, "参数名称", MAX_NAME_LEN)?;
        self.value.validate(&self.param_id)?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParamSnapshot {
    pub schema_version: u32,
    pub plugin_id: String,
    pub plugin_version: String,
    pub snapshot_id: String,
    pub label: String,
    pub captured_at_unix_s: u64,
    pub params: BTreeMap<String, ParamEntry>,
}

impl ParamSnapshot {
    pub fn new(
        plugin_id: impl Into<String>,
        plugin_version: impl Into<String>,
        snapshot_id: impl Into<String>,
        label: impl Into<String>,
        captured_at_unix_s: u64,
    ) -> Result<Self, ParamSnapshotError> {
        let plugin_id = plugin_id.into();
        let plugin_version = plugin_version.into();
        let snapshot_id = snapshot_id.into();
        let label = label.into();
        validate_field_non_empty(&plugin_id, "插件标识", MAX_ID_LEN)?;
        validate_field_non_empty(&plugin_version, "插件版本", MAX_ID_LEN)?;
        validate_field_non_empty(&snapshot_id, "快照标识", MAX_ID_LEN)?;
        validate_field_non_empty(&label, "快照标签", MAX_NAME_LEN)?;
        Ok(Self {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            plugin_id,
            plugin_version,
            snapshot_id,
            label,
            captured_at_unix_s,
            params: BTreeMap::new(),
        })
    }

    pub fn insert_param(&mut self, entry: ParamEntry) -> Result<(), ParamSnapshotError> {
        entry.validate()?;
        if self.params.contains_key(&entry.param_id) {
            return Err(ParamSnapshotError::DuplicateParamId {
                param_id: entry.param_id,
            });
        }
        if self.params.len() >= MAX_PARAMS_PER_SNAPSHOT {
            return Err(ParamSnapshotError::TooManyParams {
                count: self.params.len() + 1,
                max: MAX_PARAMS_PER_SNAPSHOT,
            });
        }
        let key = entry.param_id.clone();
        self.params.insert(key, entry);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), ParamSnapshotError> {
        if self.schema_version != SNAPSHOT_SCHEMA_VERSION {
            return Err(ParamSnapshotError::InvalidSchemaVersion {
                version: self.schema_version,
            });
        }
        validate_field_non_empty(&self.plugin_id, "插件标识", MAX_ID_LEN)?;
        validate_field_non_empty(&self.plugin_version, "插件版本", MAX_ID_LEN)?;
        validate_field_non_empty(&self.snapshot_id, "快照标识", MAX_ID_LEN)?;
        validate_field_non_empty(&self.label, "快照标签", MAX_NAME_LEN)?;
        if self.params.len() > MAX_PARAMS_PER_SNAPSHOT {
            return Err(ParamSnapshotError::TooManyParams {
                count: self.params.len(),
                max: MAX_PARAMS_PER_SNAPSHOT,
            });
        }
        for (key, entry) in &self.params {
            entry.validate()?;
            if key != &entry.param_id {
                return Err(ParamSnapshotError::DuplicateParamId {
                    param_id: entry.param_id.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update(hash, &self.schema_version.to_le_bytes());
        hash = fnv1a_update_str(hash, &self.plugin_id);
        hash = fnv1a_update_str(hash, &self.plugin_version);
        hash = fnv1a_update(hash, &(self.params.len() as u64).to_le_bytes());
        for entry in self.params.values() {
            hash = fnv1a_update_str(hash, &entry.param_id);
            hash = fnv1a_update_str(hash, &entry.display_name);
            hash = fnv1a_update(hash, &[u8::from(entry.locked)]);
            match &entry.value {
                ParamValue::Normalized(val) => {
                    let clean = if *val == 0.0 { 0.0_f64 } else { *val };
                    hash = fnv1a_update(hash, &[1]);
                    hash = fnv1a_update(hash, &clean.to_bits().to_le_bytes());
                }
                ParamValue::Boolean(flag) => {
                    hash = fnv1a_update(hash, &[2, u8::from(*flag)]);
                }
                ParamValue::Stepped(num) => {
                    hash = fnv1a_update(hash, &[3]);
                    hash = fnv1a_update(hash, &num.to_le_bytes());
                }
                ParamValue::Text(text) => {
                    hash = fnv1a_update(hash, &[4]);
                    hash = fnv1a_update_str(hash, text);
                }
            }
        }
        hash
    }

    pub fn fingerprint_hex(&self) -> String {
        format!("{:016x}", self.fingerprint_fnv1a64())
    }

    pub fn encode_canonical(&self) -> Result<String, ParamSnapshotError> {
        self.validate()?;
        let mut out = String::new();
        out.push_str(ENCODE_HEADER);
        out.push('\n');
        out.push_str(&format!("schema_version={}\n", self.schema_version));
        out.push_str(&format!("plugin_id={}\n", hex_encode_str(&self.plugin_id)));
        out.push_str(&format!(
            "plugin_version={}\n",
            hex_encode_str(&self.plugin_version)
        ));
        out.push_str(&format!(
            "snapshot_id={}\n",
            hex_encode_str(&self.snapshot_id)
        ));
        out.push_str(&format!("label={}\n", hex_encode_str(&self.label)));
        out.push_str(&format!("captured_at={}\n", self.captured_at_unix_s));
        out.push_str(&format!("param_count={}\n", self.params.len()));
        for entry in self.params.values() {
            let (kind_tag, val_enc) = match &entry.value {
                ParamValue::Normalized(v) => {
                    let clean = if *v == 0.0 { 0.0_f64 } else { *v };
                    ("N", format!("{:016x}", clean.to_bits()))
                }
                ParamValue::Boolean(b) => ("B", if *b { "1".to_owned() } else { "0".to_owned() }),
                ParamValue::Stepped(i) => ("I", format!("{}", i)),
                ParamValue::Text(t) => ("T", hex_encode_str(t)),
            };
            out.push_str(&format!(
                "param={}|{}|{}|{}|{}\n",
                hex_encode_str(&entry.param_id),
                hex_encode_str(&entry.display_name),
                u8::from(entry.locked),
                kind_tag,
                val_enc
            ));
        }
        out.push_str(&format!("fingerprint={}\n", self.fingerprint_hex()));
        Ok(out)
    }

    pub fn decode_canonical(input: &str) -> Result<Self, ParamSnapshotError> {
        let mut lines = input.lines();
        let header = lines.next().ok_or_else(|| ParamSnapshotError::ParseError {
            detail: "缺少文件头标记".to_owned(),
        })?;
        if header != ENCODE_HEADER {
            return Err(ParamSnapshotError::ParseError {
                detail: "文件头标记不匹配".to_owned(),
            });
        }
        let mut schema_version: Option<u32> = None;
        let mut plugin_id: Option<String> = None;
        let mut plugin_version: Option<String> = None;
        let mut snapshot_id: Option<String> = None;
        let mut label: Option<String> = None;
        let mut captured_at: Option<u64> = None;
        let mut declared_count: Option<usize> = None;
        let mut declared_fp: Option<String> = None;
        let mut params = BTreeMap::new();

        for line in lines {
            if line.is_empty() {
                continue;
            }
            let (key, raw_val) =
                line.split_once('=')
                    .ok_or_else(|| ParamSnapshotError::ParseError {
                        detail: "键值对格式无效".to_owned(),
                    })?;
            match key {
                "schema_version" => {
                    let parsed =
                        raw_val
                            .parse::<u32>()
                            .map_err(|_| ParamSnapshotError::ParseError {
                                detail: "架构版本字段不是有效整数".to_owned(),
                            })?;
                    schema_version = Some(parsed);
                }
                "plugin_id" => plugin_id = Some(hex_decode_str(raw_val)?),
                "plugin_version" => plugin_version = Some(hex_decode_str(raw_val)?),
                "snapshot_id" => snapshot_id = Some(hex_decode_str(raw_val)?),
                "label" => label = Some(hex_decode_str(raw_val)?),
                "captured_at" => {
                    let parsed =
                        raw_val
                            .parse::<u64>()
                            .map_err(|_| ParamSnapshotError::ParseError {
                                detail: "时间戳字段不是有效整数".to_owned(),
                            })?;
                    captured_at = Some(parsed);
                }
                "param_count" => {
                    let parsed =
                        raw_val
                            .parse::<usize>()
                            .map_err(|_| ParamSnapshotError::ParseError {
                                detail: "参数计数字段不是有效整数".to_owned(),
                            })?;
                    declared_count = Some(parsed);
                }
                "fingerprint" => declared_fp = Some(raw_val.to_owned()),
                "param" => {
                    let parts: Vec<&str> = raw_val.split('|').collect();
                    if parts.len() != 5 {
                        return Err(ParamSnapshotError::ParseError {
                            detail: "参数记录列数不正确".to_owned(),
                        });
                    }
                    let pid = hex_decode_str(parts[0])?;
                    let pname = hex_decode_str(parts[1])?;
                    let locked = match parts[2] {
                        "0" => false,
                        "1" => true,
                        _ => {
                            return Err(ParamSnapshotError::ParseError {
                                detail: "参数锁定标志无效".to_owned(),
                            });
                        }
                    };
                    let value = match parts[3] {
                        "N" => {
                            let bits = u64::from_str_radix(parts[4], 16).map_err(|_| {
                                ParamSnapshotError::ParseError {
                                    detail: "浮点参数位模式无效".to_owned(),
                                }
                            })?;
                            ParamValue::Normalized(f64::from_bits(bits))
                        }
                        "B" => match parts[4] {
                            "0" => ParamValue::Boolean(false),
                            "1" => ParamValue::Boolean(true),
                            _ => {
                                return Err(ParamSnapshotError::ParseError {
                                    detail: "布尔参数取值无效".to_owned(),
                                });
                            }
                        },
                        "I" => {
                            let num = parts[4].parse::<i64>().map_err(|_| {
                                ParamSnapshotError::ParseError {
                                    detail: "离散参数取值无效".to_owned(),
                                }
                            })?;
                            ParamValue::Stepped(num)
                        }
                        "T" => ParamValue::Text(hex_decode_str(parts[4])?),
                        _ => {
                            return Err(ParamSnapshotError::ParseError {
                                detail: "未知的参数值类型标记".to_owned(),
                            });
                        }
                    };
                    let entry = ParamEntry::new(pid, pname, value, locked)?;
                    if params.contains_key(&entry.param_id) {
                        return Err(ParamSnapshotError::DuplicateParamId {
                            param_id: entry.param_id,
                        });
                    }
                    if params.len() >= MAX_PARAMS_PER_SNAPSHOT {
                        return Err(ParamSnapshotError::TooManyParams {
                            count: params.len() + 1,
                            max: MAX_PARAMS_PER_SNAPSHOT,
                        });
                    }
                    params.insert(entry.param_id.clone(), entry);
                }
                _ => {
                    return Err(ParamSnapshotError::ParseError {
                        detail: "存在未识别的快照字段".to_owned(),
                    });
                }
            }
        }

        let version = schema_version.ok_or_else(|| ParamSnapshotError::ParseError {
            detail: "缺少架构版本字段".to_owned(),
        })?;
        if version != SNAPSHOT_SCHEMA_VERSION {
            return Err(ParamSnapshotError::InvalidSchemaVersion { version });
        }
        let snapshot = Self {
            schema_version: version,
            plugin_id: plugin_id.ok_or_else(|| ParamSnapshotError::ParseError {
                detail: "缺少插件标识字段".to_owned(),
            })?,
            plugin_version: plugin_version.ok_or_else(|| ParamSnapshotError::ParseError {
                detail: "缺少插件版本字段".to_owned(),
            })?,
            snapshot_id: snapshot_id.ok_or_else(|| ParamSnapshotError::ParseError {
                detail: "缺少快照标识字段".to_owned(),
            })?,
            label: label.ok_or_else(|| ParamSnapshotError::ParseError {
                detail: "缺少快照标签字段".to_owned(),
            })?,
            captured_at_unix_s: captured_at.ok_or_else(|| ParamSnapshotError::ParseError {
                detail: "缺少捕获时间戳字段".to_owned(),
            })?,
            params,
        };
        snapshot.validate()?;
        if let Some(count) = declared_count
            && count != snapshot.params.len()
        {
            return Err(ParamSnapshotError::ParseError {
                detail: "参数计数与实际记录不一致".to_owned(),
            });
        }
        let expected_fp = declared_fp.ok_or_else(|| ParamSnapshotError::ParseError {
            detail: "缺少指纹校验字段".to_owned(),
        })?;
        if expected_fp != snapshot.fingerprint_hex() {
            return Err(ParamSnapshotError::ParseError {
                detail: "快照指纹校验不一致".to_owned(),
            });
        }
        Ok(snapshot)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamChangeKind {
    Added,
    Removed,
    Modified,
    TypeMismatch,
    Unchanged,
}

impl ParamChangeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Added => "新增",
            Self::Removed => "移除",
            Self::Modified => "变更",
            Self::TypeMismatch => "类型不匹配",
            Self::Unchanged => "未变更",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParamDiffEntry {
    pub param_id: String,
    pub display_name: String,
    pub kind: ParamChangeKind,
    pub before: Option<ParamValue>,
    pub after: Option<ParamValue>,
    pub numeric_delta: Option<f64>,
    pub locked_in_source: bool,
    pub locked_in_target: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SnapshotDiffReport {
    pub plugin_id: String,
    pub source_id: String,
    pub target_id: String,
    pub source_fingerprint: String,
    pub target_fingerprint: String,
    pub epsilon: f64,
    pub entries: Vec<ParamDiffEntry>,
    pub added_count: usize,
    pub removed_count: usize,
    pub modified_count: usize,
    pub type_mismatch_count: usize,
    pub unchanged_count: usize,
}

impl SnapshotDiffReport {
    pub fn is_identical(&self) -> bool {
        self.added_count == 0
            && self.removed_count == 0
            && self.modified_count == 0
            && self.type_mismatch_count == 0
    }

    pub fn changed_entries(&self) -> Vec<&ParamDiffEntry> {
        self.entries
            .iter()
            .filter(|e| e.kind != ParamChangeKind::Unchanged)
            .collect()
    }

    pub fn summary_zh(&self) -> String {
        if self.is_identical() {
            return format!("快照参数完全一致（共 {} 项未变更）", self.unchanged_count);
        }
        format!(
            "快照差异汇总：新增 {} 项、移除 {} 项、变更 {} 项、类型不匹配 {} 项、未变更 {} 项",
            self.added_count,
            self.removed_count,
            self.modified_count,
            self.type_mismatch_count,
            self.unchanged_count
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiffOptions {
    pub epsilon: f64,
    pub include_unchanged: bool,
    pub ignore_locked: bool,
}

impl Default for DiffOptions {
    fn default() -> Self {
        Self {
            epsilon: DEFAULT_FLOAT_EPSILON,
            include_unchanged: false,
            ignore_locked: false,
        }
    }
}

pub fn diff_snapshots(
    source: &ParamSnapshot,
    target: &ParamSnapshot,
    options: &DiffOptions,
) -> Result<SnapshotDiffReport, ParamSnapshotError> {
    source.validate()?;
    target.validate()?;
    if !options.epsilon.is_finite() || options.epsilon < 0.0 {
        return Err(ParamSnapshotError::InvalidEpsilon);
    }
    if source.plugin_id != target.plugin_id {
        return Err(ParamSnapshotError::PluginMismatch {
            expected: source.plugin_id.clone(),
            actual: target.plugin_id.clone(),
        });
    }

    let mut all_ids = BTreeSet::new();
    for key in source.params.keys() {
        all_ids.insert(key.clone());
    }
    for key in target.params.keys() {
        all_ids.insert(key.clone());
    }

    let mut entries = Vec::new();
    let mut added_count = 0usize;
    let mut removed_count = 0usize;
    let mut modified_count = 0usize;
    let mut type_mismatch_count = 0usize;
    let mut unchanged_count = 0usize;

    for param_id in all_ids {
        let src = source.params.get(&param_id);
        let dst = target.params.get(&param_id);
        if options.ignore_locked && (src.is_some_and(|e| e.locked) || dst.is_some_and(|e| e.locked))
        {
            continue;
        }
        let entry = match (src, dst) {
            (None, Some(after)) => {
                added_count += 1;
                ParamDiffEntry {
                    param_id,
                    display_name: after.display_name.clone(),
                    kind: ParamChangeKind::Added,
                    before: None,
                    after: Some(after.value.clone()),
                    numeric_delta: None,
                    locked_in_source: false,
                    locked_in_target: after.locked,
                }
            }
            (Some(before), None) => {
                removed_count += 1;
                ParamDiffEntry {
                    param_id,
                    display_name: before.display_name.clone(),
                    kind: ParamChangeKind::Removed,
                    before: Some(before.value.clone()),
                    after: None,
                    numeric_delta: None,
                    locked_in_source: before.locked,
                    locked_in_target: false,
                }
            }
            (Some(before), Some(after)) => {
                if !before.value.is_same_kind(&after.value) {
                    type_mismatch_count += 1;
                    ParamDiffEntry {
                        param_id,
                        display_name: after.display_name.clone(),
                        kind: ParamChangeKind::TypeMismatch,
                        before: Some(before.value.clone()),
                        after: Some(after.value.clone()),
                        numeric_delta: None,
                        locked_in_source: before.locked,
                        locked_in_target: after.locked,
                    }
                } else if before.value.approx_eq(&after.value, options.epsilon) {
                    unchanged_count += 1;
                    if !options.include_unchanged {
                        continue;
                    }
                    ParamDiffEntry {
                        param_id,
                        display_name: after.display_name.clone(),
                        kind: ParamChangeKind::Unchanged,
                        before: Some(before.value.clone()),
                        after: Some(after.value.clone()),
                        numeric_delta: before.value.numeric_delta(&after.value),
                        locked_in_source: before.locked,
                        locked_in_target: after.locked,
                    }
                } else {
                    modified_count += 1;
                    ParamDiffEntry {
                        param_id,
                        display_name: after.display_name.clone(),
                        kind: ParamChangeKind::Modified,
                        before: Some(before.value.clone()),
                        after: Some(after.value.clone()),
                        numeric_delta: before.value.numeric_delta(&after.value),
                        locked_in_source: before.locked,
                        locked_in_target: after.locked,
                    }
                }
            }
            (None, None) => continue,
        };
        entries.push(entry);
    }

    Ok(SnapshotDiffReport {
        plugin_id: source.plugin_id.clone(),
        source_id: source.snapshot_id.clone(),
        target_id: target.snapshot_id.clone(),
        source_fingerprint: source.fingerprint_hex(),
        target_fingerprint: target.fingerprint_hex(),
        epsilon: options.epsilon,
        entries,
        added_count,
        removed_count,
        modified_count,
        type_mismatch_count,
        unchanged_count,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollbackPolicy {
    PreserveLocked,
    OverwriteAll,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RollbackPlan {
    pub plugin_id: String,
    pub target_snapshot_id: String,
    pub restore_fingerprint: String,
    pub restore_entries: BTreeMap<String, ParamEntry>,
    pub skipped_locked_ids: BTreeSet<String>,
}

pub fn build_rollback_plan(
    current: &ParamSnapshot,
    target: &ParamSnapshot,
    policy: RollbackPolicy,
) -> Result<RollbackPlan, ParamSnapshotError> {
    current.validate()?;
    target.validate()?;
    if current.plugin_id != target.plugin_id {
        return Err(ParamSnapshotError::PluginMismatch {
            expected: current.plugin_id.clone(),
            actual: target.plugin_id.clone(),
        });
    }
    let mut restore_entries = BTreeMap::new();
    let mut skipped_locked_ids = BTreeSet::new();

    for (pid, entry) in &target.params {
        if policy == RollbackPolicy::PreserveLocked
            && let Some(cur_entry) = current.params.get(pid)
            && cur_entry.locked
        {
            restore_entries.insert(pid.clone(), cur_entry.clone());
            skipped_locked_ids.insert(pid.clone());
            continue;
        }
        restore_entries.insert(pid.clone(), entry.clone());
    }

    if policy == RollbackPolicy::PreserveLocked {
        for (pid, cur_entry) in &current.params {
            if cur_entry.locked && !restore_entries.contains_key(pid) {
                restore_entries.insert(pid.clone(), cur_entry.clone());
                skipped_locked_ids.insert(pid.clone());
            }
        }
    }

    Ok(RollbackPlan {
        plugin_id: target.plugin_id.clone(),
        target_snapshot_id: target.snapshot_id.clone(),
        restore_fingerprint: target.fingerprint_hex(),
        restore_entries,
        skipped_locked_ids,
    })
}

pub fn apply_rollback_plan(
    current: &ParamSnapshot,
    plan: &RollbackPlan,
) -> Result<ParamSnapshot, ParamSnapshotError> {
    current.validate()?;
    if current.plugin_id != plan.plugin_id {
        return Err(ParamSnapshotError::SnapshotMismatch);
    }
    let restored = ParamSnapshot {
        schema_version: SNAPSHOT_SCHEMA_VERSION,
        plugin_id: current.plugin_id.clone(),
        plugin_version: current.plugin_version.clone(),
        snapshot_id: plan.target_snapshot_id.clone(),
        label: current.label.clone(),
        captured_at_unix_s: current.captured_at_unix_s,
        params: plan.restore_entries.clone(),
    };
    restored.validate()?;
    Ok(restored)
}

#[derive(Clone, Debug, PartialEq)]
pub struct AbSnapshotBank {
    plugin_id: String,
    slot_a: Option<ParamSnapshot>,
    slot_b: Option<ParamSnapshot>,
    active_slot: AbSlot,
    extra_slots: BTreeMap<String, ParamSnapshot>,
    history: Vec<ParamSnapshot>,
}

impl AbSnapshotBank {
    pub fn new(plugin_id: impl Into<String>) -> Result<Self, ParamSnapshotError> {
        let plugin_id = plugin_id.into();
        validate_field_non_empty(&plugin_id, "插件标识", MAX_ID_LEN)?;
        Ok(Self {
            plugin_id,
            slot_a: None,
            slot_b: None,
            active_slot: AbSlot::A,
            extra_slots: BTreeMap::new(),
            history: Vec::new(),
        })
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn active_slot(&self) -> AbSlot {
        self.active_slot
    }

    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    pub fn slot(&self, slot: AbSlot) -> Option<&ParamSnapshot> {
        match slot {
            AbSlot::A => self.slot_a.as_ref(),
            AbSlot::B => self.slot_b.as_ref(),
        }
    }

    pub fn named_slot(&self, name: &str) -> Option<&ParamSnapshot> {
        self.extra_slots.get(name)
    }

    pub fn store_slot(
        &mut self,
        slot: AbSlot,
        snapshot: ParamSnapshot,
    ) -> Result<(), ParamSnapshotError> {
        self.ensure_plugin_matches(&snapshot)?;
        match slot {
            AbSlot::A => self.slot_a = Some(snapshot),
            AbSlot::B => self.slot_b = Some(snapshot),
        }
        Ok(())
    }

    pub fn store_named_slot(
        &mut self,
        name: impl Into<String>,
        snapshot: ParamSnapshot,
    ) -> Result<(), ParamSnapshotError> {
        let name = name.into();
        validate_field_non_empty(&name, "槽位名称", MAX_NAME_LEN)?;
        self.ensure_plugin_matches(&snapshot)?;
        if !self.extra_slots.contains_key(&name) && self.extra_slots.len() >= MAX_SLOTS_PER_BANK {
            return Err(ParamSnapshotError::BankFull {
                max: MAX_SLOTS_PER_BANK,
            });
        }
        self.extra_slots.insert(name, snapshot);
        Ok(())
    }

    pub fn toggle_active(&mut self) -> Result<(&ParamSnapshot, AbSlot), ParamSnapshotError> {
        let next = self.active_slot.opposite();
        let exists = match next {
            AbSlot::A => self.slot_a.is_some(),
            AbSlot::B => self.slot_b.is_some(),
        };
        if !exists {
            return Err(ParamSnapshotError::SlotNotFound {
                slot: next.label_zh().to_owned(),
            });
        }
        self.active_slot = next;
        let snap = match self.active_slot {
            AbSlot::A => self.slot_a.as_ref(),
            AbSlot::B => self.slot_b.as_ref(),
        }
        .ok_or_else(|| ParamSnapshotError::SlotNotFound {
            slot: self.active_slot.label_zh().to_owned(),
        })?;
        Ok((snap, self.active_slot))
    }

    pub fn copy_a_to_b(&mut self) -> Result<(), ParamSnapshotError> {
        let src = self
            .slot_a
            .clone()
            .ok_or_else(|| ParamSnapshotError::SlotNotFound {
                slot: AbSlot::A.label_zh().to_owned(),
            })?;
        self.slot_b = Some(src);
        Ok(())
    }

    pub fn copy_b_to_a(&mut self) -> Result<(), ParamSnapshotError> {
        let src = self
            .slot_b
            .clone()
            .ok_or_else(|| ParamSnapshotError::SlotNotFound {
                slot: AbSlot::B.label_zh().to_owned(),
            })?;
        self.slot_a = Some(src);
        Ok(())
    }

    pub fn diff_ab(&self, options: &DiffOptions) -> Result<SnapshotDiffReport, ParamSnapshotError> {
        let a = self
            .slot_a
            .as_ref()
            .ok_or_else(|| ParamSnapshotError::SlotNotFound {
                slot: AbSlot::A.label_zh().to_owned(),
            })?;
        let b = self
            .slot_b
            .as_ref()
            .ok_or_else(|| ParamSnapshotError::SlotNotFound {
                slot: AbSlot::B.label_zh().to_owned(),
            })?;
        diff_snapshots(a, b, options)
    }

    pub fn record_history(&mut self, snapshot: ParamSnapshot) -> Result<(), ParamSnapshotError> {
        self.ensure_plugin_matches(&snapshot)?;
        if self.history.len() >= MAX_ROLLBACK_HISTORY {
            self.history.remove(0);
        }
        self.history.push(snapshot);
        Ok(())
    }

    pub fn rollback_one_step(
        &mut self,
        current: &ParamSnapshot,
        policy: RollbackPolicy,
    ) -> Result<(ParamSnapshot, RollbackPlan), ParamSnapshotError> {
        self.ensure_plugin_matches(current)?;
        let prev = self.history.pop().ok_or(ParamSnapshotError::EmptyHistory)?;
        let plan = build_rollback_plan(current, &prev, policy)?;
        let restored = apply_rollback_plan(current, &plan)?;
        Ok((restored, plan))
    }

    pub fn rollback_to_slot(
        &mut self,
        slot: AbSlot,
        current: &ParamSnapshot,
        policy: RollbackPolicy,
    ) -> Result<(ParamSnapshot, RollbackPlan), ParamSnapshotError> {
        self.ensure_plugin_matches(current)?;
        let target = self
            .slot(slot)
            .cloned()
            .ok_or_else(|| ParamSnapshotError::SlotNotFound {
                slot: slot.label_zh().to_owned(),
            })?;
        let plan = build_rollback_plan(current, &target, policy)?;
        let restored = apply_rollback_plan(current, &plan)?;
        self.record_history(current.clone())?;
        Ok((restored, plan))
    }

    fn ensure_plugin_matches(&self, snapshot: &ParamSnapshot) -> Result<(), ParamSnapshotError> {
        snapshot.validate()?;
        if snapshot.plugin_id != self.plugin_id {
            return Err(ParamSnapshotError::PluginMismatch {
                expected: self.plugin_id.clone(),
                actual: snapshot.plugin_id.clone(),
            });
        }
        Ok(())
    }
}

fn validate_field_non_empty(
    value: &str,
    field: &'static str,
    max: usize,
) -> Result<(), ParamSnapshotError> {
    if value.trim().is_empty() {
        return Err(ParamSnapshotError::EmptyField { field });
    }
    if value.len() > max {
        return Err(ParamSnapshotError::FieldTooLong {
            field,
            len: value.len(),
            max,
        });
    }
    Ok(())
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_update_str(mut hash: u64, text: &str) -> u64 {
    let bytes = text.as_bytes();
    hash = fnv1a_update(hash, &(bytes.len() as u64).to_le_bytes());
    fnv1a_update(hash, bytes)
}

fn hex_encode_str(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.as_bytes() {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}

fn hex_decode_str(hex: &str) -> Result<String, ParamSnapshotError> {
    if hex.len() % 2 != 0 {
        return Err(ParamSnapshotError::ParseError {
            detail: "十六进制编码长度非偶数".to_owned(),
        });
    }
    let bytes = hex.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len() / 2);
    let mut idx = 0usize;
    while idx < bytes.len() {
        let hi = hex_nibble(bytes[idx])?;
        let lo = hex_nibble(bytes[idx + 1])?;
        decoded.push((hi << 4) | lo);
        idx += 2;
    }
    String::from_utf8(decoded).map_err(|_| ParamSnapshotError::ParseError {
        detail: "十六进制解码结果不是有效文本".to_owned(),
    })
}

fn hex_nibble(byte: u8) -> Result<u8, ParamSnapshotError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(ParamSnapshotError::ParseError {
            detail: "包含非法十六进制字符".to_owned(),
        }),
    }
}
