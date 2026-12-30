use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::tonewheel_organ_model::types::{
    ORGAN_EXTRA_FIELD_KEY, ORGAN_SCHEMA_VERSION, OrganEngineState, OrganModelError,
    OrganStudioState, PersistedOrganEnvelope, RotaryCabinetConfig,
};
use crate::tonewheel_organ_model::validation::normalize_zero;

fn canonicalize_rotary_zeros(rotary: &mut RotaryCabinetConfig) {
    rotary.horn_slow_rpm = normalize_zero(rotary.horn_slow_rpm);
    rotary.horn_fast_rpm = normalize_zero(rotary.horn_fast_rpm);
    rotary.drum_slow_rpm = normalize_zero(rotary.drum_slow_rpm);
    rotary.drum_fast_rpm = normalize_zero(rotary.drum_fast_rpm);
    rotary.horn_accel_sec = normalize_zero(rotary.horn_accel_sec);
    rotary.horn_decel_sec = normalize_zero(rotary.horn_decel_sec);
    rotary.drum_accel_sec = normalize_zero(rotary.drum_accel_sec);
    rotary.drum_decel_sec = normalize_zero(rotary.drum_decel_sec);
    rotary.crossover_hz = normalize_zero(rotary.crossover_hz);
    rotary.mic_angle_deg = normalize_zero(rotary.mic_angle_deg);
    rotary.mic_distance_m = normalize_zero(rotary.mic_distance_m);
    rotary.room_reflection = normalize_zero(rotary.room_reflection);
    rotary.wet_mix = normalize_zero(rotary.wet_mix);
}

fn canonicalize_engine_zeros(engine: &mut OrganEngineState) {
    engine.key_click_level = normalize_zero(engine.key_click_level);
    engine.tonewheel_leakage = normalize_zero(engine.tonewheel_leakage);
    engine.condition_age = normalize_zero(engine.condition_age);
    engine.tube_drive_db = normalize_zero(engine.tube_drive_db);
    engine.swell_pedal = normalize_zero(engine.swell_pedal);
    canonicalize_rotary_zeros(&mut engine.rotary);
    engine.output_trim_db = normalize_zero(engine.output_trim_db);
}

impl OrganStudioState {
    pub fn to_envelope(&self) -> Result<PersistedOrganEnvelope, OrganModelError> {
        self.validate()?;
        let mut canonical = self.clone();
        canonicalize_engine_zeros(&mut canonical.slot_a);
        canonicalize_engine_zeros(&mut canonical.slot_b);
        let payload_canonical_json = serde_json::to_string(&canonical)
            .map_err(|err| OrganModelError::SerializationFailed(err.to_string()))?;
        let fnv1a_checksum = fnv1a_64(payload_canonical_json.as_bytes());
        Ok(PersistedOrganEnvelope {
            schema_version: ORGAN_SCHEMA_VERSION,
            payload_canonical_json,
            fnv1a_checksum,
        })
    }

    pub fn from_envelope(env: &PersistedOrganEnvelope) -> Result<Self, OrganModelError> {
        if env.schema_version != ORGAN_SCHEMA_VERSION {
            return Err(OrganModelError::UnsupportedSchemaVersion(
                env.schema_version,
            ));
        }
        let actual = fnv1a_64(env.payload_canonical_json.as_bytes());
        if actual != env.fnv1a_checksum {
            return Err(OrganModelError::ChecksumMismatch {
                expected: env.fnv1a_checksum,
                actual,
            });
        }
        let state: Self = serde_json::from_str(&env.payload_canonical_json)
            .map_err(|_| OrganModelError::InvalidEnvelopeFormat)?;
        state.validate()?;
        Ok(state)
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), OrganModelError> {
        let envelope = self.to_envelope()?;
        let value = serde_json::to_value(&envelope)
            .map_err(|err| OrganModelError::SerializationFailed(err.to_string()))?;
        project
            .extra_fields
            .insert(ORGAN_EXTRA_FIELD_KEY.to_string(), value);
        Ok(())
    }

    pub fn load_from_project(project: &Project) -> Result<Option<Self>, OrganModelError> {
        let Some(raw) = project.extra_fields.get(ORGAN_EXTRA_FIELD_KEY) else {
            return Ok(None);
        };
        let envelope: PersistedOrganEnvelope = serde_json::from_value(raw.clone())
            .map_err(|_| OrganModelError::InvalidEnvelopeFormat)?;
        let state = Self::from_envelope(&envelope)?;
        Ok(Some(state))
    }
}
