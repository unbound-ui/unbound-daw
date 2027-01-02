use super::{
    CapturePacketDescriptor, CapturePacketFlags, ClockDomain, DriftAction, LoopbackClockAligner,
    LoopbackClockConfig, LoopbackClockError, LoopbackSessionRegistry, LoopbackStreamState,
    RenderClockAnchor, SilenceFillStrategy,
};

fn default_anchor() -> RenderClockAnchor {
    RenderClockAnchor {
        qpc_position_hns: 100_000,
        device_position_frames: 0,
        render_frequency_hz: 48_000,
    }
}

#[test]
fn config_validation_and_unit_conversions() {
    let cfg = LoopbackClockConfig::default();
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.frames_to_hns(480), Ok(100_000));
    assert_eq!(cfg.hns_to_frames(100_000), Ok(480));
    assert!((cfg.period_latency_ms() - 10.0).abs() < 1.0e-6);

    let mut bad_rate = cfg.clone();
    bad_rate.sample_rate_hz = 1_000;
    assert!(matches!(
        bad_rate.validate(),
        Err(LoopbackClockError::InvalidSampleRate(1_000))
    ));

    let mut bad_order = cfg.clone();
    bad_order.silence_fill_threshold_frames = 500;
    bad_order.hard_resync_threshold_frames = 100;
    assert!(matches!(
        bad_order.validate(),
        Err(LoopbackClockError::ThresholdOrderInvalid { .. })
    ));

    let mut bad_drift = cfg;
    bad_drift.max_drift_ppm = f64::NAN;
    assert!(matches!(
        bad_drift.validate(),
        Err(LoopbackClockError::InvalidMaxDriftPpm(_))
    ));
}

#[test]
fn packet_flags_roundtrip_and_unknown_bits_rejected() {
    let flags = CapturePacketFlags::from_raw_bits(0x7);
    assert!(flags.is_ok());
    if let Ok(parsed) = flags {
        assert!(parsed.data_discontinuity);
        assert!(parsed.silent);
        assert!(parsed.timestamp_error);
        assert_eq!(parsed.to_raw_bits(), 0x7);
    }

    let err = CapturePacketFlags::from_raw_bits(0x8);
    assert_eq!(err, Err(LoopbackClockError::InvalidPacketFlags(0x8)));
}

#[test]
fn in_sync_packets_advance_frame_cursor() {
    let mut aligner = LoopbackClockAligner::new(LoopbackClockConfig::default());
    assert!(aligner.is_ok());
    if let Ok(ref mut a) = aligner {
        assert!(a.start(default_anchor()).is_ok());
        assert_eq!(a.state(), LoopbackStreamState::Running);

        let pkt1 = CapturePacketDescriptor {
            sequence: 1,
            frame_count: 480,
            device_position_frames: 0,
            qpc_position_hns: 100_000,
            flags: CapturePacketFlags::none(),
        };
        let dec1 = a.process_packet(&pkt1);
        assert!(dec1.is_ok());
        if let Ok(d) = dec1 {
            assert_eq!(d.action, DriftAction::InSync);
            assert_eq!(d.silence_frames_injected, 0);
            assert_eq!(d.dropped_frames, 0);
        }
        assert_eq!(a.expected_next_frame(), 480);

        let pkt2 = CapturePacketDescriptor {
            sequence: 2,
            frame_count: 480,
            device_position_frames: 480,
            qpc_position_hns: 200_000,
            flags: CapturePacketFlags::none(),
        };
        let dec2 = a.process_packet(&pkt2);
        assert!(dec2.is_ok());
        if let Ok(d) = dec2 {
            assert_eq!(d.action, DriftAction::InSync);
        }
        assert_eq!(a.expected_next_frame(), 960);
        assert_eq!(a.metrics().packets_processed, 2);
        assert_eq!(a.metrics().frames_captured, 960);
    }
}

#[test]
fn forward_gap_injects_silence_and_backward_overlap_drops_duplicates() {
    let Ok(mut aligner) = LoopbackClockAligner::new(LoopbackClockConfig::default()) else {
        return;
    };
    assert!(aligner.start(default_anchor()).is_ok());

    let gap_pkt = CapturePacketDescriptor {
        sequence: 10,
        frame_count: 480,
        device_position_frames: 240,
        qpc_position_hns: 150_000,
        flags: CapturePacketFlags::none(),
    };
    let dec_gap = aligner.process_packet(&gap_pkt);
    assert!(dec_gap.is_ok());
    if let Ok(d) = dec_gap {
        assert_eq!(d.action, DriftAction::InsertSilenceFrames(240));
        assert_eq!(d.silence_frames_injected, 240);
        assert!(d.requires_fade_in);
    }
    assert_eq!(aligner.expected_next_frame(), 720);
    assert_eq!(aligner.silence_events().len(), 1);

    let dup_pkt = CapturePacketDescriptor {
        sequence: 11,
        frame_count: 480,
        device_position_frames: 600,
        qpc_position_hns: 225_000,
        flags: CapturePacketFlags::none(),
    };
    let dec_dup = aligner.process_packet(&dup_pkt);
    assert!(dec_dup.is_ok());
    if let Ok(d) = dec_dup {
        assert_eq!(d.action, DriftAction::DropDuplicateFrames(120));
        assert_eq!(d.dropped_frames, 120);
    }
    assert_eq!(aligner.metrics().duplicate_frames_dropped, 120);
}

