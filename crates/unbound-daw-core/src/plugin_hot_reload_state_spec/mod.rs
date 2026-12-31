#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_PARAMS: usize = 256;
const MAX_KEY_BYTES: usize = 96;
const MAX_PLUGIN_ID_BYTES: usize = 128;
const MAX_OPAQUE_CHUNK_BYTES: usize = 1_048_576;
const MAX_RULES: usize = 256;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const SNAPSHOT_MAGIC: &str = "UBDAW_HRS_V1";

pub fn max_snapshot_params() -> usize {
    MAX_PARAMS
}

pub fn max_opaque_chunk_bytes() -> usize {
    MAX_OPAQUE_CHUNK_BYTES
}

pub fn max_migration_rules() -> usize {
    MAX_RULES
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotReloadStateError {
    EmptyPluginId,
    PluginIdTooLong,
    EmptyParamKey,
    ParamKeyTooLong,
    TooManyParams,
    TooManyRules,
    InvalidSampleRate,
    InvalidWetMix,
    NonFiniteValue,
    NormalizedOutOfRange,
    OpaqueChunkTooLarge,
    OpaqueChunkRejected,
    DuplicateParamId,
    ParamKeyMismatch,
    IncompatibleSchemaVersion,
    PluginIdMismatch,
    ChecksumMismatch,
    StrictMissingRequiredParam,
    StrictDroppedLegacyParam,
    StrictTypeMismatch,
    InvalidMigrationRule,
    InvalidTransactionState,
    InvalidSerializedFormat,
    InvalidHexEncoding,
}

impl fmt::Display for HotReloadStateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::EmptyPluginId => "扩展插件标识不能为空",
            Self::PluginIdTooLong => "扩展插件标识长度超出上限",
            Self::EmptyParamKey => "参数稳定键名不能为空",
            Self::ParamKeyTooLong => "参数稳定键名长度超出上限",
            Self::TooManyParams => "参数数量超出快照允许上限",
            Self::TooManyRules => "状态迁移规则数量超出上限",
            Self::InvalidSampleRate => "采样率无效，必须大于零",
            Self::InvalidWetMix => "干湿比参数必须在零到一之间",
            Self::NonFiniteValue => "参数值必须是有限数值",
            Self::NormalizedOutOfRange => "归一化参数值必须在零到一之间",
            Self::OpaqueChunkTooLarge => "自定义状态数据块超出大小上限",
            Self::OpaqueChunkRejected => "目标版本不接受自定义状态数据块",
            Self::DuplicateParamId => "参数编号存在重复冲突",
            Self::ParamKeyMismatch => "参数映射键名与参数记录不一致",
            Self::IncompatibleSchemaVersion => "状态结构主版本不兼容，拒绝热重载",
            Self::PluginIdMismatch => "目标插件标识与快照标识不一致",
            Self::ChecksumMismatch => "状态快照校验和不匹配，数据可能已损坏",
            Self::StrictMissingRequiredParam => "严格模式下缺少目标版本必需参数",
            Self::StrictDroppedLegacyParam => "严格模式下存在将被丢弃的旧版参数",
            Self::StrictTypeMismatch => "严格模式下参数类型不一致",
            Self::InvalidMigrationRule => "状态迁移规则配置无效",
            Self::InvalidTransactionState => "当前热重载事务状态不允许执行此操作",
            Self::InvalidSerializedFormat => "序列化状态快照格式无效",
            Self::InvalidHexEncoding => "十六进制数据块编码无效",
        };
        f.write_str(message)
    }
}

impl Error for HotReloadStateError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReloadSchemaVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl ReloadSchemaVersion {
    pub fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn is_compatible_with(self, target: Self) -> bool {
        self.major == target.major
    }

    pub fn is_upgrade_to(self, target: Self) -> bool {
        self.major == target.major
            && (target.minor > self.minor
                || (target.minor == self.minor && target.patch >= self.patch))
    }

    pub fn format_label(self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParamValue {
    Normalized(f64),
    Integer(i64),
    Toggle(bool),
    ChoiceIndex(u32),
}

impl ParamValue {
    pub fn validate(self) -> Result<(), HotReloadStateError> {
        match self {
            Self::Normalized(v) => {
                if !v.is_finite() {
                    return Err(HotReloadStateError::NonFiniteValue);
                }
                if !(0.0..=1.0).contains(&v) {
                    return Err(HotReloadStateError::NormalizedOutOfRange);
                }
                Ok(())
            }
            Self::Integer(_) | Self::Toggle(_) | Self::ChoiceIndex(_) => Ok(()),
        }
    }

    pub fn same_kind(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Normalized(_), Self::Normalized(_))
                | (Self::Integer(_), Self::Integer(_))
                | (Self::Toggle(_), Self::Toggle(_))
                | (Self::ChoiceIndex(_), Self::ChoiceIndex(_))
        )
    }

