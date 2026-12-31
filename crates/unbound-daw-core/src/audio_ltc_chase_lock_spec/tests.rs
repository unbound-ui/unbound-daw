use super::*;

#[test]
fn frame_rate_metadata_and_mtc_roundtrip() -> Result<(), TimecodeChaseError> {
    assert_eq!(FrameRate::all().len(), 6);
    for &rate in FrameRate::all() {
        assert!(!rate.label().is_empty());
        assert!(rate.exact_fps_f64() > 23.0 && rate.exact_fps_f64() <= 30.0);
        assert!(rate.max_total_frames() > 2_000_000);
        let code = rate.mtc_type_code();
        let decoded = FrameRate::from_mtc_type_code(code)?;
        assert_eq!(decoded.nominal_fps(), rate.nominal_fps());
    }
    assert!(FrameRate::Fps2997Df.is_drop_frame());
    assert!(!FrameRate::Fps2997Ndf.is_drop_frame());
    assert_eq!(
        FrameRate::from_mtc_type_code(4),
        Err(TimecodeChaseError::InvalidMtcRateCode { code: 4 })
    );
    Ok(())
}

#[test]
fn drop_frame_validation_and_total_frames_roundtrip() -> Result<(), TimecodeChaseError> {
    assert_eq!(
        Timecode::new(0, 1, 0, 0, FrameRate::Fps2997Df),
        Err(TimecodeChaseError::DroppedFrameAddress {
            minutes: 1,
            frames: 0
        })
    );
    assert_eq!(
        Timecode::new(0, 1, 0, 1, FrameRate::Fps2997Df),
        Err(TimecodeChaseError::DroppedFrameAddress {
            minutes: 1,
            frames: 1
        })
    );
    let tenth = Timecode::new(0, 10, 0, 0, FrameRate::Fps2997Df)?;
    assert_eq!(tenth.to_total_frames()?, 17_982);
    assert_eq!(tenth.format_smpte(), "00:10:00;00");
    assert_eq!(
        Timecode::from_total_frames(17_982, FrameRate::Fps2997Df)?,
        tenth
    );

    let ndf = Timecode::new(1, 0, 0, 12, FrameRate::Fps24)?;
    assert_eq!(ndf.hours(), 1);
    assert_eq!(ndf.minutes(), 0);
    assert_eq!(ndf.seconds(), 0);
    assert_eq!(ndf.frames(), 12);
    assert_eq!(ndf.rate(), FrameRate::Fps24);
    assert_eq!(ndf.format_smpte(), "01:00:00:12");
    let total = ndf.to_total_frames()?;
    assert_eq!(total, 86_412);
    assert_eq!(Timecode::from_total_frames(total, FrameRate::Fps24)?, ndf);
    assert_eq!(ndf.to_sample_position(48_000)?, 172_824_000);
    Ok(())
}

#[test]
fn timecode_error_display_is_chinese() {
    let err = TimecodeChaseError::InvalidFrame {
        frames: 30,
        nominal_fps: 30,
    };
    let msg = err.to_string();
    assert!(msg.contains("帧号越界"));
    assert!(
        TimecodeChaseError::InvalidHour { hours: 24 }
            .to_string()
            .contains("小时")
    );
    assert!(
        TimecodeChaseError::InvalidMinute { minutes: 60 }
            .to_string()
            .contains("分钟")
    );
    assert!(
        TimecodeChaseError::InvalidSecond { seconds: 60 }
            .to_string()
            .contains("秒")
    );
    assert!(
        TimecodeChaseError::InvalidSampleRate {
            sample_rate_hz: 1_000
        }
        .to_string()
        .contains("采样率")
    );
    assert!(
        TimecodeChaseError::TotalFramesOutOfRange {
            total_frames: 9,
            limit: 8
        }
        .to_string()
        .contains("总帧数")
    );
    assert!(
        TimecodeChaseError::InvalidMtcPieceIndex { piece_index: 9 }
            .to_string()
            .contains("分片")
    );
    assert!(
        TimecodeChaseError::InvalidMtcNibble { nibble: 16 }
            .to_string()
            .contains("半字节")
    );
    assert!(
        TimecodeChaseError::InvalidMtcDataByte { byte: 0x80 }
            .to_string()
            .contains("最高位")
    );
    assert!(
        TimecodeChaseError::InvalidLtcSyncWord { actual: 0x1234 }
            .to_string()
            .contains("同步字")
    );
    assert!(
        TimecodeChaseError::InvalidLtcBcdField {
            field: "帧",
            value: 15
        }
        .to_string()
        .contains("BCD")
    );
    assert!(
        TimecodeChaseError::InvalidConfig { reason: "非法" }
            .to_string()
            .contains("配置")
    );
    assert!(
        TimecodeChaseError::FrameRateMismatch {
            expected: FrameRate::Fps24,
            actual: FrameRate::Fps25
        }
        .to_string()
        .contains("帧率不匹配")
    );
    assert!(
        TimecodeChaseError::InvalidBlockFrames
            .to_string()
            .contains("块帧数")
    );
    assert!(
        TimecodeChaseError::EmptyFleetSnapshots
            .to_string()
            .contains("不能为空")
    );
    assert!(
        TimecodeChaseError::InvalidSkewBudget
            .to_string()
            .contains("偏差")
    );
    assert!(
        TimecodeChaseError::ArithmeticOverflow
            .to_string()
            .contains("溢出")
    );
}

