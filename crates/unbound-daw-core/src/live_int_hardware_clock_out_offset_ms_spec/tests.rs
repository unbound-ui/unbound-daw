use super::*;

fn sample_request(mode: StartBeatAlignmentMode) -> StartAlignmentRequest {
    StartAlignmentRequest {
        bpm: 120.0,
        sample_rate_hz: 48_000,
        current_clock_pulse: 0,
        time_signature: TimeSignatureSpec {
            numerator: 4,
            denominator: 4,
        },
        alignment_mode: mode,
        resume_from_continue: false,
        follow_pulses: 4,
    }
}

#[test]
fn clock_interval_matches_120_bpm_24ppqn() {
    let interval = midi_clock_interval_ms(120.0).ok();
    assert!(interval.is_some());
    if let Some(ms) = interval {
        assert!((ms - (500.0 / 24.0)).abs() < 1e-6);
    }
}

#[test]
fn rejects_invalid_bpm_and_sample_rate() {
    assert!(matches!(
        midi_clock_interval_ms(0.0),
        Err(ClockOutOffsetError::InvalidBpm(_))
    ));
    assert!(matches!(
        midi_clock_interval_ms(f64::NAN),
        Err(ClockOutOffsetError::InvalidBpm(_))
    ));
    assert!(matches!(
        ms_to_samples(10.0, 4000),
        Err(ClockOutOffsetError::InvalidSampleRate(4000))
    ));
}

#[test]
fn aligns_next_beat_next_bar_and_count_in() {
    let ts = TimeSignatureSpec {
        numerator: 4,
        denominator: 4,
    };
    assert_eq!(
        align_target_clock_pulse(10, &ts, StartBeatAlignmentMode::NextBeat).ok(),
        Some(24)
    );
    assert_eq!(
        align_target_clock_pulse(25, &ts, StartBeatAlignmentMode::NextBar).ok(),
        Some(96)
    );
    assert_eq!(
        align_target_clock_pulse(25, &ts, StartBeatAlignmentMode::CountInBars { bars: 2 }).ok(),
        Some(288)
    );
    assert_eq!(
        align_target_clock_pulse(7, &ts, StartBeatAlignmentMode::QuantizedClock { clocks: 6 }).ok(),
        Some(12)
    );
}

#[test]
fn rejects_invalid_time_signature_and_quantize_options() {
    let bad_ts = TimeSignatureSpec {
        numerator: 0,
        denominator: 4,
    };
    assert!(bad_ts.validate().is_err());
    let valid_ts = TimeSignatureSpec {
        numerator: 3,
        denominator: 4,
    };
    assert!(matches!(
        align_target_clock_pulse(
            0,
            &valid_ts,
            StartBeatAlignmentMode::QuantizedClock { clocks: 0 }
        ),
        Err(ClockOutOffsetError::InvalidQuantizeClocks(0))
    ));
    assert!(matches!(
        align_target_clock_pulse(
            0,
            &valid_ts,
            StartBeatAlignmentMode::CountInBars { bars: 0 }
        ),
        Err(ClockOutOffsetError::ZeroCountInBars)
    ));
}

#[test]
fn encodes_realtime_and_spp_bytes_correctly() {
    assert_eq!(MidiRealtimeMessage::TimingClock.encode_bytes(), vec![0xF8]);
    assert_eq!(MidiRealtimeMessage::Start.encode_bytes(), vec![0xFA]);
    assert_eq!(MidiRealtimeMessage::Continue.encode_bytes(), vec![0xFB]);
    assert_eq!(MidiRealtimeMessage::Stop.encode_bytes(), vec![0xFC]);
    assert_eq!(
        MidiRealtimeMessage::SongPositionPointer { sixteenths: 0x0123 }.encode_bytes(),
        vec![0xF2, 0x23, 0x02]
    );
}

#[test]
fn negative_offset_triggers_pre_roll_for_hardware_compensation() {
    let mut spec = HardwareClockOutSpec::new();
    let mut profile =
        HardwareClockOutProfile::new("din-1", "TR-8S 鼓机", MidiInterfaceKind::DinFivePin);
    profile.user_offset_ms = -8.0;
    profile.driver_latency_ms = 1.5;
    profile.hardware_jitter_ms = 0.4;
    assert!(spec.register_profile(profile).is_ok());

    let req = sample_request(StartBeatAlignmentMode::Immediate);
    let plan = spec.plan_port("din-1", &req).ok();
    assert!(plan.is_some());
    if let Some(p) = plan {
        assert!(p.requires_pre_roll);
        let expected_effective = -8.0 - 1.5 - 0.32;
        assert!((p.effective_offset_ms - expected_effective).abs() < 1e-6);
        assert!((p.pre_roll_ms - expected_effective.abs()).abs() < 1e-6);
        assert_eq!(p.stability_grade, ClockStabilityGrade::Tight);
        assert_eq!(p.messages.len(), 5);
        assert_eq!(p.messages[0].message, MidiRealtimeMessage::Start);
        assert_eq!(p.messages[1].message, MidiRealtimeMessage::TimingClock);
    }
}

