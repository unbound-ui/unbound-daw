use thiserror::Error;

#[derive(Debug, Error)]
pub enum OnboardingJourneyError {
    #[error("unsupported onboarding schema version: expected {expected}, found {found}")]
    UnsupportedSchemaVersion { expected: u32, found: u32 },

    #[error("failed to serialize onboarding state: {0}")]
    Serialize(String),

    #[error("failed to deserialize onboarding state: {0}")]
    Deserialize(String),

    #[error("unknown onboarding step id: {0}")]
    UnknownStepId(String),
}
