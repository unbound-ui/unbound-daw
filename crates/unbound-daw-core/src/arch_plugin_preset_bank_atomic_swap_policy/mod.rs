use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

const MAX_MIGRATION_HOPS_LIMIT: usize = 32;
const MIN_CROSSFADE_MS: f64 = 0.5;
const MAX_CROSSFADE_MS: f64 = 250.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_BANK_SLOTS_HARD_CAP: usize = 4_096;
const MAX_WIRE_PAYLOAD_BYTES: usize = 2_097_152;
const FNV1A_BASIS_HI: u64 = 0x6c62_272e_07bb_0142;
const FNV1A_BASIS_LO: u64 = 0x62b8_2175_6295_c58d;
const FNV1A_PRIME_HI: u64 = 0x0000_0100_0000_0000;
const FNV1A_PRIME_LO: u64 = 0x0000_0000_01b3_013b;

fn wire_err(offset: usize, reason: &str) -> PresetSwapError {
    PresetSwapError::CorruptedWirePayload(offset, reason.to_string())
}

fn require_non_empty(raw: &str, field: &'static str) -> Result<String, PresetSwapError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(PresetSwapError::EmptyIdentifier(field));
    }
    Ok(trimmed.to_string())
}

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

    pub fn is_upgrade_from(&self, earlier: &Self) -> bool {
        self > earlier
    }

    pub fn to_wire_string(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }

    pub fn parse_wire_string(raw: &str) -> Result<Self, PresetSwapError> {
        let p: Vec<&str> = raw.trim().split('.').collect();
        if p.len() != 3 {
            return Err(PresetSwapError::InvalidSchemaVersion(raw.to_string()));
        }
        let err = |_| PresetSwapError::InvalidSchemaVersion(raw.to_string());
        Ok(Self {
            major: p[0].parse::<u16>().map_err(err)?,
            minor: p[1].parse::<u16>().map_err(err)?,
            patch: p[2].parse::<u16>().map_err(err)?,
        })
    }
}

impl fmt::Display for SchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PresetIntegrityDigest {
    pub checksum_hi: u64,
    pub checksum_lo: u64,
    pub payload_bytes: u32,
}

impl PresetIntegrityDigest {
    pub fn to_hex_string(&self) -> String {
        format!(
            "fnv1a128:{:016x}{:016x}:{}",
            self.checksum_hi, self.checksum_lo, self.payload_bytes
        )
    }

