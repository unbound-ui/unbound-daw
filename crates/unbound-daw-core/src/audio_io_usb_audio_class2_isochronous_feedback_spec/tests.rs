use super::*;

#[test]
fn feedback_point_parse_roundtrip_and_errors() -> Result<(), String> {
    let point = FeedbackPoint::from_sample_rate_hz(48_000.0).map_err(|e| e.to_string())?;
    assert_eq!(point.integer_samples, 6);
    assert_eq!(point.fractional_part, 0);
    assert!((point.effective_sample_rate_hz - 48_000.0).abs() < 0.1);

    let bytes = point.to_le_bytes();
    let parsed = FeedbackPoint::from_le_bytes(&bytes).map_err(|e| e.to_string())?;
    assert_eq!(parsed.raw_q16_16, point.raw_q16_16);

    let p441 = FeedbackPoint::from_sample_rate_hz(44_100.0).map_err(|e| e.to_string())?;
    assert_eq!(p441.integer_samples, 5);
    assert!(p441.fractional_part > 33_000 && p441.fractional_part < 34_000);

    let short_err = FeedbackPoint::from_le_bytes(&[0x00, 0x01, 0x02]);
    assert!(matches!(
        short_err,
        Err(Uac2FeedbackError::InvalidPacketLength {
            expected: 4,
            actual: 3
        })
    ));

    let zero_err = FeedbackPoint::from_raw_q16_16(0);
    assert!(matches!(
        zero_err,
        Err(Uac2FeedbackError::ZeroFeedbackValue)
    ));
    Ok(())
}

#[test]
fn feedback_sanitizer_clamps_and_rejects_glitches() -> Result<(), String> {
    let cfg = FeedbackFilterConfig {
        nominal_sample_rate_hz: 48_000,
        max_deviation_ppm: 1_000.0,
        smoothing_alpha: 1.0,
        max_step_ppm: 2_000.0,
        outlier_threshold_ppm: 5_000.0,
    };
    let mut sanitizer = FeedbackSanitizer::new(cfg).map_err(|e| e.to_string())?;
    let (_, high_bound) = cfg.clamp_bounds_q16_16();

    let slightly_high = FeedbackPoint::from_sample_rate_hz(48_100.0).map_err(|e| e.to_string())?;
    let res_high = sanitizer
        .ingest_raw_q16_16(slightly_high.raw_q16_16)
        .map_err(|e| e.to_string())?;
    assert_eq!(res_high.clamp_status, ClampStatus::ClampedHigh);
    assert_eq!(res_high.output_point.raw_q16_16, high_bound);
    assert!(res_high.accepted_as_valid);

    let glitch = FeedbackPoint::from_sample_rate_hz(52_000.0).map_err(|e| e.to_string())?;
    let res_glitch = sanitizer
        .ingest_raw_q16_16(glitch.raw_q16_16)
        .map_err(|e| e.to_string())?;
    assert_eq!(res_glitch.clamp_status, ClampStatus::RejectedGlitch);
    assert!(!res_glitch.accepted_as_valid);
    assert_eq!(res_glitch.output_point.raw_q16_16, high_bound);
    assert_eq!(sanitizer.clamped_count(), 1);
    assert_eq!(sanitizer.glitch_rejected_count(), 1);
    Ok(())
}

#[test]
fn isochronous_packet_accumulator_tracks_44100_exact_ratio() -> Result<(), String> {
    let p441 = FeedbackPoint::from_sample_rate_hz(44_100.0).map_err(|e| e.to_string())?;
    let cfg =
        PacketAccumulatorConfig::default_for_sample_rate(44_100, 1).map_err(|e| e.to_string())?;
    let mut acc = IsoPacketAccumulator::new(cfg, p441.raw_q16_16).map_err(|e| e.to_string())?;

    let burst = acc.allocate_burst(8_000);
    assert_eq!(burst.len(), 8_000);
    assert_eq!(acc.min_observed_frames(), Some(5));
    assert_eq!(acc.max_observed_frames(), Some(6));
    let total = acc.total_frames();
    assert!(total >= 44_099 && total <= 44_101);
    assert_eq!(acc.bound_clip_count(), 0);
    Ok(())
}

#[test]
fn ring_buffer_pi_controller_tunes_rate_with_anti_windup() -> Result<(), String> {
    let cfg = RingPiConfig::default_balanced(512).map_err(|e| e.to_string())?;
    let nominal = FeedbackPoint::from_sample_rate_hz(48_000.0).map_err(|e| e.to_string())?;
    let mut pi = RingBufferPiController::new(cfg).map_err(|e| e.to_string())?;

    let optimal = pi
        .update(256, nominal.raw_q16_16)
        .map_err(|e| e.to_string())?;
    assert_eq!(optimal.zone, WatermarkZone::Optimal);
    assert!((optimal.output_trim_ppm).abs() < 1e-9);

    let low = pi
        .update(40, nominal.raw_q16_16)
        .map_err(|e| e.to_string())?;
    assert_eq!(low.zone, WatermarkZone::UnderflowRisk);
    assert!(low.output_trim_ppm > 0.0);
    assert!(low.adjusted_q16_16 > nominal.raw_q16_16);

    let high = pi
        .update(480, nominal.raw_q16_16)
        .map_err(|e| e.to_string())?;
    assert_eq!(high.zone, WatermarkZone::OverflowRisk);
    assert!(high.output_trim_ppm < 0.0);
    assert!(high.adjusted_q16_16 < nominal.raw_q16_16);

    for _ in 0..200 {
        let decision = pi
            .update(0, nominal.raw_q16_16)
            .map_err(|e| e.to_string())?;
        assert!(decision.output_trim_ppm <= cfg.max_trim_ppm);
        assert!(decision.integral_state <= cfg.integral_limit);
    }
    Ok(())
}

