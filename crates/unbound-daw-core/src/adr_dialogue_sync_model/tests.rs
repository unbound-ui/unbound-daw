use std::collections::BTreeMap;

use crate::adr_dialogue_sync_model::{
    ADR_SYNC_SCHEMA_KEY, AdrBeepCadence, AdrCharacterId, AdrCueEntry, AdrCueId, AdrCueStatus,
    AdrSessionState, AdrSyncError, AdrTakeId, AdrTakeRecord, FrameRateSpec,
    MAX_ADR_CUES_PER_SESSION, MAX_LIP_SYNC_TOLERANCE_SAMPLES, MAX_TAKES_PER_CUE,
    TimecodePosition, decode_adr_session_json, encode_adr_session_json, plan_beep_events,
    register_cue, register_take, select_circle_take, transition_cue_status, validate_adr_cue,
    validate_lip_sync_offset,
};

fn make_tc(h: u8, m: u8, s: u8, f: u8, rate: FrameRateSpec) -> TimecodePosition {
    TimecodePosition {
        hours: h,
        minutes: m,
        seconds: s,
        frames: f,
        subframes: 0,
        rate,
    }
}

fn make_cue(id: u64, rate: FrameRateSpec, cadence: AdrBeepCadence) -> AdrCueEntry {
    AdrCueEntry {
        cue_id: AdrCueId(id),
        reel_name: "R01".to_string(),
        cue_code: format!("ADR-{id:03}"),
        character_id: AdrCharacterId(7),
        character_name: "林岚".to_string(),
        tc_in: make_tc(1, 0, 10, 0, rate),
        tc_out: make_tc(1, 0, 14, 0, rate),
        in_samples: 480_000,
        out_samples: 672_000,
        pre_roll_samples: 144_000,
        post_roll_samples: 96_000,
        cadence,
        status: AdrCueStatus::Pending,
        dialogue_text: "我们必须在天黑前撤离。".to_string(),
        active_take_id: None,
        takes: BTreeMap::new(),
    }
}

fn make_take(id: u64, number: u16, offset: i64, rating: u8) -> AdrTakeRecord {
    AdrTakeRecord {
        take_id: AdrTakeId(id),
        take_number: number,
        recorded_samples: 192_000,
        lip_sync_offset_samples: offset,
        rating,
        circle_take: false,
        engineer_note: "情绪到位".to_string(),
    }
}

#[test]
fn validate_valid_cue_passes() {
    let cue = make_cue(1, FrameRateSpec::Fps24, AdrBeepCadence::ThreeBeepOneSecond);
    assert_eq!(validate_adr_cue(&cue), Ok(()));
}

#[test]
fn validate_invalid_span_fails() {
    let mut cue = make_cue(1, FrameRateSpec::Fps24, AdrBeepCadence::ThreeBeepOneSecond);
    cue.in_samples = 500_000;
    cue.out_samples = 500_000;
    assert_eq!(
        validate_adr_cue(&cue),
        Err(AdrSyncError::InvalidSpan {
            in_samples: 500_000,
            out_samples: 500_000,
        })
    );

    cue.in_samples = 600_000;
    assert_eq!(
        validate_adr_cue(&cue),
        Err(AdrSyncError::InvalidSpan {
            in_samples: 600_000,
            out_samples: 500_000,
        })
    );
}

#[test]
fn validate_invalid_timecode_and_drop_frame_rules() {
    let mut cue = make_cue(1, FrameRateSpec::Fps24, AdrBeepCadence::ThreeBeepOneSecond);
    cue.tc_in.subframes = 80;
    assert!(matches!(validate_adr_cue(&cue), Err(AdrSyncError::Codec(_))));

    let mut df_cue = make_cue(2, FrameRateSpec::Fps2997Drop, AdrBeepCadence::TwoPopOnly);
    df_cue.tc_in = make_tc(1, 1, 0, 0, FrameRateSpec::Fps2997Drop);
    df_cue.tc_out = make_tc(1, 1, 5, 0, FrameRateSpec::Fps2997Drop);
    assert!(matches!(
        validate_adr_cue(&df_cue),
        Err(AdrSyncError::Codec(_))
    ));

    df_cue.tc_in = make_tc(1, 10, 0, 0, FrameRateSpec::Fps2997Drop);
    df_cue.tc_out = make_tc(1, 10, 5, 0, FrameRateSpec::Fps2997Drop);
    assert_eq!(validate_adr_cue(&df_cue), Ok(()));
}

