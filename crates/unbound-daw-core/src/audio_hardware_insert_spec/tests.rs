use super::{
    BusId, CalibrationRecord, CalibrationStatus, ChannelIndex, CompensationMode,
    HardwareInsertConfig, HardwareInsertError, HardwarePortPair, InsertBypassMode,
    InsertChannelLayout, InsertPhasePolarity, InsertRoutingRegistry, InsertSlotId, InsertState,
    PingMeasurementInput, compute_slot_latency_breakdown, estimate_rtl_from_ping, frames_to_ms,
    ms_to_frames_round, parallel_blend_gains, validate_insert_config,
    verify_phase_coherent_alignment,
};

fn build_stereo_slot(
    id: u64,
    bus: u64,
    order: u16,
    send_pair: [u16; 2],
    return_pair: [u16; 2],
) -> HardwareInsertConfig {
    HardwareInsertConfig {
        id: InsertSlotId(id),
        name: format!("外设压缩器 {}", id),
        host_bus: BusId(bus),
        order_index: order,
        ports: HardwarePortPair {
            send_channels: vec![ChannelIndex(send_pair[0]), ChannelIndex(send_pair[1])],
            return_channels: vec![ChannelIndex(return_pair[0]), ChannelIndex(return_pair[1])],
            layout: InsertChannelLayout::Stereo,
        },
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        adc_latency_frames: 24,
        dac_latency_frames: 22,
        safety_margin_frames: 4,
        manual_offset_frames: 0,
        send_trim_db: 0.0,
        return_trim_db: 0.0,
        wet_mix: 1.0,
        phase: InsertPhasePolarity::Normal,
        compensation_mode: CompensationMode::Automatic,
        bypass_mode: InsertBypassMode::Active,
        calibration: CalibrationRecord::uncalibrated(302, 48_000),
    }
}

fn assert_zh_message(err: &HardwareInsertError) {
    let msg = err.to_string();
    assert!(!msg.is_empty());
    let has_cjk = msg
        .chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch));
    assert!(has_cjk, "错误文案缺少中文: {msg}");
}

#[test]
fn channel_layout_counts_and_labels() {
    assert_eq!(InsertChannelLayout::Mono.channel_count(), 1);
    assert_eq!(InsertChannelLayout::Stereo.channel_count(), 2);
    assert_eq!(InsertChannelLayout::DualMono.channel_count(), 2);
    assert_eq!(InsertChannelLayout::MidSide.channel_count(), 2);
    assert_eq!(InsertChannelLayout::Mono.label_zh(), "单声道");
    assert_eq!(InsertChannelLayout::Stereo.label_zh(), "立体声");
    assert_eq!(InsertChannelLayout::DualMono.label_zh(), "双单声道");
    assert_eq!(InsertChannelLayout::MidSide.label_zh(), "中侧声道");
}

#[test]
fn frame_ms_conversions_and_parallel_gains() {
    let ms = frames_to_ms(48, 48_000);
    assert!((ms - 1.0).abs() < 1e-9);
    assert_eq!(frames_to_ms(48, 0), 0.0);
    assert_eq!(ms_to_frames_round(1.0, 48_000), 48);
    assert_eq!(ms_to_frames_round(-2.0, 48_000), 0);
    assert_eq!(ms_to_frames_round(f64::NAN, 48_000), 0);
    assert_eq!(ms_to_frames_round(10.0, 0), 0);

    let (dry_0, wet_0) = parallel_blend_gains(0.0);
    assert!((dry_0 - 1.0).abs() < 1e-9);
    assert!(wet_0.abs() < 1e-9);

    let (dry_1, wet_1) = parallel_blend_gains(1.0);
    assert!(dry_1.abs() < 1e-9);
    assert!((wet_1 - 1.0).abs() < 1e-9);

    let (dry_half, wet_half) = parallel_blend_gains(0.5);
    assert!((dry_half * dry_half + wet_half * wet_half - 1.0).abs() < 1e-9);

    let (dry_nan, wet_nan) = parallel_blend_gains(f64::NAN);
    assert!((dry_nan - 1.0).abs() < 1e-9);
    assert!(wet_nan.abs() < 1e-9);
}

#[test]
fn estimate_rtl_from_ping_normal_and_phase_inverted() {
    let input = PingMeasurementInput {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        driver_reported_rtl_frames: 302,
        impulse_sent_frame: 1_000,
        peak_detected_frame: 1_318,
        peak_amplitude: 0.85,
        noise_floor_rms: 0.0005,
        peak_signed_negative: true,
    };
    let record = match estimate_rtl_from_ping(&input) {
        Ok(r) => r,
        Err(e) => abort_with_error(&e),
    };
    assert_eq!(record.measured_rtl_frames, 318);
    assert_eq!(record.residual_offset_frames, 16);
    assert_eq!(record.status, CalibrationStatus::Measured);
    assert!(record.confidence_score > 0.9);
    assert!(record.phase_inverted_detected);
}

