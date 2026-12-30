use std::collections::BTreeMap;

use crate::onboarding_journey_engine::error::OnboardingJourneyError;
use crate::onboarding_journey_engine::journey::{
    ONBOARDING_JOURNEY_EXT_KEY, ONBOARDING_SCHEMA_V1, OnboardingJourneyState,
};
use crate::onboarding_journey_engine::steps::default_onboarding_steps;

pub fn validate_onboarding_state(
    state: &OnboardingJourneyState,
) -> Result<(), OnboardingJourneyError> {
    if state.schema_version != ONBOARDING_SCHEMA_V1 {
        return Err(OnboardingJourneyError::UnsupportedSchemaVersion {
            expected: ONBOARDING_SCHEMA_V1,
            found: state.schema_version,
        });
    }
    Ok(())
}

pub fn save_onboarding_state(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    state: &OnboardingJourneyState,
) -> Result<(), OnboardingJourneyError> {
    validate_onboarding_state(state)?;
    let value = serde_json::to_value(state)
        .map_err(|err| OnboardingJourneyError::Serialize(err.to_string()))?;
    extra_fields.insert(ONBOARDING_JOURNEY_EXT_KEY.to_owned(), value);
    Ok(())
}

pub fn load_onboarding_state(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<Option<OnboardingJourneyState>, OnboardingJourneyError> {
    let Some(raw) = extra_fields.get(ONBOARDING_JOURNEY_EXT_KEY) else {
        return Ok(None);
    };
    let state: OnboardingJourneyState = serde_json::from_value(raw.clone())
        .map_err(|err| OnboardingJourneyError::Deserialize(err.to_string()))?;
    validate_onboarding_state(&state)?;
    Ok(Some(state))
}

pub fn reset_onboarding_in_extra_fields(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
) -> Result<OnboardingJourneyState, OnboardingJourneyError> {
    let catalog = default_onboarding_steps();
    let fresh = OnboardingJourneyState::new_default_for_catalog(&catalog);
    save_onboarding_state(extra_fields, &fresh)?;
    Ok(fresh)
}
