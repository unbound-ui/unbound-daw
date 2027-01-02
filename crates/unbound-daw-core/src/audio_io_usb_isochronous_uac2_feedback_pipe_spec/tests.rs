use super::*;

#[test]
fn supported_rates_and_speed_tiers() {
    let rates = supported_uac2_sample_rates();
    assert!(rates.contains(&44_100));
    assert!(rates.contains(&48_000));
    assert!(rates.contains(&96_000));
    assert!(rates.contains(&192_000));
    assert!(rates.contains(&384_000));
    assert!(!rates.contains(&22_050));

    assert_eq!(UsbSpeedTier::FullSpeed.feedback_byte_len(), 3);
    assert_eq!(UsbSpeedTier::HighSpeed.feedback_byte_len(), 4);
    assert_eq!(UsbSpeedTier::SuperSpeed.feedback_byte_len(), 4);

    assert_eq!(UsbSpeedTier::FullSpeed.microframes_per_ms(), 1);
    assert_eq!(UsbSpeedTier::HighSpeed.microframes_per_ms(), 8);
    assert_eq!(UsbSpeedTier::SuperSpeed.microframes_per_ms(), 8);

    assert!(UsbSpeedTier::FullSpeed.label_zh().contains("全速"));
    assert!(UsbSpeedTier::HighSpeed.label_zh().contains("高速"));
    assert!(UsbSpeedTier::SuperSpeed.label_zh().contains("超速"));

    let fs_rate = UsbSpeedTier::FullSpeed.intervals_per_sec(1);
    assert_eq!(fs_rate, Ok(1_000.0));
    assert!(UsbSpeedTier::FullSpeed.intervals_per_sec(2).is_err());

    let hs_rate = UsbSpeedTier::HighSpeed.intervals_per_sec(2);
    assert_eq!(hs_rate, Ok(4_000.0));
    assert!(UsbSpeedTier::HighSpeed.intervals_per_sec(0).is_err());
    assert!(UsbSpeedTier::SuperSpeed.intervals_per_sec(5).is_err());
}

#[test]
fn endpoint_address_validation() {
    assert!(PipeEndpointId::new(0x01).is_err());
    assert!(PipeEndpointId::new(0x80).is_err());
    assert!(PipeEndpointId::new(0x91).is_err());

    let ep = PipeEndpointId::new(0x83);
    assert!(ep.is_ok());
    if let Ok(id) = ep {
        assert_eq!(id.address(), 0x83);
        assert_eq!(id.number(), 3);
    }
}

#[test]
fn q10_14_and_q16_16_roundtrip() {
    let q10_bytes = encode_uac2_feedback_bytes(48_000.0, UsbSpeedTier::FullSpeed, 1);
    assert!(q10_bytes.is_ok());
    if let Ok(bytes) = q10_bytes {
        assert_eq!(bytes.len(), 3);
        let raw = FeedbackFormat::Q10_14.decode_raw_bytes(&bytes);
        assert!(raw.is_ok());
        if let Ok(v) = raw {
            let spi = FeedbackFormat::Q10_14.raw_to_samples_per_interval(v);
            assert!((spi - 48.0).abs() < 1e-3);
        }
    }

    let q16_bytes = encode_uac2_feedback_bytes(96_000.0, UsbSpeedTier::HighSpeed, 1);
    assert!(q16_bytes.is_ok());
    if let Ok(bytes) = q16_bytes {
        assert_eq!(bytes.len(), 4);
        let raw = FeedbackFormat::Q16_16.decode_raw_bytes(&bytes);
        assert!(raw.is_ok());
        if let Ok(v) = raw {
            let spi = FeedbackFormat::Q16_16.raw_to_samples_per_interval(v);
            assert!((spi - 12.0).abs() < 1e-4);
        }
    }

    assert!(FeedbackFormat::Q10_14.decode_raw_bytes(&[0, 1]).is_err());
    assert!(FeedbackFormat::Q16_16.decode_raw_bytes(&[0, 1, 2]).is_err());
    assert!(
        FeedbackFormat::Q16_16
            .encode_samples_per_interval(f64::NAN)
            .is_err()
    );
    assert!(
        FeedbackFormat::Q16_16
            .encode_samples_per_interval(-1.0)
            .is_err()
    );
    assert!(
        FeedbackFormat::Q10_14
            .encode_samples_per_interval(2000.0)
            .is_err()
    );
    assert!(encode_uac2_feedback_bytes(0.0, UsbSpeedTier::HighSpeed, 1).is_err());
}

