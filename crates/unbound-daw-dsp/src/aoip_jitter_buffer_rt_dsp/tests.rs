use super::{
    AdaptiveJitterBufferDsp, AoipJitterError, ClockPllConfig, ConcealmentMode, IngestOutcome,
    JitterBufferConfig, MAX_PACKET_SAMPLES, PacketHeader, StreamLegId,
};

fn default_config() -> JitterBufferConfig {
    JitterBufferConfig {
        sample_rate_hz: 48_000.0,
        nominal_packet_samples: 48,
        target_depth_packets: 4,
        min_depth_packets: 2,
        max_depth_packets: 16,
        adaptive_enabled: true,
        concealment: ConcealmentMode::LinearCrossfade,
    }
}

fn default_pll() -> ClockPllConfig {
    ClockPllConfig {
        proportional_gain: 12.0,
        integral_gain: 40.0,
        max_ratio_ppm: 100.0,
    }
}

fn make_header(leg: StreamLegId, seq: u16, sample_count: u16) -> PacketHeader {
    PacketHeader {
        leg,
        seq,
        rtp_timestamp: u32::from(seq) * u32::from(sample_count),
        sample_count,
    }
}

#[test]
fn config_validation_rejects_invalid_parameters() {
    let mut cfg = default_config();
    cfg.sample_rate_hz = 0.0;
    assert_eq!(
        AdaptiveJitterBufferDsp::new(cfg, default_pll()).err(),
        Some(AoipJitterError::InvalidSampleRate(0))
    );

    let mut cfg = default_config();
    cfg.nominal_packet_samples = MAX_PACKET_SAMPLES + 1;
    assert_eq!(
        AdaptiveJitterBufferDsp::new(cfg, default_pll()).err(),
        Some(AoipJitterError::InvalidPacketSamples(MAX_PACKET_SAMPLES + 1))
    );

    let mut cfg = default_config();
    cfg.min_depth_packets = 10;
    cfg.target_depth_packets = 4;
    assert_eq!(
        AdaptiveJitterBufferDsp::new(cfg, default_pll()).err(),
        Some(AoipJitterError::InvalidDepthBounds)
    );

    let mut pll = default_pll();
    pll.max_ratio_ppm = -5.0;
    assert_eq!(
        AdaptiveJitterBufferDsp::new(default_config(), pll).err(),
        Some(AoipJitterError::InvalidPllConfig)
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let msg = AoipJitterError::InvalidSampleRate(123).to_string();
    assert!(msg.contains("采样率非法"));
    assert!(AoipJitterError::InvalidDepthBounds.to_string().contains("抖动缓冲"));
    assert!(AoipJitterError::InvalidPllConfig.to_string().contains("锁相环"));
    assert!(AoipJitterError::OutputBufferTooSmall.to_string().contains("输出缓冲区"));
}

#[test]
fn reorders_out_of_order_packets_across_u16_wrap() -> Result<(), AoipJitterError> {
    let mut dsp = AdaptiveJitterBufferDsp::new(default_config(), default_pll())?;
    let p0 = [0.1_f32; 48];
    let p1 = [0.2_f32; 48];
    let p2 = [0.3_f32; 48];
    let p3 = [0.4_f32; 48];

    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 65534, 48), &p0, 1.0),
        IngestOutcome::AcceptedNew
    );
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 0, 48), &p2, 1.0),
        IngestOutcome::AcceptedNew
    );
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 65535, 48), &p1, 1.0),
        IngestOutcome::AcceptedNew
    );
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 1, 48), &p3, 1.0),
        IngestOutcome::AcceptedNew
    );

    assert_eq!(dsp.telemetry().packets_reordered, 1);

    let mut out = [0.0_f32; 48];
    assert!(dsp.pop_next_frame(&mut out)?);
    assert!((out[0] - 0.1).abs() < 1e-6);
    assert!(dsp.pop_next_frame(&mut out)?);
    assert!((out[0] - 0.2).abs() < 1e-6);
    assert!(dsp.pop_next_frame(&mut out)?);
    assert!((out[0] - 0.3).abs() < 1e-6);
    assert!(dsp.pop_next_frame(&mut out)?);
    assert!((out[0] - 0.4).abs() < 1e-6);
    Ok(())
}

