use super::error::AdCaptionModelError;
use super::types::AudioDescriptionCaptionProject;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

impl AudioDescriptionCaptionProject {
    pub fn to_canonical_json(&self) -> Result<String, AdCaptionModelError> {
        self.validate_structure()?;
        serde_json::to_string(self)
            .map_err(|err| AdCaptionModelError::CodecFailure(err.to_string()))
    }

    pub fn from_canonical_json(raw: &str) -> Result<Self, AdCaptionModelError> {
        let project: Self = serde_json::from_str(raw)
            .map_err(|err| AdCaptionModelError::CodecFailure(err.to_string()))?;
        project.validate_structure()?;
        Ok(project)
    }

    pub fn fnv1a_64_digest(&self) -> Result<u64, AdCaptionModelError> {
        let canonical = self.to_canonical_json()?;
        let mut hash = FNV1A_64_OFFSET_BASIS;
        for byte in canonical.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV1A_64_PRIME);
        }
        Ok(hash)
    }
}
