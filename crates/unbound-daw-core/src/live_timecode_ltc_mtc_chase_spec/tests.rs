use super::{
    ChaseAction, ChaseCueTable, ChaseLockConfig, ChaseLockEngine, ChaseState, ChaseTickInput,
    LtcFrame, MtcFullFrameSysex, MtcQuarterFrame, MtcQuarterFrameAssembler, SmpteFrameRate,
    SmpteTimecode, SourceSwitchReason, TimecodeChaseError, TimecodeSource,
};

#[test]
fn drop_frame_validation_and_roundtrip() -> Result<(), TimecodeChaseError> {
    let err = SmpteTimecode::new(0, 1, 0, 0, SmpteFrameRate::Fps2997Df);
    assert_eq!(
        err,
        Err(TimecodeChaseError::DropFrameForbidden {
            hour: 0,
            minute: 1,
            frame: 0,
        })
    );
    let err1 = SmpteTimecode::new(0, 1, 0, 1, SmpteFrameRate::Fps2997Df);
    assert!(matches!(
        err1,
        Err(TimecodeChaseError::DropFrameForbidden { frame: 1, .. })
    ));

    let allowed_ten = SmpteTimecode::new(0, 10, 0, 0, SmpteFrameRate::Fps2997Df)?;
    let idx = allowed_ten.to_frame_index();
    assert_eq!(idx, 17_982);
    assert_eq!(
        SmpteTimecode::from_frame_index(idx, SmpteFrameRate::Fps2997Df)?,
        allowed_ten
    );
    assert_eq!(allowed_ten.format_smpte(), "00:10:00;00");
    assert_eq!(
        SmpteTimecode::parse("00:10:00;00", SmpteFrameRate::Fps2997Df)?,
        allowed_ten
    );

    let before_drop = SmpteTimecode::new(0, 0, 59, 29, SmpteFrameRate::Fps2997Df)?;
    let after_drop = before_drop.advance_frames(1)?;
    assert_eq!(after_drop.format_smpte(), "00:01:00;02");
    Ok(())
}

#[test]
fn sample_frame_conversion_and_parsing_errors() -> Result<(), TimecodeChaseError> {
    let tc = SmpteTimecode::new(1, 23, 45, 12, SmpteFrameRate::Fps25)?;
    let sample = tc.to_sample_frame(48_000)?;
    let back = SmpteTimecode::from_sample_frame(sample, 48_000, SmpteFrameRate::Fps25)?;
    assert_eq!(back, tc);

    assert!(matches!(
        tc.to_sample_frame(1_000),
        Err(TimecodeChaseError::InvalidSampleRate { value: 1_000 })
    ));
    assert!(matches!(
        SmpteTimecode::parse("01:02:03;04", SmpteFrameRate::Fps25),
        Err(TimecodeChaseError::InvalidTimecodeText { .. })
    ));
    Ok(())
}

#[test]
fn ltc_frame_codec_and_sync_validation() -> Result<(), TimecodeChaseError> {
    let tc = SmpteTimecode::new(12, 34, 56, 21, SmpteFrameRate::Fps2997Df)?;
    let mut frame = LtcFrame::new(tc);
    frame.user_bits = [1, 2, 3, 4, 5, 6, 7, 8];
    frame.color_frame = true;
    frame.bgf0 = true;
    frame.bgf1 = true;
    frame.bgf2 = false;

    let encoded = frame.encode();
    let decoded = LtcFrame::decode(&encoded, SmpteFrameRate::Fps2997Df)?;
    assert_eq!(decoded, frame);

    let mut bad_sync = encoded;
    bad_sync[8] = 0x00;
    assert!(matches!(
        LtcFrame::decode(&bad_sync, SmpteFrameRate::Fps2997Df),
        Err(TimecodeChaseError::InvalidLtcSyncWord { .. })
    ));
    assert!(matches!(
        LtcFrame::decode(&[0u8; 5], SmpteFrameRate::Fps25),
        Err(TimecodeChaseError::InvalidLtcFrameLength { actual: 5 })
    ));
    Ok(())
}

