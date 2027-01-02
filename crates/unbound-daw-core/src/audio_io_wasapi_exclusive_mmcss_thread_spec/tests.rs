use super::*;

fn sample_topology() -> CoreTopology {
    CoreTopology {
        logical_core_count: 16,
        p_core_mask: 0x00FF,
        e_core_mask: 0xFF00,
        smt_sibling_pairs: vec![(0, 1), (2, 3), (4, 5), (6, 7)],
    }
}

fn default_constraints() -> DevicePeriodConstraints {
    DevicePeriodConstraints::new(48_000, 100_000, 20_000, 128)
        .ok()
        .unwrap_or(DevicePeriodConstraints {
            sample_rate_hz: 48_000,
            default_period_hns: 100_000,
            minimum_period_hns: 20_000,
            dma_alignment_bytes: 128,
        })
}

#[test]
fn test_mmcss_session_lifecycle_and_invalid_transitions() {
    let spec = ThreadPrioritySpec::pro_audio_default();
    assert_eq!(spec.effective_priority(), 24);
    assert_eq!(spec.task_name.task_label(), "Pro Audio");
    assert_eq!(spec.responsiveness_clamped_for_pro_audio(), 10);

    let mut session = match MmcssSession::new(spec) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(session.state, MmcssRegistrationState::Unregistered);
    assert!(session.apply_priority_boost().is_err());
    assert!(session.suspend().is_err());
    assert!(session.revert().is_err());

    let handle = session.register();
    assert!(matches!(handle, Ok(1)));
    assert_eq!(session.state, MmcssRegistrationState::Registered);
    assert_eq!(session.effective_priority, 22);
    assert!(session.register().is_err());

    let boosted = session.apply_priority_boost();
    assert!(matches!(boosted, Ok(24)));
    assert_eq!(session.state, MmcssRegistrationState::Boosted);

    assert!(session.suspend().is_ok());
    assert_eq!(session.state, MmcssRegistrationState::Suspended);
    assert_eq!(session.demotion_events, 1);
    assert_eq!(session.effective_priority, 8);

    assert!(session.apply_priority_boost().is_ok());
    assert_eq!(session.effective_priority, 24);

    assert!(session.revert().is_ok());
    assert_eq!(session.state, MmcssRegistrationState::Reverted);
    assert!(session.handle_id.is_none());

    let handle2 = session.register();
    assert!(matches!(handle2, Ok(2)));
    assert!(session.transition_count >= 6);
}

#[test]
fn test_mmcss_validation_and_chinese_errors() {
    let bad_spec = ThreadPrioritySpec {
        system_responsiveness_pct: 120,
        ..ThreadPrioritySpec::pro_audio_default()
    };
    let err = bad_spec.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("响应度"));
        assert!(msg.contains("120"));
    }

    let rate_err = validate_sample_rate(4_000);
    assert!(rate_err.is_err());
    if let Err(e) = rate_err {
        assert!(e.to_string().contains("采样率"));
    }

    let dma_err = validate_dma_alignment(100);
    assert!(dma_err.is_err());
    if let Err(e) = dma_err {
        assert!(e.to_string().contains("DMA"));
    }
}

#[test]
fn test_topology_affinity_and_smt_collision() {
    let topo = sample_topology();
    assert!(topo.validate().is_ok());

    let p_mask = topo.resolve_affinity_mask(AffinityPolicy::PerformanceCoresOnly);
    assert!(matches!(p_mask, Ok(0x00FF)));

    let no_zero = topo.resolve_affinity_mask(AffinityPolicy::ExcludeCoreZero);
    assert!(matches!(no_zero, Ok(0xFFFE)));

    let bad_pin = topo.resolve_affinity_mask(AffinityPolicy::PinnedMask(1u64 << 20));
    assert!(bad_pin.is_err());

    let collisions = topo.detect_smt_collision(0b0000_0001, 0b0000_0010);
    assert_eq!(collisions, vec![(0, 1)]);

    let no_collisions = topo.detect_smt_collision(0b0000_0100, 0b0000_0011);
    assert!(no_collisions.is_empty());

    assert!(topo.is_pure_e_core_mask(0x0300));
    assert!(!topo.is_pure_e_core_mask(0x0101));

    let overlap_topo = CoreTopology {
        logical_core_count: 8,
        p_core_mask: 0x0F,
        e_core_mask: 0x08,
        smt_sibling_pairs: vec![],
    };
    assert!(overlap_topo.validate().is_err());
}

