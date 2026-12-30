use crate::hearing_audiogram_profile_model::error::AudiogramModelError;
use crate::hearing_audiogram_profile_model::types::{HearingProfileLibrary, validate_library};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x100000001b3;

impl HearingProfileLibrary {
    pub fn to_canonical_json(&self) -> Result<String, AudiogramModelError> {
        validate_library(self)?;
        serde_json::to_string(self)
            .map_err(|err| AudiogramModelError::CodecFailure(err.to_string()))
    }

    pub fn from_canonical_json(raw: &str) -> Result<Self, AudiogramModelError> {
        let library: Self = serde_json::from_str(raw)
            .map_err(|err| AudiogramModelError::CodecFailure(err.to_string()))?;
        validate_library(&library)?;
        Ok(library)
    }

    pub fn fnv1a_64_digest(&self) -> Result<u64, AudiogramModelError> {
        let canonical = self.to_canonical_json()?;
        let mut hash = FNV1A_64_OFFSET_BASIS;
        for byte in canonical.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV1A_64_PRIME);
        }
        Ok(hash)
    }
}
