use crate::adaptive_transition_planner::error::TransitionPlannerError;
use crate::adaptive_transition_planner::scenario_runner::ScenarioReplayTimeline;
use crate::autosave::fnv1a_64;

pub fn compute_scenario_timeline_checksum(
    timeline: &ScenarioReplayTimeline,
) -> Result<u64, TransitionPlannerError> {
    let mut canonical = timeline.clone();
    canonical.checksum_fnv1a = 0;
    let payload = serde_json::to_vec(&canonical).map_err(|err| {
        TransitionPlannerError::SerializationFailed {
            detail: err.to_string(),
        }
    })?;
    Ok(fnv1a_64(&payload))
}

pub fn verify_scenario_timeline_checksum(
    timeline: &ScenarioReplayTimeline,
) -> Result<bool, TransitionPlannerError> {
    let expected = compute_scenario_timeline_checksum(timeline)?;
    Ok(expected == timeline.checksum_fnv1a)
}

pub fn export_scenario_timeline_json(
    timeline: &ScenarioReplayTimeline,
) -> Result<String, TransitionPlannerError> {
    serde_json::to_string_pretty(timeline).map_err(|err| {
        TransitionPlannerError::SerializationFailed {
            detail: err.to_string(),
        }
    })
}

fn escape_csv_field(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        field.to_owned()
    }
}

pub fn export_scenario_timeline_csv(timeline: &ScenarioReplayTimeline) -> String {
    let mut out = String::from(
        "sequence_index,trigger_sample,executed_sample,event_kind_zh,from_segment_id,to_segment_id,detail_zh\n",
    );
    for record in &timeline.records {
        let from_str = record
            .from_segment_id
            .map(|id| id.to_string())
            .unwrap_or_default();
        let to_str = record
            .to_segment_id
            .map(|id| id.to_string())
            .unwrap_or_default();
        out.push_str(&format!(
            "{},{},{},{},{},{},{}\n",
            record.sequence_index,
            record.trigger_sample,
            record.executed_sample,
            escape_csv_field(&record.event_kind_zh),
            from_str,
            to_str,
            escape_csv_field(&record.detail_zh),
        ));
    }
    out
}
