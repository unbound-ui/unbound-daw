use super::*;
use std::collections::BTreeSet;

fn make_rates(rates: &[u32]) -> BTreeSet<u32> {
    rates.iter().copied().collect()
}

fn make_tags(tags: &[&str]) -> BTreeSet<String> {
    tags.iter().map(|s| (*s).to_string()).collect()
}

fn make_domain(id: u8, rates: &[u32]) -> UsbClockDomain {
    match UsbClockDomain::new(id, true, true, make_rates(rates)) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "构造时钟域失败：{}", err);
            UsbClockDomain {
                domain_id: id,
                is_internal: true,
                is_programmable: true,
                supported_rates: make_rates(&[48_000]),
            }
        }
    }
}

fn make_endpoint(address: u8, dir: UsbEndpointDirection, sync: UsbSyncType) -> UsbEndpointSpec {
    match UsbEndpointSpec::new(address, dir, sync, 512, 1, 2) {
        Ok(ep) => ep,
        Err(err) => {
            assert!(false, "构造端点失败：{}", err);
            UsbEndpointSpec {
                address,
                direction: dir,
                sync_type: sync,
                max_packet_size: 512,
                interval_exponent: 1,
                slot_count: 2,
            }
        }
    }
}

fn make_fingerprint(
    id: &str,
    vid: u16,
    pid: u16,
    serial: Option<&str>,
    port: &str,
    class_version: UsbAudioClassVersion,
    in_ch: u16,
    out_ch: u16,
    rates: &[u32],
) -> UsbDeviceFingerprint {
    UsbDeviceFingerprint {
        device_id: id.to_string(),
        vendor_id: vid,
        product_id: pid,
        bcd_device: 0x0200,
        serial_number: serial.map(str::to_string),
        manufacturer: String::from("UnboundAudio"),
        product_name: String::from("StudioUSB 2x2"),
        bus_topology_path: port.to_string(),
        class_version,
        input_channels: in_ch,
        output_channels: out_ch,
        endpoints: vec![
            make_endpoint(
                0x01,
                UsbEndpointDirection::HostToDevice,
                UsbSyncType::Asynchronous,
            ),
            make_endpoint(
                0x81,
                UsbEndpointDirection::DeviceToHost,
                UsbSyncType::Asynchronous,
            ),
        ],
        clock_domains: vec![make_domain(1, rates)],
        capability_tags: make_tags(&["low_latency", "duplex"]),
    }
}

fn make_profile(device_id: &str, rate: u32, buffer_frames: usize) -> DeviceAudioProfile {
    DeviceAudioProfile {
        device_id: device_id.to_string(),
        sample_rate: rate,
        buffer_frames,
        sample_format: SampleFormatKind::Float32,
        clock_domain_id: 1,
        input_channels: vec![
            ChannelDescriptor {
                index: 0,
                direction: ChannelDirection::Input,
                role: ChannelRole::StereoLeft,
                label: String::from("Mic 1"),
                stereo_pair_group: Some(0),
                enabled: true,
            },
            ChannelDescriptor {
                index: 1,
                direction: ChannelDirection::Input,
                role: ChannelRole::StereoRight,
                label: String::from("Mic 2"),
                stereo_pair_group: Some(0),
                enabled: true,
            },
        ],
        output_channels: vec![
            ChannelDescriptor {
                index: 0,
                direction: ChannelDirection::Output,
                role: ChannelRole::MainLeft,
                label: String::from("Main L"),
                stereo_pair_group: Some(0),
                enabled: true,
            },
            ChannelDescriptor {
                index: 1,
                direction: ChannelDirection::Output,
                role: ChannelRole::MainRight,
                label: String::from("Main R"),
                stereo_pair_group: Some(0),
                enabled: true,
            },
        ],
    }
}

#[test]
fn uac_version_protocol_and_rate_flags() {
    assert_eq!(UsbAudioClassVersion::Uac1.protocol_code(), 0x00);
    assert_eq!(UsbAudioClassVersion::Uac2.protocol_code(), 0x20);
    assert_eq!(UsbAudioClassVersion::Uac3.protocol_code(), 0x30);
    assert_eq!(
        UsbAudioClassVersion::from_protocol_code(0x20),
        Some(UsbAudioClassVersion::Uac2)
    );
    assert_eq!(UsbAudioClassVersion::from_protocol_code(0xff), None);
    assert!(!UsbAudioClassVersion::Uac1.supports_high_sample_rates());
    assert!(UsbAudioClassVersion::Uac2.supports_high_sample_rates());
    assert!(UsbAudioClassVersion::Uac3.supports_high_sample_rates());
    assert_eq!(UsbAudioClassVersion::Uac2.label(), "UAC2.0");
}

