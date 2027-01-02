use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const EVENT_MAGIC: [u8; 4] = *b"AUEV";
const EVENT_BATCH_MAGIC: [u8; 4] = *b"AUEB";
const SNAPSHOT_MAGIC: [u8; 4] = *b"AUSP";
const FORMAT_VERSION: u8 = 1;
const EVENT_WIRE_SIZE: usize = 32;
const EVENT_BATCH_HEADER_SIZE: usize = 16;
const SNAPSHOT_HEADER_SIZE: usize = 32;
const MAX_BATCH_EVENTS: usize = 4096;
const MAX_SNAPSHOT_ENTRIES: usize = 8192;
const MAX_KEY_PATH_BYTES: usize = 256;
const MAX_COMPONENT_ID_BYTES: usize = 128;
const MAX_TREE_DEPTH_DEFAULT: usize = 8;
const MAX_CHILDREN_PER_GROUP_DEFAULT: usize = 256;
const MAX_TOTAL_NODES_DEFAULT: usize = 4096;
const DEFAULT_MAX_RECOVERY_ATTEMPTS: u32 = 3;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const DECIBELS_MIN_LIMIT: f32 = -144.0;
const DECIBELS_MAX_LIMIT: f32 = 24.0;
const PERCENT_MIN_LIMIT: f32 = 0.0;
const PERCENT_MAX_LIMIT: f32 = 100.0;
const INDEXED_INT_EPSILON: f32 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuParamUnit {
    Hertz,
    Decibels,
    Percent,
    Indexed,
    Boolean,
}