#[test]
fn hard_resync_and_non_monotonic_timestamp_handling() {
    let Ok(mut aligner) = LoopbackClockAligner::new(LoopbackClockConfig::default()) else {
        return;
    };
    assert!(aligner.start(default_anchor()).is_ok());

    let non_mono = CapturePacketDescriptor {
        sequence: 1,
        frame_count: 480,
        device_position_frames: 0,
        qpc_position_hns: 50_000,
        flags: CapturePacketFlags::none(),
    };
    assert!(matches!(
        aligner.process_packet(&non_mono),
        Err(LoopbackClockError::NonMonotonicTimestamp { .. })
    ));

    let resync_pkt = CapturePacketDescriptor {
        sequence: 2,
        frame_count: 480,
        device_position_frames: 10_000,
        qpc_position_hns: 500_000,
        flags: CapturePacketFlags {
            data_discontinuity: true,
            silent: true,
            timestamp_error: true,
        },
    };
    let dec = aligner.process_packet(&resync_pkt);
    assert!(dec.is_ok());
    if let Ok(d) = dec {
        assert_eq!(d.action, DriftAction::HardResync);
        assert!(d.discontinuity_detected);
        assert!(d.timestamp_unreliable);
        assert!(d.requires_fade_in);
    }
    assert_eq!(aligner.metrics().hard_resyncs, 1);
    assert_eq!(aligner.metrics().silent_packets, 1);
    assert!(aligner.flagged_sequences().contains(&2));
}

#[test]
fn idle_render_poll_injects_silence_frames() {
    let Ok(mut aligner) = LoopbackClockAligner::new(LoopbackClockConfig::default()) else {
        return;
    };
    assert!(aligner.start(default_anchor()).is_ok());

    let too_early = aligner.handle_render_idle_poll(200_000);
    assert_eq!(too_early, Ok(None));

    let idle_fill = aligner.handle_render_idle_poll(350_000);
    assert!(idle_fill.is_ok());
    if let Ok(Some(d)) = idle_fill {
        assert_eq!(d.action, DriftAction::InsertSilenceFrames(1_200));
        assert_eq!(d.silence_frames_injected, 1_200);
    }
    assert_eq!(aligner.expected_next_frame(), 1_200);
}

#[test]
fn apply_silence_fill_strategies_and_buffer_check() {
    let mut cfg = LoopbackClockConfig::default();
    cfg.silence_strategy = SilenceFillStrategy::ZeroFillExact;
    let Ok(exact) = LoopbackClockAligner::new(cfg.clone()) else {
        return;
    };
    let mut buf = [0.5_f32; 8];
    assert!(exact.apply_silence_fill(&mut buf, 4, 0.5).is_ok());
    assert!(buf.iter().all(|s| *s == 0.0));
    assert!(matches!(
        exact.apply_silence_fill(&mut buf, 5, 0.5),
        Err(LoopbackClockError::BufferFrameMismatch {
            expected: 10,
            actual: 8
        })
    ));

    cfg.silence_strategy = SilenceFillStrategy::FadeInZeroFill;
    let Ok(fade) = LoopbackClockAligner::new(cfg.clone()) else {
        return;
    };
    let mut fade_buf = [0.0_f32; 32];
    assert!(fade.apply_silence_fill(&mut fade_buf, 16, 1.0).is_ok());
    assert!(fade_buf[0] > fade_buf[4]);
    assert_eq!(fade_buf[30], 0.0);

    cfg.silence_strategy = SilenceFillStrategy::HoldLastDecay;
    let Ok(hold) = LoopbackClockAligner::new(cfg) else {
        return;
    };
    let mut hold_buf = [0.0_f32; 16];
    assert!(hold.apply_silence_fill(&mut hold_buf, 8, 1.0).is_ok());
    assert!(hold_buf[0] > hold_buf[2]);
}

#[test]
fn session_registry_lifecycle_and_audit_report() {
    let mut registry = LoopbackSessionRegistry::new();
    assert!(matches!(
        registry.register(String::from("  "), LoopbackClockConfig::default()),
        Err(LoopbackClockError::EmptySessionId)
    ));

    let id = String::from("main-loopback");
    assert!(
        registry
            .register(id.clone(), LoopbackClockConfig::default())
            .is_ok()
    );
    assert!(matches!(
        registry.register(id.clone(), LoopbackClockConfig::default()),
        Err(LoopbackClockError::DuplicateSession(_))
    ));
    assert!(registry.start_session(&id, default_anchor()).is_ok());
    assert!(registry.active_sessions().contains(&id));

    if let Some(a) = registry.get(&id) {
        let report = a.audit_report();
        assert_eq!(report.state, LoopbackStreamState::Running);
        assert_eq!(report.primary_domain, ClockDomain::RenderEndpoint);
        assert!(report.is_drift_within_budget);
        assert!(!report.has_unrecovered_errors);
        assert!(report.summary_counts.contains_key("packets_processed"));
    }

    assert!(registry.stop_session(&id).is_ok());
    assert!(!registry.active_sessions().contains(&id));
    assert!(registry.remove(&id).is_ok());
    assert!(matches!(
        registry.remove(&id),
        Err(LoopbackClockError::UnknownSession(_))
    ));
}
