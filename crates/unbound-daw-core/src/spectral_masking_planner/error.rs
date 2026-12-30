use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MaskingPlannerError {
    #[error("profile '{track}' has zero valid analysis frames")]
    EmptyProfileFrames { track: &'static str },
    #[error("profile '{track}' field '{field}' at band {band_index} is non-finite")]
    NonFiniteProfileValue {
        track: &'static str,
        field: &'static str,
        band_index: usize,
    },
    #[error("invalid planner config field '{field}'")]
    InvalidConfigValue { field: &'static str },
}