    fn type_code(self) -> u8 {
        match self {
            Self::Normalized(_) => 1,
            Self::Integer(_) => 2,
            Self::Toggle(_) => 3,
            Self::ChoiceIndex(_) => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CapturedParam {
    pub param_id: u32,
    pub stable_key: String,
    pub value: ParamValue,
    pub automatable: bool,
    pub bypass_sensitive: bool,
}

impl CapturedParam {
    pub fn new(
        param_id: u32,
        stable_key: String,
        value: ParamValue,
        automatable: bool,
        bypass_sensitive: bool,
    ) -> Result<Self, HotReloadStateError> {
        validate_key(&stable_key)?;
        value.validate()?;
        Ok(Self {
            param_id,
            stable_key,
            value,
            automatable,
            bypass_sensitive,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotReloadStateSnapshot {
    pub plugin_id: String,
    pub instance_id: u64,
    pub from_version: ReloadSchemaVersion,
    pub sample_rate_hz: u32,
    pub bypassed: bool,
    pub wet_mix: f64,
    pub params: BTreeMap<String, CapturedParam>,
    pub opaque_chunk: Vec<u8>,
    pub captured_at_block: u64,
    pub checksum_fnv64: u64,
}

impl HotReloadStateSnapshot {
    #[allow(clippy::too_many_arguments)]
    pub fn seal(
        plugin_id: String,
        instance_id: u64,
        from_version: ReloadSchemaVersion,
        sample_rate_hz: u32,
        bypassed: bool,
        wet_mix: f64,
        params: BTreeMap<String, CapturedParam>,
        opaque_chunk: Vec<u8>,
        captured_at_block: u64,
    ) -> Result<Self, HotReloadStateError> {
        let mut snapshot = Self {
            plugin_id,
            instance_id,
            from_version,
            sample_rate_hz,
            bypassed,
            wet_mix,
            params,
            opaque_chunk,
            captured_at_block,
            checksum_fnv64: 0,
        };
        snapshot.validate_fields()?;
        snapshot.checksum_fnv64 = snapshot.compute_checksum();
        Ok(snapshot)
    }

    pub fn validate_fields(&self) -> Result<(), HotReloadStateError> {
        validate_plugin_id(&self.plugin_id)?;
        if self.sample_rate_hz == 0 {
            return Err(HotReloadStateError::InvalidSampleRate);
        }
        if !self.wet_mix.is_finite() || !(0.0..=1.0).contains(&self.wet_mix) {
            return Err(HotReloadStateError::InvalidWetMix);
        }
        if self.params.len() > MAX_PARAMS {
            return Err(HotReloadStateError::TooManyParams);
        }
        if self.opaque_chunk.len() > MAX_OPAQUE_CHUNK_BYTES {
            return Err(HotReloadStateError::OpaqueChunkTooLarge);
        }
        let mut seen_ids = BTreeSet::new();
        for (key, param) in &self.params {
            validate_key(key)?;
            if key != &param.stable_key {
                return Err(HotReloadStateError::ParamKeyMismatch);
            }
            if !seen_ids.insert(param.param_id) {
                return Err(HotReloadStateError::DuplicateParamId);
            }
            param.value.validate()?;
        }
        Ok(())
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash_str(&mut hash, &self.plugin_id);
        hash_bytes(&mut hash, &self.instance_id.to_le_bytes());
        hash_bytes(&mut hash, &self.from_version.major.to_le_bytes());
        hash_bytes(&mut hash, &self.from_version.minor.to_le_bytes());
        hash_bytes(&mut hash, &self.from_version.patch.to_le_bytes());
        hash_bytes(&mut hash, &self.sample_rate_hz.to_le_bytes());
        hash_bytes(&mut hash, &[u8::from(self.bypassed)]);
        hash_f64(&mut hash, self.wet_mix);
        hash_bytes(&mut hash, &self.captured_at_block.to_le_bytes());
        hash_bytes(&mut hash, &(self.params.len() as u64).to_le_bytes());
        for (key, param) in &self.params {
            hash_str(&mut hash, key);
            hash_bytes(&mut hash, &param.param_id.to_le_bytes());
            hash_bytes(&mut hash, &[param.value.type_code()]);
            match param.value {
                ParamValue::Normalized(v) => hash_f64(&mut hash, v),
                ParamValue::Integer(v) => hash_bytes(&mut hash, &v.to_le_bytes()),
                ParamValue::Toggle(v) => hash_bytes(&mut hash, &[u8::from(v)]),
                ParamValue::ChoiceIndex(v) => hash_bytes(&mut hash, &v.to_le_bytes()),
            }
            hash_bytes(&mut hash, &[u8::from(param.automatable)]);
            hash_bytes(&mut hash, &[u8::from(param.bypass_sensitive)]);
        }
        hash_bytes(&mut hash, &(self.opaque_chunk.len() as u64).to_le_bytes());
        hash_bytes(&mut hash, &self.opaque_chunk);
        hash
    }

    pub fn verify_checksum(&self) -> Result<(), HotReloadStateError> {
        self.validate_fields()?;
        if self.compute_checksum() != self.checksum_fnv64 {
            return Err(HotReloadStateError::ChecksumMismatch);
        }
        Ok(())
    }

    pub fn encode_canonical(&self) -> Result<String, HotReloadStateError> {
        self.verify_checksum()?;
        let mut out = String::new();
        out.push_str(SNAPSHOT_MAGIC);
        out.push('\n');
        out.push_str(&format!("plugin_id={}\n", escape_field(&self.plugin_id)));
        out.push_str(&format!("instance_id={}\n", self.instance_id));
        out.push_str(&format!(
            "version={}.{}.{}\n",
            self.from_version.major, self.from_version.minor, self.from_version.patch
        ));
        out.push_str(&format!("sample_rate_hz={}\n", self.sample_rate_hz));
        out.push_str(&format!("bypassed={}\n", u8::from(self.bypassed)));
        out.push_str(&format!("wet_mix_bits={}\n", self.wet_mix.to_bits()));
        out.push_str(&format!("captured_at_block={}\n", self.captured_at_block));
        out.push_str(&format!("opaque_hex={}\n", hex_encode(&self.opaque_chunk)));
        out.push_str(&format!("checksum={:016x}\n", self.checksum_fnv64));
        for (key, param) in &self.params {
            let (kind, payload) = match param.value {
                ParamValue::Normalized(v) => ("n", v.to_bits().to_string()),
                ParamValue::Integer(v) => ("i", v.to_string()),
                ParamValue::Toggle(v) => ("b", u8::from(v).to_string()),
                ParamValue::ChoiceIndex(v) => ("c", v.to_string()),
            };
            out.push_str(&format!(
                "param={}|{}|{}|{}|{}|{}\n",
                escape_field(key),
                param.param_id,
                kind,
                payload,
                u8::from(param.automatable),
                u8::from(param.bypass_sensitive)
            ));
        }
        Ok(out)
    }

    pub fn decode_canonical(input: &str) -> Result<Self, HotReloadStateError> {
        let mut lines = input.lines();
        let magic = lines
            .next()
            .ok_or(HotReloadStateError::InvalidSerializedFormat)?;
        if magic != SNAPSHOT_MAGIC {
            return Err(HotReloadStateError::InvalidSerializedFormat);
        }
        let mut plugin_id = None;
        let mut instance_id = None;
        let mut version = None;
        let mut sample_rate_hz = None;
        let mut bypassed = None;
        let mut wet_mix = None;
        let mut captured_at_block = None;
        let mut opaque_chunk = None;
        let mut checksum_fnv64 = None;
        let mut params = BTreeMap::new();

        for line in lines {
            if line.is_empty() {
                continue;
            }
            let (k, v) = line
                .split_once('=')
                .ok_or(HotReloadStateError::InvalidSerializedFormat)?;
            match k {
                "plugin_id" => plugin_id = Some(unescape_field(v)?),
                "instance_id" => {
                    instance_id = Some(
                        v.parse::<u64>()
                            .map_err(|_| HotReloadStateError::InvalidSerializedFormat)?,
                    );
                }
                "version" => version = Some(parse_version(v)?),
                "sample_rate_hz" => {
                    sample_rate_hz = Some(
                        v.parse::<u32>()
                            .map_err(|_| HotReloadStateError::InvalidSerializedFormat)?,
                    );
                }
                "bypassed" => bypassed = Some(parse_bool_flag(v)?),
                "wet_mix_bits" => {
                    let bits = v
                        .parse::<u64>()
                        .map_err(|_| HotReloadStateError::InvalidSerializedFormat)?;
                    wet_mix = Some(f64::from_bits(bits));
                }
                "captured_at_block" => {
                    captured_at_block = Some(
                        v.parse::<u64>()
                            .map_err(|_| HotReloadStateError::InvalidSerializedFormat)?,
                    );
                }
                "opaque_hex" => opaque_chunk = Some(hex_decode(v)?),
                "checksum" => {
                    checksum_fnv64 = Some(
                        u64::from_str_radix(v, 16)
                            .map_err(|_| HotReloadStateError::InvalidSerializedFormat)?,
                    );
                }
                "param" => {
                    let param = parse_param_line(v)?;
                    if params.insert(param.stable_key.clone(), param).is_some() {
                        return Err(HotReloadStateError::InvalidSerializedFormat);
                    }
                }
                _ => return Err(HotReloadStateError::InvalidSerializedFormat),
            }
        }

        let snapshot = Self {
            plugin_id: plugin_id.ok_or(HotReloadStateError::InvalidSerializedFormat)?,
            instance_id: instance_id.ok_or(HotReloadStateError::InvalidSerializedFormat)?,
            from_version: version.ok_or(HotReloadStateError::InvalidSerializedFormat)?,
            sample_rate_hz: sample_rate_hz.ok_or(HotReloadStateError::InvalidSerializedFormat)?,
            bypassed: bypassed.ok_or(HotReloadStateError::InvalidSerializedFormat)?,
            wet_mix: wet_mix.ok_or(HotReloadStateError::InvalidSerializedFormat)?,
            params,
            opaque_chunk: opaque_chunk.ok_or(HotReloadStateError::InvalidSerializedFormat)?,
            captured_at_block: captured_at_block
                .ok_or(HotReloadStateError::InvalidSerializedFormat)?,
            checksum_fnv64: checksum_fnv64.ok_or(HotReloadStateError::InvalidSerializedFormat)?,
        };
        snapshot.verify_checksum()?;
        Ok(snapshot)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetParamSpec {
    pub param_id: u32,
    pub stable_key: String,
    pub default_value: ParamValue,
    pub automatable: bool,
    pub bypass_sensitive: bool,
    pub deprecated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamMigrationRule {
    RenameKey {
        old_key: String,
        new_key: String,
    },
    LinearRescale {
        key: String,
        scale: f64,
        offset: f64,
    },
    ClampNormalized {
        key: String,
        min: f64,
        max: f64,
    },
    DropLegacy {
        key: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotReloadTargetSpec {
    pub plugin_id: String,
    pub target_version: ReloadSchemaVersion,
    pub params: BTreeMap<String, TargetParamSpec>,
    pub rules: Vec<ParamMigrationRule>,
    pub accepts_opaque_chunk: bool,
    pub max_opaque_chunk_bytes: usize,
    pub preserve_bypass_on_reload: bool,
}

impl HotReloadTargetSpec {
    pub fn validate(&self) -> Result<(), HotReloadStateError> {
        validate_plugin_id(&self.plugin_id)?;
        if self.params.len() > MAX_PARAMS {
            return Err(HotReloadStateError::TooManyParams);
        }
        if self.rules.len() > MAX_RULES {
            return Err(HotReloadStateError::TooManyRules);
        }
        if self.max_opaque_chunk_bytes > MAX_OPAQUE_CHUNK_BYTES {
            return Err(HotReloadStateError::OpaqueChunkTooLarge);
        }
        let mut seen_ids = BTreeSet::new();
        for (key, spec) in &self.params {
            validate_key(key)?;
            if key != &spec.stable_key {
                return Err(HotReloadStateError::ParamKeyMismatch);
            }
            if !seen_ids.insert(spec.param_id) {
                return Err(HotReloadStateError::DuplicateParamId);
            }
            spec.default_value.validate()?;
        }
        for rule in &self.rules {
            match rule {
                ParamMigrationRule::RenameKey { old_key, new_key } => {
                    validate_key(old_key)?;
                    validate_key(new_key)?;
                    if old_key == new_key {
                        return Err(HotReloadStateError::InvalidMigrationRule);
                    }
                }
                ParamMigrationRule::LinearRescale { key, scale, offset } => {
                    validate_key(key)?;
                    if !scale.is_finite() || !offset.is_finite() {
                        return Err(HotReloadStateError::InvalidMigrationRule);
                    }
                }
                ParamMigrationRule::ClampNormalized { key, min, max } => {
                    validate_key(key)?;
                    if !min.is_finite()
                        || !max.is_finite()
                        || !(0.0..=1.0).contains(min)
                        || !(0.0..=1.0).contains(max)
                        || min > max
                    {
                        return Err(HotReloadStateError::InvalidMigrationRule);
                    }
                }
                ParamMigrationRule::DropLegacy { key } => {
                    validate_key(key)?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadPolicy {
    Strict,
    PreserveBestEffort,
    SafeBypassOnWarning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamDisposition {
    Preserved,
    Migrated,
    DefaultedNew,
    DroppedLegacy,
    Clamped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamReconcileItem {
    pub key: String,
    pub disposition: ParamDisposition,
    pub value: Option<ParamValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotReloadPlan {
    pub plugin_id: String,
    pub from_version: ReloadSchemaVersion,
    pub target_version: ReloadSchemaVersion,
    pub policy: ReloadPolicy,
    pub result_bypassed: bool,
    pub result_wet_mix: f64,
    pub items: Vec<ParamReconcileItem>,
    pub restored_params: BTreeMap<String, CapturedParam>,
    pub restored_opaque_chunk: Vec<u8>,
    pub warning_count: usize,
    pub preserved_count: usize,
    pub migrated_count: usize,
    pub defaulted_count: usize,
    pub dropped_count: usize,
    pub clamped_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotReloadStateReport {
    pub plugin_id: String,
    pub from_version: ReloadSchemaVersion,
    pub target_version: ReloadSchemaVersion,
    pub result_bypassed: bool,
    pub preserved_count: usize,
    pub migrated_count: usize,
    pub defaulted_count: usize,
    pub dropped_count: usize,
    pub clamped_count: usize,
    pub warning_count: usize,
    pub opaque_chunk_bytes: usize,
    pub checksum_fnv64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotReloadTransactionState {
    Idle,
    Captured,
    Validated,
    Applied,
    RolledBack,
}

#[derive(Debug, Clone)]
pub struct HotReloadSession {
    state: HotReloadTransactionState,
    checkpoint: Option<HotReloadStateSnapshot>,
    active_plan: Option<HotReloadPlan>,
    last_report: Option<HotReloadStateReport>,
}

impl Default for HotReloadSession {
    fn default() -> Self {
        Self::new()
    }
}

impl HotReloadSession {
    pub fn new() -> Self {
        Self {
            state: HotReloadTransactionState::Idle,
            checkpoint: None,
            active_plan: None,
            last_report: None,
        }
    }

    pub fn state(&self) -> HotReloadTransactionState {
        self.state
    }

    pub fn checkpoint(&self) -> Option<&HotReloadStateSnapshot> {
        self.checkpoint.as_ref()
    }

    pub fn last_report(&self) -> Option<&HotReloadStateReport> {
        self.last_report.as_ref()
    }

    pub fn begin_capture(
        &mut self,
        snapshot: HotReloadStateSnapshot,
    ) -> Result<(), HotReloadStateError> {
        snapshot.verify_checksum()?;
        self.checkpoint = Some(snapshot);
        self.active_plan = None;
        self.state = HotReloadTransactionState::Captured;
        Ok(())
    }

    pub fn plan_reload(
        &mut self,
        target: &HotReloadTargetSpec,
        policy: ReloadPolicy,
    ) -> Result<HotReloadPlan, HotReloadStateError> {
        if self.state != HotReloadTransactionState::Captured
            && self.state != HotReloadTransactionState::Validated
        {
            return Err(HotReloadStateError::InvalidTransactionState);
        }
        let snapshot = self
            .checkpoint
            .as_ref()
            .ok_or(HotReloadStateError::InvalidTransactionState)?;
        let plan = build_hot_reload_plan(snapshot, target, policy)?;
        self.active_plan = Some(plan.clone());
        self.state = HotReloadTransactionState::Validated;
        Ok(plan)
    }

    pub fn commit_reload(&mut self) -> Result<HotReloadStateReport, HotReloadStateError> {
        if self.state != HotReloadTransactionState::Validated {
            return Err(HotReloadStateError::InvalidTransactionState);
        }
        let plan = self
            .active_plan
            .take()
            .ok_or(HotReloadStateError::InvalidTransactionState)?;
        let checksum_fnv64 = self
            .checkpoint
            .as_ref()
            .map(|s| s.checksum_fnv64)
            .unwrap_or(0);
        let report = HotReloadStateReport {
            plugin_id: plan.plugin_id,
            from_version: plan.from_version,
            target_version: plan.target_version,
            result_bypassed: plan.result_bypassed,
            preserved_count: plan.preserved_count,
            migrated_count: plan.migrated_count,
            defaulted_count: plan.defaulted_count,
            dropped_count: plan.dropped_count,
            clamped_count: plan.clamped_count,
            warning_count: plan.warning_count,
            opaque_chunk_bytes: plan.restored_opaque_chunk.len(),
            checksum_fnv64,
        };
        self.last_report = Some(report.clone());
        self.state = HotReloadTransactionState::Applied;
        Ok(report)
    }

    pub fn rollback(&mut self) -> Result<HotReloadStateSnapshot, HotReloadStateError> {
        if self.state == HotReloadTransactionState::Idle {
            return Err(HotReloadStateError::InvalidTransactionState);
        }
        let snapshot = self
            .checkpoint
            .clone()
            .ok_or(HotReloadStateError::InvalidTransactionState)?;
        self.active_plan = None;
        self.state = HotReloadTransactionState::RolledBack;
        Ok(snapshot)
    }
}

pub fn build_hot_reload_plan(
    snapshot: &HotReloadStateSnapshot,
    target: &HotReloadTargetSpec,
    policy: ReloadPolicy,
) -> Result<HotReloadPlan, HotReloadStateError> {
    snapshot.verify_checksum()?;
    target.validate()?;

    if snapshot.plugin_id != target.plugin_id {
        return Err(HotReloadStateError::PluginIdMismatch);
    }
    if !snapshot
        .from_version
        .is_compatible_with(target.target_version)
    {
        return Err(HotReloadStateError::IncompatibleSchemaVersion);
    }

    let restored_opaque_chunk = if snapshot.opaque_chunk.is_empty() {
        Vec::new()
    } else if !target.accepts_opaque_chunk {
        return Err(HotReloadStateError::OpaqueChunkRejected);
    } else if snapshot.opaque_chunk.len() > target.max_opaque_chunk_bytes {
        return Err(HotReloadStateError::OpaqueChunkTooLarge);
    } else {
        snapshot.opaque_chunk.clone()
    };

    let mut working = BTreeMap::new();
    let mut dispositions = BTreeMap::new();
    for (k, p) in &snapshot.params {
        working.insert(k.clone(), p.value);
        dispositions.insert(k.clone(), ParamDisposition::Preserved);
    }

    let mut explicit_drops = BTreeSet::new();
    for rule in &target.rules {
        match rule {
            ParamMigrationRule::RenameKey { old_key, new_key } => {
                if let Some(value) = working.remove(old_key) {
                    dispositions.remove(old_key);
                    working.insert(new_key.clone(), value);
                    dispositions.insert(new_key.clone(), ParamDisposition::Migrated);
                }
            }
            ParamMigrationRule::LinearRescale { key, scale, offset } => {
                if let Some(ParamValue::Normalized(v)) = working.get_mut(key) {
                    let next = (*v) * (*scale) + (*offset);
                    if !next.is_finite() {
                        return Err(HotReloadStateError::NonFiniteValue);
                    }
                    let clamped = next.clamp(0.0, 1.0);
                    *v = clamped;
                    if (clamped - next).abs() > f64::EPSILON {
                        dispositions.insert(key.clone(), ParamDisposition::Clamped);
                    } else {
                        dispositions.insert(key.clone(), ParamDisposition::Migrated);
                    }
                }
            }
            ParamMigrationRule::ClampNormalized { key, min, max } => {
                if let Some(ParamValue::Normalized(v)) = working.get_mut(key) {
                    let clamped = v.clamp(*min, *max);
                    if (clamped - *v).abs() > f64::EPSILON {
                        *v = clamped;
                        dispositions.insert(key.clone(), ParamDisposition::Clamped);
                    }
                }
            }
            ParamMigrationRule::DropLegacy { key } => {
                explicit_drops.insert(key.clone());
            }
        }
    }

    let mut items = Vec::new();
    let mut restored_params = BTreeMap::new();
    let mut preserved_count = 0usize;
    let mut migrated_count = 0usize;
    let mut defaulted_count = 0usize;
    let mut dropped_count = 0usize;
    let mut clamped_count = 0usize;

    for (key, value) in &working {
        if explicit_drops.contains(key) || !target.params.contains_key(key) {
            if policy == ReloadPolicy::Strict {
                return Err(HotReloadStateError::StrictDroppedLegacyParam);
            }
            dropped_count += 1;
            items.push(ParamReconcileItem {
                key: key.clone(),
                disposition: ParamDisposition::DroppedLegacy,
                value: Some(*value),
            });
        }
    }

    for (key, spec) in &target.params {
        match working.get(key).copied() {
            Some(val) if !explicit_drops.contains(key) => {
                if !val.same_kind(spec.default_value) {
                    if policy == ReloadPolicy::Strict {
                        return Err(HotReloadStateError::StrictTypeMismatch);
                    }
                    defaulted_count += 1;
                    let captured = CapturedParam {
                        param_id: spec.param_id,
                        stable_key: key.clone(),
                        value: spec.default_value,
                        automatable: spec.automatable,
                        bypass_sensitive: spec.bypass_sensitive,
                    };
                    restored_params.insert(key.clone(), captured);
                    items.push(ParamReconcileItem {
                        key: key.clone(),
                        disposition: ParamDisposition::DefaultedNew,
                        value: Some(spec.default_value),
                    });
                } else {
                    let disp = dispositions
                        .get(key)
                        .copied()
                        .unwrap_or(ParamDisposition::Preserved);
                    match disp {
                        ParamDisposition::Preserved => preserved_count += 1,
                        ParamDisposition::Migrated => migrated_count += 1,
                        ParamDisposition::Clamped => clamped_count += 1,
                        ParamDisposition::DefaultedNew => defaulted_count += 1,
                        ParamDisposition::DroppedLegacy => dropped_count += 1,
                    }
                    let captured = CapturedParam {
                        param_id: spec.param_id,
                        stable_key: key.clone(),
                        value: val,
                        automatable: spec.automatable,
                        bypass_sensitive: spec.bypass_sensitive,
                    };
                    restored_params.insert(key.clone(), captured);
                    items.push(ParamReconcileItem {
                        key: key.clone(),
                        disposition: disp,
                        value: Some(val),
                    });
                }
            }
            _ => {
                if !spec.deprecated && policy == ReloadPolicy::Strict {
                    return Err(HotReloadStateError::StrictMissingRequiredParam);
                }
                defaulted_count += 1;
                let captured = CapturedParam {
                    param_id: spec.param_id,
                    stable_key: key.clone(),
                    value: spec.default_value,
                    automatable: spec.automatable,
                    bypass_sensitive: spec.bypass_sensitive,
                };
                restored_params.insert(key.clone(), captured);
                items.push(ParamReconcileItem {
                    key: key.clone(),
                    disposition: ParamDisposition::DefaultedNew,
                    value: Some(spec.default_value),
                });
            }
        }
    }

    let warning_count = dropped_count + clamped_count + defaulted_count;
    let base_bypass = if target.preserve_bypass_on_reload {
        snapshot.bypassed
    } else {
        false
    };
    let result_bypassed = if policy == ReloadPolicy::SafeBypassOnWarning && warning_count > 0 {
        true
    } else {
        base_bypass
    };

    Ok(HotReloadPlan {
        plugin_id: target.plugin_id.clone(),
        from_version: snapshot.from_version,
        target_version: target.target_version,
        policy,
        result_bypassed,
        result_wet_mix: snapshot.wet_mix,
        items,
        restored_params,
        restored_opaque_chunk,
        warning_count,
        preserved_count,
        migrated_count,
        defaulted_count,
        dropped_count,
        clamped_count,
    })
}

fn validate_plugin_id(id: &str) -> Result<(), HotReloadStateError> {
    if id.trim().is_empty() {
        return Err(HotReloadStateError::EmptyPluginId);
    }
    if id.len() > MAX_PLUGIN_ID_BYTES {
        return Err(HotReloadStateError::PluginIdTooLong);
    }
    Ok(())
}

fn validate_key(key: &str) -> Result<(), HotReloadStateError> {
    if key.trim().is_empty() {
        return Err(HotReloadStateError::EmptyParamKey);
    }
    if key.len() > MAX_KEY_BYTES {
        return Err(HotReloadStateError::ParamKeyTooLong);
    }
    Ok(())
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn hash_str(hash: &mut u64, s: &str) {
    hash_bytes(hash, &(s.len() as u64).to_le_bytes());
    hash_bytes(hash, s.as_bytes());
}

fn hash_f64(hash: &mut u64, v: f64) {
    let normalized = if v == 0.0 { 0.0 } else { v };
    hash_bytes(hash, &normalized.to_le_bytes());
}

fn escape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\p"),
            '=' => out.push_str("\\e"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(s: &str) -> Result<String, HotReloadStateError> {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let next = chars
                .next()
                .ok_or(HotReloadStateError::InvalidSerializedFormat)?;
            match next {
                '\\' => out.push('\\'),
                'p' => out.push('|'),
                'e' => out.push('='),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                _ => return Err(HotReloadStateError::InvalidSerializedFormat),
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn hex_encode(bytes: &[u8]) -> String {
    let table = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(table[(b >> 4) as usize]));
        out.push(char::from(table[(b & 0x0f) as usize]));
    }
    out
}

fn hex_decode(s: &str) -> Result<Vec<u8>, HotReloadStateError> {
    if !s.len().is_multiple_of(2) {
        return Err(HotReloadStateError::InvalidHexEncoding);
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut idx = 0usize;
    while idx < bytes.len() {
        let hi = decode_nibble(bytes[idx])?;
        let lo = decode_nibble(bytes[idx + 1])?;
        out.push((hi << 4) | lo);
        idx += 2;
    }
    Ok(out)
}

fn decode_nibble(b: u8) -> Result<u8, HotReloadStateError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(HotReloadStateError::InvalidHexEncoding),
    }
}

fn parse_version(s: &str) -> Result<ReloadSchemaVersion, HotReloadStateError> {
    let mut parts = s.split('.');
    let major = parts
        .next()
        .ok_or(HotReloadStateError::InvalidSerializedFormat)?
        .parse::<u16>()
        .map_err(|_| HotReloadStateError::InvalidSerializedFormat)?;
    let minor = parts
        .next()
        .ok_or(HotReloadStateError::InvalidSerializedFormat)?
        .parse::<u16>()
        .map_err(|_| HotReloadStateError::InvalidSerializedFormat)?;
    let patch = parts
        .next()
        .ok_or(HotReloadStateError::InvalidSerializedFormat)?
        .parse::<u16>()
        .map_err(|_| HotReloadStateError::InvalidSerializedFormat)?;
    if parts.next().is_some() {
        return Err(HotReloadStateError::InvalidSerializedFormat);
    }
    Ok(ReloadSchemaVersion::new(major, minor, patch))
}

fn parse_bool_flag(s: &str) -> Result<bool, HotReloadStateError> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(HotReloadStateError::InvalidSerializedFormat),
    }
}

fn parse_param_line(s: &str) -> Result<CapturedParam, HotReloadStateError> {
    let parts: Vec<&str> = s.split('|').collect();
    if parts.len() != 6 {
        return Err(HotReloadStateError::InvalidSerializedFormat);
    }
    let key = unescape_field(parts[0])?;
    let param_id = parts[1]
        .parse::<u32>()
        .map_err(|_| HotReloadStateError::InvalidSerializedFormat)?;
    let value = match parts[2] {
        "n" => {
            let bits = parts[3]
                .parse::<u64>()
                .map_err(|_| HotReloadStateError::InvalidSerializedFormat)?;
            ParamValue::Normalized(f64::from_bits(bits))
        }
        "i" => ParamValue::Integer(
            parts[3]
                .parse::<i64>()
                .map_err(|_| HotReloadStateError::InvalidSerializedFormat)?,
        ),
        "b" => ParamValue::Toggle(parse_bool_flag(parts[3])?),
        "c" => ParamValue::ChoiceIndex(
            parts[3]
                .parse::<u32>()
                .map_err(|_| HotReloadStateError::InvalidSerializedFormat)?,
        ),
        _ => return Err(HotReloadStateError::InvalidSerializedFormat),
    };
    let automatable = parse_bool_flag(parts[4])?;
    let bypass_sensitive = parse_bool_flag(parts[5])?;
    CapturedParam::new(param_id, key, value, automatable, bypass_sensitive)
}
