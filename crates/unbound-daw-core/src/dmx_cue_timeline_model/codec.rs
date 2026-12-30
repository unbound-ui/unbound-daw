use crate::dmx_cue_timeline_model::types::{DmxCueTimeline, DmxCueTimelineError};

impl DmxCueTimeline {
    pub fn to_deterministic_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| String::from("{}"))
    }

    pub fn from_deterministic_json(input: &str) -> Result<Self, DmxCueTimelineError> {
        let timeline: Self = serde_json::from_str(input)
            .map_err(|err| DmxCueTimelineError::InvalidJson(err.to_string()))?;
        timeline.validate()?;
        Ok(timeline)
    }
}
