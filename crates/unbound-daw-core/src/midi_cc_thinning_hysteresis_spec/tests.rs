use super::{
    CcStreamKey, HysteresisMode, MidiCcEvent, StreamStats, ThinningConfig, ThinningError,
    compute_events_digest, thin_cc_events, thin_cc_stream,
};

fn cc(tick: u64, channel: u8, controller: u8, value: u8) -> MidiCcEvent {
    MidiCcEvent {
        tick,
        channel,
        controller,
        value,
    }
}

#[test]
fn empty_input_returns_empty_report() -> Result<(), ThinningError> {
    let report = thin_cc_events(&[], &ThinningConfig::default())?;
    assert!(report.events.is_empty());
    assert!(report.streams.is_empty());
    assert_eq!(report.stats.input_count, 0);
    assert_eq!(report.stats.output_count, 0);
    assert_eq!(report.stats.dropped_total(), 0);
    assert_eq!(report.stats.compression_ratio(), 0.0);
    assert_eq!(report.stats.retention_ratio(), 0.0);
    Ok(())
}

#[test]
fn preserves_first_and_last_endpoints_strictly() -> Result<(), ThinningError> {
    let input = [
        cc(0, 0, 1, 50),
        cc(5, 0, 1, 51),
        cc(10, 0, 1, 50),
        cc(12, 0, 1, 51),
    ];
    let config = ThinningConfig {
        deadband: 4,
        hysteresis: 2,
        min_interval_ticks: 100,
        preserve_endpoints: true,
        preserve_extremes: false,
        preserve_reversals: false,
        max_gap_ticks: None,
        mode: HysteresisMode::DirectionalLatch,
    };
    let report = thin_cc_events(&input, &config)?;
    assert_eq!(report.events.len(), 2);
    assert_eq!(report.events[0], input[0]);
    assert_eq!(report.events[1], input[3]);
    assert_eq!(report.stats.retained_endpoints, 2);
    assert_eq!(report.stats.dropped_deadband, 1);
    assert_eq!(report.stats.dropped_duplicate, 1);
    assert_eq!(report.stats.input_count, 4);
    assert_eq!(report.stats.output_count, 2);
    assert!((report.stats.compression_ratio() - 0.5).abs() < 1e-9);
    assert!((report.stats.retention_ratio() - 0.5).abs() < 1e-9);
    Ok(())
}

#[test]
fn directional_latch_hysteresis_blocks_small_reversals() -> Result<(), ThinningError> {
    let input = [
        cc(0, 0, 74, 40),
        cc(20, 0, 74, 50),
        cc(40, 0, 74, 45),
        cc(60, 0, 74, 41),
        cc(80, 0, 74, 65),
    ];
    let config = ThinningConfig {
        deadband: 2,
        hysteresis: 4,
        min_interval_ticks: 10,
        preserve_endpoints: true,
        preserve_extremes: true,
        preserve_reversals: true,
        max_gap_ticks: None,
        mode: HysteresisMode::DirectionalLatch,
    };
    let report = thin_cc_events(&input, &config)?;
    assert_eq!(report.events.len(), 4);
    assert_eq!(report.events[0].value, 40);
    assert_eq!(report.events[1].value, 50);
    assert_eq!(report.events[2].value, 41);
    assert_eq!(report.events[3].value, 65);
    assert_eq!(report.stats.dropped_hysteresis, 1);
    assert_eq!(report.stats.retained_reversals, 1);
    Ok(())
}

#[test]
fn symmetric_envelope_hysteresis_filters_oscillations() -> Result<(), ThinningError> {
    let input = [
        cc(0, 0, 11, 64),
        cc(20, 0, 11, 69),
        cc(40, 0, 11, 60),
        cc(60, 0, 11, 75),
        cc(80, 0, 11, 76),
    ];
    let config = ThinningConfig {
        deadband: 2,
        hysteresis: 4,
        min_interval_ticks: 10,
        preserve_endpoints: true,
        preserve_extremes: false,
        preserve_reversals: false,
        max_gap_ticks: None,
        mode: HysteresisMode::SymmetricEnvelope,
    };
    let report = thin_cc_events(&input, &config)?;
    assert_eq!(report.events.len(), 3);
    assert_eq!(report.events[0].value, 64);
    assert_eq!(report.events[1].value, 75);
    assert_eq!(report.events[2].value, 76);
    assert_eq!(report.stats.dropped_hysteresis, 2);
    Ok(())
}