#[test]
fn continue_mode_emits_spp_before_continue_message() {
    let mut spec = HardwareClockOutSpec::new();
    let profile =
        HardwareClockOutProfile::new("usb-1", "Digitakt 采样器", MidiInterfaceKind::UsbMidi);
    assert!(spec.register_profile(profile).is_ok());

    let mut req = sample_request(StartBeatAlignmentMode::NextBeat);
    req.current_clock_pulse = 18;
    req.resume_from_continue = true;
    req.follow_pulses = 2;

    let plan = spec.plan_port("usb-1", &req).ok();
    assert!(plan.is_some());
    if let Some(p) = plan {
        assert_eq!(p.target_clock_pulse, 24);
        assert_eq!(p.target_bar, 1);
        assert_eq!(p.target_beat, 2);
        assert_eq!(p.spp_value, Some(4));
        assert_eq!(
            p.messages[0].message,
            MidiRealtimeMessage::SongPositionPointer { sixteenths: 4 }
        );
        assert_eq!(p.messages[1].message, MidiRealtimeMessage::Continue);
        assert_eq!(p.messages[2].message, MidiRealtimeMessage::TimingClock);
    }
}

#[test]
fn multi_port_report_tracks_skew_spread_and_degraded_ports() {
    let mut spec = HardwareClockOutSpec::new();

    let mut p1 = HardwareClockOutProfile::new("usb-main", "主合成器", MidiInterfaceKind::UsbMidi);
    p1.driver_latency_ms = 0.5;
    p1.hardware_jitter_ms = 0.3;

    let mut p2 = HardwareClockOutProfile::new("ble-aux", "便携控制器", MidiInterfaceKind::BleMidi);
    p2.driver_latency_ms = 1.0;
    p2.hardware_jitter_ms = 6.2;

    let mut disabled =
        HardwareClockOutProfile::new("rtp-off", "备用节点", MidiInterfaceKind::RtpMidi);
    disabled.enabled = false;

    assert!(spec.register_profile(p1).is_ok());
    assert!(spec.register_profile(p2).is_ok());
    assert!(spec.register_profile(disabled).is_ok());
    assert_eq!(spec.enabled_port_ids().len(), 2);

    let req = sample_request(StartBeatAlignmentMode::NextBar);
    let report = spec.plan_all_enabled(&req).ok();
    assert!(report.is_some());
    if let Some(r) = report {
        assert_eq!(r.per_port_plans.len(), 2);
        assert!(r.degraded_ports.contains("ble-aux"));
        assert!(!r.degraded_ports.contains("usb-main"));
        assert!(r.skew_spread_ms > 7.0);
        let summary = spec.format_summary_zh(&r);
        assert!(summary.contains("外部硬件 MIDI 时钟对齐方案"));
        assert!(summary.contains("主合成器"));
        assert!(summary.contains("便携控制器"));
    }
}

#[test]
fn profile_registry_enforces_validation_and_updates() {
    let mut spec = HardwareClockOutSpec::new();
    let mut bad = HardwareClockOutProfile::new("  ", "无效端口", MidiInterfaceKind::DinFivePin);
    assert!(spec.register_profile(bad.clone()).is_err());

    bad.port_id = "din-a".to_string();
    bad.user_offset_ms = 600.0;
    assert!(spec.register_profile(bad.clone()).is_err());

    bad.user_offset_ms = -4.0;
    assert!(spec.register_profile(bad.clone()).is_ok());
    assert!(matches!(
        spec.register_profile(bad),
        Err(ClockOutOffsetError::DuplicatePortId(_))
    ));
    assert!(spec.update_offset_ms("din-a", 12.5).is_ok());
    assert_eq!(
        spec.get_profile("din-a").map(|p| p.user_offset_ms),
        Some(12.5)
    );
    assert!(spec.remove_profile("din-a").is_ok());
    assert_eq!(spec.profile_count(), 0);
}

#[test]
fn error_messages_are_chinese_and_spp_overflow_rejected() {
    let err = clock_pulse_to_spp((MAX_SPP_VALUE as u64 + 1) * 6);
    assert!(matches!(
        err,
        Err(ClockOutOffsetError::SongPositionOutOfRange(_))
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("超出"));
    }
}