#[test]
fn endpoint_and_clock_domain_validation() {
    let ep_err = UsbEndpointSpec::new(
        0x01,
        UsbEndpointDirection::HostToDevice,
        UsbSyncType::Asynchronous,
        0,
        1,
        2,
    );
    assert!(ep_err.is_err());

    let slot_err = UsbEndpointSpec::new(
        0x01,
        UsbEndpointDirection::HostToDevice,
        UsbSyncType::Adaptive,
        64,
        1,
        0,
    );
    assert!(slot_err.is_err());

    let ok_ep = make_endpoint(
        0x02,
        UsbEndpointDirection::HostToDevice,
        UsbSyncType::Asynchronous,
    );
    assert!(ok_ep.is_async_feedback_capable());

    let empty_domain = UsbClockDomain::new(1, true, true, BTreeSet::new());
    assert!(empty_domain.is_err());

    let domain = make_domain(1, &[44_100, 48_000, 96_000]);
    assert!(domain.supports_rate(48_000));
    assert_eq!(domain.nearest_rate(47_500), Some(48_000));
    assert_eq!(domain.nearest_rate(88_200), Some(96_000));
}

#[test]
fn fingerprint_validation_and_signature_hash() {
    let fp = make_fingerprint(
        "dev-a",
        0x1235,
        0x8210,
        Some("SN-001"),
        "usb1/1-2",
        UsbAudioClassVersion::Uac2,
        2,
        2,
        &[44_100, 48_000],
    );
    assert!(fp.validate().is_ok());
    assert!(fp.has_serial());
    assert_eq!(fp.normalized_serial(), Some(String::from("sn-001")));
    assert!(fp.supports_clock_domain(1));
    assert!(!fp.supports_clock_domain(9));
    assert_eq!(
        fp.all_supported_sample_rates(),
        make_rates(&[44_100, 48_000])
    );

    let mut dup_domain = fp.clone();
    dup_domain.clock_domains.push(make_domain(1, &[48_000]));
    assert!(dup_domain.validate().is_err());

    let mut same_hash = fp.clone();
    same_hash.bus_topology_path = String::from("usb2/2-4");
    assert_eq!(
        fp.canonical_signature_hash(),
        same_hash.canonical_signature_hash()
    );
}

#[test]
fn matcher_exact_relocated_and_conflict_handling() {
    let Ok(mut matcher) = UsbDeviceMatcher::new(FingerprintMatcherConfig::default()) else {
        assert!(false, "创建匹配器失败");
        return;
    };
    let expected = make_fingerprint(
        "dev-orig",
        0x1235,
        0x8210,
        Some("SN-ABC"),
        "usb1/1-1",
        UsbAudioClassVersion::Uac2,
        2,
        2,
        &[48_000],
    );
    assert!(
        matcher
            .register_device(expected.clone(), 1_000, true)
            .is_ok()
    );
    assert!(
        matcher
            .register_device(expected.clone(), 2_000, false)
            .is_err()
    );
    assert_eq!(matcher.registry_len(), 1);

    let relocated = make_fingerprint(
        "dev-reloc",
        0x1235,
        0x8210,
        Some("sn-abc"),
        "usb2/2-3",
        UsbAudioClassVersion::Uac2,
        2,
        2,
        &[48_000],
    );
    let wrong_serial = make_fingerprint(
        "dev-wrong",
        0x1235,
        0x8210,
        Some("SN-XYZ"),
        "usb1/1-1",
        UsbAudioClassVersion::Uac2,
        2,
        2,
        &[48_000],
    );
    let wrong_score = matcher.score_candidate(&expected, &wrong_serial);
    assert_eq!(wrong_score.tier, FingerprintMatchTier::Incompatible);

    let best = matcher.match_best_candidate(&expected, &[wrong_serial, relocated]);
    assert!(best.is_ok());
    if let Ok(score) = best {
        assert_eq!(score.candidate_id, "dev-reloc");
        assert_eq!(score.tier, FingerprintMatchTier::ExactSerialRelocatedPort);
    }

    let removed = matcher.remove_device("dev-orig");
    assert!(removed.is_ok());
    assert_eq!(matcher.registry_len(), 0);
}

