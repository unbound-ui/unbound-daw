use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::error::AdaptiveMusicError;
use super::segment::{MusicSegmentSpec, SegmentId};
use super::transition::SyncPointPolicy;

pub const MIN_STINGER_DUCK_DB: f64 = -24.0;
pub const MAX_STINGER_DUCK_DB: f64 = 0.0;
pub const MIN_STINGER_DUCK_TIME_MS: f64 = 0.0;
pub const MAX_STINGER_DUCK_TIME_MS: f64 = 10_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StingerId(pub u32);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StingerRuleSpec {
    pub id: StingerId,
    pub name_zh: String,
    pub trigger_name_zh: String,
    pub segment_id: SegmentId,
    pub sync_policy: SyncPointPolicy,
    pub duck_main_db: f64,
    pub duck_attack_ms: f64,
    pub duck_release_ms: f64,
    pub allow_retrigger: bool,
}

impl StingerRuleSpec {
    pub fn validate(
        &self,
        segments: &BTreeMap<SegmentId, MusicSegmentSpec>,
    ) -> Result<(), AdaptiveMusicError> {
        if self.name_zh.trim().is_empty() {
            return Err(AdaptiveMusicError::EmptyStingerName {
                stinger_id: self.id,
            });
        }
        if self.trigger_name_zh.trim().is_empty() {
            return Err(AdaptiveMusicError::EmptyStingerTriggerName {
                stinger_id: self.id,
            });
        }
        if !segments.contains_key(&self.segment_id) {
            return Err(AdaptiveMusicError::UnknownStingerSegment {
                stinger_id: self.id,
                segment_id: self.segment_id,
            });
        }
        self.sync_policy.validate("stinger.sync_policy")?;
        validate_finite_range(
            self.duck_main_db,
            MIN_STINGER_DUCK_DB,
            MAX_STINGER_DUCK_DB,
            "stinger.duck_main_db",
        )?;
        validate_finite_range(
            self.duck_attack_ms,
            MIN_STINGER_DUCK_TIME_MS,
            MAX_STINGER_DUCK_TIME_MS,
            "stinger.duck_attack_ms",
        )?;
        validate_finite_range(
            self.duck_release_ms,
            MIN_STINGER_DUCK_TIME_MS,
            MAX_STINGER_DUCK_TIME_MS,
            "stinger.duck_release_ms",
        )?;
        Ok(())
    }
}

pub fn validate_stingers(
    stingers: &BTreeMap<StingerId, StingerRuleSpec>,
    segments: &BTreeMap<SegmentId, MusicSegmentSpec>,
) -> Result<(), AdaptiveMusicError> {
    for (&key, spec) in stingers {
        if key != spec.id {
            return Err(AdaptiveMusicError::StingerKeyMismatch {
                key,
                field: spec.id,
            });
        }
        spec.validate(segments)?;
    }
    Ok(())
}

fn validate_finite_range(
    value: f64,
    min: f64,
    max: f64,
    field: &'static str,
) -> Result<(), AdaptiveMusicError> {
    if !value.is_finite() {
        return Err(AdaptiveMusicError::NonFiniteValue { field });
    }
    if !(min..=max).contains(&value) {
        return Err(AdaptiveMusicError::ValueOutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}