impl AuParamUnit {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Hertz => 1,
            Self::Decibels => 2,
            Self::Percent => 3,
            Self::Indexed => 4,
            Self::Boolean => 5,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, AuParamTreeError> {
        match code {
            1 => Ok(Self::Hertz),
            2 => Ok(Self::Decibels),
            3 => Ok(Self::Percent),
            4 => Ok(Self::Indexed),
            5 => Ok(Self::Boolean),
            _ => Err(AuParamTreeError::InvalidWireFormat(format!(
                "不支持的参数单位编码: {code}"
            ))),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hertz => "赫兹",
            Self::Decibels => "分贝",
            Self::Percent => "百分比",
            Self::Indexed => "索引",
            Self::Boolean => "布尔",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuParamEventType {
    Value,
    Ramp,
}

impl AuParamEventType {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Value => 1,
            Self::Ramp => 2,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, AuParamTreeError> {
        match code {
            1 => Ok(Self::Value),
            2 => Ok(Self::Ramp),
            _ => Err(AuParamTreeError::InvalidWireFormat(format!(
                "不支持的参数事件类型编码: {code}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuSandboxConnectionState {
    Connected,
    Disconnected,
    Recovering,
    Faulted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuSandboxDisconnectReason {
    XpcInterrupted,
    XpcInvalidated,
    HostTimeout,
    ChecksumMismatch,
    ProtocolViolation,
}

impl AuSandboxDisconnectReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::XpcInterrupted => "XPC 连接中断",
            Self::XpcInvalidated => "XPC 连接失效",
            Self::HostTimeout => "宿主响应超时",
            Self::ChecksumMismatch => "校验和不匹配",
            Self::ProtocolViolation => "沙箱协议违例",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuParamTreeError {
    InvalidIdentifier(String),
    InvalidKeyPath(String),
    DuplicateAddress(u64),
    DuplicateSiblingIdentifier(String),
    GroupNotFound(String),
    ParameterNotFound(String),
    DepthLimitExceeded { depth: usize, limit: usize },
    NodeLimitExceeded { count: usize, limit: usize },
    ChildLimitExceeded { group: String, limit: usize },
    InvalidRange(String),
    ValueOutOfRange { key_path: String, detail: String },
    InvalidEvent(String),
    InvalidWireFormat(String),
    ChecksumMismatch { expected: u64, actual: u64 },
    InvalidStateTransition(String),
    RecoveryExhausted { attempts: u32, limit: u32 },
    SnapshotValidationFailed(String),
    DigestMismatch { expected: u64, actual: u64 },
}

impl fmt::Display for AuParamTreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier(msg) => write!(f, "参数标识符非法: {msg}"),
            Self::InvalidKeyPath(msg) => write!(f, "参数键路径非法: {msg}"),
            Self::DuplicateAddress(addr) => write!(f, "参数 64 位地址重复: {addr:#018x}"),
            Self::DuplicateSiblingIdentifier(msg) => write!(f, "同级节点标识符重复: {msg}"),
            Self::GroupNotFound(path) => write!(f, "未找到参数分组: {path}"),
            Self::ParameterNotFound(msg) => write!(f, "未找到目标参数: {msg}"),
            Self::DepthLimitExceeded { depth, limit } => {
                write!(f, "参数树层级深度超出上限: 当前 {depth}，上限 {limit}")
            }
            Self::NodeLimitExceeded { count, limit } => {
                write!(f, "参数树节点总数超出上限: 当前 {count}，上限 {limit}")
            }
            Self::ChildLimitExceeded { group, limit } => {
                write!(f, "参数分组 {group} 子节点数量超出上限: {limit}")
            }
            Self::InvalidRange(msg) => write!(f, "参数值域定义非法: {msg}"),
            Self::ValueOutOfRange { key_path, detail } => {
                write!(f, "参数 {key_path} 值域校验失败: {detail}")
            }
            Self::InvalidEvent(msg) => write!(f, "参数事件校验失败: {msg}"),
            Self::InvalidWireFormat(msg) => write!(f, "二进制序列化格式非法: {msg}"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "校验和不匹配: 期望 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::InvalidStateTransition(msg) => write!(f, "沙箱连接状态转换非法: {msg}"),
            Self::RecoveryExhausted { attempts, limit } => {
                write!(f, "沙箱重连恢复次数耗尽: 已尝试 {attempts}，上限 {limit}")
            }
            Self::SnapshotValidationFailed(msg) => write!(f, "状态快照校验失败: {msg}"),
            Self::DigestMismatch { expected, actual } => {
                write!(
                    f,
                    "参数树摘要不匹配: 期望 {expected:#018x}，实际 {actual:#018x}"
                )
            }
        }
    }
}

impl std::error::Error for AuParamTreeError {}

#[derive(Clone, Debug, PartialEq)]
pub struct AuParamTreePolicy {
    pub max_depth: usize,
    pub max_children_per_group: usize,
    pub max_total_nodes: usize,
    pub sample_rate_hz: f64,
    pub enforce_nyquist: bool,
    pub max_recovery_attempts: u32,
}

impl Default for AuParamTreePolicy {
    fn default() -> Self {
        Self {
            max_depth: MAX_TREE_DEPTH_DEFAULT,
            max_children_per_group: MAX_CHILDREN_PER_GROUP_DEFAULT,
            max_total_nodes: MAX_TOTAL_NODES_DEFAULT,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            enforce_nyquist: true,
            max_recovery_attempts: DEFAULT_MAX_RECOVERY_ATTEMPTS,
        }
    }
}

impl AuParamTreePolicy {
    pub fn validate(&self) -> Result<(), AuParamTreeError> {
        if self.max_depth == 0 {
            return Err(AuParamTreeError::InvalidRange(
                "最大层级深度必须大于 0".to_string(),
            ));
        }
        if self.max_children_per_group == 0 {
            return Err(AuParamTreeError::InvalidRange(
                "单个分组最大子节点数必须大于 0".to_string(),
            ));
        }
        if self.max_total_nodes == 0 {
            return Err(AuParamTreeError::InvalidRange(
                "参数树最大节点总数必须大于 0".to_string(),
            ));
        }
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(AuParamTreeError::InvalidRange(
                "采样率必须为正有限数值".to_string(),
            ));
        }
        if self.max_recovery_attempts == 0 {
            return Err(AuParamTreeError::InvalidRange(
                "最大恢复重试次数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuParamDefinition {
    pub address: u64,
    pub identifier: String,
    pub display_name: String,
    pub unit: AuParamUnit,
    pub min_value: f32,
    pub max_value: f32,
    pub default_value: f32,
    pub value_labels: Vec<String>,
}

impl AuParamDefinition {
    pub fn new(
        address: u64,
        identifier: impl Into<String>,
        display_name: impl Into<String>,
        unit: AuParamUnit,
        min_value: f32,
        max_value: f32,
        default_value: f32,
    ) -> Self {
        Self {
            address,
            identifier: identifier.into(),
            display_name: display_name.into(),
            unit,
            min_value,
            max_value,
            default_value,
            value_labels: Vec::new(),
        }
    }

    pub fn with_value_labels(mut self, labels: Vec<String>) -> Self {
        self.value_labels = labels;
        self
    }

    pub fn validate_definition(&self, policy: &AuParamTreePolicy) -> Result<(), AuParamTreeError> {
        validate_identifier(&self.identifier)?;
        if self.display_name.trim().is_empty() {
            return Err(AuParamTreeError::InvalidIdentifier(
                "参数显示名称不能为空".to_string(),
            ));
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || !self.default_value.is_finite()
        {
            return Err(AuParamTreeError::InvalidRange(
                "参数最小值、最大值和默认值必须为有限数值".to_string(),
            ));
        }
        if self.min_value > self.max_value {
            return Err(AuParamTreeError::InvalidRange(format!(
                "参数 {} 最小值 {} 大于最大值 {}",
                self.identifier, self.min_value, self.max_value
            )));
        }
        match self.unit {
            AuParamUnit::Hertz => {
                if self.min_value < 0.0 {
                    return Err(AuParamTreeError::InvalidRange(
                        "赫兹参数最小值不能小于 0".to_string(),
                    ));
                }
                if policy.enforce_nyquist {
                    let nyquist = (policy.sample_rate_hz * 0.5) as f32;
                    if self.max_value > nyquist {
                        return Err(AuParamTreeError::InvalidRange(format!(
                            "赫兹参数最大值 {} 超过奈奎斯特频率 {}",
                            self.max_value, nyquist
                        )));
                    }
                }
            }
            AuParamUnit::Decibels => {
                if self.min_value < DECIBELS_MIN_LIMIT || self.max_value > DECIBELS_MAX_LIMIT {
                    return Err(AuParamTreeError::InvalidRange(format!(
                        "分贝参数值域必须落在 [{DECIBELS_MIN_LIMIT}, {DECIBELS_MAX_LIMIT}] 内"
                    )));
                }
            }
            AuParamUnit::Percent => {
                if self.min_value < PERCENT_MIN_LIMIT || self.max_value > PERCENT_MAX_LIMIT {
                    return Err(AuParamTreeError::InvalidRange(format!(
                        "百分比参数值域必须落在 [{PERCENT_MIN_LIMIT}, {PERCENT_MAX_LIMIT}] 内"
                    )));
                }
            }
            AuParamUnit::Indexed => {
                if self.min_value < 0.0
                    || !is_near_integer(self.min_value)
                    || !is_near_integer(self.max_value)
                {
                    return Err(AuParamTreeError::InvalidRange(
                        "索引参数上下界必须为非负整数".to_string(),
                    ));
                }
                if !self.value_labels.is_empty() {
                    let expected_count =
                        (self.max_value.round() - self.min_value.round()) as i64 + 1;
                    if expected_count <= 0 || self.value_labels.len() != expected_count as usize {
                        return Err(AuParamTreeError::InvalidRange(
                            "索引参数标签数量与索引值域长度不一致".to_string(),
                        ));
                    }
                }
            }
            AuParamUnit::Boolean => {
                let min_ok = is_boolean_value(self.min_value);
                let max_ok = is_boolean_value(self.max_value);
                if !min_ok || !max_ok {
                    return Err(AuParamTreeError::InvalidRange(
                        "布尔参数上下界必须为 0.0 或 1.0".to_string(),
                    ));
                }
            }
        }
        self.validate_value(&self.identifier, self.default_value, policy)?;
        Ok(())
    }

    pub fn validate_value(
        &self,
        key_path: &str,
        value: f32,
        policy: &AuParamTreePolicy,
    ) -> Result<f32, AuParamTreeError> {
        if !value.is_finite() {
            return Err(AuParamTreeError::ValueOutOfRange {
                key_path: key_path.to_string(),
                detail: "参数值不能为非有限数".to_string(),
            });
        }
        if value < self.min_value || value > self.max_value {
            return Err(AuParamTreeError::ValueOutOfRange {
                key_path: key_path.to_string(),
                detail: format!(
                    "单位 {} 取值 {} 超出值域 [{}, {}]",
                    self.unit.label(),
                    value,
                    self.min_value,
                    self.max_value
                ),
            });
        }
        match self.unit {
            AuParamUnit::Hertz => {
                if policy.enforce_nyquist {
                    let nyquist = (policy.sample_rate_hz * 0.5) as f32;
                    if value > nyquist {
                        return Err(AuParamTreeError::ValueOutOfRange {
                            key_path: key_path.to_string(),
                            detail: format!("赫兹取值 {value} 超过奈奎斯特频率 {nyquist}"),
                        });
                    }
                }
                Ok(value)
            }
            AuParamUnit::Decibels | AuParamUnit::Percent => Ok(value),
            AuParamUnit::Indexed => {
                if !is_near_integer(value) {
                    return Err(AuParamTreeError::ValueOutOfRange {
                        key_path: key_path.to_string(),
                        detail: format!("索引参数必须为整数，实际为 {value}"),
                    });
                }
                Ok(value.round())
            }
            AuParamUnit::Boolean => {
                if !is_boolean_value(value) {
                    return Err(AuParamTreeError::ValueOutOfRange {
                        key_path: key_path.to_string(),
                        detail: format!("布尔参数必须为 0.0 或 1.0，实际为 {value}"),
                    });
                }
                Ok(if value >= 0.5 { 1.0 } else { 0.0 })
            }
        }
    }

    pub fn clamp_value(&self, key_path: &str, value: f32) -> Result<f32, AuParamTreeError> {
        if !value.is_finite() {
            return Err(AuParamTreeError::ValueOutOfRange {
                key_path: key_path.to_string(),
                detail: "无法对非有限数执行安全钳制".to_string(),
            });
        }
        let clamped = value.clamp(self.min_value, self.max_value);
        match self.unit {
            AuParamUnit::Indexed => Ok(clamped.round()),
            AuParamUnit::Boolean => Ok(if clamped >= 0.5 { 1.0 } else { 0.0 }),
            AuParamUnit::Hertz | AuParamUnit::Decibels | AuParamUnit::Percent => Ok(clamped),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuParamEntry {
    pub key_path: String,
    pub depth: usize,
    pub definition: AuParamDefinition,
}

#[derive(Clone, Debug, PartialEq)]
struct GroupNode {
    display_name: String,
    depth: usize,
    child_groups: BTreeSet<String>,
    child_params: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuParameterTree {
    component_id: String,
    policy: AuParamTreePolicy,
    groups: BTreeMap<String, GroupNode>,
    params_by_path: BTreeMap<String, AuParamEntry>,
    address_to_path: BTreeMap<u64, String>,
}

impl AuParameterTree {
    pub fn new(
        component_id: impl Into<String>,
        policy: AuParamTreePolicy,
    ) -> Result<Self, AuParamTreeError> {
        let component_id = component_id.into();
        validate_component_id(&component_id)?;
        policy.validate()?;
        let mut groups = BTreeMap::new();
        groups.insert(
            String::new(),
            GroupNode {
                display_name: "根分组".to_string(),
                depth: 0,
                child_groups: BTreeSet::new(),
                child_params: BTreeSet::new(),
            },
        );
        Ok(Self {
            component_id,
            policy,
            groups,
            params_by_path: BTreeMap::new(),
            address_to_path: BTreeMap::new(),
        })
    }

    pub fn component_id(&self) -> &str {
        &self.component_id
    }

    pub fn policy(&self) -> &AuParamTreePolicy {
        &self.policy
    }

    pub fn total_nodes(&self) -> usize {
        self.groups.len().saturating_sub(1) + self.params_by_path.len()
    }

    pub fn param_count(&self) -> usize {
        self.params_by_path.len()
    }

    pub fn group_count(&self) -> usize {
        self.groups.len().saturating_sub(1)
    }

    pub fn add_group(
        &mut self,
        parent_path: &str,
        identifier: &str,
        display_name: impl Into<String>,
    ) -> Result<String, AuParamTreeError> {
        validate_identifier(identifier)?;
        let parent_key = normalize_parent_path(parent_path)?;
        let display_name = display_name.into();
        if display_name.trim().is_empty() {
            return Err(AuParamTreeError::InvalidIdentifier(
                "分组显示名称不能为空".to_string(),
            ));
        }
        let next_count = self.total_nodes() + 1;
        if next_count > self.policy.max_total_nodes {
            return Err(AuParamTreeError::NodeLimitExceeded {
                count: next_count,
                limit: self.policy.max_total_nodes,
            });
        }
        let parent = self
            .groups
            .get(&parent_key)
            .ok_or_else(|| AuParamTreeError::GroupNotFound(parent_key.clone()))?;
        let depth = parent.depth + 1;
        if depth > self.policy.max_depth {
            return Err(AuParamTreeError::DepthLimitExceeded {
                depth,
                limit: self.policy.max_depth,
            });
        }
        if parent.child_groups.contains(identifier) || parent.child_params.contains(identifier) {
            return Err(AuParamTreeError::DuplicateSiblingIdentifier(format!(
                "{parent_key}.{identifier}"
            )));
        }
        let child_total = parent.child_groups.len() + parent.child_params.len();
        if child_total >= self.policy.max_children_per_group {
            return Err(AuParamTreeError::ChildLimitExceeded {
                group: if parent_key.is_empty() {
                    "根分组".to_string()
                } else {
                    parent_key
                },
                limit: self.policy.max_children_per_group,
            });
        }
        let full_path = join_key_path(&parent_key, identifier)?;
        if let Some(parent_mut) = self.groups.get_mut(&parent_key) {
            parent_mut.child_groups.insert(identifier.to_string());
        }
        self.groups.insert(
            full_path.clone(),
            GroupNode {
                display_name,
                depth,
                child_groups: BTreeSet::new(),
                child_params: BTreeSet::new(),
            },
        );
        Ok(full_path)
    }

    pub fn add_parameter(
        &mut self,
        parent_path: &str,
        definition: AuParamDefinition,
    ) -> Result<String, AuParamTreeError> {
        let parent_key = normalize_parent_path(parent_path)?;
        definition.validate_definition(&self.policy)?;
        if self.address_to_path.contains_key(&definition.address) {
            return Err(AuParamTreeError::DuplicateAddress(definition.address));
        }
        let next_count = self.total_nodes() + 1;
        if next_count > self.policy.max_total_nodes {
            return Err(AuParamTreeError::NodeLimitExceeded {
                count: next_count,
                limit: self.policy.max_total_nodes,
            });
        }
        let parent = self
            .groups
            .get(&parent_key)
            .ok_or_else(|| AuParamTreeError::GroupNotFound(parent_key.clone()))?;
        let depth = parent.depth + 1;
        if depth > self.policy.max_depth {
            return Err(AuParamTreeError::DepthLimitExceeded {
                depth,
                limit: self.policy.max_depth,
            });
        }
        if parent.child_groups.contains(&definition.identifier)
            || parent.child_params.contains(&definition.identifier)
        {
            return Err(AuParamTreeError::DuplicateSiblingIdentifier(format!(
                "{parent_key}.{}",
                definition.identifier
            )));
        }
        let child_total = parent.child_groups.len() + parent.child_params.len();
        if child_total >= self.policy.max_children_per_group {
            return Err(AuParamTreeError::ChildLimitExceeded {
                group: if parent_key.is_empty() {
                    "根分组".to_string()
                } else {
                    parent_key
                },
                limit: self.policy.max_children_per_group,
            });
        }
        let full_path = join_key_path(&parent_key, &definition.identifier)?;
        if let Some(parent_mut) = self.groups.get_mut(&parent_key) {
            parent_mut
                .child_params
                .insert(definition.identifier.clone());
        }
        self.address_to_path
            .insert(definition.address, full_path.clone());
        self.params_by_path.insert(
            full_path.clone(),
            AuParamEntry {
                key_path: full_path.clone(),
                depth,
                definition,
            },
        );
        Ok(full_path)
    }

    pub fn resolve_by_key_path(&self, key_path: &str) -> Result<&AuParamEntry, AuParamTreeError> {
        validate_key_path(key_path)?;
        self.params_by_path
            .get(key_path)
            .ok_or_else(|| AuParamTreeError::ParameterNotFound(key_path.to_string()))
    }

    pub fn resolve_by_address(&self, address: u64) -> Result<&AuParamEntry, AuParamTreeError> {
        let key_path = self
            .address_to_path
            .get(&address)
            .ok_or_else(|| AuParamTreeError::ParameterNotFound(format!("{address:#018x}")))?;
        self.params_by_path
            .get(key_path)
            .ok_or_else(|| AuParamTreeError::ParameterNotFound(key_path.clone()))
    }

    pub fn key_path_for_address(&self, address: u64) -> Option<&str> {
        self.address_to_path.get(&address).map(String::as_str)
    }

    pub fn list_parameters(&self) -> Vec<&AuParamEntry> {
        self.params_by_path.values().collect()
    }

    pub fn list_subtree_parameters(
        &self,
        group_path: &str,
    ) -> Result<Vec<&AuParamEntry>, AuParamTreeError> {
        let normalized = normalize_parent_path(group_path)?;
        if !self.groups.contains_key(&normalized) {
            return Err(AuParamTreeError::GroupNotFound(normalized));
        }
        if normalized.is_empty() {
            return Ok(self.list_parameters());
        }
        let prefix = format!("{normalized}.");
        Ok(self
            .params_by_path
            .iter()
            .filter(|(path, _)| path.starts_with(&prefix))
            .map(|(_, entry)| entry)
            .collect())
    }

    pub fn group_display_name(&self, group_path: &str) -> Option<&str> {
        let normalized = normalize_parent_path(group_path).ok()?;
        self.groups
            .get(&normalized)
            .map(|node| node.display_name.as_str())
    }

    pub fn tree_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash_bytes(&mut hash, self.component_id.as_bytes());
        hash_byte(&mut hash, 0);
        for (path, entry) in &self.params_by_path {
            hash_bytes(&mut hash, path.as_bytes());
            hash_bytes(&mut hash, &entry.definition.address.to_le_bytes());
            hash_byte(&mut hash, entry.definition.unit.as_code());
            hash_bytes(
                &mut hash,
                &entry.definition.min_value.to_bits().to_le_bytes(),
            );
            hash_bytes(
                &mut hash,
                &entry.definition.max_value.to_bits().to_le_bytes(),
            );
            hash_bytes(
                &mut hash,
                &entry.definition.default_value.to_bits().to_le_bytes(),
            );
        }
        hash
    }

    pub fn default_values(&self) -> BTreeMap<String, f32> {
        let mut values = BTreeMap::new();
        for (path, entry) in &self.params_by_path {
            values.insert(path.clone(), entry.definition.default_value);
        }
        values
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AuParameterEvent {
    pub address: u64,
    pub event_sample_time: i64,
    pub ramp_duration_sample_frames: u32,
    pub event_type: AuParamEventType,
    pub value: f32,
}

impl AuParameterEvent {
    pub fn immediate(address: u64, event_sample_time: i64, value: f32) -> Self {
        Self {
            address,
            event_sample_time,
            ramp_duration_sample_frames: 0,
            event_type: AuParamEventType::Value,
            value,
        }
    }

    pub fn ramp(
        address: u64,
        event_sample_time: i64,
        ramp_duration_sample_frames: u32,
        value: f32,
    ) -> Self {
        Self {
            address,
            event_sample_time,
            ramp_duration_sample_frames,
            event_type: AuParamEventType::Ramp,
            value,
        }
    }

    pub fn validate_against_tree(&self, tree: &AuParameterTree) -> Result<f32, AuParamTreeError> {
        if self.event_sample_time < 0 {
            return Err(AuParamTreeError::InvalidEvent(
                "事件采样时间戳不能为负数".to_string(),
            ));
        }
        match self.event_type {
            AuParamEventType::Value if self.ramp_duration_sample_frames != 0 => {
                return Err(AuParamTreeError::InvalidEvent(
                    "瞬时值事件的斜坡时长必须为 0".to_string(),
                ));
            }
            AuParamEventType::Ramp if self.ramp_duration_sample_frames == 0 => {
                return Err(AuParamTreeError::InvalidEvent(
                    "斜坡事件的斜坡时长必须大于 0".to_string(),
                ));
            }
            _ => {}
        }
        let entry = tree.resolve_by_address(self.address)?;
        entry
            .definition
            .validate_value(&entry.key_path, self.value, tree.policy())
    }

    pub fn encode(&self) -> Result<[u8; EVENT_WIRE_SIZE], AuParamTreeError> {
        if self.event_sample_time < 0 {
            return Err(AuParamTreeError::InvalidEvent(
                "事件采样时间戳不能为负数".to_string(),
            ));
        }
        if !self.value.is_finite() {
            return Err(AuParamTreeError::InvalidEvent(
                "事件参数值必须为有限数值".to_string(),
            ));
        }
        match self.event_type {
            AuParamEventType::Value if self.ramp_duration_sample_frames != 0 => {
                return Err(AuParamTreeError::InvalidEvent(
                    "瞬时值事件的斜坡时长必须为 0".to_string(),
                ));
            }
            AuParamEventType::Ramp if self.ramp_duration_sample_frames == 0 => {
                return Err(AuParamTreeError::InvalidEvent(
                    "斜坡事件的斜坡时长必须大于 0".to_string(),
                ));
            }
            _ => {}
        }
        let mut buf = [0u8; EVENT_WIRE_SIZE];
        buf[0..4].copy_from_slice(&EVENT_MAGIC);
        buf[4] = FORMAT_VERSION;
        buf[5] = self.event_type.as_code();
        buf[6] = 0;
        buf[7] = 0;
        buf[8..16].copy_from_slice(&self.address.to_le_bytes());
        buf[16..24].copy_from_slice(&self.event_sample_time.to_le_bytes());
        buf[24..28].copy_from_slice(&self.ramp_duration_sample_frames.to_le_bytes());
        buf[28..32].copy_from_slice(&self.value.to_bits().to_le_bytes());
        Ok(buf)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, AuParamTreeError> {
        if bytes.len() != EVENT_WIRE_SIZE {
            return Err(AuParamTreeError::InvalidWireFormat(format!(
                "事件字节长度必须为 {EVENT_WIRE_SIZE}，实际为 {}",
                bytes.len()
            )));
        }
        if bytes[0..4] != EVENT_MAGIC {
            return Err(AuParamTreeError::InvalidWireFormat(
                "事件魔数校验失败".to_string(),
            ));
        }
        if bytes[4] != FORMAT_VERSION {
            return Err(AuParamTreeError::InvalidWireFormat(format!(
                "不支持的事件格式版本: {}",
                bytes[4]
            )));
        }
        let event_type = AuParamEventType::from_code(bytes[5])?;
        let address = read_u64_le(bytes, 8)?;
        let event_sample_time = read_i64_le(bytes, 16)?;
        let ramp_duration_sample_frames = read_u32_le(bytes, 24)?;
        let value = f32::from_bits(read_u32_le(bytes, 28)?);
        if event_sample_time < 0 {
            return Err(AuParamTreeError::InvalidEvent(
                "解码事件采样时间戳不能为负数".to_string(),
            ));
        }
        if !value.is_finite() {
            return Err(AuParamTreeError::InvalidEvent(
                "解码事件参数值必须为有限数值".to_string(),
            ));
        }
        match event_type {
            AuParamEventType::Value if ramp_duration_sample_frames != 0 => {
                return Err(AuParamTreeError::InvalidEvent(
                    "解码瞬时值事件的斜坡时长必须为 0".to_string(),
                ));
            }
            AuParamEventType::Ramp if ramp_duration_sample_frames == 0 => {
                return Err(AuParamTreeError::InvalidEvent(
                    "解码斜坡事件的斜坡时长必须大于 0".to_string(),
                ));
            }
            _ => {}
        }
        Ok(Self {
            address,
            event_sample_time,
            ramp_duration_sample_frames,
            event_type,
            value,
        })
    }
}

pub fn encode_event_batch(events: &[AuParameterEvent]) -> Result<Vec<u8>, AuParamTreeError> {
    if events.len() > MAX_BATCH_EVENTS {
        return Err(AuParamTreeError::InvalidWireFormat(format!(
            "事件批次数量超过上限: {MAX_BATCH_EVENTS}"
        )));
    }
    let payload_len = events.len() * EVENT_WIRE_SIZE;
    let mut out = Vec::with_capacity(EVENT_BATCH_HEADER_SIZE + payload_len);
    out.extend_from_slice(&EVENT_BATCH_MAGIC);
    out.push(FORMAT_VERSION);
    out.extend_from_slice(&[0u8; 3]);
    out.extend_from_slice(&(events.len() as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 4]);
    let mut payload = Vec::with_capacity(payload_len);
    for event in events {
        let encoded = event.encode()?;
        payload.extend_from_slice(&encoded);
    }
    let checksum = fnv1a64(&payload) as u32;
    out[12..16].copy_from_slice(&checksum.to_le_bytes());
    out.extend_from_slice(&payload);
    Ok(out)
}

pub fn decode_event_batch(bytes: &[u8]) -> Result<Vec<AuParameterEvent>, AuParamTreeError> {
    if bytes.len() < EVENT_BATCH_HEADER_SIZE {
        return Err(AuParamTreeError::InvalidWireFormat(
            "事件批次头部长度不足".to_string(),
        ));
    }
    if bytes[0..4] != EVENT_BATCH_MAGIC {
        return Err(AuParamTreeError::InvalidWireFormat(
            "事件批次魔数校验失败".to_string(),
        ));
    }
    if bytes[4] != FORMAT_VERSION {
        return Err(AuParamTreeError::InvalidWireFormat(format!(
            "不支持的事件批次版本: {}",
            bytes[4]
        )));
    }
    let count = read_u32_le(bytes, 8)? as usize;
    if count > MAX_BATCH_EVENTS {
        return Err(AuParamTreeError::InvalidWireFormat(format!(
            "事件批次声明数量超过上限: {count}"
        )));
    }
    let expected_checksum = read_u32_le(bytes, 12)?;
    let expected_len =
        EVENT_BATCH_HEADER_SIZE
            .checked_add(count.checked_mul(EVENT_WIRE_SIZE).ok_or_else(|| {
                AuParamTreeError::InvalidWireFormat("事件批次长度溢出".to_string())
            })?)
            .ok_or_else(|| AuParamTreeError::InvalidWireFormat("事件批次总长度溢出".to_string()))?;
    if bytes.len() != expected_len {
        return Err(AuParamTreeError::InvalidWireFormat(format!(
            "事件批次总长度不匹配: 期望 {expected_len}，实际 {}",
            bytes.len()
        )));
    }
    let payload = &bytes[EVENT_BATCH_HEADER_SIZE..];
    let actual_checksum = fnv1a64(payload) as u32;
    if actual_checksum != expected_checksum {
        return Err(AuParamTreeError::ChecksumMismatch {
            expected: u64::from(expected_checksum),
            actual: u64::from(actual_checksum),
        });
    }
    let mut events = Vec::with_capacity(count);
    for idx in 0..count {
        let start = idx * EVENT_WIRE_SIZE;
        let end = start + EVENT_WIRE_SIZE;
        events.push(AuParameterEvent::decode(&payload[start..end])?);
    }
    Ok(events)
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuFullStateSnapshot {
    pub component_id: String,
    pub snapshot_seq: u64,
    pub sample_rate_hz: f64,
    pub tree_digest: u64,
    pub entries: BTreeMap<String, f32>,
    pub checksum: u64,
}

impl AuFullStateSnapshot {
    pub fn compute_checksum(
        component_id: &str,
        snapshot_seq: u64,
        sample_rate_hz: f64,
        tree_digest: u64,
        entries: &BTreeMap<String, f32>,
    ) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash_bytes(&mut hash, component_id.as_bytes());
        hash_byte(&mut hash, 0);
        hash_bytes(&mut hash, &snapshot_seq.to_le_bytes());
        hash_bytes(&mut hash, &sample_rate_hz.to_bits().to_le_bytes());
        hash_bytes(&mut hash, &tree_digest.to_le_bytes());
        for (path, value) in entries {
            hash_bytes(&mut hash, &(path.len() as u16).to_le_bytes());
            hash_bytes(&mut hash, path.as_bytes());
            hash_bytes(&mut hash, &value.to_bits().to_le_bytes());
        }
        hash
    }

    pub fn verify_checksum(&self) -> Result<(), AuParamTreeError> {
        let actual = Self::compute_checksum(
            &self.component_id,
            self.snapshot_seq,
            self.sample_rate_hz,
            self.tree_digest,
            &self.entries,
        );
        if actual != self.checksum {
            return Err(AuParamTreeError::ChecksumMismatch {
                expected: self.checksum,
                actual,
            });
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, AuParamTreeError> {
        validate_component_id(&self.component_id)?;
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(AuParamTreeError::SnapshotValidationFailed(
                "快照采样率必须为正有限数值".to_string(),
            ));
        }
        if self.entries.len() > MAX_SNAPSHOT_ENTRIES {
            return Err(AuParamTreeError::SnapshotValidationFailed(format!(
                "快照参数数量超过上限: {MAX_SNAPSHOT_ENTRIES}"
            )));
        }
        self.verify_checksum()?;
        let mut out = Vec::new();
        out.extend_from_slice(&SNAPSHOT_MAGIC);
        out.push(FORMAT_VERSION);
        out.push(0);
        out.extend_from_slice(&(self.component_id.len() as u16).to_le_bytes());
        out.extend_from_slice(&self.snapshot_seq.to_le_bytes());
        out.extend_from_slice(&self.sample_rate_hz.to_bits().to_le_bytes());
        out.extend_from_slice(&self.tree_digest.to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.checksum.to_le_bytes());
        out.extend_from_slice(self.component_id.as_bytes());
        for (path, value) in &self.entries {
            validate_key_path(path)?;
            if !value.is_finite() {
                return Err(AuParamTreeError::SnapshotValidationFailed(format!(
                    "快照参数 {path} 取值非有限"
                )));
            }
            out.extend_from_slice(&(path.len() as u16).to_le_bytes());
            out.extend_from_slice(path.as_bytes());
            out.extend_from_slice(&value.to_bits().to_le_bytes());
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, AuParamTreeError> {
        let header_size = SNAPSHOT_HEADER_SIZE + 12;
        if bytes.len() < header_size {
            return Err(AuParamTreeError::InvalidWireFormat(
                "状态快照头部长度不足".to_string(),
            ));
        }
        if bytes[0..4] != SNAPSHOT_MAGIC {
            return Err(AuParamTreeError::InvalidWireFormat(
                "状态快照魔数校验失败".to_string(),
            ));
        }
        if bytes[4] != FORMAT_VERSION {
            return Err(AuParamTreeError::InvalidWireFormat(format!(
                "不支持的状态快照版本: {}",
                bytes[4]
            )));
        }
        let component_id_len = read_u16_le(bytes, 6)? as usize;
        if component_id_len == 0 || component_id_len > MAX_COMPONENT_ID_BYTES {
            return Err(AuParamTreeError::InvalidWireFormat(
                "状态快照组件标识长度非法".to_string(),
            ));
        }
        let snapshot_seq = read_u64_le(bytes, 8)?;
        let sample_rate_hz = f64::from_bits(read_u64_le(bytes, 16)?);
        let tree_digest = read_u64_le(bytes, 24)?;
        let entry_count = read_u32_le(bytes, 32)? as usize;
        let checksum = read_u64_le(bytes, 36)?;
        if entry_count > MAX_SNAPSHOT_ENTRIES {
            return Err(AuParamTreeError::SnapshotValidationFailed(format!(
                "状态快照条目数超出上限: {entry_count}"
            )));
        }
        let mut cursor = header_size;
        let id_end = cursor
            .checked_add(component_id_len)
            .ok_or_else(|| AuParamTreeError::InvalidWireFormat("组件标识偏移溢出".to_string()))?;
        if id_end > bytes.len() {
            return Err(AuParamTreeError::InvalidWireFormat(
                "状态快照组件标识数据截断".to_string(),
            ));
        }
        let component_id = std::str::from_utf8(&bytes[cursor..id_end])
            .map_err(|_| AuParamTreeError::InvalidWireFormat("组件标识不是合法 UTF-8".to_string()))?
            .to_string();
        validate_component_id(&component_id)?;
        cursor = id_end;

        let mut entries = BTreeMap::new();
        for _ in 0..entry_count {
            let key_len = read_u16_le(bytes, cursor)? as usize;
            cursor += 2;
            let key_end = cursor
                .checked_add(key_len)
                .ok_or_else(|| AuParamTreeError::InvalidWireFormat("键路径偏移溢出".to_string()))?;
            let val_end = key_end
                .checked_add(4)
                .ok_or_else(|| AuParamTreeError::InvalidWireFormat("参数值偏移溢出".to_string()))?;
            if val_end > bytes.len() {
                return Err(AuParamTreeError::InvalidWireFormat(
                    "状态快照条目数据截断".to_string(),
                ));
            }
            let key = std::str::from_utf8(&bytes[cursor..key_end])
                .map_err(|_| {
                    AuParamTreeError::InvalidWireFormat("键路径不是合法 UTF-8".to_string())
                })?
                .to_string();
            validate_key_path(&key)?;
            let value = f32::from_bits(read_u32_le(bytes, key_end)?);
            if !value.is_finite() {
                return Err(AuParamTreeError::SnapshotValidationFailed(format!(
                    "解码快照参数 {key} 取值非有限"
                )));
            }
            if entries.insert(key.clone(), value).is_some() {
                return Err(AuParamTreeError::SnapshotValidationFailed(format!(
                    "状态快照包含重复键路径: {key}"
                )));
            }
            cursor = val_end;
        }
        if cursor != bytes.len() {
            return Err(AuParamTreeError::InvalidWireFormat(
                "状态快照末尾存在多余字节".to_string(),
            ));
        }
        let snapshot = Self {
            component_id,
            snapshot_seq,
            sample_rate_hz,
            tree_digest,
            entries,
            checksum,
        };
        snapshot.verify_checksum()?;
        Ok(snapshot)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuRecoveryReport {
    pub snapshot_seq: u64,
    pub applied_param_count: usize,
    pub replayed_event_count: usize,
    pub attempt_count: u32,
    pub state_digest: u64,
}

#[derive(Clone, Debug)]
pub struct AuSandboxSession {
    tree: AuParameterTree,
    values: BTreeMap<String, f32>,
    connection_state: AuSandboxConnectionState,
    last_disconnect_reason: Option<AuSandboxDisconnectReason>,
    recovery_attempts: u32,
    next_snapshot_seq: u64,
    last_verified_snapshot: Option<AuFullStateSnapshot>,
    pending_events: Vec<AuParameterEvent>,
}

impl AuSandboxSession {
    pub fn new(tree: AuParameterTree) -> Self {
        let values = tree.default_values();
        Self {
            tree,
            values,
            connection_state: AuSandboxConnectionState::Connected,
            last_disconnect_reason: None,
            recovery_attempts: 0,
            next_snapshot_seq: 1,
            last_verified_snapshot: None,
            pending_events: Vec::new(),
        }
    }

    pub fn tree(&self) -> &AuParameterTree {
        &self.tree
    }

    pub fn connection_state(&self) -> AuSandboxConnectionState {
        self.connection_state
    }

    pub fn last_disconnect_reason(&self) -> Option<AuSandboxDisconnectReason> {
        self.last_disconnect_reason
    }

    pub fn recovery_attempts(&self) -> u32 {
        self.recovery_attempts
    }

    pub fn pending_event_count(&self) -> usize {
        self.pending_events.len()
    }

    pub fn last_verified_snapshot(&self) -> Option<&AuFullStateSnapshot> {
        self.last_verified_snapshot.as_ref()
    }

    pub fn get_value(&self, key_path: &str) -> Result<f32, AuParamTreeError> {
        self.tree.resolve_by_key_path(key_path)?;
        self.values
            .get(key_path)
            .copied()
            .ok_or_else(|| AuParamTreeError::ParameterNotFound(key_path.to_string()))
    }

    pub fn set_value(&mut self, key_path: &str, value: f32) -> Result<f32, AuParamTreeError> {
        let entry = self.tree.resolve_by_key_path(key_path)?;
        let validated =
            entry
                .definition
                .validate_value(&entry.key_path, value, self.tree.policy())?;
        self.values.insert(key_path.to_string(), validated);
        Ok(validated)
    }

    pub fn apply_event(&mut self, event: AuParameterEvent) -> Result<f32, AuParamTreeError> {
        let validated = event.validate_against_tree(&self.tree)?;
        match self.connection_state {
            AuSandboxConnectionState::Connected => {
                if let Some(path) = self.tree.key_path_for_address(event.address) {
                    self.values.insert(path.to_string(), validated);
                }
                Ok(validated)
            }
            AuSandboxConnectionState::Disconnected | AuSandboxConnectionState::Recovering => {
                self.pending_events.push(event);
                Ok(validated)
            }
            AuSandboxConnectionState::Faulted => Err(AuParamTreeError::InvalidStateTransition(
                "沙箱会话已进入故障态，拒绝继续投递参数事件".to_string(),
            )),
        }
    }

    pub fn capture_snapshot(&mut self) -> AuFullStateSnapshot {
        let snapshot_seq = self.next_snapshot_seq;
        self.next_snapshot_seq = self.next_snapshot_seq.saturating_add(1);
        let tree_digest = self.tree.tree_digest();
        let sample_rate_hz = self.tree.policy().sample_rate_hz;
        let checksum = AuFullStateSnapshot::compute_checksum(
            self.tree.component_id(),
            snapshot_seq,
            sample_rate_hz,
            tree_digest,
            &self.values,
        );
        let snapshot = AuFullStateSnapshot {
            component_id: self.tree.component_id().to_string(),
            snapshot_seq,
            sample_rate_hz,
            tree_digest,
            entries: self.values.clone(),
            checksum,
        };
        self.last_verified_snapshot = Some(snapshot.clone());
        snapshot
    }

    pub fn begin_disconnect(
        &mut self,
        reason: AuSandboxDisconnectReason,
    ) -> Result<(), AuParamTreeError> {
        if self.connection_state == AuSandboxConnectionState::Faulted {
            return Err(AuParamTreeError::InvalidStateTransition(
                "沙箱会话已处于故障态，无法重复标记断连".to_string(),
            ));
        }
        self.connection_state = AuSandboxConnectionState::Disconnected;
        self.last_disconnect_reason = Some(reason);
        Ok(())
    }

    pub fn begin_recovery(&mut self) -> Result<u32, AuParamTreeError> {
        if self.connection_state != AuSandboxConnectionState::Disconnected {
            return Err(AuParamTreeError::InvalidStateTransition(
                "仅断连态允许发起沙箱恢复".to_string(),
            ));
        }
        let next_attempt = self.recovery_attempts.saturating_add(1);
        let limit = self.tree.policy().max_recovery_attempts;
        if next_attempt > limit {
            self.connection_state = AuSandboxConnectionState::Faulted;
            return Err(AuParamTreeError::RecoveryExhausted {
                attempts: next_attempt,
                limit,
            });
        }
        self.recovery_attempts = next_attempt;
        self.connection_state = AuSandboxConnectionState::Recovering;
        Ok(next_attempt)
    }

    pub fn replay_snapshot(
        &mut self,
        snapshot: &AuFullStateSnapshot,
        replay_pending_events: bool,
    ) -> Result<AuRecoveryReport, AuParamTreeError> {
        if self.connection_state != AuSandboxConnectionState::Recovering {
            return Err(AuParamTreeError::InvalidStateTransition(
                "仅恢复态允许回放状态快照".to_string(),
            ));
        }
        let staged_values = self.validate_snapshot_atomic(snapshot)?;
        let mut final_values = staged_values;
        let mut replayed_event_count = 0usize;
        if replay_pending_events {
            for event in &self.pending_events {
                let validated = event.validate_against_tree(&self.tree)?;
                let path = self
                    .tree
                    .key_path_for_address(event.address)
                    .ok_or_else(|| {
                        AuParamTreeError::ParameterNotFound(format!("{:#018x}", event.address))
                    })?;
                final_values.insert(path.to_string(), validated);
                replayed_event_count += 1;
            }
        }
        let state_digest = AuFullStateSnapshot::compute_checksum(
            self.tree.component_id(),
            snapshot.snapshot_seq,
            snapshot.sample_rate_hz,
            snapshot.tree_digest,
            &final_values,
        );
        self.values = final_values;
        self.last_verified_snapshot = Some(snapshot.clone());
        self.pending_events.clear();
        self.connection_state = AuSandboxConnectionState::Connected;
        let attempt_count = self.recovery_attempts;
        self.recovery_attempts = 0;
        self.last_disconnect_reason = None;
        if snapshot.snapshot_seq >= self.next_snapshot_seq {
            self.next_snapshot_seq = snapshot.snapshot_seq.saturating_add(1);
        }
        Ok(AuRecoveryReport {
            snapshot_seq: snapshot.snapshot_seq,
            applied_param_count: snapshot.entries.len(),
            replayed_event_count,
            attempt_count,
            state_digest,
        })
    }

    pub fn mark_faulted(&mut self, reason: AuSandboxDisconnectReason) {
        self.connection_state = AuSandboxConnectionState::Faulted;
        self.last_disconnect_reason = Some(reason);
    }

    fn validate_snapshot_atomic(
        &self,
        snapshot: &AuFullStateSnapshot,
    ) -> Result<BTreeMap<String, f32>, AuParamTreeError> {
        snapshot.verify_checksum()?;
        if snapshot.component_id != self.tree.component_id() {
            return Err(AuParamTreeError::SnapshotValidationFailed(format!(
                "组件标识不匹配: 期望 {}，实际 {}",
                self.tree.component_id(),
                snapshot.component_id
            )));
        }
        let expected_digest = self.tree.tree_digest();
        if snapshot.tree_digest != expected_digest {
            return Err(AuParamTreeError::DigestMismatch {
                expected: expected_digest,
                actual: snapshot.tree_digest,
            });
        }
        if !snapshot.sample_rate_hz.is_finite() || snapshot.sample_rate_hz <= 0.0 {
            return Err(AuParamTreeError::SnapshotValidationFailed(
                "快照采样率非法".to_string(),
            ));
        }
        let mut staged = BTreeMap::new();
        for (path, raw_value) in &snapshot.entries {
            let entry = self.tree.resolve_by_key_path(path)?;
            let validated =
                entry
                    .definition
                    .validate_value(path, *raw_value, self.tree.policy())?;
            staged.insert(path.clone(), validated);
        }
        for path in self.values.keys() {
            if !staged.contains_key(path) {
                return Err(AuParamTreeError::SnapshotValidationFailed(format!(
                    "状态快照缺少必填参数: {path}"
                )));
            }
        }
        Ok(staged)
    }
}

fn validate_component_id(id: &str) -> Result<(), AuParamTreeError> {
    if id.is_empty() || id.len() > MAX_COMPONENT_ID_BYTES {
        return Err(AuParamTreeError::InvalidIdentifier(
            "组件标识长度必须介于 1 到 128 字节之间".to_string(),
        ));
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
    {
        return Err(AuParamTreeError::InvalidIdentifier(
            "组件标识仅允许 ASCII 字母、数字、点、下划线和连字符".to_string(),
        ));
    }
    Ok(())
}

fn validate_identifier(ident: &str) -> Result<(), AuParamTreeError> {
    if ident.is_empty() {
        return Err(AuParamTreeError::InvalidIdentifier(
            "节点标识符不能为空".to_string(),
        ));
    }
    if ident.len() > MAX_KEY_PATH_BYTES {
        return Err(AuParamTreeError::InvalidIdentifier(
            "节点标识符长度超出上限".to_string(),
        ));
    }
    if !ident
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(AuParamTreeError::InvalidIdentifier(format!(
            "节点标识符 {ident} 仅允许 ASCII 字母、数字、下划线和连字符"
        )));
    }
    Ok(())
}

fn validate_key_path(key_path: &str) -> Result<(), AuParamTreeError> {
    if key_path.is_empty() || key_path.len() > MAX_KEY_PATH_BYTES {
        return Err(AuParamTreeError::InvalidKeyPath(
            "键路径长度必须介于 1 到 256 字节之间".to_string(),
        ));
    }
    for segment in key_path.split('.') {
        validate_identifier(segment)?;
    }
    Ok(())
}

fn normalize_parent_path(parent_path: &str) -> Result<String, AuParamTreeError> {
    if parent_path.is_empty() {
        return Ok(String::new());
    }
    validate_key_path(parent_path)?;
    Ok(parent_path.to_string())
}

fn join_key_path(parent_key: &str, identifier: &str) -> Result<String, AuParamTreeError> {
    let joined = if parent_key.is_empty() {
        identifier.to_string()
    } else {
        format!("{parent_key}.{identifier}")
    };
    if joined.len() > MAX_KEY_PATH_BYTES {
        return Err(AuParamTreeError::InvalidKeyPath(
            "拼接后的键路径长度超出上限".to_string(),
        ));
    }
    Ok(joined)
}

fn is_near_integer(value: f32) -> bool {
    (value - value.round()).abs() <= INDEXED_INT_EPSILON
}

fn is_boolean_value(value: f32) -> bool {
    (value - 0.0).abs() <= INDEXED_INT_EPSILON || (value - 1.0).abs() <= INDEXED_INT_EPSILON
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash_bytes(&mut hash, bytes);
    hash
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        hash_byte(hash, byte);
    }
}

fn hash_byte(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(FNV_PRIME);
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, AuParamTreeError> {
    let end = offset
        .checked_add(2)
        .ok_or_else(|| AuParamTreeError::InvalidWireFormat("读取 u16 偏移溢出".to_string()))?;
    let slice = bytes
        .get(offset..end)
        .ok_or_else(|| AuParamTreeError::InvalidWireFormat("读取 u16 数据截断".to_string()))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, AuParamTreeError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| AuParamTreeError::InvalidWireFormat("读取 u32 偏移溢出".to_string()))?;
    let slice = bytes
        .get(offset..end)
        .ok_or_else(|| AuParamTreeError::InvalidWireFormat("读取 u32 数据截断".to_string()))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, AuParamTreeError> {
    let end = offset
        .checked_add(8)
        .ok_or_else(|| AuParamTreeError::InvalidWireFormat("读取 u64 偏移溢出".to_string()))?;
    let slice = bytes
        .get(offset..end)
        .ok_or_else(|| AuParamTreeError::InvalidWireFormat("读取 u64 数据截断".to_string()))?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_i64_le(bytes: &[u8], offset: usize) -> Result<i64, AuParamTreeError> {
    let end = offset
        .checked_add(8)
        .ok_or_else(|| AuParamTreeError::InvalidWireFormat("读取 i64 偏移溢出".to_string()))?;
    let slice = bytes
        .get(offset..end)
        .ok_or_else(|| AuParamTreeError::InvalidWireFormat("读取 i64 数据截断".to_string()))?;
    Ok(i64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

#[cfg(test)]
mod tests;
