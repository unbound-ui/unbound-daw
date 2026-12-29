use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_dsp::registry::DspNodeRegistry;

use crate::error::McpError;
use crate::semantic_timbre::descriptors::{
    AuditionOptions, SemanticDimensions, extract_track_semantic_description, round4,
};
use crate::semantic_timbre::lexicon::{ResolvedStyleInstruction, StyleMacroId};
use crate::semantic_timbre::macro_transform::{
    MacroTransformPlan, apply_plan_to_project_clone, plan_style_macro_transform,
};
use crate::tools::ExecutionMode;

pub const DEFAULT_MAX_TRUE_PEAK_DBTP: f64 = -0.5;
const PULLBACK_SCALES: [f64; 4] = [1.0, 0.75, 0.5, 0.25];
const DIRECTION_EPSILON: f64 = 1e-4;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TargetDimensionCheck {
    pub macro_id: StyleMacroId,
    pub dimension: String,
    pub expected_direction: i8,
    pub before: f64,
    pub after: f64,
    pub delta: f64,
    pub moved_in_expected_direction: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticVerificationReport {
    pub status: String,
    pub attempts: usize,
    pub applied_scale_factor: f64,
    pub safety_passed: bool,
    pub nan_inf_count: u64,
    pub true_peak_dbtp_before: f64,
    pub true_peak_dbtp_after: f64,
    pub max_true_peak_dbtp: f64,
    pub dimensions_before: SemanticDimensions,
    pub dimensions_after: SemanticDimensions,
    pub dimension_deltas: BTreeMap<String, f64>,
    pub target_checks: Vec<TargetDimensionCheck>,
    pub notes: Vec<String>,
}

pub struct VerifiedPlanOutcome {
    pub plan: MacroTransformPlan,
    pub verification: AcousticVerificationReport,
}

fn evaluate_target_checks(
    instructions: &[ResolvedStyleInstruction],
    before: &SemanticDimensions,
    after: &SemanticDimensions,
) -> Vec<TargetDimensionCheck> {
    instructions
        .iter()
        .map(|inst| {
            let dim_name = inst.macro_id.target_dimension();
            let dir = inst.macro_id.expected_direction();
            let b = before.get(dim_name).unwrap_or(0.5);
            let a = after.get(dim_name).unwrap_or(0.5);
            let delta = round4(a - b);
            let moved = if dir > 0 {
                delta > DIRECTION_EPSILON || (b >= 0.99 && a >= 0.99)
            } else {
                delta < -DIRECTION_EPSILON || (b <= 0.01 && a <= 0.01)
            };
            TargetDimensionCheck {
                macro_id: inst.macro_id,
                dimension: dim_name.to_string(),
                expected_direction: dir,
                before: b,
                after: a,
                delta,
                moved_in_expected_direction: moved,
            }
        })
        .collect()
}

pub fn verify_and_converge_style_plan(
    project: &Project,
    track_id: TrackId,
    instructions: &[ResolvedStyleInstruction],
    registry: &DspNodeRegistry,
    audition_options: AuditionOptions,
    max_true_peak_dbtp: f64,
    mode: ExecutionMode,
) -> Result<VerifiedPlanOutcome, McpError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or_else(|| McpError::EntityNotFound(format!("track {} not found", track_id.get())))?;

    let baseline_desc =
        extract_track_semantic_description(project, track_id, registry, audition_options, mode)?;

    let mut chosen_plan = plan_style_macro_transform(track, instructions, registry, 1.0);
    let mut chosen_after = baseline_desc.clone();
    let mut chosen_scale = 1.0;
    let mut attempts = 0usize;
    let mut safety_passed = false;
    let mut notes = Vec::new();

    if chosen_plan.changes.is_empty() {
        notes.push("no_parameter_changes_generated".to_string());
        let checks = evaluate_target_checks(
            instructions,
            &baseline_desc.dimensions,
            &baseline_desc.dimensions,
        );
        return Ok(VerifiedPlanOutcome {
            plan: chosen_plan,
            verification: AcousticVerificationReport {
                status: "constrained".to_string(),
                attempts: 0,
                applied_scale_factor: 1.0,
                safety_passed: baseline_desc.audition.nan_inf_count == 0
                    && baseline_desc.audition.true_peak_dbtp <= max_true_peak_dbtp,
                nan_inf_count: baseline_desc.audition.nan_inf_count,
                true_peak_dbtp_before: baseline_desc.audition.true_peak_dbtp,
                true_peak_dbtp_after: baseline_desc.audition.true_peak_dbtp,
                max_true_peak_dbtp: round4(max_true_peak_dbtp),
                dimensions_before: baseline_desc.dimensions,
                dimensions_after: baseline_desc.dimensions,
                dimension_deltas: baseline_desc
                    .dimensions
                    .deltas_from(&baseline_desc.dimensions),
                target_checks: checks,
                notes,
            },
        });
    }

    for &scale in &PULLBACK_SCALES {
        attempts += 1;
        let candidate_plan = plan_style_macro_transform(track, instructions, registry, scale);
        let candidate_project = apply_plan_to_project_clone(project, track_id, &candidate_plan)?;
        let candidate_desc = extract_track_semantic_description(
            &candidate_project,
            track_id,
            registry,
            audition_options,
            mode,
        )?;

        let peak_ok = candidate_desc.audition.true_peak_dbtp <= max_true_peak_dbtp
            || candidate_desc.audition.true_peak_dbtp
                <= baseline_desc.audition.true_peak_dbtp + 0.05;
        let finite_ok = candidate_desc.audition.nan_inf_count == 0;

        chosen_plan = candidate_plan;
        chosen_after = candidate_desc;
        chosen_scale = scale;

        if finite_ok && peak_ok {
            safety_passed = true;
            if scale < 1.0 {
                notes.push(format!(
                    "pulled_back_intensity_scale_to_{scale:.2}_for_true_peak_safety"
                ));
            }
            break;
        }
    }

    let checks = evaluate_target_checks(
        instructions,
        &baseline_desc.dimensions,
        &chosen_after.dimensions,
    );
    let all_targets_moved =
        !checks.is_empty() && checks.iter().all(|c| c.moved_in_expected_direction);

    let status = if !safety_passed {
        notes.push(format!(
            "true_peak_exceeded_bound_after_{attempts}_attempts"
        ));
        "constrained"
    } else if !chosen_after.audition.audible {
        notes.push("track_audition_silent_verified_on_whitebox_params_only".to_string());
        "constrained"
    } else if all_targets_moved {
        "verified"
    } else {
        notes.push("one_or_more_target_dimensions_reached_saturation_or_tradeoff".to_string());
        "constrained"
    };

    Ok(VerifiedPlanOutcome {
        plan: chosen_plan,
        verification: AcousticVerificationReport {
            status: status.to_string(),
            attempts,
            applied_scale_factor: round4(chosen_scale),
            safety_passed,
            nan_inf_count: chosen_after.audition.nan_inf_count,
            true_peak_dbtp_before: baseline_desc.audition.true_peak_dbtp,
            true_peak_dbtp_after: chosen_after.audition.true_peak_dbtp,
            max_true_peak_dbtp: round4(max_true_peak_dbtp),
            dimensions_before: baseline_desc.dimensions,
            dimensions_after: chosen_after.dimensions,
            dimension_deltas: chosen_after
                .dimensions
                .deltas_from(&baseline_desc.dimensions),
            target_checks: checks,
            notes,
        },
    })
}
