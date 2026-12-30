use std::collections::BTreeSet;

use super::assertion::evaluate_assertion;
use super::model::{
    CourseError, CoursePack, CourseScoreReport, CourseSnapshot, CourseStep, StepAssertion,
    StepEvaluationResult,
};

pub const MAX_BPS: u16 = 10_000;

pub fn validate_course_pack(pack: &CoursePack) -> Result<(), CourseError> {
    if pack.course_id.trim().is_empty() {
        return Err(CourseError::EmptyField {
            field: "课程编号"
        });
    }
    if pack.title.trim().is_empty() {
        return Err(CourseError::EmptyField {
            field: "课程标题"
        });
    }
    if pack.pass_threshold_bps > MAX_BPS {
        return Err(CourseError::InvalidPassThreshold {
            threshold_bps: pack.pass_threshold_bps,
        });
    }
    if pack.steps.is_empty() {
        return Err(CourseError::EmptySteps);
    }

    let mut seen_ids = BTreeSet::new();
    for step in &pack.steps {
        if step.step_id.trim().is_empty() {
            return Err(CourseError::EmptyField {
                field: "步骤编号"
            });
        }
        if step.title.trim().is_empty() {
            return Err(CourseError::EmptyField {
                field: "步骤标题"
            });
        }
        if !seen_ids.insert(step.step_id.as_str()) {
            return Err(CourseError::DuplicateStepId {
                step_id: step.step_id.clone(),
            });
        }
        if step.points == 0 {
            return Err(CourseError::ZeroStepPoints {
                step_id: step.step_id.clone(),
            });
        }
        if step.assertions.is_empty() {
            return Err(CourseError::InvalidRange {
                step_id: step.step_id.clone(),
                reason: "断言列表不能为空".to_string(),
            });
        }
        for assertion in &step.assertions {
            validate_assertion(&step.step_id, assertion)?;
        }
    }

    Ok(())
}

fn validate_assertion(step_id: &str, assertion: &StepAssertion) -> Result<(), CourseError> {
    match assertion {
        StepAssertion::TempoWithin { min_bpm, max_bpm } if min_bpm > max_bpm => {
            Err(CourseError::InvalidRange {
                step_id: step_id.to_string(),
                reason: format!("速度下限 {min_bpm} 大于上限 {max_bpm}"),
            })
        }
        StepAssertion::BusGainWithinDb {
            bus_id,
            min_db_milli,
            max_db_milli,
        } => {
            if bus_id.trim().is_empty() {
                return Err(CourseError::EmptyField {
                    field: "总线编号"
                });
            }
            if min_db_milli > max_db_milli {
                return Err(CourseError::InvalidRange {
                    step_id: step_id.to_string(),
                    reason: format!("增益下限 {min_db_milli} 大于上限 {max_db_milli}"),
                });
            }
            Ok(())
        }
        StepAssertion::PluginInserted {
            track_id,
            plugin_id,
        } => {
            if track_id.trim().is_empty() {
                return Err(CourseError::EmptyField {
                    field: "音轨编号"
                });
            }
            if plugin_id.trim().is_empty() {
                return Err(CourseError::EmptyField {
                    field: "插件编号"
                });
            }
            Ok(())
        }
        StepAssertion::FlagEnabled { key } => {
            if key.trim().is_empty() {
                return Err(CourseError::EmptyField {
                    field: "状态开关键",
                });
            }
            Ok(())
        }
        StepAssertion::ParameterWithin {
            target,
            min_milli,
            max_milli,
        } => {
            if target.trim().is_empty() {
                return Err(CourseError::EmptyField {
                    field: "参数目标"
                });
            }
            if min_milli > max_milli {
                return Err(CourseError::InvalidRange {
                    step_id: step_id.to_string(),
                    reason: format!("参数下限 {min_milli} 大于上限 {max_milli}"),
                });
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

pub fn evaluate_step(step: &CourseStep, snapshot: &CourseSnapshot) -> StepEvaluationResult {
    let total_assertions = step.assertions.len();
    let mut passed_assertions = 0usize;
    let mut failure_reasons = Vec::new();

    for assertion in &step.assertions {
        match evaluate_assertion(assertion, snapshot) {
            None => passed_assertions = passed_assertions.saturating_add(1),
            Some(reason) => failure_reasons.push(reason),
        }
    }

    let completed = total_assertions > 0 && passed_assertions == total_assertions;
    let earned_points = if completed { step.points } else { 0 };

    StepEvaluationResult {
        step_id: step.step_id.clone(),
        passed_assertions,
        total_assertions,
        completed,
        earned_points,
        failure_reasons,
    }
}

pub fn evaluate_course(pack: &CoursePack, snapshot: &CourseSnapshot) -> CourseScoreReport {
    let mut step_results = Vec::with_capacity(pack.steps.len());
    let mut completed_step_ids = BTreeSet::new();
    let mut earned_points = 0u32;
    let mut total_points = 0u32;

    for step in &pack.steps {
        total_points = total_points.saturating_add(u32::from(step.points));
        let result = evaluate_step(step, snapshot);
        if result.completed {
            earned_points = earned_points.saturating_add(u32::from(result.earned_points));
            completed_step_ids.insert(result.step_id.clone());
        }
        step_results.push(result);
    }

    let score_bps = if total_points == 0 {
        0
    } else {
        let scaled = u64::from(earned_points).saturating_mul(u64::from(MAX_BPS));
        let raw_bps = scaled / u64::from(total_points);
        raw_bps.min(u64::from(MAX_BPS)) as u16
    };

    let passed = total_points > 0 && score_bps >= pack.pass_threshold_bps;

    CourseScoreReport {
        course_id: pack.course_id.clone(),
        earned_points,
        total_points,
        score_bps,
        completed_step_ids,
        passed,
        step_results,
    }
}