#[test]
fn validate_mismatched_timecode_rates_fails() {
    let mut cue = make_cue(1, FrameRateSpec::Fps24, AdrBeepCadence::ThreeBeepOneSecond);
    cue.tc_out.rate = FrameRateSpec::Fps25;
    assert!(matches!(validate_adr_cue(&cue), Err(AdrSyncError::Codec(_))));
}

#[test]
fn lip_sync_offset_tolerance_boundaries() {
    let Ok(max_i64) = i64::try_from(MAX_LIP_SYNC_TOLERANCE_SAMPLES) else { return; };
    assert_eq!(validate_lip_sync_offset(0), Ok(()));
    assert_eq!(validate_lip_sync_offset(max_i64), Ok(()));
    assert_eq!(validate_lip_sync_offset(-max_i64), Ok(()));
    assert_eq!(
        validate_lip_sync_offset(max_i64 + 1),
        Err(AdrSyncError::LipSyncOffsetOutOfRange {
            offset: max_i64 + 1,
            max: MAX_LIP_SYNC_TOLERANCE_SAMPLES,
        })
    );
    assert_eq!(
        validate_lip_sync_offset(-max_i64 - 1),
        Err(AdrSyncError::LipSyncOffsetOutOfRange {
            offset: -max_i64 - 1,
            max: MAX_LIP_SYNC_TOLERANCE_SAMPLES,
        })
    );
    assert_eq!(
        validate_lip_sync_offset(i64::MIN),
        Err(AdrSyncError::LipSyncOffsetOutOfRange {
            offset: i64::MIN,
            max: MAX_LIP_SYNC_TOLERANCE_SAMPLES,
        })
    );
}

#[test]
fn plan_three_beep_events_exact_spacing_across_rates() -> Result<(), AdrSyncError> {
    let sample_rate = 48_000;
    for rate in [
        FrameRateSpec::Fps24,
        FrameRateSpec::Fps25,
        FrameRateSpec::Fps2997Drop,
    ] {
        let cue = make_cue(10, rate, AdrBeepCadence::ThreeBeepOneSecond);
        let events = plan_beep_events(&cue, sample_rate)?;
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].beep_index, 1);
        assert_eq!(events[0].trigger_samples, 336_000);
        assert!(!events[0].is_record_in_boundary);
        assert_eq!(events[1].beep_index, 2);
        assert_eq!(events[1].trigger_samples, 384_000);
        assert!(!events[1].is_record_in_boundary);
        assert_eq!(events[2].beep_index, 3);
        assert_eq!(events[2].trigger_samples, 432_000);
        assert!(events[2].is_record_in_boundary);
        assert_eq!(
            events[1].trigger_samples - events[0].trigger_samples,
            u64::from(sample_rate)
        );
        assert_eq!(
            events[2].trigger_samples - events[1].trigger_samples,
            u64::from(sample_rate)
        );
    }
    Ok(())
}

#[test]
fn plan_two_pop_and_streamer_only_events() -> Result<(), AdrSyncError> {
    let two_pop = make_cue(11, FrameRateSpec::Fps24, AdrBeepCadence::TwoPopOnly);
    let pop_events = plan_beep_events(&two_pop, 48_000)?;
    assert_eq!(pop_events.len(), 1);
    assert_eq!(pop_events[0].trigger_samples, 384_000);
    assert_eq!(pop_events[0].beep_index, 1);
    assert!(!pop_events[0].is_record_in_boundary);

    let streamer = make_cue(12, FrameRateSpec::Fps24, AdrBeepCadence::StreamerOnly);
    let streamer_events = plan_beep_events(&streamer, 48_000)?;
    assert!(streamer_events.is_empty());
    Ok(())
}

#[test]
fn plan_beep_events_insufficient_preroll_or_zero_sr_fails() {
    let mut cue = make_cue(1, FrameRateSpec::Fps24, AdrBeepCadence::ThreeBeepOneSecond);
    cue.in_samples = 100_000;
    cue.out_samples = 200_000;
    assert_eq!(
        plan_beep_events(&cue, 48_000),
        Err(AdrSyncError::InvalidSpan {
            in_samples: 100_000,
            out_samples: 200_000,
        })
    );

    let valid = make_cue(2, FrameRateSpec::Fps24, AdrBeepCadence::TwoPopOnly);
    assert!(matches!(
        plan_beep_events(&valid, 0),
        Err(AdrSyncError::Codec(_))
    ));
}