#[test]
fn matcher_detects_ambiguous_tie() {
    let Ok(matcher) = UsbDeviceMatcher::new(FingerprintMatcherConfig::default()) else {
        assert!(false, "创建匹配器失败");
        return;
    };
    let expected = make_fingerprint(
        "dev-orig",
        0x1235,
        0x8210,
        None,
        "usb1/1-1",
        UsbAudioClassVersion::Uac2,
        2,
        2,
        &[48_000],
    );
    let cand1 = make_fingerprint(
        "cand-1",
        0x1235,
        0x8210,
        None,
        "usb1/1-2",
        UsbAudioClassVersion::Uac2,
        2,
        2,
        &[48_000],
    );
    let cand2 = make_fingerprint(
        "cand-2",
        0x1235,
        0x8210,
        None,
        "usb1/1-3",
        UsbAudioClassVersion::Uac2,
        2,
        2,
        &[48_000],
    );
    let res = matcher.match_best_candidate(&expected, &[cand1, cand2]);
    assert_eq!(
        res,
        Err(HotplugRecoverError::AmbiguousDeviceMatch { candidate_count: 2 })
    );
}

#[test]
fn mute_guard_fade_out_sanitize_and_fade_in() {
    let cfg = MuteProtectionConfig {
        fade_out_frames: 4,
        fade_in_frames: 4,
        curve: FadeCurveKind::Linear,
        hard_clip_limit: 0.9,
        dc_blocker_alpha: 0.99,
        enable_dc_blocker: false,
        subnormal_floor: 1.0e-12,
    };
    let Ok(mut guard) = TransientMuteGuard::new(cfg, 2) else {
        assert!(false, "创建静音保护器失败");
        return;
    };
    guard.trigger_disconnect_mute();
    assert_eq!(guard.state(), MuteProtectionState::RampingOut);

    let mut block = vec![
        vec![0.5, f32::NAN, 1.5, 0.8],
        vec![0.5, f32::INFINITY, -2.0, 0.8],
    ];
    assert!(guard.process_planar_in_place(&mut block).is_ok());
    assert_eq!(guard.state(), MuteProtectionState::MutedHold);
    assert_eq!(guard.current_gain(), 0.0);
    assert_eq!(block[0][1], 0.0);
    assert_eq!(block[1][1], 0.0);
    assert_eq!(block[0][3], 0.0);
    assert_eq!(block[1][3], 0.0);
    assert_eq!(guard.stats().sanitized_non_finite_samples, 2);
    assert_eq!(guard.stats().completed_fade_outs, 1);

    guard.trigger_reconnect_fade_in();
    let mut in_block = vec![vec![2.0; 4], vec![-2.0; 4]];
    assert!(guard.process_planar_in_place(&mut in_block).is_ok());
    assert_eq!(guard.state(), MuteProtectionState::PassThrough);
    assert_eq!(guard.current_gain(), 1.0);
    assert_eq!(in_block[0][3], 0.9);
    assert_eq!(in_block[1][3], -0.9);
    assert!(guard.stats().clamped_peak_samples >= 2);
    assert_eq!(guard.stats().completed_fade_ins, 1);
}

#[test]
fn dummy_driver_clock_loop_and_budget() {
    let cfg = DummyDriverConfig {
        sample_rate: 48_000,
        buffer_frames: 240,
        input_channels: 2,
        output_channels: 2,
        max_fallback_duration_us: 20_000,
        drift_tolerance_ppm: 500,
    };
    assert_eq!(cfg.block_duration_us(), 5_000);
    let Ok(mut drv) = DummyAudioFallbackDriver::new(cfg) else {
        assert!(false, "创建哑驱动失败");
        return;
    };
    assert!(drv.advance_frames(1_000, 240).is_err());

    let transport = DummyTransportSnapshot {
        timeline_sample: 900,
        is_playing: true,
        loop_enabled: true,
        loop_start_sample: 0,
        loop_end_sample: 1_000,
    };
    assert!(drv.activate(1_000, transport).is_ok());
    assert!(drv.is_active());

    let mut out = vec![vec![0.75; 240], vec![-0.5; 240]];
    let stats_res = drv.advance_block(6_000, &mut out);
    assert!(stats_res.is_ok());
    assert!(out[0].iter().all(|&s| s == 0.0));
    assert!(out[1].iter().all(|&s| s == 0.0));
    assert_eq!(drv.transport().timeline_sample, 140);
    assert_eq!(drv.stats().loop_wraps, 1);
    assert!(drv.is_drift_within_tolerance());

    let warn_res = drv.advance_frames(18_000, 240);
    assert!(warn_res.is_ok());
    assert!(drv.stats().budget_warning_triggered);

    let exceed_res = drv.advance_frames(25_000, 240);
    assert!(matches!(
        exceed_res,
        Err(HotplugRecoverError::DummyFallbackBudgetExceeded { .. })
    ));

    let deactivated = drv.deactivate();
    assert!(deactivated.is_ok());
    assert!(!drv.is_active());
}

