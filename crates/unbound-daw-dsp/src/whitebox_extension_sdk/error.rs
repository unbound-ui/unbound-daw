use thiserror::Error;

#[derive(Clone, Debug, Eq, PartialEq, Error)]
pub enum ExtensionSdkError {
    #[error("extension parameter count {count} exceeds maximum {max}")]
    TooManyParams { count: usize, max: usize },
    #[error("duplicate parameter id {0}")]
    DuplicateParamId(u32),
    #[error("duplicate parameter slug '{0}'")]
    DuplicateParamSlug(String),
    #[error("empty parameter slug for parameter id {0}")]
    EmptyParamSlug(u32),
    #[error("empty parameter label for parameter id {0}")]
    EmptyParamLabel(u32),
    #[error("non-finite parameter bound for parameter id {param_id}")]
    NonFiniteParamBound { param_id: u32 },
    #[error("invalid parameter range for parameter id {param_id}")]
    InvalidParamRange { param_id: u32 },
    #[error("default value out of range for parameter id {param_id}")]
    DefaultOutOfRange { param_id: u32 },
    #[error("logarithmic parameter requires strictly positive minimum for parameter id {param_id}")]
    InvalidLogRange { param_id: u32 },
    #[error("empty extension id")]
    EmptyExtensionId,
    #[error("invalid extension id '{0}'")]
    InvalidExtensionId(String),
    #[error("empty extension display name")]
    EmptyDisplayName,
    #[error("empty extension version")]
    EmptyVersion,
    #[error("empty extension author")]
    EmptyAuthor,
    #[error("unsupported sdk api version {found}, expected {expected}")]
    UnsupportedApiVersion { found: u32, expected: u32 },
    #[error("invalid payload sha256 hex digest")]
    InvalidPayloadDigest,
    #[error("empty signing key id")]
    EmptyKeyId,
    #[error("invalid ed25519 signature hex")]
    InvalidSignatureHex,
    #[error("manifest param_count {manifest} does not match actual count {actual}")]
    ParamCountMismatch { manifest: usize, actual: usize },
    #[error("invalid sample rate")]
    InvalidSampleRate,
    #[error("invalid block size")]
    InvalidBlockSize,
    #[error("invalid total frames")]
    InvalidTotalFrames,
}