#[test]
fn estimate_rtl_from_ping_drift_warning_and_zero_noise() {
    let drift_input = PingMeasurementInput {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        driver_reported_rtl_frames: 300,
        impulse_sent_frame: 200,
        peak_detected_frame: 620,
        peak_amplitude: 0.9,
        noise_floor_rms: 0.0,
        peak_signed_negative: false,
    };
    let record = match estimate_rtl_from_ping(&drift_input) {
        Ok(r) => r,
        Err(e) => abort_with_error(&e),
    };
    assert_eq!(record.measured_rtl_frames, 420);
    assert_eq!(record.residual_offset_frames, 120);
    assert_eq!(record.status, CalibrationStatus::DriftWarning);
    assert!((record.confidence_score - 1.0).abs() < 1e-9);
}

#[test]
fn estimate_rtl_from_ping_rejects_invalid_inputs() {
    let reversed = PingMeasurementInput {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        driver_reported_rtl_frames: 300,
        impulse_sent_frame: 500,
        peak_detected_frame: 400,
        peak_amplitude: 0.5,
        noise_floor_rms: 0.001,
        peak_signed_negative: false,
    };
    let err = estimate_rtl_from_ping(&reversed).err();
    assert!(matches!(
        err,
        Some(HardwareInsertError::InvalidPingFrames { .. })
    ));
    if let Some(e) = err {
        assert_zh_message(&e);
    }

    let bad_amp = PingMeasurementInput {
        peak_amplitude: 0.0,
        peak_detected_frame: 800,
        ..reversed.clone()
    };
    let err2 = estimate_rtl_from_ping(&bad_amp).err();
    assert!(matches!(
        err2,
        Some(HardwareInsertError::InvalidPingAmplitude { .. })
    ));
    if let Some(e) = err2 {
        assert_zh_message(&e);
    }

    let bad_sr = PingMeasurementInput {
        sample_rate_hz: 8_000,
        peak_detected_frame: 800,
        ..reversed
    };
    let err3 = estimate_rtl_from_ping(&bad_sr).err();
    assert!(matches!(
        err3,
        Some(HardwareInsertError::InvalidSampleRate { .. })
    ));
    if let Some(e) = err3 {
        assert_zh_message(&e);
    }
}

#[test]
fn validate_insert_config_catches_bad_fields() {
    let mut cfg = build_stereo_slot(1, 10, 0, [2, 3], [2, 3]);
    assert!(validate_insert_config(&cfg).is_ok());

    cfg.name = "   ".to_string();
    let e = validate_insert_config(&cfg).err();
    assert!(matches!(
        e,
        Some(HardwareInsertError::EmptyInsertName { .. })
    ));
    if let Some(err) = e {
        assert_zh_message(&err);
    }

    cfg = build_stereo_slot(1, 10, 0, [2, 3], [2, 3]);
    cfg.ports.return_channels = vec![ChannelIndex(2)];
    let e = validate_insert_config(&cfg).err();
    assert!(matches!(
        e,
        Some(HardwareInsertError::ChannelLayoutMismatch { .. })
    ));
    if let Some(err) = e {
        assert_zh_message(&err);
    }

    cfg = build_stereo_slot(1, 10, 0, [2, 2], [4, 5]);
    let e = validate_insert_config(&cfg).err();
    assert!(matches!(
        e,
        Some(HardwareInsertError::DuplicatePortInSlot { .. })
    ));
    if let Some(err) = e {
        assert_zh_message(&err);
    }

    cfg = build_stereo_slot(1, 10, 0, [2, 3], [4, 5]);
    cfg.wet_mix = 1.25;
    let e = validate_insert_config(&cfg).err();
    assert!(matches!(e, Some(HardwareInsertError::InvalidWetMix { .. })));
    if let Some(err) = e {
        assert_zh_message(&err);
    }

    cfg = build_stereo_slot(1, 10, 0, [2, 3], [4, 5]);
    cfg.send_trim_db = -60.0;
    let e = validate_insert_config(&cfg).err();
    assert!(matches!(e, Some(HardwareInsertError::InvalidTrimDb { .. })));
    if let Some(err) = e {
        assert_zh_message(&err);
    }

    cfg = build_stereo_slot(1, 10, 0, [2, 3], [4, 5]);
    cfg.calibration = CalibrationRecord {
        status: CalibrationStatus::Measured,
        measured_rtl_frames: 310,
        driver_reported_rtl_frames: 302,
        residual_offset_frames: 8,
        measured_sample_rate_hz: 96_000,
        confidence_score: 0.9,
        phase_inverted_detected: false,
    };
    let e = validate_insert_config(&cfg).err();
    assert!(matches!(
        e,
        Some(HardwareInsertError::SampleRateMismatchCalibration { .. })
    ));
    if let Some(err) = e {
        assert_zh_message(&err);
    }
}

