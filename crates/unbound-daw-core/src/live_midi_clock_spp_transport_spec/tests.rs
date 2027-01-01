use super::*;

#[test]
fn midi_realtime_and_spp_codec_roundtrip() {
    let cases = [
        MidiRealtimeMessage::TimingClock,
        MidiRealtimeMessage::Start,
        MidiRealtimeMessage::Continue,
        MidiRealtimeMessage::Stop,
    ];
    for msg in cases {
        let encoded = msg.encode();
        assert_eq!(encoded.len(), 1);
        let decoded = MidiRealtimeMessage::decode(&encoded);
        assert_eq!(decoded, Ok(msg));
    }

    let spp = match SongPositionPointer::new(0x2A55) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "创建 SPP 失败: {err}");
            return;
        }
    };
    let encoded_spp = MidiRealtimeMessage::SongPositionPointer(spp).encode();
    assert_eq!(encoded_spp, vec![0xF2, 0x55, 0x54]);
    assert_eq!(
        MidiRealtimeMessage::decode(&encoded_spp),
        Ok(MidiRealtimeMessage::SongPositionPointer(spp))
    );
    assert_eq!(spp.to_clock_pulses(), 0x2A55 * 6);
    assert_eq!(SongPositionPointer::from_clock_pulses(0x2A55 * 6), Ok(spp));
}

#[test]
fn midi_codec_rejects_invalid_bytes_with_chinese_errors() {
    assert_eq!(
        MidiRealtimeMessage::decode(&[]),
        Err(MidiSyncError::EmptyBytes)
    );
    assert_eq!(
        MidiRealtimeMessage::decode(&[0xF9]),
        Err(MidiSyncError::InvalidStatusByte { byte: 0xF9 })
    );
    assert_eq!(
        MidiRealtimeMessage::decode(&[0xF8, 0x00]),
        Err(MidiSyncError::InvalidMessageLength {
            required: 1,
            actual: 2,
        })
    );
    assert_eq!(
        SongPositionPointer::decode(&[0xF2, 0x80, 0x01]),
        Err(MidiSyncError::DataByteOutOfRange { byte: 0x80 })
    );
    assert_eq!(
        SongPositionPointer::new(0x4000),
        Err(MidiSyncError::SppOutOfRange { value: 0x4000 })
    );

    let msg = MidiSyncError::InvalidStatusByte { byte: 0xF9 }.to_string();
    assert!(msg.contains("非法 MIDI 状态字节"));
}

#[test]
fn transport_state_machine_handles_start_stop_continue_and_spp() {
    let mut sm = MidiTransportStateMachine::new();
    assert_eq!(sm.state(), TransportState::Stopped);

    let t0 = sm.apply(MidiRealtimeMessage::TimingClock);
    assert_eq!(t0.current, TransportState::Stopped);
    assert_eq!(t0.clock_pulses, 0);

    let spp_bar2 = match SongPositionPointer::new(16) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "创建 SPP 失败: {err}");
            return;
        }
    };
    let t1 = sm.apply(MidiRealtimeMessage::SongPositionPointer(spp_bar2));
    assert_eq!(t1.clock_pulses, 96);
    assert_eq!(t1.spp_sixteenths, 16);

    let t2 = sm.apply(MidiRealtimeMessage::Continue);
    assert_eq!(t2.previous, TransportState::Stopped);
    assert_eq!(t2.current, TransportState::Running);
    assert_eq!(t2.clock_pulses, 96);
    assert_eq!(sm.continue_count(), 1);

    for _ in 0..6 {
        sm.apply(MidiRealtimeMessage::TimingClock);
    }
    assert_eq!(sm.clock_pulses(), 102);
    assert_eq!(sm.current_spp_sixteenths(), 17);

    let spp_pending = match SongPositionPointer::new(32) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "创建 SPP 失败: {err}");
            return;
        }
    };
    sm.apply(MidiRealtimeMessage::SongPositionPointer(spp_pending));
    assert_eq!(sm.clock_pulses(), 102);
    assert_eq!(sm.pending_spp(), Some(spp_pending));

    let t3 = sm.apply(MidiRealtimeMessage::Stop);
    assert_eq!(t3.current, TransportState::Paused);
    assert_eq!(sm.stop_count(), 1);

    let t4 = sm.apply(MidiRealtimeMessage::Continue);
    assert_eq!(t4.current, TransportState::Running);
    assert_eq!(t4.clock_pulses, 192);
    assert_eq!(sm.pending_spp(), None);

    let t5 = sm.apply(MidiRealtimeMessage::Start);
    assert_eq!(t5.current, TransportState::Running);
    assert_eq!(t5.clock_pulses, 0);
    assert_eq!(sm.start_count(), 1);
}