    pub fn parse_hex_string(raw: &str) -> Result<Self, PresetSwapError> {
        let p: Vec<&str> = raw.trim().split(':').collect();
        if p.len() != 3 || p[0] != "fnv1a128" || p[1].len() != 32 {
            return Err(wire_err(0, "摘要格式无效"));
        }
        let hi = u64::from_str_radix(&p[1][..16], 16).map_err(|_| wire_err(0, "摘要高位非法"))?;
        let lo = u64::from_str_radix(&p[1][16..], 16).map_err(|_| wire_err(16, "摘要低位非法"))?;
        let payload_bytes = p[2]
            .parse::<u32>()
            .map_err(|_| wire_err(32, "摘要长度非法"))?;
        Ok(Self {
            checksum_hi: hi,
            checksum_lo: lo,
            payload_bytes,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PresetSwapError {
    EmptyIdentifier(&'static str),
    InvalidSchemaVersion(String),
    SchemaDowngradeRejected(SchemaVersion, SchemaVersion),
    MissingMigrationStep(SchemaVersion, SchemaVersion),
    MigrationChainLimitExceeded(usize),
    IntegrityDigestMismatch(String, String),
    CorruptedWirePayload(usize, String),
    ParameterValueOutOfRange(String, f64, f64, f64),
    NonFiniteParameterValue(String),
    UnknownParameterRejected(String),
    RequiredParameterMissing(String),
    BufferSlotBusy(usize),
    AudioThreadAllocationForbidden(String),
    CrossfadeConfigOrBufferInvalid(String),
    BankCapacityExceeded(usize, usize),
    PresetNotFound(String, u32),
    SlotQuarantined(String, u32, String),
    RollbackTargetUnavailable(String),
    SwapStateTransitionInvalid(String, String),
    PluginIdentityMismatch(String, String),
}

impl fmt::Display for PresetSwapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(k) => write!(f, "必填标识为空：{}", k),
            Self::InvalidSchemaVersion(v) => write!(f, "版本号非法：{}", v),
            Self::SchemaDowngradeRejected(s, t) => write!(f, "拒绝从 {} 降级至 {}", s, t),
            Self::MissingMigrationStep(s, t) => write!(f, "缺少 {} 到 {} 的迁移路径", s, t),
            Self::MigrationChainLimitExceeded(n) => write!(f, "迁移跳数超限：{}", n),
            Self::IntegrityDigestMismatch(a, b) => write!(f, "摘要不一致：{} != {}", a, b),
            Self::CorruptedWirePayload(o, r) => write!(f, "偏移 {} 字节流损坏：{}", o, r),
            Self::ParameterValueOutOfRange(id, v, lo, hi) => {
                write!(f, "参数 {id} 越界：{v:.4} 不在 [{lo:.4}, {hi:.4}]")
            }
            Self::NonFiniteParameterValue(id) => write!(f, "参数 {} 含非有限浮点数", id),
            Self::UnknownParameterRejected(id) => write!(f, "严格策略拒绝未知参数：{}", id),
            Self::RequiredParameterMissing(id) => write!(f, "缺少必填参数：{}", id),
            Self::BufferSlotBusy(idx) => write!(f, "双缓冲槽位 {} 正忙", idx),
            Self::AudioThreadAllocationForbidden(c) => write!(f, "音频边界违规：{}", c),
            Self::CrossfadeConfigOrBufferInvalid(msg) => write!(f, "交叉淡化无效：{}", msg),
            Self::BankCapacityExceeded(c, l) => write!(f, "预设库容量 {} 超上限 {}", c, l),
            Self::PresetNotFound(b, s) => write!(f, "预设库 {} 无槽位 {}", b, s),
            Self::SlotQuarantined(b, s, r) => write!(f, "预设库 {} 槽位 {} 已隔离：{}", b, s, r),
            Self::RollbackTargetUnavailable(r) => write!(f, "回滚目标不可用：{}", r),
            Self::SwapStateTransitionInvalid(a, b) => write!(f, "非法状态迁移：{} -> {}", a, b),
            Self::PluginIdentityMismatch(a, b) => write!(f, "插件不匹配：{} != {}", a, b),
        }
    }
}

impl Error for PresetSwapError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterConstraint {
    pub min: f64,
    pub max: f64,
    pub default_value: f64,
    pub required: bool,
    pub clamp_on_load: bool,
}

impl ParameterConstraint {
    pub fn new(
        min: f64,
        max: f64,
        default_value: f64,
        required: bool,
        clamp_on_load: bool,
    ) -> Result<Self, PresetSwapError> {
        if !min.is_finite() || !max.is_finite() || !default_value.is_finite() {
            return Err(PresetSwapError::NonFiniteParameterValue(
                "constraint".into(),
            ));
        }
        if min > max || !(min..=max).contains(&default_value) {
            return Err(PresetSwapError::ParameterValueOutOfRange(
                "default".into(),
                default_value,
                min,
                max,
            ));
        }
        Ok(Self {
            min,
            max,
            default_value,
            required,
            clamp_on_load,
        })
    }

    pub fn validate_or_clamp(
        &self,
        param_id: &str,
        value: f64,
    ) -> Result<(f64, bool), PresetSwapError> {
        if !value.is_finite() {
            return Err(PresetSwapError::NonFiniteParameterValue(param_id.into()));
        }
        if value < self.min || value > self.max {
            if self.clamp_on_load {
                return Ok((value.clamp(self.min, self.max), true));
            }
            return Err(PresetSwapError::ParameterValueOutOfRange(
                param_id.into(),
                value,
                self.min,
                self.max,
            ));
        }
        Ok((value, false))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSchemaCatalog {
    pub plugin_id: String,
    pub schema_version: SchemaVersion,
    pub parameters: BTreeMap<String, ParameterConstraint>,
}

impl ParameterSchemaCatalog {
    pub fn new(
        plugin_id: impl Into<String>,
        schema_version: SchemaVersion,
    ) -> Result<Self, PresetSwapError> {
        Ok(Self {
            plugin_id: require_non_empty(&plugin_id.into(), "plugin_id")?,
            schema_version,
            parameters: BTreeMap::new(),
        })
    }

    pub fn register_parameter(
        &mut self,
        param_id: impl Into<String>,
        constraint: ParameterConstraint,
    ) -> Result<(), PresetSwapError> {
        self.parameters
            .insert(require_non_empty(&param_id.into(), "param_id")?, constraint);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RawParameterEntry {
    pub param_id: String,
    pub raw_value: f64,
    pub source_tag: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OfflinePresetWireRecord {
    pub bank_id: String,
    pub slot_index: u32,
    pub preset_name: String,
    pub plugin_id: String,
    pub schema_version: SchemaVersion,
    pub declared_digest: PresetIntegrityDigest,
    pub entries: Vec<RawParameterEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OfflinePresetSnapshot {
    pub epoch: u64,
    pub bank_id: String,
    pub slot_index: u32,
    pub preset_name: String,
    pub plugin_id: String,
    pub schema_version: SchemaVersion,
    pub params: BTreeMap<String, f64>,
    pub preserved_unknowns: BTreeMap<String, f64>,
    pub digest: PresetIntegrityDigest,
}

impl OfflinePresetSnapshot {
    pub fn verify_integrity(&self) -> Result<(), PresetSwapError> {
        let computed = compute_canonical_digest(
            &self.bank_id,
            self.slot_index,
            &self.preset_name,
            &self.plugin_id,
            self.schema_version,
            &self.params,
            &self.preserved_unknowns,
        );
        if computed != self.digest {
            return Err(PresetSwapError::IntegrityDigestMismatch(
                self.digest.to_hex_string(),
                computed.to_hex_string(),
            ));
        }
        Ok(())
    }

    pub fn parameter_value(&self, param_id: &str) -> Option<f64> {
        self.params.get(param_id).copied()
    }
}

pub fn compute_canonical_digest(
    bank_id: &str,
    slot_index: u32,
    preset_name: &str,
    plugin_id: &str,
    schema_version: SchemaVersion,
    params: &BTreeMap<String, f64>,
    preserved_unknowns: &BTreeMap<String, f64>,
) -> PresetIntegrityDigest {
    let mut buf = Vec::new();
    for seg in [
        b"UBDAW_PRESET_V1|".as_slice(),
        bank_id.as_bytes(),
        b"|",
        &slot_index.to_le_bytes(),
        b"|",
        preset_name.as_bytes(),
        b"|",
        plugin_id.as_bytes(),
        b"|",
    ] {
        buf.extend_from_slice(seg);
    }
    for part in [
        schema_version.major,
        schema_version.minor,
        schema_version.patch,
    ] {
        buf.extend_from_slice(&part.to_le_bytes());
    }
    for (tag, map) in [(b"|P:", params), (b"|U:", preserved_unknowns)] {
        buf.extend_from_slice(tag);
        for (k, v) in map {
            buf.extend_from_slice(k.as_bytes());
            buf.push(b'=');
            let bits = if *v == 0.0 {
                0.0_f64.to_bits()
            } else {
                v.to_bits()
            };
            buf.extend_from_slice(&bits.to_le_bytes());
            buf.push(b';');
        }
    }
    let (hi, lo) = fnv1a_128(&buf);
    PresetIntegrityDigest {
        checksum_hi: hi,
        checksum_lo: lo,
        payload_bytes: buf.len() as u32,
    }
}

fn fnv1a_128(data: &[u8]) -> (u64, u64) {
    let (mut hi, mut lo) = (FNV1A_BASIS_HI, FNV1A_BASIS_LO);
    for &b in data {
        lo ^= u64::from(b);
        let next_lo = lo.wrapping_mul(FNV1A_PRIME_LO);
        let carry = lo.rotate_right(19) ^ hi.wrapping_mul(FNV1A_PRIME_HI | 0x0101);
        lo = next_lo;
        hi = hi.wrapping_add(carry).rotate_left(7) ^ u64::from(b);
    }
    (hi, lo)
}

pub struct OfflineWireCodec;

impl OfflineWireCodec {
    pub fn encode_snapshot(snapshot: &OfflinePresetSnapshot) -> String {
        let mut out = format!(
            "HEADER|{}|{}|{}|{}|{}|{}\n",
            snapshot.bank_id,
            snapshot.slot_index,
            snapshot.preset_name,
            snapshot.plugin_id,
            snapshot.schema_version.to_wire_string(),
            snapshot.digest.to_hex_string()
        );
        for (k, v) in &snapshot.params {
            out.push_str(&format!("PARAM|{}|{:.12}|known\n", k, v));
        }
        for (k, v) in &snapshot.preserved_unknowns {
            out.push_str(&format!("PARAM|{}|{:.12}|unknown\n", k, v));
        }
        out
    }

    pub fn decode_wire(wire: &str) -> Result<OfflinePresetWireRecord, PresetSwapError> {
        let raw_bytes = wire.len();
        if raw_bytes == 0 || raw_bytes > MAX_WIRE_PAYLOAD_BYTES {
            return Err(wire_err(raw_bytes, "字节流为空或超限"));
        }
        let mut lines = wire.lines();
        let Some(header) = lines.next() else {
            return Err(wire_err(0, "缺少头记录"));
        };
        let hp: Vec<&str> = header.split('|').collect();
        if hp.len() != 7 || hp[0] != "HEADER" {
            return Err(wire_err(0, "头记录格式非法"));
        }
        let bank_id = require_non_empty(hp[1], "bank_id")?;
        let slot_index = hp[2]
            .trim()
            .parse::<u32>()
            .map_err(|_| wire_err(0, "槽位索引非法"))?;
        let (preset_name, plugin_id) = (
            require_non_empty(hp[3], "preset_name")?,
            require_non_empty(hp[4], "plugin_id")?,
        );
        let (schema_version, declared_digest) = (
            SchemaVersion::parse_wire_string(hp[5])?,
            PresetIntegrityDigest::parse_hex_string(hp[6])?,
        );

        let (mut entries, mut seen, mut offset) = (Vec::new(), BTreeSet::new(), header.len() + 1);
        for line in lines {
            if line.trim().is_empty() {
                offset += line.len() + 1;
                continue;
            }
            let p: Vec<&str> = line.split('|').collect();
            if p.len() != 4 || p[0] != "PARAM" {
                return Err(wire_err(offset, "参数行非法"));
            }
            let param_id = require_non_empty(p[1], "param_id")?;
            if !seen.insert(param_id.clone()) {
                return Err(wire_err(offset, "重复参数键"));
            }
            let raw_value = p[2]
                .trim()
                .parse::<f64>()
                .map_err(|_| wire_err(offset, "参数值解析失败"))?;
            if !raw_value.is_finite() {
                return Err(PresetSwapError::NonFiniteParameterValue(param_id));
            }
            entries.push(RawParameterEntry {
                param_id,
                raw_value,
                source_tag: p[3].trim().to_string(),
            });
            offset += line.len() + 1;
        }
        Ok(OfflinePresetWireRecord {
            bank_id,
            slot_index,
            preset_name,
            plugin_id,
            schema_version,
            declared_digest,
            entries,
        })
    }

    pub fn verify_wire_record_digest(
        record: &OfflinePresetWireRecord,
    ) -> Result<(), PresetSwapError> {
        let (mut known, mut unknown) = (BTreeMap::new(), BTreeMap::new());
        for e in &record.entries {
            if e.source_tag == "unknown" {
                unknown.insert(e.param_id.clone(), e.raw_value);
            } else {
                known.insert(e.param_id.clone(), e.raw_value);
            }
        }
        let calc = compute_canonical_digest(
            &record.bank_id,
            record.slot_index,
            &record.preset_name,
            &record.plugin_id,
            record.schema_version,
            &known,
            &unknown,
        );
        if calc != record.declared_digest {
            return Err(PresetSwapError::IntegrityDigestMismatch(
                record.declared_digest.to_hex_string(),
                calc.to_hex_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnknownParameterPolicy {
    StrictReject,
    DropWithAudit,
    PreservePassthrough,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParameterMigrationOp {
    Rename {
        old_id: String,
        new_id: String,
    },
    LinearRescale {
        param_id: String,
        old_min: f64,
        old_max: f64,
        new_min: f64,
        new_max: f64,
    },
    SetDefaultIfMissing {
        param_id: String,
        default_value: f64,
    },
    RemoveDeprecated {
        param_id: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SchemaMigrationRule {
    pub from_version: SchemaVersion,
    pub to_version: SchemaVersion,
    pub rule_name: String,
    pub operations: Vec<ParameterMigrationOp>,
}

impl SchemaMigrationRule {
    pub fn new(
        from_version: SchemaVersion,
        to_version: SchemaVersion,
        rule_name: impl Into<String>,
        operations: Vec<ParameterMigrationOp>,
    ) -> Result<Self, PresetSwapError> {
        if !to_version.is_upgrade_from(&from_version) {
            return Err(PresetSwapError::SchemaDowngradeRejected(
                from_version,
                to_version,
            ));
        }
        Ok(Self {
            from_version,
            to_version,
            rule_name: require_non_empty(&rule_name.into(), "rule_name")?,
            operations,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationAuditReport {
    pub applied_rules: Vec<String>,
    pub unknown_dropped: BTreeSet<String>,
    pub unknown_preserved: BTreeSet<String>,
    pub clamped_params: BTreeSet<String>,
    pub filled_defaults: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct SchemaMigrationPipeline {
    rules: BTreeMap<(SchemaVersion, SchemaVersion), SchemaMigrationRule>,
    max_hops: usize,
    unknown_policy: UnknownParameterPolicy,
}

impl SchemaMigrationPipeline {
    pub fn new(
        unknown_policy: UnknownParameterPolicy,
        max_hops: usize,
    ) -> Result<Self, PresetSwapError> {
        if max_hops == 0 || max_hops > MAX_MIGRATION_HOPS_LIMIT {
            return Err(PresetSwapError::MigrationChainLimitExceeded(
                MAX_MIGRATION_HOPS_LIMIT,
            ));
        }
        Ok(Self {
            rules: BTreeMap::new(),
            max_hops,
            unknown_policy,
        })
    }

    pub fn register_rule(&mut self, rule: SchemaMigrationRule) {
        self.rules
            .insert((rule.from_version, rule.to_version), rule);
    }

    pub fn find_migration_path(
        &self,
        source: SchemaVersion,
        target: SchemaVersion,
    ) -> Result<Vec<&SchemaMigrationRule>, PresetSwapError> {
        if source == target {
            return Ok(Vec::new());
        }
        if source > target {
            return Err(PresetSwapError::SchemaDowngradeRejected(source, target));
        }
        let mut queue = VecDeque::from([vec![source]]);
        let mut visited = BTreeSet::from([source]);
        while let Some(path) = queue.pop_front() {
            let hops = path.len().saturating_sub(1);
            let current = match path.last() {
                Some(v) => *v,
                None => continue,
            };
            if current == target {
                return Ok(path
                    .windows(2)
                    .filter_map(|p| self.rules.get(&(p[0], p[1])))
                    .collect());
            }
            if hops >= self.max_hops {
                continue;
            }
            for ((from, to), _) in &self.rules {
                if *from == current && *to <= target && visited.insert(*to) {
                    let mut next = path.clone();
                    next.push(*to);
                    queue.push_back(next);
                }
            }
        }
        Err(PresetSwapError::MissingMigrationStep(source, target))
    }

    pub fn migrate_wire_record(
        &self,
        record: &OfflinePresetWireRecord,
        target_catalog: &ParameterSchemaCatalog,
        epoch: u64,
    ) -> Result<(OfflinePresetSnapshot, MigrationAuditReport), PresetSwapError> {
        if record.plugin_id != target_catalog.plugin_id {
            return Err(PresetSwapError::PluginIdentityMismatch(
                target_catalog.plugin_id.clone(),
                record.plugin_id.clone(),
            ));
        }
        let mut working = BTreeMap::new();
        for e in &record.entries {
            if !e.raw_value.is_finite() {
                return Err(PresetSwapError::NonFiniteParameterValue(e.param_id.clone()));
            }
            working.insert(e.param_id.clone(), e.raw_value);
        }

        let path =
            self.find_migration_path(record.schema_version, target_catalog.schema_version)?;
        let mut applied_rules = Vec::with_capacity(path.len());
        for rule in path {
            for op in &rule.operations {
                apply_migration_op(&mut working, op)?;
            }
            applied_rules.push(rule.rule_name.clone());
        }

        let (mut params, mut preserved_unknowns) = (BTreeMap::new(), BTreeMap::new());
        let (mut unknown_dropped, mut unknown_preserved) = (BTreeSet::new(), BTreeSet::new());
        let (mut clamped_params, mut filled_defaults) = (BTreeSet::new(), BTreeSet::new());

        for (id, val) in working {
            if let Some(c) = target_catalog.parameters.get(&id) {
                let (clean, adj) = c.validate_or_clamp(&id, val)?;
                if adj {
                    clamped_params.insert(id.clone());
                }
                params.insert(id, clean);
                continue;
            }
            match self.unknown_policy {
                UnknownParameterPolicy::StrictReject => {
                    return Err(PresetSwapError::UnknownParameterRejected(id));
                }
                UnknownParameterPolicy::DropWithAudit => {
                    unknown_dropped.insert(id);
                }
                UnknownParameterPolicy::PreservePassthrough => {
                    unknown_preserved.insert(id.clone());
                    preserved_unknowns.insert(id, val);
                }
            }
        }

        for (id, c) in &target_catalog.parameters {
            if !params.contains_key(id) {
                if c.required {
                    return Err(PresetSwapError::RequiredParameterMissing(id.clone()));
                }
                params.insert(id.clone(), c.default_value);
                filled_defaults.insert(id.clone());
            }
        }

        let digest = compute_canonical_digest(
            &record.bank_id,
            record.slot_index,
            &record.preset_name,
            &record.plugin_id,
            target_catalog.schema_version,
            &params,
            &preserved_unknowns,
        );
        let snapshot = OfflinePresetSnapshot {
            epoch,
            bank_id: record.bank_id.clone(),
            slot_index: record.slot_index,
            preset_name: record.preset_name.clone(),
            plugin_id: record.plugin_id.clone(),
            schema_version: target_catalog.schema_version,
            params,
            preserved_unknowns,
            digest,
        };
        Ok((
            snapshot,
            MigrationAuditReport {
                applied_rules,
                unknown_dropped,
                unknown_preserved,
                clamped_params,
                filled_defaults,
            },
        ))
    }
}

fn apply_migration_op(
    working: &mut BTreeMap<String, f64>,
    op: &ParameterMigrationOp,
) -> Result<(), PresetSwapError> {
    match op {
        ParameterMigrationOp::Rename { old_id, new_id } => {
            if let Some(val) = working.remove(old_id) {
                working.insert(new_id.clone(), val);
            }
        }
        ParameterMigrationOp::LinearRescale {
            param_id,
            old_min,
            old_max,
            new_min,
            new_max,
        } => {
            let span = old_max - old_min;
            if span.abs() < 1e-12 || !span.is_finite() {
                return Err(PresetSwapError::NonFiniteParameterValue(param_id.clone()));
            }
            if let Some(slot) = working.get_mut(param_id) {
                let next = new_min + ((*slot - old_min) / span) * (new_max - new_min);
                if !next.is_finite() {
                    return Err(PresetSwapError::NonFiniteParameterValue(param_id.clone()));
                }
                *slot = next;
            }
        }
        ParameterMigrationOp::SetDefaultIfMissing {
            param_id,
            default_value,
        } => {
            if !default_value.is_finite() {
                return Err(PresetSwapError::NonFiniteParameterValue(param_id.clone()));
            }
            working.entry(param_id.clone()).or_insert(*default_value);
        }
        ParameterMigrationOp::RemoveDeprecated { param_id } => {
            working.remove(param_id);
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PresetBankSlotStatus {
    Empty,
    Loaded,
    Quarantined,
}

#[derive(Debug, Clone)]
pub struct PresetBankManifest {
    pub bank_id: String,
    pub plugin_id: String,
    pub bank_version: SchemaVersion,
    pub max_slots: usize,
    slots: BTreeMap<u32, OfflinePresetSnapshot>,
    quarantined_slots: BTreeMap<u32, String>,
}

impl PresetBankManifest {
    pub fn new(
        bank_id: impl Into<String>,
        plugin_id: impl Into<String>,
        bank_version: SchemaVersion,
        max_slots: usize,
    ) -> Result<Self, PresetSwapError> {
        let bank_id = require_non_empty(&bank_id.into(), "bank_id")?;
        let plugin_id = require_non_empty(&plugin_id.into(), "plugin_id")?;
        if max_slots == 0 || max_slots > MAX_BANK_SLOTS_HARD_CAP {
            return Err(PresetSwapError::BankCapacityExceeded(
                max_slots,
                MAX_BANK_SLOTS_HARD_CAP,
            ));
        }
        Ok(Self {
            bank_id,
            plugin_id,
            bank_version,
            max_slots,
            slots: BTreeMap::new(),
            quarantined_slots: BTreeMap::new(),
        })
    }

    pub fn upsert_snapshot(
        &mut self,
        snapshot: OfflinePresetSnapshot,
    ) -> Result<(), PresetSwapError> {
        if snapshot.plugin_id != self.plugin_id {
            return Err(PresetSwapError::PluginIdentityMismatch(
                self.plugin_id.clone(),
                snapshot.plugin_id,
            ));
        }
        if !self.slots.contains_key(&snapshot.slot_index) && self.slots.len() >= self.max_slots {
            return Err(PresetSwapError::BankCapacityExceeded(
                self.slots.len() + 1,
                self.max_slots,
            ));
        }
        snapshot.verify_integrity()?;
        self.quarantined_slots.remove(&snapshot.slot_index);
        self.slots.insert(snapshot.slot_index, snapshot);
        Ok(())
    }

    pub fn get_snapshot(&self, slot_index: u32) -> Result<&OfflinePresetSnapshot, PresetSwapError> {
        if let Some(reason) = self.quarantined_slots.get(&slot_index) {
            return Err(PresetSwapError::SlotQuarantined(
                self.bank_id.clone(),
                slot_index,
                reason.clone(),
            ));
        }
        self.slots
            .get(&slot_index)
            .ok_or_else(|| PresetSwapError::PresetNotFound(self.bank_id.clone(), slot_index))
    }

    pub fn quarantine_slot(&mut self, slot_index: u32, reason: impl Into<String>) {
        self.quarantined_slots.insert(slot_index, reason.into());
    }

    pub fn clear_quarantine(&mut self, slot_index: u32) -> bool {
        self.quarantined_slots.remove(&slot_index).is_some()
    }

    pub fn slot_status(&self, slot_index: u32) -> PresetBankSlotStatus {
        if self.quarantined_slots.contains_key(&slot_index) {
            PresetBankSlotStatus::Quarantined
        } else if self.slots.contains_key(&slot_index) {
            PresetBankSlotStatus::Loaded
        } else {
            PresetBankSlotStatus::Empty
        }
    }

    pub fn quarantined_count(&self) -> usize {
        self.quarantined_slots.len()
    }

    pub fn verify_all_digests(&self) -> Result<usize, PresetSwapError> {
        for snap in self.slots.values() {
            snap.verify_integrity()?;
        }
        Ok(self.slots.len())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwapLifecyclePhase {
    Idle,
    Staging,
    PendingAudioCommit,
    Crossfading,
    Committed,
    RollingBack,
    RolledBack,
    Failed,
}

impl SwapLifecyclePhase {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Idle => "空闲就绪",
            Self::Staging => "后台离线装载与迁移中",
            Self::PendingAudioCommit => "等待音频线程边界原子提交",
            Self::Crossfading => "短时交叉淡化防爆音中",
            Self::Committed => "原子切换已提交",
            Self::RollingBack => "切换异常自动回滚中",
            Self::RolledBack => "已回滚至稳定预设",
            Self::Failed => "预设切换失败",
        }
    }

    pub fn can_transition_to(&self, next: Self) -> bool {
        matches!(
            (*self, next),
            (
                Self::Idle | Self::Committed | Self::RolledBack | Self::Failed,
                Self::Staging
            ) | (Self::Staging, Self::PendingAudioCommit | Self::Failed)
                | (
                    Self::PendingAudioCommit,
                    Self::Crossfading | Self::Committed | Self::RollingBack
                )
                | (Self::Crossfading, Self::Committed | Self::RollingBack)
                | (Self::Committed, Self::RollingBack)
                | (Self::RollingBack, Self::RolledBack | Self::Failed)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurveKind {
    Linear,
    EqualPowerCosine,
    SCurveSmoothstep,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeWindowConfig {
    pub duration_ms: f64,
    pub sample_rate_hz: u32,
    pub curve: CrossfadeCurveKind,
    pub dc_offset_guard_limit: f64,
    pub max_sample_step_delta: f64,
}

impl CrossfadeWindowConfig {
    pub fn new(
        duration_ms: f64,
        sample_rate_hz: u32,
        curve: CrossfadeCurveKind,
        dc_offset_guard_limit: f64,
        max_sample_step_delta: f64,
    ) -> Result<Self, PresetSwapError> {
        let ok = duration_ms.is_finite()
            && (MIN_CROSSFADE_MS..=MAX_CROSSFADE_MS).contains(&duration_ms)
            && (MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
            && dc_offset_guard_limit.is_finite()
            && dc_offset_guard_limit > 0.0
            && max_sample_step_delta.is_finite()
            && max_sample_step_delta > 0.0;
        if !ok {
            return Err(PresetSwapError::CrossfadeConfigOrBufferInvalid(
                "窗口配置非法".into(),
            ));
        }
        Ok(Self {
            duration_ms,
            sample_rate_hz,
            curve,
            dc_offset_guard_limit,
            max_sample_step_delta,
        })
    }

    pub fn window_samples(&self) -> u64 {
        ((self.duration_ms * f64::from(self.sample_rate_hz) / 1000.0)
            .round()
            .max(1.0)) as u64
    }

    pub fn evaluate_gains(&self, progress: f64) -> (f64, f64) {
        let t = progress.clamp(0.0, 1.0);
        match self.curve {
            CrossfadeCurveKind::Linear => (1.0 - t, t),
            CrossfadeCurveKind::EqualPowerCosine => ((t * FRAC_PI_2).cos(), (t * FRAC_PI_2).sin()),
            CrossfadeCurveKind::SCurveSmoothstep => {
                let s = t * t * (3.0 - 2.0 * t);
                (1.0 - s, s)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeBlockReport {
    pub completed: bool,
    pub peak_step_delta: f64,
    pub mean_dc_offset: f64,
    pub anomaly_detected: bool,
    pub anomaly_reason_zh: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CrossfadeWindowProcessor {
    config: CrossfadeWindowConfig,
    total_samples: u64,
    elapsed_samples: u64,
    active: bool,
    from_epoch: u64,
    to_epoch: u64,
    last_output_sample: Option<f64>,
}

impl CrossfadeWindowProcessor {
    pub fn new(config: CrossfadeWindowConfig) -> Self {
        Self {
            total_samples: config.window_samples(),
            config,
            elapsed_samples: 0,
            active: false,
            from_epoch: 0,
            to_epoch: 0,
            last_output_sample: None,
        }
    }

    pub fn arm(&mut self, from_epoch: u64, to_epoch: u64) {
        self.total_samples = self.config.window_samples();
        self.elapsed_samples = 0;
        self.active = true;
        self.from_epoch = from_epoch;
        self.to_epoch = to_epoch;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn process_block(
        &mut self,
        old_samples: &[f64],
        new_samples: &[f64],
        out_samples: &mut [f64],
    ) -> Result<CrossfadeBlockReport, PresetSwapError> {
        if old_samples.len() != new_samples.len() || old_samples.len() != out_samples.len() {
            return Err(PresetSwapError::CrossfadeConfigOrBufferInvalid(
                "音频块长度不一致".into(),
            ));
        }
        let (mut peak_step, mut dc_sum, mut anomaly) = (0.0_f64, 0.0_f64, None);
        for idx in 0..out_samples.len() {
            let (old_s, new_s) = (old_samples[idx], new_samples[idx]);
            if !old_s.is_finite() || !new_s.is_finite() {
                anomaly = Some(format!("第 {} 采样点出现非有限样本值", idx));
                out_samples[idx] = if old_s.is_finite() { old_s } else { 0.0 };
                continue;
            }
            let out_s = if self.active {
                let t = if self.total_samples <= 1 {
                    1.0
                } else {
                    self.elapsed_samples as f64 / (self.total_samples - 1) as f64
                };
                let (g_old, g_new) = self.config.evaluate_gains(t);
                self.elapsed_samples = self.elapsed_samples.saturating_add(1);
                if self.elapsed_samples >= self.total_samples {
                    self.active = false;
                }
                old_s * g_old + new_s * g_new
            } else {
                new_s
            };
            if let Some(prev) = self.last_output_sample {
                let step = (out_s - prev).abs();
                peak_step = peak_step.max(step);
                if step > self.config.max_sample_step_delta && anomaly.is_none() {
                    anomaly = Some(format!("跳变 {step:.4} 超防爆音阈值"));
                }
            }
            self.last_output_sample = Some(out_s);
            dc_sum += out_s;
            out_samples[idx] = out_s;
        }
        let mean_dc = if out_samples.is_empty() {
            0.0
        } else {
            dc_sum / out_samples.len() as f64
        };
        if mean_dc.abs() > self.config.dc_offset_guard_limit && anomaly.is_none() {
            anomaly = Some(format!("直流偏置 {:.4} 超安全阈值", mean_dc.abs()));
        }
        Ok(CrossfadeBlockReport {
            completed: !self.active,
            peak_step_delta: peak_step,
            mean_dc_offset: mean_dc,
            anomaly_detected: anomaly.is_some(),
            anomaly_reason_zh: anomaly,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioThreadGuardConfig {
    pub max_params_per_block: usize,
    pub allow_dynamic_allocation: bool,
    pub max_swap_latency_samples: u64,
}

impl AudioThreadGuardConfig {
    pub fn strict_realtime(max_params_per_block: usize, max_swap_latency_samples: u64) -> Self {
        Self {
            max_params_per_block,
            allow_dynamic_allocation: false,
            max_swap_latency_samples,
        }
    }

    pub fn validate_realtime_budget(&self, param_count: usize) -> Result<(), PresetSwapError> {
        if self.allow_dynamic_allocation {
            return Err(PresetSwapError::AudioThreadAllocationForbidden(
                "禁止动态分配".into(),
            ));
        }
        if param_count > self.max_params_per_block {
            let max = self.max_params_per_block;
            return Err(PresetSwapError::AudioThreadAllocationForbidden(format!(
                "参数量 {param_count} 超上限 {max}"
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwapCommitReceipt {
    pub committed_slot: u8,
    pub previous_slot: u8,
    pub committed_epoch: u64,
    pub previous_epoch: u64,
    pub sample_clock: u64,
    pub latency_samples: u64,
}

#[derive(Debug)]
pub struct AtomicDoubleBufferChannel {
    slots: [Option<OfflinePresetSnapshot>; 2],
    active_index: AtomicU8,
    active_epoch: AtomicU64,
    staging_epoch: AtomicU64,
    staged_at_sample: AtomicU64,
    swap_pending: AtomicBool,
    audio_reader_in_flight: AtomicBool,
    swap_commit_count: AtomicU64,
    rollback_count: AtomicU64,
}

impl AtomicDoubleBufferChannel {
    pub fn new(initial_snapshot: OfflinePresetSnapshot) -> Self {
        let initial_epoch = initial_snapshot.epoch;
        Self {
            slots: [Some(initial_snapshot), None],
            active_index: AtomicU8::new(0),
            active_epoch: AtomicU64::new(initial_epoch),
            staging_epoch: AtomicU64::new(0),
            staged_at_sample: AtomicU64::new(0),
            swap_pending: AtomicBool::new(false),
            audio_reader_in_flight: AtomicBool::new(false),
            swap_commit_count: AtomicU64::new(0),
            rollback_count: AtomicU64::new(0),
        }
    }

    pub fn active_slot_index(&self) -> u8 {
        self.active_index.load(Ordering::Acquire) & 1
    }

    pub fn back_slot_index(&self) -> u8 {
        (self.active_slot_index() ^ 1) & 1
    }

    pub fn is_swap_pending(&self) -> bool {
        self.swap_pending.load(Ordering::Acquire)
    }

    pub fn active_epoch(&self) -> u64 {
        self.active_epoch.load(Ordering::Acquire)
    }

    pub fn commit_count(&self) -> u64 {
        self.swap_commit_count.load(Ordering::Acquire)
    }

    pub fn rollback_count(&self) -> u64 {
        self.rollback_count.load(Ordering::Acquire)
    }

    pub fn active_snapshot(&self) -> Option<&OfflinePresetSnapshot> {
        self.slots[usize::from(self.active_slot_index())].as_ref()
    }

    pub fn back_snapshot(&self) -> Option<&OfflinePresetSnapshot> {
        self.slots[usize::from(self.back_slot_index())].as_ref()
    }

    pub fn set_audio_reader_in_flight(&self, in_flight: bool) {
        self.audio_reader_in_flight
            .store(in_flight, Ordering::Release);
    }

    pub fn stage_back_buffer(
        &mut self,
        snapshot: OfflinePresetSnapshot,
        sample_clock: u64,
    ) -> Result<u8, PresetSwapError> {
        let back_idx = self.back_slot_index();
        if self.swap_pending.load(Ordering::Acquire)
            || self.audio_reader_in_flight.load(Ordering::Acquire)
        {
            return Err(PresetSwapError::BufferSlotBusy(usize::from(back_idx)));
        }
        let next_epoch = snapshot.epoch;
        self.slots[usize::from(back_idx)] = Some(snapshot);
        self.staging_epoch.store(next_epoch, Ordering::Release);
        self.staged_at_sample.store(sample_clock, Ordering::Release);
        self.swap_pending.store(true, Ordering::Release);
        Ok(back_idx)
    }

    pub fn commit_on_audio_boundary(
        &self,
        sample_clock: u64,
        guard: &AudioThreadGuardConfig,
    ) -> Result<Option<SwapCommitReceipt>, PresetSwapError> {
        if !self.swap_pending.load(Ordering::Acquire) {
            return Ok(None);
        }
        let back_idx = self.back_slot_index();
        let incoming = self.slots[usize::from(back_idx)]
            .as_ref()
            .ok_or_else(|| PresetSwapError::RollbackTargetUnavailable("后台槽位为空".into()))?;
        guard.validate_realtime_budget(incoming.params.len())?;

        let latency = sample_clock.saturating_sub(self.staged_at_sample.load(Ordering::Acquire));
        if latency > guard.max_swap_latency_samples {
            self.swap_pending.store(false, Ordering::Release);
            return Err(PresetSwapError::AudioThreadAllocationForbidden(format!(
                "提交延迟 {latency} 超预算"
            )));
        }

        let prev_slot = self.active_index.swap(back_idx, Ordering::AcqRel) & 1;
        let prev_epoch = self
            .active_epoch
            .swap(self.staging_epoch.load(Ordering::Acquire), Ordering::AcqRel);
        let committed_epoch = self.active_epoch.load(Ordering::Acquire);
        self.swap_pending.store(false, Ordering::Release);
        self.swap_commit_count.fetch_add(1, Ordering::AcqRel);
        Ok(Some(SwapCommitReceipt {
            committed_slot: back_idx,
            previous_slot: prev_slot,
            committed_epoch,
            previous_epoch: prev_epoch,
            sample_clock,
            latency_samples: latency,
        }))
    }

    pub fn atomic_rollback_to_previous(&self) -> Result<(u8, u64), PresetSwapError> {
        let back_idx = self.back_slot_index();
        let prev_snap = self.slots[usize::from(back_idx)].as_ref().ok_or_else(|| {
            PresetSwapError::RollbackTargetUnavailable("备用槽位无稳定快照".into())
        })?;
        prev_snap.verify_integrity()?;
        let restored_epoch = prev_snap.epoch;
        self.active_index.store(back_idx, Ordering::Release);
        self.active_epoch.store(restored_epoch, Ordering::Release);
        self.swap_pending.store(false, Ordering::Release);
        self.rollback_count.fetch_add(1, Ordering::AcqRel);
        Ok((back_idx, restored_epoch))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RollbackReason {
    DigestVerificationFailed,
    MigrationPipelineFailed,
    CrossfadeAnomalyDetected,
    AudioBoundaryBudgetExceeded,
    PluginIdentityMismatch,
    ManualAbortRequested,
}

impl RollbackReason {
    pub fn description_zh(&self) -> &'static str {
        match self {
            Self::DigestVerificationFailed => "预设完整性摘要校验失败",
            Self::MigrationPipelineFailed => "跨版本参数迁移管道执行失败",
            Self::CrossfadeAnomalyDetected => "短时交叉淡化窗口检测到爆音或直流异常",
            Self::AudioBoundaryBudgetExceeded => "音频线程实时边界预算超限",
            Self::PluginIdentityMismatch => "目标插件标识不匹配",
            Self::ManualAbortRequested => "用户或宿主主动请求回滚",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollbackPolicyConfig {
    pub auto_rollback_on_crossfade_anomaly: bool,
    pub max_consecutive_failures_before_quarantine: u32,
}

impl RollbackPolicyConfig {
    pub fn strict_default() -> Self {
        Self {
            auto_rollback_on_crossfade_anomaly: true,
            max_consecutive_failures_before_quarantine: 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwapCoordinatorMetrics {
    pub phase: SwapLifecyclePhase,
    pub active_slot: u8,
    pub active_epoch: u64,
    pub swap_pending: bool,
    pub crossfade_active: bool,
    pub total_commits: u64,
    pub total_rollbacks: u64,
    pub quarantined_slots: usize,
    pub last_error_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageWireOutcome {
    pub staged_slot: u8,
    pub staged_epoch: u64,
    pub audit_report: MigrationAuditReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioBlockSwapOutcome {
    pub crossfade_report: CrossfadeBlockReport,
    pub auto_rolled_back: bool,
    pub active_epoch_after: u64,
}

pub struct PresetBankSwapCoordinator {
    bank: PresetBankManifest,
    target_catalog: ParameterSchemaCatalog,
    pipeline: SchemaMigrationPipeline,
    channel: AtomicDoubleBufferChannel,
    crossfade: CrossfadeWindowProcessor,
    audio_guard: AudioThreadGuardConfig,
    rollback_policy: RollbackPolicyConfig,
    phase: SwapLifecyclePhase,
    next_epoch: u64,
    slot_failure_streaks: BTreeMap<u32, u32>,
    audit_log: Vec<String>,
    last_error_zh: Option<String>,
}

impl PresetBankSwapCoordinator {
    pub fn new(
        mut bank: PresetBankManifest,
        target_catalog: ParameterSchemaCatalog,
        pipeline: SchemaMigrationPipeline,
        initial_snapshot: OfflinePresetSnapshot,
        crossfade_config: CrossfadeWindowConfig,
        audio_guard: AudioThreadGuardConfig,
        rollback_policy: RollbackPolicyConfig,
    ) -> Result<Self, PresetSwapError> {
        if bank.plugin_id != target_catalog.plugin_id {
            return Err(PresetSwapError::PluginIdentityMismatch(
                bank.plugin_id,
                target_catalog.plugin_id,
            ));
        }
        initial_snapshot.verify_integrity()?;
        let init_epoch = initial_snapshot.epoch.max(1);
        let mut init_snap = initial_snapshot;
        init_snap.epoch = init_epoch;
        bank.upsert_snapshot(init_snap.clone())?;
        Ok(Self {
            bank,
            target_catalog,
            pipeline,
            channel: AtomicDoubleBufferChannel::new(init_snap),
            crossfade: CrossfadeWindowProcessor::new(crossfade_config),
            audio_guard,
            rollback_policy,
            phase: SwapLifecyclePhase::Idle,
            next_epoch: init_epoch.saturating_add(1),
            slot_failure_streaks: BTreeMap::new(),
            audit_log: Vec::new(),
            last_error_zh: None,
        })
    }

    pub fn bank(&self) -> &PresetBankManifest {
        &self.bank
    }

    pub fn clear_slot_quarantine(&mut self, slot_index: u32) -> bool {
        self.slot_failure_streaks.remove(&slot_index);
        self.bank.clear_quarantine(slot_index)
    }

    pub fn channel(&self) -> &AtomicDoubleBufferChannel {
        &self.channel
    }

    pub fn audit_log(&self) -> &[String] {
        &self.audit_log
    }

    pub fn metrics(&self) -> SwapCoordinatorMetrics {
        SwapCoordinatorMetrics {
            phase: self.phase,
            active_slot: self.channel.active_slot_index(),
            active_epoch: self.channel.active_epoch(),
            swap_pending: self.channel.is_swap_pending(),
            crossfade_active: self.crossfade.is_active(),
            total_commits: self.channel.commit_count(),
            total_rollbacks: self.channel.rollback_count(),
            quarantined_slots: self.bank.quarantined_count(),
            last_error_zh: self.last_error_zh.clone(),
        }
    }

    fn set_phase(&mut self, next: SwapLifecyclePhase) -> Result<(), PresetSwapError> {
        if !self.phase.can_transition_to(next) {
            return Err(PresetSwapError::SwapStateTransitionInvalid(
                self.phase.label_zh().into(),
                next.label_zh().into(),
            ));
        }
        self.phase = next;
        Ok(())
    }

    fn note_slot_failure(&mut self, slot: u32, reason_zh: &str) {
        let streak = self.slot_failure_streaks.entry(slot).or_insert(0);
        *streak = streak.saturating_add(1);
        let limit = self
            .rollback_policy
            .max_consecutive_failures_before_quarantine;
        if limit > 0 && *streak >= limit {
            self.bank
                .quarantine_slot(slot, format!("连续失败 {} 次：{}", *streak, reason_zh));
        }
    }

    fn fail_and_record(
        &mut self,
        sample_clock: u64,
        slot_index: Option<u32>,
        reason_zh: &str,
        err: PresetSwapError,
    ) -> PresetSwapError {
        let msg = err.to_string();
        self.last_error_zh = Some(msg.clone());
        if let Some(slot) = slot_index {
            self.note_slot_failure(slot, reason_zh);
        }
        self.phase = SwapLifecyclePhase::Failed;
        self.audit_log
            .push(format!("[{}] {}：{}", sample_clock, reason_zh, msg));
        err
    }

    pub fn stage_wire_preset(
        &mut self,
        wire_payload: &str,
        sample_clock: u64,
    ) -> Result<StageWireOutcome, PresetSwapError> {
        self.set_phase(SwapLifecyclePhase::Staging)?;
        let record = OfflineWireCodec::decode_wire(wire_payload)
            .map_err(|e| self.fail_and_record(sample_clock, None, "离线反序列化失败", e))?;
        let slot = record.slot_index;
        if self.bank.slot_status(slot) == PresetBankSlotStatus::Quarantined {
            let err = PresetSwapError::SlotQuarantined(
                self.bank.bank_id.clone(),
                slot,
                "需先解除隔离后方可重新加载".into(),
            );
            self.last_error_zh = Some(err.to_string());
            self.phase = SwapLifecyclePhase::Failed;
            return Err(err);
        }
        OfflineWireCodec::verify_wire_record_digest(&record).map_err(|e| {
            self.fail_and_record(
                sample_clock,
                Some(slot),
                RollbackReason::DigestVerificationFailed.description_zh(),
                e,
            )
        })?;
        let candidate_epoch = self.next_epoch;
        let (snapshot, audit_report) =
            match self
                .pipeline
                .migrate_wire_record(&record, &self.target_catalog, candidate_epoch)
            {
                Ok(pair) => pair,
                Err(err) => {
                    let reason = match &err {
                        PresetSwapError::PluginIdentityMismatch(_, _) => {
                            RollbackReason::PluginIdentityMismatch.description_zh()
                        }
                        _ => RollbackReason::MigrationPipelineFailed.description_zh(),
                    };
                    return Err(self.fail_and_record(sample_clock, Some(slot), reason, err));
                }
            };
        let staged_slot = match self
            .channel
            .stage_back_buffer(snapshot.clone(), sample_clock)
        {
            Ok(s) => s,
            Err(err) => {
                self.last_error_zh = Some(err.to_string());
                self.phase = SwapLifecyclePhase::Failed;
                return Err(err);
            }
        };
        self.next_epoch = self.next_epoch.saturating_add(1);
        self.bank.upsert_snapshot(snapshot)?;
        self.slot_failure_streaks.remove(&slot);
        self.phase = SwapLifecyclePhase::PendingAudioCommit;
        self.audit_log.push(format!(
            "[{sample_clock}] 槽位 {slot} 写入缓冲 {staged_slot} 纪元 {candidate_epoch}"
        ));
        Ok(StageWireOutcome {
            staged_slot,
            staged_epoch: candidate_epoch,
            audit_report,
        })
    }

    pub fn commit_on_audio_boundary(
        &mut self,
        sample_clock: u64,
    ) -> Result<Option<SwapCommitReceipt>, PresetSwapError> {
        let receipt = match self
            .channel
            .commit_on_audio_boundary(sample_clock, &self.audio_guard)
        {
            Ok(Some(r)) => r,
            Ok(None) => return Ok(None),
            Err(err) => {
                let tag = RollbackReason::AudioBoundaryBudgetExceeded.description_zh();
                self.last_error_zh = Some(err.to_string());
                self.phase = SwapLifecyclePhase::RolledBack;
                self.audit_log
                    .push(format!("[{sample_clock}] {tag}：{err}"));
                return Err(err);
            }
        };
        self.crossfade
            .arm(receipt.previous_epoch, receipt.committed_epoch);
        self.phase = SwapLifecyclePhase::Crossfading;
        self.audit_log.push(format!(
            "[{sample_clock}] 原子切换：{}->{}",
            receipt.previous_slot, receipt.committed_slot
        ));
        Ok(Some(receipt))
    }

    pub fn advance_audio_block(
        &mut self,
        sample_clock: u64,
        old_samples: &[f64],
        new_samples: &[f64],
        out_samples: &mut [f64],
    ) -> Result<AudioBlockSwapOutcome, PresetSwapError> {
        let report = self
            .crossfade
            .process_block(old_samples, new_samples, out_samples)?;
        if report.anomaly_detected && self.rollback_policy.auto_rollback_on_crossfade_anomaly {
            let reason = match &report.anomaly_reason_zh {
                Some(text) => text.clone(),
                None => RollbackReason::CrossfadeAnomalyDetected
                    .description_zh()
                    .into(),
            };
            let failed_epoch = self.channel.active_epoch();
            self.last_error_zh = Some(reason.clone());
            self.phase = SwapLifecyclePhase::RollingBack;
            let (restored_slot, restored_epoch) = self.channel.atomic_rollback_to_previous()?;
            if let Some(failed_snap) = self.channel.back_snapshot() {
                self.note_slot_failure(failed_snap.slot_index, &reason);
            }
            self.crossfade.arm(failed_epoch, restored_epoch);
            self.phase = SwapLifecyclePhase::RolledBack;
            self.audit_log.push(format!(
                "[{sample_clock}] 淡化异常回滚槽位 {restored_slot} 纪元 {restored_epoch}：{reason}"
            ));
            return Ok(AudioBlockSwapOutcome {
                crossfade_report: report,
                auto_rolled_back: true,
                active_epoch_after: restored_epoch,
            });
        }
        if report.completed && self.phase == SwapLifecyclePhase::Crossfading {
            let to_epoch = self.crossfade.to_epoch;
            self.phase = SwapLifecyclePhase::Committed;
            self.audit_log.push(format!(
                "[{}] 交叉淡化完成，纪元 {} 正式生效",
                sample_clock, to_epoch
            ));
        }
        Ok(AudioBlockSwapOutcome {
            crossfade_report: report,
            auto_rolled_back: false,
            active_epoch_after: self.channel.active_epoch(),
        })
    }

    pub fn trigger_manual_rollback(
        &mut self,
        sample_clock: u64,
        reason: RollbackReason,
    ) -> Result<u64, PresetSwapError> {
        let current_epoch = self.channel.active_epoch();
        if self.channel.is_swap_pending() {
            self.channel.swap_pending.store(false, Ordering::Release);
            self.channel.staging_epoch.store(0, Ordering::Release);
            self.phase = SwapLifecyclePhase::RolledBack;
            self.audit_log.push(format!(
                "[{}] 已取消待提交预设：{}",
                sample_clock,
                reason.description_zh()
            ));
            return Ok(current_epoch);
        }
        if !self
            .phase
            .can_transition_to(SwapLifecyclePhase::RollingBack)
        {
            return Err(PresetSwapError::SwapStateTransitionInvalid(
                self.phase.label_zh().into(),
                SwapLifecyclePhase::RollingBack.label_zh().into(),
            ));
        }
        self.phase = SwapLifecyclePhase::RollingBack;
        let (restored_slot, restored_epoch) = self.channel.atomic_rollback_to_previous()?;
        self.crossfade.arm(current_epoch, restored_epoch);
        self.phase = SwapLifecyclePhase::RolledBack;
        self.audit_log.push(format!(
            "[{sample_clock}] 主动回滚槽位 {restored_slot} 纪元 {restored_epoch}"
        ));
        Ok(restored_epoch)
    }
}

pub fn build_verified_snapshot(
    epoch: u64,
    bank_id: impl Into<String>,
    slot_index: u32,
    preset_name: impl Into<String>,
    plugin_id: impl Into<String>,
    schema_version: SchemaVersion,
    params: BTreeMap<String, f64>,
    preserved_unknowns: BTreeMap<String, f64>,
) -> Result<OfflinePresetSnapshot, PresetSwapError> {
    let bank_id = require_non_empty(&bank_id.into(), "bank_id")?;
    let preset_name = require_non_empty(&preset_name.into(), "preset_name")?;
    let plugin_id = require_non_empty(&plugin_id.into(), "plugin_id")?;
    if let Some((k, _)) = params
        .iter()
        .chain(&preserved_unknowns)
        .find(|(_, v)| !v.is_finite())
    {
        return Err(PresetSwapError::NonFiniteParameterValue(k.clone()));
    }
    let digest = compute_canonical_digest(
        &bank_id,
        slot_index,
        &preset_name,
        &plugin_id,
        schema_version,
        &params,
        &preserved_unknowns,
    );
    Ok(OfflinePresetSnapshot {
        epoch,
        bank_id,
        slot_index,
        preset_name,
        plugin_id,
        schema_version,
        params,
        preserved_unknowns,
        digest,
    })
}

#[cfg(test)]
mod tests;
