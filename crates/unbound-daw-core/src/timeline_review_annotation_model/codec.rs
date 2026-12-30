use crate::timeline_review_annotation_model::types::{AnnotationDocument, AnnotationModelError};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

impl AnnotationDocument {
    pub fn canonical_json(&self) -> Result<String, AnnotationModelError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| AnnotationModelError::MalformedJson(err.to_string()))
    }

    pub fn from_canonical_json(input: &str) -> Result<Self, AnnotationModelError> {
        let decoded: Self = serde_json::from_str(input)
            .map_err(|err| AnnotationModelError::MalformedJson(err.to_string()))?;
        decoded.validate()?;
        Ok(decoded)
    }

    pub fn fnv1a_hex(&self) -> Result<String, AnnotationModelError> {
        let canonical = self.canonical_json()?;
        let hash = fnv1a_64_bytes(canonical.as_bytes());
        Ok(format!("{hash:016x}"))
    }
}