#[test]
fn st2022_7_duplicate_packets_are_merged() -> Result<(), AoipJitterError> {
    let mut dsp = AdaptiveJitterBufferDsp::new(default_config(), default_pll())?;
    let samples = [0.5_f32; 48];
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 10, 48), &samples, 1.0),
        IngestOutcome::AcceptedNew
    );
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Secondary, 10, 48), &samples, 1.0),
        IngestOutcome::AcceptedDuplicateMerged
    );
    assert_eq!(dsp.telemetry().duplicate_merged_st2022, 1);
    assert_eq!(dsp.telemetry().packets_received, 1);
    assert_eq!(dsp.telemetry().current_depth_packets, 1);
    Ok(())
}

#[test]
fn drops_too_late_invalid_and_buffer_full_packets() -> Result<(), AoipJitterError> {
    let mut dsp = AdaptiveJitterBufferDsp::new(default_config(), default_pll())?;
    let samples = [0.25_f32; 48];
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 10, 0), &samples, 1.0),
        IngestOutcome::DroppedInvalidPacket
    );
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 10, 48), &samples[..16], 1.0),
        IngestOutcome::DroppedInvalidPacket
    );
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 10, 48), &samples, 1.0),
        IngestOutcome::AcceptedNew
    );
    let mut out = [0.0_f32; 48];
    assert!(dsp.pop_next_frame(&mut out)?);
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 10, 48), &samples, 1.0),
        IngestOutcome::DroppedTooLate
    );
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 100, 48), &samples, 1.0),
        IngestOutcome::DroppedBufferFull
    );
    assert_eq!(dsp.telemetry().overrun_events, 1);
    Ok(())
}

#[test]
fn plc_concealment_fades_smoothly_without_step_jump() -> Result<(), AoipJitterError> {
    let mut dsp = AdaptiveJitterBufferDsp::new(default_config(), default_pll())?;
    let samples = [0.8_f32; 48];
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 1, 48), &samples, 1.0),
        IngestOutcome::AcceptedNew
    );
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 3, 48), &samples, 1.0),
        IngestOutcome::AcceptedNew
    );

    let mut out = [0.0_f32; 48];
    assert!(dsp.pop_next_frame(&mut out)?);
    assert!((out[47] - 0.8).abs() < 1e-6);

    assert!(!dsp.pop_next_frame(&mut out)?);
    assert!(out[0] < 0.8 && out[0] > 0.75);
    assert!(out[47].abs() < 1e-6);
    assert_eq!(dsp.telemetry().packets_lost_concealed, 1);

    assert!(dsp.pop_next_frame(&mut out)?);
    assert!(out[0] > 0.0 && out[0] < 0.1);
    assert!((out[47] - 0.8).abs() < 1e-6);
    Ok(())
}

#[test]
fn output_buffer_too_small_returns_error() -> Result<(), AoipJitterError> {
    let mut dsp = AdaptiveJitterBufferDsp::new(default_config(), default_pll())?;
    let mut small = [0.0_f32; 16];
    assert_eq!(
        dsp.pop_next_frame(&mut small).err(),
        Some(AoipJitterError::OutputBufferTooSmall)
    );
    Ok(())
}

#[test]
fn pll_converges_and_clamps_within_max_ratio() -> Result<(), AoipJitterError> {
    let mut dsp = AdaptiveJitterBufferDsp::new(default_config(), default_pll())?;
    let target_drift_ppm = 25.0_f32;
    let mut current_depth_error = 0.0_f32;
    let dt_ms = 10.0_f32;
    let mut est_ppm = 0.0_f32;

    let mut step = 0usize;
    while step < 2000 {
        current_depth_error += (target_drift_ppm - est_ppm) * 0.0005_f32;
        est_ppm = dsp.update_clock_pll(current_depth_error, dt_ms);
        assert!(est_ppm.abs() <= 100.0 + 1e-5);
        step += 1;
    }

    assert!((est_ppm - target_drift_ppm).abs() < 5.0);
    assert!((dsp.telemetry().pll_drift_ppm - est_ppm).abs() < 1e-6);
    Ok(())
}

#[test]
fn reset_clears_buffer_and_telemetry() -> Result<(), AoipJitterError> {
    let mut dsp = AdaptiveJitterBufferDsp::new(default_config(), default_pll())?;
    let samples = [0.5_f32; 48];
    assert_eq!(
        dsp.ingest_packet(make_header(StreamLegId::Primary, 5, 48), &samples, 3.0),
        IngestOutcome::AcceptedNew
    );
    let _ = dsp.update_clock_pll(1.0, 10.0);
    dsp.reset();
    let t = dsp.telemetry();
    assert_eq!(t.current_depth_packets, 0);
    assert_eq!(t.packets_received, 0);
    assert_eq!(t.pll_drift_ppm, 0.0);
    assert_eq!(t.jitter_estimate_ms, 0.0);
    Ok(())
}
