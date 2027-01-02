use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Auv3ParameterAddress(pub u64);

impl Auv3ParameterAddress {
    pub fn raw(self) -> u64 {
        self.0
    }

    pub fn is_valid(self) -> bool {
        self.0 != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Auv3ObserverToken(pub u64);

impl Auv3ObserverToken {
    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auv3ParameterUnit {
    Normalized,
    Indexed,
    Boolean,
    Percent,
    Seconds,
    SampleFrames,
    Phase,
    Rate,
    Hertz,
    Cents,
    RelativeSemiTone,
    MidiNoteNumber,
    MidiController,
    Decibels,
    LinearGain,
    Degrees,
    EqualPowerCrossfade,
    MixerFaderCurve,
    Pan,
    Meters,
    AbsoluteCents,
    Octaves,
    Bpm,
    Beats,
    Milliseconds,
    Ratio,
    CustomUnit,
}

impl Auv3ParameterUnit {
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Normalized => "",
            Self::Indexed => "",
            Self::Boolean => "",
            Self::Percent => "%",
            Self::Seconds => "s",
            Self::SampleFrames => "smp",
            Self::Phase => "rad",
            Self::Rate => "x",
            Self::Hertz => "Hz",
            Self::Cents => "ct",
            Self::RelativeSemiTone => "st",
            Self::MidiNoteNumber => "note",
            Self::MidiController => "cc",
            Self::Decibels => "dB",
            Self::LinearGain => "gain",
            Self::Degrees => "deg",
            Self::EqualPowerCrossfade => "xfade",
            Self::MixerFaderCurve => "fader",
            Self::Pan => "pan",
            Self::Meters => "m",
            Self::AbsoluteCents => "act",
            Self::Octaves => "oct",
            Self::Bpm => "BPM",
            Self::Beats => "beats",
            Self::Milliseconds => "ms",
            Self::Ratio => ":1",
            Self::CustomUnit => "unit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Auv3ParameterFlags {
    pub is_readable: bool,
    pub is_writable: bool,
    pub can_ramp: bool,
    pub is_high_resolution: bool,
    pub values_have_strings: bool,
    pub is_non_real_time: bool,
    pub is_meta: bool,
    pub is_global_meta: bool,
    pub is_expert_mode: bool,
    pub is_display_logarithmic: bool,
    pub skip_undo: bool,
}

impl Default for Auv3ParameterFlags {
    fn default() -> Self {
        Self {
            is_readable: true,
            is_writable: true,
            can_ramp: true,
            is_high_resolution: true,
            values_have_strings: false,
            is_non_real_time: false,
            is_meta: false,
            is_global_meta: false,
            is_expert_mode: false,
            is_display_logarithmic: false,
            skip_undo: false,
        }
    }
}

impl Auv3ParameterFlags {
    pub fn read_only_meter() -> Self {
        Self {
            is_readable: true,
            is_writable: false,
            can_ramp: false,
            is_high_resolution: false,
            values_have_strings: false,
            is_non_real_time: false,
            is_meta: false,
            is_global_meta: false,
            is_expert_mode: false,
            is_display_logarithmic: false,
            skip_undo: true,
        }
    }

    pub fn validate(self, path: &str, min_value: f32) -> Result<(), Auv3TreeError> {
        if !self.is_readable && !self.is_writable {
            return Err(Auv3TreeError::InvalidFlags {
                path: path.to_string(),
                reason: "参数至少需要具备可读或可写标志之一".to_string(),
            });
        }
        if self.can_ramp && !self.is_writable {
            return Err(Auv3TreeError::InvalidFlags {
                path: path.to_string(),
                reason: "不可写参数禁止声明平滑斜坡能力".to_string(),
            });
        }
        if self.is_global_meta && !self.is_meta {
            return Err(Auv3TreeError::InvalidFlags {
                path: path.to_string(),
                reason: "全局元参数必须同时声明元参数标志".to_string(),
            });
        }
        if self.is_display_logarithmic && min_value <= 0.0 {
            return Err(Auv3TreeError::InvalidFlags {
                path: path.to_string(),
                reason: "对数显示参数的最小值必须大于零".to_string(),
            });
        }
        if self.is_non_real_time && self.can_ramp {
            return Err(Auv3TreeError::InvalidFlags {
                path: path.to_string(),
                reason: "非实时参数不允许开启实时斜坡能力".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Auv3ParameterSpec {
    pub address: Auv3ParameterAddress,
    pub identifier: String,
    pub display_name: String,
    pub unit: Auv3ParameterUnit,
    pub min_value: f32,
    pub max_value: f32,
    pub default_value: f32,
    pub value_strings: Vec<String>,
    pub dependent_addresses: Vec<Auv3ParameterAddress>,
    pub flags: Auv3ParameterFlags,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Auv3ParameterGroupSpec {
    pub identifier: String,
    pub display_name: String,
    pub display_order: Vec<String>,
    pub children: BTreeMap<String, Auv3TreeNode>,
}

impl Auv3ParameterGroupSpec {
    pub fn new(identifier: &str, display_name: &str) -> Self {
        Self {
            identifier: identifier.to_string(),
            display_name: display_name.to_string(),
            display_order: Vec::new(),
            children: BTreeMap::new(),
        }
    }

    pub fn insert_child(&mut self, node: Auv3TreeNode) -> Result<(), Auv3TreeError> {
        let key = node.identifier().to_string();
        if key.is_empty() {
            return Err(Auv3TreeError::InvalidIdentifier {
                identifier: key,
                reason: "节点标识符不能为空".to_string(),
            });
        }
        if self.children.contains_key(&key) {
            return Err(Auv3TreeError::DuplicatePath {
                path: format!("{}.{}", self.identifier, key),
            });
        }
        self.display_order.push(key.clone());
        self.children.insert(key, node);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Auv3TreeNode {
    Group(Auv3ParameterGroupSpec),
    Parameter(Auv3ParameterSpec),
}

impl Auv3TreeNode {
    pub fn identifier(&self) -> &str {
        match self {
            Self::Group(group) => &group.identifier,
            Self::Parameter(param) => &param.identifier,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Auv3ParameterTree {
    root: Auv3ParameterGroupSpec,
    max_depth: usize,
    address_to_path: BTreeMap<u64, String>,
    path_to_address: BTreeMap<String, u64>,
    parameters: BTreeMap<u64, Auv3ParameterSpec>,
    current_values: BTreeMap<u64, f32>,
}

impl Auv3ParameterTree {
    pub fn build_validated(
        root: Auv3ParameterGroupSpec,
        max_depth: usize,
    ) -> Result<Self, Auv3TreeError> {
        if max_depth == 0 {
            return Err(Auv3TreeError::InvalidTreeDepth {
                actual: 1,
                limit: 0,
            });
        }
        validate_identifier(&root.identifier)?;
        if root.display_name.trim().is_empty() {
            return Err(Auv3TreeError::EmptyDisplayName {
                path: root.identifier.clone(),
            });
        }

        let mut address_to_path = BTreeMap::new();
        let mut path_to_address = BTreeMap::new();
        let mut parameters = BTreeMap::new();
        let mut current_values = BTreeMap::new();

        collect_group(
            &root,
            &root.identifier,
            1,
            max_depth,
            &mut address_to_path,
            &mut path_to_address,
            &mut parameters,
            &mut current_values,
        )?;

        validate_dependencies(&parameters, &address_to_path)?;

        Ok(Self {
            root,
            max_depth,
            address_to_path,
            path_to_address,
            parameters,
            current_values,
        })
    }

    pub fn root(&self) -> &Auv3ParameterGroupSpec {
        &self.root
    }

    pub fn max_depth(&self) -> usize {
        self.max_depth
    }

    pub fn parameter_count(&self) -> usize {
        self.parameters.len()
    }

    pub fn all_addresses(&self) -> BTreeSet<u64> {
        self.parameters.keys().copied().collect()
    }

    pub fn path_for_address(&self, address: Auv3ParameterAddress) -> Option<&str> {
        self.address_to_path.get(&address.raw()).map(String::as_str)
    }

    pub fn address_for_path(&self, path: &str) -> Option<Auv3ParameterAddress> {
        self.path_to_address
            .get(path)
            .copied()
            .map(Auv3ParameterAddress)
    }

    pub fn lookup_by_address(
        &self,
        address: Auv3ParameterAddress,
    ) -> Option<(&str, &Auv3ParameterSpec)> {
        let raw = address.raw();
        let path = self.address_to_path.get(&raw)?;
        let spec = self.parameters.get(&raw)?;
        Some((path.as_str(), spec))
    }

    pub fn lookup_by_path(&self, path: &str) -> Option<&Auv3ParameterSpec> {
        let raw = self.path_to_address.get(path)?;
        self.parameters.get(raw)
    }

    pub fn current_value(&self, address: Auv3ParameterAddress) -> Result<f32, Auv3TreeError> {
        self.current_values
            .get(&address.raw())
            .copied()
            .ok_or(Auv3TreeError::UnknownAddress {
                address: address.raw(),
            })
    }

    pub fn set_value(
        &mut self,
        address: Auv3ParameterAddress,
        value: f32,
    ) -> Result<f32, Auv3TreeError> {
        let raw = address.raw();
        let spec = self
            .parameters
            .get(&raw)
            .ok_or(Auv3TreeError::UnknownAddress { address: raw })?;
        if !value.is_finite() {
            return Err(Auv3TreeError::NonFiniteValue {
                address: raw,
                value_debug: format!("{value}"),
            });
        }
        let clamped = value.clamp(spec.min_value, spec.max_value);
        self.current_values.insert(raw, clamped);
        Ok(clamped)
    }

    pub fn snapshot_values(&self) -> BTreeMap<u64, f32> {
        self.current_values.clone()
    }

    pub fn normalize_value(
        &self,
        address: Auv3ParameterAddress,
        value: f32,
    ) -> Result<f32, Auv3TreeError> {
        let raw = address.raw();
        let spec = self
            .parameters
            .get(&raw)
            .ok_or(Auv3TreeError::UnknownAddress { address: raw })?;
        if !value.is_finite() {
            return Err(Auv3TreeError::NonFiniteValue {
                address: raw,
                value_debug: format!("{value}"),
            });
        }
        let clamped = value.clamp(spec.min_value, spec.max_value);
        let span = spec.max_value - spec.min_value;
        if span <= f32::EPSILON {
            return Ok(0.0);
        }
        if spec.flags.is_display_logarithmic && spec.min_value > 0.0 {
            let ratio = spec.max_value / spec.min_value;
            let norm = (clamped / spec.min_value).ln() / ratio.ln();
            Ok(norm.clamp(0.0, 1.0))
        } else {
            Ok(((clamped - spec.min_value) / span).clamp(0.0, 1.0))
        }
    }

    pub fn denormalize_value(
        &self,
        address: Auv3ParameterAddress,
        normalized: f32,
    ) -> Result<f32, Auv3TreeError> {
        let raw = address.raw();
        let spec = self
            .parameters
            .get(&raw)
            .ok_or(Auv3TreeError::UnknownAddress { address: raw })?;
        if !normalized.is_finite() {
            return Err(Auv3TreeError::NonFiniteValue {
                address: raw,
                value_debug: format!("{normalized}"),
            });
        }
        let clamped = normalized.clamp(0.0, 1.0);
        if spec.flags.is_display_logarithmic && spec.min_value > 0.0 {
            let ratio = spec.max_value / spec.min_value;
            let value = spec.min_value * ratio.powf(clamped);
            Ok(value.clamp(spec.min_value, spec.max_value))
        } else {
            let value = spec.min_value + (spec.max_value - spec.min_value) * clamped;
            Ok(value.clamp(spec.min_value, spec.max_value))
        }
    }

    pub fn format_display_value(
        &self,
        address: Auv3ParameterAddress,
        value: f32,
    ) -> Result<String, Auv3TreeError> {
        let raw = address.raw();
        let spec = self
            .parameters
            .get(&raw)
            .ok_or(Auv3TreeError::UnknownAddress { address: raw })?;
        if !value.is_finite() {
            return Err(Auv3TreeError::NonFiniteValue {
                address: raw,
                value_debug: format!("{value}"),
            });
        }
        let clamped = value.clamp(spec.min_value, spec.max_value);
        match spec.unit {
            Auv3ParameterUnit::Boolean => {
                if clamped >= 0.5 {
                    Ok("开启".to_string())
                } else {
                    Ok("关闭".to_string())
                }
            }
            Auv3ParameterUnit::Indexed => {
                let offset = (clamped - spec.min_value).round() as isize;
                if offset < 0 {
                    return Err(Auv3TreeError::ValueOutOfRange {
                        address: raw,
                        min: spec.min_value,
                        max: spec.max_value,
                        actual: value,
                    });
                }
                let index = offset as usize;
                spec.value_strings
                    .get(index)
                    .cloned()
                    .ok_or(Auv3TreeError::ValueOutOfRange {
                        address: raw,
                        min: spec.min_value,
                        max: spec.max_value,
                        actual: value,
                    })
            }
            _ => {
                let suffix = spec.unit.suffix();
                if suffix.is_empty() {
                    Ok(format!("{clamped:.2}"))
                } else {
                    Ok(format!("{clamped:.2} {suffix}"))
                }
            }
        }
    }
}

fn validate_identifier(identifier: &str) -> Result<(), Auv3TreeError> {
    if identifier.is_empty() {
        return Err(Auv3TreeError::InvalidIdentifier {
            identifier: identifier.to_string(),
            reason: "标识符不能为空".to_string(),
        });
    }
    let first = identifier.chars().next();
    let valid_first = match first {
        Some(ch) => ch.is_ascii_alphabetic() || ch == '_',
        None => false,
    };
    if !valid_first {
        return Err(Auv3TreeError::InvalidIdentifier {
            identifier: identifier.to_string(),
            reason: "标识符首字符必须为英文字母或下划线".to_string(),
        });
    }
    if !identifier
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err(Auv3TreeError::InvalidIdentifier {
            identifier: identifier.to_string(),
            reason: "标识符仅允许英文字母、数字、下划线或连字符".to_string(),
        });
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn collect_group(
    group: &Auv3ParameterGroupSpec,
    group_path: &str,
    depth: usize,
    max_depth: usize,
    address_to_path: &mut BTreeMap<u64, String>,
    path_to_address: &mut BTreeMap<String, u64>,
    parameters: &mut BTreeMap<u64, Auv3ParameterSpec>,
    current_values: &mut BTreeMap<u64, f32>,
) -> Result<(), Auv3TreeError> {
    if depth > max_depth {
        return Err(Auv3TreeError::InvalidTreeDepth {
            actual: depth,
            limit: max_depth,
        });
    }
    let mut seen_order = BTreeSet::new();
    for entry in &group.display_order {
        if !seen_order.insert(entry.clone()) {
            return Err(Auv3TreeError::DuplicateDisplayOrderEntry {
                group_path: group_path.to_string(),
                child_identifier: entry.clone(),
            });
        }
        if !group.children.contains_key(entry) {
            return Err(Auv3TreeError::UnknownDisplayOrderEntry {
                group_path: group_path.to_string(),
                child_identifier: entry.clone(),
            });
        }
    }

    for (key, node) in &group.children {
        if key != node.identifier() {
            return Err(Auv3TreeError::InvalidIdentifier {
                identifier: key.clone(),
                reason: "子项映射键与节点标识符不一致".to_string(),
            });
        }
        validate_identifier(key)?;
        let child_path = format!("{group_path}.{key}");
        match node {
            Auv3TreeNode::Group(sub_group) => {
                if sub_group.display_name.trim().is_empty() {
                    return Err(Auv3TreeError::EmptyDisplayName { path: child_path });
                }
                collect_group(
                    sub_group,
                    &child_path,
                    depth + 1,
                    max_depth,
                    address_to_path,
                    path_to_address,
                    parameters,
                    current_values,
                )?;
            }
            Auv3TreeNode::Parameter(param) => {
                if depth + 1 > max_depth {
                    return Err(Auv3TreeError::InvalidTreeDepth {
                        actual: depth + 1,
                        limit: max_depth,
                    });
                }
                validate_parameter(param, &child_path)?;
                let raw = param.address.raw();
                if let Some(existing) = address_to_path.get(&raw) {
                    return Err(Auv3TreeError::DuplicateAddress {
                        address: raw,
                        first_path: existing.clone(),
                        second_path: child_path,
                    });
                }
                if path_to_address.contains_key(&child_path) {
                    return Err(Auv3TreeError::DuplicatePath { path: child_path });
                }
                address_to_path.insert(raw, child_path.clone());
                path_to_address.insert(child_path, raw);
                current_values.insert(raw, param.default_value);
                parameters.insert(raw, param.clone());
            }
        }
    }
    Ok(())
}

fn validate_parameter(param: &Auv3ParameterSpec, path: &str) -> Result<(), Auv3TreeError> {
    if !param.address.is_valid() {
        return Err(Auv3TreeError::ReservedAddress {
            path: path.to_string(),
        });
    }
    if param.display_name.trim().is_empty() {
        return Err(Auv3TreeError::EmptyDisplayName {
            path: path.to_string(),
        });
    }
    if !param.min_value.is_finite()
        || !param.max_value.is_finite()
        || !param.default_value.is_finite()
    {
        return Err(Auv3TreeError::NonFiniteRange {
            path: path.to_string(),
        });
    }
    if param.min_value > param.max_value {
        return Err(Auv3TreeError::InvalidRange {
            path: path.to_string(),
            min: param.min_value,
            max: param.max_value,
        });
    }
    if param.default_value < param.min_value || param.default_value > param.max_value {
        return Err(Auv3TreeError::DefaultOutOfRange {
            path: path.to_string(),
            min: param.min_value,
            max: param.max_value,
            default_value: param.default_value,
        });
    }
    param.flags.validate(path, param.min_value)?;

    match param.unit {
        Auv3ParameterUnit::Boolean => {
            if (param.min_value - 0.0).abs() > f32::EPSILON
                || (param.max_value - 1.0).abs() > f32::EPSILON
            {
                return Err(Auv3TreeError::InvalidBooleanRange {
                    path: path.to_string(),
                });
            }
        }
        Auv3ParameterUnit::Indexed => {
            if param.value_strings.is_empty() {
                return Err(Auv3TreeError::MissingIndexedLabels {
                    path: path.to_string(),
                });
            }
            let expected = (param.max_value - param.min_value).round() as usize + 1;
            if param.value_strings.len() != expected {
                return Err(Auv3TreeError::IndexedLabelCountMismatch {
                    path: path.to_string(),
                    expected,
                    actual: param.value_strings.len(),
                });
            }
        }
        _ => {}
    }

    if param.flags.values_have_strings && param.value_strings.is_empty() {
        return Err(Auv3TreeError::MissingIndexedLabels {
            path: path.to_string(),
        });
    }

    Ok(())
}

fn validate_dependencies(
    parameters: &BTreeMap<u64, Auv3ParameterSpec>,
    address_to_path: &BTreeMap<u64, String>,
) -> Result<(), Auv3TreeError> {
    for (&addr, spec) in parameters {
        for dep in &spec.dependent_addresses {
            let dep_raw = dep.raw();
            if dep_raw == addr {
                return Err(Auv3TreeError::DependencyCycle { address: addr });
            }
            if !parameters.contains_key(&dep_raw) {
                let path = match address_to_path.get(&addr) {
                    Some(p) => p.clone(),
                    None => String::new(),
                };
                return Err(Auv3TreeError::UnknownDependency {
                    path,
                    dependency_address: dep_raw,
                });
            }
        }
    }

    let mut visited = BTreeSet::new();
    let mut stack = BTreeSet::new();
    for &addr in parameters.keys() {
        if !visited.contains(&addr) {
            dfs_dependency_cycle(addr, parameters, &mut visited, &mut stack)?;
        }
    }
    Ok(())
}

fn dfs_dependency_cycle(
    node: u64,
    parameters: &BTreeMap<u64, Auv3ParameterSpec>,
    visited: &mut BTreeSet<u64>,
    stack: &mut BTreeSet<u64>,
) -> Result<(), Auv3TreeError> {
    visited.insert(node);
    stack.insert(node);
    if let Some(spec) = parameters.get(&node) {
        for dep in &spec.dependent_addresses {
            let next = dep.raw();
            if stack.contains(&next) {
                return Err(Auv3TreeError::DependencyCycle { address: next });
            }
            if !visited.contains(&next) {
                dfs_dependency_cycle(next, parameters, visited, stack)?;
            }
        }
    }
    stack.remove(&node);
    Ok(())
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Auv3AddressMigrationMap {
    old_to_new: BTreeMap<u64, u64>,
}

impl Auv3AddressMigrationMap {
    pub fn insert(
        &mut self,
        old_address: Auv3ParameterAddress,
        new_address: Auv3ParameterAddress,
    ) -> Result<(), Auv3TreeError> {
        let old_raw = old_address.raw();
        let new_raw = new_address.raw();
        if old_raw == 0 || new_raw == 0 {
            return Err(Auv3TreeError::ReservedAddress {
                path: "迁移映射".to_string(),
            });
        }
        if self
            .old_to_new
            .values()
            .any(|&existing| existing == new_raw)
        {
            return Err(Auv3TreeError::DuplicateMigrationTarget {
                target_address: new_raw,
            });
        }
        self.old_to_new.insert(old_raw, new_raw);
        Ok(())
    }

    pub fn resolve(&self, old_address: Auv3ParameterAddress) -> Option<Auv3ParameterAddress> {
        self.old_to_new
            .get(&old_address.raw())
            .copied()
            .map(Auv3ParameterAddress)
    }

    pub fn entries(&self) -> &BTreeMap<u64, u64> {
        &self.old_to_new
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Auv3TreeCompatibilityReport {
    pub preserved_addresses: BTreeSet<u64>,
    pub added_addresses: BTreeSet<u64>,
    pub removed_addresses: BTreeSet<u64>,
    pub remapped_addresses: BTreeMap<u64, u64>,
    pub incompatible_range_changes: BTreeSet<u64>,
    pub unit_changes: BTreeSet<u64>,
}

impl Auv3TreeCompatibilityReport {
    pub fn is_backward_compatible(&self) -> bool {
        self.removed_addresses.is_empty()
            && self.incompatible_range_changes.is_empty()
            && self.unit_changes.is_empty()
    }
}

pub fn compare_parameter_trees(
    baseline: &Auv3ParameterTree,
    candidate: &Auv3ParameterTree,
    migration: &Auv3AddressMigrationMap,
) -> Result<Auv3TreeCompatibilityReport, Auv3TreeError> {
    for &target in migration.old_to_new.values() {
        if !candidate.parameters.contains_key(&target) {
            return Err(Auv3TreeError::UnknownAddress { address: target });
        }
    }

    let mut preserved_addresses = BTreeSet::new();
    let mut removed_addresses = BTreeSet::new();
    let mut remapped_addresses = BTreeMap::new();
    let mut incompatible_range_changes = BTreeSet::new();
    let mut unit_changes = BTreeSet::new();
    let mut matched_targets = BTreeSet::new();

    for (&old_addr, old_spec) in &baseline.parameters {
        let target_addr = match migration.old_to_new.get(&old_addr) {
            Some(&mapped) => {
                remapped_addresses.insert(old_addr, mapped);
                mapped
            }
            None => old_addr,
        };
        match candidate.parameters.get(&target_addr) {
            Some(new_spec) => {
                matched_targets.insert(target_addr);
                if target_addr == old_addr {
                    preserved_addresses.insert(old_addr);
                }
                if new_spec.min_value > old_spec.min_value
                    || new_spec.max_value < old_spec.max_value
                {
                    incompatible_range_changes.insert(old_addr);
                }
                if new_spec.unit != old_spec.unit {
                    unit_changes.insert(old_addr);
                }
            }
            None => {
                removed_addresses.insert(old_addr);
            }
        }
    }

    let mut added_addresses = BTreeSet::new();
    for &new_addr in candidate.parameters.keys() {
        if !matched_targets.contains(&new_addr) {
            added_addresses.insert(new_addr);
        }
    }

    Ok(Auv3TreeCompatibilityReport {
        preserved_addresses,
        added_addresses,
        removed_addresses,
        remapped_addresses,
        incompatible_range_changes,
        unit_changes,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auv3ObserverKind {
    ValueObserver,
    RecordingObserver,
    ParameterListObserver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auv3ObserverState {
    Active,
    Paused,
    Detached,
    Reclaimed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auv3ObserverOrigin {
    HostAutomation,
    UserInterface,
    PresetRecall,
    MidiCcMapping,
    PluginInternal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Auv3AutomationEvent {
    pub address: Auv3ParameterAddress,
    pub value: f32,
    pub ramp_duration_frames: u32,
    pub sample_offset: u32,
    pub origin: Auv3ObserverOrigin,
    pub originator_token: Option<Auv3ObserverToken>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Auv3ObserverDelivery {
    pub token: Auv3ObserverToken,
    pub address: Auv3ParameterAddress,
    pub value: f32,
    pub ramp_duration_frames: u32,
    pub sample_offset: u32,
    pub origin: Auv3ObserverOrigin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Auv3ObserverRecord {
    pub token: Auv3ObserverToken,
    pub owner_tag: String,
    pub kind: Auv3ObserverKind,
    pub state: Auv3ObserverState,
    pub watched_addresses: BTreeSet<u64>,
    pub delivered_count: u64,
    pub skipped_self_count: u64,
}

#[derive(Debug, Clone)]
pub struct Auv3ObserverRegistry {
    next_token: u64,
    max_observers: usize,
    max_queued_events: usize,
    records: BTreeMap<u64, Auv3ObserverRecord>,
    address_subscribers: BTreeMap<u64, BTreeSet<u64>>,
    pending_events: Vec<Auv3AutomationEvent>,
}

impl Auv3ObserverRegistry {
    pub fn new(max_observers: usize, max_queued_events: usize) -> Self {
        Self {
            next_token: 1,
            max_observers,
            max_queued_events,
            records: BTreeMap::new(),
            address_subscribers: BTreeMap::new(),
            pending_events: Vec::new(),
        }
    }

    pub fn active_count(&self) -> usize {
        self.records
            .values()
            .filter(|rec| rec.state == Auv3ObserverState::Active)
            .count()
    }

    pub fn pending_event_count(&self) -> usize {
        self.pending_events.len()
    }

    pub fn record(&self, token: Auv3ObserverToken) -> Option<&Auv3ObserverRecord> {
        self.records.get(&token.raw())
    }

    pub fn register(
        &mut self,
        tree: &Auv3ParameterTree,
        owner_tag: &str,
        kind: Auv3ObserverKind,
        addresses: &BTreeSet<u64>,
    ) -> Result<Auv3ObserverToken, Auv3TreeError> {
        if owner_tag.trim().is_empty() {
            return Err(Auv3TreeError::EmptyObserverOwner);
        }
        let live_count = self
            .records
            .values()
            .filter(|rec| {
                matches!(
                    rec.state,
                    Auv3ObserverState::Active | Auv3ObserverState::Paused
                )
            })
            .count();
        if live_count >= self.max_observers {
            return Err(Auv3TreeError::ObserverLimitExceeded {
                limit: self.max_observers,
            });
        }
        let watched_addresses = if addresses.is_empty() {
            tree.all_addresses()
        } else {
            for &addr in addresses {
                if !tree.parameters.contains_key(&addr) {
                    return Err(Auv3TreeError::UnknownAddress { address: addr });
                }
            }
            addresses.clone()
        };

        let token_id = self.next_token;
        self.next_token = self.next_token.saturating_add(1);
        for &addr in &watched_addresses {
            self.address_subscribers
                .entry(addr)
                .or_default()
                .insert(token_id);
        }
        self.records.insert(
            token_id,
            Auv3ObserverRecord {
                token: Auv3ObserverToken(token_id),
                owner_tag: owner_tag.to_string(),
                kind,
                state: Auv3ObserverState::Active,
                watched_addresses,
                delivered_count: 0,
                skipped_self_count: 0,
            },
        );
        Ok(Auv3ObserverToken(token_id))
    }

    pub fn pause(&mut self, token: Auv3ObserverToken) -> Result<(), Auv3TreeError> {
        let rec = self
            .records
            .get_mut(&token.raw())
            .ok_or(Auv3TreeError::UnknownObserverToken { token: token.raw() })?;
        if rec.state != Auv3ObserverState::Active {
            return Err(Auv3TreeError::InvalidObserverTransition {
                token: token.raw(),
                current: rec.state,
                action: "暂停".to_string(),
            });
        }
        rec.state = Auv3ObserverState::Paused;
        Ok(())
    }

    pub fn resume(&mut self, token: Auv3ObserverToken) -> Result<(), Auv3TreeError> {
        let rec = self
            .records
            .get_mut(&token.raw())
            .ok_or(Auv3TreeError::UnknownObserverToken { token: token.raw() })?;
        if rec.state != Auv3ObserverState::Paused {
            return Err(Auv3TreeError::InvalidObserverTransition {
                token: token.raw(),
                current: rec.state,
                action: "恢复".to_string(),
            });
        }
        rec.state = Auv3ObserverState::Active;
        Ok(())
    }

    pub fn detach(&mut self, token: Auv3ObserverToken) -> Result<(), Auv3TreeError> {
        let raw = token.raw();
        let watched = {
            let rec = self
                .records
                .get_mut(&raw)
                .ok_or(Auv3TreeError::UnknownObserverToken { token: raw })?;
            if matches!(
                rec.state,
                Auv3ObserverState::Detached | Auv3ObserverState::Reclaimed
            ) {
                return Err(Auv3TreeError::InvalidObserverTransition {
                    token: raw,
                    current: rec.state,
                    action: "解绑".to_string(),
                });
            }
            rec.state = Auv3ObserverState::Detached;
            rec.watched_addresses.clone()
        };
        for addr in watched {
            if let Some(subs) = self.address_subscribers.get_mut(&addr) {
                subs.remove(&raw);
                if subs.is_empty() {
                    self.address_subscribers.remove(&addr);
                }
            }
        }
        Ok(())
    }

    pub fn reclaim_detached(&mut self) -> usize {
        let mut reclaimed = 0usize;
        for rec in self.records.values_mut() {
            if rec.state == Auv3ObserverState::Detached {
                rec.state = Auv3ObserverState::Reclaimed;
                reclaimed = reclaimed.saturating_add(1);
            }
        }
        reclaimed
    }

    pub fn enqueue_event(
        &mut self,
        tree: &mut Auv3ParameterTree,
        event: Auv3AutomationEvent,
    ) -> Result<(), Auv3TreeError> {
        if self.pending_events.len() >= self.max_queued_events {
            return Err(Auv3TreeError::EventQueueFull {
                limit: self.max_queued_events,
            });
        }
        let raw = event.address.raw();
        let spec = tree
            .parameters
            .get(&raw)
            .ok_or(Auv3TreeError::UnknownAddress { address: raw })?;
        if !spec.flags.is_writable
            && matches!(
                event.origin,
                Auv3ObserverOrigin::HostAutomation
                    | Auv3ObserverOrigin::UserInterface
                    | Auv3ObserverOrigin::MidiCcMapping
            )
        {
            return Err(Auv3TreeError::ReadOnlyParameterWrite { address: raw });
        }
        if event.ramp_duration_frames > 0 && !spec.flags.can_ramp {
            return Err(Auv3TreeError::RampNotSupported { address: raw });
        }
        let clamped = tree.set_value(event.address, event.value)?;
        self.pending_events.push(Auv3AutomationEvent {
            address: event.address,
            value: clamped,
            ramp_duration_frames: event.ramp_duration_frames,
            sample_offset: event.sample_offset,
            origin: event.origin,
            originator_token: event.originator_token,
        });
        Ok(())
    }

    pub fn dispatch_next_batch(&mut self, max_events: usize) -> Vec<Auv3ObserverDelivery> {
        let count = max_events.min(self.pending_events.len());
        let batch: Vec<Auv3AutomationEvent> = self.pending_events.drain(0..count).collect();
        let mut deliveries = Vec::new();
        for event in batch {
            let raw_addr = event.address.raw();
            let subscriber_tokens: Vec<u64> = match self.address_subscribers.get(&raw_addr) {
                Some(set) => set.iter().copied().collect(),
                None => continue,
            };
            for token_id in subscriber_tokens {
                let rec = match self.records.get_mut(&token_id) {
                    Some(r) => r,
                    None => continue,
                };
                if rec.state != Auv3ObserverState::Active {
                    continue;
                }
                if let Some(originator) = event.originator_token
                    && originator.raw() == token_id
                {
                    rec.skipped_self_count = rec.skipped_self_count.saturating_add(1);
                    continue;
                }
                rec.delivered_count = rec.delivered_count.saturating_add(1);
                deliveries.push(Auv3ObserverDelivery {
                    token: Auv3ObserverToken(token_id),
                    address: event.address,
                    value: event.value,
                    ramp_duration_frames: event.ramp_duration_frames,
                    sample_offset: event.sample_offset,
                    origin: event.origin,
                });
            }
        }
        deliveries
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Auv3TreeError {
    InvalidIdentifier {
        identifier: String,
        reason: String,
    },
    EmptyDisplayName {
        path: String,
    },
    ReservedAddress {
        path: String,
    },
    DuplicateAddress {
        address: u64,
        first_path: String,
        second_path: String,
    },
    DuplicatePath {
        path: String,
    },
    UnknownAddress {
        address: u64,
    },
    InvalidTreeDepth {
        actual: usize,
        limit: usize,
    },
    DuplicateDisplayOrderEntry {
        group_path: String,
        child_identifier: String,
    },
    UnknownDisplayOrderEntry {
        group_path: String,
        child_identifier: String,
    },
    NonFiniteRange {
        path: String,
    },
    NonFiniteValue {
        address: u64,
        value_debug: String,
    },
    InvalidRange {
        path: String,
        min: f32,
        max: f32,
    },
    DefaultOutOfRange {
        path: String,
        min: f32,
        max: f32,
        default_value: f32,
    },
    ValueOutOfRange {
        address: u64,
        min: f32,
        max: f32,
        actual: f32,
    },
    InvalidFlags {
        path: String,
        reason: String,
    },
    InvalidBooleanRange {
        path: String,
    },
    MissingIndexedLabels {
        path: String,
    },
    IndexedLabelCountMismatch {
        path: String,
        expected: usize,
        actual: usize,
    },
    UnknownDependency {
        path: String,
        dependency_address: u64,
    },
    DependencyCycle {
        address: u64,
    },
    DuplicateMigrationTarget {
        target_address: u64,
    },
    EmptyObserverOwner,
    ObserverLimitExceeded {
        limit: usize,
    },
    UnknownObserverToken {
        token: u64,
    },
    InvalidObserverTransition {
        token: u64,
        current: Auv3ObserverState,
        action: String,
    },
    EventQueueFull {
        limit: usize,
    },
    ReadOnlyParameterWrite {
        address: u64,
    },
    RampNotSupported {
        address: u64,
    },
}

impl fmt::Display for Auv3TreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { identifier, reason } => {
                write!(f, "参数树标识符无效（{identifier}）：{reason}")
            }
            Self::EmptyDisplayName { path } => {
                write!(f, "参数节点显示名称不能为空：{path}")
            }
            Self::ReservedAddress { path } => {
                write!(f, "参数地址零值为保留值，禁止使用：{path}")
            }
            Self::DuplicateAddress {
                address,
                first_path,
                second_path,
            } => write!(
                f,
                "参数地址冲突（{address}）：{first_path} 与 {second_path}"
            ),
            Self::DuplicatePath { path } => {
                write!(f, "参数树路径重复：{path}")
            }
            Self::UnknownAddress { address } => {
                write!(f, "未找到指定参数地址：{address}")
            }
            Self::InvalidTreeDepth { actual, limit } => {
                write!(f, "参数树层级超出限制：当前 {actual} 层，上限 {limit} 层")
            }
            Self::DuplicateDisplayOrderEntry {
                group_path,
                child_identifier,
            } => write!(
                f,
                "参数组显示顺序存在重复项（{group_path}）：{child_identifier}"
            ),
            Self::UnknownDisplayOrderEntry {
                group_path,
                child_identifier,
            } => write!(
                f,
                "参数组显示顺序引用了未知子项（{group_path}）：{child_identifier}"
            ),
            Self::NonFiniteRange { path } => {
                write!(f, "参数范围包含非有限浮点数：{path}")
            }
            Self::NonFiniteValue {
                address,
                value_debug,
            } => write!(f, "参数值包含非有限浮点数（地址 {address}）：{value_debug}"),
            Self::InvalidRange { path, min, max } => {
                write!(f, "参数范围非法（{path}）：最小值 {min} 大于最大值 {max}")
            }
            Self::DefaultOutOfRange {
                path,
                min,
                max,
                default_value,
            } => write!(
                f,
                "参数默认值超出范围（{path}）：{default_value} 不在 [{min}, {max}] 内"
            ),
            Self::ValueOutOfRange {
                address,
                min,
                max,
                actual,
            } => write!(
                f,
                "参数值超出范围（地址 {address}）：{actual} 不在 [{min}, {max}] 内"
            ),
            Self::InvalidFlags { path, reason } => {
                write!(f, "参数标志配置非法（{path}）：{reason}")
            }
            Self::InvalidBooleanRange { path } => {
                write!(f, "布尔参数范围必须为 0.0 至 1.0：{path}")
            }
            Self::MissingIndexedLabels { path } => {
                write!(f, "索引或带文案参数缺少值标签列表：{path}")
            }
            Self::IndexedLabelCountMismatch {
                path,
                expected,
                actual,
            } => write!(
                f,
                "索引参数标签数量不匹配（{path}）：期望 {expected} 项，实际 {actual} 项"
            ),
            Self::UnknownDependency {
                path,
                dependency_address,
            } => write!(f, "参数依赖目标不存在（{path}）：地址 {dependency_address}"),
            Self::DependencyCycle { address } => {
                write!(f, "参数依赖关系存在循环引用：地址 {address}")
            }
            Self::DuplicateMigrationTarget { target_address } => {
                write!(f, "地址迁移映射存在重复目标地址：{target_address}")
            }
            Self::EmptyObserverOwner => {
                write!(f, "观察者归属标签不能为空")
            }
            Self::ObserverLimitExceeded { limit } => {
                write!(f, "活跃观察者数量已达上限：{limit}")
            }
            Self::UnknownObserverToken { token } => {
                write!(f, "未找到指定观察者令牌：{token}")
            }
            Self::InvalidObserverTransition {
                token,
                current,
                action,
            } => write!(
                f,
                "观察者状态不允许执行{action}（令牌 {token}，当前状态 {current:?}）"
            ),
            Self::EventQueueFull { limit } => {
                write!(f, "自动化事件队列已满：上限 {limit}")
            }
            Self::ReadOnlyParameterWrite { address } => {
                write!(f, "只读参数禁止外部自动化写入：地址 {address}")
            }
            Self::RampNotSupported { address } => {
                write!(f, "参数不支持实时平滑斜坡：地址 {address}")
            }
        }
    }
}

impl Error for Auv3TreeError {}

#[cfg(test)]
mod tests;