#[test]
fn mtc_quarter_frame_and_full_frame_sysex() -> Result<(), TimecodeChaseError> {
    let tc = SmpteTimecode::new(2, 15, 30, 18, SmpteFrameRate::Fps30)?;
    let pieces = MtcQuarterFrame::encode_timecode(tc);
    let mut assembler = MtcQuarterFrameAssembler::new();

    for (idx, piece) in pieces.iter().enumerate() {
        let raw = piece.encode();
        let decoded = MtcQuarterFrame::decode(raw)?;
        let out = assembler.push(decoded)?;
        if idx < 7 {
            assert_eq!(out, None);
        } else {
            assert_eq!(out, Some(tc));
        }
    }
    assert_eq!(assembler.assembled_frames(), 1);

    let _ = assembler.push(pieces[0])?;
    let _ = assembler.push(pieces[3])?;
    assert_eq!(assembler.gap_resets(), 1);

    let sysex = MtcFullFrameSysex::new(0x7F, tc)?;
    let encoded_sysex = sysex.encode();
    let decoded_sysex = MtcFullFrameSysex::decode(&encoded_sysex)?;
    assert_eq!(decoded_sysex, sysex);
    assert!(matches!(
        MtcFullFrameSysex::decode(&[0xF0, 0x7F, 0x00]),
        Err(TimecodeChaseError::InvalidMtcSysexLength { actual: 3 })
    ));
    Ok(())
}

#[test]
fn chase_engine_lock_slew_jump_and_flywheel_fault() -> Result<(), TimecodeChaseError> {
    let mut cfg = ChaseLockConfig::live_default(SmpteFrameRate::Fps25);
    cfg.lock_confirm_frames = 3;
    cfg.flywheel_hold_frames = 2;
    cfg.hard_jump_threshold_frames = 10;
    let mut engine = ChaseLockEngine::new(cfg)?;

    let base = SmpteTimecode::new(0, 1, 0, 0, SmpteFrameRate::Fps25)?;
    for _ in 0..2 {
        let d = engine.step(ChaseTickInput {
            primary_timecode: Some(base),
            secondary_timecode: None,
            local_playhead: base,
            measured_jitter_ms: 0.5,
        })?;
        assert_ne!(d.state, ChaseState::Locked);
    }
    let locked = engine.step(ChaseTickInput {
        primary_timecode: Some(base),
        secondary_timecode: None,
        local_playhead: base,
        measured_jitter_ms: 0.5,
    })?;
    assert_eq!(locked.state, ChaseState::Locked);
    assert_eq!(locked.action, ChaseAction::TrackLocked);

    let slew_target = base.advance_frames(4)?;
    let slew = engine.step(ChaseTickInput {
        primary_timecode: Some(slew_target),
        secondary_timecode: None,
        local_playhead: base,
        measured_jitter_ms: 0.5,
    })?;
    assert_eq!(slew.state, ChaseState::Slewing);
    assert!(slew.slew_ppm > 0.0);

    let far = base.advance_frames(20)?;
    let jump = engine.step(ChaseTickInput {
        primary_timecode: Some(far),
        secondary_timecode: None,
        local_playhead: base,
        measured_jitter_ms: 0.2,
    })?;
    assert_eq!(jump.action, ChaseAction::JumpToTarget { target: far });
    assert_eq!(engine.total_hard_jumps(), 1);

    let fw1 = engine.step(ChaseTickInput {
        primary_timecode: None,
        secondary_timecode: None,
        local_playhead: far,
        measured_jitter_ms: 0.0,
    })?;
    assert_eq!(fw1.state, ChaseState::FlywheelHold);
    assert!(matches!(
        fw1.action,
        ChaseAction::ExtrapolateFlywheel { .. }
    ));

    let _ = engine.step(ChaseTickInput {
        primary_timecode: None,
        secondary_timecode: None,
        local_playhead: far.advance_frames(1)?,
        measured_jitter_ms: 0.0,
    })?;
    let fault = engine.step(ChaseTickInput {
        primary_timecode: None,
        secondary_timecode: None,
        local_playhead: far.advance_frames(2)?,
        measured_jitter_ms: 0.0,
    })?;
    assert_eq!(fault.state, ChaseState::Faulted);
    assert_eq!(fault.action, ChaseAction::StopFaulted);

    let snap = engine.build_audit_snapshot();
    assert!(snap.verify());
    Ok(())
}