#[test]
fn packet_loss_concealer_zero_crossing_and_hard_mute() -> Result<(), String> {
    let cfg = ConcealmentConfig {
        strategy: ConcealmentStrategy::ZeroCrossingFadeOut,
        channels: 2,
        fade_out_frames: 4,
        fade_in_frames: 2,
        max_consecutive_lost_packets: 2,
        hold_decay_factor: 0.8,
        zero_crossing_search_window: 8,
        zero_crossing_threshold: 0.01,
    };
    let mut concealer = PacketLossConcealer::new(cfg).map_err(|e| e.to_string())?;

    let valid = vec![0.5, 0.5, 0.25, 0.25, -0.25, -0.25, 0.4, 0.4, 0.6, 0.6];
    let out = concealer
        .observe_valid_packet(&valid)
        .map_err(|e| e.to_string())?;
    assert_eq!(out, valid);

    let loss1 = concealer
        .conceal_lost_packet(6, None)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        loss1.strategy_used,
        ConcealmentStrategy::ZeroCrossingFadeOut
    );
    assert_eq!(loss1.zero_crossing_offset, Some(3));
    assert!(!loss1.hard_muted);
    assert!((loss1.samples[0] - 0.6).abs() < 1e-5);
    assert_eq!(loss1.samples[10], 0.0);

    let _loss2 = concealer
        .conceal_lost_packet(6, None)
        .map_err(|e| e.to_string())?;
    let loss3 = concealer
        .conceal_lost_packet(6, None)
        .map_err(|e| e.to_string())?;
    assert!(loss3.hard_muted);
    assert_eq!(loss3.strategy_used, ConcealmentStrategy::Silence);
    assert!(loss3.samples.iter().all(|&s| s == 0.0));

    let recovered = concealer
        .observe_valid_packet(&[1.0, 1.0, 1.0, 1.0])
        .map_err(|e| e.to_string())?;
    assert!((recovered[0] - 0.5).abs() < 1e-5);
    assert!((recovered[2] - 1.0).abs() < 1e-5);
    Ok(())
}

#[test]
fn packet_loss_concealer_linear_bridge_interpolates_smoothly() -> Result<(), String> {
    let cfg = ConcealmentConfig {
        strategy: ConcealmentStrategy::LinearBridge,
        channels: 2,
        fade_out_frames: 4,
        fade_in_frames: 2,
        max_consecutive_lost_packets: 4,
        hold_decay_factor: 0.75,
        zero_crossing_search_window: 8,
        zero_crossing_threshold: 0.005,
    };
    let mut concealer = PacketLossConcealer::new(cfg).map_err(|e| e.to_string())?;
    let _ = concealer
        .observe_valid_packet(&[0.0, 1.0])
        .map_err(|e| e.to_string())?;

    let outcome = concealer
        .conceal_lost_packet(3, Some(&[1.0, 0.0]))
        .map_err(|e| e.to_string())?;
    assert_eq!(outcome.strategy_used, ConcealmentStrategy::LinearBridge);
    assert_eq!(outcome.samples.len(), 6);
    assert!((outcome.samples[0] - 0.25).abs() < 1e-5);
    assert!((outcome.samples[1] - 0.75).abs() < 1e-5);
    assert!((outcome.samples[2] - 0.5).abs() < 1e-5);
    assert!((outcome.samples[3] - 0.5).abs() < 1e-5);
    assert!((outcome.samples[4] - 0.75).abs() < 1e-5);
    assert!((outcome.samples[5] - 0.25).abs() < 1e-5);
    Ok(())
}

#[test]
fn engine_end_to_end_and_audit_summary() -> Result<(), String> {
    let cfg = Uac2IsochronousEngineConfig::default_48k_stereo().map_err(|e| e.to_string())?;
    let mut engine = Uac2IsochronousEngine::new(cfg).map_err(|e| e.to_string())?;
    let nominal = FeedbackPoint::from_sample_rate_hz(48_000.0).map_err(|e| e.to_string())?;

    let (_parsed, decision, alloc) = engine
        .process_feedback_and_allocate(&nominal.to_le_bytes(), 256)
        .map_err(|e| e.to_string())?;
    assert_eq!(decision.zone, WatermarkZone::Optimal);
    assert_eq!(alloc.frames_allocated, 6);

    let _ = engine
        .observe_valid_audio(&[0.2, -0.2, 0.1, -0.1, 0.0, 0.0])
        .map_err(|e| e.to_string())?;
    let loss = engine
        .conceal_missing_audio(4, Some(&[0.4, -0.4]))
        .map_err(|e| e.to_string())?;
    assert_eq!(loss.concealed_frames, 4);

    let summary = engine.audit_summary();
    assert!(summary.fingerprint.starts_with("uac2-fb-v1:"));
    assert_eq!(summary.nominal_sample_rate_hz, 48_000);
    assert!(summary.supported_rates_hz.contains(&48_000));
    assert_eq!(summary.total_packets_allocated, 1);
    assert_eq!(summary.total_frames_allocated, 6);
    assert_eq!(summary.total_lost_packets, 1);
    assert_eq!(summary.total_concealed_frames, 4);
    Ok(())
}
