use unbound_daw_core::patch::ParamValue;

use crate::error::McpError;
use crate::optimizer::search::{OptimizableParam, ParamDomain, SplitMix64};

pub(crate) fn sample_warm_start_candidate(
    space: &[OptimizableParam],
    stratum: usize,
    warm_start_budget: usize,
    rng: &mut SplitMix64,
) -> Result<(Vec<f64>, Vec<ParamValue>), McpError> {
    let mut candidate_unit = Vec::with_capacity(space.len());
    let mut candidate_values = Vec::with_capacity(space.len());
    for param in space {
        let u =
            (((stratum as f64) + rng.next_unit_f64()) / (warm_start_budget as f64)).clamp(0.0, 1.0);
        let val = param.domain.from_unit(u)?;
        candidate_unit.push(param.domain.to_unit(&val));
        candidate_values.push(val);
    }
    Ok((candidate_unit, candidate_values))
}

pub(crate) fn sample_local_perturbation(
    space: &[OptimizableParam],
    best_unit: &[f64],
    step: f64,
    rng: &mut SplitMix64,
) -> Result<(Vec<f64>, Vec<ParamValue>), McpError> {
    let mut cand_unit = Vec::with_capacity(space.len());
    let mut cand_vals = Vec::with_capacity(space.len());
    for (dim, param) in space.iter().enumerate() {
        let delta = (2.0 * rng.next_unit_f64() - 1.0) * step;
        let u = (best_unit[dim] + delta).clamp(0.0, 1.0);
        let val = param.domain.from_unit(u)?;
        cand_unit.push(param.domain.to_unit(&val));
        cand_vals.push(val);
    }
    Ok((cand_unit, cand_vals))
}

pub(crate) fn generate_dimension_probes(
    param: &OptimizableParam,
    current_unit: f64,
    current_val: &ParamValue,
    step: f64,
) -> Result<Vec<(f64, ParamValue)>, McpError> {
    let mut probes = Vec::new();
    match &param.domain {
        ParamDomain::Float { .. } | ParamDomain::Int { .. } => {
            for candidate_u in [
                (current_unit + step).clamp(0.0, 1.0),
                (current_unit - step).clamp(0.0, 1.0),
            ] {
                let val = param.domain.from_unit(candidate_u)?;
                if &val != current_val && !probes.iter().any(|(_, existing)| existing == &val) {
                    probes.push((param.domain.to_unit(&val), val));
                }
            }
        }
        ParamDomain::Bool => {
            let flipped = !matches!(current_val, ParamValue::Bool(true));
            let val = ParamValue::Bool(flipped);
            probes.push((param.domain.to_unit(&val), val));
        }
        ParamDomain::Enum { variants } => {
            for variant in variants {
                let val = ParamValue::Enum(variant.clone());
                if &val != current_val {
                    probes.push((param.domain.to_unit(&val), val));
                }
            }
        }
    }
    Ok(probes)
}
