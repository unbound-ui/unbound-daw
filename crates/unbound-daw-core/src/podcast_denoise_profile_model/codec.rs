use std::collections::BTreeMap;

use serde::Serialize;

use crate::podcast_denoise_profile_model::error::DenoiseProfileError;
use crate::podcast_denoise_profile_model::types::{
    DeliveryTargetSpec, PodcastDenoiseProfileSet, SpeakerNoiseProfile,
};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Serialize)]
struct CanonicalProfileSetView<'a> {
    schema_version: u32,
    project_title: &'a str,
    delivery_target: &'a DeliveryTargetSpec,
    profiles: &'a BTreeMap<String, SpeakerNoiseProfile>,
    chapter_titles: Vec<(u64, String)>,
}

fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

impl PodcastDenoiseProfileSet {
    pub fn to_canonical_json(&self) -> Result<String, DenoiseProfileError> {
        self.validate()?;
        let mut sorted_chapters = self.chapter_titles.clone();
        sorted_chapters
            .sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
        let view = CanonicalProfileSetView {
            schema_version: self.schema_version,
            project_title: &self.project_title,
            delivery_target: &self.delivery_target,
            profiles: &self.profiles,
            chapter_titles: sorted_chapters,
        };
        serde_json::to_string(&view).map_err(|err| DenoiseProfileError::CodecFailure {
            detail: err.to_string(),
        })
    }

    pub fn from_canonical_json(input: &str) -> Result<Self, DenoiseProfileError> {
        let decoded: Self =
            serde_json::from_str(input).map_err(|err| DenoiseProfileError::CodecFailure {
                detail: err.to_string(),
            })?;
        decoded.validate()?;
        Ok(decoded)
    }

    pub fn fnv1a_64_digest(&self) -> Result<u64, DenoiseProfileError> {
        let canonical = self.to_canonical_json()?;
        Ok(fnv1a_64_bytes(canonical.as_bytes()))
    }
}
