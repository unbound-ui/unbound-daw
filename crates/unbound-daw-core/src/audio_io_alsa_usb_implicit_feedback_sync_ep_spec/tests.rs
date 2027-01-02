use super::*;

fn sample_hs_out_ep(addr: u8, assoc: Option<u8>) -> UsbAudioEndpointDescriptor {
    UsbAudioEndpointDescriptor {
        address: addr,
        interface_number: 1,
        alternate_setting: 1,
        direction: EndpointDirection::Out,
        sync_attribute: UsbSyncAttribute::Asynchronous,
        speed: UsbIsoSpeed::HighSpeed,
        b_interval: 1,
        max_packet_bytes: 256,
        sample_rate_hz: 48_000,
        channels: 2,
        bytes_per_sample: 4,
        implicit_fb_assoc: assoc,
    }
}

fn sample_hs_in_ep(addr: u8) -> UsbAudioEndpointDescriptor {
    UsbAudioEndpointDescriptor {
        address: addr,
        interface_number: 1,
        alternate_setting: 1,
        direction: EndpointDirection::In,
        sync_attribute: UsbSyncAttribute::ImplicitFeedbackData,
        speed: UsbIsoSpeed::HighSpeed,
        b_interval: 1,
        max_packet_bytes: 256,
        sample_rate_hz: 48_000,
        channels: 2,
        bytes_per_sample: 4,
        implicit_fb_assoc: None,
    }
}

#[test]
fn test_descriptor_validation_and_interval() {
    let ep = sample_hs_out_ep(0x01, Some(0x81));
    assert!(ep.validate().is_ok());
    assert_eq!(ep.endpoint_number(), 1);
    assert_eq!(ep.service_interval_us(), Ok(125));
    assert_eq!(ep.nominal_frames_per_packet_q16_16(), Ok(6 * 65_536));

    let bad_dir = UsbAudioEndpointDescriptor {
        direction: EndpointDirection::In,
        ..ep.clone()
    };
    assert!(matches!(
        bad_dir.validate(),
        Err(AlsaUsbSyncError::DirectionMismatch { .. })
    ));

    let bad_ep0 = UsbAudioEndpointDescriptor {
        address: 0x00,
        ..ep.clone()
    };
    assert!(matches!(
        bad_ep0.validate(),
        Err(AlsaUsbSyncError::InvalidEndpointAddress { .. })
    ));
}

#[test]
fn test_registry_explicit_and_auto_pairing() {
    let mut reg = AlsaUsbPairingRegistry::new();
    let out1 = sample_hs_out_ep(0x01, Some(0x81));
    let in1 = sample_hs_in_ep(0x81);
    let out2 = sample_hs_out_ep(0x02, None);
    let in2 = sample_hs_in_ep(0x82);

    assert!(reg.register_endpoint(out1).is_ok());
    assert!(reg.register_endpoint(in1).is_ok());
    assert!(reg.register_endpoint(out2).is_ok());
    assert!(reg.register_endpoint(in2).is_ok());
    assert_eq!(reg.registered_count(), 4);

    let paired = reg.auto_pair_all();
    assert!(paired.is_ok());
    if let Ok(list) = paired {
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].pairing_source, PairingSource::ExplicitSynchAddress);
        assert_eq!(
            list[1].pairing_source,
            PairingSource::CaptureImplicitFeedback
        );
    }
    assert_eq!(reg.paired_count(), 2);
    assert!(reg.sync_ep_in_use(0x81));
    assert!(reg.unpair(0x01).is_ok());
    assert!(!reg.sync_ep_in_use(0x81));
    assert_eq!(reg.paired_count(), 1);
}

#[test]
fn test_pairing_rejects_mismatched_interface_and_duplicate_sync() {
    let mut reg = AlsaUsbPairingRegistry::new();
    let out1 = sample_hs_out_ep(0x01, None);
    let out2 = sample_hs_out_ep(0x02, None);
    let in1 = sample_hs_in_ep(0x81);
    let in_other_iface = UsbAudioEndpointDescriptor {
        interface_number: 2,
        ..sample_hs_in_ep(0x83)
    };

    assert!(reg.register_endpoint(out1).is_ok());
    assert!(reg.register_endpoint(out2).is_ok());
    assert!(reg.register_endpoint(in1).is_ok());
    assert!(reg.register_endpoint(in_other_iface).is_ok());

    assert!(matches!(
        reg.pair_implicit_feedback(0x01, 0x83),
        Err(AlsaUsbSyncError::InterfaceAlternateMismatch { .. })
    ));
    assert!(reg.pair_implicit_feedback(0x01, 0x81).is_ok());
    assert!(matches!(
        reg.pair_implicit_feedback(0x02, 0x81),
        Err(AlsaUsbSyncError::SyncEndpointAlreadyPaired { .. })
    ));
}

