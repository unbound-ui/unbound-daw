use super::*;

#[test]
fn all_ten_smpte_frame_rates_metadata_and_roundtrip() {
    let rates = SmpteFrameRate::all();
    assert_eq!(rates.len(), 10);
    for rate in rates {
        let (num, den) = rate.exact_ratio();
        assert!(num > 0 && den > 0);
        assert!(rate.frames_per_day() > 0);
        let sample_frames = [
            0_u64,
            1,
            1799,
            1800,
            17_981,
            17_982,
            rate.frames_per_day() - 1,
        ];
        for frame_num in sample_frames {
            let tc = match SmpteTimecode::from_frame_number(frame_num, rate) {
                Ok(v) => v,
                Err(e) => {
                    assert!(false, "意外失败: {}", e);
                    return;
                }
            };
            assert_eq!(tc.to_frame_number(), frame_num);
            let sample = match timecode_to_sample(tc, 48_000) {
                Ok(v) => v,
                Err(e) => {
                    assert!(false, "采样点换算失败: {}", e);
                    return;
                }
            };
            let mapped = match sample_to_timecode(sample, rate, 48_000) {
                Ok(v) => v,
                Err(e) => {
                    assert!(false, "采样点反向换算失败: {}", e);
                    return;
                }
            };
            assert_eq!(mapped.frame_number, frame_num);
            assert_eq!(mapped.timecode, tc);
            assert_eq!(mapped.frame_start_sample, sample);
            assert_eq!(mapped.subframe_offset_samples, 0);
        }
    }
}

#[test]
fn drop_frame_2997_boundaries_and_rejections() {
    let rate = SmpteFrameRate::Fps2997Drop;
    assert!(rate.is_drop_frame());
    assert_eq!(rate.drop_frames_per_minute(), 2);
    assert_eq!(rate.frames_per_day(), 2_589_408);

    let before_drop = SmpteTimecode::new(0, 0, 59, 29, rate);
    let after_drop = SmpteTimecode::new(0, 1, 0, 2, rate);
    let Ok(before_tc) = before_drop else {
        assert!(false, "00:00:59;29 必须合法");
        return;
    };
    let Ok(after_tc) = after_drop else {
        assert!(false, "00:01:00;02 必须合法");
        return;
    };
    assert_eq!(before_tc.to_frame_number(), 1_799);
    assert_eq!(after_tc.to_frame_number(), 1_800);
    assert_eq!(after_tc.format_label(), "00:01:00;02");

    let illegal_00 = SmpteTimecode::new(0, 1, 0, 0, rate);
    let illegal_01 = SmpteTimecode::new(0, 1, 0, 1, rate);
    assert!(matches!(
        illegal_00,
        Err(TimecodeError::InvalidDropFrameLabel {
            minutes: 1,
            frames: 0,
            dropped_count: 2,
            ..
        })
    ));
    assert!(matches!(
        illegal_01,
        Err(TimecodeError::InvalidDropFrameLabel {
            minutes: 1,
            frames: 1,
            dropped_count: 2,
            ..
        })
    ));

    let tenth_min = SmpteTimecode::new(0, 10, 0, 0, rate);
    let Ok(tenth_tc) = tenth_min else {
        assert!(false, "十分钟整点 00:10:00;00 必须合法");
        return;
    };
    assert_eq!(tenth_tc.to_frame_number(), 17_982);
    assert_eq!(SmpteTimecode::from_frame_number(17_982, rate), Ok(tenth_tc));
    assert_eq!(
        SmpteTimecode::from_frame_number(17_981, rate),
        SmpteTimecode::new(0, 9, 59, 29, rate)
    );
}

#[test]
fn drop_frame_5994_boundaries_and_rejections() {
    let rate = SmpteFrameRate::Fps5994Drop;
    assert!(rate.is_drop_frame());
    assert_eq!(rate.drop_frames_per_minute(), 4);
    assert_eq!(rate.frames_per_day(), 5_178_816);

    for invalid_f in 0..4_u8 {
        assert!(matches!(
            SmpteTimecode::new(0, 1, 0, invalid_f, rate),
            Err(TimecodeError::InvalidDropFrameLabel {
                dropped_count: 4,
                ..
            })
        ));
    }
    let Ok(first_valid) = SmpteTimecode::new(0, 1, 0, 4, rate) else {
        assert!(false, "00:01:00;04 必须合法");
        return;
    };
    assert_eq!(first_valid.to_frame_number(), 3_600);
    assert_eq!(
        SmpteTimecode::from_frame_number(3_600, rate),
        Ok(first_valid)
    );

    let Ok(tenth_valid) = SmpteTimecode::new(0, 10, 0, 0, rate) else {
        assert!(false, "00:10:00;00 在 59.94 丢帧下必须合法");
        return;
    };
    assert_eq!(tenth_valid.to_frame_number(), 35_964);
    assert_eq!(
        SmpteTimecode::from_frame_number(35_964, rate),
        Ok(tenth_valid)
    );
}

