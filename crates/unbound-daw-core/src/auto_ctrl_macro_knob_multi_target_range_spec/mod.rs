use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MacroTargetKey {
    pub track_id: String,
    pub device_id: String,
    pub parameter_id: String,
}

impl MacroTargetKey {
    pub fn new(
        track_id: &str,
        device_id: &str,
        parameter_id: &str,
    ) -> Result<Self, MacroMappingError> {
        let track = validate_identifier("轨道标识", track_id)?;
        let device = validate_identifier("设备标识", device_id)?;
        let param = validate_identifier("参数标识", parameter_id)?;
        Ok(Self {
            track_id: track,
            device_id: device,
            parameter_id: param,
        })
    }

    pub fn canonical_id(&self) -> String {
        format!(
            "{}::{}::{}",
            self.track_id, self.device_id, self.parameter_id
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MacroCurveShape {
    Linear,
    Exponential { tension: f64 },
    Logarithmic { steepness: f64 },
    SCurve,
    Stepped { steps: u32 },
}

impl MacroCurveShape {
    pub fn validate(&self) -> Result<(), MacroMappingError> {
        match *self {
            Self::Linear | Self::SCurve => Ok(()),
            Self::Exponential { tension } => {
                if !tension.is_finite() || tension <= 0.0 {
                    return Err(MacroMappingError::InvalidCurveParameter {
                        curve: "指数曲线",
                        value: tension,
                    });
                }
                Ok(())
            }
            Self::Logarithmic { steepness } => {
                if !steepness.is_finite() || steepness <= 0.0 {
                    return Err(MacroMappingError::InvalidCurveParameter {
                        curve: "对数曲线",
                        value: steepness,
                    });
                }
                Ok(())
            }
            Self::Stepped { steps } => {
                if steps < 2 {
                    return Err(MacroMappingError::InvalidStepCount { steps });
                }
                Ok(())
            }
        }
    }

    pub fn evaluate(&self, normalized: f64) -> Result<f64, MacroMappingError> {
        validate_unit_position(normalized)?;
        self.validate()?;
        let out = match *self {
            Self::Linear => normalized,
            Self::Exponential { tension } => normalized.powf(tension),
            Self::Logarithmic { steepness } => {
                let denom = (1.0 + steepness).ln();
                if !denom.is_finite() || denom <= 0.0 {
                    return Err(MacroMappingError::InvalidCurveParameter {
                        curve: "对数曲线",
                        value: steepness,
                    });
                }
                (1.0 + steepness * normalized).ln() / denom
            }
            Self::SCurve => normalized * normalized * (3.0 - 2.0 * normalized),
            Self::Stepped { steps } => {
                let max_index = (steps - 1) as f64;
                let bucket = (normalized * max_index).round();
                (bucket / max_index).clamp(0.0, 1.0)
            }
        };
        if !out.is_finite() {
            return Err(MacroMappingError::NonFiniteValue {
                field: "曲线输出",
                value: out,
            });
        }
        Ok(out.clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveInvertMode {
    Normal,
    InputReverse,
    OutputReverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictResolutionPolicy {
    Reject,
    KeepFirst,
    KeepLast,
    KeepHighestPriority,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroTargetBinding {
    pub target: MacroTargetKey,
    pub min_value: f64,
    pub max_value: f64,
    pub curve: MacroCurveShape,
    pub invert_mode: CurveInvertMode,
    pub priority: i32,
    pub enabled: bool,
}

impl MacroTargetBinding {
    pub fn validate(&self) -> Result<(), MacroMappingError> {
        if !self.min_value.is_finite() {
            return Err(MacroMappingError::NonFiniteValue {
                field: "参数下界",
                value: self.min_value,
            });
        }
        if !self.max_value.is_finite() {
            return Err(MacroMappingError::NonFiniteValue {
                field: "参数上界",
                value: self.max_value,
            });
        }
        if self.min_value > self.max_value {
            return Err(MacroMappingError::InvalidRange {
                target: self.target.canonical_id(),
                min: self.min_value,
                max: self.max_value,
            });
        }
        self.curve.validate()
    }

    pub fn map_normalized(&self, macro_position: f64) -> Result<f64, MacroMappingError> {
        self.validate()?;
        validate_unit_position(macro_position)?;
        let directed = match self.invert_mode {
            CurveInvertMode::Normal => self.curve.evaluate(macro_position)?,
            CurveInvertMode::InputReverse => self.curve.evaluate(1.0 - macro_position)?,
            CurveInvertMode::OutputReverse => 1.0 - self.curve.evaluate(macro_position)?,
        };
        let span = self.max_value - self.min_value;
        let mapped = self.min_value + directed * span;
        if !mapped.is_finite() {
            return Err(MacroMappingError::NonFiniteValue {
                field: "映射结果",
                value: mapped,
            });
        }
        Ok(mapped.clamp(self.min_value, self.max_value))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeduplicationRecord {
    pub target: MacroTargetKey,
    pub kept_priority: i32,
    pub dropped_priority: i32,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MacroMappingPlan {
    pub macro_id: String,
    pub bindings: BTreeMap<MacroTargetKey, MacroTargetBinding>,
    pub deduplicated_records: Vec<DeduplicationRecord>,
}

impl MacroMappingPlan {
    pub fn build(
        macro_id: &str,
        raw_bindings: Vec<MacroTargetBinding>,
        policy: ConflictResolutionPolicy,
    ) -> Result<Self, MacroMappingError> {
        let valid_macro_id = validate_identifier("宏旋钮标识", macro_id)?;
        let mut bindings: BTreeMap<MacroTargetKey, MacroTargetBinding> = BTreeMap::new();
        let mut deduplicated_records: Vec<DeduplicationRecord> = Vec::new();

        for binding in raw_bindings {
            binding.validate()?;
            let key = binding.target.clone();
            if let Some(existing) = bindings.get(&key) {
                match policy {
                    ConflictResolutionPolicy::Reject => {
                        return Err(MacroMappingError::DuplicateTarget {
                            target: key.canonical_id(),
                        });
                    }
                    ConflictResolutionPolicy::KeepFirst => {
                        deduplicated_records.push(DeduplicationRecord {
                            target: key,
                            kept_priority: existing.priority,
                            dropped_priority: binding.priority,
                            reason: String::from("目标参数冲突，按保留首项策略丢弃后续绑定"),
                        });
                    }
                    ConflictResolutionPolicy::KeepLast => {
                        let dropped_priority = existing.priority;
                        let kept_priority = binding.priority;
                        bindings.insert(key.clone(), binding);
                        deduplicated_records.push(DeduplicationRecord {
                            target: key,
                            kept_priority,
                            dropped_priority,
                            reason: String::from("目标参数冲突，按保留末项策略覆盖先前绑定"),
                        });
                    }
                    ConflictResolutionPolicy::KeepHighestPriority => {
                        if binding.priority >= existing.priority {
                            let dropped_priority = existing.priority;
                            let kept_priority = binding.priority;
                            bindings.insert(key.clone(), binding);
                            deduplicated_records.push(DeduplicationRecord {
                                target: key,
                                kept_priority,
                                dropped_priority,
                                reason: String::from(
                                    "目标参数冲突，按高优先级策略替换低优先级绑定",
                                ),
                            });
                        } else {
                            deduplicated_records.push(DeduplicationRecord {
                                target: key,
                                kept_priority: existing.priority,
                                dropped_priority: binding.priority,
                                reason: String::from(
                                    "目标参数冲突，保留现有高优先级绑定并丢弃低优先级绑定",
                                ),
                            });
                        }
                    }
                }
            } else {
                bindings.insert(key, binding);
            }
        }

        Ok(Self {
            macro_id: valid_macro_id,
            bindings,
            deduplicated_records,
        })
    }

    pub fn resolve_all(
        &self,
        macro_position: f64,
    ) -> Result<BTreeMap<MacroTargetKey, f64>, MacroMappingError> {
        validate_unit_position(macro_position)?;
        let mut results = BTreeMap::new();
        for (key, binding) in &self.bindings {
            let value = binding.map_normalized(macro_position)?;
            results.insert(key.clone(), value);
        }
        Ok(results)
    }

    pub fn resolve_enabled(
        &self,
        macro_position: f64,
    ) -> Result<BTreeMap<MacroTargetKey, f64>, MacroMappingError> {
        validate_unit_position(macro_position)?;
        let mut results = BTreeMap::new();
        for (key, binding) in &self.bindings {
            if binding.enabled {
                let value = binding.map_normalized(macro_position)?;
                results.insert(key.clone(), value);
            }
        }
        Ok(results)
    }

    pub fn active_target_keys(&self) -> BTreeSet<MacroTargetKey> {
        self.bindings
            .iter()
            .filter(|(_, binding)| binding.enabled)
            .map(|(key, _)| key.clone())
            .collect()
    }

    pub fn target_count(&self) -> usize {
        self.bindings.len()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MacroMappingError {
    EmptyIdentifier { field: &'static str },
    NonFiniteValue { field: &'static str, value: f64 },
    InvalidMacroPosition { value: f64 },
    InvalidRange { target: String, min: f64, max: f64 },
    InvalidCurveParameter { curve: &'static str, value: f64 },
    InvalidStepCount { steps: u32 },
    DuplicateTarget { target: String },
}

impl fmt::Display for MacroMappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "{}不能为空或仅包含空白字符", field),
            Self::NonFiniteValue { field, value } => {
                write!(f, "{}必须为有限数值，当前值为 {}", field, value)
            }
            Self::InvalidMacroPosition { value } => {
                write!(
                    f,
                    "宏旋钮归一化位置必须在 0.0 到 1.0 之间，当前值为 {}",
                    value
                )
            }
            Self::InvalidRange { target, min, max } => {
                write!(
                    f,
                    "目标参数 {} 的映射区间非法：下界 {} 大于上界 {}",
                    target, min, max
                )
            }
            Self::InvalidCurveParameter { curve, value } => {
                write!(
                    f,
                    "{}参数必须为大于 0 的有限数值，当前值为 {}",
                    curve, value
                )
            }
            Self::InvalidStepCount { steps } => {
                write!(f, "阶梯曲线步数必须至少为 2，当前值为 {}", steps)
            }
            Self::DuplicateTarget { target } => {
                write!(f, "检测到冲突的重复目标参数：{}", target)
            }
        }
    }
}

impl Error for MacroMappingError {}

fn validate_identifier(field: &'static str, raw: &str) -> Result<String, MacroMappingError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(MacroMappingError::EmptyIdentifier { field });
    }
    Ok(trimmed.to_owned())
}

fn validate_unit_position(value: f64) -> Result<(), MacroMappingError> {
    if !value.is_finite() {
        return Err(MacroMappingError::NonFiniteValue {
            field: "宏旋钮位置",
            value,
        });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(MacroMappingError::InvalidMacroPosition { value });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
