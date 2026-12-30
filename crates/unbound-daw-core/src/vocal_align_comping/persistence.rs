use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::Project;

use super::clean_segments::validate_clean_segments;
use super::comping_model::validate_swipe_regions;
use super::types::{
    MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, VOCAL_ALIGN_COMPING_EXT_KEY,
    VOCAL_ALIGN_COMPING_SCHEMA_VERSION, VocalAlignCompGroup, VocalWorkbenchError,
    VocalWorkbenchState,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VocalWorkbenchEnvelopeV1 {
    pub schema_version: u32,
    pub state: VocalWorkbenchState,
}

pub fn validate_workbench_group(group: &VocalAlignCompGroup) -> Result<(), VocalWorkbenchError> {
    if group.name.trim().is_empty() {
        return Err(VocalWorkbenchError::EmptyGroupName);
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&group.sample_rate) {
        return Err(VocalWorkbenchError::InvalidSampleRate(group.sample_rate));
    }
    for lane in &group.take_lanes {
        if lane.start_frame >= lane.end_frame {
            return Err(VocalWorkbenchError::InvalidFrameRange {
                start_frame: lane.start_frame,
                end_frame: lane.end_frame,
            });
        }
    }
    if let Some(active_lane) = group.active_selected_take_lane
        && active_lane >= group.take_lanes.len()
    {
        return Err(VocalWorkbenchError::TakeLaneOutOfRange {
            group_id: group.group_id,
            take_lane_index: active_lane,
            take_lane_count: group.take_lanes.len(),
        });
    }
    for track_cfg in group.align_tracks.values() {
        track_cfg.validate()?;
    }
    validate_swipe_regions(group.group_id, &group.swipe_regions, group.take_lanes.len())?;
    for override_regions in group.track_swipe_overrides.values() {
        validate_swipe_regions(group.group_id, override_regions, group.take_lanes.len())?;
    }
    for segments in group.clean_segments.values() {
        validate_clean_segments(segments)?;
    }
    Ok(())
}

pub fn validate_workbench_state(state: &VocalWorkbenchState) -> Result<(), VocalWorkbenchError> {
    for (&key, group) in &state.groups {
        if key != group.group_id {
            return Err(VocalWorkbenchError::GroupIdMismatch {
                key,
                inner: group.group_id,
            });
        }
        validate_workbench_group(group)?;
    }
    Ok(())
}

pub fn encode_vocal_workbench_json(
    state: &VocalWorkbenchState,
) -> Result<String, VocalWorkbenchError> {
    validate_workbench_state(state)?;
    let envelope = VocalWorkbenchEnvelopeV1 {
        schema_version: VOCAL_ALIGN_COMPING_SCHEMA_VERSION,
        state: state.clone(),
    };
    serde_json::to_string(&envelope)
        .map_err(|err| VocalWorkbenchError::Serialization(err.to_string()))
}

pub fn decode_vocal_workbench_json(raw: &str) -> Result<VocalWorkbenchState, VocalWorkbenchError> {
    let envelope: VocalWorkbenchEnvelopeV1 = serde_json::from_str(raw)
        .map_err(|err| VocalWorkbenchError::Deserialization(err.to_string()))?;
    if envelope.schema_version != VOCAL_ALIGN_COMPING_SCHEMA_VERSION {
        return Err(VocalWorkbenchError::UnsupportedSchemaVersion {
            found: envelope.schema_version,
            expected: VOCAL_ALIGN_COMPING_SCHEMA_VERSION,
        });
    }
    validate_workbench_state(&envelope.state)?;
    Ok(envelope.state)
}

pub fn store_in_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    state: &VocalWorkbenchState,
) -> Result<(), VocalWorkbenchError> {
    validate_workbench_state(state)?;
    let envelope = VocalWorkbenchEnvelopeV1 {
        schema_version: VOCAL_ALIGN_COMPING_SCHEMA_VERSION,
        state: state.clone(),
    };
    let value = serde_json::to_value(&envelope)
        .map_err(|err| VocalWorkbenchError::Serialization(err.to_string()))?;
    extra_fields.insert(VOCAL_ALIGN_COMPING_EXT_KEY.to_owned(), value);
    Ok(())
}

pub fn load_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<Option<VocalWorkbenchState>, VocalWorkbenchError> {
    let Some(value) = extra_fields.get(VOCAL_ALIGN_COMPING_EXT_KEY) else {
        return Ok(None);
    };
    let envelope: VocalWorkbenchEnvelopeV1 = serde_json::from_value(value.clone())
        .map_err(|err| VocalWorkbenchError::Deserialization(err.to_string()))?;
    if envelope.schema_version != VOCAL_ALIGN_COMPING_SCHEMA_VERSION {
        return Err(VocalWorkbenchError::UnsupportedSchemaVersion {
            found: envelope.schema_version,
            expected: VOCAL_ALIGN_COMPING_SCHEMA_VERSION,
        });
    }
    validate_workbench_state(&envelope.state)?;
    Ok(Some(envelope.state))
}

pub fn remove_from_extra_fields(extra_fields: &mut BTreeMap<String, serde_json::Value>) -> bool {
    extra_fields.remove(VOCAL_ALIGN_COMPING_EXT_KEY).is_some()
}

pub fn store_project_vocal_workbench(
    project: &mut Project,
    state: &VocalWorkbenchState,
) -> Result<(), VocalWorkbenchError> {
    store_in_extra_fields(&mut project.extra_fields, state)
}

pub fn load_project_vocal_workbench(
    project: &Project,
) -> Result<Option<VocalWorkbenchState>, VocalWorkbenchError> {
    load_from_extra_fields(&project.extra_fields)
}
