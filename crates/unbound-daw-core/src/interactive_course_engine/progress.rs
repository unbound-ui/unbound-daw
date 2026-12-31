use super::model::{CourseProgressState, CourseScoreReport};

pub fn apply_progress(
    state: &mut CourseProgressState,
    course_id: &str,
    report: &CourseScoreReport,
) -> bool {
    let had_previous_score = state.best_scores_bps.contains_key(course_id);
    let previous_best = state.best_scores_bps.get(course_id).copied().unwrap_or(0);
    let next_best = previous_best.max(report.score_bps);
    state
        .best_scores_bps
        .insert(course_id.to_string(), next_best);

    let entry = state
        .completed_steps
        .entry(course_id.to_string())
        .or_default();
    let previous_completed_len = entry.len();
    for step_id in &report.completed_step_ids {
        entry.insert(step_id.clone());
    }
    let newly_completed_steps = entry.len() > previous_completed_len;

    state.active_course_id = Some(course_id.to_string());

    if !report.passed {
        return false;
    }

    if !had_previous_score {
        return true;
    }

    newly_completed_steps && previous_best < report.score_bps
}

pub fn record_hint_used(state: &mut CourseProgressState, course_id: &str) -> u16 {
    let counter = state.hints_used.entry(course_id.to_string()).or_insert(0);
    *counter = counter.saturating_add(1);
    *counter
}

pub fn reset_course_progress(state: &mut CourseProgressState, course_id: &str) {
    state.completed_steps.remove(course_id);
    state.best_scores_bps.remove(course_id);
    state.hints_used.remove(course_id);
    if state.active_course_id.as_deref() == Some(course_id) {
        state.active_course_id = None;
    }
}
