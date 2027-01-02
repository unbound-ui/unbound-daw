use super::{
    FlywheelConfig, LockState, MtcDirection, MtcFlywheelController, MtcLockError, MtcQuarterFrame,
    MtcQuarterFrameAssembler, SmpteFrameRate, SmpteTimecode, decode_full_frame_sysex,
    encode_quarter_frames,
};

#[test]
fn drop_frame_2997_skips_00_and_01_on_non_tenth_minutes() -> Result<(), MtcLockError> {
    let invalid0 = SmpteTimecode::new(0, 1, 0, 0, SmpteFrameRate::Fps2997Drop);
    assert!(matches!(
        invalid0,
        Err(MtcLockError::InvalidDropFramePosition {
            minutes: 1,
            seconds: 0,
            frames: 0
        })
    ));

    let invalid1 = SmpteTimecode::new(0, 2, 0, 1, SmpteFrameRate::Fps2997Drop);
    assert!(matches!(
        invalid1,
        Err(MtcLockError::InvalidDropFramePosition {
            minutes: 2,
            seconds: 0,
            frames: 1
        })
    ));

    let valid_tenth = SmpteTimecode::new(0, 10, 0, 0, SmpteFrameRate::Fps2997Drop)?;
    assert_eq!(valid_tenth.to_total_frames()?, 17_982);
    assert_eq!(
        SmpteTimecode::from_total_frames(17_982, SmpteFrameRate::Fps2997Drop)?,
        valid_tenth
    );

    let before_drop = SmpteTimecode::new(0, 0, 59, 29, SmpteFrameRate::Fps2997Drop)?;
    let after_drop = before_drop.add_frames(1)?;
    assert_eq!(
        after_drop,
        SmpteTimecode::new(0, 1, 0, 2, SmpteFrameRate::Fps2997Drop)?
    );
    Ok(())
}

#[test]
fn round_trip_total_frames_all_rates() -> Result<(), MtcLockError> {
    let rates = [
        SmpteFrameRate::Fps24,
        SmpteFrameRate::Fps25,
        SmpteFrameRate::Fps2997Drop,
        SmpteFrameRate::Fps30NonDrop,
    ];
    for rate in rates {
        for sample in [0u64, 1, 29, 1_797, 1_798, 1_799, 17_981, 17_982, 107_892] {
            let tc = SmpteTimecode::from_total_frames(sample, rate)?;
            assert_eq!(tc.to_total_frames()?, sample);
            assert!(tc.to_seconds_f64()? >= 0.0);
        }
        assert_eq!(SmpteFrameRate::from_mtc_code(rate.mtc_code())?, rate);
    }
    assert!(matches!(
        SmpteFrameRate::from_mtc_code(4),
        Err(MtcLockError::InvalidFrameRateCode(4))
    ));
    Ok(())
}

#[test]
fn quarter_frame_forward_and_reverse_assembly() -> Result<(), MtcLockError> {
    let target = SmpteTimecode::new(1, 23, 45, 12, SmpteFrameRate::Fps25)?;
    let qfs = encode_quarter_frames(&target, 1_000, 48_000)?;

    let mut fwd = MtcQuarterFrameAssembler::new(true);
    let mut result = None;
    for qf in qfs {
        let round = MtcQuarterFrame::from_data_byte(qf.to_data_byte(), qf.timestamp_samples)?;
        if let Some(tc) = fwd.push(round)? {
            result = Some(tc);
        }
    }
    assert_eq!(fwd.direction(), Some(MtcDirection::Forward));
    assert_eq!(fwd.completed_frames(), 1);
    assert_eq!(fwd.sequence_errors(), 0);
    assert_eq!(result, Some(target.add_frames(2)?));

    let mut rev = MtcQuarterFrameAssembler::new(true);
    let mut rev_ts = 10_000u64;
    let mut rev_result = None;
    for qf in qfs.into_iter().rev() {
        rev_ts += 480;
        let round = MtcQuarterFrame::from_data_byte(qf.to_data_byte(), rev_ts)?;
        if let Some(tc) = rev.push(round)? {
            rev_result = Some(tc);
        }
    }
    assert_eq!(rev.direction(), Some(MtcDirection::Reverse));
    assert_eq!(rev_result, Some(target));
    Ok(())
}

