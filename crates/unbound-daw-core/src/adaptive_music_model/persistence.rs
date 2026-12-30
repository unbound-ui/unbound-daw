use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::error::AdaptiveMusicError;
use super::rtpc::{MAX_RTPC_PARAMS, RtpcId, RtpcLayerBinding, RtpcParameterSpec};
use super::segment::{MusicSegmentSpec, SegmentId};
use super::state_machine::{
    StateGroup, StateGroupId, StateSwitchRoute, StateValueId, SwitchGroup, SwitchGroupId,
    SwitchValueId, resolve_route_target_segment, validate_routes, validate_state_and_switch_groups,
};
use super::stinger::{StingerId, StingerRuleSpec, validate_stingers};
use super::transition::{
    TransitionRuleSpec, match_best_transition_rule, validate_transition_rules,
};

pub const ADAPTIVE_MUSIC_EXTENSION_KEY: &str = "adaptive_music_v1";
pub const ADAPTIVE_MUSIC_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveMusicDocument {
    pub schema_version: u32,
    pub title_zh: String,
    pub initial_segment_id: Option<SegmentId>,
    pub segments: BTreeMap<SegmentId, MusicSegmentSpec>,
    pub rtpc_params: BTreeMap<RtpcId, RtpcParameterSpec>,
    pub state_groups: BTreeMap<StateGroupId, StateGroup>,
    pub switch_groups: BTreeMap<SwitchGroupId, SwitchGroup>,
    pub routes: Vec<StateSwitchRoute>,
    pub transition_rules: Vec<TransitionRuleSpec>,
    pub stingers: BTreeMap<StingerId, StingerRuleSpec>,
    pub checksum_fnv1a: u64,
}

#[derive(Serialize)]
struct CanonicalChecksumPayload<'a> {
    schema_version: u32,
    title_zh: &'a str,
    initial_segment_id: Option<SegmentId>,
    segments: &'a BTreeMap<SegmentId, MusicSegmentSpec>,
    rtpc_params: &'a BTreeMap<RtpcId, RtpcParameterSpec>,
    state_groups: &'a BTreeMap<StateGroupId, StateGroup>,
    switch_groups: &'a BTreeMap<SwitchGroupId, SwitchGroup>,
    routes: &'a [StateSwitchRoute],
    transition_rules: &'a [TransitionRuleSpec],
    stingers: &'a BTreeMap<StingerId, StingerRuleSpec>,
    checksum_fnv1a: u64,
}