#[test]
fn min_interval_drops_dense_monotonic_ramps() -> Result<(), ThinningError> {
    let input = [
        cc(0, 0, 7, 10),
        cc(4, 0, 7, 20),
        cc(8, 0, 7, 30),
        cc(16, 0, 7, 40),
        cc(24, 0, 7, 50),
    ];
    let config = ThinningConfig {
        deadband: 1,
        hysteresis: 0,
        min_interval_ticks: 12,
        preserve_endpoints: true,
        preserve_extremes: false,
        preserve_reversals: false,
        max_gap_ticks: None,
        mode: HysteresisMode::DeadbandOnly,
    };
    let report = thin_cc_events(&input, &config)?;
    assert_eq!(report.events.len(), 3);
    assert_eq!(report.events[0].tick, 0);
    assert_eq!(report.events[1].tick, 16);
    assert_eq!(report.events[2].tick, 24);
    assert_eq!(report.stats.dropped_interval, 2);
    Ok(())
}

#[test]
fn extremes_and_gap_anchor_are_retained() -> Result<(), ThinningError> {
    let input = [
        cc(0, 0, 64, 64),
        cc(10, 0, 64, 127),
        cc(20, 0, 64, 0),
        cc(520, 0, 64, 2),
        cc(600, 0, 64, 2),
    ];
    let config = ThinningConfig {
        deadband: 5,
        hysteresis: 2,
        min_interval_ticks: 50,
        preserve_endpoints: true,
        preserve_extremes: true,
        preserve_reversals: false,
        max_gap_ticks: Some(480),
        mode: HysteresisMode::DirectionalLatch,
    };
    let report = thin_cc_events(&input, &config)?;
    assert_eq!(report.events.len(), 5);
    assert_eq!(report.stats.retained_extremes, 2);
    assert_eq!(report.stats.retained_gap_anchor, 1);
    assert_eq!(report.stats.retained_endpoints, 2);
    Ok(())
}

#[test]
fn multi_channel_and_controller_streams_are_isolated() -> Result<(), ThinningError> {
    let input = [
        cc(0, 0, 1, 10),
        cc(0, 1, 1, 90),
        cc(5, 0, 1, 10),
        cc(5, 1, 1, 91),
        cc(20, 0, 1, 30),
        cc(20, 1, 1, 120),
    ];
    let config = ThinningConfig {
        deadband: 2,
        hysteresis: 1,
        min_interval_ticks: 10,
        preserve_endpoints: true,
        preserve_extremes: true,
        preserve_reversals: true,
        max_gap_ticks: None,
        mode: HysteresisMode::DirectionalLatch,
    };
    let report = thin_cc_events(&input, &config)?;
    assert_eq!(report.streams.len(), 2);
    let key_a = CcStreamKey {
        channel: 0,
        controller: 1,
    };
    let key_b = CcStreamKey {
        channel: 1,
        controller: 1,
    };
    assert!(report.streams.contains_key(&key_a));
    assert!(report.streams.contains_key(&key_b));
    assert_eq!(report.stats.dropped_duplicate, 1);
    assert_eq!(report.stats.dropped_deadband, 1);
    assert_eq!(report.stats.input_count, 6);
    assert_eq!(report.stats.output_count, 4);
    assert_eq!(report.digest, compute_events_digest(&report.events));
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let bad_channel = thin_cc_stream(&[cc(0, 16, 1, 64)], &ThinningConfig::default());
    assert_eq!(
        bad_channel.err(),
        Some(ThinningError::ChannelOutOfRange { channel: 16 })
    );
    if let Err(err) = thin_cc_stream(&[cc(0, 0, 128, 64)], &ThinningConfig::default()) {
        assert!(err.message_zh().contains("控制器编号"));
    }
    if let Err(err) = thin_cc_stream(&[cc(0, 0, 1, 200)], &ThinningConfig::default()) {
        assert!(err.to_string().contains("数值超出"));
    }
    let bad_gap = ThinningConfig {
        max_gap_ticks: Some(0),
        ..ThinningConfig::default()
    };
    assert_eq!(bad_gap.validate().err(), Some(ThinningError::InvalidMaxGap));
    let non_mono = thin_cc_stream(
        &[cc(100, 0, 1, 10), cc(50, 0, 1, 20)],
        &ThinningConfig::default(),
    );
    assert_eq!(
        non_mono.err(),
        Some(ThinningError::NonMonotonicTick {
            channel: 0,
            controller: 1,
            prev_tick: 100,
            curr_tick: 50,
        })
    );
}

#[test]
fn hysteresis_mode_labels_and_stats_default_are_consistent() {
    assert_eq!(HysteresisMode::DeadbandOnly.label_zh(), "仅死区阈值");
    assert_eq!(HysteresisMode::DirectionalLatch.label_zh(), "方向锁存迟滞");
    assert_eq!(HysteresisMode::SymmetricEnvelope.label_zh(), "对称包络迟滞");
    let stats = StreamStats::default();
    assert_eq!(stats.dropped_total(), 0);
}