#[test]
fn master_clock_generator_24_ppqn_accuracy_without_drift() {
    let mut clock = match MasterClockGenerator::new(120_000) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "创建主时钟失败: {err}");
            return;
        }
    };
    assert_eq!(ppqn(), 24);
    assert_eq!(clocks_per_sixteenth(), 6);
    assert_eq!(max_spp_value(), 0x3FFF);
    assert_eq!(clock.advance_us(100_000).len(), 0);

    assert_eq!(clock.start(), MidiRealtimeMessage::Start);
    assert!(clock.is_running());

    let mut total_pulses = 0usize;
    for _ in 0..1000 {
        total_pulses += clock.advance_us(1_000).len();
    }
    assert_eq!(total_pulses, 48);
    assert_eq!(clock.emitted_pulses(), 48);

    assert_eq!(clock.stop(), MidiRealtimeMessage::Stop);
    assert!(!clock.is_running());
    assert_eq!(clock.advance_us(500_000).len(), 0);
    assert_eq!(clock.resume(), MidiRealtimeMessage::Continue);
    assert!(clock.is_running());

    assert_eq!(
        MasterClockGenerator::new(10_000),
        Err(MidiSyncError::InvalidBpm { bpm_milli: 10_000 })
    );
}

#[test]
fn follower_pll_filters_jitter_locks_and_relocks_after_timeout() {
    let config = JitterFilterConfig {
        median_window_size: 5,
        ema_alpha_ppm: 300_000,
        pll_kp_ppm: 250_000,
        pll_ki_ppm: 20_000,
        lock_required_pulses: 8,
        lock_jitter_threshold_us: 1_500,
        unlock_timeout_us: 120_000,
        relock_required_pulses: 4,
    };
    let mut pll = match FollowerClockPll::new(config) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "创建从时钟 PLL 失败: {err}");
            return;
        }
    };
    assert_eq!(
        pll.estimated_bpm_milli(),
        Err(MidiSyncError::ClockNotLocked)
    );

    let nominal_interval: u64 = 20_833;
    let mut now: u64 = 1_000_000;
    let mut last_reading = None;

    for i in 0..16u64 {
        let spike: i64 = if i == 6 {
            9_000
        } else if i == 7 {
            -9_000
        } else {
            0
        };
        let ts = if i == 0 {
            now
        } else {
            now = now.saturating_add(nominal_interval);
            (match i64::try_from(now) {
                Ok(v) => v,
                Err(_) => 0,
            } + spike) as u64
        };
        match pll.on_clock_pulse(ts) {
            Ok(reading) => {
                if reading.is_some() {
                    last_reading = reading;
                }
            }
            Err(err) => {
                assert!(false, "从时钟处理脉冲失败: {err}");
                return;
            }
        }
    }

    assert_eq!(pll.lock_state(), ClockLockState::Locked);
    let bpm = match pll.estimated_bpm_milli() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "读取锁定 BPM 失败: {err}");
            return;
        }
    };
    assert!(bpm.abs_diff(120_000) <= 500);
    assert!(last_reading.is_some());

    let lost_state = match pll.check_timeout(now + 200_000) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "超时检查失败: {err}");
            return;
        }
    };
    assert_eq!(lost_state, ClockLockState::Lost);
    assert_eq!(
        pll.estimated_bpm_milli(),
        Err(MidiSyncError::ClockNotLocked)
    );

    let mut resume_ts = now + 250_000;
    for _ in 0..6 {
        let _ = pll.on_clock_pulse(resume_ts);
        resume_ts += nominal_interval;
    }
    assert_eq!(pll.lock_state(), ClockLockState::Locked);
    assert_eq!(pll.relock_count(), 1);
}