#[test]
fn timecode_validation_and_sample_error_paths() {
    assert!(matches!(
        SmpteTimecode::new(24, 0, 0, 0, SmpteFrameRate::Fps24),
        Err(TimecodeError::HoursOutOfRange { hours: 24 })
    ));
    assert!(matches!(
        SmpteTimecode::new(0, 60, 0, 0, SmpteFrameRate::Fps25),
        Err(TimecodeError::MinutesOutOfRange { minutes: 60 })
    ));
    assert!(matches!(
        SmpteTimecode::new(0, 0, 60, 0, SmpteFrameRate::Fps30),
        Err(TimecodeError::SecondsOutOfRange { seconds: 60 })
    ));
    assert!(matches!(
        SmpteTimecode::new(0, 0, 0, 25, SmpteFrameRate::Fps25),
        Err(TimecodeError::FramesOutOfRange {
            frames: 25,
            nominal_fps: 25
        })
    ));
    assert!(matches!(
        SmpteTimecode::from_frame_number(2_592_000, SmpteFrameRate::Fps30),
        Err(TimecodeError::FrameNumberOutOfRange { .. })
    ));
    assert!(matches!(
        frame_number_to_sample(0, SmpteFrameRate::Fps30, 0),
        Err(TimecodeError::InvalidSampleRate { sample_rate_hz: 0 })
    ));
    assert!(matches!(
        sample_to_frame_number(u64::MAX, SmpteFrameRate::Fps60, 48_000),
        Err(TimecodeError::FrameNumberOutOfRange { .. }) | Err(TimecodeError::ArithmeticOverflow)
    ));

    let Ok(ndf) = SmpteTimecode::new(1, 2, 3, 4, SmpteFrameRate::Fps25) else {
        assert!(false, "25fps 时间码构造失败");
        return;
    };
    assert_eq!(ndf.format_label(), "01:02:03:04");
    let Ok(sample_base) = timecode_to_sample(ndf, 48_000) else {
        assert!(false, "采样点计算失败");
        return;
    };
    let Ok(sub) = sample_to_timecode(sample_base + 120, SmpteFrameRate::Fps25, 48_000) else {
        assert!(false, "子帧偏移映射失败");
        return;
    };
    assert_eq!(sub.timecode, ndf);
    assert_eq!(sub.subframe_offset_samples, 120);
}

