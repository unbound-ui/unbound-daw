use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const ENVELOPE_MAGIC: [u8; 4] = *b"CLSC";
const ENVELOPE_FORMAT_VERSION: u16 = 1;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClapStateContextType {
    ForProject,
    ForPreset,
    ForDuplicate,
}

impl ClapStateContextType {
    pub fn as_clap_code(self) -> u32 {
        match self {
            Self::ForProject => 1,
            Self::ForPreset => 2,
            Self::ForDuplicate => 3,
        }
    }

    pub fn from_clap_code(code: u32) -> Result<Self, StateContextError> {
        match code {
            1 => Ok(Self::ForProject),
            2 => Ok(Self::ForPreset),
            3 => Ok(Self::ForDuplicate),
            other => Err(StateContextError::InvalidContextCode(other)),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ForProject => "工程上下文",
            Self::ForPreset => "预设上下文",
            Self::ForDuplicate => "复制上下文",
        }
    }

    pub fn allows_scope(self, scope: StateScope) -> bool {
        match self {
            Self::ForProject => true,
            Self::ForPreset => matches!(
                scope,
                StateScope::MusicalParam | StateScope::ModulationMatrix
            ),
            Self::ForDuplicate => matches!(
                scope,
                StateScope::MusicalParam
                    | StateScope::ModulationMatrix
                    | StateScope::InstanceRuntime
                    | StateScope::UiLayout
            ),
        }
    }

    pub fn allowed_scopes(self) -> BTreeSet<StateScope> {
        let mut set = BTreeSet::new();
        for scope in StateScope::all() {
            if self.allows_scope(scope) {
                set.insert(scope);
            }
        }
        set
    }

