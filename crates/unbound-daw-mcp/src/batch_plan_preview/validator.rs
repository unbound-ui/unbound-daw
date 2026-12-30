use unbound_app::CommandRisk;
use unbound_daw_core::bus::Command;
use unbound_daw_core::model::Project;

use super::types::{
    BatchPlanError, HARD_MAX_PREVIEW_WINDOW_SECS, MAX_PLAN_COMMANDS, MAX_PLAN_STEPS,
    MAX_PREVIEW_SAMPLE_RATE_HZ, MIN_PREVIEW_SAMPLE_RATE_HZ, MacroPlanSubmission,
    PreviewWindowPolicy,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedMacroPlan {
    pub step_count: usize,
    pub total_command_count: usize,
    pub effective_risk: CommandRisk,
}

pub fn classify_command_risk(command: &Command) -> CommandRisk {
    match command {
        Command::RemoveTrack { .. }
        | Command::RemoveMidiClip { .. }
        | Command::RemoveAudioClip { .. }
        | Command::RemoveMidiNote { .. }
        | Command::RemoveBus { .. }
        | Command::RemoveAutomationLane { .. }
        | Command::RemoveModulator { .. }
        | Command::RemoveModulationRoute { .. }
        | Command::RemoveAudioAsset { .. }
        | Command::ReplaceTrackPatch { .. } => CommandRisk::Destructive,
        _ => CommandRisk::Mutating,
    }
}

pub fn validate_macro_plan(
    project: &Project,
    submission: &MacroPlanSubmission,
) -> Result<ValidatedMacroPlan, BatchPlanError> {
    if submission.plan_id.trim().is_empty() {
        return Err(BatchPlanError::EmptyPlanId);
    }

    if let Some(expected) = submission.expected_revision
        && expected != project.revision
    {
        return Err(BatchPlanError::RevisionConflict {
            expected,
            actual: project.revision,
        });
    }

    let step_count = submission.steps.len();
    if step_count == 0 {
        return Err(BatchPlanError::EmptyPlanSteps);
    }
    if step_count > MAX_PLAN_STEPS {
        return Err(BatchPlanError::TooManySteps {
            actual: step_count,
            max: MAX_PLAN_STEPS,
        });
    }

    if submission.sample_rate_hz < MIN_PREVIEW_SAMPLE_RATE_HZ
        || submission.sample_rate_hz > MAX_PREVIEW_SAMPLE_RATE_HZ
    {
        return Err(BatchPlanError::InvalidSampleRate {
            actual: submission.sample_rate_hz,
            min: MIN_PREVIEW_SAMPLE_RATE_HZ,
            max: MAX_PREVIEW_SAMPLE_RATE_HZ,
        });
    }

    match submission.preview_window {
        PreviewWindowPolicy::AutoAffectedWindow { max_duration_secs } => {
            if !max_duration_secs.is_finite() || max_duration_secs <= 0.0 {
                return Err(BatchPlanError::InvalidPreviewWindow {
                    reason: String::from("max_duration_secs must be finite and positive"),
                });
            }
            if max_duration_secs > HARD_MAX_PREVIEW_WINDOW_SECS {
                return Err(BatchPlanError::InvalidPreviewWindow {
                    reason: format!(
                        "max_duration_secs {max_duration_secs} exceeds hard cap {HARD_MAX_PREVIEW_WINDOW_SECS}"
                    ),
                });
            }
        }
        PreviewWindowPolicy::ExplicitRange {
            start_tick,
            end_tick,
        } => {
            if start_tick >= end_tick {
                return Err(BatchPlanError::InvalidPreviewWindow {
                    reason: format!(
                        "explicit range start_tick {start_tick} must be less than end_tick {end_tick}"
                    ),
                });
            }
        }
    }

    let mut total_command_count: usize = 0;
    let mut effective_risk = CommandRisk::ReadOnly;

    for (idx, step) in submission.steps.iter().enumerate() {
        if step.title.trim().is_empty() {
            return Err(BatchPlanError::EmptyStepTitle { step_index: idx });
        }
        if step.tool_name.trim().is_empty() {
            return Err(BatchPlanError::EmptyStepToolName { step_index: idx });
        }
        if step.commands.is_empty() {
            return Err(BatchPlanError::EmptyStepCommands { step_index: idx });
        }
        total_command_count = total_command_count.saturating_add(step.commands.len());
        if total_command_count > MAX_PLAN_COMMANDS {
            return Err(BatchPlanError::TooManyCommands {
                actual: total_command_count,
                max: MAX_PLAN_COMMANDS,
            });
        }
        for cmd in &step.commands {
            let risk = classify_command_risk(cmd);
            effective_risk = merge_risk(effective_risk, risk);
        }
    }

    Ok(ValidatedMacroPlan {
        step_count,
        total_command_count,
        effective_risk,
    })
}

const fn merge_risk(a: CommandRisk, b: CommandRisk) -> CommandRisk {
    match (a, b) {
        (CommandRisk::Destructive, _) | (_, CommandRisk::Destructive) => CommandRisk::Destructive,
        (CommandRisk::Mutating, _) | (_, CommandRisk::Mutating) => CommandRisk::Mutating,
        (CommandRisk::ReadOnly, CommandRisk::ReadOnly) => CommandRisk::ReadOnly,
    }
}
