use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::error::AdaptiveMusicError;
use super::segment::{MusicSegmentSpec, SegmentId};

pub const MIN_TRANSITION_FADE_MS: f64 = 0.0;
pub const MAX_TRANSITION_FADE_MS: f64 = 60_000.0;
pub const MIN_TRANSITION_OFFSET_MS: f64 = -60_000.0;
pub const MAX_TRANSITION_OFFSET_MS: f64 = 60_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyncPointPolicy {
    Immediate,
    NextBeat,
    NextBar,
    EntryCue,
    ExitCue,
    GridTicks(u64),
    CustomCue(u32),
}

impl SyncPointPolicy {
    pub fn validate(self, context: &'static str) -> Result<(), AdaptiveMusicError> {
        if let Self::GridTicks(0) = self {
            return Err(AdaptiveMusicError::InvalidSyncPolicyGrid {
                context,
                grid_ticks: 0,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrossfadeCurveKind {
    EqualPowerCosSin,
    Linear,
    Logarithmic,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SegmentMatcher {
    Any,
    Specific(SegmentId),
}

impl SegmentMatcher {
    pub fn matches(self, segment_id: SegmentId) -> bool {
        match self {
            Self::Any => true,
            Self::Specific(expected) => expected == segment_id,
        }
    }

    pub fn is_specific(self) -> bool {
        matches!(self, Self::Specific(_))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionFadeSpec {
    pub source_fade_out_ms: f64,
    pub source_fade_offset_ms: f64,
    pub dest_fade_in_ms: f64,
    pub dest_fade_offset_ms: f64,
    pub curve: CrossfadeCurveKind,
    pub play_source_post_exit: bool,
    pub play_dest_pre_entry: bool,
}

impl TransitionFadeSpec {
    pub fn validate(&self) -> Result<(), AdaptiveMusicError> {
        validate_finite_range(
            self.source_fade_out_ms,
            MIN_TRANSITION_FADE_MS,
            MAX_TRANSITION_FADE_MS,
            "transition_fade.source_fade_out_ms",
        )?;
        validate_finite_range(
            self.source_fade_offset_ms,
            MIN_TRANSITION_OFFSET_MS,
            MAX_TRANSITION_OFFSET_MS,
            "transition_fade.source_fade_offset_ms",
        )?;
        validate_finite_range(
            self.dest_fade_in_ms,
            MIN_TRANSITION_FADE_MS,
            MAX_TRANSITION_FADE_MS,
            "transition_fade.dest_fade_in_ms",
        )?;
        validate_finite_range(
            self.dest_fade_offset_ms,
            MIN_TRANSITION_OFFSET_MS,
            MAX_TRANSITION_OFFSET_MS,
            "transition_fade.dest_fade_offset_ms",
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionRuleSpec {
    pub rule_id: u32,
    pub priority: u16,
    pub source: SegmentMatcher,
    pub destination: SegmentMatcher,
    pub sync_policy: SyncPointPolicy,
    pub fade: TransitionFadeSpec,
    pub transition_segment_id: Option<SegmentId>,
    pub destination_jump_cue: Option<u32>,
}

impl TransitionRuleSpec {
    pub fn specificity_rank(&self) -> u8 {
        match (self.source.is_specific(), self.destination.is_specific()) {
            (true, true) => 3,
            (true, false) => 2,
            (false, true) => 1,
            (false, false) => 0,
        }
    }

    pub fn matches(&self, src: SegmentId, dst: SegmentId) -> bool {
        self.source.matches(src) && self.destination.matches(dst)
    }
}

pub fn validate_transition_rules(
    rules: &[TransitionRuleSpec],
    segments: &BTreeMap<SegmentId, MusicSegmentSpec>,
) -> Result<(), AdaptiveMusicError> {
    let mut seen_ids = BTreeSet::new();
    for rule in rules {
        if !seen_ids.insert(rule.rule_id) {
            return Err(AdaptiveMusicError::DuplicateTransitionRuleId {
                rule_id: rule.rule_id,
            });
        }
        if let SegmentMatcher::Specific(segment_id) = rule.source
            && !segments.contains_key(&segment_id)
        {
            return Err(AdaptiveMusicError::UnknownTransitionSegment {
                rule_id: rule.rule_id,
                segment_id,
            });
        }
        if let SegmentMatcher::Specific(segment_id) = rule.destination
            && !segments.contains_key(&segment_id)
        {
            return Err(AdaptiveMusicError::UnknownTransitionSegment {
                rule_id: rule.rule_id,
                segment_id,
            });
        }
        if let Some(bridge_id) = rule.transition_segment_id
            && !segments.contains_key(&bridge_id)
        {
            return Err(AdaptiveMusicError::UnknownTransitionSegment {
                rule_id: rule.rule_id,
                segment_id: bridge_id,
            });
        }
        rule.sync_policy.validate("transition_rule.sync_policy")?;
        rule.fade.validate()?;
        if let Some(cue_tag_id) = rule.destination_jump_cue
            && let SegmentMatcher::Specific(dst_id) = rule.destination
            && let Some(dst_segment) = segments.get(&dst_id)
            && !dst_segment.has_custom_cue(cue_tag_id)
        {
            return Err(AdaptiveMusicError::UnknownDestinationJumpCue {
                rule_id: rule.rule_id,
                segment_id: dst_id,
                cue_tag_id,
            });
        }
    }
    Ok(())
}

pub fn match_best_transition_rule(
    rules: &[TransitionRuleSpec],
    src: SegmentId,
    dst: SegmentId,
) -> Option<&TransitionRuleSpec> {
    let mut best: Option<&TransitionRuleSpec> = None;
    for rule in rules {
        if !rule.matches(src, dst) {
            continue;
        }
        let replace = match best {
            None => true,
            Some(current) => {
                let candidate_key = (
                    rule.specificity_rank(),
                    rule.priority,
                    std::cmp::Reverse(rule.rule_id),
                );
                let current_key = (
                    current.specificity_rank(),
                    current.priority,
                    std::cmp::Reverse(current.rule_id),
                );
                candidate_key > current_key
            }
        };
        if replace {
            best = Some(rule);
        }
    }
    best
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