#[test]
fn follower_pll_rejects_invalid_config_and_non_monotonic_timestamp() {
    let bad_cfg = JitterFilterConfig {
        median_window_size: 4,
        ..JitterFilterConfig::default()
    };
    assert!(matches!(
        FollowerClockPll::new(bad_cfg),
        Err(MidiSyncError::InvalidJitterFilterConfig { .. })
    ));

    let mut pll = match FollowerClockPll::new(JitterFilterConfig::default()) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "默认配置创建失败: {err}");
            return;
        }
    };
    let _ = pll.on_clock_pulse(50_000);
    assert_eq!(
        pll.on_clock_pulse(49_999),
        Err(MidiSyncError::NonMonotonicTimestamp {
            previous_us: 50_000,
            current_us: 49_999,
        })
    );
}

#[test]
fn mtc_full_frame_sysex_and_quarter_frame_assembly_all_rates() {
    let rates = [
        (MtcFrameRate::Fps24, 23u8),
        (MtcFrameRate::Fps25, 24u8),
        (MtcFrameRate::Fps2997DropFrame, 29u8),
        (MtcFrameRate::Fps30, 29u8),
    ];

    for (rate, max_frame) in rates {
        let tc = match MtcTimecode::new(12, 34, 56, max_frame, rate) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "构造 MTC 时间码失败: {err}");
                return;
            }
        };
        let sysex = tc.encode_full_frame_sysex();
        assert_eq!(sysex[0], 0xF0);
        assert_eq!(sysex[1..5], [0x7F, 0x7F, 0x01, 0x01]);
        assert_eq!(sysex[9], 0xF7);
        assert_eq!(MtcTimecode::decode_full_frame_sysex(&sysex), Ok(tc));

        let qfs = tc.to_quarter_frames();
        let mut assembler = MtcQuarterFrameAssembler::new();
        let mut assembled = None;
        for qf in qfs {
            let encoded = qf.encode();
            let decoded = match MtcQuarterFrame::decode(&encoded) {
                Ok(v) => v,
                Err(err) => {
                    assert!(false, "解码四分之一帧失败: {err}");
                    return;
                }
            };
            match assembler.push(decoded) {
                Ok(res) => assembled = res,
                Err(err) => {
                    assert!(false, "拼接四分之一帧失败: {err}");
                    return;
                }
            }
        }
        let frame = match assembled {
            Some(f) => f,
            None => {
                assert!(false, "8 片拼接后应产出完整 MTC 时间码");
                return;
            }
        };
        assert_eq!(frame.raw, tc);
        assert_eq!(frame.direction, MtcDirection::Forward);
        assert_eq!(frame.compensated, tc.advance_frames(2));
    }
}

#[test]
fn mtc_drop_frame_validation_and_rollover() {
    assert_eq!(
        MtcTimecode::new(0, 1, 0, 0, MtcFrameRate::Fps2997DropFrame),
        Err(MidiSyncError::MtcDropFrameIllegalTimecode {
            minutes: 1,
            seconds: 0,
            frames: 0,
        })
    );
    assert!(MtcTimecode::new(0, 10, 0, 0, MtcFrameRate::Fps2997DropFrame).is_ok());

    let before_drop = match MtcTimecode::new(0, 0, 59, 29, MtcFrameRate::Fps2997DropFrame) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构造丢帧边界时间码失败: {err}");
            return;
        }
    };
    let after_drop = before_drop.advance_frames(1);
    assert_eq!(after_drop.minutes, 1);
    assert_eq!(after_drop.seconds, 0);
    assert_eq!(after_drop.frames, 2);
    assert_eq!(
        after_drop.to_total_frames(),
        before_drop.to_total_frames() + 1
    );

    let mut assembler = MtcQuarterFrameAssembler::new();
    let bad_qf = match MtcQuarterFrame::new(3, 5) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构造四分之一帧失败: {err}");
            return;
        }
    };
    assert_eq!(
        assembler.push(bad_qf),
        Err(MidiSyncError::MtcQuarterFrameOutOfOrder {
            wanted_piece: 0,
            actual_piece: 3,
        })
    );
}