#[test]
fn redundant_ltc_mtc_failover_and_recovery() -> Result<(), TimecodeChaseError> {
    let mut cfg = ChaseLockConfig::live_default(SmpteFrameRate::Fps25);
    cfg.primary_dropout_failover_frames = 2;
    cfg.recovery_stable_frames = 2;
    let mut engine = ChaseLockEngine::new(cfg)?;

    let tc = SmpteTimecode::new(0, 5, 0, 0, SmpteFrameRate::Fps25)?;
    let d1 = engine.step(ChaseTickInput {
        primary_timecode: None,
        secondary_timecode: Some(tc),
        local_playhead: tc,
        measured_jitter_ms: 0.3,
    })?;
    assert_eq!(d1.active_source, TimecodeSource::Ltc);
    assert_eq!(d1.switched_source, None);

    let d2 = engine.step(ChaseTickInput {
        primary_timecode: None,
        secondary_timecode: Some(tc.advance_frames(1)?),
        local_playhead: tc.advance_frames(1)?,
        measured_jitter_ms: 0.3,
    })?;
    assert_eq!(d2.active_source, TimecodeSource::Mtc);
    assert_eq!(
        d2.switched_source,
        Some(SourceSwitchReason::PrimaryDropoutFailover)
    );

    let _ = engine.step(ChaseTickInput {
        primary_timecode: Some(tc.advance_frames(2)?),
        secondary_timecode: Some(tc.advance_frames(2)?),
        local_playhead: tc.advance_frames(2)?,
        measured_jitter_ms: 0.3,
    })?;
    let d4 = engine.step(ChaseTickInput {
        primary_timecode: Some(tc.advance_frames(3)?),
        secondary_timecode: Some(tc.advance_frames(3)?),
        local_playhead: tc.advance_frames(3)?,
        measured_jitter_ms: 0.3,
    })?;
    assert_eq!(d4.active_source, TimecodeSource::Ltc);
    assert_eq!(
        d4.switched_source,
        Some(SourceSwitchReason::PrimaryRecovered)
    );
    assert_eq!(engine.total_source_switches(), 2);
    Ok(())
}

#[test]
fn cue_table_trigger_and_chinese_error_messages() -> Result<(), TimecodeChaseError> {
    let mut table = ChaseCueTable::new();
    let p1 = SmpteTimecode::new(0, 0, 10, 0, SmpteFrameRate::Fps25)?;
    let p2 = SmpteTimecode::new(0, 0, 20, 0, SmpteFrameRate::Fps25)?;
    table.insert(1, "副歌灯效".to_string(), p1, 1)?;
    table.insert(2, "烟机触发".to_string(), p2, 0)?;
    assert_eq!(table.len(), 2);
    assert!(matches!(
        table.insert(1, "重复".to_string(), p1, 0),
        Err(TimecodeChaseError::DuplicateCueId { id: 1 })
    ));

    let fired = table.evaluate(p1.advance_frames(1)?);
    assert_eq!(fired, vec![1]);
    assert!(table.evaluate(p1).is_empty());
    table.rearm(1)?;
    assert_eq!(table.evaluate(p1), vec![1]);

    let sample_err = TimecodeChaseError::InvalidSourcePair;
    assert!(sample_err.to_string().contains("主时间码源"));
    let cfg_err = ChaseLockConfig {
        lock_confirm_frames: 0,
        ..ChaseLockConfig::live_default(SmpteFrameRate::Fps25)
    }
    .validate();
    assert!(matches!(
        cfg_err,
        Err(TimecodeChaseError::InvalidConfigParameter { .. })
    ));
    Ok(())
}