#[test]
fn register_take_updates_status_and_checks_guards() -> Result<(), AdrSyncError> {
    let mut session = AdrSessionState::new(48_000, FrameRateSpec::Fps24);
    register_cue(
        &mut session,
        make_cue(1, FrameRateSpec::Fps24, AdrBeepCadence::ThreeBeepOneSecond),
    )?;
    assert_eq!(
        register_take(&mut session, AdrCueId(99), make_take(1, 1, 0, 4)),
        Err(AdrSyncError::CueNotFound(AdrCueId(99)))
    );

    register_take(&mut session, AdrCueId(1), make_take(101, 1, -240, 4))?;
    let cue = session
        .cues
        .get(&AdrCueId(1))
        .ok_or(AdrSyncError::CueNotFound(AdrCueId(1)))?;
    assert_eq!(cue.status, AdrCueStatus::Recorded);
    assert_eq!(cue.takes.len(), 1);

    session.locked_cues.insert(AdrCueId(1));
    assert_eq!(
        register_take(&mut session, AdrCueId(1), make_take(102, 2, 0, 5)),
        Err(AdrSyncError::CueLocked(AdrCueId(1)))
    );
    Ok(())
}

#[test]
fn register_take_enforces_capacity_limit() -> Result<(), AdrSyncError> {
    let mut session = AdrSessionState::new(48_000, FrameRateSpec::Fps24);
    register_cue(
        &mut session,
        make_cue(1, FrameRateSpec::Fps24, AdrBeepCadence::ThreeBeepOneSecond),
    )?;
    for idx in 0..MAX_TAKES_PER_CUE {
        let Ok(id) = u64::try_from(idx + 1) else { return Err(AdrSyncError::Codec("索引转换失败".to_string())); };
        let Ok(num) = u16::try_from(idx + 1) else { return Err(AdrSyncError::Codec("镜次号转换失败".to_string())); };
        register_take(&mut session, AdrCueId(1), make_take(id, num, 0, 3))?;
    }
    let Ok(overflow_id) = u64::try_from(MAX_TAKES_PER_CUE + 1) else { return Err(AdrSyncError::Codec("溢出编号转换失败".to_string())); };
    assert_eq!(
        register_take(&mut session, AdrCueId(1), make_take(overflow_id, 129, 0, 3)),
        Err(AdrSyncError::TakeCapacityExceeded {
            max: MAX_TAKES_PER_CUE,
        })
    );
    Ok(())
}

#[test]
fn select_circle_take_switches_exclusive_flag() -> Result<(), AdrSyncError> {
    let mut session = AdrSessionState::new(48_000, FrameRateSpec::Fps24);
    register_cue(
        &mut session,
        make_cue(1, FrameRateSpec::Fps24, AdrBeepCadence::ThreeBeepOneSecond),
    )?;
    register_take(&mut session, AdrCueId(1), make_take(10, 1, 100, 3))?;
    register_take(&mut session, AdrCueId(1), make_take(20, 2, -50, 5))?;

    assert_eq!(
        select_circle_take(&mut session, AdrCueId(1), AdrTakeId(999)),
        Err(AdrSyncError::TakeNotFound {
            cue: AdrCueId(1),
            take: AdrTakeId(999),
        })
    );

    select_circle_take(&mut session, AdrCueId(1), AdrTakeId(10))?;
    select_circle_take(&mut session, AdrCueId(1), AdrTakeId(20))?;

    let cue = session
        .cues
        .get(&AdrCueId(1))
        .ok_or(AdrSyncError::CueNotFound(AdrCueId(1)))?;
    assert_eq!(cue.active_take_id, Some(AdrTakeId(20)));
    assert_eq!(cue.takes.get(&AdrTakeId(10)).map(|t| t.circle_take), Some(false));
    assert_eq!(cue.takes.get(&AdrTakeId(20)).map(|t| t.circle_take), Some(true));

    session.locked_cues.insert(AdrCueId(1));
    assert_eq!(
        select_circle_take(&mut session, AdrCueId(1), AdrTakeId(10)),
        Err(AdrSyncError::CueLocked(AdrCueId(1)))
    );
    Ok(())
}