#[test]
fn decode_full_frame_sysex_valid_and_invalid() -> Result<(), MtcLockError> {
    let rate_bits = SmpteFrameRate::Fps2997Drop.mtc_code() << 5;
    let bytes = [
        0xF0,
        0x7F,
        0x7F,
        0x01,
        0x01,
        rate_bits | 2,
        15,
        30,
        10,
        0xF7,
    ];
    let tc = decode_full_frame_sysex(&bytes)?;
    assert_eq!(
        tc,
        SmpteTimecode::new(2, 15, 30, 10, SmpteFrameRate::Fps2997Drop)?
    );
    assert!(matches!(
        decode_full_frame_sysex(&[0xF0, 0x7F]),
        Err(MtcLockError::InvalidSysExFrame(_))
    ));
    Ok(())
}

#[test]
fn flywheel_transitions_acquiring_locked_flywheel_lost_and_resync() -> Result<(), MtcLockError> {
    let cfg = FlywheelConfig {
        sample_rate: 48_000,
        lock_confirm_frames: 3,
        jitter_tolerance_samples: 8,
        max_dropouts_before_lost: 3,
        max_drift_ppm: 500.0,
    };
    let mut ctrl = MtcFlywheelController::new(cfg, SmpteFrameRate::Fps30NonDrop)?;
    assert_eq!(ctrl.state(), LockState::Unlocked);

    let s1 = ctrl.on_timecode(
        SmpteTimecode::new(0, 0, 0, 0, SmpteFrameRate::Fps30NonDrop)?,
        0,
    )?;
    assert_eq!(s1.state, LockState::Acquiring);

    let s2 = ctrl.on_timecode(
        SmpteTimecode::new(0, 0, 0, 1, SmpteFrameRate::Fps30NonDrop)?,
        1_602,
    )?;
    assert_eq!(s2.state, LockState::Acquiring);
    assert_eq!(s2.phase_error_samples, 2);

    let s3 = ctrl.on_timecode(
        SmpteTimecode::new(0, 0, 0, 2, SmpteFrameRate::Fps30NonDrop)?,
        3_200,
    )?;
    assert_eq!(s3.state, LockState::Locked);

    let f1 = ctrl.on_timeout(4_800)?;
    assert_eq!(f1.state, LockState::Flywheel);
    assert_eq!(
        f1.estimated_timecode,
        SmpteTimecode::new(0, 0, 0, 3, SmpteFrameRate::Fps30NonDrop)?
    );

    let f2 = ctrl.on_timeout(6_400)?;
    assert_eq!(f2.state, LockState::Flywheel);

    let f3 = ctrl.on_timeout(8_000)?;
    assert_eq!(f3.state, LockState::Lost);

    let rs = ctrl.force_resync(
        SmpteTimecode::new(0, 0, 1, 0, SmpteFrameRate::Fps25)?,
        9_600,
    )?;
    assert_eq!(rs.state, LockState::Acquiring);

    let report = ctrl.build_audit_report();
    assert_eq!(report.total_updates, 3);
    assert_eq!(report.total_dropouts, 3);
    assert!(
        report
            .seen_rate_codes
            .contains(&SmpteFrameRate::Fps30NonDrop.mtc_code())
    );
    assert!(
        report
            .seen_rate_codes
            .contains(&SmpteFrameRate::Fps25.mtc_code())
    );
    assert!(!report.state_history.is_empty());
    Ok(())
}

#[test]
fn quarter_frame_sequence_error_and_monotonicity() -> Result<(), MtcLockError> {
    let mut asm = MtcQuarterFrameAssembler::new(false);
    assert_eq!(asm.push(MtcQuarterFrame::from_data_byte(0x20, 100)?)?, None);
    assert_eq!(asm.sequence_errors(), 1);
    let err = asm.push(MtcQuarterFrame::from_data_byte(0x00, 50)?);
    assert!(matches!(
        err,
        Err(MtcLockError::NonMonotonicSamplePosition {
            previous: 100,
            current: 50
        })
    ));
    Ok(())
}