impl AdaptiveMusicDocument {
    pub fn validate(&self) -> Result<(), AdaptiveMusicError> {
        if self.schema_version != ADAPTIVE_MUSIC_SCHEMA_VERSION {
            return Err(AdaptiveMusicError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        if self.title_zh.trim().is_empty() {
            return Err(AdaptiveMusicError::EmptyDocumentTitle);
        }
        if self.rtpc_params.len() > MAX_RTPC_PARAMS {
            return Err(AdaptiveMusicError::RtpcParamLimitExceeded {
                count: self.rtpc_params.len(),
                max: MAX_RTPC_PARAMS,
            });
        }
        for (&key, spec) in &self.rtpc_params {
            if key != spec.id {
                return Err(AdaptiveMusicError::RtpcKeyMismatch {
                    key,
                    field: spec.id,
                });
            }
            spec.validate()?;
        }
        for (&key, segment) in &self.segments {
            if key != segment.id {
                return Err(AdaptiveMusicError::SegmentKeyMismatch {
                    key,
                    field: segment.id,
                });
            }
            segment.validate(&self.rtpc_params)?;
        }
        if let Some(initial_id) = self.initial_segment_id
            && !self.segments.contains_key(&initial_id)
        {
            return Err(AdaptiveMusicError::MissingInitialSegment {
                segment_id: initial_id,
            });
        }
        validate_state_and_switch_groups(&self.state_groups, &self.switch_groups)?;
        validate_routes(
            &self.routes,
            &self.state_groups,
            &self.switch_groups,
            &self.segments,
        )?;
        validate_transition_rules(&self.transition_rules, &self.segments)?;
        validate_stingers(&self.stingers, &self.segments)?;
        Ok(())
    }

    pub fn compute_checksum(&self) -> Result<u64, AdaptiveMusicError> {
        let payload = CanonicalChecksumPayload {
            schema_version: self.schema_version,
            title_zh: &self.title_zh,
            initial_segment_id: self.initial_segment_id,
            segments: &self.segments,
            rtpc_params: &self.rtpc_params,
            state_groups: &self.state_groups,
            switch_groups: &self.switch_groups,
            routes: &self.routes,
            transition_rules: &self.transition_rules,
            stingers: &self.stingers,
            checksum_fnv1a: 0,
        };
        let bytes = serde_json::to_vec(&payload).map_err(|err| {
            AdaptiveMusicError::SerializationFailed {
                reason: err.to_string(),
            }
        })?;
        Ok(fnv1a_64(&bytes))
    }

    pub fn refresh_checksum(&mut self) -> Result<u64, AdaptiveMusicError> {
        self.validate()?;
        let checksum = self.compute_checksum()?;
        self.checksum_fnv1a = checksum;
        Ok(checksum)
    }

    pub fn with_computed_checksum(&self) -> Result<Self, AdaptiveMusicError> {
        let mut cloned = self.clone();
        cloned.refresh_checksum()?;
        Ok(cloned)
    }

    pub fn evaluate_rtpc_curve(
        binding: &RtpcLayerBinding,
        raw_value: f64,
        spec: &RtpcParameterSpec,
    ) -> Result<f64, AdaptiveMusicError> {
        binding.evaluate_with_spec(raw_value, spec)
    }

    pub fn resolve_target_segment(
        &self,
        active_states: &BTreeMap<StateGroupId, StateValueId>,
        active_switches: &BTreeMap<SwitchGroupId, SwitchValueId>,
    ) -> Option<SegmentId> {
        resolve_route_target_segment(&self.routes, active_states, active_switches)
    }

    pub fn match_transition_rule(
        &self,
        src: SegmentId,
        dst: SegmentId,
    ) -> Option<&TransitionRuleSpec> {
        match_best_transition_rule(&self.transition_rules, src, dst)
    }
}

pub fn encode_adaptive_music_json(
    doc: &AdaptiveMusicDocument,
) -> Result<String, AdaptiveMusicError> {
    doc.validate()?;
    let actual = doc.compute_checksum()?;
    if doc.checksum_fnv1a != 0 && doc.checksum_fnv1a != actual {
        return Err(AdaptiveMusicError::ChecksumMismatch {
            expected: doc.checksum_fnv1a,
            actual,
        });
    }
    let mut sealed = doc.clone();
    sealed.checksum_fnv1a = actual;
    serde_json::to_string(&sealed).map_err(|err| AdaptiveMusicError::SerializationFailed {
        reason: err.to_string(),
    })
}

pub fn decode_adaptive_music_json(json: &str) -> Result<AdaptiveMusicDocument, AdaptiveMusicError> {
    let doc: AdaptiveMusicDocument =
        serde_json::from_str(json).map_err(|err| AdaptiveMusicError::SerializationFailed {
            reason: err.to_string(),
        })?;
    doc.validate()?;
    let actual = doc.compute_checksum()?;
    if doc.checksum_fnv1a != actual {
        return Err(AdaptiveMusicError::ChecksumMismatch {
            expected: doc.checksum_fnv1a,
            actual,
        });
    }
    Ok(doc)
}

pub fn load_adaptive_music_from_project(
    project: &Project,
) -> Result<Option<AdaptiveMusicDocument>, AdaptiveMusicError> {
    let Some(raw) = project.extra_fields.get(ADAPTIVE_MUSIC_EXTENSION_KEY) else {
        return Ok(None);
    };
    let doc: AdaptiveMusicDocument = serde_json::from_value(raw.clone()).map_err(|err| {
        AdaptiveMusicError::SerializationFailed {
            reason: err.to_string(),
        }
    })?;
    doc.validate()?;
    let actual = doc.compute_checksum()?;
    if doc.checksum_fnv1a != actual {
        return Err(AdaptiveMusicError::ChecksumMismatch {
            expected: doc.checksum_fnv1a,
            actual,
        });
    }
    Ok(Some(doc))
}

pub fn save_adaptive_music_to_project(
    project: &mut Project,
    doc: &AdaptiveMusicDocument,
) -> Result<(), AdaptiveMusicError> {
    doc.validate()?;
    let actual = doc.compute_checksum()?;
    if doc.checksum_fnv1a != 0 && doc.checksum_fnv1a != actual {
        return Err(AdaptiveMusicError::ChecksumMismatch {
            expected: doc.checksum_fnv1a,
            actual,
        });
    }
    let mut sealed = doc.clone();
    sealed.checksum_fnv1a = actual;
    let value =
        serde_json::to_value(&sealed).map_err(|err| AdaptiveMusicError::SerializationFailed {
            reason: err.to_string(),
        })?;
    project
        .extra_fields
        .insert(ADAPTIVE_MUSIC_EXTENSION_KEY.to_string(), value);
    Ok(())
}
