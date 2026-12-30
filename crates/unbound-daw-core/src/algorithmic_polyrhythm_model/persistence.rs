use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::harmony_variation::{
    AlgorithmicLaneSpec, ChordProgressionSlot, ScaleConstraintSpec, VariationSlotId,
    VariationSnapshot,
};
use super::{EXTRA_FIELD_KEY, MAX_POLYRHYTHM_LANES, ModelValidationError, SCHEMA_VERSION};

const DEFAULT_MASTER_SEED: u64 = 0x504F_4C59_4745_4E31;

const fn default_schema_version() -> u32 {
    SCHEMA_VERSION
}

const fn default_master_seed() -> u64 {
    DEFAULT_MASTER_SEED
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlgorithmicPolyrhythmStudioState {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub active_slot: VariationSlotId,
    #[serde(default = "default_master_seed")]
    pub master_seed: u64,
    #[serde(default)]
    pub lanes: Vec<AlgorithmicLaneSpec>,
    #[serde(default)]
    pub scale: ScaleConstraintSpec,
    #[serde(default)]
    pub chord_progression: Vec<ChordProgressionSlot>,
    #[serde(default)]
    pub variations: BTreeMap<VariationSlotId, VariationSnapshot>,
}

impl Default for AlgorithmicPolyrhythmStudioState {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            active_slot: VariationSlotId::A,
            master_seed: DEFAULT_MASTER_SEED,
            lanes: vec![AlgorithmicLaneSpec::new(0, "Lane 1")],
            scale: ScaleConstraintSpec::default(),
            chord_progression: Vec::new(),
            variations: BTreeMap::new(),
        }
    }
}

impl AlgorithmicPolyrhythmStudioState {
    pub fn validate(&self) -> Result<(), ModelValidationError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(ModelValidationError::UnsupportedSchemaVersion {
                found: self.schema_version,
                supported: SCHEMA_VERSION,
            });
        }
        if self.lanes.len() > MAX_POLYRHYTHM_LANES {
            return Err(ModelValidationError::TooManyLanes {
                count: self.lanes.len(),
                max: MAX_POLYRHYTHM_LANES,
            });
        }
        let mut seen_ids = BTreeSet::new();
        for lane in &self.lanes {
            if !seen_ids.insert(lane.lane_id) {
                return Err(ModelValidationError::DuplicateLaneId {
                    lane_id: lane.lane_id,
                });
            }
            lane.validate()?;
        }
        self.scale.validate()?;
        for chord in &self.chord_progression {
            chord.validate()?;
        }
        for (&slot_key, snapshot) in &self.variations {
            if snapshot.slot != slot_key {
                return Err(ModelValidationError::VariationSlotMismatch {
                    expected: slot_key,
                    found: snapshot.slot,
                });
            }
            snapshot.validate()?;
        }
        Ok(())
    }

    pub fn normalized(&self) -> Result<Self, ModelValidationError> {
        self.validate()?;
        let mut cloned = self.clone();
        let mut normalized_lanes = Vec::with_capacity(self.lanes.len());
        for lane in &self.lanes {
            normalized_lanes.push(lane.normalized()?);
        }
        cloned.lanes = normalized_lanes;

        let mut normalized_variations = BTreeMap::new();
        for (&slot, snapshot) in &self.variations {
            normalized_variations.insert(slot, snapshot.normalized()?);
        }
        cloned.variations = normalized_variations;
        Ok(cloned)
    }

    pub fn capture_variation(&mut self, slot: VariationSlotId) -> Result<(), ModelValidationError> {
        let normalized = self.normalized()?;
        let snapshot = VariationSnapshot {
            slot,
            master_seed: normalized.master_seed,
            lanes: normalized.lanes,
            scale: normalized.scale,
            chord_progression: normalized.chord_progression,
        };
        self.variations.insert(slot, snapshot);
        Ok(())
    }

    pub fn recall_variation(
        &mut self,
        slot: VariationSlotId,
    ) -> Result<bool, ModelValidationError> {
        let Some(snapshot) = self.variations.get(&slot).cloned() else {
            return Ok(false);
        };
        let normalized = snapshot.normalized()?;
        self.active_slot = slot;
        self.master_seed = normalized.master_seed;
        self.lanes = normalized.lanes;
        self.scale = normalized.scale;
        self.chord_progression = normalized.chord_progression;
        Ok(true)
    }

    pub fn to_extra_field_value(&self) -> Result<serde_json::Value, ModelValidationError> {
        let normalized = self.normalized()?;
        serde_json::to_value(&normalized)
            .map_err(|err| ModelValidationError::SerializationError(err.to_string()))
    }

    pub fn from_extra_field_value(value: &serde_json::Value) -> Result<Self, ModelValidationError> {
        if value.is_null() {
            return Ok(Self::default());
        }
        let Some(obj) = value.as_object() else {
            return Err(ModelValidationError::DeserializationError(
                "expected json object for algorithmic_polyrhythm_v1".to_string(),
            ));
        };
        if let Some(version_val) = obj.get("schema_version") {
            let Some(version_u64) = version_val.as_u64() else {
                return Err(ModelValidationError::DeserializationError(
                    "schema_version must be an unsigned integer".to_string(),
                ));
            };
            let version_u32 = u32::try_from(version_u64).unwrap_or(u32::MAX);
            if version_u32 != SCHEMA_VERSION {
                return Err(ModelValidationError::UnsupportedSchemaVersion {
                    found: version_u32,
                    supported: SCHEMA_VERSION,
                });
            }
        }
        let decoded: Self = serde_json::from_value(value.clone())
            .map_err(|err| ModelValidationError::DeserializationError(err.to_string()))?;
        decoded.normalized()
    }

    pub fn write_to_project(&self, project: &mut Project) -> Result<(), ModelValidationError> {
        let value = self.to_extra_field_value()?;
        project
            .extra_fields
            .insert(EXTRA_FIELD_KEY.to_string(), value);
        Ok(())
    }

    pub fn read_from_project(project: &Project) -> Result<Self, ModelValidationError> {
        match project.extra_fields.get(EXTRA_FIELD_KEY) {
            Some(value) => Self::from_extra_field_value(value),
            None => Ok(Self::default()),
        }
    }

    pub fn canonical_json_bytes(&self) -> Result<Vec<u8>, ModelValidationError> {
        let normalized = self.normalized()?;
        serde_json::to_vec(&normalized)
            .map_err(|err| ModelValidationError::SerializationError(err.to_string()))
    }

    pub fn canonical_state_fingerprint(&self) -> Result<u64, ModelValidationError> {
        let bytes = self.canonical_json_bytes()?;
        Ok(fnv1a_64(&bytes))
    }
}