#[test]
fn profile_restorer_negotiates_rate_and_remaps_channels() {
    let Ok(mut restorer) = AudioProfileRestorer::new(
        SampleRateRestorePolicy::AllowPriorityList,
        vec![96_000, 44_100],
    ) else {
        assert!(false, "创建配置恢复器失败");
        return;
    };
    let profile = make_profile("dev-a", 48_000, 256);
    assert!(restorer.capture(profile).is_ok());

    let target_fp = make_fingerprint(
        "dev-a-new",
        0x1235,
        0x8210,
        Some("SN-1"),
        "usb1/1-2",
        UsbAudioClassVersion::Uac2,
        1,
        2,
        &[44_100, 96_000],
    );
    let available_in = vec![ChannelDescriptor {
        index: 0,
        direction: ChannelDirection::Input,
        role: ChannelRole::MonoInput,
        label: String::from("Mic 1"),
        stereo_pair_group: None,
        enabled: true,
    }];
    let available_out = vec![
        ChannelDescriptor {
            index: 0,
            direction: ChannelDirection::Output,
            role: ChannelRole::MainLeft,
            label: String::from("Main L"),
            stereo_pair_group: Some(0),
            enabled: true,
        },
        ChannelDescriptor {
            index: 1,
            direction: ChannelDirection::Output,
            role: ChannelRole::MainRight,
            label: String::from("Main R"),
            stereo_pair_group: Some(0),
            enabled: true,
        },
    ];
    let report = restorer.restore_against_device(
        &target_fp,
        &available_in,
        &available_out,
        &[SampleFormatKind::Int24],
    );
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.negotiated_sample_rate, 96_000);
        assert!(r.sample_rate_changed);
        assert_eq!(r.negotiated_format, SampleFormatKind::Int24);
        assert_eq!(r.exact_channel_matches, 2);
        assert_eq!(r.remapped_channels, 1);
        assert_eq!(r.unmapped_muted_channels, 1);
    }
}

#[test]
fn state_machine_backoff_and_exhaustion() {
    let cfg = BackoffConfig {
        initial_delay_us: 100_000,
        max_delay_us: 400_000,
        multiplier_percent: 200,
        jitter_percent: 0,
        max_attempts: 3,
        debounce_us: 10_000,
        probe_timeout_us: 50_000,
        stability_soak_us: 20_000,
        jitter_seed: 42,
    };
    let Ok(mut sm) = HotplugStateMachine::new(cfg, 0) else {
        assert!(false, "创建状态机失败");
        return;
    };
    assert_eq!(sm.compute_backoff_delay_us(1), 100_000);
    assert_eq!(sm.compute_backoff_delay_us(2), 200_000);
    assert_eq!(sm.compute_backoff_delay_us(3), 400_000);
    assert_eq!(sm.compute_backoff_delay_us(4), 400_000);

    assert!(
        sm.apply_event(HotplugEventKind::DeviceDetached, 1_000, "拔出")
            .is_ok()
    );
    assert!(
        sm.apply_event(HotplugEventKind::DebounceExpired, 12_000, "去抖结束")
            .is_ok()
    );
    assert!(
        sm.apply_event(HotplugEventKind::MuteRampCompleted, 15_000, "静音结束")
            .is_ok()
    );
    assert!(
        sm.apply_event(HotplugEventKind::DeviceAttached, 20_000, "重试1")
            .is_ok()
    );
    assert_eq!(
        sm.apply_event(HotplugEventKind::ProbeFailed, 25_000, "探测失败1"),
        Ok(HotplugPhase::DummyFallbackActive)
    );
    assert!(
        sm.apply_event(HotplugEventKind::DeviceAttached, 130_000, "重试2")
            .is_ok()
    );
    assert_eq!(
        sm.apply_event(HotplugEventKind::ProbeFailed, 140_000, "探测失败2"),
        Ok(HotplugPhase::DummyFallbackActive)
    );
    assert!(
        sm.apply_event(HotplugEventKind::DeviceAttached, 350_000, "重试3")
            .is_ok()
    );
    assert_eq!(
        sm.apply_event(HotplugEventKind::ProbeFailed, 360_000, "探测失败3"),
        Ok(HotplugPhase::DegradedManualWait)
    );
    assert_eq!(
        sm.apply_event(HotplugEventKind::ManualRetryRequested, 400_000, "手动重试"),
        Ok(HotplugPhase::ReconnectingProbe)
    );
    assert_eq!(sm.counters().manual_retry_count, 1);
    assert!(
        sm.apply_event(HotplugEventKind::FadeInCompleted, 410_000, "非法")
            .is_err()
    );
}

