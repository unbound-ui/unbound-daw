use crate::adr_dialogue_sync_model::error::AdrSyncError;
use crate::adr_dialogue_sync_model::types::{
    AdrBeepCadence, AdrBeepEvent, AdrCueEntry, AdrCueId, AdrCueStatus, AdrSessionState,
    AdrTakeId, AdrTakeRecord, MAX_ADR_CUES_PER_SESSION, MAX_LIP_SYNC_TOLERANCE_SAMPLES,
    MAX_TAKES_PER_CUE, MAX_TAKE_RATING,
};

pub fn validate_lip_sync_offset(offset: i64) -> Result<(), AdrSyncError> {
    if offset.unsigned_abs() > MAX_LIP_SYNC_TOLERANCE_SAMPLES {
        return Err(AdrSyncError::LipSyncOffsetOutOfRange {
            offset,
            max: MAX_LIP_SYNC_TOLERANCE_SAMPLES,
        });
    }
    Ok(())
}

pub fn validate_take_record(take: &AdrTakeRecord) -> Result<(), AdrSyncError> {
    validate_lip_sync_offset(take.lip_sync_offset_samples)?;
    if take.rating > MAX_TAKE_RATING {
        return Err(AdrSyncError::Codec(format!(
            "镜次评分超出范围: rating={}, max={MAX_TAKE_RATING}",
            take.rating
        )));
    }
    Ok(())
}

pub fn validate_adr_cue(cue: &AdrCueEntry) -> Result<(), AdrSyncError> {
    if cue.in_samples >= cue.out_samples {
        return Err(AdrSyncError::InvalidSpan {
            in_samples: cue.in_samples,
            out_samples: cue.out_samples,
        });
    }
    if !cue.tc_in.is_valid() || !cue.tc_out.is_valid() {
        return Err(AdrSyncError::Codec("时间码格式非法".to_string()));
    }
    if cue.tc_in.rate != cue.tc_out.rate {
        return Err(AdrSyncError::Codec("入点与出点时间码帧率不一致".to_string()));
    }
    if cue.takes.len() > MAX_TAKES_PER_CUE {
        return Err(AdrSyncError::TakeCapacityExceeded {
            max: MAX_TAKES_PER_CUE,
        });
    }
    for take in cue.takes.values() {
        validate_take_record(take)?;
    }
    if let Some(active_id) = cue.active_take_id
        && !cue.takes.contains_key(&active_id)
    {
        return Err(AdrSyncError::TakeNotFound {
            cue: cue.cue_id,
            take: active_id,
        });
    }
    Ok(())
}

pub fn plan_beep_events(
    cue: &AdrCueEntry,
    sample_rate_hz: u32,
) -> Result<Vec<AdrBeepEvent>, AdrSyncError> {
    validate_adr_cue(cue)?;
    if sample_rate_hz == 0 {
        return Err(AdrSyncError::Codec("采样率必须大于零".to_string()));
    }
    let interval = u64::from(sample_rate_hz);
    match cue.cadence {
        AdrBeepCadence::ThreeBeepOneSecond => {
            let lead = interval.checked_mul(3).ok_or(AdrSyncError::InvalidSpan {
                in_samples: cue.in_samples,
                out_samples: cue.out_samples,
            })?;
            let first = cue.in_samples.checked_sub(lead).ok_or(AdrSyncError::InvalidSpan {
                in_samples: cue.in_samples,
                out_samples: cue.out_samples,
            })?;
            let second = first.checked_add(interval).ok_or(AdrSyncError::InvalidSpan {
                in_samples: cue.in_samples,
                out_samples: cue.out_samples,
            })?;
            let third = second.checked_add(interval).ok_or(AdrSyncError::InvalidSpan {
                in_samples: cue.in_samples,
                out_samples: cue.out_samples,
            })?;
            Ok(vec![
                AdrBeepEvent {
                    cue_id: cue.cue_id,
                    trigger_samples: first,
                    beep_index: 1,
                    is_record_in_boundary: false,
                },
                AdrBeepEvent {
                    cue_id: cue.cue_id,
                    trigger_samples: second,
                    beep_index: 2,
                    is_record_in_boundary: false,
                },
                AdrBeepEvent {
                    cue_id: cue.cue_id,
                    trigger_samples: third,
                    beep_index: 3,
                    is_record_in_boundary: true,
                },
            ])
        }
        AdrBeepCadence::TwoPopOnly => {
            let lead = interval.checked_mul(2).ok_or(AdrSyncError::InvalidSpan {
                in_samples: cue.in_samples,
                out_samples: cue.out_samples,
            })?;
            let trigger = cue.in_samples.checked_sub(lead).ok_or(AdrSyncError::InvalidSpan {
                in_samples: cue.in_samples,
                out_samples: cue.out_samples,
            })?;
            Ok(vec![AdrBeepEvent {
                cue_id: cue.cue_id,
                trigger_samples: trigger,
                beep_index: 1,
                is_record_in_boundary: false,
            }])
        }
        AdrBeepCadence::StreamerOnly => Ok(Vec::new()),
    }
}