#[test]
fn mtc_quarter_frame_codec_roundtrip() -> Result<(), TimecodeChaseError> {
    let tc = Timecode::new(14, 37, 49, 23, FrameRate::Fps2997Df)?;
    let qfs = MtcQuarterFrame::encode_timecode(tc)?;
    let mut decoder = MtcQuarterFrameDecoder::new();
    let mut decoded = None;
    for (idx, qf) in qfs.into_iter().enumerate() {
        let byte = qf.to_data_byte();
        let parsed = MtcQuarterFrame::from_data_byte(byte)?;
        assert_eq!(parsed.piece_index() as usize, idx);
        decoded = decoder.push(parsed)?;
    }
    assert_eq!(decoded, Some(tc));

    assert_eq!(
        MtcQuarterFrame::from_data_byte(0x80),
        Err(TimecodeChaseError::InvalidMtcDataByte { byte: 0x80 })
    );
    assert_eq!(
        MtcQuarterFrame::new(8, 0),
        Err(TimecodeChaseError::InvalidMtcPieceIndex { piece_index: 8 })
    );
    assert_eq!(
        MtcQuarterFrame::new(0, 16),
        Err(TimecodeChaseError::InvalidMtcNibble { nibble: 16 })
    );

    decoder.reset();
    assert_eq!(decoder.push(MtcQuarterFrame::new(3, 1)?), Ok(None));
    Ok(())
}

#[test]
fn ltc_frame_bits_encode_decode_and_reject_bad_sync() -> Result<(), TimecodeChaseError> {
    let tc = Timecode::new(12, 34, 56, 22, FrameRate::Fps2997Df)?;
    let encoded = LtcFrameBits::encode(tc, true)?;
    let (decoded, color_frame) = LtcFrameBits::decode(encoded.raw_bits(), FrameRate::Fps2997Ndf)?;
    assert_eq!(decoded, tc);
    assert!(color_frame);

    let corrupted = encoded.raw_bits() ^ (1_u128 << 70);
    assert!(matches!(
        LtcFrameBits::decode(corrupted, FrameRate::Fps2997Df),
        Err(TimecodeChaseError::InvalidLtcSyncWord { .. })
    ));

    let bad_bcd = encoded.raw_bits() | 0x0F_u128;
    assert!(matches!(
        LtcFrameBits::decode(bad_bcd, FrameRate::Fps2997Df),
        Err(TimecodeChaseError::InvalidLtcBcdField { .. })
    ));
    Ok(())
}