#[test]
fn mtc_quarter_frame_forward_reverse_and_discontinuity() {
    let Ok(tc) = SmpteTimecode::new(12, 34, 56, 20, SmpteFrameRate::Fps2997Drop) else {
        assert!(false, "时间码构造失败");
        return;
    };
    let Ok(pieces) = encode_mtc_quarter_frames(tc, TimecodeDirection::Forward) else {
        assert!(false, "正向分片编码失败");
        return;
    };
    let mut asm = MtcQuarterFrameAssembler::default();
    for (idx, piece) in pieces.iter().enumerate() {
        let byte = piece.to_data_byte();
        let Ok(status) = asm.push_data_byte(byte) else {
            assert!(false, "分片注入失败");
            return;
        };
        if idx < 7 {
            assert!(matches!(status, MtcAssemblyStatus::Collecting { .. }));
        } else {
            match status {
                MtcAssemblyStatus::Completed(frame) => {
                    assert_eq!(frame.raw_timecode, tc);
                    assert_eq!(frame.direction, TimecodeDirection::Forward);
                    assert_eq!(
                        frame.compensated_timecode.to_frame_number(),
                        tc.to_frame_number() + 2
                    );
                }
                other => {
                    assert!(false, "期望组帧完成，实际 {:?}", other);
                }
            }
        }
    }
    assert_eq!(asm.completed_count(), 1);

    let Ok(rev_pieces) = encode_mtc_quarter_frames(tc, TimecodeDirection::Reverse) else {
        assert!(false, "反向分片编码失败");
        return;
    };
    for (idx, piece) in rev_pieces.iter().enumerate() {
        let Ok(status) = asm.push_piece(*piece) else {
            assert!(false, "反向分片注入失败");
            return;
        };
        if idx == 7 {
            match status {
                MtcAssemblyStatus::Completed(frame) => {
                    assert_eq!(frame.raw_timecode, tc);
                    assert_eq!(frame.compensated_timecode, tc);
                    assert_eq!(frame.direction, TimecodeDirection::Reverse);
                }
                other => {
                    assert!(false, "期望反向组帧完成，实际 {:?}", other);
                }
            }
        }
    }
    assert_eq!(asm.completed_count(), 2);

    assert!(matches!(
        asm.push_data_byte(0x80),
        Err(TimecodeError::InvalidMtcDataByte { byte: 0x80 })
    ));
    let Ok(disc) = asm.push_piece(MtcQuarterFrame {
        piece_index: 3,
        nibble: 1,
    }) else {
        assert!(false, "乱序分片应触发重置而非错误");
        return;
    };
    assert_eq!(
        disc,
        MtcAssemblyStatus::DiscontinuityReset {
            out_of_order_piece: 3
        }
    );
    assert_eq!(asm.discontinuity_count(), 1);

    assert!(matches!(
        SmpteFrameRate::Fps60.mtc_rate_code(),
        Err(TimecodeError::UnsupportedMtcFrameRate {
            rate: SmpteFrameRate::Fps60
        })
    ));
    assert!(matches!(
        SmpteFrameRate::from_mtc_rate_code(4),
        Err(TimecodeError::InvalidMtcRateCode { code: 4 })
    ));
}

#[test]
fn ltc_80bit_biphase_mark_forward_reverse_and_polarity() {
    let Ok(tc) = SmpteTimecode::new(23, 59, 58, 24, SmpteFrameRate::Fps25) else {
        assert!(false, "LTC 时间码构造失败");
        return;
    };
    let frame = LtcFrame {
        timecode: tc,
        user_bits: 0xA5C3_19F7,
        color_frame_flag: true,
        bgf0: true,
        bgf1: false,
        bgf2: false,
        direction: TimecodeDirection::Forward,
        phase_correction_bit: false,
    };
    let Ok(raw_bytes) = frame.encode_bits() else {
        assert!(false, "LTC 80位编码失败");
        return;
    };
    assert!(LtcFrame::is_biphase_balanced(&raw_bytes));

    for polarity in [LtcPolarity::Normal, LtcPolarity::Inverted] {
        let biphase = encode_biphase_mark(&raw_bytes, polarity);
        let Ok(decoded_wave) = decode_biphase_mark(&biphase) else {
            assert!(false, "双相标记解码失败");
            return;
        };
        assert_eq!(decoded_wave.polarity, polarity);
        assert_eq!(decoded_wave.raw_bytes, raw_bytes);
        let Ok(decoded_frame) =
            LtcFrame::decode_bits(&decoded_wave.raw_bytes, SmpteFrameRate::Fps25)
        else {
            assert!(false, "LTC 帧解码失败");
            return;
        };
        assert_eq!(decoded_frame.timecode, tc);
        assert_eq!(decoded_frame.user_bits, 0xA5C3_19F7);
        assert!(decoded_frame.color_frame_flag);
        assert!(decoded_frame.bgf0);
        assert_eq!(decoded_frame.direction, TimecodeDirection::Forward);
    }

    let rev_frame = LtcFrame {
        direction: TimecodeDirection::Reverse,
        ..frame
    };
    let Ok(rev_bytes) = rev_frame.encode_bits() else {
        assert!(false, "LTC 反向编码失败");
        return;
    };
    let Ok(rev_decoded) = LtcFrame::decode_bits(&rev_bytes, SmpteFrameRate::Fps25) else {
        assert!(false, "LTC 反向解码失败");
        return;
    };
    assert_eq!(rev_decoded.direction, TimecodeDirection::Reverse);
    assert_eq!(rev_decoded.timecode, tc);
    assert_eq!(rev_decoded.user_bits, 0xA5C3_19F7);

    let bad_sync = [0_u8; 10];
    assert!(matches!(
        LtcFrame::decode_bits(&bad_sync, SmpteFrameRate::Fps25),
        Err(TimecodeError::InvalidLtcSyncWord { word: 0 })
    ));
    assert!(matches!(
        decode_biphase_mark(&[1_i8; 10]),
        Err(TimecodeError::InvalidBiphaseHalfCellCount { count: 10 })
    ));
    let mut broken = encode_biphase_mark(&raw_bytes, LtcPolarity::Normal);
    broken[20] = broken[19];
    assert!(matches!(
        decode_biphase_mark(&broken),
        Err(TimecodeError::InvalidBiphaseMarkTransition { bit_index: 10 })
    ));

    let Ok(tc60) = SmpteTimecode::new(0, 0, 0, 0, SmpteFrameRate::Fps60) else {
        assert!(false, "60fps 时间码构造失败");
        return;
    };
    let unsupported = LtcFrame {
        timecode: tc60,
        ..frame
    };
    assert!(matches!(
        unsupported.encode_bits(),
        Err(TimecodeError::UnsupportedLtcFrameRate {
            rate: SmpteFrameRate::Fps60
        })
    ));
}