    pub fn is_isolated_from(self, other: Self) -> bool {
        self != other
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StateScope {
    MusicalParam,
    ModulationMatrix,
    InstanceRuntime,
    ProjectBinding,
    SessionUniqueToken,
    UiLayout,
}

impl StateScope {
    pub fn all() -> [Self; 6] {
        [
            Self::MusicalParam,
            Self::ModulationMatrix,
            Self::InstanceRuntime,
            Self::ProjectBinding,
            Self::SessionUniqueToken,
            Self::UiLayout,
        ]
    }

    pub fn as_code(self) -> u8 {
        match self {
            Self::MusicalParam => 1,
            Self::ModulationMatrix => 2,
            Self::InstanceRuntime => 3,
            Self::ProjectBinding => 4,
            Self::SessionUniqueToken => 5,
            Self::UiLayout => 6,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, StateContextError> {
        match code {
            1 => Ok(Self::MusicalParam),
            2 => Ok(Self::ModulationMatrix),
            3 => Ok(Self::InstanceRuntime),
            4 => Ok(Self::ProjectBinding),
            5 => Ok(Self::SessionUniqueToken),
            6 => Ok(Self::UiLayout),
            other => Err(StateContextError::CorruptEnvelope(format!(
                "无法识别的状态作用域编码：{}",
                other
            ))),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MusicalParam => "音频参数",
            Self::ModulationMatrix => "调制矩阵",
            Self::InstanceRuntime => "实例运行态",
            Self::ProjectBinding => "工程绑定",
            Self::SessionUniqueToken => "会话唯一令牌",
            Self::UiLayout => "界面布局",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StateSchemaVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl StateSchemaVersion {
    pub fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn is_compatible_with(self, host_version: Self) -> bool {
        self.major == host_version.major && self.minor <= host_version.minor
    }
}

impl fmt::Display for StateSchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateEntry {
    pub key: String,
    pub scope: StateScope,
    pub payload: Vec<u8>,
    pub version: StateSchemaVersion,
}

impl StateEntry {
    pub fn new(
        key: impl Into<String>,
        scope: StateScope,
        payload: Vec<u8>,
        version: StateSchemaVersion,
    ) -> Result<Self, StateContextError> {
        let key_string = key.into();
        if key_string.trim().is_empty() {
            return Err(StateContextError::EmptyKey);
        }
        Ok(Self {
            key: key_string,
            scope,
            payload,
            version,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateSnapshot {
    pub context: ClapStateContextType,
    pub schema_version: StateSchemaVersion,
    pub checksum: u64,
    pub entries: BTreeMap<String, StateEntry>,
}

impl StateSnapshot {
    pub fn compute_checksum(
        context: ClapStateContextType,
        schema_version: StateSchemaVersion,
        entries: &BTreeMap<String, StateEntry>,
    ) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_update(hash, &context.as_clap_code().to_le_bytes());
        hash = fnv_update(hash, &schema_version.major.to_le_bytes());
        hash = fnv_update(hash, &schema_version.minor.to_le_bytes());
        hash = fnv_update(hash, &schema_version.patch.to_le_bytes());
        for (key, entry) in entries {
            hash = fnv_update(hash, &(key.len() as u32).to_le_bytes());
            hash = fnv_update(hash, key.as_bytes());
            hash = fnv_update(hash, &[entry.scope.as_code()]);
            hash = fnv_update(hash, &entry.version.major.to_le_bytes());
            hash = fnv_update(hash, &entry.version.minor.to_le_bytes());
            hash = fnv_update(hash, &entry.version.patch.to_le_bytes());
            hash = fnv_update(hash, &(entry.payload.len() as u32).to_le_bytes());
            hash = fnv_update(hash, &entry.payload);
        }
        hash
    }

    pub fn verify_integrity(&self) -> Result<(), StateContextError> {
        let computed = Self::compute_checksum(self.context, self.schema_version, &self.entries);
        if computed != self.checksum {
            return Err(StateContextError::ChecksumMismatch {
                recorded: self.checksum,
                computed,
            });
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, StateContextError> {
        self.verify_integrity()?;
        let mut out = Vec::new();
        out.extend_from_slice(&ENVELOPE_MAGIC);
        out.extend_from_slice(&ENVELOPE_FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&self.context.as_clap_code().to_le_bytes());
        out.extend_from_slice(&self.schema_version.major.to_le_bytes());
        out.extend_from_slice(&self.schema_version.minor.to_le_bytes());
        out.extend_from_slice(&self.schema_version.patch.to_le_bytes());
        out.extend_from_slice(&self.checksum.to_le_bytes());
        let entry_count =
            u32::try_from(self.entries.len()).map_err(|_| StateContextError::CapacityExceeded {
                limit: u32::MAX as usize,
                actual: self.entries.len(),
            })?;
        out.extend_from_slice(&entry_count.to_le_bytes());
        for (key, entry) in &self.entries {
            let key_bytes = key.as_bytes();
            let key_len = u32::try_from(key_bytes.len()).map_err(|_| {
                StateContextError::CorruptEnvelope("状态键长度超出编码上限".to_string())
            })?;
            let payload_len = u32::try_from(entry.payload.len()).map_err(|_| {
                StateContextError::CorruptEnvelope("状态负载长度超出编码上限".to_string())
            })?;
            out.extend_from_slice(&key_len.to_le_bytes());
            out.extend_from_slice(key_bytes);
            out.push(entry.scope.as_code());
            out.extend_from_slice(&entry.version.major.to_le_bytes());
            out.extend_from_slice(&entry.version.minor.to_le_bytes());
            out.extend_from_slice(&entry.version.patch.to_le_bytes());
            out.extend_from_slice(&payload_len.to_le_bytes());
            out.extend_from_slice(&entry.payload);
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, StateContextError> {
        let mut cursor = ByteCursor::new(bytes);
        let magic = cursor.read_exact(4)?;
        if magic != ENVELOPE_MAGIC {
            return Err(StateContextError::CorruptEnvelope(
                "状态封包魔数不匹配".to_string(),
            ));
        }
        let format_version = cursor.read_u16()?;
        if format_version != ENVELOPE_FORMAT_VERSION {
            return Err(StateContextError::UnsupportedFormatVersion(format_version));
        }
        let context_code = cursor.read_u32()?;
        let context = ClapStateContextType::from_clap_code(context_code)?;
        let major = cursor.read_u16()?;
        let minor = cursor.read_u16()?;
        let patch = cursor.read_u16()?;
        let schema_version = StateSchemaVersion::new(major, minor, patch);
        let checksum = cursor.read_u64()?;
        let entry_count = cursor.read_u32()? as usize;
        let mut entries = BTreeMap::new();
        for _ in 0..entry_count {
            let key_len = cursor.read_u32()? as usize;
            let key_bytes = cursor.read_exact(key_len)?;
            let key = String::from_utf8(key_bytes.to_vec()).map_err(|_| {
                StateContextError::CorruptEnvelope("状态键不是有效的 UTF-8 字符串".to_string())
            })?;
            if key.trim().is_empty() {
                return Err(StateContextError::EmptyKey);
            }
            let scope = StateScope::from_code(cursor.read_u8()?)?;
            if !context.allows_scope(scope) {
                return Err(StateContextError::ScopeForbiddenForContext {
                    context,
                    scope,
                    key,
                });
            }
            let e_major = cursor.read_u16()?;
            let e_minor = cursor.read_u16()?;
            let e_patch = cursor.read_u16()?;
            let payload_len = cursor.read_u32()? as usize;
            let payload = cursor.read_exact(payload_len)?.to_vec();
            let entry = StateEntry {
                key: key.clone(),
                scope,
                payload,
                version: StateSchemaVersion::new(e_major, e_minor, e_patch),
            };
            entries.insert(key, entry);
        }
        if cursor.remaining() != 0 {
            return Err(StateContextError::CorruptEnvelope(
                "状态封包末尾存在未解析字节".to_string(),
            ));
        }
        let snapshot = Self {
            context,
            schema_version,
            checksum,
            entries,
        };
        snapshot.verify_integrity()?;
        Ok(snapshot)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollbackPolicy {
    pub allow_minor_downgrade: bool,
    pub allow_major_rollback: bool,
    pub max_retained_revisions: usize,
}

impl Default for RollbackPolicy {
    fn default() -> Self {
        Self {
            allow_minor_downgrade: true,
            allow_major_rollback: false,
            max_retained_revisions: 16,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateContextError {
    InvalidContextCode(u32),
    CrossContextIsolationViolation {
        source: ClapStateContextType,
        target: ClapStateContextType,
        key: String,
    },
    ScopeForbiddenForContext {
        context: ClapStateContextType,
        scope: StateScope,
        key: String,
    },
    EmptyKey,
    ChecksumMismatch {
        recorded: u64,
        computed: u64,
    },
    CorruptEnvelope(String),
    UnsupportedFormatVersion(u16),
    IncompatibleSchemaVersion {
        snapshot: StateSchemaVersion,
        host: StateSchemaVersion,
    },
    RollbackVersionRejected {
        current: StateSchemaVersion,
        target: StateSchemaVersion,
    },
    RollbackRevisionNotFound(u64),
    EmptyRevisionHistory,
    CapacityExceeded {
        limit: usize,
        actual: usize,
    },
}

impl fmt::Display for StateContextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidContextCode(code) => {
                write!(f, "无效的 CLAP 状态上下文编码：{}", code)
            }
            Self::CrossContextIsolationViolation {
                source,
                target,
                key,
            } => write!(
                f,
                "跨上下文状态隔离违规：禁止将{}（键 {}）直接载入{}",
                source.label_zh(),
                key,
                target.label_zh()
            ),
            Self::ScopeForbiddenForContext {
                context,
                scope,
                key,
            } => write!(
                f,
                "{}禁止包含{}作用域数据（键 {}）",
                context.label_zh(),
                scope.label_zh(),
                key
            ),
            Self::EmptyKey => write!(f, "状态条目键名不能为空"),
            Self::ChecksumMismatch { recorded, computed } => write!(
                f,
                "状态校验和不匹配：记录值 {:#018x}，计算值 {:#018x}",
                recorded, computed
            ),
            Self::CorruptEnvelope(reason) => write!(f, "状态封包已损坏：{}", reason),
            Self::UnsupportedFormatVersion(version) => {
                write!(f, "不支持的状态封包格式版本：{}", version)
            }
            Self::IncompatibleSchemaVersion { snapshot, host } => write!(
                f,
                "状态架构版本不兼容：快照版本 {}，宿主版本 {}",
                snapshot, host
            ),
            Self::RollbackVersionRejected { current, target } => {
                write!(f, "回退策略拒绝从版本 {} 回退至版本 {}", current, target)
            }
            Self::RollbackRevisionNotFound(revision_id) => {
                write!(f, "未找到指定的回退修订编号：{}", revision_id)
            }
            Self::EmptyRevisionHistory => write!(f, "当前没有可用的历史修订记录用于回退"),
            Self::CapacityExceeded { limit, actual } => {
                write!(f, "状态条目数量超出上限：上限 {}，实际 {}", limit, actual)
            }
        }
    }
}

impl Error for StateContextError {}

#[derive(Debug, Clone)]
pub struct StateContextManager {
    host_version: StateSchemaVersion,
    rollback_policy: RollbackPolicy,
    history: BTreeMap<u64, StateSnapshot>,
    next_revision_id: u64,
    isolated_keys: BTreeSet<String>,
}

impl StateContextManager {
    pub fn new(host_version: StateSchemaVersion, rollback_policy: RollbackPolicy) -> Self {
        Self {
            host_version,
            rollback_policy,
            history: BTreeMap::new(),
            next_revision_id: 1,
            isolated_keys: BTreeSet::new(),
        }
    }

    pub fn host_version(&self) -> StateSchemaVersion {
        self.host_version
    }

    pub fn set_host_version(&mut self, version: StateSchemaVersion) {
        self.host_version = version;
    }

    pub fn revision_count(&self) -> usize {
        self.history.len()
    }

    pub fn isolated_keys(&self) -> &BTreeSet<String> {
        &self.isolated_keys
    }

    pub fn isolation_matrix(&self) -> BTreeMap<ClapStateContextType, BTreeSet<StateScope>> {
        let mut matrix = BTreeMap::new();
        matrix.insert(
            ClapStateContextType::ForProject,
            ClapStateContextType::ForProject.allowed_scopes(),
        );
        matrix.insert(
            ClapStateContextType::ForPreset,
            ClapStateContextType::ForPreset.allowed_scopes(),
        );
        matrix.insert(
            ClapStateContextType::ForDuplicate,
            ClapStateContextType::ForDuplicate.allowed_scopes(),
        );
        matrix
    }

    pub fn save_for_context(
        &mut self,
        context: ClapStateContextType,
        entries: BTreeMap<String, StateEntry>,
    ) -> Result<(u64, StateSnapshot), StateContextError> {
        for (key, entry) in &entries {
            if key.trim().is_empty() || entry.key.trim().is_empty() {
                return Err(StateContextError::EmptyKey);
            }
            if !context.allows_scope(entry.scope) {
                return Err(StateContextError::ScopeForbiddenForContext {
                    context,
                    scope: entry.scope,
                    key: key.clone(),
                });
            }
            if entry.version > self.host_version
                || !entry.version.is_compatible_with(self.host_version)
            {
                return Err(StateContextError::IncompatibleSchemaVersion {
                    snapshot: entry.version,
                    host: self.host_version,
                });
            }
        }
        let checksum = StateSnapshot::compute_checksum(context, self.host_version, &entries);
        let snapshot = StateSnapshot {
            context,
            schema_version: self.host_version,
            checksum,
            entries,
        };
        let revision_id = self.record_revision(snapshot.clone());
        Ok((revision_id, snapshot))
    }

    pub fn project_with_isolation(
        &mut self,
        source: &StateSnapshot,
        target_context: ClapStateContextType,
    ) -> Result<(u64, StateSnapshot), StateContextError> {
        source.verify_integrity()?;
        let mut projected_entries = BTreeMap::new();
        for (key, entry) in &source.entries {
            if target_context.allows_scope(entry.scope) {
                projected_entries.insert(key.clone(), entry.clone());
            } else {
                self.isolated_keys.insert(key.clone());
            }
        }
        let checksum = StateSnapshot::compute_checksum(
            target_context,
            source.schema_version,
            &projected_entries,
        );
        let snapshot = StateSnapshot {
            context: target_context,
            schema_version: source.schema_version,
            checksum,
            entries: projected_entries,
        };
        let revision_id = self.record_revision(snapshot.clone());
        Ok((revision_id, snapshot))
    }

    pub fn load_for_context(
        &self,
        snapshot: &StateSnapshot,
        target_context: ClapStateContextType,
    ) -> Result<BTreeMap<String, StateEntry>, StateContextError> {
        snapshot.verify_integrity()?;
        if snapshot.context.is_isolated_from(target_context) {
            let sample_key = snapshot
                .entries
                .keys()
                .next()
                .cloned()
                .unwrap_or_else(|| "无键".to_string());
            return Err(StateContextError::CrossContextIsolationViolation {
                source: snapshot.context,
                target: target_context,
                key: sample_key,
            });
        }
        if !snapshot
            .schema_version
            .is_compatible_with(self.host_version)
        {
            return Err(StateContextError::IncompatibleSchemaVersion {
                snapshot: snapshot.schema_version,
                host: self.host_version,
            });
        }
        for (key, entry) in &snapshot.entries {
            if !target_context.allows_scope(entry.scope) {
                return Err(StateContextError::ScopeForbiddenForContext {
                    context: target_context,
                    scope: entry.scope,
                    key: key.clone(),
                });
            }
        }
        Ok(snapshot.entries.clone())
    }

    pub fn rollback_to_revision(
        &mut self,
        revision_id: u64,
    ) -> Result<StateSnapshot, StateContextError> {
        if self.history.is_empty() {
            return Err(StateContextError::EmptyRevisionHistory);
        }
        let snapshot = self
            .history
            .get(&revision_id)
            .cloned()
            .ok_or(StateContextError::RollbackRevisionNotFound(revision_id))?;
        snapshot.verify_integrity()?;
        self.check_rollback_allowed(self.host_version, snapshot.schema_version)?;
        self.host_version = snapshot.schema_version;
        Ok(snapshot)
    }

    pub fn rollback_to_version(
        &mut self,
        target_version: StateSchemaVersion,
    ) -> Result<StateSnapshot, StateContextError> {
        if self.history.is_empty() {
            return Err(StateContextError::EmptyRevisionHistory);
        }
        self.check_rollback_allowed(self.host_version, target_version)?;
        let matched = self
            .history
            .iter()
            .rev()
            .find(|(_, snap)| snap.schema_version == target_version)
            .map(|(rev_id, snap)| (*rev_id, snap.clone()));
        match matched {
            Some((_rev_id, snapshot)) => {
                snapshot.verify_integrity()?;
                self.host_version = snapshot.schema_version;
                Ok(snapshot)
            }
            None => Err(StateContextError::RollbackVersionRejected {
                current: self.host_version,
                target: target_version,
            }),
        }
    }

    fn check_rollback_allowed(
        &self,
        current: StateSchemaVersion,
        target: StateSchemaVersion,
    ) -> Result<(), StateContextError> {
        if target.major != current.major && !self.rollback_policy.allow_major_rollback {
            return Err(StateContextError::RollbackVersionRejected { current, target });
        }
        if target.major == current.major
            && target.minor < current.minor
            && !self.rollback_policy.allow_minor_downgrade
        {
            return Err(StateContextError::RollbackVersionRejected { current, target });
        }
        Ok(())
    }

    fn record_revision(&mut self, snapshot: StateSnapshot) -> u64 {
        let rev = self.next_revision_id;
        self.next_revision_id = self.next_revision_id.saturating_add(1);
        self.history.insert(rev, snapshot);
        while self.rollback_policy.max_retained_revisions > 0
            && self.history.len() > self.rollback_policy.max_retained_revisions
        {
            if let Some(oldest_key) = self.history.keys().next().copied() {
                self.history.remove(&oldest_key);
            }
        }
        rev
    }
}

fn fnv_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

struct ByteCursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> ByteCursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.offset)
    }

    fn read_exact(&mut self, len: usize) -> Result<&'a [u8], StateContextError> {
        let end = self.offset.checked_add(len).ok_or_else(|| {
            StateContextError::CorruptEnvelope("读取封包字段时发生长度溢出".to_string())
        })?;
        if end > self.bytes.len() {
            return Err(StateContextError::CorruptEnvelope(
                "状态封包长度不足，数据被截断".to_string(),
            ));
        }
        let slice = &self.bytes[self.offset..end];
        self.offset = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, StateContextError> {
        Ok(self.read_exact(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16, StateContextError> {
        let slice = self.read_exact(2)?;
        Ok(u16::from_le_bytes([slice[0], slice[1]]))
    }

    fn read_u32(&mut self) -> Result<u32, StateContextError> {
        let slice = self.read_exact(4)?;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn read_u64(&mut self) -> Result<u64, StateContextError> {
        let slice = self.read_exact(8)?;
        Ok(u64::from_le_bytes([
            slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
        ]))
    }
}

#[cfg(test)]
mod tests;
