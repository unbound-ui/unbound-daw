use super::error::BreathTrimPlanError;
use super::types::{
    BREATH_TRIM_PLAN_SCHEMA_VERSION, BreathTrimPlan, BreathTrimPolicy, MAX_CROSSFADE_MS,
    MAX_TRIM_MARKERS, TrimAction, TrimCandidateKind, TrimCandidateMarker,
};

fn validate_policy(policy: &BreathTrimPolicy) -> Result<(), BreathTrimPlanError> {
    if policy.min_gap_keep_ms > policy.max_silence_ms {
        return Err(BreathTrimPlanError::InvalidWindowBounds {
            min_ms: policy.min_gap_keep_ms,
            max_ms: policy.max_silence_ms,
        });
    }
    if policy.crossfade_ms > MAX_CROSSFADE_MS {
        return Err(BreathTrimPlanError::InvalidCrossfadeMs {
            crossfade_ms: policy.crossfade_ms,
        });
    }
    Ok(())
}

fn validate_markers(markers: &[TrimCandidateMarker]) -> Result<(), BreathTrimPlanError> {
    if markers.len() > MAX_TRIM_MARKERS {
        return Err(BreathTrimPlanError::TooManyMarkers {
            count: markers.len(),
            max: MAX_TRIM_MARKERS,
        });
    }
    for marker in markers {
        if marker.start_ms >= marker.end_ms {
            return Err(BreathTrimPlanError::InvalidSpan {
                start_ms: marker.start_ms,
                end_ms: marker.end_ms,
            });
        }
    }
    Ok(())
}

fn compute_total_saved_ms(markers: &[TrimCandidateMarker]) -> u64 {
    let mut total: u64 = 0;
    for marker in markers {
        if marker.action == TrimAction::RippleTrim {
            total = total.saturating_add(marker.end_ms.saturating_sub(marker.start_ms));
        }
    }
    total
}

fn mark_overlapping_speakers(markers: &mut [TrimCandidateMarker]) {
    let len = markers.len();
    let mut exempt_flags = vec![false; len];
    for i in 0..len {
        for j in (i + 1)..len {
            if markers[j].start_ms >= markers[i].end_ms {
                break;
            }
            if markers[i].speaker_id != markers[j].speaker_id {
                exempt_flags[i] = true;
                exempt_flags[j] = true;
            }
        }
    }
    for (marker, is_overlap) in markers.iter_mut().zip(exempt_flags) {
        if is_overlap {
            marker.action = TrimAction::Exempt;
        }
    }
}

pub fn build_breath_trim_plan(
    policy: BreathTrimPolicy,
    raw_candidates: &[TrimCandidateMarker],
) -> Result<BreathTrimPlan, BreathTrimPlanError> {
    validate_policy(&policy)?;
    validate_markers(raw_candidates)?;

    let mut markers = raw_candidates.to_vec();
    markers.sort_by(|lhs, rhs| {
        lhs.start_ms
            .cmp(&rhs.start_ms)
            .then_with(|| lhs.end_ms.cmp(&rhs.end_ms))
            .then_with(|| lhs.track_id.cmp(&rhs.track_id))
            .then_with(|| lhs.marker_id.cmp(&rhs.marker_id))
    });

    let min_gap = u64::from(policy.min_gap_keep_ms);
    let crossfade = u64::from(policy.crossfade_ms);

    for marker in &mut markers {
        if policy.exempt_speaker_ids.contains(&marker.speaker_id) {
            marker.action = TrimAction::Exempt;
            continue;
        }
        let duration_ms = marker.end_ms.saturating_sub(marker.start_ms);
        if marker.action == TrimAction::Exempt {
            continue;
        }
        if marker.kind == TrimCandidateKind::LongSilence && duration_ms <= min_gap {
            marker.action = TrimAction::Exempt;
            continue;
        }
        if marker.action == TrimAction::RippleTrim {
            if duration_ms < min_gap {
                marker.action = TrimAction::Exempt;
            } else if duration_ms <= crossfade {
                marker.action = TrimAction::Attenuate;
            }
        }
    }

    if policy.preserve_speaker_overlap {
        mark_overlapping_speakers(&mut markers);
    }

    let total_saved_ms = compute_total_saved_ms(&markers);

    Ok(BreathTrimPlan {
        schema_version: BREATH_TRIM_PLAN_SCHEMA_VERSION,
        policy,
        markers,
        total_saved_ms,
    })
}

pub fn set_marker_action(plan: &mut BreathTrimPlan, marker_id: u64, action: TrimAction) -> bool {
    let mut updated = false;
    for marker in &mut plan.markers {
        if marker.marker_id == marker_id {
            marker.action = action;
            updated = true;
            break;
        }
    }
    if updated {
        plan.total_saved_ms = compute_total_saved_ms(&plan.markers);
    }
    updated
}

pub fn encode_breath_trim_plan_json(plan: &BreathTrimPlan) -> Result<String, BreathTrimPlanError> {
    serde_json::to_string_pretty(plan).map_err(|err| BreathTrimPlanError::CodecFailure {
        detail: err.to_string(),
    })
}

pub fn decode_breath_trim_plan_json(input: &str) -> Result<BreathTrimPlan, BreathTrimPlanError> {
    let mut plan: BreathTrimPlan =
        serde_json::from_str(input).map_err(|err| BreathTrimPlanError::CodecFailure {
            detail: err.to_string(),
        })?;
    if plan.schema_version != BREATH_TRIM_PLAN_SCHEMA_VERSION {
        return Err(BreathTrimPlanError::CodecFailure {
            detail: format!(
                "不支持的计划版本：期望 {BREATH_TRIM_PLAN_SCHEMA_VERSION}，实际 {}",
                plan.schema_version
            ),
        });
    }
    validate_policy(&plan.policy)?;
    validate_markers(&plan.markers)?;
    plan.total_saved_ms = compute_total_saved_ms(&plan.markers);
    Ok(plan)
}