#[test]
fn chase_sync_hysteresis_flywheel_holdover_and_relock_audit() {
    let cfg = ChaseSyncConfig {
        frame_rate: SmpteFrameRate::Fps25,
        sample_rate_hz: 48_000,
        prelock_confirm_frames: 3,
        lock_enter_window_samples: 48,
        lock_exit_window_samples: 120,
        max_varispeed_ppm: 50_000,
        flywheel_max_frames: 4,
        holdover_max_frames: 6,
        jam_sync_enabled: true,
    };
    let Ok(mut engine) = ChaseSyncEngine::new(cfg) else {
        assert!(false, "追随引擎初始化失败");
        return;
    };
    assert_eq!(engine.state(), ChaseLockState::FreeRunning);
    assert_eq!(engine.config(), cfg);

    for f in 100..103_u64 {
        let Ok(target) = frame_number_to_sample(f, cfg.frame_rate, cfg.sample_rate_hz) else {
            assert!(false, "采样点换算失败");
            return;
        };
        let Ok(rep) = engine.on_incoming_frame(f, target + 10) else {
            assert!(false, "帧推进失败");
            return;
        };
        if f < 102 {
            assert_eq!(rep.state, ChaseLockState::PreLock);
        } else {
            assert_eq!(rep.state, ChaseLockState::Locked);
            assert!(rep.varispeed_ppm < 0);
        }
    }

    let Ok(target_103) = frame_number_to_sample(103, cfg.frame_rate, cfg.sample_rate_hz) else {
        assert!(false, "采样点换算失败");
        return;
    };
    let Ok(hyst_rep) = engine.on_incoming_frame(103, target_103 - 90) else {
        assert!(false, "迟滞窗口内推进失败");
        return;
    };
    assert_eq!(hyst_rep.state, ChaseLockState::Locked);
    assert_eq!(hyst_rep.drift_samples, 90);
    assert!(hyst_rep.varispeed_ppm > 0);

    let Ok(fw_rep) = engine.on_signal_dropout(3) else {
        assert!(false, "失锁进入飞轮失败");
        return;
    };
    assert_eq!(fw_rep.state, ChaseLockState::Flywheel);
    assert_eq!(fw_rep.estimated_frame, 106);

    let Ok(ho_rep) = engine.on_signal_dropout(3) else {
        assert!(false, "飞轮转保持失败");
        return;
    };
    assert_eq!(ho_rep.state, ChaseLockState::HoldOver);
    assert_eq!(ho_rep.estimated_frame, 109);

    let Ok(target_110) = frame_number_to_sample(110, cfg.frame_rate, cfg.sample_rate_hz) else {
        assert!(false, "采样点换算失败");
        return;
    };
    let Ok(relock_rep) = engine.on_incoming_frame(110, target_110 + 12) else {
        assert!(false, "重锁定失败");
        return;
    };
    assert_eq!(relock_rep.state, ChaseLockState::Locked);

    let Ok(target_111) = frame_number_to_sample(111, cfg.frame_rate, cfg.sample_rate_hz) else {
        assert!(false, "采样点换算失败");
        return;
    };
    let Ok(slip_rep) = engine.on_incoming_frame(111, target_111 + 500) else {
        assert!(false, "超窗脱锁处理失败");
        return;
    };
    assert_eq!(slip_rep.state, ChaseLockState::PreLock);

    let kinds: Vec<JamSyncAuditKind> = engine.audit_log().iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        vec![
            JamSyncAuditKind::PreLockStarted,
            JamSyncAuditKind::LockAcquired,
            JamSyncAuditKind::SignalLostToFlywheel,
            JamSyncAuditKind::FlywheelToHoldOver,
            JamSyncAuditKind::RelockedFromHoldOver,
            JamSyncAuditKind::DriftExceededHysteresis,
        ]
    );
    assert_eq!(
        engine.state_visit_counts().get(&ChaseLockState::Locked),
        Some(&2)
    );
}

