use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_str(hash: u64, text: &str) -> u64 {
    let len_bytes = (text.len() as u64).to_le_bytes();
    let h = fnv1a_update(hash, &len_bytes);
    fnv1a_update(h, text.as_bytes())
}

fn normalize_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl ChunkVersion {
    pub fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn is_zero(self) -> bool {
        self.major == 0 && self.minor == 0 && self.patch == 0
    }

    pub fn is_compatible_with(self, other: Self) -> bool {
        self.major == other.major
    }

    pub fn format_dotted(self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }

    fn feed_hash(self, hash: u64) -> u64 {
        let mut h = fnv1a_update(hash, &self.major.to_le_bytes());
        h = fnv1a_update(h, &self.minor.to_le_bytes());
        fnv1a_update(h, &self.patch.to_le_bytes())
    }
}

impl fmt::Display for ChunkVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Bool,
    Int,
    Float,
    Text,
    Bytes,
}

impl FieldKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bool => "布尔值",
            Self::Int => "整数",
            Self::Float => "浮点数",
            Self::Text => "文本",
            Self::Bytes => "字节数组",
        }
    }

    fn tag_byte(self) -> u8 {
        match self {
            Self::Bool => 1,
            Self::Int => 2,
            Self::Float => 3,
            Self::Text => 4,
            Self::Bytes => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Bytes(Vec<u8>),
}

impl FieldValue {
    pub fn kind(&self) -> FieldKind {
        match self {
            Self::Bool(_) => FieldKind::Bool,
            Self::Int(_) => FieldKind::Int,
            Self::Float(_) => FieldKind::Float,
            Self::Text(_) => FieldKind::Text,
            Self::Bytes(_) => FieldKind::Bytes,
        }
    }

    pub fn validate_finite(&self, key: &str) -> Result<(), MigrateSpecError> {
        if let Self::Float(v) = self
            && !v.is_finite()
        {
            return Err(MigrateSpecError::NonFiniteValue {
                field: key.to_string(),
            });
        }
        Ok(())
    }

    fn feed_hash(&self, hash: u64) -> u64 {
        let mut h = fnv1a_update(hash, &[self.kind().tag_byte()]);
        match self {
            Self::Bool(v) => fnv1a_update(h, &[u8::from(*v)]),
            Self::Int(v) => fnv1a_update(h, &v.to_le_bytes()),
            Self::Float(v) => {
                let norm = normalize_f64(*v);
                fnv1a_update(h, &norm.to_bits().to_le_bytes())
            }
            Self::Text(v) => fnv1a_str(h, v),
            Self::Bytes(v) => {
                h = fnv1a_update(h, &(v.len() as u64).to_le_bytes());
                fnv1a_update(h, v)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChunkFieldDef {
    pub key: String,
    pub kind: FieldKind,
    pub required: bool,
    pub default_value: Option<FieldValue>,
    pub min_version: ChunkVersion,
    pub deprecated_at: Option<ChunkVersion>,
}

impl ChunkFieldDef {
    pub fn validate(&self) -> Result<(), MigrateSpecError> {
        if self.key.trim().is_empty() {
            return Err(MigrateSpecError::EmptyIdentifier {
                label: "字段键名".to_string(),
            });
        }
        if let Some(default_val) = &self.default_value {
            default_val.validate_finite(&self.key)?;
            if default_val.kind() != self.kind {
                return Err(MigrateSpecError::FieldTypeMismatch {
                    key: self.key.clone(),
                    expected: self.kind.label_zh().to_string(),
                    actual: default_val.kind().label_zh().to_string(),
                });
            }
        }
        if let Some(deprecated) = self.deprecated_at
            && deprecated < self.min_version
        {
            return Err(MigrateSpecError::InvalidVersionOrder {
                from: self.min_version,
                to: deprecated,
                context: format!("字段 {} 的弃用版本早于引入版本", self.key),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChunkSchema {
    pub plugin_id: String,
    pub version: ChunkVersion,
    pub fields: BTreeMap<String, ChunkFieldDef>,
}

impl ChunkSchema {
    pub fn validate(&self) -> Result<(), MigrateSpecError> {
        if self.plugin_id.trim().is_empty() {
            return Err(MigrateSpecError::EmptyIdentifier {
                label: "插件标识".to_string(),
            });
        }
        if self.version.is_zero() {
            return Err(MigrateSpecError::ZeroVersion {
                context: "模式定义版本".to_string(),
            });
        }
        for (map_key, def) in &self.fields {
            if map_key != &def.key {
                return Err(MigrateSpecError::SchemaKeyMismatch {
                    map_key: map_key.clone(),
                    def_key: def.key.clone(),
                });
            }
            def.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MigrationStepOp {
    AddDefault {
        key: String,
        value: FieldValue,
    },
    RenameField {
        from_key: String,
        to_key: String,
    },
    RemoveField {
        key: String,
    },
    ScaleNumeric {
        key: String,
        factor: f64,
        offset: f64,
    },
    ClampInt {
        key: String,
        min: i64,
        max: i64,
    },
    CoerceTextDefault {
        key: String,
        fallback: String,
    },
}

impl MigrationStepOp {
    pub fn validate(&self) -> Result<(), MigrateSpecError> {
        match self {
            Self::AddDefault { key, value } => {
                if key.trim().is_empty() {
                    return Err(MigrateSpecError::EmptyIdentifier {
                        label: "新增缺省字段键名".to_string(),
                    });
                }
                value.validate_finite(key)
            }
            Self::RenameField { from_key, to_key } => {
                if from_key.trim().is_empty() || to_key.trim().is_empty() {
                    return Err(MigrateSpecError::EmptyIdentifier {
                        label: "重命名字段键名".to_string(),
                    });
                }
                if from_key == to_key {
                    return Err(MigrateSpecError::InvalidStepOperation {
                        detail: format!("重命名源键与目标键相同：{}", from_key),
                    });
                }
                Ok(())
            }
            Self::RemoveField { key } => {
                if key.trim().is_empty() {
                    return Err(MigrateSpecError::EmptyIdentifier {
                        label: "移除字段键名".to_string(),
                    });
                }
                Ok(())
            }
            Self::ScaleNumeric {
                key,
                factor,
                offset,
            } => {
                if key.trim().is_empty() {
                    return Err(MigrateSpecError::EmptyIdentifier {
                        label: "缩放字段键名".to_string(),
                    });
                }
                if !factor.is_finite() || !offset.is_finite() {
                    return Err(MigrateSpecError::NonFiniteValue { field: key.clone() });
                }
                Ok(())
            }
            Self::ClampInt { key, min, max } => {
                if key.trim().is_empty() {
                    return Err(MigrateSpecError::EmptyIdentifier {
                        label: "钳位字段键名".to_string(),
                    });
                }
                if min > max {
                    return Err(MigrateSpecError::InvalidRange {
                        field: key.clone(),
                        min: *min,
                        max: *max,
                    });
                }
                Ok(())
            }
            Self::CoerceTextDefault { key, fallback: _ } => {
                if key.trim().is_empty() {
                    return Err(MigrateSpecError::EmptyIdentifier {
                        label: "文本回填字段键名".to_string(),
                    });
                }
                Ok(())
            }
        }
    }

    pub fn is_lossy(&self) -> bool {
        matches!(self, Self::RemoveField { .. } | Self::ClampInt { .. })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationStepSpec {
    pub step_id: String,
    pub from_version: ChunkVersion,
    pub to_version: ChunkVersion,
    pub reversible: bool,
    pub ops: Vec<MigrationStepOp>,
    pub rollback_ops: Vec<MigrationStepOp>,
}

impl MigrationStepSpec {
    pub fn validate(&self) -> Result<(), MigrateSpecError> {
        if self.step_id.trim().is_empty() {
            return Err(MigrateSpecError::EmptyIdentifier {
                label: "迁移步骤标识".to_string(),
            });
        }
        if self.to_version <= self.from_version {
            return Err(MigrateSpecError::InvalidVersionOrder {
                from: self.from_version,
                to: self.to_version,
                context: format!("步骤 {} 目标版本必须严格高于源版本", self.step_id),
            });
        }
        if self.ops.is_empty() {
            return Err(MigrateSpecError::EmptyStepOperations {
                step_id: self.step_id.clone(),
            });
        }
        for op in &self.ops {
            op.validate()?;
        }
        for op in &self.rollback_ops {
            op.validate()?;
        }
        if self.reversible
            && self.ops.iter().any(MigrationStepOp::is_lossy)
            && self.rollback_ops.is_empty()
        {
            return Err(MigrateSpecError::MissingRollbackOperations {
                step_id: self.step_id.clone(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationChain {
    pub plugin_id: String,
    pub steps: Vec<MigrationStepSpec>,
}

impl MigrationChain {
    pub fn validate(&self) -> Result<(), MigrateSpecError> {
        if self.plugin_id.trim().is_empty() {
            return Err(MigrateSpecError::EmptyIdentifier {
                label: "迁移链插件标识".to_string(),
            });
        }
        let mut seen_ids = BTreeSet::new();
        let mut seen_sources = BTreeSet::new();
        for step in &self.steps {
            step.validate()?;
            if !seen_ids.insert(step.step_id.clone()) {
                return Err(MigrateSpecError::DuplicateStepId {
                    step_id: step.step_id.clone(),
                });
            }
            if !seen_sources.insert(step.from_version) {
                return Err(MigrateSpecError::DuplicateSourceVersion {
                    version: step.from_version,
                });
            }
        }
        self.detect_cycles()?;
        Ok(())
    }

    fn detect_cycles(&self) -> Result<(), MigrateSpecError> {
        let mut edge_map = BTreeMap::new();
        for step in &self.steps {
            edge_map.insert(step.from_version, step.to_version);
        }
        for step in &self.steps {
            let mut visited = BTreeSet::new();
            let mut cursor = step.from_version;
            while let Some(&next) = edge_map.get(&cursor) {
                if !visited.insert(cursor) {
                    return Err(MigrateSpecError::CycleDetected { version: cursor });
                }
                cursor = next;
            }
        }
        Ok(())
    }

    pub fn plan_path(
        &self,
        from: ChunkVersion,
        to: ChunkVersion,
    ) -> Result<Vec<&MigrationStepSpec>, MigrateSpecError> {
        self.validate()?;
        if from == to {
            return Ok(Vec::new());
        }
        if to < from {
            return Err(MigrateSpecError::InvalidVersionOrder {
                from,
                to,
                context: "前向迁移不支持降级，请使用安全回滚接口".to_string(),
            });
        }
        let mut by_from = BTreeMap::new();
        for step in &self.steps {
            by_from.insert(step.from_version, step);
        }
        let mut path = Vec::new();
        let mut cursor = from;
        while cursor < to {
            let Some(&step) = by_from.get(&cursor) else {
                return Err(MigrateSpecError::BrokenMigrationPath { from, to });
            };
            if step.to_version > to {
                return Err(MigrateSpecError::BrokenMigrationPath { from, to });
            }
            path.push(step);
            cursor = step.to_version;
        }
        if cursor != to {
            return Err(MigrateSpecError::BrokenMigrationPath { from, to });
        }
        Ok(path)
    }

    pub fn plan_rollback_path(
        &self,
        current: ChunkVersion,
        target: ChunkVersion,
    ) -> Result<Vec<&MigrationStepSpec>, MigrateSpecError> {
        let forward = self.plan_path(target, current)?;
        let mut reverse = Vec::with_capacity(forward.len());
        for step in forward.into_iter().rev() {
            if !step.reversible {
                return Err(MigrateSpecError::IrreversibleStep {
                    step_id: step.step_id.clone(),
                });
            }
            reverse.push(step);
        }
        Ok(reverse)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StateChunk {
    pub plugin_id: String,
    pub version: ChunkVersion,
    pub fields: BTreeMap<String, FieldValue>,
    pub payload_checksum: u64,
}

impl StateChunk {
    pub fn new_sealed(
        plugin_id: String,
        version: ChunkVersion,
        fields: BTreeMap<String, FieldValue>,
    ) -> Result<Self, MigrateSpecError> {
        let mut chunk = Self {
            plugin_id,
            version,
            fields,
            payload_checksum: 0,
        };
        chunk.validate_fields()?;
        chunk.seal();
        Ok(chunk)
    }

    fn validate_fields(&self) -> Result<(), MigrateSpecError> {
        if self.plugin_id.trim().is_empty() {
            return Err(MigrateSpecError::EmptyIdentifier {
                label: "状态块插件标识".to_string(),
            });
        }
        if self.version.is_zero() {
            return Err(MigrateSpecError::ZeroVersion {
                context: "状态块版本号".to_string(),
            });
        }
        for (key, value) in &self.fields {
            if key.trim().is_empty() {
                return Err(MigrateSpecError::EmptyIdentifier {
                    label: "状态块字段键名".to_string(),
                });
            }
            value.validate_finite(key)?;
        }
        Ok(())
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_str(hash, &self.plugin_id);
        hash = self.version.feed_hash(hash);
        hash = fnv1a_update(hash, &(self.fields.len() as u64).to_le_bytes());
        for (key, value) in &self.fields {
            hash = fnv1a_str(hash, key);
            hash = value.feed_hash(hash);
        }
        hash
    }

    pub fn seal(&mut self) {
        self.payload_checksum = self.compute_checksum();
    }

    pub fn verify_integrity(&self) -> Result<(), MigrateSpecError> {
        self.validate_fields()?;
        let expected = self.compute_checksum();
        if self.payload_checksum != expected {
            return Err(MigrateSpecError::ChecksumMismatch {
                expected,
                actual: self.payload_checksum,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChunkSnapshot {
    pub chunk: StateChunk,
    pub source_version: ChunkVersion,
    pub target_version: ChunkVersion,
    pub snapshot_checksum: u64,
    pub reason: String,
}

impl ChunkSnapshot {
    pub fn capture(
        chunk: &StateChunk,
        target_version: ChunkVersion,
        reason: String,
    ) -> Result<Self, MigrateSpecError> {
        chunk.verify_integrity()?;
        let snapshot_checksum = chunk.compute_checksum();
        Ok(Self {
            chunk: chunk.clone(),
            source_version: chunk.version,
            target_version,
            snapshot_checksum,
            reason,
        })
    }

    pub fn verify(&self) -> Result<(), MigrateSpecError> {
        self.chunk.verify_integrity()?;
        if self.chunk.version != self.source_version {
            return Err(MigrateSpecError::SnapshotVersionMismatch {
                expected: self.source_version,
                actual: self.chunk.version,
            });
        }
        if self.chunk.payload_checksum != self.snapshot_checksum {
            return Err(MigrateSpecError::ChecksumMismatch {
                expected: self.snapshot_checksum,
                actual: self.chunk.payload_checksum,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationReport {
    pub from_version: ChunkVersion,
    pub to_version: ChunkVersion,
    pub applied_steps: Vec<String>,
    pub backfilled_keys: Vec<String>,
    pub removed_keys: Vec<String>,
    pub renamed_pairs: Vec<(String, String)>,
    pub pre_checksum: u64,
    pub post_checksum: u64,
    pub rollback_available: bool,
    pub audit_digest: u64,
}

fn compute_audit_digest(
    from: ChunkVersion,
    to: ChunkVersion,
    applied_steps: &[String],
    backfilled_keys: &[String],
    removed_keys: &[String],
    pre_checksum: u64,
    post_checksum: u64,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = from.feed_hash(hash);
    hash = to.feed_hash(hash);
    hash = fnv1a_update(hash, &pre_checksum.to_le_bytes());
    hash = fnv1a_update(hash, &post_checksum.to_le_bytes());
    for step in applied_steps {
        hash = fnv1a_str(hash, step);
    }
    for key in backfilled_keys {
        hash = fnv1a_str(hash, key);
    }
    for key in removed_keys {
        hash = fnv1a_str(hash, key);
    }
    hash
}

fn apply_op(
    fields: &mut BTreeMap<String, FieldValue>,
    op: &MigrationStepOp,
    removed_keys: &mut Vec<String>,
    renamed_pairs: &mut Vec<(String, String)>,
) -> Result<(), MigrateSpecError> {
    match op {
        MigrationStepOp::AddDefault { key, value } => {
            value.validate_finite(key)?;
            fields.entry(key.clone()).or_insert_with(|| value.clone());
            Ok(())
        }
        MigrationStepOp::RenameField { from_key, to_key } => {
            if let Some(val) = fields.remove(from_key) {
                fields.insert(to_key.clone(), val);
                renamed_pairs.push((from_key.clone(), to_key.clone()));
            }
            Ok(())
        }
        MigrationStepOp::RemoveField { key } => {
            if fields.remove(key).is_some() {
                removed_keys.push(key.clone());
            }
            Ok(())
        }
        MigrationStepOp::ScaleNumeric {
            key,
            factor,
            offset,
        } => {
            if let Some(val) = fields.get_mut(key) {
                match val {
                    FieldValue::Float(v) => {
                        let next = *v * *factor + *offset;
                        if !next.is_finite() {
                            return Err(MigrateSpecError::NonFiniteValue { field: key.clone() });
                        }
                        *v = normalize_f64(next);
                    }
                    FieldValue::Int(v) => {
                        let next = (*v as f64) * *factor + *offset;
                        if !next.is_finite() {
                            return Err(MigrateSpecError::NonFiniteValue { field: key.clone() });
                        }
                        *v = next.round() as i64;
                    }
                    other => {
                        return Err(MigrateSpecError::FieldTypeMismatch {
                            key: key.clone(),
                            expected: "数值类型".to_string(),
                            actual: other.kind().label_zh().to_string(),
                        });
                    }
                }
            }
            Ok(())
        }
        MigrationStepOp::ClampInt { key, min, max } => {
            if let Some(val) = fields.get_mut(key) {
                match val {
                    FieldValue::Int(v) => {
                        *v = (*v).clamp(*min, *max);
                    }
                    other => {
                        return Err(MigrateSpecError::FieldTypeMismatch {
                            key: key.clone(),
                            expected: FieldKind::Int.label_zh().to_string(),
                            actual: other.kind().label_zh().to_string(),
                        });
                    }
                }
            }
            Ok(())
        }
        MigrationStepOp::CoerceTextDefault { key, fallback } => {
            match fields.get_mut(key) {
                Some(FieldValue::Text(s)) => {
                    if s.trim().is_empty() {
                        *s = fallback.clone();
                    }
                }
                Some(other) => {
                    return Err(MigrateSpecError::FieldTypeMismatch {
                        key: key.clone(),
                        expected: FieldKind::Text.label_zh().to_string(),
                        actual: other.kind().label_zh().to_string(),
                    });
                }
                None => {
                    fields.insert(key.clone(), FieldValue::Text(fallback.clone()));
                }
            }
            Ok(())
        }
    }
}

pub fn backfill_defaults(
    chunk: &mut StateChunk,
    schema: &ChunkSchema,
) -> Result<Vec<String>, MigrateSpecError> {
    schema.validate()?;
    if chunk.plugin_id != schema.plugin_id {
        return Err(MigrateSpecError::PluginIdMismatch {
            expected: schema.plugin_id.clone(),
            actual: chunk.plugin_id.clone(),
        });
    }
    let mut backfilled = Vec::new();
    for (key, def) in &schema.fields {
        if let Some(existing) = chunk.fields.get(key) {
            existing.validate_finite(key)?;
            if existing.kind() != def.kind {
                return Err(MigrateSpecError::FieldTypeMismatch {
                    key: key.clone(),
                    expected: def.kind.label_zh().to_string(),
                    actual: existing.kind().label_zh().to_string(),
                });
            }
            continue;
        }
        if let Some(default_val) = &def.default_value {
            chunk.fields.insert(key.clone(), default_val.clone());
            backfilled.push(key.clone());
        } else if def.required {
            return Err(MigrateSpecError::MissingRequiredField { key: key.clone() });
        }
    }
    chunk.seal();
    Ok(backfilled)
}

pub fn execute_migration_safe(
    chunk: &StateChunk,
    chain: &MigrationChain,
    target_schema: &ChunkSchema,
) -> Result<(StateChunk, ChunkSnapshot, MigrationReport), MigrateSpecError> {
    chunk.verify_integrity()?;
    chain.validate()?;
    target_schema.validate()?;
    if chunk.plugin_id != chain.plugin_id {
        return Err(MigrateSpecError::PluginIdMismatch {
            expected: chain.plugin_id.clone(),
            actual: chunk.plugin_id.clone(),
        });
    }
    if chunk.plugin_id != target_schema.plugin_id {
        return Err(MigrateSpecError::PluginIdMismatch {
            expected: target_schema.plugin_id.clone(),
            actual: chunk.plugin_id.clone(),
        });
    }
    let snapshot = ChunkSnapshot::capture(
        chunk,
        target_schema.version,
        format!("迁移前快照 {} -> {}", chunk.version, target_schema.version),
    )?;
    let path = chain.plan_path(chunk.version, target_schema.version)?;
    let rollback_available = path.iter().all(|step| step.reversible);
    let mut working = chunk.clone();
    let mut applied_steps = Vec::with_capacity(path.len());
    let mut removed_keys = Vec::new();
    let mut renamed_pairs = Vec::new();
    for step in path {
        for op in &step.ops {
            apply_op(
                &mut working.fields,
                op,
                &mut removed_keys,
                &mut renamed_pairs,
            )?;
        }
        working.version = step.to_version;
        applied_steps.push(step.step_id.clone());
    }
    let backfilled_keys = backfill_defaults(&mut working, target_schema)?;
    working.verify_integrity()?;
    let pre_checksum = chunk.payload_checksum;
    let post_checksum = working.payload_checksum;
    let audit_digest = compute_audit_digest(
        chunk.version,
        target_schema.version,
        &applied_steps,
        &backfilled_keys,
        &removed_keys,
        pre_checksum,
        post_checksum,
    );
    let report = MigrationReport {
        from_version: chunk.version,
        to_version: target_schema.version,
        applied_steps,
        backfilled_keys,
        removed_keys,
        renamed_pairs,
        pre_checksum,
        post_checksum,
        rollback_available,
        audit_digest,
    };
    Ok((working, snapshot, report))
}

pub fn rollback_migration_safe(
    current: &StateChunk,
    snapshot: &ChunkSnapshot,
    chain: &MigrationChain,
) -> Result<StateChunk, MigrateSpecError> {
    current.verify_integrity()?;
    snapshot.verify()?;
    chain.validate()?;
    if current.plugin_id != snapshot.chunk.plugin_id || current.plugin_id != chain.plugin_id {
        return Err(MigrateSpecError::PluginIdMismatch {
            expected: chain.plugin_id.clone(),
            actual: current.plugin_id.clone(),
        });
    }
    if current.version < snapshot.source_version {
        return Err(MigrateSpecError::InvalidVersionOrder {
            from: current.version,
            to: snapshot.source_version,
            context: "当前状态块版本低于快照源版本，无法回滚".to_string(),
        });
    }
    let _reverse_path = chain.plan_rollback_path(current.version, snapshot.source_version)?;
    let restored = snapshot.chunk.clone();
    restored.verify_integrity()?;
    Ok(restored)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrateSpecError {
    EmptyIdentifier {
        label: String,
    },
    ZeroVersion {
        context: String,
    },
    InvalidVersionOrder {
        from: ChunkVersion,
        to: ChunkVersion,
        context: String,
    },
    NonFiniteValue {
        field: String,
    },
    FieldTypeMismatch {
        key: String,
        expected: String,
        actual: String,
    },
    SchemaKeyMismatch {
        map_key: String,
        def_key: String,
    },
    InvalidStepOperation {
        detail: String,
    },
    InvalidRange {
        field: String,
        min: i64,
        max: i64,
    },
    EmptyStepOperations {
        step_id: String,
    },
    MissingRollbackOperations {
        step_id: String,
    },
    DuplicateStepId {
        step_id: String,
    },
    DuplicateSourceVersion {
        version: ChunkVersion,
    },
    CycleDetected {
        version: ChunkVersion,
    },
    BrokenMigrationPath {
        from: ChunkVersion,
        to: ChunkVersion,
    },
    IrreversibleStep {
        step_id: String,
    },
    PluginIdMismatch {
        expected: String,
        actual: String,
    },
    MissingRequiredField {
        key: String,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    SnapshotVersionMismatch {
        expected: ChunkVersion,
        actual: ChunkVersion,
    },
}

impl MigrateSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyIdentifier { label } => format!("{}不能为空", label),
            Self::ZeroVersion { context } => format!("{}不能为零版本 0.0.0", context),
            Self::InvalidVersionOrder { from, to, context } => {
                format!("版本顺序非法（{} -> {}）：{}", from, to, context)
            }
            Self::NonFiniteValue { field } => {
                format!("字段 {} 包含非有限浮点数", field)
            }
            Self::FieldTypeMismatch {
                key,
                expected,
                actual,
            } => format!("字段 {} 类型不匹配：期望{}，实际{}", key, expected, actual),
            Self::SchemaKeyMismatch { map_key, def_key } => {
                format!("模式表键名 {} 与字段定义键名 {} 不一致", map_key, def_key)
            }
            Self::InvalidStepOperation { detail } => format!("迁移操作非法：{}", detail),
            Self::InvalidRange { field, min, max } => {
                format!(
                    "字段 {} 的钳位范围非法：最小值 {} 大于最大值 {}",
                    field, min, max
                )
            }
            Self::EmptyStepOperations { step_id } => {
                format!("迁移步骤 {} 至少需要包含一个操作", step_id)
            }
            Self::MissingRollbackOperations { step_id } => {
                format!("可逆步骤 {} 含破坏性操作，必须提供回滚操作", step_id)
            }
            Self::DuplicateStepId { step_id } => format!("存在重复的迁移步骤标识：{}", step_id),
            Self::DuplicateSourceVersion { version } => {
                format!("存在重复的源版本号映射：{}", version)
            }
            Self::CycleDetected { version } => format!("迁移链在版本 {} 处检测到环路", version),
            Self::BrokenMigrationPath { from, to } => {
                format!("无法找到从版本 {} 到 {} 的连续迁移路径", from, to)
            }
            Self::IrreversibleStep { step_id } => {
                format!("迁移步骤 {} 标记为不可逆，拒绝执行回滚", step_id)
            }
            Self::PluginIdMismatch { expected, actual } => {
                format!("插件标识不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::MissingRequiredField { key } => {
                format!("缺少必填字段 {} 且无可用缺省值", key)
            }
            Self::ChecksumMismatch { expected, actual } => {
                format!(
                    "状态块校验和不一致：期望 {:#018x}，实际 {:#018x}",
                    expected, actual
                )
            }
            Self::SnapshotVersionMismatch { expected, actual } => {
                format!("快照版本号不一致：期望 {}，实际 {}", expected, actual)
            }
        }
    }
}

impl fmt::Display for MigrateSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for MigrateSpecError {}
