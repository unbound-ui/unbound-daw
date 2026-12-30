use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const PARAM_BRIDGE_SCHEMA_VERSION: u32 = 1;
pub const PARAM_BRIDGE_EXTRA_KEY: &str = "param_bridge_planner_v1";
pub const MAX_BRIDGE_BINDINGS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BridgeSourceKind {
    AutomationLane { lane_id: u32 },
    MidiCc { channel: u8, controller: u8 },
    MacroKnob { macro_index: u8 },
    HostModBus { bus_index: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum MappingCurveKind {
    Linear,
    Logarithmic { skew: f32 },
    Exponential { exponent: f32 },
    Stepped { levels: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BridgeTargetRef {
    pub slot_index: u16,
    pub plugin_id: String,
    pub param_id: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamBridgeBinding {
    pub binding_id: u32,
    pub source: BridgeSourceKind,
    pub target: BridgeTargetRef,
    pub curve: MappingCurveKind,
    pub input_min_norm: f32,
    pub input_max_norm: f32,
    pub output_min_physical: f32,
    pub output_max_physical: f32,
    pub inverted: bool,
    pub locked: bool,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamBridgePlan {
    pub schema_version: u32,
    pub bindings: BTreeMap<u32, ParamBridgeBinding>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BridgeEvalSample {
    pub input_norm: f32,
    pub mapped_norm: f32,
    pub physical_value: f32,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BridgeConflictKind {
    DuplicateTargetBinding { binding_a: u32, binding_b: u32 },
    DuplicateSourceBinding { binding_a: u32, binding_b: u32 },
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ParamBridgeError {
    #[error("schema 版本不兼容: {found}")]
    UnsupportedSchema { found: u32 },
    #[error("绑定数量超限: {count} > {limit}")]
    TooManyBindings { count: usize, limit: usize },
    #[error("输入范围非法: {binding_id}")]
    InvalidInputRange { binding_id: u32 },
    #[error("输出物理范围非法: {binding_id}")]
    InvalidOutputRange { binding_id: u32 },
    #[error("曲线参数非法: {binding_id}")]
    InvalidCurveParam { binding_id: u32 },
    #[error("MIDI 通道或控制器编号越界: {binding_id}")]
    InvalidMidiAddress { binding_id: u32 },
    #[error("JSON 编解码失败: {message}")]
    CodecError { message: String },
}

fn clamp_unit(value: f32) -> f32 {
    if !value.is_finite() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

fn apply_forward_curve(u: f32, curve: MappingCurveKind) -> f32 {
    let clamped = clamp_unit(u);
    match curve {
        MappingCurveKind::Linear => clamped,
        MappingCurveKind::Logarithmic { skew } => {
            if skew.is_finite() && skew > 0.0 {
                clamp_unit(clamped.powf(1.0 / skew))
            } else {
                clamped
            }
        }
        MappingCurveKind::Exponential { exponent } => {
            if exponent.is_finite() && exponent > 0.0 {
                clamp_unit(clamped.powf(exponent))
            } else {
                clamped
            }
        }
        MappingCurveKind::Stepped { levels } => {
            if levels >= 2 {
                let max_step = f32::from(levels - 1);
                clamp_unit((clamped * max_step).round() / max_step)
            } else {
                clamped
            }
        }
    }
}

fn apply_inverse_curve(y: f32, curve: MappingCurveKind) -> f32 {
    let clamped = clamp_unit(y);
    match curve {
        MappingCurveKind::Linear => clamped,
        MappingCurveKind::Logarithmic { skew } => {
            if skew.is_finite() && skew > 0.0 {
                clamp_unit(clamped.powf(skew))
            } else {
                clamped
            }
        }
        MappingCurveKind::Exponential { exponent } => {
            if exponent.is_finite() && exponent > 0.0 {
                clamp_unit(clamped.powf(1.0 / exponent))
            } else {
                clamped
            }
        }
        MappingCurveKind::Stepped { levels } => {
            if levels >= 2 {
                let max_step = f32::from(levels - 1);
                clamp_unit((clamped * max_step).round() / max_step)
            } else {
                clamped
            }
        }
    }
}

pub fn eval_forward_mapping(binding: &ParamBridgeBinding, raw_input_norm: f32) -> BridgeEvalSample {
    let in_min = binding.input_min_norm;
    let in_max = binding.input_max_norm;
    let out_min = binding.output_min_physical;
    let out_max = binding.output_max_physical;

    let (input_norm, clamped) = if !raw_input_norm.is_finite() || raw_input_norm < in_min {
        (in_min, true)
    } else if raw_input_norm > in_max {
        (in_max, true)
    } else {
        (raw_input_norm, false)
    };

    let in_span = in_max - in_min;
    let (raw_u, span_clamped) = if in_span.is_finite() && in_span > 0.0 {
        (clamp_unit((input_norm - in_min) / in_span), false)
    } else {
        (0.0, true)
    };

    let oriented_u = if binding.inverted { 1.0 - raw_u } else { raw_u };

    let mapped_norm = apply_forward_curve(oriented_u, binding.curve);
    let out_span = out_max - out_min;
    let physical_value = if out_span.is_finite() {
        out_min + mapped_norm * out_span
    } else {
        out_min
    };

    BridgeEvalSample {
        input_norm,
        mapped_norm,
        physical_value,
        clamped: clamped || span_clamped,
    }
}

pub fn eval_inverse_mapping(binding: &ParamBridgeBinding, physical_value: f32) -> BridgeEvalSample {
    let in_min = binding.input_min_norm;
    let in_max = binding.input_max_norm;
    let out_min = binding.output_min_physical;
    let out_max = binding.output_max_physical;

    let (clamped_physical, clamped) = if !physical_value.is_finite() || physical_value < out_min {
        (out_min, true)
    } else if physical_value > out_max {
        (out_max, true)
    } else {
        (physical_value, false)
    };

    let out_span = out_max - out_min;
    let (mapped_norm, span_clamped) = if out_span.is_finite() && out_span > 0.0 {
        (clamp_unit((clamped_physical - out_min) / out_span), false)
    } else {
        (0.0, true)
    };

    let oriented_u = apply_inverse_curve(mapped_norm, binding.curve);
    let raw_u = if binding.inverted {
        1.0 - oriented_u
    } else {
        oriented_u
    };

    let in_span = in_max - in_min;
    let input_norm = if in_span.is_finite() && in_span > 0.0 {
        in_min + clamp_unit(raw_u) * in_span
    } else {
        in_min
    };

    BridgeEvalSample {
        input_norm,
        mapped_norm,
        physical_value: clamped_physical,
        clamped: clamped || span_clamped,
    }
}

pub fn validate_bridge_plan(plan: &ParamBridgePlan) -> Result<(), ParamBridgeError> {
    if plan.schema_version != PARAM_BRIDGE_SCHEMA_VERSION {
        return Err(ParamBridgeError::UnsupportedSchema {
            found: plan.schema_version,
        });
    }

    if plan.bindings.len() > MAX_BRIDGE_BINDINGS {
        return Err(ParamBridgeError::TooManyBindings {
            count: plan.bindings.len(),
            limit: MAX_BRIDGE_BINDINGS,
        });
    }

    for binding in plan.bindings.values() {
        if !binding.input_min_norm.is_finite()
            || !binding.input_max_norm.is_finite()
            || binding.input_min_norm < 0.0
            || binding.input_max_norm > 1.0
            || binding.input_min_norm >= binding.input_max_norm
        {
            return Err(ParamBridgeError::InvalidInputRange {
                binding_id: binding.binding_id,
            });
        }

        if !binding.output_min_physical.is_finite()
            || !binding.output_max_physical.is_finite()
            || binding.output_min_physical >= binding.output_max_physical
        {
            return Err(ParamBridgeError::InvalidOutputRange {
                binding_id: binding.binding_id,
            });
        }

        let curve_valid = match binding.curve {
            MappingCurveKind::Linear => true,
            MappingCurveKind::Logarithmic { skew } => skew.is_finite() && skew > 0.0,
            MappingCurveKind::Exponential { exponent } => exponent.is_finite() && exponent > 0.0,
            MappingCurveKind::Stepped { levels } => levels >= 2,
        };
        if !curve_valid {
            return Err(ParamBridgeError::InvalidCurveParam {
                binding_id: binding.binding_id,
            });
        }

        if let BridgeSourceKind::MidiCc {
            channel,
            controller,
        } = binding.source
            && (channel > 15 || controller > 127)
        {
            return Err(ParamBridgeError::InvalidMidiAddress {
                binding_id: binding.binding_id,
            });
        }
    }

    Ok(())
}

pub fn detect_bridge_conflicts(plan: &ParamBridgePlan) -> Vec<BridgeConflictKind> {
    let mut conflicts = Vec::new();
    let mut seen_sources: BTreeMap<BridgeSourceKind, u32> = BTreeMap::new();
    let mut seen_targets: BTreeMap<&BridgeTargetRef, u32> = BTreeMap::new();

    for binding in plan.bindings.values() {
        if let Some(&first_id) = seen_sources.get(&binding.source) {
            conflicts.push(BridgeConflictKind::DuplicateSourceBinding {
                binding_a: first_id,
                binding_b: binding.binding_id,
            });
        } else {
            seen_sources.insert(binding.source, binding.binding_id);
        }

        if let Some(&first_id) = seen_targets.get(&binding.target) {
            conflicts.push(BridgeConflictKind::DuplicateTargetBinding {
                binding_a: first_id,
                binding_b: binding.binding_id,
            });
        } else {
            seen_targets.insert(&binding.target, binding.binding_id);
        }
    }

    conflicts
}

pub fn encode_bridge_plan_json(plan: &ParamBridgePlan) -> Result<String, ParamBridgeError> {
    validate_bridge_plan(plan)?;
    serde_json::to_string_pretty(plan).map_err(|err| ParamBridgeError::CodecError {
        message: err.to_string(),
    })
}

pub fn decode_bridge_plan_json(raw: &str) -> Result<ParamBridgePlan, ParamBridgeError> {
    let plan: ParamBridgePlan =
        serde_json::from_str(raw).map_err(|err| ParamBridgeError::CodecError {
            message: err.to_string(),
        })?;
    validate_bridge_plan(&plan)?;
    Ok(plan)
}

#[cfg(test)]
mod tests;