#[test]
fn test_drift_compensator_positive_and_monotonic_guard() {
    let mut reg = AlsaUsbPairingRegistry::new();
    assert!(
        reg.register_endpoint(sample_hs_out_ep(0x01, Some(0x81)))
            .is_ok()
    );
    assert!(reg.register_endpoint(sample_hs_in_ep(0x81)).is_ok());
    let pair = reg.pair_implicit_feedback(0x01, 0x81);
    assert!(pair.is_ok());
    let Ok(pair) = pair else {
        return;
    };

    let cfg = ClockDriftConfig::standard_usb_audio(48_000);
    let comp = ImplicitFeedbackDriftCompensator::new(&pair, cfg);
    assert!(comp.is_ok());
    let Ok(mut comp) = comp else {
        return;
    };

    let init = comp.ingest_sample(FeedbackPacketSample {
        timestamp_ns: 1_000_000,
        observed_frames: 48,
        packet_count: 8,
    });
    assert!(init.is_ok());

    let bad_ts = comp.ingest_sample(FeedbackPacketSample {
        timestamp_ns: 1_000_000,
        observed_frames: 48,
        packet_count: 8,
    });
    assert!(matches!(
        bad_ts,
        Err(AlsaUsbSyncError::NonMonotonicTimestamp { .. })
    ));

    let faster = comp.ingest_sample(FeedbackPacketSample {
        timestamp_ns: 21_000_000,
        observed_frames: 960 + 1,
        packet_count: 160,
    });
    assert!(faster.is_ok());
    if let Ok(t) = faster {
        assert!(t.instant_ppm > 0);
        assert!(t.compensated_ppm > 0);
        assert!(t.ratio_q16_16 > 65_536);
    }

    let pkt_frames = comp.next_packet_frames();
    assert!(pkt_frames.is_ok());
    if let Ok(frames) = pkt_frames {
        assert!((pair.min_frames_per_packet..=pair.max_frames_per_packet).contains(&frames));
    }

    comp.reset();
    assert_eq!(comp.current_telemetry().sample_count, 0);
}

#[test]
fn test_period_alignment_and_boundary_scheduler() {
    let spec = PeriodAlignmentSpec {
        sample_rate_hz: 48_000,
        period_frames: 60,
        periods_per_buffer: 3,
        service_interval_us: 125,
        alignment_quantum_frames: 16,
        start_threshold_periods: 2,
        stop_threshold_periods: 3,
    };

    let plan = compute_period_alignment(&spec);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };
    assert_eq!(plan.aligned_period_frames, 64);
    assert_eq!(plan.buffer_frames, 192);
    assert_eq!(plan.start_threshold_frames, 128);
    assert_eq!(plan.stop_threshold_frames, 192);
    assert!(plan.packets_per_period >= 10);

    let sched = PeriodBoundaryScheduler::new(&plan);
    assert!(sched.is_ok());
    let Ok(mut sched) = sched else {
        return;
    };

    let step1 = sched.advance_frames(40);
    assert!(step1.is_ok());
    if let Ok(s) = step1 {
        assert_eq!(s.completed_periods, 0);
        assert_eq!(s.phase_offset_frames, 40);
    }

    let step2 = sched.advance_frames(30);
    assert!(step2.is_ok());
    if let Ok(s) = step2 {
        assert_eq!(s.completed_periods, 1);
        assert_eq!(s.phase_offset_frames, 6);
        assert_eq!(s.buffered_frames, 70);
    }

    assert!(sched.consume_period().is_ok());
    assert_eq!(sched.buffered_frames(), 6);
    assert!(matches!(
        sched.consume_period(),
        Err(AlsaUsbSyncError::InsufficientBufferedFrames { .. })
    ));
    assert_eq!(sched.realign_to_boundary(), 6);
}

#[test]
fn test_audit_pipeline_and_chinese_error_display() {
    let mut reg = AlsaUsbPairingRegistry::new();
    assert!(
        reg.register_endpoint(sample_hs_out_ep(0x01, Some(0x81)))
            .is_ok()
    );
    assert!(reg.register_endpoint(sample_hs_in_ep(0x81)).is_ok());
    let pair = reg.pair_implicit_feedback(0x01, 0x81);
    assert!(pair.is_ok());
    let Ok(pair) = pair else {
        return;
    };

    let cfg = ClockDriftConfig::standard_usb_audio(48_000);
    let spec = PeriodAlignmentSpec {
        sample_rate_hz: 44_100,
        period_frames: 64,
        periods_per_buffer: 2,
        service_interval_us: 125,
        alignment_quantum_frames: 8,
        start_threshold_periods: 1,
        stop_threshold_periods: 2,
    };

    let findings = audit_implicit_feedback_pipeline(&pair, &cfg, &spec);
    assert!(findings.is_ok());
    if let Ok(list) = findings {
        assert!(list.iter().any(|f| f.code == "RATE_MISMATCH"));
        assert!(list.iter().any(|f| f.code == "LOW_BUFFER_HEADROOM"));
        assert!(list.iter().any(|f| f.code == "EXPLICIT_SYNCH_ADDR"));
    }

    let err = AlsaUsbSyncError::ClockDriftOutOfBounds {
        ppm: 900,
        max_ppm: 500,
    };
    let rendered = err.to_string();
    assert!(rendered.contains("时钟漂移超出允许范围"));
    assert!(rendered.contains("900"));
}