#[test]
fn coordinator_end_to_end_zero_crash_hotplug_recovery() {
    let mut cfg = HotplugCoordinatorConfig::default();
    cfg.mute.fade_out_frames = 4;
    cfg.mute.fade_in_frames = 4;
    cfg.dummy.buffer_frames = 4;
    cfg.backoff.debounce_us = 10_000;
    cfg.backoff.stability_soak_us = 20_000;

    let Ok(mut coord) = UsbHotplugRecoveryCoordinator::new(cfg, 0) else {
        assert!(false, "创建协调器失败");
        return;
    };

    let fp = make_fingerprint(
        "studio-usb-1",
        0x1235,
        0x8210,
        Some("SER-999"),
        "usb1/1-2",
        UsbAudioClassVersion::Uac2,
        2,
        2,
        &[44_100, 48_000],
    );
    let profile = make_profile("studio-usb-1", 48_000, 4);
    assert!(
        coord
            .bind_initial_device(fp.clone(), profile.clone(), 0)
            .is_ok()
    );

    let transport = DummyTransportSnapshot {
        timeline_sample: 1_000,
        is_playing: true,
        loop_enabled: false,
        loop_start_sample: 0,
        loop_end_sample: 0,
    };

    let rm = coord.on_device_removed(1_000);
    assert!(rm.is_ok());
    assert_eq!(
        coord.diagnostics_snapshot().phase,
        HotplugPhase::DisconnectDebouncing
    );

    let tick1 = coord.tick_time_us(12_000, transport.clone());
    assert!(tick1.is_ok());
    assert_eq!(
        coord.diagnostics_snapshot().phase,
        HotplugPhase::MuteRampingOut
    );

    let mut block = vec![vec![0.4; 4], vec![-0.4; 4]];
    let phase_after_mute = coord.process_audio_block(13_000, &mut block, transport.clone());
    assert_eq!(phase_after_mute, Ok(HotplugPhase::DummyFallbackActive));
    assert!(coord.diagnostics_snapshot().dummy_stats.active);

    let mut dummy_block = vec![vec![0.9; 4], vec![0.9; 4]];
    let phase_dummy = coord.process_audio_block(14_000, &mut dummy_block, transport.clone());
    assert_eq!(phase_dummy, Ok(HotplugPhase::DummyFallbackActive));
    assert!(dummy_block[0].iter().all(|&s| s == 0.0));

    let attach = coord.on_device_attached(
        20_000,
        &[fp],
        &profile.input_channels,
        &profile.output_channels,
        &[SampleFormatKind::Float32],
    );
    assert!(attach.is_ok());
    assert_eq!(
        coord.diagnostics_snapshot().phase,
        HotplugPhase::StabilitySoaking
    );

    let tick2 = coord.tick_time_us(41_000, transport.clone());
    assert!(tick2.is_ok());
    assert_eq!(
        coord.diagnostics_snapshot().phase,
        HotplugPhase::RecoveringFadeIn
    );

    let mut resume_block = vec![vec![0.3; 4], vec![-0.3; 4]];
    let final_phase = coord.process_audio_block(42_000, &mut resume_block, transport);
    assert_eq!(final_phase, Ok(HotplugPhase::Connected));
    assert_eq!(
        coord.diagnostics_snapshot().counters.recovery_success_count,
        1
    );
    assert!(!coord.drain_audit_events().is_empty());
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let err = HotplugRecoverError::NoCompatibleDeviceMatch;
    assert!(err.to_string().contains("兼容"));
    let err2 = HotplugRecoverError::InvalidSampleRate(1_000);
    assert!(err2.to_string().contains("采样率"));
    let err3 = HotplugRecoverError::RetryBudgetExhausted {
        attempts: 5,
        max_attempts: 5,
    };
    assert!(err3.to_string().contains("重试"));
}
