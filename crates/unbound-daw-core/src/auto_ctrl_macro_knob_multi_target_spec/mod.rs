use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_CURVE_EXPONENT: f64 = 0.05;
const MAX_CURVE_EXPONENT: f64 = 20.0;
const DEFAULT_MAX_TARGETS: usize = 32;
const HARD_MAX_TARGETS: usize = 256;
const EPSILON: f64 = 1e-12;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq)]
pub enum MacroKnobError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidIdentifierChar {
        field: &'static str,
        ch: char,
    },
    NonFiniteValue {
        field: &'static str,
        value: f64,
    },
    InputOutOfRange {
        value: f64,
    },
    InvalidDeadzone {
        reason: &'static str,
    },
    EqualRangeBounds {
        target_id: String,
        value: f64,
    },
    InvalidCurveExponent {
        target_id: String,
        exponent: f64,
    },
    InvalidWeight {
        target_id: String,
        weight: f64,
    },
    InvalidMaxTargets {
        limit: usize,
    },
    DuplicateTargetBinding {
        macro_id: String,
        target_id: String,
    },
    TooManyTargets {
        macro_id: String,
        count: usize,
        limit: usize,
    },
    EmptyTargets {
        macro_id: String,
    },
    DuplicateMacro {
        macro_id: String,
    },
    MacroNotFound {
        macro_id: String,
    },
    SharedTargetConflict {
        target_id: String,
        first_macro: String,
        second_macro: String,
    },
}

impl fmt::Display for MacroKnobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段 {field} 不能为空"),
            Self::InvalidIdentifierChar { field, ch } => {
                write!(f, "字段 {field} 包含非法字符：{ch}")
            }
            Self::NonFiniteValue { field, value } => {
                write!(f, "字段 {field} 必须是有限数值，实际为 {value}")
            }
            Self::InputOutOfRange { value } => {
                write!(f, "宏旋钮输入值 {value} 超出 [0.0, 1.0] 范围")
            }
            Self::InvalidDeadzone { reason } => write!(f, "死区配置无效：{reason}"),
            Self::EqualRangeBounds { target_id, value } => {
                write!(
                    f,
                    "目标 {target_id} 起止范围相等（{value}），无法形成有效映射"
                )
            }
            Self::InvalidCurveExponent {
                target_id,
                exponent,
            } => write!(
                f,
                "目标 {target_id} 曲线指数 {exponent} 超出 [{MIN_CURVE_EXPONENT}, {MAX_CURVE_EXPONENT}] 范围"
            ),
            Self::InvalidWeight { target_id, weight } => {
                write!(f, "目标 {target_id} 权重 {weight} 必须位于 (0.0, 1.0] 内")
            }
            Self::InvalidMaxTargets { limit } => {
                write!(
                    f,
                    "最大目标数限制 {limit} 必须位于 1..={HARD_MAX_TARGETS} 内"
                )
            }
            Self::DuplicateTargetBinding {
                macro_id,
                target_id,
            } => write!(f, "宏旋钮 {macro_id} 重复绑定目标参数 {target_id}"),
            Self::TooManyTargets {
                macro_id,
                count,
                limit,
            } => write!(f, "宏旋钮 {macro_id} 目标数量 {count} 超过上限 {limit}"),
            Self::EmptyTargets { macro_id } => {
                write!(f, "宏旋钮 {macro_id} 未绑定任何目标参数")
            }
            Self::DuplicateMacro { macro_id } => {
                write!(f, "注册表已存在同标识宏旋钮：{macro_id}")
            }
            Self::MacroNotFound { macro_id } => {
                write!(f, "注册表中未找到宏旋钮：{macro_id}")
            }
            Self::SharedTargetConflict {
                target_id,
                first_macro,
                second_macro,
            } => write!(
                f,
                "目标参数 {target_id} 同时被宏旋钮 {first_macro} 与 {second_macro} 占用"
            ),
        }
    }
}

impl Error for MacroKnobError {}