#[test]
fn spp_alignment_and_musical_position_conversion() {
    let sig_4_4 = match TimeSignature::new(4, 4) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构造 4/4 拍号失败: {err}");
            return;
        }
    };
    assert_eq!(sig_4_4.sixteenths_per_beat(), 4);
    assert_eq!(sig_4_4.sixteenths_per_bar(), 16);

    let spp = match musical_position_to_spp(3, 2, 3, sig_4_4) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "转换音乐位置到 SPP 失败: {err}");
            return;
        }
    };
    assert_eq!(spp.sixteenth_notes(), 38);

    let pos = spp_to_musical_position(spp, sig_4_4);
    assert_eq!(pos.bar, 3);
    assert_eq!(pos.beat, 2);
    assert_eq!(pos.sixteenth, 3);

    assert_eq!(
        align_spp(
            spp,
            sig_4_4,
            SppAlignmentBoundary::Beat,
            SppAlignmentMode::Floor
        )
        .map(SongPositionPointer::sixteenth_notes),
        Ok(36)
    );
    assert_eq!(
        align_spp(
            spp,
            sig_4_4,
            SppAlignmentBoundary::Beat,
            SppAlignmentMode::Nearest
        )
        .map(SongPositionPointer::sixteenth_notes),
        Ok(40)
    );
    assert_eq!(
        align_spp(
            spp,
            sig_4_4,
            SppAlignmentBoundary::Bar,
            SppAlignmentMode::Ceil
        )
        .map(SongPositionPointer::sixteenth_notes),
        Ok(48)
    );

    let sig_6_8 = match TimeSignature::new(6, 8) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构造 6/8 拍号失败: {err}");
            return;
        }
    };
    assert_eq!(sig_6_8.sixteenths_per_beat(), 2);
    assert_eq!(sig_6_8.sixteenths_per_bar(), 12);
    assert!(TimeSignature::new(4, 3).is_err());
}

#[test]
fn multi_port_offset_compensation_and_preroll() {
    let mut table = MultiPortOffsetTable::new();
    let ports = [
        MidiSyncPortConfig {
            port_id: "synth_main".to_string(),
            role: PortSyncRole::ClockOut,
            offset_us: -12_000,
            send_spp_on_locate: true,
            enabled: true,
        },
        MidiSyncPortConfig {
            port_id: "lighting_mtc".to_string(),
            role: PortSyncRole::MtcOut,
            offset_us: 8_500,
            send_spp_on_locate: false,
            enabled: true,
        },
        MidiSyncPortConfig {
            port_id: "backup_disabled".to_string(),
            role: PortSyncRole::ClockAndMtcOut,
            offset_us: -50_000,
            send_spp_on_locate: true,
            enabled: false,
        },
    ];

    for cfg in ports {
        assert!(table.upsert_port(cfg).is_ok());
    }
    let enabled = table.enabled_ports();
    assert_eq!(enabled.len(), 2);
    assert!(enabled.contains("synth_main"));
    assert!(enabled.contains("lighting_mtc"));

    let schedule_early = table.compute_compensated_schedule(5_000);
    assert_eq!(schedule_early.preroll_us, 7_000);
    assert_eq!(
        schedule_early.dispatch_timestamps_us.get("synth_main"),
        Some(&0)
    );
    assert_eq!(
        schedule_early.dispatch_timestamps_us.get("lighting_mtc"),
        Some(&20_500)
    );
    assert_eq!(
        schedule_early.dispatch_timestamps_us.get("backup_disabled"),
        None
    );

    let schedule_later = table.compute_compensated_schedule(100_000);
    assert_eq!(schedule_later.preroll_us, 0);
    assert_eq!(
        schedule_later.dispatch_timestamps_us.get("synth_main"),
        Some(&88_000)
    );
    assert_eq!(
        schedule_later.dispatch_timestamps_us.get("lighting_mtc"),
        Some(&108_500)
    );

    assert!(
        table
            .upsert_port(MidiSyncPortConfig {
                port_id: "overflow_port".to_string(),
                role: PortSyncRole::ClockOut,
                offset_us: 900_000,
                send_spp_on_locate: false,
                enabled: true,
            })
            .is_err()
    );
    assert!(table.remove_port("missing_port").is_err());
    assert!(table.remove_port("backup_disabled").is_ok());
    assert_eq!(table.get_port("backup_disabled"), None);
}
