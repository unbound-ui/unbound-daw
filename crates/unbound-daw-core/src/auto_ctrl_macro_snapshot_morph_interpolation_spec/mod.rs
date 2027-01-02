use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MacroParamId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MacroParamValue {
    Continuous(f64),
    Discrete(i64),
    Toggle(bool),
}

impl MacroParamValue {
    fn matches_kind(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Self::Continuous(_), Self::Continuous(_))
                | (Self::Discrete(_), Self::Discrete(_))
                | (Self::Toggle(_), Self::Toggle(_))
        )
    }

    fn is_finite(&self) -> bool {
        match self {
            Self::Continuous(v) => v.is_finite(),
            Self::Discrete(_) | Self::Toggle(_) => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MorphCurve {
    Linear,
    EaseIn,
    EaseOut,
    SmoothStep,
    Logarithmic { strength: f64 },
}

impl MorphCurve {
    pub fn validate(&self) -> Result<(), MorphError> {
        if let Self::Logarithmic { strength } = self
            && (!strength.is_finite() || *strength <= 0.0)
        {
            return Err(MorphError::InvalidCurveStrength { value: *strength });
        }
        Ok(())
    }

    pub fn apply(&self, position: f64) -> Result<f64, MorphError> {
        if !position.is_finite() || !(0.0..=1.0).contains(&position) {
            return Err(MorphError::InvalidPosition { value: position });
        }
        self.validate()?;
        let t = position;
        let shaped = match self {
            Self::Linear => t,
            Self::EaseIn => t * t,
            Self::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            Self::SmoothStep => t * t * (3.0 - 2.0 * t),
            Self::Logarithmic { strength } => {
                let denom = (1.0 + *strength).ln();
                if denom == 0.0 {
                    t
                } else {
                    (1.0 + *strength * t).ln() / denom
                }
            }
        };
        Ok(shaped.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DiscreteFlipPolicy {
    Midpoint,
    Threshold(f64),
    HoldSource,
    SnapTarget,
}

impl DiscreteFlipPolicy {
    pub fn validate(&self) -> Result<(), MorphError> {
        if let Self::Threshold(threshold) = self
            && (!threshold.is_finite() || !(0.0..=1.0).contains(threshold))
        {
            return Err(MorphError::InvalidThreshold { value: *threshold });
        }
        Ok(())
    }

    pub fn should_flip(&self, effective_t: f64) -> Result<bool, MorphError> {
        if !effective_t.is_finite() || !(0.0..=1.0).contains(&effective_t) {
            return Err(MorphError::InvalidPosition { value: effective_t });
        }
        self.validate()?;
        let flipped = match self {
            Self::Midpoint => effective_t >= 0.5,
            Self::Threshold(threshold) => effective_t >= *threshold,
            Self::HoldSource => effective_t >= 1.0,
            Self::SnapTarget => effective_t > 0.0,
        };
        Ok(flipped)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroParamSpec {
    pub id: MacroParamId,
    pub name: String,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
    pub curve_override: Option<MorphCurve>,
    pub flip_policy: DiscreteFlipPolicy,
    pub locked: bool,
}

impl MacroParamSpec {
    pub fn validate(&self) -> Result<(), MorphError> {
        if self.name.trim().is_empty() {
            return Err(MorphError::EmptyName);
        }
        if let Some(min_v) = self.min_value
            && !min_v.is_finite()
        {
            return Err(MorphError::NonFiniteValue {
                param_id: self.id.0,
            });
        }
        if let Some(max_v) = self.max_value
            && !max_v.is_finite()
        {
            return Err(MorphError::NonFiniteValue {
                param_id: self.id.0,
            });
        }
        if let (Some(min_v), Some(max_v)) = (self.min_value, self.max_value)
            && min_v > max_v
        {
            return Err(MorphError::InvalidBounds {
                param_id: self.id.0,
            });
        }
        if let Some(curve) = &self.curve_override {
            curve.validate()?;
        }
        self.flip_policy.validate()?;
        Ok(())
    }

    fn clamp_continuous(&self, value: f64) -> f64 {
        let low_clamped = match self.min_value {
            Some(min_v) => value.max(min_v),
            None => value,
        };
        match self.max_value {
            Some(max_v) => low_clamped.min(max_v),
            None => low_clamped,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroSnapshot {
    pub id: SnapshotId,
    pub name: String,
    pub values: BTreeMap<MacroParamId, MacroParamValue>,
}

impl MacroSnapshot {
    pub fn validate(&self) -> Result<(), MorphError> {
        if self.name.trim().is_empty() {
            return Err(MorphError::EmptyName);
        }
        for (param_id, value) in &self.values {
            if !value.is_finite() {
                return Err(MorphError::NonFiniteValue {
                    param_id: param_id.0,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphConfig {
    pub default_curve: MorphCurve,
    pub default_flip_policy: DiscreteFlipPolicy,
    pub respect_locked_channels: bool,
    pub clamp_continuous_to_spec: bool,
    pub max_snapshots: usize,
}

impl Default for MorphConfig {
    fn default() -> Self {
        Self {
            default_curve: MorphCurve::Linear,
            default_flip_policy: DiscreteFlipPolicy::Midpoint,
            respect_locked_channels: true,
            clamp_continuous_to_spec: true,
            max_snapshots: 64,
        }
    }
}

impl MorphConfig {
    pub fn validate(&self) -> Result<(), MorphError> {
        self.default_curve.validate()?;
        self.default_flip_policy.validate()?;
        if self.max_snapshots < 2 {
            return Err(MorphError::SnapshotLimitExceeded {
                max_snapshots: self.max_snapshots,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MorphError {
    InvalidPosition { value: f64 },
    InvalidCurveStrength { value: f64 },
    InvalidThreshold { value: f64 },
    InvalidBounds { param_id: u32 },
    NonFiniteValue { param_id: u32 },
    SnapshotNotFound { snapshot_id: u32 },
    SnapshotLimitExceeded { max_snapshots: usize },
    DuplicateSnapshot { snapshot_id: u32 },
    EmptySnapshotSet,
    InsufficientActiveSnapshots,
    TypeMismatch { param_id: u32 },
    MissingParameter { snapshot_id: u32, param_id: u32 },
    InvalidWeight { snapshot_id: u32 },
    EmptyName,
}

impl fmt::Display for MorphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPosition { value } => {
                write!(
                    f,
                    "变形插值位置必须在 0.0 到 1.0 之间且为有限数值，当前为 {value}"
                )
            }
            Self::InvalidCurveStrength { value } => {
                write!(f, "对数变形曲线强度必须为正有限数值，当前为 {value}")
            }
            Self::InvalidThreshold { value } => {
                write!(
                    f,
                    "离散翻转阈值必须在 0.0 到 1.0 之间且为有限数值，当前为 {value}"
                )
            }
            Self::InvalidBounds { param_id } => {
                write!(f, "宏参数 {param_id} 的取值下界不能大于上界")
            }
            Self::NonFiniteValue { param_id } => {
                write!(f, "宏参数 {param_id} 的连续数值必须为有限浮点数")
            }
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到编号为 {snapshot_id} 的宏参数快照")
            }
            Self::SnapshotLimitExceeded { max_snapshots } => {
                write!(
                    f,
                    "宏参数快照数量配置或总数超出限制（上限 {max_snapshots}）"
                )
            }
            Self::DuplicateSnapshot { snapshot_id } => {
                write!(f, "宏参数快照编号 {snapshot_id} 已存在")
            }
            Self::EmptySnapshotSet => {
                write!(f, "多快照连续变形至少需要提供两个快照")
            }
            Self::InsufficientActiveSnapshots => {
                write!(f, "快照权重总和必须为正有限数值")
            }
            Self::TypeMismatch { param_id } => {
                write!(f, "宏参数 {param_id} 在参与变形的快照之间值类型不一致")
            }
            Self::MissingParameter {
                snapshot_id,
                param_id,
            } => {
                write!(f, "快照 {snapshot_id} 缺少宏参数 {param_id} 的值")
            }
            Self::InvalidWeight { snapshot_id } => {
                write!(f, "快照 {snapshot_id} 的变形权重必须为非负有限数值")
            }
            Self::EmptyName => {
                write!(f, "快照或宏参数名称不能为空")
            }
        }
    }
}

impl std::error::Error for MorphError {}

#[derive(Debug, Clone, PartialEq)]
pub enum MorphChannelOutcome {
    Interpolated {
        value: MacroParamValue,
        effective_t: f64,
    },
    FlippedDiscrete {
        value: MacroParamValue,
        flipped_to_target: bool,
        effective_t: f64,
    },
    ExcludedLocked {
        retained_value: Option<MacroParamValue>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphResult {
    pub position: f64,
    pub resolved_values: BTreeMap<MacroParamId, MacroParamValue>,
    pub outcomes: BTreeMap<MacroParamId, MorphChannelOutcome>,
    pub excluded_locked_ids: BTreeSet<MacroParamId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroSnapshotBank {
    specs: BTreeMap<MacroParamId, MacroParamSpec>,
    snapshots: BTreeMap<SnapshotId, MacroSnapshot>,
    locked_overrides: BTreeSet<MacroParamId>,
    config: MorphConfig,
}

impl MacroSnapshotBank {
    pub fn new(config: MorphConfig) -> Result<Self, MorphError> {
        config.validate()?;
        Ok(Self {
            specs: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            locked_overrides: BTreeSet::new(),
            config,
        })
    }

    pub fn config(&self) -> &MorphConfig {
        &self.config
    }

    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    pub fn register_param(&mut self, spec: MacroParamSpec) -> Result<(), MorphError> {
        spec.validate()?;
        if spec.locked {
            self.locked_overrides.insert(spec.id);
        }
        self.specs.insert(spec.id, spec);
        Ok(())
    }

    pub fn set_locked(&mut self, param_id: MacroParamId, locked: bool) {
        if let Some(spec) = self.specs.get_mut(&param_id) {
            spec.locked = locked;
        }
        if locked {
            self.locked_overrides.insert(param_id);
        } else {
            self.locked_overrides.remove(&param_id);
        }
    }

    pub fn is_locked(&self, param_id: MacroParamId) -> bool {
        if self.locked_overrides.contains(&param_id) {
            return true;
        }
        self.specs.get(&param_id).is_some_and(|spec| spec.locked)
    }

    pub fn add_snapshot(&mut self, snapshot: MacroSnapshot) -> Result<(), MorphError> {
        snapshot.validate()?;
        if self.snapshots.contains_key(&snapshot.id) {
            return Err(MorphError::DuplicateSnapshot {
                snapshot_id: snapshot.id.0,
            });
        }
        if self.snapshots.len() >= self.config.max_snapshots {
            return Err(MorphError::SnapshotLimitExceeded {
                max_snapshots: self.config.max_snapshots,
            });
        }
        self.snapshots.insert(snapshot.id, snapshot);
        Ok(())
    }

    pub fn remove_snapshot(&mut self, snapshot_id: SnapshotId) -> Option<MacroSnapshot> {
        self.snapshots.remove(&snapshot_id)
    }

    pub fn get_snapshot(&self, snapshot_id: SnapshotId) -> Option<&MacroSnapshot> {
        self.snapshots.get(&snapshot_id)
    }

    fn effective_curve(&self, param_id: MacroParamId) -> MorphCurve {
        self.specs
            .get(&param_id)
            .and_then(|spec| spec.curve_override)
            .unwrap_or(self.config.default_curve)
    }

    fn effective_flip_policy(&self, param_id: MacroParamId) -> DiscreteFlipPolicy {
        self.specs
            .get(&param_id)
            .map(|spec| spec.flip_policy)
            .unwrap_or(self.config.default_flip_policy)
    }

    fn apply_bounds(&self, param_id: MacroParamId, value: f64) -> f64 {
        if !self.config.clamp_continuous_to_spec {
            return value;
        }
        match self.specs.get(&param_id) {
            Some(spec) => spec.clamp_continuous(value),
            None => value,
        }
    }

    pub fn morph_ab(
        &self,
        snapshot_a: SnapshotId,
        snapshot_b: SnapshotId,
        position: f64,
        current_values: &BTreeMap<MacroParamId, MacroParamValue>,
    ) -> Result<MorphResult, MorphError> {
        if !position.is_finite() || !(0.0..=1.0).contains(&position) {
            return Err(MorphError::InvalidPosition { value: position });
        }
        let snap_a = self
            .snapshots
            .get(&snapshot_a)
            .ok_or(MorphError::SnapshotNotFound {
                snapshot_id: snapshot_a.0,
            })?;
        let snap_b = self
            .snapshots
            .get(&snapshot_b)
            .ok_or(MorphError::SnapshotNotFound {
                snapshot_id: snapshot_b.0,
            })?;

        let mut all_ids = BTreeSet::new();
        for id in snap_a.values.keys() {
            all_ids.insert(*id);
        }
        for id in snap_b.values.keys() {
            all_ids.insert(*id);
        }

        let mut resolved_values = BTreeMap::new();
        let mut outcomes = BTreeMap::new();
        let mut excluded_locked_ids = BTreeSet::new();

        for param_id in all_ids {
            if self.config.respect_locked_channels && self.is_locked(param_id) {
                let retained = current_values.get(&param_id).copied();
                if let Some(val) = retained {
                    resolved_values.insert(param_id, val);
                }
                outcomes.insert(
                    param_id,
                    MorphChannelOutcome::ExcludedLocked {
                        retained_value: retained,
                    },
                );
                excluded_locked_ids.insert(param_id);
                continue;
            }

            let val_a = snap_a
                .values
                .get(&param_id)
                .ok_or(MorphError::MissingParameter {
                    snapshot_id: snapshot_a.0,
                    param_id: param_id.0,
                })?;
            let val_b = snap_b
                .values
                .get(&param_id)
                .ok_or(MorphError::MissingParameter {
                    snapshot_id: snapshot_b.0,
                    param_id: param_id.0,
                })?;

            if !val_a.matches_kind(val_b) {
                return Err(MorphError::TypeMismatch {
                    param_id: param_id.0,
                });
            }

            let curve = self.effective_curve(param_id);
            let effective_t = curve.apply(position)?;

            match (val_a, val_b) {
                (MacroParamValue::Continuous(a), MacroParamValue::Continuous(b)) => {
                    let raw = a + (b - a) * effective_t;
                    let bounded = self.apply_bounds(param_id, raw);
                    if !bounded.is_finite() {
                        return Err(MorphError::NonFiniteValue {
                            param_id: param_id.0,
                        });
                    }
                    let final_val = MacroParamValue::Continuous(bounded);
                    resolved_values.insert(param_id, final_val);
                    outcomes.insert(
                        param_id,
                        MorphChannelOutcome::Interpolated {
                            value: final_val,
                            effective_t,
                        },
                    );
                }
                (MacroParamValue::Discrete(_), MacroParamValue::Discrete(_))
                | (MacroParamValue::Toggle(_), MacroParamValue::Toggle(_)) => {
                    let flip_policy = self.effective_flip_policy(param_id);
                    let flipped = flip_policy.should_flip(effective_t)?;
                    let final_val = if flipped { *val_b } else { *val_a };
                    resolved_values.insert(param_id, final_val);
                    outcomes.insert(
                        param_id,
                        MorphChannelOutcome::FlippedDiscrete {
                            value: final_val,
                            flipped_to_target: flipped,
                            effective_t,
                        },
                    );
                }
                _ => {
                    return Err(MorphError::TypeMismatch {
                        param_id: param_id.0,
                    });
                }
            }
        }

        Ok(MorphResult {
            position,
            resolved_values,
            outcomes,
            excluded_locked_ids,
        })
    }

    pub fn morph_sequence(
        &self,
        ordered_snapshots: &[SnapshotId],
        position: f64,
        current_values: &BTreeMap<MacroParamId, MacroParamValue>,
    ) -> Result<MorphResult, MorphError> {
        if ordered_snapshots.len() < 2 {
            return Err(MorphError::EmptySnapshotSet);
        }
        if !position.is_finite() || !(0.0..=1.0).contains(&position) {
            return Err(MorphError::InvalidPosition { value: position });
        }
        let segments = (ordered_snapshots.len() - 1) as f64;
        let scaled = position * segments;
        let raw_idx = scaled.floor() as usize;
        let last_segment = ordered_snapshots.len() - 2;
        let segment_idx = raw_idx.min(last_segment);
        let local_t = if raw_idx > last_segment {
            1.0
        } else {
            (scaled - segment_idx as f64).clamp(0.0, 1.0)
        };
        let mut result = self.morph_ab(
            ordered_snapshots[segment_idx],
            ordered_snapshots[segment_idx + 1],
            local_t,
            current_values,
        )?;
        result.position = position;
        Ok(result)
    }

    pub fn morph_multi_weighted(
        &self,
        weights: &BTreeMap<SnapshotId, f64>,
        current_values: &BTreeMap<MacroParamId, MacroParamValue>,
    ) -> Result<MorphResult, MorphError> {
        if weights.is_empty() {
            return Err(MorphError::EmptySnapshotSet);
        }
        let mut total_weight = 0.0;
        let mut active_entries: Vec<(SnapshotId, &MacroSnapshot, f64)> = Vec::new();
        for (snap_id, weight) in weights {
            if !weight.is_finite() || *weight < 0.0 {
                return Err(MorphError::InvalidWeight {
                    snapshot_id: snap_id.0,
                });
            }
            let snap = self
                .snapshots
                .get(snap_id)
                .ok_or(MorphError::SnapshotNotFound {
                    snapshot_id: snap_id.0,
                })?;
            if *weight > 0.0 {
                total_weight += *weight;
                active_entries.push((*snap_id, snap, *weight));
            }
        }
        if !total_weight.is_finite() || total_weight <= 0.0 || active_entries.is_empty() {
            return Err(MorphError::InsufficientActiveSnapshots);
        }

        let mut all_ids = BTreeSet::new();
        for (_, snap, _) in &active_entries {
            for id in snap.values.keys() {
                all_ids.insert(*id);
            }
        }

        let mut resolved_values = BTreeMap::new();
        let mut outcomes = BTreeMap::new();
        let mut excluded_locked_ids = BTreeSet::new();

        for param_id in all_ids {
            if self.config.respect_locked_channels && self.is_locked(param_id) {
                let retained = current_values.get(&param_id).copied();
                if let Some(val) = retained {
                    resolved_values.insert(param_id, val);
                }
                outcomes.insert(
                    param_id,
                    MorphChannelOutcome::ExcludedLocked {
                        retained_value: retained,
                    },
                );
                excluded_locked_ids.insert(param_id);
                continue;
            }

            let first_snap = active_entries[0];
            let reference_val =
                first_snap
                    .1
                    .values
                    .get(&param_id)
                    .ok_or(MorphError::MissingParameter {
                        snapshot_id: first_snap.0.0,
                        param_id: param_id.0,
                    })?;

            match reference_val {
                MacroParamValue::Continuous(_) => {
                    let mut weighted_sum = 0.0;
                    for (snap_id, snap, weight) in &active_entries {
                        let val =
                            snap.values
                                .get(&param_id)
                                .ok_or(MorphError::MissingParameter {
                                    snapshot_id: snap_id.0,
                                    param_id: param_id.0,
                                })?;
                        match val {
                            MacroParamValue::Continuous(v) => {
                                weighted_sum += v * (*weight / total_weight);
                            }
                            _ => {
                                return Err(MorphError::TypeMismatch {
                                    param_id: param_id.0,
                                });
                            }
                        }
                    }
                    let bounded = self.apply_bounds(param_id, weighted_sum);
                    if !bounded.is_finite() {
                        return Err(MorphError::NonFiniteValue {
                            param_id: param_id.0,
                        });
                    }
                    let final_val = MacroParamValue::Continuous(bounded);
                    resolved_values.insert(param_id, final_val);
                    outcomes.insert(
                        param_id,
                        MorphChannelOutcome::Interpolated {
                            value: final_val,
                            effective_t: 1.0,
                        },
                    );
                }
                MacroParamValue::Discrete(_) | MacroParamValue::Toggle(_) => {
                    let mut best_weight = -1.0;
                    let mut best_val = *reference_val;
                    let mut best_index = 0usize;
                    for (idx, (snap_id, snap, weight)) in active_entries.iter().enumerate() {
                        let val =
                            snap.values
                                .get(&param_id)
                                .ok_or(MorphError::MissingParameter {
                                    snapshot_id: snap_id.0,
                                    param_id: param_id.0,
                                })?;
                        if !val.matches_kind(reference_val) {
                            return Err(MorphError::TypeMismatch {
                                param_id: param_id.0,
                            });
                        }
                        if *weight > best_weight {
                            best_weight = *weight;
                            best_val = *val;
                            best_index = idx;
                        }
                    }
                    resolved_values.insert(param_id, best_val);
                    outcomes.insert(
                        param_id,
                        MorphChannelOutcome::FlippedDiscrete {
                            value: best_val,
                            flipped_to_target: best_index != 0,
                            effective_t: best_weight / total_weight,
                        },
                    );
                }
            }
        }

        Ok(MorphResult {
            position: 1.0,
            resolved_values,
            outcomes,
            excluded_locked_ids,
        })
    }

    pub fn audit_locked_exclusions(
        &self,
        result: &MorphResult,
        current_values: &BTreeMap<MacroParamId, MacroParamValue>,
    ) -> bool {
        if !self.config.respect_locked_channels {
            return true;
        }
        for locked_id in &result.excluded_locked_ids {
            match (
                current_values.get(locked_id),
                result.resolved_values.get(locked_id),
            ) {
                (Some(expected), Some(actual)) => {
                    if expected != actual {
                        return false;
                    }
                }
                (None, Some(_)) => return false,
                (Some(_), None) => return false,
                (None, None) => {}
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
