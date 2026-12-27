use std::collections::BTreeSet;

use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, ParamKey, ParamSpec, ParamValue};
use unbound_daw_dsp::registry::{DspNodeRegistry, DspParamMeta, ParamCurve};

use crate::error::McpError;

#[derive(Debug, Clone)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn next_unit_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamDomain {
    Float {
        min: f64,
        max: f64,
        step: Option<f64>,
        curve: ParamCurve,
    },
    Int {
        min: i64,
        max: i64,
    },
    Bool,
    Enum {
        variants: Vec<NonEmptyString>,
    },
}

impl ParamDomain {
    pub fn from_meta(meta: &DspParamMeta) -> Option<Self> {
        match &meta.value_spec {
            ParamSpec::Float { min, max, .. } => {
                let lo = min.get();
                let hi = max.get();
                if hi <= lo {
                    return None;
                }
                Some(Self::Float {
                    min: lo,
                    max: hi,
                    step: meta.step.filter(|s| s.is_finite() && *s > 0.0),
                    curve: meta.curve,
                })
            }
            ParamSpec::Int { min, max, .. } => {
                if max <= min {
                    return None;
                }
                Some(Self::Int {
                    min: *min,
                    max: *max,
                })
            }
            ParamSpec::Bool { .. } => Some(Self::Bool),
            ParamSpec::Enum { variants, .. } => {
                if variants.len() <= 1 {
                    return None;
                }
                Some(Self::Enum {
                    variants: variants.clone(),
                })
            }
        }
    }

    pub fn to_unit(&self, value: &ParamValue) -> f64 {
        match (self, value) {
            (
                Self::Float {
                    min, max, curve, ..
                },
                ParamValue::Float(v),
            ) => {
                let x = v.get().clamp(*min, *max);
                match curve {
                    ParamCurve::Logarithmic if *min > 0.0 && *max > *min => {
                        ((x / *min).ln() / (*max / *min).ln()).clamp(0.0, 1.0)
                    }
                    _ => ((x - *min) / (*max - *min)).clamp(0.0, 1.0),
                }
            }
            (Self::Int { min, max }, ParamValue::Int(v)) => {
                let x = (*v).clamp(*min, *max);
                (((x - *min) as f64) / ((*max - *min) as f64)).clamp(0.0, 1.0)
            }
            (Self::Bool, ParamValue::Bool(b)) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            (Self::Enum { variants }, ParamValue::Enum(selected)) => {
                let idx = variants
                    .iter()
                    .position(|v| v == selected)
                    .unwrap_or(0);
                if variants.len() <= 1 {
                    0.0
                } else {
                    (idx as f64) / ((variants.len() - 1) as f64)
                }
            }
            _ => 0.5,
        }
    }

    pub fn from_unit(&self, unit: f64) -> Result<ParamValue, McpError> {
        let u = if unit.is_finite() {
            unit.clamp(0.0, 1.0)
        } else {
            0.5
        };
        match self {
            Self::Float {
                min,
                max,
                step,
                curve,
            } => {
                let raw = match curve {
                    ParamCurve::Logarithmic if *min > 0.0 && *max > *min => {
                        (*min) * ((*max) / (*min)).powf(u)
                    }
                    _ => *min + u * (*max - *min),
                };
                let quantized = if let Some(s) = step {
                    *min + ((raw - *min) / *s).round() * *s
                } else {
                    raw
                };
                let clamped = quantized.clamp(*min, *max);
                Ok(ParamValue::Float(FiniteF64::new(clamped)?))
            }
            Self::Int { min, max } => {
                let raw = (*min as f64) + u * ((*max - *min) as f64);
                let val = (raw.round() as i64).clamp(*min, *max);
                Ok(ParamValue::Int(val))
            }
            Self::Bool => Ok(ParamValue::Bool(u >= 0.5)),
            Self::Enum { variants } => {
                let max_idx = variants.len().saturating_sub(1);
                let idx = ((u * (variants.len() as f64)).floor() as usize).min(max_idx);
                Ok(ParamValue::Enum(variants[idx].clone()))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OptimizableParam {
    pub node_id: PatchNodeId,
    pub key: ParamKey,
    pub domain: ParamDomain,
    pub initial: ParamValue,
}

pub fn extract_param_space(
    project: &Project,
    track_id: TrackId,
    node_ids: Option<&[PatchNodeId]>,
    param_keys: Option<&[String]>,
    registry: &DspNodeRegistry,
) -> Result<Vec<OptimizableParam>, McpError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or_else(|| McpError::EntityNotFound(format!("track {} not found", track_id.get())))?;

    let explicit_nodes: Option<BTreeSet<PatchNodeId>> = match node_ids {
        Some(ids) => {
            let mut set = BTreeSet::new();
            for &nid in ids {
                if !track.patch.nodes.contains_key(&nid) {
                    return Err(McpError::EntityNotFound(format!(
                        "patch node {} not found on track {}",
                        nid.get(),
                        track_id.get()
                    )));
                }
                set.insert(nid);
            }
            Some(set)
        }
        None => None,
    };

    let allowed_keys: Option<BTreeSet<&str>> =
        param_keys.map(|keys| keys.iter().map(String::as_str).collect());

    let mut params = Vec::new();
    for (&node_id, node) in &track.patch.nodes {
        if let Some(ref set) = explicit_nodes {
            if !set.contains(&node_id) {
                continue;
            }
        } else if node.bypass {
            continue;
        }

        let Some(desc) = registry.descriptor(&node.kind) else {
            continue;
        };

        for meta in &desc.params {
            if let Some(ref keys) = allowed_keys
                && !keys.contains(meta.key.as_str())
            {
                continue;
            }
            let Some(domain) = ParamDomain::from_meta(meta) else {
                continue;
            };
            let initial = node
                .params
                .get(&meta.key)
                .cloned()
                .unwrap_or_else(|| meta.default_value.clone());
            params.push(OptimizableParam {
                node_id,
                key: meta.key.clone(),
                domain,
                initial,
            });
        }
    }

    params.sort_by(|a, b| {
        a.node_id
            .cmp(&b.node_id)
            .then_with(|| a.key.as_str().cmp(b.key.as_str()))
    });

    if params.is_empty() {
        return Err(McpError::invalid_params(
            "no optimizable parameters matched on target track",
        ));
    }

    Ok(params)
}

pub fn apply_candidate_to_project(
    base: &Project,
    track_id: TrackId,
    space: &[OptimizableParam],
    values: &[ParamValue],
    registry: &DspNodeRegistry,
) -> Result<Project, McpError> {
    let mut candidate = base.clone();
    let track = candidate
        .tracks
        .get_mut(&track_id)
        .ok_or_else(|| McpError::EntityNotFound(format!("track {} not found", track_id.get())))?;

    for (param, value) in space.iter().zip(values.iter()) {
        let node = track.patch.nodes.get_mut(&param.node_id).ok_or_else(|| {
            McpError::EntityNotFound(format!(
                "patch node {} not found on track {}",
                param.node_id.get(),
                track_id.get()
            ))
        })?;
        node.params.insert(param.key.clone(), value.clone());
    }

    candidate.validate(registry)?;
    Ok(candidate)
}