#[test]
fn chase_sync_config_validation_and_error_display_chinese() {
    let bad_cfg = ChaseSyncConfig {
        frame_rate: SmpteFrameRate::Fps30,
        sample_rate_hz: 48_000,
        prelock_confirm_frames: 2,
        lock_enter_window_samples: 100,
        lock_exit_window_samples: 50,
        max_varispeed_ppm: 25_000,
        flywheel_max_frames: 4,
        holdover_max_frames: 4,
        jam_sync_enabled: true,
    };
    let err = match ChaseSyncEngine::new(bad_cfg) {
        Ok(_) => {
            assert!(false, "非法迟滞配置必须被拒绝");
            return;
        }
        Err(e) => e,
    };
    assert!(matches!(err, TimecodeError::InvalidChaseConfig { .. }));
    let msg = format!("{}", err);
    assert!(msg.contains("脱锁迟滞窗口"));

    let no_jam_cfg = ChaseSyncConfig {
        lock_exit_window_samples: 120,
        jam_sync_enabled: false,
        flywheel_max_frames: 0,
        prelock_confirm_frames: 1,
        ..bad_cfg
    };
    let Ok(mut engine) = ChaseSyncEngine::new(no_jam_cfg) else {
        assert!(false, "禁用飞轮配置应合法");
        return;
    };
    assert!(matches!(
        engine.on_signal_dropout(0),
        Err(TimecodeError::ZeroElapsedFrames)
    ));
    let Ok(t0) = frame_number_to_sample(10, no_jam_cfg.frame_rate, no_jam_cfg.sample_rate_hz)
    else {
        assert!(false, "采样点换算失败");
        return;
    };
    let Ok(locked) = engine.on_incoming_frame(10, t0) else {
        assert!(false, "单帧锁定失败");
        return;
    };
    assert_eq!(locked.state, ChaseLockState::Locked);
    let Ok(lost) = engine.on_signal_dropout(1) else {
        assert!(false, "失锁处理失败");
        return;
    };
    assert_eq!(lost.state, ChaseLockState::FreeRunning);

    let sample_errors = [
        TimecodeError::HoursOutOfRange { hours: 25 },
        TimecodeError::MinutesOutOfRange { minutes: 61 },
        TimecodeError::SecondsOutOfRange { seconds: 61 },
        TimecodeError::FramesOutOfRange {
            frames: 31,
            nominal_fps: 30,
        },
        TimecodeError::InvalidDropFrameLabel {
            hours: 0,
            minutes: 1,
            seconds: 0,
            frames: 0,
            dropped_count: 2,
        },
        TimecodeError::FrameNumberOutOfRange {
            frame_number: 9_999_999,
            max_exclusive: 2_592_000,
        },
        TimecodeError::InvalidSampleRate { sample_rate_hz: 0 },
        TimecodeError::ArithmeticOverflow,
        TimecodeError::UnsupportedMtcFrameRate {
            rate: SmpteFrameRate::Fps50,
        },
        TimecodeError::InvalidMtcRateCode { code: 9 },
        TimecodeError::InvalidMtcDataByte { byte: 0xFF },
        TimecodeError::UnsupportedLtcFrameRate {
            rate: SmpteFrameRate::Fps50,
        },
        TimecodeError::InvalidLtcSyncWord { word: 0x1234 },
        TimecodeError::InvalidLtcBcdField {
            field: "帧个位",
            value: 15,
        },
        TimecodeError::InvalidBiphaseHalfCellCount { count: 80 },
        TimecodeError::InvalidBiphaseMarkTransition { bit_index: 5 },
        TimecodeError::InvalidChaseConfig {
            reason: "测试配置错误",
        },
        TimecodeError::ZeroElapsedFrames,
    ];
    for e in sample_errors {
        let rendered = format!("{}", e);
        assert!(!rendered.is_empty());
        assert!(
            rendered
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
}

#[test]
fn chase_sync_relock_from_flywheel_and_holdover_expiry() {
    let cfg = ChaseSyncConfig {
        frame_rate: SmpteFrameRate::Fps30,
        sample_rate_hz: 48_000,
        prelock_confirm_frames: 1,
        lock_enter_window_samples: 40,
        lock_exit_window_samples: 100,
        max_varispeed_ppm: 30_000,
        flywheel_max_frames: 3,
        holdover_max_frames: 2,
        jam_sync_enabled: true,
    };
    let Ok(mut engine) = ChaseSyncEngine::new(cfg) else {
        assert!(false, "引擎构造失败");
        return;
    };
    let Ok(s0) = frame_number_to_sample(50, cfg.frame_rate, cfg.sample_rate_hz) else {
        assert!(false, "采样点换算失败");
        return;
    };
    let Ok(rep0) = engine.on_incoming_frame(50, s0) else {
        assert!(false, "单帧锁定失败");
        return;
    };
    assert_eq!(rep0.state, ChaseLockState::Locked);

    let Ok(fw) = engine.on_signal_dropout(2) else {
        assert!(false, "进入飞轮失败");
        return;
    };
    assert_eq!(fw.state, ChaseLockState::Flywheel);
    assert_eq!(fw.estimated_frame, 52);

    let Ok(s53) = frame_number_to_sample(53, cfg.frame_rate, cfg.sample_rate_hz) else {
        assert!(false, "采样点换算失败");
        return;
    };
    let Ok(relocked) = engine.on_incoming_frame(53, s53 + 10) else {
        assert!(false, "飞轮重锁失败");
        return;
    };
    assert_eq!(relocked.state, ChaseLockState::Locked);

    let Ok(expired) = engine.on_signal_dropout(6) else {
        assert!(false, "长时失锁推进失败");
        return;
    };
    assert_eq!(expired.state, ChaseLockState::FreeRunning);

    let kinds: Vec<JamSyncAuditKind> = engine.audit_log().iter().map(|r| r.kind).collect();
    assert!(kinds.contains(&JamSyncAuditKind::RelockedFromFlywheel));
    assert!(kinds.contains(&JamSyncAuditKind::HoldOverExpiredToFreeRunning));
}

#[test]
fn ltc_bcd_invalid_digit_rejection_and_2997_drop_flag() {
    let Ok(tc_df) = SmpteTimecode::new(1, 12, 34, 15, SmpteFrameRate::Fps2997Drop) else {
        assert!(false, "29.97丢帧时间码构造失败");
        return;
    };
    let ltc = LtcFrame {
        timecode: tc_df,
        user_bits: 0x0123_4567,
        color_frame_flag: false,
        bgf0: false,
        bgf1: true,
        bgf2: false,
        direction: TimecodeDirection::Forward,
        phase_correction_bit: false,
    };
    let Ok(mut raw) = ltc.encode_bits() else {
        assert!(false, "29.97丢帧LTC编码失败");
        return;
    };
    let Ok(decoded) = LtcFrame::decode_bits(&raw, SmpteFrameRate::Fps30) else {
        assert!(false, "丢帧标志识别失败");
        return;
    };
    assert_eq!(decoded.timecode.rate, SmpteFrameRate::Fps2997Drop);
    assert_eq!(decoded.timecode, tc_df);
    assert!(decoded.bgf1);

    raw[0] = (raw[0] & 0xF0) | 0x0A;
    assert!(matches!(
        LtcFrame::decode_bits(&raw, SmpteFrameRate::Fps2997Drop),
        Err(TimecodeError::InvalidLtcBcdField {
            field: "帧个位",
            value: 10
        })
    ));
}

#[test]
fn drop_frame_full_ten_minute_cycle_contiguous_roundtrip() {
    let rate = SmpteFrameRate::Fps2997Drop;
    for frame_num in 0..17_982_u64 {
        let Ok(tc) = SmpteTimecode::from_frame_number(frame_num, rate) else {
            assert!(false, "十分钟周期内帧号 {} 转换失败", frame_num);
            return;
        };
        assert_eq!(tc.to_frame_number(), frame_num);
    }
}