#[test]
fn config_validation_rejects_invalid_parameters() {
    let ep = match PipeEndpointId::new(0x81) {
        Ok(id) => id,
        Err(_) => return,
    };

    assert!(FeedbackPipeConfig::new_default(ep, UsbSpeedTier::HighSpeed, 12_345).is_err());

    let base = match FeedbackPipeConfig::new_default(ep, UsbSpeedTier::HighSpeed, 48_000) {
        Ok(cfg) => cfg,
        Err(_) => return,
    };
    assert_eq!(base.feedback_format(), FeedbackFormat::Q16_16);
    assert_eq!(base.nominal_samples_per_interval(), Ok(6.0));

    let mut bad = base.clone();
    bad.b_refresh = 0;
    assert!(bad.validate().is_err());

    let mut bad = base.clone();
    bad.max_drift_ppm = -10.0;
    assert!(bad.validate().is_err());

    let mut bad = base.clone();
    bad.max_step_ppm = 2_000.0;
    assert!(bad.validate().is_err());

    let mut bad = base.clone();
    bad.pi_kp = -0.1;
    assert!(bad.validate().is_err());

    let mut bad = base.clone();
    bad.pi_ki = f64::INFINITY;
    assert!(bad.validate().is_err());

    let mut bad = base.clone();
    bad.smoothing_alpha = 1.5;
    assert!(bad.validate().is_err());

    let mut bad = base.clone();
    bad.low_watermark_frames = 128;
    assert!(bad.validate().is_err());

    let mut bad = base.clone();
    bad.stale_timeout_intervals = 0;
    assert!(bad.validate().is_err());
}

#[test]
fn error_display_messages_are_chinese() {
    let cases = [
        FeedbackPipeError::InvalidEndpointAddress(0x02),
        FeedbackPipeError::UnsupportedSampleRate(32_000),
        FeedbackPipeError::InvalidRefreshInterval(10),
        FeedbackPipeError::InvalidBInterval(9),
        FeedbackPipeError::InvalidDriftLimit("超限".to_string()),
        FeedbackPipeError::InvalidControllerGain("负值".to_string()),
        FeedbackPipeError::InvalidSmoothingAlpha(0.0),
        FeedbackPipeError::InvalidWatermarks {
            low: 100,
            target: 80,
            high: 60,
        },
        FeedbackPipeError::InvalidTimeout(0),
        FeedbackPipeError::MalformedFeedbackPacket {
            required: 4,
            actual: 2,
        },
        FeedbackPipeError::EndpointMismatch {
            required: 0x81,
            actual: 0x82,
        },
        FeedbackPipeError::NonFiniteInput("测试"),
        FeedbackPipeError::NonMonotonicSequence {
            last: 5,
            received: 4,
        },
        FeedbackPipeError::EndpointNotRegistered(0x88),
    ];

    for err in cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|ch| ch > '\u{007F}'));
    }

    let faults = [
        FeedbackPipeFault::StalePacket,
        FeedbackPipeFault::OutOfRangeRate,
        FeedbackPipeFault::MalformedPacket,
        FeedbackPipeFault::ExcessiveJitter,
        FeedbackPipeFault::BufferUnderrunRisk,
        FeedbackPipeFault::BufferOverrunRisk,
    ];
    for fault in faults {
        let desc = fault.description_zh();
        assert!(desc.chars().any(|ch| ch > '\u{007F}'));
    }
}