#[test]
fn latency_breakdown_modes_and_bypass_semantics() {
    let mut cfg = build_stereo_slot(1, 1, 0, [2, 3], [4, 5]);
    cfg.calibration = CalibrationRecord {
        status: CalibrationStatus::Measured,
        measured_rtl_frames: 314,
        driver_reported_rtl_frames: 302,
        residual_offset_frames: 12,
        measured_sample_rate_hz: 48_000,
        confidence_score: 0.95,
        phase_inverted_detected: false,
    };
    cfg.wet_mix = 0.5;

    let auto_bd = match compute_slot_latency_breakdown(&cfg, 2_048) {
        Ok(b) => b,
        Err(e) => abort_with_error(&e),
    };
    assert_eq!(auto_bd.driver_rtl_frames, 302);
    assert_eq!(auto_bd.active_rtl_frames, 318);
    assert_eq!(auto_bd.compensation_delay_frames, 318);
    assert_eq!(auto_bd.contributed_path_latency_frames, 318);
    assert_eq!(auto_bd.effective_state, InsertState::Active);
    assert!(!auto_bd.requires_recalibration);

    cfg.bypass_mode = InsertBypassMode::SoftBypass;
    let soft_bd = match compute_slot_latency_breakdown(&cfg, 2_048) {
        Ok(b) => b,
        Err(e) => abort_with_error(&e),
    };
    assert_eq!(soft_bd.contributed_path_latency_frames, 318);
    assert_eq!(soft_bd.effective_state, InsertState::Bypassed);

    cfg.bypass_mode = InsertBypassMode::HardBypass;
    let hard_bd = match compute_slot_latency_breakdown(&cfg, 2_048) {
        Ok(b) => b,
        Err(e) => abort_with_error(&e),
    };
    assert_eq!(hard_bd.contributed_path_latency_frames, 0);
    assert_eq!(hard_bd.compensation_delay_frames, 0);
    assert_eq!(hard_bd.effective_state, InsertState::Bypassed);

    cfg.bypass_mode = InsertBypassMode::Active;
    cfg.compensation_mode = CompensationMode::Manual;
    cfg.manual_offset_frames = -400;
    let neg_err = compute_slot_latency_breakdown(&cfg, 2_048).err();
    assert!(matches!(
        neg_err,
        Some(HardwareInsertError::NegativeEffectiveLatency { .. })
    ));
    if let Some(err) = neg_err {
        assert_zh_message(&err);
    }

    cfg.manual_offset_frames = 500;
    let ceil_err = compute_slot_latency_breakdown(&cfg, 400).err();
    assert!(matches!(
        ceil_err,
        Some(HardwareInsertError::LatencyExceedsCeiling { .. })
    ));
    if let Some(err) = ceil_err {
        assert_zh_message(&err);
    }
}

#[test]
fn registry_conflicts_and_feedback_loop_detection() {
    let mut reg = InsertRoutingRegistry::new();
    let s1 = build_stereo_slot(1, 10, 0, [2, 3], [6, 7]);
    let s2_dup_id = build_stereo_slot(1, 10, 1, [4, 5], [8, 9]);
    let s2_dup_order = build_stereo_slot(2, 10, 0, [4, 5], [8, 9]);
    assert!(reg.insert_slot(s1).is_ok());

    let e1 = reg.insert_slot(s2_dup_id).err();
    assert!(matches!(
        e1,
        Some(HardwareInsertError::DuplicateSlotId { .. })
    ));
    if let Some(err) = e1 {
        assert_zh_message(&err);
    }

    let e2 = reg.insert_slot(s2_dup_order).err();
    assert!(matches!(
        e2,
        Some(HardwareInsertError::DuplicateOrderIndex { .. })
    ));
    if let Some(err) = e2 {
        assert_zh_message(&err);
    }

    let s2_port_conflict = build_stereo_slot(2, 20, 0, [3, 5], [8, 9]);
    assert!(reg.insert_slot(s2_port_conflict).is_ok());
    let conflict_err = reg
        .build_routing_plan(48_000, 128, &[BusId(10), BusId(20)], 2_048)
        .err();
    assert!(matches!(
        conflict_err,
        Some(HardwareInsertError::PortConflictAcrossSlots { .. })
    ));
    if let Some(err) = conflict_err {
        assert_zh_message(&err);
    }

    assert!(reg.remove_slot(InsertSlotId(2)).is_ok());
    let s3_feedback = build_stereo_slot(3, 20, 0, [6, 9], [10, 11]);
    assert!(reg.insert_slot(s3_feedback).is_ok());
    let fb_err = reg
        .build_routing_plan(48_000, 128, &[BusId(10), BusId(20)], 2_048)
        .err();
    assert!(matches!(
        fb_err,
        Some(HardwareInsertError::FeedbackLoopRisk { .. })
    ));
    if let Some(err) = fb_err {
        assert_zh_message(&err);
    }
}