#[test]
fn test_buffer_geometry_alignment_and_hns_conversion() {
    let constraints = default_constraints();
    let hns_up = frames_to_hns(128, 48_000, RoundingMode::Up);
    assert!(matches!(hns_up, Ok(26_667)));

    let hns_down = frames_to_hns(128, 48_000, RoundingMode::Down);
    assert!(matches!(hns_down, Ok(26_666)));

    let frames_back = hns_to_frames(26_667, 48_000, RoundingMode::Nearest);
    assert!(matches!(frames_back, Ok(128)));

    let retry_hns = constraints.compute_realign_retry_hns(144);
    assert!(matches!(retry_hns, Ok(30_000)));

    let geom = match BufferGeometry::derive(
        WasapiShareMode::ExclusiveEventDriven,
        &constraints,
        SampleFormatSpec::Pcm32Int,
        ChannelLayout::Stereo,
        128,
    ) {
        Ok(g) => g,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(geom.frame_bytes, 8);
    assert_eq!(geom.period_frames, 128);
    assert_eq!(geom.buffer_frames, 256);
    assert_eq!(geom.period_bytes, 1_024);
    assert_eq!(geom.total_buffer_bytes, 2_048);
    assert!(geom.dma_aligned);
    assert!(geom.verify_exclusive_mode().is_ok());
    assert_eq!(geom.recommended_wait_timeout_ms, 10);
    assert_eq!(recommended_timer_resolution_us(64, 48_000), 500);
    assert_eq!(recommended_timer_resolution_us(256, 48_000), 1_000);
    assert_eq!(recommended_default_dma_alignment(), 128);

    let odd_geom = BufferGeometry::derive(
        WasapiShareMode::ExclusiveEventDriven,
        &constraints,
        SampleFormatSpec::Pcm24Packed,
        ChannelLayout::Stereo,
        130,
    );
    assert!(odd_geom.is_ok());
    if let Ok(g) = odd_geom {
        assert_eq!(g.period_bytes % 128, 0);
        assert!(g.dma_aligned);
        assert!(g.period_frames >= 130);
    }

    let shared_geom = BufferGeometry::derive(
        WasapiShareMode::SharedEventDriven,
        &constraints,
        SampleFormatSpec::Float32,
        ChannelLayout::Stereo,
        128,
    );
    assert!(shared_geom.is_ok());
    if let Ok(g) = shared_geom {
        assert!(g.verify_exclusive_mode().is_err());
        assert_eq!(g.buffer_frames, g.period_frames);
    }
}

#[test]
fn test_render_loop_state_machine_and_recovery_policy() {
    let policy = RecoveryPolicy::default_exclusive();
    assert!(policy.validate().is_ok());
    assert_eq!(policy.backoff_ms_for_attempt(0), 15);
    assert_eq!(policy.backoff_ms_for_attempt(1), 30);
    assert_eq!(policy.backoff_ms_for_attempt(2), 60);

    let align_plan = policy.decide_action(DeviceErrorKind::BufferSizeNotAligned, 0);
    assert_eq!(align_plan.action, RecoveryAction::RealignBufferAndReinit);
    assert!(align_plan.should_retry);

    let align_fail = policy.decide_action(DeviceErrorKind::BufferSizeNotAligned, 1);
    assert_eq!(align_fail.action, RecoveryAction::NotifyUserFatal);
    assert!(!align_fail.should_retry);

    let in_use = policy.decide_action(DeviceErrorKind::DeviceInUse, 0);
    assert_eq!(in_use.action, RecoveryAction::FallbackToSharedMode);
    assert!(!in_use.should_retry);

    let fmt_err = policy.decide_action(DeviceErrorKind::UnsupportedFormat, 0);
    assert_eq!(fmt_err.action, RecoveryAction::NegotiateFormat);
    assert!(fmt_err.should_retry);

    let mut sm = match RenderLoopStateMachine::new(2) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(sm.begin_init().is_ok());
    assert!(matches!(sm.submit_prime_buffer(), Ok(false)));
    assert_eq!(sm.state, AudioThreadState::Initializing);
    assert!(matches!(sm.submit_prime_buffer(), Ok(true)));
    assert_eq!(sm.state, AudioThreadState::Primed);
    assert!(sm.start_running().is_ok());
    assert_eq!(sm.state, AudioThreadState::Running);

    assert!(matches!(
        sm.step_wait(WaitOutcome::Signaled, &policy),
        Ok(None)
    ));
    assert_eq!(sm.cycles_completed, 1);

    assert!(matches!(
        sm.step_wait(WaitOutcome::Timeout, &policy),
        Ok(None)
    ));
    assert!(matches!(
        sm.step_wait(WaitOutcome::Timeout, &policy),
        Ok(None)
    ));
    let third_timeout = sm.step_wait(WaitOutcome::Timeout, &policy);
    assert!(matches!(third_timeout, Ok(Some(_))));
    assert_eq!(sm.state, AudioThreadState::Recovering);
    assert_eq!(sm.recovery_attempts, 1);

    assert!(sm.begin_init().is_ok());
    assert!(matches!(sm.submit_prime_buffer(), Ok(false)));
    assert!(matches!(sm.submit_prime_buffer(), Ok(true)));
    assert!(sm.start_running().is_ok());

    let invalidated = sm.step_wait(WaitOutcome::Failed(0x8889_0004), &policy);
    assert!(matches!(
        invalidated,
        Ok(Some(RecoveryPlan {
            action: RecoveryAction::ReconnectEndpoint,
            ..
        }))
    ));
    assert_eq!(sm.state, AudioThreadState::Recovering);
    assert_eq!(
        DeviceErrorKind::from_hresult(0x8889_0004).hresult(),
        0x8889_0004
    );
    assert!(
        !DeviceErrorKind::DeviceInvalidated
            .description_zh()
            .is_empty()
    );

    sm.stop();
    assert_eq!(sm.state, AudioThreadState::Stopped);
}

#[test]
fn test_telemetry_summary_and_demotion_detection() {
    let budget = RtDeadlineBudget::default_commercial();
    assert!(RtDeadlineBudget::new(90, 80, 0, 10).is_err());

    let empty: Vec<CallbackSample> = Vec::new();
    assert!(summarize_telemetry(&empty, &budget).is_err());

    let healthy_samples = vec![
        CallbackSample {
            sequence: 1,
            period_frames: 128,
            expected_interval_ns: 2_666_666,
            actual_interval_ns: 2_680_000,
            process_duration_ns: 450_000,
            wait_duration_ns: 2_216_000,
            underrun: false,
            overrun: false,
            padding_frames: 0,
        },
        CallbackSample {
            sequence: 2,
            period_frames: 128,
            expected_interval_ns: 2_666_666,
            actual_interval_ns: 2_655_000,
            process_duration_ns: 520_000,
            wait_duration_ns: 2_140_000,
            underrun: false,
            overrun: false,
            padding_frames: 0,
        },
    ];
    let summary = summarize_telemetry(&healthy_samples, &budget);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.sample_count, 2);
        assert_eq!(s.underrun_count, 0);
        assert_eq!(s.deadline_miss_count, 0);
        assert!(!s.mmcss_demotion_suspected);
    }

    let demoted_samples = vec![
        CallbackSample {
            sequence: 10,
            period_frames: 128,
            expected_interval_ns: 2_666_666,
            actual_interval_ns: 4_500_000,
            process_duration_ns: 2_900_000,
            wait_duration_ns: 1_600_000,
            underrun: true,
            overrun: false,
            padding_frames: 0,
        },
        CallbackSample {
            sequence: 11,
            period_frames: 128,
            expected_interval_ns: 2_666_666,
            actual_interval_ns: 4_800_000,
            process_duration_ns: 3_100_000,
            wait_duration_ns: 1_700_000,
            underrun: true,
            overrun: false,
            padding_frames: 0,
        },
        CallbackSample {
            sequence: 12,
            period_frames: 128,
            expected_interval_ns: 2_666_666,
            actual_interval_ns: 4_200_000,
            process_duration_ns: 1_200_000,
            wait_duration_ns: 3_000_000,
            underrun: false,
            overrun: true,
            padding_frames: 0,
        },
    ];
    let bad_summary = summarize_telemetry(&demoted_samples, &budget);
    assert!(bad_summary.is_ok());
    if let Ok(s) = bad_summary {
        assert_eq!(s.underrun_count, 2);
        assert_eq!(s.overrun_count, 1);
        assert_eq!(s.deadline_miss_count, 2);
        assert_eq!(s.max_consecutive_glitch_streak, 3);
        assert!(s.mmcss_demotion_suspected);
    }

    let non_monotonic = vec![demoted_samples[1].clone(), demoted_samples[0].clone()];
    assert!(summarize_telemetry(&non_monotonic, &budget).is_err());
}