#[test]
fn compensator_clamps_drift_jitter_and_handles_holdover() {
    let ep = match PipeEndpointId::new(0x81) {
        Ok(id) => id,
        Err(_) => return,
    };
    let mut cfg = match FeedbackPipeConfig::new_default(ep, UsbSpeedTier::HighSpeed, 48_000) {
        Ok(c) => c,
        Err(_) => return,
    };
    cfg.stale_timeout_intervals = 2;

    let mut comp = match FeedbackPipeCompensator::new(cfg) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert_eq!(comp.config().nominal_sample_rate_hz, 48_000);

    let other_ep = match PipeEndpointId::new(0x82) {
        Ok(id) => id,
        Err(_) => return,
    };
    let ok_pkt = match encode_uac2_feedback_bytes(48_000.0, UsbSpeedTier::HighSpeed, 1) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(comp.ingest_packet(1, other_ep, &ok_pkt, 128).is_err());
    assert!(comp.ingest_packet(1, ep, &[0, 1], 128).is_err());
    assert!(
        comp.active_faults()
            .contains(&FeedbackPipeFault::MalformedPacket)
    );

    let cmd1 = comp.ingest_packet(1, ep, &ok_pkt, 128);
    assert!(cmd1.is_ok());
    if let Ok(cmd) = cmd1 {
        assert!(!cmd.holdover_active);
        assert_eq!(cmd.buffer_error_frames, 0);
        assert!(
            !cmd.active_faults
                .contains(&FeedbackPipeFault::MalformedPacket)
        );
        assert!(cmd.packet_frame_budget >= 5 && cmd.packet_frame_budget <= 7);
        assert!(cmd.fractional_carry >= 0.0 && cmd.fractional_carry < 1.0);
    }

    assert!(comp.ingest_packet(1, ep, &ok_pkt, 128).is_err());

    let extreme_pkt = match encode_uac2_feedback_bytes(48_500.0, UsbSpeedTier::HighSpeed, 1) {
        Ok(p) => p,
        Err(_) => return,
    };
    let cmd2 = comp.ingest_packet(2, ep, &extreme_pkt, 40);
    assert!(cmd2.is_ok());
    if let Ok(cmd) = cmd2 {
        assert!(cmd.applied_drift_ppm <= 1_000.0);
        assert!(
            cmd.active_faults
                .contains(&FeedbackPipeFault::OutOfRangeRate)
        );
        assert!(
            cmd.active_faults
                .contains(&FeedbackPipeFault::ExcessiveJitter)
        );
        assert!(
            cmd.active_faults
                .contains(&FeedbackPipeFault::BufferUnderrunRisk)
        );
    }

    let cmd3 = comp.ingest_packet(3, ep, &ok_pkt, 240);
    assert!(cmd3.is_ok());
    if let Ok(cmd) = cmd3 {
        assert!(
            cmd.active_faults
                .contains(&FeedbackPipeFault::BufferOverrunRisk)
        );
    }

    let _ = comp.step_holdover(128);
    let hold = comp.step_holdover(128);
    assert!(hold.holdover_active);
    assert!(hold.active_faults.contains(&FeedbackPipeFault::StalePacket));

    assert_eq!(comp.history().len(), 3);
    let (filtered, integral, carry) = comp.last_command_metrics();
    assert!(filtered.is_finite());
    assert!(integral.is_finite());
    assert!(carry.is_finite());

    comp.reset();
    assert!(comp.history().is_empty());
    assert!(comp.active_faults().is_empty());
}

#[test]
fn registry_routes_multiple_endpoints_and_reports_faults() {
    let ep1 = match PipeEndpointId::new(0x81) {
        Ok(id) => id,
        Err(_) => return,
    };
    let ep2 = match PipeEndpointId::new(0x82) {
        Ok(id) => id,
        Err(_) => return,
    };
    let cfg1 = match FeedbackPipeConfig::new_default(ep1, UsbSpeedTier::HighSpeed, 48_000) {
        Ok(c) => c,
        Err(_) => return,
    };
    let cfg2 = match FeedbackPipeConfig::new_default(ep2, UsbSpeedTier::FullSpeed, 44_100) {
        Ok(c) => c,
        Err(_) => return,
    };

    let mut registry = FeedbackPipeRegistry::new();
    assert!(registry.register(cfg1).is_ok());
    assert!(registry.register(cfg2).is_ok());
    assert_eq!(registry.endpoint_ids().len(), 2);
    assert!(registry.get(ep1).is_some());

    let pkt_fs = match encode_uac2_feedback_bytes(44_100.0, UsbSpeedTier::FullSpeed, 1) {
        Ok(p) => p,
        Err(_) => return,
    };
    let res = registry.ingest(10, ep2, &pkt_fs, 32);
    assert!(res.is_ok());

    let ep3 = match PipeEndpointId::new(0x83) {
        Ok(id) => id,
        Err(_) => return,
    };
    assert!(registry.ingest(1, ep3, &pkt_fs, 128).is_err());

    let report = registry.collect_fault_report();
    assert!(report.contains_key(&ep2));

    if let Some(pipe) = registry.get_mut(ep1) {
        pipe.reset();
    }
    assert!(registry.remove(ep1).is_some());
    assert_eq!(registry.endpoint_ids().len(), 1);
}