#[test]
fn chase_lock_acquires_locks_flywheels_and_hard_jams() -> Result<(), TimecodeChaseError> {
    let cfg = ChaseLockConfig::studio_default(48_000, FrameRate::Fps25, SyncSource::Ltc)?;
    let mut engine = ChaseLockEngine::new(cfg, 0)?;
    assert_eq!(engine.state(), ChaseLockState::Unlocked);
    assert_eq!(engine.config().sync_source, SyncSource::Ltc);
    assert_eq!(engine.state().label(), "未锁定");

    let mut frame_idx = 0_u64;
    for _ in 0..4 {
        let tc = Timecode::from_total_frames(frame_idx, FrameRate::Fps25)?;
        let out = engine.step_incoming(tc, 1_920)?;
        assert!(!out.hard_jammed);
        frame_idx += 1;
    }
    assert_eq!(engine.state(), ChaseLockState::Locked);
    assert_eq!(engine.total_lock_acquisitions(), 1);
    assert_eq!(engine.local_sample_pos(), 7_680);

    let fw = engine.step_dropout(1_920)?;
    assert_eq!(fw.state, ChaseLockState::Flywheeling);
    assert_eq!(fw.recommended_playback_ratio, 1.0);

    let jump_tc = Timecode::from_total_frames(500, FrameRate::Fps25)?;
    let jammed = engine.step_incoming(jump_tc, 1_920)?;
    assert!(jammed.hard_jammed);
    assert_eq!(engine.total_hard_jams(), 1);
    assert_eq!(jammed.state, ChaseLockState::Slewing);

    let mismatch = engine.step_incoming(Timecode::new(0, 0, 0, 0, FrameRate::Fps24)?, 1_920);
    assert_eq!(
        mismatch,
        Err(TimecodeChaseError::FrameRateMismatch {
            expected: FrameRate::Fps25,
            actual: FrameRate::Fps24
        })
    );
    assert_eq!(engine.state(), ChaseLockState::Fault);

    engine.reset(0);
    assert_eq!(engine.state(), ChaseLockState::Unlocked);
    assert_eq!(
        engine.step_incoming(Timecode::new(0, 0, 0, 0, FrameRate::Fps25)?, 0),
        Err(TimecodeChaseError::InvalidBlockFrames)
    );
    assert_eq!(
        engine.step_dropout(0),
        Err(TimecodeChaseError::InvalidBlockFrames)
    );
    assert_eq!(ChaseLockState::Acquiring.label(), "捕获中");
    assert_eq!(ChaseLockState::Slewing.label(), "牵引校准");
    assert_eq!(ChaseLockState::Locked.label(), "已锁定");
    assert_eq!(ChaseLockState::Flywheeling.label(), "飞轮保持");
    assert_eq!(ChaseLockState::Fault.label(), "故障");
    Ok(())
}

#[test]
fn chase_config_validation_rejects_invalid_params() {
    let base = ChaseLockConfig {
        sample_rate_hz: 48_000,
        expected_rate: FrameRate::Fps30,
        sync_source: SyncSource::Mtc,
        lock_window_frames: 0.25,
        unlock_window_frames: 0.75,
        hard_jam_threshold_frames: 4.0,
        lock_confirm_frames: 4,
        max_flywheel_frames: 8,
        max_slew_ppm: 2_000.0,
        kp_gain: 500.0,
        ki_gain: 50.0,
        offset_samples: 0,
    };
    assert!(base.validate().is_ok());

    let mut bad = base;
    bad.unlock_window_frames = 0.25;
    assert!(bad.validate().is_err());

    let mut bad_src = base;
    bad_src.sync_source = SyncSource::InternalClock;
    bad_src.lock_confirm_frames = 0;
    assert!(bad_src.validate().is_err());
}

#[test]
fn multi_machine_fleet_lock_evaluation() -> Result<(), TimecodeChaseError> {
    assert_eq!(
        evaluate_fleet_lock(&[], 0.5),
        Err(TimecodeChaseError::EmptyFleetSnapshots)
    );
    assert_eq!(
        evaluate_fleet_lock(
            &[MultiMachineSnapshot {
                machine_id: 1,
                state: ChaseLockState::Locked,
                phase_error_frames: 0.0,
                varispeed_ppm: 0.0,
            }],
            0.0,
        ),
        Err(TimecodeChaseError::InvalidSkewBudget)
    );

    let snapshots = [
        MultiMachineSnapshot {
            machine_id: 1,
            state: ChaseLockState::Locked,
            phase_error_frames: -0.05,
            varispeed_ppm: 10.0,
        },
        MultiMachineSnapshot {
            machine_id: 2,
            state: ChaseLockState::Locked,
            phase_error_frames: 0.08,
            varispeed_ppm: -12.0,
        },
        MultiMachineSnapshot {
            machine_id: 3,
            state: ChaseLockState::Flywheeling,
            phase_error_frames: 0.12,
            varispeed_ppm: 5.0,
        },
    ];
    let report = evaluate_fleet_lock(&snapshots, 0.25)?;
    assert_eq!(report.machine_count, 3);
    assert_eq!(report.locked_count, 2);
    assert_eq!(report.flywheeling_count, 1);
    assert_eq!(report.unlocked_count, 0);
    assert_eq!(report.fault_count, 0);
    assert!(!report.all_locked);
    assert!(report.within_skew_budget);
    assert!((report.peak_to_peak_skew_frames - 0.17).abs() < 1e-9);
    assert!((report.max_abs_error_frames - 0.12).abs() < 1e-9);
    Ok(())
}