#[test]
fn test_presets_format_negotiation_and_audit_report() {
    let mut catalog = PresetCatalog::built_in();
    let names = catalog.names();
    assert_eq!(names.len(), 4);
    assert!(catalog.get("live_low_latency").is_ok());
    assert!(catalog.get("nonexistent").is_err());

    let custom = match catalog.get("live_low_latency") {
        Ok(p) => p.clone(),
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(catalog.register(custom.clone()).is_err());

    let mut custom_new = custom;
    custom_new.name = "custom_broadcast".to_string();
    assert!(catalog.register(custom_new).is_ok());

    let mut supported = BTreeSet::new();
    supported.insert(SampleFormatSpec::Pcm16);
    supported.insert(SampleFormatSpec::Pcm24In32);
    assert_eq!(
        negotiate_exclusive_format(SampleFormatSpec::Pcm32Int, &supported),
        Some(SampleFormatSpec::Pcm24In32)
    );
    assert_eq!(
        negotiate_exclusive_format(SampleFormatSpec::Pcm16, &supported),
        Some(SampleFormatSpec::Pcm16)
    );

    let topo = sample_topology();
    let constraints = default_constraints();
    let geom = match BufferGeometry::derive(
        WasapiShareMode::ExclusiveEventDriven,
        &constraints,
        SampleFormatSpec::Pcm32Int,
        ChannelLayout::Stereo,
        128,
    ) {
        Ok(g) => g,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let budget = RtDeadlineBudget::default_commercial();
    let healthy_report = audit_configuration(
        &ThreadPrioritySpec::pro_audio_default(),
        &topo,
        0xFF00,
        &geom,
        &budget,
        None,
    );
    assert!(healthy_report.is_ok());
    if let Ok(r) = healthy_report {
        assert!(!r.has_critical());
        assert_eq!(r.count_by_severity(AuditSeverity::Info), 1);
        assert!(r.checksum_fnv1a64 != 0);
        let checksum_again = compute_spec_checksum(
            &ThreadPrioritySpec::pro_audio_default(),
            &geom,
            r.resolved_affinity_mask,
        );
        assert_eq!(r.checksum_fnv1a64, checksum_again);
    }

    let bad_thread = ThreadPrioritySpec {
        task_name: MmcssTaskName::Playback,
        avrt_priority: AvrtPriority::Low,
        system_responsiveness_pct: 50,
        disable_power_throttling: false,
        disable_background_eco_qos: false,
        pin_stack_pages: false,
        affinity_policy: AffinityPolicy::PinnedMask(0x0300),
    };
    let bad_report = audit_configuration(&bad_thread, &topo, 0x00FF, &geom, &budget, None);
    assert!(bad_report.is_ok());
    if let Ok(r) = bad_report {
        assert!(r.has_critical());
        assert!(r.count_by_severity(AuditSeverity::Critical) >= 2);
        assert!(r.count_by_severity(AuditSeverity::Warning) >= 2);
    }
}