#[test]
fn status_state_machine_enforces_valid_transitions() -> Result<(), AdrSyncError> {
    let mut session = AdrSessionState::new(48_000, FrameRateSpec::Fps24);
    register_cue(
        &mut session,
        make_cue(1, FrameRateSpec::Fps24, AdrBeepCadence::ThreeBeepOneSecond),
    )?;
    assert!(matches!(
        transition_cue_status(&mut session, AdrCueId(1), AdrCueStatus::Approved),
        Err(AdrSyncError::Codec(_))
    ));
    transition_cue_status(&mut session, AdrCueId(1), AdrCueStatus::InProgress)?;
    transition_cue_status(&mut session, AdrCueId(1), AdrCueStatus::Recorded)?;
    transition_cue_status(&mut session, AdrCueId(1), AdrCueStatus::Approved)?;
    transition_cue_status(&mut session, AdrCueId(1), AdrCueStatus::Omitted)?;
    assert!(matches!(
        transition_cue_status(&mut session, AdrCueId(1), AdrCueStatus::Approved),
        Err(AdrSyncError::Codec(_))
    ));
    transition_cue_status(&mut session, AdrCueId(1), AdrCueStatus::Pending)?;
    Ok(())
}

#[test]
fn json_codec_roundtrip_and_determinism() -> Result<(), AdrSyncError> {
    let mut session = AdrSessionState::new(48_000, FrameRateSpec::Fps24);
    for id in [30_u64, 10_u64, 20_u64] {
        register_cue(
            &mut session,
            make_cue(id, FrameRateSpec::Fps24, AdrBeepCadence::ThreeBeepOneSecond),
        )?;
        register_take(&mut session, AdrCueId(id), make_take(id * 10 + 2, 2, 12, 4))?;
        register_take(&mut session, AdrCueId(id), make_take(id * 10 + 1, 1, -8, 3))?;
    }
    select_circle_take(&mut session, AdrCueId(10), AdrTakeId(102))?;
    session.locked_cues.insert(AdrCueId(20));

    let baseline = encode_adr_session_json(&session)?;
    for _ in 0..10 {
        let again = encode_adr_session_json(&session)?;
        assert_eq!(again, baseline);
    }
    let decoded = decode_adr_session_json(&baseline)?;
    assert_eq!(decoded, session);
    Ok(())
}

#[test]
fn json_codec_rejects_bad_schema_and_malformed_input() {
    let mut session = AdrSessionState::new(48_000, FrameRateSpec::Fps24);
    session.schema_key = "wrong_schema".to_string();
    assert!(matches!(
        encode_adr_session_json(&session),
        Err(AdrSyncError::Codec(_))
    ));

    let raw_bad_schema = r#"{"schema_key":"bad_v0","sample_rate_hz":48000,"frame_rate":"Fps24","cues":{},"locked_cues":[]}"#;
    assert!(matches!(
        decode_adr_session_json(raw_bad_schema),
        Err(AdrSyncError::Codec(_))
    ));

    assert_eq!(ADR_SYNC_SCHEMA_KEY, "adr_dialogue_sync_model_v1");
    assert!(matches!(
        decode_adr_session_json("{not valid json"),
        Err(AdrSyncError::Codec(_))
    ));
}

#[test]
fn register_cue_enforces_session_capacity() -> Result<(), AdrSyncError> {
    let mut session = AdrSessionState::new(48_000, FrameRateSpec::Fps24);
    for idx in 0..MAX_ADR_CUES_PER_SESSION {
        let Ok(id) = u64::try_from(idx + 1) else { return Err(AdrSyncError::Codec("索引转换失败".to_string())); };
        session.cues.insert(
            AdrCueId(id),
            make_cue(id, FrameRateSpec::Fps24, AdrBeepCadence::StreamerOnly),
        );
    }
    let Ok(overflow_id) = u64::try_from(MAX_ADR_CUES_PER_SESSION + 1) else { return Err(AdrSyncError::Codec("溢出编号转换失败".to_string())); };
    assert_eq!(
        register_cue(
            &mut session,
            make_cue(overflow_id, FrameRateSpec::Fps24, AdrBeepCadence::StreamerOnly),
        ),
        Err(AdrSyncError::CueCapacityExceeded {
            max: MAX_ADR_CUES_PER_SESSION,
        })
    );
    Ok(())
}
