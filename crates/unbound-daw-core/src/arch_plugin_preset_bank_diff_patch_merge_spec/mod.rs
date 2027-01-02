use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PluginSemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl PluginSemVer {
    pub fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn is_compatible_with(&self, other: &Self) -> bool {
        self.major == other.major
    }
}

impl fmt::Display for PluginSemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PresetPatchError {
    InvalidSnapshot(String),
    PluginMismatch {
        expected: String,
        actual: String,
    },
    VersionMismatch {
        expected: PluginSemVer,
        actual: PluginSemVer,
    },
    FingerprintMismatch {
        expected: u64,
        actual: u64,
    },
    IllegalPatchOp(String),
    InvalidTolerance(f64),
    InvalidMigrationRule(String),
    MigrationPathNotFound {
        from: PluginSemVer,
        to: PluginSemVer,
    },
}

impl fmt::Display for PresetPatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSnapshot(msg) => write!(f, "预设快照非法：{msg}"),
            Self::PluginMismatch { expected, actual } => {
                write!(f, "插件标识不匹配：预期 {expected}，实际 {actual}")
            }
            Self::VersionMismatch { expected, actual } => {
                write!(f, "插件版本不匹配：预期 {expected}，实际 {actual}")
            }
            Self::FingerprintMismatch { expected, actual } => {
                write!(
                    f,
                    "预设指纹校验失败：预期 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::IllegalPatchOp(msg) => write!(f, "非法补丁操作：{msg}"),
            Self::InvalidTolerance(eps) => write!(f, "浮点容差非法：{eps}"),
            Self::InvalidMigrationRule(msg) => write!(f, "迁移规则非法：{msg}"),
            Self::MigrationPathNotFound { from, to } => {
                write!(f, "未找到从版本 {from} 到版本 {to} 的有效迁移路径")
            }
        }
    }
}

impl Error for PresetPatchError {}

#[derive(Debug, Clone, PartialEq)]
pub enum PresetValue {
    Float(f64),
    Int(i64),
    Bool(bool),
    EnumIndex(u32),
    Text(String),
}

impl PresetValue {
    pub fn is_valid(&self) -> bool {
        match self {
            Self::Float(v) => v.is_finite(),
            Self::Int(_) | Self::Bool(_) | Self::EnumIndex(_) | Self::Text(_) => true,
        }
    }

    pub fn approx_eq(&self, other: &Self, epsilon: f64) -> bool {
        match (self, other) {
            (Self::Float(a), Self::Float(b)) => (a - b).abs() <= epsilon,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::EnumIndex(a), Self::EnumIndex(b)) => a == b,
            (Self::Text(a), Self::Text(b)) => a == b,
            _ => false,
        }
    }

    pub fn average_with(&self, other: &Self) -> Option<Self> {
        match (self, other) {
            (Self::Float(a), Self::Float(b)) => {
                let mid = (a + b) * 0.5;
                if mid.is_finite() {
                    Some(Self::Float(mid))
                } else {
                    None
                }
            }
            (Self::Int(a), Self::Int(b)) => {
                let sum = i128::from(*a) + i128::from(*b);
                let mid = sum / 2;
                i64::try_from(mid).ok().map(Self::Int)
            }
            _ => None,
        }
    }

    fn feed_hash(&self, state: &mut u64) {
        match self {
            Self::Float(v) => {
                fnv1a_byte(state, 1);
                let canonical = if *v == 0.0 { 0.0_f64 } else { *v };
                fnv1a_bytes(state, &canonical.to_bits().to_le_bytes());
            }
            Self::Int(v) => {
                fnv1a_byte(state, 2);
                fnv1a_bytes(state, &v.to_le_bytes());
            }
            Self::Bool(v) => {
                fnv1a_byte(state, 3);
                fnv1a_byte(state, u8::from(*v));
            }
            Self::EnumIndex(v) => {
                fnv1a_byte(state, 4);
                fnv1a_bytes(state, &v.to_le_bytes());
            }
            Self::Text(s) => {
                fnv1a_byte(state, 5);
                fnv1a_len_str(state, s);
            }
        }
    }
}

fn fnv1a_init() -> u64 {
    0xcbf29ce484222325
}

