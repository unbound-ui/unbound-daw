use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::types::{
    PersistedSaturatorEnvelope, SATURATOR_EXTRA_FIELD_KEY, SATURATOR_SCHEMA_VERSION,
    SaturatorModelError, SaturatorStudioState,
};
use super::validation::normalize_zero;

fn canonicalize_state(state: &SaturatorStudioState) -> SaturatorStudioState {
    let mut canonical = state.clone();
    for engine in [&mut canonical.slot_a, &mut canonical.slot_b] {
        for split in &mut engine.split_hz {
            *split = normalize_zero(*split);
        }
        for band in &mut engine.bands {
            band.drive_db = normalize_zero(band.drive_db);
            band.bias_dc = normalize_zero(band.bias_dc);
            band.dynamics_depth = normalize_zero(band.dynamics_depth);
            band.env_attack_ms = normalize_zero(band.env_attack_ms);
            band.env_release_ms = normalize_zero(band.env_release_ms);
            band.ms_ratio = normalize_zero(band.ms_ratio);
            band.band_mix = normalize_zero(band.band_mix);
            band.output_trim_db = normalize_zero(band.output_trim_db);
        }
        engine.input_trim_db = normalize_zero(engine.input_trim_db);
        engine.output_trim_db = normalize_zero(engine.output_trim_db);
        engine.global_mix = normalize_zero(engine.global_mix);
    }
    canonical
}

impl SaturatorStudioState {
    pub fn to_envelope(&self) -> Result<PersistedSaturatorEnvelope, SaturatorModelError> {
        self.validate()?;
        let canonical = canonicalize_state(self);
        let payload_canonical_json = serde_json::to_string(&canonical)
            .map_err(|err| SaturatorModelError::InvalidJson(err.to_string()))?;
        let fnv1a_checksum = fnv1a_64(payload_canonical_json.as_bytes());
        Ok(PersistedSaturatorEnvelope {
            schema_version: canonical.schema_version,
            payload_canonical_json,
            fnv1a_checksum,
        })
    }

    pub fn from_envelope(env: &PersistedSaturatorEnvelope) -> Result<Self, SaturatorModelError> {
        if env.schema_version != SATURATOR_SCHEMA_VERSION {
            return Err(SaturatorModelError::UnsupportedSchemaVersion(
                env.schema_version,
            ));
        }
        let actual = fnv1a_64(env.payload_canonical_json.as_bytes());
        if actual != env.fnv1a_checksum {
            return Err(SaturatorModelError::ChecksumMismatch {
                expected: env.fnv1a_checksum,
                actual,
            });
        }
        let state: Self = serde_json::from_str(&env.payload_canonical_json)
            .map_err(|err| SaturatorModelError::InvalidJson(err.to_string()))?;
        state.validate()?;
        Ok(state)
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), SaturatorModelError> {
        let envelope = self.to_envelope()?;
        let value = serde_json::to_value(&envelope)
            .map_err(|err| SaturatorModelError::InvalidJson(err.to_string()))?;
        project
            .extra_fields
            .insert(SATURATOR_EXTRA_FIELD_KEY.to_owned(), value);
        Ok(())
    }

    pub fn load_from_project(project: &Project) -> Result<Option<Self>, SaturatorModelError> {
        let Some(value) = project.extra_fields.get(SATURATOR_EXTRA_FIELD_KEY) else {
            return Ok(None);
        };
        let envelope: PersistedSaturatorEnvelope = serde_json::from_value(value.clone())
            .map_err(|err| SaturatorModelError::InvalidJson(err.to_string()))?;
        Self::from_envelope(&envelope).map(Some)
    }
}