fn validate_identifier(field: &'static str, value: &str) -> Result<(), MacroKnobError> {
    if value.is_empty() {
        return Err(MacroKnobError::EmptyIdentifier { field });
    }
    for ch in value.chars() {
        let allowed = ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | ':' | '/');
        if !allowed {
            return Err(MacroKnobError::InvalidIdentifierChar { field, ch });
        }
    }
    Ok(())
}

fn validate_unit_input(value: f64) -> Result<f64, MacroKnobError> {
    if !value.is_finite() {
        return Err(MacroKnobError::NonFiniteValue {
            field: "input",
            value,
        });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(MacroKnobError::InputOutOfRange { value });
    }
    Ok(value)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum DeadzoneSpec {
    #[default]
    None,
    Edge {
        low: f64,
        high: f64,
    },
    Center {
        center: f64,
        half_width: f64,
    },
}

impl DeadzoneSpec {
    pub fn validate(&self) -> Result<(), MacroKnobError> {
        match *self {
            Self::None => Ok(()),
            Self::Edge { low, high } => {
                if !low.is_finite() || !high.is_finite() {
                    return Err(MacroKnobError::InvalidDeadzone {
                        reason: "边缘死区阈值必须是有限数值",
                    });
                }
                if low < 0.0 || high < 0.0 {
                    return Err(MacroKnobError::InvalidDeadzone {
                        reason: "边缘死区阈值不能为负数",
                    });
                }
                if low + high >= 1.0 - EPSILON {
                    return Err(MacroKnobError::InvalidDeadzone {
                        reason: "高低端死区之和必须小于 1.0",
                    });
                }
                Ok(())
            }
            Self::Center { center, half_width } => {
                if !center.is_finite() || !half_width.is_finite() {
                    return Err(MacroKnobError::InvalidDeadzone {
                        reason: "中心死区参数必须是有限数值",
                    });
                }
                if center <= 0.0 || center >= 1.0 {
                    return Err(MacroKnobError::InvalidDeadzone {
                        reason: "中心点必须严格位于 (0.0, 1.0) 内",
                    });
                }
                if half_width < 0.0 {
                    return Err(MacroKnobError::InvalidDeadzone {
                        reason: "中心死区半宽不能为负数",
                    });
                }
                if center - half_width <= EPSILON || center + half_width >= 1.0 - EPSILON {
                    return Err(MacroKnobError::InvalidDeadzone {
                        reason: "中心死区区间必须保留两端有效行程",
                    });
                }
                Ok(())
            }
        }
    }

    pub fn apply(&self, input: f64) -> Result<f64, MacroKnobError> {
        self.validate()?;
        let x = validate_unit_input(input)?;
        let out = match *self {
            Self::None => x,
            Self::Edge { low, high } => {
                let upper = 1.0 - high;
                if x <= low {
                    0.0
                } else if x >= upper {
                    1.0
                } else {
                    (x - low) / (upper - low)
                }
            }
            Self::Center { center, half_width } => {
                let lower = center - half_width;
                let upper = center + half_width;
                if x >= lower && x <= upper {
                    center
                } else if x < lower {
                    (x / lower) * center
                } else {
                    center + ((x - upper) / (1.0 - upper)) * (1.0 - center)
                }
            }
        };
        Ok(out.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum CurveMode {
    #[default]
    Linear,
    Power {
        exponent: f64,
    },
    InversePower {
        exponent: f64,
    },
    SymmetricS {
        exponent: f64,
    },
}

impl CurveMode {
    pub fn validate(&self, target_id: &str) -> Result<(), MacroKnobError> {
        let maybe_exp = match *self {
            Self::Linear => None,
            Self::Power { exponent }
            | Self::InversePower { exponent }
            | Self::SymmetricS { exponent } => Some(exponent),
        };
        if let Some(exponent) = maybe_exp {
            if !exponent.is_finite() {
                return Err(MacroKnobError::NonFiniteValue {
                    field: "curve.exponent",
                    value: exponent,
                });
            }
            if !(MIN_CURVE_EXPONENT..=MAX_CURVE_EXPONENT).contains(&exponent) {
                return Err(MacroKnobError::InvalidCurveExponent {
                    target_id: target_id.to_string(),
                    exponent,
                });
            }
        }
        Ok(())
    }

    pub fn apply(&self, target_id: &str, t: f64) -> Result<f64, MacroKnobError> {
        self.validate(target_id)?;
        let u = validate_unit_input(t)?;
        let shaped = match *self {
            Self::Linear => u,
            Self::Power { exponent } => u.powf(exponent),
            Self::InversePower { exponent } => 1.0 - (1.0 - u).powf(exponent),
            Self::SymmetricS { exponent } => {
                if u <= 0.5 {
                    0.5 * (2.0 * u).powf(exponent)
                } else {
                    1.0 - 0.5 * (2.0 * (1.0 - u)).powf(exponent)
                }
            }
        };
        Ok(shaped.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetBinding {
    pub target_id: String,
    pub start: f64,
    pub end: f64,
    pub curve: CurveMode,
    pub weight: f64,
    pub bypassed: bool,
}

impl TargetBinding {
    pub fn new(
        target_id: &str,
        start: f64,
        end: f64,
        curve: CurveMode,
        weight: f64,
        bypassed: bool,
    ) -> Result<Self, MacroKnobError> {
        let binding = Self {
            target_id: target_id.to_string(),
            start,
            end,
            curve,
            weight,
            bypassed,
        };
        binding.validate()?;
        Ok(binding)
    }

    pub fn is_inverted(&self) -> bool {
        self.start > self.end
    }

    pub fn validate(&self) -> Result<(), MacroKnobError> {
        validate_identifier("target_id", &self.target_id)?;
        if !self.start.is_finite() {
            return Err(MacroKnobError::NonFiniteValue {
                field: "start",
                value: self.start,
            });
        }
        if !self.end.is_finite() {
            return Err(MacroKnobError::NonFiniteValue {
                field: "end",
                value: self.end,
            });
        }
        if (self.start - self.end).abs() <= EPSILON {
            return Err(MacroKnobError::EqualRangeBounds {
                target_id: self.target_id.clone(),
                value: self.start,
            });
        }
        self.curve.validate(&self.target_id)?;
        if !self.weight.is_finite() {
            return Err(MacroKnobError::NonFiniteValue {
                field: "weight",
                value: self.weight,
            });
        }
        if self.weight <= 0.0 || self.weight > 1.0 {
            return Err(MacroKnobError::InvalidWeight {
                target_id: self.target_id.clone(),
                weight: self.weight,
            });
        }
        Ok(())
    }

    pub fn map_shaped(&self, shaped_factor: f64) -> Result<f64, MacroKnobError> {
        self.validate()?;
        let s = validate_unit_input(shaped_factor)?;
        let effective = s * self.weight;
        let mapped = self.start + (self.end - self.start) * effective;
        if !mapped.is_finite() {
            return Err(MacroKnobError::NonFiniteValue {
                field: "mapped_value",
                value: mapped,
            });
        }
        Ok(mapped)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetOutput {
    pub target_id: String,
    pub raw_input: f64,
    pub deadzone_adjusted: f64,
    pub shaped_factor: f64,
    pub value: f64,
    pub inverted: bool,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnobSpec {
    pub macro_id: String,
    pub display_name: String,
    pub default_value: f64,
    pub deadzone: DeadzoneSpec,
    pub max_targets: usize,
    pub allow_empty: bool,
    pub bindings: BTreeMap<String, TargetBinding>,
}

impl MacroKnobSpec {
    pub fn new(
        macro_id: &str,
        display_name: &str,
        default_value: f64,
    ) -> Result<Self, MacroKnobError> {
        validate_identifier("macro_id", macro_id)?;
        if display_name.trim().is_empty() {
            return Err(MacroKnobError::EmptyIdentifier {
                field: "display_name",
            });
        }
        validate_unit_input(default_value)?;
        Ok(Self {
            macro_id: macro_id.to_string(),
            display_name: display_name.to_string(),
            default_value,
            deadzone: DeadzoneSpec::None,
            max_targets: DEFAULT_MAX_TARGETS,
            allow_empty: false,
            bindings: BTreeMap::new(),
        })
    }

    pub fn with_deadzone(mut self, deadzone: DeadzoneSpec) -> Result<Self, MacroKnobError> {
        deadzone.validate()?;
        self.deadzone = deadzone;
        Ok(self)
    }

    pub fn with_max_targets(mut self, limit: usize) -> Result<Self, MacroKnobError> {
        if limit == 0 || limit > HARD_MAX_TARGETS {
            return Err(MacroKnobError::InvalidMaxTargets { limit });
        }
        self.max_targets = limit;
        if self.bindings.len() > limit {
            return Err(MacroKnobError::TooManyTargets {
                macro_id: self.macro_id,
                count: self.bindings.len(),
                limit,
            });
        }
        Ok(self)
    }

    pub fn with_allow_empty(mut self, allow_empty: bool) -> Self {
        self.allow_empty = allow_empty;
        self
    }

    pub fn add_binding(&mut self, binding: TargetBinding) -> Result<(), MacroKnobError> {
        binding.validate()?;
        if self.bindings.contains_key(&binding.target_id) {
            return Err(MacroKnobError::DuplicateTargetBinding {
                macro_id: self.macro_id.clone(),
                target_id: binding.target_id,
            });
        }
        let next_count = self.bindings.len() + 1;
        if next_count > self.max_targets {
            return Err(MacroKnobError::TooManyTargets {
                macro_id: self.macro_id.clone(),
                count: next_count,
                limit: self.max_targets,
            });
        }
        self.bindings.insert(binding.target_id.clone(), binding);
        Ok(())
    }

    pub fn remove_binding(&mut self, target_id: &str) -> Option<TargetBinding> {
        self.bindings.remove(target_id)
    }

    pub fn validate(&self) -> Result<(), MacroKnobError> {
        validate_identifier("macro_id", &self.macro_id)?;
        if self.display_name.trim().is_empty() {
            return Err(MacroKnobError::EmptyIdentifier {
                field: "display_name",
            });
        }
        validate_unit_input(self.default_value)?;
        self.deadzone.validate()?;
        if self.max_targets == 0 || self.max_targets > HARD_MAX_TARGETS {
            return Err(MacroKnobError::InvalidMaxTargets {
                limit: self.max_targets,
            });
        }
        if !self.allow_empty && self.bindings.is_empty() {
            return Err(MacroKnobError::EmptyTargets {
                macro_id: self.macro_id.clone(),
            });
        }
        if self.bindings.len() > self.max_targets {
            return Err(MacroKnobError::TooManyTargets {
                macro_id: self.macro_id.clone(),
                count: self.bindings.len(),
                limit: self.max_targets,
            });
        }
        for binding in self.bindings.values() {
            binding.validate()?;
        }
        Ok(())
    }

    pub fn evaluate(&self, raw_input: f64) -> Result<Vec<TargetOutput>, MacroKnobError> {
        self.validate()?;
        let deadzone_adjusted = self.deadzone.apply(raw_input)?;
        let mut outputs = Vec::with_capacity(self.bindings.len());
        for binding in self.bindings.values() {
            let shaped_factor = binding.curve.apply(&binding.target_id, deadzone_adjusted)?;
            let value = binding.map_shaped(shaped_factor)?;
            outputs.push(TargetOutput {
                target_id: binding.target_id.clone(),
                raw_input,
                deadzone_adjusted,
                shaped_factor,
                value,
                inverted: binding.is_inverted(),
                bypassed: binding.bypassed,
            });
        }
        Ok(outputs)
    }

    pub fn evaluate_active_map(
        &self,
        raw_input: f64,
    ) -> Result<BTreeMap<String, f64>, MacroKnobError> {
        let outputs = self.evaluate(raw_input)?;
        let mut map = BTreeMap::new();
        for item in outputs {
            if !item.bypassed {
                map.insert(item.target_id, item.value);
            }
        }
        Ok(map)
    }

    pub fn inverted_target_ids(&self) -> BTreeSet<String> {
        self.bindings
            .values()
            .filter(|binding| binding.is_inverted())
            .map(|binding| binding.target_id.clone())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FanOutConflict {
    pub target_id: String,
    pub macro_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroRegistryAudit {
    pub macro_count: usize,
    pub total_bindings: usize,
    pub active_bindings: usize,
    pub bypassed_bindings: usize,
    pub inverted_bindings: usize,
    pub shared_targets: Vec<FanOutConflict>,
    pub digest_hex: String,
}

#[derive(Debug, Clone, Default)]
pub struct MacroKnobRegistry {
    macros: BTreeMap<String, MacroKnobSpec>,
    enforce_exclusive_targets: bool,
}

impl MacroKnobRegistry {
    pub fn new(enforce_exclusive_targets: bool) -> Self {
        Self {
            macros: BTreeMap::new(),
            enforce_exclusive_targets,
        }
    }

    pub fn register(&mut self, spec: MacroKnobSpec) -> Result<(), MacroKnobError> {
        spec.validate()?;
        if self.macros.contains_key(&spec.macro_id) {
            return Err(MacroKnobError::DuplicateMacro {
                macro_id: spec.macro_id,
            });
        }
        if self.enforce_exclusive_targets {
            for target_id in spec.bindings.keys() {
                for existing in self.macros.values() {
                    if existing.bindings.contains_key(target_id) {
                        return Err(MacroKnobError::SharedTargetConflict {
                            target_id: target_id.clone(),
                            first_macro: existing.macro_id.clone(),
                            second_macro: spec.macro_id.clone(),
                        });
                    }
                }
            }
        }
        self.macros.insert(spec.macro_id.clone(), spec);
        Ok(())
    }

    pub fn get(&self, macro_id: &str) -> Option<&MacroKnobSpec> {
        self.macros.get(macro_id)
    }

    pub fn evaluate_macro(
        &self,
        macro_id: &str,
        raw_input: f64,
    ) -> Result<Vec<TargetOutput>, MacroKnobError> {
        let Some(spec) = self.macros.get(macro_id) else {
            return Err(MacroKnobError::MacroNotFound {
                macro_id: macro_id.to_string(),
            });
        };
        spec.evaluate(raw_input)
    }

    pub fn find_shared_targets(&self) -> Vec<FanOutConflict> {
        let mut usage: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for spec in self.macros.values() {
            for target_id in spec.bindings.keys() {
                usage
                    .entry(target_id.clone())
                    .or_default()
                    .insert(spec.macro_id.clone());
            }
        }
        usage
            .into_iter()
            .filter(|(_, owners)| owners.len() > 1)
            .map(|(target_id, owners)| FanOutConflict {
                target_id,
                macro_ids: owners.into_iter().collect(),
            })
            .collect()
    }

    pub fn audit(&self) -> MacroRegistryAudit {
        let mut total_bindings = 0usize;
        let mut active_bindings = 0usize;
        let mut bypassed_bindings = 0usize;
        let mut inverted_bindings = 0usize;
        let mut hash = FNV_OFFSET_BASIS;

        for (macro_id, spec) in &self.macros {
            hash_bytes(&mut hash, macro_id.as_bytes());
            hash_bytes(&mut hash, &spec.default_value.to_bits().to_le_bytes());
            for (target_id, binding) in &spec.bindings {
                total_bindings += 1;
                if binding.bypassed {
                    bypassed_bindings += 1;
                } else {
                    active_bindings += 1;
                }
                if binding.is_inverted() {
                    inverted_bindings += 1;
                }
                hash_bytes(&mut hash, target_id.as_bytes());
                hash_bytes(&mut hash, &binding.start.to_bits().to_le_bytes());
                hash_bytes(&mut hash, &binding.end.to_bits().to_le_bytes());
                hash_bytes(&mut hash, &binding.weight.to_bits().to_le_bytes());
                hash_bytes(&mut hash, &[u8::from(binding.bypassed)]);
            }
        }

        let shared_targets = self.find_shared_targets();
        MacroRegistryAudit {
            macro_count: self.macros.len(),
            total_bindings,
            active_bindings,
            bypassed_bindings,
            inverted_bindings,
            shared_targets,
            digest_hex: format!("{hash:016x}"),
        }
    }
}

fn hash_bytes(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

#[cfg(test)]
mod tests;