fn fnv1a_byte(state: &mut u64, byte: u8) {
    *state ^= u64::from(byte);
    *state = state.wrapping_mul(0x100000001b3);
}

fn fnv1a_bytes(state: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        fnv1a_byte(state, b);
    }
}

fn fnv1a_len_str(state: &mut u64, s: &str) {
    fnv1a_bytes(state, &(s.len() as u64).to_le_bytes());
    fnv1a_bytes(state, s.as_bytes());
}

fn validate_param_path(path: &str) -> Result<(), PresetPatchError> {
    if path.is_empty() {
        return Err(PresetPatchError::InvalidSnapshot(String::from(
            "参数路径不能为空",
        )));
    }
    if path.starts_with('.') || path.ends_with('.') || path.contains("..") {
        return Err(PresetPatchError::InvalidSnapshot(format!(
            "参数路径格式非法：{path}"
        )));
    }
    Ok(())
}

fn validate_tolerance(epsilon: f64) -> Result<(), PresetPatchError> {
    if !epsilon.is_finite() || epsilon < 0.0 {
        return Err(PresetPatchError::InvalidTolerance(epsilon));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetSnapshot {
    pub preset_id: String,
    pub preset_name: String,
    pub plugin_id: String,
    pub plugin_version: PluginSemVer,
    pub tags: BTreeSet<String>,
    pub params: BTreeMap<String, PresetValue>,
}

impl PresetSnapshot {
    pub fn new(
        preset_id: impl Into<String>,
        preset_name: impl Into<String>,
        plugin_id: impl Into<String>,
        plugin_version: PluginSemVer,
    ) -> Self {
        Self {
            preset_id: preset_id.into(),
            preset_name: preset_name.into(),
            plugin_id: plugin_id.into(),
            plugin_version,
            tags: BTreeSet::new(),
            params: BTreeMap::new(),
        }
    }

    pub fn with_param(mut self, path: impl Into<String>, value: PresetValue) -> Self {
        self.params.insert(path.into(), value);
        self
    }

    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.insert(tag.into());
        self
    }

    pub fn validate(&self) -> Result<(), PresetPatchError> {
        if self.preset_id.trim().is_empty() {
            return Err(PresetPatchError::InvalidSnapshot(String::from(
                "预设标识不能为空",
            )));
        }
        if self.preset_name.trim().is_empty() {
            return Err(PresetPatchError::InvalidSnapshot(String::from(
                "预设名称不能为空",
            )));
        }
        if self.plugin_id.trim().is_empty() {
            return Err(PresetPatchError::InvalidSnapshot(String::from(
                "插件标识不能为空",
            )));
        }
        for tag in &self.tags {
            if tag.trim().is_empty() {
                return Err(PresetPatchError::InvalidSnapshot(String::from(
                    "预设标签不能为空白字符串",
                )));
            }
        }
        for (path, value) in &self.params {
            validate_param_path(path)?;
            if !value.is_valid() {
                return Err(PresetPatchError::InvalidSnapshot(format!(
                    "参数 {path} 包含非有限浮点值"
                )));
            }
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = fnv1a_init();
        fnv1a_len_str(&mut h, &self.plugin_id);
        fnv1a_bytes(&mut h, &self.plugin_version.major.to_le_bytes());
        fnv1a_bytes(&mut h, &self.plugin_version.minor.to_le_bytes());
        fnv1a_bytes(&mut h, &self.plugin_version.patch.to_le_bytes());
        fnv1a_bytes(&mut h, &(self.tags.len() as u64).to_le_bytes());
        for tag in &self.tags {
            fnv1a_len_str(&mut h, tag);
        }
        fnv1a_bytes(&mut h, &(self.params.len() as u64).to_le_bytes());
        for (path, value) in &self.params {
            fnv1a_len_str(&mut h, path);
            value.feed_hash(&mut h);
        }
        h
    }

    pub fn subtree(&self, prefix: &str) -> BTreeMap<String, PresetValue> {
        let mut out = BTreeMap::new();
        let dot_prefix = format!("{prefix}.");
        for (path, value) in &self.params {
            if path == prefix || path.starts_with(&dot_prefix) {
                out.insert(path.clone(), value.clone());
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PresetDiffOp {
    AddParam {
        path: String,
        value: PresetValue,
    },
    RemoveParam {
        path: String,
        previous: PresetValue,
    },
    UpdateParam {
        path: String,
        before: PresetValue,
        after: PresetValue,
    },
    AddTag {
        tag: String,
    },
    RemoveTag {
        tag: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetPatch {
    pub plugin_id: String,
    pub source_version: PluginSemVer,
    pub target_version: PluginSemVer,
    pub base_fingerprint: u64,
    pub target_fingerprint: u64,
    pub ops: Vec<PresetDiffOp>,
}

impl PresetPatch {
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty() && self.source_version == self.target_version
    }

    pub fn invert(&self) -> Self {
        let mut inverted_ops = Vec::with_capacity(self.ops.len());
        for op in &self.ops {
            let rev = match op {
                PresetDiffOp::AddParam { path, value } => PresetDiffOp::RemoveParam {
                    path: path.clone(),
                    previous: value.clone(),
                },
                PresetDiffOp::RemoveParam { path, previous } => PresetDiffOp::AddParam {
                    path: path.clone(),
                    value: previous.clone(),
                },
                PresetDiffOp::UpdateParam {
                    path,
                    before,
                    after,
                } => PresetDiffOp::UpdateParam {
                    path: path.clone(),
                    before: after.clone(),
                    after: before.clone(),
                },
                PresetDiffOp::AddTag { tag } => PresetDiffOp::RemoveTag { tag: tag.clone() },
                PresetDiffOp::RemoveTag { tag } => PresetDiffOp::AddTag { tag: tag.clone() },
            };
            inverted_ops.push(rev);
        }
        Self {
            plugin_id: self.plugin_id.clone(),
            source_version: self.target_version,
            target_version: self.source_version,
            base_fingerprint: self.target_fingerprint,
            target_fingerprint: self.base_fingerprint,
            ops: inverted_ops,
        }
    }
}

pub fn compute_preset_diff(
    base: &PresetSnapshot,
    target: &PresetSnapshot,
    float_epsilon: f64,
) -> Result<PresetPatch, PresetPatchError> {
    validate_tolerance(float_epsilon)?;
    base.validate()?;
    target.validate()?;
    if base.plugin_id != target.plugin_id {
        return Err(PresetPatchError::PluginMismatch {
            expected: base.plugin_id.clone(),
            actual: target.plugin_id.clone(),
        });
    }

    let mut ops = Vec::new();
    for tag in base.tags.difference(&target.tags) {
        ops.push(PresetDiffOp::RemoveTag { tag: tag.clone() });
    }
    for tag in target.tags.difference(&base.tags) {
        ops.push(PresetDiffOp::AddTag { tag: tag.clone() });
    }

    let mut all_paths = BTreeSet::new();
    for k in base.params.keys() {
        all_paths.insert(k.clone());
    }
    for k in target.params.keys() {
        all_paths.insert(k.clone());
    }

    for path in all_paths {
        match (base.params.get(&path), target.params.get(&path)) {
            (None, Some(after)) => {
                ops.push(PresetDiffOp::AddParam {
                    path,
                    value: after.clone(),
                });
            }
            (Some(before), None) => {
                ops.push(PresetDiffOp::RemoveParam {
                    path,
                    previous: before.clone(),
                });
            }
            (Some(before), Some(after)) => {
                if !before.approx_eq(after, float_epsilon) {
                    ops.push(PresetDiffOp::UpdateParam {
                        path,
                        before: before.clone(),
                        after: after.clone(),
                    });
                }
            }
            (None, None) => {}
        }
    }

    Ok(PresetPatch {
        plugin_id: base.plugin_id.clone(),
        source_version: base.plugin_version,
        target_version: target.plugin_version,
        base_fingerprint: base.fingerprint(),
        target_fingerprint: target.fingerprint(),
        ops,
    })
}

pub fn apply_preset_patch(
    base: &PresetSnapshot,
    patch: &PresetPatch,
    float_epsilon: f64,
) -> Result<PresetSnapshot, PresetPatchError> {
    validate_tolerance(float_epsilon)?;
    base.validate()?;
    if base.plugin_id != patch.plugin_id {
        return Err(PresetPatchError::PluginMismatch {
            expected: base.plugin_id.clone(),
            actual: patch.plugin_id.clone(),
        });
    }
    if base.plugin_version != patch.source_version {
        return Err(PresetPatchError::VersionMismatch {
            expected: patch.source_version,
            actual: base.plugin_version,
        });
    }
    let actual_base_fp = base.fingerprint();
    if actual_base_fp != patch.base_fingerprint {
        return Err(PresetPatchError::FingerprintMismatch {
            expected: patch.base_fingerprint,
            actual: actual_base_fp,
        });
    }

    let mut next = base.clone();
    next.plugin_version = patch.target_version;

    for op in &patch.ops {
        match op {
            PresetDiffOp::AddParam { path, value } => {
                validate_param_path(path)?;
                if !value.is_valid() {
                    return Err(PresetPatchError::IllegalPatchOp(format!(
                        "新增参数 {path} 的数值非法"
                    )));
                }
                if next.params.contains_key(path) {
                    return Err(PresetPatchError::IllegalPatchOp(format!(
                        "无法新增已存在的参数：{path}"
                    )));
                }
                next.params.insert(path.clone(), value.clone());
            }
            PresetDiffOp::RemoveParam { path, previous } => {
                let Some(existing) = next.params.get(path) else {
                    return Err(PresetPatchError::IllegalPatchOp(format!(
                        "无法移除不存在的参数：{path}"
                    )));
                };
                if !existing.approx_eq(previous, float_epsilon) {
                    return Err(PresetPatchError::IllegalPatchOp(format!(
                        "移除参数 {path} 时前置值不匹配"
                    )));
                }
                next.params.remove(path);
            }
            PresetDiffOp::UpdateParam {
                path,
                before,
                after,
            } => {
                if !after.is_valid() {
                    return Err(PresetPatchError::IllegalPatchOp(format!(
                        "更新参数 {path} 的目标值非法"
                    )));
                }
                let Some(existing) = next.params.get(path) else {
                    return Err(PresetPatchError::IllegalPatchOp(format!(
                        "无法更新不存在的参数：{path}"
                    )));
                };
                if !existing.approx_eq(before, float_epsilon) {
                    return Err(PresetPatchError::IllegalPatchOp(format!(
                        "更新参数 {path} 时前置值不匹配"
                    )));
                }
                next.params.insert(path.clone(), after.clone());
            }
            PresetDiffOp::AddTag { tag } => {
                if tag.trim().is_empty() {
                    return Err(PresetPatchError::IllegalPatchOp(String::from(
                        "无法添加空白标签",
                    )));
                }
                if !next.tags.insert(tag.clone()) {
                    return Err(PresetPatchError::IllegalPatchOp(format!(
                        "无法重复添加已存在的标签：{tag}"
                    )));
                }
            }
            PresetDiffOp::RemoveTag { tag } => {
                if !next.tags.remove(tag) {
                    return Err(PresetPatchError::IllegalPatchOp(format!(
                        "无法移除不存在的标签：{tag}"
                    )));
                }
            }
        }
    }

    let actual_target_fp = next.fingerprint();
    if actual_target_fp != patch.target_fingerprint {
        return Err(PresetPatchError::FingerprintMismatch {
            expected: patch.target_fingerprint,
            actual: actual_target_fp,
        });
    }

    Ok(next)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolutionPolicy {
    Base,
    Ours,
    Theirs,
    Average,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamConflict {
    pub path: String,
    pub base: Option<PresetValue>,
    pub ours: Option<PresetValue>,
    pub theirs: Option<PresetValue>,
    pub resolved: Option<PresetValue>,
    pub resolution_note: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MergeReport {
    pub merged: PresetSnapshot,
    pub conflicts: Vec<ParamConflict>,
    pub auto_merged_count: usize,
    pub diagnostics: Vec<String>,
}

fn opt_value_eq(a: Option<&PresetValue>, b: Option<&PresetValue>, epsilon: f64) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => x.approx_eq(y, epsilon),
        _ => false,
    }
}

pub fn three_way_merge(
    base: &PresetSnapshot,
    ours: &PresetSnapshot,
    theirs: &PresetSnapshot,
    policy: ConflictResolutionPolicy,
    float_epsilon: f64,
) -> Result<MergeReport, PresetPatchError> {
    validate_tolerance(float_epsilon)?;
    base.validate()?;
    ours.validate()?;
    theirs.validate()?;

    if base.plugin_id != ours.plugin_id {
        return Err(PresetPatchError::PluginMismatch {
            expected: base.plugin_id.clone(),
            actual: ours.plugin_id.clone(),
        });
    }
    if base.plugin_id != theirs.plugin_id {
        return Err(PresetPatchError::PluginMismatch {
            expected: base.plugin_id.clone(),
            actual: theirs.plugin_id.clone(),
        });
    }
    if !base.plugin_version.is_compatible_with(&ours.plugin_version) {
        return Err(PresetPatchError::VersionMismatch {
            expected: base.plugin_version,
            actual: ours.plugin_version,
        });
    }
    if !base
        .plugin_version
        .is_compatible_with(&theirs.plugin_version)
    {
        return Err(PresetPatchError::VersionMismatch {
            expected: base.plugin_version,
            actual: theirs.plugin_version,
        });
    }

    let merged_version = if ours.plugin_version >= theirs.plugin_version {
        ours.plugin_version
    } else {
        theirs.plugin_version
    };

    let mut merged = PresetSnapshot::new(
        ours.preset_id.clone(),
        ours.preset_name.clone(),
        base.plugin_id.clone(),
        merged_version,
    );

    let mut auto_merged_count = 0usize;
    let mut conflicts = Vec::new();
    let mut diagnostics = Vec::new();

    let mut all_tags = BTreeSet::new();
    for t in base
        .tags
        .iter()
        .chain(ours.tags.iter())
        .chain(theirs.tags.iter())
    {
        all_tags.insert(t.clone());
    }

    for tag in all_tags {
        let in_base = base.tags.contains(&tag);
        let in_ours = ours.tags.contains(&tag);
        let in_theirs = theirs.tags.contains(&tag);
        let keep = if in_ours == in_theirs {
            if in_ours != in_base {
                auto_merged_count += 1;
            }
            in_ours
        } else if in_ours == in_base {
            auto_merged_count += 1;
            in_theirs
        } else {
            auto_merged_count += 1;
            in_ours
        };
        if keep {
            merged.tags.insert(tag);
        }
    }

    let mut all_paths = BTreeSet::new();
    for k in base
        .params
        .keys()
        .chain(ours.params.keys())
        .chain(theirs.params.keys())
    {
        all_paths.insert(k.clone());
    }

    for path in all_paths {
        let b = base.params.get(&path);
        let o = ours.params.get(&path);
        let t = theirs.params.get(&path);

        if opt_value_eq(o, t, float_epsilon) {
            if !opt_value_eq(b, o, float_epsilon) {
                auto_merged_count += 1;
            }
            if let Some(val) = o {
                merged.params.insert(path, val.clone());
            }
            continue;
        }

        if opt_value_eq(b, o, float_epsilon) {
            auto_merged_count += 1;
            if let Some(val) = t {
                merged.params.insert(path, val.clone());
            }
            continue;
        }

        if opt_value_eq(b, t, float_epsilon) {
            auto_merged_count += 1;
            if let Some(val) = o {
                merged.params.insert(path, val.clone());
            }
            continue;
        }

        let (resolved, note) = match policy {
            ConflictResolutionPolicy::Base => {
                (b.cloned(), String::from("已按基准优先策略保留基准值"))
            }
            ConflictResolutionPolicy::Ours => {
                (o.cloned(), String::from("已按己方优先策略采用己方值"))
            }
            ConflictResolutionPolicy::Theirs => {
                (t.cloned(), String::from("已按他方优先策略采用他方值"))
            }
            ConflictResolutionPolicy::Average => match (o, t) {
                (Some(ov), Some(tv)) => match ov.average_with(tv) {
                    Some(avg) => (Some(avg), String::from("已按均值策略计算双边数值中点")),
                    None => (
                        Some(ov.clone()),
                        String::from("非数值或类型不一致参数无法求均值，已回退采用己方值"),
                    ),
                },
                _ => (
                    o.cloned(),
                    String::from("存在参数缺失冲突无法求均值，已回退采用己方值"),
                ),
            },
        };

        if let Some(val) = &resolved {
            merged.params.insert(path.clone(), val.clone());
        }

        diagnostics.push(format!("参数 {path} 发生三路合并冲突：{note}"));
        conflicts.push(ParamConflict {
            path,
            base: b.cloned(),
            ours: o.cloned(),
            theirs: t.cloned(),
            resolved,
            resolution_note: note,
        });
    }

    Ok(MergeReport {
        merged,
        conflicts,
        auto_merged_count,
        diagnostics,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum MigrationAction {
    RenameParam {
        from: String,
        to: String,
    },
    ScaleFloatParam {
        path: String,
        factor: f64,
        offset: f64,
        min_clamp: Option<f64>,
        max_clamp: Option<f64>,
    },
    AddDefaultParam {
        path: String,
        default_value: PresetValue,
    },
    RemoveObsoleteParam {
        path: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationRule {
    pub from_version: PluginSemVer,
    pub to_version: PluginSemVer,
    pub description: String,
    pub actions: Vec<MigrationAction>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationReport {
    pub migrated: PresetSnapshot,
    pub applied_steps: Vec<(PluginSemVer, PluginSemVer)>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MigrationChain {
    pub plugin_id: String,
    pub rules: Vec<MigrationRule>,
}

impl MigrationChain {
    pub fn new(plugin_id: impl Into<String>) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            rules: Vec::new(),
        }
    }

    pub fn add_rule(&mut self, rule: MigrationRule) -> Result<(), PresetPatchError> {
        if rule.from_version >= rule.to_version {
            return Err(PresetPatchError::InvalidMigrationRule(format!(
                "迁移规则目标版本 {} 必须高于源版本 {}",
                rule.to_version, rule.from_version
            )));
        }
        if self
            .rules
            .iter()
            .any(|r| r.from_version == rule.from_version && r.to_version == rule.to_version)
        {
            return Err(PresetPatchError::InvalidMigrationRule(format!(
                "重复定义从 {} 到 {} 的迁移规则",
                rule.from_version, rule.to_version
            )));
        }
        for action in &rule.actions {
            match action {
                MigrationAction::RenameParam { from, to } => {
                    validate_param_path(from)?;
                    validate_param_path(to)?;
                }
                MigrationAction::ScaleFloatParam {
                    path,
                    factor,
                    offset,
                    min_clamp,
                    max_clamp,
                } => {
                    validate_param_path(path)?;
                    if !factor.is_finite() || !offset.is_finite() {
                        return Err(PresetPatchError::InvalidMigrationRule(format!(
                            "缩放规则参数 {path} 的系数或偏移必须为有限浮点数"
                        )));
                    }
                    if let Some(lo) = min_clamp
                        && !lo.is_finite()
                    {
                        return Err(PresetPatchError::InvalidMigrationRule(format!(
                            "缩放规则参数 {path} 的下界必须为有限浮点数"
                        )));
                    }
                    if let Some(hi) = max_clamp
                        && !hi.is_finite()
                    {
                        return Err(PresetPatchError::InvalidMigrationRule(format!(
                            "缩放规则参数 {path} 的上界必须为有限浮点数"
                        )));
                    }
                    if let (Some(lo), Some(hi)) = (min_clamp, max_clamp)
                        && lo > hi
                    {
                        return Err(PresetPatchError::InvalidMigrationRule(format!(
                            "缩放规则参数 {path} 的钳位下界不能大于上界"
                        )));
                    }
                }
                MigrationAction::AddDefaultParam {
                    path,
                    default_value,
                } => {
                    validate_param_path(path)?;
                    if !default_value.is_valid() {
                        return Err(PresetPatchError::InvalidMigrationRule(format!(
                            "新增默认参数 {path} 包含非法数值"
                        )));
                    }
                }
                MigrationAction::RemoveObsoleteParam { path } => {
                    validate_param_path(path)?;
                }
            }
        }
        self.rules.push(rule);
        Ok(())
    }

    pub fn migrate(
        &self,
        snapshot: &PresetSnapshot,
        target_version: PluginSemVer,
    ) -> Result<MigrationReport, PresetPatchError> {
        snapshot.validate()?;
        if snapshot.plugin_id != self.plugin_id {
            return Err(PresetPatchError::PluginMismatch {
                expected: self.plugin_id.clone(),
                actual: snapshot.plugin_id.clone(),
            });
        }
        if target_version < snapshot.plugin_version {
            return Err(PresetPatchError::MigrationPathNotFound {
                from: snapshot.plugin_version,
                to: target_version,
            });
        }
        if target_version == snapshot.plugin_version {
            return Ok(MigrationReport {
                migrated: snapshot.clone(),
                applied_steps: Vec::new(),
                diagnostics: vec![String::from("当前快照已处于目标版本，无需执行迁移")],
            });
        }

        let mut adjacency: BTreeMap<PluginSemVer, BTreeMap<PluginSemVer, usize>> = BTreeMap::new();
        for (idx, rule) in self.rules.iter().enumerate() {
            adjacency
                .entry(rule.from_version)
                .or_default()
                .insert(rule.to_version, idx);
        }

        let mut queue = VecDeque::new();
        let mut parent: BTreeMap<PluginSemVer, (PluginSemVer, usize)> = BTreeMap::new();
        let mut visited = BTreeSet::new();
        visited.insert(snapshot.plugin_version);
        queue.push_back(snapshot.plugin_version);

        let mut found = false;
        while let Some(cur) = queue.pop_front() {
            if cur == target_version {
                found = true;
                break;
            }
            if let Some(edges) = adjacency.get(&cur) {
                for (&next_ver, &rule_idx) in edges {
                    if next_ver <= target_version && visited.insert(next_ver) {
                        parent.insert(next_ver, (cur, rule_idx));
                        queue.push_back(next_ver);
                    }
                }
            }
        }

        if !found {
            return Err(PresetPatchError::MigrationPathNotFound {
                from: snapshot.plugin_version,
                to: target_version,
            });
        }

        let mut rule_indices = Vec::new();
        let mut cursor = target_version;
        while cursor != snapshot.plugin_version {
            let Some(&(prev_ver, rule_idx)) = parent.get(&cursor) else {
                return Err(PresetPatchError::MigrationPathNotFound {
                    from: snapshot.plugin_version,
                    to: target_version,
                });
            };
            rule_indices.push(rule_idx);
            cursor = prev_ver;
        }
        rule_indices.reverse();

        let mut current = snapshot.clone();
        let mut applied_steps = Vec::with_capacity(rule_indices.len());
        let mut diagnostics = Vec::new();

        for idx in rule_indices {
            let rule = &self.rules[idx];
            for action in &rule.actions {
                match action {
                    MigrationAction::RenameParam { from, to } => {
                        if let Some(val) = current.params.remove(from) {
                            current.params.insert(to.clone(), val);
                            diagnostics.push(format!(
                                "版本 {} -> {}：参数 {from} 已重命名为 {to}",
                                rule.from_version, rule.to_version
                            ));
                        }
                    }
                    MigrationAction::ScaleFloatParam {
                        path,
                        factor,
                        offset,
                        min_clamp,
                        max_clamp,
                    } => {
                        if let Some(PresetValue::Float(v)) = current.params.get_mut(path) {
                            let mut scaled = (*v) * (*factor) + (*offset);
                            if let Some(lo) = min_clamp
                                && scaled < *lo
                            {
                                scaled = *lo;
                            }
                            if let Some(hi) = max_clamp
                                && scaled > *hi
                            {
                                scaled = *hi;
                            }
                            *v = scaled;
                            diagnostics.push(format!(
                                "版本 {} -> {}：参数 {path} 已缩放至 {scaled}",
                                rule.from_version, rule.to_version
                            ));
                        }
                    }
                    MigrationAction::AddDefaultParam {
                        path,
                        default_value,
                    } => {
                        if !current.params.contains_key(path) {
                            current.params.insert(path.clone(), default_value.clone());
                            diagnostics.push(format!(
                                "版本 {} -> {}：已补齐默认参数 {path}",
                                rule.from_version, rule.to_version
                            ));
                        }
                    }
                    MigrationAction::RemoveObsoleteParam { path } => {
                        if current.params.remove(path).is_some() {
                            diagnostics.push(format!(
                                "版本 {} -> {}：已移除废弃参数 {path}",
                                rule.from_version, rule.to_version
                            ));
                        }
                    }
                }
            }
            current.plugin_version = rule.to_version;
            applied_steps.push((rule.from_version, rule.to_version));
            diagnostics.push(format!(
                "完成迁移步骤 {} -> {}：{}",
                rule.from_version, rule.to_version, rule.description
            ));
        }

        Ok(MigrationReport {
            migrated: current,
            applied_steps,
            diagnostics,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbSlotId {
    SlotA,
    SlotB,
}

impl AbSlotId {
    pub fn other(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AbCompareBank {
    slot_a: PresetSnapshot,
    slot_b: PresetSnapshot,
    active_slot: AbSlotId,
    history_undo: Vec<PresetPatch>,
    history_redo: Vec<PresetPatch>,
}

impl AbCompareBank {
    pub fn new(initial: PresetSnapshot) -> Result<Self, PresetPatchError> {
        initial.validate()?;
        Ok(Self {
            slot_a: initial.clone(),
            slot_b: initial,
            active_slot: AbSlotId::SlotA,
            history_undo: Vec::new(),
            history_redo: Vec::new(),
        })
    }

    pub fn active_slot(&self) -> AbSlotId {
        self.active_slot
    }

    pub fn active_snapshot(&self) -> &PresetSnapshot {
        self.slot_snapshot(self.active_slot)
    }

    pub fn slot_snapshot(&self, slot: AbSlotId) -> &PresetSnapshot {
        match slot {
            AbSlotId::SlotA => &self.slot_a,
            AbSlotId::SlotB => &self.slot_b,
        }
    }

    pub fn toggle_active(&mut self) -> AbSlotId {
        self.active_slot = self.active_slot.other();
        self.active_slot
    }

    pub fn copy_active_to_other(&mut self) {
        match self.active_slot {
            AbSlotId::SlotA => self.slot_b = self.slot_a.clone(),
            AbSlotId::SlotB => self.slot_a = self.slot_b.clone(),
        }
    }

    pub fn swap_slots(&mut self) {
        std::mem::swap(&mut self.slot_a, &mut self.slot_b);
    }

    pub fn update_active(
        &mut self,
        next: PresetSnapshot,
        float_epsilon: f64,
    ) -> Result<PresetPatch, PresetPatchError> {
        let patch = compute_preset_diff(self.active_snapshot(), &next, float_epsilon)?;
        let applied = apply_preset_patch(self.active_snapshot(), &patch, float_epsilon)?;
        match self.active_slot {
            AbSlotId::SlotA => self.slot_a = applied,
            AbSlotId::SlotB => self.slot_b = applied,
        }
        if !patch.is_empty() {
            self.history_undo.push(patch.clone());
            self.history_redo.clear();
        }
        Ok(patch)
    }

    pub fn diff_a_to_b(&self, float_epsilon: f64) -> Result<PresetPatch, PresetPatchError> {
        compute_preset_diff(&self.slot_a, &self.slot_b, float_epsilon)
    }

    pub fn undo_active(&mut self, float_epsilon: f64) -> Result<bool, PresetPatchError> {
        let Some(last_patch) = self.history_undo.pop() else {
            return Ok(false);
        };
        let reverse = last_patch.invert();
        let restored = apply_preset_patch(self.active_snapshot(), &reverse, float_epsilon)?;
        match self.active_slot {
            AbSlotId::SlotA => self.slot_a = restored,
            AbSlotId::SlotB => self.slot_b = restored,
        }
        self.history_redo.push(last_patch);
        Ok(true)
    }

    pub fn redo_active(&mut self, float_epsilon: f64) -> Result<bool, PresetPatchError> {
        let Some(patch) = self.history_redo.pop() else {
            return Ok(false);
        };
        let reapplied = apply_preset_patch(self.active_snapshot(), &patch, float_epsilon)?;
        match self.active_slot {
            AbSlotId::SlotA => self.slot_a = reapplied,
            AbSlotId::SlotB => self.slot_b = reapplied,
        }
        self.history_undo.push(patch);
        Ok(true)
    }

    pub fn undo_depth(&self) -> usize {
        self.history_undo.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.history_redo.len()
    }
}