pub fn register_cue(
    session: &mut AdrSessionState,
    cue: AdrCueEntry,
) -> Result<(), AdrSyncError> {
    if session.locked_cues.contains(&cue.cue_id) {
        return Err(AdrSyncError::CueLocked(cue.cue_id));
    }
    if !session.cues.contains_key(&cue.cue_id) && session.cues.len() >= MAX_ADR_CUES_PER_SESSION {
        return Err(AdrSyncError::CueCapacityExceeded {
            max: MAX_ADR_CUES_PER_SESSION,
        });
    }
    validate_adr_cue(&cue)?;
    session.cues.insert(cue.cue_id, cue);
    Ok(())
}

pub fn transition_cue_status(
    session: &mut AdrSessionState,
    cue_id: AdrCueId,
    target: AdrCueStatus,
) -> Result<(), AdrSyncError> {
    if session.locked_cues.contains(&cue_id) {
        return Err(AdrSyncError::CueLocked(cue_id));
    }
    let cue = session
        .cues
        .get_mut(&cue_id)
        .ok_or(AdrSyncError::CueNotFound(cue_id))?;
    if !cue.status.can_transition_to(target) {
        return Err(AdrSyncError::Codec(format!(
            "非法的提示状态流转: {from:?} -> {target:?}",
            from = cue.status
        )));
    }
    cue.status = target;
    Ok(())
}

pub fn register_take(
    session: &mut AdrSessionState,
    cue_id: AdrCueId,
    take: AdrTakeRecord,
) -> Result<(), AdrSyncError> {
    if session.locked_cues.contains(&cue_id) {
        return Err(AdrSyncError::CueLocked(cue_id));
    }
    validate_take_record(&take)?;
    let cue = session
        .cues
        .get_mut(&cue_id)
        .ok_or(AdrSyncError::CueNotFound(cue_id))?;
    if !cue.takes.contains_key(&take.take_id) && cue.takes.len() >= MAX_TAKES_PER_CUE {
        return Err(AdrSyncError::TakeCapacityExceeded {
            max: MAX_TAKES_PER_CUE,
        });
    }
    cue.takes.insert(take.take_id, take);
    if matches!(cue.status, AdrCueStatus::Pending | AdrCueStatus::InProgress) {
        cue.status = AdrCueStatus::Recorded;
    }
    Ok(())
}

pub fn select_circle_take(
    session: &mut AdrSessionState,
    cue_id: AdrCueId,
    take_id: AdrTakeId,
) -> Result<(), AdrSyncError> {
    if session.locked_cues.contains(&cue_id) {
        return Err(AdrSyncError::CueLocked(cue_id));
    }
    let cue = session
        .cues
        .get_mut(&cue_id)
        .ok_or(AdrSyncError::CueNotFound(cue_id))?;
    if !cue.takes.contains_key(&take_id) {
        return Err(AdrSyncError::TakeNotFound {
            cue: cue_id,
            take: take_id,
        });
    }
    for record in cue.takes.values_mut() {
        record.circle_take = record.take_id == take_id;
    }
    cue.active_take_id = Some(take_id);
    if matches!(cue.status, AdrCueStatus::Pending | AdrCueStatus::InProgress) {
        cue.status = AdrCueStatus::Recorded;
    }
    Ok(())
}