#[test]
fn session_routing_plan_aligns_buses_and_has_deterministic_digest() {
    let mut reg_a = InsertRoutingRegistry::new();
    let mut s1 = build_stereo_slot(1, 10, 0, [2, 3], [2, 3]);
    s1.calibration = CalibrationRecord {
        status: CalibrationStatus::Measured,
        measured_rtl_frames: 312,
        driver_reported_rtl_frames: 302,
        residual_offset_frames: 10,
        measured_sample_rate_hz: 48_000,
        confidence_score: 0.92,
        phase_inverted_detected: false,
    };
    let s2 = build_stereo_slot(2, 10, 1, [4, 5], [4, 5]);
    let s3 = build_stereo_slot(3, 20, 0, [6, 7], [6, 7]);

    assert!(reg_a.insert_slot(s1.clone()).is_ok());
    assert!(reg_a.insert_slot(s2.clone()).is_ok());
    assert!(reg_a.insert_slot(s3.clone()).is_ok());

    let mut reg_b = InsertRoutingRegistry::new();
    assert!(reg_b.insert_slot(s3).is_ok());
    assert!(reg_b.insert_slot(s1).is_ok());
    assert!(reg_b.insert_slot(s2).is_ok());

    let buses = [BusId(10), BusId(20), BusId(30)];
    let plan_a = match reg_a.build_routing_plan(48_000, 128, &buses, 4_096) {
        Ok(p) => p,
        Err(e) => abort_with_error(&e),
    };
    let plan_b = match reg_b.build_routing_plan(48_000, 128, &buses, 4_096) {
        Ok(p) => p,
        Err(e) => abort_with_error(&e),
    };

    assert_eq!(plan_a.digest, plan_b.digest);
    assert!(verify_phase_coherent_alignment(&plan_a));
    assert_eq!(plan_a.active_slot_count, 3);
    assert_eq!(plan_a.bypassed_slot_count, 0);
    assert_eq!(plan_a.max_session_latency_frames, 316 + 306);

    if let Some(bus_10) = plan_a.bus_plans.get(&BusId(10)) {
        assert_eq!(bus_10.alignment_delay_frames, 0);
    } else {
        assert!(false);
    }
    if let Some(bus_20) = plan_a.bus_plans.get(&BusId(20)) {
        assert_eq!(bus_20.alignment_delay_frames, 316);
    } else {
        assert!(false);
    }
    if let Some(bus_30) = plan_a.bus_plans.get(&BusId(30)) {
        assert_eq!(bus_30.total_insert_latency_frames, 0);
        assert_eq!(bus_30.alignment_delay_frames, 622);
    } else {
        assert!(false);
    }
}

#[test]
fn registry_mutations_and_hard_bypass_frees_ports() {
    let mut reg = InsertRoutingRegistry::new();
    let s1 = build_stereo_slot(1, 10, 0, [2, 3], [2, 3]);
    let s2 = build_stereo_slot(2, 20, 0, [2, 3], [2, 3]);
    assert!(reg.insert_slot(s1).is_ok());
    assert!(reg.insert_slot(s2).is_ok());
    assert_eq!(reg.len(), 2);
    assert!(!reg.is_empty());

    assert!(
        reg.set_bypass_mode(InsertSlotId(2), InsertBypassMode::HardBypass)
            .is_ok()
    );
    assert!(reg.set_manual_offset(InsertSlotId(1), 8).is_ok());

    let plan = match reg.build_routing_plan(48_000, 128, &[BusId(10), BusId(20)], 2_048) {
        Ok(p) => p,
        Err(e) => abort_with_error(&e),
    };
    assert_eq!(plan.active_slot_count, 1);
    assert_eq!(plan.bypassed_slot_count, 1);
    assert_eq!(plan.max_session_latency_frames, 314);
    assert!(verify_phase_coherent_alignment(&plan));

    let missing_err = reg
        .set_bypass_mode(InsertSlotId(99), InsertBypassMode::SoftBypass)
        .err();
    assert!(matches!(
        missing_err,
        Some(HardwareInsertError::SlotNotFound { .. })
    ));
    if let Some(err) = missing_err {
        assert_zh_message(&err);
    }
}

fn abort_with_error(err: &HardwareInsertError) -> ! {
    assert_zh_message(err);
    std::process::abort()
}
